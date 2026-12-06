//! The MCP client contract: at most two lookups per request, the two most
//! important, with the rest deferred and named.
//!
//! The budget is entered at plan time, before any call. A plan that proposes
//! more than two lookups keeps the two highest-ranked and records the others,
//! so a request can never fan out to a thousand expensive calls.

pub mod client;
pub mod config;
pub mod registry;
pub mod transport;

pub use client::{Client, PROTOCOL_VERSION, tool_specs};
pub use config::{DEFAULT_TIMEOUT, ServerConfig};
pub use registry::Registry;
pub use transport::{Stdio, Transport};

/// The most lookups one request may make.
pub const MAX_LOOKUPS_PER_REQUEST: usize = 2;

/// How much a lookup matters to the request. `Primary` is the resource the
/// request names; `Secondary` is a direct corroboration; `Ancillary` is a
/// fallback. The planner assigns it from the request; the budget never guesses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Importance {
    Primary,
    Secondary,
    Ancillary,
}

impl Importance {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Ancillary => "ancillary",
        }
    }
}

/// One proposed MCP lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    pub server: String,
    pub tool: String,
    pub importance: Importance,
}

/// The two chosen lookups and the deferred remainder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Budget {
    chosen: Vec<Lookup>,
    deferred: Vec<Lookup>,
}

impl Budget {
    /// Keep the two most important lookups, stable within a rank; defer the
    /// rest. No order of the input can spend the budget on a lesser lookup.
    pub fn select(lookups: Vec<Lookup>) -> Self {
        let mut ranked = lookups;
        ranked.sort_by_key(|lookup| lookup.importance);
        let mut chosen = Vec::new();
        let mut deferred = Vec::new();
        for lookup in ranked {
            if chosen.len() < MAX_LOOKUPS_PER_REQUEST {
                chosen.push(lookup);
            } else {
                deferred.push(lookup);
            }
        }
        Self { chosen, deferred }
    }

    /// A call outside the chosen two refuses: a deferred lookup by name, an
    /// unplanned one by name.
    pub fn check(&self, server: &str, tool: &str) -> Result<(), String> {
        if self
            .chosen
            .iter()
            .any(|lookup| lookup.server == server && lookup.tool == tool)
        {
            return Ok(());
        }
        if self
            .deferred
            .iter()
            .any(|lookup| lookup.server == server && lookup.tool == tool)
        {
            return Err(format!(
                "mcp_deferred_lookup: `{server}__{tool}` is outside the two most important lookups"
            ));
        }
        Err(format!(
            "mcp_unplanned_lookup: `{server}__{tool}` is not in the request plan"
        ))
    }

    pub fn chosen(&self) -> &[Lookup] {
        &self.chosen
    }

    pub fn deferred(&self) -> &[Lookup] {
        &self.deferred
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(server: &str, tool: &str, importance: Importance) -> Lookup {
        Lookup {
            server: server.to_string(),
            tool: tool.to_string(),
            importance,
        }
    }

    #[test]
    fn the_two_most_important_lookups_win_regardless_of_order() {
        let budget = Budget::select(vec![
            lookup("fallback", "search", Importance::Ancillary),
            lookup("reference", "docs", Importance::Secondary),
            lookup("resource", "fetch", Importance::Primary),
        ]);
        assert_eq!(budget.chosen().len(), 2);
        assert_eq!(budget.chosen()[0].server, "resource");
        assert_eq!(budget.chosen()[1].server, "reference");
        assert_eq!(budget.deferred().len(), 1);
        assert_eq!(budget.deferred()[0].server, "fallback");
    }

    #[test]
    fn a_deferred_or_unplanned_lookup_refuses_by_name() {
        let budget = Budget::select(vec![
            lookup("resource", "fetch", Importance::Primary),
            lookup("reference", "docs", Importance::Secondary),
            lookup("fallback", "search", Importance::Ancillary),
        ]);
        assert!(budget.check("resource", "fetch").is_ok());
        assert!(
            budget
                .check("fallback", "search")
                .unwrap_err()
                .starts_with("mcp_deferred_lookup")
        );
        assert!(
            budget
                .check("other", "thing")
                .unwrap_err()
                .starts_with("mcp_unplanned_lookup")
        );
    }

    #[test]
    fn stable_order_breaks_a_tie_inside_a_rank() {
        let budget = Budget::select(vec![
            lookup("alpha", "a", Importance::Primary),
            lookup("beta", "b", Importance::Primary),
            lookup("gamma", "c", Importance::Primary),
        ]);
        assert_eq!(budget.chosen()[0].server, "alpha");
        assert_eq!(budget.chosen()[1].server, "beta");
        assert_eq!(budget.deferred()[0].server, "gamma");
    }
}
