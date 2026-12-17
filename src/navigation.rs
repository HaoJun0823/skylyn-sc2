//! Alpha 13.1 local recovery. Finite two-hop endpoint lookahead over one
//! legal observation. Edges are distance hypotheses, NOT native paths.
use crate::{combat as f,economy::Pos,operation::{Decision,Phase}};

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Policy {
    pub task:u64,pub team:u64,
    /// Cumulative admitted recovery calls, per Actor per outbound/return leg.
    pub max_attempts:u32,
    /// Maximum increase in goal distance at the first hop.
    pub max_backtrack:f32,
}
impl Policy {
    pub fn valid(&self,d:&Decision)->bool{
        self.task==d.id && self.team==d.team && (1..=4).contains(&self.max_attempts)
            && self.max_backtrack.is_finite() && self.max_backtrack>=0.0
            && self.max_backtrack<=d.step
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Trigger {NoRoute,Stalled}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Plan{
    pub trigger:Trigger,pub via:Pos,pub lookahead:Pos,
    /// Only a stalled, previously returned Move may be replaced as unresolved.
    pub prior_frame:Option<u64>,pub blocked:Option<Pos>,
}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Record{pub frame:u64,pub phase:Phase,pub plan:Plan}
pub fn same_leg(a:Phase,b:Phase)->bool{
    (a==Phase::Returning)==(b==Phase::Returning)
}
pub(crate) fn goal(d:&Decision,phase:Phase)->Option<(Pos,f32)>{
    match phase{
        Phase::Advancing=>Some((d.objective,d.objective_radius)),
        Phase::Returning=>Some((d.home,d.home_radius)),
        _=>None,
    }
}
pub(crate) fn excluded(history:&[Record],phase:Phase,p:Pos)->bool{
    history.iter().filter(|r|same_leg(r.phase,phase)).any(|r|
        f::near(r.plan.via,p) || r.plan.blocked.map_or(false,|b|f::near(b,p)))
}
/// Shared L0/L4 checks: both candidate endpoints are currently visible and
/// static-pathable, local, within the fixed corridor. The second endpoint
/// is evidence for bounded lookahead, not a second command.
pub fn geometry(d:&Decision,policy:Policy,phase:Phase,o:&f::Observation,actor:u64,plan:Plan)
    ->Result<Option<bool>,f::Block>{
    geometry_inner(d,policy,phase,o,actor,plan,true)
}
fn geometry_inner(d:&Decision,policy:Policy,phase:Phase,o:&f::Observation,actor:u64,plan:Plan,verify_sites:bool)
    ->Result<Option<bool>,f::Block>{
    if !policy.valid(d){return Err(f::Block::InvalidDecision);}
    let (goal,radius)=goal(d,phase).ok_or(f::Block::Inactive)?;
    let a=o.actors.get(&actor).ok_or(f::Block::Unauthorized)?;
    let deadline=if phase==Phase::Returning{d.return_deadline}else{d.raid_deadline};
    if o.frame>=deadline{return Err(f::Block::Deadline);}
    if !d.in_scope(a.pos) || f::within(a.pos,goal,radius){return Err(f::Block::OutsideScope);}
    if !d.in_scope(plan.via) || !d.in_scope(plan.lookahead)
        || (verify_sites && (!o.sites.contains(&plan.via) || !o.sites.contains(&plan.lookahead)))
        || !f::within(a.pos,plan.via,d.step) || f::near(a.pos,plan.via)
        || !f::within(plan.via,plan.lookahead,d.step){
        return Err(f::Block::NoSite);
    }
    if plan.via!=plan.lookahead && f::near(plan.via,plan.lookahead){return Err(f::Block::NoSite);}
    let distance=a.pos.distance2(goal).sqrt();
    if plan.via.distance2(goal).sqrt()>distance+f64::from(policy.max_backtrack)
        || plan.lookahead.distance2(goal).sqrt()+f::PROGRESS>=distance{
        return Err(f::Block::OutsideScope);
    }
    match (plan.trigger,plan.prior_frame,plan.blocked){
        (Trigger::NoRoute,None,None) if plan.lookahead!=plan.via=>{},
        (Trigger::Stalled,Some(frame),Some(blocked)) if frame<o.frame
            && blocked.valid() && !f::near(plan.via,blocked) && !f::near(plan.lookahead,blocked)=>{},
        _=>return Err(f::Block::InvalidDecision),
    }
    Ok(a.move_available)
}

/// Deterministic O(MAX_SITES²) lookahead. Try all bounded two-hop candidates;
/// direct alternatives are allowed only for stalled recovery. Peer positions
/// influence scores but never allocate a shared route.
pub(crate) fn choose(d:&Decision,policy:Policy,phase:Phase,o:&f::Observation,actor:u64,
    trigger:Trigger,prior:Option<(u64,Pos)>,history:&[Record])->Option<Plan>{
    choose_with(d,policy,phase,o,actor,trigger,prior,history,|_,_|true)
}
pub(crate) fn choose_with(d:&Decision,policy:Policy,phase:Phase,o:&f::Observation,actor:u64,
    trigger:Trigger,prior:Option<(u64,Pos)>,history:&[Record],permit:impl Fn(Pos,Pos)->bool)->Option<Plan>{
    let a=o.actors.get(&actor)?;
    let (goal,_)=goal(d,phase)?;
    if o.sites.len()>f::MAX_SITES{return None;}
    let mut best:Option<(f64,Plan)>=None;
    for &via in &o.sites{
        if !f::within(a.pos,via,d.step) || f::near(a.pos,via)
            || excluded(history,phase,via){continue;}
        let crowd=o.actors.iter().filter(|(&tag,peer)|tag!=actor
            && peer.pos.distance2(via)<4.0).count().min(8);
        for &lookahead in &o.sites{
            if excluded(history,phase,lookahead){continue;}
            let plan=Plan{trigger,via,lookahead,prior_frame:prior.map(|p|p.0),blocked:prior.map(|p|p.1)};
            if !f::within(via,lookahead,d.step) || geometry_inner(d,policy,phase,o,actor,plan,false)!=Ok(Some(true))
                || !permit(via,lookahead){continue;}
            let score=lookahead.distance2(goal).sqrt()
                +0.15*(a.pos.distance2(via).sqrt()+via.distance2(lookahead).sqrt())
                +crowd as f64*1.0;
            let better=best.map_or(true,|(s,p)|score.total_cmp(&s)
                .then_with(||via.x.total_cmp(&p.via.x)).then_with(||via.y.total_cmp(&p.via.y))
                .then_with(||lookahead.x.total_cmp(&p.lookahead.x))
                .then_with(||lookahead.y.total_cmp(&p.lookahead.y)).is_lt());
            if better{best=Some((score,plan));}
        }
    }
    best.map(|(_,p)|p)
}
