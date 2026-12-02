//! `net` (wit/net.wit, permissions.md §5.1–5.2): requests a tile asks
//! Pitwall to make. The host checks each one at the boundary (the URL
//! parsed here, IDNA applied by `url`, the host compared with the grant
//! before any name lookup) and hands it to a [`Fetcher`] on a thread of
//! its own; the answer comes back to the tile's worker as a `fetched`
//! event. [`HttpFetcher`] is Pitwall's (ureq with rustls, no cookies,
//! proxy or credentials, redirects followed here and checked again); the
//! test harness puts in its own ([`TileHost::set_fetcher`]).
//!
//! [`TileHost::set_fetcher`]: crate::TileHost::set_fetcher

use std::io::Read;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use pitwall_core::extensions::net::{allows, HostPattern};

pub use crate::bindings::pitwall::tile::net::{FetchError, Fetched, Header, Request, Response};
use crate::limits::{FETCH_TIMEOUT, MAX_FETCH_TIMEOUT, MAX_REDIRECTS, MAX_REQUEST_BODY, MAX_RESPONSE_BODY};

/// The methods a request may use.
pub const METHODS: [&str; 6] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD"];

/// Headers Pitwall sets or never sends for a tile.
fn forbidden_header(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(n.as_str(), "host" | "content-length" | "connection" | "cookie" | "cookie2" | "transfer-encoding" | "te" | "upgrade" | "keep-alive" | "expect") || n.starts_with("proxy-")
}

/// Where a tile's requests may go: the hosts of its `net` grant, and its
/// own server's address (services.md §13.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    /// The `net` grant's hosts (empty without the grant).
    pub hosts: Vec<HostPattern>,
    /// The extension's own server: `127.0.0.1:8790`, over http.
    pub own_server: Option<std::net::SocketAddr>,
    /// Supervised programs, over HTTP and only while running.
    pub programs: Vec<std::net::SocketAddr>,
    /// Live authority to add supervised loopback addresses (no address
    /// is granted until its exact start request is approved).
    pub programs_allowed: bool,
    /// Public CAs from host-approved, owned supervised HTTPS processes only.
    pub local_https: Vec<pitwall_core::extensions::local_https::Authority>,
}

impl Reach {
    /// Whether this reach lost anything `old` allowed: a host pattern,
    /// or its own server's address.
    pub fn narrows(&self, old: &Reach) -> bool {
        !old.hosts.iter().all(|h| self.hosts.contains(h)) || (old.own_server.is_some() && old.own_server != self.own_server) || !old.programs.iter().all(|a| self.programs.contains(a)) || !old.local_https.iter().all(|a|self.local_https.contains(a) && a.is_active())
    }

    /// Whether `url` may be requested; else the host it names, for the
    /// refusal.
    pub fn check(&self, url: &url::Url) -> Result<(), String> {
        if self.local_https.iter().any(|a|a.matches_origin(url) && !a.is_active()){return Err("The supervised HTTPS process is no longer active.".into());}
        if self.local_https.iter().any(|a|a.permits(url)){return Ok(());}
        let host = match url.host() {
            Some(url::Host::Domain(d)) => d.to_string(),
            Some(url::Host::Ipv4(a)) => a.to_string(),
            Some(url::Host::Ipv6(a)) => a.to_string(),
            None => return Err(url.as_str().to_string()),
        };
        let port = url.port_or_known_default().unwrap_or(0);
        if allows(&self.hosts, url.scheme(), &host, port) {
            return Ok(());
        }
        for own in self.own_server.into_iter().chain(self.programs.iter().copied()) {
            // Its own address, or `localhost` for it; http only (a
            // service's `ready.listen` is on this computer only).
            let ip = own.ip();
            let same_host = ip.is_loopback() && (host == ip.to_string() || host == "localhost");
            if url.scheme() == "http" && same_host && port == own.port() {
                return Ok(());
            }
        }
        Err(match url.port() {
            Some(p) => format!("{host}:{p}"),
            None => host,
        })
    }
}

/// A request checked by the host, ready to send.
#[derive(Debug, Clone)]
pub struct Outgoing {
    pub method: String,
    pub url: url::Url,
    pub headers: Vec<Header>,
    pub body: Option<Vec<u8>>,
    pub timeout: Duration,
    /// Host-only references; debug output never contains their values.
    pub secret_headers: Option<SecretHeaders>,
}

/// Secret header references, resolved by the trusted fetcher for each send.
#[derive(Clone)]
pub struct SecretHeaders {
    pub(crate) extension: String,
    pub(crate) store: Arc<dyn crate::Secrets>,
    pub(crate) reach: Arc<RwLock<Reach>>,
    pub(crate) used: Arc<std::sync::Mutex<Vec<String>>>,
}

impl std::fmt::Debug for SecretHeaders {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretHeaders(<host-owned>)")
    }
}

/// An entire header value may name a declared secret. Other text stays
/// literal; references are never expanded in URLs or bodies.
pub fn secret_reference(value: &str) -> Option<(&str, bool)> {
    value.strip_prefix("secret(").and_then(|s| s.strip_suffix(')')).map(|k| (k, false))
        .or_else(|| value.strip_prefix("bearer(").and_then(|s| s.strip_suffix(')')).map(|k| (k, true)))
}

impl SecretHeaders {
    pub(crate) fn check_reach(&self, url: &url::Url) -> Result<(), FetchError> {
        let hosts = self.reach.read().unwrap_or_else(|e| e.into_inner()).hosts.clone();
        Reach { hosts, own_server: None, ..Default::default() }.check(url).map_err(FetchError::Denied)
    }
}

impl Outgoing {
    /// Headers ready for this exact destination. Called immediately
    /// before sending, including every redirect. Secrets require an
    /// explicit current `net` host grant, never the legacy service bypass.
    pub fn headers_for_send(&self) -> Result<Vec<Header>, FetchError> {
        let Some(secrets) = &self.secret_headers else { return Ok(self.headers.clone()) };
        secrets.check_reach(&self.url)?;
        // Never hold the grant lock during a keychain call: the UI must
        // be able to revoke while the secure store is taking its time.
        let headers = self.headers.iter().map(|h| {
            let value = if let Some((key, bearer)) = secret_reference(&h.value) {
                let value = secrets.store.secret_for_origin(&secrets.extension, key, self.url.as_str()).ok_or_else(|| FetchError::Invalid(format!("secret “{key}” is not set")))?;
                secrets.used.lock().unwrap_or_else(|e| e.into_inner()).push(value.clone());
                if value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
                    return Err(FetchError::Invalid(format!("secret “{key}” is not a valid header value")));
                }
                if bearer { format!("Bearer {value}") } else { value }
            } else { h.value.clone() };
            Ok(Header { name: h.name.clone(), value })
        }).collect::<Result<Vec<_>, _>>()?;
        // A grant could have changed while the secure store answered.
        secrets.check_reach(&self.url)?;
        Ok(headers)
    }
}

/// Check a tile's request against its reach and the limits.
pub(crate) fn check(req: Request, reach: &Reach) -> Result<Outgoing, FetchError> {
    let method = req.method.to_ascii_uppercase();
    if !METHODS.contains(&method.as_str()) {
        return Err(FetchError::Invalid(format!("method “{}” isn't one of {}", crate::host::cut(&req.method, 20), METHODS.join(", "))));
    }
    let url = url::Url::parse(&req.url).map_err(|e| FetchError::Invalid(format!("“{}” isn't an address: {e}", crate::host::cut(&req.url, 200))))?;
    if !matches!(url.scheme(), "https" | "http") {
        return Err(FetchError::Invalid(format!("“{}” must start with https:// (http:// only to this computer)", crate::host::cut(&req.url, 200))));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(FetchError::Invalid("an address can't carry a user name or password: send them in a header".into()));
    }
    reach.check(&url).map_err(FetchError::Denied)?;
    for h in &req.headers {
        if forbidden_header(&h.name) {
            return Err(FetchError::Invalid(format!("header “{}” is set by Pitwall", crate::host::cut(&h.name, 60))));
        }
        let ok = !h.name.is_empty() && h.name.bytes().all(|b| b.is_ascii_graphic() && b != b':') && !h.value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0);
        if !ok {
            return Err(FetchError::Invalid(format!("header “{}” isn't valid", crate::host::cut(&h.name, 60))));
        }
    }
    if req.body.as_ref().is_some_and(|b| b.len() > MAX_REQUEST_BODY) {
        return Err(FetchError::TooLarge);
    }
    let timeout = req.timeout_ms.map_or(FETCH_TIMEOUT, |ms| Duration::from_millis(u64::from(ms)).clamp(Duration::from_millis(1), MAX_FETCH_TIMEOUT));
    Ok(Outgoing { method, url, headers: req.headers, body: req.body, timeout, secret_headers: None })
}

/// Called with a request's answer, on any thread.
pub type Done = Box<dyn FnOnce(Result<Response, FetchError>) + Send>;

/// Makes the requests tiles ask for. Called on the tile's worker: start
/// the request and return at once, then call `done` (from any thread)
/// with the answer. `reach` checks each redirect's address. Before every
/// send, including redirects, call [`Outgoing::headers_for_send`] to
/// resolve host-owned secret references against the current grant.
pub trait Fetcher: Send + Sync {
    fn fetch(&self, request: Outgoing, reach: Reach, done: Done);
}

/// Pitwall's own: ureq with rustls and Mozilla's roots, one thread per
/// request; no cookies, proxy or credentials; redirects (at most
/// [`MAX_REDIRECTS`]) followed only to addresses `reach` allows.
pub struct HttpFetcher;

impl Fetcher for HttpFetcher {
    fn fetch(&self, request: Outgoing, reach: Reach, done: Done) {
        // Kept outside the thread's closure, so a thread that can't start
        // still answers.
        let slot = Arc::new(std::sync::Mutex::new(Some(done)));
        let theirs = slot.clone();
        let spawned = std::thread::Builder::new().name("tile-net".into()).spawn(move || {
            let answer = send(request, &reach);
            if let Some(done) = theirs.lock().ok().and_then(|mut d| d.take()) {
                done(answer);
            }
        });
        if let Err(e) = spawned {
            if let Some(done) = slot.lock().ok().and_then(|mut d| d.take()) {
                done(Err(FetchError::Failed(format!("Pitwall couldn't start the request: {e}"))));
            }
        }
    }
}

fn send(req: Outgoing, reach: &Reach) -> Result<Response, FetchError> {
    let secrets = req.secret_headers.clone();
    send_inner(req, reach).map_err(|error| {
        let redact = |mut text: String| {
            if let Some(secrets) = &secrets {
                for value in secrets.used.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|v| !v.is_empty()) {
                    text = text.replace(value, "[redacted]");
                }
            }
            text
        };
        match error {
            FetchError::Failed(s) => FetchError::Failed(redact(s)),
            FetchError::Invalid(s) => FetchError::Invalid(redact(s)),
            FetchError::Denied(s) => FetchError::Denied(redact(s)),
            other => other,
        }
    })
}

fn send_inner(mut req: Outgoing, reach: &Reach) -> Result<Response, FetchError> {
    for _ in 0..=MAX_REDIRECTS {
        reach.check(&req.url).map_err(FetchError::Denied)?;
        // Rebuild for each hop: a local CA must never follow a redirect to a
        // different host/port. Normal chain, validity and hostname checks stay on.
        let mut builder=ureq::AgentBuilder::new().timeout(req.timeout).redirects(0).user_agent(concat!("pitwall-tile/",env!("CARGO_PKG_VERSION")));
        if let Some(ca)=reach.local_https.iter().find_map(|a|a.certificate_for(&req.url)){
            let mut roots=rustls::RootCertStore::empty();roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            roots.add(rustls::pki_types::CertificateDer::from(ca.to_vec())).map_err(|_|FetchError::Failed("The local HTTPS authority certificate is invalid.".into()))?;
            let config=rustls::ClientConfig::builder().with_root_certificates(roots).with_no_client_auth();
            builder=builder.tls_config(Arc::new(config));
        }
        let agent=builder.build();
        let mut r = agent.request_url(&req.method, &req.url);
        for h in req.headers_for_send()? {
            r = r.set(&h.name, &h.value);
        }
        let resp = match &req.body {
            Some(b) => r.send_bytes(b),
            None => r.call(),
        };
        let resp = match resp {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(ureq::Error::Transport(t)) => {
                return Err(match t.kind() {
                    ureq::ErrorKind::Io if t.to_string().contains("timed out") => FetchError::TimedOut,
                    _ => FetchError::Failed(crate::host::cut(&t.to_string(), 300)),
                })
            }
        };
        if (300..400).contains(&resp.status()) && resp.status() != 304 {
            if let Some(loc) = resp.header("Location") {
                let next = req.url.join(loc).map_err(|e| FetchError::Failed(format!("a redirect to an address that isn't one: {e}")))?;
                if !matches!(next.scheme(), "https" | "http") {
                    return Err(FetchError::Denied(next.as_str().chars().take(200).collect()));
                }
                reach.check(&next).map_err(FetchError::Denied)?;
                // 303, and 301/302 after a POST, go on as GET.
                if resp.status() == 303 || (matches!(resp.status(), 301 | 302) && req.method == "POST") {
                    req.method = "GET".into();
                    req.body = None;
                }
                req.url = next;
                continue;
            }
        }
        return read(resp);
    }
    Err(FetchError::Failed(format!("more than {MAX_REDIRECTS} redirects")))
}

fn read(resp: ureq::Response) -> Result<Response, FetchError> {
    let status = resp.status();
    let url = resp.get_url().to_string();
    let headers: Vec<Header> = resp
        .headers_names()
        .into_iter()
        .filter(|n| !n.eq_ignore_ascii_case("set-cookie"))
        .flat_map(|n| resp.all(&n).into_iter().map(|v| Header { name: n.clone(), value: v.to_string() }).collect::<Vec<_>>())
        .collect();
    if resp.header("Content-Length").and_then(|l| l.trim().parse::<usize>().ok()).is_some_and(|l| l > MAX_RESPONSE_BODY) {
        return Err(FetchError::TooLarge);
    }
    let mut body = Vec::new();
    resp.into_reader().take(MAX_RESPONSE_BODY as u64 + 1).read_to_end(&mut body).map_err(|e| if e.kind() == std::io::ErrorKind::TimedOut { FetchError::TimedOut } else { FetchError::Failed(crate::host::cut(&e.to_string(), 300)) })?;
    if body.len() > MAX_RESPONSE_BODY {
        return Err(FetchError::TooLarge);
    }
    Ok(Response { status, headers, body, url })
}

/// A fetcher that answers from a table, for tests: each URL (exact,
/// query included) with a status and body; anything else is a 404. Every
/// request it got is kept, with its method and body.
#[derive(Default)]
pub struct FakeFetcher {
    answers: std::sync::Mutex<Vec<(String, Result<Response, FetchError>)>>,
    seen: std::sync::Mutex<Vec<Outgoing>>,
    server: std::sync::Mutex<Option<Serve>>,
}

/// A fake server for [`FakeFetcher::serve`]: called with each request no
/// fixed answer matches; it answers with `done`, now or later (a long
/// poll held until the fake has news), from any thread.
pub type Serve = Arc<dyn Fn(Outgoing, Done) + Send + Sync>;

impl FakeFetcher {
    pub fn new() -> Arc<FakeFetcher> {
        Arc::new(FakeFetcher::default())
    }

    /// Answer `url` with `status` and `body` (the newest answer for a URL
    /// wins).
    pub fn respond(&self, url: &str, status: u16, body: impl Into<Vec<u8>>) {
        let r = Response { status, headers: vec![], body: body.into(), url: url.to_string() };
        self.answer(url, Ok(r));
    }

    /// Answer `url` with an error (offline, timed out…).
    pub fn fail(&self, url: &str, error: FetchError) {
        self.answer(url, Err(error));
    }

    fn answer(&self, url: &str, a: Result<Response, FetchError>) {
        if let Ok(mut list) = self.answers.lock() {
            list.retain(|(u, _)| u != url);
            list.push((url.to_string(), a));
        }
    }

    /// The requests it got, oldest first.
    pub fn requests(&self) -> Vec<Outgoing> {
        self.seen.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Answer the requests no fixed answer matches with `server` (a fake
    /// of the service the tile talks to) instead of a 404.
    pub fn serve(&self, server: Serve) {
        if let Ok(mut s) = self.server.lock() {
            *s = Some(server);
        }
    }
}

impl Fetcher for FakeFetcher {
    fn fetch(&self, mut request: Outgoing, _reach: Reach, done: Done) {
        request.headers = match request.headers_for_send() { Ok(h) => h, Err(e) => return done(Err(e)) };
        let url = request.url.to_string();
        if let Ok(mut s) = self.seen.lock() {
            s.push(request.clone());
        }
        let a = self.answers.lock().ok().and_then(|l| l.iter().find(|(u, _)| url::Url::parse(u).is_ok_and(|p| p.as_str() == url)).map(|(_, a)| a.clone()));
        if let Some(a) = a {
            return done(a);
        }
        // Cloned out, so the fake may take its time without the lock.
        let server = self.server.lock().ok().and_then(|s| s.clone());
        match server {
            Some(serve) => serve(request, done),
            None => done(Ok(Response { status: 404, headers: vec![], body: b"not found".to_vec(), url })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pitwall_core::extensions::net::parse_hosts;

    fn reach(hosts: &[&str]) -> Reach {
        Reach { hosts: parse_hosts(hosts).unwrap(), own_server: None, programs: vec![], programs_allowed: false, local_https:vec![] }
    }

    fn req(url: &str) -> Request {
        Request { method: "GET".into(), url: url.into(), headers: vec![], body: None, timeout_ms: None }
    }

    /// A revoke ends the requests on their way only when the reach lost
    /// something (a redirect may go anywhere the old one allowed).
    #[test]
    fn a_smaller_reach_narrows() {
        let none = Reach::default;
        let both = reach(&["api.github.com", "*.example.com"]);
        assert!(none().narrows(&both), "net taken back");
        assert!(reach(&["api.github.com"]).narrows(&both), "a host gone");
        assert!(!both.narrows(&reach(&["api.github.com"])), "a host added");
        assert!(!both.narrows(&both), "the same");
        let own = Reach { own_server: Some("127.0.0.1:8790".parse().unwrap()), ..none() };
        assert!(none().narrows(&own), "its server's address gone");
        assert!(Reach { own_server: Some("127.0.0.1:8791".parse().unwrap()), ..none() }.narrows(&own), "moved");
        assert!(!own.narrows(&none()));
    }

    #[test]
    fn requests_are_checked_at_the_boundary() {
        let r = reach(&["api.github.com", "*.example.com", "localhost:8790"]);
        assert!(check(req("https://api.github.com/repos"), &r).is_ok());
        assert!(check(req("https://API.GitHub.com./x"), &r).is_err(), "a trailing dot is another name");
        assert!(check(req("https://API.GitHub.com/x"), &r).is_ok(), "parsed to lower case");
        assert!(matches!(check(req("https://evil.com/"), &r), Err(FetchError::Denied(h)) if h == "evil.com"));
        assert!(matches!(check(req("http://api.github.com/"), &r), Err(FetchError::Denied(_))), "plain http only to this computer");
        assert!(check(req("http://localhost:8790/api"), &r).is_ok());
        assert!(matches!(check(req("http://127.0.0.1:8790/api"), &r), Err(FetchError::Denied(_))), "listed as localhost, not the address");
        assert!(matches!(check(req("https://user:pw@api.github.com/"), &r), Err(FetchError::Invalid(_))));
        assert!(matches!(check(req("ftp://api.github.com/"), &r), Err(FetchError::Invalid(_))));
        assert!(matches!(check(req("not a url"), &r), Err(FetchError::Invalid(_))));
        // IDNA: a name in another script is compared in its xn-- form.
        let idn = reach(&["xn--bcher-kva.example"]);
        assert!(check(req("https://bücher.example/"), &idn).is_ok());
        assert!(check(req("https://xn--bcher-kva.example/"), &idn).is_ok());
        let mut h = req("https://api.github.com/");
        h.headers = vec![Header { name: "Cookie".into(), value: "x".into() }];
        assert!(matches!(check(h, &r), Err(FetchError::Invalid(_))));
        let mut m = req("https://api.github.com/");
        m.method = "CONNECT".into();
        assert!(matches!(check(m, &r), Err(FetchError::Invalid(_))));
        let mut big = req("https://api.github.com/");
        big.body = Some(vec![0; MAX_REQUEST_BODY + 1]);
        assert!(matches!(check(big, &r), Err(FetchError::TooLarge)));
        assert!(check(req("https://api.github.com/"), &Reach::default()).is_err(), "nothing granted");
    }

    #[test]
    fn its_own_server_only() {
        let r = Reach { hosts: vec![], own_server: Some("127.0.0.1:8790".parse().unwrap()), programs: vec![], programs_allowed: false, local_https:vec![] };
        assert!(check(req("http://127.0.0.1:8790/api/items"), &r).is_ok());
        assert!(check(req("http://localhost:8790/api/items"), &r).is_ok());
        assert!(check(req("http://127.0.0.1:8791/"), &r).is_err());
        assert!(check(req("https://127.0.0.1:8790/"), &r).is_err(), "it serves http");
        assert!(check(req("http://127.0.0.2:8790/"), &r).is_err());
    }
}

#[cfg(test)]
mod secret_tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Store(AtomicUsize);
    impl crate::Secrets for Store {
        fn secret(&self, _: &str, key: &str) -> Option<String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            (key == "token").then(|| "opaque-fixture-key".to_string())
        }
    }

    fn outgoing(url: &str, hosts: &[String]) -> (Outgoing, Arc<RwLock<Reach>>, Arc<Store>) {
        let hosts = pitwall_core::extensions::net::parse_hosts(&hosts.iter().map(String::as_str).collect::<Vec<_>>()).unwrap();
        let reach = Reach { hosts, own_server: None, ..Default::default() };
        let live = Arc::new(RwLock::new(reach.clone()));
        let store = Arc::new(Store(AtomicUsize::new(0)));
        let request = Request { method: "GET".into(), url: url.into(), headers: vec![Header { name: "Authorization".into(), value: "bearer(token)".into() }], body: None, timeout_ms: Some(2000) };
        let mut out = check(request, &reach).unwrap();
        out.secret_headers = Some(SecretHeaders { extension: "hello".into(), store: store.clone(), reach: live.clone(), used: Default::default() });
        (out, live, store)
    }

    #[test]
    fn secret_headers_require_a_current_explicit_host_grant() {
        let (mut req, live, store) = outgoing("https://api.example.com/", &["api.example.com".into()]);
        assert_eq!(req.headers[0].value, "bearer(token)", "kept as a reference");
        assert!(!format!("{req:?}").contains("opaque-fixture-key"));
        assert_eq!(req.headers_for_send().unwrap()[0].value, "Bearer opaque-fixture-key");
        let before = store.0.load(Ordering::SeqCst);
        *live.write().unwrap() = Reach::default();
        assert!(matches!(req.headers_for_send(), Err(FetchError::Denied(_))));
        assert_eq!(store.0.load(Ordering::SeqCst), before, "no secret read before grant check");
        req.headers[0].value = "secret(token)".into();
        live.write().unwrap().hosts = pitwall_core::extensions::net::parse_hosts(&["api.example.com"]).unwrap();
        assert_eq!(req.headers_for_send().unwrap()[0].value, "opaque-fixture-key");
        req.headers[0].value = "secret(missing)".into();
        assert!(matches!(req.headers_for_send(), Err(FetchError::Invalid(_))));
    }

    #[test]
    fn a_redirect_after_revocation_sends_no_secret_or_request() {
        let first = TcpListener::bind("127.0.0.1:0").unwrap();
        let second = TcpListener::bind("127.0.0.1:0").unwrap();
        second.set_nonblocking(true).unwrap();
        let a = first.local_addr().unwrap();
        let b = second.local_addr().unwrap();
        let (req, live, _) = outgoing(&format!("http://{a}/"), &[a.to_string(), b.to_string()]);
        let snapshot = live.read().unwrap().clone();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = first.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut seen = String::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" || line.is_empty() { break; }
                seen.push_str(&line);
            }
            assert!(seen.contains("Bearer opaque-fixture-key"));
            *live.write().unwrap() = Reach::default();
            write!(stream, "HTTP/1.1 302 Found\r\nLocation: http://{b}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        });
        assert!(matches!(send(req, &snapshot), Err(FetchError::Denied(_))));
        server.join().unwrap();
        assert!(second.accept().is_err(), "no connection to the redirected host");
    }
    #[test]
    fn revocation_during_a_keychain_read_never_blocks_the_ui_or_sends() {
        let (entered_tx, entered_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        struct SlowStore {
            entered: std::sync::mpsc::Sender<()>,
            release: std::sync::Mutex<std::sync::mpsc::Receiver<()>>,
        }
        impl crate::Secrets for SlowStore {
            fn secret(&self, _: &str, _: &str) -> Option<String> {
                self.entered.send(()).unwrap();
                self.release.lock().unwrap().recv_timeout(Duration::from_secs(2)).unwrap();
                Some("opaque-fixture-key".into())
            }
        }
        let (mut req, live, _) = outgoing("https://api.example.com/", &["api.example.com".into()]);
        req.secret_headers.as_mut().unwrap().store = Arc::new(SlowStore { entered: entered_tx, release: std::sync::Mutex::new(release_rx) });
        let sending = std::thread::spawn(move || req.headers_for_send());
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        let changed = live.try_write().map(|mut g| *g = Reach::default()).is_ok();
        release_tx.send(()).unwrap();
        let result = sending.join().unwrap();
        assert!(changed, "the UI must not wait for the secure store");
        assert!(matches!(result, Err(FetchError::Denied(_))), "recheck after the secret read");
    }

}

#[cfg(test)]
mod local_https_tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use rustls::pki_types::{CertificateDer,PrivateKeyDer,PrivatePkcs8KeyDer};
    use pitwall_core::extensions::local_https::Authority;

    fn certificates(host:&str,expired:bool)->(Vec<u8>,Vec<u8>,Vec<u8>){
        use rcgen::{CertificateParams,KeyPair,IsCa,BasicConstraints,Issuer,KeyUsagePurpose};
        let mut ca=CertificateParams::default();ca.is_ca=IsCa::Ca(BasicConstraints::Constrained(0));ca.key_usages=vec![KeyUsagePurpose::KeyCertSign];
        let ca_key=KeyPair::generate().unwrap();let root=ca.self_signed(&ca_key).unwrap();let issuer=Issuer::from_params(&ca,&ca_key);
        let key=KeyPair::generate().unwrap();let mut leaf=CertificateParams::new(vec![host.into()]).unwrap();
        if expired{leaf.not_before=rcgen::date_time_ymd(2019,1,1);leaf.not_after=rcgen::date_time_ymd(2020,1,1);}
        let cert=leaf.signed_by(&key,&issuer).unwrap();(root.der().to_vec(),cert.der().to_vec(),key.serialize_der())
    }
    fn request(url:&str,reach:&Reach)->Outgoing{check(Request{method:"GET".into(),url:url.into(),headers:vec![],body:None,timeout_ms:Some(3000)},reach).unwrap()}
    fn server(cert:Vec<u8>,key:Vec<u8>,response:&'static [u8],before_response:impl FnOnce()+Send+'static)->(u16,std::thread::JoinHandle<()>) {
        let listener=TcpListener::bind("127.0.0.1:0").unwrap();let port=listener.local_addr().unwrap().port();
        let config=rustls::ServerConfig::builder().with_no_client_auth().with_single_cert(vec![CertificateDer::from(cert)],PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key))).unwrap();
        let join=std::thread::spawn(move||{
            let (tcp,_)=listener.accept().unwrap();let _=tcp.set_read_timeout(Some(Duration::from_secs(3)));let _=tcp.set_write_timeout(Some(Duration::from_secs(3)));
            let connection=rustls::ServerConnection::new(Arc::new(config)).unwrap();let mut stream=rustls::StreamOwned::new(connection,tcp);
            let mut bytes=[0;4096];match stream.read(&mut bytes){Ok(n)if n>0=>{before_response();let _=stream.write_all(response);let _=stream.flush();},_=>{}}
        });(port,join)
    }
    #[test]fn local_ca_works_only_for_its_active_exact_origin(){
        let (ca,cert,key)=certificates("localhost",false);let (port,join)=server(cert,key,b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",||{});
        let a=Authority::new(format!("https://localhost:{port}"),ca).unwrap();a.set_running(true);let reach=Reach{local_https:vec![a],..Default::default()};
        let result=send(request(&format!("https://localhost:{port}/health"),&reach),&reach).unwrap();assert_eq!(result.status,200);assert_eq!(result.body,b"ok");join.join().unwrap();
        assert!(reach.local_https[0].certificate_for(&url::Url::parse("https://example.com/").unwrap()).is_none());
    }
    #[test]fn hostname_expiry_and_unknown_chain_are_still_verified(){
        for (host,expired,wrong_ca) in [("other.invalid",false,false),("localhost",true,false),("localhost",false,true)]{
            let (mut ca,cert,key)=certificates(host,expired);if wrong_ca{ca=certificates("localhost",false).0;}
            let (port,join)=server(cert,key,b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n",||{});
            let a=Authority::new(format!("https://localhost:{port}"),ca).unwrap();a.set_running(true);let reach=Reach{local_https:vec![a],..Default::default()};
            assert!(matches!(send(request(&format!("https://localhost:{port}/"),&reach),&reach),Err(FetchError::Failed(_))),"host={host}, expired={expired}, wrong_ca={wrong_ca}");join.join().unwrap();
        }
    }
    #[test]fn redirects_cannot_widen_origin_and_revocation_denies_prepared_requests(){
        let (ca,cert,key)=certificates("localhost",false);
        // This response redirects to a different port, which must have no local CA.
        let (server_port,join)=server(cert,key,b"HTTP/1.1 302 Found\r\nLocation: https://localhost:8444/next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",||{});
        let a=Authority::new(format!("https://localhost:{server_port}"),ca).unwrap();a.set_running(true);let reach=Reach{local_https:vec![a.clone()],..Default::default()};
        assert!(matches!(send(request(&format!("https://localhost:{server_port}/"),&reach),&reach),Err(FetchError::Denied(_))));join.join().unwrap();
        let prepared=request(&format!("https://localhost:{server_port}/"),&reach);a.set_running(false);assert!(matches!(send(prepared,&reach),Err(FetchError::Denied(_))));
    }
    #[test]fn revocation_during_first_response_denies_the_next_same_origin_hop(){
        let (ca,cert,key)=certificates("localhost",false);let slot=Arc::new(std::sync::Mutex::new(None::<Authority>));let revoke=slot.clone();
        let (port,join)=server(cert,key,b"HTTP/1.1 302 Found\r\nLocation: /next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",move||revoke.lock().unwrap().as_ref().unwrap().set_running(false));
        let authority=Authority::new(format!("https://localhost:{port}"),ca).unwrap();authority.set_running(true);*slot.lock().unwrap()=Some(authority.clone());
        let reach=Reach{local_https:vec![authority],..Default::default()};assert!(matches!(send(request(&format!("https://localhost:{port}/"),&reach),&reach),Err(FetchError::Denied(_))));join.join().unwrap();
    }

}
