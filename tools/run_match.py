#!/usr/bin/env python3
"""Run one standard match, preserve its unique full log and actual exit code."""
import argparse
import datetime
import json
import pathlib
import subprocess
import sys
import uuid
from match_preflight import ROOT, RECEIPT, verify_receipt

def run_command(command, logs, *, echo=True, provenance=None):
    logs = pathlib.Path(logs)
    logs.mkdir(parents=True, exist_ok=True)
    stamp = datetime.datetime.now().strftime("%Y%m%d-%H%M%S")
    path = logs / f"match-{stamp}-{uuid.uuid4().hex[:12]}.log"
    rc = 125
    child = None
    # Exclusive creation prevents a retry from overwriting the original outcome.
    with path.open("x", encoding="utf-8", errors="replace", buffering=1) as stream:
        (logs / "LAST_LOG.txt").write_text(str(path.resolve()), encoding="utf-8")
        def emit(line):
            stream.write(line if line.endswith("\n") else line + "\n")
            if echo:
                print(line.rstrip("\n"), flush=True)
        emit(f"# standard_match process_start={datetime.datetime.now().isoformat()}")
        if provenance:
            emit(f"SKYLYN_MATCH_PROVENANCE source_sha256={provenance['source_sha256']} exe_sha256={provenance['exe_sha256']}")
        try:
            child = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                     text=True, encoding="utf-8", errors="replace")
            assert child.stdout is not None
            for line in child.stdout:
                emit(line)
            rc = child.wait()
        except KeyboardInterrupt:
            rc = 130
            if child is not None:
                child.terminate()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
            emit("# interrupted by operator")
        except OSError as exc:
            emit(f"# launch_or_io_error={exc}")
            if child is not None and child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()
        finally:
            if child is not None and child.stdout is not None:
                child.stdout.close()
            emit(f"SKYLYN_MATCH_PROCESS exit_code={rc}")
    return rc, path

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=pathlib.Path, required=True)
    parser.add_argument("--logs", type=pathlib.Path, required=True)
    parser.add_argument("--map", required=True)
    parser.add_argument("--difficulty", default="medium",
                        choices=("veryeasy","easy","medium","mediumhard","hard","harder","veryhard"))
    args = parser.parse_args()
    valid, reason=verify_receipt(ROOT,args.exe.resolve())
    if not valid:
        print(f"[ERROR] RC4 build receipt invalid: {reason}. Run match_preflight.py --build.",file=sys.stderr)
        return 2
    code, path = run_command([str(args.exe.resolve()), args.map, args.difficulty], args.logs, provenance=json.loads((ROOT/RECEIPT).read_text(encoding="utf-8")))
    print(f"[log] saved: {path}", flush=True)
    return code if code >= 0 else 128 - code

if __name__ == "__main__":
    sys.exit(main())
