//! Keep Agention's default Codex plugin paired with its Pitwall extension.
//! Never uninstall a plugin or rewrite unrelated configuration. A small receipt
//! records only the previous enabled setting, so re-enabling can restore it.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};
use toml_edit::{DocumentMut, Item};

const PLUGIN: &str = "agention@agention";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Disabled,
    Restored,
    Unchanged,
    NotConfigured,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    before: Option<bool>,
}

/// Restore records are scoped to a particular CLI home, including when the
/// operator changes CODEX_HOME between launches.
pub fn receipt_path(root: &Path, config: &Path) -> std::path::PathBuf {
    let id = format!(
        "{:x}",
        Sha256::digest(config.as_os_str().as_encoded_bytes())
    );
    root.join("agent-plugins")
        .join(format!("agention-codex-{id}.json"))
}

/// `on` is the extension's desired state. Only a previously configured plugin
/// can be disabled; only a setting this function changed can be restored.
/// Calls for one config must be serialized by the host.
pub fn reconcile_codex(config: &Path, receipt: &Path, on: bool) -> Result<Outcome, String> {
    let owned = match read_regular(receipt)? {
        Some(text) => Some(
            serde_json::from_str::<Receipt>(&text)
                .map_err(|_| "The Agention plugin restore record is invalid.".to_string())?,
        ),
        None => None,
    };
    if on && owned.is_none() {
        return Ok(Outcome::Unchanged);
    }
    let Some(old) = read_regular(config)? else {
        return Ok(Outcome::NotConfigured);
    };
    let mut doc = old.parse::<DocumentMut>().map_err(|_| {
        "Codex configuration could not be parsed. Fix it before syncing the Agention plugin."
            .to_string()
    })?;
    let Some(plugin) = doc
        .get_mut("plugins")
        .and_then(Item::as_table_like_mut)
        .and_then(|plugins| plugins.get_mut(PLUGIN))
        .and_then(Item::as_table_like_mut)
    else {
        return Ok(Outcome::NotConfigured);
    };
    let before = match plugin.get("enabled") {
        None => None,
        Some(value) => Some(
            value
                .as_bool()
                .ok_or("Agention's Codex enabled setting must be true or false.")?,
        ),
    };
    if on {
        let owned = owned.expect("checked above");
        // An external edit takes precedence over our old restore record.
        if before == Some(false) {
            match owned.before {
                Some(enabled) => {
                    set_enabled(plugin, enabled);
                }
                None => {
                    plugin.remove("enabled");
                }
            }
            replace(config, Some(&old), &doc.to_string())?;
        }
        fs::remove_file(receipt)
            .map_err(|_| "The Agention plugin restore record could not be cleared.".to_string())?;
        return Ok(Outcome::Restored);
    }
    if before == Some(false) {
        return Ok(Outcome::Unchanged);
    }
    if owned.is_none() {
        // Save before touching Codex. A process exit cannot lose the original
        // state after disabling, and retries never replace the original state.
        let text = serde_json::to_string(&Receipt { before })
            .map_err(|_| "Could not prepare the plugin restore record.".to_string())?;
        replace(receipt, None, &text)?;
    }
    set_enabled(plugin, false);
    if let Err(error) = replace(config, Some(&old), &doc.to_string()) {
        if owned.is_none() {
            let _ = fs::remove_file(receipt);
        }
        return Err(error);
    }
    Ok(Outcome::Disabled)
}

fn set_enabled(plugin: &mut dyn toml_edit::TableLike, enabled: bool) {
    let decor = plugin
        .get("enabled")
        .and_then(Item::as_value)
        .map(|value| value.decor().clone());
    let mut value = toml_edit::Value::from(enabled);
    if let Some(decor) = decor {
        *value.decor_mut() = decor;
    }
    plugin.insert("enabled", Item::Value(value));
}

fn read_regular(path: &Path) -> Result<Option<String>, String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err("The Codex plugin setting could not be read.".into()),
        Ok(m) if !m.is_file() || m.file_type().is_symlink() => return Err(
            "The Codex plugin setting uses a linked or non-file path. Manage it directly in Codex."
                .into(),
        ),
        Ok(_) => {}
    }
    fs::read_to_string(path)
        .map(Some)
        .map_err(|_| "The Codex plugin setting could not be read.".into())
}

fn replace(path: &Path, expected: Option<&str>, text: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("The plugin settings folder is unavailable.")?;
    fs::create_dir_all(parent)
        .map_err(|_| "The plugin settings folder could not be created.".to_string())?;
    let temp = parent.join(format!(".pitwall-plugin-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&temp)
            .map_err(|_| "The plugin settings could not be staged.".to_string())?;
        if let Ok(meta) = fs::metadata(path) {
            file.set_permissions(meta.permissions()).map_err(|_| {
                "The plugin settings permissions could not be preserved.".to_string()
            })?;
        }
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|_| "The plugin settings could not be written.".to_string())?;
        drop(file);
        if read_regular(path)?.as_deref() != expected {
            return Err(
                "Codex settings changed while syncing Agention. Retry the plugin sync.".into(),
            );
        }
        fs::rename(&temp, path)
            .map_err(|_| "The Codex plugin settings could not be replaced.".to_string())
    })();
    let _ = fs::remove_file(temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(text: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let root =
            std::env::temp_dir().join(format!("pitwall-plugin-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let config = root.join("config.toml");
        fs::write(&config, text).unwrap();
        let receipt = root.join("receipt.json");
        (root, config, receipt)
    }
    #[test]
    fn disable_and_restore_keep_other_plugins_accounts_and_comments() {
        let (root,config,receipt)=fixture("# keep this\nmodel = 'test-model'\n[plugins.\"agention@agention\"]\nenabled = true\n[plugins.other]\nenabled = true\n");
        assert_eq!(
            reconcile_codex(&config, &receipt, false).unwrap(),
            Outcome::Disabled
        );
        let text = fs::read_to_string(&config).unwrap();
        assert!(text.contains("# keep this"));
        assert!(text.contains("model = 'test-model'"));
        assert!(text.contains("[plugins.other]\nenabled = true"));
        assert_eq!(
            reconcile_codex(&config, &receipt, true).unwrap(),
            Outcome::Restored
        );
        assert!(fs::read_to_string(&config)
            .unwrap()
            .contains("[plugins.\"agention@agention\"]\nenabled = true"));
        assert!(!receipt.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn already_disabled_plugin_is_not_enabled_by_turning_the_extension_on() {
        let (root, config, receipt) = fixture("[plugins.\"agention@agention\"]\nenabled = false\n");
        assert_eq!(
            reconcile_codex(&config, &receipt, false).unwrap(),
            Outcome::Unchanged
        );
        assert!(!receipt.exists());
        assert_eq!(
            reconcile_codex(&config, &receipt, true).unwrap(),
            Outcome::Unchanged
        );
        assert!(fs::read_to_string(&config)
            .unwrap()
            .contains("enabled = false"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn retry_after_restart_preserves_the_original_implicit_enabled_setting() {
        let (root, config, receipt) =
            fixture("[plugins.\"agention@agention\"]\n# plugin details\n");
        reconcile_codex(&config, &receipt, false).unwrap();
        reconcile_codex(&config, &receipt, false).unwrap();
        reconcile_codex(&config, &receipt, true).unwrap();
        assert!(!fs::read_to_string(&config).unwrap().contains("enabled"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn malformed_or_absent_plugin_configuration_is_not_replaced() {
        for (text, outcome) in [
            ("[broken", None),
            ("model = 'keep'\n", Some(Outcome::NotConfigured)),
        ] {
            let (root, config, receipt) = fixture(text);
            let result = reconcile_codex(&config, &receipt, false);
            if let Some(expected) = outcome {
                assert_eq!(result.unwrap(), expected);
            } else {
                assert!(result.is_err());
            }
            assert_eq!(fs::read_to_string(&config).unwrap(), text);
            assert!(!receipt.exists());
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn unrelated_edits_survive_restore_and_a_stale_write_is_refused() {
        let (root, config, receipt) = fixture("[plugins.\"agention@agention\"]\nenabled = true\n");
        reconcile_codex(&config, &receipt, false).unwrap();
        let text = fs::read_to_string(&config).unwrap() + "\n[other]\nvalue = 'new'\n";
        fs::write(&config, &text).unwrap();
        assert!(replace(&config, Some("stale"), "replacement").is_err());
        assert_eq!(fs::read_to_string(&config).unwrap(), text);
        reconcile_codex(&config, &receipt, true).unwrap();
        assert!(fs::read_to_string(&config)
            .unwrap()
            .contains("value = 'new'"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn restore_records_do_not_cross_codex_homes() {
        let root = std::env::temp_dir().join("fixture-root");
        let first = receipt_path(&root, &root.join("first/config.toml"));
        let second = receipt_path(&root, &root.join("second/config.toml"));
        assert_ne!(first, second);
        assert_eq!(first, receipt_path(&root, &root.join("first/config.toml")));
    }
}
