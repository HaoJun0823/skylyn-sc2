//! Explicit strategic choice; no autonomous strategic policy in Alpha 01.
use crate::model::{ActorId, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DecisionId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReachDecision {
    pub id: DecisionId,
    // Fixed participants: L2 may not silently replace them.
    pub actors: Vec<ActorId>,
    // Acceptance: every participant is observed in this cell in one frame.
    pub target: Point,
}

impl ReachDecision {
    pub fn fixed(id: u64, mut actors: Vec<ActorId>, target: Point) -> Self {
        actors.sort_unstable();
        Self { id: DecisionId(id), actors, target }
    }
}
