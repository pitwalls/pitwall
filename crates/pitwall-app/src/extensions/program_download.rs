//! HTTPS transport for pinned program downloads. Redirects are handled
//! here, checking the original granted patterns before every request.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pitwall_core::extensions::downloads::{self, Fetcher};

pub struct Https { pub cancelled: Arc<AtomicBool>, pub task_cancelled: Option<Arc<AtomicBool>> }

impl Fetcher for Https {
    fn still_allowed(&self) -> bool { !self.cancelled.load(Ordering::Acquire) && self.task_cancelled.as_ref().is_none_or(|c| !c.load(Ordering::Acquire)) }

    fn get(&self, url: &str, allowed: &[String], limit: u64) -> Result<Vec<u8>, String> {
        let agent = ureq::AgentBuilder::new().try_proxy_from_env(false).timeout_connect(Duration::from_secs(15)).timeout(Duration::from_secs(180)).redirects(0).https_only(true).user_agent(concat!("pitwall/", env!("CARGO_PKG_VERSION"))).build();
        let mut address = url.to_string();
        for _ in 0..=5 {
            if !self.still_allowed() { return Err("The download was cancelled.".into()); }
            if !downloads::permits(allowed, &address) { return Err("A download redirect is outside its granted HTTPS patterns.".into()); }
            let response = match agent.get(&address).call() {
                Ok(r) => r,
                Err(ureq::Error::Status(_, r)) => r,
                Err(_) => return Err("Couldn't fetch the download (offline, unreachable, or too slow).".into()),
            };
            if [301, 302, 303, 307, 308].contains(&response.status()) {
                let location = response.header("Location").ok_or("The download redirect has no address.")?;
                address = redirect(&address, location, allowed)?;
                continue;
            }
            if !(200..300).contains(&response.status()) { return Err(format!("The download server answered {}.", response.status())); }
            if response.header("Content-Length").and_then(|s| s.parse::<u64>().ok()).is_some_and(|n| n > limit) { return Err("The download is larger than 50 MiB.".into()); }
            let mut reader = response.into_reader();
            let mut bytes = Vec::new();
            let mut buffer = [0u8; 8192];
            loop {
                if !self.still_allowed() { return Err("The download was cancelled.".into()); }
                let n = reader.read(&mut buffer).map_err(|_| "The download stopped before it was complete.")?;
                if n == 0 { return Ok(bytes); }
                if bytes.len() as u64 + n as u64 > limit { return Err("The download is larger than 50 MiB.".into()); }
                bytes.extend_from_slice(&buffer[..n]);
            }
        }
        Err("The download redirected too many times.".into())
    }
}

/// Resolve and authorize before the next network request, including a
/// relative redirect that escapes a granted path on the same host.
fn redirect(current: &str, location: &str, allowed: &[String]) -> Result<String, String> {
    let next = url::Url::parse(current).and_then(|u| u.join(location)).map_err(|_| "The download redirect has an invalid address.")?.to_string();
    if downloads::permits(allowed, &next) { Ok(next) } else { Err("A download redirect is outside its granted HTTPS patterns.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_redirect_keeps_the_origin_and_path_patterns() {
        let allowed = vec!["https://files.example.com/releases/*".to_string()];
        assert_eq!(redirect("https://files.example.com/releases/one", "two", &allowed).unwrap(), "https://files.example.com/releases/two");
        for location in ["/private/key", "https://other.example.com/releases/one", "http://files.example.com/releases/one", "https://user:token@files.example.com/releases/one", "//other.example.com/releases/one"] {
            assert!(redirect("https://files.example.com/releases/one", location, &allowed).is_err(), "{location}");
        }
        let cancelled = Https { cancelled: Arc::new(AtomicBool::new(true)), task_cancelled: None };
        let stopped_task = Https { cancelled: Arc::new(AtomicBool::new(false)), task_cancelled: Some(Arc::new(AtomicBool::new(true))) };
        assert!(!stopped_task.still_allowed());
        assert!(cancelled.get("https://files.example.com/releases/one", &allowed, 1024).unwrap_err().contains("cancelled"));
    }
}
