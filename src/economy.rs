//! SC2-P02: persistent mineral collection, not a strategic build order.
//! L0 queries and L3 selection are read-only; L2 owns members and lifecycle.
use std::collections::{BTreeMap, BTreeSet};

pub const RETRY_LOOPS: u64 = 64;
pub const MAX_UNCONFIRMED_ATTEMPTS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pos { pub x: f32, pub y: f32 }
impl Pos {
    pub(crate) fn valid(self) -> bool { self.x.is_finite() && self.y.is_finite() }
    pub(crate) fn distance2(self, other: Self) -> f64 {
        let dx = f64::from(self.x) - f64::from(other.x);
        let dy = f64::from(self.y) - f64::from(other.y);
        dx * dx + dy * dy
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order { Idle, Gather(u64), Return, Other }

#[derive(Debug, Clone, Copy)]
pub struct Worker {
    pub pos: Pos,
    // Adapter supplies only ready, owned, real Probes.
    pub order: Order,
    pub gather_available: Option<bool>,
}

#[derive(Debug, Clone, Copy)]
pub struct Patch {
    pub pos: Pos,
    pub visible_neutral_mineral: bool,
    pub contents: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Observation {
    pub frame: u64,
    pub base: Option<(u64, Pos)>,
    pub workers: BTreeMap<u64, Worker>,
    pub patches: BTreeMap<u64, Patch>,
    // Host's player-wide cumulative collection statistic, NOT bank balance.
    pub collected_minerals: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct Decision {
    pub id: u64,
    pub fixed_base: u64,
    pub workers: BTreeSet<u64>,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    InvalidDecision, Unauthorized, Stale, Inactive, BaseUnavailable,
    WorkerUnavailable, NoActiveWorkers, UnknownAbility, AbilityUnavailable,
    NoObservedPatch, BusyOtherOrder, AwaitingFeedback, AttemptsExhausted,
    TargetUnavailable, OutsideScope, SdkNotCalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status { Running, Paused(Block), Cancelled }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberStatus { Active, Transferred, Paused(Block), Released }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Intent {
    pub(crate) task: u64,
    pub(crate) worker: u64,
    pub(crate) target: u64,
    pub(crate) frame: u64,
}

#[derive(Debug, Clone)]
pub struct Member {
    pub status: MemberStatus,
    pub local_target: Option<u64>,
    pub last_attempt: Option<u64>,
    pub last_sdk_returned: Option<bool>,
    pub last_matching_order: Option<u64>,
    pub unconfirmed_attempts: u8,
    pub total_attempts: u64,
    pub last_block: Option<Block>,
}

impl Default for Member {
    fn default() -> Self {
        Self {
            status: MemberStatus::Active, local_target: None,
            last_attempt: None, last_sdk_returned: None,
            last_matching_order: None, unconfirmed_attempts: 0,
            total_attempts: 0, last_block: None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct IncomeEvidence {
    pub baseline: Option<f32>,
    pub latest: Option<f32>,
    pub monotonic: bool,
}
impl IncomeEvidence {
    fn new(value: Option<f32>) -> Self {
        let v = value.filter(|v| v.is_finite() && *v >= 0.0);
        Self { baseline: v, latest: v, monotonic: v.is_some() }
    }
    fn observe(&mut self, value: Option<f32>) {
        let v = value.filter(|v| v.is_finite() && *v >= 0.0);
        if !matches!((self.latest, v), (Some(a), Some(b)) if b >= a) {
            self.monotonic = false;
        }
        self.latest = v;
    }
    pub fn reported_delta(self) -> Option<f32> {
        if !self.monotonic { return None; }
        Some(self.latest? - self.baseline?)
    }
}

// L0: actual observation facts, not "all known minerals on the map."
pub fn eligible_patch(o: &Observation, d: &Decision, tag: u64) -> bool {
    let Some((base, center)) = o.base else { return false; };
    let Some(p) = o.patches.get(&tag) else { return false; };
    base == d.fixed_base && center.valid() && p.pos.valid()
        && d.radius.is_finite() && d.radius > 0.0
        && p.visible_neutral_mineral && p.contents.map_or(false, |n| n > 0)
        && center.distance2(p.pos) <= f64::from(d.radius).powi(2)
}

// L3: an individual worker chooses a local target. The load term is an
// advisory estimate, not an exclusive reservation of a neutral mineral.
// A still-eligible previous target is retained to avoid needless churn.
fn choose_patch(
    o: &Observation, d: &Decision, worker: u64, m: &Member,
    members: &BTreeMap<u64, Member>,
) -> Option<u64> {
    if let Some(tag) = m.local_target.filter(|&t| eligible_patch(o, d, t)) {
        return Some(tag);
    }
    let w = o.workers.get(&worker)?;
    if !w.pos.valid() { return None; }
    let mut load: BTreeMap<u64, usize> = BTreeMap::new();
    for (&tag, observed) in &o.workers {
        if tag == worker { continue; }
        // Observe even nondelegated own workers without taking control.
        let target = match observed.order {
            Order::Gather(t) => Some(t),
            Order::Idle | Order::Return => members.get(&tag)
                .filter(|m| m.status == MemberStatus::Active)
                .and_then(|m| m.local_target),
            Order::Other => None,
        };
        if let Some(t) = target { *load.entry(t).or_default() += 1; }
    }
    o.patches.iter().filter(|(&tag, _)| eligible_patch(o, d, tag))
        .map(|(&tag, patch)| {
            let n = *load.get(&tag).unwrap_or(&0);
            (tag, w.pos.distance2(patch.pos) + 16.0 * n as f64)
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)))
        .map(|(tag, _)| tag)
}

pub struct Mining {
    decision: Decision,
    observation: Observation,
    status: Status,
    members: BTreeMap<u64, Member>,
    income: IncomeEvidence,
}

impl Mining {
    pub(crate) fn new(d: Decision, o: Observation) -> Result<Self, Block> {
        if d.id == 0 || d.fixed_base == 0 || d.workers.is_empty()
            || d.workers.contains(&0) || d.workers.contains(&d.fixed_base)
            || !d.radius.is_finite() || d.radius <= 0.0 {
            return Err(Block::InvalidDecision);
        }
        if !matches!(o.base, Some((tag, p)) if tag == d.fixed_base && p.valid()) {
            return Err(Block::BaseUnavailable);
        }
        if d.workers.iter().any(|t| !o.workers.contains_key(t)) {
            return Err(Block::WorkerUnavailable);
        }
        let members = d.workers.iter().map(|&t| (t, Member::default())).collect();
        let income = IncomeEvidence::new(o.collected_minerals);
        Ok(Self { decision: d, observation: o, status: Status::Running, members, income })
    }
    pub fn id(&self) -> u64 { self.decision.id }
    pub fn status(&self) -> Status { self.status }
    pub fn members(&self) -> &BTreeMap<u64, Member> { &self.members }
    pub fn income(&self) -> IncomeEvidence { self.income }
    pub fn active(&self, tag: u64) -> bool {
        self.status == Status::Running && self.members.get(&tag)
            .map_or(false, |m| m.status == MemberStatus::Active)
    }

    fn pause_if_empty(&mut self) {
        if self.status == Status::Running && !self.members.values()
            .any(|m| m.status == MemberStatus::Active) {
            self.status = Status::Paused(Block::NoActiveWorkers);
        }
    }

    pub(crate) fn observe(&mut self, o: Observation) -> Result<(), Block> {
        if o.frame <= self.observation.frame { return Err(Block::Stale); }
        self.income.observe(o.collected_minerals);
        self.observation = o;
        if self.status != Status::Running { return Ok(()); }
        let o = &self.observation;
        if !matches!(o.base, Some((tag, p)) if tag == self.decision.fixed_base && p.valid()) {
            self.status = Status::Paused(Block::BaseUnavailable);
            for m in self.members.values_mut().filter(|m| m.status == MemberStatus::Active) {
                m.status = MemberStatus::Paused(Block::BaseUnavailable);
            }
            return Ok(());
        }
        for (&tag, m) in &mut self.members {
            if m.status != MemberStatus::Active { continue; }
            let Some(w) = o.workers.get(&tag) else {
                m.status = MemberStatus::Paused(Block::WorkerUnavailable);
                continue;
            };
            // Matching observed order is not native acceptance or a deposit.
            if matches!(w.order, Order::Gather(t) if Some(t) == m.local_target)
                && m.last_attempt.is_some() && m.last_sdk_returned == Some(true) {
                m.last_matching_order = Some(o.frame);
                m.unconfirmed_attempts = 0;
            }
            // Never interrupt an existing order. Only bounded idle retries.
            if w.order == Order::Idle
                && m.unconfirmed_attempts >= MAX_UNCONFIRMED_ATTEMPTS
                && m.last_attempt.map_or(false, |f| o.frame.saturating_sub(f) >= RETRY_LOOPS) {
                m.status = MemberStatus::Paused(Block::AttemptsExhausted);
            }
        }
        self.pause_if_empty();
        Ok(())
    }


    /// L2-only membership extension. Session has already checked the
    /// separate future-worker grant and exclusive claim. The L1 initial
    /// worker set stays unchanged; members is the live task roster.
    pub(crate) fn add_worker(&mut self,tag:u64)->Result<(),Block>{
        if self.status!=Status::Running{return Err(Block::Inactive);}
        if tag==0 || self.members.contains_key(&tag){return Err(Block::Unauthorized);}
        let Some((base,center))=self.observation.base else{return Err(Block::BaseUnavailable);};
        if base!=self.decision.fixed_base || !center.valid(){return Err(Block::BaseUnavailable);}
        let w=self.observation.workers.get(&tag).ok_or(Block::WorkerUnavailable)?;
        if !w.pos.valid() || w.pos.distance2(center)>f64::from(self.decision.radius).powi(2){
            return Err(Block::OutsideScope);
        }
        self.members.insert(tag,Member::default());
        Ok(())
    }

    pub(crate) fn can_transfer(&self, tag: u64) -> bool {
        self.active(tag) && self.members.values().filter(|m| m.status == MemberStatus::Active).count() > 1
    }

    pub(crate) fn transfer(&mut self, tag: u64) -> bool {
        if !self.can_transfer(tag) { return false; }
        if let Some(m) = self.members.get_mut(&tag) {
            m.status = MemberStatus::Transferred;
            true
        } else { false }
    }

    pub(crate) fn return_transferred(&mut self, tag: u64) -> bool {
        if self.status != Status::Running
            || !self.observation.workers.get(&tag).map_or(false, |w| w.order == Order::Idle) {
            return false;
        }
        let Some(m) = self.members.get_mut(&tag) else { return false; };
        if m.status != MemberStatus::Transferred { return false; }
        let total = m.total_attempts;
        *m = Member { total_attempts: total, ..Member::default() };
        true
    }

    pub(crate) fn revoke(&mut self, tag: u64) {
        if let Some(m) = self.members.get_mut(&tag) {
            if matches!(m.status, MemberStatus::Active | MemberStatus::Transferred) {
                m.status = MemberStatus::Paused(Block::Unauthorized);
            }
        }
        self.pause_if_empty();
    }

    pub(crate) fn cancel(&mut self) {
        self.status = Status::Cancelled;
        for m in self.members.values_mut().filter(|m| matches!(m.status, MemberStatus::Active | MemberStatus::Transferred)) {
            m.status = MemberStatus::Released;
        }
    }

    // Shared L0/L4 eligibility; L3 does not acquire command authority.
    fn check_worker(&self, tag: u64) -> Result<Option<&Member>, Block> {
        if !self.active(tag) { return Err(Block::Inactive); }
        let m = self.members.get(&tag).ok_or(Block::Unauthorized)?;
        let o = &self.observation;
        let w = o.workers.get(&tag).ok_or(Block::WorkerUnavailable)?;
        match w.order {
            Order::Gather(t) if eligible_patch(o, &self.decision, t) => return Ok(None),
            Order::Return => return Ok(None), // do not assume mineral provenance
            Order::Idle => {},
            _ => return Err(Block::BusyOtherOrder),
        }
        if !w.pos.valid() { return Err(Block::WorkerUnavailable); }
        if m.last_attempt.map_or(false, |f| o.frame.saturating_sub(f) < RETRY_LOOPS) {
            return Err(Block::AwaitingFeedback);
        }
        if m.unconfirmed_attempts >= MAX_UNCONFIRMED_ATTEMPTS {
            return Err(Block::AttemptsExhausted);
        }
        match w.gather_available {
            None => Err(Block::UnknownAbility),
            Some(false) => Err(Block::AbilityUnavailable),
            Some(true) => Ok(Some(m)),
        }
    }

    pub(crate) fn propose(&self, tag: u64) -> Result<Option<Intent>, Block> {
        let Some(m) = self.check_worker(tag)? else { return Ok(None); };
        let target = choose_patch(&self.observation, &self.decision, tag, m, &self.members)
            .ok_or(Block::NoObservedPatch)?;
        Ok(Some(Intent {
            task: self.decision.id, worker: tag, target, frame: self.observation.frame,
        }))
    }

    // L4 gate, called only inside Session's synchronous dispatch boundary.
    // Recheck current eligibility; do not re-optimize the L3 choice here.
    pub(crate) fn admit(&mut self, i: Intent) -> Result<(), Block> {
        if i.frame != self.observation.frame || i.task != self.decision.id {
            return Err(Block::Stale);
        }
        if self.check_worker(i.worker)?.is_none() { return Err(Block::BusyOtherOrder); }
        if !eligible_patch(&self.observation, &self.decision, i.target) {
            return Err(Block::TargetUnavailable);
        }
        let m = self.members.get_mut(&i.worker).ok_or(Block::Unauthorized)?;
        m.local_target = Some(i.target);
        m.last_attempt = Some(i.frame);
        m.last_sdk_returned = None;
        m.last_matching_order = None;
        m.unconfirmed_attempts += 1;
        m.total_attempts = m.total_attempts.saturating_add(1);
        Ok(())
    }

    pub(crate) fn record_call(&mut self, i: Intent, called: bool) {
        if let Some(m) = self.members.get_mut(&i.worker) {
            if m.last_attempt == Some(i.frame) {
                m.last_sdk_returned = Some(called);
                if !called { m.last_block = Some(Block::SdkNotCalled); }
            }
        }
    }

    pub(crate) fn record_block(&mut self, tag: u64, block: Option<Block>) {
        if let Some(m) = self.members.get_mut(&tag) { m.last_block = block; }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    fn obs(frame: u64) -> Observation {
        Observation {
            frame, base: Some((9, Pos { x: 0.0, y: 0.0 })),
            workers: BTreeMap::from([(1, Worker {
                pos: Pos { x: 0.0, y: 0.0 }, order: Order::Idle, gather_available: Some(true),
            })]),
            patches: BTreeMap::from([(20, Patch {
                pos: Pos { x: 3.0, y: 0.0 }, visible_neutral_mineral: true, contents: Some(100),
            })]),
            collected_minerals: Some(0.0),
        }
    }
    fn mining() -> Mining {
        Mining::new(Decision {
            id: 2, fixed_base: 9, workers: BTreeSet::from([1]), radius: 14.0,
        }, obs(0)).unwrap()
    }

    #[test]
    fn delayed_local_intent_is_rejected_at_admission() {
        let mut m = mining();
        let i = m.propose(1).unwrap().unwrap();
        m.observe(obs(1)).unwrap();
        assert_eq!(m.admit(i), Err(Block::Stale));
        assert_eq!(m.members()[&1].total_attempts, 0);
    }

    #[test]
    fn revoked_member_cannot_admit_old_intent() {
        let mut m = mining();
        let i = m.propose(1).unwrap().unwrap();
        m.revoke(1);
        assert_eq!(m.admit(i), Err(Block::Inactive));
        assert_eq!(m.members()[&1].total_attempts, 0);
    }

    #[test]
    fn l4_rechecks_target_and_prevents_same_frame_duplicate() {
        let mut m = mining();
        let i = m.propose(1).unwrap().unwrap();
        let mut invalid = i;
        invalid.target = 999;
        assert_eq!(m.admit(invalid), Err(Block::TargetUnavailable));
        m.admit(i).unwrap();
        assert_eq!(m.admit(i), Err(Block::AwaitingFeedback));
        assert_eq!(m.members()[&1].total_attempts, 1);
    }
}
