//! Explicit projections of the remaining semantic IRs onto one [`Field`].
//!
//! `Spec`/`Effect`, `CoreIR`, the Datalog `Complex`, `ProofGraph`, and a
//! first-order `Outcome` do not keep private truth stores in the field view:
//! each lowers to content-addressed [`Cell`]s with its source support, and an
//! aggregate field can absorb all projections, replay its movement, and change
//! digest on retraction.

use crate::canonical::GroundAtom;
use crate::complex::{Complex, FactSupport};
use crate::core_ir::{Atom as CoreAtom, CoreIR, Fold, Law, Loop, Node};
use crate::field::{Cell, CellSpan, Field, Polarity};
use crate::first_order::Outcome;
use crate::proof::{ProofGraph, Support as ProofSupport};
use crate::spec::{Effect, Spec};
use std::collections::{BTreeMap, BTreeSet};

/// One semantic IR as a checked projection of a field movement.
///
/// `project_into` lowers the view to content-addressed cells;
/// `from_field` rebuilds the exact view or refuses by name. A view is not a
/// second authority: replay, retraction, and digest travel through the field.
pub trait FieldProjection: Sized {
    fn project_into(&self, field: &mut Field);
    fn from_field(field: &Field) -> Result<Self, String>;

    /// Project, replay the movement, and rebuild the view. Equality is the
    /// round-trip witness for a lossless projection.
    fn replayed(&self) -> Result<Self, String> {
        let mut field = Field::new();
        self.project_into(&mut field);
        let replayed = Field::replay(field.events());
        Self::from_field(&replayed)
    }
}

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

fn effect_kind_static(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "action" => "action",
        "arm" => "arm",
        "assign" => "assign",
        "before" => "before",
        "bind" => "bind",
        "completed" => "completed",
        "compute" => "compute",
        "dedup" => "dedup",
        "digit_count" => "digit_count",
        "disjunction" => "disjunction",
        "dispatch" => "dispatch",
        "empty_default" => "empty_default",
        "endarm" => "endarm",
        "enddispatch" => "enddispatch",
        "endloop" => "endloop",
        "endtry" => "endtry",
        "endwhen" => "endwhen",
        "endwhile" => "endwhile",
        "endwith" => "endwith",
        "except" => "except",
        "fallback_default" => "fallback_default",
        "fallback_item" => "fallback_item",
        "filter" => "filter",
        "filter_map" => "filter_map",
        "finally" => "finally",
        "first" => "first",
        "first_index" => "first_index",
        "fold" => "fold",
        "fold_by" => "fold_by",
        "group_by" => "group_by",
        "guard" => "guard",
        "guarded_join" => "guarded_join",
        "guarded_value" => "guarded_value",
        "if_default" => "if_default",
        "if_value" => "if_value",
        "join" => "join",
        "json_pairs" => "json_pairs",
        "last_segment" => "last_segment",
        "list_item" => "list_item",
        "list_join" => "list_join",
        "loop" => "loop",
        "map" => "map",
        "map_ref" => "map_ref",
        "match_default" => "match_default",
        "match_value" => "match_value",
        "name" => "name",
        "otherwise" => "otherwise",
        "paragraph_default" => "paragraph_default",
        "path_tail" => "path_tail",
        "period" => "period",
        "predicate" => "predicate",
        "quote" => "quote",
        "recover" => "recover",
        "reduce" => "reduce",
        "render" => "render",
        "retif" => "retif",
        "return" => "return",
        "role_state" => "role_state",
        "scan" => "scan",
        "state" => "state",
        "stmt" => "stmt",
        "success" => "success",
        "transform" => "transform",
        "try" => "try",
        "type_hint" => "type_hint",
        "unit" => "unit",
        "utf8_slice" => "utf8_slice",
        "visit" => "visit",
        "when" => "when",
        "while" => "while",
        "with" => "with",
        "write_backwards" => "write_backwards",
        _ => return None,
    })
}

impl FieldProjection for Spec {
    fn project_into(&self, field: &mut Field) {
        project_spec(self, field);
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let claim = field
            .cells()
            .find_map(|(_, cell)| {
                (cell.path.len() == 2 && cell.path[0] == "spec" && cell.path[1] == "claim")
                    .then(|| cell.label.clone())
            })
            .ok_or_else(|| "spec projection: missing claim cell".to_string())?;
        let mut rows: BTreeMap<usize, BTreeMap<String, (String, Option<CellSpan>)>> =
            BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("effect") {
                continue;
            }
            if cell.path.len() != 3 {
                return Err(format!(
                    "spec projection: malformed effect path {:?}",
                    cell.path
                ));
            }
            let index = cell.path[1]
                .parse::<usize>()
                .map_err(|_| format!("spec projection: invalid effect index `{}`", cell.path[1]))?;
            let name = &cell.path[2];
            let entry = (cell.label.clone(), cell.support.spans.first().cloned());
            let row = rows.entry(index).or_default();
            if let Some((existing, _)) = row.get(name)
                && existing != &cell.label
            {
                return Err(format!(
                    "spec projection: conflicting values for effect {index}.{name}"
                ));
            }
            row.insert(name.clone(), entry);
        }
        let mut effects = Vec::new();
        for index in 0..rows.len() {
            let row = rows
                .get(&index)
                .ok_or_else(|| format!("spec projection: missing effect index {index}"))?;
            let value = |name: &str| -> Result<&str, String> {
                row.get(name)
                    .map(|(value, _)| value.as_str())
                    .ok_or_else(|| format!("spec projection: missing effect {index}.{name}"))
            };
            let kind = effect_kind_static(value("kind")?).ok_or_else(|| {
                format!(
                    "spec projection: unknown effect kind `{}`",
                    value("kind").unwrap_or("")
                )
            })?;
            let span = row
                .get("kind")
                .and_then(|(_, span)| span.clone())
                .ok_or_else(|| format!("spec projection: effect {index} has no span"))?;
            effects.push(Effect {
                kind,
                subject: value("subject")?.to_string(),
                relation: value("relation")?.to_string(),
                object: value("object")?.to_string(),
                declaration: value("declaration")?.to_string(),
                form: value("form")?.to_string(),
                binders: value("binders")?.to_string(),
                span: crate::spec::Span {
                    source: span.source,
                    line: span.line,
                },
            });
        }
        Ok(Spec { claim, effects })
    }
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
        .map(|span| CellSpan::new(span.source.to_string(), span.line))
}

fn encode_key(parts: &[String]) -> String {
    let mut out = format!("{}[", parts.len());
    for part in parts {
        out.push_str(&format!("{}:{};", part.len(), part));
    }
    out.push(']');
    out
}

fn decode_key(text: &str) -> Result<Vec<String>, String> {
    let mut rest = text;
    let open = rest
        .find('[')
        .filter(|at| rest[..*at].chars().all(|ch| ch.is_ascii_digit()))
        .ok_or_else(|| format!("core projection: malformed node key `{text}`"))?;
    let count: usize = rest[..open]
        .parse()
        .map_err(|_| format!("core projection: malformed node count `{text}`"))?;
    rest = &rest[open + 1..];
    let mut parts = Vec::with_capacity(count);
    for _ in 0..count {
        let colon = rest
            .find(':')
            .ok_or_else(|| format!("core projection: truncated node key `{text}`"))?;
        let len: usize = rest[..colon]
            .parse()
            .map_err(|_| format!("core projection: malformed part length `{text}`"))?;
        rest = &rest[colon + 1..];
        if !rest.is_char_boundary(len) || len > rest.len() {
            return Err(format!("core projection: invalid part length `{text}`"));
        }
        parts.push(rest[..len].to_string());
        rest = &rest[len..];
        rest = rest
            .strip_prefix(';')
            .ok_or_else(|| format!("core projection: missing part terminator `{text}`"))?;
    }
    if rest != "]" {
        return Err(format!("core projection: trailing node key bytes `{text}`"));
    }
    Ok(parts)
}

fn core_node_key(core: &CoreIR) -> String {
    let parts = match &core.node {
        Node::Atom(atom) => match atom {
            CoreAtom::Lit(text) => vec!["atom".to_string(), "lit".to_string(), text.clone()],
            CoreAtom::Var(name) => vec!["atom".to_string(), "var".to_string(), name.clone()],
            CoreAtom::Place(name) => vec!["atom".to_string(), "place".to_string(), name.clone()],
        },
        Node::App { op, .. } => vec!["app".to_string(), op.clone()],
        Node::Let { name, .. } => vec!["let".to_string(), name.clone()],
        Node::Branch { .. } => vec!["branch".to_string()],
        Node::Fold(fold) => vec![
            "fold".to_string(),
            fold.step.clone(),
            u8::from(fold.init.is_some()).to_string(),
            u8::from(fold.guard.is_some()).to_string(),
        ],
        Node::Loop(lp) => vec![
            "loop".to_string(),
            u8::from(lp.completion.is_some()).to_string(),
        ],
        Node::Seq(_) => vec!["seq".to_string()],
        Node::Law(law) => vec![
            "law".to_string(),
            law.modality.clone(),
            law.quantifiers.len().to_string(),
        ]
        .into_iter()
        .chain(law.quantifiers.iter().cloned())
        .chain([
            u8::from(law.guard.is_some()).to_string(),
            law.interval
                .map(|(start, end)| format!("{start}:{end}"))
                .unwrap_or_default(),
            law.span
                .as_ref()
                .map(|span| format!("{}:{}", span.source, span.line))
                .unwrap_or_default(),
        ])
        .collect(),
    };
    encode_key(&parts)
}

fn core_children(core: &CoreIR) -> Vec<&CoreIR> {
    match &core.node {
        Node::Atom(_) => Vec::new(),
        Node::App { args, .. } => args.iter().collect(),
        Node::Let { value, body, .. } => vec![value.as_ref(), body.as_ref()],
        Node::Branch { guard, then, other } => {
            vec![guard.as_ref(), then.as_ref(), other.as_ref()]
        }
        Node::Fold(fold) => {
            let mut items = Vec::new();
            if let Some(init) = &fold.init {
                items.push(init.as_ref());
            }
            items.push(fold.source.as_ref());
            items.extend(fold.params.iter());
            if let Some(guard) = &fold.guard {
                items.push(guard.as_ref());
            }
            items
        }
        Node::Loop(lp) => {
            let mut items = vec![lp.header.as_ref(), lp.body.as_ref()];
            if let Some(completion) = &lp.completion {
                items.push(completion.as_ref());
            }
            items
        }
        Node::Seq(items) => items.iter().collect(),
        Node::Law(law) => {
            let mut items = Vec::new();
            if let Some(guard) = &law.guard {
                items.push(guard.as_ref());
            }
            items.push(law.body.as_ref());
            items
        }
    }
}

fn core_visit(core: &CoreIR, path: Vec<String>, field: &mut Field) {
    let span = core_span(core);
    let mut cell = Cell::new(path.clone(), core_node_key(core))
        .with_law("core:node")
        .with_support(crate::field::Support {
            spans: span.into_iter().collect(),
            premises: Vec::new(),
            laws: BTreeSet::from(["core:node".to_string()]),
        });
    if let Node::Atom(..) = &core.node {
        cell = cell.with_contact(true);
    }
    field.observe(cell);
    for (index, child) in core_children(core).into_iter().enumerate() {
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

impl FieldProjection for CoreIR {
    fn project_into(&self, field: &mut Field) {
        project_core(self, field);
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut nodes: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) == Some("core") {
                nodes.insert(cell.path.clone(), cell);
            }
        }
        fn build(
            prefix: &[String],
            nodes: &BTreeMap<Vec<String>, &Cell>,
        ) -> Result<CoreIR, String> {
            let cell = nodes
                .get(prefix)
                .ok_or_else(|| format!("core projection: missing node `{prefix:?}`"))?;
            let parts = decode_key(&cell.label)?;
            let span = cell.support.spans.first().map(|span| crate::spec::Span {
                source: span.source.clone(),
                line: span.line,
            });
            let child_indices: Vec<(usize, Vec<String>)> = nodes
                .keys()
                .filter(|path| path.len() == prefix.len() + 1 && path[..prefix.len()] == *prefix)
                .map(|path| {
                    let index = path
                        .last()
                        .and_then(|value| value.parse::<usize>().ok())
                        .ok_or_else(|| format!("core projection: invalid child path `{path:?}`"))?;
                    Ok((index, path.clone()))
                })
                .collect::<Result<Vec<_>, String>>()?
                .into_iter()
                .collect();
            let mut sorted = child_indices;
            sorted.sort_by_key(|(index, _)| *index);
            for (want, (index, _)) in sorted.iter().enumerate() {
                if want != *index {
                    return Err(format!(
                        "core projection: non-contiguous children under `{prefix:?}`"
                    ));
                }
            }
            let children: Vec<CoreIR> = sorted
                .into_iter()
                .map(|(_, path)| build(&path, nodes))
                .collect::<Result<Vec<_>, _>>()?;
            let tag = parts
                .first()
                .map(String::as_str)
                .ok_or_else(|| "core projection: empty node key".to_string())?;
            let node = match tag {
                "atom" => {
                    let value = parts
                        .get(2)
                        .cloned()
                        .ok_or_else(|| "core projection: truncated atom".to_string())?;
                    let atom = match parts.get(1).map(String::as_str) {
                        Some("lit") => CoreAtom::Lit(value),
                        Some("var") => CoreAtom::Var(value),
                        Some("place") => CoreAtom::Place(value),
                        other => {
                            return Err(format!("core projection: unknown atom tag `{other:?}`"));
                        }
                    };
                    Node::Atom(atom)
                }
                "app" => Node::App {
                    op: parts
                        .get(1)
                        .cloned()
                        .ok_or_else(|| "core projection: app has no op".to_string())?,
                    args: children,
                },
                "let" => {
                    if children.len() != 2 {
                        return Err("core projection: let needs two children".to_string());
                    }
                    let mut iter = children.into_iter();
                    Node::Let {
                        name: parts
                            .get(1)
                            .cloned()
                            .ok_or_else(|| "core projection: let has no name".to_string())?,
                        value: Box::new(iter.next().expect("checked")),
                        body: Box::new(iter.next().expect("checked")),
                    }
                }
                "branch" => {
                    if children.len() != 3 {
                        return Err("core projection: branch needs three children".to_string());
                    }
                    let mut iter = children.into_iter();
                    Node::Branch {
                        guard: Box::new(iter.next().expect("checked")),
                        then: Box::new(iter.next().expect("checked")),
                        other: Box::new(iter.next().expect("checked")),
                    }
                }
                "fold" => {
                    let step = parts
                        .get(1)
                        .cloned()
                        .ok_or_else(|| "core projection: fold has no step".to_string())?;
                    let has_init = parts.get(2).map(String::as_str) == Some("1");
                    let has_guard = parts.get(3).map(String::as_str) == Some("1");
                    let mut iter = children.into_iter();
                    let init = if has_init {
                        Some(Box::new(iter.next().ok_or_else(|| {
                            "core projection: fold missing init".to_string()
                        })?))
                    } else {
                        None
                    };
                    let source = Box::new(
                        iter.next()
                            .ok_or_else(|| "core projection: fold missing source".to_string())?,
                    );
                    let mut rest: Vec<CoreIR> = iter.collect();
                    let guard = if has_guard {
                        Some(Box::new(rest.pop().ok_or_else(|| {
                            "core projection: fold missing guard".to_string()
                        })?))
                    } else {
                        None
                    };
                    Node::Fold(Fold {
                        init,
                        source,
                        step,
                        params: rest,
                        guard,
                    })
                }
                "loop" => {
                    if children.len() < 2 {
                        return Err("core projection: loop needs header and body".to_string());
                    }
                    let has_completion = parts.get(1).map(String::as_str) == Some("1");
                    let mut iter = children.into_iter();
                    let header = Box::new(iter.next().expect("checked"));
                    let body = Box::new(iter.next().expect("checked"));
                    let completion = if has_completion {
                        Some(Box::new(iter.next().ok_or_else(|| {
                            "core projection: loop missing completion".to_string()
                        })?))
                    } else {
                        None
                    };
                    if iter.next().is_some() {
                        return Err("core projection: loop has trailing children".to_string());
                    }
                    Node::Loop(Loop {
                        header,
                        body,
                        completion,
                    })
                }
                "seq" => Node::Seq(children),
                "law" => {
                    let modality = parts
                        .get(1)
                        .cloned()
                        .ok_or_else(|| "core projection: law has no modality".to_string())?;
                    let count = parts
                        .get(2)
                        .and_then(|value| value.parse::<usize>().ok())
                        .ok_or_else(|| {
                            "core projection: law has invalid quantifier count".to_string()
                        })?;
                    let mut at = 3usize;
                    let mut quantifiers = Vec::with_capacity(count);
                    for _ in 0..count {
                        quantifiers.push(
                            parts.get(at).cloned().ok_or_else(|| {
                                "core projection: truncated quantifiers".to_string()
                            })?,
                        );
                        at += 1;
                    }
                    let has_guard = parts.get(at).map(String::as_str) == Some("1");
                    at += 1;
                    let interval = match parts.get(at).map(String::as_str).unwrap_or("") {
                        "" => None,
                        text => {
                            let (start, end) = text.split_once(':').ok_or_else(|| {
                                "core projection: malformed law interval".to_string()
                            })?;
                            Some((
                                start.parse::<usize>().map_err(|_| {
                                    "core projection: malformed law interval start".to_string()
                                })?,
                                end.parse::<usize>().map_err(|_| {
                                    "core projection: malformed law interval end".to_string()
                                })?,
                            ))
                        }
                    };
                    at += 1;
                    let law_span = match parts.get(at).map(String::as_str).unwrap_or("") {
                        "" => None,
                        text => {
                            let (source, order) = text
                                .rsplit_once(':')
                                .ok_or_else(|| "core projection: malformed law span".to_string())?;
                            Some(crate::spec::Span {
                                source: source.to_string(),
                                line: order.parse::<usize>().map_err(|_| {
                                    "core projection: malformed law span line".to_string()
                                })?,
                            })
                        }
                    };
                    let mut iter = children.into_iter();
                    let guard = if has_guard {
                        Some(Box::new(iter.next().ok_or_else(|| {
                            "core projection: law missing guard".to_string()
                        })?))
                    } else {
                        None
                    };
                    let body = Box::new(
                        iter.next()
                            .ok_or_else(|| "core projection: law missing body".to_string())?,
                    );
                    if iter.next().is_some() {
                        return Err("core projection: law has trailing children".to_string());
                    }
                    Node::Law(Law {
                        quantifiers,
                        guard,
                        body,
                        modality,
                        interval,
                        span: law_span,
                    })
                }
                other => {
                    return Err(format!("core projection: unknown node kind `{other}`"));
                }
            };
            Ok(CoreIR { node, span })
        }
        build(&["core".to_string()], &nodes)
    }
}

fn interval_label(interval: &crate::syntax::Interval) -> String {
    let mut parts = vec![
        interval.start.source.to_string(),
        interval.start.order.to_string(),
    ];
    if let Some(end) = &interval.end {
        parts.push(end.source.to_string());
        parts.push(end.order.to_string());
    }
    encode_key(&parts)
}

fn parse_interval(label: &str) -> Result<crate::syntax::Interval, String> {
    let parts = decode_key(label)?;
    let start_order = parts
        .get(1)
        .and_then(|value| value.parse::<usize>().ok())
        .ok_or_else(|| format!("complex projection: malformed interval start `{label}`"))?;
    let start = crate::syntax::Span::at(
        parts
            .first()
            .cloned()
            .ok_or_else(|| "complex projection: empty interval".to_string())?,
        start_order,
    );
    match parts.len() {
        2 => Ok(crate::syntax::Interval::open(start)),
        4 => {
            let end_order = parts[3]
                .parse::<usize>()
                .map_err(|_| format!("complex projection: malformed interval end `{label}`"))?;
            Ok(crate::syntax::Interval::new(
                start,
                crate::syntax::Span::at(parts[2].clone(), end_order),
            ))
        }
        _ => Err(format!("complex projection: invalid interval `{label}`")),
    }
}

/// Project the Datalog complex facts and their intervals/spans/tiers.
pub fn project_complex(complex: &Complex, field: &mut Field) {
    for (index, (atom, support)) in complex.iter().enumerate() {
        let path = vec!["complex".to_string(), "fact".to_string(), index.to_string()];
        let mut cell = Cell::new(path.clone(), atom.key())
            .with_law("complex:fact")
            .with_tier(support.tier);
        cell.support.spans = support
            .spans
            .iter()
            .map(|span| CellSpan::new(span.source.to_string(), span.order))
            .collect();
        if atom.negated {
            cell = cell.with_polarity(Polarity::Negative);
        }
        field.observe(cell);
        let mut pred_path = path.clone();
        pred_path.push("pred".to_string());
        field.observe(
            Cell::new(pred_path, atom.pred.clone())
                .with_law("complex:fact")
                .with_contact(false),
        );
        for (at, arg) in atom.args.iter().enumerate() {
            let mut arg_path = path.clone();
            arg_path.push("arg".to_string());
            arg_path.push(at.to_string());
            field.observe(
                Cell::new(arg_path, arg.clone())
                    .with_law("complex:fact")
                    .with_contact(false),
            );
        }
        for (at, interval) in support.intervals.iter().enumerate() {
            let mut interval_path = path.clone();
            interval_path.push("interval".to_string());
            interval_path.push(at.to_string());
            field.observe(
                Cell::new(interval_path, interval_label(interval))
                    .with_law("complex:fact")
                    .with_contact(false)
                    .with_tier(support.tier),
            );
        }
    }
}

pub fn complex_field(complex: &Complex) -> Field {
    let mut field = Field::new();
    project_complex(complex, &mut field);
    field
}

impl FieldProjection for Complex {
    fn project_into(&self, field: &mut Field) {
        project_complex(self, field);
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("complex") {
                continue;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "complex projection: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let mut indices = BTreeSet::new();
        for path in cells.keys() {
            if path.get(1).map(String::as_str) == Some("fact")
                && let Some(index) = path.get(2)
            {
                indices.insert(
                    index
                        .parse::<usize>()
                        .map_err(|_| format!("complex projection: invalid fact index `{index}`"))?,
                );
            }
        }
        let mut complex = Complex::new();
        for index in 0..indices.len() {
            if !indices.contains(&index) {
                return Err(format!("complex projection: gap at fact index {index}"));
            }
            let path = vec!["complex".to_string(), "fact".to_string(), index.to_string()];
            let main = cells
                .get(&path)
                .ok_or_else(|| format!("complex projection: missing fact {index}"))?;
            let mut pred_path = path.clone();
            pred_path.push("pred".to_string());
            let pred = cells
                .get(&pred_path)
                .ok_or_else(|| format!("complex projection: fact {index} has no predicate"))?
                .label
                .clone();
            let mut args: BTreeMap<usize, String> = BTreeMap::new();
            for (cell_path, cell) in &cells {
                if cell_path.len() == 5 && cell_path[..3] == path[..] && cell_path[3] == "arg" {
                    let at = cell_path[4]
                        .parse::<usize>()
                        .map_err(|_| "complex projection: invalid argument index".to_string())?;
                    args.insert(at, cell.label.clone());
                }
            }
            let mut arg_values = Vec::new();
            for at in 0..args.len() {
                arg_values.push(
                    args.get(&at).cloned().ok_or_else(|| {
                        format!("complex projection: fact {index} missing arg {at}")
                    })?,
                );
            }
            let mut intervals: BTreeMap<usize, crate::syntax::Interval> = BTreeMap::new();
            for (cell_path, cell) in &cells {
                if cell_path.len() == 5 && cell_path[..3] == path[..] && cell_path[3] == "interval"
                {
                    let at = cell_path[4]
                        .parse::<usize>()
                        .map_err(|_| "complex projection: invalid interval index".to_string())?;
                    intervals.insert(at, parse_interval(&cell.label)?);
                }
            }
            let mut interval_values = Vec::new();
            for at in 0..intervals.len() {
                interval_values.push(intervals.get(&at).cloned().ok_or_else(|| {
                    format!("complex projection: fact {index} missing interval {at}")
                })?);
            }
            let spans: Vec<crate::syntax::Span> = main
                .support
                .spans
                .iter()
                .map(|span| crate::syntax::Span::at(span.source.clone(), span.line))
                .collect();
            let atom = GroundAtom {
                pred,
                args: arg_values,
                negated: main.polarity == Polarity::Negative,
            };
            complex.insert_support(
                atom,
                FactSupport {
                    tier: main.tier,
                    spans,
                    intervals: interval_values,
                },
            );
        }
        Ok(complex)
    }
}

fn proof_span(node: &crate::proof::ProofNode) -> &crate::syntax::Span {
    match &node.support {
        ProofSupport::Fact(span) => span,
        ProofSupport::Rule { span, .. } => span,
    }
}

fn proof_node_cell(node: &crate::proof::ProofNode, path: Vec<String>) -> Cell {
    let mut cell = Cell::new(path, node.atom.key())
        .with_law(if matches!(node.support, ProofSupport::Fact(_)) {
            "proof:fact"
        } else {
            "proof:rule"
        })
        .with_tier(node.tier);
    if node.atom.negated {
        cell = cell.with_polarity(Polarity::Negative);
    }
    let span = proof_span(node);
    cell.support
        .spans
        .push(CellSpan::new(span.source.to_string(), span.order));
    cell
}

/// Project the Datalog proof DAG nodes and rule premises.
pub fn project_proof(proof: &ProofGraph, field: &mut Field) {
    let base = proof.base;
    field.observe(
        Cell::new(
            vec!["proof".to_string(), "base".to_string()],
            base.to_string(),
        )
        .with_law("proof:meta")
        .with_contact(false),
    );
    let main_cells: Vec<Cell> = proof
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| {
            proof_node_cell(
                node,
                vec!["proof".to_string(), "node".to_string(), index.to_string()],
            )
        })
        .collect();
    let main_keys: Vec<String> = main_cells.iter().map(Cell::key).collect();
    for (index, node) in proof.nodes.iter().enumerate() {
        let path = vec!["proof".to_string(), "node".to_string(), index.to_string()];
        match &node.support {
            ProofSupport::Fact(_) => {
                field.observe(main_cells[index].clone());
            }
            ProofSupport::Rule { premises, .. } => {
                let premise_keys: Vec<String> = premises
                    .iter()
                    .filter_map(|premise| premise.checked_sub(base))
                    .filter_map(|local| main_keys.get(local).cloned())
                    .collect();
                field.enfold("proof:rule", premise_keys, main_cells[index].clone());
            }
        }
        let mut pred_path = path.clone();
        pred_path.push("pred".to_string());
        field.observe(
            Cell::new(pred_path, node.atom.pred.clone())
                .with_law("proof:meta")
                .with_contact(false),
        );
        for (at, arg) in node.atom.args.iter().enumerate() {
            let mut arg_path = path.clone();
            arg_path.push("arg".to_string());
            arg_path.push(at.to_string());
            field.observe(
                Cell::new(arg_path, arg.clone())
                    .with_law("proof:meta")
                    .with_contact(false),
            );
        }
        let mut interval_path = path.clone();
        interval_path.push("interval".to_string());
        field.observe(
            Cell::new(interval_path, interval_label(&node.interval))
                .with_law("proof:meta")
                .with_contact(false),
        );
        let mut support_path = path.clone();
        support_path.push("support".to_string());
        match &node.support {
            ProofSupport::Fact(_) => {
                field.observe(
                    Cell::new(support_path, "fact")
                        .with_law("proof:meta")
                        .with_contact(false),
                );
            }
            ProofSupport::Rule { rule, premises, .. } => {
                field.observe(
                    Cell::new(support_path, "rule")
                        .with_law("proof:meta")
                        .with_contact(false),
                );
                let mut rule_path = path.clone();
                rule_path.push("rule".to_string());
                field.observe(
                    Cell::new(rule_path, rule.to_string())
                        .with_law("proof:meta")
                        .with_contact(false),
                );
                for (at, premise) in premises.iter().enumerate() {
                    let mut premise_path = path.clone();
                    premise_path.push("premise".to_string());
                    premise_path.push(at.to_string());
                    field.observe(
                        Cell::new(premise_path, premise.to_string())
                            .with_law("proof:meta")
                            .with_contact(false),
                    );
                }
            }
        }
    }
}

pub fn proof_field(proof: &ProofGraph) -> Field {
    let mut field = Field::new();
    project_proof(proof, &mut field);
    field
}

impl FieldProjection for ProofGraph {
    fn project_into(&self, field: &mut Field) {
        project_proof(self, field);
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        let mut base = 0usize;
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("proof") {
                continue;
            }
            if cell.path == ["proof", "base"] {
                base = cell
                    .label
                    .parse::<usize>()
                    .map_err(|_| "proof projection: invalid base".to_string())?;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "proof projection: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let mut indices = BTreeSet::new();
        for path in cells.keys() {
            if path.get(1).map(String::as_str) == Some("node")
                && let Some(index) = path.get(2)
            {
                indices.insert(
                    index
                        .parse::<usize>()
                        .map_err(|_| format!("proof projection: invalid node index `{index}`"))?,
                );
            }
        }
        let mut graph = ProofGraph::with_base(base);
        for index in 0..indices.len() {
            if !indices.contains(&index) {
                return Err(format!("proof projection: gap at node index {index}"));
            }
            let path = vec!["proof".to_string(), "node".to_string(), index.to_string()];
            let main = cells
                .get(&path)
                .ok_or_else(|| format!("proof projection: missing node {index}"))?;
            let sub = |name: &str| -> Option<&str> {
                let mut key = path.clone();
                key.push(name.to_string());
                cells.get(&key).map(|cell| cell.label.as_str())
            };
            let pred = sub("pred")
                .ok_or_else(|| format!("proof projection: node {index} missing predicate"))?
                .to_string();
            let mut args: BTreeMap<usize, String> = BTreeMap::new();
            for (cell_path, cell) in &cells {
                if cell_path.len() == 5 && cell_path[..3] == path[..] && cell_path[3] == "arg" {
                    let at = cell_path[4]
                        .parse::<usize>()
                        .map_err(|_| "proof projection: invalid arg index".to_string())?;
                    args.insert(at, cell.label.clone());
                }
            }
            let mut arg_values = Vec::new();
            for at in 0..args.len() {
                arg_values.push(
                    args.get(&at).cloned().ok_or_else(|| {
                        format!("proof projection: node {index} missing arg {at}")
                    })?,
                );
            }
            let atom = GroundAtom {
                pred,
                args: arg_values,
                negated: main.polarity == Polarity::Negative,
            };
            let interval = parse_interval(
                sub("interval")
                    .ok_or_else(|| format!("proof projection: node {index} missing interval"))?,
            )?;
            let span = main
                .support
                .spans
                .first()
                .map(|span| crate::syntax::Span::at(span.source.clone(), span.line))
                .ok_or_else(|| format!("proof projection: node {index} missing span"))?;
            let kind = sub("support")
                .ok_or_else(|| format!("proof projection: node {index} missing support kind"))?;
            let id = match kind {
                "fact" => graph.add_fact(atom, span, interval, main.tier),
                "rule" => {
                    let rule = sub("rule")
                        .and_then(|value| value.parse::<usize>().ok())
                        .ok_or_else(|| format!("proof projection: node {index} invalid rule"))?;
                    let mut premises: BTreeMap<usize, usize> = BTreeMap::new();
                    for (cell_path, cell) in &cells {
                        if cell_path.len() == 5
                            && cell_path[..3] == path[..]
                            && cell_path[3] == "premise"
                        {
                            let at = cell_path[4].parse::<usize>().map_err(|_| {
                                "proof projection: invalid premise index".to_string()
                            })?;
                            premises.insert(
                                at,
                                cell.label.parse::<usize>().map_err(|_| {
                                    "proof projection: invalid premise id".to_string()
                                })?,
                            );
                        }
                    }
                    let mut premise_ids = Vec::new();
                    for at in 0..premises.len() {
                        premise_ids.push(premises.get(&at).copied().ok_or_else(|| {
                            format!("proof projection: node {index} missing premise {at}")
                        })?);
                    }
                    graph.add_rule(atom, rule, premise_ids, span, interval, main.tier)
                }
                other => {
                    return Err(format!("proof projection: unknown support kind `{other}`"));
                }
            };
            if id != base + index {
                return Err(format!(
                    "proof projection: node {index} rebuilt at id {id}, expected {}",
                    base + index
                ));
            }
        }
        Ok(graph)
    }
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
    fn spec_round_trips_through_field_and_refuses_after_cascade_retraction() {
        let spec = Spec {
            claim: "if the lamp is on the door is open".to_string(),
            effects: vec![
                Effect {
                    kind: "guard",
                    subject: "lamp".to_string(),
                    relation: "is".to_string(),
                    object: "on".to_string(),
                    declaration: String::new(),
                    form: "flat".to_string(),
                    binders: String::new(),
                    span: crate::spec::Span {
                        source: "doc.md".to_string(),
                        line: 4,
                    },
                },
                Effect {
                    kind: "predicate",
                    subject: "door".to_string(),
                    relation: "is".to_string(),
                    object: "open".to_string(),
                    declaration: "let".to_string(),
                    form: "braced".to_string(),
                    binders: "x".to_string(),
                    span: crate::spec::Span {
                        source: "doc.md".to_string(),
                        line: 7,
                    },
                },
            ],
        };
        assert_eq!(spec.replayed(), Ok(spec.clone()));
        let field = spec_field(&spec);
        let claim_key = field
            .cells()
            .find(|(_, cell)| cell.path == ["spec", "claim"])
            .map(|(key, _)| key.clone())
            .expect("claim cell");
        let mut retracted = field.clone();
        let removed = retracted.retract_cascade(&claim_key, "claim falsified");
        assert!(!removed.is_empty());
        assert!(Spec::from_field(&retracted).is_err());
    }

    #[test]
    fn core_round_trips_all_eight_primitives_with_spans_and_law_metadata() {
        let span = |line| crate::spec::Span {
            source: "src/lib.rs".to_string(),
            line,
        };
        let nested = CoreIR {
            node: Node::Fold(Fold {
                init: Some(Box::new(CoreIR {
                    node: Node::Atom(CoreAtom::Lit("0".to_string())),
                    span: Some(span(2)),
                })),
                source: Box::new(CoreIR::place("items")),
                step: "sum".to_string(),
                params: vec![CoreIR::var("x")],
                guard: Some(Box::new(CoreIR::lit("x > 0"))),
            }),
            span: Some(span(3)),
        };
        let law = CoreIR {
            node: Node::Law(Law {
                quantifiers: vec!["all".to_string(), "the".to_string()],
                guard: Some(Box::new(CoreIR::lit("n > 0"))),
                body: Box::new(CoreIR::app("returns", vec![CoreIR::lit("1")])),
                modality: "must".to_string(),
                interval: Some((2, 9)),
                span: Some(span(5)),
            }),
            span: None,
        };
        let core = CoreIR {
            node: Node::Seq(vec![
                CoreIR::app("f", vec![CoreIR::lit("a"), nested]),
                CoreIR {
                    node: Node::Let {
                        name: "x".to_string(),
                        value: Box::new(CoreIR::lit("1")),
                        body: Box::new(CoreIR {
                            node: Node::Branch {
                                guard: Box::new(CoreIR::var("x")),
                                then: Box::new(CoreIR::lit("yes")),
                                other: Box::new(CoreIR::lit("no")),
                            },
                            span: Some(span(6)),
                        }),
                    },
                    span: Some(span(4)),
                },
                CoreIR {
                    node: Node::Loop(Loop {
                        header: Box::new(CoreIR::lit("while")),
                        body: Box::new(CoreIR::lit("step")),
                        completion: Some(Box::new(CoreIR::lit("done"))),
                    }),
                    span: Some(span(7)),
                },
                law,
            ]),
            span: Some(span(1)),
        };
        assert_eq!(core.replayed(), Ok(core.clone()));
    }

    #[test]
    fn complex_round_trips_facts_support_intervals_and_polarity() {
        let mut complex = Complex::new();
        let start = Span::at("doc.md", 1);
        let end = Span::at("doc.md", 3);
        complex.insert(
            GroundAtom::new("cat", vec!["tom".to_string()]),
            Tier::Observed,
            start.clone(),
            Interval::new(start.clone(), end.clone()),
        );
        complex.insert(
            GroundAtom::new("cat", vec!["tom".to_string()]),
            Tier::Inferred,
            Span::at("doc.md", 2),
            Interval::open(Span::at("doc.md", 2)),
        );
        complex.insert(
            GroundAtom {
                pred: "cat".to_string(),
                args: vec!["tom".to_string()],
                negated: true,
            },
            Tier::Hypothetical,
            Span::at("doc.md", 4),
            Interval::open(Span::at("doc.md", 4)),
        );
        assert_eq!(
            complex.replayed().map(|rebuilt| {
                rebuilt
                    .iter()
                    .map(|(atom, support)| (atom.clone(), support.clone()))
                    .collect::<Vec<_>>()
            }),
            Ok(complex
                .iter()
                .map(|(atom, support)| (atom.clone(), support.clone()))
                .collect::<Vec<_>>())
        );
    }

    #[test]
    fn proof_graph_round_trips_nodes_supports_intervals_and_roots() {
        let mut proof = ProofGraph::new();
        let span = Span::at("doc.md", 1);
        let first = proof.add_fact(
            GroundAtom::new("smart", vec!["anne".to_string()]),
            span.clone(),
            Interval::open(span.clone()),
            Tier::Observed,
        );
        let second = proof.add_fact(
            GroundAtom::new("animal", vec!["anne".to_string()]),
            span.clone(),
            Interval::open(span.clone()),
            Tier::Observed,
        );
        let _ = proof.add_rule(
            GroundAtom::new("clever", vec!["anne".to_string()]),
            0,
            vec![first, second],
            span.clone(),
            Interval::open(span),
            Tier::Inferred,
        );
        let rebuilt = proof.replayed().expect("proof replay");
        assert_eq!(format!("{proof:?}"), format!("{rebuilt:?}"));
        assert_eq!(proof.len(), rebuilt.len());
        assert_eq!(proof.roots.len(), rebuilt.roots.len());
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
