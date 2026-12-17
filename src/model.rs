use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point { pub x: i32, pub y: i32 }

impl Point {
    pub const fn new(x: i32, y: i32) -> Self { Self { x, y } }
    pub fn adjacent(self, other: Self) -> bool {
        (i64::from(self.x) - i64::from(other.x)).abs()
            + (i64::from(self.y) - i64::from(other.y)).abs() == 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement { Ground, Air }

#[derive(Debug, Clone)]
pub struct UnitRule {
    // Fixture rule fact; speed alone does not establish current legality.
    pub movement_speed: f32,
}

#[derive(Debug, Clone)]
pub struct UnitObservation {
    pub type_id: u32,
    pub position: Point,
    pub owned: bool,
    pub movement: Option<Movement>,
    // Explicit fixture observation, not inferred from a unit's name.
    pub move_available: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub frame: u64,
    pub width: i32,
    pub height: i32,
    pub blocked_ground: BTreeSet<Point>,
    pub rules: BTreeMap<u32, UnitRule>,
    pub units: BTreeMap<ActorId, UnitObservation>,
}

impl Snapshot {
    pub fn contains(&self, p: Point) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.width && p.y < self.height
    }
    pub fn owned(&self, id: ActorId) -> bool {
        self.units.get(&id).map_or(false, |u| u.owned)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    InsufficientEvidence,
    UnavailableNow,
    NotAuthorized,
    RuleForbidden,
    NotFound,
    ProvenInfeasible,
    InvalidDecision,
    ConflictingDecision,
    ResourceBusy,
    Stale,
    InactiveTask,
    DuplicateAttempt,
    HostRejected,
}

// The fixture models explicit movement-only delegation. A grant is not
// native SC2 human takeover. Each new grant gets a distinct epoch.
#[derive(Debug, Default)]
pub(crate) struct Authority {
    next: u64,
    grants: BTreeMap<ActorId, u64>,
}

impl Authority {
    pub(crate) fn epoch(&self, actor: ActorId) -> Option<u64> {
        self.grants.get(&actor).copied()
    }
    pub(crate) fn grant(&mut self, actor: ActorId) -> u64 {
        if let Some(epoch) = self.epoch(actor) { return epoch; }
        self.next = self.next.checked_add(1).expect("authority epoch exhausted");
        self.grants.insert(actor, self.next);
        self.next
    }
    pub(crate) fn revoke(&mut self, actor: ActorId) {
        self.grants.remove(&actor);
    }
    pub(crate) fn reconcile(&mut self, s: &Snapshot) {
        self.grants.retain(|actor, _| s.owned(*actor));
    }
}
