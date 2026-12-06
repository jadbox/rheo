//! The discovered-server registry: a catalog of `server__tool` rows and the
//! live client per server. A plan reserves its two lookups first; a call
//! outside that plan refuses.

use crate::catalog::{Catalog, Origin};
use crate::mcp::client::{Client, tool_specs};
use crate::mcp::config::ServerConfig;
use crate::mcp::{Budget, Lookup};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Registry {
    catalog: Catalog,
    clients: BTreeMap<String, Client>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Spawn, initialize, list, and register one server. The client is kept
    /// only when every discovered row is accepted.
    pub fn register(&mut self, config: &ServerConfig) -> Result<usize, String> {
        if self.clients.contains_key(&config.name) {
            return Err(format!(
                "mcp_duplicate_server: `{}` is already registered",
                config.name
            ));
        }
        let mut client = Client::spawn(config)?;
        client.initialize()?;
        let tools = client.list_tools()?;
        let count = self.register_tools(&config.name, &tools)?;
        self.clients.insert(config.name.clone(), client);
        Ok(count)
    }

    /// Insert discovered rows, refusing the whole set on any collision.
    fn register_tools(&mut self, server: &str, tools: &[Value]) -> Result<usize, String> {
        let specs = tool_specs(server, tools)?;
        for spec in &specs {
            if self.catalog.contains(&spec.name) {
                return Err(format!(
                    "mcp_name_collision: `{}` is already declared",
                    spec.name
                ));
            }
        }
        let count = specs.len();
        for spec in specs {
            self.catalog.insert(spec)?;
        }
        Ok(count)
    }

    /// Rank the proposed lookups and keep the two most important. Every lookup
    /// must name a discovered MCP tool; a plan is reserved before any call.
    pub fn reserve(&self, lookups: Vec<Lookup>) -> Result<Budget, String> {
        for lookup in &lookups {
            let name = format!("{}__{}", lookup.server, lookup.tool);
            let spec = self
                .catalog
                .get(&name)
                .map_err(|_| format!("mcp_undeclared_tool: `{name}` is not discovered"))?;
            if spec.origin != Origin::Mcp {
                return Err(format!("mcp_undeclared_tool: `{name}` is not an MCP tool"));
            }
        }
        Ok(Budget::select(lookups))
    }

    /// Call one reserved lookup by its namespaced name. The budget refuses a
    /// deferred or unplanned lookup before the server sees the call.
    pub fn call(&mut self, budget: &Budget, name: &str, arguments: &Value) -> Result<Value, String> {
        let origin = self
            .catalog
            .get(name)
            .map_err(|_| format!("mcp_undeclared_tool: `{name}` is not discovered"))?
            .origin;
        if origin != Origin::Mcp {
            return Err(format!("mcp_undeclared_tool: `{name}` is not an MCP tool"));
        }
        let (server, tool) = name
            .split_once("__")
            .ok_or_else(|| format!("mcp_undeclared_tool: `{name}` is not namespaced"))?;
        budget.check(server, tool)?;
        let client = self.clients.get_mut(server).ok_or_else(|| {
            format!("mcp_undeclared_tool: `{name}` has no connected server")
        })?;
        client.call(tool, arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ToolSpec;
    use crate::mcp::Importance;
    use serde_json::json;

    fn seeded() -> Registry {
        let mut registry = Registry::new();
        for (server, tool) in [("alpha", "fetch"), ("beta", "docs"), ("gamma", "search")] {
            registry
                .catalog
                .insert(ToolSpec {
                    name: format!("{server}__{tool}"),
                    description: String::new(),
                    schema: json!({"type": "object"}),
                    origin: Origin::Mcp,
                    capability: crate::catalog::capability(tool),
                })
                .expect("seed");
        }
        registry
    }

    #[test]
    fn reserve_keeps_the_two_most_important() {
        let registry = seeded();
        let budget = registry
            .reserve(vec![
                Lookup {
                    server: "gamma".into(),
                    tool: "search".into(),
                    importance: Importance::Ancillary,
                },
                Lookup {
                    server: "alpha".into(),
                    tool: "fetch".into(),
                    importance: Importance::Primary,
                },
                Lookup {
                    server: "beta".into(),
                    tool: "docs".into(),
                    importance: Importance::Secondary,
                },
            ])
            .expect("reserve");
        assert_eq!(budget.chosen()[0].server, "alpha");
        assert_eq!(budget.chosen()[1].server, "beta");
        assert_eq!(budget.deferred()[0].server, "gamma");
    }

    #[test]
    fn an_undiscovered_lookup_refuses_before_the_call() {
        let registry = seeded();
        let error = registry
            .reserve(vec![Lookup {
                server: "ghost".into(),
                tool: "fetch".into(),
                importance: Importance::Primary,
            }])
            .unwrap_err();
        assert!(error.starts_with("mcp_undeclared_tool"), "{error}");
    }

    #[test]
    fn a_collision_refuses_the_whole_server() {
        let mut registry = seeded();
        let error = registry
            .register_tools("alpha", &[json!({"name": "fetch"})])
            .unwrap_err();
        assert!(error.starts_with("mcp_name_collision"), "{error}");
        assert_eq!(registry.catalog().names().len(), 3);
    }

    #[test]
    fn a_deferred_lookup_cannot_call() {
        let mut registry = seeded();
        let budget = registry
            .reserve(vec![
                Lookup {
                    server: "alpha".into(),
                    tool: "fetch".into(),
                    importance: Importance::Primary,
                },
                Lookup {
                    server: "beta".into(),
                    tool: "docs".into(),
                    importance: Importance::Secondary,
                },
                Lookup {
                    server: "gamma".into(),
                    tool: "search".into(),
                    importance: Importance::Ancillary,
                },
            ])
            .expect("reserve");
        let error = registry
            .call(&budget, "gamma__search", &json!({}))
            .unwrap_err();
        assert!(error.starts_with("mcp_deferred_lookup"), "{error}");
    }
}
