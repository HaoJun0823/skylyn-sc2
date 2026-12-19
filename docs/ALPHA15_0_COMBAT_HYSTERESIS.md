# Alpha 15.0 · Combat Target Hysteresis Patch

## Reproduction source

Based on the user's shallow clone at commit `783613f992bb09119a3758af85fda3b065ea33c7`
and the attached CN PvP run `pvp-20261217-134228.log`.

The run confirms that the production chain completed and acquired two distinct
Zealots (frames 2498 and 3106). Both were enrolled in the defense task. The
combat log then shows repeated alternation between short `Move { toward: enemy }`
approaches and rally-point moves. The match ended in `Defeat`; both roster
entries were eventually `Unavailable`, and the defense task paused with
`NoMembers`. This is not a production failure.

## Root cause addressed

`eligible_enemy` previously served both target acquisition and target
retention. It required the enemy to remain within `local_radius` of the
Zealot. As the Zealot advanced and the enemy moved, a still-visible enemy
could leave that small local radius. The planner then dropped the current
target and selected a rally point. On a later observation the enemy could
again become locally eligible, causing another approach. This created a
target/rally oscillation.

The patch separates the predicates:

- `eligible_enemy`: local-radius acquisition and in-range attack eligibility.
- `retained_enemy`: same visible/ground/targetable/weapon-compatible target,
  still inside the delegated defense boundary, but no local-radius requirement.
- `approach_site` and current-target retention use `retained_enemy`.
- New target acquisition and direct attack remain locally constrained.

This preserves the defense radius and authority boundary; it does not enable
unbounded pursuit or attack-move.

## Regression test

`approach_retains_visible_target_after_it_leaves_local_acquisition_radius`
simulates a Zealot moving toward an enemy that remains inside the defense
area but moves outside the local acquisition radius. The next intent must
continue approaching that same target rather than returning to rally.

## Scope / limitations

This patch addresses one confirmed source-level cause of combat/rally
oscillation. The run also shows that the configured mode is `supply-defense`,
not an offensive strategy. The current defense task is intentionally bounded
to local defense; it does not attack the enemy base or guarantee a win.
The final `Unavailable` states may reflect actual unit loss; the log alone
does not prove a transient observation omission.

The source patch and regression test are prepared, but this environment has
no Rust toolchain, so Rust compilation and the new Rust test were not run.
A fresh CN Attach match is required to verify the behavior in-game.
