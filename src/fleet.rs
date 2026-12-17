//! Alpha 14.0: explicit combat Team partitions over one production reserve.
//! Alpha 14.1 opt-in: one explicit, settled quota+member transfer at a time.
//! No grant expansion, automatic cross-Team reassignment or composite Actor.
use crate::{combat as f,economy::Pos,handoff as h,local_graph as g,portfolio as pf};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_TEAMS:usize=4;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct TeamGrant{
    pub id:u64,pub parent:u64,pub priority:u16,
    /// Immutable initial cumulative allocation, not a live unit count.
    /// Adaptive mode maintains the separate current quota ledger.
    pub max_members:u32,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Permit{pub team:u64,pub task:h::Permit}
pub(crate) struct Fleet{
    pub teams:BTreeMap<u64,TeamGrant>,
    /// Persistent Team enrollment, even after an Actor is lost or revoked.
    /// No automatic quota replenishment. Adaptive mode moves one existing
    /// quota token together with its enrolled Actor, never a new grant.
    pub members:BTreeMap<u64,u64>,
    pub separation:f32,
    pub parent:u64,
    pub capacity:u32,
    pub quotas:Option<BTreeMap<u64,u64>>,
    /// Last accepted dispatch snapshot, not a same-boundary external cancel.
    pub terminal_teams:BTreeSet<u64>,
}
impl Fleet{
    pub fn new(grants:Vec<TeamGrant>,entries:&[pf::Entry],parent:u64,capacity:u32,separation:f32)->Option<Self>{
        if parent==0 || !(2..=MAX_TEAMS).contains(&grants.len()) || !(2..=pf::MAX_TASKS).contains(&entries.len())
            || !separation.is_finite() || !(1.0..=3.0).contains(&separation){return None;}
        let mut teams=BTreeMap::new();
        let mut sum=0u32;
        for t in grants{
            if t.id==0 || t.id==parent || t.parent!=parent || !(1..=8).contains(&t.max_members)
                || teams.insert(t.id,t).is_some(){return None;}
            sum=sum.checked_add(t.max_members)?;
        }
        if sum>capacity{return None;}
        if entries.iter().any(|e|teams.contains_key(&e.decision.id)
            || !teams.get(&e.decision.team).map_or(false,|t|e.decision.members<=t.max_members)
            || e.decision.step<separation)
            || teams.keys().any(|id|!entries.iter().any(|e|e.decision.team==*id)){return None;}
        Some(Self{teams,members:BTreeMap::new(),separation,parent,capacity,quotas:None,terminal_teams:BTreeSet::new()})
    }
    pub fn enable_adaptive(&mut self){
        self.quotas=Some(self.teams.values().map(|t|(t.id,u64::from(t.max_members))).collect());
    }
    fn quota(&self,team:u64)->u64{
        self.quotas.as_ref().map_or(u64::from(self.teams[&team].max_members),|q|q[&team])
    }
    pub fn can_transfer(&self,actor:u64,from:u64,to:u64)->bool{
        self.quotas.is_some() && from!=to && self.allows(actor,from)
            && self.teams.contains_key(&to) && self.quota(from)>0 && self.quota(to)<8
    }
    /// Called only after whole-group launch succeeds and all inputs were
    /// prechecked. The single pending cross-Team grant excludes competition
    /// for quota; no callback or fallible host operation in this commit.
    pub fn transfer(&mut self,event:Transfer){
        assert!(self.can_transfer(event.actor,event.from,event.to),"prevalidated quota transfer");
        let q=self.quotas.as_mut().expect("adaptive fleet");
        *q.get_mut(&event.from).expect("source quota")-=1;
        *q.get_mut(&event.to).expect("target quota")+=1;
        self.members.insert(event.actor,event.to);
    }
    /// Enrollment is independent of task claims. Current cumulative quota,
    /// priority then Team ID, smallest eligible reserve tag first.
    pub fn enroll(&mut self,pool:&BTreeSet<u64>)->Vec<(u64,u64)>{
        let mut ids:Vec<_>=self.teams.values().copied().collect();
        ids.sort_by_key(|t|(t.priority,t.id));
        let mut reserve=pool.clone();reserve.retain(|tag|!self.members.contains_key(tag));
        let mut events=Vec::new();
        for team in ids{
            let count=self.members.values().filter(|&&id|id==team.id).count();
            let cap=(self.quota(team.id) as usize).saturating_sub(count);
            let tags:Vec<_>=reserve.iter().copied().take(cap).collect();
            for tag in tags{
                reserve.remove(&tag);self.members.insert(tag,team.id);events.push((tag,team.id));
            }
        }
        events
    }
    pub fn allows(&self,actor:u64,team:u64)->bool{self.members.get(&actor)==Some(&team)}
    pub fn permit(&self,team:u64,task:h::Permit)->Option<Permit>{
        self.allows(task.actor,team).then_some(Permit{team,task})
    }
}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct ActorFact{pub pos:Pos,pub order:f::Order}
/// Per-frame advisory board. No physical path/footprint or native order lock.
#[derive(Debug,Clone,PartialEq)]
pub struct Board{
    pub frame:u64,pub separation:f32,pub actors:BTreeMap<u64,ActorFact>,
    pub opening:Vec<g::Reservation>,pub closing:Vec<g::Reservation>,
}
impl Board{
    pub(crate) fn free(&self,frame:u64,actor:u64,point:Pos)->bool{
        self.frame==frame && self.actors.contains_key(&actor) &&
            g::endpoint_free(g::Policy{task:0,team:0,separation:self.separation},actor,point,
                self.actors.iter().map(|(&tag,a)|(tag,a.pos)),&self.closing)
    }
    pub(crate) fn returned(&mut self,actor:u64,point:Pos){
        self.closing.push(g::Reservation{actor,point,source:g::Source::Returned});
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Transfer{pub actor:u64,pub from:u64,pub to:u64,pub grant:u64}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct RebalanceAudit{
    pub quotas_before:BTreeMap<u64,u64>,pub quotas_after:BTreeMap<u64,u64>,
    pub transfers:Vec<Transfer>,
}
#[derive(Debug,Clone,PartialEq)]
pub struct Audit{
    pub parent:u64,pub capacity:u32,pub teams:Vec<TeamGrant>,
    pub members_before:BTreeMap<u64,u64>,pub members_after:BTreeMap<u64,u64>,
    pub enrollments:Vec<(u64,u64)>,pub board:Board,
    pub rebalance:Option<RebalanceAudit>,
}
#[cfg(test)]
mod tests{
    use super::*;
    fn fleet()->Fleet{
        let teams=[TeamGrant{id:8,parent:6,priority:2,max_members:1},
            TeamGrant{id:7,parent:6,priority:1,max_members:1}].into_iter().map(|t|(t.id,t)).collect();
        Fleet{teams,members:BTreeMap::new(),separation:2.0,parent:6,capacity:2,quotas:None,terminal_teams:BTreeSet::new()}
    }
    #[test]
    fn enroll_partitions_and_retains_cumulative_quota(){
        let mut f=fleet();assert_eq!(f.enroll(&BTreeSet::from([40,41,42])),vec![(40,7),(41,8)]);
        assert!(f.enroll(&BTreeSet::from([42])).is_empty());
        assert!(f.allows(40,7));assert!(!f.allows(40,8));
    }
    #[test]
    fn team_permit_requires_membership(){
        let mut f=fleet();f.enroll(&BTreeSet::from([40]));
        let p=h::Permit{actor:40,task:10,epoch:1,frame:5};
        assert!(f.permit(7,p).is_some());assert!(f.permit(8,p).is_none());
    }
    #[test]
    fn board_checks_positions_and_returned_endpoints(){
        let p=Pos{x:2.0,y:2.0};let q=Pos{x:5.0,y:2.0};
        let mut b=Board{frame:7,separation:2.0,actors:BTreeMap::from([
            (40,ActorFact{pos:p,order:f::Order::Idle}),(41,ActorFact{pos:p,order:f::Order::Idle})]),
            opening:vec![],closing:vec![]};
        assert!(b.free(7,40,q));b.returned(40,q);
        assert!(!b.free(7,41,q));assert!(!b.free(6,40,q));assert!(b.free(7,40,q));
    }

    #[test]
    fn adaptive_transfer_conserves_quota_and_membership(){
        let mut f=fleet();f.enable_adaptive();
        f.enroll(&BTreeSet::from([40]));
        assert!(f.can_transfer(40,7,8));
        f.transfer(Transfer{actor:40,from:7,to:8,grant:90});
        assert_eq!(f.quotas,Some(BTreeMap::from([(7,0),(8,2)])));
        assert_eq!(f.members,BTreeMap::from([(40,8)]));
        assert_eq!(f.enroll(&BTreeSet::from([40,41,42])),vec![(41,8)]);
        assert!(!f.allows(40,7));assert!(!f.can_transfer(40,7,8));
    }
    #[test]
    fn transfer_requires_explicit_adaptive_mode_and_headroom(){
        let mut f=fleet();f.enroll(&BTreeSet::from([40]));
        assert!(!f.can_transfer(40,7,8));f.enable_adaptive();
        *f.quotas.as_mut().unwrap().get_mut(&8).unwrap()=8;
        assert!(!f.can_transfer(40,7,8));assert!(!f.can_transfer(40,7,9));
    }
}
