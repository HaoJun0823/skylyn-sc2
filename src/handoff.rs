//! Alpha 13.4: explicit, single-use transfer of an existing portfolio Actor.
//! Tenure epochs are Session-local task scope, NOT new player authority.
use crate::{combat as f,economy::Pos,operation as op};
use std::collections::BTreeMap;

pub const MAX_GRANTS:usize=32;
pub const QUIET_DISTANCE:f64=0.25;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Grant{
    pub id:u64,pub actor:u64,pub from:u64,pub to:u64,
    pub expected_epoch:u64,pub expires:u64,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Lease{pub task:u64,pub epoch:u64}
/// Diagnostic/scoped sink witness; never an independently executable token.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Permit{pub actor:u64,pub task:u64,pub epoch:u64,pub frame:u64}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Reject{Disabled,InvalidGrant,Duplicate,Capacity,Unauthorized,SourceNotSettled,TargetUnavailable}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status{Pending,Consumed,Expired,Cancelled,Invalidated}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Quiet{pub frame:u64,pub pos:Pos,pub count:u8}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Record{
    pub grant:Grant,pub issued_frame:u64,pub status:Status,
    pub ended_frame:Option<u64>,pub quiet:Option<Quiet>,
}
#[derive(Debug,Clone,Copy,PartialEq)]
pub(crate) struct Check{
    /// Permanent eligibility: source, target, current grant, Guard & lease.
    pub valid:bool,
    /// This observation is idle, within both homes, with Move available.
    pub idle_pos:Option<Pos>,
}
#[derive(Debug,Default)]
pub(crate) struct Book{
    pub leases:BTreeMap<u64,Lease>,
    pub records:BTreeMap<u64,Record>,
}
/// Conservative requirement: no returned attempt without its corresponding
/// terminal world-effect category. Still not a native cancellation proof.
pub(crate) fn settled(source:&op::Operation,actor:u64)->bool{
    let Some(finished)=source.finished_frame() else{return false;};
    source.phase()==op::Phase::Finished
        && source.members().get(&actor).map_or(false,|m|m.status==f::MemberStatus::Released
            && m.attempts.iter().all(|a|a.sdk_returned==Some(true) && a.effect.map_or(false,|(frame,e)|
                frame>a.frame && frame<=finished && matches!((a.action,e),
                    (f::Action::Move{..},f::Effect::Arrived)
                    |(f::Action::Attack(_),f::Effect::TargetHitsDecreased)
                    |(f::Action::Hold{..},f::Effect::StationaryObserved)))))
}
impl Book{
    pub fn request(&mut self,g:Grant,frame:u64)->Result<(),Reject>{
        if g.id==0 || g.actor==0 || g.from==0 || g.to==0 || g.from==g.to
            || g.expected_epoch!=1 || g.expires<=frame{return Err(Reject::InvalidGrant);}
        if self.records.contains_key(&g.id) || self.records.values().any(|r|r.grant.actor==g.actor){
            return Err(Reject::Duplicate);
        }
        if self.records.len()>=MAX_GRANTS{return Err(Reject::Capacity);}
        if self.leases.get(&g.actor)!=Some(&Lease{task:g.from,epoch:g.expected_epoch}){
            return Err(Reject::Unauthorized);
        }
        self.records.insert(g.id,Record{grant:g,issued_frame:frame,status:Status::Pending,
            ended_frame:None,quiet:None});Ok(())
    }
    fn finish(r:&mut Record,status:Status,frame:u64){
        r.status=status;r.ended_frame=Some(frame);
    }
    pub fn cancel(&mut self,id:u64,frame:u64)->bool{
        let Some(r)=self.records.get_mut(&id) else{return false;};
        if r.status!=Status::Pending{return false;}
        Self::finish(r,Status::Cancelled,frame);true
    }
    pub fn invalidate_actor(&mut self,actor:u64,frame:u64){
        for r in self.records.values_mut().filter(|r|r.grant.actor==actor && r.status==Status::Pending){
            Self::finish(r,Status::Invalidated,frame);
        }
    }
    pub fn observe(&mut self,frame:u64,mut check:impl FnMut(Grant)->Check){
        for r in self.records.values_mut().filter(|r|r.status==Status::Pending){
            if frame<=r.issued_frame{continue;}
            if frame>=r.grant.expires{Self::finish(r,Status::Expired,frame);continue;}
            let c=check(r.grant);
            if self.leases.get(&r.grant.actor)!=Some(&Lease{task:r.grant.from,epoch:r.grant.expected_epoch})
                || !c.valid{Self::finish(r,Status::Invalidated,frame);continue;}
            r.quiet=match c.idle_pos.filter(|p|p.valid()){
                None=>None,
                Some(pos)=>{
                    let count=if let Some(q)=r.quiet{
                        if q.frame>=frame{continue;}
                        if q.pos.distance2(pos)<=QUIET_DISTANCE.powi(2){q.count.saturating_add(1).min(2)}else{1}
                    }else{1};
                    Some(Quiet{frame,pos,count})
                }
            };
        }
    }
    pub fn ready(&self,actor:u64,frame:u64)->Option<u64>{
        self.records.values().find(|r|r.grant.actor==actor && r.status==Status::Pending
            && frame<r.grant.expires && r.quiet.map_or(false,|q|q.frame==frame && q.count==2)
            && self.leases.get(&actor)==Some(&Lease{task:r.grant.from,epoch:r.grant.expected_epoch}))
            .map(|r|r.grant.to)
    }
    pub fn eligible(&self,actor:u64,task:u64,frame:u64)->bool{
        !self.leases.contains_key(&actor) || self.ready(actor,frame)==Some(task)
    }
    /// Called only after a whole-group commit has been prechecked and launch
    /// succeeded. No fallible host operation or callback in this transaction.
    pub fn commit(&mut self,actor:u64,task:u64,frame:u64){
        debug_assert!(self.eligible(actor,task,frame));
        if self.leases.contains_key(&actor){
            let r=self.records.values_mut().find(|r|r.grant.actor==actor && r.grant.to==task
                && r.status==Status::Pending).expect("prevalidated transfer");
            Self::finish(r,Status::Consumed,frame);
            self.leases.insert(actor,Lease{task,epoch:2});
        }else{self.leases.insert(actor,Lease{task,epoch:1});}
    }
    pub fn permit(&self,actor:u64,task:u64,frame:u64)->Option<Permit>{
        self.leases.get(&actor).filter(|l|l.task==task).map(|l|Permit{actor,task,epoch:l.epoch,frame})
    }
    pub fn matches(&self,p:Permit,frame:u64,actor:u64,task:u64)->bool{
        p.frame==frame && p.actor==actor && p.task==task && p.epoch!=0
            && self.leases.get(&actor)==Some(&Lease{task,epoch:p.epoch})
    }
}
#[derive(Debug,Clone,PartialEq)]
pub struct Audit{
    pub leases_before:BTreeMap<u64,Lease>,pub leases_after:BTreeMap<u64,Lease>,
    pub records:Vec<Record>,
}
#[cfg(test)]
mod tests{
    use super::*;
    fn grant()->Grant{Grant{id:90,actor:40,from:10,to:11,expected_epoch:1,expires:20}}
    fn book()->Book{let mut b=Book::default();b.commit(40,10,1);b.request(grant(),5).unwrap();b}
    fn idle(x:f32)->Check{Check{valid:true,idle_pos:Some(Pos{x,y:2.0})}}
    #[test]
    fn two_fresh_frames_and_epoch_reject_old_permit(){
        let mut b=book();let old=b.permit(40,10,6).unwrap();
        b.observe(6,|_|idle(2.0));assert_eq!(b.ready(40,6),None);
        b.observe(9,|_|idle(2.0));assert_eq!(b.ready(40,9),Some(11));
        assert!(!b.eligible(40,12,9));b.commit(40,11,9);
        assert_eq!(b.leases[&40],Lease{task:11,epoch:2});
        assert_eq!(b.records[&90].status,Status::Consumed);
        assert!(!b.matches(Permit{frame:9,..old},9,40,10));
        assert!(b.matches(b.permit(40,11,9).unwrap(),9,40,11));
        assert!(!b.matches(Permit{epoch:1,..b.permit(40,11,9).unwrap()},9,40,11));
    }
    #[test]
    fn nonidle_or_drift_resets_quiet(){
        let mut b=book();b.observe(6,|_|idle(2.0));
        b.observe(7,|_|Check{valid:true,idle_pos:None});
        b.observe(8,|_|idle(2.0));b.observe(9,|_|idle(3.0));
        assert_eq!(b.ready(40,9),None);b.observe(10,|_|idle(3.0));assert_eq!(b.ready(40,10),Some(11));
    }
    #[test]
    fn repeat_same_frame_not_counted_and_expiry_is_exclusive(){
        let mut b=book();b.observe(5,|_|idle(2.0));assert_eq!(b.records[&90].quiet,None);
        b.observe(6,|_|idle(2.0));b.observe(6,|_|idle(2.0));assert_eq!(b.ready(40,6),None);
        b.observe(20,|_|idle(2.0));assert_eq!(b.records[&90].status,Status::Expired);
    }
    #[test]
    fn cancellation_invalidation_and_duplicate_are_final(){
        let mut b=book();assert_eq!(b.request(grant(),6),Err(Reject::Duplicate));
        assert!(b.cancel(90,6));assert!(!b.cancel(90,7));b.observe(8,|_|idle(2.0));
        assert_eq!(b.records[&90].status,Status::Cancelled);
        let mut b=book();b.invalidate_actor(40,6);assert_eq!(b.records[&90].status,Status::Invalidated);
    }
}
