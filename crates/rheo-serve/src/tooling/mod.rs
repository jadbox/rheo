//! The server's view of the neutral tool contract.
//!
//! The catalog, schema validator, and policy are [`rheo_tool`]'s; this module
//! supplies the engine's native names so the service and the CLI run one law
//! over different tool sets.

pub use rheo_tool::{catalog, policy, schema};

use crate::{
    TOOL_ADD_FN, TOOL_BUILD, TOOL_CHECK, TOOL_CONTRACT, TOOL_HELP, TOOL_JOIN, TOOL_LIST,
    TOOL_MODIFY_FN, TOOL_PLAN, TOOL_QUERY, TOOL_READ, TOOL_WRITE,
};

/// The engine's own tool names, in the catalog's declaration order.
pub const NATIVE: [&str; 12] = [
    TOOL_QUERY,
    TOOL_CHECK,
    TOOL_CONTRACT,
    TOOL_ADD_FN,
    TOOL_MODIFY_FN,
    TOOL_WRITE,
    TOOL_READ,
    TOOL_LIST,
    TOOL_PLAN,
    TOOL_HELP,
    TOOL_BUILD,
    TOOL_JOIN,
];
