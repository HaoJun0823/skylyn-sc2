//! L3 per-Actor decisions. No SDK handles, task creation or shared resource claims.
use crate::match_ai::*;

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
fn move_if_needed(a:&Own,p:Pos)->Option<Action>{
    if p.valid()&&a.pos.dist(p)>1.0&&!matches!(a.order,Order::Move(q) if q.dist(p)<2.0){Some(Action::Move(p))}else{None}
}
pub fn local_intent(w:&World,tag:Tag,a:&Own,goal:Goal)->Option<Action>{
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
    let retreat=matches!(goal,Goal::Retreat(_))||(low&&close_threat&&a.kind.army());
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
            if hostile>0&&!a.detail.alignment&&w.enemies.iter().any(|(t,e)|a.detail.in_range.contains(t)&&e.detail.armed&&e.detail.hits.unwrap_or(0)>120){
                if let Some(x)=skill(a,Skill::PrismaticAlignment,Target::None){return Some(x);}
            }
        },
        Kind::Phoenix=>{
            if let Some((&t,_))=w.enemies.iter().filter(|(_,e)|!e.structure&&!e.detail.flying&&e.detail.armed&&a.pos.dist(e.pos)<6.0)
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
    if !a.kind.fighter(){return move_if_needed(a,step_toward(p,w.home,8.0));}
    let target=w.enemies.iter().filter(|(t,e)|a.attackable.contains(*t)&&a.pos.dist(e.pos)<13.0&&
        (!matches!(goal,Goal::Guard(_)|Goal::Defend(_))||e.pos.dist(p)<24.0)&&
        (!matches!(goal,Goal::Rally(_))||e.pos.dist(p)<12.0||a.detail.threats.contains(*t)))
        .min_by(|(lt,l),(rt,r)|{
            let score=|t:Tag,e:&Enemy|a.pos.dist(e.pos)-(if a.detail.in_range.contains(&t){4.0}else{0.0})-
                (if matches!(goal,Goal::Harass(_))&&e.worker{8.0}else{0.0})-
                (if e.detail.armed{2.0}else{0.0})-(if a.order==Order::Attack(Target::Unit(t)){2.0}else{0.0})+
                e.detail.hits.unwrap_or(200).min(600) as f32*0.008;
            score(**lt,l).total_cmp(&score(**rt,r))
        });
    if let Some((&t,e))=target{
        // Short risk-driven retreat for ranged actors on cooldown, never a new task.
        if matches!(a.kind,Kind::Stalker|Kind::Adept|Kind::Immortal|Kind::Colossus|Kind::Tempest)&&
            !a.detail.weapon_ready&&a.detail.threats.contains(&t)&&a.shield_fraction.map_or(false,|v|v<0.4)&&a.detail.in_range.contains(&t) {
            let q=safe_point(w,a,p);if q.dist(e.pos)>a.pos.dist(e.pos)+0.5 {if let Some(m)=move_if_needed(a,q){return Some(m);}}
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
