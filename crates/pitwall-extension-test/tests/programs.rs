use std::path::{Path, PathBuf};
use std::time::Duration;

use pitwall_extension_test::{agent, Approval, Harness, ProgramOutput};
use pitwall_core::extensions::programs::supervisor::State;

fn fixture() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../pitwall-tile-host/tests/fixtures/programs") }
fn helper() -> Harness { Harness::load(fixture()).grant("programs").program("helper", ProgramOutput { exit: 0, stdout: "hello".into(), stderr: String::new() }) }

#[test]
fn runs_are_confirmed_and_changed_exact_lines_ask_again() {
    let mut t = helper().open("main");
    t.approve_programs(Approval::Deny).click_key("do/run");
    assert!(t.text_snapshot().contains("You denied the program"), "{}", t.text_snapshot());
    assert!(t.programs_run().is_empty());
    t.approve_programs(Approval::Always).click_key("do/run");
    assert!(t.text_snapshot().contains("Finished Some(0): hello"));
    assert_eq!(t.program_approvals().len(), 2);
    t.click_key("do/run");
    assert_eq!(t.program_approvals().len(), 2, "the exact Always line");
    t.click_key("do/changed");
    assert_eq!(t.program_approvals().len(), 3, "a different argument asks");
    t.revoke_program_always().click_key("do/run");
    assert_eq!(t.program_approvals().len(), 4, "Remove asks next time");
    let before = t.programs_run().len();
    t.click_key("do/outside");
    assert_eq!(t.programs_run().len(), before, "an unlisted command never reaches execution");
    assert_eq!(t.program_approvals().len(), 4, "or the approval dialog");
}

#[test]
fn a_secret_is_only_a_reference_and_outputs_are_redacted() {
    let mut t = helper().secret("token", "fixture-secret").program("helper", ProgramOutput { exit: 0, stdout: "got fixture-secret".into(), stderr: "problem fixture-secret".into() }).open("main");
    t.click_key("do/secret");
    assert!(t.text_snapshot().contains("got [secret]problem [secret]"), "{}", t.text_snapshot());
    assert!(!format!("{:?}", t.program_approvals()).contains("fixture-secret"));
    assert!(!t.log_text().contains("fixture-secret"));
}

#[test]
fn supervision_restarts_on_virtual_time_and_revoke_stops_it() {
    let mut t = helper().respond("http://127.0.0.1:8791/health", 200, b"ready".to_vec()).open("main");
    t.approve_programs(Approval::Always).click_key("do/start");
    assert_eq!(t.program_status("server").state, State::Running);
    t.click_key("do/fetch");
    assert!(t.text_snapshot().contains("HTTP 200"), "{}", t.text_snapshot());
    t.revoke_program_always();
    assert_eq!(t.program_status("server").state, State::Running, "Remove doesn't cancel an already delivered run");
    for seconds in [1, 5, 30] {
        t.crash_program("server");
        assert_eq!(t.program_status("server").state, State::Starting);
        t.advance(Duration::from_secs(seconds));
        assert_eq!(t.program_status("server").state, State::Running);
    }
    t.crash_program("server");
    assert_eq!(t.program_status("server").state, State::Failed);
    t.click_key("do/start");
    assert_eq!(t.program_approvals().len(), 2, "Always was removed");
    t.revoke("programs");
    assert_eq!(t.program_status("server").state, State::Stopped);
    t.click_key("do/fetch");
    assert!(!t.text_snapshot().contains("HTTP 200"), "loopback reach ended with the program");
}

#[test]
fn a_pinned_download_uses_the_same_safe_installer() {
    let mut t = helper().download_bytes("https://files.example.com/helper/one", b"helper".to_vec()).open("main");
    t.click_key("do/download");
    assert!(t.text_snapshot().contains("Installed bin/one"), "{}", t.text_snapshot());
    t.click_key("do/download");
    assert!(t.text_snapshot().contains("never replaces"), "{}", t.text_snapshot());
}

#[test]
fn readonly_agent_calls_cannot_run_programs_even_with_the_tiles_grant() {
    let mut t = helper().agent(agent("a1", "web")).open("main");
    let answer = t.call("a1", Some("try_read_run"), None, serde_json::json!({}));
    assert!(answer.text().contains("not allowed"), "{answer:?}");
    assert!(t.programs_run().is_empty());
    assert!(t.program_approvals().is_empty());
}

#[test]
fn hidden_program_components_tick_at_most_once_a_second_and_never_render() {
    let mut t = helper().open("main");
    let before = u64::from_le_bytes(t.save_state().try_into().unwrap());
    t.hide().advance(Duration::from_secs(5));
    let hidden = u64::from_le_bytes(t.save_state().try_into().unwrap());
    assert_eq!(hidden - before, 5, "100-ms timers are coalesced while hidden");
    t.show();
    assert!(t.text_snapshot().contains(&format!("Ticks: {hidden}")));
}

#[test]
fn a_server_running_elsewhere_gets_no_reach_before_command_approval() {
    let mut t = helper().program_elsewhere("127.0.0.1:8791").respond("http://127.0.0.1:8791/health", 200, b"external".to_vec()).open("main");
    t.approve_programs(Approval::Deny).click_key("do/start").click_key("do/fetch");
    assert_ne!(t.program_status("server").state, State::Running);
    assert!(!t.text_snapshot().contains("HTTP 200"), "denied start cannot grant local network access");
    t.approve_programs(Approval::Once).click_key("do/start");
    let status = t.program_status("server");
    assert_eq!(status.state, State::Running);
    assert_eq!(status.pid, None, "the external process was not started");
    t.click_key("do/fetch");
    assert!(t.text_snapshot().contains("HTTP 200"));
    t.click_key("do/stop").click_key("do/fetch");
    assert!(!t.text_snapshot().contains("HTTP 200"), "stop ends reach without killing the external process");
}

#[test]
fn private_output_is_not_in_the_view_log_or_debug_snapshots() {
    let credential = "https://login.example.com/once?code=fixture-credential";
    let mut t = helper().program("helper", ProgramOutput { exit: 0, stdout: credential.into(), stderr: String::new() }).open("main");
    t.click_key("do/private");
    assert!(t.text_snapshot().contains("Private result:"));
    assert!(!t.text_snapshot().contains(credential));
    assert!(!t.log_text().contains(credential));
    assert!(!format!("{:?}", t.ui_requests()).contains(credential));
    assert!(!format!("{:?}", t.programs_run()).contains(credential));
}

#[test]
fn runs_and_downloads_share_four_pending_slots() {
    let mut t = helper().open("main");
    t.click_key("do/batch");
    assert_eq!(t.programs_run().len(), 4);
    assert!(t.text_snapshot().contains("Accepted 4; fifth: too many calls at once"), "{}", t.text_snapshot());
    t.click_key("do/run");
    assert_eq!(t.programs_run().len(), 5, "completion releases a slot");
}

#[test]
fn exact_command_tables_distinguish_arguments_and_advance_replies() {
    let output = |stdout: &str| ProgramOutput { exit: 0, stdout: stdout.into(), stderr: String::new() };
    let mut t = Harness::load(fixture()).grant("programs")
        .program_sequence("helper", ["say", "one"], [output("first reply"), output("installed reply")])
        .program_command("helper", ["say", "two"], output("other command"))
        .open("main");
    t.click_key("do/run"); assert!(t.text_snapshot().contains("first reply"));
    t.click_key("do/changed"); assert!(t.text_snapshot().contains("other command"));
    t.click_key("do/run"); assert!(t.text_snapshot().contains("installed reply"));
    t.click_key("do/run"); assert!(t.text_snapshot().contains("installed reply"));
    assert_eq!(t.programs_run().len(), 4);
}

#[test]
fn the_native_target_requires_programs_and_runs_no_detection_command() {
    let expected = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let mut tile = Harness::load(fixture()).open("main");
    tile.click_key("do/platform");
    assert!(!tile.text_snapshot().contains(&expected));
    assert!(tile.programs_run().is_empty());
    tile.grant("programs").click_key("do/platform");
    assert!(tile.text_snapshot().contains(&expected));
    assert!(tile.programs_run().is_empty());
    assert!(tile.program_approvals().is_empty());
}

#[test]
fn a_verified_runtime_double_matches_both_hashes_and_the_destination() {
    let mut tile = helper().verified_program_download("https://files.example.com/helper/one", "e81d3b0e9d82feaaf5f6e55bdff24731d7eee08632ffa63801e6397290c5d20a", &"a".repeat(64), "bin/runtime").open("main");
    tile.click_key("do/ensure");
    assert!(tile.text_snapshot().contains("Installed bin/runtime"));
    assert!(tile.programs_run().is_empty());
    let mut refused = helper().verified_program_download("https://files.example.com/helper/one", "e81d3b0e9d82feaaf5f6e55bdff24731d7eee08632ffa63801e6397290c5d20a", &"b".repeat(64), "bin/runtime").open("main");
    refused.click_key("do/ensure");
    assert!(refused.text_snapshot().contains("Download failed"));
}
