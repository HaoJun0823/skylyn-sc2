#!/usr/bin/env python3
"""整理 runs/ 下的实机对局日志到 data/matches/<版本>/，并生成带版本标注的索引。

设计原则：
- 不修改任何原始日志字节（只复制），保证 provenance / sha256 可核对。
- 版本从日志头部的 SKYLYN_MATCH_CONFIG version=... 读取，不靠文件名猜测。
- 目录分版本（beta-1.0-rc4 / beta-1.0-rc9 / legacy-trace），
  每局在 INDEX.md 里标注版本、难度、结果、结束帧、源文件哈希。
- 幂等：可重复运行，重跑覆盖归档副本但不动 runs/ 原件。
"""
import hashlib
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUNS = ROOT / "runs"
DEST = ROOT / "data" / "matches"

# 归档对象：标准对局日志 + 早期 protoss-pvp trace 日志
PATTERNS = ("match-*.log", "pvp-*.log")

RE_VERSION = re.compile(r"SKYLYN_MATCH_CONFIG version=(\S+)")
RE_DIFF = re.compile(r"difficulty=(\S+)")
RE_RESULT = re.compile(r"SKYLYN_MATCH_END result=(\w+)")
RE_EXIT = re.compile(r"SKYLYN_MATCH_PROCESS exit_code=(-?\d+)")
RE_FRAME = re.compile(r"\bframe=(\d+)")
RE_PROV = re.compile(r"SKYLYN_MATCH_PROVENANCE source_sha256=([0-9a-f]+) exe_sha256=([0-9a-f]+)")
RE_START = re.compile(r"process_start=(\S+)")
RE_CONFIG_LINE = re.compile(r"^SKYLYN_MATCH_CONFIG .*$", re.M)

# 每个版本组的背景说明（帮助读者区分崩溃局与完整对局）
BUCKET_NOTES = {
    "beta-1.0-rc4": "注：本组前两局 `EXIT_101` 是 AbilityId 4135 导致的 Rust panic（已在后续修复），"
                    "第三局 `EXIT_3221225786` 是手动中断 (Ctrl+C)；只有后两局是完整对局。",
    "beta-1.0-rc9": "本组 5 局均正常打完 (exit_code=0)，难度覆盖 Hard / Harder / VeryHard。",
    "legacy-trace": "早期 protoss-pvp 探针日志，旧版 trace 格式，没有标准对局元数据。",
}


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def version_bucket(version: str) -> str:
    if version == "unknown":
        return "legacy-trace"
    return version  # beta-1.0-rc4 / beta-1.0-rc9


def parse_log(path: Path) -> dict:
    text = path.read_text(encoding="utf-8", errors="replace")
    m_ver = RE_VERSION.search(text)
    version = m_ver.group(1) if m_ver else "unknown"

    cfg = RE_CONFIG_LINE.search(text)
    cfg_line = cfg.group(0) if cfg else ""
    m_diff = RE_DIFF.search(cfg_line)
    m_result = RE_RESULT.search(text)
    m_exit = RE_EXIT.search(text)
    m_prov = RE_PROV.search(text)
    m_start = RE_START.search(text)
    frames = [int(x) for x in RE_FRAME.findall(text)]

    if m_result:
        outcome = m_result.group(1)
    elif m_exit:
        code = int(m_exit.group(1))
        # 0xC000013A = STATUS_CONTROL_C_EXIT（用户中断），101 = Rust panic
        if code == 3221225786:
            outcome = "INTERRUPTED"
        else:
            outcome = f"EXIT_{code}"
    else:
        outcome = "INCOMPLETE"

    return {
        "source_file": f"runs/{path.name}",
        "archived_file": f"data/matches/{version_bucket(version)}/{path.name}",
        "version": version,
        "difficulty": m_diff.group(1) if m_diff else "n/a",
        "outcome": outcome,
        "exit_code": int(m_exit.group(1)) if m_exit else None,
        "last_frame": max(frames) if frames else 0,
        "started_at": m_start.group(1) if m_start else "n/a",
        "source_sha256": m_prov.group(1) if m_prov else "n/a",
        "exe_sha256": m_prov.group(2) if m_prov else "n/a",
        "log_sha256": sha256_file(path),
        "bytes": path.stat().st_size,
    }


def main():
    logs = []
    for pattern in PATTERNS:
        logs.extend(RUNS.glob(pattern))
    logs = sorted(logs, key=lambda p: p.name)

    records = [parse_log(p) for p in logs]
    if not records:
        print("No match logs found in runs/. Nothing to archive.")
        return

    # 归档：按版本分目录，复制原文件（不改字节）
    buckets = {}
    for rec in records:
        bucket = version_bucket(rec["version"])
        buckets.setdefault(bucket, []).append(rec)
        src = ROOT / rec["source_file"]
        dst_dir = DEST / bucket
        dst_dir.mkdir(parents=True, exist_ok=True)
        dst = dst_dir / src.name
        if not dst.exists() or sha256_file(dst) != rec["log_sha256"]:
            dst.write_bytes(src.read_bytes())

    # INDEX.md：人类可读清单，按版本分组，每局标注版本/难度/结果/帧
    lines = [
        "# 对局记录归档 / Match Archive",
        "",
        "本目录保存 SC2 实机对局日志，按**版本**分目录。日志是 `runs/` 原件的逐字节副本，",
        "未做任何修改；`log_sha256` 可用于核对完整性。版本从日志头部的",
        "`SKYLYN_MATCH_CONFIG version=...` 读取，不依赖文件名。",
        "",
        "重新生成：`python tools/organize_match_archive.py`（幂等，不改动 `runs/` 原件）。",
        "分析对局：`python tools/evaluate_match.py data/matches/<版本>/*.log ...`。",
        "",
    ]
    for bucket in sorted(buckets):
        recs = sorted(buckets[bucket], key=lambda r: r["source_file"])
        wins = sum(1 for r in recs if r["outcome"] == "Victory")
        losses = sum(1 for r in recs if r["outcome"] == "Defeat")
        other = len(recs) - wins - losses
        lines += [
            f"## {bucket}",
            "",
            f"共 {len(recs)} 局：Victory {wins} / Defeat {losses} / 其它 {other}。",
            "",
        ]
        if bucket in BUCKET_NOTES:
            lines += [BUCKET_NOTES[bucket], ""]
        lines += [
            "| 日志 | 版本 | 难度 | 结果 | 结束帧 | 开始时间 | log_sha256(前12) |",
            "|---|---|---|---|---|---|---|",
        ]
        for r in recs:
            name = Path(r["source_file"]).name
            diff = r["difficulty"]
            if diff == "n/a":
                diff_disp = "n/a"
            else:
                # INDEX.md 位于 data/matches/ 下，链接用相对它的路径
                rel_link = Path(r["archived_file"]).relative_to("data/matches").as_posix()
                diff_disp = f"[{diff}]({rel_link})"
            lines.append(
                f"| {name} | {r['version']} | {diff_disp} | {r['outcome']} | "
                f"{r['last_frame']} | {r['started_at']} | `{r['log_sha256'][:12]}` |"
            )
        # 版本溯源：列出该组用到的 source_sha256（应一致）
        sources = sorted({r["source_sha256"] for r in recs if r["source_sha256"] != "n/a"})
        if sources:
            lines += ["", f"源码指纹（source_sha256）：" + ", ".join(f"`{s}`" for s in sources)]
        lines.append("")

    (DEST / "INDEX.md").write_text("\n".join(lines), encoding="utf-8")

    print(f"Archived {len(records)} logs into {len(buckets)} version buckets:")
    for bucket in sorted(buckets):
        print(f"  {bucket}: {len(buckets[bucket])} logs")
    print(f"Index: {DEST / 'INDEX.md'}")


if __name__ == "__main__":
    main()
