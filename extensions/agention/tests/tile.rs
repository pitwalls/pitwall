mod fake;
use fake::Operator;
use pitwall_extension_test::{agent, Harness, Session};
use std::{sync::Arc,time::Duration};

fn harness(fake:Arc<Operator>) -> Harness {
    Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://operator.example")
        .secret("apiKey","test-operator-key").grant("net").grant("agents.read")
        .agent(agent("agent-one","Builder")).serve(move |req,reply| fake.handle(req,reply))
}
fn start() -> (Arc<Operator>,Session) {
    let fake=Arc::new(Operator::default());
    let tile=harness(fake.clone()).open("main");
    (fake,tile)
}
#[test]
fn lists_threads_groups_sessions_and_exposes_questions() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    assert!(tile.find_text("builder / agent-one").is_some(),"{}",tile.text_snapshot());
    assert!(tile.find_text("Prepare release").is_some());
    assert_eq!(tile.asks().len(),1);
    assert_eq!(tile.asks()[0].from.as_deref(),Some("agent-one"));
    assert_eq!(fake.state.lock().unwrap().waits.len(),1);
}
#[test]
fn answers_a_suggestion_after_the_take_back_window() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.click_label("Publish").click_label("Send answer");
    assert!(fake.state.lock().unwrap().writes.is_empty());
    tile.advance(Duration::from_secs(6));
    let s=fake.state.lock().unwrap();
    assert_eq!(s.writes.len(),1);
    assert_eq!(s.writes[0]["answers"][0]["picks"],serde_json::json!([0]));
}
#[test]
fn take_back_keeps_the_question_open_and_never_posts() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.click_label("Publish").click_label("Send answer").click_label("Undo");
    tile.advance(Duration::from_secs(8));
    assert!(fake.state.lock().unwrap().writes.is_empty());
    assert_eq!(tile.asks().len(),1);
}
#[test]
fn own_words_decline_and_reply_use_operator_messages() {
    for decline in [false,true] {
        let (fake,mut tile)=start();
        tile.wait_for_text("Publish this release?",Duration::from_secs(3));
        if decline { tile.click_label("Decline"); }
        else { tile.type_into("thread/ask-2/answer-2","After review").click_label("Send answer"); }
        tile.advance(Duration::from_secs(6));
        let s=fake.state.lock().unwrap();
        assert_eq!(s.writes.len(),1,"{}",tile.text_snapshot());
        if decline { assert_eq!(s.writes[0]["answers"][0]["declined"],true); }
        else { assert_eq!(s.writes[0]["answers"][0]["text"],"After review"); }
    }
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.type_into("thread/reply","The review is underway.").click_label("Send reply");
    tile.advance(Duration::from_secs(6));
    assert_eq!(fake.state.lock().unwrap().writes[0]["text"],"The review is underway.");
}
#[test]
fn mark_read_and_archive_only_through_loaded_messages() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    tile.click_label("Mark read");
    assert!(fake.state.lock().unwrap().read);
    tile.click_label("Archive");
    tile.wait_for_text("Your inbox is clear",Duration::from_secs(3));
    assert!(fake.state.lock().unwrap().archived);
    assert!(tile.asks().is_empty());
}
#[test]
fn invalid_key_is_signed_out_without_retrying_or_showing_stale_questions() {
    let fake=Arc::new(Operator::default()); fake.state.lock().unwrap().reject=true;
    let mut tile=harness(fake.clone()).open("main");
    tile.wait_for_text("Your API key is missing, expired or revoked.",Duration::from_secs(3));
    let n=fake.state.lock().unwrap().requests.len();
    tile.advance(Duration::from_secs(30));
    assert_eq!(fake.state.lock().unwrap().requests.len(),n);
    assert!(tile.asks().is_empty());
}
#[test]
fn wait_reuses_cursor_and_never_overlaps() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    fake.wake(); tile.settle().advance(Duration::from_secs(1));
    let s=fake.state.lock().unwrap();
    assert_eq!(s.waits.len(),1);
    assert!(s.requests.iter().any(|(_,url,_)| url.contains("since=position-next")));
}
#[test]
fn floating_control_answers_have_the_same_take_back_window() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    let id=tile.asks()[0].id.clone();
    tile.answer(&id,&[1]);
    assert!(fake.state.lock().unwrap().writes.is_empty());
    tile.advance(Duration::from_secs(6));
    assert_eq!(fake.state.lock().unwrap().writes[0]["answers"][0]["picks"],serde_json::json!([1]));
}
#[test]
fn unconfirmed_write_retries_with_the_same_id_and_body() {
    let (fake,mut tile)=start();
    tile.wait_for_text("Publish this release?",Duration::from_secs(3));
    fake.state.lock().unwrap().fail_write=true;
    tile.click_label("Decline").advance(Duration::from_secs(6));
    tile.click_label("Retry");
    let s=fake.state.lock().unwrap();
    let posts:Vec<_>=s.requests.iter().filter(|(method,_,_)|method=="POST").collect();
    assert_eq!(posts.len(),2);
    assert_eq!(posts[0].2,posts[1].2);
    assert_eq!(s.writes.len(),1);
}
#[test]
fn absent_key_never_starts_an_authenticated_request() {
    let fake=Arc::new(Operator::default()); let f=fake.clone();
    let mut tile=Harness::build(env!("CARGO_MANIFEST_DIR")).setting("server","https://operator.example").grant("net")
        .serve(move |req,reply|f.handle(req,reply)).open("main");
    assert!(tile.find_text("Add an operator API key").is_some(),"{}",tile.text_snapshot());
    tile.advance(Duration::from_secs(30));
    assert!(fake.state.lock().unwrap().requests.is_empty());
}
