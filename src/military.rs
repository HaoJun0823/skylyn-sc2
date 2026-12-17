//! SC2-P04: a bounded sequential Zealot acquisition task and a Team roster.
//! Counts are observed acquisitions, never a claim of causal factory output.
use crate::{construction as c, economy as e, production::{Cost, Attribution}};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gateway {
    pub pos: e::Pos,
    pub progress: f32,
    pub powered: bool,
    pub idle: bool,
    pub train_available: Option<bool>,
    pub zealot_order: bool,
}

#[derive(Debug, Clone)]
pub struct Observation {
    pub frame: u64,
    pub gateway_rule: Option<c::Rule>,
    pub builders: BTreeMap<u64, c::Builder>,
    pub sites: BTreeMap<u64, Vec<c::Site>>,
    pub gateways: BTreeMap<u64, Gateway>,
    pub zealot_rule: Option<crate::production::Rule>,
    pub ready_zealots: BTreeSet<u64>,
}

impl Observation {
    pub(crate) fn build_view(&self, pylon: &c::Observation, source: Option<u64>) -> c::BuildView {
        // Require the explicitly selected, currently ready Pylon's
        // observed power source. Conservative circular margin is a
        // candidate filter, not proof of native footprint legality.
        let power = source.and_then(|tag| {
            let p = pylon.pylons.get(&tag)?;
            let r = *pylon.power_sources.get(&tag)?;
            (p.progress == 1.0 && p.pos.valid() && r.is_finite() && r > 2.2)
                .then_some((p.pos, r))
        });
        let sites = self.sites.iter().map(|(&worker, sites)| {
            let filtered = sites.iter().copied().map(|mut s| {
                s.placement_ok &= power.map_or(false, |(pos,r)|
                    s.pos.valid() && pos.distance2(s.pos) >= 2.5_f64.powi(2)
                        && pos.distance2(s.pos) <= f64::from(r-2.2).powi(2));
                s
            }).collect();
            (worker,filtered)
        }).collect();
        c::BuildView { frame:self.frame, rule:self.gateway_rule, builders:self.builders.clone(),
            sites, structures:self.gateways.iter().map(|(&tag,g)|
                (tag,c::Pylon{pos:g.pos,progress:g.progress})).collect(),
            power_sources:BTreeMap::new(),
            powered:self.gateways.iter().filter_map(|(&tag,g)| g.powered.then_some(tag)).collect(),
            supply_cap:pylon.supply_cap }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decision {
    pub id: u64,
    pub gateway_task: u64,
    pub team_id: u64,
    pub count: u32,
    // Per-attempt cap; total commitment <= count * cap. No retries.
    pub unit_budget: Cost,
    pub deadline: u64,
    pub attempt_timeout: u64,
}

/// Explicit operator policy for future entities in this one session.
/// Applies only to the accepted Gateway and accepted new Zealot tags,
/// not every owned entity, nor a claim about their causal origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    pub gateway_task: u64,
    pub allow_gateway: bool,
    pub team_id: u64,
    pub max_new_zealots: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    InvalidDecision, Unauthorized, DependencyUnavailable, GatewayLost,
    NotReady, Unpowered, Busy, UnknownRule, RuleUnavailable,
    UnknownAbility, AbilityUnavailable, BudgetExceeded, Deadline,
    EffectUnconfirmed, AmbiguousNewUnits, SdkNotCalled, Inactive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status { WaitingDependency, Waiting, Running, Paused(Block), Completed, Cancelled }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Acquisition {
    pub tag: u64, pub frame: u64, pub attempt: u32, pub attribution: Attribution,
}

#[derive(Debug, Clone)]
pub struct Attempt {
    pub number: u32,
    pub frame: u64,
    pub gateway: u64,
    pub cost: Cost,
    pub sdk_returned: Option<bool>,
    pub order_frame: Option<u64>,
    pub completed_frame: Option<u64>,
    pub candidates: BTreeSet<u64>,
    pub accepted: Option<Acquisition>,
    pub state: AttemptState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptState { Admitted, AwaitingOrder, AwaitingUnit, Settled, NoCall, Quarantined(Block) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberState { Guard, Assigned(u64), Unavailable, Revoked }

pub struct Production {
    decision: Decision,
    grant: Grant,
    status: Status,
    gateway: Option<u64>,
    bound_gateways: BTreeSet<u64>,
    // Cumulative authorization slots; loss/revocation never frees a slot.
    enrolled_gateways: BTreeSet<u64>,
    seen: BTreeSet<u64>,
    attempts: Vec<Attempt>,
    acquisitions: Vec<Acquisition>,
    // Roster is L2 metadata, NOT a composite Actor or active task.
    roster: BTreeMap<u64, MemberState>,
    late_seen: BTreeMap<u64,u64>,
}

impl Production {
    pub(crate) fn new(d: Decision, g: Grant, o: &Observation) -> Result<Self, Block> {
        if d.id == 0 || d.gateway_task == 0 || d.team_id == 0 || d.count == 0
            || d.count > 16 || d.deadline <= o.frame || d.attempt_timeout == 0
            || !d.unit_budget.valid() || d.id == d.gateway_task || d.id == d.team_id
            || d.gateway_task == d.team_id { return Err(Block::InvalidDecision); }
        if g.gateway_task != d.gateway_task || g.team_id != d.team_id
            || g.max_new_zealots > d.count { return Err(Block::Unauthorized); }
        Ok(Self { decision:d, grant:g, status:Status::WaitingDependency,
            gateway:None, bound_gateways:BTreeSet::new(), enrolled_gateways:BTreeSet::new(), seen:o.ready_zealots.clone(), attempts:Vec::new(),
            acquisitions:Vec::new(), roster:BTreeMap::new(), late_seen:BTreeMap::new() })
    }
    pub fn decision(&self) -> Decision { self.decision }
    pub fn status(&self) -> Status { self.status }
    pub fn gateway(&self) -> Option<u64> { self.gateway }
    pub fn bound_gateways(&self) -> &BTreeSet<u64> { &self.bound_gateways }
    pub fn enrolled_gateways(&self) -> &BTreeSet<u64> { &self.enrolled_gateways }
    pub fn attempts(&self) -> &[Attempt] { &self.attempts }
    pub fn acquisitions(&self) -> &[Acquisition] { &self.acquisitions }
    pub fn late_seen(&self) -> &BTreeMap<u64,u64> { &self.late_seen }
    pub fn roster(&self) -> &BTreeMap<u64, MemberState> { &self.roster }
    pub fn grant_capacity(&self)->u32{self.grant.max_new_zealots}
    pub fn acquired_count(&self) -> u32 { self.acquisitions.len() as u32 }
    pub fn alive_observed_count(&self, o: &Observation) -> usize {
        self.acquisitions.iter().filter(|a| o.ready_zealots.contains(&a.tag)).count()
    }
    pub(crate) fn active(&self) -> bool {
        matches!(self.status, Status::WaitingDependency | Status::Waiting | Status::Running)
    }
    pub(crate) fn bind(&mut self, tag: u64) -> Result<(), Block> {
        if self.status != Status::WaitingDependency || self.gateway.is_some() || tag == 0 {
            return Err(Block::Inactive);
        }
        // The primary producer owns one of the two bounded facility slots.
        // Fail closed if a caller somehow pre-populated the registry instead
        // of using the additional-Gateway path after primary binding.
        if !self.enrolled_gateways.is_empty() {
            return Err(Block::Unauthorized);
        }
        if !self.grant.allow_gateway {
            self.status = Status::Paused(Block::Unauthorized);
            return Err(Block::Unauthorized);
        }
        self.bound_gateways.insert(tag);
        self.enrolled_gateways.insert(tag);
        self.gateway = Some(tag);
        self.status = Status::Waiting;
        Ok(())
    }
    pub(crate) fn bind_additional(&mut self, tag: u64) -> Result<(), Block> {
        // "Additional" is relative to an already-bound primary Gateway.
        // Reject pre-binding so the future primary slot cannot turn a
        // seemingly bounded registry into three authorized facilities.
        if !matches!(self.status, Status::Waiting | Status::Running)
            || self.gateway.is_none() {
            return Err(Block::Inactive);
        }
        if !self.grant.allow_gateway || tag == 0 || self.enrolled_gateways.len() >= 2
            || self.enrolled_gateways.contains(&tag) { return Err(Block::Unauthorized); }
        self.bound_gateways.insert(tag);
        self.enrolled_gateways.insert(tag);
        Ok(())
    }
    pub(crate) fn pause(&mut self, block: Block) {
        if self.active() { self.status = Status::Paused(block); }
    }
    pub(crate) fn cancel(&mut self) {
        if self.status != Status::Completed { self.status = Status::Cancelled; }
    }
    pub(crate) fn revoke(&mut self, tag: u64, lost: bool) {
        let was_bound = self.bound_gateways.remove(&tag);
        for attempt in &mut self.attempts {
            if attempt.gateway==tag && matches!(attempt.state,AttemptState::Admitted|AttemptState::AwaitingOrder|AttemptState::AwaitingUnit) {
                attempt.state=AttemptState::Quarantined(if lost{Block::GatewayLost}else{Block::Unauthorized});
            }
        }
        if self.gateway == Some(tag) { self.gateway = self.bound_gateways.iter().next().copied(); }
        if was_bound && self.bound_gateways.is_empty() && self.active() {
            self.status=Status::Paused(if lost { Block::GatewayLost } else { Block::Unauthorized });
        } else if was_bound && self.active() {
            self.refresh_status(self.decision.deadline.saturating_sub(1));
        }
        if let Some(state) = self.roster.get_mut(&tag) {
            if matches!(*state,MemberState::Guard|MemberState::Assigned(_)) {
                *state = if lost { MemberState::Unavailable } else { MemberState::Revoked };
            }
        }
    }
    pub(crate) fn assign_member(&mut self,tag:u64,task:u64)->bool{
        if self.roster.get(&tag)!=Some(&MemberState::Guard){return false;}
        self.roster.insert(tag,MemberState::Assigned(task));
        true
    }
    pub(crate) fn release_member(&mut self,tag:u64,task:u64){
        if self.roster.get(&tag)==Some(&MemberState::Assigned(task)){
            self.roster.insert(tag,MemberState::Guard);
        }
    }
    pub(crate) fn grant_member(&mut self, a: Acquisition) -> bool {
        // Limit is cumulative, not replenished by deaths or revocations.
        if self.roster.len() >= self.grant.max_new_zealots as usize
            || !self.acquisitions.contains(&a) || self.roster.contains_key(&a.tag) {
            return false;
        }
        self.roster.insert(a.tag, MemberState::Guard);
        true
    }

    pub(crate) fn observe(&mut self, o: &Observation) -> Vec<Acquisition> {
        let new: Vec<_> = o.ready_zealots.difference(&self.seen).copied().collect();
        self.seen.extend(o.ready_zealots.iter().copied());
        // Track newly seen tags even outside attempts, so a preexisting
        // or reappearing tag cannot be counted by a later attempt.
        if !self.active() {
            if self.attempts.iter().any(|a|a.sdk_returned==Some(true)&&a.accepted.is_none()) {
                for tag in new { self.late_seen.insert(tag,o.frame); }
            }
            return Vec::new();
        }
        if self.status == Status::WaitingDependency {
            if o.frame >= self.decision.deadline { self.pause(Block::Deadline); }
            return Vec::new();
        }
        // A returned command can still have completed on a Gateway that was
        // lost or explicitly revoked before this observation. If a new
        // Zealot appears during that attempt's bounded evidence window, keep
        // it in the quarantined attempt's candidate graph. Otherwise a peer
        // whose Gateway becomes idle in the same observation could claim it
        // even though the lost producer remains a plausible source.
        for a in &mut self.attempts {
            let authority_lost = matches!(a.state,
                AttemptState::Quarantined(Block::GatewayLost | Block::Unauthorized));
            let limit = a.frame.saturating_add(self.decision.attempt_timeout)
                .min(self.decision.deadline);
            if authority_lost && a.sdk_returned == Some(true) && a.accepted.is_none()
                && o.frame > a.frame && o.frame <= limit {
                a.candidates.extend(new.iter().copied());
            }
        }
        for a in &mut self.attempts {
            if a.sdk_returned!=Some(true) || a.accepted.is_some()
                || matches!(a.state,AttemptState::NoCall|AttemptState::Settled|AttemptState::Quarantined(_))
                || o.frame<=a.frame { continue; }
            let limit=a.frame.saturating_add(self.decision.attempt_timeout).min(self.decision.deadline);
            if o.frame>limit{
                a.state=AttemptState::Quarantined(Block::EffectUnconfirmed);
                continue;
            }
            let Some(g)=o.gateways.get(&a.gateway) else {
                a.state=AttemptState::Quarantined(Block::GatewayLost);
                continue;
            };
            if g.zealot_order {
                if a.order_frame.is_none(){a.order_frame=Some(o.frame);}
                a.state=AttemptState::AwaitingUnit;
            }
            // Attribute arrivals only on an observed order-to-idle transition.
            // This prevents a still-running neighboring Gateway from claiming
            // the same completion frame's tags.
            if a.order_frame.map_or(false,|f|o.frame>f) && a.completed_frame.is_none()
                && g.idle && !g.zealot_order {
                a.candidates.extend(new.iter().copied());
                a.completed_frame.get_or_insert(o.frame);
            }
            if o.frame>=limit && a.accepted.is_none(){
                a.state=AttemptState::Quarantined(Block::EffectUnconfirmed);
            }
        }

        let graph:BTreeMap<u32,BTreeSet<u64>>=self.attempts.iter().filter(|a|
            a.sdk_returned==Some(true)&&a.accepted.is_none()
                && !matches!(a.state,AttemptState::NoCall|AttemptState::Settled))
            .map(|a|(a.number,a.candidates.clone())).filter(|(_,tags)|!tags.is_empty()).collect();
        let unique=crate::military_pool::unique_candidates(&graph);
        let mut settled=Vec::new();
        for (number,tag) in unique {
            let Some(a)=self.attempts.iter_mut().find(|a|a.number==number) else{continue;};
            // Quarantined attempts remain in the candidate graph above so
            // they continue to block ambiguous peer attribution, but a later
            // observation must never turn quarantine into a settlement.
            if matches!(a.state,AttemptState::Quarantined(_)) { continue; }
            if a.completed_frame.is_none() || !o.ready_zealots.contains(&tag) { continue; }
            let ev=Acquisition{tag,frame:o.frame,attempt:number,attribution:Attribution::Unconfirmed};
            a.accepted=Some(ev);
            a.state=AttemptState::Settled;
            self.acquisitions.push(ev);
            settled.push(ev);
        }
        // A completed producer whose candidate graph is not one-to-one is
        // quarantined alone; other singleton components can still settle.
        for a in &mut self.attempts {
            if a.completed_frame.is_some() && a.accepted.is_none() && !a.candidates.is_empty()
                && !matches!(a.state,AttemptState::Quarantined(_)) {
                a.state=AttemptState::Quarantined(Block::AmbiguousNewUnits);
            }
        }
        self.refresh_status(o.frame);
        settled
    }

    fn refresh_status(&mut self,frame:u64){
        if matches!(self.status,Status::Cancelled|Status::Completed|Status::Paused(_)){return;}
        if self.acquired_count()>=self.decision.count{
            self.status=Status::Completed;
        }else if frame>=self.decision.deadline{
            self.status=Status::Paused(Block::Deadline);
        }else if self.attempts.len()>=self.decision.count as usize
            && !self.attempts.iter().any(|a|matches!(a.state,AttemptState::Admitted|AttemptState::AwaitingOrder|AttemptState::AwaitingUnit)){
            let reason=self.attempts.iter().rev().find_map(|a|match a.state{
                AttemptState::Quarantined(b)=>Some(b),AttemptState::NoCall=>Some(Block::SdkNotCalled),_=>None
            }).unwrap_or(Block::EffectUnconfirmed);
            self.status=Status::Paused(reason);
        }else if self.attempts.iter().any(|a|matches!(a.state,AttemptState::Admitted|AttemptState::AwaitingOrder|AttemptState::AwaitingUnit)){
            self.status=Status::Running;
        }else{
            self.status=Status::Waiting;
        }
    }

    // L2 -> L4 direct production. No invented factory-local strategy.
    pub(crate) fn check(&self, o: &Observation) -> Result<(u64, Cost), Block> {
        if !matches!(self.status,Status::Waiting|Status::Running) { return Err(Block::Inactive); }
        if o.frame >= self.decision.deadline { return Err(Block::Deadline); }
        if self.attempts.len()>=self.decision.count as usize{return Err(Block::Inactive);}
        if let Some(selected) = self.plan(o,self.decision.unit_budget).into_iter().next() {
            return Ok(selected);
        }
        let tag = self.gateway.ok_or(Block::DependencyUnavailable)?;
        if !self.bound_gateways.contains(&tag) { return Err(Block::Unauthorized); }
        let g = o.gateways.get(&tag).ok_or(Block::GatewayLost)?;
        if g.progress != 1.0 { return Err(Block::NotReady); }
        if !g.powered { return Err(Block::Unpowered); }
        if !g.idle || g.zealot_order { return Err(Block::Busy); }
        let rule = o.zealot_rule.filter(|r| r.cost.valid()).ok_or(Block::UnknownRule)?;
        if !rule.available { return Err(Block::RuleUnavailable); }
        if !rule.cost.fits(self.decision.unit_budget) { return Err(Block::BudgetExceeded); }
        match g.train_available {
            None => Err(Block::UnknownAbility),
            Some(false) => Err(Block::AbilityUnavailable),
            Some(true) => Ok((tag,rule.cost)),
        }
    }
    pub(crate) fn plan(&self,o:&Observation,remaining:Cost)->Vec<(u64,Cost)>{
        if !matches!(self.status,Status::Waiting|Status::Running) || o.frame>=self.decision.deadline{return Vec::new();}
        if !o.zealot_rule.map_or(false,|r|r.cost.valid()&&r.cost.fits(self.decision.unit_budget)){
            return Vec::new();
        }
        let slots=(self.decision.count as usize).saturating_sub(self.attempts.len());
        if slots==0{return Vec::new();}
        let occupied:BTreeSet<_>=self.attempts.iter().filter(|a|matches!(a.state,
            AttemptState::Admitted|AttemptState::AwaitingOrder|AttemptState::AwaitingUnit
                |AttemptState::Quarantined(_)))
            .map(|a|a.gateway).collect();
        crate::military_pool::plan_parallel(o,&self.bound_gateways,&occupied,remaining,
            self.attempts.last().map(|a|a.gateway),slots)
    }
    pub(crate) fn admit(&mut self, o: &Observation, tag: u64, cost: Cost) -> Result<u32, Block> {
        if !matches!(self.status,Status::Waiting|Status::Running) || o.frame>=self.decision.deadline
            || self.attempts.len()>=self.decision.count as usize{return Err(Block::Inactive);}
        if !self.plan(o,cost).iter().any(|selected|*selected==(tag,cost)){return Err(Block::Unauthorized);}
        self.gateway = Some(tag);
        let number=self.attempts.len() as u32+1;
        self.attempts.push(Attempt { number, frame:o.frame,
            gateway:tag,cost,sdk_returned:None,order_frame:None,completed_frame:None,
            candidates:BTreeSet::new(),accepted:None,state:AttemptState::Admitted });
        self.status = Status::Running;
        Ok(number)
    }
    pub(crate) fn record_call(&mut self, number:u32, called: bool) {
        if let Some(a) = self.attempts.iter_mut().find(|a|a.number==number) {
            a.sdk_returned = Some(called);
            a.state=if called{AttemptState::AwaitingOrder}else{AttemptState::NoCall};
        }
    }
}

#[cfg(test)]
mod binding_tests {
    use super::*;
    fn fixture() -> (Decision, Grant, Observation) {
        let d=Decision{id:1,gateway_task:2,team_id:3,count:2,
            unit_budget:Cost{minerals:100,gas:0,supply:2.0},deadline:100,attempt_timeout:20};
        let g=Grant{gateway_task:2,allow_gateway:true,team_id:3,max_new_zealots:2};
        let o=Observation{frame:1,gateway_rule:None,builders:BTreeMap::new(),
            sites:BTreeMap::new(),gateways:BTreeMap::new(),zealot_rule:None,
            ready_zealots:BTreeSet::new()};
        (d,g,o)
    }
    #[test]
    fn binding_registry_tracks_revocation() {
        let (d,g,o)=fixture();
        let mut p=Production::new(d,g,&o).unwrap();
        assert!(p.bound_gateways().is_empty());
        assert_eq!(p.bind(10),Ok(()));
        assert!(p.bound_gateways().contains(&10));
        assert_eq!(p.bind(20),Err(Block::Inactive));
        p.revoke(10,true);
        assert!(p.bound_gateways().is_empty());
        assert_eq!(p.status(),Status::Paused(Block::GatewayLost));
    }
    #[test]
    fn two_facilities_rotate_and_survive_idle_loss() {
        let (d,g,mut o)=fixture();
        let mut p=Production::new(d,g,&o).unwrap();
        let gw=Gateway{pos:e::Pos{x:1.0,y:1.0},progress:1.0,powered:true,
            idle:true,train_available:Some(true),zealot_order:false};
        o.gateways.insert(10,gw);
        o.gateways.insert(20,gw);
        o.zealot_rule=Some(crate::production::Rule{cost:d.unit_budget,available:true});
        assert_eq!(p.bind_additional(20),Err(Block::Inactive));
        p.bind(10).unwrap();
        p.bind_additional(20).unwrap();
        assert_eq!(p.bind_additional(30),Err(Block::Unauthorized));
        p.admit(&o,10,d.unit_budget).unwrap();
        p.record_call(1,true);
        o.frame=2;
        o.gateways.get_mut(&10).unwrap().zealot_order=true;
        p.observe(&o);
        o.frame=3;
        o.gateways.get_mut(&10).unwrap().zealot_order=false;
        o.ready_zealots.insert(100);
        assert_eq!(p.observe(&o).len(),1);
        assert_eq!(p.check(&o),Ok((20,d.unit_budget)));
        p.revoke(10,true);
        assert_eq!(p.status(),Status::Waiting);
        assert_eq!(p.enrolled_gateways(),&BTreeSet::from([10,20]));
        assert_eq!(p.bind_additional(30),Err(Block::Unauthorized));
        assert_eq!(p.bind_additional(10),Err(Block::Unauthorized));
        assert_eq!(p.check(&o),Ok((20,d.unit_budget)));
        p.admit(&o,20,d.unit_budget).unwrap();
        p.revoke(20,true);
        assert_eq!(p.status(),Status::Paused(Block::GatewayLost));
    }
    #[test]
    fn binding_requires_operator_grant() {
        let (d,mut g,o)=fixture();
        g.allow_gateway=false;
        let mut p=Production::new(d,g,&o).unwrap();
        assert_eq!(p.bind(10),Err(Block::Unauthorized));
        assert!(p.bound_gateways().is_empty());
    }

    #[test]
    fn quarantined_attempt_cannot_settle_or_lose_its_candidate_claim() {
        let (d,g,mut o)=fixture();
        let mut p=Production::new(d,g,&o).unwrap();
        p.bind(10).unwrap();
        p.bind_additional(20).unwrap();
        p.status=Status::Running;
        o.frame=4;
        o.ready_zealots.insert(100);
        o.gateways.insert(20,Gateway{pos:e::Pos{x:2.0,y:2.0},progress:1.0,
            powered:true,idle:true,train_available:Some(true),zealot_order:false});
        let mut quarantined=Attempt{number:1,frame:1,gateway:10,cost:d.unit_budget,
            sdk_returned:Some(true),order_frame:Some(2),completed_frame:Some(3),
            candidates:BTreeSet::from([100]),accepted:None,
            state:AttemptState::Quarantined(Block::GatewayLost)};
        let mut peer=Attempt{number:2,frame:1,gateway:20,cost:d.unit_budget,
            sdk_returned:Some(true),order_frame:Some(2),completed_frame:Some(3),
            candidates:BTreeSet::from([100]),accepted:None,state:AttemptState::AwaitingUnit};
        quarantined.candidates.insert(100);
        peer.candidates.insert(100);
        p.attempts=vec![quarantined,peer];

        assert!(p.observe(&o).is_empty());
        assert!(p.acquisitions().is_empty());
        assert_eq!(p.attempts()[0].state,AttemptState::Quarantined(Block::GatewayLost));
        assert_eq!(p.attempts()[1].state,AttemptState::Quarantined(Block::AmbiguousNewUnits));
    }
}
