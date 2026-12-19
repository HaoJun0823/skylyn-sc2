//! Beta 1.0 evaluation candidate: match-wide Protoss composition root. No SDK dependency.
//! L0: immutable observation/rules/offers; L1: recurring decisions;
//! L2: persistent task and spending claims; L3: one Actor's local intent;
//! L4: Sink, revalidated by native adapter. Legacy probes remain separate.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Tag = u64;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pos { pub x: f32, pub y: f32 }
impl Pos {
    pub fn valid(self) -> bool { self.x.is_finite() && self.y.is_finite() && self.x >= 0.0 && self.y >= 0.0 }
    pub fn dist(self, other: Self) -> f32 { (self.x-other.x).hypot(self.y-other.y) }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cost { pub minerals: u32, pub gas: u32, pub supply: u32 }
impl Cost {
    pub fn fits(self, bank: Self) -> bool { self.minerals<=bank.minerals && self.gas<=bank.gas && self.supply<=bank.supply }
    // Reserve only the resource dimension currently limiting a designated
    // savings goal. A gas shortage must not freeze mineral-funded production.
    fn reserve_shortfall(self, cost: Self) -> Self {
        Self { minerals:if cost.minerals>self.minerals {0}else{self.minerals},
            gas:if cost.gas>self.gas {0}else{self.gas}, supply:self.supply }
    }
    fn sub(self, other: Self) -> Self {
        Self { minerals:self.minerals.saturating_sub(other.minerals), gas:self.gas.saturating_sub(other.gas), supply:self.supply.saturating_sub(other.supply) }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Nexus, Probe, Pylon, Assimilator, Gateway, WarpGate, CyberneticsCore, Forge,
    TwilightCouncil, RoboticsFacility, RoboticsBay, Stargate, FleetBeacon,
    TemplarArchive, DarkShrine, PhotonCannon, ShieldBattery,
    Zealot, Stalker, Adept, Sentry, Immortal, Observer, WarpPrism, Colossus,
    Disruptor, Phoenix, VoidRay, Oracle, Carrier, Tempest, HighTemplar, DarkTemplar,
    Archon, Mothership, HallucinatedPhoenix, NovaOrb, Shade, Other,
}
impl Kind {
    pub fn temporary(self)->bool {matches!(self,Self::HallucinatedPhoenix|Self::NovaOrb|Self::Shade)}
    pub fn army(self) -> bool { matches!(self, Self::Zealot|Self::Stalker|Self::Adept|Self::Sentry|Self::Immortal|Self::Observer|Self::WarpPrism|Self::Colossus|Self::Disruptor|Self::Phoenix|Self::VoidRay|Self::Oracle|Self::Carrier|Self::Tempest|Self::HighTemplar|Self::DarkTemplar|Self::Archon|Self::Mothership) }
    /// Composition heuristic only, not damage/range or proof of a legal shot.
    pub fn anti_air(self)->bool{matches!(self,Self::Stalker|Self::Sentry|Self::Phoenix|Self::VoidRay|Self::Carrier|Self::Tempest|Self::Archon|Self::Mothership)}
    pub fn force_weight(self)->u32{match self{
        Self::Carrier|Self::Tempest|Self::Mothership=>6,Self::Colossus|Self::Archon|Self::Immortal=>4,
        Self::VoidRay|Self::Disruptor|Self::HighTemplar=>3,
        Self::Stalker|Self::Zealot|Self::Adept|Self::Sentry|Self::Phoenix|Self::Oracle|Self::DarkTemplar=>2,_=>0
    }}
    pub fn fighter(self) -> bool { self.army() && !matches!(self, Self::Observer|Self::WarpPrism|Self::HighTemplar|Self::Disruptor) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Upgrade { WarpGate, GroundWeapons1, GroundWeapons2, GroundWeapons3, GroundArmor1, GroundArmor2, GroundArmor3,
    Shields1, Shields2, Shields3, AirWeapons1, AirWeapons2, AirWeapons3, AirArmor1, AirArmor2, AirArmor3,
    Blink, Charge, ThermalLance, Storm, AdeptSpeed, DarkBlink, ObserverSpeed, PrismSpeed, PhoenixRange, VoidRaySpeed, TempestGround }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Job { Build(Kind), Train(Kind), Warp(Kind), Research(Upgrade), MorphGate, MergeArchon, RearmCarrier }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target { None, Point(Pos), Unit(Tag) }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order { Idle, Macro(Job,Target), Gather(Tag), Return, Move(Pos), Attack(Target), Casting(Skill), Other }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Skill { Chrono, Blink, ShadowStride, Charge, GuardianShield, ForceField, HallucinatePhoenix, Storm, Feedback,
    AdeptShade, PrismaticAlignment, GravitonBeam, OracleBeamOn, OracleBeamOff, Revelation, StasisWard,
    Nova, NovaMove, ObserverMobile, ObserverSurveillance, PrismPhase, PrismTransport, Interceptors,
    TimeWarp, MassRecall, BatteryRecharge, BatteryOvercharge, PrismLoad, PrismUnload, CancelShade }
#[derive(Clone,Debug,Default)]
pub struct Details {
    pub flying:bool, pub powered:bool, pub ground_range:f32,pub air_range:f32,pub health:Option<f32>, pub energy:Option<u32>, pub weapon_ready:bool, pub cooldown_left:Option<f32>,pub movement_speed:Option<f32>,
    // Native sampled local straight segments; None means unavailable, Some(empty) means no sample passed.
    pub local_steps:Option<Vec<Pos>>,pub in_range:BTreeSet<Tag>, pub threats:BTreeSet<Tag>, pub skills:BTreeSet<Skill>,
    pub chrono:bool,pub guardian:bool,pub alignment:bool,pub oracle_beam:bool,pub stationary_mode:bool,
    pub battery_overcharged:bool,
    // Only host-observed passengers count as carried units; no inferred deaths.
    pub cargo:BTreeMap<Tag,Kind>,pub cargo_taken:Option<u32>,pub cargo_max:Option<u32>,pub cargo_size:u32,
}
impl Details {
    pub fn cargo_free(&self)->u32 {self.cargo_max.zip(self.cargo_taken).map_or(0,|(max,taken)|max.saturating_sub(taken))}
}
#[derive(Clone,Copy,Debug,Default)]
pub struct EnemyDetails { pub kind:Option<Kind>,pub ready:Option<bool>,pub attributes:u16,pub armored:bool,pub light:bool,pub ground_range:f32,pub air_range:f32,pub flying:bool,pub armed:bool,pub energy:Option<u32>,pub hits:Option<u32>,pub revealed:bool }

#[derive(Clone, Debug)]
pub struct Own {
    pub kind: Kind, pub pos: Pos, pub ready: bool, pub order: Order,
    pub shield_fraction: Option<f32>, pub assigned: u32, pub ideal: u32,
    pub attackable: BTreeSet<Tag>, pub detail:Details,
}
#[derive(Clone, Copy, Debug)]
pub struct Enemy { pub pos: Pos, pub structure: bool, pub worker: bool, pub detail:EnemyDetails }
#[derive(Clone, Copy, Debug)]
pub struct Resource { pub pos: Pos, pub gas: bool, pub ideal: u32, pub assigned: u32,pub remaining:Option<u32> }
#[derive(Clone, Debug)]
pub struct World {
    pub frame: u64, pub terrain:std::sync::Arc<crate::match_geography::Atlas>,pub site_surveys:Vec<crate::match_intel::SiteSurvey>,
    pub combat:std::sync::Arc<crate::match_composition::Catalog>,pub economy:crate::match_economy::EconomyObservation,pub bank: Cost, pub supply_cap:u32, pub army_supply:u32,
    pub home: Pos, pub own: BTreeMap<Tag,Own>, pub enemies: BTreeMap<Tag,Enemy>,
    pub resources: BTreeMap<Tag,Resource>, pub upgrades: BTreeSet<Upgrade>,
    // Known legal map candidates, never asserted to be present enemy units.
    pub scout_points:Vec<Pos>, pub start_points:Vec<Pos>, pub expansion_points:Vec<Pos>, pub visible_points:Vec<Pos>,
    // Public terrain sampling points and current host evidence of empty mineral lines.
    pub search_points:Vec<Pos>, pub dry_bases:BTreeSet<Tag>,
    pub rules:BTreeMap<Job,Cost>, pub tech:BTreeMap<Job,Vec<Kind>>, 
}
impl World {
    pub fn count(&self,k:Kind)->u32 {
        self.own.values().filter(|u|u.kind==k).count() as u32+
            self.own.values().flat_map(|u|u.detail.cargo.iter()).filter(|(t,v)|**v==k&&!self.own.contains_key(*t)).count() as u32
    }
    pub fn cargo_owner(&self,tag:Tag)->Option<Tag>{
        self.own.iter().find(|(_,a)|a.detail.cargo.contains_key(&tag)).map(|(&t,_)|t)
    }
    pub fn ready(&self,k:Kind)->u32 { self.own.values().filter(|u|u.kind==k && u.ready).count() as u32 }
    pub fn queued(&self,k:Kind)->u32 { self.own.values().filter(|u|matches!(u.order,Order::Macro(Job::Train(x)|Job::Warp(x),_) if x==k)).count() as u32 }
    fn research_order(&self,u:Upgrade)->bool { self.own.values().any(|a|matches!(a.order,Order::Macro(Job::Research(v),_) if u==v)) }
    pub fn near_base(&self,p:Pos,r:f32)->bool { self.own.values().any(|a|a.kind==Kind::Nexus && a.ready && a.pos.dist(p)<=r) }
    pub fn bases(&self)->u32 { self.ready(Kind::Nexus).max(1) }
    fn valid(&self)->bool {
        let mut passengers=BTreeSet::new();
        if !self.own.values().all(|a|a.detail.cargo.keys().all(|t|*t!=0&&!self.own.contains_key(t)&&!self.enemies.contains_key(t)&&passengers.insert(*t))){return false;}
        self.home.valid() && self.own.iter().all(|(&t,a)|t!=0 && a.pos.valid()) &&
        self.enemies.iter().all(|(&t,a)|t!=0 && a.pos.valid() && !self.own.contains_key(&t)) &&
        self.resources.iter().all(|(&t,r)|t!=0 && r.pos.valid()) && self.scout_points.iter().chain(&self.start_points).chain(&self.expansion_points).chain(&self.visible_points).chain(&self.search_points).all(|p|p.valid()) &&
        self.dry_bases.iter().all(|tag|self.own.get(tag).map_or(false,|a|a.kind==Kind::Nexus&&a.ready)) }
    pub fn visible_point(&self,p:Pos)->bool {self.visible_points.iter().any(|q|q.dist(p)<2.0)}
    pub fn ready_for(&self,j:Job)->bool {
        let previous=match j{
            Job::Research(Upgrade::GroundWeapons2)=>Some(Upgrade::GroundWeapons1),Job::Research(Upgrade::GroundWeapons3)=>Some(Upgrade::GroundWeapons2),
            Job::Research(Upgrade::GroundArmor2)=>Some(Upgrade::GroundArmor1),Job::Research(Upgrade::GroundArmor3)=>Some(Upgrade::GroundArmor2),
            Job::Research(Upgrade::Shields2)=>Some(Upgrade::Shields1),Job::Research(Upgrade::Shields3)=>Some(Upgrade::Shields2),
            Job::Research(Upgrade::AirWeapons2)=>Some(Upgrade::AirWeapons1),Job::Research(Upgrade::AirWeapons3)=>Some(Upgrade::AirWeapons2),
            Job::Research(Upgrade::AirArmor2)=>Some(Upgrade::AirArmor1),Job::Research(Upgrade::AirArmor3)=>Some(Upgrade::AirArmor2),
            Job::MorphGate|Job::Warp(_)=>Some(Upgrade::WarpGate),_=>None
        };
        previous.map_or(true,|u|self.upgrades.contains(&u)) && self.rules.contains_key(&j) && self.tech.get(&j).map_or(true,|req|req.iter().all(|k|*k!=Kind::Other && (self.ready(*k)>0 || (*k==Kind::Gateway && self.ready(Kind::WarpGate)>0))))
    }
    pub fn ready_army(&self)->u32 {self.own.values().filter(|a|a.ready&&a.kind.fighter()).count() as u32}
    // Count currently observed roster, including real passengers, but not
    // temporary entities. This is a composition estimate, never DPS or deaths.
    pub fn force_strength(&self)->u32{
        self.own.values().filter(|a|a.ready).map(|a|a.kind.force_weight()).sum::<u32>()+
        self.own.values().flat_map(|a|a.detail.cargo.iter()).filter(|(t,_)|!self.own.contains_key(*t)).map(|(_,k)|k.force_weight()).sum::<u32>()
    }
    pub fn visible_force(&self)->u32{
        self.enemies.values().filter(|e|!e.structure&&!e.worker)
            .map(|e|e.detail.kind.filter(|k|k.army()).map_or_else(
                ||if e.detail.armed{e.detail.hits.map_or(2,|hp|(hp.saturating_add(79)/80).clamp(1,6))}else{0},
                |k|k.force_weight())).sum()
    }
    pub fn mineral_base(&self,p:Pos)->Option<Tag> {self.own.iter().filter(|(_,a)|a.kind==Kind::Nexus&&a.ready&&a.pos.dist(p)<15.0)
        .min_by(|(_,a),(_,b)|a.pos.dist(p).total_cmp(&b.pos.dist(p))).map(|(&t,_)|t)}

}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub job: Job, pub actor:Tag, pub target:Target, pub site:Option<Pos>, pub cost:Cost,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Demand { pub job:Job, pub desired:u32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal { Guard(Pos), Defend(Pos), Scout(Pos), Harass(Pos), Attack(Pos), Rally(Pos), Retreat(Pos), Mine(Tag), Support(Pos), Merge(Tag),
    Evacuate(Option<Tag>,Pos), Board(Tag), Recall(Pos), RecallWait(Pos), CreateScout(Pos), NovaControl(Pos), ShadeControl(Pos), CancelTransfer }
#[derive(Clone, Debug)]
pub struct Plan { pub based_on:u64, pub demands:Vec<Demand>, pub army:Goal, pub scout:Option<Pos>,
    pub defense:Option<Pos>,pub defense_quota:u32,pub harass:Option<Pos>,pub expansion:Option<Pos>,
    pub save:BTreeSet<Job>,pub phase:Phase,pub objective:ObjectiveEvidence,
    pub force:u32,pub visible_force:u32,pub air_pressure:u32,pub dry_confirmed:u32,pub productive_target:u32,
    pub economy:crate::match_economy::EconomyPolicy,pub econ_facts:crate::match_economy::EconomyFacts,pub enemy_profile:crate::match_economy::EnemyProfile,
    pub priority:BTreeMap<Job,u8>,pub composition:crate::match_composition::Portfolio,
    pub roster_delta:crate::match_tactics::RosterDelta,pub combat_recovery:bool,pub economy_recovery:bool,pub field_engaged:u32,pub field_isolated:u32,pub intel:crate::match_intel::IntelPlan,pub campaign:crate::match_campaign::CampaignPlan }
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum ObjectiveEvidence { #[default] None, VisibleStructure, RememberedStructure, VisibleContact, MapStart, MapExpansion, MapSweep }
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum Phase { #[default] Opening, Stabilize, Expand, Pressure, Assault, Recover, Sweep }
impl Plan {
    pub fn basic(frame:u64,home:Pos,demands:Vec<Demand>)->Self {
        Self {based_on:frame,demands,army:Goal::Guard(home),scout:None,defense:None,defense_quota:0,harass:None,expansion:None,save:BTreeSet::new(),phase:Phase::Opening,objective:ObjectiveEvidence::None,force:0,visible_force:0,air_pressure:0,dry_confirmed:0,productive_target:0,economy:Default::default(),econ_facts:Default::default(),enemy_profile:Default::default(),priority:BTreeMap::new(),composition:Default::default(),roster_delta:Default::default(),combat_recovery:false,economy_recovery:false,field_engaged:0,field_isolated:0,intel:Default::default(),campaign:Default::default()}
    }
}


pub use crate::match_strategy::Director;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State { AwaitingEvidence, ObservedOrder, ObservedWorld, NoCall, UnconfirmedTimeout, ActorUnavailable }
#[derive(Clone,Debug)]
pub struct Task {
    pub commitment:u64, pub id:u64, pub offer:Offer, pub frame:u64, pub state:State,
    // New object identity must not be from the issue-frame roster.
    baseline:BTreeSet<Tag>, pub settled_frame:Option<u64>,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum Action { Macro(Offer), Gather(Tag), Move(Pos), Attack(Target), Hold, Skill(Skill,Target) }
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Intent { pub task:u64, pub actor:Tag, pub frame:u64, pub action:Action }
/// One explicitly delegated autonomous local participant, not a player takeover.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Authority { FullOwnedParticipant }
/// False = no SDK command queued. True only means adapter returned, not native acceptance.
pub trait Sink { fn invoke(&mut self,intent:Intent)->bool; }
#[derive(Clone,Debug)]
struct Assignment { id:u64, goal:Goal, last:Option<(u64,Action)> }
/// Durable L2 demand identity; population evidence is not causal attribution.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum CommitmentState { Open, Covered, Paused }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Commitment {pub id:u64,pub job:Job,pub desired:u32,pub observed:u32,pub outstanding:u32,pub state:CommitmentState}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum OrderProgress { QueueObserved, UpgradeObserved, OrderEndedUnconfirmed, ActorUnavailable, TrackingExpired }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ReleaseReason { Reassigned, MacroClaim, Carried, Unavailable, NoRole }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ExpansionState { Scout, VisibleCandidate, AwaitingEvidence, Observed, Ready, Staffed, Paused, Released }
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct ExpansionProject {pub id:u64,pub site:Pos,pub nexus:Option<Tag>,pub state:ExpansionState,pub since:u64}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Cohesion {pub anchor:Pos,pub main:u32,pub near:u32,pub quorum:u32,pub assembling:bool}
#[derive(Clone,Debug)]
struct AcceptedOrder {task:u64,commitment:u64,offer:Offer,frame:u64}
#[derive(Clone,Debug,Default)]
pub struct Report { pub frame:u64, pub issued:Vec<(Intent,bool)>, pub settled:Vec<(u64,Job,State)>, pub blocked:Vec<Job>,
    pub commitments:Vec<Commitment>,pub order_progress:Vec<(u64,u64,Job,OrderProgress)>,
    pub releases:Vec<(Tag,u64,ReleaseReason)>,pub macro_links:Vec<(u64,u64)>,
    pub cohesion:Option<Cohesion>,pub expansion_events:Vec<ExpansionProject>,
    pub assignments:Vec<(Tag,u64,Goal)>,pub skill_evidence:Vec<(Tag,Skill,SkillEvidence)>,pub savings:Vec<Job>,pub gas_transfers:u32,pub mineral_transfers:u32,pub macro_bank_after:Cost,pub area_conflicts:u32,pub tactics:crate::match_tactics::TacticalStats,pub delegation:crate::match_campaign::Delegation }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum SkillEvidence { OrderObserved, StateChanged, Unconfirmed, ActorUnavailable }
#[derive(Clone,Debug)]
struct SkillAttempt {skill:Skill,frame:u64,target:Target,origin:Pos,energy:Option<u32>,
    baseline:BTreeSet<Tag>,cargo_before:BTreeSet<Tag>,group:BTreeSet<Tag>,order_seen:bool}
impl SkillAttempt {
    fn new(w:&World,a:&Own,skill:Skill,target:Target)->Self {
        let group=if skill==Skill::MassRecall {
            if let Target::Point(p)=target {w.own.iter().filter(|(_,u)|u.ready&&u.kind.army()&&u.pos.dist(p)<3.5).map(|(&t,_)|t).collect()}else{BTreeSet::new()}
        }else{BTreeSet::new()};
        Self{skill,frame:w.frame,target,origin:a.pos,energy:a.detail.energy,
            baseline:if matches!(skill,Skill::HallucinatePhoenix|Skill::Nova|Skill::AdeptShade){w.own.keys().copied().collect()}else{BTreeSet::new()},
            cargo_before:a.detail.cargo.keys().copied().collect(),group,order_seen:false}
    }
    fn needs_effect(&self)->bool {matches!(self.skill,Skill::HallucinatePhoenix|Skill::Nova|Skill::AdeptShade|Skill::PrismLoad|Skill::PrismUnload|Skill::MassRecall|Skill::CancelShade|Skill::BatteryOvercharge)}
}


/// L2 task ledger, distinct from L1's strategy and from private actor intents.
/// Pending reservations persist across frames until observation, timeout or loss.
pub struct Match {
    _authority:Authority, director:Director, last:Option<u64>, next:u64,
    commitments:BTreeMap<Job,Commitment>, accepted:BTreeMap<u64,AcceptedOrder>, cohort_anchor:Option<Pos>, expansion_projects:BTreeMap<u64,ExpansionProject>,
    spell_claims:crate::match_tactics::SpellBook,brains:BTreeMap<Tag,crate::match_micro::ActorBrain>,transfer_frames:VecDeque<u64>, demand_age:BTreeMap<Job,u64>,pending:BTreeMap<u64,Task>, history:VecDeque<Task>, assignments:BTreeMap<Tag,Assignment>, skill_attempts:BTreeMap<Tag,SkillAttempt>, skill_retry:BTreeMap<(Tag,Skill),u64>, special:crate::match_special::SpecialCoordinator,
}
impl Match {
    pub fn new(authority:Authority)->Self { Self{_authority:authority,director:Director::default(),last:None,next:1,commitments:BTreeMap::new(),accepted:BTreeMap::new(),cohort_anchor:None,expansion_projects:BTreeMap::new(),spell_claims:Default::default(),brains:BTreeMap::new(),transfer_frames:VecDeque::new(),demand_age:BTreeMap::new(),pending:BTreeMap::new(),history:VecDeque::new(),assignments:BTreeMap::new(),skill_attempts:BTreeMap::new(),skill_retry:BTreeMap::new(),special:crate::match_special::SpecialCoordinator::default()} }
    fn id(&mut self)->u64 { let n=self.next; self.next=self.next.checked_add(1).expect("task IDs exhausted"); n }
    pub fn commitments(&self)->&BTreeMap<Job,Commitment>{&self.commitments}
    pub fn accepted_count(&self)->usize{self.accepted.len()}
    fn release(&mut self,tag:Tag,why:ReleaseReason,r:&mut Report){
        if let Some(a)=self.assignments.remove(&tag){r.releases.push((tag,a.id,why));}
    }
    fn commitment_key(job:Job)->Job{match job{Job::Warp(k)=>Job::Train(k),j=>j}}
    fn observed(job:Job,w:&World)->u32{
        match job{Job::Build(k)|Job::Train(k)|Job::Warp(k)=>w.count(k),
            Job::Research(u)=>u32::from(w.upgrades.contains(&u)),Job::MorphGate=>w.count(Kind::WarpGate),
            Job::MergeArchon=>w.count(Kind::Archon),Job::RearmCarrier=>0}
    }
    fn sync_commitments(&mut self,w:&World,p:&Plan,r:&mut Report){
        let mut desired=BTreeMap::<Job,u32>::new();
        for d in &p.demands{let n=desired.entry(Self::commitment_key(d.job)).or_default();*n=(*n).max(d.desired);}
        for (&job,&n) in &desired{if !self.commitments.contains_key(&job){
            let id=self.id();self.commitments.insert(job,Commitment{id,job,desired:n,observed:0,outstanding:0,state:CommitmentState::Paused});
        }}
        let keys:Vec<_>=self.commitments.keys().copied().collect();
        for job in keys{
            let old=self.commitments[&job];let observed=Self::observed(job,w);let outstanding=self.outstanding(job,w);
            let n=desired.get(&job).copied().unwrap_or(0);
            let state=if n==0{CommitmentState::Paused}else if outstanding>=n{CommitmentState::Covered}else{CommitmentState::Open};
            let next=Commitment{id:old.id,job,desired:if n==0{old.desired}else{n},observed,outstanding,state};
            if next!=old{r.commitments.push(next);self.commitments.insert(job,next);}
        }
    }
    fn reconcile_accepted(&mut self,w:&World,r:&mut Report){
        let mut done=vec![];
        for (&id,t) in &self.accepted{
            let a=w.own.get(&t.offer.actor);
            let exact=a.map_or(false,|a|matches!(a.order,Order::Macro(j,target) if j==t.offer.job&&same_target(target,t.offer.target)));
            let event=if matches!(t.offer.job,Job::Research(u) if w.upgrades.contains(&u)){Some(OrderProgress::UpgradeObserved)}
                else if a.is_none(){Some(OrderProgress::ActorUnavailable)}
                else if !exact{Some(OrderProgress::OrderEndedUnconfirmed)}
                else if w.frame.saturating_sub(t.frame)>4480{Some(OrderProgress::TrackingExpired)}
                else{None};
            if let Some(event)=event{done.push((id,event));}
        }
        for (id,event) in done{if let Some(t)=self.accepted.remove(&id){r.order_progress.push((t.task,t.commitment,t.offer.job,event));}}
    }
    /// Project identity is for lifecycle evidence only. It is not a
    /// second budget or an Actor lease; macro commitments own spending.
    fn reconcile_expansion(&mut self,w:&World,p:&Plan,r:&mut Report){
        let previous=std::mem::take(&mut self.expansion_projects);
        for (id,old) in previous{
            let observed=w.own.iter().find(|(&tag,a)|a.kind==Kind::Nexus&&a.pos.dist(old.site)<3.0&&old.nexus.map_or(true,|known|known==tag));
            let pending=self.pending.values().any(|t|t.offer.job==Job::Build(Kind::Nexus)&&t.offer.site.map_or(false,|q|q.dist(old.site)<3.0));
            let replaced=p.expansion.map_or(false,|x|x.dist(old.site)>=3.0);
            let mut next=old;
            if let Some((&tag,nexus))=observed{
                next.nexus=Some(tag);
                next.state=if !nexus.ready{ExpansionState::Observed}
                    else if nexus.assigned>0&&w.resources.values().any(|m|!m.gas&&w.mineral_base(m.pos)==Some(tag)){ExpansionState::Staffed}
                    else{ExpansionState::Ready};
            }else if old.nexus.is_some()||replaced&&!pending{next.state=ExpansionState::Released;}
            else if pending{next.state=ExpansionState::AwaitingEvidence;}
            else if p.expansion.is_none(){
                next.state=if old.state==ExpansionState::Paused&&w.frame.saturating_sub(old.since)>=2240{ExpansionState::Released}else{ExpansionState::Paused};
            }
            else{next.state=if w.visible_point(old.site){ExpansionState::VisibleCandidate}else{ExpansionState::Scout};}
            if next.state!=old.state{next.since=w.frame;}
            if next!=old{r.expansion_events.push(next);}
            if !matches!(next.state,ExpansionState::Staffed|ExpansionState::Released){self.expansion_projects.insert(id,next);}
        }
        if let Some(site)=p.expansion.filter(|site|!w.own.values().any(|a|a.kind==Kind::Nexus&&a.pos.dist(*site)<3.0)){
            if !self.expansion_projects.values().any(|x|x.site.dist(site)<3.0){
                let pending=self.pending.values().any(|t|t.offer.job==Job::Build(Kind::Nexus)&&t.offer.site.map_or(false,|q|q.dist(site)<3.0));
                let state=if pending{ExpansionState::AwaitingEvidence}else if w.visible_point(site){ExpansionState::VisibleCandidate}else{ExpansionState::Scout};
                let project=ExpansionProject{id:self.id(),site,nexus:None,state,since:w.frame};
                r.expansion_events.push(project);self.expansion_projects.insert(project.id,project);
            }
        }
    }
    pub fn pending(&self)->&BTreeMap<u64,Task> { &self.pending }
    pub fn history(&self)->&VecDeque<Task> { &self.history }
    pub fn busy_actors(&self)->BTreeSet<Tag> {
        let mut out=BTreeSet::new();for t in self.pending.values(){out.insert(t.offer.actor);
            if t.offer.job==Job::MergeArchon {if let Target::Unit(partner)=t.offer.target{out.insert(partner);}}}out
    }
    pub fn macro_busy_actors(&self)->BTreeSet<Tag>{let mut out=self.busy_actors();out.extend(self.special.reserved_for_macro());out}
    pub fn remembered_sites(&self)->Vec<Pos>{self.director.knowledge.structures().map(|c|c.pos).chain(self.director.intel_positions()).collect()}
    pub fn plan(&mut self,w:&World)->Plan { self.director.decide(w) }
    fn record(&mut self,t:Task,r:&mut Report) {
        let mut t=t;t.settled_frame=Some(r.frame);r.settled.push((t.id,t.offer.job,t.state)); self.history.push_back(t);
        if self.history.len()>2048 {self.history.pop_front();}
    }
    fn reconcile(&mut self,w:&World,r:&mut Report) {
        let mut done=Vec::new();
        for (&id,t) in &self.pending {
            let a=w.own.get(&t.offer.actor);
            let exact_order=a.map_or(false,|a|matches!(a.order,Order::Macro(j,target) if j==t.offer.job && same_target(target,t.offer.target)));
            let world_effect=match t.offer.job {
                Job::Build(k)|Job::Warp(k)=>w.own.iter().any(|(&tag,u)|!t.baseline.contains(&tag) && u.kind==k && t.offer.site.map_or(false,|p|u.pos.dist(p)<2.5)),
                Job::MorphGate=>a.map_or(false,|a|a.kind==Kind::WarpGate),
                Job::Research(u)=>w.upgrades.contains(&u),
                Job::Train(_)|Job::RearmCarrier=>false,
                Job::MergeArchon=>w.own.iter().any(|(&tag,u)|u.kind==Kind::Archon && (!t.baseline.contains(&tag)||tag==t.offer.actor||t.offer.target==Target::Unit(tag)) && t.offer.site.map_or(false,|p|u.pos.dist(p)<5.0)),
            };
            let state=if world_effect {Some(State::ObservedWorld)}
                else if exact_order && matches!(t.offer.job,Job::Train(_)|Job::Research(_)|Job::RearmCarrier) {Some(State::ObservedOrder)}
                else if a.is_none() && t.offer.job!=Job::MergeArchon {Some(State::ActorUnavailable)}
                else if (!exact_order && w.frame.saturating_sub(t.frame)>(if matches!(t.offer.job,Job::Build(_)){560}else{224})) || w.frame.saturating_sub(t.frame)>2240 {Some(State::UnconfirmedTimeout)}
                else {None};
            if let Some(s)=state {done.push((id,s));}
        }
        self.reconcile_accepted(w,r);
        for (id,s) in done {if let Some(mut t)=self.pending.remove(&id){
            if s==State::ObservedOrder{
                self.accepted.insert(id,AcceptedOrder{task:id,commitment:t.commitment,offer:t.offer,frame:w.frame});
                r.order_progress.push((id,t.commitment,t.offer.job,OrderProgress::QueueObserved));
            }
            t.state=s;self.record(t,r);
        }}
        let absent:Vec<_>=self.assignments.keys().copied().filter(|tag|!w.own.contains_key(tag)).collect();
        for tag in absent{self.release(tag,if w.cargo_owner(tag).is_some(){ReleaseReason::Carried}else{ReleaseReason::Unavailable},r);}
        let mut resolved=vec![];
        let mut observed_orders=vec![];
        for (&tag,attempt) in &self.skill_attempts {
            let spawn_kind=match attempt.skill {Skill::HallucinatePhoenix=>Some(Kind::HallucinatedPhoenix),Skill::Nova=>Some(Kind::NovaOrb),Skill::AdeptShade=>Some(Kind::Shade),_=>None};
            // A new transient is corroborating evidence only if no other
            // outstanding cast can plausibly explain that observed identity.
            let spawn=spawn_kind.map_or(false,|kind|w.own.iter().any(|(&t,u)|u.kind==kind&&!attempt.baseline.contains(&t)&&u.pos.dist(attempt.origin)<8.0&&
                self.skill_attempts.iter().filter(|(_,other)|other.skill==attempt.skill&&!other.baseline.contains(&t)&&u.pos.dist(other.origin)<8.0).count()==1));
            let status=if let Some(a)=w.own.get(&tag){
                let changed=spawn||match attempt.skill {
                    Skill::Chrono=>matches!(attempt.target,Target::Unit(t) if w.own.get(&t).map_or(false,|u|u.detail.chrono)),
                    Skill::GuardianShield=>a.detail.guardian,
                    Skill::PrismaticAlignment=>a.detail.alignment,
                    Skill::OracleBeamOn=>a.detail.oracle_beam,Skill::OracleBeamOff=>!a.detail.oracle_beam,
                    Skill::ObserverMobile|Skill::PrismTransport=>!a.detail.stationary_mode,
                    Skill::ObserverSurveillance|Skill::PrismPhase=>a.detail.stationary_mode,
                    Skill::Blink|Skill::ShadowStride=>matches!(attempt.target,Target::Point(p) if a.pos.dist(p)<1.5 && a.pos.dist(attempt.origin)>2.0),
                    Skill::PrismLoad=>matches!(attempt.target,Target::Unit(t) if !attempt.cargo_before.contains(&t)&&a.detail.cargo.contains_key(&t)),
                    Skill::PrismUnload=>!attempt.cargo_before.is_empty()&&attempt.cargo_before.iter().all(|t|!a.detail.cargo.contains_key(t)&&
                        w.own.get(t).map_or(false,|u|u.pos.dist(a.pos)<9.0)),
                    Skill::MassRecall=>matches!(attempt.target,Target::Point(p) if attempt.group.iter().filter(|t|
                        w.own.get(*t).map_or(false,|u|u.pos.dist(attempt.origin)<9.0&&u.pos.dist(p)>10.0)).count()>=2),
                    Skill::BatteryOvercharge=>matches!(attempt.target,Target::Unit(t) if w.own.get(&t).map_or(false,|u|u.detail.battery_overcharged)),
                    _=>false,
                };
                let alive=if attempt.skill==Skill::MassRecall{160}else{112};
                if changed{Some(SkillEvidence::StateChanged)}
                else if a.order==Order::Casting(attempt.skill)&&!attempt.needs_effect(){Some(SkillEvidence::OrderObserved)}
                else if w.frame.saturating_sub(attempt.frame)>=alive{Some(SkillEvidence::Unconfirmed)}
                else {
                    if a.order==Order::Casting(attempt.skill)&&!attempt.order_seen{observed_orders.push(tag);}
                    None
                }
            }else if spawn{Some(SkillEvidence::StateChanged)}else{Some(SkillEvidence::ActorUnavailable)};
            if let Some(status)=status{resolved.push((tag,attempt.skill,status));}
        }
        // Once a transient has been seen by this observation, it cannot later
        // become "new" merely because an ambiguous competing caster expired.
        for attempt in self.skill_attempts.values_mut(){
            if matches!(attempt.skill,Skill::HallucinatePhoenix|Skill::Nova|Skill::AdeptShade){
                attempt.baseline.extend(w.own.iter().filter(|(_,u)|u.kind.temporary()).map(|(&t,_)|t));
            }
        }
        for tag in observed_orders {
            if let Some(a)=self.skill_attempts.get_mut(&tag){a.order_seen=true;r.skill_evidence.push((tag,a.skill,SkillEvidence::OrderObserved));}
        }
        for (tag,skill,status) in resolved {
            self.skill_attempts.remove(&tag);
            if status==SkillEvidence::Unconfirmed {self.skill_retry.insert((tag,skill),w.frame.saturating_add(224));}
            r.skill_evidence.push((tag,skill,status));
        }
        self.skill_retry.retain(|(tag,_),until|w.own.contains_key(tag)&&w.frame<*until);
    }
    fn outstanding(&self,job:Job,w:&World)->u32 {
        let actual=match job {
            Job::Build(k)=>w.count(k),
            Job::Train(k)|Job::Warp(k)=>w.count(k)+w.queued(k),
            Job::Research(u)=>u32::from(w.upgrades.contains(&u)||w.research_order(u)),
            Job::MorphGate=>w.count(Kind::WarpGate),Job::MergeArchon=>w.count(Kind::Archon),Job::RearmCarrier=>0,
        };
        let pending=self.pending.values().filter(|t| {
            (match (job,t.offer.job) {
                (Job::Train(a)|Job::Warp(a),Job::Train(b)|Job::Warp(b))=>a==b,
                (a,b)=>a==b,
            })
            && !w.own.get(&t.offer.actor).map_or(false,|a|matches!(t.offer.job,Job::Train(_)|Job::Warp(_)|Job::Research(_)|Job::RearmCarrier) && matches!(a.order,Order::Macro(j,_) if j==t.offer.job))
        }).count() as u32;
        actual+pending
    }
    pub fn current_outstanding(&self,j:Job,w:&World)->u32{self.outstanding(j,w)}
    pub fn needs(&self,w:&World,p:&Plan)->Vec<Job> {
        let mut out=Vec::new();
        for d in &p.demands {
            if self.outstanding(d.job,w)>=d.desired || out.contains(&d.job){continue;}
            out.push(d.job);
            // Return the entire ordered frontier. L2 reserves scarce dimensions
            // at admission instead of suppressing unrelated L0 offers.
        }
        if !p.priority.is_empty(){out.sort_by_key(|j|(p.priority.get(j).copied().unwrap_or(u8::MAX),
            self.demand_age.get(&Self::commitment_key(*j)).copied().unwrap_or(w.frame)));}
        out
    }
    pub fn step(&mut self,w:&World,p:&Plan,offers:&[Offer],sink:&mut impl Sink)->Result<Report,&'static str> {
        if !w.valid() {return Err("invalid world");}
        if p.based_on!=w.frame{return Err("stale decision");}
        if !goal_valid(p.army)||p.scout.iter().chain(p.defense.iter()).chain(p.harass.iter()).chain(p.expansion.iter())
            .chain(p.intel.approach.target.iter()).chain(p.intel.approach.origin.iter()).chain(p.intel.approach.waypoint.iter()).chain(p.intel.approach.staging.iter()).any(|x|!x.valid())||
            p.intel.secondary.map_or(false,|(q,n)|!q.valid()||n==0||p.defense_quota.saturating_add(n)>w.ready_army()){return Err("invalid strategic scope");}
        if self.last.map_or(false,|f|w.frame<=f) {return Err("stale world");}
        self.last=Some(w.frame);
        let mut r=Report{frame:w.frame,..Report::default()};
        self.spell_claims.expire(w.frame);
        self.brains.retain(|t,_|w.own.contains_key(t)||w.cargo_owner(*t).is_some());
        let mut fire=crate::match_tactics::FireBook::observed(w);
        self.reconcile(w,&mut r);
        self.sync_commitments(w,p,&mut r);
        let mut used=self.busy_actors();
        for (&tag,_) in &self.skill_attempts{if w.own.get(&tag).map_or(false,|a|matches!(a.order,Order::Casting(_))){used.insert(tag);}}
        let special_claims=self.special.reserved_for_macro();
        let mut bank=self.pending.values().fold(w.bank,|b,t|b.sub(t.offer.cost));
        let mut issued=0;
        let mut needs=self.needs(w,p);
        let keys:BTreeSet<_>=needs.iter().copied().map(Self::commitment_key).collect();
        self.demand_age.retain(|j,_|keys.contains(j));
        for j in keys{self.demand_age.entry(j).or_insert(w.frame);}
        // L1 fixes priority bands; L2 may only age within an explicitly
        // delegated band. Plan::basic preserves fixture insertion ordering.
        if !p.priority.is_empty(){needs.sort_by_key(|j|(p.priority.get(j).copied().unwrap_or(u8::MAX),
            self.demand_age.get(&Self::commitment_key(*j)).copied().unwrap_or(w.frame)));}
        for job in needs {
            if issued>=4 {break;}
            let demand=p.demands.iter().filter(|d|d.job==job).map(|d|d.desired).max().unwrap_or(0);
            if !w.ready_for(job){continue;}
            if let Some(&cost)=w.rules.get(&job) {
                if !cost.fits(bank) {
                    r.blocked.push(job);
                    if p.save.contains(&job)&&cost.supply<=bank.supply {
                        bank=bank.reserve_shortfall(cost);r.savings.push(job);
                    }
                    continue;
                }
            }
            for &offer in offers.iter().filter(|o|o.job==job) {
                if issued>=4 || self.outstanding(job,w)>=demand {break;}
                if used.contains(&offer.actor)||special_claims.contains(&offer.actor) || !offer_valid(w,offer) {continue;}
                let partner=if job==Job::MergeArchon {if let Target::Unit(t)=offer.target{Some(t)}else{continue;}}else{None};
                if partner.map_or(false,|t|used.contains(&t)||special_claims.contains(&t)){continue;}
                if self.history.iter().rev().take(32).any(|t|t.offer.job==job &&
                    (t.offer.actor==offer.actor || matches!(job,Job::Build(_))) &&
                    matches!(t.state,State::NoCall|State::UnconfirmedTimeout) &&
                    w.frame.saturating_sub(t.settled_frame.unwrap_or(t.frame))<112){continue;}
                // Avoid duplicate sites while reservations are unresolved.
                if offer.site.map_or(false,|s|self.pending.values().any(|t|t.offer.site.map_or(false,|p|s.dist(p)<3.0))) {continue;}
                if !offer.cost.fits(bank) {r.blocked.push(job);break;}
                let id=self.id();
                // Remove old local task claim before granting the macro claim.
                self.release(offer.actor,ReleaseReason::MacroClaim,&mut r);if let Some(t)=partner{self.release(t,ReleaseReason::MacroClaim,&mut r);}
                let intent=Intent{task:id,actor:offer.actor,frame:w.frame,action:Action::Macro(offer)};
                let commitment=self.commitments[&Self::commitment_key(job)].id;
                r.macro_links.push((id,commitment));
                let mut t=Task{commitment,id,offer,frame:w.frame,state:State::AwaitingEvidence,baseline:w.own.keys().copied().collect(),settled_frame:None};
                used.insert(offer.actor);if let Some(t)=partner{used.insert(t);}issued+=1;
                let called=sink.invoke(intent);r.issued.push((intent,called));
                if called {bank=bank.sub(offer.cost);self.pending.insert(id,t);self.demand_age.insert(Self::commitment_key(job),w.frame);} else {t.state=State::NoCall;self.record(t,&mut r);}
                // Build/warp placements differ only after a new legal observation.
                if matches!(job,Job::Build(_)|Job::Warp(_)|Job::Research(_)|Job::MergeArchon){break;}
            }
            // Optional requests never block unrelated lower-priority jobs.
            if r.blocked.last()==Some(&job)&&p.save.contains(&job) {
                if let Some(&cost)=w.rules.get(&job) {
                    if cost.supply<=bank.supply {bank=bank.reserve_shortfall(cost);r.savings.push(job);}
                }
            }
        }
        r.macro_bank_after=bank;
        // Assign disjoint teams, not separate match modes. Preserve membership on
        // close strategic updates to avoid unnecessary task/intent resets.
        let mut roles:BTreeMap<Tag,Goal>=BTreeMap::new();
        if let Some(point)=p.defense {
            let mut candidates:Vec<_>=w.own.iter().filter(|(&tag,a)|!used.contains(&tag)&&a.ready&&a.kind.fighter()).collect();
            let mut local_mix=BTreeMap::new();
            for e in w.enemies.values().filter(|e|e.detail.armed&&e.pos.dist(point)<24.0){
                *local_mix.entry(crate::match_composition::Signature::enemy(e)).or_insert(0u32)+=100;
            }
            candidates.sort_by(|(lt,l),(rt,r)|{
                let score=|t:Tag,a:&Own|a.pos.dist(point)-if self.assignments.get(&t).map_or(false,|old|matches!(old.goal,Goal::Defend(q) if q.dist(point)<8.0)){10.0}else{0.0}
                    -crate::match_composition::average_matchup(&w.combat,a.kind,&local_mix).map_or(0.0,|v|(v*0.4).min(15.0));
                score(**lt,l).total_cmp(&score(**rt,r))
            });
            let air=w.enemies.values().filter(|e|e.detail.flying&&e.detail.armed&&e.pos.dist(point)<24.0).count();
            let air_slots=(air*2).min(p.defense_quota as usize);
            let mut assigned=0;
            for (&tag,a) in candidates.iter().copied().filter(|(_,a)|crate::match_composition::weapon_value(&w.combat,a.kind,crate::match_composition::Signature{kind:None,air:true,attributes:0}).map_or(a.kind.anti_air(),|v|v>0.0)).take(air_slots){
                let _=a;roles.insert(tag,Goal::Defend(point));assigned+=1;
            }
            for (&tag,_) in candidates{
                if assigned>=p.defense_quota as usize{break;}
                if !roles.contains_key(&tag){roles.insert(tag,Goal::Defend(point));assigned+=1;}
            }
        }
        if let Some((point,quota))=p.intel.secondary{
            // Secondary base defense uses the same exclusive assignment map,
            // not a second controller or independently counted fighters.
            let mut mix=BTreeMap::new();
            for e in w.enemies.values().filter(|e|e.detail.armed&&e.pos.dist(point)<24.0){
                *mix.entry(crate::match_composition::Signature::enemy(e)).or_insert(0u32)+=100;
            }
            let mut candidates:Vec<_>=w.own.iter().filter(|(&t,a)|!used.contains(&t)&&!roles.contains_key(&t)&&a.ready&&a.kind.fighter()).collect();
            candidates.sort_by(|(lt,l),(rt,r)|{
                let score=|t:Tag,u:&Own|u.pos.dist(point)-
                    crate::match_composition::average_matchup(&w.combat,u.kind,&mix).map_or(0.0,|v|(v*0.4).min(15.0))-
                    if self.assignments.get(&t).map_or(false,|a|matches!(a.goal,Goal::Defend(q) if q.dist(point)<8.0)){10.0}else{0.0};
                score(**lt,l).total_cmp(&score(**rt,r))
            });
            let air=w.enemies.values().filter(|e|e.detail.armed&&e.detail.flying&&e.pos.dist(point)<24.0).count();
            let air_slots=(air*2).min(quota as usize);
            let mut assigned=0usize;
            for (&tag,a) in candidates.iter().copied().filter(|(_,a)|crate::match_composition::weapon_value(&w.combat,a.kind,crate::match_composition::Signature{kind:None,air:true,attributes:0}).map_or(a.kind.anti_air(),|v|v>0.0)).take(air_slots){
                let _=a;roles.insert(tag,Goal::Defend(point));assigned+=1;
            }
            for (&tag,_) in candidates{
                if assigned>=quota as usize{break;}
                if !roles.contains_key(&tag){roles.insert(tag,Goal::Defend(point));assigned+=1;}
            }
        }
        if let Some(point)=p.scout {
            let expansion_scout=p.expansion.map_or(false,|q|q.dist(point)<4.0);
            let air_scout=p.intel.scout.air_required&&p.intel.scout.point.map_or(false,|q|q.dist(point)<1.0);
            let mut candidates:Vec<_>=w.own.iter().filter(|(&tag,a)|!used.contains(&tag)&&!roles.contains_key(&tag)&&a.ready&&
                (a.kind==Kind::Observer||!air_scout&&(a.kind==Kind::Zealot||(a.kind==Kind::Probe&&(expansion_scout||w.ready_army()==0)&&
                    matches!(a.order,Order::Idle|Order::Gather(_)|Order::Return|Order::Move(_)))))).collect();
            candidates.sort_by(|(lt,l),(rt,r)|{
                let score=|t:Tag,a:&Own| a.pos.dist(point)+match a.kind{Kind::Observer=>0.0,Kind::Zealot=>35.0,_=>if expansion_scout{10.0}else{60.0}}
                    -if self.assignments.get(&t).map_or(false,|old|matches!(old.goal,Goal::Scout(q) if q.dist(point)<8.0)){25.0}else{0.0};
                score(**lt,l).total_cmp(&score(**rt,r))
            });
            if let Some((&tag,_))=candidates.first().copied(){roles.insert(tag,Goal::Scout(point));}
        }
        if let Some(point)=p.harass.filter(|_|!p.campaign.local_threat||w.ready_army().saturating_sub(p.campaign.defensive_fighters)>=8) {
            let mut candidates:Vec<_>=w.own.iter().filter(|(&tag,a)|!used.contains(&tag)&&!roles.contains_key(&tag)&&a.ready&&
                matches!(a.kind,Kind::Oracle|Kind::DarkTemplar|Kind::Adept|Kind::Phoenix)&&
                if a.detail.flying{p.campaign.raid_air<50}else{p.campaign.raid_ground<50}).collect();
            candidates.sort_by(|(lt,l),(rt,r)|{
                let score=|t:Tag,a:&Own|a.pos.dist(point)-if self.assignments.get(&t).map_or(false,|old|matches!(old.goal,Goal::Harass(q) if q.dist(point)<8.0)){15.0}else{0.0};
                score(**lt,l).total_cmp(&score(**rt,r))
            });
            for (&tag,_) in candidates.into_iter().take(if w.ready_army()>=16{2}else{1}){roles.insert(tag,Goal::Harass(point));}
        }
        // L2 forms a cohort only inside the L1 attack delegation. A bounded
        // quorum prevents a few fast units from initiating a costly piecemeal
        // engagement. The anchor is an observed friendly position, not a new
        // strategic objective. Even a sweeping force is kept together.
        if let Goal::Attack(objective)=p.army {
            let main:Vec<_>=w.own.iter().filter(|(&tag,a)|!used.contains(&tag)&&!roles.contains_key(&tag)&&a.ready&&a.kind.fighter()).collect();
            if !main.is_empty(){
                let quorum=if main.len()<4{main.len()}else{((main.len()+1)/2).clamp(3,8)};
                let previous=self.cohort_anchor;
                let density=|u:&Own|main.iter().filter(|(_,v)|u.pos.dist(v.pos)<=10.0).count();
                let largest=main.iter().map(|(_,a)|density(a)).max().unwrap_or(0);
                let assembling_candidate=largest<quorum;
                let safe=|u:&Own|!w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(u.pos)<12.0);
                let safe_exists=assembling_candidate&&main.iter().any(|(_,u)|safe(u));
                let anchor=main.iter().filter(|(_,u)|!safe_exists||safe(u)).max_by(|(_,a),(_,b)|{
                    let continuity=|u:&Own|previous.map_or(false,|p|u.pos.dist(p)<8.0);
                    density(a).cmp(&density(b)).then_with(||continuity(a).cmp(&continuity(b)))
                        .then_with(||if assembling_candidate{b.pos.dist(w.home).total_cmp(&a.pos.dist(w.home))}
                            else{b.pos.dist(objective).total_cmp(&a.pos.dist(objective))})
                }).map(|(_,a)|a.pos).unwrap();
                self.cohort_anchor=Some(anchor);
                let nearby=main.iter().filter(|(_,v)|anchor.dist(v.pos)<=10.0).count();
                let assembling=nearby<quorum;
                r.cohesion=Some(Cohesion{anchor,main:main.len() as u32,near:nearby as u32,quorum:quorum as u32,assembling});
                for (&tag,u) in main {
                    if assembling||u.pos.dist(anchor)>18.0{roles.insert(tag,Goal::Rally(anchor));}
                    else if p.intel.approach.target.map_or(false,|q|q.dist(objective)<1.0){
                        use crate::match_geography::RouteStatus;
                        let route=p.intel.approach;
                        if route.origin.map_or(false,|q|q.dist(anchor)>=18.0){
                            // Route was evaluated for another front. Rally the
                            // actual cohort, then feed its tags back to L1.
                            roles.insert(tag,Goal::Rally(anchor));
                        }else if route.hold||route.status==RouteStatus::Disconnected&&!u.detail.flying{
                            roles.insert(tag,Goal::Rally(route.staging.filter(|q|q.dist(anchor)<18.0).unwrap_or(anchor)));
                        }else if route.status==RouteStatus::Ground&&!u.detail.flying{
                            if let Some(q)=route.waypoint.filter(|q|q.dist(objective)>3.0&&q.dist(anchor)<24.0){
                                roles.insert(tag,if u.pos.dist(q)>2.5{Goal::Attack(q)}else{Goal::Rally(q)});
                            }
                        }
                    }
                }
                // Supporting casters use the same front's rally scope (spells
                // remain enabled); transports/detectors do not run to an
                // unseen distant objective ahead of the fighting cohort.
                for (&tag,u) in &w.own{
                    if used.contains(&tag)||roles.contains_key(&tag)||!u.ready{continue;}
                    match u.kind{
                        Kind::HighTemplar|Kind::Disruptor=>{roles.insert(tag,Goal::Rally(anchor));},
                        Kind::WarpPrism|Kind::Observer=>{roles.insert(tag,Goal::Support(anchor));},
                        _=>{}
                    }
                }
            }else{self.cohort_anchor=None;}
        }else{self.cohort_anchor=None;}
        self.special.coordinate(w,p,&used,&mut roles);
        // Resource geography and safety are per-observation facts shared by
        // all workers. Do not repeat a full base/enemy scan per worker/patch.
        let resource_base:BTreeMap<Tag,Tag>=w.resources.iter().filter_map(|(&tag,res)|w.mineral_base(res.pos).map(|base|(tag,base))).collect();
        let safe_resources:BTreeSet<Tag>=w.resources.iter().filter(|(_,res)|safe_resource(w,res.pos)).map(|(&t,_)|t).collect();
        let mut mineral_capacity:BTreeMap<Tag,u32>=BTreeMap::new();
        for (&tag,&base) in &resource_base{if !w.resources[&tag].gas{*mineral_capacity.entry(base).or_default()+=w.resources[&tag].ideal;}}
        for (&tag,a) in &w.own{if a.kind==Kind::Nexus&&a.ready{let n=mineral_capacity.entry(tag).or_default();*n=(*n).max(a.ideal);}}
        let mut minerals:BTreeMap<Tag,u32>=BTreeMap::new();
        let mut loads:BTreeMap<Tag,u32>=BTreeMap::new();
        let mut gas_assign:BTreeMap<Tag,u32>=w.resources.iter().filter(|(_,res)|res.gas).map(|(&t,res)|(t,res.assigned)).collect();
        let tracked_target=|tag:Tag,a:&Own| match a.order {Order::Gather(t)=>Some(t),Order::Return=>self.assignments.get(&tag).and_then(|x|if let Goal::Mine(t)=x.goal{Some(t)}else{None}),_=>None};
        let previous_targets:BTreeMap<Tag,Tag>=w.own.iter().filter(|(_,a)|a.kind==Kind::Probe).filter_map(|(&tag,a)|tracked_target(tag,a).map(|t|(tag,t))).collect();
        for &t in previous_targets.values(){
            if let Some(res)=w.resources.get(&t) {if !res.gas{
                *minerals.entry(t).or_default()+=1;
                if let Some(&base)=resource_base.get(&t){*loads.entry(base).or_default()+=1;}
            }}
        }
        // Assigned-harvester values are native facts; local counts include fresh
        // per-frame commitments to avoid sending every worker to one patch.
        for (&t,a) in &w.own {if a.kind==Kind::Nexus&&a.ready{let n=loads.entry(t).or_default();*n=(*n).max(a.assigned);}}
        let mut transfers=0;
        while self.transfer_frames.front().map_or(false,|f|w.frame.saturating_sub(*f)>=112){self.transfer_frames.pop_front();}
        // Count native occupancy and already observed orders conservatively.
        let mut tracked_gas=BTreeMap::<Tag,u32>::new();
        for &t in previous_targets.values(){if w.resources.get(&t).map_or(false,|res|res.gas){*tracked_gas.entry(t).or_default()+=1;}}
        for (t,n) in tracked_gas{let c=gas_assign.entry(t).or_default();*c=(*c).max(n);}
        let gas_limit=p.economy.gas_workers.unwrap_or(u32::MAX);
        let mut total_gas=gas_assign.values().copied().sum::<u32>();
        let mut local_claims:BTreeSet<Tag>=self.assignments.keys().copied().filter(|tag|
            self.skill_attempts.contains_key(tag)&&w.own.get(tag).map_or(false,|a|matches!(a.order,Order::Casting(_)))).collect();
        let mut main_feedback=BTreeSet::new();let mut scout_feedback=Vec::new();
        for (&tag,a) in &w.own {
            if used.contains(&tag)||!a.ready||matches!(a.order,Order::Macro(Job::MergeArchon|Job::MorphGate|Job::RearmCarrier,_)){continue;}
            let emergency_retreat=if a.kind==Kind::Probe && matches!(a.order,Order::Idle|Order::Gather(_)|Order::Return|Order::Move(_)){
                worker_safety(w,a)
            } else {None};
            let goal=if let Some(safe)=emergency_retreat {Goal::Retreat(safe)}
            else if let Some(&g)=roles.get(&tag){g}
            else if a.kind==Kind::Probe {
                // Active macro construction is never interrupted by gathering.
                if !matches!(a.order,Order::Idle|Order::Gather(_)|Order::Return|Order::Move(_)){continue;}
                if let Some(safe)=worker_safety(w,a) {Goal::Retreat(safe)}
                else {
                    let current=previous_targets.get(&tag).copied().filter(|t|w.resources.contains_key(t));
                    let current_gas=current.map_or(false,|t|w.resources[&t].gas);
                    let gas=w.resources.iter().filter(|(&t,res)|res.gas&&total_gas<gas_limit&&resource_base.contains_key(&t)&&
                        gas_assign.get(&t).copied().unwrap_or(0)<res.ideal&&a.pos.dist(res.pos)<25.0&&safe_resources.contains(&t))
                        .min_by(|(_,x),(_,y)|a.pos.dist(x.pos).total_cmp(&a.pos.dist(y.pos))).map(|(&t,_)|t);
                    let mineral=w.resources.iter().filter(|(&t,res)|!res.gas&&resource_base.contains_key(&t)&&safe_resources.contains(&t))
                        .min_by(|(tx,x),(ty,y)|{
                            let score=|t:Tag,res:&Resource| {let saturation=resource_base.get(&t).map(|b|(loads.get(b).copied().unwrap_or(0),mineral_capacity.get(b).copied().unwrap_or(0))).unwrap_or((0,0));
                                a.pos.dist(res.pos)*0.55+18.0*minerals.get(&t).copied().unwrap_or(0).saturating_sub(1) as f32+
                                3.0*saturation.0.saturating_sub(saturation.1) as f32};
                            score(**tx,x).total_cmp(&score(**ty,y))
                        }).map(|(&t,_)|t);
                    let overloaded=current.map_or(false,|t|{
                        let res=w.resources[&t];
                        !res.gas&&resource_base.get(&t).map_or(false,|b|loads.get(b).copied().unwrap_or(0)>mineral_capacity.get(b).copied().unwrap_or(0).saturating_add(2))
                    });
                    let resettle=if overloaded {
                        // Choose an actually under-saturated *different* base,
                        // rather than moving workers around the same full mineral line.
                        let old_base=current.and_then(|t|resource_base.get(&t).copied());
                        w.resources.iter().filter(|(&t,res)|!res.gas&&safe_resources.contains(&t)&&
                            resource_base.get(&t).map_or(false,|b|Some(*b)!=old_base&&
                                loads.get(b).copied().unwrap_or(0)<mineral_capacity.get(b).copied().unwrap_or(0)))
                            .min_by(|(tx,x),(ty,y)|{
                                let score=|t:Tag,res:&Resource|a.pos.dist(res.pos)+12.0*minerals.get(&t).copied().unwrap_or(0) as f32;
                                score(**tx,x).total_cmp(&score(**ty,y))
                            }).map(|(&t,_)|t)
                    }else{None};
                    let can_transfer=transfers<2 && self.transfer_frames.len()<4 && !matches!(a.order,Order::Return) &&
                        self.assignments.get(&tag).and_then(|x|x.last).map_or(true,|(f,_)|w.frame.saturating_sub(f)>112);
                    let safe_mineral=if current_gas&&total_gas>gas_limit&&can_transfer{w.resources.iter().filter(|(&t,res)|!res.gas&&safe_resources.contains(&t)&&minerals.get(&t).copied().unwrap_or(0)<res.ideal&&
                        resource_base.get(&t).map_or(false,|b|loads.get(b).copied().unwrap_or(0)<mineral_capacity.get(b).copied().unwrap_or(0)))
                        .min_by(|(tx,x),(ty,y)|{
                            let score=|t:Tag,r:&Resource|a.pos.dist(r.pos)+12.0*minerals.get(&t).copied().unwrap_or(0) as f32;
                            score(**tx,x).total_cmp(&score(**ty,y))
                        }).map(|(&t,_)|t)}else{None};
                    // Do not pull a gas worker without a genuinely available safe
                    // mineral slot or while the worker is returning cargo.
                    let chosen=if matches!(a.order,Order::Return)&&current.is_some(){current}
                    else if current_gas && current.map_or(false,|t|safe_resources.contains(&t)){
                        if total_gas>gas_limit&&can_transfer&&safe_mineral.is_some(){safe_mineral}else{current}
                    }
                        else if let Some(t)=gas.filter(|_|can_transfer||current.is_none()){Some(t)}
                        else if overloaded&&can_transfer {resettle.or(current.filter(|t|safe_resources.contains(t))).or(mineral)}
                        else {current.filter(|t|safe_resources.contains(t)).or(mineral)};
                    if let Some(t)=chosen {
                        if chosen!=current{
                            if current.is_some(){
                                transfers+=1;self.transfer_frames.push_back(w.frame);
                                if w.resources[&t].gas{r.gas_transfers+=1;}else{r.mineral_transfers+=1;}
                            }
                            if let Some(old)=current{
                                if w.resources[&old].gas {total_gas=total_gas.saturating_sub(1);if let Some(x)=gas_assign.get_mut(&old){*x=x.saturating_sub(1);}}
                                else {if let Some(x)=minerals.get_mut(&old){*x=x.saturating_sub(1);}if let Some(base)=resource_base.get(&old){if let Some(x)=loads.get_mut(base){*x=x.saturating_sub(1);}}}
                            }
                            if w.resources[&t].gas{total_gas=total_gas.saturating_add(1);*gas_assign.entry(t).or_default()+=1;}
                            else{*minerals.entry(t).or_default()+=1;if let Some(&b)=resource_base.get(&t){*loads.entry(b).or_default()+=1;}}
                        }Goal::Mine(t)
                    }else{Goal::Guard(w.home)}
                }
            } else if a.kind.army(){
                if a.kind==Kind::WarpPrism{Goal::Support(match p.army{Goal::Attack(q)|Goal::Defend(q)|Goal::Retreat(q)|Goal::Guard(q)=>q,_=>w.home})}
                else{p.army}
            } else if matches!(a.kind,Kind::Nexus|Kind::PhotonCannon|Kind::ShieldBattery) {Goal::Support(a.pos)}
            else{continue;};
            r.delegation.note(a,goal);
            if a.kind.fighter()&&matches!(p.army,Goal::Attack(_))&&matches!(goal,Goal::Attack(_)|Goal::Rally(_)){main_feedback.insert(tag);}
            if let Goal::Scout(q)=goal{scout_feedback.push((tag,q));}
            local_claims.insert(tag);
            if self.assignments.get(&tag).map_or(true,|x|!same_goal(x.goal,goal)){
                self.release(tag,ReleaseReason::Reassigned,&mut r);
                let id=self.id();self.assignments.insert(tag,Assignment{id,goal,last:None});
                r.assignments.push((tag,id,goal));
            }
            self.assignments.get_mut(&tag).unwrap().goal=goal;
            let task=self.assignments[&tag].id;
            // A declined/unconfirmed spell must not prevent movement or ordinary
            // attacks. Remove only that Actor's temporarily unavailable spell.
            let mut local=a.clone();
            local.detail.skills.retain(|skill|!self.skill_retry.contains_key(&(tag,*skill))
                && !self.skill_attempts.contains_key(&tag));
            let assessed=a.kind.army()&&!a.kind.temporary();
            let facts=if assessed{crate::match_tactics::local(w,tag,a)}else{Default::default()};
            let brain=self.brains.entry(tag).or_default();
            let mut decision=brain.decide(w,tag,&local,goal,&fire,facts);
            // Reject conflicting skill methods only; L3 chooses its own next
            // proposal using the remaining local methods. Bounded retries.
            for _ in 0..5{
                let Some(Action::Skill(s,t))=decision.action else{break;};
                if !self.spell_claims.conflicts(s,t,a.pos){break;}
                r.tactics.skill_conflicts+=1;
                if matches!(t,Target::Point(_)){r.area_conflicts+=1;}
                local.detail.skills.remove(&s);
                decision=brain.decide(w,tag,&local,goal,&fire,facts);
            }
            let mut proposal=decision.action;
            if matches!(proposal,Some(Action::Skill(s,t)) if self.spell_claims.conflicts(s,t,a.pos)){proposal=None;}
            if assessed{
                r.tactics.assessed+=1;
                r.tactics.threatened+=u32::from(facts.direct>0||facts.pressure>0.0);
                r.tactics.retreating+=u32::from(decision.mode==crate::match_micro::TacticalMode::Withdraw);
                r.tactics.recovering+=u32::from(decision.mode==crate::match_micro::TacticalMode::Recover);
                r.tactics.focus_redirects+=u32::from(decision.redirected);
            }
            if let Some(action)=proposal{
                let interval=if matches!(action,Action::Gather(_)){48}else if matches!(action,Action::Skill(..)){48}else{16};
                if self.assignments[&tag].last.map_or(false,|(f,x)|w.frame.saturating_sub(f)<interval &&
                    (x==action||matches!((x,action),(Action::Move(p),Action::Move(q)) if p.dist(q)<1.25))){continue;}
                if let Action::Skill(skill,t)=action{
                    if self.skill_attempts.contains_key(&tag){continue;}
                    let intent=Intent{task,actor:tag,frame:w.frame,action};
                    let called=sink.invoke(intent);r.issued.push((intent,called));
                    self.special.note_call(tag,skill,called,w.frame);
                    if called{
                        self.skill_attempts.insert(tag,SkillAttempt::new(w,a,skill,t));
                        self.spell_claims.note(skill,t,a.pos,w.frame);
                        fire.forget(tag);
                        if assessed{r.tactics.skill_calls+=1;}
                    }
                    else{self.skill_retry.insert((tag,skill),w.frame.saturating_add(112));}
                }else {
                    // Let an observed in-progress cast settle before replacing it.
                    if matches!(a.order,Order::Casting(_)) && self.skill_attempts.contains_key(&tag){continue;}
                    let intent=Intent{task,actor:tag,frame:w.frame,action};
                    let called=sink.invoke(intent);r.issued.push((intent,called));
                    if called{
                        fire.forget(tag);
                        if let Action::Attack(Target::Unit(t))=action{
                            fire.note(w,tag,a,t);
                            if assessed&&a.detail.weapon_ready&&a.detail.cooldown_left.map_or(false,|v|v.is_finite()&&v>=0.0&&v<=f32::EPSILON)&&a.detail.in_range.contains(&t){r.tactics.shot_calls+=1;}
                        }
                        if assessed&&matches!(action,Action::Move(_))&&matches!(decision.mode,crate::match_micro::TacticalMode::Maneuver|crate::match_micro::TacticalMode::Withdraw|crate::match_micro::TacticalMode::Recover){r.tactics.maneuver_calls+=1;}
                    }
                }
                self.assignments.get_mut(&tag).unwrap().last=Some((w.frame,action));
            }
        }
        let inactive:Vec<_>=self.assignments.keys().copied().filter(|t|!local_claims.contains(t)).collect();
        for tag in inactive{self.release(tag,ReleaseReason::NoRole,&mut r);}
        self.sync_commitments(w,p,&mut r);
        self.reconcile_expansion(w,p,&mut r);
        // Expansion remains a strategic intention even if no local offer could
        // be served. Only rotate after sustained affordable visible deferral.
        if let Some(site)=p.expansion{
            let needed=self.needs(w,p).contains(&Job::Build(Kind::Nexus));
            let affordable=w.rules.get(&Job::Build(Kind::Nexus)).map_or(false,|c|c.fits(w.bank));
            let served=r.issued.iter().any(|(i,called)|*called&&matches!(i.action,Action::Macro(o) if o.job==Job::Build(Kind::Nexus)));
            self.director.note_expansion(w.frame,site,needed&&affordable&&w.visible_point(site)&&!served);
        }
        self.director.note_delegation(main_feedback,scout_feedback);
        Ok(r)
    }
}
fn same_goal(a:Goal,b:Goal)->bool { match(a,b) {
    (Goal::Guard(a),Goal::Guard(b))|(Goal::Scout(a),Goal::Scout(b))|(Goal::Attack(a),Goal::Attack(b))|
    (Goal::Defend(a),Goal::Defend(b))|(Goal::Harass(a),Goal::Harass(b))|(Goal::Support(a),Goal::Support(b))|
    (Goal::Rally(a),Goal::Rally(b))|(Goal::Retreat(a),Goal::Retreat(b))=>a.dist(b)<6.0,
    (Goal::Mine(a),Goal::Mine(b))|(Goal::Merge(a),Goal::Merge(b))|(Goal::Board(a),Goal::Board(b))=>a==b,
    (Goal::Evacuate(t,a),Goal::Evacuate(u,b))=>t==u&&a.dist(b)<6.0,
    (Goal::Recall(a),Goal::Recall(b))|(Goal::RecallWait(a),Goal::RecallWait(b))|(Goal::CreateScout(a),Goal::CreateScout(b))|
    (Goal::NovaControl(a),Goal::NovaControl(b))|(Goal::ShadeControl(a),Goal::ShadeControl(b))=>a.dist(b)<3.0,(Goal::CancelTransfer,Goal::CancelTransfer)=>true,_=>false
}}
fn same_target(a:Target,b:Target)->bool { match (a,b) {(Target::None,Target::None)=>true,(Target::Unit(a),Target::Unit(b))=>a==b,(Target::Point(a),Target::Point(b))=>a.dist(b)<1.5,_=>false} }
pub fn producer_supports(j:Job,k:Kind)->bool {
    use Kind::*;use Upgrade::*;
    match j {
        Job::Build(_)=>k==Probe,Job::MorphGate=>k==Gateway,Job::Warp(_)=>k==Kind::WarpGate,Job::RearmCarrier=>k==Carrier,
        Job::MergeArchon=>matches!(k,HighTemplar|DarkTemplar),
        Job::Train(Probe|Mothership)=>k==Nexus,
        Job::Train(Zealot|Stalker|Adept|Sentry|HighTemplar|DarkTemplar)=>k==Gateway,
        Job::Train(Immortal|Observer|WarpPrism|Colossus|Disruptor)=>k==RoboticsFacility,
        Job::Train(Phoenix|VoidRay|Oracle|Carrier|Tempest)=>k==Stargate,
        Job::Research(Upgrade::WarpGate|AirWeapons1|AirWeapons2|AirWeapons3|AirArmor1|AirArmor2|AirArmor3)=>k==CyberneticsCore,
        Job::Research(GroundWeapons1|GroundWeapons2|GroundWeapons3|GroundArmor1|GroundArmor2|GroundArmor3|Shields1|Shields2|Shields3)=>k==Forge,
        Job::Research(Blink|Charge|AdeptSpeed)=>k==TwilightCouncil,
        Job::Research(ThermalLance|ObserverSpeed|PrismSpeed)=>k==RoboticsBay,
        Job::Research(Storm)=>k==TemplarArchive,Job::Research(DarkBlink)=>k==DarkShrine,
        Job::Research(PhoenixRange|VoidRaySpeed|TempestGround)=>k==FleetBeacon,
        _=>false
    }
}
fn offer_valid(w:&World,o:Offer)->bool {
    let Some(a)=w.own.get(&o.actor) else{return false;};
    if !a.ready || !w.ready_for(o.job) || o.site.map_or(false,|s|!s.valid()) || w.rules.get(&o.job)!=Some(&o.cost) {return false;}
    match o.job {
        Job::Build(k)=>a.kind==Kind::Probe && !k.army() && !k.temporary() && k!=Kind::Probe &&
            matches!(a.order,Order::Idle|Order::Gather(_)|Order::Move(_)) && o.site.map_or(false,|s|match o.target {
                Target::Point(p)=>k!=Kind::Assimilator && s.dist(p)<0.1,Target::Unit(t)=>k==Kind::Assimilator && t!=0,_=>false}),
        Job::MorphGate=>a.kind==Kind::Gateway && a.order==Order::Idle && o.target==Target::None,
        Job::Warp(_)=>a.kind==Kind::WarpGate && a.order==Order::Idle && o.site.map_or(false,|s|matches!(o.target,Target::Point(p) if p.dist(s)<0.1)),
        Job::Train(_)|Job::Research(_)|Job::RearmCarrier=>producer_supports(o.job,a.kind) && a.order==Order::Idle && o.target==Target::None,
        Job::MergeArchon=>matches!(a.kind,Kind::HighTemplar|Kind::DarkTemplar) && (a.kind==Kind::DarkTemplar||a.detail.energy.map_or(false,|e|e<50)) && a.order==Order::Idle && o.site.is_some() &&
            matches!(o.target,Target::Unit(t) if t!=o.actor && w.own.get(&t).map_or(false,|b|b.ready&&matches!(b.kind,Kind::HighTemplar|Kind::DarkTemplar)&&b.order==Order::Idle&&(b.kind==Kind::DarkTemplar||b.detail.energy.map_or(false,|e|e<50))&&a.pos.dist(b.pos)<5.0)),
    }
}
fn goal_valid(g:Goal)->bool{match g {Goal::Guard(p)|Goal::Defend(p)|Goal::Scout(p)|Goal::Harass(p)|Goal::Attack(p)|Goal::Rally(p)|Goal::Retreat(p)|Goal::Support(p)|Goal::Recall(p)|Goal::RecallWait(p)|Goal::CreateScout(p)|Goal::NovaControl(p)|Goal::ShadeControl(p)=>p.valid(),
    Goal::Mine(t)|Goal::Merge(t)|Goal::Board(t)=>t!=0,Goal::Evacuate(t,p)=>t.map_or(true,|t|t!=0)&&p.valid(),Goal::CancelTransfer=>true}}
fn safe_resource(w:&World,p:Pos)->bool{!w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(p)<9.0)}
fn worker_safety(w:&World,a:&Own)->Option<Pos>{
    if !w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(a.pos)<7.0){return None;}
    w.own.values().filter(|b|b.kind==Kind::Nexus&&b.ready&&safe_resource(w,b.pos))
        .min_by(|a1,a2|a.pos.dist(a1.pos).total_cmp(&a.pos.dist(a2.pos))).map(|b|b.pos)
        .or_else(||w.resources.values().filter(|r|!r.gas&&safe_resource(w,r.pos)).min_by(|x,y|a.pos.dist(x.pos).total_cmp(&a.pos.dist(y.pos))).map(|r|r.pos))
}
