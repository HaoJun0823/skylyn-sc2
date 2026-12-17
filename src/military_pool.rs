//! Alpha 12 experimental L2 producer selection.
//! No SDK calls, authority grants, or causal attribution.
//! Only one unresolved acquisition may exist across the producer pool.
use crate::{military::Observation, production::Cost};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block { Pending, NoEligibleProducer, InvalidRule, InsufficientBudget }

pub fn select(
    observation: &Observation,
    authorized: &BTreeSet<u64>,
    unresolved_acquisition: bool,
    remaining_budget: Cost,
    last_producer: Option<u64>,
) -> Result<(u64, Cost), Block> {
    if unresolved_acquisition { return Err(Block::Pending); }
    let rule = observation.zealot_rule
        .filter(|r| r.available && r.cost.valid())
        .ok_or(Block::InvalidRule)?;
    if !rule.cost.fits(remaining_budget) {
        return Err(Block::InsufficientBudget);
    }
    let eligible: Vec<u64> = authorized.iter().copied().filter(|tag| {
        *tag != 0 && observation.gateways.get(tag).map_or(false, |g|
            g.progress == 1.0 && g.powered && g.idle
            && !g.zealot_order && g.train_available == Some(true))
    }).collect();
    let tag = eligible.iter().copied()
        .find(|tag| last_producer.map_or(true, |last| *tag > last))
        .or_else(|| eligible.first().copied())
        .ok_or(Block::NoEligibleProducer)?;
    Ok((tag, rule.cost))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{military::Gateway, economy::Pos, production::Rule};
    use std::collections::BTreeMap;

    fn budget() -> Cost { Cost { minerals:100, gas:0, supply:2.0 } }
    fn observation() -> Observation {
        let g = Gateway { pos:Pos{x:1.0,y:1.0}, progress:1.0,
            powered:true, idle:true, train_available:Some(true), zealot_order:false };
        Observation { frame:1, gateway_rule:None, builders:BTreeMap::new(),
            sites:BTreeMap::new(), gateways:BTreeMap::from([(10,g),(20,g),(30,g)]),
            zealot_rule:Some(Rule{cost:budget(),available:true}),
            ready_zealots:BTreeSet::new() }
    }
    #[test]
    fn parallel_plan_respects_occupancy_and_aggregate_budget() {
        let o=observation();
        let a=BTreeSet::from([10,20,30]);
        let b=Cost{minerals:200,gas:0,supply:4.0};
        assert_eq!(plan_parallel(&o,&a,&BTreeSet::from([20]),b,None,3),
            vec![(10,budget()),(30,budget())]);
        assert_eq!(plan_parallel(&o,&a,&BTreeSet::new(),budget(),None,3),
            vec![(10,budget())]);
    }
    #[test]
    fn parallel_attribution_rejects_shared_candidates() {
        let graph=BTreeMap::from([(1,BTreeSet::from([100])),
            (2,BTreeSet::from([100,200])),(3,BTreeSet::from([300]))]);
        assert_eq!(unique_candidates(&graph),vec![(3,300)]);
    }
    #[test]
    fn parallel_attribution_accepts_disjoint_singletons() {
        let graph=BTreeMap::from([(1,BTreeSet::from([100])),
            (2,BTreeSet::from([200]))]);
        assert_eq!(unique_candidates(&graph),vec![(1,100),(2,200)]);
    }
    #[test]
    fn parallel_ledger_reserves_budget_and_facility_atomically() {
        let mut l=ParallelLedger::new(Cost{minerals:200,gas:0,supply:4.0}).unwrap();
        l.reserve(1,10,budget()).unwrap();
        assert_eq!(l.reserve(2,10,budget()),Err(LedgerError::FacilityBusy));
        assert_eq!(l.available(),Some(Cost{minerals:100,gas:0,supply:2.0}));
        l.reserve(2,20,budget()).unwrap();
        assert_eq!(l.available(),Some(Cost{minerals:0,gas:0,supply:0.0}));
        assert_eq!(l.reserve(3,30,budget()),Err(LedgerError::InsufficientBudget));
    }
    #[test]
    fn ambiguous_lost_facility_is_quarantined_not_refunded() {
        let mut l=ParallelLedger::new(Cost{minerals:200,gas:0,supply:4.0}).unwrap();
        l.reserve(1,10,budget()).unwrap();
        l.quarantine(1).unwrap();
        assert!(l.facility_busy(10));
        assert_eq!(l.available(),Some(Cost{minerals:100,gas:0,supply:2.0}));
        assert_eq!(l.release(1),Err(LedgerError::InvalidTransition));
    }
    #[test]
    fn settlement_releases_claim_but_duplicate_attempt_id_stays_forbidden() {
        let mut l=ParallelLedger::new(Cost{minerals:200,gas:0,supply:4.0}).unwrap();
        l.reserve(1,10,budget()).unwrap();
        l.settle(1).unwrap();
        assert!(!l.facility_busy(10));
        assert_eq!(l.available(),Some(Cost{minerals:100,gas:0,supply:2.0}));
        assert_eq!(l.reserve(1,20,budget()),Err(LedgerError::DuplicateAttempt));
        l.reserve(2,10,budget()).unwrap();
    }
    #[test]
    fn rotates_only_authorized_producers() {
        let o=observation();
        let a=BTreeSet::from([10,30]);
        for (last,expected) in [(None,10),(Some(10),30),(Some(30),10)] {
            assert_eq!(select(&o,&a,false,budget(),last),Ok((expected,budget())));
        }
    }
    #[test]
    fn pending_blocks_every_producer() {
        assert_eq!(select(&observation(),&BTreeSet::from([10,20]),true,budget(),None),
            Err(Block::Pending));
    }
    #[test]
    fn no_implicit_authority() {
        assert_eq!(select(&observation(),&BTreeSet::new(),false,budget(),None),
            Err(Block::NoEligibleProducer));
    }
    #[test]
    fn rejects_unknown_ability_and_unpowered_facility() {
        let mut o=observation();
        o.gateways.get_mut(&10).unwrap().train_available=None;
        o.gateways.get_mut(&20).unwrap().powered=false;
        assert_eq!(select(&o,&BTreeSet::from([10,20]),false,budget(),None),
            Err(Block::NoEligibleProducer));
    }
    #[test]
    fn budget_and_rule_fail_closed() {
        let mut o=observation();
        let a=BTreeSet::from([10]);
        assert_eq!(select(&o,&a,false,Cost{minerals:99,..budget()},None),
            Err(Block::InsufficientBudget));
        o.zealot_rule=None;
        assert_eq!(select(&o,&a,false,budget(),None),Err(Block::InvalidRule));
    }
}

/// Read-only parallel admission plan. Each selected facility consumes its own
/// share of the supplied budget. This is not an authorization or an SDK call.
pub fn plan_parallel(
    observation: &Observation,
    authorized: &BTreeSet<u64>,
    occupied: &BTreeSet<u64>,
    mut remaining_budget: Cost,
    mut last_producer: Option<u64>,
    slots: usize,
) -> Vec<(u64, Cost)> {
    let mut available: BTreeSet<u64> = authorized.difference(occupied).copied().collect();
    let mut plan = Vec::new();
    for _ in 0..slots.min(available.len()) {
        let Ok((tag, cost)) = select(observation, &available, false,
            remaining_budget, last_producer) else { break; };
        available.remove(&tag);
        remaining_budget.minerals -= cost.minerals;
        remaining_budget.gas -= cost.gas;
        remaining_budget.supply -= cost.supply;
        last_producer = Some(tag);
        plan.push((tag, cost));
    }
    plan
}

/// Conservative one-to-one attribution: only accept a candidate if both
/// endpoints have degree one in the complete unresolved evidence graph.
/// Caller must include every unresolved attempt, including lost facilities.
pub fn unique_candidates(
    candidates: &std::collections::BTreeMap<u32, BTreeSet<u64>>,
) -> Vec<(u32,u64)> {
    let mut degree = std::collections::BTreeMap::<u64,usize>::new();
    for tags in candidates.values() {
        for &tag in tags { *degree.entry(tag).or_default() += 1; }
    }
    candidates.iter().filter_map(|(&attempt,tags)| {
        if tags.len()!=1 { return None; }
        let tag=*tags.iter().next()?;
        (tag!=0 && degree.get(&tag)==Some(&1)).then_some((attempt,tag))
    }).collect()
}


/// Runtime reservation ledger for a future parallel executor.
/// Reservations are keyed by attempt and facility; unresolved attempts retain
/// their budget and facility claim until explicit evidence or operator release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservationState { Pending, Settled, Released, Quarantined }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reservation {
    pub attempt: u32,
    pub gateway: u64,
    pub cost: Cost,
    pub state: ReservationState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedgerError { InvalidIdentity, DuplicateAttempt, FacilityBusy, InsufficientBudget, UnknownAttempt, InvalidTransition }

#[derive(Debug, Clone)]
pub struct ParallelLedger {
    capacity: Cost,
    reservations: std::collections::BTreeMap<u32, Reservation>,
}

impl ParallelLedger {
    pub fn new(capacity: Cost) -> Result<Self, LedgerError> {
        if !capacity.valid() { return Err(LedgerError::InsufficientBudget); }
        Ok(Self { capacity, reservations: std::collections::BTreeMap::new() })
    }
    pub fn reservations(&self) -> &std::collections::BTreeMap<u32, Reservation> {
        &self.reservations
    }
    pub fn facility_busy(&self, gateway: u64) -> bool {
        self.reservations.values().any(|r| r.gateway == gateway &&
            matches!(r.state, ReservationState::Pending | ReservationState::Quarantined))
    }
    pub fn reserved(&self) -> Option<Cost> {
        self.reservations.values()
            .filter(|r| matches!(r.state, ReservationState::Pending | ReservationState::Quarantined))
            .try_fold(Cost { minerals:0, gas:0, supply:0.0 },
                |sum,r| sum.checked_add(r.cost))
    }
    pub fn available(&self) -> Option<Cost> {
        let used=self.reserved()?;
        Some(Cost { minerals:self.capacity.minerals.checked_sub(used.minerals)?,
            gas:self.capacity.gas.checked_sub(used.gas)?,
            supply:self.capacity.supply-used.supply })
    }
    pub fn reserve(&mut self, attempt:u32, gateway:u64, cost:Cost) -> Result<(),LedgerError> {
        if attempt==0 || gateway==0 || !cost.valid() { return Err(LedgerError::InvalidIdentity); }
        if self.reservations.contains_key(&attempt) { return Err(LedgerError::DuplicateAttempt); }
        if self.facility_busy(gateway) { return Err(LedgerError::FacilityBusy); }
        if !cost.fits(self.available().ok_or(LedgerError::InsufficientBudget)?) {
            return Err(LedgerError::InsufficientBudget);
        }
        self.reservations.insert(attempt,Reservation{attempt,gateway,cost,state:ReservationState::Pending});
        Ok(())
    }
    pub fn settle(&mut self, attempt:u32) -> Result<(),LedgerError> {
        let r=self.reservations.get_mut(&attempt).ok_or(LedgerError::UnknownAttempt)?;
        if r.state!=ReservationState::Pending { return Err(LedgerError::InvalidTransition); }
        let cost=r.cost;
        let next=Cost {
            minerals:self.capacity.minerals.checked_sub(cost.minerals)
                .ok_or(LedgerError::InsufficientBudget)?,
            gas:self.capacity.gas.checked_sub(cost.gas)
                .ok_or(LedgerError::InsufficientBudget)?,
            supply:self.capacity.supply-cost.supply,
        };
        if !next.valid(){return Err(LedgerError::InsufficientBudget);}
        self.capacity=next;
        r.state=ReservationState::Settled;
        Ok(())
    }
    /// Safe only after authoritative evidence that no order can still execute.
    pub fn release(&mut self, attempt:u32) -> Result<(),LedgerError> {
        let r=self.reservations.get_mut(&attempt).ok_or(LedgerError::UnknownAttempt)?;
        if r.state!=ReservationState::Pending { return Err(LedgerError::InvalidTransition); }
        r.state=ReservationState::Released;
        Ok(())
    }
    /// Facility loss without conclusive order evidence quarantines both claim and budget.
    pub fn quarantine(&mut self, attempt:u32) -> Result<(),LedgerError> {
        let r=self.reservations.get_mut(&attempt).ok_or(LedgerError::UnknownAttempt)?;
        if r.state!=ReservationState::Pending { return Err(LedgerError::InvalidTransition); }
        r.state=ReservationState::Quarantined;
        Ok(())
    }
}
