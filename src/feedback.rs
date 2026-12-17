//! Alpha 14.3: bounded accepted-report memory, hysteresis and matched-grant
//! feedback. Advisory only: no mutable Session, sink, grants or task control.
use crate::{advisory as ad,combat as f,handoff as h,operation as op,portfolio as pf,
    session::{Call,Command,CombatEffectAudit}};
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_FRAME_GAP:u64=4;
pub const CONFIRM_SAMPLES:u8=2;
pub const FAILURE_COOLDOWN_SAMPLES:u64=2;

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Mode{Abstain,Confirming,Confirmed,Retain,HoldIncumbent,Switched}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Trend{
    pub task:u64,pub shortage_delta:Option<i32>,pub home_delta:Option<i32>,
    pub objective_delta:Option<i32>,pub rising_contact:bool,
    pub cooldown_samples:u64,pub return_review_streak:u8,pub review_return:bool,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct EffectFact{pub observed_frame:u64,pub admitted_frame:u64,pub kind:f::Effect}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Tracked{
    pub grant:u64,pub actor:u64,pub from:u64,pub to:u64,pub advice_frame:u64,
    pub issued_frame:u64,pub status:h::Status,pub ended_frame:Option<u64>,
    pub first_return:Option<u64>,pub returned_calls:u64,pub no_calls:u64,
    pub effect_records:u64,pub first_effect:Option<EffectFact>,
    pub first_terminal_effect:Option<EffectFact>,pub target_phase:op::Phase,
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Audit{
    pub frame:u64,pub tick:u64,pub previous_frame:Option<u64>,pub continuous:bool,
    pub trends:Vec<Trend>,pub available:u32,pub preferred:Option<ad::Hint>,
    pub pending:Option<ad::Hint>,pub pending_count:u8,pub mode:Mode,
    pub hint:Option<ad::Hint>,pub tracked:Vec<Tracked>,
}

fn same(a:ad::Hint,b:ad::Hint)->bool{
    a.actor==b.actor && a.from==b.from && a.to==b.to && a.from_team==b.from_team
        && a.to_team==b.to_team && a.expected_epoch==b.expected_epoch
        && a.min_new_samples==b.min_new_samples
}
#[derive(Debug,Default)]
struct Stabilizer{last:Option<ad::Hint>,pending:Option<(ad::Hint,u8)>}
impl Stabilizer{
    fn select(&mut self,continuous:bool,options:&[ad::Hint])->Mode{
        if !continuous{self.last=None;self.pending=None;}
        let Some(&best)=options.first() else{
            self.last=None;self.pending=None;return Mode::Abstain;
        };
        // Never reuse an old Hint object: find the same eligible identity in
        // the *current* option list, with the current exclusive expiry.
        let incumbent=self.last.and_then(|old|options.iter().copied().find(|&x|same(old,x)));
        if incumbent.map_or(false,|x|same(x,best)){
            self.last=Some(best);self.pending=None;return Mode::Retain;
        }
        let count=self.pending.filter(|(old,_)|same(*old,best))
            .map_or(1,|(_,n)|n.saturating_add(1));
        if count>=CONFIRM_SAMPLES{
            self.last=Some(best);self.pending=None;
            if incumbent.is_some(){Mode::Switched}else{Mode::Confirmed}
        }else{
            self.last=incumbent;self.pending=Some((best,count));
            if incumbent.is_some(){Mode::HoldIncumbent}else{Mode::Confirming}
        }
    }
}
struct Previous{
    frame:u64,complete:bool,tasks:BTreeMap<u64,ad::Assessment>,
    reviews:BTreeMap<u64,u8>,
}
#[derive(Default)]
pub(crate) struct State{
    tick:u64,previous:Option<Previous>,stable:Stabilizer,
    seen:BTreeSet<u64>,tracked:BTreeMap<u64,Tracked>,cooldowns:BTreeMap<u64,u64>,
}
fn failed(s:h::Status)->bool{matches!(s,h::Status::Expired|h::Status::Cancelled|h::Status::Invalidated)}
fn matches_grant(h:ad::Hint,g:h::Grant)->bool{
    h.actor==g.actor && h.from==g.from && h.to==g.to && h.expected_epoch==g.expected_epoch && h.expires==g.expires
}
impl State{
    pub(crate) fn published(&self)->Option<ad::Hint>{self.stable.last}
    /// Called exactly once for an accepted report, after the same-frame
    /// call/effect evidence was finalized. Memories are diagnostics only.
    pub fn observe(&mut self,a:&pf::Audit,raw:&ad::Audit,ordered:&[ad::Hint],
        calls:&[Call],effects:&[CombatEffectAudit])->Audit{
        let frame=raw.frame;
        let previous_frame=self.previous.as_ref().map(|p|p.frame);
        let continuous=previous_frame.map_or(false,|old|frame>old && frame-old<=MAX_FRAME_GAP);
        self.tick=self.tick.saturating_add(1);
        let tick=self.tick;
        let tasks:BTreeMap<_,_>=a.tasks.iter().map(|t|(t.operation.decision.id,&t.operation)).collect();
        let book=a.handoff.as_ref().expect("feedback adaptive mode");
        // Match the previously PUBLISHED hint, never merely the raw rank.
        // Matching is an association, not proof the hint caused approval.
        for r in &book.records{
            let g=r.grant;
            if self.seen.insert(g.id) && previous_frame==Some(r.issued_frame)
                && self.stable.last.map_or(false,|h|matches_grant(h,g)){
                self.tracked.insert(g.id,Tracked{grant:g.id,actor:g.actor,from:g.from,to:g.to,
                    advice_frame:r.issued_frame,issued_frame:r.issued_frame,status:h::Status::Pending,
                    ended_frame:None,first_return:None,returned_calls:0,no_calls:0,
                    effect_records:0,first_effect:None,first_terminal_effect:None,target_phase:tasks[&g.to].phase});
            }
            let Some(t)=self.tracked.get_mut(&g.id) else{continue;};
            if t.status==h::Status::Pending && failed(r.status){
                self.cooldowns.insert(g.to,tick.saturating_add(FAILURE_COOLDOWN_SAMPLES-1));
            }
            t.status=r.status;t.ended_frame=r.ended_frame;t.target_phase=tasks[&g.to].phase;
            if r.status!=h::Status::Consumed{continue;}
            let committed=r.ended_frame.expect("consumed grant");
            for c in calls{
                if c.task!=g.to || c.frame!=frame || c.frame<committed || c.witness.task_epoch!=Some(2){continue;}
                if !matches!(c.command,Command::Raid{actor,..}|Command::RaidRecovery{actor,..} if actor==g.actor){continue;}
                if c.sdk_returned{
                    t.returned_calls=t.returned_calls.saturating_add(1);
                    if t.first_return.is_none(){t.first_return=Some(frame);}
                }else{t.no_calls=t.no_calls.saturating_add(1);}
            }
            let mut observed:Vec<_>=effects.iter().filter(|e|e.actor==g.actor && e.task==g.to
                && e.admitted_frame>=committed && e.admitted_frame<frame
                && t.first_return.map_or(false,|f|f<=e.admitted_frame)).collect();
            observed.sort_by_key(|e|e.admitted_frame);
            for e in observed{
                let fact=EffectFact{observed_frame:frame,admitted_frame:e.admitted_frame,kind:e.effect};
                t.effect_records=t.effect_records.saturating_add(1);
                if t.first_effect.is_none(){t.first_effect=Some(fact);}
                if e.effect!=f::Effect::MovedCloser && t.first_terminal_effect.is_none(){t.first_terminal_effect=Some(fact);}
            }
        }
        self.cooldowns.retain(|_,until|*until>=tick);
        let mut trends=Vec::new();
        for x in &raw.tasks{
            let old=if continuous{self.previous.as_ref().and_then(|p|p.tasks.get(&x.task))}else{None};
            let contacts_known=raw.contacts_complete && self.previous.as_ref().map_or(false,|p|p.complete) && continuous;
            let short=old.filter(|p|p.reason!=ad::Reason::NotWaiting && x.reason!=ad::Reason::NotWaiting)
                .map(|p|x.shortage as i32-p.shortage as i32);
            let home=old.filter(|_|contacts_known).map(|p|x.home_contacts as i32-p.home_contacts as i32);
            let objective=old.filter(|_|contacts_known).map(|p|x.objective_contacts as i32-p.objective_contacts as i32);
            let streak=if x.review_return{
                if continuous{self.previous.as_ref().and_then(|p|p.reviews.get(&x.task)).copied().unwrap_or(0)
                    .saturating_add(1).min(CONFIRM_SAMPLES)}else{1}
            }else{0};
            trends.push(Trend{task:x.task,shortage_delta:short,home_delta:home,objective_delta:objective,
                rising_contact:objective.map_or(false,|d|d>0),
                cooldown_samples:self.cooldowns.get(&x.task).map_or(0,|until|until-tick+1),
                return_review_streak:streak,review_return:streak>=CONFIRM_SAMPLES});
        }
        let options:Vec<_>=ordered.iter().copied().filter(|h|trends.iter().any(|t|
            t.task==h.to && !t.rising_contact && t.cooldown_samples==0)).collect();
        let mode=self.stable.select(continuous,&options);
        self.previous=Some(Previous{frame,complete:raw.contacts_complete,
            tasks:raw.tasks.iter().map(|a|(a.task,a.clone())).collect(),
            reviews:trends.iter().map(|t|(t.task,t.return_review_streak)).collect()});
        Audit{frame,tick,previous_frame,continuous,trends,available:options.len() as u32,
            preferred:options.first().copied(),pending:self.stable.pending.map(|(h,_)|h),
            pending_count:self.stable.pending.map_or(0,|(_,n)|n),mode,hint:self.stable.last,
            tracked:self.tracked.values().cloned().collect()}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn hint(to:u64,expires:u64)->ad::Hint{ad::Hint{actor:40,from:10,to,from_team:70,to_team:80,
        expected_epoch:1,expires,min_new_samples:2}}
    #[test]
    fn confirmation_ignores_expiry_but_publishes_current(){
        let mut s=Stabilizer::default();
        assert_eq!(s.select(false,&[hint(11,17)]),Mode::Confirming);assert!(s.last.is_none());
        assert_eq!(s.select(true,&[hint(11,18)]),Mode::Confirmed);assert_eq!(s.last,Some(hint(11,18)));
        assert_eq!(s.select(true,&[hint(11,19)]),Mode::Retain);assert_eq!(s.last,Some(hint(11,19)));
    }
    #[test]
    fn challenger_needs_two_samples_and_retains_only_eligible_incumbent(){
        let mut s=Stabilizer::default();s.select(false,&[hint(11,17)]);
        s.select(true,&[hint(11,18)]);
        assert_eq!(s.select(true,&[hint(12,19),hint(11,19)]),Mode::HoldIncumbent);
        assert_eq!(s.last,Some(hint(11,19)));
        assert_eq!(s.select(true,&[hint(12,20),hint(11,20)]),Mode::Switched);
        assert_eq!(s.last,Some(hint(12,20)));
        assert_eq!(s.select(true,&[hint(11,21)]),Mode::Confirming);assert!(s.last.is_none());
    }
    #[test]
    fn observation_gap_and_abstention_reset_streak(){
        let mut s=Stabilizer::default();s.select(false,&[hint(11,17)]);
        assert_eq!(s.select(false,&[hint(11,24)]),Mode::Confirming);
        assert_eq!(s.select(true,&[]),Mode::Abstain);assert!(s.pending.is_none());
        assert_eq!(s.select(true,&[hint(11,26)]),Mode::Confirming);
        assert!(s.last.is_none());
    }
}
