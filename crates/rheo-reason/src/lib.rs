//! Rheo-Reason: exact, provenance-native reasoning over a discourse complex.
//!
//! This is the engine crate. The `rheo-llm` binary is the translator and
//! interface over the same ledger.
//!
//! The core is a function-free Datalog engine with a proof DAG, discourse
//! spans, and a three-level provenance tier. The geometric Clifford bridge was
//! measured and deleted (R5); the symbolic path is the engine. The translator
//! (`translator`) is a separate, lexicon-driven interface; it never changes the
//! reasoner's semantics.
//!
//! The crate depends on `rheo-algebra` by path (the dzog3d workspace owns it).
//! It does not depend on `rheo-dzog`, `rheo-dzog-render`, or any GPU crate.

pub mod abduction;
pub mod adapter;
pub mod algebra;
pub mod aliases;
pub mod anti_unify;
pub mod argument;
pub mod arm_table;
pub mod behavior;
pub mod block;
pub mod candidates;
pub mod canonical;
pub mod cegis;
pub mod clause;
pub mod code_eval;
pub mod code_phrase;
pub mod code_source;
pub mod compaction;
pub mod complex;
pub mod compose;
pub mod contact;
pub mod context;
pub mod contract;
pub mod contract_py;
pub mod contract_ts;
pub mod core_ir;
pub mod cross_ledger;
pub mod cross_order;
pub mod cut_certificate;
pub mod directives;
pub mod domain_pack;
pub mod dry_run;
pub mod effect;
pub mod egraph;
pub mod envelope;
pub mod error;
pub mod evidence;
pub mod factoring;
pub mod feature;
pub mod federation;
pub mod field;
pub mod field_views;
pub mod first_order;
pub mod fold;
pub mod form;
pub mod form_document;
pub mod form_guide;
pub mod form_phrase;
pub mod form_spec;
pub mod form_style;
pub mod generator;
pub mod higher_form;
pub mod holomovement;
pub mod induction;
pub mod inquiry;
pub mod interference;
mod join;
pub mod json;
pub mod justlogic;
pub mod kinetic;
pub mod law_pack;
pub mod learned;
pub mod license;
pub mod line;
pub mod local_frame;
pub mod logic_question;
pub mod measure;
pub mod mirror;
pub mod naming;
pub mod optimize;
pub mod oracle;
pub mod order;
pub mod order_plan;
mod overlay;
pub mod plan;
pub mod presentation;
pub mod program_plan;
pub mod project_complex;
pub mod proof;
pub mod proofwriter;
pub mod propose;
pub mod propositional;
pub mod prose;
pub mod prose_plan;
pub mod reader_cert;
pub mod reading;
pub mod realize;
pub mod reason;
pub mod reference;
pub mod refine;
pub mod requirements;
pub mod retrieval;
pub mod rheom;
pub mod rule_lgg;
pub mod schema;
pub mod sentence;
pub mod sequence;
pub mod signature;
pub mod simplify;
pub mod spatial;
pub mod spec;
pub mod subtlety;
pub mod support;
pub mod syntax;
pub mod synth_body;
pub mod synthesis;
pub mod table;
pub mod template;
pub mod term;
pub mod test_contract;
pub mod text_oracle;
pub mod trace;
pub mod transform_field;
pub mod translator;
pub mod typo;
pub mod whatif_shape;

pub use abduction::{Abduction, PROBE_SAMPLES, Probe, abduce, abduce_set, probe_associativity};
pub use aliases::TermAliases;
pub use canonical::{GroundAtom, fnv1a64, ground};
pub use compaction::CanonicalRule;
pub use complex::{Complex, Contradiction, FactSupport, Tier};
pub use error::EngineError;
pub use evidence::{Ledger, Observation, RulePack, RuleVerifier, Step};
pub use factoring::{Factorization, factor, rederive};
pub use proof::{NodeId, ProofGraph, ProofNode, Support};
pub use propose::RuleProposal;
pub use reason::{
    Answer, BranchDelta, BranchView, Compaction, Knowledge, Propagation, QueryMatch, Retraction,
    Stats, evaluate, evaluate_owned, evaluate_owned_with, evaluate_owned_with_plan, evaluate_with,
    evaluate_with_plan, strata,
};
pub use simplify::{
    MinimalProgramReport, RuleClassification, RuleCounts, RuleState, SimplifyReport,
    minimal_for_query, simplify_program,
};
pub use syntax::{
    Alias, Atom, ClosedDecl, Fact, Interval, ParseError, PredDecl, Program, Rule, Span, Term,
    ValidFact, parse_atom, parse_program,
};

/// The shared algebra tolerance. Kept as a compile-time link check: the
/// reasoner reads the same `rheo-algebra` crate the engine does.
pub const SHARED_EPS: f32 = rheo_algebra::EPS;

#[cfg(test)]
mod tests {
    #[test]
    fn shares_the_engine_algebra() {
        assert_eq!(super::SHARED_EPS, 1.0e-5);
        let mut graph = rheo_algebra::Adjacency::new(2);
        graph.add_edge(0, 1).unwrap();
        assert_eq!(graph.component_count(), 1);
    }
}
