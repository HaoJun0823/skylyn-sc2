use skylyn_sc2::{budget as b, construction as c, economy as e, production as p, session as s};
use std::collections::{BTreeMap, BTreeSet};

fn pos(x:f32,y:f32)->e::Pos { e::Pos{x,y} }
fn cost(minerals:u32,supply:f32)->p::Cost { p::Cost{minerals,gas:0,supply} }
fn obs(frame:u64, bank:u32)->s::Observation {
    let w=e::Worker{pos:pos(0.0,0.0),order:e::Order::Idle,gather_available:Some(true)};
    s::Observation {
        production:p::Observation{frame,resources:cost(bank,3.0),
            probe_rule:Some(p::Rule{cost:cost(50,1.0),available:true}),
            nexus:Some(p::Nexus{tag:9,ready:true,idle:true,train_probe_available:Some(true),probe_order_observed:false}),
            ready_probes:BTreeSet::from([1,2])},
        mining:e::Observation{frame,base:Some((9,pos(0.0,0.0))),
            workers:BTreeMap::from([(1,w),(2,w)]),
            patches:BTreeMap::from([(20,e::Patch{pos:pos(2.0,0.0),visible_neutral_mineral:true,contents:Some(1000)})]),
            collected_minerals:Some(0.0)}
    }
}
fn co(frame:u64)->c::Observation {
    let builder=c::Builder{ability:Some(true),interruptible:true};
    let site=c::Site{pos:pos(5.0,0.0),visible:true,placement_ok:true};
    c::Observation{frame,rule:Some(c::Rule{cost:cost(100,0.0),available:true,supply_provided:8.0}),
        builders:BTreeMap::from([(1,builder),(2,builder)]),
        sites:BTreeMap::from([(1,vec![site]),(2,vec![site])]),
        pylons:BTreeMap::new(),power_sources:BTreeMap::new(),supply_cap:15}
}
fn decisions(priority:c::Priority)->(s::Decision,s::Grant,c::Decision,BTreeSet<u64>) {
    let workers=BTreeSet::from([1,2]);
    (s::Decision{production:p::Decision{id:1,fixed_nexus:9,budget:cost(50,1.0),deadline:1000},
        mining:e::Decision{id:2,fixed_base:9,workers:workers.clone(),radius:14.0}},
        s::Grant{producer:9,miners:workers.clone()},
        c::Decision{id:3,fixed_base:9,allowed_builders:workers.clone(),min_radius:4.0,max_radius:9.0,
            budget:cost(100,0.0),deadline:500,priority},workers)
}
fn start(priority:c::Priority)->s::Session {
    let(d,g,cd,bg)=decisions(priority);
    s::Session::new_with_construction(d,g,obs(0,50),cd,bg,co(0)).unwrap()
}
#[derive(Default)]
struct Sink { commands:Vec<s::Command>, fail_build:bool }
impl s::CommandSink for Sink {
    fn invoke(&mut self,command:s::Command)->bool {
        self.commands.push(command);
        !(self.fail_build && matches!(command,s::Command::BuildPylon{..}))
    }
}
fn build(session:&mut s::Session)->s::StepReport {
    session.step_with_construction(obs(1,100),co(1),&mut Sink::default()).unwrap()
}
fn pylon(o:&mut c::Observation,tag:u64,progress:f32) {
    o.pylons.insert(tag,c::Pylon{pos:pos(5.0,0.0),progress});
}

#[test]
fn pylon_priority_saves_minerals_while_mining_continues() {
    let mut s=start(c::Priority::PylonFirst);
    let r=s.step_with_construction(obs(1,50),co(1),&mut Sink::default()).unwrap();
    assert_eq!(r.production_budget_block,Some(b::Block::HigherPriority));
    assert_eq!(r.construction_budget_block,Some(b::Block::InsufficientUnreserved));
    assert_eq!(r.calls.len(),2);
    assert!(r.calls.iter().all(|x|matches!(x.command,s::Command::Gather{..})));
    assert_eq!(s.construction().unwrap().status(),c::Status::Waiting);
    assert!(s.holds().is_empty());
}

#[test]
fn one_bank_cannot_fund_two_spending_tasks() {
    let mut s=start(c::Priority::PylonFirst);
    let r=build(&mut s);
    assert_eq!(r.production_budget_block,Some(b::Block::InsufficientUnreserved));
    assert_eq!(r.handoffs,vec![s::Handoff::ToConstruction(1)]);
    assert_eq!(s.holds()[&3].cost,cost(100,0.0));
    assert_eq!(s.activity(1),Some(s::Activity::Task(3)));
    assert_eq!(s.mining().members()[&1].status,e::MemberStatus::Transferred);
    assert_eq!(r.calls.iter().map(|x|x.command).collect::<Vec<_>>(),
        vec![s::Command::BuildPylon{worker:1,site:pos(5.0,0.0)},s::Command::Gather{worker:2,mineral:20}]);
}

#[test]
fn sufficient_bank_can_admit_both_spending_tasks_same_frame() {
    let mut s=start(c::Priority::PylonFirst);
    let r=s.step_with_construction(obs(1,150),co(1),&mut Sink::default()).unwrap();
    assert_eq!(r.calls[0].command,s::Command::BuildPylon{worker:1,site:pos(5.0,0.0)});
    assert_eq!(r.calls[1].command,s::Command::TrainProbe{nexus:9});
    assert_eq!(s.holds().len(),2);
    assert_eq!(s.holds().values().map(|h|h.cost.minerals).sum::<u32>(),150);
}

#[test]
fn probe_first_is_an_explicit_alternative_l1_policy() {
    let mut s=start(c::Priority::ProbeFirst);
    let r=s.step_with_construction(obs(1,100),co(1),&mut Sink::default()).unwrap();
    assert_eq!(r.calls[0].command,s::Command::TrainProbe{nexus:9});
    assert_eq!(r.construction_budget_block,Some(b::Block::InsufficientUnreserved));
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
    assert_eq!(s.holds().len(),1);
}

#[test]
fn pending_spend_is_not_freed_by_next_frame_or_cancellation() {
    let mut s=start(c::Priority::PylonFirst);
    build(&mut s);
    s.cancel_construction();
    let r=s.step_with_construction(obs(2,100),co(2),&mut Sink::default()).unwrap();
    assert_eq!(s.holds()[&3].cost,cost(100,0.0));
    assert_eq!(r.production_budget_block,Some(b::Block::InsufficientUnreserved));
    assert_eq!(s.activity(1),Some(s::Activity::Guard));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::Gather{worker:1,..})));
}

#[test]
fn observed_start_and_idle_builder_return_to_mining_before_completion() {
    let mut s=start(c::Priority::PylonFirst);
    build(&mut s);
    let mut o=co(2); pylon(&mut o,30,0.2);
    let r=s.step_with_construction(obs(2,50),o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Warping);
    assert_eq!(s.construction().unwrap().evidence().unwrap().attribution,p::Attribution::Unconfirmed);
    assert_eq!(r.handoffs,vec![s::Handoff::ReleasedToGuard(1),s::Handoff::ToMining(1)]);
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
    assert!(!s.holds().contains_key(&3));
    assert!(r.calls.iter().any(|x|x.command==s::Command::TrainProbe{nexus:9}));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::Gather{worker:1,..})));
}

#[test]
fn start_does_not_interrupt_busy_builder() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s);
    let mut m=obs(2,0); m.mining.workers.get_mut(&1).unwrap().order=e::Order::Other;
    let mut o=co(2); pylon(&mut o,30,0.2);
    let r=s.step_with_construction(m,o,&mut Sink::default()).unwrap();
    assert_eq!(s.activity(1),Some(s::Activity::Guard));
    assert_eq!(s.construction().unwrap().status(),c::Status::Warping);
    assert_eq!(r.handoffs,vec![s::Handoff::ReleasedToGuard(1)]);
    assert!(s.holds().contains_key(&3));
    let mut o=co(3); pylon(&mut o,30,0.3);
    let r=s.step_with_construction(obs(3,0),o,&mut Sink::default()).unwrap();
    assert!(r.handoffs.contains(&s::Handoff::ToMining(1)));
    assert!(!s.holds().contains_key(&3));
}

#[test]
fn completion_requires_ready_same_tag_power_and_supply() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s);
    let mut o=co(2); pylon(&mut o,30,1.0);
    o.power_sources.insert(99,6.5); o.supply_cap=23;
    s.step_with_construction(obs(2,0),o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Warping);
    let mut o=co(3); pylon(&mut o,30,1.0); o.power_sources.insert(30,6.5);
    s.step_with_construction(obs(3,0),o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Warping);
    let mut o=co(4); pylon(&mut o,30,1.0); o.power_sources.insert(30,6.5); o.supply_cap=23;
    s.step_with_construction(obs(4,0),o,&mut Sink::default()).unwrap();
    let c=s.construction().unwrap();
    assert_eq!(c.status(),c::Status::Completed);
    assert_eq!(c.evidence().unwrap().accepted_frame,Some(4));
}

#[test]
fn existing_pylon_at_site_is_not_new_evidence() {
    let(d,g,cd,bg)=decisions(c::Priority::PylonFirst);
    let mut initial=co(0); pylon(&mut initial,30,1.0);
    let mut s=s::Session::new_with_construction(d,g,obs(0,100),cd,bg,initial).unwrap();
    let mut o=co(1); pylon(&mut o,30,1.0);
    let r=s.step_with_construction(obs(1,100),o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::NoAcceptedSite));
    assert!(s.construction().unwrap().attempt().is_none());
    let mut o=co(2); pylon(&mut o,30,1.0); o.power_sources.insert(30,6.5); o.supply_cap=23;
    s.step_with_construction(obs(2,0),o,&mut Sink::default()).unwrap();
    assert!(s.construction().unwrap().evidence().is_none());
    assert_eq!(s.construction().unwrap().status(),c::Status::Waiting);
}

#[test]
fn wrong_site_and_wrong_tag_cannot_satisfy_acceptance() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s);
    let mut o=co(2);
    o.pylons.insert(30,c::Pylon{pos:pos(8.0,0.0),progress:1.0});
    o.power_sources.insert(30,6.5); o.supply_cap=23;
    s.step_with_construction(obs(2,0),o,&mut Sink::default()).unwrap();
    assert!(s.construction().unwrap().evidence().is_none());
    let mut o=co(3); pylon(&mut o,31,0.2);
    s.step_with_construction(obs(3,0),o,&mut Sink::default()).unwrap();
    let mut o=co(4); pylon(&mut o,32,1.0); o.power_sources.insert(32,6.5); o.supply_cap=23;
    s.step_with_construction(obs(4,0),o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Paused(c::Block::StructureLost));
    assert_eq!(s.construction().unwrap().evidence().unwrap().tag,31);
}

#[test]
fn missing_placement_query_differs_from_rejected_candidates() {
    let mut s=start(c::Priority::PylonFirst);
    let mut o=co(1); o.sites.clear();
    let r=s.step_with_construction(obs(1,100),o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::UnknownPlacement));
    let mut o=co(2); for sites in o.sites.values_mut(){sites[0].placement_ok=false;}
    let r=s.step_with_construction(obs(2,100),o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::NoAcceptedSite));
    assert_eq!(s.construction().unwrap().status(),c::Status::Waiting);
}

#[test]
fn out_of_scope_or_hidden_sites_are_rejected() {
    let mut s=start(c::Priority::PylonFirst);
    let mut o=co(1); o.sites.get_mut(&1).unwrap()[0].visible=false;
    o.sites.get_mut(&2).unwrap()[0].pos=pos(20.0,0.0);
    let r=s.step_with_construction(obs(1,100),o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::NoAcceptedSite));
    assert!(s.holds().is_empty());
}

#[test]
fn unknown_and_unavailable_build_ability_are_distinct() {
    let mut s=start(c::Priority::PylonFirst);
    let mut o=co(1); for b in o.builders.values_mut(){b.ability=None;}
    let r=s.step_with_construction(obs(1,100),o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::UnknownAbility));
    let mut o=co(2); for b in o.builders.values_mut(){b.ability=Some(false);}
    let r=s.step_with_construction(obs(2,100),o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::AbilityUnavailable));
}

#[test]
fn worker_returning_cargo_or_busy_is_not_taken() {
    let mut s=start(c::Priority::PylonFirst);
    let mut m=obs(1,100); m.mining.workers.get_mut(&1).unwrap().order=e::Order::Return;
    let mut o=co(1); o.builders.get_mut(&2).unwrap().interruptible=false;
    let r=s.step_with_construction(m,o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::NoEligibleBuilder));
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
}

#[test]
fn separate_construction_grant_is_required() {
    let(d,g,cd,mut bg)=decisions(c::Priority::PylonFirst); bg.remove(&1);
    assert!(matches!(s::Session::new_with_construction(d,g,obs(0,100),cd,bg,co(0)),
        Err(s::Error::Unauthorized)));
}

#[test]
fn last_active_miner_is_not_taken() {
    let mut s=start(c::Priority::PylonFirst); s.revoke(2);
    let r=s.step_with_construction(obs(1,100),co(1),&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::NoEligibleBuilder));
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
}

#[test]
fn revocation_before_start_blocks_late_task_revival_and_regrant() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s); s.revoke(1);
    let mut o=co(2); pylon(&mut o,30,1.0); o.power_sources.insert(30,6.5); o.supply_cap=23;
    let r=s.step_with_construction(obs(2,50),o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Paused(c::Block::Unauthorized));
    assert!(s.construction().unwrap().evidence().is_some());
    assert_eq!(s.activity(1),None);
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::Gather{worker:1,..})));
}

#[test]
fn sdk_no_call_releases_hold_but_not_same_frame_handoff() {
    let mut s=start(c::Priority::PylonFirst);
    let r=s.step_with_construction(obs(1,100),co(1),&mut Sink{fail_build:true,..Default::default()}).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Paused(c::Block::SdkNotCalled));
    assert!(!s.holds().contains_key(&3));
    assert_eq!(s.activity(1),Some(s::Activity::Guard));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::Gather{worker:1,..})));
    let r=s.step_with_construction(obs(2,50),co(2),&mut Sink::default()).unwrap();
    assert!(r.handoffs.contains(&s::Handoff::ToMining(1)));
}

#[test]
fn builder_loss_after_start_does_not_cancel_warping_structure() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s);
    let mut m=obs(2,0); m.mining.workers.remove(&1); m.production.ready_probes.remove(&1);
    let mut o=co(2); o.builders.remove(&1); o.sites.remove(&1); pylon(&mut o,30,0.2);
    s.step_with_construction(m,o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Warping);
    assert_eq!(s.activity(1),None);
    let mut m=obs(3,0); m.mining.workers.remove(&1); m.production.ready_probes.remove(&1);
    let mut o=co(3); o.builders.remove(&1); o.sites.remove(&1);
    pylon(&mut o,30,1.0); o.power_sources.insert(30,6.5); o.supply_cap=23;
    s.step_with_construction(m,o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Completed);
}

#[test]
fn deadline_keeps_unconfirmed_spend_and_late_evidence_does_not_complete() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s);
    s.step_with_construction(obs(500,0),co(500),&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Paused(c::Block::StartUnconfirmed));
    assert!(s.holds().contains_key(&3));
    let mut o=co(501); pylon(&mut o,30,1.0); o.power_sources.insert(30,6.5); o.supply_cap=23;
    s.step_with_construction(obs(501,0),o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Paused(c::Block::StartUnconfirmed));
    assert!(s.construction().unwrap().evidence().is_some());
    assert_eq!(s.construction().unwrap().evidence().unwrap().accepted_frame,None);
}

#[test]
fn mining_cancellation_is_not_reversed_by_builder_return() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s); s.cancel_mining();
    let mut o=co(2); pylon(&mut o,30,0.2);
    let r=s.step_with_construction(obs(2,50),o,&mut Sink::default()).unwrap();
    assert_eq!(s.mining().status(),e::Status::Cancelled);
    assert_eq!(s.activity(1),Some(s::Activity::Guard));
    assert!(!r.handoffs.contains(&s::Handoff::ToMining(1)));
}

#[test]
fn stale_mixed_and_missing_construction_observations_dispatch_nothing() {
    let mut s=start(c::Priority::PylonFirst); let mut sink=Sink::default();
    assert_eq!(s.step_with_construction(obs(0,100),co(0),&mut sink).unwrap_err(),s::Error::Stale);
    assert_eq!(s.step_with_construction(obs(1,100),co(2),&mut sink).unwrap_err(),s::Error::InconsistentObservation);
    assert_eq!(s.step(obs(1,100),&mut sink).unwrap_err(),s::Error::InconsistentObservation);
    assert!(sink.commands.is_empty());
    assert_eq!(s.construction().unwrap().status(),c::Status::Waiting);
}


#[test]
fn l3_selects_nearest_eligible_site_of_selected_worker() {
    let mut s=start(c::Priority::PylonFirst);
    let mut o=co(1);
    o.sites.get_mut(&1).unwrap().push(c::Site{pos:pos(4.0,0.0),visible:true,placement_ok:true});
    let r=s.step_with_construction(obs(1,100),o,&mut Sink::default()).unwrap();
    assert_eq!(r.calls[0].command,s::Command::BuildPylon{worker:1,site:pos(4.0,0.0)});
}

#[test]
fn changed_rule_cost_cannot_exceed_l1_budget() {
    let mut s=start(c::Priority::PylonFirst);
    let mut o=co(1); o.rule.as_mut().unwrap().cost.minerals=125;
    let r=s.step_with_construction(obs(1,200),o,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::BudgetExceeded));
    assert!(s.holds().is_empty());
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
}

#[test]
fn builder_lost_before_start_pauses_without_replacement() {
    let mut s=start(c::Priority::PylonFirst); build(&mut s);
    let mut m=obs(2,0); m.mining.workers.remove(&1); m.production.ready_probes.remove(&1);
    let mut o=co(2); o.builders.remove(&1); o.sites.remove(&1);
    s.step_with_construction(m,o,&mut Sink::default()).unwrap();
    assert_eq!(s.construction().unwrap().status(),c::Status::Paused(c::Block::BuilderLost));
    assert_eq!(s.activity(1),None);
    assert_eq!(s.activity(2),Some(s::Activity::Task(2)));
    assert!(s.holds().contains_key(&3));
    let r=s.step_with_construction(obs(3,200),co(3),&mut Sink::default()).unwrap();
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::BuildPylon{..})));
    assert_eq!(s.activity(1),None);
}

#[test]
fn ledger_audit_distinguishes_two_same_frame_reservations_and_later_release(){
    use skylyn_sc2::budget::{Event,ReleaseReason};
    let mut s=start(c::Priority::PylonFirst);
    let r=s.step_with_construction(obs(1,150),co(1),&mut Sink::default()).unwrap();
    assert_eq!(r.budget_events.len(),2);
    assert!(matches!(r.budget_events[0],Event::Reserved{task:3,..}));
    assert!(matches!(r.budget_events[1],Event::Reserved{task:1,..}));
    let mut o=co(2);pylon(&mut o,30,0.2);
    let r=s.step_with_construction(obs(2,0),o,&mut Sink::default()).unwrap();
    assert_eq!(r.budget_events.len(),1);
    assert!(matches!(r.budget_events[0],Event::Released{task:3,
        reason:ReleaseReason::ObservedReconciliation{evidence_frame:2},..}));
    assert!(s.holds().contains_key(&1));
    assert!(!s.holds().contains_key(&3));
}

#[test]
fn workforce_mode_uses_same_pylon_and_probe_spending_ledger(){
    let mut s=start(c::Priority::PylonFirst);
    s.enable_workforce(p::BatchPolicy{count:2,total_budget:cost(100,2.0),attempt_timeout:20},
        s::WorkforceGrant{production_task:1,producer:9,mining_task:2,max_new_workers:2}).unwrap();
    let r=s.step_with_construction(obs(1,150),co(1),&mut Sink::default()).unwrap();
    assert_eq!(s.holds()[&3].cost,cost(100,0.0));
    assert_eq!(s.holds()[&1].cost,cost(50,1.0));
    assert_eq!(r.budget_events.len(),2);
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::BuildPylon{..})));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::TrainProbe{..})));
    assert_eq!(s.production().batch_progress().unwrap().admitted,1);
}

#[test]
fn future_mining_grant_does_not_expand_fixed_builder_authority(){
    let mut s=start(c::Priority::ProbeFirst);
    s.enable_workforce(p::BatchPolicy{count:2,total_budget:cost(100,2.0),attempt_timeout:20},
        s::WorkforceGrant{production_task:1,producer:9,mining_task:2,max_new_workers:2}).unwrap();
    fn with_workers(frame:u64,bank:u32,tags:&[u64],ordered:bool)->s::Observation{
        let mut o=obs(frame,bank);
        let w=o.mining.workers[&1];
        for &tag in tags{o.production.ready_probes.insert(tag);o.mining.workers.insert(tag,w);}
        let n=o.production.nexus.as_mut().unwrap();n.idle=!ordered;n.probe_order_observed=ordered;
        o
    }
    for (frame,bank,tags,ordered) in [(1,50,&[][..],false),(2,0,&[][..],true),
        (3,50,&[3][..],false),(4,0,&[3][..],true),(5,0,&[3,4][..],false)]{
        let r=s.step_with_construction(with_workers(frame,bank,tags,ordered),co(frame),&mut Sink::default()).unwrap();
        assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::BuildPylon{..})));
    }
    assert_eq!(s.production().status(),p::Status::Completed);
    s.revoke(1);s.revoke(2);
    assert_eq!(s.activity(3),Some(s::Activity::Task(2)));
    assert_eq!(s.activity(4),Some(s::Activity::Task(2)));
    let mut build=co(6);
    let builder=build.builders[&1];
    let sites=build.sites[&1].clone();
    for tag in [3,4]{build.builders.insert(tag,builder);build.sites.insert(tag,sites.clone());}
    let r=s.step_with_construction(with_workers(6,100,&[3,4],false),build,&mut Sink::default()).unwrap();
    assert_eq!(r.construction_block,Some(c::Block::NoEligibleBuilder));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::BuildPylon{..})));
    assert_eq!(s.activity(3),Some(s::Activity::Task(2)));
    assert_eq!(s.activity(4),Some(s::Activity::Task(2)));
}

fn supply_policy()->skylyn_sc2::supply::Policy{
    use skylyn_sc2::supply as u;
    u::Policy{grant:u::Grant{task:8,base:9,builders:BTreeSet::from([1,2]),
        budget:cost(100,0.0),min_radius:4.0,max_radius:9.0,expires:100},
        low_water:4.0,task_timeout:20}
}
fn supply_start()->s::Session{
    let mut s=start(c::Priority::PylonFirst);
    s.enable_supply(supply_policy().grant).unwrap();
    s
}
fn first_ready(frame:u64)->c::Observation{
    let mut o=co(frame);
    pylon(&mut o,30,1.0);o.power_sources.insert(30,6.5);o.supply_cap=23;
    for sites in o.sites.values_mut(){sites[0].pos=pos(-5.0,0.0);}
    o
}
fn supply_obs(frame:u64,bank:u32,free:f32)->s::Observation{
    let mut o=obs(frame,bank);o.production.resources.supply=free;o
}
fn supply_step(s:&mut s::Session,frame:u64,bank:u32,free:f32)->s::StepReport{
    s.step_with_construction(supply_obs(frame,bank,free),first_ready(frame),&mut Sink::default()).unwrap()
}
fn supply_ready(s:&mut s::Session){
    build(s);
    supply_step(s,2,0,4.0);
    assert_eq!(s.construction().unwrap().status(),c::Status::Completed);
}
fn queue_supply(s:&mut s::Session){
    let r=supply_policy().decide(s.supply_facts().unwrap()).unwrap();
    s.submit_supply(r).unwrap();
}

#[test]
fn supply_grant_and_low_water_do_not_create_task_without_l1(){
    let mut s=supply_start();supply_ready(&mut s);
    assert!(supply_policy().decide(s.supply_facts().unwrap()).is_some());
    let r=supply_step(&mut s,3,100,4.0);
    assert!(r.supply_decision.is_none());
    assert!(s.extra_pylon().is_none());
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::BuildPylon{..})));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::TrainProbe{..})));
}

#[test]
fn supply_l1_request_creates_one_new_persistent_task_and_keeps_initial_evidence(){
    let mut s=supply_start();supply_ready(&mut s);
    let first=s.construction().unwrap().evidence().unwrap();
    queue_supply(&mut s);
    assert!(s.extra_pylon().is_none());
    let r=supply_step(&mut s,3,100,4.0);
    assert_eq!(r.supply_decision,Some(Ok(8)));
    assert_eq!(r.production_budget_block,Some(b::Block::InsufficientUnreserved));
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::AwaitingStart);
    assert_eq!(s.construction().unwrap().evidence().unwrap().tag,first.tag);
    assert_eq!(s.holds()[&8].cost,cost(100,0.0));
    assert_eq!(s.activity(1),Some(s::Activity::Task(8)));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::Gather{worker:1,..})));
    assert!(r.calls.iter().any(|x|x.task==8 && x.command==s::Command::BuildPylon{worker:1,site:pos(-5.0,0.0)}));
    let mut co=first_ready(4);
    co.pylons.insert(32,c::Pylon{pos:pos(-5.0,0.0),progress:0.2});
    let r=s.step_with_construction(supply_obs(4,0,4.0),co,&mut Sink::default()).unwrap();
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Warping);
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
    assert!(r.handoffs.contains(&s::Handoff::ToMining(1)));
    assert!(!s.holds().contains_key(&8));
    let mut co=first_ready(5);
    co.pylons.insert(32,c::Pylon{pos:pos(-5.0,0.0),progress:1.0});
    co.power_sources.insert(32,6.5);co.supply_cap=31;
    s.step_with_construction(supply_obs(5,0,12.0),co,&mut Sink::default()).unwrap();
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Completed);
    assert_eq!(s.extra_pylon().unwrap().evidence().unwrap().tag,32);
    assert_eq!(s.extra_pylon().unwrap().evidence().unwrap().attribution,p::Attribution::Unconfirmed);
    supply_step(&mut s,6,100,0.0);
    assert!(supply_policy().decide(s.supply_facts().unwrap()).is_none());
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Completed);
}

#[test]
fn supply_waiting_reserves_priority_not_money_and_does_not_stop_miners(){
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    let r=supply_step(&mut s,3,50,4.0);
    assert_eq!(r.supply_decision,Some(Ok(8)));
    assert_eq!(r.supply_budget_block,Some(b::Block::InsufficientUnreserved));
    assert_eq!(r.production_budget_block,Some(b::Block::HigherPriority));
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Waiting);
    assert!(s.holds().is_empty());
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
    // Once accepted, improving supply is not an implicit L1 cancellation.
    let r=supply_step(&mut s,4,150,9.0);
    assert!(r.calls.iter().any(|x|x.task==8));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::TrainProbe{..})));
    assert_eq!(s.holds().values().map(|h|h.cost.minerals).sum::<u32>(),150);
}

#[test]
fn queued_supply_decision_rechecks_new_observation_before_creation(){
    use skylyn_sc2::supply::Reject;
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    let r=supply_step(&mut s,3,100,8.0);
    assert_eq!(r.supply_decision,Some(Err(Reject::PreconditionsChanged)));
    assert!(s.extra_pylon().is_none());
    assert!(s.holds().get(&8).is_none());
    supply_step(&mut s,4,0,4.0);queue_supply(&mut s);
    assert_eq!(supply_step(&mut s,5,100,4.0).supply_decision,Some(Ok(8)));
}

#[test]
fn supply_request_stale_or_duplicate_is_not_queued_twice(){
    use skylyn_sc2::supply::Reject;
    let mut s=supply_start();supply_ready(&mut s);
    let req=supply_policy().decide(s.supply_facts().unwrap()).unwrap();
    supply_step(&mut s,3,0,4.0);
    assert_eq!(s.submit_supply(req),Err(Reject::Stale));
    let req=supply_policy().decide(s.supply_facts().unwrap()).unwrap();
    s.submit_supply(req.clone()).unwrap();
    assert_eq!(s.submit_supply(req.clone()),Err(Reject::SlotUsed));
    supply_step(&mut s,4,100,4.0);
    assert_eq!(s.submit_supply(req),Err(Reject::SlotUsed));
}

#[test]
fn supply_bad_frame_does_not_consume_queued_decision(){
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    assert_eq!(s.step_with_construction(supply_obs(3,100,4.0),first_ready(4),&mut Sink::default()).unwrap_err(),
        s::Error::InconsistentObservation);
    assert!(s.extra_pylon().is_none());
    assert_eq!(supply_step(&mut s,3,100,4.0).supply_decision,Some(Ok(8)));
}

#[test]
fn supply_grant_rejects_existing_task_id_and_expanded_scope(){
    let mut s=start(c::Priority::PylonFirst);
    let mut g=supply_policy().grant;g.task=3;
    assert_eq!(s.enable_supply(g),Err(s::Error::InvalidDecision));
    let mut g=supply_policy().grant;g.builders.insert(99);
    assert_eq!(s.enable_supply(g),Err(s::Error::Unauthorized));
    let mut g=supply_policy().grant;g.max_radius=20.0;
    assert_eq!(s.enable_supply(g),Err(s::Error::InvalidDecision));
    s.enable_supply(supply_policy().grant).unwrap();
    supply_ready(&mut s);
    let mut req=supply_policy().decide(s.supply_facts().unwrap()).unwrap();
    req.decision.budget.minerals=101;
    assert_eq!(s.submit_supply(req),Err(skylyn_sc2::supply::Reject::InvalidDecision));
    let mut req=supply_policy().decide(s.supply_facts().unwrap()).unwrap();
    req.decision.allowed_builders.insert(99);
    assert_eq!(s.submit_supply(req),Err(skylyn_sc2::supply::Reject::InvalidDecision));
}

#[test]
fn supply_policy_requires_valid_cap_current_power_and_no_pending_pylon(){
    let mut s=supply_start();supply_ready(&mut s);
    let facts=s.supply_facts().unwrap().clone();
    assert!(supply_policy().decide(&facts).is_some());
    for bad in [f32::NAN,-1.0,5.0,24.0]{
        let mut f=facts.clone();f.free_supply=bad;
        assert!(supply_policy().decide(&f).is_none());
    }
    let mut f=facts.clone();f.supply_cap=200;
    assert!(supply_policy().decide(&f).is_none());
    let mut co=first_ready(3);co.power_sources.clear();
    s.step_with_construction(supply_obs(3,0,0.0),co,&mut Sink::default()).unwrap();
    assert!(supply_policy().decide(s.supply_facts().unwrap()).is_none());
    let mut co=first_ready(4);
    co.pylons.insert(99,c::Pylon{pos:pos(6.0,0.0),progress:0.3});
    s.step_with_construction(supply_obs(4,0,0.0),co,&mut Sink::default()).unwrap();
    assert!(supply_policy().decide(s.supply_facts().unwrap()).is_none());
}

#[test]
fn supply_revocation_clears_pending_request_without_native_command(){
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    s.revoke_supply();
    let r=supply_step(&mut s,3,100,4.0);
    assert!(r.supply_decision.is_none());
    assert!(s.extra_pylon().is_none());assert!(s.supply_facts().is_none());
    assert!(!r.calls.iter().any(|x|x.task==8));
}

#[test]
fn supply_revocation_after_admission_keeps_hold_and_late_evidence(){
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    supply_step(&mut s,3,100,4.0);
    s.revoke_supply();
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Cancelled);
    assert_eq!(s.activity(1),Some(s::Activity::Guard));
    assert!(s.holds().contains_key(&8));
    let r=supply_step(&mut s,4,100,4.0);
    assert!(!r.calls.iter().any(|x|x.task==8 || matches!(x.command,s::Command::Gather{worker:1,..})));
    assert!(s.holds().contains_key(&8));
    let mut co=first_ready(5);
    co.pylons.insert(32,c::Pylon{pos:pos(-5.0,0.0),progress:1.0});
    co.power_sources.insert(32,6.5);co.supply_cap=31;
    s.step_with_construction(supply_obs(5,0,12.0),co,&mut Sink::default()).unwrap();
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Cancelled);
    assert!(s.extra_pylon().unwrap().evidence().unwrap().accepted_frame.is_none());
    assert!(!s.holds().contains_key(&8));
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
}

#[test]
fn supply_builder_revoked_before_acceptance_does_not_regrant_or_take_last_miner(){
    use skylyn_sc2::supply::Reject;
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    s.revoke(1);
    let r=supply_step(&mut s,3,100,4.0);
    assert_eq!(r.supply_decision,Some(Err(Reject::PreconditionsChanged)));
    assert_eq!(s.activity(1),None);
    assert_eq!(s.activity(2),Some(s::Activity::Task(2)));
    assert!(s.extra_pylon().is_none());
}

#[test]
fn supply_failed_sdk_call_pauses_and_does_not_reopen_slot(){
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    let r=s.step_with_construction(supply_obs(3,100,4.0),first_ready(3),&mut Sink{fail_build:true,..Default::default()}).unwrap();
    assert_eq!(r.supply_block,Some(c::Block::SdkNotCalled));
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Paused(c::Block::SdkNotCalled));
    assert!(!s.holds().contains_key(&8));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::Gather{worker:1,..})));
    let r=supply_step(&mut s,4,100,4.0);
    assert!(!r.calls.iter().any(|x|x.task==8));
    assert!(supply_policy().decide(s.supply_facts().unwrap()).is_none());
    assert_eq!(s.activity(1),Some(s::Activity::Task(2)));
}

#[test]
fn supply_missing_placement_waits_then_deadline_pauses_without_retry(){
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    let mut co=first_ready(3);co.sites.clear();
    let r=s.step_with_construction(supply_obs(3,100,4.0),co,&mut Sink::default()).unwrap();
    assert_eq!(r.supply_block,Some(c::Block::UnknownPlacement));
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Waiting);
    assert!(!s.holds().contains_key(&8));
    let r=supply_step(&mut s,22,100,4.0);
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Paused(c::Block::Deadline));
    assert!(!r.calls.iter().any(|x|x.task==8));
    assert!(supply_policy().decide(s.supply_facts().unwrap()).is_none());
}

#[test]
fn supply_first_pylon_lost_between_decision_and_acceptance_blocks_new_task(){
    use skylyn_sc2::supply::Reject;
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    let r=s.step_with_construction(supply_obs(3,100,4.0),co(3),&mut Sink::default()).unwrap();
    assert_eq!(r.supply_decision,Some(Err(Reject::PreconditionsChanged)));
    assert!(s.extra_pylon().is_none());
    assert_eq!(s.construction().unwrap().status(),c::Status::Completed);
}

#[test]
fn supply_builder_loss_after_admission_preserves_attempt_and_hold(){
    let mut s=supply_start();supply_ready(&mut s);queue_supply(&mut s);
    supply_step(&mut s,3,100,4.0);
    let mut o=supply_obs(4,100,4.0);
    o.production.ready_probes.remove(&1);o.mining.workers.remove(&1);
    let mut co=first_ready(4);co.builders.remove(&1);co.sites.remove(&1);
    let r=s.step_with_construction(o,co,&mut Sink::default()).unwrap();
    assert_eq!(s.extra_pylon().unwrap().status(),c::Status::Paused(c::Block::BuilderLost));
    assert!(s.extra_pylon().unwrap().attempt().is_some());
    assert!(s.holds().contains_key(&8));
    assert_eq!(s.activity(1),None);
    assert!(!r.calls.iter().any(|x|x.task==8));
    assert!(supply_policy().decide(s.supply_facts().unwrap()).is_none());
}

#[test]
fn supply_expired_request_cannot_create_task(){
    let mut s=start(c::Priority::PylonFirst);
    let mut policy=supply_policy();policy.grant.expires=3;
    s.enable_supply(policy.grant.clone()).unwrap();
    supply_ready(&mut s);
    s.submit_supply(policy.decide(s.supply_facts().unwrap()).unwrap()).unwrap();
    let r=supply_step(&mut s,3,100,4.0);
    assert_eq!(r.supply_decision,Some(Err(skylyn_sc2::supply::Reject::InvalidDecision)));
    assert!(s.extra_pylon().is_none());
    assert!(!r.calls.iter().any(|x|x.task==8));
}

#[test]
fn zero_free_supply_without_l1_request_blocks_probe_and_does_not_build(){
    let mut s=supply_start();supply_ready(&mut s);
    let r=supply_step(&mut s,3,100,0.0);
    assert_eq!(r.production_block,Some(p::Reason::ResourcesUnavailable));
    assert!(s.extra_pylon().is_none());
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::TrainProbe{..}|s::Command::BuildPylon{..})));
}

#[test]
fn trace_witness_is_captured_at_admission_not_end_of_step(){
    let mut s=start(c::Priority::PylonFirst);
    let r=s.step_with_construction(obs(1,150),co(1),&mut Sink{fail_build:true,..Default::default()}).unwrap();
    let call=r.calls.iter().find(|x|matches!(x.command,s::Command::BuildPylon{..})).unwrap();
    assert!(call.witness.granted && !call.witness.retired);
    assert_eq!(call.witness.claim,Some(3));
    assert_eq!(call.witness.hold.unwrap().cost,cost(100,0.0));
    assert_eq!(call.witness.event_cursor,1);
    assert!(!call.sdk_returned);
    assert!(!r.audit_after.contains_key(&3));
    assert!(r.audit_before.is_empty());
    assert_eq!(r.audit_bank,cost(150,3.0));
    assert_eq!(s.activity(1),Some(s::Activity::Guard));
}
