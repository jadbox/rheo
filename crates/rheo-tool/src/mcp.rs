//! The MCP client budget. One request may consult at most
//! [`MAX_SERVERS_PER_REQUEST`] distinct servers, counted when the plan is
//! formed, before any call. Total calls are the planner's `max_steps`.

/// The most MCP servers one request may consult.
pub const MAX_SERVERS_PER_REQUEST: usize = 2;

/// The distinct servers a request has already consulted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Budget {
    servers: Vec<String>,
}

impl Budget {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a server before its first call. A repeat of a known server is
    /// free; a third distinct server refuses by name.
    pub fn consult(&mut self, server: &str) -> Result<(), String> {
        if self.servers.iter().any(|known| known == server) {
            return Ok(());
        }
        if self.servers.len() == MAX_SERVERS_PER_REQUEST {
            return Err(format!(
                "mcp_too_many_servers: a request may consult at most \
                 {MAX_SERVERS_PER_REQUEST} servers, not `{server}`"
            ));
        }
        self.servers.push(server.to_string());
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.servers.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_servers_are_allowed_and_a_third_refuses() {
        let mut budget = Budget::new();
        budget.consult("alpha").expect("first");
        budget.consult("beta").expect("second");
        assert_eq!(budget.count(), 2);
        assert!(
            budget
                .consult("gamma")
                .unwrap_err()
                .starts_with("mcp_too_many_servers")
        );
    }

    #[test]
    fn a_repeated_server_does_not_consume_the_budget() {
        let mut budget = Budget::new();
        for _ in 0..1000 {
            budget.consult("alpha").expect("repeat");
        }
        budget.consult("beta").expect("second");
        assert_eq!(budget.count(), 2);
    }
}
