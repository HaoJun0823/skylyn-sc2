//! P06b: the same Session and command sink used by the native scenario.
//! Synthetic observations, not simulated SC2 physics or native evidence.
use skylyn_sc2::{budget as b,economy as e,production as p,session as s};
use std::collections::BTreeSet;

fn cost(minerals:u32,supply:f32)->p::Cost{p::Cost{minerals,gas:0,supply}}
fn pos(x:f32,y:f32)->e::Pos{e::Pos{x,y}}
fn obs(frame:u64,bank:u32,tags:&[u64])->s::Observation{
    let worker=e::Worker{pos:pos(0.0,0.0),order:e::Order::Idle,gather_available:Some(true)};
    s::Observation{
        production:p::Observation{frame,resources:cost(bank,8.0),
            probe_rule:Some(p::Rule{cost:cost(50,1.0),available:true}),
            nexus:Some(p::Nexus{tag:9,ready:true,idle:true,train_probe_available:Some(true),
                probe_order_observed:false}),
            ready_probes:tags.iter().copied().collect()},
        mining:e::Observation{frame,base:Some((9,pos(0.0,0.0))),
            workers:tags.iter().map(|&t|(t,worker)).collect(),
            patches:[(20,e::Patch{pos:pos(-3.0,0.0),visible_neutral_mineral:true,contents:Some(1000)}),
                (21,e::Patch{pos:pos(3.0,0.0),visible_neutral_mineral:true,contents:Some(1000)})].into_iter().collect(),
            collected_minerals:Some(0.0)}
    }
}
fn ordered(frame:u64,tags:&[u64])->s::Observation{
    let mut o=obs(frame,0,tags);
    let n=o.production.nexus.as_mut().unwrap();
    n.idle=false;n.probe_order_observed=true;
    o
}
fn initial()->s::Session{
    s::Session::new(s::Decision{
        production:p::Decision{id:1,fixed_nexus:9,budget:cost(50,1.0),deadline:100},
        mining:e::Decision{id:2,fixed_base:9,workers:BTreeSet::from([1,2]),radius:14.0}},
        s::Grant{producer:9,miners:BTreeSet::from([1,2])},obs(0,50,&[1,2])).unwrap()
}
fn policy(count:u32,budget:u32)->p::BatchPolicy{
    p::BatchPolicy{count,total_budget:cost(budget,count as f32),attempt_timeout:8}
}
fn grant(max:u32)->s::WorkforceGrant{
    s::WorkforceGrant{production_task:1,producer:9,mining_task:2,max_new_workers:max}
}
fn start(count:u32,max:u32,budget:u32)->s::Session{
    let mut s=initial();s.enable_workforce(policy(count,budget),grant(max)).unwrap();s
}
#[derive(Default)]
struct Sink{fail_train:bool}
impl s::CommandSink for Sink{
    fn invoke(&mut self,c:s::Command)->bool{
        !self.fail_train || !matches!(c,s::Command::TrainProbe{..})
    }
}
fn step(s:&mut s::Session,o:s::Observation)->s::StepReport{
    s.step(o,&mut Sink::default()).unwrap()
}
fn trains(r:&s::StepReport)->usize{
    r.calls.iter().filter(|c|matches!(c.command,s::Command::TrainProbe{..})).count()
}
fn gathers(r:&s::StepReport,tag:u64)->bool{
    r.calls.iter().any(|c|matches!(c.command,s::Command::Gather{worker,..} if worker==tag))
}
fn first(s:&mut s::Session,bank:u32)->s::StepReport{
    assert_eq!(trains(&step(s,obs(1,50,&[1,2]))),1);
    assert_eq!(trains(&step(s,ordered(2,&[1,2]))),0);
    step(s,obs(3,bank,&[1,2,3]))
}

#[test]
fn persistent_counted_task_reuses_producer_and_assigns_new_actor(){
    let mut s=start(2,2,100);
    let r=first(&mut s,50);
    assert_eq!(r.workforce_event,Some(s::WorkerEvent{tag:3,frame:3,outcome:s::WorkerAdmission::Granted}));
    assert!(gathers(&r,3));
    assert_eq!(s.activity(3),Some(s::Activity::Task(2)));
    assert_eq!(trains(&r),1);
    assert_eq!(s.activity(9),Some(s::Activity::Task(1)));
    assert_eq!(s.production().status(),p::Status::Running);
    assert_eq!(s.production().acquisitions()[0].evidence.attribution,p::Attribution::Unconfirmed);
    assert_eq!(s.production().acquisitions()[0].attempt.matching_order_frame,Some(2));
    assert_eq!(s.production().acquisitions()[0].number,1);
    assert_eq!(s.production().attempt().unwrap().admitted_frame,3);
    assert_eq!(s.production().evidence(),None);
    let r=step(&mut s,ordered(4,&[1,2,3]));assert_eq!(trains(&r),0);
    let r=step(&mut s,obs(5,50,&[1,2,3,4]));
    assert_eq!(trains(&r),0);assert!(gathers(&r,4));
    assert_eq!(s.production().status(),p::Status::Completed);
    assert_eq!(s.activity(9),Some(s::Activity::Guard));
    assert_eq!(s.production().batch_progress().unwrap(),p::BatchProgress{
        target:2,acquired:2,observed_ready:2,admitted:2,committed:cost(100,2.0)});
    assert!(s.holds().is_empty());
    assert_eq!(s.new_worker_grants(),&BTreeSet::from([3,4]));
    assert_eq!(trains(&step(&mut s,obs(6,100,&[1,2,3,4,5]))),0);
    assert_eq!(s.activity(5),None);
}

#[test]
fn previous_hold_reconciles_before_next_reservation(){
    let mut s=start(2,2,100);let r=first(&mut s,50);
    let old=b::Hold{cost:cost(50,1.0),admitted_frame:1};
    let new=b::Hold{cost:cost(50,1.0),admitted_frame:3};
    assert_eq!(r.budget_events,vec![
        b::Event::Released{task:1,hold:old,reason:b::ReleaseReason::ObservedReconciliation{evidence_frame:3}},
        b::Event::Reserved{task:1,hold:new}]);
    assert_eq!(s.holds().get(&1),Some(&new));
}

#[test]
fn loss_does_not_erase_acquired_count_or_create_replacement_goal(){
    let mut s=start(2,2,100);first(&mut s,50);
    step(&mut s,ordered(4,&[1,2]));
    assert_eq!(s.activity(3),None);
    step(&mut s,obs(5,50,&[1,2,4]));
    let progress=s.production().batch_progress().unwrap();
    assert_eq!((progress.acquired,progress.observed_ready,progress.admitted),(2,1,2));
    assert_eq!(s.production().status(),p::Status::Completed);
    assert_eq!(s.new_worker_grants(),&BTreeSet::from([3,4]));
    assert_eq!(trains(&step(&mut s,obs(6,100,&[1,2,3,4]))),0);
    assert_eq!(s.activity(3),None);
}

#[test]
fn cumulative_grant_cap_is_not_refilled_by_revocation(){
    let mut s=start(2,1,100);first(&mut s,50);s.revoke(3);
    step(&mut s,ordered(4,&[1,2,3]));
    let r=step(&mut s,obs(5,50,&[1,2,3,4]));
    assert_eq!(r.workforce_event.unwrap().outcome,s::WorkerAdmission::LimitReached);
    assert!(!gathers(&r,3));assert!(!gathers(&r,4));
    assert_eq!(s.activity(3),None);assert_eq!(s.activity(4),None);
    assert_eq!(s.new_worker_grants(),&BTreeSet::from([3]));
    assert_eq!(s.production().status(),p::Status::Completed);
}

#[test]
fn zero_future_grant_is_valid_and_never_controls_new_probe(){
    let mut s=start(1,0,50);let r=first(&mut s,50);
    assert_eq!(s.production().status(),p::Status::Completed);
    assert_eq!(r.workforce_event.unwrap().outcome,s::WorkerAdmission::LimitReached);
    assert!(!gathers(&r,3));assert_eq!(s.activity(3),None);
}

#[test]
fn cumulative_budget_cap_pauses_unfinished_commitment(){
    let mut s=start(3,3,75);let r=first(&mut s,500);
    assert_eq!(trains(&r),0);
    assert_eq!(r.production_block,Some(p::Reason::BudgetExceeded));
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::BudgetExceeded));
    assert_eq!(s.production().batch_progress().unwrap().acquired,1);
    assert_eq!(s.activity(9),Some(s::Activity::Guard));
    assert_eq!(s.activity(3),Some(s::Activity::Task(2)));
    assert!(s.holds().is_empty());
}

#[test]
fn insufficient_bank_waits_without_losing_partial_progress(){
    let mut s=start(2,2,100);let r=first(&mut s,0);
    assert_eq!(r.production_block,Some(p::Reason::ResourcesUnavailable));
    assert_eq!(s.production().status(),p::Status::Waiting);
    assert_eq!(s.production().batch_progress().unwrap().acquired,1);
    assert_eq!(trains(&step(&mut s,obs(4,50,&[1,2,3]))),1);
}

#[test]
fn ambiguous_candidates_pause_without_grants_or_release(){
    let mut s=start(2,2,100);
    step(&mut s,obs(1,50,&[1,2]));step(&mut s,ordered(2,&[1,2]));
    let r=step(&mut s,obs(3,100,&[1,2,3,4]));
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::AmbiguousNewUnits));
    assert_eq!(s.production().batch_candidates(),Some(&BTreeSet::from([3,4])));
    assert!(s.production().acquisitions().is_empty());
    assert!(r.workforce_event.is_none());assert_eq!(trains(&r),0);
    assert!(s.holds().contains_key(&1));assert_eq!(s.activity(3),None);
}

#[test]
fn new_tag_before_or_on_first_matching_order_is_not_a_candidate(){
    let mut s=start(2,2,100);
    step(&mut s,obs(1,50,&[1,2]));
    step(&mut s,obs(2,0,&[1,2,3]));
    step(&mut s,ordered(3,&[1,2,3,4]));
    let r=step(&mut s,obs(4,100,&[1,2,3,4]));
    assert_eq!(s.production().status(),p::Status::Running);
    assert!(s.production().acquisitions().is_empty());assert!(r.workforce_event.is_none());
    step(&mut s,obs(9,100,&[1,2,3,4]));
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::EffectUnconfirmed));
    assert_eq!(s.activity(3),None);assert_eq!(s.activity(4),None);
}

#[test]
fn disappearing_candidate_is_not_accepted_on_reappearance(){
    let mut s=start(2,2,100);
    step(&mut s,obs(1,50,&[1,2]));step(&mut s,ordered(2,&[1,2]));
    step(&mut s,ordered(3,&[1,2,3]));
    step(&mut s,ordered(4,&[1,2]));
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::EffectUnconfirmed));
    let r=step(&mut s,obs(5,100,&[1,2,3]));
    assert!(r.workforce_event.is_none());assert_eq!(s.activity(3),None);
    assert!(s.production().acquisitions().is_empty());
}

#[test]
fn producer_loss_keeps_first_acquisition_and_unresolved_hold(){
    let mut s=start(2,2,100);first(&mut s,50);
    step(&mut s,ordered(4,&[1,2,3]));
    let mut o=obs(5,100,&[1,2,3,4]);o.production.nexus=None;o.mining.base=None;
    let r=step(&mut s,o);
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::MissingFixedNexus));
    assert_eq!(s.production().batch_progress().unwrap().acquired,1);
    assert_eq!(s.production().batch_late_seen().unwrap().get(&4),Some(&5));
    assert!(s.holds().contains_key(&1));assert!(r.workforce_event.is_none());
    assert_eq!(s.activity(9),None);assert_eq!(s.activity(4),None);
    let r=step(&mut s,obs(6,100,&[1,2,3,4]));
    assert_eq!(trains(&r),0);assert!(s.holds().contains_key(&1));
}

#[test]
fn revoke_producer_does_not_grant_late_unit_or_cancel_native_order(){
    let mut s=start(2,2,100);
    step(&mut s,obs(1,50,&[1,2]));step(&mut s,ordered(2,&[1,2]));
    s.revoke(9);
    let r=step(&mut s,obs(3,100,&[1,2,3]));
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::Unauthorized));
    assert_eq!(s.production().batch_late_seen().unwrap().get(&3),Some(&3));
    assert!(r.workforce_event.is_none());assert_eq!(trains(&r),0);
    assert_eq!(s.activity(3),None);assert!(s.holds().contains_key(&1));
}

#[test]
fn cancellation_of_mining_does_not_revoke_independent_production(){
    let mut s=start(1,1,50);
    step(&mut s,obs(1,50,&[1,2]));s.cancel_mining();
    step(&mut s,ordered(2,&[1,2]));
    let r=step(&mut s,obs(3,50,&[1,2,3]));
    assert_eq!(s.production().status(),p::Status::Completed);
    assert_eq!(r.workforce_event.unwrap().outcome,s::WorkerAdmission::MiningRejected(e::Block::Inactive));
    assert_eq!(s.activity(3),None);assert!(!gathers(&r,3));
}

#[test]
fn no_call_pauses_and_releases_hold_without_retry(){
    let mut s=start(2,2,100);
    let r=s.step(obs(1,50,&[1,2]),&mut Sink{fail_train:true}).unwrap();
    assert_eq!(trains(&r),1);
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::SdkNotCalled));
    assert_eq!(s.production().batch_progress().unwrap().admitted,1);
    assert!(s.holds().is_empty());
    assert_eq!(r.budget_events.len(),2);
    assert_eq!(trains(&step(&mut s,obs(2,100,&[1,2,3]))),0);
    assert_eq!(s.activity(3),None);
}

#[test]
fn retired_tag_cannot_be_granted_by_future_policy(){
    let mut s=start(1,1,50);s.revoke(3);
    let r=first(&mut s,50);
    assert_eq!(r.workforce_event.unwrap().outcome,s::WorkerAdmission::IdentityConflict);
    assert_eq!(s.activity(3),None);assert!(!gathers(&r,3));
}

#[test]
fn new_worker_outside_base_scope_is_not_assigned(){
    let mut s=start(1,1,50);
    step(&mut s,obs(1,50,&[1,2]));step(&mut s,ordered(2,&[1,2]));
    let mut o=obs(3,50,&[1,2,3]);o.mining.workers.get_mut(&3).unwrap().pos=pos(100.0,0.0);
    let r=step(&mut s,o);
    assert_eq!(r.workforce_event.unwrap().outcome,s::WorkerAdmission::MiningRejected(e::Block::OutsideScope));
    assert_eq!(s.activity(3),None);assert!(!gathers(&r,3));
}

#[test]
fn authorized_new_worker_does_not_overwrite_existing_native_order(){
    let mut s=start(1,1,50);
    step(&mut s,obs(1,50,&[1,2]));step(&mut s,ordered(2,&[1,2]));
    let mut o=obs(3,50,&[1,2,3]);o.mining.workers.get_mut(&3).unwrap().order=e::Order::Other;
    let r=step(&mut s,o);
    assert_eq!(r.workforce_event.unwrap().outcome,s::WorkerAdmission::Granted);
    assert_eq!(s.activity(3),Some(s::Activity::Task(2)));assert!(!gathers(&r,3));
}

#[test]
fn opt_in_rejects_wrong_grant_and_cannot_be_changed_after_step(){
    let mut s=initial();let mut g=grant(2);g.mining_task=99;
    assert_eq!(s.enable_workforce(policy(2,100),g),Err(s::Error::Unauthorized));
    assert!(s.production().batch_policy().is_none());
    s.enable_workforce(policy(2,100),grant(2)).unwrap();
    assert_eq!(s.enable_workforce(policy(3,150),grant(3)),Err(s::Error::Unauthorized));
    let mut s=initial();step(&mut s,obs(1,0,&[1,2]));
    assert_eq!(s.enable_workforce(policy(2,100),grant(2)),Err(s::Error::Production(p::Reason::Inactive)));
}

#[test]
fn invalid_or_stale_observation_cannot_change_progress(){
    let mut s=start(2,2,100);step(&mut s,obs(1,50,&[1,2]));
    let mut bad=obs(2,100,&[1,2,3]);bad.mining.frame=3;
    assert_eq!(s.step(bad,&mut Sink::default()).unwrap_err(),s::Error::InconsistentObservation);
    assert_eq!(s.step(obs(1,100,&[1,2,3]),&mut Sink::default()).unwrap_err(),s::Error::Stale);
    assert_eq!(s.production().batch_progress().unwrap().acquired,0);
    assert_eq!(s.activity(3),None);
    step(&mut s,ordered(2,&[1,2]));
    assert_eq!(step(&mut s,obs(3,0,&[1,2,3])).workforce_event.unwrap().outcome,s::WorkerAdmission::Granted);
}

#[test]
fn cancel_after_partial_progress_preserves_history_and_records_late_tag(){
    let mut s=start(2,2,100);first(&mut s,50);
    step(&mut s,ordered(4,&[1,2,3]));s.cancel_production();
    let r=step(&mut s,obs(5,100,&[1,2,3,4]));
    assert_eq!(s.production().status(),p::Status::Cancelled);
    assert_eq!(s.production().batch_progress().unwrap().acquired,1);
    assert_eq!(s.production().batch_late_seen().unwrap().get(&4),Some(&5));
    assert_eq!(s.active_new_workers(),1);
    assert_eq!(s.workforce_events(),&[s::WorkerEvent{tag:3,frame:3,outcome:s::WorkerAdmission::Granted}]);
    assert!(r.workforce_event.is_none());assert_eq!(s.activity(4),None);
    assert!(s.holds().contains_key(&1));
}

#[test]
fn cumulative_supply_cap_is_independent_of_current_free_supply(){
    let mut s=initial();
    s.enable_workforce(p::BatchPolicy{count:2,total_budget:cost(100,1.0),attempt_timeout:8},grant(2)).unwrap();
    let r=first(&mut s,100);
    assert_eq!(r.production_block,Some(p::Reason::BudgetExceeded));
    assert_eq!(s.production().status(),p::Status::Paused(p::Reason::BudgetExceeded));
    assert_eq!(s.production().batch_progress().unwrap().committed,cost(50,1.0));
    assert_eq!(s.active_new_workers(),1);
}

#[test]
fn invalid_batch_policy_does_not_install_grant_or_mutate_task(){
    let mut s=initial();
    for bad in [policy(0,0),policy(17,850),p::BatchPolicy{count:1,total_budget:cost(50,f32::NAN),attempt_timeout:8},
        p::BatchPolicy{count:1,total_budget:cost(50,1.0),attempt_timeout:0}]{
        assert_eq!(s.enable_workforce(bad,grant(0)),Err(s::Error::Production(p::Reason::InvalidDecision)));
        assert!(s.workforce_grant().is_none());assert!(s.production().batch_policy().is_none());
    }
    s.enable_workforce(policy(1,50),grant(1)).unwrap();
    assert_eq!(trains(&step(&mut s,obs(1,50,&[1,2]))),1);
}

#[test]
fn previously_seen_worker_cannot_be_counted_as_new_acquisition(){
    let mut s=start(1,1,50);
    step(&mut s,obs(1,50,&[1,2]));
    step(&mut s,ordered(2,&[1]));
    let r=step(&mut s,obs(3,50,&[1,2]));
    assert!(r.workforce_event.is_none());assert!(s.production().acquisitions().is_empty());
    assert_eq!(s.activity(2),None);
    assert_eq!(s.production().status(),p::Status::Running);
}
