//! Host-owned identities for supervised local HTTPS. No private material crosses
//! the component API. Network authority is an exact-origin, revocable lease.
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
use super::{Manifest,SettingDef,SettingKind,programs};

pub use crate::platform::local_https_identity as identity;

pub const CERT_ARG:&str="{data}/server-tls/cert.pem";
pub const KEY_ARG:&str="{data}/server-tls/key.pem";

#[derive(Debug,Clone,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub program:String,
    pub port:u16,
    pub origin_setting:String,
    pub listen_setting:String,
}
impl Plan {
    pub fn checked(manifest:&Manifest,program:&str,port:u16,origin_setting:&str,listen_setting:&str)->Result<Self,String>{
        Self::checked_parts(manifest.programs.as_ref(),&manifest.settings,&manifest.net_setting_hosts,program,port,origin_setting,listen_setting)
    }
    pub fn checked_parts(permission:Option<&programs::Permission>,settings:&[SettingDef],net_settings:&[String],program:&str,port:u16,origin_setting:&str,listen_setting:&str)->Result<Self,String>{
        if !programs::valid_name(program) || port<1024{return Err("Choose a program name and an unprivileged loopback port (1024–65535).".into());}
        if !settings.iter().any(|d|d.key==origin_setting && d.kind==SettingKind::Url) || !settings.iter().any(|d|d.key==listen_setting && d.kind==SettingKind::Text) || origin_setting==listen_setting {
            return Err("Local HTTPS needs separate declared URL and text listener settings.".into());
        }
        if !net_settings.iter().any(|k|k==origin_setting){return Err("The URL setting must be declared in this extension's network permission.".into());}
        let origin=format!("{{setting:{origin_setting}}}");let listen=format!("{{setting:{listen_setting}}}");
        if !permission.is_some_and(|p|p.commands.iter().any(|c|[origin.as_str(),listen.as_str(),CERT_ARG,KEY_ARG].iter().all(|required|c.args.iter().any(|a|a==required)))) {
            return Err("Declare the server's exact TLS certificate, key, origin and listener arguments in Programs.".into());
        }
        Ok(Self{program:program.into(),port,origin_setting:origin_setting.into(),listen_setting:listen_setting.into()})
    }
    pub fn origin(&self)->String{format!("https://localhost:{}",self.port)}
    pub fn listen(&self)->String{format!("127.0.0.1:{}",self.port)}
}

/// Public progress only. Private certificate/key bytes are never represented.
#[derive(Debug,Clone,Copy,Default,PartialEq,Eq)]
pub enum Phase {#[default]Unset,Preparing,Approval,Trust,Ready,Unsupported,Denied,Failed}
#[derive(Debug,Clone,Default,PartialEq,Eq)]
pub struct Info {pub phase:Phase,pub origin:Option<String>,pub listen:Option<String>,pub ca_fingerprint:Option<String>,pub message:Option<String>}
pub fn event_name(program:&str)->String{format!("/local-https/{program}")}

/// The public authority belongs to one approved, currently owned process.
/// All outstanding snapshots share its revocation flag. No CA key is stored.
#[derive(Clone)]
pub struct Authority {
    origin:String,
    ca_der:Arc<[u8]>,
    active:Arc<AtomicBool>,
}
impl std::fmt::Debug for Authority {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{f.debug_struct("LocalHttpsAuthority").field("origin",&self.origin).field("active",&self.active.load(Ordering::Acquire)).finish_non_exhaustive()}
}
impl PartialEq for Authority {fn eq(&self,other:&Self)->bool{self.origin==other.origin && self.ca_der==other.ca_der && Arc::ptr_eq(&self.active,&other.active)}}
impl Eq for Authority {}
impl Authority {
    /// Constructed by the host after identity/approval validation. Starts inactive.
    pub fn new(origin:String,ca_der:Vec<u8>)->Result<Self,String>{
        let url=url::Url::parse(&origin).map_err(|_|"Invalid local HTTPS origin.")?;
        if url.scheme()!="https" || url.host_str()!=Some("localhost") || url.port_or_known_default().is_none_or(|p|p<1024) || url.origin().ascii_serialization()!=origin || ca_der.is_empty() || ca_der.len()>64*1024 {
            return Err("Local HTTPS authority needs an exact localhost origin and a bounded public certificate.".into());
        }
        Ok(Self{origin,ca_der:ca_der.into(),active:Arc::new(AtomicBool::new(false))})
    }
    /// Activate only for an owned running supervised process; never an occupied
    /// listener being monitored. Stop/revoke/remove must call this with false.
    pub fn set_running(&self,owned:bool){self.active.store(owned,Ordering::Release);}
    pub fn is_active(&self)->bool{self.active.load(Ordering::Acquire)}
    pub fn matches_origin(&self,url:&url::Url)->bool{url.origin().ascii_serialization()==self.origin}
    pub fn permits(&self,url:&url::Url)->bool{self.active.load(Ordering::Acquire) && url.scheme()=="https" && url.host_str()==Some("localhost") && url.username().is_empty() && url.password().is_none() && url.origin().ascii_serialization()==self.origin}
    pub fn certificate_for(&self,url:&url::Url)->Option<&[u8]>{self.permits(url).then_some(self.ca_der.as_ref())}
}

#[cfg(test)]mod tests {
 use super::*;
 #[test]fn exact_origin_and_shared_revocation_never_grant_other_hosts_or_ports(){
  let a=Authority::new("https://localhost:8443".into(),vec![1,2,3]).unwrap();let snapshot=a.clone();
  let valid=url::Url::parse("https://localhost:8443/api/attention").unwrap();assert!(!a.permits(&valid));a.set_running(true);assert!(snapshot.permits(&valid));
  for bad in ["https://localhost:8444/api/attention","http://localhost:8443/","https://127.0.0.1:8443/","https://localhost.example:8443/","https://localhost.:8443/","https://user@localhost:8443/"]{assert!(!a.permits(&url::Url::parse(bad).unwrap()),"{bad}");}
  a.set_running(false);assert!(!snapshot.permits(&valid));assert!(snapshot.certificate_for(&valid).is_none());
 }
 #[test]fn construction_refuses_normal_internet_origins_and_privileged_ports(){
  for bad in ["https://example.com:8443","https://127.0.0.1:8443","https://localhost","https://localhost:443","https://localhost:8443/","http://localhost:8443"]{assert!(Authority::new(bad.into(),vec![1]).is_err(),"{bad}");}
 }
}
