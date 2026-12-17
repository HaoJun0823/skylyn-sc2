//! SC2-P03: local Protoss economy, Probe production and Pylon construction.
//! Explicit initial worker mining + construction grant, one Nexus producer.
use rust_sc2::{action::{ActionResult, Target}, bot::Bot, prelude::*, unit::Unit};
use skylyn_sc2::{economy as e, production as p, session as s, construction as c};

#[bot]
#[derive(Default)]
struct ProtossConstruction {
    initialized: bool,
    session: Option<s::Session>,
    base: Option<u64>,
    last_query: Option<u64>,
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
struct NativeSink<'a> { bot: &'a Bot, base: u64, radius: f32 }
impl s::CommandSink for NativeSink<'_> {
    fn invoke(&mut self, command: s::Command) -> bool {
        let bot = self.bot;
        match command {
            s::Command::Combat { .. } | s::Command::Raid { .. } | s::Command::RaidRecovery { .. } => false,
            s::Command::BuildGateway { .. } | s::Command::TrainZealot { .. } => false,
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

const RADIUS: f32 = 14.0;
const PRODUCTION_DEADLINE_LOOPS: u64 = 4032;

impl Player for ProtossConstruction {
    fn get_player_settings(&self) -> PlayerSettings { PlayerSettings::new(Race::Protoss) }

    fn on_step(&mut self, iteration: usize) -> SC2Result<()> {
        let frame = u64::from(self.state.observation.game_loop());
        if !self.initialized {
            self.initialized = true;
            // L1's bounded scenario decision, made once, not a repeated build order.
            let Some(tag) = self.units.my.structures.iter()
                .filter(|u| u.type_id() == UnitTypeId::Nexus && u.is_mine() && u.is_ready()
                    && !u.is_placeholder() && !u.is_hallucination())
                .map(|u| u.tag()).min() else {
                    eprintln!("SC2-P03 BLOCKED: no initial ready Nexus");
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
            println!("SC2-P03 initial decision={d:?} explicit_grant={g:?} frame={frame}");
            match s::Session::new_with_construction(d, g, o, cd, build_grants, co) {
                Ok(session) => { self.session = Some(session); self.base = Some(tag); }
                Err(err) => eprintln!("SC2-P03 BLOCKED: {err:?}"),
            }
            return Ok(());
        }
        let Some(base) = self.base else { return Ok(()); };
        let o = observe(&**self, frame, base);
        // Split the macro-generated Bot field from custom state without
        // assuming its private field name. Temporarily own the session.
        let Some(mut session) = self.session.take() else { return Ok(()); };
        let c = session.construction().expect("construction session");
        let query = c.status() == c::Status::Waiting
            && self.last_query.map_or(true, |f| frame.saturating_sub(f) >= QUERY_INTERVAL);
        let allowed = c.decision().allowed_builders.clone();
        let co = observe_build(&**self, frame, &o, &allowed, query);
        if query { self.last_query = Some(frame); }
        let result = {
            let mut sink = NativeSink { bot: &**self, base, radius: RADIUS };
            session.step_with_construction(o, co, &mut sink)
        };
        match result {
            Ok(report) => {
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
                    if let Some(c) = session.construction() {
                        println!("construction={:?} attempt={:?} evidence={:?} handoffs={:?} build_block={:?} build_budget={:?} production_budget={:?} holds={:?}",
                            c.status(), c.attempt(), c.evidence(), report.handoffs, report.construction_block,
                            report.construction_budget_block, report.production_budget_block, session.holds());
                    }
                }
            }
            Err(err) => eprintln!("observation_rejected loop={frame} reason={err:?}"),
        }
        self.session = Some(session);
        Ok(())
    }

    fn on_end(&self, result: GameResult) -> SC2Result<()> {
        println!("game_result={result:?}");
        if let Some(s) = &self.session {
            println!("final production={:?} attempt={:?} evidence={:?}",
                s.production().status(), s.production().attempt(), s.production().evidence());
            if let Some(c) = s.construction() { println!("final construction={:?} attempt={:?} evidence={:?} holds={:?}", c.status(), c.attempt(), c.evidence(), s.holds()); }
            println!("final mining={:?} income={:?} members={:?}",
                s.mining().status(), s.mining().income(), s.mining().members());
        }
        Ok(())
    }
}

fn main() -> SC2Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 || args[1] != "--initial-construction" {
        eprintln!("Usage: cargo run --bin protoss-construction -- <installed-map-name> --initial-construction");
        eprintln!("Authorizes initial real Probes to mine and build one Pylon, and one Probe training attempt.");
        std::process::exit(2);
    }
    run_vs_computer(
        &mut ProtossConstruction::default(),
        Computer::new(Race::Random, Difficulty::VeryEasy, None),
        &args[0], LaunchOptions::default(),
    )
}
