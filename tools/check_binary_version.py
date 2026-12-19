#!/usr/bin/env python3
"""Check an executable's --version output equals the expected string.

Why this exists: the original bat used `findstr /x /c:"..."`, but Windows
findstr treats a trailing LF (from Rust println!) as an incomplete line and
fails to match. Using Python + str.strip() removes CR/LF regardless of flavor.
Exit 0 = version OK, exit 1 = stale/invalid (prints reason to stdout).
"""
import subprocess
import sys

EXPECTED = "skylyn-sc2 beta-1.0-rc4"


def main() -> int:
    if len(sys.argv) < 2:
        print("VERSION_CHECK fail: missing exe path")
        return 1
    exe = sys.argv[1]
    try:
        p = subprocess.run([exe, "--version"], stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT, timeout=15)
    except Exception as e:
        print(f"VERSION_CHECK fail: cannot run exe: {e}")
        return 1
    # read as bytes then decode leniently; strip removes both \r and \n
    text = p.stdout.decode("utf-8", "replace").strip()
    if text == EXPECTED:
        print(f"VERSION_CHECK pass: {text}")
        return 0
    print(f"VERSION_CHECK fail: expected '{EXPECTED}', got '{text}'")
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
