//! SC2-P04: bounded Pylon -> two Gateway commitments -> four Zealot acquisitions.
//! Explicit initial worker mining + construction grant, one Nexus producer.
use rust_sc2::{action::{ActionResult, Target}, bot::Bot, prelude::*, unit::Unit};
#[path = "../combat_adapter.rs"]
mod combat_adapter;
#[path = "../approval_bridge.rs"]
mod approval_bridge;
use std::collections::{BTreeMap,BTreeSet};
use std::time::Instant;
use skylyn_sc2::{fleet as fl,portfolio as pf,native_fleet as nf,combat as f, operation as op,navigation as nav,local_graph as graph,economy as e, production as p, session as s, construction as c, military as m, supply as u};

#[bot]
#[derive(Default)]
struct ProtossMilitary {
    initialized: bool,
    session: Option<s::Session>,
    base: Option<u64>,
    last_query: Option<u64>,
    last_gateway_query: Option<u64>,
    supply_policy: Option<u::Policy>,
    trace_sequence: u64,
    inject_no_call: bool,
    expect_gateway_loss: bool,
    defense_mode: bool,
    objective:Option<e::Pos>,
    recovery_mode:bool,
    graph_mode:bool,
    fleet_objectives:Option<[e::Pos;2]>,
    fleet_accepted:u64,
    approval_bridge:Option<approval_bridge::Bridge>,
    no_call_injected: std::cell::Cell<bool>,
    last_callback_started: Option<Instant>,
    last_callback_frame: Option<u64>,
}

/// Emits one wall-clock timing record even when on_step exits early. These
/// measurements diagnose host scheduling and synchronous approval waits;
/// they are not SC2 game time and do not imply that the game was paused.
struct RuntimeTiming {
    started: Instant,
    iteration: usize,
    frame: u64,
    interval_us: Option<u64>,
    frame_delta: Option<i64>,
}
impl Drop for RuntimeTiming {
    fn drop(&mut self) {
        let elapsed = self.started.elapsed().as_micros().min(u64::MAX as u128) as u64;
        println!(concat!("SKYLYN_RUNTIME_TIMING ",
            "{{\"schema\":1,\"iteration\":{},\"frame\":{},",
            "\"callback_elapsed_us\":{},\"callback_interval_us\":{},\"frame_delta\":{}}}"),
            self.iteration, self.frame, elapsed,
            self.interval_us.map_or("null".to_string(),|v|v.to_string()),
            self.frame_delta.map_or("null".to_string(),|v|v.to_string()));
    }
}

fn real_probe(u: &Unit) -> bool {
    u.type_id() == UnitTypeId::Probe && u.is_mine() && u.is_ready()
        && !u.is_hallucination() && !u.is_placeholder()
}

// L0: known semantic mapping; use the actual reported ability ID.
// Missing query or missing rule data is not equivalent to unavailable.
fn gather_ability(bot: &Bot, worker: &Unit) -> Result<Option<AbilityId>, ()> {
    let abilities = worker.abilities().ok_or(())?;
    let mut unknown = false;
    for id in [AbilityId::HarvestGatherProbe, AbilityId::HarvestGather] {
        if !abilities.contains(&id) { continue; }
        match bot.game_data.abilities.get(&id) {
            Some(data) if data.available => return Ok(Some(id)),
            Some(_) => {},
            None => unknown = true,
        }
    }
    if unknown { Err(()) } else { Ok(None) }
}

fn position(u: &Unit) -> e::Pos {
    let p = u.position();
    e::Pos { x: p.x, y: p.y }
}

fn observe(bot: &Bot, frame: u64, fixed: u64) -> s::Observation {
    let data = bot.game_data.units.get(&UnitTypeId::Probe);
    let ability = data.and_then(|d| d.ability);
    let probe_rule = data.and_then(|d| {
        let a = bot.game_data.abilities.get(&d.ability?)?;
        Some(p::Rule {
            cost: p::Cost { minerals: d.mineral_cost, gas: d.vespene_cost, supply: d.food_required },
            available: d.available && a.available,
        })
    });
    let nexus = bot.units.my.structures.iter()
        .find(|u| u.tag() == fixed && u.type_id() == UnitTypeId::Nexus
            && u.is_mine() && !u.is_placeholder() && !u.is_hallucination());
    let producer = nexus.map(|u| p::Nexus {
        tag: u.tag(), ready: u.is_ready(), idle: u.is_idle(),
        train_probe_available: ability.and_then(|id|
            u.abilities().map(|a| a.contains(&id))),
        probe_order_observed: ability.map_or(false, |id| u.ordered_ability() == Some(id)),
    });
    let base = nexus.filter(|u| u.is_ready()).map(|u| (u.tag(), position(u)));
    let workers: std::collections::BTreeMap<_, _> = bot.units.my.workers.iter()
        .filter(|u| real_probe(u))
        .map(|u| {
            let order = match u.ordered_ability() {
                None => e::Order::Idle,
                Some(AbilityId::HarvestGatherProbe | AbilityId::HarvestGather) =>
                    u.target_tag().map_or(e::Order::Other, e::Order::Gather),
                Some(AbilityId::HarvestReturnProbe | AbilityId::HarvestReturn) => e::Order::Return,
                _ => e::Order::Other,
            };
            (u.tag(), e::Worker {
                pos: position(u), order,
                gather_available: gather_ability(bot, u).ok().map(|a| a.is_some()),
            })
        }).collect();
    let patches = bot.units.mineral_fields.iter()
        .filter(|u| u.is_visible() && u.is_neutral() && u.is_mineral())
        .map(|u| (u.tag(), e::Patch {
            pos: position(u), visible_neutral_mineral: true, contents: u.mineral_contents(),
        })).collect();
    let score = bot.state.observation.score.collected_minerals;
    s::Observation {
        production: p::Observation {
            frame, probe_rule, nexus: producer,
            ready_probes: workers.keys().copied().collect(),
            resources: p::Cost { minerals: bot.minerals, gas: bot.vespene, supply: bot.supply_left as f32 },
        },
        mining: e::Observation {
            frame, base, workers, patches,
            collected_minerals: Some(score).filter(|v| v.is_finite() && *v >= 0.0),
        },
    }
}

// Native L4 boundary. Session has already checked the task, authority and
// current observation. Recheck SDK-side identity/ability synchronously.
// No SDK Unit handles escape to L0/L1/L2/L3.
struct NativeSink<'a> {
    bot: &'a Bot,
    base: u64,
    radius: f32,
    fail_first_zealot: Option<&'a std::cell::Cell<bool>>,
    defense:Option<f::Decision>,
    operation:Option<op::Decision>,
    navigation:Option<nav::Policy>,
    graph:Option<graph::Policy>,
    fleet_gate:Option<&'a mut nf::Gate>,
    fleet_policies:&'a BTreeMap<u64,(op::Decision,nav::Policy)>,
}
impl s::CommandSink for NativeSink<'_> {
    fn invoke_fleet(&mut self,permit:fl::Permit,command:s::Command)->bool{
        let Some(gate)=self.fleet_gate.as_deref_mut() else{return false;};
        let bot=self.bot;
        let policy=self.fleet_policies.get(&permit.task.task).copied();
        gate.dispatch(permit,command,||{
            let Some((d,n))=policy else{return false;};
            match command{
                s::Command::RaidRecovery{actor,phase,plan}=>
                    combat_adapter::current_move_edge(bot,d,actor,plan.via,plan.lookahead)
                    && combat_adapter::invoke_recovery(bot,d,n,phase,actor,plan),
                s::Command::Raid{actor,phase,action}=>
                    (match action{f::Action::Move{point,..}=>combat_adapter::current_move_edge(bot,d,actor,point,point),_=>true})
                    && combat_adapter::invoke_raid(bot,d,phase,actor,action),
                _=>false,
            }
        })
    }
    fn invoke(&mut self, command: s::Command) -> bool {
        if self.fleet_gate.is_some() && matches!(command,s::Command::Raid{..}|s::Command::RaidRecovery{..}|s::Command::Combat{..}){return false;}
        let bot = self.bot;
        match command {
            s::Command::RaidRecovery {actor,phase,plan}=>self.operation.zip(self.navigation).map_or(false,|(d,n)|
                (self.graph.is_none() || combat_adapter::current_move_edge(bot,d,actor,plan.via,plan.lookahead))
                && combat_adapter::invoke_recovery(bot,d,n,phase,actor,plan)),
            s::Command::Raid { actor, phase, action } => self.operation.map_or(false,|d|
                (self.graph.is_none() || match action{f::Action::Move{point,..}=>
                    combat_adapter::current_move_edge(bot,d,actor,point,point),_=>true})
                && combat_adapter::invoke_raid(bot,d,phase,actor,action)),
            s::Command::Combat { actor, action } => self.defense.map_or(false,|d|
                combat_adapter::invoke_combat(bot,d,actor,action)),

            s::Command::BuildGateway { worker, site, power_source } => {
                let Some(w) = bot.units.my.workers.iter().find(|u| u.tag() == worker && real_probe(u))
                    else { return false; };
                if !interruptible(bot,w) { return false; }
                let Some(base) = bot.units.my.structures.iter().find(|u| u.tag() == self.base
                    && u.type_id() == UnitTypeId::Nexus && u.is_mine() && u.is_ready()
                    && !u.is_placeholder() && !u.is_hallucination()) else { return false; };
                let point = Point2::new(site.x,site.y);
                if !gateway_site(bot,position(base),point,power_source) { return false; }
                let Some((id,rule)) = gateway_rule(bot) else { return false; };
                if !rule.available || !w.has_ability(id) { return false; }
                let Ok(results) = bot.query_placement(vec![(id,point,Some(worker))],true)
                    else { return false; };
                if results.len() != 1 || results[0] != ActionResult::Success { return false; }
                w.command(id,Target::Pos(point),false);
                true
            },
            s::Command::TrainZealot { gateway } => {
                // Explicit fault experiment: prove that a definite L4 no-call
                // releases only this Attempt and leaves the Session runnable.
                // No SDK command is issued on the injected branch.
                if let Some(injected)=self.fail_first_zealot {
                    if !injected.get(){injected.set(true);return false;}
                }
                let Some(g) = bot.units.my.structures.iter().find(|u| u.tag() == gateway
                    && real_gateway(u) && u.is_ready() && u.is_powered() && u.is_idle())
                    else { return false; };
                let Some((id,rule)) = zealot_rule(bot) else { return false; };
                if !rule.available || !g.has_ability(id) { return false; }
                g.command(id,Target::None,false);
                true
            },
            s::Command::BuildPylon { worker, site } => {
                let Some(w) = bot.units.my.workers.iter().find(|u| u.tag() == worker && real_probe(u))
                    else { return false; };
                if !interruptible(bot, w) { return false; }
                let Some(base) = bot.units.my.structures.iter().find(|u| u.tag() == self.base
                    && u.type_id() == UnitTypeId::Nexus && u.is_mine() && u.is_ready()
                    && !u.is_placeholder() && !u.is_hallucination()) else { return false; };
                let point = Point2::new(site.x, site.y);
                if !site_in_scope(bot, position(base), point) { return false; }
                let Some((id, rule)) = pylon_rule(bot) else { return false; };
                if !rule.available || !w.has_ability(id) { return false; }
                let Ok(results) = bot.query_placement(vec![(id, point, Some(worker))], true)
                    else { return false; };
                if results.len() != 1 || results[0] != ActionResult::Success { return false; }
                w.command(id, Target::Pos(point), false);
                true
            },
            s::Command::TrainProbe { nexus } => {
                let Some(n) = bot.units.my.structures.iter().find(|u|
                    u.tag() == nexus && u.type_id() == UnitTypeId::Nexus
                    && u.is_mine() && u.is_ready() && u.is_idle()
                    && !u.is_placeholder() && !u.is_hallucination()) else { return false; };
                let Some(data) = bot.game_data.units.get(&UnitTypeId::Probe) else { return false; };
                let Some(id) = data.ability else { return false; };
                if !data.available || !n.has_ability(id)
                    || !bot.game_data.abilities.get(&id).map_or(false, |a| a.available) {
                    return false;
                }
                n.command(id, Target::None, false);
                true
            }
            s::Command::Gather { worker, mineral } => {
                let Some(w) = bot.units.my.workers.iter().find(|u|
                    u.tag() == worker && real_probe(u) && u.is_idle()) else { return false; };
                let Some(m) = bot.units.mineral_fields.iter().find(|u|
                    u.tag() == mineral && u.is_visible() && u.is_neutral()
                    && u.is_mineral() && u.mineral_contents().map_or(false, |n| n > 0))
                    else { return false; };
                let Some(base) = bot.units.my.structures.iter().find(|u|
                    u.tag() == self.base && u.type_id() == UnitTypeId::Nexus
                    && u.is_mine() && u.is_ready() && !u.is_placeholder()
                    && !u.is_hallucination()) else { return false; };
                let a = position(base);
                let b = position(m);
                let dist2 = (a.x - b.x).powi(2) + (a.y - b.y).powi(2);
                if !dist2.is_finite() || dist2 > self.radius.powi(2) { return false; }
                let Ok(Some(id)) = gather_ability(bot, w) else { return false; };
                w.command(id, Target::Tag(mineral), false);
                true
            }
        }
    }
}


const BUILD_MIN_RADIUS: f32 = 4.0;
const BUILD_MAX_RADIUS: f32 = 9.0;
const BUILD_DEADLINE_LOOPS: u64 = 2688;
const QUERY_INTERVAL: u64 = 16;
const MAX_BUILDERS_PER_QUERY: usize = 8;

fn pylon_rule(bot: &Bot) -> Option<(AbilityId, c::Rule)> {
    let d = bot.game_data.units.get(&UnitTypeId::Pylon)?;
    let id = d.ability?;
    let a = bot.game_data.abilities.get(&id)?;
    Some((id, c::Rule {
        cost: p::Cost { minerals: d.mineral_cost, gas: d.vespene_cost, supply: d.food_required },
        available: d.available && a.available, supply_provided: d.food_provided,
    }))
}

fn interruptible(bot: &Bot, u: &Unit) -> bool {
    if !real_probe(u) || u.is_carrying_resource() { return false; }
    if u.is_idle() { return true; }
    if u.orders().len() != 1 { return false; }
    if !matches!(u.ordered_ability(), Some(AbilityId::HarvestGatherProbe | AbilityId::HarvestGather)) {
        return false;
    }
    let Some(tag) = u.target_tag() else { return false; };
    bot.units.mineral_fields.iter().any(|m| m.tag() == tag && m.is_visible()
        && m.is_neutral() && m.is_mineral() && m.mineral_contents().map_or(false, |n| n > 0))
}

fn site_in_scope(bot: &Bot, center: e::Pos, p: Point2) -> bool {
    let d2 = (p.x-center.x).powi(2) + (p.y-center.y).powi(2);
    if !d2.is_finite() || p.x < 1.0 || p.y < 1.0
        || d2 < BUILD_MIN_RADIUS.powi(2) || d2 > BUILD_MAX_RADIUS.powi(2) { return false; }
    // Query only currently visible candidate footprints, not fogged
    // placements. Avoid nearby observed mineral fields (heuristic).
    if ![-1.0_f32, 0.0, 1.0].iter().all(|dx|
        [-1.0_f32, 0.0, 1.0].iter().all(|dy|
            bot.is_visible(((p.x+dx) as usize, (p.y+dy) as usize)))) { return false; }
    !bot.units.mineral_fields.iter().filter(|m| m.is_visible() && m.is_neutral() && m.is_mineral())
        .any(|m| { let q = m.position(); (q.x-p.x).powi(2)+(q.y-p.y).powi(2) < 2.5_f32.powi(2) })
}

fn observe_build(bot: &Bot, frame: u64, o: &s::Observation,
    allowed: &std::collections::BTreeSet<u64>, query: bool) -> c::Observation {
    let rule = pylon_rule(bot);
    let builders: std::collections::BTreeMap<_,_> = bot.units.my.workers.iter()
        .filter(|u| real_probe(u) && allowed.contains(&u.tag()))
        .map(|u| (u.tag(), c::Builder {
            ability: rule.and_then(|(id, _)| u.abilities().map(|a| a.contains(&id))),
            interruptible: interruptible(bot, u),
        })).collect();
    let pylons = bot.units.my.structures.iter()
        .filter(|u| u.type_id() == UnitTypeId::Pylon && u.is_mine()
            && !u.is_placeholder() && !u.is_hallucination())
        .map(|u| (u.tag(), c::Pylon { pos: position(u), progress: u.build_progress() })).collect();
    let power_sources = bot.state.observation.raw.psionic_matrix.iter()
        .map(|p| (p.tag, p.radius)).collect();
    let mut sites = std::collections::BTreeMap::new();
    if let (true, Some((id, rule)), Some((_, center))) = (query, rule, o.mining.base) {
        if rule.available && bot.minerals >= rule.cost.minerals && bot.vespene >= rule.cost.gas {
            // Bounded 16 candidate positions, up to eight builders, one
            // batch request. No unwrap on missing native query result.
            let offsets = [(4,0),(-4,0),(0,4),(0,-4),(6,0),(-6,0),(0,6),(0,-6),
                (4,4),(4,-4),(-4,4),(-4,-4),(6,4),(6,-4),(-6,4),(-6,-4)];
            let positions: Vec<_> = offsets.iter().map(|&(x,y)|
                Point2::new(center.x.round()+x as f32, center.y.round()+y as f32))
                .filter(|p| site_in_scope(bot, center, *p)).collect();
            let mut requests = Vec::new();
            let mut keys = Vec::new();
            // Rotate the bounded subset across query epochs, so workers
            // beyond the first eight are not permanently ignored.
            let eligible: Vec<_> = builders.iter().filter_map(|(&tag,b)|
                (b.interruptible && b.ability == Some(true)).then_some(tag)).collect();
            let start = if eligible.is_empty() { 0 } else { (frame / QUERY_INTERVAL) as usize % eligible.len() };
            for tag in eligible.iter().cycle().skip(start).take(eligible.len().min(MAX_BUILDERS_PER_QUERY)) {
                for &p in &positions {
                    requests.push((id,p,Some(*tag)));
                    keys.push((*tag,p));
                }
            }
            if !requests.is_empty() {
                match bot.query_placement(requests, true) {
                    Ok(results) if results.len() == keys.len() => {
                        for ((tag,p),result) in keys.into_iter().zip(results) {
                            sites.entry(tag).or_insert_with(Vec::new).push(c::Site {
                                pos: e::Pos { x:p.x,y:p.y }, visible:true,
                                placement_ok: result == ActionResult::Success,
                            });
                        }
                    }
                    _ => eprintln!("placement_query_unconfirmed frame={frame}"),
                }
            } else if positions.is_empty() {
                for tag in eligible { sites.insert(tag, Vec::new()); }
            }
        }
    }
    c::Observation { frame, rule: rule.map(|(_,r)| r), builders, sites, pylons,
        power_sources, supply_cap: bot.state.observation.common.food_cap }
}


const GATEWAY_MIN_RADIUS: f32 = 4.0;
const GATEWAY_MAX_RADIUS: f32 = 13.0;
const GATEWAY_DEADLINE: u64 = 5376;
const MILITARY_DEADLINE: u64 = 8960;
const ZEALOT_ATTEMPT_TIMEOUT: u64 = 1792;

fn real_gateway(u: &Unit) -> bool {
    u.type_id() == UnitTypeId::Gateway && u.is_mine()
        && !u.is_placeholder() && !u.is_hallucination()
}

fn gateway_rule(bot: &Bot) -> Option<(AbilityId,c::Rule)> {
    let d = bot.game_data.units.get(&UnitTypeId::Gateway)?;
    let id = d.ability?;
    let a = bot.game_data.abilities.get(&id)?;
    Some((id,c::Rule { cost:p::Cost { minerals:d.mineral_cost,gas:d.vespene_cost,supply:d.food_required },
        available:d.available && a.available,supply_provided:d.food_provided }))
}

fn zealot_rule(bot: &Bot) -> Option<(AbilityId,p::Rule)> {
    let d = bot.game_data.units.get(&UnitTypeId::Zealot)?;
    let id = d.ability?;
    let a = bot.game_data.abilities.get(&id)?;
    Some((id,p::Rule { cost:p::Cost { minerals:d.mineral_cost,gas:d.vespene_cost,supply:d.food_required },
        available:d.available && a.available }))
}

fn source_power(bot: &Bot, tag: u64) -> Option<(Point2,f32)> {
    let p = bot.units.my.structures.iter().find(|u| u.tag() == tag
        && u.type_id() == UnitTypeId::Pylon && u.is_mine() && u.is_ready()
        && !u.is_placeholder() && !u.is_hallucination())?;
    let source = bot.state.observation.raw.psionic_matrix.iter().find(|s| s.tag == tag)?;
    (source.radius.is_finite() && source.radius > 2.2).then_some((p.position(),source.radius))
}

fn gateway_site(bot: &Bot, center: e::Pos, p: Point2, source: u64) -> bool {
    let d2 = (p.x-center.x).powi(2)+(p.y-center.y).powi(2);
    if !d2.is_finite() || p.x < 2.0 || p.y < 2.0
        || d2 < GATEWAY_MIN_RADIUS.powi(2) || d2 > GATEWAY_MAX_RADIUS.powi(2) { return false; }
    let Some((q,r)) = source_power(bot,source) else { return false; };
    let d2 = (p.x-q.x).powi(2)+(p.y-q.y).powi(2);
    if !d2.is_finite() || d2 > (r-2.2).powi(2) || d2 < 2.5_f32.powi(2) { return false; }
    // Only visible candidate footprints. Host placement query is
    // authoritative; this margin is a deliberately conservative filter.
    if ![-1.5_f32,0.0,1.5].iter().all(|dx| [-1.5_f32,0.0,1.5].iter().all(|dy|
        bot.is_visible(((p.x+dx) as usize,(p.y+dy) as usize)))) { return false; }
    !bot.units.mineral_fields.iter().filter(|m| m.is_visible() && m.is_neutral() && m.is_mineral())
        .any(|m| { let q=m.position(); (q.x-p.x).powi(2)+(q.y-p.y).powi(2) < 3.0_f32.powi(2) })
}

fn observe_military(bot: &Bot, frame:u64, o:&s::Observation,
    allowed:&std::collections::BTreeSet<u64>, source:Option<u64>, query:bool) -> m::Observation {
    let rule=gateway_rule(bot);
    let zealot=zealot_rule(bot);
    let builders:std::collections::BTreeMap<_,_>=bot.units.my.workers.iter()
        .filter(|u| real_probe(u) && allowed.contains(&u.tag()))
        .map(|u| (u.tag(),c::Builder {
            ability:rule.and_then(|(id,_)| u.abilities().map(|a| a.contains(&id))),
            interruptible:interruptible(bot,u),
        })).collect();
    let gateways=bot.units.my.structures.iter().filter(|u| real_gateway(u))
        .map(|u| (u.tag(),m::Gateway { pos:position(u),progress:u.build_progress(),
            powered:u.is_powered(),idle:u.is_idle(),
            train_available:zealot.and_then(|(id,_)| u.abilities().map(|a| a.contains(&id))),
            zealot_order:zealot.map_or(false, |(id,_)| u.ordered_ability()==Some(id)),
        })).collect();
    let ready_zealots=bot.units.my.units.iter()
        .filter(|u| u.type_id()==UnitTypeId::Zealot && u.is_mine() && u.is_ready()
            && !u.is_placeholder() && !u.is_hallucination())
        .map(|u| u.tag()).collect();
    let mut sites=std::collections::BTreeMap::new();
    if let (true,Some((id,rule)),Some((_,center)),Some(source))=(query,rule,o.mining.base,source) {
        if rule.available && bot.minerals>=rule.cost.minerals && bot.vespene>=rule.cost.gas {
            if let Some((q,_))=source_power(bot,source) {
                // Standard melee 3x3 half-grid centers; bounded 24
                // candidates, up to eight workers, one native batch.
                let mut positions=Vec::new();
                for dx in -4..=4 { for dy in -4..=4 {
                    let p=Point2::new(q.x.floor()+0.5+dx as f32,q.y.floor()+0.5+dy as f32);
                    if gateway_site(bot,center,p,source) { positions.push(p); }
                }}
                positions.sort_by(|a,b| {
                    let da=(a.x-center.x).powi(2)+(a.y-center.y).powi(2);
                    let db=(b.x-center.x).powi(2)+(b.y-center.y).powi(2);
                    da.total_cmp(&db).then_with(|| a.x.total_cmp(&b.x)).then_with(|| a.y.total_cmp(&b.y))
                });
                positions.truncate(24);
                let eligible:Vec<_>=builders.iter().filter_map(|(&tag,b)|
                    (b.interruptible && b.ability==Some(true)).then_some(tag)).collect();
                let start=if eligible.is_empty(){0}else{(frame/QUERY_INTERVAL) as usize % eligible.len()};
                let mut requests=Vec::new(); let mut keys=Vec::new();
                for tag in eligible.iter().cycle().skip(start).take(eligible.len().min(MAX_BUILDERS_PER_QUERY)) {
                    for &p in &positions { requests.push((id,p,Some(*tag))); keys.push((*tag,p)); }
                }
                if !requests.is_empty() {
                    match bot.query_placement(requests,true) {
                        Ok(results) if results.len()==keys.len() => {
                            for ((tag,p),result) in keys.into_iter().zip(results) {
                                sites.entry(tag).or_insert_with(Vec::new).push(c::Site {
                                    pos:e::Pos{x:p.x,y:p.y},visible:true,placement_ok:result==ActionResult::Success,
                                });
                            }
                        }
                        _=>eprintln!("gateway_placement_unconfirmed frame={frame}"),
                    }
                } else if positions.is_empty() {
                    for tag in eligible { sites.insert(tag,Vec::new()); }
                }
            }
        }
    }
    m::Observation { frame,gateway_rule:rule.map(|(_,r)|r),builders,sites,gateways,
        zealot_rule:zealot.map(|(_,r)|r),ready_zealots }
}

const RADIUS: f32 = 14.0;
const PRODUCTION_DEADLINE_LOOPS: u64 = 4032;

impl Player for ProtossMilitary {
    fn get_player_settings(&self) -> PlayerSettings { PlayerSettings::new(Race::Protoss) }

    fn on_step(&mut self, iteration: usize) -> SC2Result<()> {
        let frame = u64::from(self.state.observation.game_loop());
        let started = Instant::now();
        let previous = self.last_callback_started.replace(started);
        let previous_frame = self.last_callback_frame.replace(frame);
        let _runtime_timing = RuntimeTiming {
            started, iteration, frame,
            interval_us: previous.map(|v| v.elapsed().as_micros().min(u64::MAX as u128) as u64),
            frame_delta: previous_frame.map(|v| if frame >= v { (frame-v) as i64 } else { -1 }),
        };
        if !self.state.action_errors.is_empty() {
            eprintln!("native_action_errors={} loop={frame} correlation=UNCONFIRMED",
                self.state.action_errors.len());
        }
        if !self.initialized {
            self.initialized = true;
            // L1's bounded scenario decision, made once, not a repeated build order.
            let Some(tag) = self.units.my.structures.iter()
                .filter(|u| u.type_id() == UnitTypeId::Nexus && u.is_mine() && u.is_ready()
                    && !u.is_placeholder() && !u.is_hallucination())
                .map(|u| u.tag()).min() else {
                    eprintln!("SC2-P04 BLOCKED: no initial ready Nexus");
                    return Ok(());
                };
            let o = observe(&**self, frame, tag);
            let workers = o.mining.workers.keys().copied().collect();
            let d = s::Decision {
                production: p::Decision {
                    id: 1, fixed_nexus: tag,
                    budget: p::Cost { minerals: 50, gas: 0, supply: 1.0 },
                    deadline: frame.saturating_add(PRODUCTION_DEADLINE_LOOPS),
                },
                mining: e::Decision { id: 2, fixed_base: tag, workers, radius: RADIUS },
            };
            let g = s::Grant { producer: tag, miners: d.mining.workers.clone() };
            let cd = c::Decision {
                id: 3, fixed_base: tag, allowed_builders: d.mining.workers.clone(),
                min_radius: BUILD_MIN_RADIUS, max_radius: BUILD_MAX_RADIUS,
                budget: p::Cost { minerals: 100, gas: 0, supply: 0.0 },
                deadline: frame.saturating_add(BUILD_DEADLINE_LOOPS),
                priority: c::Priority::PylonFirst,
            };
            let build_grants = cd.allowed_builders.clone();
            let co = observe_build(&**self, frame, &o, &build_grants, false);
            println!("construction_decision={cd:?} explicit_build_grant={build_grants:?}");
            println!("SC2-P04 initial decision={d:?} explicit_grant={g:?} frame={frame}");

            let gd=c::Decision { id:4,fixed_base:tag,allowed_builders:build_grants.clone(),
                min_radius:GATEWAY_MIN_RADIUS,max_radius:GATEWAY_MAX_RADIUS,
                budget:p::Cost{minerals:150,gas:0,supply:0.0},
                deadline:frame.saturating_add(GATEWAY_DEADLINE),priority:c::Priority::PylonFirst };
            let team_members=if self.approval_bridge.is_some(){1}else{2};
            let military_count=if self.approval_bridge.is_some(){2}else{4};
            let md=m::Decision { id:5,gateway_task:4,team_id:6,count:military_count,
                unit_budget:p::Cost{minerals:100,gas:0,supply:2.0},
                deadline:frame.saturating_add(MILITARY_DEADLINE),attempt_timeout:ZEALOT_ATTEMPT_TIMEOUT };
            let mg=m::Grant { gateway_task:4,allow_gateway:true,team_id:6,max_new_zealots:military_count };
            let mo=observe_military(&**self,frame,&o,&build_grants,None,false);
            println!("gateway_decision={gd:?} military_decision={md:?} future_grant={mg:?}");
            let mut gd2=gd.clone();
            gd2.id=7;
            let policy=u::Policy{grant:u::Grant{task:8,base:tag,builders:build_grants.clone(),
                budget:p::Cost{minerals:100,gas:0,supply:0.0},
                min_radius:BUILD_MIN_RADIUS,max_radius:BUILD_MAX_RADIUS,
                expires:frame.saturating_add(MILITARY_DEADLINE)},
                low_water:4.0,task_timeout:BUILD_DEADLINE_LOOPS};
            match s::Session::new_with_military(d,g,o.clone(),cd,build_grants,co.clone(),gd,md,mg,mo.clone()) {
                Ok(mut session) => {
                    if let Err(err)=session.enable_second_gateway(gd2,&o,&co,&mo){
                        eprintln!("second_gateway_authorization_rejected={err:?}"); return Ok(());
                    }
                    if let Err(err)=session.enable_supply(policy.grant.clone()){
                        eprintln!("supply_authorization_rejected={err:?}"); return Ok(());
                    }
                    if self.defense_mode {
                        let Some(center)=combat_adapter::session_center(&**self,tag) else{return Ok(());};
                        let fd=f::Decision{id:9,team:6,fixed_base:tag,center,radius:14.0,
                            rally_min:4.0,rally_max:8.0,local_radius:8.0,approach_step:4.0,
                            min_interval:8,feedback_timeout:112,deadline:frame.saturating_add(16000)};
                        let fg=f::Grant{task:9,team:6,max_members:4};
                        if let Err(err)=session.enable_defense(fd,fg){
                            eprintln!("defense_authorization_rejected={err:?}");return Ok(());
                        }
                        println!("defense_decision={fd:?} explicit_combat_grant={fg:?}");
                    }
                    if let Some(objective)=self.objective{
                        let Some(home)=combat_adapter::session_center(&**self,tag) else{return Ok(());};
                        // Explicit operator-selected map point, NOT confirmed enemy base.
                        let od=op::Decision{id:10,team:6,fixed_base:tag,home,objective,
                            home_radius:14.0,objective_radius:6.0,corridor:16.0,step:4.0,local_radius:8.0,
                            members:2,launch_deadline:frame.saturating_add(9500),
                            raid_deadline:frame.saturating_add(14500),return_deadline:frame.saturating_add(20000),
                            contact_timeout:896,min_interval:8,feedback_timeout:224};
                        let og=op::Grant{task:10,team:6,members:2};
                        let enabled=if self.graph_mode{
                            let np=nav::Policy{task:10,team:6,max_attempts:3,max_backtrack:2.0};
                            let gp=graph::Policy{task:10,team:6,separation:2.0};
                            println!("navigation_grant={np:?} graph_grant={gp:?}");
                            session.enable_operation_with_graph(od,og,np,gp)
                        }else if self.recovery_mode{
                            let np=nav::Policy{task:10,team:6,max_attempts:3,max_backtrack:2.0};
                            println!("navigation_grant={np:?}");
                            session.enable_operation_with_navigation(od,og,np)
                        }else{session.enable_operation(od,og)};
                        if let Err(err)=enabled{
                            eprintln!("raid_authorization_rejected={err:?} objective={objective:?}");return Ok(());
                        }
                        println!("raid_decision={od:?} explicit_raid_grant={og:?}");
                    }
                    if let Some(objectives)=self.fleet_objectives{
                        let Some(home)=combat_adapter::session_center(&**self,tag) else{return Ok(());};
                        let teams=vec![fl::TeamGrant{id:70,parent:6,priority:1,max_members:team_members},
                            fl::TeamGrant{id:80,parent:6,priority:2,max_members:team_members}];
                        let entries:Vec<_>=objectives.into_iter().enumerate().map(|(i,objective)|{
                            let task=10+i as u64;let team=70+i as u64*10;
                            let decision=op::Decision{id:task,team,fixed_base:tag,home,objective,
                                home_radius:14.0,objective_radius:6.0,corridor:16.0,step:4.0,local_radius:8.0,
                                members:team_members,launch_deadline:frame.saturating_add(9500),raid_deadline:frame.saturating_add(14500),
                                return_deadline:frame.saturating_add(20000),contact_timeout:896,min_interval:8,feedback_timeout:224};
                            pf::Entry{priority:(i+1) as u16,decision,grant:op::Grant{task,team,members:team_members},
                                navigation:nav::Policy{task,team,max_attempts:3,max_backtrack:2.0},
                                graph:graph::Policy{task,team,separation:2.0}}
                        }).collect();
                        // Both pilots require explicit objectives and initial partition.
                        // Only adaptive mode can accept a one-shot external approval.
                        if let Err(err)=session.enable_evaluation_fleet(teams,entries,2.0){
                            eprintln!("fleet_authorization_rejected={err:?}");return Ok(());
                        }
                    }
                    self.supply_policy=Some(policy);
                    let start=if let Some(bridge)=&self.approval_bridge{nf::adaptive_start_line(frame,&BTreeMap::from([(10,70),(11,80)]),bridge.run()).expect("validated run ID")
                    }else if self.fleet_objectives.is_some(){nf::start_line(frame,&BTreeMap::from([(10,70),(11,80)]))
                    }else if self.graph_mode{skylyn_sc2::trace::graph_start_line(frame)
                    }else if self.recovery_mode{skylyn_sc2::trace::recovery_start_line(frame)
                    }else if self.objective.is_some(){
                        skylyn_sc2::trace::raid_start_line(frame)
                    }else if self.defense_mode{
                        skylyn_sc2::trace::military_defense_start_line(frame)
                    }else if self.inject_no_call{
                        skylyn_sc2::trace::military_no_call_start_line(frame)
                    }else if self.expect_gateway_loss{
                        skylyn_sc2::trace::military_loss_start_line(frame)
                    }else{skylyn_sc2::trace::military_start_line(frame)};
                    println!("{start}");
                    self.session = Some(session); self.base = Some(tag);
                }
                Err(err) => eprintln!("SC2-P04 BLOCKED: {err:?}"),
            }
            return Ok(());
        }
        let Some(base) = self.base else { return Ok(()); };
        let o = observe(&**self, frame, base);
        // Split the macro-generated Bot field from custom state without
        // assuming its private field name. Temporarily own the session.
        let Some(mut session) = self.session.take() else { return Ok(()); };
        let c = session.construction().expect("construction session");
        let query = (c.status() == c::Status::Waiting || session.extra_pylon().map_or(false,|p|p.status()==c::Status::Waiting))
            && self.last_query.map_or(true, |f| frame.saturating_sub(f) >= QUERY_INTERVAL);
        let allowed = c.decision().allowed_builders.clone();
        let co = observe_build(&**self, frame, &o, &allowed, query);
        if query { self.last_query = Some(frame); }

        let source=c.evidence().filter(|_| c.status()==c::Status::Completed).map(|ev|ev.tag);
        let g=session.gateway().expect("military session");
        let gateway_query=(g.status()==c::Status::Waiting || session.second_gateway().map_or(false,|g|g.status()==c::Status::Waiting)) && source.is_some()
            && self.last_gateway_query.map_or(true, |f| frame.saturating_sub(f)>=QUERY_INTERVAL);
        let mo=observe_military(&**self,frame,&o,&g.decision().allowed_builders,source,gateway_query);
        if gateway_query { self.last_gateway_query=Some(frame); }
        let ready_tags=mo.ready_zealots.clone();
        let defense=session.defense().map(|d|d.decision());
        let operation=session.operation().map(|op|op.decision());
        let navigation=session.operation().and_then(|op|op.navigation_policy());
        let graph=session.operation().and_then(|op|op.graph_policy());
        let fo=if let Some(op)=session.operation(){
            let priority=op.members().keys().copied().collect();
            Some(combat_adapter::observe_raid(&**self,frame,op.decision(),&priority,navigation.is_some()))
        }else{defense.map(|d|combat_adapter::observe_combat(&**self,frame,d))};
        let go=if graph.is_some(){
            session.operation().zip(fo.as_ref()).map(|(op,fo)|{
                let priority=op.members().keys().copied().collect();
                combat_adapter::observe_graph(&**self,op.decision(),fo,&priority)
            })
        }else{None};
        let mut fleet_policies=BTreeMap::new();
        let mut fleet_entries=Vec::new();
        if let Some(p)=session.portfolio(){
            for task in [10,11]{
                let op=p.operation(task).expect("installed native task");
                let d=op.decision();let n=op.navigation_policy().expect("installed native navigation");
                let priority:BTreeSet<_>=op.members().keys().copied().collect();
                fleet_policies.insert(task,(d,n));fleet_entries.push((d,priority));
            }
        }
        let fleet_obs=if self.fleet_objectives.is_some(){
            Some(combat_adapter::observe_fleet(&**self,frame,&fleet_entries))
        }else{None};
        let mut fleet_gate=fleet_obs.as_ref().map(|_|nf::Gate::new(frame,
            fleet_policies.iter().map(|(&task,(d,_))|(task,d.team)).collect(),ready_tags.clone()));
        let action_errors=self.state.action_errors.len();
        let result = {
            let fault=if self.inject_no_call{Some(&self.no_call_injected)}else{None};
            let mut sink = NativeSink { bot: &**self, base, radius: RADIUS,
                fail_first_zealot:fault, defense,operation,navigation,graph,
                fleet_gate:fleet_gate.as_mut(),fleet_policies:&fleet_policies };
            if let Some((fo,go))=fleet_obs{session.step_with_portfolio(o,co,mo,fo,go,&mut sink)}
            else if let Some(fo)=fo{
                if let Some(go)=go{session.step_with_graph(o,co,mo,fo,go,&mut sink)}
                else{session.step_with_combat(o,co,mo,fo,&mut sink)}
            }else{
                session.step_with_military(o,co,mo,&mut sink)
            }
        };
        self.trace_sequence+=1;
        match result {
            Ok(report) => {
                if let Some(gate)=&fleet_gate{
                    self.fleet_accepted+=1;
                    println!("{}",skylyn_sc2::trace::evaluation_step_line(self.fleet_accepted,&report).expect("evaluation report"));
                    println!("{}",gate.step_line(self.trace_sequence,self.fleet_accepted,action_errors));
                    if let Some(bridge)=&mut self.approval_bridge{bridge.after_report(&mut session,&report);}
                }else{
                println!("{}",if self.graph_mode{skylyn_sc2::trace::graph_step_line(self.trace_sequence,&report)}
                    else if self.recovery_mode{skylyn_sc2::trace::recovery_step_line(self.trace_sequence,&report)}
                    else if self.objective.is_some(){skylyn_sc2::trace::raid_step_line(self.trace_sequence,&report)}
                    else{skylyn_sc2::trace::step_line(self.trace_sequence,&report)});
                }
                if let (Some(policy),Some(facts))=(&self.supply_policy,session.supply_facts()){
                    if let Some(request)=policy.decide(facts){
                        if let Err(err)=session.submit_supply(request){eprintln!("supply_request_rejected={err:?}");}
                    }
                }
                for call in &report.calls {
                    println!("admitted={call:?} native_acceptance=UNCONFIRMED");
                }
                if iteration % 32 == 0 || !report.calls.is_empty() {
                    println!("loop={frame} time={} bank={} supply={}/{} production={:?} production_block={:?} production_evidence={:?} mining={:?} mining_blocks={:?} reported_player_income_delta={:?} attribution=UNCONFIRMED",
                        self.time, self.minerals, self.supply_used, self.supply_cap,
                        session.production().status(), report.production_block,
                        session.production().evidence(), session.mining().status(),
                        report.mining_blocks, session.mining().income().reported_delta());

                    println!("members={:?}", session.mining().members());
                    if let Some(g)=session.gateway() {
                        println!("gateway={:?} attempt={:?} evidence={:?} block={:?} budget_block={:?}",
                            g.status(),g.attempt(),g.evidence(),report.gateway_block,report.gateway_budget_block);
                    }
                    if let Some(g)=session.second_gateway(){
                        println!("second_gateway={:?} attempt={:?} evidence={:?} block={:?} budget_block={:?}",
                            g.status(),g.attempt(),g.evidence(),report.second_gateway_block,report.second_gateway_budget_block);
                    }
                    if let Some(op)=session.operation(){
                        println!("raid={:?} reason={:?} outcome={:?} members={:?}",
                            op.phase(),op.reason(),op.outcome(),op.members());
                    }
                    if let Some(d)=session.defense(){
                        println!("defense={:?} assignments={:?} blocks={:?} members={:?}",
                            d.status(),report.combat_assignments,report.combat_blocks,d.members());
                    }
                    if let Some(m)=session.military() {
                        println!("military={:?} acquired={}/{} observed_ready={} attempts={:?} roster={:?} new_grants={:?} block={:?} budget_block={:?}",
                            m.status(),m.acquired_count(),m.decision().count,
                            m.acquisitions().iter().filter(|a|ready_tags.contains(&a.tag)).count(),m.attempts(),m.roster(),
                            report.new_grants,report.military_block,report.military_budget_block);
                    }
                    if let Some(c) = session.construction() {
                        println!("construction={:?} attempt={:?} evidence={:?} handoffs={:?} build_block={:?} build_budget={:?} production_budget={:?} holds={:?}",
                            c.status(), c.attempt(), c.evidence(), report.handoffs, report.construction_block,
                            report.construction_budget_block, report.production_budget_block, session.holds());
                    }
                }
            }
            Err(err) => {
                if let Some(gate)=&fleet_gate{
                    println!("{}",nf::rejected_line(frame,self.trace_sequence,self.fleet_accepted,gate.attempts().len()));
                }else{
                println!("{}",if self.graph_mode{skylyn_sc2::trace::graph_rejected_line(self.trace_sequence,frame)}
                    else if self.recovery_mode{skylyn_sc2::trace::recovery_rejected_line(self.trace_sequence,frame)}
                    else if self.objective.is_some(){skylyn_sc2::trace::raid_rejected_line(self.trace_sequence,frame)}
                    else{skylyn_sc2::trace::rejected_line(self.trace_sequence,frame)});
                }
                eprintln!("observation_rejected loop={frame} reason={err:?}");
            },
        }
        self.session = Some(session);
        Ok(())
    }

    fn on_end(&self, result: GameResult) -> SC2Result<()> {
        println!("game_result={result:?}");
        if let Some(s) = &self.session {
            println!("{}",if self.fleet_objectives.is_some(){nf::end_line(self.trace_sequence,self.fleet_accepted)}
                else if self.graph_mode{skylyn_sc2::trace::graph_end_line(self.trace_sequence)}
                else if self.recovery_mode{skylyn_sc2::trace::recovery_end_line(self.trace_sequence)}
                else if self.objective.is_some(){skylyn_sc2::trace::raid_end_line(self.trace_sequence)}
                else{skylyn_sc2::trace::end_line(self.trace_sequence)});
            println!("final production={:?} attempt={:?} evidence={:?}",
                s.production().status(), s.production().attempt(), s.production().evidence());
            if let Some(c) = s.construction() { println!("final construction={:?} attempt={:?} evidence={:?} holds={:?}", c.status(), c.attempt(), c.evidence(), s.holds()); }
            if let Some(g)=s.gateway(){println!("final gateway={:?} evidence={:?}",g.status(),g.evidence());}
            if let Some(g)=s.second_gateway(){println!("final second_gateway={:?} evidence={:?}",g.status(),g.evidence());}
            if let Some(m)=s.military(){println!("final military={:?} acquisitions={:?} attempts={:?} roster={:?} attempt_holds={:?}",
                m.status(),m.acquisitions(),m.attempts(),m.roster(),s.military_holds());}
            println!("final mining={:?} income={:?} members={:?}",
                s.mining().status(), s.mining().income(), s.mining().members());
        }
        Ok(())
    }
}

fn main() -> SC2Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let adaptive=args.len()==9 && args[1]=="--military-fleet-adaptive";
    let approval_bridge=if adaptive{
        let bridge=args[8].parse::<u64>().ok().and_then(|wait|
            approval_bridge::Bridge::new(args[6].clone(),std::path::PathBuf::from(&args[7]),wait));
        let Some(bridge)=bridge else{eprintln!("Adaptive mode needs run ID, existing private inbox directory, wait milliseconds (100..30000).");std::process::exit(2);};
        Some(bridge)
    }else{None};
    let fleet_objectives=if adaptive || args.len()==6 && args[1]=="--military-fleet-evaluation"{
        let coordinates:Option<Vec<f32>>=args[2..6].iter().map(|s|s.parse::<f32>().ok()
            .filter(|v|v.is_finite() && (1.0..=4095.0).contains(v))).collect();
        let Some(v)=coordinates else{eprintln!("Fleet requires four finite positive map coordinates.");std::process::exit(2);};
        let points=[e::Pos{x:v[0],y:v[1]},e::Pos{x:v[2],y:v[3]}];
        if points[0]==points[1]{eprintln!("Fleet objectives must differ.");std::process::exit(2);}
        Some(points)
    }else{None};
    let objective=if fleet_objectives.is_some(){None}else if args.len()==4 && matches!(args[1].as_str(),"--military-raid"|"--military-raid-recovery"|"--military-raid-coordination"){
        match (args[2].parse::<f32>(),args[3].parse::<f32>()){
            (Ok(x),Ok(y)) if x.is_finite() && y.is_finite() && x>=1.0 && y>=1.0=>Some(e::Pos{x,y}),
            _=>{eprintln!("Raid requires finite positive map coordinates X Y.");std::process::exit(2);}
        }
    }else if args.len()==2 && matches!(args[1].as_str(),
        "--initial-military"|"--initial-military-no-call"|"--initial-military-loss"|"--military-defense"){
        None
    }else{
        eprintln!("Usage: protoss-military <installed-map-name> <--initial-military|--initial-military-no-call|--initial-military-loss|--military-defense>");
        eprintln!("       protoss-military <installed-map-name> <--military-raid|--military-raid-recovery|--military-raid-coordination> <objective-x> <objective-y>");
        eprintln!("       protoss-military <installed-map-name> --military-fleet-evaluation <x1> <y1> <x2> <y2>");
        eprintln!("       protoss-military <installed-map-name> --military-fleet-adaptive <x1> <y1> <x2> <y2> <run-id> <inbox-dir> <wait-ms>");
        eprintln!("Raid coordinates are operator-selected, not asserted enemy positions.");
        std::process::exit(2);
    };
    let mut bot=ProtossMilitary{inject_no_call:args[1]=="--initial-military-no-call",
        expect_gateway_loss:args[1]=="--initial-military-loss",
        defense_mode:args[1]=="--military-defense",objective,fleet_objectives,approval_bridge,recovery_mode:args[1]=="--military-raid-recovery",graph_mode:args[1]=="--military-raid-coordination",
        ..Default::default()};
    run_vs_computer(
        &mut bot,
        Computer::new(Race::Random, Difficulty::VeryEasy, None),
        &args[0], LaunchOptions::default(),
    )
}
