//! The host side of the minimum's services (platform-services.md §14.2):
//! `net`, `sql`, `notify`, `show`, `toolbar` and `service`. Each runs on
//! the tile's worker, inside the guest's call, and checks its grant
//! first: an interface whose permission isn't granted answers `denied`
//! (permissions.md §5.2), with a line in the tile's Log once per call
//! site's kind. What the app must do is queued as a [`UiRequest`].

use std::path::Path;
use std::time::Instant;

use crate::bindings::pitwall::tile::{net, notify, service, show, sql, toolbar};
use crate::host::{cut, HostState, Pending};
use crate::limits::{MAX_FETCHES, MAX_NOTIFY_BODY, MAX_NOTIFY_TITLE, MAX_TOOLBAR_TOOLTIP, NOTIFY_PER_MINUTE, NOTIFY_SAME_WITHIN, TOOLBAR_SHOWN_EVERY};
use crate::net::{FetchError, Fetched};
use crate::ui::{HostError, ServiceInfo, ServiceState};
use crate::worker::Msg;
use crate::{LogLevel, ToolbarRequest, UiRequest, NET_PERMISSION, NOTIFY_PERMISSION, SHOW_PERMISSION};

/// The state `service.info` gives before the app has said: none declared,
/// or not known yet (off).
pub(crate) fn no_service(declared: bool) -> ServiceInfo {
    ServiceInfo { state: if declared { ServiceState::Off } else { ServiceState::None }, address: None, version: None, why: None }
}

impl HostState {
    fn ui(&mut self, r: UiRequest) {
        self.pending.push(Pending::Ui(r));
    }

    /// Refused for want of `permission`, said in the Log.
    fn denied(&mut self, what: &str, permission: &str) {
        if let Some(kind) = self.gated {
            self.host_log(LogLevel::Info, format!("{what} was refused: an agent's {kind} call runs without the tile's acting permissions (agent-tools.md §11.2); only an act call has them"));
            return;
        }
        self.host_log(LogLevel::Info, format!("{what} was refused: it isn't granted “{permission}”"));
    }
}

impl net::Host for HostState {
    fn fetch(&mut self, request: net::Request) -> Result<u32, FetchError> {
        if !self.count_call() {
            return Err(FetchError::TooLarge);
        }
        let reach = self.grants.reach();
        if reach.hosts.is_empty() && reach.own_server.is_none() && reach.programs.is_empty() {
            self.denied("a request", NET_PERMISSION);
            return Err(FetchError::Denied("not granted “net”".into()));
        }
        if self.fetches.len() >= MAX_FETCHES {
            return Err(FetchError::TooLarge);
        }
        let mut out = match crate::net::check(request, &reach) {
            Ok(o) => o,
            Err(e) => {
                if let FetchError::Denied(host) = &e {
                    self.host_log(LogLevel::Info, format!("a request to {host} was refused: it isn't one of the hosts it may reach"));
                }
                return Err(e);
            }
        };
        let mut references = false;
        for h in &out.headers {
            if let Some((key, _)) = crate::net::secret_reference(&h.value) {
                if !self.setting_defs.iter().any(|d| d.key == key && d.kind == pitwall_core::extensions::SettingKind::Secret) {
                    return Err(FetchError::Invalid("a header reference must name a declared secret setting".into()));
                }
                references = true;
            }
        }
        if references {
            out.secret_headers = Some(crate::net::SecretHeaders { extension: self.extension.clone(), store: self.secrets.clone(), reach: self.secret_reach.clone(), used: Default::default() });
            // Check the explicit grant now, without a potentially slow
            // keychain read on the component's worker. Resolution occurs
            // on the fetcher's thread immediately before sending.
            out.secret_headers.as_ref().unwrap().check_reach(&out.url)?;
        }
        let id = self.next_fetch;
        self.next_fetch = self.next_fetch.wrapping_add(1).max(1);
        // The host as a refusal names it, should its reach be taken back.
        self.fetches.insert(id, out.url.host_str().unwrap_or_default().to_string());
        let done = self.done.clone();
        self.fetcher.fetch(
            out,
            reach,
            Box::new(move |outcome| {
                let _ = done.send(Msg::Fetched(Fetched { id, outcome }));
            }),
        );
        Ok(id)
    }

    fn cancel(&mut self, id: u32) {
        self.fetches.remove(&id);
    }
}

impl sql::Host for HostState {
    fn execute(&mut self, statement: String, params: Vec<sql::Value>) -> Result<u64, HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        let (deadline, stop) = (self.deadline, self.stop.clone());
        self.db.execute(&statement, &params, deadline, stop)
    }

    fn query(&mut self, statement: String, params: Vec<sql::Value>) -> Result<sql::Rows, HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        let (deadline, stop) = (self.deadline, self.stop.clone());
        self.db.query(&statement, &params, deadline, stop)
    }

    fn migrate(&mut self, steps: Vec<String>) -> Result<u32, HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        let (deadline, stop) = (self.deadline, self.stop.clone());
        self.db.migrate(&steps, deadline, stop)
    }

    fn begin(&mut self) -> Result<(), HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        self.db.begin()
    }

    fn commit(&mut self) -> Result<(), HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        self.db.commit()
    }

    fn rollback(&mut self) -> Result<(), HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        self.db.rollback()
    }

    fn usage(&mut self) -> u64 {
        self.db.usage()
    }

    fn quota(&mut self) -> u64 {
        self.db.quota()
    }
}

impl notify::Host for HostState {
    fn send(&mut self, title: String, body: String) -> Result<(), HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        if !self.grants.has(NOTIFY_PERMISSION) {
            self.denied("a notification", NOTIFY_PERMISSION);
            return Err(HostError::Denied);
        }
        let (title, body) = (cut(title.trim(), MAX_NOTIFY_TITLE), cut(body.trim(), MAX_NOTIFY_BODY));
        if title.is_empty() {
            return Err(HostError::Invalid("a notification needs a title".into()));
        }
        let now = self.clock.now();
        let said = format!("{title}\n{body}");
        self.notified.retain(|(at, _)| now.duration_since(*at) < NOTIFY_SAME_WITHIN);
        if self.notified.iter().any(|(_, s)| *s == said) {
            return Ok(());
        }
        let in_minute = self.notified.iter().filter(|(at, _)| now.duration_since(*at).as_secs() < 60).count();
        if in_minute >= NOTIFY_PER_MINUTE {
            self.host_log(LogLevel::Warn, format!("a notification was dropped: at most {NOTIFY_PER_MINUTE} a minute (“{}”)", cut(&title, 80)));
            return Err(HostError::Busy);
        }
        self.notified.push_back((now, said));
        self.ui(UiRequest::Notify { title, body });
        Ok(())
    }
}

fn browser_url(url: &str) -> Result<url::Url, HostError> {
    // Don't echo a rejected URL: it may carry a sign-in credential.
    let bad = || HostError::Invalid("A browser link must be HTTPS, or HTTP to this computer, without credentials, whitespace or control characters (at most 4096 bytes).".into());
    if url.len() > 4096 || url.chars().any(|c| c.is_control() || c.is_whitespace()) || url.contains('\\') { return Err(bad()); }
    let parsed = url::Url::parse(url).map_err(|_| bad())?;
    let local = parsed.host_str().is_some_and(|h| pitwall_core::extensions::net::is_loopback(h.trim_start_matches('[').trim_end_matches(']')));
    if !(parsed.scheme() == "https" && parsed.host_str().is_some() || parsed.scheme() == "http" && local)
        || !parsed.username().is_empty() || parsed.password().is_some()
        || url.split_once("://").is_some_and(|(_, r)| r.split(['/', '?', '#']).next().is_some_and(|a| a.contains('@')))
    { return Err(bad()); }
    Ok(parsed)
}

impl show::Host for HostState {
    fn browser(&mut self, url: String) -> Result<(), HostError> {
        if !self.count_call() { return Err(HostError::Busy); }
        if !self.grants.has(pitwall_core::extensions::permissions::SHOW_BROWSER) {
            self.denied("opening the browser", pitwall_core::extensions::permissions::SHOW_BROWSER);
            return Err(HostError::Denied);
        }
        let parsed = browser_url(&url)?;
        self.ui(UiRequest::Activity { method: "show.browser".into(), detail: "Opened a link in the browser".into(), refused: None });
        self.ui(UiRequest::OpenBrowser { url: crate::BrowserUrl::new(parsed.to_string()) });
        Ok(())
    }

    fn file(&mut self, path: String, line: Option<u32>) -> Result<(), HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        if !self.grants.has(SHOW_PERMISSION) {
            self.denied("opening a file", SHOW_PERMISSION);
            return Err(HostError::Denied);
        }
        if path.len() > 4096 || path.contains('\0') || !Path::new(&path).is_absolute() {
            return Err(HostError::Invalid(format!("“{}” must be a whole path, from the root", cut(&path, 200))));
        }
        self.ui(UiRequest::OpenFile { path, line: line.filter(|l| *l > 0) });
        Ok(())
    }

    fn web(&mut self, url: String) -> Result<(), HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        if !self.grants.has(SHOW_PERMISSION) {
            self.denied("opening a page", SHOW_PERMISSION);
            return Err(HostError::Denied);
        }
        let bad = || HostError::Invalid(format!("“{}” must be an https:// address (http:// only to this computer)", cut(&url, 200)));
        let parsed = url::Url::parse(&url).map_err(|_| bad())?;
        let local = parsed.host_str().is_some_and(|h| pitwall_core::extensions::net::is_loopback(h.trim_start_matches('[').trim_end_matches(']')));
        let ok = match parsed.scheme() {
            "https" => parsed.host_str().is_some(),
            "http" => local,
            _ => false,
        };
        if !ok || !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(bad());
        }
        self.ui(UiRequest::OpenWeb { url: parsed.to_string() });
        Ok(())
    }

    fn view(&mut self, path: String, line: Option<u32>) -> Result<(), HostError> {
        if !self.count_call() {
            return Err(HostError::Busy);
        }
        if !self.grants.has(SHOW_PERMISSION) {
            self.denied("showing a file", SHOW_PERMISSION);
            return Err(HostError::Denied);
        }
        if path.len() > 4096 || path.contains('\0') || !Path::new(&path).is_absolute() {
            return Err(HostError::Invalid(format!("“{}” must be a whole path, from the root", cut(&path, 200))));
        }
        self.ui(UiRequest::ViewFile { path, line: line.filter(|l| *l > 0) });
        Ok(())
    }
}

impl HostState {
    /// Whether its manifest has a toolbar item (else the call is noted
    /// and ignored).
    fn has_toolbar(&mut self, what: &str) -> bool {
        if self.toolbar.is_some() {
            return true;
        }
        self.host_log(LogLevel::Warn, format!("toolbar.{what}: the manifest declares no toolbar item (\"contributes.toolbar\")"));
        false
    }
}

impl toolbar::Host for HostState {
    fn set_badge(&mut self, badge: toolbar::Badge, tone: toolbar::BadgeTone) {
        if self.count_call() && self.has_toolbar("set-badge") {
            self.ui(UiRequest::Toolbar(ToolbarRequest::Badge { project: None, badge, tone }));
        }
    }

    fn set_project_badge(&mut self, project: String, badge: toolbar::Badge, tone: toolbar::BadgeTone) {
        if !self.count_call() || !self.has_toolbar("set-project-badge") {
            return;
        }
        if !self.grants.has(pitwall_core::extensions::permissions::PROJECTS_READ) {
            self.denied("a project's badge", pitwall_core::extensions::permissions::PROJECTS_READ);
            return;
        }
        self.ui(UiRequest::Toolbar(ToolbarRequest::Badge { project: Some(cut(&project, 200)), badge, tone }));
    }

    fn set_tooltip(&mut self, text: String) {
        if self.count_call() && self.has_toolbar("set-tooltip") {
            let t = cut(text.trim(), MAX_TOOLBAR_TOOLTIP);
            if !t.is_empty() {
                self.ui(UiRequest::Toolbar(ToolbarRequest::Tooltip(t)));
            }
        }
    }

    fn set_shown(&mut self, shown: bool) {
        if !self.count_call() || !self.has_toolbar("set-shown") {
            return;
        }
        let now: Instant = self.clock.now();
        if self.shown_at.is_some_and(|at| now.duration_since(at) < TOOLBAR_SHOWN_EVERY) {
            self.host_log(LogLevel::Warn, format!("toolbar.set-shown was ignored: at most one change in {} s", TOOLBAR_SHOWN_EVERY.as_secs()));
            return;
        }
        self.shown_at = Some(now);
        self.ui(UiRequest::Toolbar(ToolbarRequest::Shown(shown)));
    }

    fn close_popover(&mut self) {
        if self.count_call() && self.has_toolbar("close-popover") {
            self.ui(UiRequest::Toolbar(ToolbarRequest::ClosePopover));
        }
    }
}

impl service::Host for HostState {
    fn info(&mut self) -> ServiceInfo {
        self.service.clone()
    }

    fn restart(&mut self) {
        if !self.count_call() {
            return;
        }
        if self.has_service {
            self.ui(UiRequest::RestartService);
        } else {
            self.host_log(LogLevel::Warn, "service.restart: the manifest declares no service".into());
        }
    }

    fn open_card(&mut self) {
        if self.count_call() {
            self.ui(UiRequest::OpenSettings);
        }
    }
}

#[cfg(test)]
mod browser_tests {
    use super::*;

    #[test]
    fn external_browser_addresses_are_safe_and_errors_keep_no_link() {
        for url in ["https://example.com/sign-in/token", "http://localhost:8080/sign-in/token", "http://127.0.0.1:8080/token", "http://[::1]:8080/token"] {
            assert!(browser_url(url).is_ok(), "{url}");
        }
        for url in ["javascript:private-token", "file:///private-token", "data:text/html,private-token", "http://example.com/private-token", "https://user:private-token@example.com/", "https://@example.com/private-token", "https://example.com/\nprivate-token", "https://example.com/ private-token"] {
            let error = browser_url(url).unwrap_err();
            assert!(!format!("{error:?}").contains("private-token"));
        }
        assert!(browser_url(&format!("https://example.com/{}", "x".repeat(4096))).is_err());
        assert!(!format!("{:?}", crate::BrowserUrl::new("https://example.com/private-token".into())).contains("private-token"));
    }
}
