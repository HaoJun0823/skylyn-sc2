//! Composition root: one observation sequence, exclusive Actor claims,
//! shared spending ledger, one synchronous native command boundary.
use crate::{economy as e, production as p, construction as c, budget as b, military as m, combat as f, operation as op, navigation as nav, local_graph as graph, portfolio as pf, handoff as h, fleet as fl, advisory as ad, feedback as fb, evaluation as ev, supply as u};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct Observation { pub production: p::Observation, pub mining: e::Observation }
#[derive(Debug, Clone)]
pub struct Decision { pub production: p::Decision, pub mining: e::Decision }
#[derive(Debug, Clone)]
pub struct Grant { pub producer: u64, pub miners: BTreeSet<u64> }
/// Explicit one-session policy for future accepted Probe acquisitions.
/// Not a grant over all owned Probes or proof of their factory of origin.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct WorkforceGrant {
    pub production_task:u64,
    pub producer:u64,
    pub mining_task:u64,
    pub max_new_workers:u32,
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum WorkerAdmission { Granted, LimitReached, IdentityConflict, MiningRejected(e::Block) }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct WorkerEvent { pub tag:u64, pub frame:u64, pub outcome:WorkerAdmission }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity { Task(u64), Guard }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    TrainProbe { nexus: u64 },
    Gather { worker: u64, mineral: u64 },
    BuildPylon { worker: u64, site: e::Pos },
    BuildGateway { worker: u64, site: e::Pos, power_source: u64 },
    TrainZealot { gateway: u64 },
    Combat { actor:u64, action:f::Action },
    Raid { actor:u64, phase:op::Phase, action:f::Action },
    RaidRecovery { actor:u64, phase:op::Phase, plan:nav::Plan },
}
/// True = SDK method returned, NOT native acceptance.
pub trait CommandSink {
    fn invoke(&mut self, command: Command) -> bool;
    /// A multi-task sink must explicitly implement task-scoped admission.
    /// Legacy native adapters fail closed rather than using the wrong scope.
    fn invoke_task(&mut self, _task:u64, _command:Command)->bool{false}
    /// Handoff mode never falls back to task-only or unscoped adapters.
    fn invoke_epoch(&mut self, _permit:h::Permit, _command:Command)->bool{false}
    /// Multi-Team scope is explicit and never falls back to older adapters.
    fn invoke_fleet(&mut self, _permit:fl::Permit, _command:Command)->bool{false}
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Call {
    pub frame:u64, pub task:u64, pub command:Command, pub sdk_returned:bool,
    pub witness:AdmissionWitness,
}
/// Read immediately before the sink invocation, not reconstructed from
/// end-of-step claims. A witness is internal evidence, not native acceptance.
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct AdmissionWitness {
    pub granted:bool,
    pub retired:bool,
    pub claim:Option<u64>,
    pub hold:Option<b::Hold>,
    pub attempt:Option<u32>,
    pub event_cursor:usize,
    pub task_epoch:Option<u64>,
    pub fleet_team:Option<u64>,
}
impl AdmissionWitness {
    fn capture(actor:u64,task:u64,grants:&BTreeSet<u64>,retired:&BTreeSet<u64>,
        claims:&BTreeMap<u64,u64>,budget:&b::Ledger)->Self{
        Self{granted:grants.contains(&actor),retired:retired.contains(&actor),
            claim:claims.get(&actor).copied(),hold:budget.holds().get(&task).copied(),
            attempt:None,event_cursor:budget.event_count(),task_epoch:None,fleet_team:None}
    }
    fn capture_attempt(actor:u64,task:u64,attempt:u32,grants:&BTreeSet<u64>,retired:&BTreeSet<u64>,
        claims:&BTreeMap<u64,u64>,budget:&b::Ledger)->Self{
        let mut witness=Self::capture(actor,task,grants,retired,claims,budget);
        witness.hold=budget.attempt_holds().get(&(task,attempt)).copied();
        witness.attempt=Some(attempt);
        witness
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InconsistentObservation, InvalidDecision, Unauthorized, Stale,
    Production(p::Reason), Mining(e::Block), Construction(c::Block), Military(m::Block), Combat(f::Block),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handoff {
    ToConstruction(u64), ReleasedToGuard(u64), ToMining(u64),
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct MilitaryAttemptAudit {
    pub task:u64,
    pub attempt:u32,
    pub gateway:u64,
    pub sdk_returned:Option<bool>,
    pub state:m::AttemptState,
    pub evidence_limit:u64,
    pub order_frame:Option<u64>,
    pub completed_frame:Option<u64>,
    pub candidates:BTreeSet<u64>,
    pub accepted:Option<m::Acquisition>,
}
#[derive(Debug,Clone,Copy,PartialEq)]
pub struct CombatEffectAudit {
    pub task:u64,
    pub actor:u64,
    pub admitted_frame:u64,
    pub action:f::Action,
    pub effect:f::Effect,
}

#[derive(Debug)]
pub struct StepReport {
    pub frame: u64,
    pub audit_bank:p::Cost,
    pub audit_before:BTreeMap<u64,b::Hold>,
    pub audit_after:BTreeMap<u64,b::Hold>,
    pub audit_attempt_before:BTreeMap<(u64,u32),b::Hold>,
    pub audit_attempt_after:BTreeMap<(u64,u32),b::Hold>,
    pub calls: Vec<Call>,
    pub production_block: Option<p::Reason>,
    pub mining_blocks: BTreeMap<u64, e::Block>,
    pub construction_block: Option<c::Block>,
    pub production_budget_block: Option<b::Block>,
    pub construction_budget_block: Option<b::Block>,
    pub handoffs: Vec<Handoff>,
    pub second_gateway_block: Option<c::Block>,
    pub second_gateway_budget_block: Option<b::Block>,
    pub gateway_block: Option<c::Block>,
    pub gateway_budget_block: Option<b::Block>,
    pub military_block: Option<m::Block>,
    pub military_budget_block: Option<b::Block>,
    pub new_grants: Vec<u64>,
    pub combat_assignments: Vec<u64>,
    pub combat_blocks: BTreeMap<u64,f::Block>,
    pub budget_events: Vec<b::Event>,
    pub workforce_event:Option<WorkerEvent>,
    pub supply_decision:Option<Result<u64,u::Reject>>,
    pub supply_block:Option<c::Block>,
    pub supply_budget_block:Option<b::Block>,
    /// Gateways that were granted and bound in the preceding accepted state
    /// but are absent from this observation. Diagnostic evidence only.
    pub lost_gateways:Vec<u64>,
    /// Cumulative post-step military Attempt snapshot for trace replay.
    pub military_attempts:Vec<MilitaryAttemptAudit>,
    /// Current observed ready Zealot tags and cumulative Gateway grant slots.
    pub observed_zealots:Vec<u64>,
    pub observed_gateways:BTreeMap<u64,m::Gateway>,
    pub enrolled_gateways:Vec<u64>,
    pub bound_gateways:Vec<u64>,
    /// Effects first recorded on this observation, not SDK acceptance.
    pub combat_effects:Vec<CombatEffectAudit>,
    pub operation:Option<op::Audit>,
    pub navigation:Option<op::NavigationAudit>,
    pub graph:Option<graph::Audit>,
    pub portfolio:Option<pf::Audit>,
    /// Immutable read-only recommendation attached to this accepted report.
    pub advisory:Option<ad::Audit>,
    pub feedback:Option<fb::Audit>,
    pub evaluation:Option<ev::Audit>,
}

pub struct Session {
    frame: u64,
    initial_frame:u64,
    supply_grant:Option<u::Grant>,
    supply_request:Option<u::Request>,
    supply_facts:Option<u::Facts>,
    extra_pylon:Option<c::Construction>,
    production: p::Production,
    mining: e::Mining,
    construction: Option<c::Construction>,
    gateway: Option<c::Construction>,
    second_gateway: Option<c::Construction>,
    military: Option<m::Production>,
    // Latest accepted legal Gateway observation, not caller-supplied current-frame claims.
    last_gateways:BTreeMap<u64,m::Gateway>,
    last_base:Option<(u64,e::Pos)>,
    defense: Option<f::Defense>,
    operation:Option<op::Operation>,
    portfolio:Option<pf::Portfolio>,
    retired: BTreeSet<u64>,
    grants: BTreeSet<u64>,
    build_grants: BTreeSet<u64>,
    claims: BTreeMap<u64, u64>,
    budget: b::Ledger,
    workforce:Option<WorkforceGrant>,
    // Cumulative grants: death/revocation never replenishes the cap.
    new_worker_grants:BTreeSet<u64>,
    workforce_events:Vec<WorkerEvent>,
}

impl Session {
    fn consistent(o: &Observation) -> bool {
        if o.production.frame != o.mining.frame
            || o.production.ready_probes.len() != o.mining.workers.len()
            || o.production.ready_probes.iter().any(|tag| !o.mining.workers.contains_key(tag)) {
            return false;
        }
        match (o.production.nexus, o.mining.base) {
            (Some(n), Some((tag, _))) => n.tag == tag && n.ready,
            (Some(n), None) => !n.ready,
            (None, None) => true,
            _ => false,
        }
    }

    fn consistent_build(o: &Observation, build: &c::Observation) -> bool {
        build.frame == o.mining.frame
            && build.builders.keys().all(|tag| o.mining.workers.contains_key(tag))
            && build.sites.keys().all(|tag| build.builders.contains_key(tag))
            && build.pylons.keys().all(|tag| !o.mining.workers.contains_key(tag)
                && o.production.nexus.map(|n| n.tag) != Some(*tag))
    }

    pub fn new(d: Decision, g: Grant, o: Observation) -> Result<Self, Error> {
        if !Self::consistent(&o) { return Err(Error::InconsistentObservation); }
        if d.production.id == d.mining.id || d.production.fixed_nexus != d.mining.fixed_base
            || d.mining.workers.contains(&d.production.fixed_nexus) {
            return Err(Error::InvalidDecision);
        }
        if g.producer != d.production.fixed_nexus || !d.mining.workers.is_subset(&g.miners)
            || g.miners.contains(&g.producer) || g.miners.contains(&0)
            || g.miners.iter().any(|tag| !o.mining.workers.contains_key(tag)) {
            return Err(Error::Unauthorized);
        }
        let frame = o.production.frame;
        let last_base=o.mining.base;
        let mut claims = BTreeMap::from([(g.producer, d.production.id)]);
        claims.extend(d.mining.workers.iter().map(|&tag| (tag, d.mining.id)));
        let mut grants = g.miners;
        grants.insert(g.producer);
        let production = p::Production::new(d.production, p::Grant { nexus: g.producer, epoch: 1 },
            o.production).map_err(Error::Production)?;
        let mining = e::Mining::new(d.mining, o.mining).map_err(Error::Mining)?;
        Ok(Self { frame, initial_frame:frame, supply_grant:None,supply_request:None,
            supply_facts:None,extra_pylon:None,production, mining, grants, claims,
            construction: None, gateway: None, second_gateway: None, military: None, last_gateways:BTreeMap::new(), last_base, defense:None, operation:None, portfolio:None, retired: BTreeSet::new(), build_grants: BTreeSet::new(), budget: b::Ledger::default(),
            workforce:None,new_worker_grants:BTreeSet::new(),workforce_events:Vec::new() })
    }

    // Separate construction authority: a mining grant alone is insufficient.
    pub fn new_with_construction(d: Decision, g: Grant, o: Observation,
        cd: c::Decision, build_grants: BTreeSet<u64>, co: c::Observation) -> Result<Self, Error> {
        if !Self::consistent(&o) || !Self::consistent_build(&o, &co) {
            return Err(Error::InconsistentObservation);
        }
        if cd.id == d.production.id || cd.id == d.mining.id || cd.fixed_base != d.mining.fixed_base {
            return Err(Error::InvalidDecision);
        }
        if !cd.allowed_builders.is_subset(&build_grants)
            || !build_grants.is_subset(&g.miners) || !cd.allowed_builders.is_subset(&d.mining.workers) {
            return Err(Error::Unauthorized);
        }
        let construction = c::Construction::new(cd, c::Kind::Pylon, &c::BuildView::from(&co), &o.mining).map_err(Error::Construction)?;
        let mut s = Self::new(d, g, o)?;
        s.construction = Some(construction);
        s.build_grants = build_grants;
        Ok(s)
    }


    fn consistent_military(o: &Observation, co: &c::Observation, mo: &m::Observation) -> bool {
        if mo.frame != o.mining.frame
            || !mo.builders.keys().all(|tag| o.mining.workers.contains_key(tag))
            || !mo.sites.keys().all(|tag| mo.builders.contains_key(tag)) { return false; }
        let mut tags: BTreeSet<_> = o.mining.workers.keys().copied().collect();
        if let Some(n) = o.production.nexus { if !tags.insert(n.tag) { return false; } }
        co.pylons.keys().chain(mo.gateways.keys()).chain(mo.ready_zealots.iter())
            .all(|&tag| tag != 0 && tags.insert(tag))
    }

    /// One shared Session, two construction tasks and one counted production
    /// task. Explicit priority policy: PylonFirst, then Probe, Gateway, Zealots.
    pub fn new_with_military(d: Decision, g: Grant, o: Observation,
        pd: c::Decision, build_grants: BTreeSet<u64>, co: c::Observation,
        gd: c::Decision, md: m::Decision, mg: m::Grant, mo: m::Observation) -> Result<Self, Error> {
        if !Self::consistent_military(&o, &co, &mo) { return Err(Error::InconsistentObservation); }
        let ids = BTreeSet::from([d.production.id,d.mining.id,pd.id,gd.id,md.id,md.team_id]);
        if ids.len() != 6 || ids.contains(&0) || md.gateway_task != gd.id
            || gd.fixed_base != pd.fixed_base || pd.priority != c::Priority::PylonFirst
            || gd.priority != c::Priority::PylonFirst
            || !gd.allowed_builders.is_subset(&build_grants)
            || !gd.allowed_builders.is_subset(&d.mining.workers) {
            return Err(Error::InvalidDecision);
        }
        let view = mo.build_view(&co,None);
        let gateway = c::Construction::new(gd,c::Kind::Gateway,&view,&o.mining).map_err(Error::Construction)?;
        let military = m::Production::new(md,mg,&mo).map_err(Error::Military)?;
        let mut s = Self::new_with_construction(d,g,o,pd,build_grants,co)?;
        s.gateway = Some(gateway);
        s.military = Some(military);
        s.last_gateways=mo.gateways.clone();
        Ok(s)
    }

    /// One explicitly authorized continuous defense task. No automatic
    /// conversion of a production/roster grant into combat authority.
    pub fn enable_defense(&mut self,d:f::Decision,g:f::Grant)->Result<(),Error>{
        let m=self.military.as_ref().ok_or(Error::InvalidDecision)?;
        let p=self.construction.as_ref().ok_or(Error::InvalidDecision)?;
        let gw=self.gateway.as_ref().ok_or(Error::InvalidDecision)?;
        if self.defense.is_some() || self.operation.is_some() || self.portfolio.is_some() || d.team!=m.decision().team_id
            || d.fixed_base!=self.production.decision().fixed_nexus
            || [self.production.decision().id,self.mining.id(),p.decision().id,
                gw.decision().id,m.decision().id,m.decision().team_id].contains(&d.id)
            || self.second_gateway.as_ref().map_or(false,|g|g.decision().id==d.id)
            || self.supply_grant.as_ref().map_or(false,|g|g.task==d.id)
            || self.extra_pylon.as_ref().map_or(false,|c|c.decision().id==d.id)
            || g.max_members>m.decision().count {
            return Err(Error::InvalidDecision);
        }
        self.defense=Some(f::Defense::new(d,g,self.frame).map_err(Error::Combat)?);
        Ok(())
    }
    pub fn defense(&self)->Option<&f::Defense>{self.defense.as_ref()}
    pub fn cancel_defense(&mut self){
        if let Some(d)=&mut self.defense{d.cancel();}
        self.reconcile_claims();
    }
    /// One explicit active-operation scope. This preview does not
    /// implicitly convert a defense grant or reassign a released Actor.
    pub fn enable_operation(&mut self,d:op::Decision,g:op::Grant)->Result<(),Error>{
        let m=self.military.as_ref().ok_or(Error::InvalidDecision)?;
        let p=self.construction.as_ref().ok_or(Error::InvalidDecision)?;
        let gw=self.gateway.as_ref().ok_or(Error::InvalidDecision)?;
        if self.operation.is_some() || self.defense.is_some() || self.portfolio.is_some()
            || d.team!=m.decision().team_id || d.fixed_base!=self.production.decision().fixed_nexus
            || !matches!(self.last_base,Some((tag,pos)) if tag==d.fixed_base && f::near(pos,d.home))
            || [self.production.decision().id,self.mining.id(),p.decision().id,gw.decision().id,
                m.decision().id,m.decision().team_id].contains(&d.id)
            || self.second_gateway.as_ref().map_or(false,|g|g.decision().id==d.id)
            || self.supply_grant.as_ref().map_or(false,|g|g.task==d.id)
            || self.extra_pylon.as_ref().map_or(false,|g|g.decision().id==d.id)
            || d.members>m.decision().count{
            return Err(Error::InvalidDecision);
        }
        self.operation=Some(op::Operation::new(d,g,self.frame).map_err(Error::Combat)?);
        Ok(())
    }
    /// Independent, explicit navigation grant. Legacy operation decisions
    /// never gain lateral movement or stall recovery implicitly.
    pub fn enable_operation_with_navigation(&mut self,d:op::Decision,g:op::Grant,n:nav::Policy)->Result<(),Error>{
        if !n.valid(&d){return Err(Error::InvalidDecision);}
        self.enable_operation(d,g)?;
        self.operation.as_mut().expect("operation installed").enable_navigation(n).map_err(Error::Combat)
    }
    pub fn enable_operation_with_graph(&mut self,d:op::Decision,g:op::Grant,n:nav::Policy,p:graph::Policy)->Result<(),Error>{
        if !p.valid(&d) || !n.valid(&d){return Err(Error::InvalidDecision);}
        self.enable_operation_with_navigation(d,g,n)?;
        self.operation.as_mut().expect("operation installed").enable_graph(p).map_err(Error::Combat)
    }
    /// A fixed, explicitly authorized portfolio within the existing production
    /// Team. Each entry receives its own operation and graph scope. Atomic
    /// installation; no reuse of formerly assigned Actors or task IDs.
    pub fn enable_portfolio(&mut self,entries:Vec<pf::Entry>)->Result<(),Error>{
        self.validate_portfolio_entries(&entries,None)?;
        self.portfolio=Some(pf::Portfolio::new(entries,self.frame).map_err(Error::Combat)?);Ok(())
    }
    fn validate_portfolio_entries(&self,entries:&[pf::Entry],fleet:Option<&fl::Fleet>)->Result<(),Error>{
        let m=self.military.as_ref().ok_or(Error::InvalidDecision)?;
        let p=self.construction.as_ref().ok_or(Error::InvalidDecision)?;
        let gw=self.gateway.as_ref().ok_or(Error::InvalidDecision)?;
        let reserved=|id|[self.production.decision().id,self.mining.id(),p.decision().id,gw.decision().id,
            m.decision().id,m.decision().team_id].contains(&id)
            || self.second_gateway.as_ref().map_or(false,|g|g.decision().id==id)
            || self.supply_grant.as_ref().map_or(false,|g|g.task==id)
            || self.extra_pylon.as_ref().map_or(false,|g|g.decision().id==id);
        if self.operation.is_some() || self.defense.is_some() || self.portfolio.is_some()
            || fleet.map_or(false,|f|f.teams.keys().any(|&id|reserved(id)))
            || entries.iter().any(|e|{
                let d=e.decision;
                !fleet.map_or(d.team==m.decision().team_id,|f|f.teams.contains_key(&d.team))
                    || d.fixed_base!=self.production.decision().fixed_nexus
                    || !matches!(self.last_base,Some((tag,pos)) if tag==d.fixed_base && f::near(pos,d.home))
                    || reserved(d.id) || d.members>m.decision().count
            }){
            return Err(Error::InvalidDecision);
        }
        Ok(())
    }
    /// New explicit combat Teams over the existing authorized production
    /// reserve. Install all grants and tasks atomically, including epoch mode.
    pub fn enable_fleet(&mut self,teams:Vec<fl::TeamGrant>,entries:Vec<pf::Entry>,separation:f32)->Result<(),Error>{
        let m=self.military.as_ref().ok_or(Error::InvalidDecision)?;
        let f=fl::Fleet::new(teams,&entries,m.decision().team_id,m.grant_capacity(),separation).ok_or(Error::InvalidDecision)?;
        self.validate_portfolio_entries(&entries,Some(&f))?;
        let mut p=pf::Portfolio::new(entries,self.frame).map_err(Error::Combat)?;
        p.handoff=Some(h::Book::default());p.fleet=Some(f);self.portfolio=Some(p);Ok(())
    }
    /// Separate opt-in: existing enable_fleet() remains a fixed partition.
    pub fn enable_adaptive_fleet(&mut self,teams:Vec<fl::TeamGrant>,entries:Vec<pf::Entry>,separation:f32)->Result<(),Error>{
        self.enable_fleet(teams,entries,separation)?;
        self.portfolio.as_mut().expect("installed").fleet.as_mut().expect("fleet").enable_adaptive();
        Ok(())
    }
    /// Opt-in read-only L1 diagnostic after every accepted adaptive step.
    /// No extra command, grant or authorization path is installed.
    pub fn enable_advisory_fleet(&mut self,teams:Vec<fl::TeamGrant>,entries:Vec<pf::Entry>,separation:f32)->Result<(),Error>{
        self.enable_adaptive_fleet(teams,entries,separation)?;
        self.portfolio.as_mut().expect("installed").advisory=true;Ok(())
    }
    /// Separate opt-in: raw advice remains diagnostic and the feedback
    /// hint is the stable publication. No new authorization API.
    pub fn enable_feedback_fleet(&mut self,teams:Vec<fl::TeamGrant>,entries:Vec<pf::Entry>,separation:f32)->Result<(),Error>{
        self.enable_advisory_fleet(teams,entries,separation)?;
        self.portfolio.as_mut().expect("installed").feedback=Some(fb::State::default());Ok(())
    }
    /// Opt-in measurement only. Does not change feedback, permits or dispatch.
    pub fn enable_evaluation_fleet(&mut self,teams:Vec<fl::TeamGrant>,entries:Vec<pf::Entry>,separation:f32)->Result<(),Error>{
        self.enable_feedback_fleet(teams,entries,separation)?;
        self.portfolio.as_mut().expect("installed").evaluation=Some(ev::State::default());Ok(())
    }
    /// Optional 13.4 mode. Existing 13.3 callers cannot transfer or use
    /// epoch-scoped calls without this explicit installation.
    pub fn enable_portfolio_with_handoff(&mut self,entries:Vec<pf::Entry>)->Result<(),Error>{
        self.enable_portfolio(entries)?;
        self.portfolio.as_mut().expect("installed portfolio").handoff=Some(h::Book::default());Ok(())
    }
    /// External L1 request after the source's observed return. Not a command;
    /// future accepted observations must satisfy the quiet window.
    pub fn request_handoff(&mut self,g:h::Grant)->Result<(),h::Reject>{
        self.request_transfer(g,false)
    }
    /// Explicit L1 authorization for a single cross-Team quota+Actor move.
    /// Merely requesting it changes neither membership nor quota.
    pub fn request_fleet_transfer(&mut self,g:h::Grant)->Result<(),h::Reject>{
        self.request_transfer(g,true)
    }
    /// Native experiment adapter only: require a current published stable
    /// recommendation, exact operator envelope and then the existing request
    /// path. Report is from the immediately preceding synchronous step.
    pub fn request_published_fleet_transfer(&mut self,report:&StepReport,run:&str,
        request:&crate::approval::Request)->Result<(),h::Reject>{
        if report.frame!=self.frame || report.evaluation.is_none()
            || !self.portfolio.as_ref().map_or(false,|p|p.evaluation.is_some()){return Err(h::Reject::InvalidGrant);}
        let hint=report.feedback.as_ref().and_then(|f|f.hint).ok_or(h::Reject::InvalidGrant)?;
        // Independently compare against the live Session publisher, never
        // trust a caller-constructed StepReport as publication authority.
        if self.portfolio.as_ref().and_then(|p|p.feedback.as_ref()).and_then(|f|f.published())!=Some(hint){
            return Err(h::Reject::Unauthorized);
        }
        let grant=request.grant_if_exact(run,self.frame,hint).ok_or(h::Reject::InvalidGrant)?;
        self.request_fleet_transfer(grant)
    }
    fn request_transfer(&mut self,g:h::Grant,cross:bool)->Result<(),h::Reject>{
        let p=self.portfolio.as_mut().ok_or(h::Reject::Disabled)?;
        let book=p.handoff.as_mut().ok_or(h::Reject::Disabled)?;
        if g.from==g.to || g.expected_epoch!=1 || g.expires<=self.frame{return Err(h::Reject::InvalidGrant);}
        let source=p.tasks.get(&g.from).ok_or(h::Reject::InvalidGrant)?;
        let target=p.tasks.get(&g.to).ok_or(h::Reject::InvalidGrant)?;
        let from=source.operation.decision().team;let to=target.operation.decision().team;
        if cross{
            let f=p.fleet.as_ref().filter(|f|f.quotas.is_some()).ok_or(h::Reject::Disabled)?;
            if !f.can_transfer(g.actor,from,to){return Err(h::Reject::Unauthorized);}
            // Donor Team must have no remaining live/waiting task.
            if !f.terminal_teams.contains(&from) || p.tasks.values().any(|t|t.operation.decision().team==from &&
                !matches!(t.operation.phase(),op::Phase::Finished|op::Phase::Paused|op::Phase::Cancelled)){
                return Err(h::Reject::SourceNotSettled);
            }
            // Only one outstanding cross-Team grant, and no issue/cancel
            // churn in one accepted-frame boundary. Same-Team grants exempt.
            if book.records.values().any(|r|{
                let a=p.tasks[&r.grant.from].operation.decision().team;
                let b=p.tasks[&r.grant.to].operation.decision().team;
                a!=b && (r.status==h::Status::Pending || r.issued_frame==self.frame
                    || matches!(r.status,h::Status::Cancelled|h::Status::Invalidated)
                        && r.ended_frame==Some(self.frame))
            }){return Err(h::Reject::Capacity);}
        }else if p.fleet.as_ref().map_or(false,|f|from!=to || !f.allows(g.actor,from)){
            return Err(h::Reject::Unauthorized);
        }
        if target.operation.phase()!=op::Phase::Waiting || g.expires>target.operation.decision().launch_deadline{
            return Err(h::Reject::TargetUnavailable);
        }
        if !self.grants.contains(&g.actor) || self.retired.contains(&g.actor)
            || self.claims.contains_key(&g.actor)
            || self.military.as_ref().and_then(|m|m.roster().get(&g.actor))!=Some(&m::MemberState::Guard){
            return Err(h::Reject::Unauthorized);
        }
        if !h::settled(&source.operation,g.actor){return Err(h::Reject::SourceNotSettled);}
        book.request(g,self.frame)
    }
    pub fn cancel_handoff(&mut self,id:u64)->bool{
        let frame=self.frame;
        self.portfolio.as_mut().and_then(|p|p.handoff.as_mut()).map_or(false,|b|b.cancel(id,frame))
    }
    /// Read-only diagnostic check. A matching permit is not a submission API.
    /// Player authority, current claim, roster, phase and tenure must all hold.
    pub fn permit_is_current(&self,permit:h::Permit)->bool{
        self.portfolio.as_ref().map_or(false,|p|p.fleet.is_none()) && self.task_permit_current(permit)
    }
    pub fn fleet_permit_is_current(&self,permit:fl::Permit)->bool{
        self.task_permit_current(permit.task) && self.portfolio.as_ref().map_or(false,|p|
            p.operation(permit.task.task).map_or(false,|op|op.decision().team==permit.team)
                && p.fleet.as_ref().map_or(false,|f|f.allows(permit.task.actor,permit.team)))
    }
    fn task_permit_current(&self,permit:h::Permit)->bool{
        self.grants.contains(&permit.actor) && !self.retired.contains(&permit.actor)
            && self.claims.get(&permit.actor)==Some(&permit.task)
            && self.military.as_ref().and_then(|m|m.roster().get(&permit.actor))==Some(&m::MemberState::Assigned(permit.task))
            && self.portfolio.as_ref().map_or(false,|p|p.operation(permit.task).map_or(false,|op|op.active(permit.actor))
                && p.handoff.as_ref().map_or(false,|b|b.matches(permit,self.frame,permit.actor,permit.task)))
    }
    pub fn portfolio(&self)->Option<&pf::Portfolio>{self.portfolio.as_ref()}
    pub fn request_portfolio_return(&mut self,task:u64)->bool{
        self.portfolio.as_mut().and_then(|p|p.tasks.get_mut(&task))
            .map_or(false,|t|t.operation.request_return())
    }
    pub fn cancel_portfolio_task(&mut self,task:u64)->bool{
        let Some(t)=self.portfolio.as_mut().and_then(|p|p.tasks.get_mut(&task)) else{return false;};
        if matches!(t.operation.phase(),op::Phase::Finished|op::Phase::Paused|op::Phase::Cancelled){return false;}
        t.operation.cancel();
        self.reconcile_claims();true
    }
    pub fn operation(&self)->Option<&op::Operation>{self.operation.as_ref()}
    /// Player/L1 recall differs from withdrawal of task authority.
    /// It is queued for the next accepted observation; no immediate SDK call.
    pub fn request_operation_return(&mut self)->bool{
        self.operation.as_mut().map_or(false,|op|op.request_return())
    }
    pub fn cancel_operation(&mut self){
        if let Some(op)=&mut self.operation{op.cancel();}
        self.reconcile_claims();
    }
    fn consistent_combat(o:&Observation,co:&c::Observation,mo:&m::Observation,fo:&f::Observation)->bool{
        if fo.frame!=o.mining.frame || fo.sites.len()>f::MAX_SITES
            || fo.actors.len()!=mo.ready_zealots.len()
            || !fo.actors.keys().all(|t|mo.ready_zealots.contains(t))
            || !fo.sites.iter().all(|p|p.valid()){
            return false;
        }
        let mut tags:BTreeSet<_>=o.mining.workers.keys().chain(o.mining.patches.keys())
            .chain(co.pylons.keys()).chain(mo.gateways.keys()).chain(mo.ready_zealots.iter()).copied().collect();
        if let Some(n)=o.production.nexus{tags.insert(n.tag);}
        if !fo.enemies.iter().all(|(&t,e)|t!=0 && !tags.contains(&t) && e.pos.valid()){
            return false;
        }
        fo.actors.values().all(|a|a.pos.valid() && a.in_range.is_subset(&a.attackable)
            && a.attackable.iter().all(|t|fo.enemies.contains_key(t))
            && match a.order{f::Order::Move(p)=>p.valid(),f::Order::Attack(t)=>t!=0,_=>true})
    }

    /// Explicit L1 commitment for a second Gateway; no implicit builder rights.
    pub fn enable_second_gateway(&mut self, d:c::Decision, o:&Observation,
        co:&c::Observation, mo:&m::Observation)->Result<(),Error>{
        let first=self.gateway.as_ref().ok_or(Error::InvalidDecision)?;
        let military=self.military.as_ref().ok_or(Error::InvalidDecision)?;
        let pylon=self.construction.as_ref().ok_or(Error::InvalidDecision)?;
        if self.frame!=self.initial_frame || o.production.frame!=self.frame
            || !Self::consistent_military(o,co,mo) || self.second_gateway.is_some()
            || d.fixed_base!=first.decision().fixed_base
            || d.priority!=c::Priority::PylonFirst
            || [self.production.decision().id,self.mining.id(),first.decision().id,
                pylon.decision().id,military.decision().id,military.decision().team_id].contains(&d.id)
            || self.supply_grant.as_ref().map_or(false,|g|g.task==d.id)
            || self.defense.as_ref().map_or(false,|g|g.decision().id==d.id)
            || self.operation.as_ref().map_or(false,|g|g.decision().id==d.id)
            || self.portfolio.as_ref().map_or(false,|p|p.identity_in_use(d.id))
            || !d.allowed_builders.is_subset(&self.build_grants)
            || !d.allowed_builders.is_subset(&self.grants) {
            return Err(Error::InvalidDecision);
        }
        self.second_gateway=Some(c::Construction::new(d,c::Kind::Gateway,
            &mo.build_view(co,None),&o.mining).map_err(Error::Construction)?);
        Ok(())
    }
    pub fn second_gateway(&self)->Option<&c::Construction>{self.second_gateway.as_ref()}
    pub fn cancel_second_gateway(&mut self){
        if let Some(g)=&mut self.second_gateway{g.cancel();}
        self.reconcile_claims();
    }
    pub fn gateway(&self) -> Option<&c::Construction> { self.gateway.as_ref() }
    pub fn military(&self) -> Option<&m::Production> { self.military.as_ref() }
    /// Explicit operator authorization of a second observed Gateway.
    /// The next step rechecks presence, readiness, power and ability.
    pub fn authorize_additional_gateway(&mut self, tag: u64, observation: &m::Observation) -> Result<(), m::Block> {
        if observation.frame != self.frame || observation.gateways.get(&tag)!=self.last_gateways.get(&tag)
            || !self.last_gateways.get(&tag).map_or(false, |g| g.progress == 1.0 && g.powered && g.pos.valid()
                && g.idle && !g.zealot_order && g.train_available==Some(true)) {
            return Err(m::Block::DependencyUnavailable);
        }
        if tag == 0 || self.retired.contains(&tag) || self.grants.contains(&tag)
            || self.claims.contains_key(&tag) { return Err(m::Block::Unauthorized); }
        let m = self.military.as_mut().ok_or(m::Block::Inactive)?;
        m.bind_additional(tag)?;
        self.grants.insert(tag);
        self.claims.insert(tag,m.decision().id);
        Ok(())
    }
    pub fn cancel_gateway(&mut self) {
        if let Some(g) = &mut self.gateway { g.cancel(); }
        self.reconcile_claims();
    }
    pub fn cancel_military(&mut self) {
        if let Some(m) = &mut self.military { m.cancel(); }
        self.reconcile_claims();
    }
    /// Opt-in before the first observation step. No new native command
    /// path, producer substitution, automatic retry or new builder grant.
    pub fn enable_workforce(&mut self,policy:p::BatchPolicy,g:WorkforceGrant)->Result<(),Error>{
        let d=self.production.decision();
        if self.workforce.is_some() || g.production_task!=d.id || g.producer!=d.fixed_nexus
            || g.mining_task!=self.mining.id() || g.max_new_workers>policy.count
            || self.activity(g.producer)!=Some(Activity::Task(d.id))
            || self.mining.status()!=e::Status::Running{
            return Err(Error::Unauthorized);
        }
        self.production.enable_batch(policy).map_err(Error::Production)?;
        self.workforce=Some(g);
        Ok(())
    }
    pub fn workforce_grant(&self)->Option<WorkforceGrant>{self.workforce}
    pub fn new_worker_grants(&self)->&BTreeSet<u64>{&self.new_worker_grants}
    pub fn workforce_events(&self)->&[WorkerEvent]{&self.workforce_events}
    pub fn active_new_workers(&self)->usize{
        self.new_worker_grants.iter().filter(|&&tag|
            self.activity(tag)==Some(Activity::Task(self.mining.id())) && self.mining.active(tag)).count()
    }

    fn observe_workforce(&mut self,o:&Observation,r:&mut StepReport){
        let Some(g)=self.workforce else{return;};
        let Some(a)=self.production.acquisitions().last().copied() else{return;};
        if a.evidence.frame!=r.frame{return;}
        let tag=a.evidence.tag;
        let outcome=if self.new_worker_grants.len()>=g.max_new_workers as usize{
            WorkerAdmission::LimitReached
        }else if tag==0 || tag==g.producer || self.retired.contains(&tag)
            || self.grants.contains(&tag) || self.claims.contains_key(&tag)
            || o.mining.patches.contains_key(&tag){
            WorkerAdmission::IdentityConflict
        }else{
            match self.mining.add_worker(tag){
                Ok(())=>{
                    // All three updates are synchronous and no SDK call
                    // can occur between membership, grant and claim.
                    self.new_worker_grants.insert(tag);
                    self.grants.insert(tag);
                    self.claims.insert(tag,g.mining_task);
                    WorkerAdmission::Granted
                }
                Err(block)=>WorkerAdmission::MiningRejected(block),
            }
        };
        let ev=WorkerEvent{tag,frame:r.frame,outcome};
        self.workforce_events.push(ev);
        r.workforce_event=Some(ev);
    }

    /// Explicit pre-session future construction scope; not a task.
    pub fn enable_supply(&mut self,g:u::Grant)->Result<(),Error>{
        let p=self.construction.as_ref().ok_or(Error::InvalidDecision)?;
        if self.frame!=self.initial_frame || self.supply_grant.is_some()
            || self.extra_pylon.is_some() || g.task==0 || g.expires<=self.frame
            || g.base!=self.production.decision().fixed_nexus
            || [self.production.decision().id,self.mining.id(),p.decision().id].contains(&g.task)
            || self.gateway.as_ref().map_or(false,|c|c.decision().id==g.task)
            || self.second_gateway.as_ref().map_or(false,|c|c.decision().id==g.task)
            || self.military.as_ref().map_or(false,|m|[m.decision().id,m.decision().team_id].contains(&g.task))
            || self.defense.as_ref().map_or(false,|d|d.decision().id==g.task)
            || self.operation.as_ref().map_or(false,|d|d.decision().id==g.task)
            || self.portfolio.as_ref().map_or(false,|p|p.identity_in_use(g.task))
            || !g.budget.valid() || g.budget.supply!=0.0
            || !g.min_radius.is_finite() || !g.max_radius.is_finite()
            || g.min_radius<p.decision().min_radius || g.max_radius>p.decision().max_radius
            || g.max_radius<=g.min_radius || g.builders.is_empty(){
            return Err(Error::InvalidDecision);
        }
        if !g.builders.is_subset(&self.build_grants)
            || !g.builders.is_subset(&self.grants){
            return Err(Error::Unauthorized);
        }
        self.supply_grant=Some(g);
        Ok(())
    }

    pub fn supply_facts(&self)->Option<&u::Facts>{self.supply_facts.as_ref()}
    pub fn extra_pylon(&self)->Option<&c::Construction>{self.extra_pylon.as_ref()}
    pub fn supply_grant(&self)->Option<&u::Grant>{self.supply_grant.as_ref()}

    fn supply_scope(&self,r:&u::Request)->Result<(),u::Reject>{
        let g=self.supply_grant.as_ref().ok_or(u::Reject::Unauthorized)?;
        if self.extra_pylon.is_some(){return Err(u::Reject::SlotUsed);}
        let d=&r.decision;
        if d.id!=g.task || d.fixed_base!=g.base || d.priority!=c::Priority::PylonFirst
            || d.allowed_builders.is_empty() || !d.allowed_builders.is_subset(&g.builders)
            || !d.budget.fits(g.budget) || d.budget.supply!=0.0
            || !d.min_radius.is_finite() || !d.max_radius.is_finite()
            || d.min_radius<g.min_radius || d.max_radius>g.max_radius
            || d.max_radius<=d.min_radius || d.deadline>g.expires
            || d.deadline<=self.frame || !r.low_water.is_finite()
            || !(0.0..=8.0).contains(&r.low_water){
            return Err(u::Reject::InvalidDecision);
        }
        Ok(())
    }

    /// Called by L1 after a successful step. Only the latest validated
    /// report is accepted. No SDK call or task creation at this boundary.
    pub fn submit_supply(&mut self,r:u::Request)->Result<(),u::Reject>{
        self.supply_scope(&r)?;
        if self.supply_request.is_some(){return Err(u::Reject::SlotUsed);}
        let f=self.supply_facts.as_ref().ok_or(u::Reject::Stale)?;
        if r.based_on!=self.frame || f.frame!=self.frame{return Err(u::Reject::Stale);}
        if !f.permits(r.decision.fixed_base,&r.decision.allowed_builders,r.low_water){
            return Err(u::Reject::PreconditionsChanged);
        }
        self.supply_request=Some(r);
        Ok(())
    }

    /// Revocation closes the future slot and cancels any queued request
    /// or active extra task. No implied native cancel/refund.
    pub fn revoke_supply(&mut self){
        self.supply_grant=None;
        self.supply_request=None;
        self.supply_facts=None;
        if let Some(c)=&mut self.extra_pylon{c.cancel();}
        self.reconcile_claims();
    }

    fn supply_report(&self,o:&Observation,co:&c::Observation)->u::Facts{
        let first_ready=self.construction.as_ref().filter(|c|c.status()==c::Status::Completed)
            .and_then(|c|c.evidence()).map_or(false,|ev|
                co.pylons.get(&ev.tag).map_or(false,|p|p.progress==1.0 && p.pos.valid())
                && co.power_sources.get(&ev.tag).map_or(false,|r|r.is_finite() && *r>0.0));
        let gateway_ready=self.gateway.as_ref().map_or(true,|g|g.status()==c::Status::Completed);
        let eligible_builders=self.supply_grant.as_ref().map_or_else(BTreeSet::new,|g|
            g.builders.iter().copied().filter(|&tag|self.build_grants.contains(&tag)
                && self.activity(tag)==Some(Activity::Task(self.mining.id()))
                && self.mining.can_transfer(tag) && o.mining.workers.contains_key(&tag)).collect());
        u::Facts{frame:o.production.frame,base:o.mining.base.filter(|(_,pos)|pos.valid()).map(|(tag,_)|tag),
            free_supply:o.production.resources.supply,supply_cap:co.supply_cap,
            prerequisites_ready:first_ready && gateway_ready,
            no_unfinished_pylon:co.pylons.values().all(|p|p.progress==1.0 && p.pos.valid()),
            slot_open:self.extra_pylon.is_none() && self.supply_grant.as_ref().map_or(false,|g|g.expires>o.production.frame),
            eligible_builders}
    }

    fn accept_supply(&mut self,o:&Observation,co:&c::Observation,previous:u64,r:&mut StepReport){
        let Some(req)=self.supply_request.take() else{return;};
        let result=(||{
            self.supply_scope(&req)?;
            if req.based_on!=previous{return Err(u::Reject::Stale);}
            let f=self.supply_report(o,co);
            let d=req.decision;
            if !f.permits(d.fixed_base,&d.allowed_builders,req.low_water){
                return Err(u::Reject::PreconditionsChanged);
            }
            let id=d.id;
            let task=c::Construction::new(d,c::Kind::Pylon,&c::BuildView::from(co),&o.mining)
                .map_err(|_|u::Reject::InvalidDecision)?;
            self.extra_pylon=Some(task);
            Ok(id)
        })();
        r.supply_decision=Some(result);
    }

    pub fn production(&self) -> &p::Production { &self.production }
    pub fn mining(&self) -> &e::Mining { &self.mining }
    pub fn construction(&self) -> Option<&c::Construction> { self.construction.as_ref() }
    pub fn holds(&self) -> &BTreeMap<u64, b::Hold> { self.budget.holds() }
    pub fn military_holds(&self) -> &BTreeMap<(u64,u32),b::Hold> { self.budget.attempt_holds() }
    pub fn activity(&self, tag: u64) -> Option<Activity> {
        if !self.grants.contains(&tag) { return None; }
        Some(self.claims.get(&tag).copied().map_or(Activity::Guard, Activity::Task))
    }
    pub fn revoke(&mut self, tag: u64) { self.remove_grant(tag,false); }
    fn remove_grant(&mut self, tag: u64, lost: bool) {
        self.retired.insert(tag);
        self.grants.remove(&tag);
        self.build_grants.remove(&tag);
        self.claims.remove(&tag);
        if tag == self.production.decision().fixed_nexus { self.production.revoke(); }
        self.mining.revoke(tag);
        if let Some(c) = &mut self.construction { c.revoke(tag); }
        if let Some(g) = &mut self.gateway { g.revoke(tag); }
        if let Some(g) = &mut self.second_gateway { g.revoke(tag); }
        if let Some(c) = &mut self.extra_pylon { c.revoke(tag); }
        if let Some(m) = &mut self.military { m.revoke(tag,lost); }
        if let Some(d) = &mut self.defense { d.revoke(tag,lost); }
        if let Some(d) = &mut self.operation {d.revoke(tag,lost);}
        if let Some(p)=&mut self.portfolio{
            for t in p.tasks.values_mut(){t.operation.revoke(tag,lost);}
            if let Some(b)=&mut p.handoff{b.invalidate_actor(tag,self.frame);}
        }
        self.reconcile_claims();
    }
    pub fn cancel_mining(&mut self) { self.mining.cancel(); self.reconcile_claims(); }
    pub fn cancel_production(&mut self) { self.production.cancel(); self.reconcile_claims(); }
    pub fn cancel_construction(&mut self) {
        if let Some(c) = &mut self.construction { c.cancel(); }
        self.reconcile_claims();
    }

    fn reconcile_claims(&mut self) {
        let p_id = self.production.decision().id;
        let p_active = matches!(self.production.status(), p::Status::Waiting | p::Status::Running);
        let mining = &self.mining;
        let construction = &self.construction;
        let gateway = &self.gateway;
        let second_gateway=&self.second_gateway;
        let extra_pylon=&self.extra_pylon;
        let military = &self.military;
        let defense = &self.defense;
        let operation=&self.operation;
        let portfolio=&self.portfolio;
        let grants = &self.grants;
        let build_grants = &self.build_grants;
        self.claims.retain(|tag, task| grants.contains(tag) && if *task == p_id { p_active }
            else if *task == mining.id() { mining.active(*tag) }
            else {
                [construction.as_ref(),gateway.as_ref(),second_gateway.as_ref(),extra_pylon.as_ref()].into_iter().flatten().any(|c|
                    *task == c.decision().id && c.needs_builder()
                    && c.transferred_worker() == Some(*tag) && build_grants.contains(tag))
                || military.as_ref().map_or(false, |m| *task == m.decision().id
                    && m.active() && m.bound_gateways().contains(tag))
                || defense.as_ref().map_or(false,|d|*task==d.decision().id && d.active(*tag))
                || operation.as_ref().map_or(false,|d|*task==d.decision().id && d.active(*tag))
                || portfolio.as_ref().map_or(false,|p|p.operation(*task).map_or(false,|op|op.active(*tag)
                    && p.fleet.as_ref().map_or(true,|f|f.allows(*tag,op.decision().team))))
            });
        // Team metadata follows the single authoritative claim map.
        if let Some(m)=&mut self.military{
            let released:Vec<_>=m.roster().iter().filter_map(|(&tag,state)|match *state{
                m::MemberState::Assigned(task) if self.claims.get(&tag)!=Some(&task)=>Some((tag,task)),
                _=>None,
            }).collect();
            for (tag,task) in released{m.release_member(tag,task);}
        }
    }

    fn reconcile_budget(&mut self, o: &Observation, co: Option<&c::Observation>) {
        // Later world evidence + current idle producer reconciles the
        // conservative hold against a fresh bank, not causal proof.
        if let (Some(a), Some(ev)) = (self.production.attempt(), self.production.evidence()) {
            if a.sdk_call == p::SdkCall::Returned
                && ev.frame > a.admitted_frame && !self.retired.contains(&self.production.decision().fixed_nexus)
                && o.production.nexus.map_or(false, |n|
                    n.tag==self.production.decision().fixed_nexus && n.ready && n.idle && !n.probe_order_observed) {
                self.budget.reconcile(self.production.decision().id, ev.frame);
            }
        }
        if let Some(co)=co{
            let view=c::BuildView::from(co);
            for c in [self.construction.as_ref(),self.extra_pylon.as_ref()].into_iter().flatten(){
                Self::reconcile_build_budget(&mut self.budget,c,&view,o);
            }
        }
    }

    fn reconcile_build_budget(budget: &mut b::Ledger, c: &c::Construction, co: &c::BuildView, o: &Observation) {
            if let (Some(a), Some(ev)) = (c.attempt(), c.evidence()) {
                if a.sdk_returned == Some(true) && ev.start_frame > a.frame
                    && ev.last_seen_frame == co.frame && co.structures.contains_key(&ev.tag)
                    && o.mining.workers.get(&a.builder).map_or(false, |w| w.order == e::Order::Idle) {
                    budget.reconcile(c.decision().id, ev.start_frame);
                }
            }
    }

    fn return_builder(&mut self, report: &mut StepReport) {
        if let Some(mut c) = self.construction.take() {
            self.return_build_worker(&mut c,report);
            self.construction = Some(c);
        }
        if let Some(mut g) = self.gateway.take() {
            self.return_build_worker(&mut g,report);
            self.gateway = Some(g);
        }
        if let Some(mut g)=self.second_gateway.take(){
            self.return_build_worker(&mut g,report);
            self.second_gateway=Some(g);
        }
        if let Some(mut c)=self.extra_pylon.take(){
            self.return_build_worker(&mut c,report);
            self.extra_pylon=Some(c);
        }
    }
    fn return_build_worker(&mut self, c: &mut c::Construction, report: &mut StepReport) {
        if c.needs_builder() { return; }
        // A timeout/cancel with an unresolved native attempt is not a safe
        // handoff. Keep the actor in passive Guard until later world evidence
        // or an explicit no-call; do not invent a native cancellation.
        if !c.attempt().map_or(false, |a| a.sdk_returned == Some(false))
            && c.evidence().is_none() { return; }
        let Some(tag) = c.transferred_worker() else { return; };
        // Construction has no Actor claim after start or pause. Native
        // orders can still be in flight; wait for observed idle before
        // returning to mining. No regrant, no paused-task resurrection.
        if !self.grants.contains(&tag) { c.clear_transfer(); return; }
        if self.claims.contains_key(&tag) { return; }
        if self.mining.return_transferred(tag) {
            self.claims.insert(tag, self.mining.id());
            c.clear_transfer();
            report.handoffs.push(Handoff::ToMining(tag));
        } else if self.mining.status() != e::Status::Running {
            c.clear_transfer();
        }
    }

    fn dispatch_production(&mut self, o: &Observation, sink: &mut impl CommandSink, r: &mut StepReport) {
        let d = self.production.decision();
        if self.activity(d.fixed_nexus) != Some(Activity::Task(d.id))
            || self.production.status() != p::Status::Waiting { return; }
        let proposal = match self.production.propose() {
            Ok(i) => i, Err(reason) => {
                if reason==p::Reason::BudgetExceeded{self.production.pause_batch_budget();}
                r.production_block = Some(reason); return;
            }
        };
        let Some(rule) = o.production.probe_rule else { return; };
        if let Err(block) = self.budget.reserve(d.id, rule.cost, o.production.resources, r.frame) {
            r.production_budget_block = Some(block);
            return;
        }
        match self.production.admit(proposal) {
            Ok(permit) => {
                let command = Command::TrainProbe { nexus: permit.nexus() };
                let witness=AdmissionWitness::capture(d.fixed_nexus,d.id,&self.grants,&self.retired,&self.claims,&self.budget);
                let called = sink.invoke(command);
                self.production.record_sdk_call(permit, called);
                if !called { self.budget.not_called(d.id); }
                r.calls.push(Call { frame: r.frame, task: d.id, command, sdk_returned: called,witness });
            }
            Err(reason) => {
                self.budget.not_called(d.id);
                r.production_block = Some(reason);
            }
        }
    }

    fn dispatch_construction(&mut self, o: &Observation, co: &c::Observation,
        sink: &mut impl CommandSink, r: &mut StepReport) {
        let Some(mut c) = self.construction.take() else { return; };
        self.dispatch_build(&mut c,o,&c::BuildView::from(co),None,sink,r);
        self.construction = Some(c);
    }

    fn dispatch_build(&mut self, c: &mut c::Construction, o: &Observation, co: &c::BuildView,
        power_source: Option<u64>, sink: &mut impl CommandSink, r: &mut StepReport) {
        if !c.waiting() { return; }
        if c.kind() == c::Kind::Gateway && power_source.is_none() {
            r.construction_block = Some(c::Block::DependencyUnavailable);
            return;
        }
        if let Some(rule) = co.rule.filter(|rule| rule.available && rule.cost.valid()
            && rule.cost.fits(c.decision().budget)) {
            if let Err(block) = self.budget.check(c.decision().id, rule.cost, o.production.resources) {
                r.construction_budget_block = Some(block);
                return;
            }
        }
        let eligible: BTreeSet<_> = self.claims.iter().filter_map(|(&tag, &task)|
            (task == self.mining.id() && self.grants.contains(&tag)
                && self.build_grants.contains(&tag) && self.mining.can_transfer(tag)).then_some(tag)).collect();
        let i = match c.propose(co, &o.mining, &eligible) {
            Ok(i) => i, Err(block) => { r.construction_block = Some(block); return; }
        };
        if let Err(block) = c.validate(i, co, &o.mining, &eligible) {
            r.construction_block = Some(block); return;
        }
        if let Err(block) = self.budget.reserve(i.task, i.cost, o.production.resources, r.frame) {
            r.construction_budget_block = Some(block); return;
        }
        if !self.mining.transfer(i.worker) {
            self.budget.not_called(i.task);
            r.construction_block = Some(c::Block::NoEligibleBuilder);
            return;
        }
        // Atomic logical handoff within the synchronous composition root:
        // old mining claim replaced BEFORE any native construction call.
        self.claims.insert(i.worker, i.task);
        c.admitted(i, co);
        r.handoffs.push(Handoff::ToConstruction(i.worker));
        let command = match c.kind() {
            c::Kind::Pylon => Command::BuildPylon { worker:i.worker,site:i.site },
            c::Kind::Gateway => Command::BuildGateway { worker:i.worker,site:i.site,
                power_source:power_source.expect("validated source") },
        };
        let witness=AdmissionWitness::capture(i.worker,i.task,&self.grants,&self.retired,&self.claims,&self.budget);
        let called = sink.invoke(command);
        c.record_call(called);
        if !called { self.budget.not_called(i.task); r.construction_block = Some(c::Block::SdkNotCalled); }
        r.calls.push(Call { frame: r.frame, task: i.task, command, sdk_returned: called,witness });
    }


    fn observe_military(&mut self, mo: &m::Observation, r: &mut StepReport) {
        let Some(m) = &mut self.military else { return; };
        for ev in m.observe(mo) {
            self.budget.reconcile_attempt(m.decision().id,ev.attempt,ev.frame);
            if !self.retired.contains(&ev.tag) && !self.grants.contains(&ev.tag)
                && !self.claims.contains_key(&ev.tag) && m.grant_member(ev) {
                self.grants.insert(ev.tag);
                r.new_grants.push(ev.tag);
            }
        }
        if m.status() != m::Status::WaitingDependency { return; }
        let Some(g) = &self.gateway else { return; };
        match g.status() {
            c::Status::Paused(_) | c::Status::Cancelled => m.pause(m::Block::DependencyUnavailable),
            c::Status::Completed => {
                let Some(ev) = g.evidence() else { m.pause(m::Block::DependencyUnavailable); return; };
                let tag = ev.tag;
                let Some(gw) = mo.gateways.get(&tag) else { m.pause(m::Block::GatewayLost); return; };
                if gw.progress != 1.0 || !gw.powered { return; }
                if self.retired.contains(&tag) || self.grants.contains(&tag) || self.claims.contains_key(&tag) {
                    m.pause(m::Block::Unauthorized);
                    return;
                }
                match m.bind(tag) {
                    Ok(()) => {
                        self.grants.insert(tag);
                        self.claims.insert(tag,m.decision().id);
                        r.new_grants.push(tag);
                    }
                    Err(block) => r.military_block = Some(block),
                }
            }
            _ => {}
        }
    }

    fn dispatch_military_chain(&mut self, o: &Observation, co: &c::Observation, mo: &m::Observation,
        view: &c::BuildView, source: Option<u64>, sink: &mut impl CommandSink, r: &mut StepReport) {
        if let Some(mut g) = self.gateway.take() {
            if g.waiting() {
                let failed = self.construction.as_ref().map_or(true, |p|
                    matches!(p.status(),c::Status::Paused(_) | c::Status::Cancelled));
                let source_lost = source.map_or(false, |tag| !co.pylons.contains_key(&tag));
                if failed || source_lost {
                    g.pause_dependency();
                    r.gateway_block = Some(c::Block::DependencyUnavailable);
                } else if !source.map_or(false, |tag| co.pylons.get(&tag).map_or(false, |p|
                    p.progress == 1.0 && p.pos.valid()) && co.power_sources.get(&tag).map_or(false, |r|
                    r.is_finite() && *r > 2.2)) {
                    r.gateway_block = Some(c::Block::DependencyUnavailable);
                } else if self.production.status() == p::Status::Waiting {
                    r.gateway_budget_block = Some(b::Block::HigherPriority);
                } else {
                    // Use exactly the same admission, claim and spending path.
                    let old_block = r.construction_block.take();
                    let old_budget = r.construction_budget_block.take();
                    self.dispatch_build(&mut g,o,view,source,sink,r);
                    r.gateway_block = r.construction_block.take();
                    r.gateway_budget_block = r.construction_budget_block.take();
                    r.construction_block = old_block;
                    r.construction_budget_block = old_budget;
                }
            }
            self.gateway = Some(g);
        }
        if let Some(mut g)=self.second_gateway.take(){
            let ready=self.gateway.as_ref().map_or(false,|first|first.status()==c::Status::Completed);
            let powered=source.map_or(false,|tag|co.pylons.get(&tag)
                .map_or(false,|p|p.progress==1.0 && p.pos.valid())
                && co.power_sources.get(&tag).map_or(false,|r|r.is_finite() && *r>2.2));
            if g.waiting() && ready && powered && self.production.status()!=p::Status::Waiting
                && self.military.as_ref().map_or(false,|m|m.active() && m.enrolled_gateways().len()<2){
                let old_block=r.construction_block.take();
                let old_budget=r.construction_budget_block.take();
                self.dispatch_build(&mut g,o,view,source,sink,r);
                r.second_gateway_block=r.construction_block.take();
                r.second_gateway_budget_block=r.construction_budget_block.take();
                r.construction_block=old_block;
                r.construction_budget_block=old_budget;
            }
            self.second_gateway=Some(g);
        }
        let Some(m) = &mut self.military else { return; };
        if m.status() == m::Status::WaitingDependency {
            if self.gateway.as_ref().map_or(true, |g|
                matches!(g.status(),c::Status::Paused(_) | c::Status::Cancelled)) {
                m.pause(m::Block::DependencyUnavailable);
            }
            return;
        }
        if !matches!(m.status(),m::Status::Waiting|m::Status::Running) { return; }
        let task = m.decision().id;
        let authorized:BTreeSet<_> = m.bound_gateways().iter().copied().filter(|g|
            self.grants.contains(g) && !self.retired.contains(g)
                && self.claims.get(g) == Some(&task)).collect();
        let available = match self.budget.available(o.production.resources) {
            Ok(bank) => bank,
            Err(block) => { r.military_budget_block = Some(block); return; }
        };
        let plan=m.plan(mo,available);
        if plan.is_empty() {
            let pending=m.attempts().iter().any(|a|matches!(a.state,
                m::AttemptState::Admitted|m::AttemptState::AwaitingOrder|m::AttemptState::AwaitingUnit));
            if m.attempts().len()>=m.decision().count as usize && m.acquired_count()<m.decision().count && !pending {
                r.military_block=Some(m::Block::Inactive);
            } else if authorized.is_empty() {
                r.military_block=Some(m::Block::Unauthorized);
            } else if pending {
                return;
            } else {
                match m.check(mo){
                    Ok((_,cost)) if !cost.fits(available)=>r.military_budget_block=Some(b::Block::InsufficientUnreserved),
                    Ok(_)=>{},
                    Err(block) if block!=m::Block::Inactive=>r.military_block=Some(block),
                    Err(_)=>{},
                }
            }
            return;
        }
        for (tag,cost) in plan {
            // Recheck selection against authoritative Session claims before
            // reserving each independent attempt.
            if !authorized.contains(&tag) || self.claims.get(&tag)!=Some(&task) {
                m.pause(m::Block::Unauthorized);
                r.military_block=Some(m::Block::Unauthorized);
                break;
            }
            let bank=match self.budget.available(o.production.resources){
                Ok(bank)=>bank,Err(block)=>{r.military_budget_block=Some(block);break;}
            };
            if !cost.fits(bank){r.military_budget_block=Some(b::Block::InsufficientUnreserved);break;}
            let attempt=m.attempts().len() as u32+1;
            if let Err(block)=self.budget.reserve_attempt(task,attempt,cost,o.production.resources,r.frame){
                r.military_budget_block=Some(block);break;
            }
            let number=match m.admit(mo,tag,cost){
                Ok(number)=>number,
                Err(block)=>{
                    self.budget.not_called_attempt(task,attempt);
                    r.military_block=Some(block);
                    break;
                }
            };
            let command=Command::TrainZealot{gateway:tag};
            let witness=AdmissionWitness::capture_attempt(tag,task,number,&self.grants,&self.retired,
                &self.claims,&self.budget);
            let called=sink.invoke(command);
            m.record_call(number,called);
            if !called{
                self.budget.not_called_attempt(task,number);
                r.military_block=Some(m::Block::SdkNotCalled);
            }
            r.calls.push(Call{frame:r.frame,task,command,sdk_returned:called,witness});
        }
    }


    fn dispatch_defense(&mut self,o:&Observation,fo:&f::Observation,sink:&mut impl CommandSink,r:&mut StepReport){
        let Some(d)=&mut self.defense else{return;};
        d.observe(fo,o.mining.base);
        // Only L2 assigns members; L3 cannot take an ungranted unit.
        if let Some(m)=&mut self.military{
            let candidates:Vec<_>=m.roster().iter().filter_map(|(&tag,state)|
                (*state==m::MemberState::Guard && self.grants.contains(&tag)
                    && !self.retired.contains(&tag) && !self.claims.contains_key(&tag)
                    && fo.actors.contains_key(&tag)).then_some(tag)).collect();
            for tag in candidates{
                if d.assign(tag){
                    // Candidate was read from this same roster, no async gap.
                    if m.assign_member(tag,d.decision().id){
                        self.claims.insert(tag,d.decision().id);
                        r.combat_assignments.push(tag);
                    }else{d.revoke(tag,false);}
                }
            }
            d.settle_members(m.active());
        }
        let task=d.decision().id;
        let members:Vec<_>=d.members().keys().copied().collect();
        for tag in members{
            if !d.active(tag) || !self.grants.contains(&tag) || self.retired.contains(&tag)
                || self.claims.get(&tag)!=Some(&task)
                || self.military.as_ref().and_then(|m|m.roster().get(&tag))!=Some(&m::MemberState::Assigned(task)){
                continue;
            }
            let block=match d.propose(fo,tag){
                Ok(Some(i))=>match d.admit(fo,i){
                    Ok(())=>{
                        let command=Command::Combat{actor:i.actor,action:i.action};
                        let witness=AdmissionWitness::capture(i.actor,task,&self.grants,&self.retired,&self.claims,&self.budget);
                        let called=sink.invoke(command);
                        d.record_call(i,called);
                        r.calls.push(Call{frame:r.frame,task,command,sdk_returned:called,witness});
                        if called{None}else{Some(f::Block::SdkNotCalled)}
                    }
                    Err(block)=>Some(block),
                },
                Ok(None)=>None,
                Err(block)=>Some(block),
            };
            d.record_block(tag,block);
            if let Some(block)=block{r.combat_blocks.insert(tag,block);}
        }
        d.settle_members(self.military.as_ref().map_or(false,|m|m.active()));
    }

    fn dispatch_operation(&mut self,o:&Observation,fo:&f::Observation,go:Option<&graph::Snapshot>,sink:&mut impl CommandSink,r:&mut StepReport){
        let Some(op)=&mut self.operation else{return;};
        op.observe(fo,o.mining.base);
        let task=op.decision().id;
        // Freeze the entire launch group in one synchronous L2 transaction.
        // No actor is assigned merely because it belongs to the Team.
        if op.phase()==op::Phase::Waiting{
            if let Some(m)=&mut self.military{
                let count=op.decision().members as usize;
                let candidates:BTreeSet<_>=m.roster().iter().filter_map(|(&tag,state)|
                    (*state==m::MemberState::Guard && self.grants.contains(&tag)
                    && !self.retired.contains(&tag) && !self.claims.contains_key(&tag)
                    && fo.actors.get(&tag).map_or(false,|a|op.eligible_launch(a))).then_some(tag))
                    .take(count).collect();
                if candidates.len()==count{
                    let mut assigned=Vec::new();
                    for &tag in &candidates{
                        if m.assign_member(tag,task){assigned.push(tag);}else{break;}
                    }
                    if assigned.len()==count && op.launch(fo,&candidates).is_ok(){
                        for tag in assigned{self.claims.insert(tag,task);r.combat_assignments.push(tag);}
                    }else{
                        for tag in assigned{m.release_member(tag,task);}
                    }
                }
            }
        }
        Self::dispatch_operation_actors(op,fo,go,&self.grants,&self.retired,&self.claims,
            self.military.as_ref(),&self.budget,sink,r,false,None,None);
        r.operation=Some(op.audit(fo));
        r.navigation=op.navigation_audit(fo);
        r.graph=op.graph_audit();
    }

    fn dispatch_operation_actors(op:&mut op::Operation,fo:&f::Observation,go:Option<&graph::Snapshot>,
        grants:&BTreeSet<u64>,retired:&BTreeSet<u64>,claims:&BTreeMap<u64,u64>,
        military:Option<&m::Production>,budget:&b::Ledger,sink:&mut impl CommandSink,r:&mut StepReport,scoped:bool,book:Option<&h::Book>,fleet:Option<&fl::Fleet>){
        let task=op.decision().id;
        if let Some(go)=go{op.begin_graph(fo,go);}
        let phase=op.phase();
        let tags=op.dispatch_order();
        for tag in tags{
            if !op.active(tag) || !grants.contains(&tag) || retired.contains(&tag)
                || claims.get(&tag)!=Some(&task)
                || military.and_then(|m|m.roster().get(&tag))!=Some(&m::MemberState::Assigned(task)){
                continue;
            }
            let permit=book.and_then(|b|b.permit(tag,task,fo.frame));
            if book.map_or(false,|b|!permit.map_or(false,|p|b.matches(p,fo.frame,tag,task))){continue;}
            let fleet_permit=fleet.and_then(|f|permit.and_then(|p|f.permit(op.decision().team,p)));
            if fleet.is_some() && fleet_permit.is_none(){continue;}
            // Both navigation and ordinary combat decisions converge on
            // the same exclusive Session witness and one native call.
            let admitted=match op.navigation(fo,tag){
                Ok(op::Navigation::Recover(plan))=>op.admit_recovery(fo,tag,plan)
                    .map(|i|Some((i,Command::RaidRecovery{actor:i.actor,phase,plan}))),
                Ok(op::Navigation::Wait)=>Ok(None),
                Ok(op::Navigation::Normal)=>match op.propose(fo,tag){
                    Ok(Some(i))=>op.admit(fo,i).map(|_|Some((i,Command::Raid{actor:i.actor,phase,action:i.action}))),
                    Ok(None)=>Ok(None),Err(block)=>Err(block),
                },
                Err(block)=>Err(block),
            };
            match admitted{
                Ok(Some((i,command)))=>{
                    let mut witness=AdmissionWitness::capture(i.actor,task,grants,retired,claims,budget);
                    let called=if let Some(permit)=permit{
                        witness.task_epoch=Some(permit.epoch);
                        // Recheck the immutable current tenure at actual dispatch.
                        if book.map_or(false,|b|b.matches(permit,i.frame,i.actor,i.task)){
                            if let Some(scoped)=fleet_permit{
                                witness.fleet_team=Some(scoped.team);
                                sink.invoke_fleet(scoped,command)
                            }else{sink.invoke_epoch(permit,command)}
                        }else{false}
                    }else if scoped{sink.invoke_task(task,command)}else{sink.invoke(command)};
                    op.record(tag,Some(i),called,if called{None}else{Some(f::Block::SdkNotCalled)});
                    r.calls.push(Call{frame:r.frame,task,command,sdk_returned:called,witness});
                }
                Ok(None)=>op.record(tag,None,false,None),
                Err(block)=>op.record(tag,None,false,Some(block)),
            }
            if let Some(block)=op.members()[&tag].last_block{r.combat_blocks.insert(tag,block);}
        }
    }

    /// Membership or one ready explicit cross-Team grant. Does not itself
    /// mutate quota, membership, roster or task lease.
    fn fleet_launch_allowed(f:&fl::Fleet,book:Option<&h::Book>,actor:u64,team:u64,task:u64,frame:u64)->bool{
        if f.allows(actor,team){return true;}
        book.map_or(false,|b|b.ready(actor,frame)==Some(task))
            && f.members.get(&actor).map_or(false,|&from|f.can_transfer(actor,from,team))
    }

    fn dispatch_portfolio(&mut self,o:&Observation,fo:&f::Observation,graphs:&BTreeMap<u64,graph::Snapshot>,
        sink:&mut impl CommandSink,r:&mut StepReport){
        // Observe all task lifecycles before selecting any new group.
        if let Some(p)=&mut self.portfolio{
            for t in p.tasks.values_mut(){t.operation.observe(fo,o.mining.base);}
        }
        self.reconcile_claims();
        let (Some(p),Some(m))=(&mut self.portfolio,&mut self.military) else{return;};
        let consumed_before=p.consumed.clone();
        let members_before=p.fleet.as_ref().map(|f|f.members.clone());
        let quotas_before=p.fleet.as_ref().and_then(|f|f.quotas.clone());
        let mut transfers=Vec::new();
        let enrollments=if let Some(f)=&mut p.fleet{
            let reserve=m.roster().iter().filter_map(|(&tag,state)|
                (*state==m::MemberState::Guard && self.grants.contains(&tag) && !self.retired.contains(&tag)
                    && !self.claims.contains_key(&tag) && !p.consumed.contains_key(&tag)
                    && fo.actors.contains_key(&tag)).then_some(tag)).collect();
            f.enroll(&reserve)
        }else{Vec::new()};
        let leases_before=p.handoff.as_ref().map(|b|b.leases.clone());
        if let Some(book)=&mut p.handoff{
            let tasks=&p.tasks;let fleet=&p.fleet;
            book.observe(fo.frame,|g|{
                let source=tasks.get(&g.from).map(|t|&t.operation);
                let target=tasks.get(&g.to).map(|t|&t.operation);
                let team_valid=source.zip(target).map_or(false,|(s,t)|{
                    fleet.as_ref().map_or(true,|f|{
                        let from=s.decision().team;let to=t.decision().team;
                        if from==to{f.allows(g.actor,from)}else{
                            f.can_transfer(g.actor,from,to) && tasks.values().all(|t|t.operation.decision().team!=from
                                || matches!(t.operation.phase(),op::Phase::Finished|op::Phase::Paused|op::Phase::Cancelled))
                        }
                    })
                });
                let valid=team_valid && source.map_or(false,|op|h::settled(op,g.actor))
                    && target.map_or(false,|op|op.phase()==op::Phase::Waiting)
                    && self.grants.contains(&g.actor) && !self.retired.contains(&g.actor)
                    && !self.claims.contains_key(&g.actor)
                    && m.roster().get(&g.actor)==Some(&m::MemberState::Guard);
                let idle_pos=fo.actors.get(&g.actor).filter(|a|a.order==f::Order::Idle
                    && a.move_available==Some(true)
                    && source.map_or(false,|op|op.decision().at_home(a.pos))
                    && target.map_or(false,|op|op.decision().at_home(a.pos))).map(|a|a.pos);
                h::Check{valid,idle_pos}
            });
        }
        let phases:BTreeMap<_,_>=p.tasks.iter().map(|(&id,t)|(id,t.operation.phase())).collect();
        let candidates=m.roster().iter().map(|(&tag,&state)|{
            let a=fo.actors.get(&tag);
            pf::Candidate{tag,state,granted:self.grants.contains(&tag),retired:self.retired.contains(&tag),
                claim:self.claims.get(&tag).copied(),pos:a.map(|a|a.pos),
                idle:a.map_or(false,|a|a.order==f::Order::Idle),move_available:a.and_then(|a|a.move_available)}
        }).collect();
        let pool:BTreeSet<_>=m.roster().iter().filter_map(|(&tag,state)|
            (*state==m::MemberState::Guard && self.grants.contains(&tag)
                && !self.retired.contains(&tag) && !self.claims.contains_key(&tag)
                && (!p.consumed.contains_key(&tag) || p.handoff.as_ref().and_then(|b|b.ready(tag,fo.frame)).is_some())
                && fo.actors.contains_key(&tag) && p.fleet.as_ref().map_or(true,|f|f.members.contains_key(&tag))).then_some(tag)).collect();
        let requests=p.tasks.values().filter(|t|t.operation.phase()==op::Phase::Waiting).map(|t|{
            let op=&t.operation;let d=op.decision();
            pf::Request{task:d.id,priority:t.priority,count:d.members,
                eligible:pool.iter().filter_map(|&tag|fo.actors.get(&tag).filter(|a|op.eligible_launch(a)
                    && p.handoff.as_ref().map_or(true,|b|b.eligible(tag,d.id,fo.frame))
                    && p.fleet.as_ref().map_or(true,|f|Self::fleet_launch_allowed(f,p.handoff.as_ref(),tag,d.team,d.id,fo.frame))).map(|_|tag)).collect()}
        }).collect();
        let task_teams=p.fleet.as_ref().map(|_|p.tasks.iter().map(|(&id,t)|(id,t.operation.decision().team)).collect::<BTreeMap<_,_>>());
        let mut allocations=match task_teams.as_ref(){
            Some(teams)=>pf::plan_partitioned(&pool,requests,Some(teams)),
            None=>pf::plan(&pool,requests),
        };
        let mut commit_failed=false;
        for record in &mut allocations{
            if record.result!=pf::Allocation::Assigned{continue;}
            if commit_failed{
                record.result=pf::Allocation::InternalConflict;record.selected.clear();continue;
            }
            let task=record.request.task;
            let operation=&mut p.tasks.get_mut(&task).expect("planned task").operation;
            let mut assigned=Vec::new();
            for &tag in &record.selected{
                if !self.claims.contains_key(&tag) 
                    && p.handoff.as_ref().map_or(!p.consumed.contains_key(&tag),|b|b.eligible(tag,task,fo.frame))
                    && p.fleet.as_ref().map_or(true,|f|Self::fleet_launch_allowed(f,p.handoff.as_ref(),tag,operation.decision().team,task,fo.frame))
                    && m.assign_member(tag,task){
                    assigned.push(tag);
                }else{break;}
            }
            if assigned.len()==record.selected.len() && operation.launch(fo,&record.selected).is_ok(){
                let team=operation.decision().team;
                for tag in assigned{
                    if let Some(f)=&mut p.fleet{
                        let from=f.members[&tag];
                        if from!=team{
                            let grant=p.handoff.as_ref().expect("fleet handoff").records.values()
                                .find(|r|r.status==h::Status::Pending && r.grant.actor==tag && r.grant.to==task)
                                .expect("prevalidated cross-Team grant").grant.id;
                            let event=fl::Transfer{actor:tag,from,to:team,grant};
                            f.transfer(event);transfers.push(event);
                        }
                    }
                    self.claims.insert(tag,task);p.consumed.entry(tag).or_insert(task);
                    if let Some(b)=&mut p.handoff{b.commit(tag,task,fo.frame);}
                    r.combat_assignments.push(tag);
                }
            }else{
                for tag in assigned{m.release_member(tag,task);}
                record.result=pf::Allocation::InternalConflict;record.selected.clear();
                commit_failed=true;
            }
        }
        // All claims are committed before any command. Task priority only
        // affects order; each L3 planner selects actions independently.
        let claims_before_dispatch=self.claims.iter().filter_map(|(&tag,&task)|p.contains(task).then_some((tag,task))).collect();
        let mut board=p.fleet.as_ref().map(|f|{
            // Every observed enrolled member, including Guard or retired,
            // remains a physical observation; this never grants control.
            let actors:BTreeMap<_,_>=f.members.keys().filter_map(|&tag|fo.actors.get(&tag)
                .map(|a|(tag,fl::ActorFact{pos:a.pos,order:a.order}))).collect();
            let opening:Vec<_>=actors.iter().filter_map(|(&tag,a)|{
                if let f::Order::Move(point)=a.order{
                    Some(graph::Reservation{actor:tag,point,source:graph::Source::Observed})
                }else{
                    p.handoff.as_ref().and_then(|b|b.leases.get(&tag))
                        .and_then(|l|p.operation(l.task)).and_then(|op|op.reservation_for(fo,tag))
                }
            }).collect();
            fl::Board{frame:fo.frame,separation:f.separation,actors,closing:opening.clone(),opening}
        });
        let mut tasks=Vec::new();
        for id in p.order(){
            let t=p.tasks.get_mut(&id).expect("portfolio task");
            let op=&mut t.operation;
            if let Some(b)=board.take(){op.set_fleet_board(b);}
            Self::dispatch_operation_actors(op,fo,graphs.get(&id),&self.grants,&self.retired,
                &self.claims,Some(&*m),&self.budget,sink,r,true,p.handoff.as_ref(),p.fleet.as_ref());
            board=op.take_fleet_board();
            tasks.push(pf::TaskAudit{priority:t.priority,phase_before:phases[&id],operation:op.audit(fo),
                navigation:op.navigation_audit(fo).expect("explicit policy"),
                graph:op.graph_audit().expect("validated graph")});
        }
        if let Some(f)=&mut p.fleet{
            if f.quotas.is_some(){
                f.terminal_teams=f.teams.keys().copied().filter(|id|tasks.iter()
                    .filter(|t|t.operation.decision.team==*id)
                    .all(|t|matches!(t.operation.phase,op::Phase::Finished|op::Phase::Paused|op::Phase::Cancelled)))
                    .collect();
            }
        }
        r.portfolio=Some(pf::Audit{candidates,pool,consumed_before,consumed_after:p.consumed.clone(),
            allocations,tasks,claims_before_dispatch,claims_after:BTreeMap::new(),
            handoff:p.handoff.as_ref().map(|b|h::Audit{leases_before:leases_before.expect("handoff enabled"),
                leases_after:b.leases.clone(),records:b.records.values().copied().collect()}),
            fleet:p.fleet.as_ref().map(|f|fl::Audit{parent:f.parent,capacity:f.capacity,
                teams:f.teams.values().copied().collect(),members_before:members_before.expect("fleet enabled"),
                members_after:f.members.clone(),enrollments,board:board.expect("fleet board"),
                rebalance:quotas_before.map(|quotas_before|fl::RebalanceAudit{quotas_before,
                    quotas_after:f.quotas.clone().expect("adaptive fleet"),transfers})})});
    }

    pub fn step(&mut self, o: Observation, sink: &mut impl CommandSink) -> Result<StepReport, Error> {
        self.step_inner(o, None, None, None, None, None, sink)
    }
    pub fn step_with_construction(&mut self, o: Observation, co: c::Observation,
        sink: &mut impl CommandSink) -> Result<StepReport, Error> {
        self.step_inner(o, Some(co), None, None, None, None, sink)
    }

    pub fn step_with_military(&mut self, o: Observation, co: c::Observation, mo: m::Observation,
        sink: &mut impl CommandSink) -> Result<StepReport, Error> {
        self.step_inner(o,Some(co),Some(mo),None,None,None,sink)
    }

    pub fn step_with_combat(&mut self,o:Observation,co:c::Observation,mo:m::Observation,fo:f::Observation,
        sink:&mut impl CommandSink)->Result<StepReport,Error>{
        self.step_inner(o,Some(co),Some(mo),Some(fo),None,None,sink)
    }
    pub fn step_with_graph(&mut self,o:Observation,co:c::Observation,mo:m::Observation,fo:f::Observation,
        go:graph::Snapshot,sink:&mut impl CommandSink)->Result<StepReport,Error>{
        self.step_inner(o,Some(co),Some(mo),Some(fo),Some(go),None,sink)
    }
    pub fn step_with_portfolio(&mut self,o:Observation,co:c::Observation,mo:m::Observation,fo:f::Observation,
        graphs:BTreeMap<u64,graph::Snapshot>,sink:&mut impl CommandSink)->Result<StepReport,Error>{
        self.step_inner(o,Some(co),Some(mo),Some(fo),None,Some(graphs),sink)
    }
    fn step_inner(&mut self, o: Observation, co: Option<c::Observation>, mo: Option<m::Observation>,
        fo:Option<f::Observation>,go:Option<graph::Snapshot>,graphs:Option<BTreeMap<u64,graph::Snapshot>>, sink: &mut impl CommandSink) -> Result<StepReport, Error> {
        if !Self::consistent(&o) || (self.workforce.is_some() && o.production.ready_probes.iter().any(|&tag|
            tag==0 || o.production.nexus.map(|n|n.tag)==Some(tag) || o.mining.patches.contains_key(&tag)))
            || self.construction.is_some() != co.is_some()
            || co.as_ref().map_or(false, |co| !Self::consistent_build(&o, co))
            || self.military.is_some() != mo.is_some()
            || mo.as_ref().map_or(false, |mo| co.as_ref().map_or(true, |co| !Self::consistent_military(&o,co,mo)))
            || (self.defense.is_some() || self.operation.is_some() || self.portfolio.is_some())!=fo.is_some()
            || self.portfolio.is_some()!=graphs.is_some()
            || graphs.as_ref().map_or(false,|g|self.portfolio.as_ref().zip(fo.as_ref())
                .map_or(true,|(p,fo)|!p.valid_graphs(fo,g)))
            || self.operation.as_ref().and_then(|op|op.graph_policy()).is_some()!=go.is_some()
            || go.as_ref().map_or(false,|go|self.operation.as_ref().zip(fo.as_ref())
                .map_or(true,|(op,fo)|!go.valid(&op.decision(),fo)))
            || fo.as_ref().map_or(false,|fo|co.as_ref().zip(mo.as_ref())
                .map_or(true,|(co,mo)|!Self::consistent_combat(&o,co,mo,fo))) {
            return Err(Error::InconsistentObservation);
        }
        if o.production.frame <= self.frame { return Err(Error::Stale); }
        let audit_before=self.budget.holds().clone();
        let audit_attempt_before=self.budget.attempt_holds().clone();
        let previous=self.frame;
        let frame = o.production.frame;
        let old_builders: Vec<_> = [self.construction.as_ref(),self.gateway.as_ref(),self.second_gateway.as_ref(),self.extra_pylon.as_ref()].into_iter()
            .flatten().filter_map(|c| if c.needs_builder() { c.transferred_worker() } else { None }).collect();
        let lost: Vec<_> = self.grants.iter().copied().filter(|&tag| {
            if tag == self.production.decision().fixed_nexus {
                o.production.nexus.map(|n| n.tag) != Some(tag)
            } else if let Some(m) = &self.military {
                if m.bound_gateways().contains(&tag) {
                    !mo.as_ref().map_or(false, |mo| mo.gateways.contains_key(&tag))
                } else if m.roster().contains_key(&tag) {
                    !mo.as_ref().map_or(false, |mo| mo.ready_zealots.contains(&tag))
                } else { !o.mining.workers.contains_key(&tag) }
            } else { !o.mining.workers.contains_key(&tag) }
        }).collect();
        let lost_gateways:Vec<_>=self.military.as_ref().map_or_else(Vec::new,|m|
            lost.iter().copied().filter(|tag|m.bound_gateways().contains(tag)).collect());
        self.production.observe(o.production.clone()).map_err(Error::Production)?;
        self.mining.observe(o.mining.clone()).map_err(Error::Mining)?;
        if let (Some(c), Some(co)) = (&mut self.construction, &co) {
            c.observe(&c::BuildView::from(co), &o.mining);
        }
        if let (Some(c),Some(co))=(&mut self.extra_pylon,&co){
            c.observe(&c::BuildView::from(co),&o.mining);
        }
        let source = self.construction.as_ref().filter(|c| c.status() == c::Status::Completed)
            .and_then(|c| c.evidence()).map(|ev| ev.tag);
        let gateway_view = mo.as_ref().zip(co.as_ref()).map(|(mo,co)| mo.build_view(co,source));
        if let (Some(g),Some(view)) = (&mut self.gateway,&gateway_view) { g.observe(view,&o.mining); }
        if let (Some(g),Some(view))=(&mut self.second_gateway,&gateway_view){g.observe(view,&o.mining);}
        self.frame = frame;
        self.last_base=o.mining.base;
        if let Some(mo)=&mo{self.last_gateways=mo.gateways.clone();}
        for tag in lost { self.remove_grant(tag,true); }
        self.reconcile_claims();
        self.reconcile_budget(&o, co.as_ref());
        if let (Some(g),Some(view)) = (&self.gateway,&gateway_view) {
            Self::reconcile_build_budget(&mut self.budget,g,view,&o);
        }
        if let (Some(g),Some(view))=(&self.second_gateway,&gateway_view){
            Self::reconcile_build_budget(&mut self.budget,g,view,&o);
        }
        let mut r = StepReport { frame,audit_bank:o.production.resources,
            audit_before,audit_after:BTreeMap::new(),audit_attempt_before,audit_attempt_after:BTreeMap::new(),calls: Vec::new(), production_block: None,
            mining_blocks: BTreeMap::new(), construction_block: None,
            production_budget_block: None, construction_budget_block: None, handoffs: Vec::new(),
            second_gateway_block:None,second_gateway_budget_block:None,gateway_block:None,gateway_budget_block:None,military_block:None,military_budget_block:None,
            new_grants:Vec::new(),combat_assignments:Vec::new(),combat_blocks:BTreeMap::new(),budget_events:Vec::new(),workforce_event:None,
            supply_decision:None,supply_block:None,supply_budget_block:None,
            lost_gateways,military_attempts:Vec::new(),
            observed_zealots:mo.as_ref().map_or_else(Vec::new,|m|m.ready_zealots.iter().copied().collect()),
            observed_gateways:self.last_gateways.clone(),
            enrolled_gateways:Vec::new(),bound_gateways:Vec::new(),combat_effects:Vec::new(),operation:None,navigation:None,graph:None,portfolio:None,advisory:None,feedback:None,evaluation:None };
        self.observe_workforce(&o,&mut r);
        if let Some(mo) = &mo { self.observe_military(mo,&mut r); }
        // Only a completed, observed construction commitment can auto-enroll.
        if let Some(mo)=&mo{
            let candidate=self.second_gateway.as_ref()
                .filter(|g|g.status()==c::Status::Completed)
                .and_then(|g|g.evidence()).map(|ev|ev.tag);
            if let Some(tag)=candidate{
                if !self.grants.contains(&tag) && !self.retired.contains(&tag)
                    && self.authorize_additional_gateway(tag,mo).is_ok(){
                    r.new_grants.push(tag);
                }
            }
        }
        for tag in old_builders {
            if self.activity(tag) == Some(Activity::Guard) { r.handoffs.push(Handoff::ReleasedToGuard(tag)); }
        }
        self.return_builder(&mut r);
        if let Some(co)=&co{
            self.accept_supply(&o,co,previous,&mut r);
            if let Some(mut c)=self.extra_pylon.take(){
                let view=c::BuildView::from(co);
                // Same L2 handoff, same L4 command path, same ledger.
                self.dispatch_build(&mut c,&o,&view,None,sink,&mut r);
                r.supply_block=r.construction_block.take();
                r.supply_budget_block=r.construction_budget_block.take();
                self.extra_pylon=Some(c);
            }
        }
        let supply_waiting=self.extra_pylon.as_ref().map_or(false,|c|c.waiting());

        // Explicit L1 priority: a higher-priority waiting spending task
        // gets first access. Once admitted or paused, the lower-priority
        // task may use only unreserved resources.
        if supply_waiting{
            if self.production.status()==p::Status::Waiting{
                r.production_budget_block=Some(b::Block::HigherPriority);
            }
        } else if let Some(co) = &co {
            let priority = self.construction.as_ref().unwrap().decision().priority;
            match priority {
                c::Priority::PylonFirst => {
                    self.dispatch_construction(&o, co, sink, &mut r);
                    if self.construction.as_ref().unwrap().waiting()
                        && self.production.status() == p::Status::Waiting {
                        r.production_budget_block = Some(b::Block::HigherPriority);
                    } else { self.dispatch_production(&o, sink, &mut r); }
                }
                c::Priority::ProbeFirst => {
                    self.dispatch_production(&o, sink, &mut r);
                    if self.production.status() == p::Status::Waiting
                        && self.construction.as_ref().unwrap().waiting() {
                        r.construction_budget_block = Some(b::Block::HigherPriority);
                    } else { self.dispatch_construction(&o, co, sink, &mut r); }
                }
            }
        } else { self.dispatch_production(&o, sink, &mut r); }

        if supply_waiting{
            if self.military.as_ref().map_or(false,|m|m.status()==m::Status::Waiting){
                r.military_budget_block=Some(b::Block::HigherPriority);
            }
        }else if let (Some(mo),Some(co),Some(view)) = (&mo,&co,&gateway_view) {
            self.dispatch_military_chain(&o,co,mo,view,source,sink,&mut r);
        }
        if let Some(fo)=&fo{
            if let Some(graphs)=&graphs{self.dispatch_portfolio(&o,fo,graphs,sink,&mut r);}
            else if self.operation.is_some(){self.dispatch_operation(&o,fo,go.as_ref(),sink,&mut r);}
            else{self.dispatch_defense(&o,fo,sink,&mut r);}
        }
        self.reconcile_claims();
        // Do not return a builder on the same frame as an attempted
        // construction, even if SDK call failed. Observe a fresh frame.
        let task = self.mining.id();
        let miners: Vec<_> = self.claims.iter().filter_map(|(&tag, &id)| (id == task).then_some(tag)).collect();
        for tag in miners {
            if self.activity(tag) != Some(Activity::Task(task)) { continue; }
            match self.mining.propose(tag) {
                Ok(Some(i)) => match self.mining.admit(i) {
                    Ok(()) => {
                        let command = Command::Gather { worker: i.worker, mineral: i.target };
                        self.mining.record_block(tag, None);
                        let witness=AdmissionWitness::capture(i.worker,task,&self.grants,&self.retired,&self.claims,&self.budget);
                        let called = sink.invoke(command);
                        self.mining.record_call(i, called);
                        r.calls.push(Call { frame, task, command, sdk_returned: called,witness });
                        if !called { r.mining_blocks.insert(tag, e::Block::SdkNotCalled); }
                    }
                    Err(block) => { self.mining.record_block(tag, Some(block)); r.mining_blocks.insert(tag, block); }
                },
                Ok(None) => self.mining.record_block(tag, None),
                Err(block) => { self.mining.record_block(tag, Some(block)); r.mining_blocks.insert(tag, block); }
            }
        }
        self.reconcile_claims();
        r.audit_after=self.budget.holds().clone();
        r.audit_attempt_after=self.budget.attempt_holds().clone();
        r.budget_events=self.budget.take_events();
        if self.supply_grant.is_some(){
            self.supply_facts=co.as_ref().map(|co|self.supply_report(&o,co));
        }
        if let Some(m)=&self.military{
            let task=m.decision().id;
            r.military_attempts=m.attempts().iter().map(|a|MilitaryAttemptAudit{
                task,attempt:a.number,gateway:a.gateway,
                sdk_returned:a.sdk_returned,state:a.state,
                evidence_limit:a.frame.saturating_add(m.decision().attempt_timeout).min(m.decision().deadline),
                order_frame:a.order_frame,completed_frame:a.completed_frame,
                candidates:a.candidates.clone(),accepted:a.accepted,
            }).collect();
            r.enrolled_gateways=m.enrolled_gateways().iter().copied().collect();
            r.bound_gateways=m.bound_gateways().iter().copied().collect();
        }
        if let (Some(p),Some(a))=(&mut self.portfolio,&mut r.portfolio){
            a.claims_after=self.claims.iter().filter_map(|(&tag,&task)|p.contains(task).then_some((tag,task))).collect();
            for (&task,t) in &p.tasks{
                for (&actor,member) in t.operation.members(){
                    for attempt in &member.attempts{
                        if let Some((effect_frame,effect))=attempt.effect{
                            if effect_frame==frame{
                                r.combat_effects.push(CombatEffectAudit{task,actor,admitted_frame:attempt.frame,
                                    action:attempt.action,effect});
                            }
                        }
                    }
                }
            }
            if p.advisory{
                if let Some((raw,ordered))=ad::evaluate(a,fo.as_ref().expect("accepted combat observation"),
                    |task,actor|p.operation(task).map_or(false,|op|h::settled(op,actor))){
                    if let Some(state)=&mut p.feedback{
                        r.feedback=Some(state.observe(a,&raw,&ordered,&r.calls,&r.combat_effects));
                    }
                    if let (Some(state),Some(feedback))=(&mut p.evaluation,&r.feedback){
                        r.evaluation=Some(state.observe(a,&raw,feedback));
                    }
                    r.advisory=Some(raw);
                }
            }
        }
        let combat_members=self.defense.as_ref().map(|d|(d.decision().id,d.members()))
            .or_else(||self.operation.as_ref().map(|d|(d.decision().id,d.members())));
        if let Some((task,members))=combat_members{
            for (&actor,member) in members{
                for a in &member.attempts{
                    if let Some((effect_frame,effect))=a.effect{
                        if effect_frame==frame{
                            r.combat_effects.push(CombatEffectAudit{task,actor,admitted_frame:a.frame,
                                action:a.action,effect});
                        }
                    }
                }
            }
        }
        Ok(r)
    }
}
