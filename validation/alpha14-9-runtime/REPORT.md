# Alpha 14.9 · Native Reproducibility Gate

- Python regression: 486/486 PASS.
- Frozen specification hashes: 8/8 PASS.
- New native readiness gate: tests cover missing lock/toolchain, floating toolchain,
  wrong SDK source/revision, unavailable executables, and a fully pinned fixture.
- Actual environment readiness: BLOCKED. `rust-toolchain.toml`, `host-probe/Cargo.lock`,
  `cargo`, and `rustc` are absent.
- Rust compilation: NOT RUN.
- SC2 runtime: NOT RUN.

Cargo validation commands now use `--locked`. The native CI workflow fails closed
before compilation until exact toolchain and dependency lock inputs are committed.
No SDK commit or Cargo.lock was fabricated.
