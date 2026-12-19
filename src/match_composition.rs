//! RC6: public-rule interpretation (L0), and bounded portfolio proposals (L1).
//! No native handle, command, task identity, or resource reservation. The
//! estimates deliberately exclude hidden upgrades, armor/buff interactions,
//! exact hit probability, spell damage, projectile and interceptor simulation.
use crate::match_ai::*;
use crate::match_economy::{EconomyFacts,TechFocus};
use std::collections::{BTreeMap,BTreeSet};

pub const LIGHT:u16=1;pub const ARMORED:u16=2;pub const BIOLOGICAL:u16=4;
pub const MECHANICAL:u16=8;pub const ROBOTIC:u16=16;pub const PSIONIC:u16=32;
pub const MASSIVE:u16=64;pub const STRUCTURE:u16=128;pub const HOVER:u16=256;
pub const HEROIC:u16=512;pub const SUMMONED:u16=1024;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Domain { Ground, Air, Any }
#[derive(Clone,Debug)]
pub struct WeaponFact {
    pub domain:Domain,pub damage:u32,pub attacks:u32,pub cooldown:f32,pub range:f32,
    pub bonuses:Vec<(u16,u32)>,
}
#[derive(Clone,Debug,Default)]
pub struct UnitFact {pub attributes:u16,pub speed:f32,pub weapons:Vec<WeaponFact>}
#[derive(Clone,Debug,Default)]
pub struct Catalog {pub units:BTreeMap<Kind,UnitFact>,pub duration:BTreeMap<Job,u32>}
/// A target class is descriptive, never an executable identity.
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Signature {pub kind:Option<Kind>,pub air:bool,pub attributes:u16}
impl Signature {
    pub fn enemy(e:&Enemy)->Self {
        Self{kind:e.detail.kind,air:e.detail.flying,attributes:e.detail.attributes|
            (if e.detail.light{LIGHT}else{0})|(if e.detail.armored{ARMORED}else{0})|(if e.structure{STRUCTURE}else{0})}
    }
    fn dual(self)->bool{self.kind==Some(Kind::Colossus)}
}
/// Nominal damage-per-cooldown index, not post-armor DPS or legal-shot evidence.
/// Some units use abilities/interceptors rather than a conventional weapon.
/// Those are explicitly not assigned fabricated weapon damage.
pub fn weapon_value(c:&Catalog,k:Kind,t:Signature)->Option<f32>{
    let unit=c.units.get(&k)?;
    let mut best=0.0f32;
    for w in &unit.weapons{
        if !(w.cooldown.is_finite()&&w.cooldown>0.0&&w.attacks>0&&w.range.is_finite()&&w.range>=0.0){continue;}
        if w.domain!=Domain::Any&&!t.dual()&&((w.domain==Domain::Air)!=t.air){continue;}
        let bonus=w.bonuses.iter().filter(|(mask,_)|t.attributes&*mask!=0).map(|(_,n)|*n).max().unwrap_or(0);
        let v=w.damage.saturating_add(bonus) as f32*w.attacks as f32/w.cooldown;
        if v.is_finite(){best=best.max(v.min(200.0));}
    }
    // Empty or entirely unusable weapon facts are unknown, not proof of no ability.
    if unit.weapons.iter().any(|w|w.cooldown.is_finite()&&w.cooldown>0.0&&w.attacks>0&&w.range.is_finite()&&w.range>=0.0){
        Some(best)
    }else{None}
}
pub fn average_matchup(c:&Catalog,k:Kind,mix:&BTreeMap<Signature,u32>)->Option<f32>{
    let mut total=0.0f32;let mut weight=0u32;
    for (&sig,&n) in mix{
        if let Some(v)=weapon_value(c,k,sig){total+=v*n as f32;weight=weight.saturating_add(n);}
    }
    if weight>0{Some(total/weight as f32)}else{None}
}
#[derive(Clone,Copy,Debug)]
struct Contact {sig:Signature,frame:u64}
#[derive(Default)]
pub struct CompositionMemory {contacts:BTreeMap<Tag,Contact>,last:Option<u64>}
#[derive(Clone,Debug,Default)]
pub struct Mix {
    /// Current and stale are separate: stale classes may guide investment but
    /// are never returned as a tag, current threat or attack target.
    pub current:BTreeMap<Signature,u32>,pub estimate:BTreeMap<Signature,u32>,
    pub current_count:u32,pub stale_count:u32,pub air_weight:u32,pub ground_weight:u32,
}
fn relevant(e:&Enemy)->bool {
    !e.worker&&!e.structure&&!e.detail.kind.map_or(false,Kind::temporary)&&
        (e.detail.armed||matches!(e.detail.kind,Some(Kind::HighTemplar|Kind::Disruptor|Kind::Oracle|Kind::DarkTemplar|Kind::Carrier|Kind::Mothership)))
}
impl CompositionMemory {
    pub fn observe(&mut self,w:&World)->Mix{
        if self.last.map_or(false,|f|w.frame<f){self.contacts.clear();}
        self.last=Some(w.frame);
        let mut mix=Mix::default();
        for (&tag,e) in &w.enemies{
            if relevant(e){
                let sig=Signature::enemy(e);
                self.contacts.insert(tag,Contact{sig,frame:w.frame});
                *mix.current.entry(sig).or_default()+=100;
                mix.current_count+=1;
            }else{self.contacts.remove(&tag);}
        }
        self.contacts.retain(|_,c|w.frame.saturating_sub(c.frame)<=896);
        mix.estimate=mix.current.clone();
        // Bound memory growth with deterministic oldest-first release.
        if self.contacts.len()>512{
            let mut v:Vec<_>=self.contacts.iter().map(|(&t,c)|(c.frame,t)).collect();
            v.sort_unstable();let excess=v.len()-512;
            for (_,t) in v.into_iter().take(excess){self.contacts.remove(&t);}
        }
        for (&tag,c) in &self.contacts{
            if w.enemies.contains_key(&tag){continue;}
            let age=w.frame.saturating_sub(c.frame);
            if age<896{
                let weight=((896-age)*60/896).max(1) as u32;
                *mix.estimate.entry(c.sig).or_default()+=weight;
                mix.stale_count+=1;
            }
        }
        for (&sig,&weight) in &mix.estimate{
            if sig.air{mix.air_weight+=weight;}else{mix.ground_weight+=weight;}
        }
        mix
    }
}
/// Coverage is based on observed ready own units and current visible classes.
/// Carried passengers, pending units and stale contacts do not participate.
/// Conditional spell/interceptor capability is not counted as assured coverage.
pub fn current_coverage(w:&World,mix:&Mix)->Option<u32>{
    if mix.current.is_empty(){return None;}
    let ready:BTreeSet<_>=w.own.values().filter(|a|a.ready&&a.kind.fighter()).map(|a|a.kind).collect();
    if ready.is_empty()||ready.iter().any(|&k|weapon_value(&w.combat,k,Signature{kind:None,air:false,attributes:0}).is_none()){return None;}
    let mut all=0u32;let mut covered=0u32;
    for (&sig,&n) in &mix.current{
        all+=n;
        if ready.iter().any(|&k|weapon_value(&w.combat,k,sig).map_or(false,|v|v>0.0)){covered+=n;}
    }
    if all>0{Some(covered*100/all)}else{None}
}
/// Symmetric, deliberately incomplete nominal weapon indices. Require
/// identified combatants on both sides with usable conventional weapon data.
/// If even one relevant combatant is ability-based or unknown, report None
/// rather than silently claiming a numerical advantage. No enemy memory.
pub fn current_nominal_pair(w:&World,mix:&Mix)->Option<(u32,u32)>{
    if mix.current_count==0{return None;}
    let mut own_mix=BTreeMap::new();
    for a in w.own.values().filter(|a|a.ready&&a.kind.fighter()){
        let facts=w.combat.units.get(&a.kind)?;
        if facts.weapons.is_empty(){return None;}
        *own_mix.entry(Signature{kind:Some(a.kind),air:a.detail.flying,attributes:facts.attributes}).or_insert(0u32)+=100;
    }
    if own_mix.is_empty(){return None;}
    // Conventional comparisons cannot represent active spell/transport roles.
    let conditional=|k|matches!(k,Kind::HighTemplar|Kind::Disruptor|Kind::Oracle|Kind::Carrier|Kind::Mothership);
    if w.own.values().any(|a|a.ready&&conditional(a.kind))||mix.current.keys().any(|s|s.kind.map_or(true,conditional)){return None;}
    let mut own=0.0f32;let mut enemy=0.0f32;
    for (&sig,&weight) in &own_mix{own+=average_matchup(&w.combat,sig.kind?,&mix.current)?*(weight as f32/100.0);}
    for (&sig,&weight) in &mix.current{enemy+=average_matchup(&w.combat,sig.kind?,&own_mix)?*(weight as f32/100.0);}
    Some(((own*10.0).round() as u32,(enemy*10.0).round() as u32))
}
#[derive(Clone,Debug,Default)]
pub struct Route {
    pub cost:Cost,pub duration:Option<u32>,pub next:Option<Job>,
    pub missing:u32,pub waiting:bool,pub possible:bool,
}
fn ready_kind(w:&World,k:Kind)->bool{w.ready(k)>0||(k==Kind::Gateway&&w.ready(Kind::WarpGate)>0)}
fn count_kind(w:&World,k:Kind)->u32{w.count(k)+if k==Kind::Gateway{w.count(Kind::WarpGate)}else{0}}
fn producer(w:&World,j:Job)->bool{
    w.own.values().any(|a|a.ready&&producer_supports(j,a.kind)&&(a.detail.powered||matches!(a.kind,Kind::Probe|Kind::Nexus)))
}
pub fn train_job(w:&World,k:Kind)->Option<Job>{
    let warp=Job::Warp(k);let train=Job::Train(k);
    if w.upgrades.contains(&Upgrade::WarpGate)&&producer(w,warp)&&w.rules.contains_key(&warp){Some(warp)}
    else if w.rules.contains_key(&train){Some(train)}else{None}
}
fn add_cost(a:&mut Cost,b:Cost){a.minerals=a.minerals.saturating_add(b.minerals);a.gas=a.gas.saturating_add(b.gas);a.supply=a.supply.saturating_add(b.supply);}
fn duration_add(a:&mut Option<u32>,b:Option<u32>){*a=(*a).zip(b).map(|(x,y)|x.saturating_add(y));}
fn trace_job(w:&World,j:Job,r:&mut Route,seen:&mut BTreeSet<Job>,visiting:&mut BTreeSet<Job>)->bool{
    if seen.contains(&j){return true;}
    if !visiting.insert(j){return false;}
    let Some(&cost)=w.rules.get(&j)else{return false;};
    // Native host always publishes a prerequisite graph entry. Missing rules
    // or unknown prerequisite kinds cannot be promoted to a reachable path.
    let Some(req)=w.tech.get(&j)else{return false;};
    for &k in req{
        if k==Kind::Other{return false;}
        if ready_kind(w,k){continue;}
        if count_kind(w,k)>0{
            if seen.insert(Job::Build(k)){
                r.waiting=true;r.missing+=1;
                duration_add(&mut r.duration,w.combat.duration.get(&Job::Build(k)).copied());
            }
        }else if !trace_job(w,Job::Build(k),r,seen,visiting){return false;}
    }
    visiting.remove(&j);
    if !seen.insert(j){return true;}
    add_cost(&mut r.cost,cost);
    duration_add(&mut r.duration,w.combat.duration.get(&j).copied());
    r.missing+=1;
    // The route may contain distant jobs, but only a currently reachable
    // first step is a candidate demand. The macro ledger still checks costs,
    // exact producer, offers, placement and pending claims.
    if r.next.is_none()&&w.ready_for(j)&&producer(w,j){r.next=Some(j);}
    true
}
pub fn route(w:&World,j:Job)->Route{
    route_jobs(w,&[j])
}
fn route_jobs(w:&World,jobs:&[Job])->Route{
    let mut r=Route{duration:Some(0),..Route::default()};
    let mut seen=BTreeSet::new();let mut visiting=BTreeSet::new();
    for &j in jobs{
        if !trace_job(w,j,&mut r,&mut seen,&mut visiting){return Route::default();}
    }
    r.possible=true;r.waiting|=r.next.is_none();
    r
}
fn unit_route(w:&World,k:Kind,j:Job)->Route{
    // Count overlapping facilities only once. A spell project is separate
    // from producing its caster, and an observed queue is not completion.
    let storm=Job::Research(Upgrade::Storm);
    if k==Kind::HighTemplar&&w.rules.contains_key(&storm)&&!w.upgrades.contains(&Upgrade::Storm)&&
        !w.own.values().any(|a|matches!(a.order,Order::Macro(Job::Research(Upgrade::Storm),_))){
        let r=route_jobs(w,&[storm,j]);
        if r.possible{return r;}
    }
    route(w,j)
}
fn focus(k:Kind)->TechFocus{
    use Kind::*;
    match k{Immortal|Colossus|Disruptor|WarpPrism|Observer=>TechFocus::Robotics,
        HighTemplar|DarkTemplar=>TechFocus::Templar,
        Phoenix|VoidRay|Oracle|Carrier|Tempest|Mothership=>TechFocus::Air,_=>TechFocus::General}
}
fn specialized(k:Kind)->bool{matches!(k,Kind::Immortal|Kind::Colossus|Kind::Disruptor|Kind::HighTemplar|Kind::Phoenix|Kind::VoidRay|Kind::Carrier|Kind::Tempest)}
fn air_capable(c:&Catalog,k:Kind)->bool{
    weapon_value(c,k,Signature{kind:None,air:true,attributes:0}).map_or(false,|v|v>0.0)
}
fn ground_capable(c:&Catalog,k:Kind)->bool{
    weapon_value(c,k,Signature{kind:None,air:false,attributes:0}).map_or(false,|v|v>0.0)
}
fn role_utility(w:&World,k:Kind,m:&Mix)->f32{
    let ground=m.ground_weight as f32/100.0;
    let air=m.air_weight as f32/100.0;
    let light=m.estimate.iter().filter(|(s,_)|!s.air&&s.attributes&LIGHT!=0).map(|(_,n)|*n).sum::<u32>() as f32/100.0;
    // Conditional utility in the same ranking only, never fabricated DPS.
    // No assumption that observed enemies are actually clustered.
    match k{
        Kind::Disruptor=>if ground>=4.0{11.0+ground.min(10.0)*0.5}else{2.0},
        Kind::HighTemplar=>if w.upgrades.contains(&Upgrade::Storm){if ground+air>=5.0{14.0}else{5.0}}else if w.rules.contains_key(&Job::Research(Upgrade::Storm))&&ground+air>=8.0{8.0}else{4.0},
        Kind::Colossus=>light.min(8.0)*1.1,
        Kind::Carrier=>if w.rules.contains_key(&Job::RearmCarrier){if ground+air>=4.0{12.0}else{7.0}}else{3.0},
        Kind::Oracle=>if w.count(Kind::Oracle)==0{4.0}else{0.0},
        Kind::Mothership=>if w.army_supply>=65{10.0}else{0.0},
        Kind::Sentry=>if w.count(Kind::Sentry)<2{6.0}else{1.0},
        Kind::Zealot=>if ground>=air.max(1.0){3.0}else{0.0},
        _=>0.0
    }
}
fn benefit(w:&World,k:Kind,m:&Mix)->f32{
    let value=if m.estimate.is_empty(){
        let ground=weapon_value(&w.combat,k,Signature{kind:None,air:false,attributes:0}).unwrap_or(0.0);
        let air=weapon_value(&w.combat,k,Signature{kind:None,air:true,attributes:0}).unwrap_or(0.0);
        // Open information is not an enemy prior asserted as fact.
        ground*0.7+air*0.3
    }else{average_matchup(&w.combat,k,&m.estimate).unwrap_or(0.0)};
    let range=w.combat.units.get(&k).map_or(0.0,|f|f.weapons.iter().map(|w|w.range).filter(|r|r.is_finite()&&*r>=0.0).fold(0.0f32,f32::max));
    let speed=w.combat.units.get(&k).map_or(0.0,|f|if f.speed.is_finite(){f.speed.max(0.0).min(8.0)}else{0.0});
    let detection_seen=w.enemies.values().any(|e|matches!(e.detail.kind,Some(Kind::Observer|Kind::PhotonCannon|Kind::Oracle)));
    let discount=if k==Kind::DarkTemplar{if detection_seen{0.45}else{0.75}}else{1.0};
    (value+role_utility(w,k,m)+if value>0.0{range.min(15.0)*0.3+speed*0.2}else{0.0})*discount
}
#[derive(Clone,Debug,Default)]
pub struct Portfolio {
    pub active:bool,pub targets:BTreeMap<Kind,u32>,pub specialist:Option<Kind>,pub next:Option<Job>,
    pub focus:TechFocus,pub waiting:bool,pub route_cost:Cost,pub route_duration:Option<u32>,
    pub budget:Cost,pub mix:Mix,pub coverage:Option<u32>,pub nominal:Option<(u32,u32)>,pub routes_considered:u32,
    pub planned_supply:u32,pub ground_ready:u32,pub air_ready:u32,
}
#[derive(Default)]
pub struct PortfolioDirector {chosen:Option<Kind>,until:u64,prior_wave:BTreeSet<Kind>}
struct Candidate {k:Kind,job:Job,route:Route,value:f32,cost:Cost,producer_group:Option<Kind>,producers:u32,idle:u32}
fn capacity(w:&World,j:Job)->(Option<Kind>,u32,u32){
    let mut group=None;let mut n=0;let mut idle=0;
    for a in w.own.values().filter(|a|a.ready&&producer_supports(j,a.kind)&&(a.detail.powered||a.kind==Kind::Nexus)){
        group=Some(a.kind);n+=1;
        if a.order==Order::Idle{idle+=1;}
    }
    (group,n,idle)
}
fn roster(w:&World,k:Kind)->u32{w.count(k).saturating_add(w.queued(k))}
impl PortfolioDirector {
    pub fn decide(&mut self,w:&World,e:EconomyFacts,m:Mix,emergency:bool)->Portfolio{
        self.decide_with_intel(w,e,m,emergency,Default::default())
    }
    pub fn decide_with_intel(&mut self,w:&World,e:EconomyFacts,m:Mix,emergency:bool,intel:crate::match_intel::IntelSummary)->Portfolio{
        let mut p=Portfolio{mix:m, ..Portfolio::default()};
        p.coverage=current_coverage(w,&p.mix);p.nominal=current_nominal_pair(w,&p.mix);
        // Only use the adaptive planner when real host rules are supplied;
        // the established RC5 policy remains the conservative fallback.
        if w.combat.units.is_empty(){return p;}
        let kinds=[Kind::Zealot,Kind::Stalker,Kind::Adept,Kind::Sentry,Kind::Immortal,Kind::Colossus,
            Kind::Disruptor,Kind::HighTemplar,Kind::DarkTemplar,Kind::Phoenix,Kind::VoidRay,Kind::Oracle,Kind::Carrier,Kind::Tempest,Kind::Mothership];
        let mut candidates=vec![];
        for k in kinds{
            if !w.combat.units.contains_key(&k){continue;}
            let Some(job)=train_job(w,k)else{continue;};
            let Some(&cost)=w.rules.get(&job)else{continue;};
            if cost.supply==0||cost.supply>12||cost.minerals==0&&cost.gas==0{continue;}
            let r=unit_route(w,k,job);if !r.possible{continue;}
            let value=benefit(w,k,&p.mix)+crate::match_intel::investment_bias(w,k,intel);
            if value.is_finite()&&value>0.1{
                let (producer_group,producers,idle)=capacity(w,job);
                candidates.push(Candidate{k,job,route:r,value,cost,producer_group,producers,idle});
            }
        }
        p.routes_considered=candidates.len() as u32;
        // Preserve the opening and provide a genuine basic combat fallback
        // if the native catalog has not yielded any currently reachable route.
        p.active=w.ready(Kind::CyberneticsCore)>0&&candidates.iter().any(|c|c.route.next==Some(c.job));
        if !p.active{self.prior_wave.clear();return p;}
        let bases=w.bases();
        let (im,ig)=e.income.unwrap_or((0,0));
        let horizon=if emergency{15}else{45};
        // Opportunity-cost envelope, NOT real spendable bank. Keep an
        // economy cushion for worker replacement and production power.
        let projected_m=w.bank.minerals.saturating_add(im.saturating_mul(horizon)/60);
        let projected_g=w.bank.gas.saturating_add(ig.saturating_mul(horizon)/60);
        let cushion=if emergency{0}else{50*bases+100};
        let budget=Cost{minerals:projected_m.saturating_sub(cushion).max(w.bank.minerals.min(150)).min(2200),
            gas:projected_g.min(1600),supply:w.bank.supply.max(2).min(16+bases*2)};
        p.budget=budget;
        p.ground_ready=w.own.values().filter(|a|a.ready&&a.kind.fighter()&&ground_capable(&w.combat,a.kind)).count() as u32;
        p.air_ready=w.own.values().filter(|a|a.ready&&a.kind.fighter()&&air_capable(&w.combat,a.kind)).count() as u32;
        let air_needed=p.mix.air_weight>0&&p.air_ready<(p.mix.air_weight/200).max(2);
        let ground_needed=p.ground_ready<3;
        let anticipate_air=intel.air_signal>=100&&p.air_ready<2;
        // Choose one specialist route using payoff, actual catalog investment,
        // already-owned facilities, timing and economic feasibility. A short
        // hysteresis prevents constant tech redirection.
        let project_score=|c:&Candidate|{
            let total=c.route.cost;
            let investment_m=total.minerals.saturating_sub(c.cost.minerals);
            let investment_g=total.gas.saturating_sub(c.cost.gas);
            let affordability=(total.minerals.saturating_sub(projected_m)+total.gas.saturating_sub(projected_g)*2) as f32;
            let time=c.route.duration.map_or(80.0,|d|(d as f32/40.0).min(100.0));
            let gap=if air_needed&&air_capable(&w.combat,c.k){8.0}else if anticipate_air&&air_capable(&w.combat,c.k){3.0}else{0.0};
            (c.value+gap)/(1.0+investment_m as f32/500.0+investment_g as f32/300.0+
                affordability/550.0+time/140.0+roster(w,c.k) as f32*0.12)
        };
        if !emergency&&bases>=2&&w.ready_army()>=5{
            let best=candidates.iter().filter(|c|specialized(c.k)&&(!air_needed||air_capable(&w.combat,c.k)||p.air_ready>=2)&&
                (c.route.next==Some(c.job)||c.route.cost.minerals<=projected_m.saturating_add(350)&&c.route.cost.gas<=projected_g.saturating_add(200)))
                .max_by(|l,r|project_score(l).total_cmp(&project_score(r)).then_with(||r.k.cmp(&l.k)));
            let held=candidates.iter().find(|c|Some(c.k)==self.chosen&&w.frame<self.until&&(!air_needed||air_capable(&w.combat,c.k)));
            let selected=held.filter(|h|best.map_or(true,|b|project_score(h)*1.35>=project_score(b))).or(best);
            if let Some(c)=selected{
                if self.chosen!=Some(c.k)||w.frame>=self.until{self.chosen=Some(c.k);self.until=w.frame.saturating_add(896);}
                p.specialist=Some(c.k);p.focus=focus(c.k);p.route_cost=c.route.cost;p.route_duration=c.route.duration;
                p.waiting=c.route.waiting;
                let desired=(bases/2+1).clamp(1,4);
                if roster(w,c.k)<desired{p.next=c.route.next;}
                // Storm is an actual independent upgrade project, not an
                // assumption that a Templar inherently has the spell.
                if c.k==Kind::HighTemplar&&w.ready(Kind::TemplarArchive)>0&&!w.upgrades.contains(&Upgrade::Storm)&&
                    !w.own.values().any(|a|matches!(a.order,Order::Macro(Job::Research(Upgrade::Storm),_))){
                    let storm=route(w,Job::Research(Upgrade::Storm));
                    if storm.next==Some(Job::Research(Upgrade::Storm)){p.next=storm.next;}
                }
            }
        }
        let mut remaining=budget;
        // Protect the one selected reachable technology step in the forecast,
        // before planning ordinary production; L2 is still the sole spender.
        if let Some(j)=p.next{if matches!(j,Job::Build(_)|Job::Research(_)){
            if let Some(c)=w.rules.get(&j){remaining.minerals=remaining.minerals.saturating_sub(c.minerals);remaining.gas=remaining.gas.saturating_sub(c.gas);}
        }}
        let mut additions=BTreeMap::<Kind,u32>::new();
        if let Some(j)=p.next{if let Job::Train(k)|Job::Warp(k)=j{
            if let Some(c)=w.rules.get(&j){if c.fits(remaining){
                additions.insert(k,1);remaining.minerals-=c.minerals;remaining.gas-=c.gas;remaining.supply-=c.supply;p.planned_supply+=c.supply;
            }}
        }}
        for _ in 0..8{
            let score=|c:&Candidate|{
                let have=roster(w,c.k)+additions.get(&c.k).copied().unwrap_or(0);
                let aa_added:u32=additions.iter().filter(|(k,_)|air_capable(&w.combat,**k)).map(|(_,n)|*n).sum();
                let urgent_air=air_needed&&p.air_ready+aa_added<(p.mix.air_weight/200).max(2);
                let anticipatory=anticipate_air&&p.air_ready+aa_added<2;
                let coverage=if urgent_air&&air_capable(&w.combat,c.k){10.0}else if anticipatory&&air_capable(&w.combat,c.k){4.0}else{0.0};
                let front=if ground_needed&&ground_capable(&w.combat,c.k){4.0}else{0.0};
                let concession=(if Some(c.k)==p.specialist{2.0}else{0.0})+(if self.prior_wave.contains(&c.k){0.75}else{0.0});
                let scarcity=if projected_g<projected_m/3{1.8}else if projected_g>projected_m{0.55}else{1.0};
                let price=(c.cost.minerals as f32+c.cost.gas as f32*scarcity)/140.0;
                let time=w.combat.duration.get(&c.job).map_or(0.55,|v|(*v as f32/500.0).min(4.0));
                let busy=if c.idle==0{0.4}else{0.0};
                (c.value+coverage+front+concession)/(1.0+price+have as f32*0.15+time+busy)
            };
            let within_capacity=|c:&Candidate|{
                // A forecast queue may span several native orders, but it is
                // limited across kinds sharing one observed producer class.
                let used:u32=candidates.iter().filter(|v|v.producer_group==c.producer_group)
                    .map(|v|additions.get(&v.k).copied().unwrap_or(0)).sum();
                c.producer_group.is_some()&&used<c.producers.saturating_mul(2).saturating_add(c.idle).clamp(1,8)
            };
            let choice=candidates.iter().filter(|c|c.route.next==Some(c.job)&&c.cost.fits(remaining)&&within_capacity(c)&&
                additions.get(&c.k).copied().unwrap_or(0)<4&&match c.k{
                    Kind::Sentry=>roster(w,c.k)+additions.get(&c.k).copied().unwrap_or(0)<3,
                    Kind::Oracle|Kind::Mothership=>roster(w,c.k)+additions.get(&c.k).copied().unwrap_or(0)<1,
                    Kind::DarkTemplar=>roster(w,c.k)+additions.get(&c.k).copied().unwrap_or(0)<2,
                    _=>true
                })
                .max_by(|l,r|score(l).total_cmp(&score(r)).then_with(||r.k.cmp(&l.k)));
            let Some(c)=choice else{break;};
            *additions.entry(c.k).or_default()+=1;
            remaining.minerals-=c.cost.minerals;remaining.gas-=c.cost.gas;remaining.supply-=c.cost.supply;p.planned_supply+=c.cost.supply;
        }
        for (k,n) in additions{p.targets.insert(k,roster(w,k).saturating_add(n));}
        self.prior_wave=p.targets.keys().copied().collect();
        p
    }
}
