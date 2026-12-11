//! The language-neutral synthesis body.
//!
//! `from_spec` is the one place a prose `Spec` becomes a program shape
//! (reduce, transform, compute). A language is an *emitter* for this body —
//! syntax only — not a second mechanism selector. `signature` derives the
//! parameter and return types from the shape, so an emitter never invents
//! them.

use crate::block::{identifier, mentions_word as word_mentions};
use crate::spec::Spec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reduction {
    Sum,
    Product,
    Max,
    Min,
    Count,
    /// The mean of the elements; the empty case is the stated identity.
    Average,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    /// A threshold and the element binding the sentence named. The binding is
    /// part of the mechanism, not the emitter's choice.
    Lt(String, Option<String>),
    Gt(String, Option<String>),
    /// An arbitrary code predicate over the element, e.g. `value % 2 == 0`,
    /// and the element binding the sentence named (when it did). Without it,
    /// the predicate's first identifier is the binding.
    Expr(String, Option<String>),
}

impl Filter {
    pub fn operator(&self) -> &'static str {
        match self {
            Filter::Lt(..) => "<",
            Filter::Gt(..) => ">",
            Filter::Expr(..) => "",
        }
    }

    pub fn threshold(&self) -> &str {
        match self {
            Filter::Lt(threshold, _) | Filter::Gt(threshold, _) => threshold,
            Filter::Expr(predicate, _) => predicate,
        }
    }

    /// The element the sentence bound. A predicate states it as its first
    /// identifier; a threshold carries it explicitly.
    pub fn binder(&self) -> Option<&str> {
        match self {
            Filter::Lt(_, binder) | Filter::Gt(_, binder) => binder.as_deref(),
            Filter::Expr(_, binder) => binder.as_deref().or_else(|| self.variable()),
        }
    }

    pub fn predicate(&self) -> Option<&str> {
        match self {
            Filter::Expr(predicate, _) => Some(predicate),
            _ => None,
        }
    }

    /// The predicate over the element's value: a leading `*value` is the
    /// source adapter's reference dereference, not part of the value.
    pub fn value_predicate(&self) -> Option<String> {
        let predicate = self.predicate()?;
        let var = self.variable()?;
        let deref = format!("*{var}");
        Some(match predicate.strip_prefix(&deref) {
            Some(rest) => format!("{var}{rest}"),
            None => predicate.to_string(),
        })
    }

    /// Whether the source kept the element by reference: its first use is a
    /// field, index, or method receiver (`flow.dimension`), so the closure
    /// binds `&Item` directly. A value use (`value % 2`), a deref (`*value`),
    /// or a negation destructures it instead.
    /// Returns `true` when `before != Some('*') && matches!(after, Some('.' | '['))`.
    pub fn by_ref(&self) -> bool {
        let Some(predicate) = self.predicate() else {
            return false;
        };
        let Some(var) = self.variable() else {
            return false;
        };
        let Some(at) = predicate.find(var) else {
            return false;
        };
        let before = predicate[..at].trim_end().chars().last();
        let after = predicate[at + var.len()..].chars().next();
        before != Some('*') && matches!(after, Some('.' | '['))
    }

    /// The element variable of a predicate: the first identifier that is
    /// not a macro (`matches!`) or a call (`is_keyword(`). The macro or
    /// function name is syntax, not the element.
    pub fn variable(&self) -> Option<&str> {
        // The sentence's binding wins over the predicate's first identifier —
        // a threshold filter states it too (`keeps each value in values when
        // value > 0`), not only an expression predicate.
        if let Filter::Lt(_, Some(binder)) | Filter::Gt(_, Some(binder)) = self {
            return Some(binder);
        }
        if let Filter::Expr(_, Some(binder)) = self {
            return Some(binder);
        }
        let predicate = self.predicate()?;
        let mut at = 0usize;
        while at < predicate.len() {
            let ch = predicate[at..].chars().next()?;
            if !(ch.is_ascii_alphabetic() || ch == '_') {
                at += ch.len_utf8();
                continue;
            }
            let rest = &predicate[at..];
            let end = rest
                .char_indices()
                .find(|(_, ch)| !(ch.is_ascii_alphanumeric() || *ch == '_'))
                .map(|(at, _)| at)
                .unwrap_or(rest.len());
            let after = rest[end..].trim_start();
            if !after.starts_with('!') && !after.starts_with('(') {
                return Some(&rest[..end]);
            }
            at += end;
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transform {
    pub collection: String,
    pub filter: Option<Filter>,
    pub map: Option<(String, String)>,
    /// The map's closure receives a reference (a fold read off the source's
    /// own `&T` iteration) rather than a copied element (a request written in
    /// values). The two spellings differ by `.copied()`.
    pub map_ref: bool,
    /// The mapped element may fail (`item.as_int()?`): the reduction collects
    /// a `Result` and the writer wraps it in `Ok(…?)`.
    pub fallible: bool,
    /// The source chain wrote `.copied()`: an explicit form, not derived from
    /// the type (a reference element may be iterated without copying too).
    pub copied: bool,
    /// The sentence states `cloned`: the element is cloned into an owned
    /// collection. The chain writes `.cloned()`, where a copied element would
    /// be copied before the filter instead.
    pub cloned: bool,
    /// The statements the collection depends on: the clauses of the sequence
    /// whose value tail is the reduction (`binds `res` to …; binds `data` to
    /// …; returns the count of `data``). The reduction is the body's value;
    /// this prefix is the block before it, in the sentence's order.
    pub prefix: Vec<crate::block::Stmt>,
    /// The reduction's binder pair when the sentence states one
    /// (`with binders `sum` and `x``). It is the closure the source wrote, so
    /// a writer that must name one uses it instead of inventing `(a, b)`; an
    /// emitter with a builtin (`sum`, `.sum()`) ignores it.
    pub binders: Option<(String, String)>,
}

/// Replace whole-identifier occurrences of `name` with `canonical`, leaving a
/// field/method name (`.name`) and a quoted text alone. A missed rename is a
/// missed identity; a false rename is a false identity, so quoted text is never
/// touched and `.name` is not a binder read.
fn rename_binder(text: &str, name: &str, canonical: &str) -> String {
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        || text.contains('"')
        || text.contains('\'')
        || text.contains('`')
    {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0usize;
    while at < text.len() {
        if text[at..].starts_with(name) {
            let before = text[..at].chars().next_back();
            let after = text[at + name.len()..].chars().next();
            let skip = before.is_some_and(|ch| {
                ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == ':'
            }) || after.is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
            if !skip {
                out.push_str(canonical);
                at += name.len();
                continue;
            }
        }
        let ch = text[at..].chars().next().expect("in bounds");
        out.push(ch);
        at += ch.len_utf8();
    }
    out
}

impl Filter {
    /// Rename the element binding inside the predicate/threshold and canonicalise
    /// the stored binding, so the key does not depend on the source's name.
    fn rename(&mut self, name: &str, canonical: &str) {
        match self {
            Filter::Lt(threshold, binder) | Filter::Gt(threshold, binder) => {
                *threshold = rename_binder(threshold, name, canonical);
                if binder.as_deref() == Some(name) {
                    *binder = Some(canonical.to_string());
                }
            }
            Filter::Expr(predicate, binder) => {
                *predicate = rename_binder(predicate, name, canonical);
                *binder = Some(canonical.to_string());
            }
        }
    }
}

impl Transform {
    /// Erase the spelling fields the operation does not depend on: the prefix
    /// statements, the closure's binders, and the source's `copied`/`cloned`/
    /// `map_ref` forms. The canonical key compares operations, not spellings.
    fn clear_spelling(&mut self) {
        self.prefix.clear();
        self.binders = None;
        self.map_ref = false;
        self.copied = false;
        self.cloned = false;
        if let Some(binder) = self
            .filter
            .as_ref()
            .and_then(Filter::binder)
            .map(str::to_string)
            && let Some(filter) = &mut self.filter
        {
            filter.rename(&binder, "_0");
        }
        if let Some((param, value)) = &mut self.map {
            *value = rename_binder(value, param, "_0");
            *param = "_0".to_string();
        }
    }

    /// A map value that reads the element (`item.cents`, `item.label()`) borrows
    /// it; a value that computes (`x * 2`) yields an owned element. Only the
    /// computing form needs the element copied before the reduction.
    /// Returns `true` when `rest.starts_with('.') || rest.starts_with('[')`.
    pub fn map_borrows(&self) -> bool {
        let Some((param, value)) = &self.map else {
            return false;
        };
        let Some(rest) = value.trim_start().strip_prefix(param.as_str()) else {
            return false;
        };
        rest.starts_with('.') || rest.starts_with('[')
    }
}

/// An exact integer identity: `0`, `0usize`, `0i64`, `1`, ...; a float, a
/// non-identity, or an expression is refused.
pub(crate) fn exact_integer(text: &str, want: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.contains('.') || text.contains(['f', 'F']) {
        return None;
    }
    let digits: String = text.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    let suffix = &text[digits.len()..];
    let allowed = [
        "", "usize", "u8", "u16", "u32", "u64", "u128", "i8", "i16", "i32", "i64", "i128",
    ];
    if digits.is_empty() || !allowed.contains(&suffix) {
        return None;
    }
    (digits == want).then(|| digits.to_string())
}

/// The accumulator name of a `let` declaration: `mut count`, `count: usize`.
fn accumulator_name(decl: &str) -> String {
    let text = decl.trim().strip_prefix("mut ").unwrap_or(decl.trim());
    text.split(':').next().unwrap_or(text).trim().to_string()
}

/// A word occurrence, not a substring: `n` is not mentioned by `count`.
/// A single-accumulator loop is a reduce operation. The emitted body stays the
/// `Sequence`; this is the canonical key/operation identity, not a rewrite.
/// Soundness: an exact integer identity (`0`/`0usize`, `1`/`1usize`), one
/// optional guard that does not mention the accumulator, no second statement,
/// no `break`/`continue`/`return`, and the tail is the accumulator itself.
/// Floats, non-identity seeds, multi-accumulators, and a prefixed or transformed
/// loop are refused by returning `None`.
fn canonical_sequence_reduce(stmts: &[crate::block::Stmt], tail: Option<&str>) -> Option<Body> {
    use crate::block::{Expr, Stmt};
    if stmts.len() != 2 {
        return None;
    }
    let Stmt::Let {
        decl, value: seed, ..
    } = &stmts[0]
    else {
        return None;
    };
    let Stmt::Loop {
        pattern,
        iter,
        body,
        completion: None,
        ..
    } = &stmts[1]
    else {
        return None;
    };
    if body.len() != 1 {
        return None;
    }
    let acc = accumulator_name(decl);
    if acc.is_empty() {
        return None;
    }
    let tail = tail?.trim();
    if tail != acc || word_mentions(iter, &acc) {
        return None;
    }
    let (mutate, guard) = match &body[0] {
        Stmt::Mutate { .. } => (&body[0], None),
        Stmt::When {
            cond,
            then,
            otherwise,
            ..
        } if otherwise.is_empty() && then.len() == 1 => (&then[0], Some(cond.as_str())),
        _ => return None,
    };
    let Stmt::Mutate {
        collection,
        op,
        value,
        guard: inner,
        ..
    } = mutate
    else {
        return None;
    };
    if collection.trim() != acc {
        return None;
    }
    let guard = guard.or_else(|| inner.as_ref().map(|cond| cond.text.as_str()));
    if let Some(guard) = guard
        && (word_mentions(guard, &acc)
            || ["break", "continue", "return"]
                .iter()
                .any(|cue| guard.contains(cue)))
    {
        return None;
    }
    let rhs = value.as_ref().map(Expr::text).unwrap_or("");
    if rhs.is_empty() || word_mentions(rhs, &acc) || rhs.contains([';', '{', '}']) {
        return None;
    }
    let element = rhs.trim().trim_start_matches('*').trim();
    let (reduction, want) = match op {
        StateRelation::Add if element == "1" => (Reduction::Count, "0"),
        StateRelation::Add => (Reduction::Sum, "0"),
        StateRelation::Multiply => (Reduction::Product, "1"),
        _ => return None,
    };
    let identity = exact_integer(seed.text(), want)?;
    let map = (reduction != Reduction::Count && element != pattern.trim())
        .then(|| (pattern.trim().to_string(), element.to_string()));
    let filter = guard.map(|cond| {
        Filter::Expr(
            cond.replace(&format!("*{}", pattern.trim()), pattern.trim()),
            Some(pattern.trim().to_string()),
        )
    });
    Some(Body::Reduce {
        collection: iter.trim().to_string(),
        reduction,
        transform: Transform {
            collection: iter.trim().to_string(),
            filter,
            map,
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        },
        identity: Some(identity),
    })
}

/// A fold whose operator and identity are the source's own:
/// `xs.reduce((a, b) => a + f(b), "")`. The parts are the sentence's; no
/// operator table decides them, so any associative binary expression folds.
impl Body {
    /// The canonical operation this body is, or the named reason it is not one.
    ///
    /// The census uses this to separate a body that *is* an operation from a
    /// restatement, a quote, a control selection, or an effect. The reason is
    /// part of the measurement, not a fallback: `quote` and `restate` are the
    /// projection's named refusals, and a new variant must choose a side here.
    pub fn operation(&self) -> Result<&'static str, &'static str> {
        Ok(match self {
            Body::FoldBy(_) => "fold_by",
            Body::Reduce { .. } => "reduce",
            Body::Transform(_) => "transform",
            Body::GroupBy { .. } => "group_by",
            Body::Dedup { .. } => "dedup",
            Body::FilterMap { .. } => "filter_map",
            Body::Quantify { .. } => "quantify",
            Body::First { .. } => "first",
            Body::FirstIndex { .. } => "first_index",
            Body::ArgMin { .. } => "argmin",
            Body::Fold {
                method,
                init,
                acc,
                tail,
                prefix,
                ..
            } => {
                // A plain sum/product/count fold with the operation's identity
                // is the reduce operation; a tailed or prefixed fold is a
                // different body. This is the operation identity, not a
                // rewrite: the emitted body keeps the loop.
                let plain = acc.is_none() && tail.is_none() && prefix.is_empty();
                let reduce = match method.as_str() {
                    "sum" | "count" => exact_integer(init, "0").is_some(),
                    "product" => exact_integer(init, "1").is_some(),
                    _ => false,
                };
                if plain && reduce { "reduce" } else { "fold" }
            }
            Body::Recover { .. } => "recover",
            Body::Render { .. } => "render",
            Body::Join { .. } => "join",
            Body::ListJoin { .. } => "list_join",
            Body::Leaf(leaf) => return leaf.op.operation(),
            Body::Fallback { .. } => "fallback",
            Body::FilterJoin { .. } => "filter_join",
            // A statement run whose value is an operation is that operation;
            // the prefix is the source's statements, not a second mechanism.
            Body::SequenceBody { tail, .. } => return tail.operation(),
            Body::Compute { .. } => return Err("compute"),
            Body::State(_) => return Err("state"),
            Body::Guards { .. } => return Err("control"),
            Body::Restate { .. } => return Err("restate"),
            Body::Quote { .. } => return Err("quote"),
            Body::ValueReturn { .. } => return Err("control"),
            Body::ValueDispatch { .. } => return Err("control"),
            // A statement run with a loop is loop-bearing, not a flat
            // sequence: the distinction is the operation-bearing denominator,
            // not a claim that the loop is already an operation.
            Body::Sequence { stmts, tail, .. } => {
                if canonical_sequence_reduce(stmts, tail.as_deref()).is_some() {
                    return Ok("reduce");
                }
                if stmts.iter().any(|stmt| {
                    matches!(
                        stmt,
                        crate::block::Stmt::Loop { .. } | crate::block::Stmt::While { .. }
                    )
                }) {
                    return Err("loop");
                }
                return Err("sequence");
            }
            Body::LoopThen {
                seed,
                pattern,
                value,
                steps,
                tail,
                ..
            } => {
                if steps.is_empty()
                    && tail.trim() == seed.trim()
                    && value.trim() != pattern.trim()
                    && crate::code_source::is_expression(value)
                {
                    return Ok("reduce");
                }
                return Err("loop");
            }
        })
    }

    /// A spelling-erased key: two bodies that denote the same operation but
    /// differ in a prefix, a closure binder, or a source `copied`/`cloned`
    /// form project to the same key. The first certificate uses this identity;
    /// the receipt can recompute it from the body.
    pub fn key(&self) -> String {
        self.lower().key()
    }

    /// The canonical algebraic term this body is. Spelling is cleared first;
    /// the lowering is total, so a new `Body` variant must choose a primitive.
    pub fn lower(&self) -> crate::core_ir::CoreIR {
        let mut body = self.clone();
        body.clear_spelling();
        crate::core_ir::lower_body(&body)
    }

    fn clear_spelling(&mut self) {
        // A guard-return is the value-return operation in the key only: the
        // emitted body keeps the source's `if C { return V; } T` form. A
        // sequence with any other statement is not this value.
        if let Body::Sequence {
            stmts, tail: None, ..
        } = self
            && stmts.len() == 2
            && let (
                crate::block::Stmt::ReturnIf { cond, value, .. },
                crate::block::Stmt::Return {
                    value: otherwise, ..
                },
            ) = (&stmts[0], &stmts[1])
            && !cond.trim().is_empty()
            && !value.trim().is_empty()
            && !otherwise.trim().is_empty()
        {
            *self = Body::ValueReturn {
                arms: vec![(cond.clone(), value.clone())],
                default: otherwise.clone(),
            };
            return;
        }
        // The same operation with the tail as the else: `if C { return V; } T`.
        if let Body::Sequence {
            stmts,
            tail: Some(tail),
            ..
        } = self
            && stmts.len() == 1
            && let crate::block::Stmt::ReturnIf { cond, value, .. } = &stmts[0]
            && !cond.trim().is_empty()
            && !value.trim().is_empty()
            && !tail.trim().is_empty()
        {
            *self = Body::ValueReturn {
                arms: vec![(cond.clone(), value.clone())],
                default: tail.clone(),
            };
            return;
        }
        match self {
            Body::Reduce { transform, .. } => transform.clear_spelling(),
            Body::ArgMin { transform, key, .. } => {
                transform.clear_spelling();
                key.1 = rename_binder(&key.1, &key.0, "_0");
                key.0 = "_0".to_string();
            }
            Body::Transform(transform) => transform.clear_spelling(),
            Body::FilterMap { param, value, .. } => {
                *value = rename_binder(value, param, "_0");
                *param = "_0".to_string();
            }
            Body::GroupBy { item, key, .. } => {
                *key = rename_binder(key, item, "_0");
                *item = "_0".to_string();
            }
            Body::Dedup { item, .. } => {
                *item = "_0".to_string();
            }
            Body::FoldBy(fold) => {
                fold.value = rename_binder(&fold.value, &fold.binder_a, "_0");
                fold.value = rename_binder(&fold.value, &fold.binder_b, "_1");
                fold.binder_a = "_0".to_string();
                fold.binder_b = "_1".to_string();
            }
            Body::Quantify {
                pattern, condition, ..
            } => {
                *condition = rename_binder(condition, pattern, "_0");
                *pattern = "_0".to_string();
            }
            Body::First {
                item, condition, ..
            }
            | Body::FirstIndex {
                item, condition, ..
            } => {
                let reference = item.starts_with('&');
                let binder = item.trim_start_matches('&');
                *condition = rename_binder(condition, binder, "_0");
                *item = if reference {
                    "&_0".to_string()
                } else {
                    "_0".to_string()
                };
            }
            Body::Render {
                param,
                value,
                separator,
                ..
            } => {
                *value = rename_binder(value, param, "_0");
                *param = "_0".to_string();
                *separator = separator_key(separator);
            }
            Body::Join { separator, .. } | Body::ListJoin { separator, .. } => {
                *separator = separator_key(separator);
            }
            Body::Leaf(leaf) => leaf.clear_spelling(),
            Body::FilterJoin {
                param,
                condition,
                map,
                separator,
                ..
            } => {
                *condition = rename_binder(condition, param, "_0");
                *param = "_0".to_string();
                *separator = separator_key(separator);
                if let Some((map_param, map_value)) = map {
                    *map_value = rename_binder(map_value, map_param, "_1");
                    *map_param = "_1".to_string();
                }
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
            } => {
                // A bare mapped accumulation is the reduce with a map; a
                // continuation (steps or a transformed tail) stays a loop.
                if steps.is_empty()
                    && tail.trim() == seed.trim()
                    && value.trim() != pattern.trim()
                    && crate::code_source::is_expression(value)
                {
                    let reduction = if *sum {
                        Reduction::Sum
                    } else {
                        Reduction::Product
                    };
                    let identity = exact_integer(init, if *sum { "0" } else { "1" })
                        .unwrap_or_else(|| init.clone());
                    *self = Body::Reduce {
                        collection: iter.clone(),
                        reduction,
                        transform: Transform {
                            collection: iter.clone(),
                            filter: None,
                            map: Some((pattern.clone(), value.clone())),
                            map_ref: false,
                            fallible: false,
                            copied: false,
                            cloned: false,
                            prefix: Vec::new(),
                            binders: None,
                        },
                        identity: Some(identity),
                    };
                    self.clear_spelling();
                    return;
                }
                *value = rename_binder(value, pattern, "_0");
                *tail = rename_binder(tail, pattern, "_0");
                *pattern = "_0".to_string();
            }
            Body::Fold {
                iter,
                method,
                init,
                acc,
                tail,
                prefix,
            } => {
                // A plain fold with the operation's own identity is the same
                // operation as a reduce: `sum` with `0`, `product` with `1`.
                // The key, not the emitted body, is normalized; a fold with a
                // tail, an accumulator, or a prefix is a different body.
                if acc.is_none() && tail.is_none() && prefix.is_empty() {
                    let reduction = match method.as_str() {
                        "sum" => exact_integer(init, "0").map(|_| Reduction::Sum),
                        "product" => exact_integer(init, "1").map(|_| Reduction::Product),
                        "count" => exact_integer(init, "0").map(|_| Reduction::Count),
                        _ => None,
                    };
                    if let Some(reduction) = reduction {
                        let identity =
                            exact_integer(init, if method == "product" { "1" } else { "0" })
                                .unwrap_or_else(|| init.clone());
                        *self = Body::Reduce {
                            collection: iter.clone(),
                            reduction,
                            transform: Transform {
                                collection: iter.clone(),
                                filter: None,
                                map: None,
                                map_ref: false,
                                fallible: false,
                                copied: false,
                                cloned: false,
                                prefix: Vec::new(),
                                binders: None,
                            },
                            identity: Some(identity),
                        };
                        return;
                    }
                }
                if let (Some(acc), Some(tail)) = (acc, tail) {
                    *tail = rename_binder(tail, acc, "_0");
                    *acc = "_0".to_string();
                }
            }
            Body::Guards { arms, otherwise } => {
                for (_, outcome) in arms.iter_mut() {
                    *outcome = numeric_spelling(outcome);
                }
                *otherwise = numeric_spelling(otherwise);
            }
            Body::ValueReturn { arms, default } => {
                for (_, value) in arms.iter_mut() {
                    *value = numeric_spelling(value);
                }
                *default = numeric_spelling(default);
            }
            Body::Sequence { stmts, tail, .. } => {
                if let Some(mut reduce) = canonical_sequence_reduce(stmts, tail.as_deref()) {
                    reduce.clear_spelling();
                    *self = reduce;
                }
            }
            // A sequence's statements own binders the key does not yet
            // alpha-normalise; a named gap, never a silent merge.
            _ => {}
        }
    }
}

/// A key-only spelling law: an integer literal added on the left of a bare
/// name is the same addition as the name plus the literal (`2 + sign` and
/// `sign + 2`). The emitted body keeps the source order; this is the identity
/// the paired fixture compares, not a rewrite. A float literal, a string, a
/// call, or a longer expression is not normalized, because a general
/// commutative law is unsound.
fn numeric_spelling(text: &str) -> String {
    let text = text.trim();
    let mut depth = 0i32;
    let mut plus = None;
    let mut quote: Option<char> = None;
    for (index, ch) in text.char_indices() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '+' if depth == 0 => {
                if plus.is_some() {
                    return text.to_string();
                }
                plus = Some(index);
            }
            _ => {}
        }
    }
    let Some(index) = plus else {
        return text.to_string();
    };
    let left = text[..index].trim();
    let right = text[index + 1..].trim();
    let integer = |part: &str| !part.is_empty() && part.chars().all(|ch| ch.is_ascii_digit());
    let name = |part: &str| {
        let mut chars = part.chars();
        matches!(chars.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
            && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
    };
    if integer(left) && name(right) {
        format!("{right} + {left}")
    } else {
        text.to_string()
    }
}

/// A separator's spelling, not its value. The adapters already resolve the
/// punctuation words; the key must use the same table or a prose `comma` and
/// a code `", "` are different operations.
fn separator_key(separator: &str) -> String {
    match separator.trim() {
        "comma" => "\", \"".to_string(),
        "semicolon" => "\";\"".to_string(),
        "space" => "\" \"".to_string(),
        "pipe" => "\"|\"".to_string(),
        "newline" => "\"\\n\"".to_string(),
        other => other.to_string(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldBy {
    pub collection: String,
    pub binder_a: String,
    pub binder_b: String,
    pub value: String,
    pub identity: String,
}

/// What a keyed minimum returns: the element itself, or its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgTarget {
    Element,
    Index,
}

/// Which equal minimum wins. `min_by` keeps the first in every adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tie {
    First,
    Last,
}

/// The keys a partial order admits. `BelowPosInf` is the exact domain of
/// `distance = +INFINITY; if d < distance`: it excludes NaN and an overflowed
/// `+INFINITY`, which is what makes `partial_cmp` total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDomain {
    NotNan,
    BelowPosInf,
    Finite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyOrder {
    Total,
    Partial(KeyDomain),
}

/// The value when no key is admitted: a partial result, or the loop's first
/// index (the unmoved `best = 0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoWinner {
    Partial,
    FirstIndex,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    FoldBy(FoldBy),
    Reduce {
        collection: String,
        reduction: Reduction,
        transform: Transform,
        /// The operation's identity, as the sentence states it. `None` means
        /// the reduction is partial: `min`/`max` over an empty collection
        /// returns `None`, not an invented `0`.
        identity: Option<String>,
    },
    /// A fold that partitions a collection by a key: the empty map, then each
    /// item appended under `key(item)`. One operation; the map spelling is
    /// each language's.
    GroupBy {
        collection: String,
        item: String,
        key: String,
    },
    /// A fold that keeps the first occurrence of each item, in source order.
    /// One operation; a `BTreeSet` guard is one spelling.
    Dedup {
        collection: String,
        item: String,
    },
    Transform(Transform),
    /// A fallible map over a collection: the value is an Option; Some(v) is
    /// kept as v, None is dropped. One pass, one call per element (decision
    /// 0182).
    FilterMap {
        collection: String,
        param: String,
        value: String,
    },
    Compute {
        left: String,
        op: String,
        right: String,
    },
    /// A sequence of element mutations on a mutable collection.
    State(Vec<StateStep>),
    /// A guard chain: `(condition, outcome)` arms and one `otherwise`.
    Guards {
        arms: Vec<(String, String)>,
        otherwise: String,
    },
    /// Bindings in order, then the returned tail. The expressions are the
    /// explanation's quoted spans; the law composes them, it does not derive
    /// them.
    Restate {
        steps: Vec<(String, String)>,
        tail: String,
    },
    /// A quantification: `xs.iter().any(|x| cond)` / `.all(…)`. The same node
    /// is a prose quantifier (`any A is B`) and a code fold.
    Quantify {
        any: bool,
        pattern: String,
        iter: String,
        condition: String,
    },
    /// The first element satisfying a condition, or the stated default. One
    /// row, two spellings: a Rust `find`/loop, a TypeScript `.find`.
    First {
        item: String,
        collection: String,
        condition: String,
        default: String,
    },
    /// The index of the first element satisfying a condition, with the
    /// stated integer empty value. Rust `.position`, TypeScript `.findIndex`.
    FirstIndex {
        item: String,
        collection: String,
        condition: String,
        default: String,
    },
    /// A body that is one code-shaped expression.
    Quote {
        value: String,
    },
    /// A keyed minimum: the element or its index, with the stated tie, key
    /// domain, and no-winner policy. The key is compared, never returned. The
    /// empty guard and the tail stay in the enclosing sequence.
    ArgMin {
        transform: Transform,
        /// `(binding, key expression)`.
        key: (String, String),
        target: ArgTarget,
        tie: Tie,
        order: KeyOrder,
        no_winner: NoWinner,
    },
    /// A fold over a slice: the reduction, its identity, and the accumulator
    /// tail when the sentence continues. One row, two spellings.
    Fold {
        iter: String,
        /// `sum` or `product`.
        method: String,
        /// The identity the sentence states; TypeScript needs it, Rust does
        /// not. Cleaned of the sentence fence at the builder.
        init: String,
        /// The accumulator binding, when the fold continues into a tail.
        acc: Option<String>,
        /// The tail term over the accumulator, cleaned of its fence.
        tail: Option<String>,
        /// Bindings stated before the accumulator, in the sentence's order:
        /// `(keyword, name, value)`. A fold with a tail may use them, and the
        /// source stated them, so the writer states them too.
        prefix: Vec<(String, String, String)>,
    },
    /// A value return: a conditional expression as the body's value. One row,
    /// three spellings — an `if`/`else` expression, an early-return chain, or a
    /// refusal where the language has neither.
    ValueReturn {
        /// `(condition, value)` in source order.
        arms: Vec<(String, String)>,
        default: String,
    },
    ValueDispatch {
        scrutinee: String,
        arms: Vec<(String, String)>,
        default: Option<String>,
    },
    /// A fallible value with a fallback: the value, or the fallback when the
    /// attempt raises the named exception. One law; each language spells it
    /// (`try`/`except`, `unwrap_or`, `??`).
    Recover {
        attempt: String,
        error: String,
        fallback: String,
    },
    /// A map and a join: `xs.map(f).join(sep)`. One law, two spellings
    /// (`.collect::<Vec<_>>().join`, `.join`).
    Render {
        collection: String,
        param: String,
        value: String,
        separator: String,
    },
    /// A join with no element law: `xs.join(sep)`. The map is the identity,
    /// so there is no closure to state and no element value to read back.
    Join {
        collection: String,
        separator: String,
    },
    /// A literal list joined: `[a, b, c].join(sep)`. The values are the
    /// source's own expressions; the join is the separator's.
    ListJoin {
        values: Vec<String>,
        separator: String,
    },
    /// A nullish fallback: the first present value, or the default. Each value
    /// is an expression that may be absent; the default is a value.
    Fallback {
        values: Vec<String>,
        default: String,
    },
    /// A filter and a join: `xs.filter(p).join(sep)`. The predicate is the
    /// element law; the copy form is stated because the collect owns the
    /// elements the join consumes.
    FilterJoin {
        collection: String,
        param: String,
        condition: String,
        /// The projection between the filter and the join, when the sentence
        /// states one: `filter(…).map(…).join(…)`.
        map: Option<(String, String)>,
        separator: String,
    },
    /// A run of statements and a returned tail (or none, for a unit body).
    Sequence {
        stmts: Vec<crate::block::Stmt>,
        tail: Option<String>,
        /// The tail's terminator, when the source wrote one. A JSX or generic
        /// tail may be open; the writer then omits the `;`.
        tail_terminator: crate::block::Terminator,
    },
    /// A statement run whose value is a declared mechanism body. The tail is
    /// the body itself, so each adapter spells its own syntax; a string tail
    /// would put one language's spelling in the shared IR.
    SequenceBody {
        stmts: Vec<crate::block::Stmt>,
        tail: Box<Body>,
    },
    /// A loop that accumulates, then bindings and a returned tail.
    LoopThen {
        seed: String,
        init: String,
        pattern: String,
        iter: String,
        sum: bool,
        value: String,
        steps: Vec<(String, String)>,
        tail: String,
    },
    /// A leaf operation: one named `CoreIR::App`, its arguments as data. The
    /// name is a table entry, not an engine mechanism.
    Leaf(Leaf),
}

/// The leaf operations: idioms with no engine mechanism beyond a named
/// `CoreIR::App`. The name is data, so a new leaf idiom is a table entry in
/// each adapter, not a new engine arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeafOp {
    Scan,
    LastSegment,
    PathTail,
    GuardedJoin,
    JsonPairs,
    EmptyDefault,
    Utf8Slice,
    WriteBackwards,
    QuotientRemainder,
    DigitCount,
}

impl LeafOp {
    pub fn name(self) -> &'static str {
        match self {
            LeafOp::Scan => "scan",
            LeafOp::LastSegment => "last_segment",
            LeafOp::PathTail => "path_tail",
            LeafOp::GuardedJoin => "guarded_join",
            LeafOp::JsonPairs => "json_pairs",
            LeafOp::EmptyDefault => "empty_default",
            LeafOp::Utf8Slice => "utf8_slice",
            LeafOp::WriteBackwards => "write_backwards",
            LeafOp::QuotientRemainder => "quotient_remainder",
            LeafOp::DigitCount => "digit_count",
        }
    }

    /// The census class: an operation's name, or the reason it is not one.
    pub fn operation(self) -> Result<&'static str, &'static str> {
        match self {
            LeafOp::WriteBackwards => Err("effect"),
            other => Ok(other.name()),
        }
    }
}

/// One leaf argument, as the source states it: a value expression, the place
/// the operation writes, or the value/exclusion pairs of a guarded join.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeafArg {
    Value(String),
    Place(String),
    Terms(Vec<(String, String)>),
}

/// A leaf operation and its arguments. One lowering: `App(op, args)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaf {
    pub op: LeafOp,
    pub args: Vec<LeafArg>,
}

impl Leaf {
    /// The value expression at `at`. A caller that has the wrong shape gets a
    /// refusal, never a panic and never an invented argument.
    pub fn value(&self, at: usize) -> Result<&str, String> {
        match self.args.get(at) {
            Some(LeafArg::Value(value)) => Ok(value),
            _ => Err(format!("{} has no value at {at}", self.op.name())),
        }
    }

    pub fn place(&self, at: usize) -> Result<&str, String> {
        match self.args.get(at) {
            Some(LeafArg::Place(place)) => Ok(place),
            _ => Err(format!("{} has no place at {at}", self.op.name())),
        }
    }

    pub fn terms(&self, at: usize) -> Result<&[(String, String)], String> {
        match self.args.get(at) {
            Some(LeafArg::Terms(terms)) => Ok(terms),
            _ => Err(format!("{} has no terms at {at}", self.op.name())),
        }
    }

    fn clear_spelling(&mut self) {
        if self.op == LeafOp::GuardedJoin
            && let Some(LeafArg::Value(separator)) = self.args.get_mut(1)
        {
            *separator = separator_key(separator);
        }
    }
}

impl Leaf {
    /// The leaf operation named by `name`, for a table keyed by the lowered
    /// name.
    pub fn op_named(name: &str) -> Option<LeafOp> {
        [
            LeafOp::Scan,
            LeafOp::LastSegment,
            LeafOp::PathTail,
            LeafOp::GuardedJoin,
            LeafOp::JsonPairs,
            LeafOp::EmptyDefault,
            LeafOp::Utf8Slice,
            LeafOp::WriteBackwards,
            LeafOp::QuotientRemainder,
            LeafOp::DigitCount,
        ]
        .into_iter()
        .find(|op| op.name() == name)
    }
}

/// One element mutation, with the guard that scopes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateStep {
    pub collection: String,
    pub relation: StateRelation,
    pub value: String,
    /// The value came from a quoted span, so it is code (decision 0180).
    pub code: bool,
    pub guard: Option<StateGuard>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateGuard {
    pub subject: String,
    pub negated: bool,
    /// The source wrote the guard without brackets (`when c, then x`).
    pub braced: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateRelation {
    InsertFront,
    Append,
    DropLast,
    DropFirst,
    /// `x = v`: a rebinding, the seed or step of a fold.
    Set,
    /// `t += v` on a place: the sentence names the verb, so both `t += v` and
    /// `t = t + v` keep their spelling.
    Add,
    Subtract,
    Multiply,
    Divide,
    /// `t += v` on text: accumulation, one value at a time.
    AppendText,
}

impl StateRelation {
    /// The relation a state clause names. One table for both the sequence and
    /// the state-body projection, so a relation cannot exist in one only.
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "append" => Self::Append,
            "insert_front" => Self::InsertFront,
            "drop_last" => Self::DropLast,
            "drop_first" => Self::DropFirst,
            "set" => Self::Set,
            "add" => Self::Add,
            "subtract" => Self::Subtract,
            "multiply" => Self::Multiply,
            "divide" => Self::Divide,
            "append_text" => Self::AppendText,
            _ => return None,
        })
    }

    /// Whether the relation writes a place by a compound operator.
    fn compound(self) -> bool {
        matches!(
            self,
            Self::Add | Self::Subtract | Self::Multiply | Self::Divide
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Int,
    /// A partial integer result (`Option<i64>`, `number | null`): `min`/`max`
    /// over an empty collection.
    OptionInt,
    /// A real number: `f64` in Rust, `number` in TypeScript.
    Float,
    IntSlice,
    /// A slice of reals: `&[f64]` in Rust, `number[]` in TypeScript.
    FloatSlice,
    Bool,
    /// A string (`String`, `string`, `str`).
    String,
    /// A body that returns nothing (`()`).
    Unit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub params: Vec<(String, Type)>,
    pub ret: Type,
}

/// The statement tree a spec denotes, or a named refusal. This is the entry
/// the emitters are moving to: one spec, one block, one inverse.
pub fn from_spec_block(spec: &Spec) -> Result<crate::block::Block, String> {
    crate::block::Block::from_spec(spec)
}

/// The expression-shaped view of a spec. It exists for the bodies a language
/// spells as an *expression* (`Fold`, `ValueDispatch`, `Quote`, `Compute`, a
/// quantifier); every statement shape is the block's.
pub fn from_spec(spec: &Spec) -> Result<Body, String> {
    if expression_shaped(spec) {
        return body_from_spec(spec);
    }
    // An open tail has no `Block` slot: keep the body the spec built, so the
    // writer sees the source's terminator instead of a default `;`.
    let body = body_from_spec(spec)?;
    if let Body::Sequence {
        tail_terminator: crate::block::Terminator::Open,
        ..
    } = &body
    {
        crate::block::Block::from_body(&body)?.validate()?;
        return Ok(body);
    }
    from_spec_block(spec)?.to_body()
}

/// A quantifier or a dispatch is one expression node, whichever emitter asks:
/// the block lowering has no statement for it, so it must not fall through to a
/// sequence.
fn expression_shaped(spec: &Spec) -> bool {
    spec.effects.iter().any(|effect| {
        matches!(
            effect.kind,
            // A conditional chain is an expression node: the value-return row,
            // not a statement block. Composed bodies (bindings and a chain) are
            // built by the row's own sequence path.
            "any"
                | "all"
                | "first"
                | "first_index"
                | "argmin_index"
                | "argmin_element"
                | "join"
                | "list_join"
                | "scan"
                | "last_segment"
                | "path_tail"
                | "guarded_join"
                | "json_pairs"
                | "empty_default"
                | "utf8_slice"
                | "write_backwards"
                | "fallback"
                | "fallback_default"
                | "fold"
                | "match_value"
                | "case"
                | "if_value"
                | "if_value_block"
                | "recover"
                | "quote"
                | "digit_count"
        )
    })
}

/// The shape parsing, before the block structure and its validation.
/// Apply a type hint to the binding it names: binds x to v becomes
/// binds x: T to v, so every emitter writes the annotation it was given.
fn annotate_binds(spec: &Spec) -> Spec {
    // The hint's subject may be written with its declaration keyword
    // (`declares `let items` to be `T``), while the binding carries the bare
    // name; the name is the identity, the keyword is the emitter's.
    let name_of = |text: &str| crate::code_source::declaration(text).1;
    let mut spec = spec.clone();
    let mut pending: Option<(String, String)> = None;
    let mut keep = Vec::new();
    for effect in spec.effects.drain(..) {
        if effect.kind == "type_hint" {
            pending = Some((name_of(&effect.subject), effect.relation.clone()));
            continue;
        }
        if effect.kind == "bind"
            && pending
                .as_ref()
                .is_some_and(|(name, _)| *name == name_of(&effect.subject))
        {
            let (name, ty) = pending.take().expect("a pending hint");
            let mut effect = effect;
            effect.subject = format!("{name}: {ty}");
            keep.push(effect);
            continue;
        }
        pending = None;
        keep.push(effect);
    }
    spec.effects = keep;
    spec
}

/// One value mechanism that closes a spec: an expression effect, last, and the
/// only effect of its kind. Such a mechanism is a sequence's value tail; a
/// whole-body mechanism has no prefix and keeps its own row.
pub(crate) const TAIL_VALUES: [&str; 14] = [
    "first",
    "first_index",
    "argmin_index",
    "argmin_element",
    "last_segment",
    "path_tail",
    "join",
    "list_join",
    "guarded_join",
    "json_pairs",
    "empty_default",
    "utf8_slice",
    "write_backwards",
    "fold_by",
];

pub(crate) fn tail_value_kind(kind: &str) -> bool {
    TAIL_VALUES.contains(&kind)
}

fn expression_tail_at(spec: &Spec) -> Option<usize> {
    let last = spec.effects.last()?;
    if !tail_value_kind(last.kind) {
        return None;
    }
    // The tail is the run of value effects that closes the spec: a literal
    // list is its items and its join, not two separate mechanisms.
    let mut start = spec.effects.len() - 1;
    while start > 0 {
        let kind = &spec.effects[start - 1].kind;
        if tail_value_kind(kind) || *kind == "list_item" {
            start -= 1;
        } else {
            break;
        }
    }
    let count = spec.effects[start..]
        .iter()
        .filter(|effect| effect.kind == last.kind)
        .count();
    (count == 1).then_some(start)
}

/// `(value) / 100, (value) % 100` or `(value / 100, value % 100)`: one
/// quotient/remainder product. Parentheses around a single term and the outer
/// tuple are spelling; the operands must agree.
fn quotient_remainder_parts(object: &str) -> Option<(String, String)> {
    let text = object.trim();
    let text = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .unwrap_or(text);
    let (left, right) = text.split_once(", ")?;
    let (left_value, left_divisor) = left.split_once(" / ")?;
    let (right_value, right_divisor) = right.split_once(" % ")?;
    let clean = |text: &str| {
        text.trim()
            .trim_matches(|ch| ch == '(' || ch == ')')
            .trim()
            .to_string()
    };
    let value = clean(left_value);
    let divisor = clean(left_divisor);
    if value.is_empty()
        || divisor.is_empty()
        || value != clean(right_value)
        || divisor != clean(right_divisor)
    {
        return None;
    }
    Some((value, divisor))
}

pub fn body_from_spec(spec: &Spec) -> Result<Body, String> {
    let annotated;
    let spec = if spec.effects.iter().any(|effect| effect.kind == "type_hint") {
        annotated = annotate_binds(spec);
        &annotated
    } else {
        spec
    };
    // A filter_map is one operation (decision 0182), not a filter+map pair.
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "filter_map")
        && spec.effects.len() == 1
    {
        return Ok(Body::FilterMap {
            collection: effect.subject.trim_matches('\u{60}').to_string(),
            param: effect.relation.trim_matches('\u{60}').to_string(),
            value: effect.object.trim_matches('\u{60}').to_string(),
        });
    }
    // A group-by: one fold into buckets, not a loop of stores.
    if let Some(effect) = spec.effects.iter().find(|effect| effect.kind == "group_by")
        && spec.effects.len() == 1
    {
        return Ok(Body::GroupBy {
            collection: effect.subject.trim_matches('\u{60}').to_string(),
            item: effect.relation.trim_matches('\u{60}').to_string(),
            key: effect.object.trim_matches('\u{60}').to_string(),
        });
    }
    // A dedup: one fold that keeps the first occurrence of each item.
    if let Some(effect) = spec.effects.iter().find(|effect| effect.kind == "dedup")
        && spec.effects.len() == 1
    {
        return Ok(Body::Dedup {
            collection: effect.subject.trim_matches('\u{60}').to_string(),
            item: effect.relation.trim_matches('\u{60}').to_string(),
        });
    }
    // A value mechanism may be the tail of a clause sequence: the body binds
    // a local and returns a filter or a map (`binds term to …; keeps each …`).
    // The prefix is part of the body; an emitter that spells the mechanism must
    // spell the clauses before it, or it would drop them.
    if let Some(at) = spec
        .effects
        .iter()
        .position(|effect| matches!(effect.kind, "filter" | "map" | "map_ref"))
        && at > 0
        && !spec.effects.iter().any(|effect| effect.kind == "reduce")
        && spec.effects[at..]
            .iter()
            .all(|effect| matches!(effect.kind, "filter" | "map" | "map_ref"))
        && let Ok((stmts, None)) = build_sequence(&spec.effects[..at])
    {
        let mut body = reduce_body(spec)?;
        if let Body::Transform(transform) = &mut body {
            transform.prefix = stmts;
        }
        return Ok(body);
    }
    // A single value mechanism may close a clause run: the bindings and guards
    // before it are the body's statements, and the mechanism is its value
    // (`binds …; returns the first x in xs when c`). One body, not a mechanism
    // that swallows the clauses before it.
    if let Some(at) = expression_tail_at(spec)
        && at > 0
        // The prefix is a statement run, not another mechanism: a map before a
        // join is the join law's body, not a sequence's statements.
        && spec.effects[..at].iter().all(|effect| {
            !matches!(
                effect.kind,
                "filter"
                    | "map"
                    | "map_ref"
                    | "join"
                    | "list_join"
                    | "reduce"
                    | "any"
                    | "all"
                    | "fold_by"
            )
        })
        && let Ok((stmts, None)) = build_sequence(&spec.effects[..at])
    {
        let value = Spec {
            claim: spec.claim.clone(),
            effects: spec.effects[at..].to_vec(),
        };
        return Ok(Body::SequenceBody {
            stmts,
            tail: Box::new(body_from_spec(&value)?),
        });
    }
    if let Some(effect) = spec.effects.iter().find(|effect| effect.kind == "recover") {
        return Ok(Body::Recover {
            attempt: effect.form.clone(),
            error: effect.relation.clone(),
            fallback: effect.object.clone(),
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| matches!(effect.kind, "argmin_index" | "argmin_element"))
    {
        let index = effect.kind == "argmin_index";
        return Ok(Body::ArgMin {
            transform: Transform {
                collection: effect.subject.clone(),
                filter: None,
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            key: (effect.form.clone(), effect.relation.clone()),
            target: if index {
                ArgTarget::Index
            } else {
                ArgTarget::Element
            },
            tie: Tie::First,
            order: if index {
                KeyOrder::Partial(KeyDomain::BelowPosInf)
            } else {
                KeyOrder::Total
            },
            no_winner: if index {
                NoWinner::FirstIndex
            } else {
                NoWinner::Partial
            },
        });
    }
    if let Some(effect) = spec.effects.iter().find(|effect| effect.kind == "first") {
        return Ok(Body::First {
            item: effect.form.clone(),
            collection: effect.subject.clone(),
            condition: effect.relation.clone(),
            default: effect.object.clone(),
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "first_index")
    {
        return Ok(Body::FirstIndex {
            item: effect.form.clone(),
            collection: effect.subject.clone(),
            condition: effect.relation.clone(),
            default: effect.object.clone(),
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| matches!(effect.kind, "any" | "all"))
    {
        // A quantifier that is the whole body is one expression. Beside other
        // clauses it is the sequence's value tail, not a body that swallows
        // them.
        if !spec
            .effects
            .iter()
            .all(|effect| matches!(effect.kind, "any" | "all"))
        {
            return sequence_body(spec);
        }
        return Ok(Body::Quantify {
            any: effect.kind == "any",
            pattern: effect.subject.clone(),
            iter: effect.relation.clone(),
            condition: effect.object.clone(),
        });
    }
    // A filter, an optional map, and a join over the same set: the element
    // laws plus a separator. It is one body, not a pipeline of three.
    if let Some(filter) = spec.effects.iter().find(|effect| effect.kind == "filter")
        && let Some(join) = spec.effects.iter().find(|effect| effect.kind == "join")
    {
        let map = spec
            .effects
            .iter()
            .find(|effect| matches!(effect.kind, "map" | "map_ref"))
            .map(|map| (map.relation.clone(), map.object.clone()));
        return Ok(Body::FilterJoin {
            collection: filter.subject.clone(),
            param: filter.declaration.clone(),
            condition: filter.object.clone(),
            map,
            separator: join.object.clone(),
        });
    }
    // A render is a map and a join over the same set: the element law plus a
    // separator. It is one body, not a pipeline of two.
    if let (Some(map), Some(join)) = (
        spec.effects.iter().find(|effect| effect.kind == "map"),
        spec.effects.iter().find(|effect| effect.kind == "join"),
    ) {
        // The render parser has already removed the sentence's fence; the
        // fields are the source's own text. Unfencing again would eat a
        // template literal's delimiters.
        return Ok(Body::Render {
            collection: map.subject.clone(),
            param: map.relation.clone(),
            value: map.object.clone(),
            separator: join.object.clone(),
        });
    }
    if let Some(default) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "fallback_default")
    {
        // A fallback that is the whole body is one expression. Beside other
        // clauses it is the sequence's value tail, not a body that swallows
        // them.
        if !spec
            .effects
            .iter()
            .all(|effect| matches!(effect.kind, "fallback_item" | "fallback_default"))
        {
            return sequence_body(spec);
        }
        let values: Vec<String> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "fallback_item")
            .map(|effect| effect.object.clone())
            .collect();
        if values.is_empty() {
            return Err("a fallback needs one value".to_string());
        }
        return Ok(Body::Fallback {
            values,
            default: default.object.clone(),
        });
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "write_backwards")
    {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::WriteBackwards,
            args: vec![
                LeafArg::Value(effect.subject.clone()),
                LeafArg::Place(effect.relation.clone()),
            ],
        }));
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "utf8_slice")
    {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::Utf8Slice,
            args: vec![LeafArg::Value(effect.subject.clone())],
        }));
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "empty_default")
    {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::EmptyDefault,
            args: vec![LeafArg::Value(effect.subject.clone())],
        }));
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "json_pairs")
    {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::JsonPairs,
            args: vec![LeafArg::Value(effect.subject.clone())],
        }));
    }
    if let Some(join) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "guarded_join")
    {
        let terms: Vec<(String, String)> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "guarded_value")
            .map(|effect| (effect.object.clone(), effect.relation.clone()))
            .collect();
        if terms.is_empty() {
            return Err("a guarded join needs one value".to_string());
        }
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::GuardedJoin,
            args: vec![LeafArg::Terms(terms), LeafArg::Value(join.object.clone())],
        }));
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "path_tail")
    {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::PathTail,
            args: vec![LeafArg::Value(effect.subject.clone())],
        }));
    }
    if let Some(effect) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "last_segment")
    {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::LastSegment,
            args: vec![LeafArg::Value(effect.subject.clone())],
        }));
    }
    if let Some(scan) = spec.effects.iter().find(|effect| effect.kind == "scan") {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::Scan,
            args: vec![
                LeafArg::Value(scan.subject.clone()),
                LeafArg::Value(scan.relation.clone()),
                LeafArg::Value(scan.object.clone()),
            ],
        }));
    }
    if let Some(join) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "list_join")
    {
        let values: Vec<String> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "list_item")
            .map(|effect| effect.object.clone())
            .collect();
        if values.is_empty() {
            return Err("a join of values needs at least one value".to_string());
        }
        return Ok(Body::ListJoin {
            values,
            separator: join.object.clone(),
        });
    }
    if let Some(join) = spec.effects.iter().find(|effect| effect.kind == "join") {
        return Ok(Body::Join {
            collection: join.subject.clone(),
            separator: join.object.clone(),
        });
    }
    if let Some(digit) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "digit_count")
    {
        return Ok(Body::Leaf(Leaf {
            op: LeafOp::DigitCount,
            args: vec![LeafArg::Value(digit.subject.clone())],
        }));
    }
    if let Some(quote) = spec.effects.iter().find(|effect| effect.kind == "quote") {
        if let Some((value, divisor)) = quotient_remainder_parts(&quote.object) {
            return Ok(Body::Leaf(Leaf {
                op: LeafOp::QuotientRemainder,
                args: vec![LeafArg::Value(value), LeafArg::Value(divisor)],
            }));
        }
        // A product is one value: `return a, b` is the tuple the source wrote.
        if !crate::code_source::is_expression(&quote.object)
            && !crate::spec::is_value_product(&quote.object)
        {
            return Err(format!("`{}` is not an expression", quote.object));
        }
        return Ok(Body::Quote {
            value: quote.object.clone(),
        });
    }
    // An empty body: one unit effect, no statements.
    if spec.effects.iter().any(|effect| effect.kind == "unit") {
        return Ok(Body::Sequence {
            stmts: Vec::new(),
            tail: None,
            tail_terminator: crate::block::Terminator::Terminated,
        });
    }
    if spec
        .effects
        .iter()
        .any(|effect| matches!(effect.kind, "loop_sum" | "loop_product"))
    {
        return loop_then_body(spec);
    }
    // A fold with the source's own operator and identity.
    if let Some(effect) = spec.effects.iter().find(|effect| effect.kind == "fold_by") {
        return Ok(Body::FoldBy(FoldBy {
            collection: effect.subject.clone(),
            binder_a: effect.form.clone(),
            binder_b: effect.declaration.clone(),
            value: effect.object.clone(),
            identity: effect.relation.clone(),
        }));
    }
    // A computed fold is a map plus a reduce; its seed binding is the
    // reduction's identity, not a restatement. A reduction that is the
    // *value tail* of a clause sequence is the sequence law's: the clauses
    // before it are its prefix statements, not the mechanism's inputs.
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "reduce" && effect.form != "tail")
    {
        return reduce_body(spec);
    }
    if spec.effects.iter().any(|effect| effect.kind == "reduce") {
        return sequence_body(spec);
    }
    // A run of clauses (bindings, restated statements, guarded statements,
    // loops with a body) is one statement sequence.
    // A sequence is a run of clauses; bindings beside mutations are a run
    // too (the seed of a collection, then its changes).
    let kinds = |wanted: &[&str]| {
        spec.effects
            .iter()
            .any(|effect| wanted.contains(&effect.kind))
    };
    // A pure conditional chain is a value, not a sequence: the broad
    // sequence check below also matches `if_value`, which made
    // `value_return_body` unreachable and sent `build` through the statement
    // emitter. A chain *beside* a bind/return/statement is still a sequence.
    if kinds(&["if_value"])
        && !kinds(&[
            "bind", "return", "stmt", "guard", "loop", "when", "state", "retif", "dispatch",
        ])
    {
        return value_return_body(spec);
    }
    // A sequence is anything the restatement, guard, and state laws do not
    // own: a block child, a mutation beside a binding or a return, or a guard
    // that scopes a binding.
    if kinds(&["fold"]) {
        return fold_body(spec);
    }
    if kinds(&["bind"]) && kinds(&["match_value"]) {
        return sequence_body(spec);
    }
    if kinds(&["match_value"]) || kinds(&["case"]) {
        return value_dispatch_body(spec);
    }
    // A body that is one conditional loop (and the state it changes) is a
    // sequence, not a state run. Narrow: a spec with a binding, an arm, or a
    // dispatch keeps its own builder.
    if kinds(&["while"])
        && !kinds(&[
            "bind",
            "arm",
            "match_value",
            "if_value",
            "dispatch",
            "when",
            "case",
        ])
    {
        return sequence_body(spec);
    }
    if kinds(&[
        "stmt",
        "loop",
        "retif",
        "when",
        "dispatch",
        "if_value",
        "if_value_block",
    ]) || (kinds(&["bind", "return"]) && kinds(&["state"]))
        || (kinds(&["bind"]) && kinds(&["guard"]))
        // A guarded value (`returns A when C; otherwise B`) is an early return
        // and a tail: the guard scopes the statement the writer emits.
        || (kinds(&["guard"]) && kinds(&["return"]))
    {
        return sequence_body(spec);
    }
    if spec.effects.iter().any(|effect| effect.kind == "bind") {
        return restate_body(spec);
    }
    // A value return is its own row: a conditional chain is a *value*, while a
    // guard chain (`arm` … `otherwise`) is a statement run.
    if kinds(&["if_value"]) {
        return value_return_body(spec);
    }
    if spec.effects.iter().any(|effect| effect.kind == "arm") {
        return guards_body(spec);
    }
    if spec.effects.iter().any(|effect| effect.kind == "state") {
        return state_body(spec);
    }
    if let Some(compute) = spec.effects.iter().find(|effect| effect.kind == "compute") {
        if spec.effects.len() != 1 {
            return Err("a compute request carries one expression".to_string());
        }
        let (left, op, right) = (&compute.subject, &compute.relation, &compute.object);
        let literal = |text: &str| !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit());
        if (!identifier(left) && !literal(left))
            || (!identifier(right) && !literal(right))
            || (!identifier(left) && !identifier(right))
            || !matches!(op.as_str(), "+" | "-" | "*" | "/")
        {
            return Err(
                "a compute request needs a parameter, an optional literal, and one operator"
                    .to_string(),
            );
        }
        return Ok(Body::Compute {
            left: left.clone(),
            op: op.clone(),
            right: right.clone(),
        });
    }
    reduce_body(spec)
}

/// The transform/reduce mechanism: an optional filter, an optional map, and a
/// reduction, over one collection.
fn reduce_body(spec: &Spec) -> Result<Body, String> {
    let reduce = spec.effects.iter().find(|effect| effect.kind == "reduce");
    let filter = spec.effects.iter().find(|effect| effect.kind == "filter");
    let map = spec
        .effects
        .iter()
        .find(|effect| matches!(effect.kind, "map" | "map_ref"));
    if reduce.is_none() && filter.is_none() && map.is_none() {
        return Err(format!(
            "not a synthesizable mechanism: `{}`",
            spec.effects
                .first()
                .map(|effect| effect.kind)
                .unwrap_or("nothing")
        ));
    }
    let collection = reduce
        .or(filter)
        .or(map)
        .map(|effect| effect.subject.as_str())
        .unwrap_or("");
    // A collection may be a name, a place, or an iterator expression
    // (`text.split_whitespace()`); the compiler types it.
    if !identifier(collection) && !crate::code_source::is_expression(collection) {
        return Err("the collection is not a parameter name".to_string());
    }
    // The average is spelled as a guard over three reads of the collection.
    // Require a name so the reads cannot repeat a side effect.
    if reduce.is_some_and(|reduce| reduce.relation == "average") && !identifier(collection) {
        return Err("an average needs a named collection".to_string());
    }
    let filter_copied = filter.is_some_and(|effect| effect.form == "copied");
    let filter_cloned = filter.is_some_and(|effect| effect.form == "cloned");
    let filter = filter
        .map(|filter| {
            let threshold = filter.object.trim();
            if filter.relation == "predicate" {
                if threshold.is_empty() || !crate::code_source::is_expression(threshold) {
                    return Err("a filter predicate is not an expression".to_string());
                }
                let binder = Some(filter.declaration.clone()).filter(|binder| !binder.is_empty());
                return Ok(Filter::Expr(threshold.to_string(), binder));
            }
            if !threshold.is_empty()
                && !threshold
                    .chars()
                    .all(|ch| ch.is_ascii_digit() || ch == '.' || ch == '-' || ch == '_')
                && !identifier(threshold)
            {
                return Err("a filter threshold is not a literal or a parameter".to_string());
            }
            let binder = Some(filter.declaration.as_str())
                .filter(|binder| !binder.is_empty())
                .map(str::to_string);
            match filter.relation.as_str() {
                "lt" => Ok(Filter::Lt(threshold.to_string(), binder)),
                "gt" => Ok(Filter::Gt(threshold.to_string(), binder)),
                other => Err(format!("an unsupported filter relation `{other}`")),
            }
        })
        .transpose()?;
    let map_ref = map.is_some_and(|map| map.kind == "map_ref");
    let fallible = reduce.is_some_and(|reduce| reduce.relation.ends_with("_result"));
    let map = map
        .map(|map| {
            let param = map.relation.trim();
            let value = map.object.trim();
            // A binder may be a pattern (`old, new`): the source's tuple
            // destructuring. The emitter spells it; the engine keeps it whole.
            if !crate::spec::is_binder_pattern(param) {
                return Err("a map needs a parameter".to_string());
            }
            // A map value is an expression, not arithmetic: a call, a match,
            // a block, a tuple. The compiler checks the types.
            if value.is_empty() || !crate::code_source::is_expression(value) {
                return Err("a map value is not an expression".to_string());
            }
            Ok((param.to_string(), value.to_string()))
        })
        .transpose()?;
    // A stated binder pair is two identifiers. The parser already refuses a
    // malformed pair, so a hand-built spec is the only way here.
    let binders = match reduce.map(|reduce| reduce.binders.as_str()) {
        Some("") | None => None,
        Some(pair) => match pair.split_once(" and ") {
            Some((accumulator, element))
                if identifier(accumulator.trim()) && identifier(element.trim()) =>
            {
                Some((accumulator.trim().to_string(), element.trim().to_string()))
            }
            _ => return Err("a reduction binder is not a name".to_string()),
        },
    };
    let transform = Transform {
        collection: collection.to_string(),
        filter,
        map,
        map_ref,
        fallible,
        copied: filter_copied,
        cloned: filter_cloned,
        prefix: Vec::new(),
        binders,
    };
    if std::env::var_os("RHEO_SPEC_DEBUG").is_some() {
        eprintln!("transform: {transform:?}");
    }
    if let Some(reduce) = reduce {
        let reduction = match reduce.relation.as_str() {
            "sum" | "sum_result" => Reduction::Sum,
            "product" | "product_result" => Reduction::Product,
            "max" => Reduction::Max,
            "min" => Reduction::Min,
            "count" => Reduction::Count,
            "average" => Reduction::Average,
            other => return Err(format!("no reduction for `{other}`")),
        };
        // The effect's object field is also used as a marker ("value"), so only
        // an identity literal is taken from it.
        let raw = reduce.object.trim();
        let identity = if matches!(reduction, Reduction::Average) {
            // A total average's empty value is stated; a bare number is the
            // only accepted spelling.
            if raw.is_empty()
                || !raw
                    .chars()
                    .all(|ch| ch.is_ascii_digit() || ch == '.' || ch == '-')
            {
                return Err("the average empty case must be a numeric literal".to_string());
            }
            raw.to_string()
        } else {
            match raw {
                "0" | "1" | "\"\"" | "''" => raw.to_string(),
                _ if matches!(reduction, Reduction::Product) => "1".to_string(),
                _ => "0".to_string(),
            }
        };
        let identity = if matches!(reduction, Reduction::Min | Reduction::Max) {
            None
        } else {
            Some(identity)
        };
        return Ok(Body::Reduce {
            collection: collection.to_string(),
            reduction,
            transform,
            identity,
        });
    }
    Ok(Body::Transform(transform))
}

/// The declared parameter and return types of a body.
/// A return effect's value. Two producers share this shape: one writes the
/// value in `relation` and a marker (`then`, `otherwise`) in `object`; the
/// other writes the value in `object` and `then` in `relation`. The marker is
/// never the value.
fn return_value(effect: &crate::spec::Effect) -> &str {
    match effect.object.trim() {
        "then" | "otherwise" => effect.relation.trim(),
        _ => effect.object.trim(),
    }
}

/// A binding body: `bind` effects in order, then one `return`. Every value
/// must be code-shaped; the law composes the spans, it does not invent them.
/// A binding subject: a name, `_`, a tuple pattern, or a variant with a
/// payload (`Some(x)`). The pattern is written verbatim; the compiler checks
/// the binders and the type.
fn binding_pattern(text: &str) -> bool {
    // A rebindable binding carries its `mut`; the emitter writes it verbatim.
    let text = text.strip_prefix("mut ").unwrap_or(text).trim();
    identifier(text)
        || text == "_"
        // A typed declaration: `span: Span`. The type is written verbatim and
        // the compiler checks it. An annotated *place* (`self.stack: list[str]`)
        // is the same annotation on a field, so the name is a place there.
        || text.split_once(':').is_some_and(|(name, ty)| {
            !ty.trim().is_empty()
                && (identifier(name.trim()) || crate::block::place(name.trim()))
        })
        || (text.starts_with(['(', '[']) && text.ends_with([')', ']']))
        || (text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase())
            && (text.contains('(') || text.contains('{')))
        // A comma list of names is one pattern (`items, errors`): Python's
        // destructuring binding. It is a surface, not an identifier; the
        // adapter spells it and the other writers refuse it by name.
        || crate::spec::is_binder_pattern(text)
        // A product of places (`self.a, self.b`) is Python's; the shared writer
        // states it, and an adapter without the pattern refuses it by name.
        || crate::spec::is_target_pattern(text)
}

fn declared(effect: &crate::spec::Effect) -> String {
    if effect.declaration.is_empty() {
        effect.subject.clone()
    } else {
        format!("{} {}", effect.declaration, effect.subject)
    }
}

/// A value span with its provenance: a quoted span is code (decision 0180),
/// an unquoted span is prose that still needs the marker rule.
fn value_expr(text: &str) -> crate::block::Expr {
    match crate::sequence::span_content(text.trim()) {
        Some(inner) => crate::block::Expr::Code(inner.trim().to_string()),
        None => crate::block::Expr::Text(text.trim().to_string()),
    }
}

/// A value's text with its quote removed: the `Body` view carries text, not
/// provenance, and a writer emits the text verbatim. Only a *whole-span* quote
/// comes off; a fence among code is a leaked sentence and stays, so the writer
/// refuses it.
fn value_text(text: &str) -> String {
    let text = text.trim();
    match crate::sequence::span_content(text) {
        Some(inner) => inner.trim().to_string(),
        None => text.to_string(),
    }
}

/// Whether a value span is one value, by its own provenance. A quoted span
/// asks only the structural scan; an unquoted one must also pass the marker.
fn value_ok(text: &str) -> bool {
    match crate::sequence::span_content(text.trim()) {
        Some(inner) => {
            crate::code_source::is_code_expression(inner) || crate::spec::is_value_product(inner)
        }
        None => crate::code_source::is_expression(text) || crate::spec::is_value_product(text),
    }
}

fn restate_body(spec: &Spec) -> Result<Body, String> {
    let mut steps = Vec::new();
    let mut tail = None;
    for effect in &spec.effects {
        match effect.kind {
            "bind" => {
                let name = effect.subject.trim();
                let value = effect.relation.trim();
                if !binding_pattern(name) {
                    return Err(format!("`{name}` is not a binding name"));
                }
                // A product target may take a product value: the adapter
                // spells it (`a, b = f(), g()`) or refuses it by name. An
                // implicit tuple is one value, exactly as `return a, b` is.
                if !value_ok(value) {
                    return Err(format!("`{value}` is not an expression"));
                }
                steps.push((declared(effect), value_text(value)));
            }
            "return" => {
                let value = return_value(effect);
                if !crate::code_source::is_expression(value)
                    && !crate::spec::is_value_product(value)
                {
                    return Err(format!("`{value}` is not an expression"));
                }
                tail = Some(value.to_string());
            }
            other => {
                return Err(format!(
                    "a binding body carries binds and a return, not `{other}`"
                ));
            }
        }
    }
    let Some(tail_value) = tail else {
        let stmts = steps
            .into_iter()
            .map(|(decl, value)| crate::block::Stmt::Let {
                decl,
                value: crate::block::Expr::Text(value),
                terminator: crate::block::Terminator::Terminated,
            })
            .collect();
        return Ok(Body::Sequence {
            stmts,
            tail: None,
            tail_terminator: crate::block::Terminator::Terminated,
        });
    };
    let tail = tail_value;
    if steps.is_empty() {
        return Err("a binding body needs one binding".to_string());
    }
    Ok(Body::Restate { steps, tail })
}

/// A value return: one conditional chain as the body's value. The arms are
/// `(condition, value)` in source order and the default closes them.
fn value_return_body(spec: &Spec) -> Result<Body, String> {
    let mut arms = Vec::new();
    let mut default = None;
    for effect in &spec.effects {
        match effect.kind {
            "if_value" => arms.push((effect.subject.clone(), effect.object.clone())),
            "if_default" => default = Some(effect.object.clone()),
            other => return Err(format!("a value return carries no `{other}`")),
        }
    }
    let default = default.ok_or("a value return needs an `otherwise`")?;
    if arms.is_empty() {
        return Err("a value return needs one arm".to_string());
    }
    if std::env::var_os("RHEO_SPEC_DEBUG").is_some() {
        eprintln!("value_return: arms={arms:?} default={default:?}");
    }
    Ok(Body::ValueReturn { arms, default })
}

/// A guard chain: `arm` effects in order, then one `otherwise`. An arm after
/// the otherwise, or a missing otherwise, refuses.
fn guards_body(spec: &Spec) -> Result<Body, String> {
    let mut arms = Vec::new();
    let mut otherwise: Option<String> = None;
    for effect in &spec.effects {
        match effect.kind {
            "arm" => {
                if otherwise.is_some() {
                    return Err("a guard arm cannot follow `otherwise`".to_string());
                }
                let condition = effect.subject.trim();
                let outcome = effect.object.trim();
                if condition.is_empty() || outcome.is_empty() {
                    return Err("a guard arm needs a condition and an outcome".to_string());
                }
                if !crate::code_source::is_expression(condition)
                    || !crate::code_source::is_expression(outcome)
                {
                    return Err("a guard arm carries an expression, not statements".to_string());
                }
                arms.push((condition.to_string(), outcome.to_string()));
            }
            "otherwise" => {
                if otherwise.is_some() {
                    return Err("a guard chain has one `otherwise`".to_string());
                }
                otherwise = Some(effect.object.trim().to_string());
            }
            other => {
                return Err(format!(
                    "a guard chain carries arm and otherwise effects, not `{other}`"
                ));
            }
        }
    }
    let otherwise = otherwise.ok_or("a guard chain needs an `otherwise` arm")?;
    if otherwise.is_empty() {
        return Err("the `otherwise` arm needs an outcome".to_string());
    }
    if arms.is_empty() {
        return Err("a guard chain needs at least one arm".to_string());
    }
    Ok(Body::Guards { arms, otherwise })
}

/// A loop continuation: seed bind, the accumulation, post-loop binds, return.
fn loop_then_body(spec: &Spec) -> Result<Body, String> {
    let clean = |text: &str| text.trim().trim_matches('`').trim().to_string();
    let mut seed = None;
    let mut accumulate = None;
    let mut steps = Vec::new();
    let mut tail = None;
    for effect in &spec.effects {
        match effect.kind {
            "bind" => match seed {
                None => seed = Some((declared(effect), clean(&effect.relation))),
                Some(_) => steps.push((declared(effect), clean(&effect.relation))),
            },
            "loop_sum" | "loop_product" => {
                accumulate = Some((
                    clean(&effect.subject),
                    clean(&effect.relation),
                    effect.kind == "loop_sum",
                    clean(&effect.object),
                ));
            }
            "return" => {
                tail = Some(clean(return_value(effect)));
            }
            other => return Err(format!("a loop continuation carries no `{other}`")),
        }
    }
    let (acc, init) = seed.ok_or("a loop continuation needs its seed")?;
    let (pattern, iter, sum, value) =
        accumulate.ok_or("a loop continuation needs its accumulation")?;
    Ok(Body::LoopThen {
        seed: acc,
        init,
        pattern,
        iter,
        sum,
        value,
        steps,
        tail: tail.ok_or("a loop continuation needs a returned tail")?,
    })
}

/// A statement sequence: `bind`, `stmt`, `state`, `guard`, a `loop … endloop`
/// scope, and a `return`, lowered to the block statements the emitters share.
/// A dispatch over ground literal keys: the scrutinee once, the arms in order,
/// and a default for the rest.
/// A fold: the reduction, its identity, and the accumulator tail. The values
/// the sentence states are terms, so they lose their fence here — the cleaning
/// the inline law did before it emitted text.
fn fold_body(spec: &Spec) -> Result<Body, String> {
    let clean = |text: &str| text.trim().trim_matches('`').trim().to_string();
    let fold = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "fold")
        .ok_or("a fold body needs a fold")?;
    let iter = clean(&fold.relation);
    let method = fold.object.clone();
    let mut binds = spec.effects.iter().filter(|effect| effect.kind == "bind");
    let bind = binds.next();
    let prefix: Vec<(String, String, String)> = binds
        .map(|effect| {
            (
                if effect.declaration.is_empty() {
                    "let".to_string()
                } else {
                    effect.declaration.clone()
                },
                clean(&effect.subject),
                clean(&effect.relation),
            )
        })
        .collect();
    let init = bind
        .map(|effect| clean(&effect.relation))
        .unwrap_or_else(|| "0".to_string());
    let tail = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "return")
        // The clause law's orientation: `then` is the relation, the value the
        // object.
        .map(|effect| clean(&effect.object))
        .filter(|tail| *tail != iter);
    let acc = match &tail {
        Some(_) => Some(
            bind.map(|effect| clean(&effect.subject))
                .ok_or("a fold tail needs its accumulator binding")?,
        ),
        None => None,
    };
    let identity = match method.as_str() {
        "product" => exact_integer(&init, "1").unwrap_or_else(|| init.clone()),
        "sum" | "count" => exact_integer(&init, "0").unwrap_or_else(|| init.clone()),
        _ => init.clone(),
    };
    let guard = fold.binders.trim();
    if !guard.is_empty() {
        let pattern = clean(&fold.subject);
        let reduction = match method.as_str() {
            "count" => Reduction::Count,
            "product" => Reduction::Product,
            _ => Reduction::Sum,
        };
        return Ok(Body::Reduce {
            collection: iter.clone(),
            reduction,
            transform: Transform {
                collection: iter,
                filter: Some(Filter::Expr(guard.to_string(), Some(pattern))),
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            identity: Some(identity),
        });
    }
    Ok(Body::Fold {
        iter,
        method,
        init: identity,
        acc,
        tail,
        prefix,
    })
}

fn value_dispatch_body(spec: &Spec) -> Result<Body, String> {
    let mut scrutinee: Option<String> = None;
    let mut arms = Vec::new();
    let mut default = None;
    // A statement before the dispatch is a prefix step (a local `use …`), not
    // part of the dispatch: it is emitted before the `match`.
    let mut prefix: Vec<crate::block::Stmt> = Vec::new();
    for effect in &spec.effects {
        match effect.kind {
            "stmt" => {
                prefix.push(crate::block::Stmt::Store {
                    value: effect.object.clone(),
                    terminator: crate::block::Terminator::of_form(&effect.form),
                });
                continue;
            }
            "bind" => {
                prefix.push(crate::block::Stmt::Let {
                    decl: effect.subject.clone(),
                    value: value_expr(&effect.relation),
                    terminator: crate::block::Terminator::of_form(&effect.form),
                });
                continue;
            }
            // The Rust `match` and the TypeScript `switch` name the same
            // shape: one scrutinee, ground keys, one value per key.
            "match_value" | "case" => {
                match &scrutinee {
                    None => scrutinee = Some(effect.relation.clone()),
                    Some(seen) if *seen != effect.relation => {
                        return Err("a dispatch has one scrutinee".to_string());
                    }
                    _ => {}
                }
                arms.push((effect.subject.clone(), effect.object.clone()));
            }
            "match_default" | "default" => default = Some(effect.object.clone()),
            // The declaration names the function; the dispatch names the arms.
            "name" => {}
            other => return Err(format!("a dispatch carries no `{other}`")),
        }
    }
    if arms.is_empty() {
        return Err("a dispatch needs an arm".to_string());
    }
    let scrutinee = scrutinee.ok_or("a dispatch needs a scrutinee")?;
    if !prefix.is_empty() {
        // The dispatch is a statement after its prefix: one block, in order.
        prefix.push(crate::block::Stmt::Match {
            scrutinee: scrutinee.clone(),
            arms: arms
                .into_iter()
                .map(|(pattern, value)| (pattern, Vec::new(), Some(value), true))
                .collect(),
        });
        return Ok(Body::Sequence {
            stmts: prefix,
            tail: None,
            tail_terminator: crate::block::Terminator::Terminated,
        });
    }
    Ok(Body::ValueDispatch {
        scrutinee,
        arms,
        default,
    })
}

/// The kinds a predicate chain is made of: an arm, and the closing default.
/// A `_block` arm runs statements before its value.
fn chain_kind(kind: &str) -> bool {
    matches!(
        kind,
        "if_value"
            | "if_value_block"
            | "if_default"
            | "if_default_block"
            | "match_value"
            | "match_default"
    )
}

/// The chain as one expression: `if c { S; V } else if … else { T; W }`.
fn chain_expression(effects: &[crate::spec::Effect]) -> String {
    if let Some(subject) = effects
        .iter()
        .find(|effect| effect.kind == "match_value")
        .map(|effect| effect.relation.as_str())
    {
        let mut value = format!("match {subject} {{\n");
        for effect in effects.iter().filter(|effect| effect.kind == "match_value") {
            value.push_str(&format!("    {} => {},\n", effect.subject, effect.object));
        }
        if let Some(default) = effects.iter().find(|effect| effect.kind == "match_default") {
            value.push_str(&format!("    _ => {},\n", default.object));
        }
        value.push('}');
        return value;
    }
    let mut value = String::new();
    for effect in effects {
        if !matches!(effect.kind, "if_value" | "if_value_block") {
            continue;
        }
        let branch = if value.is_empty() { "if" } else { " else if" };
        if effect.kind == "if_value_block" {
            // A relation whose last statement is a control block ends its own
            // statement; a `;` there would be a separate empty statement.
            let last_block = crate::adapter::split_statements(&effect.relation)
                .last()
                .is_some_and(|statement| {
                    crate::adapter::block_statement(statement)
                        && !crate::adapter::expression_block(statement)
                });
            let terminator = if last_block { "" } else { ";" };
            value.push_str(&format!(
                "{branch} {} {{\n    {}{terminator}\n    {}\n}}",
                effect.subject, effect.relation, effect.object
            ));
        } else {
            value.push_str(&format!(
                "{branch} {} {{\n    {}\n}}",
                effect.subject, effect.object
            ));
        }
    }
    if let Some(default) = effects
        .iter()
        .find(|effect| matches!(effect.kind, "if_default" | "if_default_block"))
    {
        if default.kind == "if_default_block" {
            let last_block = crate::adapter::split_statements(&default.relation)
                .last()
                .is_some_and(|statement| {
                    crate::adapter::block_statement(statement)
                        && !crate::adapter::expression_block(statement)
                });
            let terminator = if last_block { "" } else { ";" };
            value.push_str(&format!(
                " else {{\n    {}{terminator}\n    {}\n}}",
                default.relation, default.object
            ));
        } else {
            value.push_str(&format!(" else {{\n    {}\n}}", default.object));
        }
    }
    value
}

fn sequence_body(spec: &Spec) -> Result<Body, String> {
    // A nullish fallback at the end of a run is the value tail: the clauses
    // before it are statements. It is one expression, not a statement list
    // with a quoted phrase for a tail.
    let mut effects = spec.effects.clone();
    if let Some(at) = effects
        .iter()
        .position(|effect| matches!(effect.kind, "fallback_item" | "fallback_default"))
    {
        let values: Vec<String> = effects[at..]
            .iter()
            .filter(|effect| effect.kind == "fallback_item")
            .map(|effect| effect.object.clone())
            .collect();
        let default = effects[at..]
            .iter()
            .find(|effect| effect.kind == "fallback_default")
            .map(|effect| effect.object.clone())
            .ok_or("a fallback needs a default")?;
        if values.is_empty() {
            return Err("a fallback needs one value".to_string());
        }
        effects.truncate(at);
        let tail = Body::Fallback { values, default };
        if effects.is_empty() {
            return Ok(tail);
        }
        let (stmts, body_tail) = build_sequence(&effects)?;
        if body_tail.is_some() {
            return Err("a fallback tail follows a returned value".to_string());
        }
        return Ok(Body::SequenceBody {
            stmts,
            tail: Box::new(tail),
        });
    }
    // A quantifier at the end of a run is the value tail, too.
    if let Some(at) = effects
        .iter()
        .position(|effect| matches!(effect.kind, "any" | "all"))
    {
        let effect = effects[at].clone();
        effects.truncate(at);
        let tail = Body::Quantify {
            any: effect.kind == "any",
            pattern: effect.subject,
            iter: effect.relation,
            condition: effect.object,
        };
        if effects.is_empty() {
            return Ok(tail);
        }
        let (stmts, body_tail) = build_sequence(&effects)?;
        if body_tail.is_some() {
            return Err("a quantifier tail follows a returned value".to_string());
        }
        return Ok(Body::SequenceBody {
            stmts,
            tail: Box::new(tail),
        });
    }
    // A reduction that is the sequence's value tail: the clauses before it
    // are statements, the reduction is the body's value. One body, not a
    // statement list with a quoted phrase for a tail.
    if let Some(reduce) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "reduce" && effect.form == "tail")
        .cloned()
    {
        return reduce_sequence_body(spec, &reduce);
    }
    let mut tail = None;
    if let Some(at) = effects
        .iter()
        .position(|effect| matches!(effect.kind, "if_value" | "if_value_block" | "match_value"))
        && effects[at..].iter().all(|effect| chain_kind(effect.kind))
        && effects[at..].iter().any(|effect| {
            matches!(
                effect.kind,
                "if_default" | "if_default_block" | "match_default"
            )
        })
    {
        // A body that is only a chain is the value-return row itself, unless an
        // arm runs statements: then the chain is the tail of an empty sequence.
        if at == 0
            && effects
                .iter()
                .all(|effect| effect.kind == "if_value" || effect.kind == "if_default")
        {
            let arms: Vec<(String, String)> = effects
                .iter()
                .filter(|effect| effect.kind == "if_value")
                .map(|effect| (effect.subject.clone(), effect.object.clone()))
                .collect();
            let default = effects
                .iter()
                .find(|effect| effect.kind == "if_default")
                .map(|effect| effect.object.clone())
                .ok_or("a value return needs an `otherwise`")?;
            return Ok(Body::ValueReturn { arms, default });
        }
        let value = chain_expression(&effects[at..]);
        effects.truncate(at);
        if effects.is_empty() {
            return Ok(Body::Sequence {
                stmts: Vec::new(),
                tail: Some(value),
                tail_terminator: crate::block::Terminator::Terminated,
            });
        }
        tail = Some(value);
    }
    let (stmts, body_tail) = build_sequence(&effects)?;
    if stmts.is_empty() {
        return Err("an empty sequence".to_string());
    }
    let tail = body_tail.or(tail);
    // The last `return` clause states its own terminator; the writer keeps it.
    let tail_terminator = effects
        .iter()
        .rev()
        .find(|effect| effect.kind == "return")
        .map(|effect| crate::block::Terminator::of_form(&effect.form))
        .unwrap_or(crate::block::Terminator::Terminated);
    Ok(Body::Sequence {
        stmts,
        tail,
        tail_terminator,
    })
}

/// A reduction whose collection is established by the clauses before it. The
/// value is the reduction; the statements are its prefix, in the sentence's
/// order. The mechanism clause (`returns the count of `data``) is the same
/// grammar the whole-body reduction uses; only its position differs.
/// A fold's value type, from its identity: a string literal folds to text,
/// a number to a number. The identity is the source's own spelling.
fn fold_return(identity: &str) -> Type {
    let identity = identity.trim();
    if identity.starts_with(['"', '\'', '`']) {
        Type::String
    } else {
        Type::Int
    }
}

fn reduce_sequence_body(spec: &Spec, reduce: &crate::spec::Effect) -> Result<Body, String> {
    let prefix: Vec<crate::spec::Effect> = spec
        .effects
        .iter()
        .filter(|effect| !(effect.kind == "reduce" && effect.form == "tail"))
        .cloned()
        .collect();
    let (stmts, tail) = build_sequence(&prefix)?;
    if tail.is_some() {
        return Err("a reduction tail follows a returned value".to_string());
    }
    let only = Spec {
        claim: spec.claim.clone(),
        effects: vec![reduce.clone()],
    };
    match reduce_body(&only)? {
        Body::Reduce {
            collection,
            reduction,
            mut transform,
            identity,
        } => {
            transform.prefix = stmts;
            Ok(Body::Reduce {
                collection,
                reduction,
                transform,
                identity,
            })
        }
        other => Err(format!("a reduction clause became {other:?}")),
    }
}

/// A block frame: a branch or a loop. A scope is a frame; a frame is pushed,
/// filled, and popped. Nesting is the stack, not a special case.
enum Frame {
    When {
        cond: String,
        then: Vec<crate::block::Stmt>,
        otherwise: Vec<crate::block::Stmt>,
        in_else: bool,
        /// The clause form the source stated: a bracketed arm is a block, a
        /// flat `when c, then X` is one statement.
        braced: bool,
        /// The else arm's own form.
        else_braced: bool,
        /// This arm belongs to a conditional chain.
        chained: bool,
    },
    Loop {
        /// The source's loop keyword: `for`, or `async for`.
        keyword: String,
        pattern: String,
        iter: String,
        body: Vec<crate::block::Stmt>,
        /// The completion arm, when the sentence states one.
        completion: Option<Vec<crate::block::Stmt>>,
        /// The `else` marker was seen; the next statements fill the completion.
        in_completion: bool,
    },
    While {
        cond: String,
        body: Vec<crate::block::Stmt>,
        completion: Option<Vec<crate::block::Stmt>>,
        in_completion: bool,
    },
    With {
        keyword: String,
        bindings: Vec<(String, String)>,
        body: Vec<crate::block::Stmt>,
    },
    Try {
        attempt: Vec<crate::block::Stmt>,
        /// The block that runs when the attempt raised nothing.
        success: Option<Vec<crate::block::Stmt>>,
        /// The closing block, when the source stated one.
        finally: Option<Vec<crate::block::Stmt>>,
        /// The handlers, in source order; `current` is the one being filled.
        handlers: Vec<(String, Vec<crate::block::Stmt>)>,
        current: Option<usize>,
        /// The `else` marker was seen; the next statements fill the success arm.
        in_success: bool,
        /// The `finally` marker was seen; the next statements fill the closing.
        in_finally: bool,
    },
    Arm {
        pattern: String,
        body: Vec<crate::block::Stmt>,
        /// The arm's value, carried on the arm effect.
        tail: Option<String>,
        /// The source arm was unbraced: its body is one expression.
        inline: bool,
    },
    Dispatch {
        scrutinee: String,
        arms: Vec<(String, Vec<crate::block::Stmt>, Option<String>, bool)>,
    },
}

impl Frame {
    fn body(&mut self) -> Result<&mut Vec<crate::block::Stmt>, String> {
        match self {
            Frame::When {
                then,
                otherwise,
                in_else,
                ..
            } => Ok(if *in_else { otherwise } else { then }),
            Frame::Loop {
                body,
                completion,
                in_completion,
                ..
            } => Ok(if *in_completion {
                completion.get_or_insert_with(Vec::new)
            } else {
                body
            }),
            Frame::While {
                body,
                completion,
                in_completion,
                ..
            } => Ok(if *in_completion {
                completion.get_or_insert_with(Vec::new)
            } else {
                body
            }),
            Frame::Arm { body, .. } => Ok(body),
            Frame::With { body, .. } => Ok(body),
            Frame::Try {
                attempt,
                handlers,
                current,
                success,
                finally,
                in_success,
                in_finally,
                ..
            } => Ok(if *in_finally {
                finally.get_or_insert_with(Vec::new)
            } else if *in_success {
                success.get_or_insert_with(Vec::new)
            } else if let Some(at) = *current {
                &mut handlers[at].1
            } else {
                attempt
            }),
            // A dispatch holds arms; a bare statement is not one.
            Frame::Dispatch { .. } => Err("a dispatch carries arms, not statements".to_string()),
        }
    }
}

/// The body the next statement belongs to: the innermost frame, or the
/// function's statement list.
fn open<'a>(
    frames: &'a mut [Frame],
    stmts: &'a mut Vec<crate::block::Stmt>,
) -> Result<&'a mut Vec<crate::block::Stmt>, String> {
    match frames.last_mut() {
        Some(frame) => frame.body(),
        None => Ok(stmts),
    }
}

/// A restated local declaration (`then `struct …`` and its siblings): scoped
/// to the block, so it may follow the tail without being unreachable code.
fn declaration_effect(effect: &crate::spec::Effect) -> bool {
    effect.kind == "stmt"
        && [
            "const ", "static ", "struct ", "enum ", "impl ", "fn ", "trait ", "type ", "use ",
        ]
        .iter()
        .any(|cue| effect.object.trim_start().starts_with(cue))
}

fn build_sequence(
    effects: &[crate::spec::Effect],
) -> Result<(Vec<crate::block::Stmt>, Option<String>), String> {
    use crate::block::{Cond, Stmt, Terminator};
    let mut stmts: Vec<Stmt> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    let mut tail = None;
    let mut guard: Option<Cond> = None;
    let node = |effect: &crate::spec::Effect| -> Result<Stmt, String> {
        match effect.kind {
            "stmt" => Ok(Stmt::Store {
                value: effect.object.clone(),
                terminator: Terminator::of_form(&effect.form),
            }),
            "state" => {
                let op = StateRelation::from_name(&effect.relation)
                    .ok_or_else(|| format!("no state relation `{}`", effect.relation))?;
                // A drop removes an element and takes no value; every other
                // state relation writes the object the sentence stated.
                // A drop removes an element and takes no value; every other
                // state relation writes the object the sentence stated.
                let value = match op {
                    StateRelation::DropLast | StateRelation::DropFirst => None,
                    _ => Some(value_expr(&effect.object)),
                };
                Ok(Stmt::Mutate {
                    collection: effect.subject.clone(),
                    op,
                    value,
                    guard: None,
                    terminator: Terminator::of_form(&effect.form),
                })
            }
            other => Err(format!("a sequence carries no `{other}`")),
        }
    };
    // A guard scopes the next node; a binding included.
    let scoped = |made: Stmt, guard: &mut Option<Cond>| match guard.take() {
        Some(cond) => Stmt::When {
            cond: cond.text,
            then: vec![made],
            otherwise: Vec::new(),
            // A guard scopes one statement: the flat form.
            braced: false,
            else_braced: false,
            chained: false,
        },
        None => made,
    };
    for effect in effects {
        // Nothing may follow the tail of a block: that would be unreachable
        // code restated as a program.
        // A declaration after the tail is scoped to the block, not an
        // executable step; the tail may precede it.
        if tail.is_some() && !effect.kind.starts_with("end") && !declaration_effect(effect) {
            return Err("a tail must be the last clause".to_string());
        }
        match effect.kind {
            "bind" => {
                let made = Stmt::Let {
                    decl: declared(effect),
                    value: value_expr(&effect.relation),
                    terminator: Terminator::of_form(&effect.form),
                };
                open(&mut frames, &mut stmts)?.push(scoped(made, &mut guard));
            }
            "guard" => {
                // A comparison guard's terms are split across subject, relation
                // and object; the writer needs them with their operator
                // (`n === 1`), not the subject alone (`n`). A state guard
                // (`absent`/`present`, `holds`/`negated`) carries its subject.
                let text = match crate::spec::guard_operator(effect) {
                    Some(operator) if !effect.object.trim().is_empty() => {
                        format!("{} {operator} {}", effect.subject, effect.object)
                    }
                    _ => effect.subject.clone(),
                };
                guard = Some(Cond {
                    text,
                    negated: effect.relation == "negated",
                    braced: effect.form != "flat",
                });
            }
            "retif" => open(&mut frames, &mut stmts)?.push(Stmt::ReturnIf {
                cond: effect.subject.clone(),
                value: effect.object.clone(),
                terminator: Terminator::of_form(&effect.form),
            }),
            "when" => {
                // A flat chain keeps flat arms; a bracketed chain keeps blocks.
                let flat = effect.form == "flat" || effect.form == "chain";
                frames.push(Frame::When {
                    cond: effect.subject.clone(),
                    then: Vec::new(),
                    otherwise: Vec::new(),
                    in_else: false,
                    braced: !flat,
                    else_braced: true,
                    chained: effect.form == "chain" || effect.form == "braced-chain",
                });
            }
            "otherwise" => match frames.last_mut() {
                Some(Frame::When {
                    in_else,
                    else_braced,
                    ..
                }) => {
                    *in_else = true;
                    *else_braced = effect.form != "flat";
                }
                _ => return Err("an `otherwise` needs a `when`".to_string()),
            },
            "endwhen" => match frames.pop() {
                Some(Frame::When {
                    cond,
                    then,
                    otherwise,
                    braced,
                    else_braced,
                    chained,
                    ..
                }) => open(&mut frames, &mut stmts)?.push(Stmt::When {
                    cond,
                    then,
                    otherwise,
                    braced,
                    else_braced,
                    chained,
                }),
                _ => return Err("an `endwhen` needs a `when`".to_string()),
            },
            "while" => frames.push(Frame::While {
                cond: effect.subject.clone(),
                body: Vec::new(),
                completion: None,
                in_completion: false,
            }),
            "endwhile" => match frames.pop() {
                Some(Frame::While {
                    cond,
                    body,
                    completion,
                    ..
                }) => open(&mut frames, &mut stmts)?.push(crate::block::Stmt::While {
                    cond,
                    body,
                    completion,
                }),
                _ => return Err("an `endwhile` needs a `while`".to_string()),
            },
            "loop" => frames.push(Frame::Loop {
                keyword: effect.form.clone(),
                pattern: effect.subject.clone(),
                iter: effect.relation.clone(),
                body: Vec::new(),
                completion: None,
                in_completion: false,
            }),
            // The loop's completion arm: what runs when no `break` fired.
            "completed" => match frames.last_mut() {
                Some(Frame::Loop {
                    completion,
                    in_completion,
                    ..
                })
                | Some(Frame::While {
                    completion,
                    in_completion,
                    ..
                }) => {
                    *completion = Some(Vec::new());
                    *in_completion = true;
                }
                _ => return Err("a loop `else` needs a loop".to_string()),
            },
            "stmt" if effect.form == "with" || effect.form == "async with" => {
                frames.push(Frame::With {
                    keyword: effect.form.clone(),
                    bindings: vec![(effect.subject.clone(), effect.relation.clone())],
                    body: Vec::new(),
                })
            }
            // A further binding of the scope just opened: one lifetime, a list
            // of managers. The body begins only after the whole header.
            "with" => match frames.last_mut() {
                Some(Frame::With { bindings, .. }) => {
                    bindings.push((effect.subject.clone(), effect.relation.clone()));
                }
                _ => return Err("a `with` binding needs a scope".to_string()),
            },
            "endwith" => match frames.pop() {
                Some(Frame::With {
                    keyword,
                    bindings,
                    body,
                }) => open(&mut frames, &mut stmts)?.push(Stmt::With {
                    keyword,
                    bindings,
                    body,
                }),
                _ => return Err("an `endwith` needs a `with`".to_string()),
            },
            "try" => frames.push(Frame::Try {
                attempt: Vec::new(),
                handlers: Vec::new(),
                current: None,
                success: None,
                finally: None,
                in_success: false,
                in_finally: false,
            }),
            "success" => match frames.last_mut() {
                Some(Frame::Try {
                    success,
                    in_success,
                    ..
                }) => {
                    *success = Some(Vec::new());
                    *in_success = true;
                }
                _ => return Err("a `success` needs a `try`".to_string()),
            },
            // Each `except` opens its own handler: a recovery may catch
            // more than one type, and each body is filled in turn.
            "except" => match frames.last_mut() {
                Some(Frame::Try {
                    handlers,
                    current,
                    in_success,
                    ..
                }) => {
                    handlers.push((effect.subject.clone(), Vec::new()));
                    *current = Some(handlers.len() - 1);
                    *in_success = false;
                }
                _ => return Err("an `except` needs a `try`".to_string()),
            },
            "finally" => match frames.last_mut() {
                Some(Frame::Try {
                    finally,
                    in_finally,
                    ..
                }) => {
                    *finally = Some(Vec::new());
                    *in_finally = true;
                }
                _ => return Err("a `finally` needs a `try`".to_string()),
            },
            "endtry" => match frames.pop() {
                Some(Frame::Try {
                    attempt,
                    handlers,
                    success,
                    finally,
                    ..
                }) => open(&mut frames, &mut stmts)?.push(Stmt::Try {
                    attempt,
                    handlers,
                    success,
                    finally,
                }),
                _ => return Err("an `endtry` needs a `try`".to_string()),
            },
            "endloop" => match frames.pop() {
                Some(Frame::Loop {
                    keyword,
                    pattern,
                    iter,
                    body,
                    completion,
                    ..
                }) => open(&mut frames, &mut stmts)?.push(Stmt::Loop {
                    keyword,
                    pattern,
                    iter,
                    body,
                    completion,
                }),
                _ => return Err("an unbalanced loop body".to_string()),
            },
            "dispatch" => frames.push(Frame::Dispatch {
                scrutinee: effect.subject.clone(),
                arms: Vec::new(),
            }),
            "arm" => match frames.last() {
                Some(Frame::Dispatch { .. }) => frames.push(Frame::Arm {
                    pattern: effect.subject.clone(),
                    body: Vec::new(),
                    tail: Some(effect.declaration.clone()).filter(|tail| !tail.is_empty()),
                    inline: effect.form == "expr",
                }),
                _ => return Err("an `arm` needs a `dispatch`".to_string()),
            },
            "endarm" => match frames.pop() {
                Some(Frame::Arm {
                    pattern,
                    body,
                    tail,
                    inline,
                }) => match frames.last_mut() {
                    Some(Frame::Dispatch { arms, .. }) => arms.push((pattern, body, tail, inline)),
                    _ => return Err("an `arm` needs a `dispatch`".to_string()),
                },
                _ => return Err("an `endarm` needs an `arm`".to_string()),
            },
            "enddispatch" => match frames.pop() {
                Some(Frame::Dispatch { scrutinee, arms }) => {
                    open(&mut frames, &mut stmts)?.push(Stmt::Match { scrutinee, arms })
                }
                _ => return Err("an `enddispatch` needs a `dispatch`".to_string()),
            },
            // A statement the source terminated with `return`: a step, never
            // the block's value tail. The form names the statement; every
            // other `stmt` is a restated store.
            "stmt" if effect.form == "return" => {
                open(&mut frames, &mut stmts)?.push(Stmt::Return {
                    value: effect.object.clone(),
                    terminator: Terminator::Terminated,
                })
            }
            "stmt" | "state" => {
                let made = node(effect)?;
                open(&mut frames, &mut stmts)?.push(scoped(made, &mut guard));
            }
            "return" => {
                let value = return_value(effect).to_string();
                match guard.take() {
                    // A guard before a return is an early return.
                    Some(cond) => open(&mut frames, &mut stmts)?.push(Stmt::ReturnIf {
                        cond: cond.text,
                        value,
                        terminator: Terminator::of_form(&effect.form),
                    }),
                    // Inside a block a return is a statement; only the
                    // top-level clause sequence has a tail.
                    None if !frames.is_empty() => {
                        open(&mut frames, &mut stmts)?.push(Stmt::Return {
                            value,
                            terminator: Terminator::of_form(&effect.form),
                        })
                    }
                    // `return;` at the end is no tail at all.
                    None if value.trim().is_empty() => {}
                    None => tail = Some(value),
                }
            }
            other => return Err(format!("a sequence carries no `{other}`")),
        }
    }
    if let Some(frame) = frames.first() {
        let kind = match frame {
            Frame::When { .. } => "when",
            Frame::Loop { .. } => "loop",
            Frame::While { .. } => "while",
            Frame::With { .. } => "with",
            Frame::Try { .. } => "try",
            Frame::Arm { .. } => "arm",
            Frame::Dispatch { .. } => "dispatch",
        };
        return Err(format!("an unclosed `{kind}`"));
    }
    if guard.is_some() {
        return Err("a guard must scope a statement".to_string());
    }
    Ok((stmts, tail))
}

/// A state body: `state` effects in sentence order, each with the `guard` that
/// precedes it. A guard with no following mutation refuses.
fn state_body(spec: &Spec) -> Result<Body, String> {
    let mut steps = Vec::new();
    let mut guard: Option<StateGuard> = None;
    for effect in &spec.effects {
        match effect.kind {
            "guard" => {
                // A guard is a condition, not necessarily a bare slot: a call
                // that answers true or false guards the same mutation.
                if !identifier(&effect.subject)
                    && !crate::code_source::is_expression(&effect.subject)
                {
                    return Err("a state guard needs a plain condition".to_string());
                }
                let negated = match effect.relation.as_str() {
                    "negated" => true,
                    "holds" => false,
                    other => return Err(format!("an unsupported guard relation `{other}`")),
                };
                guard = Some(StateGuard {
                    subject: effect.subject.clone(),
                    negated,
                    braced: effect.form != "flat",
                });
            }
            "state" => {
                let relation = StateRelation::from_name(&effect.relation).ok_or_else(|| {
                    format!("an unsupported state relation `{}`", effect.relation)
                })?;
                if relation == StateRelation::Set || relation.compound() {
                    if !crate::block::place(&effect.subject) {
                        return Err("an assignment needs a place".to_string());
                    }
                } else if !crate::block::place(&effect.subject) {
                    // A collection may be a field path (`this.items`): the
                    // sentence carries the place, and the writer spells it.
                    return Err("the collection is not a place".to_string());
                }
                let code = crate::sequence::span_content(effect.object.trim()).is_some();
                let value = value_text(&effect.object);
                match relation {
                    StateRelation::InsertFront | StateRelation::Append => {
                        // The inserted value is an expression, not a name:
                        // `byte as char`, a call, a literal.
                        if !value_ok(&effect.object) {
                            return Err("an insert needs one value".to_string());
                        }
                    }
                    StateRelation::DropLast | StateRelation::DropFirst => {
                        if !value.is_empty() {
                            return Err("a drop takes no value".to_string());
                        }
                    }
                    StateRelation::Set
                    | StateRelation::Add
                    | StateRelation::Subtract
                    | StateRelation::Multiply
                    | StateRelation::Divide => {
                        if !value_ok(&effect.object) {
                            return Err("an assignment needs one value".to_string());
                        }
                    }
                    StateRelation::AppendText => {
                        if !value_ok(&effect.object) {
                            return Err("a text append needs one value".to_string());
                        }
                    }
                }
                steps.push(StateStep {
                    collection: effect.subject.clone(),
                    relation,
                    value,
                    code,
                    guard: guard.take(),
                });
            }
            other => {
                return Err(format!(
                    "a state body carries state and guard effects, not `{other}`"
                ));
            }
        }
    }
    if guard.is_some() {
        return Err("a guard must scope a state mutation".to_string());
    }
    if steps.is_empty() {
        return Err("a state body needs one mutation".to_string());
    }
    Ok(Body::State(steps))
}

/// The parameter a collection names: the collection itself when it is a
/// place, else the base of the expression (`text.splitlines()` -> `text`).
/// A reduce over an expression cannot name its argument with the expression.
fn collection_param(collection: &str) -> String {
    let head: String = collection
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .collect();
    let rest = &collection[head.len()..];
    if !head.is_empty()
        && !head.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        && (rest.is_empty() || rest.starts_with(['.', '(', '[']))
    {
        head
    } else {
        collection.to_string()
    }
}

/// The free identifiers a key expression reads: not the binder, not a field
/// or method name (after `.`/`::`), not a literal/keyword, and not a callee
/// (followed by `(`). First occurrence wins. The key's arithmetic is the
/// element's, so the caller gives them the element's type.
fn free_key_vars(expression: &str, binder: &str) -> Vec<String> {
    let chars: Vec<char> = expression.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            let word: String = chars[start..at].iter().collect();
            let before = start.checked_sub(1).and_then(|i| chars.get(i)).copied();
            let after = chars.get(at).copied();
            let skip = word == binder
                || matches!(
                    word.as_str(),
                    "true" | "false" | "none" | "null" | "self" | "Self" | "mut" | "as"
                )
                || matches!(before, Some('.') | Some(':'))
                || after == Some('(')
                || after == Some(':');
            if !skip && !out.contains(&word) {
                out.push(word);
            }
            continue;
        }
        at += 1;
    }
    out
}

/// The declared signature a leaf operation states: the value parameters and
/// the return type its idiom carries. One table, keyed by the operation.
fn leaf_signature(name: &str, leaf: &Leaf) -> Signature {
    let value = |at: usize| match leaf.args.get(at) {
        Some(LeafArg::Value(value)) => value.clone(),
        _ => String::new(),
    };
    let param = |at: usize, ty: Type| vec![(value(at), ty)];
    let (params, ret) = match leaf.op {
        LeafOp::QuotientRemainder => (
            vec![(value(0), Type::Int), (value(1), Type::Int)],
            Type::Int,
        ),
        LeafOp::DigitCount => (param(0, Type::Int), Type::Int),
        LeafOp::WriteBackwards => (
            vec![(value(0), Type::Int), (value(1), Type::Int)],
            Type::Unit,
        ),
        LeafOp::Utf8Slice => (param(0, Type::String), Type::String),
        LeafOp::EmptyDefault => (
            Vec::new(),
            match value(0).as_str() {
                "String" => Type::String,
                _ => Type::Int,
            },
        ),
        LeafOp::JsonPairs => (param(0, Type::String), Type::String),
        LeafOp::GuardedJoin => (Vec::new(), Type::String),
        LeafOp::PathTail | LeafOp::LastSegment => (param(0, Type::String), Type::String),
        LeafOp::Scan => (
            vec![(collection_param(&value(0)), Type::String)],
            Type::String,
        ),
    };
    Signature {
        name: name.to_string(),
        params,
        ret,
    }
}

pub fn signature(name: &str, body: &Body) -> Signature {
    match body {
        // A dispatch has no element type: its scrutinee is a value and the
        // arms decide the return.
        Body::Fold { iter, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&iter.clone()), Type::IntSlice)],
            ret: Type::Int,
        },
        Body::FilterMap { collection, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(collection), Type::IntSlice)],
            ret: Type::IntSlice,
        },
        Body::ValueReturn { .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: Type::Int,
        },
        Body::ValueDispatch { .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: Type::Int,
        },
        Body::Recover { .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: Type::Int,
        },
        Body::First { collection, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&collection.clone()), Type::IntSlice)],
            ret: Type::Int,
        },
        Body::FirstIndex { collection, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&collection.clone()), Type::IntSlice)],
            ret: Type::Int,
        },
        Body::Quantify { iter, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&iter.clone()), Type::IntSlice)],
            ret: Type::Bool,
        },
        Body::FoldBy(fold) => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: fold_return(&fold.identity),
        },
        Body::ArgMin {
            transform,
            key,
            target,
            order,
            no_winner,
            ..
        } => {
            // The partial-domain row is the float key (`distance = +INFINITY`
            // and `d < distance`); the total element row is ordered/integer.
            let float = matches!(order, KeyOrder::Partial(_));
            let element = if float { Type::Float } else { Type::Int };
            let slice = if float {
                Type::FloatSlice
            } else {
                Type::IntSlice
            };
            let mut params = vec![(collection_param(&transform.collection.clone()), slice)];
            for free in free_key_vars(&key.1, &key.0) {
                params.push((free, element));
            }
            Signature {
                name: name.to_string(),
                params,
                ret: match (target, no_winner) {
                    (ArgTarget::Element, NoWinner::Partial)
                    | (ArgTarget::Index, NoWinner::Partial) => Type::OptionInt,
                    _ => Type::Int,
                },
            }
        }
        Body::Reduce {
            collection,
            reduction,
            identity,
            ..
        } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&collection.clone()), Type::IntSlice)],
            ret: if identity.is_none() && matches!(reduction, Reduction::Min | Reduction::Max) {
                Type::OptionInt
            } else {
                Type::Int
            },
        },
        Body::Render { collection, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&collection.clone()), Type::IntSlice)],
            ret: Type::String,
        },
        Body::Join { .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: Type::String,
        },
        Body::Fallback { values, .. } => {
            let mut params: Vec<(String, Type)> = Vec::new();
            for value in values {
                for token in value.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
                    if token.is_empty()
                        || token.chars().all(|ch| ch.is_ascii_digit())
                        || params.iter().any(|(name, _)| name == token)
                    {
                        continue;
                    }
                    params.push((token.to_string(), Type::String));
                }
            }
            Signature {
                name: name.to_string(),
                params,
                ret: Type::String,
            }
        }
        Body::Leaf(leaf) => leaf_signature(name, leaf),
        Body::ListJoin { values, .. } => {
            // A value that is a bare name is a parameter; the join's element
            // law is text, so the default type is the string. A literal or a
            // call is not a parameter.
            let mut params: Vec<(String, Type)> = Vec::new();
            for value in values {
                let value = value.trim();
                if !value.is_empty()
                    && value.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                    && !value.chars().next().is_some_and(|ch| ch.is_ascii_digit())
                    && !params.iter().any(|(name, _)| name == value)
                {
                    params.push((value.to_string(), Type::String));
                }
            }
            Signature {
                name: name.to_string(),
                params,
                ret: Type::String,
            }
        }
        Body::FilterJoin { collection, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&collection.clone()), Type::IntSlice)],
            ret: Type::String,
        },
        Body::GroupBy { collection, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&collection.clone()), Type::String)],
            ret: Type::String,
        },
        Body::Dedup { collection, .. } => Signature {
            name: name.to_string(),
            params: vec![(collection_param(&collection.clone()), Type::IntSlice)],
            ret: Type::IntSlice,
        },
        Body::Transform(transform) => Signature {
            name: name.to_string(),
            params: vec![(
                collection_param(&transform.collection.clone()),
                Type::IntSlice,
            )],
            ret: Type::IntSlice,
        },
        Body::Compute { left, right, .. } => {
            let mut params = Vec::new();
            for side in [left, right] {
                if identifier(side) {
                    params.push((side.clone(), Type::Int));
                }
            }
            Signature {
                name: name.to_string(),
                params,
                ret: Type::Int,
            }
        }
        Body::Sequence { tail, .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: if tail.is_some() {
                Type::Int
            } else {
                Type::Unit
            },
        },
        Body::SequenceBody { tail, .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: signature(name, tail).ret,
        },
        Body::Quote { .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: Type::Int,
        },
        Body::LoopThen { .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: Type::Unit,
        },
        Body::Restate { .. } => Signature {
            name: name.to_string(),
            params: Vec::new(),
            ret: Type::Int,
        },
        // The cases name the parameters; the outcomes give the shape, not the
        // types, so the adapter types every parameter as its integer type.
        Body::Guards { arms, otherwise } => {
            let mut params = Vec::new();
            for (condition, outcome) in arms
                .iter()
                .chain(std::iter::once(&(String::new(), otherwise.clone())))
            {
                for token in condition
                    .split_whitespace()
                    .chain(outcome.split_whitespace())
                {
                    let token =
                        token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
                    if identifier(token)
                        && !matches!(token, "true" | "false")
                        && !params.iter().any(|(param, _)| param == token)
                    {
                        params.push((token.to_string(), Type::Int));
                    }
                }
            }
            Signature {
                name: name.to_string(),
                params,
                ret: Type::Int,
            }
        }
        Body::State(steps) => {
            let mut params = Vec::new();
            for step in steps {
                if !params.iter().any(|(param, _)| param == &step.collection) {
                    params.push((step.collection.clone(), Type::IntSlice));
                }
                if identifier(&step.value) && !params.iter().any(|(param, _)| param == &step.value)
                {
                    params.push((step.value.clone(), Type::Int));
                }
                if let Some(guard) = &step.guard
                    && !params.iter().any(|(param, _)| param == &guard.subject)
                {
                    params.push((guard.subject.clone(), Type::Bool));
                }
            }
            Signature {
                name: name.to_string(),
                params,
                ret: Type::Unit,
            }
        }
    }
}

#[cfg(test)]
mod leaf_table_tests {
    use super::*;

    #[test]
    fn a_leaf_name_round_trips_and_lowers_to_one_app() {
        let ops = [
            LeafOp::Scan,
            LeafOp::LastSegment,
            LeafOp::PathTail,
            LeafOp::GuardedJoin,
            LeafOp::JsonPairs,
            LeafOp::EmptyDefault,
            LeafOp::Utf8Slice,
            LeafOp::WriteBackwards,
            LeafOp::QuotientRemainder,
            LeafOp::DigitCount,
        ];
        for op in ops {
            assert_eq!(Leaf::op_named(op.name()), Some(op), "{}", op.name());
            let leaf = Body::Leaf(Leaf {
                op,
                args: vec![LeafArg::Value("x".to_string())],
            });
            let key = leaf.key();
            assert!(
                key.contains(&format!("\"{}\"", op.name())),
                "{} is not one named app: {key}",
                op.name()
            );
        }
        // A place is a place, not a literal.
        let leaf = Body::Leaf(Leaf {
            op: LeafOp::WriteBackwards,
            args: vec![
                LeafArg::Value("n".to_string()),
                LeafArg::Place("out".to_string()),
            ],
        });
        let key = leaf.key();
        assert!(key.contains("out"), "{key}");
        assert!(!key.contains("lit:\"out\""), "{key}");
        // An effect is not an operation; a scan is.
        assert_eq!(LeafOp::WriteBackwards.operation(), Err("effect"));
        assert_eq!(LeafOp::Scan.operation(), Ok("scan"));
    }
}

#[cfg(test)]
mod tests {
    use super::{Body, Reduction, body_from_spec};

    #[test]
    fn a_guard_chain_default_marker_is_not_the_value() {
        let spec =
            crate::spec::project_prose("body", "`t` returns `2.5` when `n > 0`; otherwise `1.5`.")
                .expect("spec");
        let body = body_from_spec(&spec).expect("body");
        let Body::Sequence { stmts, tail, .. } = &body else {
            panic!("a guard chain is a sequence, not {body:?}");
        };
        assert_eq!(
            stmts,
            &[crate::block::Stmt::ReturnIf {
                cond: "n > 0".to_string(),
                value: "2.5".to_string(),
                terminator: crate::block::Terminator::Terminated,
            }]
        );
        assert_eq!(tail.as_deref(), Some("1.5"));
    }

    #[test]
    fn a_value_tail_carries_the_clauses_before_it() {
        // A body that binds a local and returns a filter states the filter as
        // its value tail. The prefix belongs to the body: an emitter that
        // spelled only the filter would drop the binding and the guard.
        let spec = crate::spec::project_prose(
            "body",
            "`f` binds `term` to `searchTerm.trim()`; when `!term`, then `return options`; keeps each `option` in `options` when `option.includes(term) || option.length > 0`.",
        )
        .expect("spec");
        let body = body_from_spec(&spec).expect("body");
        let Body::Transform(transform) = &body else {
            panic!("a filter tail is a transform, not {body:?}");
        };
        assert_eq!(transform.collection, "options");
        assert_eq!(transform.prefix.len(), 2);
        let block = crate::block::Block::from_body(&body).expect("block");
        assert_eq!(block.stmts.len(), 2);
        assert!(matches!(
            block.tail.as_ref(),
            Some(crate::block::Tail::Value(crate::block::Expr::Pipeline {
                reduction: None,
                ..
            }))
        ));
        let back = crate::block::Block::from_body(&body).and_then(|block| block.to_body());
        let Ok(Body::Transform(again)) = back else {
            panic!("the block inverse is a transform");
        };
        assert_eq!(again.prefix.len(), 2);
    }

    #[test]
    fn a_reduction_tail_carries_its_statements() {
        let spec = crate::spec::project_prose(
            "body",
            "`Store.load` binds `res` to `await fetch(url)`; binds `data` to `(await res.json()) as Item[]`; then `data.forEach((item) => this.add(item))`; returns the count of `data`.",
        )
        .expect("spec");
        let body = body_from_spec(&spec).expect("body");
        let Body::Reduce {
            reduction,
            transform,
            ..
        } = &body
        else {
            panic!("a reduction tail is a reduction, not {body:?}");
        };
        assert_eq!(*reduction, Reduction::Count);
        assert_eq!(transform.collection, "data");
        // The clauses before the reduction are its statements, in order.
        assert_eq!(transform.prefix.len(), 3);
        // The block is the sentence's: statements and a pipeline value tail.
        let block = crate::block::Block::from_body(&body).expect("block");
        assert_eq!(block.stmts.len(), 3);
        assert!(matches!(
            block.tail.as_ref(),
            Some(crate::block::Tail::Value(crate::block::Expr::Pipeline {
                reduction: Some(Reduction::Count),
                ..
            }))
        ));
        // The lowering is its own inverse.
        assert_eq!(block.to_body().expect("inverse"), body);
    }

    #[test]
    fn a_pure_conditional_chain_is_a_value_return() {
        let spec = crate::spec::project_prose(
            "p",
            "`f` returns `1` when `let Some(x) = v`; otherwise `0`.",
        )
        .expect("chain");
        assert!(
            matches!(
                body_from_spec(&spec).expect("body"),
                Body::ValueReturn { .. }
            ),
            "a pure chain is a value return, not a statement sequence"
        );
    }

    use super::binding_pattern;

    #[test]
    fn a_comma_binding_is_a_pattern_not_a_place() {
        assert!(binding_pattern("items, errors"));
        assert!(binding_pattern("old, new"));
        // A product of places is a destructuring target too: Python unpacks
        // into fields and indexes. The shared writer states it; an adapter
        // whose pattern grammar takes names only refuses it by name.
        assert!(binding_pattern("items[0], errors"));
        assert!(binding_pattern("self.items, errors"));
        // A lone place is a store, not a pattern.
        assert!(!binding_pattern("items[0]"));
        assert!(!binding_pattern("self.items"));
        // A product value is the mirror of a product target: the adapter
        // spells it (`items, errors = text.split(":"), []`).
        let spec = crate::spec::project_prose(
            "p",
            "`f` binds `items, errors` to `text.split(\":\"), []`; returns `items`.",
        )
        .expect("spec");
        assert!(matches!(
            body_from_spec(&spec).expect("a product value"),
            Body::Restate { .. }
        ));
        // One call value is one destructuring sentence.
        let spec = crate::spec::project_prose(
            "p",
            "`f` binds `items, errors` to `parse_lines(text)`; returns `items`.",
        )
        .expect("spec");
        assert!(matches!(
            body_from_spec(&spec).expect("body"),
            Body::Restate { .. }
        ));
    }

    #[test]
    fn a_struct_pattern_is_a_binding_pattern() {
        // `let Loop { name, .. } = parts;` is legal Rust; the pattern is
        // written verbatim and the binders are the compiler's to check.
        assert!(binding_pattern("Loop { name, prefix }"));
        assert!(binding_pattern("Build { parts }"));
        assert!(binding_pattern("E::V { x }"));
        assert!(!binding_pattern("loop { name }"));
    }

    use super::*;
    use crate::spec::project_request;

    #[test]
    fn a_body_key_erases_spelling() {
        let transform = Transform {
            collection: "values".to_string(),
            filter: None,
            map: None,
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        };
        let base = Body::Reduce {
            collection: "values".to_string(),
            reduction: Reduction::Sum,
            transform: transform.clone(),
            identity: Some("0".to_string()),
        };
        let mut spelled = base.clone();
        if let Body::Reduce { transform, .. } = &mut spelled {
            transform.prefix.push(crate::block::Stmt::Let {
                decl: "x".to_string(),
                value: crate::block::Expr::Text("1".to_string()),
                terminator: crate::block::Terminator::Terminated,
            });
            transform.binders = Some(("a".to_string(), "b".to_string()));
            transform.copied = true;
            transform.cloned = true;
            transform.map_ref = true;
        }
        assert_eq!(base.key(), spelled.key());
        let other = Body::Reduce {
            collection: "values".to_string(),
            reduction: Reduction::Max,
            transform,
            identity: None,
        };
        assert_ne!(base.key(), other.key());
    }

    fn argmin_index(param: &str) -> Body {
        Body::ArgMin {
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
            key: (param.to_string(), format!("({param} - time).abs()")),
            target: ArgTarget::Index,
            tie: Tie::First,
            order: KeyOrder::Partial(KeyDomain::BelowPosInf),
            no_winner: NoWinner::FirstIndex,
        }
    }

    #[test]
    fn an_argmin_signature_binds_the_key_free_variable() {
        let signature = signature("at", &argmin_index("sample"));
        assert!(
            signature
                .params
                .contains(&("times".to_string(), Type::FloatSlice)),
            "{signature:?}"
        );
        assert!(
            signature
                .params
                .contains(&("time".to_string(), Type::Float)),
            "{signature:?}"
        );
        assert_eq!(signature.ret, Type::Int, "{signature:?}");
    }

    #[test]
    fn an_argmin_key_erases_its_binder_and_keeps_its_policy() {
        assert_eq!(argmin_index("sample").key(), argmin_index("element").key());
        let make = |target, tie, order, no_winner| {
            let mut body = argmin_index("sample");
            if let Body::ArgMin {
                target: t,
                tie: u,
                order: o,
                no_winner: n,
                ..
            } = &mut body
            {
                *t = target;
                *u = tie;
                *o = order;
                *n = no_winner;
            }
            body.key()
        };
        assert_ne!(
            argmin_index("sample").key(),
            make(
                ArgTarget::Element,
                Tie::First,
                KeyOrder::Partial(KeyDomain::BelowPosInf),
                NoWinner::FirstIndex
            )
        );
        assert_ne!(
            argmin_index("sample").key(),
            make(
                ArgTarget::Index,
                Tie::Last,
                KeyOrder::Partial(KeyDomain::BelowPosInf),
                NoWinner::FirstIndex
            )
        );
    }

    #[test]
    fn a_body_key_erases_binder_names() {
        let make = |param: &str| Body::Reduce {
            collection: "values".to_string(),
            reduction: Reduction::Sum,
            transform: Transform {
                collection: "values".to_string(),
                filter: Some(Filter::Expr(
                    format!("{param} % 2 == 0"),
                    Some(param.to_string()),
                )),
                map: Some((param.to_string(), format!("{param}.item"))),
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            identity: Some("0".to_string()),
        };
        assert_eq!(make("x").key(), make("element").key());
        // A field named like the binder is not the binder: `_0.item`, not
        // `_0._0`.
        let key = make("item").key();
        assert!(key.contains("_0.item"), "{key}");
        assert!(!key.contains("_0._0"), "{key}");
        // A different map value is a different operation.
        let mut other = make("x");
        if let Body::Reduce { transform, .. } = &mut other {
            transform.map = Some(("x".to_string(), "x.other".to_string()));
        }
        assert_ne!(make("x").key(), other.key());
    }

    #[test]
    fn an_argmin_sentence_reads_to_one_body() {
        let sentence = "returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`";
        let spec = crate::spec::project_prose("at", sentence).expect("spec");
        let body = from_spec(&spec).expect("body");
        let Body::ArgMin {
            key,
            target,
            order,
            no_winner,
            ..
        } = body
        else {
            panic!("{body:?}");
        };
        assert_eq!(
            key,
            ("sample".to_string(), "(sample - time).abs()".to_string())
        );
        assert_eq!(target, ArgTarget::Index);
        assert_eq!(order, KeyOrder::Partial(KeyDomain::BelowPosInf));
        assert_eq!(no_winner, NoWinner::FirstIndex);

        let sentence = "returns the `event` in `events` with the smallest `event.page` or `None`";
        let spec = crate::spec::project_prose("earliest", sentence).expect("spec");
        let body = from_spec(&spec).expect("body");
        let Body::ArgMin {
            target,
            order,
            no_winner,
            key,
            ..
        } = body
        else {
            panic!("{body:?}");
        };
        assert_eq!(target, ArgTarget::Element);
        assert_eq!(order, KeyOrder::Total);
        assert_eq!(no_winner, NoWinner::Partial);
        assert_eq!(key, ("event".to_string(), "event.page".to_string()));
    }

    #[test]
    fn an_argmin_is_a_sequence_value_tail() {
        let sentence = "binds `time` to `start`; returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`";
        let spec = crate::spec::project_prose("at", sentence).expect("spec");
        let body = from_spec(&spec).unwrap_or_else(|error| panic!("{error}: {spec:?}"));
        let Body::SequenceBody { stmts, tail } = body else {
            panic!("{body:?}");
        };
        assert_eq!(stmts.len(), 1, "{stmts:?}");
        assert!(
            matches!(
                *tail,
                Body::ArgMin {
                    target: ArgTarget::Index,
                    ..
                }
            ),
            "{tail:?}"
        );
    }

    #[test]
    fn a_reduce_and_a_transform_share_one_selection() {
        let (_, spec) = project_request(
            "request",
            "add a function named total that returns the sum of values",
        )
        .expect("sum");
        let body = from_spec(&spec).expect("body");
        assert_eq!(
            body,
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
        );
        assert_eq!(signature("total", &body).ret, Type::Int);

        let (_, spec) = project_request(
            "request",
            "add a function named kept that keeps the values when x > 0 and maps each x to x * 2",
        )
        .expect("filter+map");
        let body = from_spec(&spec).expect("body");
        assert!(matches!(body, Body::Transform(_)));
        assert_eq!(signature("kept", &body).ret, Type::IntSlice);
    }

    #[test]
    fn a_plain_sum_fold_is_a_reduce_in_the_key() {
        let fold = Body::Fold {
            iter: "values".to_string(),
            method: "sum".to_string(),
            init: "0".to_string(),
            acc: None,
            tail: None,
            prefix: Vec::new(),
        };
        let transform = Transform {
            collection: "values".to_string(),
            filter: None,
            map: None,
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        };
        let reduce = Body::Reduce {
            collection: "values".to_string(),
            reduction: Reduction::Sum,
            transform: transform.clone(),
            identity: Some("0".to_string()),
        };
        assert_eq!(fold.key(), reduce.key());
        let mut with_tail = fold.clone();
        if let Body::Fold { acc, tail, .. } = &mut with_tail {
            *acc = Some("sum".to_string());
            *tail = Some("sum + 1".to_string());
        }
        assert_ne!(with_tail.key(), reduce.key());
        let mut with_prefix = fold.clone();
        if let Body::Fold { prefix, .. } = &mut with_prefix {
            prefix.push(("let".to_string(), "x".to_string(), "1".to_string()));
        }
        assert_ne!(with_prefix.key(), reduce.key());
        let count_fold = Body::Fold {
            iter: "values".to_string(),
            method: "count".to_string(),
            init: "0".to_string(),
            acc: None,
            tail: None,
            prefix: Vec::new(),
        };
        let count_reduce = Body::Reduce {
            collection: "values".to_string(),
            reduction: Reduction::Count,
            transform,
            identity: Some("0".to_string()),
        };
        assert_eq!(count_fold.key(), count_reduce.key());
    }

    #[test]
    fn a_guarded_count_loop_is_a_reduce() {
        use crate::block::{Expr, Stmt};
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
        assert_eq!(body.operation(), Ok("reduce"));
        let reduce = Body::Reduce {
            collection: "tasks".to_string(),
            reduction: Reduction::Count,
            transform: Transform {
                collection: "tasks".to_string(),
                filter: Some(Filter::Expr(
                    "!task.done".to_string(),
                    Some("task".to_string()),
                )),
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            identity: Some("0".to_string()),
        };
        assert_eq!(body.key(), reduce.key());
    }

    #[test]
    fn a_guarded_sum_loop_is_a_reduce() {
        use crate::block::{Expr, Stmt};
        let stmts = vec![
            Stmt::Let {
                decl: "mut acc".to_string(),
                value: Expr::Code("0".to_string()),
                terminator: crate::block::Terminator::Terminated,
            },
            Stmt::Loop {
                keyword: "for".to_string(),
                pattern: "x".to_string(),
                iter: "xs".to_string(),
                body: vec![Stmt::When {
                    cond: "*x > 0".to_string(),
                    then: vec![Stmt::Mutate {
                        collection: "acc".to_string(),
                        op: StateRelation::Add,
                        value: Some(Expr::Code("*x".to_string())),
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
            tail: Some("acc".to_string()),
            tail_terminator: crate::block::Terminator::Terminated,
        };
        assert_eq!(body.operation(), Ok("reduce"));
        let reduce = Body::Reduce {
            collection: "xs".to_string(),
            reduction: Reduction::Sum,
            transform: Transform {
                collection: "xs".to_string(),
                filter: Some(Filter::Expr("x > 0".to_string(), Some("x".to_string()))),
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            identity: Some("0".to_string()),
        };
        assert_eq!(body.key(), reduce.key());
    }

    #[test]
    fn a_float_or_multi_accumulator_loop_is_not_a_reduce() {
        use crate::block::{Expr, Stmt};
        let make = |seed: &str, extra: bool| {
            let mut body = vec![Stmt::When {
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
            }];
            if extra {
                body.push(Stmt::Mutate {
                    collection: "other".to_string(),
                    op: StateRelation::Add,
                    value: Some(Expr::Code("1".to_string())),
                    guard: None,
                    terminator: crate::block::Terminator::Terminated,
                });
            }
            Body::Sequence {
                stmts: vec![
                    Stmt::Let {
                        decl: "mut count".to_string(),
                        value: Expr::Code(seed.to_string()),
                        terminator: crate::block::Terminator::Terminated,
                    },
                    Stmt::Loop {
                        keyword: "for".to_string(),
                        pattern: "task".to_string(),
                        iter: "tasks".to_string(),
                        body,
                        completion: None,
                    },
                ],
                tail: Some("count".to_string()),
                tail_terminator: crate::block::Terminator::Terminated,
            }
        };
        assert_ne!(make("0.0", false).operation(), Ok("reduce"));
        assert_ne!(make("1", false).operation(), Ok("reduce"));
        assert_ne!(make("0", true).operation(), Ok("reduce"));
        let mut prefix = make("0", false);
        if let Body::Sequence { stmts, .. } = &mut prefix {
            stmts.insert(
                0,
                Stmt::Let {
                    decl: "let x".to_string(),
                    value: Expr::Code("1".to_string()),
                    terminator: crate::block::Terminator::Terminated,
                },
            );
        }
        assert_ne!(prefix.operation(), Ok("reduce"));
    }

    #[test]
    fn a_plain_sum_fold_is_the_reduce_operation() {
        let fold = Body::Fold {
            iter: "values".to_string(),
            method: "sum".to_string(),
            init: "0".to_string(),
            acc: None,
            tail: None,
            prefix: Vec::new(),
        };
        assert_eq!(fold.operation(), Ok("reduce"));
        let count = Body::Fold {
            iter: "values".to_string(),
            method: "count".to_string(),
            init: "0".to_string(),
            acc: None,
            tail: None,
            prefix: Vec::new(),
        };
        assert_eq!(count.operation(), Ok("reduce"));
        let mut tailed = fold.clone();
        if let Body::Fold { acc, tail, .. } = &mut tailed {
            *acc = Some("sum".to_string());
            *tail = Some("sum + 1".to_string());
        }
        assert_eq!(tailed.operation(), Ok("fold"));
    }

    #[test]
    fn a_sequence_with_a_loop_is_loop_bearing() {
        let loop_stmt = crate::block::Stmt::Loop {
            keyword: "for".to_string(),
            pattern: "x".to_string(),
            iter: "xs".to_string(),
            body: Vec::new(),
            completion: None,
        };
        let body = Body::Sequence {
            stmts: vec![loop_stmt],
            tail: None,
            tail_terminator: crate::block::Terminator::Terminated,
        };
        assert_eq!(body.operation(), Err("loop"));
        let flat = Body::Sequence {
            stmts: Vec::new(),
            tail: None,
            tail_terminator: crate::block::Terminator::Terminated,
        };
        assert_eq!(flat.operation(), Err("sequence"));
    }

    #[test]
    fn an_integer_literal_added_to_a_name_is_one_key() {
        let source_order = Body::Guards {
            arms: vec![("k >= 10".to_string(), "2 + sign".to_string())],
            otherwise: "1 + sign".to_string(),
        };
        let prose_order = Body::Guards {
            arms: vec![("k >= 10".to_string(), "sign + 2".to_string())],
            otherwise: "sign + 1".to_string(),
        };
        assert_eq!(source_order.key(), prose_order.key());

        // A float literal or a call is not a commutative integer spelling.
        let float_left = Body::Guards {
            arms: vec![("k >= 10".to_string(), "2.0 + sign".to_string())],
            otherwise: "1.0 + sign".to_string(),
        };
        let float_right = Body::Guards {
            arms: vec![("k >= 10".to_string(), "sign + 2.0".to_string())],
            otherwise: "sign + 1.0".to_string(),
        };
        assert_ne!(float_left.key(), float_right.key());
        let call_left = Body::Guards {
            arms: vec![("k >= 10".to_string(), "2 + sign.abs()".to_string())],
            otherwise: "1 + sign.abs()".to_string(),
        };
        let call_right = Body::Guards {
            arms: vec![("k >= 10".to_string(), "sign.abs() + 2".to_string())],
            otherwise: "sign.abs() + 1".to_string(),
        };
        assert_ne!(call_left.key(), call_right.key());
    }
}

#[cfg(test)]
mod guard_surface_tests {
    use super::from_spec;

    #[test]
    fn a_comparison_guard_reaches_the_writer_with_its_operator() {
        for condition in ["n === 1", "n !== 1", "n >= 1", "n <= 1", "n != 1"] {
            let sentence = format!("`f` returns `10` when `{condition}`; otherwise `0`.");
            let spec = crate::spec::project_prose("p", &sentence).expect("spec");
            let body = from_spec(&spec).unwrap_or_else(|reason| panic!("{condition}: {reason}"));
            assert!(
                format!("{body:?}").contains(&format!("\"{condition}\"")),
                "{condition} was not carried: {body:?}"
            );
        }
    }
}
