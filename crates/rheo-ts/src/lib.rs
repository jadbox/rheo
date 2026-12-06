//! The TypeScript adapter: parse, clause projection, emitter, and the
//! TypeScript sole-field lexicon.
//!
//! It reaches the engine only through `rheo_reason::adapter`;
//! `tests/adapter_ratchet.rs` enforces that boundary.

pub mod census;
pub mod code_ts;
pub mod fold;
pub mod lexicon;
pub mod lookup;
pub mod oracle;

pub use code_ts::*;
pub use lexicon::*;
