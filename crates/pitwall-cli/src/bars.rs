//! Bar layout commands use the live UI; no edits to ui.json from the CLI.
use pitwall_client::{Client, Error};
use pitwall_proto::{bars::{BarPlace, BarsChange, BarsView}, caps, code, method, ErrorBody};
use crate::{args::{BarsCmd, BarsPlace}, Output};

fn place(p: BarsPlace) -> BarPlace {
    match p { BarsPlace::Top => BarPlace::Top, BarsPlace::Bottom => BarPlace::Bottom, BarsPlace::Hidden => BarPlace::Hidden }
}

pub fn run(c: &mut Client, command: &BarsCmd) -> Result<Output, Error> {
    if !c.has(caps::BARS) {
        return Err(Error::Server(ErrorBody::new(code::UNSUPPORTED, "Update and reopen Pitwall to arrange bars from the CLI. Nothing changed.")));
    }
    let change = match command {
        BarsCmd::List => None,
        BarsCmd::Set { item, place: to, before, after } => Some(BarsChange::Set { item:item.clone(), place:place(*to), before:before.clone(), after:after.clone() }),
        BarsCmd::AddUsage { item, place: to } => Some(BarsChange::AddUsage { item:item.clone(), place:place(*to) }),
        BarsCmd::RemoveUsage { item } => Some(BarsChange::RemoveUsage { item:item.clone() }),
        BarsCmd::Reset => Some(BarsChange::Reset {}),
    };
    let view: BarsView = match change {
        Some(change) => c.call_as(method::BARS_CHANGE, change)?,
        None => c.call_as(method::BARS_LIST, serde_json::json!({}))?,
    };
    let mut text = String::from("Bar items (IDs are used by set/remove-usage):\n");
    for item in &view.items {
        text.push_str(&format!("  {}\t{}\t{}\t{}\n", item.id, item.place.word(), item.position.map(|n| (n + 1).to_string()).unwrap_or_else(|| "—".into()), item.label));
    }
    text.push_str("\nAccount usage choices (IDs are used by add-usage):\n");
    for choice in &view.usage_choices {
        text.push_str(&format!("  {}\t{}{}\n", choice.id, choice.label, if choice.added {" (added)"} else {""}));
    }
    Ok(crate::out(&view, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use pitwall_core::testing::Harness;
    use pitwall_daemon::{Approvals, Config, ProcessIdentity, SettingsBackend};
    use pitwall_proto::bars::BarsRequest;
    struct Backend(Mutex<Vec<BarsRequest>>);
    impl SettingsBackend for Backend {
        fn get(&self, _: &'static pitwall_proto::settings::Setting) -> Result<serde_json::Value, String> { unreachable!() }
        fn set(&self, _: &'static pitwall_proto::settings::Setting, _: serde_json::Value) -> Result<serde_json::Value, String> { unreachable!() }
        fn supports_bars(&self) -> bool { true }
        fn bars(&self, request: BarsRequest) -> Result<BarsView, ErrorBody> {
            self.0.lock().unwrap().push(request);
            Ok(BarsView::default())
        }
    }
    #[test]
    fn cli_bars_roundtrip_and_server_refuses_extensions_and_invalid_wire_fields() {
        let h = Harness::new(vec![]);
        let backend = Arc::new(Backend(Mutex::new(vec![])));
        let dir = tempfile::Builder::new().prefix("pwb-").tempdir().unwrap();
        let socket = dir.path().join("d.sock");
        let server = pitwall_daemon::build(h.engine.clone(), Approvals::new(Duration::from_secs(1)), ProcessIdentity::new(h.engine.clone()), Config {
            socket: socket.clone(), version: "test".into(), settings: Some(backend.clone()), workspace: None, viewer: None, events: None, extensions: None, ext_backend: None,
        });
        let _listener = pitwall_daemon::listen(server.clone(), socket.clone()).unwrap();
        let mut c = Client::connect(&socket).unwrap();
        assert!(c.has(caps::BARS));
        for command in [
            BarsCmd::List,
            BarsCmd::Set { item:"engineer".into(), place:BarsPlace::Bottom, before:Some("status".into()), after:None },
            BarsCmd::AddUsage { item:"usage:codex:work".into(), place:BarsPlace::Top },
            BarsCmd::RemoveUsage { item:"usage:codex:work".into() },
            BarsCmd::AddUsage { item:"usage:profile:profile-work".into(), place:BarsPlace::Bottom },
            BarsCmd::RemoveUsage { item:"usage:profile:profile-work".into() },
            BarsCmd::Reset,
        ] { assert_eq!(run(&mut c, &command).unwrap().json["items"], serde_json::json!([])); }
        let requests = backend.0.lock().unwrap();
        assert_eq!(requests.len(), 7);
        assert!(matches!(&requests[1], BarsRequest::Change(BarsChange::Set { place:BarPlace::Bottom, before:Some(id), .. }) if id == "status"));
        assert!(matches!(&requests[2], BarsRequest::Change(BarsChange::AddUsage { item, .. }) if item == "usage:codex:work"));
        assert!(matches!(&requests[4], BarsRequest::Change(BarsChange::AddUsage { item, place:BarPlace::Bottom }) if item == "usage:profile:profile-work"));
        assert!(matches!(&requests[5], BarsRequest::Change(BarsChange::RemoveUsage { item }) if item == "usage:profile:profile-work"));
        drop(requests);
        let mut extension = pitwall_daemon::identity::Caller::outside();
        extension.extension = Some(("example".into(), "Example".into()));
        for method in [method::BARS_LIST, method::BARS_CHANGE] {
            assert_eq!(pitwall_daemon::methods::dispatch(&server, &extension, method, serde_json::json!({"action":"reset"})).unwrap_err().code, code::UNSUPPORTED);
        }
        assert!(c.call(method::BARS_CHANGE, serde_json::json!({"action":"reset", "unexpected":true})).is_err());
        assert_eq!(backend.0.lock().unwrap().len(), 7, "refused requests do not reach the UI owner");
    }

    #[test]
    fn old_host_is_refused_before_any_bars_mutation() {
        let h = Harness::new(vec![]);
        let dir = tempfile::Builder::new().prefix("pwb-").tempdir().unwrap();
        let socket = dir.path().join("d.sock");
        let _server = pitwall_daemon::serve(h.engine.clone(), Approvals::new(Duration::from_secs(1)), ProcessIdentity::new(h.engine.clone()), Config {
            socket: socket.clone(), version: "old".into(), settings: None, workspace: None, viewer: None, events: None, extensions: None, ext_backend: None,
        }).unwrap();
        let mut c = Client::connect(&socket).unwrap();
        let Error::Server(error) = run(&mut c, &BarsCmd::Reset).err().expect("old host must be refused") else { panic!() };
        assert_eq!(error.code, code::UNSUPPORTED);
    }
}
