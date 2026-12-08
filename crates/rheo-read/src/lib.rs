//! Offline candidate reader for `rheo-llm`.
//!
//! The reader is allowed to be fuzzy: WordNet lemmas/synonyms, VerbNet classes,
//! seed relation cues, and noun-phrase n-grams. It is not allowed to admit.
//! Every candidate goes through `rheo_reason::candidates::gate`.

pub mod ask_ledger;
pub mod branch;
pub mod closure;
pub mod contracts;
pub mod cues;
pub mod domain;
pub mod exclusive;
pub mod field;
pub mod functions;
pub mod graph;
pub mod index;
pub mod knowledge;
pub mod layout;
pub mod ops;
pub mod patterns;
pub mod plugin;
pub(crate) mod prose_filters;
pub mod quantities;
pub mod query;
pub mod reader;
pub mod review;
pub mod schemas;
pub use rheo_reason::schema;
mod ledger;
pub mod oewn;
pub mod scope;
pub mod state;
pub mod states;
pub mod structure;
pub mod verbnet;
pub mod wordnet;
