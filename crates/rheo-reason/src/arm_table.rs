//! Arm inversion: a dispatch ladder as one operation law and a finite row table.
//!
//! A `match` whose arms repeat one template is a table written as code. The
//! adapter reads the arm spellings; `enfold` proves the arms are one `CoreIR`
//! template with a row per arm, refuses a duplicate key, and reports the
//! distinction quotient the fold removes (rule 239):
//!
//! ```text
//! delta_r_dist_bps = ((arms - 1) - params) * 10_000 / arms
//! ```
//!
//! The engine owns the law and the table; the adapter owns the Rust spelling
//! of a row (a `clone`, a `push`, a `PathBuf::from`). A row is an operation
//! term, not a literal mapping: a table of distinct literals is not a fold.

use crate::anti_unify::{ArmCluster, cluster_arms};
use crate::core_ir::CoreIR;
use std::collections::BTreeSet;

/// What changes between sibling arms: the match pattern, the place the value
/// binds, and the error's object. The collection and the cursor are structural
/// and shared by the whole cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmRow {
    pub flag: String,
    pub target: String,
    pub what: String,
}

impl ArmRow {
    /// The arm as one operation: `value_flag(coll, index, flag, target, what)`.
    pub fn term(&self, coll: &str, index: &str) -> CoreIR {
        CoreIR::app(
            "value_flag",
            vec![
                CoreIR::lit(coll),
                CoreIR::lit(index),
                CoreIR::lit(self.flag.clone()),
                CoreIR::lit(self.target.clone()),
                CoreIR::lit(self.what.clone()),
            ],
        )
    }
}

/// A proven cluster: one template and the rows that specialize it.
#[derive(Debug, Clone)]
pub struct ArmTable {
    pub coll: String,
    pub index: String,
    pub cluster: ArmCluster,
    pub rows: Vec<ArmRow>,
}

/// Enfold sibling arms. The rows must be at least two, have distinct patterns
/// (a shadowed arm is not a table), and share one `CoreIR` template. A
/// heterogeneous set refuses: there is no one operation to name.
pub fn enfold(coll: &str, index: &str, rows: Vec<ArmRow>) -> Option<ArmTable> {
    if rows.len() < 2 {
        return None;
    }
    let mut seen = BTreeSet::new();
    for row in &rows {
        if !seen.insert(row.flag.as_str()) {
            return None;
        }
    }
    let terms: Vec<CoreIR> = rows.iter().map(|row| row.term(coll, index)).collect();
    let cluster = cluster_arms(&terms)?;
    let delta = ((rows.len() as i64 - 1) - 2) * 10_000 / rows.len() as i64;
    if delta < 0 {
        return None;
    }
    Some(ArmTable {
        coll: coll.to_string(),
        index: index.to_string(),
        cluster,
        rows,
    })
}

impl ArmTable {
    pub fn arms(&self) -> usize {
        self.rows.len()
    }

    /// The duplicate bodies the fold removes (`arms - 1`) minus the parameters
    /// it adds. Flag and object are the two distinctions; the collection, the
    /// cursor, and the target place are structural.
    pub fn delta_r_dist_bps(&self) -> i64 {
        let arms = self.arms() as i64;
        let params = 2i64;
        ((arms - 1) - params) * 10_000 / arms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(flag: &str, target: &str, what: &str) -> ArmRow {
        ArmRow {
            flag: flag.to_string(),
            target: target.to_string(),
            what: what.to_string(),
        }
    }

    #[test]
    fn a_cluster_is_one_template_and_a_distinct_row_table() {
        let table = enfold(
            "args",
            "index",
            vec![
                row("--repro", "repro", "a command"),
                row("--session", "session", "an id"),
                row("--symptom", "symptom", "text"),
                row("--lsp", "lsp", "a mode"),
            ],
        )
        .expect("one template");
        assert_eq!(table.arms(), 4);
        assert_eq!(table.delta_r_dist_bps(), 2500);
        for (row, subst) in table.rows.iter().zip(&table.cluster.rows) {
            let term = row.term("args", "index");
            let specialized = crate::anti_unify::apply(&table.cluster.template, subst);
            assert_eq!(specialized.key(), term.key());
        }
    }

    #[test]
    fn a_shadowed_flag_is_not_a_table() {
        let rows = vec![row("--x", "a", "a path"), row("--x", "b", "a path")];
        assert!(enfold("args", "index", rows).is_none());
    }

    #[test]
    fn a_single_arm_is_not_a_fold() {
        assert!(enfold("args", "index", vec![row("--x", "a", "a path")]).is_none());
    }
}
