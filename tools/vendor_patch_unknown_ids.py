#!/usr/bin/env python3
"""
vendor_patch_unknown_ids.py -- make rust-sc2 proto-ID parsing tolerant to
unknown enum values (CN Battle.net client compatibility).

WHY THIS PATCH EXISTS
---------------------
The CN Battle.net SC2 client (game_version 5.0.15.98370) emits ability/unit/
buff/... IDs that are NOT in the vendored rust-sc2 generated enum tables.
Example: AbilityId 4135 (a DummyAbil-range value) appeared in a Protoss vs
Protoss match at ~game loop 1800/6500. The generated table has no 4135.

Upstream rust-sc2 parses proto fields like this:

    AbilityId::from_u32(id).unwrap_or_else(|| panic!("There's no `AbilityId` ..."))

=> an unknown ID crashes the ENTIRE process (Rust panic, exit code 101).
In our two live matches on 2026-12-19 that is exactly what happened: the
bot was playing normally, then died on AbilityId 4135. To the player in the
Battle.net client it looked like the match "ended early / someone won",
but really the controlling process had panicked.

THE FIX
-------
Replace each `unwrap_or_else(|| panic!(...))` with `unwrap_or(<null variant>)`:
an unknown ID degrades to a harmless sentinel instead of killing the process.
The null variants are the enum's real `= 0` member, so they are always valid:

    AbilityId  -> AbilityId::NullNull
    UnitTypeId -> UnitTypeId::NotAUnit
    BuffId     -> BuffId::Null
    UpgradeId  -> UpgradeId::Null
    EffectId   -> EffectId::Null
    Visibility -> Visibility::Hidden

Trade-off: an order/buff/effect with an unrecognized ID is ignored (treated
as null) rather than crashing. For a bot this is strictly better than dying,
and keeps the match running. No game logic in src/ is changed.

This patch is IDEMPOTENT: running it twice leaves files unchanged. Each edit
is tagged inline with `skylyn-cn-compat` so upstream can grep and review it.
Re-apply after any vendor refresh. See docs/CN_COMPAT_PATCH.md for the full
record addressed to upstream maintainers.
"""
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT / "vendor" / "rust-sc2" / "src"
TAG = "skylyn-cn-compat"

# (file, regex matching the panic expression, replacement expression, tag note)
# regex keeps indentation via capture; `_null` is the enum's =0 variant.
RULES = [
    # unit.rs
    ("unit.rs",
     r"UnitTypeId::from_u32\(id\)\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "UnitTypeId::from_u32(id).unwrap_or(UnitTypeId::NotAUnit)",
     "unit type id 0 = NotAUnit"),
    ("unit.rs",
     r"BuffId::from_u32\(\*b\)\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "BuffId::from_u32(*b).unwrap_or(BuffId::Null)",
     "buff id 0 = Null"),
    ("unit.rs",
     r"AbilityId::from_u32\(id\)\s*\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "AbilityId::from_u32(id).unwrap_or(AbilityId::NullNull)",
     "ability id 0 = NullNull (this is the 4135 crash site)"),
    ("unit.rs",
     r"UnitTypeId::from_u32\(id\)\s*\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "UnitTypeId::from_u32(id).unwrap_or(UnitTypeId::NotAUnit)",
     "unit type id 0 = NotAUnit"),
    # action.rs
    ("action.rs",
     r"AbilityId::from_i32\(id\)\s*\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "AbilityId::from_i32(id).unwrap_or(AbilityId::NullNull)",
     "ability id 0 = NullNull"),
    ("action.rs",
     r"AbilityId::from_u64\(id\)\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "AbilityId::from_u64(id).unwrap_or(AbilityId::NullNull)",
     "ability id 0 = NullNull"),
    # game_state.rs
    ("game_state.rs",
     r"AbilityId::from_i32\(id\)\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "AbilityId::from_i32(id).unwrap_or(AbilityId::NullNull)",
     "ability id 0 = NullNull"),
    ("game_state.rs",
     r"EffectId::from_u32\(id\)\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "EffectId::from_u32(id).unwrap_or(EffectId::Null)",
     "effect id 0 = Null"),
    ("game_state.rs",
     r"UpgradeId::from_u32\(\*u\)\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "UpgradeId::from_u32(*u).unwrap_or(UpgradeId::Null)",
     "upgrade id 0 = Null"),
    # pixel_map.rs
    ("pixel_map.rs",
     r"Visibility::from_u8\(\*n\)\s*\.unwrap_or_else\(\|\| panic!\([^\n]*?\)\)",
     "Visibility::from_u8(*n).unwrap_or(Visibility::Hidden)",
     "unknown visibility -> Hidden (safe default)"),
]


def main():
    total_changed = 0
    for fname, pattern, repl, note in RULES:
        path = VENDOR / fname
        text = path.read_text(encoding="utf-8")
        # skip if already patched (idempotent): no panic expr left to match
        new, n = re.subn(pattern, repl, text)
        if n == 0:
            if TAG in text:
                print(f"  = {fname}: already patched, skip")
                continue
            print(f"  ! {fname}: rule matched 0 and no tag -- CHECK pattern")
            continue
        # annotate each replaced line with a trailing comment explaining why
        lines = new.splitlines(keepends=True)
        out = []
        for line in lines:
            if repl in line and TAG not in line:
                nl = "\n" if line.endswith("\n") else ""
                body = line.rstrip("\n")
                line = f"{body}  // {TAG}: {note}. Unknown proto ID -> null, no panic.{nl}"
            out.append(line)
        path.write_text("".join(out), encoding="utf-8")
        total_changed += n
        print(f"  + {fname}: patched {n} site(s) -- {note}")

    # verify no panic-on-id remains
    leftover = []
    for path in VENDOR.glob("*.rs"):
        for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if "unwrap_or_else(|| panic!" in line and "no `" in line:
                leftover.append(f"{path.name}:{i}")
    print(f"\nTotal sites patched this run: {total_changed}")
    if leftover:
        print("WARNING: leftover panic-on-id sites:", leftover)
    else:
        print("OK: no panic-on-unknown-id sites remain.")


if __name__ == "__main__":
    main()
