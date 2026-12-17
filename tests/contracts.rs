use skylyn_sc2::{movement_fixture, Runtime, l0};
use skylyn_sc2::l1::{DecisionId, ReachDecision};
use skylyn_sc2::l2::{Activity, Admission, Status};
use skylyn_sc2::l4::Outcome;
use skylyn_sc2::model::{ActorId, Movement, Point, Reason};

const GROUND: ActorId = ActorId(1);
const AIR: ActorId = ActorId(2);
const ID: DecisionId = DecisionId(1);

fn start() -> Runtime {
    let mut r = Runtime::new(movement_fixture());
    r.grant_movement(GROUND).unwrap();
    r.grant_movement(AIR).unwrap();
    r.accept(ReachDecision::fixed(1, vec![GROUND, AIR], Point::new(4, 1))).unwrap();
    r
}

#[test]
fn c_l01_individual_movement_and_routes() {
    let mut r = start();
    assert_eq!(l0::movement(r.snapshot(), GROUND), Ok(Movement::Ground));
    assert_eq!(l0::movement(r.snapshot(), AIR), Ok(Movement::Air));
    let mut air_crossed = false;
    let mut ground_detoured = false;
    for _ in 0..10 {
        for actor in [GROUND, AIR] {
            if let Some(i) = r.propose(actor).unwrap() {
                if actor == GROUND {
                    assert_ne!(i.next(), Point::new(2, 1));
                    ground_detoured |= i.next().y != 1;
                } else { air_crossed |= i.next() == Point::new(2, 1); }
                assert_eq!(r.submit(i), Outcome::AcceptedByMock);
            }
        }
        r.advance(true);
        if r.task(ID).unwrap().status == Status::Completed { break; }
    }
    assert!(air_crossed && ground_detoured);
    assert_eq!(r.task(ID).unwrap().status, Status::Completed);
    assert_eq!(r.activity(GROUND), Some(Activity::Guard));
}

#[test]
fn c_a02_revoke_after_proposal_before_submission() {
    let mut r = start();
    let old = r.propose(GROUND).unwrap().unwrap();
    r.revoke(GROUND);
    assert_eq!(r.submit(old), Outcome::Rejected(Reason::NotAuthorized));
    assert_eq!(r.activity(GROUND), None);
    assert_eq!(r.activity(AIR), Some(Activity::Guard));
    assert_eq!(r.task(ID).unwrap().status, Status::Paused(Reason::NotAuthorized));
}

#[test]
fn c_a03_in_flight_effect_is_not_new_authority() {
    let mut r = start();
    let i = r.propose(GROUND).unwrap().unwrap();
    let next = i.next();
    assert_eq!(r.submit(i), Outcome::AcceptedByMock);
    r.revoke(GROUND);
    r.advance(true);
    assert_eq!(r.snapshot().units[&GROUND].position, next);
    assert_eq!(r.propose(GROUND), Err(Reason::NotAuthorized));
    assert_eq!(r.task(ID).unwrap().status, Status::Paused(Reason::NotAuthorized));
}

#[test]
fn c_a05_regrant_does_not_revive_old_work() {
    let mut r = start();
    let old = r.propose(GROUND).unwrap().unwrap();
    r.revoke(GROUND);
    r.grant_movement(GROUND).unwrap();
    assert_eq!(r.submit(old), Outcome::Rejected(Reason::NotAuthorized));
    assert_eq!(r.activity(GROUND), Some(Activity::Guard));
    assert_eq!(r.propose(GROUND), Ok(None));
    assert_eq!(r.task(ID).unwrap().status, Status::Paused(Reason::NotAuthorized));
}

#[test]
fn c_t01_replay_and_distinct_identity() {
    let mut r = start();
    let same = ReachDecision::fixed(1, vec![AIR, GROUND], Point::new(4, 1));
    assert_eq!(r.accept(same.clone()), Ok(Admission::AlreadyKnown));
    let mut changed = same.clone();
    changed.target = Point::new(3, 1);
    assert_eq!(r.accept(changed), Err(Reason::ConflictingDecision));
    let mut distinct = same;
    distinct.id = DecisionId(2);
    assert_eq!(r.accept(distinct.clone()), Err(Reason::ResourceBusy));
    assert!(r.cancel(ID));
    assert_eq!(r.accept(distinct), Ok(Admission::Created));
    assert_eq!(r.activity(AIR), Some(Activity::Task(DecisionId(2))));
}

#[test]
fn c_l02_single_active_task() {
    let mut r = start();
    assert_eq!(r.accept(ReachDecision::fixed(2, vec![GROUND], Point::new(1, 0))),
        Err(Reason::ResourceBusy));
    assert_eq!(r.activity(GROUND), Some(Activity::Task(ID)));
}

#[test]
fn c_l03_guard_is_authorized_and_passive() {
    let mut r = Runtime::new(movement_fixture());
    assert_eq!(r.activity(GROUND), None);
    r.grant_movement(GROUND).unwrap();
    assert_eq!(r.activity(GROUND), Some(Activity::Guard));
    assert_eq!(r.propose(GROUND), Ok(None));
    assert_eq!(r.activity(AIR), None);
}

#[test]
fn c_f01_acceptance_without_effect_is_not_completion() {
    let mut r = start();
    let i = r.propose(GROUND).unwrap().unwrap();
    assert_eq!(r.submit(i.clone()), Outcome::AcceptedByMock);
    assert_eq!(r.submit(i), Outcome::Rejected(Reason::DuplicateAttempt));
    r.advance(false);
    assert_eq!(r.snapshot().units[&GROUND].position, Point::new(0, 1));
    assert_eq!(r.task(ID).unwrap().status, Status::Running);
    let next = r.propose(GROUND).unwrap().unwrap();
    r.reject_next_submission();
    assert_eq!(r.submit(next), Outcome::Rejected(Reason::HostRejected));
    r.advance(true);
    assert_eq!(r.task(ID).unwrap().status, Status::Running);
}

#[test]
fn c_s02_stale_and_cancelled_intents() {
    let mut r = start();
    let old = r.propose(GROUND).unwrap().unwrap();
    r.advance(false);
    assert_eq!(r.submit(old), Outcome::Rejected(Reason::Stale));
    let current = r.propose(GROUND).unwrap().unwrap();
    assert!(r.cancel(ID));
    assert_eq!(r.submit(current), Outcome::Rejected(Reason::InactiveTask));
    assert_eq!(r.task(ID).unwrap().status, Status::Cancelled);
}

#[test]
fn c_k05_unknown_current_capability_is_not_guessed() {
    let mut fixture = movement_fixture();
    fixture.units.get_mut(&GROUND).unwrap().move_available = None;
    let mut r = Runtime::new(fixture);
    r.grant_movement(GROUND).unwrap();
    r.accept(ReachDecision::fixed(1, vec![GROUND], Point::new(4, 1))).unwrap();
    assert_eq!(r.propose(GROUND), Err(Reason::InsufficientEvidence));
    assert_eq!(r.task(ID).unwrap().status, Status::Running);
    assert!(r.receipts().is_empty());
}

#[test]
fn c_r03_lost_actor_pauses_and_releases() {
    let mut r = start();
    r.lose_actor(GROUND);
    assert_eq!(r.task(ID).unwrap().status, Status::Paused(Reason::InsufficientEvidence));
    assert_eq!(r.activity(GROUND), None);
    assert_eq!(r.activity(AIR), Some(Activity::Guard));
}
