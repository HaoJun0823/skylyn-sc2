//! P06b-2: L1 finite supply decision; no host, ledger or Actor mutation.
use crate::{construction as c, production::Cost};
use std::collections::BTreeSet;

/// Separate future-task authorization. Original mining/build rights
/// are still required at actual admission. Exactly one task slot.
#[derive(Debug,Clone)]
pub struct Grant {
    pub task:u64,
    pub base:u64,
    pub builders:BTreeSet<u64>,
    pub budget:Cost,
    pub min_radius:f32,
    pub max_radius:f32,
    pub expires:u64,
}

/// L2/L0 report from a validated observation, not a projected supply
/// increase or a native debit receipt. No mutable SDK access.
#[derive(Debug,Clone,PartialEq)]
pub struct Facts {
    pub frame:u64,
    pub base:Option<u64>,
    pub free_supply:f32,
    pub supply_cap:u32,
    pub prerequisites_ready:bool,
    pub no_unfinished_pylon:bool,
    pub slot_open:bool,
    pub eligible_builders:BTreeSet<u64>,
}

#[derive(Debug,Clone)]
pub struct Request {
    pub based_on:u64,
    pub low_water:f32,
    pub decision:c::Decision,
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Reject { Unauthorized, Stale, SlotUsed, InvalidDecision, PreconditionsChanged }

impl Facts {
    pub(crate) fn permits(&self,base:u64,builders:&BTreeSet<u64>,low_water:f32)->bool{
        self.slot_open && self.base==Some(base) && self.prerequisites_ready
            && self.no_unfinished_pylon && self.supply_cap>0 && self.supply_cap<200
            && self.free_supply.is_finite() && self.free_supply>=0.0
            && self.free_supply<=self.supply_cap as f32
            && low_water.is_finite() && (0.0..=8.0).contains(&low_water)
            && self.free_supply<=low_water
            && !builders.is_disjoint(&self.eligible_builders)
    }
}

/// L1 chooses whether to create a new commitment. The grant is an
/// upper bound on authority, not an instruction to construct.
#[derive(Debug,Clone)]
pub struct Policy {
    pub grant:Grant,
    pub low_water:f32,
    pub task_timeout:u64,
}

impl Policy {
    pub fn decide(&self,f:&Facts)->Option<Request>{
        let g=&self.grant;
        if self.task_timeout==0 || f.frame>=g.expires
            || !f.permits(g.base,&g.builders,self.low_water){return None;}
        Some(Request{based_on:f.frame,low_water:self.low_water,
            decision:c::Decision{id:g.task,fixed_base:g.base,allowed_builders:g.builders.clone(),
                min_radius:g.min_radius,max_radius:g.max_radius,budget:g.budget,
                deadline:f.frame.saturating_add(self.task_timeout).min(g.expires),
                priority:c::Priority::PylonFirst}})
    }
}
