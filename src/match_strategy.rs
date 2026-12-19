//! L0 knowledge and L1 strategic policy for standard matches.
//! Historical contacts are estimates, never current enemy tags or executable targets.
use crate::match_ai::*;
use crate::match_economy::{self,TechFocus,IncomeTracker};
use crate::match_composition::{self,CompositionMemory,PortfolioDirector};
use crate::match_intel::{IntelBook,ScoutAdvice,ScoutReason,StructureRole};
use crate::match_geography::{Geography,RouteStatus};
use crate::match_campaign::{Control,MissionBook,SpendPosture};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug)]
pub struct RememberedContact { pub pos:Pos,pub frame:u64,pub structure:bool }
#[derive(Default)]
pub struct Knowledge {
    frame:Option<u64>, contacts:BTreeMap<Tag,RememberedContact>, visits:BTreeMap<(u32,u32),u64>,
}
fn point_key(p:Pos)->(u32,u32){(p.x.to_bits(),p.y.to_bits())}
impl Knowledge {
    pub fn observe(&mut self,w:&World){
        if self.frame.map_or(false,|f|w.frame<=f){return;}self.frame=Some(w.frame);
        for (&tag,e) in &w.enemies{self.contacts.insert(tag,RememberedContact{pos:e.pos,frame:w.frame,structure:e.structure});}
        // A visible, empty strategic point invalidates nearby stale buildings.
        // No claim about locations not covered by the observation.
        self.contacts.retain(|tag,c|w.enemies.contains_key(tag) ||
            (w.frame.saturating_sub(c.frame)<=(if c.structure{13440}else{1344}) &&
                !(c.structure&&w.visible_points.iter().any(|p|p.dist(c.pos)<0.1))));
        let visible:BTreeSet<_>=w.visible_points.iter().copied().map(point_key).collect();
        for &p in w.scout_points.iter().chain(&w.start_points).chain(&w.expansion_points).chain(&w.search_points) {
            let key=point_key(p);if visible.contains(&key){self.visits.insert(key,w.frame);}
        }
    }
    pub fn last_visit(&self,p:Pos)->Option<u64>{self.visits.get(&point_key(p)).copied()}
    pub fn structures(&self)->impl Iterator<Item=RememberedContact>+'_ {self.contacts.values().copied().filter(|x|x.structure)}
}
#[derive(Default)]
pub struct Director {
    pub knowledge:Knowledge, intel_book:IntelBook,geo:Geography,missions:MissionBook,main_hint:BTreeSet<Tag>,previous_expansion:Option<Pos>,previous:Phase, recover_until:u64,
    attack_goal:Option<Pos>, raid_goal:Option<Pos>,
    expansion_wait:Option<(Pos,u64,u64)>, expansion_cooldowns:Vec<(Pos,u64)>, calm_until:u64, defense_anchor:Option<Pos>,
    income:IncomeTracker, mix_memory:CompositionMemory,portfolio:PortfolioDirector,roster:crate::match_tactics::RosterTracker,growth_target:u32, growth_save_window:Option<(Pos,u64)>, gas_quota:Option<u32>, gas_review:u64,
    focus:TechFocus, focus_until:u64, cloak_until:u64, investment_window:Option<(Job,u64)>,
    dry_since:BTreeMap<Tag,u64>, recent_air:u32, air_until:u64, attack_peak:u32,
    attack_evidence:ObjectiveEvidence, search_progress:Option<(Pos,f32,u64)>, search_cooldowns:Vec<(Pos,u64)>,
}
fn request(w:&World,p:&mut Plan,job:Job,desired:u32,save:bool){
    if desired==0||!w.ready_for(job){return;}
    if let Some(old)=p.demands.iter_mut().find(|d|d.job==job){old.desired=old.desired.max(desired);}
    else{p.demands.push(Demand{job,desired});}
    if save{p.save.insert(job);}
}
fn build(w:&World,p:&mut Plan,k:Kind,n:u32,save:bool){request(w,p,Job::Build(k),n,save)}
fn train(w:&World,p:&mut Plan,k:Kind,n:u32){
    // The target is shared across conventional train and warp production.
    if w.upgrades.contains(&Upgrade::WarpGate) && matches!(k,Kind::Zealot|Kind::Stalker|Kind::Adept|Kind::Sentry|Kind::HighTemplar|Kind::DarkTemplar){
        request(w,p,Job::Warp(k),n,false);
    }
    request(w,p,Job::Train(k),n,false);
}
fn research(w:&World,p:&mut Plan,u:Upgrade,save:bool){request(w,p,Job::Research(u),1,save)}
fn research_series(w:&World,p:&mut Plan,series:&[Upgrade],save:bool){
    if let Some(&u)=series.iter().find(|u|!w.upgrades.contains(u)){research(w,p,u,save);}
}
fn threat_score(w:&World,at:Pos)->u32 {
    w.enemies.values().filter(|e|e.pos.dist(at)<22.0)
        .map(|e|if e.detail.armed {if e.structure{3}else{2}}else if e.worker{1}else{0}).sum()
}
fn map_objective(e:ObjectiveEvidence)->bool{matches!(e,ObjectiveEvidence::MapStart|ObjectiveEvidence::MapExpansion|ObjectiveEvidence::MapSweep)}
fn expansion(w:&World,knowledge:&Knowledge,cooldowns:&[(Pos,u64)])->Option<Pos>{
    w.expansion_points.iter().copied().filter(|x| !w.own.values().any(|u|u.kind==Kind::Nexus&&u.pos.dist(*x)<11.0)
        && !w.enemies.values().any(|e|e.pos.dist(*x)<15.0)
        && !knowledge.structures().any(|e|e.pos.dist(*x)<10.0)
        && !cooldowns.iter().any(|(p,until)|w.frame<*until&&p.dist(*x)<4.0))
        .min_by(|a,b|a.dist(w.home).total_cmp(&b.dist(w.home)))
}
impl Director {
    // A deferred affordable offer is not evidence of an illegal site. Temporarily
    // explore another candidate instead of fixating on a single expansion.
    pub fn note_expansion(&mut self,frame:u64,site:Pos,deferred:bool){
        if !deferred{self.expansion_wait=None;return;}
        let start=self.expansion_wait.filter(|(p,_,last)|p.dist(site)<4.0&&frame.saturating_sub(*last)<=32).map_or(frame,|(_,start,_)|start);
        if frame.saturating_sub(start)>=672{
            self.expansion_cooldowns.retain(|(p,until)|*until>frame&&p.dist(site)>=4.0);
            self.expansion_cooldowns.push((site,frame.saturating_add(2240)));
            self.expansion_wait=None;
        }else{self.expansion_wait=Some((site,start,frame));}
    }
    pub fn intel_positions(&self)->impl Iterator<Item=Pos>+'_ {self.intel_book.positions()}
    pub fn note_delegation(&mut self,main:BTreeSet<Tag>,scouts:Vec<(Tag,Pos)>){
        self.main_hint=main;self.missions.note_scout_delegation(scouts);
    }
    pub fn decide(&mut self,w:&World)->Plan {
        use Kind::*;
        use Upgrade::{GroundWeapons1,GroundWeapons2,GroundWeapons3,GroundArmor1,GroundArmor2,GroundArmor3,Shields1,Shields2,Shields3,
            AirWeapons1,AirWeapons2,AirWeapons3,AirArmor1,AirArmor2,AirArmor3,Blink,Charge,ThermalLance,Storm,AdeptSpeed,DarkBlink,ObserverSpeed,PrismSpeed,PhoenixRange,VoidRaySpeed,TempestGround};
        self.knowledge.observe(w);
        let intel=self.intel_book.observe(w);
        self.geo.update_bases(w);
        let spatial=w.terrain.known()||self.intel_book.enabled();
        let control=Control::observe(w);
        self.missions.expire(w.frame);
        let income=self.income.observe(w);
        let econ=match_economy::interpret(w,income);
        let profile=match_economy::profile(w);
        let bases=w.bases();let army=w.ready_army();
        let gates=w.count(Gateway)+w.count(Kind::WarpGate);
        let workers=w.count(Probe);
        let visible_air=w.enemies.values().filter(|e|e.detail.flying&&e.detail.armed).count() as u32;
        if visible_air>0{self.recent_air=visible_air;self.air_until=w.frame.saturating_add(672);}
        let air=if w.frame<self.air_until{self.recent_air}else{0};
        let force=w.force_strength();let visible_force=w.visible_force();
        let losses=self.roster.observe(w);
        let combat_recovery=losses.missing>=2&&losses.missing_weight>=8;
        let economy_recovery=losses.workers>=3||losses.bases>0;
        self.dry_since.retain(|t,_|w.dry_bases.contains(t));
        for &tag in &w.dry_bases{self.dry_since.entry(tag).or_insert(w.frame);}
        let dry=self.dry_since.values().filter(|start|w.frame.saturating_sub(**start)>=224).count() as u32;
        let hostile=w.enemies.values().filter(|e|e.detail.armed&&!e.structure).count() as u32;
        let mut danger_sites:Vec<_>=w.own.values().filter(|a|a.kind==Nexus&&a.ready)
            .map(|a|(threat_score(w,a.pos),a.pos)).filter(|(v,_)|*v>0).collect();
        danger_sites.sort_by(|a,b|b.0.cmp(&a.0).then_with(||a.1.dist(w.home).total_cmp(&b.1.dist(w.home))));
        let danger=danger_sites.first().copied();
        let threatened_bases=danger_sites.iter().filter(|(v,_)|*v>=3).count() as u32;
        let threatened=danger.map_or(false,|(v,_)|v>=3);
        // A modest, isolated attack on one expansion does not automatically
        // turn off the entire economy. Require actual spare fighting capacity
        // and more than one productive base. Unknown geography uses legacy.
        let local_case=spatial&&threatened&&threatened_bases==1&&w.ready(Nexus)>=2&&army>=10&&
            !combat_recovery&&!economy_recovery&&danger.map_or(false,|(v,q)|
                v.saturating_add(2)<=army/2&&q.dist(w.home)>16.0&&control.risk(q,false)<80&&control.risk(q,true)<80);
        let immediate=threatened&&!local_case;
        if immediate{self.calm_until=w.frame.saturating_add(224);self.defense_anchor=danger.map(|(_,p)|p);}
        let emergency=immediate||w.frame<self.calm_until;
        let local_threat=local_case&&!emergency;
        let defense_point=danger.map(|(_,p)|p).or(self.defense_anchor).unwrap_or(w.home);
        let mut p=Plan::basic(w.frame,w.home,vec![]);
        p.force=force;p.visible_force=visible_force;p.air_pressure=air;p.dry_confirmed=dry;
        p.econ_facts=econ;p.enemy_profile=profile;p.intel.summary=intel;
        p.campaign.cells=control.len() as u32;p.campaign.local_threat=local_threat;p.campaign.emergency=emergency;
        p.campaign.threatened_bases=threatened_bases;p.campaign.home_ground=control.risk(w.home,false);p.campaign.home_support=u32::from(control.at(w.home).support);
        p.roster_delta=losses;p.combat_recovery=combat_recovery;p.economy_recovery=economy_recovery;
        // Current local risk summaries are separate from the whole-map
        // nominal composition estimate and from historical contacts.
        if !w.enemies.is_empty(){
            for (&tag,a) in w.own.iter().filter(|(_,u)|u.ready&&u.kind.fighter()){
                let f=crate::match_tactics::local(w,tag,a);
                if f.direct>0{
                    p.field_engaged+=1;
                    if f.direct>=3&&f.allies<=1{p.field_isolated+=1;}
                }
            }
        }
        let mix=self.mix_memory.observe(w);
        p.composition=self.portfolio.decide_with_intel(w,econ,mix,emergency||combat_recovery,intel);
        if profile.cloak_seen>0{self.cloak_until=w.frame.saturating_add(896);}
        let cloak_risk=w.frame<self.cloak_until||intel.cloak_signal>=45;
        // The focus is an investment preference, never an authorization or
        // an assertion that unobserved enemies exist. Hold a selected route
        // for a bounded interval rather than rebuilding on each contact.
        let candidate=if air>=4||intel.air_signal>=140&&profile.armored_ground<5 {TechFocus::Air}
            else if profile.light_ground>=6&&profile.light_ground>profile.armored_ground {TechFocus::Templar}
            else if profile.armored_ground>=3||intel.robotics_signal>=100||bases>=2 {TechFocus::Robotics}
            else {TechFocus::General};
        if w.frame>=self.focus_until||self.focus==TechFocus::General||air>=4&&self.focus!=TechFocus::Air{
            if self.focus!=candidate{self.focus=candidate;self.focus_until=w.frame.saturating_add(896);}
        }
        if p.composition.active&&p.composition.specialist.is_some(){self.focus=p.composition.focus;}
        p.economy.focus=self.focus;
        // Mineral scarcity plus a stockpile of gas calls for fewer gas workers.
        // Conversely native stock/income and near-term technology need restore
        // quotas in bounded steps. Forecast never increases actual bank.
        let slots=(bases*6).min(24);
        let need_gas=w.ready(CyberneticsCore)>0||w.count(Assimilator)>0;
        // L1 estimates one near-term reinforcement batch and one selected
        // technology path from the actual catalog (not a spend authorization).
        let estimate=|j:Job|w.rules.get(&j).map_or(0,|cost|cost.gas);
        let specialist=match self.focus{TechFocus::Robotics=>Immortal,TechFocus::Templar=>HighTemplar,TechFocus::Air=>VoidRay,TechFocus::General=>Stalker};
        let facility=match self.focus{TechFocus::Robotics=>RoboticsFacility,TechFocus::Templar=>TwilightCouncil,TechFocus::Air=>Stargate,TechFocus::General=>CyberneticsCore};
        let gas_buffer=(estimate(Job::Train(Stalker)).saturating_mul(bases*2)+
            estimate(Job::Train(specialist)).saturating_mul(bases)+
            if w.count(facility)==0{estimate(Job::Build(facility))}else{0}).clamp(250,750);
        let wave_gas=p.composition.targets.iter().map(|(&k,&target)|{
            let gap=target.saturating_sub(w.count(k).saturating_add(w.queued(k)));
            match_composition::train_job(w,k).map_or(0,|j|estimate(j).saturating_mul(gap))
        }).sum::<u32>();
        let path_gas=p.composition.next.filter(|j|matches!(j,Job::Build(_)|Job::Research(_))).map_or(0,estimate);
        let gas_buffer=if p.composition.active{gas_buffer.max(wave_gas.saturating_add(path_gas)).min(750)}else{gas_buffer};
        p.economy.gas_buffer=gas_buffer;
        let gas_shortfall=gas_buffer.saturating_sub(w.bank.gas);
        let desired_gas=if !need_gas{0}
            else if w.bank.gas>=gas_buffer.saturating_add(250)&&w.bank.minerals<180{(slots/3).max(3).min(slots)}
            else if w.bank.gas>=gas_buffer&&w.bank.minerals<120{(slots/2).max(3).min(slots)}
            else if w.ready(CyberneticsCore)>0&&(w.bank.gas<100||econ.income.map_or(false,|(_,g)|g<gas_shortfall)){slots}
            else if self.focus!=TechFocus::General{(slots*2/3).max(3).min(slots)}
            else{3.min(slots)};
        if self.gas_quota.is_none()||w.frame>=self.gas_review{
            let old=self.gas_quota.unwrap_or(desired_gas);
            self.gas_quota=Some(if desired_gas>old{old.saturating_add(3).min(desired_gas)}else{old.saturating_sub(3).max(desired_gas)});
            self.gas_review=w.frame.saturating_add(112);
        }
        let gas_quota=self.gas_quota.unwrap_or(0).min(slots);
        p.economy.gas_workers=Some(gas_quota);
        self.expansion_cooldowns.retain(|(_,until)|w.frame<*until);
        let selected=if spatial{self.intel_book.expansion_control(w,&self.geo,&self.expansion_cooldowns,self.previous_expansion,&control)}
            else{expansion(w,&self.knowledge,&self.expansion_cooldowns).map(|p|(p,Default::default()))};
        let next=selected.map(|(p,_)|p);
        // Keep the productive-base objective across military losses. Increase
        // from observed saturation / anticipated workers, not a fixed 62-worker
        // breakpoint. Dry bases are added separately, not counted as income.
        let productive=econ.productive.max(1);
        let capacity=if econ.mineral_slots>0{econ.mineral_slots}else{productive*16};
        let near_saturated=workers>=capacity.saturating_add(gas_quota.min(econ.gas_slots)).saturating_sub(3).max(17);
        self.growth_target=self.growth_target.max(productive);
        // Enemy base credit reflects observed structures and decayed readiness
        // evidence, NOT their resource income or hidden economy.
        let enemy_growth=intel.bases_current>0&&intel.base_credit>=productive.saturating_add(1).saturating_mul(100);
        p.intel.enemy_growth=enemy_growth;
        let growth_response=enemy_growth&&army>=5&&!combat_recovery&&next.is_some()&&
            (workers>=capacity.saturating_mul(3)/4+gas_quota.min(econ.gas_slots)||w.bank.minerals>=700);
        if !emergency&&(near_saturated||growth_response)&&(army>=3||w.bank.minerals>=550)&&w.count(Nexus)==w.ready(Nexus){
            let site_limit=(w.expansion_points.len() as u32+1).min(8);
            self.growth_target=self.growth_target.max(productive.saturating_add(1).min(site_limit));
        }
        let productive_target=self.growth_target.max(1);
        p.economy.productive_target=productive_target;
        p.productive_target=productive_target;
        // Empty mineral lines need replacement even when the old Nexus
        // survives. Actual structures are still counted in the L2 demand.
        let expand_to=productive_target.saturating_add(dry);
        let income_recovery=dry>0&&w.ready(Nexus)<=dry||losses.bases>0&&w.count(Nexus)<expand_to;
        if !emergency && w.count(Nexus)<expand_to {p.expansion=next;}
        if w.count(Nexus)==0 {p.expansion=next.or(Some(w.home));}
        self.previous_expansion=p.expansion;
        p.campaign.expansion_ground=p.expansion.map_or(0,|q|control.risk(q,false));
        if let Some((site,value))=selected{
            if p.expansion.map_or(false,|p|p.dist(site)<1.0){p.intel.expansion=value;}
        }

        // Supply first; a lost power source is an explicit rebuild demand.
        let supply_incoming=w.count(Pylon)>w.ready(Pylon);
        let unpowered=w.own.values().any(|a|a.ready&&matches!(a.kind,Gateway|Kind::WarpGate|CyberneticsCore|RoboticsFacility|Stargate|Forge)&&!a.detail.powered);
        let supply_buffer=(5+gates+bases*2).min(18);
        if w.count(Pylon)==0 || (!supply_incoming&&((w.supply_cap<200&&w.bank.supply<=supply_buffer)||unpowered)) {
            build(w,&mut p,Pylon,w.count(Pylon)+1,true);
        }
        if w.count(Nexus)==0 {
            // Recover the economy instead of terminating the match runtime.
            if p.expansion.map_or(false,|x|w.visible_point(x)){build(w,&mut p,Nexus,1,true);}
        }
        if gates==0 && w.ready(Pylon)>0 {build(w,&mut p,Gateway,1,true);}
        if gates==0 && workers<16 {train(w,&mut p,Probe,16);}

        // An imminent attack changes spending priorities; no fixed scenario.
        if emergency {
            train(w,&mut p,Zealot,(bases*5+3).min(18));
            if air>0{train(w,&mut p,Stalker,(bases*8+air*2).min(32));}
            if w.ready(CyberneticsCore)>0{build(w,&mut p,ShieldBattery,bases*2,true);}
            if w.ready(Forge)>0{build(w,&mut p,PhotonCannon,bases*2,false);}
        }
        if local_threat&&w.ready(CyberneticsCore)>0&&w.count(ShieldBattery)<bases.saturating_mul(2){
            build(w,&mut p,ShieldBattery,w.count(ShieldBattery)+1,false);
        }
        let saturation=econ.mineral_slots;
        let target_workers=(saturation+gas_quota+3).clamp(19,82);
        p.economy.workers=target_workers;
        // Keep replacement production at safe bases during a local attack.
        // L2/native offers choose legal safe actors, not L1.
        if !emergency||workers<12||econ.safe_mineral_slots>econ.safe_mineral_assigned.saturating_add(if economy_recovery{0}else{3}){
            train(w,&mut p,Probe,target_workers);
        }
        if w.ready(Gateway)+w.ready(Kind::WarpGate)>0 {
            build(w,&mut p,Assimilator,if w.ready(CyberneticsCore)>0 {((gas_quota+2)/3).clamp(1,8)}else{1},w.count(Assimilator)==0);
            build(w,&mut p,CyberneticsCore,1,true);
            train(w,&mut p,Zealot,if w.ready(CyberneticsCore)==0{3}else{(bases*4).min(18)});
        }
        if w.ready(CyberneticsCore)>0 {
            if army<4 {train(w,&mut p,Stalker,4);}
            research(w,&mut p,Upgrade::WarpGate,false);
            if w.upgrades.contains(&Upgrade::WarpGate) {request(w,&mut p,Job::MorphGate,gates,false);}
        }
        // Expansion savings only when L0 has actually seen the selected site.
        if let Some(x)=p.expansion {
            if w.visible_point(x) && !emergency {
                let since=self.growth_save_window.filter(|(old,_)|old.dist(x)<3.0).map_or(w.frame,|(_,f)|f);
                let start=if w.frame.saturating_sub(since)>=1120{w.frame}else{since};
                self.growth_save_window=Some((x,start));
                let save=w.count(Nexus)==0||income_recovery||!combat_recovery&&army>=4&&w.frame.saturating_sub(start)<896;
                build(w,&mut p,Nexus,expand_to.max(1),save);
            }
        }
        if w.ready(CyberneticsCore)>0 {
            // Increase production capacity as income/stockpile grows, including after losses.
            let busy_capacity=econ.production_ready.saturating_sub(econ.production_idle);
            let expand_capacity=w.bank.minerals>=450||busy_capacity>=econ.production_ready.saturating_sub(1)&&econ.income.map_or(false,|(m,_)|m>=600);
            let desired_gate=(bases+1+u32::from(expand_capacity)*bases+u32::from(w.bank.minerals>=800)).clamp(2,12);
            if army>=3 || w.bank.minerals>=350 {
                build(w,&mut p,Gateway,desired_gate.saturating_sub(w.count(Kind::WarpGate)),gates<2);
            }
            // A flexible, sustainable two-base ground composition is the baseline.
            train(w,&mut p,Stalker,(bases*5+air*3+u32::from(w.bank.gas>=300)*4).min(50));
            train(w,&mut p,Zealot,(bases*3+u32::from(profile.armored_ground>=4)*3).min(20));
            if army>=5{train(w,&mut p,Sentry,(bases).min(3));}
            if army>=6&&air==0{train(w,&mut p,Adept,(bases*2).min(6));}
            if !emergency&&(army>=4||w.bank.minerals>=500) {
                if self.focus==TechFocus::Robotics||self.focus==TechFocus::General||cloak_risk||w.count(RoboticsFacility)>0{
                    build(w,&mut p,RoboticsFacility,if bases>=3&&econ.income.map_or(false,|(m,_)|m>=1000){2}else{1},false);
                }
                if army>=7||bases>=2{build(w,&mut p,Forge,if bases>=3{2}else{1},false);}
                if self.focus==TechFocus::Templar||army>=8&&bases>=2{build(w,&mut p,TwilightCouncil,1,false);}
            }
            if w.ready(RoboticsFacility)>0 {
                train(w,&mut p,Observer,if bases>=2{2}else{1});
                train(w,&mut p,Immortal,(bases+profile.armored_ground/2).clamp(1,10));
                if !emergency&&bases>=2&&(army>=7||self.focus==TechFocus::Robotics&&army>=5) {
                    build(w,&mut p,RoboticsBay,1,false);
                    train(w,&mut p,Colossus,(bases*2).min(6));
                    train(w,&mut p,Disruptor,if hostile>=12{2}else{1});
                    train(w,&mut p,WarpPrism,1);
                    research(w,&mut p,ThermalLance,false);
                    research(w,&mut p,ObserverSpeed,false);
                    research(w,&mut p,PrismSpeed,false);
                }
            }
            if !emergency&&w.ready(Forge)>0 {
                research_series(w,&mut p,&[GroundWeapons1,GroundWeapons2,GroundWeapons3],false);
                research_series(w,&mut p,&[GroundArmor1,GroundArmor2,GroundArmor3],false);
                if bases>=2 {research_series(w,&mut p,&[Shields1,Shields2,Shields3],false);}
            }
            if !emergency&&w.ready(TwilightCouncil)>0 {
                research(w,&mut p,Blink,false);research(w,&mut p,Charge,false);
                if w.count(Adept)>0 {research(w,&mut p,AdeptSpeed,false);}
                if bases>=2&&(army>=10||self.focus==TechFocus::Templar&&army>=5) {
                    build(w,&mut p,TemplarArchive,1,false);
                    train(w,&mut p,HighTemplar,4);
                    research(w,&mut p,Storm,false);
                    if w.bank.gas>=200&&army>=14 {
                        build(w,&mut p,DarkShrine,1,false);train(w,&mut p,DarkTemplar,2);research(w,&mut p,DarkBlink,false);
                    }
                    let templars=w.own.values().filter(|a|a.ready&&matches!(a.kind,HighTemplar|DarkTemplar)&&a.detail.energy.unwrap_or(0)<50).count();
                    if templars>=2 {request(w,&mut p,Job::MergeArchon,(bases*2).min(6),false);}
                }
            }
            // Air tech becomes a real alternative, not a requirement to build every unit every game.
            if air>=4||(!emergency&&(w.count(Stargate)>0||(self.focus==TechFocus::Air&&bases>=2&&army>=5))) {
                build(w,&mut p,Stargate,if bases>=3{2}else{1},air>=4&&w.ready(Stalker)>=4);
                train(w,&mut p,VoidRay,(bases*2+air/2).min(8));
                if air>0{train(w,&mut p,Phoenix,air.min(8).max(2));}
                if army>=8{train(w,&mut p,Oracle,1);}
                if !emergency&&bases>=2&&(army>=12&&w.bank.gas>=250||self.focus==TechFocus::Air&&army>=7&&w.bank.gas>=250) {
                    build(w,&mut p,FleetBeacon,1,false);
                    train(w,&mut p,Carrier,(bases*2).min(8));
                    if air>=5||w.bank.minerals>=1000{train(w,&mut p,Tempest,3);}
                    if bases>=3&&army>=20 {train(w,&mut p,Mothership,1);}
                    research(w,&mut p,PhoenixRange,false);
                    research(w,&mut p,VoidRaySpeed,false);
                    research(w,&mut p,TempestGround,false);
                }
                if w.ready(Stargate)>0 {
                    research_series(w,&mut p,&[AirWeapons1,AirWeapons2,AirWeapons3],false);
                    research_series(w,&mut p,&[AirArmor1,AirArmor2,AirArmor3],false);
                }
            }
        }
        // A mineral-heavy fallback prevents the AI from banking forever when gas or technology is absent.
        if gates>0&&(w.bank.minerals>=400||emergency){
            let surplus=if air<3&&w.bank.minerals>=900&&w.bank.supply>=12{(gates*3).min(18)}else{0};
            train(w,&mut p,Zealot,(bases*9+surplus).min(48));
        }
        if w.bank.minerals>=1500&&w.supply_cap<200&&w.count(Nexus)>=2 {build(w,&mut p,Pylon,w.count(Pylon)+u32::from(!supply_incoming&&w.bank.supply<25),false);}
        if p.composition.active{
            // Replace broad fixed combat quotas with the bounded adaptive
            // wave. Critical opening/economy/detection and special roles
            // remain legal demands, not part of a parallel producer.
            let targets=p.composition.targets.clone();
            let specialist=p.composition.specialist;let next_step=p.composition.next;
            let has_wave=!targets.is_empty();
            let planned=|k|targets.get(&k).copied().unwrap_or(0).max(w.count(k));
            let ground:u32=[Zealot,Stalker,Adept,Sentry,Immortal,Colossus,Disruptor,HighTemplar,DarkTemplar,Archon].into_iter().map(|k|planned(k)).sum();
            let flying:u32=[Phoenix,VoidRay,Oracle,Carrier,Tempest,Mothership].into_iter().map(|k|planned(k)).sum();
            p.demands.retain(|d|match d.job {
                Job::Train(k)|Job::Warp(k) if k.army()&&!matches!(k,Observer|WarpPrism)=>{
                    !has_wave&&matches!(k,Zealot|Stalker)&&army<5
                },
                Job::Build(RoboticsFacility|RoboticsBay|TwilightCouncil|TemplarArchive|DarkShrine|Stargate|FleetBeacon)=>false,
                Job::Research(u)=>match u{
                    Upgrade::WarpGate=>true,
                    GroundWeapons1|GroundWeapons2|GroundWeapons3|GroundArmor1|GroundArmor2|GroundArmor3=>ground>=6,
                    AirWeapons1|AirWeapons2|AirWeapons3|AirArmor1|AirArmor2|AirArmor3=>flying>=4,
                    Shields1|Shields2|Shields3=>ground+flying>=12,
                    Blink=>planned(Stalker)>=4,Charge=>planned(Zealot)>=4,
                    AdeptSpeed=>planned(Adept)>=4,DarkBlink=>planned(DarkTemplar)>=2,
                    ThermalLance=>planned(Colossus)>=2,Storm=>planned(HighTemplar)>0||specialist==Some(HighTemplar),
                    ObserverSpeed=>planned(Observer)>=2,PrismSpeed=>planned(WarpPrism)>0,
                    PhoenixRange=>planned(Phoenix)>=3,VoidRaySpeed=>planned(VoidRay)>=3,TempestGround=>planned(Tempest)>=2,
                },
                _=>true
            });
            // Clean any save marks on removed demands before adding new ones.
            let retained:BTreeSet<_>=p.demands.iter().map(|d|d.job).collect();
            p.save.retain(|j|retained.contains(j));
            for (&k,&goal) in &targets{train(w,&mut p,k,goal);}
            if let Some(job)=next_step{
                match job{
                    Job::Build(k)=>build(w,&mut p,k,1,false),
                    Job::Train(k)|Job::Warp(k)=>train(w,&mut p,k,w.count(k).saturating_add(w.queued(k)).saturating_add(1)),
                    Job::Research(u)=>research(w,&mut p,u,false),_=>{}
                }
            }
            // Local detection response remains a safety floor when a cloak
            // contact was actually observed; no presumed currently hidden tag.
            if cloak_risk&&w.count(Observer)==0{
                let detection=match_composition::route(w,Job::Train(Observer));
                match detection.next{Some(Job::Build(k))=>build(w,&mut p,k,1,true),
                    Some(Job::Train(k))=>train(w,&mut p,k,1),_=>{}}
            }
            // If demand is demonstrably greater than the owned production
            // slots, add capacity only when observed income or actual surplus
            // can fund it. A cool-down or busy producer is not a missing tech.
            if !emergency&&army>=5 {
                for facility in [RoboticsFacility,Stargate]{
                    let built=w.count(facility);let ready=w.ready(facility);
                    let gap=targets.iter().filter(|(k,_)|producer_supports(Job::Train(**k),facility))
                        .map(|(k,goal)|goal.saturating_sub(w.count(*k).saturating_add(w.queued(*k)))).sum::<u32>();
                    if built==ready&&ready>0&&ready<4&&gap>=ready*2&&
                        (w.bank.minerals>=650||econ.income.map_or(false,|(m,g)|m>=900&&g>=240)){
                        build(w,&mut p,facility,ready+1,false);
                    }
                }
            }
        }

        // Strategy uses current contacts plus timestamped positional memory.
        // Search targets are public candidates, never fictional enemy objects.
        let old_structure=self.attack_goal.filter(|_|matches!(self.attack_evidence,ObjectiveEvidence::VisibleStructure|ObjectiveEvidence::RememberedStructure));
        let sticky=|p:Pos|old_structure.map_or(false,|old|old.dist(p)<1.0);
        let legacy_current=w.enemies.values().filter(|e|e.structure&&!w.near_base(e.pos,18.0))
            .min_by(|a,b|sticky(b.pos).cmp(&sticky(a.pos)).then_with(||a.pos.dist(w.home).total_cmp(&b.pos.dist(w.home)))).map(|e|e.pos);
        let legacy_remembered=self.knowledge.structures().filter(|e|!w.near_base(e.pos,18.0))
            .min_by(|a,b|sticky(b.pos).cmp(&sticky(a.pos)).then_with(||a.pos.dist(w.home).total_cmp(&b.pos.dist(w.home)))).map(|e|e.pos);
        let current_site=if spatial{self.intel_book.objective_control(w,&self.geo,old_structure,true,&control,|q|self.missions.target_available(q))}else{None};
        let stale_site=if spatial{self.intel_book.objective_control(w,&self.geo,old_structure,false,&control,|q|self.missions.target_available(q))}else{None};
        let current_enemy_base=if spatial{current_site.map(|c|c.pos)}else{legacy_current};
        let remembered=if spatial{stale_site.map(|c|c.pos)}else{legacy_remembered};
        let contact=w.enemies.values().filter(|e|!e.structure&&!w.near_base(e.pos,18.0)&&self.missions.target_available(e.pos)&&(e.detail.armed||e.worker))
            .min_by(|a,b|a.pos.dist(w.home).total_cmp(&b.pos.dist(w.home))).map(|e|e.pos);
        self.search_cooldowns.retain(|(_,until)|w.frame<*until);
        let now_visible:BTreeSet<_>=w.visible_points.iter().copied().map(point_key).collect();
        if map_objective(self.attack_evidence){
            if let Some(old)=self.attack_goal{
                if !now_visible.contains(&point_key(old)){
                    let distance=w.own.values().filter(|a|a.ready&&a.kind.fighter()).map(|a|a.pos.dist(old)).min_by(|a,b|a.total_cmp(b)).unwrap_or(f32::INFINITY);
                    let (best,last)=self.search_progress.filter(|(p,_,_)|p.dist(old)<1.0).map_or((distance,w.frame),|(_,best,last)|(best,last));
                    if distance+3.0<best{self.search_progress=Some((old,distance,w.frame));}
                    else if w.frame.saturating_sub(last)>=1120{
                        self.search_cooldowns.push((old,w.frame.saturating_add(2240)));self.search_progress=None;
                    }else{self.search_progress=Some((old,best,last));}
                }else{self.search_progress=None;}
            }
        }
        let available=|p:Pos|self.missions.target_available(p)&&p.dist(w.home)>12.0&&!now_visible.contains(&point_key(p))&&!self.search_cooldowns.iter().any(|(q,_)|q.dist(p)<3.0);
        let oldest=|points:&[Pos],unvisited:bool|points.iter().copied().filter(|p|available(*p)&&(!unvisited||self.knowledge.last_visit(*p).is_none()))
            .min_by(|a,b|self.knowledge.last_visit(*a).unwrap_or(0).cmp(&self.knowledge.last_visit(*b).unwrap_or(0))
                .then_with(||a.dist(w.home).total_cmp(&b.dist(w.home))));
        let unvisited_start=oldest(&w.start_points,true);
        let unvisited_expansion=oldest(&w.scout_points,true);
        let unvisited_sweep=oldest(&w.search_points,true);
        let unexplored=unvisited_expansion.or(unvisited_sweep).or_else(||oldest(&w.scout_points,false)).or_else(||oldest(&w.search_points,false));
        // Retain an unobserved active search site until visited or deferred;
        // a real visible contact/remembered structure may interrupt it.
        let retained=self.attack_goal.filter(|p|map_objective(self.attack_evidence)&&available(*p))
            .map(|p|(p,self.attack_evidence));
        let objective=current_enemy_base.map(|p|(p,ObjectiveEvidence::VisibleStructure))
            .or_else(||remembered.map(|p|(p,ObjectiveEvidence::RememberedStructure)))
            .or_else(||contact.map(|p|(p,ObjectiveEvidence::VisibleContact)))
            .or(retained).or_else(||unvisited_start.map(|p|(p,ObjectiveEvidence::MapStart)))
            .or_else(||unvisited_expansion.map(|p|(p,ObjectiveEvidence::MapExpansion)))
            .or_else(||unvisited_sweep.map(|p|(p,ObjectiveEvidence::MapSweep)))
            .or_else(||oldest(&w.scout_points,false).map(|p|(p,ObjectiveEvidence::MapExpansion)))
            .or_else(||oldest(&w.search_points,false).map(|p|(p,ObjectiveEvidence::MapSweep)));
        let alternate=if w.ready(Observer)>0&&objective.map_or(false,|(_,e)|e==ObjectiveEvidence::MapSweep){
            w.search_points.iter().copied().filter(|p|available(*p)&&objective.map_or(true,|(q,_)|q.dist(*p)>12.0))
                .min_by(|a,b|self.knowledge.last_visit(*a).unwrap_or(0).cmp(&self.knowledge.last_visit(*b).unwrap_or(0)))
        }else{None};
        let fallback=alternate.or(unexplored);
        let (retained_scout,scout_deferred)=self.missions.review_scout(w);
        p.campaign.scout_deferred=scout_deferred;
        let scout=if spatial{
            let scout_available=|q:Pos|self.missions.scout_available(q)&&q.dist(w.home)>12.0&&!w.visible_point(q);
            let oldest_scout=|points:&[Pos],unvisited:bool|points.iter().copied().filter(|q|scout_available(*q)&&(!unvisited||self.knowledge.last_visit(*q).is_none()))
                .min_by(|a,b|self.knowledge.last_visit(*a).unwrap_or(0).cmp(&self.knowledge.last_visit(*b).unwrap_or(0))
                    .then_with(||a.dist(w.home).total_cmp(&b.dist(w.home))));
            let start=oldest_scout(&w.start_points,true);
            let sweep=fallback.filter(|q|scout_available(*q)).or_else(||oldest_scout(&w.scout_points,false))
                .or_else(||oldest_scout(&w.search_points,false));
            let proposed=self.intel_book.scout_filtered(w,&self.geo,|q|self.knowledge.last_visit(q),p.expansion,start,sweep,
                |q|self.missions.scout_available(q));
            // A newly selected own expansion can interrupt a distant scout,
            // but a deferred site cannot monopolize the scouting budget.
            if proposed.reason==ScoutReason::OwnExpansion{proposed}else{retained_scout.unwrap_or(proposed)}
        }else{
            let point=p.expansion.or(unvisited_start).or(fallback);
            ScoutAdvice{point,reason:if p.expansion.is_some(){ScoutReason::OwnExpansion}else if unvisited_start.is_some(){ScoutReason::EnemyStart}else if point.is_some(){ScoutReason::Sweep}else{ScoutReason::None},air_required:false}
        };
        let was_attacking=matches!(self.previous,Phase::Assault|Phase::Pressure|Phase::Sweep);
        // A large observed roster reduction is a regroup trigger, not a claim
        // about specific fatalities. Cargo is counted in force_strength.
        if was_attacking{self.attack_peak=self.attack_peak.max(force);}
        let depleted_force=self.attack_peak>=16&&force.saturating_mul(100)<self.attack_peak.saturating_mul(65);
        let conditional_cover=w.own.values().any(|a|a.ready&&matches!(a.kind,Carrier|HighTemplar|Disruptor|Oracle|Mothership));
        let no_coverage=p.composition.active&&p.composition.mix.current_count>=4&&p.composition.coverage==Some(0)&&!conditional_cover;
        let nominal_disadvantage=p.composition.active&&p.composition.mix.current_count>=4&&
            p.composition.nominal.map_or(false,|(own,enemy)|own>0&&enemy>own.saturating_mul(5)/2);
        let exposed_front=p.field_engaged>=4&&p.field_isolated*2>=p.field_engaged;
        if was_attacking&&exposed_front{self.recover_until=self.recover_until.max(w.frame.saturating_add(224));}
        if combat_recovery&&was_attacking{
            self.recover_until=self.recover_until.max(w.frame.saturating_add(448));
        }
        if (was_attacking && (army<4||depleted_force||(visible_force>force.saturating_mul(2)&&army<18)||nominal_disadvantage))||no_coverage&&army>=5 {
            self.recover_until=w.frame.saturating_add(1120);
        }
        let assembling=w.frame<self.recover_until;
        p.phase=if emergency{Phase::Stabilize}else if assembling{Phase::Recover}else if army<3{Phase::Opening}
            else if army>=11||w.army_supply>=38||(matches!(self.previous,Phase::Assault|Phase::Sweep)&&army>=8&&hostile<=army*2){Phase::Assault}
            else if (army>=8||(self.previous==Phase::Pressure&&army>=6))&&hostile<=army+2{Phase::Pressure}else{Phase::Expand};
        if local_threat&&danger.map_or(false,|(v,_)|army.saturating_sub((v+2).min(army/2))<6){
            p.phase=Phase::Expand;
        }
        if p.phase==Phase::Assault&&objective.map_or(false,|(_,e)|e==ObjectiveEvidence::MapSweep){p.phase=Phase::Sweep;}
        if !matches!(p.phase,Phase::Assault|Phase::Pressure|Phase::Sweep){self.attack_peak=0;}
        else{self.attack_peak=self.attack_peak.max(force);}
        if let Some((score,point))=danger {
            let anchor=crate::match_geography::defense_position(w,point);
            p.defense=Some(anchor);p.defense_quota=(score+2).min(if local_threat{army/2}else{army});
            p.intel.defensive_terrain=anchor.dist(point)>1.0;
            if army>=6{
                if let Some(&(other,base))=danger_sites.iter().skip(1).find(|(_,q)|q.dist(point)>18.0&&w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(*q)<12.0&&e.pos.dist(point)>12.0)){
                    let quota=(other+1).min((army/3).max(1));
                    p.defense_quota=p.defense_quota.min(army.saturating_sub(quota));
                    p.intel.secondary=Some((crate::match_geography::defense_position(w,base),quota));
                }
            }
        } else if emergency {
            p.defense=Some(defense_point);p.defense_quota=(army/2).max(1).min(army);
        } else if army>=8 {
            p.defense=Some(w.home);p.defense_quota=(army/5).clamp(1,4);
        }
        if matches!(p.phase,Phase::Pressure|Phase::Assault|Phase::Sweep) {
            if let Some((target,evidence))=objective {
                // Do not retain an older coordinate when its evidence kind or
                // current target changed; L2 handles local assignment hysteresis.
                if self.attack_goal.map_or(true,|old|old.dist(target)>0.1)||self.attack_evidence!=evidence{self.search_progress=None;}
                self.attack_goal=Some(target);self.attack_evidence=evidence;p.objective=evidence;
            }else{self.attack_goal=None;self.attack_evidence=ObjectiveEvidence::None;}
            p.army=self.attack_goal.map(Goal::Attack).unwrap_or(Goal::Guard(w.home));
        } else if emergency && army>0 {
            p.army=Goal::Defend(p.defense.unwrap_or(defense_point));
        } else if was_attacking||assembling {
            p.army=Goal::Retreat(w.home);
        }
        if !matches!(p.phase,Phase::Pressure|Phase::Assault|Phase::Sweep){self.attack_evidence=ObjectiveEvidence::None;self.attack_goal=None;self.search_progress=None;}
        if !emergency&&(workers>=13||army>0){
            p.intel.scout=scout;p.scout=scout.point;
            if spatial{self.missions.begin_scout(w,scout);}
        }
        p.campaign.scout_age=if p.scout.is_some(){self.missions.scout_age(w.frame)}else{0};
        p.campaign.deferred_scouts=self.missions.scout_count();
        p.campaign.scout_air_risk=p.scout.map_or(0,|q|control.risk(q,true));
        p.campaign.defensive_fighters=p.defense_quota.saturating_add(p.intel.secondary.map_or(0,|(_,n)|n));
        // Terrain approach is an L1 route delegation; L2 applies only inside
        // the actual attacking cohort and L3 retains local safety decisions.
        if let Goal::Attack(target)=p.army{
            p.intel.approach=self.geo.approach_cohort(w,target,&control,&self.main_hint);
            p.campaign.target_ground=control.risk(target,false);p.campaign.target_air=control.risk(target,true);
            p.campaign.target_support=u32::from(control.at(target).support);
            if let Some(c)=current_site.filter(|c|c.pos.dist(target)<0.5).or_else(||stale_site.filter(|c|c.pos.dist(target)<0.5)){
                p.intel.target_role=c.role;p.intel.target_current=c.current;
            }
        }
        p.campaign.target_deferred=self.missions.note_target(w.frame,p.intel.approach.target,
            p.intel.approach.hold||p.intel.approach.status==RouteStatus::Disconnected);
        p.campaign.deferred_targets=self.missions.target_count();
        // Maintain an information-gathering capability without fabricating
        // enemy tech. Detection/repair keep their existing critical priority.
        if !emergency&&p.intel.scout.air_required&&army>=6&&bases>=2&&w.count(Observer)==0&&w.count(HallucinatedPhoenix)==0{
            let route=match_composition::route(w,Job::Train(Observer));
            match route.next{
                Some(Job::Train(Observer))=>train(w,&mut p,Observer,1),
                Some(Job::Build(RoboticsFacility)) if p.composition.next.is_none()&&w.bank.minerals>=250&&w.bank.gas>=100=>build(w,&mut p,RoboticsFacility,1,false),
                _=>{}
            }
        }
        if !emergency&&army>=9 {
            let raid=w.enemies.values().filter(|e|e.worker&&!w.near_base(e.pos,20.0))
                .min_by(|a,b|threat_score(w,a.pos).cmp(&threat_score(w,b.pos))).map(|e|e.pos)
                .or_else(||if spatial{
                    self.intel_book.targets(w).into_iter().filter(|c|c.current&&c.role==StructureRole::Base&&
                        !w.near_base(c.pos,20.0)&&self.attack_goal.map_or(true,|q|q.dist(c.pos)>16.0))
                        .min_by_key(|c|threat_score(w,c.pos)).map(|c|c.pos)
                }else{remembered});
            self.raid_goal=raid.filter(|x|threat_score(w,*x)<=6&&
                (!spatial||control.risk(*x,false).min(control.risk(*x,true))<50));
            p.harass=self.raid_goal;
            if let Some(q)=p.harass{p.campaign.raid_ground=control.risk(q,false);p.campaign.raid_air=control.risk(q,true);}
        } else{self.raid_goal=None;}
        // Re-arming is a shared paid macro task, not an unbudgeted Actor skill.
        if w.count(Carrier)>0&&w.bank.minerals>=100{request(w,&mut p,Job::RearmCarrier,w.ready(Carrier),false);}
        // Choose one reachable critical-path investment from the active focus.
        // L2 has sole authority over the money and producer. Existing lower
        // priority demands remain available after this investment is covered.
        let path:Vec<Job>=match self.focus{
            TechFocus::Robotics=>vec![Job::Build(RoboticsFacility),Job::Train(Immortal),Job::Build(RoboticsBay),Job::Train(Colossus),Job::Train(Disruptor)],
            TechFocus::Templar=>vec![Job::Build(TwilightCouncil),Job::Build(TemplarArchive),Job::Research(Storm),Job::Train(HighTemplar)],
            TechFocus::Air=>vec![Job::Build(Stargate),Job::Train(VoidRay),Job::Build(FleetBeacon),Job::Train(Tempest),Job::Train(Carrier)],
            TechFocus::General=>vec![],
        };
        if !emergency&&!combat_recovery&&!economy_recovery&&army>=5&&bases>=2{
            p.economy.investment=if p.composition.active{
                p.composition.next.filter(|j|p.demands.iter().any(|d|d.job==*j))
            }else{path.into_iter().find(|j|p.demands.iter().any(|d|d.job==*j)&&match *j{
                Job::Build(k)=>w.count(k)==0,Job::Train(k)=>w.count(k)+w.queued(k)==0,
                Job::Research(u)=>!w.upgrades.contains(&u)&&!w.own.values().any(|a|matches!(a.order,Order::Macro(Job::Research(v),_) if v==u)),_=>false
            })};
            // Warp and train share the same roster demand. Prefer the available
            // warp route when the host knows it rather than guarding an idle
            // Gateway that has already morphed.
            if p.economy.investment==Some(Job::Train(HighTemplar))&&w.ready(Kind::WarpGate)>0&&p.demands.iter().any(|d|d.job==Job::Warp(HighTemplar)){
                p.economy.investment=Some(Job::Warp(HighTemplar));
            }
            if let Some(j)=p.economy.investment{
                let since=self.investment_window.filter(|(old,_)|*old==j).map_or(w.frame,|(_,s)|s);
                if w.frame.saturating_sub(since)>=896{self.investment_window=Some((j,w.frame));p.save.insert(j);}
                else{self.investment_window=Some((j,since));if w.frame.saturating_sub(since)<672{p.save.insert(j);}}
            }else{self.investment_window=None;}
        }else{self.investment_window=None;}
        // Use gas-compatible firepower before mineral-only fallback whenever
        // there is a sustained stock surplus and a real affordable route.
        if cloak_risk&&w.ready(Observer)==0&&w.count(Observer)==0{
            let job=if w.ready(RoboticsFacility)>0{Job::Train(Observer)}else{Job::Build(RoboticsFacility)};
            if p.demands.iter().any(|d|d.job==job){p.save.insert(job);}
        }
        if combat_recovery||economy_recovery{
            p.save.retain(|j|matches!(j,Job::Build(Pylon|Nexus|Gateway|CyberneticsCore|Assimilator|ShieldBattery|PhotonCannon))||
                cloak_risk&&matches!(j,Job::Build(RoboticsFacility)|Job::Train(Observer)));
        }
        let posture=if spatial{crate::match_campaign::spend_posture(w,&p,emergency,local_threat,near_saturated||growth_response||income_recovery)}
            else{SpendPosture::Balanced};
        p.campaign.posture=posture;
        // At most one discretionary saving class wins this review. Neither
        // class may suppress supply, recovery, detection, or legal affordability.
        match posture{
            SpendPosture::Growth if !income_recovery=>{
                if let Some(job)=p.economy.investment{
                    if !(cloak_risk&&matches!(job,Job::Build(RoboticsFacility)|Job::Train(Observer))){p.save.remove(&job);}
                }
            },
            SpendPosture::Technology|SpendPosture::Reinforce if !income_recovery&&w.count(Nexus)>0=>{p.save.remove(&Job::Build(Nexus));},
            _=>{}
        }
        let gas_surplus=w.bank.gas>=250&&w.bank.minerals<=400;
        // Stable priority buckets are strategy, not resource allocation. L2
        // still decides admission from shared current resources and grants.
        let investment=p.economy.investment;
        let wave=&p.composition.targets;
        let is_wave=|j:Job|match j{Job::Train(k)|Job::Warp(k)=>wave.contains_key(&k),_=>false};
        let same_investment=|j:Job|Some(j)==investment||match (j,investment){
            (Job::Train(k)|Job::Warp(k),Some(Job::Train(v)|Job::Warp(v)))=>k==v,_=>false
        };
        let bucket=|job|match job {
            Job::Build(Pylon)=>0,
            Job::Build(Nexus) if w.count(Nexus)==0||income_recovery=>0,
            Job::Train(Probe) if workers<14=>1,
            Job::Train(Probe) if economy_recovery&&workers<target_workers&&econ.safe_mineral_slots>econ.safe_mineral_assigned=>3,
            Job::Build(Gateway) if gates==0=>1,
            Job::Train(Stalker)|Job::Warp(Stalker) if air>=2=>1,
            Job::Train(Observer)|Job::Build(RoboticsFacility) if cloak_risk&&w.ready(Observer)==0=>2,
            Job::Train(Zealot|Stalker)|Job::Warp(Zealot|Stalker) if emergency=>2,
            Job::Build(ShieldBattery|PhotonCannon) if emergency=>2,
            Job::Build(ShieldBattery) if local_threat=>4,
            Job::Build(CyberneticsCore|Assimilator)=>3,
            Job::Train(Zealot|Stalker)|Job::Warp(Zealot|Stalker) if army<5=>4,
            job if is_wave(job)&&combat_recovery=>4,
            Job::Research(Upgrade::WarpGate)|Job::MorphGate=>5,
            job if is_wave(job)&&posture==SpendPosture::Reinforce=>5,
            Job::Build(Nexus) if posture==SpendPosture::Growth=>5,
            job if same_investment(job)&&posture==SpendPosture::Technology=>6,
            Job::Build(Nexus) if matches!(posture,SpendPosture::Technology|SpendPosture::Reinforce)=>8,
            Job::Build(Nexus) if !emergency=>6,
            job if same_investment(job)=>7,
            Job::Train(Probe) if workers<target_workers.saturating_sub(5)&&!emergency=>6,
            Job::Train(Probe)=>8,
            job if is_wave(job)&&emergency=>3,
            job if is_wave(job)=>9,
            Job::Train(Stalker|Immortal)|Job::Warp(Stalker) if gas_surplus=>9,
            Job::Build(Gateway)=>10,
            Job::Train(Zealot|Stalker|Immortal)|Job::Warp(Zealot|Stalker)=>11,
            _=>12,
        };
        p.priority=p.demands.iter().map(|d|(d.job,bucket(d.job))).collect();
        let priority=&p.priority;
        p.demands.sort_by_key(|d|priority.get(&d.job).copied().unwrap_or(u8::MAX));
        self.previous=p.phase;
        p
    }
}
