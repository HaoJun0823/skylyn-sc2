# SkyLyn-SC2 Beta 1.0 RC8 validation

Baseline: complete RC7 CN-compatible checkpoint; source checkpoint only.

| Check | Result |
|---|---|
| Python tools regression | PASS — 511 tests |
| Source preflight / fingerprint | PASS |
| Vendor preservation | PASS — all 96 files byte-identical to RC7 |
| Frozen spec / designated compatibility preservation | PASS — 12 files byte-identical |
| Changed Rust source delimiter checks | PASS — lexical only |
| Unified match Rust contracts | 88 defined, including 14 RC8 additions; NOT RUN |
| Cargo / rustc | BLOCKED_MISSING_TOOLCHAIN |
| Native executable / build receipt | NOT GENERATED |
| Standard PvP matches and Medium/Harder results | NOT RUN |

The new Rust contracts are authored synthetic tests, not executed tests. They cover
public-grid routing through a wall opening, known static disconnection versus
unknown pathing, route delegation, local height preference, weighted and
deduplicated intelligence, observation invalidation, reachability and resource
survey evidence, stale-production scouting and preference, growth response,
exclusive defense cohorts, and safe scouting scope. Two new Python regression
tests exercise paired same-frame RC8 intelligence logs and reject contradictory
or incomplete evidence while retaining prior version behavior.

Grid costs and evidence weights are heuristic proxies. Static checks and Python
tests do not demonstrate Rust compilation, native SDK compatibility, fog
visibility fidelity in live matches, performance, combat results, or increased
win rate.
