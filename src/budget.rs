//! L2 shared spending ledger. Never spend the same observed bank twice.
//! Holds are conservative uncertainty bounds, not native escrow.
use crate::production::Cost;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block { UnknownBank, InsufficientUnreserved, DuplicateTask, HigherPriority }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold { pub cost: Cost, pub admitted_frame: u64 }

/// Audit of the logical ledger, not a native debit or refund receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseReason { NoSdkCall, ObservedReconciliation { evidence_frame:u64 } }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Reserved { task:u64, hold:Hold },
    Released { task:u64, hold:Hold, reason:ReleaseReason },
    AttemptReserved { task:u64, attempt:u32, hold:Hold },
    AttemptReleased { task:u64, attempt:u32, hold:Hold, reason:ReleaseReason },
}

#[derive(Debug, Default)]
pub(crate) struct Ledger {
    holds: BTreeMap<u64, Hold>,
    attempt_holds: BTreeMap<(u64,u32), Hold>,
    events: Vec<Event>,
}

impl Ledger {
    pub(crate) fn holds(&self) -> &BTreeMap<u64, Hold> { &self.holds }
    pub(crate) fn attempt_holds(&self) -> &BTreeMap<(u64,u32), Hold> { &self.attempt_holds }
    pub(crate) fn available(&self, bank: Cost) -> Result<Cost, Block> {
        if !bank.valid() { return Err(Block::UnknownBank); }
        let mut remaining = bank;
        for h in self.holds.values().chain(self.attempt_holds.values()) {
            remaining.minerals = remaining.minerals.saturating_sub(h.cost.minerals);
            remaining.gas = remaining.gas.saturating_sub(h.cost.gas);
            remaining.supply = (remaining.supply - h.cost.supply).max(0.0);
        }
        Ok(remaining)
    }
    pub(crate) fn check(&self, task: u64, cost: Cost, bank: Cost) -> Result<(), Block> {
        if self.holds.contains_key(&task) { return Err(Block::DuplicateTask); }
        if !cost.valid() { return Err(Block::UnknownBank); }
        if !cost.fits(self.available(bank)?) { return Err(Block::InsufficientUnreserved); }
        Ok(())
    }
    pub(crate) fn reserve(&mut self, task: u64, cost: Cost, bank: Cost, frame: u64)
        -> Result<(), Block> {
        self.check(task, cost, bank)?;
        let hold=Hold { cost, admitted_frame: frame };
        self.holds.insert(task,hold);
        self.events.push(Event::Reserved{task,hold});
        Ok(())
    }
    pub(crate) fn reserve_attempt(&mut self, task:u64, attempt:u32, cost:Cost, bank:Cost, frame:u64)
        -> Result<(),Block> {
        let key=(task,attempt);
        if task==0 || attempt==0 || self.attempt_holds.contains_key(&key) {
            return Err(Block::DuplicateTask);
        }
        if !cost.valid(){return Err(Block::UnknownBank);}
        if !cost.fits(self.available(bank)?) { return Err(Block::InsufficientUnreserved); }
        let hold=Hold{cost,admitted_frame:frame};
        self.attempt_holds.insert(key,hold);
        self.events.push(Event::AttemptReserved{task,attempt,hold});
        Ok(())
    }
    // Only an explicit no-call or a later observed reconciliation may
    // release a hold. Cancellation alone is not proof of refund.
    fn release(&mut self,task:u64,reason:ReleaseReason){
        if let Some(hold)=self.holds.remove(&task){
            self.events.push(Event::Released{task,hold,reason});
        }
    }
    pub(crate) fn not_called(&mut self, task: u64) { self.release(task,ReleaseReason::NoSdkCall); }
    fn release_attempt(&mut self,task:u64,attempt:u32,reason:ReleaseReason){
        if let Some(hold)=self.attempt_holds.remove(&(task,attempt)){
            self.events.push(Event::AttemptReleased{task,attempt,hold,reason});
        }
    }
    pub(crate) fn not_called_attempt(&mut self,task:u64,attempt:u32){
        self.release_attempt(task,attempt,ReleaseReason::NoSdkCall);
    }
    pub(crate) fn reconcile(&mut self, task: u64, evidence_frame: u64) {
        if self.holds.get(&task).map_or(false, |h| evidence_frame > h.admitted_frame) {
            self.release(task,ReleaseReason::ObservedReconciliation{evidence_frame});
        }
    }
    pub(crate) fn reconcile_attempt(&mut self,task:u64,attempt:u32,evidence_frame:u64){
        if self.attempt_holds.get(&(task,attempt)).map_or(false,|h|evidence_frame>h.admitted_frame){
            self.release_attempt(task,attempt,ReleaseReason::ObservedReconciliation{evidence_frame});
        }
    }
    pub(crate) fn event_count(&self)->usize{self.events.len()}
    pub(crate) fn take_events(&mut self)->Vec<Event>{std::mem::take(&mut self.events)}
}


#[cfg(test)]
mod tests {
    use super::*;
    fn cost(m:u32,g:u32,s:f32)->Cost { Cost{minerals:m,gas:g,supply:s} }
    #[test]
    fn all_resource_dimensions_are_exclusive() {
        let mut l=Ledger::default();
        let bank=cost(150,25,2.0);
        l.reserve(1,cost(100,20,1.5),bank,1).unwrap();
        assert_eq!(l.check(2,cost(51,0,0.0),bank),Err(Block::InsufficientUnreserved));
        assert_eq!(l.check(2,cost(0,6,0.0),bank),Err(Block::InsufficientUnreserved));
        assert_eq!(l.check(2,cost(0,0,1.0),bank),Err(Block::InsufficientUnreserved));
        assert_eq!(l.check(1,cost(0,0,0.0),bank),Err(Block::DuplicateTask));
        l.reserve(2,cost(50,5,0.5),bank,1).unwrap();
        assert_eq!(l.available(bank).unwrap(),cost(0,0,0.0));
    }
    #[test]
    fn same_frame_evidence_does_not_release_hold() {
        let mut l=Ledger::default();
        l.reserve(1,cost(100,0,0.0),cost(100,0,0.0),10).unwrap();
        l.reconcile(1,10);
        assert!(l.holds().contains_key(&1));
        l.reconcile(1,11);
        assert!(!l.holds().contains_key(&1));
    }
    #[test]
    fn invalid_supply_does_not_create_hold() {
        let mut l=Ledger::default();
        assert_eq!(l.reserve(1,cost(0,0,f32::NAN),cost(100,0,3.0),1),Err(Block::UnknownBank));
        assert!(l.holds().is_empty());
    }
    #[test]
    fn parallel_attempt_holds_compete_and_reconcile_independently(){
        let mut l=Ledger::default();
        let bank=cost(200,0,4.0);
        l.reserve_attempt(7,1,cost(100,0,2.0),bank,10).unwrap();
        l.reserve_attempt(7,2,cost(100,0,2.0),bank,10).unwrap();
        assert_eq!(l.available(bank),Ok(cost(0,0,0.0)));
        l.reconcile_attempt(7,1,10);
        assert!(l.attempt_holds().contains_key(&(7,1)));
        l.reconcile_attempt(7,1,11);
        assert!(!l.attempt_holds().contains_key(&(7,1)));
        assert!(l.attempt_holds().contains_key(&(7,2)));
        assert_eq!(l.available(bank),Ok(cost(100,0,2.0)));
        l.not_called_attempt(7,2);
        assert!(l.attempt_holds().is_empty());
    }
}
