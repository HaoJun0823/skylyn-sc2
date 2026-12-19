//! Contract tests for the same match runtime used by the standard SC2 entry.
use skylyn_sc2::match_ai::*;
use std::collections::{BTreeMap,BTreeSet};
fn p(x:f32,y:f32)->Pos{Pos{x,y}}
fn own(kind:Kind,pos:Pos)->Own{Own{kind,pos,ready:true,order:Order::Idle,shield_fraction:None,assigned:0,ideal:0,attackable:BTreeSet::new(),detail:Details{powered:true,weapon_ready:true,..Details::default()}}}
fn cost(m:u32,g:u32,s:u32)->Cost{Cost{minerals:m,gas:g,supply:s}}
fn world(frame:u64)->World{
    World{frame,bank:cost(100,0,4),supply_cap:15,army_supply:0,home:p(20.,20.),
        own:BTreeMap::from([(1,own(Kind::Nexus,p(20.,20.))),(2,own(Kind::Probe,p(21.,20.))),(3,own(Kind::Probe,p(22.,20.)))]),
        enemies:BTreeMap::new(),resources:BTreeMap::new(),upgrades:BTreeSet::new(),scout_points:vec![p(50.,50.)],start_points:vec![],
        expansion_points:vec![p(40.,40.)],visible_points:vec![p(40.,40.)],search_points:vec![],dry_bases:BTreeSet::new(),tech:BTreeMap::new(),
        rules:BTreeMap::from([(Job::Build(Kind::Pylon),cost(100,0,0)),(Job::Train(Kind::Probe),cost(50,0,1)),(Job::Build(Kind::Nexus),cost(400,0,0)),(Job::Research(Upgrade::WarpGate),cost(50,50,0))])}
}
fn plan(w:&World,demands:Vec<Demand>)->Plan{Plan::basic(w.frame,w.home,demands)}
fn build(actor:Tag)->Offer{Offer{job:Job::Build(Kind::Pylon),actor,target:Target::Point(p(24.,24.)),site:Some(p(24.,24.)),cost:cost(100,0,0)}}
fn train()->Offer{Offer{job:Job::Train(Kind::Probe),actor:1,target:Target::None,site:None,cost:cost(50,0,1)}}
#[derive(Default)]
struct Mock { calls:Vec<Intent>, deny:bool }
impl Sink for Mock{fn invoke(&mut self,i:Intent)->bool{self.calls.push(i);!self.deny}}
fn runtime()->Match{Match::new(Authority::FullOwnedParticipant)}
#[test]
fn budget_and_actor_claims_are_shared_across_frames(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    let demands=vec![Demand{job:Job::Build(Kind::Pylon),desired:1},Demand{job:Job::Train(Kind::Probe),desired:5}];
    let r=ai.step(&w,&plan(&w,demands.clone()),&[build(2),build(3),train()],&mut sink).unwrap();
    assert_eq!(r.issued.len(),1);assert_eq!(ai.pending().len(),1);
    assert!(r.settled.is_empty());
    w.frame=2;
    let r=ai.step(&w,&plan(&w,demands.clone()),&[build(2),build(3),train()],&mut sink).unwrap();
    assert!(r.issued.is_empty());
    w.frame=3;w.own.insert(10,own(Kind::Pylon,p(24.,24.)));
    let r=ai.step(&w,&plan(&w,demands),&[train()],&mut sink).unwrap();
    assert!(r.settled.iter().any(|(_,_,s)|*s==State::ObservedWorld));
    assert_eq!(r.issued.len(),1);
    assert!(matches!(r.issued[0].0.action,Action::Macro(o) if o.job==Job::Train(Kind::Probe)));
}
#[test]
fn order_is_evidence_of_queue_not_produced_probe(){
    let mut w=world(1); let mut ai=runtime();let mut sink=Mock::default();
    let demand=vec![Demand{job:Job::Train(Kind::Probe),desired:4}];
    ai.step(&w,&plan(&w,demand.clone()),&[train()],&mut sink).unwrap();
    w.frame=2;w.own.get_mut(&1).unwrap().order=Order::Macro(Job::Train(Kind::Probe),Target::None);
    let r=ai.step(&w,&plan(&w,demand.clone()),&[train()],&mut sink).unwrap();
    assert_eq!(r.settled[0].2,State::ObservedOrder);
    assert_eq!(w.count(Kind::Probe),2);assert_eq!(w.queued(Kind::Probe),1);
    w.frame=3;w.own.get_mut(&1).unwrap().order=Order::Idle;w.own.insert(4,own(Kind::Probe,p(20.,21.)));
    assert_eq!(ai.step(&w,&plan(&w,demand),&[train()],&mut sink).unwrap().issued.len(),1);
}
#[test]
fn repeat_pylon_has_new_task_identity_after_observed_build(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    let first=plan(&w,vec![Demand{job:Job::Build(Kind::Pylon),desired:1}]);
    let first_id=ai.step(&w,&first,&[build(2)],&mut sink).unwrap().issued[0].0.task;
    w.frame=2;w.own.insert(10,own(Kind::Pylon,p(24.,24.)));
    let second=plan(&w,vec![Demand{job:Job::Build(Kind::Pylon),desired:2}]);
    let other=Offer{site:Some(p(30.,30.)),target:Target::Point(p(30.,30.)),..build(3)};
    let r=ai.step(&w,&second,&[other],&mut sink).unwrap();
    assert_eq!(r.settled[0].0,first_id);assert_ne!(r.issued[0].0.task,first_id);
}
#[test]
fn invalid_or_stale_observations_and_unauthorized_offer_do_not_call_sink(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    let invalid=Offer{actor:99,..build(2)};
    let fake=Offer{cost:cost(1,0,0),..build(2)};
    let p0=plan(&w,vec![Demand{job:Job::Build(Kind::Pylon),desired:1}]);
    assert!(ai.step(&w,&p0,&[invalid,fake],&mut sink).unwrap().issued.is_empty());
    assert!(ai.step(&w,&p0,&[build(2)],&mut sink).is_err());
    w.frame=2;
    assert!(ai.step(&w,&p0,&[build(2)],&mut sink).is_err());
    assert!(sink.calls.is_empty());
}
#[test]
fn denied_call_does_not_become_effect_or_hold(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock{deny:true,..Mock::default()};
    let demand=vec![Demand{job:Job::Build(Kind::Pylon),desired:1}];
    let r=ai.step(&w,&plan(&w,demand.clone()),&[build(2)],&mut sink).unwrap();
    assert_eq!(r.settled[0].2,State::NoCall);assert!(ai.pending().is_empty());
    w.frame=2;assert!(ai.step(&w,&plan(&w,demand),&[build(2)],&mut sink).unwrap().issued.is_empty());
}
#[test]
fn full_match_decides_new_demands_and_uses_visible_contacts(){
    let mut w=world(1);let mut ai=runtime();
    assert!(ai.plan(&w).demands.iter().any(|d|d.job==Job::Build(Kind::Pylon)));
    w.frame=7000;w.bank=cost(500,200,20);w.supply_cap=50;
    for i in 10..32 {w.own.insert(i,own(Kind::Probe,p(20.,21.)));}
    for i in 40..50 {w.own.insert(i,own(Kind::Stalker,p(22.,21.)));}
    w.own.insert(50,own(Kind::Pylon,p(24.,24.)));
    w.own.insert(51,own(Kind::Gateway,p(26.,24.)));
    w.own.insert(52,own(Kind::CyberneticsCore,p(28.,24.)));
    let p0=ai.plan(&w);assert!(p0.demands.iter().any(|d|d.job==Job::Build(Kind::Nexus)));
    assert!(p0.demands.iter().any(|d|d.job==Job::Research(Upgrade::WarpGate)));
    assert!(matches!(p0.army,Goal::Attack(_)));
    w.frame+=8;w.enemies.insert(99,Enemy{pos:p(24.,20.),structure:false,worker:false,detail:EnemyDetails{armed:true,..EnemyDetails::default()}});
    let p1=ai.plan(&w);assert_eq!(p1.defense,Some(w.home));assert!(p1.defense_quota>0);
}
#[test]
fn gathering_and_combat_share_one_actor_intent_per_frame(){
    let mut w=world(1);w.resources.insert(100,Resource{pos:p(21.,21.),gas:false,ideal:2,assigned:0});
    let mut soldier=own(Kind::Stalker,p(23.,20.));soldier.attackable.insert(200);
    w.own.insert(10,soldier);w.enemies.insert(200,Enemy{pos:p(31.,20.),structure:false,worker:false,detail:EnemyDetails{armed:true,..EnemyDetails::default()}});
    let mut ai=runtime();let mut sink=Mock::default();
    let mut p0=plan(&w,vec![Demand{job:Job::Build(Kind::Pylon),desired:1}]);p0.army=Goal::Attack(p(31.,20.));
    let r=ai.step(&w,&p0,&[build(2)],&mut sink).unwrap();
    let tags:BTreeSet<_>=r.issued.iter().map(|(i,_)|i.actor).collect();
    assert_eq!(tags.len(),r.issued.len());
    assert!(r.issued.iter().any(|(i,_)|i.actor==3 && i.action==Action::Gather(100)));
    assert!(r.issued.iter().any(|(i,_)|i.actor==10 && i.action==Action::Attack(Target::Unit(200))));
}

#[test]
fn tech_and_upgrade_prerequisites_are_not_optional(){
    let mut w=world(1);
    let j=Job::Train(Kind::Carrier);w.rules.insert(j,cost(350,250,6));
    w.tech.insert(j,vec![Kind::Stargate,Kind::FleetBeacon]);
    w.own.insert(10,own(Kind::Stargate,p(23.,23.)));
    assert!(!w.ready_for(j));
    w.own.insert(11,own(Kind::FleetBeacon,p(25.,25.)));
    assert!(w.ready_for(j));
    let j=Job::Research(Upgrade::GroundWeapons2);w.rules.insert(j,cost(150,150,0));
    assert!(!w.ready_for(j));w.upgrades.insert(Upgrade::GroundWeapons1);assert!(w.ready_for(j));
}
#[test]
fn fog_memory_is_positional_and_expires_on_visible_empty_site(){
    let mut w=world(1);let mut director=Director::default();
    w.enemies.insert(200,Enemy{pos:p(50.,50.),structure:true,worker:false,detail:EnemyDetails::default()});
    director.decide(&w);assert_eq!(director.knowledge.structures().count(),1);
    w.frame=8;w.enemies.clear();director.decide(&w);assert_eq!(director.knowledge.structures().count(),1);
    w.frame=16;w.visible_points.push(p(50.,50.));director.decide(&w);assert_eq!(director.knowledge.structures().count(),0);
}
#[test]
fn merge_claims_both_actors_until_observed(){
    let mut w=world(1);let j=Job::MergeArchon;w.rules.insert(j,Cost::default());
    w.own.insert(10,own(Kind::DarkTemplar,p(30.,30.)));w.own.insert(11,own(Kind::DarkTemplar,p(31.,30.)));
    let o=Offer{job:j,actor:10,target:Target::Unit(11),site:Some(p(30.5,30.)),cost:Cost::default()};
    let mut ai=runtime();let mut sink=Mock::default();let pl=plan(&w,vec![Demand{job:j,desired:1}]);
    ai.step(&w,&pl,&[o],&mut sink).unwrap();assert_eq!(ai.busy_actors(),BTreeSet::from([10,11]));
    w.frame=8;w.own.remove(&10);w.own.remove(&11);w.own.insert(12,own(Kind::Archon,p(30.5,30.)));
    let r=ai.step(&w,&plan(&w,vec![Demand{job:j,desired:1}]),&[],&mut sink).unwrap();
    assert!(r.settled.iter().any(|(_,_,s)|*s==State::ObservedWorld));assert!(ai.busy_actors().is_empty());
}
#[test]
fn assigned_defenders_scout_and_main_army_remain_disjoint(){
    let mut w=world(1);
    for t in 10..17{w.own.insert(t,own(Kind::Stalker,p(20.+(t-10) as f32,25.)));}
    w.own.insert(20,own(Kind::Observer,p(26.,26.)));
    let mut p0=plan(&w,vec![]);p0.defense=Some(w.home);p0.defense_quota=2;
    p0.scout=Some(p(60.,60.));p0.army=Goal::Attack(p(70.,70.));
    let mut ai=runtime();let mut sink=Mock::default();let r=ai.step(&w,&p0,&[],&mut sink).unwrap();
    assert_eq!(r.assignments.iter().filter(|(_,_,g)|matches!(g,Goal::Defend(_))).count(),2);
    assert_eq!(r.assignments.iter().filter(|(_,_,g)|matches!(g,Goal::Scout(_))).count(),1);
    assert_eq!(r.assignments.iter().map(|(t,_,_)|*t).collect::<BTreeSet<_>>().len(),r.assignments.len());
}
#[test]
fn skill_requires_observed_availability_and_avoids_friendly_splash(){
    let mut w=world(1);let mut caster=own(Kind::HighTemplar,p(40.,40.));caster.detail.skills.insert(Skill::Storm);
    for t in 50..53{w.enemies.insert(t,Enemy{pos:p(46.,40.+(t-50) as f32*0.5),structure:false,worker:false,detail:EnemyDetails{armed:true,..EnemyDetails::default()}});}
    let g=Goal::Attack(p(46.,40.));
    assert!(matches!(skylyn_sc2::match_micro::local_intent(&w,10,&caster,g),Some(Action::Skill(Skill::Storm,_))));
    w.own.insert(12,own(Kind::Zealot,p(46.,40.5)));
    assert!(!matches!(skylyn_sc2::match_micro::local_intent(&w,10,&caster,g),Some(Action::Skill(Skill::Storm,_))));
}

#[test]
fn gas_savings_do_not_freeze_mineral_only_essentials(){
    let mut w=world(1);
    w.own.insert(10,own(Kind::CyberneticsCore,p(24.,24.)));
    w.bank=cost(100,0,4);
    let research=Job::Research(Upgrade::WarpGate);
    let mut pl=plan(&w,vec![Demand{job:research,desired:1},Demand{job:Job::Train(Kind::Probe),desired:4}]);
    pl.save.insert(research);
    let mut ai=runtime(); let mut sink=Mock::default();
    assert_eq!(ai.needs(&w,&pl),vec![research,Job::Train(Kind::Probe)]);
    let r=ai.step(&w,&pl,&[train()],&mut sink).unwrap();
    assert!(r.savings.contains(&research));
    assert!(r.issued.iter().any(|(i,ok)|*ok&&matches!(i.action,Action::Macro(o) if o.job==Job::Train(Kind::Probe))));
}

#[test]
fn mineral_savings_reserve_only_when_explicitly_requested(){
    let w=world(1);
    let expansion=Job::Build(Kind::Nexus);
    let mut pl=plan(&w,vec![Demand{job:expansion,desired:2},Demand{job:Job::Train(Kind::Probe),desired:4}]);
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[train()],&mut sink).unwrap();
    assert!(r.blocked.contains(&expansion));assert!(r.savings.is_empty());
    assert_eq!(r.issued.len(),1);
    pl.save.insert(expansion);
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[train()],&mut sink).unwrap();
    assert_eq!(r.savings,vec![expansion]);assert!(r.issued.is_empty());
}

#[test]
fn isolated_reinforcement_rallies_to_main_cohort(){
    let mut w=world(1);
    for t in 10..14{w.own.insert(t,own(Kind::Stalker,p(50.+(t-10) as f32,50.)));}
    w.own.insert(20,own(Kind::Zealot,p(20.,20.)));
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(80.,80.));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.assignments.iter().any(|(t,_,g)|*t==20 && matches!(g,Goal::Rally(q) if q.dist(p(50.,50.))<5.)));
    assert_eq!(r.assignments.iter().filter(|(_,_,g)|matches!(g,Goal::Attack(_))).count(),4);
}

#[test]
fn denied_spell_does_not_starve_ordinary_movement(){
    let mut w=world(1);
    let mut caster=own(Kind::HighTemplar,p(40.,40.));caster.detail.skills.insert(Skill::Storm);
    w.own.insert(10,caster);
    for t in 50..53{w.enemies.insert(t,Enemy{pos:p(46.,40.+(t-50) as f32*0.5),structure:false,worker:false,detail:EnemyDetails{armed:true,..EnemyDetails::default()}});}
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(60.,40.));
    let mut ai=runtime();let mut sink=Mock{deny:true,..Mock::default()};
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|i.actor==10&&!*ok&&matches!(i.action,Action::Skill(Skill::Storm,_))));
    w.frame=9;pl.based_on=9;sink.deny=false;
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|i.actor==10&&*ok&&matches!(i.action,Action::Move(_))));
}

#[test]
fn permanently_stuck_build_order_cannot_hold_resources_forever(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    let pl=plan(&w,vec![Demand{job:Job::Build(Kind::Pylon),desired:1}]);
    ai.step(&w,&pl,&[build(2)],&mut sink).unwrap();
    w.own.get_mut(&2).unwrap().order=Order::Macro(Job::Build(Kind::Pylon),Target::Point(p(24.,24.)));
    w.frame=2242;
    let r=ai.step(&w,&plan(&w,pl.demands),&[],&mut sink).unwrap();
    assert!(r.settled.iter().any(|(_,_,state)|*state==State::UnconfirmedTimeout));
    assert!(ai.pending().is_empty());
}

#[test]
fn unvisited_public_spawn_is_preferred_over_nearby_generic_scout_point(){
    let mut w=world(1);w.start_points=vec![p(90.,90.)];
    for t in 10..21{w.own.insert(t,own(Kind::Stalker,p(30.,30.)));}
    let mut director=Director::default();
    let pl=director.decide(&w);
    assert_eq!(pl.army,Goal::Attack(p(90.,90.)));
    // A map spawn is an exploration point, never an enemy tag.
    assert_eq!(pl.scout,Some(p(90.,90.)));
}

#[test]
fn scouting_probe_can_recover_to_safety_before_following_old_role(){
    let mut w=world(1);
    w.own.get_mut(&2).unwrap().pos=p(42.,42.);
    w.enemies.insert(100,Enemy{pos:p(44.,42.),structure:false,worker:false,detail:EnemyDetails{armed:true,..EnemyDetails::default()}});
    let mut pl=plan(&w,vec![]);pl.scout=Some(p(50.,50.));pl.expansion=pl.scout;
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.assignments.iter().any(|(t,_,g)|*t==2&&matches!(g,Goal::Retreat(q) if *q==w.home)));
}

#[test]
fn saturated_base_reassigns_worker_to_different_underfilled_base(){
    let mut w=world(1);
    let mut first=own(Kind::Nexus,p(20.,20.));first.assigned=20;first.ideal=16;
    w.own.insert(1,first);
    let mut second=own(Kind::Nexus,p(60.,60.));second.assigned=0;second.ideal=16;
    w.own.insert(5,second);
    w.resources.insert(100,Resource{pos:p(22.,22.),gas:false,ideal:2,assigned:0});
    w.resources.insert(101,Resource{pos:p(62.,62.),gas:false,ideal:2,assigned:0});
    for t in [2,3]{w.own.get_mut(&t).unwrap().order=Order::Gather(100);}
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&plan(&w,vec![]),&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.action==Action::Gather(101)));
}

#[test]
fn visible_expansion_retains_probe_scout_even_with_existing_army(){
    let mut w=world(1);w.own.insert(10,own(Kind::Stalker,p(20.,25.)));
    let site=p(40.,40.);let mut pl=plan(&w,vec![]);pl.scout=Some(site);pl.expansion=Some(site);
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.assignments.iter().any(|(t,_,g)|w.own[t].kind==Kind::Probe&&*g==Goal::Scout(site)));
}

fn hostile(pos:Pos)->Enemy{Enemy{pos,structure:false,worker:false,detail:EnemyDetails{armed:true,..EnemyDetails::default()}}}
fn prism(pos:Pos)->Own{
    let mut a=own(Kind::WarpPrism,pos);a.detail.flying=true;a.detail.cargo_max=Some(8);a.detail.cargo_taken=Some(0);
    a.detail.skills.extend([Skill::PrismLoad,Skill::PrismUnload]);a
}
fn wounded(kind:Kind,pos:Pos)->Own{
    let mut a=own(kind,pos);a.shield_fraction=Some(0.1);a.detail.health=Some(0.5);a.detail.cargo_size=2;a.detail.threats.insert(900);a
}

#[test]
fn hallucination_is_observed_as_temporary_scout_not_real_phoenix(){
    let mut w=world(1);let mut s=own(Kind::Sentry,p(24.,24.));s.detail.skills.insert(Skill::HallucinatePhoenix);
    w.own.insert(10,s);
    let mut pl=plan(&w,vec![]);pl.scout=Some(p(80.,80.));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==10&&i.action==Action::Skill(Skill::HallucinatePhoenix,Target::None)));
    w.frame=9;pl.based_on=9;
    let mut h=own(Kind::HallucinatedPhoenix,p(25.,24.));h.detail.flying=true;w.own.insert(11,h);
    assert_eq!(w.count(Kind::Phoenix),0);assert_eq!(w.ready_army(),1);
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.skill_evidence.contains(&(10,Skill::HallucinatePhoenix,SkillEvidence::StateChanged)));
    assert!(r.assignments.iter().any(|(t,_,g)|*t==11&&*g==Goal::Scout(p(80.,80.))));
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==11&&matches!(i.action,Action::Move(_))));
}

#[test]
fn transport_claim_is_exclusive_and_cargo_evidence_is_identity_based(){
    let mut w=world(1);w.own.insert(10,prism(p(50.,50.)));w.own.insert(11,prism(p(51.,50.)));
    w.own.insert(20,wounded(Kind::Stalker,p(52.,50.)));w.enemies.insert(900,hostile(p(54.,50.)));
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(80.,80.));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert_eq!(r.issued.iter().filter(|(i,ok)|*ok&&matches!(i.action,Action::Skill(Skill::PrismLoad,Target::Unit(20)))).count(),1);
    assert_eq!(r.assignments.iter().filter(|(_,_,g)|matches!(g,Goal::Board(_))).count(),1);
    assert!(ai.macro_busy_actors().contains(&20));
    // Observed order is not confirmed cargo. Keep the same local claim.
    w.frame=9;pl.based_on=9;w.own.get_mut(&10).unwrap().order=Order::Casting(Skill::PrismLoad);
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.skill_evidence.contains(&(10,Skill::PrismLoad,SkillEvidence::OrderObserved)));
    assert!(!r.skill_evidence.contains(&(10,Skill::PrismLoad,SkillEvidence::StateChanged)));
    assert!(!r.issued.iter().any(|(i,_)|i.actor==20));
    // Actual passenger identity, not disappearance, establishes load evidence.
    w.frame=17;pl.based_on=17;w.own.remove(&20);
    let a=w.own.get_mut(&10).unwrap();a.order=Order::Idle;a.detail.cargo.insert(20,Kind::Stalker);a.detail.cargo_taken=Some(2);
    assert_eq!(w.count(Kind::Stalker),1);assert_eq!(w.ready(Kind::Stalker),0);assert_eq!(w.cargo_owner(20),Some(10));
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.skill_evidence.contains(&(10,Skill::PrismLoad,SkillEvidence::StateChanged)));
    assert!(r.assignments.iter().any(|(t,_,g)|*t==10&&matches!(g,Goal::Evacuate(None,_))));
    // Arrive at safe base, unload, then prove the same tag reappeared.
    w.frame=25;pl.based_on=25;w.own.get_mut(&10).unwrap().pos=p(26.,20.);
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==10&&matches!(i.action,Action::Skill(Skill::PrismUnload,_))));
    w.frame=33;pl.based_on=33;
    let a=w.own.get_mut(&10).unwrap();a.detail.cargo.clear();a.detail.cargo_taken=Some(0);
    w.own.insert(20,own(Kind::Stalker,p(26.,21.)));
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.skill_evidence.contains(&(10,Skill::PrismUnload,SkillEvidence::StateChanged)));
}

#[test]
fn duplicate_passenger_is_invalid_and_never_issued(){
    let mut w=world(1);let mut a=prism(p(24.,24.));a.detail.cargo.insert(20,Kind::Stalker);w.own.insert(10,a);
    w.own.insert(20,own(Kind::Stalker,p(24.,25.)));
    let mut ai=runtime();let mut sink=Mock::default();
    assert!(ai.step(&w,&plan(&w,vec![]),&[],&mut sink).is_err());
    assert!(sink.calls.is_empty());
}

#[test]
fn recall_is_group_authorized_only_in_retreat_and_observes_return(){
    let mut w=world(1);w.own.get_mut(&1).unwrap().detail.skills.insert(Skill::MassRecall);
    for t in 10..13{w.own.insert(t,own(Kind::Stalker,p(60.,60.+(t-10) as f32*0.5)));}
    w.enemies.insert(900,hostile(p(65.,60.)));
    let mut pl=plan(&w,vec![]);pl.army=Goal::Retreat(w.home);
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==1&&matches!(i.action,Action::Skill(Skill::MassRecall,_))));
    assert_eq!(r.assignments.iter().filter(|(_,_,g)|matches!(g,Goal::RecallWait(_))).count(),3);
    w.frame=9;pl.based_on=9;w.own.get_mut(&1).unwrap().order=Order::Casting(Skill::MassRecall);
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.skill_evidence.contains(&(1,Skill::MassRecall,SkillEvidence::OrderObserved)));
    assert!(!r.skill_evidence.contains(&(1,Skill::MassRecall,SkillEvidence::StateChanged)));
    w.frame=89;pl.based_on=89;w.own.get_mut(&1).unwrap().order=Order::Idle;
    for t in 10..13{w.own.get_mut(&t).unwrap().pos=p(21.,20.+(t-10) as f32);}
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.skill_evidence.contains(&(1,Skill::MassRecall,SkillEvidence::StateChanged)));
    assert!(!ai.macro_busy_actors().contains(&10));
}

#[test]
fn recall_does_not_hijack_attack_strategy(){
    let mut w=world(1);w.own.get_mut(&1).unwrap().detail.skills.insert(Skill::MassRecall);
    for t in 10..13{w.own.insert(t,own(Kind::Stalker,p(60.,60.)));}
    w.enemies.insert(900,hostile(p(65.,60.)));
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(80.,80.));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(!r.issued.iter().any(|(i,_)|matches!(i.action,Action::Skill(Skill::MassRecall,_))));
}

#[test]
fn nova_is_separate_actor_and_never_steered_into_own_ground_units(){
    let mut w=world(1);let mut d=own(Kind::Disruptor,p(40.,40.));d.detail.skills.insert(Skill::Nova);w.own.insert(10,d);
    for t in 900..903{w.enemies.insert(t,hostile(p(47.,40.+(t-900) as f32*0.5)));}
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(80.,80.));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==10&&matches!(i.action,Action::Skill(Skill::Nova,_))));
    w.frame=9;pl.based_on=9;w.own.insert(11,own(Kind::NovaOrb,p(42.,40.)));
    w.own.insert(12,own(Kind::Zealot,p(47.,40.5)));
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.skill_evidence.contains(&(10,Skill::Nova,SkillEvidence::StateChanged)));
    assert_eq!(w.count(Kind::Disruptor),1);assert_eq!(w.ready_army(),1);
    for (i,_) in r.issued.iter().filter(|(i,_)|i.actor==11) {
        assert!(matches!(i.action,Action::Move(q) if skylyn_sc2::match_special::safe_nova_point(&w,q,11)));
    }
}

#[test]
fn unsafe_shade_is_cancelled_as_own_transient_not_extra_adept(){
    let mut w=world(1);let mut sh=own(Kind::Shade,p(50.,50.));sh.detail.skills.insert(Skill::CancelShade);
    w.own.insert(10,sh);w.enemies.insert(900,hostile(p(52.,50.)));
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(70.,70.));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert_eq!(w.count(Kind::Adept),0);
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==10&&i.action==Action::Skill(Skill::CancelShade,Target::None)));
}

#[test]
fn manual_interceptor_rearm_uses_same_paid_macro_ledger(){
    let mut w=world(1);w.own.insert(10,own(Kind::Carrier,p(25.,25.)));
    let j=Job::RearmCarrier;w.rules.insert(j,cost(15,0,0));
    let mut ai=runtime();let mut sink=Mock::default();
    let pl=plan(&w,vec![Demand{job:Job::Build(Kind::Pylon),desired:1},Demand{job:j,desired:1}]);
    let rearm=Offer{job:j,actor:10,target:Target::None,site:None,cost:cost(15,0,0)};
    let r=ai.step(&w,&pl,&[build(2),rearm],&mut sink).unwrap();
    assert!(r.blocked.contains(&j));assert!(!r.issued.iter().any(|(i,_)|matches!(i.action,Action::Macro(o) if o.job==j)));
    w.frame=9;w.own.insert(99,own(Kind::Pylon,p(24.,24.)));
    let r=ai.step(&w,&plan(&w,vec![Demand{job:j,desired:1}]),&[rearm],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&matches!(i.action,Action::Macro(o) if o.job==j)));
    assert!(ai.pending().values().any(|t|t.offer.job==j));
}

#[test]
fn battery_overcharge_is_targeted_only_to_actual_owned_battery(){
    let mut w=world(1);w.own.get_mut(&1).unwrap().detail.skills.insert(Skill::BatteryOvercharge);
    w.own.insert(10,own(Kind::ShieldBattery,p(24.,24.)));w.enemies.insert(900,hostile(p(28.,24.)));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&plan(&w,vec![]),&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==1&&i.action==Action::Skill(Skill::BatteryOvercharge,Target::Unit(10))));
}

#[test]
fn demand_identity_survives_pause_and_train_warp_transition(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    w.rules.insert(Job::Train(Kind::Zealot),cost(100,0,2));
    w.rules.insert(Job::Warp(Kind::Zealot),cost(100,0,2));
    let j=Job::Train(Kind::Zealot);
    ai.step(&w,&plan(&w,vec![Demand{job:j,desired:3}]),&[],&mut sink).unwrap();
    let id=ai.commitments()[&j].id;
    w.frame=9;ai.step(&w,&plan(&w,vec![]),&[],&mut sink).unwrap();
    assert_eq!(ai.commitments()[&j].state,CommitmentState::Paused);
    w.frame=17;w.upgrades.insert(Upgrade::WarpGate);
    ai.step(&w,&plan(&w,vec![Demand{job:Job::Warp(Kind::Zealot),desired:4}]),&[],&mut sink).unwrap();
    assert_eq!(ai.commitments()[&j].id,id);
    assert_eq!(ai.commitments()[&j].desired,4);
    assert_eq!(ai.commitments()[&j].state,CommitmentState::Open);
}

#[test]
fn accepted_queue_ends_without_claiming_unit_creation(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    let j=Job::Train(Kind::Probe);let demand=vec![Demand{job:j,desired:3}];
    let r=ai.step(&w,&plan(&w,demand.clone()),&[train()],&mut sink).unwrap();
    let (attempt,commitment)=r.macro_links[0];assert_ne!(attempt,commitment);
    assert_eq!(ai.commitments()[&j].observed,2);
    w.frame=9;w.own.get_mut(&1).unwrap().order=Order::Macro(j,Target::None);
    let r=ai.step(&w,&plan(&w,demand.clone()),&[],&mut sink).unwrap();
    assert_eq!(r.order_progress,vec![(attempt,commitment,j,OrderProgress::QueueObserved)]);
    assert_eq!(ai.accepted_count(),1);assert!(ai.pending().is_empty());
    w.frame=17;w.own.get_mut(&1).unwrap().order=Order::Idle;
    w.own.insert(5,own(Kind::Probe,p(21.,21.)));
    let r=ai.step(&w,&plan(&w,demand),&[],&mut sink).unwrap();
    assert_eq!(r.order_progress,vec![(attempt,commitment,j,OrderProgress::OrderEndedUnconfirmed)]);
    assert_eq!(ai.commitments()[&j].observed,3);
    assert_eq!(ai.accepted_count(),0);
}

#[test]
fn research_queue_can_observe_later_upgrade(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    let j=Job::Research(Upgrade::WarpGate);w.bank=cost(100,100,4);
    w.own.insert(10,own(Kind::CyberneticsCore,p(24.,24.)));
    let offer=Offer{job:j,actor:10,target:Target::None,site:None,cost:cost(50,50,0)};
    let demand=vec![Demand{job:j,desired:1}];
    let r=ai.step(&w,&plan(&w,demand.clone()),&[offer],&mut sink).unwrap();
    let (attempt,commitment)=r.macro_links[0];
    w.frame=9;w.own.get_mut(&10).unwrap().order=Order::Macro(j,Target::None);
    ai.step(&w,&plan(&w,demand.clone()),&[],&mut sink).unwrap();
    w.frame=17;w.upgrades.insert(Upgrade::WarpGate);w.own.get_mut(&10).unwrap().order=Order::Idle;
    let r=ai.step(&w,&plan(&w,demand),&[],&mut sink).unwrap();
    assert_eq!(r.order_progress,vec![(attempt,commitment,j,OrderProgress::UpgradeObserved)]);
}

#[test]
fn actor_macro_claim_explicitly_releases_previous_local_assignment(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&plan(&w,vec![]),&[],&mut sink).unwrap();
    let (_,id,_)=r.assignments.iter().find(|(tag,_,_)|*tag==2).copied().unwrap();
    w.frame=9;
    let r=ai.step(&w,&plan(&w,vec![Demand{job:Job::Build(Kind::Pylon),desired:1}]),&[build(2)],&mut sink).unwrap();
    assert!(r.releases.contains(&(2,id,ReleaseReason::MacroClaim)));
    assert!(!r.assignments.iter().any(|(tag,_,_)|*tag==2));
}

#[test]
fn expansion_deferral_rotates_and_later_reconsiders_instead_of_blacklisting(){
    let mut w=world(100);let mut d=Director::default();
    w.bank=cost(600,0,20);
    for i in 10..32{w.own.insert(i,own(Kind::Probe,p(20.,21.)));}
    let a=p(40.,40.);let b=p(70.,70.);
    w.expansion_points=vec![a,b];w.visible_points=vec![a,b];
    assert_eq!(d.decide(&w).expansion,Some(a));
    for frame in (100..=772).step_by(8){d.note_expansion(frame,a,true);}
    w.frame=780;assert_eq!(d.decide(&w).expansion,Some(b));
    w.frame=3100;assert_eq!(d.decide(&w).expansion,Some(a));
}

#[test]
fn brief_clear_observation_does_not_immediately_cancel_defense(){
    let mut w=world(100);let mut d=Director::default();
    for i in 10..22{w.own.insert(i,own(Kind::Stalker,p(21.,21.)));}
    w.enemies.insert(99,hostile(p(22.,22.)));w.enemies.insert(100,hostile(p(23.,22.)));
    assert_eq!(d.decide(&w).phase,Phase::Stabilize);
    w.frame=108;w.enemies.clear();
    assert_eq!(d.decide(&w).phase,Phase::Stabilize);
    w.frame=332;assert_eq!(d.decide(&w).phase,Phase::Assault);
}

#[test]
fn sustained_dry_base_requests_replacement_without_counting_old_nexus_as_gone(){
    let mut w=world(100);let mut d=Director::default();
    w.bank=cost(500,0,20);w.dry_bases.insert(1);
    let p0=d.decide(&w);assert_eq!(p0.dry_confirmed,0);assert!(p0.expansion.is_none());
    w.frame=324;let p1=d.decide(&w);assert_eq!(p1.dry_confirmed,1);
    assert_eq!(w.count(Kind::Nexus),1);
    assert!(p1.demands.iter().any(|x|x.job==Job::Build(Kind::Nexus)&&x.desired==2));
    w.frame=332;w.dry_bases.clear();assert_eq!(d.decide(&w).dry_confirmed,0);
}

#[test]
fn current_air_response_persists_briefly_and_prioritizes_anti_air(){
    let mut w=world(100);let mut d=Director::default();
    w.rules.insert(Job::Train(Kind::Stalker),cost(125,50,2));w.rules.insert(Job::Train(Kind::Zealot),cost(100,0,2));
    w.own.insert(10,own(Kind::CyberneticsCore,p(24.,24.)));
    w.own.insert(11,own(Kind::Gateway,p(26.,24.)));
    for t in 90..94{let mut e=hostile(p(70.,70.));e.detail.flying=true;w.enemies.insert(t,e);}
    let p0=d.decide(&w);assert_eq!(p0.air_pressure,4);
    let stalker=p0.demands.iter().position(|x|x.job==Job::Train(Kind::Stalker)).unwrap();
    let zealot=p0.demands.iter().position(|x|x.job==Job::Train(Kind::Zealot)).unwrap();assert!(stalker<zealot);
    w.frame=108;w.enemies.clear();assert_eq!(d.decide(&w).air_pressure,4);
    w.frame=772;assert_eq!(d.decide(&w).air_pressure,0);
}

#[test]
fn roster_reduction_triggers_recovery_even_when_many_fighters_remain(){
    let mut w=world(100);let mut d=Director::default();
    for t in 10..30{w.own.insert(t,own(Kind::Stalker,p(30.,30.)));}
    assert_eq!(d.decide(&w).phase,Phase::Assault);
    for t in 10..19{w.own.remove(&t);}
    w.frame=108;let p1=d.decide(&w);
    assert_eq!(w.ready_army(),11);assert_eq!(p1.phase,Phase::Recover);assert_eq!(p1.army,Goal::Retreat(w.home));
    for t in 10..19{w.own.insert(t,own(Kind::Stalker,p(30.,30.)));}
    w.frame=116;assert_eq!(d.decide(&w).phase,Phase::Recover);
    w.frame=1228;assert_eq!(d.decide(&w).phase,Phase::Assault);
}

#[test]
fn diffuse_force_musters_and_supports_behind_observed_cohort(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    for t in 10..18{w.own.insert(t,own(Kind::Stalker,p(25.+((t-10)%4) as f32*20.,25.+((t-10)/4) as f32*25.)));}
    w.own.insert(30,own(Kind::HighTemplar,p(20.,20.)));
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(100.,100.));
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    let c=r.cohesion.unwrap();assert!(c.assembling);assert_eq!(c.quorum,4);
    assert!(r.assignments.iter().filter(|(tag,_,_)|*tag>=10&&*tag<=30).all(|(_,_,g)|matches!(g,Goal::Rally(_))));
    for t in 10..18{w.own.get_mut(&t).unwrap().pos=p(60.,60.);}
    w.frame=9;pl.based_on=9;let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(!r.cohesion.unwrap().assembling);
    assert_eq!(r.assignments.iter().filter(|(_,_,g)|matches!(g,Goal::Attack(_))).count(),8);
}

#[test]
fn defense_selects_air_capability_over_closer_ground_only_units(){
    let mut w=world(1);let mut ai=runtime();let mut sink=Mock::default();
    w.own.insert(10,own(Kind::Zealot,p(21.,20.)));
    w.own.insert(11,own(Kind::Stalker,p(35.,20.)));
    let mut e=hostile(p(24.,20.));e.detail.flying=true;w.enemies.insert(99,e);
    let mut pl=plan(&w,vec![]);pl.defense=Some(w.home);pl.defense_quota=1;
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.assignments.iter().any(|(t,_,g)|*t==11&&matches!(g,Goal::Defend(_))));
    assert!(!r.assignments.iter().any(|(t,_,g)|*t==10&&matches!(g,Goal::Defend(_))));
}

#[test]
fn sweep_advances_on_exact_visibility_then_interrupts_for_real_structure(){
    let mut w=world(1);let mut d=Director::default();
    let a=p(60.,60.);let b=p(80.,80.);
    w.scout_points.clear();w.search_points=vec![a,b];
    for t in 10..22{w.own.insert(t,own(Kind::Stalker,p(30.,30.)));}
    let p0=d.decide(&w);assert_eq!(p0.phase,Phase::Sweep);assert_eq!(p0.objective,ObjectiveEvidence::MapSweep);assert_eq!(p0.army,Goal::Attack(a));
    // Near a visible cell is NOT the same as an exactly observed search site.
    w.frame=9;w.visible_points.push(p(61.,60.));assert_eq!(d.decide(&w).army,Goal::Attack(a));
    w.frame=17;w.visible_points.push(a);assert_eq!(d.decide(&w).army,Goal::Attack(b));
    w.frame=25;let q=p(70.,90.);w.enemies.insert(55,Enemy{pos:q,structure:true,worker:false,detail:EnemyDetails::default()});
    let p3=d.decide(&w);assert_eq!(p3.army,Goal::Attack(q));assert_eq!(p3.objective,ObjectiveEvidence::VisibleStructure);
    w.frame=33;w.enemies.clear();assert_eq!(d.decide(&w).objective,ObjectiveEvidence::RememberedStructure);
    w.frame=41;w.visible_points.push(q);assert_eq!(d.decide(&w).objective,ObjectiveEvidence::MapSweep);
}

#[test]
fn stalled_search_site_is_deferred_not_declared_cleared(){
    let mut w=world(1);let mut d=Director::default();let a=p(60.,60.);let b=p(80.,80.);
    w.scout_points.clear();w.search_points=vec![a,b];
    for t in 10..22{w.own.insert(t,own(Kind::Stalker,p(30.,30.)));}
    assert_eq!(d.decide(&w).army,Goal::Attack(a));
    w.frame=9;assert_eq!(d.decide(&w).army,Goal::Attack(a));
    w.frame=1129;assert_eq!(d.decide(&w).army,Goal::Attack(b));
    assert_eq!(d.knowledge.last_visit(a),None);
}

#[test]
fn rally_actor_holds_at_anchor_instead_of_chasing_previous_order(){
    let mut w=world(1);let mut actor=own(Kind::Stalker,p(50.,50.));
    actor.order=Order::Attack(Target::Point(p(80.,80.)));
    w.own.insert(10,actor.clone());
    assert_eq!(skylyn_sc2::match_micro::local_intent(&w,10,&actor,Goal::Rally(actor.pos)),Some(Action::Hold));
}
