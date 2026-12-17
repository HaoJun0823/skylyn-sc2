use skylyn_sc2::{economy as e, production as p, session as s};
use std::collections::{BTreeMap, BTreeSet};

fn pos(x: f32, y: f32) -> e::Pos { e::Pos { x, y } }
fn cost(minerals: u32) -> p::Cost { p::Cost { minerals, gas: 0, supply: 1.0 } }
fn worker() -> e::Worker {
    e::Worker { pos: pos(0.0, 0.0), order: e::Order::Idle, gather_available: Some(true) }
}
fn patch(x: f32) -> e::Patch {
    e::Patch { pos: pos(x, 0.0), visible_neutral_mineral: true, contents: Some(1000) }
}
fn obs(frame: u64) -> s::Observation {
    s::Observation {
        production: p::Observation {
            frame, resources: cost(50),
            probe_rule: Some(p::Rule { cost: cost(50), available: true }),
            nexus: Some(p::Nexus { tag: 9, ready: true, idle: true,
                train_probe_available: Some(true), probe_order_observed: false }),
            ready_probes: BTreeSet::from([1, 2]),
        },
        mining: e::Observation {
            frame, base: Some((9, pos(0.0, 0.0))),
            workers: BTreeMap::from([(1, worker()), (2, worker())]),
            patches: BTreeMap::from([(20, patch(-3.0)), (21, patch(3.0))]),
            collected_minerals: Some(0.0),
        },
    }
}
fn decision() -> s::Decision {
    s::Decision {
        production: p::Decision { id: 100, fixed_nexus: 9, budget: cost(50), deadline: 1000 },
        mining: e::Decision { id: 200, fixed_base: 9, workers: BTreeSet::from([1, 2]), radius: 14.0 },
    }
}
fn grant() -> s::Grant { s::Grant { producer: 9, miners: BTreeSet::from([1, 2]) } }
fn start() -> s::Session { s::Session::new(decision(), grant(), obs(0)).unwrap() }

#[derive(Default)]
struct Sink { calls: Vec<s::Command>, fail: bool }
impl s::CommandSink for Sink {
    fn invoke(&mut self, c: s::Command) -> bool { self.calls.push(c); !self.fail }
}

#[test]
fn production_and_mining_are_independent_persistent_tasks() {
    let mut session = start();
    let mut sink = Sink::default();
    let r = session.step(obs(1), &mut sink).unwrap();
    assert_eq!(r.calls.len(), 3);
    assert_eq!(session.activity(9), Some(s::Activity::Task(100)));
    assert_eq!(session.activity(1), Some(s::Activity::Task(200)));
    assert_eq!(session.production().status(), p::Status::Running);
    assert_eq!(session.mining().status(), e::Status::Running);
    assert_eq!(sink.calls, vec![s::Command::TrainProbe { nexus: 9 },
        s::Command::Gather { worker: 1, mineral: 20 },
        s::Command::Gather { worker: 2, mineral: 21 }]);
    let r = session.step(obs(2), &mut sink).unwrap();
    assert!(r.calls.is_empty());
    assert_eq!(session.mining().members()[&1].local_target, Some(20));
}

#[test]
fn mining_continues_when_production_cannot_afford_probe() {
    let mut session = start();
    let mut o = obs(1);
    o.production.resources.minerals = 0;
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert_eq!(r.production_block, Some(p::Reason::ResourcesUnavailable));
    assert_eq!(r.calls.len(), 2);
    assert!(r.calls.iter().all(|c| matches!(c.command, s::Command::Gather { .. })));
    let r = session.step(obs(2), &mut Sink::default()).unwrap();
    assert_eq!(r.calls.len(), 1);
    assert_eq!(r.calls[0].command, s::Command::TrainProbe { nexus: 9 });
}

#[test]
fn observed_orders_and_reported_income_are_not_ai_attribution() {
    let mut session = start();
    session.step(obs(1), &mut Sink::default()).unwrap();
    let mut o = obs(2);
    o.mining.workers.get_mut(&1).unwrap().order = e::Order::Gather(20);
    o.mining.workers.get_mut(&2).unwrap().order = e::Order::Return;
    o.mining.collected_minerals = Some(15.0);
    o.production.resources.minerals = 15; // bank fell while income rose
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert!(r.calls.is_empty());
    assert_eq!(session.mining().members()[&1].last_matching_order, Some(2));
    assert_eq!(session.mining().members()[&2].last_matching_order, None);
    assert_eq!(session.mining().income().reported_delta(), Some(15.0));
    assert_eq!(session.mining().status(), e::Status::Running);
    assert_eq!(session.production().evidence(), None);
}

#[test]
fn existing_native_orders_are_not_overwritten() {
    let mut session = start();
    let mut o = obs(1);
    o.mining.workers.get_mut(&1).unwrap().order = e::Order::Gather(20);
    o.mining.workers.get_mut(&2).unwrap().order = e::Order::Other;
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert_eq!(r.calls.len(), 1);
    assert_eq!(r.mining_blocks.get(&2), Some(&e::Block::BusyOtherOrder));
    assert_eq!(session.mining().members()[&1].total_attempts, 0);
}

#[test]
fn missing_and_false_ability_evidence_are_distinct() {
    let mut session = start();
    let mut o = obs(1);
    o.mining.workers.get_mut(&1).unwrap().gather_available = None;
    o.mining.workers.get_mut(&2).unwrap().gather_available = Some(false);
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert_eq!(r.calls.len(), 1);
    assert_eq!(r.mining_blocks.get(&1), Some(&e::Block::UnknownAbility));
    assert_eq!(r.mining_blocks.get(&2), Some(&e::Block::AbilityUnavailable));
}

#[test]
fn hidden_depleted_unknown_and_outside_patches_are_not_candidates() {
    let mut session = start();
    let mut o = obs(1);
    o.mining.patches.get_mut(&20).unwrap().visible_neutral_mineral = false;
    o.mining.patches.get_mut(&21).unwrap().contents = Some(0);
    o.mining.patches.insert(22, patch(30.0));
    let mut unknown = patch(2.0); unknown.contents = None;
    o.mining.patches.insert(23, unknown);
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert_eq!(r.calls.len(), 1);
    assert_eq!(r.mining_blocks.get(&1), Some(&e::Block::NoObservedPatch));
    assert_eq!(r.mining_blocks.get(&2), Some(&e::Block::NoObservedPatch));
}

#[test]
fn local_target_survives_matching_order_and_idle_recovery() {
    let mut session = start();
    session.step(obs(1), &mut Sink::default()).unwrap();
    let mut o = obs(2);
    o.mining.workers.get_mut(&1).unwrap().order = e::Order::Gather(20);
    session.step(o, &mut Sink::default()).unwrap();
    let mut o = obs(65);
    o.mining.workers.get_mut(&1).unwrap().pos = pos(3.0, 0.0);
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert!(r.calls.iter().any(|c| c.command == (s::Command::Gather { worker: 1, mineral: 20 })));
    assert_eq!(session.mining().members()[&1].unconfirmed_attempts, 1);
}

#[test]
fn depleted_local_target_is_replaced_within_same_task() {
    let mut session = start();
    session.step(obs(1), &mut Sink::default()).unwrap();
    let mut o = obs(65);
    o.mining.patches.get_mut(&20).unwrap().contents = Some(0);
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert!(r.calls.iter().any(|c| c.command == (s::Command::Gather { worker: 1, mineral: 21 })));
    assert_eq!(session.activity(1), Some(s::Activity::Task(200)));
}

#[test]
fn retries_are_bounded_and_pause_without_new_strategy() {
    let mut session = start();
    let mut sink = Sink::default();
    for frame in [1, 65, 129, 193] { session.step(obs(frame), &mut sink).unwrap(); }
    assert_eq!(sink.calls.len(), 7); // 1 train + 3 gathers for each worker
    assert_eq!(session.mining().status(), e::Status::Paused(e::Block::NoActiveWorkers));
    assert_eq!(session.mining().members()[&1].status,
        e::MemberStatus::Paused(e::Block::AttemptsExhausted));
    assert_eq!(session.activity(1), Some(s::Activity::Guard));
    assert!(session.step(obs(257), &mut sink).unwrap().calls.is_empty());
}

#[test]
fn revoke_one_worker_does_not_cancel_other_members_or_production() {
    let mut session = start();
    session.step(obs(1), &mut Sink::default()).unwrap();
    session.revoke(1);
    let r = session.step(obs(65), &mut Sink::default()).unwrap();
    assert_eq!(session.activity(1), None);
    assert_eq!(session.activity(2), Some(s::Activity::Task(200)));
    assert_eq!(r.calls.len(), 1);
    assert_eq!(r.calls[0].command, s::Command::Gather { worker: 2, mineral: 21 });
    assert_eq!(session.production().status(), p::Status::Running);
}

#[test]
fn lost_worker_reappearing_is_not_implicitly_reauthorized() {
    let mut session = start();
    let mut o = obs(1);
    o.mining.workers.remove(&1);
    o.production.ready_probes.remove(&1);
    session.step(o, &mut Sink::default()).unwrap();
    let r = session.step(obs(65), &mut Sink::default()).unwrap();
    assert_eq!(session.activity(1), None);
    assert!(r.calls.iter().all(|c| !matches!(c.command, s::Command::Gather { worker: 1, .. })));
}

#[test]
fn new_probe_world_evidence_does_not_grant_control() {
    let mut session = start();
    session.step(obs(1), &mut Sink::default()).unwrap();
    let mut o = obs(2);
    o.production.ready_probes.insert(3);
    o.mining.workers.insert(3, worker());
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert_eq!(session.production().status(), p::Status::Completed);
    assert_eq!(session.production().evidence().unwrap().attribution, p::Attribution::Unconfirmed);
    assert_eq!(session.activity(3), None);
    assert_eq!(session.activity(9), Some(s::Activity::Guard));
    assert!(r.calls.is_empty());
}

#[test]
fn fixed_base_loss_pauses_both_tasks_without_replacement() {
    let mut session = start();
    let mut o = obs(1);
    o.production.nexus = None;
    o.mining.base = None;
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert!(r.calls.is_empty());
    assert_eq!(session.production().status(), p::Status::Paused(p::Reason::MissingFixedNexus));
    assert_eq!(session.mining().status(), e::Status::Paused(e::Block::BaseUnavailable));
    assert!(session.step(obs(2), &mut Sink::default()).unwrap().calls.is_empty());
}

#[test]
fn cancellation_releases_claims_but_does_not_claim_to_stop_native_orders() {
    let mut session = start();
    session.step(obs(1), &mut Sink::default()).unwrap();
    session.cancel_mining();
    session.cancel_production();
    let mut o = obs(65);
    o.mining.workers.get_mut(&1).unwrap().order = e::Order::Gather(20);
    o.mining.collected_minerals = Some(50.0);
    let r = session.step(o, &mut Sink::default()).unwrap();
    assert!(r.calls.is_empty());
    assert_eq!(session.activity(1), Some(s::Activity::Guard));
    assert_eq!(session.mining().status(), e::Status::Cancelled);
    assert_eq!(session.production().status(), p::Status::Cancelled);
    assert_eq!(session.mining().income().reported_delta(), Some(50.0));
}

#[test]
fn stale_and_mixed_frame_observations_never_dispatch() {
    let mut session = start();
    let mut sink = Sink::default();
    assert_eq!(session.step(obs(0), &mut sink).unwrap_err(), s::Error::Stale);
    let mut o = obs(1); o.mining.frame = 2;
    assert_eq!(session.step(o, &mut sink).unwrap_err(), s::Error::InconsistentObservation);
    assert!(sink.calls.is_empty());
    assert_eq!(session.step(obs(1), &mut sink).unwrap().calls.len(), 3);
}

#[test]
fn incomplete_scope_and_conflicting_claims_are_rejected() {
    let mut g = grant(); g.miners.remove(&2);
    assert!(matches!(s::Session::new(decision(), g, obs(0)), Err(s::Error::Unauthorized)));
    let mut d = decision(); d.mining.workers.insert(9);
    assert!(matches!(s::Session::new(d, grant(), obs(0)), Err(s::Error::InvalidDecision)));
    let mut d = decision(); d.mining.id = d.production.id;
    assert!(matches!(s::Session::new(d, grant(), obs(0)), Err(s::Error::InvalidDecision)));
}

#[test]
fn sdk_not_called_is_reported_not_counted_as_effect() {
    let mut session = start();
    let mut sink = Sink { fail: true, ..Default::default() };
    let r = session.step(obs(1), &mut sink).unwrap();
    assert!(r.calls.iter().all(|c| !c.sdk_returned));
    assert_eq!(r.mining_blocks.get(&1), Some(&e::Block::SdkNotCalled));
    assert_eq!(session.production().status(), p::Status::Paused(p::Reason::SdkNotCalled));
    assert_eq!(session.mining().members()[&1].last_matching_order, None);
}

#[test]
fn score_regression_invalidates_delta_not_the_task() {
    let mut session = start();
    let mut o = obs(1); o.mining.collected_minerals = Some(10.0);
    session.step(o, &mut Sink::default()).unwrap();
    let mut o = obs(2); o.mining.collected_minerals = Some(5.0);
    session.step(o, &mut Sink::default()).unwrap();
    assert_eq!(session.mining().income().reported_delta(), None);
    assert_eq!(session.mining().status(), e::Status::Running);
}


#[test]
fn inconsistent_worker_identity_sets_are_rejected() {
    let mut session = start();
    let mut o = obs(1);
    o.production.ready_probes.insert(99);
    let mut sink = Sink::default();
    assert_eq!(session.step(o, &mut sink).unwrap_err(), s::Error::InconsistentObservation);
    assert!(sink.calls.is_empty());
}

#[test]
fn ledger_events_are_per_step_and_not_native_receipts(){
    use skylyn_sc2::budget::{Event,Hold,ReleaseReason};
    let mut s=start();
    let r=s.step(obs(1),&mut Sink::default()).unwrap();
    let hold=Hold{cost:cost(50),admitted_frame:1};
    assert_eq!(r.budget_events,vec![Event::Reserved{task:100,hold}]);
    let r=s.step(obs(2),&mut Sink::default()).unwrap();
    assert!(r.budget_events.is_empty());
    let mut o=obs(3);
    o.production.ready_probes.insert(3);o.mining.workers.insert(3,worker());
    let r=s.step(o,&mut Sink::default()).unwrap();
    assert_eq!(r.budget_events,vec![Event::Released{task:100,hold,
        reason:ReleaseReason::ObservedReconciliation{evidence_frame:3}}]);
    assert!(s.holds().is_empty());
    assert!(s.step(obs(4),&mut Sink::default()).unwrap().budget_events.is_empty());
}

#[test]
fn definite_no_sdk_call_releases_only_its_own_hold(){
    use skylyn_sc2::budget::{Event,Hold,ReleaseReason};
    let mut s=start();
    let r=s.step(obs(1),&mut Sink{fail:true,..Default::default()}).unwrap();
    let hold=Hold{cost:cost(50),admitted_frame:1};
    assert_eq!(r.budget_events,vec![Event::Reserved{task:100,hold},
        Event::Released{task:100,hold,reason:ReleaseReason::NoSdkCall}]);
    assert!(s.holds().is_empty());
}

#[test]
fn foreign_idle_nexus_cannot_reconcile_fixed_producer_hold(){
    let mut s=start();s.step(obs(1),&mut Sink::default()).unwrap();
    let mut o=obs(2);
    o.production.nexus.as_mut().unwrap().tag=99;
    o.mining.base=Some((99,pos(0.0,0.0)));
    o.production.ready_probes.insert(3);o.mining.workers.insert(3,worker());
    let r=s.step(o,&mut Sink::default()).unwrap();
    assert!(r.budget_events.is_empty());
    assert!(s.holds().contains_key(&100));
    assert_eq!(s.activity(9),None);
    // A retired native tag reappearing is not an identity or authority proof.
    let mut o=obs(3);o.production.ready_probes.insert(3);o.mining.workers.insert(3,worker());
    let r=s.step(o,&mut Sink::default()).unwrap();
    assert!(r.budget_events.is_empty());
    assert!(s.holds().contains_key(&100));
    assert_eq!(s.activity(9),None);
}
