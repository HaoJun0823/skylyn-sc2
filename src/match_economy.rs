//! L0: shared economy/roster interpretation. L1 consumes these facts;
//! neither this module nor its forecasts own an Actor, money or command.
use crate::match_ai::*;

#[derive(Clone,Copy,Debug,Default)]
pub struct EconomyObservation {
    /// Cumulative host score counters. None means unavailable, not zero.
    pub collected:Option<(u64,u64)>,
}
#[derive(Clone,Copy,Debug,Default)]
pub struct EconomyFacts {
    pub productive:u32,pub mineral_slots:u32,pub gas_slots:u32,pub gas_assigned:u32,
    pub safe_mineral_slots:u32,pub safe_mineral_assigned:u32,
    pub production_ready:u32,pub production_idle:u32,
    pub mineral_remaining:Option<u64>,pub gas_remaining:Option<u64>,
    /// Observed collection between score samples, scaled to a game minute.
    pub income:Option<(u32,u32)>,
}
#[derive(Default)]
pub struct IncomeTracker { anchor:Option<(u64,u64,u64)>, rate:Option<(u32,u32)> }
impl IncomeTracker {
    pub fn observe(&mut self,w:&World)->Option<(u32,u32)> {
        let Some((m,g))=w.economy.collected else{self.anchor=None;self.rate=None;return None;};
        match self.anchor {
            None=>{self.anchor=Some((w.frame,m,g));self.rate=None;},
            Some((f,old_m,old_g)) if w.frame<f||m<old_m||g<old_g=>{
                self.anchor=Some((w.frame,m,g));self.rate=None;
            },
            Some((f,old_m,old_g)) if w.frame-f>=224=>{
                let dt=w.frame-f;
                self.rate=Some((((m-old_m).saturating_mul(1344)/dt).min(u32::MAX as u64) as u32,
                    ((g-old_g).saturating_mul(1344)/dt).min(u32::MAX as u64) as u32));
                self.anchor=Some((w.frame,m,g));
            },_=>{}
        }
        self.rate
    }
}
pub fn interpret(w:&World,income:Option<(u32,u32)>)->EconomyFacts {
    let mut f=EconomyFacts{income,..EconomyFacts::default()};
    for (&t,a) in &w.own {
        if a.kind==Kind::Nexus&&a.ready&&!w.dry_bases.contains(&t){
            f.productive+=1;
            let visible=w.resources.values().filter(|r|!r.gas&&w.mineral_base(r.pos)==Some(t)).map(|r|r.ideal).sum::<u32>();
            // No observed patches in a fixture/observation is not proof of a dry line.
            let slots=visible.max(a.ideal);
            f.mineral_slots+=slots;
            if !w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(a.pos)<15.0){
                f.safe_mineral_slots+=slots;
                f.safe_mineral_assigned+=a.assigned;
            }
        }
        if a.ready&&a.detail.powered&&matches!(a.kind,Kind::Nexus|Kind::Gateway|Kind::WarpGate|Kind::RoboticsFacility|Kind::Stargate){
            f.production_ready+=1;
            if a.order==Order::Idle{f.production_idle+=1;}
        }
    }
    let remaining=|gas:bool|->Option<u64>{
        let mut total=0u64;let mut known=false;
        for r in w.resources.values().filter(|r|r.gas==gas&&w.near_base(r.pos,15.0)){
            if let Some(n)=r.remaining{total=total.saturating_add(n as u64);known=true;}else{return None;}
        }
        if known{Some(total)}else{None}
    };
    f.mineral_remaining=remaining(false);f.gas_remaining=remaining(true);
    for r in w.resources.values().filter(|r|r.gas&&w.near_base(r.pos,15.0)){
        f.gas_slots+=r.ideal;f.gas_assigned+=r.assigned;
    }
    f
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum TechFocus { #[default] General, Robotics, Air, Templar }
#[derive(Clone,Copy,Debug,Default)]
pub struct EnemyProfile {pub armed:u32,pub air:u32,pub armored_ground:u32,pub light_ground:u32,pub cloak_seen:u32}
pub fn profile(w:&World)->EnemyProfile {
    let mut p=EnemyProfile::default();
    for e in w.enemies.values().filter(|e|!e.structure&&!e.worker){
        if e.detail.armed{p.armed+=1;}
        if e.detail.armed&&e.detail.flying{p.air+=1;}
        if e.detail.armed&&!e.detail.flying{
            p.armored_ground+=u32::from(e.detail.armored);
            p.light_ground+=u32::from(e.detail.light);
        }
        p.cloak_seen+=u32::from(e.detail.kind==Some(Kind::DarkTemplar));
    }
    p
}
/// L1 policy fields (not reservations or execution permissions). None for
/// gas quota means use the existing safe allocation fallback.
#[derive(Clone,Copy,Debug,Default)]
pub struct EconomyPolicy {
    pub gas_workers:Option<u32>,pub workers:u32,pub productive_target:u32,
    pub focus:TechFocus,pub investment:Option<Job>,pub gas_buffer:u32,
}
