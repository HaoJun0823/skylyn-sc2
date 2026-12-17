//! Alpha 13 active operation preview: L1 fixes a raid area and an explicit
//! return policy; L2 freezes a launch group; L3 selects individual local
//! actions; L4 rechecks the same constraints. No hidden enemy/base memory,
//! unrestricted attack-move, automatic replacement, or causal kill claims.
use crate::{combat as f,fleet as fl,economy::Pos,navigation as nav,local_graph as graph};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,Copy,PartialEq)]
pub struct Decision {
    pub id:u64, pub team:u64, pub fixed_base:u64,
    pub home:Pos, pub objective:Pos,
    pub home_radius:f32, pub objective_radius:f32, pub corridor:f32,
    pub step:f32, pub local_radius:f32,
    pub members:u32,
    pub launch_deadline:u64, pub raid_deadline:u64, pub return_deadline:u64,
    pub contact_timeout:u64, pub min_interval:u64, pub feedback_timeout:u64,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Grant {pub task:u64,pub team:u64,pub members:u32}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Phase {Waiting,Advancing,Engaging,Returning,Finished,Paused,Cancelled}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Reason {
    Contact,NoContact,RaidDeadline,Recall,MemberUnavailable,
    InsufficientMembers,BaseUnavailable,ReturnDeadline,Cancelled,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Outcome {Completed,ReturnedIncomplete}
/// World health reduction, associated with a returned Attack; no causal proof.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Contact {pub actor:u64,pub target:u64,pub admitted_frame:u64,pub frame:u64}

#[derive(Debug,Clone,PartialEq)]
pub struct MemberAudit {
    pub tag:u64,pub status:f::MemberStatus,pub pos:Option<Pos>,pub order:Option<f::Order>,
}
#[derive(Debug,Clone,PartialEq)]
pub struct Audit {
    pub decision:Decision,pub phase:Phase,pub reason:Option<Reason>,
    pub outcome:Option<Outcome>,pub launch_frame:Option<u64>,
    pub reached_frame:Option<u64>,pub contact:Option<Contact>,
    pub returning_frame:Option<u64>,pub finished_frame:Option<u64>,
    pub members:Vec<MemberAudit>,
}

impl Decision {
    pub fn valid(&self,frame:u64)->bool{
        self.id!=0 && self.team!=0 && self.fixed_base!=0 && self.id!=self.team
            && self.home.valid() && self.objective.valid()
            && [self.home_radius,self.objective_radius,self.corridor,self.step,self.local_radius]
                .iter().all(|v|v.is_finite() && *v>0.0)
            && self.home_radius>=3.0 && self.objective_radius>=2.0
            && self.home_radius<=14.0 && self.objective_radius<=10.0
            && self.corridor>=self.home_radius.max(self.objective_radius)
            && self.corridor<=20.0 && self.step<=6.0 && self.step>1.0
            && self.local_radius>=self.step && self.local_radius<=12.0
            && self.home.distance2(self.objective).sqrt()>f64::from(self.home_radius+self.objective_radius+2.0)
            && self.home.distance2(self.objective)<=160.0_f64.powi(2)
            && (1..=8).contains(&self.members)
            && frame<self.launch_deadline && self.launch_deadline<self.raid_deadline
            && self.raid_deadline<self.return_deadline
            && self.contact_timeout>0 && self.min_interval>0 && self.feedback_timeout>self.min_interval
    }
    /// L0: capsule around the fixed home-objective segment. The endpoint
    /// restriction is not a guarantee about the intervening native path.
    pub fn in_scope(&self,p:Pos)->bool{
        if !p.valid() || !self.home.valid() || !self.objective.valid(){return false;}
        let x=f64::from(self.home.x);let y=f64::from(self.home.y);
        let dx=f64::from(self.objective.x)-x;let dy=f64::from(self.objective.y)-y;
        let length=dx*dx+dy*dy;
        if length<=0.0{return false;}
        let px=f64::from(p.x)-x;let py=f64::from(p.y)-y;
        let t=((px*dx+py*dy)/length).clamp(0.0,1.0);
        (px-dx*t).powi(2)+(py-dy*t).powi(2)<=f64::from(self.corridor).powi(2)
    }
    pub fn at_home(&self,p:Pos)->bool{f::within(p,self.home,self.home_radius)}
    pub fn at_objective(&self,p:Pos)->bool{f::within(p,self.objective,self.objective_radius)}
}

fn eligible(d:&Decision,phase:Phase,o:&f::Observation,tag:u64,target:u64)->bool{
    let Some(a)=o.actors.get(&tag) else{return false;};
    let Some(e)=o.enemies.get(&target) else{return false;};
    target!=0 && e.visible && e.ground && e.targetable
        && a.attackable.contains(&target) && d.in_scope(a.pos) && d.in_scope(e.pos)
        && f::within(a.pos,e.pos,d.local_radius)
        && match phase {
            Phase::Advancing=>true,
            Phase::Engaging=>d.at_objective(a.pos) && d.at_objective(e.pos),
            _=>false,
        }
}
fn progress(a:Pos,p:Pos,goal:Pos)->bool{
    p.distance2(goal).sqrt()+f::PROGRESS<a.distance2(goal).sqrt()
}

/// Shared L0/L4 pure action constraints; native adapter supplies *current* facts.
/// L4 does not choose the operation phase. Phase was fixed by L2 admission.
pub fn action_ability(d:&Decision,phase:Phase,o:&f::Observation,actor:u64,
    action:f::Action)->Result<Option<bool>,f::Block>{
    let a=o.actors.get(&actor).ok_or(f::Block::Unauthorized)?;
    if !d.in_scope(a.pos){return Err(f::Block::OutsideScope);}
    if !matches!(phase,Phase::Advancing|Phase::Engaging|Phase::Returning){
        return Err(f::Block::Inactive);
    }
    let deadline=if phase==Phase::Returning{d.return_deadline}else{d.raid_deadline};
    if o.frame>=deadline{return Err(f::Block::Deadline);}
    match action{
        f::Action::Move{point,toward}=>{
            if !d.in_scope(point) || !o.sites.contains(&point)
                || !f::within(a.pos,point,d.step) || f::near(a.pos,point){
                return Err(f::Block::NoSite);
            }
            match (phase,toward){
                (Phase::Advancing,None) if !d.at_objective(a.pos) && progress(a.pos,point,d.objective)=>{},
                (Phase::Returning,None) if !d.at_home(a.pos) && progress(a.pos,point,d.home)=>{},
                (Phase::Engaging,None) if !d.at_objective(a.pos) && progress(a.pos,point,d.objective)=>{},
                (Phase::Engaging,Some(t)) if eligible(d,phase,o,actor,t)
                    && d.at_objective(point) && progress(a.pos,point,o.enemies[&t].pos)=>{},
                _=>return Err(f::Block::OutsideScope),
            }
            Ok(a.move_available)
        }
        f::Action::Attack(t)=>{
            if !eligible(d,phase,o,actor,t) || !a.in_range.contains(&t){
                return Err(f::Block::TargetUnavailable);
            }
            Ok(a.attack_available)
        }
        // A hold only stops the Actor in theater; the task policy never
        // converts a blocked advance into mission completion.
        f::Action::Hold{rally:None}=>Ok(a.hold_available),
        f::Action::Hold{rally:Some(_)}=>Err(f::Block::OutsideScope),
    }
}

/// A recovery preflight either leaves the original policy in charge, waits
/// for a returned Move, or proposes one explicitly authorized recovery.
#[derive(Debug,Clone,Copy,PartialEq)]
pub(crate) enum Navigation{Normal,Wait,Recover(nav::Plan)}
#[derive(Debug,Clone,PartialEq)]
pub struct NavigationAudit{pub policy:nav::Policy,pub sites:Vec<Pos>}
pub struct Operation {
    decision:Decision,phase:Phase,reason:Option<Reason>,outcome:Option<Outcome>,frame:u64,
    members:BTreeMap<u64,f::Member>,
    launch_frame:Option<u64>,reached_frame:Option<u64>,contact:Option<Contact>,
    returning_frame:Option<u64>,finished_frame:Option<u64>,recall:bool,
    navigation:Option<nav::Policy>,recovery:BTreeMap<u64,Vec<nav::Record>>,
    no_site_since:BTreeMap<u64,(Phase,u64)>,
    graph_policy:Option<graph::Policy>,graph_audit:Option<graph::Audit>,
    peer_since:BTreeMap<u64,(Phase,u64)>,
    fleet_board:Option<fl::Board>,
}
impl Operation{
    pub(crate) fn new(d:Decision,g:Grant,frame:u64)->Result<Self,f::Block>{
        if !d.valid(frame){return Err(f::Block::InvalidDecision);}
        if g.task!=d.id || g.team!=d.team || g.members!=d.members{
            return Err(f::Block::Unauthorized);
        }
        Ok(Self{decision:d,phase:Phase::Waiting,reason:None,outcome:None,frame,
            members:BTreeMap::new(),launch_frame:None,reached_frame:None,contact:None,
            returning_frame:None,finished_frame:None,recall:false,
            navigation:None,recovery:BTreeMap::new(),no_site_since:BTreeMap::new(),graph_policy:None,graph_audit:None,peer_since:BTreeMap::new(),fleet_board:None})
    }
    pub fn decision(&self)->Decision{self.decision}
    pub fn navigation_policy(&self)->Option<nav::Policy>{self.navigation}
    pub(crate) fn enable_navigation(&mut self,p:nav::Policy)->Result<(),f::Block>{
        if self.navigation.is_some() || self.phase!=Phase::Waiting || !p.valid(&self.decision){
            return Err(f::Block::InvalidDecision);
        }
        self.navigation=Some(p);Ok(())
    }
    pub fn navigation_audit(&self,o:&f::Observation)->Option<NavigationAudit>{
        self.navigation.map(|policy|NavigationAudit{policy,sites:o.sites.clone()})
    }
    pub fn graph_policy(&self)->Option<graph::Policy>{self.graph_policy}
    pub(crate) fn enable_graph(&mut self,p:graph::Policy)->Result<(),f::Block>{
        if self.navigation.is_none() || self.graph_policy.is_some() || self.phase!=Phase::Waiting
            || !p.valid(&self.decision){return Err(f::Block::InvalidDecision);}
        self.graph_policy=Some(p);Ok(())
    }
    /// Rebuild advisory endpoint reservations solely from this accepted
    /// observation and returned local attempts; no external order is altered.
    pub(crate) fn reservation_for(&self,o:&f::Observation,tag:u64)->Option<graph::Reservation>{
        let a=o.actors.get(&tag)?;
        let m=self.members.get(&tag)?;
        if let f::Order::Move(point)=a.order{
            return Some(graph::Reservation{actor:tag,point,source:graph::Source::Observed});
        }
        if a.order==f::Order::Idle{
            if let Some(l)=m.attempts.last().filter(|l|l.sdk_returned==Some(true)
                && l.effect.map(|(_,e)|e)!=Some(f::Effect::Arrived)){
                if let f::Action::Move{point,..}=l.action{
                    if !f::near(a.pos,point){return Some(graph::Reservation{actor:tag,point,source:graph::Source::Pending});}
                }
            }
        }
        None
    }
    pub(crate) fn set_fleet_board(&mut self,board:fl::Board){self.fleet_board=Some(board);}
    pub(crate) fn take_fleet_board(&mut self)->Option<fl::Board>{self.fleet_board.take()}
    pub(crate) fn begin_graph(&mut self,o:&f::Observation,snapshot:&graph::Snapshot){
        let Some(policy)=self.graph_policy else{return;};
        let tick=self.graph_audit.as_ref().map_or(1,|a|a.tick.saturating_add(1));
        let opening=self.members.keys().filter_map(|&tag|self.reservation_for(o,tag)).collect::<Vec<_>>();
        self.graph_audit=Some(graph::Audit{policy,snapshot:snapshot.clone(),tick,
            actors:o.actors.iter().map(|(&tag,a)|(tag,a.pos)).collect(),
            closing:opening.clone(),opening});
    }
    pub(crate) fn graph_audit(&self)->Option<graph::Audit>{self.graph_audit.clone()}
    pub(crate) fn dispatch_order(&self)->Vec<u64>{
        let mut tags:Vec<_>=self.members.keys().copied().collect();
        if let Some(g)=&self.graph_audit{
            let n=tags.len();if n!=0{tags.rotate_left(((g.tick-1)%n as u64) as usize);}
        }
        tags
    }
    fn terrain(&self,o:&f::Observation,actor:u64,via:Pos,lookahead:Pos)->bool{
        if self.graph_policy.is_none(){return true;}
        let Some(g)=&self.graph_audit else{return false;};
        let Some(a)=o.actors.get(&actor) else{return false;};
        g.snapshot.frame==o.frame && g.snapshot.edge(a.pos,via,self.decision.step)
            && (via==lookahead || g.snapshot.edge(via,lookahead,self.decision.step))
    }
    fn peer_free(&self,o:&f::Observation,actor:u64,point:Pos)->bool{
        if self.graph_policy.is_none(){return true;}
        let Some(g)=&self.graph_audit else{return false;};
        graph::endpoint_free(g.policy,actor,point,self.members.keys().filter_map(|&tag|
            o.actors.get(&tag).map(|a|(tag,a.pos))),&g.closing)
            && self.fleet_board.as_ref().map_or(true,|b|b.free(o.frame,actor,point))
    }
    fn graph_move(&self,o:&f::Observation,actor:u64,action:f::Action)->bool{
        match action{
            f::Action::Move{point,..}=>self.terrain(o,actor,point,point) && self.peer_free(o,actor,point),
            _=>true,
        }
    }
    fn history(&self,tag:u64)->&[nav::Record]{
        self.recovery.get(&tag).map_or(&[][..],|v|v.as_slice())
    }
    fn excluded(&self,tag:u64,p:Pos)->bool{
        self.navigation.is_some() && nav::excluded(self.history(tag),self.phase,p)
    }
    pub(crate) fn navigation(&self,o:&f::Observation,tag:u64)->Result<Navigation,f::Block>{
        let Some(policy)=self.navigation else{return Ok(Navigation::Normal);};
        let Some((goal,radius))=nav::goal(&self.decision,self.phase) else{return Ok(Navigation::Normal);};
        if self.frame!=o.frame{return Err(f::Block::Stale);}
        if !self.active(tag){return Err(f::Block::Inactive);}
        let a=o.actors.get(&tag).ok_or(f::Block::Unauthorized)?;
        if !self.decision.in_scope(a.pos){return Err(f::Block::OutsideScope);}
        let m=&self.members[&tag];
        let last=m.attempts.last();
        let matching=last.map_or(false,|l|l.sdk_returned==Some(true) && f::same_order(l.action,a.order));
        if a.order!=f::Order::Idle && !matching{return Err(f::Block::ForeignOrder);}
        if f::within(a.pos,goal,radius){return Ok(Navigation::Normal);}
        let prior=last.and_then(|l|match l.action{
            f::Action::Move{point,..} if l.sdk_returned==Some(true)
                && !f::near(a.pos,point) && l.effect.map(|(_,e)|e)!=Some(f::Effect::Arrived)
                =>Some((l,point)),_=>None});
        let outstanding_recovery=prior.map_or(false,|(l,_)|self.history(tag).iter().any(|r|
            r.frame==l.frame && nav::same_leg(r.phase,self.phase)));
        let stalled=prior.filter(|(l,_)|o.frame.saturating_sub(l.last_progress)>=self.decision.feedback_timeout);
        // A lateral recovery move must not be preempted merely because it
        // does not improve the immediate goal distance. Wait for feedback.
        if outstanding_recovery && stalled.is_none(){return Ok(Navigation::Wait);}
        let direct_terrain=|point:Pos|!self.excluded(tag,point)
            && (if self.graph_policy.is_some(){
                action_ability(&self.decision,self.phase,o,tag,f::Action::Move{point,toward:None})==Ok(Some(true))
            }else{action_ability(&self.decision,self.phase,o,tag,f::Action::Move{point,toward:None}).is_ok()})
            && self.terrain(o,tag,point,point);
        let terrain_direct=o.sites.iter().copied().any(|p|direct_terrain(p));
        let direct=o.sites.iter().copied().any(|p|direct_terrain(p) && self.peer_free(o,tag,p));
        if terrain_direct && !direct && stalled.is_none() && self.graph_policy.is_some()
            && !(self.phase==Phase::Advancing && a.in_range.iter().any(|&t|eligible(&self.decision,self.phase,o,tag,t))){
            return Err(f::Block::PeerConflict);
        }
        let trigger=if stalled.is_some(){nav::Trigger::Stalled}
            else if !direct && a.order==f::Order::Idle{
                // No-route cannot bypass unresolved non-move or not-yet-stalled calls.
                if last.map_or(false,|l|l.sdk_returned==Some(true) && l.effect.is_none()){
                    return Err(if last.map_or(false,|l|o.frame.saturating_sub(l.frame)>=self.decision.feedback_timeout){
                        f::Block::EffectUnconfirmed}else{f::Block::AwaitingFeedback});
                }
                nav::Trigger::NoRoute
            }else{return Ok(Navigation::Normal);};
        // Preserve normal local Attack priority when no movement is outstanding.
        if trigger==nav::Trigger::NoRoute && self.phase==Phase::Advancing
            && a.in_range.iter().any(|&t|eligible(&self.decision,self.phase,o,tag,t)){
            return Ok(Navigation::Normal);
        }
        if self.history(tag).iter().filter(|r|nav::same_leg(r.phase,self.phase)).count()
            >=policy.max_attempts as usize{
            return Err(f::Block::RecoveryBudget);
        }
        if m.attempts.len()>=f::MAX_ATTEMPTS{return Err(f::Block::AttemptLimit);}
        if last.map_or(false,|l|o.frame.saturating_sub(l.frame)<self.decision.min_interval){
            return Err(f::Block::AwaitingFeedback);
        }
        match a.move_available{None=>return Err(f::Block::UnknownAbility),
            Some(false)=>return Err(f::Block::AbilityUnavailable),Some(true)=>{}}
        let prior=stalled.map(|(l,p)|(l.frame,p));
        let plan=if self.graph_policy.is_some(){
            nav::choose_with(&self.decision,policy,self.phase,o,tag,trigger,prior,self.history(tag),
                |via,look|self.terrain(o,tag,via,look) && self.peer_free(o,tag,via))
        }else{nav::choose(&self.decision,policy,self.phase,o,tag,trigger,prior,self.history(tag))};
        if let Some(plan)=plan{
            Ok(Navigation::Recover(plan))
        }else if self.graph_policy.is_some() && nav::choose_with(&self.decision,policy,self.phase,o,tag,
            trigger,prior,self.history(tag),|via,look|self.terrain(o,tag,via,look)).is_some(){
            Err(f::Block::PeerConflict)
        }else if trigger==nav::Trigger::Stalled{
            Err(f::Block::EffectUnconfirmed)
        }else{
            Err(f::Block::NoSite)
        }
    }
    pub(crate) fn admit_recovery(&mut self,o:&f::Observation,tag:u64,plan:nav::Plan)->Result<f::Intent,f::Block>{
        if self.navigation(o,tag)?!=Navigation::Recover(plan){return Err(f::Block::Unauthorized);}
        let i=f::Intent{task:self.decision.id,frame:o.frame,actor:tag,
            action:f::Action::Move{point:plan.via,toward:None}};
        // A single admission, the same attempt ledger; no second command for lookahead.
        f::append_attempt(self.members.get_mut(&tag).ok_or(f::Block::Unauthorized)?,o,&o.actors[&tag],i);
        self.recovery.entry(tag).or_default().push(nav::Record{frame:o.frame,phase:self.phase,plan});
        Ok(i)
    }
    pub fn phase(&self)->Phase{self.phase}
    pub fn reason(&self)->Option<Reason>{self.reason}
    pub fn outcome(&self)->Option<Outcome>{self.outcome}
    pub fn finished_frame(&self)->Option<u64>{self.finished_frame}
    pub fn members(&self)->&BTreeMap<u64,f::Member>{&self.members}
    pub fn active(&self,tag:u64)->bool{
        matches!(self.phase,Phase::Advancing|Phase::Engaging|Phase::Returning)
            && self.members.get(&tag).map_or(false,|m|m.status==f::MemberStatus::Active)
    }
    pub(crate) fn eligible_launch(&self,a:&f::Actor)->bool{
        self.phase==Phase::Waiting && self.decision.at_home(a.pos) && a.order==f::Order::Idle
            && a.move_available==Some(true)
    }
    /// L2 accepts a whole group on one fresh observation. No subsequent
    /// additions or replacements; a roster grant is not itself a task grant.
    pub(crate) fn launch(&mut self,o:&f::Observation,tags:&BTreeSet<u64>)->Result<(),f::Block>{
        if self.phase!=Phase::Waiting{return Err(f::Block::Inactive);}
        if self.frame!=o.frame{return Err(f::Block::Stale);}
        if o.frame>=self.decision.launch_deadline{return Err(f::Block::Deadline);}
        if tags.len()!=self.decision.members as usize || tags.contains(&0)
            || !tags.iter().all(|tag|o.actors.get(tag).map_or(false,|a|self.eligible_launch(a))){
            return Err(f::Block::Unauthorized);
        }
        self.members=tags.iter().map(|&tag|(tag,f::Member::default())).collect();
        self.launch_frame=Some(o.frame);self.phase=Phase::Advancing;Ok(())
    }
    pub(crate) fn request_return(&mut self)->bool{
        if matches!(self.phase,Phase::Advancing|Phase::Engaging){self.recall=true;true}else{false}
    }
    pub(crate) fn revoke(&mut self,tag:u64,lost:bool){
        if let Some(m)=self.members.get_mut(&tag){
            if m.status==f::MemberStatus::Active{
                m.status=if lost{f::MemberStatus::Unavailable}else{f::MemberStatus::Revoked};
            }
        }
    }
    fn terminal(&self)->bool{matches!(self.phase,Phase::Paused|Phase::Finished|Phase::Cancelled)}
    pub(crate) fn pause(&mut self,reason:Reason){
        if self.terminal(){return;}
        self.phase=Phase::Paused;self.reason=Some(reason);
        for m in self.members.values_mut().filter(|m|m.status==f::MemberStatus::Active){
            m.status=f::MemberStatus::Paused(f::Block::Inactive);
        }
    }
    pub(crate) fn cancel(&mut self){
        if self.terminal(){return;}
        self.phase=Phase::Cancelled;self.reason=Some(Reason::Cancelled);
        for m in self.members.values_mut().filter(|m|m.status==f::MemberStatus::Active){
            m.status=f::MemberStatus::Released;
        }
    }
    fn begin_return(&mut self,reason:Reason){
        if matches!(self.phase,Phase::Advancing|Phase::Engaging){
            self.phase=Phase::Returning;self.reason=Some(reason);self.returning_frame=Some(self.frame);
        }
    }
    pub(crate) fn observe(&mut self,o:&f::Observation,base:Option<(u64,Pos)>){
        self.frame=o.frame;
        if self.terminal(){
            for (&tag,m) in &mut self.members{f::sample_member(m,o,tag);}
            return;
        }
        let d=self.decision;
        for (&tag,m) in &mut self.members{
            if m.status!=f::MemberStatus::Active{f::sample_member(m,o,tag);continue;}
            if let Some(a)=o.actors.get(&tag){f::observe_member(m,o,a);}
            else{m.status=f::MemberStatus::Unavailable;f::sample_member(m,o,tag);}
        }
        if !matches!(base,Some((tag,p)) if tag==d.fixed_base && f::near(p,d.home)){
            self.pause(Reason::BaseUnavailable);return;
        }
        if self.phase==Phase::Waiting{
            if o.frame>=d.launch_deadline{self.pause(Reason::InsufficientMembers);}
            return;
        }
        let alive=self.members.values().filter(|m|m.status==f::MemberStatus::Active).count();
        if alive==0{self.pause(Reason::MemberUnavailable);return;}
        if alive<self.members.len(){self.begin_return(Reason::MemberUnavailable);}
        if self.recall{self.begin_return(Reason::Recall);self.recall=false;}
        if matches!(self.phase,Phase::Advancing|Phase::Engaging) && o.frame>=d.raid_deadline{
            self.begin_return(Reason::RaidDeadline);
        }
        if self.phase==Phase::Advancing && self.members.keys().all(|tag|
            o.actors.get(tag).map_or(false,|a|d.at_objective(a.pos))){
            self.reached_frame=Some(o.frame);self.phase=Phase::Engaging;
        }
        if self.phase==Phase::Engaging{
            let reached=self.reached_frame.expect("engaging has reached frame");
            // Only an Attack admitted AFTER the objective was reached can
            // meet the contact objective. A disappeared enemy is not success.
            let contact=self.members.iter().find_map(|(&tag,m)|{
                let a=m.attempts.last()?;
                if a.frame<reached || a.effect!=Some((o.frame,f::Effect::TargetHitsDecreased)){return None;}
                let f::Action::Attack(target)=a.action else{return None;};
                if !eligible(&d,Phase::Engaging,o,tag,target){return None;}
                Some(Contact{actor:tag,target,admitted_frame:a.frame,frame:o.frame})
            });
            if let Some(c)=contact{self.contact=Some(c);self.begin_return(Reason::Contact);}
            else if o.frame.saturating_sub(reached)>=d.contact_timeout{
                self.begin_return(Reason::NoContact);
            }
        }
        if self.phase==Phase::Returning{
            // Return is an observed world state, not a call. A moving or
            // attacking survivor is not yet safely handed back to Guard.
            let arrived=self.members.iter().filter(|(_,m)|m.status==f::MemberStatus::Active)
                .all(|(&tag,m)|o.actors.get(&tag).map_or(false,|a|d.at_home(a.pos)
                    && (a.order==f::Order::Idle || (a.order==f::Order::Hold
                    && m.attempts.last().map_or(false,|l|l.sdk_returned==Some(true)
                        && f::same_order(l.action,a.order))))));
            if arrived && o.frame<=d.return_deadline{
                self.phase=Phase::Finished;self.finished_frame=Some(o.frame);
                self.outcome=Some(if self.reason==Some(Reason::Contact) && alive==self.members.len(){
                    Outcome::Completed}else{Outcome::ReturnedIncomplete});
                for m in self.members.values_mut().filter(|m|m.status==f::MemberStatus::Active){
                    m.status=f::MemberStatus::Released;
                }
            }else if o.frame>=d.return_deadline{self.pause(Reason::ReturnDeadline);}
        }
    }
    fn check(&self,o:&f::Observation,tag:u64,action:f::Action)->Result<bool,f::Block>{
        if self.frame!=o.frame{return Err(f::Block::Stale);}
        if !self.active(tag){return Err(f::Block::Inactive);}
        let a=o.actors.get(&tag).ok_or(f::Block::Unauthorized)?;
        let m=&self.members[&tag];
        let available=action_ability(&self.decision,self.phase,o,tag,action)?;
        if let f::Action::Move{point,..}=action{
            if !self.terrain(o,tag,point,point){return Err(f::Block::NoSite);}
            if !self.peer_free(o,tag,point){return Err(f::Block::PeerConflict);}
        }
        // An associated prior action can become unsafe after an objective
        // or phase transition. Unknown/foreign orders are still protected.
        let unsafe_old=m.attempts.last().map_or(false,|l|l.sdk_returned==Some(true)
            && f::same_order(l.action,a.order)
            && action_ability(&self.decision,self.phase,o,tag,l.action).is_err());
        f::feedback_check(m,a,o.frame,action,available,unsafe_old,
            self.decision.min_interval,self.decision.feedback_timeout)
    }
    pub(crate) fn propose(&self,o:&f::Observation,tag:u64)->Result<Option<f::Intent>,f::Block>{
        if !self.active(tag){return Err(f::Block::Inactive);}
        let d=&self.decision;let phase=self.phase;
        let a=o.actors.get(&tag).ok_or(f::Block::Unauthorized)?;
        let m=&self.members[&tag];
        // L3 chooses an individual target; peers only advise focus.
        let enemy=if phase==Phase::Engaging || phase==Phase::Advancing{
            o.enemies.iter().filter(|(&t,_)|eligible(d,phase,o,tag,t))
                .filter(|(&t,_)|phase==Phase::Engaging || a.in_range.contains(&t))
                .map(|(&t,e)|{
                    let focus=self.members.iter().filter(|(&id,m)|id!=tag
                        && m.status==f::MemberStatus::Active && m.target==Some(t)).count().min(2);
                    let score=a.pos.distance2(e.pos).sqrt()+f64::from(e.hits.unwrap_or(200))*0.005
                        -focus as f64*1.5-if a.in_range.contains(&t){3.0}else{0.0};
                    (t,score)
                }).min_by(|x,y|x.1.total_cmp(&y.1).then_with(||x.0.cmp(&y.0))).map(|(t,_)|t)
        }else{None};
        let action=if let Some(t)=enemy.filter(|t|a.in_range.contains(t)){
            f::Action::Attack(t)
        }else{
            let goal=if phase==Phase::Returning{d.home}else{d.objective};
            let toward=if phase==Phase::Engaging && d.at_objective(a.pos){enemy}else{None};
            let destination=toward.map_or(goal,|t|o.enemies[&t].pos);
            let matching_move=m.attempts.last().filter(|l|l.sdk_returned==Some(true)
                && f::same_order(l.action,a.order)).and_then(|l|match l.action{
                    f::Action::Move{toward:t,..} if t==toward
                        && action_ability(d,phase,o,tag,l.action).is_ok() && self.graph_move(o,tag,l.action)=>Some(l.action),_=>None});
            let candidate=matching_move.or_else(||o.sites.iter().copied()
                .filter(|&point|toward.is_some() || !self.excluded(tag,point))
                .map(|point|f::Action::Move{point,toward})
                .filter(|&action|action_ability(d,phase,o,tag,action).is_ok() && self.graph_move(o,tag,action))
                .min_by(|x,y|{
                    let f::Action::Move{point:x,..}=*x else{unreachable!()};
                    let f::Action::Move{point:y,..}=*y else{unreachable!()};
                    // Individual route endpoint selection; peer endpoints
                    // only penalize crowding, never define a shared path.
                    let score=|p:Pos|p.distance2(destination).sqrt()
                        +self.members.iter().filter(|(&id,m)|id!=tag && m.status==f::MemberStatus::Active
                            && m.rally.map_or(false,|q|p.distance2(q)<2.0)).count() as f64*1.5;
                    score(x).total_cmp(&score(y)).then_with(||x.x.total_cmp(&y.x))
                        .then_with(||x.y.total_cmp(&y.y))
                }));
            if let Some(action)=candidate{action}
            else if self.graph_policy.is_some() && o.sites.iter().copied().any(|point|
                (toward.is_some() || !self.excluded(tag,point))
                && action_ability(d,phase,o,tag,f::Action::Move{point,toward})==Ok(Some(true))
                && self.terrain(o,tag,point,point) && !self.peer_free(o,tag,point)){
                return Err(f::Block::PeerConflict);
            }
            else if (phase==Phase::Returning && d.at_home(a.pos)) ||
                (phase!=Phase::Returning && d.at_objective(a.pos)){
                if a.order==f::Order::Idle{return Ok(None);}
                f::Action::Hold{rally:None}
            }else if m.attempts.last().map_or(false,|l|l.sdk_returned==Some(true)
                && f::same_order(l.action,a.order)
                && action_ability(d,phase,o,tag,l.action).is_err()){
                f::Action::Hold{rally:None}
            }else{return Err(f::Block::NoSite);}
        };
        if self.check(o,tag,action)?{
            Ok(Some(f::Intent{task:d.id,frame:o.frame,actor:tag,action}))
        }else{Ok(None)}
    }
    pub(crate) fn admit(&mut self,o:&f::Observation,i:f::Intent)->Result<(),f::Block>{
        if i.task!=self.decision.id || i.frame!=self.frame || i.frame!=o.frame{return Err(f::Block::Stale);}
        if self.navigation.is_some(){
            if self.navigation(o,i.actor)?!=Navigation::Normal{return Err(f::Block::AwaitingFeedback);}
            if let f::Action::Move{point,toward:None}=i.action{
                if self.excluded(i.actor,point){return Err(f::Block::OutsideScope);}
            }
        }
        if !self.check(o,i.actor,i.action)?{return Err(f::Block::AwaitingFeedback);}
        f::append_attempt(self.members.get_mut(&i.actor).ok_or(f::Block::Unauthorized)?,o,&o.actors[&i.actor],i);
        Ok(())
    }
    pub(crate) fn record(&mut self,tag:u64,i:Option<f::Intent>,called:bool,block:Option<f::Block>){
        let mut block=block;
        if self.graph_policy.is_some() && block==Some(f::Block::PeerConflict){
            let entry=self.peer_since.entry(tag).or_insert((self.phase,self.frame));
            if entry.0!=self.phase{*entry=(self.phase,self.frame);}
            if self.frame.saturating_sub(entry.1)>=self.decision.feedback_timeout{
                block=Some(f::Block::PeerTimeout);
            }
        }else{self.peer_since.remove(&tag);}
        if called{
            if let (Some(b),Some(i))=(&mut self.fleet_board,i){
                if let f::Action::Move{point,..}=i.action{b.returned(tag,point);}
            }
            if let (Some(g),Some(i))=(&mut self.graph_audit,i){
                if let f::Action::Move{point,..}=i.action{
                    g.closing.push(graph::Reservation{actor:tag,point,source:graph::Source::Returned});
                }
            }
        }
        if self.navigation.is_some() && nav::goal(&self.decision,self.phase).is_some()
            && block==Some(f::Block::NoSite){
            let entry=self.no_site_since.entry(tag).or_insert((self.phase,self.frame));
            if entry.0!=self.phase{*entry=(self.phase,self.frame);}
            if self.frame.saturating_sub(entry.1)>=self.decision.feedback_timeout{
                block=Some(f::Block::RouteTimeout);
            }
        }else{self.no_site_since.remove(&tag);}
        if let Some(m)=self.members.get_mut(&tag){
            if let Some(i)=i{
                if let Some(a)=m.attempts.last_mut().filter(|a|a.frame==i.frame && a.action==i.action){
                    a.sdk_returned=Some(called);
                }
            }
            m.last_block=block;
            if matches!(block,Some(f::Block::SdkNotCalled|f::Block::EffectUnconfirmed|
                f::Block::AttemptLimit|f::Block::ForeignOrder|f::Block::OutsideScope|
                f::Block::RecoveryBudget|f::Block::RouteTimeout|f::Block::PeerTimeout)){
                m.status=f::MemberStatus::Paused(block.unwrap());
            }
        }
    }
    pub fn audit(&self,o:&f::Observation)->Audit{
        Audit{decision:self.decision,phase:self.phase,reason:self.reason,outcome:self.outcome,
            launch_frame:self.launch_frame,reached_frame:self.reached_frame,contact:self.contact,
            returning_frame:self.returning_frame,finished_frame:self.finished_frame,
            members:self.members.iter().map(|(&tag,m)|MemberAudit{tag,status:m.status,
                pos:o.actors.get(&tag).map(|a|a.pos),order:o.actors.get(&tag).map(|a|a.order)}).collect()}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn p(x:f32)->Pos{Pos{x,y:10.0}}
    fn decision()->Decision{
        Decision{id:10,team:6,fixed_base:9,home:p(10.0),objective:p(25.0),
            home_radius:4.0,objective_radius:3.0,corridor:6.0,step:4.0,local_radius:8.0,
            members:2,launch_deadline:50,raid_deadline:100,return_deadline:150,
            contact_timeout:20,min_interval:1,feedback_timeout:15}
    }
    fn grant()->Grant{Grant{task:10,team:6,members:2}}
    fn snapshot(frame:u64,x:f32,site:Option<f32>,hits:Option<u32>)->f::Observation{
        let targets=if hits.is_some(){BTreeSet::from([99])}else{BTreeSet::new()};
        f::Observation{frame,actors:[40,41].into_iter().map(|tag|(tag,f::Actor{
            pos:p(x),order:f::Order::Idle,move_available:Some(true),attack_available:Some(true),
            hold_available:Some(true),attackable:targets.clone(),in_range:targets.clone()
        })).collect(),enemies:hits.map_or_else(BTreeMap::new,|h|BTreeMap::from([(99,f::Enemy{
            pos:p(23.0),visible:true,ground:true,targetable:true,hits:Some(h)})])),
        sites:site.map_or_else(Vec::new,|v|vec![p(v)])}
    }
    fn observe(op:&mut Operation,o:&f::Observation){op.observe(o,Some((9,p(10.0))));}
    fn commands(op:&mut Operation,o:&f::Observation,expected:f::Action){
        for tag in [40,41]{
            let i=op.propose(o,tag).unwrap().unwrap();
            assert_eq!(i.action,expected);
            op.admit(o,i).unwrap();op.record(tag,Some(i),true,None);
        }
    }
    #[test]
    fn full_world_observed_raid_and_return(){
        let mut op=Operation::new(decision(),grant(),0).unwrap();
        let mut o=snapshot(1,10.0,Some(14.0),None);observe(&mut op,&o);
        assert_eq!(op.launch(&o,&BTreeSet::from([40])),Err(f::Block::Unauthorized));
        op.launch(&o,&BTreeSet::from([40,41])).unwrap();
        for (frame,x) in [(1,10.0),(2,14.0),(3,18.0)]{
            o=snapshot(frame,x,Some(x+4.0),None);
            if frame!=1{observe(&mut op,&o);}
            commands(&mut op,&o,f::Action::Move{point:p(x+4.0),toward:None});
        }
        o=snapshot(4,22.0,None,Some(100));observe(&mut op,&o);
        assert_eq!(op.phase(),Phase::Engaging);
        commands(&mut op,&o,f::Action::Attack(99));
        o=snapshot(5,22.0,Some(18.0),Some(90));observe(&mut op,&o);
        assert_eq!(op.phase(),Phase::Returning);
        assert_eq!(op.reason(),Some(Reason::Contact));
        assert_eq!(op.contact.unwrap().admitted_frame,4);
        commands(&mut op,&o,f::Action::Move{point:p(18.0),toward:None});
        o=snapshot(6,18.0,Some(14.0),None);observe(&mut op,&o);
        commands(&mut op,&o,f::Action::Move{point:p(14.0),toward:None});
        o=snapshot(7,14.0,None,None);observe(&mut op,&o);
        assert_eq!(op.phase(),Phase::Finished);
        assert_eq!(op.outcome(),Some(Outcome::Completed));
        assert!(op.members().values().all(|m|m.status==f::MemberStatus::Released));
    }
    #[test]
    fn decline_unrelated_grant_and_unsafe_moves(){
        assert!(matches!(Operation::new(decision(),Grant{members:1,..grant()},0),Err(f::Block::Unauthorized)));
        let o=snapshot(1,10.0,Some(18.0),None);
        assert_eq!(action_ability(&decision(),Phase::Advancing,&o,40,
            f::Action::Move{point:p(18.0),toward:None}),Err(f::Block::NoSite));
        let o=snapshot(2,22.0,None,Some(100));
        assert_eq!(action_ability(&decision(),Phase::Returning,&o,40,f::Action::Attack(99)),
            Err(f::Block::TargetUnavailable));
    }
    #[test]
    fn recall_is_not_success_and_loss_never_replaces(){
        let mut op=Operation::new(decision(),grant(),0).unwrap();
        let o=snapshot(1,10.0,Some(14.0),None);observe(&mut op,&o);
        op.launch(&o,&BTreeSet::from([40,41])).unwrap();
        assert!(op.request_return());
        let o=snapshot(2,10.0,None,None);observe(&mut op,&o);
        assert_eq!(op.outcome(),Some(Outcome::ReturnedIncomplete));
        assert_eq!(op.launch(&o,&BTreeSet::from([40,42])),Err(f::Block::Inactive));

        let mut op=Operation::new(decision(),grant(),0).unwrap();
        let o=snapshot(1,10.0,Some(14.0),None);observe(&mut op,&o);
        op.launch(&o,&BTreeSet::from([40,41])).unwrap();
        let mut o=snapshot(2,14.0,None,None);o.actors.remove(&40);
        o.actors.insert(42,o.actors[&41].clone());observe(&mut op,&o);
        assert_eq!(op.members()[&40].status,f::MemberStatus::Unavailable);
        assert!(!op.members().contains_key(&42));
        assert_eq!(op.outcome(),Some(Outcome::ReturnedIncomplete));
    }
    #[test]
    fn no_contact_and_cancel_do_not_claim_success(){
        let mut op=Operation::new(decision(),grant(),0).unwrap();
        let o=snapshot(1,10.0,Some(14.0),None);observe(&mut op,&o);
        op.launch(&o,&BTreeSet::from([40,41])).unwrap();
        let o=snapshot(2,22.0,None,None);observe(&mut op,&o);
        assert_eq!(op.phase(),Phase::Engaging);
        let o=snapshot(22,22.0,Some(18.0),None);observe(&mut op,&o);
        assert_eq!(op.reason(),Some(Reason::NoContact));
        op.cancel();
        assert_eq!(op.phase(),Phase::Cancelled);
        assert_eq!(op.outcome(),None);
        assert_eq!(op.propose(&o,40),Err(f::Block::Inactive));
    }
    fn recovery_policy(max_attempts:u32)->nav::Policy{
        nav::Policy{task:10,team:6,max_attempts,max_backtrack:2.0}
    }
    fn start_navigation(max:u32)->Operation{
        let mut op=Operation::new(decision(),grant(),0).unwrap();
        op.enable_navigation(recovery_policy(max)).unwrap();
        let o=snapshot(1,10.0,None,None);observe(&mut op,&o);
        op.launch(&o,&BTreeSet::from([40,41])).unwrap();
        op
    }
    #[test]
    fn lateral_recovery_waits_for_world_feedback_and_then_progresses(){
        let mut op=start_navigation(3);
        let via=Pos{x:10.0,y:13.0};let look=Pos{x:13.0,y:13.0};
        let mut o=snapshot(1,10.0,None,None);o.sites=vec![via,look];
        let Navigation::Recover(plan)=op.navigation(&o,40).unwrap() else{panic!("expected local recovery");};
        assert_eq!(plan.trigger,nav::Trigger::NoRoute);
        assert_eq!((plan.via,plan.lookahead),(via,look));
        let i=op.admit_recovery(&o,40,plan).unwrap();op.record(40,Some(i),true,None);
        let mut o=snapshot(2,10.0,None,None);
        o.actors.get_mut(&40).unwrap().pos=Pos{x:10.0,y:11.0};
        o.actors.get_mut(&40).unwrap().order=f::Order::Move(via);
        o.sites=vec![look,p(13.0)];
        observe(&mut op,&o);
        assert_eq!(op.navigation(&o,40),Ok(Navigation::Wait));
        let fake=f::Intent{task:10,frame:2,actor:40,action:f::Action::Move{point:p(13.0),toward:None}};
        assert_eq!(op.admit(&o,fake),Err(f::Block::AwaitingFeedback));
        let mut o=snapshot(3,10.0,None,None);o.actors.get_mut(&40).unwrap().pos=via;o.sites=vec![look];
        observe(&mut op,&o);
        assert_eq!(op.navigation(&o,40),Ok(Navigation::Normal));
        let i=op.propose(&o,40).unwrap().unwrap();
        assert_eq!(i.action,f::Action::Move{point:look,toward:None});
        op.admit(&o,i).unwrap();
    }
    #[test]
    fn stalled_move_has_bounded_alternative_and_no_foreign_takeover(){
        let mut op=start_navigation(3);
        let o=snapshot(1,10.0,Some(14.0),None);
        let i=op.propose(&o,40).unwrap().unwrap();op.admit(&o,i).unwrap();op.record(40,Some(i),true,None);
        let mut o=snapshot(15,10.0,None,None);
        o.actors.get_mut(&40).unwrap().order=f::Order::Move(p(14.0));
        o.sites=vec![Pos{x:13.0,y:12.0},Pos{x:16.0,y:12.0},p(14.0)];
        observe(&mut op,&o);
        assert_eq!(op.navigation(&o,40),Ok(Navigation::Normal));
        o.frame=16;observe(&mut op,&o);
        let Navigation::Recover(plan)=op.navigation(&o,40).unwrap() else{panic!("expected stalled recovery");};
        assert_eq!(plan.trigger,nav::Trigger::Stalled);
        assert_eq!(plan.prior_frame,Some(1));
        assert_eq!(plan.blocked,Some(p(14.0)));
        assert!(!f::near(plan.via,p(14.0)));
        let wrong=nav::Plan{prior_frame:Some(2),..plan};
        assert_eq!(op.admit_recovery(&o,40,wrong),Err(f::Block::Unauthorized));
        o.actors.get_mut(&40).unwrap().order=f::Order::Move(p(13.0));
        assert_eq!(op.navigation(&o,40),Err(f::Block::ForeignOrder));
    }
    #[test]
    fn navigation_budget_exhaustion_and_no_site_timeout(){
        let mut op=start_navigation(1);
        let via=Pos{x:10.0,y:13.0};let look=Pos{x:13.0,y:13.0};
        let mut o=snapshot(1,10.0,None,None);o.sites=vec![via,look];
        let Navigation::Recover(plan)=op.navigation(&o,40).unwrap() else{panic!("recovery expected");};
        let i=op.admit_recovery(&o,40,plan).unwrap();op.record(40,Some(i),true,None);
        let mut o=snapshot(16,10.0,Some(14.0),None);
        o.actors.get_mut(&40).unwrap().order=f::Order::Move(via);observe(&mut op,&o);
        assert_eq!(op.navigation(&o,40),Err(f::Block::RecoveryBudget));
        let mut op=start_navigation(3);
        for frame in [1,16]{
            let o=snapshot(frame,10.0,None,None);observe(&mut op,&o);
            assert_eq!(op.navigation(&o,40),Err(f::Block::NoSite));
            op.record(40,None,false,Some(f::Block::NoSite));
        }
        assert_eq!(op.members()[&40].status,f::MemberStatus::Paused(f::Block::RouteTimeout));
    }
    #[test]
    fn recovery_requires_explicit_policy_and_visible_lookahead(){
        let mut op=Operation::new(decision(),grant(),0).unwrap();
        assert_eq!(op.enable_navigation(nav::Policy{team:7,..recovery_policy(3)}),Err(f::Block::InvalidDecision));
        let mut o=snapshot(1,10.0,None,None);
        let via=Pos{x:10.0,y:13.0};let look=Pos{x:13.0,y:13.0};o.sites=vec![via];
        observe(&mut op,&o);op.launch(&o,&BTreeSet::from([40,41])).unwrap();
        assert_eq!(op.navigation(&o,40),Ok(Navigation::Normal));
        let plan=nav::Plan{trigger:nav::Trigger::NoRoute,via,lookahead:look,prior_frame:None,blocked:None};
        assert_eq!(nav::geometry(&decision(),recovery_policy(3),Phase::Advancing,&o,40,plan),
            Err(f::Block::NoSite));
    }

    fn start_graph()->Operation{
        let mut op=Operation::new(decision(),grant(),0).unwrap();
        op.enable_navigation(recovery_policy(3)).unwrap();
        op.enable_graph(graph::Policy{task:10,team:6,separation:2.0}).unwrap();
        let o=snapshot(1,10.0,None,None);observe(&mut op,&o);
        op.launch(&o,&BTreeSet::from([40,41])).unwrap();
        op
    }
    fn cells(frame:u64)->graph::Snapshot{
        graph::Snapshot{frame,tiles:(4..=18).flat_map(|x|(4..=16).map(move |y|(x,y))).collect()}
    }
    #[test]
    fn missing_direct_edge_selects_cell_supported_detour(){
        let mut op=start_graph();
        let via=Pos{x:10.0,y:13.0};let look=Pos{x:13.0,y:13.0};
        let mut o=snapshot(1,10.0,None,None);o.sites=vec![p(14.0),via,look];
        let mut g=cells(1);g.tiles.remove(&(12,10));
        assert!(g.valid(&decision(),&o));
        op.begin_graph(&o,&g);
        let Navigation::Recover(plan)=op.navigation(&o,40).unwrap() else{panic!("expected edge detour");};
        assert_eq!(plan.trigger,nav::Trigger::NoRoute);
        assert_eq!((plan.via,plan.lookahead),(via,look));
        g.tiles.remove(&(11,12));op.begin_graph(&o,&g);
        assert_eq!(op.navigation(&o,40),Err(f::Block::NoSite));
    }
    #[test]
    fn graph_rotates_actor_priority_and_subsequent_actor_chooses_other_endpoint(){
        let mut op=start_graph();
        let alternate=Pos{x:13.0,y:12.0};
        let mut o=snapshot(1,10.0,None,None);o.sites=vec![p(14.0),alternate];
        op.begin_graph(&o,&cells(1));
        assert_eq!(op.dispatch_order(),vec![40,41]);
        let i=op.propose(&o,40).unwrap().unwrap();
        assert_eq!(i.action,f::Action::Move{point:p(14.0),toward:None});
        op.admit(&o,i).unwrap();op.record(40,Some(i),true,None);
        let i=op.propose(&o,41).unwrap().unwrap();
        assert_eq!(i.action,f::Action::Move{point:alternate,toward:None});
        op.admit(&o,i).unwrap();op.record(41,Some(i),true,None);
        assert_eq!(op.graph_audit().unwrap().closing.len(),2);
        o.frame=2;observe(&mut op,&o);op.begin_graph(&o,&cells(2));
        assert_eq!(op.dispatch_order(),vec![41,40]);
        let audit=op.graph_audit().unwrap();
        assert_eq!(audit.opening.len(),2);
        assert!(audit.opening.iter().all(|r|r.source==graph::Source::Pending));
    }
    #[test]
    fn peer_conflict_times_out_and_no_call_does_not_reserve(){
        let mut op=start_graph();
        let mut o=snapshot(1,10.0,Some(14.0),None);
        op.begin_graph(&o,&cells(1));
        let i=op.propose(&o,40).unwrap().unwrap();
        op.admit(&o,i).unwrap();op.record(40,Some(i),true,None);
        assert_eq!(op.navigation(&o,41),Err(f::Block::PeerConflict));
        op.record(41,None,false,Some(f::Block::PeerConflict));
        o.frame=16;o.actors.get_mut(&40).unwrap().order=f::Order::Move(p(14.0));
        observe(&mut op,&o);op.begin_graph(&o,&cells(16));
        assert_eq!(op.navigation(&o,41),Err(f::Block::PeerConflict));
        op.record(41,None,false,Some(f::Block::PeerConflict));
        assert_eq!(op.members()[&41].status,f::MemberStatus::Paused(f::Block::PeerTimeout));

        let mut op=start_graph();
        let o=snapshot(1,10.0,Some(14.0),None);op.begin_graph(&o,&cells(1));
        let i=op.propose(&o,40).unwrap().unwrap();
        op.admit(&o,i).unwrap();op.record(40,Some(i),false,Some(f::Block::SdkNotCalled));
        assert!(op.graph_audit().unwrap().closing.is_empty());
        assert!(op.propose(&o,41).unwrap().is_some());
    }

}
