//! Reader ledger → reasoner branch.
//!
//! The reader's admitted events are already ground atoms (`event`,
//! `event_kind`, `event_role`, ...). This bridge parses that program, retracts
//! one ground atom in a `BranchDelta`, and answers a ground query on the base
//! and the branch. The branch serializes to `.rheom`, so `check` verifies it
//! without re-running the closure.

use crate::graph::GraphReport;
use rheo_reason::{
    Answer, BranchDelta, GroundAtom, Knowledge, evaluate, parse_atom, parse_program,
};
use std::fmt;

#[derive(Debug, Clone)]
pub struct BranchReport {
    pub assumption: String,
    pub query: String,
    pub before: String,
    pub after: String,
    pub changed: bool,
    pub state_hash: String,
    /// The branch snapshot; `Knowledge::from_rheom` verifies it on parse.
    pub certificate: String,
}

impl fmt::Display for BranchReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "assumption: {}", self.assumption)?;
        writeln!(formatter, "query: {}", self.query)?;
        writeln!(formatter, "before: {}", self.before)?;
        writeln!(formatter, "after: {}", self.after)?;
        writeln!(formatter, "changed: {}", self.changed)?;
        writeln!(formatter, "branch: {}", self.state_hash)?;
        write!(formatter, "certificate: {} bytes", self.certificate.len())
    }
}

/// Retract one ground atom from the ledger and answer a ground query on the
/// branch. A variable in either atom refuses: the branch is over ground facts.
pub fn branch_graph(
    graph: &GraphReport,
    retract: &str,
    query: &str,
) -> Result<BranchReport, String> {
    let program =
        parse_program(&graph.to_program()).map_err(|error| format!("ledger program: {error}"))?;
    let base = evaluate(&program).map_err(|error| format!("ledger: {error}"))?;
    let retract_atom = ground_atom(retract)?;
    let query_atom = ground_atom(query)?;
    let before = base.answer(&query_atom);
    let branch = base
        .branch(&BranchDelta::new().retract(retract_atom))
        .map_err(|error| format!("branch: {error}"))?;
    let after = branch.answer(&query_atom);
    let before = status(&before);
    let after = status(&after);
    Ok(BranchReport {
        assumption: retract.to_string(),
        query: query.to_string(),
        changed: before != after,
        before,
        after,
        state_hash: format!("{:016x}", branch.state_hash()),
        certificate: branch
            .to_rheom()
            .map_err(|error| format!("certificate: {error}"))?,
    })
}

/// The branch snapshot, for a caller that wants the `Knowledge` rather than
/// the bytes. Verification happens on parse.
pub fn branch_knowledge(graph: &GraphReport, retract: &str) -> Result<Knowledge, String> {
    let program =
        parse_program(&graph.to_program()).map_err(|error| format!("ledger program: {error}"))?;
    let base = evaluate(&program).map_err(|error| format!("ledger: {error}"))?;
    let retract_atom = ground_atom(retract)?;
    base.branch(&BranchDelta::new().retract(retract_atom))
        .map_err(|error| format!("branch: {error}"))
}

fn ground_atom(text: &str) -> Result<GroundAtom, String> {
    let atom = parse_atom(text).map_err(|error| format!("`{text}`: {error}"))?;
    if atom.args.iter().any(|arg| arg.is_var()) {
        return Err(format!(
            "`{text}` is not ground; name constants, not variables"
        ));
    }
    Ok(GroundAtom {
        pred: atom.pred,
        args: atom.args.iter().map(|arg| arg.name().to_string()).collect(),
        negated: atom.negated,
    })
}

fn status(answer: &Answer) -> String {
    match answer {
        Answer::Proven { tier, .. } => format!("proven:{tier:?}"),
        Answer::Unknown { .. } => "unknown".to_string(),
        Answer::Contradiction { .. } => "contradiction".to_string(),
    }
}
