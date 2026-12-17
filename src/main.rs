use skylyn_sc2::{movement_fixture, Runtime};
use skylyn_sc2::l1::{DecisionId, ReachDecision};
use skylyn_sc2::l2::Status;
use skylyn_sc2::model::{ActorId, Point};

fn main() {
    let mut runtime = Runtime::new(movement_fixture());
    let actors = [ActorId(1), ActorId(2)];
    for actor in actors { runtime.grant_movement(actor).unwrap(); }
    runtime.accept(ReachDecision::fixed(1, actors.to_vec(), Point::new(4, 1))).unwrap();

    for _ in 0..12 {
        for actor in actors {
            match runtime.propose(actor) {
                Ok(Some(intent)) => {
                    let next = intent.next();
                    let outcome = runtime.submit(intent);
                    println!("frame={} actor={:?} next={:?} outcome={:?}",
                        runtime.snapshot().frame, actor, next, outcome);
                }
                Ok(None) => {}
                Err(reason) => println!("actor={actor:?} blocked={reason:?}"),
            }
        }
        runtime.advance(true);
        let task = runtime.task(DecisionId(1)).unwrap();
        println!("observed_frame={} status={:?} arrivals={:?}",
            task.evidence_frame, task.status, task.observed_arrivals);
        if task.status == Status::Completed { return; }
    }
    eprintln!("Fixture did not complete within its step budget");
    std::process::exit(1);
}
