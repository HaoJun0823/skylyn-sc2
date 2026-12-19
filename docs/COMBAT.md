# Alpha 06 / SC2-P05 — Individual Actor defense experiment

## Scope and decisions

This is a bounded native standard-melee experiment, not a match-playing
strategic AI. It extends the Alpha 05 military production chain in the
same Session. The SkyLyn v1.0 frozen research specification is unchanged.
Earlier binaries, core tests, and research-spec hashes are retained.

L1 adds a continuous defense commitment (task 7, Team 6) to the initial
fixed Nexus. The default local experiment uses the following explicit
parameters, selected for engineering coverage, not optimized gameplay.

| Parameter | Value |
|---|---|
| Fixed center | Initial Nexus position |
| Defense radius | 14 map units |
| Rally annulus | 4–8 units |
| Local target radius | 8 units from Actor |
| Target/endpoint margin | 1 unit inside defense radius |
| Approach endpoint distance | At most 4 units from Actor |
| Minimum command interval | 8 game loops |
| No-progress timeout | 112 game loops |
| Defense window | 16000 loops from initial observation |
| Cumulative combat member cap | 2 accepted, authorized Zealots |
| Attempt history cap | 256 per member |

L1 authorizes a defensive duty, not expansion, attack-move, enemy-base
assault, indefinite pursuit, or replacement production. Rally position,
eligible local target, and approach point are delegated parameters.
No health-based retreat policy, charge, kiting, spellcasting, or
cross-race tactical optimization is implemented.

Observable evidence includes the last frame the fixed base was observed
ready, each member's rally arrival, individual command attempts,
matching orders, movement progress and target hit-point reduction.
These are not a proof that a base was successfully defended or that
the AI caused an observed effect. The continuous duty has no fabricated
Completed status: expiry pauses it with Deadline. Base loss pauses it
with BaseUnavailable. A cancelled duty remains cancelled.

## L0: current observations

`combat::Observation` is frame-scoped and contains only typed facts:
real ready owned Zealot positions and orders, current available
Move/Attack/Hold abilities (unknown is distinct from unavailable),
visible target facts, per-Actor weapon compatibility and observed
range, and candidate movement endpoints.

The native adapter uses the current `units.enemy.all` group, not cached
enemies. It filters snapshots, hidden units, blips, placeholders,
flying units, burrowed units and undetected cloaked units, and requires
visible position and observed positive health. This is a conservative
ground-target subset, not complete SC2 targeting semantics. SDK
`can_attack_unit` and `in_range` are rule-derived estimates, not native
acceptance. No hidden-state query or debug command is used.

Candidate endpoints are sampled from a bounded 15x15 grid centered on
the fixed base, filtered by current visibility, static pathability,
defense radius and observed structure/mineral occupancy heuristics.
They are not complete routes, dynamic collision proofs, or proof of
reachability. The native adapter repeats the endpoint and target
checks immediately before calling the SDK. There is no new blocking
native pathing query in the combat loop.

`Session::consistent_combat` requires matching frames, exact agreement
between the ready Zealot set and combat observation Actor keys,
disjoint known own/neutral and enemy tags, finite positions, bounded
endpoint count, and valid attackable/in-range set relationships.
Invalid or stale observations are rejected before dispatch.

## L2: explicit assignment and authority

`Session::enable_defense` is a separate explicit task/grant admission.
The grant authorizes Move, target Attack and Hold for this defense task
only, from the already granted Team roster. The Alpha 05 acquisition
and future-entity grant alone do not confer combat authority.

The same `Session::grants`, `retired`, and `claims` maps remain the
effective authorization and exclusive task assignment path. A member
must be an authorized Guard in the roster, present in current
observations, not retired, and have no existing task claim. L2 assigns
it to task 7; roster metadata becomes Assigned(7). A second member may
join later without replacing the first member's state. The Team ID
itself is never an Actor. The cumulative assignment cap is not
replenished by revocation, loss, or pause.

A member can pause independently. When its claim is released, the
still-authorized roster entry returns to passive Guard; the historical
defense member and attempts remain. It cannot rejoin this task.
Revocation and disappearance remove authority, mark the member
Revoked or Unavailable, and never automatically regrant a reappearing
tag. No active members and no remaining production commitment pauses
the duty. Cancellation/expiry/base loss releases claims without
deleting the history. Production and mining retain their own claims.

## L3: individual local intent

Each active member retains its own rally point, target, observed
order, rally evidence and bounded attempt history. Its local policy:

1. Acquire new targets only when they are visible, eligible ground
   targets inside both the defense radius and the member's local radius.
   A member outside the defense area cannot choose an attack or approach
   target.
2. Once acquired, retain the target while it remains visible, targetable,
   ground-based and inside the delegated defense radius. Retention does
   not require the target to remain inside the local acquisition radius;
   this hysteresis prevents a moving target from disappearing from the
   plan as the Zealot advances. A different eligible target may replace it
   when that alternative is already in range and the retained target is not.
   Rank newly acquired candidates
   by distance, a small observed-health term, in-range preference,
   and a bounded peer-focus advisory term. Peer state is read-only
   advice; no central target allocator or exclusive enemy claim.
3. If the chosen target is in observed weapon range, propose a target
   Attack. Otherwise choose a short eligible point that reduces
   distance to that target. Preserve a still-valid in-flight approach
   rather than continuously changing the endpoint.
4. If no suitable engagement is possible, retain or select a rally
   point in the delegated annulus. Prefer separated rally positions
   using a peer occupancy penalty. If already near it, propose Hold.
   If no rally point is available, Hold is a conservative fallback,
   not a rally success. Native Hold may itself auto-acquire targets.

The L3 policy is deterministic, sequential within the frame, and
advisory with respect to peers. It is not a learned policy, parallel
planner, optimal focus-fire algorithm, or formation solver.

## L4: admission, execution and evidence

The same synchronous `CommandSink` interface is used for mining,
production, construction and `Command::Combat`. Session rechecks
authorization, retired state, exclusive claim and roster assignment.
`Defense::admit` rechecks task/frame, current order, ability and
target/endpoint constraints without selecting a different L3 goal.
NativeSink then rechecks native identity, base, deadline, queue length,
endpoint, target compatibility/range and actual reported ability ID.
It invokes only Move, target Attack or Hold, without queuing.

No command is issued for a foreign or unrecognized order. A native
order matching a previously submitted action is an association, not
proof of origin. The same-frame duplicate is rejected. A matching
active order is not continuously reissued; an idle actor with an
unresolved attempt waits for feedback. No-progress and history caps
pause the member. A definite SDK no-call also pauses it. Unknown
ability and unavailable ability remain different block reasons.

If an associated attack loses its legal target or observed range, or
an associated approach loses its legal endpoint/target, L3 can replace
it with a currently legal approach, rally move or Hold. This safety
replacement may bypass the normal minimum interval, never the
same-frame limit. If the replacement ability is unavailable, try
authorized Hold; if that too is unavailable, report the block.

`Attempt` separates SDK return, matching observed order, and observed
effect. Move evidence is progress toward a point or arrival. Attack
evidence is a reduction in visible target health+shield, not a kill
or proof of damage attribution. Hold evidence requires a matching
Hold order and an observed position change of at most 0.25 units
between samples. All causal attribution is Unconfirmed. An enemy
disappearing is not a kill. A matching order alone is not success.
The most recent effect is retained per attempt; no full replay or
damage attribution system exists.

IMPORTANT: the radius constrains command admission, not a hard
physical geofence. SC2 native pathfinding may detour and a target
Attack may chase between observations. A revoked/cancelled/paused
Actor may retain a native order already issued; this prototype does
not send a new Stop after losing authority, does not prove native
cancellation, and does not guarantee that an old order ends within
the radius. Last observed order and attempt history remain available
for audit. This is a known host/lifecycle gap, not full validation
of spatial confinement or interactive human takeover.

## Run and validation

From extracted `skylyn-sc2/`:

```sh
cargo test --offline
cargo run --offline
cargo check --manifest-path host-probe/Cargo.toml --bins
cd host-probe
cargo run --bin protoss-defense -- <installed-map-name> --initial-defense
```

Wine: add `--features wine_sc2` before `--`. The native scenario uses
local standard melee vs VeryEasy computer and the existing explicit
initial economic/military grants plus the separate combat grant.
No debug spawning, ladder submission, or hidden-state use. End the
game manually. Existing `protoss-military` remains passive Guard
only and rejects the new Combat command.

21 new integration test definitions and 7 new combat unit test
definitions cover grant separation, assignment, member cap, rally,
independent local intent, target visibility/type/range, approach,
command persistence, foreign orders, stale intent, invalid targets,
no-call, timeout, revocation, cancellation, base loss and deadline.
All previous test files remain byte-identical. Existing CI workflows
include offline core tests and native `cargo check --bins`.

Authoring environment has no Rust compiler, Cargo or SC2 client.
Neither core tests nor native compilation/runtime have been executed.
Source/ZIP/manifest checks are not compilation. C0 mapping draft;
C1 UNTESTED; C2 BLOCKED; E1/E2 UNTESTED. The Git dependency is still
unpinned. SDK API shape was inspected from public source, not compiled.
Native adapter duplicates parts of the previous experimental adapter
to keep earlier entry points intact; consolidate after compile and
runtime evidence. The previous unresolved spending-hold limitation
is unchanged. No performance or win-rate claims.

## Public SDK source references

- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
  (visibility, alliance, order, weapon compatibility, range, command)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/bot.rs
  (current enemy group, visibility and static pathability)
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/ids/ability_id.rs
  (Move, Attack and Hold aliases)

## Next milestone

P06 should begin with compilation and live validation of P01–P05,
including order aliases, power placement, spending reconciliation,
path detours, target loss, cancellation and actual native feedback.
Then extend L1 to a bounded full-match strategy, production and
economy expansion, additional unit types, and comparison scenarios.
Do not label a full-match Bot or conformance PASS before evidence.
