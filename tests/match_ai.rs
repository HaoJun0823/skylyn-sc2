//! Contract tests for the same match runtime used by the standard SC2 entry.
use skylyn_sc2::match_ai::*;
use std::collections::{BTreeMap,BTreeSet};
fn p(x:f32,y:f32)->Pos{Pos{x,y}}
fn own(kind:Kind,pos:Pos)->Own{Own{kind,pos,ready:true,order:Order::Idle,shield_fraction:None,assigned:0,ideal:0,attackable:BTreeSet::new(),detail:Details{powered:true,weapon_ready:true,..Details::default()}}}
fn cost(m:u32,g:u32,s:u32)->Cost{Cost{minerals:m,gas:g,supply:s}}
fn world(frame:u64)->World{
    World{frame,terrain:Default::default(),site_surveys:vec![],combat:Default::default(),economy:Default::default(),bank:cost(100,0,4),supply_cap:15,army_supply:0,home:p(20.,20.),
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
    let mut w=world(1);w.resources.insert(100,Resource{pos:p(21.,21.),gas:false,ideal:2,assigned:0,remaining:None});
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
    w.resources.insert(100,Resource{pos:p(22.,22.),gas:false,ideal:2,assigned:0,remaining:None});
    w.resources.insert(101,Resource{pos:p(62.,62.),gas:false,ideal:2,assigned:0,remaining:None});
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

#[test]
fn rc5_growth_policy_retains_fourth_mineral_line_through_losses(){
    let mut w=world(100);
    w.own.insert(5,own(Kind::Nexus,p(40.,40.)));w.own.insert(6,own(Kind::Nexus,p(60.,60.)));
    for tag in [1,5,6]{w.own.get_mut(&tag).unwrap().ideal=16;}
    for tag in 100..158{w.own.insert(tag,own(Kind::Probe,p(21.,21.)));}
    for tag in 200..206{w.own.insert(tag,own(Kind::Stalker,p(22.,22.)));}
    w.expansion_points=vec![p(40.,40.),p(60.,60.),p(80.,80.),p(100.,100.)];
    w.visible_points=vec![p(80.,80.)];w.bank=cost(500,700,20);
    let mut d=Director::default();
    let first=d.decide(&w);
    assert_eq!(first.productive_target,4);assert_eq!(first.expansion,Some(p(80.,80.)));
    for t in 200..206{w.own.remove(&t);}
    w.frame+=8;
    assert_eq!(d.decide(&w).productive_target,4);
}
#[test]
fn rc5_surplus_gas_policy_and_safe_reallocation_share_real_slots(){
    let mut w=world(100);
    w.bank=cost(50,900,20);
    w.own.insert(5,own(Kind::Nexus,p(40.,40.)));w.own.get_mut(&5).unwrap().ideal=16;
    w.own.insert(7,own(Kind::CyberneticsCore,p(24.,24.)));
    w.resources.insert(100,Resource{pos:p(23.,20.),gas:true,ideal:3,assigned:3,remaining:None});
    w.resources.insert(101,Resource{pos:p(25.,20.),gas:true,ideal:3,assigned:3,remaining:None});
    w.resources.insert(102,Resource{pos:p(41.,40.),gas:false,ideal:2,assigned:0,remaining:None});
    w.own.get_mut(&2).unwrap().order=Order::Gather(100);
    w.own.get_mut(&3).unwrap().order=Order::Gather(101);
    let mut d=Director::default();let policy=d.decide(&w);
    assert_eq!(policy.economy.gas_workers,Some(4));
    let mut ai=runtime();let mut sink=Mock::default();let mut pl=plan(&w,vec![]);
    pl.economy=policy.economy;
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert_eq!(r.mineral_transfers,2);
    assert_eq!(r.issued.iter().filter(|(i,_)|i.action==Action::Gather(102)).count(),2);
}
#[test]
fn rc5_no_gas_release_without_safe_available_mineral_slot(){
    let mut w=world(100);w.resources.insert(100,Resource{pos:p(23.,20.),gas:true,ideal:3,assigned:3,remaining:None});
    w.own.get_mut(&2).unwrap().order=Order::Gather(100);
    let mut pl=plan(&w,vec![]);pl.economy.gas_workers=Some(1);
    let mut ai=runtime();let mut sink=Mock::default();
    assert_eq!(ai.step(&w,&pl,&[],&mut sink).unwrap().mineral_transfers,0);
}
#[test]
fn rc5_income_unknown_or_reset_is_not_synthetic_income(){
    let mut w=world(8);let mut t=skylyn_sc2::match_economy::IncomeTracker::default();
    assert_eq!(t.observe(&w),None);
    w.economy.collected=Some((100,0));assert_eq!(t.observe(&w),None);
    w.frame=232;w.economy.collected=Some((200,50));assert_eq!(t.observe(&w),Some((600,300)));
    w.frame=240;w.economy.collected=Some((0,0));assert_eq!(t.observe(&w),None);
}
#[test]
fn rc5_visible_composition_changes_shared_investment_policy(){
    use skylyn_sc2::match_economy::TechFocus;
    let mut w=world(100);
    w.own.insert(5,own(Kind::Nexus,p(40.,40.)));w.own.insert(6,own(Kind::CyberneticsCore,p(25.,25.)));
    for tag in 200..208{w.own.insert(tag,own(Kind::Stalker,p(22.,22.)));}
    w.rules.insert(Job::Build(Kind::RoboticsFacility),cost(200,100,0));
    w.rules.insert(Job::Build(Kind::Stargate),cost(150,150,0));
    w.rules.insert(Job::Build(Kind::TwilightCouncil),cost(150,100,0));
    w.bank=cost(600,500,20);
    let mut d=Director::default();
    for tag in 300..304{let mut e=hostile(p(80.,80.));e.detail.armored=true;e.detail.kind=Some(Kind::Stalker);w.enemies.insert(tag,e);}
    let ground=d.decide(&w);
    assert_eq!(ground.economy.focus,TechFocus::Robotics);
    assert_eq!(ground.economy.investment,Some(Job::Build(Kind::RoboticsFacility)));
    w.frame+=8;
    for e in w.enemies.values_mut(){e.detail.flying=true;e.detail.kind=Some(Kind::VoidRay);}
    let air=d.decide(&w);
    assert_eq!(air.economy.focus,TechFocus::Air);
    assert_eq!(air.economy.investment,Some(Job::Build(Kind::Stargate)));
}
#[test]
fn rc5_expansion_project_distinguishes_requested_ready_and_staffed(){
    let mut w=world(100);w.bank=cost(500,0,20);
    let site=p(40.,40.);let job=Job::Build(Kind::Nexus);
    let mut pl=plan(&w,vec![Demand{job,desired:2}]);pl.expansion=Some(site);
    let offer=Offer{job,actor:2,target:Target::Point(site),site:Some(site),cost:cost(400,0,0)};
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[offer],&mut sink).unwrap();
    let project=r.expansion_events[0];assert_eq!(project.state,ExpansionState::AwaitingEvidence);
    w.frame+=8;let mut n=own(Kind::Nexus,site);n.ready=false;w.own.insert(10,n);
    let r=ai.step(&w,&plan(&w,vec![]),&[],&mut sink).unwrap();
    assert_eq!(r.expansion_events[0].state,ExpansionState::Observed);
    w.frame+=8;w.own.get_mut(&10).unwrap().ready=true;
    let r=ai.step(&w,&plan(&w,vec![]),&[],&mut sink).unwrap();
    assert_eq!(r.expansion_events[0].id,project.id);assert_eq!(r.expansion_events[0].state,ExpansionState::Ready);
    w.frame+=8;w.own.get_mut(&10).unwrap().assigned=1;w.resources.insert(100,Resource{pos:p(42.,40.),gas:false,ideal:2,assigned:1,remaining:None});
    let r=ai.step(&w,&plan(&w,vec![]),&[],&mut sink).unwrap();
    assert_eq!(r.expansion_events[0].state,ExpansionState::Staffed);
}
#[test]
fn rc5_ranged_actor_uses_cooldown_to_reduce_visible_exposure(){
    let mut w=world(100);let mut a=own(Kind::Stalker,p(30.,30.));
    a.detail.ground_range=6.0;a.detail.weapon_ready=false;a.detail.in_range.insert(99);a.attackable.insert(99);
    let mut e=hostile(p(33.,30.));e.detail.ground_range=5.0;w.enemies.insert(99,e);
    let goal=Goal::Attack(p(50.,30.));
    assert!(matches!(skylyn_sc2::match_micro::local_intent(&w,9,&a,goal),Some(Action::Move(q)) if q.dist(e.pos)>a.pos.dist(e.pos)));
    a.detail.weapon_ready=true;
    assert_eq!(skylyn_sc2::match_micro::local_intent(&w,9,&a,goal),Some(Action::Attack(Target::Unit(99))));
}

#[test]
fn rc5_area_conflict_does_not_make_l2_choose_the_replacement_action(){
    let mut w=world(100);
    for tag in [10,11]{
        let mut caster=own(Kind::HighTemplar,p(40.,40.));caster.detail.skills.insert(Skill::Storm);w.own.insert(tag,caster);
    }
    for t in 50..53{w.enemies.insert(t,hostile(p(46.,40.+(t-50) as f32*0.5)));}
    let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(46.,40.));
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert_eq!(r.issued.iter().filter(|(i,called)|*called&&matches!(i.action,Action::Skill(Skill::Storm,_))).count(),1);
    assert_eq!(r.area_conflicts,1);
}
#[test]
fn rc5_same_band_recurring_cheap_job_cannot_always_precede_an_older_job(){
    let mut w=world(100);let mut ai=runtime();let mut sink=Mock::default();
    let pylon=Job::Build(Kind::Pylon);let probe=Job::Train(Kind::Probe);
    let make_plan=|w:&World|{
        let mut pl=plan(w,vec![Demand{job:pylon,desired:3},Demand{job:probe,desired:3}]);
        pl.priority.insert(pylon,10);pl.priority.insert(probe,10);pl
    };
    ai.step(&w,&make_plan(&w),&[build(2),train()],&mut sink).unwrap();
    w.frame=108;w.own.insert(10,own(Kind::Pylon,p(24.,24.)));
    let b=Offer{target:Target::Point(p(30.,30.)),site:Some(p(30.,30.)),..build(3)};
    ai.step(&w,&make_plan(&w),&[b,train()],&mut sink).unwrap();
    w.frame=116;w.own.insert(11,own(Kind::Pylon,p(30.,30.)));
    let b=Offer{target:Target::Point(p(35.,35.)),site:Some(p(35.,35.)),..build(2)};
    let r=ai.step(&w,&make_plan(&w),&[b,train()],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&matches!(i.action,Action::Macro(o) if o.job==probe)));
}

// Synthetic public-rule fixtures: deliberately simplified nominal damage,
// costs and duration for architecture contracts, not balance assertions.
fn rc6_world()->World{
    use skylyn_sc2::match_composition as c;
    let mut w=world(100);
    w.bank=cost(1200,800,24);w.supply_cap=120;w.army_supply=12;
    w.own.insert(5,own(Kind::Nexus,p(40.,40.)));
    w.own.insert(6,own(Kind::Pylon,p(24.,24.)));
    w.own.insert(7,own(Kind::Gateway,p(25.,24.)));
    w.own.insert(8,own(Kind::CyberneticsCore,p(26.,24.)));
    for tag in 200..206{w.own.insert(tag,own(Kind::Stalker,p(25.,25.)));}
    for (j,m,g,s,req) in [
        (Job::Build(Kind::Pylon),100,0,0,vec![]),
        (Job::Build(Kind::Gateway),150,0,0,vec![Kind::Pylon]),
        (Job::Build(Kind::CyberneticsCore),150,0,0,vec![Kind::Gateway]),
        (Job::Build(Kind::RoboticsFacility),200,100,0,vec![Kind::CyberneticsCore]),
        (Job::Build(Kind::RoboticsBay),150,150,0,vec![Kind::RoboticsFacility]),
        (Job::Build(Kind::Stargate),150,150,0,vec![Kind::CyberneticsCore]),
        (Job::Train(Kind::Zealot),100,0,2,vec![Kind::Gateway]),
        (Job::Train(Kind::Stalker),125,50,2,vec![Kind::Gateway,Kind::CyberneticsCore]),
        (Job::Train(Kind::Immortal),250,100,4,vec![Kind::RoboticsFacility]),
        (Job::Train(Kind::Colossus),300,200,6,vec![Kind::RoboticsFacility,Kind::RoboticsBay]),
        (Job::Train(Kind::Phoenix),150,100,2,vec![Kind::Stargate]),
        (Job::Warp(Kind::Stalker),125,50,2,vec![Kind::Gateway,Kind::CyberneticsCore]),
    ]{
        w.rules.insert(j,cost(m,g,s));w.tech.insert(j,req);
        std::sync::Arc::make_mut(&mut w.combat).duration.insert(j,100);
    }
    for (k,domain,damage,bonus) in [
        (Kind::Zealot,c::Domain::Ground,10,vec![]),
        (Kind::Stalker,c::Domain::Any,12,vec![(c::ARMORED,5)]),
        (Kind::Immortal,c::Domain::Ground,20,vec![(c::ARMORED,45)]),
        (Kind::Colossus,c::Domain::Ground,14,vec![(c::LIGHT,8)]),
        (Kind::Phoenix,c::Domain::Air,50,vec![(c::LIGHT,5)]),
    ]{
        std::sync::Arc::make_mut(&mut w.combat).units.insert(k,c::UnitFact{attributes:0,speed:3.0,
            weapons:vec![c::WeaponFact{domain,damage,attacks:1,cooldown:1.0,range:5.0,bonuses:bonus}]});
    }
    w
}
#[test]
fn rc6_nominal_weapon_model_uses_native_target_domains_and_bonus(){
    use skylyn_sc2::match_composition as c;
    let w=rc6_world();
    let armored=c::Signature{kind:Some(Kind::Stalker),air:false,attributes:c::ARMORED};
    let light=c::Signature{kind:Some(Kind::Zealot),air:false,attributes:c::LIGHT};
    let air=c::Signature{kind:Some(Kind::Phoenix),air:true,attributes:c::LIGHT};
    assert!(c::weapon_value(&w.combat,Kind::Immortal,armored)>c::weapon_value(&w.combat,Kind::Immortal,light));
    assert_eq!(c::weapon_value(&w.combat,Kind::Immortal,air),Some(0.0));
    assert!(c::weapon_value(&w.combat,Kind::Phoenix,c::Signature{kind:Some(Kind::Colossus),air:false,attributes:c::ARMORED}).unwrap()>0.0);
    assert_eq!(c::weapon_value(&w.combat,Kind::Other,air),None);
}
#[test]
fn rc6_stale_contacts_are_decay_estimates_not_current_coverage(){
    use skylyn_sc2::match_composition as c;
    let mut w=rc6_world();let mut mem=c::CompositionMemory::default();
    let mut e=hostile(p(90.,90.));e.detail.kind=Some(Kind::Phoenix);e.detail.flying=true;
    w.enemies.insert(55,e);
    let m=mem.observe(&w);assert_eq!(m.current_count,1);assert_eq!(m.stale_count,0);
    assert_eq!(c::current_coverage(&w,&m),Some(100));
    w.enemies.clear();w.frame+=224;
    let m=mem.observe(&w);assert_eq!(m.current_count,0);assert_eq!(m.stale_count,1);
    assert!(m.air_weight>0&&m.air_weight<100);assert_eq!(c::current_coverage(&w,&m),None);
    w.frame+=900;assert_eq!(mem.observe(&w).air_weight,0);
}
#[test]
fn rc6_tech_route_builds_only_reachable_dependencies_and_waits_for_ready(){
    use skylyn_sc2::match_composition as c;
    let mut w=rc6_world();let job=Job::Train(Kind::Colossus);
    let r=c::route(&w,job);assert!(r.possible);
    assert_eq!(r.next,Some(Job::Build(Kind::RoboticsFacility)));assert_eq!(r.cost.minerals,650);
    let mut n=own(Kind::RoboticsFacility,p(28.,28.));n.ready=false;w.own.insert(10,n);
    let r=c::route(&w,job);assert!(r.possible&&r.waiting);assert_eq!(r.next,None);
    assert_eq!(r.cost.minerals,450);
    w.own.get_mut(&10).unwrap().ready=true;
    assert_eq!(c::route(&w,job).next,Some(Job::Build(Kind::RoboticsBay)));
    w.own.insert(11,own(Kind::RoboticsBay,p(29.,28.)));
    assert_eq!(c::route(&w,job).next,Some(job));
}
#[test]
fn rc6_unknown_or_cyclic_prerequisite_fails_closed(){
    use skylyn_sc2::match_composition as c;
    let mut w=rc6_world();let job=Job::Train(Kind::Colossus);
    w.tech.insert(Job::Build(Kind::RoboticsFacility),vec![Kind::RoboticsBay]);
    assert!(!c::route(&w,job).possible);
    w.tech.insert(Job::Build(Kind::RoboticsFacility),vec![Kind::Other]);
    assert!(!c::route(&w,job).possible);
    w.tech.remove(&Job::Build(Kind::RoboticsFacility));
    assert!(!c::route(&w,job).possible);
}
#[test]
fn rc6_full_director_uses_different_investment_frontiers_and_bounded_wave(){
    let mut w=rc6_world();
    for tag in 300..308{
        let mut e=hostile(p(90.,90.));e.detail.kind=Some(Kind::Stalker);e.detail.armored=true;
        w.enemies.insert(tag,e);
    }
    let ground=Director::default().decide(&w);
    assert!(ground.composition.active);
    assert_eq!(ground.composition.specialist,Some(Kind::Immortal));
    assert_eq!(ground.composition.next,Some(Job::Build(Kind::RoboticsFacility)));
    assert!(ground.demands.iter().any(|d|d.job==Job::Build(Kind::RoboticsFacility)));
    assert!(!ground.demands.iter().any(|d|d.job==Job::Build(Kind::Stargate)));
    assert!(ground.composition.planned_supply<=ground.composition.budget.supply);
    for e in w.enemies.values_mut(){e.detail.kind=Some(Kind::Phoenix);e.detail.flying=true;e.detail.armored=false;e.detail.light=true;}
    let air=Director::default().decide(&w);
    assert_eq!(air.composition.specialist,Some(Kind::Phoenix));
    assert_eq!(air.composition.next,Some(Job::Build(Kind::Stargate)));
    assert!(!air.demands.iter().any(|d|d.job==Job::Build(Kind::RoboticsBay)));
    assert!(air.composition.targets.contains_key(&Kind::Stalker));
    assert!(!air.composition.targets.contains_key(&Kind::Zealot));
}
#[test]
fn rc6_wave_forecast_cannot_authorize_an_actual_unaffordable_offer(){
    use skylyn_sc2::match_composition as c;
    use skylyn_sc2::match_economy::EconomyFacts;
    let mut w=rc6_world();w.bank=cost(10,10,10);
    let p=c::PortfolioDirector::default().decide(&w,EconomyFacts{income:Some((1800,600)),..Default::default()},c::Mix::default(),false);
    assert!(p.active&&p.budget.minerals>w.bank.minerals);
    let mut pl=plan(&w,p.targets.iter().map(|(&k,&desired)|Demand{job:Job::Train(k),desired}).collect());
    pl.composition=p;
    let offer=Offer{job:Job::Train(Kind::Stalker),actor:7,target:Target::None,site:None,cost:cost(125,50,2)};
    let mut ai=runtime();let mut sink=Mock::default();
    let r=ai.step(&w,&pl,&[offer],&mut sink).unwrap();
    assert!(!r.issued.iter().any(|(i,ok)|*ok&&matches!(i.action,Action::Macro(_))));
}
#[test]
fn rc6_warp_route_uses_actual_warpgate_and_shared_job_catalog(){
    use skylyn_sc2::match_composition as c;
    let mut w=rc6_world();
    w.own.get_mut(&7).unwrap().kind=Kind::WarpGate;w.upgrades.insert(Upgrade::WarpGate);
    let warp=Job::Warp(Kind::Stalker);
    assert_eq!(c::train_job(&w,Kind::Stalker),Some(warp));
    assert_eq!(c::route(&w,warp).next,Some(warp));
    assert_eq!(c::route(&w,Job::Train(Kind::Stalker)).next,None);
}
#[test]
fn rc6_visible_uncovered_air_force_prevents_unjustified_assault(){
    let mut w=rc6_world();
    for tag in 200..206{w.own.get_mut(&tag).unwrap().kind=Kind::Zealot;}
    for tag in 300..306{
        let mut e=hostile(p(90.,90.));e.detail.kind=Some(Kind::Phoenix);e.detail.flying=true;w.enemies.insert(tag,e);
    }
    let plan=Director::default().decide(&w);
    assert_eq!(plan.composition.coverage,Some(0));
    assert_eq!(plan.phase,Phase::Recover);
    assert!(matches!(plan.army,Goal::Retreat(_)));
}

#[test]
fn rc6_nominal_pair_is_current_and_fails_closed_for_unknown_or_conditional_combatants(){
    use skylyn_sc2::match_composition as c;
    let mut w=rc6_world();let mut mem=c::CompositionMemory::default();
    let mut e=hostile(p(90.,90.));e.detail.kind=Some(Kind::Stalker);
    w.enemies.insert(55,e);
    let m=mem.observe(&w);
    let (ours,theirs)=c::current_nominal_pair(&w,&m).unwrap();
    assert!(ours>theirs&&theirs>0);
    w.enemies.get_mut(&55).unwrap().detail.kind=Some(Kind::Carrier);
    assert_eq!(c::current_nominal_pair(&w,&mem.observe(&w)),None);
    w.enemies.get_mut(&55).unwrap().detail.kind=None;
    assert_eq!(c::current_nominal_pair(&w,&mem.observe(&w)),None);
    w.enemies.clear();w.frame+=224;
    let m=mem.observe(&w);assert!(m.stale_count>0);
    assert_eq!(c::current_nominal_pair(&w,&m),None);
}
#[test]
fn rc6_wave_shares_one_gateway_capacity_across_unit_kinds(){
    use skylyn_sc2::match_composition as c;
    use skylyn_sc2::match_economy::EconomyFacts;
    let w=rc6_world();
    let p=c::PortfolioDirector::default().decide(&w,EconomyFacts::default(),c::Mix::default(),false);
    assert!(p.active);
    let added:u32=p.targets.iter().map(|(&k,&n)|n.saturating_sub(w.count(k)+w.queued(k))).sum();
    assert!(added>0&&added<=3);
}

#[test]
fn rc6_templar_and_fleet_paths_wait_for_their_actual_dependencies(){
    use skylyn_sc2::match_composition as c;
    let mut w=rc6_world();
    let ht=Job::Train(Kind::HighTemplar);
    let carrier=Job::Train(Kind::Carrier);
    for (j,m,g,s,req) in [
        (Job::Build(Kind::TwilightCouncil),150,100,0,vec![Kind::CyberneticsCore]),
        (Job::Build(Kind::TemplarArchive),150,200,0,vec![Kind::TwilightCouncil]),
        (ht,50,150,2,vec![Kind::Gateway,Kind::TemplarArchive]),
        (Job::Research(Upgrade::Storm),200,200,0,vec![Kind::TemplarArchive]),
        (Job::Build(Kind::FleetBeacon),300,200,0,vec![Kind::Stargate]),
        (carrier,350,250,6,vec![Kind::Stargate,Kind::FleetBeacon]),
    ]{
        w.rules.insert(j,cost(m,g,s));w.tech.insert(j,req);
    }
    assert_eq!(c::route(&w,ht).next,Some(Job::Build(Kind::TwilightCouncil)));
    assert_eq!(c::route(&w,carrier).next,Some(Job::Build(Kind::Stargate)));
    assert_eq!(c::route(&w,carrier).cost.minerals,800);
    w.own.insert(20,own(Kind::TwilightCouncil,p(29.,29.)));
    w.own.insert(21,own(Kind::Stargate,p(29.,30.)));
    assert_eq!(c::route(&w,ht).next,Some(Job::Build(Kind::TemplarArchive)));
    assert_eq!(c::route(&w,carrier).next,Some(Job::Build(Kind::FleetBeacon)));
    w.own.insert(22,own(Kind::TemplarArchive,p(30.,29.)));
    w.own.insert(23,own(Kind::FleetBeacon,p(30.,30.)));
    assert_eq!(c::route(&w,ht).next,Some(ht));
    assert_eq!(c::route(&w,Job::Research(Upgrade::Storm)).next,Some(Job::Research(Upgrade::Storm)));
    assert_eq!(c::route(&w,carrier).next,Some(carrier));
}

// RC7 synthetic architecture contracts, not real-game balance fixtures.
#[test]
fn rc7_domain_risk_does_not_treat_ground_only_weapon_as_air_weapon(){
    use skylyn_sc2::match_tactics as t;
    let mut w=world(100);let mut a=own(Kind::Phoenix,p(30.,30.));a.detail.flying=true;
    let mut e=hostile(p(32.,30.));e.detail.ground_range=6.0;
    w.enemies.insert(90,e);
    assert_eq!(t::local(&w,10,&a).pressure,0.0);
    w.enemies.get_mut(&90).unwrap().detail.air_range=5.0;
    assert!(t::local(&w,10,&a).pressure>0.0);
}
#[test]
fn rc7_native_cooldown_budget_and_local_samples_bound_movement(){
    use skylyn_sc2::match_micro::local_intent;
    let mut w=world(100);let mut a=own(Kind::Stalker,p(30.,30.));
    a.detail.ground_range=6.0;a.detail.weapon_ready=false;a.detail.in_range.insert(99);a.attackable.insert(99);
    a.detail.local_steps=Some(vec![p(28.5,30.),p(27.,30.),p(34.,30.)]);
    a.detail.cooldown_left=Some(24.0);a.detail.movement_speed=Some(4.0);
    let mut e=hostile(p(33.,30.));e.detail.ground_range=5.0;w.enemies.insert(99,e);
    let g=Goal::Attack(p(80.,30.));
    assert!(matches!(local_intent(&w,9,&a,g),Some(Action::Move(q)) if q.x<30.0&&q.dist(a.pos)<=3.58));
    a.detail.cooldown_left=Some(4.0);
    assert_eq!(local_intent(&w,9,&a,g),Some(Action::Attack(Target::Unit(99))));
    a.detail.cooldown_left=Some(24.0);a.detail.local_steps=Some(vec![]);
    assert_eq!(local_intent(&w,9,&a,g),Some(Action::Attack(Target::Unit(99))));
    a.detail.weapon_ready=true;a.detail.local_steps=Some(vec![p(27.,30.)]);
    assert_eq!(local_intent(&w,9,&a,g),Some(Action::Attack(Target::Unit(99))));
}
#[test]
fn rc7_actor_retreat_persists_until_observed_quiet_reentry(){
    use skylyn_sc2::match_micro::{ActorBrain,TacticalMode};
    use skylyn_sc2::match_tactics::{self as t,FireBook};
    let mut w=world(100);let mut a=own(Kind::Stalker,p(30.,30.));
    a.shield_fraction=Some(0.1);a.detail.health=Some(0.5);
    a.detail.local_steps=Some(vec![p(27.,30.),p(33.,30.)]);a.detail.threats.insert(99);
    let mut e=hostile(p(33.,30.));e.detail.ground_range=6.0;w.enemies.insert(99,e);
    let g=Goal::Attack(p(80.,30.));let mut brain=ActorBrain::default();let fire=FireBook::default();
    let d=brain.decide(&w,10,&a,g,&fire,t::local(&w,10,&a));
    assert_eq!(d.mode,TacticalMode::Withdraw);
    assert!(matches!(d.action,Some(Action::Move(q)) if q.x<30.));
    w.frame+=8;w.enemies.clear();a.detail.threats.clear();a.detail.local_steps=None;
    a.shield_fraction=Some(0.8);
    let d=brain.decide(&w,10,&a,g,&fire,t::local(&w,10,&a));assert_eq!(d.mode,TacticalMode::Recover);
    w.frame+=56;
    let d=brain.decide(&w,10,&a,g,&fire,t::local(&w,10,&a));assert_eq!(d.mode,TacticalMode::Normal);
    assert!(matches!(d.action,Some(Action::Attack(Target::Point(_)))));
}
fn rc7_focus_world()->World{
    let mut w=world(100);w.combat=rc6_world().combat;
    for tag in [10,11]{
        let mut a=own(Kind::Stalker,p(40.,40.));a.detail.ground_range=6.0;a.detail.cooldown_left=Some(0.0);
        a.attackable.extend([90,91]);a.detail.in_range.extend([90,91]);w.own.insert(tag,a);
    }
    for (tag,hp,x) in [(90,5,43.),(91,80,44.)]{
        let mut e=hostile(p(x,40.));e.detail.hits=Some(hp);e.detail.ground_range=3.0;
        e.detail.kind=Some(Kind::Stalker);w.enemies.insert(tag,e);
    }w
}
#[test]
fn rc7_integrated_focus_uses_distinct_ready_shots_when_one_target_is_covered(){
    let w=rc7_focus_world();let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(45.,40.));
    let mut ai=runtime();let mut sink=Mock::default();let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==10&&i.action==Action::Attack(Target::Unit(90))));
    assert!(r.issued.iter().any(|(i,ok)|*ok&&i.actor==11&&i.action==Action::Attack(Target::Unit(91))));
    assert_eq!(r.tactics.shot_calls,2);assert_eq!(r.tactics.focus_redirects,1);
}
#[test]
fn rc7_denied_focus_proposal_does_not_reserve_a_shot_or_damage(){
    let w=rc7_focus_world();let mut pl=plan(&w,vec![]);pl.army=Goal::Attack(p(45.,40.));
    let mut ai=runtime();let mut sink=Mock{deny:true,..Default::default()};
    let r=ai.step(&w,&pl,&[],&mut sink).unwrap();
    assert_eq!(r.issued.iter().filter(|(i,ok)|!*ok&&i.action==Action::Attack(Target::Unit(90))).count(),2);
    assert_eq!(r.tactics.shot_calls,0);
}
#[test]
fn rc7_spell_claims_cover_shared_damage_areas_and_same_unit_not_all_skills(){
    use skylyn_sc2::match_tactics::SpellBook;
    let mut b=SpellBook::default();let q=p(40.,40.);
    b.note(Skill::Storm,Target::Point(q),p(35.,40.),100);
    assert!(b.conflicts(Skill::Nova,Target::Point(p(42.,40.)),p(35.,40.)));
    assert!(!b.conflicts(Skill::Nova,Target::Point(p(50.,40.)),p(35.,40.)));
    b.note(Skill::Chrono,Target::Unit(9),q,100);
    assert!(b.conflicts(Skill::Chrono,Target::Unit(9),q));
    assert!(!b.conflicts(Skill::Chrono,Target::Unit(10),q));
    b.note(Skill::GuardianShield,Target::None,q,100);
    assert!(b.conflicts(Skill::GuardianShield,Target::None,p(45.,40.)));
    b.expire(196);assert!(!b.conflicts(Skill::Nova,Target::Point(q),q));
    assert!(!b.conflicts(Skill::GuardianShield,Target::None,q));
}
#[test]
fn rc7_roster_distinguishes_cargo_transform_uncertainty_and_missing(){
    use skylyn_sc2::match_tactics::RosterTracker;
    let mut w=world(100);w.own.insert(10,own(Kind::Stalker,p(23.,23.)));
    w.own.insert(11,own(Kind::HighTemplar,p(23.,24.)));w.own.insert(12,own(Kind::DarkTemplar,p(24.,24.)));
    let mut prism=own(Kind::WarpPrism,p(23.,22.));w.own.insert(13,prism.clone());
    let mut track=RosterTracker::default();assert_eq!(track.observe(&w).missing,0);
    w.frame+=8;w.own.remove(&10);prism.detail.cargo.insert(10,Kind::Stalker);w.own.insert(13,prism);
    w.own.remove(&11);w.own.remove(&12);w.own.insert(14,own(Kind::Archon,p(23.,24.)));
    let d=track.observe(&w);assert_eq!(d.missing,0);assert_eq!(d.ambiguous,2);
    w.frame+=8;w.own.remove(&13);let d=track.observe(&w);assert_eq!(d.missing,2);
    w.frame+=8;w.own.insert(10,own(Kind::Stalker,p(23.,23.)));
    assert_eq!(track.observe(&w).missing,1);
    w.frame+=500;assert_eq!(track.observe(&w).missing,0);
}
#[test]
fn rc7_loss_feedback_prioritizes_reinforcement_and_economic_replacement(){
    let mut w=rc6_world();
    for tag in 210..218{w.own.insert(tag,own(Kind::Stalker,p(25.,25.)));}
    for tag in 510..513{w.own.insert(tag,own(Kind::Probe,p(23.,23.)));}
    let mut d=Director::default();let first=d.decide(&w);
    assert!(!first.combat_recovery&&!first.economy_recovery);
    w.frame+=8;
    for tag in 210..214{w.own.remove(&tag);}
    for tag in 510..513{w.own.remove(&tag);}
    let plan=d.decide(&w);assert!(plan.combat_recovery&&plan.economy_recovery);
    assert_eq!(plan.roster_delta.missing_weight,8);assert_eq!(plan.roster_delta.workers,3);
    assert!(plan.economy.investment.is_none());
    assert!(plan.composition.active&&plan.composition.specialist.is_none());
    assert!(plan.demands.iter().any(|d|d.job==Job::Train(Kind::Probe)));
    assert!(plan.composition.targets.keys().any(|&k|plan.priority.get(&Job::Train(k)).map_or(false,|v|*v<=4)));
}

#[test]
fn rc7_stable_cooldown_maneuver_is_not_cancelled_by_repeated_attack(){
    use skylyn_sc2::match_micro::local_intent;
    let mut w=world(100);let mut a=own(Kind::Stalker,p(30.,30.));
    a.order=Order::Move(p(27.,30.));a.detail.ground_range=6.0;a.detail.weapon_ready=false;
    a.detail.in_range.insert(99);a.attackable.insert(99);
    a.detail.local_steps=Some(vec![p(27.,30.)]);a.detail.cooldown_left=Some(24.0);a.detail.movement_speed=Some(4.0);
    let mut e=hostile(p(33.,30.));e.detail.ground_range=5.0;w.enemies.insert(99,e);
    let goal=Goal::Attack(p(80.,30.));assert_eq!(local_intent(&w,9,&a,goal),None);
    a.detail.weapon_ready=true;a.detail.cooldown_left=Some(0.0);
    assert_eq!(local_intent(&w,9,&a,goal),Some(Action::Attack(Target::Unit(99))));
}
#[test]
fn rc7_unknown_native_cooldown_and_nonready_shot_are_not_fire_claims(){
    use skylyn_sc2::match_tactics::FireBook;
    let w=rc7_focus_world();let mut a=w.own[&10].clone();
    a.detail.local_steps=Some(vec![]);a.detail.cooldown_left=None;
    let mut b=FireBook::default();b.note(&w,10,&a,90);
    assert_eq!(b.coverage(11,90),(0,0));
    a.detail.cooldown_left=Some(3.0);a.detail.weapon_ready=false;b.note(&w,10,&a,90);
    assert_eq!(b.coverage(11,90),(0,0));
    a.detail.cooldown_left=Some(0.0);a.detail.weapon_ready=true;b.note(&w,10,&a,90);
    assert!(b.saturated(11,90,&w.enemies[&90]));
}

// RC8 integrated public-geography / bounded-observation contracts.
fn rc8_map(wall:bool,gap:bool)->std::sync::Arc<skylyn_sc2::match_geography::Atlas>{
    use skylyn_sc2::match_geography::{Atlas,Tile};
    let tiles=(0..80).flat_map(|y|(0..80).map(move |x|Tile{walk:Some(!wall||x!=40||gap&&y==50),
        height:Some(if x>=41{120}else{100})})).collect();
    std::sync::Arc::new(Atlas::new(0,0,80,80,tiles))
}
fn rc8_structure(kind:Kind,at:Pos,ready:bool)->Enemy{
    Enemy{pos:at,structure:true,worker:false,detail:EnemyDetails{kind:Some(kind),ready:Some(ready),..Default::default()}}
}
#[test]
fn rc8_public_route_respects_wall_opening_and_clearance(){
    use skylyn_sc2::match_geography::Field;
    let atlas=rc8_map(true,true);
    let field=Field::new(atlas.clone(),&[p(60.,20.)]).unwrap();
    let cost=field.cost_at(p(20.,20.)).unwrap().unwrap();
    assert!(cost>400);
    let path=field.path(p(20.,20.),128).unwrap();
    assert!(path.iter().any(|q|q.x.floor()==40.&&q.y.floor()==50.));
    assert!(path.iter().all(|q|atlas.walk_at(*q)==Some(true)));
    assert_eq!(atlas.clearance_at(p(40.,50.)),Some(1));
}
#[test]
fn rc8_known_disconnection_is_not_unknown_terrain(){
    use skylyn_sc2::match_geography::{Atlas,Field,Tile};
    let field=Field::new(rc8_map(true,false),&[p(60.,20.)]).unwrap();
    assert_eq!(field.cost_at(p(20.,20.)),Some(None));
    let atlas=std::sync::Arc::new(Atlas::new(0,0,2,2,vec![Tile{walk:None,height:None};4]));
    assert!(Field::new(atlas,&[p(0.,0.)]).is_none());
}
#[test]
fn rc8_route_delegates_ground_waypoint_or_disconnected_hold(){
    use skylyn_sc2::match_geography::{Geography,RouteStatus};
    let mut w=world(1);w.terrain=rc8_map(true,true);
    for t in 20..26{w.own.insert(t,own(Kind::Stalker,p(20.,20.)));}
    let mut geo=Geography::default();
    let route=geo.approach(&w,p(60.,20.));
    assert_eq!(route.status,RouteStatus::Ground);
    let waypoint=route.waypoint.unwrap();
    assert!(waypoint.dist(p(20.,20.))<18.&&waypoint.dist(p(60.,20.))>10.);
    w.terrain=rc8_map(true,false);
    let route=geo.approach(&w,p(60.,20.));
    assert_eq!(route.status,RouteStatus::Disconnected);
    assert!(route.cost.is_none()&&route.staging.is_some());
}
#[test]
fn rc8_terrain_position_preference_does_not_invent_air_advantage(){
    use skylyn_sc2::match_geography::position_advantage;
    let mut w=world(1);w.terrain=rc8_map(false,false);
    w.enemies.insert(300,hostile(p(38.,20.)));
    let mut u=own(Kind::Stalker,p(39.,20.));
    assert!(position_advantage(&w,&u,p(43.,20.))>position_advantage(&w,&u,p(37.,20.)));
    u.detail.flying=true;
    assert_eq!(position_advantage(&w,&u,p(43.,20.)),0.);
}
#[test]
fn rc8_structure_evidence_is_weighted_deduplicated_and_expires(){
    use skylyn_sc2::match_intel::IntelBook;
    let mut w=world(100);w.expansion_points=vec![p(60.,60.)];w.visible_points.clear();
    w.enemies.insert(1000,rc8_structure(Kind::Nexus,p(60.,60.),true));
    w.enemies.insert(1001,rc8_structure(Kind::Nexus,p(61.,60.),false));
    w.enemies.insert(1002,rc8_structure(Kind::Stargate,p(65.,63.),true));
    w.enemies.insert(1003,rc8_structure(Kind::DarkShrine,p(66.,63.),false));
    let mut book=IntelBook::default();let live=book.observe(&w);
    assert_eq!((live.bases_current,live.base_credit,live.production_current,live.tech_current),(1,100,1,1));
    assert_eq!((live.air_signal,live.cloak_signal),(100,50));
    w.enemies.clear();w.frame=900;
    let stale=book.observe(&w);
    assert_eq!((stale.bases_current,stale.bases_stale,stale.production_current,stale.production_stale),(0,1,0,1));
    assert!(stale.base_credit<100&&stale.air_signal<100&&stale.air_signal>0);
    assert!(book.targets(&w).iter().all(|c|!c.current));
    w.frame=7000;let gone=book.observe(&w);
    assert_eq!((gone.bases_stale,gone.production_stale,gone.tech_stale,gone.air_signal),(0,0,0,0));
    assert!(book.enabled());
}
#[test]
fn rc8_visible_empty_site_invalidates_only_its_old_evidence(){
    use skylyn_sc2::match_intel::IntelBook;
    let mut w=world(1);w.visible_points.clear();
    w.enemies.insert(10,rc8_structure(Kind::Stargate,p(60.,60.),true));
    w.enemies.insert(11,rc8_structure(Kind::Nexus,p(65.,65.),true));
    let mut book=IntelBook::default();book.observe(&w);
    w.frame=2;w.enemies.clear();w.visible_points=vec![p(60.,60.)];
    let s=book.observe(&w);
    assert_eq!(s.production_stale,0);assert_eq!(s.bases_stale,1);
}
#[test]
fn rc8_expansion_selects_reachable_resource_evidence_not_nearest_guess(){
    use skylyn_sc2::match_geography::Geography;
    use skylyn_sc2::match_intel::{IntelBook,SiteSurvey};
    let mut w=world(1);w.terrain=rc8_map(true,false);
    let a=p(35.,25.);let b=p(60.,20.);
    w.expansion_points=vec![a,b];
    w.site_surveys=vec![SiteSurvey{site:b,complete:true,mineral_patches:8,minerals:14000,geysers:2}];
    let mut geo=Geography::default();geo.update_bases(&w);
    let mut book=IntelBook::default();book.observe(&w);
    assert!(book.site_value(&w,&geo,b).is_none());
    assert_eq!(book.expansion(&w,&geo,&[],None).unwrap().0,a);
}
#[test]
fn rc8_incomplete_resource_survey_does_not_erase_recent_full_evidence(){
    use skylyn_sc2::match_geography::Geography;
    use skylyn_sc2::match_intel::{IntelBook,SiteSurvey};
    let mut w=world(1);w.terrain=rc8_map(false,false);
    let a=p(35.,25.);let b=p(25.,35.);w.expansion_points=vec![a,b];
    w.site_surveys=vec![SiteSurvey{site:a,complete:true,mineral_patches:8,minerals:12000,geysers:2},
        SiteSurvey{site:b,complete:true,mineral_patches:2,minerals:500,geysers:0}];
    let mut geo=Geography::default();geo.update_bases(&w);
    let mut book=IntelBook::default();book.observe(&w);
    assert_eq!(book.expansion(&w,&geo,&[],None).unwrap().0,a);
    w.frame=2;w.site_surveys=vec![SiteSurvey{site:a,complete:false,mineral_patches:0,minerals:0,geysers:1}];
    book.observe(&w);
    let value=book.site_value(&w,&geo,a).unwrap();
    assert_eq!(value.minerals,Some(12000));assert!(value.survey_complete);
}
#[test]
fn rc8_scout_refreshes_stale_production_without_fabricating_units(){
    use skylyn_sc2::match_intel::{IntelBook,ScoutReason};
    use skylyn_sc2::match_geography::Geography;
    let mut w=rc6_world();w.visible_points.clear();
    w.enemies.insert(1000,rc8_structure(Kind::Stargate,p(60.,60.),true));
    let mut book=IntelBook::default();let live=book.observe(&w);
    assert!(skylyn_sc2::match_intel::investment_bias(&w,Kind::Phoenix,live)>
        skylyn_sc2::match_intel::investment_bias(&w,Kind::Zealot,live));
    w.enemies.clear();w.frame=1000;book.observe(&w);
    let advice=book.scout(&w,&Geography::default(),|_|None,None,None,None);
    assert_eq!(advice.reason,ScoutReason::RefreshProduction);assert!(advice.air_required);
    let mix=skylyn_sc2::match_composition::CompositionMemory::default().observe(&w);
    assert_eq!(mix.current_count,0);
}
#[test]
fn rc8_observed_enemy_growth_affects_whole_economy_target(){
    let mut w=rc6_world();w.terrain=rc8_map(false,false);
    w.expansion_points=vec![p(20.,20.),p(40.,40.),p(20.,60.),p(72.,72.),p(72.,50.),p(72.,28.)];
    for (t,q) in [(1000,p(72.,72.)),(1001,p(72.,50.)),(1002,p(72.,28.))]{
        w.enemies.insert(t,rc8_structure(Kind::Nexus,q,true));
    }
    let plan=Director::default().decide(&w);
    assert!(plan.intel.enemy_growth);
    assert!(plan.productive_target>=3);
    assert_eq!(plan.expansion,Some(p(20.,60.)));
}
#[test]
fn rc8_l2_ground_cohort_uses_route_waypoint_and_leaves_air_on_objective(){
    use skylyn_sc2::match_geography::{Approach,RouteStatus};
    let mut w=world(1);
    for tag in 20..26{w.own.insert(tag,own(Kind::Stalker,p(20.,20.)));}
    let mut air=own(Kind::Phoenix,p(20.,20.));air.detail.flying=true;w.own.insert(26,air);
    let target=p(65.,65.);let waypoint=p(25.,29.);
    let mut plan=plan(&w,vec![]);plan.army=Goal::Attack(target);
    plan.intel.approach=Approach{target:Some(target),status:RouteStatus::Ground,waypoint:Some(waypoint),cost:Some(900),..Default::default()};
    let r=runtime().step(&w,&plan,&[],&mut Mock::default()).unwrap();
    assert!(r.assignments.iter().any(|(t,_,g)|*t==20&&*g==Goal::Attack(waypoint)));
    assert!(r.assignments.iter().any(|(t,_,g)|*t==26&&*g==Goal::Attack(target)));
}
#[test]
fn rc8_l2_defense_cohorts_are_disjoint_and_bounded(){
    let mut w=world(1);let a=p(20.,20.);let b=p(60.,60.);
    for tag in 20..28{w.own.insert(tag,own(Kind::Stalker,if tag<24{a}else{b}));}
    let mut plan=plan(&w,vec![]);plan.defense=Some(a);plan.defense_quota=3;plan.intel.secondary=Some((b,2));
    let r=runtime().step(&w,&plan,&[],&mut Mock::default()).unwrap();
    let primary:BTreeSet<_>=r.assignments.iter().filter(|(_,_,g)|*g==Goal::Defend(a)).map(|(t,_,_)|*t).collect();
    let secondary:BTreeSet<_>=r.assignments.iter().filter(|(_,_,g)|*g==Goal::Defend(b)).map(|(t,_,_)|*t).collect();
    assert_eq!((primary.len(),secondary.len()),(3,2));
    assert!(primary.is_disjoint(&secondary));
}
#[test]
fn rc8_l2_air_only_scout_does_not_assign_ground_probe_or_zealot(){
    use skylyn_sc2::match_intel::{ScoutAdvice,ScoutReason};
    let mut w=world(1);let target=p(60.,60.);
    w.own.insert(20,own(Kind::Zealot,p(20.,20.)));
    let mut observer=own(Kind::Observer,p(20.,20.));observer.detail.flying=true;w.own.insert(21,observer);
    let mut plan=plan(&w,vec![]);plan.scout=Some(target);
    plan.intel.scout=ScoutAdvice{point:Some(target),reason:ScoutReason::RefreshProduction,air_required:true};
    let r=runtime().step(&w,&plan,&[],&mut Mock::default()).unwrap();
    assert!(r.assignments.iter().any(|(t,_,g)|*t==21&&*g==Goal::Scout(target)));
    assert!(!r.assignments.iter().any(|(t,_,g)|*t!=21&&*g==Goal::Scout(target)));
}
#[test]
fn rc8_high_ground_hold_requires_current_visible_defenders(){
    use skylyn_sc2::match_geography::{Geography,RouteStatus};
    let mut w=world(10);w.terrain=rc8_map(false,false);
    for tag in 20..25{w.own.insert(tag,own(Kind::Stalker,p(39.,20.)));}
    for (tag,x) in [(300,44.),(301,45.),(302,46.)]{w.enemies.insert(tag,hostile(p(x,20.)));}
    let mut geo=Geography::default();
    let contested=geo.approach(&w,p(60.,20.));
    assert_eq!(contested.status,RouteStatus::Ground);
    assert!(contested.hold&&contested.staging.is_some()&&contested.uphill>0);
    w.enemies.clear();w.frame=11;
    let quiet=geo.approach(&w,p(60.,20.));
    assert!(!quiet.hold);
}

// RC9 campaign integration contracts. These are synthetic data, not matches.
#[test]
fn rc9_control_is_domain_specific_and_current_only(){
    use skylyn_sc2::match_campaign::Control;
    let mut w=world(10);w.terrain=rc8_map(false,false);
    let mut e=hostile(p(30.,30.));e.detail.air_range=7.;e.detail.ground_range=0.;
    w.enemies.insert(900,e);
    w.own.insert(20,own(Kind::Stalker,p(30.,30.)));
    let c=Control::observe(&w);let at=c.at(p(30.,30.));
    assert_eq!(at.ground,0);assert!(at.air>0&&at.support>0);
    w.enemies.clear();w.frame=11;
    let at=Control::observe(&w).at(p(30.,30.));
    assert_eq!((at.ground,at.air),(0,0));assert!(at.support>0);
}
#[test]
fn rc9_dynamic_detour_preserves_ground_connectivity_and_reduces_pressure(){
    use skylyn_sc2::match_campaign::Control;
    use skylyn_sc2::match_geography::{Atlas,Geography,RouteStatus,Tile};
    let mut w=world(1);
    w.terrain=std::sync::Arc::new(Atlas::new(0,0,80,80,vec![Tile{walk:Some(true),height:Some(100)};6400]));
    for t in 20..27{w.own.insert(t,own(Kind::Stalker,p(20.,20.)));}
    for (tag,y) in [(300,19.),(301,20.),(302,21.),(303,22.)]{
        let mut e=hostile(p(33.,y));e.detail.ground_range=7.;w.enemies.insert(tag,e);
    }
    let mut geo=Geography::default();
    let route=geo.approach_control(&w,p(55.,20.),&Control::observe(&w));
    assert_eq!(route.status,RouteStatus::Ground);assert!(route.detour);
    assert!(route.searched>0&&route.searched<=1800&&route.selected_risk*5<=route.direct_risk*4);
    assert_eq!(w.terrain.walk_at(route.waypoint.unwrap()),Some(true));
    w.enemies.clear();w.frame=2;
    let quiet=geo.approach_control(&w,p(55.,20.),&Control::observe(&w));
    assert!(!quiet.detour&&quiet.direct_risk==0&&quiet.searched==0);
}
#[test]
fn rc9_route_cooldown_is_bounded_and_current_hold_clears(){
    use skylyn_sc2::match_campaign::MissionBook;
    let mut m=MissionBook::default();let q=p(60.,60.);
    assert!(!m.note_target(10,Some(q),true));assert!(!m.note_target(457,Some(q),true));
    assert!(m.note_target(458,Some(q),true));assert!(!m.target_available(p(65.,60.)));
    assert!(m.target_available(p(20.,60.)));assert_eq!(m.target_count(),1);
    m.expire(1802);assert!(m.target_available(q));
    assert!(!m.note_target(1803,Some(q),true));
    assert!(!m.note_target(2000,Some(q),false));
    assert!(!m.note_target(2452,Some(q),true));
}
#[test]
fn rc9_scout_no_progress_defers_and_visibility_completes_mission(){
    use skylyn_sc2::match_campaign::MissionBook;
    use skylyn_sc2::match_intel::{ScoutAdvice,ScoutReason};
    let mut w=world(100);w.visible_points.clear();
    let q=p(60.,60.);
    let mut a=own(Kind::Observer,p(20.,20.));a.detail.flying=true;w.own.insert(20,a);
    let s=ScoutAdvice{point:Some(q),reason:ScoutReason::RefreshProduction,air_required:true};
    let mut m=MissionBook::default();m.begin_scout(&w,s);
    w.frame=700;assert!(m.review_scout(&w).0.is_some());
    w.frame=772;let (held,deferred)=m.review_scout(&w);assert!(held.is_none()&&deferred&&!m.scout_available(q));
    m.expire(1668);assert!(m.scout_available(q));w.frame=1668;m.begin_scout(&w,s);
    w.frame=2200;w.own.get_mut(&20).unwrap().pos=p(40.,40.);
    assert!(m.review_scout(&w).0.is_some());
    w.frame=2250;w.visible_points.push(q);
    assert!(m.review_scout(&w).0.is_none());assert_eq!(m.scout_count(),0);
}
#[test]
fn rc9_local_defense_does_not_freeze_safe_economy_but_major_threat_does(){
    let mut w=rc6_world();w.terrain=rc8_map(false,false);
    for t in 206..214{w.own.insert(t,own(Kind::Stalker,p(40.,40.)));}
    for t in 1000..1002{w.enemies.insert(t,hostile(p(50.,40.)));}
    let local=Director::default().decide(&w);
    assert!(local.campaign.local_threat&&!local.campaign.emergency);
    assert_ne!(local.phase,Phase::Stabilize);
    assert!(local.defense_quota>0&&local.defense_quota<=w.ready_army()/2);
    assert_eq!(local.campaign.posture,skylyn_sc2::match_campaign::SpendPosture::Reinforce);
    for t in 1002..1008{w.enemies.insert(t,hostile(p(50.,40.)));}
    let severe=Director::default().decide(&w);
    assert!(severe.campaign.emergency&&!severe.campaign.local_threat);
    assert_eq!(severe.phase,Phase::Stabilize);
}
#[test]
fn rc9_blocked_objective_reselects_other_current_evidence(){
    let mut w=rc6_world();w.terrain=rc8_map(true,false);
    for t in 206..212{w.own.insert(t,own(Kind::Stalker,p(25.,25.)));}
    let enemy=p(70.,70.);w.enemies.insert(1000,rc8_structure(Kind::Nexus,enemy,true));
    let mut d=Director::default();let first=d.decide(&w);
    assert!(matches!(first.army,Goal::Attack(q) if q==enemy));
    assert_eq!(first.intel.approach.status,skylyn_sc2::match_geography::RouteStatus::Disconnected);
    w.frame+=448;let blocked=d.decide(&w);assert!(blocked.campaign.target_deferred);
    w.frame+=8;let other=p(24.,65.);w.enemies.insert(1001,rc8_structure(Kind::Gateway,other,true));
    let next=d.decide(&w);assert!(matches!(next.army,Goal::Attack(q) if q==other));
}
#[test]
fn rc9_spending_posture_protects_recovery_and_differentiates_growth_tech(){
    use skylyn_sc2::match_campaign::{spend_posture,SpendPosture};
    let mut w=rc6_world();for t in 206..209{w.own.insert(t,own(Kind::Stalker,p(25.,25.)));}
    let mut p=plan(&w,vec![]);p.expansion=Some(Pos{x:20.,y:60.});p.economy.investment=Some(Job::Build(Kind::RoboticsFacility));
    assert_eq!(spend_posture(&w,&p,false,false,true),SpendPosture::Growth);
    assert_eq!(spend_posture(&w,&p,false,false,false),SpendPosture::Technology);
    assert_eq!(spend_posture(&w,&p,false,true,true),SpendPosture::Reinforce);
    p.combat_recovery=true;assert_eq!(spend_posture(&w,&p,false,true,true),SpendPosture::Recovery);
    assert_eq!(spend_posture(&w,&p,true,false,true),SpendPosture::Emergency);
}
#[test]
fn rc9_l2_delegation_counts_all_fighters_once_not_only_changed_tasks(){
    let mut w=world(1);
    for t in 20..28{w.own.insert(t,own(Kind::Stalker,p(20.,20.)));}
    let mut p=plan(&w,vec![]);p.defense=Some(Pos{x:20.,y:20.});p.defense_quota=3;
    p.intel.secondary=Some((Pos{x:60.,y:60.},2));p.army=Goal::Guard(w.home);
    let mut rt=runtime();let mut sink=Mock::default();
    let first=rt.step(&w,&p,&[],&mut sink).unwrap();
    assert_eq!((first.delegation.fighters,first.delegation.defense,first.delegation.other),(8,5,3));
    w.frame=2;p.based_on=2;let second=rt.step(&w,&p,&[],&mut sink).unwrap();
    assert_eq!((second.delegation.fighters,second.delegation.defense),(8,5));
}
#[test]
fn rc9_route_uses_observed_prior_main_cohort_instead_of_base_defenders(){
    use skylyn_sc2::match_campaign::Control;
    use skylyn_sc2::match_geography::{Geography,RouteStatus};
    let mut w=world(1);w.terrain=rc8_map(true,false);
    for t in 20..27{w.own.insert(t,own(Kind::Stalker,p(20.,20.)));}
    for t in 30..33{w.own.insert(t,own(Kind::Stalker,p(60.,20.)));}
    let mut geo=Geography::default();let control=Control::observe(&w);
    assert_eq!(geo.approach_control(&w,p(70.,20.),&control).status,RouteStatus::Disconnected);
    let hint=BTreeSet::from([30,31,32,999]);
    let r=geo.approach_cohort(&w,p(70.,20.),&control,&hint);
    assert_eq!(r.status,RouteStatus::Ground);assert_eq!(r.origin,Some(p(60.,20.)));
}
#[test]
fn rc9_unassigned_scout_motion_does_not_refresh_mission_progress(){
    use skylyn_sc2::match_campaign::MissionBook;
    use skylyn_sc2::match_intel::{ScoutAdvice,ScoutReason};
    let mut w=world(1);w.visible_points.clear();
    let target=p(60.,60.);
    w.own.insert(20,own(Kind::Observer,p(20.,20.)));
    w.own.insert(21,own(Kind::Observer,p(22.,22.)));
    let mut m=MissionBook::default();m.note_scout_delegation(vec![(20,target)]);
    m.begin_scout(&w,ScoutAdvice{point:Some(target),reason:ScoutReason::RefreshBase,air_required:true});
    w.frame=600;w.own.get_mut(&21).unwrap().pos=p(48.,48.);
    assert!(m.review_scout(&w).0.is_some());
    w.frame=673;assert!(m.review_scout(&w).1);
}
#[test]
fn rc9_route_from_unrelated_front_rallies_actual_cohort_for_feedback(){
    use skylyn_sc2::match_geography::{Approach,RouteStatus};
    let mut w=world(1);
    for t in 20..26{w.own.insert(t,own(Kind::Stalker,p(20.,20.)));}
    let objective=p(70.,70.);
    let mut p=plan(&w,vec![]);p.army=Goal::Attack(objective);
    p.intel.approach=Approach{target:Some(objective),origin:Some(Pos{x:60.,y:60.}),status:RouteStatus::Ground,
        waypoint:Some(Pos{x:66.,y:66.}),cost:Some(140),..Default::default()};
    let report=runtime().step(&w,&p,&[],&mut Mock::default()).unwrap();
    assert!(report.assignments.iter().filter(|(t,_,_)|*t>=20).all(|(_,_,g)|*g==Goal::Rally(Pos{x:20.,y:20.})));
    assert_eq!(report.delegation.main,6);
}
