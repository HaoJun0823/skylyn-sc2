# SkyLyn-SC2 Beta 1.0 RC9 validation

Baseline: full RC8 CN-compatible source checkpoint. RC9 is a source candidate,
not a verified release. Its actual playability and strength remain unverified.

| Check | Result |
|---|---|
| Python regression | PASS — 518 tests |
| Source metadata / fingerprint | PASS |
| Vendor preservation | PASS — 96 files byte-identical |
| Frozen spec / designated compatibility preservation | PASS — 12 files byte-identical |
| Changed Rust lexical delimiters | PASS — not parsing or compilation |
| Standard match Rust contracts | 99 defined, including 11 RC9 additions; NOT RUN |
| RC9 full-match matrix dry-run schedule | PASS — no native process invoked |
| Cargo / rustc | BLOCKED_MISSING_TOOLCHAIN |
| Native executable / schema-3 receipt | NOT GENERATED |
| Actual Medium/Harder PvP, performance measurements, replay evidence | NOT RUN |

New Rust contracts (authored, not executed): visible ground/air pressure
separation and disappearance; bounded current-risk detour; temporary blocked
objective feedback; bounded continuous scouting; local defense versus global
emergency; alternate current objective after repeated disconnection; budget
posture; actual disjoint L2 fighter counting across frames; prior main-cohort
feedback; actual delegated scout progress; route mismatch rally feedback.

Seven new Python regression tests cover RC9 campaign evidence pairing and
cross-validation, map/build grouping, receipt version and Python gate, matrix
schedule, accounting for unattempted/invalid games, exact build/config
matching, and incomplete manifest preservation. The tests use synthetic
observations and logs, not live gameplay.

Heuristic spatial influences are not true SC2 damage, sight or pathing.
A bounded local search can miss an alternative, current pressure cannot
quantify fogged territory, and native movement may deviate from the selected
waypoint. Parameters have not been calibrated at runtime. Target-side locked
Rust tests, native build, complete standard PvP games and performance evidence
remain required before claiming RC9 is runnable or stronger.
