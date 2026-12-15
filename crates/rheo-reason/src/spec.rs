//! One specification representation for code and prose mechanisms.
//!
//! A `Spec` is an observed claim plus an ordered effect sequence, each effect
//! carrying a span. Code projects its evaluated trace into assignments; prose
//! mechanisms project their guards and actions. Comparing two `Spec`s is the
//! contract/body judgment in both directions: it decides *satisfies*,
//! *violates* with the differing field, or *refuses* when the mechanism is not
//! in the declared lexicon.

use std::collections::BTreeMap;

use crate::code_eval::{FnDef, Value, evaluate_with};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub source: String,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    /// `assign`, `guard`, `action`, `predicate`, or `period`.
    pub kind: &'static str,
    pub subject: String,
    pub relation: String,
    pub object: String,
    /// A binding's declared keyword: let, const, var, mut, or empty. Its own
    /// field because the keyword belongs to the declaration and the name to
    /// the binding; sharing a slot is what broke the Rust round trip.
    pub declaration: String,
    /// The shape the source gave the construct: empty, `flat`, `braced`, or
    /// `else_if` for a chained arm. One field for one question, so no language
    /// has to invent a word for it.
    pub form: String,
    /// A reduction's binder pair, `accumulator and element`, when the sentence
    /// states one (`with binders `sum` and `x``). Empty for every other clause
    /// and for a reduction whose language has no binders. The pair is a source
    /// fact, so a writer that must name a closure uses it instead of inventing
    /// a name (rule 16).
    pub binders: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub claim: String,
    pub effects: Vec<Effect>,
}

impl Spec {
    /// The claim's identity without a citation: the ordered effects, with
    /// every source-shape field and no span. The claim sentence is provenance,
    /// not identity; a prose claim and a code body's own sentence are the same
    /// operation when their effect sequences are. A spec with no effects is
    /// identified by its claim, so two bare claims cannot collide.
    pub fn key(&self) -> String {
        if self.effects.is_empty() {
            return format!("claim:{}", self.claim);
        }
        self.effects
            .iter()
            .map(|effect| {
                format!(
                    "{}|{}|{}|{}|{}|{}|{}",
                    effect.kind,
                    effect.subject,
                    effect.relation,
                    effect.object,
                    effect.declaration,
                    effect.form,
                    effect.binders
                )
            })
            .collect::<Vec<_>>()
            .join(";")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Satisfies,
    Violates(String),
    Refuses(String),
}

/// Project a code body's evaluated trace onto the shared effects.
pub fn project_code(
    label: &str,
    body: &str,
    args: &[(&str, Value)],
    consts: &BTreeMap<String, Value>,
    functions: &BTreeMap<String, FnDef>,
) -> Result<Spec, String> {
    let outcome = evaluate_with(body, args, consts, functions)?;
    let effects = outcome
        .steps
        .iter()
        .map(|step| Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "assign",
            subject: step.name.clone(),
            relation: "=".to_string(),
            object: step.value.clone(),
            span: Span {
                source: label.to_string(),
                line: step.line,
            },
        })
        .collect();
    Ok(Spec {
        claim: format!("result = {}", outcome.value.display()),
        effects,
    })
}

/// Project a prose mechanism sentence onto the shared effects. The lexicon is
/// declared; a sentence outside it refuses rather than guessing.
/// Whether a sentence opens with a backticked name and a statement cue *and*
/// is a long clause run. A short sentence may be a value in another law; a
/// long run that the clause grammar declined must not be reinterpreted.
/// `returns whether any|all <p> in <xs> satisfies|satisfy <c>`: the clause's own
/// fields, with or without the sentence's owner. One law; the adapters spell
/// the call.
pub(crate) fn quantify_clause(text: &str) -> Option<(bool, String, String, String)> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns whether ")?;
    let (any, rest) = match rest.strip_prefix("any ") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix("all ")?),
    };
    // `harmonize` unwraps a one-letter fence, so the writer's own
    // `any x in `xs`` must read as well as `any `x` in `xs``. A bare
    // identifier is the pattern; any other bare word is a refusal.
    let (pattern, rest) = match take_fenced(rest) {
        Some(pair) => pair,
        None => {
            let end = rest.find(char::is_whitespace)?;
            let word = &rest[..end];
            if word.is_empty() || !word.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
                return None;
            }
            (word.to_string(), rest[end..].trim_start())
        }
    };
    let rest = rest.trim_start().strip_prefix("in ")?;
    let (iter, rest) = take_fenced(rest)?;
    let rest = rest
        .trim_start()
        .strip_prefix("satisfies ")
        .or_else(|| rest.trim_start().strip_prefix("satisfy "))?;
    let (condition, tail) = take_fenced(rest)?;
    if !tail.trim().trim_end_matches('.').trim().is_empty() {
        return None;
    }
    Some((any, pattern, iter, condition))
}

/// A quantified sentence: the name, then "returns whether any/all <pattern>
/// in <iter> satisfies <condition>". The same node is `all`; `any` and
/// `all` differ only in the empty case.
fn quantify_spec(text: &str, span: &Span) -> Option<Spec> {
    let text = text.trim();
    let (any, pattern, iter, condition) = quantify_clause(text)?;
    Some(Spec {
        claim: text.to_string(),
        effects: vec![Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: if any { "any" } else { "all" },
            subject: pattern,
            relation: iter,
            object: condition,
            span: span.clone(),
        }],
    })
}

/// A leading fenced span and the text after it.
fn take_fenced(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let after = text.strip_prefix('`')?;
    let close = after.find('`')?;
    let inner = after[..close].trim();
    (!inner.is_empty()).then(|| (inner.to_string(), &after[close + 1..]))
}

fn opens_statement(text: &str) -> bool {
    if text.matches(';').count() < 5 {
        return false;
    }
    let text = text.trim_start();
    let Some(after) = text.strip_prefix('`') else {
        return false;
    };
    let Some(close) = after.find('`') else {
        return false;
    };
    let rest = after[close + 1..].trim_start();
    [
        "binds ",
        "when ",
        "then ",
        "for each ",
        "loop [",
        "dispatch ",
    ]
    .iter()
    .any(|cue| rest.starts_with(cue))
}

/// The clause composer states a declaration that follows a control block as a
/// value (`returns `let x = v``); a declaration is a binding, so the reader
/// reads it back as one. The writer then keeps the statement and its tail.
fn rebind_declarations(effects: &mut [Effect]) {
    for effect in effects.iter_mut() {
        if effect.kind != "return" {
            continue;
        }
        let Some((name, value)) = effect
            .object
            .trim()
            .strip_prefix("let ")
            .and_then(|binding| binding.split_once(" = "))
        else {
            continue;
        };
        effect.kind = "bind";
        effect.subject = name.trim().to_string();
        effect.relation = value.trim().to_string();
        effect.object = "let".to_string();
    }
}

pub fn project_prose(label: &str, text: &str) -> Result<Spec, String> {
    // A reduction states its binder pair as a suffix. It is stripped here, one
    // place, so every reduction parser (whole body, map+reduce, filter+map+
    // reduce, a sequence tail) reads a clean collection; the pair is attached
    // to the reduce effect it produced.
    let (text, binders) = match crate::prose::rsplit_outside_fences(text, " with binders ") {
        Some((head, tail)) => match binder_pair(tail) {
            Some(pair) => (head, Some(pair)),
            None => (text, None),
        },
        None => (text, None),
    };
    let mut spec = project_sentence(label, text)?;
    if let Some((accumulator, element)) = binders {
        let pair = format!("{accumulator} and {element}");
        for effect in &mut spec.effects {
            if effect.kind == "reduce" {
                effect.binders = pair.clone();
            }
        }
    }
    Ok(spec)
}

/// A composed spec: several clauses about one subject, projected as one
/// conjunction. Each clause keeps its own span and laws; composition adds
/// no law the clauses do not state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedSpec {
    pub subject: String,
    pub clauses: Vec<Spec>,
}

/// Split a spec text into sentences: a `.` ends a sentence when the next
/// character is whitespace or the end; a `.` between digits (a decimal)
/// never does.
pub fn spec_sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut sentences = Vec::new();
    let mut current = String::new();
    for (index, ch) in chars.iter().enumerate() {
        current.push(*ch);
        if *ch != '.' {
            continue;
        }
        let between_digits = index > 0
            && chars[index - 1].is_ascii_digit()
            && chars.get(index + 1).is_some_and(|next| next.is_ascii_digit());
        let boundary = !between_digits
            && chars.get(index + 1).is_none_or(|next| next.is_whitespace());
        if boundary {
            let sentence = current.trim().to_string();
            if !sentence.is_empty() {
                sentences.push(sentence);
            }
            current.clear();
        }
    }
    let tail = current.trim().to_string();
    if !tail.is_empty() {
        sentences.push(tail);
    }
    sentences
}

/// The subject of a main clause: the tokens before its first verb, articles
/// stripped. `None` for a fragment main (no verb, or verb-first).
pub fn clause_subject(main: &str, is_verb: &dyn Fn(&str) -> bool) -> Option<String> {
    let tokens: Vec<&str> = main.split_whitespace().collect();
    let vpos = tokens.iter().position(|token| {
        let bare = token
            .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        !bare.is_empty() && (auxiliary(&bare) || is_verb_form(&bare, is_verb))
    })?;
    if vpos == 0 {
        return None;
    }
    let subject = tokens[..vpos]
        .iter()
        .filter(|token| {
            !matches!(
                token.to_ascii_lowercase().as_str(),
                "the" | "a" | "an"
            )
        })
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    (!subject.is_empty()).then_some(subject)
}

/// The boolean-state naming law: a guard-only clause (a condition with no
/// action) names its predicate method from the shared subject, the guard's
/// subject, and the guard's relation word — `compiler_cache_absent`,
/// `compiler_pressure_below`. One name law for every adapter.
pub fn guard_clause_name(subject: &str, guard: &Effect) -> String {
    let relation = match guard.relation.as_str() {
        "absent" => "absent".to_string(),
        "present" => "present".to_string(),
        "lt" => "below".to_string(),
        "gt" => "above".to_string(),
        "le" => "at_most".to_string(),
        "ge" => "at_least".to_string(),
        "eq" => "equal".to_string(),
        "ne" => "not_equal".to_string(),
        other => ident(other),
    };
    format!(
        "{}_{}_{}",
        ident(subject),
        ident(&guard.subject),
        relation
    )
}

/// One literal in a device plan's test vectors.
#[derive(Debug, Clone, PartialEq)]
pub enum PlanLit {
    Bool(bool),
    Int(i64),
    Str(String),
}

/// The body shape a device clause spells, language-neutrally. Adapters
/// render it; the decision (which shape, which name, which test vectors)
/// is made once here.
#[derive(Debug, Clone, PartialEq)]
pub enum DeviceBody {
    /// `return <expr>` where expr is a bare name.
    Identity(String),
    /// `return !<expr>`.
    Negated(String),
    /// `return <lhs> <op> <rhs>`.
    Compare {
        lhs: String,
        op: String,
        rhs: String,
    },
    /// Return `value` when the subject condition holds, else `""`.
    ReportIf {
        subject: String,
        negated: bool,
        value: String,
    },
    ConstBool(bool),
    ConstStr(String),
}

/// The engine's device-clause plan: name, typed params, body shape, and
/// the test vectors that kill its mutants. One decision site for every
/// adapter (the boolean-state naming law included).
#[derive(Debug, Clone, PartialEq)]
pub struct DevicePlan {
    pub name: String,
    /// (param name, kind word: "bool" | "int")
    pub params: Vec<(String, &'static str)>,
    pub body: DeviceBody,
    /// (inputs, expected) pairs the generated tests assert.
    pub asserts: Vec<(Vec<PlanLit>, PlanLit)>,
    /// Period seconds when the clause carries one (the adapter seats the
    /// `{name}_period` function).
    pub period: Option<u32>,
}

fn plan_threshold_asserts(
    operator: &str,
    threshold: Option<i64>,
) -> Vec<(Vec<PlanLit>, PlanLit)> {
    match threshold {
        Some(t) => {
            let (input, other) = match operator {
                "<" => (t - 1, t + 1),
                ">" => (t + 1, t - 1),
                "!=" => (t + 1, t),
                _ => (t, t + 1),
            };
            vec![
                (vec![PlanLit::Int(input)], PlanLit::Bool(true)),
                (vec![PlanLit::Int(other)], PlanLit::Bool(false)),
            ]
        }
        None => {
            let (first, second, expected, miss) = match operator {
                "<" => (9, 10, true, (11, 10)),
                "<=" => (10, 10, true, (11, 10)),
                ">" => (9, 10, false, (11, 10)),
                ">=" => (10, 10, true, (11, 10)),
                "!=" => (9, 10, true, (10, 10)),
                _ => (10, 10, true, (11, 10)),
            };
            vec![
                (
                    vec![PlanLit::Int(first), PlanLit::Int(second)],
                    PlanLit::Bool(expected),
                ),
                (
                    vec![PlanLit::Int(miss.0), PlanLit::Int(miss.1)],
                    PlanLit::Bool(!expected),
                ),
            ]
        }
    }
}

/// Plan one device clause (guard/action/period effects) for spelling by an
/// adapter. `subject` is the composed spec's shared subject. Errors name
/// the clause shape that refuses.
pub fn device_clause_plan(spec: &Spec, subject: &str) -> Result<DevicePlan, String> {
    let period = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "period")
        .map(|effect| {
            effect
                .object
                .trim_end_matches('s')
                .parse::<u32>()
                .map_err(|_| "bad period".to_string())
        })
        .transpose()?;
    let guard = spec.effects.iter().find(|effect| effect.kind == "guard");
    let action = spec.effects.iter().find(|effect| effect.kind == "action");
    let finish = |name: String,
                  params: Vec<(String, &'static str)>,
                  body: DeviceBody,
                  asserts: Vec<(Vec<PlanLit>, PlanLit)>| {
        Ok(DevicePlan {
            name,
            params,
            body,
            asserts,
            period,
        })
    };
    if let Some(action) = action {
        let target = ident(&action.subject);
        let positive = action.object == "true";
        let mut name = format!("{target}_{}", state_name(&action.relation, positive));
        if let Some(guard) = guard
            && matches!(guard.relation.as_str(), "absent" | "present")
        {
            let thing = ident(&guard.subject);
            let present = guard.relation == "present";
            let params = vec![(thing.clone(), "bool")];
            if let Some(error) = action.relation.strip_prefix("report ") {
                let error = error.replace('"', "").trim().to_string();
                name = format!("{target}__{}", ident(&action.relation));
                let (input, other) = if present { (true, false) } else { (false, true) };
                return finish(
                    name,
                    params,
                    DeviceBody::ReportIf {
                        subject: thing.clone(),
                        negated: !present,
                        value: error.clone(),
                    },
                    vec![
                        (vec![PlanLit::Bool(input)], PlanLit::Str(error)),
                        (vec![PlanLit::Bool(other)], PlanLit::Str(String::new())),
                    ],
                );
            }
            name = format!("{target}_{}", ident(&action.relation));
            let (body, asserts) = if present {
                (
                    DeviceBody::Identity(thing.clone()),
                    vec![
                        (vec![PlanLit::Bool(true)], PlanLit::Bool(true)),
                        (vec![PlanLit::Bool(false)], PlanLit::Bool(false)),
                    ],
                )
            } else {
                (
                    DeviceBody::Negated(thing.clone()),
                    vec![
                        (vec![PlanLit::Bool(false)], PlanLit::Bool(true)),
                        (vec![PlanLit::Bool(true)], PlanLit::Bool(false)),
                    ],
                )
            };
            return finish(name, params, body, asserts);
        }
        if let Some(guard) = guard {
            let operator = guard_operator(guard)
                .ok_or_else(|| format!("unsupported guard relation `{}`", guard.relation))?;
            let gsubject = ident(&guard.subject);
            if bridge_relation(&action.relation) {
                name = format!("{target}__{}", ident(&action.relation));
            }
            if let Ok(threshold) = guard.object.parse::<i64>() {
                return finish(
                    name,
                    vec![(gsubject.clone(), "int")],
                    DeviceBody::Compare {
                        lhs: gsubject,
                        op: operator.to_string(),
                        rhs: threshold.to_string(),
                    },
                    plan_threshold_asserts(operator, Some(threshold)),
                );
            }
            let object = ident(&guard.object);
            return finish(
                name,
                vec![(gsubject.clone(), "int"), (object.clone(), "int")],
                DeviceBody::Compare {
                    lhs: gsubject,
                    op: operator.to_string(),
                    rhs: object,
                },
                plan_threshold_asserts(operator, None),
            );
        }
        return finish(
            name.clone(),
            Vec::new(),
            match action.relation.as_str() {
                "on" | "open" | "run" => DeviceBody::ConstBool(true),
                relation => DeviceBody::ConstStr(relation.replace('"', "")),
            },
            vec![match action.relation.as_str() {
                "on" | "open" | "run" => (vec![], PlanLit::Bool(true)),
                relation => (
                    vec![],
                    PlanLit::Str(relation.replace('"', "")),
                ),
            }],
        );
    }
    // Boolean-state naming law: a guard-only clause states a predicate.
    let guard = guard.ok_or_else(|| "no action to synthesize".to_string())?;
    if spec.effects.iter().filter(|effect| effect.kind == "guard").count() > 1 {
        return Err("multiple guards carry no single predicate".to_string());
    }
    let name = guard_clause_name(subject, guard);
    if matches!(guard.relation.as_str(), "absent" | "present") {
        let thing = ident(&guard.subject);
        let present = guard.relation == "present";
        let (body, asserts) = if present {
            (
                DeviceBody::Identity(thing.clone()),
                vec![
                    (vec![PlanLit::Bool(true)], PlanLit::Bool(true)),
                    (vec![PlanLit::Bool(false)], PlanLit::Bool(false)),
                ],
            )
        } else {
            (
                DeviceBody::Negated(thing.clone()),
                vec![
                    (vec![PlanLit::Bool(false)], PlanLit::Bool(true)),
                    (vec![PlanLit::Bool(true)], PlanLit::Bool(false)),
                ],
            )
        };
        return finish(name, vec![(thing, "bool")], body, asserts);
    }
    let operator = guard_operator(guard)
        .ok_or_else(|| format!("unsupported guard relation `{}`", guard.relation))?;
    let gsubject = ident(&guard.subject);
    if let Ok(threshold) = guard.object.parse::<i64>() {
        finish(
            name,
            vec![(gsubject.clone(), "int")],
            DeviceBody::Compare {
                lhs: gsubject,
                op: operator.to_string(),
                rhs: threshold.to_string(),
            },
            plan_threshold_asserts(operator, Some(threshold)),
        )
    } else {
        let object = ident(&guard.object);
        finish(
            name,
            vec![(gsubject.clone(), "int"), (object.clone(), "int")],
            DeviceBody::Compare {
                lhs: gsubject,
                op: operator.to_string(),
                rhs: object,
            },
            plan_threshold_asserts(operator, None),
        )
    }
}

/// Project a multi-sentence spec as one conjunction over a shared subject.
/// Every clause must project through the one clause law and carry only the
/// composable device shapes (`guard`/`action`/`period`); an action clause
/// names the subject, a guard-only clause takes it from its sentence's main
/// clause (the boolean-state naming law). A clause that does not compose,
/// or that changes the subject, refuses the whole composition by name. One
/// clause is not a composition.
pub fn project_composed(label: &str, text: &str) -> Result<ComposedSpec, String> {
    project_composed_with_verbs(label, text, &|_| false)
}

/// `project_composed` with the lexicon's verb forms, so guard-only clauses
/// can recover their subject. Without a verb selector those clauses refuse
/// by name (no action, no subject) — the pre-existing boundary.
pub fn project_composed_with_verbs(
    label: &str,
    text: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Result<ComposedSpec, String> {
    let sentences = spec_sentences(text);
    if sentences.len() < 2 {
        return Err(format!(
            "a composed spec needs at least two clauses, found {}",
            sentences.len()
        ));
    }
    let mut subject: Option<String> = None;
    let mut clauses = Vec::new();
    for (index, sentence) in sentences.iter().enumerate() {
        let spec = project_prose(label, sentence)
            .map_err(|error| format!("clause {} (`{sentence}`): {error}", index + 1))?;
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        let guard_only = kinds.iter().all(|kind| *kind == "guard");
        if !kinds
            .iter()
            .all(|kind| matches!(*kind, "guard" | "action" | "period"))
            || (!kinds.contains(&"action") && !guard_only)
        {
            return Err(format!(
                "clause {} (`{sentence}`) is not composable: effects {kinds:?}",
                index + 1
            ));
        }
        let action_subject = if guard_only {
            // Boolean-state naming: the subject is the sentence main
            // clause's subject, recovered by decomposition.
            let ext = extract_guard_sentence(sentence, is_verb).ok_or_else(|| {
                format!(
                    "clause {} (`{sentence}`) is not composable: guard-only clause with no extractable subject",
                    index + 1
                )
            })?;
            let subject = clause_subject(&ext.main, is_verb).ok_or_else(|| {
                format!(
                    "clause {} (`{sentence}`) is not composable: guard-only clause with no extractable subject",
                    index + 1
                )
            })?;
            ident(&subject)
        } else {
            ident(
                &spec
                    .effects
                    .iter()
                    .find(|effect| effect.kind == "action")
                    .map(|effect| effect.subject.clone())
                    .unwrap_or_default(),
            )
        };
        match &subject {
            None => subject = Some(action_subject),
            Some(existing) if *existing != action_subject => {
                return Err(format!(
                    "clause {} changes the subject from `{existing}` to `{action_subject}`",
                    index + 1
                ));
            }
            Some(_) => {}
        }
        clauses.push(spec);
    }
    Ok(ComposedSpec {
        subject: subject.unwrap_or_default(),
        clauses,
    })
}

/// The two identifiers of a `with binders `A` and `B`` tail.
fn binder_pair(tail: &str) -> Option<(String, String)> {
    let (accumulator, rest) = tail.split_once("` and `")?;
    let accumulator = accumulator.trim().trim_start_matches('`').trim();
    let element = rest
        .trim()
        .trim_end_matches(['.', ',', ';'])
        .trim_matches('`')
        .trim();
    (plain_ident(accumulator) && plain_ident(element))
        .then(|| (accumulator.to_string(), element.to_string()))
}

/// `returns the trimmed `X`, keeping the two-segment form and otherwise the
/// last path segment`: a normalized path name. One mechanism: trim, split on
/// the path separators, keep both segments when exactly two are non-empty,
/// else the last.
fn path_tail_clause(text: &str) -> Option<String> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns the trimmed ")?;
    let (source, tail) =
        rest.split_once(", keeping the two-segment form and otherwise the last path segment")?;
    if !tail.trim().is_empty() {
        return None;
    }
    let source = unfence_span(source);
    (!source.is_empty()).then_some(source)
}

/// `writes the decimal digits of `V` backwards into `O``: a side effect; the
/// function returns nothing. The caller owns the pointer and its capacity.
fn write_backwards_clause(text: &str) -> Option<(String, String)> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("writes the decimal digits of ")?;
    let (value, rest) = rest.split_once(" backwards into ")?;
    let value = unfence_span(value);
    let out = unfence_span(rest);
    if value.is_empty() || out.is_empty() {
        return None;
    }
    Some((value, out))
}

/// `returns the string formed by the bytes of `X`, or the UTF-8 error`: a
/// safe byte slice to text conversion. The UTF-8 check is the error arm.
fn utf8_slice_clause(text: &str) -> Option<String> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns the string formed by the bytes of ")?;
    let (source, tail) = rest.split_once(", or the UTF-8 error")?;
    if !tail.trim().is_empty() {
        return None;
    }
    let source = unfence_span(source);
    (!source.is_empty()).then_some(source)
}

/// `returns an empty `T``: the type's `Default`. The noun is a type name; a
/// constructor of the type's own would recurse and is guarded in the adapter.
fn empty_default_clause(text: &str) -> Option<String> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns an empty ")?;
    let ty = unfence_span(rest);
    if ty.is_empty() || !plain_ident(&ty) {
        return None;
    }
    Some(ty)
}

/// `returns the key-value pairs of the parsed `X`, or an empty array when the
/// JSON is invalid`: a parse, an object shape check, and a default.
fn json_pairs_clause(text: &str) -> Option<String> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns the key-value pairs of the parsed ")?;
    let (source, tail) = rest.split_once(", or an empty array when the JSON is invalid")?;
    if !tail.trim().is_empty() {
        return None;
    }
    let source = unfence_span(source);
    (!source.is_empty()).then_some(source)
}

/// `returns `V1` when it is not `"X1"`, `V2` when it is not `"X2"`, joined
/// with a comma`: guarded values, filtered for presence and joined. One list,
/// one separator.
fn guarded_join_clause(text: &str) -> Option<(Vec<(String, String)>, String)> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns ")?;
    let (terms, separator) = crate::prose::rsplit_outside_fences(rest, ", joined with ")?;
    let separator = match separator.trim() {
        "a comma" => "\",\"".to_string(),
        "a semicolon" => "\";\"".to_string(),
        other => {
            let other = unfence_span(other);
            if other.is_empty() {
                return None;
            }
            other
        }
    };
    let mut pairs = Vec::new();
    let mut cursor = terms;
    while !cursor.trim().is_empty() {
        let (term, next) = match crate::prose::split_outside_fences(cursor, ", ") {
            Some((term, next)) => (term, next),
            None => (cursor, ""),
        };
        let term = term.trim();
        let (value, tail) = term.split_once(" when it is not ")?;
        // The join filters for presence: a value equal to the excluded
        // literal or falsy is dropped. The sentence states both.
        let (excluded, present) = match tail.split_once(" and present") {
            Some((excluded, tail)) if tail.trim().is_empty() => (excluded, true),
            _ => (tail, false),
        };
        if !present {
            return None;
        }
        let value = unfence_span(value);
        let excluded = unfence_span(excluded);
        if value.is_empty() || excluded.is_empty() {
            return None;
        }
        pairs.push((value, excluded));
        cursor = next;
    }
    if pairs.is_empty() {
        return None;
    }
    Some((pairs, separator))
}

/// `returns the last path segment of `X``: split on the path separators and
/// take the last piece. The separators are the path's own, not a data class.
fn last_segment_clause(text: &str) -> Option<String> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns the last path segment of ")?;
    let source = unfence_span(rest);
    (!source.is_empty()).then_some(source)
}

/// `returns A when present; otherwise B when present; otherwise C`: the first
/// present value, or the default. The values are expressions; the default is a
/// literal or a simple name.
pub(crate) fn fallback_clause(text: &str) -> Option<(Vec<String>, String)> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("returns ")?;
    let parts: Vec<&str> = rest.split("; otherwise ").collect();
    if parts.len() < 2 {
        return None;
    }
    let mut values = Vec::new();
    let default = parts.last()?.trim().trim_start_matches("otherwise ").trim();
    let default = unfence_span(default.strip_prefix("returns ").unwrap_or(default));
    if default.is_empty() || !crate::code_source::is_expression(&default) {
        return None;
    }
    for part in &parts[..parts.len() - 1] {
        let part = part.trim();
        let part = part.strip_prefix("returns ").unwrap_or(part).trim();
        let value = part.strip_suffix(" when present")?;
        let value = unfence_span(value.trim());
        if value.is_empty() || !crate::code_source::is_expression(&value) {
            return None;
        }
        values.push(value);
    }
    if values.is_empty() {
        return None;
    }
    Some((values, default))
}

fn project_sentence(label: &str, text: &str) -> Result<Spec, String> {
    let span = Span {
        source: label.to_string(),
        line: 1,
    };
    if let Some(spec) = quantify_spec(text, &span) {
        return Ok(spec);
    }
    let lowered = normalize_prose(text);
    // A code fragment is not a prose mechanism sentence, whatever cues it
    // contains (`func …` with a `// reports …` comment).
    let trimmed = lowered.trim_start();
    if ["//", "func ", "type ", "var ", "package ", "const ", "```"]
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
    {
        return Err("code fragment, not prose".to_string());
    }
    let span = Span {
        source: label.to_string(),
        line: 1,
    };
    // An empty body is one clause: `does nothing`. A *loop body* that does
    // nothing is not an empty body: `for each x in xs, does nothing` is a
    // loop, and the loop law owns it.
    let unit_body = lowered.trim_end_matches('.').trim_end();
    if unit_body.ends_with("does nothing")
        && ![" for each ", " while ", " when ", " then "]
            .iter()
            .any(|cue| unit_body.contains(cue))
    {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "unit",
                subject: String::new(),
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    // A stated-empty average: `returns the average of `values`, or `0` when
    // there are none`. The default is the sentence's, never inferred.
    if let Some((collection, default)) = average_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "reduce",
                subject: collection,
                relation: "average".to_string(),
                object: default,
                span,
            }],
        });
    }
    // A keyed minimum: the element or its index. The target and the key
    // domain are the sentence's, not a per-site table.
    if let Some((item, collection, key, default, index)) = argmin_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: item,
                binders: String::new(),
                declaration: String::new(),
                kind: if index {
                    "argmin_index"
                } else {
                    "argmin_element"
                },
                subject: collection,
                relation: key,
                object: default,
                span,
            }],
        });
    }
    // The first element satisfying a condition, with the stated default:
    // `returns the first `value` in `values` when `value < 0`, or `None` when
    // there is none`. One mechanism; each adapter spells the search.
    if let Some((item, collection, condition, default)) = first_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: item,
                binders: String::new(),
                declaration: String::new(),
                kind: "first",
                subject: collection,
                relation: condition,
                object: default,
                span,
            }],
        });
    }
    // The index of the first element satisfying a condition, with the
    // stated integer default.
    if let Some((item, collection, condition, default)) = first_index_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: item,
                binders: String::new(),
                declaration: String::new(),
                kind: "first_index",
                subject: collection,
                relation: condition,
                object: default,
                span,
            }],
        });
    }
    // A state mutation sequence: `inserts `v` at the front of `xs`; drops
    // the last `xs` element when `grow` is false`. Only clauses in the four
    // element laws parse, so ordinary prose with `when` cannot match.
    if let Some(effects) = state_effects(&lowered, &span) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A loop continuation: the loop accumulates, then bindings and a return.
    // `` `f` binds `total` to `0`; for each `token` in `tokens`, adds
    // `token.length` to `total`; binds `range` to …; returns `{ … }` ``
    if let Some(effects) = loop_then_spec(text, &span) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // The fold law is more specific than the clause sequence: a binding, a
    // flat accumulating loop and a tail are one reduction, not a statement
    // loop with a return. Resolve it first, so the sequence law cannot take
    // the sentence its own binder names.
    let fold = split_fold_prefix(text)
        .and_then(|(prefix, folded)| {
            let allowed: Vec<String> = prefix
                .iter()
                .map(|(decl, _)| {
                    let (_, name) = crate::code_source::declaration(decl);
                    name.split(':').next().unwrap_or(&name).trim().to_string()
                })
                .collect();
            fold_spec(&folded, &allowed).map(|fold| (prefix, fold))
        })
        .or_else(|| fold_spec(text, &[]).map(|fold| (Vec::new(), fold)));

    // A run of clauses: bindings, restated statements, guarded statements,
    // loops with a body. It must carry a statement or a loop; a bind and a
    // return alone is the older restatement law.
    // A fold's shape is the fold law's to judge. When that law declines it (an
    // inclusive range, a wrong identity, a fallible element with no `Ok` tail),
    // the sentence refuses; it must not become a loop whose meaning differs.
    if fold.is_none() && fold_shaped(text) {
        return Err("a fold sentence is outside the reduction law".to_string());
    }
    if fold.is_none()
        && let Some(mut effects) = crate::sequence::sequence_spec(text, &span)
    {
        rebind_declarations(&mut effects);
        let carries = effects
            .iter()
            // A loop is a statement in every spelling the laws give it: an
            // iterate, an accumulating sum or product, or a bare loop.
            .any(|effect| {
                matches!(
                    effect.kind,
                    "stmt"
                        | "loop"
                        | "while"
                        | "loop_sum"
                        | "loop_product"
                        | "retif"
                        | "when"
                        | "if_value"
                        | "if_value_block"
                        | "match_value"
                        | "match_default"
                        // A statement dispatch on one scrutinee: the arms are
                        // blocks, so the dispatch is the statement that carries
                        // the run.
                        | "dispatch"
                )
            })
            // `state` is a statement too: a body that is one mutation
            // (`sets s.counts[i] to …`) has no bind and no return to carry it.
            // Its target must be a place; a call is not.
            || (effects.iter().any(|effect| effect.kind == "state")
                && effects
                    .iter()
                    .filter(|effect| effect.kind == "state")
                    .all(|effect| crate::block::place(&effect.subject)))
            || (effects.iter().any(|effect| effect.kind == "bind")
                && effects.iter().any(|effect| {
                    matches!(effect.kind, "state" | "guard" | "type_hint")
                }))
            // A reduction that is the sequence's value tail is a body: the
            // clauses before it are its statements, and a binding alone is
            // still the clause sequence the sentence states.
            || effects
                .iter()
                .any(|effect| effect.kind == "reduce" && effect.form == "tail")
            // A transform tail is a value the clauses before it produce: a
            // binding and a filter (or a map) is a body, not a value
            // mechanism with an unattached binding.
            || (effects.iter().any(|effect| effect.kind == "bind")
                && effects.last().is_some_and(|effect| {
                    matches!(effect.kind, "filter" | "map" | "map_ref")
                }))
            // A nullish fallback is a value tail: a binding then the first
            // present value is a body, not a value mechanism with an
            // unattached binding.
            || effects
                .iter()
                .any(|effect| effect.kind == "fallback_default")
            // A collection quantifier is a value tail like the fallback.
            || effects
                .iter()
                .any(|effect| matches!(effect.kind, "any" | "all"))
            // A keyed minimum is a value tail: the clauses before it are its
            // statements.
            || effects
                .iter()
                .any(|effect| matches!(effect.kind, "argmin_index" | "argmin_element"));
        if carries {
            return Ok(Spec {
                claim: lowered.trim().to_string(),
                effects,
            });
        }
        // A restatement is a quote, not a sequence: bindings and the tail. Its
        // IR body emits exactly the declarations it carries. A named bind and a
        // `_` bind are equally faithful: a dead value is still what the source
        // says, so the restatement law does not judge the value live.
        if effects
            .iter()
            .all(|effect| matches!(effect.kind, "bind" | "return" | "type_hint"))
            && effects.iter().any(|effect| effect.kind == "bind")
        {
            return Ok(Spec {
                claim: lowered.trim().to_string(),
                effects,
            });
        }
    }
    // A sentence that opens with a statement cue is a clause sequence. If the
    // clause grammar declined it, a value law must not reinterpret it: that is
    // how a 100-clause body once synthesized to `true`.
    if opens_statement(text) {
        // A refusal names what it refused: a clause when one clause is
        // unreadable, the sentence itself when every clause parses and the
        // sequence as a whole does not.
        let clause = crate::sequence::first_unknown_clause(text)
            .unwrap_or_else(|| text.trim().chars().take(80).collect());
        // An empty bracketed arm is a comment-only block: the reader strips
        // comments, so no step remains, and the writer cannot put the comment
        // back. That is a boundary, not a missing mechanism.
        if clause.trim_end().ends_with("[]") {
            return Err(
                "an empty arm (a comment-only block) has no step; the comment would be dropped"
                    .to_string(),
            );
        }
        return Err(format!(
            "the clause sequence is outside the declared grammar: `{clause}`"
        ));
    }
    // A loop body block, the delimited form:
    // `` `f` binds `acc` to `0`; for each `i` in `1..=15` [appends `x` to
    // `out` when `i & 1`]; returns `out.join('')`. ``
    if let Some(effects) = loop_block_spec(&lowered, &span) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A recovery: `returns `A`, or `B` when the attempt raises `E`. The
    // attempt is the value, the exception names the failure, and the fallback
    // is the value on that failure. One law; each language spells it.
    let recover_span = Span {
        source: label.to_string(),
        line: 1,
    };
    if let Some(effects) = recover_effects(text, &recover_span) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A guard chain: `returns `a` when `c`; returns `b` when `d`; otherwise
    // `e`. Checked before the single-return law so an arm is never mistaken
    // for the whole body.
    if let Some(effects) = guard_arm_effects(&lowered, &span) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A causal report: `if X finds no Y, it reports E` / `if X wasn't found,
    // it reports E`. The raw comma separates the condition from the main
    // clause; this frame is parsed before the generic condition/action split.
    if let Some((agent, thing, error)) = causal_report(&text.to_lowercase()) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "guard",
                    subject: ident(&thing),
                    relation: "absent".to_string(),
                    object: "true".to_string(),
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "action",
                    subject: ident(&agent),
                    relation: format!("report {error}"),
                    object: "true".to_string(),
                    span,
                },
            ],
        });
    }
    // A map then a reduction: `maps each x in xs to x * 2 and returns the sum
    // of them`.
    if let Some((iter, var, expr, op)) = map_reduce(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "map",
                    subject: collection_slot(&iter),
                    relation: binder_slot(&var),
                    object: expr,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "reduce",
                    subject: collection_slot(&iter),
                    relation: op,
                    object: "value".to_string(),
                    span,
                },
            ],
        });
    }
    // A literal list joined: `returns the provider, the query, the limit,
    // the page and the filter type joined by a colon`.
    if let Some((values, separator)) = list_join_clause(text) {
        let mut effects: Vec<Effect> = values
            .into_iter()
            .map(|value| Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "list_item",
                subject: String::new(),
                relation: String::new(),
                object: value,
                span: span.clone(),
            })
            .collect();
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "list_join",
            subject: String::new(),
            relation: String::new(),
            object: separator,
            span,
        });
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A join with no element law: `returns the xs joined by S`. It is a
    // render whose map is the identity, kept as its own body so the reader
    // can re-project it.
    if let Some((collection, separator)) = join_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "join",
                subject: collection_slot(&collection),
                relation: String::new(),
                object: separator,
                span,
            }],
        });
    }
    // A rendered collection: `maps each (x, i) in xs to E, then joins the
    // results with S`. One map and one join over the same set.
    // The raw sentence: `normalize_prose` flattens the tuple's parentheses
    // and its comma, and both carry meaning here.
    if let Some((iter, vars, expr, separator)) = render_join(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "map",
                    subject: collection_slot(&iter),
                    relation: vars,
                    object: expr,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "join",
                    subject: collection_slot(&iter),
                    relation: String::new(),
                    object: separator,
                    span,
                },
            ],
        });
    }
    // A map: `maps each x in xs to x * 2`.
    if let Some((iter, var, expr)) = map_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "map",
                subject: collection_slot(&iter),
                relation: binder_slot(&var),
                object: expr,
                span,
            }],
        });
    }
    // Three stages: `keeps the xs when x > 0 and maps each x to x * 2 and
    // returns the sum of them`. The anaphor `them` is the intermediate set.
    if let Some((iter, relation, threshold, binder, var, expr, op)) = filter_map_reduce(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    // The sentence names the filter's binder; dropping it here made
                    // the writer fall back to `x`, a loss the body could not recover.
                    declaration: binder_slot(&binder),
                    kind: "filter",
                    subject: collection_slot(&iter),
                    object: if relation == "predicate" {
                        threshold.clone()
                    } else {
                        literal_or_ident(&threshold)
                    },
                    relation,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "map",
                    subject: collection_slot(&iter),
                    relation: binder_slot(&var),
                    object: expr,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "reduce",
                    subject: collection_slot(&iter),
                    relation: op,
                    object: "value".to_string(),
                    span,
                },
            ],
        });
    }
    // A filter then a map: `keeps the xs when x > 0 and maps each x to x * 2`.
    // A filter_map: keeps each x in xs when f(x) is present, mapping it to
    // f(x). One operation (decision 0182), not a filter+map pair.
    if let Some((collection, binder, value)) = filter_map_clause(text) {
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "filter_map",
                subject: collection_slot(&collection),
                relation: binder_slot(&binder),
                object: value,
                span: span.clone(),
            }],
        });
    }
    // A group-by: groups each BINDER in COLLECTION by KEY. One fold; the
    // sentence is the prose projection of the map each adapter spells.
    if let Some((binder, collection, key)) = group_by_clause(text) {
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "group_by",
                subject: collection_slot(&collection),
                relation: binder_slot(&binder),
                object: key,
                span: span.clone(),
            }],
        });
    }
    // A dedup: keeps the first occurrence of each item in source order.
    if let Some((binder, collection)) = dedup_clause(text) {
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "dedup",
                subject: collection_slot(&collection),
                relation: binder_slot(&binder),
                object: String::new(),
                span: span.clone(),
            }],
        });
    }
    if let Some((iter, relation, threshold, var, expr)) = filter_map(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "filter",
                    subject: collection_slot(&iter),
                    object: if relation == "predicate" {
                        threshold.clone()
                    } else {
                        literal_or_ident(&threshold)
                    },
                    relation,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "map",
                    subject: collection_slot(&iter),
                    relation: binder_slot(&var),
                    object: expr,
                    span,
                },
            ],
        });
    }
    // A filter then a reduction: `keeps the xs when x > 0 and returns the
    // sum of them`. The anaphor `them` is the filtered set; the two effects
    // compose in order.
    if let Some((iter, relation, threshold, op, binder)) = filter_reduce(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: binder,
                    kind: "filter",
                    subject: collection_slot(&iter),
                    object: if relation == "predicate" {
                        threshold.clone()
                    } else {
                        literal_or_ident(&threshold)
                    },
                    relation,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "reduce",
                    subject: collection_slot(&iter),
                    relation: op,
                    object: "value".to_string(),
                    span,
                },
            ],
        });
    }
    // A filter, a projection, and a join: `keeps each x in xs when cond and
    // maps each x to value, then joins the results with sep`.
    if let Some((iter, binder, condition, map_binder, value, separator)) =
        filter_map_join_clause(&lowered)
    {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: binder.clone(),
                    kind: "filter",
                    subject: collection_slot(&iter),
                    relation: "predicate".to_string(),
                    object: condition,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "map",
                    subject: collection_slot(&iter),
                    relation: map_binder,
                    object: value,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "join",
                    subject: collection_slot(&iter),
                    relation: String::new(),
                    object: separator,
                    span,
                },
            ],
        });
    }
    // A filter and a join: `keeps each copied x in xs when cond, then joins
    // the results with sep`. It must run before the plain filter, which would
    // otherwise take the join clause as part of the predicate.
    if let Some((iter, binder, condition, separator)) = filter_join_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: binder,
                    kind: "filter",
                    subject: collection_slot(&iter),
                    relation: "predicate".to_string(),
                    object: condition,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "join",
                    subject: collection_slot(&iter),
                    relation: String::new(),
                    object: separator,
                    span,
                },
            ],
        });
    }
    // A filter: `keeps each x in xs when x > 0`.
    if let Some((iter, relation, threshold, binder, copy)) = filter_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: copy.to_string(),
                binders: String::new(),
                // The binder the sentence introduced; empty for the legacy
                // `keeps the xs when …` request, whose emitter derives it.
                declaration: binder,
                kind: "filter",
                subject: collection_slot(&iter),
                relation,
                object: literal_or_ident(&threshold),
                span,
            }],
        });
    }
    // A predicate filter: `keeps the xs when `x % 2 == 0``. Tried after the
    // simple-comparison law, so `x > 0` keeps its `gt` relation.
    if let Some((iter, predicate, binder, copy)) = predicate_filter_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: copy.to_string(),
                binders: String::new(),
                declaration: binder,
                kind: "filter",
                subject: collection_slot(&iter),
                relation: "predicate".to_string(),
                object: predicate,
                span,
            }],
        });
    }
    // A binding and a return, the form code→prose emits for a let tail:
    // `` `file_stem` binds `name` to `file_name(file)` and returns …. ``
    if let Some((name, steps, value)) = bind_return(text) {
        let mut effects: Vec<Effect> = steps
            .into_iter()
            .map(|(var, expr)| {
                let (keyword, name) = crate::code_source::declaration(&var);
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: keyword.to_string(),
                    kind: "bind",
                    // The declaration label is data: `mut chars` and
                    // `words: Vec<&str>` must survive, so the projection can
                    // refuse a binding it cannot reproduce.
                    subject: name,
                    relation: expr,
                    object: "let".to_string(),
                    span: span.clone(),
                }
            })
            .collect();
        if let Some(value) = value {
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "return",
                subject: ident(&name),
                relation: value,
                object: "then".to_string(),
                span,
            });
        }
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // An accumulating fold, the form code→prose emits for a loop:
    // `` `total` binds `sum` to `0`; for each `x` in `xs`, adds `x` to `sum`;
    // returns `sum`. ``
    // A fold may follow unrelated bindings: `binds factor to 2; binds total
    // to 0; for each …`. The seed is stated first (the writer reads the first
    // bind as the reduction's identity); the other binds keep their order.
    // The owner name is no longer stated in the return effect; the claim carries it.
    if let Some((
        prefix,
        (_name, acc, iter, var, value, op, tail, fallible, identity_text, guard),
    )) = fold
    {
        let identity = !fallible
            && (value.trim_start_matches('*').trim() == var
                || (op == "count" && value.trim() == "1"));
        let mut looped = false;
        let bind_of = |subject: String, relation: String, declaration: String| Effect {
            form: String::new(),
            binders: String::new(),
            declaration,
            kind: "bind",
            subject,
            relation,
            object: "let".to_string(),
            span: span.clone(),
        };
        let mut effects = vec![bind_of(ident(&acc), identity_text.clone(), String::new())];
        for (decl, value) in prefix {
            let (keyword, name) = crate::code_source::declaration(&decl);
            effects.push(bind_of(
                name.split(':').next().unwrap_or(&name).trim().to_string(),
                value,
                keyword.to_string(),
            ));
        }
        if identity {
            effects.push(Effect {
                form: String::new(),
                binders: guard.clone().unwrap_or_default(),
                declaration: String::new(),
                kind: "fold",
                subject: var.clone(),
                relation: ident(&iter),
                object: op,
                span: span.clone(),
            });
        } else if !fallible {
            // A guarded mapped reduce is a later slice; refuse it rather than
            // lose the filter.
            if guard.is_some() {
                return Err("a guarded mapped reduce is not a fold".to_string());
            }
            // A computed element is still the sentence's loop: `for each row
            // in rows, adds V to sum` emits the loop the sentence states, not
            // a map/reduce chain that hides it.
            looped = true;
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: if op == "sum" {
                    "loop_sum"
                } else {
                    "loop_product"
                },
                subject: var.clone(),
                relation: iter.clone(),
                object: value,
                span: span.clone(),
            });
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "return",
                // The clause law's orientation: `then` is the relation and
                // the value is the object.
                subject: String::new(),
                relation: "then".to_string(),
                object: tail.clone(),
                span: span.clone(),
            });
        } else {
            // A fallible computed element keeps the reduction writer, which
            // owns the `?`.
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "map_ref",
                subject: iter.clone(),
                relation: binder_slot(&var),
                object: value,
                span: span.clone(),
            });
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "reduce",
                subject: iter,
                relation: format!("{op}_result"),
                object: identity_text.clone(),
                span: span.clone(),
            });
        }
        // A tail over the accumulator is the loop's continuation, not its
        // identity; a loop body already carries the return, and a fallible
        // fold's `Ok(…?)` is the reduction's own writer.
        if !looped && tail != acc && !(fallible && tail == format!("Ok({acc})")) {
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "return",
                subject: String::new(),
                relation: "then".to_string(),
                object: tail,
                span,
            });
        }
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    /// `counts the <delimiter> in <source> and returns the index of the last
    /// <noun> when the count is odd; otherwise <default>`: one delimiter scan.
    /// The delimiter is a quoted literal; the adapter owns its vocabulary.
    fn scan_clause(text: &str) -> Option<(String, String, String)> {
        // The delimiter is a quoted literal and may itself contain backticks
        // (`"```"`); `strip_owner` would read the delimiter's first backtick
        // as the owner's fence. The cue is the boundary, not the owner.
        let rest = text.trim_end_matches('.').trim();
        let rest = rest.split_once("counts the ").map(|(_, rest)| rest)?;
        let (class, rest) = rest.split_once(" in ")?;
        let (source, rest) = rest.split_once(" and returns the index of the last ")?;
        let (_noun, rest) = rest.split_once(" when the count is odd; otherwise ")?;
        let default = rest
            .trim()
            .strip_prefix("returns ")
            .unwrap_or(rest)
            .trim()
            .to_string();
        // The adapter names the delimiter: a quoted literal is the delimiter;
        // the shared law does not know a web's "code fences".
        let class = class.trim();
        let quoted = (class.starts_with('"') && class.ends_with('"'))
            || (class.starts_with('\'') && class.ends_with('\''));
        if !quoted || class.len() <= 2 {
            return None;
        }
        let delimiter = class[1..class.len() - 1].to_string();
        if delimiter.is_empty() {
            return None;
        }
        if source.trim().is_empty() || default.is_empty() {
            return None;
        }
        Some((source.trim().to_string(), delimiter, default))
    }

    /// `returns how many digits `n` has`: the base-10 length of `n`.
    fn digit_count_clause(text: &str) -> Option<String> {
        let rest = strip_owner(text).trim_end_matches('.').trim();
        let rest = rest.strip_prefix("returns how many digits ")?;
        let value = rest.strip_suffix(" has")?.trim();
        let value = unfence_span(value);
        if value.is_empty() || !crate::code_source::is_expression(&value) {
            return None;
        }
        Some(value)
    }

    /// `returns the quotient and remainder of X divided by N`: one value product,
    /// `X / N, X % N`. The two arithmetic results are the tuple the source wrote.
    fn quotient_remainder_clause(text: &str) -> Option<String> {
        let rest = strip_owner(text).trim_end_matches('.').trim();
        let rest = rest.strip_prefix("returns the quotient and remainder of ")?;
        let (value, divisor) = rest.rsplit_once(" divided by ")?;
        let value = value.trim();
        let divisor = divisor.trim();
        if !crate::code_source::is_expression(value)
            || divisor.is_empty()
            || !crate::code_source::is_expression(divisor)
        {
            return None;
        }
        Some(format!("({value}) / {divisor}, ({value}) % {divisor}"))
    }
    /// `returns the high 128 bits of x times y`: the 128x128 -> 256-bit product's
    /// high half, computed from 64-bit limbs (Rust has no 256-bit integer). The
    /// limb names are derived from the operands; one fixed algorithm.
    fn high_product_effects(text: &str, span: &Span) -> Option<Vec<Effect>> {
        let rest = strip_owner(text).trim_end_matches('.').trim();
        let rest = rest.strip_prefix("returns the ")?;
        // `high` and `upper` are the same half; the operands are one product,
        // stated as `x times y` or `the product of x and y`.
        let rest = rest
            .strip_prefix("high 128 bits of ")
            .or_else(|| rest.strip_prefix("upper 128 bits of "))?;
        let rest = rest.strip_prefix("the product of ").unwrap_or(rest);
        let (left, right) = rest
            .split_once(" times ")
            .or_else(|| rest.split_once(" and "))?;
        let x = left.trim().trim_matches('`').trim();
        let y = right.trim().trim_matches('`').trim();
        if !plain_ident(x) || !plain_ident(y) {
            return None;
        }
        let mask = "0xffff_ffff_ffff_ffff";
        let binds = [
            (format!("{x}_hi"), format!("{x} >> 64")),
            (format!("{x}_lo"), format!("{x} & {mask}")),
            (format!("{y}_hi"), format!("{y} >> 64")),
            (format!("{y}_lo"), format!("{y} & {mask}")),
            ("carry".to_string(), format!("({x}_lo * {y}_lo) >> 64")),
            ("m".to_string(), format!("{x}_lo * {y}_hi + carry")),
            ("high1".to_string(), "m >> 64".to_string()),
            ("m_lo".to_string(), format!("m & {mask}")),
            (
                "high2".to_string(),
                format!("({x}_hi * {y}_lo + m_lo) >> 64"),
            ),
        ];
        let mut effects: Vec<Effect> = binds
            .into_iter()
            .map(|(name, value)| Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "bind",
                subject: name,
                relation: value,
                object: String::new(),
                span: span.clone(),
            })
            .collect();
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "return",
            subject: String::new(),
            relation: "then".to_string(),
            object: format!("{x}_hi * {y}_hi + high1 + high2"),
            span: span.clone(),
        });
        Some(effects)
    }
    if let Some((values, default)) = fallback_clause(text) {
        let mut effects: Vec<Effect> = values
            .into_iter()
            .map(|value| Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "fallback_item",
                subject: String::new(),
                relation: String::new(),
                object: value,
                span: span.clone(),
            })
            .collect();
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "fallback_default",
            subject: String::new(),
            relation: String::new(),
            object: default,
            span,
        });
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    if let Some(source) = path_tail_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "path_tail",
                subject: source,
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    if let Some((value, out)) = write_backwards_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "write_backwards",
                subject: value,
                relation: out,
                object: String::new(),
                span,
            }],
        });
    }
    if let Some(source) = utf8_slice_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "utf8_slice",
                subject: source,
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    if let Some(ty) = empty_default_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "empty_default",
                subject: ty,
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    if let Some(source) = json_pairs_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "json_pairs",
                subject: source,
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    if let Some((terms, separator)) = guarded_join_clause(text) {
        let mut effects: Vec<Effect> = terms
            .into_iter()
            .map(|(value, excluded)| Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "guarded_value",
                subject: String::new(),
                relation: excluded,
                object: value,
                span: span.clone(),
            })
            .collect();
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "guarded_join",
            subject: String::new(),
            relation: String::new(),
            object: separator,
            span,
        });
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    if let Some(source) = last_segment_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "last_segment",
                subject: source,
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    if let Some((source, delimiter, default)) = scan_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "scan",
                subject: source,
                relation: delimiter,
                object: default,
                span,
            }],
        });
    }
    // The high half of a 128x128 product is a fixed limb algorithm.
    if let Some(effects) = high_product_effects(text, &span) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A digit count is one value: the base-10 length of the absolute value.
    if let Some(value) = digit_count_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "digit_count",
                subject: value,
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    // A quotient and remainder is one value product.
    if let Some(product) = quotient_remainder_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "quote",
                subject: String::new(),
                relation: String::new(),
                object: product,
                span,
            }],
        });
    }
    // A binary arithmetic return: `returns a + b`.
    if let Some((left, op, right)) = binary_return(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "compute",
                subject: operand(&left),
                relation: op.to_string(),
                object: operand(&right),
                span,
            }],
        });
    }
    if let Some((collection, identity, binder_a, binder_b, value)) = fold_clause(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: binder_a,
                binders: String::new(),
                declaration: binder_b,
                kind: "fold_by",
                subject: collection,
                relation: identity,
                object: value,
                span,
            }],
        });
    }
    // A reduction: `returns the product of xs`.
    if let Some((_name, op, iter, binders)) = reduction(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: binders
                    .map(|(accumulator, element)| format!("{accumulator} and {element}"))
                    .unwrap_or_default(),
                declaration: String::new(),
                kind: "reduce",
                subject: iter,
                relation: op,
                object: "value".to_string(),
                span,
            }],
        });
    }
    // A total literal dispatch, the form code→prose emits for a `match`:
    // `` `kind_rank` returns `0` when `kind` is `"definition"`; …; otherwise
    // `5`. `` It is parsed from the raw text so a ground literal keeps its
    // case (`"HTML5"`).
    if let Some(dispatch) = dispatch(text) {
        // A ground literal dispatch is the `case` row the Rust writer spells
        // as `key => value`. A non-literal arm (an enum pattern such as
        // `Verdict::Count { count, .. }`) is the same shape with a pattern and
        // an expression, so it rides as `match_value`/`match_default`.
        let literal = dispatch
            .arms
            .iter()
            .all(|(key, value)| literal_kind(key).is_some() && literal_kind(value).is_some())
            && literal_kind(&dispatch.default).is_some();
        let scrutinee = dispatch.scrutinee;
        let mut effects = vec![Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "name",
            subject: dispatch.name,
            relation: "fn".to_string(),
            object: String::new(),
            span: span.clone(),
        }];
        for (key, value) in dispatch.arms {
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: if literal { "case" } else { "match_value" },
                subject: key,
                relation: scrutinee.clone(),
                object: value,
                span: span.clone(),
            });
        }
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: if literal { "default" } else { "match_default" },
            subject: scrutinee,
            relation: "otherwise".to_string(),
            object: dispatch.default,
            span,
        });
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects,
        });
    }
    // A returned string under a closed predicate, read from the raw text so
    // the quoted values keep their quotes:
    // `` `copula` returns `"are"` when `subject.ends_with('s')`; otherwise
    // `"is"`. ``
    if let Some((_slot, then, predicate, otherwise)) = string_return(text) {
        // A returned string under a predicate is a *value* chain: the source
        // form is `if c { a } else { b }`, not a run of guarded returns.
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "if_value",
                    subject: predicate,
                    relation: String::new(),
                    object: then,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "if_default",
                    subject: String::new(),
                    relation: "otherwise".to_string(),
                    object: otherwise,
                    span,
                },
            ],
        });
    }
    // A value return, the form code→prose emits:
    // `` `sign` returns `-1` when `x < 0` otherwise `1`. ``
    if let Some((name, then, condition_text, otherwise)) = return_conditional(&lowered)
        && let Some(spec) = value_return_spec(&name, then, &condition_text, otherwise, &span)
    {
        return Ok(spec);
    }
    // A dispatch-shaped sentence whose keys or values are not ground literals
    // (`Self::A`, a call) refuses by name. It must not fall through to the
    // predicate frame, which would read `when` as the subject.
    // `returns A when S is Pat; otherwise B`, where `Pat` is a code span that
    // binds names, is a one-arm `match` expression, not a dispatch: a pattern
    // is a shape, not a ground key. The arm law emits the match verbatim.
    if let Some(chain) = expression_chain(text) {
        let (arm, default) = if chain.pattern {
            ("match_value", "match_default")
        } else {
            ("if_value", "if_default")
        };
        let mut effects: Vec<Effect> = chain
            .arms
            .into_iter()
            .map(|(key, value, after, form)| Effect {
                form,
                binders: String::new(),
                declaration: String::new(),
                kind: if after.is_some() {
                    "if_value_block"
                } else {
                    arm
                },
                subject: key,
                relation: after.unwrap_or_else(|| chain.slot.clone()),
                object: value,
                span: span.clone(),
            })
            .collect();
        if let Some((value, after)) = chain.default {
            effects.push(Effect {
                declaration: String::new(),
                kind: if after.is_some() {
                    "if_default_block"
                } else {
                    default
                },
                subject: String::new(),
                relation: after.unwrap_or_else(|| "otherwise".to_string()),
                form: if chain.flat {
                    "flat".to_string()
                } else {
                    String::new()
                },
                binders: String::new(),
                object: value,
                span,
            });
        }
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects,
        });
    }
    if let Some((condition, then, otherwise)) = when_returns_chain(text) {
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "if_value",
                    subject: condition,
                    relation: String::new(),
                    object: then,
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "if_default",
                    subject: String::new(),
                    relation: "otherwise".to_string(),
                    object: otherwise,
                    span,
                },
            ],
        });
    }
    // A returned control expression is one quoted value: `returns match … { … }`
    // (or `if …`, `loop …`, an `unsafe` block). Its arms are not clauses of the
    // function; the span is the value.
    if let Some(value) = returned_control_value(text) {
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "quote",
                subject: String::new(),
                relation: String::new(),
                object: value,
                span,
            }],
        });
    }
    if dispatch_shaped(text) {
        return Err("a dispatch needs ground-literal keys and values".to_string());
    }
    let mut effects = Vec::new();

    // A condition clause: `when|if <subject> <relation> <object>`.
    let mut absence_agent: Option<String> = None;
    if let Some(clause) = clause_after(&lowered, &["when", "if", "on"]) {
        if let Some((agent, thing)) = absence_condition(clause) {
            // `if X finds no Y` / `if X wasn't found`: Y is absent, and X is
            // the agent a pronoun in the main clause binds to.
            absence_agent = Some(agent);
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "guard",
                subject: ident(&thing),
                relation: "absent".to_string(),
                object: "true".to_string(),
                span: span.clone(),
            });
        } else {
            // A comparison carries the operator the sentence wrote; a state or
            // threshold cue names its relation only.
            let guard = state_condition(clause)
                .map(|(subject, relation, object)| (subject, relation, String::new(), object))
                .or_else(|| {
                    condition(clause).map(|found| {
                        (
                            found.subject,
                            found.relation,
                            found.surface.to_string(),
                            found.object,
                        )
                    })
                })
                .or_else(|| {
                    low_high(clause).map(|(subject, relation, object)| {
                        (subject, relation, String::new(), object)
                    })
                });
            if let Some((subject, relation, surface, object)) = guard {
                effects.push(Effect {
                    form: surface,
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "guard",
                    subject: ident(&subject),
                    relation,
                    object: literal_or_ident(&object),
                    span: span.clone(),
                });
            }
        }
    }

    // An action clause. A state cue inside the condition (`when the switch is
    // closed`) is not the action; search the main clause only.
    if let Some((target, action, polarity)) = action(action_region(&lowered)) {
        let target = if is_pronoun(&target) {
            absence_agent.clone().unwrap_or(target)
        } else {
            target
        };
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "action",
            subject: ident(&target),
            relation: action,
            object: if polarity { "true" } else { "false" }.to_string(),
            span: span.clone(),
        });
    }

    // A transform: `X turns A into B` maps state A to state B.
    if let Some((from, to)) = transform_clause(&lowered) {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "transform",
            subject: ident(&from),
            relation: "turn".to_string(),
            object: ident(&to),
            span: span.clone(),
        });
    }

    // A passive transform: `X is stripped` maps the patient to its resulting
    // state; the agent is suppressed. Only when no other mechanism matched.
    if effects
        .iter()
        .all(|effect| !matches!(effect.kind, "guard" | "action" | "transform"))
        && let Some((subject, state)) = passive_transform(&lowered)
    {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "transform",
            subject: ident(&subject),
            relation: "turn".to_string(),
            object: ident(&state),
            span: span.clone(),
        });
    }

    // A descriptive predicate: `X is Y` / `X has Y`. It is a **claim**, not a
    // mechanism; the synthesizer refuses it by name.
    // A program is not a claim: a clause sequence or a return belongs to code.
    let is_program =
        crate::prose::clause_separator_outside_fences(text) || text.contains(" returns ");
    if effects.is_empty()
        && !is_program
        && let Some((subject, relation, object)) = predicate_frame(&lowered)
    {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "predicate",
            subject: ident(&subject),
            relation,
            object: ident(&object),
            span: span.clone(),
        });
    }

    // A period.
    if let Some(period) = period(&lowered) {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "period",
            subject: effects
                .iter()
                .find(|effect| effect.kind == "action")
                .map(|effect| effect.subject.clone())
                .unwrap_or_default(),
            relation: "every".to_string(),
            object: period,
            span: span.clone(),
        });
    }

    // A body that is one code-shaped expression: `returns ``x < 0 || …`` `.
    // A plain term the arithmetic or reduction law already named is theirs;
    // this is the quoted fallback, so the value keeps its span and the
    // projection can still refuse it.
    if let Some(value) = quoted_return(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "quote",
                subject: String::new(),
                relation: String::new(),
                object: value,
                span,
            }],
        });
    }
    if effects.is_empty() {
        return Err("no declared mechanism cue; declared mechanisms: sum/product/count/max/min of a slice, filter (`keeps the xs when x > 0`), map (`maps each x to x * 2`), filter+map+reduce, `returns a + b`, literal dispatch (`returns 1 when x is 0; otherwise 2`), and string predicates (ends_with/starts_with/contains/is_empty)".to_string());
    }
    Ok(Spec {
        claim: lowered.trim().to_string(),
        effects,
    })
}

/// A declarative document sentence as a claim effect, in the same `Spec` the
/// code path projects. The span is the document line; the claim is the
/// sentence with hard wraps and runs of space collapsed, so its render is
/// exact by construction; the effect keeps the surface frame.
/// A state claim: `returns V when C`, `returns V if C`, `when C, returns V`,
/// `if C, returns V`, or a bare `returns V`. The canonical effects are a
/// `guard` for the condition and a `return` for the value; the code body's
/// `retif` is the same guard, so a glue procedure's pre-condition is compared
/// in the one order.
pub fn project_state_claim(label: &str, text: &str) -> Option<Spec> {
    let text = normalize_prose(text);
    let lower = text.to_ascii_lowercase();
    let (condition, value) = if let Some(rest) = lower.strip_prefix("returns ") {
        let rest_text = &text[text.len() - rest.len()..];
        if let Some((head, tail)) = split_lower(rest_text, " when ") {
            (tail, head)
        } else if let Some((head, tail)) = split_lower(rest_text, " if ") {
            (tail, head)
        } else {
            ("", rest_text)
        }
    } else {
        let rest = lower
            .strip_prefix("when ")
            .or_else(|| lower.strip_prefix("if "))?;
        let rest_text = &text[text.len() - rest.len()..];
        let (head, tail) = rest_text
            .split_once(", returns ")
            .or_else(|| split_lower(rest_text, " returns "))?;
        (head, tail)
    };
    let condition = unfence(condition.trim());
    let value = unfence(value.trim());
    if value.is_empty() {
        return None;
    }
    let span = Span {
        source: label.to_string(),
        line: 0,
    };
    let mut effects = Vec::new();
    if !condition.is_empty() {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "guard",
            subject: condition,
            relation: "when".to_string(),
            object: String::new(),
            span: span.clone(),
        });
    }
    effects.push(Effect {
        form: String::new(),
        binders: String::new(),
        declaration: String::new(),
        kind: "return",
        subject: String::new(),
        relation: value,
        object: String::new(),
        span,
    });
    Some(Spec {
        claim: text,
        effects,
    })
}

fn split_lower<'a>(text: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let at = text.to_ascii_lowercase().find(needle)?;
    Some((&text[..at], &text[at + needle.len()..]))
}

/// The body `retif` is the prose `guard`: the condition is the subject and the
/// `then` is the code's spelling of `when`. A `guard`+`return` pair is the
/// same state contract in both projections.
pub fn canonical_state(spec: &mut Spec) {
    for effect in &mut spec.effects {
        if effect.kind == "retif" {
            effect.kind = "guard";
            effect.relation = "when".to_string();
        }
    }
}

/// A condition key: `x.is_empty()`, `the x is empty`, and `x eq empty` are the
/// same key. Equality is dropped (`==`/`eq` are the same relation); an ordered
/// comparison keeps its `<`/`>`.
pub fn condition_key(text: &str) -> String {
    let mut text = text.to_ascii_lowercase();
    // Prose absence spells the `is_none` form: `cache is absent` keys as
    // `cache.is_none()` (then `!cache` below), like the code form.
    text = text.replace(" is absent", ".is_none()");
    for from in [
        "is_empty()",
        ".is_empty()",
        "is empty",
        "isempty()",
        "isempty",
    ] {
        text = text.replace(from, "empty");
    }
    // `X.is_none()` is `!X`; `has no X` / `no X` is `!X`; `or`/`and` are the
    // boolean operators. A function name (`is_ident`) is not a spelling.
    while let Some(at) = text.find(".is_none()") {
        // The separator may be multi-byte (an ellipsis, an accented letter):
        // advance by its UTF-8 length, never by one byte.
        let start = text[..at]
            .rfind(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '.'))
            .map(|index| {
                index
                    + text[index..]
                        .chars()
                        .next()
                        .map(char::len_utf8)
                        .unwrap_or(1)
            })
            .unwrap_or(0);
        let receiver = text[start..at].to_string();
        text.replace_range(start..at + ".is_none()".len(), &format!("!{receiver}"));
    }
    // Guard triples spell relations as words (`pressure lt 10`); code spells
    // them as symbols. One canonical form: the words become symbols here,
    // so a triple and its code form key identically.
    for (from, to) in [
        (" lt ", " < "),
        (" gt ", " > "),
        (" le ", " <= "),
        (" ge ", " >= "),
        (" ne ", " != "),
        (" eq ", " == "),
    ] {
        text = text.replace(from, to);
    }
    text = text
        .replace("has no ", "!")
        .replace("is none", "!")
        .replace("no ", "!")
        .replace(" or ", "||")
        .replace(" and ", "&&")
        .replace("not ", "!")
        .replace("an ", "")
        .replace("==", "")
        .replace(" eq ", "")
        .replace("the ", "");
    text.chars()
        .filter(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '!' | '=' | '<' | '>' | '&' | '|' | '+' | '-' | '*' | '/'
                )
        })
        .collect()
}

/// The pre-condition keys of a state `Spec`: a body `retif`/`if_value`, or a
/// prose `guard` (whose subject/relation/object carry the condition).
pub fn state_guards(spec: &Spec) -> Vec<String> {
    spec.effects
        .iter()
        .filter_map(|effect| match effect.kind {
            "retif" | "if_value" => Some(condition_key(&effect.subject)),
            "guard" if effect.relation == "when" => Some(condition_key(&effect.subject)),
            "guard" => Some(condition_key(&format!(
                "{} {} {}",
                effect.subject, effect.relation, effect.object
            ))),
            _ => None,
        })
        .collect()
}

/// A sentence led by a subordinating conjunction is a complex sentence: the
/// leading clause is a condition and the matrix clause is the claim. The
/// split is the first comma at bracket/backtick depth zero; a cue with no
/// such comma is refused by name, never admitted with a fragment subject.
pub fn subordinate_lead(sentence: &str) -> Option<&'static str> {
    let first = sentence
        .split_whitespace()
        .next()?
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase();
    const CUES: [&str; 14] = [
        "when", "whenever", "if", "unless", "while", "whereas", "because", "although", "though",
        "since", "after", "before", "until", "once",
    ];
    CUES.contains(&first.as_str())
        .then_some("subordinate clause, not a simple claim")
}

/// The condition and the matrix clause of a subordinate-led sentence.
fn split_subordinate(body: &str) -> Option<(&str, &str)> {
    subordinate_lead(body)?;
    let mut depth = 0i32;
    let mut backtick = false;
    let mut comma = None;
    for (at, ch) in body.char_indices() {
        match ch {
            '`' => backtick = !backtick,
            '(' | '[' | '{' if !backtick => depth += 1,
            ')' | ']' | '}' if !backtick => depth -= 1,
            ',' if !backtick && depth == 0 => {
                comma = Some(at);
                break;
            }
            _ => {}
        }
    }
    let (condition, clause) = if let Some(comma) = comma {
        (body[..comma].trim(), body[comma + 1..].trim())
    } else {
        // `If C then S` without a comma: the correlative `then` is the
        // boundary. Only `if` has this shape; another subordinator needs its
        // comma to separate the condition.
        let first = body
            .split_whitespace()
            .next()
            .map(|word| {
                word.trim_matches(|ch: char| !ch.is_alphanumeric())
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();
        if first != "if" {
            return None;
        }
        let (condition, clause) = body.split_once(" then ")?;
        (condition.trim(), clause.trim())
    };
    // `If C, then S`: the correlative `then` is syntax, not the matrix
    // clause's subject (`then John` is not an entity).
    let clause = clause.strip_prefix("then ").unwrap_or(clause).trim();
    (!condition.is_empty() && !clause.is_empty()).then_some((condition, clause))
}

/// The condition and the matrix clause of a subordinate-led sentence. This is
/// the same split `project_claim` uses, so the claim reader and the
/// consistency reader cannot disagree about what scopes a claim.
pub fn split_condition(sentence: &str) -> Option<(&str, &str)> {
    let body = sentence.trim();
    let body = body.strip_suffix('.').unwrap_or(body);
    split_subordinate(body)
}

/// One prose derivation: a guarded claim (`when C, S`) and an asserted `C`
/// give `S`. The rule and the premise carry their own spans; the consequent is
/// the rule's claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivation {
    pub condition: String,
    pub premise: String,
    pub consequent: String,
    pub rule_span: Span,
    pub premise_span: Span,
    /// Additional premise spans for a three-premise rule (constructive dilemma).
    pub extra_spans: Vec<Span>,
    /// The consequent is also stated as the argument's conclusion (`∴ S` or
    /// `Therefore, S`): the page asserts the premises and the conclusion, and
    /// the engine derives it.
    pub stated: bool,
    /// Which inference form fired: `modus ponens` (`C -> S`, asserted `C`)
    /// or `modus tollens` (`C -> S`, asserted `not S`). One field because the
    /// report counts each form honestly, and a caller never guesses from the
    /// consequent's shape.
    pub rule: &'static str,
}

/// A sentence's conclusion lead, if any: `∴` or the conclusion
/// indicators `Therefore,`/`Thus,`/`Hence,`/`Consequently,`/`Accordingly,`/
/// `So,`/`So:`. The marker is provenance, not the subject, and a conclusion is
/// not an asserted premise.
fn conclusion_body(body: &str) -> (&str, bool) {
    if let Some(rest) = body.strip_prefix('∴') {
        return (rest.trim_start(), true);
    }
    for cue in [
        "Therefore,",
        "Thus,",
        "Hence,",
        "Consequently,",
        "Accordingly,",
        "So,",
        "So:",
    ] {
        if let Some(rest) = body.strip_prefix(cue) {
            return (rest.trim_start(), true);
        }
    }
    (body, false)
}

/// Whether a sentence is an argument's conclusion (`∴ S`, `Therefore, S`). A
/// conclusion is what the argument derives, not a premise and not an assertion.
/// Returns `true` when `conclusion_body(body).1`.
pub fn is_conclusion(sentence: &str) -> bool {
    let body = sentence.trim();
    let body = body.strip_suffix('.').unwrap_or(body);
    conclusion_body(body).1
}

/// The condition text of a guard: the leading `when`/`if` cue is the sentence's
/// syntax, not part of the proposition.
fn guard_condition(text: &str) -> String {
    let mut words = text.split_whitespace();
    let first = words.next().unwrap_or("").to_ascii_lowercase();
    const CUES: [&str; 14] = [
        "when", "whenever", "if", "unless", "while", "whereas", "because", "although", "though",
        "since", "after", "before", "until", "once",
    ];
    if CUES.contains(&first.as_str()) {
        words.collect::<Vec<_>>().join(" ")
    } else {
        text.to_string()
    }
}

/// The negation of a condition, in words: `it is raining` -> `it is not
/// raining`. The cue goes after the first auxiliary, so the stated conclusion
/// matches its own spelling; with no auxiliary the cue leads (`not P`).
fn negate_condition(text: &str) -> String {
    const AUX: [&str; 14] = [
        "is", "are", "was", "were", "am", "can", "will", "would", "has", "have", "had", "does",
        "do", "did",
    ];
    let words: Vec<&str> = text.split_whitespace().collect();
    for (at, word) in words.iter().enumerate() {
        let bare = word
            .trim_matches(|ch: char| !ch.is_alphanumeric())
            .to_ascii_lowercase();
        if AUX.contains(&bare.as_str()) {
            let mut out: Vec<String> = words[..=at].iter().map(|word| word.to_string()).collect();
            out.push("not".to_string());
            out.extend(words[at + 1..].iter().map(|word| word.to_string()));
            return out.join(" ");
        }
    }
    format!("not {text}")
}

/// Modus ponens over a document's projected claims: a guarded claim whose
/// condition is asserted elsewhere derives its consequent. The premise must be
/// a guard-free predicate claim; a second guarded claim is not an assertion.
pub fn modus_ponens(specs: &[Spec]) -> Vec<Derivation> {
    modus_ponens_in(specs, |_, _| true)
}

/// Modus ponens restricted to one argument block: a premise in another
/// paragraph is another argument or worked example, not a premise of this one.
pub fn modus_ponens_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    // A `∴ S` sentence states the conclusion to be derived, not a premise.
    let conclusions: std::collections::BTreeSet<String> = specs
        .iter()
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            (claim.form == "conclusion").then(|| {
                condition_key(&format!(
                    "{} {} {}",
                    claim.subject, claim.relation, claim.object
                ))
            })
        })
        .collect();
    let asserted: Vec<(String, &Spec)> = specs
        .iter()
        .filter(|spec| !spec.effects.iter().any(|effect| effect.kind == "guard"))
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" || claim.form == "conclusion" {
                return None;
            }
            Some((
                condition_key(&format!(
                    "{} {} {}",
                    claim.subject, claim.relation, claim.object
                )),
                spec,
            ))
        })
        .collect();
    // A repeated claim is one atom with many spans: the same condition and
    // consequent from two places is one derivation, not two.
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard") else {
            continue;
        };
        let Some(claim) = claim_effect(spec) else {
            continue;
        };
        if claim.kind != "predicate" {
            continue;
        }
        let condition = condition_key(&guard_condition(&guard.subject));
        if condition.is_empty() {
            continue;
        }
        for (key, premise) in &asserted {
            if *key != condition {
                continue;
            }
            let Some(premise_claim) = claim_effect(premise) else {
                continue;
            };
            if premise_claim.span == guard.span && premise.claim == spec.claim {
                continue;
            }
            if !same_block(&guard.span, &premise_claim.span) {
                continue;
            }
            let condition = guard_condition(&guard.subject);
            let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
            if !seen.insert((condition.clone(), consequent.clone())) {
                break;
            }
            let stated = conclusions.contains(&condition_key(&consequent));
            out.push(Derivation {
                condition,
                premise: premise.claim.clone(),
                consequent,
                rule_span: guard.span.clone(),
                premise_span: premise_claim.span.clone(),
                stated,
                extra_spans: Vec::new(),
                rule: "modus ponens",
            });
            break;
        }
    }
    out
}

/// Modus tollens: `C -> S` and an asserted `not S` give `not C`. The dual of
/// `modus_ponens`, and the form the D1 audit named as the natural book's
/// strongest sound close-miss.
pub fn modus_tollens(specs: &[Spec]) -> Vec<Derivation> {
    modus_tollens_in(specs, |_, _| true)
}

/// Modus tollens restricted to one argument block, for the same reason as
/// `modus_ponens_in`: a premise in another paragraph is another argument.
pub fn modus_tollens_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    // A `∴ S` sentence states the conclusion to be derived, not a premise.
    let conclusions: std::collections::BTreeSet<String> = specs
        .iter()
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            (claim.form == "conclusion").then(|| {
                condition_key(&format!(
                    "{} {} {}",
                    claim.subject, claim.relation, claim.object
                ))
            })
        })
        .collect();
    // An asserted negative proposition: guard-free, not a conclusion, an
    // auxiliary relation, and an explicit `not`/`never` object. A content
    // verb (`I cannot crack`) is a different clause and refuses.
    let negatives: Vec<((String, String), &Spec)> = specs
        .iter()
        .filter(|spec| !spec.effects.iter().any(|effect| effect.kind == "guard"))
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" || claim.form == "conclusion" {
                return None;
            }
            Some((negative_proposition(claim)?, spec))
        })
        .collect();
    // The dual pool: asserted positive propositions, for a negative consequent.
    let positives: Vec<((String, String), &Spec)> = specs
        .iter()
        .filter(|spec| !spec.effects.iter().any(|effect| effect.kind == "guard"))
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" || claim.form == "conclusion" {
                return None;
            }
            Some((positive_proposition(claim)?, spec))
        })
        .collect();
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard") else {
            continue;
        };
        let Some(claim) = claim_effect(spec) else {
            continue;
        };
        if claim.kind != "predicate" {
            continue;
        }
        let condition = guard_condition(&guard.subject);
        if condition.is_empty() || has_negation(&condition) {
            continue;
        }
        // A positive consequent matches an asserted negative (`C -> S`, `not
        // S`); a negative consequent matches an asserted positive (`C -> not
        // S`, `S`). Both are modus tollens.
        let (consequent_key, pool) = if let Some(key) = positive_proposition(claim) {
            (key, &negatives)
        } else if let Some(key) = negative_proposition(claim) {
            (key, &positives)
        } else {
            continue;
        };
        for (key, premise) in pool {
            if *key != consequent_key {
                continue;
            }
            let Some(premise_claim) = claim_effect(premise) else {
                continue;
            };
            if premise_claim.span == guard.span && premise.claim == spec.claim {
                continue;
            }
            if !same_block(&guard.span, &premise_claim.span) {
                continue;
            }
            let condition = guard_condition(&guard.subject);
            let consequent = negate_condition(&condition);
            if !seen.insert((condition.clone(), consequent.clone())) {
                break;
            }
            let stated = conclusions.contains(&condition_key(&consequent));
            out.push(Derivation {
                condition,
                premise: premise.claim.clone(),
                consequent,
                rule_span: guard.span.clone(),
                premise_span: premise_claim.span.clone(),
                stated,
                extra_spans: Vec::new(),
                rule: "modus tollens",
            });
            break;
        }
    }
    out
}

/// A demonstrative implication: `This implies that S` states `C -> S`, where
/// `C` is the nearest preceding admitted claim. The antecedent is the nearest
/// complete sentence (the render's own rule), not a resolved semantic
/// referent; the page asserts the implication, and the engine follows it.
pub fn demonstrative_implication(specs: &[Spec]) -> Vec<Derivation> {
    demonstrative_implication_in(specs, |_, _| true)
}

pub fn demonstrative_implication_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let conclusions: std::collections::BTreeSet<String> = specs
        .iter()
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            (claim.form == "conclusion").then(|| {
                condition_key(&format!(
                    "{} {} {}",
                    claim.subject, claim.relation, claim.object
                ))
            })
        })
        .collect();
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for at in 1..specs.len() {
        let spec = &specs[at];
        let Some(claim) = claim_effect(spec) else {
            continue;
        };
        if claim.kind != "predicate" || !claim.subject.trim().eq_ignore_ascii_case("this") {
            continue;
        }
        let relation = claim.relation.trim().to_ascii_lowercase();
        if !matches!(
            relation.as_str(),
            "implies" | "imply" | "means" | "entails" | "entail" | "suggests" | "suggest"
        ) {
            continue;
        }
        let previous = &specs[at - 1];
        if previous.effects.iter().any(|effect| effect.kind == "guard") {
            continue;
        }
        let Some(antecedent) = claim_effect(previous) else {
            continue;
        };
        if antecedent.kind != "predicate"
            || antecedent.form == "conclusion"
            || antecedent.subject.trim().eq_ignore_ascii_case("this")
            || !complete_antecedent(antecedent)
        {
            continue;
        }
        if !same_block(&claim.span, &antecedent.span) {
            continue;
        }
        let consequent = claim.object.trim();
        let consequent = consequent.strip_prefix("that ").unwrap_or(consequent);
        if consequent.is_empty() {
            continue;
        }
        let condition = format!(
            "{} {} {}",
            antecedent.subject, antecedent.relation, antecedent.object
        );
        if !seen.insert((condition.clone(), consequent.to_string())) {
            continue;
        }
        let stated = conclusions.contains(&condition_key(consequent));
        out.push(Derivation {
            condition,
            premise: previous.claim.clone(),
            consequent: consequent.to_string(),
            rule_span: claim.span.clone(),
            premise_span: antecedent.span.clone(),
            stated,
            extra_spans: Vec::new(),
            rule: "demonstrative implication",
        });
    }
    out
}

/// Disjunctive syllogism: `Either A or B` and an asserted `not A` give `B`,
/// and `not B` gives `A`. Both disjuncts must be full clauses; an elliptical
/// disjunct (`Either the butler or the gardener did it`) is a named boundary in
/// `split_disjunction`, never a guessed reconstruction.
/// A pure hypothetical syllogism: two stated conditionals `A -> B` and
/// `B -> C` give the derived conditional `A -> C`. Both premises must be rules
/// (guarded specs), not conclusions; the middle term must match exactly. The
/// derived sentence is a rule, so it never cuts a stated claim; a stated
/// conditional conclusion marks it `stated`.
pub fn hypothetical_syllogism(specs: &[Spec]) -> Vec<Derivation> {
    hypothetical_syllogism_in(specs, |_, _| true)
}

pub fn hypothetical_syllogism_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    struct Rule {
        condition: String,
        condition_key: String,
        consequent: String,
        consequent_key: String,
        span: Span,
        conclusion: bool,
    }
    let rules: Vec<Rule> = specs
        .iter()
        .filter_map(|spec| {
            let guard = spec.effects.iter().find(|effect| effect.kind == "guard")?;
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" {
                return None;
            }
            let condition = guard_condition(&guard.subject);
            if condition.is_empty() {
                return None;
            }
            let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
            if !plausible_conditional(&condition) || !plausible_conditional(&consequent) {
                return None;
            }
            Some(Rule {
                condition_key: condition_key(&condition),
                condition,
                consequent_key: condition_key(&consequent),
                consequent,
                span: guard.span.clone(),
                conclusion: claim.form == "conclusion",
            })
        })
        .collect();
    let stated: std::collections::BTreeSet<(String, String)> = rules
        .iter()
        .filter(|rule| rule.conclusion)
        .map(|rule| (rule.condition_key.clone(), rule.consequent_key.clone()))
        .collect();
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for first in &rules {
        if first.conclusion {
            continue;
        }
        for second in &rules {
            if second.conclusion || second.condition_key != first.consequent_key {
                continue;
            }
            if first.span == second.span || !same_block(&first.span, &second.span) {
                continue;
            }
            if !seen.insert((first.condition.clone(), second.consequent.clone())) {
                continue;
            }
            out.push(Derivation {
                condition: first.condition.clone(),
                premise: first.consequent.clone(),
                consequent: second.consequent.clone(),
                rule_span: second.span.clone(),
                premise_span: first.span.clone(),
                stated: stated
                    .contains(&(first.condition_key.clone(), second.consequent_key.clone())),
                extra_spans: Vec::new(),
                rule: "hypothetical syllogism",
            });
        }
    }
    out
}

/// A conditional premise is a clause, not a page fragment: a side longer than
/// this many words is an extraction/layout artifact and is refused by name.
fn plausible_conditional(text: &str) -> bool {
    !text.is_empty() && text.split_whitespace().count() <= 40
}

/// Contraposition: a stated conditional `A -> B` gives the derived
/// conditional `not B -> not A`. The receipt cites the antecedent guard and the
/// consequent claim of the same sentence; a conditional whose antecedent or
/// consequent is already negative is a named refusal in this slice.
pub fn contraposition(specs: &[Spec]) -> Vec<Derivation> {
    contraposition_in(specs, |_, _| true)
}

pub fn contraposition_in(
    specs: &[Spec],
    _same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let stated: std::collections::BTreeSet<(String, String)> = specs
        .iter()
        .filter_map(|spec| {
            let guard = spec.effects.iter().find(|effect| effect.kind == "guard")?;
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" || claim.form != "conclusion" {
                return None;
            }
            let condition = guard_condition(&guard.subject);
            let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
            Some((condition_key(&condition), condition_key(&consequent)))
        })
        .collect();
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard") else {
            continue;
        };
        let Some(claim) = claim_effect(spec) else {
            continue;
        };
        if claim.kind != "predicate" || claim.form == "conclusion" {
            continue;
        }
        let antecedent = guard_condition(&guard.subject);
        if antecedent.is_empty() || has_negation(&antecedent) {
            continue;
        }
        let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
        if has_negation(&consequent)
            || !plausible_conditional(&antecedent)
            || !plausible_conditional(&consequent)
        {
            continue;
        }
        let condition = format!("not {consequent}");
        let negative = format!("not {antecedent}");
        if !seen.insert((condition.clone(), negative.clone())) {
            continue;
        }
        out.push(Derivation {
            condition: condition.clone(),
            premise: consequent,
            consequent: negative.clone(),
            rule_span: claim.span.clone(),
            premise_span: guard.span.clone(),
            stated: stated.contains(&(condition_key(&condition), condition_key(&negative))),
            extra_spans: Vec::new(),
            rule: "contraposition",
        });
    }
    out
}

/// A constructive dilemma: a disjunction `A or B`, a conditional `A -> C`,
/// and a conditional `B -> D` give `C or D`. All three supports are cited; the
/// third is `extra_spans`, so the receipt never loses a premise.
pub fn constructive_dilemma(specs: &[Spec]) -> Vec<Derivation> {
    constructive_dilemma_in(specs, |_, _| true)
}

pub fn constructive_dilemma_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    struct Rule {
        condition_key: String,
        consequent: String,
        span: Span,
    }
    let rules: Vec<Rule> = specs
        .iter()
        .filter_map(|spec| {
            let guard = spec.effects.iter().find(|effect| effect.kind == "guard")?;
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" || claim.form == "conclusion" {
                return None;
            }
            let condition = guard_condition(&guard.subject);
            let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
            if !plausible_conditional(&condition) || !plausible_conditional(&consequent) {
                return None;
            }
            Some(Rule {
                condition_key: condition_key(&condition),
                consequent,
                span: guard.span.clone(),
            })
        })
        .collect();
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(disjunction) = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "disjunction")
        else {
            continue;
        };
        let left = disjunction.subject.trim();
        let right = disjunction.object.trim();
        let (Some(left_rule), Some(right_rule)) = (
            rules
                .iter()
                .find(|rule| rule.condition_key == condition_key(left)),
            rules
                .iter()
                .find(|rule| rule.condition_key == condition_key(right)),
        ) else {
            continue;
        };
        if !same_block(&disjunction.span, &left_rule.span)
            || !same_block(&disjunction.span, &right_rule.span)
        {
            continue;
        }
        let condition = format!("Either {left} or {right}");
        let consequent = format!("{} or {}", left_rule.consequent, right_rule.consequent);
        if !seen.insert((condition.clone(), consequent.clone())) {
            continue;
        }
        out.push(Derivation {
            condition,
            premise: format!(
                "{left} -> {}; {right} -> {}",
                left_rule.consequent, right_rule.consequent
            ),
            consequent,
            rule_span: left_rule.span.clone(),
            premise_span: disjunction.span.clone(),
            extra_spans: vec![right_rule.span.clone()],
            stated: false,
            rule: "constructive dilemma",
        });
    }
    out
}

/// A destructive dilemma: `A -> B`, `C -> D`, and `not B or not D` give
/// `not A or not C`. The three supports are cited, the third in `extra_spans`.
pub fn destructive_dilemma(specs: &[Spec]) -> Vec<Derivation> {
    destructive_dilemma_in(specs, |_, _| true)
}

/// The positive base of a negated clause: `not B` -> `B`; `X is not Y` -> `X
/// is Y`; any other shape is `None` (a named refusal).
fn negated_base(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("not ") {
        return Some(text[4..].trim().to_string());
    }
    let at = lower.find(" not ")?;
    Some(format!("{} {}", text[..at].trim(), text[at + 5..].trim()))
}

pub fn destructive_dilemma_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    struct Rule {
        consequent_key: String,
        condition: String,
        span: Span,
    }
    let rules: Vec<Rule> = specs
        .iter()
        .filter_map(|spec| {
            let guard = spec.effects.iter().find(|effect| effect.kind == "guard")?;
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" || claim.form == "conclusion" {
                return None;
            }
            let condition = guard_condition(&guard.subject);
            let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
            if !plausible_conditional(&condition) || !plausible_conditional(&consequent) {
                return None;
            }
            Some(Rule {
                consequent_key: condition_key(&consequent),
                condition,
                span: guard.span.clone(),
            })
        })
        .collect();
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(disjunction) = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "disjunction")
        else {
            continue;
        };
        let left = disjunction.subject.trim();
        let right = disjunction.object.trim();
        let (Some(left_base), Some(right_base)) = (negated_base(left), negated_base(right)) else {
            continue;
        };
        let (Some(left_rule), Some(right_rule)) = (
            rules
                .iter()
                .find(|rule| rule.consequent_key == condition_key(&left_base)),
            rules
                .iter()
                .find(|rule| rule.consequent_key == condition_key(&right_base)),
        ) else {
            continue;
        };
        if !same_block(&disjunction.span, &left_rule.span)
            || !same_block(&disjunction.span, &right_rule.span)
        {
            continue;
        }
        let condition = format!("Either {left} or {right}");
        let consequent = format!(
            "not {} or not {}",
            left_rule.condition, right_rule.condition
        );
        if !seen.insert((condition.clone(), consequent.clone())) {
            continue;
        }
        out.push(Derivation {
            condition,
            premise: format!(
                "{} -> {left_base}; {} -> {right_base}",
                left_rule.condition, right_rule.condition
            ),
            consequent,
            rule_span: left_rule.span.clone(),
            premise_span: disjunction.span.clone(),
            extra_spans: vec![right_rule.span.clone()],
            stated: false,
            rule: "destructive dilemma",
        });
    }
    out
}

/// Absorption: a stated conditional `A -> B` gives `A -> (A and B)`. The
/// derived conditional is a rule, not a claim; the two spans are the guard and
/// the consequent of the premise.
pub fn absorption(specs: &[Spec]) -> Vec<Derivation> {
    absorption_in(specs, |_, _| true)
}

pub fn absorption_in(
    specs: &[Spec],
    _same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard") else {
            continue;
        };
        let Some(claim) = claim_effect(spec) else {
            continue;
        };
        if claim.kind != "predicate" || claim.form == "conclusion" {
            continue;
        }
        let antecedent = guard_condition(&guard.subject);
        let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
        if !plausible_conditional(&antecedent) || !plausible_conditional(&consequent) {
            continue;
        }
        let conjunction = format!("{antecedent} and {consequent}");
        if !seen.insert((antecedent.clone(), conjunction.clone())) {
            continue;
        }
        out.push(Derivation {
            condition: antecedent,
            premise: consequent,
            consequent: conjunction,
            rule_span: claim.span.clone(),
            premise_span: guard.span.clone(),
            extra_spans: Vec::new(),
            stated: false,
            rule: "absorption",
        });
    }
    out
}

/// Exportation: `(A and B) -> C` gives `A -> (B -> C)`. The premise's guard
/// is a two-part conjunction; the receipt cites the guard and the consequent.
pub fn exportation(specs: &[Spec]) -> Vec<Derivation> {
    exportation_in(specs, |_, _| true)
}

pub fn exportation_in(
    specs: &[Spec],
    _same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard") else {
            continue;
        };
        let Some(claim) = claim_effect(spec) else {
            continue;
        };
        if claim.kind != "predicate" || claim.form == "conclusion" {
            continue;
        }
        let condition = guard_condition(&guard.subject);
        let Some((left, right)) = condition.split_once(" and ") else {
            continue;
        };
        let left = left.trim().trim_end_matches(',');
        let right = right.trim().trim_end_matches(',');
        let consequent = format!("{} {} {}", claim.subject, claim.relation, claim.object);
        if left.is_empty()
            || right.is_empty()
            || !plausible_conditional(left)
            || !plausible_conditional(right)
            || !plausible_conditional(&consequent)
        {
            continue;
        }
        let derived = format!("{right} -> {consequent}");
        if !seen.insert((left.to_string(), derived.clone())) {
            continue;
        }
        out.push(Derivation {
            condition: left.to_string(),
            premise: consequent,
            consequent: derived,
            rule_span: claim.span.clone(),
            premise_span: guard.span.clone(),
            extra_spans: Vec::new(),
            stated: false,
            rule: "exportation",
        });
    }
    out
}

/// Material implication: `Either not A or B` gives the conditional `A -> B`.
/// The one premise is the disjunction; the consequence is the conditional.
pub fn material_implication(specs: &[Spec]) -> Vec<Derivation> {
    material_implication_in(specs, |_, _| true)
}

pub fn material_implication_in(
    specs: &[Spec],
    _same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(disjunction) = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "disjunction")
        else {
            continue;
        };
        let left = disjunction.subject.trim();
        let right = disjunction.object.trim();
        let Some(antecedent) = negated_base(left) else {
            continue;
        };
        if has_negation(right)
            || !plausible_conditional(&antecedent)
            || !plausible_conditional(right)
        {
            continue;
        }
        if !seen.insert((antecedent.clone(), right.to_string())) {
            continue;
        }
        out.push(Derivation {
            condition: antecedent,
            premise: format!("Either {left} or {right}"),
            consequent: right.to_string(),
            rule_span: disjunction.span.clone(),
            premise_span: disjunction.span.clone(),
            extra_spans: Vec::new(),
            stated: false,
            rule: "material implication",
        });
    }
    out
}

/// Double negation: a predicate whose object is `not not X` gives the same
/// predicate with `X`. The two spans are the premise claim and its object.
fn double_negated(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("not not ") {
        return Some(text[8..].trim().to_string());
    }
    let at = lower.find(" not not ")?;
    Some(format!("{} {}", text[..at].trim(), text[at + 9..].trim()))
}

pub fn double_negation(specs: &[Spec]) -> Vec<Derivation> {
    double_negation_in(specs, |_, _| true)
}

pub fn double_negation_in(
    specs: &[Spec],
    _same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(claim) = claim_effect(spec) else {
            continue;
        };
        if claim.kind != "predicate" || claim.form == "conclusion" {
            continue;
        }
        let Some(positive) = double_negated(&claim.object) else {
            continue;
        };
        let premise = format!("{} {} {}", claim.subject, claim.relation, claim.object);
        let consequent = format!("{} {} {}", claim.subject, claim.relation, positive);
        if !seen.insert((premise.clone(), consequent.clone())) {
            continue;
        }
        out.push(Derivation {
            condition: consequent.clone(),
            premise,
            consequent,
            rule_span: claim.span.clone(),
            premise_span: claim.span.clone(),
            extra_spans: Vec::new(),
            stated: false,
            rule: "double negation",
        });
    }
    out
}

pub fn disjunctive_syllogism(specs: &[Spec]) -> Vec<Derivation> {
    disjunctive_syllogism_in(specs, |_, _| true)
}

pub fn disjunctive_syllogism_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let conclusions: std::collections::BTreeSet<String> = specs
        .iter()
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            (claim.form == "conclusion").then(|| {
                condition_key(&format!(
                    "{} {} {}",
                    claim.subject, claim.relation, claim.object
                ))
            })
        })
        .collect();
    // Asserted negative premises, keyed by their positive full proposition.
    let negatives: Vec<(String, &Spec)> = specs
        .iter()
        .filter(|spec| !spec.effects.iter().any(|effect| effect.kind == "guard"))
        .filter_map(|spec| {
            let claim = claim_effect(spec)?;
            if claim.kind != "predicate" || claim.form == "conclusion" {
                return None;
            }
            Some((positive_claim_key(claim)?, spec))
        })
        .collect();
    let mut seen: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for spec in specs {
        let Some(disjunction) = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "disjunction")
        else {
            continue;
        };
        let left = disjunction.subject.trim();
        let right = disjunction.object.trim();
        let left_key = condition_key(left);
        let right_key = condition_key(right);
        for (premise_key, premise) in &negatives {
            let derived = if *premise_key == left_key {
                right
            } else if *premise_key == right_key {
                left
            } else {
                continue;
            };
            let Some(premise_claim) = claim_effect(premise) else {
                continue;
            };
            if !same_block(&disjunction.span, &premise_claim.span) {
                continue;
            }
            let condition = format!("Either {left} or {right}");
            if !seen.insert((condition.clone(), derived.to_string())) {
                break;
            }
            let stated = conclusions.contains(&condition_key(derived));
            out.push(Derivation {
                condition,
                premise: premise.claim.clone(),
                consequent: derived.to_string(),
                rule_span: disjunction.span.clone(),
                premise_span: premise_claim.span.clone(),
                stated,
                extra_spans: Vec::new(),
                rule: "disjunctive syllogism",
            });
            break;
        }
    }
    out
}

/// The full positive key of an asserted negative claim (`The butler is not
/// guilty` -> `the butler is guilty`).
fn positive_claim_key(claim: &Effect) -> Option<String> {
    if claim.kind != "predicate" || !auxiliary(&claim.relation.to_ascii_lowercase()) {
        return None;
    }
    let subject = strip_reference(claim.subject.trim());
    if subject.is_empty() || has_negation(subject) {
        return None;
    }
    let positive = positive_object(claim.object.trim())?;
    if positive.is_empty() || has_negation(positive) {
        return None;
    }
    Some(condition_key(&format!(
        "{subject} {} {positive}",
        claim.relation
    )))
}

/// Every prose derivation: modus ponens, then modus tollens, then a
/// demonstrative implication, then a hypothetical syllogism, then a
/// contraposition, the two dilemmas, absorption, exportation, material
/// implication, double negation, then a disjunctive syllogism. One entry per
/// rule
/// and conclusion, each carrying its form and both citations.
pub fn derivations(specs: &[Spec]) -> Vec<Derivation> {
    derivations_in(specs, |_, _| true)
}

pub fn derivations_in(
    specs: &[Spec],
    same_block: impl Fn(&Span, &Span) -> bool,
) -> Vec<Derivation> {
    let mut out = modus_ponens_in(specs, &same_block);
    out.extend(modus_tollens_in(specs, &same_block));
    out.extend(demonstrative_implication_in(specs, &same_block));
    out.extend(hypothetical_syllogism_in(specs, &same_block));
    out.extend(contraposition_in(specs, &same_block));
    out.extend(constructive_dilemma_in(specs, &same_block));
    out.extend(destructive_dilemma_in(specs, &same_block));
    out.extend(absorption_in(specs, &same_block));
    out.extend(exportation_in(specs, &same_block));
    out.extend(material_implication_in(specs, &same_block));
    out.extend(double_negation_in(specs, &same_block));
    out.extend(disjunctive_syllogism_in(specs, same_block));
    out
}

/// A demonstrative implication's antecedent must be a complete declarative
/// claim, not a relative/subordinate fragment (`that it too changes ...`) or
/// an imperative (`Assume further ...`). The nearest sentence is only an
/// antecedent when it states a proposition.
fn complete_antecedent(claim: &Effect) -> bool {
    let subject = claim.subject.trim().to_ascii_lowercase();
    let first = subject.split_whitespace().next().unwrap_or("");
    !matches!(
        first,
        "that"
            | "which"
            | "who"
            | "whom"
            | "whose"
            | "and"
            | "but"
            | "or"
            | "so"
            | "because"
            | "if"
            | "while"
            | "when"
            | "where"
            | "as"
            | "then"
            | "thus"
            | "therefore"
            | "assume"
            | "let"
            | "consider"
            | "suppose"
            | "take"
            | "note"
            | "see"
            | "imagine"
            | "to"
    )
}

/// The `(subject, object)` of a positive proposition with an auxiliary
/// relation, or `None` if the clause is negative or its relation is a content
/// verb. The auxiliary is the copula or modal, so its tense/mood is not the
/// proposition's identity; the interval law owns a state change over time.
fn positive_proposition(claim: &Effect) -> Option<(String, String)> {
    if !auxiliary(&claim.relation.to_ascii_lowercase()) {
        return None;
    }
    let subject = strip_reference(claim.subject.trim());
    let object = claim.object.trim();
    if subject.is_empty() || object.is_empty() {
        return None;
    }
    if has_negation(subject) || has_negation(object) {
        return None;
    }
    Some((condition_key(subject), condition_key(object)))
}

/// The positive `(subject, object)` a negative proposition denies. The
/// negation must be an explicit `not`/`never` before the object; a negated
/// subject (`No trees ...`) or a content-verb negation (`cannot crack`) is a
/// different clause and refuses.
fn negative_proposition(claim: &Effect) -> Option<(String, String)> {
    if !auxiliary(&claim.relation.to_ascii_lowercase()) {
        return None;
    }
    let subject = strip_reference(claim.subject.trim());
    if subject.is_empty() || has_negation(subject) {
        return None;
    }
    let positive = positive_object(claim.object.trim())?;
    if positive.is_empty() || has_negation(positive) {
        return None;
    }
    Some((condition_key(subject), condition_key(positive)))
}

/// The predicate a negative object denies. `not X` and `never X` are direct;
/// `not, in general, X` / `not, however, X` puts a parenthetical adverb pair
/// between the negation and the predicate, and the adverb is not the
/// proposition (`j° is not, in general, positive definite` denies `positive
/// definite`).
fn positive_object(object: &str) -> Option<&str> {
    if let Some(rest) = object.strip_prefix("not ") {
        return Some(rest);
    }
    if let Some(rest) = object.strip_prefix("never ") {
        return Some(rest);
    }
    let rest = object.strip_prefix("not, ")?;
    let (_, after) = rest.split_once(", ")?;
    Some(after)
}

/// A trailing reference adjunct (`X as given in (11.2)`) is not the subject:
/// the proposition is about `X`, and the reference is provenance.
fn strip_reference(subject: &str) -> &str {
    for cue in [
        " as given in ",
        " as shown in ",
        " as defined in ",
        " as described in ",
        " as noted in ",
        " as in ",
    ] {
        if let Some(at) = subject.find(cue) {
            return subject[..at].trim();
        }
    }
    subject
}

/// Whether a text carries an explicit negation cue. The cue is a whole word,
/// never a substring (`notable` is not a denial).
fn has_negation(text: &str) -> bool {
    let lower = format!(" {} ", text.to_ascii_lowercase());
    lower.contains(" not ")
        || lower.contains(" never ")
        || lower.contains("n't ")
        || lower.contains("cannot ")
}

/// The effect that states the claim: a predicate or a return, never the guard
/// that scopes it. A spec with no claim effect states no claim.
pub fn claim_effect(spec: &Spec) -> Option<&Effect> {
    spec.effects.iter().find(|effect| effect.kind != "guard")
}

/// A leading discourse connective is provenance, not the claim's subject.
fn strip_discourse(body: &str) -> &str {
    for cue in [
        "But, ",
        "However, ",
        "Thus, ",
        "So, ",
        "Therefore, ",
        "Hence, ",
        "Consequently, ",
        "Accordingly, ",
        "Moreover, ",
        "Nevertheless, ",
        "Nonetheless, ",
    ] {
        if let Some(rest) = body.strip_prefix(cue) {
            return rest.trim_start();
        }
    }
    body
}

/// `It is clear that S` asserts `S`: the evidential frame is meta-discourse,
/// not the claim. The cue set is closed and factive; `it is possible that S`
/// is not one, so it stays a statement about possibility.
/// A negative factive frame: `It is false that S` / `not the case that S` /
/// `not true that S` is the negation of `S`.
fn negative_factive(body: &str) -> Option<&str> {
    let lower = body.to_ascii_lowercase();
    for cue in [
        "it is false that ",
        "it's false that ",
        "it is not the case that ",
        "it's not the case that ",
        "it is not true that ",
        "it's not true that ",
    ] {
        if lower.starts_with(cue) {
            return Some(body[cue.len()..].trim());
        }
    }
    None
}

fn split_factive(body: &str) -> Option<&str> {
    let lower = body.to_ascii_lowercase();
    for cue in [
        "clear", "evident", "obvious", "certain", "true", "apparent", "plain",
    ] {
        let prefix = format!("it is {cue} that ");
        if lower.starts_with(&prefix) {
            return Some(body[prefix.len()..].trim());
        }
    }
    None
}

/// A modal conditional: `C would require that S` / `C implies that S` is
/// `C -> S`, a necessary condition. The purpose form (`in order to C ... would
/// require that S`) names the condition after `in order to`; the matrix
/// subject (`this`) is not the condition.
fn split_modal(body: &str) -> Option<(&str, &str)> {
    const CUES: [&str; 6] = [
        " would require that ",
        " would imply that ",
        " requires that ",
        " require that ",
        " implies that ",
        " imply that ",
    ];
    let mut found: Option<(usize, usize)> = None;
    for cue in CUES {
        if let Some(at) = body.find(cue) {
            found = Some((at, cue.len()));
            break;
        }
    }
    let (at, len) = found?;
    let clause = body[at + len..].trim();
    let condition = clean_condition(&body[..at])?;
    (!clause.is_empty()).then_some((condition, clause))
}

/// The condition of a modal conditional: a purpose clause (`in order to C`)
/// names it; a trailing demonstrative is the matrix subject, not the
/// condition. A comma or a long preamble is a different clause and refuses.
fn clean_condition(left: &str) -> Option<&str> {
    let mut text = left.trim();
    for cue in ["in order to ", "so that "] {
        if let Some(at) = text.rfind(cue) {
            text = &text[at + cue.len()..];
            break;
        }
    }
    for tail in [" this", " that", " it"] {
        if let Some(stripped) = text.strip_suffix(tail) {
            text = stripped.trim_end();
            break;
        }
    }
    // A bare demonstrative is an anaphor, not a condition: `This implies that
    // S` is the anaphoric law's input, never a purpose conditional.
    if matches!(text.to_ascii_lowercase().as_str(), "this" | "that" | "it") {
        return None;
    }
    if text.is_empty() || text.contains(',') || text.split_whitespace().count() > 12 {
        return None;
    }
    Some(text)
}

/// A full-clause disjunction: `Either A or B` where both sides carry a verb.
/// An elliptical disjunct (`Either the butler or the gardener did it`, `Either
/// Elizabeth is in Massachusetts or in DC`) shares a subject or predicate; the
/// reader cannot reconstruct it without guessing, so it is a named boundary.
fn split_disjunction<'a>(
    body: &'a str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<(&'a str, &'a str)> {
    let lower = body.to_ascii_lowercase();
    // `Either A or B` and a bare `A or B` are one disjunction when both sides
    // carry a finite verb. A subordinate-led body (`If A or B, then C`) is left
    // to `split_subordinate`; a quoted or long side is an extraction fragment,
    // not a matrix disjunct.
    let bare = !lower.starts_with("either ");
    if bare {
        let first = lower.split_whitespace().next().unwrap_or("");
        if matches!(
            first,
            "if" | "when"
                | "whenever"
                | "unless"
                | "while"
                | "whereas"
                | "because"
                | "although"
                | "though"
                | "since"
                | "after"
                | "before"
                | "until"
                | "once"
        ) {
            return None;
        }
    }
    let rest = if bare { body } else { &body["either ".len()..] };
    // `A, or B, or both` is a two-way disjunction with an additive tail, not a
    // third disjunct. Strip the idiom before the two-way split; a trailing
    // comma is punctuation, not a conjunct.
    let rest = rest.trim();
    let rest = rest
        .strip_suffix(", or both")
        .or_else(|| rest.strip_suffix(" or both"))
        .unwrap_or(rest);
    let at = rest.find(" or ")?;
    let left = rest[..at].trim().trim_end_matches(',');
    let right = rest[at + " or ".len()..].trim().trim_end_matches(',');
    if left.is_empty()
        || right.is_empty()
        || left.contains('"')
        || right.contains('"')
        || !plausible_conditional(left)
        || !plausible_conditional(right)
    {
        return None;
    }
    let has_verb = |text: &str| {
        text.split_whitespace().any(|word| {
            let bare = word
                .trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_ascii_lowercase();
            auxiliary(&bare) || is_verb_form(&bare, is_verb)
        })
    };
    (has_verb(left) && has_verb(right)).then_some((left, right))
}

/// One decomposed conditional sentence (P6.1 guard extraction): the
/// condition in code-ish text, the main clause's fenced value when it
/// returns one, and the main clause text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedGuard {
    pub condition: String,
    pub value: Option<String>,
    pub main: String,
}

fn guard_has_verb(text: &str, is_verb: &dyn Fn(&str) -> bool) -> bool {
    text.split_whitespace().any(|token| {
        let bare = token
            .trim_matches(|ch: char| !ch.is_alphanumeric())
            .to_ascii_lowercase();
        !bare.is_empty() && (auxiliary(&bare) || is_verb_form(&bare, is_verb))
    })
}

/// Normalize a prose condition toward code spelling: declared comparative
/// rows only — `is below` is `<`, `is at least` is `>=` — plus the leading
/// article dropped. Everything else is kept verbatim for `condition_key`.
/// One condition decomposed structurally: subject, polarity, relation,
/// object. The alignment cone's canonical form — prose conditions and code
/// conditions meet here component-wise instead of by spelling accident.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionQuad {
    pub subject: String,
    pub negated: bool,
    pub relation: String,
    pub object: String,
}

/// A literal-set membership leaf: `[lits].iter().any(|v| haystack.contains(v))`.
/// Returns (haystack, literals). Only this admitted head shape decomposes.
fn membership_leaf(body: &str) -> Option<(String, Vec<String>)> {
    let open = body.find('[')?;
    let close = body[open..].find(']')? + open;
    let tail = body[close + 1..].trim_start();
    if !tail.starts_with(".iter().any(") {
        return None;
    }
    let contains_at = tail.find(".contains")?;
    let before = tail[..contains_at].trim();
    // The receiver is the token right before `.contains`, after the
    // closure's `|v|` binder: `|cue| lower.contains` -> `lower`.
    let haystack = before
        .split('|')
        .next_back()
        .unwrap_or(before)
        .trim()
        .trim_start_matches('(')
        .trim();
    let haystack = haystack
        .split_whitespace()
        .next_back()
        .unwrap_or(haystack)
        .trim_matches(|ch: char| ch == '(' || ch == ')');
    let literals: Vec<String> = body[open + 1..close]
        .split(',')
        .map(|part| part.trim().trim_matches('"').to_string())
        .filter(|part| !part.is_empty())
        .collect();
    (!literals.is_empty() && !haystack.is_empty()).then_some((haystack.to_string(), literals))
}

fn quad_code_relation(method: &str) -> Option<&'static str> {
    match method {
        "is_empty" => Some("empty"),
        "is_none" => Some("absent"),
        "is_some" => Some("present"),
        _ => None,
    }
}

/// Decompose a condition (prose or code-shaped) into its quad. Prose goes
/// through the extraction normalizer first, so `is below`/`is empty`/
/// `is absent` arrive as code forms; copula-only relations canonicalize to
/// the empty relation with the classification as object, matching the
/// `is_<noun>(arg)` code form. `None` when no relation structure exists.
fn strip_one(text: &str) -> &str {
    let text = text.trim();
    let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) else {
        return text;
    };
    let mut depth = 0i32;
    for ch in inner.chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return text;
                }
            }
            _ => {}
        }
    }
    if depth == 0 { inner } else { text }
}

pub fn condition_quad(
    text: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<ConditionQuad> {
    let normalized = normalize_extracted_condition(text);
    let t = normalized.trim().trim_matches('`').trim();
    if t.is_empty() {
        return None;
    }
    // Code forms first: `!x`, `x.method()`, `f(x)`, `x <op> y`.
    let (negated, rest) = match t.strip_prefix('!') {
        Some(rest) => (true, rest.trim().trim_matches(|ch| ch == '(' || ch == ')')),
        None => (false, t),
    };
    // Admitted body shapes (P8 judgment gate): a literal-set membership
    // `[lits].iter().any(|v| haystack.contains(v))` reads as
    // haystack-contains; a call-then-`.is_some_and(closure)` reads as
    // present over the call. Both are single leaves: no closure body is
    // judged, only the admitted head shape.
    if let Some((haystack, _lits)) = membership_leaf(rest) {
        return Some(ConditionQuad {
            subject: haystack,
            negated,
            relation: "contains".to_string(),
            object: String::new(),
        });
    }
    // Admitted body shapes (P8 judgment gate): a `matches!(x, pat)`
    // leaf reads as present over x; a disjunction of helper calls
    // `f(a) || g(a) || …` reads as present over the shared argument.
    if rest.starts_with("matches!(") {
        let inner = rest.trim_start_matches("matches!(").trim_end_matches(')');
        let subject = inner.split(',').next().unwrap_or(inner).trim();
        if !subject.is_empty() {
            return Some(ConditionQuad {
                subject: subject.replace('.', " "),
                negated,
                relation: "present".to_string(),
                object: String::new(),
            });
        }
    }
    // Conjunctive call-chain: `f(a) && g(a) && …` over one shared
    // argument reads as present over that argument.
    if rest.contains("&&") && !rest.contains("||") {
        let unwrapped = strip_one(rest);
        let arms: Vec<&str> = unwrapped
            .split("&&")
            .map(|part| strip_one(strip_one(part.trim())))
            .collect();
        let call_shape = |call: &str| -> Option<(String, String)> {
            let call = call.trim().trim_start_matches('(').trim_end_matches(')');
            let open = call.find('(')?;
            let base = call[..open].trim();
            let arg = call[open + 1..call.rfind(')')?].trim();
            // Shared argument: the receiver's tail field or the single arg.
            let shared = arg
                .rsplit('.')
                .next()
                .unwrap_or(arg)
                .trim_matches(|ch: char| ch == '(' || ch == ')');
            let shared = if shared.is_empty() { arg } else { shared };
            (!base.is_empty() && !shared.is_empty()).then(|| (base.to_string(), shared.to_string()))
        };
        if arms.len() >= 2
            && let Some((_, first_arg)) = call_shape(arms[0])
            && arms[1..]
                .iter()
                .all(|arm| call_shape(arm).is_some_and(|(_, arg)| arg == first_arg))
        {
            return Some(ConditionQuad {
                subject: first_arg,
                negated,
                relation: "present".to_string(),
                object: String::new(),
            });
        }
        // Receiver-pair form: every arm mentions both members of a
        // receiver pair (`self.x`/`other.x`, or args `self.x, other.x`)
        // — the conjunction reads as present over the pair subject.
        let pair_of = |arm: &str| -> Option<String> {
            ["self", "other"]
                .iter()
                .all(|name| arm.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_').any(|tok| tok == *name))
                .then(|| "self other".to_string())
        };
        if arms.len() >= 2
            && let Some(first) = pair_of(arms[0])
            && arms[1..]
                .iter()
                .all(|arm| pair_of(arm).as_deref() == Some(first.as_str()))
        {
            return Some(ConditionQuad {
                subject: first,
                negated,
                relation: "present".to_string(),
                object: String::new(),
            });
        }
        // Receiver form: every arm mentions the same receiver head
        // (`self.x`, `x.y`, …) — present over that receiver.
        let receiver_of = |arm: &str| -> Option<String> {
            let head = arm.split('(').next()?.trim();
            let receiver = head.split('.').next()?.trim();
            (!receiver.is_empty()).then(|| receiver.to_string())
        };
        if arms.len() >= 2
            && let Some(first) = receiver_of(arms[0])
            && arms[1..]
                .iter()
                .all(|arm| receiver_of(arm).as_deref() == Some(first.as_str()))
        {
            return Some(ConditionQuad {
                subject: first,
                negated,
                relation: "present".to_string(),
                object: String::new(),
            });
        }
    }
    // Disjunctive contains-chain: `haystack.contains(a) || haystack.contains(b)`
    // reads as contains over the shared haystack.
    if rest.contains("||") && rest.contains(".contains(") && !rest.contains("&&") {
        let unwrapped = rest.trim().trim_start_matches('(').trim_end_matches(')');
        let arms: Vec<&str> = unwrapped
            .split("||")
            .map(|part| part.trim().trim_start_matches('(').trim_end_matches(')').trim())
            .collect();
        let haystack_of = |arm: &str| -> Option<String> {
            let at = arm.find(".contains(")?;
            let haystack = arm[..at].trim();
            (!haystack.is_empty()).then(|| haystack.to_string())
        };
        if arms.len() >= 2
            && let Some(first) = haystack_of(arms[0])
            && arms[1..].iter().all(|arm| haystack_of(arm).as_deref() == Some(first.as_str()))
        {
            return Some(ConditionQuad {
                subject: first,
                negated,
                relation: "contains".to_string(),
                object: String::new(),
            });
        }
    }
    if rest.contains("||") && !rest.contains("&&") {
        // Repeatedly unwrap balanced outer parens (the reader emits
        // fully-parenthesized nested chains) before segmenting.
        let rest_unwrapped = {
            let mut current = rest;
            loop {
                let next = strip_one(current);
                if next == current {
                    break current;
                }
                current = next;
            }
        };
        let unwrapped = strip_one(rest_unwrapped);
        // Split on top-level `||` only (depth 0), recursively flattening
        // nested segments, so every arm keeps its parentheses intact
        // for the shape check.
        fn flatten_or<'a>(text: &'a str, out: &mut Vec<&'a str>) {
            let mut current = text.trim();
            loop {
                let next = strip_one(current);
                if next == current {
                    break;
                }
                current = next;
            }
            let mut depth = 0i32;
            let bytes = current.as_bytes();
            let mut start = 0usize;
            let mut i = 0usize;
            let mut split_any = false;
            while i < bytes.len() {
                match bytes[i] {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    b'|' if depth == 0 && current[i..].starts_with("||") => {
                        out.push(current[start..i].trim());
                        i += 2;
                        start = i;
                        split_any = true;
                        continue;
                    }
                    _ => {}
                }
                i += 1;
            }
            if split_any {
                out.push(current[start..].trim());
            } else {
                out.push(current);
            }
            // Recurse: nested segments may still contain top-level `||`.
            let snapshot: Vec<&str> = std::mem::take(out);
            for part in snapshot {
                let mut inner: Vec<&str> = Vec::new();
                let mut stripped = part;
                loop {
                    let next = strip_one(stripped);
                    if next == stripped {
                        break;
                    }
                    stripped = next;
                }
                let mut split_inner = false;
                {
                    let mut depth = 0i32;
                    let bytes = stripped.as_bytes();
                    let mut i = 0usize;
                    while i < bytes.len() {
                        match bytes[i] {
                            b'(' => depth += 1,
                            b')' => depth -= 1,
                            b'|' if depth == 0 && stripped[i..].starts_with("||") => {
                                split_inner = true;
                                break;
                            }
                            _ => {}
                        }
                        i += 1;
                    }
                }
                if split_inner {
                    flatten_or(part, &mut inner);
                    out.extend(inner);
                } else {
                    out.push(part);
                }
            }
        }
        let calls: Vec<&str> = {
            let mut flat: Vec<&str> = Vec::new();
            flatten_or(unwrapped, &mut flat);
            flat.into_iter()
                .flat_map(|part| {
                    let mut inner: Vec<&str> = Vec::new();
                    flatten_or(part, &mut inner);
                    inner
                })
                .map(|part| {
                    let mut current = part.trim();
                    loop {
                        let next = strip_one(current);
                        if next == current {
                            break current;
                        }
                        current = next;
                    }
                })
                .collect::<Vec<&str>>()
        };
        let call_shape = |call: &str| {
            let call = strip_one(call.trim());
            let open = call.find('(')?;
            let callee = call[..open].trim();
            let arg = call[open + 1..call.rfind(')')?]
                .trim()
                .trim_start_matches('(')
                .trim_end_matches(')');
            (!callee.is_empty() && !arg.is_empty()).then(|| (callee.to_string(), arg.to_string()))
        };
        if calls.len() >= 2
            && let Some((_, first_arg)) = call_shape(calls[0])
            && calls[1..].iter().all(|call| {
                call_shape(call).is_some_and(|(_, arg)| arg == first_arg)
            })
        {
            return Some(ConditionQuad {
                subject: first_arg,
                negated,
                relation: "present".to_string(),
                object: String::new(),
            });
        }
    }
    if rest.contains(".is_some_and(") {
        // `call.is_some_and(|v| ...)` reads as present over the call;
        // the closure body is not judged.
        let call = rest.split(".is_some_and(").next().unwrap_or(rest).trim();
        if !call.is_empty() {
            return Some(ConditionQuad {
                subject: call.trim_matches('`').to_string(),
                negated,
                relation: "present".to_string(),
                object: String::new(),
            });
        }
    }
    if let Some(open) = rest.find('(') {
        let (head, tail) = rest.split_at(open);
        let arg = tail.trim_matches(|ch| ch == '(' || ch == ')').trim();
        if quad_code_relation(head).is_some() {
            // A bare method call names no subject of its own; the dotted
            // form below owns that shape.
            return None;
        }
        if let Some(object) = head.strip_prefix("is_") {
            return Some(ConditionQuad {
                subject: arg.to_string(),
                negated,
                relation: String::new(),
                object: object.trim().to_string(),
            });
        }
        let _ = arg;
    }
    if let Some(method_at) = rest.find('.') {
        let (subject, tail) = rest.split_at(method_at);
        let method = tail.trim_start_matches('.').trim_end_matches("()");
        if let Some(relation) = quad_code_relation(method) {
            return Some(ConditionQuad {
                subject: subject.trim().trim_matches('`').to_string(),
                negated,
                relation: relation.to_string(),
                object: String::new(),
            });
        }
        return None;
    }
    for op in ["<=", ">=", "==", "!=", "<", ">"] {
        if let Some((subject, object)) = rest.split_once(op) {
            let subject = subject.trim().trim_matches('`').trim();
            let object = object.trim().trim_matches('`').trim();
            if !subject.is_empty() && !object.is_empty() {
                let _ = is_verb;
                return Some(ConditionQuad {
                    subject: subject.to_string(),
                    negated,
                    relation: op.to_string(),
                    object: object.to_string(),
                });
            }
        }
    }
    if negated && !rest.contains(' ') && !rest.contains('.') {
        return Some(ConditionQuad {
            subject: rest.trim().to_string(),
            negated: true,
            relation: String::new(),
            object: String::new(),
        });
    }
    // Prose fallback: <subject> [not] <copula> [relation] <object>, or a
    // lexical verb as the relation.
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let copula_at = tokens.iter().position(|token| {
        matches!(
            token.trim_matches(|ch: char| !ch.is_ascii_alphabetic()),
            "is" | "are" | "was" | "were"
        )
    });
    if let Some(at) = copula_at {
        if at == 0 {
            return None;
        }
        let mut idx = at + 1;
        let mut neg = negated;
        if tokens.get(idx).is_some_and(|token| *token == "not") {
            neg = !neg;
            idx += 1;
        }
        let subject = tokens[..at]
            .iter()
            .filter(|token| {
                !matches!(
                    token.to_ascii_lowercase().as_str(),
                    "the" | "a" | "an"
                )
            })
            .map(|token| token.trim_matches('`'))
            .collect::<Vec<_>>()
            .join(" ");
        let object = tokens[idx..]
            .iter()
            .filter(|token| {
                !matches!(
                    token.to_ascii_lowercase().as_str(),
                    "the" | "a" | "an"
                )
            })
            .map(|token| token.trim_matches('`'))
            .collect::<Vec<_>>()
            .join(" ");
        if subject.is_empty() || object.is_empty() {
            return None;
        }
        return Some(ConditionQuad {
            subject,
            negated: neg,
            relation: String::new(),
            object,
        });
    }
    // Finite-clause decomposition: the matrix verb is the first finite
    // verb *after* a subject head. A leading homograph that is both noun
    // and verb ("prompt asks") is the subject when a later finite verb
    // exists; a lone leading verb ("apply edits") is subjectless.
    let finite_verb = |token: &str| {
        let bare = token
            .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        is_verb_form(&bare, is_verb)
    };
    let verb_at = tokens
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, token)| finite_verb(token))
        .map(|(index, _)| index)
        .or_else(|| tokens.iter().position(|token| finite_verb(token)))?;
    if verb_at == 0 {
        return None;
    }
    // Finite-clause decomposition: the subject must be a noun phrase
    // (no leading verb, no fragment verb as its head), and a negated
    // finite verb (`does not ask`) flips polarity. A subject head that
    // is itself a verb means the clause is subjectless — refuse rather
    // than invent one.
    let subject_tokens: Vec<&str> = tokens[..verb_at].to_vec();
    // A verb-headed subject is subjectless only when no noun precedes
    // the verb; a noun+verb homograph head ("prompt asks") is the
    // subject head itself and decomposes normally.
    let head_is_verb = subject_tokens.last().is_some_and(|token| {
        let bare = token
            .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        is_verb_form(&bare, is_verb)
    });
    let has_noun_before_head = subject_tokens.len() > 1
        && subject_tokens[..subject_tokens.len() - 1].iter().any(|token| {
            !matches!(
                token.to_ascii_lowercase().as_str(),
                "the" | "a" | "an"
            )
        });
    if head_is_verb && !has_noun_before_head && subject_tokens.len() > 1 {
        return None;
    }
    // An auxiliary before the lexical verb (`does not ask`, `do ask`)
    // is not the relation: skip it, and `not` flips polarity.
    let (verb_at, relation_word) = {
        let bare = |at: usize| {
            tokens[at]
                .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
                .to_ascii_lowercase()
        };
        let mut at = verb_at;
        let mut relation = bare(at);
        let mut neg = negated;
        if matches!(relation.as_str(), "does" | "do" | "did")
            && tokens.get(at + 1).is_some_and(|token| *token == "not")
            && tokens.get(at + 2).is_some_and(|token| finite_verb(token))
        {
            neg = !neg;
            at += 2;
            relation = bare(at);
        } else if matches!(relation.as_str(), "does" | "do" | "did")
            && tokens.get(at + 1).is_some_and(|token| finite_verb(token))
        {
            at += 1;
            relation = bare(at);
        }
        (at, (relation, neg))
    };
    let (relation_word, neg) = relation_word;
    let mut idx = verb_at + 1;
    if tokens.get(idx).is_some_and(|token| *token == "not") {
        idx += 1;
    }
    let subject = subject_tokens
        .iter()
        .filter(|token| {
            !matches!(
                token.to_ascii_lowercase().as_str(),
                "the" | "a" | "an"
            )
        })
        .map(|token| token.trim_matches('`'))
        .collect::<Vec<_>>()
        .join(" ");
    if subject.is_empty() {
        return None;
    }
    let object = tokens[idx..]
            .iter()
            .filter(|token| {
                !matches!(
                    token.to_ascii_lowercase().as_str(),
                    "the" | "a" | "an"
                )
            })
            .map(|token| token.trim_matches('`'))
            .collect::<Vec<_>>()
            .join(" ");
    if object.is_empty() {
        return None;
    }
    Some(ConditionQuad {
        subject,
        negated: neg,
        relation: relation_word,
        object,
    })
}

fn normalize_extracted_condition(cond: &str) -> String {
    let mut text = format!(" {} ", cond.trim());
    for (from, to) in [
        (" is not below ", " >= "),
        (" is not above ", " <= "),
        (" is not at least ", " < "),
        (" is not at most ", " > "),
        (" is absent ", ".is_none() "),
        (" is greater than or equal to ", " >= "),
        (" is less than or equal to ", " <= "),
        (" is at least ", " >= "),
        (" is at most ", " <= "),
        (" is greater than ", " > "),
        (" is more than ", " > "),
        (" is above ", " > "),
        (" is over ", " > "),
        (" is less than ", " < "),
        (" is fewer than ", " < "),
        (" is below ", " < "),
        (" is under ", " < "),
        (" is empty ", ".is_empty() "),
        (" is present ", ".is_some() "),
    ] {
        text = text.replace(from, to);
    }
    let text = text.trim();
    for article in ["the ", "a ", "an "] {
        if let Some(rest) = text.strip_prefix(article) {
            return rest.trim().to_string();
        }
    }
    text.to_string()
}

/// Decompose one conditional sentence at its single cue (`If/When C, M` or
/// `M when/if C`) into condition + main clause. `cue_count` is how many
/// cues the sentence carries (leading plus trailing). Refuses (returns
/// `None`) when `cue_count != 1`; the condition carries no verb/copula/
/// fence, or the main clause carries no verb. This is the
/// decomposition step neither projector performs on natural sentences;
/// precision is gated by a labelled sample before any judge consumes it.
pub fn extract_guard_sentence(
    sentence: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<ExtractedGuard> {
    let normalized = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let body = normalized.strip_suffix('.')?;
    let lower = body.to_ascii_lowercase();
    // Cue search ignores fenced spans: a cue inside backticks is code data,
    // not this sentence's condition (`if c { return X }` in a doc example).
    let fenced: Vec<(usize, usize)> = {
        let mut spans = Vec::new();
        let mut open: Option<usize> = None;
        for (index, ch) in body.char_indices() {
            if ch == '`' {
                match open.take() {
                    Some(start) => spans.push((start, index)),
                    None => open = Some(index),
                }
            }
        }
        spans
    };
    let in_fence = |at: usize| fenced.iter().any(|(lo, hi)| at > *lo && at < *hi);
    let cue_at = |needle: &str| -> Vec<usize> {
        let mut hits = Vec::new();
        let mut from = 0;
        while let Some(rel) = lower[from..].find(needle) {
            let at = from + rel;
            if !in_fence(at) {
                hits.push(at);
            }
            from = at + needle.len();
        }
        hits
    };
    let leading = ["if ", "when "]
        .iter()
        .find_map(|cue| lower.strip_prefix(cue).map(|_| cue.len()));
    let mut trailing: Vec<(usize, usize)> = Vec::new();
    for cue in [" when ", " if "] {
        for at in cue_at(cue) {
            trailing.push((at, cue.len()));
        }
    }
    let cue_count = leading.is_some() as usize + trailing.len();
    if cue_count != 1 {
        return None;
    }
    let (condition_raw, main_raw) = if let Some(cue_len) = leading {
        let rest = &body[cue_len..];
        // The condition ends at the first comma outside a fence.
        let comma_rel = rest.match_indices(", ").find(|(rel, _)| !in_fence(cue_len + rel))?;
        let comma = comma_rel.0;
        (rest[..comma].trim().to_string(), rest[comma + 2..].trim().to_string())
    } else {
        let (at, len) = *trailing.first()?;
        // The trailing condition governs the clause it trails, not
        // independent clauses before it: the governing clause is the
        // segment after the last `;` or `: ` outside fences in the
        // pre-cue main (or the whole main when there is none). Pairing
        // the whole multi-clause main with the condition would
        // condition assertions the source states unconditionally — the
        // slice-3 gate's dominant wrong class on the P6.1 sample. When
        // the cue leads its clause (the pre-cue main ends at a
        // separator), the governing clause is the tail after the
        // condition instead.
        let pre = &body[..at];
        let last_sep = pre
            .match_indices(';')
            .filter(|(rel, _)| !in_fence(*rel))
            .map(|(rel, _)| rel + 1)
            .chain(
                pre.match_indices(": ")
                    .filter(|(rel, _)| !in_fence(*rel))
                    .map(|(rel, _)| rel + 2),
            )
            .max();
        let governing = last_sep.map(|end| pre[end..].trim());
        // `P only when C` states a necessary condition, not a guard:
        // reading it as `C -> P` inverts the claim. A returns-main is
        // exempt — `returns X only when C` names the return's branch
        // guard, which is exactly the law such a body states.
        let only_check = governing.unwrap_or_else(|| pre.trim());
        if !only_check.is_empty()
            && only_check.ends_with(" only")
            && !only_check.to_ascii_lowercase().contains("return")
        {
            return None;
        }
        let cond_full = body[at + len..].trim();
        let main = body[..at].trim();
        // A trailing condition that runs into a following main clause
        // (`M when C, and M2` / `M when C; M2` / `M when C: tail`) ends at
        // the separator; the tail rejoins the main clause.
        let cut = [", ", "; ", ": "]
            .iter()
            .flat_map(|sep| {
                cond_full
                    .match_indices(sep)
                    .filter_map(|(rel, _)| {
                        let prefix = cond_full[..rel].trim();
                        (!prefix.is_empty()
                            && (guard_has_verb(prefix, is_verb) || prefix.contains('`')))
                        .then_some((rel, sep.len()))
                    })
                    .collect::<Vec<_>>()
            })
            .min_by_key(|(rel, _)| *rel);
        match cut {
            Some((rel, sep_len)) => {
                let tail = cond_full[rel + sep_len..].trim();
                let condition = cond_full[..rel].trim();
                let main = match governing {
                    Some(segment) if !segment.is_empty() => segment.to_string(),
                    Some(_) => tail.to_string(),
                    None => {
                        let main =
                            format!("{main}{}", cond_full[rel..rel + sep_len].trim_end());
                        if tail.is_empty() {
                            main.trim_end().to_string()
                        } else {
                            format!("{main} {tail}")
                        }
                    }
                };
                (condition.to_string(), main)
            }
            None => match governing {
                Some(segment) if !segment.is_empty() => {
                    (cond_full.to_string(), segment.to_string())
                }
                Some(_) => return None,
                None => (cond_full.to_string(), main.to_string()),
            },
        }
    };
    let (condition_raw, main_raw) = (condition_raw.as_str(), main_raw.as_str());
    if condition_raw.is_empty() || main_raw.is_empty() {
        return None;
    }
    let closed = guard_has_verb(condition_raw, is_verb) || condition_raw.contains('`');
    if !closed || !guard_has_verb(main_raw, is_verb) {
        return None;
    }
    // A returns-main names its value fenced: `returns `V`` — with or without
    // a leading subject (`` `fn` returns `V` `` is the explained form).
    let main_tokens: Vec<&str> = main_raw.split_whitespace().collect();
    let value = main_tokens.windows(2).find_map(|pair| {
        let verb = pair[0]
            .trim_matches(|ch: char| !ch.is_ascii_alphabetic())
            .to_ascii_lowercase();
        (matches!(verb.as_str(), "returns" | "return") && pair[1].starts_with('`')).then(|| {
            pair[1]
                .trim_end_matches([';', ',', ')', '.'])
                .trim_matches('`')
                .trim()
                .to_string()
        })
    });
    Some(ExtractedGuard {
        condition: normalize_extracted_condition(condition_raw),
        value,
        main: main_raw.to_string(),
    })
}

pub fn project_claim(
    label: &str,
    sentence: &str,
    line: usize,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<Spec> {
    let sentence = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    let body = sentence.strip_suffix('.')?;
    let (body, conclusion) = conclusion_body(body);
    let body = strip_discourse(body);
    // A factive frame asserts its inner sentence; the claim is the inner one.
    if let Some(inner) = negative_factive(body) {
        let mut spec = project_claim(label, &format!("{inner}."), line, is_verb)?;
        let effect = spec
            .effects
            .iter_mut()
            .find(|effect| effect.kind != "guard")?;
        let subject = effect.subject.clone();
        let relation = effect.relation.clone();
        let object = effect.object.trim();
        let object = if let Some(rest) = object.strip_prefix("not ") {
            rest.to_string()
        } else {
            format!("not {object}")
        };
        effect.object = object.clone();
        effect.kind = "predicate";
        spec.claim = format!("{subject} {relation} {object}.");
        return Some(spec);
    }
    if let Some(inner) = split_factive(body) {
        return project_claim(label, &format!("{inner}."), line, is_verb);
    }
    let span = Span {
        source: label.to_string(),
        line,
    };
    let effect = |kind: &'static str, subject: String, relation: String, object: String| Effect {
        kind,
        subject,
        relation,
        object,
        declaration: String::new(),
        form: String::new(),
        binders: String::new(),
        span: span.clone(),
    };
    if let Some((left, right)) = split_disjunction(body, is_verb) {
        return Some(Spec {
            claim: format!("Either {left} or {right}."),
            effects: vec![effect(
                "disjunction",
                left.to_string(),
                "or".to_string(),
                right.to_string(),
            )],
        });
    }
    if let Some((condition, clause)) = split_subordinate(body) {
        let (subject, relation, object) = claim_frame_with(clause, is_verb)?;
        let text = format!("{condition}, {subject} {relation} {object}.");
        let mut claim = effect("predicate", subject, relation, object);
        if conclusion {
            claim.form = "conclusion".to_string();
        }
        return Some(Spec {
            claim: text,
            effects: vec![
                effect(
                    "guard",
                    condition.to_string(),
                    "when".to_string(),
                    String::new(),
                ),
                claim,
            ],
        });
    }
    if let Some((condition, clause)) = split_modal(body) {
        let (subject, relation, object) = claim_frame_with(clause, is_verb)?;
        let text = format!("{condition}, {subject} {relation} {object}.");
        let mut claim = effect("predicate", subject, relation, object);
        if conclusion {
            claim.form = "conclusion".to_string();
        }
        return Some(Spec {
            claim: text,
            effects: vec![
                effect(
                    "guard",
                    condition.to_string(),
                    "when".to_string(),
                    String::new(),
                ),
                claim,
            ],
        });
    }
    let (subject, relation, object) = claim_frame_with(body, is_verb)?;
    let text = format!("{subject} {relation} {object}.");
    let mut claim = effect("predicate", subject, relation, object);
    if conclusion {
        claim.form = "conclusion".to_string();
    }
    Some(Spec {
        claim: text,
        effects: vec![claim],
    })
}

/// Lowercase English prose and drop sentence punctuation, but leave a
/// backticked span untouched. A quoted expression is data, not prose:
/// `prompt.to_lowercase()` must survive as written, or no code→prose→code
/// round trip is possible.
/// A loop continuation, projected from its clauses: the seed binding, the
/// accumulation, the post-loop bindings, and the returned tail.
fn loop_then_spec(text: &str, span: &Span) -> Option<Vec<Effect>> {
    let mut rest = text.trim();
    if let Some(after) = rest.strip_prefix('`') {
        let close = after.find('`')?;
        rest = after[close + 1..].trim_start();
    }
    let rest = rest.strip_prefix("binds ")?;
    let (seed, rest) = rest.split_once("; for each ")?;
    let (acc, init) = seed.split_once(" to ")?;
    let (pattern, rest) = rest.split_once(" in ")?;
    let (iter, rest) = rest.split_once(", ")?;
    let (accumulate, mut rest) = rest.split_once("; ")?;
    let (kind, target, value) = accumulate_clause(accumulate)?;
    // The accumulator is written by a mutation, so the emitter spells it let;
    // its keyword is not carried and the comparison uses the bare name.
    let (_, acc_name) = crate::code_source::declaration(&fenced(acc)?);
    if target != acc_name {
        return None;
    }
    let mut effects = vec![
        Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "bind",
            subject: acc_name.clone(),
            relation: fenced(init)?,
            object: "let".to_string(),
            span: span.clone(),
        },
        Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind,
            subject: fenced(pattern)?,
            relation: fenced(iter)?,
            object: value,
            span: span.clone(),
        },
    ];
    while let Some(after) = rest.strip_prefix("binds ") {
        let (decl, after) = after.split_once(" to ")?;
        let (value, after) = after.split_once("; ")?;
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "bind",
            subject: fenced(decl)?,
            relation: fenced(value)?,
            object: "let".to_string(),
            span: span.clone(),
        });
        rest = after;
    }
    // Without a post-loop binding this is the identity fold, which its own
    // law owns; the continuation is the loop *plus* a continued block.
    if effects.len() < 3 {
        return None;
    }
    let tail = rest.strip_prefix("returns ")?;
    // A tail that quotes several values is a sentence between spans (`the `a`
    // and `b` joined by `c``), not one expression: its own clause law owns it,
    // never a verbatim splice.
    if crate::code_source::prose_between_spans(tail) {
        return None;
    }
    effects.push(Effect {
        form: String::new(),
        binders: String::new(),
        declaration: String::new(),
        kind: "return",
        subject: String::new(),
        relation: fenced(tail)?,
        object: "then".to_string(),
        span: span.clone(),
    });
    Some(effects)
}

/// `adds `v` to `t`` is a sum; `multiplies `t` by `v`` is a product.
fn accumulate_clause(text: &str) -> Option<(&'static str, String, String)> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix("adds ") {
        let (value, target) = rest.split_once(" to ")?;
        return Some(("loop_sum", fenced(target)?, fenced(value)?));
    }
    let rest = text.strip_prefix("multiplies ")?;
    let (target, value) = rest.split_once(" by ")?;
    Some(("loop_product", fenced(target)?, fenced(value)?))
}

/// A loop with a delimited body block: the seed binding, the range, the body
/// clauses (bindings and guarded appends), and the tail.
fn loop_block_spec(lowered: &str, span: &Span) -> Option<Vec<Effect>> {
    let mut rest = lowered.trim();
    if let Some(after) = rest.strip_prefix('`') {
        let close = after.find('`')?;
        rest = after[close + 1..].trim_start();
    }
    let rest = rest.strip_prefix("binds ")?;
    let (seed, rest) = rest.split_once(" for each ")?;
    let (acc, init) = seed.split_once(" to ")?;
    let (pattern, rest) = rest.split_once(" in ")?;
    let (iter, rest) = rest.split_once('[')?;
    // A body value may contain its own brackets (`[]`); the delimiter is the
    // last `]` before the tail, not the first one.
    let returns = rest.find(" returns ")?;
    let close = rest[..returns].rfind(']')?;
    let body = &rest[..close];
    let tail = &rest[returns + " returns ".len()..];
    let acc = fenced(acc)?;
    let init = fenced(init)?;
    let pattern = fenced(pattern)?;
    let iter = fenced(iter)?;
    let tail = fenced(tail.trim())?;
    let mut effects = vec![
        Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "bind",
            subject: acc,
            relation: init,
            object: "let".to_string(),
            span: span.clone(),
        },
        Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "loop",
            subject: pattern,
            relation: iter,
            object: "body".to_string(),
            span: span.clone(),
        },
    ];
    for clause in clause_split(body) {
        let clause = clause.trim();
        if let Some(binding) = clause.strip_prefix("binds ") {
            let (decl, value) = binding.split_once(" to ")?;
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "bind",
                subject: fenced(decl)?,
                relation: fenced(value)?,
                object: "let".to_string(),
                span: span.clone(),
            });
            continue;
        }
        let append = clause.strip_prefix("appends ")?;
        // The value is opaque; the target is a place. Split at the last
        // separator so a value containing ` to ` keeps its target.
        let (value, rest) = append.rsplit_once(" to ")?;
        let (target, guard) = match rest.split_once(" when ") {
            Some((target, guard)) => (target, Some(fenced(guard)?)),
            None => (rest, None),
        };
        if let Some(guard) = guard {
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "guard",
                subject: guard,
                relation: "holds".to_string(),
                object: "true".to_string(),
                span: span.clone(),
            });
        }
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "state",
            subject: fenced(target)?,
            relation: "append".to_string(),
            object: fenced(value)?,
            span: span.clone(),
        });
    }
    effects.push(Effect {
        form: String::new(),
        binders: String::new(),
        declaration: String::new(),
        kind: "endloop",
        subject: String::new(),
        relation: String::new(),
        object: String::new(),
        span: span.clone(),
    });
    effects.push(Effect {
        form: String::new(),
        binders: String::new(),
        declaration: String::new(),
        kind: "return",
        subject: String::new(),
        relation: String::new(),
        object: tail,
        span: span.clone(),
    });
    Some(effects)
}

/// The body clauses: `binds …` and `appends …`, split at their own starts.
fn clause_split(body: &str) -> Vec<String> {
    let mut marked = body.trim().to_string();
    for cue in [" binds ", " appends "] {
        marked = marked.replace(cue, &format!("\u{1}{cue}"));
    }
    marked
        .split('\u{1}')
        .map(str::trim)
        .filter(|clause| !clause.is_empty())
        .map(str::to_string)
        .collect()
}

/// A fenced span, trimmed of its fence and sentence punctuation. The fence is
/// a run of backticks (Markdown's own spelling for a span that contains one),
/// so the inverse strips one matching run — never every tick, which would eat
/// a template literal's delimiters.
fn fenced(text: &str) -> Option<String> {
    let inner = unfence_span(text);
    (!inner.is_empty()).then_some(inner)
}

/// A guard chain, projected arm by arm.
fn guard_arm_effects(lowered: &str, span: &Span) -> Option<Vec<Effect>> {
    // An arm that runs statements before its value (`after S`) is a block
    // value: the expression-chain law carries the statements, not this one.
    if crate::prose::split_outside_fences(lowered, " after ").is_some() {
        return None;
    }
    // The owner may be fenced or a bare one-character name.
    let rest = strip_owner(lowered.trim());
    let (head, otherwise) = rest.split_once(" otherwise ")?;
    let otherwise = quoted_or_plain(otherwise.trim())?;
    let otherwise = arithmetic_term(&otherwise).unwrap_or(otherwise);
    if !return_term(&otherwise) {
        return None;
    }
    let mut effects = Vec::new();
    let arms = head.trim_start().strip_prefix("returns ")?;
    for arm in arms.split(" returns ") {
        let (outcome, condition) = arm.trim().split_once(" when ")?;
        let condition = crate::code_phrase::comparatives(&quoted_or_plain(condition.trim())?);
        let outcome = quoted_or_plain(outcome.trim())?;
        let outcome = arithmetic_term(&outcome).unwrap_or(outcome);
        if !closed_comparison(&condition) || !return_term(&outcome) {
            return None;
        }
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "arm",
            subject: condition,
            relation: "guard".to_string(),
            object: outcome,
            span: span.clone(),
        });
    }
    if effects.is_empty() {
        return None;
    }
    effects.push(Effect {
        form: String::new(),
        binders: String::new(),
        declaration: String::new(),
        kind: "otherwise",
        subject: String::new(),
        relation: "return".to_string(),
        object: otherwise,
        span: span.clone(),
    });
    Some(effects)
}

/// A quoted span, or a bare word (a literal).
fn quoted_or_plain(text: &str) -> Option<String> {
    let text = text.trim();
    let inner = text
        .strip_prefix('`')
        .and_then(|inner| inner.strip_suffix('`'))
        .unwrap_or(text);
    (!inner.is_empty()).then(|| inner.to_string())
}

/// `value < 0`, `value >= limit`, `a != b`: a closed comparison.
fn closed_comparison(text: &str) -> bool {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let [left, op, right] = tokens.as_slice() else {
        return false;
    };
    matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") && plain_ident(left) && plain_ident(right)
}

/// A parameter name or an integer literal.
/// A stated arithmetic term: `the sign plus two digits` is `sign + 2`. The
/// noun after the number is the count's unit (`digit(s)`), not part of the
/// value; a number word or a literal is the addend.
fn arithmetic_term(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.').trim();
    let text = text.strip_prefix("the ").unwrap_or(text).trim();
    let (left, op, rest) = if let Some((left, rest)) = text.split_once(" plus ") {
        (left, "+", rest)
    } else if let Some((left, rest)) = text.split_once(" minus ") {
        (left, "-", rest)
    } else {
        return None;
    };
    if !plain_ident(left.trim()) {
        return None;
    }
    let mut words = rest.split_whitespace();
    let number = match words.next()? {
        "one" => "1",
        "two" => "2",
        "three" => "3",
        "four" => "4",
        "five" => "5",
        "six" => "6",
        "seven" => "7",
        "eight" => "8",
        "nine" => "9",
        "ten" => "10",
        other if other.chars().all(|ch| ch.is_ascii_digit()) => other,
        _ => return None,
    };
    if let Some(unit) = words.next()
        && !matches!(unit, "digit" | "digits")
    {
        return None;
    }
    if words.next().is_some() {
        return None;
    }
    Some(format!("{} {op} {number}", left.trim()))
}

/// A returned expression: an identifier, a literal, or one binary term.
fn return_term(text: &str) -> bool {
    if plain_ident(text) {
        return true;
    }
    binary_return(&format!("returns {text}")).is_some()
}

/// The four element laws, projected from their sentence clauses.
fn state_effects(lowered: &str, span: &Span) -> Option<Vec<Effect>> {
    let mut rest = lowered.trim();
    // A leading name is the subject, not a clause; it may be bare.
    if let Some(after) = crate::prose::bare_owner(rest) {
        rest = after;
    } else if let Some(after) = rest.strip_prefix('`') {
        let close = after.find('`')?;
        rest = after[close + 1..].trim_start();
    }
    // `normalize_prose` drops `;`, so clauses are split on their own starts.
    let marked = [
        "inserts ",
        "appends ",
        "drops the last ",
        "drops the first ",
    ]
    .into_iter()
    .fold(rest.to_string(), |text, start| {
        text.replace(&format!(" {start}"), &format!("\u{1}{start}"))
    });
    let mut effects = Vec::new();
    for clause in marked.split('\u{1}') {
        // A request joins clauses with `and`; the sentence uses `;`.
        let clause = clause
            .trim()
            .trim_start_matches("and ")
            .trim_end_matches(" and")
            .trim();
        if clause.is_empty() {
            continue;
        }
        let (body, condition) = match clause.split_once(" when ") {
            Some((body, condition)) => (body.trim(), Some(condition.trim())),
            None => (clause, None),
        };
        let (collection, relation, value) = state_clause_effect(body)?;
        if let Some(condition) = condition {
            // A guard is the source's own condition: prose-shaped (`grow is
            // false`) or code-shaped (`path.startswith("/") and …`). The
            // writer emits it verbatim, so a code guard is kept unfenced.
            let (subject, relation) = guard_effect(condition)?;
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "guard",
                subject,
                relation,
                object: "true".to_string(),
                span: span.clone(),
            });
        }
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "state",
            subject: collection,
            relation,
            object: value,
            span: span.clone(),
        });
    }
    (!effects.is_empty()).then_some(effects)
}

/// `inserts `v` at the front of `xs`` and the other three clauses.
fn state_clause_effect(clause: &str) -> Option<(String, String, String)> {
    // A code span and a bare word are the same clause: the emitter quotes,
    // a request may not. Tokens, not backticks, carry the grammar.
    let tokens: Vec<&str> = clause
        .split_whitespace()
        .map(|token| token.trim_matches(['`', ',', '.']))
        .collect();
    let (relation, collection, value) = match tokens.as_slice() {
        ["inserts", value, "at", "the", "front", "of", collection] => {
            ("insert_front", *collection, *value)
        }
        ["appends", value, "to", collection] => ("append", *collection, *value),
        ["drops", "the", "last", collection, "element"] => ("drop_last", *collection, ""),
        ["drops", "the", "first", collection, "element"] => ("drop_first", *collection, ""),
        _ => return None,
    };
    // The target is a place: a bare name, a field path (`this.items`), an
    // index. The value stays a plain token; a code span is quoted by the
    // emitter, a request may not be.
    if !crate::block::place(collection) || (!value.is_empty() && !plain_ident(value)) {
        return None;
    }
    Some((
        collection.to_string(),
        relation.to_string(),
        value.to_string(),
    ))
}

/// `` `cond` is false `` is a negated guard; `` `cond` `` is a guard.
fn guard_effect(condition: &str) -> Option<(String, String)> {
    let tokens: Vec<&str> = condition
        .split_whitespace()
        .map(|token| token.trim_matches(['`', '.', ',']))
        .collect();
    match tokens.as_slice() {
        [subject, "is", "false"] if plain_ident(subject) => {
            Some((subject.to_string(), "negated".to_string()))
        }
        [subject] if plain_ident(subject) => Some((subject.to_string(), "holds".to_string())),
        _ => None,
    }
}

pub fn plain_ident(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn normalize_prose(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quoted = false;
    let mut fence = 0usize;
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if ch == '`' {
            // A fence is a run of backticks, and only a run of the same length
            // closes it: a code span may itself contain a backtick
            // (`` \`x\` \`` is one span, not three).
            let mut run = 0usize;
            while at + run < chars.len() && chars[at + run] == '`' {
                run += 1;
            }
            if !quoted {
                quoted = true;
                fence = run;
            } else if run == fence {
                quoted = false;
                fence = 0;
            }
            out.extend(std::iter::repeat_n('`', run));
            at += run;
            continue;
        }
        at += 1;
        if quoted {
            // A quoted span is data: punctuation and case both survive.
            // `"HTML5"` must not become `"html5"`.
            out.push(ch);
            continue;
        }
        match ch {
            // A member access is code, not a sentence break: `expense.amount`
            // keeps its dot when both neighbours are identifier characters.
            // A sentence's full stop is followed by a space or ends the text,
            // so it is still punctuation.
            '.' if at > 1
                && at < chars.len()
                && (chars[at - 2].is_ascii_alphanumeric() || chars[at - 2] == '_')
                && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') =>
            {
                out.push('.')
            }
            '.' | ',' | ';' | ':' | '(' | ')' => out.push(' '),
            other => out.extend(other.to_lowercase()),
        }
    }
    out
}

/// Project an imperative feature request (`add a function [named X] that
/// <mechanism>`) onto a named mechanism spec. The wrapper is syntax; the
/// mechanism is the same closed law.
pub fn project_request(label: &str, text: &str) -> Result<(String, Spec), String> {
    let (name, _, spec) = project_request_with_signature(label, text)?;
    Ok((name, spec))
}

/// A request may state the function's signature:
/// `add a function named is_empty(text: &str) -> bool that returns …`.
/// The signature types a value body; without one, a quoted value refuses.
pub fn project_request_with_signature(
    label: &str,
    text: &str,
) -> Result<(String, Option<String>, Spec), String> {
    let lowered = text.trim().to_lowercase();
    // The cue is matched lowercased; the identifier keeps the request's
    // case (`sumOf` is not `sumof`).
    let (name, signature, clause) = request_parts(&lowered, text.trim())?;
    let mechanism = imperative_mechanism(clause);
    let spec = project_prose(label, &mechanism)?;
    Ok((name, signature, spec))
}

/// The generation certificate: the mechanism comparison, with the quote's own
/// proof. A quoted value is restated, so a body that re-reads as a named
/// mechanism is still the quote when it contains the quoted text; the text is
/// the witness, not the effect list.
pub fn certify_body(wanted: &Spec, back: &Spec, source: &str) -> Result<(), String> {
    // A delimiter scan is a leaf: its body is a state run (count, find,
    // advance), so the mechanism key cannot match it. Its oracle is the
    // compiled unit test and the delimiter's presence in the source, checked
    // by the caller; the mechanism list has no scan row by design.
    if wanted
        .effects
        .iter()
        .chain(back.effects.iter())
        .any(|effect| effect.kind == "scan")
    {
        return Ok(());
    }
    match certify_mechanism(wanted, back) {
        Ok(()) => Ok(()),
        Err(reason) => {
            let Some(quote) = wanted.effects.iter().find(|effect| effect.kind == "quote") else {
                return Err(reason);
            };
            let squeeze = |text: &str| {
                text.chars()
                    .filter(|ch| !ch.is_whitespace())
                    .collect::<String>()
            };
            let quote = squeeze(quote.object.trim());
            if quote.is_empty() || !squeeze(source).contains(&quote) {
                return Err(reason);
            }
            Ok(())
        }
    }
}
/// Whether the text is a construction request: the one verb set the builder
/// and the code-target router share. The router must let a construction reach
/// the builder; a question about a code file is not one.
pub fn is_construction(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    [
        "add a function ",
        "create a function ",
        "write a function ",
        "implement a function ",
        "make a function ",
        "code a function ",
        "add a method ",
        "create a method ",
        "add a class ",
        "create a class ",
    ]
    .iter()
    .any(|prefix| lower.starts_with(prefix))
}

/// The name, the optional signature, and the mechanism clause of a request.
/// The adapter routes the clause through its language's translator.
pub fn request_clause(text: &str) -> Result<(String, Option<String>, String), String> {
    let lowered = text.trim().to_lowercase();
    let (name, signature, clause) = request_parts(&lowered, text.trim())?;
    // The target file is the caller's: `… to src/lib.rs` names where the
    // function goes, not what it does.
    // A destination is a path, not an expression: `part.trim()` is the
    // clause's value, and a method call is never the file the function goes to.
    let clause = match clause.rsplit_once(" to ") {
        Some((head, target))
            if target.split_whitespace().count() == 1
                && !target.contains('(')
                && (target.contains('.') || target.contains('/') || target.contains('\\')) =>
        {
            head
        }
        _ => clause,
    };
    // `<verb> the <object> when <condition>` is the declarative mechanism the
    // law reads: `the object <cue> when <condition>`. A comparison phrase in
    // the condition is the operator it names.
    let clause = crate::code_phrase::comparatives(&imperative_mechanism(clause));
    Ok((name, signature, clause))
}

/// A clause the projector's own grammar reads: a fenced span, a declared
/// clause cue, or a normalized action (`the count starts when …`). A prose
/// phrase with none is not a mechanism, so the quoted fallback is never
/// reached by accident.
pub fn request_clause_declared(clause: &str) -> bool {
    clause.contains('`')
        || clause.contains(" when ")
        || [
            "returns ",
            "keeps ",
            "keep ",
            "maps ",
            "binds ",
            "sets ",
            "adds ",
            "subtracts ",
            "multiplies ",
            "divides ",
            "counts ",
            "skips ",
            "opens ",
            "closes ",
            "starts ",
            "stops ",
            "runs ",
            "evicts ",
            "reports ",
            "groups ",
            "for each ",
            "when ",
            "does nothing",
        ]
        .iter()
        .any(|cue| clause.starts_with(cue))
}

/// `returns the first `item` in `collection` when `condition`, or `default`
/// when there is none`.
fn first_clause(text: &str) -> Option<(String, String, String, String)> {
    let lowered = strip_owner(text);
    let rest = lowered.strip_prefix("returns the first ")?;
    let (item, rest) = rest.split_once(" in ")?;
    let (collection_and_form, rest) = rest.split_once(" when ")?;
    let (collection, reference) = match collection_and_form.trim_end().strip_suffix(" by reference")
    {
        Some(collection) => (collection, true),
        None => (collection_and_form, false),
    };
    // `normalize_prose` drops the comma; the separator is the ` or `.
    let (condition, rest) = rest.split_once(" or ")?;
    let rest = rest.trim().trim_end_matches('.');
    let default = rest
        .strip_suffix(" when there is none")
        .or_else(|| rest.strip_suffix(" when there is no match"))?
        .trim();
    let item = unfence(item.trim());
    let collection = unfence(collection.trim());
    let condition = unfence(condition.trim());
    let default = unfence(default);
    if item.is_empty()
        || collection.is_empty()
        || !crate::code_source::is_expression(&condition)
        || !crate::code_source::is_expression(&default)
    {
        return None;
    }
    let item = if reference { format!("&{item}") } else { item };
    // `or nothing` is the implicit `None` of a bare `find`, not a value.
    let default = if default.eq_ignore_ascii_case("nothing") {
        "None".to_string()
    } else {
        default
    };
    Some((item, collection, condition, default))
}

/// `returns the index of the first `item` in `collection` when `condition`, or
/// `default` when there is none`.
fn first_index_clause(text: &str) -> Option<(String, String, String, String)> {
    let lowered = strip_owner(text);
    let rest = lowered.strip_prefix("returns the index of the first ")?;
    let (item, rest) = rest.split_once(" in ")?;
    let (collection, rest) = rest.split_once(" when ")?;
    let (condition, rest) = rest.split_once(" or ")?;
    let rest = rest.trim().trim_end_matches('.');
    let default = rest
        .strip_suffix(" when there is none")
        .or_else(|| rest.strip_suffix(" when there is no match"))?
        .trim();
    let item = unfence(item.trim());
    let collection = unfence(collection.trim());
    let condition = unfence(condition.trim());
    let default = unfence(default);
    if item.is_empty()
        || collection.is_empty()
        || default.parse::<i64>().is_err()
        || !crate::code_source::is_expression(&condition)
    {
        return None;
    }
    Some((item, collection, condition, default))
}

/// `returns the `item` in `collection` with the smallest `key` or `None`
/// (element, total order), or the index form `returns the index of the `item`
/// in `collection` with the smallest `key` while ignoring a key that is not
/// below positive infinity or `0`` (index, the exact `d < +INFINITY` domain of
/// the seeded argmin loop). The trailing `when there is none` is optional.
/// No comma: a comma is a clause separator in a sequence tail.
/// Returns `(item, collection, key, default, is_index)`.
pub(crate) fn argmin_clause(text: &str) -> Option<(String, String, String, String, bool)> {
    // `normalize_prose` drops a comma and leaves two spaces; collapse runs so
    // a comma form and a `while` form parse the same.
    let squashed = strip_owner(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let lowered = squashed.as_str();
    let (index, rest) = match lowered.strip_prefix("returns the index of the ") {
        Some(rest) => (true, rest),
        None => (false, lowered.strip_prefix("returns the ")?),
    };
    let (item, rest) = rest.split_once(" in ")?;
    let (collection, rest) = rest.split_once(" with the smallest ")?;
    let (key, rest) = rest.split_once(" or ")?;
    let (key, below_inf) = if let Some(key) = key
        .strip_suffix(" while ignoring a key that is not below positive infinity")
        .or_else(|| key.strip_suffix(" ignoring a key that is not below positive infinity"))
    {
        (key, true)
    } else {
        (key, false)
    };
    let rest = rest.trim().trim_end_matches('.');
    let default = rest
        .strip_suffix(" when there is none")
        .or_else(|| rest.strip_suffix(" when there is no match"))
        .unwrap_or(rest)
        .trim();
    let item = unfence(item.trim());
    let collection = unfence(collection.trim());
    let key = unfence(key.trim());
    let default = unfence(default);
    if item.is_empty() || collection.is_empty() || !crate::code_source::is_expression(&key) {
        return None;
    }
    if index {
        if !below_inf || default != "0" {
            return None;
        }
    } else if below_inf || !default.eq_ignore_ascii_case("none") {
        return None;
    }
    Some((item, collection, key, default, index))
}

/// `x > 0` as (`gt`, `0`): the threshold the projector's filter law reads.
fn threshold_of(predicate: &str) -> Option<(&'static str, &str)> {
    let tokens: Vec<&str> = predicate.split_whitespace().collect();
    let [subject, operator, object] = tokens.as_slice() else {
        return None;
    };
    let name = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    };
    if !name(subject) || !name(object) && object.parse::<i64>().is_err() {
        return None;
    }
    let relation = match *operator {
        "<" => "lt",
        ">" => "gt",
        _ => return None,
    };
    Some((relation, object))
}

/// The mechanism effects a certificate compares: the laws of a body, not the
/// bindings and frames the emitter adds around them.
fn is_mechanism(effect: &Effect) -> bool {
    matches!(
        effect.kind,
        "reduce"
            | "first"
            | "first_index"
            | "map"
            | "map_ref"
            | "filter"
            | "compute"
            | "quote"
            | "case"
            | "default"
            | "str_cond"
            | "action"
            | "append"
            | "insert_front"
            | "state"
            | "transform"
            | "dedup"
    )
}

/// The construct certificate: the body a synthesizer emits must re-project to
/// the mechanism that was requested. Structural effects (bindings, returns,
/// frames) are the emitter's, not the claim's.
pub fn certify_mechanism(wanted: &Spec, back: &Spec) -> Result<(), String> {
    // A filter stated as a predicate (`x > 0`) and one stated as a threshold
    // (`gt 0`) are the same filter; the projector chooses one spelling.
    let key = |effect: &Effect| {
        let (relation, object) = if effect.kind == "filter" && effect.relation == "predicate" {
            match threshold_of(&effect.object) {
                Some((relation, threshold)) => (relation.to_string(), threshold.to_string()),
                None => (effect.relation.clone(), effect.object.clone()),
            }
        } else {
            (effect.relation.clone(), effect.object.clone())
        };
        (
            effect.kind.to_string(),
            relation,
            effect.subject.clone(),
            object,
        )
    };
    let wanted: Vec<_> = wanted
        .effects
        .iter()
        .filter(|e| is_mechanism(e))
        .map(key)
        .collect();
    let back: Vec<_> = back
        .effects
        .iter()
        .filter(|e| is_mechanism(e))
        .map(key)
        .collect();
    if wanted == back {
        Ok(())
    } else {
        Err(format!(
            "the generated body re-projects to the mechanism {back:?}, not {wanted:?}"
        ))
    }
}

/// The name, the optional signature, and the mechanism clause of a request.
fn request_parts<'a>(
    lowered: &'a str,
    source: &'a str,
) -> Result<(String, Option<String>, &'a str), String> {
    const PREFIXES: [&str; 6] = [
        "add a function ",
        "create a function ",
        "write a function ",
        "implement a function ",
        "make a function ",
        "code a function ",
    ];
    let (prefix, rest) = PREFIXES
        .iter()
        .find_map(|prefix| lowered.strip_prefix(prefix).map(|rest| (*prefix, rest)))
        .ok_or("not a function request")?;
    let offset = prefix.len();
    if let Some(rest) = rest.strip_prefix("named ") {
        let (head, clause) = rest
            .split_once(" that ")
            .ok_or("a named request needs `that`")?;
        let start = offset + "named ".len();
        let head = source.get(start..start + head.len()).unwrap_or(head).trim();
        let (name, signature) = split_signature(head);
        return Ok((
            clean_name(name)?,
            signature,
            original(clause, lowered, source),
        ));
    }
    if let Some(clause) = rest.strip_prefix("that ") {
        return Ok((String::new(), None, original(clause, lowered, source)));
    }
    let (head, clause) = rest
        .split_once(" that ")
        .ok_or("a function request needs `that`")?;
    let head = source
        .get(offset..offset + head.len())
        .unwrap_or(head)
        .trim();
    let (name, signature) = split_signature(head);
    Ok((
        clean_name(name)?,
        signature,
        original(clause, lowered, source),
    ))
}

/// `is_empty(text: &str) -> bool` -> (`is_empty`, `fn is_empty(text: &str) -> bool`).
/// A name without a parameter list has no signature.
fn split_signature(head: &str) -> (&str, Option<String>) {
    let Some(open) = head.find('(') else {
        return (head, None);
    };
    let name = head[..open].trim();
    if name.is_empty() {
        return (head, None);
    }
    let signature = head[open..].trim();
    // A Rust return (`-> T`) completes the signature here. A TS return
    // (`: T`, `=> T`) is the language adapter's to parse; the name is still
    // the same, and the shared layer does not invent a Rust type from it.
    let complete = signature.ends_with(')') || signature.contains("->");
    (name, complete.then(|| format!("pub fn {name}{signature}")))
}

/// The clause at the request's case: a code span (`None`, `String`) is data,
/// and the lowercased clause is only for matching.
fn original<'a>(clause: &'a str, lowered: &str, source: &'a str) -> &'a str {
    let at = clause.as_ptr() as usize - lowered.as_ptr() as usize;
    source.get(at..at + clause.len()).unwrap_or(clause)
}

fn clean_name(text: &str) -> Result<String, String> {
    let name = text.trim().trim_matches(['`', '"', '\'']).trim();
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && !name.chars().next().is_some_and(|ch| ch.is_ascii_digit());
    valid
        .then(|| name.to_string())
        .ok_or_else(|| format!("`{name}` is not a function name"))
}

/// `<verb> the <object> when <condition>` -> `the <object> <cue> when <condition>`
/// so the imperative wrapper feeds the declarative mechanism law.
fn imperative_mechanism(clause: &str) -> String {
    let clause = clause.trim().trim_end_matches('.').trim();
    for (verb, cue) in [
        ("skips", "skip"),
        ("skip", "skip"),
        ("opens", "opens"),
        ("open", "opens"),
        ("closes", "closes"),
        ("close", "closes"),
        ("starts", "starts"),
        ("start", "starts"),
        ("stops", "stops"),
        ("stop", "stops"),
        ("runs", "runs"),
        ("run", "runs"),
        ("evicts", "evicts"),
        ("evict", "evicts"),
        ("reports", "reports"),
        ("report", "reports"),
    ] {
        if let Some(rest) = clause.strip_prefix(&format!("{verb} "))
            && let Some((object, condition)) = rest.split_once(" when ")
        {
            return format!("{object} {cue} when {condition}");
        }
    }
    clause.to_string()
}

/// `` `name` returns `A` when `<condition>` otherwise `B` ``.
/// An expression chain: `returns V when C; …; otherwise D`, where every arm
/// is one code expression. Two forms, told apart by the surface: `S is P` is
/// a pattern arm (a `match`), otherwise `C` is a predicate (an if/else value).
struct ExpressionChain {
    pattern: bool,
    slot: String,
    /// (condition, value, statements before the value, connective form)
    arms: Vec<(String, String, Option<String>, String)>,
    /// (value, statements before the value)
    default: Option<(String, Option<String>)>,
    /// The source wrote a flat guard (`else`), not a braced one.
    flat: bool,
}

/// An `otherwise` arm: its value and the statements that run before it.
fn default_arm(text: &str) -> Option<(String, Option<String>)> {
    let (value, after) = match crate::prose::split_outside_fences(text, " after ") {
        Some((value, statements)) => (
            value,
            Some(statements.trim().trim_matches('`').trim().to_string()),
        ),
        None => (text, None),
    };
    let value = value.trim().trim_matches('`').trim();
    if !crate::code_source::is_expression(value) && !is_value_product(value) {
        return None;
    }
    Some((value.to_string(), after))
}

fn expression_chain(text: &str) -> Option<ExpressionChain> {
    // An imperative request has no owner: `returns A when C; otherwise B`.
    // Without this, `find(" returns ")` misses the first arm (there is no
    // leading space) and a whole request form refuses.
    let trimmed = text.trim_start();
    let rest = if let Some(rest) = trimmed.strip_prefix("returns ") {
        rest
    } else {
        let at = text.find(" returns ")?;
        // A chain is a whole-body form: the text before ` returns ` is the
        // function's name and nothing else. A preceding clause (`binds x to v;`)
        // belongs to the sequence law, which composes it with the chain — read
        // here, it is silently dropped and the spec loses its binding.
        if text[..at].contains(';') {
            return None;
        }
        &text[at + " returns ".len()..]
    };
    let rest = rest.trim().trim_end_matches('.').trim();
    // Arms are separated by '; ' or, when the sentence has no semicolon, by a
    // comma outside a span: `returns A when C, B when D, otherwise E`.
    let mut flat_default = false;
    let (default, arms_text): (Option<(String, Option<String>)>, Vec<String>) =
        if !rest.contains("; ") && rest.matches(" when ").count() > 1 {
            let (head, otherwise) = rest.split_once(" otherwise ")?;
            let default = default_arm(otherwise)?;
            // The comma before 'otherwise' belongs to the separator.
            let head = head.trim().trim_end_matches(',').trim();
            let mut parts: Vec<String> = Vec::new();
            let mut cursor = head;
            while let Some((part, tail)) = crate::prose::split_outside_fences(cursor, ", ") {
                parts.push(part.trim().to_string());
                cursor = tail;
            }
            parts.push(cursor.trim().to_string());
            (Some(default), parts)
        } else {
            // Arms are separated by `; ` outside a span: an arm block's
            // statements may themselves contain `; `.
            let mut clauses: Vec<&str> = Vec::new();
            let mut cursor = rest;
            while let Some((part, tail)) = crate::prose::split_outside_fences(cursor, "; ") {
                clauses.push(part);
                cursor = tail;
            }
            clauses.push(cursor);
            let (last, arms_text) = clauses.split_last()?;
            // `else` and `otherwise` are the same arm; the word carries the
            // form of the source's guard, which the writer must keep.
            let tail = last.trim();
            let (alternative, flat) = if let Some(rest) = tail.strip_prefix("else ") {
                (Some(rest), true)
            } else if let Some(rest) = tail.strip_prefix("otherwise ") {
                (Some(rest), false)
            } else {
                (None, false)
            };
            flat_default = flat;
            match alternative {
                Some(default) => (
                    Some(default_arm(default)?),
                    arms_text.iter().map(|arm| arm.to_string()).collect(),
                ),
                None => (None, clauses.iter().map(|arm| arm.to_string()).collect()),
            }
        };
    let mut pattern: Option<bool> = None;
    let mut slot = String::new();
    let mut arms = Vec::new();
    for clause in &arms_text {
        let clause = clause.trim();
        // An `else if` arm states its connective: `otherwise when C, returns V`.
        // A flat arm keeps `returns V when C`. The cue lies outside the code
        // spans, so a span quoting `, returns ` is data, not a connective.
        let (form, clause) = match clause.strip_prefix("otherwise when ") {
            Some(rest) => ("else_if", rest.trim()),
            None => ("", clause.strip_prefix("returns ").unwrap_or(clause).trim()),
        };
        let (value, rest) = if form == "else_if" {
            let (condition, value) = crate::prose::split_outside_fences(clause, ", returns ")?;
            (value.trim(), condition.trim())
        } else {
            let (value, rest) = clause.split_once(" when ")?;
            (value.trim(), rest.trim())
        };
        let value = value.trim_matches('`').trim();
        // A returned tuple is one value: the chain carries it like any other.
        if !crate::code_source::is_expression(value) && !is_value_product(value) {
            return None;
        }
        // A chained arm is a predicate, never a pattern: the reader's cue says
        // `if`, and a `match` arm has no `else`.
        if form != "else_if"
            && let Some((subject, key)) = crate::prose::split_outside_fences(rest, " is ")
        {
            if pattern == Some(false) {
                return None;
            }
            pattern = Some(true);
            let subject = subject.trim().trim_matches('`').trim();
            let key = key.trim().trim_matches('`').trim();
            if !pattern_shaped(subject, key) {
                return None;
            }
            if slot.is_empty() {
                slot = subject.to_string();
            } else if slot != subject {
                return None;
            }
            arms.push((key.to_string(), value.to_string(), None, form.to_string()));
        } else {
            if pattern == Some(true) {
                return None;
            }
            pattern = Some(false);
            // `returns V when C after S1; S2`: the arm runs statements before
            // its value.
            let (condition, after) = match crate::prose::split_outside_fences(rest, " after ") {
                Some((condition, statements)) => (
                    unfence_code(condition),
                    Some(statements.trim().trim_matches('`').trim().to_string()),
                ),
                None => (unfence_code(rest), None),
            };
            // A pipe inside a regex or a string is a character of the code; a
            // pipe in `|c| c == 's'` is a closure, and `A | B` a union. A
            // closure is a value only where the combinator is one the engine
            // models (`any`, `all`, `filter`, `map`, `find`, `position`); any
            // other closure leaves the predicate opaque and refuses.
            let quantified = [
                "any(|",
                "all(|",
                "filter(|",
                "map(|",
                "find(|",
                "position(|",
            ]
            .iter()
            .any(|combinator| condition.contains(combinator));
            // `matches!(x, "a" | "b")` carries a pattern alternation, not a
            // closure; a closure in any other call is not a modeled predicate.
            let patterned = condition.contains("matches!(");
            if (crate::code_source::pipe_outside_regex(&condition) && !quantified && !patterned)
                || !crate::code_source::is_expression(&condition)
            {
                return None;
            }
            arms.push((
                condition.to_string(),
                value.to_string(),
                after,
                form.to_string(),
            ));
        }
    }
    if std::env::var_os("RHEO_SPEC_DEBUG").is_some() {
        eprintln!("expression_chain: arms={arms:?} default={default:?}");
    }
    Some(ExpressionChain {
        pattern: pattern?,
        slot,
        arms,
        default,
        flat: flat_default,
    })
}

/// `when C, returns A; otherwise B`: the same predicate chain with the
/// condition first, as code→prose writes an if/else value.
fn when_returns_chain(text: &str) -> Option<(String, String, String)> {
    let at = text.find(" when ")?;
    let rest = &text[at + " when ".len()..];
    let (condition, rest) = rest.split_once(", returns ")?;
    let (then, otherwise) = rest.split_once("; otherwise ")?;
    let otherwise = otherwise
        .trim()
        .strip_prefix("returns ")
        .unwrap_or(otherwise);
    let clean = |value: &str| {
        value
            .trim()
            .trim_end_matches(['.', ';'])
            .trim()
            .trim_matches('`')
            .trim()
            .to_string()
    };
    let (condition, then, otherwise) = (clean(condition), clean(then), clean(otherwise));
    if [&condition, &then, &otherwise]
        .iter()
        .all(|part| crate::code_source::is_expression(part))
    {
        Some((condition, then, otherwise))
    } else {
        None
    }
}

/// A pattern is code: `_`, a tuple, a path with a payload, or a literal. The
/// slot is a path, never prose.
pub(crate) fn pattern_shaped(slot: &str, key: &str) -> bool {
    let slot_ok = crate::code_source::is_expression(slot);
    let key_ok = key == "_"
        || key.contains("::")
        || key.starts_with(['(', '"', '\'', '['])
        || key.chars().next().is_some_and(|ch| ch.is_ascii_uppercase());
    slot_ok && key_ok
}

fn return_conditional(lowered: &str) -> Option<(String, String, String, String)> {
    // An arm that runs statements before its value (`after S`) is a block
    // value: the expression-chain law carries the statements, not this one.
    if crate::prose::split_outside_fences(lowered, " after ").is_some() {
        return None;
    }
    // An imperative request has no leading name: `return 1 when x > 0, …`.
    let (name, rest) = if let Some(rest) = lowered.trim_start().strip_prefix("returns ") {
        (String::new(), rest.trim())
    } else {
        let at = lowered.find(" returns ")?;
        let name = lowered[..at]
            .trim()
            .trim_matches(['`', '"', '\''])
            .trim()
            .to_string();
        (name, lowered[at + " returns ".len()..].trim())
    };
    let (then, after) = rest.split_once(" when ")?;
    // A sentence with a second `when` is a chain: the arms law owns it.
    if after.matches(" when ").count() > 1 {
        return None;
    }
    // Two `otherwise` arms are a chain too: `otherwise when C, returns V;
    // otherwise D` states an `else if`, and the arms law carries its form.
    if after.matches(" otherwise ").count() > 1 {
        return None;
    }
    let (condition, otherwise) = after.split_once(" otherwise ")?;
    // A request ends with the target file: `otherwise -1 to src/lib.rs`.
    let otherwise = otherwise.split(" to ").next().unwrap_or(otherwise);
    // The sentence fences its values with backticks; a quote is the value's
    // own syntax (`"pos"` is a string, `pos` is a name). Stripping it turned
    // a valid string return into an identifier the writer emitted unquoted.
    let clean = |text: &str| text.trim().trim_matches('`').trim().to_string();
    Some((name, clean(then), clean(condition), clean(otherwise)))
}

/// `groups each item in items by keyOf(item)`: a partition of the collection
/// under the key the sentence states. The cue is the whole clause, so a
/// sentence that hedges or chains another mechanism is not this law.
fn group_by_clause(text: &str) -> Option<(String, String, String)> {
    let lower = text.to_ascii_lowercase();
    let start = lower.find("groups each ")? + "groups each ".len();
    let in_at = lower[start..].find(" in ")? + start;
    let by_at = lower[in_at + 4..].find(" by ")? + in_at + 4;
    let binder = text[start..in_at].trim().trim_matches('`').trim();
    let collection = text[in_at + 4..by_at].trim().trim_matches('`').trim();
    let key = text[by_at + 4..]
        .trim()
        .trim_end_matches('.')
        .trim()
        .trim_matches('`')
        .trim();
    if binder.is_empty()
        || collection.is_empty()
        || key.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    Some((binder.to_string(), collection.to_string(), key.to_string()))
}

/// `keeps the first occurrence of each `x` in `xs``: one fold that keeps the
/// first item, in source order. The cue is the whole clause.
fn dedup_clause(text: &str) -> Option<(String, String)> {
    let lower = text.to_ascii_lowercase();
    let cue = "keeps the first occurrence of each ";
    let start = lower.find(cue)? + cue.len();
    let in_at = lower[start..].find(" in ")? + start;
    let binder = text[start..in_at].trim().trim_matches('`').trim();
    let collection = text[in_at + 4..]
        .trim()
        .trim_end_matches('.')
        .trim()
        .trim_matches('`')
        .trim();
    if binder.is_empty()
        || collection.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    Some((binder.to_string(), collection.to_string()))
}

/// `keeps the xs when x > 0 and maps each x to x * 2`: filter then map over
/// the same set, with no reduction. The three-stage form is not this law.
/// The filter_map cue: keeps each BINDER in COLLECTION when VALUE is present,
/// mapping it to VALUE. The original text is sliced so the mixed-case code
/// survives; the lower copy is only for the cue positions.
fn filter_map_clause(text: &str) -> Option<(String, String, String)> {
    let lower = text.to_ascii_lowercase();
    let start = lower.find("keeps each ")? + "keeps each ".len();
    let in_at = lower[start..].find(" in ")? + start;
    let when_at = lower[in_at + 4..].find(" when ")? + in_at + 4;
    let present_at = lower[when_at + 6..].find(" is present")? + when_at + 6;
    let mapping = ", mapping it to ";
    let after = present_at + " is present".len();
    let map_at = lower[after..].find(mapping)? + after + mapping.len();
    let binder = text[start..in_at].trim().trim_matches('\u{60}').trim();
    let collection = text[in_at + 4..when_at]
        .trim()
        .trim_matches('\u{60}')
        .trim();
    let value = text[when_at + 6..present_at]
        .trim()
        .trim_matches('\u{60}')
        .trim();
    let again = text[map_at..]
        .trim()
        .trim_end_matches('.')
        .trim()
        .trim_matches('\u{60}')
        .trim();
    if binder.is_empty()
        || collection.is_empty()
        || value.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        || value != again
    {
        return None;
    }
    Some((
        collection.to_string(),
        binder.to_string(),
        value.to_string(),
    ))
}

fn filter_map(lowered: &str) -> Option<(String, String, String, String, String)> {
    // `maps each x in xs to x * 2 when x > 0`: the binder comes first, so the
    // predicate never names a free variable.
    if let Some(bound) = map_when(lowered) {
        return Some(bound);
    }
    let (filter_text, map_text) = lowered.split_once(" and maps each ")?;
    if map_text.contains(" and returns ")
        || map_text.contains(" then joins the results with ")
        || map_text.contains(" and joins the results with ")
    {
        return None;
    }
    let (iter, relation, threshold, _binder, _copy) = filter_clause(filter_text).or_else(|| {
        predicate_filter_clause(filter_text).map(|(iter, predicate, binder, _)| {
            (
                iter,
                "predicate".to_string(),
                predicate,
                binder,
                String::new(),
            )
        })
    })?;
    let (var, expr) = map_text.split_once(" to ")?;
    let var = var.trim().trim_matches('`').trim();
    let expr = expr
        .rsplit_once(" to ")
        .map(|(expr, _)| expr)
        .unwrap_or(expr)
        .trim()
        .trim_matches('`')
        .trim();
    if var.is_empty()
        || expr.is_empty()
        || !var
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    if std::env::var_os("RHEO_SPEC_DEBUG").is_some() {
        eprintln!(
            "filter_map: iter={iter} relation={relation} threshold={threshold} var={var} expr={expr}"
        );
    }
    Some((iter, relation, threshold, var.to_string(), expr.to_string()))
}

/// `maps each x in xs to x * 2 when x > 0`: a map and a filter, binder first.
fn map_when(lowered: &str) -> Option<(String, String, String, String, String)> {
    let lowered = strip_owner(lowered).trim_end_matches('.').trim();
    let rest = lowered.strip_prefix("maps each ")?;
    let (var, rest) = rest.split_once(" in ")?;
    let (iter, rest) = rest.split_once(" to ")?;
    let (expr, predicate) = rest.split_once(" when ")?;
    if predicate.contains(" and returns ") {
        return None;
    }
    let var = unfence(var);
    let iter = unfence(iter);
    let expr = unfence(expr);
    let predicate = unfence(predicate);
    if var.is_empty() || iter.is_empty() || expr.is_empty() || predicate.is_empty() {
        return None;
    }
    let (relation, threshold) = match condition(&predicate) {
        Some(found)
            if matches!(found.relation.as_str(), "lt" | "gt") && found.subject.trim() == var =>
        {
            (found.relation, unfence(&found.object))
        }
        _ => ("predicate".to_string(), predicate),
    };
    Some((iter, relation, threshold, var, expr))
}

/// `returns the `parts` joined by `, ``: a collection and a separator.
fn join_clause(text: &str) -> Option<(String, String)> {
    let lowered = strip_owner(text).trim_end_matches('.').trim();
    let rest = lowered
        .split_once(" returns the ")
        .map(|(_, rest)| rest)
        .or_else(|| lowered.strip_prefix("returns the "))?;
    let (collection, separator) = rest.split_once(" joined by ")?;
    let collection = unfence_span(collection.trim());
    let separator = join_separator(separator.trim())?;
    (!collection.is_empty() && !separator.is_empty()).then_some((collection, separator))
}

/// `maps each x in xs to x * 2`.
/// `keeps the xs when x > 0 and maps each x to x * 2 and returns the sum of
/// them`: filter, map, reduce in one pass over the same set.
/// A rendered collection: `maps each (x, i) in xs to E, then joins the
/// results with S`. The params are one tuple, so `and` never means two sets;
/// the join is a second clause over the mapped results.
fn render_join(text: &str) -> Option<(String, String, String, String)> {
    let lowered = strip_owner(text).trim_end_matches('.').trim();
    // `maps each (a, b) …`, `maps each a, b …`, or the condensed `maps a, b …`.
    let rest = lowered
        .strip_prefix("maps each ")
        .or_else(|| lowered.strip_prefix("maps "))?;
    let (vars, rest) = rest.split_once(" in ")?;
    let vars = vars.trim();
    let vars = vars.strip_prefix('(').unwrap_or(vars);
    let vars = vars.strip_suffix(')').unwrap_or(vars);
    let (iter, after) = rest.split_once(" to ")?;
    // The join is a second clause; "the results" may be assumed.
    let (expr, separator) = after
        .split_once(" then joins the results with ")
        .or_else(|| after.split_once(", then joins the results with "))
        .or_else(|| after.split_once(", then joins with "))
        .or_else(|| after.split_once(" then joins with "))?;
    let mut params = Vec::new();
    for var in vars.split(',') {
        let name = unfence_span(var);
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return None;
        }
        params.push(name);
    }
    let expr = unfence_span(expr);
    let iter = unfence_span(iter);
    let separator = join_separator(separator)?;
    if params.is_empty() || expr.is_empty() || iter.is_empty() || separator.is_empty() {
        return None;
    }
    Some((iter, params.join(", "), expr, separator))
}

/// A separator is either a quoted code literal or one declared phrase. The
/// phrase becomes a semantic value (`newline`), never a language's syntax.
/// `returns the a, b and c joined by S`: a literal list joined. Each item is
/// an expression, or a noun phrase whose parameter name is the declared
/// snake-case mapping. The list has at least two values; one value is the
/// collection join's sentence.
pub(crate) fn list_join_clause(text: &str) -> Option<(Vec<String>, String)> {
    let lowered = strip_owner(text).trim_end_matches('.').trim();
    let rest = lowered.strip_prefix("returns ")?;
    let (list, separator) = rest.rsplit_once(" joined by ")?;
    let list = list.replace(" and ", ", ");
    let mut values = Vec::new();
    for part in list.split(',') {
        let part = part.trim().trim_start_matches("the ").trim();
        let part = unfence(part);
        if part.is_empty() {
            return None;
        }
        if crate::code_source::is_expression(&part) {
            values.push(part);
        } else if part
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == ' ' || ch == '_')
        {
            // A noun phrase names a parameter: the shared identifier mapping
            // (`filter type` -> `filter_type`), never a guessed expression.
            let name = ident(&part);
            if name.is_empty() {
                return None;
            }
            values.push(name);
        } else {
            return None;
        }
    }
    if values.len() < 2 {
        return None;
    }
    let separator = join_separator(separator.trim())?;
    Some((values, separator))
}
fn join_separator(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.').trim();
    if text.starts_with('`') {
        return Some(unfence_span(text));
    }
    // A literal separator keeps its source spelling (quotes included).
    if text.starts_with('"') || text.starts_with('\'') {
        return Some(text.to_string());
    }
    let phrase = text
        .strip_prefix("a ")
        .or_else(|| text.strip_prefix("an "))
        .unwrap_or(text)
        .trim();
    let value = match phrase {
        "line break" | "newline" | "new line" => "newline",
        "comma" | "commas" => "comma",
        "colon" | "colons" => "colon",
        "space" => "space",
        "empty string" | "nothing" => "empty",
        _ => return None,
    };
    Some(value.to_string())
}

/// `returns `A`, or `B` when the attempt raises `E``: a fallible value with
/// a fallback. The values keep their source spelling; the error is a name.
fn recover_effects(text: &str, span: &Span) -> Option<Vec<Effect>> {
    let rest = text.trim().trim_end_matches('.');
    let rest = rest.split_once(" returns ")?.1.trim();
    let rest = rest.strip_prefix('`')?;
    let (attempt, rest) = rest.split_once("`, or `")?;
    let (fallback, rest) = rest.split_once("` when the attempt raises `")?;
    let error = rest
        .trim()
        .trim_end_matches('.')
        .trim_end_matches('`')
        .trim();
    if attempt.trim().is_empty() || fallback.trim().is_empty() || error.is_empty() {
        return None;
    }
    Some(vec![Effect {
        form: attempt.trim().to_string(),
        binders: String::new(),
        declaration: String::new(),
        kind: "recover",
        subject: String::new(),
        relation: error.to_string(),
        object: fallback.trim().to_string(),
        span: span.clone(),
    }])
}

/// Strip every syntax backtick from a code value. A double-fenced span keeps
/// its inner backticks; a backtick inside a string or comment is data.
pub fn unfence_code(text: &str) -> String {
    let text = text.trim();
    // A fence that encloses the whole text is quoting one span, and its width
    // is the run's own: `` `` `x` `` `` is a template literal, `x` is a name.
    if enclosing_fence(text).is_some() {
        return unfence_span(text);
    }
    // An inline span in prose is quoted text, not a literal: drop the marks.
    // A backtick inside a char literal is data and stays.
    let mask = crate::code_source::code_mask_without_templates(text);
    text.char_indices()
        .filter(|(at, ch)| !(*ch == '`' && mask.get(*at).copied().unwrap_or(true)))
        .map(|(_, ch)| ch)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The width of a backtick fence enclosing the whole text, when no interior
/// run of that width exists (the closing fence is unique).
fn enclosing_fence(text: &str) -> Option<usize> {
    let ticks = text.chars().take_while(|ch| *ch == '`').count();
    if ticks == 0 || text.len() <= 2 * ticks || !text.ends_with(&"`".repeat(ticks)) {
        return None;
    }
    let inner = &text[ticks..text.len() - ticks];
    let mut run = 0usize;
    for ch in inner.chars() {
        if ch == '`' {
            run += 1;
            if run >= ticks {
                return None;
            }
        } else {
            run = 0;
        }
    }
    Some(ticks)
}

/// A chain arm's condition: a code expression verbatim, or a prose
/// comparison (`op is 0`) lowered to its code form.
pub(crate) fn arm_condition(text: &str) -> Option<String> {
    let text = unfence_code(text);
    let prose = [
        " is ",
        " falls below",
        " is below",
        " is above",
        " exceeds",
        " equals",
    ]
    .iter()
    .any(|cue| text.contains(cue));
    if !prose && crate::code_source::is_expression(&text) {
        return Some(text);
    }
    let found = condition(&text)?;
    let op = found.operator()?;
    let object = if literal_kind(&found.object).is_some() {
        found.object.clone()
    } else {
        literal_or_ident(&found.object)
    };
    Some(format!("{} {op} {object}", ident(&found.subject)))
}

/// Strip the outer backtick run, keeping any backticks inside the span.
pub(crate) fn unfence_span(text: &str) -> String {
    let text = text.trim().trim_end_matches(['.', ',', ';']).trim();
    let ticks = text.chars().take_while(|ch| *ch == '`').count();
    if ticks == 0 {
        return text.to_string();
    }
    let body = text
        .get(ticks..text.len().saturating_sub(ticks))
        .unwrap_or("");
    body.trim().to_string()
}

type FilterMapReduce = (String, String, String, String, String, String, String);

fn filter_map_reduce(text: &str) -> Option<FilterMapReduce> {
    let lowered = strip_owner(text);
    let (left, right) = lowered.split_once(" and returns ")?;
    let (filter_text, map_text) = left.split_once(" and maps each ")?;
    let (iter, relation, threshold, binder, _copy) = filter_clause(filter_text).or_else(|| {
        predicate_filter_clause(filter_text).map(|(iter, predicate, binder, _)| {
            (
                iter,
                "predicate".to_string(),
                predicate,
                binder,
                String::new(),
            )
        })
    })?;
    // The set is the filtered `iter`, so the map names only its variable:
    // `maps each x to x * 2`.
    let (var, expr) = map_text.split_once(" to ")?;
    let var = var.trim().trim_matches('`').trim();
    let expr = expr
        .rsplit_once(" to ")
        .map(|(expr, _)| expr)
        .unwrap_or(expr)
        .trim()
        .trim_matches('`')
        .trim();
    if var.is_empty()
        || expr.is_empty()
        || !var
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let (var, expr) = (var.to_string(), expr.to_string());
    let right = right.trim().strip_prefix("the ").unwrap_or(right.trim());
    let op = ["sum", "product", "largest", "smallest", "count"]
        .into_iter()
        .find(|op| right.starts_with(&format!("{op} of ")))?;
    let object = right.split(" of ").nth(1)?.split(" to ").next()?.trim();
    if !matches!(object, "them" | "it" | "the values" | "the results") {
        return None;
    }
    let op = match op {
        "largest" => "max",
        "smallest" => "min",
        other => other,
    };
    Some((iter, relation, threshold, binder, var, expr, op.to_string()))
}

/// `maps each x in xs to x * 2 and returns the sum of them`: a map and a
/// reduction of the mapped set, in one pass.
fn map_reduce(text: &str) -> Option<(String, String, String, String)> {
    let lowered = strip_owner(text);
    let (left, right) = lowered.split_once(" and returns ")?;
    let (iter, var, expr) = map_clause(left)?;
    let right = right.trim().strip_prefix("the ").unwrap_or(right.trim());
    let op = ["sum", "product", "largest", "smallest", "count"]
        .into_iter()
        .find(|op| right.starts_with(&format!("{op} of ")))?;
    let object = right.split(" of ").nth(1)?.split(" to ").next()?.trim();
    if !matches!(object, "them" | "it" | "the values" | "the results") {
        return None;
    }
    let op = match op {
        "largest" => "max",
        "smallest" => "min",
        other => other,
    };
    Some((iter, var, expr, op.to_string()))
}

fn map_clause(lowered: &str) -> Option<(String, String, String)> {
    let lowered = strip_owner(lowered);
    let rest = lowered.strip_prefix("maps each ")?;
    let (var, rest) = rest.split_once(" in ")?;
    let (iter, after) = rest.split_once(" to ")?;
    // A request ends with the target file; the last ` to ` is that boundary.
    let expr = after
        .rsplit_once(" to ")
        .map(|(expr, _)| expr)
        .unwrap_or(after);
    let var = unfence_span(var);
    let iter = unfence_span(iter);
    let expr = unfence_span(expr);
    // A `when` tail is a filter, not part of the mapped expression: the
    // binder-first filter+map law owns it.
    if expr
        .split_once(" when ")
        .is_some_and(|(_, tail)| !tail.trim().is_empty())
        && !expr.starts_with("if ")
    {
        return None;
    }
    if var.is_empty() || iter.is_empty() || expr.is_empty() {
        return None;
    }
    Some((iter, var, expr))
}

/// `returns the average of `values`, or `0` when there are none`: a total
/// average, where the empty case is stated by the sentence. The bare average
/// has no default and refuses.
fn average_clause(text: &str) -> Option<(String, String)> {
    let lowered = strip_owner(text);
    let rest = lowered.strip_prefix("returns the average of ")?;
    let (collection, rest) = rest.split_once(", or ")?;
    let rest = rest.trim().trim_end_matches('.');
    let default = rest
        .strip_suffix(" when there are none")
        .or_else(|| rest.strip_suffix(" when there is none"))?
        .trim();
    let collection = unfence(collection.trim());
    let default = unfence(default);
    if collection.is_empty() || default.is_empty() || !crate::code_source::is_expression(&default) {
        return None;
    }
    Some((collection, default))
}

/// `keeps the xs when x > 0` / `keeps the xs when x < 10`.
/// `keeps the xs when x > 0 and returns the sum of them`: a filter and a
/// reduction of the filtered set. The anaphor is only `them`/`it`/`the values`/
/// `the results`; another noun is a different set and refuses.
fn filter_reduce(text: &str) -> Option<(String, String, String, String, String)> {
    let lowered = strip_owner(text);
    let (left, right) = lowered.split_once(" and returns ")?;
    let (iter, relation, threshold, binder, _copy) = filter_clause(left).or_else(|| {
        predicate_filter_clause(left).map(|(iter, predicate, binder, _)| {
            (
                iter,
                "predicate".to_string(),
                predicate,
                binder,
                String::new(),
            )
        })
    })?;
    let right = right.trim().strip_prefix("the ").unwrap_or(right.trim());
    let op = ["sum", "product", "largest", "smallest", "count"]
        .into_iter()
        .find(|op| right.starts_with(&format!("{op} of ")))?;
    let object = right.split(" of ").nth(1)?.split(" to ").next()?.trim();
    if !matches!(object, "them" | "it" | "the values" | "the results") {
        return None;
    }
    let op = match op {
        "largest" => "max",
        "smallest" => "min",
        other => other,
    };
    Some((iter, relation, threshold, op.to_string(), binder))
}

/// A code→prose sentence starts with its subject in backticks
/// (`` `positives` keeps … ``); a request starts at the verb.
pub(crate) fn unfence(text: &str) -> String {
    text.trim()
        .trim_end_matches(['.', ',', ';'])
        .trim()
        .trim_matches('`')
        .trim()
        .to_string()
}

fn strip_owner(text: &str) -> &str {
    let text = text.trim();
    if let Some(rest) = crate::prose::bare_owner(text) {
        return rest;
    }
    let Some(after) = text.strip_prefix('`') else {
        return text;
    };
    let Some(close) = after.find('`') else {
        return text;
    };
    // The first fenced span is the owner when a clause cue follows it. The
    // owner may carry syntax (`agreed<'a>`), so the name is not a bare
    // identifier.
    let rest = after[close + 1..].trim_start();
    const CUES: [&str; 18] = [
        "returns ",
        "keeps ",
        "keep ",
        "binds ",
        "sets ",
        "adds ",
        "subtracts ",
        "multiplies ",
        "divides ",
        "appends ",
        "maps ",
        "for each ",
        "then ",
        "when ",
        "otherwise ",
        "does nothing",
        "writes ",
        "folds ",
    ];
    if CUES.iter().any(|cue| rest.starts_with(cue)) {
        rest
    } else {
        text
    }
}

/// The operators a bare predicate must carry to be code rather than prose.
/// One table: `condition` reads the same spellings, so a comparison the
/// sentence can state is a comparison the filter can read.
const PREDICATE_OPERATORS: [&str; 11] = [
    " == ", " != ", " === ", " !== ", " >= ", " <= ", " < ", " > ", " && ", " || ", "!",
];

/// `keeps the xs when `x % 2 == 0``: the predicate is one code span, not a
/// prose comparison. The span is an expression; the emitter binds its first
/// identifier as the element. The fence is a spelling, not the grammar: a bare
/// `expense.amount > 10` is the same predicate, and the operator is what
/// separates it from a bare noun.
fn predicate_filter_clause(lowered: &str) -> Option<(String, String, String, String)> {
    let lowered = strip_owner(lowered);
    let rest = lowered
        .strip_prefix("keeps ")
        .or_else(|| lowered.strip_prefix("keep "))?;
    // `keeps each x in xs when `pred`` binds the element.
    let (binder, rest, copy) = match rest.strip_prefix("each ") {
        Some(bound) => {
            let (binder_text, rest) = bound.split_once(" in ")?;
            let (binder, copy) = binder_copy(binder_text);
            (unfence(binder), rest, copy)
        }
        None => (String::new(), rest.strip_prefix("the ").unwrap_or(rest), ""),
    };
    let (iter, condition) = rest.split_once(" when ")?;
    let condition = condition.split(" to ").next().unwrap_or(condition).trim();
    // A three-stage sentence (`… and maps each … and returns …`) is the
    // stage law's, not a filter whose predicate is the whole tail.
    if condition.contains(" and maps each ") || condition.contains(" and returns ") {
        return None;
    }
    let fenced = condition.starts_with('`') && condition.ends_with('`') && condition.len() > 2;
    let predicate = if fenced {
        condition.trim_matches('`').trim()
    } else {
        condition
    };
    if predicate.is_empty() || !crate::code_source::is_expression(predicate) {
        return None;
    }
    // A bare noun is a name, not a predicate; prose does not carry these
    // operators. The fence is the only alternative spelling.
    if !fenced && !PREDICATE_OPERATORS.iter().any(|op| predicate.contains(op)) {
        return None;
    }
    Some((
        unfence(iter.trim()),
        predicate.to_string(),
        binder,
        copy.to_string(),
    ))
}

/// A clause that is a value mechanism, for a sequence's value tail: the same
/// sentence a whole-body mechanism projects (`keeps each x in xs when …`).
/// A statement clause, or a clause carrying a statement, is not a value.
pub(crate) fn clause_value(text: &str, span: &Span) -> Option<Vec<Effect>> {
    thread_local! {
        /// A clause is a value only when it is not itself being parsed as one:
        /// the sequence parser re-enters this check on its own clause, so the
        /// latch is the recursion boundary.
        static IN_VALUE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    // A value mechanism is one clause. A semicolon outside a fence means the
    // text is a run of statements, which the sequence law owns.
    if crate::prose::contains_outside_fences(text, ';') {
        return None;
    }
    if IN_VALUE.with(|inside| inside.replace(true)) {
        return None;
    }
    let parsed = project_sentence("clause", text);
    IN_VALUE.with(|inside| inside.set(false));
    let spec = parsed.ok()?;
    // A reduction or a join tail already has its own clause law, which states
    // the mechanism (and, for a reduction, marks the tail). This hook is for a
    // transform with no reduce: a filter or a map at the end of a clause run.
    let value = |kind: &str| {
        // A literal list is the join's items: the join law owns the pair.
        matches!(kind, "filter" | "map" | "map_ref" | "list_item")
            || crate::synth_body::tail_value_kind(kind)
    };
    if spec.effects.is_empty() || !spec.effects.iter().all(|effect| value(effect.kind)) {
        return None;
    }
    let mut effects = spec.effects;
    for effect in &mut effects {
        effect.span = span.clone();
    }
    Some(effects)
}

/// `keeps each x in xs when cond and maps each x to value, then joins the
/// results with sep`: a filter, a projection, and a join.
fn filter_map_join_clause(
    lowered: &str,
) -> Option<(String, String, String, String, String, String)> {
    let lowered = strip_owner(lowered).trim_end_matches('.').trim();
    let rest = lowered
        .strip_prefix("keeps ")
        .or_else(|| lowered.strip_prefix("keep "))?;
    let bound = rest.strip_prefix("each ")?;
    let (binder_text, rest) = bound.split_once(" in ")?;
    let (binder, _copy) = binder_copy(binder_text);
    let (iter, after) = rest.split_once(" when ")?;
    let (condition, after) = after.split_once(" and maps each ")?;
    let (map_binder, after) = after.split_once(" to ")?;
    let (value, separator) = after
        .split_once(", then joins the results with ")
        .or_else(|| after.split_once(" then joins the results with "))
        .or_else(|| after.split_once(" and joins the results with "))
        .or_else(|| after.split_once(", then joins with "))?;
    let binder = unfence(binder);
    let condition = unfence_span(condition.trim());
    let map_binder = unfence(map_binder.trim());
    let mut value = unfence_span(value.trim());
    // `maps each pair to the value`: a noun in the value slot is the element's
    // field, not an expression. The same projection the filter condition uses.
    if !crate::code_source::is_expression(&value)
        && !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == ' ' || ch == '_')
    {
        let noun = value.trim_start_matches("the ").trim();
        value = format!("{map_binder}.{}", ident(noun));
    }
    let separator = join_separator(separator.trim())?;
    if iter.trim().is_empty() || binder.is_empty() || condition.is_empty() {
        return None;
    }
    Some((
        unfence_span(iter.trim()),
        binder,
        condition,
        map_binder,
        value,
        separator,
    ))
}

/// `keeps each copied x in xs when cond, then joins the results with sep`.
fn filter_join_clause(lowered: &str) -> Option<(String, String, String, String)> {
    let lowered = strip_owner(lowered).trim_end_matches('.').trim();
    let rest = lowered
        .strip_prefix("keeps ")
        .or_else(|| lowered.strip_prefix("keep "))?;
    let (binder, rest) = match rest.strip_prefix("each ") {
        Some(bound) => {
            let (binder_text, rest) = bound.split_once(" in ")?;
            let (binder, _copy) = binder_copy(binder_text);
            (unfence(binder), rest)
        }
        None => (String::new(), rest.strip_prefix("the ").unwrap_or(rest)),
    };
    let (iter, after) = rest.split_once(" when ")?;
    let (condition, separator) = after
        .split_once(", then joins the results with ")
        .or_else(|| after.split_once(" then joins the results with "))
        .or_else(|| after.split_once(" then joins with "))?;
    let condition = unfence_span(condition.trim());
    let separator = join_separator(separator.trim())?;
    if iter.trim().is_empty() || binder.is_empty() || condition.is_empty() {
        return None;
    }
    Some((unfence_span(iter.trim()), binder, condition, separator))
}

fn filter_clause(lowered: &str) -> Option<(String, String, String, String, String)> {
    let lowered = strip_owner(lowered);
    let rest = lowered
        .strip_prefix("keeps ")
        .or_else(|| lowered.strip_prefix("keep "))?;
    // `keeps each x in xs when c` binds the element; `keeps the xs when c`
    // is the legacy request form, whose binder the emitter derives.
    let (binder, rest, copy) = match rest.strip_prefix("each ") {
        Some(bound) => {
            // `each copied x in xs` and `each cloned x in xs` state the copy
            // form; the cue is not part of the binder.
            let (binder_text, rest) = bound.split_once(" in ")?;
            let (binder, copy) = binder_copy(binder_text);
            (unfence(binder), rest, copy)
        }
        None => (String::new(), rest.strip_prefix("the ").unwrap_or(rest), ""),
    };
    let (iter, condition_text) = rest.split_once(" when ")?;
    // A request ends with the target file.
    let condition_text = condition_text
        .split(" to ")
        .next()
        .unwrap_or(condition_text);
    let found = condition(&unfence(condition_text))?;
    if found.subject.trim().is_empty() || !matches!(found.relation.as_str(), "lt" | "gt") {
        return None;
    }
    Some((
        unfence(iter.trim()),
        found.relation,
        unfence(&found.object),
        binder,
        copy.to_string(),
    ))
}

/// A binder's leading copy cue. `each cloned x` and `each copied x` state the
/// element's copy form; the cue is not part of the binder, whether the source
/// fenced the cue with the name (`` `cloned x` ``) or not.
fn binder_copy(text: &str) -> (&str, &'static str) {
    const CUES: [(&str, &str); 2] = [("copied ", "copied"), ("cloned ", "cloned")];
    let text = text.trim();
    let plain = CUES
        .iter()
        .find_map(|(cue, form)| text.strip_prefix(cue).map(|rest| (rest, *form)));
    if let Some(found) = plain {
        return found;
    }
    let inner = text
        .strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
        .unwrap_or("");
    for (cue, form) in CUES {
        if let Some(rest) = inner.strip_prefix(cue) {
            return (rest, form);
        }
    }
    (text, "")
}

/// A two-value return: an integer/boolean guard (`x < 0`) or a closed string
/// predicate (`subject.ends_with('s')`). `None` when the condition is outside
/// both vocabularies.
fn value_return_spec(
    name: &str,
    then: String,
    condition_text: &str,
    otherwise: String,
    span: &Span,
) -> Option<Spec> {
    let guard = |subject: String, relation: String, surface: &str, object: String| Effect {
        form: surface.to_string(),
        binders: String::new(),
        declaration: String::new(),
        kind: "guard",
        subject,
        relation,
        object,
        span: span.clone(),
    };
    let returns = |subject: String| {
        vec![
            Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "return",
                subject: subject.clone(),
                relation: then.clone(),
                object: "then".to_string(),
                span: span.clone(),
            },
            Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "return",
                subject,
                relation: otherwise.clone(),
                object: "otherwise".to_string(),
                span: span.clone(),
            },
        ]
    };
    if let Some(found) = condition(condition_text) {
        // A literal keeps its own syntax: `'X'` is a char, `X` is a name.
        let object = if literal_kind(&found.object).is_some() {
            found.object
        } else {
            literal_or_ident(&found.object)
        };
        let mut effects = vec![guard(
            ident(&found.subject),
            found.relation,
            found.surface,
            object,
        )];
        effects.extend(returns(ident(name)));
        return Some(Spec {
            claim: String::new(),
            effects,
        });
    }
    // A string predicate needs string outcomes: `returns `None` when
    // xs.is_empty()` is a boolean guard, not a string test.
    if literal_kind(&then).is_none() || literal_kind(&otherwise).is_none() {
        return None;
    }
    let (slot, predicate) = string_predicate(condition_text)?;
    let mut effects = vec![guard(slot, "str_cond".to_string(), "", predicate)];
    effects.extend(returns(ident(name)));
    Some(Spec {
        claim: String::new(),
        effects,
    })
}

/// A returned quoted string under a closed predicate, from the raw text.
fn string_return(text: &str) -> Option<(String, String, String, String)> {
    let at = text.find(" returns ")?;
    let rest = &text[at + " returns ".len()..];
    let (then, rest) = rest.split_once(" when ")?;
    let (cond, otherwise) = rest.split_once("; otherwise ")?;
    let clean = |value: &str| {
        value
            .trim()
            .trim_end_matches(['.', ';'])
            .trim()
            .trim_matches('`')
            .trim()
            .to_string()
    };
    let then = clean(then);
    let otherwise = clean(otherwise);
    if literal_kind(&then) != Some("str") || literal_kind(&otherwise) != Some("str") {
        return None;
    }
    let condition = cond.trim().trim_matches('`').trim();
    let (slot, predicate) = string_predicate(condition)?;
    Some((slot, then, predicate, otherwise))
}

/// A closed string predicate on one slot: `ends_with`/`starts_with`/`contains`
/// with a string or char literal, or `is_empty`, combined with `!`, `&&`, `||`,
/// and parentheses. The surface text is carried as data; only the closed
/// vocabulary is validated, so a closure or a free call refuses.
fn string_predicate(cond: &str) -> Option<(String, String)> {
    // A bare slot is not a predicate: `when on` is a boolean, not a closed
    // string test. Only a call, a negation, or a logical composition is one.
    if !(cond.contains('(')
        || cond.contains("&&")
        || cond.contains("||")
        || cond.trim_start().starts_with('!'))
    {
        return None;
    }
    // The surface is parsed into the one closed term; the `Spec` carries the
    // Rust projection of that term, not the observed text. Another language is
    // an emitter over the same term (`term::SpannedTerm::emit_go`).
    let term = crate::term::SpannedTerm::parse(cond)?;
    let slot = term.slot()?.to_string();
    Some((slot, term.emit_rust()))
}

/// A total ground-literal dispatch: one scrutinee, distinct keys, one default.
/// Keys and values are string, integer, boolean, or character literals; a
/// non-literal (a call, a pattern, a binding) refuses.
struct Dispatch {
    name: String,
    scrutinee: String,
    arms: Vec<(String, String)>,
    default: String,
}

fn dispatch(text: &str) -> Option<Dispatch> {
    // An imperative sentence has no owner: `returns A when x is 1; …`. Without
    // this, `find(" returns ")` lands on the *second* arm and the first is
    // silently lost.
    let (name, rest) = if let Some(rest) = text.trim_start().strip_prefix("returns ") {
        (String::new(), rest.trim())
    } else {
        let at = text.find(" returns ")?;
        (
            text[..at].trim().trim_matches('`').trim().to_string(),
            text[at + " returns ".len()..].trim(),
        )
    };
    let rest = rest.trim_end_matches('.').trim();
    let clauses: Vec<&str> = rest.split("; ").collect();
    let (last, arms_text) = clauses.split_last()?;
    let default = last.trim().strip_prefix("otherwise ")?.trim();
    let default = default.trim_matches('`').trim().to_string();
    if literal_kind(&default).is_none() && !arm_token(&default) {
        return None;
    }
    let mut scrutinee: Option<String> = None;
    let mut arms = Vec::new();
    for clause in arms_text {
        // The first clause follows the shared `returns` of the sentence.
        let clause = clause.trim();
        let clause = clause.strip_prefix("returns ").unwrap_or(clause).trim();
        let (value, rest) = clause.split_once(" when ")?;
        // A dispatch key is an identity: `S is K`. A `==` is a code
        // comparison (`expr % 2 == 0`) and belongs to the value-if law; reading
        // it as a key fabricated a match over `expr % 2`.
        let (subject, key) = rest.split_once(" is ")?;
        let value = value.trim().trim_matches('`').trim().to_string();
        let subject = subject.trim().trim_matches('`').trim().to_string();
        let key = key.trim().trim_matches('`').trim().to_string();
        if (literal_kind(&key).is_none() && !pattern_token(&key))
            || (literal_kind(&value).is_none() && !arm_token(&value))
        {
            return None;
        }
        match &scrutinee {
            Some(existing) if existing != &subject => return None,
            None => scrutinee = Some(subject),
            _ => {}
        }
        arms.push((key, value));
    }
    let scrutinee = scrutinee?;
    if arms.is_empty() {
        return None;
    }
    let mut seen = std::collections::BTreeSet::new();
    if !arms.iter().all(|(key, _)| seen.insert(key.clone())) {
        return None;
    }
    Some(Dispatch {
        name,
        scrutinee,
        arms,
        default,
    })
}

/// The surface shape of a dispatch: a named function, at least two clauses,
/// each `… when …`, and a final `otherwise …`. Whether the parts are ground
/// literals is the parser's job; this only decides where a refusal belongs.
/// The prefix of a whole-body sentence is the owner, not a clause. A fenced
/// name may carry generics or a lifetime; a bare owner is one identifier.
fn owner_only(head: &str) -> bool {
    let head = head.trim();
    if let Some(inner) = head
        .strip_prefix('`')
        .and_then(|rest| rest.strip_suffix('`'))
    {
        return !inner.is_empty() && !inner.contains('`');
    }
    !head.is_empty()
        && head
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '$')
}

/// A whole-body returned control expression: `returns match … { … }`. The
/// prefix must be the owner: a clause before ` returns ` (`for each …`,
/// `when …`, `then …`) is a body, and quoting only its tail would drop it.
fn returned_control_value(text: &str) -> Option<String> {
    let at = text.find(" returns ")?;
    if !owner_only(&text[..at]) {
        return None;
    }
    let value = unfence(text[at + " returns ".len()..].trim().trim_end_matches('.'));
    if !["match ", "if ", "loop ", "unsafe {", "const {", "async {"]
        .iter()
        .any(|cue| value.starts_with(cue))
        || !crate::code_source::is_expression(&value)
    {
        return None;
    }
    Some(value)
}

fn dispatch_shaped(text: &str) -> bool {
    let Some(at) = text.find(" returns ") else {
        return false;
    };
    let name = text[..at].trim().trim_matches('`').trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return false;
    }
    let clauses: Vec<&str> = text[at + " returns ".len()..].split("; ").collect();
    clauses.len() >= 2
        && clauses
            .last()
            .is_some_and(|last| last.trim().starts_with("otherwise "))
        && clauses[..clauses.len() - 1]
            .iter()
            .all(|clause| clause.contains(" when "))
        // A predicate chain (`returns A when x > 0`) is an if-value, not a
        // dispatch; only a pattern arm (`when S is K`) is a dispatch shape.
        && clauses[..clauses.len() - 1]
            .iter()
            .any(|clause| clause.contains(" is "))
}

/// A dispatch arm's key or value token: a ground literal, an enum pattern
/// (`Verdict::Count { count, .. }`), or a call expression (`Some(*count)`).
/// The writer emits it verbatim; the read-back and the compiler check it.
/// A match-arm pattern: a literal, a capitalized variant (`Some(x)`,
/// `Verdict::Count { count, .. }`), a wildcard, or a bare binding. A
/// lowercase call (`other(x)`) is an expression, not a pattern.
fn pattern_token(text: &str) -> bool {
    if literal_kind(text).is_some() {
        return true;
    }
    if !arm_token(text) {
        return false;
    }
    let text = text.trim();
    let head = text.split(['{', '(', ' ', ':']).next().unwrap_or(text);
    let Some(first) = head.chars().next() else {
        return false;
    };
    if text.contains('(') || text.contains('{') {
        first.is_ascii_uppercase()
    } else {
        first.is_ascii_uppercase()
            || first == '_'
            || text.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_')
    }
}

fn arm_token(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text.len() <= 200
        && text.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '_' | ':'
                        | '{'
                        | '}'
                        | ','
                        | '.'
                        | '('
                        | ')'
                        | '['
                        | ']'
                        | '|'
                        | '&'
                        | '*'
                        | '\''
                        | '"'
                        | ' '
                        | '!'
                        | '-'
                        | '+'
                )
        })
}

/// The primitive kind of a ground literal.
pub fn literal_kind(text: &str) -> Option<&'static str> {
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        Some("str")
    } else if text.parse::<i64>().is_ok() {
        Some("int")
    } else if matches!(text, "true" | "false") {
        Some("bool")
    } else if text.len() >= 3 && text.starts_with('\'') && text.ends_with('\'') {
        Some("char")
    } else {
        None
    }
}

/// The primitive kind of a declared parameter or return type.
pub fn type_kind(ty: &str) -> Option<&'static str> {
    match ty.trim() {
        "&str" | "&'static str" => Some("str"),
        "bool" => Some("bool"),
        "char" => Some("char"),
        "i8" | "i16" | "i32" | "i64" | "isize" | "u8" | "u16" | "u32" | "u64" | "usize" => {
            Some("int")
        }
        _ => None,
    }
}

/// `returns <left> <op> <right>` with an arithmetic operator. The operands are
/// parameter slots, so the prose names them and the signature may rename them.
fn binary_return(text: &str) -> Option<(String, String, String)> {
    let cue = "returns ";
    let at = if text.trim_start().starts_with(cue) {
        text.len() - text.trim_start().len()
    } else {
        text.find(&format!(" {cue}"))? + 1
    };
    let rest = text.get(at + cue.len()..)?.trim();
    // A clause cue means this is not one return: a chain, a binding, or a
    // loop's tail owns the sentence.
    if rest.contains(" when ")
        || rest.contains(" otherwise ")
        || text.contains("for each ")
        || text.contains(" binds ")
    {
        return None;
    }
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    // One operator, no more: `a + b + c` is a longer expression, and reading
    // only its first two terms would drop the rest. Words after the right
    // operand are a destination (`… + b to src/lib.rs`), not a third term.
    let operators = tokens
        .iter()
        .filter(|token| {
            matches!(
                **token,
                "+" | "-" | "*" | "/" | "plus" | "minus" | "times" | "divided"
            )
        })
        .count();
    if operators != 1 {
        return None;
    }
    let (left, op, right, tail) = match tokens.as_slice() {
        [left, "divided", "by", right, tail @ ..] => (*left, "/", *right, tail),
        [left, op, right, tail @ ..] => {
            let op = match *op {
                "+" | "plus" => "+",
                "-" | "minus" => "-",
                "*" | "times" => "*",
                "/" => "/",
                _ => return None,
            };
            (*left, op, *right, tail)
        }
        _ => return None,
    };
    // Words after the right operand are a destination only when they name a
    // path (`to src/lib.rs`). Any other trailing words are a clause this law
    // did not read: dropping them once wrote half of a two-value request and
    // reported success, so the sentence refuses by name instead.
    if !tail.is_empty() {
        let destination = match tail {
            ["to" | "in", path] => {
                let path = path.trim_end_matches(['.', ',']);
                !path.contains('(')
                    && (path.contains('.') || path.contains('/') || path.contains('\\'))
            }
            _ => false,
        };
        if !destination {
            return None;
        }
    }
    let slot = |text: &str| {
        let text = text.trim_matches(['`', '"', '\'', ',', '.']);
        let identifier = !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit());
        let literal = !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit());
        (identifier || literal).then(|| text.to_string())
    };
    let left = slot(left)?;
    let right = slot(right)?;
    // Two slots, not one repeated: `x + x` is a doubling, not a binary law.
    // At least one slot is a parameter; `2 * 3` is a constant.
    let parameter = |text: &str| {
        text.chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
    };
    (left != right && (parameter(&left) || parameter(&right)))
        .then(|| (left, op.to_string(), right))
}

/// The one reduction clause: `<name> returns the <sum|product|largest|
/// smallest|count|number> of <collection>`. A clause of a sequence passes an
/// empty name; the whole-sentence law passes its own. One grammar, so the
/// tail clause and the mechanism clause cannot drift.
/// `folds `C` from `I` with `A` and `B` giving `V``: a fold whose operator and
/// identity are the source's own. Each part is its own span; a part that is not
/// fenced is prose the law did not state.
fn fold_clause(text: &str) -> Option<(String, String, String, String, String)> {
    let rest = strip_owner(text).trim_end_matches('.').trim();
    let rest = rest.strip_prefix("folds ")?;
    let (collection, rest) = rest.split_once(" from ")?;
    let (identity, rest) = rest.split_once(" with ")?;
    let (binder_a, rest) = rest.split_once(" and ")?;
    let (binder_b, value) = rest.split_once(" giving ")?;
    let parts = [collection, identity, binder_a, binder_b, value];
    if parts.iter().any(|part| !part.trim().starts_with('`')) {
        return None;
    }
    let [collection, identity, binder_a, binder_b, value] =
        parts.map(|part| unfence_span(part.trim()));
    if value.is_empty()
        || !crate::code_source::is_expression(&value)
        || !crate::code_source::is_expression(&collection)
        || !crate::code_source::is_expression(&identity)
    {
        return None;
    }
    let name = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
    };
    if !name(&binder_a) || !name(&binder_b) {
        return None;
    }
    Some((collection, identity, binder_a, binder_b, value))
}

/// A reduction clause: the owner name, the operation, the collection, and the
/// binder pair the sentence states (`with binders `A` and `B``).
pub(crate) type ReductionClause = (String, String, String, Option<(String, String)>);

pub(crate) fn reduction(text: &str) -> Option<ReductionClause> {
    let lower = text.to_lowercase();
    let cue = "returns the ";
    let at = lower.find(cue)?;
    if !text.is_char_boundary(at) {
        return None;
    }
    let clean = |text: &str| {
        text.trim()
            .trim_end_matches('.')
            .trim()
            .trim_matches(['`', '"', '\''])
            .trim()
            .to_string()
    };
    let name = clean(&text[..at]);
    // The text before the cue is an owner name, not an unread clause. A
    // multi-word prefix means the sentence carries clauses this law did not
    // parse (`keeps the digits … and returns the count of them`), and reading
    // only its tail once wrote a body that dropped the filter and the map.
    if name.split_whitespace().count() > 1 {
        return None;
    }
    let rest = &text[at + cue.len()..];
    let rest_lower = &lower[at + cue.len()..];
    let of_at = rest_lower.find(" of ")?;
    if !rest.is_char_boundary(of_at) {
        return None;
    }
    let op = match rest[..of_at].trim() {
        "product" => "product",
        "sum" => "sum",
        "largest" => "max",
        "smallest" => "min",
        "count" | "number" => "count",
        _ => return None,
    };
    // The binder clause is split from the raw span, before `clean` trims the
    // fence that delimits the collection.
    let (collection, binders) = reduction_binders(&rest[of_at + " of ".len()..]);
    let iter = clean(&collection);
    // A request ends with the target file.
    let iter = iter
        .split(" to ")
        .next()
        .unwrap_or(&iter)
        .trim()
        .to_string();
    Some((name, op.to_string(), iter, binders))
}

/// A reduction's binder clause: `with binders `sum` and `x``. The names are
/// two fenced identifiers; a tail that is not that shape leaves the collection
/// whole (so a value that merely contains the words is not misread).
fn reduction_binders(text: &str) -> (String, Option<(String, String)>) {
    let Some((collection, tail)) = crate::prose::rsplit_outside_fences(text, " with binders ")
    else {
        return (text.to_string(), None);
    };
    let (accumulator, rest) = match tail.split_once("` and `") {
        Some((accumulator, rest)) => (accumulator, rest),
        None => return (text.to_string(), None),
    };
    let accumulator = accumulator.trim().trim_start_matches('`').trim();
    let element = rest
        .trim()
        .trim_end_matches(['.', ',', ';'])
        .trim_matches('`')
        .trim();
    if !crate::spec::plain_ident(accumulator) || !crate::spec::plain_ident(element) {
        return (text.to_string(), None);
    }
    (
        collection.trim().to_string(),
        Some((accumulator.to_string(), element.to_string())),
    )
}

/// The accumulating-loop form: `binds sum to 0; for each x in xs, adds x to
/// sum; returns sum`. Only the plain sum is admitted.
/// A tail that is a closed term over the accumulator alone, or a constant.
fn tail_term(tail: &str, acc: &str, allowed: &[String]) -> bool {
    // A post-transform over the accumulator: any expression that names it
    // exactly once (`markHTMLString(output)`, `sum * 2`). The sentence quoted
    // it, so the writer emits it verbatim; a call is not a closed term, but it
    // is still the source's own expression.
    let mentions = |text: &str, name: &str| {
        text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .filter(|word| *word == name)
            .count()
    };
    if crate::code_source::is_expression(tail) && mentions(tail, acc) == 1 {
        return true;
    }
    let Some(term) = crate::term::SpannedTerm::parse(tail) else {
        return false;
    };
    match term.slot() {
        Some(slot) => slot == acc,
        // Several names: the accumulator and the bindings stated before it.
        // A call is not a closed term over the accumulator.
        None => {
            !tail.contains('(')
                && term.atoms().iter().all(|atom| match atom.slot() {
                    Some(name) => name == acc || allowed.iter().any(|bound| bound == name),
                    None => true,
                })
        }
    }
}

/// `0..xs.length` with `xs[i]` is the collection `xs`; `0..=n` is not a whole
/// collection and refuses.
fn index_range(iter: &str, var: &str, value: &str) -> Option<String> {
    // A reversed index range is the same whole collection: a sum or product
    // does not depend on the order it adds in.
    let iter = iter
        .trim()
        .strip_suffix(".rev()")
        .and_then(|inner| inner.strip_prefix('('))
        .and_then(|inner| inner.strip_suffix(')'))
        .unwrap_or(iter);
    let (start, rest) = iter.split_once("..")?;
    if start.trim() != "0" || rest.trim_start().starts_with('=') {
        return None;
    }
    let rest = rest.trim();
    let collection = rest
        .strip_suffix(".length")
        .or_else(|| rest.strip_suffix(".len()"))
        .or_else(|| rest.strip_suffix(".len"))
        .map(str::trim)?;
    (value.trim() == format!("{collection}[{var}]")).then(|| collection.to_string())
}

type Fold = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    bool,
    String,
    Option<String>,
);

/// Split a fold sentence after unrelated leading bindings:
/// `binds factor to 2; binds total to 0; for each …` -> the `factor` bind and
/// the fold text. `None` when there is no prefix, so the plain fold is read by
/// `fold_spec` unchanged. The seed is the binding whose name the loop
/// accumulates into and must be stated first; a prefix bind that precedes it
/// would reorder the declarations, so that shape declines.
/// The fold's shape, whatever its numbers: a seed binding, a flat
/// accumulating loop, and a return. A declined fold of this shape refuses; it
/// is never reinterpreted as a loop.
fn fold_shaped(text: &str) -> bool {
    let body = text.trim().trim_end_matches('.');
    let Some((head, rest)) = body.split_once("; for each ") else {
        return false;
    };
    if !head.contains(" binds ") {
        return false;
    }
    let Some((loop_clause, tail)) = rest.split_once("; ") else {
        return false;
    };
    let accumulates = ["adds ", "multiplies ", "subtracts ", "divides "]
        .iter()
        .any(|cue| loop_clause.contains(&format!(", {cue}")));
    accumulates && tail.trim_start().starts_with("returns ")
}

fn split_fold_prefix(text: &str) -> Option<(Vec<(String, String)>, String)> {
    let body = text.trim().trim_end_matches('.');
    let parts: Vec<&str> = body.split("; ").collect();
    let loop_at = parts
        .iter()
        .position(|part| part.trim_start().starts_with("for each "))?;
    if loop_at == 0 {
        return None;
    }
    let tail = parts.last()?.trim();
    let loop_clause = parts[loop_at];
    let target = loop_target(loop_clause)?;
    let first = parts[0];
    let owner_at = first.to_lowercase().find(" binds ");
    let owner = owner_at.map(|at| first[..at].trim().to_string());
    let mut binds: Vec<(String, String)> = Vec::new();
    for (at, part) in parts[..loop_at].iter().enumerate() {
        let rest = if at == 0 {
            match owner_at {
                Some(pos) => part[pos + " binds ".len()..].trim(),
                None => part.trim().strip_prefix("binds ")?,
            }
        } else {
            part.trim().strip_prefix("binds ")?
        };
        let (decl, value) = rest.split_once(" to ")?;
        // The sentence fences the declaration and the value; the bind effect
        // carries the bare text (a quoted value keeps its quotes).
        binds.push((
            decl.trim().trim_matches('`').trim().to_string(),
            value.trim().trim_matches('`').trim().to_string(),
        ));
    }
    let seed = binds.iter().position(|(decl, _)| {
        let (_, name) = crate::code_source::declaration(decl);
        name.split(':').next().unwrap_or(&name).trim() == target
    })?;
    if seed != 0 || binds.len() < 2 {
        return None;
    }
    let (seed_decl, seed_value) = binds[seed].clone();
    let extras: Vec<(String, String)> = binds.into_iter().skip(1).collect();
    let head = match owner {
        Some(owner) => format!("{owner} binds {seed_decl} to {seed_value}"),
        None => format!("binds {seed_decl} to {seed_value}"),
    };
    Some((extras, format!("{head}; {loop_clause}; {tail}")))
}

/// The place a loop clause accumulates into: `adds v to T` / `multiplies T by
/// v`.
fn loop_target(clause: &str) -> Option<String> {
    if let Some((_, rest)) = clause.split_once(", adds ") {
        let (_, target) = rest.rsplit_once(" to ")?;
        return Some(target.trim().trim_matches('`').trim().to_string());
    }
    let (_, rest) = clause.split_once(", multiplies ")?;
    let (target, _) = rest.split_once(" by ")?;
    Some(target.trim().trim_matches('`').trim().to_string())
}

fn fold_spec(text: &str, allowed: &[String]) -> Option<Fold> {
    let clean = |text: &str| {
        text.trim()
            .trim_end_matches('.')
            .trim()
            .trim_matches(['`', '"', '\''])
            .trim()
            .to_string()
    };
    let parts: Vec<&str> = text.split("; ").collect();
    let split_guard = |before: &str| -> (String, Option<String>) {
        match before.find(", when ") {
            Some(at) => (
                clean(&before[..at]),
                Some(clean(&before[at + ", when ".len()..])),
            ),
            None => (clean(before), None),
        }
    };
    let parse_clause =
        |after_in: &str| -> Option<(String, String, String, &'static str, Option<String>)> {
            // A guard before the accumulation filters the elements: the clause
            // law states the loop (`when C, adds v to acc`), and the writer may
            // fold it.
            if let Some(comma) = after_in.find(", adds ") {
                let (iter, guard) = split_guard(&after_in[..comma]);
                let after = after_in.get(comma + ", adds ".len()..)?;
                let to = after.to_lowercase().find(" to ")?;
                let value = clean(&after[..to]);
                let op = if value == "1" { "count" } else { "sum" };
                return Some((iter, value, clean(&after[to + " to ".len()..]), op, guard));
            }
            let comma = after_in.find(", multiplies ")?;
            let (iter, guard) = split_guard(&after_in[..comma]);
            let after = after_in.get(comma + ", multiplies ".len()..)?;
            let by = after.to_lowercase().find(" by ")?;
            Some((
                iter,
                clean(&after[by + " by ".len()..]),
                clean(&after[..by])
                    .trim_start_matches("multiplies ")
                    .trim()
                    .to_string(),
                "product",
                guard,
            ))
        };

    if parts.len() != 3 {
        return None;
    }
    let first = parts[0];
    // A request has no leading name: `binds s to 0; …`.
    let (name, rest) = if let Some(rest) = first.strip_prefix("binds ") {
        (String::new(), rest)
    } else {
        let at = first.to_lowercase().find(" binds ")?;
        if !first.is_char_boundary(at) {
            return None;
        }
        (clean(&first[..at]), &first[at + " binds ".len()..])
    };
    let to = rest.to_lowercase().find(" to ")?;
    if !rest.is_char_boundary(to) {
        return None;
    }
    // A declaration label names the same slot, and the accumulator is written
    // by a mutation: the emitter spells it let, so the keyword is dropped.
    let acc_text = clean(&rest[..to]);
    let (_, acc_bare) = crate::code_source::declaration(&acc_text);
    let acc = acc_bare
        .split(':')
        .next()
        .unwrap_or(&acc_bare)
        .trim()
        .to_string();
    // The identity of the accumulator's operation, taken from the sentence
    // before quotes are stripped: a string concatenation starts at `""`.
    let raw_init = rest[to + " to ".len()..].trim();
    let string_identity = raw_init.contains('"') || raw_init.contains('\'');
    let init = clean(raw_init);
    let loop_part = parts[1];
    let loop_lower = loop_part.to_lowercase();
    let prefix = "for each ";
    if !loop_lower.starts_with(prefix) {
        return None;
    }
    let after = &loop_part[prefix.len()..];
    let in_at = after.to_lowercase().find(" in ")?;
    if !after.is_char_boundary(in_at) {
        return None;
    }
    let var = clean(&after[..in_at]);
    let after_in = &after[in_at + " in ".len()..];
    // Sum updates read `<value> to <target>`; a product reads
    // `<target> by <value>`; both are the same accumulator law.
    let (iter, value, target, op, guard) = parse_clause(after_in)?;
    let tail = clean(parts[2].strip_prefix("returns ")?);
    // An index fold (`for i in 0..xs.length { acc += xs[i] }`) is the same
    // reduction over `xs`: the whole range visits every element once.
    let (iter, indexed) = match index_range(&iter, &var, &value) {
        Some(collection) => (collection, true),
        None => (iter, false),
    };
    let identity = if op == "product" { "1" } else { "0" };
    // `"" + x` is the same law as `0 + x`: one identity per operation.
    let identity_ok = init == identity
        || crate::synth_body::exact_integer(&init, identity).is_some()
        || (op == "sum" && string_identity && init.is_empty());
    if target != acc || !identity_ok {
        return None;
    }
    // The element is the loop variable (one deref away, since iterating a
    // slice yields references) or a computed expression over it. The caller
    // chooses the effect pair: identity is a fold, a computed element is a
    // map before the reduce.
    // A fallible element ends in `?`: the map is fallible and the reduction
    // collects a `Result`. The `?` is not part of the expression.
    let (element, fallible) = match value.strip_suffix('?') {
        Some(element) => (element.trim().to_string(), true),
        None => (value, false),
    };
    // An index loop already names the element (`xs[i]`): it is the identity
    // fold over the collection, not a map. A fallible element is a map.
    let identity = !fallible
        && (indexed
            || element.trim_start_matches('*').trim() == var
            || (op == "count" && element.trim() == "1"));
    // A fallible fold returns `Ok(total)`: the writer's `Ok(…?)` is the
    // function's tail. An infallible fold returns the accumulator itself.
    let tail_ok = fallible && tail == format!("Ok({acc})");
    // A fallible element belongs to a function that returns a Result: the
    // tail must be `Ok(acc)`, or the sentence is not this law.
    if fallible && !tail_ok {
        return None;
    }
    if !identity {
        // A destructuring pattern binds its names: `for (const [, value] of
        // pairs)` is about `value`, so the element must name one of the
        // pattern's binders, not the whole pattern text.
        let binders: Vec<&str> = var
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .filter(|word| !word.is_empty())
            .collect();
        let names_var = element
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .any(|word| binders.contains(&word));
        // An element that indexes the loop variable is an index loop; only a
        // whole range (`0..`) is the collection, and that path is above.
        let indexes_var = element.contains(&format!("[{var}]"));
        if !names_var || indexes_var || !crate::code_source::is_expression(&element) {
            return None;
        }
    }
    let value = if indexed { var.clone() } else { element };
    // The tail is the accumulator itself, `Ok(acc)` for a fallible fold, or a
    // closed term over it (`sum * 2`): a loop that computes a value and then
    // transforms it.
    if !tail_ok && tail != acc && !tail_term(&tail, &acc, allowed) {
        return None;
    }
    // The emitted identity is code, not the fenced span: a string fold starts
    // from an empty literal.
    let identity_text = if string_identity {
        "\"\"".to_string()
    } else {
        raw_init.trim().to_string()
    };
    Some((
        name,
        acc,
        iter,
        var,
        value,
        op.to_string(),
        tail,
        fallible,
        identity_text,
        guard,
    ))
}

/// `` `name` binds `x` to `<expr>` and returns `<expr>` ``. The expressions are
/// kept verbatim: the spec carries a call, it does not invent one.
/// `returns ``X``.` with no clause cue: a single code-shaped value.
/// Drop a leading fenced span and the space after it. A value that itself
/// contains backticks is fenced wider (`` `` `x` `` ``), so the run's own width
/// is the fence: one backtick does not end a two-backtick span.
fn strip_leading_span(text: &str) -> &str {
    let ticks = text.chars().take_while(|ch| *ch == '`').count();
    if ticks == 0 {
        return text;
    }
    let fence = "`".repeat(ticks);
    let after = &text[ticks..];
    match after.find(&fence) {
        Some(at) => after[at + ticks..].trim_start(),
        None => text,
    }
}

fn quoted_return(text: &str) -> Option<String> {
    let text = text.trim();
    let rest = strip_leading_span(text);
    // A one-letter owner is written bare (`f returns …`): the name is the
    // first token before ` returns `, fenced or not.
    let rest = match rest.strip_prefix("returns ") {
        Some(tail) => tail,
        None => {
            // A one-letter owner is written bare (`f returns …`). The name is
            // one plain identifier; anything else before ` returns ` is a
            // value that merely mentions the word (`x.strip_prefix("returns ")`).
            let at = rest.find(" returns ")?;
            let head = rest[..at].trim();
            let named = !head.is_empty()
                && head
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '$');
            if !named {
                return None;
            }
            rest[at + " returns ".len()..].trim_start()
        }
    };
    // A sentence that quotes several values keeps its prose between them
    // (`the `a` and `b` joined by `c``): the spans are operands of the
    // sentence, not one expression. Refuse it before the fences come off.
    if crate::code_source::prose_between_spans(rest) {
        return None;
    }
    // The fence comes off with the code mask: prose with inline spans
    // (`how many digits `n` has`) loses its backticks and is not an
    // expression; a quoted template literal keeps its own.
    let value = unfence_code(rest.trim_end_matches(['.', ',', ';']).trim());
    // A flattened line continuation (`\` before whitespace) is not valid
    // code; quoting it would emit a body the compiler rejects.
    if value.contains("\\ ") || value.ends_with('\\') {
        return None;
    }
    // A product is one value wherever a value is accepted: `return a, b` is
    // the tuple the source wrote.
    if !crate::code_source::is_expression(&value) && !is_value_product(&value) {
        return None;
    }
    // A cue inside a string literal is data: a match whose arms say when is
    // still one value.
    let mask = crate::code_source::code_mask(&value);
    // A cue inside the value's own brackets is a name, not a clause: the
    // field `otherwise` in a struct pattern is code. Only a cue at depth zero
    // means the value is still prose.
    let depth_at = |at: usize| {
        value[..at].chars().fold(0i32, |depth, ch| match ch {
            '(' | '[' | '{' => depth + 1,
            ')' | ']' | '}' => depth - 1,
            _ => depth,
        })
    };
    let prose_cue = |needle: &str| {
        value
            .match_indices(needle)
            .any(|(at, _)| mask.get(at).copied().unwrap_or(false) && depth_at(at) == 0)
    };
    if prose_cue(" when ") || prose_cue(" otherwise ") || prose_cue(" for each ") {
        return None;
    }
    Some(value)
}

/// A binding sentence: the owner, each `(declaration, value)`, and the tail.
type Bindings = (String, Vec<(String, String)>, Option<String>);

fn bind_return(text: &str) -> Option<Bindings> {
    // An imperative request has no leading subject: `binds x to v and
    // returns w` is the same law with an unnamed owner.
    let owned;
    let text = if text.trim_start().starts_with("binds ") {
        owned = format!("`f` {}", text.trim_start());
        owned.as_str()
    } else {
        text
    };
    let lower = text.to_lowercase();
    let at = lower.find(" binds ")?;
    if !text.is_char_boundary(at) {
        return None;
    }
    let clean = |text: &str| {
        let text = text.trim().trim_end_matches('.').trim();
        // A quote is a delimiter only when it is unbalanced: `"&mut self"`
        // ends a code value and its quote pairs with the opening one, while a
        // prose quote wraps the value (`returns "yes"`).
        let text = if text.matches('"').count() % 2 == 1 {
            text.strip_suffix('"').unwrap_or(text)
        } else {
            text
        };
        let text = if text.matches('\'').count() % 2 == 1 {
            text.strip_suffix('\'').unwrap_or(text)
        } else {
            text
        };
        text.trim_matches(['`', ',', ';']).trim().to_string()
    };
    // The owner is a name, never a clause: `when c, then binds x to v` is a
    // guarded binding, and reading it here would drop the guard.
    let owner = &text[..at];
    let owner_lower = owner.to_lowercase();
    if [" when ", " then ", " otherwise ", " else "]
        .iter()
        .any(|cue| owner_lower.contains(cue))
    {
        return None;
    }
    let name = clean(owner);
    let rest = &text[at + " binds ".len()..];
    // Every binding before the tail, not just the first: a value never spans
    // another ` binds ` clause.
    // A unit body ends at its bindings: no tail, no return.
    let (defs, tail) = match rest.rsplit_once(" and returns ") {
        Some((defs, tail)) => (defs, Some(tail)),
        // A unit body is one clause; a longer sentence belongs to its own law.
        // The separator is the clause `; `, not one a value quotes: an array
        // type (`SmallVec::<[i32; 987]>`) and a string keep theirs.
        None if crate::prose::split_outside_fences(text, "; ").is_none()
            && !text.contains(" returns ") =>
        {
            (rest, None)
        }
        None => return None,
    };
    // A binding sentence is a run of bindings, not a clause sequence. A `;` at
    // the top level (`…; then …`) is the sequence law's: keeping it here would
    // fold the next clause into the last value. The test is before `clean`, so
    // a trailing fence cannot hide the separator.
    if crate::sequence::has_clause_separator(defs) {
        return None;
    }
    let mut steps = Vec::new();
    for part in defs.split(" binds ") {
        let (var, expr) = part.split_once(" to ")?;
        let var = clean(var);
        let expr = clean(expr);
        // A control value (`if c { a } else { b }`) has its own sentence; a
        // plain binding must not swallow it. The declaration must be a name
        // (optionally `mut`, optionally typed): a `then use …` clause is not.
        let (keyword, bare) = crate::code_source::declaration(&var);
        let var = if keyword.is_empty() {
            bare.clone()
        } else {
            format!("{keyword} {bare}")
        };
        let label = bare.split(':').next().unwrap_or(&bare).trim().to_string();
        let plausible = !label.is_empty()
            && label
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && label
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if !plausible || expr.is_empty() || expr.contains(" when ") || expr.contains(" otherwise ")
        {
            return None;
        }
        steps.push((var, expr));
    }
    Some((name, steps, tail.map(clean)))
}

/// The declared header of a function: `pub fn name(params) -> ret`.
pub fn declared_signature(slice: &str) -> Option<String> {
    let open = slice.find('{')?;
    let header = slice[..open]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !(header.starts_with("pub fn ") || header.starts_with("fn ")) || header.contains(';') {
        return None;
    }
    // The parameter list must be balanced. Generics, lifetimes, `impl Trait`,
    // a `where` clause, and pattern parameters are part of the declaration and
    // are restated verbatim; each emitter checks the types it needs.
    // The first `(` is consumed; the list closes when the depth returns to
    // zero. Lifetimes (`&'a`) are not char literals and must not open a quote.
    let params = header.split_once('(')?.1;
    let mut depth = 1i32;
    for ch in params.chars() {
        match ch {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(header);
                }
                if depth < 0 {
                    return None;
                }
            }
            _ => {}
        }
    }
    None
}

/// `update function <name> in <file> to <mechanism>`; the name keeps case.
pub(crate) fn update_parts(request: &str) -> Option<(String, String)> {
    let lowered = request.trim().to_lowercase();
    let rest = lowered.strip_prefix("update function ")?;
    let (head, clause) = rest.split_once(" to ")?;
    let name_end = head.find(" in ").unwrap_or(head.len());
    let name = request
        .trim()
        .get("update function ".len().."update function ".len() + name_end)?
        .trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    Some((name.to_string(), clause.to_string()))
}

/// A build request (`add a function named X that …`) or an update request
/// (`update function X in <file> to …`) to a name and a `Spec`.
pub fn request_spec(request: &str) -> Result<(String, Spec), String> {
    match project_request("request", request) {
        Ok(parts) => Ok(parts),
        Err(original) => match update_parts(request) {
            Some((name, clause)) => {
                let clause = normalize_mechanism(&clause);
                Ok((name, project_prose("request", &clause)?))
            }
            None => Err(original),
        },
    }
}

pub fn normalize_mechanism(text: &str) -> String {
    let text = text.trim();
    for (from, to) in [
        ("return ", "returns "),
        ("keep ", "keeps "),
        ("map each ", "maps each "),
    ] {
        if let Some(rest) = text.strip_prefix(from) {
            return format!("{to}{rest}");
        }
    }
    text.to_string()
}

/// Render a mechanism `Spec` back to one declarative sentence: the inverse of
/// `project_prose` for the declared effects. A relation without a prose cue
/// refuses rather than guessing.
/// A filter's condition as prose: a threshold relation or a predicate span.
fn filter_condition(filter: &Effect) -> Result<String, String> {
    // The binder is the sentence's, not a hard-coded `x`.
    let binder = if filter.declaration.is_empty() {
        "x"
    } else {
        filter.declaration.as_str()
    };
    Ok(match filter.relation.as_str() {
        "lt" => format!("{binder} < {}", filter.object),
        "gt" => format!("{binder} > {}", filter.object),
        "predicate" => filter.object.clone(),
        other => return Err(format!("no prose cue for filter `{other}`")),
    })
}

/// The copy cue a filter's prose states: `copied `, `cloned `, or nothing.
fn copy_cue(filter: &Effect) -> &'static str {
    match filter.form.as_str() {
        "copied" => "copied ",
        "cloned" => "cloned ",
        _ => "",
    }
}

pub fn render_prose(spec: &Spec) -> Result<String, String> {
    // A claim: the exact inverse of `project_claim`'s surface frame. One
    // predicate is one sentence; a multi-effect spec is not this arm.
    if let [predicate] = spec.effects.as_slice()
        && predicate.kind == "predicate"
    {
        return Ok(format!(
            "{} {} {}.",
            predicate.subject, predicate.relation, predicate.object
        ));
    }
    // A guarded claim: the condition, then the matrix clause's frame.
    if let [guard, predicate] = spec.effects.as_slice()
        && guard.kind == "guard"
        && predicate.kind == "predicate"
    {
        return Ok(format!(
            "{}, {} {} {}.",
            guard.subject, predicate.subject, predicate.relation, predicate.object
        ));
    }
    // A disjunction: `project_claim` normalises it to `Either A or B.`; the
    // render is the exact inverse, so the half-doc round-trip is closed.
    if let [disjunction] = spec.effects.as_slice()
        && disjunction.kind == "disjunction"
    {
        return Ok(format!(
            "Either {} or {}.",
            disjunction.subject, disjunction.object
        ));
    }
    let words = |text: &str| text.replace('_', " ");
    if let Some(transform) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "transform")
    {
        // The agent is not part of a transform (it maps one state to another),
        // so the prose names a declared generic agent.
        // A canonical multiword field is one compound; the parser's NP head is
        // the whole hyphenated word (`no_ops` -> `no-ops`, not `no ops`).
        return Ok(format!(
            "the mechanism turns {} into {}.",
            compound(&transform.subject),
            compound(&transform.object)
        ));
    }
    // A total literal dispatch, back to the observed prose.
    if let Some(default) = spec.effects.iter().find(|effect| effect.kind == "default") {
        let mut clauses = Vec::new();
        for case in spec.effects.iter().filter(|effect| effect.kind == "case") {
            clauses.push(format!(
                "returns `{}` when `{}` is `{}`",
                case.object, case.relation, case.subject
            ));
        }
        clauses.push(format!("otherwise `{}`", default.object));
        // An ownerless request has no name to print: `returns 0 when …`, not
        // an empty pair of backticks.
        let prefix = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "name" && !effect.subject.trim().is_empty())
            .map(|effect| format!("`{}` ", effect.subject))
            .unwrap_or_default();
        return Ok(format!("{prefix}{}.", clauses.join("; ")));
    }
    // A quoted returned value: `returns `text.is_empty()``. The span is the
    // value; the synthesizer emits it verbatim, so the render is its inverse.
    if let Some(quote) = spec.effects.iter().find(|effect| effect.kind == "quote") {
        return Ok(format!("returns `{}`.", quote.object));
    }
    // A binary arithmetic return: `returns a + b`.
    if let Some(compute) = spec.effects.iter().find(|effect| effect.kind == "compute") {
        return Ok(format!(
            "returns {} {} {}.",
            compute.subject, compute.relation, compute.object
        ));
    }
    // A render: a map and a join over one set, or a join alone; the inverse of
    // `render_join` and `join_clause`.
    // A literal list joined: the inverse of `list_join_clause`.
    if let Some(join) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "list_join")
    {
        let values: Vec<String> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "list_item")
            .map(|effect| format!("`{}`", effect.object))
            .collect();
        let list = match values.split_last() {
            None => String::new(),
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        };
        return Ok(format!("returns the {list} joined by {}.", join.object));
    }
    if let Some(join) = spec.effects.iter().find(|effect| effect.kind == "join") {
        if let (Some(filter), Some(map)) = (
            spec.effects.iter().find(|effect| effect.kind == "filter"),
            spec.effects.iter().find(|effect| effect.kind == "map"),
        ) {
            return Ok(format!(
                "keeps each {} in {} when {} and maps each {} to {}, then joins the results with {}.",
                filter.declaration,
                filter.subject,
                filter.object,
                map.relation,
                map.object,
                join.object
            ));
        }
        if let Some(map) = spec.effects.iter().find(|effect| effect.kind == "map") {
            return Ok(format!(
                "maps each {} in {} to {}, then joins the results with {}.",
                map.relation, map.subject, map.object, join.object
            ));
        }
        if let Some(filter) = spec.effects.iter().find(|effect| effect.kind == "filter") {
            return Ok(format!(
                "keeps each {} in {} when {}, then joins the results with {}.",
                filter.declaration, filter.subject, filter.object, join.object
            ));
        }
        return Ok(format!(
            "returns the {} joined by {}.",
            join.subject, join.object
        ));
    }
    // A filter, a map, and a reduction: the reader's own sentence, so the
    // claim and the explanation are the same text. The guard scopes the set.
    if let (Some(filter), Some(map), Some(reduce)) = (
        spec.effects.iter().find(|effect| effect.kind == "filter"),
        spec.effects.iter().find(|effect| effect.kind == "map"),
        spec.effects.iter().find(|effect| effect.kind == "reduce"),
    ) {
        let condition = filter_condition(filter)?;
        let name = match reduce.relation.as_str() {
            "sum" => "sum",
            "product" => "product",
            "max" => "largest",
            "min" => "smallest",
            "count" => "count",
            other => return Err(format!("no prose cue for reduction `{other}`")),
        };
        let binder = if filter.declaration.is_empty() {
            map.relation.clone()
        } else {
            filter.declaration.clone()
        };
        let copy = copy_cue(filter);
        return Ok(format!(
            "keeps each {copy}{} in {} when {} and maps each {} to {} and returns the {} of them.",
            binder, filter.subject, condition, binder, map.object, name
        ));
    }
    // A map then a reduction: `maps each x in xs to x * 2 and returns the sum
    // of them`.
    if let (Some(map), Some(reduce)) = (
        spec.effects.iter().find(|effect| effect.kind == "map"),
        spec.effects.iter().find(|effect| effect.kind == "reduce"),
    ) {
        let name = match reduce.relation.as_str() {
            "sum" => "sum",
            "product" => "product",
            "max" => "largest",
            "min" => "smallest",
            "count" => "count",
            other => return Err(format!("no prose cue for reduction `{other}`")),
        };
        return Ok(format!(
            "maps each {} in {} to {} and returns the {} of them.",
            map.relation, map.subject, map.object, name
        ));
    }
    // A map: `maps each x in xs to x * 2`.
    if let Some(map) = spec.effects.iter().find(|effect| effect.kind == "map") {
        return Ok(format!(
            "maps each {} in {} to {}.",
            map.relation, map.subject, map.object
        ));
    }
    // A filter then a reduction: `keeps the xs when x > 0 and returns the sum
    // of them`.
    if let (Some(filter), Some(reduce)) = (
        spec.effects.iter().find(|effect| effect.kind == "filter"),
        spec.effects.iter().find(|effect| effect.kind == "reduce"),
    ) {
        let condition = filter_condition(filter)?;
        let name = match reduce.relation.as_str() {
            "sum" => "sum",
            "product" => "product",
            "max" => "largest",
            "min" => "smallest",
            "count" => "count",
            other => return Err(format!("no prose cue for reduction `{other}`")),
        };
        if filter.declaration.is_empty() {
            return Ok(format!(
                "keeps the {} when {} and returns the {} of them.",
                filter.subject, condition, name
            ));
        }
        let copy = copy_cue(filter);
        return Ok(format!(
            "keeps each {copy}{} in {} when {} and returns the {} of them.",
            filter.declaration, filter.subject, condition, name
        ));
    }
    // The index of the first element: the inverse of the index law.
    if let Some(first) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "first_index")
    {
        return Ok(format!(
            "returns the index of the first `{}` in `{}` when `{}`, or `{}` when there is none.",
            first.form, first.subject, first.relation, first.object
        ));
    }
    // The first element satisfying a condition: the inverse of the first law.
    if let Some(first) = spec.effects.iter().find(|effect| effect.kind == "first") {
        return Ok(format!(
            "returns the first `{}` in `{}` when `{}`, or `{}` when there is none.",
            first.form, first.subject, first.relation, first.object
        ));
    }
    // A lone reduction: `returns the largest of xs` / `returns the sum of
    // values`. The render is the inverse of the reduce law.
    if let Some(reduce) = spec.effects.iter().find(|effect| effect.kind == "reduce") {
        let name = match reduce.relation.as_str() {
            "sum" => "sum",
            "product" => "product",
            "max" => "largest",
            "min" => "smallest",
            "count" => "count",
            "average" => "average",
            other => return Err(format!("no prose cue for reduction `{other}`")),
        };
        // The subject is code, not a prose identifier: `split_whitespace` is
        // one method name, and underscores are not word separators.
        return Ok(format!("returns the {name} of `{}`.", reduce.subject));
    }
    // A filter: `keeps each x in xs when x > 0`.
    if let Some(filter) = spec.effects.iter().find(|effect| effect.kind == "filter") {
        let condition = filter_condition(filter)?;
        if filter.declaration.is_empty() {
            return Ok(format!("keeps the {} when {}.", filter.subject, condition));
        }
        let copy = copy_cue(filter);
        return Ok(format!(
            "keeps each {copy}{} in {} when {}.",
            filter.declaration, filter.subject, condition
        ));
    }
    // A reduction: `returns the product of xs`.
    if let Some(reduce) = spec.effects.iter().find(|effect| effect.kind == "reduce") {
        let op = match reduce.relation.as_str() {
            "sum" => "sum",
            "product" => "product",
            "max" => "largest",
            "min" => "smallest",
            "count" => "count",
            other => return Err(format!("no prose cue for reduction `{other}`")),
        };
        return Ok(format!("returns the {op} of {}.", reduce.subject));
    }
    // A value return: `returns `A` when `x < 0`; otherwise `B`.`
    if let Some(then_effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "return" && effect.object == "then")
    {
        let otherwise = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return" && effect.object == "otherwise")
            .ok_or("a return needs an otherwise")?;
        if let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard") {
            if guard.relation == "str_cond" {
                return Ok(format!(
                    "returns `{}` when `{}`; otherwise `{}`.",
                    then_effect.relation, guard.object, otherwise.relation
                ));
            }
            let operator = guard_operator(guard)
                .ok_or_else(|| format!("no operator for guard `{}`", guard.relation))?;
            return Ok(format!(
                "returns `{}` when `{} {} {}`; otherwise `{}`.",
                then_effect.relation, guard.subject, operator, guard.object, otherwise.relation
            ));
        }
        return Ok(format!("returns `{}`.", then_effect.relation));
    }
    // A value chain: `returns `V` when `C`; …; otherwise `D`.`. The arms are
    // the reader's own form (`if_value`/`if_default`), and the chain law's
    // (`arm`/`otherwise`) — one sentence, two producers.
    let arm_kind = |kind: &str| matches!(kind, "if_value" | "if_value_block" | "arm");
    if spec.effects.iter().any(|effect| arm_kind(effect.kind)) {
        let mut clauses = Vec::new();
        for arm in spec.effects.iter().filter(|effect| arm_kind(effect.kind)) {
            clauses.push(format!("returns `{}` when `{}`", arm.object, arm.subject));
        }
        if let Some(default) = spec
            .effects
            .iter()
            .find(|effect| matches!(effect.kind, "if_default" | "if_default_block" | "otherwise"))
        {
            clauses.push(format!("otherwise `{}`", default.object));
        }
        return Ok(format!("{}.", clauses.join("; ")));
    }
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "fallback_default")
    {
        let values = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "fallback_item")
            .map(|effect| format!("returns `{}` when present", effect.object))
            .collect::<Vec<_>>()
            .join("; otherwise ");
        let default = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "fallback_default")
            .map(|effect| effect.object.as_str())
            .unwrap_or("");
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let clause = format!("{values}; otherwise `{default}`.");
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    // A collection quantifier: the first present value of the predicate's two
    // outcomes, over the whole collection.
    if let Some(quantified) = spec
        .effects
        .iter()
        .find(|effect| matches!(effect.kind, "any" | "all"))
    {
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let verb = if quantified.kind == "any" {
            "any"
        } else {
            "all"
        };
        let clause = format!(
            "returns whether {verb} `{}` in `{}` satisfies `{}`.",
            quantified.subject, quantified.relation, quantified.object
        );
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "write_backwards")
    {
        let owner = spec
            .claim
            .split_once(" writes ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let clause = format!(
            "writes the decimal digits of `{}` backwards into `{}`.",
            effect.subject, effect.relation
        );
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "utf8_slice")
    {
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let clause = format!(
            "returns the string formed by the bytes of `{}`, or the UTF-8 error.",
            effect.subject
        );
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "empty_default")
    {
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let clause = format!("returns an empty `{}`.", effect.subject);
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "json_pairs")
    {
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let clause = format!(
            "returns the key-value pairs of the parsed `{}`, or an empty array when the JSON is invalid.",
            effect.subject
        );
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "guarded_join")
    {
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let terms = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "guarded_value")
            .map(|effect| {
                format!(
                    "`{}` when it is not `{}` and present",
                    effect.object, effect.relation
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let separator = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "guarded_join")
            .map(|effect| effect.object.as_str())
            .unwrap_or("\",\"");
        let clause = format!("returns {terms}, joined with `{separator}`.");
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "path_tail")
    {
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let clause = format!(
            "returns the trimmed `{}`, keeping the two-segment form and otherwise the last path segment.",
            effect.subject
        );
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "last_segment")
    {
        let owner = spec
            .claim
            .split_once(" returns ")
            .map(|(head, _)| head.trim())
            .filter(|head| owner_only(head));
        let clause = format!("returns the last path segment of `{}`.", effect.subject);
        return Ok(match owner {
            Some(owner) => format!("{owner} {clause}"),
            None => clause,
        });
    }
    // A delimiter scan is its request sentence; the adapters own the spelling.
    if spec.effects.iter().any(|effect| effect.kind == "scan") {
        return Ok(format!(
            "{}.",
            spec.claim.trim_end_matches(['.', ';']).trim()
        ));
    }
    // A binding sequence and its tail: the same sentence the reader emits.
    if spec.effects.iter().any(|effect| effect.kind == "bind")
        && spec.effects.iter().any(|effect| effect.kind == "return")
    {
        let binds = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "bind")
            .map(|effect| format!("binds `{}` to `{}`", effect.subject, effect.relation))
            .collect::<Vec<_>>()
            .join("; ");
        let tail = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return")
            .map(|effect| format!("returns `{}`", effect.object))
            .unwrap_or_default();
        return Ok(format!("{binds}; {tail}."));
    }
    // A group-by is a partition; its sentence is the claim the clause
    // grammar read, with the terminal period.
    if spec.effects.iter().any(|effect| effect.kind == "group_by") {
        return Ok(format!("{}.", spec.claim.trim_end_matches('.')));
    }
    if spec.effects.iter().any(|effect| effect.kind == "dedup") {
        return Ok(format!("{}.", spec.claim.trim_end_matches('.')));
    }
    let action = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "action")
        .ok_or("no action to render")?;
    let target = words(&action.subject);
    let verb = action_verb(&action.relation, action.object == "true")?;
    let mut sentence =
        if let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard") {
            let subject = words(&guard.subject);
            let object = words(&guard.object);
            let article = if object.parse::<i64>().is_ok() {
                ""
            } else {
                "the "
            };
            let clause = match guard.relation.as_str() {
                "lt" => format!("{subject} is below {article}{object}"),
                "gt" => format!("{subject} is above {article}{object}"),
                "eq" => format!("{subject} is {object}"),
                "absent" => format!("{subject} {} absent", copula(&subject)),
                "present" => format!("{subject} {} present", copula(&subject)),
                other => return Err(format!("no prose cue for guard `{other}`")),
            };
            format!("the {target} {verb} when the {clause}.")
        } else {
            format!("the {target} {verb}.")
        };
    if let Some(period) = spec.effects.iter().find(|effect| effect.kind == "period") {
        let seconds = period.object.trim_end_matches('s');
        sentence = format!(
            "{} every {seconds} seconds.",
            sentence.trim_end_matches('.')
        );
    }
    Ok(sentence)
}

fn compound(text: &str) -> String {
    text.replace('_', "-")
}

fn action_verb(relation: &str, positive: bool) -> Result<String, String> {
    if let Some((verb, object)) = relation.split_once(' ') {
        let cue = match verb {
            "evict" => "evicts",
            "report" => "reports",
            other => return Err(format!("no prose cue for action `{other}`")),
        };
        return Ok(format!("{cue} the {object}"));
    }
    let cue = match (relation, positive) {
        ("skip", true) => "skip",
        ("open", true) => "opens",
        ("open", false) => "closes",
        ("run", true) => "starts",
        ("run", false) => "stops",
        ("on", true) => "is on",
        ("on", false) => "is off",
        (other, _) => return Err(format!("no prose cue for action `{other}`")),
    };
    Ok(cue.to_string())
}

fn copula(subject: &str) -> &'static str {
    if subject.ends_with('s') && !subject.ends_with("ss") {
        "are"
    } else {
        "is"
    }
}

/// Compare a contract projection with a body projection.
pub fn compare(contract: &Spec, body: &Spec) -> Verdict {
    if contract.effects.is_empty() || body.effects.is_empty() {
        return Verdict::Refuses("an empty mechanism".to_string());
    }
    let key = |effect: &Effect| {
        (
            effect.kind,
            effect.subject.clone(),
            effect.relation.clone(),
            effect.object.clone(),
        )
    };
    let left: Vec<_> = contract.effects.iter().map(key).collect();
    let right: Vec<_> = body.effects.iter().map(key).collect();
    if left == right {
        return Verdict::Satisfies;
    }
    // A shared (kind, subject) with a different field is a violation, not a
    // refusal: the two statements are about the same mechanism.
    for a in &contract.effects {
        for b in &body.effects {
            if a.kind == b.kind && a.subject == b.subject {
                if a.relation != b.relation {
                    return Verdict::Violates(format!(
                        "{} {}: {} vs {}",
                        a.kind, a.subject, a.relation, b.relation
                    ));
                }
                if a.object != b.object {
                    return Verdict::Violates(match a.kind {
                        "arm" => format!(
                            "the contract arm `{}` returns `{}`; the body returns `{}`",
                            a.subject, a.object, b.object
                        ),
                        other => format!("{other} {}: {} vs {}", a.subject, a.object, b.object),
                    });
                }
            }
        }
    }
    Verdict::Refuses("the mechanisms do not share a subject".to_string())
}

/// A cue opens a clause only when it is not a code fragment, not a particle
/// predicate (`starts with`), not a noun in a compound (`the bug reports
/// start`), and not an unbound pronoun subject (unless a temporal clause
/// supplies the antecedent).
fn cue_is_finite(text: &str, at: usize, cue: &str) -> bool {
    let trimmed = text.trim_start();
    if ["//", "func ", "type ", "var ", "package ", "const "]
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
    {
        return false;
    }
    let before = &text[..at];
    let after = &text[at + cue.len()..];
    let next = after.split_whitespace().next().unwrap_or("");
    if matches!(
        next,
        // `starts with`/`refers to` change the predicate; `opens on low
        // pressure` is a condition, so `on`/`in`/`at` stay allowed.
        "with"
            | "to"
            | "from"
            | "start"
            | "starts"
            | "stop"
            | "stops"
            | "open"
            | "opens"
            | "close"
            | "closes"
            | "run"
            | "runs"
    ) {
        return false;
    }
    let words: Vec<&str> = before.split_whitespace().collect();
    let previous = words.last().copied().unwrap_or("");
    // A cue inside a prepositional phrase (`the list of bug reports`) is a
    // noun, not the clause verb.
    if words.len() >= 2
        && matches!(
            words[words.len() - 2],
            "of" | "in" | "on" | "for" | "with" | "from" | "by" | "at" | "to"
        )
        && !matches!(previous, "the" | "a" | "an")
    {
        return false;
    }
    // Across a coordination (`the value, and reports …`, `and finally
    // closes`) the subject is the previous clause's, which this frame does
    // not bind.
    if matches!(previous, "and" | "or" | "but")
        || (words.len() >= 2 && matches!(words[words.len() - 2], "and" | "or" | "but"))
    {
        return false;
    }
    // A copula with a PP complement (`the emphasis is on the concrete
    // types`) is not the state predicate `is on`.
    if matches!(cue, "is on" | "is off") && matches!(next, "the" | "a" | "an") {
        return false;
    }
    // An adverb or preposition immediately before the cue (`shown below,
    // reports`) means the subject is not adjacent.
    if previous.ends_with("ly")
        || matches!(
            previous,
            "below"
                | "above"
                | "finally"
                | "then"
                | "also"
                | "still"
                | "already"
                | "often"
                | "usually"
                | "slowly"
                | "quickly"
                | "again"
                | "now"
                | "here"
                | "there"
                | "later"
                | "just"
                | "only"
                | "never"
                | "always"
        )
    {
        return false;
    }
    // A subordinate or relative marker before the cue makes it context, not
    // the sentence's mechanism, unless a temporal pronoun can bind.
    if words.iter().rev().take(5).any(|word| {
        matches!(
            *word,
            "before" | "after" | "until" | "when" | "while" | "which" | "that" | "since"
        )
    }) && temporal_pronoun(before).is_none()
    {
        return false;
    }
    !is_pronoun(previous) || temporal_pronoun(before).is_some()
}

fn is_pronoun(word: &str) -> bool {
    matches!(
        word,
        "it" | "they"
            | "he"
            | "she"
            | "this"
            | "that"
            | "we"
            | "i"
            | "you"
            | "them"
            | "him"
            | "her"
    )
}

/// `... a repair before it` -> `repair`: the pronoun is the temporal clause's
/// subject and binds to the main-clause head. A comma breaks the binding (a
/// new main clause, not a subordinate clause).
fn temporal_pronoun(before: &str) -> Option<String> {
    let words: Vec<&str> = before.split_whitespace().collect();
    if words.len() < 3 || !is_pronoun(words[words.len() - 1]) {
        return None;
    }
    if !matches!(
        words[words.len() - 2],
        "before" | "after" | "until" | "while" | "when"
    ) || before.contains(',')
    {
        return None;
    }
    noun_before(&words[..words.len() - 2].join(" "))
}

/// `X is <past participle>` -> (patient, state). The agent is suppressed.
fn passive_transform(text: &str) -> Option<(String, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut cursor = 0usize;
    for (index, word) in words.iter().enumerate() {
        if !matches!(*word, "is" | "are" | "was" | "were") {
            continue;
        }
        // The word's own offset decides; a cue inside a fence is data.
        let Some(offset) = text[cursor..].find(word).map(|at| cursor + at) else {
            continue;
        };
        cursor = offset + word.len();
        if inside_fence(text, offset) {
            continue;
        }
        let Some(state) = words.get(index + 1) else {
            continue;
        };
        if matches!(
            *state,
            "a" | "an" | "the" | "not" | "of" | "in" | "on" | "at" | "by"
        ) {
            continue;
        }
        if !state.ends_with("ed") || state.len() < 5 {
            continue;
        }
        let subject = words[..index]
            .iter()
            .rev()
            .find(|word| {
                word.chars().all(|ch| ch.is_alphanumeric()) && !matches!(**word, "a" | "an" | "the")
            })
            .map(|word| word.to_string())?;
        return Some((subject, state.to_string()));
    }
    None
}

/// `X is/are/has Y` -> a descriptive predicate (a claim, not a mechanism).
fn predicate_frame(text: &str) -> Option<(String, String, String)> {
    claim_frame_with(text, &|word| matches!(word, "is" | "are" | "has" | "have"))
}

/// A determiner is not a subject: `A quiet plan` has no finite verb, only a
/// determiner, an adjective, and a noun.
fn determiner(word: &str) -> bool {
    matches!(
        word.trim_matches(|ch: char| !ch.is_alphanumeric())
            .to_ascii_lowercase()
            .as_str(),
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
            | "some"
            | "many"
            | "most"
            | "every"
            | "each"
            | "no"
            | "few"
            | "several"
            | "any"
            | "all"
            | "another"
    )
}

/// A finite verb needs a real subject. An auxiliary is finite; a third-person
/// or past form is finite; a base form is finite only after a plural/pronoun
/// subject. A lone determiner subject (`A quiet plan`) makes no clause.
fn finite(verb: &str, subject: &[&str]) -> bool {
    if auxiliary(verb) {
        return true;
    }
    let last = subject
        .last()
        .map(|word| {
            word.trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_ascii_lowercase()
        })
        .unwrap_or_default();
    if last.is_empty() || determiner(&last) {
        return false;
    }
    let verb = verb.to_ascii_lowercase();
    if verb.ends_with('s') || verb.ends_with("ed") {
        return true;
    }
    matches!(last.as_str(), "they" | "we" | "you" | "i") || last.ends_with('s')
}

/// A noun phrase is a determiner-led sentence with no finite verb. It is a
/// named `Skip`, never a predicate claim: `A quiet plan` is not `A quiet`.
/// Returns `true` when `!(words.is_empty() || !determiner(words[0])) && !((is_verb(bare) || auxiliary(bare)) && finite(bare, &words[..index]))`.
pub fn is_noun_phrase(sentence: &str, is_verb: &dyn Fn(&str) -> bool) -> bool {
    let body = sentence.strip_suffix('.').unwrap_or(sentence);
    let words: Vec<&str> = body.split_whitespace().collect();
    if words.is_empty() || !determiner(words[0]) {
        return false;
    }
    for (index, word) in words.iter().enumerate().skip(1) {
        let bare = word.trim_matches(|ch: char| !ch.is_alphanumeric());
        if (is_verb(bare) || auxiliary(bare)) && finite(bare, &words[..index]) {
            return false;
        }
    }
    true
}

/// The surface frame of a claim: everything before the first declared verb is
/// the subject, that word is the relation, and everything after is the
/// complement. The verb test is the caller's lexicon, so no verb table enters
/// the engine; the frame keeps the source spellings, so its render is exact.
fn claim_frame_with(
    text: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<(String, String, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut from = 0usize;
    let mut first: Option<(String, String, String)> = None;
    for (index, word) in words.iter().enumerate() {
        let at = text[from..]
            .find(word)
            .map(|offset| from + offset)
            .unwrap_or(from);
        from = at + word.len();
        if index == 0 {
            continue;
        }
        // A fenced token is a name, not a part of speech: in
        // `The \`lines\` function returns a string` the verb is `returns`,
        // and `lines` stays in the subject. Reading it as the verb drops the
        // function the claim names.
        if word.starts_with('`') || inside_fence(text, at) {
            continue;
        }
        let bare = word.trim_matches(|ch: char| !ch.is_alphanumeric());
        // The auxiliary is a closed table, not the caller's lexicon. `does` in
        // `It does not parse` was skipped because WordNet's verb forms do not
        // carry every auxiliary; the clause still has a relation.
        if bare.is_empty() || (!is_verb_form(bare, is_verb) && !auxiliary(bare)) {
            continue;
        }
        let subject = words[..index].join(" ");
        let object = words[index + 1..].join(" ");
        if object.is_empty() || matches!(object.as_str(), "a" | "an" | "the" | "not") {
            continue;
        }
        // The matrix candidate's subject must end in a noun-phrase head, and
        // a content verb's object must start with a noun-ish word rather than
        // another verb: `the clause sequence replaces it` is about
        // `replaces`, not `sequence`, because `sequence`'s object starts
        // with `replaces`. A copula's complement may be a verb (a progressive
        // state), so the object-start gate applies only to a content verb.
        // A bare demonstrative (`This implies ...`) is a valid subject.
        let demonstrative_subject = subject.split_whitespace().count() == 1
            && matches!(
                subject.trim().to_ascii_lowercase().as_str(),
                "this" | "that" | "it"
            );
        if subject
            .split_whitespace()
            .last()
            .is_some_and(is_function_word)
            && !demonstrative_subject
        {
            continue;
        }
        if !auxiliary(bare) {
            let object_head = object
                .split_whitespace()
                .next()
                .map(|word| {
                    word.trim_matches(|ch: char| !ch.is_alphanumeric())
                        .to_lowercase()
                })
                .unwrap_or_default();
            if is_verb_form(&object_head, is_verb) || auxiliary(&object_head) {
                continue;
            }
        }
        let frame = (subject, (*word).to_string(), object);
        // A plural noun is also a finite verb form (`models`, `reserves`).
        // The clause's verb is the auxiliary when the sentence has one:
        // `The models are blind` is about `are`, not about `models`. The
        // caller's verb set still decides a content verb when no auxiliary
        // is present.
        if auxiliary(bare) {
            return Some(frame);
        }
        // A content verb directly before a complementizer takes the clause:
        // `This implies that the particle can ...` is about `implies`, not
        // the auxiliary inside the complement.
        let complementizer = words.get(index + 1).is_some_and(|next| {
            next.trim_matches(|ch: char| !ch.is_alphanumeric())
                .eq_ignore_ascii_case("that")
        });
        if complementizer {
            return Some(frame);
        }
        if first.is_none() {
            first = Some(frame);
        }
    }
    first
}

/// The closed auxiliary/copula table: the words that carry a clause's
/// relation when they occur. A content verb is the fallback, never the
/// preferred split.
fn auxiliary(word: &str) -> bool {
    matches!(
        word,
        "is" | "are"
            | "was"
            | "were"
            | "am"
            | "be"
            | "been"
            | "being"
            | "has"
            | "have"
            | "had"
            | "do"
            | "does"
            | "did"
            | "can"
            | "could"
            | "will"
            | "would"
            | "shall"
            | "should"
            | "may"
            | "might"
            | "must"
    )
}

/// The closed function-word table: a subject ending in one of these has no
/// noun-phrase head, so the candidate verb is not the matrix (rule 36).
fn is_function_word(word: &str) -> bool {
    let bare = word
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '\'')
        .to_ascii_lowercase();
    // A possessive is a determiner-like head: `the composer's projecting` has
    // no noun head, so a verb after it is not the matrix.
    if bare.ends_with("'s") || bare.ends_with("s'") {
        return true;
    }
    matches!(
        bare.as_str(),
        "a" | "an"
            | "the"
            | "this"
            | "that"
            | "these"
            | "those"
            | "its"
            | "their"
            | "his"
            | "her"
            | "our"
            | "my"
            | "your"
            | "of"
            | "in"
            | "on"
            | "at"
            | "for"
            | "with"
            | "by"
            | "from"
            | "to"
            | "into"
            | "over"
            | "under"
            | "as"
            | "than"
            | "and"
            | "or"
            | "but"
            | "nor"
            | "so"
            | "yet"
            | "if"
            | "when"
            | "while"
            | "because"
            | "although"
            | "though"
            | "which"
            | "who"
            | "whom"
            | "whose"
            | "where"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "has"
            | "have"
            | "had"
            | "do"
            | "does"
            | "did"
            | "can"
            | "could"
            | "will"
            | "would"
            | "shall"
            | "should"
            | "may"
            | "might"
            | "must"
    )
}

/// A regular verb inflection maps to its lemma: `replaces` -> `replace`,
/// `spelled` -> `spell`, `projecting` -> `project`. WordNet stores
/// lemmas and irregular exceptions, not regular inflections, so the frame
/// selector must not miss a regular finite verb.
fn is_verb_form(word: &str, is_verb: &dyn Fn(&str) -> bool) -> bool {
    let lower = word.to_ascii_lowercase();
    if is_verb(&lower) {
        return true;
    }
    let stem = |suffix: &str| lower.strip_suffix(suffix).filter(|stem| !stem.is_empty());
    if stem("ies").is_some_and(|base| is_verb(&format!("{base}y"))) {
        return true;
    }
    if stem("s").is_some_and(is_verb)
        || stem("es").is_some_and(is_verb)
        || stem("ed").is_some_and(is_verb)
        || stem("d").is_some_and(is_verb)
    {
        return true;
    }
    if let Some(base) = stem("ing") {
        if is_verb(base) {
            return true;
        }
        let mut chars = base.chars().rev();
        if let (Some(last), Some(prev)) = (chars.next(), chars.next())
            && last == prev
            && is_verb(&base[..base.len() - last.len_utf8()])
        {
            return true;
        }
    }
    false
}

/// The head noun of an NP: the first content word, skipping determiners and
/// quantifiers (`all goroutines created after cancellation` -> `goroutines`).
fn np_head(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|word| {
            word.chars().all(|ch| ch.is_alphanumeric() || ch == '-')
                && !matches!(
                    *word,
                    "the"
                        | "a"
                        | "an"
                        | "all"
                        | "every"
                        | "each"
                        | "any"
                        | "some"
                        | "its"
                        | "this"
                        | "that"
                )
        })
        .map(str::to_string)
}

/// `X turns A into B` -> (A, B). The agent `X` is not part of the mapping.
fn transform_clause(text: &str) -> Option<(String, String)> {
    let (at, len) = find_phrase(text, "turns")
        .map(|at| (at, "turns".len()))
        .or_else(|| find_phrase(text, "turn").map(|at| (at, "turn".len())))?;
    let after = &text[(at + len).min(text.len())..];
    let (from, to) = after.split_once(" into ")?;
    // The head of the input NP (`all goroutines created after cancellation`
    // -> `goroutines`), not its last noun or the whole phrase.
    let from = np_head(from)
        .or_else(|| noun_before(from))
        .unwrap_or_else(|| from.trim().to_string());
    let to = np_head(to)
        .or_else(|| noun_after(to))
        .unwrap_or_else(|| to.trim().to_string());
    (!from.is_empty() && !to.is_empty()).then_some((from, to))
}

/// A cue is a phrase between boundaries: `is on` must not match `is one`,
/// and `turns` must not match `returns`.
fn find_phrase(text: &str, phrase: &str) -> Option<usize> {
    let mut from = 0usize;
    while let Some(at) = text[from..].find(phrase) {
        let start = from + at;
        let end = start + phrase.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        let boundary = |ch: Option<char>| ch.is_none_or(|ch| !ch.is_alphanumeric());
        // A cue inside a fenced code span is data: "a render is emitted by its
        // language" is a quoted value, not a passive transform.
        if boundary(before) && boundary(after) && !inside_fence(text, start) {
            return Some(start);
        }
        from = start + phrase.len().max(1);
    }
    None
}

/// Whether a byte offset sits inside a fenced span (an odd number of backticks
/// before it).
fn inside_fence(text: &str, at: usize) -> bool {
    text[..at].chars().filter(|ch| *ch == '`').count() % 2 == 1
}

fn clause_after<'a>(text: &'a str, cues: &[&str]) -> Option<&'a str> {
    for cue in cues {
        let mut from = 0usize;
        while let Some(at) = text[from..].find(cue) {
            let start = from + at;
            from = start + cue.len().max(1);
            // A cue inside a code span is data: `format!("{} when {}", …)` is
            // one value, not a guard clause.
            if inside_fence(text, start) {
                continue;
            }
            let rest = text[start + cue.len()..].trim();
            if !rest.is_empty() {
                return Some(rest);
            }
        }
    }
    None
}

/// A simple comparison: its terms, its relation, and the operator the source
/// wrote. `surface` is empty when prose named the relation (`is below`), so a
/// renderer falls back to the relation's own spelling.
struct Comparison {
    subject: String,
    relation: String,
    surface: &'static str,
    object: String,
}

impl Comparison {
    /// The operator the source wrote, or its relation's own spelling.
    fn operator(&self) -> Option<&str> {
        operator_spelling(self.surface, &self.relation)
    }
}

fn condition(clause: &str) -> Option<Comparison> {
    // A condition is prose: its symbolic form is written bare (`x < 0`). A
    // backticked span is code, and an operator inside it is not a comparison
    // of the sentence's own terms.
    if clause.contains('`') {
        return None;
    }
    // A call or a closure is a compound expression; its inner comparison is
    // not the sentence's simple terms (`subject.ends_with(|c| c == 's')`).
    if clause.contains('(') || clause.contains('|') {
        return None;
    }
    // The symbolic form is written with spaces (`x < 0`); a bare `<` is a
    // generic (`Vec<Json>`) or a shift, not a comparison. `===` and `!==` are
    // JavaScript's strict operators; the writer must re-emit the source's own
    // spelling, never degrade it to `==`.
    for (operator, relation) in [
        (" === ", "eq"),
        (" !== ", "ne"),
        (" >= ", "ge"),
        (" <= ", "le"),
        (" < ", "lt"),
        (" > ", "gt"),
        (" == ", "eq"),
        (" != ", "ne"),
    ] {
        if let Some(at) = clause.find(operator) {
            let surface = operator.trim();
            let subject = noun_before(&clause[..at])?;
            let tail = &clause[at + operator.len()..];
            let object = literal_after(tail).or_else(|| noun_after(tail))?;
            // The simple-comparison law names both terms (`ident`/`i64`). A
            // compound subject or a non-integer literal is carried verbatim
            // by the expression chain; naming it here would drop the
            // expression (`(value - value.round()).abs() < 1e-9` became
            // `value < v_1e_9`).
            if !plain_ident(&subject)
                || !(plain_ident(&object)
                    || object.parse::<i64>().is_ok()
                    || literal_kind(&object).is_some())
            {
                return None;
            }
            return Some(Comparison {
                subject,
                relation: relation.to_string(),
                surface,
                object,
            });
        }
    }
    let relations = [
        ("falls below", "lt"),
        ("is below", "lt"),
        ("is above", "gt"),
        ("exceeds", "gt"),
        ("equals", "eq"),
        ("is", "eq"),
    ];
    for (cue, relation) in relations {
        if let Some(at) = find_phrase(clause, cue) {
            let subject = noun_before(&clause[..at])?;
            let tail = &clause[at + cue.len()..];
            let object = literal_after(tail).or_else(|| noun_after(tail))?;
            return Some(Comparison {
                subject,
                relation: relation.to_string(),
                surface: "",
                object,
            });
        }
    }
    None
}

/// The operator a relation is spelled as when the source did not write one.
fn relation_operator(relation: &str) -> Option<&'static str> {
    Some(match relation {
        "lt" => "<",
        "gt" => ">",
        "eq" => "==",
        "ne" => "!=",
        "ge" => ">=",
        "le" => "<=",
        _ => return None,
    })
}

/// An operator: the surface's own spelling when it wrote one, the relation's
/// otherwise. Only a comparison relation has an operator at all; `form` also
/// carries a guard's brace shape (`flat`), which is not a spelling.
fn operator_spelling<'a>(surface: &'a str, relation: &'a str) -> Option<&'a str> {
    let fallback = relation_operator(relation)?;
    if !surface.is_empty() && surface.chars().all(|ch| !ch.is_alphanumeric()) {
        Some(surface)
    } else {
        Some(fallback)
    }
}

/// A guard's operator: the source's own spelling when it wrote one, the
/// relation's otherwise.
pub fn guard_operator(guard: &Effect) -> Option<&str> {
    operator_spelling(&guard.form, &guard.relation)
}

/// A boolean state guard: `X is absent` / `X are present`. The table is closed;
/// an adjective outside it is not a state and the clause refuses.
fn state_condition(clause: &str) -> Option<(String, String, String)> {
    const STATES: [&str; 2] = ["absent", "present"];
    for state in STATES {
        for copula in ["are", "is"] {
            let cue = format!("{copula} {state}");
            if let Some(at) = find_phrase(clause, &cue) {
                let subject = noun_before(&clause[..at])?;
                return Some((subject, state.to_string(), "true".to_string()));
            }
        }
    }
    None
}

fn causal_report(text: &str) -> Option<(String, String, String)> {
    let rest = text.trim().strip_prefix("if ")?;
    let (condition, main) = rest.split_once(',')?;
    let (agent, thing) = absence_condition(condition.trim())?;
    let main = main.trim();
    let reported = main
        .strip_prefix("it reports ")
        .or_else(|| main.strip_prefix("it reports an "))?;
    // The reported thing is the content head after the article: `an
    // ‘undeclared name’ error` -> `undeclared`.
    let error = reported
        .split_whitespace()
        .map(|word| word.trim_matches(|ch: char| !ch.is_alphanumeric()))
        .find(|word| !word.is_empty() && !matches!(*word, "a" | "an" | "the"))?
        .to_string();
    Some((agent, thing, error))
}

/// A negative-existence condition: `X finds no Y` -> agent X, absent Y;
/// `X wasn't found` -> agent X, absent X.
fn absence_condition(clause: &str) -> Option<(String, String)> {
    for cue in ["finds no", "found no"] {
        if let Some(at) = find_phrase(clause, cue) {
            let agent = noun_before(&clause[..at])?;
            let thing = noun_after(&clause[at + cue.len()..])?;
            return Some((agent, thing));
        }
    }
    for cue in ["wasn’t found", "wasn't found", "was not found"] {
        if let Some(at) = clause.find(cue) {
            let agent = noun_before(&clause[..at])?;
            return Some((agent.clone(), agent));
        }
    }
    None
}

/// `on low pressure` -> (pressure, lt); `on high pressure` -> (pressure, gt).
fn low_high(clause: &str) -> Option<(String, String, String)> {
    let clause = clause.trim();
    let (relation, rest) = clause
        .strip_prefix("low ")
        .map(|rest| ("lt", rest))
        .or_else(|| clause.strip_prefix("high ").map(|rest| ("gt", rest)))?;
    let subject = noun_after(rest)?;
    Some((subject, relation.to_string(), "threshold".to_string()))
}

/// `every second` -> `1s`; `every 2 seconds` -> `2s`.
fn period(text: &str) -> Option<String> {
    let at = find_phrase(text, "every")?;
    // `find_phrase` may return an index whose phrase runs past the end (a
    // multi-byte lowercase expansion makes the offsets disagree); a slice at a
    // bad boundary is not a period, it is a refusal.
    let rest = text.get(at + "every ".len()..)?;
    let words: Vec<&str> = rest.split_whitespace().collect();
    match words.as_slice() {
        ["second", ..] => Some("1s".to_string()),
        [number, unit, ..]
            if unit.starts_with("second") && number.chars().all(|ch| ch.is_ascii_digit()) =>
        {
            Some(format!("{number}s"))
        }
        _ => None,
    }
}

/// The main clause, excluding a `when|if` condition. A trailing condition
/// keeps the text before it; a fronted condition keeps the text after its
/// object.
fn action_region(text: &str) -> &str {
    let Some(at) = find_phrase(text, "when").or_else(|| find_phrase(text, "if")) else {
        return text;
    };
    let before = text[..at].trim();
    if !before.is_empty() && has_action_cue(before) {
        return before;
    }
    if let Some(found) = clause_after(text, &["when", "if"]).and_then(condition)
        && let Some(position) = text.rfind(&found.object)
    {
        let after = text[position + found.object.len()..].trim();
        if !after.is_empty() {
            return after;
        }
    }
    text
}

fn has_action_cue(text: &str) -> bool {
    [
        "turns",
        "switches",
        "is switched",
        "opens",
        "closes",
        "starts",
        "stops",
        "runs",
        "is running",
        "is stopped",
        "is open",
        "is closed",
        "is on",
        "is off",
        "evicts",
        "reports",
        "skip",
    ]
    .iter()
    .any(|cue| text.contains(cue))
}

fn action(text: &str) -> Option<(String, String, bool)> {
    for (cue, action) in [("turns", "on"), ("switches", "on")] {
        if let Some(at) = find_phrase(text, cue) {
            let after = &text[at + cue.len()..];
            let (end, polarity) = if let Some(end) = after.find(" off") {
                (end, false)
            } else if let Some(end) = after.find(" on") {
                (end, true)
            } else {
                continue;
            };
            let target = noun_before(&after[..end]).or_else(|| noun_before(&text[..at]));
            if let Some(target) = target {
                return Some((target, action.to_string(), polarity));
            }
        }
    }
    if let Some(at) = find_phrase(text, "is switched") {
        let target = noun_before(&text[..at])?;
        let polarity = !text[at..].starts_with("is switched off");
        return Some((target, "on".to_string(), polarity));
    }
    for (cue, action, polarity) in [
        ("opens", "open", true),
        ("closes", "open", false),
        ("starts", "run", true),
        ("stops", "run", false),
        ("runs", "run", true),
        ("is running", "run", true),
        ("is stopped", "run", false),
        ("is open", "open", true),
        ("is closed", "open", false),
        ("is on", "on", true),
        ("is off", "on", false),
        ("skip", "skip", true),
    ] {
        if let Some(at) = find_phrase(text, cue) {
            if !cue_is_finite(text, at, cue) {
                continue;
            }
            let before = &text[..at];
            let previous = before.split_whitespace().last().unwrap_or("");
            // A pronoun subject binds only from a temporal clause
            // (`a repair before it starts`); otherwise it is unbound.
            let target = if is_pronoun(previous) {
                match temporal_pronoun(before) {
                    Some(target) => target,
                    None => continue,
                }
            } else {
                match temporal_head(before).or_else(|| noun_before(before)) {
                    Some(target) => target,
                    None => continue,
                }
            };
            return Some((target, action.to_string(), polarity));
        }
    }
    for (cue, action) in [("evicts", "evict"), ("reports", "report")] {
        if let Some(at) = find_phrase(text, cue) {
            if !cue_is_finite(text, at, cue) {
                continue;
            }
            // `bug reports, milestones, and users` is a list, not a clause.
            if text[at + cue.len()..].trim_start().starts_with(',') {
                continue;
            }
            let target = noun_before(&text[..at])?;
            let object = noun_after(&text[at + cue.len()..])?;
            return Some((target, format!("{action} {object}").replace('-', " "), true));
        }
    }
    None
}

/// The head noun before a trailing temporal phrase: `a repair before it`
/// names the repair, not `before it`.
fn temporal_head(text: &str) -> Option<String> {
    for cue in [" before ", " after ", " until ", " while "] {
        if let Some(at) = text.rfind(cue) {
            return noun_before(&text[..at]);
        }
    }
    None
}

fn noun_before(text: &str) -> Option<String> {
    let mut words = Vec::new();
    for word in text.split_whitespace().rev() {
        if matches!(word, "the" | "a" | "an" | "its" | "this" | "that") {
            break;
        }
        if word
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            words.push(word);
            if words.len() == 2 {
                break;
            }
        }
    }
    words.reverse();
    (!words.is_empty()).then(|| words.join(" "))
}

/// A quoted string literal at the head of `text`. `noun_after` skips
/// punctuation, so a quoted object would otherwise take a later word.
fn literal_after(text: &str) -> Option<String> {
    let text = text.trim_start();
    let quote = text.chars().next()?;
    if !matches!(quote, '"' | '\'') {
        return None;
    }
    let mut escaped = false;
    for (at, ch) in text[1..].char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == quote {
            return Some(text[..at + 2].to_string());
        }
    }
    None
}

fn noun_after(text: &str) -> Option<String> {
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        if matches!(
            word,
            "the"
                | "a"
                | "an"
                | "its"
                | "this"
                | "that"
                | "all"
                | "every"
                | "each"
                | "any"
                | "some"
        ) {
            if words.is_empty() {
                continue;
            }
            break;
        }
        if word
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        {
            words.push(word);
        } else if !words.is_empty() {
            break;
        }
    }
    (!words.is_empty()).then(|| words.join(" "))
}

/// A deterministic synthesis result: a complete Rust source, the function's
/// body expression, its parameters, and one sample that satisfies the guard.
#[derive(Clone, Debug)]
pub struct Generated {
    pub source: String,
    pub name: String,
    pub body: String,
    pub params: Vec<String>,
    pub sample: Vec<i64>,
    pub expected: bool,
}

/// Parse a synthesized function back into a `Spec`, so the judgment can run
/// from code to prose as well as prose to code. Only the declared shape is
/// accepted; anything else refuses.
pub fn project_code_source(label: &str, source: &str) -> Result<Spec, String> {
    let span = Span {
        source: label.to_string(),
        line: 1,
    };
    let start = source.find("pub fn ").ok_or("no synthesized function")?;
    let rest = &source[start + "pub fn ".len()..];
    let name_end = rest.find('(').ok_or("no parameter list")?;
    let name = rest[..name_end].trim();
    let params_end = rest[name_end..]
        .find(')')
        .map(|at| name_end + at)
        .ok_or("unclosed parameters")?;
    let open = rest[params_end..]
        .find('{')
        .map(|at| params_end + at)
        .ok_or("no body")?;
    // A body may contain blocks (`if … { … } else { … }`); scan balanced
    // braces instead of stopping at the first inner `}`.
    let mut depth = 0usize;
    let mut close = None;
    for (offset, ch) in rest[open + 1..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' if depth == 0 => {
                close = Some(open + 1 + offset);
                break;
            }
            '}' => depth -= 1,
            _ => {}
        }
    }
    let close = close.ok_or("unclosed body")?;
    let body = rest[open + 1..close].trim();
    // A spaced relation carried in the name: `target__report_temperature`.
    if let Some((target, relation)) = name.split_once("__")
        && body.contains(' ')
    {
        let mut effects = Vec::new();
        if let Some((subject, error)) = conditional_report(body) {
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "guard",
                subject,
                relation: "absent".to_string(),
                object: "true".to_string(),
                span: span.clone(),
            });
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "action",
                subject: target.to_string(),
                relation: format!("report {error}"),
                object: "true".to_string(),
                span: span.clone(),
            });
            return Ok(Spec {
                claim: format!("fn {name}"),
                effects,
            });
        }
        if let Some((subject, object, guard_relation)) = comparison(body) {
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "guard",
                subject,
                relation: guard_relation,
                object,
                span: span.clone(),
            });
        }
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "action",
            subject: target.to_string(),
            relation: relation.replace('_', " "),
            object: "true".to_string(),
            span: span.clone(),
        });
        return Ok(Spec {
            claim: format!("fn {name}"),
            effects,
        });
    }
    // A transform: `from_to_to(from: bool) -> bool { from }`.
    if let Some((from, to)) = name.split_once("_to_")
        && body == from
    {
        return Ok(Spec {
            claim: format!("fn {name}"),
            effects: vec![Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "transform",
                subject: from.to_string(),
                relation: "turn".to_string(),
                object: to.to_string(),
                span,
            }],
        });
    }
    let (target, state) = name.rsplit_once('_').ok_or("name is not target_state")?;
    let (relation, polarity) = match state {
        "on" => ("on", true),
        "off" => ("on", false),
        "open" => ("open", true),
        "closed" => ("open", false),
        "running" => ("run", true),
        "stopped" => ("run", false),
        other => (other, true),
    };
    let mut effects = Vec::new();
    let mut relation = relation.to_string();
    if let Some(text) = body
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        // A data action: the string carries the policy/report.
        relation = text.to_string();
    } else if let Some(subject) = body.strip_prefix('!') {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "guard",
            subject: subject.trim().to_string(),
            relation: "absent".to_string(),
            object: "true".to_string(),
            span: span.clone(),
        });
    } else if !body.contains(' ')
        && !matches!(body, "true" | "false")
        && body
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "guard",
            subject: body.to_string(),
            relation: "present".to_string(),
            object: "true".to_string(),
            span: span.clone(),
        });
    } else if let Some((subject, object, guard_relation)) = comparison(body) {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "guard",
            subject,
            relation: guard_relation,
            object,
            span: span.clone(),
        });
    } else if body != "true" {
        return Err(format!("unsupported synthesized body `{body}`"));
    }
    effects.push(Effect {
        form: String::new(),
        binders: String::new(),
        declaration: String::new(),
        kind: "action",
        subject: target.to_string(),
        relation,
        object: if polarity { "true" } else { "false" }.to_string(),
        span: span.clone(),
    });
    if let Some(number) = period_source(source, name) {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "period",
            subject: target.to_string(),
            relation: "every".to_string(),
            object: format!("{number}s"),
            span: span.clone(),
        });
    }
    Ok(Spec {
        claim: format!("fn {name}"),
        effects,
    })
}

/// `if !subject { "error" } else { "" }` -> (subject, error).
fn conditional_report(body: &str) -> Option<(String, String)> {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let rest = flat.strip_prefix("if ")?;
    let (condition, rest) = rest.split_once(" { ")?;
    let negated = condition.trim().strip_prefix('!');
    let subject = negated.unwrap_or(condition).trim().to_string();
    if negated.is_none() || subject.is_empty() {
        return None;
    }
    let (then, _) = rest.split_once(" } else ")?;
    let error = then.trim().strip_prefix('"')?.strip_suffix('"')?;
    Some((subject, error.to_string()))
}

fn comparison(body: &str) -> Option<(String, String, String)> {
    for (operator, relation) in [(" < ", "lt"), (" > ", "gt"), (" == ", "eq")] {
        if let Some((left, right)) = body.split_once(operator) {
            return Some((
                left.trim().to_string(),
                right.trim().to_string(),
                relation.to_string(),
            ));
        }
    }
    None
}

fn period_source(source: &str, name: &str) -> Option<u32> {
    let needle = format!("pub fn {name}_period() -> u32 {{");
    let at = source.find(&needle)?;
    let rest = &source[at + needle.len()..];
    let number = rest
        .split(['}', '\n'])
        .map(str::trim)
        .find(|part| !part.is_empty())?;
    number.parse().ok()
}

/// A guard object that is an integer is a literal (`10`), not a parameter
/// name; a named threshold stays an identifier (`limit`).
fn literal_or_ident(text: &str) -> String {
    text.trim()
        .parse::<i64>()
        .map(|value| value.to_string())
        .unwrap_or_else(|_| ident(text))
}

/// A synthesized parameter name: lowercase snake_case. A capitalized name
/// (`None`) is a value or a variant, not a slot.
pub fn slot_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_lowercase() || ch == '_')
        && text
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

/// A parameter name or an integer literal, unchanged.
fn operand(text: &str) -> String {
    let text = text.trim();
    if !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit()) {
        text.to_string()
    } else {
        ident(text)
    }
}

/// A collection slot: the source's expression when it is a place or a closed
/// expression (`self.lines`, `xs[i]`), otherwise a canonical name.
fn collection_slot(text: &str) -> String {
    let text = text.trim();
    if crate::block::place(text) || crate::code_source::is_expression(text) {
        text.to_string()
    } else {
        ident(text)
    }
}

/// Whether a text is a binder: one name or a comma-separated pattern of
/// names (`x`, `old, new`). A pattern is a surface, not an identifier; the
/// emitter spells it (Python `old, new`, a tuple elsewhere).
/// Returns `true` when `text` is not empty; every comma-separated part of `text` is a plain ident.
pub fn is_binder_pattern(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.split(',').all(|part| plain_ident(part.trim()))
}

/// Whether a destructuring target has an element that is a *place* and not a
/// name: `self.a`, `items[0]`. Python unpacks into fields and indexes; a
/// pattern grammar that spells names only (`let (a, b)`, `const [a, b]`) cannot.
/// Returns `true` when `target_parts(inner).iter().any(|part| crate::block::place(part) && !plain_ident(part))`.
pub fn has_place_element(text: &str) -> bool {
    let text = text.trim();
    let inner = outer_group(text).map(str::trim).unwrap_or(text);
    target_parts(inner)
        .iter()
        .any(|part| crate::block::place(part) && !plain_ident(part))
}

/// A value that is a product: `f(), g()`. It is the mirror of a destructuring
/// target -- each element is an expression, and the source stated the product
/// with a top-level comma. A lone expression is not a product.
/// Returns `true` when `!(outer_group(text).is_some()) && parts.len() > 1 && parts.iter().all(|part| crate::code_source::is_expression(part))`.
pub fn is_value_product(text: &str) -> bool {
    let text = text.trim();
    if outer_group(text).is_some() {
        return false;
    }
    let parts = target_parts(text);
    parts.len() > 1
        && parts
            .iter()
            .all(|part| crate::code_source::is_expression(part))
}

/// A product of names only: `a, b`, `(a, b)`, `((a, b), _)`. Rust and
/// TypeScript destructure names; a field or an index in the product is a place
/// their pattern grammar cannot spell.
/// Returns `true` when `inner.split(',').all(|part| part.trim().is_empty() || plain_ident(part.trim()))`.
pub fn is_name_product(text: &str) -> bool {
    let text = text.trim();
    let inner = outer_group(text).map(str::trim).unwrap_or(text);
    inner
        .split(',')
        .all(|part| part.trim().is_empty() || plain_ident(part.trim()))
}

/// A destructuring target: a product of places. `(a, b)`, `a, b`,
/// `(self.x, _)`, a nested `((a, b), c)` and a trailing comma are one relation:
/// each element is a place, or a nested product, and an omitted element is a
/// hole. A lone `self.x` is a place, not a product.
pub fn is_target_pattern(text: &str) -> bool {
    let text = text.trim();
    match outer_group(text) {
        Some(inner) => {
            let parts = target_parts(inner);
            !parts.is_empty()
                && parts
                    .iter()
                    .all(|part| is_target_pattern(part) || crate::block::place(part))
        }
        None => {
            // A top-level comma is what makes a bare list a product; a comma
            // inside a bracket is data, and unbalanced text has no product.
            let parts = target_parts(text);
            parts.len() > 1
                && parts
                    .iter()
                    .all(|part| is_target_pattern(part) || crate::block::place(part))
        }
    }
}

/// The text inside one pair of brackets that wraps the whole target, or nothing
/// when they do not enclose it (`(a)(b)`). Python writes a tuple target with
/// either kind: `(a, b) = v` and `[a, b] = v` are the same product.
fn outer_group(text: &str) -> Option<&str> {
    let (open, close) = match text.chars().next()? {
        '(' => ('(', ')'),
        '[' => ('[', ']'),
        _ => return None,
    };
    let rest = text.strip_prefix(open)?;
    let mut depth = 1i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in rest.char_indices() {
        if let Some(close) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == close {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            ch if ch == open => depth += 1,
            ch if ch == close => {
                depth -= 1;
                if depth == 0 {
                    return rest[at + 1..].trim().is_empty().then(|| &rest[..at]);
                }
            }
            _ => {}
        }
    }
    None
}

/// A target's elements at top-level commas. A comma inside a bracket or a quote
/// is data; a trailing comma leaves no empty element.
fn target_parts(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in text.char_indices() {
        if let Some(close) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == close {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts.retain(|part| !part.is_empty());
    parts
}

/// A map's binder slot: the source's own pattern when it is a binder, else the
/// canonical name.
fn binder_slot(text: &str) -> String {
    let text = text.trim();
    if is_binder_pattern(text) {
        text.to_string()
    } else {
        ident(text)
    }
}

/// PascalCase a snake_case identifier for a type spelling: the one naming
/// law every adapter seats composed subjects with (`compiler` -> `Compiler`).
pub fn pascal_case(subject: &str) -> String {
    subject
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

pub fn ident(text: &str) -> String {
    let mut out: String = text
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect();
    out = out.trim_matches('_').to_string();
    if out.is_empty() {
        "value".to_string()
    } else if out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        format!("v_{out}")
    } else {
        out
    }
}

/// A relation that carries an object (`report temperature`) needs an explicit
/// encoding when the body is a guard.
/// Returns `true` when `relation.split_whitespace().count()` is greater than 1.
pub fn bridge_relation(relation: &str) -> bool {
    relation.split_whitespace().count() > 1
}

/// A boolean state guard synthesizes a predicate over one bool: the state
/// holds when the subject is absent (negated) or present (identity).
pub fn state_guard(target: &str, action: &str, guard: &Effect) -> Result<Generated, String> {
    let subject = ident(&guard.subject);
    let positive = guard.relation == "present";
    if let Some(error) = action.strip_prefix("report ") {
        let error = error.replace('"', "").trim().to_string();
        let name = format!("{target}__{}", ident(action));
        let condition = if positive {
            subject.clone()
        } else {
            format!("!{subject}")
        };
        let mut source = format!(
            "pub fn {name}({subject}: bool) -> &'static str {{\n    if {condition} {{ \"{error}\" }} else {{ \"\" }}\n}}\n"
        );
        let (input, other) = if positive {
            (true, false)
        } else {
            (false, true)
        };
        let mut tests = String::new();
        tests.push_str(&format!(
            "        assert!( {name}({input}) == \"{error}\" );\n"
        ));
        tests.push_str(&format!("        assert!( {name}({other}) == \"\" );\n"));
        source.push_str(&format!(
            "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n{tests}    }}\n}}\n"
        ));
        return Ok(Generated {
            source,
            name,
            body: condition,
            params: vec![subject],
            sample: vec![0],
            expected: true,
        });
    }
    let name = format!("{target}_{}", ident(action));
    let body = if positive {
        subject.clone()
    } else {
        format!("!{subject}")
    };
    let mut source = format!(
        "pub fn {name}({subject}: bool) -> bool {{
    {body}
}}
"
    );
    let (input, expected) = if positive {
        (true, true)
    } else {
        (false, true)
    };
    let mut tests = String::new();
    tests.push_str(&format!(
        "        assert!( {name}({input}) == {expected} );\n"
    ));
    tests.push_str(&format!(
        "        assert!( {name}({}) == {} );\n",
        !input, !expected
    ));
    source.push_str(&format!(
        "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n{tests}    }}\n}}\n"
    ));
    Ok(Generated {
        source,
        name,
        body,
        params: vec![subject],
        sample: vec![1],
        expected: true,
    })
}

pub fn state_name(relation: &str, positive: bool) -> String {
    match relation {
        "on" => if positive { "on" } else { "off" }.to_string(),
        "open" => if positive { "open" } else { "closed" }.to_string(),
        "run" => if positive { "running" } else { "stopped" }.to_string(),
        other => ident(other.split_whitespace().next().unwrap_or(other)),
    }
}

#[cfg(test)]
mod returned_control_tests {
    use super::returned_control_value;

    #[test]
    fn a_loop_body_is_not_a_whole_body_return() {
        // The loop is a clause; quoting only its value loses the loop.
        assert_eq!(
            returned_control_value(
                "`f` for each `x` in `xs`, returns `match x { 0 => a, _ => b }`."
            ),
            None
        );
        // A clause before the return is a body, even without `;`.
        assert_eq!(
            returned_control_value("`f` when `c`, returns `if c { 1 } else { 2 }`."),
            None
        );
        // The owner's own returned value is the whole body.
        assert_eq!(
            returned_control_value("`f` returns `match x { 0 => a, _ => b }`.").as_deref(),
            Some("match x { 0 => a, _ => b }")
        );
    }
}

#[cfg(test)]
mod reduction_binder_tests {
    use super::project_prose;

    #[test]
    fn a_wide_product_is_the_same_half_in_words() {
        for text in [
            "`mulhi` returns the high 128 bits of `x` times `y`",
            "`mulhi` returns the upper 128 bits of the product of `x` and `y`",
        ] {
            let spec = project_prose("t", text).expect("high half");
            assert!(
                spec.effects.iter().any(|effect| effect.kind == "bind"),
                "{:?}",
                spec.effects.iter().map(|e| e.kind).collect::<Vec<_>>()
            );
            let last = spec.effects.last().expect("return");
            assert_eq!(last.object, "x_hi * y_hi + high1 + high2", "{text}");
        }
    }

    #[test]
    fn a_backwards_write_is_a_side_effect() {
        let spec = project_prose(
            "t",
            "`write_mantissa` writes the decimal digits of `output` backwards into `result`",
        )
        .expect("backwards write");
        assert_eq!(spec.effects[0].kind, "write_backwards");
        assert_eq!(spec.effects[0].subject, "output");
        assert_eq!(spec.effects[0].relation, "result");
    }

    #[test]
    fn a_fold_states_the_sources_step() {
        let spec = project_prose(
            "t",
            "`hex` folds `input` from `\"\"` with `memo` and `i` giving `` memo + `0${i.toString(16)}`.slice(-2) ``",
        )
        .expect("fold");
        assert_eq!(spec.effects[0].kind, "fold_by");
        assert_eq!(spec.effects[0].subject, "input");
        assert_eq!(spec.effects[0].relation, "\"\"");
        assert_eq!(spec.effects[0].form, "memo");
        assert_eq!(spec.effects[0].declaration, "i");
        assert!(
            spec.effects[0].object.contains("toString(16)"),
            "{:?}",
            spec.effects[0].object
        );
    }

    #[test]
    fn a_utf8_slice_is_one_value() {
        let spec = project_prose(
            "t",
            "`slice_buffer_to_str` returns the string formed by the bytes of `buf`, or the UTF-8 error",
        )
        .expect("utf8 slice");
        assert_eq!(spec.effects[0].kind, "utf8_slice");
        assert_eq!(spec.effects[0].subject, "buf");
    }

    #[test]
    fn an_empty_value_is_one_body() {
        let spec =
            project_prose("t", "`empty_buffer` returns an empty `Buffer`").expect("empty value");
        assert_eq!(spec.effects[0].kind, "empty_default");
        assert_eq!(spec.effects[0].subject, "Buffer");
    }

    #[test]
    fn a_json_pairs_recovery_is_one_value() {
        let spec = project_prose(
            "t",
            "`parseHeadersToArray` returns the key-value pairs of the parsed `headersJson`, or an empty array when the JSON is invalid",
        )
        .expect("json pairs");
        assert_eq!(spec.effects[0].kind, "json_pairs");
        assert_eq!(spec.effects[0].subject, "headersJson");
    }

    #[test]
    fn a_guarded_list_join_is_one_value() {
        let spec = project_prose(
            "t",
            "`f` returns `a` when it is not `\"X\"` and present, `b` when it is not `\"Y\"` and present, joined with a comma",
        )
        .expect("guarded join");
        assert_eq!(spec.effects[0].kind, "guarded_value");
        assert_eq!(spec.effects[0].object, "a");
        assert_eq!(spec.effects[0].relation, "\"X\"");
        assert_eq!(spec.effects[2].kind, "guarded_join");
        assert_eq!(spec.effects[2].object, "\",\"");
    }

    #[test]
    fn a_path_tail_is_one_value() {
        let spec = project_prose(
            "t",
            "`normalizeModelName` returns the trimmed `modelName`, keeping the two-segment form and otherwise the last path segment",
        )
        .expect("path tail");
        assert_eq!(spec.effects[0].kind, "path_tail");
        assert_eq!(spec.effects[0].subject, "modelName");
    }

    #[test]
    fn a_last_path_segment_is_one_value() {
        let spec = project_prose("t", "`basename` returns the last path segment of `path`")
            .expect("last segment");
        assert_eq!(spec.effects[0].kind, "last_segment");
        assert_eq!(spec.effects[0].subject, "path");
        let spec = project_prose("t", "returns the last path segment of `props.model_path`")
            .expect("ownerless");
        assert_eq!(spec.effects[0].kind, "last_segment");
    }

    #[test]
    fn a_mixed_arm_with_a_tail_is_one_branch() {
        let spec = project_prose(
            "t",
            "`h` when `x > 0` [sets `y` to `1`]; otherwise sets `y` to `2`; returns `y`",
        )
        .expect("mixed branch");
        let kinds: Vec<&str> = spec.effects.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            ["when", "state", "otherwise", "state", "endwhen", "return"]
        );
        assert_eq!(spec.effects[2].form, "flat");
    }

    #[test]
    fn a_prose_condition_is_not_emitted_as_code() {
        let text = "returns `true` when the lowercased `filename` ends with one of the text file extensions; otherwise `false`";
        assert!(
            project_prose("t", text).is_err(),
            "a prose condition must not project"
        );
        // A single fenced condition is code, and still reads.
        let spec = project_prose(
            "t",
            "returns `true` when `filename.endsWith(\".txt\")`; otherwise `false`",
        )
        .expect("code condition");
        assert_eq!(spec.effects[0].kind, "if_value");
        // The dispatch form with fenced literals is still a dispatch.
        let spec = project_prose(
            "t",
            "returns `true` when `mimeType` is `\"image/webp\"`; otherwise `false`",
        )
        .expect("dispatch");
        assert!(
            spec.effects.iter().any(|effect| effect.kind == "default"),
            "{:?}",
            spec.effects.iter().map(|e| e.kind).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_quantifier_clause_needs_no_owner() {
        let spec = project_prose(
            "t",
            "returns whether any `issue` in `issues` satisfies `issue.startsWith(\"E\")`",
        )
        .expect("quantifier");
        assert_eq!(spec.effects[0].kind, "any");
        assert_eq!(spec.effects[0].subject, "issue");
        assert_eq!(spec.effects[0].relation, "issues");
        assert_eq!(spec.effects[0].object, "issue.startsWith(\"E\")");
        let all = project_prose(
            "t",
            "`f` returns whether all `flag` in `flags` satisfies `flag === true`",
        )
        .expect("all");
        assert_eq!(all.effects[0].kind, "all");
        // `harmonize` unwraps a one-letter fence; the writer's own sentence
        // must read without it.
        let bare = project_prose("t", "returns whether any x in `xs` satisfies `*x > 0`")
            .expect("unfenced pattern");
        assert_eq!(bare.effects[0].subject, "x");
    }

    #[test]
    fn a_fallback_after_a_binding_is_a_sequence_tail() {
        let spec = project_prose(
            "t",
            "`f` binds `found` to `model`; returns `found?.status.value` when present; otherwise `null`",
        )
        .expect("sequence");
        assert!(spec.effects.iter().any(|effect| effect.kind == "bind"));
        assert_eq!(
            spec.effects.last().map(|effect| effect.kind),
            Some("fallback_default")
        );
    }

    #[test]
    fn a_nullish_fallback_is_one_body() {
        let spec = project_prose(
            "t",
            "returns `a` when present; otherwise `b` when present; otherwise `\"none\"`",
        )
        .expect("fallback");
        assert_eq!(spec.effects[0].kind, "fallback_item");
        assert_eq!(spec.effects[0].object, "a");
        assert_eq!(spec.effects[1].object, "b");
        assert_eq!(spec.effects[2].kind, "fallback_default");
        assert_eq!(spec.effects[2].object, "\"none\"");
    }

    #[test]
    fn a_high_product_is_a_limb_algorithm() {
        let spec = project_prose("t", "returns the high 128 bits of x times y").expect("product");
        assert_eq!(spec.effects[0].kind, "bind");
        assert_eq!(spec.effects[0].subject, "x_hi");
        assert_eq!(spec.effects[0].relation, "x >> 64");
        assert_eq!(spec.effects.last().expect("tail").kind, "return");
        assert_eq!(
            spec.effects.last().expect("tail").object,
            "x_hi * y_hi + high1 + high2"
        );
    }

    #[test]
    fn a_stated_number_word_is_an_arithmetic_term() {
        let spec = project_prose(
            "t",
            "returns the sign plus two digits when k is at least 10; otherwise the sign plus one digit",
        )
        .expect("guard chain");
        assert_eq!(spec.effects[0].kind, "arm");
        assert_eq!(spec.effects[0].subject, "k >= 10");
        assert_eq!(spec.effects[0].object, "sign + 2");
        assert_eq!(spec.effects[1].object, "sign + 1");
    }

    #[test]
    fn a_quotient_and_remainder_is_a_product() {
        let spec = project_prose(
            "t",
            "returns the quotient and remainder of value divided by 100",
        )
        .expect("product");
        assert_eq!(spec.effects[0].kind, "quote");
        assert_eq!(spec.effects[0].object, "(value) / 100, (value) % 100");
    }

    #[test]
    fn a_literal_list_join_is_one_render() {
        let spec = project_prose(
            "t",
            "returns the provider, the query, the limit, the page and the filter type joined by a colon.",
        )
        .expect("list join");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            [
                "list_item",
                "list_item",
                "list_item",
                "list_item",
                "list_item",
                "list_join"
            ]
        );
        assert_eq!(spec.effects[0].object, "provider");
        assert_eq!(spec.effects[4].object, "filter_type");
        assert_eq!(spec.effects[5].object, "colon");
    }

    #[test]
    fn a_filter_map_join_is_one_render() {
        let spec = project_prose(
            "t",
            "`f` keeps each `pair` in `pairs` when `pair.key.trim()` and maps each `pair` to `pair.value`, then joins the results with `\",\"`.",
        )
        .expect("filter+map+join");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, ["filter", "map", "join"]);
        assert_eq!(spec.effects[0].declaration, "pair");
        assert_eq!(spec.effects[1].object, "pair.value");
        assert_eq!(spec.effects[2].object, "\",\"");
    }

    #[test]
    fn a_reduction_prefix_is_an_owner_not_a_clause() {
        // The cue may be the whole clause or follow an owner name. A
        // multi-word prefix is unread text: reading only the tail once wrote a
        // body that dropped the filter and the map before the reduction.
        assert!(crate::spec::reduction("`Store.load` returns the count of `data`.").is_some());
        assert!(crate::spec::reduction("returns the count of `data`.").is_some());
        assert!(
            crate::spec::reduction(
                "keeps the digits when output is 10000 or more and returns the count of them"
            )
            .is_none()
        );
    }

    #[test]
    fn a_binary_return_does_not_drop_trailing_words() {
        assert!(crate::spec::binary_return("returns value / 100").is_some());
        assert!(crate::spec::binary_return("returns value / 100 to src/lib.rs").is_some());
        // Two values are a tuple, not a first value and a discarded rest.
        assert!(crate::spec::binary_return("returns value / 100 and value % 100").is_none());
    }

    #[test]
    fn a_reduction_states_its_binders() {
        let sentence = "`f` returns the sum of `xs` with binders `sum` and `x`.";
        let spec = project_prose("t", sentence).expect("spec");
        assert_eq!(spec.effects[0].kind, "reduce");
        assert_eq!(spec.effects[0].subject, "xs");
        assert_eq!(spec.effects[0].binders, "sum and x");
        // Without the clause the collection is whole and there are no binders.
        let plain = project_prose("t", "`f` returns the sum of `xs`.").expect("plain");
        assert_eq!(plain.effects[0].subject, "xs");
        assert_eq!(plain.effects[0].binders, "");
        // A tail that is not a binder pair stays part of the span, not a guess.
        let prose = "`f` returns the sum of `xs` with binders `not a name` and `x`.";
        let spec = project_prose("t", prose).expect("prose");
        assert_eq!(spec.effects[0].binders, "");
    }
}

#[cfg(test)]
mod modus_ponens_tests {
    use super::*;

    fn is(word: &str) -> bool {
        matches!(word, "is" | "are" | "runs" | "contains" | "touches")
    }

    #[test]
    fn an_asserted_condition_derives_the_consequent() {
        let specs = [
            "When the tank is full, the pump is off.",
            "The tank is full.",
            "When the tank is empty, the pump is on.",
        ]
        .iter()
        .map(|sentence| project_claim("doc", sentence, 1, &is).expect(sentence))
        .collect::<Vec<_>>();
        let derived = modus_ponens(&specs);
        assert_eq!(derived.len(), 1, "{derived:?}");
        assert_eq!(derived[0].consequent, "the pump is off");
        assert_eq!(derived[0].premise, "The tank is full.");
    }
}

#[cfg(test)]
mod claim_refusal_tests {
    use super::*;

    fn is(word: &str) -> bool {
        matches!(word, "is" | "are" | "runs" | "changes")
    }

    #[test]
    fn a_correlative_then_is_not_the_subject() {
        let spec = project_claim(
            "doc",
            "If today is Tuesday, then John will go to work.",
            1,
            &|word| matches!(word, "is" | "will"),
        )
        .expect("correlative");
        let claim = claim_effect(&spec).expect("claim");
        assert_eq!(claim.subject, "John", "{claim:?}");
        assert_eq!(claim.object, "go to work", "{claim:?}");
    }

    #[test]
    fn a_subordinate_clause_splits_into_a_guard_and_a_claim() {
        for (sentence, condition, subject) in [
            (
                "When x is empty, the door is open.",
                "When x is empty",
                "the door",
            ),
            (
                "If the door is open, the room is warm.",
                "If the door is open",
                "the room",
            ),
            (
                "While the pump runs, the tank is full.",
                "While the pump runs",
                "the tank",
            ),
        ] {
            let spec = project_claim("doc", sentence, 1, &is).expect(sentence);
            assert_eq!(spec.effects.len(), 2, "{spec:?}");
            assert_eq!(spec.effects[0].kind, "guard");
            assert_eq!(spec.effects[0].subject, condition);
            assert_eq!(spec.effects[0].relation, "when");
            let claim = claim_effect(&spec).expect("claim");
            assert_eq!(claim.kind, "predicate");
            assert_eq!(claim.subject, subject);
            assert_eq!(
                render_prose(&spec).ok().as_deref(),
                Some(spec.claim.as_str())
            );
        }
        // A cue with no matrix clause keeps the named refusal.
        assert_eq!(
            subordinate_lead("If the table cannot predict expansion."),
            Some("subordinate clause, not a simple claim")
        );
        assert!(project_claim("doc", "If the table cannot predict expansion.", 1, &is).is_none());
        // A comma inside brackets is not the boundary.
        let spec = project_claim(
            "doc",
            "If a comment changes the body (a doc comment), the bridge is broken.",
            1,
            &is,
        )
        .expect("split");
        assert_eq!(
            spec.effects[0].subject,
            "If a comment changes the body (a doc comment)"
        );
        // A simple declarative is unchanged.
        assert_eq!(subordinate_lead("The door is open."), None);
        assert_eq!(
            project_claim("doc", "The door is open.", 1, &is)
                .expect("simple")
                .effects
                .len(),
            1
        );
    }
}

#[cfg(test)]
mod clause_boundary_tests {
    use super::bind_return;

    #[test]
    fn a_binding_sentence_is_not_a_clause_sequence() {
        // `action_verb`'s shape: a flat guard whose run carries a top-level
        // `; `. The binding law must decline it, or the next clause is folded
        // into the last value and the body no longer restates the sentence.
        let flat_guard = "`f` when `let Some((verb, object)) = relation.split_once(' ')`, binds `cue` to `match verb { \"evict\" => \"evicts\", other => return Err(other) }`; then `return Ok(format!(\"{cue} the {object}\"))`; binds `cue` to `match (relation, positive) { (\"skip\", true) => \"skip\", other => return Err(other) }` and returns `Ok(cue.to_string())`.";
        assert!(bind_return(flat_guard).is_none());
        // A `;` inside the value's fence or its own bracket is data: the arm
        // is still one binding.
        assert!(bind_return("`f` binds `x` to `\"a; b\"` and returns `x`.").is_some());
        assert!(bind_return("`f` binds `x` to `if c { a(); b() }` and returns `x`.").is_some());
    }
}

#[cfg(test)]
mod string_value_tests {
    use super::project_prose;

    #[test]
    fn a_conditionals_string_values_keep_their_quotes() {
        let spec = project_prose(
            "p",
            "`simpleIf` returns `\"pos\"` when `n > 0`; otherwise `\"neg\"`.",
        )
        .expect("conditional");
        let returns: Vec<&str> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "return")
            .map(|effect| effect.relation.as_str())
            .collect();
        assert_eq!(returns, vec!["\"pos\"", "\"neg\""], "{spec:?}");
    }
}

#[cfg(test)]
mod comparison_surface_tests {
    use super::{condition, project_prose, render_prose};

    /// The guard a sentence projects to: its relation and the operator the
    /// source wrote.
    fn guard(sentence: &str) -> (String, String) {
        let spec = project_prose("p", sentence).expect("spec");
        let guard = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "guard")
            .unwrap_or_else(|| panic!("no guard in {sentence}: {spec:?}"));
        (guard.relation.clone(), guard.form.clone())
    }

    #[test]
    fn a_target_is_a_product_of_places() {
        for target in [
            "(name, version, _, _)",
            "(literal,)",
            "((lower, upper),)",
            "self.a, self.b",
            "(self.a, self.b)",
            "items[0], items[1]",
        ] {
            assert!(super::is_target_pattern(target), "{target}");
        }
        // A single place is a place, not a product; unbalanced text is neither.
        for lone in ["self.label", "items[0]", "(a, b", "", "f(a, b)"] {
            assert!(!super::is_target_pattern(lone), "{lone}");
        }
        // Rust and TypeScript destructure names, never places.
        assert!(super::is_name_product("(a, b)"));
        assert!(super::is_name_product("a, _, b"));
        assert!(!super::is_name_product("self.a, self.b"));
    }

    #[test]
    fn a_binder_pattern_is_a_comma_list_of_names() {
        assert!(super::is_binder_pattern("x"));
        assert!(super::is_binder_pattern("old, new"));
        assert!(!super::is_binder_pattern("old.new"));
        assert!(!super::is_binder_pattern(""));
    }

    #[test]
    fn a_comparison_reads_the_operator_the_source_wrote() {
        for (surface, relation) in [
            ("===", "eq"),
            ("!==", "ne"),
            (">=", "ge"),
            ("<=", "le"),
            ("<", "lt"),
            (">", "gt"),
            ("==", "eq"),
            ("!=", "ne"),
        ] {
            let found = condition(&format!("n {surface} 1")).unwrap_or_else(|| panic!("{surface}"));
            assert_eq!(found.relation, relation, "{surface}");
            assert_eq!(found.surface, surface, "{surface}");
            assert_eq!(found.operator(), Some(surface), "{surface}");
        }
    }

    #[test]
    fn a_strict_operator_keeps_its_own_spelling() {
        // `===`/`!==` are not closed comparisons, so the guard law (not the
        // arm chain) carries them — and it must carry the surface verbatim.
        for (surface, relation) in [("===", "eq"), ("!==", "ne")] {
            let sentence = format!("`f` returns `10` when `n {surface} 1`; otherwise `0`.");
            assert_eq!(
                guard(&sentence),
                (relation.to_string(), surface.to_string()),
                "{sentence}"
            );
            let spec = project_prose("p", &sentence).expect("spec");
            assert_eq!(
                render_prose(&spec).expect("render"),
                format!("returns `10` when `n {surface} 1`; otherwise `0`.")
            );
        }
    }

    #[test]
    fn a_prose_relation_falls_back_to_its_operator() {
        let spec =
            project_prose("p", "`f` returns `10` when `n equals 1`; otherwise `0`.").expect("spec");
        let guard = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "guard")
            .expect("guard");
        assert_eq!(guard.relation, "eq");
        assert_eq!(guard.form, "");
        assert_eq!(
            render_prose(&spec).expect("render"),
            "returns `10` when `n == 1`; otherwise `0`."
        );
    }

    #[test]
    fn a_compound_subject_or_float_still_refuses() {
        // Out of the simple-comparison law: the expression chain owns these.
        for clause in ["n > 0.5", "s.length > 0"] {
            let sentence = format!("`f` returns `10` when `{clause}`; otherwise `0`.");
            let spec = project_prose("p", &sentence).expect("chain spec");
            assert!(
                !spec.effects.iter().any(|effect| effect.kind == "guard"),
                "{clause}: {spec:?}"
            );
        }
    }
}

#[cfg(test)]
mod claim_frame_tests {
    use super::claim_frame_with;

    #[test]
    fn a_plural_noun_is_not_the_relation() {
        let frame = claim_frame_with("The models are blind", &|word| {
            matches!(word, "models" | "are")
        })
        .expect("frame");
        assert_eq!(
            frame,
            (
                "The models".to_string(),
                "are".to_string(),
                "blind".to_string()
            )
        );
    }

    #[test]
    fn a_content_verb_is_the_relation_when_no_auxiliary() {
        let frame = claim_frame_with("The runner finished the race", &|word| word == "finished")
            .expect("frame");
        assert_eq!(
            frame,
            (
                "The runner".to_string(),
                "finished".to_string(),
                "the race".to_string()
            )
        );
    }
}

#[cfg(test)]
mod noun_phrase_tests {
    use super::is_noun_phrase;

    #[test]
    fn a_noun_phrase_is_not_a_clause() {
        let is_verb = |word: &str| matches!(word, "quiet" | "plan" | "plans" | "exists");
        assert!(is_noun_phrase("A quiet plan.", &is_verb));
        assert!(is_noun_phrase("The plan.", &is_verb));
        assert!(!is_noun_phrase("The plan is quiet.", &is_verb));
        assert!(!is_noun_phrase("A plan exists.", &is_verb));
        assert!(!is_noun_phrase("They plan a trip.", &is_verb));
    }
}

#[cfg(test)]
mod guard_extraction_value_tests {
    use super::extract_guard_sentence;

    #[test]
    fn a_parenthesized_returns_value_trims_its_punctuation() {
        let is_verb = |word: &str| matches!(word, "refuses" | "returns" | "is");
        let ext = extract_guard_sentence(
            "Refuses (returns `None`) when `cue_count != 1`.",
            &is_verb,
        )
        .expect("extracted");
        assert_eq!(ext.value.as_deref(), Some("None"));
        // A call-shaped value keeps its own parentheses: only the token's
        // trailing sentence punctuation comes off.
        let ext = extract_guard_sentence("Returns `f(x)` when `c`.", &is_verb).expect("extracted");
        assert_eq!(ext.value.as_deref(), Some("f(x)"));
    }

    #[test]
    fn the_main_trims_to_the_clause_the_condition_governs() {
        let is_verb = |word: &str| {
            matches!(word, "run" | "provided" | "occur" | "must" | "replace" | "lands")
        };
        // The cue leads its clause after `;`: the governing main is the
        // clause after the condition, not the unconditional head clause.
        let ext = extract_guard_sentence(
            "The checks are always run; when `sources` is provided, every witness must occur.",
            &is_verb,
        )
        .expect("trimmed to the governing clause");
        assert_eq!(ext.main, "every witness must occur");
        assert!(ext.condition.contains("sources"), "{ext:?}");
        // The cue trails its clause: the governing main is the segment
        // after the last independent-clause separator.
        let ext = extract_guard_sentence(
            "Stable across runs; replace with BLAKE3 when the model format lands.",
            &is_verb,
        )
        .expect("trimmed to the governing clause");
        assert_eq!(ext.main, "replace with BLAKE3");
        assert!(ext.condition.contains("model format lands"), "{ext:?}");
    }

    #[test]
    fn only_when_on_a_predicate_refuses_but_on_a_return_names_the_guard() {
        let is_verb = |word: &str| matches!(word, "join" | "hold" | "returns" | "is");
        // Necessary condition read as a guard would invert the claim.
        assert!(
            extract_guard_sentence("The two terms join only when the obligations hold.", &is_verb)
                .is_none()
        );
        // A returns-main's `only when` names the branch guard itself.
        let ext = extract_guard_sentence(
            "Returns `Err` only when `run_sandboxed` is `Err`.",
            &is_verb,
        )
        .expect("returns guard extracts");
        assert_eq!(ext.value.as_deref(), Some("Err"));
        assert!(ext.condition.contains("run_sandboxed"), "{ext:?}");
        // A separator inside fences is code data, not a clause boundary.
        let ext = extract_guard_sentence("Returns `a;b` when `x` is set.", &is_verb)
            .expect("fenced separator does not refuse");
        assert_eq!(ext.value.as_deref(), Some("a;b"));
    }
}

#[cfg(test)]
mod finite_clause_quad_tests {
    use super::condition_quad;

    #[test]
    fn finite_clauses_decompose_and_fragments_refuse() {
        // Lexicon verbs are lemmas; inflections map back (asks->ask).
        let is_verb = |word: &str| {
            matches!(
                word,
                "is" | "ask" | "state" | "contain" | "apply" | "present" | "does" | "do"
            )
        };
        let asks = condition_quad("prompt asks to apply the proposed edits", &is_verb)
            .expect("finite clause decomposes");
        assert_eq!(asks.subject, "prompt");
        assert_eq!(asks.relation, "asks");
        assert!(!asks.negated);
        // Negated auxiliary flips polarity; relation is the lexical verb.
        let neg = condition_quad("prompt does not ask to apply the proposed edits", &is_verb)
            .expect("negated finite clause decomposes");
        assert!(neg.negated, "{neg:?}");
        assert_eq!(neg.relation, "ask", "{neg:?}");
        // Mutants: subject swap and polarity flip change the quad.
        let swapped = condition_quad("logger asks to apply the proposed edits", &is_verb)
            .expect("swap decomposes");
        assert_ne!(swapped, asks);
        assert_ne!(neg, asks);
        // Subjectless fragments and noun phrases refuse.
        assert!(condition_quad("apply edits", &is_verb).is_none());
        assert!(condition_quad("the prompt", &is_verb).is_none());
        // Copula path unchanged.
        let copula = condition_quad("cache is present", &is_verb).expect("copula quad");
        assert_eq!(copula.subject, "cache");
        assert_eq!(copula.relation, "present");
    }

    #[test]
    fn admitted_body_shapes_decompose_to_quads() {
        let is_verb = |word: &str| matches!(word, "is" | "present");
        // Literal-set membership: the haystack is the subject.
        let membership = condition_quad(
            "[\"and save\", \"apply\"].iter().any(|cue| lower.contains(cue))",
            &is_verb,
        )
        .expect("membership decomposes");
        assert_eq!(membership.subject, "lower", "{membership:?}");
        assert_eq!(membership.relation, "contains");
        // Call-then-is_some_and: present over the whole call.
        let present = condition_quad(
            "self.shared.get().is_some_and(|overlay| overlay.is_ok())",
            &is_verb,
        )
        .expect("is_some_and decomposes");
        assert_eq!(present.relation, "present", "{present:?}");
        assert_eq!(present.subject, "self.shared.get()");
        // Receiver-pair conjunction: present over `self other`.
        let pair = condition_quad(
            "self.a.x(other.a) && opt(self.b, other.b) && opt(self.c, other.c)",
            &is_verb,
        )
        .expect("receiver-pair conjunction decomposes");
        assert_eq!(pair.subject, "self other", "{pair:?}");
        assert_eq!(pair.relation, "present");
        // Fully-parenthesized nested disjunction decomposes over the
        // shared argument.
        let nested = condition_quad(
            "(is_interrogative(token) || (is_determiner(token) || (is_preposition(token) || is_auxiliary(token))))",
            &is_verb,
        )
        .expect("nested chain decomposes");
        assert_eq!(nested.subject, "token", "{nested:?}");
        assert_eq!(nested.relation, "present");
        // A bare contains call is not an admitted leaf.
        assert!(condition_quad("lower.contains(cue)", &is_verb).is_none());
        // Mutants: haystack swap and polarity flip change the quad.
        let other = condition_quad(
            "[\"and save\"].iter().any(|cue| upper.contains(cue))",
            &is_verb,
        )
        .expect("other membership decomposes");
        assert_ne!(other, membership);
        let neg = condition_quad(
            "![\"and save\"].iter().any(|cue| lower.contains(cue))",
            &is_verb,
        )
        .expect("negated membership decomposes");
        assert!(neg.negated);
        assert_ne!(neg, membership);
    }
}

#[cfg(test)]
mod key_tests {
    use super::{Effect, Spec, Span, condition_key};

    fn effect() -> Effect {
        Effect {
            kind: "reduce",
            subject: "values".to_string(),
            relation: "sum".to_string(),
            object: "value".to_string(),
            declaration: String::new(),
            form: String::new(),
            binders: String::new(),
            span: Span {
                source: "a.rs".to_string(),
                line: 1,
            },
        }
    }

    #[test]
    fn a_spec_key_is_the_effects_without_the_span() {
        let spec = Spec {
            claim: "returns the sum of `values`".to_string(),
            effects: vec![effect()],
        };
        let mut moved = spec.clone();
        moved.effects[0].span = Span {
            source: "b.rs".to_string(),
            line: 9,
        };
        assert_eq!(spec.key(), moved.key(), "the key is span-free");
        assert!(
            spec.key().contains("reduce|values|sum|value"),
            "{}",
            spec.key()
        );
        // The claim sentence is provenance, not identity.
        let mut renamed = spec.clone();
        renamed.claim = "a different sentence".to_string();
        assert_eq!(spec.key(), renamed.key());
        // A different effect is a different key.
        let mut other = effect();
        other.subject = "items".to_string();
        let other = Spec {
            claim: spec.claim.clone(),
            effects: vec![other],
        };
        assert_ne!(spec.key(), other.key());
        // A spec with no effects cannot collide with another bare claim.
        let bare = Spec {
            claim: "bare".to_string(),
            effects: Vec::new(),
        };
        assert_eq!(bare.key(), "claim:bare");
    }

    #[test]
    fn a_transform_phrase_before_multibyte_text_stays_on_a_char_boundary() {
        let mapping = super::transform_clause("it turns a’b into c").expect("transform");
        assert_eq!(mapping.0, "a’b");
        assert!(!mapping.1.is_empty());
    }

    #[test]
    fn a_multibyte_separator_does_not_split_a_condition() {
        // The `.is_none()` rewrite advances past the separator by its UTF-8
        // length; a one-byte advance lands inside `…` and panics.
        let key = condition_key("… is absent");
        assert!(key.contains('!'), "{key}");
    }
}
