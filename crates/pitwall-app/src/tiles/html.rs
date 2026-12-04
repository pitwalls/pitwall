//! A keyed, self-contained HTML surface inside an extension tile. The
//! artifact UI and agent tools belong to the extension; the host only
//! supplies this isolated native surface and its lifecycle.

use gpui::{AppContext, Context, Entity};
use pitwall_tile_host::HtmlView;

use super::TileView;
use crate::web::page::WebPage;

pub struct HtmlBlock {
    pub page: Entity<WebPage>,
    html: String,
    scripts: bool,
    revision: u32,
}

impl HtmlBlock {
    pub fn sync(
        slot: &mut Option<Self>,
        ext: &str,
        path: &str,
        spec: Option<&HtmlView>,
        cx: &mut Context<TileView>,
    ) {
        let Some(spec) = spec else {
            *slot = None;
            return;
        };
        match slot {
            Some(block) if !block.matches(spec) => {
                block
                    .page
                    .update(cx, |p, cx| p.set_html(&spec.html, spec.scripts, cx));
                block.html.clone_from(&spec.html);
                block.scripts = spec.scripts;
                block.revision = spec.revision;
            }
            None => {
                let id = format!("html-{ext}-{path}");
                let page = cx.new(|cx| WebPage::new_html(&id, ext, &spec.html, spec.scripts, cx));
                *slot = Some(Self {
                    page,
                    html: spec.html.clone(),
                    scripts: spec.scripts,
                    revision: spec.revision,
                });
            }
            _ => {}
        }
    }

    fn matches(&self, spec: &HtmlView) -> bool {
        self.html == spec.html && self.scripts == spec.scripts && self.revision == spec.revision
    }
}

/// The CSP is outside the untrusted document and inherited by srcdoc, so
/// another meta tag cannot relax it. The iframe's opaque origin and sandbox
/// block storage, parent access, popups, downloads and top navigation. The
/// native navigation policy also refuses remote frame navigations (including
/// redirects and meta refresh), without opening the user's browser.
pub fn document_url(html: &str, scripts: bool) -> String {
    use base64::Engine;
    let script = if scripts { "'unsafe-inline'" } else { "'none'" };
    let escaped = html
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let sandbox = if scripts { "allow-scripts" } else { "" };
    let document = format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\">\
         <meta http-equiv=Content-Security-Policy content=\"default-src 'none'; script-src {script}; \
         style-src 'unsafe-inline'; img-src data:; font-src data:; media-src data:; \
         frame-src about:; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; worker-src 'none'\">\
         <style>html,body,iframe{{margin:0;width:100%;height:100%;border:0;display:block}}html{{color-scheme:light dark}}</style>\
         <iframe title=\"HTML artifact\" sandbox=\"{sandbox}\" referrerpolicy=no-referrer srcdoc=\"{escaped}\"></iframe>"
    );
    format!(
        "data:text/html;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(document)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[gpui::test]
    fn an_embedded_artifact_uses_its_own_store_and_hides_with_its_surface(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::preview::fake::{self, Log};
        use crate::web::page::{Host, HostKind};
        cx.executor().allow_parking();
        let log = cx.update(|cx| {
            cx.set_global(crate::theme::Theme::dark());
            crate::kit::init(cx);
            crate::ui_state::init(None, cx);
            fake::install(cx)
        });
        let (page, cx) = cx.add_window_view(|_, cx| {
            WebPage::new_html(
                "artifact-test",
                "html-artifacts",
                "<h1>Test</h1>",
                false,
                cx,
            )
        });
        let bounds = gpui::bounds(
            gpui::point(gpui::px(0.), gpui::px(0.)),
            gpui::size(gpui::px(480.), gpui::px(320.)),
        );
        cx.update(|window, cx| {
            page.update(cx, |p, cx| {
                p.set_host(
                    Host {
                        window: window.window_handle(),
                        focus: p.focus_handle().clone(),
                        kind: HostKind::Tile,
                    },
                    window,
                    cx,
                );
                p.frame(Some((bounds, false)), false, window, cx);
            })
        });
        let calls = Log::take(&log);
        assert!(calls
            .iter()
            .any(|c| c.starts_with("create data:text/html;base64,")));
        assert!(calls.iter().any(|c| c == "show"));
        assert_eq!(log.borrow().own, vec![true]);
        cx.update(|window, cx| {
            page.update(cx, |p, cx| {
                p.frame(None, false, window, cx);
            })
        });
        assert!(Log::take(&log).iter().any(|c| c == "hide"));
        cx.update(|_, cx| page.update(cx, |p, cx| p.set_html("<h1>Updated</h1>", true, cx)));
        assert!(Log::take(&log)
            .iter()
            .any(|c| c.starts_with("navigate data:text/html;base64,")));
    }

    fn decode(url: &str) -> String {
        String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(url.strip_prefix("data:text/html;base64,").unwrap())
                .unwrap(),
        )
        .unwrap()
    }

    #[test]
    fn untrusted_markup_cannot_escape_the_srcdoc_attribute() {
        let html = "\"><script>parent.document.body.innerHTML='escaped'</script>&quot;";
        let document = decode(&document_url(html, true));
        assert_eq!(document.matches("<iframe").count(), 1);
        assert!(!document.contains("<script>"));
        assert!(document.contains("&amp;quot;"));
        assert!(document.contains("sandbox=\"allow-scripts\""));
        assert!(!document.contains("allow-same-origin"));
        assert!(!document.contains("allow-popups"));
        assert!(document.contains("connect-src 'none'"));
        assert!(document.contains("form-action 'none'"));
    }

    #[test]
    fn scripts_off_is_enforced_by_both_csp_and_sandbox() {
        let document = decode(&document_url("<script>alert(1)</script>", false));
        assert!(document.contains("script-src 'none'"));
        assert!(document.contains("sandbox=\"\""));
    }

    /// Emit the exact host wrapper for browser-engine integration checks.
    /// No artifact content or renderer is reimplemented in the test driver.
    #[test]
    #[ignore]
    fn emit_browser_fixture() {
        let root = std::path::PathBuf::from(
            std::env::var("PITWALL_HTML_REVIEW_ROOT").expect("set the review output directory"),
        );
        std::fs::create_dir_all(&root).unwrap();
        let html = "<!doctype html><meta charset=utf-8><style>body{font:24px system-ui;background:#101318;color:white;padding:32px}</style><h1>HTML artifact</h1><button id=counter>Count: 0</button><script>window.ran=true;let count=0;document.getElementById('counter').onclick=()=>document.getElementById('counter').textContent='Count: '+(++count)</script><img src='http://127.0.0.1:5376/network-must-not-load'>";
        for scripts in [false, true] {
            std::fs::write(
                root.join(format!("scripts-{scripts}.url")),
                document_url(html, scripts),
            )
            .unwrap();
        }
    }
}
