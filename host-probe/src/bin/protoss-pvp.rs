//! SC2-PVP: Protoss vs Protoss-Computer full opening run.
//! Derived from protoss-defense (harvest/build/produce/defend with full L1-L4 admission).
//! Opponent race is Protoss; difficulty configurable via CLI arg.
//! Explicit initial worker mining + construction grant, one Nexus producer.
use rust_sc2::{action::{ActionResult, Target}, bot::Bot, prelude::*, unit::Unit};
#[path = "../combat_adapter.rs"]
mod combat_adapter;
use combat_adapter::{session_center,observe_combat};
use skylyn_sc2::{economy as e, production as p, session as s, construction as c, military as m, combat as f, supply as u};

#[bot]
#[derive(Default)]
struct ProtossPvp {
    initialized: bool,
    workforce_mode:bool,
    supply_mode:bool,
    supply_policy:Option<u::Policy>,
    trace_sequence:u64,
    session: Option<s::Session>,
    base: Option<u64>,
    last_query: Option<u64>,
    last_gateway_query: Option<u64>,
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
struct NativeSink<'a> { bot: &'a Bot, base: u64, radius: f32, defense:f::Decision }
impl s::CommandSink for NativeSink<'_> {
    fn invoke(&mut self, command: s::Command) -> bool {
        let bot = self.bot;
        match command {

            s::Command::Raid { .. } | s::Command::RaidRecovery { .. } => false,
            s::Command::Combat { actor, action } =>
                combat_adapter::invoke_combat(bot,self.defense,actor,action),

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
// Explicit L1 scenario policy, not an inferred optimal build order.
const WORKFORCE_COUNT:u32=4;
const WORKFORCE_DEADLINE:u64=8064;
const WORKFORCE_ATTEMPT_TIMEOUT:u64=1120;

impl Player for ProtossPvp {
    fn get_player_settings(&self) -> PlayerSettings { PlayerSettings::new(Race::Protoss) }

    fn on_step(&mut self, iteration: usize) -> SC2Result<()> {
        let frame = u64::from(self.state.observation.game_loop());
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
                    eprintln!("SC2-PVP BLOCKED: no initial ready Nexus");
                    return Ok(());
                };
            let o = observe(&**self, frame, tag);
            let workers = o.mining.workers.keys().copied().collect();
            let d = s::Decision {
                production: p::Decision {
                    id: 1, fixed_nexus: tag,
                    budget: p::Cost { minerals: 50, gas: 0, supply: 1.0 },
                    deadline: frame.saturating_add(if self.workforce_mode{WORKFORCE_DEADLINE}
                        else{PRODUCTION_DEADLINE_LOOPS}),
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
            println!("SC2-PVP initial decision={d:?} explicit_grant={g:?} frame={frame}");

            let gd=c::Decision { id:4,fixed_base:tag,allowed_builders:build_grants.clone(),
                min_radius:GATEWAY_MIN_RADIUS,max_radius:GATEWAY_MAX_RADIUS,
                budget:p::Cost{minerals:150,gas:0,supply:0.0},
                deadline:frame.saturating_add(GATEWAY_DEADLINE),priority:c::Priority::PylonFirst };
            let md=m::Decision { id:5,gateway_task:4,team_id:6,count:2,
                unit_budget:p::Cost{minerals:100,gas:0,supply:2.0},
                deadline:frame.saturating_add(MILITARY_DEADLINE),attempt_timeout:ZEALOT_ATTEMPT_TIMEOUT };
            let mg=m::Grant { gateway_task:4,allow_gateway:true,team_id:6,max_new_zealots:2 };
            let mo=observe_military(&**self,frame,&o,&build_grants,None,false);
            println!("gateway_decision={gd:?} military_decision={md:?} future_grant={mg:?}");
            match s::Session::new_with_military(d,g,o,cd,build_grants,co,gd,md,mg,mo) {

                Ok(mut session) => {
                    if self.workforce_mode{
                        let policy=p::BatchPolicy{count:WORKFORCE_COUNT,
                            total_budget:p::Cost{minerals:200,gas:0,supply:4.0},
                            attempt_timeout:WORKFORCE_ATTEMPT_TIMEOUT};
                        let grant=s::WorkforceGrant{production_task:session.production().decision().id,
                            producer:tag,mining_task:session.mining().id(),max_new_workers:WORKFORCE_COUNT};
                        println!("workforce_policy={policy:?} explicit_future_worker_grant={grant:?}");
                        if let Err(err)=session.enable_workforce(policy,grant){
                            eprintln!("SC2-PVP BLOCKED: {err:?}");return Ok(());
                        }
                    }
                    let Some(center)=session_center(&**self,tag) else{return Ok(());};
                    let fd=f::Decision{id:7,team:6,fixed_base:tag,center,radius:14.0,
                        rally_min:4.0,rally_max:8.0,local_radius:8.0,approach_step:4.0,
                        min_interval:8,feedback_timeout:112,deadline:frame.saturating_add(16000)};
                    let fg=f::Grant{task:7,team:6,max_members:2};
                    println!("defense_decision={fd:?} explicit_combat_grant={fg:?}");
                    match session.enable_defense(fd,fg){
                        Ok(())=>{
                            if self.supply_mode{
                                let grant=u::Grant{task:8,base:tag,
                                    builders:session.construction().expect("initial pylon").decision().allowed_builders.clone(),
                                    budget:p::Cost{minerals:100,gas:0,supply:0.0},
                                    min_radius:BUILD_MIN_RADIUS,max_radius:BUILD_MAX_RADIUS,
                                    expires:frame.saturating_add(12096)};
                                let policy=u::Policy{grant:grant.clone(),low_water:4.0,task_timeout:2688};
                                if let Err(err)=session.enable_supply(grant){
                                    eprintln!("SC2-PVP-2 BLOCKED: {err:?}");return Ok(());
                                }
                                println!("explicit_supply_policy={policy:?}");
                                self.supply_policy=Some(policy);
                            }
                            println!("{}",skylyn_sc2::trace::start_line(frame,self.workforce_mode,self.supply_mode));
                            self.session=Some(session);self.base=Some(tag);
                        }
                        Err(err)=>eprintln!("SC2-PVP BLOCKED: {err:?}"),
                    }
                }
                Err(err) => eprintln!("SC2-PVP BLOCKED: {err:?}"),
            }
            return Ok(());
        }
        let Some(base) = self.base else { return Ok(()); };
        let o = observe(&**self, frame, base);
        // Split the macro-generated Bot field from custom state without
        // assuming its private field name. Temporarily own the session.
        let Some(mut session) = self.session.take() else { return Ok(()); };
        let c = session.construction().expect("construction session");
        let extra_waiting=session.extra_pylon().map_or(false,|c|c.status()==c::Status::Waiting);
        let query = (c.status() == c::Status::Waiting || extra_waiting)
            && self.last_query.map_or(true, |f| frame.saturating_sub(f) >= QUERY_INTERVAL);
        let mut allowed = c.decision().allowed_builders.clone();
        if let Some(extra)=session.extra_pylon(){allowed.extend(extra.decision().allowed_builders.iter().copied());}
        let co = observe_build(&**self, frame, &o, &allowed, query);
        if query { self.last_query = Some(frame); }

        let source=c.evidence().filter(|_| c.status()==c::Status::Completed).map(|ev|ev.tag);
        let g=session.gateway().expect("military session");
        let gateway_query=g.status()==c::Status::Waiting && source.is_some()
            && self.last_gateway_query.map_or(true, |f| frame.saturating_sub(f)>=QUERY_INTERVAL);
        let mo=observe_military(&**self,frame,&o,&g.decision().allowed_builders,source,gateway_query);
        if gateway_query { self.last_gateway_query=Some(frame); }
        let ready_tags=mo.ready_zealots.clone();
        let defense=session.defense().expect("defense session").decision();
        let fo=observe_combat(&**self,frame,defense);
        let result = {
            let mut sink = NativeSink { bot: &**self, base, radius: RADIUS, defense };
            session.step_with_combat(o,co,mo,fo,&mut sink)
        };
        self.trace_sequence+=1;
        match result {
            Ok(report) => {
                println!("{}",skylyn_sc2::trace::step_line(self.trace_sequence,&report));
                if let Some(result)=report.supply_decision{
                    println!("supply_decision loop={frame} result={result:?}");
                }
                if iteration%32==0{
                    if let Some(facts)=session.supply_facts(){println!("supply_facts={facts:?}");}
                }
                // L1 reads only the validated report, not mutable host or ledger.
                // A new commitment may be queued for the next observation.
                if let Some(req)=self.supply_policy.as_ref().zip(session.supply_facts())
                    .and_then(|(policy,facts)|policy.decide(facts)){
                    println!("l1_supply_request={req:?}");
                    println!("l2_supply_queue={:?}",session.submit_supply(req));
                }
                if let Some(c)=session.extra_pylon(){
                    if iteration%32==0 || report.supply_decision.is_some()
                        || report.calls.iter().any(|call|call.task==c.decision().id){
                        println!("extra_pylon loop={frame} status={:?} block={:?} budget_block={:?} evidence={:?}",
                            c.status(),report.supply_block,report.supply_budget_block,c.evidence());
                    }
                }
                for call in &report.calls {
                    println!("admitted={call:?} native_acceptance=UNCONFIRMED");
                }
                for event in &report.budget_events {
                    println!("budget_event loop={frame} event={event:?} native_debit_or_refund=UNCONFIRMED");
                }
                if let Some(ev)=report.workforce_event{
                    println!("workforce_event={ev:?} attribution=UNCONFIRMED");
                }
                if iteration % 32 == 0 || !report.calls.is_empty() || !report.budget_events.is_empty()
                    || report.workforce_event.is_some() {
                    if let Some(progress)=session.production().batch_progress(){
                        println!("workforce_progress={progress:?} cumulative_grants={:?} active_new_workers={} candidates={:?} late_seen={:?}",
                            session.new_worker_grants(),session.active_new_workers(),session.production().batch_candidates(),
                            session.production().batch_late_seen());
                    }
                    println!("loop={frame} time={} bank={} supply={}/{} production={:?} production_block={:?} production_evidence={:?} mining={:?} mining_blocks={:?} reported_player_income_delta={:?} attribution=UNCONFIRMED",
                        self.time, self.minerals, self.supply_used, self.supply_cap,
                        session.production().status(), report.production_block,
                        session.production().evidence(), session.mining().status(),
                        report.mining_blocks, session.mining().income().reported_delta());

                    println!("members={:?}", session.mining().members());
                    if let Some(d)=session.defense(){
                        println!("defense={:?} base_last_ready={:?} assigned={:?} blocks={:?} attribution=UNCONFIRMED",
                            d.status(),d.base_last_ready,report.combat_assignments,report.combat_blocks);
                        for (tag,m) in d.members(){
                            println!("actor={tag} state={:?} rally={:?} target={:?} rallied={:?} attempts={} last={:?} residual={:?}",
                                m.status,m.rally,m.target,m.rallied_frame,m.attempts.len(),m.attempts.last(),m.residual);
                        }
                    }
                    if let Some(g)=session.gateway() {
                        println!("gateway={:?} attempt={:?} evidence={:?} block={:?} budget_block={:?}",
                            g.status(),g.attempt(),g.evidence(),report.gateway_block,report.gateway_budget_block);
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
                println!("{}",skylyn_sc2::trace::rejected_line(self.trace_sequence,frame));
                eprintln!("observation_rejected loop={frame} reason={err:?}");
            }
        }
        self.session = Some(session);
        Ok(())
    }

    fn on_end(&self, result: GameResult) -> SC2Result<()> {
        println!("game_result={result:?}");
        if let Some(s) = &self.session {
            println!("{}",skylyn_sc2::trace::end_line(self.trace_sequence));
            println!("final production={:?} attempt={:?} evidence={:?}",
                s.production().status(), s.production().attempt(), s.production().evidence());
            if let Some(progress)=s.production().batch_progress(){
                println!("final workforce={progress:?} acquisitions={:?} cumulative_grants={:?} active_new_workers={} grant_events={:?} candidates={:?} late_seen={:?}",
                    s.production().acquisitions(),s.new_worker_grants(),s.active_new_workers(),s.workforce_events(),s.production().batch_candidates(),
                    s.production().batch_late_seen());
            }
            if let Some(c) = s.construction() { println!("final construction={:?} attempt={:?} evidence={:?} holds={:?}", c.status(), c.attempt(), c.evidence(), s.holds()); }
            if let Some(c)=s.extra_pylon(){println!("final extra_pylon={:?} attempt={:?} evidence={:?} holds={:?}",
                c.status(),c.attempt(),c.evidence(),s.holds());}
            if let Some(g)=s.gateway(){println!("final gateway={:?} evidence={:?}",g.status(),g.evidence());}
            if let Some(m)=s.military(){println!("final military={:?} acquisitions={:?} attempts={:?} roster={:?}",
                m.status(),m.acquisitions(),m.attempts(),m.roster());}
            if let Some(d)=s.defense(){
                println!("final defense={:?} base_last_ready={:?} members={:?} attribution=UNCONFIRMED",
                    d.status(),d.base_last_ready,d.members());
            }
            println!("final mining={:?} income={:?} members={:?}",
                s.mining().status(), s.mining().income(), s.mining().members());
        }
        Ok(())
    }
}

fn difficulty_from(s: &str) -> Difficulty {
    match s.trim().to_ascii_lowercase().replace('_', "").as_str() {
        "veryeasy"   => Difficulty::VeryEasy,
        "easy"       => Difficulty::Easy,
        "medium"     => Difficulty::Medium,
        "mediumhard" => Difficulty::MediumHard,
        "hard"       => Difficulty::Hard,
        "harder"     => Difficulty::Harder,
        "veryhard"   => Difficulty::VeryHard,
        _            => Difficulty::Medium,
    }
}

fn main() -> SC2Result<()> {
    // Usage: protoss-pvp <installed-map-name> [difficulty]
    // difficulty: veryeasy | easy | medium(default) | mediumhard | hard | harder | veryhard
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.len() > 2 {
        eprintln!("Usage: cargo run --release --bin protoss-pvp -- <installed-map-name> [difficulty]");
        eprintln!("  difficulty: veryeasy | easy | medium(default) | mediumhard | hard | harder | veryhard");
        eprintln!("Example: cargo run --release --bin protoss-pvp -- AutomatonLE medium");
        std::process::exit(2);
    }
    let difficulty = args.get(1).map(|s| difficulty_from(s)).unwrap_or(Difficulty::Medium);
    let map = &args[0];

    // Protoss opening: fully authorized workforce + supply mode.
    // Harvest -> Pylon -> Gateway -> 2 Zealots -> bounded base defense.
    let mut bot = ProtossPvp::default();
    bot.workforce_mode = true;
    bot.supply_mode = true;

    println!("[protoss-pvp] self=Protoss opponent=Protoss({difficulty:?}) map={map}");
    println!("[protoss-pvp] If using CN Battle.net: launch client with -listen 127.0.0.1 -port 5000 -launch -uid s2_cn and set SC2_ATTACH_PORT=5000");

    run_vs_computer(
        &mut bot,
        Computer::new(Race::Protoss, difficulty, None),
        map,
        LaunchOptions::default(),
    )
}
