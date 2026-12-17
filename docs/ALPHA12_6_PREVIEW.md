# Alpha 12.6 parallel execution preview

Baseline: Alpha 12.6 Session Admission Preview. This revision connects
two-Gateway planning to the shared Session command path, adds attempt-keyed
budget holds, supports independent settlement and per-attempt quarantine, and
extends the emitted audit trace to schema v3 with v1/v2 replay support.

The native host has not been built or exercised in SC2. Cargo is absent here,
so Rust tests are source-only; Python trace and tooling tests are executable.
This is not an Alpha 12.6 acceptance claim or a complete match-playing bot.

Follow-up review: quarantined attempts stay in the complete candidate graph to
prevent a peer from claiming the same unit, and can no longer settle themselves
on a later observation. The trace auditor now requires military-parallel
Zealot calls to carry an attempt ID, match the attempt-keyed hold, and retain
Gateway exclusivity while that hold remains unresolved; a reconciled Gateway
can be reused in the same step. Python fixtures cover both exclusivity and
release behavior. Rust regression coverage for the quarantine invariant remains
unexecuted because the local toolchain is still unavailable. The experiment
runner now blocks `military-parallel` PASS unless a trace records a returned
Zealot call with two simultaneous Attempt holds and later reconciles both
members of the same observed parallel pair. At least one reconciliation must leave its peer
hold unresolved, demonstrating attempt-keyed settlement rather than one bulk
release. The auditor also rejects reused attempt identities and more than two
concurrent holds to match the Session's two-Gateway bound.

The facility registry now enforces that the primary Gateway binds before the
single additional Gateway. This closes a pre-binding path that could otherwise
reserve two "additional" facilities and later admit a third primary. The trace
auditor now also requires task-local Attempt ordinals to start at one and be
contiguous; military modes reject legacy v1 records because they cannot carry
the required Attempt identity.

Trace v3 adds the post-step cumulative Attempt snapshot and the set of bound
Gateways absent from the current observation. The independent auditor ties a
new `quarantined_gateway_lost` state to same-step loss evidence, requires its
hold to remain live, and counts a peer reconciliation separately. Historical
v1/v2 replay remains available, but those schemas cannot provide this new
loss-state evidence.

The latest Session review also covers a returned attempt whose Gateway is
lost or revoked in the same observation that a peer Gateway completes. New
Zealot tags during the lost attempt's bounded evidence window remain in its
quarantined candidate graph, so the peer cannot claim an ambiguous result.
The Rust regression was added but cannot be reported as passing until Cargo
is available.

The producer-pool occupancy check now distinguishes a definite SDK no-call
from unresolved outcomes. A no-call releases both its attempt hold and Gateway
slot while consuming its Attempt number; a peer can continue in the same step,
and the released Gateway can serve a later unused count slot. Quarantined
attempts retain both hold and facility occupancy.

The Native Host now exposes a separate `military-no-call` experiment. It
injects one explicit pre-SDK Zealot no-call, and the audit gate requires the
same Gateway to recover with a new Attempt identity before a parallel pair can
settle. This covers deterministic L4 failure isolation only; actual Gateway
loss remains an SC2 evidence requirement.
