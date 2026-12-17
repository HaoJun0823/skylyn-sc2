use skylyn_sc2::{budget as b, construction as c, economy as e, production as p, session as s, military as m, combat as f};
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

fn military_obs(frame:u64)->m::Observation {
    let builder=c::Builder{ability:Some(true),interruptible:true};
    let site=c::Site{pos:pos(8.0,0.0),visible:true,placement_ok:true};
    m::Observation {frame,gateway_rule:Some(c::Rule{cost:cost(150,0.0),available:true,supply_provided:0.0}),
        builders:BTreeMap::from([(1,builder),(2,builder)]),
        sites:BTreeMap::from([(1,vec![site]),(2,vec![site])]),gateways:BTreeMap::new(),
        zealot_rule:Some(p::Rule{cost:cost(100,2.0),available:true}),ready_zealots:BTreeSet::new()}
}
fn start_count(allow_gateway:bool, max_new:u32, count:u32)->s::Session {
    let(d,g,pd,bg)=decisions(c::Priority::PylonFirst);
    let gd=c::Decision{id:4,budget:cost(150,0.0),max_radius:13.0,deadline:700,..pd.clone()};
    let md=m::Decision{id:5,gateway_task:4,team_id:6,count,unit_budget:cost(100,2.0),
        deadline:1000,attempt_timeout:50};
    let mg=m::Grant{gateway_task:4,allow_gateway,team_id:6,max_new_zealots:max_new};
    s::Session::new_with_military(d,g,obs(0,50),pd,bg,co(0),gd,md,mg,military_obs(0)).unwrap()
}
fn start(allow_gateway:bool, max_new:u32)->s::Session { start_count(allow_gateway,max_new,2) }
#[derive(Default)]
struct Sink { commands:Vec<s::Command>, fail_train:bool, fail_gateway:Option<u64> }
impl s::CommandSink for Sink {
    fn invoke(&mut self,command:s::Command)->bool {
        self.commands.push(command);
        !(self.fail_train && matches!(command,s::Command::TrainZealot{..})
            || matches!(command,s::Command::TrainZealot{gateway}
                if self.fail_gateway==Some(gateway)))
    }
}
fn pylon(frame:u64,progress:f32,power:bool)->c::Observation {
    let mut o=co(frame);
    o.pylons.insert(30,c::Pylon{pos:pos(5.0,0.0),progress});
    if power { o.power_sources.insert(30,6.5); o.supply_cap=23; }
    o
}
fn gateway(frame:u64,progress:f32,powered:bool,idle:bool,order:bool,zealots:&[u64])->m::Observation {
    let mut o=military_obs(frame);
    o.gateways.insert(31,m::Gateway{pos:pos(8.0,0.0),progress,powered,idle,
        train_available:Some(true),zealot_order:order});
    o.ready_zealots.extend(zealots.iter().copied());
    o
}
fn with_second_gateway(mut o:m::Observation,progress:f32,powered:bool,idle:bool,order:bool)->m::Observation{
    o.gateways.insert(32,m::Gateway{pos:pos(10.0,0.0),progress,powered,idle,
        train_available:Some(true),zealot_order:order});
    o
}

#[test]
fn additional_gateway_requires_primary_binding_and_pool_capacity(){
    let mut s=start(true,2);
    let mut early=with_second_gateway(gateway(0,1.0,true,true,false,&[]),1.0,true,true,false);
    early.gateways.insert(33,m::Gateway{pos:pos(12.0,0.0),progress:1.0,powered:true,
        idle:true,train_available:Some(true),zealot_order:false});
    assert_eq!(s.authorize_additional_gateway(32,&early),Err(m::Block::DependencyUnavailable));
    // Now the extra structure really is observed, but the primary is not bound.
    early.frame=1;
    step(&mut s,obs(1,0),co(1),early.clone());
    assert_eq!(s.authorize_additional_gateway(32,&early),Err(m::Block::Inactive));
    assert_eq!(s.activity(32),None);

    let mut s=start(true,2);
    let ready=ready_two_gateways(&mut s);
    assert_eq!(s.authorize_additional_gateway(32,&ready),Ok(()));
    assert_eq!(s.authorize_additional_gateway(33,&ready),Err(m::Block::Unauthorized));
    assert_eq!(s.military().unwrap().bound_gateways(),&BTreeSet::from([31,32]));
    assert_eq!(s.activity(33),None);
}
fn with_probe(frame:u64,bank:u32)->s::Observation {
    let mut o=obs(frame,bank);
    o.production.ready_probes.insert(3);
    let w=o.mining.workers[&1]; o.mining.workers.insert(3,w);
    o
}
fn step(s:&mut s::Session,o:s::Observation,co:c::Observation,mo:m::Observation)->s::StepReport {
    s.step_with_military(o,co,mo,&mut Sink::default()).unwrap()
}
fn build_pylon(s:&mut s::Session) {
    let r=step(s,obs(1,100),co(1),military_obs(1));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::BuildPylon{..})));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::BuildGateway{..}|s::Command::TrainZealot{..})));
    let r=step(s,obs(2,50),pylon(2,0.2,false),military_obs(2));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::TrainProbe{..})));
}
fn build_gateway(s:&mut s::Session) {
    build_pylon(s);
    let r=step(s,with_probe(3,150),pylon(3,1.0,true),military_obs(3));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::BuildGateway{power_source:30,..})));
    assert_eq!(s.gateway().unwrap().status(),c::Status::AwaitingStart);
    assert_eq!(s.activity(3),None); // Probe acquisition does not grant control.
    step(s,with_probe(4,0),pylon(4,1.0,true),gateway(4,0.2,true,true,false,&[]));
}
// Parallel fixtures must first complete the primary construction in an
// accepted observation. A fabricated same-frame ready Gateway is not authority.
fn ready_two_gateways(s:&mut s::Session)->m::Observation{
    build_pylon(s);
    let r=step(s,with_probe(3,150),pylon(3,1.0,true),military_obs(3));
    assert!(r.calls.iter().any(|c|matches!(c.command,s::Command::BuildGateway{..})));
    let mut ready=with_second_gateway(gateway(4,1.0,true,true,false,&[]),1.0,true,true,false);
    ready.gateways.insert(33,m::Gateway{pos:pos(12.0,0.0),progress:1.0,powered:true,
        idle:true,train_available:Some(true),zealot_order:false});
    let r=step(s,with_probe(4,0),pylon(4,1.0,true),ready.clone());
    assert_eq!(s.military().unwrap().bound_gateways(),&BTreeSet::from([31]));
    assert!(!r.calls.iter().any(|c|matches!(c.command,s::Command::TrainZealot{..})));
    ready
}
fn train_first(s:&mut s::Session) {
    build_gateway(s);
    let r=step(s,with_probe(5,100),pylon(5,1.0,true),gateway(5,1.0,true,true,false,&[]));
    assert!(r.calls.iter().any(|x|x.command==s::Command::TrainZealot{gateway:31}));
    assert_eq!(r.new_grants,vec![31]);
    assert_eq!(s.activity(31),Some(s::Activity::Task(5)));
}
fn order(s:&mut s::Session,frame:u64,zealots:&[u64]) {
    let r=step(s,with_probe(frame,100),pylon(frame,1.0,true),gateway(frame,1.0,true,false,true,zealots));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::TrainZealot{..})));
}
fn first_done(s:&mut s::Session) {
    train_first(s); order(s,6,&[]);
    let r=step(s,with_probe(7,100),pylon(7,1.0,true),gateway(7,1.0,true,true,false,&[40]));
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::TrainZealot{..})));
}

#[test]
fn dependency_chain_and_two_distinct_acquisitions() {
    let mut s=start(true,2); first_done(&mut s); order(&mut s,8,&[40]);
    let r=step(&mut s,with_probe(9,100),pylon(9,1.0,true),gateway(9,1.0,true,true,false,&[40,41]));
    let m=s.military().unwrap();
    assert_eq!(m.status(),m::Status::Completed);
    assert_eq!(m.acquired_count(),2);
    assert_eq!(m.attempts().len(),2);
    assert!(m.acquisitions().iter().all(|a|a.attribution==p::Attribution::Unconfirmed));
    assert_eq!(r.new_grants,vec![41]);
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert_eq!(s.activity(41),Some(s::Activity::Guard));
    assert_eq!(s.activity(31),Some(s::Activity::Guard));
    assert!(s.holds().is_empty());
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::TrainZealot{..})));
}

#[test]
fn gateway_waits_for_current_power_and_pylon_completion() {
    let mut s=start(true,2); build_pylon(&mut s);
    let r=step(&mut s,with_probe(3,200),pylon(3,1.0,false),military_obs(3));
    assert_eq!(r.gateway_block,Some(c::Block::DependencyUnavailable));
    assert_eq!(s.gateway().unwrap().status(),c::Status::Waiting);
    assert!(s.gateway().unwrap().attempt().is_none());
}

#[test]
fn native_accepted_site_outside_selected_power_is_not_admitted() {
    let mut s=start(true,2); build_pylon(&mut s);
    let mut mo=military_obs(3);
    for sites in mo.sites.values_mut(){sites[0].pos=pos(-8.0,0.0);}
    let r=step(&mut s,with_probe(3,200),pylon(3,1.0,true),mo);
    assert_eq!(r.gateway_block,Some(c::Block::NoAcceptedSite));
    assert!(!s.holds().contains_key(&4));
}

#[test]
fn gateway_uses_shared_budget_and_worker_claim() {
    let mut s=start(true,2); build_pylon(&mut s);
    let r=step(&mut s,with_probe(3,149),pylon(3,1.0,true),military_obs(3));
    assert_eq!(r.gateway_budget_block,Some(b::Block::InsufficientUnreserved));
    let r=step(&mut s,with_probe(4,150),pylon(4,1.0,true),military_obs(4));
    let worker=r.calls.iter().find_map(|x|match x.command {
        s::Command::BuildGateway{worker,..}=>Some(worker),_=>None}).unwrap();
    assert_eq!(s.activity(worker),Some(s::Activity::Task(4)));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::Gather{worker:w,..} if w==worker)));
    assert_eq!(s.holds()[&4].cost,cost(150,0.0));
}

#[test]
fn unpowered_gateway_does_not_complete_or_grant() {
    let mut s=start(true,2); build_gateway(&mut s);
    let r=step(&mut s,with_probe(5,200),pylon(5,1.0,true),gateway(5,1.0,false,true,false,&[]));
    assert_eq!(s.gateway().unwrap().status(),c::Status::Warping);
    assert_eq!(s.activity(31),None);
    assert!(r.new_grants.is_empty());
    assert!(s.military().unwrap().attempts().is_empty());
}

#[test]
fn future_gateway_grant_is_required() {
    let mut s=start(false,2); build_gateway(&mut s);
    step(&mut s,with_probe(5,200),pylon(5,1.0,true),gateway(5,1.0,true,true,false,&[]));
    assert_eq!(s.military().unwrap().status(),m::Status::Paused(m::Block::Unauthorized));
    assert_eq!(s.activity(31),None);
}

#[test]
fn revoked_future_tag_is_not_regranted() {
    let mut s=start(true,2); build_gateway(&mut s); s.revoke(31);
    step(&mut s,with_probe(5,200),pylon(5,1.0,true),gateway(5,1.0,true,true,false,&[]));
    assert_eq!(s.military().unwrap().status(),m::Status::Paused(m::Block::Unauthorized));
    assert_eq!(s.activity(31),None);
}

#[test]
fn no_matching_order_means_no_acquisition_or_repeat() {
    let mut s=start(true,2); train_first(&mut s);
    step(&mut s,with_probe(6,200),pylon(6,1.0,true),gateway(6,1.0,true,true,false,&[40]));
    step(&mut s,with_probe(55,200),pylon(55,1.0,true),gateway(55,1.0,true,true,false,&[40]));
    assert_eq!(s.military().unwrap().attempts()[0].state,m::AttemptState::Quarantined(m::Block::EffectUnconfirmed));
    assert_eq!(s.military().unwrap().acquired_count(),0);
    assert_eq!(s.military().unwrap().attempts().len(),1);
    assert!(s.military_holds().contains_key(&(5,1)));
    assert_eq!(s.activity(40),None);
}

#[test]
fn ambiguous_new_tags_pause_and_keep_hold() {
    let mut s=start(true,2); train_first(&mut s); order(&mut s,6,&[]);
    step(&mut s,with_probe(7,200),pylon(7,1.0,true),gateway(7,1.0,true,true,false,&[40,41]));
    assert_eq!(s.military().unwrap().attempts()[0].state,m::AttemptState::Quarantined(m::Block::AmbiguousNewUnits));
    assert_eq!(s.military().unwrap().acquired_count(),0);
    assert!(s.military_holds().contains_key(&(5,1)));
    assert_eq!(s.activity(40),None);
}

#[test]
fn loss_of_gateway_preserves_partial_progress_and_no_replacement() {
    let mut s=start(true,2); first_done(&mut s);
    let mut mo=military_obs(8); mo.ready_zealots.insert(40);
    step(&mut s,with_probe(8,200),pylon(8,1.0,true),mo);
    assert_eq!(s.military().unwrap().status(),m::Status::Paused(m::Block::GatewayLost));
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert_eq!(s.activity(31),None);
    assert!(s.military_holds().contains_key(&(5,2)));
    let r=step(&mut s,with_probe(9,200),pylon(9,1.0,true),gateway(9,1.0,true,true,false,&[40,41]));
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert_eq!(s.activity(31),None);
    assert_eq!(s.activity(41),None);
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::TrainZealot{..})));
}

#[test]
fn disappearance_does_not_decrement_acquisition_or_regrant() {
    let mut s=start(true,2); first_done(&mut s); order(&mut s,8,&[]);
    assert_eq!(s.military().unwrap().roster()[&40],m::MemberState::Unavailable);
    assert_eq!(s.activity(40),None);
    step(&mut s,with_probe(9,200),pylon(9,1.0,true),gateway(9,1.0,true,true,false,&[40,41]));
    assert_eq!(s.military().unwrap().acquired_count(),2);
    assert_eq!(s.activity(40),None);
    assert_eq!(s.activity(41),Some(s::Activity::Guard));
}

#[test]
fn team_grant_cap_is_independent_of_acquisition_count() {
    let mut s=start(true,1); first_done(&mut s); s.revoke(40); order(&mut s,8,&[40]);
    step(&mut s,with_probe(9,200),pylon(9,1.0,true),gateway(9,1.0,true,true,false,&[40,41]));
    assert_eq!(s.military().unwrap().status(),m::Status::Completed);
    assert_eq!(s.military().unwrap().roster().len(),1);
    assert_eq!(s.military().unwrap().roster()[&40],m::MemberState::Revoked);
    assert_eq!(s.activity(41),None);
}

#[test]
fn no_zealot_grant_policy_still_allows_world_acquisition() {
    let mut s=start(true,0); first_done(&mut s);
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert!(s.military().unwrap().roster().is_empty());
    assert_eq!(s.activity(40),None);
}

#[test]
fn cancelled_attempt_keeps_hold_and_records_late_tag_without_grant() {
    let mut s=start(true,2); train_first(&mut s); order(&mut s,6,&[]); s.cancel_military();
    step(&mut s,with_probe(7,200),pylon(7,1.0,true),gateway(7,1.0,true,true,false,&[40]));
    assert_eq!(s.military().unwrap().status(),m::Status::Cancelled);
    assert_eq!(s.military().unwrap().acquired_count(),0);
    assert_eq!(s.military().unwrap().late_seen().get(&40),Some(&7));
    assert!(s.military_holds().contains_key(&(5,1)));
    assert_eq!(s.activity(40),None);
}

#[test]
fn native_no_call_releases_hold_and_gateway_for_remaining_slot() {
    let mut s=start(true,2); build_gateway(&mut s);
    s.step_with_military(with_probe(5,100),pylon(5,1.0,true),gateway(5,1.0,true,true,false,&[]),
        &mut Sink{fail_train:true,..Default::default()}).unwrap();
    assert_eq!(s.military().unwrap().attempts()[0].state,m::AttemptState::NoCall);
    assert!(!s.military_holds().contains_key(&(5,1)));
    let r=step(&mut s,with_probe(6,100),pylon(6,1.0,true),gateway(6,1.0,true,true,false,&[]));
    assert!(r.calls.iter().any(|c|c.command==s::Command::TrainZealot{gateway:31}));
    assert_eq!(s.military().unwrap().attempts().len(),2);
    assert!(s.military_holds().contains_key(&(5,2)));
}

#[test]
fn one_gateway_no_call_does_not_block_peer_or_later_slot(){
    let mut s=start_count(true,3,3);
    let second=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&second).unwrap();
    let mut o=with_probe(5,200);
    o.production.probe_rule=None;
    o.production.resources.supply=4.0;
    let mut sink=Sink{fail_gateway:Some(31),..Default::default()};
    let r=s.step_with_military(o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false),
        &mut sink).unwrap();
    let returned:BTreeMap<_,_>=r.calls.iter().filter_map(|c|match c.command{
        s::Command::TrainZealot{gateway}=>Some((gateway,c.sdk_returned)),_=>None}).collect();
    assert_eq!(returned,BTreeMap::from([(31,false),(32,true)]));
    assert_eq!(s.military().unwrap().attempts()[0].state,m::AttemptState::NoCall);
    assert!(!s.military_holds().contains_key(&(5,1)));
    assert!(s.military_holds().contains_key(&(5,2)));

    let mut o=with_probe(6,200);
    o.production.probe_rule=None;
    o.production.resources.supply=4.0;
    let r=step(&mut s,o,pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,true,false,&[]),1.0,true,false,true));
    assert!(r.calls.iter().any(|c|c.command==s::Command::TrainZealot{gateway:31}));
    assert_eq!(s.military().unwrap().attempts().len(),3);
    assert!(s.military_holds().contains_key(&(5,2)));
    assert!(s.military_holds().contains_key(&(5,3)));
}

#[test]
fn insufficient_supply_blocks_training_without_attempt() {
    let mut s=start(true,2); build_gateway(&mut s);
    let mut o=with_probe(5,100); o.production.resources.supply=1.0;
    let r=step(&mut s,o,pylon(5,1.0,true),gateway(5,1.0,true,true,false,&[]));
    assert_eq!(r.military_budget_block,Some(b::Block::InsufficientUnreserved));
    assert!(s.military().unwrap().attempts().is_empty());
}

#[test]
fn power_loss_between_attempts_blocks_next_admission() {
    let mut s=start(true,2); train_first(&mut s); order(&mut s,6,&[]);
    let r=step(&mut s,with_probe(7,200),pylon(7,1.0,true),gateway(7,1.0,false,true,false,&[40]));
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert_eq!(r.military_block,Some(m::Block::Unpowered));
    assert_eq!(s.military().unwrap().attempts().len(),1);
}

#[test]
fn wrong_frame_or_cross_type_tag_collision_dispatches_nothing() {
    let mut s=start(true,2); let mut sink=Sink::default();
    assert_eq!(s.step_with_military(obs(1,100),co(1),military_obs(2),&mut sink).unwrap_err(),s::Error::InconsistentObservation);
    let mut mo=military_obs(1); mo.ready_zealots.insert(1);
    assert_eq!(s.step_with_military(obs(1,100),co(1),mo,&mut sink).unwrap_err(),s::Error::InconsistentObservation);
    assert!(sink.commands.is_empty());
}

#[test]
fn failed_pylon_dependency_pauses_downstream_without_alternative() {
    let mut s=start(true,2); s.cancel_construction();
    step(&mut s,obs(1,500),co(1),military_obs(1));
    assert_eq!(s.gateway().unwrap().status(),c::Status::Paused(c::Block::DependencyUnavailable));
    assert_eq!(s.military().unwrap().status(),m::Status::Paused(m::Block::DependencyUnavailable));
}


#[test]
fn previously_seen_zealot_cannot_count_when_reappearing() {
    let mut s=start(true,2); build_gateway(&mut s);
    let r=step(&mut s,with_probe(5,100),pylon(5,1.0,true),gateway(5,1.0,true,true,false,&[39]));
    assert!(r.calls.iter().any(|x|matches!(x.command,s::Command::TrainZealot{..})));
    order(&mut s,6,&[]);
    step(&mut s,with_probe(7,200),pylon(7,1.0,true),gateway(7,1.0,true,true,false,&[39]));
    assert_eq!(s.military().unwrap().acquired_count(),0);
    assert_eq!(s.activity(39),None);
    assert_eq!(s.military().unwrap().attempts().len(),1);
}

#[test]
fn early_tag_before_order_is_not_retroactively_counted() {
    let mut s=start(true,2); train_first(&mut s);
    step(&mut s,with_probe(6,100),pylon(6,1.0,true),gateway(6,1.0,true,false,false,&[40]));
    order(&mut s,7,&[40]);
    step(&mut s,with_probe(8,100),pylon(8,1.0,true),gateway(8,1.0,true,true,false,&[40]));
    assert_eq!(s.military().unwrap().acquired_count(),0);
    assert_eq!(s.activity(40),None);
}

#[test]
fn changed_unit_rule_cost_is_not_silently_authorized() {
    let mut s=start(true,2); build_gateway(&mut s);
    let mut mo=gateway(5,1.0,true,true,false,&[]);
    mo.zealot_rule.as_mut().unwrap().cost.minerals=125;
    let r=step(&mut s,with_probe(5,500),pylon(5,1.0,true),mo);
    assert_eq!(r.military_block,Some(m::Block::BudgetExceeded));
    assert!(s.military().unwrap().attempts().is_empty());
}

#[test]
fn two_gateways_dispatch_and_settle_attempts_independently(){
    let mut s=start(true,2);
    let second=ready_two_gateways(&mut s);
    assert_eq!(s.authorize_additional_gateway(32,&second),Ok(()));

    let mut o=with_probe(5,200);
    o.production.probe_rule=None;
    o.production.resources.supply=4.0;
    let r=step(&mut s,o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false));
    let trained:BTreeSet<_>=r.calls.iter().filter_map(|c|match c.command{
        s::Command::TrainZealot{gateway}=>Some(gateway),_=>None}).collect();
    assert_eq!(trained,BTreeSet::from([31,32]));
    assert_eq!(r.calls.iter().filter(|c|matches!(c.command,s::Command::TrainZealot{..})).count(),2);
    assert_eq!(s.military_holds().len(),2);
    assert_eq!(s.military_holds()[&(5,1)].cost,cost(100,2.0));
    assert_eq!(s.military_holds()[&(5,2)].cost,cost(100,2.0));

    step(&mut s,with_probe(6,200),pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,false,true,&[]),1.0,true,false,true));
    let r=step(&mut s,with_probe(7,200),pylon(7,1.0,true),
        with_second_gateway(gateway(7,1.0,true,true,false,&[40]),1.0,true,false,true));
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert_eq!(r.new_grants,vec![40]);
    assert!(!s.military_holds().contains_key(&(5,1)));
    assert!(s.military_holds().contains_key(&(5,2)));
    assert!(matches!(r.budget_events.as_slice(),[
        b::Event::AttemptReleased{task:5,attempt:1,reason:b::ReleaseReason::ObservedReconciliation{evidence_frame:7},..}]));

    let mut mo=with_second_gateway(gateway(8,1.0,true,true,false,&[40]),1.0,true,true,false);
    mo.ready_zealots.insert(41);
    let r=step(&mut s,with_probe(8,200),pylon(8,1.0,true),mo);
    assert_eq!(s.military().unwrap().status(),m::Status::Completed);
    assert_eq!(s.military().unwrap().acquired_count(),2);
    assert_eq!(r.new_grants,vec![41]);
    assert!(s.military_holds().is_empty());
}

#[test]
fn lost_gateway_quarantines_its_attempt_while_peer_settles(){
    let mut s=start(true,2);
    let second=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&second).unwrap();
    // Primary starts at frame 5 with only one affordable unit.
    let r=step(&mut s,with_probe(5,100),pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false));
    assert!(r.calls.iter().any(|c|c.command==s::Command::TrainZealot{gateway:31}));
    // The peer starts later, while primary remains unresolved.
    let mut o=with_probe(10,200);
    o.production.resources.supply=4.0;
    let r=step(&mut s,o,pylon(10,1.0,true),
        with_second_gateway(gateway(10,1.0,true,false,true,&[]),1.0,true,true,false));
    assert!(r.calls.iter().any(|c|c.command==s::Command::TrainZealot{gateway:32}));
    step(&mut s,with_probe(11,200),pylon(11,1.0,true),
        with_second_gateway(gateway(11,1.0,true,false,true,&[]),1.0,true,false,true));

    let mut peer=with_second_gateway(gateway(12,1.0,true,true,false,&[]),1.0,true,false,true);
    peer.gateways.remove(&31);
    let r=step(&mut s,with_probe(12,200),pylon(12,1.0,true),peer);
    assert_eq!(r.lost_gateways,vec![31]);
    assert_eq!(r.military_attempts[0].state,m::AttemptState::Quarantined(m::Block::GatewayLost));
    assert_eq!(r.military_attempts[1].state,m::AttemptState::AwaitingUnit);
    assert_eq!(s.military_holds().len(),2);

    // Completion at 56 is after lost Attempt's bounded window (5+50),
    // but before the still-live peer's own deadline (10+50).
    let mut peer=with_second_gateway(gateway(56,1.0,true,true,false,&[41]),1.0,true,true,false);
    peer.gateways.remove(&31);
    let r=step(&mut s,with_probe(56,200),pylon(56,1.0,true),peer);
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert_eq!(s.military().unwrap().status(),m::Status::Paused(m::Block::GatewayLost));
    assert!(s.military_holds().contains_key(&(5,1)));
    assert!(!s.military_holds().contains_key(&(5,2)));
    assert_eq!(r.new_grants,vec![41]);
}

#[test]
fn lost_gateway_does_not_free_a_cumulative_enrollment_slot(){
    let mut s=start_count(true,4,4);
    let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    s.revoke(32);
    assert_eq!(s.military().unwrap().bound_gateways(),&BTreeSet::from([31]));
    assert_eq!(s.military().unwrap().enrolled_gateways(),&BTreeSet::from([31,32]));
    assert_eq!(s.authorize_additional_gateway(33,&ready),Err(m::Block::Unauthorized));
    assert_eq!(s.activity(33),None);
}

#[test]
fn forged_same_frame_gateway_snapshot_does_not_grant_authority(){
    let mut s=start(true,2);
    let mut ready=ready_two_gateways(&mut s);
    ready.gateways.insert(99,ready.gateways[&32]);
    assert_eq!(s.authorize_additional_gateway(99,&ready),Err(m::Block::DependencyUnavailable));
    assert_eq!(s.activity(99),None);
    ready.gateways.get_mut(&32).unwrap().pos=pos(11.0,0.0);
    assert_eq!(s.authorize_additional_gateway(32,&ready),Err(m::Block::DependencyUnavailable));
}

#[test]
fn lost_gateway_and_peer_completion_same_step_remain_ambiguous(){
    let mut s=start(true,2);
    let second=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&second).unwrap();
    let mut o=with_probe(5,200);
    o.production.probe_rule=None;
    o.production.resources.supply=4.0;
    step(&mut s,o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false));
    step(&mut s,with_probe(6,200),pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,false,true,&[]),1.0,true,false,true));

    // Gateway 31 disappears exactly when Gateway 32 completes, and a new
    // Zealot is observed. Either attempt could have produced this tag.
    let mut peer=with_second_gateway(gateway(7,1.0,true,true,false,&[40]),1.0,true,true,false);
    peer.gateways.remove(&31);
    let r=step(&mut s,with_probe(7,200),pylon(7,1.0,true),peer);
    let attempts=s.military().unwrap().attempts();
    assert_eq!(attempts[0].state,m::AttemptState::Quarantined(m::Block::GatewayLost));
    assert_eq!(attempts[1].state,m::AttemptState::Quarantined(m::Block::AmbiguousNewUnits));
    assert!(attempts[0].candidates.contains(&40));
    assert_eq!(s.military().unwrap().acquired_count(),0);
    assert!(s.military_holds().contains_key(&(5,1)));
    assert!(s.military_holds().contains_key(&(5,2)));
    assert!(r.new_grants.is_empty());
}

#[test]
fn unknown_ability_differs_from_currently_unavailable() {
    let mut s=start(true,2); build_gateway(&mut s);
    let mut mo=gateway(5,1.0,true,true,false,&[]);
    mo.gateways.get_mut(&31).unwrap().train_available=None;
    let r=step(&mut s,with_probe(5,500),pylon(5,1.0,true),mo);
    assert_eq!(r.military_block,Some(m::Block::UnknownAbility));
    let mut mo=gateway(6,1.0,true,true,false,&[]);
    mo.gateways.get_mut(&31).unwrap().train_available=Some(false);
    let r=step(&mut s,with_probe(6,500),pylon(6,1.0,true),mo);
    assert_eq!(r.military_block,Some(m::Block::AbilityUnavailable));
}

#[test]
fn second_attempt_hold_survives_first_attempt_evidence() {
    let mut s=start(true,2); first_done(&mut s);
    assert_eq!(s.military_holds()[&(5,2)].admitted_frame,7);
    order(&mut s,8,&[40]);
    assert_eq!(s.military_holds()[&(5,2)].admitted_frame,7);
    assert_eq!(s.military().unwrap().attempts().len(),2);
}

#[test]
fn revoking_gateway_mid_attempt_preserves_count_and_stops_commands() {
    let mut s=start(true,2); first_done(&mut s); s.revoke(31);
    let r=step(&mut s,with_probe(8,500),pylon(8,1.0,true),gateway(8,1.0,true,true,false,&[40,41]));
    assert_eq!(s.military().unwrap().status(),m::Status::Paused(m::Block::Unauthorized));
    assert_eq!(s.military().unwrap().acquired_count(),1);
    assert_eq!(s.activity(31),None);
    assert_eq!(s.activity(41),None);
    assert!(s.military_holds().contains_key(&(5,2)));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::TrainZealot{..})));
}

#[test]
fn supply_waits_for_gateway_then_shares_budget_with_zealot_commitment(){
    use skylyn_sc2::supply as u;
    let mut s=start(true,2);
    let policy=u::Policy{grant:u::Grant{task:8,base:9,builders:BTreeSet::from([1,2]),
        budget:cost(100,0.0),min_radius:4.0,max_radius:9.0,expires:100},
        low_water:4.0,task_timeout:20};
    s.enable_supply(policy.grant.clone()).unwrap();
    build_gateway(&mut s);
    assert!(policy.decide(s.supply_facts().unwrap()).is_none());
    step(&mut s,with_probe(5,0),pylon(5,1.0,true),gateway(5,1.0,true,true,false,&[]));
    assert_eq!(s.gateway().unwrap().status(),c::Status::Completed);
    assert_eq!(s.military().unwrap().status(),m::Status::Waiting);
    s.submit_supply(policy.decide(s.supply_facts().unwrap()).unwrap()).unwrap();
    let mut co=pylon(6,1.0,true);
    for sites in co.sites.values_mut(){sites[0].pos=pos(-5.0,0.0);}
    let r=step(&mut s,with_probe(6,100),co,gateway(6,1.0,true,true,false,&[]));
    assert_eq!(r.supply_decision,Some(Ok(8)));
    assert!(r.calls.iter().any(|x|x.task==8));
    assert_eq!(r.military_budget_block,Some(b::Block::InsufficientUnreserved));
    assert_eq!(s.military().unwrap().status(),m::Status::Waiting);
    assert_eq!(s.holds()[&8].cost,cost(100,0.0));
    assert!(!r.calls.iter().any(|x|matches!(x.command,s::Command::TrainZealot{..})));
    let mut co=pylon(7,1.0,true);
    co.pylons.insert(32,c::Pylon{pos:pos(-5.0,0.0),progress:0.2});
    let r=step(&mut s,with_probe(7,100),co,gateway(7,1.0,true,true,false,&[]));
    assert!(r.calls.iter().any(|x|x.command==s::Command::TrainZealot{gateway:31}));
    assert_eq!(s.military().unwrap().status(),m::Status::Running);
    assert!(!s.holds().contains_key(&8));
}


fn combat_frame(frame:u64, actors:&[(u64,e::Pos)])->f::Observation{
    f::Observation{frame,actors:actors.iter().map(|&(tag,pos)|(tag,f::Actor{
        pos,order:f::Order::Idle,move_available:Some(true),attack_available:Some(true),
        hold_available:Some(true),attackable:BTreeSet::new(),in_range:BTreeSet::new(),
    })).collect(), enemies:BTreeMap::new(),sites:vec![pos(4.0,0.0),pos(7.0,0.0)]}
}

#[test]
fn two_gateways_feed_individual_combat_actors_with_observed_effects(){
    let mut s=start(true,2);
    let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    s.enable_defense(f::Decision{id:9,team:6,fixed_base:9,center:pos(0.0,0.0),radius:14.0,
        rally_min:4.0,rally_max:8.0,local_radius:8.0,approach_step:4.0,
        min_interval:1,feedback_timeout:20,deadline:1200},f::Grant{task:9,team:6,max_members:2}).unwrap();
    let mut sink=Sink::default();
    let mut o=with_probe(5,200);o.production.resources.supply=4.0;
    let r=s.step_with_combat(o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false),
        combat_frame(5,&[]),&mut sink).unwrap();
    assert_eq!(r.calls.iter().filter(|c|matches!(c.command,s::Command::TrainZealot{..})).count(),2);
    assert!(r.combat_effects.is_empty());
    s.step_with_combat(with_probe(6,200),pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,false,true,&[]),1.0,true,false,true),
        combat_frame(6,&[]),&mut sink).unwrap();

    let r=s.step_with_combat(with_probe(7,200),pylon(7,1.0,true),
        with_second_gateway(gateway(7,1.0,true,true,false,&[40]),1.0,true,false,true),
        combat_frame(7,&[(40,pos(0.0,0.0))]),&mut sink).unwrap();
    assert_eq!(r.combat_assignments,vec![40]);
    let first=r.calls.iter().find_map(|c|match c.command{
        s::Command::Combat{actor:40,action:f::Action::Move{point,..}}=>Some(point),_=>None}).unwrap();
    assert!(r.combat_effects.is_empty());
    assert_eq!(r.military_attempts[0].accepted.unwrap().tag,40);
    assert_eq!(r.enrolled_gateways,vec![31,32]);
    assert_eq!(r.observed_zealots,vec![40]);
    assert!(s.military_holds().contains_key(&(5,2)));

    let mo=with_second_gateway(gateway(8,1.0,true,true,false,&[40,41]),1.0,true,true,false);
    let r=s.step_with_combat(with_probe(8,200),pylon(8,1.0,true),mo,
        combat_frame(8,&[(40,first),(41,pos(0.0,0.0))]),&mut sink).unwrap();
    assert_eq!(r.combat_assignments,vec![41]);
    let second=r.calls.iter().find_map(|c|match c.command{
        s::Command::Combat{actor:41,action:f::Action::Move{point,..}}=>Some(point),_=>None}).unwrap();
    assert_ne!(first,second);
    assert!(r.combat_effects.iter().any(|e|e.actor==40 && e.admitted_frame==7
        && e.effect==f::Effect::Arrived));
    assert_eq!(r.military_attempts[1].accepted.unwrap().tag,41);
    assert!(s.military_holds().is_empty());

    let r=s.step_with_combat(with_probe(9,200),pylon(9,1.0,true),
        with_second_gateway(gateway(9,1.0,true,true,false,&[40,41]),1.0,true,true,false),
        combat_frame(9,&[(40,first),(41,second)]),&mut sink).unwrap();
    assert!(r.combat_effects.iter().any(|e|e.actor==41 && e.admitted_frame==8
        && e.effect==f::Effect::Arrived));
    assert_eq!(s.activity(40),Some(s::Activity::Task(9)));
    assert_eq!(s.activity(41),Some(s::Activity::Task(9)));
    assert_eq!(s.activity(6),None); // Team never receives a command.
    let line=skylyn_sc2::trace::step_line(9,&r);
    assert!(line.contains("\"v\":4") && line.contains("\"effect\":\"arrived\""));
    s.revoke(40);
    let r=s.step_with_combat(with_probe(10,200),pylon(10,1.0,true),
        with_second_gateway(gateway(10,1.0,true,true,false,&[40,41]),1.0,true,true,false),
        combat_frame(10,&[(40,first),(41,second)]),&mut sink).unwrap();
    assert!(!r.calls.iter().any(|c|matches!(c.command,s::Command::Combat{actor:40,..})));
    assert_eq!(s.activity(40),None);
}

#[test]
fn active_operation_claims_fixed_group_not_first_arrival_and_recall_releases(){
    use skylyn_sc2::operation as op;
    let mut s=start(true,2);
    let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    let d=op::Decision{id:10,team:6,fixed_base:9,home:pos(0.0,0.0),objective:pos(20.0,0.0),
        home_radius:4.0,objective_radius:3.0,corridor:6.0,step:4.0,local_radius:8.0,members:2,
        launch_deadline:60,raid_deadline:100,return_deadline:150,contact_timeout:20,min_interval:1,feedback_timeout:20};
    assert!(s.enable_operation(d,op::Grant{task:10,team:6,members:1}).is_err());
    s.enable_operation(d,op::Grant{task:10,team:6,members:2}).unwrap();
    let mut sink=Sink::default();
    let mut o=with_probe(5,200);o.production.resources.supply=4.0;
    s.step_with_combat(o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false),
        combat_frame(5,&[]),&mut sink).unwrap();
    s.step_with_combat(with_probe(6,200),pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,false,true,&[]),1.0,true,false,true),
        combat_frame(6,&[]),&mut sink).unwrap();
    let r=s.step_with_combat(with_probe(7,200),pylon(7,1.0,true),
        with_second_gateway(gateway(7,1.0,true,true,false,&[40]),1.0,true,false,true),
        combat_frame(7,&[(40,pos(0.0,0.0))]),&mut sink).unwrap();
    assert_eq!(r.operation.unwrap().phase,op::Phase::Waiting);
    assert!(r.combat_assignments.is_empty());
    assert!(!r.calls.iter().any(|c|matches!(c.command,s::Command::Raid{..})));
    let r=s.step_with_combat(with_probe(8,200),pylon(8,1.0,true),
        with_second_gateway(gateway(8,1.0,true,true,false,&[40,41]),1.0,true,true,false),
        combat_frame(8,&[(40,pos(0.0,0.0)),(41,pos(0.0,0.0))]),&mut sink).unwrap();
    assert_eq!(r.combat_assignments,vec![40,41]);
    assert_eq!(r.calls.iter().filter(|c|matches!(c.command,s::Command::Raid{phase:op::Phase::Advancing,..})).count(),2);
    assert!(r.calls.iter().filter(|c|matches!(c.command,s::Command::Raid{..})).all(|c|c.witness.claim==Some(10)));
    assert!(skylyn_sc2::trace::raid_step_line(4,&r).contains("\"v\":5"));
    assert!(s.request_operation_return());
    let r=s.step_with_combat(with_probe(9,200),pylon(9,1.0,true),
        with_second_gateway(gateway(9,1.0,true,true,false,&[40,41]),1.0,true,true,false),
        combat_frame(9,&[(40,pos(4.0,0.0)),(41,pos(4.0,0.0))]),&mut sink).unwrap();
    assert_eq!(r.operation.unwrap().outcome,Some(op::Outcome::ReturnedIncomplete));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert_eq!(s.activity(41),Some(s::Activity::Guard));
}

#[test]
fn navigation_recovery_uses_existing_exclusive_claim_and_one_call(){
    use skylyn_sc2::{operation as op,navigation as nav};
    let mut s=start(true,2);
    let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    let d=op::Decision{id:10,team:6,fixed_base:9,home:pos(0.0,0.0),objective:pos(20.0,0.0),
        home_radius:4.0,objective_radius:3.0,corridor:6.0,step:4.0,local_radius:8.0,members:2,
        launch_deadline:60,raid_deadline:100,return_deadline:150,contact_timeout:20,min_interval:1,feedback_timeout:20};
    let g=op::Grant{task:10,team:6,members:2};
    let n=nav::Policy{task:10,team:6,max_attempts:3,max_backtrack:2.0};
    assert!(s.enable_operation_with_navigation(d,g,nav::Policy{task:99,..n}).is_err());
    assert!(s.operation().is_none());
    s.enable_operation_with_navigation(d,g,n).unwrap();
    let mut sink=Sink::default();
    let mut o=with_probe(5,200);o.production.resources.supply=4.0;
    s.step_with_combat(o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false),
        combat_frame(5,&[]),&mut sink).unwrap();
    s.step_with_combat(with_probe(6,200),pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,false,true,&[]),1.0,true,false,true),
        combat_frame(6,&[]),&mut sink).unwrap();
    s.step_with_combat(with_probe(7,200),pylon(7,1.0,true),
        with_second_gateway(gateway(7,1.0,true,true,false,&[40]),1.0,true,false,true),
        combat_frame(7,&[(40,pos(0.0,0.0))]),&mut sink).unwrap();
    let mut fo=combat_frame(8,&[(40,pos(0.0,0.0)),(41,pos(0.0,0.0))]);
    fo.sites=vec![pos(0.0,3.0),pos(3.0,3.0)];
    let r=s.step_with_combat(with_probe(8,200),pylon(8,1.0,true),
        with_second_gateway(gateway(8,1.0,true,true,false,&[40,41]),1.0,true,true,false),fo,&mut sink).unwrap();
    assert_eq!(r.combat_assignments,vec![40,41]);
    let calls:Vec<_>=r.calls.iter().filter(|c|matches!(c.command,s::Command::RaidRecovery{..})).collect();
    assert_eq!(calls.len(),2);
    assert!(calls.iter().all(|c|c.witness.claim==Some(10) && c.witness.granted && c.witness.hold.is_none()));
    assert_eq!(r.navigation.as_ref().unwrap().policy,n);
    let line=skylyn_sc2::trace::recovery_step_line(4,&r);
    assert!(line.contains("\"v\":6") && line.contains("\"trigger\":\"no_route\""));
    s.revoke(40);
    let mut fo=combat_frame(9,&[(40,pos(0.0,3.0)),(41,pos(0.0,3.0))]);
    fo.sites=vec![pos(0.0,0.0)];
    let r=s.step_with_combat(with_probe(9,200),pylon(9,1.0,true),
        with_second_gateway(gateway(9,1.0,true,true,false,&[40,41]),1.0,true,true,false),fo,&mut sink).unwrap();
    assert!(!r.calls.iter().any(|c|matches!(c.command,s::Command::RaidRecovery{actor:40,..}|s::Command::Raid{actor:40,..})));
}

#[test]
fn graph_session_rejects_stale_snapshot_and_coordinates_same_frame(){
    use skylyn_sc2::{operation as op,navigation as nav,local_graph as graph};
    let mut s=start(true,2);
    let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    let d=op::Decision{id:10,team:6,fixed_base:9,home:pos(0.0,0.0),objective:pos(20.0,0.0),
        home_radius:4.0,objective_radius:3.0,corridor:6.0,step:4.0,local_radius:8.0,members:2,
        launch_deadline:60,raid_deadline:100,return_deadline:150,contact_timeout:20,min_interval:1,feedback_timeout:20};
    let g=op::Grant{task:10,team:6,members:2};
    let n=nav::Policy{task:10,team:6,max_attempts:3,max_backtrack:2.0};
    let gp=graph::Policy{task:10,team:6,separation:2.0};
    assert!(s.enable_operation_with_graph(d,g,n,graph::Policy{team:7,..gp}).is_err());
    assert!(s.operation().is_none());
    s.enable_operation_with_graph(d,g,n,gp).unwrap();
    let mut sink=Sink::default();
    let mut o=with_probe(5,200);o.production.resources.supply=4.0;
    s.step_with_graph(o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false),
        combat_frame(5,&[]),graph::Snapshot{frame:5,tiles:BTreeSet::new()},&mut sink).unwrap();
    s.step_with_graph(with_probe(6,200),pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,false,true,&[]),1.0,true,false,true),
        combat_frame(6,&[]),graph::Snapshot{frame:6,tiles:BTreeSet::new()},&mut sink).unwrap();
    s.step_with_graph(with_probe(7,200),pylon(7,1.0,true),
        with_second_gateway(gateway(7,1.0,true,true,false,&[40]),1.0,true,false,true),
        combat_frame(7,&[(40,pos(2.0,2.0))]),graph::Snapshot{frame:7,tiles:BTreeSet::new()},&mut sink).unwrap();
    let mut fo=combat_frame(8,&[(40,pos(2.0,2.0)),(41,pos(2.0,2.0))]);fo.sites=vec![pos(5.0,2.0)];
    let tiles:BTreeSet<_>=(1..=5).flat_map(|x|(1..=3).map(move |y|(x,y))).collect();
    let mo=with_second_gateway(gateway(8,1.0,true,true,false,&[40,41]),1.0,true,true,false);
    let before=sink.commands.len();
    let err=s.step_with_graph(with_probe(8,200),pylon(8,1.0,true),mo.clone(),fo.clone(),
        graph::Snapshot{frame:7,tiles:tiles.clone()},&mut sink);
    assert!(matches!(err,Err(s::Error::InconsistentObservation)));
    assert_eq!(sink.commands.len(),before);
    let r=s.step_with_graph(with_probe(8,200),pylon(8,1.0,true),mo,fo,
        graph::Snapshot{frame:8,tiles},&mut sink).unwrap();
    assert_eq!(r.combat_assignments,vec![40,41]);
    let calls:Vec<_>=r.calls.iter().filter(|c|matches!(c.command,s::Command::Raid{..})).collect();
    assert_eq!(calls.len(),1);
    assert!(matches!(calls[0].command,s::Command::Raid{actor:41,..}));
    assert_eq!(r.combat_blocks.get(&40),Some(&f::Block::PeerConflict));
    let audit=r.graph.as_ref().unwrap();
    assert_eq!(audit.tick,4);
    assert_eq!(audit.closing.len(),1);
    assert!(skylyn_sc2::trace::graph_step_line(4,&r).contains("\"v\":7"));
}

fn portfolio_entry(id:u64,priority:u16,members:u32,objective:e::Pos)->skylyn_sc2::portfolio::Entry{
    use skylyn_sc2::{portfolio as pf,operation as op,navigation as nav,local_graph as graph};
    pf::Entry{priority,decision:op::Decision{id,team:6,fixed_base:9,home:pos(0.0,0.0),objective,
        home_radius:4.0,objective_radius:3.0,corridor:6.0,step:4.0,local_radius:8.0,members,
        launch_deadline:60,raid_deadline:100,return_deadline:150,contact_timeout:20,min_interval:1,feedback_timeout:20},
        grant:op::Grant{task:id,team:6,members},
        navigation:nav::Policy{task:id,team:6,max_attempts:3,max_backtrack:2.0},
        graph:graph::Policy{task:id,team:6,separation:2.0}}
}
#[derive(Default)]
struct ScopedSink{plain:Sink,scoped:Vec<(u64,s::Command)>}
impl s::CommandSink for ScopedSink{
    fn invoke(&mut self,c:s::Command)->bool{s::CommandSink::invoke(&mut self.plain,c)}
    fn invoke_task(&mut self,task:u64,c:s::Command)->bool{self.scoped.push((task,c));true}
}
fn portfolio_graphs(frame:u64,ids:&[u64],actors:bool)->BTreeMap<u64,skylyn_sc2::local_graph::Snapshot>{
    let tiles:BTreeSet<_>=if actors{(0..=6).flat_map(|x|(0..=6).map(move |y|(x,y))).collect()}
        else{BTreeSet::new()};
    ids.iter().map(|&id|(id,skylyn_sc2::local_graph::Snapshot{frame,tiles:tiles.clone()})).collect()
}
fn portfolio_session(entries:Vec<skylyn_sc2::portfolio::Entry>)->s::Session{
    let mut s=start(true,2);let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    s.enable_portfolio(entries).unwrap();s
}
fn portfolio_train(s:&mut s::Session,ids:&[u64],sink:&mut impl s::CommandSink)->[s::StepReport;2]{
    let mut o=with_probe(5,200);o.production.resources.supply=4.0;
    let first=s.step_with_portfolio(o,pylon(5,1.0,true),
        with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false),
        combat_frame(5,&[]),portfolio_graphs(5,ids,false),sink).unwrap();
    let second=s.step_with_portfolio(with_probe(6,200),pylon(6,1.0,true),
        with_second_gateway(gateway(6,1.0,true,false,true,&[]),1.0,true,false,true),
        combat_frame(6,&[]),portfolio_graphs(6,ids,false),sink).unwrap();
    [first,second]
}
fn portfolio_frame(s:&mut s::Session,frame:u64,tags:&[u64],ids:&[u64],idle:bool,sink:&mut impl s::CommandSink)->s::StepReport{
    let a:Vec<_>=tags.iter().map(|&t|(t,pos(2.0,2.0))).collect();
    let mut fo=combat_frame(frame,&a);
    fo.sites=vec![pos(5.0,2.0),pos(2.0,5.0)];
    if !idle{for a in fo.actors.values_mut(){a.move_available=None;}}
    s.step_with_portfolio(with_probe(frame,200),pylon(frame,1.0,true),
        with_second_gateway(gateway(frame,1.0,true,true,false,tags),1.0,true,tags.len()>1,tags.len()<2),
        fo,portfolio_graphs(frame,ids,!tags.is_empty()),sink).unwrap()
}

#[test]
fn portfolio_preflight_atomic_and_old_modes_mutually_exclusive(){
    let mut s=start(true,2);
    let a=portfolio_entry(10,1,1,pos(20.0,0.0));
    let b=portfolio_entry(11,2,1,pos(0.0,20.0));
    assert!(s.enable_portfolio(vec![a,a]).is_err());assert!(s.portfolio().is_none());
    let mut bad=b;bad.graph.team=99;
    assert!(s.enable_portfolio(vec![a,bad]).is_err());assert!(s.portfolio().is_none());
    let collision=portfolio_entry(5,2,1,pos(0.0,20.0));
    assert!(s.enable_portfolio(vec![a,collision]).is_err());
    s.enable_portfolio(vec![b,a]).unwrap();
    assert!(s.enable_operation(a.decision,a.grant).is_err());
    assert!(s.enable_portfolio(vec![a,b]).is_err());
}
#[test]
fn portfolio_two_concurrent_groups_and_never_reuse_cancelled_member(){
    let entries=vec![portfolio_entry(11,2,1,pos(0.0,20.0)),
        portfolio_entry(10,1,1,pos(20.0,0.0)),portfolio_entry(12,3,1,pos(20.0,4.0))];
    let ids=[10,11,12];
    let mut s=portfolio_session(entries);let mut sink=ScopedSink::default();portfolio_train(&mut s,&ids,&mut sink);
    let r=portfolio_frame(&mut s,7,&[40],&ids,false,&mut sink);
    assert!(r.combat_assignments.is_empty());
    let r=portfolio_frame(&mut s,8,&[40,41],&ids,true,&mut sink);
    let audit=r.portfolio.as_ref().unwrap();
    assert_eq!(audit.claims_before_dispatch,BTreeMap::from([(40,10),(41,11)]));
    assert_eq!(audit.claims_after,audit.claims_before_dispatch);
    assert_eq!(audit.allocations[2].result,skylyn_sc2::portfolio::Allocation::Insufficient);
    assert_eq!(sink.scoped.iter().map(|(t,_)|*t).collect::<Vec<_>>(),vec![10,11]);
    assert!(r.calls.iter().filter(|c|matches!(c.command,s::Command::Raid{..}|s::Command::RaidRecovery{..}))
        .all(|c|c.witness.claim==Some(c.task)&&c.witness.granted&&!c.witness.retired));
    assert!(skylyn_sc2::trace::portfolio_step_line(4,&r).unwrap().starts_with("SKYLYN_PORTFOLIO "));
    assert!(s.cancel_portfolio_task(10));assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert!(!s.cancel_portfolio_task(10));assert!(!s.request_portfolio_return(10));
    s.revoke(41);
    let before=sink.scoped.len();
    let r=portfolio_frame(&mut s,9,&[40,41],&ids,true,&mut sink);
    assert_eq!(sink.scoped.len(),before);
    assert!(r.combat_assignments.is_empty());
    assert_eq!(s.portfolio().unwrap().consumed(),&BTreeMap::from([(40,10),(41,11)]));
    assert_eq!(s.activity(41),None);
}
#[test]
fn portfolio_shortage_blocks_lower_priority_until_high_deadline(){
    use skylyn_sc2::{portfolio::Allocation,operation::Phase};
    let mut high=portfolio_entry(10,1,2,pos(20.0,0.0));high.decision.launch_deadline=8;
    let ids=[10,11];
    let mut s=portfolio_session(vec![high,portfolio_entry(11,2,1,pos(0.0,20.0))]);
    let mut sink=ScopedSink::default();portfolio_train(&mut s,&ids,&mut sink);
    let r=portfolio_frame(&mut s,7,&[40],&ids,true,&mut sink);
    let a=r.portfolio.unwrap();assert!(a.claims_after.is_empty());
    assert_eq!(a.allocations[0].result,Allocation::Insufficient);
    assert_eq!(a.allocations[1].result,Allocation::HigherPriority);
    let r=portfolio_frame(&mut s,8,&[40,41],&ids,true,&mut sink);
    let a=r.portfolio.unwrap();
    assert_eq!(a.tasks[0].operation.phase,Phase::Paused);
    assert_eq!(a.claims_after,BTreeMap::from([(40,11)]));
    assert!(!a.consumed_after.contains_key(&41));
}
#[test]
fn portfolio_graph_set_rejection_preserves_frame_and_commands(){
    let ids=[10,11];let mut s=portfolio_session(vec![portfolio_entry(10,1,1,pos(20.0,0.0)),portfolio_entry(11,2,1,pos(0.0,20.0))]);
    let mut sink=ScopedSink::default();
    let mut o=with_probe(5,200);o.production.resources.supply=4.0;
    let mo=with_second_gateway(gateway(5,1.0,true,true,false,&[]),1.0,true,true,false);
    let mut bad=portfolio_graphs(5,&ids,false);bad.get_mut(&11).unwrap().frame=4;
    assert!(matches!(s.step_with_portfolio(o.clone(),pylon(5,1.0,true),mo.clone(),
        combat_frame(5,&[]),bad,&mut sink),Err(s::Error::InconsistentObservation)));
    assert!(matches!(s.step_with_combat(o.clone(),pylon(5,1.0,true),mo.clone(),
        combat_frame(5,&[]),&mut sink),Err(s::Error::InconsistentObservation)));
    assert!(sink.plain.commands.is_empty()&&sink.scoped.is_empty());
    let r=s.step_with_portfolio(o,pylon(5,1.0,true),mo,combat_frame(5,&[]),
        portfolio_graphs(5,&ids,false),&mut sink).unwrap();
    assert!(r.portfolio.unwrap().tasks.iter().all(|t|t.graph.tick==1));
}
#[test]
fn portfolio_legacy_sink_never_executes_task_scoped_command(){
    let ids=[10,11];let mut s=portfolio_session(vec![portfolio_entry(10,1,1,pos(20.0,0.0)),portfolio_entry(11,2,1,pos(0.0,20.0))]);
    let mut sink=Sink::default();portfolio_train(&mut s,&ids,&mut sink);
    let r=portfolio_frame(&mut s,7,&[40],&ids,true,&mut sink);
    assert!(!sink.commands.iter().any(|c|matches!(c,s::Command::Raid{..}|s::Command::RaidRecovery{..})));
    assert!(r.calls.iter().any(|c|matches!(c.command,s::Command::Raid{..})&&!c.sdk_returned));
    let a=r.portfolio.unwrap();assert!(a.claims_after.is_empty());
    assert_eq!(a.consumed_after,BTreeMap::from([(40,10)]));
}

#[test]
fn portfolio_trace_export(){
    // CI sends actual Rust-emitted allocation records to the independent
    // Python replay. These are still fixture observations, not SC2 telemetry.
    let ids=[10,11,12];
    let mut s=portfolio_session(vec![portfolio_entry(10,1,1,pos(20.0,0.0)),
        portfolio_entry(11,2,1,pos(0.0,20.0)),portfolio_entry(12,3,1,pos(20.0,4.0))]);
    let mut sink=ScopedSink::default();
    let [r1,r2]=portfolio_train(&mut s,&ids,&mut sink);
    let r3=portfolio_frame(&mut s,7,&[40],&ids,false,&mut sink);
    let r4=portfolio_frame(&mut s,8,&[40,41],&ids,true,&mut sink);
    let r5=portfolio_frame(&mut s,9,&[40,41],&ids,true,&mut sink);
    assert!(s.cancel_portfolio_task(10));s.revoke(41);
    let r6=portfolio_frame(&mut s,10,&[40,41],&ids,true,&mut sink);
    for (i,r) in [r1,r2,r3,r4,r5,r6].iter().enumerate(){
        println!("{}",skylyn_sc2::trace::portfolio_step_line(i as u64+1,r).unwrap());
    }
}

#[derive(Default)]
struct EpochSink{plain:Sink,scoped:Vec<(skylyn_sc2::handoff::Permit,s::Command)>}
impl s::CommandSink for EpochSink{
    fn invoke(&mut self,c:s::Command)->bool{s::CommandSink::invoke(&mut self.plain,c)}
    fn invoke_epoch(&mut self,permit:skylyn_sc2::handoff::Permit,c:s::Command)->bool{
        self.scoped.push((permit,c));true
    }
}
fn handoff_session(target_count:u32)->s::Session{
    let mut s=start(true,2);let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    s.enable_portfolio_with_handoff(vec![portfolio_entry(10,1,1,pos(20.0,0.0)),
        portfolio_entry(11,2,target_count,pos(0.0,20.0))]).unwrap();s
}
fn transfer_grant()->skylyn_sc2::handoff::Grant{
    skylyn_sc2::handoff::Grant{id:90,actor:40,from:10,to:11,expected_epoch:1,expires:30}
}
fn handoff_frame(s:&mut s::Session,frame:u64,actors:&[(u64,e::Pos)],order:f::Order,sink:&mut impl s::CommandSink)->s::StepReport{
    let tags:Vec<_>=actors.iter().map(|(t,_)|*t).collect();
    let mut fo=combat_frame(frame,actors);
    fo.sites=vec![pos(5.0,2.0),pos(2.0,2.0),pos(2.0,5.0)];
    if let Some(a)=fo.actors.get_mut(&40){a.order=order;}
    s.step_with_portfolio(with_probe(frame,200),pylon(frame,1.0,true),
        with_second_gateway(gateway(frame,1.0,true,true,false,&tags),1.0,true,tags.len()>1,tags.len()<2),
        fo,portfolio_graphs(frame,&[10,11],!actors.is_empty()),sink).unwrap()
}
fn finish_source(s:&mut s::Session,sink:&mut EpochSink)->Vec<s::StepReport>{
    use skylyn_sc2::operation::Phase;
    let [a,b]=portfolio_train(s,&[10,11],sink);
    let c=handoff_frame(s,7,&[(40,pos(2.0,2.0))],f::Order::Idle,sink);
    assert_eq!(sink.scoped.len(),1);
    assert!(matches!(sink.scoped[0].1,s::Command::Raid{actor:40,action:f::Action::Move{point,..},..} if point==pos(5.0,2.0)));
    assert!(s.request_portfolio_return(10));
    let d=handoff_frame(s,8,&[(40,pos(5.0,2.0))],f::Order::Idle,sink);
    assert!(matches!(sink.scoped.last().unwrap().1,s::Command::Raid{actor:40,phase:Phase::Returning,action:f::Action::Move{point,..}} if point==pos(2.0,2.0)));
    let e=handoff_frame(s,9,&[(40,pos(2.0,2.0))],f::Order::Idle,sink);
    assert_eq!(s.portfolio().unwrap().operation(10).unwrap().phase(),Phase::Finished);
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    vec![a,b,c,d,e]
}
#[test]
fn handoff_trace_export(){
    use skylyn_sc2::handoff::{Lease,Permit,Status};
    let mut s=handoff_session(1);let mut sink=EpochSink::default();
    let mut reports=finish_source(&mut s,&mut sink);
    let old=sink.scoped[0].0;
    assert_eq!(s.request_handoff(transfer_grant()),Ok(()));
    assert!(s.request_handoff(transfer_grant()).is_err());
    reports.push(handoff_frame(&mut s,10,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().quiet.unwrap().count,1);
    reports.push(handoff_frame(&mut s,11,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink));
    assert_eq!(s.activity(40),Some(s::Activity::Task(11)));
    assert_eq!(s.portfolio().unwrap().consumed().get(&40),Some(&10));
    assert_eq!(s.portfolio().unwrap().lease(40),Some(Lease{task:11,epoch:2}));
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().status,Status::Consumed);
    let current=sink.scoped.last().unwrap().0;
    assert_eq!(current,Permit{actor:40,task:11,epoch:2,frame:11});
    assert!(s.permit_is_current(current));
    assert!(!s.permit_is_current(Permit{frame:11,..old}));
    assert!(!s.permit_is_current(Permit{epoch:1,..current}));
    assert!(!s.permit_is_current(Permit{frame:10,..current}));
    assert!(skylyn_sc2::trace::portfolio_step_line(7,reports.last().unwrap()).is_none());
    for (i,r) in reports.iter().enumerate(){
        println!("{}",skylyn_sc2::trace::handoff_step_line(i as u64+1,r).unwrap());
    }
}
#[test]
fn handoff_rejects_unsettled_and_legacy_mode(){
    use skylyn_sc2::handoff::Reject;
    let mut legacy=portfolio_session(vec![portfolio_entry(10,1,1,pos(20.0,0.0)),portfolio_entry(11,2,1,pos(0.0,20.0))]);
    assert_eq!(legacy.request_handoff(transfer_grant()),Err(Reject::Disabled));
    let mut s=handoff_session(1);let mut sink=EpochSink::default();
    portfolio_train(&mut s,&[10,11],&mut sink);
    handoff_frame(&mut s,7,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert!(s.request_portfolio_return(10));
    // Returned Move did not visibly reach its endpoint. Being at home and
    // Idle can finish the old return, but cannot justify a new tenure.
    handoff_frame(&mut s,8,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert_eq!(s.portfolio().unwrap().operation(10).unwrap().phase(),skylyn_sc2::operation::Phase::Finished);
    assert_eq!(s.request_handoff(transfer_grant()),Err(Reject::SourceNotSettled));
}
#[test]
fn handoff_foreign_order_resets_quiet_and_revoke_is_final(){
    use skylyn_sc2::handoff::Status;
    let mut s=handoff_session(1);let mut sink=EpochSink::default();finish_source(&mut s,&mut sink);
    s.request_handoff(transfer_grant()).unwrap();
    handoff_frame(&mut s,10,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    handoff_frame(&mut s,11,&[(40,pos(2.0,2.0))],f::Order::Other,&mut sink);
    assert!(s.portfolio().unwrap().handoff_record(90).unwrap().quiet.is_none());
    handoff_frame(&mut s,12,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    s.revoke(40);
    handoff_frame(&mut s,13,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert_eq!(s.activity(40),None);
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().status,Status::Invalidated);
    assert_eq!(s.portfolio().unwrap().lease(40).unwrap().epoch,1);
}
#[test]
fn handoff_whole_group_not_partial_and_fresh_actor_epoch_one(){
    use skylyn_sc2::handoff::{Lease,Status};
    let mut s=handoff_session(2);let mut sink=EpochSink::default();finish_source(&mut s,&mut sink);
    s.request_handoff(transfer_grant()).unwrap();
    handoff_frame(&mut s,10,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    let r=handoff_frame(&mut s,11,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert!(r.combat_assignments.is_empty());
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().status,Status::Pending);
    assert_eq!(s.portfolio().unwrap().lease(40).unwrap().epoch,1);
    let r=handoff_frame(&mut s,12,&[(40,pos(2.0,2.0)),(41,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert_eq!(r.combat_assignments,vec![40,41]);
    assert_eq!(s.portfolio().unwrap().lease(40),Some(Lease{task:11,epoch:2}));
    assert_eq!(s.portfolio().unwrap().lease(41),Some(Lease{task:11,epoch:1}));
}
#[test]
fn handoff_old_task_only_sink_fails_closed(){
    let mut s=handoff_session(1);let mut sink=ScopedSink::default();
    portfolio_train(&mut s,&[10,11],&mut sink);
    let r=handoff_frame(&mut s,7,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert!(sink.scoped.is_empty());
    assert!(r.calls.iter().any(|c|matches!(c.command,s::Command::Raid{..})
        && c.witness.task_epoch==Some(1) && !c.sdk_returned));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
}
#[test]
fn handoff_rejected_frame_not_a_quiet_sample(){
    let mut s=handoff_session(1);let mut sink=EpochSink::default();finish_source(&mut s,&mut sink);
    s.request_handoff(transfer_grant()).unwrap();
    let mut bad=portfolio_graphs(10,&[10,11],true);bad.get_mut(&11).unwrap().frame=9;
    let mo=with_second_gateway(gateway(10,1.0,true,true,false,&[40]),1.0,true,false,true);
    assert!(matches!(s.step_with_portfolio(with_probe(10,200),pylon(10,1.0,true),mo,
        combat_frame(10,&[(40,pos(2.0,2.0))]),bad,&mut sink),Err(s::Error::InconsistentObservation)));
    assert!(s.portfolio().unwrap().handoff_record(90).unwrap().quiet.is_none());
    let r=handoff_frame(&mut s,10,&[(40,pos(2.0,2.0))],f::Order::Idle,&mut sink);
    assert!(r.combat_assignments.is_empty());
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().quiet.unwrap().count,1);
}

fn fleet_grants()->Vec<skylyn_sc2::fleet::TeamGrant>{
    use skylyn_sc2::fleet::TeamGrant;
    vec![TeamGrant{id:80,parent:6,priority:2,max_members:1},TeamGrant{id:70,parent:6,priority:1,max_members:1}]
}
fn fleet_entry(id:u64,team:u64,priority:u16)->skylyn_sc2::portfolio::Entry{
    let mut e=portfolio_entry(id,priority,1,pos(20.0,0.0));
    e.decision.team=team;e.grant.team=team;e.graph.team=team;e.navigation.team=team;e
}
fn fleet_session(entries:Vec<skylyn_sc2::portfolio::Entry>)->s::Session{
    let mut s=start(true,2);let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    s.enable_fleet(fleet_grants(),entries,2.0).unwrap();s
}
#[derive(Default)]
struct FleetSink{plain:Sink,scoped:Vec<(skylyn_sc2::fleet::Permit,s::Command)>}
impl s::CommandSink for FleetSink{
    fn invoke(&mut self,c:s::Command)->bool{s::CommandSink::invoke(&mut self.plain,c)}
    fn invoke_fleet(&mut self,p:skylyn_sc2::fleet::Permit,c:s::Command)->bool{self.scoped.push((p,c));true}
}
fn fleet_frame(s:&mut s::Session,frame:u64,ids:&[u64],actors:&[(u64,e::Pos)],sites:Vec<e::Pos>,
    blocked:Option<u64>,sink:&mut impl s::CommandSink)->s::StepReport{
    let tags:Vec<_>=actors.iter().map(|(tag,_)|*tag).collect();
    let mut fo=combat_frame(frame,actors);fo.sites=sites;
    if let Some(tag)=blocked{fo.actors.get_mut(&tag).unwrap().move_available=None;}
    s.step_with_portfolio(with_probe(frame,200),pylon(frame,1.0,true),
        with_second_gateway(gateway(frame,1.0,true,true,false,&tags),1.0,true,tags.len()>1,tags.len()<2),
        fo,portfolio_graphs(frame,ids,!actors.is_empty()),sink).unwrap()
}
#[test]
fn fleet_trace_export(){
    let ids=[10,11];let mut s=fleet_session(vec![fleet_entry(10,70,1),fleet_entry(11,80,2)]);
    let mut sink=FleetSink::default();let [a,b]=portfolio_train(&mut s,&ids,&mut sink);
    let c=fleet_frame(&mut s,7,&ids,&[(40,pos(2.0,2.0))],vec![pos(5.0,2.0)],Some(40),&mut sink);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    let d=fleet_frame(&mut s,8,&ids,&[(40,pos(2.0,2.0)),(41,pos(2.0,2.0))],
        vec![pos(5.0,2.0),pos(4.0,4.0)],None,&mut sink);
    assert_eq!(d.combat_assignments,vec![40,41]);
    assert_eq!(sink.scoped.len(),2);
    assert!(matches!(sink.scoped[0].1,s::Command::Raid{actor:40,action:f::Action::Move{point,..},..} if point==pos(5.0,2.0)));
    assert!(matches!(sink.scoped[1].1,s::Command::Raid{actor:41,action:f::Action::Move{point,..},..} if point==pos(4.0,4.0)));
    assert_eq!(sink.scoped.iter().map(|(p,_)|p.team).collect::<Vec<_>>(),vec![70,80]);
    let permit=sink.scoped[1].0;
    assert!(s.fleet_permit_is_current(permit));
    assert!(!s.fleet_permit_is_current(skylyn_sc2::fleet::Permit{team:70,..permit}));
    assert!(!s.permit_is_current(permit.task));
    let audit=d.portfolio.as_ref().unwrap().fleet.as_ref().unwrap();
    assert_eq!(audit.members_after,BTreeMap::from([(40,70),(41,80)]));
    assert_eq!(audit.board.closing.len(),2);
    assert!(skylyn_sc2::trace::handoff_step_line(4,&d).is_none());
    for (i,r) in [a,b,c,d].iter().enumerate(){
        println!("{}",skylyn_sc2::trace::fleet_step_line(i as u64+1,r).unwrap());
    }
}
#[test]
fn fleet_shared_endpoint_rejects_later_team(){
    let ids=[10,11];let mut s=fleet_session(vec![fleet_entry(10,70,1),fleet_entry(11,80,2)]);
    let mut sink=FleetSink::default();portfolio_train(&mut s,&ids,&mut sink);
    fleet_frame(&mut s,7,&ids,&[(40,pos(2.0,2.0))],vec![pos(5.0,2.0)],Some(40),&mut sink);
    let r=fleet_frame(&mut s,8,&ids,&[(40,pos(2.0,2.0)),(41,pos(2.0,2.0))],vec![pos(5.0,2.0)],None,&mut sink);
    assert_eq!(sink.scoped.len(),1);
    assert_eq!(r.combat_blocks.get(&41),Some(&f::Block::PeerConflict));
    assert_eq!(r.portfolio.unwrap().fleet.unwrap().board.closing.len(),1);
}
#[test]
fn fleet_waiting_team_does_not_block_another_team(){
    let ids=[10,11];let mut s=fleet_session(vec![fleet_entry(10,70,1),fleet_entry(11,80,2)]);
    let mut sink=FleetSink::default();portfolio_train(&mut s,&ids,&mut sink);
    fleet_frame(&mut s,7,&ids,&[(40,pos(2.0,2.0))],vec![pos(5.0,2.0)],Some(40),&mut sink);
    let r=fleet_frame(&mut s,8,&ids,&[(40,pos(2.0,2.0)),(41,pos(2.0,2.0))],vec![pos(5.0,2.0)],Some(40),&mut sink);
    let a=r.portfolio.unwrap();
    assert_eq!(a.allocations[0].result,skylyn_sc2::portfolio::Allocation::Insufficient);
    assert_eq!(a.allocations[1].result,skylyn_sc2::portfolio::Allocation::Assigned);
    assert_eq!(a.claims_after,BTreeMap::from([(41,11)]));
    assert_eq!(sink.scoped[0].0.team,80);
}
#[test]
fn fleet_install_rejects_quota_and_identity_collisions_atomically(){
    let mut s=start(true,2);
    let entries=vec![fleet_entry(10,70,1),fleet_entry(11,80,2)];
    let mut bad=fleet_grants();bad[0].max_members=2;
    assert!(s.enable_fleet(bad,entries.clone(),2.0).is_err());
    let mut bad=fleet_grants();bad[0].id=5;
    assert!(s.enable_fleet(bad,vec![fleet_entry(10,70,1),fleet_entry(11,5,2)],2.0).is_err());
    assert!(s.enable_fleet(fleet_grants(),vec![fleet_entry(80,70,1),fleet_entry(11,80,2)],2.0).is_err());
    assert!(s.enable_fleet(fleet_grants(),entries.clone(),f32::NAN).is_err());assert!(s.portfolio().is_none());
    s.enable_fleet(fleet_grants(),entries,2.0).unwrap();
}
#[test]
fn fleet_cross_team_handoff_is_rejected_even_after_source_return(){
    let ids=[10,11];let mut s=fleet_session(vec![fleet_entry(10,70,1),fleet_entry(11,80,2)]);
    let mut sink=FleetSink::default();portfolio_train(&mut s,&ids,&mut sink);
    let sites=vec![pos(5.0,2.0),pos(2.0,2.0)];
    fleet_frame(&mut s,7,&ids,&[(40,pos(2.0,2.0))],sites.clone(),None,&mut sink);
    assert!(s.request_portfolio_return(10));
    fleet_frame(&mut s,8,&ids,&[(40,pos(5.0,2.0))],sites.clone(),None,&mut sink);
    fleet_frame(&mut s,9,&ids,&[(40,pos(2.0,2.0))],sites,None,&mut sink);
    assert_eq!(s.portfolio().unwrap().operation(10).unwrap().phase(),skylyn_sc2::operation::Phase::Finished);
    assert_eq!(s.request_handoff(transfer_grant()),Err(skylyn_sc2::handoff::Reject::Unauthorized));
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
}
#[test]
fn fleet_same_team_handoff_keeps_membership_and_epoch(){
    let ids=[10,11,12];let mut s=fleet_session(vec![fleet_entry(10,70,1),fleet_entry(11,80,3),fleet_entry(12,70,2)]);
    let mut sink=FleetSink::default();portfolio_train(&mut s,&ids,&mut sink);
    let sites=vec![pos(5.0,2.0),pos(2.0,2.0)];
    fleet_frame(&mut s,7,&ids,&[(40,pos(2.0,2.0))],sites.clone(),None,&mut sink);
    assert!(s.request_portfolio_return(10));
    fleet_frame(&mut s,8,&ids,&[(40,pos(5.0,2.0))],sites.clone(),None,&mut sink);
    fleet_frame(&mut s,9,&ids,&[(40,pos(2.0,2.0))],sites.clone(),None,&mut sink);
    let mut grant=transfer_grant();grant.to=12;s.request_handoff(grant).unwrap();
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],sites.clone(),None,&mut sink);
    let r=fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],sites,None,&mut sink);
    assert_eq!(s.activity(40),Some(s::Activity::Task(12)));
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert_eq!(s.portfolio().unwrap().lease(40).unwrap().epoch,2);
    assert!(r.portfolio.unwrap().fleet.unwrap().enrollments.is_empty());
}
#[test]
fn fleet_old_epoch_sink_fails_closed(){
    let ids=[10,11];let mut s=fleet_session(vec![fleet_entry(10,70,1),fleet_entry(11,80,2)]);
    let mut sink=EpochSink::default();portfolio_train(&mut s,&ids,&mut sink);
    let r=fleet_frame(&mut s,7,&ids,&[(40,pos(2.0,2.0))],vec![pos(5.0,2.0)],None,&mut sink);
    assert!(sink.scoped.is_empty());
    assert!(r.calls.iter().any(|c|matches!(c.command,s::Command::Raid{..})&&c.witness.fleet_team==Some(70)&&!c.sdk_returned));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
}

fn adaptive_session(extra_donor:bool)->s::Session{
    let mut s=start(true,2);let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    let mut entries=vec![fleet_entry(10,70,1),fleet_entry(11,80,2)];
    if extra_donor{entries.push(fleet_entry(12,70,3));}
    s.enable_adaptive_fleet(fleet_grants(),entries,2.0).unwrap();s
}
fn adaptive_sites()->Vec<e::Pos>{vec![pos(5.0,2.0),pos(2.0,2.0)]}
fn adaptive_finish_source(s:&mut s::Session,ids:&[u64],sink:&mut FleetSink)->Vec<s::StepReport>{
    let [a,b]=portfolio_train(s,ids,sink);
    let c=fleet_frame(s,7,ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,sink);
    assert_eq!(sink.scoped.len(),1);
    assert!(s.request_portfolio_return(10));
    let d=fleet_frame(s,8,ids,&[(40,pos(5.0,2.0))],adaptive_sites(),None,sink);
    assert!(matches!(sink.scoped.last().unwrap().1,s::Command::Raid{actor:40,phase:skylyn_sc2::operation::Phase::Returning,action:f::Action::Move{point,..}} if point==pos(2.0,2.0)));
    let e=fleet_frame(s,9,ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,sink);
    assert_eq!(s.portfolio().unwrap().operation(10).unwrap().phase(),skylyn_sc2::operation::Phase::Finished);
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    vec![a,b,c,d,e]
}
#[test]
fn adaptive_trace_export(){
    use skylyn_sc2::{fleet as fl,handoff as h};
    let ids=[10,11];let mut s=adaptive_session(false);
    let mut sink=FleetSink::default();let mut reports=adaptive_finish_source(&mut s,&ids,&mut sink);
    let old=sink.scoped[0].0;
    assert_eq!(s.request_handoff(transfer_grant()),Err(h::Reject::Unauthorized));
    s.request_fleet_transfer(transfer_grant()).unwrap();
    assert_eq!(s.portfolio().unwrap().team_quota(70),Some(1));
    reports.push(fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert!(reports.last().unwrap().portfolio.as_ref().unwrap().fleet.as_ref().unwrap()
        .rebalance.as_ref().unwrap().transfers.is_empty());
    reports.push(fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    let p=s.portfolio().unwrap();
    assert_eq!(p.team_of(40),Some(80));
    assert_eq!(p.team_quota(70),Some(0));assert_eq!(p.team_quota(80),Some(2));
    assert_eq!(p.lease(40),Some(h::Lease{task:11,epoch:2}));
    assert_eq!(p.consumed().get(&40),Some(&10));
    assert_eq!(p.handoff_record(90).unwrap().status,h::Status::Consumed);
    assert_eq!(p.operation(10).unwrap().members()[&40].status,f::MemberStatus::Released);
    let current=sink.scoped.last().unwrap().0;
    assert_eq!(current,fl::Permit{team:80,task:h::Permit{actor:40,task:11,epoch:2,frame:11}});
    assert!(s.fleet_permit_is_current(current));
    assert!(!s.fleet_permit_is_current(fl::Permit{team:70,..current}));
    assert!(!s.fleet_permit_is_current(fl::Permit{task:h::Permit{frame:11,..old.task},..old}));
    assert!(!s.fleet_permit_is_current(fl::Permit{task:h::Permit{epoch:1,..current.task},..current}));
    let r=reports.last().unwrap();
    let a=r.portfolio.as_ref().unwrap().fleet.as_ref().unwrap().rebalance.as_ref().unwrap();
    assert_eq!(a.transfers,vec![fl::Transfer{actor:40,from:70,to:80,grant:90}]);
    assert_eq!(a.quotas_before,BTreeMap::from([(70,1),(80,1)]));
    assert_eq!(a.quotas_after,BTreeMap::from([(70,0),(80,2)]));
    assert!(skylyn_sc2::trace::fleet_step_line(7,r).is_none());
    assert!(skylyn_sc2::trace::handoff_step_line(7,r).is_none());
    // Membership and grant remain historical after the next observation.
    let next=fleet_frame(&mut s,12,&ids,&[(40,pos(5.0,2.0)),(41,pos(2.0,2.0))],adaptive_sites(),Some(41),&mut sink);
    assert_eq!(next.portfolio.as_ref().unwrap().fleet.as_ref().unwrap().members_after,BTreeMap::from([(40,80),(41,80)]));
    reports.push(next);
    for (i,r) in reports.iter().enumerate(){
        println!("{}",skylyn_sc2::trace::adaptive_step_line(i as u64+1,r).unwrap());
    }
}
#[test]
fn adaptive_donor_with_waiting_task_cannot_transfer(){
    use skylyn_sc2::handoff::Reject;
    let ids=[10,11,12];let mut s=adaptive_session(true);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);
    assert_eq!(s.request_fleet_transfer(transfer_grant()),Err(Reject::SourceNotSettled));
    assert!(s.cancel_portfolio_task(12));
    // External cancel is not yet reflected in the last accepted report.
    assert_eq!(s.request_fleet_transfer(transfer_grant()),Err(Reject::SourceNotSettled));
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert_eq!(s.request_fleet_transfer(transfer_grant()),Ok(()));
}
#[test]
fn fixed_fleet_cannot_request_adaptive_transfer(){
    use skylyn_sc2::handoff::Reject;
    let mut s=fleet_session(vec![fleet_entry(10,70,1),fleet_entry(11,80,2)]);
    let mut sink=FleetSink::default();adaptive_finish_source(&mut s,&[10,11],&mut sink);
    assert_eq!(s.request_fleet_transfer(transfer_grant()),Err(Reject::Disabled));
    assert_eq!(s.portfolio().unwrap().team_quota(70),None);
}
#[test]
fn adaptive_cancel_has_no_quota_side_effect(){
    use skylyn_sc2::handoff::Status;
    let ids=[10,11];let mut s=adaptive_session(false);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);s.request_fleet_transfer(transfer_grant()).unwrap();
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert!(s.cancel_handoff(90));
    let r=fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().status,Status::Cancelled);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert_eq!(s.portfolio().unwrap().lease(40).unwrap().epoch,1);
    let a=r.portfolio.unwrap().fleet.unwrap().rebalance.unwrap();
    assert_eq!(a.quotas_before,a.quotas_after);assert!(a.transfers.is_empty());
}
#[test]
fn adaptive_expires_without_membership_change(){
    use skylyn_sc2::handoff::Status;
    let ids=[10,11];let mut s=adaptive_session(false);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);
    let mut g=transfer_grant();g.expires=11;s.request_fleet_transfer(g).unwrap();
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    let r=fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().status,Status::Expired);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert!(r.portfolio.unwrap().fleet.unwrap().rebalance.unwrap().transfers.is_empty());
}
#[test]
fn adaptive_revoke_invalidates_pending_without_refilling_quota(){
    use skylyn_sc2::handoff::Status;
    let ids=[10,11];let mut s=adaptive_session(false);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);s.request_fleet_transfer(transfer_grant()).unwrap();
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    s.revoke(40);
    let r=fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().status,Status::Invalidated);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert_eq!(s.portfolio().unwrap().team_quota(70),Some(1));
    assert!(r.portfolio.unwrap().fleet.unwrap().rebalance.unwrap().transfers.is_empty());
}
#[test]
fn adaptive_no_call_does_not_undo_spent_transfer_or_fall_back(){
    use skylyn_sc2::handoff::Status;
    let ids=[10,11];let mut s=adaptive_session(false);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);s.request_fleet_transfer(transfer_grant()).unwrap();
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    let mut old=EpochSink::default();
    let r=fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut old);
    assert!(old.scoped.is_empty());
    assert!(r.calls.iter().any(|c|c.witness.fleet_team==Some(80)&&c.witness.task_epoch==Some(2)&&!c.sdk_returned));
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(80));
    assert_eq!(s.portfolio().unwrap().handoff_record(90).unwrap().status,Status::Consumed);
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
}
#[test]
fn adaptive_foreign_ability_resets_quiet_without_transferring(){
    let ids=[10,11];let mut s=adaptive_session(false);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);s.request_fleet_transfer(transfer_grant()).unwrap();
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),Some(40),&mut sink);
    assert!(s.portfolio().unwrap().handoff_record(90).unwrap().quiet.is_none());
    fleet_frame(&mut s,12,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    fleet_frame(&mut s,13,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(80));
}

fn advisory_session(extra_donor:bool,deadline:u64)->s::Session{
    let mut s=start(true,2);let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    let mut target=fleet_entry(11,80,2);target.decision.launch_deadline=deadline;
    let mut entries=vec![fleet_entry(10,70,1),target];
    if extra_donor{entries.push(fleet_entry(12,70,3));}
    s.enable_advisory_fleet(fleet_grants(),entries,2.0).unwrap();s
}
fn advisory_contacts(s:&mut s::Session,frame:u64,actors:&[(u64,e::Pos)],enemies:BTreeMap<u64,f::Enemy>,
    sink:&mut impl s::CommandSink)->s::StepReport{
    let tags:Vec<_>=actors.iter().map(|(tag,_)|*tag).collect();
    let mut fo=combat_frame(frame,actors);fo.sites=adaptive_sites();fo.enemies=enemies;
    s.step_with_portfolio(with_probe(frame,200),pylon(frame,1.0,true),
        with_second_gateway(gateway(frame,1.0,true,true,false,&tags),1.0,true,tags.len()>1,tags.len()<2),
        fo,portfolio_graphs(frame,&[10,11],!actors.is_empty()),sink).unwrap()
}
fn advisory_enemy(x:f32,y:f32)->f::Enemy{
    f::Enemy{pos:pos(x,y),visible:true,ground:true,targetable:true,hits:Some(45)}
}
#[test]
fn advisory_trace_export(){
    use skylyn_sc2::{advisory as ad,handoff as h};
    let ids=[10,11];let mut s=advisory_session(false,60);let mut sink=FleetSink::default();
    let mut reports=adaptive_finish_source(&mut s,&ids,&mut sink);
    assert!(reports[..reports.len()-1].iter().all(|r|r.advisory.as_ref().unwrap().hint.is_none()));
    let r=reports.last().unwrap();
    let a=r.advisory.as_ref().unwrap();
    assert_eq!(a.frame,9);assert_eq!(a.alternatives,1);
    assert_eq!(a.tasks[1].reason,ad::Reason::Candidate);
    let hint=a.hint.unwrap();
    assert_eq!(hint,ad::Hint{actor:40,from:10,to:11,from_team:70,to_team:80,
        expected_epoch:1,expires:17,min_new_samples:2});
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert!(s.portfolio().unwrap().handoff_record(90).is_none());
    // Independent external approval; the hint has no grant ID or submission method.
    s.request_fleet_transfer(h::Grant{id:90,actor:hint.actor,from:hint.from,to:hint.to,
        expected_epoch:hint.expected_epoch,expires:hint.expires}).unwrap();
    reports.push(fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    assert_eq!(reports.last().unwrap().advisory.as_ref().unwrap().tasks[1].reason,ad::Reason::TransferBusy);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    reports.push(fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(80));
    assert_eq!(s.portfolio().unwrap().lease(40),Some(h::Lease{task:11,epoch:2}));
    assert!(reports.last().unwrap().advisory.as_ref().unwrap().hint.is_none());
    assert!(reports.last().unwrap().calls.iter().any(|c|c.witness.fleet_team==Some(80)&&c.witness.task_epoch==Some(2)&&c.sdk_returned));
    for (i,r) in reports.iter().enumerate(){
        assert!(skylyn_sc2::trace::adaptive_step_line(i as u64+1,r).is_none());
        println!("{}",skylyn_sc2::trace::advisory_step_line(i as u64+1,r).unwrap());
    }
}
#[test]
fn advisory_does_not_mutate_without_explicit_grant(){
    let ids=[10,11];let mut s=advisory_session(false,60);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);
    let returned=sink.scoped.len();
    for frame in 10..=11{
        let r=fleet_frame(&mut s,frame,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
        assert!(r.advisory.unwrap().hint.is_some());
        assert!(s.portfolio().unwrap().handoff_record(90).is_none());
        assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
        assert_eq!(s.portfolio().unwrap().team_quota(70),Some(1));
        assert_eq!(s.portfolio().unwrap().lease(40).unwrap().epoch,1);
        assert_eq!(s.activity(40),Some(s::Activity::Guard));
    }
    assert_eq!(sink.scoped.len(),returned);
}
#[test]
fn advisory_home_contact_blocks_hint_and_filters_non_ground_nonvisible(){
    use skylyn_sc2::advisory::Reason;
    let ids=[10,11];let mut s=advisory_session(false,60);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);
    let r=advisory_contacts(&mut s,10,&[(40,pos(2.0,2.0))],
        BTreeMap::from([(200,advisory_enemy(1.0,1.0))]),&mut sink);
    let a=r.advisory.unwrap();assert_eq!(a.observed_contacts,1);assert_eq!(a.tasks[1].reason,Reason::HomeContact);
    assert!(a.hint.is_none());
    let r=advisory_contacts(&mut s,11,&[(40,pos(2.0,2.0))],
        BTreeMap::from([(200,f::Enemy{visible:false,..advisory_enemy(1.0,1.0)}),
            (201,f::Enemy{ground:false,..advisory_enemy(1.0,1.0)}),
            (202,f::Enemy{targetable:false,..advisory_enemy(1.0,1.0)})]),&mut sink);
    let a=r.advisory.unwrap();assert_eq!(a.observed_contacts,0);assert!(a.hint.is_some());
}
#[test]
fn advisory_overflow_abstention(){
    use skylyn_sc2::advisory::{Reason,MAX_CONTACTS};
    let ids=[10,11];let mut s=advisory_session(false,60);let mut sink=FleetSink::default();
    adaptive_finish_source(&mut s,&ids,&mut sink);
    let contacts=(200..200+MAX_CONTACTS as u64+1).map(|tag|(tag,advisory_enemy(100.0,100.0))).collect();
    let a=advisory_contacts(&mut s,10,&[(40,pos(2.0,2.0))],contacts,&mut sink).advisory.unwrap();
    assert_eq!(a.observed_contacts,MAX_CONTACTS as u64+1);assert_eq!(a.contacts.len(),MAX_CONTACTS);
    assert!(!a.contacts_complete);assert!(a.hint.is_none());assert_eq!(a.tasks[1].reason,Reason::ContactLimit);
}
#[test]
fn advisory_near_deadline_requires_two_future_observations(){
    let ids=[10,11];let mut s=advisory_session(false,11);let mut sink=FleetSink::default();
    let r=adaptive_finish_source(&mut s,&ids,&mut sink).pop().unwrap();
    let a=r.advisory.unwrap();assert_eq!(a.tasks[1].launch_slack,2);
    assert_eq!(a.tasks[1].reason,skylyn_sc2::advisory::Reason::Deadline);assert!(a.hint.is_none());
}
#[test]
fn advisory_donor_with_other_waiting_task_is_not_a_candidate(){
    let ids=[10,11,12];let mut s=advisory_session(true,60);let mut sink=FleetSink::default();
    let r=adaptive_finish_source(&mut s,&ids,&mut sink).pop().unwrap();
    let a=r.advisory.unwrap();
    assert_eq!(a.tasks[1].reason,skylyn_sc2::advisory::Reason::NoDonor);assert!(a.hint.is_none());
}
#[test]
fn advisory_old_hint_does_not_override_current_revoke(){
    let ids=[10,11];let mut s=advisory_session(false,60);let mut sink=FleetSink::default();
    let hint=adaptive_finish_source(&mut s,&ids,&mut sink).pop().unwrap().advisory.unwrap().hint.unwrap();
    s.revoke(40);
    let g=skylyn_sc2::handoff::Grant{id:90,actor:hint.actor,from:hint.from,to:hint.to,
        expected_epoch:hint.expected_epoch,expires:hint.expires};
    assert_eq!(s.request_fleet_transfer(g),Err(skylyn_sc2::handoff::Reject::Unauthorized));
    assert!(s.portfolio().unwrap().handoff_record(90).is_none());
}
#[test]
fn advisory_return_review_does_not_change_phase(){
    let ids=[10,11];let mut s=advisory_session(false,60);let mut sink=FleetSink::default();
    portfolio_train(&mut s,&ids,&mut sink);
    let r=advisory_contacts(&mut s,7,&[(40,pos(2.0,2.0))],
        BTreeMap::from([(200,advisory_enemy(20.0,0.0)),(201,advisory_enemy(21.0,0.0))]),&mut sink);
    assert!(r.advisory.unwrap().tasks[0].review_return);
    assert_eq!(s.portfolio().unwrap().operation(10).unwrap().phase(),skylyn_sc2::operation::Phase::Advancing);
    assert!(sink.scoped.iter().all(|(_,c)|matches!(c,s::Command::Raid{phase:skylyn_sc2::operation::Phase::Advancing,..})));
}
#[test]
fn advisory_and_disabled_adaptive_have_identical_unapproved_dispatch(){
    let ids=[10,11];let mut plain=adaptive_session(false);let mut advice=advisory_session(false,60);
    let mut a=FleetSink::default();let mut b=FleetSink::default();
    let mut control=adaptive_finish_source(&mut plain,&ids,&mut a);
    let mut tested=adaptive_finish_source(&mut advice,&ids,&mut b);
    for frame in 10..=11{
        control.push(fleet_frame(&mut plain,frame,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut a));
        tested.push(fleet_frame(&mut advice,frame,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut b));
    }
    for (x,y) in control.iter().zip(&tested){
        assert_eq!(x.calls,y.calls);assert_eq!(x.portfolio,y.portfolio);
        assert_eq!(x.combat_effects,y.combat_effects);
        assert!(x.advisory.is_none()&&y.advisory.is_some());
    }
    assert_eq!(a.scoped,b.scoped);assert_eq!(a.plain.commands,b.plain.commands);
}

fn feedback_session()->s::Session{
    let mut s=start(true,2);let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    s.enable_feedback_fleet(fleet_grants(),vec![fleet_entry(10,70,1),fleet_entry(11,80,2)],2.0).unwrap();s
}
fn feedback_confirm(s:&mut s::Session,sink:&mut FleetSink)->Vec<s::StepReport>{
    use skylyn_sc2::feedback::Mode;
    let ids=[10,11];
    let mut rs=adaptive_finish_source(s,&ids,sink);
    let first=rs.last().unwrap();
    assert!(first.advisory.as_ref().unwrap().hint.is_some());
    let f=first.feedback.as_ref().unwrap();assert_eq!(f.mode,Mode::Confirming);
    assert_eq!(f.pending_count,1);assert!(f.hint.is_none());
    rs.push(fleet_frame(s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,sink));
    let f=rs.last().unwrap().feedback.as_ref().unwrap();assert_eq!(f.mode,Mode::Confirmed);
    let h=f.hint.unwrap();assert_eq!(h.expires,18);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert!(s.portfolio().unwrap().handoff_record(90).is_none());
    rs
}
fn approve_feedback(s:&mut s::Session,rs:&[s::StepReport]){
    let h=rs.last().unwrap().feedback.as_ref().unwrap().hint.unwrap();
    s.request_fleet_transfer(skylyn_sc2::handoff::Grant{id:90,actor:h.actor,from:h.from,to:h.to,
        expected_epoch:h.expected_epoch,expires:h.expires}).unwrap();
}
#[test]
fn feedback_trace_export(){
    use skylyn_sc2::{feedback::Mode,handoff::Status};
    let ids=[10,11];let mut s=feedback_session();let mut sink=FleetSink::default();
    let mut rs=feedback_confirm(&mut s,&mut sink);approve_feedback(&mut s,&rs);
    rs.push(fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    let a=rs.last().unwrap().feedback.as_ref().unwrap();
    assert_eq!(a.mode,Mode::Abstain);assert_eq!(a.tracked[0].status,Status::Pending);
    assert_eq!(a.tracked[0].advice_frame,10);assert!(a.tracked[0].first_return.is_none());
    rs.push(fleet_frame(&mut s,12,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    let a=rs.last().unwrap().feedback.as_ref().unwrap();
    assert_eq!(a.tracked[0].status,Status::Consumed);assert_eq!(a.tracked[0].first_return,Some(12));
    assert!(a.tracked[0].first_terminal_effect.is_none());
    rs.push(fleet_frame(&mut s,13,&ids,&[(40,pos(5.0,2.0))],adaptive_sites(),None,&mut sink));
    let a=rs.last().unwrap().feedback.as_ref().unwrap();
    assert_eq!(a.tracked[0].first_terminal_effect,Some(skylyn_sc2::feedback::EffectFact{
        observed_frame:13,admitted_frame:12,kind:f::Effect::Arrived}));
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(80));
    for (i,r) in rs.iter().enumerate(){
        assert!(skylyn_sc2::trace::advisory_step_line(i as u64+1,r).is_none());
        println!("{}",skylyn_sc2::trace::feedback_step_line(i as u64+1,r).unwrap());
    }
}
#[test]
fn feedback_no_automatic_approval_and_raw_equivalence(){
    let ids=[10,11];let mut s=feedback_session();let mut plain=advisory_session(false,60);
    let mut a=FleetSink::default();let mut b=FleetSink::default();
    let mut rs=feedback_confirm(&mut s,&mut a);let mut controls=adaptive_finish_source(&mut plain,&ids,&mut b);
    controls.push(fleet_frame(&mut plain,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut b));
    for frame in 11..=12{
        rs.push(fleet_frame(&mut s,frame,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut a));
        controls.push(fleet_frame(&mut plain,frame,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut b));
        assert!(rs.last().unwrap().feedback.as_ref().unwrap().hint.is_some());
        assert_eq!(s.activity(40),Some(s::Activity::Guard));
        assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    }
    assert_eq!(rs.len(),controls.len());
    for (x,y) in rs.iter().zip(&controls){
        assert_eq!(x.calls,y.calls);assert_eq!(x.portfolio,y.portfolio);
        assert_eq!(x.combat_effects,y.combat_effects);assert_eq!(x.advisory,y.advisory);
        assert!(x.feedback.is_some()&&y.feedback.is_none());
    }
    assert_eq!(a.scoped,b.scoped);
}
#[test]
fn feedback_failed_approval_cools_down_for_two_accepted_reports(){
    use skylyn_sc2::handoff::Status;
    let ids=[10,11];let mut s=feedback_session();let mut sink=FleetSink::default();
    let rs=feedback_confirm(&mut s,&mut sink);approve_feedback(&mut s,&rs);
    fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert!(s.cancel_handoff(90));
    for (frame,count) in [(12,2),(13,1),(14,0)]{
        let a=fleet_frame(&mut s,frame,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).feedback.unwrap();
        assert_eq!(a.tracked[0].status,Status::Cancelled);
        assert_eq!(a.trends[1].cooldown_samples,count);
        assert!(a.hint.is_none());
        assert_eq!(s.portfolio().unwrap().team_quota(70),Some(1));
    }
}
#[test]
fn feedback_gap_withdraws_then_reconfirms(){
    use skylyn_sc2::feedback::Mode;
    let ids=[10,11];let mut s=feedback_session();let mut sink=FleetSink::default();
    feedback_confirm(&mut s,&mut sink);
    let f=fleet_frame(&mut s,15,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).feedback.unwrap();
    assert!(!f.continuous);assert_eq!(f.mode,Mode::Confirming);assert!(f.hint.is_none());
    assert!(f.trends.iter().all(|t|t.objective_delta.is_none()));
    let f=fleet_frame(&mut s,16,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).feedback.unwrap();
    assert_eq!(f.mode,Mode::Confirmed);
}
#[test]
fn feedback_rejected_frame_does_not_confirm(){
    use skylyn_sc2::feedback::Mode;
    let ids=[10,11];let mut s=feedback_session();let mut sink=FleetSink::default();
    let rs=adaptive_finish_source(&mut s,&ids,&mut sink);
    let f=rs.last().unwrap().feedback.as_ref().unwrap();assert_eq!(f.mode,Mode::Confirming);
    let tick=f.tick;
    let tags=[40];let mut fo=combat_frame(9,&[(40,pos(2.0,2.0))]);fo.sites=adaptive_sites();
    let rejected=s.step_with_portfolio(with_probe(9,200),pylon(9,1.0,true),
        with_second_gateway(gateway(9,1.0,true,true,false,&tags),1.0,true,false,true),
        fo,portfolio_graphs(9,&ids,true),&mut sink);
    assert!(matches!(rejected,Err(s::Error::Stale)));
    let f=fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).feedback.unwrap();
    assert_eq!(f.tick,tick+1);assert_eq!(f.previous_frame,Some(9));assert_eq!(f.mode,Mode::Confirmed);
}
#[test]
fn feedback_rising_contact_withdraws_then_reconfirms(){
    use skylyn_sc2::feedback::Mode;
    let mut s=feedback_session();let mut sink=FleetSink::default();feedback_confirm(&mut s,&mut sink);
    let contacts=BTreeMap::from([(200,advisory_enemy(20.0,0.0))]);
    let r=advisory_contacts(&mut s,11,&[(40,pos(2.0,2.0))],contacts.clone(),&mut sink);
    assert!(r.advisory.unwrap().hint.is_some());
    let a=r.feedback.unwrap();assert!(a.trends[1].rising_contact);assert!(a.hint.is_none());assert_eq!(a.available,0);
    for (frame,mode) in [(12,Mode::Confirming),(13,Mode::Confirmed)]{
        let a=advisory_contacts(&mut s,frame,&[(40,pos(2.0,2.0))],contacts.clone(),&mut sink).feedback.unwrap();
        assert_eq!(a.mode,mode);assert_eq!(a.trends[1].objective_delta,Some(0));
    }
}
#[test]
fn feedback_early_raw_approval_is_not_a_stable_match(){
    let ids=[10,11];let mut s=feedback_session();let mut sink=FleetSink::default();
    let rs=adaptive_finish_source(&mut s,&ids,&mut sink);
    let h=rs.last().unwrap().advisory.as_ref().unwrap().hint.unwrap();
    assert!(rs.last().unwrap().feedback.as_ref().unwrap().hint.is_none());
    s.request_fleet_transfer(skylyn_sc2::handoff::Grant{id:90,actor:h.actor,from:h.from,to:h.to,
        expected_epoch:h.expected_epoch,expires:h.expires}).unwrap();
    fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    let a=fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).feedback.unwrap();
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(80));assert!(a.tracked.is_empty());
}
#[test]
fn feedback_return_review_requires_two_samples_but_does_not_recall(){
    let ids=[10,11];let mut s=feedback_session();let mut sink=FleetSink::default();portfolio_train(&mut s,&ids,&mut sink);
    let contacts=BTreeMap::from([(200,advisory_enemy(20.0,0.0)),(201,advisory_enemy(21.0,0.0))]);
    let r=advisory_contacts(&mut s,7,&[(40,pos(2.0,2.0))],contacts.clone(),&mut sink);
    assert!(r.advisory.unwrap().tasks[0].review_return);
    assert!(!r.feedback.unwrap().trends[0].review_return);
    let r=advisory_contacts(&mut s,8,&[(40,pos(5.0,2.0))],contacts,&mut sink);
    let a=r.feedback.unwrap();assert!(a.trends[0].review_return);
    assert_eq!(s.portfolio().unwrap().operation(10).unwrap().phase(),skylyn_sc2::operation::Phase::Advancing);
}

fn evaluation_session()->s::Session{
    let mut s=start(true,2);let ready=ready_two_gateways(&mut s);
    s.authorize_additional_gateway(32,&ready).unwrap();
    s.enable_evaluation_fleet(fleet_grants(),vec![fleet_entry(10,70,1),fleet_entry(11,80,2)],2.0).unwrap();s
}
#[test]
fn evaluation_trace_export(){
    use skylyn_sc2::evaluation::Stage;
    let ids=[10,11];let mut s=evaluation_session();let mut sink=FleetSink::default();
    let mut rs=feedback_confirm(&mut s,&mut sink);
    let first=rs.last().unwrap().evaluation.as_ref().unwrap();
    assert_eq!(first.confirmation.completed,1);assert_eq!(first.confirmation.total_frame_delay,1);
    assert!(first.filtered_stable_differences>0);assert_eq!(first.transfers,0);
    approve_feedback(&mut s,&rs);
    rs.push(fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    let pending=&rs.last().unwrap().evaluation.as_ref().unwrap().lifecycles[0];
    assert_eq!(pending.stage,Stage::Pending);assert_eq!(pending.open_stage_age_frames,Some(1));
    rs.push(fleet_frame(&mut s,12,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink));
    assert_eq!(rs.last().unwrap().evaluation.as_ref().unwrap().lifecycles[0].stage,Stage::ReturnedNoTerminal);
    rs.push(fleet_frame(&mut s,13,&ids,&[(40,pos(5.0,2.0))],adaptive_sites(),None,&mut sink));
    let e=rs.last().unwrap().evaluation.as_ref().unwrap();let l=&e.lifecycles[0];
    assert_eq!(l.stage,Stage::TerminalObserved);assert_eq!(l.resolution_frames,Some(2));
    assert_eq!(l.commit_to_return_frames,Some(0));assert_eq!(l.return_to_terminal_frames,Some(1));
    assert_eq!(l.open_stage_age_frames,None);assert_eq!(e.transfers,1);
    assert_eq!(e.teams[0].current_quota,0);assert_eq!(e.teams[0].removed_slot_samples,2);
    assert_eq!(e.teams[1].current_quota,2);assert_eq!(e.teams[1].added_slot_samples,2);
    for (i,r) in rs.iter().enumerate(){
        assert!(skylyn_sc2::trace::feedback_step_line(i as u64+1,r).is_none());
        println!("{}",skylyn_sc2::trace::evaluation_step_line(i as u64+1,r).unwrap());
    }
}
#[test]
fn evaluation_does_not_modify_feedback_or_dispatch(){
    let ids=[10,11];let mut a=evaluation_session();let mut b=feedback_session();
    let mut sa=FleetSink::default();let mut sb=FleetSink::default();
    let mut ra=feedback_confirm(&mut a,&mut sa);let mut rb=feedback_confirm(&mut b,&mut sb);
    approve_feedback(&mut a,&ra);approve_feedback(&mut b,&rb);
    for (frame,point) in [(11,pos(2.0,2.0)),(12,pos(2.0,2.0)),(13,pos(5.0,2.0))]{
        ra.push(fleet_frame(&mut a,frame,&ids,&[(40,point)],adaptive_sites(),None,&mut sa));
        rb.push(fleet_frame(&mut b,frame,&ids,&[(40,point)],adaptive_sites(),None,&mut sb));
    }
    assert_eq!(ra.len(),rb.len());assert_eq!(sa.scoped,sb.scoped);
    for (x,y) in ra.iter().zip(&rb){
        assert_eq!(x.calls,y.calls);assert_eq!(x.portfolio,y.portfolio);
        assert_eq!(x.combat_effects,y.combat_effects);assert_eq!(x.advisory,y.advisory);
        assert_eq!(x.feedback,y.feedback);assert!(x.evaluation.is_some()&&y.evaluation.is_none());
        assert!(skylyn_sc2::trace::evaluation_step_line(1,y).is_none());
    }
}
#[test]
fn evaluation_gap_censors_old_confirmation_and_measures_new_delay(){
    let ids=[10,11];let mut s=evaluation_session();let mut sink=FleetSink::default();
    let rs=adaptive_finish_source(&mut s,&ids,&mut sink);
    let e=rs.last().unwrap().evaluation.as_ref().unwrap();
    assert_eq!(e.confirmation.pending_since,Some(9));let samples=e.samples;
    let e=fleet_frame(&mut s,14,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).evaluation.unwrap();
    assert_eq!(e.confirmation.gap_censored,1);assert_eq!(e.confirmation.pending_since,Some(14));
    assert_eq!(e.samples,samples+1);
    let e=fleet_frame(&mut s,17,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).evaluation.unwrap();
    assert_eq!(e.confirmation.completed,1);assert_eq!(e.confirmation.total_frame_delay,3);
    assert_eq!(e.confirmation.pending_since,None);
}
#[test]
fn evaluation_cancelled_grant_never_moves_quota(){
    use skylyn_sc2::evaluation::Stage;
    let ids=[10,11];let mut s=evaluation_session();let mut sink=FleetSink::default();
    let rs=feedback_confirm(&mut s,&mut sink);approve_feedback(&mut s,&rs);
    fleet_frame(&mut s,11,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert!(s.cancel_handoff(90));
    let e=fleet_frame(&mut s,12,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).evaluation.unwrap();
    assert_eq!(e.lifecycles[0].stage,Stage::GrantFailed);assert_eq!(e.lifecycles[0].resolution_frames,Some(1));
    assert_eq!(e.lifecycles[0].open_stage_age_frames,None);assert_eq!(e.transfers,0);
    assert!(e.teams.iter().all(|t|t.removed_slot_samples==0&&t.added_slot_samples==0));
}
#[test]
fn evaluation_rejected_frame_does_not_accumulate(){
    let ids=[10,11];let mut s=evaluation_session();let mut sink=FleetSink::default();
    let rs=adaptive_finish_source(&mut s,&ids,&mut sink);
    let e=rs.last().unwrap().evaluation.as_ref().unwrap();let samples=e.samples;
    let tags=[40];let mut fo=combat_frame(9,&[(40,pos(2.0,2.0))]);fo.sites=adaptive_sites();
    let rejected=s.step_with_portfolio(with_probe(9,200),pylon(9,1.0,true),
        with_second_gateway(gateway(9,1.0,true,true,false,&tags),1.0,true,false,true),
        fo,portfolio_graphs(9,&ids,true),&mut sink);
    assert!(matches!(rejected,Err(s::Error::Stale)));
    let e=fleet_frame(&mut s,10,&ids,&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink).evaluation.unwrap();
    assert_eq!(e.samples,samples+1);assert_eq!(e.confirmation.completed,1);
    assert_eq!(e.confirmation.total_frame_delay,1);
}

#[test]
fn approval_current_stable_hint_reuses_core_grant_transaction(){
    use skylyn_sc2::approval::Request;
    let run="1234567890abcdef1234567890abcdef";
    let mut s=evaluation_session();let mut sink=FleetSink::default();
    let rs=feedback_confirm(&mut s,&mut sink);
    let report=rs.last().unwrap();
    let h=report.feedback.as_ref().unwrap().hint.unwrap();
    let request=Request::offer(run,report.frame,h).unwrap();
    s.request_published_fleet_transfer(report,run,&request).unwrap();
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(70));
    assert!(s.request_published_fleet_transfer(report,run,&request).is_err());
    fleet_frame(&mut s,11,&[10,11],&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    let r=fleet_frame(&mut s,12,&[10,11],&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert_eq!(s.portfolio().unwrap().team_of(40),Some(80));
    assert!(r.calls.iter().any(|c|c.witness.task_epoch==Some(2)&&c.sdk_returned));
}
#[test]
fn approval_rejects_unpublished_raw_or_stale_report(){
    use skylyn_sc2::approval::Request;
    let run="1234567890abcdef1234567890abcdef";
    let mut s=evaluation_session();let mut sink=FleetSink::default();
    let rs=adaptive_finish_source(&mut s,&[10,11],&mut sink);
    let raw=rs.last().unwrap();
    let request=Request::offer(run,raw.frame,raw.advisory.as_ref().unwrap().hint.unwrap()).unwrap();
    assert!(s.request_published_fleet_transfer(raw,run,&request).is_err());
    let current=fleet_frame(&mut s,10,&[10,11],&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    let request=Request::offer(run,current.frame,current.feedback.as_ref().unwrap().hint.unwrap()).unwrap();
    fleet_frame(&mut s,11,&[10,11],&[(40,pos(2.0,2.0))],adaptive_sites(),None,&mut sink);
    assert!(s.request_published_fleet_transfer(&current,run,&request).is_err());
    assert!(s.portfolio().unwrap().handoff_record(90).is_none());
}
#[test]
fn approval_tampered_report_cannot_override_live_publisher(){
    use skylyn_sc2::approval::Request;
    let run="1234567890abcdef1234567890abcdef";
    let mut s=evaluation_session();let mut sink=FleetSink::default();
    let mut rs=feedback_confirm(&mut s,&mut sink);
    let report=rs.last_mut().unwrap();
    let mut forged=report.feedback.as_ref().unwrap().hint.unwrap();forged.expires+=1;
    report.feedback.as_mut().unwrap().hint=Some(forged);
    let request=Request::offer(run,report.frame,forged).unwrap();
    assert!(s.request_published_fleet_transfer(report,run,&request).is_err());
    assert!(s.portfolio().unwrap().handoff_record(90).is_none());
}
#[test]
fn approval_wrong_run_or_request_does_not_create_grant(){
    use skylyn_sc2::approval::Request;
    let run="1234567890abcdef1234567890abcdef";
    let mut s=evaluation_session();let mut sink=FleetSink::default();
    let rs=feedback_confirm(&mut s,&mut sink);let report=rs.last().unwrap();
    let mut request=Request::offer(run,report.frame,report.feedback.as_ref().unwrap().hint.unwrap()).unwrap();
    assert!(s.request_published_fleet_transfer(report,"00000000000000000000000000000000",&request).is_err());
    request.actor=41;
    assert!(s.request_published_fleet_transfer(report,run,&request).is_err());
    assert!(s.portfolio().unwrap().handoff_record(90).is_none());
}
