# Alpha 04 / SC2-P03 — Pylon construction and exclusive Actor handoff

## Scope

The new `protoss-construction` executable combines three persistent
commitments in one Session: mineral collection, one Probe acquisition
attempt, and one Pylon construction attempt. This is a bounded local
experiment, not a complete match-playing Bot. Alpha 01–03 experiments
remain available. No SkyLyn frozen specification changes.

### Explicit scenario policy (L1)

- Fixed initial Nexus; initial real ready owned Probes only.
- Separate operator grants for mining, Probe production, and Pylon
  construction. `--initial-construction` authorizes this bounded scope.
- One Pylon, budget 100 minerals / 0 gas / 0 supply consumption;
  actual cost and ability read from the current game rule data.
- Site delegated within a 4–9 world-unit annulus around the fixed Nexus.
  Keep at least one active miner. Do not interrupt cargo return or
  unrelated orders. The native adapter permits only idle workers or a
  single observed mineral-gather order without reported cargo.
- PylonFirst by default; ProbeFirst is a separately tested policy
  alternative in the core. Pylon deadline 2688 native loops; Probe
  deadline 4032 loops in this executable. These are engineering
  choices for the experiment, not tuned build-order recommendations.
- No new-unit grant, automatic strategic expansion, gas, Gateway,
  combat, or automatic retry of an unconfirmed construction attempt.

## Logical responsibility mapping

| Layer | Code and responsibility |
|---|---|
| L0 | `observe_build`, `pylon_rule`, `eligible_site`: actual rule cost, ability, visible candidates, worker-specific placement query, progress and power facts |
| L1 | `construction::Decision`: goal, fixed base, delegated builder set and placement scope, budget, priority, deadline |
| L2 | `Session`, `budget::Ledger`, `Mining`, `Construction`: one claim per Actor, resource holds, member transfer and task lifecycle |
| L3 | Local site selection inside `Construction::propose`: nearest accepted candidate for the selected builder, deterministic tie-break |
| L4 | `Construction::validate`, shared budget/claim admission, `NativeSink::invoke`: recheck current actor, rule, placement and command |
| Host | SC2 actual placement, order processing, structure progress, player supply cap and power-source observations |

L2 selects a qualified worker from the delegated mining team. L3
selects that worker's local site. L4 validates the chosen site, does
not re-optimize it. No native Unit handles are passed to the core.
The adapter issues at most 128 placement candidates per batch (16
positions x 8 eligible workers), no more often than every 16 loops,
plus a single worker-specific native recheck immediately before a
build call. The bounded candidate search and 2.5-unit mineral clearance
are heuristics, not proof of optimal placement or a full mineral-path
safety analysis. Synchronous native queries are bounded but not
benchmarked; there is no claim of nonblocking high-level concurrency.

## L2 task handoff

```
Mining (Active)
  -> budget + grant + candidate + exclusive handoff
Construction (AwaitingStart)
  -> observe new real Pylon at selected site
Construction (Warping), worker released to Guard
  -> observe worker idle and mining still active and grant valid
Mining (Active), original task ID retained
Construction continues independently -> Completed / Paused
```

`Transferred` is not revoked, paused, or released mining membership.
The mining claim is replaced before the construction SDK invocation.
No gather command is sent to the builder on that frame. Once actual
start is observed, the construction task does not need a builder.
The worker may return to the existing mining task on a later idle
observation; retry-local state is reset, cumulative attempt count is
retained. A busy worker remains in passive Guard until safe handoff.
No automatic return to a cancelled or paused mining task. Loss or
revocation removes the grant; reappearance never reauthorizes it.

On SDK no-call, the builder can return on a later idle observation.
On cancellation or deadline with an unresolved native call, it is
released to passive Guard, but not automatically returned to mining
until later world evidence permits safe handoff. This is conservative
and may strand a worker; no manual reconciliation API is implemented
yet. Cancellation is not a native Stop command or a guaranteed refund.

## Shared spending ledger

The observed bank is not the task budget. Each spending task has an
explicit L1 cap. L2 reserves minerals, gas and supply before admission,
and deducts all outstanding holds from the observed bank. For example,
100 minerals cannot fund both a 100-mineral Pylon and a 50-mineral
Probe in the same callback. With 150 minerals both may be admitted.

A higher-priority Waiting task blocks lower-priority spending until
it is admitted or paused; mining remains independent. This is strict
priority and can delay the lower-priority task even if it could
individually afford its action. After admission, the lower-priority
task can use only unreserved resources.

Holds survive frame changes, cancellation, timeout and revocation
when native spending is uncertain. A definite SDK no-call releases
its hold. A later matching world observation plus observed idle
builder/producer permits conservative reconciliation against the
fresh bank. For Pylon this is a new matching structure, for Probe
the previous new-ready-Probe world condition. This is not proof of
debit attribution or native escrow. A hold can double-count a
resource already debited, or remain indefinitely if evidence is
missing (including a lost builder). This trades throughput for
conservative spending. General transaction IDs, native action-error
correlation, refund and manual reconciliation are future work.

## Construction evidence and acceptance

The state sequence is Waiting -> AwaitingStart -> Warping -> Completed.
Paused and Cancelled preserve attempt and observed evidence. An SDK
return is not native acceptance. Start evidence requires a new
non-placeholder real owned Pylon tag, positive progress, and a center
within 0.25 world units of the admitted site. Baseline tags at admission
are excluded. The same observed tag must remain present.

Acceptance requires, in one observation before or at the deadline:
- that same Pylon is complete;
- a positive-radius observed psionic matrix source with that tag;
- player supply cap at least the admission cap plus the rule-provided
  supply, clamped to the standard melee maximum 200.

Supply cap is a player-wide measurement, not a causal attribution
to this Pylon. Other supply changes can delay or confound acceptance.
`Attribution::Unconfirmed` is retained. No hypothetical future supply
is added to the bank. Late evidence is retained but does not revive a
paused or cancelled construction task. Structure disappearance after
start pauses the task; no replacement is invented. Builder loss after
start does not itself cancel the independently warping structure.

## Reproduce

From extracted `skylyn-sc2/`:

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bins
cargo run --bin protoss-construction -- <installed-map-name> --initial-construction
```

Wine: add `--features wine_sc2` before `--`. Standard local melee,
VeryEasy computer, no debug commands, no ladder submission. End the
local game manually. Preserve stdout/stderr, replay, SC2 build, map,
game-loop step, Rust version, SDK resolved commit and Cargo.lock.
The Git dependency is not pinned. Pin it before formal experiments.
`cargo check --bins` in CI covers all native executables but has not
run in this environment. No Rust compiler or SC2 runtime is available
here. All Rust test definitions, native compilation and game outcomes
remain UNTESTED. Package and source-structure checks are not compilation.

## Research acceptance scenarios

| Scenario | Evidence to collect |
|---|---|
| Bank 50, PylonFirst | Probe waits, mining continues, no premature spending |
| Bank 100, both requests | One Pylon admission, Probe blocked by unreserved budget |
| Bank 150, both requests | Combined holds at most observed bank, distinct Actors |
| Worker transfer | Same task IDs, no dual claim, no gather while AwaitingStart |
| Warp start | New tag and progress, worker can return before completion |
| Completion | Same tag ready, observed power, observed cap |
| Loss/revoke/timeout | No replacement or regrant; uncertain holds retained |
| Placement unknown/rejected | Distinct reasons; no false infeasibility claim |

Compare against a simple centralized scripted baseline only after
native smoke tests pass. Record mineral collection, idle-worker time,
task progress, duplicate commands, unauthorized actions, budget
conflicts, handoff latency, and CPU/step time. A single working Pylon
is a functionality/conformance scenario, not evidence of superiority.
C0 mapping draft; C1 UNTESTED; C2 BLOCKED; E1/E2 UNTESTED.

## Known limitations and next milestone

The runtime still handles one Probe and one Pylon attempt, with no
general multi-order queue, new-unit delegation, actual native takeover,
action-error correlation, recovery from ambiguous spending, or
full spatial/risk reasoning. The fixed candidate set may fail on
unusual maps. SDK visibility/cargo/ability semantics and placement
snapping need native verification. The 200 cap assumption is standard
melee only. The native adapter uses the public upstream API shape,
not a compiled pinned revision.

Next SC2-P04: generalize construction to powered Gateway placement,
add a persistent Zealot production count, and explicitly delegate new
units within a bounded operator grant. Reuse the same shared ledger,
Actor claims and evidence lifecycle. Do not bypass them with a build
script.

## Public API references

- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/bot.rs
  (`query_placement`, visibility and resource helpers)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
  (progress, current ability, cargo, order and command interfaces)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_state.rs
  (power source tags, observed supply, own-player ability query)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_data.rs
  (unit cost and provided supply)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/geometry.rs
  (Point2)
