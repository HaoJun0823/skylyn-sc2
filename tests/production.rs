use skylyn_sc2::production::*;
use std::collections::BTreeSet;

fn cost(minerals: u32, supply: f32) -> Cost {
    Cost { minerals, gas: 0, supply }
}

fn obs(frame: u64) -> Observation {
    Observation {
        frame, resources: cost(50, 3.0),
        probe_rule: Some(Rule { cost: cost(50, 1.0), available: true }),
        nexus: Some(Nexus {
            tag: 9, ready: true, idle: true, train_probe_available: Some(true),
            probe_order_observed: false,
        }),
        ready_probes: BTreeSet::from([100, 101]),
    }
}

fn start(o: Observation) -> Production {
    Production::new(Decision { id: 1, fixed_nexus: 9, budget: cost(50, 1.0), deadline: 20 },
        Grant { nexus: 9, epoch: 1 }, o).unwrap()
}

fn submit(p: &mut Production) {
    let proposal = p.propose().unwrap();
    let permit = p.admit(proposal).unwrap();
    assert_eq!(permit.nexus(), 9);
    p.record_sdk_call(permit, true);
}

#[test]
fn sdk_return_is_not_native_acceptance_or_completion() {
    let mut p = start(obs(0));
    submit(&mut p);
    assert_eq!(p.status(), Status::Running);
    assert_eq!(p.attempt().unwrap().sdk_call, SdkCall::Returned);
    assert_eq!(p.evidence(), None);
    assert_eq!(p.propose(), Err(Reason::AttemptAlreadyAdmitted));
    p.observe(obs(20)).unwrap();
    assert_eq!(p.status(), Status::Paused(Reason::EffectUnconfirmed));
}

#[test]
fn observed_order_is_not_observed_effect() {
    let mut p = start(obs(0));
    submit(&mut p);
    let mut next = obs(1);
    next.nexus.as_mut().unwrap().probe_order_observed = true;
    next.nexus.as_mut().unwrap().idle = false;
    p.observe(next).unwrap();
    assert_eq!(p.attempt().unwrap().matching_order_frame, Some(1));
    assert_eq!(p.status(), Status::Running);
    let mut next = obs(2);
    next.ready_probes.insert(102);
    p.observe(next).unwrap();
    assert_eq!(p.status(), Status::Completed);
    assert_eq!(p.evidence().unwrap().attribution, Attribution::Unconfirmed);
}

#[test]
fn external_world_goal_can_complete_without_ai_attempt() {
    let mut p = start(obs(0));
    let mut next = obs(1);
    next.ready_probes.insert(102);
    p.observe(next).unwrap();
    assert_eq!(p.status(), Status::Completed);
    assert!(p.attempt().is_none());
    assert_eq!(p.propose(), Err(Reason::Inactive));
}

#[test]
fn revoke_between_proposal_and_admission() {
    let mut p = start(obs(0));
    let old = p.propose().unwrap();
    p.revoke();
    assert_eq!(p.admit(old).unwrap_err(), Reason::Unauthorized);
    assert!(p.attempt().is_none());
}

#[test]
fn late_effect_after_revocation_does_not_revive_task() {
    let mut p = start(obs(0));
    submit(&mut p);
    p.revoke();
    let mut next = obs(1);
    next.ready_probes.insert(102);
    p.observe(next).unwrap();
    assert_eq!(p.status(), Status::Paused(Reason::Unauthorized));
    assert!(p.evidence().is_some());
    assert_eq!(p.propose(), Err(Reason::Unauthorized));
}

#[test]
fn fixed_producer_cannot_be_replaced() {
    let mut p = start(obs(0));
    let mut next = obs(1);
    next.nexus.as_mut().unwrap().tag = 10;
    p.observe(next).unwrap();
    assert_eq!(p.status(), Status::Paused(Reason::MissingFixedNexus));
    assert_eq!(p.propose(), Err(Reason::Inactive));
}

#[test]
fn rule_cost_change_is_not_silently_authorized() {
    let mut o = obs(0);
    o.probe_rule.as_mut().unwrap().cost.minerals = 60;
    o.resources.minerals = 100;
    let p = start(o);
    assert_eq!(p.propose(), Err(Reason::BudgetExceeded));
}

#[test]
fn resource_shortage_and_unknown_ability_are_distinct() {
    let mut o = obs(0);
    o.resources.minerals = 49;
    let mut p = start(o);
    assert_eq!(p.propose(), Err(Reason::ResourcesUnavailable));
    let mut next = obs(1);
    next.nexus.as_mut().unwrap().train_probe_available = None;
    p.observe(next).unwrap();
    assert_eq!(p.propose(), Err(Reason::InsufficientEvidence));
    let mut next = obs(2);
    next.nexus.as_mut().unwrap().train_probe_available = Some(false);
    p.observe(next).unwrap();
    assert_eq!(p.propose(), Err(Reason::AbilityUnavailable));
}

#[test]
fn stale_proposal_and_duplicate_attempt_are_rejected() {
    let mut p = start(obs(0));
    let old = p.propose().unwrap();
    p.observe(obs(1)).unwrap();
    assert_eq!(p.admit(old).unwrap_err(), Reason::Stale);
    let now = p.propose().unwrap();
    let permit = p.admit(now).unwrap();
    assert_eq!(p.admit(now).unwrap_err(), Reason::AttemptAlreadyAdmitted);
    p.record_sdk_call(permit, false);
    assert_eq!(p.status(), Status::Paused(Reason::SdkNotCalled));
}

#[test]
fn after_deadline_evidence_is_retained_but_not_completed() {
    let mut p = start(obs(0));
    submit(&mut p);
    let mut next = obs(21);
    next.ready_probes.insert(102);
    p.observe(next).unwrap();
    assert_eq!(p.status(), Status::Paused(Reason::EffectUnconfirmed));
    assert!(p.evidence().is_some());
}

#[test]
fn cancellation_blocks_late_proposal() {
    let mut p = start(obs(0));
    let old = p.propose().unwrap();
    p.cancel();
    assert_eq!(p.admit(old).unwrap_err(), Reason::Inactive);
    assert_eq!(p.status(), Status::Cancelled);
}
