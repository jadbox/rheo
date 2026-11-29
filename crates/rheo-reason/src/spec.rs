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
    /// `assign`, `guard`, `action`, or `period`.
    pub kind: &'static str,
    pub subject: String,
    pub relation: String,
    pub object: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub claim: String,
    pub effects: Vec<Effect>,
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
/// A quantified sentence: the name, then "returns whether any/all <pattern>
/// in <iter> satisfies <condition>". The same node is `all`; `any` and
/// `all` differ only in the empty case.
fn quantify_spec(text: &str, span: &Span) -> Option<Spec> {
    let text = text.trim();
    let after = text.strip_prefix('`')?;
    let close = after.find('`')?;
    let rest = after[close + 1..].trim_start();
    let rest = rest.strip_prefix("returns whether ")?;
    let (any, rest) = match rest.strip_prefix("any ") {
        Some(rest) => (true, rest),
        None => (false, rest.strip_prefix("all ")?),
    };
    let (pattern, rest) = take_fenced(rest)?;
    let rest = rest.trim_start().strip_prefix("in ")?;
    let (iter, rest) = take_fenced(rest)?;
    let rest = rest.trim_start().strip_prefix("satisfies ")?;
    let (condition, tail) = take_fenced(rest)?;
    if !tail.trim().trim_end_matches('.').trim().is_empty() {
        return None;
    }
    Some(Spec {
        claim: text.to_string(),
        effects: vec![Effect {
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

pub fn project_prose(label: &str, text: &str) -> Result<Spec, String> {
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
    // An empty body is one clause: `does nothing`.
    if lowered
        .trim_end_matches('.')
        .trim_end()
        .ends_with("does nothing")
    {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                kind: "unit",
                subject: String::new(),
                relation: String::new(),
                object: String::new(),
                span,
            }],
        });
    }
    // A run of clauses: bindings, restated statements, guarded statements,
    // loops with a body. It must carry a statement or a loop; a bind and a
    // return alone is the older restatement law.
    if let Some(effects) = crate::sequence::sequence_spec(text, &span)
        && (effects
            .iter()
            .any(|effect| matches!(effect.kind, "stmt" | "loop" | "retif" | "when"))
            || (effects.iter().any(|effect| effect.kind == "bind")
                && effects
                    .iter()
                    .any(|effect| matches!(effect.kind, "state" | "guard"))))
    {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A restatement is a quote, not a sequence: bindings and the tail. Its IR
    // body emits exactly the declarations it carries.
    if let Some(effects) = crate::sequence::sequence_spec(text, &span)
        && effects
            .iter()
            .all(|effect| matches!(effect.kind, "bind" | "return"))
        && effects.iter().any(|effect| effect.kind == "bind")
        && effects.iter().any(|effect| effect.kind == "return")
    {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A sentence that opens with a statement cue is a clause sequence. If the
    // clause grammar declined it, a value law must not reinterpret it: that is
    // how a 100-clause body once synthesized to `true`.
    if opens_statement(text) {
        let clause = crate::sequence::first_unknown_clause(text).unwrap_or_default();
        return Err(format!(
            "the clause sequence is outside the declared grammar: `{clause}`"
        ));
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
    // A loop body block, the delimited form:
    // `` `f` binds `acc` to `0`; for each `i` in `1..=15` [appends `x` to
    // `out` when `i & 1`]; returns `out.join('')`. ``
    if let Some(effects) = loop_block_spec(&lowered, &span) {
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
    // A state mutation sequence: `inserts `v` at the front of `xs`; drops
    // the last `xs` element when `grow` is false`. Only clauses in the four
    // element laws parse, so ordinary prose with `when` cannot match.
    if let Some(effects) = state_effects(&lowered, &span) {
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
                    kind: "guard",
                    subject: ident(&thing),
                    relation: "absent".to_string(),
                    object: "true".to_string(),
                    span: span.clone(),
                },
                Effect {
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
                    kind: "map",
                    subject: ident(&iter),
                    relation: ident(&var),
                    object: expr,
                    span: span.clone(),
                },
                Effect {
                    kind: "reduce",
                    subject: ident(&iter),
                    relation: op,
                    object: "value".to_string(),
                    span,
                },
            ],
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
                    kind: "map",
                    subject: ident(&iter),
                    relation: vars,
                    object: expr,
                    span: span.clone(),
                },
                Effect {
                    kind: "join",
                    subject: ident(&iter),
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
                kind: "map",
                subject: ident(&iter),
                relation: ident(&var),
                object: expr,
                span,
            }],
        });
    }
    // Three stages: `keeps the xs when x > 0 and maps each x to x * 2 and
    // returns the sum of them`. The anaphor `them` is the intermediate set.
    if let Some((iter, relation, threshold, var, expr, op)) = filter_map_reduce(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    kind: "filter",
                    subject: ident(&iter),
                    relation,
                    object: literal_or_ident(&threshold),
                    span: span.clone(),
                },
                Effect {
                    kind: "map",
                    subject: ident(&iter),
                    relation: ident(&var),
                    object: expr,
                    span: span.clone(),
                },
                Effect {
                    kind: "reduce",
                    subject: ident(&iter),
                    relation: op,
                    object: "value".to_string(),
                    span,
                },
            ],
        });
    }
    // A filter then a map: `keeps the xs when x > 0 and maps each x to x * 2`.
    if let Some((iter, relation, threshold, var, expr)) = filter_map(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    kind: "filter",
                    subject: ident(&iter),
                    relation,
                    object: literal_or_ident(&threshold),
                    span: span.clone(),
                },
                Effect {
                    kind: "map",
                    subject: ident(&iter),
                    relation: ident(&var),
                    object: expr,
                    span,
                },
            ],
        });
    }
    // A filter then a reduction: `keeps the xs when x > 0 and returns the
    // sum of them`. The anaphor `them` is the filtered set; the two effects
    // compose in order.
    if let Some((iter, relation, threshold, op)) = filter_reduce(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![
                Effect {
                    kind: "filter",
                    subject: ident(&iter),
                    relation,
                    object: literal_or_ident(&threshold),
                    span: span.clone(),
                },
                Effect {
                    kind: "reduce",
                    subject: ident(&iter),
                    relation: op,
                    object: "value".to_string(),
                    span,
                },
            ],
        });
    }
    // A filter: `keeps the xs when x > 0`.
    if let Some((iter, relation, threshold)) = filter_clause(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                kind: "filter",
                subject: ident(&iter),
                relation,
                object: literal_or_ident(&threshold),
                span,
            }],
        });
    }
    // A binding and a return, the form code→prose emits for a let tail:
    // `` `file_stem` binds `name` to `file_name(file)` and returns …. ``
    if let Some((name, steps, value)) = bind_return(text) {
        let mut effects: Vec<Effect> = steps
            .into_iter()
            .map(|(var, expr)| Effect {
                kind: "bind",
                // The declaration label is data: `mut chars` and
                // `words: Vec<&str>` must survive, so the projection can
                // refuse a binding it cannot reproduce.
                subject: var,
                relation: expr,
                object: "let".to_string(),
                span: span.clone(),
            })
            .collect();
        if let Some(value) = value {
            effects.push(Effect {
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
    if let Some((name, acc, iter, var, value, op, tail, fallible, identity_text)) = fold_spec(text)
    {
        let identity = !fallible && value.trim_start_matches('*').trim() == var;
        let mut effects = vec![Effect {
            kind: "bind",
            subject: ident(&acc),
            // The sentence states the identity: `0` for a sum, `1` for a
            // product, `""` for a string concatenation.
            relation: identity_text.clone(),
            object: "let".to_string(),
            span: span.clone(),
        }];
        if identity {
            effects.push(Effect {
                kind: "fold",
                subject: ident(&var),
                relation: ident(&iter),
                object: op,
                span: span.clone(),
            });
        } else {
            // A computed element is the same loop with a map: the reduce
            // owns the collection, the map names the element.
            effects.push(Effect {
                kind: "map_ref",
                subject: iter.clone(),
                relation: ident(&var),
                object: value,
                span: span.clone(),
            });
            effects.push(Effect {
                kind: "reduce",
                subject: iter,
                relation: if fallible { format!("{op}_result") } else { op },
                // The identity travels with the reduction: 0, 1, or an empty
                // string literal for a concatenation.
                object: identity_text.clone(),
                span: span.clone(),
            });
        }
        // A tail over the accumulator is the loop's continuation, not its
        // identity; only a tail that names something else is recorded. A
        // fallible fold's `Ok(…?)` is the reduction's own writer.
        if tail != acc && !(fallible && tail == format!("Ok({acc})")) {
            effects.push(Effect {
                kind: "return",
                subject: ident(&name),
                relation: tail,
                object: "then".to_string(),
                span,
            });
        }
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects,
        });
    }
    // A binary arithmetic return: `returns a + b`.
    if let Some((left, op, right)) = binary_return(&lowered) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
                kind: "compute",
                subject: operand(&left),
                relation: op.to_string(),
                object: operand(&right),
                span,
            }],
        });
    }
    // A reduction: `returns the product of xs`.
    if let Some((_name, op, iter)) = reduction(text) {
        return Ok(Spec {
            claim: lowered.trim().to_string(),
            effects: vec![Effect {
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
    if let Some(dispatch) = dispatch(text)
        && dispatch
            .arms
            .iter()
            .all(|(_, value)| literal_kind(value).is_some())
        && literal_kind(&dispatch.default).is_some()
    {
        let mut effects = vec![Effect {
            kind: "name",
            subject: dispatch.name,
            relation: "fn".to_string(),
            object: String::new(),
            span: span.clone(),
        }];
        for (key, value) in dispatch.arms {
            effects.push(Effect {
                kind: "case",
                subject: key,
                relation: dispatch.scrutinee.clone(),
                object: value,
                span: span.clone(),
            });
        }
        effects.push(Effect {
            kind: "default",
            subject: dispatch.scrutinee,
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
    if let Some((slot, then, predicate, otherwise)) = string_return(text) {
        return Ok(Spec {
            claim: text.trim().to_string(),
            effects: vec![
                Effect {
                    kind: "guard",
                    subject: slot,
                    relation: "str_cond".to_string(),
                    object: predicate,
                    span: span.clone(),
                },
                Effect {
                    kind: "return",
                    subject: ident(name_of(text)),
                    relation: then,
                    object: "then".to_string(),
                    span: span.clone(),
                },
                Effect {
                    kind: "return",
                    subject: ident(name_of(text)),
                    relation: otherwise,
                    object: "otherwise".to_string(),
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
            .map(|(key, value, after)| Effect {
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
                kind: if after.is_some() {
                    "if_default_block"
                } else {
                    default
                },
                subject: String::new(),
                relation: after.unwrap_or_else(|| "otherwise".to_string()),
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
                    kind: "if_value",
                    subject: condition,
                    relation: String::new(),
                    object: then,
                    span: span.clone(),
                },
                Effect {
                    kind: "if_default",
                    subject: String::new(),
                    relation: "otherwise".to_string(),
                    object: otherwise,
                    span,
                },
            ],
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
                kind: "guard",
                subject: ident(&thing),
                relation: "absent".to_string(),
                object: "true".to_string(),
                span: span.clone(),
            });
        } else {
            let guard = state_condition(clause)
                .or_else(|| condition(clause))
                .or_else(|| low_high(clause));
            if let Some((subject, relation, object)) = guard {
                effects.push(Effect {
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
    let is_program = clause_separator_outside_fences(text) || text.contains(" returns ");
    if effects.is_empty()
        && !is_program
        && let Some((subject, relation, object)) = predicate_frame(&lowered)
    {
        effects.push(Effect {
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
    if target != fenced(acc)? {
        return None;
    }
    let mut effects = vec![
        Effect {
            kind: "bind",
            subject: fenced(acc)?,
            relation: fenced(init)?,
            object: "let".to_string(),
            span: span.clone(),
        },
        Effect {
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
    effects.push(Effect {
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
            kind: "bind",
            subject: acc,
            relation: init,
            object: "let".to_string(),
            span: span.clone(),
        },
        Effect {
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
                kind: "bind",
                subject: fenced(decl)?,
                relation: fenced(value)?,
                object: "let".to_string(),
                span: span.clone(),
            });
            continue;
        }
        let append = clause.strip_prefix("appends ")?;
        let (value, rest) = append.split_once(" to ")?;
        let (target, guard) = match rest.split_once(" when ") {
            Some((target, guard)) => (target, Some(fenced(guard)?)),
            None => (rest, None),
        };
        if let Some(guard) = guard {
            effects.push(Effect {
                kind: "guard",
                subject: guard,
                relation: "holds".to_string(),
                object: "true".to_string(),
                span: span.clone(),
            });
        }
        effects.push(Effect {
            kind: "state",
            subject: fenced(target)?,
            relation: "append".to_string(),
            object: fenced(value)?,
            span: span.clone(),
        });
    }
    effects.push(Effect {
        kind: "endloop",
        subject: String::new(),
        relation: String::new(),
        object: String::new(),
        span: span.clone(),
    });
    effects.push(Effect {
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

/// A fenced span, trimmed of the fence and sentence punctuation.
fn fenced(text: &str) -> Option<String> {
    // The sentence's `.` sits outside the closing fence.
    let text = text.trim().trim_end_matches(['.', ',', ';']).trim();
    let inner = text.trim_matches('`');
    let inner = inner.trim();
    (!inner.is_empty()).then(|| inner.to_string())
}

/// A guard chain, projected arm by arm.
fn guard_arm_effects(lowered: &str, span: &Span) -> Option<Vec<Effect>> {
    // The owner may be fenced or a bare one-character name.
    let rest = strip_owner(lowered.trim());
    let (head, otherwise) = rest.split_once(" otherwise ")?;
    let otherwise = quoted_or_plain(otherwise.trim())?;
    if !return_term(&otherwise) {
        return None;
    }
    let mut effects = Vec::new();
    let arms = head.trim_start().strip_prefix("returns ")?;
    for arm in arms.split(" returns ") {
        let (outcome, condition) = arm.trim().split_once(" when ")?;
        let condition = quoted_or_plain(condition.trim())?;
        let outcome = quoted_or_plain(outcome.trim())?;
        if !closed_comparison(&condition) || !return_term(&outcome) {
            return None;
        }
        effects.push(Effect {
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
    matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") && scalar(left) && scalar(right)
}

/// A parameter name or an integer literal.
fn scalar(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A returned expression: an identifier, a literal, or one binary term.
fn return_term(text: &str) -> bool {
    if scalar(text) {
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
            let (subject, relation) = guard_effect(condition)?;
            effects.push(Effect {
                kind: "guard",
                subject,
                relation,
                object: "true".to_string(),
                span: span.clone(),
            });
        }
        effects.push(Effect {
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
    if !plain_ident(collection) || (!value.is_empty() && !plain_ident(value)) {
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

fn plain_ident(text: &str) -> bool {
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
    let lowered = text.trim().to_lowercase();
    // The cue is matched lowercased; the identifier keeps the request's
    // case (`sumOf` is not `sumof`).
    let (name, clause) = request_parts(&lowered, text.trim())?;
    let mechanism = imperative_mechanism(clause);
    let spec = project_prose(label, &mechanism)?;
    Ok((name, spec))
}

fn request_parts<'a>(lowered: &'a str, source: &'a str) -> Result<(String, &'a str), String> {
    const PREFIXES: [&str; 5] = [
        "add a function ",
        "create a function ",
        "write a function ",
        "implement a function ",
        "make a function ",
    ];
    let (prefix, rest) = PREFIXES
        .iter()
        .find_map(|prefix| lowered.strip_prefix(prefix).map(|rest| (*prefix, rest)))
        .ok_or("not a function request")?;
    let offset = prefix.len();
    if let Some(rest) = rest.strip_prefix("named ") {
        let (name, clause) = rest
            .split_once(" that ")
            .ok_or("a named request needs `that`")?;
        let start = offset + "named ".len();
        let name = source.get(start..start + name.len()).unwrap_or(name).trim();
        return Ok((clean_name(name)?, clause));
    }
    if let Some(clause) = rest.strip_prefix("that ") {
        return Ok((String::new(), clause));
    }
    let (name, clause) = rest
        .split_once(" that ")
        .ok_or("a function request needs `that`")?;
    let name = source
        .get(offset..offset + name.len())
        .unwrap_or(name)
        .trim();
    Ok((clean_name(name)?, clause))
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
    /// (condition, value, statements before the value)
    arms: Vec<(String, String, Option<String>)>,
    /// (value, statements before the value)
    default: Option<(String, Option<String>)>,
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
    if !crate::code_source::is_expression(value) {
        return None;
    }
    Some((value.to_string(), after))
}

fn expression_chain(text: &str) -> Option<ExpressionChain> {
    let at = text.find(" returns ")?;
    let rest = text[at + " returns ".len()..]
        .trim()
        .trim_end_matches('.')
        .trim();
    // Arms are separated by '; ' or, when the sentence has no semicolon, by a
    // comma outside a span: `returns A when C, B when D, otherwise E`.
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
            match last.trim().strip_prefix("otherwise ") {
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
        let clause = clause
            .trim()
            .strip_prefix("returns ")
            .unwrap_or(clause)
            .trim();
        let (value, rest) = clause.split_once(" when ")?;
        let value = value.trim().trim_matches('`').trim();
        if !crate::code_source::is_expression(value) {
            return None;
        }
        let rest = rest.trim();
        if let Some((subject, key)) = rest.split_once(" is ") {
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
            arms.push((key.to_string(), value.to_string(), None));
        } else {
            if pattern == Some(true) {
                return None;
            }
            pattern = Some(false);
            // `returns V when C after S1; S2`: the arm runs statements before
            // its value.
            let (condition, after) = match crate::prose::split_outside_fences(rest, " after ") {
                Some((condition, statements)) => (
                    condition.trim().trim_matches('`').trim(),
                    Some(statements.trim().trim_matches('`').trim().to_string()),
                ),
                None => (rest.trim_matches('`').trim(), None),
            };
            if condition.contains('|') || !crate::code_source::is_expression(condition) {
                return None;
            }
            arms.push((condition.to_string(), value.to_string(), after));
        }
    }
    Some(ExpressionChain {
        pattern: pattern?,
        slot,
        arms,
        default,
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
fn pattern_shaped(slot: &str, key: &str) -> bool {
    let slot_ok = crate::code_source::is_expression(slot);
    let key_ok = key == "_"
        || key.contains("::")
        || key.starts_with(['(', '"', '\'', '['])
        || key.chars().next().is_some_and(|ch| ch.is_ascii_uppercase());
    slot_ok && key_ok
}

fn return_conditional(lowered: &str) -> Option<(String, String, String, String)> {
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
    let (condition, otherwise) = after.split_once(" otherwise ")?;
    // A request ends with the target file: `otherwise -1 to src/lib.rs`.
    let otherwise = otherwise.split(" to ").next().unwrap_or(otherwise);
    let clean = |text: &str| {
        text.trim()
            .trim_matches(['`', '"', '\''])
            .trim()
            .to_string()
    };
    Some((name, clean(then), clean(condition), clean(otherwise)))
}

/// `keeps the xs when x > 0 and maps each x to x * 2`: filter then map over
/// the same set, with no reduction. The three-stage form is not this law.
fn filter_map(lowered: &str) -> Option<(String, String, String, String, String)> {
    let (filter_text, map_text) = lowered.split_once(" and maps each ")?;
    if map_text.contains(" and returns ") {
        return None;
    }
    let (iter, relation, threshold) = filter_clause(filter_text)?;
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
    Some((iter, relation, threshold, var.to_string(), expr.to_string()))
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
fn join_separator(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.').trim();
    if text.starts_with('`') {
        return Some(unfence_span(text));
    }
    let phrase = text
        .strip_prefix("a ")
        .or_else(|| text.strip_prefix("an "))
        .unwrap_or(text)
        .trim();
    let value = match phrase {
        "line break" | "newline" | "new line" => "newline",
        "comma" => "comma",
        "space" => "space",
        "empty string" | "nothing" => "empty",
        _ => return None,
    };
    Some(value.to_string())
}

/// Strip the outer backtick run, keeping any backticks inside the span.
fn unfence_span(text: &str) -> String {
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

fn filter_map_reduce(text: &str) -> Option<(String, String, String, String, String, String)> {
    let lowered = strip_owner(text);
    let (left, right) = lowered.split_once(" and returns ")?;
    let (filter_text, map_text) = left.split_once(" and maps each ")?;
    let (iter, relation, threshold) = filter_clause(filter_text)?;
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
    Some((iter, relation, threshold, var, expr, op.to_string()))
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
    let var = var.trim().trim_matches('`').trim();
    let iter = iter.trim().trim_matches('`').trim();
    let expr = expr.trim().trim_matches('`').trim();
    if var.is_empty() || iter.is_empty() || expr.is_empty() {
        return None;
    }
    Some((unfence(iter), unfence(var), unfence(expr)))
}

/// `keeps the xs when x > 0` / `keeps the xs when x < 10`.
/// `keeps the xs when x > 0 and returns the sum of them`: a filter and a
/// reduction of the filtered set. The anaphor is only `them`/`it`/`the values`/
/// `the results`; another noun is a different set and refuses.
fn filter_reduce(text: &str) -> Option<(String, String, String, String)> {
    let lowered = strip_owner(text);
    let (left, right) = lowered.split_once(" and returns ")?;
    let (iter, relation, threshold) = filter_clause(left)?;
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
    Some((iter, relation, threshold, op.to_string()))
}

/// A code→prose sentence starts with its subject in backticks
/// (`` `positives` keeps … ``); a request starts at the verb.
fn unfence(text: &str) -> String {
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
    let name = &after[..close];
    if name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        after[close + 1..].trim_start()
    } else {
        text
    }
}

fn filter_clause(lowered: &str) -> Option<(String, String, String)> {
    let lowered = strip_owner(lowered);
    let rest = lowered
        .strip_prefix("keeps ")
        .or_else(|| lowered.strip_prefix("keep "))?;
    let rest = rest.strip_prefix("the ").unwrap_or(rest);
    let (iter, condition_text) = rest.split_once(" when ")?;
    // A request ends with the target file.
    let condition_text = condition_text
        .split(" to ")
        .next()
        .unwrap_or(condition_text);
    let (subject, relation, object) = condition(&unfence(condition_text))?;
    if subject.trim().is_empty() || !matches!(relation.as_str(), "lt" | "gt") {
        return None;
    }
    Some((unfence(iter.trim()), relation, unfence(&object)))
}

/// `returns the product of xs` / `sum` / `largest` / `smallest` / `count`.
/// `returns `<callee>(<args>)`.` with one balanced call. A conditional or a
/// The leading name of an observed sentence: `` `copula` returns … ``.
fn name_of(text: &str) -> &str {
    let head = text.split(" returns ").next().unwrap_or("").trim();
    head.trim_matches('`').trim()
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
    let guard = |subject: String, relation: String, object: String| Effect {
        kind: "guard",
        subject,
        relation,
        object,
        span: span.clone(),
    };
    let returns = |subject: String| {
        vec![
            Effect {
                kind: "return",
                subject: subject.clone(),
                relation: then.clone(),
                object: "then".to_string(),
                span: span.clone(),
            },
            Effect {
                kind: "return",
                subject,
                relation: otherwise.clone(),
                object: "otherwise".to_string(),
                span: span.clone(),
            },
        ]
    };
    if let Some((subject, relation, object)) = condition(condition_text) {
        let mut effects = vec![guard(ident(&subject), relation, literal_or_ident(&object))];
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
    let mut effects = vec![guard(slot, "str_cond".to_string(), predicate)];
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
    literal_kind(&default)?;
    let mut scrutinee: Option<String> = None;
    let mut arms = Vec::new();
    for clause in arms_text {
        // The first clause follows the shared `returns` of the sentence.
        let clause = clause.trim();
        let clause = clause.strip_prefix("returns ").unwrap_or(clause).trim();
        let (value, rest) = clause.split_once(" when ")?;
        let (subject, key) = rest
            .split_once(" is ")
            .or_else(|| rest.split_once(" == "))?;
        let value = value.trim().trim_matches('`').trim().to_string();
        let subject = subject.trim().trim_matches('`').trim().to_string();
        let key = key.trim().trim_matches('`').trim().to_string();
        if literal_kind(&key).is_none() || literal_kind(&value).is_none() {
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
}

/// The primitive kind of a ground literal.
fn literal_kind(text: &str) -> Option<&'static str> {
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
fn type_kind(ty: &str) -> Option<&'static str> {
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
    let (left, op, right) = match tokens.as_slice() {
        [left, "divided", "by", right, ..] => (*left, "/", *right),
        [left, op, right, ..] => {
            let op = match *op {
                "+" | "plus" => "+",
                "-" | "minus" => "-",
                "*" | "times" => "*",
                "/" => "/",
                _ => return None,
            };
            (*left, op, *right)
        }
        _ => return None,
    };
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

fn reduction(text: &str) -> Option<(String, String, String)> {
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
    let iter = clean(&rest[of_at + " of ".len()..]);
    // A request ends with the target file.
    let iter = iter
        .split(" to ")
        .next()
        .unwrap_or(&iter)
        .trim()
        .to_string();
    Some((name, op.to_string(), iter))
}

/// The accumulating-loop form: `binds sum to 0; for each x in xs, adds x to
/// sum; returns sum`. Only the plain sum is admitted.
/// A tail that is a closed term over the accumulator alone, or a constant.
fn tail_term(tail: &str, acc: &str) -> bool {
    match crate::term::SpannedTerm::parse(tail) {
        Some(term) => match term.slot() {
            Some(slot) => slot == acc,
            None => term.atoms().is_empty(),
        },
        None => false,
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
);

fn fold_spec(text: &str) -> Option<Fold> {
    let clean = |text: &str| {
        text.trim()
            .trim_end_matches('.')
            .trim()
            .trim_matches(['`', '"', '\''])
            .trim()
            .to_string()
    };
    let parts: Vec<&str> = text.split("; ").collect();
    let parse_clause = |after_in: &str| -> Option<(String, String, String, &'static str)> {
        if let Some(comma) = after_in.find(", adds ") {
            let after = after_in.get(comma + ", adds ".len()..)?;
            let to = after.to_lowercase().find(" to ")?;
            return Some((
                clean(&after_in[..comma]),
                clean(&after[..to]),
                clean(&after[to + " to ".len()..]),
                "sum",
            ));
        }
        let comma = after_in.find(", multiplies ")?;
        let after = after_in.get(comma + ", multiplies ".len()..)?;
        let by = after.to_lowercase().find(" by ")?;
        Some((
            clean(&after_in[..comma]),
            clean(&after[by + " by ".len()..]),
            clean(&after[..by])
                .trim_start_matches("multiplies ")
                .trim()
                .to_string(),
            "product",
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
    // A declaration label (`mut sum`, `sum: i64`) names the same slot.
    let acc = clean(&rest[..to]);
    let acc = acc
        .trim_start_matches("mut ")
        .split(':')
        .next()
        .unwrap_or(&acc)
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
    let (iter, value, target, op) = parse_clause(after_in)?;
    let tail = clean(parts[2].strip_prefix("returns ")?);
    // An index fold (`for i in 0..xs.length { acc += xs[i] }`) is the same
    // reduction over `xs`: the whole range visits every element once.
    let (iter, indexed) = match index_range(&iter, &var, &value) {
        Some(collection) => (collection, true),
        None => (iter, false),
    };
    let identity = if op == "product" { "1" } else { "0" };
    // `"" + x` is the same law as `0 + x`: one identity per operation.
    if target != acc || init != identity && !(op == "sum" && string_identity && init.is_empty()) {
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
    let identity = !fallible && (indexed || element.trim_start_matches('*').trim() == var);
    // A fallible fold returns `Ok(total)`: the writer's `Ok(…?)` is the
    // function's tail. An infallible fold returns the accumulator itself.
    let tail_ok = fallible && tail == format!("Ok({acc})");
    // A fallible element belongs to a function that returns a Result: the
    // tail must be `Ok(acc)`, or the sentence is not this law.
    if fallible && !tail_ok {
        return None;
    }
    if !identity {
        let names_var = element
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|word| word == var);
        // An element that indexes the loop variable is an index loop; only a
        // whole range (`0..`) is the collection, and that path is above.
        let indexes_var = element.contains(&format!("[{var}]"));
        if !names_var
            || indexes_var
            || !crate::code_source::is_expression(&element)
            || (tail != acc && !tail_ok)
        {
            return None;
        }
    }
    let value = if indexed { var.clone() } else { element };
    // The tail is the accumulator itself, `Ok(acc)` for a fallible fold, or a
    // closed term over it (`sum * 2`): a loop that computes a value and then
    // transforms it.
    if !tail_ok && tail != acc && !tail_term(&tail, &acc) {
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
    ))
}

/// `` `name` binds `x` to `<expr>` and returns `<expr>` ``. The expressions are
/// kept verbatim: the spec carries a call, it does not invent one.
/// `returns ``X``.` with no clause cue: a single code-shaped value.
fn quoted_return(text: &str) -> Option<String> {
    let text = text.trim();
    let rest = text
        .strip_prefix('`')
        .and_then(|after| after.find('`').map(|close| after[close + 1..].trim_start()))
        .unwrap_or(text);
    let value = rest.strip_prefix("returns ")?;
    let value = unfence(value);
    // A cue inside a string literal is data: a match whose arms say when is
    // still one value.
    let mask = crate::code_source::code_mask(&value);
    let cue = |needle: &str| {
        value
            .match_indices(needle)
            .any(|(at, _)| mask.get(at).copied().unwrap_or(false))
    };
    if cue(" when ") || cue(" otherwise ") || cue(" for each ") {
        return None;
    }
    // A flattened line continuation (`\` before whitespace) is not valid
    // code; quoting it would emit a body the compiler rejects.
    if value.contains("\\ ") || value.ends_with('\\') {
        return None;
    }
    crate::code_source::is_expression(&value).then_some(value)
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
        text.trim()
            .trim_end_matches('.')
            .trim()
            .trim_matches(['`', '"', '\'', ',', ';'])
            .trim()
            .to_string()
    };
    let name = clean(&text[..at]);
    let rest = &text[at + " binds ".len()..];
    // Every binding before the tail, not just the first: a value never spans
    // another ` binds ` clause.
    // A unit body ends at its bindings: no tail, no return.
    let (defs, tail) = match rest.rsplit_once(" and returns ") {
        Some((defs, tail)) => (defs, Some(tail)),
        // A unit body is one clause; a longer sentence belongs to its own law.
        None if !text.contains("; ") && !text.contains(" returns ") => (rest, None),
        None => return None,
    };
    let mut steps = Vec::new();
    for part in defs.split(" binds ") {
        let (var, expr) = part.split_once(" to ")?;
        let var = clean(var);
        let expr = clean(expr);
        // A control value (`if c { a } else { b }`) has its own sentence; a
        // plain binding must not swallow it. The declaration must be a name
        // (optionally `mut`, optionally typed): a `then use …` clause is not.
        let label = var
            .trim_start_matches("mut ")
            .split(':')
            .next()
            .unwrap_or(&var)
            .trim()
            .to_string();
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

/// A request -> checked function and its prose explanation. The requested name
/// wins; the synthesized name is the fallback.
pub fn request_loop(text: &str) -> Result<(Generated, Spec, String), String> {
    let (requested, spec) = project_request("request", text)?;
    let mut generated = synth(&spec)?;
    let name = if requested.is_empty() {
        generated.name.clone()
    } else {
        requested
    };
    if name != generated.name {
        generated.source = generated.source.replace(&generated.name, &name);
        generated.name = name;
    }
    let explanation = render_prose(&spec)?;
    Ok((generated, spec, explanation))
}

/// One declared update: the new function source and the byte range of the old
/// one. The caller splices; the engine does no file I/O.
#[derive(Debug, Clone)]
pub struct Update {
    pub name: String,
    pub range: (usize, usize),
    pub source: String,
    /// The derived test module; `change` splices it, `refactor` does not.
    pub test: String,
    pub body: String,
}

/// `update function <name> in <file> to <mechanism>`. The mechanism must be
/// declared; the prose's parameter is bound to the signature's first parameter.
pub fn update_request(text: &str, source: &str) -> Result<Update, String> {
    let lower = text.trim().to_lowercase();
    let rest = lower
        .strip_prefix("update function ")
        .ok_or("not an update request; `update function <name> in <file> to <mechanism>`")?;
    let (name, rest) = rest
        .split_once(" in ")
        .ok_or("an update needs `in <file>`")?;
    let (_file, mechanism) = rest
        .split_once(" to ")
        .ok_or("an update needs `to <mechanism>`")?;
    let name = name.trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(format!("`{name}` is not a function name"));
    }
    let (line_start, header) =
        function_at(source, name).ok_or_else(|| format!("no function `{name}` in the file"))?;
    if source[line_start..].starts_with([' ', '\t']) {
        return Err("an update mutates a top-level function only".to_string());
    }
    let open = source[line_start..]
        .find('{')
        .map(|offset| line_start + offset)
        .ok_or("the function has no body")?;
    let close = matching_brace(source, open).ok_or("the function body is not closed")?;
    let param = first_param(&header).ok_or("the function needs one parameter")?;
    let mechanism = normalize_mechanism(mechanism);
    let mut spec = project_prose("update", &mechanism)?;
    bind_parameter(&mut spec, &param);
    let made = synth_with(&spec, Some(&header))?;
    let (source, test) = split_test(&made.source);
    Ok(Update {
        name: name.to_string(),
        range: (line_start, close + 1),
        source,
        test,
        body: made.body,
    })
}

fn split_test(source: &str) -> (String, String) {
    match source.find("\n#[cfg(test)]\nmod ") {
        Some(at) => (source[..at].to_string(), source[at..].to_string()),
        None => (source.to_string(), String::new()),
    }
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
pub(crate) fn request_spec(request: &str) -> Result<(String, Spec), String> {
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

pub(crate) fn normalize_mechanism(text: &str) -> String {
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

fn function_at(source: &str, name: &str) -> Option<(usize, String)> {
    let needle = format!("fn {name}(");
    let at = source.find(&needle)?;
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let header = declared_signature(&source[line_start..])?;
    Some((line_start, header))
}

fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// `(name, first parameter, return type)` from a declared header.
/// The Rust emitter for a shared synthesis body.
fn synth_rust_body(
    body: &crate::synth_body::Body,
    signature: Option<&str>,
) -> Result<Generated, String> {
    use crate::synth_body::{Body, Reduction};
    match body {
        Body::Quantify {
            any,
            pattern,
            iter,
            condition,
        } => {
            let signature = signature
                .ok_or("a quantified body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let verb = if *any { "any" } else { "all" };
            let body = format!("{iter}.iter().{verb}(|{pattern}| {condition})");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Quote { value } => {
            let signature =
                signature.ok_or("a quoted value needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            Ok(Generated {
                source: function_source(signature, value),
                name,
                body: value.clone(),
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Sequence { stmts, tail } => {
            let signature =
                signature.ok_or("a statement body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            // A function that declares no return type returns `()`: its final
            // expression is a statement, and the source writes the semicolon.
            let unit = !signature.contains("->");
            let mut text = rust_sequence(stmts, 0)?;
            if let Some(tail) = tail {
                text.push_str(tail);
                if unit && !tail.trim_end().ends_with([';', '}']) {
                    text.push(';');
                }
            } else {
                text = text.trim_end().to_string();
            }
            Ok(Generated {
                source: function_source(signature, &text),
                name,
                body: text,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        // The loop continuation's tail is the source language's code; only
        // that language's adapter may emit it.
        Body::LoopThen { .. } => Err(
            "a loop continuation has a quoted tail; the Rust emitter is not declared".to_string(),
        ),
        Body::Restate { steps, tail } => {
            let signature =
                signature.ok_or("a binding body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let mut body = String::new();
            for (binding, value) in steps {
                body.push_str(&format!("let {binding} = {value};\n"));
            }
            body.push_str(tail);
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Guards { arms, otherwise } => {
            let signature =
                signature.ok_or("a guard chain needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let ret = signature
                .rsplit_once("->")
                .map(|(_, ret)| ret.trim().to_string())
                .ok_or("a guard chain needs an integer or boolean return type")?;
            let boolean_chain = arms
                .iter()
                .map(|(_, outcome)| outcome.trim())
                .chain(std::iter::once(otherwise.trim()))
                .all(|outcome| matches!(outcome, "true" | "false"));
            // A chain whose outcomes are quoted spans is a span projection: the
            // declared return type is the signature's, and the compiler checks
            // it. Only a literal chain goes through the integer/bool law below.
            let literal_chain = arms
                .iter()
                .map(|(_, outcome)| outcome.trim())
                .chain(std::iter::once(otherwise.trim()))
                .all(|outcome| {
                    outcome.parse::<i64>().is_ok() || matches!(outcome, "true" | "false")
                });
            if !literal_chain && !integer_type(&ret) && ret != "bool" {
                let mut body = String::new();
                for (condition, outcome) in arms {
                    body.push_str(&format!(
                        "if {condition} {{
        return {outcome};
    }}
    "
                    ));
                }
                body.push_str(otherwise.trim());
                return Ok(Generated {
                    source: function_source(signature, &body),
                    name,
                    body,
                    params: Vec::new(),
                    sample: Vec::new(),
                    expected: false,
                });
            }
            if !integer_type(&ret) && !(ret == "bool" && boolean_chain) {
                return Err(format!(
                    "a guard chain returns `{ret}`, not an integer type or `bool`"
                ));
            }
            let declared = declared_params(signature);
            for (condition, outcome) in arms
                .iter()
                .map(|(condition, outcome)| (condition, outcome))
                .chain(std::iter::once((&String::new(), otherwise)))
            {
                for token in condition
                    .split_whitespace()
                    .chain(outcome.split_whitespace())
                {
                    let token =
                        token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
                    if token.is_empty()
                        || token.chars().all(|ch| ch.is_ascii_digit())
                        || matches!(token, "true" | "false")
                    {
                        continue;
                    }
                    if !declared.iter().any(|param| param == token) {
                        return Err(format!(
                            "the chain uses `{token}`, which the signature does not declare"
                        ));
                    }
                }
            }
            let mut body = String::new();
            for (at, (condition, outcome)) in arms.iter().enumerate() {
                let outcome = chain_outcome_text(outcome)?;
                let branch = if at == 0 { "if" } else { "} else if" };
                body.push_str(&format!("{branch} {condition} {{\n    {outcome}\n"));
            }
            let otherwise = chain_outcome_text(otherwise)?;
            body.push_str(&format!("}} else {{\n    {otherwise}\n}}"));
            let mut source = function_source(signature, &body);
            if let Some(test) = derived_chain_test(&name, arms, &otherwise, &declared) {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: declared,
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::State(steps) => {
            let signature =
                signature.ok_or("a state body needs the declared signature of the function")?;
            if signature
                .rsplit_once("->")
                .is_some_and(|(_, ret)| ret.trim() != "()")
            {
                return Err("a state body returns nothing".to_string());
            }
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let mut lines = Vec::new();
            for step in steps {
                let call = match step.relation {
                    crate::synth_body::StateRelation::InsertFront => {
                        format!("{}.insert(0, {});", step.collection, step.value)
                    }
                    crate::synth_body::StateRelation::Append => {
                        format!("{}.push({});", step.collection, step.value)
                    }
                    crate::synth_body::StateRelation::DropLast => {
                        format!("{}.pop();", step.collection)
                    }
                    crate::synth_body::StateRelation::DropFirst => {
                        format!("{}.remove(0);", step.collection)
                    }
                    crate::synth_body::StateRelation::Set => {
                        format!("{} = {};", step.collection, step.value)
                    }
                    crate::synth_body::StateRelation::AppendText => {
                        format!("{}.push({});", step.collection, step.value)
                    }
                };
                match &step.guard {
                    Some(guard) => {
                        let condition = if guard.negated {
                            format!("!{}", guard.subject)
                        } else {
                            guard.subject.clone()
                        };
                        lines.push(format!("if {condition} {{\n    {call}\n}}"));
                    }
                    None => lines.push(call),
                }
            }
            let body = lines.join("\n");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Compute { left, op, right } => {
            let sides = [left.clone(), right.clone()];
            let identifiers: Vec<String> = sides
                .iter()
                .filter(|side| is_identifier(side))
                .cloned()
                .collect();
            let (signature_text, name, declared) = match signature {
                Some(signature) => {
                    let (name, declared, ret) = match identifiers.len() {
                        1 => {
                            let (name, param, ret) = signature_parts(signature).ok_or(
                                "the signature has no function name, parameter, and return",
                            )?;
                            (name, vec![param], ret)
                        }
                        2 => {
                            let (name, params, ret) = signature_two_params(signature).ok_or(
                                "the signature needs a name, two parameters, and a return",
                            )?;
                            (name, params, ret)
                        }
                        _ => {
                            return Err(
                                "a compute needs one or two declared parameters".to_string()
                            );
                        }
                    };
                    if ret != "i64" {
                        return Err(format!("the signature returns `{ret}`, not `i64`"));
                    }
                    (signature.to_string(), name, declared)
                }
                None => {
                    let signature_text = match identifiers.as_slice() {
                        [param] => format!("pub fn computed({param}: i64) -> i64"),
                        [first, second] => {
                            format!("pub fn computed({first}: i64, {second}: i64) -> i64")
                        }
                        _ => {
                            return Err(
                                "a compute needs one or two declared parameters".to_string()
                            );
                        }
                    };
                    (signature_text, "computed".to_string(), identifiers.clone())
                }
            };
            // The declared signature binds the prose slots positionally:
            // `a + b` with `(x, y)` is `x + y`.
            let mapped = |side: &str| -> String {
                identifiers
                    .iter()
                    .position(|identifier| identifier == side)
                    .and_then(|at| declared.get(at))
                    .cloned()
                    .unwrap_or_else(|| side.to_string())
            };
            let term = crate::term::SpannedTerm::parse(&format!(
                "{} {op} {}",
                mapped(left),
                mapped(right)
            ))
            .ok_or("a compute body must be a closed term")?;
            let body = term.emit_rust();
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            let test = match declared.as_slice() {
                [param] => derived_unary_test(&name, param, &body),
                [first, second] => derived_binary_test(&name, first, second, &body),
                _ => None,
            };
            if let Some(test) = test {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: declared,
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Transform(transform) => {
            // The element type is the signature's: a map is a projection, not
            // integer arithmetic. A primitive element is copied; a reference
            // or an owned value is iterated as it is.
            let (signature_text, name, iter, element) = match signature {
                Some(signature) => {
                    let (name, param, ret) = signature_parts(signature)
                        .ok_or("the signature has no function name, parameter, and return")?;
                    let element = ret
                        .strip_prefix("Vec<")
                        .and_then(|rest| rest.strip_suffix('>'))
                        .ok_or_else(|| format!("the signature returns `{ret}`, not a `Vec`"))?;
                    (
                        signature.to_string(),
                        name,
                        param,
                        element.trim().to_string(),
                    )
                }
                None => {
                    let default = match (transform.filter.is_some(), transform.map.is_some()) {
                        (true, true) => "filtered_mapped",
                        (true, false) => "filtered",
                        _ => "mapped",
                    };
                    (
                        format!(
                            "pub fn {default}({}: &[i64]) -> Vec<i64>",
                            transform.collection
                        ),
                        default.to_string(),
                        transform.collection.clone(),
                        "i64".to_string(),
                    )
                }
            };
            let copied = matches!(
                element.as_str(),
                "i64"
                    | "u64"
                    | "u32"
                    | "u16"
                    | "u8"
                    | "i32"
                    | "i16"
                    | "i8"
                    | "usize"
                    | "isize"
                    | "f64"
                    | "f32"
                    | "bool"
                    | "char"
            );
            // The function's declared return type fixes the collection type, so
            // the source writes a plain `.collect()`.
            let body = format!("{}.collect()", rust_chain(transform, copied)?);
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            if let Some(test) = derived_test(&name, &iter, &body, &[&[-1, 2, 3], &[1, 2, 3]]) {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: vec![iter],
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Reduce {
            collection,
            reduction,
            transform,
            ..
        } => {
            let expected = match reduction {
                Reduction::Count => "usize",
                _ => "i64",
            };
            let (signature_text, name, iter) = match signature {
                Some(signature) => {
                    let (name, param, ret) = signature_parts(signature)
                        .ok_or("the signature has no function name, parameter, and return")?;
                    let returned = if transform.fallible {
                        result_ok(&ret).ok_or_else(|| {
                            format!("a fallible reduction needs a `Result` return, not `{ret}`")
                        })?
                    } else {
                        ret.clone()
                    };
                    if returned != expected {
                        return Err(format!(
                            "the signature returns `{returned}`, not `{expected}`"
                        ));
                    }
                    (signature.to_string(), name, param)
                }
                None => (
                    format!("pub fn reduce({collection}: &[i64]) -> {expected}"),
                    "reduce".to_string(),
                    collection.clone(),
                ),
            };
            let tail = match reduction {
                Reduction::Sum => ".sum()",
                Reduction::Product => ".product()",
                Reduction::Max => ".max().unwrap_or(0)",
                Reduction::Min => ".min().unwrap_or(0)",
                Reduction::Count => ".count()",
            };
            // A fold's map is read through the loop variable's reference (the
            // source iterated `&T`); a request's map is written in values and
            // copies first. An identity reduction copies.
            let copied = !transform.map_ref
                && (!matches!(reduction, Reduction::Count) || transform.filter.is_some());
            // A fallible element sums into a `Result`; the writer unwraps it
            // with `?` inside the function's own `Ok`. The error type is
            // inferred from the return.
            let body = if transform.fallible {
                let chain = rust_chain(transform, false)?;
                let suffix = match reduction {
                    Reduction::Sum => format!(".sum::<Result<{expected}, _>>()"),
                    Reduction::Product => format!(".product::<Result<{expected}, _>>()"),
                    _ => return Err("a fallible reduction is a sum or a product".to_string()),
                };
                format!("Ok({chain}{suffix}?)")
            } else {
                format!("{}{tail}", rust_chain(transform, copied)?)
            };
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            let testable = !transform.fallible
                && transform
                    .collection
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
            if testable
                && let Some(test) = derived_test(&name, &iter, &body, &[&[1, 2, 3], &[2, 3, 4]])
            {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: vec![iter],
                sample: Vec::new(),
                expected: false,
            })
        }
    }
}

/// The `Ok` type of a declared `Result<T, E>` return.
fn result_ok(ret: &str) -> Option<String> {
    let inner = ret.trim().strip_prefix("Result<")?.strip_suffix('>')?;
    let (ok, _) = inner.split_once(',')?;
    let ok = ok.trim();
    (!ok.is_empty()).then(|| ok.to_string())
}

/// The statements of an arm block, split outside a span.
fn split_statements(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = text;
    while let Some((part, tail)) = crate::prose::split_outside_fences(cursor, "; ") {
        out.push(part.trim().to_string());
        cursor = tail;
    }
    out.push(cursor.trim().to_string());
    out.into_iter()
        .filter(|statement| !statement.is_empty())
        .collect()
}

/// `xs.iter()[.copied()][.filter(...)][.map(...)]`.
fn rust_chain(transform: &crate::synth_body::Transform, copied: bool) -> Result<String, String> {
    let mut out =
        if crate::block::place(&transform.collection) && !transform.collection.contains('(') {
            format!("{}.iter()", transform.collection)
        } else {
            transform.collection.clone()
        };
    if copied {
        out.push_str(".copied()");
    }
    if let Some(filter) = &transform.filter {
        let threshold = filter
            .threshold()
            .parse::<i64>()
            .map_err(|_| "a filter threshold must be a literal".to_string())?;
        out.push_str(&format!(
            ".filter(|x| *x {} {threshold})",
            filter.operator()
        ));
    }
    if let Some((param, value)) = &transform.map {
        out.push_str(&format!(".map(|{param}| {value})"));
    }
    Ok(out)
}

/// The Rust spelling of the shared block statements, one level per `indent`.
/// A statement whose body is a block: no trailing `;` is required.
/// `a = a + b` and `a += b` are one statement: the sentence does not carry
/// the spelling, so the writer emits the compound form.
pub(crate) fn compound_update(value: &str) -> Option<String> {
    let value = value.trim_end_matches(';').trim();
    let (left, right) = value.split_once(" = ")?;
    let left = left.trim();
    if left.is_empty() || !crate::block::place(left) {
        return None;
    }
    let rest = right.trim().strip_prefix(left)?.trim_start();
    let (op, tail) = rest.split_once(' ')?;
    let op = match op {
        "+" => "+=",
        "-" => "-=",
        "*" => "*=",
        "/" => "/=",
        "%" => "%=",
        "^" => "^=",
        "&" => "&=",
        "|" => "|=",
        "<<" => "<<=",
        ">>" => ">>=",
        _ => return None,
    };
    let tail = tail.trim();
    if tail.is_empty() {
        return None;
    }
    Some(format!("{left} {op} {tail}"))
}

pub(crate) fn block_statement(text: &str) -> bool {
    let text = text.trim_start();
    let head = [
        "if ", "if(", "match ", "match(", "while ", "while(", "loop", "for ", "for(", "unsafe",
        "else ", "do ",
    ]
    .iter()
    .any(|cue| text.starts_with(cue));
    head && text.trim_end().ends_with('}')
}

fn rust_sequence(stmts: &[crate::block::Stmt], indent: usize) -> Result<String, String> {
    use crate::block::{Expr, Stmt};
    use crate::synth_body::StateRelation;
    let pad = "    ".repeat(indent);
    let inner = "    ".repeat(indent + 1);
    let mut out = String::new();
    let value = |value: &Option<Expr>| -> Result<String, String> {
        match value {
            Some(Expr::Text(text)) => Ok(text.clone()),
            _ => Err("a mutation needs one value".to_string()),
        }
    };
    for stmt in stmts {
        match stmt {
            Stmt::Let {
                decl,
                value: Expr::Text(text),
            } => out.push_str(&format!("{pad}let {decl} = {text};\n")),
            Stmt::Let { .. } => return Err("a sequence binding is a quoted value".to_string()),
            Stmt::Store { value } => {
                // A block statement (`if`, `match`, `loop`, …) is not
                // terminated: a `;` after the brace is a separate empty
                // statement, and the source does not carry one.
                let value = compound_update(value).unwrap_or_else(|| value.clone());
                if block_statement(&value) {
                    out.push_str(&format!("{pad}{value}\n"));
                } else {
                    out.push_str(&format!("{pad}{value};\n"));
                }
            }
            Stmt::Return { value } => {
                if value.trim().is_empty() {
                    out.push_str(&format!("{pad}return;\n"));
                } else {
                    out.push_str(&format!("{pad}return {value};\n"));
                }
            }
            Stmt::Match { scrutinee, arms } => {
                out.push_str(&format!("{pad}match {scrutinee} {{\n"));
                let arm_pad = format!("{pad}    ");
                for (pattern, body) in arms {
                    out.push_str(&format!("{arm_pad}{pattern} => {{\n"));
                    out.push_str(&rust_sequence(body, indent + 2)?);
                    out.push_str(&format!("{arm_pad}}}\n"));
                }
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::ReturnIf { cond, value } => {
                let returned = if value.trim().is_empty() {
                    "return;".to_string()
                } else {
                    format!("return {value};")
                };
                out.push_str(&format!("{pad}if {cond} {{\n{inner}{returned}\n{pad}}}\n"));
            }
            Stmt::Mutate {
                collection,
                op,
                value: mutated,
                guard,
            } => {
                let call = match op {
                    StateRelation::InsertFront => {
                        format!("{collection}.insert(0, {});", value(mutated)?)
                    }
                    StateRelation::Append => format!("{collection}.push({});", value(mutated)?),
                    StateRelation::DropLast => format!("{collection}.pop();"),
                    StateRelation::DropFirst => format!("{collection}.remove(0);"),
                    StateRelation::Set => {
                        let text = format!("{collection} = {}", value(mutated)?);
                        // The sentence carries one form; the writer spells it
                        // the way a person does: `x += v`.
                        let text = compound_update(&text).unwrap_or(text);
                        format!("{text};")
                    }
                    StateRelation::AppendText => format!("{collection}.push({});", value(mutated)?),
                };
                match guard {
                    Some(guard) => {
                        let cond = if guard.negated {
                            format!("!{}", guard.text)
                        } else {
                            guard.text.clone()
                        };
                        out.push_str(&format!("{pad}if {cond} {{\n{inner}{call}\n{pad}}}\n"));
                    }
                    None => out.push_str(&format!("{pad}{call}\n")),
                }
            }
            Stmt::When {
                cond,
                then,
                otherwise,
            } => {
                out.push_str(&format!("{pad}if {cond} {{\n"));
                out.push_str(&rust_sequence(then, indent + 1)?);
                if otherwise.is_empty() {
                    out.push_str(&format!("{pad}}}\n"));
                } else {
                    out.push_str(&format!("{pad}}} else {{\n"));
                    out.push_str(&rust_sequence(otherwise, indent + 1)?);
                    out.push_str(&format!("{pad}}}\n"));
                }
            }
            Stmt::While { cond, body } => {
                out.push_str(&format!("{pad}while {cond} {{\n"));
                out.push_str(&rust_sequence(body, indent + 1)?);
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::Loop {
                pattern,
                iter,
                body,
            } => {
                // No header is the eternal loop.
                if pattern.trim().is_empty() && iter.trim().is_empty() {
                    out.push_str(&format!("{pad}loop {{\n"));
                } else {
                    out.push_str(&format!("{pad}for {pattern} in {iter} {{\n"));
                }
                out.push_str(&rust_sequence(body, indent + 1)?);
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::Fold {
                seed,
                init,
                pattern,
                iter,
                sum,
                value: step,
            } => {
                let op = if *sum { "+=" } else { "*=" };
                out.push_str(&format!(
                    "{pad}let mut {seed} = {init};\n{pad}for {pattern} in {iter} {{\n{inner}{seed} {op} {step};\n{pad}}}\n"
                ));
            }
        }
    }
    Ok(out)
}

/// A function from its signature and a body whose lines carry their own
/// relative indentation; the body is indented one level inside the braces.
fn function_source(signature: &str, body: &str) -> String {
    let indented = body
        .lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("    {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{signature} {{\n{indented}\n}}\n")
}

/// An outcome expression: a boolean literal, or a closed term.
fn chain_outcome_text(text: &str) -> Result<String, String> {
    let text = text.trim();
    if matches!(text, "true" | "false") {
        return Ok(text.to_string());
    }
    crate::term::SpannedTerm::parse(text)
        .map(|term| term.emit_rust())
        .ok_or_else(|| "a guard outcome must be a closed term".to_string())
}

/// A chain's signature from its own names: parameters are the identifiers the
/// conditions and outcomes use; the return is `bool` when every outcome is a
/// boolean literal, `i64` otherwise.
fn infer_chain_signature(spec: &Spec) -> Result<String, String> {
    let name = spec
        .claim
        .split('`')
        .nth(1)
        .map(str::to_string)
        .unwrap_or_else(|| "computed".to_string());
    let mut params: Vec<String> = Vec::new();
    let mut boolean = true;
    let mut arms = 0usize;
    for effect in &spec.effects {
        match effect.kind {
            "arm" => arms += 1,
            "otherwise" => {}
            _ => continue,
        }
        boolean &= matches!(effect.object.trim(), "true" | "false");
        for token in effect
            .subject
            .split_whitespace()
            .chain(effect.object.split_whitespace())
        {
            let token = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
            if token.is_empty()
                || token.chars().all(|ch| ch.is_ascii_digit())
                || matches!(token, "true" | "false")
            {
                continue;
            }
            if !params.iter().any(|param| param == token) {
                params.push(token.to_string());
            }
        }
    }
    if arms == 0 || params.is_empty() {
        return Err("a guard chain needs a parameter".to_string());
    }
    let ret = if boolean { "bool" } else { "i64" };
    Ok(format!(
        "fn {name}({}) -> {ret}",
        params
            .iter()
            .map(|param| format!("{param}: i64"))
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

/// A sample that satisfies one arm's comparison, and one that misses it.
fn arm_sample(condition: &str) -> Option<i64> {
    let (op, rhs) = comparison_literal(condition)?;
    Some(match op {
        "<" => rhs - 1,
        "<=" | "==" => rhs,
        ">" => rhs + 1,
        ">=" => rhs,
        "!=" => rhs + 1,
        _ => return None,
    })
}

fn miss_sample(condition: &str) -> Option<i64> {
    let (op, rhs) = comparison_literal(condition)?;
    Some(match op {
        "<" => rhs,
        "<=" | ">" => rhs - 1,
        ">=" => rhs - 1,
        "==" => rhs + 1,
        "!=" => rhs,
        _ => return None,
    })
}

/// `x > 0` with the parameter on the left and a literal on the right.
fn comparison_literal(condition: &str) -> Option<(&'static str, i64)> {
    let tokens: Vec<&str> = condition.split_whitespace().collect();
    let [_, op, rhs] = tokens.as_slice() else {
        return None;
    };
    let op = match *op {
        "<" => "<",
        "<=" => "<=",
        ">" => ">",
        ">=" => ">=",
        "==" => "==",
        "!=" => "!=",
        _ => return None,
    };
    Some((op, rhs.parse().ok()?))
}

/// Does this arm hold at `sample` for the declared parameter?
fn comparison_holds(condition: &str, param: &str, sample: i64) -> Option<bool> {
    let tokens: Vec<&str> = condition.split_whitespace().collect();
    let [left, op, right] = tokens.as_slice() else {
        return None;
    };
    let (op, rhs) = if *left == param {
        comparison_literal(condition)?
    } else if *right == param {
        let (op, rhs) = comparison_literal(&format!("{param} {op} {left}"))?;
        // Flip the relation: `0 < x` is `x > 0`.
        (
            match op {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                ">=" => "<=",
                other => other,
            },
            rhs,
        )
    } else {
        return None;
    };
    Some(match op {
        "<" => sample < rhs,
        "<=" => sample <= rhs,
        ">" => sample > rhs,
        ">=" => sample >= rhs,
        "==" => sample == rhs,
        "!=" => sample != rhs,
        _ => return None,
    })
}

/// The outcome the chain returns at one sample, in source form.
fn chain_outcome(
    arms: &[(String, String)],
    otherwise: &str,
    param: &str,
    sample: i64,
) -> Option<String> {
    for (condition, outcome) in arms {
        if comparison_holds(condition, param, sample)? {
            return chain_value(outcome);
        }
    }
    chain_value(otherwise)
}

fn chain_value(text: &str) -> Option<String> {
    let text = text.trim();
    if matches!(text, "true" | "false") {
        return Some(text.to_string());
    }
    let value = crate::code_eval::evaluate(text, &[], &std::collections::BTreeMap::new())
        .ok()?
        .value;
    match value {
        crate::code_eval::Value::Int(number) => Some(number.to_string()),
        crate::code_eval::Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// A derived test for a one-parameter chain: each arm's satisfying sample, the
/// first arm's miss, and the evaluator's outcome for each.
fn derived_chain_test(
    name: &str,
    arms: &[(String, String)],
    otherwise: &str,
    params: &[String],
) -> Option<String> {
    let [param] = params else {
        return None;
    };
    let mut samples = Vec::new();
    for (condition, _) in arms {
        let sample = arm_sample(condition)?;
        if !samples.contains(&sample) {
            samples.push(sample);
        }
    }
    let miss = miss_sample(&arms.first()?.0)?;
    if !samples.contains(&miss) {
        samples.push(miss);
    }
    let mut lines = Vec::new();
    for sample in samples {
        let outcome = chain_outcome(arms, otherwise, param, sample)?;
        lines.push(format!("assert_eq!({name}({sample}), {outcome});"));
    }
    Some(format!(
        "\n#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n    #[test]\n    fn derived() {{\n        {}\n    }}\n}}\n",
        lines.join("\n        ")
    ))
}

/// The integer types a guard chain may return.
fn integer_type(text: &str) -> bool {
    matches!(
        text,
        "i8" | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "isize"
            | "usize"
    )
}

/// The declared parameter names, splitting only at top-level commas.
fn declared_params(signature: &str) -> Vec<String> {
    let Some(params) = signature.split_once('(').map(|(_, rest)| rest) else {
        return Vec::new();
    };
    let mut depth = 0usize;
    let mut names = Vec::new();
    let mut start = 0usize;
    let push = |part: &str, names: &mut Vec<String>| {
        if let Some((name, _)) = part.split_once(':') {
            let name = name.trim().trim_start_matches("mut ").trim();
            if !name.is_empty() {
                names.push(name.to_string());
            }
        }
    };
    for (offset, ch) in params.char_indices() {
        match ch {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' if depth > 0 => depth -= 1,
            ')' if depth == 0 => break,
            ',' if depth == 0 => {
                push(&params[start..offset], &mut names);
                start = offset + 1;
            }
            _ => {}
        }
    }
    push(&params[start..], &mut names);
    names
}

fn is_identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A derived test for one integer parameter: evaluate the body at 3.
fn derived_unary_test(name: &str, param: &str, body: &str) -> Option<String> {
    let outcome =
        crate::code_eval::evaluate(body, &[(param, Value::Int(3))], &BTreeMap::new()).ok()?;
    let Value::Int(expected) = outcome.value else {
        return None;
    };
    Some(format!(
        "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n        assert_eq!({name}(3), {expected});\n    }}\n}}\n"
    ))
}

fn signature_parts(signature: &str) -> Option<(String, String, String)> {
    let name = signature
        .split("fn ")
        .nth(1)?
        .split('(')
        .next()?
        .trim()
        .to_string();
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    let first = params.split(',').next()?.trim();
    let param = first
        .split_once(':')?
        .0
        .trim()
        .trim_start_matches("mut ")
        .to_string();
    let ret = signature.rsplit_once("->")?.1.trim().to_string();
    Some((name, param, ret))
}

/// A test module for a derived body, with expected values computed by the
/// evaluator on integer-list samples. `None` when the body cannot be run.
fn derived_test(name: &str, iter: &str, body: &str, samples: &[&[i64]]) -> Option<String> {
    let consts = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    for sample in samples {
        let value = crate::code_eval::Value::List(
            sample
                .iter()
                .map(|v| crate::code_eval::Value::Int(*v))
                .collect(),
        );
        let out = crate::code_eval::evaluate(body, &[(iter, value)], &consts)
            .ok()?
            .value;
        let expected = match &out {
            crate::code_eval::Value::Int(number) => number.to_string(),
            crate::code_eval::Value::List(items) => format!(
                "vec![{}]",
                items
                    .iter()
                    .filter_map(|item| match item {
                        crate::code_eval::Value::Int(number) => Some(number.to_string()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => return None,
        };
        let arg = format!(
            "&[{}]",
            sample
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
        lines.push(format!("assert_eq!({name}({arg}), {expected});"));
    }
    Some(format!(
        "\n#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n    #[test]\n    fn derived() {{\n        {}\n    }}\n}}\n",
        lines.join("\n        ")
    ))
}

/// A name, exactly one parameter with its type, and a return type.
fn signature_one_param(signature: &str) -> Option<(String, String, String, String)> {
    let name = signature
        .split("fn ")
        .nth(1)?
        .split('(')
        .next()?
        .trim()
        .to_string();
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    if params.contains(',') {
        return None;
    }
    let (param, ty) = params.split_once(':')?;
    let ret = signature.rsplit_once("->")?.1.trim().to_string();
    Some((
        name,
        param.trim().trim_start_matches("mut ").to_string(),
        ty.trim().to_string(),
        ret,
    ))
}

/// A name, exactly two `i64` parameters in order, and a return type.
fn signature_two_params(signature: &str) -> Option<(String, Vec<String>, String)> {
    let name = signature
        .split("fn ")
        .nth(1)?
        .split('(')
        .next()?
        .trim()
        .to_string();
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    let mut names = Vec::new();
    for param in params.split(',') {
        let (name, ty) = param.trim().split_once(':')?;
        if ty.trim() != "i64" {
            return None;
        }
        names.push(name.trim().trim_start_matches("mut ").to_string());
    }
    let ret = signature.rsplit_once("->")?.1.trim().to_string();
    (names.len() == 2).then_some((name, names, ret))
}

/// A test module for a derived binary body; expected values come from the
/// evaluator on two integer samples that avoid a zero divisor.
fn derived_binary_test(name: &str, left: &str, right: &str, body: &str) -> Option<String> {
    let consts = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    for (a, b) in [(6, 3), (-7, 2)] {
        let out = crate::code_eval::evaluate(
            body,
            &[
                (left, crate::code_eval::Value::Int(a)),
                (right, crate::code_eval::Value::Int(b)),
            ],
            &consts,
        )
        .ok()?
        .value;
        let crate::code_eval::Value::Int(expected) = out else {
            return None;
        };
        lines.push(format!("assert_eq!({name}({a}, {b}), {expected});"));
    }
    Some(format!(
        "\n#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n    #[test]\n    fn derived() {{\n        {}\n    }}\n}}\n",
        lines.join("\n        ")
    ))
}

fn first_param(signature: &str) -> Option<String> {
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    let first = params.split(',').next()?.trim();
    let (name, _) = first.split_once(':')?;
    Some(name.trim().trim_start_matches("mut ").to_string())
}

/// The prose names a parameter (`xs`); the signature names it (`values`).
fn bind_parameter(spec: &mut Spec, param: &str) {
    for effect in &mut spec.effects {
        match effect.kind {
            "reduce" | "filter" | "map" | "guard" => effect.subject = param.to_string(),
            "fold" => effect.relation = param.to_string(),
            _ => {}
        }
    }
}

/// Turn `add a function [named X] that <mechanism> to <file>` into the quoted
/// source clause the LSP mutation already accepts. The test module is not
/// inserted; the function body is the same checked synthesis.
pub fn lsp_request(text: &str) -> Result<Option<String>, String> {
    let lowered = text.trim().to_lowercase();
    let Some((head, _)) = lowered.rsplit_once(" to ") else {
        return Ok(None);
    };
    if !head.contains(" that ") {
        return Ok(None);
    }
    let file = text
        .trim()
        .rsplit_once(" to ")
        .map(|(_, file)| file.trim())
        .unwrap_or("");
    if file.is_empty() || !file.ends_with(".rs") {
        return Ok(None);
    }
    let (generated, _, _) = request_loop(head)?;
    // The function and its generated test travel together, one line so the
    // quoted-source mutation accepts them.
    let function = generated
        .source
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    // The quoted-source mutation understands backslash escapes; a data
    // function carries its string literal through `\"`.
    let escaped = function.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(Some(format!("add a function \"{escaped}\" to {file}")))
}

/// Render a mechanism `Spec` back to one declarative sentence: the inverse of
/// `project_prose` for the declared effects. A relation without a prose cue
/// refuses rather than guessing.
pub fn render_prose(spec: &Spec) -> Result<String, String> {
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
        let prefix = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "name")
            .map(|effect| format!("`{}` ", effect.subject))
            .unwrap_or_default();
        return Ok(format!("{prefix}{}.", clauses.join("; ")));
    }
    // A binary arithmetic return: `returns a + b`.
    if let Some(compute) = spec.effects.iter().find(|effect| effect.kind == "compute") {
        return Ok(format!(
            "returns {} {} {}.",
            compute.subject, compute.relation, compute.object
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
    // A filter, a map, and a reduction.
    if let (Some(filter), Some(map), Some(reduce)) = (
        spec.effects.iter().find(|effect| effect.kind == "filter"),
        spec.effects.iter().find(|effect| effect.kind == "map"),
        spec.effects.iter().find(|effect| effect.kind == "reduce"),
    ) {
        let operator = match filter.relation.as_str() {
            "lt" => "<",
            "gt" => ">",
            other => return Err(format!("no prose cue for filter `{other}`")),
        };
        let name = match reduce.relation.as_str() {
            "sum" => "sum",
            "product" => "product",
            "max" => "largest",
            "min" => "smallest",
            "count" => "count",
            other => return Err(format!("no prose cue for reduction `{other}`")),
        };
        return Ok(format!(
            "keeps the {} when x {} {} and maps each {} to {} and returns the {} of them.",
            filter.subject, operator, filter.object, map.relation, map.object, name
        ));
    }
    // A filter then a reduction: `keeps the xs when x > 0 and returns the sum
    // of them`.
    if let (Some(filter), Some(reduce)) = (
        spec.effects.iter().find(|effect| effect.kind == "filter"),
        spec.effects.iter().find(|effect| effect.kind == "reduce"),
    ) {
        let operator = match filter.relation.as_str() {
            "lt" => "<",
            "gt" => ">",
            other => return Err(format!("no prose cue for filter `{other}`")),
        };
        let name = match reduce.relation.as_str() {
            "sum" => "sum",
            "product" => "product",
            "max" => "largest",
            "min" => "smallest",
            "count" => "count",
            other => return Err(format!("no prose cue for reduction `{other}`")),
        };
        return Ok(format!(
            "keeps the {} when x {} {} and returns the {} of them.",
            filter.subject, operator, filter.object, name
        ));
    }
    // A filter: `keeps the xs when x > 0`.
    if let Some(filter) = spec.effects.iter().find(|effect| effect.kind == "filter") {
        let operator = match filter.relation.as_str() {
            "lt" => "<",
            "gt" => ">",
            other => return Err(format!("no prose cue for filter `{other}`")),
        };
        return Ok(format!(
            "keeps the {} when x {} {}.",
            filter.subject, operator, filter.object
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
            let operator = match guard.relation.as_str() {
                "lt" => "<",
                "gt" => ">",
                "eq" => "==",
                other => return Err(format!("no prose cue for guard `{other}`")),
            };
            return Ok(format!(
                "returns `{}` when `{} {} {}`; otherwise `{}`.",
                then_effect.relation, guard.subject, operator, guard.object, otherwise.relation
            ));
        }
        return Ok(format!("returns `{}`.", then_effect.relation));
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
    for (index, word) in words.iter().enumerate() {
        if !matches!(*word, "is" | "are" | "was" | "were") {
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
    let words: Vec<&str> = text.split_whitespace().collect();
    for (index, word) in words.iter().enumerate() {
        let relation = match *word {
            "is" | "are" => "is",
            "has" | "have" => "has",
            _ => continue,
        };
        if index == 0 {
            continue;
        }
        let subject = words[..index]
            .iter()
            .rev()
            .find(|word| {
                word.chars().all(|ch| ch.is_alphanumeric()) && !matches!(**word, "a" | "an" | "the")
            })?
            .to_string();
        let object = words[index + 1..].join(" ");
        if object.is_empty() || matches!(object.as_str(), "a" | "an" | "the" | "not") {
            continue;
        }
        return Some((subject, relation.to_string(), object));
    }
    None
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
    let at = find_phrase(text, "turns").or_else(|| find_phrase(text, "turn"))?;
    let after = &text[(at + 6).min(text.len())..];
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
        if boundary(before) && boundary(after) {
            return Some(start);
        }
        from = start + phrase.len().max(1);
    }
    None
}

fn clause_after<'a>(text: &'a str, cues: &[&str]) -> Option<&'a str> {
    for cue in cues {
        if let Some(at) = text.find(cue) {
            let rest = text[at + cue.len()..].trim();
            if !rest.is_empty() {
                return Some(rest);
            }
        }
    }
    None
}

fn condition(clause: &str) -> Option<(String, String, String)> {
    // A condition is prose: its symbolic form is written bare (`x < 0`). A
    // backticked span is code, and an operator inside it is not a comparison
    // of the sentence's own terms.
    if clause.contains('`') {
        return None;
    }
    // The symbolic form is what code→prose emits: `x < 0`. A compound
    // comparison has no declared relation and refuses.
    if clause.contains("<=") || clause.contains(">=") {
        return None;
    }
    // The symbolic form is written with spaces (`x < 0`); a bare `<` is a
    // generic (`Vec<Json>`) or a shift, not a comparison.
    for (operator, relation) in [(" < ", "lt"), (" > ", "gt"), (" == ", "eq")] {
        if let Some(at) = clause.find(operator) {
            let subject = noun_before(&clause[..at])?;
            let object = noun_after(&clause[at + operator.len()..])?;
            return Some((subject, relation.to_string(), object));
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
            let object = noun_after(&clause[at + cue.len()..])?;
            return Some((subject, relation.to_string(), object));
        }
    }
    None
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
    let rest = &text[at + "every ".len()..];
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
    if let Some((_, _, object)) = clause_after(text, &["when", "if"]).and_then(condition)
        && let Some(position) = text.rfind(&object)
    {
        let after = text[position + object.len()..].trim();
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

/// Synthesize a small Rust function and its test from a mechanism `Spec`.
/// Only a declared guard relation and action vocabulary are accepted; anything
/// else refuses.
pub fn synth(spec: &Spec) -> Result<Generated, String> {
    synth_with(spec, None)
}

/// The effects a body mechanism may carry, and the ones that make it a body.
/// The two sets are the mechanism table's body row: a spec is a body when it
/// carries a body-required kind and nothing outside the body kinds. Value laws
/// (`fold`, `case`, `eval`, a string predicate) are disjoint from it, so a spec
/// is claimed by exactly one law.
const BODY_KINDS: &[&str] = &[
    "unit",
    "bind",
    "return",
    "state",
    "guard",
    "arm",
    "when",
    "otherwise",
    "endwhen",
    "dispatch",
    "map_ref",
    "any",
    "all",
    "arm",
    "endarm",
    "enddispatch",
    "compute",
    "reduce",
    "filter",
    "map",
    "loop",
    "while",
    "endwhile",
    "loop_sum",
    "loop_product",
    "quote",
    "stmt",
    "endloop",
    "retif",
];
const BODY_REQUIRED: &[&str] = &[
    "unit",
    "bind",
    "state",
    "any",
    "all",
    "when",
    "dispatch",
    "arm",
    "compute",
    "reduce",
    "map_ref",
    "filter",
    "map",
    "loop",
    "while",
    "loop_sum",
    "loop_product",
    "quote",
    "stmt",
    "endloop",
    "retif",
];

fn body_shaped(spec: &Spec) -> bool {
    spec.effects
        .iter()
        .any(|effect| BODY_REQUIRED.contains(&effect.kind))
        && spec
            .effects
            .iter()
            .all(|effect| BODY_KINDS.contains(&effect.kind))
}

/// Synthesize with the declared signature of the function being recomposed.
/// A binding needs it; a self-contained return does not.
pub fn synth_with(spec: &Spec, signature: Option<&str>) -> Result<Generated, String> {
    let made = synth_inner(spec, signature)?;
    // A backtick *outside a string* is a sentence that leaked past the
    // projection; inside a string it is data (`format!("`{}`", x)`).
    if let Some(at) = leaked_at(&made.source).or_else(|| leaked_at(&made.body)) {
        // Show the offending neighbourhood, not the head: the leak is rarely
        // in the first line.
        let body = &made.body;
        let low = at.saturating_sub(60);
        let high = (at + 60).min(body.len());
        let low = body.floor_char_boundary(low);
        let high = body.ceil_char_boundary(high);
        return Err(format!(
            "the body is a sentence, not code: …{}…",
            &body[low..high]
        ));
    }
    Ok(made)
}

/// A backtick that is *code*: the reader's mask decides, so a backtick in a
/// string, a char literal, a raw string, or a comment is data. Only one that
/// survives as syntax is a leaked prose sentence.
fn leaked_at(text: &str) -> Option<usize> {
    let mask = crate::code_source::code_mask(text);
    text.char_indices()
        .find(|(at, ch)| *ch == '`' && mask.get(*at).copied().unwrap_or(false))
        .map(|(at, _)| at)
}

/// A clause separator outside any backtick fence.
fn clause_separator_outside_fences(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut fence = 0usize;
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] == 0x60 {
            let mut run = 1usize;
            while bytes.get(at + run) == Some(&0x60) {
                run += 1;
            }
            if fence == 0 {
                fence = run;
            } else if fence == run {
                fence = 0;
            }
            at += run;
            continue;
        }
        if fence == 0 && bytes[at] == b';' && bytes.get(at + 1) == Some(&b' ') {
            return true;
        }
        at += 1;
    }
    false
}

fn synth_inner(spec: &Spec, signature: Option<&str>) -> Result<Generated, String> {
    // A render: a map and a join over the same set. The joined value is the
    // tail; the separator is semantic or a quoted span.
    if let (Some(map), Some(join)) = (
        spec.effects.iter().find(|effect| effect.kind == "map"),
        spec.effects.iter().find(|effect| effect.kind == "join"),
    ) {
        let signature = signature.ok_or("a render needs the declared signature of the function")?;
        let (name, _, ret) = signature_parts(signature)
            .ok_or("the signature has no function name, parameter, and return")?;
        if ret != "String" {
            return Err(format!("the signature returns `{ret}`, not `String`"));
        }
        let separator = match join.object.as_str() {
            "newline" => "\"\\n\"",
            "comma" => "\", \"",
            "space" => "\" \"",
            "empty" => "\"\"",
            other => other,
        };
        let body = format!(
            "{}.iter().map(|{}| {}).collect::<Vec<_>>().join({separator})",
            unfence(&map.subject),
            unfence(&map.relation),
            unfence(&map.object)
        );
        return Ok(Generated {
            source: format!("{signature} {{\n    {body}\n}}\n"),
            name,
            body,
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        });
    }
    // A descriptive predicate is a claim, not a program.
    if spec.effects.iter().all(|effect| effect.kind == "predicate") {
        return Err("a predicate is a claim, not a program".to_string());
    }
    // The four slice/compute mechanisms are selected once, by the shared
    // `synth_body`; this module is the Rust emitter for that body.
    // A body the shared IR owns must speak through it: a refusal from
    // `from_spec` is the mechanism's own named refusal, not a cue for the
    // next law to guess.
    // A body is one row of the mechanism table: it carries a body-required
    // kind and nothing outside the body kinds. A refusal from the shared IR is
    // that row's own refusal — the value laws below never see this spec.
    if body_shaped(spec) {
        let body = crate::synth_body::from_spec(spec)?;
        // A chain has no generic emitter signature: the cases are the source's
        // own parameters, so the signature is inferred from the claim and the
        // outcomes when the caller declares none.
        if matches!(body, crate::synth_body::Body::Guards { .. }) && signature.is_none() {
            let declared = infer_chain_signature(spec)?;
            return synth_rust_body(&body, Some(&declared));
        }
        return synth_rust_body(&body, signature);
    }
    // A total literal dispatch: an early-return chain. The `match` and the
    // chain are extensionally equal on the whole primitive domain because the
    // keys are distinct ground literals and the default covers the rest. The
    // compiler checks the types; the funnel checks every key and a miss.
    // A predicate chain whose outcomes are quoted spans is an if/else value.
    if spec
        .effects
        .iter()
        .any(|effect| matches!(effect.kind, "if_value" | "if_value_block"))
    {
        let signature =
            signature.ok_or("a predicate chain needs the declared signature of the function")?;
        let name = signature
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split('(').next())
            .map(|name| name.trim().to_string())
            .ok_or("the signature has no function name")?;
        let default = spec
            .effects
            .iter()
            .find(|effect| matches!(effect.kind, "if_default" | "if_default_block"))
            .ok_or("a predicate chain needs an `otherwise`")?;
        let mut body = String::new();
        for (at, effect) in spec
            .effects
            .iter()
            .filter(|effect| matches!(effect.kind, "if_value" | "if_value_block"))
            .enumerate()
        {
            let branch = if at == 0 { "if" } else { " else if" };
            if effect.kind == "if_value_block" {
                // An arm that runs statements before its value:
                // `if c { S1; S2; V } else { W }`.
                body.push_str(&format!("{branch} {} {{\n", effect.subject));
                for statement in split_statements(&effect.relation) {
                    body.push_str(&format!("    {statement};\n"));
                }
                body.push_str(&format!("    {}\n}}", effect.object));
            } else {
                body.push_str(&format!(
                    "{branch} {} {{\n    {}\n}}",
                    effect.subject, effect.object
                ));
            }
        }
        if default.kind == "if_default_block" {
            body.push_str(" else {\n");
            for statement in split_statements(&default.relation) {
                body.push_str(&format!("    {statement};\n"));
            }
            body.push_str(&format!("    {}\n}}", default.object));
        } else {
            body.push_str(&format!(" else {{\n    {}\n}}", default.object));
        }
        let source = function_source(signature, &body);
        return Ok(Generated {
            source,
            name,
            body,
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        });
    }
    // A one-arm `match` expression: the pattern and both outcomes are quoted
    // spans, so the emitter writes them verbatim and the compiler checks the
    // binding and the type.
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "match_value")
    {
        let signature =
            signature.ok_or("a pattern arm needs the declared signature of the function")?;
        let name = signature
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split('(').next())
            .map(|name| name.trim().to_string())
            .ok_or("the signature has no function name")?;
        let mut slots: Vec<&str> = Vec::new();
        for effect in spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "match_value")
        {
            if let Some(existing) = slots.first()
                && *existing != effect.relation.as_str()
            {
                return Err("a pattern arm has one scrutinee".to_string());
            }
            slots.push(&effect.relation);
        }
        let slot = *slots.first().ok_or("a pattern arm needs a scrutinee")?;
        let default = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "match_default");
        let mut body = format!("match {slot} {{\n");
        for effect in spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "match_value")
        {
            body.push_str(&format!("    {} => {},\n", effect.subject, effect.object));
        }
        if let Some(default) = default {
            body.push_str(&format!("    _ => {},\n", default.object));
        }
        body.push('}');
        let source = function_source(signature, &body);
        return Ok(Generated {
            source,
            name,
            body,
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        });
    }
    if spec.effects.iter().any(|effect| effect.kind == "case") {
        let signature =
            signature.ok_or("a dispatch needs the declared signature of the function")?;
        let (name, param, ty, ret) = signature_one_param(signature)
            .ok_or("a dispatch needs one declared parameter and a return")?;
        let param_kind = type_kind(&ty).ok_or("a dispatch needs a primitive parameter")?;
        let ret_kind = type_kind(&ret).ok_or("a dispatch needs a primitive return")?;
        let mut parts = Vec::new();
        for case in spec.effects.iter().filter(|effect| effect.kind == "case") {
            if literal_kind(&case.subject) != Some(param_kind) {
                return Err(format!(
                    "the key `{}` is not a `{param_kind}` literal",
                    case.subject
                ));
            }
            if literal_kind(&case.object) != Some(ret_kind) {
                return Err(format!(
                    "the value `{}` is not a `{ret_kind}` literal",
                    case.object
                ));
            }
            parts.push(format!("{} => {},", case.subject, case.object));
        }
        let default = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "default")
            .ok_or("a dispatch needs a default")?;
        if literal_kind(&default.object) != Some(ret_kind) {
            return Err(format!(
                "the default `{}` is not a `{ret_kind}` literal",
                default.object
            ));
        }
        // The declared mechanism is a total literal dispatch: its canonical
        // form is a `match`, not a chain of `if` guards.
        parts.push(format!("_ => {},", default.object));
        let body = format!("match {param} {{\n    {}\n}}", parts.join("\n    "));
        let source = format!("{signature} {{\n    {body}\n}}\n");
        return Ok(Generated {
            source,
            name,
            body,
            params: vec![param],
            sample: Vec::new(),
            expected: false,
        });
    }
    // A fold: an integer slice summed.
    if let Some(fold) = spec.effects.iter().find(|effect| effect.kind == "fold") {
        let signature = signature.ok_or("a fold needs the declared signature of the function")?;
        let params_text = signature
            .split_once('(')
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(params, _)| params)
            .ok_or("the signature has no parameter list")?;
        let returns = signature
            .rsplit_once("->")
            .map(|(_, ret)| ret.trim())
            .ok_or("a fold needs a declared return type")?;
        let iter = ident(&fold.relation);
        let element = params_text
            .split_once(':')
            .map(|(_, ty)| ty.trim())
            .ok_or("a fold needs one parameter")?;
        let integer_slice =
            matches!(element, "&[i64]" | "Vec<i64>" | "&Vec<i64>") && returns == "i64";
        if !integer_slice {
            return Err("a fold needs an integer slice and an i64 return".to_string());
        }
        let name = signature
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split('(').next())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or("the signature has no function name")?
            .to_string();
        let method = match fold.object.as_str() {
            "sum" => "sum",
            "product" => "product",
            other => return Err(format!("no fold emitter for `{other}`")),
        };
        let reduction = format!("{iter}.iter().copied().{method}()");
        // The loop's value is bound, then the tail (a term over it) is the
        // body: one more composition, not a new mechanism.
        let tail = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return")
            .map(|effect| effect.relation.clone());
        let (body, source) = match tail {
            Some(tail) if tail != iter => {
                let acc = spec
                    .effects
                    .iter()
                    .find(|effect| effect.kind == "bind")
                    .map(|effect| ident(&effect.subject))
                    .ok_or("a fold tail needs its accumulator binding")?;
                let term = crate::term::SpannedTerm::parse(&tail)
                    .ok_or("a fold tail must be a closed term")?
                    .emit_rust();
                // The binding needs the element type: `2 * sum` alone leaves
                // the integer width open (E0283).
                let body = format!("let {acc} = {iter}.iter().copied().{method}::<i64>();\n{term}");
                let source = function_source(signature, &body);
                (body, source)
            }
            _ => (reduction.clone(), function_source(signature, &reduction)),
        };
        return Ok(Generated {
            source,
            name,
            body,
            params: vec![iter],
            sample: Vec::new(),
            expected: false,
        });
    }

    // A string predicate: an early return over the declared `&str` parameter.
    if let Some(guard) = spec
        .effects
        .iter()
        .find(|effect| effect.relation == "str_cond")
    {
        let signature =
            signature.ok_or("a string-predicate return needs the declared signature")?;
        let (name, param, ty, ret) = signature_one_param(signature)
            .ok_or("a string-predicate return needs one declared parameter and a return")?;
        if ty != "&str" {
            return Err(format!(
                "a string predicate needs a `&str` parameter, not `{ty}`"
            ));
        }
        if ret != "&'static str" && ret != "&str" {
            return Err(format!(
                "a string predicate returns `{ret}`, not a string literal"
            ));
        }
        if guard.subject != param {
            return Err("the predicate must be on the declared parameter".to_string());
        }
        let then = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return" && effect.object == "then")
            .ok_or("a string predicate needs a then value")?;
        let otherwise = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return" && effect.object == "otherwise")
            .ok_or("a string predicate needs an otherwise value")?;
        if literal_kind(&then.relation) != Some("str")
            || literal_kind(&otherwise.relation) != Some("str")
        {
            return Err("a string predicate returns string literals only".to_string());
        }
        let body = format!(
            "if {} {{ return {}; }} {}",
            guard.object, then.relation, otherwise.relation
        );
        let source = format!("{signature} {{\n    {body}\n}}\n");
        return Ok(Generated {
            source,
            name,
            body,
            params: vec![param],
            sample: Vec::new(),
            expected: false,
        });
    }
    // A value return: `returns A when <guard> otherwise B`.
    let returns: Vec<&Effect> = spec
        .effects
        .iter()
        .filter(|effect| effect.kind == "return")
        .collect();
    if !returns.is_empty() {
        if returns.len() != 2 {
            return Err("a return needs a then and an otherwise".to_string());
        }
        let guard = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "guard")
            .ok_or("a return needs a condition")?;
        let operator = match guard.relation.as_str() {
            "lt" => "<",
            "gt" => ">",
            "eq" => "==",
            other => return Err(format!("unsupported guard relation `{other}`")),
        };
        let subject = ident(&guard.subject);
        // The threshold is any expression; only the derived test needs it to
        // be an integer literal.
        let threshold_text = guard.object.trim().to_string();
        if threshold_text.is_empty() {
            return Err("a return threshold must be a value".to_string());
        }
        let threshold = threshold_text.parse::<i64>().ok();
        let (then, otherwise) = if returns[0].object == "then" {
            (returns[0].relation.clone(), returns[1].relation.clone())
        } else {
            (returns[1].relation.clone(), returns[0].relation.clone())
        };
        // The values are typed by the declared signature; without one, the
        // literals decide and the derived test can check them. A string return
        // writes its bare words quoted.
        let string_values = signature.is_some_and(|text| {
            text.rsplit_once("->")
                .is_some_and(|(_, ret)| matches!(ret.trim(), "&'static str" | "&str"))
        }) && plain_ident(&then)
            && plain_ident(&otherwise);
        let (shown_then, shown_otherwise) = if string_values {
            (format!("\"{then}\""), format!("\"{otherwise}\""))
        } else {
            (then.clone(), otherwise.clone())
        };
        let body = format!(
            "if {subject} {operator} {threshold_text} {{ {shown_then} }} else {{ {shown_otherwise} }}"
        );
        if let Some(signature) = signature {
            if !crate::code_source::is_expression(&shown_then)
                || !crate::code_source::is_expression(&shown_otherwise)
            {
                return Err("a returned value is not an expression".to_string());
            }
            let (name, _, _) = signature_parts(signature)
                .ok_or("the signature has no function name, parameter, and return")?;
            return Ok(Generated {
                source: format!("{signature} {{\n    {body}\n}}\n"),
                name,
                body,
                params: vec![subject],
                sample: Vec::new(),
                expected: false,
            });
        }
        // No signature: an integer or a boolean literal, with a derived test.
        let value_type = |text: &str| -> Option<&'static str> {
            if text == "true" || text == "false" {
                Some("bool")
            } else if text.parse::<i64>().is_ok() {
                Some("i64")
            } else {
                None
            }
        };
        let then_type =
            value_type(&then).ok_or("a returned value must be an integer or a boolean")?;
        let otherwise_type =
            value_type(&otherwise).ok_or("a returned value must be an integer or a boolean")?;
        if then_type != otherwise_type {
            return Err("a return needs one value type".to_string());
        }
        let default_name = if returns[0].subject.trim().is_empty() {
            "value".to_string()
        } else {
            ident(&returns[0].subject)
        };
        let header = format!("pub fn {default_name}({subject}: i64) -> {then_type}");
        let threshold = threshold.ok_or("a return threshold must be a literal")?;
        let (then_input, otherwise_input) = match operator {
            "<" => (threshold - 1, threshold + 1),
            ">" => (threshold + 1, threshold - 1),
            _ => (threshold, threshold + 1),
        };
        let source = format!(
            "{header} {{\n    {body}\n}}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n        assert!( {default_name}({then_input}) == {then} );\n        assert!( {default_name}({otherwise_input}) == {otherwise} );\n    }}\n}}\n"
        );
        return Ok(Generated {
            source,
            name: default_name,
            body,
            params: vec![subject],
            sample: vec![then_input],
            expected: then == "true" || then.parse::<i64>().is_ok_and(|value| value != 0),
        });
    }

    // A transform maps one state to another: `A turns into B` is `B = A`.
    if let Some(transform) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "transform")
    {
        let from = ident(&transform.subject);
        let to = ident(&transform.object);
        let name = format!("{from}_to_{to}");
        let mut source = format!("pub fn {name}({from}: bool) -> bool {{\n    {from}\n}}\n");
        source.push_str(&format!(
            "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n        assert!( {name}(true) );\n        assert!( !{name}(false) );\n    }}\n}}\n"
        ));
        return Ok(Generated {
            source,
            name,
            body: from.clone(),
            params: vec![from],
            sample: vec![1],
            expected: true,
        });
    }
    let action = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "action")
        .ok_or("no action to synthesize")?;
    let positive = action.object == "true";
    let state = state_name(&action.relation, positive);
    let target = ident(&action.subject);
    let mut name = format!("{target}_{state}");
    let guard = spec.effects.iter().find(|effect| effect.kind == "guard");
    if let Some(guard) = guard
        && matches!(guard.relation.as_str(), "absent" | "present")
    {
        return state_guard(&target, &action.relation, guard);
    }
    let period = spec.effects.iter().find(|effect| effect.kind == "period");

    let mut source = String::new();
    let mut tests = String::new();
    let (body, params, sample, expected) = if let Some(guard) = guard {
        let operator = match guard.relation.as_str() {
            "lt" => "<",
            "gt" => ">",
            "eq" => "==",
            other => return Err(format!("unsupported guard relation `{other}`")),
        };
        let subject = ident(&guard.subject);
        if !slot_name(&subject) {
            return Err("a guard subject must be a lowercase identifier".to_string());
        }
        if let Ok(threshold) = guard.object.parse::<i64>() {
            // A numeric threshold is a literal, not a parameter: the request
            // says `below 10`, not `below some value`.
            let body = format!("{subject} {operator} {threshold}");
            if bridge_relation(&action.relation) {
                name = format!("{target}__{}", ident(&action.relation));
            }
            source.push_str(&format!(
                "pub fn {name}({subject}: i64) -> bool {{\n    {body}\n}}\n"
            ));
            let (input, other) = match operator {
                "<" => (threshold - 1, threshold + 1),
                ">" => (threshold + 1, threshold - 1),
                _ => (threshold, threshold + 1),
            };
            tests.push_str(&format!(
                "        assert!( {name}({input}) == true );\n        assert!( {name}({other}) == false );\n"
            ));
            (body, vec![subject], vec![input], true)
        } else {
            let object = ident(&guard.object);
            if !slot_name(&object) {
                return Err("a guard object must be a lowercase identifier".to_string());
            }
            let body = format!("{subject} {operator} {object}");
            // A spaced relation (`report temperature`) is carried in the name: the
            // body is the guard, so the relation has nowhere else to live.
            if bridge_relation(&action.relation) {
                name = format!("{target}__{}", ident(&action.relation));
            }
            source.push_str(&format!(
                "pub fn {name}({subject}: i64, {object}: i64) -> bool {{\n    {body}\n}}\n"
            ));
            let (first, second, expected) = match operator {
                "<" => (9, 10, true),
                ">" => (9, 10, false),
                _ => (10, 10, true),
            };
            tests.push_str(&format!(
                "        assert!( {name}({first}, {second}) == {expected} );\n        assert!( {name}(11, 10) == {} );\n",
                !expected
            ));
            (body, vec![subject, object], vec![first, second], expected)
        }
    } else {
        // A constant action: a state holds, or a policy/quantity is reported.
        match action.relation.as_str() {
            "on" | "open" | "run" => {
                source.push_str(&format!("pub fn {name}() -> bool {{\n    true\n}}\n"));
                tests.push_str(&format!(
                    "        assert!( {name}() );
"
                ));
                ("true".to_string(), Vec::new(), Vec::new(), true)
            }
            relation => {
                let text = relation.replace('"', "");
                source.push_str(&format!(
                    "pub fn {name}() -> &'static str {{\n    \"{text}\"\n}}\n"
                ));
                tests.push_str(&format!(
                    "        assert!( {name}() == \"{text}\" );
"
                ));
                (format!("\"{text}\""), Vec::new(), Vec::new(), true)
            }
        }
    };
    if let Some(period) = period {
        let seconds = period.object.trim_end_matches('s');
        let seconds = seconds.parse::<u32>().map_err(|_| "bad period")?;
        let period_name = format!("{name}_period");
        source.push_str(&format!(
            "pub fn {period_name}() -> u32 {{\n    {seconds}\n}}\n"
        ));
        tests.push_str(&format!(
            "        assert!( {period_name}() == {seconds} );
"
        ));
    }
    source.push_str(&format!(
        "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n{tests}    }}\n}}\n"
    ));
    Ok(Generated {
        source,
        name,
        body,
        params,
        sample,
        expected,
    })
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
                kind: "guard",
                subject,
                relation: "absent".to_string(),
                object: "true".to_string(),
                span: span.clone(),
            });
            effects.push(Effect {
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
                kind: "guard",
                subject,
                relation: guard_relation,
                object,
                span: span.clone(),
            });
        }
        effects.push(Effect {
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
            kind: "guard",
            subject: body.to_string(),
            relation: "present".to_string(),
            object: "true".to_string(),
            span: span.clone(),
        });
    } else if let Some((subject, object, guard_relation)) = comparison(body) {
        effects.push(Effect {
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
        kind: "action",
        subject: target.to_string(),
        relation,
        object: if polarity { "true" } else { "false" }.to_string(),
        span: span.clone(),
    });
    if let Some(number) = period_source(source, name) {
        effects.push(Effect {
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
fn slot_name(text: &str) -> bool {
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

fn ident(text: &str) -> String {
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
fn bridge_relation(relation: &str) -> bool {
    relation.split_whitespace().count() > 1
}

/// A boolean state guard synthesizes a predicate over one bool: the state
/// holds when the subject is absent (negated) or present (identity).
fn state_guard(target: &str, action: &str, guard: &Effect) -> Result<Generated, String> {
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

fn state_name(relation: &str, positive: bool) -> String {
    match relation {
        "on" => if positive { "on" } else { "off" }.to_string(),
        "open" => if positive { "open" } else { "closed" }.to_string(),
        "run" => if positive { "running" } else { "stopped" }.to_string(),
        other => ident(other.split_whitespace().next().unwrap_or(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prose(contract: &str, body: &str) -> Verdict {
        let left = project_prose("contract", contract).expect("contract");
        let right = project_prose("body", body).expect("body");
        compare(&left, &right)
    }

    fn consts() -> BTreeMap<String, Value> {
        let mut consts = BTreeMap::new();
        consts.insert("PAGE_MARKER".to_string(), Value::Char('\u{c}'));
        consts
    }

    #[test]
    fn a_descriptive_predicate_is_a_claim_not_a_program() {
        let spec = project_prose("x", "the emphasis is on the concrete types").expect("predicate");
        assert_eq!(
            spec.effects.first().map(|effect| effect.kind),
            Some("predicate")
        );
        assert_eq!(
            synth(&spec).expect_err("no program"),
            "a predicate is a claim, not a program"
        );
    }

    #[test]
    fn a_present_state_guard_round_trips() {
        let spec = project_prose("x", "Tests skip when the resources are present.")
            .expect("present state");
        let effects: Vec<(&str, &str, &str, &str)> = spec
            .effects
            .iter()
            .map(|effect| {
                (
                    effect.kind,
                    effect.subject.as_str(),
                    effect.relation.as_str(),
                    effect.object.as_str(),
                )
            })
            .collect();
        assert!(
            effects.contains(&("guard", "resources", "present", "true")),
            "{effects:?}"
        );
        let generated = synth(&spec).expect("synth");
        assert!(
            generated
                .source
                .contains("pub fn tests_skip(resources: bool) -> bool"),
            "{}",
            generated.source
        );
        let code = project_code_source("g", &generated.source).expect("project");
        assert_eq!(compare(&spec, &code), Verdict::Satisfies);
    }

    #[test]
    fn a_return_conditional_round_trips_from_code_prose() {
        let prose = crate::code_prose::explain_function(
            "fn sign(x: i64) -> i64 { if x < 0 { return -1; } 1 }",
        )
        .expect("explain");
        let spec = project_prose("roundtrip", &prose).expect("spec");
        let made = synth(&spec).expect("synth");
        assert!(
            made.source.contains("if x < 0 { -1 } else { 1 }"),
            "{}",
            made.source
        );
        assert!(made.source.contains("sign(-1) == -1"), "{}", made.source);
        assert!(made.source.contains("sign(1) == 1"), "{}", made.source);
    }

    #[test]
    fn an_update_honors_the_declared_signature() {
        let sign_source = "pub fn sign(n: i64) -> i64 { n + 1 }\n";
        let update = update_request(
            "update function sign in src/lib.rs to return 1 when x > 0, otherwise -1",
            sign_source,
        )
        .expect("return");
        assert!(
            update.source.contains("pub fn sign(n: i64) -> i64"),
            "{}",
            update.source
        );
        assert!(
            update.source.contains("if n > 0 { 1 } else { -1 }"),
            "{}",
            update.source
        );

        let filter_source = "pub fn positives(values: &[i64]) -> Vec<i64> { values.to_vec() }\n";
        let update = update_request(
            "update function positives in src/lib.rs to keep the values when x > 0",
            filter_source,
        )
        .expect("filter");
        assert!(
            update
                .source
                .contains("pub fn positives(values: &[i64]) -> Vec<i64>"),
            "{}",
            update.source
        );
        assert!(
            update.source.contains("values.iter().copied().filter"),
            "{}",
            update.source
        );

        let map_source = "pub fn doubled(values: &[i64]) -> Vec<i64> { values.to_vec() }\n";
        let update = update_request(
            "update function doubled in src/lib.rs to map each x in values to x * 2",
            map_source,
        )
        .expect("map");
        assert!(
            update
                .source
                .contains("pub fn doubled(values: &[i64]) -> Vec<i64>"),
            "{}",
            update.source
        );
        assert!(
            update.source.contains("values.iter().copied().map"),
            "{}",
            update.source
        );
    }

    #[test]
    fn an_update_binds_the_prose_parameter_and_returns_a_range() {
        let source = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
        let update = update_request(
            "update function total in src/lib.rs to return the product of xs",
            source,
        )
        .expect("update");
        assert!(
            update.source.contains("values.iter().copied().product()"),
            "{}",
            update.source
        );
        let (start, end) = update.range;
        assert!(
            source[start..end].starts_with("pub fn total"),
            "{}",
            &source[start..end]
        );
        assert!(source[start..end].ends_with('}'));
    }

    #[test]
    fn an_update_refuses_a_missing_function_or_an_undeclared_algorithm() {
        let source = "pub fn total(values: &[i64]) -> i64 { values.len() as i64 }\n";
        let error = update_request(
            "update function missing in src/lib.rs to return the product of xs",
            source,
        )
        .expect_err("missing function");
        assert!(error.contains("no function"), "{error}");
        let error = update_request(
            "update function total in src/lib.rs to find an optimal prime",
            source,
        )
        .expect_err("undeclared algorithm");
        assert!(error.contains("no declared mechanism cue"), "{error}");
    }

    #[test]
    fn a_map_request_synthesizes_and_evaluates() {
        let prompt = "add a function named doubled that maps each x in xs to x * 2 to src/lib.rs";
        let (made, _, prose) = request_loop(prompt).expect(prompt);
        assert!(made.source.contains(".map(|x| x * 2)"), "{}", made.source);
        assert!(made.source.contains("-> Vec<i64>"), "{}", made.source);
        assert_eq!(prose, "maps each x in xs to x * 2.");
        let value = crate::code_eval::evaluate(
            &made.body,
            &[(
                "xs",
                crate::code_eval::Value::List(vec![
                    crate::code_eval::Value::Int(1),
                    crate::code_eval::Value::Int(2),
                    crate::code_eval::Value::Int(3),
                ]),
            )],
            &std::collections::BTreeMap::new(),
        )
        .expect("evaluate");
        assert_eq!(
            value.value,
            crate::code_eval::Value::List(vec![
                crate::code_eval::Value::Int(2),
                crate::code_eval::Value::Int(4),
                crate::code_eval::Value::Int(6),
            ])
        );
    }

    #[test]
    fn a_filter_request_synthesizes_and_evaluates() {
        let prompt = "add a function named positives that keeps the xs when x > 0 to src/lib.rs";
        let (made, _, prose) = request_loop(prompt).expect(prompt);
        assert!(
            made.source.contains(".filter(|x| *x > 0)"),
            "{}",
            made.source
        );
        assert!(made.source.contains("-> Vec<i64>"), "{}", made.source);
        assert_eq!(prose, "keeps the xs when x > 0.");
        let value = crate::code_eval::evaluate(
            &made.body,
            &[(
                "xs",
                crate::code_eval::Value::List(vec![
                    crate::code_eval::Value::Int(-1),
                    crate::code_eval::Value::Int(2),
                    crate::code_eval::Value::Int(3),
                ]),
            )],
            &std::collections::BTreeMap::new(),
        )
        .expect("evaluate");
        assert_eq!(
            value.value,
            crate::code_eval::Value::List(vec![
                crate::code_eval::Value::Int(2),
                crate::code_eval::Value::Int(3),
            ])
        );
    }

    #[test]
    fn a_computed_fold_is_a_map_and_a_reduce() {
        let prose = "`mag` binds `total` to `0`; for each `item` in `items`, adds `item.abs()` to `total`; returns `total`.";
        let spec = project_prose("t", prose).expect("fold");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "map_ref", "reduce"]);
        let made = synth_with(&spec, Some("fn mag(items: &[i64]) -> i64")).expect("synth");
        assert_eq!(made.body, "items.iter().map(|item| item.abs()).sum()");
        // The identity fold keeps the copied chain; no map is declared.
        let prose = "`sum_all` binds `sum` to `0`; for each `x` in `xs`, adds `*x` to `sum`; returns `sum`.";
        let spec = project_prose("t", prose).expect("identity");
        let made = synth_with(&spec, Some("fn sum_all(xs: &[i64]) -> i64")).expect("synth");
        assert_eq!(made.body, "xs.iter().copied().sum()");
        // A fallible element without the function's `Ok` tail is not this
        // reduction: the function does not return a Result.
        let prose =
            "`f` binds `t` to `0`; for each `x` in `xs`, adds `x.as_int()?` to `t`; returns `t`.";
        assert!(project_prose("t", prose).is_err());
        // A fallible element with the function's own Ok tail is a Result sum.
        let prose = "`total` binds `total` to `0`; for each `item` in `items`, adds `item.parse::<i64>()?` to `total`; returns `Ok(total)`.";
        let spec = project_prose("t", prose).expect("fallible reduction");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "map_ref", "reduce"]);
        assert_eq!(spec.effects[2].relation, "sum_result");
        let made = synth_with(
            &spec,
            Some("fn total(items: &[String]) -> Result<i64, std::num::ParseIntError>"),
        )
        .expect("synth");
        assert_eq!(
            made.body,
            "Ok(items.iter().map(|item| item.parse::<i64>()).sum::<Result<i64, _>>()?)"
        );
        // A fallible reduction needs a Result return; anything else refuses
        // by name rather than emitting an untyped sum.
        let error = synth_with(&spec, Some("fn total(items: &[String]) -> i64")).unwrap_err();
        assert!(error.contains("needs a `Result` return"), "{error}");
    }

    #[test]
    fn an_empty_body_does_nothing() {
        let sentence = crate::code_prose::explain_function("pub fn noop() {\n    // nothing\n}\n")
            .expect("empty body");
        assert_eq!(sentence, "`noop` does nothing.");
        let spec = project_prose("t", &sentence).expect("spec");
        assert_eq!(spec.effects.len(), 1);
        assert_eq!(spec.effects[0].kind, "unit");
        let made = synth_with(&spec, Some("pub fn noop()")).expect("synth");
        assert_eq!(made.body, "");
    }

    #[test]
    fn an_arm_block_runs_statements_before_its_value() {
        let prose = "`write_str` returns `Ok(())` when `bytes.len() >= s.len()` after `bytes.extend_from_slice(s.as_bytes())`; otherwise `Err(())`.";
        let spec = project_prose("t", prose).expect("arm block");
        assert_eq!(spec.effects[0].kind, "if_value_block");
        let made = synth_with(
            &spec,
            Some("pub fn write_str(bytes: &mut Vec<u8>, s: &str) -> Result<(), ()>"),
        )
        .expect("synth");
        assert!(
            made.body.contains("bytes.extend_from_slice(s.as_bytes());"),
            "{}",
            made.body
        );
        assert!(made.body.contains("Ok(())"), "{}", made.body);
    }

    #[test]
    fn an_else_arm_block_runs_statements_before_its_value() {
        let prose = "`describe` returns `format!(\"small: {n}\")` when `n >= 0`; otherwise `format!(\"big: {n}\")` after `n = -n`.";
        let spec = project_prose("t", prose).expect("else block");
        assert_eq!(spec.effects[1].kind, "if_default_block");
        let made = synth_with(&spec, Some("pub fn describe(mut n: i64) -> String")).expect("synth");
        assert!(made.body.contains("n = -n;"), "{}", made.body);
        assert!(made.body.contains("format!"), "{}", made.body);
    }

    #[test]
    fn a_reduction_request_synthesizes() {
        for (prompt, needle) in [
            (
                "add a function named product that returns the product of xs to src/lib.rs",
                ".product()",
            ),
            (
                "add a function named total that returns the sum of xs to src/lib.rs",
                ".sum()",
            ),
            (
                "add a function named biggest that returns the largest of xs to src/lib.rs",
                ".max().unwrap_or(0)",
            ),
            (
                "add a function named smallest that returns the smallest of xs to src/lib.rs",
                ".min().unwrap_or(0)",
            ),
            (
                "add a function named tally that returns the count of xs to src/lib.rs",
                ".iter().count()",
            ),
        ] {
            let (made, _, _) = request_loop(prompt).expect(prompt);
            assert!(made.source.contains(needle), "{prompt}: {}", made.source);
        }
    }

    #[test]
    fn a_fold_recomposes_as_a_sum() {
        let prose =
            "`total` binds `sum` to `0`; for each `x` in `xs`, adds `x` to `sum`; returns `sum`.";
        let spec = project_prose("x", prose).expect("spec");
        let made = synth_with(&spec, Some("fn total(xs: &[i64]) -> i64")).expect("synth");
        assert!(made.body.contains(".copied().sum()"), "{}", made.body);
    }

    #[test]
    fn a_loop_continuation_projects() {
        let prose = "`makeSnapshot` binds `total` to `0`; for each `token` in `tokens`, adds `token.length` to `total`; binds `range` to `OffsetRange.ofLength(total)`; returns `{ getTokens: () => ({ range, tokens }) }`.";
        let spec = project_prose("t", prose).expect("loop continuation");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "loop_sum", "bind", "return"]);
        assert_eq!(spec.effects[1].subject, "token");
        assert_eq!(spec.effects[1].relation, "tokens");
        assert_eq!(spec.effects[1].object, "token.length");
        // Rust cannot emit a TypeScript object literal: the refusal is named.
        let reason = synth_with(&spec, Some("fn f(tokens: &[Token]) -> Snapshot"))
            .expect_err("Rust refuses");
        assert!(reason.contains("loop continuation"), "{reason}");
    }

    #[test]
    fn a_quantified_body_synthesizes() {
        // One node, two spellings: `any` is `.iter().any`, `all` is `.all`.
        let prose = "`has_positive` returns whether any `x` in `xs` satisfies `*x > 0`.";
        let spec = project_prose("t", prose).expect("any");
        assert_eq!(spec.effects.len(), 1);
        assert_eq!(spec.effects[0].kind, "any");
        let made = synth_with(&spec, Some("fn has_positive(xs: &[i64]) -> bool")).expect("synth");
        assert_eq!(made.body, "xs.iter().any(|x| *x > 0)");
        let prose = "`all_positive` returns whether all `x` in `xs` satisfies `*x > 0`.";
        let spec = project_prose("t", prose).expect("all");
        let made = synth_with(&spec, Some("fn all_positive(xs: &[i64]) -> bool")).expect("synth");
        assert_eq!(made.body, "xs.iter().all(|x| *x > 0)");
        // The tic-tac-toe winner predicate is one quantification over lines.
        let winner = "`has_winner` returns whether any `line` in `LINES` satisfies `board[line[0]] != ' ' && board[line[0]] == board[line[1]] && board[line[0]] == board[line[2]]`.";
        let spec = project_prose("t", winner).expect("winner");
        let made = synth_with(&spec, Some("fn has_winner(board: &[char]) -> bool")).expect("synth");
        assert!(
            made.body.starts_with("LINES.iter().any(|line|"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_dispatch_synthesizes() {
        let prose = "`f` dispatch `x` [`0` => [returns `1`]; `_` => [then `step()`]]; returns `3`.";
        let spec = project_prose("t", prose).expect("dispatch");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "dispatch",
                "arm",
                "return",
                "endarm",
                "arm",
                "stmt",
                "endarm",
                "enddispatch",
                "return"
            ]
        );
        let made = synth_with(&spec, Some("fn f(x: i64) -> i64")).expect("dispatch");
        assert!(made.source.contains("match x {"), "{}", made.source);
        assert!(made.source.contains("0 => {"), "{}", made.source);
        assert!(made.source.contains("_ => {"), "{}", made.source);
    }

    #[test]
    fn a_branch_inside_a_branch_synthesizes() {
        let prose = "`f` binds `y` to `1`; when `a` [when `b`, then `return 1`]; returns `2`.";
        let spec = project_prose("t", prose).expect("nested branch");
        let made = synth_with(&spec, Some("fn f(x: i64) -> i64")).expect("nested branch");
        assert!(made.source.contains("if a {"), "{}", made.source);
        assert!(made.source.contains("if b {"), "{}", made.source);
        assert!(made.source.contains("return 1;"), "{}", made.source);
        // The braces nest; a flat emission would compile only by accident.
        let body = &made.body;
        let a = body.find("if a {").expect("a");
        let b = body.find("if b {").expect("b");
        assert!(a < b, "{}", body);
    }

    #[test]
    fn a_guarded_binding_synthesizes() {
        let prose = "`new` when `active`, then binds `_` to `setup()`; returns `Self { active }`.";
        let spec = project_prose("t", prose).expect("guarded binding");
        let made = synth_with(&spec, Some("fn new(active: bool) -> Self")).expect("guarded");
        assert!(made.source.contains("if active {"), "{}", made.source);
        assert!(made.source.contains("let _ = setup();"), "{}", made.source);
    }

    #[test]
    fn an_eternal_loop_synthesizes() {
        let prose =
            "`spin` loop [sets `i` to `i + 1`; when `done()`, then `return 1`]; returns nothing.";
        let spec = project_prose("t", prose).expect("eternal loop");
        let made = synth_with(&spec, Some("fn spin(mut i: i64) -> i64")).expect("eternal loop");
        assert!(made.source.contains("loop {"), "{}", made.source);
        // The sentence carries one form; the writer spells it `i += 1`.
        assert!(made.source.contains("i += 1;"), "{}", made.source);
        assert!(made.source.contains("return 1;"), "{}", made.source);
        // The unit return is a statement, not a value.
        let prose = "`spin` loop [then `step()`; returns nothing]";
        let spec = project_prose("t", prose).expect("unit return");
        let made = synth_with(&spec, Some("fn spin()")).expect("unit return");
        assert!(made.source.contains("return;"), "{}", made.source);
    }

    #[test]
    fn an_imperative_dispatch_keeps_its_first_arm() {
        // `returns A when x is 1; …` has no owner; the first arm must survive.
        let spec = project_prose(
            "t",
            "returns `\"A\"` when `score` is `1`; returns `\"B\"` when `score` is `2`; otherwise `\"F\"`",
        )
        .expect("dispatch");
        let keys: Vec<&str> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "case")
            .map(|effect| effect.subject.as_str())
            .collect();
        assert_eq!(keys, ["1", "2"], "{spec:?}");
    }

    #[test]
    fn an_assignment_synthesizes() {
        let prose = "`mix` binds `mut hash` to `0`; sets `hash` to `hash.wrapping_mul(31)`; returns `hash`.";
        let spec = project_prose("t", prose).expect("assignment");
        let made = synth_with(&spec, Some("fn mix() -> i64")).expect("assignment");
        assert!(
            made.source.contains("hash = hash.wrapping_mul(31);"),
            "{}",
            made.source
        );
        // A field is a place too.
        let prose =
            "`bump` binds `mut game` to `Game::new()`; sets `game.score` to `0`; returns `game`.";
        let spec = project_prose("t", prose).expect("field assignment");
        let made = synth_with(&spec, Some("fn bump() -> Game")).expect("field assignment");
        assert!(made.source.contains("game.score = 0;"), "{}", made.source);
        // A call is not a place.
        let bad = "`bump` sets `game.score()` to `0`; returns `game`.";
        assert!(project_prose("t", bad).is_err());
    }

    #[test]
    fn a_block_bodied_if_else_projects_and_synthesizes() {
        let prose = "`pick` binds `out` to `Vec::new()`; when `x > 0` [appends `x` to `out`; appends `0` to `out`]; otherwise [appends `y` to `out`]; returns `out`.";
        let spec = project_prose("t", prose).expect("if/else block");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "bind",
                "when",
                "state",
                "state",
                "otherwise",
                "state",
                "endwhen",
                "return"
            ]
        );
        let made =
            synth_with(&spec, Some("fn pick(x: i64, y: i64) -> Vec<i64>")).expect("if/else block");
        assert!(made.source.contains("if x > 0 {"), "{}", made.source);
        assert!(made.source.contains("} else {"), "{}", made.source);
        assert!(made.source.contains("out.push(y)"), "{}", made.source);
    }

    #[test]
    fn a_loop_block_projects_and_refuses_synthesis() {
        let prose = "`rules` binds `out` to `[]`; for each `i` in `1..=3` [appends `'odd'` to `out` when `i & 1`; appends `'row'` to `out`]; returns `out.join('')`.";
        let spec = project_prose("t", prose).expect("loop block");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "bind", "loop", "guard", "state", "state", "endloop", "return"
            ]
        );
        assert_eq!(spec.effects[1].subject, "i");
        assert_eq!(spec.effects[1].relation, "1..=3");
        // The block emits: the loop and its guarded statement are one body.
        let made = synth_with(&spec, Some("fn rules() -> String")).expect("loop block");
        assert!(made.source.contains("for i in 1..=3 {"), "{}", made.source);
        assert!(made.source.contains("if i & 1 {"), "{}", made.source);
        assert!(made.source.contains("out.push('odd')"), "{}", made.source);
        assert!(made.source.contains("out.join('')"), "{}", made.source);
    }

    #[test]
    fn a_fold_tail_projects_and_synthesizes() {
        let prose = "`scaled` binds `sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum * 2`.";
        let spec = project_prose("t", prose).expect("fold tail");
        let made = synth_with(&spec, Some("fn scaled(values: &[i64]) -> i64")).expect("synth");
        assert!(
            made.body
                .contains("let sum = values.iter().copied().sum::<i64>();"),
            "{}",
            made.body
        );
        assert!(made.body.contains("2 * sum"), "{}", made.body);
        // A tail that names something else is not this loop's continuation.
        let other = "`scaled` binds `sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `other * 2`.";
        assert!(project_prose("t", other).is_err());
    }

    #[test]
    fn an_index_loop_projects_and_synthesizes() {
        let prose = "`total` binds `sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum`.";
        let spec = project_prose("t", prose).expect("sum fold");
        let made = synth_with(&spec, Some("fn total(values: &[i64]) -> i64")).expect("sum");
        assert_eq!(made.body, "values.iter().copied().sum()");
        let prose = "`product` binds `acc` to `1`; for each `i` in `0..values.length`, multiplies `acc` by `values[i]`; returns `acc`.";
        let spec = project_prose("t", prose).expect("product fold");
        let made = synth_with(&spec, Some("fn product(values: &[i64]) -> i64")).expect("product");
        assert_eq!(made.body, "values.iter().copied().product()");
        // An inclusive range is not the whole collection: it refuses, and a
        // product seeded with the sum's identity refuses too.
        let inclusive = "`total` binds `sum` to `0`; for each `i` in `0..=values.length`, adds `values[i]` to `sum`; returns `sum`.";
        assert!(project_prose("t", inclusive).is_err());
        let wrong_seed = "`total` binds `sum` to `1`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum`.";
        assert!(project_prose("t", wrong_seed).is_err());
    }

    #[test]
    fn every_emitted_mechanism_sentence_projects() {
        let cases = [
            ("fn f(a: i64, b: i64) -> i64 { a + b }", "compute"),
            (
                "fn f(xs: &[i64]) -> i64 { xs.iter().copied().sum() }",
                "reduce",
            ),
            (
                "fn f(xs: &[i64]) -> Vec<i64> { xs.iter().copied().filter(|x| *x > 0).collect() }",
                "filter",
            ),
            (
                "fn f(xs: &[i64]) -> Vec<i64> { xs.iter().copied().map(|x| x * 2).collect() }",
                "map",
            ),
            (
                "fn f(value: i32, limit: i32) -> i32 { if value < 0 { limit - 1 } else if value >= limit { 0 } else { value } }",
                "arm",
            ),
            (
                "fn f(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool) { snake.insert(0, head); if !grow { snake.pop(); } }",
                "state",
            ),
            (
                "fn f(text: &str) -> String { let x = text.to_string(); x }",
                "bind",
            ),
        ];
        for (source, kind) in cases {
            let prose = crate::code_prose::explain_function(source).expect("explain");
            let spec =
                project_prose("t", &prose).unwrap_or_else(|error| panic!("{prose}: {error}"));
            assert_eq!(spec.effects[0].kind, kind, "{prose}: {:?}", spec.effects);
        }
    }

    #[test]
    fn a_body_and_a_value_law_cannot_claim_the_same_spec() {
        let effect = |kind: &'static str| Effect {
            kind,
            subject: String::new(),
            relation: String::new(),
            object: String::new(),
            span: Span {
                source: "t".to_string(),
                line: 1,
            },
        };
        // Each value law's kind, paired with each body-required kind, is not a
        // body: the dispatch rows are disjoint, not order-dependent.
        for value in ["fold", "case", "default", "predicate", "action"] {
            for body in BODY_REQUIRED {
                let spec = Spec {
                    claim: String::new(),
                    effects: vec![effect(body), effect(value)],
                };
                assert!(!body_shaped(&spec), "`{body}` + `{value}`");
            }
        }
        // A body-required kind with only body kinds is the body row.
        for body in BODY_REQUIRED {
            let spec = Spec {
                claim: String::new(),
                effects: vec![effect(body), effect("return")],
            };
            assert!(body_shaped(&spec), "`{body}` + `return`");
        }
        // A lone return, a lone guard, and a name are not bodies.
        for lone in ["return", "guard", "name"] {
            let spec = Spec {
                claim: String::new(),
                effects: vec![effect(lone)],
            };
            assert!(!body_shaped(&spec), "`{lone}`");
        }
    }

    #[test]
    fn every_binding_before_the_tail_projects() {
        let prose = "`f` binds `a` to `x + 1`; binds `b` to `a * 2` and returns `b`.";
        let spec = project_prose("t", prose).expect("bindings");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "bind", "return"]);
        let made = synth_with(&spec, Some("fn f(x: i64) -> i64")).expect("synth");
        assert!(made.source.contains("let a = x + 1;"), "{}", made.source);
        assert!(made.source.contains("let b = a * 2;"), "{}", made.source);
        // A control value is quoted whole: the body keeps `let m = if …`.
        let control = crate::code_prose::explain_function(
            "fn f(c: bool) -> i64 { let m = if c { 1 } else { 2 }; m }",
        )
        .expect("control binding");
        let spec = project_prose("t", &control).expect("quoted control value");
        let made = synth_with(&spec, Some("fn f(c: bool) -> i64")).expect("synth");
        assert!(
            made.source.contains("let m = if c { 1 } else { 2 };"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_binding_and_return_is_a_restatement() {
        let prose = "`file_stem` binds `name` to `file_name(file)` and returns `name.to_string()`.";
        let spec = project_prose("roundtrip", prose).expect("spec");
        let made = synth_with(&spec, Some("pub fn file_stem(file: &str) -> String")).expect("bind");
        assert!(
            made.source.contains("let name = file_name(file);"),
            "{}",
            made.source
        );
        assert!(made.source.contains("name.to_string()"), "{}", made.source);
        // A mutable binding is a binding: the `mut` is written verbatim.
        let prose = "`f` binds `mut chars` to `text.chars()` and returns `chars.next()`.";
        let spec = project_prose("roundtrip", prose).expect("spec");
        let made = synth_with(&spec, Some("pub fn f(text: &str) -> Option<char>"))
            .expect("a mutable binding");
        assert!(made.source.contains("let mut chars"), "{}", made.source);
        // Prose is not code: the value must be code-shaped.
        let prose = "`f` binds `x` to the value of the flag and returns `x`.";
        let spec = project_prose("roundtrip", prose).expect("spec");
        let error = synth_with(&spec, Some("pub fn f(flag: bool) -> bool")).expect_err("prose");
        assert!(error.contains("not an expression"), "{error}");
    }

    #[test]
    fn a_boolean_return_conditional_synthesizes() {
        let prose = crate::code_prose::explain_function(
            "fn is_positive(x: i64) -> bool { if x > 0 { true } else { false } }",
        )
        .expect("explain");
        let spec = project_prose("roundtrip", &prose).expect("spec");
        let made = synth(&spec).expect("synth");
        assert!(made.source.contains("-> bool"), "{}", made.source);
        assert!(
            made.source.contains("is_positive(1), true)"),
            "{}",
            made.source
        );
        assert!(
            made.source.contains("is_positive(-1), false)"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_return_request_synthesizes_and_renders() {
        let prompt =
            "add a function named sign that returns 1 when x > 0, otherwise -1 to src/lib.rs";
        let (generated, _, explanation) = request_loop(prompt).expect("request");
        assert!(
            generated.source.contains("if x > 0 { 1 } else { -1 }"),
            "{}",
            generated.source
        );
        assert!(
            generated.source.contains("sign(1) == 1"),
            "{}",
            generated.source
        );
        assert!(
            generated.source.contains("sign(-1) == -1"),
            "{}",
            generated.source
        );
        assert_eq!(explanation, "returns `1` when `x > 0`; otherwise `-1`.");
    }

    #[test]
    fn a_request_becomes_the_lsp_quoted_clause() {
        let clause = lsp_request(
            "add a function named count_start that starts the count when the pressure is below 10 to src/lib.rs",
        )
        .expect("request")
        .expect("lsp clause");
        assert!(clause.starts_with(
            "add a function \"pub fn count_start(pressure: i64) -> bool { pressure < 10 } #[cfg(test)]"
        ));
        assert!(clause.ends_with("\" to src/lib.rs"));
    }

    #[test]
    fn a_feature_request_becomes_a_named_checked_function() {
        let requests = [
            (
                "Add a function that skips the tests when these resources are absent.",
                "tests_skip",
            ),
            (
                "Add a function named count_start that starts the count when the pressure is below 10.",
                "count_start",
            ),
            (
                "Add a function named pump_stop that stops the pump when the pressure exceeds the limit.",
                "pump_stop",
            ),
        ];
        let dir = std::env::temp_dir().join(format!("rheo-request-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        for (index, (request, name)) in requests.into_iter().enumerate() {
            let (generated, spec, explanation) = request_loop(request).expect("request");
            assert_eq!(generated.name, name);
            assert!(
                generated.source.contains(&format!("pub fn {name}(")),
                "{}",
                generated.source
            );
            let back = project_prose("explanation", &explanation).expect("reparse");
            assert_eq!(
                compare(&spec, &back),
                Verdict::Satisfies,
                "{request} -> {explanation}"
            );
            assert!(explanation.starts_with("the "), "{explanation}");
            let file = dir.join(format!("row{index}.rs"));
            let binary = dir.join(format!("row{index}"));
            std::fs::write(&file, &generated.source).expect("write");
            let Ok(compiled) = std::process::Command::new("rustc")
                .args(["--edition", "2024", "--test", "-o"])
                .arg(&binary)
                .arg(&file)
                .output()
            else {
                continue;
            };
            assert!(
                compiled.status.success(),
                "{}",
                String::from_utf8_lossy(&compiled.stderr)
            );
            let run = std::process::Command::new(&binary).output().expect("run");
            assert!(run.status.success(), "generated test failed for {name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_causal_report_round_trips() {
        for sentence in [
            "If the compiler finds no declaration, it reports an ‘undeclared name’ error.",
            "If the item wasn’t found, it reports an error.",
        ] {
            let spec = project_prose("x", sentence).expect("prose");
            let generated = synth(&spec).expect("synth");
            let code = project_code_source("g", &generated.source).expect("project");
            assert_eq!(compare(&spec, &code), Verdict::Satisfies, "{sentence}");
            assert!(generated.source.contains("-> &'static str"));
        }
    }

    #[test]
    fn the_spec_round_trips_through_prose() {
        for sentence in [
            "The strict gate turns absence into a failure.",
            "Tests skip when these resources are absent.",
            "The pump stops when the pressure exceeds the limit.",
            "A leading courtesy is stripped before routing.",
            "The disk floor refuses a repair before it starts when the volume has less free space than the named floor.",
            "The count starts when the pressure is below 10.",
            "The pump runs every 2 seconds.",
        ] {
            let spec = project_prose("x", sentence).expect("prose");
            let rendered = render_prose(&spec).expect("render");
            let back = project_prose("render", &rendered)
                .unwrap_or_else(|reason| panic!("{sentence} -> {rendered}: {reason}"));
            assert_eq!(
                compare(&spec, &back),
                Verdict::Satisfies,
                "{sentence} -> {rendered}"
            );
        }
        let unsupported = Spec {
            claim: String::new(),
            effects: vec![Effect {
                kind: "action",
                subject: "x".to_string(),
                relation: "hover".to_string(),
                object: "true".to_string(),
                span: Span {
                    source: "t".to_string(),
                    line: 1,
                },
            }],
        };
        assert!(
            render_prose(&unsupported).is_err(),
            "an unknown action cue must refuse"
        );
    }

    #[test]
    fn the_mechanism_pairs_are_projected_and_compared() {
        assert_eq!(
            prose(
                "a thermostat turns the heater on when the temperature falls below the setpoint",
                "when the temperature is below the setpoint the heater is switched on",
            ),
            Verdict::Satisfies
        );
        assert!(matches!(
            prose(
                "a thermostat turns the heater on when the temperature falls below the setpoint",
                "when the temperature is above the setpoint the heater is switched on",
            ),
            Verdict::Violates(_)
        ));
        assert_eq!(
            prose(
                "the pump stops when the pressure exceeds the limit",
                "the pump stops when the pressure exceeds the limit",
            ),
            Verdict::Satisfies
        );
        assert!(matches!(
            prose(
                "the valve opens on low pressure",
                "the valve closes on low pressure",
            ),
            Verdict::Violates(_)
        ));
        assert!(matches!(
            prose(
                "the cache evicts the least recently used entry",
                "the cache evicts a random entry",
            ),
            Verdict::Violates(_)
        ));
        assert_eq!(
            prose(
                "the sensor reports the temperature every second",
                "the sensor reports the temperature every second",
            ),
            Verdict::Satisfies
        );
        assert_eq!(
            prose("the valve is open", "the valve is open"),
            Verdict::Satisfies
        );
        assert!(matches!(
            prose("the valve is open", "the valve is closed"),
            Verdict::Violates(_)
        ));
    }

    #[test]
    fn a_guard_chain_projects_arm_by_arm() {
        let spec = project_prose(
            "body",
            "`wrap` returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`.",
        )
        .expect("chain");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, ["arm", "arm", "otherwise"], "{:?}", spec.effects);
        assert_eq!(spec.effects[0].subject, "value < 0");
        assert_eq!(spec.effects[0].object, "limit - 1");
        assert_eq!(spec.effects[2].object, "value");
    }

    #[test]
    fn a_state_mutation_projects_to_state_effects() {
        let spec = project_prose(
            "body",
            "`advance` inserts `head` at the front of `snake`; drops the last `snake` element when `grow` is false.",
        )
        .expect("state");
        assert_eq!(spec.effects.len(), 3, "{:?}", spec.effects);
        // Effects keep the sentence order: the guard precedes the effect it
        // scopes, and each mutation carries its own collection.
        assert_eq!(
            (
                spec.effects[0].kind,
                spec.effects[0].subject.as_str(),
                spec.effects[0].relation.as_str(),
                spec.effects[0].object.as_str()
            ),
            ("state", "snake", "insert_front", "head")
        );
        assert_eq!(
            (
                spec.effects[1].kind,
                spec.effects[1].subject.as_str(),
                spec.effects[1].relation.as_str()
            ),
            ("guard", "grow", "negated")
        );
        assert_eq!(
            (
                spec.effects[2].subject.as_str(),
                spec.effects[2].relation.as_str()
            ),
            ("snake", "drop_last")
        );
        // The same effects select the state body: the round trip is exact.
        let body = crate::synth_body::from_spec(&spec).expect("state body");
        assert_eq!(
            body,
            crate::synth_body::Body::State(vec![
                crate::synth_body::StateStep {
                    collection: "snake".to_string(),
                    relation: crate::synth_body::StateRelation::InsertFront,
                    value: "head".to_string(),
                    guard: None,
                },
                crate::synth_body::StateStep {
                    collection: "snake".to_string(),
                    relation: crate::synth_body::StateRelation::DropLast,
                    value: String::new(),
                    guard: Some(crate::synth_body::StateGuard {
                        subject: "grow".to_string(),
                        negated: true,
                    }),
                },
            ])
        );
    }

    #[test]
    fn a_guard_chain_round_trips_with_any_integer_type() {
        let source = "fn wrap(value: i32, limit: i32) -> i32 {\n    if value < 0 {\n        limit - 1\n    } else if value >= limit {\n        0\n    } else {\n        value\n    }\n}\n";
        let explanation = crate::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made =
            synth_with(&spec, Some("fn wrap(value: i32, limit: i32) -> i32")).expect("synth");
        assert_eq!(
            made.body,
            "if value < 0 {\n    limit - 1\n} else if value >= limit {\n    0\n} else {\n    value\n}"
        );
        assert_eq!(made.params, vec!["value".to_string(), "limit".to_string()]);
        // An undeclared name in the chain refuses: the signature is the scope.
        assert!(synth_with(&spec, Some("fn wrap(value: i32) -> i32")).is_err());
        // A non-integer return is a quoted chain: the spans are verbatim and
        // the declared type is the signature's.
        let made =
            synth_with(&spec, Some("fn wrap(value: f64, limit: f64) -> f64")).expect("f64 chain");
        assert!(made.body.contains("return limit - 1;"), "{}", made.body);
    }

    #[test]
    fn a_pattern_arm_round_trips() {
        let source = "fn as_str(&self) -> Option<&str> {\n    match self {\n        Self::String(value) => Some(value),\n        _ => None,\n    }\n}\n";
        let explanation = crate::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(&spec, Some("fn as_str(&self) -> Option<&str>")).expect("synth");
        assert_eq!(
            made.body,
            "match self {\n    Self::String(value) => Some(value),\n    _ => None,\n}"
        );
    }

    #[test]
    fn an_if_else_value_round_trips() {
        let source = "fn float(value: f64) -> Self {\n    if value.is_finite() {\n        Self::Number(format!(\"{value:.6}\"))\n    } else {\n        Self::Null\n    }\n}\n";
        let explanation = crate::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(&spec, Some("fn float(value: f64) -> Self")).expect("synth");
        assert_eq!(
            made.body,
            "if value.is_finite() {\n    Self::Number(format!(\"{value:.6}\"))\n} else {\n    Self::Null\n}"
        );
    }

    #[test]
    fn a_let_else_pattern_binding_round_trips() {
        let source = "fn first(values: &[i64]) -> i64 {\n    let Some(value) = values.first() else {\n        return 0;\n    };\n    *value\n}\n";
        let explanation = crate::code_prose::explain_function(source).expect("explain");
        assert!(explanation.contains("Some(value)"), "{explanation}");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(&spec, Some("fn first(values: &[i64]) -> i64")).expect("synth");
        assert!(made.body.contains("let Some(value)"), "{}", made.body);
        assert!(made.body.contains("else"), "{}", made.body);
    }

    #[test]
    fn a_state_mutation_round_trips() {
        let source = "fn advance(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool) {\n    snake.insert(0, head);\n    if !grow {\n        snake.pop();\n    }\n}\n";
        let explanation = crate::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(
            &spec,
            Some("fn advance(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool)"),
        )
        .expect("synth");
        let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            squeeze(&made.body),
            squeeze("snake.insert(0, head); if !grow { snake.pop(); }")
        );
        assert_eq!(made.name, "advance");
        assert!(
            made.source
                .contains("if !grow {\n        snake.pop();\n    }")
        );
        // A value-returning signature cannot host a state body.
        assert!(
            synth_with(
                &spec,
                Some("fn advance(snake: &mut Vec<(i32, i32)>) -> i64")
            )
            .is_err()
        );
    }

    #[test]
    fn a_literal_operand_synthesizes() {
        let (name, spec) = project_request(
            "request",
            "add a function named score_for that returns eaten * 10",
        )
        .expect("compute");
        assert_eq!(name, "score_for");
        let made = synth_with(&spec, Some("fn score_for(eaten: i64) -> i64")).expect("synth");
        assert!(made.source.contains("10 * eaten"), "{}", made.source);
        assert!(made.source.contains("score_for(3), 30"), "{}", made.source);
    }

    #[test]
    fn a_filter_then_a_map_is_two_effects() {
        let (name, spec) = project_request(
            "request",
            "add a function named kept that keeps the values when x > 0 and maps each x to x * 2",
        )
        .expect("filter+map");
        assert_eq!(name, "kept");
        assert_eq!(
            spec.effects
                .iter()
                .map(|effect| effect.kind)
                .collect::<Vec<_>>(),
            ["filter", "map"]
        );
        let made =
            synth_with(&spec, Some("pub fn kept(values: &[i64]) -> Vec<i64>")).expect("synth");
        assert!(
            made.source
                .contains(".filter(|x| *x > 0).map(|x| x * 2).collect()"),
            "{}",
            made.source
        );
        assert!(made.source.contains(".filter("), "{}", made.source);
    }

    #[test]
    fn a_code_trace_and_a_prose_mechanism_share_the_effect_shape() {
        let code = project_code(
            "pages_of",
            "text.split(PAGE_MARKER).count().max(1)",
            &[("text", Value::Str("a\u{c}b".to_string()))],
            &consts(),
            &BTreeMap::new(),
        )
        .expect("code");
        assert_eq!(code.claim, "result = 2");
        assert!(code.effects.is_empty());

        let prose = project_prose("pump", "the pump stops when the pressure exceeds the limit")
            .expect("prose");
        assert!(prose.effects.iter().any(|effect| effect.kind == "guard"));
        assert!(prose.effects.iter().any(|effect| effect.kind == "action"));
        assert!(
            prose
                .effects
                .iter()
                .all(|effect| effect.span.source == "pump")
        );
    }
}
