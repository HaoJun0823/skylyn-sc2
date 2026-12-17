//! Alpha 13.3: bounded L1 task portfolio, deterministic L2 whole-group
//! allocation. Optional Alpha 13.4 task-epoch handoff, no new player grants.
use crate::{combat as f, fleet as fl, handoff as h, economy::Pos, local_graph as graph, military as m, navigation as nav, operation as op};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_TASKS:usize=4;
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Entry{
    /// Lower value means higher priority; equal priorities use task ID.
    pub priority:u16,
    pub decision:op::Decision,
    pub grant:op::Grant,
    pub navigation:nav::Policy,
    pub graph:graph::Policy,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Request{
    pub task:u64,pub priority:u16,pub count:u32,pub eligible:BTreeSet<u64>,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Allocation{Assigned,Insufficient,HigherPriority,InternalConflict}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct AllocationRecord{
    pub request:Request,pub available:BTreeSet<u64>,
    pub selected:BTreeSet<u64>,pub result:Allocation,
}
/// Strict priority with no partial commitment or backfill past a blocked
/// higher-priority waiting group. Input is validated by Session/Portfolio.
pub(crate) fn plan(pool:&BTreeSet<u64>,requests:Vec<Request>)->Vec<AllocationRecord>{
    plan_partitioned(pool,requests,None)
}
pub(crate) fn plan_partitioned(pool:&BTreeSet<u64>,mut requests:Vec<Request>,teams:Option<&BTreeMap<u64,u64>>)->Vec<AllocationRecord>{
    requests.sort_by_key(|r|(r.priority,r.task));
    let mut pool=pool.clone();
    let mut blocked=BTreeSet::new();
    requests.into_iter().map(|request|{
        let available:BTreeSet<_>=pool.intersection(&request.eligible).copied().collect();
        let partition=teams.map_or(0,|t|t[&request.task]);
        let (result,selected)=if blocked.contains(&partition){
            (Allocation::HigherPriority,BTreeSet::new())
        }else if available.len()<request.count as usize{
            blocked.insert(partition);(Allocation::Insufficient,BTreeSet::new())
        }else{
            let selected:BTreeSet<_>=available.iter().copied().take(request.count as usize).collect();
            for tag in &selected{pool.remove(tag);}
            (Allocation::Assigned,selected)
        };
        AllocationRecord{request,available,selected,result}
    }).collect()
}
pub(crate) struct Task{pub priority:u16,pub operation:op::Operation}
pub struct Portfolio{
    pub(crate) tasks:BTreeMap<u64,Task>,
    /// Historical first allocation tombstones. Only explicit handoff may reuse.
    pub(crate) consumed:BTreeMap<u64,u64>,
    pub(crate) handoff:Option<h::Book>,
    pub(crate) fleet:Option<fl::Fleet>,
    pub(crate) advisory:bool,
    pub(crate) feedback:Option<crate::feedback::State>,
    pub(crate) evaluation:Option<crate::evaluation::State>,
}
impl Portfolio{
    pub(crate) fn new(entries:Vec<Entry>,frame:u64)->Result<Self,f::Block>{
        if !(2..=MAX_TASKS).contains(&entries.len()){return Err(f::Block::InvalidDecision);}
        let mut tasks=BTreeMap::new();
        for e in entries{
            let mut operation=op::Operation::new(e.decision,e.grant,frame)?;
            operation.enable_navigation(e.navigation)?;
            operation.enable_graph(e.graph)?;
            if tasks.insert(e.decision.id,Task{priority:e.priority,operation}).is_some(){
                return Err(f::Block::InvalidDecision);
            }
        }
        Ok(Self{tasks,consumed:BTreeMap::new(),handoff:None,fleet:None,advisory:false,feedback:None,evaluation:None})
    }
    pub fn operation(&self,task:u64)->Option<&op::Operation>{self.tasks.get(&task).map(|t|&t.operation)}
    pub fn consumed(&self)->&BTreeMap<u64,u64>{&self.consumed}
    pub fn lease(&self,actor:u64)->Option<h::Lease>{self.handoff.as_ref()?.leases.get(&actor).copied()}
    pub fn handoff_record(&self,id:u64)->Option<h::Record>{self.handoff.as_ref()?.records.get(&id).copied()}
    /// Adaptive quotas are explicitly distinct from immutable initial grant.
    pub fn team_quota(&self,team:u64)->Option<u64>{
        self.fleet.as_ref()?.quotas.as_ref()?.get(&team).copied()
    }
    pub(crate) fn contains(&self,task:u64)->bool{self.tasks.contains_key(&task)}
    pub(crate) fn identity_in_use(&self,id:u64)->bool{self.contains(id)||self.fleet.as_ref().map_or(false,|f|f.teams.contains_key(&id))}
    pub fn team_of(&self,actor:u64)->Option<u64>{self.fleet.as_ref()?.members.get(&actor).copied()}
    pub(crate) fn order(&self)->Vec<u64>{
        let mut tags:Vec<_>=self.tasks.keys().copied().collect();
        tags.sort_by_key(|id|(self.tasks[id].priority,*id));tags
    }
    pub(crate) fn valid_graphs(&self,o:&f::Observation,graphs:&BTreeMap<u64,graph::Snapshot>)->bool{
        graphs.len()==self.tasks.len() && self.tasks.iter().all(|(id,t)|
            graphs.get(id).map_or(false,|g|g.valid(&t.operation.decision(),o)))
    }
}
#[derive(Debug,Clone,PartialEq)]
pub struct TaskAudit{
    pub priority:u16,pub phase_before:op::Phase,pub operation:op::Audit,
    pub navigation:op::NavigationAudit,pub graph:graph::Audit,
}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Candidate{
    pub tag:u64,pub state:m::MemberState,pub granted:bool,pub retired:bool,
    pub claim:Option<u64>,pub pos:Option<Pos>,pub idle:bool,pub move_available:Option<bool>,
}
#[derive(Debug,Clone,PartialEq)]
pub struct Audit{
    pub candidates:Vec<Candidate>,
    pub pool:BTreeSet<u64>,
    pub consumed_before:BTreeMap<u64,u64>,
    pub consumed_after:BTreeMap<u64,u64>,
    pub allocations:Vec<AllocationRecord>,
    pub tasks:Vec<TaskAudit>,
    /// After normal Session claim reconciliation; not native acceptance.
    pub claims_before_dispatch:BTreeMap<u64,u64>,
    pub claims_after:BTreeMap<u64,u64>,
    pub handoff:Option<h::Audit>,
    pub fleet:Option<fl::Audit>,
}

#[cfg(test)]
mod tests{
    use super::*;
    fn req(task:u64,priority:u16,count:u32)->Request{
        Request{task,priority,count,eligible:BTreeSet::from([40,41,42])}
    }
    #[test]
    fn simultaneous_groups_are_disjoint_and_priority_ordered(){
        let records=plan(&BTreeSet::from([40,41,42]),vec![req(8,2,1),req(9,1,2)]);
        assert_eq!(records[0].request.task,9);
        assert_eq!(records[0].selected,BTreeSet::from([40,41]));
        assert_eq!(records[1].selected,BTreeSet::from([42]));
    }
    #[test]
    fn strict_priority_no_partial_or_backfill(){
        let records=plan(&BTreeSet::from([40]),vec![req(8,2,1),req(9,1,2)]);
        assert_eq!(records[0].result,Allocation::Insufficient);
        assert_eq!(records[1].result,Allocation::HigherPriority);
        assert!(records.iter().all(|r|r.selected.is_empty()));
    }
    #[test]
    fn partition_blocking_does_not_stop_other_team(){
        let r=plan_partitioned(&BTreeSet::from([40]),vec![req(10,1,2),req(11,2,1),req(12,3,1)],
            Some(&BTreeMap::from([(10,7),(11,7),(12,8)])));
        assert_eq!(r[0].result,Allocation::Insufficient);
        assert_eq!(r[1].result,Allocation::HigherPriority);
        assert_eq!(r[2].selected,BTreeSet::from([40]));
    }
    #[test]
    fn tie_break_and_task_eligibility_are_stable(){
        let mut a=req(8,1,1);a.eligible=BTreeSet::from([42]);
        let records=plan(&BTreeSet::from([40,42]),vec![req(9,1,1),a]);
        assert_eq!(records[0].selected,BTreeSet::from([42]));
        assert_eq!(records[1].selected,BTreeSet::from([40]));
    }
}
