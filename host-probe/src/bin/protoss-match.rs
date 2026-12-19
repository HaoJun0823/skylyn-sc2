//! Standard autonomous Protoss match, Beta 1.0 evaluation candidate. Legacy PvP/probes unchanged.
use rust_sc2::{action::ActionResult, bot::Bot, prelude::*};
use skylyn_sc2::match_ai as ai;
use ai::{Kind as K, Upgrade as U, Job as J, Skill as S};
use rust_sc2::game_data::{AbilityTarget,Attribute,TargetType};
use skylyn_sc2::match_composition as comp;
use std::sync::Arc;
fn attributes_mask(attributes:&[Attribute])->u16{
    attributes.iter().map(|a|match a{
        Attribute::Light=>comp::LIGHT,Attribute::Armored=>comp::ARMORED,Attribute::Biological=>comp::BIOLOGICAL,
        Attribute::Mechanical=>comp::MECHANICAL,Attribute::Robotic=>comp::ROBOTIC,Attribute::Psionic=>comp::PSIONIC,
        Attribute::Massive=>comp::MASSIVE,Attribute::Structure=>comp::STRUCTURE,Attribute::Hover=>comp::HOVER,
        Attribute::Heroic=>comp::HEROIC,Attribute::Summoned=>comp::SUMMONED,
    }).fold(0,|m,a|m|a)
}
fn combat_catalog(bot:&Bot,c:&BTreeMap<J,(AbilityId,ai::Cost)>)->Arc<comp::Catalog>{
    let mut out=comp::Catalog::default();
    for &(k,id) in KINDS{
        let Some(data)=bot.game_data.units.get(&id)else{continue;};
        if !data.available{continue;}
        let weapons=data.weapons.iter().filter(|w|w.speed.is_finite()&&w.speed>0.0&&w.range.is_finite()&&w.range>=0.0&&w.attacks>0)
            .map(|w|comp::WeaponFact{domain:match w.target{TargetType::Ground=>comp::Domain::Ground,TargetType::Air=>comp::Domain::Air,TargetType::Any=>comp::Domain::Any},
                damage:w.damage,attacks:w.attacks,cooldown:w.speed,range:w.range,
                bonuses:w.damage_bonus.iter().map(|(a,n)|(attributes_mask(std::slice::from_ref(a)),*n)).collect()}).collect();
        out.units.insert(k,comp::UnitFact{attributes:attributes_mask(&data.attributes),speed:data.movement_speed,weapons});
    }
    for &job in c.keys(){
        // Preserve the host-native nominal time unit as a relative cost
        // indicator; Warp cooldown/time is not inferred from Train time.
        let time=match job{
            J::Build(k)|J::Train(k)=>unit_id(k).and_then(|id|bot.game_data.units.get(&id)).map(|d|d.build_time),
            J::Research(u)=>upgrade_id(u).and_then(|id|bot.game_data.upgrades.get(&id)).map(|d|d.research_time),
            _=>None,
        };
        if let Some(t)=time.filter(|v|v.is_finite()&&*v>0.0){out.duration.insert(job,t.ceil() as u32);}
    }
    Arc::new(out)
}
use std::collections::{BTreeMap,BTreeSet};

const KINDS:&[(K,UnitTypeId)]=&[
    (K::Nexus,UnitTypeId::Nexus),(K::Probe,UnitTypeId::Probe),(K::Pylon,UnitTypeId::Pylon),
    (K::Assimilator,UnitTypeId::Assimilator),(K::Gateway,UnitTypeId::Gateway),(K::WarpGate,UnitTypeId::WarpGate),
    (K::CyberneticsCore,UnitTypeId::CyberneticsCore),(K::Forge,UnitTypeId::Forge),(K::TwilightCouncil,UnitTypeId::TwilightCouncil),
    (K::RoboticsFacility,UnitTypeId::RoboticsFacility),(K::RoboticsBay,UnitTypeId::RoboticsBay),(K::Stargate,UnitTypeId::Stargate),
    (K::FleetBeacon,UnitTypeId::FleetBeacon),(K::TemplarArchive,UnitTypeId::TemplarArchive),(K::DarkShrine,UnitTypeId::DarkShrine),
    (K::PhotonCannon,UnitTypeId::PhotonCannon),(K::ShieldBattery,UnitTypeId::ShieldBattery),
    (K::Zealot,UnitTypeId::Zealot),(K::Stalker,UnitTypeId::Stalker),(K::Adept,UnitTypeId::Adept),
    (K::Sentry,UnitTypeId::Sentry),(K::Immortal,UnitTypeId::Immortal),(K::Observer,UnitTypeId::Observer),
    (K::WarpPrism,UnitTypeId::WarpPrism),(K::Colossus,UnitTypeId::Colossus),(K::Disruptor,UnitTypeId::Disruptor),
    (K::Phoenix,UnitTypeId::Phoenix),(K::VoidRay,UnitTypeId::VoidRay),(K::Oracle,UnitTypeId::Oracle),
    (K::Carrier,UnitTypeId::Carrier),(K::Tempest,UnitTypeId::Tempest),(K::HighTemplar,UnitTypeId::HighTemplar),
    (K::DarkTemplar,UnitTypeId::DarkTemplar),(K::Archon,UnitTypeId::Archon),(K::Mothership,UnitTypeId::Mothership),
];
const UPGRADES:&[(U,UpgradeId)]=&[
    (U::WarpGate,UpgradeId::WarpGateResearch),
    (U::Blink,UpgradeId::BlinkTech),
    (U::Charge,UpgradeId::Charge),
    (U::ThermalLance,UpgradeId::ExtendedThermalLance),
    (U::Storm,UpgradeId::PsiStormTech),
    (U::AdeptSpeed,UpgradeId::AdeptPiercingAttack),
    (U::DarkBlink,UpgradeId::DarkTemplarBlinkUpgrade),
    (U::ObserverSpeed,UpgradeId::ObserverGraviticBooster),
    (U::PrismSpeed,UpgradeId::GraviticDrive),
    (U::PhoenixRange,UpgradeId::PhoenixRangeUpgrade),
    (U::VoidRaySpeed,UpgradeId::VoidRaySpeedUpgrade),
    (U::TempestGround,UpgradeId::TempestGroundAttackUpgrade),
    (U::GroundWeapons1,UpgradeId::ProtossGroundWeaponsLevel1),
    (U::GroundWeapons2,UpgradeId::ProtossGroundWeaponsLevel2),
    (U::GroundWeapons3,UpgradeId::ProtossGroundWeaponsLevel3),
    (U::GroundArmor1,UpgradeId::ProtossGroundArmorsLevel1),
    (U::GroundArmor2,UpgradeId::ProtossGroundArmorsLevel2),
    (U::GroundArmor3,UpgradeId::ProtossGroundArmorsLevel3),
    (U::Shields1,UpgradeId::ProtossShieldsLevel1),
    (U::Shields2,UpgradeId::ProtossShieldsLevel2),
    (U::Shields3,UpgradeId::ProtossShieldsLevel3),
    (U::AirWeapons1,UpgradeId::ProtossAirWeaponsLevel1),
    (U::AirWeapons2,UpgradeId::ProtossAirWeaponsLevel2),
    (U::AirWeapons3,UpgradeId::ProtossAirWeaponsLevel3),
    (U::AirArmor1,UpgradeId::ProtossAirArmorsLevel1),
    (U::AirArmor2,UpgradeId::ProtossAirArmorsLevel2),
    (U::AirArmor3,UpgradeId::ProtossAirArmorsLevel3),
];
fn kind(id:UnitTypeId)->K { match id {
    UnitTypeId::WarpPrismPhasing=>K::WarpPrism,UnitTypeId::ObserverSiegeMode=>K::Observer,
    UnitTypeId::AssimilatorRich=>K::Assimilator,UnitTypeId::DisruptorPhased=>K::NovaOrb,UnitTypeId::AdeptPhaseShift=>K::Shade,_=>KINDS.iter().find(|(_,v)|*v==id).map_or(K::Other,|(k,_)|*k)
}}
fn unit_id(k:K)->Option<UnitTypeId>{KINDS.iter().find(|(key,_)|*key==k).map(|(_,v)|*v)}
fn upgrade_id(u:U)->Option<UpgradeId>{UPGRADES.iter().find(|(key,_)|*key==u).map(|(_,v)|*v)}
fn pos(p:Point2)->ai::Pos {ai::Pos{x:p.x,y:p.y}}
fn point(p:ai::Pos)->Point2{Point2::new(p.x,p.y)}
fn real_owned(u:&Unit)->bool{u.is_mine()&&!u.is_placeholder()&&!u.is_hallucination()}
fn controlled_kind(u:&Unit)->Option<K>{
    if !u.is_mine()||u.is_placeholder(){return None;}
    if u.is_hallucination(){return (u.type_id()==UnitTypeId::Phoenix).then_some(K::HallucinatedPhoenix);}
    Some(kind(u.type_id()))
}
fn visible_enemy(bot:&Bot,u:&Unit)->bool {
    u.is_enemy()&&u.is_visible()&&!u.is_snapshot()&&!u.is_placeholder()&&!u.is_blip()&&!u.is_hidden()
        &&(!u.is_cloaked()||u.is_revealed())&&u.health().unwrap_or(0)>0&&bot.is_visible(u.position())
}
fn visible_mineral(bot:&Bot,u:&Unit)->bool{u.is_neutral()&&u.is_visible()&&!u.is_snapshot()&&bot.is_visible(u.position())&&u.mineral_contents().unwrap_or(0)>0}
fn target(t:Target)->ai::Target{match t {Target::None=>ai::Target::None,Target::Tag(t)=>ai::Target::Unit(t),Target::Pos(p)=>ai::Target::Point(pos(p))}}
fn native_target(t:ai::Target)->Target {match t {ai::Target::None=>Target::None,ai::Target::Unit(t)=>Target::Tag(t),ai::Target::Point(p)=>Target::Pos(point(p))}}

// L0 semantic bindings: costs and availability are read from current SDK rules,
// not hard-coded build-order prices. Unknown/unsupported ability is omitted.
fn ability(bot:&Bot,j:J)->Option<(AbilityId,ai::Cost)>{
    let (a,c)=match j {
        J::MorphGate=>(AbilityId::MorphWarpGate,ai::Cost::default()),
        J::MergeArchon=>(AbilityId::MorphArchon,ai::Cost::default()),
        J::RearmCarrier=>{
            let d=bot.game_data.units.get(&UnitTypeId::Interceptor)?;
            if d.mineral_cost==0||!d.food_required.is_finite(){return None;}
            (AbilityId::BuildInterceptors,ai::Cost{minerals:d.mineral_cost,gas:d.vespene_cost,supply:d.food_required.max(0.0).ceil() as u32})
        },
        J::Research(u)=>{let d=bot.game_data.upgrades.get(&upgrade_id(u)?)?;
            (d.ability,ai::Cost{minerals:d.mineral_cost,gas:d.vespene_cost,supply:0})},
        J::Build(k)|J::Train(k)|J::Warp(k)=>{
            let d=bot.game_data.units.get(&unit_id(k)?)?;if !d.available||!d.food_required.is_finite(){return None;}
            let a=if matches!(j,J::Warp(_)){match k {
                K::Zealot=>AbilityId::WarpGateTrainZealot,K::Stalker=>AbilityId::WarpGateTrainStalker,
                K::Adept=>AbilityId::TrainWarpAdept,K::Sentry=>AbilityId::WarpGateTrainSentry,K::HighTemplar=>AbilityId::WarpGateTrainHighTemplar,
                K::DarkTemplar=>AbilityId::WarpGateTrainDarkTemplar,_=>return None
            }}else if j==J::Train(K::Mothership){AbilityId::NexusTrainMothershipMothership}else{d.ability?};
            (a,ai::Cost{minerals:d.mineral_cost,gas:d.vespene_cost,supply:d.food_required.max(0.0).ceil() as u32})
        }
    };
    if a==AbilityId::NullNull{return None;}
    bot.game_data.abilities.get(&a).filter(|d|d.available)?;
    Some((a,c))
}
fn catalog(bot:&Bot)->BTreeMap<J,(AbilityId,ai::Cost)>{
    let mut c=BTreeMap::new();
    for &(k,_) in KINDS {
        if k==K::Archon{continue;}
        let jobs=if k==K::Probe||k.army(){vec![J::Train(k),J::Warp(k)]}
            else if k==K::WarpGate{vec![J::MorphGate]}else{vec![J::Build(k)]};
        for j in jobs {if let Some(a)=ability(bot,j){c.insert(j,a);}}
    }
    for &(u,_) in UPGRADES {let j=J::Research(u);if let Some(v)=ability(bot,j){c.insert(j,v);}}
    if let Some(v)=ability(bot,J::MergeArchon){c.insert(J::MergeArchon,v);}
    if let Some(v)=ability(bot,J::RearmCarrier){c.insert(J::RearmCarrier,v);}
    c
}
const SKILLS:&[(S,&[AbilityId])]=&[
    (S::Chrono,&[AbilityId::EffectChronoBoostEnergyCost,AbilityId::EffectChronoBoost]),
    (S::Blink,&[AbilityId::EffectBlinkStalker,AbilityId::EffectBlink]),
    (S::ShadowStride,&[AbilityId::EffectShadowStride]),
    (S::Charge,&[AbilityId::EffectCharge]),
    (S::GuardianShield,&[AbilityId::GuardianShieldGuardianShield]),
    (S::ForceField,&[AbilityId::ForceFieldForceField]),
    (S::Storm,&[AbilityId::PsiStormPsiStorm]),
    (S::Feedback,&[AbilityId::FeedbackFeedback]),
    (S::AdeptShade,&[AbilityId::AdeptPhaseShiftAdeptPhaseShift]),
    (S::PrismaticAlignment,&[AbilityId::EffectVoidRayPrismaticAlignment]),
    (S::GravitonBeam,&[AbilityId::GravitonBeamGravitonBeam]),
    (S::OracleBeamOn,&[AbilityId::BehaviorPulsarBeamOn]),
    (S::OracleBeamOff,&[AbilityId::BehaviorPulsarBeamOff]),
    (S::Revelation,&[AbilityId::OracleRevelationOracleRevelation]),
    (S::StasisWard,&[AbilityId::OracleStasisTrapOracleBuildStasisTrap,AbilityId::BuildStasisTrap]),
    (S::Nova,&[AbilityId::PurificationNovaPurificationNova,AbilityId::EffectPurificationNova]),
    (S::ObserverMobile,&[AbilityId::MorphObserverMode]),
    (S::ObserverSurveillance,&[AbilityId::MorphSurveillanceMode]),
    (S::PrismPhase,&[AbilityId::MorphWarpPrismPhasingMode]),
    (S::PrismTransport,&[AbilityId::MorphWarpPrismTransportMode]),
    (S::TimeWarp,&[AbilityId::EffectTimeWarp]),
    (S::HallucinatePhoenix,&[AbilityId::HallucinationPhoenix]),
    (S::CancelShade,&[AbilityId::CancelAdeptShadePhaseShift,AbilityId::CancelAdeptPhaseShift]),
    (S::PrismLoad,&[AbilityId::LoadWarpPrism,AbilityId::Load]),
    (S::PrismUnload,&[AbilityId::UnloadAllAtWarpPrism,AbilityId::UnloadAllAt]),
    (S::MassRecall,&[AbilityId::EffectMassRecallNexus,AbilityId::EffectMassRecallMothership,AbilityId::EffectMassRecallStrategicRecall,AbilityId::EffectMassRecall]),
    (S::BatteryOvercharge,&[AbilityId::BatteryOverchargeBatteryOvercharge]),
    (S::BatteryRecharge,&[AbilityId::ShieldBatteryRechargeEx5ShieldBatteryRecharge]),
];
fn skill_ability(bot:&Bot,u:&Unit,s:S)->Option<AbilityId>{
    if !skylyn_sc2::match_micro::skill_supports(controlled_kind(u)?,s){return None;}
    SKILLS.iter().find(|(x,_)|*x==s)?.1.iter().copied().find(|a|u.has_ability(*a)&&bot.game_data.abilities.get(a).map_or(false,|d|d.available))
}
// Semantic prerequisites are paired with current game-data dependencies.
// Unrecognized actual dependencies remain unsatisfied, not silently ignored.
fn tech(bot:&Bot,c:&BTreeMap<J,(AbilityId,ai::Cost)>)->BTreeMap<J,Vec<K>>{
    use K::*;
    c.keys().map(|&j|{
        let mut req=match j {
            J::Build(Gateway|Forge)=>vec![Pylon],
            J::Build(CyberneticsCore)=>vec![Gateway],
            J::Build(TwilightCouncil|RoboticsFacility|Stargate|ShieldBattery)=>vec![CyberneticsCore],
            J::Build(RoboticsBay)=>vec![RoboticsFacility],J::Build(FleetBeacon)=>vec![Stargate],
            J::Build(TemplarArchive|DarkShrine)=>vec![TwilightCouncil],J::Build(PhotonCannon)=>vec![Forge],
            J::Train(Probe)=>vec![Nexus],J::Train(Zealot)|J::Warp(Zealot)=>vec![Gateway],
            J::Train(Stalker|Adept|Sentry)|J::Warp(Stalker|Adept|Sentry)=>vec![Gateway,CyberneticsCore],
            J::Train(HighTemplar)|J::Warp(HighTemplar)=>vec![Gateway,TemplarArchive],
            J::Train(DarkTemplar)|J::Warp(DarkTemplar)=>vec![Gateway,DarkShrine],
            J::Train(Immortal|Observer|WarpPrism)=>vec![RoboticsFacility],
            J::Train(Colossus|Disruptor)=>vec![RoboticsFacility,RoboticsBay],
            J::Train(Phoenix|VoidRay|Oracle)=>vec![Stargate],
            J::Train(Carrier|Tempest)=>vec![Stargate,FleetBeacon],
            J::Train(Mothership)=>vec![Nexus,FleetBeacon],
            J::Research(U::GroundWeapons2|U::GroundWeapons3|U::GroundArmor2|U::GroundArmor3|U::Shields2|U::Shields3)=>vec![Forge,TwilightCouncil],
            J::Research(U::AirWeapons2|U::AirWeapons3|U::AirArmor2|U::AirArmor3)=>vec![CyberneticsCore,FleetBeacon],
            J::Research(u)=>KINDS.iter().filter(|(k,_)|ai::producer_supports(J::Research(u),*k)).map(|(k,_)|*k).collect(),
            J::MorphGate=>vec![Gateway],J::RearmCarrier=>vec![Carrier],_=>vec![],
        };
        if let J::Build(k)|J::Train(k)|J::Warp(k)=j {
            if let Some(id)=unit_id(k).and_then(|id|bot.game_data.units.get(&id)).and_then(|d|d.tech_requirement){
                if id!=UnitTypeId::NotAUnit{let k=kind(id);if !req.contains(&k){req.push(k);}}
            }
        }
        (j,req)
    }).collect()
}
fn order(bot:&Bot,u:&Unit,c:&BTreeMap<J,(AbilityId,ai::Cost)>)->ai::Order {
    let Some((a,t,_))=u.order() else{return ai::Order::Idle;};
    if a==AbilityId::NullNull{return ai::Order::Other;}
    let producer=controlled_kind(u).unwrap_or(K::Other);
    if let Some((&j,_))=c.iter().find(|(j,v)|v.0==a&&supported_actor(**j,producer)){return ai::Order::Macro(j,target(t));}
    // Some client versions report a generic remapped ability. Accept a
    // semantic alias only when exactly one job for this producer matches.
    let remap=|id:AbilityId|bot.game_data.abilities.get(&id).and_then(|d|d.remaps_to_ability_id).unwrap_or(id);
    let aliases:Vec<_>=c.iter().filter(|(j,v)|supported_actor(**j,producer)&&remap(v.0)==remap(a)).map(|(&j,_)|j).collect();
    if aliases.len()==1{return ai::Order::Macro(aliases[0],target(t));}
    if let Some((s,_))=SKILLS.iter().find(|(s,ids)|skylyn_sc2::match_micro::skill_supports(producer,*s)&&ids.contains(&a)){return ai::Order::Casting(*s);}
    match (a,t) {
        (AbilityId::HarvestReturn|AbilityId::HarvestReturnProbe,_)=>ai::Order::Return,
        (AbilityId::HarvestGather|AbilityId::HarvestGatherProbe,Target::Tag(t))=>ai::Order::Gather(t),
        (AbilityId::Move|AbilityId::MoveMove,Target::Pos(p))=>ai::Order::Move(pos(p)),
        (AbilityId::Attack|AbilityId::AttackAttack,t)=>ai::Order::Attack(target(t)),
        _=>ai::Order::Other,
    }
}
// Bounded static terrain sweep. These are traversable public coordinates
// only, not assertions of any hidden unit or resource.
fn search_grid(bot:&Bot)->Vec<ai::Pos>{
    let a=bot.game_info.playable_area;
    let span=a.x1.saturating_sub(a.x0).max(a.y1.saturating_sub(a.y0));
    let step=((span+15)/16).max(12);
    let mut points=vec![];
    for y in (a.y0.saturating_add(step/2)..a.y1).step_by(step){
        for x in (a.x0.saturating_add(step/2)..a.x1).step_by(step){
            let center=ai::Pos{x:x as f32+0.5,y:y as f32+0.5};
            for (dx,dy) in [(0.,0.),(3.,0.),(-3.,0.),(0.,3.),(0.,-3.),(3.,3.),(-3.,-3.)]{
                let p=ai::Pos{x:center.x+dx,y:center.y+dy};
                if valid_point(bot,p)&&bot.is_pathable(point(p)){points.push(p);break;}
            }
        }
    }
    points
}
// L0 local terrain evidence: bounded visible straight segments. No full
// route or collision guarantee; the native adapter rechecks movement legality.
fn local_segment(bot:&Bot,from:ai::Pos,to:ai::Pos,flying:bool)->bool{
    if !valid_point(bot,to)||!bot.is_visible(point(to)){return false;}
    if flying{return true;}
    let steps=(from.dist(to)/0.75).ceil().clamp(1.0,12.0) as u32;
    (1..=steps).all(|i|{let t=i as f32/steps as f32;
        let q=ai::Pos{x:from.x+(to.x-from.x)*t,y:from.y+(to.y-from.y)*t};
        valid_point(bot,q)&&bot.is_visible(point(q))&&bot.is_pathable(point(q))
    })
}
fn tactical_steps(bot:&Bot,from:ai::Pos,flying:bool)->Vec<ai::Pos>{
    let mut out=vec![];
    for radius in [1.5f32,3.0,4.5]{
        for i in 0..8{let angle=i as f32*std::f32::consts::TAU/8.0;
            let q=ai::Pos{x:from.x+radius*angle.cos(),y:from.y+radius*angle.sin()};
            if local_segment(bot,from,q,flying){out.push(q);}
        }
    }
    out
}
// Public game-info grids only. Never consume Expansion.alliance/base,
// SDK enemy caches or observations behind fog for strategic intelligence.
fn map_atlas(bot:&Bot)->Arc<skylyn_sc2::match_geography::Atlas>{
    use skylyn_sc2::match_geography::{Atlas,Tile};
    let a=&bot.game_info.playable_area;let width=a.x1.saturating_sub(a.x0);let height=a.y1.saturating_sub(a.y0);
    if width==0||height==0||width>512||height>512{return Arc::new(Atlas::default());}
    let mut tiles=Vec::with_capacity(width*height);
    for y in a.y0..a.y1{for x in a.x0..a.x1{
        tiles.push(Tile{walk:bot.game_info.pathing_grid.get((x,y)).map(|v|v.is_empty()),
            height:bot.game_info.terrain_height.get((x,y)).copied()});
    }}
    Arc::new(Atlas::new(a.x0 as u32,a.y0 as u32,width as u32,height as u32,tiles))
}
fn site_surveys(bot:&Bot)->Vec<skylyn_sc2::match_intel::SiteSurvey>{
    use skylyn_sc2::match_intel::SiteSurvey;
    let mut out=vec![];
    for e in &bot.expansions{
        let site=pos(e.loc);let center=pos(e.center);
        if !valid_point(bot,site)||!valid_point(bot,center){continue;}
        // Sample the entire bounded resource-center neighborhood, not just
        // the townhall center. Missing/fogged cells make a partial survey.
        let complete=bot.is_visible(e.loc)&&bot.is_visible(e.center)&&(-8..=8).all(|dy|(-8..=8).all(|dx|{
            let p=ai::Pos{x:center.x+dx as f32,y:center.y+dy as f32};
            !valid_point(bot,p)||bot.is_visible(point(p))
        }));
        // Membership of known map resource tags localizes only units whose
        // existence and remaining amounts are directly visible right now.
        let minerals:Vec<_>=bot.units.mineral_fields.iter().filter(|u|e.minerals.contains(&u.tag())&&visible_mineral(bot,u)).collect();
        let geysers=bot.units.vespene_geysers.iter().filter(|u|e.geysers.contains(&u.tag())&&u.is_neutral()&&
            u.is_visible()&&!u.is_snapshot()&&bot.is_visible(u.position())).count() as u32;
        if complete||!minerals.is_empty()||geysers>0{
            out.push(SiteSurvey{site,complete,mineral_patches:minerals.len() as u32,
                minerals:minerals.iter().filter_map(|u|u.mineral_contents()).map(u64::from).sum(),geysers});
        }
    }
    out
}
fn observe(bot:&Bot,frame:u64,terrain:Arc<skylyn_sc2::match_geography::Atlas>,combat:Arc<comp::Catalog>,c:&BTreeMap<J,(AbilityId,ai::Cost)>,tech:&BTreeMap<J,Vec<K>>,search:&[ai::Pos],remembered:&[ai::Pos])->ai::World {
    let visible:Vec<_>=bot.units.enemy.all.iter().filter(|u|visible_enemy(bot,u)).collect();
    let enemies=visible.iter().map(|u|(u.tag(),ai::Enemy{pos:pos(u.position()),structure:u.is_structure(),
        worker:matches!(u.type_id(),UnitTypeId::Probe|UnitTypeId::SCV|UnitTypeId::Drone),
        detail:ai::EnemyDetails{kind:match kind(u.type_id()){K::Other=>None,k=>Some(k)},ready:Some(u.is_ready()),attributes:attributes_mask(u.attributes()),armored:u.is_armored(),light:u.is_light(),ground_range:u.ground_range(),air_range:u.air_range(),flying:u.is_flying(),armed:u.can_attack(),energy:u.energy(),hits:u.hits(),revealed:!u.is_cloaked()||u.is_revealed()}})).collect();
    let passenger_tags:BTreeSet<_>=bot.units.my.all.iter().filter(|u|real_owned(u)&&kind(u.type_id())==K::WarpPrism)
        .flat_map(|u|u.passengers().iter().map(|p|p.tag)).collect();
    let own=bot.units.my.all.iter().filter(|u|controlled_kind(u).is_some()&&!passenger_tags.contains(&u.tag())).map(|u|{let k=controlled_kind(u).unwrap_or(K::Other);
        let local=k.army()||k.temporary()||matches!(k,K::Probe|K::PhotonCannon);
        (u.tag(),ai::Own{
        kind:k,pos:pos(u.position()),ready:u.is_ready(),order:order(bot,u,c),
        shield_fraction:u.shield_percentage(),assigned:u.assigned_harvesters().unwrap_or(0),
        ideal:u.ideal_harvesters().unwrap_or(0),attackable:visible.iter().filter(|e|local&&u.can_attack_unit(e)).map(|e|e.tag()).collect(),
        detail:ai::Details{flying:u.is_flying(),powered:u.is_powered(),ground_range:u.ground_range(),air_range:u.air_range(),health:u.health_percentage(),energy:u.energy(),
            weapon_ready:!u.on_cooldown(),cooldown_left:u.weapon_cooldown().filter(|v|v.is_finite()&&*v>=0.0),
            movement_speed:Some(u.real_speed()).filter(|v|v.is_finite()&&*v>0.0),
            local_steps:if local&&u.is_ready()&&visible.iter().any(|e|e.can_attack()&&pos(e.position()).dist(pos(u.position()))<16.0){
                Some(tactical_steps(bot,pos(u.position()),u.is_flying()))
            }else{None},in_range:visible.iter().filter(|e|local&&u.can_attack_unit(e)&&u.in_real_range(e,0.0)).map(|e|e.tag()).collect(),
            threats:visible.iter().filter(|e|local&&e.can_attack_unit(u)&&e.in_real_range(u,1.0)).map(|e|e.tag()).collect(),
            skills:SKILLS.iter().filter(|(s,_)|skill_ability(bot,u,*s).is_some()).map(|(s,_)|*s).collect(),
            chrono:u.has_buff(BuffId::ChronoBoostEnergyCost),guardian:u.has_buff(BuffId::GuardianShield),
            alignment:u.has_buff(BuffId::VoidRaySwarmDamageBoost),oracle_beam:u.has_buff(BuffId::OracleWeapon),
            stationary_mode:matches!(u.type_id(),UnitTypeId::WarpPrismPhasing|UnitTypeId::ObserverSiegeMode),
            battery_overcharged:u.has_buff(BuffId::BatteryOvercharge),
            cargo:if kind(u.type_id())==K::WarpPrism{u.passengers().iter().map(|p|(p.tag,kind(p.type_id))).collect()}else{BTreeMap::new()},
            cargo_taken:u.cargo_space_taken(),cargo_max:u.cargo_space_max(),cargo_size:u.cargo_size()}
    })}).collect();
    let mut resources:BTreeMap<_,_>=bot.units.mineral_fields.iter().filter(|u|visible_mineral(bot,u)).map(|u|(u.tag(),ai::Resource{pos:pos(u.position()),gas:false,ideal:2,assigned:0,remaining:u.mineral_contents()})).collect();
    for u in bot.units.my.gas_buildings.iter().filter(|u|real_owned(u)&&u.is_ready()&&u.vespene_contents().unwrap_or(0)>0) {
        resources.insert(u.tag(),ai::Resource{pos:pos(u.position()),gas:true,ideal:u.ideal_harvesters().unwrap_or(3),assigned:u.assigned_harvesters().unwrap_or(0),remaining:u.vespene_contents()});
    }
    let upgrades=UPGRADES.iter().filter(|(_,id)|bot.has_upgrade(*id)).map(|(u,_)|*u).collect();
    let home=bot.units.my.townhalls.iter().filter(|u|real_owned(u)&&u.is_ready()&&u.type_id()==UnitTypeId::Nexus)
        .min_by_key(|u|u.tag()).map_or(pos(bot.start_location),|u|pos(u.position()));
    // SDK map geometry is a candidate for exploration, never proof of a neutral or hostile base.
    let mut scout_points:Vec<_>=bot.expansions.iter().map(|e|pos(e.loc)).filter(|p|p.valid()&&p.dist(home)>14.0).collect();
    scout_points.sort_by(|a,b|a.dist(home).total_cmp(&b.dist(home)));
    for p in bot.game_info.start_locations.iter().copied().map(pos) {
        if p.valid()&&p.dist(home)>14.0&&!scout_points.iter().any(|q|q.dist(p)<5.0){scout_points.push(p);}
    }
    // Native zero ideal harvesters plus no currently visible mineral patch
    // around the ready Nexus is a dry-line observation; L1 confirms persistence.
    let dry_bases=bot.units.my.townhalls.iter().filter(|u|real_owned(u)&&u.is_ready()&&u.type_id()==UnitTypeId::Nexus&&
        u.ideal_harvesters()==Some(0)&&!resources.values().any(|r|!r.gas&&r.pos.dist(pos(u.position()))<13.0))
        .map(|u|u.tag()).collect();
    let score=&bot.state.observation.score;
    let counters=(score.collected_minerals,score.collected_vespene);
    let collected=if counters.0.is_finite()&&counters.1.is_finite()&&counters.0>0.0&&counters.1>=0.0{
        Some((counters.0 as u64,counters.1 as u64))
    }else{None};
    ai::World{frame,terrain,site_surveys:site_surveys(bot),combat,economy:skylyn_sc2::match_economy::EconomyObservation{collected},bank:ai::Cost{minerals:bot.minerals,gas:bot.vespene,supply:bot.supply_left},
        supply_cap:bot.supply_cap,army_supply:bot.supply_army,home,own,enemies,resources,upgrades,scout_points,
        start_points:bot.game_info.start_locations.iter().copied().map(pos).filter(|p|p.valid()&&p.dist(home)>14.0).collect(),
        expansion_points:bot.expansions.iter().map(|e|pos(e.loc)).filter(|p|p.valid()).collect(),
        visible_points:bot.expansions.iter().map(|e|pos(e.loc)).chain(bot.game_info.start_locations.iter().copied().map(pos))
            .chain(std::iter::once(home)).chain(search.iter().copied()).chain(remembered.iter().copied())
            .filter(|p|valid_point(bot,*p)&&bot.is_visible(point(*p))).collect(),
        search_points:search.to_vec(),dry_bases,
        tech:tech.clone(),rules:c.iter().map(|(&j,&(_,cost))|(j,cost)).collect()}
}
fn supported_actor(j:J,k:K)->bool {ai::producer_supports(j,k)}
fn valid_point(bot:&Bot,p:ai::Pos)->bool {
    let a=&bot.game_info.playable_area;
    p.valid() && p.x>=a.x0 as f32&&p.y>=a.y0 as f32 && p.x<a.x1 as f32 && p.y<a.y1 as f32
}
fn placement(bot:&Bot,a:AbilityId,actor:u64,points:Vec<ai::Pos>)->Option<ai::Pos>{
    let mut points:Vec<_>=points.into_iter().filter(|p|valid_point(bot,*p)&&bot.is_visible(point(*p))).collect();
    points.dedup_by(|a,b|a.dist(*b)<0.1);
    // A dense first power field must not permanently hide every later site.
    if points.len()>64 {
        let round=u64::from(bot.state.observation.game_loop())/8;
        let chunks=(points.len()+63)/64;
        let offset=if round%2==0 {0}else{((round/2) as usize%chunks)*64};
        points.rotate_left(offset);
    }
    points.truncate(64);
    if points.is_empty(){return None;}
    let results=bot.query_placement(points.iter().map(|p|(a,point(*p),Some(actor))).collect(),true).ok()?;
    if results.len()!=points.len(){return None;}
    points.into_iter().zip(results).find_map(|(p,r)|(r==ActionResult::Success).then_some(p))
}
fn site_candidates(bot:&Bot,w:&ai::World,j:J)->Vec<ai::Pos>{
    match j {
        J::Build(K::Nexus)=>bot.expansions.iter().map(|e|pos(e.loc)).chain(std::iter::once(w.home)).filter(|p|p.valid() && bot.is_visible(point(*p))&&
            !w.own.values().any(|u|u.kind==K::Nexus&&u.pos.dist(*p)<12.0)&&!w.enemies.values().any(|e|e.pos.dist(*p)<12.0)).collect(),
        J::Build(K::Pylon)=>{
            let mut ps=Vec::new();
            let mut anchors:Vec<_>=w.own.values().filter(|u|u.ready&&(u.kind==K::Nexus||
                (matches!(u.kind,K::Gateway|K::WarpGate|K::CyberneticsCore|K::Forge|K::RoboticsFacility|K::Stargate)&&!u.detail.powered))).collect();
            anchors.sort_by_key(|u|w.own.values().filter(|p|p.kind==K::Pylon&&p.pos.dist(u.pos)<10.0).count());
            for base in anchors {
                for radius in [5.0,7.0,9.0] {for i in 0..8 {let a=i as f32*std::f32::consts::TAU/8.0;
                    ps.push(ai::Pos{x:base.pos.x+radius*a.cos(),y:base.pos.y+radius*a.sin()});}}
            }ps
        }
        J::Build(_)|J::Warp(_)=>{
            let mut ps=Vec::new();
            for s in &bot.state.observation.raw.psionic_matrix {
                // Only power from an actually observed owned unit.
                if !w.own.contains_key(&s.tag){continue;}
                for radius in [2.5,4.0,5.5] {if radius>=s.radius{continue;}for i in 0..8{
                    let a=i as f32*std::f32::consts::TAU/8.0;
                    ps.push(ai::Pos{x:s.pos.x+radius*a.cos(),y:s.pos.y+radius*a.sin()});
                }}
            }ps
        }
        _=>vec![],
    }
}
fn usable(bot:&Bot,u:&Unit,j:J,a:AbilityId)->bool{
    real_owned(u)&&u.is_ready()&&supported_actor(j,kind(u.type_id()))&&u.has_ability(a)&&
    bot.game_data.abilities.get(&a).map_or(false,|d|d.available)&&
    if matches!(j,J::Build(_)){u.is_idle()||matches!(u.ordered_ability(),Some(AbilityId::HarvestGather|AbilityId::HarvestGatherProbe|AbilityId::Move|AbilityId::MoveMove))}else{u.is_idle()&&(matches!(j,J::MergeArchon|J::RearmCarrier)||u.type_id()==UnitTypeId::Nexus||u.is_powered())}
}
// L0 candidates only for L1 demanded jobs. Queries limited to visible cells and
// at most one placement batch per job and round. SDK errors return no offer.
fn offers(bot:&Bot,w:&ai::World,jobs:&[J],plan:&ai::Plan,c:&BTreeMap<J,(AbilityId,ai::Cost)>,busy:&BTreeSet<u64>,reserved:&[ai::Pos])->Vec<ai::Offer>{
    let mut out:Vec<ai::Offer>=Vec::new();
    let mut queries=0;
    let vacant=|p:ai::Pos,offers:&[ai::Offer]|!reserved.iter().any(|q|q.dist(p)<3.5)&&!offers.iter().any(|o|o.site.map_or(false,|q|q.dist(p)<3.5));
    // Candidate collection rotates a bounded slice under prolonged contention.
    // L2 still admits in the unchanged L1 order; every fourth callback gives
    // less-probed placement requests a chance. Critical rebuilds stay first.
    let mut ordered=jobs.to_vec();
    if w.frame/8%4==3&&ordered.len()>1{
        let mut urgent=vec![];let mut rest=vec![];
        for j in ordered{if j==J::Build(K::Pylon)||(j==J::Build(K::Nexus)&&w.count(K::Nexus)==0){urgent.push(j)}else{rest.push(j)}}
        if !rest.is_empty(){let offset=(w.frame/32) as usize%rest.len();rest.rotate_left(offset);}
        urgent.extend(rest);ordered=urgent;
    }
    for j in ordered {
        let Some(&(a,cost))=c.get(&j)else{continue;};
        if !cost.fits(w.bank)||!w.ready_for(j){continue;}
        let mut actors:Vec<_>=bot.units.my.all.iter().filter(|u|!busy.contains(&u.tag())&&usable(bot,u,j,a)).collect();
        // Actual safe producer candidates; if no safe Nexus exists, the
        // strategy may still request recovery but no unsafe offer is invented.
        if j==J::Train(K::Probe)&&w.ready(K::Nexus)>1 {
            actors.retain(|u|!w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(pos(u.position()))<12.0));
        }
        let already_offered=|tag:u64|out.iter().any(|o|o.actor==tag||(o.job==J::MergeArchon&&o.target==ai::Target::Unit(tag)));
        // Prefer independent prospective actors without claiming them yet.
        if actors.iter().any(|u|!already_offered(u.tag()))&&matches!(j,J::Build(_)|J::Warp(_)){
            actors.retain(|u|!already_offered(u.tag()));
        }
        if j==J::MergeArchon{
            actors.retain(|u|kind(u.type_id())==K::DarkTemplar||u.energy().map_or(false,|e|e<50));
            for (i,u) in actors.iter().enumerate(){for v in actors.iter().skip(i+1){
                let p=pos(u.position());let q=pos(v.position());if p.dist(q)<5.0{
                    out.push(ai::Offer{job:j,actor:u.tag(),target:ai::Target::Unit(v.tag()),site:Some(ai::Pos{x:(p.x+q.x)/2.0,y:(p.y+q.y)/2.0}),cost});
                }
            }}
        }else if matches!(j,J::Build(_)) {
            if queries>=4||actors.is_empty(){continue;}
            actors.sort_by(|x,y|pos(x.position()).dist(w.home).total_cmp(&pos(y.position()).dist(w.home)));
            if j==J::Build(K::Assimilator) {
                let mut geysers:Vec<_>=bot.units.vespene_geysers.iter().filter(|u|u.is_neutral()&&u.is_visible()&&!u.is_snapshot()&&
                    bot.is_visible(u.position())&&w.near_base(pos(u.position()),12.0)&&u.vespene_contents().unwrap_or(0)>0&&
                    !w.own.values().any(|o|o.kind==K::Assimilator&&o.pos.dist(pos(u.position()))<2.0)&&vacant(pos(u.position()),&out)).collect();
                geysers.sort_by(|x,y|pos(x.position()).dist(w.home).total_cmp(&pos(y.position()).dist(w.home)));
                for g in geysers.into_iter().take(1) {
                    if let Some(u)=actors.iter().min_by(|x,y|pos(x.position()).dist(pos(g.position())).total_cmp(&pos(y.position()).dist(pos(g.position())))){
                        queries+=1;
                        if let Some(site)=placement(bot,a,u.tag(),vec![pos(g.position())]){
                            out.push(ai::Offer{job:j,actor:u.tag(),target:ai::Target::Unit(g.tag()),site:Some(site),cost});
                        }
                    }
                }
            }else{
                let mut points=site_candidates(bot,w,j);points.retain(|p|vacant(*p,&out));
                if j==J::Build(K::Nexus){points.retain(|x|plan.expansion.map_or(false,|p|p.dist(*x)<2.0));}
                if matches!(j,J::Build(K::ShieldBattery|K::PhotonCannon)) {
                    if let Some(anchor)=plan.defense{
                        points.sort_by(|a,b|a.dist(anchor).total_cmp(&b.dist(anchor)));
                    }
                }
                let Some(anchor)=points.first()else{continue;};
                actors.sort_by(|x,y|pos(x.position()).dist(*anchor).total_cmp(&pos(y.position()).dist(*anchor)));
                let u=actors[0];queries+=1;
                if let Some(site)=placement(bot,a,u.tag(),points){out.push(ai::Offer{job:j,actor:u.tag(),target:ai::Target::Point(site),site:Some(site),cost});}
            }
        } else if matches!(j,J::Warp(_)) {
            if queries>=4 {continue;}
            if let Some(u)=actors.first(){queries+=1;let mut points=site_candidates(bot,w,j);points.retain(|p|vacant(*p,&out)&&!w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(*p)<7.0));
                let objective=match plan.army{ai::Goal::Attack(p)|ai::Goal::Defend(p)=>p,_=>w.home};
                points.sort_by(|a,b|a.dist(objective).total_cmp(&b.dist(objective)));
                if let Some(site)=placement(bot,a,u.tag(),points){
                out.push(ai::Offer{job:j,actor:u.tag(),target:ai::Target::Point(site),site:Some(site),cost});
            }}
        } else {for u in actors {out.push(ai::Offer{job:j,actor:u.tag(),target:ai::Target::None,site:None,cost});}}
    }
    out
}
fn native_skill(bot:&Bot,w:&ai::World,u:&Unit,s:S,t:ai::Target)->Option<(AbilityId,Target)>{
    let a=skill_ability(bot,u,s)?;
    let d=bot.game_data.abilities.get(&a)?;
    let actor=controlled_kind(u)?;
    let from=pos(u.position());
    // Nova has version-dependent targeting: a no-target launch keeps a
    // semantic point in the intent, but only an actual legal None is sent.
    let nova_no_target=s==S::Nova&&matches!(d.target,AbilityTarget::None)&&matches!(t,ai::Target::Point(_));
    let valid_shape=nova_no_target||match (&d.target,t){
        (AbilityTarget::None|AbilityTarget::PointOrNone,ai::Target::None)|
        (AbilityTarget::Point|AbilityTarget::PointOrUnit|AbilityTarget::PointOrNone,ai::Target::Point(_))|
        (AbilityTarget::Unit|AbilityTarget::PointOrUnit,ai::Target::Unit(_))=>true,_=>false};
    if !valid_shape{return None;}
    let location=match t{
        ai::Target::None=>None,
        ai::Target::Point(p)=>{
            if !valid_point(bot,p)||!bot.is_visible(point(p)){return None;}
            if matches!(s,S::Blink|S::ShadowStride|S::AdeptShade|S::StasisWard|S::ForceField|S::PrismUnload)&&!bot.is_pathable(point(p)){return None;}
            if matches!(s,S::Storm|S::ForceField)&&w.own.values().any(|v|v.ready&&v.pos.dist(p)<3.0){return None;}
            if s==S::Nova {
                if from.dist(p)>12.0||!skylyn_sc2::match_special::safe_nova_point(w,p,u.tag())||
                    w.enemies.values().filter(|e|!e.detail.flying&&e.pos.dist(p)<2.5).count()<3{return None;}
            }
            if s==S::PrismUnload {
                if actor!=K::WarpPrism||u.type_id()!=UnitTypeId::WarpPrism||u.passengers().is_empty()||
                    from.dist(p)>5.0||!w.near_base(p,10.0)||!skylyn_sc2::match_special::safe_area(w,p,10.0){return None;}
            }
            if s==S::MassRecall {
                if !skylyn_sc2::match_special::safe_area(w,from,13.0)||from.dist(p)<24.0||
                    w.own.values().filter(|v|v.ready&&v.kind.army()&&v.pos.dist(p)<3.5).count()<3{return None;}
            }
            Some(p)
        },
        ai::Target::Unit(tag)=>{
            if matches!(s,S::Chrono|S::PrismLoad|S::BatteryRecharge|S::BatteryOvercharge){
                let v=bot.units.my.all.get(tag).filter(|v|real_owned(v)&&v.is_ready())?;
                let observed=w.own.get(&tag)?;
                if s==S::Chrono {
                    if v.has_buff(BuffId::ChronoBoostEnergyCost)||!matches!(observed.order,ai::Order::Macro(J::Train(_)|J::Research(_),_)){return None;}
                }else if s==S::PrismLoad{
                    if actor!=K::WarpPrism||u.type_id()!=UnitTypeId::WarpPrism||tag==u.tag()||
                        !skylyn_sc2::match_special::boardable(observed)||observed.detail.cargo_size>w.own.get(&u.tag())?.detail.cargo_free()||
                        from.dist(observed.pos)>5.0{return None;}
                }else if s==S::BatteryOvercharge{
                    if observed.kind!=K::ShieldBattery||observed.detail.battery_overcharged||from.dist(observed.pos)>12.0{return None;}
                }else if observed.shield_fraction.map_or(true,|f|f>=0.55)||observed.kind.temporary()||from.dist(observed.pos)>5.0{return None;}
                Some(pos(v.position()))
            }else{
                let v=bot.units.enemy.all.get(tag).filter(|v|visible_enemy(bot,v))?;
                if s==S::GravitonBeam&&(v.is_flying()||v.is_structure()||v.attributes().contains(&Attribute::Massive)){return None;}
                if s==S::Feedback&&v.energy().unwrap_or(0)<50{return None;}
                Some(pos(v.position()))
            }
        }
    };
    if let Some(p)=location{
        // Globally targeted recall/chrono and special bounded local operations
        // are checked above. Other skills require a positive native cast range.
        if !matches!(s,S::Chrono|S::MassRecall) && !nova_no_target {
            let limit=match s {S::PrismLoad|S::PrismUnload|S::BatteryRecharge=>Some(5.0),S::BatteryOvercharge=>Some(12.0),_=>None};
            let actual=d.cast_range.filter(|r|r.is_finite()&&*r>0.0);
            let range=match (actual,limit){(Some(a),Some(l))=>a.min(l),(Some(a),None)=>a,(None,Some(l))=>l,(None,None)=>return None};
            if from.dist(p)>range{return None;}
        }
    }
    Some((a,if nova_no_target{Target::None}else{native_target(t)}))
}
struct NativeSink<'a>{bot:&'a Bot,world:&'a ai::World,used:BTreeSet<u64>}
impl ai::Sink for NativeSink<'_>{
    fn invoke(&mut self,i:ai::Intent)->bool{
        let b=self.bot;
        if i.task==0||i.frame!=self.world.frame||i.frame!=u64::from(b.state.observation.game_loop())||!self.used.insert(i.actor){return false;}
        let Some(u)=b.units.my.all.get(i.actor).filter(|u|controlled_kind(u).is_some()&&u.is_ready())else{return false;};
        let Some(actor_kind)=controlled_kind(u)else{return false;};
        if !self.world.own.contains_key(&i.actor){return false;}
        let (a,t)=match i.action{
            ai::Action::Macro(o)=>{
                if o.actor!=i.actor||!real_owned(u)||actor_kind.temporary(){return false;}
                let Some((a,cost))=ability(b,o.job)else{return false;};
                if cost!=o.cost||!cost.fits(self.world.bank)||!self.world.ready_for(o.job)||!usable(b,u,o.job,a){return false;}
                if o.job==J::MergeArchon {
                    let ai::Target::Unit(partner)=o.target else{return false;};
                    let Some(v)=b.units.my.all.get(partner).filter(|v|usable(b,v,o.job,a))else{return false;};
                    if partner==i.actor||self.used.contains(&partner)||pos(u.position()).dist(pos(v.position()))>=5.0||
                        ![u,v].iter().all(|v|kind(v.type_id())==K::DarkTemplar||v.energy().map_or(false,|e|e<50))||
                        !b.game_data.abilities.get(&a).map_or(false,|d|matches!(d.target,AbilityTarget::None)){return false;}
                    self.used.insert(partner);u.command(a,Target::None,false);v.command(a,Target::None,false);return true;
                }
                if let Some(s)=o.site {
                    if !valid_point(b,s)||!b.is_visible(point(s))||placement(b,a,i.actor,vec![s]).is_none(){return false;}
                    if let ai::Target::Point(p)=o.target{if p.dist(s)>0.1{return false;}}
                    else if let ai::Target::Unit(t)=o.target{
                        if o.job!=J::Build(K::Assimilator)||!b.units.vespene_geysers.get(t).map_or(false,|g|g.is_visible()&&g.is_neutral()&&pos(g.position()).dist(s)<1.0){return false;}
                    }else{return false;}
                }else if matches!(o.job,J::Build(_)|J::Warp(_))||o.target!=ai::Target::None{return false;}
                (a,native_target(o.target))
            },
            ai::Action::Gather(t)=>{
                if u.type_id()!=UnitTypeId::Probe||!matches!(self.world.own[&i.actor].order,ai::Order::Idle|ai::Order::Gather(_)|ai::Order::Move(_)){return false;}
                if !b.units.mineral_fields.get(t).map_or(false,|m|visible_mineral(b,m)) && !b.units.my.gas_buildings.get(t).map_or(false,|g|real_owned(g)&&g.is_ready()&&g.vespene_contents().unwrap_or(0)>0){return false;}
                let Some(a)=[AbilityId::HarvestGatherProbe,AbilityId::HarvestGather].into_iter().find(|&a|u.has_ability(a)&&b.game_data.abilities.get(&a).map_or(false,|d|d.available))else{return false;};
                (a,Target::Tag(t))
            },
            ai::Action::Move(p)=>{
                if !(actor_kind.army()||actor_kind==K::Probe||actor_kind.temporary())||!valid_point(b,p){return false;}
                // Short local ground maneuvers need a pathable endpoint. Far
                // strategic exploration retains the host's own routing.
                if actor_kind.fighter()&&!u.is_flying()&&pos(u.position()).dist(p)<=5.1&&!b.is_pathable(point(p)){return false;}
                if actor_kind.army()&&self.world.own[&i.actor].detail.local_steps.is_some()&&pos(u.position()).dist(p)<=5.1&&
                    !local_segment(b,pos(u.position()),p,u.is_flying()){return false;}
                if actor_kind==K::NovaOrb&&(!b.is_visible(point(p))||!b.is_pathable(point(p))||!skylyn_sc2::match_special::safe_nova_point(self.world,p,i.actor)){return false;}
                if actor_kind==K::Shade&&(!b.is_visible(point(p))||!b.is_pathable(point(p))){return false;}
                if kind(u.type_id())==K::Probe&&!matches!(self.world.own[&i.actor].order,ai::Order::Idle|ai::Order::Gather(_)|ai::Order::Return|ai::Order::Move(_)){return false;}
                let Some(a)=[AbilityId::MoveMove,AbilityId::Move].into_iter().find(|&a|u.has_ability(a)&&b.game_data.abilities.get(&a).map_or(false,|d|d.available))else{return false;};
                (a,Target::Pos(point(p)))
            },
            ai::Action::Attack(t)=>{
                if !(actor_kind.fighter()||actor_kind==K::PhotonCannon)||!u.can_attack(){return false;}
                match t {ai::Target::Unit(t)=>if !b.units.enemy.all.get(t).map_or(false,|e|visible_enemy(b,e)&&u.can_attack_unit(e)){return false;},
                    ai::Target::Point(p)=>if !valid_point(b,p){return false;},ai::Target::None=>return false}
                let Some(a)=[AbilityId::AttackAttack,AbilityId::Attack].into_iter().find(|&a|u.has_ability(a)&&b.game_data.abilities.get(&a).map_or(false,|d|d.available))else{return false;};
                (a,native_target(t))
            },
            ai::Action::Skill(s,t)=>{
                if s==S::PrismLoad {
                    let ai::Target::Unit(passenger)=t else{return false;};
                    // Reject a second command involving the same passenger
                    // in this callback, independent of the L2 claim.
                    if self.used.contains(&passenger){return false;}
                    let Some(v)=native_skill(b,self.world,u,s,t)else{return false;};
                    self.used.insert(passenger);v
                }else{let Some(v)=native_skill(b,self.world,u,s,t)else{return false;};v}
            },
            ai::Action::Hold=>{
                if !actor_kind.army(){return false;}
                let Some(a)=[AbilityId::HoldPositionHold,AbilityId::HoldPosition].into_iter().find(|&a|u.has_ability(a)&&b.game_data.abilities.get(&a).map_or(false,|d|d.available))else{return false;};
                (a,Target::None)
            },
        };
        u.command(a,t,false);true
    }
}

#[bot]
#[derive(Default)]
struct ProtossMatch { runtime:Option<ai::Match>, last:Option<u64>, calls:u64, observed:u64,tactical_total:[u64;5],
    catalog_cache:Option<BTreeMap<J,(AbilityId,ai::Cost)>>, terrain_cache:Option<Arc<skylyn_sc2::match_geography::Atlas>>,combat_cache:Option<Arc<comp::Catalog>>,tech_cache:Option<BTreeMap<J,Vec<K>>>, search_cache:Option<Vec<ai::Pos>> }
impl Player for ProtossMatch {
    fn get_player_settings(&self)->PlayerSettings{PlayerSettings::new(Race::Protoss)}
    fn on_start(&mut self)->SC2Result<()>{
        self.runtime=Some(ai::Match::new(ai::Authority::FullOwnedParticipant));
        self.tactical_total=[0;5];
        self.catalog_cache=None;self.terrain_cache=None;self.combat_cache=None;self.tech_cache=None;self.search_cache=None;
        self.disable_fog=false;
        self.set_game_step(8);
        println!("SKYLYN_MATCH_START version=beta-1.0-rc9 scope=FullOwnedParticipant map={}",self.game_info.map_name);
        Ok(())
    }
    fn on_step(&mut self,iteration:usize)->SC2Result<()>{
        let frame=u64::from(self.state.observation.game_loop());
        if self.last.map_or(false,|f|frame<=f){return Ok(());}
        self.last=Some(frame);
        let Some(mut runtime)=self.runtime.take()else{return Ok(());};
        let tick=std::time::Instant::now();
        // Immutable game-data catalog per match; native availability is still
        // checked when generating and invoking each current offer.
        let c=self.catalog_cache.take().unwrap_or_else(||catalog(&**self));
        let t=self.tech_cache.take().unwrap_or_else(||tech(&**self,&c));
        let combat=self.combat_cache.take().unwrap_or_else(||combat_catalog(&**self,&c));
        let terrain=self.terrain_cache.take().unwrap_or_else(||map_atlas(&**self));
        let search=self.search_cache.take().unwrap_or_else(||search_grid(&**self));
        let remembered=runtime.remembered_sites();
        let w=observe(&**self,frame,Arc::clone(&terrain),Arc::clone(&combat),&c,&t,&search,&remembered);
        let observation_us=tick.elapsed().as_micros();
        // Raw action errors are observations of the previous host step, not
        // automatically attributable to a particular pending task.
        for error in &self.state.action_errors{
            println!("SKYLYN_MATCH_NATIVE_ERROR frame={frame} actor={} ability={:?} result={:?} attribution=UNCONFIRMED",error.unit,error.ability,error.result);
        }
        let phase_tick=std::time::Instant::now();
        let p=runtime.plan(&w);
        let strategy_us=phase_tick.elapsed().as_micros();
        let phase_tick=std::time::Instant::now();
        let busy=runtime.macro_busy_actors();
        let reserved:Vec<_>=runtime.pending().values().filter_map(|t|t.offer.site).collect();
        let candidates=offers(&**self,&w,&runtime.needs(&w,&p),&p,&c,&busy,&reserved);
        let offers_us=phase_tick.elapsed().as_micros();
        let phase_tick=std::time::Instant::now();
        let mut sink=NativeSink{bot:&**self,world:&w,used:BTreeSet::new()};
        let result=runtime.step(&w,&p,&candidates,&mut sink);
        let runtime_us=phase_tick.elapsed().as_micros();
        match result {
            Ok(r)=>{
                let tactics=r.tactics;
                for (total,n) in self.tactical_total.iter_mut().zip([tactics.shot_calls,tactics.maneuver_calls,tactics.skill_calls,tactics.focus_redirects,tactics.skill_conflicts]){
                    *total=total.saturating_add(u64::from(n));
                }
                self.calls+=r.issued.iter().filter(|(_,called)|*called).count() as u64;
                self.observed+=r.settled.iter().filter(|(_,_,s)|matches!(s,ai::State::ObservedOrder|ai::State::ObservedWorld)).count() as u64;
                for c in &r.commitments{println!("SKYLYN_MATCH_COMMITMENT frame={frame} id={} job={:?} state={:?} desired={} observed={} outstanding={}",c.id,c.job,c.state,c.desired,c.observed,c.outstanding);}
                for project in &r.expansion_events{
                    println!("SKYLYN_MATCH_EXPANSION frame={frame} id={} x={} y={} nexus={:?} state={:?}",project.id,project.site.x,project.site.y,project.nexus,project.state);
                }
                for (id,commitment) in &r.macro_links{println!("SKYLYN_MATCH_LINK frame={frame} task={id} commitment={commitment}");}
                for (id,commitment,job,event) in &r.order_progress{println!("SKYLYN_MATCH_ORDER frame={frame} task={id} commitment={commitment} job={job:?} progress={event:?}");}
                for (tag,id,why) in &r.releases{println!("SKYLYN_MATCH_RELEASE frame={frame} actor={tag} task={id} reason={why:?}");}
                for (tag,id,goal) in &r.assignments{println!("SKYLYN_MATCH_ASSIGN frame={frame} actor={tag} task={id} goal={goal:?}");}
                for (tag,skill,evidence) in &r.skill_evidence{println!("SKYLYN_MATCH_SKILL frame={frame} actor={tag} skill={skill:?} evidence={evidence:?}");}
                for (id,j,state) in r.settled {println!("SKYLYN_MATCH_TASK frame={frame} id={id} job={j:?} state={state:?}");}
                for (i,called) in r.issued.iter() {
                    println!("SKYLYN_MATCH_CALL frame={frame} intent={i:?} sdk_returned={called} native_acceptance=UNCONFIRMED");
                }
                if r.area_conflicts>0{println!("SKYLYN_MATCH_MICRO frame={frame} area_conflicts={}",r.area_conflicts);}
                if r.gas_transfers>0||r.mineral_transfers>0{
                    println!("SKYLYN_MATCH_TRANSFER frame={frame} to_gas={} to_minerals={}",r.gas_transfers,r.mineral_transfers);
                }
                if iteration%24==0 {
                    let ready=KINDS.iter().filter_map(|(k,_)|{let n=w.ready(*k);(n>0).then(||format!("{k:?}:{n}"))}).collect::<Vec<_>>().join(",");
                    let upgrades=w.upgrades.iter().map(|u|format!("{u:?}")).collect::<Vec<_>>().join(",");
                    let temporary=[K::HallucinatedPhoenix,K::NovaOrb,K::Shade].iter().map(|k|format!("{k:?}:{}",w.ready(*k))).collect::<Vec<_>>().join(",");
                    let cargo=w.own.values().map(|a|a.detail.cargo.len()).sum::<usize>();
                    let cohesion=r.cohesion;
                    println!("SKYLYN_MATCH_STRATEGY frame={frame} objective={:?} force={} visible_force={} air_pressure={} dry_confirmed={} productive_target={} search_points={} cohort_main={} cohort_near={} cohort_quorum={} assembling={}",
                        p.objective,p.force,p.visible_force,p.air_pressure,p.dry_confirmed,p.productive_target,w.search_points.len(),
                        cohesion.map_or(0,|c|c.main),cohesion.map_or(0,|c|c.near),cohesion.map_or(0,|c|c.quorum),cohesion.map_or(false,|c|c.assembling));
                    let econ=p.econ_facts;let enemy=p.enemy_profile;
                    let unknown_orders=self.units.my.all.iter().filter(|u|real_owned(u)&&u.ordered_ability()==Some(AbilityId::NullNull)).count();
                    let (income_known,im,ig)=econ.income.map_or((false,0,0),|(m,g)|(true,m,g));
                    println!("SKYLYN_MATCH_ECON frame={frame} income_known={} income_m={} income_g={} productive={} mineral_slots={} gas_slots={} gas_assigned={} gas_target={} worker_target={} gas_buffer={} mineral_remaining={:?} gas_remaining={:?} production_ready={} production_idle={} gas_transfers={} mineral_transfers={} budget_m={} budget_g={} focus={:?} investment={:?} enemy_air={} enemy_armored_ground={} enemy_light_ground={} enemy_cloak_seen={} unknown_order_sentinels={}",
                        income_known,im,ig,econ.productive,econ.mineral_slots,econ.gas_slots,econ.gas_assigned,p.economy.gas_workers.unwrap_or(0),p.economy.workers,p.economy.gas_buffer,econ.mineral_remaining,econ.gas_remaining,econ.production_ready,econ.production_idle,r.gas_transfers,r.mineral_transfers,r.macro_bank_after.minerals,r.macro_bank_after.gas,p.economy.focus,p.economy.investment,enemy.air,enemy.armored_ground,enemy.light_ground,enemy.cloak_seen,unknown_orders);
                    let composition=&p.composition;
                    // Compact per-kind target/observed/ready/queued/outstanding
                    // evidence. Outstanding includes pending ledger claims; it
                    // is not the count of produced units.
                    let wave=composition.targets.iter().map(|(&k,&goal)|format!("{k:?}:{goal}:{}:{}:{}:{}",
                        w.count(k),w.ready(k),w.queued(k),runtime.current_outstanding(J::Train(k),&w))).collect::<Vec<_>>().join(",");
                    println!("SKYLYN_MATCH_COMPOSITION frame={frame} active={} current={} stale={} air_weight={} ground_weight={} coverage={:?} nominal_own={:?} nominal_enemy={:?} specialist={:?} next={:?} waiting={} route_m={} route_g={} duration={:?} budget_m={} budget_g={} budget_supply={} planned_supply={} routes={} ground_ready={} air_ready={} wave={}",
                        composition.active,composition.mix.current_count,composition.mix.stale_count,composition.mix.air_weight,composition.mix.ground_weight,
                        composition.coverage,composition.nominal.map(|x|x.0),composition.nominal.map(|x|x.1),composition.specialist,composition.next,composition.waiting,composition.route_cost.minerals,composition.route_cost.gas,
                        composition.route_duration,composition.budget.minerals,composition.budget.gas,composition.budget.supply,composition.planned_supply,
                        composition.routes_considered,composition.ground_ready,composition.air_ready,wave);
                    let delta=p.roster_delta;
                    println!("SKYLYN_MATCH_TACTICS frame={frame} assessed={} threatened={} withdrawing={} recovering={} field_engaged={} field_isolated={} missing={} missing_weight={} workers_missing={} bases_missing={} ambiguous={} combat_recovery={} economy_recovery={} shot_calls={} maneuver_calls={} skill_calls={} focus_preferences={} skill_conflicts={}",
                        tactics.assessed,tactics.threatened,tactics.retreating,tactics.recovering,p.field_engaged,p.field_isolated,
                        delta.missing,delta.missing_weight,delta.workers,delta.bases,delta.ambiguous,p.combat_recovery,p.economy_recovery,
                        self.tactical_total[0],self.tactical_total[1],self.tactical_total[2],self.tactical_total[3],self.tactical_total[4]);
                    let intel=&p.intel;let ix=intel.summary;let ex=intel.expansion;let approach=intel.approach;
                    println!("SKYLYN_MATCH_INTEL frame={frame} terrain_tiles={} bases_current={} bases_stale={} base_credit={} production_current={} production_stale={} tech_current={} tech_stale={} air_signal={} robotics_signal={} gateway_signal={} templar_signal={} cloak_signal={} surveyed={} surveyed_complete={} enemy_growth={} expansion_active={} expansion_score={} expansion_route={:?} survey_age={:?} survey_complete={} survey_minerals={:?} scout={:?} scout_air={} target_role={:?} target_current={} approach={:?} approach_cost={:?} narrow={} uphill={} hold={} defensive_terrain={} secondary_quota={}",
                        w.terrain.tiles(),ix.bases_current,ix.bases_stale,ix.base_credit,ix.production_current,ix.production_stale,ix.tech_current,ix.tech_stale,
                        ix.air_signal,ix.robotics_signal,ix.gateway_signal,ix.templar_signal,ix.cloak_signal,ix.surveyed,ix.surveyed_complete,intel.enemy_growth,
                        p.expansion.is_some(),ex.score,ex.route,ex.survey_age,ex.survey_complete,ex.minerals,intel.scout.reason,intel.scout.air_required,
                        intel.target_role,intel.target_current,approach.status,approach.cost,approach.narrow,approach.uphill,approach.hold,intel.defensive_terrain,
                        intel.secondary.map_or(0,|(_,n)|n));
                    let campaign=p.campaign;let delegated=r.delegation;
                    println!("SKYLYN_MATCH_CAMPAIGN frame={frame} control_cells={} home_ground={} home_support={} expansion_ground={} scout_air_risk={} target_ground={} target_air={} target_support={} raid_ground={} raid_air={} local_threat={} emergency={} threatened_bases={} posture={:?} detour={} direct_risk={} selected_risk={} searched={} target_deferred={} deferred_targets={} scout_deferred={} deferred_scouts={} scout_age={} defensive_fighters={} ready_fighters={} delegated_fighters={} delegated_defense={} delegated_main={} delegated_raid={} delegated_scout_fighters={} delegated_other={} scout_actors={}",
                        campaign.cells,campaign.home_ground,campaign.home_support,campaign.expansion_ground,campaign.scout_air_risk,
                        campaign.target_ground,campaign.target_air,campaign.target_support,campaign.raid_ground,campaign.raid_air,
                        campaign.local_threat,campaign.emergency,campaign.threatened_bases,campaign.posture,approach.detour,approach.direct_risk,approach.selected_risk,approach.searched,
                        campaign.target_deferred,campaign.deferred_targets,campaign.scout_deferred,campaign.deferred_scouts,campaign.scout_age,campaign.defensive_fighters,
                        w.ready_army(),delegated.fighters,delegated.defense,delegated.main,delegated.raid,delegated.scout_fighters,delegated.other,delegated.scout_actors);
                    println!("SKYLYN_MATCH_FACT frame={frame} workers={} bases={} minerals={} gas={} cap={} free={} army={} phase={:?} ready={} upgrades={} pending={} blocked={} savings={} native_errors={} callback_us={} temporary={} cargo={} commitments={} accepted={} observation_us={} strategy_us={} offers_us={} runtime_us={}",
                        w.ready(K::Probe),w.ready(K::Nexus),w.bank.minerals,w.bank.gas,w.supply_cap,w.bank.supply,w.army_supply,p.phase,ready,upgrades,runtime.pending().len(),r.blocked.len(),r.savings.len(),self.state.action_errors.len(),tick.elapsed().as_micros(),temporary,cargo,runtime.commitments().len(),runtime.accepted_count(),observation_us,strategy_us,offers_us,runtime_us);
                    println!("SKYLYN_MATCH_STATUS frame={frame} bank={:?} workers={} bases={} army_supply={} goal={:?} demands={:?} pending={} native_errors_unassociated={} savings={:?}",
                    w.bank,w.count(K::Probe),w.count(K::Nexus),w.army_supply,p.army,p.demands,runtime.pending().len(),self.state.action_errors.len(),r.savings,
                    );}
            }
            Err(e)=>eprintln!("SKYLYN_MATCH_REJECT frame={frame} reason={e}"),
        }
        self.catalog_cache=Some(c);self.terrain_cache=Some(terrain);self.combat_cache=Some(combat);self.tech_cache=Some(t);self.search_cache=Some(search);
        self.runtime=Some(runtime);Ok(())
    }
    fn on_end(&self,result:GameResult)->SC2Result<()>{
        println!("SKYLYN_MATCH_END result={result:?} sdk_returned_calls={} observed_order_or_world={} unresolved={} accepted_unresolved={} shot_calls={} maneuver_calls={} skill_calls={} focus_preferences={} skill_conflicts={}",self.calls,self.observed,self.runtime.as_ref().map_or(0,|r|r.pending().len()),self.runtime.as_ref().map_or(0,|r|r.accepted_count()),self.tactical_total[0],self.tactical_total[1],self.tactical_total[2],self.tactical_total[3],self.tactical_total[4]);
        Ok(())
    }
}
fn main()->SC2Result<()>{
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args.len()==1&&args[0]=="--version"{println!("skylyn-sc2 beta-1.0-rc9");return Ok(());}
    if args.is_empty()||args.len()>2 {eprintln!("Usage: protoss-match <installed-map> [veryeasy|easy|medium|mediumhard|hard|harder|veryhard]");std::process::exit(2);}
    let difficulty=match args.get(1).map(String::as_str).unwrap_or("medium"){
        "veryeasy"=>Difficulty::VeryEasy,"easy"=>Difficulty::Easy,"medium"=>Difficulty::Medium,
        "hard"=>Difficulty::Hard,"mediumhard"=>Difficulty::MediumHard,"harder"=>Difficulty::Harder,"veryhard"=>Difficulty::VeryHard,
        _=>{eprintln!("Unknown difficulty");std::process::exit(2);}
    };
    println!("SKYLYN_MATCH_CONFIG version=beta-1.0-rc9 race=Protoss opponent=Protoss difficulty={difficulty:?} map={}",args[0]);
    run_vs_computer(&mut ProtossMatch::default(),Computer::new(Race::Protoss,difficulty,None),&args[0],LaunchOptions::default())
}
