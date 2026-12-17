//! Individual route choice. No team-level union of movement capabilities.
use std::collections::{BTreeSet, VecDeque};
use crate::{l0, l1::DecisionId, l2::Task, model::*};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    pub(crate) actor: ActorId,
    pub(crate) task: DecisionId,
    pub(crate) epoch: u64,
    pub(crate) frame: u64,
    pub(crate) next: Point,
}

impl Intent {
    pub fn actor(&self) -> ActorId { self.actor }
    pub fn next(&self) -> Point { self.next }
}

const SEARCH_BUDGET: usize = 4096;

pub(crate) fn plan(
    s: &Snapshot, actor: ActorId, task: &Task,
) -> Result<Option<Intent>, Reason> {
    let u = s.units.get(&actor).ok_or(Reason::InsufficientEvidence)?;
    let goal = task.decision.target;
    if u.position == goal { return Ok(None); }
    let mode = l0::movement(s, actor)?;
    if !s.contains(u.position) { return Err(Reason::InsufficientEvidence); }
    if !l0::legal_cell(s, mode, goal) { return Err(Reason::RuleForbidden); }

    // Each Actor searches independently using shared read-only L0 queries.
    // Queue carries the first step of that actor's candidate route.
    let mut seen = BTreeSet::from([u.position]);
    let mut queue = VecDeque::new();
    for next in l0::neighbors(s, mode, u.position) {
        if seen.insert(next) { queue.push_back((next, next)); }
    }
    let mut examined = 0;
    while let Some((p, first)) = queue.pop_front() {
        if examined >= SEARCH_BUDGET { return Err(Reason::NotFound); }
        examined += 1;
        if p == goal {
            return Ok(Some(Intent {
                actor, task: task.decision.id,
                epoch: *task.epochs.get(&actor).ok_or(Reason::NotAuthorized)?,
                frame: s.frame, next: first,
            }));
        }
        for q in l0::neighbors(s, mode, p) {
            if seen.insert(q) { queue.push_back((q, first)); }
        }
    }
    // Only within the complete bounded fixture graph.
    Err(Reason::ProvenInfeasible)
}
