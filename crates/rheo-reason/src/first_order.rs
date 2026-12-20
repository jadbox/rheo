//! A bounded first-order fragment over controlled English.
//!
//! The whole argument is the unit: sentences are read into typed formulas over
//! local predicates and terms, each sentence keeping its source line. A
//! bounded semantic tableau decides entailment/refutation (`True`/`False`);
//! two open models decide `Uncertain`; an exhausted bound or unsupported form
//! is a named `Unknown` refusal. Alternative readings (inclusive/exclusive
//! `either … or …`, generic/existential `a/an …`) are evaluated separately:
//! agreement yields that answer, disagreement refuses as ambiguous. Nothing
//! is supplied from outside the argument. Readings and their atoms/guards
//! carry typed frame, rule, and span provenance from the whole-argument
//! prepass through each parse.

use crate::abduction::{AbductiveProbe, AbductiveProbes};
use crate::argument::ArgumentLexicon;
use crate::field::{
    Cell, CellSpan, CounterfactualReceipt, Field, Polarity, Support, Witness, WitnessStep,
};
use crate::field_views::FieldProjection;
use crate::local_frame::{
    AmbiguityKind, ConstructorStage, FrameConstructorKind, FrameProvenance, LearnedRewrite,
    LocalFrameLedger, MissingLink, MissingLinkKind, RawFrameKind, RawFrameRule, ReadingProvenance,
    RelationDirection, RuleId, SemanticRole,
};
use crate::propositional::Truth;
use crate::spec::{Effect, Span, Spec};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_STEPS: usize = 10_000;
const MAX_BRANCHES: usize = 1_024;
const MAX_CNF_STEPS: usize = 200_000;
const MAX_CNF_BRANCHES: usize = 20_000;
const MAX_TERMS: usize = 32;
const MAX_SENTENCE_READINGS: usize = 16;
const MAX_ARGUMENT_READINGS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusalKind {
    OutsideFragment,
    AmbiguousReading,
    InconsistentPremises,
    TableauBound,
}

impl RefusalKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::OutsideFragment => "first_order_out_of_fragment",
            Self::AmbiguousReading => "first_order_ambiguous_reading",
            Self::InconsistentPremises => "first_order_inconsistent_premises",
            Self::TableauBound => "first_order_tableau_bound",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstOrderError {
    pub line: Option<usize>,
    pub sentence: String,
    pub reason: String,
    pub kind: RefusalKind,
}

impl fmt::Display for FirstOrderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(
                formatter,
                "line {line}: {}: `{}`",
                self.reason, self.sentence
            ),
            None => write!(formatter, "{}: `{}`", self.reason, self.sentence),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaimFact {
    pub predicate: String,
    pub words: Vec<String>,
    pub args: Vec<String>,
    pub polarity: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutcomeForm {
    pub line: Option<usize>,
    pub claim: String,
    /// The canonical carrier of one source reading. `argument_specs` projects
    /// `Spec` from these cells rather than storing a second semantic copy.
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub truth: Truth,
    pub predicates: usize,
    pub terms: usize,
    pub premises: Vec<usize>,
    pub proof_kind: &'static str,
    pub steps: usize,
    pub branches: usize,
    pub readings: usize,
    pub model_terms: Vec<usize>,
    pub frames: Vec<FrameProvenance>,
    pub reading_provenance: Vec<ReadingProvenance>,
    pub missing_links: Vec<MissingLink>,
    pub active_rules: Vec<String>,
    pub reading_digest: String,
    pub hypothetical_assumptions: Vec<String>,
    pub named_terms: Vec<String>,
    pub claims: Vec<ClaimFact>,
    pub argument_forms: Vec<OutcomeForm>,
    /// Abductive probes derived from an `Unknown` gap; empty when decided.
    pub probes: AbductiveProbes,
    /// One movement over the formula readings and admitted parser/frame laws.
    pub field: Field,
    /// One replayable witness over that field and the deciding proof step.
    pub proof_witness: Witness,
}

fn claim_frame_line(frame: Option<&FrameProvenance>) -> usize {
    frame
        .and_then(|frame| {
            frame
                .spans
                .iter()
                .filter_map(|span| span.strip_prefix('p')?.parse::<usize>().ok())
                .min()
        })
        .unwrap_or(1)
}

fn claim_predicate_label(claim: &ClaimFact, frame: Option<&FrameProvenance>) -> String {
    let words = frame
        .map(|frame| frame.words.as_slice())
        .filter(|words| !words.is_empty())
        .unwrap_or(claim.words.as_slice());
    if words.is_empty() {
        claim
            .predicate
            .rsplit_once(':')
            .map(|(_, tail)| tail)
            .unwrap_or(claim.predicate.as_str())
            .to_string()
    } else {
        crate::spec::ident(&words.join(" "))
    }
}

fn claim_identifier(text: &str) -> String {
    crate::spec::ident(&text.to_ascii_lowercase())
}

impl Outcome {
    /// Deterministic projection of each grounded claim into the shared `Spec`
    /// effect language. Fields come only from attested frame words, term
    /// arguments, polarity, and frame guards; no surface sentence is re-parsed
    /// and no new vocabulary is introduced.
    pub fn claim_specs(&self, source: &str) -> Vec<Spec> {
        self.claims
            .iter()
            .map(|claim| self.claim_spec(source, claim))
            .collect()
    }

    fn claim_spec(&self, source: &str, claim: &ClaimFact) -> Spec {
        let frame = self
            .frames
            .iter()
            .find(|frame| frame.key == claim.predicate);
        let line = claim_frame_line(frame);
        let span = Span {
            source: source.to_string(),
            line,
        };
        let subject = claim
            .args
            .first()
            .map(|argument| claim_identifier(argument))
            .unwrap_or_default();
        let label = claim_predicate_label(claim, frame);
        let arity = claim.args.len().max(frame.map_or(0, |frame| frame.arity));
        let mut effects = Vec::new();
        if let Some(frame) = frame {
            for guard in &frame.guards {
                let guard_label = guard
                    .rsplit_once(':')
                    .map(|(_, tail)| tail)
                    .unwrap_or(guard.as_str());
                effects.push(Effect {
                    kind: "guard",
                    subject: claim_identifier(guard_label),
                    relation: "holds".to_string(),
                    object: String::new(),
                    declaration: String::new(),
                    form: String::new(),
                    binders: String::new(),
                    span: span.clone(),
                });
            }
        }
        let (kind, relation, object, sentence) = if arity <= 1 {
            (
                if claim.polarity {
                    "predicate"
                } else {
                    "negated_predicate"
                },
                "is".to_string(),
                label.clone(),
                format!(
                    "{subject} {} {label}",
                    if claim.polarity { "is" } else { "is not" }
                ),
            )
        } else {
            let object = claim
                .args
                .get(1)
                .map(|argument| claim_identifier(argument))
                .unwrap_or_default();
            let extra = claim
                .args
                .iter()
                .skip(2)
                .map(|argument| claim_identifier(argument))
                .collect::<Vec<_>>();
            let object = if extra.is_empty() {
                object
            } else {
                format!("{object},{}", extra.join(","))
            };
            (
                if claim.polarity {
                    "relation"
                } else {
                    "negated_relation"
                },
                label.clone(),
                object.clone(),
                format!(
                    "{subject} {}{label} {object}",
                    if claim.polarity { "" } else { "not " }
                ),
            )
        };
        effects.push(Effect {
            kind,
            subject,
            relation,
            object,
            declaration: String::new(),
            form: String::new(),
            binders: String::new(),
            span,
        });
        Spec {
            claim: sentence,
            effects,
        }
    }

    /// Whole-reading canonical `Spec` projections: one per premise/query
    /// formula reading, preserving quantifiers, connectives, polarity,
    /// sortal guards, and distinct ambiguous readings. Span sources are
    /// replaced with `source`; premise lines stay, query readings use line 0.
    pub fn argument_specs(&self, source: &str) -> Vec<Spec> {
        self.argument_forms
            .iter()
            .map(|form| {
                let line = form.line.unwrap_or(0);
                let cells: Vec<Cell> = form
                    .cells
                    .iter()
                    .cloned()
                    .map(|cell| cell.respan(source, line))
                    .collect();
                formula_spec_from_cells(&form.claim, &cells)
                    .expect("formula field cells always project to a spec")
            })
            .collect()
    }

    pub fn field_digest(&self) -> String {
        self.field.digest()
    }

    /// Mask one parser/frame law in the field and compare the projection:
    /// changed field digest is causal, unchanged is advisory.
    pub fn law_receipt(&self, law: &str) -> CounterfactualReceipt {
        self.field.law_receipt(law)
    }

    /// Replay the proof/witness and the movement that produced it.
    pub fn replay_witness(&self) -> bool {
        self.proof_witness.verify(&self.field) && Field::replay(self.field.events()) == self.field
    }
}

fn formula_term(term: &Term) -> String {
    match term {
        Term::Const(name) | Term::Var(name) => claim_identifier(name),
    }
}

fn formula_atom_label(atom: &Atom, frame: Option<&FrameProvenance>) -> String {
    let words = frame
        .map(|frame| frame.words.as_slice())
        .filter(|words| !words.is_empty())
        .unwrap_or(&[]);
    if words.is_empty() {
        atom.predicate
            .rsplit_once(':')
            .map(|(_, tail)| tail)
            .unwrap_or(atom.predicate.as_str())
            .to_string()
    } else {
        crate::spec::ident(&words.join(" "))
    }
}

#[allow(clippy::too_many_arguments)]
fn formula_effect_cells(
    index: usize,
    kind: &str,
    form: &str,
    subject: String,
    relation: &str,
    object: String,
    binders: &str,
    span: &Span,
    laws: &BTreeSet<String>,
) -> Vec<Cell> {
    let polarity = if kind == "negation" || kind.starts_with("negated_") {
        Polarity::Negative
    } else {
        Polarity::Positive
    };
    let support = Support {
        spans: vec![CellSpan::new(span.source.clone(), span.line)],
        laws: laws.clone(),
        ..Support::default()
    };
    let fields = [
        ("kind", kind.to_string()),
        ("subject", subject),
        ("relation", relation.to_string()),
        ("object", object),
        ("declaration", String::new()),
        ("form", form.to_string()),
        ("binders", binders.to_string()),
    ];
    fields
        .into_iter()
        .map(|(field, value)| {
            Cell::new(
                vec!["effect".to_string(), index.to_string(), field.to_string()],
                value,
            )
            .with_polarity(polarity)
            .with_support(support.clone())
        })
        .collect()
}

struct FormulaProjection<'a> {
    cells: Vec<Cell>,
    next_effect: usize,
    laws: &'a BTreeSet<String>,
}

impl<'a> FormulaProjection<'a> {
    fn new(laws: &'a BTreeSet<String>) -> Self {
        Self {
            cells: Vec::new(),
            next_effect: 0,
            laws,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        kind: &str,
        form: &str,
        subject: String,
        relation: &str,
        object: String,
        binders: &str,
        span: &Span,
    ) {
        let index = self.next_effect;
        self.next_effect += 1;
        self.cells.extend(formula_effect_cells(
            index, kind, form, subject, relation, object, binders, span, self.laws,
        ));
    }
}

fn push_guard_effects(
    projection: &mut FormulaProjection<'_>,
    frame: Option<&FrameProvenance>,
    span: &Span,
) {
    let Some(frame) = frame else {
        return;
    };
    for guard in &frame.guards {
        let guard_label = guard
            .rsplit_once(':')
            .map(|(_, tail)| tail)
            .unwrap_or(guard.as_str());
        projection.push(
            "guard",
            "",
            claim_identifier(guard_label),
            "holds",
            String::new(),
            "",
            span,
        );
    }
}

fn push_atom_effects(
    atom: &Atom,
    negated: bool,
    frames: &[FrameProvenance],
    span: &Span,
    projection: &mut FormulaProjection<'_>,
) -> String {
    let frame = frames.iter().find(|frame| frame.key == atom.predicate);
    push_guard_effects(projection, frame, span);
    let label = formula_atom_label(atom, frame);
    let subject = atom.args.first().map(formula_term).unwrap_or_default();
    let arity = atom.args.len().max(frame.map_or(0, |frame| frame.arity));
    if arity <= 1 {
        let kind = if negated {
            "negated_predicate"
        } else {
            "predicate"
        };
        projection.push(kind, "", subject.clone(), "is", label.clone(), "", span);
        if negated {
            format!("{subject} is not {label}")
        } else {
            format!("{subject} is {label}")
        }
    } else {
        let object = atom.args.get(1).map(formula_term).unwrap_or_default();
        let extra = atom
            .args
            .iter()
            .skip(2)
            .map(formula_term)
            .collect::<Vec<_>>();
        let object = if extra.is_empty() {
            object
        } else {
            format!("{object},{}", extra.join(","))
        };
        let kind = if negated {
            "negated_relation"
        } else {
            "relation"
        };
        projection.push(kind, "", subject.clone(), &label, object.clone(), "", span);
        if negated {
            format!("{subject} not {label} {object}")
        } else {
            format!("{subject} {label} {object}")
        }
    }
}

fn push_formula_effects(
    formula: &Formula,
    frames: &[FrameProvenance],
    span: &Span,
    projection: &mut FormulaProjection<'_>,
) -> String {
    match formula {
        Formula::Atom(atom) => push_atom_effects(atom, false, frames, span, projection),
        Formula::Not(inner) => {
            if let Formula::Atom(atom) = inner.as_ref() {
                push_atom_effects(atom, true, frames, span, projection)
            } else {
                projection.push("negation", "", String::new(), "", String::new(), "", span);
                let text = push_formula_effects(inner, frames, span, projection);
                format!("not {text}")
            }
        }
        Formula::And(items) => {
            projection.push(
                "conjunction",
                "n_ary",
                items.len().to_string(),
                "",
                String::new(),
                "",
                span,
            );
            let texts: Vec<String> = items
                .iter()
                .map(|item| push_formula_effects(item, frames, span, projection))
                .collect();
            if texts.is_empty() {
                "true".to_string()
            } else {
                texts.join(" and ")
            }
        }
        Formula::Or(items) => {
            projection.push(
                "disjunction",
                "n_ary",
                items.len().to_string(),
                "",
                String::new(),
                "",
                span,
            );
            let texts: Vec<String> = items
                .iter()
                .map(|item| push_formula_effects(item, frames, span, projection))
                .collect();
            if texts.is_empty() {
                "false".to_string()
            } else {
                texts.join(" or ")
            }
        }
        Formula::Implies(left, right) => {
            projection.push(
                "implication",
                "if_then",
                String::new(),
                "then",
                String::new(),
                "",
                span,
            );
            let left_text = push_formula_effects(left, frames, span, projection);
            let right_text = push_formula_effects(right, frames, span, projection);
            format!("if {left_text} then {right_text}")
        }
        Formula::Forall(binder, body) => {
            projection.push(
                "forall",
                "quantifier",
                String::new(),
                "",
                String::new(),
                binder,
                span,
            );
            let body_text = push_formula_effects(body, frames, span, projection);
            format!("every {binder}: {body_text}")
        }
        Formula::Exists(binder, body) => {
            projection.push(
                "exists",
                "quantifier",
                String::new(),
                "",
                String::new(),
                binder,
                span,
            );
            let body_text = push_formula_effects(body, frames, span, projection);
            format!("some {binder}: {body_text}")
        }
    }
}

fn formula_projection(
    formula: &Formula,
    frames: &[FrameProvenance],
    line: usize,
    laws: &BTreeSet<String>,
) -> (String, Vec<Cell>) {
    let span = Span {
        source: String::new(),
        line,
    };
    let mut projection = FormulaProjection::new(laws);
    let claim = push_formula_effects(formula, frames, &span, &mut projection);
    (claim, projection.cells)
}

fn formula_effect_kind(kind: &str) -> Result<&'static str, String> {
    match kind {
        "guard" => Ok("guard"),
        "predicate" => Ok("predicate"),
        "negated_predicate" => Ok("negated_predicate"),
        "relation" => Ok("relation"),
        "negated_relation" => Ok("negated_relation"),
        "negation" => Ok("negation"),
        "conjunction" => Ok("conjunction"),
        "disjunction" => Ok("disjunction"),
        "implication" => Ok("implication"),
        "forall" => Ok("forall"),
        "exists" => Ok("exists"),
        other => Err(format!("unknown formula effect kind `{other}`")),
    }
}

#[derive(Default)]
struct FormulaEffectFields {
    values: std::collections::BTreeMap<String, String>,
    span: Option<Span>,
}

fn formula_spec_from_cells(claim: &str, cells: &[Cell]) -> Result<Spec, String> {
    let mut effects: std::collections::BTreeMap<usize, FormulaEffectFields> =
        std::collections::BTreeMap::new();
    for cell in cells {
        if cell.path.len() != 3 || cell.path[0] != "effect" {
            return Err(format!(
                "formula cell has non-effect path `{:?}`",
                cell.path
            ));
        }
        let index: usize = cell.path[1]
            .parse()
            .map_err(|_| format!("formula cell has invalid effect index `{}`", cell.path[1]))?;
        let entry = effects.entry(index).or_default();
        entry
            .values
            .insert(cell.path[2].clone(), cell.label.clone());
        if entry.span.is_none()
            && let Some(span) = cell.support.spans.first()
        {
            entry.span = Some(Span {
                source: span.source.clone(),
                line: span.line,
            });
        }
    }
    let mut out = Vec::with_capacity(effects.len());
    for (expected, (index, mut fields)) in effects.into_iter().enumerate() {
        if index != expected {
            return Err(format!(
                "formula effect index gap: expected {expected}, found {index}"
            ));
        }
        if fields.values.len() != 7 {
            return Err(format!(
                "formula effect {index} has {} fields, expected 7",
                fields.values.len()
            ));
        }
        let kind = fields
            .values
            .remove("kind")
            .ok_or_else(|| format!("formula effect {index} missing kind"))?;
        let kind = formula_effect_kind(&kind)?;
        let subject = fields.values.remove("subject").unwrap_or_default();
        let relation = fields.values.remove("relation").unwrap_or_default();
        let object = fields.values.remove("object").unwrap_or_default();
        let declaration = fields.values.remove("declaration").unwrap_or_default();
        let form = fields.values.remove("form").unwrap_or_default();
        let binders = fields.values.remove("binders").unwrap_or_default();
        if !fields.values.is_empty() {
            return Err(format!("formula effect {index} has unknown fields"));
        }
        let span = fields
            .span
            .ok_or_else(|| format!("formula effect {index} has no span"))?;
        out.push(Effect {
            kind,
            subject,
            relation,
            object,
            declaration,
            form,
            binders,
            span,
        });
    }
    Ok(Spec {
        claim: claim.to_string(),
        effects: out,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Term {
    Const(String),
    Var(String),
}

impl Term {
    fn substitute(&self, var: &str, value: &Term) -> Term {
        match self {
            Term::Var(name) if name == var => value.clone(),
            _ => self.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Atom {
    predicate: String,
    args: Vec<Term>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Formula {
    Atom(Atom),
    Not(Box<Formula>),
    And(Vec<Formula>),
    Or(Vec<Formula>),
    Implies(Box<Formula>, Box<Formula>),
    Forall(String, Box<Formula>),
    Exists(String, Box<Formula>),
}

impl Formula {
    fn not(inner: Formula) -> Formula {
        Formula::Not(Box::new(inner))
    }

    fn and(items: Vec<Formula>) -> Formula {
        match items.len() {
            0 => Formula::And(Vec::new()),
            1 => items.into_iter().next().expect("one item"),
            _ => Formula::And(items),
        }
    }

    fn or(items: Vec<Formula>) -> Formula {
        match items.len() {
            0 => Formula::Or(Vec::new()),
            1 => items.into_iter().next().expect("one item"),
            _ => Formula::Or(items),
        }
    }

    fn implies(left: Formula, right: Formula) -> Formula {
        Formula::Implies(Box::new(left), Box::new(right))
    }
}

fn nnf_and(items: Vec<Nnf>) -> Nnf {
    let mut out = Vec::new();
    for item in items {
        match item {
            Nnf::And(children) => out.extend(children),
            other => out.push(other),
        }
    }
    Nnf::And(out)
}

fn nnf_or(items: Vec<Nnf>) -> Nnf {
    let mut out = Vec::new();
    for item in items {
        match item {
            Nnf::Or(children) => out.extend(children),
            other => out.push(other),
        }
    }
    Nnf::Or(out)
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Literal {
    Pos(Atom),
    Neg(Atom),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Nnf {
    Lit(Literal),
    And(Vec<Nnf>),
    Or(Vec<Nnf>),
    Forall(String, Box<Nnf>),
    Exists(String, Box<Nnf>),
}

type WitnessMap = BTreeMap<(Nnf, Vec<(String, String)>), String>;

fn nnf(formula: &Formula, negated: bool) -> Nnf {
    match formula {
        Formula::Atom(atom) => Nnf::Lit(if negated {
            Literal::Neg(atom.clone())
        } else {
            Literal::Pos(atom.clone())
        }),
        Formula::Not(inner) => nnf(inner, !negated),
        Formula::And(items) => {
            let mapped: Vec<Nnf> = items.iter().map(|item| nnf(item, negated)).collect();
            if negated {
                nnf_or(mapped)
            } else {
                nnf_and(mapped)
            }
        }
        Formula::Or(items) => {
            let mapped: Vec<Nnf> = items.iter().map(|item| nnf(item, negated)).collect();
            if negated {
                nnf_and(mapped)
            } else {
                nnf_or(mapped)
            }
        }
        Formula::Implies(left, right) => {
            if negated {
                nnf_and(vec![nnf(left, false), nnf(right, true)])
            } else {
                nnf_or(vec![nnf(left, true), nnf(right, false)])
            }
        }
        Formula::Forall(var, body) => {
            if negated {
                Nnf::Exists(var.clone(), Box::new(nnf(body, true)))
            } else {
                Nnf::Forall(var.clone(), Box::new(nnf(body, false)))
            }
        }
        Formula::Exists(var, body) => {
            if negated {
                Nnf::Forall(var.clone(), Box::new(nnf(body, true)))
            } else {
                Nnf::Exists(var.clone(), Box::new(nnf(body, false)))
            }
        }
    }
}

fn substitute_nnf(formula: &Nnf, var: &str, value: &Term) -> Nnf {
    match formula {
        Nnf::Lit(Literal::Pos(atom)) => Nnf::Lit(Literal::Pos(substitute_atom(atom, var, value))),
        Nnf::Lit(Literal::Neg(atom)) => Nnf::Lit(Literal::Neg(substitute_atom(atom, var, value))),
        Nnf::And(items) => nnf_and(
            items
                .iter()
                .map(|item| substitute_nnf(item, var, value))
                .collect(),
        ),
        Nnf::Or(items) => nnf_or(
            items
                .iter()
                .map(|item| substitute_nnf(item, var, value))
                .collect(),
        ),
        Nnf::Forall(bound, body) => {
            if bound == var {
                formula.clone()
            } else {
                Nnf::Forall(bound.clone(), Box::new(substitute_nnf(body, var, value)))
            }
        }
        Nnf::Exists(bound, body) => {
            if bound == var {
                formula.clone()
            } else {
                Nnf::Exists(bound.clone(), Box::new(substitute_nnf(body, var, value)))
            }
        }
    }
}

fn substitute_atom(atom: &Atom, var: &str, value: &Term) -> Atom {
    Atom {
        predicate: atom.predicate.clone(),
        args: atom
            .args
            .iter()
            .map(|arg| arg.substitute(var, value))
            .collect(),
    }
}

fn collect_constants(formula: &Formula, terms: &mut BTreeSet<Term>) {
    match formula {
        Formula::Atom(atom) => {
            for arg in &atom.args {
                if matches!(arg, Term::Const(_)) {
                    terms.insert(arg.clone());
                }
            }
        }
        Formula::Not(inner) => collect_constants(inner, terms),
        Formula::And(items) | Formula::Or(items) => {
            for item in items {
                collect_constants(item, terms);
            }
        }
        Formula::Implies(left, right) => {
            collect_constants(left, terms);
            collect_constants(right, terms);
        }
        Formula::Forall(_, body) | Formula::Exists(_, body) => collect_constants(body, terms),
    }
}

fn collect_predicates(formula: &Formula, out: &mut BTreeSet<String>) {
    match formula {
        Formula::Atom(atom) => {
            out.insert(atom.predicate.clone());
        }
        Formula::Not(inner) => collect_predicates(inner, out),
        Formula::And(items) | Formula::Or(items) => {
            for item in items {
                collect_predicates(item, out);
            }
        }
        Formula::Implies(left, right) => {
            collect_predicates(left, out);
            collect_predicates(right, out);
        }
        Formula::Forall(_, body) | Formula::Exists(_, body) => collect_predicates(body, out),
    }
}

const MAX_TRACE_STEPS: usize = 512;

#[derive(Default)]
struct Budget {
    steps: usize,
    branches: usize,
    trace: Vec<WitnessStep>,
}

fn record_trace(
    budget: &mut Budget,
    rule: &str,
    premises: Vec<String>,
    conclusion: impl Into<String>,
) {
    if budget.trace.len() < MAX_TRACE_STEPS {
        budget.trace.push(WitnessStep {
            rule: rule.to_string(),
            premises,
            conclusion: conclusion.into(),
        });
    } else if budget
        .trace
        .last()
        .is_none_or(|step| step.rule != "tableau:truncated")
    {
        budget.trace.push(WitnessStep {
            rule: "tableau:truncated".to_string(),
            premises: vec![MAX_TRACE_STEPS.to_string()],
            conclusion: "trace-limit".to_string(),
        });
    }
}

#[derive(Clone)]
struct Branch {
    pending: Vec<Nnf>,
    literals: BTreeSet<Literal>,
    universals: Vec<(String, Nnf)>,
    instantiated: BTreeSet<(String, Nnf, String)>,
    terms: BTreeSet<String>,
    skolem_terms: BTreeSet<String>,
    next_term: usize,
}

enum Sat {
    Model {
        terms: usize,
        literals: BTreeSet<Literal>,
        domain: Vec<String>,
    },
    Unsat,
    Unknown,
}

fn nnf_contains_exists(formula: &Nnf) -> bool {
    match formula {
        Nnf::Exists(_, _) => true,
        Nnf::Forall(_, body) => nnf_contains_exists(body),
        Nnf::And(items) | Nnf::Or(items) => items.iter().any(nnf_contains_exists),
        Nnf::Lit(_) => false,
    }
}

fn solve(mut branch: Branch, budget: &mut Budget) -> Sat {
    loop {
        if budget.steps >= MAX_STEPS || budget.branches >= MAX_BRANCHES {
            return Sat::Unknown;
        }
        let Some(formula) = branch.pending.pop() else {
            return Sat::Model {
                terms: branch.terms.len(),
                literals: branch.literals.clone(),
                domain: branch.terms.iter().cloned().collect(),
            };
        };
        budget.steps += 1;
        match formula {
            Nnf::Lit(literal) => {
                let opposite = match &literal {
                    Literal::Pos(atom) => Literal::Neg(atom.clone()),
                    Literal::Neg(atom) => Literal::Pos(atom.clone()),
                };
                if branch.literals.contains(&opposite) {
                    record_trace(
                        budget,
                        "tableau:conflict",
                        vec![literal_label(&literal), literal_label(&opposite)],
                        "bottom",
                    );
                    return Sat::Unsat;
                }
                record_trace(
                    budget,
                    "tableau:literal",
                    Vec::new(),
                    literal_label(&literal),
                );
                branch.literals.insert(literal);
            }
            Nnf::And(items) => {
                for item in items {
                    branch.pending.push(item);
                }
            }
            Nnf::Or(items) => {
                let clause_label = format!("{:?}", items);
                record_trace(budget, "tableau:clause", Vec::new(), clause_label.clone());
                if items.is_empty() {
                    record_trace(
                        budget,
                        "tableau:conflict",
                        vec![clause_label.clone()],
                        "bottom",
                    );
                    return Sat::Unsat;
                }
                let mut candidates = Vec::new();
                let mut satisfied = false;
                for item in items {
                    match &item {
                        Nnf::Lit(literal) => {
                            if branch.literals.contains(literal) {
                                satisfied = true;
                                break;
                            }
                            let opposite = match literal {
                                Literal::Pos(atom) => Literal::Neg(atom.clone()),
                                Literal::Neg(atom) => Literal::Pos(atom.clone()),
                            };
                            if branch.literals.contains(&opposite) {
                                continue;
                            }
                        }
                        Nnf::And(children) if children.is_empty() => continue,
                        _ => {}
                    }
                    candidates.push(item);
                }
                if satisfied {
                    continue;
                }
                if candidates.is_empty() {
                    record_trace(budget, "tableau:conflict", vec![clause_label], "bottom");
                    return Sat::Unsat;
                }
                candidates.sort_by_key(|item| match item {
                    Nnf::Lit(Literal::Neg(_)) => 0,
                    Nnf::Lit(Literal::Pos(_)) => 1,
                    Nnf::And(_) => 2,
                    Nnf::Or(_) => 3,
                    _ => 4,
                });
                if candidates.len() == 1 {
                    branch
                        .pending
                        .push(candidates.into_iter().next().expect("one disjunct"));
                    continue;
                }
                let mut unknown = false;
                for (branch_index, item) in candidates.into_iter().enumerate() {
                    budget.branches += 1;
                    if budget.branches >= MAX_BRANCHES {
                        return Sat::Unknown;
                    }
                    record_trace(
                        budget,
                        "tableau:branch",
                        vec![clause_label.clone(), format!("branch:{branch_index}")],
                        format!("{:?}", item),
                    );
                    let mut next = branch.clone();
                    next.pending.push(item);
                    match solve(next, budget) {
                        Sat::Model {
                            terms,
                            literals,
                            domain,
                        } => {
                            return Sat::Model {
                                terms,
                                literals,
                                domain,
                            };
                        }
                        Sat::Unknown => unknown = true,
                        Sat::Unsat => {}
                    }
                }
                return if unknown { Sat::Unknown } else { Sat::Unsat };
            }
            Nnf::Forall(var, body) => {
                if !branch
                    .universals
                    .iter()
                    .any(|(known_var, known)| known_var == &var && known == &*body)
                {
                    branch.universals.push((var.clone(), (*body).clone()));
                }
                let has_exists = nnf_contains_exists(&body);
                let terms: Vec<String> = branch.terms.iter().cloned().collect();
                for term in terms {
                    if has_exists && branch.skolem_terms.contains(&term) {
                        continue;
                    }
                    let key = (var.clone(), (*body).clone(), term.clone());
                    if branch.instantiated.insert(key) {
                        record_trace(
                            budget,
                            "tableau:instance",
                            vec![format!("forall:{var}")],
                            format!("{var}:={term}"),
                        );
                        branch
                            .pending
                            .push(substitute_nnf(&body, &var, &Term::Const(term)));
                    }
                }
            }
            Nnf::Exists(var, body) => {
                if branch.terms.len() >= MAX_TERMS {
                    return Sat::Unknown;
                }
                let fresh = loop {
                    let name = format!("sk{}", branch.next_term);
                    branch.next_term += 1;
                    if !branch.terms.contains(&name) {
                        break name;
                    }
                };
                record_trace(
                    budget,
                    "tableau:witness",
                    vec![format!("exists:{var}")],
                    fresh.clone(),
                );
                branch.terms.insert(fresh.clone());
                branch.skolem_terms.insert(fresh.clone());
                // Queue the witness body before universal instances so its
                // literals are available to prune the new disjunctions.
                branch
                    .pending
                    .push(substitute_nnf(&body, &var, &Term::Const(fresh.clone())));
                let universals = branch.universals.clone();
                for (uvar, ubody) in universals {
                    if nnf_contains_exists(&ubody) {
                        continue;
                    }
                    let key = (uvar.clone(), ubody.clone(), fresh.clone());
                    if branch.instantiated.insert(key) {
                        branch.pending.push(substitute_nnf(
                            &ubody,
                            &uvar,
                            &Term::Const(fresh.clone()),
                        ));
                    }
                }
            }
        }
    }
}

fn satisfiable(premises: &[Formula], extra: Option<(&Formula, bool)>, budget: &mut Budget) -> Sat {
    let mut final_formulas: Vec<Formula> = premises.to_vec();
    if let Some((formula, positive)) = extra {
        final_formulas.push(if positive {
            formula.clone()
        } else {
            Formula::not(formula.clone())
        });
    }
    let fast = tableau_satisfiable(&final_formulas, budget);
    match fast {
        Sat::Unsat => return Sat::Unsat,
        Sat::Model {
            terms,
            literals,
            domain,
        } => {
            return Sat::Model {
                terms,
                literals,
                domain,
            };
        }
        Sat::Unknown => {}
    }
    if let Some(domain) = finite_model_satisfiable(&final_formulas, budget) {
        return Sat::Model {
            terms: domain,
            literals: BTreeSet::new(),
            domain: Vec::new(),
        };
    }
    if grounded_unsat_proof(&final_formulas, budget) {
        return Sat::Unsat;
    }
    Sat::Unknown
}

fn tableau_satisfiable(final_formulas: &[Formula], budget: &mut Budget) -> Sat {
    let mut terms = BTreeSet::new();
    for formula in final_formulas {
        collect_constants(formula, &mut terms);
    }
    let mut branch = Branch {
        pending: final_formulas.iter().map(|f| nnf(f, false)).collect(),
        literals: BTreeSet::new(),
        universals: Vec::new(),
        instantiated: BTreeSet::new(),
        terms: terms
            .into_iter()
            .filter_map(|term| match term {
                Term::Const(name) => Some(name),
                Term::Var(_) => None,
            })
            .collect(),
        skolem_terms: BTreeSet::new(),
        next_term: 0,
    };
    if branch.terms.is_empty() {
        branch.terms.insert("c0".to_string());
    }
    match solve(branch, budget) {
        Sat::Model {
            terms,
            literals,
            domain,
        } => {
            if model_satisfies(final_formulas, &domain, &literals) {
                Sat::Model {
                    terms,
                    literals,
                    domain,
                }
            } else {
                Sat::Unknown
            }
        }
        other => other,
    }
}

fn model_satisfies(formulas: &[Formula], domain: &[String], literals: &BTreeSet<Literal>) -> bool {
    let positives: BTreeSet<Atom> = literals
        .iter()
        .filter_map(|literal| match literal {
            Literal::Pos(atom) => Some(atom.clone()),
            Literal::Neg(_) => None,
        })
        .collect();
    let mut env = BTreeMap::new();
    formulas
        .iter()
        .all(|formula| eval_in_model(formula, domain, &mut env, &positives))
}

fn eval_in_model(
    formula: &Formula,
    domain: &[String],
    env: &mut BTreeMap<String, Term>,
    positives: &BTreeSet<Atom>,
) -> bool {
    match formula {
        Formula::Atom(atom) => {
            let args: Option<Vec<Term>> = atom
                .args
                .iter()
                .map(|arg| match arg {
                    Term::Const(_) => Some(arg.clone()),
                    Term::Var(name) => env.get(name).cloned(),
                })
                .collect();
            let Some(args) = args else {
                return false;
            };
            positives.contains(&Atom {
                predicate: atom.predicate.clone(),
                args,
            })
        }
        Formula::Not(inner) => !eval_in_model(inner, domain, env, positives),
        Formula::And(items) => items
            .iter()
            .all(|item| eval_in_model(item, domain, env, positives)),
        Formula::Or(items) => items
            .iter()
            .any(|item| eval_in_model(item, domain, env, positives)),
        Formula::Implies(left, right) => {
            !eval_in_model(left, domain, env, positives)
                || eval_in_model(right, domain, env, positives)
        }
        Formula::Forall(var, body) => {
            let previous = env.get(var).cloned();
            let holds = domain.iter().all(|value| {
                env.insert(var.clone(), Term::Const(value.clone()));
                eval_in_model(body, domain, env, positives)
            });
            match previous {
                Some(value) => {
                    env.insert(var.clone(), value);
                }
                None => {
                    env.remove(var);
                }
            }
            holds
        }
        Formula::Exists(var, body) => {
            let previous = env.get(var).cloned();
            let holds = domain.iter().any(|value| {
                env.insert(var.clone(), Term::Const(value.clone()));
                eval_in_model(body, domain, env, positives)
            });
            match previous {
                Some(value) => {
                    env.insert(var.clone(), value);
                }
                None => {
                    env.remove(var);
                }
            }
            holds
        }
    }
}

struct CnfBuilder {
    next_var: i32,
    atom_vars: BTreeMap<String, i32>,
    clauses: Vec<Vec<i32>>,
}

impl CnfBuilder {
    fn new() -> Self {
        Self {
            next_var: 1,
            atom_vars: BTreeMap::new(),
            clauses: Vec::new(),
        }
    }

    fn fresh(&mut self) -> i32 {
        let var = self.next_var;
        self.next_var += 1;
        var
    }

    fn atom_var(&mut self, key: String) -> i32 {
        if let Some(var) = self.atom_vars.get(&key) {
            return *var;
        }
        let var = self.fresh();
        self.atom_vars.insert(key, var);
        var
    }

    fn and_lits(&mut self, children: &[i32]) -> i32 {
        match children.len() {
            0 => {
                let var = self.fresh();
                self.clauses.push(vec![var]);
                var
            }
            1 => children[0],
            _ => {
                let var = self.fresh();
                for child in children {
                    self.clauses.push(vec![-var, *child]);
                }
                let mut clause = vec![var];
                clause.extend(children.iter().map(|child| -child));
                self.clauses.push(clause);
                var
            }
        }
    }

    fn or_lits(&mut self, children: &[i32]) -> i32 {
        match children.len() {
            0 => {
                let var = self.fresh();
                self.clauses.push(vec![-var]);
                var
            }
            1 => children[0],
            _ => {
                let var = self.fresh();
                for child in children {
                    self.clauses.push(vec![var, -child]);
                }
                let mut clause = vec![-var];
                clause.extend(children.iter().copied());
                self.clauses.push(clause);
                var
            }
        }
    }

    fn implies_lits(&mut self, left: i32, right: i32) -> i32 {
        let var = self.fresh();
        self.clauses.push(vec![-var, -left, right]);
        self.clauses.push(vec![var, left]);
        self.clauses.push(vec![var, -right]);
        var
    }

    fn encode_ground(&mut self, formula: &Formula) -> Option<i32> {
        match formula {
            Formula::Atom(atom) => {
                let args: Option<Vec<String>> = atom
                    .args
                    .iter()
                    .map(|arg| match arg {
                        Term::Const(name) => Some(name.clone()),
                        Term::Var(_) => None,
                    })
                    .collect();
                let key = format!("{}|{}", atom.predicate, args?.join(","));
                Some(self.atom_var(key))
            }
            Formula::Not(inner) => Some(-self.encode_ground(inner)?),
            Formula::And(items) => {
                let children: Option<Vec<i32>> =
                    items.iter().map(|item| self.encode_ground(item)).collect();
                Some(self.and_lits(&children?))
            }
            Formula::Or(items) => {
                let children: Option<Vec<i32>> =
                    items.iter().map(|item| self.encode_ground(item)).collect();
                Some(self.or_lits(&children?))
            }
            Formula::Implies(left, right) => {
                let left = self.encode_ground(left)?;
                let right = self.encode_ground(right)?;
                Some(self.implies_lits(left, right))
            }
            Formula::Forall(_, _) | Formula::Exists(_, _) => None,
        }
    }
}

struct FiniteEncoder {
    domain: usize,
    constants: BTreeMap<String, usize>,
    builder: CnfBuilder,
}

impl FiniteEncoder {
    fn encode(&mut self, formula: &Formula, env: &BTreeMap<String, usize>) -> Option<i32> {
        match formula {
            Formula::Atom(atom) => {
                let args: Option<Vec<usize>> = atom
                    .args
                    .iter()
                    .map(|arg| match arg {
                        Term::Const(name) => self.constants.get(name).copied(),
                        Term::Var(name) => env.get(name).copied(),
                    })
                    .collect();
                let args = args?;
                let key = format!(
                    "{}|{}",
                    atom.predicate,
                    args.iter()
                        .map(|arg| arg.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                );
                Some(self.builder.atom_var(key))
            }
            Formula::Not(inner) => Some(-self.encode(inner, env)?),
            Formula::And(items) => {
                let mut children = Vec::new();
                for item in items {
                    children.push(self.encode(item, env)?);
                }
                Some(self.builder.and_lits(&children))
            }
            Formula::Or(items) => {
                let mut children = Vec::new();
                for item in items {
                    children.push(self.encode(item, env)?);
                }
                Some(self.builder.or_lits(&children))
            }
            Formula::Implies(left, right) => {
                let left = self.encode(left, env)?;
                let right = self.encode(right, env)?;
                Some(self.builder.implies_lits(left, right))
            }
            Formula::Forall(var, body) => {
                let mut children = Vec::new();
                for value in 0..self.domain {
                    let mut next = env.clone();
                    next.insert(var.clone(), value);
                    children.push(self.encode(body, &next)?);
                }
                Some(self.builder.and_lits(&children))
            }
            Formula::Exists(var, body) => {
                let mut children = Vec::new();
                for value in 0..self.domain {
                    let mut next = env.clone();
                    next.insert(var.clone(), value);
                    children.push(self.encode(body, &next)?);
                }
                Some(self.builder.or_lits(&children))
            }
        }
    }
}

fn finite_model_satisfiable(formulas: &[Formula], budget: &mut Budget) -> Option<usize> {
    let mut terms = BTreeSet::new();
    for formula in formulas {
        collect_constants(formula, &mut terms);
    }
    let constants: Vec<String> = terms
        .into_iter()
        .filter_map(|term| match term {
            Term::Const(name) => Some(name),
            Term::Var(_) => None,
        })
        .collect();
    if constants.len() > 10 {
        return None;
    }
    let minimum = constants.len().max(1);
    let maximum = minimum + 2;
    for domain in minimum..=maximum {
        let map: BTreeMap<String, usize> = constants
            .iter()
            .cloned()
            .enumerate()
            .map(|(index, name)| (name, index))
            .collect();
        let mut encoder = FiniteEncoder {
            domain,
            constants: map,
            builder: CnfBuilder::new(),
        };
        let mut top = Vec::new();
        let mut ok = true;
        for formula in formulas {
            match encoder.encode(formula, &BTreeMap::new()) {
                Some(literal) => top.push(literal),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            return None;
        }
        for literal in top {
            encoder.builder.clauses.push(vec![literal]);
        }
        let variables = (encoder.builder.next_var - 1).max(0) as usize;
        match cnf_sat(&encoder.builder.clauses, variables, budget) {
            Some(true) => return Some(domain),
            Some(false) => continue,
            None => return None,
        }
    }
    None
}

fn cnf_sat(clauses: &[Vec<i32>], variables: usize, budget: &mut Budget) -> Option<bool> {
    let mut assign = vec![0i8; variables + 1];
    let mut steps = 0usize;
    let mut branches = 0usize;
    let result = cnf_sat_rec(clauses, &mut assign, &mut steps, &mut branches);
    budget.steps = budget.steps.saturating_add(steps);
    budget.branches = budget.branches.saturating_add(branches);
    result
}

fn cnf_sat_rec(
    clauses: &[Vec<i32>],
    assign: &mut [i8],
    steps: &mut usize,
    branches: &mut usize,
) -> Option<bool> {
    loop {
        let mut changed = false;
        for clause in clauses {
            *steps += 1;
            if *steps > MAX_CNF_STEPS {
                return None;
            }
            let mut satisfied = false;
            let mut unassigned = None;
            let mut count = 0usize;
            for literal in clause {
                let var = literal.unsigned_abs() as usize;
                match assign[var] {
                    0 => {
                        count += 1;
                        unassigned = Some(*literal);
                    }
                    value => {
                        if (value > 0) == (*literal > 0) {
                            satisfied = true;
                            break;
                        }
                    }
                }
            }
            if satisfied {
                continue;
            }
            if count == 0 {
                return Some(false);
            }
            if count == 1 {
                let literal = unassigned.expect("unit literal");
                let var = literal.unsigned_abs() as usize;
                if assign[var] == 0 {
                    assign[var] = if literal > 0 { 1 } else { -1 };
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut chosen = None;
    for clause in clauses {
        let mut satisfied = false;
        let mut unassigned = None;
        for literal in clause {
            let var = literal.unsigned_abs() as usize;
            match assign[var] {
                0 => unassigned = Some(var),
                value => {
                    if (value > 0) == (*literal > 0) {
                        satisfied = true;
                        break;
                    }
                }
            }
        }
        if !satisfied {
            match unassigned {
                Some(var) => {
                    chosen = Some(var);
                    break;
                }
                None => return Some(false),
            }
        }
    }
    let Some(var) = chosen else {
        return Some(true);
    };
    for value in [1i8, -1i8] {
        *branches += 1;
        if *branches > MAX_CNF_BRANCHES {
            return None;
        }
        let mut branch = assign.to_vec();
        branch[var] = value;
        match cnf_sat_rec(clauses, &mut branch, steps, branches) {
            Some(false) => continue,
            other => return other,
        }
    }
    Some(false)
}

fn env_key(env: &BTreeMap<String, String>) -> Vec<(String, String)> {
    env.iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn collect_nnf_witnesses(
    formula: &Nnf,
    env: &BTreeMap<String, String>,
    base_terms: &[String],
    witnesses: &mut WitnessMap,
    all_terms: &mut BTreeSet<String>,
    next: &mut usize,
) -> Option<()> {
    match formula {
        Nnf::Lit(_) => Some(()),
        Nnf::And(items) | Nnf::Or(items) => {
            for item in items {
                collect_nnf_witnesses(item, env, base_terms, witnesses, all_terms, next)?;
            }
            Some(())
        }
        Nnf::Forall(var, body) => {
            if nnf_contains_exists(body) {
                for term in base_terms {
                    let mut next_env = env.clone();
                    next_env.insert(var.clone(), term.clone());
                    collect_nnf_witnesses(body, &next_env, base_terms, witnesses, all_terms, next)?;
                }
            }
            Some(())
        }
        Nnf::Exists(var, body) => {
            let key = (formula.clone(), env_key(env));
            let witness = if let Some(witness) = witnesses.get(&key) {
                witness.clone()
            } else {
                let witness = format!("w{}", *next);
                *next += 1;
                all_terms.insert(witness.clone());
                witnesses.insert(key, witness.clone());
                witness
            };
            let mut next_env = env.clone();
            next_env.insert(var.clone(), witness);
            collect_nnf_witnesses(body, &next_env, base_terms, witnesses, all_terms, next)
        }
    }
}

fn ground_nnf(
    formula: &Nnf,
    env: &BTreeMap<String, String>,
    base_terms: &[String],
    all_terms: &[String],
    witnesses: &WitnessMap,
) -> Option<Formula> {
    match formula {
        Nnf::Lit(Literal::Pos(atom)) => Some(Formula::Atom(ground_atom(atom, env)?)),
        Nnf::Lit(Literal::Neg(atom)) => Some(Formula::not(Formula::Atom(ground_atom(atom, env)?))),
        Nnf::And(items) => {
            let mut children = Vec::new();
            for item in items {
                children.push(ground_nnf(item, env, base_terms, all_terms, witnesses)?);
            }
            Some(Formula::and(children))
        }
        Nnf::Or(items) => {
            let mut children = Vec::new();
            for item in items {
                children.push(ground_nnf(item, env, base_terms, all_terms, witnesses)?);
            }
            Some(Formula::or(children))
        }
        Nnf::Forall(var, body) => {
            let inst_terms = if nnf_contains_exists(body) {
                base_terms
            } else {
                all_terms
            };
            let mut children = Vec::new();
            for term in inst_terms {
                let mut next_env = env.clone();
                next_env.insert(var.clone(), term.clone());
                children.push(ground_nnf(
                    body, &next_env, base_terms, all_terms, witnesses,
                )?);
            }
            Some(Formula::and(children))
        }
        Nnf::Exists(var, body) => {
            let key = (formula.clone(), env_key(env));
            let witness = witnesses.get(&key)?;
            let mut next_env = env.clone();
            next_env.insert(var.clone(), witness.clone());
            ground_nnf(body, &next_env, base_terms, all_terms, witnesses)
        }
    }
}

fn ground_atom(atom: &Atom, env: &BTreeMap<String, String>) -> Option<Atom> {
    let mut args = Vec::new();
    for arg in &atom.args {
        match arg {
            Term::Const(name) => args.push(Term::Const(name.clone())),
            Term::Var(name) => args.push(Term::Const(env.get(name)?.clone())),
        }
    }
    Some(Atom {
        predicate: atom.predicate.clone(),
        args,
    })
}

fn grounded_unsat_proof(formulas: &[Formula], budget: &mut Budget) -> bool {
    let nnfs: Vec<Nnf> = formulas.iter().map(|formula| nnf(formula, false)).collect();
    let mut constants = BTreeSet::new();
    for formula in formulas {
        collect_constants(formula, &mut constants);
    }
    let mut base_terms: Vec<String> = constants
        .into_iter()
        .filter_map(|term| match term {
            Term::Const(name) => Some(name),
            Term::Var(_) => None,
        })
        .collect();
    if base_terms.is_empty() {
        base_terms.push("c0".to_string());
    }
    let mut witnesses = BTreeMap::new();
    let mut all_terms_set: BTreeSet<String> = base_terms.iter().cloned().collect();
    let mut next = 0usize;
    for formula in &nnfs {
        if collect_nnf_witnesses(
            formula,
            &BTreeMap::new(),
            &base_terms,
            &mut witnesses,
            &mut all_terms_set,
            &mut next,
        )
        .is_none()
        {
            return false;
        }
    }
    let all_terms: Vec<String> = all_terms_set.into_iter().collect();
    let mut builder = CnfBuilder::new();
    for formula in &nnfs {
        let Some(grounded) = ground_nnf(
            formula,
            &BTreeMap::new(),
            &base_terms,
            &all_terms,
            &witnesses,
        ) else {
            return false;
        };
        let Some(literal) = builder.encode_ground(&grounded) else {
            return false;
        };
        builder.clauses.push(vec![literal]);
    }
    let variables = (builder.next_var - 1).max(0) as usize;
    matches!(cnf_sat(&builder.clauses, variables, budget), Some(false))
}

struct Decision {
    truth: Truth,
    proof_kind: &'static str,
    steps: usize,
    branches: usize,
    model_terms: Vec<usize>,
    model_gaps: Vec<(String, Vec<String>)>,
    trace: Vec<WitnessStep>,
}

fn sat_label(sat: &Sat) -> String {
    match sat {
        Sat::Model { terms, .. } => format!("model:{terms}"),
        Sat::Unsat => "unsat".to_string(),
        Sat::Unknown => "unknown".to_string(),
    }
}

fn decide(premises: &[Formula], query: &Formula) -> Result<Decision, (RefusalKind, String)> {
    let mut budget = Budget::default();
    let base = satisfiable(premises, None, &mut budget);
    record_trace(
        &mut budget,
        "tableau:premises",
        Vec::new(),
        sat_label(&base),
    );
    match base {
        Sat::Unsat => {
            return Err((
                RefusalKind::InconsistentPremises,
                "the premises are inconsistent".to_string(),
            ));
        }
        Sat::Unknown => {
            return Err((
                RefusalKind::TableauBound,
                "premise satisfiability exceeded the tableau bound".to_string(),
            ));
        }
        Sat::Model { .. } => {}
    }
    let with_not = satisfiable(premises, Some((query, false)), &mut budget);
    record_trace(
        &mut budget,
        "tableau:query-negated",
        vec!["query:negated".to_string()],
        sat_label(&with_not),
    );
    let with_yes = satisfiable(premises, Some((query, true)), &mut budget);
    record_trace(
        &mut budget,
        "tableau:query-affirmed",
        vec!["query:affirmed".to_string()],
        sat_label(&with_yes),
    );
    let (truth, proof_kind, model_terms, model_gaps) = match (&with_not, &with_yes) {
        (Sat::Unsat, _) => (Truth::True, "tableau", Vec::new(), Vec::new()),
        (_, Sat::Unsat) => (Truth::False, "tableau", Vec::new(), Vec::new()),
        (
            Sat::Model {
                terms: not_terms,
                literals: not_literals,
                ..
            },
            Sat::Model {
                terms: yes_terms,
                literals: yes_literals,
                ..
            },
        ) => (
            Truth::Uncertain,
            "model-pair",
            vec![*not_terms, *yes_terms],
            model_differences(not_literals, yes_literals),
        ),
        _ => {
            return Err((
                RefusalKind::TableauBound,
                "the tableau search exceeded its bound before a verdict".to_string(),
            ));
        }
    };
    record_trace(
        &mut budget,
        "tableau:decision",
        Vec::new(),
        format!("{}:{}", truth.label(), proof_kind),
    );
    Ok(Decision {
        truth,
        proof_kind,
        steps: budget.steps,
        branches: budget.branches,
        model_terms,
        model_gaps,
        trace: budget.trace,
    })
}

fn atom_label(atom: &Atom) -> String {
    let args: Vec<String> = atom
        .args
        .iter()
        .map(|arg| match arg {
            Term::Const(name) | Term::Var(name) => name.clone(),
        })
        .collect();
    if args.is_empty() {
        atom.predicate.clone()
    } else {
        format!("{}({})", atom.predicate, args.join(", "))
    }
}

fn literal_label(literal: &Literal) -> String {
    match literal {
        Literal::Pos(atom) => atom_label(atom),
        Literal::Neg(atom) => format!("not {}", atom_label(atom)),
    }
}

fn collect_negative_templates(formula: &Formula, out: &mut BTreeSet<Atom>) {
    match formula {
        Formula::Atom(_) => {}
        Formula::Not(inner) => match inner.as_ref() {
            Formula::Atom(atom) => {
                out.insert(atom.clone());
            }
            other => collect_negative_templates(other, out),
        },
        Formula::And(items) | Formula::Or(items) => {
            for item in items {
                collect_negative_templates(item, out);
            }
        }
        Formula::Implies(left, right) => {
            collect_negative_templates(left, out);
            collect_negative_templates(right, out);
        }
        Formula::Forall(_, body) | Formula::Exists(_, body) => {
            collect_negative_templates(body, out);
        }
    }
}

fn collect_vars(atom: &Atom, out: &mut Vec<String>) {
    for arg in &atom.args {
        if let Term::Var(name) = arg
            && !out.contains(name)
        {
            out.push(name.clone());
        }
    }
}

fn instantiate_negative_templates(
    premise_readings: &[(usize, Vec<Formula>)],
    query_readings: &[Formula],
) -> Vec<(String, Formula)> {
    let base: Vec<Formula> = premise_readings
        .iter()
        .filter_map(|(_, readings)| readings.first().cloned())
        .collect();
    let mut constants = BTreeSet::new();
    for formula in base.iter().chain(query_readings.iter()) {
        collect_constants(formula, &mut constants);
    }
    let constants: Vec<String> = constants
        .into_iter()
        .filter_map(|term| match term {
            Term::Const(name) => Some(name),
            Term::Var(_) => None,
        })
        .collect();
    if constants.is_empty() {
        return Vec::new();
    }
    let mut templates = BTreeSet::new();
    for (_, readings) in premise_readings {
        for formula in readings {
            collect_negative_templates(formula, &mut templates);
        }
    }
    let mut candidates = BTreeSet::new();
    for template in templates {
        let mut vars = Vec::new();
        collect_vars(&template, &mut vars);
        match vars.len() {
            0 => {
                candidates.insert(template);
            }
            1 => {
                for constant in &constants {
                    candidates.insert(substitute_atom(
                        &template,
                        &vars[0],
                        &Term::Const(constant.clone()),
                    ));
                }
            }
            2 if constants.len() <= 8 => {
                for first in &constants {
                    for second in &constants {
                        let mut atom =
                            substitute_atom(&template, &vars[0], &Term::Const(first.clone()));
                        atom = substitute_atom(&atom, &vars[1], &Term::Const(second.clone()));
                        candidates.insert(atom);
                    }
                }
            }
            _ => {}
        }
    }
    let mut assumptions = Vec::new();
    let mut selected = Vec::new();
    for atom in candidates {
        let negative = Formula::not(Formula::Atom(atom.clone()));
        if selected.contains(&negative) {
            continue;
        }
        let mut test = base.clone();
        test.extend(selected.iter().cloned());
        test.push(negative.clone());
        let mut budget = Budget::default();
        if matches!(satisfiable(&test, None, &mut budget), Sat::Model { .. }) {
            assumptions.push((format!("not {}", atom_label(&atom)), negative.clone()));
            selected.push(negative);
        }
    }
    assumptions
}

fn model_differences(
    left: &BTreeSet<Literal>,
    right: &BTreeSet<Literal>,
) -> Vec<(String, Vec<String>)> {
    let mut gaps = Vec::new();
    for literal in left.symmetric_difference(right).take(8) {
        let key = match literal {
            Literal::Pos(atom) | Literal::Neg(atom) => atom.predicate.clone(),
        };
        gaps.push((
            format!("models differ on {}", literal_label(literal)),
            vec![key],
        ));
    }
    gaps
}

// ---------------------------------------------------------------- lexicon

#[derive(Clone, Debug)]
struct LexEntry {
    variants: Vec<BTreeSet<String>>,
    key: String,
    head: bool,
    property: bool,
    verbal: bool,
}

#[derive(Clone, Debug, Default)]
struct Lexicon {
    entries: Vec<LexEntry>,
    next: usize,
}

impl Lexicon {
    fn matches(entry: &LexEntry, variants: &[BTreeSet<String>]) -> bool {
        entry.variants.len() == variants.len()
            && entry
                .variants
                .iter()
                .zip(variants)
                .all(|(left, right)| !left.is_disjoint(right))
    }

    fn find_any(&self, words: &[String]) -> Option<String> {
        if words.is_empty() {
            return None;
        }
        let variants: Vec<BTreeSet<String>> =
            words.iter().map(|word| token_variants(word)).collect();
        for entry in &self.entries {
            if Self::matches(entry, &variants) {
                return Some(entry.key.clone());
            }
        }
        None
    }

    fn find_prepositional_property(&self, prep: &str, words: &[String]) -> Option<String> {
        if words.is_empty() {
            return None;
        }
        let prep_variants = token_variants(prep);
        let word_variants: Vec<BTreeSet<String>> =
            words.iter().map(|word| token_variants(word)).collect();
        self.entries.iter().find_map(|entry| {
            if entry.variants.len() != word_variants.len() + 1
                || entry.variants[0].is_disjoint(&prep_variants)
            {
                return None;
            }
            let rest_matches = entry.variants[1..]
                .iter()
                .zip(word_variants.iter())
                .all(|(left, right)| !left.is_disjoint(right));
            rest_matches.then(|| entry.key.clone())
        })
    }

    fn has_head(&self, words: &[String]) -> bool {
        if words.is_empty() {
            return false;
        }
        let variants: Vec<BTreeSet<String>> =
            words.iter().map(|word| token_variants(word)).collect();
        self.entries
            .iter()
            .any(|entry| entry.head && Self::matches(entry, &variants))
    }

    fn intern(
        &mut self,
        words: &[String],
        as_property: bool,
        verbal: bool,
    ) -> Result<String, String> {
        if words.is_empty() {
            return Err("empty predicate phrase".to_string());
        }
        let variants: Vec<BTreeSet<String>> =
            words.iter().map(|word| token_variants(word)).collect();
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| Self::matches(entry, &variants))
        {
            if as_property {
                entry.property = true;
                entry.verbal |= verbal;
            } else {
                entry.head = true;
            }
            return Ok(entry.key.clone());
        }
        let key = format!("p{}:{}", self.next, words.join("_"));
        self.next += 1;
        self.entries.push(LexEntry {
            variants,
            key: key.clone(),
            head: !as_property,
            property: as_property,
            verbal: as_property && verbal,
        });
        Ok(key)
    }
}

fn irregular_variants(word: &str) -> Option<&'static str> {
    const PAIRS: &[(&str, &str)] = &[
        ("people", "person"),
        ("children", "child"),
        ("men", "man"),
        ("women", "woman"),
        ("mice", "mouse"),
        ("geese", "goose"),
        ("feet", "foot"),
        ("teeth", "tooth"),
        ("oxen", "ox"),
        ("indices", "index"),
        ("matrices", "matrix"),
        ("analyses", "analysis"),
        ("bases", "basis"),
        ("crises", "crisis"),
        ("criteria", "criterion"),
        ("phenomena", "phenomenon"),
    ];
    for (plural, singular) in PAIRS {
        if word == *plural {
            return Some(singular);
        }
        if word == *singular {
            return Some(plural);
        }
    }
    None
}

fn irregular_lemma(word: &str) -> Option<&'static str> {
    const PAIRS: &[(&str, &[&str])] = &[
        ("be", &["am", "is", "are", "was", "were", "been", "being"]),
        ("become", &["became", "become"]),
        ("begin", &["began", "begun"]),
        ("bite", &["bit", "bitten"]),
        ("blow", &["blew", "blown"]),
        ("break", &["broke", "broken"]),
        ("breed", &["bred"]),
        ("bring", &["brought"]),
        ("build", &["built"]),
        ("buy", &["bought"]),
        ("catch", &["caught"]),
        ("choose", &["chose", "chosen"]),
        ("come", &["came"]),
        ("cut", &["cut"]),
        ("deal", &["dealt"]),
        ("do", &["did", "done", "does"]),
        ("draw", &["drew", "drawn"]),
        ("drink", &["drank", "drunk"]),
        ("drive", &["drove", "driven"]),
        ("eat", &["ate", "eaten"]),
        ("fall", &["fell", "fallen"]),
        ("feed", &["fed"]),
        ("feel", &["felt"]),
        ("fight", &["fought"]),
        ("find", &["found"]),
        ("fly", &["flew", "flown"]),
        ("forget", &["forgot", "forgotten"]),
        ("freeze", &["froze", "frozen"]),
        ("get", &["got", "gotten"]),
        ("give", &["gave", "given"]),
        ("go", &["went", "gone"]),
        ("grow", &["grew", "grown"]),
        ("have", &["had", "has"]),
        ("hear", &["heard"]),
        ("hide", &["hid", "hidden"]),
        ("hit", &["hit"]),
        ("hold", &["held"]),
        ("hurt", &["hurt"]),
        ("keep", &["kept"]),
        ("know", &["knew", "known"]),
        ("lay", &["laid"]),
        ("lead", &["led"]),
        ("leave", &["left"]),
        ("lend", &["lent"]),
        ("let", &["let"]),
        ("lie", &["lay", "lain"]),
        ("lose", &["lost"]),
        ("make", &["made"]),
        ("mean", &["meant"]),
        ("meet", &["met"]),
        ("pay", &["paid"]),
        ("put", &["put"]),
        ("read", &["read"]),
        ("ride", &["rode", "ridden"]),
        ("ring", &["rang", "rung"]),
        ("rise", &["rose", "risen"]),
        ("run", &["ran"]),
        ("say", &["said"]),
        ("see", &["saw", "seen"]),
        ("sell", &["sold"]),
        ("send", &["sent"]),
        ("set", &["set"]),
        ("shake", &["shook", "shaken"]),
        ("shine", &["shone"]),
        ("shoot", &["shot"]),
        ("show", &["shown"]),
        ("shut", &["shut"]),
        ("sing", &["sang", "sung"]),
        ("sink", &["sank", "sunk"]),
        ("sit", &["sat"]),
        ("sleep", &["slept"]),
        ("speak", &["spoke", "spoken"]),
        ("spend", &["spent"]),
        ("stand", &["stood"]),
        ("steal", &["stole", "stolen"]),
        ("strike", &["struck", "stricken"]),
        ("sweep", &["swept"]),
        ("swim", &["swam", "swum"]),
        ("take", &["took", "taken"]),
        ("teach", &["taught"]),
        ("tear", &["tore", "torn"]),
        ("tell", &["told"]),
        ("think", &["thought"]),
        ("throw", &["threw", "thrown"]),
        ("understand", &["understood"]),
        ("wake", &["woke", "woken"]),
        ("wear", &["wore", "worn"]),
        ("win", &["won"]),
        ("write", &["wrote", "written"]),
    ];
    for (base, forms) in PAIRS {
        if forms.contains(&word) {
            return Some(base);
        }
    }
    None
}

fn is_passive_participle(word: &str) -> bool {
    word.len() > 3 && word.ends_with("ed")
        || irregular_lemma(word).is_some()
        || word
            .split('-')
            .any(|part| part.len() > 3 && part.ends_with("ed") || irregular_lemma(part).is_some())
}

fn is_irregular_plural(word: &str) -> bool {
    matches!(
        word,
        "people"
            | "children"
            | "men"
            | "women"
            | "mice"
            | "geese"
            | "feet"
            | "teeth"
            | "oxen"
            | "indices"
            | "matrices"
            | "analyses"
            | "bases"
            | "crises"
            | "criteria"
            | "phenomena"
            | "police"
            | "cattle"
            | "media"
            | "data"
            | "series"
            | "species"
            | "fish"
            | "sheep"
            | "deer"
            | "aircraft"
            | "offspring"
            | "headquarters"
    )
}

fn is_irregular_past(word: &str) -> bool {
    matches!(
        word,
        "read"
            | "left"
            | "put"
            | "cut"
            | "let"
            | "set"
            | "hit"
            | "hurt"
            | "cost"
            | "burst"
            | "cast"
            | "split"
            | "spread"
            | "bet"
            | "shut"
            | "shed"
            | "thrust"
            | "broadcast"
            | "forecast"
            | "upset"
            | "quit"
            | "rid"
            | "slid"
            | "hung"
            | "dug"
            | "stuck"
            | "struck"
            | "swung"
            | "brought"
            | "bought"
            | "caught"
            | "taught"
            | "thought"
            | "fought"
            | "sought"
            | "felt"
            | "kept"
            | "slept"
            | "swept"
            | "wept"
            | "met"
            | "sent"
            | "spent"
            | "built"
            | "lent"
            | "bent"
            | "meant"
            | "dealt"
            | "heard"
            | "held"
            | "told"
            | "sold"
            | "stood"
            | "understood"
            | "found"
            | "bound"
            | "wound"
            | "ground"
            | "fed"
            | "led"
            | "fled"
            | "bled"
            | "sped"
            | "lit"
            | "sat"
            | "ran"
            | "sang"
            | "rang"
            | "swam"
            | "began"
            | "drank"
            | "sank"
            | "shrank"
            | "threw"
            | "drew"
            | "grew"
            | "knew"
            | "flew"
            | "blew"
            | "gave"
            | "took"
            | "shook"
            | "drove"
            | "wrote"
            | "rode"
            | "rose"
            | "chose"
            | "froze"
            | "spoke"
            | "broke"
            | "woke"
            | "stole"
            | "hid"
            | "bit"
            | "ate"
            | "saw"
            | "came"
            | "became"
            | "went"
            | "made"
            | "said"
            | "paid"
            | "laid"
            | "won"
            | "lost"
            | "beaten"
            | "broken"
            | "chosen"
    )
}

fn is_preposition(word: &str) -> bool {
    matches!(
        word,
        "of" | "in"
            | "on"
            | "at"
            | "to"
            | "from"
            | "with"
            | "by"
            | "for"
            | "about"
            | "into"
            | "onto"
            | "over"
            | "under"
            | "after"
            | "before"
            | "between"
            | "among"
            | "through"
            | "during"
            | "without"
            | "within"
            | "against"
            | "across"
            | "behind"
            | "below"
            | "beneath"
            | "beside"
            | "besides"
            | "beyond"
            | "inside"
            | "outside"
            | "near"
            | "off"
            | "toward"
            | "towards"
            | "upon"
            | "per"
            | "via"
    )
}

fn is_bad_subject_end(token: &str) -> bool {
    token == ","
        || matches!(
            token,
            "a" | "an"
                | "the"
                | "this"
                | "that"
                | "these"
                | "those"
                | "who"
                | "whom"
                | "whose"
                | "which"
                | "what"
                | "and"
                | "or"
                | "but"
                | "nor"
                | "if"
                | "then"
                | "than"
                | "as"
                | "because"
                | "while"
                | "when"
                | "where"
                | "whereas"
                | "although"
                | "though"
                | "unless"
                | "until"
                | "whether"
                | "not"
                | "never"
                | "no"
                | "of"
                | "in"
                | "on"
                | "at"
                | "to"
                | "from"
                | "with"
                | "by"
                | "for"
                | "about"
                | "into"
                | "onto"
                | "over"
                | "under"
                | "after"
                | "before"
                | "between"
                | "among"
                | "through"
                | "during"
                | "without"
                | "within"
                | "against"
                | "across"
                | "behind"
                | "below"
                | "beneath"
                | "beside"
                | "besides"
                | "beyond"
                | "inside"
                | "outside"
                | "near"
                | "off"
                | "toward"
                | "towards"
                | "upon"
                | "per"
                | "via"
        )
        || is_aux(token)
}

fn token_variants(token: &str) -> BTreeSet<String> {
    let word = token.to_ascii_lowercase();
    let mut out = BTreeSet::new();
    if word.is_empty() {
        return out;
    }
    out.insert(word.clone());
    if let Some(other) = irregular_variants(&word) {
        out.insert(other.to_string());
    }
    if let Some(base) = irregular_lemma(&word) {
        out.insert(base.to_string());
    }
    if word.len() > 3 && word.ends_with("ies") {
        out.insert(format!("{}y", &word[..word.len() - 3]));
    }
    if word.len() > 3 && word.ends_with("ied") {
        out.insert(format!("{}y", &word[..word.len() - 3]));
    }
    if word.len() > 4 && word.ends_with("oes") {
        out.insert(word[..word.len() - 2].to_string());
    }
    if word.len() > 3
        && word.ends_with("es")
        && ["s", "x", "z", "ch", "sh"]
            .iter()
            .any(|suffix| word[..word.len() - 2].ends_with(suffix))
    {
        out.insert(word[..word.len() - 2].to_string());
    }
    if word.len() > 2
        && word.ends_with('s')
        && !word.ends_with("ss")
        && !word.ends_with("us")
        && !word.ends_with("is")
    {
        out.insert(word[..word.len() - 1].to_string());
    }
    if word.len() > 3 && word.ends_with("ed") {
        out.insert(word[..word.len() - 2].to_string());
        if word.len() > 4 {
            out.insert(word[..word.len() - 1].to_string());
        }
    }
    if word.len() > 4 && word.ends_with("ing") {
        let base = &word[..word.len() - 3];
        out.insert(base.to_string());
        let bytes = base.as_bytes();
        if bytes.len() >= 2 && bytes[bytes.len() - 1] == bytes[bytes.len() - 2] {
            out.insert(base[..base.len() - 1].to_string());
        }
        if base.chars().last().is_some_and(|ch| !"aeiou".contains(ch)) {
            out.insert(format!("{base}e"));
        }
    }
    out
}

fn is_light_class_head(token: &str) -> bool {
    let variants = token_variants(token);
    variants.contains("thing") || variants.contains("people")
}

fn is_stop_word(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "am"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "have"
            | "has"
            | "had"
            | "do"
            | "does"
            | "did"
            | "will"
            | "shall"
            | "cannot"
            | "ought"
            | "i"
            | "me"
            | "my"
            | "mine"
            | "we"
            | "us"
            | "our"
            | "ours"
            | "you"
            | "your"
            | "yours"
            | "he"
            | "him"
            | "his"
            | "she"
            | "her"
            | "hers"
            | "it"
            | "its"
            | "they"
            | "them"
            | "their"
            | "theirs"
            | "this"
            | "that"
            | "these"
            | "those"
            | "who"
            | "whom"
            | "whose"
            | "which"
            | "what"
            | "someone"
            | "somebody"
            | "something"
            | "anyone"
            | "anybody"
            | "anything"
            | "everyone"
            | "everybody"
            | "everything"
            | "nobody"
            | "nothing"
            | "none"
            | "and"
            | "or"
            | "but"
            | "nor"
            | "so"
            | "if"
            | "then"
            | "than"
            | "as"
            | "because"
            | "while"
            | "when"
            | "where"
            | "whereas"
            | "although"
            | "though"
            | "unless"
            | "until"
            | "whether"
            | "not"
            | "never"
            | "no"
            | "neither"
            | "either"
            | "both"
    )
}

fn content_words(tokens: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for token in tokens {
        if token == "," {
            continue;
        }
        for part in token.split('-') {
            if !part.is_empty() && !is_stop_word(part) {
                out.push(part.to_string());
            }
        }
    }
    out
}

fn is_pronoun(token: &str) -> bool {
    matches!(
        token,
        "he" | "she" | "they" | "it" | "his" | "her" | "their" | "its" | "we" | "you" | "i"
    )
}

fn is_relative_marker(token: &str) -> bool {
    crate::local_frame::RELATIVE_MARKERS.contains(&token)
}

fn is_modal(token: &str) -> bool {
    matches!(
        token,
        "can" | "could" | "may" | "might" | "must" | "would" | "should"
    )
}

fn is_strip_aux(token: &str) -> bool {
    matches!(
        token,
        "is" | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "have"
            | "has"
            | "had"
            | "do"
            | "does"
            | "did"
            | "will"
            | "shall"
    )
}

fn is_aux(token: &str) -> bool {
    is_strip_aux(token) || is_modal(token)
}

fn is_function_start(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "this"
            | "that"
            | "these"
            | "those"
            | "my"
            | "your"
            | "his"
            | "her"
            | "its"
            | "our"
            | "their"
            | "i"
            | "me"
            | "we"
            | "us"
            | "you"
            | "he"
            | "him"
            | "she"
            | "it"
            | "they"
            | "them"
            | "who"
            | "whom"
            | "whose"
            | "which"
            | "what"
            | "someone"
            | "somebody"
            | "something"
            | "anyone"
            | "anybody"
            | "anything"
            | "everyone"
            | "everybody"
            | "everything"
            | "nobody"
            | "nothing"
            | "none"
            | "some"
            | "any"
            | "every"
            | "each"
            | "all"
            | "no"
            | "not"
            | "never"
            | "and"
            | "or"
            | "but"
            | "nor"
            | "if"
            | "then"
            | "than"
            | "as"
            | "because"
            | "while"
            | "when"
            | "where"
            | "whereas"
            | "although"
            | "though"
            | "unless"
            | "until"
            | "whether"
            | "of"
            | "in"
            | "on"
            | "at"
            | "to"
            | "from"
            | "with"
            | "by"
            | "for"
            | "about"
            | "into"
            | "onto"
            | "over"
            | "under"
            | "after"
            | "before"
            | "between"
            | "among"
            | "through"
            | "during"
            | "without"
            | "within"
            | "against"
            | "across"
            | "behind"
            | "below"
            | "beneath"
            | "beside"
            | "besides"
            | "beyond"
            | "inside"
            | "outside"
            | "near"
            | "off"
            | "toward"
            | "towards"
            | "upon"
            | "per"
            | "via"
            | "both"
            | "either"
            | "neither"
            | "another"
            | "other"
            | "such"
            | "very"
    )
}

fn is_closed_class_word(word: &str) -> bool {
    is_function_start(word) || is_stop_word(word) || is_aux(word) || is_pronoun(word)
}

fn is_object_determiner(token: &str) -> bool {
    matches!(
        token,
        "the"
            | "a"
            | "an"
            | "both"
            | "this"
            | "that"
            | "these"
            | "those"
            | "some"
            | "certain"
            | "all"
            | "every"
            | "each"
            | "any"
            | "no"
            | "my"
            | "your"
            | "his"
            | "her"
            | "its"
            | "our"
            | "their"
    )
}

fn is_comparative_marker(token: &str) -> bool {
    matches!(
        token,
        "than" | "as" | "more" | "less" | "most" | "least" | "better" | "worse"
    )
}

fn is_leading_adverb(token: &str) -> bool {
    (token.len() > 2 && token.ends_with("ly"))
        || matches!(
            token,
            "often"
                | "always"
                | "usually"
                | "sometimes"
                | "ever"
                | "also"
                | "just"
                | "still"
                | "already"
                | "again"
                | "soon"
                | "once"
                | "twice"
                | "well"
                | "quite"
                | "rather"
                | "too"
                | "so"
                | "more"
                | "less"
                | "most"
                | "least"
        )
}

fn leading_adverb_count(tokens: &[String]) -> usize {
    tokens
        .iter()
        .take_while(|token| is_leading_adverb(token))
        .count()
}

fn is_relation_particle(token: &str) -> bool {
    matches!(
        token,
        "up" | "down" | "out" | "off" | "back" | "away" | "around" | "apart" | "over" | "through"
    )
}

fn is_linking_verb(token: &str) -> bool {
    matches!(
        token,
        "seem"
            | "seems"
            | "seemed"
            | "become"
            | "becomes"
            | "became"
            | "remain"
            | "remains"
            | "remained"
            | "stay"
            | "stays"
            | "stayed"
            | "appear"
            | "appears"
            | "appeared"
            | "look"
            | "looks"
            | "looked"
            | "feel"
            | "feels"
            | "felt"
            | "sound"
            | "sounds"
            | "sounded"
            | "smell"
            | "smells"
            | "smelled"
            | "taste"
            | "tastes"
            | "tasted"
    )
}

fn is_postmodifier_start(token: &str) -> bool {
    is_passive_participle(token)
        || (token.len() > 4 && token.ends_with("ing"))
        || matches!(token, "born" | "known" | "based")
}

fn is_object_pronoun(token: &str) -> bool {
    matches!(
        token,
        "it" | "them"
            | "him"
            | "me"
            | "us"
            | "you"
            | "myself"
            | "themselves"
            | "himself"
            | "herself"
            | "itself"
    )
}

fn relative_has_explicit_subject(tokens: &[String]) -> bool {
    let Some(first) = tokens.first() else {
        return false;
    };
    if is_aux(first) || is_linking_verb(first) || is_leading_adverb(first) {
        return false;
    }
    if is_object_determiner(first) || is_pronoun(first) {
        return true;
    }
    tokens.iter().enumerate().skip(1).any(|(index, token)| {
        let finite = is_aux(token)
            || is_irregular_past(token)
            || index == 1 && token.len() > 3 && token.ends_with("ed");
        finite
            && !{
                let previous = &tokens[index - 1];
                is_leading_adverb(previous)
                    || is_aux(previous)
                    || is_conjunction(previous)
                    || is_preposition(previous)
                    || matches!(previous.as_str(), "," | "not" | "never" | "to")
            }
    })
}

fn object_relative_split(tokens: &[String]) -> Option<(&[String], &[String])> {
    let tokens = trim_commas(tokens);
    if tokens.len() < 3 {
        return None;
    }
    let marker = tokens
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(index, token)| {
            crate::local_frame::OBJECT_RELATIVE_MARKERS
                .contains(&token.as_str())
                .then_some(index)
        })?;
    let head = trim_commas(&tokens[..marker]);
    let rel = trim_commas(&tokens[marker + 1..]);
    if head.is_empty() || rel.is_empty() {
        return None;
    }
    if head
        .last()
        .is_some_and(|token| is_aux(token) || is_preposition(token))
    {
        return None;
    }
    if content_words(head).is_empty() || content_words(rel).is_empty() {
        return None;
    }
    if rel.last().is_some_and(|token| is_bad_subject_end(token)) {
        return None;
    }
    if relative_has_explicit_subject(rel) {
        return None;
    }
    Some((head, rel))
}

fn object_np_supported(tokens: &[String]) -> bool {
    let tokens = trim_commas(tokens);
    if tokens.is_empty() {
        return false;
    }
    if tokens.iter().enumerate().any(|(index, token)| {
        (is_relative_marker(token) && !(index == 0 && token == "that"))
            || matches!(
                token.as_str(),
                "if" | "unless"
                    | "because"
                    | "while"
                    | "when"
                    | "where"
                    | "whereas"
                    | "although"
                    | "though"
                    | "then"
                    | "whether"
                    | "and"
                    | "or"
                    | "but"
                    | "nor"
            )
            || is_aux(token)
    }) {
        return false;
    }
    if tokens.first().is_some_and(|token| {
        is_object_pronoun(token)
            || is_preposition(token)
            || (is_closed_class_word(token) && !is_object_determiner(token))
    }) {
        return false;
    }
    !tokens.iter().any(|token| is_comparative_marker(token))
}

fn object_plural(tokens: &[String]) -> bool {
    let tokens: Vec<&String> = tokens
        .iter()
        .filter(|token| token.as_str() != ",")
        .collect();
    let Some(last) = tokens.last().map(|token| token.as_str()) else {
        return false;
    };
    if is_irregular_plural(last) {
        return true;
    }
    if (last.len() > 3 && last.ends_with("men")) || last.ends_with("people") {
        return true;
    }
    last.len() > 2
        && last.ends_with('s')
        && !last.ends_with("ss")
        && !last.ends_with("us")
        && !last.ends_with("is")
}

fn coordinated_ground_parts(head: &[String]) -> Option<Vec<Vec<String>>> {
    let cleaned: Vec<String> = head
        .iter()
        .filter(|token| token.as_str() != ",")
        .cloned()
        .collect();
    let parts = split_all_on_word(&cleaned, "and");
    if parts.len() < 2 {
        return None;
    }
    for part in &parts {
        if part.is_empty() {
            return None;
        }
        if part.iter().any(|token| {
            is_aux(token)
                || is_relative_marker(token)
                || is_preposition(token)
                || is_object_determiner(token)
                || matches!(
                    token.as_str(),
                    "if" | "when" | "while" | "because" | "then" | "that"
                )
        }) {
            return None;
        }
        let last = part.last().map(String::as_str)?;
        if is_irregular_plural(last)
            || (last.len() > 2
                && last.ends_with('s')
                && !last.ends_with("ss")
                && !last.ends_with("us")
                && !last.ends_with("is"))
        {
            return None;
        }
        if is_bad_subject_end(last) {
            return None;
        }
    }
    Some(parts)
}

fn temporal_quantifier_object(tokens: &[String]) -> bool {
    let tokens = trim_commas(tokens);
    let first = tokens.first().map(String::as_str).unwrap_or("");
    if !matches!(
        first,
        "all" | "every" | "each" | "any" | "some" | "this" | "that"
    ) {
        return false;
    }
    let next = tokens.get(1).map(String::as_str).unwrap_or("");
    matches!(
        next,
        "day"
            | "days"
            | "week"
            | "weeks"
            | "month"
            | "months"
            | "year"
            | "years"
            | "morning"
            | "mornings"
            | "evening"
            | "evenings"
            | "night"
            | "nights"
            | "afternoon"
            | "afternoons"
            | "time"
            | "times"
            | "hour"
            | "hours"
            | "minute"
            | "minutes"
            | "moment"
            | "moments"
            | "weekend"
            | "weekends"
            | "monday"
            | "tuesday"
            | "wednesday"
            | "thursday"
            | "friday"
            | "saturday"
            | "sunday"
            | "summer"
            | "winter"
            | "spring"
            | "autumn"
            | "fall"
    )
}

fn classify_relation_tokens(
    tokens: &[String],
    passive: bool,
) -> Result<Option<Vec<String>>, String> {
    let tokens = trim_commas(tokens);
    if tokens.is_empty() {
        return Ok(None);
    }
    let core: Vec<&String> = tokens
        .iter()
        .filter(|token| token.as_str() != "," && !is_leading_adverb(token))
        .collect();
    if core.is_empty() {
        return Ok(None);
    }
    if core.iter().any(|token| is_object_determiner(token)) {
        return Ok(None);
    }
    let verb = core[0].as_str();
    if is_closed_class_word(verb)
        || is_object_determiner(verb)
        || verb.chars().any(|ch| ch.is_ascii_digit())
        || is_relative_marker(verb)
    {
        return Ok(None);
    }
    if passive {
        if !is_passive_participle(verb) {
            return Ok(None);
        }
    } else if is_linking_verb(verb) {
        return Ok(None);
    }
    if core.len() == 1 {
        return Ok(Some(content_words(tokens)));
    }
    if core.len() == 2 {
        if is_relation_particle(core[1].as_str()) {
            return Ok(Some(content_words(tokens)));
        }
        if passive
            || is_preposition(core[1].as_str())
            || is_conjunction(core[1].as_str())
            || is_aux(core[1].as_str())
            || is_object_determiner(core[1].as_str())
            || is_relative_marker(core[1].as_str())
        {
            return Ok(None);
        }
        return Err("relation arity above two is outside the fragment".to_string());
    }
    if passive
        || core[1..]
            .iter()
            .any(|token| is_preposition(token) || is_conjunction(token))
    {
        return Ok(None);
    }
    Err("relation arity above two is outside the fragment".to_string())
}
fn named_appositive_object(tokens: &[String]) -> Option<(&[String], &[String])> {
    let tokens = trim_commas(tokens);
    if tokens.len() < 4 || !matches!(tokens.first()?.as_str(), "a" | "an") {
        return None;
    }
    let marker = tokens
        .iter()
        .enumerate()
        .skip(2)
        .find_map(|(index, token)| matches!(token.as_str(), "called" | "named").then_some(index))?;
    let class_tokens = trim_commas(&tokens[1..marker]);
    let name_tokens = trim_commas(&tokens[marker + 1..]);
    if class_tokens.is_empty() || name_tokens.is_empty() {
        return None;
    }
    Some((class_tokens, name_tokens))
}

fn is_temporal_phrase(tokens: &[String]) -> bool {
    !tokens.is_empty()
        && tokens.iter().all(|token| token != ",")
        && tokens.iter().any(|token| {
            token.chars().any(|ch| ch.is_ascii_digit())
                || matches!(
                    token.as_str(),
                    "january"
                        | "february"
                        | "march"
                        | "april"
                        | "may"
                        | "june"
                        | "july"
                        | "august"
                        | "september"
                        | "october"
                        | "november"
                        | "december"
                        | "spring"
                        | "summer"
                        | "fall"
                        | "autumn"
                        | "winter"
                        | "morning"
                        | "afternoon"
                        | "evening"
                        | "night"
                        | "today"
                        | "yesterday"
                        | "tomorrow"
                        | "week"
                        | "weekend"
                        | "century"
                        | "monday"
                        | "tuesday"
                        | "wednesday"
                        | "thursday"
                        | "friday"
                        | "saturday"
                        | "sunday"
                )
        })
}

fn is_conjunction(token: &str) -> bool {
    matches!(token, "and" | "or" | "but" | "nor")
}

// ---------------------------------------------------------------- tokenizer

fn normalize_tokens(raw: &str) -> Vec<String> {
    let trimmed = raw.trim_start();
    let raw = if let Some(rest) = trimmed.strip_prefix('[') {
        match rest.find(']') {
            Some(end) => &rest[end + 1..],
            None => trimmed,
        }
    } else {
        trimmed
    };
    let lowered = raw.to_lowercase().replace('’', "'");
    let mut raw_tokens = Vec::new();
    let mut current = String::new();
    for ch in lowered.chars() {
        if ch.is_alphanumeric() || ch == '\'' || ch == '_' || ch == '-' {
            current.push(ch);
        } else if ch == ',' {
            if !current.is_empty() {
                raw_tokens.push(std::mem::take(&mut current));
            }
            raw_tokens.push(",".to_string());
        } else if !current.is_empty() {
            raw_tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        raw_tokens.push(current);
    }
    let mut out = Vec::new();
    for token in raw_tokens {
        if token == "," {
            out.push(token);
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if lower == "cannot" {
            out.push("can".to_string());
            out.push("not".to_string());
            continue;
        }
        if let Some(base) = lower.strip_suffix("n't") {
            let replacement = match base {
                "ca" => None,
                "wo" => Some(("will", "not")),
                "sha" => Some(("shall", "not")),
                _ => Some((base, "not")),
            };
            if base == "ca" {
                out.push("can".to_string());
                out.push("not".to_string());
            } else if let Some((head, tail)) = replacement {
                out.push(head.to_string());
                out.push(tail.to_string());
            }
            continue;
        }
        if let Some(base) = lower.strip_suffix("'s") {
            let expanded = match base {
                "it" | "that" | "there" | "he" | "she" | "who" | "what" | "here" => {
                    Some((base, "is"))
                }
                "let" => Some(("let", "us")),
                _ => None,
            };
            if let Some((head, tail)) = expanded {
                out.push(head.to_string());
                out.push(tail.to_string());
            } else if !base.is_empty() {
                out.push(base.to_string());
            }
            continue;
        }
        for (suffix, expansion) in [
            ("'re", "are"),
            ("'ve", "have"),
            ("'ll", "will"),
            ("'d", "would"),
            ("'m", "am"),
        ] {
            if let Some(base) = lower.strip_suffix(suffix) {
                if !base.is_empty() {
                    out.push(base.to_string());
                    out.push(expansion.to_string());
                }
                break;
            }
        }
        if lower.ends_with("'re")
            || lower.ends_with("'ve")
            || lower.ends_with("'ll")
            || lower.ends_with("'d")
            || lower.ends_with("'m")
        {
            continue;
        }
        let cleaned = lower.replace('\'', "");
        if !cleaned.is_empty() {
            out.push(cleaned);
        }
    }
    while out.first().is_some_and(|token| token == ",") {
        out.remove(0);
    }
    while out.last().is_some_and(|token| token == ",") {
        out.pop();
    }
    out
}

// ---------------------------------------------------------------- parser

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SubjectNumber {
    Singular,
    Plural,
    Ambiguous,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VerbForm {
    Singular,
    Plural,
    Neutral,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QuantifierKind {
    Forall,
    NegForall,
    Exists,
    Indefinite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum QuantifierHead {
    Ordinary,
    Special,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObjectQuantifier {
    Exists,
    Forall,
    NegForall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImplicationMode {
    If,
    OnlyIf,
    Biconditional,
}

#[derive(Clone, Debug)]
struct Split {
    subject: Vec<String>,
    main: Vec<String>,
    number: SubjectNumber,
    tier: u8,
    coordinator: bool,
}

#[derive(Clone, Debug)]
struct SubjectShape {
    special: bool,
    head: Vec<String>,
    rel: Option<Vec<String>>,
    modifier: Option<Vec<String>>,
    number: SubjectNumber,
}

/// One reading algebra: every constructor composes formulas through these
/// operations so guards, quantifiers, conjunction, disjunction, implication,
/// and negation have one shape across the reader.
#[derive(Clone, Copy, Debug, Default)]
struct ReadingAlgebra;

impl ReadingAlgebra {
    fn atom(atom: Atom) -> Formula {
        Formula::Atom(atom)
    }

    fn not(formula: Formula) -> Formula {
        Formula::not(formula)
    }

    fn and(left: Formula, right: Formula) -> Formula {
        Formula::and(vec![left, right])
    }

    fn and_all(items: Vec<Formula>) -> Formula {
        Formula::and(items)
    }

    fn or(left: Formula, right: Formula) -> Formula {
        Formula::or(vec![left, right])
    }

    fn implies(left: Formula, right: Formula) -> Formula {
        Formula::implies(left, right)
    }

    fn forall(var: &str, body: Formula) -> Formula {
        Formula::Forall(var.to_string(), Box::new(body))
    }

    fn exists(var: &str, body: Formula) -> Formula {
        Formula::Exists(var.to_string(), Box::new(body))
    }

    fn map_not(items: Vec<Formula>) -> Vec<Formula> {
        items.into_iter().map(Formula::not).collect()
    }

    fn product_and(left: &[Formula], right: &[Formula]) -> Vec<Formula> {
        let mut out = Vec::new();
        for l in left {
            for r in right {
                out.push(Self::and(l.clone(), r.clone()));
            }
        }
        out
    }

    fn product_or(left: &[Formula], right: &[Formula]) -> Vec<Formula> {
        let mut out = Vec::new();
        for l in left {
            for r in right {
                out.push(Self::or(l.clone(), r.clone()));
            }
        }
        out
    }

    fn product_implies(left: &[Formula], right: &[Formula]) -> Vec<Formula> {
        let mut out = Vec::new();
        for l in left {
            for r in right {
                out.push(Self::implies(l.clone(), r.clone()));
            }
        }
        out
    }
}

#[derive(Clone, Debug)]
struct Parser {
    lex: Lexicon,
    argument: ArgumentLexicon,
    frames: LocalFrameLedger,
    fresh: usize,
    known_constants: BTreeSet<String>,
    anaphor: Option<Term>,
    direction_disjoint: bool,
    decompose: bool,
    sentence_possessive: bool,
    disabled_constructors: BTreeSet<FrameConstructorKind>,
    learned_rewrites: Vec<LearnedRewrite>,
    current_line: Option<usize>,
    current_span: String,
    sentence_rules: BTreeSet<String>,
    sentence_frames: BTreeSet<String>,
    sentence_guards: BTreeSet<String>,
    sentence_atoms: BTreeSet<String>,
    sentence_ambiguities: BTreeSet<String>,
    last_reading: Option<ReadingProvenance>,
}

impl Parser {
    fn new() -> Self {
        Self {
            lex: Lexicon::default(),
            argument: ArgumentLexicon::new(),
            frames: LocalFrameLedger::default(),
            fresh: 0,
            known_constants: BTreeSet::new(),
            anaphor: None,
            direction_disjoint: false,
            decompose: true,
            sentence_possessive: false,
            disabled_constructors: BTreeSet::new(),
            learned_rewrites: Vec::new(),
            current_line: None,
            current_span: "inline".to_string(),
            sentence_rules: BTreeSet::new(),
            sentence_frames: BTreeSet::new(),
            sentence_guards: BTreeSet::new(),
            sentence_atoms: BTreeSet::new(),
            sentence_ambiguities: BTreeSet::new(),
            last_reading: None,
        }
    }

    fn fresh_var(&mut self, prefix: &str) -> String {
        let name = format!("{prefix}{}", self.fresh);
        self.fresh += 1;
        name
    }

    fn constant(&mut self, tokens: &[String]) -> Result<String, String> {
        let key = constant_key(tokens)?;
        self.known_constants.insert(key.clone());
        Ok(key)
    }

    fn set_source(&mut self, line: Option<usize>, span: String) {
        self.current_line = line;
        self.current_span = span;
    }

    fn last_reading(&self) -> Option<ReadingProvenance> {
        self.last_reading.clone()
    }

    fn note_rule(&mut self, rule: RuleId) {
        self.sentence_rules.insert(rule.code().to_string());
    }

    fn note_ambiguity(&mut self, kind: AmbiguityKind) {
        self.sentence_ambiguities.insert(kind.code().to_string());
    }

    fn collect_formula_atoms(formula: &Formula, out: &mut Vec<(String, usize)>) {
        match formula {
            Formula::Atom(atom) => out.push((atom.predicate.clone(), atom.args.len())),
            Formula::Not(inner) => Self::collect_formula_atoms(inner, out),
            Formula::And(items) | Formula::Or(items) => {
                for item in items {
                    Self::collect_formula_atoms(item, out);
                }
            }
            Formula::Implies(left, right) => {
                Self::collect_formula_atoms(left, out);
                Self::collect_formula_atoms(right, out);
            }
            Formula::Forall(_, body) | Formula::Exists(_, body) => {
                Self::collect_formula_atoms(body, out);
            }
        }
    }

    fn note_formula_atoms(&mut self, formula: &Formula) {
        let mut keys = Vec::new();
        Self::collect_formula_atoms(formula, &mut keys);
        let span = self.current_span.clone();
        for (key, arity) in keys {
            self.frames.claim_atom(&key, arity, &span);
            self.sentence_frames.insert(key.clone());
            self.sentence_atoms.insert(key);
        }
    }

    fn note_guard_formula(&mut self, formula: &Formula, rule: RuleId) {
        let mut keys = Vec::new();
        Self::collect_formula_atoms(formula, &mut keys);
        for (key, _) in keys {
            self.sentence_guards.insert(key);
        }
        self.note_rule(rule);
        self.note_formula_atoms(formula);
    }

    #[allow(clippy::too_many_arguments)]
    fn intern_frame(
        &mut self,
        words: &[String],
        as_property: bool,
        verbal: bool,
        arity: usize,
        roles: &[SemanticRole],
        direction: RelationDirection,
        guard: Option<&str>,
        rule: RuleId,
    ) -> Result<String, String> {
        let key = self.lex.intern(words, as_property, verbal)?;
        let span = self.current_span.clone();
        self.frames
            .observe(&key, words, arity, roles, direction, guard, rule, &span);
        self.note_rule(rule);
        self.sentence_frames.insert(key.clone());
        Ok(key)
    }

    fn parse_sentence(&mut self, raw: &str) -> Result<Vec<Formula>, String> {
        self.sentence_rules.clear();
        self.sentence_frames.clear();
        self.sentence_guards.clear();
        self.sentence_atoms.clear();
        self.sentence_ambiguities.clear();
        self.last_reading = None;
        let lowered = raw.to_ascii_lowercase();
        let previous_possessive = self.sentence_possessive;
        self.sentence_possessive = lowered.contains("'s")
            || lowered.contains("\u{2019}s")
            || lowered.contains("s'")
            || lowered.contains("s\u{2019}");
        let parsed = (|| {
            for spec in crate::local_frame::RAW_FRAME_RULES {
                let maybe = match spec.kind {
                    RawFrameKind::NamedList => self.build_named_list_frame(raw, spec)?,
                    RawFrameKind::PossessivePartitive => {
                        self.build_possessive_partitive_frame(raw, spec)?
                    }
                };
                if let Some(readings) = maybe {
                    self.note_rule(spec.rule);
                    return Ok(readings);
                }
            }
            let tokens = normalize_tokens(raw);
            if tokens.is_empty() {
                return Err("empty sentence".to_string());
            }
            let readings = self.parse_tokens(&tokens)?;
            let mut readings = dedup_formulas(readings);
            if readings.is_empty() {
                return Err("sentence has no readings".to_string());
            }
            if readings.len() > MAX_SENTENCE_READINGS {
                readings.truncate(MAX_SENTENCE_READINGS);
                return Err("too many alternative readings for one sentence".to_string());
            }
            Ok(readings)
        })();
        self.sentence_possessive = previous_possessive;
        if let Ok(readings) = &parsed {
            for formula in readings {
                self.note_formula_atoms(formula);
            }
            let ambiguity = if self.sentence_ambiguities.is_empty() {
                None
            } else {
                Some(
                    self.sentence_ambiguities
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(","),
                )
            };
            self.last_reading = Some(ReadingProvenance {
                line: self.current_line,
                span: self.current_span.clone(),
                rules: self.sentence_rules.clone(),
                frames: self.sentence_frames.clone(),
                guards: self.sentence_guards.clone(),
                atoms: self.sentence_atoms.clone(),
                ambiguity,
            });
        }
        parsed
    }

    fn direction_disjoint_axiom(&mut self) -> Option<Formula> {
        self.note_rule(RuleId::DirectionalityAxiom);
        let from_token = crate::local_frame::DISJOINTNESS_RULES
            .iter()
            .find(|rule| rule.rule == RuleId::DirectionalNonSameness)
            .map(|rule| rule.from_token)
            .unwrap_or("from");
        let to_token = crate::local_frame::DISJOINTNESS_RULES
            .iter()
            .find(|rule| rule.rule == RuleId::DirectionalNonSameness)
            .map(|rule| rule.to_token)
            .unwrap_or("to");
        let entries: Vec<&LexEntry> = self
            .lex
            .entries
            .iter()
            .filter(|entry| entry.variants.len() >= 2)
            .collect();
        let mut axioms = Vec::new();
        for from_entry in &entries {
            let from_last = from_entry.variants.last().expect("variants");
            if !from_last.contains(from_token) {
                continue;
            }
            for to_entry in &entries {
                let to_last = to_entry.variants.last().expect("variants");
                if !to_last.contains(to_token)
                    || to_entry.variants.len() != from_entry.variants.len()
                {
                    continue;
                }
                let same_stem = from_entry
                    .variants
                    .iter()
                    .zip(to_entry.variants.iter())
                    .take(from_entry.variants.len() - 1)
                    .all(|(left, right)| !left.is_disjoint(right));
                if !same_stem {
                    continue;
                }
                let span = self.current_span.clone();
                let words_from = from_entry
                    .variants
                    .iter()
                    .map(|set| set.iter().next().cloned().unwrap_or_default())
                    .collect::<Vec<_>>();
                let words_to = to_entry
                    .variants
                    .iter()
                    .map(|set| set.iter().next().cloned().unwrap_or_default())
                    .collect::<Vec<_>>();
                self.frames.observe(
                    &from_entry.key,
                    &words_from,
                    2,
                    &[SemanticRole::Subject, SemanticRole::Object],
                    RelationDirection::Active,
                    None,
                    RuleId::DirectionalityAxiom,
                    &span,
                );
                self.frames.observe(
                    &to_entry.key,
                    &words_to,
                    2,
                    &[SemanticRole::Subject, SemanticRole::Object],
                    RelationDirection::Active,
                    None,
                    RuleId::DirectionalityAxiom,
                    &span,
                );
                let x = Term::Var("x".to_string());
                let y = Term::Var("y".to_string());
                let from_atom = Atom {
                    predicate: from_entry.key.clone(),
                    args: vec![x.clone(), y.clone()],
                };
                let to_atom = Atom {
                    predicate: to_entry.key.clone(),
                    args: vec![x.clone(), y.clone()],
                };
                let forward = Formula::implies(
                    Formula::Atom(from_atom.clone()),
                    Formula::not(Formula::Atom(to_atom.clone())),
                );
                let backward = Formula::implies(
                    Formula::Atom(to_atom),
                    Formula::not(Formula::Atom(from_atom)),
                );
                axioms.push(Formula::Forall(
                    "x".to_string(),
                    Box::new(Formula::Forall(
                        "y".to_string(),
                        Box::new(Formula::and(vec![forward, backward])),
                    )),
                ));
            }
        }
        match axioms.len() {
            0 => None,
            1 => axioms.pop(),
            _ => Some(Formula::and(axioms)),
        }
    }

    fn build_possessive_partitive_frame(
        &mut self,
        raw: &str,
        spec: &RawFrameRule,
    ) -> Result<Option<Vec<Formula>>, String> {
        let lower = raw.trim().to_ascii_lowercase();
        let heading = spec.heading.join(" ");
        let prefix = format!("{heading} ");
        if !lower.starts_with(&prefix) {
            return Ok(None);
        }
        let Some(marker_at) = lower.find(spec.marker) else {
            return Ok(None);
        };
        let owner_tokens = normalize_tokens(&raw[prefix.len()..marker_at]);
        let after_tokens = normalize_tokens(&raw[marker_at + spec.marker.len()..]);
        if owner_tokens.is_empty()
            || after_tokens.len() < 2
            || !is_passive_participle(&after_tokens[0])
        {
            return Ok(None);
        }
        let Ok(split) = self.find_clause_split(&after_tokens, false, false) else {
            return Ok(None);
        };
        if split.subject.len() < 2 || split.subject[0] != after_tokens[0] {
            return Ok(None);
        }
        let owner_key = self.constant(&owner_tokens)?;
        let head_tokens = &split.subject[1..];
        let Some(head_key) = self.intern_class_phrase(head_tokens)? else {
            return Ok(None);
        };
        let relation_words = vec![after_tokens[0].clone()];
        let relation_key = self.intern_frame(
            &relation_words,
            true,
            true,
            2,
            &[SemanticRole::Agent, SemanticRole::Patient],
            RelationDirection::Passive,
            None,
            RuleId::PossessivePartitive,
        )?;
        let var = Term::Var("x".to_string());
        let guard = Formula::and(vec![
            Formula::Atom(Atom {
                predicate: head_key,
                args: vec![var.clone()],
            }),
            Formula::Atom(Atom {
                predicate: relation_key,
                args: vec![Term::Const(owner_key), var.clone()],
            }),
        ]);
        let body = self.parse_predicate(&split.main, &var)?;
        let mut out = Vec::new();
        for item in body {
            out.push(Formula::Forall(
                "x".to_string(),
                Box::new(Formula::implies(guard.clone(), item)),
            ));
        }
        Ok(Some(dedup_formulas(out)))
    }

    fn build_named_list_frame(
        &mut self,
        raw: &str,
        spec: &RawFrameRule,
    ) -> Result<Option<Vec<Formula>>, String> {
        let Some((heading, body)) = raw.split_once(spec.marker) else {
            return Ok(None);
        };
        let heading_tokens = normalize_tokens(heading);
        if heading_tokens.len() <= spec.heading.len()
            || !heading_tokens
                .iter()
                .zip(spec.heading.iter())
                .all(|(left, right)| left == right)
        {
            return Ok(None);
        }
        let class_words = content_words(&heading_tokens[spec.heading.len()..]);
        if class_words.is_empty() {
            return Ok(None);
        }
        let key = self.intern_frame(
            &class_words,
            true,
            false,
            1,
            &[SemanticRole::Class],
            RelationDirection::Property,
            None,
            RuleId::NamedListAssertion,
        )?;
        let body_tokens = normalize_tokens(body);
        let mut chunks: Vec<Vec<String>> = vec![Vec::new()];
        for token in body_tokens {
            if token == "," {
                if !chunks.last().expect("chunk").is_empty() {
                    chunks.push(Vec::new());
                }
            } else {
                chunks.last_mut().expect("chunk").push(token);
            }
        }
        let mut formulas = Vec::new();
        for mut chunk in chunks {
            if chunk.first().is_some_and(|token| token == "and") {
                chunk.remove(0);
            }
            if chunk.is_empty() {
                continue;
            }
            let constant = self.constant(&chunk)?;
            formulas.push(Formula::Atom(Atom {
                predicate: key.clone(),
                args: vec![Term::Const(constant)],
            }));
        }
        if formulas.is_empty() {
            Ok(None)
        } else {
            Ok(Some(vec![Formula::and(formulas)]))
        }
    }

    fn parse_tokens(&mut self, tokens: &[String]) -> Result<Vec<Formula>, String> {
        let tokens = trim_commas(tokens);
        if tokens.is_empty() {
            return Err("empty sentence".to_string());
        }
        if let Some(rule) = crate::local_frame::DISJOINTNESS_RULES.iter().find(|rule| {
            rule.required_tokens
                .iter()
                .all(|required| tokens.iter().any(|token| token == required))
                && tokens.iter().any(|token| token == "and")
        }) {
            self.note_rule(rule.rule);
            self.direction_disjoint = true;
            let placeholder = Formula::Atom(Atom {
                predicate: "rule_same_place".to_string(),
                args: vec![Term::Const("placeholder".to_string())],
            });
            return Ok(vec![Formula::or(vec![
                placeholder.clone(),
                Formula::not(placeholder),
            ])]);
        }
        let first = tokens[0].as_str();
        for wrapper in crate::local_frame::SENTENCE_WRAPPERS {
            if tokens.len() >= wrapper.trigger.len()
                && tokens
                    .iter()
                    .zip(wrapper.trigger.iter())
                    .all(|(left, right)| left == right)
            {
                self.note_rule(wrapper.rule);
                let inner = trim_commas(&tokens[wrapper.trigger.len()..]);
                if inner.is_empty() {
                    return Err(wrapper.missing.to_string());
                }
                let readings = self.parse_tokens(inner)?;
                return Ok(dedup_formulas(if wrapper.negate {
                    readings.into_iter().map(Formula::not).collect()
                } else {
                    readings
                }));
            }
        }
        if first == "either" {
            return self.parse_top_either(tokens);
        }
        if first == "if" {
            return self.parse_conditional(tokens);
        }
        if matches!(first, "when" | "whenever") {
            self.note_rule(RuleId::TemporalConditional);
            let mut rewritten = tokens.to_vec();
            rewritten[0] = "if".to_string();
            return self.parse_conditional(&rewritten);
        }
        if let Some(when_at) = tokens
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, token)| {
                matches!(token.as_str(), "when" | "whenever").then_some(index)
            })
        {
            self.note_rule(RuleId::TemporalConditional);
            return self.parse_postposed_conditional(
                &tokens[..when_at],
                &tokens[when_at + 1..],
                ImplicationMode::If,
            );
        }
        if let Some(readings) = self.parse_conditional_disjunction(tokens)? {
            return Ok(readings);
        }
        if let Some(if_at) = tokens
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, token)| (token == "if").then_some(index))
        {
            // `A if B`, `A if and only if B`, `A only if B`.
            let window = if if_at + 3 < tokens.len()
                && tokens[if_at + 1] == "and"
                && tokens[if_at + 2] == "only"
                && tokens[if_at + 3] == "if"
            {
                Some((if_at, if_at + 4))
            } else {
                None
            };
            if let Some((start, right_start)) = window {
                return self.parse_postposed_conditional(
                    &tokens[..start],
                    &tokens[right_start..],
                    ImplicationMode::Biconditional,
                );
            }
            if if_at > 0 && tokens[if_at - 1] == "only" {
                return self.parse_postposed_conditional(
                    &tokens[..if_at - 1],
                    &tokens[if_at + 1..],
                    ImplicationMode::OnlyIf,
                );
            }
            return self.parse_postposed_conditional(
                &tokens[..if_at],
                &tokens[if_at + 1..],
                ImplicationMode::If,
            );
        }
        if first == "there"
            && let Some(rest) = tokens.get(1)
            && matches!(rest.as_str(), "is" | "are" | "was" | "were")
        {
            return self.parse_there(&tokens[2..]);
        }
        if let Some(readings) =
            self.apply_frame_constructors(ConstructorStage::Sentence, tokens, None)?
        {
            return Ok(readings);
        }
        if let Some(readings) = self.try_sentence_coordination(tokens)? {
            return Ok(readings);
        }
        if let Some((kind, head, rest)) = classify_quantifier(tokens) {
            return self.parse_quantified(tokens, kind, head, rest);
        }
        self.parse_bare_or_ground(tokens)
    }

    fn try_sentence_coordination(
        &mut self,
        tokens: &[String],
    ) -> Result<Option<Vec<Formula>>, String> {
        for connective in ["or", "and"] {
            for (position, token) in tokens.iter().enumerate() {
                if token != connective || position == 0 || position + 1 >= tokens.len() {
                    continue;
                }
                let left = trim_commas(&tokens[..position]);
                let right = trim_commas(&tokens[position + 1..]);
                if left.is_empty() || right.len() < 2 {
                    continue;
                }
                let mut trial = self.clone();
                let Ok(left_readings) = trial.parse_tokens(left) else {
                    continue;
                };
                let Ok(right_readings) = trial.parse_tokens(right) else {
                    continue;
                };
                let mut combined = Vec::new();
                for l in &left_readings {
                    for r in &right_readings {
                        if connective == "or" {
                            combined.push(Formula::or(vec![l.clone(), r.clone()]));
                        } else {
                            combined.push(Formula::and(vec![l.clone(), r.clone()]));
                        }
                    }
                }
                *self = trial;
                return Ok(Some(dedup_formulas(combined)));
            }
        }
        Ok(None)
    }

    fn parse_top_either(&mut self, tokens: &[String]) -> Result<Vec<Formula>, String> {
        let rest = trim_commas(&tokens[1..]);
        let or_positions: Vec<usize> = rest
            .iter()
            .enumerate()
            .filter_map(|(index, token)| (token == "or").then_some(index))
            .collect();
        if or_positions.is_empty() {
            return Err("top-level `either` is missing `or`".to_string());
        }
        let pos = self.select_either_boundary(rest, &or_positions);
        let left_tokens = trim_commas(&rest[..pos]);
        let right_tokens = trim_commas(&rest[pos + 1..]);
        if left_tokens.is_empty() || right_tokens.is_empty() {
            return Err("top-level `either` has an empty branch".to_string());
        }
        let verbless = |tokens: &[String]| {
            !tokens
                .iter()
                .any(|token| is_aux(token) || matches!(token.as_str(), "not" | "never"))
        };
        if verbless(left_tokens) && verbless(right_tokens) {
            let var = Term::Var("x".to_string());
            if let (Ok(Some(left)), Ok(Some(right))) = (
                self.parse_class_formula(left_tokens, &var),
                self.parse_class_formula(right_tokens, &var),
            ) {
                self.note_rule(RuleId::ClassPhrase);
                return Ok(vec![ReadingAlgebra::forall(
                    "x",
                    ReadingAlgebra::or(left, right),
                )]);
            }
        }
        let mut trial = self.clone();
        if let (Ok(left), Ok(right)) = (
            trial.parse_tokens(left_tokens),
            trial.parse_tokens(right_tokens),
        ) {
            let mut out = Vec::new();
            for l in &left {
                for r in &right {
                    out.push(Formula::or(vec![l.clone(), r.clone()]));
                    out.push(Formula::or(vec![
                        Formula::and(vec![l.clone(), Formula::not(r.clone())]),
                        Formula::and(vec![Formula::not(l.clone()), r.clone()]),
                    ]));
                }
            }
            *self = trial;
            self.note_rule(RuleId::InclusiveExclusiveEither);
            self.note_ambiguity(AmbiguityKind::EitherInclusiveExclusive);
            return Ok(dedup_formulas(out));
        }
        // Verbless class partition: `Either <class> or <class>.`
        let var = Term::Var("x".to_string());
        let left = self.parse_class_formula(left_tokens, &var)?;
        let right = self.parse_class_formula(right_tokens, &var)?;
        match (left, right) {
            (Some(left), Some(right)) => Ok(vec![Formula::Forall(
                "x".to_string(),
                Box::new(Formula::or(vec![left, right])),
            )]),
            _ => Err("top-level `either` has an unsupported branch".to_string()),
        }
    }

    fn select_either_boundary(&self, rest: &[String], positions: &[usize]) -> usize {
        let Some(first) = positions.first().copied() else {
            return 0;
        };
        if positions.len() <= 1 {
            return first;
        }
        let cuts: Vec<crate::reading::CandidateCut> = positions
            .iter()
            .filter_map(|&candidate| {
                let left = trim_commas(&rest[..candidate]);
                let right = trim_commas(&rest[candidate + 1..]);
                if left.is_empty() || right.is_empty() {
                    return None;
                }
                let left = left.join(" ");
                let right = right.join(" ");
                Some(
                    crate::reading::CandidateCut::new(
                        candidate.to_string(),
                        candidate.to_string(),
                    )
                    .requiring(&[left.as_str(), right.as_str()]),
                )
            })
            .collect();
        match crate::reading::resolve_candidates_with_lexicon(&cuts, &self.argument) {
            crate::reading::ReadingResolution::Chosen(chosen) => chosen
                .id
                .parse::<usize>()
                .ok()
                .filter(|position| positions.contains(position))
                .unwrap_or(first),
            crate::reading::ReadingResolution::Frontier(_)
            | crate::reading::ReadingResolution::Refused(_) => first,
        }
    }

    /// `A or, if not, then B` is a conditional disjunction: either A holds, or
    /// the conditional on its negation holds. Preserve both the left reading
    /// and the nested implication so later reasoning sees the form.
    fn parse_conditional_disjunction(
        &mut self,
        tokens: &[String],
    ) -> Result<Option<Vec<Formula>>, String> {
        let Some(or_at) = tokens.iter().position(|token| token == "or") else {
            return Ok(None);
        };
        let left = trim_commas(&tokens[..or_at]);
        let right = trim_commas(&tokens[or_at + 1..]);
        if left.is_empty() || right.len() < 2 || right[0] != "if" || right[1] != "not" {
            return Ok(None);
        }
        let rest = trim_commas(&right[2..]);
        if rest.first().map(String::as_str) != Some("then") {
            return Ok(None);
        }
        let consequent = trim_commas(&rest[1..]);
        if consequent.is_empty() {
            return Ok(None);
        }
        self.note_rule(RuleId::ConditionalDisjunction);
        let left_formulas = self.parse_tokens(left)?;
        let right_formulas = self.parse_tokens(consequent)?;
        let mut out = Vec::new();
        for left in &left_formulas {
            for right in &right_formulas {
                out.push(Formula::or(vec![
                    left.clone(),
                    Formula::implies(Formula::not(left.clone()), right.clone()),
                ]));
            }
        }
        Ok(Some(dedup_formulas(out)))
    }

    fn parse_conditional(&mut self, tokens: &[String]) -> Result<Vec<Formula>, String> {
        self.note_rule(RuleId::Conditional);
        // `If A, then B`, `If A then B`, `If A, B`, and `If and only if A, B`.
        let (rest, biconditional) = if tokens.len() >= 4
            && tokens[1] == "and"
            && tokens[2] == "only"
            && tokens[3] == "if"
        {
            (&tokens[4..], true)
        } else {
            (&tokens[1..], false)
        };
        let rest = trim_commas(rest);
        if rest.is_empty() {
            return Err("conditional has no antecedent".to_string());
        }
        let (then_at, consequent_start) =
            if let Some(at) = rest.iter().position(|token| token == "then") {
                (at, at + 1)
            } else if let Some(at) = rest.iter().position(|token| token == ",") {
                (at, at + 1)
            } else if let Some(at) = rest.iter().enumerate().skip(2).find_map(|(index, token)| {
                matches!(token.as_str(), "he" | "she" | "it" | "they" | "we").then_some(index)
            }) {
                // Conditional without punctuation: the pronoun starts the
                // consequent, so it belongs to the consequent.
                (at, at)
            } else {
                return Err("conditional has no `then` boundary".to_string());
            };
        let mut antecedent = trim_commas(&rest[..then_at]).to_vec();
        if antecedent.last().is_some_and(|token| token == ",") {
            antecedent.pop();
        }
        let mut consequent = trim_commas(&rest[consequent_start..]).to_vec();
        if consequent.first().is_some_and(|token| token == "then") {
            consequent.remove(0);
        }
        trim_commas_in_place(&mut antecedent);
        trim_commas_in_place(&mut consequent);
        if antecedent.is_empty() || consequent.is_empty() {
            return Err("conditional has an empty clause".to_string());
        }
        if let Some(readings) =
            self.try_donkey_conditional(&antecedent, &consequent, biconditional)?
        {
            self.note_rule(RuleId::DonkeyConditional);
            return Ok(readings);
        }

        let generic = self.is_generic_antecedent(&antecedent)?;
        if generic {
            if biconditional {
                return Err("generic biconditional is outside the fragment".to_string());
            }
            let antecedent_subject = self
                .find_clause_split(&antecedent, false, false)
                .ok()
                .map(|split| content_words(&split.subject));
            let antecedent_readings = self.parse_generic_antecedent(&antecedent)?;
            let consequent_readings =
                self.parse_generic_consequent(&consequent, antecedent_subject.as_deref())?;
            let var = "x".to_string();
            let mut out = Vec::new();
            for (guard, body) in &antecedent_readings {
                for cons in &consequent_readings {
                    let antecedent_formula = match guard {
                        Some(guard) => Formula::and(vec![guard.clone(), body.clone()]),
                        None => body.clone(),
                    };
                    let implication = Formula::implies(antecedent_formula, cons.clone());
                    out.push(Formula::Forall(var.clone(), Box::new(implication)));
                    if out.len() > MAX_SENTENCE_READINGS {
                        return Err("too many conditional readings".to_string());
                    }
                }
            }
            return Ok(dedup_formulas(out));
        }

        let antecedents = self.parse_tokens(&antecedent)?;
        let consequents = if consequent.first().is_some_and(|token| is_pronoun(token)) {
            if let Ok(ant_split) = self.find_clause_split(&antecedent, false, false) {
                if let Ok(shape) = validate_subject(&ant_split.subject, false, &self.lex) {
                    if let Ok(constant) = self.constant(&shape.head) {
                        let subject = Term::Const(constant);
                        self.parse_predicate(&consequent, &subject)?
                    } else {
                        self.parse_tokens(&consequent)?
                    }
                } else {
                    self.parse_tokens(&consequent)?
                }
            } else {
                self.parse_tokens(&consequent)?
            }
        } else {
            self.parse_tokens(&consequent)?
        };
        let mut out = if biconditional {
            let mut pairs = Vec::new();
            for left in &antecedents {
                for right in &consequents {
                    pairs.push(ReadingAlgebra::and(
                        ReadingAlgebra::implies(left.clone(), right.clone()),
                        ReadingAlgebra::implies(right.clone(), left.clone()),
                    ));
                }
            }
            pairs
        } else {
            ReadingAlgebra::product_implies(&antecedents, &consequents)
        };
        if out.len() > MAX_SENTENCE_READINGS {
            return Err("too many conditional readings".to_string());
        }
        out = dedup_formulas(out);
        Ok(out)
    }

    fn parse_postposed_conditional(
        &mut self,
        left_tokens: &[String],
        right_tokens: &[String],
        mode: ImplicationMode,
    ) -> Result<Vec<Formula>, String> {
        let left = trim_commas(left_tokens);
        let right = trim_commas(right_tokens);
        if left.is_empty() || right.is_empty() {
            return Err("conditional has an empty clause".to_string());
        }
        let right_starts_pronoun = right
            .first()
            .is_some_and(|token| matches!(token.as_str(), "he" | "she" | "it" | "they" | "we"));
        if right_starts_pronoun {
            let generic_parts = if let Some((kind, head, rest)) = classify_quantifier(left) {
                if rest
                    .last()
                    .is_some_and(|token| matches!(token.as_str(), "exist" | "exists"))
                {
                    return Err(
                        "existential postposed conditional is outside the fragment".to_string()
                    );
                }
                Some(self.parse_quantified_parts(left, kind, head, rest, true)?)
            } else if self.is_generic_antecedent(left)? {
                Some(self.parse_generic_antecedent(left)?)
            } else {
                None
            };
            if let Some(parts) = generic_parts {
                let var = Term::Var("x".to_string());
                let antecedent = self.parse_predicate(right, &var)?;
                let mut out = Vec::new();
                for (guard, body) in parts {
                    for ant in &antecedent {
                        let guarded_ant = match &guard {
                            Some(guard) => Formula::and(vec![guard.clone(), ant.clone()]),
                            None => ant.clone(),
                        };
                        match mode {
                            ImplicationMode::If => out.push(Formula::Forall(
                                "x".to_string(),
                                Box::new(Formula::implies(guarded_ant, body.clone())),
                            )),
                            ImplicationMode::OnlyIf => out.push(Formula::Forall(
                                "x".to_string(),
                                Box::new(Formula::implies(
                                    match &guard {
                                        Some(guard) => {
                                            Formula::and(vec![guard.clone(), body.clone()])
                                        }
                                        None => body.clone(),
                                    },
                                    ant.clone(),
                                )),
                            )),
                            ImplicationMode::Biconditional => out.push(Formula::Forall(
                                "x".to_string(),
                                Box::new(Formula::and(vec![
                                    Formula::implies(guarded_ant, body.clone()),
                                    Formula::implies(
                                        match &guard {
                                            Some(guard) => {
                                                Formula::and(vec![guard.clone(), body.clone()])
                                            }
                                            None => body.clone(),
                                        },
                                        ant.clone(),
                                    ),
                                ])),
                            )),
                        }
                    }
                }
                return Ok(dedup_formulas(out));
            }
            if let Ok(split) = self.find_clause_split(left, false, false)
                && split.number == SubjectNumber::Singular
                && let Ok(shape) = validate_subject(&split.subject, false, &self.lex)
                && let Ok(constant) = self.constant(&shape.head)
            {
                let subject = Term::Const(constant);
                let right_formula = self.parse_predicate(right, &subject)?;
                let left_formula = self.parse_tokens(left)?;
                let mut out = Vec::new();
                for l in &left_formula {
                    for r in &right_formula {
                        match mode {
                            ImplicationMode::If => out.push(Formula::implies(r.clone(), l.clone())),
                            ImplicationMode::OnlyIf => {
                                out.push(Formula::implies(l.clone(), r.clone()))
                            }
                            ImplicationMode::Biconditional => {
                                out.push(Formula::and(vec![
                                    Formula::implies(l.clone(), r.clone()),
                                    Formula::implies(r.clone(), l.clone()),
                                ]));
                            }
                        }
                    }
                }
                return Ok(dedup_formulas(out));
            }
        }
        let left_formulas = self.parse_tokens(left)?;
        let right_formulas = self.parse_tokens(right)?;
        let mut out = Vec::new();
        for l in &left_formulas {
            for r in &right_formulas {
                match mode {
                    ImplicationMode::If => out.push(Formula::implies(r.clone(), l.clone())),
                    ImplicationMode::OnlyIf => out.push(Formula::implies(l.clone(), r.clone())),
                    ImplicationMode::Biconditional => {
                        out.push(Formula::and(vec![
                            Formula::implies(l.clone(), r.clone()),
                            Formula::implies(r.clone(), l.clone()),
                        ]));
                    }
                }
            }
        }
        Ok(dedup_formulas(out))
    }

    fn try_donkey_conditional(
        &mut self,
        antecedent: &[String],
        consequent: &[String],
        biconditional: bool,
    ) -> Result<Option<Vec<Formula>>, String> {
        let Ok(split) = self.find_clause_split(antecedent, false, false) else {
            return Ok(None);
        };
        let Some(det_at) = split
            .main
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, token)| {
                matches!(token.as_str(), "a" | "an" | "some").then_some(index)
            })
        else {
            return Ok(None);
        };
        let verb_tokens = trim_commas(&split.main[..det_at]);
        if verb_tokens.is_empty()
            || verb_tokens.last().is_some_and(|token| {
                matches!(
                    token.as_str(),
                    "is" | "are" | "was" | "were" | "be" | "been"
                )
            })
        {
            return Ok(None);
        }
        let object_tokens = trim_commas(&split.main[det_at + 1..]);
        if object_tokens.is_empty() {
            return Ok(None);
        }
        let c_tokens = trim_commas(consequent);
        if !c_tokens
            .iter()
            .skip(1)
            .any(|token| is_object_pronoun(token))
        {
            return Ok(None);
        }
        let shape = validate_subject(&split.subject, false, &self.lex)?;
        if shape.rel.is_some() {
            return Ok(None);
        }
        let subject_key = self.constant(&shape.head)?;
        let subject = Term::Const(subject_key);
        let var = Term::Var("x".to_string());
        let Some(class) = self.parse_class_formula(object_tokens, &var)? else {
            return Ok(None);
        };
        let Some(relation) = self.relation_atom_to_term(verb_tokens, &subject, var.clone())? else {
            return Ok(None);
        };
        let body = Formula::and(vec![class, relation]);
        let consequent_readings = self.parse_donkey_consequent(consequent, &subject, &var)?;
        let mut out = Vec::new();
        for cons in consequent_readings {
            let formula = if biconditional {
                Formula::and(vec![
                    Formula::implies(body.clone(), cons.clone()),
                    Formula::implies(cons, body.clone()),
                ])
            } else {
                Formula::implies(body.clone(), cons)
            };
            out.push(Formula::Forall("x".to_string(), Box::new(formula)));
        }
        Ok(Some(dedup_formulas(out)))
    }

    fn parse_donkey_consequent(
        &mut self,
        tokens: &[String],
        subject: &Term,
        object: &Term,
    ) -> Result<Vec<Formula>, String> {
        let tokens = trim_commas(tokens);
        let tokens = if tokens
            .first()
            .is_some_and(|token| matches!(token.as_str(), "he" | "she" | "they" | "we"))
        {
            trim_commas(&tokens[1..])
        } else {
            tokens
        };
        let previous = self.anaphor.replace(object.clone());
        let result = self.parse_predicate(tokens, subject);
        self.anaphor = previous;
        result
    }

    fn relation_atom_to_term(
        &mut self,
        relation_tokens: &[String],
        subject: &Term,
        object: Term,
    ) -> Result<Option<Formula>, String> {
        let Some(words) = classify_relation_tokens(relation_tokens, false)? else {
            return Ok(None);
        };
        let key = self.intern_frame(
            &words,
            true,
            true,
            2,
            &[SemanticRole::Subject, SemanticRole::Object],
            RelationDirection::Active,
            None,
            RuleId::RelationAtom,
        )?;
        Ok(Some(Formula::Atom(Atom {
            predicate: key,
            args: vec![subject.clone(), object],
        })))
    }

    fn is_generic_antecedent(&mut self, tokens: &[String]) -> Result<bool, String> {
        if classify_quantifier(tokens).is_some() {
            return Ok(true);
        }
        let first = tokens.first().map(String::as_str).unwrap_or("");
        if is_irregular_plural(first) || matches!(first, "people" | "police" | "cattle") {
            return Ok(true);
        }
        if let Ok(split) = self.find_clause_split(tokens, false, false) {
            if split.number == SubjectNumber::Plural {
                return Ok(true);
            }
            if split.number == SubjectNumber::Ambiguous && split_main_is_plural(&split.main) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn parse_generic_antecedent(
        &mut self,
        tokens: &[String],
    ) -> Result<Vec<(Option<Formula>, Formula)>, String> {
        if let Some(and_at) = tokens.iter().position(|token| token == "and")
            && and_at > 0
            && and_at + 1 < tokens.len()
        {
            let left_tokens = trim_commas(&tokens[..and_at]);
            let right_tokens = trim_commas(&tokens[and_at + 1..]);
            let mut trial = self.clone();
            if let Ok(left) = trial.parse_generic_antecedent(left_tokens) {
                let var = Term::Var("x".to_string());
                let right = if right_tokens.first().is_some_and(|token| {
                    is_pronoun(token) || is_aux(token) || matches!(token.as_str(), "not" | "never")
                }) {
                    trial.parse_predicate(right_tokens, &var)
                } else {
                    trial
                        .parse_tokens(right_tokens)
                        .or_else(|_| trial.parse_predicate(right_tokens, &var))
                };
                if let Ok(right) = right {
                    *self = trial;
                    let mut out = Vec::new();
                    for (guard, body) in left {
                        for item in &right {
                            out.push((
                                guard.clone(),
                                ReadingAlgebra::and(body.clone(), item.clone()),
                            ));
                        }
                    }
                    if out.len() > MAX_SENTENCE_READINGS {
                        return Err("too many conditional antecedent readings".to_string());
                    }
                    return Ok(out);
                }
            }
        }
        if let Some((kind, head, rest)) = classify_quantifier(tokens) {
            if matches!(kind, QuantifierKind::NegForall) {
                return Err("negative generic conditional is outside the fragment".to_string());
            }
            if rest
                .last()
                .is_some_and(|token| matches!(token.as_str(), "exist" | "exists"))
            {
                return Err(
                    "existential antecedent is outside the conditional fragment".to_string()
                );
            }
            return self.parse_quantified_parts(tokens, kind, head, rest, true);
        }
        let split = self.find_clause_split(tokens, false, false)?;
        let shape = validate_subject(&split.subject, false, &self.lex)?;
        let var = Term::Var("x".to_string());
        let guards = self.subject_guard(&shape, &var)?;
        let body = self.parse_predicate(&split.main, &var)?;
        let mut out = Vec::new();
        for guard in guards {
            for body_item in &body {
                out.push((guard.clone(), body_item.clone()));
            }
        }
        Ok(out)
    }

    fn parse_generic_consequent(
        &mut self,
        tokens: &[String],
        antecedent_subject: Option<&[String]>,
    ) -> Result<Vec<Formula>, String> {
        let var = Term::Var("x".to_string());
        let previous = self.anaphor.replace(var);
        let result = self.parse_generic_consequent_inner(tokens, antecedent_subject);
        self.anaphor = previous;
        result
    }

    fn parse_generic_consequent_inner(
        &mut self,
        tokens: &[String],
        antecedent_subject: Option<&[String]>,
    ) -> Result<Vec<Formula>, String> {
        let tokens = trim_commas(tokens);
        let var = Term::Var("x".to_string());
        let stripped_anaphor = tokens.len() > 2
            && tokens[0] == "that"
            && !is_closed_class_word(&tokens[1])
            && !is_aux(&tokens[1]);
        let tokens = if stripped_anaphor {
            trim_commas(&tokens[2..])
        } else {
            tokens
        };
        if stripped_anaphor {
            return self.parse_predicate(tokens, &var);
        }
        if let Some(expected) = antecedent_subject
            && let Ok(split) = self.find_clause_split(tokens, false, false)
            && !split.subject.first().is_some_and(|token| is_pronoun(token))
            && content_words(&split.subject) == expected
        {
            return self.parse_predicate(&split.main, &var);
        }
        let first = tokens.first().map(String::as_str).unwrap_or("");
        if first == "the"
            && let Ok(readings) = self.parse_tokens(tokens)
        {
            return Ok(readings);
        }
        if matches!(
            first,
            "a" | "an" | "the" | "all" | "every" | "each" | "any" | "no" | "some"
        ) || classify_quantifier(tokens).is_some()
        {
            if let Some((kind, head, rest)) = classify_quantifier(tokens) {
                let parts = self.parse_quantified_parts(tokens, kind, head, rest, true)?;
                let readings = parts
                    .into_iter()
                    .map(|(guard, body)| match guard {
                        Some(guard) => Formula::implies(guard, body),
                        None => body,
                    })
                    .collect();
                return Ok(dedup_formulas(readings));
            }
            let split = self.find_clause_split(tokens, false, false)?;
            let shape = validate_subject(&split.subject, false, &self.lex)?;
            let guards = self.subject_guard(&shape, &var)?;
            let body = self.parse_predicate(&split.main, &var)?;
            let mut readings = Vec::new();
            for guard in guards {
                for body_item in &body {
                    readings.push(match guard.clone() {
                        Some(guard) => Formula::implies(guard, body_item.clone()),
                        None => body_item.clone(),
                    });
                }
            }
            return Ok(dedup_formulas(readings));
        }
        if is_pronoun(first) || is_aux(first) || matches!(first, "not" | "never") {
            return self.parse_predicate(tokens, &var);
        }
        if let Ok(readings) = self.parse_tokens(tokens) {
            return Ok(readings);
        }
        self.parse_predicate(tokens, &var)
    }

    fn parse_there(&mut self, tokens: &[String]) -> Result<Vec<Formula>, String> {
        let tokens = trim_commas(tokens);
        if tokens.is_empty() {
            return Err("empty existential sentence".to_string());
        }
        if let Some(and_at) = tokens.iter().position(|token| token == "and")
            && and_at > 0
            && and_at + 1 < tokens.len()
        {
            let left_tokens = trim_commas(&tokens[..and_at]);
            let right_tokens = trim_commas(&tokens[and_at + 1..]);
            let mut trial = self.clone();
            if let (Ok(left), Ok(right)) = (
                trial.parse_there(left_tokens),
                trial.parse_tokens(right_tokens),
            ) {
                *self = trial;
                self.note_rule(RuleId::Coordination);
                let mut out = Vec::new();
                for l in &left {
                    for r in &right {
                        out.push(Formula::and(vec![l.clone(), r.clone()]));
                    }
                }
                return Ok(dedup_formulas(out));
            }
        }
        if tokens[0] == "no" {
            let var = Term::Var("x".to_string());
            let body = self.parse_predicate(&tokens[1..], &var)?;
            return Ok(dedup_formulas(
                body.into_iter()
                    .map(|item| Formula::Forall("x".to_string(), Box::new(Formula::not(item))))
                    .collect(),
            ));
        }
        let tokens = if tokens.len() > 3
            && tokens[0] == "at"
            && tokens[1] == "least"
            && tokens[2] == "one"
        {
            &tokens[3..]
        } else {
            tokens
        };
        let var = Term::Var("x".to_string());
        let body = self.parse_predicate(tokens, &var)?;
        Ok(dedup_formulas(
            body.into_iter()
                .map(|item| Formula::Exists("x".to_string(), Box::new(item)))
                .collect(),
        ))
    }

    fn parse_quantified(
        &mut self,
        tokens: &[String],
        kind: QuantifierKind,
        head: QuantifierHead,
        rest: &[String],
    ) -> Result<Vec<Formula>, String> {
        self.note_rule(RuleId::Quantification);
        if tokens.first().is_some_and(|token| token == "certain") {
            self.note_rule(RuleId::CertainQuantifier);
        }
        let rest_trimmed = trim_commas(rest);
        if rest_trimmed.len() >= 2
            && matches!(
                rest_trimmed.last().map(String::as_str),
                Some("exist" | "exists")
            )
            && matches!(kind, QuantifierKind::Exists | QuantifierKind::Indefinite)
        {
            let subject_tokens = &rest_trimmed[..rest_trimmed.len() - 1];
            let var = Term::Var("x".to_string());
            let class = self.parse_class_formula(subject_tokens, &var)?;
            let Some(class) = class else {
                return Err("empty existential subject".to_string());
            };
            let _ = tokens;
            let _ = head;
            return Ok(vec![Formula::Exists("x".to_string(), Box::new(class))]);
        }
        let _ = tokens;
        let generic_only = rest_trimmed.iter().any(|token| {
            matches!(
                token.as_str(),
                "never" | "always" | "usually" | "often" | "sometimes" | "seldom"
            )
        });
        if matches!(kind, QuantifierKind::Indefinite) && !generic_only {
            self.note_ambiguity(AmbiguityKind::IndefiniteGenericExistential);
        }
        let parts = self.parse_quantified_parts(tokens, kind, head, rest, false)?;
        let mut out = Vec::new();
        for (guard, body) in parts {
            out.extend(quantified_formulas(kind, guard, body, generic_only));
        }
        Ok(dedup_formulas(out))
    }

    /// Returns (guard, body) readings over the bound variable `x`. For a
    /// conditional antecedent, `pure_parts` returns the guard and body before
    /// the universal wrapper so the consequent can share the variable.
    fn parse_quantified_parts(
        &mut self,
        _tokens: &[String],
        kind: QuantifierKind,
        head: QuantifierHead,
        rest: &[String],
        pure_parts: bool,
    ) -> Result<Vec<(Option<Formula>, Formula)>, String> {
        let rest = trim_commas(rest);
        if rest.is_empty() {
            return Err("quantifier has no subject".to_string());
        }
        let _ = pure_parts;
        let special = matches!(head, QuantifierHead::Special);
        let relax_plural = matches!(kind, QuantifierKind::Forall | QuantifierKind::NegForall);
        let split = self.find_clause_split(rest, special, relax_plural)?;
        let shape = validate_subject(&split.subject, special, &self.lex)?;
        let var = Term::Var("x".to_string());
        let guards = self.subject_guard(&shape, &var)?;
        let mut body = self.parse_predicate(&split.main, &var)?;
        if matches!(kind, QuantifierKind::NegForall) {
            body = body.into_iter().map(Formula::not).collect();
        }
        let mut out = Vec::new();
        for guard_item in guards {
            for body_item in &body {
                out.push((guard_item.clone(), body_item.clone()));
            }
        }
        if out.len() > MAX_SENTENCE_READINGS {
            return Err("too many quantified readings".to_string());
        }
        Ok(out)
    }

    fn parse_bare_or_ground(&mut self, tokens: &[String]) -> Result<Vec<Formula>, String> {
        // `The <name> …` is a ground definite clause; other bare subjects are
        // classified by number/agreement.
        let split = self.find_clause_split(tokens, false, false)?;
        let shape = validate_subject(&split.subject, false, &self.lex)?;
        let var = Term::Var("x".to_string());
        let definite = tokens.first().is_some_and(|token| token == "the");

        if !definite
            && shape.rel.is_none()
            && let Some(parts) = coordinated_ground_parts(&shape.head)
        {
            let mut combinations: Vec<Vec<Formula>> = vec![Vec::new()];
            for part in parts {
                let constant = self.constant(&part)?;
                let readings = self.parse_predicate(&split.main, &Term::Const(constant))?;
                if readings.is_empty() {
                    return Err("coordinated subject has no predicate reading".to_string());
                }
                let mut next = Vec::new();
                for existing in &combinations {
                    for reading in &readings {
                        let mut list = existing.clone();
                        list.push(reading.clone());
                        next.push(list);
                    }
                }
                combinations = next;
                if combinations.len() > MAX_SENTENCE_READINGS {
                    return Err("too many coordinated subject readings".to_string());
                }
            }
            let formulas = combinations
                .into_iter()
                .map(Formula::and)
                .collect::<Vec<_>>();
            return Ok(dedup_formulas(formulas));
        }

        let known_ground = !definite
            && shape.rel.is_none()
            && constant_key(&shape.head).is_ok_and(|key| self.known_constants.contains(&key));
        let generic = !definite
            && !known_ground
            && (shape.rel.is_some()
                || split.number == SubjectNumber::Plural
                || (split.number == SubjectNumber::Ambiguous
                    && matches!(split.number, SubjectNumber::Ambiguous)
                    && (split.coordinator || split_main_is_plural(&split.main))));
        let both_readings = !definite
            && !known_ground
            && shape.rel.is_none()
            && split.number == SubjectNumber::Ambiguous
            && !split.coordinator
            && !split_main_is_plural(&split.main);

        if both_readings {
            self.note_ambiguity(AmbiguityKind::BareNumberGenericGround);
        }
        let mut out = Vec::new();
        if generic || both_readings {
            let guards = self.subject_guard(&shape, &var)?;
            let body = self.parse_predicate(&split.main, &var)?;
            for guard_item in guards {
                for body_item in &body {
                    out.push(match &guard_item {
                        Some(guard) => Formula::Forall(
                            "x".to_string(),
                            Box::new(Formula::implies(guard.clone(), body_item.clone())),
                        ),
                        None => Formula::Forall("x".to_string(), Box::new(body_item.clone())),
                    });
                }
            }
        }
        if !generic {
            let constant = self.constant(&shape.head)?;
            let subject = Term::Const(constant);
            let readings = self.parse_predicate(&split.main, &subject)?;
            out.extend(readings);
        }
        if out.is_empty() {
            return Err("sentence is outside the first-order fragment".to_string());
        }
        Ok(dedup_formulas(out))
    }

    fn parse_class_formula(
        &mut self,
        tokens: &[String],
        var: &Term,
    ) -> Result<Option<Formula>, String> {
        if tokens.iter().any(|token| token == ",")
            && tokens
                .iter()
                .rev()
                .find(|token| token.as_str() != ",")
                .is_some_and(|last| is_light_class_head(last))
        {
            let mut chunks: Vec<Vec<String>> = vec![Vec::new()];
            for token in tokens {
                if token == "," {
                    if !chunks.last().expect("chunk").is_empty() {
                        chunks.push(Vec::new());
                    }
                } else {
                    chunks.last_mut().expect("chunk").push(token.clone());
                }
            }
            if let Some(last) = chunks.last_mut()
                && last.last().is_some_and(|token| is_light_class_head(token))
            {
                last.pop();
            }
            let mut formulas = Vec::new();
            for chunk in chunks {
                let chunk = trim_commas(&chunk);
                if chunk.is_empty() {
                    continue;
                }
                if let Some(formula) = self.parse_class_part(chunk, var)? {
                    formulas.push(formula);
                }
            }
            if !formulas.is_empty() {
                self.note_rule(RuleId::ClassPhrase);
                return Ok(Some(ReadingAlgebra::and_all(formulas)));
            }
        }
        let mut cleaned: Vec<String> = tokens
            .iter()
            .filter(|token| token.as_str() != ",")
            .cloned()
            .collect();
        // `All of X` / `some of X`: the partitive `of` is not a predicate.
        if cleaned.first().is_some_and(|token| token == "of") && cleaned.len() > 1 {
            cleaned.remove(0);
        }
        if cleaned.is_empty() {
            return Ok(None);
        }
        let parts = split_all_on_word(&cleaned, "and");
        let mut formulas = Vec::new();
        for part in parts {
            if let Some(formula) = self.parse_class_part(&part, var)? {
                formulas.push(formula);
            }
        }
        match formulas.len() {
            0 => Ok(None),
            1 => Ok(Some(formulas.into_iter().next().expect("one"))),
            _ => Ok(Some(Formula::or(formulas))),
        }
    }

    fn parse_class_part(&mut self, part: &[String], var: &Term) -> Result<Option<Formula>, String> {
        let part = trim_commas(part);
        if part.is_empty() {
            return Ok(None);
        }
        if part.len() >= 2 && part.last().is_some_and(|token| is_light_class_head(token)) {
            let modifier_tokens = trim_commas(&part[..part.len() - 1]);
            let mut chunks: Vec<Vec<String>> = vec![Vec::new()];
            for token in modifier_tokens {
                if token == "," || token == "and" {
                    if !chunks.last().expect("chunk").is_empty() {
                        chunks.push(Vec::new());
                    }
                } else {
                    chunks.last_mut().expect("chunk").push(token.clone());
                }
            }
            let mut formulas = Vec::new();
            for chunk in chunks {
                let chunk = trim_commas(&chunk);
                if chunk.is_empty() {
                    continue;
                }
                if let Some(formula) = self.parse_class_part(chunk, var)? {
                    formulas.push(formula);
                }
            }
            if !formulas.is_empty() {
                self.note_rule(RuleId::ClassPhrase);
                return Ok(Some(ReadingAlgebra::and_all(formulas)));
            }
        }
        if let Some(marker) = part.iter().enumerate().skip(1).find_map(|(index, token)| {
            crate::local_frame::OBJECT_RELATIVE_MARKERS
                .contains(&token.as_str())
                .then_some(index)
        }) {
            self.note_rule(RuleId::RelativeObjectClass);
            let head = self.parse_class_part(&part[..marker], var)?;
            let rel = self.parse_predicate(&part[marker + 1..], var)?;
            if rel.len() == 1 {
                let rel = rel.into_iter().next().expect("one");
                return match head {
                    Some(head) => Ok(Some(Formula::and(vec![head, rel]))),
                    None => Ok(Some(rel)),
                };
            }
        }
        if let Some((head_tokens, modifier_tokens)) = split_participial_modifier(part, &self.lex) {
            let head = self.parse_class_part(head_tokens, var)?;
            let modifier_readings = self.parse_predicate(modifier_tokens, var)?;
            if modifier_readings.len() == 1 {
                let modifier = modifier_readings.into_iter().next().expect("one");
                return match head {
                    Some(head) => Ok(Some(Formula::and(vec![head, modifier]))),
                    None => Ok(Some(modifier)),
                };
            }
        }
        let prep_at = part
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, token)| is_preposition(token).then_some(index));
        if let Some(index) = prep_at {
            let head = self.intern_class_phrase(&part[..index])?;
            let modifier = self.parse_modifier_formula(&part[index..], var)?;
            return match (head, modifier) {
                (Some(head_key), Some(modifier)) => Ok(Some(Formula::and(vec![
                    Formula::Atom(Atom {
                        predicate: head_key,
                        args: vec![var.clone()],
                    }),
                    modifier,
                ]))),
                (Some(head_key), None) => Ok(Some(Formula::Atom(Atom {
                    predicate: head_key,
                    args: vec![var.clone()],
                }))),
                (None, Some(modifier)) => Ok(Some(modifier)),
                (None, None) => Ok(None),
            };
        }
        Ok(self.intern_class_phrase(part)?.map(|key| {
            Formula::Atom(Atom {
                predicate: key,
                args: vec![var.clone()],
            })
        }))
    }

    fn parse_modifier_formula(
        &mut self,
        tokens: &[String],
        var: &Term,
    ) -> Result<Option<Formula>, String> {
        let mut slice = trim_commas(tokens);
        let mut negated = false;
        // `with a rating` and `has a rating` name the same attribute.
        if slice.first().is_some_and(|token| token == "with") && slice.len() > 1 {
            slice = trim_commas(&slice[1..]);
        } else if slice.first().is_some_and(|token| token == "without") && slice.len() > 1 {
            negated = true;
            slice = trim_commas(&slice[1..]);
        }
        if slice
            .first()
            .is_some_and(|token| matches!(token.as_str(), "no" | "not" | "never"))
        {
            negated = !negated;
            slice = trim_commas(&slice[1..]);
        }
        let words = content_words(slice);
        if words.is_empty() {
            return Ok(None);
        }
        let key = self.intern_frame(
            &words,
            true,
            false,
            1,
            &[SemanticRole::Property],
            RelationDirection::Property,
            None,
            RuleId::PredicatePhrase,
        )?;
        let atom = Formula::Atom(Atom {
            predicate: key,
            args: vec![var.clone()],
        });
        Ok(Some(if negated { Formula::not(atom) } else { atom }))
    }

    fn intern_class_phrase(&mut self, tokens: &[String]) -> Result<Option<String>, String> {
        let mut words = content_words(tokens);
        while words
            .last()
            .is_some_and(|word| token_variants(word).contains("thing"))
        {
            words.pop();
        }
        if words.is_empty() {
            return Ok(None);
        }
        Ok(Some(self.intern_frame(
            &words,
            false,
            false,
            1,
            &[SemanticRole::Class],
            RelationDirection::Property,
            None,
            RuleId::ClassPhrase,
        )?))
    }

    fn subject_guard(
        &mut self,
        shape: &SubjectShape,
        var: &Term,
    ) -> Result<Vec<Option<Formula>>, String> {
        let mut guards: Vec<Option<Formula>> = vec![None];
        if !shape.head.is_empty() && !shape.special {
            let class = self.parse_class_formula(&shape.head, var)?;
            guards = match class {
                Some(formula) => vec![Some(formula)],
                None => vec![None],
            };
        }
        if let Some(modifier) = &shape.modifier {
            let mod_readings = self.parse_predicate(modifier, var)?;
            let mut next = Vec::new();
            for guard in &guards {
                for item in &mod_readings {
                    let combined = match guard {
                        Some(existing) => ReadingAlgebra::and(existing.clone(), item.clone()),
                        None => item.clone(),
                    };
                    next.push(Some(combined));
                }
            }
            guards = next;
        }
        if let Some(rel) = &shape.rel {
            let rel_readings = self.parse_predicate(rel, var)?;
            let mut next = Vec::new();
            for guard in &guards {
                for item in &rel_readings {
                    let combined = match guard {
                        Some(existing) => ReadingAlgebra::and(existing.clone(), item.clone()),
                        None => item.clone(),
                    };
                    next.push(Some(combined));
                }
            }
            guards = next;
        }
        for guard in guards.iter().flatten() {
            self.note_guard_formula(guard, RuleId::SubjectGuard);
        }
        Ok(guards)
    }

    fn find_clause_split(
        &self,
        tokens: &[String],
        special: bool,
        relax_plural: bool,
    ) -> Result<Split, String> {
        let tokens = trim_commas(tokens);
        if tokens.is_empty() {
            return Err("empty clause".to_string());
        }
        if tokens
            .iter()
            .any(|token| matches!(token.as_str(), "whose" | "whom"))
        {
            return Err("relative pronoun is outside the fragment".to_string());
        }
        let mut best: Option<(u8, usize, Split)> = None;
        let max = tokens.len();
        let start = usize::from(!special);
        for index in start..max {
            let subject = trim_commas(&tokens[..index]).to_vec();
            let main = trim_commas(&tokens[index..]).to_vec();
            if main.is_empty() {
                continue;
            }
            if !special && subject.is_empty() {
                continue;
            }
            let shape = match validate_subject(&subject, special, &self.lex) {
                Ok(shape) => shape,
                Err(_) => continue,
            };
            let first_main = main.first().map(String::as_str).unwrap_or("");
            let Some((tier, form, coordinator)) = classify_starter(first_main) else {
                continue;
            };
            let resolved = match agree(shape.number, form) {
                Some(number) => number,
                None if relax_plural
                    && shape.number == SubjectNumber::Singular
                    && form == VerbForm::Plural =>
                {
                    SubjectNumber::Plural
                }
                None => continue,
            };
            let candidate = Split {
                subject,
                main,
                number: resolved,
                tier,
                coordinator,
            };
            let key = (candidate.tier, index);
            if best
                .as_ref()
                .is_none_or(|(best_tier, best_index, _)| key < (*best_tier, *best_index))
            {
                best = Some((candidate.tier, index, candidate));
            }
        }
        best.map(|(_, _, split)| split)
            .ok_or_else(|| "sentence has no subject/verb boundary in the fragment".to_string())
    }

    fn parse_predicate(
        &mut self,
        tokens: &[String],
        subject: &Term,
    ) -> Result<Vec<Formula>, String> {
        self.parse_predicate_mode(tokens, subject, true)
    }

    fn parse_named_role_object_phrase(
        &mut self,
        object_tokens: &[String],
    ) -> Result<Option<(Formula, String, Term)>, String> {
        let object_tokens = trim_commas(object_tokens);
        if object_tokens.len() < 7
            || !matches!(object_tokens.first().map(String::as_str), Some("a" | "an"))
        {
            return Ok(None);
        }
        let cue = crate::local_frame::NAMED_ROLE_ATTRIBUTE;
        let Some(with_at) = object_tokens
            .iter()
            .enumerate()
            .skip(2)
            .find_map(|(index, token)| (token == cue).then_some(index))
        else {
            return Ok(None);
        };
        let class_tokens = trim_commas(&object_tokens[1..with_at]);
        let after = &object_tokens[with_at + 1..];
        if class_tokens.is_empty()
            || after.first().is_none_or(|token| token != "the")
            || after.len() < 4
        {
            return Ok(None);
        }
        let Some(inner_the) = after
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, token)| (token == "the").then_some(index))
        else {
            return Ok(None);
        };
        let role_words = content_words(&after[1..inner_the]);
        let name_tokens = trim_commas(&after[inner_the..]);
        if role_words.is_empty() || name_tokens.len() < 2 {
            return Ok(None);
        }
        let var_name = self.fresh_var("y");
        let var = Term::Var(var_name.clone());
        let class_guard = self.parse_class_formula(class_tokens, &var)?;
        let name_key = self.constant(name_tokens)?;
        let relation_key = self.intern_frame(
            &role_words,
            true,
            true,
            2,
            &[SemanticRole::Theme, SemanticRole::Subject],
            RelationDirection::Active,
            None,
            RuleId::NamedRoleFrame,
        )?;
        let relation = ReadingAlgebra::atom(Atom {
            predicate: relation_key,
            args: vec![Term::Const(name_key), var.clone()],
        });
        let guard = match class_guard {
            Some(class) => ReadingAlgebra::and(class, relation),
            None => relation,
        };
        Ok(Some((guard, var_name, var)))
    }

    fn apply_frame_constructors(
        &mut self,
        stage: ConstructorStage,
        tokens: &[String],
        subject: Option<&Term>,
    ) -> Result<Option<Vec<Formula>>, String> {
        for spec in crate::local_frame::FRAME_CONSTRUCTORS {
            if spec.stage != stage || self.disabled_constructors.contains(&spec.kind) {
                continue;
            }
            if let Some(readings) = self.build_frame_constructor(spec.kind, tokens, subject)? {
                self.note_rule(spec.rule);
                return Ok(Some(readings));
            }
        }
        Ok(None)
    }

    fn build_frame_constructor(
        &mut self,
        kind: FrameConstructorKind,
        tokens: &[String],
        subject: Option<&Term>,
    ) -> Result<Option<Vec<Formula>>, String> {
        match kind {
            FrameConstructorKind::NamedRoleSubject => {
                if tokens.first().is_none_or(|token| token != "the") || tokens.len() < 6 {
                    return Ok(None);
                }
                for copula in 2..tokens.len() {
                    if !matches!(
                        tokens[copula].as_str(),
                        "is" | "was" | "are" | "were" | "be" | "been"
                    ) {
                        continue;
                    }
                    let left = trim_commas(&tokens[..copula]);
                    let right = trim_commas(&tokens[copula + 1..]);
                    let Some(cue) = crate::local_frame::NAMED_ROLE_LINKS.iter().find(|cue| {
                        right.len() > cue.len()
                            && right
                                .iter()
                                .zip(cue.iter())
                                .all(|(left, right)| left == right)
                    }) else {
                        continue;
                    };
                    let object_tokens = trim_commas(&right[cue.len()..]);
                    if object_tokens.is_empty() || object_tokens.iter().any(|token| is_aux(token)) {
                        continue;
                    }
                    let Some(inner_the) = left
                        .iter()
                        .enumerate()
                        .skip(2)
                        .find_map(|(index, token)| (token == "the").then_some(index))
                    else {
                        continue;
                    };
                    let role_words = content_words(&left[1..inner_the]);
                    let name_tokens = trim_commas(&left[inner_the..]);
                    if role_words.is_empty() || name_tokens.len() < 2 {
                        continue;
                    }
                    let name_key = self.constant(name_tokens)?;
                    let object_key = self.constant(object_tokens)?;
                    let key = self.intern_frame(
                        &role_words,
                        true,
                        true,
                        2,
                        &[SemanticRole::Theme, SemanticRole::Subject],
                        RelationDirection::Active,
                        None,
                        RuleId::NamedRoleFrame,
                    )?;
                    return Ok(Some(vec![ReadingAlgebra::atom(Atom {
                        predicate: key,
                        args: vec![Term::Const(name_key), Term::Const(object_key)],
                    })]));
                }
                Ok(None)
            }
            FrameConstructorKind::SubjectRole => {
                if tokens.first().is_none_or(|token| token != "the") || tokens.len() < 5 {
                    return Ok(None);
                }
                for copula in 2..tokens.len() {
                    if !matches!(
                        tokens[copula].as_str(),
                        "is" | "was" | "are" | "were" | "be" | "been"
                    ) {
                        continue;
                    }
                    let left = trim_commas(&tokens[..copula]);
                    let right = trim_commas(&tokens[copula + 1..]);
                    if right.is_empty() {
                        continue;
                    }
                    let (negated, name_tokens) = if right
                        .first()
                        .is_some_and(|token| matches!(token.as_str(), "not" | "never"))
                    {
                        (true, trim_commas(&right[1..]))
                    } else {
                        (false, right)
                    };
                    if name_tokens.is_empty()
                        || name_tokens.iter().any(|token| {
                            is_aux(token)
                                || is_preposition(token)
                                || is_relative_marker(token)
                                || matches!(token.as_str(), "and" | "or" | "not" | "never")
                                || is_object_determiner(token)
                        })
                    {
                        continue;
                    }
                    for rule in crate::local_frame::ROLE_FRAME_RULES {
                        let Some(prep_at) =
                            left.iter().enumerate().skip(2).find_map(|(index, token)| {
                                (token == rule.preposition).then_some(index)
                            })
                        else {
                            continue;
                        };
                        if prep_at <= 1 || prep_at + 1 >= left.len() {
                            continue;
                        }
                        let role_words = content_words(&left[1..prep_at]);
                        let object_tokens = trim_commas(&left[prep_at + 1..]);
                        if role_words.is_empty()
                            || object_tokens.is_empty()
                            || object_tokens.iter().any(|token| is_aux(token))
                        {
                            continue;
                        }
                        let mut key_words = role_words;
                        key_words.push(rule.preposition.to_string());
                        let object_key = self.constant(object_tokens)?;
                        let name_key = self.constant(name_tokens)?;
                        let key = self.intern_frame(
                            &key_words,
                            true,
                            true,
                            2,
                            &[SemanticRole::Agent, SemanticRole::Theme],
                            RelationDirection::Active,
                            None,
                            rule.rule,
                        )?;
                        let atom = if rule.subject_first {
                            Atom {
                                predicate: key,
                                args: vec![Term::Const(name_key), Term::Const(object_key)],
                            }
                        } else {
                            Atom {
                                predicate: key,
                                args: vec![Term::Const(object_key), Term::Const(name_key)],
                            }
                        };
                        let formula = if negated {
                            ReadingAlgebra::not(ReadingAlgebra::atom(atom))
                        } else {
                            ReadingAlgebra::atom(atom)
                        };
                        return Ok(Some(vec![formula]));
                    }
                }
                Ok(None)
            }
            FrameConstructorKind::Containment => {
                let Some(subject) = subject else {
                    return Ok(None);
                };
                for rule in crate::local_frame::CONTAINMENT_RULES {
                    if tokens.len() <= rule.trigger.len()
                        || !tokens
                            .iter()
                            .zip(rule.trigger.iter())
                            .all(|(left, right)| left == right)
                    {
                        continue;
                    }
                    let remaining = trim_commas(&tokens[rule.trigger.len()..]);
                    if remaining.is_empty() {
                        continue;
                    }
                    let key = self.intern_frame(
                        &rule
                            .relation_words
                            .iter()
                            .map(|word| word.to_string())
                            .collect::<Vec<_>>(),
                        true,
                        true,
                        2,
                        &[SemanticRole::Theme, SemanticRole::Location],
                        RelationDirection::Active,
                        None,
                        rule.rule,
                    )?;
                    let mut name_chunks: Vec<Vec<String>> = Vec::new();
                    if rule.list {
                        let mut current = Vec::new();
                        for token in remaining {
                            if token == "," || token == "and" {
                                if !current.is_empty() {
                                    name_chunks.push(std::mem::take(&mut current));
                                }
                            } else {
                                current.push(token.clone());
                            }
                        }
                        if !current.is_empty() {
                            name_chunks.push(current);
                        }
                    } else {
                        name_chunks.push(remaining.to_vec());
                    }
                    let mut formulas = Vec::new();
                    for chunk in name_chunks {
                        let name_tokens = trim_commas(&chunk);
                        if name_tokens.is_empty() {
                            continue;
                        }
                        let name = self.constant(name_tokens)?;
                        let object = Term::Const(name);
                        let atom = if rule.remaining_is_first_arg {
                            Atom {
                                predicate: key.clone(),
                                args: vec![object, subject.clone()],
                            }
                        } else {
                            Atom {
                                predicate: key.clone(),
                                args: vec![subject.clone(), object],
                            }
                        };
                        formulas.push(ReadingAlgebra::atom(atom));
                    }
                    if !formulas.is_empty() {
                        return Ok(Some(vec![ReadingAlgebra::and_all(formulas)]));
                    }
                }
                Ok(None)
            }
            FrameConstructorKind::RolePredicate => {
                let Some(subject) = subject else {
                    return Ok(None);
                };
                if tokens.first().is_none_or(|token| token != "the") || tokens.len() < 4 {
                    return Ok(None);
                }
                for rule in crate::local_frame::ROLE_FRAME_RULES {
                    let Some(prep_at) = tokens
                        .iter()
                        .enumerate()
                        .skip(2)
                        .find_map(|(index, token)| (token == rule.preposition).then_some(index))
                    else {
                        continue;
                    };
                    if prep_at <= 1 || prep_at + 1 >= tokens.len() {
                        continue;
                    }
                    let role_words = content_words(&tokens[1..prep_at]);
                    let object_tokens = trim_commas(&tokens[prep_at + 1..]);
                    if role_words.is_empty()
                        || object_tokens.is_empty()
                        || !object_np_supported(object_tokens)
                    {
                        continue;
                    }
                    let mut key_words = role_words;
                    key_words.push(rule.preposition.to_string());
                    let named_object = self.parse_named_role_object_phrase(object_tokens)?;
                    let object_term = match &named_object {
                        Some((_, _, var)) => var.clone(),
                        None => Term::Const(self.constant(object_tokens)?),
                    };
                    let key = self.intern_frame(
                        &key_words,
                        true,
                        true,
                        2,
                        &[SemanticRole::Agent, SemanticRole::Theme],
                        RelationDirection::Active,
                        None,
                        rule.rule,
                    )?;
                    let atom = if rule.subject_first {
                        Atom {
                            predicate: key,
                            args: vec![subject.clone(), object_term],
                        }
                    } else {
                        Atom {
                            predicate: key,
                            args: vec![object_term, subject.clone()],
                        }
                    };
                    let formula = match named_object {
                        Some((guard, var_name, _)) => ReadingAlgebra::exists(
                            &var_name,
                            ReadingAlgebra::and(guard, ReadingAlgebra::atom(atom)),
                        ),
                        None => ReadingAlgebra::atom(atom),
                    };
                    return Ok(Some(vec![formula]));
                }
                Ok(None)
            }
        }
    }

    fn parse_predicate_mode(
        &mut self,
        tokens: &[String],
        subject: &Term,
        allow_active: bool,
    ) -> Result<Vec<Formula>, String> {
        let mut tokens = trim_commas(tokens);
        if tokens.is_empty() {
            return Err("empty predicate phrase".to_string());
        }
        let leading_possessive = tokens.first().is_some_and(|token| {
            matches!(
                token.as_str(),
                "my" | "your" | "his" | "her" | "its" | "our" | "their"
            )
        });
        // Leading pronouns refer back to the subject.
        while let Some(first) = tokens.first() {
            if is_pronoun(first) {
                tokens = trim_commas(&tokens[1..]);
            } else {
                break;
            }
        }
        if tokens.is_empty() {
            return Err("empty predicate phrase".to_string());
        }
        let lead = leading_adverb_count(tokens);
        if lead > 0
            && lead < tokens.len()
            && (is_aux(&tokens[lead]) || matches!(tokens[lead].as_str(), "not" | "never"))
        {
            let mut reordered: Vec<String> = tokens[lead..].to_vec();
            reordered.extend(tokens[..lead].iter().cloned());
            return self.parse_predicate_mode(&reordered, subject, allow_active);
        }
        let first = tokens[0].as_str();
        if matches!(first, "have" | "has" | "had")
            && tokens.len() >= 5
            && matches!(tokens[1].as_str(), "a" | "an")
            && let Some(with_at) = tokens
                .iter()
                .enumerate()
                .skip(3)
                .find_map(|(index, token)| (token == "with").then_some(index))
            && with_at + 1 < tokens.len()
        {
            let mut words = vec!["have".to_string()];
            words.extend(content_words(&tokens[1..with_at]));
            words.push("with".to_string());
            if words.len() > 2 {
                let key = self.intern_frame(
                    &words,
                    true,
                    true,
                    2,
                    &[SemanticRole::Subject, SemanticRole::Object],
                    RelationDirection::Active,
                    None,
                    RuleId::LightVerbWith,
                )?;
                let readings = self.relation_object_readings(
                    &key,
                    subject,
                    &tokens[with_at + 1..],
                    false,
                    false,
                )?;
                return Ok(readings);
            }
        }
        let allow_internal_copula = leading_possessive || is_object_determiner(first);
        let rewrite = crate::local_frame::PHRASE_REWRITES
            .iter()
            .find(|rule| {
                tokens.len() > rule.trigger.len()
                    && tokens
                        .iter()
                        .zip(rule.trigger.iter())
                        .all(|(left, right)| left == right)
            })
            .map(|rule| {
                (
                    rule.rule.code().to_string(),
                    rule.replacement.to_string(),
                    rule.trigger.len(),
                )
            })
            .or_else(|| {
                self.learned_rewrites
                    .iter()
                    .find(|rule| {
                        tokens.len() > rule.trigger.len()
                            && tokens
                                .iter()
                                .zip(rule.trigger.iter())
                                .all(|(left, right)| left == right)
                    })
                    .map(|rule| {
                        (
                            rule.law.clone(),
                            rule.replacement.clone(),
                            rule.trigger.len(),
                        )
                    })
            });
        if let Some((law, replacement, trigger_len)) = rewrite {
            self.sentence_rules.insert(law);
            let mut rewritten = vec![replacement];
            rewritten.extend_from_slice(&tokens[trigger_len..]);
            return self.parse_predicate_mode(&rewritten, subject, allow_active);
        }
        if let Some(readings) =
            self.apply_frame_constructors(ConstructorStage::Predicate, tokens, Some(subject))?
        {
            return Ok(readings);
        }
        if matches!(
            first,
            "become"
                | "becomes"
                | "became"
                | "remain"
                | "remains"
                | "remained"
                | "seem"
                | "seems"
                | "seemed"
                | "stay"
                | "stays"
                | "stayed"
                | "look"
                | "looks"
                | "looked"
                | "feel"
                | "feels"
                | "felt"
                | "sound"
                | "sounds"
                | "sounded"
                | "smell"
                | "smells"
                | "smelled"
                | "taste"
                | "tastes"
                | "tasted"
        ) && tokens.len() > 1
        {
            self.note_rule(RuleId::Copula);
            return self.parse_predicate_mode(&tokens[1..], subject, false);
        }
        if tokens.iter().any(|token| {
            matches!(
                token.as_str(),
                "if" | "unless"
                    | "because"
                    | "while"
                    | "when"
                    | "where"
                    | "whereas"
                    | "although"
                    | "though"
                    | "then"
                    | "whether"
            )
        }) {
            return Err("embedded clause is outside the first-order fragment".to_string());
        }

        if first == "either" {
            return self.parse_either_predicate_mode(&tokens[1..], subject, allow_active);
        }
        if first == "neither" {
            let Some(pos) = tokens.iter().position(|token| token == "nor") else {
                return Err("`neither` coordination is missing `nor`".to_string());
            };
            let left = self.parse_predicate_mode(&tokens[1..pos], subject, allow_active)?;
            let right = self.parse_predicate_mode(&tokens[pos + 1..], subject, allow_active)?;
            let mut out = Vec::new();
            for l in &left {
                for r in &right {
                    out.push(Formula::and(vec![
                        Formula::not(l.clone()),
                        Formula::not(r.clone()),
                    ]));
                }
            }
            return Ok(dedup_formulas(out));
        }
        if first == "both" {
            if let Some(pos) = tokens
                .iter()
                .enumerate()
                .skip(1)
                .find_map(|(i, token)| (token == "and").then_some(i))
            {
                let left = self.parse_predicate_mode(&tokens[1..pos], subject, allow_active)?;
                let right = self.parse_predicate_mode(&tokens[pos + 1..], subject, allow_active)?;
                let mut out = Vec::new();
                for l in &left {
                    for r in &right {
                        out.push(Formula::and(vec![l.clone(), r.clone()]));
                    }
                }
                return Ok(dedup_formulas(out));
            }
            return self.parse_predicate_mode(&tokens[1..], subject, allow_active);
        }
        if matches!(first, "not" | "never") {
            return self.parse_negated_mode(&tokens[1..], subject, allow_active);
        }
        if first == "no" {
            let inner = self.parse_predicate_mode(&tokens[1..], subject, allow_active)?;
            return Ok(dedup_formulas(
                inner.into_iter().map(Formula::not).collect(),
            ));
        }
        if is_modal(first) {
            self.note_rule(RuleId::Modal);
            if tokens
                .get(1)
                .is_some_and(|token| matches!(token.as_str(), "not" | "never"))
            {
                let mut shaped = Vec::new();
                shaped.push(tokens[0].clone());
                shaped.extend_from_slice(&tokens[2..]);
                return self.parse_negated_mode(&shaped, subject, allow_active);
            }
        } else if is_strip_aux(first) {
            self.note_rule(RuleId::Copula);
            let negated_aux = tokens
                .get(1)
                .is_some_and(|token| matches!(token.as_str(), "not" | "never"));
            let next_word = if negated_aux {
                tokens.get(2).map(String::as_str).unwrap_or("")
            } else {
                tokens.get(1).map(String::as_str).unwrap_or("")
            };
            let continuation = match first {
                "have" | "has" | "had" => {
                    is_passive_participle(next_word)
                        || (next_word.len() > 4 && next_word.ends_with("ing"))
                        || is_irregular_past(next_word)
                }
                "is" | "are" | "was" | "were" | "be" | "been" | "being" => {
                    is_passive_participle(next_word)
                        || (next_word.len() > 4 && next_word.ends_with("ing"))
                }
                _ => true,
            };
            let next_allow = allow_active && continuation;
            if negated_aux {
                return self.parse_negated_mode(&tokens[2..], subject, next_allow);
            }
            return self.parse_predicate_mode(&tokens[1..], subject, next_allow);
        }

        // A nominal phrase with a relative clause: `a person who jokes …`.
        if matches!(first, "a" | "an" | "the") {
            if let Some(marker) = tokens
                .iter()
                .enumerate()
                .skip(1)
                .find_map(|(index, token)| {
                    (crate::local_frame::OBJECT_RELATIVE_MARKERS.contains(&token.as_str()))
                        .then_some(index)
                })
            {
                if relative_has_explicit_subject(&tokens[marker + 1..]) {
                    return Err("object relative clause is outside the fragment".to_string());
                }
                let head = self.parse_predicate_mode(&tokens[..marker], subject, allow_active)?;
                let rel = self.parse_predicate_mode(&tokens[marker + 1..], subject, true)?;
                let mut out = Vec::new();
                for h in &head {
                    for r in &rel {
                        out.push(Formula::and(vec![h.clone(), r.clone()]));
                    }
                }
                return Ok(dedup_formulas(out));
            }
        } else if let Some(marker) = tokens
            .iter()
            .position(|token| matches!(token.as_str(), "who" | "which"))
        {
            if relative_has_explicit_subject(&tokens[marker + 1..]) {
                return Err("object relative clause is outside the fragment".to_string());
            }
            let head = self.parse_predicate_mode(&tokens[..marker], subject, allow_active)?;
            let rel = self.parse_predicate_mode(&tokens[marker + 1..], subject, true)?;
            let mut out = Vec::new();
            for h in &head {
                for r in &rel {
                    out.push(Formula::and(vec![h.clone(), r.clone()]));
                }
            }
            return Ok(dedup_formulas(out));
        }

        // Predicate sharing with a companion from the frame-rule table.
        if tokens
            .first()
            .is_some_and(|token| is_object_determiner(token))
        {
            for rule in crate::local_frame::COMPANION_RULES {
                let Some(at) = tokens.iter().enumerate().skip(1).find_map(|(index, _)| {
                    tokens
                        .get(index..index + rule.connector.len())
                        .is_some_and(|window| {
                            window
                                .iter()
                                .zip(rule.connector.iter())
                                .all(|(left, right)| left == right)
                        })
                        .then_some(index)
                }) else {
                    continue;
                };
                let after = at + rule.connector.len();
                if after >= tokens.len() {
                    continue;
                }
                let left = trim_commas(&tokens[..at]);
                let companion = trim_commas(&tokens[after..]);
                if !left.is_empty()
                    && !companion.is_empty()
                    && !companion.iter().any(|token| is_aux(token))
                    && let Ok(companion_key) = constant_key(companion)
                {
                    self.note_rule(rule.rule);
                    let left_readings = self.parse_predicate_mode(left, subject, allow_active)?;
                    let companion_subject = Term::Const(companion_key);
                    let companion_readings =
                        self.parse_predicate_mode(left, &companion_subject, allow_active)?;
                    let mut out = Vec::new();
                    for a in &left_readings {
                        for b in &companion_readings {
                            out.push(Formula::and(vec![a.clone(), b.clone()]));
                        }
                    }
                    return Ok(dedup_formulas(out));
                }
            }
        }

        // Coordinated objects under one relation: `includes the Creed
        // Brothers, and Ivy Nile`.
        if tokens.iter().any(|token| token == ",")
            && tokens.iter().any(|token| token == "and")
            && let Some(object_start) = tokens
                .iter()
                .enumerate()
                .skip(1)
                .find_map(|(index, token)| is_object_determiner(token).then_some(index))
                .or_else(|| {
                    tokens
                        .first()
                        .is_some_and(|token| {
                            !is_closed_class_word(token)
                                && !is_object_determiner(token)
                                && !is_aux(token)
                        })
                        .then_some(1)
                })
            && object_start > 0
            && let Some(words) = classify_relation_tokens(&tokens[..object_start], false)?
        {
            let key = self.intern_frame(
                &words,
                true,
                true,
                2,
                &[SemanticRole::Subject, SemanticRole::Object],
                RelationDirection::Active,
                None,
                RuleId::ObjectListRelation,
            )?;
            let mut chunks: Vec<Vec<String>> = vec![Vec::new()];
            for token in &tokens[object_start..] {
                if token == "," || token == "and" {
                    if !chunks.last().expect("chunk").is_empty() {
                        chunks.push(Vec::new());
                    }
                } else {
                    chunks.last_mut().expect("chunk").push(token.clone());
                }
            }
            chunks.retain(|chunk| !chunk.is_empty());
            if chunks.len() >= 2 {
                let mut conj = Vec::new();
                let mut ok = true;
                for chunk in chunks {
                    let readings =
                        self.relation_object_readings(&key, subject, &chunk, false, false)?;
                    if readings.len() != 1 {
                        ok = false;
                        break;
                    }
                    conj.push(readings.into_iter().next().expect("one"));
                }
                if ok {
                    return Ok(vec![Formula::and(conj)]);
                }
            }
        }

        // Plain disjunction, then conjunction.
        if let Some(pos) = tokens.iter().position(|token| token == "or") {
            self.note_rule(RuleId::Coordination);
            let left = self.parse_predicate_mode(&tokens[..pos], subject, allow_active)?;
            let right = self.parse_predicate_mode(&tokens[pos + 1..], subject, allow_active)?;
            return Ok(dedup_formulas(ReadingAlgebra::product_or(&left, &right)));
        }
        if let Some(pos) = tokens.iter().position(|token| token == "and") {
            self.note_rule(RuleId::Coordination);
            let left = self.parse_predicate_mode(&tokens[..pos], subject, allow_active)?;
            let right = self.parse_predicate_mode(&tokens[pos + 1..], subject, allow_active)?;
            return Ok(dedup_formulas(ReadingAlgebra::product_and(&left, &right)));
        }

        // Reject an embedded finite clause unless it is a complement after
        // `that`/`whether` (`unaware that caffeine is a drug`).
        if tokens
            .iter()
            .any(|token| matches!(token.as_str(), "whose" | "whom"))
        {
            return Err("relative pronoun is outside the fragment".to_string());
        }
        let mut complement = false;
        for (index, token) in tokens.iter().enumerate() {
            if matches!(token.as_str(), "that" | "whether") {
                complement = true;
            }
            if index > 0
                && !allow_internal_copula
                && tokens
                    .get(index - 1)
                    .is_none_or(|previous| previous != "to")
                && matches!(
                    token.as_str(),
                    "is" | "are"
                        | "was"
                        | "were"
                        | "has"
                        | "have"
                        | "had"
                        | "does"
                        | "do"
                        | "did"
                        | "will"
                        | "shall"
                )
                && !complement
            {
                return Err("embedded clause is outside the first-order fragment".to_string());
            }
        }

        if let Some(readings) = self.try_relation(tokens, subject, allow_active)? {
            return Ok(readings);
        }

        // Reduced participial postmodifier: `a student working in the lab`,
        // `a novel written in 2003`.
        if let Some((head_tokens, modifier_tokens)) = split_participial_modifier(tokens, &self.lex)
        {
            let head = self.parse_predicate_mode(head_tokens, subject, false)?;
            let modifier = self.parse_predicate_mode(modifier_tokens, subject, true)?;
            let mut out = Vec::new();
            for h in &head {
                for m in &modifier {
                    out.push(Formula::and(vec![h.clone(), m.clone()]));
                }
            }
            return Ok(dedup_formulas(out));
        }

        // Appositive/participial postmodifier: `a stable, formed in WWE`.
        if is_object_determiner(first)
            && let Some(comma) = tokens.iter().position(|token| token == ",")
            && comma > 0
            && comma + 1 < tokens.len()
            && is_postmodifier_start(&tokens[comma + 1])
        {
            let left_tokens = &tokens[..comma];
            let left_words = content_words(left_tokens);
            let left = if left_words.len() >= 3
                && let Some(suffix_key) = self
                    .lex
                    .has_head(&left_words[left_words.len() - 1..])
                    .then(|| {
                        self.lex
                            .find_any(&left_words[left_words.len() - 1..])
                            .expect("known head key")
                    }) {
                let prefix_key = self.intern_frame(
                    &left_words[..left_words.len() - 1],
                    true,
                    false,
                    1,
                    &[SemanticRole::Property],
                    RelationDirection::Property,
                    None,
                    RuleId::AttestedNominalPrefix,
                )?;
                vec![Formula::and(vec![
                    Formula::Atom(Atom {
                        predicate: prefix_key,
                        args: vec![subject.clone()],
                    }),
                    Formula::Atom(Atom {
                        predicate: suffix_key,
                        args: vec![subject.clone()],
                    }),
                ])]
            } else {
                self.parse_predicate_mode(left_tokens, subject, allow_active)?
            };
            let right = self.parse_predicate_mode(&tokens[comma + 1..], subject, true)?;
            let mut out = Vec::new();
            for l in &left {
                for r in &right {
                    out.push(Formula::and(vec![l.clone(), r.clone()]));
                }
            }
            return Ok(dedup_formulas(out));
        }

        // Noun + PP decomposition: `a product of Baked by Melissa`,
        // `animals from Australia`. Only when the head is a known class head
        // or a single-token nominal, so `dependent on caffeine` stays one
        // property.
        let article = matches!(first, "a" | "an" | "the");
        let phrase_start = usize::from(article);
        if phrase_start < tokens.len()
            && let Some(rel_prep) = tokens
                .iter()
                .enumerate()
                .skip(phrase_start + 1)
                .find_map(|(index, token)| is_preposition(token).then_some(index))
        {
            let head_tokens = &tokens[phrase_start..rel_prep];
            let head_words = content_words(head_tokens);
            let head_is_known =
                self.lex.has_head(&head_words) || self.lex.find_any(&head_words).is_some();
            if !head_words.is_empty() && (head_is_known || (article && head_words.len() == 1)) {
                let head_key = self.intern_frame(
                    &head_words,
                    true,
                    false,
                    1,
                    &[SemanticRole::Class],
                    RelationDirection::Property,
                    None,
                    RuleId::ClassPhrase,
                )?;
                if let Some(modifier) = self.parse_modifier_formula(&tokens[rel_prep..], subject)? {
                    let head = Formula::Atom(Atom {
                        predicate: head_key,
                        args: vec![subject.clone()],
                    });
                    return Ok(vec![Formula::and(vec![head, modifier])]);
                }
            }
        }

        // `a <modifier> <head-nominal>` where the suffix is a distinction
        // already attested in this argument (e.g. `a person dependent on
        // caffeine`, `an American basketball player`). The whole-argument
        // prepass makes this independent of sentence order.
        if self.decompose && !self.sentence_possessive && matches!(first, "a" | "an" | "the") {
            let words = content_words(tokens);
            if words.len() >= 2 {
                let splits: Vec<usize> = if words.len() == 2 {
                    vec![1]
                } else {
                    (1..=words.len() - 2).collect()
                };
                for split_at in splits {
                    let direct_prefix = self.lex.find_any(&words[..split_at]);
                    let prepositional_prefix = if direct_prefix.is_none() {
                        self.lex.find_prepositional_property(
                            crate::local_frame::ATTRIBUTIVE_IN_PREPOSITION,
                            &words[..split_at],
                        )
                    } else {
                        None
                    };
                    let prefix_key = direct_prefix.or(prepositional_prefix.clone());
                    if words.len() == 2 && prefix_key.is_none() {
                        continue;
                    }
                    if let Some(suffix_key) = self.lex.find_any(&words[split_at..]) {
                        if prepositional_prefix.is_some() {
                            self.note_rule(RuleId::AttributiveInProperty);
                        }
                        let head_key = match prefix_key {
                            Some(key) => key,
                            None => self.intern_frame(
                                &words[..split_at],
                                true,
                                false,
                                1,
                                &[SemanticRole::Property],
                                RelationDirection::Property,
                                None,
                                RuleId::AttestedNominalPrefix,
                            )?,
                        };
                        let head = Formula::Atom(Atom {
                            predicate: head_key,
                            args: vec![subject.clone()],
                        });
                        let suffix = Formula::Atom(Atom {
                            predicate: suffix_key,
                            args: vec![subject.clone()],
                        });
                        return Ok(vec![Formula::and(vec![head, suffix])]);
                    }
                }
            }
        }

        // A trailing temporal adjunct (`moved to New Haven in 1716`) is a
        // separate conjunct; the unmodified predicate still holds.
        if tokens.len() >= 3
            && let Some(at) = tokens
                .iter()
                .rposition(|token| matches!(token.as_str(), "in" | "on" | "at" | "during"))
            && at > 0
            && is_temporal_phrase(&tokens[at + 1..])
        {
            self.note_rule(RuleId::TemporalAdjunct);
            let left = self.parse_predicate_mode(&tokens[..at], subject, allow_active)?;
            let right = self.parse_predicate_mode(&tokens[at..], subject, false)?;
            let mut out = Vec::new();
            for l in &left {
                for r in &right {
                    out.push(Formula::and(vec![l.clone(), r.clone()]));
                }
            }
            return Ok(dedup_formulas(out));
        }
        let words = content_words(tokens);
        if words.is_empty() {
            return Err(format!("empty predicate phrase `{}`", tokens.join(" ")));
        }
        let verbal = !is_object_determiner(first);
        let key = self.intern_frame(
            &words,
            true,
            verbal,
            1,
            &[SemanticRole::Property],
            RelationDirection::Property,
            None,
            RuleId::PredicatePhrase,
        )?;
        Ok(vec![Formula::Atom(Atom {
            predicate: key,
            args: vec![subject.clone()],
        })])
    }

    fn try_relation(
        &mut self,
        tokens: &[String],
        subject: &Term,
        allow_active: bool,
    ) -> Result<Option<Vec<Formula>>, String> {
        let tokens = trim_commas(tokens);
        if tokens.is_empty() {
            return Ok(None);
        }
        // Passive: `<participle> by <agent>`.
        if let Some(by_at) = tokens.iter().position(|token| token == "by")
            && by_at >= 1
            && by_at + 1 < tokens.len()
        {
            let relation_tokens = trim_commas(&tokens[..by_at]);
            let agent_tokens = trim_commas(&tokens[by_at + 1..]);
            if let Some(readings) = self.passive_relation(relation_tokens, agent_tokens, subject)? {
                return Ok(Some(readings));
            }
        }
        if !allow_active {
            return Ok(None);
        }
        self.active_relation(tokens, subject)
    }

    fn passive_relation(
        &mut self,
        relation_tokens: &[String],
        agent_tokens: &[String],
        subject: &Term,
    ) -> Result<Option<Vec<Formula>>, String> {
        let Some(words) = classify_relation_tokens(relation_tokens, true)? else {
            return Ok(None);
        };
        if agent_tokens.is_empty() || !object_np_supported(agent_tokens) {
            return Ok(None);
        }
        let key = self.intern_frame(
            &words,
            true,
            true,
            2,
            &[SemanticRole::Agent, SemanticRole::Patient],
            RelationDirection::Passive,
            None,
            RuleId::PassiveRelation,
        )?;
        let readings = self.relation_object_readings(&key, subject, agent_tokens, true, true)?;
        Ok(Some(readings))
    }

    fn active_relation(
        &mut self,
        tokens: &[String],
        subject: &Term,
    ) -> Result<Option<Vec<Formula>>, String> {
        let tokens = trim_commas(tokens);
        if tokens.len() < 2 {
            return Ok(None);
        }
        let first = tokens[0].as_str();
        if is_object_determiner(first) {
            return Ok(None);
        }
        // Dative relation: `<verb> <theme> to <recipient>` with a ground
        // recipient and either a bound pronoun theme or a known ground name.
        if let Some(to_at) = tokens.iter().position(|token| token == "to")
            && to_at >= 2
            && to_at + 1 < tokens.len()
        {
            let verb_tokens = trim_commas(&tokens[..1]);
            let theme_tokens = trim_commas(&tokens[1..to_at]);
            let recipient_tokens = trim_commas(&tokens[to_at + 1..]);
            let theme = if theme_tokens.len() == 1 && is_object_pronoun(theme_tokens[0].as_str()) {
                self.anaphor.clone()
            } else {
                constant_key(theme_tokens)
                    .ok()
                    .filter(|key| self.known_constants.contains(key))
                    .map(Term::Const)
            };
            if let Some(theme) = theme
                && let Some(words) = classify_relation_tokens(verb_tokens, false)?
            {
                let mut key_words = words;
                key_words.push("to".to_string());
                key_words.extend(content_words(recipient_tokens));
                if key_words.len() > 1 {
                    let key = self.intern_frame(
                        &key_words,
                        true,
                        true,
                        2,
                        &[SemanticRole::Agent, SemanticRole::Theme],
                        RelationDirection::Active,
                        None,
                        RuleId::DativeRelation,
                    )?;
                    return Ok(Some(vec![Formula::Atom(Atom {
                        predicate: key,
                        args: vec![subject.clone(), theme],
                    })]));
                }
            }
        }
        // Bound object pronoun: `binge-watch it`.
        if tokens.len() >= 2
            && tokens.last().is_some_and(|token| is_object_pronoun(token))
            && let Some(anaphor) = self.anaphor.clone()
            && let Some(words) = classify_relation_tokens(&tokens[..tokens.len() - 1], false)?
        {
            let key = self.intern_frame(
                &words,
                true,
                true,
                2,
                &[SemanticRole::Subject, SemanticRole::Object],
                RelationDirection::Active,
                None,
                RuleId::BoundPronounRelation,
            )?;
            return Ok(Some(vec![Formula::Atom(Atom {
                predicate: key,
                args: vec![subject.clone(), anaphor],
            })]));
        }
        // Prepositional complement: `plays for Nautico`, `loaned out to
        // Braga`, `flies from LGA airport`.
        if (is_modal(first)
            || first.len() > 2
                && ((first.ends_with('s') && !first.ends_with("ss"))
                    || first.ends_with("ed")
                    || is_irregular_past(first)
                    || is_passive_participle(first)))
            && let Some(prep_at) = tokens
                .iter()
                .enumerate()
                .skip(1)
                .find_map(|(index, token)| is_preposition(token).then_some(index))
            && prep_at + 1 < tokens.len()
            && !tokens[1..prep_at]
                .iter()
                .any(|token| is_object_determiner(token))
        {
            let object_tokens = trim_commas(&tokens[prep_at + 1..]);
            let relative = object_relative_split(object_tokens);
            let check_tokens = relative.map(|(head, _)| head).unwrap_or(object_tokens);
            if !object_tokens.is_empty()
                && (object_np_supported(object_tokens) || relative.is_some())
                && !check_tokens.iter().any(|token| is_preposition(token))
            {
                let words = content_words(&tokens[..=prep_at]);
                if !words.is_empty() {
                    let key = self.intern_frame(
                        &words,
                        true,
                        true,
                        2,
                        &[SemanticRole::Subject, SemanticRole::Object],
                        RelationDirection::Active,
                        None,
                        RuleId::PrepositionalRelation,
                    )?;
                    let readings =
                        self.relation_object_readings(&key, subject, object_tokens, false, false)?;
                    return Ok(Some(readings));
                }
            }
        }
        // Direct object with an explicit determiner/quantifier.
        if let Some(pos) = tokens
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(index, token)| {
                let number_label = token == "no"
                    && tokens
                        .get(index + 1)
                        .is_some_and(|next| next.chars().all(|ch| ch.is_ascii_digit()));
                let relative_that = token == "that"
                    && index > 1
                    && !is_preposition(&tokens[index - 1])
                    && !is_aux(&tokens[index - 1])
                    && !is_leading_adverb(&tokens[index - 1]);
                (is_object_determiner(token) && !number_label && !relative_that).then_some(index)
            })
        {
            let relation_tokens = trim_commas(&tokens[..pos]);
            let object_tokens = trim_commas(&tokens[pos..]);
            if (!object_np_supported(object_tokens)
                && object_relative_split(object_tokens).is_none())
                || temporal_quantifier_object(object_tokens)
            {
                return Ok(None);
            }
            let Some(words) = classify_relation_tokens(relation_tokens, false)? else {
                return Ok(None);
            };
            let key = self.intern_frame(
                &words,
                true,
                true,
                2,
                &[SemanticRole::Subject, SemanticRole::Object],
                RelationDirection::Active,
                None,
                RuleId::ActiveRelation,
            )?;
            if let Some((class_tokens, name_tokens)) = named_appositive_object(object_tokens) {
                self.note_rule(RuleId::NamedAppositive);
                let name = self.constant(name_tokens)?;
                let name_term = Term::Const(name);
                let guard = self.parse_class_formula(class_tokens, &name_term)?;
                let relation = Formula::Atom(Atom {
                    predicate: key,
                    args: vec![subject.clone(), name_term],
                });
                return Ok(Some(vec![match guard {
                    Some(guard) => Formula::and(vec![relation, guard]),
                    None => relation,
                }]));
            }
            let readings =
                self.relation_object_readings(&key, subject, object_tokens, false, false)?;
            return Ok(Some(readings));
        }
        // Bare object NP: leading adverbs + one verb (or verb particle) + NP.
        let lead = leading_adverb_count(tokens);
        if lead >= tokens.len() {
            return Ok(None);
        }
        let relation_tokens = trim_commas(&tokens[..=lead]);
        let object_tokens = trim_commas(&tokens[lead + 1..]);
        let relative = object_relative_split(object_tokens);
        if object_tokens.is_empty() || (!object_np_supported(object_tokens) && relative.is_none()) {
            return Ok(None);
        }
        let check_tokens = relative.map(|(head, _)| head).unwrap_or(object_tokens);
        if check_tokens.iter().any(|token| {
            is_preposition(token)
                || is_comparative_marker(token)
                || is_closed_class_word(token) && !matches!(token.as_str(), "no" | "mine")
        }) {
            return Ok(None);
        }
        let Some(words) = classify_relation_tokens(relation_tokens, false)? else {
            return Ok(None);
        };
        let key = self.intern_frame(
            &words,
            true,
            true,
            2,
            &[SemanticRole::Subject, SemanticRole::Object],
            RelationDirection::Active,
            None,
            RuleId::ActiveRelation,
        )?;
        let readings = self.relation_object_readings(&key, subject, object_tokens, false, false)?;
        Ok(Some(readings))
    }

    fn relation_object_readings(
        &mut self,
        relation_key: &str,
        subject: &Term,
        object_tokens: &[String],
        passive_order: bool,
        allow_bare_ambiguity: bool,
    ) -> Result<Vec<Formula>, String> {
        let object_tokens = trim_commas(object_tokens);
        if object_tokens.is_empty() {
            return Err("relation object is empty".to_string());
        }
        let object_tokens = if let Some(comma) = object_tokens.iter().position(|token| token == ",")
            && object_tokens
                .get(comma + 1)
                .is_some_and(|token| matches!(token.as_str(), "including" | "such"))
        {
            self.note_rule(RuleId::IncludingAppositive);
            trim_commas(&object_tokens[..comma])
        } else {
            object_tokens
        };
        let first = object_tokens[0].as_str();
        let relative = object_relative_split(object_tokens);
        let base_tokens = relative.map(|(head, _)| head).unwrap_or(object_tokens);
        let atom = |this_key: &str, object: Term| {
            Formula::Atom(Atom {
                predicate: this_key.to_string(),
                args: if passive_order {
                    vec![object, subject.clone()]
                } else {
                    vec![subject.clone(), object]
                },
            })
        };
        if first == "the"
            && let Some(inner_the) = object_tokens
                .iter()
                .enumerate()
                .skip(2)
                .find_map(|(index, token)| (token == "the").then_some(index))
        {
            let class_tokens = trim_commas(&object_tokens[1..inner_the]);
            let name_tokens = trim_commas(&object_tokens[inner_the..]);
            if !class_tokens.is_empty()
                && class_tokens.len() <= 2
                && !is_preposition(class_tokens.last().expect("last"))
                && !is_aux(class_tokens.last().expect("last"))
                && name_tokens.len() > 1
            {
                self.note_rule(RuleId::TitledAppositive);
                let constant = self.constant(name_tokens)?;
                let name_term = Term::Const(constant);
                let guard = self.parse_class_formula(class_tokens, &name_term)?;
                let relation = atom(relation_key, name_term);
                return Ok(vec![match guard {
                    Some(guard) => Formula::and(vec![relation, guard]),
                    None => relation,
                }]);
            }
        }
        if first == "the" || matches!(first, "this" | "that" | "these" | "those") {
            let constant = self.constant(object_tokens)?;
            return Ok(vec![atom(relation_key, Term::Const(constant))]);
        }
        if first == "certain" {
            self.note_rule(RuleId::CertainQuantifier);
        }
        let (kind, class_tokens) = if matches!(first, "a" | "an" | "some" | "certain") {
            (ObjectQuantifier::Exists, &base_tokens[1..])
        } else if matches!(first, "all" | "every" | "each" | "any") {
            (ObjectQuantifier::Forall, &base_tokens[1..])
        } else if first == "no" {
            (ObjectQuantifier::NegForall, &base_tokens[1..])
        } else if matches!(
            first,
            "my" | "your" | "his" | "her" | "its" | "our" | "their"
        ) {
            (ObjectQuantifier::Exists, &base_tokens[1..])
        } else if object_plural(base_tokens) {
            (ObjectQuantifier::Exists, base_tokens)
        } else if allow_bare_ambiguity && looks_like_titled_name(base_tokens) {
            let constant = self.constant(base_tokens)?;
            return Ok(vec![atom(relation_key, Term::Const(constant))]);
        } else if allow_bare_ambiguity {
            let key = constant_key(base_tokens)?;
            let known = self.known_constants.contains(&key);
            self.known_constants.insert(key.clone());
            let mut out = vec![atom(relation_key, Term::Const(key))];
            if !known {
                let var_name = self.fresh_var("y");
                let var = Term::Var(var_name.clone());
                if let Some(guard) = self.parse_class_formula(object_tokens, &var)? {
                    self.note_guard_formula(&guard, RuleId::ObjectGuard);
                    self.note_ambiguity(AmbiguityKind::PassiveBareRole);
                    out.push(Formula::Exists(
                        var_name,
                        Box::new(Formula::and(vec![guard, atom(relation_key, var)])),
                    ));
                }
                return Ok(dedup_formulas(out));
            }
            return Ok(dedup_formulas(out));
        } else {
            let constant = self.constant(object_tokens)?;
            return Ok(vec![atom(relation_key, Term::Const(constant))]);
        };
        let var_name = self.fresh_var("y");
        let var = Term::Var(var_name.clone());
        let base_guard = self.parse_class_formula(class_tokens, &var)?;
        let mut guards: Vec<Option<Formula>> = vec![base_guard];
        if let Some((_, rel_tokens)) = relative {
            self.note_rule(RuleId::RelativeObjectClass);
            let rel_formulas = self.parse_predicate(rel_tokens, &var)?;
            let mut next = Vec::new();
            for guard in &guards {
                for rel in &rel_formulas {
                    let combined = match guard {
                        Some(existing) => Formula::and(vec![existing.clone(), rel.clone()]),
                        None => rel.clone(),
                    };
                    next.push(Some(combined));
                }
            }
            guards = next;
        }
        for guard_formula in guards.iter().flatten() {
            self.note_guard_formula(guard_formula, RuleId::ObjectGuard);
        }
        let relation = atom(relation_key, var);
        let mut out = Vec::new();
        for guard in guards {
            let quantified = match kind {
                ObjectQuantifier::Exists => Formula::Exists(
                    var_name.clone(),
                    Box::new(match guard {
                        Some(guard) => Formula::and(vec![guard, relation.clone()]),
                        None => relation.clone(),
                    }),
                ),
                ObjectQuantifier::Forall => Formula::Forall(
                    var_name.clone(),
                    Box::new(match guard {
                        Some(guard) => Formula::implies(guard, relation.clone()),
                        None => relation.clone(),
                    }),
                ),
                ObjectQuantifier::NegForall => Formula::Forall(
                    var_name.clone(),
                    Box::new(match guard {
                        Some(guard) => Formula::implies(guard, Formula::not(relation.clone())),
                        None => Formula::not(relation.clone()),
                    }),
                ),
            };
            out.push(quantified);
        }
        Ok(dedup_formulas(out))
    }

    fn parse_negated_mode(
        &mut self,
        tokens: &[String],
        subject: &Term,
        allow_active: bool,
    ) -> Result<Vec<Formula>, String> {
        self.note_rule(RuleId::Negation);
        let rest = trim_commas(tokens);
        let inner = self.parse_predicate_mode(rest, subject, allow_active)?;
        let mut out: Vec<Formula> = ReadingAlgebra::map_not(inner);
        // `not A and B` / `not A or B` can scope the negation narrowly over the
        // first conjunct. Keep both readings unless coordination is `both`.
        if !rest.first().is_some_and(|token| token == "both")
            && let Some(pos) = rest
                .iter()
                .position(|token| matches!(token.as_str(), "and" | "or"))
        {
            let op = rest[pos].as_str();
            let left = self.parse_predicate_mode(&rest[..pos], subject, allow_active)?;
            let right = self.parse_predicate_mode(&rest[pos + 1..], subject, allow_active)?;
            for l in &left {
                for r in &right {
                    let narrow = if op == "and" {
                        Formula::and(vec![Formula::not(l.clone()), r.clone()])
                    } else {
                        Formula::or(vec![Formula::not(l.clone()), r.clone()])
                    };
                    out.push(narrow);
                }
            }
            self.note_ambiguity(AmbiguityKind::NegationScope);
        }
        Ok(dedup_formulas(out))
    }

    fn parse_either_predicate_mode(
        &mut self,
        tokens: &[String],
        subject: &Term,
        allow_active: bool,
    ) -> Result<Vec<Formula>, String> {
        let Some(pos) = tokens.iter().position(|token| token == "or") else {
            return Err("`either` is missing `or`".to_string());
        };
        let left = self.parse_predicate_mode(&tokens[..pos], subject, allow_active)?;
        let right = self.parse_predicate_mode(&tokens[pos + 1..], subject, allow_active)?;
        let mut out = Vec::new();
        for l in &left {
            for r in &right {
                // Inclusive reading.
                out.push(Formula::or(vec![l.clone(), r.clone()]));
                // Exclusive reading.
                out.push(Formula::or(vec![
                    Formula::and(vec![l.clone(), Formula::not(r.clone())]),
                    Formula::and(vec![Formula::not(l.clone()), r.clone()]),
                ]));
            }
        }
        self.note_rule(RuleId::InclusiveExclusiveEither);
        self.note_ambiguity(AmbiguityKind::EitherInclusiveExclusive);
        Ok(dedup_formulas(out))
    }
}

fn quantified_formulas(
    kind: QuantifierKind,
    guard: Option<Formula>,
    body: Formula,
    generic_only: bool,
) -> Vec<Formula> {
    let var = "x".to_string();
    match kind {
        QuantifierKind::Forall => vec![ReadingAlgebra::forall(
            &var,
            match guard {
                Some(guard) => ReadingAlgebra::implies(guard, body),
                None => body,
            },
        )],
        QuantifierKind::NegForall => vec![ReadingAlgebra::forall(
            &var,
            match guard {
                Some(guard) => ReadingAlgebra::implies(guard, body),
                None => body,
            },
        )],
        QuantifierKind::Exists => vec![Formula::Exists(
            var,
            Box::new(match guard {
                Some(guard) => Formula::and(vec![guard, body]),
                None => body,
            }),
        )],
        QuantifierKind::Indefinite => {
            let universal = Formula::Forall(
                var.clone(),
                Box::new(match guard.clone() {
                    Some(guard) => Formula::implies(guard, body.clone()),
                    None => body.clone(),
                }),
            );
            let existential = Formula::Exists(
                var,
                Box::new(match guard {
                    Some(guard) => Formula::and(vec![guard, body]),
                    None => body,
                }),
            );
            let generic = Formula::and(vec![universal, existential.clone()]);
            if generic_only {
                vec![generic]
            } else {
                vec![generic, existential]
            }
        }
    }
}

fn classify_quantifier(tokens: &[String]) -> Option<(QuantifierKind, QuantifierHead, &[String])> {
    let first = tokens.first()?.as_str();
    let second = tokens.get(1).map(String::as_str);
    match first {
        "all" | "every" | "each" | "any" => Some((
            QuantifierKind::Forall,
            QuantifierHead::Ordinary,
            &tokens[1..],
        )),
        "no" => {
            if matches!(second, Some("one" | "thing")) {
                Some((
                    QuantifierKind::NegForall,
                    QuantifierHead::Special,
                    &tokens[2..],
                ))
            } else {
                Some((
                    QuantifierKind::NegForall,
                    QuantifierHead::Ordinary,
                    &tokens[1..],
                ))
            }
        }
        "none" => Some((
            QuantifierKind::NegForall,
            QuantifierHead::Special,
            &tokens[1..],
        )),
        "nobody" => Some((
            QuantifierKind::NegForall,
            QuantifierHead::Special,
            &tokens[1..],
        )),
        "nothing" => Some((
            QuantifierKind::NegForall,
            QuantifierHead::Special,
            &tokens[1..],
        )),
        "someone" | "somebody" | "something" => Some((
            QuantifierKind::Exists,
            QuantifierHead::Special,
            &tokens[1..],
        )),
        "some" | "certain" => Some((
            QuantifierKind::Exists,
            QuantifierHead::Ordinary,
            &tokens[1..],
        )),
        "everyone" | "everybody" | "everything" | "anyone" | "anybody" | "anything" => Some((
            QuantifierKind::Forall,
            QuantifierHead::Special,
            &tokens[1..],
        )),
        "a" | "an" => Some((
            QuantifierKind::Indefinite,
            QuantifierHead::Ordinary,
            &tokens[1..],
        )),
        "at" if tokens.get(1).is_some_and(|token| token == "least")
            && tokens.get(2).is_some_and(|token| token == "one")
            && tokens.len() > 3 =>
        {
            Some((
                QuantifierKind::Exists,
                QuantifierHead::Ordinary,
                &tokens[3..],
            ))
        }
        _ => None,
    }
}

fn validate_subject(
    tokens: &[String],
    special: bool,
    lex: &Lexicon,
) -> Result<SubjectShape, String> {
    let tokens = trim_commas(tokens);
    if tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "if" | "when"
                | "while"
                | "because"
                | "where"
                | "whereas"
                | "although"
                | "though"
                | "unless"
                | "until"
                | "whether"
                | "then"
        )
    }) {
        return Err("subject contains an embedded clause".to_string());
    }
    if tokens.is_empty() {
        if special {
            return Ok(SubjectShape {
                special: true,
                head: Vec::new(),
                rel: None,
                modifier: None,
                number: SubjectNumber::Singular,
            });
        }
        return Err("empty subject".to_string());
    }
    if let Some(marker) = tokens.iter().position(|token| is_relative_marker(token)) {
        if matches!(tokens[marker].as_str(), "whose" | "whom") {
            return Err("relative pronoun is outside the fragment".to_string());
        }
        let head = tokens[..marker].to_vec();
        let rel = tokens[marker + 1..].to_vec();
        if rel.is_empty() {
            return Err("relative clause has no predicate".to_string());
        }
        if !special && head.is_empty() {
            return Err("relative clause has no head noun".to_string());
        }
        if head
            .iter()
            .any(|token| is_aux(token) || matches!(token.as_str(), "not" | "never"))
        {
            return Err("subject head contains a verb".to_string());
        }
        if content_words(&head).is_empty() && !special {
            return Err("relative clause has no head noun".to_string());
        }
        if content_words(&rel).is_empty() {
            return Err("relative clause has no predicate".to_string());
        }
        if rel.last().is_some_and(|token| is_bad_subject_end(token)) {
            return Err("relative clause ends in a function word".to_string());
        }
        if relative_has_explicit_subject(&rel) {
            return Err("object relative clause is outside the fragment".to_string());
        }
        if rel
            .iter()
            .any(|token| matches!(token.as_str(), "whose" | "whom"))
        {
            return Err("relative pronoun is outside the fragment".to_string());
        }
        let number = if special && head.is_empty() {
            SubjectNumber::Singular
        } else {
            subject_number(&head)?
        };
        let modifier = if special && !head.is_empty() {
            Some(head.clone())
        } else {
            None
        };
        return Ok(SubjectShape {
            special,
            head: if special { Vec::new() } else { head },
            rel: Some(rel),
            modifier,
            number,
        });
    }
    if tokens.len() >= 4
        && let Some(to_at) = tokens.windows(3).position(|window| {
            window[0] == "to" && window[1] == "be" && is_passive_participle(&window[2])
        })
        && to_at >= 1
        && to_at + 2 == tokens.len() - 1
    {
        let head = trim_commas(&tokens[..to_at]).to_vec();
        let reduced = tokens[to_at..].to_vec();
        if content_words(&head).is_empty() {
            return Err("reduced relative has no head noun".to_string());
        }
        if head
            .iter()
            .any(|token| is_aux(token) || matches!(token.as_str(), "not" | "never"))
        {
            return Err("subject head contains a verb".to_string());
        }
        let number = if special && head.is_empty() {
            SubjectNumber::Singular
        } else {
            subject_number(&head)?
        };
        let modifier = if special && !head.is_empty() {
            Some(head.clone())
        } else {
            None
        };
        return Ok(SubjectShape {
            special,
            head: if special { Vec::new() } else { head },
            rel: Some(reduced),
            modifier,
            number,
        });
    }
    if tokens
        .iter()
        .any(|token| is_aux(token) || matches!(token.as_str(), "not" | "never"))
    {
        return Err("subject contains a verb".to_string());
    }
    if tokens.last().is_some_and(|token| is_bad_subject_end(token)) {
        return Err("subject ends in a function word".to_string());
    }
    if special {
        let number = if content_words(tokens).is_empty() {
            return Err("modifier is empty".to_string());
        } else {
            SubjectNumber::Singular
        };
        return Ok(SubjectShape {
            special: true,
            head: Vec::new(),
            rel: None,
            modifier: Some(tokens.to_vec()),
            number,
        });
    }
    let mut number = subject_number(tokens)?;
    if tokens.len() > 1 {
        for index in 1..tokens.len() {
            let modifier_start = if tokens[index] == "," {
                tokens
                    .get(index + 1)
                    .is_some_and(|token| is_subject_modifier_start(token))
            } else {
                is_subject_modifier_start(&tokens[index])
            };
            if !modifier_start {
                continue;
            }
            let prefix = trim_commas(&tokens[..index]);
            let words = content_words(prefix);
            if !words.is_empty() && lex.find_any(&words).is_some() {
                number = subject_number(prefix)?;
                break;
            }
        }
    }
    Ok(SubjectShape {
        special: false,
        head: tokens.to_vec(),
        rel: None,
        modifier: None,
        number,
    })
}

fn split_participial_modifier<'a>(
    tokens: &'a [String],
    lex: &Lexicon,
) -> Option<(&'a [String], &'a [String])> {
    for index in 1..tokens.len() {
        if !is_subject_modifier_start(&tokens[index]) {
            continue;
        }
        if let Some(next) = tokens.get(index + 1) {
            let continuation_ok = is_preposition(next)
                || matches!(
                    next.as_str(),
                    "that"
                        | "who"
                        | "which"
                        | "whom"
                        | "whose"
                        | "to"
                        | "not"
                        | "never"
                        | "and"
                        | "or"
                )
                || is_aux(next)
                || is_pronoun(next)
                || is_object_determiner(next)
                || is_leading_adverb(next);
            if !continuation_ok {
                continue;
            }
        }
        let prefix = trim_commas(&tokens[..index]);
        let modifier = trim_commas(&tokens[index..]);
        if prefix.is_empty() || modifier.is_empty() {
            continue;
        }
        if prefix.last().is_some_and(|token| is_bad_subject_end(token)) {
            continue;
        }
        let words = content_words(prefix);
        if words.is_empty() {
            continue;
        }
        let closed = words.iter().any(|word| {
            is_closed_class_word(word)
                || word.chars().all(|ch| ch.is_ascii_digit())
                || matches!(
                    word.as_str(),
                    "one"
                        | "two"
                        | "three"
                        | "four"
                        | "five"
                        | "six"
                        | "seven"
                        | "eight"
                        | "nine"
                        | "ten"
                        | "first"
                        | "second"
                        | "third"
                        | "last"
                        | "next"
                )
        });
        if !closed && (lex.find_any(&words).is_some() || words.len() <= 2) {
            return Some((prefix, modifier));
        }
    }
    None
}

fn looks_like_titled_name(tokens: &[String]) -> bool {
    if tokens.len() < 2 {
        return false;
    }
    if !tokens.iter().all(|token| {
        token != ","
            && !is_preposition(token)
            && !is_aux(token)
            && !matches!(token.as_str(), "not" | "never" | "and" | "or")
    }) {
        return false;
    }
    matches!(
        tokens[0].as_str(),
        "professor"
            | "dr"
            | "mr"
            | "mrs"
            | "ms"
            | "miss"
            | "sir"
            | "lady"
            | "lord"
            | "king"
            | "queen"
            | "coach"
            | "captain"
            | "president"
            | "judge"
            | "saint"
    )
}

fn is_subject_modifier_start(token: &str) -> bool {
    is_passive_participle(token)
        || (token.len() > 4 && token.ends_with("ing"))
        || matches!(token, "born" | "known" | "based")
}

fn subject_number(head: &[String]) -> Result<SubjectNumber, String> {
    let cleaned: Vec<String> = head
        .iter()
        .filter(|token| token.as_str() != ",")
        .flat_map(|token| token.split('-').map(str::to_string))
        .collect();
    if cleaned.len() == 1 && is_pronoun(&cleaned[0]) {
        return Ok(match cleaned[0].as_str() {
            "they" | "we" => SubjectNumber::Plural,
            "you" => SubjectNumber::Ambiguous,
            _ => SubjectNumber::Singular,
        });
    }
    // A leading prepositional phrase modifies the head noun; number comes
    // from the noun before the first preposition.
    let mut prefix = Vec::new();
    for token in &cleaned {
        if is_preposition(token) && !prefix.is_empty() {
            break;
        }
        prefix.push(token.clone());
    }
    if prefix.is_empty() {
        prefix = cleaned;
    }
    if prefix.iter().any(|token| token == "and") {
        if content_words(&prefix).is_empty() {
            return Err("empty subject".to_string());
        }
        return Ok(SubjectNumber::Plural);
    }
    let words = content_words(&prefix);
    let last = words
        .last()
        .cloned()
        .ok_or_else(|| "subject has no content word".to_string())?;
    if matches!(
        last.as_str(),
        "one"
            | "everyone"
            | "someone"
            | "anyone"
            | "nobody"
            | "nothing"
            | "everything"
            | "something"
            | "anything"
    ) {
        return Ok(SubjectNumber::Singular);
    }
    if is_irregular_plural(&last) {
        return Ok(SubjectNumber::Plural);
    }
    if (last.len() > 3 && last.ends_with("men")) || last.ends_with("people") {
        return Ok(SubjectNumber::Ambiguous);
    }
    if last.len() > 2 && last.ends_with('s') && !last.ends_with("ss") {
        return Ok(SubjectNumber::Ambiguous);
    }
    Ok(SubjectNumber::Singular)
}

fn classify_starter(first: &str) -> Option<(u8, VerbForm, bool)> {
    if matches!(first, "either" | "both" | "neither") {
        return Some((0, VerbForm::Neutral, true));
    }
    match first {
        "is" | "was" | "has" | "does" => return Some((0, VerbForm::Singular, false)),
        "are" | "were" | "have" | "do" => return Some((0, VerbForm::Plural, false)),
        "will" | "would" | "shall" | "should" | "can" | "could" | "may" | "might" | "must"
        | "had" => return Some((0, VerbForm::Neutral, false)),
        _ => {}
    }
    if matches!(first, "never" | "not") {
        return Some((1, VerbForm::Neutral, false));
    }
    if is_closed_class_word(first) {
        return None;
    }
    if is_irregular_past(first) {
        return Some((1, VerbForm::Neutral, false));
    }
    if first.len() > 2 && first.ends_with('s') && !first.ends_with("ss") {
        return Some((2, VerbForm::Singular, false));
    }
    if first.len() > 3 && (first.ends_with("ed") || first.ends_with("ing")) {
        return Some((2, VerbForm::Neutral, false));
    }
    if first.len() > 2 && first.ends_with("ly") {
        return Some((2, VerbForm::Neutral, false));
    }
    Some((2, VerbForm::Plural, false))
}

fn agree(number: SubjectNumber, form: VerbForm) -> Option<SubjectNumber> {
    match (number, form) {
        (SubjectNumber::Singular, VerbForm::Plural)
        | (SubjectNumber::Plural, VerbForm::Singular) => None,
        (SubjectNumber::Singular, _) => Some(SubjectNumber::Singular),
        (SubjectNumber::Plural, _) => Some(SubjectNumber::Plural),
        (SubjectNumber::Ambiguous, VerbForm::Singular) => Some(SubjectNumber::Singular),
        (SubjectNumber::Ambiguous, VerbForm::Plural) => Some(SubjectNumber::Plural),
        (SubjectNumber::Ambiguous, VerbForm::Neutral) => Some(SubjectNumber::Ambiguous),
    }
}

fn split_main_is_plural(main: &[String]) -> bool {
    let first = trim_commas(main).first().map(String::as_str).unwrap_or("");
    matches!(
        classify_starter(first),
        Some((0, VerbForm::Plural, _)) | Some((1, VerbForm::Plural, _))
    )
}

fn trim_commas(tokens: &[String]) -> &[String] {
    let mut start = 0;
    let mut end = tokens.len();
    while start < end && tokens[start] == "," {
        start += 1;
    }
    while end > start && tokens[end - 1] == "," {
        end -= 1;
    }
    &tokens[start..end]
}

fn trim_commas_in_place(tokens: &mut Vec<String>) {
    while tokens.first().is_some_and(|token| token == ",") {
        tokens.remove(0);
    }
    while tokens.last().is_some_and(|token| token == ",") {
        tokens.pop();
    }
}

fn split_all_on_word(tokens: &[String], word: &str) -> Vec<Vec<String>> {
    let mut parts = vec![Vec::new()];
    for token in tokens {
        if token == word {
            parts.push(Vec::new());
        } else {
            parts.last_mut().expect("part").push(token.clone());
        }
    }
    parts
}

fn constant_key(head: &[String]) -> Result<String, String> {
    let mut words: Vec<String> = head
        .iter()
        .filter(|token| token.as_str() != ",")
        .cloned()
        .collect();
    if words.first().is_some_and(|token| token == "the") {
        words.remove(0);
    }
    if words.is_empty() {
        return Err("empty ground subject".to_string());
    }
    Ok(words.join("_"))
}

fn dedup_formulas(readings: Vec<Formula>) -> Vec<Formula> {
    readings
        .into_iter()
        .collect::<BTreeSet<Formula>>()
        .into_iter()
        .collect()
}

fn collect_ground_claims(
    formula: &Formula,
    negated: bool,
    frames: &BTreeMap<&str, &[String]>,
    out: &mut BTreeSet<ClaimFact>,
) {
    match formula {
        Formula::Atom(atom) => {
            if atom.args.iter().all(|arg| matches!(arg, Term::Const(_))) {
                let words = frames
                    .get(atom.predicate.as_str())
                    .map(|words| words.to_vec())
                    .unwrap_or_else(|| vec![atom_label(atom)]);
                out.insert(ClaimFact {
                    predicate: atom.predicate.clone(),
                    words,
                    args: atom
                        .args
                        .iter()
                        .map(|arg| match arg {
                            Term::Const(name) | Term::Var(name) => name.clone(),
                        })
                        .collect(),
                    polarity: !negated,
                });
            }
        }
        Formula::Not(inner) => collect_ground_claims(inner, !negated, frames, out),
        Formula::And(items) | Formula::Or(items) => {
            for item in items {
                collect_ground_claims(item, negated, frames, out);
            }
        }
        Formula::Implies(_, _) => {}
        Formula::Forall(_, body) | Formula::Exists(_, body) => {
            collect_ground_claims(body, negated, frames, out)
        }
    }
}

// ---------------------------------------------------------------- entry points

/// Evaluate a truth-value query over `text`. The document is parsed first so
/// the shared local lexicon is anchored in premise wording; the query reuses
/// those local distinctions.
pub fn evaluate_document(text: &str, query: &str) -> Result<Outcome, FirstOrderError> {
    evaluate_document_inner(text, query, &BTreeSet::new(), false, &[])
}

pub fn evaluate_closed_world_hypothesis(
    text: &str,
    query: &str,
) -> Result<Outcome, FirstOrderError> {
    evaluate_document_inner(text, query, &BTreeSet::new(), true, &[])
}

/// Evaluate using learned rewrite laws admitted in `law_field` (cells under
/// `rewrite/...`). Proposals are data, never built-in benchmark vocabulary.
pub fn evaluate_document_with_field(
    text: &str,
    query: &str,
    law_field: &Field,
) -> Result<Outcome, FirstOrderError> {
    let learned = LearnedRewrite::from_field(law_field);
    evaluate_document_inner(text, query, &BTreeSet::new(), false, &learned)
}

#[cfg(test)]
fn evaluate_document_with_disabled(
    text: &str,
    query: &str,
    disabled: &BTreeSet<FrameConstructorKind>,
) -> Result<Outcome, FirstOrderError> {
    evaluate_document_inner(text, query, disabled, false, &[])
}

fn evaluate_document_inner(
    text: &str,
    query: &str,
    disabled: &BTreeSet<FrameConstructorKind>,
    closed_world: bool,
    learned_rewrites: &[LearnedRewrite],
) -> Result<Outcome, FirstOrderError> {
    let premises_sentences = crate::propositional::sentences(text);
    let argument_lexicon = ArgumentLexicon::from_document(text, query);
    if premises_sentences.is_empty() {
        return Err(FirstOrderError {
            line: None,
            sentence: query.to_string(),
            reason: "no premises to evaluate".to_string(),
            kind: RefusalKind::OutsideFragment,
        });
    }
    // The whole argument prior to its parts: a prepass gathers local lexical
    // distinctions across every sentence without narrowing them, so later
    // compositional readings are order-independent.
    let mut prepass = Parser::new();
    prepass.argument = argument_lexicon.clone();
    prepass.decompose = false;
    prepass.disabled_constructors = disabled.clone();
    prepass.learned_rewrites = learned_rewrites.to_vec();
    for (line, sentence) in &premises_sentences {
        prepass.set_source(Some(*line), format!("p{line}"));
        let _ = prepass.parse_sentence(sentence);
    }
    prepass.set_source(None, "query".to_string());
    let _ = prepass.parse_sentence(query);
    let mut parser = Parser::new();
    parser.lex = prepass.lex;
    parser.argument = argument_lexicon;
    parser.frames = prepass.frames;
    parser.disabled_constructors = disabled.clone();
    parser.learned_rewrites = learned_rewrites.to_vec();
    let mut premise_readings: Vec<(usize, Vec<Formula>)> = Vec::new();
    let mut reading_provenance: Vec<ReadingProvenance> = Vec::new();
    let mut direction_line = None;
    for (line, sentence) in premises_sentences {
        let was_disjoint = parser.direction_disjoint;
        parser.set_source(Some(line), format!("p{line}"));
        let readings = parser
            .parse_sentence(&sentence)
            .map_err(|reason| FirstOrderError {
                line: Some(line),
                sentence: sentence.clone(),
                reason,
                kind: RefusalKind::OutsideFragment,
            })?;
        if let Some(trace) = parser.last_reading() {
            reading_provenance.push(trace);
        }
        if parser.direction_disjoint && !was_disjoint {
            direction_line = Some(line);
        }
        premise_readings.push((line, readings));
    }
    parser.set_source(None, "query".to_string());
    let query_readings = parser.parse_sentence(query).map_err(|reason| {
        let kind = if reason.contains("too many") || reason.contains("ambiguous") {
            RefusalKind::AmbiguousReading
        } else {
            RefusalKind::OutsideFragment
        };
        FirstOrderError {
            line: None,
            sentence: query.to_string(),
            reason,
            kind,
        }
    })?;
    let source_premise_readings = premise_readings.clone();
    if parser.direction_disjoint
        && let Some(axiom) = parser.direction_disjoint_axiom()
    {
        premise_readings.push((direction_line.unwrap_or(1), vec![axiom]));
    }
    if let Some(trace) = parser.last_reading() {
        reading_provenance.push(trace);
    }
    let mut hypothetical_assumptions = Vec::new();
    if closed_world {
        let assumptions = instantiate_negative_templates(&premise_readings, &query_readings);
        if !assumptions.is_empty() {
            let line = premise_readings.last().map(|(line, _)| *line).unwrap_or(1);
            hypothetical_assumptions = assumptions.iter().map(|(label, _)| label.clone()).collect();
            let formulas: Vec<Formula> = assumptions
                .into_iter()
                .map(|(_, formula)| formula)
                .collect();
            premise_readings.push((line, vec![ReadingAlgebra::and_all(formulas)]));
        }
    }

    let mut combinations: Vec<(Vec<Formula>, Formula)> =
        vec![(Vec::new(), Formula::And(Vec::new()))];
    let mut first = true;
    for (_, readings) in &premise_readings {
        let mut next = Vec::new();
        for (premises, _) in &combinations {
            for reading in readings {
                let mut list = premises.clone();
                list.push(reading.clone());
                if first || next.len() < MAX_ARGUMENT_READINGS * MAX_ARGUMENT_READINGS {
                    next.push((list, Formula::And(Vec::new())));
                }
            }
        }
        combinations = next;
        first = false;
        if combinations.len() > MAX_ARGUMENT_READINGS {
            return Err(FirstOrderError {
                line: None,
                sentence: query.to_string(),
                reason: format!(
                    "more than {MAX_ARGUMENT_READINGS} combined readings across the argument"
                ),
                kind: RefusalKind::AmbiguousReading,
            });
        }
    }
    let mut full: Vec<(Vec<Formula>, Formula)> = Vec::new();
    for (premises, _) in combinations {
        for query_reading in &query_readings {
            full.push((premises.clone(), query_reading.clone()));
        }
    }
    if full.len() > MAX_ARGUMENT_READINGS {
        return Err(FirstOrderError {
            line: Some(premises_sentences_len(text)),
            sentence: query.to_string(),
            reason: format!(
                "more than {MAX_ARGUMENT_READINGS} combined readings across the argument"
            ),
            kind: RefusalKind::AmbiguousReading,
        });
    }
    let mut results: Vec<Truth> = Vec::new();
    let mut decisions = Vec::new();
    for (premises, query_formula) in &full {
        match decide(premises, query_formula) {
            Ok(decision) => {
                if !results.contains(&decision.truth) {
                    results.push(decision.truth);
                }
                decisions.push(decision);
            }
            Err((kind, reason)) => {
                return Err(FirstOrderError {
                    line: None,
                    sentence: query.to_string(),
                    reason,
                    kind,
                });
            }
        }
    }
    if results.len() > 1 {
        let labels: Vec<&str> = results.iter().map(|truth| truth.label()).collect();
        return Err(FirstOrderError {
            line: None,
            sentence: query.to_string(),
            reason: format!(
                "alternative readings disagree ({}); refusing to collapse them",
                labels.join(" / ")
            ),
            kind: RefusalKind::AmbiguousReading,
        });
    }
    let Some(first_decision) = decisions.first() else {
        return Err(FirstOrderError {
            line: None,
            sentence: query.to_string(),
            reason: "no evaluable reading".to_string(),
            kind: RefusalKind::OutsideFragment,
        });
    };
    let frames = parser.frames.frames();
    let premise_laws: BTreeMap<usize, BTreeSet<String>> = reading_provenance
        .iter()
        .filter_map(|trace| {
            trace
                .line
                .map(|line| (line, trace.rules.iter().cloned().collect()))
        })
        .collect();
    let query_laws: BTreeSet<String> = reading_provenance
        .iter()
        .filter(|trace| trace.span == "query")
        .flat_map(|trace| trace.rules.iter().cloned())
        .collect();
    let mut argument_forms = Vec::new();
    for (line, readings) in &source_premise_readings {
        let laws = premise_laws.get(line).cloned().unwrap_or_default();
        for formula in readings {
            let (claim, cells) = formula_projection(formula, &frames, *line, &laws);
            argument_forms.push(OutcomeForm {
                line: Some(*line),
                claim,
                cells,
            });
        }
    }
    for formula in &query_readings {
        let (claim, cells) = formula_projection(formula, &frames, 0, &query_laws);
        argument_forms.push(OutcomeForm {
            line: None,
            claim,
            cells,
        });
    }
    let mut field = Field::new();
    for form in &argument_forms {
        for cell in &form.cells {
            field.observe(cell.clone());
        }
    }
    for trace in &reading_provenance {
        let span = CellSpan::new(trace.span.clone(), trace.line.unwrap_or(0));
        let premises: Vec<String> = trace.frames.iter().cloned().collect();
        for law in &trace.rules {
            let cell = Cell::enfoldment(law.clone(), premises.clone(), span.clone());
            field.enfold(law.clone(), premises.clone(), cell);
        }
    }
    let conclusion = format!("{}:{}", first_decision.truth.label(), query);
    field.admit(
        Cell::new(
            vec!["proof".to_string(), "conclusion".to_string()],
            conclusion.clone(),
        )
        .with_law(first_decision.proof_kind),
        first_decision.proof_kind,
    );
    for (index, step) in first_decision.trace.iter().enumerate() {
        let support = Support {
            spans: Vec::new(),
            premises: step.premises.clone(),
            laws: BTreeSet::from([step.rule.clone()]),
        };
        let cell = Cell::new(
            vec![
                "proof".to_string(),
                "tableau".to_string(),
                index.to_string(),
            ],
            format!("{}:{}", step.rule, step.conclusion),
        )
        .with_contact(false)
        .with_support(support);
        field.enfold(step.rule.clone(), step.premises.clone(), cell);
    }
    let frame_words: BTreeMap<&str, &[String]> = frames
        .iter()
        .map(|frame| (frame.key.as_str(), frame.words.as_slice()))
        .collect();
    let mut claim_set = BTreeSet::new();
    for (_, readings) in &premise_readings {
        for formula in readings {
            collect_ground_claims(formula, false, &frame_words, &mut claim_set);
        }
    }
    for formula in &query_readings {
        collect_ground_claims(formula, false, &frame_words, &mut claim_set);
    }
    let claims: Vec<ClaimFact> = claim_set.into_iter().collect();
    let active_rules: Vec<String> = parser
        .frames
        .active_rules(&reading_provenance)
        .into_iter()
        .collect();
    let mut missing_links = Vec::new();
    if first_decision.truth == Truth::Uncertain {
        let query_atoms: BTreeSet<String> = reading_provenance
            .iter()
            .filter(|trace| trace.span == "query")
            .flat_map(|trace| trace.atoms.iter().cloned())
            .collect();
        for frame in &frames {
            if query_atoms.contains(&frame.key)
                && !frame
                    .spans
                    .iter()
                    .any(|span| span != "query" && span.starts_with('p'))
            {
                missing_links.push(MissingLink {
                    kind: MissingLinkKind::QueryOnlyFrame,
                    detail: format!(
                        "frame `{}` appears only in the query; no premise attests it",
                        frame.words.join(" ")
                    ),
                    frame_keys: vec![frame.key.clone()],
                });
            }
        }
        let mut model_gaps: Vec<(String, Vec<String>)> = decisions
            .iter()
            .flat_map(|decision| decision.model_gaps.iter().cloned())
            .collect();
        model_gaps.sort();
        model_gaps.dedup();
        for (detail, frame_keys) in model_gaps {
            missing_links.push(MissingLink {
                kind: MissingLinkKind::ModelDifference,
                detail,
                frame_keys,
            });
        }
        missing_links.sort();
        missing_links.dedup();
    }
    let mut probes = AbductiveProbes::new(query);
    if first_decision.truth == Truth::Uncertain {
        for link in &missing_links {
            probes.push(AbductiveProbe::from_missing_link(query, link));
        }
        if probes.is_empty() {
            probes.push(AbductiveProbe::from_unknown(
                query,
                "premises entail neither the statement nor its negation",
                "first_order:model_pair",
            ));
        }
        probes.project_into(&mut field);
    }
    let proof_witness = Witness::from_field(&field, "first_order", conclusion);
    let mut predicates = BTreeSet::new();
    let mut terms = BTreeSet::new();
    for (premises, query_formula) in &full {
        for formula in premises.iter().chain(std::iter::once(query_formula)) {
            collect_predicates(formula, &mut predicates);
            collect_constants(formula, &mut terms);
        }
    }
    let steps: usize = decisions.iter().map(|d| d.steps).sum();
    let branches: usize = decisions.iter().map(|d| d.branches).sum();
    let readings = decisions.len();
    let digest_text = format!(
        "{:?}|{}|{}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{}|{}",
        first_decision.truth,
        first_decision.proof_kind,
        predicates.len(),
        terms.len(),
        steps,
        branches,
        readings,
        frames,
        reading_provenance,
        missing_links,
        active_rules,
        field.digest(),
        proof_witness.digest,
    );
    let reading_digest = format!("{:016x}", crate::adapter::fnv_str(&digest_text));
    let named_terms: Vec<String> = terms
        .iter()
        .filter_map(|term| match term {
            Term::Const(name) => Some(name.clone()),
            Term::Var(_) => None,
        })
        .collect();
    Ok(Outcome {
        truth: first_decision.truth,
        predicates: predicates.len(),
        terms: terms.len(),
        premises: premise_readings.iter().map(|(line, _)| *line).collect(),
        proof_kind: first_decision.proof_kind,
        steps,
        branches,
        readings,
        model_terms: first_decision.model_terms.clone(),
        frames,
        reading_provenance,
        missing_links,
        active_rules,
        reading_digest,
        hypothetical_assumptions,
        named_terms,
        claims,
        argument_forms,
        probes,
        field,
        proof_witness,
    })
}

fn premises_sentences_len(text: &str) -> usize {
    crate::propositional::sentences(text).len().max(1)
}

/// Whether the argument uses first-order structure rather than the
/// propositional claim/factive frames of a meta-language argument.
pub fn looks_first_order(text: &str, query: &str) -> bool {
    let combined = format!("{} {}", text, query).to_ascii_lowercase();
    const PROPOSITIONAL_FRAMES: &[&str] = &[
        "the claim that",
        "the claim,",
        "the statement that",
        "the statement,",
        "the statement '",
        "the statement \"",
        "the notion that",
        "the idea that",
        "we know that",
        "when we know",
        "once we know",
        "one may reasonably assume",
        "we can assume",
        "assuming the statement",
        "assuming the claim",
        "assuming that",
        "assuming it is",
        "provided that",
        "given that",
        "whenever it is",
        "so long as",
        "on the condition",
        "should it be",
        "it is rational",
        "it is reasonable",
        "it is fair",
        "it is a fact that",
        "it is a common misconception",
        "there is good reason to believe",
        "those that suggest",
        "some people mistakenly",
        "many people rightly",
        "it follows that",
        "can be inferred",
        "does not hold",
        "does not correspond",
        "is untrue",
    ];
    !PROPOSITIONAL_FRAMES
        .iter()
        .any(|frame| combined.contains(frame))
}
#[cfg(test)]
mod tests {
    use super::*;

    fn check(text: &str, query: &str) -> Truth {
        evaluate_document(text, query).expect("evaluate").truth
    }

    #[test]
    fn universal_syllogism_entails_its_conclusion() {
        let text = "All squares have four sides.\nAll four-sided things are shapes.";
        assert_eq!(check(text, "All squares are shapes."), Truth::True);
    }

    #[test]
    fn ground_fact_and_universal_rule_chain() {
        let text =
            "All aliens are extraterrestrial.\nNo extraterrestrial is human.\nMarvin is an alien.";
        assert_eq!(check(text, "Marvin is human."), Truth::False);
        assert_eq!(check(text, "Marvin is extraterrestrial."), Truth::True);
    }

    #[test]
    fn existential_witness_and_missing_relation_are_uncertain() {
        let text = "All rabbits are cute.\nSome turtles exist.\nRock is still.";
        let outcome = evaluate_document(text, "Rock is a turtle.").expect("evaluate");
        assert_eq!(outcome.truth, Truth::Uncertain);
        assert_eq!(outcome.model_terms.len(), 2);
    }

    #[test]
    fn reduced_and_object_relative_clauses_compose() {
        let text =
            "Some animals to be bred-back resemble animals that are extinct.\nAurochs are extinct.";
        let outcome =
            evaluate_document(text, "Aurochs are extinct.").expect("relative forms parse");
        assert_eq!(outcome.truth, Truth::True);
        let specs = outcome.argument_specs("doc.md");
        let relative = specs
            .iter()
            .find(|spec| spec.key().contains("resemble"))
            .expect("object relative relation");
        let key = relative.key();
        assert!(key.contains("exists"), "{key}");
        assert!(key.contains("predicate|x|is|to_bred_back"), "{key}");
        assert!(key.contains("predicate|x|is|animals"), "{key}");
        assert!(key.contains("predicate|y0|is|extinct"), "{key}");
        assert!(key.contains("relation|x|resemble|y0"), "{key}");
    }

    #[test]
    fn object_relative_guard_requires_subject_relative_predicate() {
        let tokens = |text: &str| {
            text.split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        assert!(object_relative_split(&tokens("animals that are extinct")).is_some());
        assert!(object_relative_split(&tokens("animals that eat meat")).is_some());
        assert!(object_relative_split(&tokens("a book that John wrote")).is_none());
        assert!(object_relative_split(&tokens("a book that the teacher wrote")).is_none());
    }

    #[test]
    fn relative_clause_with_guard_is_applied() {
        let text = "All students who regularly drink coffee are dependent on caffeine.\nRina is a student.\nRina regularly drinks coffee.";
        assert_eq!(check(text, "Rina is dependent on caffeine."), Truth::True);
    }

    #[test]
    fn object_gap_relative_clause_refuses_by_name() {
        let subject: Vec<String> = "books that John wrote"
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let error = validate_subject(&subject, false, &Lexicon::default())
            .expect_err("object-gap subject relative");
        assert!(error.contains("object relative clause"), "{error}");
        let error = evaluate_document("John is a book that Mary wrote.", "John is a book.")
            .expect_err("object-gap predicate relative");
        assert!(
            error.to_string().contains("object relative clause"),
            "{error}"
        );
    }

    #[test]
    fn either_or_ambiguity_disagreement_refuses() {
        let error = evaluate_document(
            "Alice is a student.\nEither Alice is a student or Alice is a teacher.",
            "Alice is not a teacher.",
        )
        .expect_err("ambiguous either/or");
        assert_eq!(error.kind, RefusalKind::AmbiguousReading, "{error}");
    }

    #[test]
    fn verbless_either_partition_composes_universal() {
        let text = "All cats are mammals.\nAll dogs are mammals.\nEither a cat or a dog.";
        assert_eq!(check(text, "Everything is a mammal."), Truth::True);
    }

    #[test]
    fn indefinite_generic_ambiguity_disagreement_refuses() {
        let error = evaluate_document("A dog is a mammal.", "All dogs are mammals.")
            .expect_err("ambiguous generic");
        assert_eq!(error.kind, RefusalKind::AmbiguousReading, "{error}");
    }

    #[test]
    fn inconsistent_premises_refuse_by_kind() {
        let error = evaluate_document("Marvin is human.\nMarvin is not human.", "Marvin is human.")
            .expect_err("inconsistent");
        assert_eq!(error.kind, RefusalKind::InconsistentPremises, "{error}");
    }

    #[test]
    fn postposed_and_biconditional_conditionals_parse() {
        let text = "Maya will play violin if and only if she never injures her fingers.";
        assert_eq!(
            check(
                text,
                "If Maya plays violin, then Maya does not injure her fingers."
            ),
            Truth::True
        );
        let text = "All pets are friendly if they are dogs.\nRex is a dog and a pet.";
        assert_eq!(check(text, "Rex is friendly."), Truth::True);
    }

    #[test]
    fn noun_phrase_pp_decomposition_is_consistent() {
        let text = "All students in the class are kind.\nRina is a student in the class.";
        assert_eq!(check(text, "Rina is kind."), Truth::True);
    }

    #[test]
    fn negation_scope_ambiguity_disagrees_and_refuses() {
        let error = evaluate_document(
            "Stephen is not a centerback.\nStephen is a defender.",
            "Stephen is not both a centerback and a defender.",
        );
        assert_eq!(error.expect("wide not both").truth, Truth::True);

        let text = "Stephen is not a centerback.\nStephen is a defender.";
        assert_eq!(
            check(text, "Stephen is not a centerback and a defender."),
            Truth::True
        );
    }

    #[test]
    fn modal_predicates_are_not_collapsed() {
        let text = "If George can compose and wants to compose, he will compose.\nIf George likes music, he wants to compose.\nIf George has access to a program, he can compose.";
        assert_eq!(
            check(
                text,
                "If George likes music and has access to a program, he will compose."
            ),
            Truth::True
        );
        // The converse direction is not forced by the premises.
        assert_eq!(
            evaluate_document(
                "If George likes music, he wants to compose.\nIf George has access to a program, he can compose.\nIf George can compose and wants to compose, he will compose.",
                "If George will not compose, George can not compose."
            )
            .expect("modal")
            .truth,
            Truth::Uncertain
        );
    }

    #[test]
    fn embedded_clause_refuses_by_name() {
        let error = evaluate_document(
            "All people whose dogs bark are tired.\nRina is a person whose dogs bark.",
            "Rina is tired.",
        )
        .expect_err("relative pronoun");
        assert!(error.to_string().contains("relative pronoun"), "{error}");
        let error = evaluate_document(
            "A hawk lands because it is hungry.\nA hawk is a bird.",
            "A hawk is hungry.",
        )
        .expect_err("embedded causal clause");
        assert!(error.to_string().contains("embedded clause"), "{error}");
    }

    #[test]
    fn active_and_passive_relations_share_one_atom() {
        let text = "The teacher leads Alice.\nAlice is led by the teacher.";
        assert_eq!(check(text, "The teacher leads Alice."), Truth::True);
        assert_eq!(check(text, "Alice is led by the teacher."), Truth::True);

        let text = "All orchestras are led by conductors.\nVienna is an orchestra.\nBeethoven leads Vienna.";
        assert_eq!(
            check(text, "Some conductors lead an orchestra."),
            Truth::True
        );
    }

    #[test]
    fn relation_objects_bind_existentials_in_rules() {
        let text = "Symphony No. 9 is a music piece.\nVienna Music Society is an orchestra.\nVienna Music Society premiered Symphony No. 9.";
        assert_eq!(
            check(text, "Some orchestras premiered music pieces."),
            Truth::True
        );
    }

    #[test]
    fn relation_guards_and_object_variables_do_not_capture() {
        let text = "Every manager leads a team.\nAlice is a manager.";
        assert_eq!(check(text, "Alice leads a team."), Truth::True);
    }

    #[test]
    fn double_object_arity_refuses_by_name() {
        let error = evaluate_document(
            "Alice gave Bob a book.\nBob is a friend.",
            "Alice gave Bob a book.",
        )
        .expect_err("arity above two");
        assert!(error.to_string().contains("arity above two"), "{error}");
    }

    #[test]
    fn passive_bare_singular_role_ambiguity_refuses() {
        let error = evaluate_document("Alice is led by Bob.", "Bob leads Alice.")
            .expect_err("role ambiguity");
        assert_eq!(error.kind, RefusalKind::AmbiguousReading, "{error}");
    }

    #[test]
    fn relational_roles_chain_through_class_guards_and_universal_objects() {
        let text = "Every guide is a mentor.\nAll mentors guide Bob.\nAlice is a mentor.\nAll mentors praise every student.\nBob is a student.";
        assert_eq!(check(text, "Alice guides Bob."), Truth::True);
        assert_eq!(check(text, "Alice praises Bob."), Truth::True);
    }

    #[test]
    fn compositional_nominals_and_coordinated_names_stay_attested() {
        let text = "All Romance languages are Indo-European languages.\nFrench and Spanish are both Romance languages.";
        assert_eq!(
            check(text, "French is an Indo-European language."),
            Truth::True
        );
        let text = "Platypus have no teeth.\nPlatypus are mammals.";
        assert_eq!(
            check(text, "Platypus are mammals with no teeth."),
            Truth::True
        );
        // Possessive structure is not silently reduced to an intersective
        // adjective conjunction.
        let text =
            "Some companies' stocks are growth companies' stocks.\nKO is a mature company's stock.";
        assert_eq!(check(text, "KO is a company stock."), Truth::Uncertain);
    }

    #[test]
    fn indefinite_generic_with_existential_import_and_adverbs() {
        let text = "A duster is a household appliance that does not suck.";
        assert_eq!(
            check(text, "If something is a household appliance, it sucks."),
            Truth::False
        );
        let text = "A hawk never lands.\nSome birds are hawks.";
        assert_eq!(check(text, "All birds land."), Truth::False);
    }

    #[test]
    fn sentence_coordination_truth_wrappers_and_at_least_one() {
        let text = "Alice is happy or Bob is sad.\nAlice is not happy.";
        assert_eq!(check(text, "Bob is sad."), Truth::True);
        assert_eq!(
            check("Alice is happy.", "It is not true that Alice is happy."),
            Truth::False
        );
        assert_eq!(
            check("At least one event is happy.", "Some event is happy."),
            Truth::True
        );
    }

    #[test]
    fn participial_postmodifiers_and_known_constants_compose() {
        let text = "All students working in the lab are instructed by professor David.\nAll students instructed by professor David are taking the database course.\nJames is a student working in the lab.";
        assert_eq!(
            check(text, "James is taking the database course."),
            Truth::True
        );
        let text = "James is happy.\nJames either is happy or sad.";
        assert_eq!(check(text, "James is happy."), Truth::True);
        assert_eq!(check(text, "James is kind or a manager."), Truth::Uncertain);
    }

    #[test]
    fn temporal_linking_possessive_invariant_and_by_object_relations() {
        let text = "When a person is kind, that person gains knowledge.\nIf a person gains knowledge, they become smarter.";
        assert_eq!(
            check(text, "If a person is kind, then they become smarter."),
            Truth::True
        );
        let text = "If something is a deadly disease, then its survival rate is low.\nAll severe cancers are deadly diseases.";
        assert_eq!(
            check(
                text,
                "If something is a severe cancer, then its survival rate is low."
            ),
            Truth::True
        );
        let text = "All quokka are mammals.\nAll mammals are animals.";
        assert_eq!(check(text, "All quokka are animals."), Truth::True);
        let text = "Harry read the book \u{201c}Walden\u{201d} by Henry Thoreau.";
        assert_eq!(
            check(
                text,
                "Harry read the book \u{201c}Walden\u{201d} by Henry Thoreau."
            ),
            Truth::True
        );
    }

    #[test]
    fn donkey_pronouns_dative_relations_appositives_and_repeated_subjects() {
        let text = "If a film is popular, Ada will watch it.\n\"Solaris\" is a popular film.";
        assert_eq!(check(text, "Ada watches \"Solaris\"."), Truth::True);
        let text = "If and only if Ada watches a film, she reviews it.\n\"Solaris\" is a film.\nAda watches \"Solaris\".\nAda does not review \"Stalker\".\n\"Stalker\" is a film.";
        assert_eq!(check(text, "Ada reviews \"Solaris\"."), Truth::True);
        assert_eq!(check(text, "Ada watches \"Stalker\"."), Truth::False);
        let text =
            "If a film is popular, Ada will share it to Bob.\n\"Solaris\" is a popular film.";
        assert_eq!(
            check(text, "Ada will share \"Solaris\" to Bob."),
            Truth::True
        );
        let text =
            "If a cat is happy, then the cat is gentle.\nMittens is a cat.\nMittens is happy.";
        assert_eq!(check(text, "Mittens is gentle."), Truth::True);
        let text = "Dana created a podcast called Signals.";
        assert_eq!(check(text, "Signals is a podcast."), Truth::True);
        let text = "Yale University moved to New Haven in 1716.";
        assert_eq!(
            check(text, "Yale University moved to New Haven."),
            Truth::True
        );
    }

    #[test]
    fn relational_objects_prepositional_relations_and_named_lists() {
        let text =
            "Alpha has a feud with Beta.\nBeta is a stable.\nBeta includes Gamma, and Delta.";
        assert_eq!(
            check(
                text,
                "Alpha doesn't have a feud with a stable that includes Delta."
            ),
            Truth::False
        );
        let text =
            "Ada is a player who was loaned out to North.\nNorth is a club along with South.";
        assert_eq!(check(text, "South is a club."), Truth::True);
        assert_eq!(
            check(text, "Ada was not loaned out to a club."),
            Truth::False
        );
        let text = "A studio created the film the Blue Horizon.\nIf a film sells a million copies, then it will be selected into the Hall of Fame.\nThe Blue Horizon sold a million copies.";
        assert_eq!(
            check(text, "The Blue Horizon is in the Hall of Fame."),
            Truth::True
        );
        let text = "A list of favorite colors: Red, and Blue.";
        assert_eq!(check(text, "Blue is a favorite color."), Truth::True);
        let text = "Ada flies to Rome.\nThe departure and arrival can not be the same airport.";
        assert_eq!(check(text, "Ada flies from Rome."), Truth::False);
        let text = "The parasite can occur in certain animals, including birds.";
        assert_eq!(check(text, "There is an animal."), Truth::True);
        let text = "All of Press House's published books are in English.\nNeapolitan is a book published by Press House.";
        assert_eq!(check(text, "Neapolitan is an English book."), Truth::True);
    }

    #[test]
    fn role_frames_and_containment_frames_compose() {
        let text = "Montana includes the cities of Butte, Helena, and Missoula.";
        assert_eq!(
            check(text, "Montana is home to the city of Missoula."),
            Truth::True
        );
        let text = "The winner of the 1992 Classic was Steinhauer.";
        assert_eq!(
            check(text, "Steinhauer was not the winner of the 1992 Classic."),
            Truth::False
        );
        let text = "Andrew was the script editor for Badults.";
        assert_eq!(
            check(text, "The script editor for Badults was Andrew."),
            Truth::True
        );
        let outcome = evaluate_document(
            "Billings is a city in Montana.\nMontana includes the cities of Butte, Helena, and Missoula.",
            "Montana is home to the city of Missoula.",
        )
        .expect("containment provenance");
        assert!(outcome.frames.iter().any(|frame| {
            frame.rules.contains(RuleId::ContainmentFrame.code())
                && frame.arity == 2
                && frame.roles.contains(&SemanticRole::Theme)
        }));
        let text = "There was one tie on the board and one person was from Belgium.";
        assert_eq!(check(text, "There is one tie on the board."), Truth::True);
        let text = "Badults is a British Sitcom series, starring members of Pappy's.\nThe Working title \"The Secret Dude Society\" was used for Badults.\nAndrew Collins was the script editor for Badults.";
        let conclusion = "Andrew Collins was the script editor for a series with the working title \"The Secret Dude Society\".";
        assert_eq!(check(text, conclusion), Truth::True);
        let outcome = evaluate_document(text, conclusion).expect("named role provenance");
        assert!(
            outcome
                .frames
                .iter()
                .any(|frame| frame.rules.contains(RuleId::NamedRoleFrame.code()))
        );
        assert!(
            outcome
                .active_rules
                .contains(&RuleId::NamedRoleFrame.code().to_string())
        );
        assert!(
            outcome
                .active_rules
                .contains(&RuleId::RoleFrame.code().to_string())
        );
        assert!(
            outcome
                .active_rules
                .contains(&RuleId::AttestedNominalPrefix.code().to_string())
        );
        assert!(crate::local_frame::FRAME_CONSTRUCTORS.iter().any(|spec| {
            spec.stage == ConstructorStage::Sentence
                && spec.kind == FrameConstructorKind::NamedRoleSubject
        }));
        assert!(crate::local_frame::FRAME_CONSTRUCTORS.iter().any(|spec| {
            spec.stage == ConstructorStage::Predicate
                && spec.kind == FrameConstructorKind::Containment
        }));
        let simple = evaluate_document("Alice is happy.", "Alice is happy.").expect("simple");
        assert!(
            !simple
                .active_rules
                .contains(&RuleId::NamedRoleFrame.code().to_string())
        );
    }

    #[test]
    fn readings_and_atoms_carry_frame_rule_and_span_provenance() {
        let outcome = evaluate_document(
            "Every guide is a mentor.\nAll mentors guide Bob.\nAlice is a mentor.",
            "Alice guides Bob.",
        )
        .expect("provenance");
        assert_eq!(outcome.truth, Truth::True);
        assert!(outcome.reading_provenance.len() >= 4);
        assert!(outcome.frames.iter().any(|frame| {
            frame.roles.contains(&SemanticRole::Class)
                && frame.rules.contains(RuleId::ClassPhrase.code())
        }));
        for trace in &outcome.reading_provenance {
            assert!(!trace.rules.is_empty(), "{trace:?}");
            assert!(!trace.frames.is_empty(), "{trace:?}");
            assert!(!trace.atoms.is_empty(), "{trace:?}");
            assert!(trace.line.is_some() || trace.span == "query", "{trace:?}");
            for atom in &trace.atoms {
                let frame = outcome
                    .frames
                    .iter()
                    .find(|frame| &frame.key == atom)
                    .unwrap_or_else(|| panic!("missing frame provenance for {atom}"));
                assert!(!frame.rules.is_empty(), "{frame:?}");
                assert!(!frame.spans.is_empty(), "{frame:?}");
                assert!(frame.arity >= 1, "{frame:?}");
                assert!(
                    frame.spans.contains(&trace.span),
                    "frame {frame:?} lacks span {} in {trace:?}",
                    trace.span
                );
            }
        }
        let guarded = evaluate_document(
            "All students who regularly drink coffee are dependent on caffeine.\nRina is a student.\nRina regularly drinks coffee.",
            "Rina is dependent on caffeine.",
        )
        .expect("guard provenance");
        assert_eq!(guarded.truth, Truth::True);
        let guarded_trace = guarded
            .reading_provenance
            .iter()
            .find(|trace| {
                !trace.guards.is_empty() && trace.rules.contains(RuleId::SubjectGuard.code())
            })
            .expect("guard trace");
        for guard in &guarded_trace.guards {
            assert!(
                guarded.frames.iter().any(|frame| &frame.key == guard),
                "missing guard frame {guard}"
            );
        }
        let passive = evaluate_document("Alice leads Bob.", "Bob is led by Alice.")
            .expect("passive provenance");
        assert!(passive.frames.iter().any(|frame| {
            frame.directions.contains(&RelationDirection::Passive) && frame.arity == 2
        }));
        let ambiguous = evaluate_document(
            "A duster is a household appliance that does not suck.",
            "If something is a household appliance, it sucks.",
        )
        .expect("ambiguous provenance");
        assert!(ambiguous.reading_provenance.iter().any(|trace| {
            trace
                .ambiguity
                .as_deref()
                .is_some_and(|value| value.contains("generic_vs_existential"))
        }));
        assert!(
            crate::local_frame::RAW_FRAME_RULES
                .iter()
                .any(|rule| rule.kind == RawFrameKind::NamedList)
        );
        assert!(
            crate::local_frame::RAW_FRAME_RULES
                .iter()
                .any(|rule| rule.kind == RawFrameKind::PossessivePartitive)
        );
        assert!(!crate::local_frame::PHRASE_REWRITES.is_empty());
        assert!(!crate::local_frame::COMPANION_RULES.is_empty());
        assert!(!crate::local_frame::DISJOINTNESS_RULES.is_empty());
    }

    #[test]
    fn uncertain_readings_name_missing_links() {
        let outcome = evaluate_document("Alice is happy.", "Bob is kind.").expect("open query");
        assert_eq!(outcome.truth, Truth::Uncertain);
        assert!(!outcome.missing_links.is_empty(), "{outcome:?}");
        assert!(outcome.missing_links.iter().any(|link| {
            link.kind == MissingLinkKind::QueryOnlyFrame && link.detail.contains("kind")
        }));
        let outcome = evaluate_document(
            "All rabbits are cute.\nSome turtles exist.\nRock is still.",
            "Rock is a turtle.",
        )
        .expect("open query");
        assert_eq!(outcome.truth, Truth::Uncertain);
        assert!(
            outcome
                .missing_links
                .iter()
                .any(|link| link.kind == MissingLinkKind::ModelDifference),
            "{outcome:?}"
        );
        let outcome = evaluate_document("Alice is happy.", "Alice is happy.").expect("entailed");
        assert_eq!(outcome.truth, Truth::True);
        assert!(outcome.missing_links.is_empty());
    }

    #[test]
    fn light_heads_and_coordinated_conditionals_compose() {
        let text = "The bear is furry.\nFurry people are nice.\nAll nice people are big.";
        assert_eq!(check(text, "The bear is big."), Truth::True);
        let text = "Rina is nice.\nRina is kind.\nAll nice, kind people are gentle.";
        assert_eq!(check(text, "Rina is gentle."), Truth::True);
        let text =
            "The tiger chases the bear.\nIf someone chases the bear then the bear chases the cat.";
        assert_eq!(check(text, "The bear chases the cat."), Truth::True);
        let text = "The fox eats the hen.\nThe fox does not eat the duck.\nIf something eats the hen and it does not eat the duck then it needs the farmer.";
        assert_eq!(check(text, "The fox needs the farmer."), Truth::True);
    }

    #[test]
    fn frame_constructors_are_causally_active() {
        let cases = [
            (
                FrameConstructorKind::NamedRoleSubject,
                "Badults is a British Sitcom series, starring members of Pappy's.\nThe Working title \"The Secret Dude Society\" was used for Badults.\nAndrew Collins was the script editor for Badults.",
                "Andrew Collins was the script editor for a series with the working title \"The Secret Dude Society\".",
                RuleId::NamedRoleFrame,
            ),
            (
                FrameConstructorKind::SubjectRole,
                "The winner of the 1992 Classic was Steinhauer.",
                "Steinhauer was not the winner of the 1992 Classic.",
                RuleId::RoleFrame,
            ),
            (
                FrameConstructorKind::Containment,
                "Montana includes the cities of Butte, Helena, and Missoula.",
                "Montana is home to the city of Missoula.",
                RuleId::ContainmentFrame,
            ),
            (
                FrameConstructorKind::RolePredicate,
                "Andrew was the script editor for Badults.",
                "The script editor for Badults was Andrew.",
                RuleId::RoleFrame,
            ),
        ];
        for (kind, text, query, rule) in cases {
            let enabled = evaluate_document(text, query).expect("enabled evaluation");
            assert!(!enabled.reading_digest.is_empty());
            assert!(enabled.active_rules.contains(&rule.code().to_string()));
            assert!(enabled.replay_witness());
            let receipt = enabled.law_receipt(rule.code());
            assert!(
                receipt.causal && receipt.is_valid(),
                "{kind:?}: {receipt:?}"
            );
            assert!(
                enabled.field.cells().any(|(_, cell)| {
                    cell.path.first().map(String::as_str) == Some("enfoldment")
                        && cell.path.get(1).map(String::as_str) == Some(rule.code())
                }),
                "{kind:?} missing admitted enfoldment cell"
            );
            let disabled = evaluate_document_with_disabled(text, query, &BTreeSet::from([kind]));
            let changed = match disabled {
                Ok(outcome) => outcome.reading_digest != enabled.reading_digest,
                Err(_) => true,
            };
            assert!(changed, "{kind:?} did not change the reading digest");
        }
    }

    #[test]
    fn closed_world_hypothesis_is_explicit_and_labelled() {
        let text = "The cat is furry.\nIf someone is furry and not round then they are red.";
        let open = evaluate_document(text, "The cat is red.").expect("open world");
        assert_eq!(open.truth, Truth::Uncertain);
        assert!(open.hypothetical_assumptions.is_empty());
        let hypothetical =
            evaluate_closed_world_hypothesis(text, "The cat is red.").expect("hypothetical");
        assert_eq!(hypothetical.truth, Truth::True);
        assert!(!hypothetical.hypothetical_assumptions.is_empty());
        assert!(
            hypothetical
                .hypothetical_assumptions
                .iter()
                .any(|assumption| assumption.contains("round(cat)"))
        );
        assert_ne!(open.reading_digest, hypothetical.reading_digest);
    }

    #[test]
    fn outcome_claims_lower_to_canonical_specs() {
        let text =
            "Provenance is part of the answer.\nThe cat eats the fish.\nThe cat is not hungry.";
        let outcome = evaluate_document(text, "The cat eats the fish.").expect("outcome");
        let specs = outcome.claim_specs("doc.md");
        assert_eq!(specs.len(), 3, "{specs:?}");
        let provenance = specs
            .iter()
            .find(|spec| spec.claim.contains("provenance"))
            .expect("provenance spec");
        assert_eq!(
            provenance.key(),
            "predicate|provenance|is|part_of_answer|||"
        );
        let eats = specs
            .iter()
            .find(|spec| spec.claim.contains("eats"))
            .expect("relation spec");
        assert_eq!(eats.key(), "relation|cat|eats|fish|||");
        let hungry = specs
            .iter()
            .find(|spec| spec.claim.contains("hungry"))
            .expect("negative spec");
        assert_eq!(hungry.key(), "negated_predicate|cat|is|hungry|||");
        for spec in &specs {
            assert_eq!(spec.effects.last().expect("effect").span.source, "doc.md");
            assert!(spec.effects.last().expect("effect").span.line >= 1);
        }
    }

    #[test]
    fn outcome_argument_specs_project_whole_formulas() {
        let universal = evaluate_document("Every cat is an animal.", "Every cat is an animal.")
            .expect("universal");
        let specs = universal.argument_specs("doc.md");
        let form = specs
            .iter()
            .find(|spec| {
                spec.effects
                    .first()
                    .is_some_and(|effect| effect.kind == "forall")
            })
            .expect("forall form");
        let kinds: Vec<&str> = form.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec!["forall", "implication", "predicate", "predicate"]
        );
        assert_eq!(form.effects[0].binders, "x");
        assert_eq!(form.effects[0].form, "quantifier");
        assert_eq!(form.effects[2].subject, "x");
        assert_eq!(form.effects[2].object, "cat");
        assert_eq!(form.effects[3].object, "animal");
        assert!(
            form.effects
                .iter()
                .all(|effect| effect.span.source == "doc.md" && effect.span.line >= 1)
        );

        let conditional = evaluate_document(
            "If it rains then the ground is wet.",
            "If it rains then the ground is wet.",
        )
        .expect("conditional");
        let specs = conditional.argument_specs("doc.md");
        let form = specs
            .iter()
            .find(|spec| {
                spec.effects
                    .first()
                    .is_some_and(|effect| effect.kind == "implication")
            })
            .expect("implication form");
        assert!(form.effects.iter().any(|effect| effect.kind == "predicate"
            && effect.subject == "it"
            && effect.object == "rains"));
        assert!(form.effects.iter().any(|effect| effect.kind == "predicate"
            && effect.subject == "ground"
            && effect.object == "wet"));

        let ambiguous = evaluate_document(
            "Either the cat is small or the cat is large.\nThe cat is small.",
            "The cat is small.",
        )
        .expect("ambiguous argument agrees on the stated premise");
        let keys: BTreeSet<String> = ambiguous
            .argument_specs("doc.md")
            .iter()
            .map(Spec::key)
            .collect();
        assert!(keys.len() >= 2, "readings must stay distinct: {keys:?}");
        assert!(
            keys.iter()
                .any(|key| key.starts_with("disjunction|") || key.contains("disjunction|"))
        );

        let existential = evaluate_document("There is a cat.", "There is a cat.").expect("exists");
        let specs = existential.argument_specs("doc.md");
        let form = specs
            .iter()
            .find(|spec| {
                spec.effects
                    .first()
                    .is_some_and(|effect| effect.kind == "exists")
            })
            .expect("exists form");
        assert_eq!(form.effects[0].binders, "x");
        assert_eq!(form.effects[1].kind, "predicate");
        assert_eq!(form.effects[1].object, "cat");

        let guarded = evaluate_document(
            "All students who regularly drink coffee are dependent on caffeine.",
            "All students who regularly drink coffee are dependent on caffeine.",
        )
        .expect("guarded universal");
        let specs = guarded.argument_specs("doc.md");
        let form = specs
            .iter()
            .find(|spec| {
                spec.effects
                    .first()
                    .is_some_and(|effect| effect.kind == "forall")
            })
            .expect("guarded forall");
        assert!(
            form.effects
                .iter()
                .any(|effect| effect.kind == "conjunction")
        );
        assert!(
            form.effects
                .iter()
                .any(|effect| effect.kind == "relation" && effect.relation == "regularly_drink")
        );
        assert!(
            form.effects.iter().any(
                |effect| effect.kind == "predicate" && effect.object == "dependent_on_caffeine"
            )
        );
    }

    #[test]
    fn relative_guard_is_an_admitted_field_law_and_masks_causally() {
        let outcome = evaluate_document(
            "Some animals to be bred-back resemble animals that are extinct.\nAurochs are extinct.",
            "Aurochs are extinct.",
        )
        .expect("relative guard argument");
        assert_eq!(outcome.truth, Truth::True);
        let law = RuleId::RelativeObjectClass.code();
        assert!(
            outcome.active_rules.contains(&law.to_string()),
            "{:?}",
            outcome.active_rules
        );
        assert!(
            outcome.field.cells().any(|(_, cell)| {
                cell.path.first().map(String::as_str) == Some("enfoldment")
                    && cell.path.get(1).map(String::as_str) == Some(law)
            }),
            "missing admitted relative enfoldment cell"
        );
        assert!(
            outcome
                .argument_forms
                .iter()
                .flat_map(|form| &form.cells)
                .any(|cell| { cell.label == "extinct" && cell.support.laws.contains(law) })
        );
        assert!(outcome.replay_witness());
        let used = outcome.law_receipt(law);
        assert!(used.causal && used.is_valid(), "{used:?}");
        let unused = outcome.law_receipt(RuleId::DonkeyConditional.code());
        assert!(!unused.causal && unused.is_valid(), "{unused:?}");
        assert!(outcome.argument_specs("doc.md").iter().any(|spec| {
            spec.effects
                .iter()
                .any(|effect| effect.kind == "predicate" && effect.object == "extinct")
        }));
    }

    #[test]
    fn truth_wrappers_are_table_driven_and_admitted_laws() {
        assert!(!crate::local_frame::SENTENCE_WRAPPERS.is_empty());
        let outcome = evaluate_document("Alice is happy.", "It is not true that Alice is happy.")
            .expect("truth wrapper");
        assert_eq!(outcome.truth, Truth::False);
        let law = RuleId::TruthWrapper.code();
        assert!(
            outcome.active_rules.contains(&law.to_string()),
            "{:?}",
            outcome.active_rules
        );
        let receipt = outcome.law_receipt(law);
        assert!(receipt.causal && receipt.is_valid(), "{receipt:?}");
        let unused = outcome.law_receipt(RuleId::NamedListAssertion.code());
        assert!(!unused.causal && unused.is_valid(), "{unused:?}");
    }

    #[test]
    fn tableau_decisions_emit_replayable_literal_branch_and_conflict_steps() {
        let outcome = evaluate_document(
            "All cats are animals.\nMittens is a cat.",
            "Mittens is an animal.",
        )
        .expect("universal");
        assert_eq!(outcome.truth, Truth::True);
        assert!(outcome.replay_witness());
        let rules: BTreeSet<String> = outcome
            .proof_witness
            .steps
            .iter()
            .map(|step| step.rule.clone())
            .collect();
        for expected in [
            "tableau:literal",
            "tableau:conflict",
            "tableau:clause",
            "tableau:premises",
            "tableau:query-negated",
            "tableau:decision",
        ] {
            assert!(rules.contains(expected), "missing {expected} in {rules:?}");
        }
        let branch =
            evaluate_document("It rains.", "If it rains then it rains.").expect("tautology");
        assert_eq!(branch.truth, Truth::True);
        assert!(
            branch
                .proof_witness
                .steps
                .iter()
                .any(|step| step.rule == "tableau:branch"),
            "missing branch step"
        );
        assert!(branch.replay_witness());
        let mut tampered = outcome.clone();
        let key = tampered
            .field
            .cells()
            .find(|(_, cell)| cell.path.get(1).map(String::as_str) == Some("tableau"))
            .map(|(key, _)| key.clone())
            .expect("tableau trace cell");
        assert!(tampered.field.retract(&key, "tampered trace"));
        assert!(!tampered.replay_witness());
    }

    #[test]
    fn learned_rewrite_is_admitted_only_when_causal_and_retracts_on_falsification() {
        let text = "Bob is fond of Alice.";
        let query = "Bob likes Alice.";
        let base =
            evaluate_document_with_field(text, query, &Field::new()).expect("base evaluation");
        assert_eq!(base.truth, Truth::Uncertain);
        let rule = LearnedRewrite::new(
            "learned:rewrite:fond_of",
            &["is", "fond", "of"],
            "likes",
            "is fond of -> likes",
            CellSpan::new("p1", 1),
            "falsified when fond means affectionate rather than liking",
        );
        let mut laws = Field::new();
        let admission = laws.propose_law(rule.cell(), |field| {
            match evaluate_document_with_field(text, query, field) {
                Ok(outcome) => format!(
                    "{}:{}:{}",
                    outcome.truth.label(),
                    outcome.reading_digest,
                    outcome.field_digest()
                ),
                Err(error) => format!("err:{}:{}", error.kind.code(), error.reason),
            }
        });
        assert!(
            admission.admitted && admission.receipt.causal,
            "{admission:?}"
        );
        let learned = evaluate_document_with_field(text, query, &laws).expect("learned");
        assert_eq!(learned.truth, Truth::True);
        assert!(
            learned
                .active_rules
                .contains(&"learned:rewrite:fond_of".to_string())
        );
        assert!(learned.law_receipt("learned:rewrite:fond_of").causal);
        assert!(learned.replay_witness());
        let unused = LearnedRewrite::new(
            "learned:rewrite:made_of",
            &["is", "made", "of"],
            "likes",
            "is made of -> likes",
            CellSpan::new("p1", 1),
            "unused proposal",
        );
        let before = laws.digest();
        let advisory =
            laws.propose_law(unused.cell(), |field| {
                match evaluate_document_with_field(text, query, field) {
                    Ok(outcome) => format!("{}:{}", outcome.truth.label(), outcome.reading_digest),
                    Err(error) => format!("err:{}:{}", error.kind.code(), error.reason),
                }
            });
        assert!(
            !advisory.admitted && !advisory.receipt.causal,
            "{advisory:?}"
        );
        assert_eq!(laws.digest(), before);
        assert!(laws.retract_law("learned:rewrite:fond_of", "held-out falsification") >= 1);
        let after = evaluate_document_with_field(text, query, &laws).expect("after retract");
        assert_eq!(after.truth, Truth::Uncertain);
    }

    #[test]
    fn conditional_disjunction_or_if_not_then_composes() {
        let text =
            "John has a ticket or, if not, then John pays a fee.\nJohn does not have a ticket.";
        let outcome = evaluate_document(text, "John pays a fee.").expect("conditional disjunction");
        assert_eq!(outcome.truth, Truth::True);
        assert!(
            outcome
                .active_rules
                .contains(&RuleId::ConditionalDisjunction.code().to_string()),
            "{:?}",
            outcome.active_rules
        );
        assert!(outcome.replay_witness());
        let premise = "If John has a wedding that is well-attended, then John has a wedding in July or, if not, then John travels to Paris for their honeymoon.";
        let parsed = evaluate_document(
            premise,
            "John has a wedding in July or John travels to Paris for their honeymoon.",
        )
        .expect("premise parses");
        assert_eq!(parsed.truth, Truth::Uncertain);
    }

    #[test]
    fn argument_lexicon_selects_attested_top_level_either_boundary() {
        let mut parser = Parser::new();
        let text = "Either either acids corrode metal or oxygen deficiency causes subnormal or ill health or grasshoppers have shells.\nThose that suggest either acids corrode metal or oxygen deficiency causes subnormal or ill health are wrong.";
        parser.argument = ArgumentLexicon::from_document(text, "Grasshoppers have shells.")
            .without("Either either acids corrode metal or oxygen deficiency causes subnormal or ill health or grasshoppers have shells.");
        let rest: Vec<String> =
            "either acids corrode metal or oxygen deficiency causes subnormal or ill health or grasshoppers have shells"
                .split_whitespace()
                .map(str::to_string)
                .collect();
        let positions: Vec<usize> = rest
            .iter()
            .enumerate()
            .filter_map(|(index, token)| (token == "or").then_some(index))
            .collect();
        assert_eq!(positions.len(), 3);
        assert_eq!(
            parser.select_either_boundary(&rest, &positions),
            positions[2]
        );
        let bare = Parser::new();
        assert_eq!(bare.select_either_boundary(&rest, &positions), positions[0]);
    }

    #[test]
    fn formula_readings_are_field_cells_projected_to_specs() {
        let outcome = evaluate_document("Every cat is an animal.", "Every cat is an animal.")
            .expect("universal");
        assert!(!outcome.argument_forms.is_empty());
        for form in &outcome.argument_forms {
            assert!(!form.cells.is_empty());
            for cell in &form.cells {
                assert_eq!(cell.path.first().map(String::as_str), Some("effect"));
                let grid = cell.grid();
                assert!(grid.is_rooted() && grid.is_prefix_closed());
            }
        }
        let specs = outcome.argument_specs("doc.md");
        let forall = specs
            .iter()
            .find(|spec| {
                spec.effects
                    .first()
                    .is_some_and(|effect| effect.kind == "forall")
            })
            .expect("forall spec");
        assert!(
            forall.key().contains("predicate|x|is|cat"),
            "{}",
            forall.key()
        );
        assert!(
            forall.key().contains("predicate|x|is|animal"),
            "{}",
            forall.key()
        );
        assert!(
            forall
                .effects
                .iter()
                .all(|effect| effect.span.source == "doc.md")
        );
        let form = outcome
            .argument_forms
            .iter()
            .find(|form| form.claim.starts_with("every"))
            .expect("formula form");
        assert!(form.cells.iter().any(|cell| {
            cell.path.get(2).map(String::as_str) == Some("kind")
                && cell.label == "forall"
                && cell.polarity == Polarity::Positive
        }));
        assert!(
            form.cells.iter().all(|cell| cell
                .support
                .spans
                .iter()
                .all(|span| span.source.is_empty()))
        );
    }

    #[test]
    fn closed_world_hypotheses_stay_consistent_when_negative_rules_interact() {
        let text = "The rabbit likes the lion.\nIf something likes the lion then it is rough.\nIf something is rough then it eats the bear.\nIf something eats the bear and it does not eat the rabbit then the bear likes the lion.";
        let open = evaluate_document(text, "The bear likes the lion.").expect("open world");
        assert_eq!(open.truth, Truth::Uncertain);
        let closed = evaluate_closed_world_hypothesis(text, "The bear likes the lion.")
            .expect("consistent hypothesis");
        assert_eq!(closed.truth, Truth::True, "{closed:?}");
        assert!(
            !closed
                .hypothetical_assumptions
                .iter()
                .any(|assumption| assumption.contains("like(bear, lion)"))
        );
    }

    #[test]
    fn first_order_cue_does_not_capture_justlogic_meta_frames() {
        assert!(!looks_first_order(
            "The claim that some people are right has no merit.",
            "Those that suggest it are right."
        ));
        assert!(looks_first_order(
            "All squares have four sides.",
            "All squares are shapes."
        ));
        assert!(looks_first_order(
            "The teacher leads Alice.",
            "Alice is led by the teacher."
        ));
        assert!(looks_first_order(
            "If George likes music, he wants to compose.",
            "If George likes music, he will compose."
        ));
    }
}
