//! The sentences code→prose emits, in one place.
//!
//! A language adapter parses syntax; it does not invent wording. Every law
//! (loop, guard, reduction, filter, map, arithmetic) has one sentence here,
//! and Rust and TypeScript share it.

/// The parts of an accumulator loop sentence.
pub struct Loop<'a> {
    pub name: &'a str,
    pub prefix: &'a str,
    pub pattern: &'a str,
    pub iter: &'a str,
    pub verb: &'a str,
    pub target: &'a str,
    pub value: &'a str,
    pub tail: &'a str,
}

/// A code span. A span that contains a backtick uses a double-backtick fence,
/// so a template literal is quoted without splitting the sentence.
/// A bare one-character owner followed by a known clause cue: `f binds x to 0`.
pub(crate) fn bare_owner(text: &str) -> Option<&str> {
    let text = text.trim();
    let (first, rest) = text.split_once(' ')?;
    if first.chars().count() != 1
        || !first
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    const CUES: [&str; 21] = [
        "binds ",
        "returns ",
        "then ",
        "keeps ",
        "maps each ",
        "for each ",
        // The loop, dispatch, and owner-less body cues: a one-letter owner
        // (`f while …`) must strip exactly like a fenced one.
        "while ",
        "loop [",
        "dispatch ",
        "when ",
        "turns ",
        "declares ",
        "applies ",
        "sets ",
        "appends ",
        "inserts ",
        "drops ",
        "adds ",
        "multiplies ",
        "writes ",
        "removes ",
    ];
    CUES.iter().any(|cue| rest.starts_with(cue)).then_some(rest)
}

/// The display policy, in one place: a code span that is one letter reads
/// better bare (`f returns x`). Every emitted sentence passes here.
pub fn harmonize(sentence: &str) -> String {
    let chars: Vec<char> = sentence.chars().collect();
    let mut out = String::with_capacity(sentence.len());
    let mut at = 0usize;
    while at < chars.len() {
        if chars[at] != '`' {
            out.push(chars[at]);
            at += 1;
            continue;
        }
        let mut run = 0usize;
        while at + run < chars.len() && chars[at + run] == '`' {
            run += 1;
        }
        let content_start = at + run;
        let mut close = None;
        let mut i = content_start;
        while i < chars.len() {
            if chars[i] == '`' {
                let mut r = 0usize;
                while i + r < chars.len() && chars[i + r] == '`' {
                    r += 1;
                }
                if r == run {
                    close = Some(i);
                    break;
                }
                i += r;
                continue;
            }
            i += 1;
        }
        match close {
            Some(end) => {
                let content: String = chars[content_start..end].iter().collect();
                let trimmed = content.trim();
                if run == 1
                    && trimmed.chars().count() == 1
                    && trimmed
                        .chars()
                        .all(|ch| ch.is_ascii_alphabetic() || ch == '_')
                {
                    out.push_str(trimmed);
                } else {
                    for _ in 0..run {
                        out.push('`');
                    }
                    out.push_str(&content);
                    for _ in 0..run {
                        out.push('`');
                    }
                }
                at = end + run;
            }
            None => {
                for _ in 0..run {
                    out.push('`');
                }
                at += run;
            }
        }
    }
    out
}

/// The lead of a clause sentence: the owner's name, with its bindings when
/// there are any. The separator is a space when the name is the first clause
/// and `; ` when the loop or guard is a later one. One assembly law for every
/// adapter: the name is not itself a clause.
pub fn clause_lead(name: &str, prefix: &str) -> (String, &'static str) {
    if prefix.trim().is_empty() {
        (fence(name), " ")
    } else {
        (
            format!("{} {}", fence(name), prefix.trim().trim_end_matches(';')),
            "; ",
        )
    }
}

pub fn fence(text: &str) -> String {
    // The delimiter run must be longer than any run inside the span, or the
    // span closes early: a literal `a``b` needs three, not two. A run longer
    // than one is padded so the content cannot touch the delimiter.
    let longest = text
        .split(|ch| ch != '`')
        .map(|run| run.len())
        .max()
        .unwrap_or(0);
    let run = (longest + 1).max(1);
    let ticks = "`".repeat(run);
    if run > 1 {
        format!("{ticks} {text} {ticks}")
    } else {
        format!("{ticks}{text}{ticks}")
    }
}

/// `X binds a to 0; for each x in xs, adds x to a; returns a.`
pub fn loop_sentence(parts: Loop<'_>) -> String {
    let Loop {
        name,
        prefix,
        pattern,
        iter,
        verb,
        target,
        value,
        tail,
    } = parts;
    let lead = if prefix.is_empty() {
        fence(name)
    } else {
        format!("{} {prefix}", fence(name))
    };
    let clause = loop_clause(verb, target, value);
    format!(
        "{lead}; for each {} in {}, {clause}; returns {}.",
        fence(pattern),
        fence(iter),
        fence(tail)
    )
}

/// The clause for an accumulator update. Addition and appending read
/// `value to target`; multiplication and subtraction read their own way.
pub fn loop_clause(verb: &str, target: &str, value: &str) -> String {
    let (target, value) = (fence(target), fence(value));
    match verb {
        "multiplies" => format!("multiplies {target} by {value}"),
        "divides" => format!("divides {target} by {value}"),
        "subtracts" => format!("subtracts {value} from {target}"),
        // `sets` names the target first; the accumulation verbs name the
        // value first.
        "sets" => format!("sets {target} to {value}"),
        _ => format!("{verb} {value} to {target}"),
    }
}

pub fn guard_block_sentence(
    name: &str,
    condition: &str,
    then: &str,
    then_after: Option<&str>,
    otherwise: &str,
    else_after: Option<&str>,
) -> String {
    let mut text = format!(
        "{} returns {} when {}",
        fence(name),
        fence(then),
        fence(condition)
    );
    if let Some(after) = then_after {
        text.push_str(&format!(" after {}", fence(after)));
    }
    text.push_str(&format!("; otherwise {}", fence(otherwise)));
    if let Some(after) = else_after {
        text.push_str(&format!(" after {}", fence(after)));
    }
    text.push('.');
    text
}

pub fn guard_sentence(name: &str, condition: &str, then: &str, otherwise: &str) -> String {
    guard_sentence_in(name, condition, then, otherwise, false)
}

/// The same chain with the source's guard form: `else` states a flat arm
/// (`if (c) return a; return b;`), `otherwise` a braced one. The word is the
/// only fact the writer needs, and the sentence is where facts live.
pub fn guard_sentence_in(
    name: &str,
    condition: &str,
    then: &str,
    otherwise: &str,
    flat: bool,
) -> String {
    let alternative = if flat { "else" } else { "otherwise" };
    format!(
        "{} returns {} when {}; {alternative} {}.",
        fence(name),
        fence(then),
        fence(condition),
        fence(otherwise)
    )
}

/// A reduction's binder clause: `with binders `sum` and `x``. It is a source
/// fact (the closure the source wrote), so a writer that must name a closure
/// uses it instead of inventing `(a, b)`.
pub fn with_binders(sentence: String, binders: Option<(&str, &str)>) -> String {
    let Some((accumulator, element)) = binders else {
        return sentence;
    };
    let body = sentence.trim_end_matches('.');
    format!(
        "{body} with binders {} and {}.",
        fence(accumulator),
        fence(element)
    )
}

/// A fold with the source's own operator and identity.
pub fn fold_sentence(name: &str, fold: &crate::synth_body::FoldBy) -> String {
    format!(
        "{} folds {} from {} with {} and {} giving {}.",
        fence(name),
        fence(&fold.collection),
        fence(&fold.identity),
        fence(&fold.binder_a),
        fence(&fold.binder_b),
        fence(&fold.value)
    )
}

pub fn reduce_sentence(name: &str, noun: &str, collection: &str) -> String {
    // The reader's internal op is `max`/`min`; the projector's noun is
    // `largest`/`smallest`. One spelling, so the sentence reads back.
    let noun = match noun {
        "max" => "largest",
        "min" => "smallest",
        other => other,
    };
    format!(
        "{} returns the {noun} of {}.",
        fence(name),
        fence(collection)
    )
}

/// A pinned-element comparison: `keeps the xs when x > 0`. The condition is
/// unfenced, so the projector reads the threshold relation, not a predicate.
pub fn threshold_sentence(
    name: &str,
    collection: &str,
    subject: &str,
    operator: &str,
    object: &str,
) -> String {
    format!(
        "{} keeps the {} when {subject} {operator} {object}.",
        fence(name),
        fence(collection)
    )
}

pub fn filter_sentence(name: &str, collection: &str, param: &str, predicate: &str) -> String {
    filter_sentence_of(name, collection, param, predicate, "")
}

/// The same sentence with the source's copy form: `keeps each copied p in xs`
/// when the chain wrote `.copied()`, or `keeps each cloned p in xs` when it
/// wrote `.cloned()`. No form writes `keeps each p in xs`.
pub fn filter_sentence_of(
    name: &str,
    collection: &str,
    param: &str,
    predicate: &str,
    copy: &str,
) -> String {
    // The binder comes first: `keeps each p in xs when c`. A predicate before
    // the binder names a free variable.
    let copy = if copy.is_empty() {
        String::new()
    } else {
        format!("{copy} ")
    };
    format!(
        "{} keeps each {copy}{} in {} when {}.",
        fence(name),
        fence(param),
        fence(collection),
        fence(predicate)
    )
}

pub fn map_sentence(name: &str, collection: &str, param: &str, value: &str) -> String {
    format!(
        "{} maps each {} in {} to {}.",
        fence(name),
        fence(param),
        fence(collection),
        fence(value)
    )
}

/// A filter and a reduction of the filtered set: `keeps the xs when x > 0 and
/// returns the sum of them`.
/// The first element satisfying a condition, or the stated default:
/// `returns the first value in values when value < 0, or None when there is
/// none`.
pub fn first_sentence(
    name: &str,
    item: &str,
    collection: &str,
    condition: &str,
    default: &str,
) -> String {
    format!(
        "{} returns the first {} in {} when {}, or {} when there is none.",
        fence(name),
        fence(item),
        fence(collection),
        fence(condition),
        default_clause(default)
    )
}

/// An implicit `None` is prose, not a fenced source value.
fn default_clause(default: &str) -> String {
    if default.eq_ignore_ascii_case("nothing") {
        "nothing".to_string()
    } else {
        fence(default)
    }
}

/// The first element by reference: the receiver is not copied, so the
/// sentence states the form in words and keeps the source's binder fenced.
pub fn first_reference_sentence(
    name: &str,
    item: &str,
    collection: &str,
    condition: &str,
    default: &str,
) -> String {
    format!(
        "{} returns the first {} in {} by reference when {}, or {} when there is none.",
        fence(name),
        fence(item),
        fence(collection),
        fence(condition),
        default_clause(default)
    )
}

/// The index of the first element satisfying a condition, or the stated
/// default: `returns the index of the first value in values when value < 0,
/// or -1 when there is none`.
pub fn first_index_sentence(
    name: &str,
    item: &str,
    collection: &str,
    condition: &str,
    default: &str,
) -> String {
    format!(
        "{} returns the index of the first {} in {} when {}, or {} when there is none.",
        fence(name),
        fence(item),
        fence(collection),
        fence(condition),
        fence(default)
    )
}

pub fn filter_reduce_sentence(
    name: &str,
    collection: &str,
    param: &str,
    predicate: &str,
    noun: &str,
) -> String {
    format!(
        "{} keeps each {} in {} when {} and returns the {noun} of them.",
        fence(name),
        fence(param),
        fence(collection),
        fence(predicate)
    )
}

/// A map and a reduction of the mapped set: `maps each x in xs to x * 2 and
/// returns the sum of them`.
pub fn map_reduce_sentence(
    name: &str,
    collection: &str,
    param: &str,
    value: &str,
    noun: &str,
) -> String {
    format!(
        "{} maps each {} in {} to {} and returns the {noun} of them.",
        fence(name),
        fence(param),
        fence(collection),
        fence(value)
    )
}

/// A filter, a map and a reduction of the same set: `keeps each x in xs when
/// c and maps each x to f and returns the sum of them`. The guard is part of
/// the mechanism, not a detached threshold.
pub fn filter_map_reduce_sentence(
    name: &str,
    collection: &str,
    param: &str,
    predicate: &str,
    value: &str,
    noun: &str,
) -> String {
    format!(
        "{} keeps each {} in {} when {} and maps each {} to {} and returns the {noun} of them.",
        fence(name),
        fence(param),
        fence(collection),
        fence(predicate),
        fence(param),
        fence(value)
    )
}

pub fn composition_sentence(
    name: &str,
    collection: &str,
    predicate: &str,
    param: &str,
    value: &str,
) -> String {
    // The binder comes first: `maps each p in xs to v when c`. A predicate
    // before the binder names a free variable.
    format!(
        "{} maps each {} in {} to {} when {}.",
        fence(name),
        fence(param),
        fence(collection),
        fence(value),
        fence(predicate)
    )
}

/// `xs.map(...).join(sep)`: each element mapped, then the results joined.
/// The params are one tuple: `each (`color`, `index`)`. The join is a second
/// clause over the results, never a second verb under `each`.
/// Split at the first `needle` outside a code span. A bind value may quote
/// ` and returns ` inside its span (`split_once(" and returns ")`); that is
/// data, not the clause boundary.
/// A clause separator outside any backtick fence.
pub(crate) fn clause_separator_outside_fences(text: &str) -> bool {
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

/// Split a quoted block into statements at `; ` outside a fence. A clause law,
/// not an adapter's: the projector re-reads a block the same way whatever the
/// language, because the block is a span of sentences, not of syntax.
pub fn split_statements(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = text;
    while let Some((part, tail)) = split_outside_fences(cursor, "; ") {
        out.push(part.trim().to_string());
        cursor = tail;
    }
    out.push(cursor.trim().to_string());
    out.into_iter()
        .filter(|statement| !statement.is_empty())
        .collect()
}

pub fn split_outside_fences<'a>(text: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let mut at = 0usize;
    let mut fence = 0usize;
    while at < text.len() {
        if !text.is_char_boundary(at) {
            at += 1;
            continue;
        }
        if text.as_bytes()[at] == b'`' {
            let mut run = 0usize;
            while at + run < text.len() && text.as_bytes()[at + run] == b'`' {
                run += 1;
            }
            if fence == 0 {
                fence = run;
            } else if run == fence {
                fence = 0;
            }
            at += run;
            continue;
        }
        if fence == 0 && text[at..].starts_with(needle) {
            return Some((&text[..at], &text[at + needle.len()..]));
        }
        at += 1;
    }
    None
}

/// Whether `needle` occurs outside every code span. A `[` inside a fenced
/// value is data, not a block delimiter, and a ` is ` inside one is not a
/// pattern cue.
/// Returns `true` when `!(text[at..].chars().next().is_some()) && !(ch == '`') && !(fence == 0) && !(fence == 0 && ch == needle) && false`.
pub fn contains_outside_fences(text: &str, needle: char) -> bool {
    let mut at = 0usize;
    let mut fence = 0usize;
    while at < text.len() {
        let Some(ch) = text[at..].chars().next() else {
            break;
        };
        if ch == '`' {
            let run = text[at..].bytes().take_while(|byte| *byte == b'`').count();
            if fence == 0 {
                fence = run;
            } else if run == fence {
                fence = 0;
            }
            at += run;
            continue;
        }
        if fence == 0 && ch == needle {
            return true;
        }
        at += ch.len_utf8();
    }
    false
}

/// The last `needle` outside a code span. A returned value may quote
/// ` when ` (`contains(" when ")`); that is data, not a postfix guard.
pub fn rsplit_outside_fences<'a>(text: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let mut at = 0usize;
    let mut fence = 0usize;
    let mut found = None;
    while at < text.len() {
        if !text.is_char_boundary(at) {
            at += 1;
            continue;
        }
        if text.as_bytes()[at] == b'`' {
            let mut run = 0usize;
            while at + run < text.len() && text.as_bytes()[at + run] == b'`' {
                run += 1;
            }
            if fence == 0 {
                fence = run;
            } else if run == fence {
                fence = 0;
            }
            at += run;
            continue;
        }
        if fence == 0 && text[at..].starts_with(needle) {
            found = Some((&text[..at], &text[at + needle.len()..]));
        }
        at += 1;
    }
    found
}

pub fn render_sentence(
    name: &str,
    params: &[String],
    collection: &str,
    value: &str,
    separator: &str,
) -> String {
    let params = params
        .iter()
        .map(|param| fence(param))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} maps each ({params}) in {} to {}, then joins the results with {}.",
        fence(name),
        fence(collection),
        fence(value),
        fence(separator)
    )
}

/// `returns whether any <p> in <xs> satisfies <c>`: a collection quantifier.
/// `all` is the same node with the empty case the other way.
pub fn quantify_sentence(
    name: &str,
    any: bool,
    pattern: &str,
    iter: &str,
    condition: &str,
) -> String {
    let verb = if any { "any" } else { "all" };
    format!(
        "{} returns whether {verb} {} in {} satisfies {}.",
        fence(name),
        fence(pattern),
        fence(iter),
        fence(condition)
    )
}

/// A backwards decimal write: a side effect, no returned value.
pub fn write_backwards_sentence(name: &str, value: &str, out: &str) -> String {
    format!(
        "{} writes the decimal digits of {} backwards into {}.",
        fence(name),
        fence(value),
        fence(out)
    )
}

/// The UTF-8 text of a byte slice, or its error.
pub fn utf8_slice_sentence(name: &str, source: &str) -> String {
    format!(
        "{} returns the string formed by the bytes of {}, or the UTF-8 error.",
        fence(name),
        fence(source)
    )
}

/// The empty value of a type.
pub fn empty_default_sentence(name: &str, ty: &str) -> String {
    format!("{} returns an empty {}.", fence(name), fence(ty))
}

/// The key-value pairs of a parsed JSON object, or an empty array when the
/// JSON is invalid.
pub fn json_pairs_sentence(name: &str, source: &str) -> String {
    format!(
        "{} returns the key-value pairs of the parsed {}, or an empty array when the JSON is invalid.",
        fence(name),
        fence(source)
    )
}

/// A guarded list: values kept when they are not an excluded literal, joined
/// by a separator.
pub fn guarded_join_sentence(name: &str, terms: &[(String, String)], separator: &str) -> String {
    let terms = terms
        .iter()
        .map(|(value, excluded)| {
            format!(
                "{} when it is not {} and present",
                fence(value),
                fence(excluded)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} returns {terms}, joined with {}.",
        fence(name),
        fence(separator)
    )
}

/// `returns the last path segment of `X``: one value; the adapter spells the
/// separator set.
pub fn last_segment_sentence(name: &str, source: &str) -> String {
    format!(
        "{} returns the last path segment of {}.",
        fence(name),
        fence(source)
    )
}

/// A nullish fallback: `\`f\` returns A when present; otherwise B when
/// present; otherwise C`. The subject leads every clause.
pub fn fallback_sentence(name: &str, values: &[String], default: &str) -> String {
    let values = values
        .iter()
        .enumerate()
        .map(|(at, value)| {
            let lead = if at == 0 {
                format!("{} ", fence(name))
            } else {
                String::new()
            };
            format!("{lead}returns {} when present", fence(value))
        })
        .collect::<Vec<_>>()
        .join("; otherwise ");
    format!("{values}; otherwise {}.", fence(default))
}

/// A literal list joined: `returns the a, b and c joined by S`.
pub fn list_join_sentence(name: &str, values: &[String], separator: &str) -> String {
    let list = match values {
        [] => String::new(),
        [only] => fence(only),
        [head, tail @ ..] => {
            let mut out = fence(head);
            for value in &tail[..tail.len().saturating_sub(1)] {
                out.push_str(", ");
                out.push_str(&fence(value));
            }
            if let Some(last) = tail.last() {
                out.push_str(" and ");
                out.push_str(&fence(last));
            }
            out
        }
    };
    format!(
        "{} returns the {} joined by {}.",
        fence(name),
        list,
        fence(separator)
    )
}

pub fn join_sentence(name: &str, collection: &str, separator: &str) -> String {
    format!(
        "{} returns the {} joined by {}.",
        fence(name),
        fence(collection),
        fence(separator)
    )
}

/// A filter and a join: `keeps each x in xs when cond, then joins the
/// results with sep`. The copy form is the adapter's collect, not the
/// mechanism, so it is not stated here.
pub fn filter_join_sentence(
    name: &str,
    collection: &str,
    binder: &str,
    condition: &str,
    separator: &str,
) -> String {
    format!(
        "{} keeps each {} in {} when {}, then joins the results with {}.",
        fence(name),
        fence(binder),
        fence(collection),
        fence(condition),
        fence(separator)
    )
}

/// A filter, a projection, and a join: `keeps each x in xs when cond and
/// maps each x to value, then joins the results with sep`. The filter's binder
/// is the map's binder: one element law, two stages.
pub fn filter_map_join_sentence(
    name: &str,
    collection: &str,
    binder: &str,
    condition: &str,
    value: &str,
    separator: &str,
) -> String {
    format!(
        "{} keeps each {} in {} when {} and maps each {} to {}, then joins the results with {}.",
        fence(name),
        fence(binder),
        fence(collection),
        fence(condition),
        fence(binder),
        fence(value),
        fence(separator)
    )
}

/// One state mutation clause: a collection changes by one element.
pub fn state_clause(relation: &str, collection: &str, value: &str) -> String {
    match relation {
        "insert_front" => format!(
            "inserts {} at the front of {}",
            fence(value),
            fence(collection)
        ),
        "append" => format!("appends {} to {}", fence(value), fence(collection)),
        "drop_last" => format!("drops the last {} element", fence(collection)),
        "drop_first" => format!("drops the first {} element", fence(collection)),
        _ => format!("changes {}", fence(collection)),
    }
}

/// `name` returns `expr`: the value sentence, for an expression no mechanism
/// names. It is the shared form every adapter reads.
pub fn arithmetic_sentence_right(name: &str, expr: &str) -> String {
    format!("{} returns {}.", fence(name), fence(expr))
}

pub fn arithmetic_sentence(name: &str, left: &str, op: &str, right: &str) -> String {
    format!(
        "{} returns {}.",
        fence(name),
        fence(&format!("{left} {op} {right}"))
    )
}

/// One line of a span. Whitespace outside a string collapses; inside a
/// string it is data, and a line continuation needs its newline.
pub fn flatten(text: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut space = false;
    for (at, ch) in text.char_indices() {
        if let Some(open) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == BACKSLASH {
                escaped = true;
            } else if ch == open {
                quote = None;
            }
            continue;
        }
        if ch.is_whitespace() {
            space = true;
            continue;
        }
        // A token that binds to the left (a method call, a closing delimiter,
        // a postfix `?`) continues the line it came from: `slice[..open]` then
        // `.split_whitespace()`, never ` .split_whitespace()`.
        // A dot binds to a value, not to an operator word: `x is ...` is an
        // ellipsis, not a member of `is`, and `x is ...` must keep its space.
        let ellipsis = ch == '.' && text[at..].chars().nth(1).is_some_and(|next| next == '.');
        let after_operator = out
            .rsplit([' ', '\t', '\n'])
            .next()
            .is_some_and(|word| matches!(word, "is" | "not" | "in" | "and" | "or"));
        // `:=` is one operator: its colon does not bind to the left, so the
        // space the source wrote before it stays. A dict colon or a slice
        // colon still binds left.
        let walrus = ch == ':' && text[at..].chars().nth(1).is_some_and(|next| next == '=');
        let binds = matches!(ch, '.' | ',' | ')' | ']' | '?' | ':')
            && !walrus
            && !(ch == '.' && (ellipsis || after_operator));
        if space && !out.is_empty() && !binds {
            out.push(' ');
        }
        space = false;
        if ch == '"' || (ch == APOSTROPHE && crate::code_source::closes_char(text, at)) {
            quote = Some(ch);
        }
        out.push(ch);
    }
    out
}

const BACKSLASH: char = '\\';
const APOSTROPHE: char = '\'';
