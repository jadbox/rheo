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

/// The operation an arm row spells. A text row binds the next token; a number
/// row parses it, refuses zero, and binds the parsed value. The kinds are a
/// closed table: a spell outside it is a named refusal, never a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArmKind {
    Text,
    Number,
}

/// What changes between sibling arms: the match pattern, the place the value
/// binds, and the error message. A number row also carries the parse/zero
/// message. The collection and the cursor are structural and shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmRow {
    pub kind: ArmKind,
    pub flag: String,
    pub target: String,
    pub message: String,
    pub positive: Option<String>,
}

impl ArmRow {
    pub fn text(
        flag: impl Into<String>,
        target: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind: ArmKind::Text,
            flag: flag.into(),
            target: target.into(),
            message: message.into(),
            positive: None,
        }
    }

    pub fn number(
        flag: impl Into<String>,
        target: impl Into<String>,
        message: impl Into<String>,
        positive: impl Into<String>,
    ) -> Self {
        Self {
            kind: ArmKind::Number,
            flag: flag.into(),
            target: target.into(),
            message: message.into(),
            positive: Some(positive.into()),
        }
    }

    /// The operation parameters the fold adds: the error message for a text
    /// row; the missing and positive messages for a number row. The flag is
    /// the match key and the target is the binding site, not parameters.
    pub fn params(&self) -> i64 {
        match self.kind {
            ArmKind::Text => 1,
            ArmKind::Number => 2,
        }
    }

    /// The arm as one operation term.
    pub fn term(&self, coll: &str, index: &str) -> CoreIR {
        let mut args = vec![
            CoreIR::lit(coll),
            CoreIR::lit(index),
            CoreIR::lit(self.flag.clone()),
            CoreIR::lit(self.target.clone()),
            CoreIR::lit(self.message.clone()),
        ];
        if let Some(positive) = &self.positive {
            args.push(CoreIR::lit(positive.clone()));
        }
        let op = match self.kind {
            ArmKind::Text => "value_flag",
            ArmKind::Number => "number_flag",
        };
        CoreIR::app(op, args)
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
/// Returns the value when `!(rows.len() < 2)`, or `None` otherwise.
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
    let kind = rows.first()?.kind;
    if rows.iter().any(|row| row.kind != kind) {
        return None;
    }
    let terms: Vec<CoreIR> = rows.iter().map(|row| row.term(coll, index)).collect();
    let cluster = cluster_arms(&terms)?;
    let params = rows[0].params();
    let delta = ((rows.len() as i64 - 1) - params) * 10_000 / rows.len() as i64;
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
        let params = self.rows.first().map(ArmRow::params).unwrap_or(2);
        ((arms - 1) - params) * 10_000 / arms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(flag: &str, target: &str, what: &str) -> ArmRow {
        ArmRow::text(flag, target, what)
    }

    fn number(flag: &str, target: &str, what: &str, positive: &str) -> ArmRow {
        ArmRow::number(flag, target, what, positive)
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
        assert_eq!(table.delta_r_dist_bps(), 5000);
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

    #[test]
    fn a_number_cluster_is_a_break_even_table_of_four() {
        let table = enfold(
            "args",
            "index",
            vec![
                number("--limit", "limit", "a number", "a positive number"),
                number(
                    "--through-page",
                    "through_page",
                    "a page number",
                    "a positive number",
                ),
                number("--as-of", "as_of", "a page number", "a positive number"),
                number("--top", "top", "a number", "a positive number"),
            ],
        )
        .expect("one template");
        assert_eq!(table.arms(), 4);
        assert_eq!(table.delta_r_dist_bps(), 2500);
        let mixed = enfold(
            "args",
            "index",
            vec![
                row("--a", "a", "a path"),
                row("--b", "b", "a path"),
                number("--c", "c", "a number", "a positive number"),
            ],
        );
        assert!(
            mixed.is_none(),
            "a text and a number row are two operations"
        );
    }

    #[test]
    fn a_three_arm_number_cluster_is_break_even() {
        let rows = vec![
            number("--a", "a", "a number", "a positive number"),
            number("--b", "b", "a number", "a positive number"),
            number("--c", "c", "a number", "a positive number"),
        ];
        let table = enfold("args", "index", rows).expect("break-even is admitted");
        assert_eq!(table.delta_r_dist_bps(), 0);
    }
}
