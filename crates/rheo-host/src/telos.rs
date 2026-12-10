//! The telos ledger: what a function is for, in the whole.
//!
//! A body does not define its own telos. The contract is stated by the
//! witnesses (tests), the callers and the doc; the **role** is the function's
//! place in the call graph. The verdict then says whether the realization is
//! already minimal for that telos, whether a cheaper one is admitted, or
//! whether the fold is forbidden because it would delete the witness.
//!
//! The first role law is `differential_reference`: a function with no
//! production caller whose tests compare it, by an equality assertion, with the
//! **public** implementation. `mean_iou_reference` is the measured witness — the
//! same operation as the optimized `mean_iou`, and the wrong place to fold. In
//! the operation graph (public functions only) the public twin is the node with
//! a production caller; the measured site is a private helper, which the
//! optimizer's file scan sees.

use crate::docdrift::{OperationGraph, OperationNode};
use std::collections::BTreeMap;

/// A function's place in the whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Production,
    /// The slow side of a differential: its only callers are tests that
    /// compare it with a production implementation.
    Oracle,
    /// A program entry (`main`), never folded into a caller.
    Entry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DifferentialReference {
    /// The production implementation the witness compares against.
    pub compared_with: String,
    /// The test citation that performs the comparison.
    pub witness: String,
}

/// The bare name a citation line would spell: a method's owner is not part of
/// the call text (`Owner.method` is called as `.method(`).
fn bare(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Whether the line *compares* two results: an equality assertion or an
/// explicit equality. A call on the same line is not a comparison — `let x =
/// f(a, Path::new(...))` names `new` without comparing anything (measured: the
/// loose test reported 38 false oracles).
fn is_comparison(line: &str) -> bool {
    ["assert_eq!(", "assert_ne!(", "debug_assert_eq!(", "debug_assert_ne!("]
        .iter()
        .any(|marker| line.contains(marker))
        || line.contains(" == ")
        || line.contains(" != ")
}

/// Whether `line` calls `name`, at an identifier boundary. A plain substring
/// test is wrong: `edit_plan(` contains `plan(`, so a call to one function was
/// read as a call to its suffix (measured: 38 false oracles in one report).
fn calls(line: &str, name: &str) -> bool {
    let needle = format!("{name}(");
    let mut from = 0;
    while let Some(at) = line[from..].find(&needle) {
        let at = from + at;
        let before = line[..at].chars().next_back();
        if !before.is_some_and(|ch| ch.is_alphanumeric() || ch == '_') {
            return true;
        }
        from = at + 1;
    }
    false
}

/// The differential reference, when the evidence is exactly that: no production
/// caller, at least one test, and every test call is an equality assertion that
/// also calls the public implementation. `None` for any other shape (a
/// test-only helper, a function with a production caller, a test that merely
/// calls it, a name that is a suffix of another).
pub fn differential_reference(
    op: &OperationNode,
    graph: &OperationGraph,
) -> Option<DifferentialReference> {
    // A public function is API, never a reference; a test-only public function
    // is unused API, not an oracle (the measured 38 false positives were all
    // public). The reference is a private helper.
    if op.public || !op.callers.is_empty() || op.tests.is_empty() || op.name.is_empty() {
        return None;
    }
    let name = bare(&op.name);
    if name.len() < 3 {
        return None;
    }
    let mut compared = None;
    for test in &op.tests {
        if !is_comparison(&test.detail) || !calls(&test.detail, name) {
            return None;
        }
        let twin = graph.operations.iter().find(|other| {
            let other_name = bare(&other.name);
            other.name != op.name
                && other_name.len() >= 3
                && (other.public || !other.callers.is_empty())
                && calls(&test.detail, other_name)
        })?;
        compared = Some((bare(&twin.name).to_string(), test.cite.clone()));
    }
    let (compared_with, witness) = compared?;
    Some(DifferentialReference {
        compared_with,
        witness,
    })
}

/// The function's role: oracle and entry are read from the whole; everything
/// else is production (a seam/planned-deletion role is a later slice).
pub fn role(op: &OperationNode, graph: &OperationGraph) -> Role {
    if differential_reference(op, graph).is_some() {
        return Role::Oracle;
    }
    if op.name == "main" {
        return Role::Entry;
    }
    Role::Production
}

/// What the whole says about one function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A two-sided proof with an exact caller and a test.
    Judged,
    /// Proved, independent of the body, but missing a context edge.
    Independent,
    /// Proved only by restating the body.
    Echo,
    /// Two mirrors disagree (the contract finding).
    Contradicted,
    /// A differential reference: do not fold.
    OracleRefused,
    /// A contract the engine will not read.
    Refused,
    /// No checkable contract: not a failure, a gap.
    Silent,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Judged => "judged",
            Status::Independent => "independent",
            Status::Echo => "echo",
            Status::Contradicted => "contradicted",
            Status::OracleRefused => "oracle-refused",
            Status::Refused => "refused",
            Status::Silent => "silent",
        }
    }
}

/// The status of one row. `OracleRefused` outranks the contract classes: the
/// role is a fact about the place, not about the doc.
pub fn status(op: &OperationNode, graph: &OperationGraph) -> Status {
    if differential_reference(op, graph).is_some() {
        return Status::OracleRefused;
    }
    let Some(contract) = &op.contract else {
        return Status::Silent;
    };
    match contract.verdict {
        "refused" => Status::Refused,
        "violated" => Status::Contradicted,
        _ if contract.law == "echo" => Status::Echo,
        _ if op.edges_exact && !op.callers.is_empty() && !op.tests.is_empty() => Status::Judged,
        _ => Status::Independent,
    }
}

/// The partition over every function row, with a citation per row.
#[derive(Debug, Clone, Default)]
pub struct Partition {
    pub counts: BTreeMap<&'static str, usize>,
    pub total: usize,
    /// `(status label, file::name)` for every row; the full publication.
    pub rows: Vec<(&'static str, String)>,
}

impl Partition {
    pub fn count(&self, status: Status) -> usize {
        self.counts.get(status.label()).copied().unwrap_or(0)
    }
}

/// Every function row gets a status and a citation; module nodes are omitted.
pub fn partition(graph: &OperationGraph) -> Partition {
    let mut partition = Partition::default();
    for op in &graph.operations {
        if op.name.is_empty() {
            continue;
        }
        let status = status(op, graph);
        *partition
            .counts
            .entry(status.label())
            .or_default() += 1;
        partition.total += 1;
        partition
            .rows
            .push((status.label(), format!("{}::{}", op.file, op.name)));
    }
    partition
}

/// The telos verdict for one function, with the realization when a cheaper
/// one is admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Already minimal for its telos.
    Canonical,
    /// A cheaper realization passes the witnesses; name it.
    Suboptimal(String),
    /// The fold would delete the witness; cite both sides.
    OracleRefused(DifferentialReference),
    /// No telos is stated: `Unknown`, never "bad".
    Unfounded,
    /// Two mirrors disagree; cite the law.
    Contradicted(String),
    /// Not a telos verdict (echo/independent/refused): name the reason.
    Undecided(&'static str),
}

/// Classify one function. `chosen` is the realization `feature::choose`
/// selected, when the caller ran it; `None` means no cheaper candidate was
/// offered. The function itself never invents a candidate.
pub fn classify(
    op: &OperationNode,
    graph: &OperationGraph,
    chosen: Option<&str>,
) -> Verdict {
    if let Some(reference) = differential_reference(op, graph) {
        return Verdict::OracleRefused(reference);
    }
    match status(op, graph) {
        Status::Contradicted => Verdict::Contradicted(
            op.contract
                .as_ref()
                .map(|contract| contract.law.clone())
                .unwrap_or_default(),
        ),
        Status::Silent => Verdict::Unfounded,
        Status::Judged => match chosen {
            Some(name) => Verdict::Suboptimal(name.to_string()),
            None => Verdict::Canonical,
        },
        other => Verdict::Undecided(other.label()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docdrift::{ImpactCitation, OperationContract};

    fn cite(kind: &'static str, cite: &str, detail: &str) -> ImpactCitation {
        ImpactCitation {
            kind,
            cite: cite.to_string(),
            detail: detail.to_string(),
        }
    }

    fn node(name: &str, file: &str) -> OperationNode {
        OperationNode {
            name: name.to_string(),
            file: file.to_string(),
            ..Default::default()
        }
    }

    fn proved(law: &str) -> OperationContract {
        OperationContract {
            verdict: "proved",
            doc: "doc.rs:1".to_string(),
            body: "body.rs:2".to_string(),
            law: law.to_string(),
        }
    }

    fn judged(op: &mut OperationNode) {
        op.contract = Some(proved("guard"));
        op.edges_exact = true;
        op.callers = vec![cite("call", "src/lib.rs:3", "let x = f(y);")];
        op.tests = vec![cite("test", "tests/t.rs:4", "assert!(f(y));")];
    }

    /// The measured case: a slow reference compared with the optimized
    /// implementation, called from tests only.
    #[test]
    fn a_test_only_reference_compared_with_production_is_an_oracle() {
        let mut reference = node("mean_iou_reference", "metrics.rs");
        reference.tests = vec![cite(
            "test",
            "metrics.rs:1716",
            "assert_eq!(mean_iou(&a, &b, classes), mean_iou_reference(&a, &b, classes));",
        )];
        let mut production = node("mean_iou", "metrics.rs");
        production.callers = vec![cite("call", "lib.rs:9", "mean_iou(a, b, c)")];
        let graph = OperationGraph {
            operations: vec![reference.clone(), production],
        };
        let receipt = differential_reference(&reference, &graph).expect("the oracle");
        assert_eq!(receipt.compared_with, "mean_iou");
        assert_eq!(receipt.witness, "metrics.rs:1716");
        assert_eq!(role(&reference, &graph), Role::Oracle);
        assert_eq!(status(&reference, &graph), Status::OracleRefused);
        assert_eq!(
            classify(&reference, &graph, Some("histogram")),
            Verdict::OracleRefused(receipt)
        );
    }

    /// A call to `edit_plan(` is not a call to `plan(`: the boundary is the
    /// difference between 38 reported oracles and none.
    #[test]
    fn a_name_suffix_is_not_a_call() {
        let mut plan = node("plan", "a.rs");
        plan.callers = vec![cite("call", "b.rs:1", "plan(x)")];
        let mut edit_plan = node("edit_plan", "a.rs");
        edit_plan.tests = vec![cite(
            "test",
            "a.rs:90",
            "assert!(edit_plan(x).is_some());",
        )];
        // A call in a `let` is not a comparison, even when a production `new`
        // is called in its arguments.
        let mut construct = node("extract_constants", "a.rs");
        construct.tests = vec![cite(
            "test",
            "a.rs:91",
            "let items = extract_constants(source, Path::new(\"lib.rs\"));",
        )];
        let mut new = node("new", "a.rs");
        new.callers = vec![cite("call", "b.rs:2", "new()")];
        let graph = OperationGraph {
            operations: vec![plan, edit_plan.clone(), construct.clone(), new],
        };
        assert!(differential_reference(&edit_plan, &graph).is_none());
        assert!(differential_reference(&construct, &graph).is_none());
        assert!(calls("let p = plan(x);", "plan"));
        assert!(!calls("let p = edit_plan(x);", "plan"));
        assert!(calls("p.plan(x)", "plan"));
    }

    /// A public function is API, even when only tests call it. This is the
    /// measured 38-row false positive: `edit_plan` is not a reference for
    /// `plan` merely because its test compares them.
    #[test]
    fn a_public_function_is_not_a_reference() {
        let mut edit_plan = node("edit_plan", "a.rs");
        edit_plan.public = true;
        edit_plan.tests = vec![cite(
            "test",
            "a.rs:90",
            "assert_eq!(edit_plan(x), plan(x));",
        )];
        let mut plan = node("plan", "a.rs");
        plan.public = true;
        let graph = OperationGraph {
            operations: vec![edit_plan.clone(), plan],
        };
        assert!(differential_reference(&edit_plan, &graph).is_none());
        assert_eq!(role(&edit_plan, &graph), Role::Production);
    }

    #[test]
    fn a_test_only_helper_without_a_production_twin_is_not_an_oracle() {
        let mut helper = node("fixture", "tests.rs");
        helper.tests = vec![cite("test", "tests.rs:5", "let x = fixture(2);")];
        let graph = OperationGraph {
            operations: vec![helper.clone()],
        };
        assert!(differential_reference(&helper, &graph).is_none());
        assert_eq!(role(&helper, &graph), Role::Production);
    }

    #[test]
    fn a_function_with_a_production_caller_is_not_an_oracle() {
        let mut used = node("parse", "src.rs");
        used.callers = vec![cite("call", "main.rs:3", "parse(x)")];
        used.tests = vec![cite(
            "test",
            "tests.rs:9",
            "assert_eq!(parse(x), reference(x));",
        )];
        let mut reference = node("reference", "tests.rs");
        reference.tests = vec![cite("test", "tests.rs:9", "assert_eq!(parse(x), reference(x));")];
        let graph = OperationGraph {
            operations: vec![used.clone(), reference],
        };
        assert!(differential_reference(&used, &graph).is_none());
    }

    /// The four kinds the discernment gate labels, at precision 1.00.
    #[test]
    fn the_four_kinds_are_labelled_exactly() {
        // canonical: judged, no cheaper realization offered.
        let mut canonical = node("canonical", "a.rs");
        judged(&mut canonical);
        // suboptimal: judged, a cheaper realization passes the witnesses.
        let mut suboptimal = node("suboptimal", "a.rs");
        judged(&mut suboptimal);
        // oracle: the reference of a differential.
        let mut oracle = node("slow_reference", "a.rs");
        oracle.tests = vec![cite(
            "test",
            "a.rs:40",
            "assert_eq!(fast(&x), slow_reference(&x));",
        )];
        let mut fast = node("fast", "a.rs");
        fast.callers = vec![cite("call", "b.rs:1", "fast(x)")];
        // unfounded: no doc, no witness.
        let unfounded = node("mystery", "a.rs");
        let graph = OperationGraph {
            operations: vec![
                canonical.clone(),
                suboptimal.clone(),
                oracle.clone(),
                fast,
                unfounded.clone(),
            ],
        };
        let labelled = [
            (classify(&canonical, &graph, None), "canonical"),
            (
                classify(&suboptimal, &graph, Some("histogram")),
                "suboptimal",
            ),
            (classify(&oracle, &graph, None), "oracle-refused"),
            (classify(&unfounded, &graph, None), "unfounded"),
        ];
        let mut right = 0usize;
        for (verdict, want) in &labelled {
            let got = match verdict {
                Verdict::Canonical => "canonical",
                Verdict::Suboptimal(_) => "suboptimal",
                Verdict::OracleRefused(_) => "oracle-refused",
                Verdict::Unfounded => "unfounded",
                _ => "other",
            };
            if got == *want {
                right += 1;
            }
        }
        let precision = right as f64 / labelled.len() as f64;
        assert_eq!(precision, 1.0, "{labelled:?}");
        assert_eq!(partition(&graph).total, 5);
        assert_eq!(partition(&graph).count(Status::OracleRefused), 1);
    }
}
