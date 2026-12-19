//! L3 per-Actor decisions. No SDK handles, task creation or shared resource claims.
use crate::match_ai::*;
use crate::match_tactics::{self,FireBook,LocalFacts};

pub fn skill_supports(k:Kind,s:Skill)->bool {
    use Kind::*;use Skill::*;
    match s {
        Chrono|BatteryOvercharge=>k==Nexus,Blink=>k==Stalker,ShadowStride=>k==DarkTemplar,Charge=>k==Zealot,
        GuardianShield|ForceField|HallucinatePhoenix=>k==Sentry,Storm|Feedback=>k==HighTemplar,
        AdeptShade=>k==Adept,CancelShade=>k==Shade,PrismaticAlignment=>k==VoidRay,GravitonBeam=>k==Phoenix,
        OracleBeamOn|OracleBeamOff|Revelation|StasisWard=>k==Oracle,
        Nova=>k==Disruptor,NovaMove=>false,ObserverMobile|ObserverSurveillance=>k==Observer,
        PrismPhase|PrismTransport|PrismLoad|PrismUnload=>k==WarpPrism,Interceptors=>k==Carrier,
        TimeWarp=>k==Mothership,MassRecall=>matches!(k,Nexus|Mothership),BatteryRecharge=>k==ShieldBattery,
    }
}
fn skill(a:&Own,s:Skill,t:Target)->Option<Action>{
    (skill_supports(a.kind,s)&&a.detail.skills.contains(&s)).then_some(Action::Skill(s,t))
}
fn step_toward(from:Pos,to:Pos,d:f32)->Pos {
    let len=from.dist(to);if len<=d||len<0.01{to}else{Pos{x:from.x+(to.x-from.x)*d/len,y:from.y+(to.y-from.y)*d/len}}
}
fn safe_point(w:&World,a:&Own,goal:Pos)->Pos {
    // Candidate short retreat toward a real friendly base. L4 validates visibility/pathability.
    let safe=w.own.values().filter(|b|b.kind==Kind::Nexus&&b.ready&&!w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(b.pos)<10.0))
        .min_by(|b,c|a.pos.dist(b.pos).total_cmp(&a.pos.dist(c.pos))).map(|b|b.pos).unwrap_or(w.home);
    if a.pos.dist(safe)<3.0{
        let _=goal;
        // A unit already at the retreat destination must not charge back out
        // simply because its strategic goal still points at the enemy.
        safe
    }else{step_toward(a.pos,safe,5.0)}
}
fn cluster(w:&World,a:&Own,range:f32,radius:f32,min:usize,no_friendly:bool)->Option<Pos>{
    w.enemies.values().filter(|e|e.detail.armed&&a.pos.dist(e.pos)<=range)
        .filter_map(|e|{
            let n=w.enemies.values().filter(|q|q.detail.armed&&q.pos.dist(e.pos)<=radius).count();
            let safe=!no_friendly||!w.own.values().any(|q|q.ready&&q.pos.dist(e.pos)<radius+0.8);
            (safe&&n>=min).then_some((n,e.pos))
        }).max_by_key(|(n,_)|*n).map(|(_,p)|p)
}
// L3 local risk estimate from *visible* host ranges. A zero/unknown
// range is not evidence of a safe space. L4 still validates the destination.
fn cooldown_step(w:&World,a:&Own,e:&Enemy,goal:Pos)->Option<Pos>{
    let range=if e.detail.flying{a.detail.air_range}else{a.detail.ground_range};
    if !range.is_finite()||range<3.0{return None;}
    let current=match_tactics::exposure(w,a,a.pos);
    if current<=0.0{return None;}
    let limit=match (a.detail.cooldown_left,a.detail.movement_speed){
        (Some(c),Some(v)) if c.is_finite()&&v.is_finite()&&c>8.0&&v>0.0=>((c-4.0)*v/22.4).clamp(0.0,4.5),
        (Some(_),_)=>return None,
        _=>5.1, // legacy synthetic observations; native samples provide timing
    };
    let mut candidates=vec![safe_point(w,a,goal)];
    let dx=a.pos.x-e.pos.x;let dy=a.pos.y-e.pos.y;let d=dx.hypot(dy);
    if d>0.1{for angle in [0.0f32,0.65,-0.65]{
        let (sin,cos)=angle.sin_cos();
        candidates.push(Pos{x:a.pos.x+2.0*(dx*cos-dy*sin)/d,y:a.pos.y+2.0*(dx*sin+dy*cos)/d});
    }}
    // Keep a firing opportunity if possible; avoid diving into a different
    // visible threat or stepping farther than one short local action.
    if let Some(steps)=&a.detail.local_steps{candidates=steps.clone();}
    candidates.into_iter().filter(|p|p.valid()&&a.pos.dist(*p)<=limit&&
        p.dist(e.pos)>a.pos.dist(e.pos)+0.25&&p.dist(e.pos)<=range+2.5&&
        match_tactics::exposure(w,a,*p)+0.35<current)
        .min_by(|x,y|{
            let cost=|q:Pos|match_tactics::exposure(w,a,q)+formation_cost(w,a,q)*0.5+(q.dist(e.pos)-range).max(0.0)*0.8-crate::match_geography::position_advantage(w,a,q)*0.7;
            cost(*x).total_cmp(&cost(*y))
        })
}
fn move_if_needed(a:&Own,p:Pos)->Option<Action>{
    if p.valid()&&a.pos.dist(p)>1.0&&!matches!(a.order,Order::Move(q) if q.dist(p)<2.0){Some(Action::Move(p))}else{None}
}
fn formation_cost(w:&World,a:&Own,q:Pos)->f32{
    // Small spacing penalty, not an assertion of collision or guaranteed path.
    w.own.values().filter(|u|u.ready&&u.kind.army()&&u.detail.flying==a.detail.flying&&u.pos.dist(a.pos)>0.1)
        .map(|u|(1.6-u.pos.dist(q)).max(0.0)).sum::<f32>().min(10.0)
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub enum TacticalMode {#[default] Normal,Maneuver,Withdraw,Recover}
#[derive(Clone,Copy,Debug,Default)]
pub struct TacticalDecision {pub action:Option<Action>,pub mode:TacticalMode,pub redirected:bool}
#[derive(Default)]
pub struct ActorBrain {kind:Option<Kind>,retreat_since:Option<u64>,safe_since:Option<u64>}
fn strategic_point(g:Goal)->Option<Pos>{
    match g{Goal::Attack(p)|Goal::Guard(p)|Goal::Defend(p)|Goal::Rally(p)|Goal::Harass(p)|Goal::Support(p)|Goal::Scout(p)|Goal::Retreat(p)=>Some(p),_=>None}
}
fn retreat_anchor(w:&World,a:&Own,goal:Pos)->Pos{
    // Prefer a *powered, ready and visibly safe* battery with energy;
    // otherwise use an observed safe base. The point is only a local heading.
    let battery=w.own.values().filter(|b|b.kind==Kind::ShieldBattery&&b.ready&&b.detail.powered&&
        b.detail.energy.map_or(false,|e|e>=10)&&a.pos.dist(b.pos)<24.0&&match_tactics::exposure(w,a,b.pos)<0.5)
        .min_by(|x,y|a.pos.dist(x.pos).total_cmp(&a.pos.dist(y.pos)));
    battery.map(|b|b.pos).or_else(||crate::match_special::safe_base(w,a.pos)).unwrap_or(goal)
}
fn retreat_action(w:&World,a:&Own,anchor:Pos,facts:LocalFacts)->Option<Action>{
    if a.detail.stationary_mode{
        if let Some(x)=skill(a,Skill::ObserverMobile,Target::None).or_else(||skill(a,Skill::PrismTransport,Target::None)){return Some(x);}
    }
    let q=if let Some(steps)=&a.detail.local_steps{
        let current=facts.pressure;
        let score=|p:Pos|match_tactics::exposure(w,a,p)*4.0+p.dist(anchor)*0.18+formation_cost(w,a,p)*0.3-crate::match_geography::position_advantage(w,a,p)*0.7;
        // Do not route a retreat into greater currently observed danger.
        steps.iter().copied().filter(|p|p.valid()&&p.dist(a.pos)<=4.6&&
            (match_tactics::exposure(w,a,*p)+0.15<current||
             match_tactics::exposure(w,a,*p)<=current+0.01&&p.dist(anchor)+0.3<a.pos.dist(anchor)))
            .min_by(|x,y|score(*x).total_cmp(&score(*y)))
    }else{Some(step_toward(a.pos,anchor,5.0))};
    if let Some(q)=q {
        if facts.direct>0&&a.pos.dist(q)>2.0{
            if let Some(x)=skill(a,Skill::Blink,Target::Point(q)).or_else(||skill(a,Skill::ShadowStride,Target::Point(q))){return Some(x);}
        }
        if let Some(m)=move_if_needed(a,q){return Some(m);}
        if matches!(a.order,Order::Move(p) if p.dist(q)<2.0){return None;}
    }
    // A boxed-in conventional fighter may use a *current in-range*
    // defensive shot rather than stand idle, without pursuing a new target.
    if q.is_none()&&facts.direct>0&&a.kind.fighter()&&a.detail.weapon_ready{
        if let Some((&t,_))=w.enemies.iter().filter(|(t,_)|a.detail.threats.contains(*t)&&a.detail.in_range.contains(*t)&&a.attackable.contains(*t))
            .min_by(|(_,x),(_,y)|x.detail.hits.unwrap_or(u32::MAX).cmp(&y.detail.hits.unwrap_or(u32::MAX))){
            return if a.order==Order::Attack(Target::Unit(t)){None}else{Some(Action::Attack(Target::Unit(t)))};
        }
    }
    // Stop an obsolete attack/move rather than resume the strategic charge.
    if a.kind.army()&&matches!(a.order,Order::Move(_)|Order::Attack(_)){Some(Action::Hold)}else{None}
}
impl ActorBrain {
    pub fn decide(&mut self,w:&World,tag:Tag,a:&Own,goal:Goal,fire:&FireBook,facts:LocalFacts)->TacticalDecision{
        if self.kind!=Some(a.kind){*self=Self{kind:Some(a.kind),..Self::default()};}
        // Special/rescue/casting roles retain their original exclusive semantics.
        if matches!(a.order,Order::Casting(_))||strategic_point(goal).is_none()||!a.kind.army(){
            return TacticalDecision{action:basic_intent(w,tag,a,goal,fire),..Default::default()};
        }
        let target=strategic_point(goal).unwrap();
        let active=facts.direct>0||facts.pressure>0.25;
        let vulnerable=!a.kind.fighter()||matches!(a.kind,Kind::Oracle|Kind::Carrier|Kind::Mothership);
        let isolated=facts.direct>=3&&facts.allies<=1&&
            (facts.firing==0||a.shield_fraction.map_or(false,|v|v<0.55));
        let endangered=active&&(facts.fragile||isolated||vulnerable&&facts.direct>=2&&a.shield_fraction.map_or(false,|v|v<0.45));
        if endangered{self.retreat_since.get_or_insert(w.frame);self.safe_since=None;}
        let explicit=matches!(goal,Goal::Retreat(_));
        if explicit||self.retreat_since.is_some(){
            if active{self.safe_since=None;}else{self.safe_since.get_or_insert(w.frame);}
            let age=self.retreat_since.map_or(0,|f|w.frame.saturating_sub(f));
            let calm=self.safe_since.map_or(0,|f|w.frame.saturating_sub(f));
            let restored=a.shield_fraction.map_or(false,|v|v>=0.55)&&a.detail.health.map_or(true,|v|v>=0.45);
            // No arbitrary healing claim: a sufficiently long quiet window
            // allows re-entry even if a shield datum is unavailable.
            if !explicit&&!active&&calm>=48&&(restored||age>=336){
                self.retreat_since=None;self.safe_since=None;
            }else{
                let anchor=if explicit{target}else{retreat_anchor(w,a,w.home)};
                let mode=if active||explicit{TacticalMode::Withdraw}else{TacticalMode::Recover};
                let action=retreat_action(w,a,anchor,facts);
                return TacticalDecision{action,mode,redirected:false};
            }
        }
        let action=basic_intent(w,tag,a,goal,fire);
        let mode=if matches!(action,Some(Action::Move(_)))&&!a.detail.weapon_ready&&facts.firing>0&&active{
            TacticalMode::Maneuver
        }else{TacticalMode::Normal};
        let redirected=matches!(action,Some(Action::Attack(Target::Unit(t))) if !fire.saturated(tag,t,&w.enemies[&t])&&
            a.detail.in_range.contains(&t)&&a.detail.in_range.iter().any(|u|*u!=t&&
                w.enemies.get(u).map_or(false,|e|fire.saturated(tag,*u,e))));
        TacticalDecision{action,mode,redirected}
    }
}
pub fn local_intent(w:&World,tag:Tag,a:&Own,goal:Goal)->Option<Action>{
    ActorBrain::default().decide(w,tag,a,goal,&FireBook::default(),match_tactics::local(w,tag,a)).action
}
fn basic_intent(w:&World,tag:Tag,a:&Own,goal:Goal,fire:&FireBook)->Option<Action>{
    if matches!(a.order,Order::Casting(_)){return None;}
    // L3 implements only the local behavior of L2-delegated special roles.
    match goal {
        Goal::CreateScout(_) => return skill(a,Skill::HallucinatePhoenix,Target::None),
        Goal::Recall(p) => return skill(a,Skill::MassRecall,Target::Point(p)),
        Goal::RecallWait(p) => {
            if a.pos.dist(p)>2.0{return move_if_needed(a,p);}
            return if matches!(a.order,Order::Move(_)|Order::Attack(_)){Some(Action::Hold)}else{None};
        },
        Goal::Board(prism) => {
            let transport=w.own.get(&prism)?;
            if transport.kind!=Kind::WarpPrism||!transport.ready{return None;}
            if a.pos.dist(transport.pos)>5.0{return move_if_needed(a,transport.pos);}
            return None; // the prism owns the actual loading command
        },
        Goal::Evacuate(passenger,drop) => {
            if a.kind!=Kind::WarpPrism{return None;}
            if a.detail.stationary_mode{return skill(a,Skill::PrismTransport,Target::None);}
            if let Some(t)=passenger {
                let u=w.own.get(&t)?;
                if !crate::match_special::boardable(u)||u.detail.cargo_size>a.detail.cargo_free(){return None;}
                if a.pos.dist(u.pos)<=5.0 {
                    if let Some(x)=skill(a,Skill::PrismLoad,Target::Unit(t)){return Some(x);}
                }
                return if a.pos.dist(u.pos)>4.0{move_if_needed(a,u.pos)}else{None};
            }
            if a.detail.cargo.is_empty()||!crate::match_special::safe_area(w,drop,13.0){return None;}
            // Unload near a friendly base, not onto the Nexus footprint.
            let mut cells=vec![];
            let rotation=((w.frame/112)%8) as usize;
            for i in 0..8 {let angle=((i+rotation)%8) as f32*std::f32::consts::TAU/8.0;
                let q=Pos{x:drop.x+6.0*angle.cos(),y:drop.y+6.0*angle.sin()};
                if crate::match_special::safe_area(w,q,10.0)&&!w.own.values().any(|u|!u.detail.flying&&u.pos.dist(q)<1.5){cells.push(q);}
            }
            let cell=cells.first().copied().unwrap_or(drop);
            if a.pos.dist(cell)<5.0 {if let Some(x)=skill(a,Skill::PrismUnload,Target::Point(cell)){return Some(x);}}
            return move_if_needed(a,cell);
        },
        Goal::NovaControl(p) => {
            if a.kind!=Kind::NovaOrb||!crate::match_special::safe_nova_point(w,p,tag){return None;}
            return move_if_needed(a,p);
        },
        Goal::ShadeControl(p) => {
            if a.kind!=Kind::Shade{return None;}
            if !crate::match_special::safe_area(w,a.pos,5.0){return skill(a,Skill::CancelShade,Target::None);}
            return if a.pos.dist(p)<2.0{None}else{move_if_needed(a,step_toward(a.pos,p,5.0))};
        },
        Goal::CancelTransfer=>return skill(a,Skill::CancelShade,Target::None),
        _=>{}
    }
    if let Goal::Mine(t)=goal {
        return if matches!(a.order,Order::Gather(q) if q==t)||a.order==Order::Return {None}else{Some(Action::Gather(t))};
    }
    let p=match goal {
        Goal::Guard(p)|Goal::Defend(p)|Goal::Scout(p)|Goal::Harass(p)|Goal::Attack(p)|Goal::Rally(p)|Goal::Retreat(p)|Goal::Support(p)=>p,
        _=>return None
    };
    let low=a.shield_fraction.map_or(false,|v|v<0.20)&&a.detail.health.map_or(false,|v|v<0.70);
    let close_threat=!a.detail.threats.is_empty()||w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(a.pos)<5.0);
    let retreat=matches!(goal,Goal::Retreat(_))||(low&&close_threat&&a.kind.army()&&a.detail.local_steps.is_none());
    let hostile=w.enemies.iter().filter(|(_,e)|e.detail.armed&&a.pos.dist(e.pos)<12.0).count();
    let own_near=w.own.values().filter(|u|u.ready&&u.kind.fighter()&&u.pos.dist(a.pos)<6.0).count();
    let combat_allowed=matches!(goal,Goal::Attack(_)|Goal::Defend(_)|Goal::Harass(_)|Goal::Guard(_)|Goal::Rally(_));
    // Passive infrastructure receives a support purpose, not a moving army task.
    if a.kind==Kind::Nexus {
        if let Some((&t,_))=w.own.iter().filter(|(_,u)|u.ready&&u.kind==Kind::ShieldBattery&&!u.detail.battery_overcharged&&
            a.pos.dist(u.pos)<12.0&&w.enemies.values().any(|e|e.detail.armed&&e.pos.dist(u.pos)<9.0))
            .min_by(|(_,x),(_,y)|a.pos.dist(x.pos).total_cmp(&a.pos.dist(y.pos))){
            if let Some(x)=skill(a,Skill::BatteryOvercharge,Target::Unit(t)){return Some(x);}
        }
        if a.detail.energy.unwrap_or(0)>=50 {
            let target=w.own.iter().filter(|(_,u)|u.ready&&!u.detail.chrono&&matches!(u.order,Order::Macro(Job::Train(_)|Job::Research(_),_)))
                .min_by_key(|(_,u)|match u.order{Order::Macro(Job::Research(_),_)=>0,Order::Macro(Job::Train(Kind::Probe),_)=>1,_=>2})
                .map(|(&t,_)|t);
            if let Some(t)=target{return skill(a,Skill::Chrono,Target::Unit(t));}
        }return None;
    }
    if a.kind==Kind::ShieldBattery {
        // Most versions already recharge automatically; manual admission only
        // exists if the active client actually reports it.
        if let Some((&t,_))=w.own.iter().filter(|(&t,u)|t!=tag&&u.ready&&!u.kind.temporary()&&
            u.shield_fraction.map_or(false,|f|f<0.55)&&u.pos.dist(a.pos)<5.0)
            .min_by(|(_,x),(_,y)|x.shield_fraction.unwrap_or(1.0).total_cmp(&y.shield_fraction.unwrap_or(1.0))){
            return skill(a,Skill::BatteryRecharge,Target::Unit(t));
        }return None;
    }
    if a.kind==Kind::PhotonCannon {
        return w.enemies.iter().find(|(t,e)|a.detail.in_range.contains(*t)&&a.attackable.contains(*t)&&e.detail.armed)
            .and_then(|(&t,_)|if a.order==Order::Attack(Target::Unit(t)){None}else{Some(Action::Attack(Target::Unit(t)))});
    }
    if retreat {
        let destination=if matches!(goal,Goal::Retreat(_)){step_toward(a.pos,p,5.0)}else{safe_point(w,a,p)};
        if close_threat&&a.pos.dist(destination)>2.0 {
            if let Some(x)=skill(a,Skill::Blink,Target::Point(destination)).or_else(||skill(a,Skill::ShadowStride,Target::Point(destination))){return Some(x);}
        }
        if a.detail.stationary_mode {
            if let Some(x)=skill(a,Skill::ObserverMobile,Target::None).or_else(||skill(a,Skill::PrismTransport,Target::None)){return Some(x);}
        }
        return move_if_needed(a,destination);
    }
    if a.kind==Kind::HallucinatedPhoenix{return if matches!(goal,Goal::Scout(_)){move_if_needed(a,p)}else{None};}
    if a.kind==Kind::Probe{return if matches!(goal,Goal::Guard(_))&&a.pos.dist(p)<5.0{None}else{move_if_needed(a,p)};}
    if a.kind==Kind::Observer {
        if a.detail.stationary_mode&&a.pos.dist(p)>5.0{return skill(a,Skill::ObserverMobile,Target::None);}
        if matches!(goal,Goal::Guard(_)|Goal::Defend(_))&&a.pos.dist(p)<6.0&&!close_threat&&!a.detail.stationary_mode {
            return skill(a,Skill::ObserverSurveillance,Target::None);
        }return move_if_needed(a,p);
    }
    if a.kind==Kind::WarpPrism {
        let staging=step_toward(p,w.home,12.0);
        if a.detail.stationary_mode {
            if close_threat||a.pos.dist(staging)>16.0{return skill(a,Skill::PrismTransport,Target::None);}
            return None;
        }
        if !w.near_base(p,16.0)&&!close_threat&&a.pos.dist(staging)<4.0&&w.ready_army()>=8 {
            if let Some(x)=skill(a,Skill::PrismPhase,Target::None){return Some(x);}
        }return move_if_needed(a,staging);
    }
    if matches!(goal,Goal::Scout(_)){
        // Scout does not opportunistically start a new attack.
        if close_threat&&a.shield_fraction.map_or(false,|v|v<0.4){return move_if_needed(a,safe_point(w,a,p));}
        return move_if_needed(a,p);
    }
    if !combat_allowed{return None;}
    // Typed skill candidates. Availability comes from L0; L4 checks actual current
    // game-data target type, cast range, ownership, visibility and terrain.
    match a.kind {
        Kind::Sentry=>{
            if hostile>=2&&own_near>=3&&!a.detail.guardian {
                if let Some(x)=skill(a,Skill::GuardianShield,Target::None){return Some(x);}
            }
            if matches!(goal,Goal::Defend(_)) {
                if let Some(q)=cluster(w,a,7.0,2.0,3,true){if let Some(x)=skill(a,Skill::ForceField,Target::Point(q)){return Some(x);}}
            }
        },
        Kind::HighTemplar=>{
            if let Some(q)=cluster(w,a,9.0,2.0,3,true){if let Some(x)=skill(a,Skill::Storm,Target::Point(q)){return Some(x);}}
            if let Some((&t,_))=w.enemies.iter().filter(|(_,e)|!e.structure&&e.detail.energy.unwrap_or(0)>=50&&a.pos.dist(e.pos)<10.0)
                .max_by_key(|(_,e)|e.detail.energy.unwrap_or(0)){if let Some(x)=skill(a,Skill::Feedback,Target::Unit(t)){return Some(x);}}
        },
        Kind::Disruptor=>{
            let q=w.enemies.values().filter(|e|!e.detail.flying&&a.pos.dist(e.pos)<12.0&&crate::match_special::safe_nova_point(w,e.pos,tag))
                .filter(|e|w.enemies.values().filter(|u|!u.detail.flying&&u.pos.dist(e.pos)<2.5).count()>=3)
                .max_by_key(|e|w.enemies.values().filter(|u|!u.detail.flying&&u.pos.dist(e.pos)<2.5).count()).map(|e|e.pos);
            if let Some(q)=q{if let Some(x)=skill(a,Skill::Nova,Target::Point(q)){return Some(x);}}
        },
        Kind::VoidRay=>{
            if hostile>0&&!a.detail.alignment&&w.enemies.iter().any(|(t,e)|a.detail.in_range.contains(t)&&e.detail.armed&&e.detail.armored&&e.detail.hits.unwrap_or(0)>80){
                if let Some(x)=skill(a,Skill::PrismaticAlignment,Target::None){return Some(x);}
            }
        },
        Kind::Phoenix=>{
            if let Some((&t,_))=w.enemies.iter().filter(|(_,e)|!e.structure&&!e.detail.flying&&e.detail.armed&&e.detail.attributes&crate::match_composition::MASSIVE==0&&a.pos.dist(e.pos)<6.0)
                .max_by_key(|(_,e)|e.detail.hits.unwrap_or(0)){
                if let Some(x)=skill(a,Skill::GravitonBeam,Target::Unit(t)){return Some(x);}
            }
        },
        Kind::Oracle=>{
            let ground=w.enemies.values().any(|e|!e.structure&&!e.detail.flying&&a.pos.dist(e.pos)<6.0);
            if ground&&!a.detail.oracle_beam{
                if let Some(x)=skill(a,Skill::OracleBeamOn,Target::None){return Some(x);}
            }else if !ground&&a.detail.oracle_beam{
                if let Some(x)=skill(a,Skill::OracleBeamOff,Target::None){return Some(x);}
            }
            if let Some(q)=cluster(w,a,8.0,3.0,3,false){
                if let Some(x)=skill(a,Skill::Revelation,Target::Point(q)){return Some(x);}
            }
            if matches!(goal,Goal::Defend(_))&&!close_threat&&a.pos.dist(p)<7.0{
                if let Some(x)=skill(a,Skill::StasisWard,Target::Point(step_toward(a.pos,p,4.0))){return Some(x);}
            }
        },
        Kind::Zealot=>{
            if let Some((&t,_))=w.enemies.iter().filter(|(t,e)|a.attackable.contains(*t)&&e.detail.armed&&a.pos.dist(e.pos)>2.5&&a.pos.dist(e.pos)<7.0)
                .min_by(|(_,l),(_,r)|a.pos.dist(l.pos).total_cmp(&a.pos.dist(r.pos))){
                if let Some(x)=skill(a,Skill::Charge,Target::Unit(t)){return Some(x);}
            }
        },
        Kind::Adept=>{
            if matches!(goal,Goal::Harass(_))&&!close_threat&&a.pos.dist(p)>7.0 {
                if let Some(x)=skill(a,Skill::AdeptShade,Target::Point(step_toward(a.pos,p,7.0))){return Some(x);}
            }
        },
        Kind::Mothership=>{
            if let Some(q)=cluster(w,a,10.0,3.0,4,true){if let Some(x)=skill(a,Skill::TimeWarp,Target::Point(q)){return Some(x);}}
        },
        _=>{}
    }
    // Actors with no conventional attack follow the team from a short reserve distance.
    if !a.kind.fighter(){
        let front=w.own.values().filter(|u|u.ready&&u.kind.fighter()&&u.pos.dist(p)<16.0)
            .min_by(|x,y|x.pos.dist(p).total_cmp(&y.pos.dist(p))).map(|u|u.pos).unwrap_or(p);
        let reserve=step_toward(front,w.home,5.0);
        if match_tactics::exposure(w,a,reserve)>match_tactics::exposure(w,a,a.pos)+1.0{return None;}
        return move_if_needed(a,reserve);
    }
    let scoped=|t:Tag,e:&Enemy|a.attackable.contains(&t)&&a.pos.dist(e.pos)<18.0&&
        (!matches!(goal,Goal::Guard(_)|Goal::Defend(_))||e.pos.dist(p)<24.0)&&
        (!matches!(goal,Goal::Rally(_))||e.pos.dist(p)<12.0||a.detail.threats.contains(&t));
    let ready_window=a.detail.weapon_ready&&w.enemies.iter().any(|(&t,e)|scoped(t,e)&&a.detail.in_range.contains(&t));
    let target=w.enemies.iter().filter(|(t,e)|scoped(**t,e)&&(!ready_window||a.detail.in_range.contains(*t)))
        .min_by(|(lt,l),(rt,r)|{
            let score=|t:Tag,e:&Enemy|a.pos.dist(e.pos)-(if a.detail.in_range.contains(&t){9.0}else{0.0})-
                (if matches!(goal,Goal::Harass(_))&&e.worker{8.0}else{0.0})-
                (if e.detail.armed{2.0}else{0.0})-(if a.order==Order::Attack(Target::Unit(t)){2.0}else{0.0})+
                e.detail.hits.unwrap_or(200).min(600) as f32*0.008
                + (if a.detail.weapon_ready&&a.detail.in_range.contains(&t){fire.score(tag,t,e)}else{0.0})
                -(if e.detail.armed&&a.detail.threats.contains(&t){1.5}else{0.0})
                -(if matches!(e.detail.kind,Some(Kind::HighTemplar|Kind::Disruptor|Kind::Colossus)){2.5}else{0.0})
                -crate::match_composition::weapon_value(&w.combat,a.kind,crate::match_composition::Signature::enemy(e))
                    .map_or_else(||if a.kind==Kind::Immortal&&e.detail.armored||a.kind==Kind::Adept&&e.detail.light{2.0}else{0.0},|v|(v*0.12).min(5.0));
            score(**lt,l).total_cmp(&score(**rt,r))
        });
    if let Some((&t,e))=target{
        if let Order::Attack(Target::Unit(old))=a.order{
            if ready_window&&a.detail.in_range.contains(&old)&&w.enemies.get(&old).map_or(false,|e|scoped(old,e)&&!fire.saturated(tag,old,e)){
                return None;
            }
        }
        // A local ranged Actor may improve its subsequent firing window
        // while its own weapon is unavailable. Never cancel a ready shot.
        if !a.detail.weapon_ready&&a.detail.in_range.contains(&t)&&matches!(a.kind,Kind::Stalker|Kind::Adept|Kind::Immortal|Kind::Colossus|Kind::Tempest|Kind::Phoenix|Kind::VoidRay) {
            if let Some(q)=cooldown_step(w,a,e,p){
                if let Some(m)=move_if_needed(a,q){return Some(m);}
                // A still-valid cooldown maneuver already underway should not
                // be replaced by an attack merely because its destination is stable.
                if matches!(a.order,Order::Move(old) if old.dist(q)<2.0){return None;}
            }
        }
        if a.order!=Order::Attack(Target::Unit(t)){return Some(Action::Attack(Target::Unit(t)));}return None;
    }
    if matches!(goal,Goal::Attack(_)|Goal::Harass(_)|Goal::Rally(_)){
        if a.pos.dist(p)>3.0&&!matches!(a.order,Order::Attack(Target::Point(q)) if q.dist(p)<2.0){return Some(Action::Attack(Target::Point(p)));}
        if matches!(goal,Goal::Rally(_))&&a.pos.dist(p)<=3.0&&matches!(a.order,Order::Move(_)|Order::Attack(_)){return Some(Action::Hold);}
        return None;
    }
    if a.pos.dist(p)>10.0{move_if_needed(a,p)}else if matches!(a.order,Order::Attack(_)){Some(Action::Hold)}else{None}
}
