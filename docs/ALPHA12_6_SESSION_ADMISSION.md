# Alpha 12.6 Session admission and parallel settlement

Session now dispatches one Zealot command per eligible, explicitly authorized
Gateway in a step, bounded by the remaining task attempt count and the shared
mineral, gas, and supply bank. Every admission rechecks the Session claim and
reserves a `(task, attempt)` hold in the same live ledger used by Probe and
construction tasks. A Gateway with an unresolved attempt cannot receive a
second command. A Gateway becomes reusable after its attempt has uniquely
settled.

The primary constructed Gateway must bind first. Only then may Session bind
one additional observed Gateway; a pre-primary additional binding or a third
facility is rejected before any hold or native command can be created.

Each attempt records its own order observation, completion transition,
candidate tags, outcome, and hold. A no-call releases only that attempt's hold.
A definite no-call also releases the Gateway slot for another unused Attempt
number; it consumes its own Attempt and never expands the L1 count bound.
A unique observed unit plus an order-to-idle transition releases only the
matching hold. Ambiguous evidence or facility loss quarantines that attempt
and keeps its hold; independent attempts can still settle. If multiple
Gateways finish in one observation and the tags cannot be uniquely matched,
the system leaves those attempts unresolved instead of inventing a mapping.
Acquisition attribution remains `Unconfirmed`; an SDK return is not native
acceptance or causal proof.

When a Gateway is lost or revoked during a returned attempt, newly observed
Zealots in that attempt's bounded evidence window are retained as candidate
edges for that quarantined attempt. This prevents a peer Gateway's same-step
completion transition from claiming a unit that may belong to the lost
producer. Rust regression coverage includes this simultaneous loss and
peer-completion case; it still requires execution with Cargo.

The standalone `military_pool::ParallelLedger` remains a focused ledger test
fixture. Session's live path uses `budget::Ledger` with attempt-keyed holds so
the Probe/build/military commands still compete from one authoritative bank.

The Native Host now emits trace schema v3; the Python auditor also accepts
legacy v1/v2 logs. Cargo is absent in
the current environment, so Rust compilation, Rust tests, and native SC2 play
remain unverified. The Python regression suite is the executable verification
available here; it does not establish native gameplay behavior.

Legacy v1 replay remains available for non-military modes only. All three
military modes require v2-or-newer Attempt identities. Those identities must begin at one and
increase contiguously per task; release or reconciliation never permits reuse.

In v3, every successful step records cumulative post-step Attempt state plus
the bound Gateways missing from that observation. A Gateway-loss quarantine
must retain its attempt hold and cite a same-step loss record. The auditor can
then distinguish peer reconciliation from bulk release. This is recorded
internal evidence, not independent proof of physical destruction.

The `military-parallel` experiment gate now requires both members of an
observed parallel Attempt set to reconcile later, with at least one release
while its peer hold is still live. Attempt IDs remain permanently consumed
within the trace after reservation. This strengthens logical settlement
evidence; it still does not prove native acceptance or causal production.
