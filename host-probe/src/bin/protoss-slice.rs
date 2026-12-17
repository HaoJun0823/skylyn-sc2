//! SC2-P01 native adapter. Local autonomous Bot only, no human takeover claim.
//! All native actions in this executable go through the single admission path.
use rust_sc2::{bot::Bot, prelude::*};
use skylyn_sc2::production::{
    Cost, Decision, Grant, Nexus, Observation, Production, Rule, Status,
};

#[bot]
#[derive(Default)]
struct ProtossSlice {
    initialized: bool,
    production: Option<Production>,
    last_report: Option<String>,
}

// L0 + host observation: actual rule costs, ability identity, current own
// entity state, and ready Probe tags. No cached enemy state or debug API.
fn observe(bot: &Bot, frame: u64, fixed_nexus: u64) -> Observation {
    let data = bot.game_data.units.get(&UnitTypeId::Probe);
    let ability = data.and_then(|d| d.ability);
    let probe_rule = data.and_then(|d| {
        let a = bot.game_data.abilities.get(&d.ability?)?;
        Some(Rule {
            cost: Cost {
                minerals: d.mineral_cost, gas: d.vespene_cost, supply: d.food_required,
            },
            available: d.available && a.available,
        })
    });
    let nexus = bot.units.my.structures.iter()
        .find(|u| u.tag() == fixed_nexus && u.type_id() == UnitTypeId::Nexus && u.is_mine())
        .map(|u| Nexus {
            tag: u.tag(),
            ready: u.is_ready(),
            idle: u.is_idle(),
            train_probe_available: ability.and_then(|id|
                u.abilities().map(|abilities| abilities.contains(&id))),
            probe_order_observed: ability.map_or(false, |id|
                u.ordered_ability() == Some(id)),
        });
    let ready_probes = bot.units.my.workers.iter()
        .filter(|u| u.type_id() == UnitTypeId::Probe && u.is_mine()
            && u.is_ready() && !u.is_hallucination() && !u.is_placeholder())
        .map(|u| u.tag()).collect();
    Observation {
        frame, probe_rule, nexus, ready_probes,
        resources: Cost {
            minerals: bot.minerals, gas: bot.vespene, supply: bot.supply_left as f32,
        },
    }
}

impl Player for ProtossSlice {
    fn get_player_settings(&self) -> PlayerSettings {
        PlayerSettings::new(Race::Protoss)
    }

    fn on_step(&mut self, iteration: usize) -> SC2Result<()> {
        let frame = iteration as u64;
        if !self.initialized {
            self.initialized = true;
            // L1 selects a fixed Nexus. CLI explicitly authorizes one Probe
            // attempt on this selected producer. No implicit grant for new units.
            let selected = self.units.my.structures.iter()
                .filter(|u| u.type_id() == UnitTypeId::Nexus && u.is_mine() && u.is_ready())
                .map(|u| u.tag()).min();
            let Some(tag) = selected else {
                eprintln!("SC2-P01 BLOCKED: no ready owned Nexus at initial observation");
                return Ok(());
            };
            let o = observe(&**self, frame, tag);
            let d = Decision {
                id: 1, fixed_nexus: tag,
                budget: Cost { minerals: 50, gas: 0, supply: 1.0 },
                deadline: frame.saturating_add(300),
            };
            let grant = Grant { nexus: tag, epoch: 1 };
            println!("decision={d:?} grant={grant:?} initial={o:?}");
            match Production::new(d, grant, o) {
                Ok(p) => self.production = Some(p),
                Err(e) => eprintln!("SC2-P01 BLOCKED: {e:?}"),
            }
        } else if let Some(tag) = self.production.as_ref().map(|p| p.decision().fixed_nexus) {
            let o = observe(&**self, frame, tag);
            if let Err(e) = self.production.as_mut().unwrap().observe(o) {
                eprintln!("observation_rejected frame={frame} reason={e:?}");
                return Ok(());
            }
        }

        let Some(p) = self.production.as_ref() else { return Ok(()); };
        let status = p.status();
        let proposal = if status == Status::Waiting { Some(p.propose()) } else { None };
        let report = format!("status={status:?} proposal={:?} attempt={:?} evidence={:?}",
            proposal.as_ref().map(|r| r.as_ref().map(|_| "ready")),
            p.attempt(), p.evidence());
        if self.last_report.as_ref() != Some(&report) {
            println!("observation_sequence={frame} game_time={} {report}", self.time);
            self.last_report = Some(report);
        }

        if let Some(Ok(proposal)) = proposal {
            // L4 gate and SDK call are synchronous in this callback. There is
            // no async queue between them and no alternate command entry.
            match self.production.as_mut().unwrap().admit(proposal) {
                Ok(permit) => {
                    let tag = permit.nexus();
                    let called = if let Some(nexus) = self.units.my.structures.iter()
                        .find(|u| u.tag() == tag && u.is_mine()
                            && u.type_id() == UnitTypeId::Nexus) {
                        nexus.train(UnitTypeId::Probe, false);
                        true
                    } else { false };
                    self.production.as_mut().unwrap().record_sdk_call(permit, called);
                    println!("admitted frame={frame} nexus={tag} sdk_method_returned={called} native_acceptance=UNCONFIRMED");
                }
                Err(e) => eprintln!("admission_rejected frame={frame} reason={e:?}"),
            }
        }
        Ok(())
    }

    fn on_end(&self, result: GameResult) -> SC2Result<()> {
        println!("game_result={result:?}");
        if let Some(p) = &self.production {
            println!("SC2-P01 final status={:?} attempt={:?} evidence={:?}",
                p.status(), p.attempt(), p.evidence());
        }
        Ok(())
    }
}

fn main() -> SC2Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 || args[1] != "--train-probe" {
        eprintln!("Usage: cargo run --bin protoss-slice -- <installed-map-name> --train-probe");
        eprintln!("Flag authorizes one Probe training attempt on the selected initial Nexus.");
        std::process::exit(2);
    }
    run_vs_computer(
        &mut ProtossSlice::default(),
        Computer::new(Race::Random, Difficulty::VeryEasy, None),
        &args[0],
        LaunchOptions::default(),
    )
}
