# Alpha 12.7 — Local verification record

This directory records the actual work-environment checks, not a live SC2 match.

| Check | Status |
|---|---|
| Python tools regression suite | PASS — 83 tests executed |
| Frozen specification SHA-256 (8 files from uploaded skylyn.zip) | PASS — exact matches |
| Synthetic v4 combined-defense replay | PASS — internal trace checks only |
| Synthetic v4 isolated overlapping loss replay | PASS — internal trace checks only |
| Synthetic invalid loss-window replay | FAIL — expected rejection |
| Rust source test definitions | 204 defined, not executed |
| Cargo core tests and demo | BLOCKED — cargo unavailable |
| Native host compilation | BLOCKED — cargo unavailable |
| Native experiment military-defense | BLOCKED at preflight, runtime NOT_RUN |
| C0/C1/C2/E1/E2 | mapping draft / UNTESTED / BLOCKED / UNTESTED / UNTESTED |

Sources and environment are recorded in report.json. Native experiment
uses an explicitly unconfigured placeholder map, never launches SC2,
and is not an evidence run. JSON replay files labeled synthetic are
constructed fixtures, not observations from the original game.

The supplied loss-evidence-v3 archive contained source and prior blocked
validation reports, not a native loss match. Historical validation is
retained intact; only this directory describes the current revision.
