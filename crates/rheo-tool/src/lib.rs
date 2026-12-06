//! The neutral tool contract shared by every surface.
//!
//! One declared function is one [`catalog::ToolSpec`], selected by its exact
//! name. The catalog takes the caller's native names, so the service and the
//! CLI run the same law over different tool sets rather than two registries.
//! The [`policy`] guard runs before a call, and an external result is
//! `Basis::External` in the envelope, never `Observed`.

pub mod catalog;
pub mod download;
pub mod harness;
pub mod mcp;
pub mod plan;
pub mod policy;
pub mod schema;

pub use catalog::{Capability, Catalog, Origin, RESOURCES_LIST, ToolCall, ToolSpec};
pub use mcp::{Budget, Importance, Lookup, MAX_LOOKUPS_PER_REQUEST, Registry};
pub use plan::{Refusal, Selection, Slots, Step};
pub use policy::{Content, classify, guard_content, guard_path, guard_url};
pub use schema::validate;
