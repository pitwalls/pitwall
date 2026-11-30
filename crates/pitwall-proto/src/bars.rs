//! Discover and arrange the app's bars. IDs come from `bars.list`.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarPlace { Top, Bottom, Hidden }
impl BarPlace {
    pub fn word(self) -> &'static str {
        match self { Self::Top => "top", Self::Bottom => "bottom", Self::Hidden => "hidden" }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarItemView {
    pub id: String,
    pub label: String,
    pub place: BarPlace,
    /// Zero-based order within its bar (hidden items have no position).
    pub position: Option<usize>,
    pub removable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarUsageChoice {
    /// An opaque ID accepted by `addUsage`; includes the exact account.
    pub id: String,
    pub label: String,
    pub added: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarsView {
    pub items: Vec<BarItemView>,
    pub usage_choices: Vec<BarUsageChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase", deny_unknown_fields)]
pub enum BarsChange {
    Set {
        item: String,
        #[serde(rename = "where")]
        place: BarPlace,
        before: Option<String>,
        after: Option<String>,
    },
    AddUsage {
        item: String,
        #[serde(rename = "where")]
        place: BarPlace,
    },
    RemoveUsage { item: String },
    Reset {},
}

/// A host-thread request, not a socket payload.
#[derive(Debug, Clone)]
pub enum BarsRequest { List, Change(BarsChange) }
