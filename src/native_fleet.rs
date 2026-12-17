//! Alpha 14.5: fail-closed synchronous host routing for a Session fleet permit.
//! This is an additional scope screen, not a second issuer of authority.
//! Session owns current leases, membership, claims and the shared board.
use crate::{fleet as fl,operation::Phase,session::Command};
use std::collections::{BTreeMap,BTreeSet};

pub const PREFIX:&str="SKYLYN_FLEET_NATIVE ";

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct Attempt {
    pub permit:fl::Permit,pub gate_admitted:bool,pub sdk_returned:bool,
}
pub struct Gate {
    frame:u64,scopes:BTreeMap<u64,u64>,ready:BTreeSet<u64>,seen:BTreeSet<u64>,
    attempts:Vec<Attempt>,
}
impl Gate {
    pub fn new(frame:u64,scopes:BTreeMap<u64,u64>,ready:BTreeSet<u64>)->Self{
        Self{frame,scopes,ready,seen:BTreeSet::new(),attempts:Vec::new()}
    }
    /// Must be called by the scoped sink only. Repeated actor invocations
    /// within one callback fail closed even after an SDK-side no-call.
    pub fn dispatch(&mut self,permit:fl::Permit,command:Command,invoke:impl FnOnce()->bool)->bool{
        let p=permit.task;
        let action=match command{
            Command::Raid{actor,phase,..}|Command::RaidRecovery{actor,phase,..}=>
                actor==p.actor && matches!(phase,Phase::Advancing|Phase::Engaging|Phase::Returning),
            _=>false,
        };
        let admitted=action && p.frame==self.frame && p.actor!=0
            && (p.epoch==1 || p.epoch==2) && p.task!=0 && permit.team!=0
            && self.scopes.get(&p.task)==Some(&permit.team) && self.ready.contains(&p.actor)
            && self.seen.insert(p.actor);
        let returned=admitted && invoke();
        self.attempts.push(Attempt{permit,gate_admitted:admitted,sdk_returned:returned});
        returned
    }
    pub fn attempts(&self)->&[Attempt]{&self.attempts}
    pub fn step_line(&self,callback:u64,seq:u64,action_errors:usize)->String{
        let ready=self.ready.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(",");
        let attempts=self.attempts.iter().map(|r|{
            let p=r.permit.task;
            format!(concat!("{{\"team\":{},\"task\":{},\"actor\":{},\"epoch\":{},\"frame\":{},",
                "\"gate_admitted\":{},\"sdk_returned\":{}}}"),
                r.permit.team,p.task,p.actor,p.epoch,p.frame,r.gate_admitted,r.sdk_returned)
        }).collect::<Vec<_>>().join(",");
        format!(concat!("{}{{\"schema\":1,\"type\":\"step\",\"callback\":{},\"seq\":{},",
            "\"frame\":{},\"ready\":[{}],\"action_errors\":{},\"attempts\":[{}]}}"),
            PREFIX,callback,seq,self.frame,ready,action_errors,attempts)
    }
}
pub fn start_line(frame:u64,scopes:&BTreeMap<u64,u64>)->String{
    let scopes=scopes.iter().map(|(task,team)|format!("[{},{}]",task,team)).collect::<Vec<_>>().join(",");
    format!("{}{{\"schema\":1,\"type\":\"start\",\"frame\":{},\"mode\":\"evaluation_no_approval\",\"scopes\":[{}]}}",PREFIX,frame,scopes)
}
pub fn adaptive_start_line(frame:u64,scopes:&BTreeMap<u64,u64>,run:&str)->Option<String>{
    if !crate::approval::valid_run_id(run){return None;}
    let scopes=scopes.iter().map(|(task,team)|format!("[{},{}]",task,team)).collect::<Vec<_>>().join(",");
    Some(format!("{}{{\"schema\":1,\"type\":\"start\",\"frame\":{},\"mode\":\"adaptive_external_approval\",\"scopes\":[{}],\"run\":\"{}\"}}",PREFIX,frame,scopes,run))
}
pub fn rejected_line(frame:u64,callback:u64,seq:u64,attempts:usize)->String{
    format!("{}{{\"schema\":1,\"type\":\"rejected\",\"frame\":{},\"callback\":{},\"seq\":{},\"attempt_count\":{}}}",PREFIX,frame,callback,seq,attempts)
}
pub fn end_line(callbacks:u64,seq:u64)->String{
    format!("{}{{\"schema\":1,\"type\":\"end\",\"callbacks\":{},\"accepted\":{}}}",PREFIX,callbacks,seq)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{combat as f,handoff as h};
    fn gate()->Gate{Gate::new(20,BTreeMap::from([(10,70),(11,80)]),BTreeSet::from([40,41]))}
    fn permit()->fl::Permit{fl::Permit{team:70,task:h::Permit{task:10,actor:40,frame:20,epoch:1}}}
    fn cmd(actor:u64)->Command{Command::Raid{actor,phase:Phase::Advancing,action:f::Action::Hold{rally:None}}}
    #[test]
    fn exact_scope_and_no_retry_after_no_call(){
        let mut g=gate();let p=permit();
        assert!(!g.dispatch(p,cmd(40),||false));assert!(g.attempts()[0].gate_admitted);
        assert!(!g.dispatch(p,cmd(40),||panic!("duplicate SDK call")));
        assert!(!g.attempts()[1].gate_admitted);
    }
    #[test]
    fn rejects_bad_scope_without_sdk(){
        let mut g=gate();let p=permit();
        let bad=[fl::Permit{team:80,..p},fl::Permit{task:h::Permit{task:99,..p.task},..p},
            fl::Permit{task:h::Permit{frame:19,..p.task},..p},
            fl::Permit{task:h::Permit{epoch:3,..p.task},..p},
            fl::Permit{task:h::Permit{actor:99,..p.task},..p}];
        for p in bad{assert!(!g.dispatch(p,cmd(p.task.actor),||panic!("bad scope SDK call")));}
        assert!(!g.dispatch(p,cmd(41),||panic!("wrong actor")));
        assert!(!g.dispatch(p,Command::TrainProbe{nexus:40},||panic!("not raid")));
        assert!(g.dispatch(p,cmd(40),||true));
    }
    /// Synthetic serialization bridge only: closure return is not an SDK call.
    #[test]
    fn native_envelope_fixture_export(){
        let scopes=BTreeMap::from([(10,70),(11,80)]);
        let ready=BTreeSet::from([40,41,42,43]);
        println!("{}",start_line(6,&scopes));
        let first=Gate::new(7,scopes.clone(),BTreeSet::new());
        println!("{}",first.step_line(1,1,0));
        println!("{}",rejected_line(7,2,1,0));
        let mut gate=Gate::new(8,scopes.clone(),ready.clone());
        for (actor,task,team,x,y) in [(40,10,70,6.0,2.0),(41,10,70,6.0,4.0),(42,11,80,2.0,9.0),(43,11,80,4.0,9.0)]{
            let p=fl::Permit{team,task:h::Permit{actor,task,frame:8,epoch:1}};
            assert!(gate.dispatch(p,Command::Raid{actor,phase:Phase::Advancing,
                action:f::Action::Move{point:crate::economy::Pos{x,y},toward:None}},||true));
        }
        println!("{}",gate.step_line(3,2,0));
        let last=Gate::new(9,scopes,ready);println!("{}",last.step_line(4,3,0));
        println!("{}",end_line(4,3));
    }
    #[test]
    fn accepts_other_actor_and_separate_team(){
        let mut g=gate();let p=permit();
        assert!(g.dispatch(p,cmd(40),||true));
        let q=fl::Permit{team:80,task:h::Permit{actor:41,task:11,epoch:2,frame:20}};
        assert!(g.dispatch(q,cmd(41),||true));
        assert!(g.attempts().iter().all(|r|r.sdk_returned));
    }
}
