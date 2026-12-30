use super::{media::Capture, response, secret, PairingCode};
use std::{net::{IpAddr,Ipv4Addr}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool,Ordering},mpsc}, time::{Duration,Instant}};
use tiny_http::{Header,Method,Request,Response,Server};
static CONNECTED: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
pub fn open_view() -> bool {
    if !CONNECTED.load(Ordering::Acquire) {return false}
    OPEN.store(true, Ordering::Release);
    true
}
struct View {
    browser: Child,
    server: Server,
    host: String,
    token: String,
    _dir: tempfile::TempDir,
}
impl Drop for View {
    fn drop(&mut self) {
        let _ = self.browser.kill();
        let _ = self.browser.wait();
    }
}
impl View {
    fn start(root:&std::path::Path) -> Result<Self,String> {
        let server=Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
        let host=server.server_addr().to_string();
        let token=secret();
        let dir=tempfile::tempdir().map_err(|e|e.to_string())?;
        let browser=Command::new(super::control::brave(root)?)
            .arg(format!("--user-data-dir={}",dir.path().display()))
            .args(["--no-first-run","--no-default-browser-check","--disable-background-mode","--disable-extensions","--window-size=1140,800"])
            .arg(format!("--app=http://{host}/#{token}"))
            .stderr(Stdio::null()).spawn().map_err(|e|e.to_string())?;
        Ok(Self{browser,server,host,token,_dir:dir})
    }
}
pub struct Remote {
    code: PairingCode,
    phone: Option<(IpAddr,String,Instant)>,
    attempts:u8,
    event:String,
    pointer:String,
    view:Option<View>,
}
fn header(r:&Request,name:&'static str,value:&str)->bool {
    r.headers().iter().any(|h|h.field.equiv(name) && h.value.as_str()==value)
}
fn page(r:Request) {
    let html=include_str!("remote.html").replace("__SERVICES__", &serde_json::to_string(&super::SERVICES).unwrap());
    let mut result=Response::from_string(html);
    for (name,value) in [
        ("Content-Type","text/html; charset=utf-8"),
        ("Cache-Control","no-store"),
        ("Referrer-Policy","no-referrer"),
        ("Content-Security-Policy","default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; img-src blob:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"),
    ] {result.add_header(Header::from_bytes(name,value).unwrap())}
    let _=r.respond(result);
}
fn read(r:&mut Request)->Option<String>{
    let len=r.body_length().filter(|n| *n>0 && *n<=1024)?;
    let mut buf=vec![0;len];
    r.as_reader().read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}
impl Drop for Remote {fn drop(&mut self){self.end()}}
impl Remote {
    pub fn new()->Self{
        Self{code:PairingCode::new(""),phone:None,attempts:0,event:String::new(),pointer:String::new(),view:None}
    }
    pub fn begin(&mut self){
        self.code=PairingCode::new(&self.code.value);
        self.attempts=0;
        CONNECTED.store(true,Ordering::Release);
    }
    pub fn end(&mut self){
        CONNECTED.store(false,Ordering::Release);
        OPEN.store(false,Ordering::Release);
        self.phone=None;
        self.view=None;
        self.event.clear();
        self.pointer.clear();
    }
    pub fn viewing(&self)->bool{self.view.is_some()}
    pub fn sync(&mut self,state:&str,audio_failed:bool)->String{
        if self.phone.as_ref().is_some_and(|p|p.2.elapsed()>Duration::from_secs(1800)){
            self.phone=None;
            self.code=PairingCode::new(&self.code.value);
        }
        if self.phone.is_none(){self.code.refresh(true);}
        let pin=if self.phone.is_some(){"linked"}else if self.attempts>=6{"locked"}else{&self.code.value};
        let active=if self.phone.is_some() || self.view.is_some(){"yes"}else{"no"};
        let event=std::mem::take(&mut self.event);
        let pointer=std::mem::take(&mut self.pointer);
        let event=if event.is_empty(){"-"}else{&event};
        let pointer=if pointer.is_empty(){"-"}else{&pointer};
        format!("{state}|{pin}|{active}|{event}|{pointer}|{audio_failed}")
    }
    pub fn phone(&mut self,mut r:Request,addr:IpAddr,ip:Ipv4Addr,cap:Option<&Capture>){
        if r.method()==&Method::Get && matches!(r.url(),"/"|"/remote"){return page(r)}
        if r.method()!=&Method::Post || !header(&r,"Origin",&format!("https://{ip}:8796")){
            return response(r,403,"Denied")
        }
        let Some(cap)=cap else{return response(r,409,"Connect your Roku first.")};
        if r.url()=="/pair-phone" {
            if self.phone.is_some() || self.attempts>=6{return response(r,403,"Reconnect Harbor Cast to pair again.")}
            let Some(value)=read(&mut r) else{return response(r,400,"Enter the TV code.")};
            if !self.code.valid() || value!=self.code.value {
                self.attempts+=1;
                return response(r,403,"Check the phone code on the TV.")
            }
            let key=secret();
            self.phone=Some((addr,key.clone(),Instant::now()));
            return response(r,200,&key)
        }
        if let Some((peer,key,last))=&mut self.phone {
            if addr==*peer && header(&r,"X-Harbor",key) && last.elapsed()<Duration::from_secs(1800) && r.url()=="/control" {
                *last=Instant::now();
                return self.control(r,cap,false)
            }
        }
        response(r,401,"Pair again on the TV.")
    }
    pub fn tick(&mut self,root:&std::path::Path,cap:Option<&Capture>)->Result<(),String>{
        let Some(cap)=cap else{return Ok(())};
        if self.view.as_mut().is_some_and(|v|!matches!(v.browser.try_wait(),Ok(None))) {self.view=None}
        if OPEN.swap(false,Ordering::AcqRel) && self.view.is_none(){self.view=Some(View::start(root)?)}
        let Some(view)=&self.view else{return Ok(())};
        let Ok(Some(r))=view.server.try_recv() else{return Ok(())};
        if !header(&r,"Host",&view.host){return Ok(response(r,403,"Denied"))}
        if r.method()==&Method::Get && r.url()=="/" {return Ok(page(r))}
        if r.method()!=&Method::Post || !header(&r,"Origin",&format!("http://{}",view.host)) || !header(&r,"X-Harbor",&view.token){
            return Ok(response(r,403,"Denied"))
        }
        if r.url()=="/frame"{
            let frame=cap.frames.lock().unwrap().clone();
            let _=r.respond(Response::from_data(frame).with_header(Header::from_bytes("Content-Type","image/jpeg").unwrap()).with_header(Header::from_bytes("Cache-Control","no-store").unwrap()));
        }else if r.url()=="/control"{self.control(r,cap,true)}
        else{response(r,404,"Missing")}
        Ok(())
    }
    fn control(&mut self,mut r:Request,cap:&Capture,desktop:bool){
        let Some(cmd)=read(&mut r) else{return response(r,400,"Invalid input")};
        if !desktop && cmd=="disconnect" {
            self.phone=None;
            self.code=PairingCode::new(&self.code.value);
            return response(r,200,"OK")
        }
        if cmd=="back" {
            let (tx,rx)=mpsc::channel();
            if cap.keys.try_send((2,tx)).is_err(){return response(r,429,"Busy")}
            match rx.recv_timeout(Duration::from_secs(1)).as_deref(){
                Ok("apps")=>self.event="apps".into(),
                Ok("page")=>self.pointer="move".into(),
                _=>return response(r,409,"Try Back again.")
            }
            return response(r,200,"OK")
        }
        let is_text=cmd.strip_prefix("text/").is_some_and(|s| !s.is_empty() && !s.chars().any(char::is_control));
        let scroll=cmd.strip_prefix("scroll/").is_some_and(|s|s.parse::<i32>().is_ok_and(|v|(-900..=900).contains(&v)));
        if !super::control::allowed(&cmd) && !is_text && !scroll{return response(r,400,"Invalid command")}
        let (ack,reply)=mpsc::channel();
        if cap.commands.try_send((cmd.clone(),is_text.then_some(ack))).is_err(){return response(r,429,"Busy")}
        if is_text && reply.recv_timeout(Duration::from_secs(1))!=Ok(true) {
            return response(r,409,"Select a text field on a secure page first.")
        }
        if let Some(i)=cmd.strip_prefix("site/"){self.event=format!("site{i}")}
        else if cmd=="home"{self.event="apps".into()}
        else if let Some(point)=cmd.strip_prefix("pointer/").or_else(||cmd.strip_prefix("click/")){self.pointer=point.into()}
        else if self.pointer.is_empty(){self.pointer="move".into()}
        response(r,200,"OK")
    }
}
