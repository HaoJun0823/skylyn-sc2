//! SkyLyn-SC2 Alpha 14.6 preview: exact external approval for native adaptive Fleet.
pub mod model;
pub mod production;
pub mod economy;
pub mod session;
pub mod construction;
pub mod budget;
pub mod military;
pub mod military_pool;
pub mod combat;
pub mod operation;
pub mod navigation;
pub mod local_graph;
pub mod portfolio;
pub mod handoff;
pub mod fleet;
pub mod advisory;
pub mod feedback;
pub mod evaluation;
pub mod native_fleet;
pub mod approval;
pub mod supply;
pub mod trace;
pub mod l0;
pub mod l1;
pub mod l2;
pub mod l3;
pub mod l4;
mod mock;

pub use mock::movement_fixture;
use l1::{DecisionId, ReachDecision};
use l2::{Activity, Admission, Ledger, Task};
use l3::Intent;
use l4::{Gateway, Outcome, Receipt};
use model::{ActorId, Authority, Reason, Snapshot};

// The composition root owns the mock host; L0/L1/L3 never receive a
// mutable host reference. No external native command interface is exposed.
pub struct Runtime {
    host: mock::MockHost,
    auth: Authority,
    ledger: Ledger,
    gateway: Gateway,
}

impl Runtime {
    pub fn new(fixture: Snapshot) -> Self {
        Self {
            host: mock::MockHost::new(fixture), auth: Authority::default(),
            ledger: Ledger::default(), gateway: Gateway::default(),
        }
    }

    pub fn snapshot(&self) -> &Snapshot { self.host.snapshot() }
    pub fn task(&self, id: DecisionId) -> Option<&Task> { self.ledger.task(id) }
    pub fn receipts(&self) -> &[Receipt] { self.gateway.receipts() }

    pub fn grant_movement(&mut self, actor: ActorId) -> Result<u64, Reason> {
        if !self.host.snapshot().owned(actor) { return Err(Reason::InsufficientEvidence); }
        Ok(self.auth.grant(actor))
    }

    pub fn revoke(&mut self, actor: ActorId) {
        self.auth.revoke(actor);
        self.reconcile();
    }

    pub fn accept(&mut self, d: ReachDecision) -> Result<Admission, Reason> {
        self.ledger.accept(d, self.host.snapshot(), &self.auth)
    }

    pub fn cancel(&mut self, id: DecisionId) -> bool { self.ledger.cancel(id) }

    pub fn activity(&self, actor: ActorId) -> Option<Activity> {
        self.ledger.activity(actor, self.host.snapshot(), &self.auth)
    }

    pub fn propose(&self, actor: ActorId) -> Result<Option<Intent>, Reason> {
        match self.activity(actor) {
            None => Err(Reason::NotAuthorized),
            // Passive guard only; no unsolicited strategic action.
            Some(Activity::Guard) => Ok(None),
            Some(Activity::Task(id)) => {
                let task = self.ledger.task(id).ok_or(Reason::InactiveTask)?;
                l3::plan(self.host.snapshot(), actor, task)
            }
        }
    }

    pub fn submit(&mut self, intent: Intent) -> Outcome {
        self.gateway.submit(&mut self.host, &self.auth, &self.ledger, intent)
    }

    // Fault injection, only in the mock runtime.
    pub fn reject_next_submission(&mut self) { self.host.reject_next(); }
    pub fn advance(&mut self, apply_effects: bool) {
        self.host.advance(apply_effects);
        self.reconcile();
    }
    pub fn lose_actor(&mut self, actor: ActorId) {
        self.host.lose_actor(actor);
        self.reconcile();
    }

    fn reconcile(&mut self) {
        self.auth.reconcile(self.host.snapshot());
        self.ledger.reconcile(self.host.snapshot(), &self.auth);
    }
}

pub mod match_ai;
pub mod match_strategy;
pub mod match_economy;
pub mod match_composition;
pub mod match_micro;
pub mod match_tactics;
pub mod match_geography;
pub mod match_campaign;
pub mod match_intel;

pub mod match_special;
