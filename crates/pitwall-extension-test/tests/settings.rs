//! Ordinary schema settings and host-owned fields: the component cannot
//! redirect its grant, and a user edit changes the granted host live.
use std::path::Path;
use pitwall_extension_test::Harness;

fn fixture() -> std::path::PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/settings") }

#[test]
fn a_component_sets_ordinary_typed_settings_and_every_view_hears_the_key() {
    let mut t = Harness::load(fixture()).open("main");
    t.open_setup();
    t.click_key("set-greeting");
    assert_eq!(t.saved_setting("greeting").as_deref(),Some("Hi"));
    assert!(t.text_snapshot().contains("Greeting: Hi"));
    assert!(t.text_snapshot().contains("Changed: greeting"),"{}",t.text_snapshot());
    assert!(t.text_snapshot_of("setup").contains("Greeting: Hi"));
    t.click_key("set-number").click_key("set-bool");
    assert_eq!(t.saved_setting("count").as_deref(),Some("3"));
    assert_eq!(t.saved_setting("enabled").as_deref(),Some("true"));
    t.restart();
    assert!(t.text_snapshot().contains("Greeting: Hi"));
}

#[test]
fn secret_grant_unknown_and_invalid_values_leave_the_saved_value_alone() {
    let mut t = Harness::load(fixture()).open("main");
    for key in ["set-server","set-token","set-missing","wrong-type","bad-number","bad-choice","bad-url"] {
        t.click_key(key);
        assert!(t.text_snapshot().contains("refused:"), "{key}: {}",t.text_snapshot());
    }
    assert_eq!(t.saved_setting("server"),None);
    assert_eq!(t.saved_setting("token"),None);
    assert_eq!(t.saved_setting("missing"),None);
    assert_eq!(t.saved_setting("enabled"),None);
    assert_eq!(t.saved_setting("count"),None);
    assert_eq!(t.saved_setting("choice"),None);
    assert_eq!(t.saved_setting("link"),None);
}

#[test]
fn the_host_owned_field_changes_the_granted_host_without_component_input() {
    let mut t = Harness::load(fixture()).grant("net")
        .respond("https://new.example.com/ping",200,"ok").open("main");
    t.enter_setting("server-field","https://new.example.com").unwrap();
    assert_eq!(t.saved_setting("server").as_deref(),Some("https://new.example.com/"));
    assert!(t.text_snapshot().contains("Changed: server"));
    t.click_key("fetch");
    assert!(t.text_snapshot().contains("fetched 200"),"{}",t.text_snapshot());
    assert_eq!(t.requests().len(),1);
    for (key,value) in [("server-field","file:///tmp/no"),("server-field","http://remote.example.com"),("secret-as-setting","no"),("missing-field","no")] {
        assert!(t.enter_setting(key,value).is_err());
    }
    assert_eq!(t.saved_setting("server").as_deref(),Some("https://new.example.com/"));
    // Editing a host never regrants a permission the user refused.
    t.revoke("net");
    t.enter_setting("server-field","https://after-revoke.example.com").unwrap();
    t.click_key("fetch");
    assert!(t.text_snapshot().contains("not allowed"),"{}",t.text_snapshot());
    assert_eq!(t.requests().len(),1,"the refused request never reaches the server");
}

#[test]
fn an_approved_read_tool_cannot_write_settings() {
    let mut t = Harness::load(fixture()).open("main");
    let answer = t.approve(pitwall_extension_test::Approval::Once)
        .call("writer", Some("try_set"), None, serde_json::json!({}));
    assert!(answer.is_ok() && answer.text().contains("not allowed"),"{answer:?}");
    assert_eq!(t.saved_setting("greeting"),None);
}
