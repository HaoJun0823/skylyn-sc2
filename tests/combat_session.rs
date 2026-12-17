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
fn start(allow_gateway:bool, max_new:u32)->s::Session {
    let(d,g,pd,bg)=decisions(c::Priority::PylonFirst);
    let gd=c::Decision{id:4,budget:cost(150,0.0),max_radius:13.0,deadline:700,..pd.clone()};
    let md=m::Decision{id:5,gateway_task:4,team_id:6,count:2,unit_budget:cost(100,2.0),
        deadline:1000,attempt_timeout:50};
    let mg=m::Grant{gateway_task:4,allow_gateway,team_id:6,max_new_zealots:max_new};
    s::Session::new_with_military(d,g,obs(0,50),pd,bg,co(0),gd,md,mg,military_obs(0)).unwrap()
}
#[derive(Default)]
struct Sink { commands:Vec<s::Command>, fail_train:bool }
impl s::CommandSink for Sink {
    fn invoke(&mut self,command:s::Command)->bool {
        self.commands.push(command);
        !(self.fail_train && matches!(command,s::Command::TrainZealot{..}))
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


fn defense_decision()->f::Decision{
    f::Decision{id:7,team:6,fixed_base:9,center:pos(0.0,0.0),radius:14.0,
        rally_min:4.0,rally_max:8.0,local_radius:8.0,approach_step:4.0,
        min_interval:2,feedback_timeout:20,deadline:1200}
}
fn enable(s:&mut s::Session,cap:u32){
    s.enable_defense(defense_decision(),f::Grant{task:7,team:6,max_members:cap}).unwrap();
}
fn actor(x:f32,y:f32,order:f::Order)->f::Actor{
    f::Actor{pos:pos(x,y),order,move_available:Some(true),attack_available:Some(true),
        hold_available:Some(true),attackable:BTreeSet::new(),in_range:BTreeSet::new()}
}
fn combat_obs(frame:u64,actors:&[(u64,f::Actor)])->f::Observation{
    f::Observation{frame,actors:actors.iter().cloned().collect(),enemies:BTreeMap::new(),
        sites:vec![pos(-4.0,0.0),pos(4.0,0.0),pos(6.0,0.0),pos(8.0,0.0),pos(10.0,0.0)]}
}
fn enemy(o:&mut f::Observation,tag:u64,x:f32,hits:u32,in_range:bool){
    o.enemies.insert(tag,f::Enemy{pos:pos(x,0.0),visible:true,ground:true,targetable:true,hits:Some(hits)});
    for a in o.actors.values_mut(){a.attackable.insert(tag);if in_range{a.in_range.insert(tag);}}
}
fn combat_step(s:&mut s::Session,fo:f::Observation,training:bool)->s::StepReport{
    let frame=fo.frame;let tags:Vec<_>=fo.actors.keys().copied().collect();
    s.step_with_combat(with_probe(frame,200),pylon(frame,1.0,true),
        gateway(frame,1.0,true,!training,training,&tags),fo,&mut Sink::default()).unwrap()
}
fn actions(r:&s::StepReport)->Vec<(u64,f::Action)>{
    r.calls.iter().filter_map(|c|match c.command{
        s::Command::Combat{actor,action}=>Some((actor,action)),_=>None
    }).collect()
}
fn prepared()->s::Session{
    let mut s=start(true,2);first_done(&mut s);enable(&mut s,2);s
}
fn attack_first(s:&mut s::Session)->s::StepReport{
    let mut fo=combat_obs(8,&[(40,actor(4.0,0.0,f::Order::Idle))]);
    enemy(&mut fo,80,5.0,45,true);
    let r=combat_step(s,fo,true);
    assert_eq!(actions(&r),vec![(40,f::Action::Attack(80))]);r
}

#[test]
fn explicit_defense_grant_is_separate_and_ids_are_checked(){
    let mut s=start(true,2);
    let mut d=defense_decision();d.id=5;
    assert_eq!(s.enable_defense(d,f::Grant{task:5,team:6,max_members:2}),Err(s::Error::InvalidDecision));
    assert_eq!(s.enable_defense(defense_decision(),f::Grant{task:7,team:99,max_members:2}),
        Err(s::Error::Combat(f::Block::Unauthorized)));
    enable(&mut s,2);
    assert_eq!(s.defense().unwrap().status(),f::Status::WaitingMembers);
    assert_eq!(s.enable_defense(defense_decision(),f::Grant{task:7,team:6,max_members:2}),Err(s::Error::InvalidDecision));
}

#[test]
fn initial_defense_waits_while_economy_continues(){
    let mut s=start(true,2);enable(&mut s,2);
    let r=s.step_with_combat(obs(1,100),co(1),military_obs(1),combat_obs(1,&[]),&mut Sink::default()).unwrap();
    assert!(actions(&r).is_empty());
    assert!(r.calls.iter().any(|c|matches!(c.command,s::Command::BuildPylon{..})));
    assert_eq!(s.defense().unwrap().status(),f::Status::WaitingMembers);
}

#[test]
fn authorized_member_is_assigned_but_ungranted_owned_unit_is_not(){
    let mut s=prepared();
    // Tag 99 appears while no new Zealot can be accepted (order still running).
    let fo=combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle)),(99,actor(0.0,0.0,f::Order::Idle))]);
    let r=combat_step(&mut s,fo,true);
    assert_eq!(r.combat_assignments,vec![40]);
    assert_eq!(s.activity(40),Some(s::Activity::Task(7)));
    assert_eq!(s.military().unwrap().roster()[&40],m::MemberState::Assigned(7));
    assert_eq!(s.activity(99),None);
    assert_eq!(actions(&r).len(),1);
    assert_eq!(actions(&r)[0].0,40);
}

#[test]
fn two_actors_choose_distinct_rally_sites_without_team_actor(){
    let mut s=prepared();
    let r=combat_step(&mut s,combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle))]),true);
    let first=actions(&r)[0].1;
    let f::Action::Move{point:first,toward:None}=first else{panic!("rally move");};
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(0.0,0.0,f::Order::Move(first))),
        (41,actor(0.0,0.0,f::Order::Idle))]),false);
    assert_eq!(r.combat_assignments,vec![41]);
    let f::Action::Move{point:second,toward:None}=actions(&r)[0].1 else{panic!("rally move");};
    assert_ne!(first,second);
    assert_eq!(s.activity(40),Some(s::Activity::Task(7)));
    assert_eq!(s.activity(41),Some(s::Activity::Task(7)));
    assert_eq!(s.activity(6),None);
}

#[test]
fn combat_grant_cap_is_not_replenished_by_revocation(){
    let mut s=start(true,2);first_done(&mut s);enable(&mut s,1);
    combat_step(&mut s,combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle))]),true);
    s.revoke(40);
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(0.0,0.0,f::Order::Idle)),
        (41,actor(0.0,0.0,f::Order::Idle))]),false);
    assert!(actions(&r).is_empty());
    assert_eq!(s.activity(41),Some(s::Activity::Guard));
    assert_eq!(s.defense().unwrap().members()[&40].status,f::MemberStatus::Revoked);
}

#[test]
fn rally_arrival_is_observed_then_hold_not_repeated(){
    let mut s=prepared();
    let r=combat_step(&mut s,combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle))]),true);
    let f::Action::Move{point,..}=actions(&r)[0].1 else{panic!("rally move");};
    let r=combat_step(&mut s,combat_obs(10,&[(40,actor(point.x,point.y,f::Order::Idle))]),true);
    assert_eq!(actions(&r),vec![(40,f::Action::Hold{rally:Some(point)})]);
    assert_eq!(s.defense().unwrap().members()[&40].rallied_frame,Some(10));
    let r=combat_step(&mut s,combat_obs(11,&[(40,actor(point.x,point.y,f::Order::Hold))]),true);
    assert!(actions(&r).is_empty());
    let m=&s.defense().unwrap().members()[&40];
    assert_eq!(m.attempts[0].effect,Some((10,f::Effect::Arrived)));
    assert_eq!(m.attempts[1].effect,Some((11,f::Effect::StationaryObserved)));
}

#[test]
fn visible_ground_target_in_range_is_attacked_and_damage_is_observed(){
    let mut s=prepared();attack_first(&mut s);
    let mut fo=combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]);
    enemy(&mut fo,80,5.0,37,true);
    let r=combat_step(&mut s,fo,true);
    assert!(actions(&r).is_empty());
    let a=&s.defense().unwrap().members()[&40].attempts[0];
    assert_eq!(a.matching_order_frame,Some(9));
    assert_eq!(a.effect,Some((9,f::Effect::TargetHitsDecreased)));
}

#[test]
fn hidden_air_and_out_of_scope_targets_are_not_attacked(){
    let mut s=prepared();
    let mut fo=combat_obs(8,&[(40,actor(4.0,0.0,f::Order::Idle))]);
    enemy(&mut fo,80,5.0,45,true);fo.enemies.get_mut(&80).unwrap().visible=false;
    enemy(&mut fo,81,5.0,45,true);fo.enemies.get_mut(&81).unwrap().ground=false;
    enemy(&mut fo,82,15.0,45,true);
    enemy(&mut fo,83,5.0,45,true);fo.enemies.get_mut(&83).unwrap().targetable=false;
    let r=combat_step(&mut s,fo,true);
    assert_eq!(actions(&r),vec![(40,f::Action::Hold{rally:Some(pos(4.0,0.0))})]);
}

#[test]
fn approach_is_a_bounded_point_not_a_distant_attack_order(){
    let mut s=prepared();
    let mut fo=combat_obs(8,&[(40,actor(4.0,0.0,f::Order::Idle))]);
    enemy(&mut fo,80,11.0,45,false);
    let r=combat_step(&mut s,fo,true);
    assert_eq!(actions(&r),vec![(40,f::Action::Move{point:pos(8.0,0.0),toward:Some(80)})]);
    let mut fo=combat_obs(9,&[(40,actor(5.0,0.0,f::Order::Move(pos(8.0,0.0))))]);
    enemy(&mut fo,80,11.0,45,false);
    assert!(actions(&combat_step(&mut s,fo,true)).is_empty());
}

#[test]
fn disappearing_target_interrupts_associated_attack_without_claiming_kill(){
    let mut s=prepared();attack_first(&mut s);
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]),true);
    assert_eq!(actions(&r),vec![(40,f::Action::Hold{rally:Some(pos(4.0,0.0))})]);
    assert_eq!(s.defense().unwrap().members()[&40].attempts[0].effect,None);
}

#[test]
fn out_of_range_attack_is_replaced_by_local_approach(){
    let mut s=prepared();attack_first(&mut s);
    let mut fo=combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]);
    enemy(&mut fo,80,10.0,45,false);
    let r=combat_step(&mut s,fo,true);
    assert_eq!(actions(&r),vec![(40,f::Action::Move{point:pos(8.0,0.0),toward:Some(80)})]);
}

#[test]
fn foreign_order_is_not_overwritten(){
    let mut s=prepared();
    let r=combat_step(&mut s,combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Move(pos(12.0,0.0))))]),true);
    assert!(actions(&r).is_empty());
    assert_eq!(r.combat_blocks.get(&40),Some(&f::Block::ForeignOrder));
}

#[test]
fn unknown_ability_and_unavailable_ability_are_distinct(){
    let mut s=prepared();let mut a=actor(0.0,0.0,f::Order::Idle);a.move_available=None;
    let r=combat_step(&mut s,combat_obs(8,&[(40,a.clone())]),true);
    assert_eq!(r.combat_blocks.get(&40),Some(&f::Block::UnknownAbility));
    a.move_available=Some(false);
    let r=combat_step(&mut s,combat_obs(9,&[(40,a)]),true);
    assert_eq!(r.combat_blocks.get(&40),Some(&f::Block::AbilityUnavailable));
    assert!(actions(&r).is_empty());
}

#[test]
fn no_progress_timeout_pauses_only_the_member_and_releases_claim(){
    let mut s=prepared();
    let r=combat_step(&mut s,combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle))]),true);
    let f::Action::Move{point,..}=actions(&r)[0].1 else{panic!("rally move");};
    let r=combat_step(&mut s,combat_obs(28,&[(40,actor(0.0,0.0,f::Order::Move(point)))]),true);
    assert_eq!(r.combat_blocks.get(&40),Some(&f::Block::EffectUnconfirmed));
    assert!(actions(&r).is_empty());
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert_eq!(s.military().unwrap().roster()[&40],m::MemberState::Guard);
    assert_eq!(s.defense().unwrap().members()[&40].attempts.len(),1);
    let r=combat_step(&mut s,combat_obs(29,&[(40,actor(0.0,0.0,f::Order::Idle))]),true);
    assert!(r.combat_assignments.is_empty());assert!(actions(&r).is_empty());
}

#[test]
fn sdk_no_call_pauses_and_preserves_attempt(){
    struct Fail;
    impl s::CommandSink for Fail{fn invoke(&mut self,c:s::Command)->bool{!matches!(c,s::Command::Combat{..})}}
    let mut s=prepared();
    let r=s.step_with_combat(with_probe(8,200),pylon(8,1.0,true),gateway(8,1.0,true,false,true,&[40]),
        combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle))]),&mut Fail).unwrap();
    assert_eq!(r.combat_blocks.get(&40),Some(&f::Block::SdkNotCalled));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert_eq!(s.defense().unwrap().members()[&40].attempts[0].sdk_returned,Some(false));
}

#[test]
fn revoke_does_not_issue_stop_or_regrant(){
    let mut s=prepared();attack_first(&mut s);s.revoke(40);
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]),true);
    assert!(actions(&r).is_empty());
    assert_eq!(s.activity(40),None);
    assert_eq!(s.military().unwrap().roster()[&40],m::MemberState::Revoked);
}

#[test]
fn cancellation_releases_claim_but_does_not_cancel_native_order(){
    let mut s=prepared();attack_first(&mut s);s.cancel_defense();
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]),true);
    assert!(actions(&r).is_empty());
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert_eq!(s.defense().unwrap().status(),f::Status::Cancelled);
}

#[test]
fn base_loss_pauses_defense_and_keeps_history(){
    let mut s=prepared();attack_first(&mut s);
    let mut o=with_probe(9,200);o.production.nexus=None;o.mining.base=None;
    let r=s.step_with_combat(o,pylon(9,1.0,true),gateway(9,1.0,true,false,true,&[40]),
        combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]),&mut Sink::default()).unwrap();
    assert!(actions(&r).is_empty());
    assert_eq!(s.defense().unwrap().status(),f::Status::Paused(f::Block::BaseUnavailable));
    assert_eq!(s.defense().unwrap().members()[&40].attempts.len(),1);
}

#[test]
fn contradictory_combat_observation_rejected_before_any_native_call(){
    let mut s=prepared();let mut sink=Sink::default();
    let fo=combat_obs(9,&[(40,actor(0.0,0.0,f::Order::Idle))]);
    assert_eq!(s.step_with_combat(with_probe(8,200),pylon(8,1.0,true),gateway(8,1.0,true,false,true,&[40]),fo,&mut sink)
        .unwrap_err(),s::Error::InconsistentObservation);
    let mut fo=combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle))]);
    enemy(&mut fo,40,5.0,50,true);
    assert_eq!(s.step_with_combat(with_probe(8,200),pylon(8,1.0,true),gateway(8,1.0,true,false,true,&[40]),fo,&mut sink)
        .unwrap_err(),s::Error::InconsistentObservation);
    assert!(sink.commands.is_empty());
}

#[test]
fn no_combat_observation_cannot_bypass_enabled_defense(){
    let mut s=prepared();let mut sink=Sink::default();
    assert_eq!(s.step_with_military(with_probe(8,200),pylon(8,1.0,true),
        gateway(8,1.0,true,false,true,&[40]),&mut sink).unwrap_err(),s::Error::InconsistentObservation);
    assert!(sink.commands.is_empty());
}

#[test]
fn deadline_is_not_claimed_as_defense_success(){
    let mut s=start(true,2);first_done(&mut s);
    let mut d=defense_decision();d.deadline=9;
    s.enable_defense(d,f::Grant{task:7,team:6,max_members:2}).unwrap();
    attack_first(&mut s);
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]),true);
    assert!(actions(&r).is_empty());
    assert_eq!(s.defense().unwrap().status(),f::Status::Paused(f::Block::Deadline));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
}

#[test]
fn residual_observations_after_revocation_do_not_revive_task_or_credit_damage(){
    let mut s=prepared();attack_first(&mut s);s.revoke(40);
    let mut fo=combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]);
    enemy(&mut fo,80,5.0,10,true);
    assert!(actions(&combat_step(&mut s,fo,true)).is_empty());
    let m=&s.defense().unwrap().members()[&40];
    assert_eq!(m.residual.unwrap().kind,f::ResidualKind::MatchesLastCall);
    assert_eq!(m.residual.unwrap().frame,9);
    assert_eq!(m.attempts[0].effect,None);
    assert_eq!(m.status,f::MemberStatus::Revoked);
    assert!(actions(&combat_step(&mut s,combat_obs(10,&[(40,actor(4.0,0.0,f::Order::Idle))]),true)).is_empty());
    assert_eq!(s.defense().unwrap().members()[&40].residual.unwrap().kind,f::ResidualKind::IdleObserved);
    assert_eq!(s.activity(40),None);
}

#[test]
fn missing_tag_is_not_proof_of_native_order_termination(){
    let mut s=prepared();attack_first(&mut s);
    assert!(actions(&combat_step(&mut s,combat_obs(9,&[]),true)).is_empty());
    let m=&s.defense().unwrap().members()[&40];
    assert_eq!(m.residual.unwrap().kind,f::ResidualKind::NotObserved);
    assert_eq!(m.residual.unwrap().order,None);
    assert_eq!(m.status,f::MemberStatus::Unavailable);
    assert_eq!(s.activity(40),None);
}

#[test]
fn cancellation_records_foreign_order_without_overwriting_it(){
    let mut s=prepared();attack_first(&mut s);s.cancel_defense();
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Move(pos(12.0,0.0))))]),true);
    assert!(actions(&r).is_empty());
    assert_eq!(s.defense().unwrap().members()[&40].residual.unwrap().kind,f::ResidualKind::OtherOrder);
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
    assert_eq!(s.defense().unwrap().status(),f::Status::Cancelled);
}

#[test]
fn exhausted_combat_cap_pauses_even_while_production_is_active(){
    let mut s=start(true,2);first_done(&mut s);enable(&mut s,1);
    attack_first(&mut s);s.revoke(40);
    let r=combat_step(&mut s,combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]),true);
    assert!(actions(&r).is_empty());
    assert_eq!(s.defense().unwrap().status(),f::Status::Paused(f::Block::NoMembers));
    assert_eq!(s.military().unwrap().status(),m::Status::Running);
}

#[test]
fn nearby_but_different_move_order_is_not_treated_as_our_order(){
    let mut s=prepared();
    let r=combat_step(&mut s,combat_obs(8,&[(40,actor(0.0,0.0,f::Order::Idle))]),true);
    let f::Action::Move{point,..}=actions(&r)[0].1 else{panic!("rally move");};
    let r=combat_step(&mut s,combat_obs(10,&[(40,actor(0.0,0.0,
        f::Order::Move(pos(point.x+0.5,point.y))))]),true);
    assert!(actions(&r).is_empty());
    assert_eq!(r.combat_blocks.get(&40),Some(&f::Block::ForeignOrder));
}

#[test]
fn base_loss_samples_residual_order_in_the_same_observation(){
    let mut s=prepared();attack_first(&mut s);
    let mut o=with_probe(9,200);o.production.nexus=None;o.mining.base=None;
    let r=s.step_with_combat(o,pylon(9,1.0,true),gateway(9,1.0,true,false,true,&[40]),
        combat_obs(9,&[(40,actor(4.0,0.0,f::Order::Attack(80)))]),&mut Sink::default()).unwrap();
    assert!(actions(&r).is_empty());
    let m=&s.defense().unwrap().members()[&40];
    assert_eq!(m.residual.unwrap().kind,f::ResidualKind::MatchesLastCall);
    assert_eq!(m.residual.unwrap().frame,9);
    assert_eq!(m.status,f::MemberStatus::Paused(f::Block::BaseUnavailable));
    assert_eq!(s.activity(40),Some(s::Activity::Guard));
}
