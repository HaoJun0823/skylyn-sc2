//! SC2-P01/P06b: one-shot or explicitly bounded sequential Probe acquisition.
//! World acquisitions are not confirmed causal factory output.
//! The same ledger is exercised by offline tests and the native adapter.
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cost {
    pub minerals: u32,
    pub gas: u32,
    pub supply: f32,
}

impl Cost {
    pub(crate) fn valid(self) -> bool { self.supply.is_finite() && self.supply >= 0.0 }
    pub(crate) fn checked_add(self, other:Self)->Option<Self>{
        if !self.valid() || !other.valid(){return None;}
        let sum=Self{minerals:self.minerals.checked_add(other.minerals)?,
            gas:self.gas.checked_add(other.gas)?,supply:self.supply+other.supply};
        sum.valid().then_some(sum)
    }
    pub(crate) fn fits(self, budget: Self) -> bool {
        self.valid() && budget.valid() && self.minerals <= budget.minerals
            && self.gas <= budget.gas && self.supply <= budget.supply
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub cost: Cost,
    pub available: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Nexus {
    pub tag: u64,
    pub ready: bool,
    pub idle: bool,
    pub train_probe_available: Option<bool>,
    pub probe_order_observed: bool,
}

#[derive(Debug, Clone)]
pub struct Observation {
    // Monotonic observation sequence, not a native game-loop timestamp.
    pub frame: u64,
    pub resources: Cost,
    pub probe_rule: Option<Rule>,
    pub nexus: Option<Nexus>,
    pub ready_probes: BTreeSet<u64>,
}

/// L1: explicit goal, fixed permitted producer, budget and deadline.
/// Goal = observe one previously unseen ready owned Probe.
/// It does not assert that this Probe was produced by the specified Nexus.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decision {
    pub id: u64,
    pub fixed_nexus: u64,
    pub budget: Cost,
    pub deadline: u64,
}

/// Explicit one-session authorization, supplied by the host operator.
/// No grant is inferred merely from ownership of a Nexus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    pub nexus: u64,
    pub epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    InvalidDecision,
    Unauthorized,
    Stale,
    Inactive,
    MissingFixedNexus,
    InsufficientEvidence,
    RuleUnavailable,
    BudgetExceeded,
    ResourcesUnavailable,
    NexusNotReady,
    NexusBusy,
    AbilityUnavailable,
    Deadline,
    AttemptAlreadyAdmitted,
    EffectUnconfirmed,
    AmbiguousNewUnits,
    SdkNotCalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Waiting,
    Running,
    Paused(Reason),
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribution {
    Unconfirmed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldEvidence {
    pub tag: u64,
    pub frame: u64,
    pub attribution: Attribution,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proposal {
    decision: u64,
    nexus: u64,
    epoch: u64,
    frame: u64,
}

/// Single-use admission. Fields cannot be constructed by the native adapter.
#[derive(Debug)]
pub struct Permit {
    proposal: Proposal,
}

impl Permit {
    pub fn nexus(&self) -> u64 { self.proposal.nexus }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdkCall {
    NotRecorded,
    Returned,
    NotCalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    pub admitted_frame: u64,
    pub sdk_call: SdkCall,
    pub matching_order_frame: Option<u64>,
}

/// L1's optional bounded continuation of the existing fixed-Nexus task.
/// Count = cumulative distinct ready-Probe acquisitions, not living workers.
/// Total budget = sum of admitted costs, not a native spend receipt.
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct BatchPolicy {
    pub count:u32,
    pub total_budget:Cost,
    pub attempt_timeout:u64,
}

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Acquisition {
    pub number:u32,
    pub evidence:WorldEvidence,
    pub attempt:Attempt,
    pub cost:Cost,
}

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct BatchProgress {
    pub target:u32,
    pub acquired:u32,
    pub observed_ready:u32,
    pub admitted:u32,
    pub committed:Cost,
}

struct Batch {
    policy:BatchPolicy,
    seen:BTreeSet<u64>,
    candidates:BTreeSet<u64>,
    acquisitions:Vec<Acquisition>,
    late_seen:std::collections::BTreeMap<u64,u64>,
    admitted:u32,
    committed:Cost,
    current_cost:Cost,
}

/// L2 owns the persistent task and its exclusive producer. Only one
/// unresolved attempt at a time; the original one-shot mode is unchanged.
pub struct Production {
    decision: Decision,
    grant: Option<Grant>,
    observation: Observation,
    baseline: BTreeSet<u64>,
    initial_frame:u64,
    batch:Option<Batch>,
    status: Status,
    attempt: Option<Attempt>,
    evidence: Option<WorldEvidence>,
}

impl Production {
    pub fn new(d: Decision, g: Grant, o: Observation) -> Result<Self, Reason> {
        if d.id == 0 || d.fixed_nexus == 0 || !d.budget.valid()
            || d.deadline <= o.frame {
            return Err(Reason::InvalidDecision);
        }
        if g.epoch == 0 || g.nexus != d.fixed_nexus {
            return Err(Reason::Unauthorized);
        }
        if o.nexus.map(|n| n.tag) != Some(d.fixed_nexus) {
            return Err(Reason::MissingFixedNexus);
        }
        Ok(Self {
            decision: d, grant: Some(g), baseline: o.ready_probes.clone(),
            initial_frame:o.frame,batch:None,
            observation: o, status: Status::Waiting, attempt: None, evidence: None,
        })
    }

    pub fn status(&self) -> Status { self.status }
    pub fn attempt(&self) -> Option<Attempt> { self.attempt }
    pub fn evidence(&self) -> Option<WorldEvidence> { self.evidence }
    pub fn decision(&self) -> Decision { self.decision }

    /// Only the composition root can opt in, before the first step.
    pub(crate) fn enable_batch(&mut self,policy:BatchPolicy)->Result<(),Reason>{
        if self.batch.is_some() || self.observation.frame!=self.initial_frame
            || self.status!=Status::Waiting || self.attempt.is_some() || self.evidence.is_some(){
            return Err(Reason::Inactive);
        }
        if policy.count==0 || policy.count>16 || policy.attempt_timeout==0
            || !policy.total_budget.valid(){
            return Err(Reason::InvalidDecision);
        }
        let zero=Cost{minerals:0,gas:0,supply:0.0};
        self.batch=Some(Batch{policy,seen:self.observation.ready_probes.clone(),
            candidates:BTreeSet::new(),acquisitions:Vec::new(),late_seen:Default::default(),
            admitted:0,committed:zero,current_cost:zero});
        Ok(())
    }
    pub fn batch_policy(&self)->Option<BatchPolicy>{self.batch.as_ref().map(|b|b.policy)}
    pub fn acquisitions(&self)->&[Acquisition]{
        self.batch.as_ref().map_or(&[],|b|b.acquisitions.as_slice())
    }
    pub fn batch_candidates(&self)->Option<&BTreeSet<u64>>{
        self.batch.as_ref().map(|b|&b.candidates)
    }
    pub fn batch_late_seen(&self)->Option<&std::collections::BTreeMap<u64,u64>>{
        self.batch.as_ref().map(|b|&b.late_seen)
    }
    pub fn batch_progress(&self)->Option<BatchProgress>{
        let b=self.batch.as_ref()?;
        Some(BatchProgress{target:b.policy.count,acquired:b.acquisitions.len() as u32,
            observed_ready:b.acquisitions.iter().filter(|a|
                self.observation.ready_probes.contains(&a.evidence.tag)).count() as u32,
            admitted:b.admitted,committed:b.committed})
    }

    fn active(&self) -> bool {
        matches!(self.status, Status::Waiting | Status::Running)
    }

    /// L2 reconciliation: world evidence and command attribution are separate.
    /// New evidence can be logged after cancellation/revocation without
    /// reviving the old task or granting control over the new Probe.
    pub fn observe(&mut self, o: Observation) -> Result<(), Reason> {
        if o.frame <= self.observation.frame { return Err(Reason::Stale); }
        self.observation = o;
        if self.batch.is_some(){self.observe_batch();return Ok(());}
        let o = &self.observation;
        if let Some(a) = &mut self.attempt {
            if o.nexus.map_or(false, |n| n.tag == self.decision.fixed_nexus
                && n.probe_order_observed) && a.matching_order_frame.is_none()
                && a.sdk_call == SdkCall::Returned {
                a.matching_order_frame = Some(o.frame);
            }
        }
        if self.evidence.is_none() {
            if let Some(&tag) = o.ready_probes.difference(&self.baseline).next() {
                self.evidence = Some(WorldEvidence {
                    tag, frame: o.frame, attribution: Attribution::Unconfirmed,
                });
            }
        }
        if !self.active() { return Ok(()); }
        // The world condition is intentionally independent of producer attribution.
        // Evidence observed after the deadline is retained, not used for completion.
        if self.evidence.is_some() && o.frame <= self.decision.deadline {
            self.status = Status::Completed;
        } else if o.nexus.map(|n| n.tag) != Some(self.decision.fixed_nexus) {
            self.status = Status::Paused(Reason::MissingFixedNexus);
        } else if o.frame >= self.decision.deadline {
            self.status = Status::Paused(if self.attempt.is_some() {
                Reason::EffectUnconfirmed
            } else { Reason::Deadline });
        }
        Ok(())
    }

    fn observe_batch(&mut self){
        let o=&self.observation;
        let b=self.batch.as_mut().expect("batch mode");
        let new:Vec<_>=o.ready_probes.difference(&b.seen).copied().collect();
        b.seen.extend(o.ready_probes.iter().copied());
        if !matches!(self.status,Status::Waiting|Status::Running){
            if self.attempt.map_or(false,|a|a.sdk_call==SdkCall::Returned) && self.evidence.is_none(){
                for tag in new{b.late_seen.insert(tag,o.frame);}
            }
            return;
        }
        // Loss takes precedence over accepting new batch progress.
        let Some(n)=o.nexus.filter(|n|n.tag==self.decision.fixed_nexus) else{
            if self.status==Status::Running{
                for tag in new{b.late_seen.insert(tag,o.frame);}
            }
            self.status=Status::Paused(Reason::MissingFixedNexus);
            return;
        };
        if self.status==Status::Waiting{
            if o.frame>=self.decision.deadline{self.status=Status::Paused(Reason::Deadline);}
            return;
        }
        let a=self.attempt.as_mut().expect("running attempt");
        let limit=a.admitted_frame.saturating_add(b.policy.attempt_timeout).min(self.decision.deadline);
        if o.frame>limit{
            for tag in new{b.late_seen.insert(tag,o.frame);}
            self.status=Status::Paused(Reason::EffectUnconfirmed);
            return;
        }
        if a.sdk_call==SdkCall::Returned && o.frame>a.admitted_frame{
            // A matching order must have been observed in a strictly earlier
            // frame. Association remains inference, not native causality.
            if a.matching_order_frame.is_some(){
                b.candidates.extend(new);
            }
            if n.ready && !n.idle && n.probe_order_observed && a.matching_order_frame.is_none(){
                a.matching_order_frame=Some(o.frame);
            }
            if b.candidates.len()>1{
                self.status=Status::Paused(Reason::AmbiguousNewUnits);
                return;
            }
            if let Some(&tag)=b.candidates.iter().next(){
                if tag==0 || !o.ready_probes.contains(&tag){
                    // Do not accept a disappeared and later reappearing tag.
                    self.status=Status::Paused(Reason::EffectUnconfirmed);
                    return;
                }
                if n.ready && n.idle && !n.probe_order_observed{
                    let ev=WorldEvidence{tag,frame:o.frame,attribution:Attribution::Unconfirmed};
                    self.evidence=Some(ev);
                    b.acquisitions.push(Acquisition{number:b.admitted,evidence:ev,attempt:*a,cost:b.current_cost});
                    self.status=if b.acquisitions.len()>=b.policy.count as usize{
                        Status::Completed
                    }else if o.frame>=self.decision.deadline{
                        Status::Paused(Reason::Deadline)
                    }else{Status::Waiting};
                    return;
                }
            }
        }
        if o.frame>=limit{self.status=Status::Paused(Reason::EffectUnconfirmed);}
    }

    pub(crate) fn pause_batch_budget(&mut self){
        if self.batch.is_some() && self.status==Status::Waiting{
            self.status=Status::Paused(Reason::BudgetExceeded);
        }
    }

    pub fn revoke(&mut self) {
        self.grant = None;
        if self.active() { self.status = Status::Paused(Reason::Unauthorized); }
    }

    pub fn cancel(&mut self) {
        if self.active() || matches!(self.status, Status::Paused(_)) {
            self.status = Status::Cancelled;
        }
    }

    /// L0 facts and current availability, evaluated separately from authorization.
    /// L2's explicit budget is not the same thing as current host resources.
    fn check(&self) -> Result<Grant, Reason> {
        let grant = self.grant.ok_or(Reason::Unauthorized)?;
        if grant.nexus != self.decision.fixed_nexus { return Err(Reason::Unauthorized); }
        if self.attempt.is_some() && !(self.batch.is_some() && self.evidence.is_some()
            && self.status==Status::Waiting) { return Err(Reason::AttemptAlreadyAdmitted); }
        if self.status != Status::Waiting { return Err(Reason::Inactive); }
        let o = &self.observation;
        if o.frame >= self.decision.deadline { return Err(Reason::Deadline); }
        let rule = o.probe_rule.ok_or(Reason::InsufficientEvidence)?;
        if !rule.cost.valid() || !o.resources.valid() {
            return Err(Reason::InsufficientEvidence);
        }
        if !rule.available { return Err(Reason::RuleUnavailable); }
        if !rule.cost.fits(self.decision.budget) { return Err(Reason::BudgetExceeded); }
        if let Some(b)=&self.batch{
            if b.admitted>=b.policy.count{return Err(Reason::AttemptAlreadyAdmitted);}
            if !b.committed.checked_add(rule.cost).map_or(false,|sum|sum.fits(b.policy.total_budget)){
                return Err(Reason::BudgetExceeded);
            }
        }
        if !rule.cost.fits(o.resources) { return Err(Reason::ResourcesUnavailable); }
        let n = o.nexus.filter(|n| n.tag == grant.nexus)
            .ok_or(Reason::MissingFixedNexus)?;
        if !n.ready { return Err(Reason::NexusNotReady); }
        if !n.idle || n.probe_order_observed { return Err(Reason::NexusBusy); }
        match n.train_probe_available {
            None => Err(Reason::InsufficientEvidence),
            Some(false) => Err(Reason::AbilityUnavailable),
            Some(true) => Ok(grant),
        }
    }

    /// L2 directly delegates production to L4; no artificial L3 factory actor.
    pub fn propose(&self) -> Result<Proposal, Reason> {
        let g = self.check()?;
        Ok(Proposal {
            decision: self.decision.id, nexus: g.nexus, epoch: g.epoch,
            frame: self.observation.frame,
        })
    }

    /// L4 admission: recheck all current constraints, then reserve the sole
    /// attempt BEFORE allowing the adapter to call the SDK.
    pub fn admit(&mut self, p: Proposal) -> Result<Permit, Reason> {
        let g = self.grant.ok_or(Reason::Unauthorized)?;
        if p.epoch != g.epoch || p.nexus != g.nexus {
            return Err(Reason::Unauthorized);
        }
        if p.frame != self.observation.frame || p.decision != self.decision.id {
            return Err(Reason::Stale);
        }
        self.check()?;
        if let Some(b)=&mut self.batch{
            let cost=self.observation.probe_rule.ok_or(Reason::InsufficientEvidence)?.cost;
            let sum=b.committed.checked_add(cost).ok_or(Reason::BudgetExceeded)?;
            // Count admissions conservatively even on definite SDK no-call.
            b.committed=sum;
            b.admitted+=1;
            b.current_cost=cost;
            b.candidates.clear();
            self.evidence=None;
        }
        self.attempt = Some(Attempt {
            admitted_frame: p.frame, sdk_call: SdkCall::NotRecorded,
            matching_order_frame: None,
        });
        self.status = Status::Running;
        Ok(Permit { proposal: p })
    }

    /// Record that the SDK method returned, not that SC2 accepted/executed it.
    /// Permit is consumed; native adapter calls synchronously in the same callback.
    pub fn record_sdk_call(&mut self, permit: Permit, called: bool) {
        if permit.proposal.decision != self.decision.id { return; }
        if let Some(a) = &mut self.attempt {
            if a.admitted_frame != permit.proposal.frame
                || a.sdk_call != SdkCall::NotRecorded { return; }
            a.sdk_call = if called { SdkCall::Returned } else { SdkCall::NotCalled };
            if !called && self.active() { self.status = Status::Paused(Reason::SdkNotCalled); }
        }
    }
}
