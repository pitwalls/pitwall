//! Neutral fixture for program approvals, run output, supervision and
//! pinned downloads. Its helper is always fake in the SDK harness.

use pitwall_extension::prelude::*;
use pitwall_extension::{programs, tools::{Call, Reply, ToolError}};

#[derive(Default)]
struct Desk { message: String, ticks: u64, batch: String }

#[derive(serde::Deserialize)]
struct Empty {}

#[pitwall_extension::tools]
impl Desk {
    #[tool(kind = "read")]
    fn try_read_run(&mut self, _call: Call<Empty>, _cx: &mut Cx<Self>) -> Result<Reply, ToolError> {
        Ok(Reply::text(match programs::run(&programs::Command::new("helper").args(["say", "one"]), Duration::from_secs(1)) { Ok(_) => "ran".to_string(), Err(e) => e.to_string() }))
    }
}

impl Tile for Desk {
    fn new(cx: &mut Cx<Self>) -> Self {
        cx.every(Duration::from_millis(100), |t: &mut Desk, cx| { t.ticks += 1; cx.notify(); });
        Self { message: "Ready".into(), ticks: 0, batch: String::new() }
    }

    fn render(&mut self, _: &str, cx: &mut Cx<Self>) -> impl IntoElement {
        let b = |cx: &mut Cx<Self>, id: &str, label: &str, action: fn(&mut Desk, &mut Cx<Desk>)| button(label.to_string()).id(id.to_string()).small().on_click(cx.listener(move |t: &mut Desk, _, cx| { action(t, cx); cx.notify(); }));
        v_flex().p_4().gap_2()
            .child(text("Local helper").id("title"))
            .child(text(self.message.clone()).id("status"))
            .child(text(format!("Ticks: {}", self.ticks)).id("ticks"))
            .child(text(self.batch.clone()).id("batch"))
            .child(h_flex().id("do").gap_1().flex_wrap()
                .child(b(cx, "ensure", "Prepare pinned runtime", |t, _| t.message = result(programs::ensure_download("https://files.example.com/helper/one", "e81d3b0e9d82feaaf5f6e55bdff24731d7eee08632ffa63801e6397290c5d20a", "a".repeat(64).as_str(), "bin/runtime"))))
                .child(b(cx, "platform", "Native target", |t, _| t.message = programs::platform().unwrap_or_else(|e| e.to_string())))
                .child(b(cx, "run", "Run once", |t, _| t.message = result(programs::run(&programs::Command::new("helper").args(["say", "one"]), Duration::from_secs(5)))))
                .child(b(cx, "batch", "Shared slots", |t, _| {
                    let command = programs::Command::new("helper").args(["say", "one"]);
                    let accepted = (0..4).filter(|_| programs::run(&command, Duration::from_secs(5)).is_ok()).count();
                    let fifth = programs::download("https://files.example.com/helper/one", "e81d3b0e9d82feaaf5f6e55bdff24731d7eee08632ffa63801e6397290c5d20a", "bin/fifth", programs::Unpack::None);
                    t.batch = format!("Accepted {accepted}; fifth: {}", result(fifth));
                }))
                .child(b(cx, "private", "Private result", |t, _| t.message = result(programs::run(&programs::Command::new("helper").args(["say", "one"]).private_output(), Duration::from_secs(5)))))
                .child(b(cx, "changed", "Another argument", |t, _| t.message = result(programs::run(&programs::Command::new("helper").args(["say", "two"]), Duration::from_secs(5)))))
                .child(b(cx, "secret", "Run with key", |t, _| t.message = result(programs::run(&programs::Command::new("helper").args(["say", "one"]).env_secret("HELPER_TOKEN", "token"), Duration::from_secs(5)))))
                .child(b(cx, "outside", "Unlisted command", |t, _| t.message = result(programs::run(&programs::Command::new("other"), Duration::from_secs(5)))))
                .child(b(cx, "start", "Keep running", |t, _| t.message = result(programs::start("server", &programs::Command::new("helper").arg("serve"), Some("127.0.0.1:8791")))))
                .child(b(cx, "stop", "Stop", |t, _| { programs::stop("server"); t.message = "Stopping".into(); }))
                .child(b(cx, "fetch", "Read its server", |t, cx| { t.message = result(cx.fetch(net::Request::get("http://127.0.0.1:8791/health"), |t, response, cx| { t.message = response.map(|r| format!("HTTP {}", r.status)).unwrap_or_else(|e| e.to_string()); cx.notify(); })); }))
                .child(b(cx, "download", "Download helper", |t, _| t.message = result(programs::download("https://files.example.com/helper/one", "e81d3b0e9d82feaaf5f6e55bdff24731d7eee08632ffa63801e6397290c5d20a", "bin/one", programs::Unpack::None)))))
    }

    fn on_event(&mut self, event: &Event, cx: &mut Cx<Self>) {
        match event {
            Event::ProgramChanged(c) => self.message = format!("{}: {:?}", c.name, c.status.state),
            Event::ProgramFinished(f) => self.message = if f.private_output { format!("Private result: {} bytes", f.stdout.len()) } else { format!("Finished {:?}: {}{}", f.exit, f.stdout, f.stderr) },
            Event::DownloadFinished(d) => self.message = match &d.outcome { Ok(path) => format!("Installed {path}"), Err(e) => format!("Download failed: {e}") },
            _ => return,
        }
        cx.notify();
    }

    fn save_state(&self) -> Option<SavedState> { Some(SavedState::bytes(self.ticks.to_le_bytes().to_vec())) }
}

fn result<T, E: std::fmt::Display>(r: Result<T, E>) -> String { r.map(|_| "Requested".into()).unwrap_or_else(|e| e.to_string()) }

pitwall_extension::export!(Desk);
