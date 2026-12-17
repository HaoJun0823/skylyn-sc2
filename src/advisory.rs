//! Alpha 14.2: read-only L1 assessments over an accepted adaptive report.
//! No Session mutation, grants, callbacks, paths, or native command handles.
//! Counts are observation proxies, not calibrated risk or combat strength.
use crate::{combat as f,economy::Pos,handoff as h,military as m,operation as op,portfolio as pf};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_CONTACTS:usize=128;
pub const MIN_NEW_SAMPLES:u64=2;
pub const APPROVAL_WINDOW:u64=8;

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Contact{pub tag:u64,pub pos:Pos}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Reason{
    NotWaiting,HigherPriority,InternalConflict,NoShortage,MultiShortage,Deadline,
    GrantLimit,TransferBusy,TargetPending,ContactLimit,HomeContact,QuotaLimit,NoDonor,Candidate,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Assessment{
    pub task:u64,pub team:u64,pub fresh_ready:u32,pub shortage:u32,pub active:u32,
    pub launch_slack:u64,pub home_contacts:u32,pub objective_contacts:u32,
    pub reason:Reason,pub donor_options:u32,pub review_return:bool,
}
/// Not a grant: no grant ID and no conversion/submit method. Only an exact
/// accepted-frame suggestion, not a reservation or a future feasibility proof.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Hint{
    pub actor:u64,pub from:u64,pub to:u64,pub from_team:u64,pub to_team:u64,
    pub expected_epoch:u64,pub expires:u64,pub min_new_samples:u64,
}
#[derive(Debug,Clone,PartialEq)]
pub struct Audit{
    pub frame:u64,pub observed_contacts:u64,pub contacts_complete:bool,pub contacts:Vec<Contact>,
    pub tasks:Vec<Assessment>,pub alternatives:u32,pub hint:Option<Hint>,
}

fn terminal(p:op::Phase)->bool{matches!(p,op::Phase::Finished|op::Phase::Paused|op::Phase::Cancelled)}
fn home(c:&pf::Candidate,d:&op::Decision)->bool{
    c.pos.map_or(false,|p|d.at_home(p))
}
fn guard(c:&pf::Candidate,a:&pf::Audit)->bool{
    c.state==m::MemberState::Guard && c.granted && !c.retired && c.claim.is_none()
        && !a.claims_after.contains_key(&c.tag) && c.idle && c.move_available==Some(true) && c.pos.is_some()
}
fn count(contacts:&[Contact],d:&op::Decision,at_home:bool)->u32{
    contacts.iter().filter(|c|if at_home{d.at_home(c.pos)}else{d.at_objective(c.pos)}).count() as u32
}

/// Called once after all accepted-step allocation/dispatch and claim
/// reconciliation. `settled` reads the real operation's historical effects.
/// No advice can bypass the independent request_fleet_transfer() checks.
pub(crate) fn evaluate(a:&pf::Audit,o:&f::Observation,mut settled:impl FnMut(u64,u64)->bool)->Option<(Audit,Vec<Hint>)>{
    let fleet=a.fleet.as_ref()?;
    let quota=&fleet.rebalance.as_ref()?.quotas_after;
    let book=a.handoff.as_ref()?;
    let tasks:BTreeMap<_,_>=a.tasks.iter().map(|t|(t.operation.decision.id,t)).collect();
    let mut observed_contacts=0u64;
    let mut contacts=Vec::new();
    for (&tag,e) in &o.enemies{
        if e.visible && e.ground && e.targetable{
            observed_contacts+=1;
            if contacts.len()<MAX_CONTACTS{contacts.push(Contact{tag,pos:e.pos});}
        }
    }
    let complete=observed_contacts<=MAX_CONTACTS as u64;
    let recorded:BTreeSet<_>=book.records.iter().map(|r|r.grant.actor).collect();
    let slot_busy=book.records.iter().any(|r|{
        let source=tasks[&r.grant.from].operation.decision.team;
        let target=tasks[&r.grant.to].operation.decision.team;
        source!=target && (r.status==h::Status::Pending || r.issued_frame==o.frame
            || matches!(r.status,h::Status::Cancelled|h::Status::Invalidated) && r.ended_frame==Some(o.frame))
    });
    let mut assessments=Vec::new();
    let mut options=Vec::new();
    // The cap is a report-level bound; truncation is a hard abstention.
    // Iterate rank order, but choose globally by an explicit lexicographic key.
    for t in &a.tasks{
        let d=&t.operation.decision;let phase=t.operation.phase;
        let active=t.operation.members.iter().filter(|m|m.status==f::MemberStatus::Active &&
            a.claims_after.get(&m.tag)==Some(&d.id)).count() as u32;
        let waiting=phase==op::Phase::Waiting;
        let fresh_ready=if waiting{a.candidates.iter().filter(|c|
            guard(c,a) && home(c,d) && fleet.members_after.get(&c.tag)==Some(&d.team)
                && !a.consumed_after.contains_key(&c.tag) && !book.leases_after.contains_key(&c.tag)
            ).count() as u32}else{0};
        let shortage=if waiting{d.members.saturating_sub(fresh_ready)}else{0};
        let home_contacts=count(&contacts,d,true);
        let objective_contacts=count(&contacts,d,false);
        let launch_slack=d.launch_deadline.saturating_sub(o.frame);
        let review_return=complete && matches!(phase,op::Phase::Advancing|op::Phase::Engaging)
            && active>0 && home_contacts==0 && objective_contacts>active;
        let request=a.allocations.iter().find(|r|r.request.task==d.id);
        let expires=d.launch_deadline.min(o.frame.saturating_add(APPROVAL_WINDOW));
        let mut donor_options=0u32;
        let reason=if !waiting{Reason::NotWaiting}
            else if request.map_or(false,|r|r.result==pf::Allocation::HigherPriority){Reason::HigherPriority}
            else if !request.map_or(false,|r|r.result==pf::Allocation::Insufficient){Reason::InternalConflict}
            else if shortage==0{Reason::NoShortage}
            else if shortage!=1{Reason::MultiShortage}
            else if expires.saturating_sub(o.frame)<=MIN_NEW_SAMPLES{Reason::Deadline}
            else if book.records.len()>=h::MAX_GRANTS{Reason::GrantLimit}
            else if slot_busy{Reason::TransferBusy}
            else if book.records.iter().any(|r|r.status==h::Status::Pending && r.grant.to==d.id){Reason::TargetPending}
            else if !complete{Reason::ContactLimit}
            else if home_contacts>0{Reason::HomeContact}
            else if quota[&d.team]>=8{Reason::QuotaLimit}
            else{
                for c in &a.candidates{
                    if !guard(c,a) || !home(c,d) || recorded.contains(&c.tag){continue;}
                    let Some(lease)=book.leases_after.get(&c.tag) else{continue;};
                    let Some(source)=tasks.get(&lease.task) else{continue;};
                    let sd=&source.operation.decision;
                    let donor=sd.team;
                    if lease.epoch!=1 || a.consumed_after.get(&c.tag)!=Some(&sd.id) || donor==d.team
                        || fleet.members_after.get(&c.tag)!=Some(&donor) || quota.get(&donor).copied().unwrap_or(0)==0
                        || source.operation.phase!=op::Phase::Finished || !home(c,sd)
                        || count(&contacts,sd,true)>0
                        || tasks.values().any(|x|x.operation.decision.team==donor && !terminal(x.operation.phase))
                        || !settled(sd.id,c.tag){continue;}
                    donor_options+=1;
                    options.push(((t.priority,launch_slack,objective_contacts,d.id,c.tag,sd.id),
                        Hint{actor:c.tag,from:sd.id,to:d.id,from_team:donor,to_team:d.team,
                            expected_epoch:1,expires,min_new_samples:MIN_NEW_SAMPLES}));
                }
                if donor_options==0{Reason::NoDonor}else{Reason::Candidate}
            };
        assessments.push(Assessment{task:d.id,team:d.team,fresh_ready,shortage,active,launch_slack,
            home_contacts,objective_contacts,reason,donor_options,review_return});
    }
    options.sort_by_key(|x|x.0);
    let ordered:Vec<_>=options.into_iter().map(|x|x.1).collect();
    Some((Audit{frame:o.frame,observed_contacts,contacts_complete:complete,contacts,tasks:assessments,
        alternatives:ordered.len() as u32,hint:ordered.first().copied()},ordered))
}
