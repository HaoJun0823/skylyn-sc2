#!/usr/bin/env python3
"""Check whether the native Rust/SC2 build is reproducibly pinned.

This is a local metadata check only. It does not install a toolchain, resolve
Git dependencies, compile Rust, or launch SC2.
"""
import argparse
import json
import re
import shutil
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SDK_URLS = {
    "git+https://github.com/UltraMachine/rust-sc2",
    "git+https://github.com/UltraMachine/rust-sc2.git",
}
HEX40 = re.compile(r"[0-9a-f]{40}\Z")
EXACT_TOOLCHAIN = re.compile(r"\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?\Z")


def check(root=ROOT):
    root = Path(root)
    errors = []
    toolchain_path = root / "rust-toolchain.toml"
    lock_path = root / "host-probe" / "Cargo.lock"
    manifest_path = root / "host-probe" / "Cargo.toml"

    toolchain = None
    if not toolchain_path.is_file():
        errors.append("rust-toolchain.toml missing")
    else:
        try:
            toolchain = tomllib.loads(toolchain_path.read_text(encoding="utf-8"))
            channel = toolchain.get("toolchain", {}).get("channel")
            if not isinstance(channel, str) or not EXACT_TOOLCHAIN.fullmatch(channel):
                errors.append("toolchain.channel must be an exact x.y.z version, not stable/beta/nightly")
        except (OSError, ValueError) as exc:
            errors.append(f"invalid rust-toolchain.toml: {exc}")

    if not lock_path.is_file():
        errors.append("host-probe/Cargo.lock missing")
        lock = None
    else:
        try:
            lock = tomllib.loads(lock_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as exc:
            errors.append(f"invalid host-probe/Cargo.lock: {exc}")
            lock = None

    sdk = []
    if lock is not None:
        for package in lock.get("package", []):
            if package.get("name") == "rust-sc2":
                source = package.get("source")
                if not isinstance(source, str) or not source.startswith("git+"):
                    errors.append("rust-sc2 lock entry is not a Git source")
                    continue
                url, sep, revision = source.rpartition("#")
                normalized = url.split("?")[0]
                if not sep or normalized not in SDK_URLS or not HEX40.fullmatch(revision):
                    errors.append("rust-sc2 lock entry must contain the exact upstream URL and 40-hex commit")
                sdk.append({"version": package.get("version"), "source": source,
                            "revision": revision if sep else None})
        if len(sdk) != 1:
            errors.append(f"expected exactly one rust-sc2 lock entry, found {len(sdk)}")

    if not manifest_path.is_file():
        errors.append("host-probe/Cargo.toml missing")
    else:
        try:
            manifest = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
            dep = manifest.get("dependencies", {}).get("rust-sc2")
            if not isinstance(dep, dict) or dep.get("git", "").rstrip("/") not in {
                "https://github.com/UltraMachine/rust-sc2",
            }:
                errors.append("host-probe dependency must use the expected rust-sc2 Git repository")
        except (OSError, ValueError) as exc:
            errors.append(f"invalid host-probe/Cargo.toml: {exc}")

    cargo, rustc = shutil.which("cargo"), shutil.which("rustc")
    versions = {}
    for name, executable in (("cargo", cargo), ("rustc", rustc)):
        if executable is None:
            errors.append(f"{name} executable unavailable")
            versions[name] = None
        else:
            result = subprocess.run([executable, "--version"], capture_output=True, text=True, check=False)
            versions[name] = result.stdout.strip() if result.returncode == 0 else None
            if result.returncode != 0:
                errors.append(f"{name} --version failed")

    return {
        "schema": "skylyn-native-readiness/1",
        "status": "PASS" if not errors else "BLOCKED",
        "toolchain_channel": (toolchain or {}).get("toolchain", {}).get("channel"),
        "tool_versions": versions,
        "rust_sc2": sdk,
        "lock_file": str(lock_path.relative_to(root)),
        "errors": errors,
        "scope": "metadata/readiness only; no dependency resolution, compilation, SDK validation, or SC2 runtime",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--require-ready", action="store_true")
    args = parser.parse_args()
    report = check(args.root)
    rendered = json.dumps(report, indent=2, ensure_ascii=False) + "\n"
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(rendered, encoding="utf-8")
    print(rendered, end="")
    return 1 if args.require_ready and report["status"] != "PASS" else 0


if __name__ == "__main__":
    raise SystemExit(main())
