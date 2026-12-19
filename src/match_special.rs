//! L2 coordination of special Actor capabilities in the standard match.
//! No host handles. Roles are exclusive, bounded, and based on observed facts.
use crate::match_ai::*;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Copy,Debug)]
struct Rescue { passenger:Tag, started:u64 }
#[derive(Clone,Debug)]
struct Recall { caster:Tag, point:Pos, origin:Pos, members:BTreeSet<Tag>, started:u64, submitted:bool }
#[derive(Default)]
pub struct SpecialCoordinator {
    rescues:BTreeMap<Tag,Rescue>,
    retry:BTreeMap<Tag,u64>,
    recall:Option<Recall>,
    recall_retry_until:u64, halluc_retry_until:u64,
    // Last known transient age is an estimate, not the game's exact lifetime.
    births:BTreeMap<Tag,u64>,
}
pub fn safe_area(w:&World,p:Pos,r:f32)->bool {
    p.valid()&&!w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(p)<r)
}
pub fn safe_base(w:&World,from:Pos)->Option<Pos>{
    w.own.values().filter(|a|a.kind==Kind::Nexus&&a.ready&&safe_area(w,a.pos,13.0))
        .min_by(|a,b|from.dist(a.pos).total_cmp(&from.dist(b.pos))).map(|a|a.pos)
}
pub fn endangered(a:&Own)->bool {
    a.shield_fraction.map_or(false,|s|s<0.35)&&a.detail.health.map_or(false,|h|h<0.8)&&!a.detail.threats.is_empty()
}
pub fn boardable(a:&Own)->bool {
    a.ready&&a.kind.army()&&!a.kind.temporary()&&!a.detail.flying&&a.detail.cargo_size>0
        && !matches!(a.order,Order::Macro(..)|Order::Casting(_))
}
pub fn safe_nova_point(w:&World,at:Pos,orb:Tag)->bool {
    // Nova splash is ground-only. Ignore the moving projectile itself and
    // harmless temporary entities, not real allied combatants.
    at.valid()&&!w.own.iter().any(|(&t,a)|t!=orb&&a.ready&&!a.detail.flying&&!a.kind.temporary()&&a.pos.dist(at)<3.4)
}
pub fn nova_destination(w:&World,tag:Tag,a:&Own)->Option<Pos>{
    w.enemies.values().filter(|e|!e.detail.flying&&a.pos.dist(e.pos)<8.0&&safe_nova_point(w,e.pos,tag))
        .max_by(|x,y|{
            let score=|p:Pos|w.enemies.values().filter(|e|!e.detail.flying&&e.pos.dist(p)<2.8).count();
            score(x.pos).cmp(&score(y.pos)).then_with(||a.pos.dist(y.pos).total_cmp(&a.pos.dist(x.pos)))
        }).map(|e|e.pos)
        .or_else(||{
            // No safe enemy cluster: steer the temporary projectile away from
            // our own units rather than rolling it back through the army.
            let mut points=vec![];
            for i in 0..12 {let angle=i as f32*std::f32::consts::TAU/12.0;
                points.push(Pos{x:a.pos.x+4.0*angle.cos(),y:a.pos.y+4.0*angle.sin()});}
            points.into_iter().filter(|p|safe_nova_point(w,*p,tag))
                .max_by(|x,y|{
                    let clearance=|p:Pos|w.own.values().filter(|u|!u.detail.flying&&!u.kind.temporary()).map(|u|p.dist(u.pos))
                        .min_by(|a,b|a.total_cmp(b)).unwrap_or(100.0);
                    clearance(*x).total_cmp(&clearance(*y))
                })
        })
}
impl SpecialCoordinator {
    pub fn reserved_for_macro(&self)->BTreeSet<Tag>{
        let mut out=BTreeSet::new();
        for (&prism,r) in &self.rescues{out.insert(prism);out.insert(r.passenger);}
        if let Some(r)=&self.recall{out.insert(r.caster);out.extend(r.members.iter().copied());}
        out
    }
    pub fn note_call(&mut self,actor:Tag,skill:Skill,called:bool,frame:u64){
        if skill==Skill::HallucinatePhoenix {self.halluc_retry_until=frame.saturating_add(if called{224}else{112});}
        if skill==Skill::MassRecall {
            if let Some(r)=self.recall.as_mut().filter(|r|r.caster==actor) {
                r.submitted=called;
                if !called {self.recall_retry_until=frame.saturating_add(224);self.recall=None;}
            }
        }
    }
    pub fn coordinate(&mut self,w:&World,p:&Plan,used:&BTreeSet<Tag>,roles:&mut BTreeMap<Tag,Goal>){
        self.births.retain(|tag,_|w.own.get(tag).map_or(false,|a|a.kind.temporary()));
        self.retry.retain(|tag,until|w.own.contains_key(tag)&&w.frame<*until);
        for (&tag,a) in &w.own {if a.kind.temporary(){self.births.entry(tag).or_insert(w.frame);}}
        let mut claimed=BTreeSet::new();
        // Cargo is actual host passenger identity, not a missing-unit guess.
        let mut expired=Vec::new();
        for (&prism,rescue) in &self.rescues {
            let active=w.own.get(&prism).map_or(false,|a|a.kind==Kind::WarpPrism&&a.ready);
            let passenger=w.own.get(&rescue.passenger).map_or(false,boardable);
            if !active||!passenger||w.frame.saturating_sub(rescue.started)>224||used.contains(&rescue.passenger){
                expired.push(prism);
            }
        }
        for tag in expired {self.rescues.remove(&tag);self.retry.insert(tag,w.frame.saturating_add(112));}
        for (&tag,prism) in &w.own {
            if prism.kind!=Kind::WarpPrism||!prism.ready{continue;}
            let safe=safe_base(w,prism.pos);
            if !prism.detail.cargo.is_empty() {
                self.rescues.remove(&tag);
                if let Some(drop)=safe {if !used.contains(&tag){roles.insert(tag,Goal::Evacuate(None,drop));}claimed.insert(tag);}
                else {if !used.contains(&tag){roles.insert(tag,Goal::Retreat(w.home));}claimed.insert(tag);}
                continue;
            }
            let Some(drop)=safe else{self.rescues.remove(&tag);continue;};
            if let Some(r)=self.rescues.get(&tag) {
                if !claimed.contains(&r.passenger) {
                    if !used.contains(&tag){roles.insert(tag,Goal::Evacuate(Some(r.passenger),drop));}
                    roles.insert(r.passenger,Goal::Board(tag));claimed.insert(tag);claimed.insert(r.passenger);
                    continue;
                }
            }
            if used.contains(&tag)||self.retry.contains_key(&tag)||prism.detail.cargo_free()==0||endangered(prism)||
                !(prism.detail.skills.contains(&Skill::PrismLoad)||prism.detail.stationary_mode&&prism.detail.skills.contains(&Skill::PrismTransport)) {continue;}
            let candidate=w.own.iter().filter(|(&t,a)|t!=tag&&!used.contains(&t)&&!claimed.contains(&t)&&
                !self.rescues.values().any(|r|r.passenger==t)&&boardable(a)&&endangered(a)&&
                a.detail.cargo_size<=prism.detail.cargo_free()&&a.pos.dist(prism.pos)<9.0)
                .min_by(|(_,a),(_,b)|a.detail.health.unwrap_or(1.0).total_cmp(&b.detail.health.unwrap_or(1.0))
                    .then_with(||a.pos.dist(prism.pos).total_cmp(&b.pos.dist(prism.pos)))).map(|(&t,_)|t);
            if let Some(t)=candidate {
                self.rescues.insert(tag,Rescue{passenger:t,started:w.frame});
                roles.insert(tag,Goal::Evacuate(Some(t),drop));roles.insert(t,Goal::Board(tag));
                claimed.insert(tag);claimed.insert(t);
            }
        }
        // Recall is L2 group coordination in response to an L1 retreat, not
        // an independently chosen global strategy by a caster.
        if let Some(r)=&self.recall {
            let arrived=r.members.iter().filter(|t|w.own.get(*t).map_or(false,|a|a.pos.dist(r.origin)<9.0&&a.pos.dist(r.point)>10.0)).count();
            let elapsed=w.frame.saturating_sub(r.started);
            if !matches!(p.army,Goal::Retreat(_))&&!r.submitted||arrived>=2||elapsed>160||
                !w.own.contains_key(&r.caster)||(!r.submitted&&used.contains(&r.caster)){
                self.recall=None;self.recall_retry_until=w.frame.saturating_add(224);
            }
        }
        if self.recall.is_none()&&w.frame>=self.recall_retry_until&&matches!(p.army,Goal::Retreat(_)){
            let casters:Vec<_>=w.own.iter().filter(|(&t,a)|!used.contains(&t)&&!claimed.contains(&t)&&a.ready&&
                matches!(a.kind,Kind::Nexus|Kind::Mothership)&&a.detail.skills.contains(&Skill::MassRecall)&&safe_area(w,a.pos,13.0)).collect();
            let candidates:Vec<_>=w.own.iter().filter(|(&t,a)|!used.contains(&t)&&!claimed.contains(&t)&&a.ready&&a.kind.army()&&
                a.kind!=Kind::WarpPrism&&!a.kind.temporary()&&w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(a.pos)<12.0)).collect();
            let mut best:Option<(usize,Tag,Pos,Pos,BTreeSet<Tag>)>=None;
            for (&caster,a) in casters {
                for (_,center) in &candidates {
                    if a.pos.dist(center.pos)<24.0{continue;}
                    let members:BTreeSet<_>=candidates.iter().filter(|(&t,b)|t!=caster&&b.pos.dist(center.pos)<2.5).map(|(&t,_)|t).collect();
                    if members.len()>=3&&best.as_ref().map_or(true,|old|members.len()>old.0){
                        best=Some((members.len(),caster,center.pos,a.pos,members));
                    }
                }
            }
            if let Some((_,caster,point,origin,members))=best{
                self.recall=Some(Recall{caster,point,origin,members,started:w.frame,submitted:false});
            }
        }
        if let Some(r)=&self.recall {
            if !used.contains(&r.caster)&&!claimed.contains(&r.caster){roles.insert(r.caster,Goal::Recall(r.point));claimed.insert(r.caster);}
            for &tag in &r.members {
                if w.own.contains_key(&tag)&&!used.contains(&tag)&&!claimed.contains(&tag) {
                    roles.insert(tag,Goal::RecallWait(r.point));claimed.insert(tag);
                }
            }
        }
        // Temporary actors never enter permanent army/production accounting.
        // No claim is made about a creator's identity if native data lacks it.
        for (&tag,a) in &w.own {
            if !a.kind.temporary()||!a.ready||used.contains(&tag){continue;}
            let age=w.frame.saturating_sub(self.births[&tag]);
            let role=match a.kind {
                Kind::HallucinatedPhoenix=>Goal::Scout(p.scout.or_else(||w.start_points.first().copied()).unwrap_or(w.home)),
                Kind::NovaOrb=>Goal::NovaControl(nova_destination(w,tag,a).unwrap_or(a.pos)),
                Kind::Shade=>{
                    let target=match p.army{Goal::Attack(q)|Goal::Harass(q)=>p.harass.unwrap_or(q),_=>w.home};
                    if !safe_area(w,a.pos,6.0)||!matches!(p.army,Goal::Attack(_)|Goal::Harass(_))||
                        (age>120&&a.pos.dist(target)>8.0) {
                        Goal::CancelTransfer
                    }else{Goal::ShadeControl(target)}
                },
                _=>continue,
            };
            roles.insert(tag,role);
        }
        if w.own.values().any(|a|a.kind==Kind::HallucinatedPhoenix&&a.ready) {
            // Real scouts no longer need to be diverted solely for distant vision.
            if !p.expansion.map_or(false,|x|p.scout.map_or(false,|s|s.dist(x)<4.0)) {
                roles.retain(|tag,g|!matches!(g,Goal::Scout(_))||w.own.get(tag).map_or(false,|a|a.kind==Kind::HallucinatedPhoenix));
            }
        } else if let Some(scout)=p.scout.filter(|x|!w.near_base(*x,16.0)) {
            if w.frame>=self.halluc_retry_until&&!w.own.values().any(|a|a.kind==Kind::Observer&&a.ready) {
                // Delegate vision-generation to a single actual sentry.
                if let Some((&tag,_))=w.own.iter().filter(|(&t,a)|!used.contains(&t)&&!claimed.contains(&t)&&!roles.contains_key(&t)&&a.ready&&a.kind==Kind::Sentry&&
                    a.detail.skills.contains(&Skill::HallucinatePhoenix)&&!endangered(a)&&safe_area(w,a.pos,10.0))
                    .min_by(|(_,a),(_,b)|a.pos.dist(scout).total_cmp(&b.pos.dist(scout))){
                    roles.insert(tag,Goal::CreateScout(scout));
                }
            }
        }
    }
}
