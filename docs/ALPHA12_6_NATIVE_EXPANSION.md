# Alpha 12.6 Native Host integration — development history

The earlier `protoss-military` preview already constructed a second Gateway
and one extra Pylon, but dispatched production serially. The current source
adds Session-level parallel attempts, attempt-keyed shared budget holds, and
trace v3 output with Attempt/lost-Gateway snapshots. Run the native experiment with
`python tools/experiment.py --map "YourInstalledMap" --mode military-parallel`.

The deterministic L4 failure path is available as
`python tools/experiment.py --map "YourInstalledMap" --mode military-no-call`.
It suppresses only the first Zealot SDK invocation, requires the same Gateway
to recover under a new Attempt identity, and still requires a fully settled
parallel pair. It does not simulate or prove physical Gateway loss.

The non-injected loss evidence gate is available as
`python tools/experiment.py --map "YourInstalledMap" --mode military-loss`.
It uses normal Native Host behavior and does not hide or destroy a Gateway.
PASS requires v3 trace evidence that a bound Gateway disappeared during a
returned unresolved Attempt, that Attempt retained its hold in `GatewayLost`
quarantine, and a peer Attempt reconciled independently. If the match never
produces this world event, the experiment correctly remains BLOCKED.

The host command now selects `protoss-military`, which emits a complete trace
when the game session reaches initialization. Cargo is unavailable in the
current environment, so the host, SC2 order admission, and live trace remain
unverified. See [validation report](../validation/local-alpha12-6-parallel-runtime/REPORT.md).
