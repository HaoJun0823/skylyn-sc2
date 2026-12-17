# CN Rust integration preparation

The existing Rust defense entry now uses Terran instead of Random for its opponent.
The native lifecycle is still Managed; do not mistake this for Attach.

The local SDK preparation tool supports the simple map setter layout reported by
the local experiment. It copies a user-supplied checkout including license files,
replaces the setter with binary map loading from SKYLYN_MAP_FILE, and switches
the host manifest to the local copy. It is intentionally not a complete SDK patch.
The actual SDK source and compiler were unavailable here.

Run `python tools/prepare_cn_sdk.py <local-rust-sc2-checkout>` on a clean project
copy, inspect the diff, and compile. The generated setter uses explicit panic
on missing/unreadable map file; replace with the SDK's actual error propagation
once the resolved SDK is inspected.

Remaining integration: external websocket ownership, fixed port 5000, six-second
configurable delay, correct optional error presence, full existing Bot lifecycle,
and non-destructive disconnect. Do not execute Managed as a substitute for Attach.
The independent Python probe remains the only supplied fixed-port runner.
