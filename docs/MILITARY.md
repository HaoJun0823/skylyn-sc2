# Alpha 05 / SC2-P04 — Powered construction, counted acquisition, future grants

## Scope and L1 scenario policy

This is the next bounded SkyLyn-SC2 experiment, not a complete match-playing
Bot. It retains the Alpha 01–04 entry points and adds `protoss-military`.
All spending and Actor claims remain in the same Session and shared Ledger.
The frozen SkyLyn v1.0 research specification is unchanged.

| Commitment | ID | Fixed / delegated parameters |
|---|---:|---|
| Probe acquisition | 1 | One attempt, initial Nexus, 50 minerals / 1 supply cap |
| Mineral collection | 2 | Initial real ready Probe set, fixed Nexus, 14-unit radius |
| Pylon | 3 | One attempt, 100 minerals, 4–9 units from Nexus |
| Gateway | 4 | One attempt, 150 minerals, 4–13 units from Nexus, selected Pylon power |
| Zealot acquisition | 5 | At most two attempts across explicitly authorized Gateways, 100 minerals / 2 supply per attempt |
| Team roster | 6 | At most two accepted new Zealot tags; passive Guard, no combat task |

These are L1 experimental caps, not hard-coded rule facts. Actual ability
and cost are read from the current native rule data. The default priority
policy is PylonFirst, then Probe, then Gateway, then Zealots. A lower
priority spending task cannot bypass a higher-priority Waiting task.
Mining continues independently. A Gateway may be admitted once the Pylon
is accepted and Probe production is no longer Waiting, subject to the
shared budget and builder eligibility. Probe completion is not a
prerequisite for Gateway construction. There is no strategic substitution,
automatic second Pylon, Warp Gate research, gas collection or attack plan.

The explicit CLI grant `--initial-military` authorizes initial real
ready Probes for the two specified builds and mining, one initial Nexus
for the Probe attempt, the accepted Gateway for the counted Zealot task,
and at most two accepted new Zealot tags for the Team roster. The new
Probe is still not granted. No arbitrary future unit is granted.

## Shared implementation

- `construction::Kind` and internal `BuildView` normalize the same
  construction lifecycle for Pylon and Gateway. Existing Pylon
  `Observation` remains compatible with earlier tests.
- `Session::dispatch_build` uses the same builder transfer, budget
  reservation, validation and native command boundary for both structures.
  `Session::reconcile_build_budget` and `return_build_worker` are shared.
- `military::Production` is the L2 counted task ledger. It is not an
  independent factory AI. L2 directly delegates production to L4.
- `Session::claims`, `grants`, `retired` and `budget::Ledger` remain the
  single effective ownership/authorization and spending path for the
  bounded native experiment. Team membership is metadata, not a claim.
- `military::Observation` provides L0 typed Gateway state, current
  Zealot rule/ability facts, and real ready owned Zealot tags.
- `host-probe/src/bin/protoss-military.rs` supplies L0 native observations
  and L4 native rechecks; it does not issue orders outside `NativeSink`.

## Gateway dependency and evidence

The accepted Pylon tag is the only permitted source for Gateway site
selection. The current observation must contain that ready Pylon and
its positive-radius power source. The candidate center must lie within
the observed source radius minus a conservative 2.2-unit footprint
margin, at least 2.5 units from the Pylon center, and within the L1
base annulus. The native adapter additionally filters visible
footprints and nearby mineral fields, and queries placement with the
selected builder tag. It uses a bounded half-grid candidate search
(up to 24 positions x 8 workers per batch, at most every 16 loops).
The native L4 recheck repeats current power, placement and ability
validation. This is not a proof of complete spatial feasibility or
optimal placement; native SC2 admission remains authoritative.

Pylon and Gateway use the same Waiting -> AwaitingStart -> Warping ->
Completed state machine. New structure evidence requires a previously
unseen real owned tag at the selected site. A Gateway is accepted only
when the same observed structure is complete and natively powered.
It need not increase supply. Builder handoff is independent of final
construction completion. The Pylon's own acceptance remains unchanged.

If the Pylon task fails or its accepted source disappears before Gateway
admission, the dependent task pauses. No replacement source is chosen.
Temporary missing power evidence blocks admission. Once the Gateway
starts, its own progress and powered state determine acceptance.
The completed Gateway may later lose power; no further training is
admitted while unpowered. Already-issued native orders may persist.

## Counted Zealot acquisition

The production goal is two distinct observed ready Zealot acquisitions
associated with bounded attempts at explicitly authorized Gateways. If two
Gateways are authorized and ready, Session can issue both commands in one
observation step. Each Gateway can have at most one unresolved attempt. A
settled Gateway can be used by a later attempt; a failed or quarantined
attempt is not retried automatically. This is not verified factory-specific
causal output.

The primary Gateway must be bound before `bind_additional` can authorize the
single additional facility. Both the military registry and Session boundary
reject a third Gateway, including attempts to pre-bind multiple facilities
while the primary construction dependency is still unresolved.

Each attempt records its ordinal, Gateway tag, admitted frame, rule
cost, SDK-call outcome, matching observed order frame, completion frame,
candidate new tags, and accepted acquisition if any. Before admission, L4
rechecks current Gateway identity, authorization, task claim, readiness,
power, idle state, ability, deadline and L1 budget. L2 reserves resources in
the same ledger used by Probe and construction tasks, with one hold per
`(task, attempt)`. The per-attempt cap times the maximum count bounds total
authorized spending.
Attempt ordinals are task-local and contiguous from one; a no-call consumes
its ordinal even when its hold and facility slot are released.

Acceptance requires a later observed matching train order, then an
order-to-idle transition and exactly one previously unseen ready owned
Zealot candidate observed in that transition, within the attempt/task
deadline. Preexisting or reappearing tags are excluded by the session's
seen-tag history. Candidate overlap or multiple tags quarantines only the
affected attempt; an independent singleton attempt may still settle. If two
Gateways finish in the same observation and their tags cannot be uniquely
matched, both holds remain quarantined. An SDK return or a matching order
alone is not completion. Attribution remains Unconfirmed: another actor
could have produced the observed unit.

After acceptance, only that attempt's hold is reconciled against a fresh
bank; the acquisition is retained, and another eligible Gateway may be
admitted if currently affordable. A new hold has its own attempt identity
and admitted frame. If one Gateway disappears or an attempt expires, that
attempt is quarantined while other independent attempts may proceed. A
definite SDK no-call releases only the corresponding hold. Uncertain attempts
retain their holds. Late new tags after pause/cancel are logged separately,
not counted or granted.

A definite no-call also releases that Gateway's production-slot occupancy.
The Attempt number remains consumed, but the same authorized Gateway may serve
a later still-unused count slot. This does not add retries beyond the original
bounded Attempt count. A quarantined Attempt remains occupied and cannot reuse
its Gateway.
Native action-error counts are logged but not yet correlated to
individual attempts. No guarantee of refund or native cancellation.

Acquired count, currently observed ready count, and authorized roster
count are different. A previously acquired unit disappearing does not
decrement the historical count or trigger replacement. Disappearance
is treated as unavailable, not proven death. This prototype has no
transport/morph identity reconciliation.

## Future-entity grant and Team

`military::Grant` explicitly binds the permitted Gateway task and
Team ID, allows or denies the future Gateway, and limits cumulative
accepted Zealot grants. Only the accepted current ready powered
Gateway can receive the production claim. A previously revoked tag
is never regranted. A newly accepted Zealot may enter the roster only
if the future grant allows it, the tag is not retired, and the
cumulative cap has not been consumed. The cap is not replenished
when members disappear or are revoked.

Each roster member is a separate authorized Actor with passive Guard
activity. No active combat task, team-level native command, or
composite super-Actor exists. Native autonomous game behavior is not
attributed to SkyLyn. Cancelling the production task does not
retroactively revoke already granted members; revocation is separate.
The roster records Guard / Unavailable / Revoked, and no reappearance
resurrects old authority. The native CLI is a bounded one-session
grant, not interactive human takeover.

## Validation and reproducibility

From the extracted `skylyn-sc2/`:

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bins
cargo run --bin protoss-military -- <installed-map-name> --initial-military
```

Wine: add `--features wine_sc2` before `--`. The native executable
targets standard local melee against VeryEasy computer, no debug
commands or ladder submission. End the game manually. Default
deadlines from initial observation: Pylon 2688 loops, Probe 4032,
Gateway 5376, Zealot task 8960, each Zealot attempt 1792 loops.
All are provisional engineering parameters, not optimized timings.

25 new integration test definitions cover dependency, power, budget,
exclusive claims, counted acquisition, ambiguity, future grants,
partial progress, cancellation, unavailable units, and stale or
contradictory observations. Previous test files are retained.
No Rust compiler, Cargo or SC2 runtime is available in the authoring
environment. Tests and native compilation have not been executed.
Static source/ZIP checks are not a substitute. C0 mapping draft;
C1 UNTESTED; C2 BLOCKED; E1/E2 UNTESTED.

The rust-sc2 Git dependency is unpinned. Pin the resolved commit,
retain Cargo.lock, and record Rust/SC2 versions, map, game-step,
stdout/stderr and replay before formal experiments. Current native
API shape was inspected, not compiled. Power margins, placement
snapping, synchronous query latency, ability semantics and observed
order correlation require live verification.

## Next milestone

SC2-P05: assign a bounded explicit defense/rally task to individually
authorized Zealots. Introduce local Actor state, legal visible target
observations, local movement/attack intent, native execution and
effect feedback. Team remains L2 membership, not a composite Actor.
Before adding broader strategy, validate the existing production
chain with native smoke tests and resolve ambiguous spending.
No claim of win rate, performance superiority, or full conformance.

## Public SDK references

- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
  (is_powered, build_progress, abilities, orders, command)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_state.rs
  (psionic_matrix, action_errors, observed player resources)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/bot.rs
  (owned unit groups, visibility, query_placement, resource preparation)
