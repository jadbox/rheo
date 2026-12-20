//! Explicit projections of the remaining semantic IRs onto one [`Field`].
//!
//! `Spec`/`Effect`, `CoreIR`, the Datalog `Complex`, `ProofGraph`, and a
//! first-order `Outcome` do not keep private truth stores in the field view:
//! each lowers to content-addressed [`Cell`]s with its source support, and an
//! aggregate field can absorb all projections, replay its movement, and change
//! digest on retraction.

use crate::complex::Complex;
use crate::core_ir::{Atom as CoreAtom, CoreIR, Node};
use crate::field::{Cell, CellSpan, Field, Polarity};
use crate::first_order::Outcome;
use crate::proof::{ProofGraph, Support as ProofSupport};
use crate::spec::{Effect, Spec};
use std::collections::BTreeSet;

fn support_cell(
    path: Vec<String>,
    label: impl Into<String>,
    law: &str,
    contact: bool,
    span: Option<CellSpan>,
) -> Cell {
    let mut cell = Cell::new(path, label).with_contact(contact).with_law(law);
    if let Some(span) = span {
        cell.support.spans.push(span);
    }
    cell
}

fn effect_cells(effect: &Effect, index: usize) -> Vec<Cell> {
    let polarity = if effect.kind == "negation" || effect.kind.starts_with("negated_") {
        Polarity::Negative
    } else {
        Polarity::Positive
    };
    let span = CellSpan::new(effect.span.source.clone(), effect.span.line);
    let fields = [
        ("kind", effect.kind.to_string()),
        ("subject", effect.subject.clone()),
        ("relation", effect.relation.clone()),
        ("object", effect.object.clone()),
        ("declaration", effect.declaration.clone()),
        ("form", effect.form.clone()),
        ("binders", effect.binders.clone()),
    ];
    fields
        .into_iter()
        .map(|(field, value)| {
            support_cell(
                vec!["effect".to_string(), index.to_string(), field.to_string()],
                value,
                "spec:effect",
                true,
                Some(span.clone()),
            )
            .with_polarity(polarity)
        })
        .collect()
}

/// Project one `Spec` onto effect/claim cells. Effect paths match the
/// first-order formula projection, so prose and code claims share one carrier.
pub fn project_spec(spec: &Spec, field: &mut Field) {
    let span = spec
        .effects
        .first()
        .map(|effect| CellSpan::new(effect.span.source.clone(), effect.span.line));
    field.observe(support_cell(
        vec!["spec".to_string(), "claim".to_string()],
        spec.claim.clone(),
        "spec:claim",
        false,
        span.clone(),
    ));
    for (index, effect) in spec.effects.iter().enumerate() {
        for cell in effect_cells(effect, index) {
            field.observe(cell);
        }
    }
}

pub fn spec_field(spec: &Spec) -> Field {
    let mut field = Field::new();
    project_spec(spec, &mut field);
    field
}

/// Project prose to a `Spec` after applying admitted learned rewrite laws from
/// `law_field`. No law is applied unless its cell is in the field.
pub fn project_prose_with_learned(
    label: &str,
    text: &str,
    law_field: &Field,
) -> Result<Spec, String> {
    let rewritten = crate::local_frame::apply_learned_rewrites(text, law_field)
        .unwrap_or_else(|| text.to_string());
    crate::spec::project_prose(label, &rewritten)
}

fn core_span(core: &CoreIR) -> Option<CellSpan> {
    core.span
        .as_ref()
        .map(|span| CellSpan::new(span.source.clone(), span.line))
}

fn core_visit(core: &CoreIR, path: Vec<String>, field: &mut Field) {
    let (kind, children): (String, Vec<CoreIR>) = match &core.node {
        Node::Atom(atom) => (
            match atom {
                CoreAtom::Lit(text) => format!("atom:lit:{text}"),
                CoreAtom::Var(name) => format!("atom:var:{name}"),
                CoreAtom::Place(name) => format!("atom:place:{name}"),
            },
            Vec::new(),
        ),
        Node::App { op, args } => (format!("app:{op}"), args.clone()),
        Node::Let { name, value, body } => (
            format!("let:{name}"),
            vec![(**value).clone(), (**body).clone()],
        ),
        Node::Branch { guard, then, other } => (
            "branch".to_string(),
            vec![(**guard).clone(), (**then).clone(), (**other).clone()],
        ),
        Node::Fold(fold) => {
            let mut items = Vec::new();
            if let Some(init) = &fold.init {
                items.push((**init).clone());
            }
            items.push((*fold.source).clone());
            items.extend(fold.params.iter().cloned());
            if let Some(guard) = &fold.guard {
                items.push((**guard).clone());
            }
            (format!("fold:{}", fold.step), items)
        }
        Node::Loop(lp) => {
            let mut items = vec![(*lp.header).clone(), (*lp.body).clone()];
            if let Some(completion) = &lp.completion {
                items.push((**completion).clone());
            }
            ("loop".to_string(), items)
        }
        Node::Seq(items) => ("seq".to_string(), items.clone()),
        Node::Law(law) => {
            let mut items = Vec::new();
            if let Some(guard) = &law.guard {
                items.push((**guard).clone());
            }
            items.push((*law.body).clone());
            (
                format!("law:{}:{}", law.modality, law.quantifiers.join(",")),
                items,
            )
        }
    };
    field.observe(
        support_cell(path.clone(), kind, "core:node", true, core_span(core)).with_support(
            crate::field::Support {
                spans: core_span(core).into_iter().collect(),
                premises: Vec::new(),
                laws: BTreeSet::from(["core:node".to_string()]),
            },
        ),
    );
    for (index, child) in children.iter().enumerate() {
        let mut child_path = path.clone();
        child_path.push(index.to_string());
        core_visit(child, child_path, field);
    }
}

/// Project a `CoreIR` body/tree onto rooted structural cells.
pub fn project_core(core: &CoreIR, field: &mut Field) {
    core_visit(core, vec!["core".to_string()], field);
}

pub fn core_field(core: &CoreIR) -> Field {
    let mut field = Field::new();
    project_core(core, &mut field);
    field
}

/// Project the Datalog complex facts and their intervals/spans/tiers.
pub fn project_complex(complex: &Complex, field: &mut Field) {
    for (atom, support) in complex.iter() {
        let spans: Vec<CellSpan> = support
            .spans
            .iter()
            .map(|span| CellSpan::new(span.source.to_string(), span.order))
            .collect();
        let intervals: Vec<String> = support
            .intervals
            .iter()
            .map(|interval| format!("{}..{}", interval.start_order(), interval.end_order()))
            .collect();
        let mut cell = Cell::new(
            vec![
                "complex".to_string(),
                "fact".to_string(),
                atom.pred.clone(),
                atom.args.len().to_string(),
            ],
            atom.key(),
        )
        .with_law("complex:fact")
        .with_tier(support.tier);
        cell.support.spans = spans;
        cell.support.premises = intervals;
        if atom.negated {
            cell = cell.with_polarity(Polarity::Negative);
        }
        field.observe(cell);
    }
}

pub fn complex_field(complex: &Complex) -> Field {
    let mut field = Field::new();
    project_complex(complex, &mut field);
    field
}

/// Project the Datalog proof DAG nodes and rule premises.
pub fn project_proof(proof: &ProofGraph, field: &mut Field) {
    for (id, node) in proof.nodes.iter().enumerate() {
        let node_path = vec!["proof".to_string(), "node".to_string(), id.to_string()];
        let mut cell = Cell::new(node_path, node.atom.key())
            .with_law(if matches!(node.support, ProofSupport::Fact(_)) {
                "proof:fact"
            } else {
                "proof:rule"
            })
            .with_tier(node.tier);
        if node.atom.negated {
            cell = cell.with_polarity(Polarity::Negative);
        }
        let span = match &node.support {
            ProofSupport::Fact(span) => span,
            ProofSupport::Rule { span, .. } => span,
        };
        cell.support
            .spans
            .push(CellSpan::new(span.source.to_string(), span.order));
        cell.support.premises.push(format!(
            "interval:{}..{}",
            node.interval.start_order(),
            node.interval.end_order()
        ));
        match &node.support {
            ProofSupport::Fact(_) => {
                field.observe(cell);
            }
            ProofSupport::Rule { rule, premises, .. } => {
                let premise_ids: Vec<String> = premises
                    .iter()
                    .map(|premise| format!("proof:node:{premise}"))
                    .collect();
                cell.support.premises.extend(premise_ids.iter().cloned());
                cell.support.premises.push(format!("rule:{rule}"));
                field.enfold("proof:rule", premise_ids, cell);
            }
        }
    }
}

pub fn proof_field(proof: &ProofGraph) -> Field {
    let mut field = Field::new();
    project_proof(proof, &mut field);
    field
}

/// Absorb one first-order outcome movement into an aggregate field.
pub fn project_outcome(outcome: &Outcome, field: &mut Field) {
    field.absorb(&outcome.field);
}

/// One field movement containing all supplied projections. Each projection is
/// still viewable separately; the aggregate digest covers all of them.
pub fn aggregate(
    spec: Option<&Spec>,
    core: Option<&CoreIR>,
    complex: Option<&Complex>,
    proof: Option<&ProofGraph>,
    outcome: Option<&Outcome>,
) -> Field {
    let mut field = Field::new();
    if let Some(spec) = spec {
        project_spec(spec, &mut field);
    }
    if let Some(core) = core {
        project_core(core, &mut field);
    }
    if let Some(complex) = complex {
        project_complex(complex, &mut field);
    }
    if let Some(proof) = proof {
        project_proof(proof, &mut field);
    }
    if let Some(outcome) = outcome {
        project_outcome(outcome, &mut field);
    }
    field
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical::GroundAtom;
    use crate::complex::Tier;
    use crate::field::Witness;
    use crate::syntax::{Interval, Span};

    #[test]
    fn learned_rewrite_projects_unparsed_prose_to_spec_and_retracts() {
        let text = "gives back `10` when `n == 1`; otherwise `0`.";
        let expected =
            crate::spec::project_prose("doc.md", "returns `10` when `n == 1`; otherwise `0`.")
                .expect("base returns prose");
        assert!(crate::spec::project_prose("doc.md", text).is_err());
        let rule = crate::local_frame::LearnedRewrite::new(
            "learned:rewrite:gives_back",
            &["gives", "back"],
            "returns",
            "gives back -> returns",
            CellSpan::new("doc.md", 1),
            "falsified if gives back is not returns",
        );
        let mut laws = Field::new();
        let admission = laws.propose_law(rule.cell(), |field| {
            match project_prose_with_learned("doc.md", text, field) {
                Ok(spec) => format!("ok:{}", spec.key()),
                Err(error) => format!("err:{error}"),
            }
        });
        assert!(admission.admitted && admission.receipt.causal);
        let spec = project_prose_with_learned("doc.md", text, &laws).expect("learned spec");
        assert_eq!(spec.key(), expected.key());
        assert!(laws.retract_law("learned:rewrite:gives_back", "falsified") >= 1);
        assert!(project_prose_with_learned("doc.md", text, &laws).is_err());
    }

    #[test]
    fn aggregate_field_covers_spec_core_complex_proof_and_outcome() {
        let spec = Spec {
            claim: "anne is smart".to_string(),
            effects: vec![Effect {
                kind: "predicate",
                subject: "anne".to_string(),
                relation: "is".to_string(),
                object: "smart".to_string(),
                declaration: String::new(),
                form: String::new(),
                binders: String::new(),
                span: crate::spec::Span {
                    source: "doc.md".to_string(),
                    line: 1,
                },
            }],
        };
        let core = CoreIR::app("smart", vec![CoreIR::lit("anne")]);
        let mut complex = Complex::new();
        complex.insert(
            GroundAtom::new("smart", vec!["anne".to_string()]),
            Tier::Observed,
            Span::at("doc.md", 1),
            Interval::open(Span::at("doc.md", 1)),
        );
        let mut proof = ProofGraph::new();
        let atom = GroundAtom::new("smart", vec!["anne".to_string()]);
        let span = Span::at("doc.md", 1);
        proof.add_fact(
            atom.clone(),
            span.clone(),
            Interval::open(span),
            Tier::Observed,
        );
        let outcome = crate::first_order::evaluate_document("Anne is smart.", "Anne is smart.")
            .expect("outcome");
        let mut field = aggregate(
            Some(&spec),
            Some(&core),
            Some(&complex),
            Some(&proof),
            Some(&outcome),
        );
        assert!(!field.is_empty());
        assert_eq!(Field::replay(field.events()), field);
        assert!(
            field
                .cells()
                .any(|(_, cell)| cell.path.first().map(String::as_str) == Some("spec"))
        );
        assert!(
            field
                .cells()
                .any(|(_, cell)| cell.path.first().map(String::as_str) == Some("core"))
        );
        assert!(
            field
                .cells()
                .any(|(_, cell)| cell.path.first().map(String::as_str) == Some("complex"))
        );
        assert!(
            field
                .cells()
                .any(|(_, cell)| cell.path.first().map(String::as_str) == Some("proof"))
        );
        assert!(
            field
                .cells()
                .any(|(_, cell)| cell.path.first().map(String::as_str) == Some("enfoldment"))
        );
        let witness = Witness::from_field(&field, "aggregate", "anne-is-smart");
        assert!(witness.verify(&field));
        let before = field.digest();
        let fact_key = field
            .cells()
            .find(|(_, cell)| {
                cell.path.first().map(String::as_str) == Some("complex")
                    && cell.path.get(1).map(String::as_str) == Some("fact")
            })
            .map(|(key, _)| key.clone())
            .expect("complex fact cell");
        assert!(field.retract(&fact_key, "retract test"));
        assert_ne!(field.digest(), before);
        assert_eq!(Field::replay(field.events()), field);
    }
}
