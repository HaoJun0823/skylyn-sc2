#!/usr/bin/env python3
"""Run the existing core and SDK checks and preserve raw evidence.

Python >= 3.11, standard library only. Does not install tools, start SC2,
modify research specs, or certify SkyLyn conformance.
"""
import argparse
import datetime as dt
import hashlib
import json
import platform
import shutil
import subprocess
import sys
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CHECKS = {
    "core_tests": ["test", "--offline", "--locked"],
    "core_demo": ["run", "--offline", "--locked"],
    "native_compile": ["check", "--locked", "--manifest-path", "host-probe/Cargo.toml", "--bins"],
}

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def source_manifest(root):
    paths = [root / "Cargo.toml", root / "README.md", root / ".gitignore",
             root / "host-probe" / "Cargo.toml"]
    for rel in ("src", "tests", "docs", "tools", "host-probe/src", ".github/workflows"):
        paths.extend(p for p in (root / rel).rglob("*") if p.is_file()
                     and p.suffix in {".rs", ".md", ".json", ".py", ".toml", ".yml", ".yaml"})
    return {p.relative_to(root).as_posix(): digest(p)
            for p in sorted(set(paths)) if p.is_file()}

def execute(name, argv, root, out, timeout):
    log = out / (name + ".log")
    result = {"command": argv, "log": log.name, "exit_code": None}
    start = time.monotonic()
    with log.open("wb") as f:
        f.write(("command: " + json.dumps(argv, ensure_ascii=False) + "\n").encode("utf-8"))
        f.flush()
        if not argv[0]:
            result.update(status="BLOCKED", reason="executable not found")
            f.write(b"BLOCKED: executable not found\n")
        else:
            try:
                proc = subprocess.run(argv, cwd=root, stdout=f, stderr=subprocess.STDOUT,
                                      timeout=timeout, check=False)
                result.update(status="PASS" if proc.returncode == 0 else "FAIL",
                              exit_code=proc.returncode)
            except subprocess.TimeoutExpired:
                result.update(status="BLOCKED", reason="timeout")
                f.write(b"\nBLOCKED: command timeout; inspect any remaining child processes\n")
            except OSError as exc:
                result.update(status="BLOCKED", reason=str(exc))
                f.write(("\nBLOCKED: " + str(exc) + "\n").encode("utf-8", errors="replace"))
    result["elapsed_seconds"] = round(time.monotonic() - start, 3)
    result["sha256"] = digest(log)
    return result

def lock_evidence(root, out):
    locks = {}
    for label, path in (("core", root / "Cargo.lock"),
                        ("native", root / "host-probe" / "Cargo.lock")):
        if not path.is_file():
            locks[label] = {"present": False}
            continue
        copy = out / (label + ".Cargo.lock")
        shutil.copyfile(path, copy)
        info = {"present": True, "file": copy.name, "sha256": digest(copy)}
        try:
            packages = tomllib.loads(copy.read_text(encoding="utf-8")).get("package", [])
            info["rust_sc2_sources"] = [
                {"version": p.get("version"), "source": p.get("source")}
                for p in packages if p.get("name") == "rust-sc2"
            ]
        except (OSError, ValueError) as exc:
            info["parse_error"] = str(exc)
        locks[label] = info
    return locks

def run_validation(root, out, scope="core", timeout=600):
    root, out = Path(root).resolve(), Path(out).resolve()
    # Never overwrite an earlier evidence run.
    out.mkdir(parents=True, exist_ok=False)
    cargo, rustc = shutil.which("cargo"), shutil.which("rustc")
    selected = [name for name in CHECKS if scope == "all"
                or (scope == "core" and name.startswith("core_"))
                or (scope == "native" and name == "native_compile")]
    manifest = source_manifest(root)
    report = {
        "schema": "skylyn-sc2-validation/1",
        "created_utc": dt.datetime.now(dt.timezone.utc).isoformat(),
        "scope": scope,
        "environment": {"platform": sys.platform, "machine": platform.machine(), "python": platform.python_version()},
        "source_sha256": manifest,
        "tools": {
            "cargo": execute("cargo_version", [cargo, "--version"], root, out, 30),
            "rustc": execute("rustc_version", [rustc, "--version"], root, out, 30),
        },
        "checks": {},
        "runtime": {"status": "NOT_RUN", "reason": "SC2 is not launched by this tool"},
        "conformance": "NOT_EVALUATED",
    }
    for name in selected:
        report["checks"][name] = execute(name, [cargo, *CHECKS[name]], root, out, timeout)
    report["locks"] = lock_evidence(root, out)
    report["source_unchanged_during_run"] = manifest == source_manifest(root)
    statuses = [report["checks"][name]["status"] for name in selected]
    # A successful cargo process is evidence for that check only.
    # Source changes during a run invalidate an otherwise successful run.
    if "FAIL" in statuses:
        overall, code = "FAIL", 1
    elif "BLOCKED" in statuses or not report["source_unchanged_during_run"]:
        overall, code = "BLOCKED", 2
    else:
        overall, code = "PASS", 0
    report.update(overall=overall, exit_code=code)
    (out / "report.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n",
                                     encoding="utf-8")
    return report

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scope", choices=("core", "native", "all"), default="core")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--timeout", type=int, default=600, help="seconds per cargo check")
    args = parser.parse_args()
    if args.timeout <= 0:
        parser.error("--timeout must be positive")
    out = args.out or ROOT / "runs" / ("validation-" + dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%S%fZ"))
    try:
        report = run_validation(ROOT, out, args.scope, args.timeout)
    except OSError as exc:
        print(f"Validation evidence could not be written: {exc}", file=sys.stderr)
        return 2
    for name, check in report["checks"].items():
        print(f"{name}: {check['status']}")
    print(f"Overall: {report['overall']} (selected checks only)")
    print(f"Report: {out / 'report.json'}")
    return report["exit_code"]

if __name__ == "__main__":
    raise SystemExit(main())
