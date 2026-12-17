# Alpha 11 preview: CN host baseline

This is an independent protocol baseline, not a Rust host integration.
Start the authenticated CN client using the previously successful launch context:
`-sso=1 -listen 127.0.0.1 -port 5000 -launch -uid s2_cn`.
Do not share authentication tokens.

Install Python dependencies: `pip install s2clientprotocol websocket-client protobuf==3.20.3`.
Run `python tools/cn_host.py --map "D:/Maps/AbyssalReefLE.SC2Map"`.
The map must be a locally available standard melee map; the example path is not guaranteed.
The script sends map_data only, waits six seconds by default, and checks optional
error presence. It never sends unit commands, launches, kills or resets the client.
Restart the client normally between runs. Logs can be large.
A PASS means only that the native protocol advanced the requested number of loops.
No SkyLyn combat or Rust integration is tested.

Rust integration remains pending: inspect the actual resolved rust-sc2 revision,
vendor it with its license, add an attach-only entry point preserving the Bot lifecycle,
use map_data and configurable delay, check error presence, and ensure process ownership
is not assumed. Run existing Rust tests and trace audit before measuring combat.
