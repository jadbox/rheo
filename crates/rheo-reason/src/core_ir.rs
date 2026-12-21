//! The one algebraic contract IR: eight primitives that carry both a code body
//! and a prose law.
//!
//! The `Body` enum is a syntax catalogue: one variant per shape an adapter
//! happened to read. `CoreIR` is the operation algebra those shapes are
//! projections of. The two are related by a lowering, not a parallel list:
//! every `Body` lowers to a `CoreIR`, and the canonical key is computed on the
//! lowered term. A shape that needs a ninth primitive is a design error; a
//! shape that needs a new *operation name* is data.
//!
//! A leaf idiom (`scan`, `last_segment`, `quotient_remainder`, ...) is
//! `Body::Leaf`: one variant carrying a [`crate::synth_body::LeafOp`] and its
//! arguments, lowered to one `App(name, args)`. Its name and spelling are
//! table entries in the adapters; the engine has one arm.
//!
//! Eight primitives:
//!
//! 1. `Atom` — a literal, a bound variable, or a place (a collection).
//! 2. `App` — a named operation applied to arguments; the operation is data.
//! 3. `Let` — a binding in a scope.
//! 4. `Branch` — a guard, a then-term, and an otherwise-term.
//! 5. `Fold` — a catamorphism over a source; subsumes reduce, map, filter,
//!    quantify, first, and argmin.
//! 6. `Loop` — an unfold: a header, a body, and an optional completion.
//! 7. `Seq` — ordered effects.
//! 8. `Law` — a quantified claim or contract with a modality, interval, and
//!    span. The prose and the code signature are the same primitive.
//!
//! The span is provenance, not identity: `key()` ignores it.

use crate::block::{Cond, Expr, Stmt};
use crate::spec::{Span, Spec};
use crate::synth_body::{Body, Filter, LeafArg, Reduction, StateGuard, StateRelation, Transform};

/// A `CoreIR` node with optional provenance. The span is traceability, not
/// veracity: two terms with one shape have one key whatever their spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreIR {
    pub node: Node,
    pub span: Option<Span>,
}

/// The eight primitives. Every variant is orthogonal: no variant is a
/// spelling of another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Atom(Atom),
    App {
        op: String,
        args: Vec<CoreIR>,
    },
    Let {
        name: String,
        value: Box<CoreIR>,
        body: Box<CoreIR>,
    },
    Branch {
        guard: Box<CoreIR>,
        then: Box<CoreIR>,
        other: Box<CoreIR>,
    },
    Fold(Fold),
    Loop(Loop),
    Seq(Vec<CoreIR>),
    Law(Law),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Atom {
    /// A literal or a quoted expression: the source's own text.
    Lit(String),
    /// A bound name (a closure parameter, a loop pattern, a binder).
    Var(String),
    /// A place: a collection or a mutable location.
    Place(String),
}

/// The universal catamorphism. `source` is the collection together with any
/// map/filter pipeline; `step` is the combining operation's name; `params` are
/// the step's own policy (target, tie, key domain, binders); `guard` scopes
/// the step per element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    pub init: Option<Box<CoreIR>>,
    pub source: Box<CoreIR>,
    pub step: String,
    pub params: Vec<CoreIR>,
    pub guard: Option<Box<CoreIR>>,
}

/// An unfold, not a catamorphism: a loop whose header names the iteration and
/// whose completion is the arm that runs when it ended without a break.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loop {
    pub header: Box<CoreIR>,
    pub body: Box<CoreIR>,
    pub completion: Option<Box<CoreIR>>,
}

/// A quantified claim or contract. The code signature is `params -> ret` with
/// a modality; a prose norm is the same node with a `must`/`may` modality.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Law {
    pub quantifiers: Vec<String>,
    pub guard: Option<Box<CoreIR>>,
    pub body: Box<CoreIR>,
    pub modality: String,
    pub interval: Option<(usize, usize)>,
    pub span: Option<Span>,
}

/// A signed clause: a quantifier (all/some/none/the), a modality
/// (is/must/may/must-not/is-not), and a body. Decision: a noun phrase is not
/// a clause, so the caller skips it before this constructor.
pub fn signed_law(subject: &str, relation: &str, object: &str, span: Span) -> CoreIR {
    let quantifier = signed_quantifier(subject);
    let modality = signed_modality(relation);
    let body = CoreIR::lit(format!("{subject} {relation} {object}"));
    CoreIR {
        node: Node::Law(Law {
            quantifiers: vec![quantifier],
            guard: None,
            body: Box::new(body),
            modality,
            interval: Some((span.line, span.line)),
            span: Some(span),
        }),
        span: None,
    }
}

/// The bare subject of a signed claim: the leading article or quantifier is
/// the claim's *quantifier*, not part of the entity, so `All men` and `No men`
/// share the subject `men`. A trailing punctuation mark is not the entity.
pub fn signed_subject(subject: &str) -> String {
    let text = subject
        .trim()
        .trim_matches('`')
        .trim_end_matches(['.', ',', ';'])
        .to_ascii_lowercase();
    let mut words = text.split_whitespace();
    let first = words.next().unwrap_or("");
    if matches!(
        first,
        "a" | "an" | "the" | "all" | "every" | "each" | "some" | "no" | "none" | "any"
    ) {
        let tail = words.collect::<Vec<_>>().join(" ");
        // A bare quantifier is the whole subject (`Each is ...`): stripping it
        // would mint an empty entity, so the word stands as the subject.
        if tail.is_empty() { text } else { tail }
    } else {
        text
    }
}

/// The predicate of a signed claim: the value the clause states, lowercased.
pub fn signed_predicate(object: &str) -> String {
    object
        .trim()
        .trim_matches('`')
        .trim_end_matches(['.', ',', ';'])
        .to_ascii_lowercase()
}

pub fn signed_quantifier(subject: &str) -> String {
    let lower = subject.trim().to_ascii_lowercase();
    if lower.starts_with("all ") || lower.starts_with("every ") {
        "all".to_string()
    } else if lower.starts_with("some ") {
        "some".to_string()
    } else if lower.starts_with("no ") || lower.starts_with("none ") {
        "none".to_string()
    } else {
        "the".to_string()
    }
}

pub fn signed_modality(relation: &str) -> String {
    let lower = relation.trim().to_ascii_lowercase();
    if lower.contains("must not") {
        "must-not".to_string()
    } else if lower.contains("must") {
        "must".to_string()
    } else if lower.contains("may") {
        "may".to_string()
    } else if lower.contains("is not") || lower.contains("are not") {
        "is-not".to_string()
    } else {
        "is".to_string()
    }
}

pub fn signed_polarity(subject: &str, relation: &str) -> &'static str {
    let lower = subject.trim().to_ascii_lowercase();
    let relation = relation.trim().to_ascii_lowercase();
    if lower.starts_with("no ")
        || lower.starts_with("none ")
        || relation.contains("not")
        || relation.contains("never")
    {
        "negative"
    } else {
        "positive"
    }
}

impl CoreIR {
    pub fn atom(atom: Atom) -> Self {
        Self {
            node: Node::Atom(atom),
            span: None,
        }
    }

    pub fn lit(text: impl Into<String>) -> Self {
        Self::atom(Atom::Lit(text.into()))
    }

    pub fn var(name: impl Into<String>) -> Self {
        Self::atom(Atom::Var(name.into()))
    }

    pub fn place(name: impl Into<String>) -> Self {
        Self::atom(Atom::Place(name.into()))
    }

    pub fn app(op: impl Into<String>, args: Vec<CoreIR>) -> Self {
        Self {
            node: Node::App {
                op: op.into(),
                args,
            },
            span: None,
        }
    }

    pub fn flag(value: bool) -> Self {
        Self::lit(if value { "true" } else { "false" })
    }

    pub fn seq(items: Vec<CoreIR>) -> Self {
        Self {
            node: Node::Seq(items),
            span: None,
        }
    }

    /// The one branch constructor: a guard, its term, and the otherwise term.
    pub fn branch(guard: CoreIR, then: CoreIR, other: CoreIR) -> Self {
        Self {
            node: Node::Branch {
                guard: Box::new(guard),
                then: Box::new(then),
                other: Box::new(other),
            },
            span: None,
        }
    }

    pub fn with_span(mut self, span: Option<Span>) -> Self {
        self.span = span;
        self
    }

    /// The canonical identity: the node's shape, with no span and no source
    /// layout. Deterministic and order-independent for a given tree.
    pub fn key(&self) -> String {
        let mut out = String::new();
        self.write_key(&mut out);
        out
    }

    fn write_key(&self, out: &mut String) {
        match &self.node {
            Node::Atom(atom) => match atom {
                Atom::Lit(text) => {
                    out.push_str("lit:");
                    out.push_str(&format!("{text:?}"));
                }
                Atom::Var(name) => {
                    // A source variable is `?_0`; a generalization's
                    // metavariable already carries its `?` (`?0`).
                    if !name.starts_with('?') {
                        out.push('?');
                    }
                    out.push_str(&format!("{name:?}"));
                }
                Atom::Place(name) => {
                    out.push('$');
                    out.push_str(&format!("{name:?}"));
                }
            },
            Node::App { op, args } => {
                out.push_str(&format!("{op:?}"));
                out.push('(');
                for (index, arg) in args.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    arg.write_key(out);
                }
                out.push(')');
            }
            Node::Let { name, value, body } => {
                out.push_str("let(?");
                out.push_str(&format!("{name:?}"));
                out.push(',');
                value.write_key(out);
                out.push(',');
                body.write_key(out);
                out.push(')');
            }
            Node::Branch { guard, then, other } => {
                out.push_str("branch(");
                guard.write_key(out);
                out.push(',');
                then.write_key(out);
                out.push(',');
                other.write_key(out);
                out.push(')');
            }
            Node::Fold(fold) => {
                out.push_str("fold(");
                match &fold.init {
                    Some(init) => init.write_key(out),
                    None => out.push('-'),
                }
                out.push(',');
                fold.source.write_key(out);
                out.push(',');
                out.push_str(&format!("{:?}", fold.step));
                for param in &fold.params {
                    out.push(',');
                    param.write_key(out);
                }
                if let Some(guard) = &fold.guard {
                    out.push(',');
                    guard.write_key(out);
                }
                out.push(')');
            }
            Node::Loop(loop_) => {
                out.push_str("loop(");
                loop_.header.write_key(out);
                out.push(',');
                loop_.body.write_key(out);
                if let Some(completion) = &loop_.completion {
                    out.push(',');
                    completion.write_key(out);
                }
                out.push(')');
            }
            Node::Seq(items) => {
                out.push_str("seq(");
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push(';');
                    }
                    item.write_key(out);
                }
                out.push(')');
            }
            Node::Law(law) => {
                out.push_str("law(");
                for (index, quantifier) in law.quantifiers.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    out.push_str(&format!("{quantifier:?}"));
                }
                out.push(';');
                match &law.guard {
                    Some(guard) => guard.write_key(out),
                    None => out.push('-'),
                }
                out.push(';');
                law.body.write_key(out);
                out.push(';');
                out.push_str(&law.modality);
                out.push(';');
                match law.interval {
                    Some((start, end)) => out.push_str(&format!("{start}-{end}")),
                    None => out.push('-'),
                }
                out.push(')');
            }
        }
    }
}

/// The laws a `Spec` states: one `Law` per guard/return pair, and one per
/// predicate. This is the shared projection for a prose claim and a code
/// body: the guard is `state_guards`' condition key, the body is the returned
/// value (or the predicate). A claim matches a body only when every law it
/// states is a law the body states.
pub fn laws_from_spec(spec: &Spec) -> Vec<CoreIR> {
    let mut laws = Vec::new();
    let mut pending_guard: Option<String> = None;
    for effect in &spec.effects {
        match effect.kind {
            "retif" | "if_value" => {
                laws.push(law_node(
                    Some(effect.subject.clone()),
                    value_key(&effect.object),
                    &effect.span,
                ));
            }
            // A dispatch arm (`arm` subject=condition, object=value) states
            // the same guard->value law as a retif; `otherwise` is its
            // unguarded complement.
            "arm" => {
                laws.push(law_node(
                    Some(effect.subject.clone()),
                    value_key(&effect.object),
                    &effect.span,
                ));
            }
            "otherwise" => {
                laws.push(law_node(None, value_key(&effect.object), &effect.span));
            }
            "guard" => {
                pending_guard = Some(match effect.relation.as_str() {
                    "when" => effect.subject.clone(),
                    _ => format!("{} {} {}", effect.subject, effect.relation, effect.object),
                });
            }
            "return" => {
                laws.push(law_node(
                    pending_guard.take(),
                    value_key(&effect.relation),
                    &effect.span,
                ));
            }
            "predicate" => {
                let mut law = signed_law(
                    &effect.subject,
                    &value_key(&effect.relation),
                    &effect.object,
                    effect.span.clone(),
                );
                // A When/If clause scopes the claim: the guard is part of the
                // Law, so two claims under different conditions are not the
                // same assertion.
                if let Some(condition) = pending_guard.take()
                    && let Node::Law(inner) = &mut law.node
                {
                    inner.guard = Some(Box::new(CoreIR::lit(condition)));
                }
                laws.push(law);
            }
            _ => {}
        }
    }
    laws
}

/// Why a claim/body comparison could not decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaimUnknown {
    /// The doc side states no law at all.
    NoDocLaws,
    /// Guarded vs unguarded shapes: projection asymmetry, not drift.
    IncomparableShapes,
    /// Doc laws the body does not state, with no shared guard to state a
    /// difference in.
    NotStated(String),
}

/// The one claim-vs-body comparison law, shared by every judge surface
/// (doc-drift, condense claim contracts): a claim is supported only when
/// every law it states is a law the body states — guard and value, not the
/// guard alone. A shared guard with a different value is a violation with
/// its derivation; incomparable shapes and unstated laws are named
/// unknowns, never guesses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaimComparison {
    Supported,
    Violated(String),
    Unknown(ClaimUnknown),
}

fn law_parts(law: &CoreIR) -> Option<(String, String, String, String)> {
    match &law.node {
        Node::Law(inner) => {
            let guard_raw = inner
                .guard
                .as_ref()
                .map(|guard| match &guard.node {
                    Node::Atom(Atom::Lit(text)) => text.clone(),
                    _ => guard.key(),
                })
                .unwrap_or_default();
            let guard_key = crate::spec::condition_key(&guard_raw);
            let body_key = inner.body.key();
            let full = format!(
                "{guard_key}|{body_key}|{}|{}|{:?}",
                inner.modality,
                inner.quantifiers.join(","),
                inner.interval
            );
            Some((guard_key, full, body_key, guard_raw))
        }
        _ => None,
    }
}

pub fn compare_laws(
    doc: &[CoreIR],
    body: &[CoreIR],
    is_verb: &dyn Fn(&str) -> bool,
) -> ClaimComparison {
    let doc_rows: Vec<(String, String, String, String)> =
        doc.iter().filter_map(law_parts).collect();
    if doc_rows.is_empty() {
        return ClaimComparison::Unknown(ClaimUnknown::NoDocLaws);
    }
    let body_rows: Vec<(String, String, String, String)> =
        body.iter().filter_map(law_parts).collect();
    let doc_guarded = doc_rows.iter().any(|(guard, _, _, _)| !guard.is_empty());
    let body_guarded = body_rows.iter().any(|(guard, _, _, _)| !guard.is_empty());
    if doc_guarded != body_guarded {
        return ClaimComparison::Unknown(ClaimUnknown::IncomparableShapes);
    }
    let body_keys: std::collections::BTreeSet<&str> = body_rows
        .iter()
        .map(|(_, key, _, _)| key.as_str())
        .collect();
    // Quad fallback: a doc law whose full identity differs only in guard
    // spelling still matches when the raw guards decompose to the same
    // quad and the bodies agree.
    let quad_matched = |doc_raw: &str, doc_body: &str| -> bool {
        let Some(dq) = crate::spec::condition_quad(doc_raw, is_verb) else {
            return false;
        };
        body_rows.iter().any(|(_, _, body_body, body_raw)| {
            body_body == doc_body
                && crate::spec::condition_quad(body_raw, is_verb).is_some_and(|bq| bq == dq)
        })
    };
    // Disjunctive composition: a doc guard that is a disjunction
    // (`A or B` / `A || B`) is stated by the body when every disjunct
    // matches a body guard (by key or quad) under the same body value —
    // the doc form of two early returns with one value. A disjunct with
    // no matching body guard leaves the law unstated, never guessed.
    let composite_matched = |doc_raw: &str, doc_body: &str| -> bool {
        let parts: Vec<&str> = doc_raw
            .split("||")
            .flat_map(|part| part.split(" or "))
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        if parts.len() < 2 {
            return false;
        }
        parts.iter().all(|part| {
            let key = crate::spec::condition_key(part);
            let quad = crate::spec::condition_quad(part, is_verb);
            body_rows
                .iter()
                .any(|(body_guard, _, body_body, body_raw)| {
                    body_body == doc_body
                        && (*body_guard == key
                            || quad.as_ref().is_some_and(|dq| {
                                crate::spec::condition_quad(body_raw, is_verb)
                                    .is_some_and(|bq| bq == *dq)
                            }))
                })
        })
    };
    let missing: Vec<&(String, String, String, String)> = doc_rows
        .iter()
        .filter(|(_, key, doc_body, doc_raw)| {
            !body_keys.contains(key.as_str())
                && !quad_matched(doc_raw, doc_body)
                && !composite_matched(doc_raw, doc_body)
        })
        .collect();
    if missing.is_empty() {
        return ClaimComparison::Supported;
    }
    for (guard, _key, doc_body, _raw) in &missing {
        if let Some((_, _, body_body, _)) = body_rows
            .iter()
            .find(|(body_guard, _, _, _)| body_guard == guard && !guard.is_empty())
        {
            return ClaimComparison::Violated(format!(
                "doc {guard} -> {doc_body}; body {guard} -> {body_body}"
            ));
        }
    }
    ClaimComparison::Unknown(ClaimUnknown::NotStated(format!(
        "doc laws not stated by the body: {}",
        missing
            .iter()
            .map(|(_, key, _, _)| key.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

fn law_node(guard: Option<String>, body: String, span: &Span) -> CoreIR {
    CoreIR {
        node: Node::Law(Law {
            quantifiers: Vec::new(),
            guard: guard.map(|condition| Box::new(CoreIR::lit(condition))),
            body: Box::new(CoreIR::lit(body)),
            modality: "must".to_string(),
            interval: None,
            span: Some(span.clone()),
        }),
        span: None,
    }
}

fn value_key(text: &str) -> String {
    text.trim().trim_matches('`').trim().to_string()
}

/// The canonical `CoreIR` of a spelling-cleared `Body`. The caller clears the
/// spelling first; this function is a total lowering, not a normalisation.
pub fn lower_body(body: &Body) -> CoreIR {
    match body {
        Body::FoldBy(fold) => CoreIR {
            node: Node::Fold(Fold {
                init: Some(Box::new(CoreIR::lit(fold.identity.clone()))),
                source: Box::new(CoreIR::place(fold.collection.clone())),
                step: "fold_by".to_string(),
                params: vec![
                    CoreIR::var(fold.binder_a.clone()),
                    CoreIR::var(fold.binder_b.clone()),
                    CoreIR::lit(fold.value.clone()),
                ],
                guard: None,
            }),
            span: None,
        },
        Body::Reduce {
            collection,
            reduction,
            transform,
            identity,
        } => CoreIR {
            node: Node::Fold(Fold {
                init: identity
                    .as_ref()
                    .map(|id| Box::new(CoreIR::lit(id.clone()))),
                source: Box::new(CoreIR::app(
                    "source",
                    vec![
                        CoreIR::place(collection.clone()),
                        lower_transform(transform),
                    ],
                )),
                step: reduction_name(*reduction),
                params: Vec::new(),
                guard: None,
            }),
            span: None,
        },
        Body::GroupBy {
            collection,
            item,
            key,
        } => CoreIR {
            node: Node::Fold(Fold {
                init: Some(Box::new(CoreIR::app("empty_map", Vec::new()))),
                source: Box::new(CoreIR::place(collection.clone())),
                step: "group_by".to_string(),
                params: vec![CoreIR::var(item.clone()), CoreIR::lit(key.clone())],
                guard: None,
            }),
            span: None,
        },
        Body::Dedup { collection, item } => CoreIR::app(
            "dedup",
            vec![CoreIR::place(collection.clone()), CoreIR::var(item.clone())],
        ),
        Body::Transform(transform) => lower_transform(transform),
        Body::FilterMap {
            collection,
            param,
            value,
        } => CoreIR {
            node: Node::Fold(Fold {
                init: None,
                source: Box::new(CoreIR::place(collection.clone())),
                step: "filter_map".to_string(),
                params: vec![CoreIR::var(param.clone()), CoreIR::lit(value.clone())],
                guard: None,
            }),
            span: None,
        },
        Body::Compute { left, op, right } => CoreIR::app(
            format!("compute{op}"),
            vec![CoreIR::lit(left.clone()), CoreIR::lit(right.clone())],
        ),
        Body::State(steps) => CoreIR::seq(steps.iter().map(lower_state_step).collect()),
        Body::Guards { arms, otherwise } => branch(
            arms.iter().map(|(condition, outcome)| {
                (CoreIR::lit(condition.clone()), CoreIR::lit(outcome.clone()))
            }),
            CoreIR::lit(otherwise.clone()),
        ),
        Body::Restate { steps, tail } => {
            let mut node = CoreIR::lit(tail.clone());
            for (name, value) in steps.iter().rev() {
                node = CoreIR {
                    node: Node::Let {
                        name: name.clone(),
                        value: Box::new(CoreIR::lit(value.clone())),
                        body: Box::new(node),
                    },
                    span: None,
                };
            }
            node
        }
        Body::Quantify {
            any,
            pattern,
            iter,
            condition,
        } => CoreIR {
            node: Node::Fold(Fold {
                init: Some(Box::new(CoreIR::flag(*any))),
                source: Box::new(CoreIR::place(iter.clone())),
                step: if *any { "any" } else { "all" }.to_string(),
                params: vec![CoreIR::var(pattern.clone())],
                guard: Some(Box::new(CoreIR::lit(condition.clone()))),
            }),
            span: None,
        },
        Body::First {
            item,
            collection,
            condition,
            default,
        } => first_fold("first", item, collection, condition, default),
        Body::FirstIndex {
            item,
            collection,
            condition,
            default,
        } => first_fold("first_index", item, collection, condition, default),
        Body::Quote { value } => CoreIR::lit(value.clone()),
        Body::ArgMin {
            transform,
            key,
            target,
            tie,
            order,
            no_winner,
        } => CoreIR {
            node: Node::Fold(Fold {
                init: None,
                source: Box::new(lower_transform(transform)),
                step: "argmin".to_string(),
                params: vec![
                    CoreIR::var(key.0.clone()),
                    CoreIR::lit(key.1.clone()),
                    CoreIR::lit(format!("{target:?}")),
                    CoreIR::lit(format!("{tie:?}")),
                    CoreIR::lit(format!("{order:?}")),
                    CoreIR::lit(format!("{no_winner:?}")),
                ],
                guard: None,
            }),
            span: None,
        },
        Body::Fold {
            iter,
            method,
            init,
            acc,
            tail,
            prefix,
        } => {
            let fold = CoreIR {
                node: Node::Fold(Fold {
                    init: Some(Box::new(CoreIR::lit(init.clone()))),
                    source: Box::new(CoreIR::place(iter.clone())),
                    step: method.clone(),
                    params: prefix
                        .iter()
                        .map(|(keyword, name, value)| {
                            CoreIR::app(
                                "prefix",
                                vec![
                                    CoreIR::lit(keyword.clone()),
                                    CoreIR::var(name.clone()),
                                    CoreIR::lit(value.clone()),
                                ],
                            )
                        })
                        .collect(),
                    guard: None,
                }),
                span: None,
            };
            match (acc, tail) {
                (Some(acc), Some(tail)) => CoreIR {
                    node: Node::Let {
                        name: acc.clone(),
                        value: Box::new(fold),
                        body: Box::new(CoreIR::lit(tail.clone())),
                    },
                    span: None,
                },
                _ => fold,
            }
        }
        Body::ValueReturn { arms, default } => branch(
            arms.iter().map(|(condition, value)| {
                (CoreIR::lit(condition.clone()), CoreIR::lit(value.clone()))
            }),
            CoreIR::lit(default.clone()),
        ),
        Body::ValueDispatch {
            scrutinee,
            arms,
            default,
        } => branch(
            arms.iter().map(|(pattern, value)| {
                (
                    CoreIR::app(
                        "match",
                        vec![CoreIR::lit(scrutinee.clone()), CoreIR::lit(pattern.clone())],
                    ),
                    CoreIR::lit(value.clone()),
                )
            }),
            CoreIR::lit(default.clone().unwrap_or_default()),
        ),
        Body::Recover {
            attempt,
            error,
            fallback,
        } => CoreIR::app(
            "recover",
            vec![
                CoreIR::lit(attempt.clone()),
                CoreIR::lit(error.clone()),
                CoreIR::lit(fallback.clone()),
            ],
        ),
        Body::Render {
            collection,
            param,
            value,
            separator,
        } => CoreIR::app(
            "render",
            vec![
                CoreIR::place(collection.clone()),
                CoreIR::var(param.clone()),
                CoreIR::lit(value.clone()),
                CoreIR::lit(separator.clone()),
            ],
        ),
        Body::Join {
            collection,
            separator,
        } => CoreIR::app(
            "join",
            vec![
                CoreIR::place(collection.clone()),
                CoreIR::lit(separator.clone()),
            ],
        ),
        Body::ListJoin { values, separator } => CoreIR::app(
            "list_join",
            vec![
                CoreIR::seq(
                    values
                        .iter()
                        .map(|value| CoreIR::lit(value.clone()))
                        .collect(),
                ),
                CoreIR::lit(separator.clone()),
            ],
        ),
        Body::Leaf(leaf) => CoreIR::app(
            leaf.op.name(),
            leaf.args.iter().map(lower_leaf_arg).collect(),
        ),
        Body::Fallback { values, default } => CoreIR::app(
            "fallback",
            vec![
                CoreIR::seq(
                    values
                        .iter()
                        .map(|value| CoreIR::lit(value.clone()))
                        .collect(),
                ),
                CoreIR::lit(default.clone()),
            ],
        ),
        Body::FilterJoin {
            collection,
            param,
            condition,
            map,
            separator,
        } => CoreIR::app(
            "filter_join",
            vec![
                CoreIR::place(collection.clone()),
                CoreIR::var(param.clone()),
                CoreIR::lit(condition.clone()),
                map.as_ref().map_or_else(
                    || CoreIR::lit("-"),
                    |(name, value)| {
                        CoreIR::app(
                            "map",
                            vec![CoreIR::var(name.clone()), CoreIR::lit(value.clone())],
                        )
                    },
                ),
                CoreIR::lit(separator.clone()),
            ],
        ),
        Body::Sequence { stmts, tail, .. } => {
            let mut items: Vec<CoreIR> = stmts.iter().map(lower_stmt).collect();
            if let Some(tail) = tail {
                items.push(CoreIR::lit(tail.clone()));
            }
            CoreIR::seq(items)
        }
        Body::SequenceBody { stmts, tail } => {
            let mut items: Vec<CoreIR> = stmts.iter().map(lower_stmt).collect();
            items.push(lower_body(tail));
            CoreIR::seq(items)
        }
        Body::LoopThen {
            seed,
            init,
            pattern,
            iter,
            sum,
            value,
            steps,
            tail,
        } => CoreIR {
            node: Node::Loop(Loop {
                header: Box::new(CoreIR::app(
                    "for",
                    vec![
                        CoreIR::lit(seed.clone()),
                        CoreIR::lit(init.clone()),
                        CoreIR::var(pattern.clone()),
                        CoreIR::place(iter.clone()),
                        CoreIR::flag(*sum),
                        CoreIR::lit(value.clone()),
                    ],
                )),
                body: Box::new(CoreIR::seq(
                    steps
                        .iter()
                        .map(|(name, value)| {
                            CoreIR::app(
                                "step",
                                vec![CoreIR::lit(name.clone()), CoreIR::lit(value.clone())],
                            )
                        })
                        .collect(),
                )),
                completion: Some(Box::new(CoreIR::lit(tail.clone()))),
            }),
            span: None,
        },
    }
}

fn reduction_name(reduction: Reduction) -> String {
    match reduction {
        Reduction::Sum => "sum",
        Reduction::Product => "product",
        Reduction::Max => "max",
        Reduction::Min => "min",
        Reduction::Count => "count",
        Reduction::Average => "average",
    }
    .to_string()
}

fn first_fold(step: &str, item: &str, collection: &str, condition: &str, default: &str) -> CoreIR {
    CoreIR {
        node: Node::Fold(Fold {
            init: Some(Box::new(CoreIR::lit(default.to_string()))),
            source: Box::new(CoreIR::place(collection.to_string())),
            step: step.to_string(),
            params: vec![CoreIR::var(item.to_string())],
            guard: Some(Box::new(CoreIR::lit(condition.to_string()))),
        }),
        span: None,
    }
}

/// A branch cascade: the first matching guard's term, else the next, else the
/// default. `Branch` is the same primitive for a boolean guard chain, a
/// conditional value, and a dispatch on a scrutinee.
fn branch(arms: impl Iterator<Item = (CoreIR, CoreIR)>, otherwise: CoreIR) -> CoreIR {
    let mut node = otherwise;
    let arms: Vec<(CoreIR, CoreIR)> = arms.collect();
    for (guard, then) in arms.into_iter().rev() {
        node = CoreIR {
            node: Node::Branch {
                guard: Box::new(guard),
                then: Box::new(then),
                other: Box::new(node),
            },
            span: None,
        };
    }
    node
}

/// A leaf argument in the one algebra: a value is a literal, a written place is
/// a place, and a guarded join's pairs are the `term` sequence the old variant
/// lowered to.
fn lower_leaf_arg(arg: &LeafArg) -> CoreIR {
    match arg {
        LeafArg::Value(value) => CoreIR::lit(value.clone()),
        LeafArg::Place(place) => CoreIR::place(place.clone()),
        LeafArg::Terms(terms) => CoreIR::seq(
            terms
                .iter()
                .map(|(value, excluded)| {
                    CoreIR::app(
                        "term",
                        vec![CoreIR::lit(value.clone()), CoreIR::lit(excluded.clone())],
                    )
                })
                .collect(),
        ),
    }
}

fn lower_transform(transform: &Transform) -> CoreIR {
    let mut node = CoreIR::place(transform.collection.clone());
    if let Some(filter) = &transform.filter {
        node = CoreIR::app("filter", vec![node, lower_filter(filter)]);
    }
    if let Some((param, value)) = &transform.map {
        node = CoreIR::app(
            "map",
            vec![node, CoreIR::var(param.clone()), CoreIR::lit(value.clone())],
        );
    }
    for (flag, node_after) in [
        (transform.map_ref, "map_ref"),
        (transform.fallible, "fallible"),
        (transform.copied, "copied"),
        (transform.cloned, "cloned"),
    ] {
        if flag {
            node = CoreIR::app(node_after, vec![node]);
        }
    }
    if !transform.prefix.is_empty() {
        node = CoreIR::app(
            "let_prefix",
            vec![
                CoreIR::seq(transform.prefix.iter().map(lower_stmt).collect()),
                node,
            ],
        );
    }
    if let Some((a, b)) = &transform.binders {
        node = CoreIR::app(
            "binders",
            vec![CoreIR::var(a.clone()), CoreIR::var(b.clone()), node],
        );
    }
    node
}

fn lower_filter(filter: &Filter) -> CoreIR {
    match filter {
        Filter::Lt(threshold, binder) => CoreIR::app(
            "lt",
            vec![
                CoreIR::lit(threshold.clone()),
                optional_binder(binder.as_deref()),
            ],
        ),
        Filter::Gt(threshold, binder) => CoreIR::app(
            "gt",
            vec![
                CoreIR::lit(threshold.clone()),
                optional_binder(binder.as_deref()),
            ],
        ),
        Filter::Expr(predicate, binder) => CoreIR::app(
            "filter_expr",
            vec![
                CoreIR::lit(predicate.clone()),
                optional_binder(binder.as_deref()),
            ],
        ),
    }
}

fn optional_binder(binder: Option<&str>) -> CoreIR {
    binder.map_or_else(|| CoreIR::lit("-"), CoreIR::var)
}

fn lower_state_step(step: &crate::synth_body::StateStep) -> CoreIR {
    CoreIR::app(
        format!("state.{}", relation_name(step.relation)),
        vec![
            CoreIR::place(step.collection.clone()),
            CoreIR::lit(step.value.clone()),
            CoreIR::flag(step.code),
            match &step.guard {
                Some(guard) => lower_state_guard(guard),
                None => CoreIR::lit("-"),
            },
        ],
    )
}

fn lower_state_guard(guard: &StateGuard) -> CoreIR {
    CoreIR::app(
        "guard",
        vec![
            CoreIR::lit(guard.subject.clone()),
            CoreIR::flag(guard.negated),
            CoreIR::flag(guard.braced),
        ],
    )
}

fn relation_name(relation: StateRelation) -> &'static str {
    match relation {
        StateRelation::InsertFront => "insert_front",
        StateRelation::Append => "append",
        StateRelation::DropLast => "drop_last",
        StateRelation::DropFirst => "drop_first",
        StateRelation::Set => "set",
        StateRelation::Add => "add",
        StateRelation::Subtract => "subtract",
        StateRelation::Multiply => "multiply",
        StateRelation::Divide => "divide",
        StateRelation::AppendText => "append_text",
    }
}

fn lower_stmt(stmt: &Stmt) -> CoreIR {
    match stmt {
        Stmt::Let { decl, value, .. } => CoreIR::app(
            "stmt.let",
            vec![CoreIR::lit(decl.clone()), lower_expr(value)],
        ),
        Stmt::Mutate {
            collection,
            op,
            value,
            guard,
            ..
        } => CoreIR::app(
            "stmt.mutate",
            vec![
                CoreIR::place(collection.clone()),
                CoreIR::lit(relation_name(*op)),
                value.as_ref().map_or_else(|| CoreIR::lit("-"), lower_expr),
                guard.as_ref().map_or_else(|| CoreIR::lit("-"), lower_cond),
            ],
        ),
        Stmt::Loop {
            keyword,
            pattern,
            iter,
            body,
            completion,
        } => CoreIR {
            node: Node::Loop(Loop {
                header: Box::new(CoreIR::app(
                    "for",
                    vec![
                        CoreIR::lit(keyword.clone()),
                        CoreIR::var(pattern.clone()),
                        CoreIR::place(iter.clone()),
                    ],
                )),
                body: Box::new(CoreIR::seq(body.iter().map(lower_stmt).collect())),
                completion: completion
                    .as_ref()
                    .map(|items| Box::new(CoreIR::seq(items.iter().map(lower_stmt).collect()))),
            }),
            span: None,
        },
        Stmt::While {
            cond,
            body,
            completion,
        } => CoreIR {
            node: Node::Loop(Loop {
                header: Box::new(CoreIR::app("while", vec![CoreIR::lit(cond.clone())])),
                body: Box::new(CoreIR::seq(body.iter().map(lower_stmt).collect())),
                completion: completion
                    .as_ref()
                    .map(|items| Box::new(CoreIR::seq(items.iter().map(lower_stmt).collect()))),
            }),
            span: None,
        },
        Stmt::With {
            keyword,
            bindings,
            body,
        } => CoreIR::app(
            "stmt.with",
            vec![
                CoreIR::lit(keyword.clone()),
                CoreIR::seq(
                    bindings
                        .iter()
                        .map(|(resource, binder)| {
                            CoreIR::app(
                                "binding",
                                vec![CoreIR::lit(resource.clone()), CoreIR::var(binder.clone())],
                            )
                        })
                        .collect(),
                ),
                CoreIR::seq(body.iter().map(lower_stmt).collect()),
            ],
        ),
        Stmt::Try {
            attempt,
            handlers,
            success,
            finally,
        } => CoreIR::app(
            "stmt.try",
            vec![
                CoreIR::seq(attempt.iter().map(lower_stmt).collect()),
                CoreIR::seq(
                    handlers
                        .iter()
                        .map(|(kind, body)| {
                            CoreIR::app(
                                "handler",
                                vec![
                                    CoreIR::lit(kind.clone()),
                                    CoreIR::seq(body.iter().map(lower_stmt).collect()),
                                ],
                            )
                        })
                        .collect(),
                ),
                success.as_ref().map_or_else(
                    || CoreIR::lit("-"),
                    |items| CoreIR::seq(items.iter().map(lower_stmt).collect()),
                ),
                finally.as_ref().map_or_else(
                    || CoreIR::lit("-"),
                    |items| CoreIR::seq(items.iter().map(lower_stmt).collect()),
                ),
            ],
        ),
        Stmt::When {
            cond,
            then,
            otherwise,
            braced,
            else_braced,
            chained,
        } => CoreIR {
            node: Node::Branch {
                guard: Box::new(CoreIR::app(
                    "cond",
                    vec![
                        CoreIR::lit(cond.clone()),
                        CoreIR::flag(*braced),
                        CoreIR::flag(*chained),
                    ],
                )),
                then: Box::new(CoreIR::seq(then.iter().map(lower_stmt).collect())),
                other: Box::new(CoreIR::app(
                    "else",
                    vec![
                        CoreIR::flag(*else_braced),
                        CoreIR::seq(otherwise.iter().map(lower_stmt).collect()),
                    ],
                )),
            },
            span: None,
        },
        Stmt::Store { value, .. } => CoreIR::app("stmt.store", vec![CoreIR::lit(value.clone())]),
        Stmt::ReturnIf { cond, value, .. } => CoreIR::app(
            "stmt.return_if",
            vec![CoreIR::lit(cond.clone()), CoreIR::lit(value.clone())],
        ),
        Stmt::Return { value, .. } => CoreIR::app("stmt.return", vec![CoreIR::lit(value.clone())]),
        Stmt::Match { scrutinee, arms } => CoreIR::app(
            "stmt.match",
            vec![
                CoreIR::lit(scrutinee.clone()),
                CoreIR::seq(
                    arms.iter()
                        .map(|(pattern, body, tail, inline)| {
                            CoreIR::app(
                                "arm",
                                vec![
                                    CoreIR::lit(pattern.clone()),
                                    CoreIR::seq(body.iter().map(lower_stmt).collect()),
                                    tail.as_ref().map_or_else(
                                        || CoreIR::lit("-"),
                                        |value| CoreIR::lit(value.clone()),
                                    ),
                                    CoreIR::flag(*inline),
                                ],
                            )
                        })
                        .collect(),
                ),
            ],
        ),
        Stmt::Fold {
            seed,
            init,
            pattern,
            iter,
            sum,
            value,
        } => CoreIR {
            node: Node::Fold(Fold {
                init: Some(Box::new(CoreIR::lit(init.clone()))),
                source: Box::new(CoreIR::place(iter.clone())),
                step: if *sum { "sum" } else { "product" }.to_string(),
                params: vec![
                    CoreIR::var(seed.clone()),
                    CoreIR::var(pattern.clone()),
                    CoreIR::lit(value.clone()),
                ],
                guard: None,
            }),
            span: None,
        },
    }
}

fn lower_expr(expr: &Expr) -> CoreIR {
    match expr {
        Expr::Text(text) => CoreIR::lit(text.clone()),
        Expr::Code(text) => CoreIR::app("code", vec![CoreIR::lit(text.clone())]),
        Expr::Binary { left, op, right } => CoreIR::app(
            format!("binary{op}"),
            vec![CoreIR::lit(left.clone()), CoreIR::lit(right.clone())],
        ),
        Expr::Pipeline {
            transform,
            reduction,
            identity,
        } => CoreIR::app(
            "pipeline",
            vec![
                lower_transform(transform),
                reduction.map_or_else(|| CoreIR::lit("-"), |r| CoreIR::lit(reduction_name(r))),
                identity
                    .as_ref()
                    .map_or_else(|| CoreIR::lit("-"), |id| CoreIR::lit(id.clone())),
            ],
        ),
        Expr::FoldBy(fold) => CoreIR::app(
            "fold_by",
            vec![
                CoreIR::place(fold.collection.clone()),
                CoreIR::var(fold.binder_a.clone()),
                CoreIR::var(fold.binder_b.clone()),
                CoreIR::lit(fold.value.clone()),
                CoreIR::lit(fold.identity.clone()),
            ],
        ),
    }
}

fn lower_cond(cond: &Cond) -> CoreIR {
    CoreIR::app(
        "cond",
        vec![
            CoreIR::lit(cond.text.clone()),
            CoreIR::flag(cond.negated),
            CoreIR::flag(cond.braced),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth_body::{ArgTarget, KeyDomain, KeyOrder, NoWinner, Tie};

    fn reduce() -> Body {
        Body::Reduce {
            collection: "values".to_string(),
            reduction: Reduction::Sum,
            transform: Transform {
                collection: "values".to_string(),
                filter: None,
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            identity: Some("0".to_string()),
        }
    }

    #[test]
    fn the_eight_primitives_are_orthogonal() {
        let nodes = [
            CoreIR::lit("x"),
            CoreIR::app("f", vec![CoreIR::var("x")]),
            CoreIR {
                node: Node::Let {
                    name: "x".to_string(),
                    value: Box::new(CoreIR::lit("1")),
                    body: Box::new(CoreIR::var("x")),
                },
                span: None,
            },
            CoreIR {
                node: Node::Branch {
                    guard: Box::new(CoreIR::lit("c")),
                    then: Box::new(CoreIR::lit("a")),
                    other: Box::new(CoreIR::lit("b")),
                },
                span: None,
            },
            lower_body(&reduce()),
            CoreIR {
                node: Node::Loop(Loop {
                    header: Box::new(CoreIR::lit("for")),
                    body: Box::new(CoreIR::seq(vec![])),
                    completion: None,
                }),
                span: None,
            },
            CoreIR::seq(vec![CoreIR::lit("a")]),
            CoreIR {
                node: Node::Law(Law {
                    quantifiers: vec!["x".to_string()],
                    guard: None,
                    body: Box::new(CoreIR::lit("p")),
                    modality: "must".to_string(),
                    interval: None,
                    span: None,
                }),
                span: None,
            },
        ];
        let keys: std::collections::BTreeSet<String> = nodes.iter().map(CoreIR::key).collect();
        assert_eq!(
            keys.len(),
            nodes.len(),
            "a primitive collapses into another"
        );
    }

    #[test]
    fn the_key_ignores_the_span() {
        let span = Some(Span {
            source: "doc.md".to_string(),
            line: 7,
        });
        let bare = CoreIR::app("f", vec![CoreIR::lit("x")]);
        assert_eq!(bare.clone().with_span(span.clone()).key(), bare.key());
        assert_eq!(
            bare.clone().with_span(span).key(),
            CoreIR::app("f", vec![CoreIR::lit("x")]).key()
        );
    }

    #[test]
    fn a_reduce_is_a_fold_with_a_sum_step() {
        let ir = lower_body(&reduce());
        let Node::Fold(fold) = &ir.node else {
            panic!("a reduce is not a fold: {ir:?}");
        };
        assert_eq!(fold.step, "sum");
        assert_eq!(
            fold.init.as_deref().map(CoreIR::key).as_deref(),
            Some("lit:\"0\"")
        );
    }

    #[test]
    fn a_quote_is_an_atom_not_a_claim() {
        let ir = lower_body(&Body::Quote {
            value: "a + b".to_string(),
        });
        assert!(matches!(ir.node, Node::Atom(Atom::Lit(_))));
        assert!(!ir.key().contains("law("), "a quote is not a law");
    }

    #[test]
    fn a_guarded_count_sequence_lowers_to_a_fold() {
        let stmts = vec![
            Stmt::Let {
                decl: "mut count".to_string(),
                value: Expr::Code("0usize".to_string()),
                terminator: crate::block::Terminator::Terminated,
            },
            Stmt::Loop {
                keyword: "for".to_string(),
                pattern: "task".to_string(),
                iter: "tasks".to_string(),
                body: vec![Stmt::When {
                    cond: "!task.done".to_string(),
                    then: vec![Stmt::Mutate {
                        collection: "count".to_string(),
                        op: StateRelation::Add,
                        value: Some(Expr::Code("1".to_string())),
                        guard: None,
                        terminator: crate::block::Terminator::Terminated,
                    }],
                    otherwise: Vec::new(),
                    braced: true,
                    else_braced: false,
                    chained: false,
                }],
                completion: None,
            },
        ];
        let body = Body::Sequence {
            stmts,
            tail: Some("count".to_string()),
            tail_terminator: crate::block::Terminator::Terminated,
        };
        assert!(matches!(body.lower().node, Node::Fold(_)));
    }

    #[test]
    fn an_argmin_is_a_fold_with_its_policy() {
        let body = Body::ArgMin {
            transform: Transform {
                collection: "times".to_string(),
                filter: None,
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            key: ("sample".to_string(), "(sample - time).abs()".to_string()),
            target: ArgTarget::Index,
            tie: Tie::First,
            order: KeyOrder::Partial(KeyDomain::BelowPosInf),
            no_winner: NoWinner::FirstIndex,
        };
        let ir = lower_body(&body);
        let Node::Fold(fold) = &ir.node else {
            panic!("an argmin is not a fold: {ir:?}");
        };
        assert_eq!(fold.step, "argmin");
        assert_eq!(fold.params.len(), 6);
    }

    #[test]
    fn a_guarded_predicate_claim_carries_its_condition() {
        let span = Span {
            source: "doc".to_string(),
            line: 1,
        };
        let spec = crate::spec::Spec {
            claim: "When x is empty, all men are mortal.".to_string(),
            effects: vec![
                crate::spec::Effect {
                    kind: "guard",
                    subject: "x is empty".to_string(),
                    relation: "when".to_string(),
                    object: String::new(),
                    declaration: String::new(),
                    form: String::new(),
                    binders: String::new(),
                    span: span.clone(),
                },
                crate::spec::Effect {
                    kind: "predicate",
                    subject: "All men".to_string(),
                    relation: "are".to_string(),
                    object: "mortal".to_string(),
                    declaration: String::new(),
                    form: String::new(),
                    binders: String::new(),
                    span,
                },
            ],
        };
        let laws = laws_from_spec(&spec);
        let Node::Law(law) = &laws[0].node else {
            panic!("a guarded predicate is not a law");
        };
        assert_eq!(law.quantifiers, vec!["all"]);
        assert!(
            matches!(law.guard.as_deref().map(|guard| &guard.node), Some(Node::Atom(Atom::Lit(text))) if text.contains("empty")),
            "the guard is not in the Law: {law:?}"
        );
    }

    #[test]
    fn a_predicate_claim_is_signed() {
        let spec = crate::spec::project_claim("claim", "All men are mortal.", 1, &|word| {
            matches!(word, "is" | "are")
        })
        .expect("predicate");
        let laws = laws_from_spec(&spec);
        let Node::Law(law) = &laws.first().expect("one law").node else {
            panic!("a predicate is not a law");
        };
        assert_eq!(law.quantifiers, vec!["all"]);
        assert_eq!(law.modality, "is");
        assert!(law.interval.is_some());
        let negative = crate::spec::project_claim("claim", "No men are mortal.", 2, &|word| {
            matches!(word, "is" | "are")
        })
        .expect("predicate");
        let laws = laws_from_spec(&negative);
        let Node::Law(law) = &laws[0].node else {
            panic!("a negative predicate is not a law");
        };
        assert_eq!(law.quantifiers, vec!["none"]);
        assert_eq!(
            signed_polarity("No men", "are"),
            "negative",
            "a universal negative is signed"
        );
    }

    #[test]
    fn the_leaf_lowering_is_the_shape_the_variants_gave() {
        use crate::synth_body::{Leaf, LeafArg, LeafOp};
        let lit = CoreIR::lit;
        let cases = [
            (
                LeafOp::Scan,
                vec![
                    LeafArg::Value("s".into()),
                    LeafArg::Value(",".into()),
                    LeafArg::Value("0".into()),
                ],
                CoreIR::app("scan", vec![lit("s"), lit(","), lit("0")]),
            ),
            (
                LeafOp::LastSegment,
                vec![LeafArg::Value("p".into())],
                CoreIR::app("last_segment", vec![lit("p")]),
            ),
            (
                LeafOp::PathTail,
                vec![LeafArg::Value("p".into())],
                CoreIR::app("path_tail", vec![lit("p")]),
            ),
            (
                LeafOp::JsonPairs,
                vec![LeafArg::Value("j".into())],
                CoreIR::app("json_pairs", vec![lit("j")]),
            ),
            (
                LeafOp::EmptyDefault,
                vec![LeafArg::Value("String".into())],
                CoreIR::app("empty_default", vec![lit("String")]),
            ),
            (
                LeafOp::Utf8Slice,
                vec![LeafArg::Value("b".into())],
                CoreIR::app("utf8_slice", vec![lit("b")]),
            ),
            (
                LeafOp::WriteBackwards,
                vec![LeafArg::Value("n".into()), LeafArg::Place("out".into())],
                CoreIR::app("write_backwards", vec![lit("n"), CoreIR::place("out")]),
            ),
            (
                LeafOp::QuotientRemainder,
                vec![LeafArg::Value("x".into()), LeafArg::Value("n".into())],
                CoreIR::app("quotient_remainder", vec![lit("x"), lit("n")]),
            ),
            (
                LeafOp::DigitCount,
                vec![LeafArg::Value("x".into())],
                CoreIR::app("digit_count", vec![lit("x")]),
            ),
            (
                LeafOp::GuardedJoin,
                vec![
                    LeafArg::Terms(vec![("a".into(), "1".into())]),
                    LeafArg::Value(",".into()),
                ],
                CoreIR::app(
                    "guarded_join",
                    vec![
                        CoreIR::seq(vec![CoreIR::app("term", vec![lit("a"), lit("1")])]),
                        lit(","),
                    ],
                ),
            ),
        ];
        for (op, args, expected) in cases {
            let body = Body::Leaf(Leaf { op, args });
            assert_eq!(body.lower().key(), expected.key(), "{}", op.name());
        }
    }

    #[test]
    fn a_signed_clause_is_a_law() {
        let span = Span {
            source: "doc".to_string(),
            line: 3,
        };
        for (subject, relation, object, quantifier, modality) in [
            ("All men", "are", "mortal", "all", "is"),
            ("Every man", "is", "mortal", "all", "is"),
            ("Some men", "are", "mortal", "some", "is"),
            ("No men", "are", "mortal", "none", "is"),
            ("A man", "must not", "lie", "the", "must-not"),
            ("A man", "may", "lie", "the", "may"),
            ("A man", "is not", "mortal", "the", "is-not"),
        ] {
            let law = signed_law(subject, relation, object, span.clone());
            let Node::Law(law) = &law.node else {
                panic!("a signed clause is not a law: {law:?}");
            };
            assert_eq!(law.quantifiers, vec![quantifier], "{subject}");
            assert_eq!(law.modality, modality, "{subject}");
            assert!(law.interval.is_some());
        }
        // The noun-phrase skip is the reader's, not the law's invention.
        assert!(crate::spec::is_noun_phrase("A quiet plan.", &|_| false));
    }

    #[test]
    fn a_prose_claim_and_a_body_retif_project_to_one_law() {
        let prose = crate::spec::project_state_claim("claim", "returns `None` when `x` is empty")
            .expect("prose");
        let body = crate::spec::Spec {
            claim: String::new(),
            effects: vec![crate::spec::Effect {
                kind: "retif",
                subject: "x.is_empty()".to_string(),
                relation: "then".to_string(),
                object: "None".to_string(),
                declaration: String::new(),
                form: String::new(),
                binders: String::new(),
                span: Span {
                    source: "body.rs".to_string(),
                    line: 3,
                },
            }],
        };
        let keys = |spec: &crate::spec::Spec| {
            laws_from_spec(spec)
                .iter()
                .map(CoreIR::key)
                .collect::<Vec<_>>()
        };
        // Guard identity is raw text now (alignment happens at compare
        // time in `compare_laws` via the shared condition key / quad), so
        // spelling variants key differently but compare Supported.
        assert_ne!(
            keys(&prose),
            keys(&body),
            "raw guard spellings differ; identity lives in the comparison"
        );
        assert_eq!(
            compare_laws(
                &laws_from_spec(&prose),
                &laws_from_spec(&body),
                &|word: &str| word == "is"
            ),
            ClaimComparison::Supported,
            "the claim and the body state one law"
        );
        // A different return value is a different law.
        let wrong = crate::spec::project_state_claim("claim", "returns `0` when `x` is empty")
            .expect("prose");
        assert_ne!(keys(&prose), keys(&wrong));
        assert_ne!(
            compare_laws(
                &laws_from_spec(&wrong),
                &laws_from_spec(&body),
                &|word: &str| word == "is"
            ),
            ClaimComparison::Supported
        );
        // The span is provenance: it does not change the law's key.
        let mut moved = body.clone();
        moved.effects[0].span.line = 99;
        assert_eq!(keys(&body), keys(&moved));
    }

    #[test]
    fn a_disjunctive_doc_guard_composes_from_atomic_body_guards() {
        use crate::spec::{Effect, Span, Spec};
        let guarded = |guard: &str, value: &str| Spec {
            claim: String::new(),
            effects: vec![
                Effect {
                    kind: "guard",
                    subject: guard.to_string(),
                    relation: "when".to_string(),
                    object: "true".to_string(),
                    declaration: String::new(),
                    form: String::new(),
                    binders: String::new(),
                    span: Span {
                        source: "t".to_string(),
                        line: 1,
                    },
                },
                Effect {
                    kind: "return",
                    subject: String::new(),
                    relation: value.to_string(),
                    object: String::new(),
                    declaration: String::new(),
                    form: String::new(),
                    binders: String::new(),
                    span: Span {
                        source: "t".to_string(),
                        line: 1,
                    },
                },
            ],
        };
        let laws = |specs: &[Spec]| specs.iter().flat_map(laws_from_spec).collect::<Vec<_>>();
        let is_verb = |word: &str| word == "is";
        // Fenced and bare spellings of one condition quad-align.
        assert_eq!(
            crate::spec::condition_quad("`split_definition` is `None`", &is_verb),
            crate::spec::condition_quad("split_definition is None", &is_verb)
        );
        let doc = laws(&[guarded(
            "`split_definition` is `None` or `propose_constant` is `None`",
            "None",
        )]);
        let body = laws(&[
            guarded("split_definition is None", "None"),
            guarded("propose_constant is None", "None"),
        ]);
        assert_eq!(
            compare_laws(&doc, &body, &is_verb),
            ClaimComparison::Supported,
            "both disjuncts stated under the same value"
        );
        // One unstated disjunct leaves the law unstated.
        let short = laws(&[guarded("split_definition is None", "None")]);
        assert_ne!(
            compare_laws(&doc, &short, &is_verb),
            ClaimComparison::Supported
        );
        // A disjunct stated under a different value does not compose.
        let wrong = laws(&[
            guarded("split_definition is None", "None"),
            guarded("propose_constant is None", "Some(1)"),
        ]);
        assert_ne!(
            compare_laws(&doc, &wrong, &is_verb),
            ClaimComparison::Supported
        );
    }

    #[test]
    fn a_predicate_claim_is_a_law() {
        let spec =
            crate::spec::project_claim("claim", "The door is open.", 1, &|word| word == "is")
                .expect("predicate");
        let laws = laws_from_spec(&spec);
        assert_eq!(laws.len(), 1);
        assert!(matches!(laws[0].node, Node::Law(_)));
    }

    #[test]
    fn a_filter_map_is_a_fold_with_its_step() {
        let body = Body::FilterMap {
            collection: "xs".to_string(),
            param: "x".to_string(),
            value: "f(&x)".to_string(),
        };
        assert_eq!(body.operation(), Ok("filter_map"));
        let ir = body.lower();
        let Node::Fold(fold) = &ir.node else {
            panic!("a filter_map is not a fold: {ir:?}");
        };
        assert_eq!(fold.step, "filter_map");
        assert!(body.key().contains("filter_map"));
        // The binder is not the identity.
        let renamed = Body::FilterMap {
            collection: "xs".to_string(),
            param: "item".to_string(),
            value: "f(&item)".to_string(),
        };
        assert_eq!(body.key(), renamed.key());
        // A filter+map pair is not a filter_map: it calls f twice (decision 0182).
        let pair = Body::Transform(Transform {
            collection: "xs".to_string(),
            filter: Some(Filter::Expr(
                "f(&x).is_some()".to_string(),
                Some("x".to_string()),
            )),
            map: Some(("x".to_string(), "f(&x).unwrap()".to_string())),
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        });
        assert_ne!(body.key(), pair.key());
    }

    #[test]
    fn two_bodies_of_one_operation_lower_to_one_key() {
        let fold = Body::Fold {
            iter: "values".to_string(),
            method: "sum".to_string(),
            init: "0".to_string(),
            acc: None,
            tail: None,
            prefix: Vec::new(),
        };
        assert_eq!(
            crate::synth_body::Body::lower(&fold).key(),
            crate::synth_body::Body::lower(&reduce()).key()
        );
    }
}
