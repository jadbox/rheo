//! The tool catalog, schema validator, and external policy shared by the
//! OpenAI chat surface and the MCP surface.
//!
//! A declared tool is selected by its exact name. The legacy server prefix
//! (`rheo_query` declared as `rheo_rheo_query`) is the one alias: a foreign
//! name is never suffix-matched to a native tool.

pub mod catalog;
pub mod policy;
pub mod schema;
