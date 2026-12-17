//! Explicit local interactive experiment. No auto-approval or standing grant.
//! Bounded waits occur only after a published stable suggestion; an operator
//! chooses one exact offer with the separate helper in a different terminal.
use skylyn_sc2::{approval::{self,Request},native_fleet::PREFIX,session::{Session,StepReport}};
use std::{fs::{self,File,OpenOptions},io::{Read,Write},path::{Path,PathBuf},thread,time::{Duration,Instant}};

pub struct Bridge{run:String,dir:PathBuf,wait:Duration,offers:u64,issued:bool}
impl Bridge{
    pub fn new(run:String,dir:PathBuf,wait_ms:u64)->Option<Self>{
        if !approval::valid_run_id(&run) || !(100..=30000).contains(&wait_ms)
            || !fs::symlink_metadata(&dir).ok()?.file_type().is_dir(){return None;}
        Some(Self{run,dir,wait:Duration::from_millis(wait_ms),offers:0,issued:false})
    }
    pub fn run(&self)->&str{&self.run}
    pub fn after_report(&mut self,session:&mut Session,report:&StepReport){
        if self.issued || self.offers>=approval::MAX_OFFERS{return;}
        let Some(h)=report.feedback.as_ref().and_then(|f|f.hint) else{return;};
        let Some(offer)=Request::offer(&self.run,report.frame,h) else{return;};
        self.offers+=1;
        println!("{}{{\"schema\":1,\"type\":\"offer\",\"request\":{}}}",PREFIX,offer.json());
        let offer_path=self.dir.join(format!("offer-{}.txt",offer.frame));
        let input=self.dir.join(format!("approval-{}.txt",offer.frame));
        let write=OpenOptions::new().write(true).create_new(true).open(&offer_path)
            .and_then(|mut f|{f.write_all(offer.text().as_bytes())?;f.sync_all()});
        if write.is_err(){
            result(&offer,"offer_io_failed",None);return;
        }
        // Flush the offer log before the bounded wait; no Session step or
        // SDK call is performed by the waiting loop.
        let _=std::io::stdout().flush();
        let deadline=Instant::now()+self.wait;
        loop{
            if Instant::now()>=deadline{result(&offer,"timeout",None);return;}
            match read_request(&input){
                Ok(None)=>thread::sleep(Duration::from_millis(25)),
                Err(status)=>{result(&offer,status,None);return;},
                Ok(Some(request))=>{
                    if Instant::now()>=deadline{result(&offer,"timeout",None);return;}
                    if !request.matches(&self.run,report.frame,h){
                        result(&offer,"mismatch",Some(&request));return;
                    }
                    if session.request_published_fleet_transfer(report,&self.run,&request).is_ok(){
                        self.issued=true;result(&offer,"issued",Some(&request));
                    }else{result(&offer,"core_rejected",Some(&request));}
                    return;
                }
            }
        }
    }
}
fn read_request(path:&Path)->Result<Option<Request>,&'static str>{
    match fs::symlink_metadata(path){
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),
        Err(_)=>return Err("unreadable"),
        Ok(meta) if !meta.file_type().is_file()=>return Err("unreadable"),
        Ok(meta) if meta.len()>approval::MAX_BYTES as u64=>return Err("malformed"),
        _=>{}
    }
    let mut data=Vec::new();
    File::open(path).and_then(|f|f.take((approval::MAX_BYTES+1) as u64).read_to_end(&mut data))
        .map_err(|_|"unreadable")?;
    Request::parse(&data).map(Some).ok_or("malformed")
}
fn result(offer:&Request,status:&str,received:Option<&Request>){
    let received=received.map_or_else(||"null".into(),Request::json);
    println!("{}{{\"schema\":1,\"type\":\"approval\",\"frame\":{},\"status\":\"{}\",\"received\":{}}}",
        PREFIX,offer.frame,status,received);
}
