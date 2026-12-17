//! Alpha 14.4: read-only research measurement on one accepted observation stream.
//! No counterfactual execution, utility score, optimization or authorization.
use crate::{advisory as ad, feedback as fb, handoff as h, portfolio as pf};
use std::collections::BTreeMap;

#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub struct Policy {
    pub published_samples:u64,pub adjacent_switches:u64,
    pub adjacent_entries:u64,pub adjacent_withdrawals:u64,
}

#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub struct Confirmation {
    pub completed:u64,pub interrupted:u64,pub gap_censored:u64,
    pub total_frame_delay:u64,pub max_frame_delay:u64,
    pub pending_since:Option<u64>,
}

#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub struct Team {
    pub team:u64,pub initial_quota:u64,pub current_quota:u64,
    pub removed_slot_samples:u64,pub added_slot_samples:u64,
    pub waiting_shortage_samples:u64,
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Stage { Pending, GrantFailed, ConsumedNoReturn, ReturnedNoTerminal, TerminalObserved }

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Lifecycle {
    pub grant:u64,pub stage:Stage,
    pub resolution_frames:Option<u64>,
    pub commit_to_return_frames:Option<u64>,
    pub return_to_terminal_frames:Option<u64>,
    pub open_stage_age_frames:Option<u64>,
}

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Audit {
    pub frame:u64,pub samples:u64,pub continuous_pairs:u64,pub gap_pairs:u64,
    pub raw:Policy,pub filtered:Policy,pub stable:Policy,
    pub raw_filtered_differences:u64,pub filtered_stable_differences:u64,
    pub confirmation:Confirmation,pub transfers:u64,pub teams:Vec<Team>,
    pub lifecycles:Vec<Lifecycle>,
}

fn add(x:&mut u64,n:u64){*x=x.saturating_add(n);}
fn key(h:ad::Hint)->(u64,u64,u64,u64,u64,u64,u64){
    (h.actor,h.from,h.to,h.from_team,h.to_team,h.expected_epoch,h.min_new_samples)
}
fn eq(a:Option<ad::Hint>,b:Option<ad::Hint>)->bool{a.map(key)==b.map(key)}
fn policy(p:&mut Policy,previous:Option<ad::Hint>,now:Option<ad::Hint>,continuous:bool){
    if now.is_some(){add(&mut p.published_samples,1);}
    if continuous{
        match (previous,now){
            (Some(a),Some(b)) if key(a)!=key(b)=>add(&mut p.adjacent_switches,1),
            (None,Some(_))=>add(&mut p.adjacent_entries,1),
            (Some(_),None)=>add(&mut p.adjacent_withdrawals,1),
            _=>{}
        }
    }
}

fn lifecycle(t:&fb::Tracked,frame:u64)->Lifecycle{
    let resolution_frames=t.ended_frame.map(|e|e.saturating_sub(t.issued_frame));
    let mut a=Lifecycle{grant:t.grant,stage:Stage::Pending,resolution_frames,
        commit_to_return_frames:None,return_to_terminal_frames:None,open_stage_age_frames:None};
    match t.status{
        h::Status::Pending=>a.open_stage_age_frames=Some(frame.saturating_sub(t.issued_frame)),
        h::Status::Expired|h::Status::Cancelled|h::Status::Invalidated=>a.stage=Stage::GrantFailed,
        h::Status::Consumed=>{
            let commit=t.ended_frame.expect("consumed");
            if let Some(first)=t.first_return{
                a.commit_to_return_frames=Some(first.saturating_sub(commit));
                if let Some(effect)=t.first_terminal_effect{
                    a.stage=Stage::TerminalObserved;
                    a.return_to_terminal_frames=Some(effect.observed_frame.saturating_sub(first));
                }else{
                    a.stage=Stage::ReturnedNoTerminal;
                    a.open_stage_age_frames=Some(frame.saturating_sub(first));
                }
            }else{
                a.stage=Stage::ConsumedNoReturn;
                a.open_stage_age_frames=Some(frame.saturating_sub(commit));
            }
        }
    }
    a
}

#[derive(Default)]
pub(crate) struct State {
    raw:Policy,filtered:Policy,stable:Policy,previous:Option<[Option<ad::Hint>;3]>,
    continuous_pairs:u64,gap_pairs:u64,raw_filtered_differences:u64,filtered_stable_differences:u64,
    confirmation:Confirmation,pending:Option<ad::Hint>,transfers:u64,teams:BTreeMap<u64,Team>,
}
impl State {
    fn compare(&mut self,a:&ad::Audit,f:&fb::Audit){
        let now=[a.hint,f.preferred,f.hint];
        let prev=self.previous.unwrap_or([None;3]);
        policy(&mut self.raw,prev[0],now[0],f.continuous);
        policy(&mut self.filtered,prev[1],now[1],f.continuous);
        policy(&mut self.stable,prev[2],now[2],f.continuous);
        if self.previous.is_some(){
            if f.continuous{add(&mut self.continuous_pairs,1);}else{add(&mut self.gap_pairs,1);}
        }
        if !eq(now[0],now[1]){add(&mut self.raw_filtered_differences,1);}
        if !eq(now[1],now[2]){add(&mut self.filtered_stable_differences,1);}
        if let Some(start)=self.confirmation.pending_since{
            if !f.continuous{add(&mut self.confirmation.gap_censored,1);}
            else if matches!(f.mode,fb::Mode::Confirmed|fb::Mode::Switched) && eq(self.pending,f.hint){
                let delay=f.frame.saturating_sub(start);
                add(&mut self.confirmation.completed,1);
                add(&mut self.confirmation.total_frame_delay,delay);
                self.confirmation.max_frame_delay=self.confirmation.max_frame_delay.max(delay);
            }else{add(&mut self.confirmation.interrupted,1);}
        }
        // Current 14.3 confirmation uses exactly two reports: a pending
        // report always begins one attempt; the next accepted report resolves
        // it, interrupts it, or censors it across an observation gap.
        self.confirmation.pending_since=f.pending.map(|_|f.frame);
        self.pending=f.pending;
        self.previous=Some(now);
    }

    pub fn observe(&mut self,p:&pf::Audit,a:&ad::Audit,f:&fb::Audit)->Audit{
        self.compare(a,f);
        let fleet=p.fleet.as_ref().expect("evaluation fleet");
        let rebalance=fleet.rebalance.as_ref().expect("evaluation adaptive");
        add(&mut self.transfers,rebalance.transfers.len() as u64);
        for team in &fleet.teams{
            let initial=u64::from(team.max_members);
            let quota=rebalance.quotas_after[&team.id];
            let t=self.teams.entry(team.id).or_insert_with(||Team{team:team.id,initial_quota:initial,..Team::default()});
            t.current_quota=quota;
            // Discrete observed samples, not interpolated frame-time, lost
            // minerals or evidence that the settled donor needed the slot.
            add(&mut t.removed_slot_samples,initial.saturating_sub(quota));
            add(&mut t.added_slot_samples,quota.saturating_sub(initial));
            let shortage=a.tasks.iter().filter(|x|x.team==team.id)
                .map(|x|u64::from(x.shortage)).sum();
            add(&mut t.waiting_shortage_samples,shortage);
        }
        Audit{frame:f.frame,samples:f.tick,continuous_pairs:self.continuous_pairs,gap_pairs:self.gap_pairs,
            raw:self.raw.clone(),filtered:self.filtered.clone(),stable:self.stable.clone(),
            raw_filtered_differences:self.raw_filtered_differences,filtered_stable_differences:self.filtered_stable_differences,
            confirmation:self.confirmation.clone(),transfers:self.transfers,teams:self.teams.values().cloned().collect(),
            lifecycles:f.tracked.iter().map(|t|lifecycle(t,f.frame)).collect()}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn hint(to:u64,expires:u64)->ad::Hint{ad::Hint{actor:40,from:10,to,from_team:70,to_team:80,
        expected_epoch:1,expires,min_new_samples:2}}
    #[test]
    fn policy_counts_identity_and_only_continuous_transitions(){
        let mut p=Policy::default();
        policy(&mut p,None,Some(hint(11,17)),false);
        policy(&mut p,Some(hint(11,17)),Some(hint(11,18)),true);
        policy(&mut p,Some(hint(11,18)),Some(hint(12,19)),true);
        policy(&mut p,Some(hint(12,19)),None,false);
        policy(&mut p,None,Some(hint(12,30)),true);
        policy(&mut p,Some(hint(12,30)),None,true);
        assert_eq!(p,Policy{published_samples:4,adjacent_switches:1,adjacent_entries:1,adjacent_withdrawals:1});
    }
    #[test]
    fn saturated_metrics_do_not_wrap(){
        let mut p=Policy{published_samples:u64::MAX,..Policy::default()};
        policy(&mut p,None,Some(hint(11,20)),true);
        assert_eq!(p.published_samples,u64::MAX);
    }
}
