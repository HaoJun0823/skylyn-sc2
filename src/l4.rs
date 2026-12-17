//! One logical admission path for all mock commands.
use std::collections::BTreeMap;
use crate::{l0, l2::{Activity, Ledger, Status}, l3::Intent, mock::MockHost, model::*};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome { AcceptedByMock, Rejected(Reason) }

#[derive(Debug, Clone)]
pub struct Receipt {
    pub frame: u64,
    pub intent: Intent,
    pub outcome: Outcome,
}

#[derive(Debug, Default)]
pub(crate) struct Gateway {
    attempted: BTreeMap<ActorId, u64>,
    receipts: Vec<Receipt>,
}

impl Gateway {
    pub(crate) fn receipts(&self) -> &[Receipt] { &self.receipts }

    pub(crate) fn submit(
        &mut self, host: &mut MockHost, auth: &Authority, ledger: &Ledger, intent: Intent,
    ) -> Outcome {
        let frame = host.snapshot().frame;
        let outcome = match self.check(host.snapshot(), auth, ledger, &intent) {
            Err(reason) => Outcome::Rejected(reason),
            Ok(()) => {
                self.attempted.insert(intent.actor, frame);
                match host.submit(intent.actor, intent.next) {
                    Ok(()) => Outcome::AcceptedByMock,
                    Err(reason) => Outcome::Rejected(reason),
                }
            }
        };
        self.receipts.push(Receipt { frame, intent, outcome: outcome.clone() });
        outcome
    }

    fn check(
        &self, s: &Snapshot, auth: &Authority, ledger: &Ledger, i: &Intent,
    ) -> Result<(), Reason> {
        if auth.epoch(i.actor) != Some(i.epoch) { return Err(Reason::NotAuthorized); }
        if i.frame != s.frame { return Err(Reason::Stale); }
        if !s.owned(i.actor) { return Err(Reason::InsufficientEvidence); }
        if ledger.activity(i.actor, s, auth) != Some(Activity::Task(i.task)) {
            return Err(Reason::InactiveTask);
        }
        let task = ledger.task(i.task).ok_or(Reason::InactiveTask)?;
        if task.status != Status::Running || task.epochs.get(&i.actor) != Some(&i.epoch) {
            return Err(Reason::InactiveTask);
        }
        let u = s.units.get(&i.actor).ok_or(Reason::InsufficientEvidence)?;
        let mode = l0::movement(s, i.actor)?;
        if !u.position.adjacent(i.next) || !l0::legal_cell(s, mode, i.next) {
            return Err(Reason::RuleForbidden);
        }
        if self.attempted.get(&i.actor) == Some(&s.frame) {
            return Err(Reason::DuplicateAttempt);
        }
        Ok(())
    }
}
