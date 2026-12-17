"""Prepare a local rust-sc2 checkout for binary map loading.

Does not implement Attach. Refuses unknown source layouts. Never edits Cargo cache.
"""
import argparse
import re
import shutil
from pathlib import Path

PATTERN = re.compile(r'(?m)^([ \t]*)([A-Za-z_]\w*)\.set_map_path\(([^\n;]+)\);[ \t]*$')

def transform(source):
    matches = list(PATTERN.finditer(source))
    if len(matches) != 1:
        raise ValueError("Expected exactly one simple set_map_path statement; inspect SDK manually")
    m = matches[0]
    indent, receiver, expression = m.groups()
    replacement = (
        indent + 'let skylyn_map_file = std::env::var_os("SKYLYN_MAP_FILE")'
        + '.expect("SKYLYN_MAP_FILE must identify a local SC2Map");\n'
        + indent + 'let skylyn_map_bytes = std::fs::read(&skylyn_map_file)'
        + '.expect("Cannot read SKYLYN_MAP_FILE");\n'
        + indent + receiver + '.set_map_data(skylyn_map_bytes);'
    )
    return source[:m.start()] + replacement + source[m.end():]

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("checkout", type=Path, help="Local rust-sc2 source checkout")
    p.add_argument("--project", type=Path, default=Path(__file__).resolve().parents[1])
    a = p.parse_args()
    src = a.checkout.resolve()
    dest = a.project.resolve() / "vendor" / "rust-sc2"
    manifest = a.project.resolve() / "host-probe" / "Cargo.toml"
    if dest.exists():
        p.error("vendor destination already exists; refusing overwrite")
    if not (src / "Cargo.toml").is_file():
        p.error("checkout lacks Cargo.toml")
    candidates = [f for f in (src / "src").rglob("client.rs")
                  if "set_map_path(" in f.read_text(encoding="utf-8")]
    if len(candidates) != 1:
        p.error("unknown SDK layout; no changes made")
    f = candidates[0]
    changed = transform(f.read_text(encoding="utf-8"))
    cargo = manifest.read_text(encoding="utf-8")
    old = 'rust-sc2 = { git = "https://github.com/UltraMachine/rust-sc2" }'
    if cargo.count(old) != 1:
        p.error("unexpected dependency declaration")
    shutil.copytree(src, dest, ignore=shutil.ignore_patterns(".git", "target"))
    (dest / f.relative_to(src)).write_text(changed, encoding="utf-8")
    manifest.write_text(cargo.replace(old, 'rust-sc2 = { path = "../vendor/rust-sc2" }'), encoding="utf-8")
    print("Prepared binary map loading only. Attach and delay still require SDK lifecycle changes.")
    print("Compile and inspect the diff before running. Do not run Managed against an authenticated external client.")

if __name__ == "__main__":
    main()
