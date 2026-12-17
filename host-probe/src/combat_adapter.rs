//! Shared native combat observation and L4 adapter for bounded base defense.
use rust_sc2::{action::Target, bot::Bot, prelude::*, unit::Unit};
use skylyn_sc2::{economy as e, combat as f, operation as op, navigation as nav,local_graph as graph};
use std::collections::{BTreeMap,BTreeSet};

fn position(u: &Unit) -> e::Pos {
    let p = u.position();
    e::Pos { x: p.x, y: p.y }
}

const MOVE_IDS:[AbilityId;2]=[AbilityId::MoveMove,AbilityId::Move];
const ATTACK_IDS:[AbilityId;2]=[AbilityId::Attack,AbilityId::AttackAttack];
const HOLD_IDS:[AbilityId;2]=[AbilityId::HoldPosition,AbilityId::HoldPositionHold];

fn dist(a:e::Pos,b:e::Pos)->f64{
    (f64::from(a.x-b.x).powi(2)+f64::from(a.y-b.y).powi(2)).sqrt()
}
fn within(a:e::Pos,b:e::Pos,r:f32)->bool{
    let distance=dist(a,b);
    distance.is_finite() && distance<=f64::from(r)
}
fn real_zealot(u:&Unit)->bool{
    u.type_id()==UnitTypeId::Zealot && u.is_mine() && u.is_ready()
        && !u.is_placeholder() && !u.is_hallucination()
}
fn legal_enemy(bot:&Bot,u:&Unit)->bool{
    // No snapshots, cache, blips, hidden/cloaked undetected or
    // burrowed targets. Deliberately conservative standard melee subset.
    u.is_enemy() && u.is_visible() && !u.is_snapshot() && !u.is_hidden()
        && !u.is_placeholder() && !u.is_blip() && !u.is_flying() && !u.is_burrowed()
        && (!u.is_cloaked() || u.is_revealed()) && u.health().map_or(false,|h|h>0)
        && bot.is_visible(u.position())
}
fn native_local_target(d:f::Decision,a:&Unit,e:&Unit)->bool{
    within(position(a),d.center,d.radius) && within(position(e),d.center,d.radius-1.0)
        && within(position(a),position(e),d.local_radius) && a.can_attack_unit(e)
}
fn rally_point(d:f::Decision,p:e::Pos)->bool{
    within(p,d.center,d.rally_max) && dist(p,d.center)>=f64::from(d.rally_min)
}
fn combat_site(bot:&Bot,d:f::Decision,p:e::Pos)->bool{
    within(p,d.center,d.radius-1.0) && visible_site(bot,p)
}
fn visible_site(bot:&Bot,p:e::Pos)->bool{
    if !p.x.is_finite() || !p.y.is_finite() || p.x<1.0 || p.y<1.0{return false;}
    let tile=(p.x as usize,p.y as usize);
    if !bot.is_visible(tile) || !bot.is_pathable(tile){return false;}
    // Endpoint occupancy heuristics only. No route/footprint guarantee.
    !bot.units.my.structures.iter().chain(bot.units.enemy.structures.iter()
        .filter(|u|u.is_visible() && !u.is_snapshot()))
        .any(|u|within(p,position(u),u.radius()+0.6))
        && !bot.units.mineral_fields.iter().filter(|u|u.is_visible() && u.is_neutral())
            .any(|u|within(p,position(u),u.radius()+0.6))
}
fn combat_ability(bot:&Bot,u:&Unit,ids:&[AbilityId])->Result<Option<AbilityId>,()>{
    let available=u.abilities().ok_or(())?;
    let mut unknown=false;
    for &id in ids{
        if !available.contains(&id){continue;}
        match bot.game_data.abilities.get(&id){
            Some(data) if data.available=>return Ok(Some(id)),
            Some(_)=>{},
            None=>unknown=true,
        }
    }
    if unknown{Err(())}else{Ok(None)}
}
fn combat_order(u:&Unit)->f::Order{
    if u.is_idle(){return f::Order::Idle;}
    if u.orders().len()!=1{return f::Order::Other;}
    match u.order(){
        Some((id,Target::Pos(p),_)) if MOVE_IDS.contains(&id)=>f::Order::Move(e::Pos{x:p.x,y:p.y}),
        Some((id,Target::Tag(t),_)) if ATTACK_IDS.contains(&id)=>f::Order::Attack(t),
        Some((id,Target::None,_)) if HOLD_IDS.contains(&id)=>f::Order::Hold,
        _=>f::Order::Other,
    }
}
pub(crate) fn session_center(bot:&Bot,tag:u64)->Option<e::Pos>{
    bot.units.my.structures.iter().find(|u|u.tag()==tag && u.type_id()==UnitTypeId::Nexus
        && u.is_mine() && u.is_ready() && !u.is_placeholder() && !u.is_hallucination()).map(position)
}
fn actor_facts(bot:&Bot,u:&Unit,enemies:&[&Unit])->f::Actor{
    let attackable=enemies.iter().filter(|e|u.can_attack_unit(e)).map(|e|e.tag()).collect();
    let in_range=enemies.iter().filter(|e|u.can_attack_unit(e) && u.in_range(e,0.0))
        .map(|e|e.tag()).collect();
    f::Actor{pos:position(u),order:combat_order(u),
        move_available:combat_ability(bot,u,&MOVE_IDS).ok().map(|a|a.is_some()),
        attack_available:combat_ability(bot,u,&ATTACK_IDS).ok().map(|a|a.is_some()),
        hold_available:combat_ability(bot,u,&HOLD_IDS).ok().map(|a|a.is_some()),
        attackable,in_range}
}
fn enemy_facts(u:&Unit)->f::Enemy{
    f::Enemy{pos:position(u),visible:true,ground:true,targetable:true,hits:u.hits()}
}
pub(crate) fn observe_combat(bot:&Bot,frame:u64,d:f::Decision)->f::Observation{
    let enemies:Vec<_>=bot.units.enemy.all.iter().filter(|u|legal_enemy(bot,u)
        && within(position(u),d.center,d.radius-1.0)).collect();
    let facts=enemies.iter().map(|u|(u.tag(),enemy_facts(u))).collect();
    let actors=bot.units.my.units.iter().filter(|u|real_zealot(u))
        .map(|u|(u.tag(),actor_facts(bot,u,&enemies))).collect();
    let mut sites=Vec::new();
    // Fixed bounded grid around the L1 center; no hidden-unit queries.
    for dx in -7..=7{for dy in -7..=7{
        let p=e::Pos{x:d.center.x.round()+dx as f32*2.0,y:d.center.y.round()+dy as f32*2.0};
        if combat_site(bot,d,p){sites.push(p);}
    }}
    f::Observation{frame,actors,enemies:facts,sites}
}

/// Rechecks legal native identity, ability, range, deadline and endpoints.
/// A return is only a method return, never native acceptance.
pub(crate) fn invoke_combat(bot:&Bot,d:f::Decision,actor:u64,action:f::Action)->bool {

    let Some(u)=bot.units.my.units.iter().find(|u|u.tag()==actor && real_zealot(u))
        else{return false;};
    let Some(base)=bot.units.my.structures.iter().find(|u|u.tag()==d.fixed_base
        && u.type_id()==UnitTypeId::Nexus && u.is_mine() && u.is_ready()
        && !u.is_placeholder() && !u.is_hallucination()) else{return false;};
    if !within(position(base),d.center,1.0)
        || u64::from(bot.state.observation.game_loop())>=d.deadline
        || u.orders().len()>1 {return false;}
    let (ids,target)=match action{
        f::Action::Move{point,toward}=>{
            if !combat_site(bot,d,point){return false;}
            if let Some(tag)=toward{
                let Some(e)=bot.units.enemy.all.iter().find(|e|e.tag()==tag && legal_enemy(bot,e))
                    else{return false;};
                if !native_local_target(d,u,e) || !within(point,position(u),d.approach_step)
                    || within(point,position(u),1.0)
                    || dist(point,position(e))+0.25>=dist(position(u),position(e)){return false;}
            }else if !rally_point(d,point){return false;}
            (&MOVE_IDS[..],Target::Pos(Point2::new(point.x,point.y)))
        }
        f::Action::Attack(tag)=>{
            let Some(e)=bot.units.enemy.all.iter().find(|e|e.tag()==tag && legal_enemy(bot,e))
                else{return false;};
            if !native_local_target(d,u,e) || !u.in_range(e,0.0){return false;}
            (&ATTACK_IDS[..],Target::Tag(tag))
        }
        f::Action::Hold{rally}=>{
            if rally.map_or(false,|p|!rally_point(d,p) || !combat_site(bot,d,p)
                || !within(p,position(u),1.0)){return false;}
            (&HOLD_IDS[..],Target::None)
        }
    };
    let Ok(Some(id))=combat_ability(bot,u,ids) else{return false;};
    // Session checked task claim, grant, frame and associated
    // prior order on this same synchronous observation.
    u.command(id,target,false);
    true
}


// Operation-specific observation: a local moving window of visible
// endpoints, not a global route or fog query. All owned ready actors remain
// in the snapshot for Session consistency, with bounded candidate sampling.
pub(crate) fn observe_raid(bot:&Bot,frame:u64,d:op::Decision,priority:&BTreeSet<u64>,recovery:bool)->f::Observation{
    let enemies:Vec<_>=bot.units.enemy.all.iter().filter(|u|legal_enemy(bot,u)
        && d.in_scope(position(u))).collect();
    let facts=enemies.iter().map(|u|(u.tag(),enemy_facts(u))).collect();
    let actors:BTreeMap<_,_>=bot.units.my.units.iter().filter(|u|real_zealot(u))
        .map(|u|(u.tag(),actor_facts(bot,u,&enemies))).collect();
    let sites=raid_sites(bot,d,&actors,priority,recovery);
    f::Observation{frame,actors,enemies:facts,sites}
}
fn raid_sites(bot:&Bot,d:op::Decision,actors:&BTreeMap<u64,f::Actor>,priority:&BTreeSet<u64>,recovery:bool)->Vec<e::Pos>{
    let mut tags:Vec<_>=actors.keys().copied().collect();
    tags.sort_by_key(|t|(!priority.contains(t),*t));
    let mut sites=Vec::new();
    for tag in tags.into_iter().take(8){
        let a=actors[&tag].pos;
        if !d.in_scope(a){continue;}
        let window=if recovery{3}else{2};
        let radius=if recovery{d.step*2.0}else{d.step};
        for dx in -window..=window{for dy in -window..=window{
            let p=e::Pos{x:a.x.round()+dx as f32*2.0,y:a.y.round()+dy as f32*2.0};
            if d.in_scope(p) && within(a,p,radius) && visible_site(bot,p) && !sites.contains(&p){
                sites.push(p);
            }
        }}
    }
    sites.truncate(f::MAX_SITES);
    sites
}

pub(crate) fn invoke_raid(bot:&Bot,d:op::Decision,phase:op::Phase,actor:u64,action:f::Action)->bool{
    let frame=u64::from(bot.state.observation.game_loop());
    let Some(u)=bot.units.my.units.iter().find(|u|u.tag()==actor && real_zealot(u))
        else{return false;};
    let Some(base)=session_center(bot,d.fixed_base) else{return false;};
    if !within(base,d.home,1.0) || u.orders().len()>1{return false;}
    let target_tag=match action{
        f::Action::Attack(t)=>Some(t),f::Action::Move{toward,..}=>toward,_=>None};
    let enemies:Vec<_>=bot.units.enemy.all.iter().filter(|e|Some(e.tag())==target_tag
        && legal_enemy(bot,e) && d.in_scope(position(e))).collect();
    let mut sites=Vec::new();
    if let f::Action::Move{point,..}=action{
        if !d.in_scope(point) || !visible_site(bot,point){return false;}
        sites.push(point);
    }
    let obs=f::Observation{frame,actors:BTreeMap::from([(actor,actor_facts(bot,u,&enemies))]),
        enemies:enemies.iter().map(|e|(e.tag(),enemy_facts(e))).collect(),sites};
    if op::action_ability(&d,phase,&obs,actor,action)!=Ok(Some(true)){return false;}
    let (ids,target)=match action{
        f::Action::Move{point,..}=>(&MOVE_IDS[..],Target::Pos(Point2::new(point.x,point.y))),
        f::Action::Attack(t)=>(&ATTACK_IDS[..],Target::Tag(t)),
        f::Action::Hold{rally:None}=>(&HOLD_IDS[..],Target::None),
        _=>return false,
    };
    let Ok(Some(id))=combat_ability(bot,u,ids) else{return false;};
    u.command(id,target,false);
    true
}

/// Same current native identity/ability/visibility checks; the lookahead
/// is never sent to the SDK. Session owns stall evidence and call budgets.
pub(crate) fn invoke_recovery(bot:&Bot,d:op::Decision,policy:nav::Policy,phase:op::Phase,
    actor:u64,plan:nav::Plan)->bool{
    let frame=u64::from(bot.state.observation.game_loop());
    let Some(u)=bot.units.my.units.iter().find(|u|u.tag()==actor && real_zealot(u)) else{return false;};
    let Some(base)=session_center(bot,d.fixed_base) else{return false;};
    if !within(base,d.home,1.0) || u.orders().len()>1
        || !visible_site(bot,plan.via) || !visible_site(bot,plan.lookahead){return false;}
    let obs=f::Observation{frame,actors:BTreeMap::from([(actor,actor_facts(bot,u,&[]))]),
        enemies:BTreeMap::new(),sites:vec![plan.via,plan.lookahead]};
    if nav::geometry(&d,policy,phase,&obs,actor,plan)!=Ok(Some(true)){return false;}
    let Ok(Some(id))=combat_ability(bot,u,&MOVE_IDS) else{return false;};
    u.command(id,Target::Pos(Point2::new(plan.via.x,plan.via.y)),false);
    true
}

// Current visible/static cell assertions only, sampled locally. No route
// query or hidden pathing data: visible_site checks visibility before pathing.
fn cell(bot:&Bot,t:graph::Tile)->bool{
    graph::valid_tile(t) && visible_site(bot,e::Pos{x:t.0 as f32+0.5,y:t.1 as f32+0.5})
}
pub(crate) fn observe_graph(bot:&Bot,d:op::Decision,o:&f::Observation,priority:&BTreeSet<u64>)->graph::Snapshot{
    let radius=(2.0*d.step).ceil() as i32+1;
    let mut tags:Vec<_>=o.actors.keys().copied().collect();
    tags.sort_by_key(|t|(!priority.contains(t),*t));
    let mut tiles=BTreeSet::new();
    'sample:for tag in tags.into_iter().take(8){
        let p=o.actors[&tag].pos;
        if !d.in_scope(p) || !p.x.is_finite() || !p.y.is_finite(){continue;}
        let (cx,cy)=(p.x.floor() as i32,p.y.floor() as i32);
        // Closest rings first so cap exhaustion cannot preferentially drop
        // the immediate neighborhood of a prioritized Actor.
        for r in 0..=radius{for dx in -r..=r{for dy in -r..=r{
            if dx.abs().max(dy.abs())!=r{continue;}
            let t=(cx+dx,cy+dy);
            if !tiles.contains(&t) && cell(bot,t){tiles.insert(t);}
            if tiles.len()>=graph::MAX_TILES{break 'sample;}
        }}}
    }
    graph::Snapshot{frame:o.frame,tiles}
}
pub(crate) fn current_move_edge(bot:&Bot,d:op::Decision,actor:u64,via:e::Pos,lookahead:e::Pos)->bool{
    let Some(u)=bot.units.my.units.iter().find(|u|u.tag()==actor && real_zealot(u)) else{return false;};
    let src=position(u);
    let supported=|a,b|graph::segment_tiles(a,b,d.step)
        .map_or(false,|tiles|tiles.into_iter().all(|t|cell(bot,t)));
    supported(src,via) && (via==lookahead || supported(via,lookahead))
}

/// Single current native actor/enemy projection for several explicit tasks.
/// Site samples are interleaved by task before the global cap; graph snapshots
/// still belong to individual tasks. No hidden-map or extra SDK API calls.
pub(crate) fn observe_fleet(bot:&Bot,frame:u64,entries:&[(op::Decision,BTreeSet<u64>)])
    ->(f::Observation,BTreeMap<u64,graph::Snapshot>){
    let enemies:Vec<_>=bot.units.enemy.all.iter().filter(|u|legal_enemy(bot,u)
        && entries.iter().any(|(d,_)|d.in_scope(position(u)))).collect();
    let actors=bot.units.my.units.iter().filter(|u|real_zealot(u))
        .map(|u|(u.tag(),actor_facts(bot,u,&enemies))).collect();
    let sampled:Vec<_>=entries.iter().map(|(d,priority)|raid_sites(bot,*d,&actors,priority,true)).collect();
    let mut sites=Vec::new();
    let max=sampled.iter().map(Vec::len).max().unwrap_or(0);
    'samples:for i in 0..max{
        for list in &sampled{
            if let Some(&p)=list.get(i){
                if !sites.contains(&p){sites.push(p);}
                if sites.len()>=f::MAX_SITES{break 'samples;}
            }
        }
    }
    let o=f::Observation{frame,actors,enemies:enemies.iter().map(|e|(e.tag(),enemy_facts(e))).collect(),sites};
    let graphs=entries.iter().map(|(d,priority)|(d.id,observe_graph(bot,*d,&o,priority))).collect();
    (o,graphs)
}
