# Alpha 12.6 parallel production ledger

The earlier `ParallelLedger` API still demonstrates atomic facility and budget
reservations in isolation. The live Session path now uses the shared
`budget::Ledger`, with a separate `(task, attempt)` hold for every Zealot
command. All such holds reduce the same observed bank as Probe and structure
commands. Reconciliation and no-call release address one attempt at a time.

Session plans up to the remaining authorized attempt count across ready,
powered, idle Gateways. It checks current claims again immediately before each
SDK invocation. Unresolved attempts keep their Gateway occupied. A returned
SDK call does not mean the game accepted the order. Missing, lost, or ambiguous
effect evidence keeps the attempt's budget quarantined; evidence for another
attempt can still settle independently.

The planner can dispatch concurrently, but this source preview does not claim
that native Gateway orders or game effects were verified. Rust compilation,
Rust tests, and a live SC2 match remain blocked by the missing Cargo/runtime
environment.
