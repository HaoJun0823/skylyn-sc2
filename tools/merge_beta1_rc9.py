#!/usr/bin/env python3
"""
Merge skylyn-sc2-beta-1.0-rc9-cn-checkpoint.zip over E:/Projects/skylyn-sc2.

rc9 is the user's checkpoint built on top of our rc4 + CN compatibility patches
(it already contains vendor Attach patch, 4135 unknown-ID fix, docs, scripts).
We overwrite source with rc9, but never touch local-only assets the archive
does not carry: runs/ (live logs), tools/SC2.4.10.zip, tools/package_for_dev.py,
and the local python protobuf binding.

Idempotent: extracts to a staging dir, copies every archive file over target,
writes an audit manifest, cleans up staging.
"""
import shutil
import zipfile
from pathlib import Path

ZIP = Path(r"G:/Downloads/skylyn-sc2-beta-1.0-rc9-cn-checkpoint.zip")
TARGET = Path(r"E:/Projects/skylyn-sc2")
STAGE = TARGET.parent / "_beta_rc9_stage"
AUDIT = TARGET / "probe_out" / "beta_rc9_merge_audit.txt"

# local-only files we explicitly verify survived (archive does not carry them)
PRESERVE = [
    "tools/SC2.4.10.zip",
    "tools/package_for_dev.py",
    "vendor/sc2-proto/s2client-proto/s2clientprotocol/__init__.py",
]
PRESERVE_DIRS = ["runs"]


def main():
    assert ZIP.exists(), f"missing {ZIP}"
    assert TARGET.exists(), f"missing {TARGET}"

    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)
    with zipfile.ZipFile(ZIP) as z:
        z.extractall(STAGE)
    src_root = STAGE / "skylyn-sc2"
    assert src_root.exists(), "archive missing skylyn-sc2/ root"

    written = []
    for p in sorted(src_root.rglob("*")):
        if p.is_dir():
            continue
        rel = p.relative_to(src_root)
        dst = TARGET / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(p, dst)
        written.append(str(rel).replace("\\", "/"))

    AUDIT.parent.mkdir(parents=True, exist_ok=True)
    lines = [
        "merge source: " + str(ZIP),
        "merge target: " + str(TARGET),
        "files written: " + str(len(written)),
        "preserved local-only:",
    ]
    for rel in PRESERVE:
        q = TARGET / rel
        lines.append("  " + ("OK " if q.exists() else "MISSING ") + rel)
    for d in PRESERVE_DIRS:
        q = TARGET / d
        n = sum(1 for _ in q.rglob("*") if _.is_file()) if q.exists() else 0
        lines.append(f"  {d}/ : {n} files preserved")
    lines.append("")
    lines.append("files written list:")
    lines += ["  " + w for w in written]
    AUDIT.write_text("\n".join(lines), encoding="utf-8")

    shutil.rmtree(STAGE)
    print(f"MERGE OK: {len(written)} files written")
    print("audit:", AUDIT)
    for rel in PRESERVE:
        print("  preserved:", rel, (TARGET / rel).exists())


if __name__ == "__main__":
    main()
