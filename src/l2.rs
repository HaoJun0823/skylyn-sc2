//! The sole owner of task records and exclusive actor assignments.
use std::collections::{BTreeMap, BTreeSet};
use crate::{l1::*, model::*};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Paused(Reason),
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission { Created, AlreadyKnown }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity { Guard, Task(DecisionId) }

#[derive(Debug, Clone)]
pub struct Task {
    pub decision: ReachDecision,
    pub status: Status,
    pub observed_arrivals: BTreeSet<ActorId>,
    pub evidence_frame: u64,
    pub(crate) epochs: BTreeMap<ActorId, u64>,
}

#[derive(Debug, Default)]
pub(crate) struct Ledger {
    tasks: BTreeMap<DecisionId, Task>,
    assignments: BTreeMap<ActorId, DecisionId>,
}

impl Ledger {
    pub(crate) fn task(&self, id: DecisionId) -> Option<&Task> {
        self.tasks.get(&id)
    }

    pub(crate) fn accept(
        &mut self, mut d: ReachDecision, s: &Snapshot, auth: &Authority,
    ) -> Result<Admission, Reason> {
        d.actors.sort_unstable();
        if let Some(old) = self.tasks.get(&d.id) {
            return if old.decision == d { Ok(Admission::AlreadyKnown) }
                else { Err(Reason::ConflictingDecision) };
        }
        if d.actors.is_empty() || !s.contains(d.target)
            || d.actors.windows(2).any(|w| w[0] == w[1]) {
            return Err(Reason::InvalidDecision);
        }
        let mut epochs = BTreeMap::new();
        for &actor in &d.actors {
            if !s.owned(actor) { return Err(Reason::InsufficientEvidence); }
            let epoch = auth.epoch(actor).ok_or(Reason::NotAuthorized)?;
            if self.assignments.contains_key(&actor) { return Err(Reason::ResourceBusy); }
            epochs.insert(actor, epoch);
        }
        let id = d.id;
        for &actor in &d.actors { self.assignments.insert(actor, id); }
        self.tasks.insert(id, Task {
            decision: d, status: Status::Running,
            observed_arrivals: BTreeSet::new(), evidence_frame: s.frame, epochs,
        });
        self.reconcile(s, auth);
        Ok(Admission::Created)
    }

    pub(crate) fn activity(
        &self, actor: ActorId, s: &Snapshot, auth: &Authority,
    ) -> Option<Activity> {
        if !s.owned(actor) || auth.epoch(actor).is_none() { return None; }
        Some(self.assignments.get(&actor).copied().map_or(Activity::Guard, Activity::Task))
    }

    fn release(&mut self, id: DecisionId) {
        self.assignments.retain(|_, assigned| *assigned != id);
    }

    pub(crate) fn cancel(&mut self, id: DecisionId) -> bool {
        let Some(t) = self.tasks.get_mut(&id) else { return false; };
        if !matches!(t.status, Status::Running | Status::Paused(_)) { return false; }
        t.status = Status::Cancelled;
        self.release(id);
        true
    }

    pub(crate) fn reconcile(&mut self, s: &Snapshot, auth: &Authority) {
        let mut release = Vec::new();
        for (&id, task) in &mut self.tasks {
            if task.status != Status::Running { continue; }
            // Current observed arrivals, not cumulative production.
            task.observed_arrivals = task.decision.actors.iter().copied()
                .filter(|actor| s.units.get(actor).map_or(false, |u|
                    u.owned && u.position == task.decision.target))
                .collect();
            task.evidence_frame = s.frame;
            let lost = task.decision.actors.iter().any(|a| !s.owned(*a));
            let revoked = task.epochs.iter().any(|(&a, &e)| auth.epoch(a) != Some(e));
            if lost || revoked {
                task.status = Status::Paused(if lost {
                    Reason::InsufficientEvidence
                } else { Reason::NotAuthorized });
                release.push(id);
            } else if task.observed_arrivals.len() == task.decision.actors.len() {
                task.status = Status::Completed;
                release.push(id);
            }
        }
        for id in release { self.release(id); }
    }
}
