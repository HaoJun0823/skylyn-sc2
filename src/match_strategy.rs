//! L0 knowledge and L1 strategic policy for standard matches.
//! Historical contacts are estimates, never current enemy tags or executable targets.
use crate::match_ai::*;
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
    pub knowledge:Knowledge, previous:Phase, recover_until:u64,
    attack_goal:Option<Pos>, raid_goal:Option<Pos>,
    expansion_wait:Option<(Pos,u64,u64)>, expansion_cooldowns:Vec<(Pos,u64)>, calm_until:u64, defense_anchor:Option<Pos>,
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
    pub fn decide(&mut self,w:&World)->Plan {
        use Kind::*;
        use Upgrade::{GroundWeapons1,GroundWeapons2,GroundWeapons3,GroundArmor1,GroundArmor2,GroundArmor3,Shields1,Shields2,Shields3,
            AirWeapons1,AirWeapons2,AirWeapons3,AirArmor1,AirArmor2,AirArmor3,Blink,Charge,ThermalLance,Storm,AdeptSpeed,DarkBlink,ObserverSpeed,PrismSpeed,PhoenixRange,VoidRaySpeed,TempestGround};
        self.knowledge.observe(w);
        let bases=w.bases();let army=w.ready_army();
        let gates=w.count(Gateway)+w.count(Kind::WarpGate);
        let workers=w.count(Probe);
        let visible_air=w.enemies.values().filter(|e|e.detail.flying&&e.detail.armed).count() as u32;
        if visible_air>0{self.recent_air=visible_air;self.air_until=w.frame.saturating_add(672);}
        let air=if w.frame<self.air_until{self.recent_air}else{0};
        let force=w.force_strength();let visible_force=w.visible_force();
        self.dry_since.retain(|t,_|w.dry_bases.contains(t));
        for &tag in &w.dry_bases{self.dry_since.entry(tag).or_insert(w.frame);}
        let dry=self.dry_since.values().filter(|start|w.frame.saturating_sub(**start)>=224).count() as u32;
        let hostile=w.enemies.values().filter(|e|e.detail.armed&&!e.structure).count() as u32;
        let danger=w.own.values().filter(|a|a.kind==Nexus&&a.ready)
            .map(|a|(threat_score(w,a.pos),a.pos)).filter(|(v,_)|*v>0).max_by_key(|(v,_)|*v);
        let immediate=danger.map_or(false,|(v,_)|v>=3);
        if immediate{self.calm_until=w.frame.saturating_add(224);self.defense_anchor=danger.map(|(_,p)|p);}
        let emergency=immediate||w.frame<self.calm_until;
        let defense_point=danger.map(|(_,p)|p).or(self.defense_anchor).unwrap_or(w.home);
        let mut p=Plan::basic(w.frame,w.home,vec![]);
        p.force=force;p.visible_force=visible_force;p.air_pressure=air;p.dry_confirmed=dry;
        self.expansion_cooldowns.retain(|(_,until)|w.frame<*until);
        let next=expansion(w,&self.knowledge,&self.expansion_cooldowns);
        let productive_target=if workers>=62&&army>=18{4}else if workers>=38&&army>=10{3}else if workers>=17&&(army>=3||w.bank.minerals>=550){2}else{1};
        p.productive_target=productive_target;
        // Empty mineral lines need replacement even when the old Nexus
        // survives. Actual structures are still counted in the L2 demand.
        let expand_to=productive_target.saturating_add(dry);
        let income_recovery=dry>0&&w.ready(Nexus)<=dry;
        if !emergency && w.count(Nexus)<expand_to {p.expansion=next;}
        if w.count(Nexus)==0 {p.expansion=next.or(Some(w.home));}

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
        let saturation:u32=w.own.values().filter(|a|a.kind==Nexus&&a.ready).map(|a|a.ideal.max(w.resources.values().filter(|r|!r.gas&&r.pos.dist(a.pos)<13.0).count() as u32*2)).sum();
        let gas_slots:u32=w.resources.values().filter(|r|r.gas&&w.near_base(r.pos,15.0)).map(|r|r.ideal).sum();
        let target_workers=(saturation+gas_slots+3).clamp(19,82);
        if !emergency||workers<12 {train(w,&mut p,Probe,target_workers);}
        if w.ready(Gateway)+w.ready(Kind::WarpGate)>0 {
            build(w,&mut p,Assimilator,if w.ready(CyberneticsCore)>0 {(bases*2).min(8)}else{1},w.count(Assimilator)==0);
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
            if w.visible_point(x) && !emergency {build(w,&mut p,Nexus,expand_to.max(1),w.count(Nexus)==0||income_recovery||army>=4);}
        }
        if w.ready(CyberneticsCore)>0 {
            // Increase production capacity as income/stockpile grows, including after losses.
            let desired_gate=(bases*2+u32::from(workers>=35)+u32::from(w.bank.minerals>=800)+2*u32::from(w.bank.minerals>=1400&&w.bank.supply>=12)).clamp(2,12);
            if army>=3 || w.bank.minerals>=350 {
                build(w,&mut p,Gateway,desired_gate.saturating_sub(w.count(Kind::WarpGate)),gates<2);
            }
            // A flexible, sustainable two-base ground composition is the baseline.
            train(w,&mut p,Stalker,(bases*7+air*3+u32::from(w.bank.gas>=450&&w.bank.supply>=10)*8).min(50));
            train(w,&mut p,Zealot,(bases*5).min(24));
            if army>=5{train(w,&mut p,Sentry,(bases).min(3));}
            if army>=6&&air==0{train(w,&mut p,Adept,(bases*2).min(6));}
            if !emergency&&(army>=4||w.bank.minerals>=500) {
                build(w,&mut p,RoboticsFacility,if bases>=3{2}else{1},army>=8&&w.count(RoboticsFacility)==0);
                if army>=7||bases>=2{build(w,&mut p,Forge,if bases>=3{2}else{1},false);}
                if army>=8||bases>=2{build(w,&mut p,TwilightCouncil,1,false);}
            }
            if w.ready(RoboticsFacility)>0 {
                train(w,&mut p,Observer,if bases>=2{2}else{1});
                train(w,&mut p,Immortal,(bases*3).min(12));
                if !emergency&&bases>=2&&army>=9 {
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
                if bases>=2&&army>=10 {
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
            if air>=4||(!emergency&&(w.count(Stargate)>0||(bases>=2&&army>=12&&w.bank.minerals>=650&&w.bank.gas>=250))) {
                build(w,&mut p,Stargate,if bases>=3{2}else{1},air>=4&&w.ready(Stalker)>=4);
                train(w,&mut p,VoidRay,(bases*2+air/2).min(8));
                if air>0{train(w,&mut p,Phoenix,air.min(8).max(2));}
                if army>=8{train(w,&mut p,Oracle,1);}
                if !emergency&&bases>=2&&(army>=15&&w.bank.gas>=250||w.bank.gas>=450) {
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

        // Strategy uses current contacts plus timestamped positional memory.
        // Search targets are public candidates, never fictional enemy objects.
        let old_structure=self.attack_goal.filter(|_|matches!(self.attack_evidence,ObjectiveEvidence::VisibleStructure|ObjectiveEvidence::RememberedStructure));
        let sticky=|p:Pos|old_structure.map_or(false,|old|old.dist(p)<1.0);
        let current_enemy_base=w.enemies.values().filter(|e|e.structure&&!w.near_base(e.pos,18.0))
            .min_by(|a,b|sticky(b.pos).cmp(&sticky(a.pos)).then_with(||a.pos.dist(w.home).total_cmp(&b.pos.dist(w.home)))).map(|e|e.pos);
        let remembered=self.knowledge.structures().filter(|e|!w.near_base(e.pos,18.0))
            .min_by(|a,b|sticky(b.pos).cmp(&sticky(a.pos)).then_with(||a.pos.dist(w.home).total_cmp(&b.pos.dist(w.home)))).map(|e|e.pos);
        let contact=w.enemies.values().filter(|e|!e.structure&&!w.near_base(e.pos,18.0)&&(e.detail.armed||e.worker))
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
        let available=|p:Pos|p.dist(w.home)>12.0&&!now_visible.contains(&point_key(p))&&!self.search_cooldowns.iter().any(|(q,_)|q.dist(p)<3.0);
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
        let scout=p.expansion.or(unvisited_start).or(alternate).or(unexplored);
        let was_attacking=matches!(self.previous,Phase::Assault|Phase::Pressure|Phase::Sweep);
        // A large observed roster reduction is a regroup trigger, not a claim
        // about specific fatalities. Cargo is counted in force_strength.
        if was_attacking{self.attack_peak=self.attack_peak.max(force);}
        let depleted_force=self.attack_peak>=16&&force.saturating_mul(100)<self.attack_peak.saturating_mul(65);
        if was_attacking && (army<4||depleted_force||(visible_force>force.saturating_mul(2)&&army<18)) {
            self.recover_until=w.frame.saturating_add(1120);
        }
        let assembling=w.frame<self.recover_until;
        p.phase=if emergency{Phase::Stabilize}else if assembling{Phase::Recover}else if army<3{Phase::Opening}
            else if army>=11||w.army_supply>=38||(matches!(self.previous,Phase::Assault|Phase::Sweep)&&army>=8&&hostile<=army*2){Phase::Assault}
            else if (army>=8||(self.previous==Phase::Pressure&&army>=6))&&hostile<=army+2{Phase::Pressure}else{Phase::Expand};
        if p.phase==Phase::Assault&&objective.map_or(false,|(_,e)|e==ObjectiveEvidence::MapSweep){p.phase=Phase::Sweep;}
        if !matches!(p.phase,Phase::Assault|Phase::Pressure|Phase::Sweep){self.attack_peak=0;}
        else{self.attack_peak=self.attack_peak.max(force);}
        if let Some((score,point))=danger {
            p.defense=Some(point);p.defense_quota=(score+2).min(army);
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
            p.army=Goal::Defend(defense_point);
        } else if was_attacking||assembling {
            p.army=Goal::Retreat(w.home);
        }
        if !matches!(p.phase,Phase::Pressure|Phase::Assault|Phase::Sweep){self.attack_evidence=ObjectiveEvidence::None;self.attack_goal=None;self.search_progress=None;}
        p.scout=if !emergency && (workers>=13||army>0){scout}else{None};
        if !emergency&&army>=9 {
            let raid=w.enemies.values().filter(|e|e.worker&&!w.near_base(e.pos,20.0))
                .min_by(|a,b|threat_score(w,a.pos).cmp(&threat_score(w,b.pos))).map(|e|e.pos)
                .or(remembered);
            self.raid_goal=raid.filter(|x|threat_score(w,*x)<=6);
            p.harass=self.raid_goal;
        } else{self.raid_goal=None;}
        // Re-arming is a shared paid macro task, not an unbudgeted Actor skill.
        if w.count(Carrier)>0&&w.bank.minerals>=100{request(w,&mut p,Job::RearmCarrier,w.ready(Carrier),false);}
        // Stable priority buckets are strategy, not resource allocation. L2
        // still decides admission from shared current resources and grants.
        p.demands.sort_by_key(|d| match d.job {
            Job::Build(Pylon)=>0,
            Job::Build(Nexus) if w.count(Nexus)==0||income_recovery=>0,
            Job::Train(Probe) if workers<14=>1,
            Job::Build(Gateway) if gates==0=>1,
            Job::Train(Stalker)|Job::Warp(Stalker) if air>=2=>1,
            Job::Train(Zealot|Stalker)|Job::Warp(Zealot|Stalker) if emergency=>2,
            Job::Build(ShieldBattery|PhotonCannon) if emergency=>2,
            Job::Build(CyberneticsCore|Assimilator)=>3,
            Job::Train(Zealot|Stalker)|Job::Warp(Zealot|Stalker) if army<5=>4,
            Job::Research(Upgrade::WarpGate)|Job::MorphGate=>5,
            Job::Train(Probe)=>6,
            Job::Build(Nexus) if army>=5&&!emergency=>7,
            Job::Build(Gateway)=>8,
            Job::Train(Zealot|Stalker|Immortal)|Job::Warp(Zealot|Stalker)=>9,
            _=>10,
        });
        self.previous=p.phase;
        p
    }
}
