//! HTML uses its own additive import and a checked frame attachment. The
//! existing types.element ABI stays byte-for-byte unchanged, so older
//! installed extensions continue to instantiate without rebuilding them.

use std::collections::BTreeMap;

use crate::bindings::pitwall::tile::html;
use crate::host::HostState;
use crate::limits::MAX_FRAME_BYTES;
use crate::ui::{Element, Frame};
use crate::HtmlView;

pub const MAX_HTML_BYTES: usize = 256 << 10;

impl html::Host for HostState {
    fn put(&mut self, view: String, key_path: String, content: HtmlView) -> Result<(), String> {
        if !self.count_call() {
            return Err("Too many host requests. Try again shortly.".into());
        }
        if content.html.len() > MAX_HTML_BYTES {
            return Err("HTML exceeds 256 KiB.".into());
        }
        if key_path.len() > 4096 {
            return Err("The HTML node's key path exceeds 4096 bytes.".into());
        }
        let Some((rendering, nodes)) = self.html_render.as_mut() else {
            return Err("HTML surfaces can only be attached during render.".into());
        };
        if rendering != &view {
            return Err("HTML must belong to the view being rendered.".into());
        }
        let other_bytes: usize = nodes
            .iter()
            .filter(|(key, _)| *key != &key_path)
            .map(|(key, value)| key.len() + value.html.len() + 16)
            .sum();
        if other_bytes + content.html.len() + key_path.len() + 16 > MAX_FRAME_BYTES {
            return Err("HTML surfaces exceed the 2 MiB frame limit.".into());
        }
        nodes.insert(key_path, content);
        Ok(())
    }
}

/// Only boxes actually present in this checked frame may host a surface.
/// The attachment's bytes count toward the same frame budget as the tree.
pub fn check_frame(frame: &Frame, html: &BTreeMap<String, HtmlView>) -> Result<(), String> {
    let bytes = crate::frame::frame_bytes(frame)
        + html
            .iter()
            .map(|(key, value)| key.len() + value.html.len() + 16)
            .sum::<usize>();
    if bytes > MAX_FRAME_BYTES {
        return Err("HTML and UI exceed the 2 MiB frame limit.".into());
    }
    let mut paths: Vec<String> = Vec::with_capacity(frame.nodes.len());
    let mut found = 0;
    for node in &frame.nodes {
        let path = match node.parent {
            None => String::new(),
            Some(parent) => match paths.get(parent as usize) {
                Some(p) if !p.is_empty() => format!("{p}/{}", node.key),
                _ => node.key.clone(),
            },
        };
        if let Some(document) = html.get(&path) {
            if !matches!(node.element, Element::Box) {
                return Err("An HTML surface must be attached to a box.".into());
            }
            if document.html.len() > MAX_HTML_BYTES {
                return Err("HTML exceeds 256 KiB.".into());
            }
            found += 1;
        }
        paths.push(path);
    }
    if found != html.len() {
        return Err("An HTML surface names a node absent from this frame.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Node;

    fn frame() -> Frame {
        Frame {
            nodes: vec![Node {
                parent: None,
                key: "root".into(),
                element: Element::Box,
                style: vec![],
                on: vec![],
                focusable: false,
                tooltip: None,
                label: None,
            }],
            focus: None,
            keymap: vec![],
        }
    }

    #[test]
    fn attachments_must_match_the_actual_frame_and_obey_byte_limits() {
        let mut documents = BTreeMap::from([(
            String::new(),
            HtmlView {
                html: "x".repeat(MAX_HTML_BYTES),
                scripts: false,
                revision: 0,
            },
        )]);
        assert!(check_frame(&frame(), &documents).is_ok());
        documents.get_mut("").unwrap().html.push('é');
        assert!(check_frame(&frame(), &documents)
            .unwrap_err()
            .contains("256 KiB"));
        documents.clear();
        documents.insert(
            "missing".into(),
            HtmlView {
                html: "<p>Missing</p>".into(),
                scripts: false,
                revision: 0,
            },
        );
        assert!(check_frame(&frame(), &documents)
            .unwrap_err()
            .contains("absent"));
        let mut text_frame = frame();
        text_frame.nodes[0].element = Element::Text("Text cannot host HTML".into());
        documents = BTreeMap::from([(
            String::new(),
            HtmlView {
                html: "<p>Test</p>".into(),
                scripts: false,
                revision: 0,
            },
        )]);
        assert!(check_frame(&text_frame, &documents)
            .unwrap_err()
            .contains("box"));

        let mut many = frame();
        documents.clear();
        for i in 0..8 {
            let mut node = many.nodes[0].clone();
            node.parent = Some(0);
            node.key = format!("artifact-{i}");
            documents.insert(
                node.key.clone(),
                HtmlView {
                    html: "x".repeat(MAX_HTML_BYTES),
                    scripts: false,
                    revision: 0,
                },
            );
            many.nodes.push(node);
        }
        assert!(check_frame(&many, &documents)
            .unwrap_err()
            .contains("2 MiB"));
    }
}
