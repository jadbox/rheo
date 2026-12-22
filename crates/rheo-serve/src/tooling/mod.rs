//! The server's view of the neutral tool contract.
//!
//! The catalog, schema validator, and policy are [`rheo_tool`]'s. Chat tools
//! are client- or operator-MCP-declared; Rheo's own operations are exposed on
//! `/mcp` through `rheo_ops::kernel`.

pub use rheo_tool::{catalog, policy, schema};
