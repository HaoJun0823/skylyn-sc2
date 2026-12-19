//! RC8 L0 evidence ledger and L1 bounded scouting/strategic preferences.
//! Historical structure identities stay private; outputs are site classes,
//! weighted evidence and coordinates, never target tags or hidden queues.
use crate::match_ai::*;
use crate::match_geography::Geography;
use crate::match_campaign::Control;
use std::collections::BTreeMap;
#[derive(Clone,Copy,Debug,Default)]
pub struct SiteSurvey{
    pub site:Pos,pub complete:bool,pub mineral_patches:u32,pub minerals:u64,pub geysers:u32,
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum StructureRole{#[default] Other,Base,Gateway,Robotics,Air,Templar,Cloak,Tech,Defense}
pub fn role(kind:Option<Kind>)->StructureRole{
    use Kind::*;
    match kind{
        Some(Nexus)=>StructureRole::Base,Some(Gateway|WarpGate)=>StructureRole::Gateway,
        Some(RoboticsFacility)=>StructureRole::Robotics,Some(Stargate)=>StructureRole::Air,
        Some(TemplarArchive|TwilightCouncil)=>StructureRole::Templar,Some(DarkShrine)=>StructureRole::Cloak,
        Some(RoboticsBay|FleetBeacon|CyberneticsCore|Forge)=>StructureRole::Tech,
        Some(PhotonCannon|ShieldBattery)=>StructureRole::Defense,_=>StructureRole::Other
    }
}
fn production(r:StructureRole)->bool{matches!(r,StructureRole::Gateway|StructureRole::Robotics|StructureRole::Air)}
fn tech(r:StructureRole)->bool{matches!(r,StructureRole::Templar|StructureRole::Cloak|StructureRole::Tech)}
#[derive(Clone,Copy,Debug)]
struct Contact{pos:Pos,kind:Option<Kind>,ready:Option<bool>,frame:u64}
#[derive(Clone,Copy,Debug)]
pub struct TargetSite{
    pub pos:Pos,pub kind:Option<Kind>,pub role:StructureRole,pub current:bool,pub age:u64,pub weight:u32,
}
#[derive(Clone,Copy,Debug,Default)]
pub struct IntelSummary{
    pub bases_current:u32,pub bases_stale:u32,pub base_credit:u32,
    pub production_current:u32,pub production_stale:u32,pub tech_current:u32,pub tech_stale:u32,
    pub air_signal:u32,pub robotics_signal:u32,pub gateway_signal:u32,pub templar_signal:u32,pub cloak_signal:u32,
    pub surveyed:u32,pub surveyed_complete:u32,
}
#[derive(Clone,Copy,Debug,Default)]
pub struct SiteValue{pub score:i32,pub route:Option<u32>,pub survey_age:Option<u64>,pub survey_complete:bool,pub minerals:Option<u64>}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum ScoutReason{#[default] None,OwnExpansion,EnemyStart,RefreshBase,RefreshProduction,EnemyExpansion,Sweep}
#[derive(Clone,Copy,Debug,Default)]
pub struct ScoutAdvice{pub point:Option<Pos>,pub reason:ScoutReason,pub air_required:bool}
#[derive(Clone,Debug,Default)]
pub struct IntelPlan{pub summary:IntelSummary,pub expansion:SiteValue,pub scout:ScoutAdvice,pub target_role:StructureRole,pub secondary:Option<(Pos,u32)>,
    pub target_current:bool,pub enemy_growth:bool,pub approach:crate::match_geography::Approach,pub defensive_terrain:bool}
#[derive(Default)]
pub struct IntelBook{last:Option<u64>,enabled:bool,contacts:BTreeMap<Tag,Contact>,surveys:BTreeMap<(u32,u32),(SiteSurvey,u64)>}
fn key(p:Pos)->(u32,u32){(p.x.to_bits(),p.y.to_bits())}
fn ttl(r:StructureRole)->u64{if r==StructureRole::Base{6720}else if production(r)||tech(r){3584}else{2240}}
fn weight(w:&World,c:Contact)->u32{
    let life=ttl(role(c.kind));let age=w.frame.saturating_sub(c.frame);
    let decay=if age==0{100}else if age<life{(70*(life-age)/life).max(1) as u32}else{0};
    // A visible unfinished building indicates investment direction only.
    decay*(match c.ready{Some(true)=>100,Some(false)=>50,None=>65})/100
}
impl IntelBook{
    pub fn observe(&mut self,w:&World)->IntelSummary{
        if self.last.map_or(false,|f|w.frame<f){self.contacts.clear();self.surveys.clear();self.enabled=false;}
        self.last=Some(w.frame);
        for (&t,e) in &w.enemies{
            if e.structure{
                self.enabled|=role(e.detail.kind)!=StructureRole::Other;
                self.contacts.insert(t,Contact{pos:e.pos,kind:e.detail.kind,ready:e.detail.ready,frame:w.frame});
            }else{self.contacts.remove(&t);}
        }
        self.contacts.retain(|t,c|w.enemies.get(t).map_or(false,|e|e.structure)||
            w.frame.saturating_sub(c.frame)<ttl(role(c.kind))&&
            !w.visible_points.iter().any(|p|p.dist(c.pos)<0.2));
        // Memory is bounded; maps with massive structure counts release the
        // oldest identities first. Current counts are built from observed data.
        if self.contacts.len()>512{
            let mut old:Vec<_>=self.contacts.iter().filter(|(t,_)|!w.enemies.contains_key(*t)).map(|(&t,c)|(c.frame,t)).collect();
            old.sort_unstable();for (_,t) in old.into_iter().take(self.contacts.len()-512){self.contacts.remove(&t);}
        }
        for &s in &w.site_surveys{
            if !s.site.valid(){continue;}
            // A partial sample is only a positive lower bound. A newer
            // partial survey must not overwrite a recent full survey with zero.
            if s.complete||s.mineral_patches>0||s.geysers>0{
                self.enabled=true;
                let k=key(s.site);
                let keep=self.surveys.get(&k).map_or(false,|(old,f)|old.complete&&!s.complete&&w.frame.saturating_sub(*f)<1344);
                if !keep{self.surveys.insert(k,(s,w.frame));}
            }
        }
        self.surveys.retain(|_,(_,f)|w.frame.saturating_sub(*f)<6720);
        self.summary(w)
    }
    pub fn enabled(&self)->bool{self.enabled}
    pub fn positions(&self)->impl Iterator<Item=Pos>+'_ {self.contacts.values().map(|c|c.pos)}
    pub fn targets(&self,w:&World)->Vec<TargetSite>{
        self.contacts.values().map(|c|TargetSite{pos:c.pos,kind:c.kind,role:role(c.kind),
            current:c.frame==w.frame,age:w.frame.saturating_sub(c.frame),weight:weight(w,*c)}).collect()
    }
    fn summary(&self,w:&World)->IntelSummary{
        let mut s=IntelSummary::default();
        let mut base_sites:BTreeMap<(u32,u32),(bool,u32)>=BTreeMap::new();
        for c in self.contacts.values(){
            let r=role(c.kind);let current=c.frame==w.frame;let v=weight(w,*c);
            if r==StructureRole::Base{
                // Distinct resource sites, not duplicate base identities.
                let site=w.expansion_points.iter().copied().filter(|p|p.dist(c.pos)<8.0)
                    .min_by(|a,b|a.dist(c.pos).total_cmp(&b.dist(c.pos))).unwrap_or(c.pos);
                let entry=base_sites.entry(key(site)).or_default();
                if current&&!entry.0{*entry=(true,v);}else if current==entry.0{entry.1=entry.1.max(v);}
            }
            if production(r){if current{s.production_current+=1;}else{s.production_stale+=1;}}
            if tech(r){if current{s.tech_current+=1;}else{s.tech_stale+=1;}}
            match r{
                StructureRole::Air=>s.air_signal+=v,StructureRole::Robotics=>s.robotics_signal+=v,
                StructureRole::Gateway=>s.gateway_signal+=v,StructureRole::Templar=>s.templar_signal+=v,
                StructureRole::Cloak=>s.cloak_signal+=v,
                StructureRole::Tech=>match c.kind{Some(Kind::FleetBeacon)=>s.air_signal+=v/2,Some(Kind::RoboticsBay)=>s.robotics_signal+=v/2,_=>{}},_=>{}
            }
        }
        for (current,v) in base_sites.values(){if *current{s.bases_current+=1;}else{s.bases_stale+=1;}s.base_credit+=*v;}
        s.surveyed=self.surveys.len() as u32;
        s.surveyed_complete=self.surveys.values().filter(|(v,_)|v.complete).count() as u32;
        s
    }
    pub fn site_value(&self,w:&World,geo:&Geography,p:Pos)->Option<SiteValue>{
        let route=match geo.access(p){Some(None)=>return None,Some(Some(c))=>Some(c),None=>None};
        if w.own.values().any(|a|a.kind==Kind::Nexus&&a.pos.dist(p)<11.0)||
            w.enemies.values().any(|e|e.pos.dist(p)<15.0)||
            self.contacts.values().any(|e|e.pos.dist(p)<10.0){return None;}
        let mut value=SiteValue{route,..SiteValue::default()};
        let near=w.own.values().filter(|u|u.ready&&u.kind==Kind::Nexus).map(|u|u.pos.dist(p)).fold(w.home.dist(p),f32::min);
        // Travel cost, resource evidence, and defensive geography are
        // distinct bounded factors. Unknown sites remain reasonable candidates.
        let mut score=-(route.map_or(near,|c|c as f32/10.0)*1.4) as i32;
        if let Some((s,f))=self.surveys.get(&key(p)){
            let age=w.frame.saturating_sub(*f);
            value.survey_age=Some(age);value.survey_complete=s.complete;value.minerals=Some(s.minerals);
            if s.complete&&s.mineral_patches==0&&age<1344{return None;}
            let certainty=(1.0-age as f32/6720.0).max(0.0);
            score+=((s.minerals.min(16000) as f32/550.0+s.geysers.min(3) as f32*5.0)*certainty) as i32;
            if s.complete&&s.mineral_patches<=2{score-=18;}
        }
        if let Some(h)=w.terrain.relative_height(p,w.home){score+=(h as i32/4).clamp(-8,8);}
        if let Some(c)=w.terrain.clearance_at(p){score+=c.min(5) as i32;}
        // Recorded enemy site proximity is a risk preference, not a claim
        // about hidden defenders or their army location.
        for c in self.contacts.values().filter(|c|role(c.kind)==StructureRole::Base&&c.pos.dist(p)<35.0){
            score-=((35.0-c.pos.dist(p))*weight(w,*c) as f32/100.0) as i32;
        }
        value.score=score;Some(value)
    }
    pub fn expansion(&self,w:&World,geo:&Geography,cooldowns:&[(Pos,u64)],previous:Option<Pos>)->Option<(Pos,SiteValue)>{
        self.expansion_control(w,geo,cooldowns,previous,&Control::default())
    }
    pub fn expansion_control(&self,w:&World,geo:&Geography,cooldowns:&[(Pos,u64)],previous:Option<Pos>,control:&Control)->Option<(Pos,SiteValue)>{
        let mut candidates:Vec<_>=w.expansion_points.iter().copied().filter(|p|!cooldowns.iter().any(|(q,t)|w.frame<*t&&q.dist(*p)<4.0))
            .filter_map(|p|self.site_value(w,geo,p).map(|mut v|{
                v.score-=control.risk(p,false).min(80) as i32;v.score+=(control.at(p).support/2).min(8) as i32;(p,v)
            })).collect();
        candidates.sort_by(|(a,x),(b,y)|y.score.cmp(&x.score).then_with(||a.dist(w.home).total_cmp(&b.dist(w.home))));
        let best=candidates.first().copied()?;
        if let Some(p)=previous{if let Some(held)=candidates.iter().copied().find(|(q,_)|q.dist(p)<1.0){
            if held.1.score+8>=best.1.score{return Some(held);}
        }}
        Some(best)
    }
    pub fn objective(&self,w:&World,geo:&Geography,previous:Option<Pos>,current:bool)->Option<TargetSite>{
        self.objective_control(w,geo,previous,current,&Control::default(),|_|true)
    }
    pub fn objective_control(&self,w:&World,geo:&Geography,previous:Option<Pos>,current:bool,control:&Control,available:impl Fn(Pos)->bool)->Option<TargetSite>{
        let air=w.own.values().filter(|a|a.ready&&a.kind.fighter()&&a.detail.flying).count();
        let air_majority=air*2>w.ready_army() as usize;
        let score=|c:TargetSite|objective_score(w,geo,c,previous)-control.risk(c.pos,air_majority).min(100) as f32*0.25+(control.at(c.pos).support/3).min(6) as f32;
        self.targets(w).into_iter().filter(|c|c.current==current&&!w.near_base(c.pos,18.0)&&available(c.pos))
            .max_by(|a,b|score(*a).total_cmp(&score(*b)))
    }
    pub fn scout(&self,w:&World,geo:&Geography,visit:impl Fn(Pos)->Option<u64>,expansion:Option<Pos>,start:Option<Pos>,
        fallback:Option<Pos>)->ScoutAdvice{
        self.scout_filtered(w,geo,visit,expansion,start,fallback,|_|true)
    }
    pub fn scout_filtered(&self,w:&World,geo:&Geography,visit:impl Fn(Pos)->Option<u64>,expansion:Option<Pos>,start:Option<Pos>,
        fallback:Option<Pos>,available:impl Fn(Pos)->bool)->ScoutAdvice{
        let air=|p:Pos|matches!(geo.access(p),Some(None))||
            w.enemies.values().filter(|e|e.detail.armed&&e.pos.dist(p)<14.0).count()>=2;
        let result=|p:Pos,r:ScoutReason|ScoutAdvice{point:Some(p),reason:r,air_required:air(p)||matches!(r,ScoutReason::RefreshProduction|ScoutReason::RefreshBase)};
        if let Some(p)=expansion.filter(|q|!w.visible_point(*q)&&available(*q)){return result(p,ScoutReason::OwnExpansion);}
        if let Some(p)=start.filter(|p|available(*p)){return result(p,ScoutReason::EnemyStart);}
        // Revisit a stale observed building rather than infer its unseen queue.
        if let Some(c)=self.targets(w).into_iter().filter(|c|!c.current&&c.age>=672&&available(c.pos)&&!w.visible_point(c.pos)&&!w.near_base(c.pos,13.0)&&
            (c.role==StructureRole::Base||production(c.role)||tech(c.role)))
            .max_by_key(|c|c.age.min(3584)+(if c.role==StructureRole::Base{400}else{200})){
            return result(c.pos,if c.role==StructureRole::Base{ScoutReason::RefreshBase}else{ScoutReason::RefreshProduction});
        }
        let enemy_bases:Vec<_>=self.targets(w).into_iter().filter(|c|c.role==StructureRole::Base).collect();
        if !enemy_bases.is_empty(){
            if let Some(p)=w.expansion_points.iter().copied().filter(|p|available(*p)&&!w.visible_point(*p)&&!w.near_base(*p,12.0)&&
                enemy_bases.iter().any(|b|b.pos.dist(*p)<42.0&&b.pos.dist(*p)>10.0)&&visit(*p).map_or(true,|f|w.frame.saturating_sub(f)>896))
                .min_by(|a,b|visit(*a).unwrap_or(0).cmp(&visit(*b).unwrap_or(0)).then_with(||a.dist(w.home).total_cmp(&b.dist(w.home)))){
                return result(p,ScoutReason::EnemyExpansion);
            }
        }
        fallback.filter(|p|available(*p)).map_or(ScoutAdvice::default(),|p|result(p,ScoutReason::Sweep))
    }
}
fn objective_score(w:&World,geo:&Geography,c:TargetSite,previous:Option<Pos>)->f32{
    let value=match c.role{StructureRole::Base=>40.0,StructureRole::Air|StructureRole::Robotics=>29.0,
        StructureRole::Gateway|StructureRole::Cloak|StructureRole::Templar=>24.0,StructureRole::Tech=>19.0,StructureRole::Defense=>4.0,_=>10.0};
    let threats=w.enemies.values().filter(|e|e.detail.armed&&e.pos.dist(c.pos)<16.0).map(|e|if e.structure{3.0}else{1.5}).sum::<f32>();
    let distance=match geo.access(c.pos){Some(Some(v))=>v as f32/10.0,Some(None)=>w.home.dist(c.pos)+100.0,None=>w.home.dist(c.pos)};
    let elevation=w.terrain.relative_height(c.pos,w.home).map_or(0.0,|v|(v as f32/6.0).clamp(0.0,6.0));
    let continuity=if previous.map_or(false,|p|p.dist(c.pos)<3.0){5.0}else{0.0};
    value*(if c.current{1.0}else{(c.weight as f32/100.0).max(0.2)})-threats*2.0-distance*0.20-elevation*1.8+continuity
}
/// A production building is a capability hint, not a counted combat unit.
/// It contributes capped utility only, never nominal damage/current coverage.
pub fn investment_bias(w:&World,k:Kind,s:IntelSummary)->f32{
    use Kind::*;
    let air=(s.air_signal as f32/100.0).min(3.0);
    let robo=(s.robotics_signal as f32/100.0).min(3.0);
    let gateway=(s.gateway_signal as f32/100.0).min(4.0);
    let templar=(s.templar_signal as f32/100.0).min(2.0);
    let air_weapon=crate::match_composition::weapon_value(&w.combat,k,crate::match_composition::Signature{kind:None,air:true,attributes:0}).unwrap_or(0.0)>0.0;
    let a=if air_weapon{air*2.6}else{0.0};
    let r=if matches!(k,Immortal|Stalker|VoidRay){robo*1.6}else{0.0};
    let g=if matches!(k,Colossus|Disruptor|HighTemplar|Sentry){gateway*0.9}else{0.0};
    let t=if matches!(k,Stalker|Phoenix|Tempest){templar*1.0}else{0.0};
    (a+r+g+t).min(10.0)
}
