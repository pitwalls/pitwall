//! A fresh local native terminal task. Only placement metadata comes back.
use crate::{AgentView, ViewerPlace};
use serde::{Deserialize, Serialize};

pub const TERMINAL_PROTO: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TerminalOpen {
    pub agent_id: Option<String>,
    pub name: Option<String>,
    pub cwd: String,
    #[serde(default)]
    pub argv: Vec<String>,
    #[serde(rename = "where")]
    pub place: Option<ViewerPlace>,
    pub of: Option<String>,
    pub proto: Option<u32>,
}

/// Validated by the app before starting the process; checked again on placement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalTarget {
    pub window: String,
    pub space: String,
    pub pane: String,
    pub anchor: Option<String>,
    pub place: ViewerPlace,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOpened {
    pub proto: u32,
    pub id: String,
    pub name: String,
    pub window: String,
    pub place: String,
    /// A task was created but could not be placed. Never retry automatically.
    pub placement_error: Option<String>,
    /// The command may already have run; stop was requested and no tile exposed.
    pub persistence_error: Option<String>,
    pub text: String,
}

/// Internal app handoff, not terminal contents.
#[derive(Debug, Clone)]
pub struct TerminalShow {
    pub agent: AgentView,
    pub target: TerminalTarget,
}
