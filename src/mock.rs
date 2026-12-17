//! Deterministic test host. No SC2 process or real native commands.
use std::collections::{BTreeMap, BTreeSet};
use crate::model::*;

#[derive(Debug)]
pub(crate) struct MockHost {
    snapshot: Snapshot,
    pending: BTreeMap<ActorId, Point>,
    reject_next: bool,
}

impl MockHost {
    pub(crate) fn new(snapshot: Snapshot) -> Self {
        Self { snapshot, pending: BTreeMap::new(), reject_next: false }
    }
    pub(crate) fn snapshot(&self) -> &Snapshot { &self.snapshot }

    pub(crate) fn reject_next(&mut self) { self.reject_next = true; }

    pub(crate) fn submit(&mut self, actor: ActorId, next: Point) -> Result<(), Reason> {
        if std::mem::take(&mut self.reject_next) { return Err(Reason::HostRejected); }
        self.pending.insert(actor, next);
        // Accepted into the mock queue, not executed.
        Ok(())
    }

    pub(crate) fn advance(&mut self, apply_effects: bool) {
        let pending = std::mem::take(&mut self.pending);
        if apply_effects {
            for (actor, next) in pending {
                if let Some(u) = self.snapshot.units.get_mut(&actor) {
                    if u.owned { u.position = next; }
                }
            }
        }
        self.snapshot.frame = self.snapshot.frame.checked_add(1).expect("frame exhausted");
    }

    pub(crate) fn lose_actor(&mut self, actor: ActorId) {
        self.snapshot.units.remove(&actor);
        self.snapshot.frame = self.snapshot.frame.checked_add(1).expect("frame exhausted");
    }
}

pub fn movement_fixture() -> Snapshot {
    let mut rules = BTreeMap::new();
    // Synthetic rule IDs, deliberately not SC2 unit IDs.
    rules.insert(101, UnitRule { movement_speed: 3.0 });
    rules.insert(202, UnitRule { movement_speed: 4.0 });
    let mut units = BTreeMap::new();
    for (tag, type_id, mode) in [(1, 101, Movement::Ground), (2, 202, Movement::Air)] {
        units.insert(ActorId(tag), UnitObservation {
            type_id, position: Point::new(0, 1), owned: true,
            movement: Some(mode), move_available: Some(true),
        });
    }
    Snapshot {
        frame: 0, width: 5, height: 3,
        blocked_ground: BTreeSet::from([Point::new(2, 1)]),
        rules, units,
    }
}
