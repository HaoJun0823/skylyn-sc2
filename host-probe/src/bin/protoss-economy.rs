//! SC2-P02: local Protoss economy + one Probe production attempt.
//! The operator grants only the initial worker set and selected Nexus.
use rust_sc2::{action::Target, bot::Bot, prelude::*, unit::Unit};
use skylyn_sc2::{economy as e, production as p, session as s};

#[bot]
#[derive(Default)]
struct ProtossEconomy {
    initialized: bool,
    session: Option<s::Session>,
    base: Option<u64>,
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
            s::Command::BuildPylon { .. } => false,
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

const RADIUS: f32 = 14.0;
const PRODUCTION_DEADLINE_LOOPS: u64 = 1344;

impl Player for ProtossEconomy {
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
                    eprintln!("SC2-P02 BLOCKED: no initial ready Nexus");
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
            println!("SC2-P02 initial decision={d:?} explicit_grant={g:?} frame={frame}");
            match s::Session::new(d, g, o) {
                Ok(session) => { self.session = Some(session); self.base = Some(tag); }
                Err(err) => eprintln!("SC2-P02 BLOCKED: {err:?}"),
            }
            return Ok(());
        }
        let Some(base) = self.base else { return Ok(()); };
        let o = observe(&**self, frame, base);
        // Split the macro-generated Bot field from custom state without
        // assuming its private field name. Temporarily own the session.
        let Some(mut session) = self.session.take() else { return Ok(()); };
        let result = {
            let mut sink = NativeSink { bot: &**self, base, radius: RADIUS };
            session.step(o, &mut sink)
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
            println!("final mining={:?} income={:?} members={:?}",
                s.mining().status(), s.mining().income(), s.mining().members());
        }
        Ok(())
    }
}

fn main() -> SC2Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 || args[1] != "--initial-economy" {
        eprintln!("Usage: cargo run --bin protoss-economy -- <installed-map-name> --initial-economy");
        eprintln!("Authorizes mineral gathering by initial real Probes and one Probe training attempt.");
        std::process::exit(2);
    }
    run_vs_computer(
        &mut ProtossEconomy::default(),
        Computer::new(Race::Random, Difficulty::VeryEasy, None),
        &args[0], LaunchOptions::default(),
    )
}
