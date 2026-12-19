//! SC2-P05: bounded base defense; individual local policies, shared L2 claims.
//! No SDK handles, hidden observations, attack-move, or global target allocator.
use crate::economy::Pos;
use std::collections::{BTreeMap,BTreeSet};

pub const MAX_SITES: usize = 256;
pub(crate) const MAX_ATTEMPTS: usize = 256;
const ARRIVAL: f64 = 1.0;
// Association tolerance is deliberately smaller than arrival tolerance.
// Still an inference; identical human orders cannot be distinguished.
const ORDER_POINT_TOLERANCE: f64 = 0.125;
pub(crate) const PROGRESS: f64 = 0.25;

#[derive(Debug,Clone,Copy,PartialEq)]
pub enum Order { Idle, Move(Pos), Attack(u64), Hold, Other }
#[derive(Debug,Clone,Copy,PartialEq)]
pub enum Action { Move { point:Pos, toward:Option<u64> }, Attack(u64), Hold { rally:Option<Pos> } }
#[derive(Debug,Clone)]
pub struct Actor {
    pub pos:Pos,
    pub order:Order,
    pub move_available:Option<bool>,
    pub attack_available:Option<bool>,
    pub hold_available:Option<bool>,
    // L0 per-actor weapon compatibility and observed range.
    pub attackable:BTreeSet<u64>,
    pub in_range:BTreeSet<u64>,
}
#[derive(Debug,Clone,Copy)]
pub struct Enemy {
    pub pos:Pos,
    pub visible:bool,
    pub ground:bool,
    pub targetable:bool,
    pub hits:Option<u32>,
}
#[derive(Debug,Clone)]
pub struct Observation {
    pub frame:u64,
    pub actors:BTreeMap<u64,Actor>,
    pub enemies:BTreeMap<u64,Enemy>,
    // Currently visible, static pathable candidate endpoints, NOT routes.
    pub sites:Vec<Pos>,
}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Decision {
    pub id:u64,
    pub team:u64,
    pub fixed_base:u64,
    pub center:Pos,
    pub radius:f32,
    pub rally_min:f32,
    pub rally_max:f32,
    pub local_radius:f32,
    pub approach_step:f32,
    pub min_interval:u64,
    pub feedback_timeout:u64,
    pub deadline:u64,
}
/// Separate explicit grant: Move, target Attack and Hold for this task,
/// only from the already authorized Team, cumulative member cap.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Grant { pub task:u64, pub team:u64, pub max_members:u32 }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Block {
    InvalidDecision, Unauthorized, Stale, Inactive, BaseUnavailable,
    NoMembers, Deadline, UnknownAbility, AbilityUnavailable, ForeignOrder,
    NoSite, TargetUnavailable, OutsideScope, AwaitingFeedback,
    EffectUnconfirmed, AttemptLimit, SdkNotCalled, RecoveryBudget, RouteTimeout, PeerConflict, PeerTimeout,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Status { WaitingMembers, Running, Paused(Block), Cancelled }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum MemberStatus { Active, Paused(Block), Unavailable, Revoked, Released }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Effect { MovedCloser, Arrived, TargetHitsDecreased, StationaryObserved }
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Intent { pub(crate) task:u64, pub(crate) frame:u64, pub(crate) actor:u64, pub(crate) action:Action }
#[derive(Debug,Clone)]
pub struct Attempt {
    pub frame:u64,
    pub action:Action,
    pub sdk_returned:Option<bool>,
    pub matching_order_frame:Option<u64>,
    pub effect:Option<(u64,Effect)>,
    pub attribution:crate::production::Attribution,
    pub last_progress:u64,
    last_position:Pos,
    best_distance:Option<f64>,
    lowest_hits:Option<u32>,
}
/// Latest legal observation of a tag after its task claim ended.
/// This is not proof of identity continuity, order origin or cancellation.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ResidualKind { NotObserved, IdleObserved, MatchesLastCall, OtherOrder }
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct ResidualObservation {
    pub frame:u64,
    pub kind:ResidualKind,
    pub order:Option<Order>,
    pub pos:Option<Pos>,
}
#[derive(Debug,Clone)]
pub struct Member {
    pub status:MemberStatus,
    pub rally:Option<Pos>,
    pub target:Option<u64>,
    pub rallied_frame:Option<u64>,
    pub attempts:Vec<Attempt>,
    pub last_block:Option<Block>,
    pub last_observed_order:Option<(u64,Order)>,
    pub residual:Option<ResidualObservation>,
}
impl Default for Member {
    fn default()->Self {
        Self { status:MemberStatus::Active,rally:None,target:None,rallied_frame:None,
            attempts:Vec::new(),last_block:None,last_observed_order:None,residual:None }
    }
}

pub(crate) fn within(p:Pos,center:Pos,r:f32)->bool {
    p.valid() && center.valid() && p.distance2(center)<=f64::from(r).powi(2)
}
pub(crate) fn near(a:Pos,b:Pos)->bool { a.valid() && b.valid() && a.distance2(b)<=ARRIVAL.powi(2) }
pub(crate) fn same_order(a:Action,o:Order)->bool {
    match (a,o) {
        (Action::Move{point,..},Order::Move(p))=>point.valid() && p.valid() && point.distance2(p)<=ORDER_POINT_TOLERANCE.powi(2),
        (Action::Attack(a),Order::Attack(b))=>a==b,
        (Action::Hold{..},Order::Hold)=>true,
        _=>false,
    }
}
pub(crate) fn same_action(a:Action,b:Action)->bool {
    match (a,b) {
        (Action::Move{point:a,toward:x},Action::Move{point:b,toward:y})=>a==b && x==y,
        _=>a==b,
    }
}

// L0 read-only eligibility. No enemy memory enters this experiment.
// Acquisition is deliberately local; retention is wider so a target does not
// disappear from the plan merely because the unit has moved toward it.
fn retained_enemy(o:&Observation,d:&Decision,actor:u64,tag:u64)->bool {
    let Some(a)=o.actors.get(&actor) else {return false;};
    let Some(e)=o.enemies.get(&tag) else {return false;};
    tag!=0 && e.visible && e.ground && e.targetable && a.attackable.contains(&tag)
        && within(a.pos,d.center,d.radius)
        && within(e.pos,d.center,d.radius-1.0)
}
pub fn eligible_enemy(o:&Observation,d:&Decision,actor:u64,tag:u64)->bool {
    retained_enemy(o,d,actor,tag)
        && within(o.enemies[&tag].pos,o.actors[&actor].pos,d.local_radius)
}
fn site(o:&Observation,d:&Decision,p:Pos)->bool {
    within(p,d.center,d.radius-1.0) && o.sites.contains(&p)
}
fn rally_site(o:&Observation,d:&Decision,p:Pos)->bool {
    site(o,d,p) && within(p,d.center,d.rally_max)
        && p.distance2(d.center)>=f64::from(d.rally_min).powi(2)
}
fn approach_site(o:&Observation,d:&Decision,actor:u64,target:u64,p:Pos)->bool {
    if !retained_enemy(o,d,actor,target) || !site(o,d,p) {return false;}
    let a=o.actors[&actor].pos;
    let e=o.enemies[&target].pos;
    within(p,a,d.approach_step) && !near(p,a)
        && p.distance2(e).sqrt()+PROGRESS<a.distance2(e).sqrt()
}

// L3: one Actor chooses its own target. Peer intents are advisory
// only, not claims, orders, or a shared composite Actor.
fn choose_target(o:&Observation,d:&Decision,tag:u64,m:&Member,
    peers:&BTreeMap<u64,Member>)->Option<u64> {
    let a=o.actors.get(&tag)?;
    if let Some(t)=m.target.filter(|&t|retained_enemy(o,d,tag,t)) {
        if a.in_range.contains(&t) || !a.in_range.iter().any(|&other|eligible_enemy(o,d,tag,other)){
            return Some(t);
        }
    }
    o.enemies.iter().filter(|(&t,_)|eligible_enemy(o,d,tag,t))
        .map(|(&t,e)| {
            let focus=peers.iter().filter(|(&id,p)|id!=tag && p.status==MemberStatus::Active
                && p.target==Some(t)).count().min(2);
            let score=a.pos.distance2(e.pos).sqrt()
                +f64::from(e.hits.unwrap_or(200).min(500))*0.005
                -focus as f64*1.5
                -if a.in_range.contains(&t){2.0}else{0.0};
            (t,score)
        }).min_by(|a,b|a.1.total_cmp(&b.1).then_with(||a.0.cmp(&b.0))).map(|(t,_)|t)
}
fn choose_rally(o:&Observation,d:&Decision,tag:u64,m:&Member,
    peers:&BTreeMap<u64,Member>)->Option<Pos> {
    if let Some(p)=m.rally.filter(|&p|rally_site(o,d,p)){return Some(p);}
    let a=o.actors.get(&tag)?;
    o.sites.iter().copied().filter(|&p|rally_site(o,d,p))
        .map(|p|{
            let crowded=peers.iter().filter(|(&id,m)|id!=tag && m.status==MemberStatus::Active
                && m.rally.map_or(false,|q|p.distance2(q)<4.0)).count();
            (p,a.pos.distance2(p).sqrt()+crowded as f64*12.0)
        }).min_by(|a,b|a.1.total_cmp(&b.1).then_with(||a.0.x.total_cmp(&b.0.x))
            .then_with(||a.0.y.total_cmp(&b.0.y))).map(|(p,_)|p)
}


// Shared observation/attempt machinery. Both tasks use the same causal
// distinction and current-order/feedback boundary, not separate SDK paths.
pub(crate) fn observe_member(m:&mut Member,o:&Observation,a:&Actor){
    m.last_observed_order=Some((o.frame,a.order));
    let Some(last)=m.attempts.last_mut() else {return;};
    if last.sdk_returned!=Some(true) || o.frame<=last.frame{return;}
    if same_order(last.action,a.order){last.matching_order_frame=Some(o.frame);}
    let effect=match last.action {
        Action::Move{point,..}=>{
            let dist=a.pos.distance2(point).sqrt();
            if near(a.pos,point) {
                if last.effect.map(|(_,e)|e)!=Some(Effect::Arrived){Some(Effect::Arrived)}else{None}
            } else if last.best_distance.map_or(false,|v|dist+PROGRESS<v){
                last.best_distance=Some(dist);Some(Effect::MovedCloser)
            }else{None}
        }
        Action::Attack(t)=>{
            // Disappearance is not a kill; health reduction is
            // a world effect with UNCONFIRMED causal attribution.
            if let Some(h)=o.enemies.get(&t).filter(|e|e.visible && e.targetable).and_then(|e|e.hits){
                let reduced=last.lowest_hits.map_or(false,|v|h<v);
                last.lowest_hits=Some(last.lowest_hits.map_or(h,|v|v.min(h)));
                reduced.then_some(Effect::TargetHitsDecreased)
            }else{None}
        }
        Action::Hold{..}=>if a.order==Order::Hold && last.effect.is_none()
            && a.pos.distance2(last.last_position)<=PROGRESS.powi(2){
            Some(Effect::StationaryObserved)
        }else{None},
    };
    last.last_position=a.pos;
    if let Some(e)=effect {last.effect=Some((o.frame,e));last.last_progress=o.frame;}
}
pub(crate) fn append_attempt(m:&mut Member,o:&Observation,a:&Actor,i:Intent){
    m.last_observed_order=Some((o.frame,a.order));
    let (distance,hits)=match i.action{
        Action::Move{point,toward}=>{
            if toward.is_none(){m.rally=Some(point);}
            m.target=toward;
            (Some(a.pos.distance2(point).sqrt()),None)
        }
        Action::Attack(t)=>{m.target=Some(t);(None,o.enemies[&t].hits)}
        Action::Hold{rally}=>{
            m.target=None;
            if let Some(p)=rally{
                m.rally=Some(p);
                if m.rallied_frame.is_none(){m.rallied_frame=Some(i.frame);}
            }
            (None,None)
        }
    };
    m.attempts.push(Attempt{frame:i.frame,action:i.action,sdk_returned:None,
        matching_order_frame:None,effect:None,attribution:crate::production::Attribution::Unconfirmed,
        last_progress:i.frame,last_position:a.pos,best_distance:distance,lowest_hits:hits});
}
pub(crate) fn sample_member(m:&mut Member,o:&Observation,tag:u64){
    let (kind,order,pos)=match o.actors.get(&tag){
        None=>(ResidualKind::NotObserved,None,None),
        Some(a)=>{
            let kind=if a.order==Order::Idle{ResidualKind::IdleObserved}
            else if m.attempts.last().map_or(false,|l|l.sdk_returned==Some(true) && same_order(l.action,a.order)){
                ResidualKind::MatchesLastCall
            }else{ResidualKind::OtherOrder};
            (kind,Some(a.order),Some(a.pos))
        }
    };
    m.residual=Some(ResidualObservation{frame:o.frame,kind,order,pos});
}
pub(crate) fn feedback_check(m:&Member,a:&Actor,frame:u64,action:Action,available:Option<bool>,
    unsafe_old:bool,min_interval:u64,feedback_timeout:u64)->Result<bool,Block>{
    let last=m.attempts.last();
    let matching=last.map_or(false,|l|l.sdk_returned==Some(true) && same_order(l.action,a.order));
    if a.order!=Order::Idle && !matching{return Err(Block::ForeignOrder);}
    // Already holding/moving/attacking as intended: no duplicate.
    if let Some(l)=last{
        if matching && same_action(l.action,action){
            if matches!(action,Action::Hold{..}) && l.effect.is_some(){return Ok(false);}
            if frame.saturating_sub(l.last_progress)>=feedback_timeout{
                return Err(Block::EffectUnconfirmed);
            }
            return Ok(false);
        }
        if !unsafe_old && frame.saturating_sub(l.frame)<min_interval{return Err(Block::AwaitingFeedback);}
        // An idle actor after a call may not have received the order
        // yet. Never repeatedly submit the same unresolved intent.
        if !unsafe_old && a.order==Order::Idle && l.sdk_returned==Some(true)
            && l.effect.is_none(){
            return Err(if frame.saturating_sub(l.frame)>=feedback_timeout{
                Block::EffectUnconfirmed
            }else{Block::AwaitingFeedback});
        }
        if l.frame==frame{return Err(Block::AwaitingFeedback);}
    }
    if m.attempts.len()>=MAX_ATTEMPTS{return Err(Block::AttemptLimit);}
    match available{
        None=>Err(Block::UnknownAbility),
        Some(false)=>Err(Block::AbilityUnavailable),
        Some(true)=>Ok(true),
    }
}

pub struct Defense {
    decision:Decision,
    grant:Grant,
    status:Status,
    frame:u64,
    members:BTreeMap<u64,Member>,
    pub base_last_ready:Option<u64>,
}
impl Defense {
    pub(crate) fn new(d:Decision,g:Grant,frame:u64)->Result<Self,Block>{
        if d.id==0 || d.team==0 || d.fixed_base==0 || d.id==d.team || !d.center.valid()
            || ![d.radius,d.rally_min,d.rally_max,d.local_radius,d.approach_step].iter()
                .all(|v|v.is_finite() && *v>0.0)
            || d.radius>32.0 || d.rally_min>=d.rally_max || d.rally_max>=d.radius-1.0
            || d.local_radius>d.radius || d.approach_step>d.local_radius
            || d.min_interval==0 || d.feedback_timeout<=d.min_interval || d.deadline<=frame {
            return Err(Block::InvalidDecision);
        }
        if g.task!=d.id || g.team!=d.team || g.max_members==0 || g.max_members>16 {
            return Err(Block::Unauthorized);
        }
        Ok(Self{decision:d,grant:g,status:Status::WaitingMembers,frame,members:BTreeMap::new(),
            base_last_ready:None})
    }
    pub fn decision(&self)->Decision{self.decision}
    pub fn status(&self)->Status{self.status}
    pub fn members(&self)->&BTreeMap<u64,Member>{&self.members}
    pub fn active(&self,tag:u64)->bool{
        self.status==Status::Running && self.members.get(&tag).map_or(false,|m|m.status==MemberStatus::Active)
    }
    pub(crate) fn assign(&mut self,tag:u64)->bool{
        if !matches!(self.status,Status::WaitingMembers|Status::Running)
            || tag==0 || self.members.contains_key(&tag) || self.members.len()>=self.grant.max_members as usize {
            return false;
        }
        self.members.insert(tag,Member::default());
        self.status=Status::Running;
        true
    }
    pub(crate) fn revoke(&mut self,tag:u64,lost:bool){
        if let Some(m)=self.members.get_mut(&tag){
            m.status=if lost{MemberStatus::Unavailable}else{MemberStatus::Revoked};
        }
    }
    pub(crate) fn pause(&mut self,reason:Block){
        if matches!(self.status,Status::WaitingMembers|Status::Running){
            self.status=Status::Paused(reason);
            for m in self.members.values_mut().filter(|m|m.status==MemberStatus::Active){
                m.status=MemberStatus::Paused(reason);
            }
        }
    }
    pub(crate) fn cancel(&mut self){
        self.status=Status::Cancelled;
        for m in self.members.values_mut().filter(|m|m.status==MemberStatus::Active){
            m.status=MemberStatus::Released;
        }
    }
    pub(crate) fn settle_members(&mut self,production_active:bool){
        if !self.members.values().any(|m|m.status==MemberStatus::Active)
            && (!production_active || self.members.len()>=self.grant.max_members as usize){
            self.pause(Block::NoMembers);
        }
    }
    fn sample_inactive(&mut self,o:&Observation){
        for (&tag,m) in &mut self.members{
            if m.status==MemberStatus::Active{continue;}
            sample_member(m,o,tag);
        }
    }
    pub(crate) fn observe(&mut self,o:&Observation,base:Option<(u64,Pos)>){
        self.frame=o.frame;
        if !matches!(self.status,Status::WaitingMembers|Status::Running){
            self.sample_inactive(o);return;
        }
        let d=self.decision;
        if !matches!(base,Some((tag,p)) if tag==d.fixed_base && near(p,d.center)){
            self.pause(Block::BaseUnavailable);self.sample_inactive(o);return;
        }
        self.base_last_ready=Some(o.frame);
        // Preserve later world evidence before closing the time window.
        for (&tag,m) in &mut self.members {
            if m.status!=MemberStatus::Active{continue;}
            let Some(a)=o.actors.get(&tag) else {
                m.status=MemberStatus::Unavailable;continue;
            };
            if m.rally.map_or(false,|p|near(p,a.pos)) && m.rallied_frame.is_none(){
                m.rallied_frame=Some(o.frame);
            }
            observe_member(m,o,a);
        }
        if o.frame>=d.deadline{self.pause(Block::Deadline);}
        self.sample_inactive(o);
    }

    // Shared L3/L4 current-order boundary. Never overwrite an unknown
    // or foreign native order. A matching order is only association.
    fn check(&self,o:&Observation,tag:u64,action:Action)->Result<bool,Block>{
        if o.frame!=self.frame{return Err(Block::Stale);}
        if !self.active(tag){return Err(Block::Inactive);}
        let d=&self.decision;
        if o.frame>=d.deadline{return Err(Block::Deadline);}
        let m=&self.members[&tag];
        let a=o.actors.get(&tag).ok_or(Block::Unauthorized)?;
        if !a.pos.valid(){return Err(Block::OutsideScope);}
        let last=m.attempts.last();
        let matching=last.map_or(false,|l|l.sdk_returned==Some(true) && same_order(l.action,a.order));
        if a.order!=Order::Idle && !matching{return Err(Block::ForeignOrder);}
        let unsafe_old=matching && match a.order {
            Order::Attack(t)=>!eligible_enemy(o,d,tag,t) || !a.in_range.contains(&t),
            Order::Move(_)=>last.map_or(false,|l|match l.action{
                Action::Move{point,toward}=>!site(o,d,point) || toward.map_or(false,|t|!eligible_enemy(o,d,tag,t)),
                _=>false,
            }),
            _=>false,
        };
        let available=match action{
            Action::Move{point,toward:None}=>{
                if !rally_site(o,d,point){return Err(Block::NoSite);}
                a.move_available
            }
            Action::Move{point,toward:Some(t)}=>{
                if !approach_site(o,d,tag,t,point){return Err(Block::TargetUnavailable);}
                a.move_available
            }
            Action::Attack(t)=>{
                if !eligible_enemy(o,d,tag,t) || !a.in_range.contains(&t){return Err(Block::TargetUnavailable);}
                a.attack_available
            }
            Action::Hold{rally}=>{
                if rally.map_or(false,|p|!rally_site(o,d,p) || !near(a.pos,p)){return Err(Block::NoSite);}
                a.hold_available
            },
        };
        feedback_check(m,a,o.frame,action,available,unsafe_old,d.min_interval,d.feedback_timeout)
    }

    pub(crate) fn propose(&self,o:&Observation,tag:u64)->Result<Option<Intent>,Block>{
        if !self.active(tag){return Err(Block::Inactive);}
        let d=&self.decision;
        let a=o.actors.get(&tag).ok_or(Block::Unauthorized)?;
        let m=&self.members[&tag];
        let target=choose_target(o,d,tag,m,&self.members);
        let approach=target.and_then(|t|o.sites.iter().copied()
            .filter(|&p|approach_site(o,d,tag,t,p))
            .min_by(|a,b|a.distance2(o.enemies[&t].pos).total_cmp(&b.distance2(o.enemies[&t].pos))
                .then_with(||a.x.total_cmp(&b.x)).then_with(||a.y.total_cmp(&b.y)))
            .map(|point|Action::Move{point,toward:Some(t)}));
        let action=if let Some(t)=target.filter(|t|a.in_range.contains(t)){
            Action::Attack(t)
        }else if let Some(action)=m.attempts.last().filter(|l|l.sdk_returned==Some(true)
            && same_order(l.action,a.order)).and_then(|l|match l.action{
                Action::Move{point,toward:Some(t)} if target==Some(t) && approach_site(o,d,tag,t,point)=>Some(l.action),
                _=>None,
            }).or(approach){
            action
        }else if let Some(point)=choose_rally(o,d,tag,m,&self.members){
            if near(a.pos,point){Action::Hold{rally:Some(point)}}else{Action::Move{point,toward:None}}
        }else{Action::Hold{rally:None}};
        // Hold is the conservative fallback if a currently associated
        // attack/approach is no longer safe and no new site is available.
        match self.check(o,tag,action){
            Ok(true)=>Ok(Some(Intent{task:d.id,frame:o.frame,actor:tag,action})),
            Ok(false)=>Ok(None),
            Err(Block::UnknownAbility|Block::AbilityUnavailable)
                if m.attempts.last().map_or(false,|l|l.sdk_returned==Some(true) && same_order(l.action,a.order)
                    && match l.action{
                        Action::Attack(t)=>!eligible_enemy(o,d,tag,t) || !a.in_range.contains(&t),
                        Action::Move{point,toward}=>!site(o,d,point) || toward.map_or(false,|t|!eligible_enemy(o,d,tag,t)),
                        _=>false,
                    })=>{
                let action=Action::Hold{rally:None};
                if self.check(o,tag,action)?{Ok(Some(Intent{task:d.id,frame:o.frame,actor:tag,action}))}else{Ok(None)}
            }
            Err(block)=>Err(block),
        }
    }
    pub(crate) fn admit(&mut self,o:&Observation,i:Intent)->Result<(),Block>{
        if i.task!=self.decision.id || i.frame!=self.frame || i.frame!=o.frame{return Err(Block::Stale);}
        if !self.check(o,i.actor,i.action)?{return Err(Block::AwaitingFeedback);}
        let a=&o.actors[&i.actor];
        let m=self.members.get_mut(&i.actor).ok_or(Block::Unauthorized)?;
        append_attempt(m,o,a,i);
        Ok(())
    }
    pub(crate) fn record_call(&mut self,i:Intent,called:bool){
        if let Some(m)=self.members.get_mut(&i.actor){
            if let Some(a)=m.attempts.last_mut().filter(|a|a.frame==i.frame && a.action==i.action){
                a.sdk_returned=Some(called);
                if !called{m.last_block=Some(Block::SdkNotCalled);m.status=MemberStatus::Paused(Block::SdkNotCalled);}
            }
        }
    }
    pub(crate) fn record_block(&mut self,tag:u64,block:Option<Block>){
        if let Some(m)=self.members.get_mut(&tag){
            m.last_block=block;
            if matches!(block,Some(Block::EffectUnconfirmed|Block::AttemptLimit)){
                m.status=MemberStatus::Paused(block.unwrap());
            }
        }
    }
}


#[cfg(test)]
mod tests{
    use super::*;
    fn p(x:f32,y:f32)->Pos{Pos{x,y}}
    fn d()->Decision{Decision{id:7,team:6,fixed_base:9,center:p(0.0,0.0),radius:14.0,
        rally_min:4.0,rally_max:8.0,local_radius:8.0,approach_step:4.0,
        min_interval:2,feedback_timeout:20,deadline:100}}
    fn obs(frame:u64)->Observation{
        Observation{frame,actors:BTreeMap::from([(40,Actor{pos:p(4.0,0.0),order:Order::Idle,
            move_available:Some(true),attack_available:Some(true),hold_available:Some(true),
            attackable:BTreeSet::from([80]),in_range:BTreeSet::from([80])})]),
            enemies:BTreeMap::from([(80,Enemy{pos:p(5.0,0.0),visible:true,ground:true,targetable:true,hits:Some(50)})]),
            sites:vec![p(4.0,0.0),p(6.0,0.0),p(8.0,0.0)]}
    }
    fn start()->Defense{
        let mut f=Defense::new(d(),Grant{task:7,team:6,max_members:2},0).unwrap();
        assert!(f.assign(40));f
    }
    #[test]
    fn stale_intent_is_rejected(){
        let mut f=start();let o=obs(1);f.observe(&o,Some((9,p(0.0,0.0))));
        let i=f.propose(&o,40).unwrap().unwrap();
        let o=obs(2);f.observe(&o,Some((9,p(0.0,0.0))));
        assert_eq!(f.admit(&o,i),Err(Block::Stale));
        assert!(f.members()[&40].attempts.is_empty());
    }
    #[test]
    fn revoked_actor_cannot_admit_previous_intent(){
        let mut f=start();let o=obs(1);f.observe(&o,Some((9,p(0.0,0.0))));
        let i=f.propose(&o,40).unwrap().unwrap();f.revoke(40,false);
        assert_eq!(f.admit(&o,i),Err(Block::Inactive));
    }
    #[test]
    fn l4_rechecks_target_visibility_and_range(){
        let mut f=start();let mut o=obs(1);f.observe(&o,Some((9,p(0.0,0.0))));
        let i=f.propose(&o,40).unwrap().unwrap();
        o.enemies.get_mut(&80).unwrap().visible=false;
        assert_eq!(f.admit(&o,i),Err(Block::TargetUnavailable));
        o.enemies.get_mut(&80).unwrap().visible=true;o.actors.get_mut(&40).unwrap().in_range.clear();
        assert_eq!(f.admit(&o,i),Err(Block::TargetUnavailable));
    }
    #[test]
    fn forged_move_outside_scope_rejected(){
        let mut f=start();let mut o=obs(1);o.sites.push(p(30.0,0.0));f.observe(&o,Some((9,p(0.0,0.0))));
        let i=Intent{task:7,frame:1,actor:40,action:Action::Move{point:p(30.0,0.0),toward:None}};
        assert_eq!(f.admit(&o,i),Err(Block::NoSite));
    }
    #[test]
    fn same_frame_admission_is_single_and_sdk_return_is_not_effect(){
        let mut f=start();let o=obs(1);f.observe(&o,Some((9,p(0.0,0.0))));
        let i=f.propose(&o,40).unwrap().unwrap();f.admit(&o,i).unwrap();f.record_call(i,true);
        assert_eq!(f.admit(&o,i),Err(Block::AwaitingFeedback));
        assert_eq!(f.members()[&40].attempts[0].effect,None);
        assert_eq!(f.members()[&40].attempts[0].matching_order_frame,None);
    }
    #[test]
    fn approach_retains_visible_target_after_it_leaves_local_acquisition_radius(){
        let mut f=start();
        let mut first=obs(1);
        let actor=first.actors.get_mut(&40).unwrap();
        actor.pos=p(0.0,0.0);
        actor.in_range.clear();
        first.enemies.get_mut(&80).unwrap().pos=p(7.0,0.0);
        first.sites=vec![p(4.0,0.0),p(8.0,0.0)];
        f.observe(&first,Some((9,p(0.0,0.0))));
        let intent=f.propose(&first,40).unwrap().unwrap();
        assert!(matches!(intent.action,Action::Move{toward:Some(80),..}));
        f.admit(&first,intent).unwrap();
        f.record_call(intent,true);

        // The Zealot has advanced; the visible enemy remains in the delegated
        // defense area but is now outside the 8-unit acquisition radius.
        let mut second=obs(2);
        let actor=second.actors.get_mut(&40).unwrap();
        actor.pos=p(4.0,0.0);
        actor.order=Order::Move(p(4.0,0.0));
        actor.in_range.clear();
        second.enemies.get_mut(&80).unwrap().pos=p(13.0,0.0);
        second.sites=vec![p(8.0,0.0),p(10.0,0.0)];
        f.observe(&second,Some((9,p(0.0,0.0))));
        let next=f.propose(&second,40).unwrap().unwrap();
        assert!(matches!(next.action,Action::Move{toward:Some(80),..}));
    }

    #[test]
    fn actor_outside_scope_cannot_attack_even_if_range_reported(){
        let mut f=start();let mut o=obs(1);o.actors.get_mut(&40).unwrap().pos=p(15.0,0.0);
        o.enemies.get_mut(&80).unwrap().pos=p(12.5,0.0);
        f.observe(&o,Some((9,p(0.0,0.0))));
        let i=f.propose(&o,40).unwrap().unwrap();
        assert!(matches!(i.action,Action::Move{toward:None,..}));
    }
    #[test]
    fn unsafe_associated_attack_can_fall_back_to_hold_when_move_unavailable(){
        let mut f=start();let o=obs(1);f.observe(&o,Some((9,p(0.0,0.0))));
        let i=f.propose(&o,40).unwrap().unwrap();f.admit(&o,i).unwrap();f.record_call(i,true);
        let mut o=obs(2);let a=o.actors.get_mut(&40).unwrap();
        a.order=Order::Attack(80);a.in_range.clear();a.move_available=Some(false);
        o.enemies.get_mut(&80).unwrap().pos=p(10.0,0.0);
        f.observe(&o,Some((9,p(0.0,0.0))));
        assert_eq!(f.propose(&o,40).unwrap().unwrap().action,Action::Hold{rally:None});
    }
}
