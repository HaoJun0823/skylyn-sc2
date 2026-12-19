# SkyLyn-SC2 Beta 1.0 RC7 validation

Baseline: complete RC6 CN-compatible checkpoint; source checkpoint only.

| Check | Result |
|---|---|
| Python tools regression | PASS — 509 tests |
| Source preflight / fingerprint | PASS |
| Vendor preservation | PASS — all 96 files byte-identical to RC6 |
| Frozen spec / designated compatibility preservation | PASS — 12 files byte-identical |
| Changed Rust source delimiter checks | PASS — lexical check only |
| Unified match Rust contracts | 74 defined, including 10 RC7 additions; NOT RUN |
| Cargo / rustc | BLOCKED_MISSING_TOOLCHAIN |
| Native executable and build receipt | NOT GENERATED |
| Standard PvP matches and Medium/Harder results | NOT RUN |

The RC7 Rust contract additions cover current weapon domain risk, bounded
cooldown and terrain movement, withdrawal/re-entry state, distinct in-range
focus selection, denied calls not reserving a shot, temporary cross-ability
and target conflict claims, cargo/merge/reappearance distinctions, integrated
military/economic recovery policy, cooldown movement continuity and unknown
cooldown not creating a fire claim. They are authored synthetic contracts,
not executed tests.

The two new Python tests verify RC7 same-frame tactical sample pairing,
counter continuity/final totals, recovery classification, and rejection of
malformed evidence while retaining previous-version evaluation behavior.
SDK-returned counts, estimated coverage and observed roster discontinuities
are not hit/damage, combat loss attribution, or wins. The static checks do not
demonstrate Rust type correctness, native compatibility or live game performance.
