//! Proof-carrying decision-table optimizer for pure finite conditions.
//!
//! The input is a finite table: classes, condition truth values, and the
//! reference output. The optimizer searches ordered lists and binary decision
//! trees, keeps only candidates that agree on every class and have no dead
//! branch, and minimizes unit condition evaluations. The proof is exhaustive
//! over the class set.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub name: String,
    pub output: String,
    pub values: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub conditions: Vec<String>,
    pub classes: Vec<Class>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableError {
    Empty,
    BadHeader,
    DuplicateCondition(String),
    BadRow(String),
    BadValue(String),
    DuplicateClass(String),
    NoClasses,
    MissingValue(String),
}

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty table"),
            Self::BadHeader => write!(f, "expected `conditions` header"),
            Self::DuplicateCondition(name) => write!(f, "duplicate condition `{name}`"),
            Self::BadRow(row) => write!(f, "bad table row: {row}"),
            Self::BadValue(value) => write!(f, "condition value must be 0 or 1, got `{value}`"),
            Self::DuplicateClass(name) => write!(f, "duplicate class `{name}`"),
            Self::NoClasses => write!(f, "table has no classes"),
            Self::MissingValue(name) => write!(f, "class `{name}` has missing values"),
        }
    }
}

impl Table {
    pub fn parse(input: &str) -> Result<Self, TableError> {
        let mut lines = input
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'));
        let header = lines.next().ok_or(TableError::Empty)?;
        let fields: Vec<&str> = header.split('\t').collect();
        if fields.len() < 2 || fields[0] != "conditions" {
            return Err(TableError::BadHeader);
        }
        let conditions: Vec<String> = fields[1..].iter().map(|name| name.to_string()).collect();
        let mut seen = BTreeSet::new();
        for condition in &conditions {
            if condition.is_empty() || !seen.insert(condition.clone()) {
                return Err(TableError::DuplicateCondition(condition.clone()));
            }
        }
        let mut classes = Vec::new();
        let mut class_names = BTreeSet::new();
        for line in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != conditions.len() + 2 {
                return Err(TableError::BadRow(line.to_string()));
            }
            let name = fields[0].to_string();
            if !class_names.insert(name.clone()) {
                return Err(TableError::DuplicateClass(name));
            }
            let output = fields[1].to_string();
            if output.is_empty() {
                return Err(TableError::BadRow(line.to_string()));
            }
            let mut values = BTreeMap::new();
            for (condition, value) in conditions.iter().zip(&fields[2..]) {
                let value = match *value {
                    "0" => false,
                    "1" => true,
                    other => return Err(TableError::BadValue(other.to_string())),
                };
                values.insert(condition.clone(), value);
            }
            classes.push(Class {
                name,
                output,
                values,
            });
        }
        if classes.is_empty() {
            return Err(TableError::NoClasses);
        }
        let table = Self {
            conditions,
            classes,
        };
        table.verify_complete()?;
        Ok(table)
    }

    pub fn verify_complete(&self) -> Result<(), TableError> {
        for class in &self.classes {
            for condition in &self.conditions {
                if !class.values.contains_key(condition) {
                    return Err(TableError::MissingValue(class.name.clone()));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tree {
    Leaf(String),
    Test(TreeNode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    pub condition: String,
    pub when_true: Box<Tree>,
    pub when_false: Box<Tree>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Ordered {
        order: Vec<String>,
        branches: BTreeMap<String, String>,
        default: String,
    },
    Tree(Tree),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Eval {
    pub output: String,
    pub checks: usize,
    pub path: String,
}

impl Decision {
    pub fn evaluate(&self, class: &Class) -> Eval {
        match self {
            Self::Ordered {
                order,
                branches,
                default,
            } => {
                for (index, condition) in order.iter().enumerate() {
                    if class.values[condition] {
                        return Eval {
                            output: branches[condition].clone(),
                            checks: index + 1,
                            path: condition.clone(),
                        };
                    }
                }
                Eval {
                    output: default.clone(),
                    checks: order.len(),
                    path: "default".to_string(),
                }
            }
            Self::Tree(tree) => evaluate_tree(tree, class, 0, ""),
        }
    }

    pub fn paths(&self) -> BTreeSet<String> {
        match self {
            Self::Ordered { order, .. } => order
                .iter()
                .cloned()
                .chain(std::iter::once("default".to_string()))
                .collect(),
            Self::Tree(tree) => tree_paths(tree, ""),
        }
    }

    pub fn render(&self) -> String {
        match self {
            Self::Ordered {
                order,
                branches,
                default,
            } => format!(
                "ordered[{}; default={default}]",
                order
                    .iter()
                    .map(|condition| format!("{condition}->{}", branches[condition]))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Tree(tree) => render_tree(tree),
        }
    }
}

fn evaluate_tree(tree: &Tree, class: &Class, depth: usize, path: &str) -> Eval {
    match tree {
        Tree::Leaf(output) => Eval {
            output: output.clone(),
            checks: depth,
            path: if path.is_empty() {
                "leaf".to_string()
            } else {
                path.to_string()
            },
        },
        Tree::Test(node) => {
            let value = class.values[&node.condition];
            let next_path = if path.is_empty() {
                format!("{}={}", node.condition, if value { "T" } else { "F" })
            } else {
                format!(
                    "{path}/{}={}",
                    node.condition,
                    if value { "T" } else { "F" }
                )
            };
            if value {
                evaluate_tree(&node.when_true, class, depth + 1, &next_path)
            } else {
                evaluate_tree(&node.when_false, class, depth + 1, &next_path)
            }
        }
    }
}

fn tree_paths(tree: &Tree, prefix: &str) -> BTreeSet<String> {
    match tree {
        Tree::Leaf(_) => std::iter::once(if prefix.is_empty() {
            "leaf".to_string()
        } else {
            prefix.to_string()
        })
        .collect(),
        Tree::Test(node) => {
            let next = |value: &str| {
                if prefix.is_empty() {
                    format!("{}={value}", node.condition)
                } else {
                    format!("{prefix}/{}={value}", node.condition)
                }
            };
            let mut paths = tree_paths(&node.when_true, &next("T"));
            paths.extend(tree_paths(&node.when_false, &next("F")));
            paths
        }
    }
}

fn render_tree(tree: &Tree) -> String {
    match tree {
        Tree::Leaf(output) => output.clone(),
        Tree::Test(node) => format!(
            "{}?({}:{})",
            node.condition,
            render_tree(&node.when_true),
            render_tree(&node.when_false)
        ),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofRow {
    pub class: String,
    pub expected: String,
    pub actual: String,
    pub checks: usize,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    pub rows: Vec<ProofRow>,
    pub total_checks: usize,
    pub max_checks: usize,
}

impl Proof {
    pub fn from_decision(table: &Table, decision: &Decision) -> Self {
        let mut rows = Vec::with_capacity(table.classes.len());
        let mut total_checks = 0;
        let mut max_checks = 0;
        for class in &table.classes {
            let eval = decision.evaluate(class);
            total_checks += eval.checks;
            max_checks = max_checks.max(eval.checks);
            rows.push(ProofRow {
                class: class.name.clone(),
                expected: class.output.clone(),
                actual: eval.output,
                checks: eval.checks,
                path: eval.path,
            });
        }
        Self {
            rows,
            total_checks,
            max_checks,
        }
    }

    pub fn verify(&self, table: &Table) -> Result<(), String> {
        if self.rows.len() != table.classes.len() {
            return Err("proof row count".to_string());
        }
        let mut sum = 0;
        for (row, class) in self.rows.iter().zip(&table.classes) {
            if row.class != class.name {
                return Err(format!(
                    "proof class order: {} vs {}",
                    row.class, class.name
                ));
            }
            if row.expected != class.output {
                return Err(format!("{}: expected {}", row.class, class.output));
            }
            if row.actual != row.expected {
                return Err(format!("{}: {} != {}", row.class, row.actual, row.expected));
            }
            sum += row.checks;
        }
        if sum != self.total_checks {
            return Err("proof total checks".to_string());
        }
        Ok(())
    }

    pub fn verify_decision(&self, table: &Table, decision: &Decision) -> Result<(), String> {
        self.verify(table)?;
        let expected: BTreeSet<String> = decision.paths();
        let actual: BTreeSet<String> = self.rows.iter().map(|row| row.path.clone()).collect();
        if expected != actual {
            return Err(format!(
                "dead or missing branch: expected {:?}, reached {:?}",
                expected, actual
            ));
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        let mut text = String::new();
        for row in &self.rows {
            text.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                row.class, row.expected, row.actual, row.checks, row.path
            ));
        }
        text
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub decision: Decision,
    pub proof: Proof,
    pub candidates: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub max_candidates: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            max_candidates: 1_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptimizeError {
    Incomplete(String),
    BoundExceeded,
    NoCandidate,
}

impl fmt::Display for OptimizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incomplete(reason) => write!(f, "incomplete table: {reason}"),
            Self::BoundExceeded => write!(f, "candidate search exceeded its bound"),
            Self::NoCandidate => write!(f, "no candidate agrees on every class"),
        }
    }
}

fn common_output(classes: &[&Class]) -> Option<String> {
    let first = classes.first()?.output.clone();
    if classes.iter().all(|class| class.output == first) {
        Some(first)
    } else {
        None
    }
}

fn consider(table: &Table, decision: Decision, visited: &mut usize, best: &mut Option<Candidate>) {
    *visited += 1;
    let proof = Proof::from_decision(table, &decision);
    if proof.verify_decision(table, &decision).is_err() {
        return;
    }
    let better = match best {
        None => true,
        Some(current) => {
            proof.total_checks < current.proof.total_checks
                || (proof.total_checks == current.proof.total_checks
                    && proof.max_checks < current.proof.max_checks)
                || (proof.total_checks == current.proof.total_checks
                    && proof.max_checks == current.proof.max_checks
                    && decision.render() < current.decision.render())
        }
    };
    if better {
        *best = Some(Candidate {
            decision,
            proof,
            candidates: 0,
        });
    }
}

fn permutations(items: &[String]) -> Vec<Vec<String>> {
    if items.is_empty() {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let mut rest = items.to_vec();
        rest.remove(index);
        for mut suffix in permutations(&rest) {
            let mut order = vec![item.clone()];
            order.append(&mut suffix);
            out.push(order);
        }
    }
    out
}

fn ordered_candidate(table: &Table, order: &[String]) -> Option<Decision> {
    let mut remaining: Vec<&Class> = table.classes.iter().collect();
    let mut branches = BTreeMap::new();
    for condition in order {
        let yes: Vec<&Class> = remaining
            .iter()
            .copied()
            .filter(|class| class.values[condition])
            .collect();
        if yes.is_empty() {
            return None;
        }
        let output = common_output(&yes)?;
        branches.insert(condition.clone(), output);
        remaining.retain(|class| !class.values[condition]);
    }
    if remaining.is_empty() {
        return None;
    }
    let default = common_output(&remaining)?;
    Some(Decision::Ordered {
        order: order.to_vec(),
        branches,
        default,
    })
}

fn build_trees(
    classes: &[&Class],
    remaining: &[String],
    visited: &mut usize,
    max_candidates: usize,
) -> Result<Vec<Tree>, OptimizeError> {
    if classes.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(output) = common_output(classes) {
        return Ok(vec![Tree::Leaf(output)]);
    }
    if remaining.is_empty() {
        return Ok(Vec::new());
    }
    let mut trees = Vec::new();
    for (index, condition) in remaining.iter().enumerate() {
        let yes: Vec<&Class> = classes
            .iter()
            .copied()
            .filter(|class| class.values[condition])
            .collect();
        let no: Vec<&Class> = classes
            .iter()
            .copied()
            .filter(|class| !class.values[condition])
            .collect();
        if yes.is_empty() || no.is_empty() {
            continue;
        }
        let mut rest = remaining.to_vec();
        rest.remove(index);
        let left = build_trees(&yes, &rest, visited, max_candidates)?;
        let right = build_trees(&no, &rest, visited, max_candidates)?;
        for when_true in &left {
            for when_false in &right {
                trees.push(Tree::Test(TreeNode {
                    condition: condition.clone(),
                    when_true: Box::new(when_true.clone()),
                    when_false: Box::new(when_false.clone()),
                }));
                if trees.len() + *visited > max_candidates {
                    return Err(OptimizeError::BoundExceeded);
                }
            }
        }
    }
    Ok(trees)
}

pub fn optimize(table: &Table, options: Options) -> Result<Candidate, OptimizeError> {
    table
        .verify_complete()
        .map_err(|error| OptimizeError::Incomplete(error.to_string()))?;
    let mut best: Option<Candidate> = None;
    let mut visited = 0usize;
    for order in permutations(&table.conditions) {
        if visited >= options.max_candidates {
            return Err(OptimizeError::BoundExceeded);
        }
        if let Some(decision) = ordered_candidate(table, &order) {
            consider(table, decision, &mut visited, &mut best);
        }
    }
    let classes: Vec<&Class> = table.classes.iter().collect();
    let trees = build_trees(
        &classes,
        &table.conditions,
        &mut visited,
        options.max_candidates,
    )?;
    for tree in trees {
        if visited >= options.max_candidates {
            return Err(OptimizeError::BoundExceeded);
        }
        consider(table, Decision::Tree(tree), &mut visited, &mut best);
    }
    let mut best = best.ok_or(OptimizeError::NoCandidate)?;
    best.candidates = visited;
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_parses_and_bad_headers_refuse() {
        let table =
            Table::parse("conditions\topen\na\topen_door\t1\nb\tclosed_door\t0\n").expect("table");
        assert_eq!(table.conditions.len(), 1);
        assert_eq!(table.classes.len(), 2);
        assert_eq!(table.classes[0].output, "open_door");
        assert!(Table::parse("nope\topen\n").is_err());
        assert!(Table::parse("conditions\topen\na\tout\t2\n").is_err());
    }
}
