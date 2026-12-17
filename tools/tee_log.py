"""Echo stdin to stdout AND save it to a timestamped log file (live tee).

Usage:
    python tools/tee_log.py <log_dir> <prefix>

Reads lines from stdin, prints each line to stdout in real time, and writes
the same line to <log_dir>/<prefix>-YYYYmmdd-HHMMSS.log. The full path of
the newest log is always written to <log_dir>/LAST_LOG.txt so callers can
find it. Keeps all its own messages ASCII to stay safe in GBK cmd windows.
"""
import sys
from datetime import datetime
from pathlib import Path


def main():
    if len(sys.argv) < 3:
        print("Usage: tee_log.py <log_dir> <prefix>", file=sys.stderr)
        sys.exit(2)
    log_dir = Path(sys.argv[1])
    prefix = sys.argv[2]
    log_dir.mkdir(parents=True, exist_ok=True)

    stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
    path = log_dir / f"{prefix}-{stamp}.log"
    (log_dir / "LAST_LOG.txt").write_text(str(path), encoding="utf-8")

    print(f"[log] writing to: {path}", flush=True)
    with open(path, "w", encoding="utf-8", errors="replace") as fh:
        fh.write(f"# prefix={prefix} started={datetime.now().isoformat()}\n")
        fh.flush()
        for line in sys.stdin:
            sys.stdout.write(line)
            sys.stdout.flush()
            fh.write(line)
            fh.flush()
    print(f"[log] saved: {path}", flush=True)


if __name__ == "__main__":
    main()
