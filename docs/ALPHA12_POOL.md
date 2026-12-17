# Alpha 12 — producer selection increment

An isolated L2 selection primitive chooses an explicitly authorized, ready,
powered, idle Gateway with confirmed ability availability. It checks the
supplied remaining budget and rotates selection by producer tag.
An unresolved acquisition blocks selection globally to preserve the existing
conservative observation model.

This is not wired into Session or the native adapter. The caller must provide
the authoritative unresolved state and shared budget, and perform admission
and authorization again before dispatch. No parallel training, continuous
production, offensive behavior or native attach is claimed.

Rust compilation and native testing remain required.

## Increment 2
Five Rust unit tests cover rotation, pending acquisition, explicit authority, readiness and budget/rule rejection. These tests are defined but not executed: Cargo is unavailable. Session integration remains pending.

## Increment 3 — Session admission guard
The existing military dispatch now calls the pool selector after legacy
readiness, grant and exclusive claim checks, before budget reservation.
The selector receives only the already bound Gateway and checks unresolved
attempts. The existing ledger still checks actual shared resources.
A disagreement fails closed with the existing Inactive diagnostic.
No new grants, parallel production, or producer switching are enabled.
Rust compilation and integration tests remain unexecuted.

## Increment 4 — binding registry
Production records bound Gateway tags, removes revoked tags, checks membership before admission, and observes the producer recorded in the running attempt. Session intersects the registry with grants, non-retired tags and exclusive claims. Only the original construction dependency can populate the registry; additional binding and switching are not enabled. Rust verification pending.

## Increment 5 — registry lifecycle
Session claim retention and lost-entity classification now use bound_gateways rather than the legacy selected tag. Two Rust tests specify binding and revocation behavior. The second construction task and multi-Gateway authorization remain unimplemented. Rust tests not executed.
