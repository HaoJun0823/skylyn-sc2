#!/usr/bin/env python3
"""Package the shallow clone (source for development) and live-match logs.

Produces two zips under E:/Projects/ :
  1) skylyn-sc2-beta1-dev-<date>.zip  -- source tree from the shallow clone,
     with build artifacts / caches / large archives excluded.
  2) skylyn-sc2-match-logs-<date>.zip -- all real live-match logs from runs/.
"""
import os
import zipfile
from datetime import datetime
from pathlib import Path

SRC = Path(r"E:/Projects/skylyn-sc2-shallow")
RUNS = Path(r"E:/Projects/skylyn-sc2/runs")
OUT_DIR = Path(r"E:/Projects")
DATE = datetime.now().strftime("%Y%m%d-%H%M")

SRC_ZIP = OUT_DIR / f"skylyn-sc2-beta1-dev-{DATE}.zip"
LOG_ZIP = OUT_DIR / f"skylyn-sc2-match-logs-{DATE}.zip"

# exclude patterns for source package (relative posix path)
def src_excluded(rel: str) -> bool:
    r = rel.replace("\\", "/")
    if r.startswith("target/") or "/target/" in r:
        return True
    if r.startswith("host-probe/target/") or "/host-probe/target/" in r:
        return True
    if "__pycache__" in r or r.endswith(".pyc"):
        return True
    if r.endswith(".zip"):          # 3.9G headless archive etc.
        return True
    if r.endswith((".SC2Replay",)):
        return True
    if r.startswith("runs/") or "/runs/" in r:
        return True                 # logs go to the separate zip
    if r == ".git/index.lock":
        return True
    return False


def make_src_zip():
    n = 0
    total = 0
    with zipfile.ZipFile(SRC_ZIP, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for root, dirs, files in os.walk(SRC):
            dirs[:] = [d for d in dirs if d not in (".git", "target", "__pycache__")]
            for f in files:
                p = Path(root) / f
                rel = p.relative_to(SRC).as_posix()
                if src_excluded(rel):
                    continue
                z.write(p, "skylyn-sc2/" + rel)
                n += 1
                total += p.stat().st_size
    return n, total


def make_log_zip():
    n = 0
    total = 0
    with zipfile.ZipFile(LOG_ZIP, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for p in sorted(RUNS.rglob("*")):
            if p.is_file():
                rel = p.relative_to(RUNS.parent).as_posix()
                z.write(p, rel)
                n += 1
                total += p.stat().st_size
    return n, total


def main():
    print("Source package:", SRC_ZIP)
    n, total = make_src_zip()
    print(f"  files={n}  raw={total/1024/1024:.1f} MiB  zip={SRC_ZIP.stat().st_size/1024/1024:.1f} MiB")

    print("Log package:", LOG_ZIP)
    n, total = make_log_zip()
    print(f"  files={n}  raw={total/1024/1024:.1f} MiB  zip={LOG_ZIP.stat().st_size/1024/1024:.1f} MiB")


if __name__ == "__main__":
    main()
