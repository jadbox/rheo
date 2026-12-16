//! Offline candidate reader for `rheo-llm`.
//!
//! The reader is allowed to be fuzzy: WordNet lemmas/synonyms, VerbNet classes,
//! seed relation cues, and noun-phrase n-grams. It is not allowed to admit.
//! Every candidate goes through `rheo_reason::candidates::gate`.

pub mod ask_ledger;
pub mod branch;
pub mod cli;
pub mod chain;
pub mod closure;
pub mod contracts;
pub mod cues;
pub mod discourse;
pub mod domain;
pub mod exclusive;
pub mod field;
pub mod frame_pack;
pub mod functions;
pub mod graph;
pub mod index;
pub mod knowledge;
pub mod layout;
pub mod ops;

/// The value of a flag that takes one argument: the next token, with the
/// flag's own error, and the two-step index advance. One template, one row
/// per flag (the arm inversion), shared by the CLI and reader flag parsers.
pub fn flag_value(
    args: &[String],
    index: &mut usize,
    flag: &str,
    what: &str,
) -> Result<String, String> {
    let value = args
        .get(*index + 1)
        .ok_or_else(|| format!("`{flag}` requires {what}"))?
        .clone();
    *index += 2;
    Ok(value)
}
pub mod patterns;
pub mod plugin;
pub(crate) mod prose_filters;
pub mod prose_form;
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
