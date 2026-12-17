//! Versioned machine-readable diagnostic evidence. No commands or decisions.
//! No dependency on serde, SDK Debug layout or native action acceptance.
use crate::{budget as b,military as m,combat as f,production::Cost,
    session::{Call,Command,CombatEffectAudit,MilitaryAttemptAudit,StepReport}};
use std::collections::BTreeMap;
pub const PREFIX:&str="SKYLYN_TRACE ";

fn number(v:f32)->String{
    if v.is_finite(){v.to_string()}else{"null".into()}
}
fn cost(c:Cost)->String{
    format!("[{},{},{}]",c.minerals,c.gas,number(c.supply))
}
fn hold(h:b::Hold)->String{
    format!("{{\"frame\":{},\"cost\":{}}}",h.admitted_frame,cost(h.cost))
}
fn holds(h:&BTreeMap<u64,b::Hold>)->String{
    let items=h.iter().map(|(task,h)|format!("{{\"task\":{},\"hold\":{}}}",task,hold(*h)))
        .collect::<Vec<_>>().join(",");
    format!("[{}]",items)
}
fn attempt_holds(h:&BTreeMap<(u64,u32),b::Hold>)->String{
    let items=h.iter().map(|((task,attempt),h)|format!(
        "{{\"task\":{},\"attempt\":{},\"hold\":{}}}",task,attempt,hold(*h)))
        .collect::<Vec<_>>().join(",");
    format!("[{}]",items)
}
fn military_block(b:m::Block)->&'static str{
    match b{
        m::Block::InvalidDecision=>"invalid_decision",
        m::Block::Unauthorized=>"unauthorized",
        m::Block::DependencyUnavailable=>"dependency_unavailable",
        m::Block::GatewayLost=>"gateway_lost",
        m::Block::NotReady=>"not_ready",
        m::Block::Unpowered=>"unpowered",
        m::Block::Busy=>"busy",
        m::Block::UnknownRule=>"unknown_rule",
        m::Block::RuleUnavailable=>"rule_unavailable",
        m::Block::UnknownAbility=>"unknown_ability",
        m::Block::AbilityUnavailable=>"ability_unavailable",
        m::Block::BudgetExceeded=>"budget_exceeded",
        m::Block::Deadline=>"deadline",
        m::Block::EffectUnconfirmed=>"effect_unconfirmed",
        m::Block::AmbiguousNewUnits=>"ambiguous_new_units",
        m::Block::SdkNotCalled=>"sdk_not_called",
        m::Block::Inactive=>"inactive",
    }
}
fn attempt_state(a:&MilitaryAttemptAudit)->String{
    match a.state{
        m::AttemptState::Admitted=>"admitted".into(),
        m::AttemptState::AwaitingOrder=>"awaiting_order".into(),
        m::AttemptState::AwaitingUnit=>"awaiting_unit".into(),
        m::AttemptState::Settled=>"settled".into(),
        m::AttemptState::NoCall=>"no_call".into(),
        m::AttemptState::Quarantined(b)=>format!("quarantined_{}",military_block(b)),
    }
}
fn optional_uint(v:Option<u64>)->String{
    v.map_or_else(||"null".into(),|n|n.to_string())
}
fn action_kind(a:f::Action)->&'static str{
    match a{f::Action::Move{..}=>"move",f::Action::Attack(_)=>"attack",f::Action::Hold{..}=>"hold"}
}
fn effect_kind(e:f::Effect)->&'static str{
    match e{f::Effect::MovedCloser=>"moved_closer",f::Effect::Arrived=>"arrived",
        f::Effect::TargetHitsDecreased=>"target_hits_decreased",f::Effect::StationaryObserved=>"stationary_observed"}
}
fn combat_effects(effects:&[CombatEffectAudit])->String{
    let items=effects.iter().map(|e|format!(concat!(
        "{{\"task\":{},\"actor\":{},\"admitted_frame\":{},",
        "\"action\":\"{}\",\"effect\":\"{}\",\"attribution\":\"UNCONFIRMED\"}}"),
        e.task,e.actor,e.admitted_frame,action_kind(e.action),effect_kind(e.effect)))
        .collect::<Vec<_>>().join(",");
    format!("[{}]",items)
}
fn military_attempts(attempts:&[MilitaryAttemptAudit])->String{
    let items=attempts.iter().map(|a|{
        let returned=a.sdk_returned.map_or_else(||"null".into(),|v|v.to_string());
        let candidates=a.candidates.iter().copied().collect::<Vec<_>>();
        let accepted=a.accepted.map_or_else(||"null".into(),|ev|format!(
            "{{\"tag\":{},\"frame\":{},\"attribution\":\"UNCONFIRMED\"}}",ev.tag,ev.frame));
        format!(concat!("{{\"task\":{},\"attempt\":{},\"gateway\":{},",
            "\"sdk_returned\":{},\"state\":\"{}\",\"evidence_limit\":{},\"order_frame\":{},",
            "\"completed_frame\":{},\"candidates\":{},\"accepted\":{}}}"),
            a.task,a.attempt,a.gateway,returned,attempt_state(a),a.evidence_limit,
            optional_uint(a.order_frame),optional_uint(a.completed_frame),tags(&candidates),accepted)
    }).collect::<Vec<_>>().join(",");
    format!("[{}]",items)
}
fn observed_gateways(obs:&BTreeMap<u64,m::Gateway>)->String{
    let items=obs.iter().map(|(&tag,g)|format!(
        "{{\"tag\":{},\"idle\":{},\"zealot_order\":{}}}",tag,g.idle,g.zealot_order))
        .collect::<Vec<_>>().join(",");
    format!("[{}]",items)
}
fn tags(tags:&[u64])->String{
    format!("[{}]",tags.iter().map(u64::to_string).collect::<Vec<_>>().join(","))
}
fn event(e:&b::Event)->String{
    match *e{
        b::Event::Reserved{task,hold:h}=>format!("{{\"kind\":\"reserve\",\"task\":{},\"hold\":{}}}",task,hold(h)),
        b::Event::Released{task,hold:h,reason:b::ReleaseReason::NoSdkCall}=>format!(
            "{{\"kind\":\"no_call\",\"task\":{},\"hold\":{}}}",task,hold(h)),
        b::Event::Released{task,hold:h,reason:b::ReleaseReason::ObservedReconciliation{evidence_frame}}=>format!(
            "{{\"kind\":\"reconcile\",\"task\":{},\"hold\":{},\"evidence_frame\":{}}}",task,hold(h),evidence_frame),
        b::Event::AttemptReserved{task,attempt,hold:h}=>format!(
            "{{\"kind\":\"attempt_reserve\",\"task\":{},\"attempt\":{},\"hold\":{}}}",task,attempt,hold(h)),
        b::Event::AttemptReleased{task,attempt,hold:h,reason:b::ReleaseReason::NoSdkCall}=>format!(
            "{{\"kind\":\"attempt_no_call\",\"task\":{},\"attempt\":{},\"hold\":{}}}",task,attempt,hold(h)),
        b::Event::AttemptReleased{task,attempt,hold:h,reason:b::ReleaseReason::ObservedReconciliation{evidence_frame}}=>format!(
            "{{\"kind\":\"attempt_reconcile\",\"task\":{},\"attempt\":{},\"hold\":{},\"evidence_frame\":{}}}",task,attempt,hold(h),evidence_frame),
    }
}
fn call(c:&Call,version:u8)->String{
    let (kind,actor)=match c.command{
        Command::TrainProbe{nexus}=>("train_probe",nexus),
        Command::Gather{worker,..}=>("gather",worker),
        Command::BuildPylon{worker,..}=>("build_pylon",worker),
        Command::BuildGateway{worker,..}=>("build_gateway",worker),
        Command::TrainZealot{gateway}=>("train_zealot",gateway),
        Command::Combat{actor,..}|Command::Raid{actor,..}|Command::RaidRecovery{actor,..}=>("combat",actor),
    };
    let w=c.witness;
    let claim=w.claim.map_or_else(||"null".into(),|v|v.to_string());
    let h=w.hold.map_or_else(||"null".into(),hold);
    let attempt=w.attempt.map_or_else(||"null".into(),|v|v.to_string());
    let action=match c.command{Command::Combat{action,..}|Command::Raid{action,..}=>format!("\"{}\"",action_kind(action)),Command::RaidRecovery{..}=>quoted("move"),_=>"null".into()};
    let mut line=format!(concat!("{{\"kind\":\"{}\",\"actor\":{},\"task\":{},\"frame\":{},",
        "\"sdk_returned\":{},\"granted\":{},\"retired\":{},\"claim\":{},",
        "\"attempt\":{},\"hold\":{},\"cursor\":{},\"native_acceptance\":\"UNCONFIRMED\",\"action\":{}}}"),
        kind,actor,c.task,c.frame,c.sdk_returned,w.granted,w.retired,claim,attempt,h,w.event_cursor,action);
    if version>=5{
        let (phase,point,target)=match c.command{
            Command::Raid{phase,action,..}=>{
                let (p,t)=match action{
                    f::Action::Move{point,toward}=>(pos(Some(point)),optional_uint(toward)),
                    f::Action::Attack(t)=>("null".into(),t.to_string()),
                    f::Action::Hold{..}=>("null".into(),"null".into()),
                };
                (quoted(phase_name(phase)),p,t)
            }
            Command::RaidRecovery{phase,plan,..}=>(quoted(phase_name(phase)),pos(Some(plan.via)),"null".into()),
            _=>("null".into(),"null".into(),"null".into()),
        };
        line.pop();
        line.push_str(&format!(",\"phase\":{},\"point\":{},\"target\":{}}}",phase,point,target));
    }
    if version>=6{
        let plan=match c.command{Command::RaidRecovery{plan,..}=>recovery_plan(plan),_=>"null".into()};
        line.pop();line.push_str(&format!(",\"recovery\":{}}}",plan));
    }
    if version>=8{
        line.pop();line.push_str(&format!(",\"task_epoch\":{}}}",optional_uint(w.task_epoch)));
    }
    if version>=9{
        line.pop();line.push_str(&format!(",\"fleet_team\":{}}}",optional_uint(w.fleet_team)));
    }
    line
}
/// Only fixed scenario names are emitted, never arbitrary user strings.
pub fn start_line(frame:u64,workforce:bool,supply:bool)->String{
    let mode=if supply{"supply-defense"}else if workforce{"workforce-defense"}else{"initial-defense"};
    format!("{}{{\"v\":4,\"type\":\"start\",\"frame\":{},\"mode\":\"{}\"}}",PREFIX,frame,mode)
}
pub fn military_start_line(frame:u64)->String{
    format!("{}{{\"v\":4,\"type\":\"start\",\"frame\":{},\"mode\":\"military-parallel\"}}",PREFIX,frame)
}
pub fn military_no_call_start_line(frame:u64)->String{
    format!("{}{{\"v\":4,\"type\":\"start\",\"frame\":{},\"mode\":\"military-no-call\"}}",PREFIX,frame)
}
pub fn military_defense_start_line(frame:u64)->String{
    format!("{}{{\"v\":4,\"type\":\"start\",\"frame\":{},\"mode\":\"military-defense\"}}",PREFIX,frame)
}
pub fn military_loss_start_line(frame:u64)->String{
    format!("{}{{\"v\":4,\"type\":\"start\",\"frame\":{},\"mode\":\"military-loss\"}}",PREFIX,frame)
}
pub fn step_line(seq:u64,r:&StepReport)->String{step_line_with(seq,r,4)}
pub fn raid_step_line(seq:u64,r:&StepReport)->String{step_line_with(seq,r,5)}
pub fn recovery_step_line(seq:u64,r:&StepReport)->String{step_line_with(seq,r,6)}
pub fn graph_step_line(seq:u64,r:&StepReport)->String{step_line_with(seq,r,7)}
fn step_line_with(seq:u64,r:&StepReport,version:u8)->String{
    assert!(r.portfolio.is_none(),"portfolio has its own allocation evidence format");
    let events=r.budget_events.iter().map(event).collect::<Vec<_>>().join(",");
    let calls=r.calls.iter().map(|c|call(c,version)).collect::<Vec<_>>().join(",");
    let mut line=format!(concat!("{}{{\"v\":{},\"type\":\"step\",\"seq\":{},\"frame\":{},",
        "\"bank\":{},\"before\":{},\"attempt_before\":{},\"events\":[{}],\"calls\":[{}],",
        "\"after\":{},\"attempt_after\":{},\"lost_gateways\":{},\"military_attempts\":{},\"observed_zealots\":{},\"observed_gateways\":{},\"enrolled_gateways\":{},\"bound_gateways\":{},\"combat_effects\":{}}}"),
        PREFIX,version,seq,r.frame,cost(r.audit_bank),holds(&r.audit_before),attempt_holds(&r.audit_attempt_before),
        events,calls,holds(&r.audit_after),attempt_holds(&r.audit_attempt_after),
        tags(&r.lost_gateways),military_attempts(&r.military_attempts),tags(&r.observed_zealots),observed_gateways(&r.observed_gateways),
        tags(&r.enrolled_gateways),tags(&r.bound_gateways),combat_effects(&r.combat_effects));
    if version>=5{
        line.pop();
        line.push_str(&format!(",\"operation\":{}}}",r.operation.as_ref().map_or_else(||"null".into(),operation)));
    }
    if version>=6{
        line.pop();
        line.push_str(&format!(",\"navigation\":{}}}",r.navigation.as_ref().map_or_else(||"null".into(),|n|
            navigation(n,r.operation.as_ref(),&r.combat_blocks))));
    }
    if version==7{
        line.pop();
        line.push_str(&format!(",\"graph\":{}}}",r.graph.as_ref().map_or_else(||"null".into(),graph)));
    }
    line
}
pub fn rejected_line(seq:u64,frame:u64)->String{
    format!("{}{{\"v\":4,\"type\":\"rejected\",\"seq\":{},\"frame\":{}}}",PREFIX,seq,frame)
}
pub fn end_line(count:u64)->String{
    format!("{}{{\"v\":4,\"type\":\"end\",\"count\":{}}}",PREFIX,count)
}

use crate::operation as op;
fn quoted(s:&str)->String{format!("\"{}\"",s)}
fn pos(p:Option<crate::economy::Pos>)->String{
    p.map_or_else(||"null".into(),|p|format!("[{},{}]",number(p.x),number(p.y)))
}
fn phase_name(p:op::Phase)->&'static str{
    use op::Phase::*;
    match p{Waiting=>"waiting",Advancing=>"advancing",Engaging=>"engaging",Returning=>"returning",
        Finished=>"finished",Paused=>"paused",Cancelled=>"cancelled"}
}
fn reason_name(r:op::Reason)->&'static str{
    use op::Reason::*;
    match r{Contact=>"contact",NoContact=>"no_contact",RaidDeadline=>"raid_deadline",Recall=>"recall",
        MemberUnavailable=>"member_unavailable",InsufficientMembers=>"insufficient_members",
        BaseUnavailable=>"base_unavailable",ReturnDeadline=>"return_deadline",Cancelled=>"cancelled"}
}
fn operation(a:&op::Audit)->String{
    let d=a.decision;
    let decision=format!(concat!("{{\"id\":{},\"team\":{},\"fixed_base\":{},\"home\":{},\"objective\":{},",
        "\"home_radius\":{},\"objective_radius\":{},\"corridor\":{},\"step\":{},\"local_radius\":{},",
        "\"members\":{},\"launch_deadline\":{},\"raid_deadline\":{},\"return_deadline\":{},",
        "\"contact_timeout\":{},\"min_interval\":{},\"feedback_timeout\":{}}}"),
        d.id,d.team,d.fixed_base,pos(Some(d.home)),pos(Some(d.objective)),number(d.home_radius),
        number(d.objective_radius),number(d.corridor),number(d.step),number(d.local_radius),d.members,
        d.launch_deadline,d.raid_deadline,d.return_deadline,d.contact_timeout,d.min_interval,d.feedback_timeout);
    let reason=a.reason.map_or_else(||"null".into(),|r|quoted(reason_name(r)));
    let outcome=a.outcome.map_or_else(||"null".into(),|r|quoted(match r{
        op::Outcome::Completed=>"completed",op::Outcome::ReturnedIncomplete=>"returned_incomplete"}));
    let contact=a.contact.map_or_else(||"null".into(),|c|format!(
        "{{\"actor\":{},\"target\":{},\"admitted_frame\":{},\"frame\":{},\"attribution\":\"UNCONFIRMED\"}}",
        c.actor,c.target,c.admitted_frame,c.frame));
    let members=a.members.iter().map(|m|{
        let status=match m.status{f::MemberStatus::Active=>"active",f::MemberStatus::Paused(_)=>"paused",
            f::MemberStatus::Unavailable=>"unavailable",f::MemberStatus::Revoked=>"revoked",f::MemberStatus::Released=>"released"};
        let order=m.order.map_or_else(||"null".into(),|o|quoted(match o{f::Order::Idle=>"idle",f::Order::Move(_)=>"move",
            f::Order::Attack(_)=>"attack",f::Order::Hold=>"hold",f::Order::Other=>"other"}));
        format!("{{\"tag\":{},\"status\":\"{}\",\"pos\":{},\"order\":{}}}",m.tag,status,pos(m.pos),order)
    }).collect::<Vec<_>>().join(",");
    format!(concat!("{{\"decision\":{},\"phase\":\"{}\",\"reason\":{},\"outcome\":{},",
        "\"launch_frame\":{},\"reached_frame\":{},\"contact\":{},\"returning_frame\":{},",
        "\"finished_frame\":{},\"members\":[{}]}}"),decision,phase_name(a.phase),reason,outcome,
        optional_uint(a.launch_frame),optional_uint(a.reached_frame),contact,optional_uint(a.returning_frame),
        optional_uint(a.finished_frame),members)
}
pub fn raid_start_line(frame:u64)->String{
    format!("{}{{\"v\":5,\"type\":\"start\",\"frame\":{},\"mode\":\"military-raid\"}}",PREFIX,frame)
}
pub fn raid_rejected_line(seq:u64,frame:u64)->String{
    format!("{}{{\"v\":5,\"type\":\"rejected\",\"seq\":{},\"frame\":{}}}",PREFIX,seq,frame)
}
pub fn raid_end_line(count:u64)->String{
    format!("{}{{\"v\":5,\"type\":\"end\",\"count\":{}}}",PREFIX,count)
}

use crate::navigation as nav;
fn recovery_plan(p:nav::Plan)->String{
    let trigger=match p.trigger{nav::Trigger::NoRoute=>"no_route",nav::Trigger::Stalled=>"stalled"};
    format!("{{\"trigger\":\"{}\",\"lookahead\":{},\"prior_frame\":{},\"blocked\":{}}}",
        trigger,pos(Some(p.lookahead)),optional_uint(p.prior_frame),pos(p.blocked))
}
fn combat_block(b:f::Block)->&'static str{
    use f::Block::*;
    match b{
        InvalidDecision=>"invalid_decision",Unauthorized=>"unauthorized",Stale=>"stale",Inactive=>"inactive",
        BaseUnavailable=>"base_unavailable",NoMembers=>"no_members",Deadline=>"deadline",
        UnknownAbility=>"unknown_ability",AbilityUnavailable=>"ability_unavailable",ForeignOrder=>"foreign_order",
        NoSite=>"no_site",TargetUnavailable=>"target_unavailable",OutsideScope=>"outside_scope",
        AwaitingFeedback=>"awaiting_feedback",EffectUnconfirmed=>"effect_unconfirmed",AttemptLimit=>"attempt_limit",
        SdkNotCalled=>"sdk_not_called",RecoveryBudget=>"recovery_budget",RouteTimeout=>"route_timeout",PeerConflict=>"peer_conflict",PeerTimeout=>"peer_timeout",
    }
}
fn navigation(n:&op::NavigationAudit,a:Option<&op::Audit>,blocks:&BTreeMap<u64,f::Block>)->String{
    let p=n.policy;
    let sites=n.sites.iter().map(|&p|pos(Some(p))).collect::<Vec<_>>().join(",");
    let orders=a.map_or_else(Vec::new,|a|a.members.iter().filter_map(|m|match m.order{
        Some(f::Order::Move(p))=>Some(format!("{{\"actor\":{},\"point\":{}}}",m.tag,pos(Some(p)))),
        _=>None,
    }).collect::<Vec<_>>()).join(",");
    let blocks=blocks.iter().map(|(&actor,&block)|format!("{{\"actor\":{},\"reason\":\"{}\"}}",
        actor,combat_block(block))).collect::<Vec<_>>().join(",");
    format!(concat!("{{\"policy\":{{\"task\":{},\"team\":{},\"max_attempts\":{},\"max_backtrack\":{}}},",
        "\"sites\":[{}],\"move_orders\":[{}],\"blocks\":[{}]}}"),p.task,p.team,p.max_attempts,number(p.max_backtrack),sites,orders,blocks)
}
pub fn recovery_start_line(frame:u64)->String{
    format!("{}{{\"v\":6,\"type\":\"start\",\"frame\":{},\"mode\":\"military-raid-recovery\"}}",PREFIX,frame)
}
pub fn recovery_rejected_line(seq:u64,frame:u64)->String{
    format!("{}{{\"v\":6,\"type\":\"rejected\",\"seq\":{},\"frame\":{}}}",PREFIX,seq,frame)
}
pub fn recovery_end_line(count:u64)->String{
    format!("{}{{\"v\":6,\"type\":\"end\",\"count\":{}}}",PREFIX,count)
}

use crate::local_graph as lg;
fn reservations(v:&[lg::Reservation])->String{
    let result=v.iter().map(|r|{
        let source=match r.source{lg::Source::Observed=>"observed",lg::Source::Pending=>"pending",lg::Source::Returned=>"returned"};
        format!("{{\"actor\":{},\"point\":{},\"source\":\"{}\"}}",r.actor,pos(Some(r.point)),source)
    }).collect::<Vec<_>>().join(",");
    format!("[{}]",result)
}
fn graph(a:&lg::Audit)->String{
    let p=a.policy;
    let tiles=a.snapshot.tiles.iter().map(|(x,y)|format!("[{},{}]",x,y)).collect::<Vec<_>>().join(",");
    let actors=a.actors.iter().map(|(&tag,&p)|format!("{{\"actor\":{},\"point\":{}}}",tag,pos(Some(p))))
        .collect::<Vec<_>>().join(",");
    format!(concat!("{{\"policy\":{{\"task\":{},\"team\":{},\"separation\":{}}},\"tick\":{},",
        "\"frame\":{},\"tiles\":[{}],\"actors\":[{}],\"opening\":{},\"closing\":{}}}"),
        p.task,p.team,number(p.separation),a.tick,a.snapshot.frame,tiles,actors,reservations(&a.opening),reservations(&a.closing))
}
/// Separate core-only allocation evidence. It is not native trace v8 and
/// cannot be passed off as a single-operation v4-v7 experiment.
pub const PORTFOLIO_PREFIX:&str="SKYLYN_PORTFOLIO ";
pub const HANDOFF_PREFIX:&str="SKYLYN_HANDOFF ";
pub const FLEET_PREFIX:&str="SKYLYN_FLEET ";
pub const ADAPTIVE_PREFIX:&str="SKYLYN_ADAPTIVE ";
pub const ADVISORY_PREFIX:&str="SKYLYN_ADVISORY ";
pub const FEEDBACK_PREFIX:&str="SKYLYN_FEEDBACK ";
pub const EVALUATION_PREFIX:&str="SKYLYN_EVALUATION ";
pub fn portfolio_step_line(seq:u64,r:&StepReport)->Option<String>{
    if r.portfolio.as_ref()?.handoff.is_some(){return None;}
    portfolio_line(seq,r,1)
}
pub fn handoff_step_line(seq:u64,r:&StepReport)->Option<String>{
    let a=r.portfolio.as_ref()?;
    if a.fleet.is_some(){return None;}
    a.handoff.as_ref()?;
    portfolio_line(seq,r,2)
}
pub fn fleet_step_line(seq:u64,r:&StepReport)->Option<String>{
    if r.portfolio.as_ref()?.fleet.as_ref()?.rebalance.is_some(){return None;}
    portfolio_line(seq,r,3)
}
pub fn adaptive_step_line(seq:u64,r:&StepReport)->Option<String>{
    if r.advisory.is_some(){return None;}
    r.portfolio.as_ref()?.fleet.as_ref()?.rebalance.as_ref()?;
    portfolio_line(seq,r,4)
}
pub fn advisory_step_line(seq:u64,r:&StepReport)->Option<String>{
    if r.feedback.is_some(){return None;}
    r.advisory.as_ref()?;
    r.portfolio.as_ref()?.fleet.as_ref()?.rebalance.as_ref()?;
    portfolio_line(seq,r,5)
}
pub fn feedback_step_line(seq:u64,r:&StepReport)->Option<String>{
    if r.evaluation.is_some(){return None;}
    r.feedback.as_ref()?;r.advisory.as_ref()?;
    r.portfolio.as_ref()?.fleet.as_ref()?.rebalance.as_ref()?;
    portfolio_line(seq,r,6)
}
pub fn evaluation_step_line(seq:u64,r:&StepReport)->Option<String>{
    r.evaluation.as_ref()?;r.feedback.as_ref()?;r.advisory.as_ref()?;
    r.portfolio.as_ref()?.fleet.as_ref()?.rebalance.as_ref()?;
    portfolio_line(seq,r,7)
}
fn hint_json(h:Option<crate::advisory::Hint>)->String{
    h.map_or_else(||"null".into(),|h|format!(concat!(
        "{{\"actor\":{},\"from\":{},\"to\":{},\"from_team\":{},\"to_team\":{},",
        "\"expected_epoch\":{},\"expires\":{},\"min_new_samples\":{}}}"),
        h.actor,h.from,h.to,h.from_team,h.to_team,h.expected_epoch,h.expires,h.min_new_samples))
}
fn portfolio_line(seq:u64,r:&StepReport,schema:u8)->Option<String>{
    let epoch=schema>=2;
    use crate::portfolio::Allocation;
    let a=r.portfolio.as_ref()?;
    fn set(v:&std::collections::BTreeSet<u64>)->String{tags(&v.iter().copied().collect::<Vec<_>>())}
    fn map(v:&BTreeMap<u64,u64>)->String{
        let items=v.iter().map(|(actor,task)|format!("[{},{}]",actor,task)).collect::<Vec<_>>().join(",");
        format!("[{}]",items)
    }
    let candidates=a.candidates.iter().map(|c|{
        let (state,assigned)=match c.state{
            m::MemberState::Guard=>("guard",None),m::MemberState::Assigned(id)=>("assigned",Some(id)),
            m::MemberState::Unavailable=>("unavailable",None),m::MemberState::Revoked=>("revoked",None),
        };
        format!(concat!("{{\"tag\":{},\"state\":\"{}\",\"assigned\":{},\"granted\":{},\"retired\":{},",
            "\"claim\":{},\"pos\":{},\"idle\":{},\"move_available\":{}}}"),
            c.tag,state,optional_uint(assigned),c.granted,c.retired,optional_uint(c.claim),pos(c.pos),c.idle,
            c.move_available.map_or_else(||"null".into(),|v|v.to_string()))
    }).collect::<Vec<_>>().join(",");
    let allocations=a.allocations.iter().map(|a|{
        let result=match a.result{Allocation::Assigned=>"assigned",Allocation::Insufficient=>"insufficient",
            Allocation::HigherPriority=>"higher_priority",Allocation::InternalConflict=>"internal_conflict"};
        format!(concat!("{{\"task\":{},\"priority\":{},\"count\":{},\"eligible\":{},\"available\":{},",
            "\"selected\":{},\"result\":\"{}\"}}"),a.request.task,a.request.priority,a.request.count,
            set(&a.request.eligible),set(&a.available),set(&a.selected),result)
    }).collect::<Vec<_>>().join(",");
    let tasks=a.tasks.iter().map(|t|{
        let blocks=r.combat_blocks.iter().filter_map(|(&tag,&b)|
            (t.operation.members.iter().any(|m|m.tag==tag)
                && (!epoch || a.claims_before_dispatch.get(&tag)==Some(&t.operation.decision.id))).then_some((tag,b))).collect();
        format!(concat!("{{\"priority\":{},\"phase_before\":\"{}\",\"operation\":{},",
            "\"navigation\":{},\"graph\":{}}}"),t.priority,phase_name(t.phase_before),operation(&t.operation),
            navigation(&t.navigation,Some(&t.operation),&blocks),graph(&t.graph))
    }).collect::<Vec<_>>().join(",");
    let calls=r.calls.iter().filter(|c|matches!(c.command,Command::Raid{..}|Command::RaidRecovery{..}))
        .map(|c|call(c,if schema>=3{9}else if epoch{8}else{7})).collect::<Vec<_>>().join(",");
    let mut line=format!(concat!("{}{{\"schema\":{},\"seq\":{},\"frame\":{},\"candidates\":[{}],\"pool\":{},",
        "\"consumed_before\":{},\"consumed_after\":{},\"allocations\":[{}],\"tasks\":[{}],",
        "\"claims_before_dispatch\":{},\"claims_after\":{},\"calls\":[{}]}}"),
        if schema==7{EVALUATION_PREFIX}else if schema==6{FEEDBACK_PREFIX}else if schema==5{ADVISORY_PREFIX}else if schema==4{ADAPTIVE_PREFIX}else if schema==3{FLEET_PREFIX}else if epoch{HANDOFF_PREFIX}else{PORTFOLIO_PREFIX},schema,seq,r.frame,candidates,set(&a.pool),map(&a.consumed_before),map(&a.consumed_after),
        allocations,tasks,map(&a.claims_before_dispatch),map(&a.claims_after),calls);
    if let Some(h)=&a.handoff{
        use crate::handoff::{Lease,Status};
        fn leases(m:&BTreeMap<u64,Lease>)->String{
            let v=m.iter().map(|(actor,l)|format!("[{},{},{}]",actor,l.task,l.epoch)).collect::<Vec<_>>().join(",");
            format!("[{}]",v)
        }
        let records=h.records.iter().map(|r|{
            let g=r.grant;
            let status=match r.status{Status::Pending=>"pending",Status::Consumed=>"consumed",
                Status::Expired=>"expired",Status::Cancelled=>"cancelled",Status::Invalidated=>"invalidated"};
            let quiet=r.quiet.map_or_else(||"null".into(),|q|format!(
                "{{\"frame\":{},\"pos\":{},\"count\":{}}}",q.frame,pos(Some(q.pos)),q.count));
            format!(concat!("{{\"id\":{},\"actor\":{},\"from\":{},\"to\":{},\"expected_epoch\":{},",
                "\"expires\":{},\"issued_frame\":{},\"status\":\"{}\",\"ended_frame\":{},\"quiet\":{}}}"),
                g.id,g.actor,g.from,g.to,g.expected_epoch,g.expires,r.issued_frame,status,optional_uint(r.ended_frame),quiet)
        }).collect::<Vec<_>>().join(",");
        line.pop();
        line.push_str(&format!(",\"leases_before\":{},\"leases_after\":{},\"handoffs\":[{}],\"combat_effects\":{}}}",
            leases(&h.leases_before),leases(&h.leases_after),records,combat_effects(&r.combat_effects)));
    }
    if let Some(f)=&a.fleet{
        let teams=f.teams.iter().map(|t|format!(concat!("{{\"id\":{},\"parent\":{},\"priority\":{},\"max_members\":{}}}"),
            t.id,t.parent,t.priority,t.max_members)).collect::<Vec<_>>().join(",");
        let enrollments=f.enrollments.iter().map(|(tag,team)|format!("[{},{}]",tag,team)).collect::<Vec<_>>().join(",");
        let b=&f.board;
        let actors=b.actors.iter().map(|(&tag,a)|{
            let (kind,point)=match a.order{
                f::Order::Idle=>("idle",None),f::Order::Move(point)=>("move",Some(point)),
                f::Order::Attack(_)=>("attack",None),f::Order::Hold=>("hold",None),f::Order::Other=>("other",None),
            };
            format!(concat!("{{\"actor\":{},\"pos\":{},\"order\":\"{}\",\"move_point\":{}}}"),
                tag,pos(Some(a.pos)),kind,pos(point))
        }).collect::<Vec<_>>().join(",");
        line.pop();
        line.push_str(&format!(concat!(",\"fleet\":{{\"parent\":{},\"capacity\":{},\"teams\":[{}],",
            "\"members_before\":{},\"members_after\":{},\"enrollments\":[{}],",
            "\"board\":{{\"frame\":{},\"separation\":{},\"actors\":[{}],\"opening\":{},\"closing\":{}}}}}}}"),
            f.parent,f.capacity,teams,map(&f.members_before),map(&f.members_after),enrollments,
            b.frame,number(b.separation),actors,reservations(&b.opening),reservations(&b.closing)));
        if let Some(a)=&f.rebalance{
            let transfers=a.transfers.iter().map(|t|format!("[{},{},{},{}]",t.actor,t.from,t.to,t.grant))
                .collect::<Vec<_>>().join(",");
            line.pop();
            line.push_str(&format!(",\"rebalance\":{{\"quotas_before\":{},\"quotas_after\":{},\"transfers\":[{}]}}}}",
                map(&a.quotas_before),map(&a.quotas_after),transfers));
        }
    }
    if let Some(a)=&r.advisory{
        use crate::advisory::Reason;
        let contacts=a.contacts.iter().map(|c|format!("[{},{}]",c.tag,pos(Some(c.pos))))
            .collect::<Vec<_>>().join(",");
        let tasks=a.tasks.iter().map(|t|{
            let reason=match t.reason{
                Reason::NotWaiting=>"not_waiting",Reason::HigherPriority=>"higher_priority",
                Reason::InternalConflict=>"internal_conflict",Reason::NoShortage=>"no_shortage",
                Reason::MultiShortage=>"multi_shortage",Reason::Deadline=>"deadline",
                Reason::GrantLimit=>"grant_limit",Reason::TransferBusy=>"transfer_busy",
                Reason::TargetPending=>"target_pending",Reason::ContactLimit=>"contact_limit",
                Reason::HomeContact=>"home_contact",Reason::QuotaLimit=>"quota_limit",
                Reason::NoDonor=>"no_donor",Reason::Candidate=>"candidate",
            };
            format!(concat!("{{\"task\":{},\"team\":{},\"fresh_ready\":{},\"shortage\":{},\"active\":{},",
                "\"launch_slack\":{},\"home_contacts\":{},\"objective_contacts\":{},\"reason\":\"{}\",",
                "\"donor_options\":{},\"review_return\":{}}}"),
                t.task,t.team,t.fresh_ready,t.shortage,t.active,t.launch_slack,t.home_contacts,t.objective_contacts,
                reason,t.donor_options,t.review_return)
        }).collect::<Vec<_>>().join(",");
        let hint=hint_json(a.hint);
        line.pop();
        line.push_str(&format!(concat!(",\"advisory\":{{\"frame\":{},\"observed_contacts\":{},",
            "\"contacts_complete\":{},\"contacts\":[{}],\"tasks\":[{}],\"alternatives\":{},\"hint\":{}}}}}"),
            a.frame,a.observed_contacts,a.contacts_complete,contacts,tasks,a.alternatives,hint));
    }
    if let Some(f)=&r.feedback{
        use crate::{feedback::Mode,handoff::Status};
        fn delta(x:Option<i32>)->String{x.map_or_else(||"null".into(),|n|n.to_string())}
        fn fact(x:Option<crate::feedback::EffectFact>)->String{x.map_or_else(||"null".into(),|e|
            format!("{{\"observed_frame\":{},\"admitted_frame\":{},\"kind\":\"{}\"}}",
                e.observed_frame,e.admitted_frame,effect_kind(e.kind)))}
        let trends=f.trends.iter().map(|t|format!(concat!(
            "{{\"task\":{},\"shortage_delta\":{},\"home_delta\":{},\"objective_delta\":{},",
            "\"rising_contact\":{},\"cooldown_samples\":{},\"return_review_streak\":{},\"review_return\":{}}}"),
            t.task,delta(t.shortage_delta),delta(t.home_delta),delta(t.objective_delta),t.rising_contact,
            t.cooldown_samples,t.return_review_streak,t.review_return)).collect::<Vec<_>>().join(",");
        let tracked=f.tracked.iter().map(|t|{
            let status=match t.status{Status::Pending=>"pending",Status::Consumed=>"consumed",
                Status::Expired=>"expired",Status::Cancelled=>"cancelled",Status::Invalidated=>"invalidated"};
            format!(concat!("{{\"grant\":{},\"actor\":{},\"from\":{},\"to\":{},\"advice_frame\":{},",
                "\"issued_frame\":{},\"status\":\"{}\",\"ended_frame\":{},\"first_return\":{},",
                "\"returned_calls\":{},\"no_calls\":{},\"effect_records\":{},\"first_effect\":{},",
                "\"first_terminal_effect\":{},\"target_phase\":\"{}\"}}"),
                t.grant,t.actor,t.from,t.to,t.advice_frame,t.issued_frame,status,optional_uint(t.ended_frame),
                optional_uint(t.first_return),t.returned_calls,t.no_calls,t.effect_records,fact(t.first_effect),
                fact(t.first_terminal_effect),phase_name(t.target_phase))
        }).collect::<Vec<_>>().join(",");
        let mode=match f.mode{Mode::Abstain=>"abstain",Mode::Confirming=>"confirming",Mode::Confirmed=>"confirmed",
            Mode::Retain=>"retain",Mode::HoldIncumbent=>"hold_incumbent",Mode::Switched=>"switched"};
        line.pop();
        line.push_str(&format!(concat!(",\"feedback\":{{\"frame\":{},\"tick\":{},\"previous_frame\":{},",
            "\"continuous\":{},\"trends\":[{}],\"available\":{},\"preferred\":{},\"pending\":{},",
            "\"pending_count\":{},\"mode\":\"{}\",\"hint\":{},\"tracked\":[{}]}}}}"),
            f.frame,f.tick,optional_uint(f.previous_frame),f.continuous,trends,f.available,hint_json(f.preferred),
            hint_json(f.pending),f.pending_count,mode,hint_json(f.hint),tracked));
    }
    if let Some(e)=&r.evaluation{
        use crate::evaluation::{Policy,Stage};
        fn policy(p:&Policy)->String{
            format!(concat!("{{\"published_samples\":{},\"adjacent_switches\":{},",
                "\"adjacent_entries\":{},\"adjacent_withdrawals\":{}}}"),
                p.published_samples,p.adjacent_switches,p.adjacent_entries,p.adjacent_withdrawals)
        }
        let c=&e.confirmation;
        let confirm=format!(concat!("{{\"completed\":{},\"interrupted\":{},\"gap_censored\":{},",
            "\"total_frame_delay\":{},\"max_frame_delay\":{},\"pending_since\":{}}}"),
            c.completed,c.interrupted,c.gap_censored,c.total_frame_delay,c.max_frame_delay,optional_uint(c.pending_since));
        let teams=e.teams.iter().map(|t|format!(concat!("{{\"team\":{},\"initial_quota\":{},\"current_quota\":{},",
            "\"removed_slot_samples\":{},\"added_slot_samples\":{},\"waiting_shortage_samples\":{}}}"),
            t.team,t.initial_quota,t.current_quota,t.removed_slot_samples,t.added_slot_samples,t.waiting_shortage_samples))
            .collect::<Vec<_>>().join(",");
        let life=e.lifecycles.iter().map(|l|{
            let stage=match l.stage{Stage::Pending=>"pending",Stage::GrantFailed=>"grant_failed",
                Stage::ConsumedNoReturn=>"consumed_no_return",Stage::ReturnedNoTerminal=>"returned_no_terminal",
                Stage::TerminalObserved=>"terminal_observed"};
            format!(concat!("{{\"grant\":{},\"stage\":\"{}\",\"resolution_frames\":{},",
                "\"commit_to_return_frames\":{},\"return_to_terminal_frames\":{},\"open_stage_age_frames\":{}}}"),
                l.grant,stage,optional_uint(l.resolution_frames),optional_uint(l.commit_to_return_frames),
                optional_uint(l.return_to_terminal_frames),optional_uint(l.open_stage_age_frames))
        }).collect::<Vec<_>>().join(",");
        line.pop();
        line.push_str(&format!(concat!(",\"evaluation\":{{\"frame\":{},\"samples\":{},",
            "\"continuous_pairs\":{},\"gap_pairs\":{},\"raw\":{},\"filtered\":{},\"stable\":{},",
            "\"raw_filtered_differences\":{},\"filtered_stable_differences\":{},",
            "\"confirmation\":{},\"transfers\":{},\"teams\":[{}],\"lifecycles\":[{}]}}}}"),
            e.frame,e.samples,e.continuous_pairs,e.gap_pairs,policy(&e.raw),policy(&e.filtered),policy(&e.stable),
            e.raw_filtered_differences,e.filtered_stable_differences,confirm,e.transfers,teams,life));
    }
    Some(line)
}

pub fn graph_start_line(frame:u64)->String{
    format!("{}{{\"v\":7,\"type\":\"start\",\"frame\":{},\"mode\":\"military-raid-coordination\"}}",PREFIX,frame)
}
pub fn graph_rejected_line(seq:u64,frame:u64)->String{
    format!("{}{{\"v\":7,\"type\":\"rejected\",\"seq\":{},\"frame\":{}}}",PREFIX,seq,frame)
}
pub fn graph_end_line(count:u64)->String{
    format!("{}{{\"v\":7,\"type\":\"end\",\"count\":{}}}",PREFIX,count)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn trace_control_records_are_versioned_json(){
        assert_eq!(start_line(0,true,true),
            "SKYLYN_TRACE {\"v\":4,\"type\":\"start\",\"frame\":0,\"mode\":\"supply-defense\"}");
        assert_eq!(military_start_line(4),
            "SKYLYN_TRACE {\"v\":4,\"type\":\"start\",\"frame\":4,\"mode\":\"military-parallel\"}");
        assert_eq!(military_no_call_start_line(4),
            "SKYLYN_TRACE {\"v\":4,\"type\":\"start\",\"frame\":4,\"mode\":\"military-no-call\"}");
        assert_eq!(military_loss_start_line(4),
            "SKYLYN_TRACE {\"v\":4,\"type\":\"start\",\"frame\":4,\"mode\":\"military-loss\"}");
        assert_eq!(rejected_line(2,9),"SKYLYN_TRACE {\"v\":4,\"type\":\"rejected\",\"seq\":2,\"frame\":9}");
        assert_eq!(end_line(2),"SKYLYN_TRACE {\"v\":4,\"type\":\"end\",\"count\":2}");
        assert_eq!(cost(Cost{minerals:50,gas:0,supply:f32::NAN}),"[50,0,null]");
    }
}
