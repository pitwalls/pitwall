//! Writes of ordinary settings from the component. Grant-bearing values
//! and secrets can only be changed by the user's host-owned fields.

use crate::bindings::pitwall::tile::{settings::SettingValue, types::HostError};
use crate::host::{HostState, Pending};
use crate::UiRequest;
use pitwall_core::extensions::{setting_fields, SettingKind};

impl HostState {
    pub(crate) fn set_setting_value(&mut self, key: String, value: SettingValue) -> Result<(), HostError> {
        if !self.count_call() { return Err(HostError::Busy); }
        let def = self.setting_defs.iter().find(|d| d.key == key).ok_or_else(|| HostError::Invalid("The manifest has no setting with that key.".into()))?;
        if self.gated.is_some() || def.kind == SettingKind::Secret || self.grant_settings.contains(&key) {
            return Err(HostError::Denied);
        }
        let text = match (def.kind, value) {
            (SettingKind::Text | SettingKind::Url | SettingKind::Choice, SettingValue::Text(s)) => s,
            (SettingKind::Number, SettingValue::Number(n)) if n.is_finite() => n.to_string(),
            (SettingKind::Bool, SettingValue::Flag(b)) => b.to_string(),
            _ => return Err(HostError::Invalid("The value's type must match its setting's schema.".into())),
        };
        let value = setting_fields::check_text(def, &text, false).map_err(HostError::Invalid)?;
        if self.settings.get(&key).map(String::as_str) == value.as_deref() { return Ok(()); }
        self.settings_data.set_setting(&key, value.as_deref()).map_err(|e| HostError::Failed(format!("Can't save this setting: {e}")))?;
        match &value {
            Some(v) => { self.settings.insert(key.clone(), v.clone()); }
            None => { self.settings.remove(&key); }
        }
        self.pending.push(Pending::Ui(UiRequest::SettingChanged { key: key.clone(), value }));
        // Never re-enter the component during its host call. Every view
        // receives the keyed event after this call returns.
        self.setting_changes.push(key);
        Ok(())
    }
}
