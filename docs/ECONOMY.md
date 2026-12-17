# Alpha 03 / SC2-P02 — persistent Protoss economy

## Scope and design decisions

This increment adds a mineral collection task and integrates it with the
previous one-Probe production task in a single native session. It is not
a full playable Bot. The previous movement mock and Alpha 02 single-action
executable remain available as independent historical experiments.

L1 issues two decisions once: collect minerals continuously within 14
world units of the selected initial Nexus, using the explicitly delegated
initial Probe set; and attempt to acquire one new ready Probe, with a
fixed producer and a 50-mineral, 1-supply budget. Production deadline is
1344 native game loops (~60 seconds at 22.4 loops/s). Mining is an ongoing
service, not a finite task that completes when the mineral bank rises.
No gas, expansion, new worker assignment, construction, combat, or LLM.

`--initial-economy` is the explicit operator grant for this bounded local
autonomous Bot. The initial real owned ready Probes and one ready Nexus
are the permitted actors. New units and reappearing missing units are
not automatically granted authority. Native player takeover is not
supported by this executable. Core revocation/cancellation is exercised
only by test definitions. No new commands are issued after revocation;
existing native orders may continue. Passive Guard means no new action,
not a claim that the previous native order has stopped.

## Responsibility mapping

| Responsibility | Actual code |
|---|---|
| L0 | Native `observe`, `gather_ability`, `economy::eligible_patch`; rule, availability and visible mineral contents |
| L1 | `session::Decision`, one-time scenario selection in `protoss-economy` |
| L2 | `Session` owns grants and exclusive task claims; `Mining` owns members and persistent task state; `Production` owns one-attempt budget and producer |
| L3 | `choose_patch` / `Mining::propose`; each worker chooses within the task's base/radius and retains its local target |
| L4 | `Mining::admit`, `Production::admit`, synchronous `Session::step` dispatch, `NativeSink::invoke` |
| Host | SC2 own-player observation, native ability query, SDK command buffer, later observations |

The two tasks use one observation sequence and one dispatch boundary.
L2 owns both actor assignments; no two active tasks can claim the same
actor. The producer and miners are disjoint. Mining commands have no
mineral cost, so only one spending task is admitted. This is not yet a
general multi-task budget arbiter. L3 has no SDK handle and cannot
create tasks or allocate other workers.

## Actor policy and conservative recovery

Existing orders are never overwritten. A worker with a current gather
order targeting an eligible mineral, or a return order, is left alone.
Return orders do not prove mineral provenance. An unrelated or
out-of-scope busy order is reported, not interrupted. An idle worker
with a currently reported known gather ability can select a visible
neutral nondepleted mineral within the fixed base radius. Candidate
score = squared worker distance + 16 * estimated worker load. The
load term includes observed own workers and already-admitted local
targets; it is a heuristic, not a path cost or a neutral-resource
ownership claim. Tag order breaks ties deterministically.

The worker retains its previous eligible target after interruption.
If that target is depleted or no longer observed, an idle worker may
choose another within the same task. A new attempt requires at least
64 native loops since the last. Three consecutive unconfirmed idle
attempts pause that member; a matching later gather order resets the
consecutive counter. The total count is never reset. Loss or revocation
pauses only that member; no remaining active members pauses the task.
Fixed-base loss pauses the task without replacement. Missing ability,
unavailable ability, no observed patch and busy unrelated order are
distinct transient wait reasons; no assertion of progress is made.
There is no automatic regrant or resume of paused members.

The local target policy does not yet model pathing, cargo-aware recovery,
enemy threats, optimal mineral saturation, speed mining, or worker
transfer to construction. In particular, the 14-unit radius and load
coefficient are chosen engineering defaults, not experimentally tuned.
A radius-eligible patch is not necessarily reachable.

## Evidence and measurement

A local admission and SDK method return are recorded independently.
SDK methods buffer commands; they do not prove native acceptance.
Matching gather orders are observations, not proof of a mineral deposit
or causal attribution. The adapter records the SDK-reported player-wide
cumulative `collected_minerals` score, not the mineral bank. A finite
nondecreasing score difference is descriptive world evidence only;
missing or regressing observations invalidate the difference. The SDK
may default unavailable score data to zero. A zero delta is not proof
of no collection. A positive delta does not identify which worker or
whether AI caused it. No raw action-error association is implemented.

New ready Probe evidence keeps the Alpha 02 semantics: world condition
met, source Nexus attribution UNCONFIRMED. The new Probe stays outside
the granted scope. If starting workers already have native mining orders,
this executable may issue no gather command at all. Their income alone
does not demonstrate L3 autonomy. A native L3 experiment must observe an
initially idle authorized worker (or an authorized worker becoming idle)
and record its selected target, SDK invocation, later order and income.

## Run and reproduce

From the extracted repository:

```sh
cargo test --offline
cargo run --offline
cd host-probe
cargo check --bins
cargo run --bin protoss-economy -- <installed-map-name> --initial-economy
```

Wine: add `--features wine_sc2` before `--`. Use a standard local
melee map and save stdout/stderr, map, SC2 build, SDK resolved commit,
Rust version, game-loop step and replay. End the local game manually;
the executable is not intended to win a match. The Git dependency is
still unpinned: pin the resolved commit and commit Cargo.lock before
formal experiments. No ladder submission or debug commands.

`cargo check --bins` is added to a separate CI job, but the job has not
been executed here. All Rust tests and native compilation remain
UNTESTED. No C1/C2/E1/E2 PASS claims.

## Contract coverage (test definitions)

- AUTH-01/04, ACTOR-02, RES-01/03: fixed grants, one active claim,
  revocation, loss/reappearance, no new-unit implicit grant.
- DEC-02/03, TASK-01/02/03: fixed base, independent production/economy
  commitments, bounded retry, member and task pause, no strategy invention.
- KNOW-03/04/05, ACTOR-04: current visibility and ability evidence,
  local target persistence, legal alternative, distinct block reasons.
- EXEC-03, EFFECT-01/02: SDK call vs observed order vs player-wide income,
  no causal attribution, cancellation and late evidence.
- ASYNC-02: stale and mixed-frame observation rejection, stale local
  intent rejection. No actual concurrent L1/LLM workload is implemented.

These tests cover a bounded subset of the invariants; they are not
exhaustive conformance or measured evidence of architecture superiority.

## Next: SC2-P03

Add a Pylon construction task with explicit budget, native placement
query and builder assignment. Generalize L2 claims to transfer a worker
from mining to construction without dual active tasks. Track in-flight
mining and construction effects, distinguish construction start from
completion, and verify actual supply/power. Extend the shared budget
ledger before allowing multiple spending tasks. Then add Gateway and
Zealot production, combat autonomy, and controlled comparative trials.

## API references

- https://github.com/UltraMachine/rust-sc2
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/unit.rs
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/game_state.rs
- https://raw.githubusercontent.com/UltraMachine/rust-sc2/master/src/score.rs
- https://docs.rs/rust-sc2/latest/rust_sc2/

Public source was inspected for the known API shapes; this is not
compilation against a pinned commit. No external Bot code copied.
SkyLyn v1.0 frozen specification is unchanged.
