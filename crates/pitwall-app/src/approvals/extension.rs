//! A readable review for extension requests. Only explicit answers decide it.
use super::*;

pub(crate) fn labels(action: &str) -> Option<(&'static str, &'static str)> {
    if action == pitwall_proto::method::EXTENSION_DEV_RELOAD {
        return Some(("Load extension for development", "Load extension"));
    }
    let operation = action.strip_prefix("extension.act:")?;
    Some(match operation {
        "install" => ("Install extension", "Install extension"),
        "on" => ("Enable extension", "Enable extension"),
        "off" => ("Disable extension", "Disable extension"),
        "update" => ("Update extension", "Apply update"),
        "remove" => ("Remove extension", "Remove extension"),
        "setup" => ("Set up extension", "Run setup"),
        "first-run" => ("Connect extension", "Continue setup"),
        "service confirm" => ("Start extension service", "Confirm and start"),
        "service start" => ("Start extension service", "Start service"),
        "service stop" => ("Stop extension service", "Stop service"),
        "service restart" => ("Restart extension service", "Restart service"),
        "service update" => ("Update extension service", "Update service"),
        "connection add" => ("Add extension connection", "Add connection"),
        "connection rename" => ("Rename extension connection", "Rename connection"),
        "connection remove" => ("Remove extension connection", "Remove connection"),
        "set" => ("Change extension setting", "Save setting"),
        _ => ("Review extension request", "Allow request"),
    })
}

impl ApprovalDialog {
    fn extension_reply(&mut self, id: &str, allow: bool, cx: &mut Context<Self>) {
        // Bind the answer to the request that rendered the button, never
        // whichever request happens to be first when the click arrives.
        if let Err(error) = self.reply_to(id, allow, self.remember, cx) {
            self.error = Some(error);
        }
        cx.notify();
    }

    pub(super) fn extension_view(&self, a: &ApprovalView, waiting: usize, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (title, allow) = labels(&a.action).expect("an extension request");
        let t = theme::theme(cx).clone();
        let height = (f32::from(window.viewport_size().height) - 32.).max(160.);
        let close_id = a.id.clone();
        let deny_id = a.id.clone();
        let allow_id = a.id.clone();
        let escape_id = a.id.clone();
        let header = div().flex_none().px(px(20.)).py(px(14.)).flex().items_center().gap(px(12.))
            .border_b_1().border_color(t.line)
            .child(div().flex_1().flex().flex_col().gap(px(4.))
                .child(kit::label_t("Approval needed", t.amber, 11., 0.06))
                .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(title)))
            .child(kit::icon_btn("approval-close", "x", "Deny request (Esc)", false, &t)
                .on_click(cx.listener(move |this, _, _, cx| this.extension_reply(&close_id, false, cx))));
        let review = div().id("extension-approval-review").debug_selector(|| "extension-approval-review".into())
            .flex_1().min_h_0().max_h(px((height - 174.).max(80.))).overflow_y_scroll()
            .px(px(20.)).py(px(16.)).flex().flex_col().gap(px(16.))
            .child(div().flex().flex_col().gap(px(6.))
                .child(kit::label_t("Requested change", t.text_3, 11., 0.04))
                .child(div().text_size(px(16.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD).child(a.summary.clone())))
            .child(div().flex().flex_col().gap(px(5.))
                .child(kit::label_t("Requested by", t.text_3, 11., 0.04))
                .child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).child(a.requester.name.clone()))
                .child(div().text_size(px(12.)).line_height(px(18.)).text_color(t.text_3).child(text::requester_line(a))))
            .when(!a.details.is_empty(), |d| d.child(
                div().flex().flex_col().gap(px(9.))
                    .child(kit::label_t("Review details", t.text_3, 11., 0.04))
                    .children(a.details.iter().enumerate().map(|(i, line)| div()
                        .id(SharedString::from(format!("extension-approval-detail-{i}")))
                        .debug_selector(move || format!("extension-approval-detail-{i}"))
                        .px(px(12.)).py(px(9.)).rounded(px(6.)).border_1().border_color(t.line).bg(t.surface_2)
                        .text_size(px(13.)).line_height(px(20.)).child(line.clone())))))
            .when(a.rememberable, |d| d.child(self.checkbox(a, &t, cx)))
            .when_some(self.error.clone(), |d, error| d.child(div().text_size(px(12.)).text_color(t.red).child(error)));
        // A visible gutter makes the rest of a long review discoverable.
        // A new request starts at the top, not at the prior one's offset.
        let review = kit::scroll_area(SharedString::from(format!("extension-review-{}", a.id)), &t,
            move |handle| review.track_scroll(handle).into_any_element())
            .min_h_0().flex_1().max_h(px((height - 174.).max(80.)));
        let footer = div().flex_none().px(px(20.)).py(px(14.)).border_t_1().border_color(t.line)
            .flex().flex_col().gap(px(10.))
            .child(div().text_size(px(12.)).line_height(px(18.)).text_color(t.text_2)
                .child("Nothing changes until you approve. Clicking outside keeps this request open."))
            .child(div().flex().items_center().flex_wrap().gap(px(10.))
                .child(div().flex_1().text_size(px(12.)).text_color(t.text_3)
                    .child(format!("Expires in {}{}", text::time_left(a.expires_at, self.now), if waiting > 1 {format!(" · {} more waiting", waiting - 1)} else {String::new()})))
                .child(kit::text_button("approval-deny", "Deny", kit::BtnKind::Ghost, false, &t)
                    .debug_selector(|| "approval-deny".into())
                    .on_click(cx.listener(move |this, _, _, cx| this.extension_reply(&deny_id, false, cx))))
                .child(button("approval-allow", allow, &t, true)
                    .debug_selector(|| "approval-allow".into())
                    .on_click(cx.listener(move |this, _, _, cx| this.extension_reply(&allow_id, true, cx)))));
        let panel = div().id("extension-approval").debug_selector(|| "extension-approval".into())
            .w(px(640.)).max_w_full().max_h(px(height)).flex().flex_col().overflow_hidden()
            .bg(t.raised).text_color(t.text).rounded(px(12.)).border_1().border_color(t.line_strong)
            .shadow_md().on_click(|_, _, cx| cx.stop_propagation())
            .child(header).child(review).child(footer);
        let backdrop = div().id("approval-backdrop").debug_selector(|| "approval-backdrop".into())
            .absolute().inset_0().p(px(16.)).bg(t.scrim()).flex().items_center().justify_center()
            .occlude().key_context("ApprovalDialog").track_focus(&self.focus)
            .on_action(cx.listener(move |this, _: &Dismiss, _, cx| this.extension_reply(&escape_id, false, cx)))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(panel);
        kit::scrim_in("extension-approval-fade", backdrop).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
    use pitwall_proto::RequesterKind;
    use std::sync::Mutex;

    fn fixture() -> ApprovalView {
        let mut a = text::tests::view("install-notes", RequesterKind::Agent);
        a.action = "extension.act:install".into();
        a.summary = "install Notes 0.1.0 from a signed package".into();
        a.details = vec![
            "Installs the signed package files. The extension stays off until you separately enable it.".into(),
            "Read files in your projects (files.read): To list and read notes in the projects you choose".into(),
            "Change files in your projects (files.write): To save notes in the notes/ folder of the projects you choose".into(),
            "Send text to your agents (agents.queue): Notes wait in Next up for your Send".into(),
            "Show you files and pages (show): To open a project note in Pitwall's editor".into(),
        ];
        a.rememberable = false;
        a.created_at = text::now_ms();
        a.expires_at = a.created_at + 120_000;
        a
    }
    struct Host;
    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().bg(theme::theme(cx).bg).font_family(kit::UI_FONT).children(overlay(window, cx))
        }
    }
    fn setup(cx: &mut TestAppContext) -> (Entity<AgentStore>, Arc<Mutex<Vec<ApprovalAnswer>>>) {
        cx.update(|cx| { kit::init(cx); cx.set_global(Theme::dark()); cx.bind_keys(crate::menu::bindings()); });
        let store = cx.new(|_| AgentStore::new(vec![]));
        let answers = Arc::new(Mutex::new(vec![]));
        let sink = answers.clone();
        let answer: Answerer = Arc::new(move |a| { sink.lock().unwrap().push(a.clone()); Ok(()) });
        let dialog = cx.new(|cx| ApprovalDialog::new(store.clone(), answer, cx));
        cx.update(|cx| cx.set_global(Global_(dialog)));
        store.update(cx, |s, cx| { s.approvals = vec![fixture()]; cx.notify(); });
        (store, answers)
    }
    fn draw(cx: &mut VisualTestContext) { cx.run_until_parked(); cx.update(|window, _| window.refresh()); cx.run_until_parked(); }

    #[gpui::test]
    fn extension_review_keeps_waiting_on_outside_click_and_uses_explicit_install(cx: &mut TestAppContext) {
        let (_store, answers) = setup(cx);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        draw(cx);
        cx.simulate_click(gpui::point(px(3.), px(3.)), Modifiers::none());
        draw(cx);
        assert!(answers.lock().unwrap().is_empty(), "outside clicks must not deny or allow an extension request");
        let button = cx.debug_bounds("approval-allow").unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        draw(cx);
        let got = answers.lock().unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].id, "install-notes");
        assert!(got[0].allow);
        assert!(!got[0].remember);
    }

    #[gpui::test]
    fn extension_review_keeps_actions_visible_and_rejects_stale_answers(cx: &mut TestAppContext) {
        let (store, answers) = setup(cx);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        for (width, height) in [(800., 700.), (420., 420.), (320., 380.)] {
            cx.simulate_resize(gpui::size(px(width), px(height)));
            draw(cx);
            let allow = cx.debug_bounds("approval-allow").unwrap();
            let deny = cx.debug_bounds("approval-deny").unwrap();
            for bounds in [allow, deny] {
                assert!(bounds.origin.y >= px(0.) && bounds.bottom() <= px(height), "answer outside viewport: {bounds:?}");
                assert!(bounds.origin.x >= px(0.) && bounds.right() <= px(width), "answer outside viewport: {bounds:?}");
            }
        }
        store.update(cx, |s, cx| { let mut next = fixture(); next.id = "another-request".into(); s.approvals = vec![next]; cx.notify(); });
        cx.update(|_, cx| {
            let dialog = cx.global::<Global_>().0.clone();
            dialog.update(cx, |d, cx| d.extension_reply("install-notes", true, cx));
        });
        assert!(answers.lock().unwrap().is_empty(), "a stale button must not answer the next request");
    }

    #[gpui::test]
    fn extension_review_explicit_deny_and_escape_answer_the_displayed_request(cx: &mut TestAppContext) {
        let (store, answers) = setup(cx);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        draw(cx);
        let deny = cx.debug_bounds("approval-deny").unwrap();
        cx.simulate_click(deny.center(), Modifiers::none());
        draw(cx);
        assert_eq!(answers.lock().unwrap()[0], ApprovalAnswer { id:"install-notes".into(), allow:false, remember:false });
        store.update(cx, |s, cx| { let mut next = fixture(); next.id = "next-install".into(); s.approvals = vec![next]; cx.notify(); });
        draw(cx);
        cx.update(|window, cx| {
            let dialog = cx.global::<Global_>().0.clone();
            let focus = dialog.read(cx).focus.clone();
            window.focus(&focus, cx);
        });
        cx.simulate_keystrokes("escape");
        draw(cx);
        assert_eq!(answers.lock().unwrap()[1], ApprovalAnswer { id:"next-install".into(), allow:false, remember:false });
    }

    #[gpui::test]
    fn extension_review_scrolls_to_every_detail_without_moving_the_actions(cx: &mut TestAppContext) {
        let (_store, answers) = setup(cx);
        let (_, cx) = cx.add_window_view(|_, _| Host);
        cx.simulate_resize(gpui::size(px(420.), px(480.)));
        draw(cx);
        let before = cx.debug_bounds("approval-allow").unwrap();
        let area = cx.debug_bounds("extension-approval-review").unwrap();
        cx.simulate_event(gpui::ScrollEvent {
            position: area.center(),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-3000.))),
            modifiers: Modifiers::none(),
            touch_phase: gpui::TouchPhase::Moved,
            source: gpui::ScrollSource::Pointer,
        });
        draw(cx);
        let last = cx.debug_bounds("extension-approval-detail-4");
        // The last full detail is reachable within the review area.
        let last = last.expect("last review detail");
        assert!(last.origin.y >= area.origin.y && last.bottom() <= area.bottom(), "{last:?} outside {area:?}");
        assert_eq!(cx.debug_bounds("approval-allow").unwrap(), before);
        assert!(answers.lock().unwrap().is_empty());
    }

    #[test]
    fn only_extension_requests_get_operation_specific_buttons() {
        assert_eq!(labels("extension.act:setup"), Some(("Set up extension", "Run setup")));
        assert_eq!(labels("extension.act:install"), Some(("Install extension", "Install extension")));
        assert!(labels("agent.stop").is_none());
        assert!(labels("programs:run").is_none());
    }

    #[gpui::test]
    fn review_selects_the_requested_approval_without_answering_and_follows_expiry(cx: &mut TestAppContext) {
        let (store, answers) = setup(cx);
        store.update(cx, |s, cx| {
            let mut next = fixture();
            next.id = "second-install".into();
            s.approvals.push(next);
            cx.notify();
        });
        cx.update(|cx| {
            assert!(review("second-install", cx));
            let d = cx.global::<Global_>().0.read(cx);
            assert_eq!(d.pending(cx).unwrap().0.id, "second-install");
            assert!(!d.remember);
            assert!(!review("expired-request", cx));
        });
        store.update(cx, |s, cx| { s.approvals.retain(|a| a.id != "second-install"); cx.notify(); });
        cx.update(|cx| {
            let d = cx.global::<Global_>().0.read(cx);
            assert_eq!(d.pending(cx).unwrap().0.id, "install-notes");
        });
        assert!(answers.lock().unwrap().is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn extension_approval_screenshots() {
        let Ok(out) = std::env::var("PITWALL_APPROVAL_SHOTS") else { return };
        let out = std::path::PathBuf::from(out);
        std::fs::create_dir_all(&out).unwrap();
        let text: Arc<dyn gpui::PlatformTextSystem> = Arc::new(gpui_apple::AppleTextSystem::new());
        let mut cx = gpui::HeadlessAppContext::with_platform(text, Arc::new(kit::Assets), gpui_platform::current_headless_renderer);
        cx.allow_parking();
        cx.update(|cx| {
            kit::init(cx);
            crate::ui_state::init(None, cx);
            let store = cx.new(|_| { let mut s = AgentStore::new(vec![]); s.approvals = vec![fixture()]; s });
            let answer: Answerer = Arc::new(|_| panic!("screenshots do not answer approvals"));
            let dialog = cx.new(|cx| ApprovalDialog::new(store, answer, cx));
            cx.set_global(Global_(dialog));
        });
        for (name, width, height) in [("desktop", 1000., 800.), ("narrow", 420., 480.)] {
            let window = cx.open_window(gpui::size(px(width), px(height)), |_, cx| cx.new(|_| Host)).unwrap();
            for (mode, theme) in [("dark", Theme::dark()), ("light", Theme::light())] {
                cx.update(|cx| cx.set_global(theme));
                for _ in 0..10 { cx.run_until_parked(); cx.update_window(window.into(), |_, w, _| w.refresh()).unwrap(); std::thread::sleep(Duration::from_millis(30)); }
                cx.capture_screenshot(window.into()).unwrap().save(out.join(format!("extension-approval-{name}-{mode}.png"))).unwrap();
            }
        }
    }
}
