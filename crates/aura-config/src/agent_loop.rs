//! The runtime mode that selects how a single agent's model -> tool ->
//! model exchanges are driven.
//!
//! Declaration only. A deployment's ingress — which setting carries the
//! mode — belongs to the runtime that chooses a single agent's execution
//! path, not to this crate.

use crate::error::ConfigError;
use std::fmt;

/// Which path drives a single agent's model -> tool -> model exchanges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AgentLoopMode {
    /// Rig's streaming loop drives the exchanges.
    #[default]
    Rig,
    /// Committed selections drive each exchange.
    DecisionLoop,
}

impl fmt::Display for AgentLoopMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            AgentLoopMode::Rig => "rig",
            AgentLoopMode::DecisionLoop => "decision_loop",
        };
        write!(f, "{s}")
    }
}

impl std::str::FromStr for AgentLoopMode {
    type Err = ConfigError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "rig" => Ok(AgentLoopMode::Rig),
            "decision_loop" => Ok(AgentLoopMode::DecisionLoop),
            other => Err(ConfigError::Validation(format!(
                "unknown agent loop mode '{other}' (expected 'rig' or 'decision_loop')"
            ))),
        }
    }
}
