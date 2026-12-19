//! RC7: current local evidence (L0), bounded proposal claims (L2), and
//! observed roster discontinuities (L0). None of these models invoke the host.
use crate::match_ai::*;
use crate::match_composition::{self,Signature,Domain};
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,Default)]
pub struct LocalFacts {
    pub contacts:u32,pub direct:u32,pub allies:u32,pub firing:u32,
    pub pressure:f32,pub fragile:bool,
}
fn finite_range(r:f32)->f32{if r.is_finite(){r.clamp(0.0,18.0)}else{0.0}}
fn enemy_range(w:&World,a:&Own,e:&Enemy)->Option<f32>{
    if !e.detail.armed{return None;}
    // A known mismatch is not a threat in this domain. Unknown data is not
    // proof of immunity; nearby unidentified weapons get a small risk floor.
    let range=if a.kind==Kind::Colossus{finite_range(e.detail.air_range).max(finite_range(e.detail.ground_range))}
        else{finite_range(if a.detail.flying{e.detail.air_range}else{e.detail.ground_range})};
    let sig=Signature{kind:Some(a.kind),air:a.detail.flying,
        attributes:w.combat.units.get(&a.kind).map_or(0,|f|f.attributes)};
    if range>0.0{return Some(range);}
    if e.detail.kind.and_then(|k|match_composition::weapon_value(&w.combat,k,sig))==Some(0.0) {return None;}
    if finite_range(if a.detail.flying{e.detail.ground_range}else{e.detail.air_range})>0.0{return None;}
    Some(2.0)
}
pub fn exposure(w:&World,a:&Own,p:Pos)->f32{
    w.enemies.values().filter_map(|e|enemy_range(w,a,e).map(|r|{
        let overlap=(r+1.5-e.pos.dist(p)).max(0.0);
        // A geometry-based risk index, not predicted damage.
        overlap*(if e.structure{1.3}else{1.0})
    })).sum()
}
pub fn local(w:&World,tag:Tag,a:&Own)->LocalFacts{
    let mut f=LocalFacts::default();
    if w.enemies.is_empty(){return f;}
    f.contacts=w.enemies.values().filter(|e|e.pos.dist(a.pos)<12.0&&enemy_range(w,a,e).is_some()).count() as u32;
    f.direct=a.detail.threats.iter().filter(|t|w.enemies.contains_key(t)).count() as u32;
    f.allies=w.own.iter().filter(|(&t,u)|t!=tag&&u.ready&&u.kind.fighter()&&u.pos.dist(a.pos)<8.0).count() as u32;
    f.firing=a.detail.in_range.iter().filter(|t|a.attackable.contains(t)&&w.enemies.contains_key(t)).count() as u32;
    f.pressure=exposure(w,a,a.pos);
    f.fragile=a.shield_fraction.map_or(false,|v|v<0.25)&&a.detail.health.map_or(false,|v|v<0.75);
    f
}
/// L0 nominal single-attack effect. Ignores armor, buffs, missiles, ability
/// damage and interceptor readiness. Conditional actors yield no estimate.
pub fn shot_value(w:&World,a:&Own,e:&Enemy)->Option<u32>{
    if matches!(a.kind,Kind::Oracle|Kind::Carrier|Kind::Mothership|Kind::HighTemplar|Kind::Disruptor){return None;}
    let sig=Signature::enemy(e);
    let f=w.combat.units.get(&a.kind)?;
    let valid=f.weapons.iter().filter(|v|v.cooldown.is_finite()&&v.cooldown>0.0&&v.attacks>0&&v.range.is_finite()&&v.range>=0.0);
    valid.filter(|v|v.domain==Domain::Any||sig.kind==Some(Kind::Colossus)||(v.domain==Domain::Air)==sig.air)
        .map(|v|{let bonus=v.bonuses.iter().filter(|(mask,_)|sig.attributes&*mask!=0).map(|(_,n)|*n).max().unwrap_or(0);
            v.damage.saturating_add(bonus).saturating_mul(v.attacks).min(400)})
        .max().filter(|v|*v>0)
}
#[derive(Default)]
pub struct FireBook {by_actor:BTreeMap<Tag,(Tag,u32)>,totals:BTreeMap<Tag,(u32,u32)>}
impl FireBook {
    pub fn observed(w:&World)->Self{
        let mut b=Self::default();
        for (&tag,a) in &w.own {
            if let Order::Attack(Target::Unit(t))=a.order {b.note(w,tag,a,t);}
        }
        b
    }
    pub fn forget(&mut self,actor:Tag){
        if let Some((t,v))=self.by_actor.remove(&actor){
            if let Some(n)=self.totals.get_mut(&t){n.0=n.0.saturating_sub(1);n.1=n.1.saturating_sub(v);}
        }
    }
    pub fn note(&mut self,w:&World,actor:Tag,a:&Own,t:Tag){
        // Only a current, ready, in-range, attackable conventional shot.
        self.forget(actor);
        if !a.ready||!(a.kind.fighter()||a.kind==Kind::PhotonCannon)||!a.detail.weapon_ready||
            !a.detail.cooldown_left.map_or(false,|v|v.is_finite()&&v>=0.0&&v<=f32::EPSILON)||
            !a.attackable.contains(&t)||!a.detail.in_range.contains(&t){return;}
        let Some(e)=w.enemies.get(&t)else{return;};
        let Some(v)=shot_value(w,a,e)else{return;};
        // Deliberately discount optimistic raw damage; not a hit claim.
        let value=(v*3/4).max(1);
        self.by_actor.insert(actor,(t,value));
        let n=self.totals.entry(t).or_default();n.0+=1;n.1=n.1.saturating_add(value);
    }
    pub fn coverage(&self,actor:Tag,t:Tag)->(u32,u32){
        let (n,v)=self.totals.get(&t).copied().unwrap_or_default();
        match self.by_actor.get(&actor).copied(){
            Some((target,own)) if target==t=>(n.saturating_sub(1),v.saturating_sub(own)),
            _=>(n,v)
        }
    }
    pub fn saturated(&self,actor:Tag,t:Tag,e:&Enemy)->bool{
        let (n,v)=self.coverage(actor,t);
        e.detail.hits.map_or(false,|hp|hp>0&&n>0&&v>=hp)
    }
    pub fn score(&self,actor:Tag,t:Tag,e:&Enemy)->f32{
        let (n,_)=self.coverage(actor,t);
        if self.saturated(actor,t,e){12.0}else if n>0{-1.5}else{0.0}
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
enum Scope { Area(Pos,f32), Unit(Tag) }
#[derive(Clone,Copy,Debug)]
struct Claim {skill:Skill,scope:Scope,until:u64}
#[derive(Default)]
pub struct SpellBook {claims:Vec<Claim>}
fn scope(skill:Skill,t:Target,origin:Pos)->Option<(Scope,u64)>{
    use Skill::*;
    match (skill,t){
        (Storm|Nova,Target::Point(p))=>Some((Scope::Area(p,3.0),64)),
        (ForceField|TimeWarp|StasisWard|Revelation,Target::Point(p))=>Some((Scope::Area(p,3.0),64)),
        (GuardianShield,Target::None)=>Some((Scope::Area(origin,4.5),96)),
        (Chrono|BatteryRecharge|BatteryOvercharge|Feedback|GravitonBeam,Target::Unit(t))=>Some((Scope::Unit(t),64)),
        _=>None
    }
}
impl SpellBook {
    pub fn expire(&mut self,frame:u64){self.claims.retain(|c|c.until>frame);}
    pub fn conflicts(&self,s:Skill,t:Target,origin:Pos)->bool{
        let Some((next,_))=scope(s,t,origin)else{return false;};
        self.claims.iter().any(|c|{
            let same=c.skill==s||matches!((c.skill,s),(Skill::Storm,Skill::Nova)|(Skill::Nova,Skill::Storm));
            same&&match (c.scope,next){
                (Scope::Area(a,x),Scope::Area(b,y))=>a.dist(b)<x+y,
                (Scope::Unit(a),Scope::Unit(b))=>a==b,_=>false
            }
        })
    }
    /// Called ONLY for an SDK-returned proposal; this is temporary exclusion,
    /// not an assertion that the spell activated, hit or lasted this long.
    pub fn note(&mut self,s:Skill,t:Target,origin:Pos,frame:u64){
        if let Some((scope,ttl))=scope(s,t,origin){self.claims.push(Claim{skill:s,scope,until:frame.saturating_add(ttl)});}
    }
}
#[derive(Clone,Copy,Debug,Default)]
pub struct RosterDelta {
    pub missing:u32,pub missing_weight:u32,pub workers:u32,pub bases:u32,pub ambiguous:u32,
}
#[derive(Clone,Copy)]
struct Missing {kind:Kind,frame:u64}
#[derive(Default)]
pub struct RosterTracker {
    last:Option<u64>,previous:BTreeMap<Tag,Kind>,missing:BTreeMap<Tag,Missing>,
}
fn roster(w:&World)->BTreeMap<Tag,Kind>{
    let mut r=BTreeMap::new();
    for (&tag,a) in &w.own{
        if a.ready&&(a.kind.army()||matches!(a.kind,Kind::Probe|Kind::Nexus))&&!a.kind.temporary(){r.insert(tag,a.kind);}
        for (&t,&k) in &a.detail.cargo{if k.army()&&!k.temporary(){r.insert(t,k);}}
    }
    r
}
impl RosterTracker {
    pub fn observe(&mut self,w:&World)->RosterDelta{
        let now=roster(w);
        if self.last.map_or(true,|f|w.frame<f||w.frame.saturating_sub(f)>64){
            self.previous=now;self.last=Some(w.frame);self.missing.clear();return RosterDelta::default();
        }
        if self.last!=Some(w.frame){
            for (&t,&k) in &self.previous{if !now.contains_key(&t){self.missing.insert(t,Missing{kind:k,frame:w.frame});}}
            self.previous=now.clone();self.last=Some(w.frame);
        }
        self.missing.retain(|t,m|!now.contains_key(t)&&w.frame.saturating_sub(m.frame)<448);
        let mut d=RosterDelta::default();
        for m in self.missing.values(){
            match m.kind{
                Kind::Probe=>d.workers+=1,Kind::Nexus=>d.bases+=1,
                // Templar disappearance may indicate Archon conversion.
                Kind::HighTemplar|Kind::DarkTemplar=>d.ambiguous+=1,
                k if k.army()=>{d.missing+=1;d.missing_weight+=k.force_weight();},_=>{}
            }
        }
        d
    }
}
#[derive(Clone,Copy,Debug,Default)]
pub struct TacticalStats {
    pub assessed:u32,pub threatened:u32,pub retreating:u32,pub recovering:u32,
    pub shot_calls:u32,pub maneuver_calls:u32,pub skill_calls:u32,pub focus_redirects:u32,pub skill_conflicts:u32,
}
