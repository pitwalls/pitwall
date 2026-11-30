//! Settings the component may write and settings only the user may grant
//! through a host-owned field (Tile SDK platform-services §14.6).

use serde_json::Value;

use super::{Manifest, SettingDef, SettingKind, SETTING_PLACEHOLDER};

/// Keys referenced by network hosts or program permission patterns. This
/// deliberately reads programs before their runtime is implemented: a
/// later permission parser can use the same classification.
pub fn grant_keys(permissions: Option<&Value>) -> Vec<String> {
    fn collect(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => {
                for (i, _) in s.match_indices(SETTING_PLACEHOLDER) {
                    if let Some((key, _)) = s[i + SETTING_PLACEHOLDER.len()..].split_once('}') {
                        if !out.iter().any(|k| k == key) { out.push(key.to_string()); }
                    }
                }
            }
            Value::Array(a) => for v in a { collect(v, out); },
            Value::Object(o) => for v in o.values() { collect(v, out); },
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Some(p) = permissions {
        if let Some(v) = p.get("net").and_then(|v| v.get("hosts")) { collect(v, &mut out); }
        // The reason is prose, never a program pattern.
        if let Some(Value::Object(o)) = p.get("programs") {
            for (key, v) in o { if key != "reason" { collect(v, &mut out); } }
        }
    }
    out.sort();
    out
}

/// A URL is an explicit http(s) address with a host and no credentials.
/// A network grant additionally uses net's host and transport rules.
pub fn check_url(text: &str, network_grant: bool) -> Result<String, String> {
    let t = text.trim();
    if t.chars().any(|c| c.is_whitespace() || c.is_control()) || t.len() > 2048 {
        return Err("Use an http(s) address without spaces, at most 2048 bytes.".into());
    }
    if !t.split_once("://").is_some_and(|(s, _)| s.eq_ignore_ascii_case("http") || s.eq_ignore_ascii_case("https")) {
        return Err("Use a complete http(s) address, like https://example.com.".into());
    }
    let u = url::Url::parse(t).map_err(|_| "Use a complete http(s) address, like https://example.com.".to_string())?;
    if !matches!(u.scheme(), "http" | "https") || u.host_str().is_none() || !u.username().is_empty() || u.password().is_some() {
        return Err("Use an http(s) address with a host and without a user name or password.".into());
    }
    let value = u.to_string();
    if network_grant { super::net::setting_host(&value)?; }
    Ok(value)
}

/// Validate the text a host-owned setting field saves. Empty restores
/// the schema default. Secret values never belong in this path.
pub fn check_text(def: &SettingDef, text: &str, network_grant: bool) -> Result<Option<String>, String> {
    if def.kind == SettingKind::Secret { return Err("Use the secure field for a secret.".into()); }
    if text.trim().is_empty() { return Ok(None); }
    if def.kind == SettingKind::Url { return check_url(text, network_grant).map(Some); }
    def.check_value(text)
}

/// Whether this key may only be changed by its host-owned field.
pub fn grant_bearing(m: &Manifest, key: &str) -> bool {
    m.grant_settings.iter().any(|k| k == key) || m.net_setting_hosts.iter().any(|k| k == key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_permission_patterns_make_a_setting_grant_bearing() {
        let p = json!({"net":{"hosts":["{setting:server}"],"reason":"{setting:ordinary}"},"programs":{"reason":"{setting:ordinary}","commands":[["tool","--data","{setting:folder}"],["{setting:binary}","**"]]},"other":{"value":"{setting:ordinary}"}});
        assert_eq!(grant_keys(Some(&p)), ["binary", "folder", "server"]);
    }

    #[test]
    fn schema_urls_and_network_grants_reject_bad_addresses() {
        for s in ["file:///tmp/key", "https://", "https://u:p@example.com", "https://exa mple.com", "javascript:alert(1)", "https://*.example.com"] {
            assert!(check_url(s, true).is_err(), "{s}");
        }
        assert!(check_url("http://example.com", true).is_err());
        assert!(check_url("https://192.0.2.1", true).is_err());
        assert_eq!(check_url("http://127.0.0.1:7000", true).unwrap(), "http://127.0.0.1:7000/");
        assert_eq!(check_url("https://EXAMPLE.com/api", true).unwrap(), "https://example.com/api");
    }

    #[test]
    fn schema_only_settings_do_not_need_ui_metadata() {
        let m = super::super::parse(r#"{"id":"hello","name":"Hello","settings":[{"key":"title","type":"text"},{"key":"old","type":"bool","label":"Legacy","hint":"Still accepted","placeholder":"Yes","required":true}]}"#).unwrap();
        assert_eq!(m.settings[0].key, "title");
        assert_eq!(m.settings[1].kind, SettingKind::Bool);
    }
}
