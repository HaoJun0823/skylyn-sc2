//! Alpha 14.6: exact report-bound local operator approval. This parser and
//! matcher do not mint authority; only Session::request_fleet_transfer can.
use crate::{advisory::Hint,handoff::Grant};
pub const MAX_BYTES:usize=512;
pub const MAX_OFFERS:u64=4;
pub const GRANT_ID:u64=90;
pub const MAGIC:&str="SKYLYN_APPROVAL_V1";

pub fn valid_run_id(s:&str)->bool{
    s.len()==32 && s.bytes().all(|c|c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Request{
    pub run:String,pub frame:u64,pub id:u64,pub actor:u64,pub from:u64,pub to:u64,
    pub from_team:u64,pub to_team:u64,pub epoch:u64,pub expires:u64,pub min_new_samples:u64,
}
impl Request{
    pub fn offer(run:&str,frame:u64,h:Hint)->Option<Self>{
        if !valid_run_id(run) || h.expected_epoch!=1 || h.expires<=frame{return None;}
        Some(Self{run:run.into(),frame,id:GRANT_ID,actor:h.actor,from:h.from,to:h.to,
            from_team:h.from_team,to_team:h.to_team,epoch:h.expected_epoch,expires:h.expires,min_new_samples:h.min_new_samples})
    }
    pub fn parse(bytes:&[u8])->Option<Self>{
        if bytes.len()>MAX_BYTES || !bytes.is_ascii(){return None;}
        let text=std::str::from_utf8(bytes).ok()?;
        let mut p=text.split_ascii_whitespace();
        if p.next()!=Some(MAGIC){return None;}
        let run=p.next()?.to_owned();
        if !valid_run_id(&run){return None;}
        fn u(s:&str)->Option<u64>{
            if s.is_empty() || !s.bytes().all(|b|b.is_ascii_digit()) || (s.len()>1 && s.starts_with('0')){return None;}
            s.parse().ok()
        }
        let r=Self{run,frame:u(p.next()?)?,id:u(p.next()?)?,actor:u(p.next()?)?,
            from:u(p.next()?)?,to:u(p.next()?)?,from_team:u(p.next()?)?,to_team:u(p.next()?)?,
            epoch:u(p.next()?)?,expires:u(p.next()?)?,min_new_samples:u(p.next()?)?};
        if p.next().is_some(){return None;}
        Some(r)
    }
    pub fn text(&self)->String{
        format!("{} {} {} {} {} {} {} {} {} {} {} {}\n",MAGIC,self.run,self.frame,self.id,
            self.actor,self.from,self.to,self.from_team,self.to_team,self.epoch,self.expires,self.min_new_samples)
    }
    pub fn json(&self)->String{
        // run is validated lowercase hex by construction at the boundary.
        format!(concat!("{{\"run\":\"{}\",\"frame\":{},\"id\":{},\"actor\":{},\"from\":{},\"to\":{},",
            "\"from_team\":{},\"to_team\":{},\"epoch\":{},\"expires\":{},\"min_new_samples\":{}}}"),
            self.run,self.frame,self.id,self.actor,self.from,self.to,self.from_team,self.to_team,self.epoch,self.expires,self.min_new_samples)
    }
    pub fn matches(&self,run:&str,frame:u64,h:Hint)->bool{
        Self::offer(run,frame,h).as_ref()==Some(self)
    }
    pub fn grant_if_exact(&self,run:&str,frame:u64,h:Hint)->Option<Grant>{
        self.matches(run,frame,h).then_some(Grant{id:self.id,actor:self.actor,from:self.from,
            to:self.to,expected_epoch:self.epoch,expires:self.expires})
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const RUN:&str="1234567890abcdef1234567890abcdef";
    fn hint()->Hint{Hint{actor:40,from:10,to:11,from_team:70,to_team:80,expected_epoch:1,expires:18,min_new_samples:2}}
    #[test]
    fn exact_roundtrip_and_grant(){
        let r=Request::offer(RUN,10,hint()).unwrap();
        let parsed=Request::parse(r.text().as_bytes()).unwrap();
        assert_eq!(parsed,r);assert_eq!(r.grant_if_exact(RUN,10,hint()).unwrap().id,90);
    }
    #[test]
    fn rejects_stale_and_other_run_or_hint(){
        let r=Request::offer(RUN,10,hint()).unwrap();
        assert!(r.grant_if_exact(RUN,11,hint()).is_none());
        assert!(r.grant_if_exact("00000000000000000000000000000000",10,hint()).is_none());
        assert!(r.grant_if_exact(RUN,10,Hint{expires:19,..hint()}).is_none());
        assert!(r.grant_if_exact(RUN,10,Hint{to_team:90,..hint()}).is_none());
    }
    #[test]
    fn approval_fixture_export(){
        let r=Request::offer(RUN,10,hint()).unwrap();
        print!("{}",r.text());
        println!("SKYLYN_APPROVAL_FIXTURE {}",r.json());
    }
    #[test]
    fn parse_fails_closed_on_unbounded_and_ambiguous_input(){
        let r=Request::offer(RUN,10,hint()).unwrap();
        assert!(Request::parse(&vec![b'x';513]).is_none());
        assert!(Request::parse(r.text().replace(" 90 "," +90 ").as_bytes()).is_none());
        assert!(Request::parse(r.text().replace(" 90 "," 090 ").as_bytes()).is_none());
        assert!(Request::parse(format!("{} extra",r.text()).as_bytes()).is_none());
        assert!(Request::parse(&[0xff]).is_none());
    }
}
