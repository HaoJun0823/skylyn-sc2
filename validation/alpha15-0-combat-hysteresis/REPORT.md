# Alpha 15.0 · Combat Target Hysteresis

- Source baseline: shallow-clone HEAD `783613f992bb09119a3758af85fda3b065ea33c7`.
- Reproduction log: `pvp-20261217-134228.log` supplied separately by the user.
- Confirmed: Gateway completed; two distinct Zealots acquired at frames 2498 and 3106.
- Confirmed: both were assigned to defense; repeated approach/rally movement occurred.
- Match result: Defeat; defense later paused `NoMembers`; final roster reports both unavailable.
- Code change: split local target acquisition from wider in-defense target retention.
- Rust regression test added: `approach_retains_visible_target_after_it_leaves_local_acquisition_radius`.
- Python regression suite: 486/486 PASS.
- Rust tests/build: NOT RUN (cargo/rustc/rustfmt unavailable in this environment).
- Frozen research specifications: unchanged.
- This patch reduces one confirmed oscillation mechanism; it does not add an offensive strategy or prove a match win.
