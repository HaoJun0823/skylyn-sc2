//! Read-only host smoke probe. No native actions, no debug commands.
//! API shape checked against the public README and docs.rs 1.1.2;
//! the Git revision must be compiled and pinned on the development machine.
use rust_sc2::prelude::*;

#[bot]
#[derive(Default)]
struct HostProbe;

impl Player for HostProbe {
    fn get_player_settings(&self) -> PlayerSettings {
        PlayerSettings::new(Race::Terran)
    }

    fn on_start(&mut self) -> SC2Result<()> {
        println!("rules units={} abilities={} upgrades={}",
            self.game_data.units.len(),
            self.game_data.abilities.len(),
            self.game_data.upgrades.len());
        println!("initial race={:?} minerals={} vespene={} supply={}/{}",
            self.race, self.minerals, self.vespene, self.supply_used, self.supply_cap);
        Ok(())
    }

    fn on_step(&mut self, iteration: usize) -> SC2Result<()> {
        if iteration % 64 == 0 {
            println!("iteration={} game_time={} minerals={} vespene={} supply={}/{}",
                iteration, self.time, self.minerals, self.vespene,
                self.supply_used, self.supply_cap);
        }
        Ok(())
    }

    fn on_end(&self, result: GameResult) -> SC2Result<()> {
        println!("host_result={result:?}");
        Ok(())
    }
}

fn main() -> SC2Result<()> {
    let Some(map) = std::env::args().nth(1) else {
        eprintln!("Usage: cargo run -- <installed-map-name>");
        std::process::exit(2);
    };
    run_vs_computer(
        &mut HostProbe::default(),
        Computer::new(Race::Random, Difficulty::VeryEasy, None),
        &map,
        LaunchOptions::default(),
    )
}
