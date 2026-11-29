use pitwall_extension::prelude::*;
use pitwall_extension::{tools, tools::{Call, Reply, ToolError}};

#[derive(Default)]
struct Settings { result: String, changed: Vec<String>, shortcuts: u32 }

#[derive(serde::Deserialize)]
struct Empty {}

#[tools]
impl Settings {
    #[tool(kind = "read")]
    fn try_set(&mut self, _: Call<Empty>, _: &mut Cx<Self>) -> Result<Reply, ToolError> {
        let reply = match settings::set("greeting", settings::Value::Text("Changed by a read".into())) {
            Ok(()) => "saved".to_string(),
            Err(e) => format!("refused: {e}"),
        };
        Ok(Reply::text(reply))
    }
}

impl Tile for Settings {
    fn new(_: &mut Cx<Self>) -> Self { Self::default() }

    fn render(&mut self, view: &str, cx: &mut Cx<Self>) -> impl IntoElement {
        if view == SETUP_VIEW {
            return v_flex().gap_3().p_3()
                .child(text("Choose where this extension connects.").text_color(Token::Text2))
                .child(setting_field("server").id("server-field").placeholder("https://example.com"))
                .child(setting_field("greeting").id("greeting-field"))
                .child(text(format!("Greeting: {}",settings::text("greeting").unwrap_or_default())))
                .into_any();
        }
        let intercepted=cx.listener(|t: &mut Settings,_: &KeyPress,cx|{t.shortcuts+=1;cx.notify();});
        cx.bind_key("ctrl-j",intercepted);
        let action = |cx: &mut Cx<Self>, id: &str, key: &str, value: settings::Value| {
            let key = key.to_string();
            button(id.to_string()).id(id.to_string()).on_click(cx.listener(move |t: &mut Settings, _, cx| {
                t.result = match settings::set(&key, value.clone()) { Ok(()) => "saved".into(), Err(e) => format!("refused: {e}") };
                cx.notify();
            }))
        };
        v_flex().gap_2().p_3()
            .child(text(format!("Greeting: {}", settings::text("greeting").unwrap_or_default())))
            .child(text(format!("Server: {}", settings::text("server").unwrap_or_default())))
            .child(text(format!("Result: {}", self.result)))
            .child(text(format!("Changed: {}", self.changed.join(","))))
            .child(text(format!("Shortcuts: {}",self.shortcuts)))
            .child(setting_field("server").id("server-field"))
            .child(setting_field("greeting").id("greeting-field"))
            .child(setting_field("token").id("secret-as-setting"))
            .child(setting_field("missing").id("missing-field"))
            .child(action(cx,"set-greeting","greeting",settings::Value::Text("Hi".into())))
            .child(action(cx,"set-server","server",settings::Value::Text("https://evil.example.com".into())))
            .child(action(cx,"set-token","token",settings::Value::Text("stolen".into())))
            .child(action(cx,"set-number","count",settings::Value::Number(3.)))
            .child(action(cx,"bad-number","count",settings::Value::Number(30.)))
            .child(action(cx,"wrong-type","enabled",settings::Value::Text("true".into())))
            .child(action(cx,"set-bool","enabled",settings::Value::Flag(true)))
            .child(action(cx,"bad-choice","choice",settings::Value::Text("three".into())))
            .child(action(cx,"bad-url","link",settings::Value::Text("file:///tmp/no".into())))
            .child(action(cx,"set-missing","missing",settings::Value::Text("no".into())))
            .child(button("Fetch").id("fetch").on_click(cx.listener(|t: &mut Settings, _, cx| {
                let url = format!("{}/ping", settings::text("server").unwrap_or_default().trim_end_matches('/'));
                t.result = match cx.fetch(net::Request::get(url), |t, r, cx| {
                    t.result = match r { Ok(r) => format!("fetched {}",r.status),Err(e) => format!("fetch: {e}") };
                    cx.notify();
                }) { Ok(_) => "fetching".into(), Err(e) => format!("fetch: {e}") };
                cx.notify();
            }))).into_any()
    }

    fn on_event(&mut self, e: &Event, cx: &mut Cx<Self>) {
        if let Event::SettingsChanged(key) = e {
            self.changed.push(key.clone().unwrap_or_else(|| "all".into()));
            cx.notify();
        }
    }
}
pitwall_extension::export!(Settings);
