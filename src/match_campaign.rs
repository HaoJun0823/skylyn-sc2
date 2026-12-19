//! RC9 shared L0/L1 campaign interpretation.
//! Current visible pressure is not damage, vision, or command authority.
//! Mission deferral changes only L1 preferences; L2 remains the sole allocator.
use crate::match_ai::*;
use crate::match_intel::ScoutAdvice;
use std::collections::BTreeMap;

#[derive(Clone,Copy,Debug,Default)]
pub struct Cell { pub ground:u16,pub air:u16,pub support:u16 }
#[derive(Default,Debug)]
pub struct Control { cells:BTreeMap<(i32,i32),Cell> }
impl Control {
    const GRID:f32=4.0;
    fn key(p:Pos)->Option<(i32,i32)>{
        if !p.valid()||p.x>4096.0||p.y>4096.0{return None;}
        Some(((p.x/Self::GRID).floor() as i32,(p.y/Self::GRID).floor() as i32))
    }
    fn stamp(&mut self,p:Pos,radius:f32,mut add:impl FnMut(&mut Cell,Pos,f32)){
        let Some((x,y))=Self::key(p)else{return;};
        let span=(radius/Self::GRID).ceil() as i32+1;
        for dy in -span..=span{for dx in -span..=span{
            let (cx,cy)=(x+dx,y+dy);if cx<0||cy<0||cx>1024||cy>1024{continue;}
            let q=Pos{x:(cx as f32+0.5)*Self::GRID,y:(cy as f32+0.5)*Self::GRID};
            let d=p.dist(q);if d>radius{continue;}
            add(self.cells.entry((cx,cy)).or_default(),q,d);
        }}
    }
    pub fn observe(w:&World)->Self{
        let mut out=Self::default();
        for e in w.enemies.values().filter(|e|e.detail.armed){
            let range=|value:f32|if value.is_finite()&&value>0.0{value.min(18.0)}else{0.0};
            let mut g=range(e.detail.ground_range);let air=range(e.detail.air_range);
            // Synthetic/unknown weapon: low ground caution only, never
            // fabricate air capability. Native known anti-air-only stays so.
            if g==0.0&&air==0.0&&!e.detail.flying{g=2.0;}
            let radius=(g.max(air)+5.0).min(23.0);
            if g==0.0&&air==0.0{continue;}
            out.stamp(e.pos,radius,|c,q,d|{
                let pressure=|r:f32|if r<=0.0||d>r+5.0{0}else{((r+5.0-d)*3.0).ceil().clamp(1.0,80.0) as u16};
                let high=if !e.detail.flying&&w.terrain.relative_height(e.pos,q).map_or(false,|h|h>=6){5}else{0};
                let gp=pressure(g);c.ground=c.ground.saturating_add(if gp>0{gp+high}else{0});
                c.air=c.air.saturating_add(pressure(air));
            });
        }
        for a in w.own.values().filter(|a|a.ready&&a.kind.fighter()){
            out.stamp(a.pos,10.0,|c,_,d|{
                c.support=c.support.saturating_add((a.kind.force_weight().max(1) as f32*(1.0-d/12.0)).ceil() as u16);
            });
        }
        out
    }
    pub fn at(&self,p:Pos)->Cell{Self::key(p).and_then(|k|self.cells.get(&k).copied()).unwrap_or_default()}
    pub fn len(&self)->usize{self.cells.len()}
    pub fn risk(&self,p:Pos,flying:bool)->u32{let c=self.at(p);u32::from(if flying{c.air}else{c.ground})}
    pub fn path_risk(&self,path:&[Pos],flying:bool)->u32{
        path.iter().skip(1).fold(0u32,|sum,&q|sum.saturating_add(self.risk(q,flying)))
    }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum SpendPosture { #[default] Balanced,Growth,Technology,Reinforce,Recovery,Emergency }
#[derive(Clone,Copy,Debug,Default)]
pub struct CampaignPlan{
    pub cells:u32,pub local_threat:bool,pub emergency:bool,pub threatened_bases:u32,
    pub home_ground:u32,pub home_support:u32,pub expansion_ground:u32,pub scout_air_risk:u32,
    pub target_ground:u32,pub target_air:u32,pub target_support:u32,pub raid_ground:u32,pub raid_air:u32,
    pub target_deferred:bool,pub deferred_targets:u32,pub scout_deferred:bool,pub deferred_scouts:u32,
    pub scout_age:u64,pub posture:SpendPosture,pub defensive_fighters:u32,
}

#[derive(Default)]
pub struct MissionBook {
    blocked:Option<(Pos,u64)>,cooldowns:Vec<(Pos,u64)>,
    scout:Option<(ScoutAdvice,u64,u64,f32)>,scout_cooldowns:Vec<(Pos,u64)>,
    scout_feedback:Option<Vec<(Tag,Pos)>>,
}
impl MissionBook {
    pub fn expire(&mut self,frame:u64){
        self.cooldowns.retain(|(_,until)|frame<*until);
        self.scout_cooldowns.retain(|(_,until)|frame<*until);
    }
    pub fn target_available(&self,p:Pos)->bool{!self.cooldowns.iter().any(|(q,_)|q.dist(p)<12.0)}
    pub fn scout_available(&self,p:Pos)->bool{!self.scout_cooldowns.iter().any(|(q,_)|q.dist(p)<3.0)}
    pub fn target_count(&self)->u32{self.cooldowns.len() as u32}
    pub fn scout_count(&self)->u32{self.scout_cooldowns.len() as u32}
    fn defer(list:&mut Vec<(Pos,u64)>,p:Pos,until:u64){
        list.retain(|(q,_)|q.dist(p)>=3.0);
        if list.len()>=64{list.remove(0);}
        list.push((p,until));
    }
    // Only continuous current blocked-route evidence can defer a target.
    pub fn note_target(&mut self,frame:u64,target:Option<Pos>,blocked:bool)->bool{
        let Some(p)=target.filter(|_|blocked)else{self.blocked=None;return false;};
        if !self.target_available(p){self.blocked=None;return false;}
        let since=self.blocked.filter(|(q,_)|q.dist(p)<6.0).map_or(frame,|(_,s)|s);
        if frame.saturating_sub(since)>=448{
            Self::defer(&mut self.cooldowns,p,frame.saturating_add(1344));self.blocked=None;true
        }else{self.blocked=Some((p,since));false}
    }
    pub fn note_scout_delegation(&mut self,scouts:Vec<(Tag,Pos)>){self.scout_feedback=Some(scouts);}
    fn scout_distance(&self,w:&World,s:ScoutAdvice)->f32{
        let Some(p)=s.point else{return f32::INFINITY;};
        w.own.iter().filter(|(&tag,a)|a.ready&&(matches!(a.kind,Kind::Observer|Kind::HallucinatedPhoenix)||
            !s.air_required&&matches!(a.kind,Kind::Zealot|Kind::Probe))&&
            self.scout_feedback.as_ref().map_or(true,|actors|actors.iter().any(|(t,q)|*t==tag&&q.dist(p)<3.0)))
            .map(|(_,a)|a.pos.dist(p)).min_by(f32::total_cmp).unwrap_or(f32::INFINITY)
    }
    // Prior mission survives reprioritization while it makes progress,
    // but cannot monopolize the observation budget forever.
    pub fn review_scout(&mut self,w:&World)->(Option<ScoutAdvice>,bool){
        let Some((s,start,last,best))=self.scout else{return (None,false);};
        let Some(p)=s.point else{self.scout=None;return (None,false);};
        if w.visible_point(p){self.scout=None;return (None,false);}
        let d=self.scout_distance(w,s);
        let (last,best)=if d+3.0<best{(w.frame,d)}else{(last,best)};
        if w.frame.saturating_sub(last)>=672||w.frame.saturating_sub(start)>=1792{
            Self::defer(&mut self.scout_cooldowns,p,w.frame.saturating_add(896));self.scout=None;return (None,true);
        }
        self.scout=Some((s,start,last,best));(Some(s),false)
    }
    pub fn begin_scout(&mut self,w:&World,s:ScoutAdvice){
        if s.point.is_none(){self.scout=None;return;}
        if self.scout.map_or(false,|(old,_,_,_)|old.point.zip(s.point).map_or(false,|(a,b)|a.dist(b)<1.0)){return;}
        self.scout=Some((s,w.frame,w.frame,self.scout_distance(w,s)));
    }
    pub fn scout_age(&self,frame:u64)->u64{self.scout.map_or(0,|(_,t,_,_)|frame.saturating_sub(t))}
}

pub fn spend_posture(w:&World,p:&Plan,emergency:bool,local:bool,growth:bool)->SpendPosture{
    if emergency{return SpendPosture::Emergency;}
    if p.combat_recovery||p.economy_recovery{return SpendPosture::Recovery;}
    if local||w.ready_army()>=4&&p.visible_force>p.force.saturating_mul(2){return SpendPosture::Reinforce;}
    if growth&&p.expansion.is_some(){return SpendPosture::Growth;}
    if p.economy.investment.is_some()&&w.ready_army()>=8&&w.bases()>=2{return SpendPosture::Technology;}
    SpendPosture::Balanced
}


// Counts final L2 delegations, not commands, damage or completed missions.
// Each ready fighter is counted at most once in the actual per-Actor loop.
#[derive(Clone,Copy,Debug,Default)]
pub struct Delegation{
    pub fighters:u32,pub defense:u32,pub main:u32,pub raid:u32,pub scout_fighters:u32,pub other:u32,pub scout_actors:u32,
}
impl Delegation {
    pub fn note(&mut self,a:&Own,goal:Goal){
        if matches!(goal,Goal::Scout(_)|Goal::CreateScout(_)){self.scout_actors+=1;}
        if !a.ready||!a.kind.fighter(){return;}
        self.fighters+=1;
        match goal{
            Goal::Defend(_)=>self.defense+=1,
            Goal::Attack(_)|Goal::Rally(_)=>self.main+=1,
            Goal::Harass(_)=>self.raid+=1,
            Goal::Scout(_)|Goal::CreateScout(_)=>self.scout_fighters+=1,
            _=>self.other+=1,
        }
    }
}
