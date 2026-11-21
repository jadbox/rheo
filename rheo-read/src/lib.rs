//! Offline candidate reader for `rheo-llm`.
//!
//! The reader is allowed to be fuzzy: WordNet lemmas/synonyms, VerbNet classes,
//! seed relation cues, and noun-phrase n-grams. It is not allowed to admit.
//! Every candidate goes through `rheo_reason::candidates::gate`.

pub mod reader;
pub mod verbnet;
pub mod wordnet;
