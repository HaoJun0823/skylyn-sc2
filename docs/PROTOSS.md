# SkyLyn-SC2 · Protoss first

## Decision

Start with Protoss, not because its full mechanics are trivial, but because
the mineral-only single-base subset avoids larva sharing, worker consumption,
Terran construction occupation and add-on queues. This is a project choice,
not a measured ranking of race difficulty.

Planned first playable subset: Nexus, Probe, Pylon, Gateway, Zealot.
No gas, Warpgate, Chrono Boost, expansion or complex tech in that subset.
Production mechanics and costs come from rules and current observation;
unit IDs identify known mechanism adapters, not a general hardcoded role table.

## Alpha 02 / SC2-P01

First native action slice, NOT the full playable subset. The operator
explicitly authorizes one Probe training attempt using `--train-probe`.
L1 fixes the initial ready Nexus with smallest tag, budget 50 minerals,
zero gas, one supply, deadline 300 observation callbacks after acceptance.
L0 reads Probe rule cost and ability, current Nexus state and available
abilities. L2 holds one task, exclusive producer and one-attempt budget.
L4 rechecks the current observation, task and grant, then allows one
synchronous SDK train call. No separate L3 is needed for factory production.

Acceptance: observe a previously unseen ready owned non-hallucinated Probe
by the deadline. The world goal is deliberately **not** "one Probe proven
produced by the fixed Nexus." An observed new tag does not prove provenance,
even when a matching production order was observed. Attribution remains
UNCONFIRMED. New units are not automatically granted AI control.

SDK method return is not native action acceptance. The SDK may suppress or
reject an action; this version does not correlate raw action errors. No
automatic retry, replacement or resume is permitted after an attempt.
After deadline, evidence can still be recorded but cannot complete the task.
No new native actions are issued after the first attempt. End the local
game manually when the experiment is over; it does not play a full match.

## Run

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bin protoss-slice
cargo run --bin protoss-slice -- <installed-map-name> --train-probe
```

Use a standard melee map, not a scenario that spawns or transforms units.
Save stdout/stderr, SDK commit, Rust version, map, SC2 build and replay.
The Git dependency is not pinned yet; record the resolved revision and
pin it before formal experiments. Wine: add `--features wine_sc2`.

## Mapping and evidence

| Component | Responsibility |
|---|---|
| Native `observe` | Host observation and L0 rule/current capability facts |
| `Decision` | L1 explicit goal, fixed producer, budget and deadline |
| `Production::new/observe/cancel` | L2 persistent single-task record and observed acceptance |
| `Production::propose/admit` | L2 proposal and L4 current admission check |
| `Permit` + native callback | Synchronous SDK invocation; no separate async queue |
| `record_sdk_call` | L4 SDK invocation record, not native acceptance |

New offline tests exercise partial C-A02/A03, C-D02, C-F01/F02,
C-K03, C-S02 and budget/timeout conditions. They are test definitions,
not PASS results. C0 remains a draft; C1 UNTESTED; C2 BLOCKED pending
compile, host execution and raw action feedback. E1/E2 UNTESTED.

Limitations:
- The earlier movement mock and this production slice share the crate but
  do not yet share a unified multi-task/resource ledger. They are never
  active together in the native executable.
- Only one task, one producer, one attempt. No concurrent budget arbitration,
  repeated decision admission, multi-unit partial production or recovery yet.
- CLI is a narrow explicit autonomous-Bot grant, not SC2 human takeover.
  Revocation/cancellation tests are offline; no native runtime input for them.
- SDK availability is used as current evidence; unknown ability data blocks
  action. SDK Git HEAD was not fully inspected or compiled.
- The permit is a local synchronous boundary, not a transferable authority
  token. The current adapter must not retain it across callbacks.
- The world-goal acceptance is limited to newly observed tags. Birth/source
  identity and native action-result association remain to be implemented.
- No worker control, mining, construction, combat, or full game completion.

## Next implementation sequence

P02: explicit continuous mineral-harvesting task; L2 allocates workers;
L3 chooses legal mineral targets; L4 gathers; verify observed resource flow.
P03: build Pylon with placement query, builder assignment and budget;
observe actual construction identity, completion and supply.
P04: build Gateway under actual power constraints; train Zealots; separate
cumulative production, surviving units and assigned units.
P05: assign one persistent defense/attack task to each Zealot, with local
target choice, current capabilities and feedback; retain intent across evasion.
P06: complete a local game and exercise partial results, loss, authorization
and resource conflicts; run controlled comparative evaluation later.

## Sources checked

- User-provided SkyLyn v1.0 `CONTRACTS.md` sections 3–8,
  `INVARIANTS.md`, `CONFORMANCE.md` sections 3 and 5.1.
- https://github.com/UltraMachine/rust-sc2
- https://docs.rs/rust-sc2/latest/rust_sc2/
- https://docs.rs/rust-sc2/latest/rust_sc2/unit/struct.Unit.html
- https://docs.rs/rust-sc2/latest/rust_sc2/bot/struct.Bot.html
- https://docs.rs/rust-sc2/latest/src/rust_sc2/game_data.rs.html

Published docs are 1.1.2, not proof of Git HEAD compatibility.
No third-party Bot implementation copied.
