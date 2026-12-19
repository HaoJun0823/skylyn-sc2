#!/usr/bin/env python3
"""
Merge skylyn-sc2-beta-1.0-rc4.zip over E:/Projects/skylyn-sc2.

Idempotent. Preserves local-only assets that the archive does not carry:
  - runs/ (live match logs + validation snapshots)
  - tools/SC2.4.10.zip (3.9G official headless archive)
  - vendor/sc2-proto/s2client-proto/s2clientprotocol/__init__.py (local python binding)

Strategy: extract archive into a staging dir, then copy every file into the
target, overwriting. Local-only assets are never touched. A manifest of what
was written is saved for audit.
"""
import os
import shutil
import zipfile
import hashlib
from pathlib import Path

ZIP = Path(r"G:/Downloads/skylyn-sc2-beta-1.0-rc4.zip")
TARGET = Path(r"E:/Projects/skylyn-sc2")
STAGE = TARGET.parent / "_beta_rc4_stage"
PREFIX = "skylyn-sc2/"
AUDIT = TARGET / "probe_out" / "beta_rc4_merge_audit.txt"

# local-only relative paths (from zip root) to preserve verbatim
PRESERVE = [
    "tools/SC2.4.10.zip",
    "vendor/sc2-proto/s2client-proto/s2clientprotocol/__init__.py",
]
PRESERVE_DIRS = ["runs"]


def main():
    assert ZIP.exists(), f"missing {ZIP}"
    assert TARGET.exists(), f"missing {TARGET}"

    # 1) stage: clean extract
    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)
    with zipfile.ZipFile(ZIP) as z:
        z.extractall(STAGE)
    src_root = STAGE / "skylyn-sc2"
    assert src_root.exists(), "archive missing skylyn-sc2/ root"

    # 2) copy archive -> target, overwrite. Skip nothing (archive is authoritative
    #    for every file it carries); local-only files are simply not in archive.
    written = []
    for p in sorted(src_root.rglob("*")):
        if p.is_dir():
            continue
        rel = p.relative_to(src_root)
        dst = TARGET / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(p, dst)
        written.append(str(rel).replace("\\", "/"))

    # 3) audit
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

    # 4) cleanup stage
    shutil.rmtree(STAGE)

    print(f"MERGE OK: {len(written)} files written")
    print("audit:", AUDIT)
    for rel in PRESERVE:
        print("  preserved:", rel, (TARGET / rel).exists())


if __name__ == "__main__":
    main()
