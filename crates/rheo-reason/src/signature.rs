//! Essential function signatures across prose and code.
//!
//! A natural documentation sentence states a function's name, arity, and
//! return kind. A source declaration states the same facts in code. The bridge
//! is lexical and refusal-first: a type the table cannot classify refuses
//! rather than guessing.
//!
//! The motivating case is the Rust book's `first_word`: the prose says it
//! returns the first word, the early listing returns a `usize`, and the later
//! listing returns a `&str`. That is a prose/code and edition mismatch with a
//! citation on both sides.
use crate::block::is_ident_byte;

/// The return kind, not the exact type. A prose phrase maps to one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnKind {
    String,
    Number,
    Bool,
    Unit,
    Option,
    Result,
    Tuple,
    Unknown,
}

impl ReturnKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Number => "number",
            Self::Bool => "bool",
            Self::Unit => "unit",
            Self::Option => "option",
            Self::Result => "result",
            Self::Tuple => "tuple",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub name: String,
    pub arity: usize,
    pub ret: ReturnKind,
    /// The kind of the value inside a wrapper (`Option<T>`/`Result<T, E>`), or
    /// the union's non-null member. `Unknown` when the payload is unreadable;
    /// a payload claim that meets it is a refusal, never a match.
    pub payload: ReturnKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureRefusal {
    NoName,
    NoReturn,
    UnknownType(String),
    NoSource(String),
}

impl SignatureRefusal {
    pub fn label(&self) -> String {
        match self {
            Self::NoName => "no name".to_string(),
            Self::NoReturn => "no return phrase".to_string(),
            Self::UnknownType(value) => format!("unknown type `{value}`"),
            Self::NoSource(name) => format!("no source declaration for `{name}`"),
        }
    }
}

/// The comparison result. A mismatch cites the prose sentence and the source
/// line; a refusal names the missing link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Match,
    Mismatch {
        field: &'static str,
        doc: String,
        source: String,
        doc_span: String,
        source_span: String,
    },
    Refusal(String),
}

/// Derive a signature from a natural documentation sentence.
pub fn from_doc(sentence: &str) -> Result<Signature, SignatureRefusal> {
    let name = doc_name(sentence).ok_or(SignatureRefusal::NoName)?;
    let lower = sentence.to_lowercase();
    let (arity, ret_phrase) = if let Some(index) = lower.find(" returns ") {
        let head = &lower[..index];
        let ret = &sentence[index + " returns ".len()..];
        (arity_of(head).unwrap_or(0), ret)
    } else if let Some((index, marker)) = [" takes ", " accepts "]
        .iter()
        .find_map(|marker| lower.find(marker).map(|index| (index, *marker)))
    {
        let rest = &sentence[index + marker.len()..];
        let split = rest
            .to_lowercase()
            .find(" and returns ")
            .or_else(|| rest.to_lowercase().find(" and "));
        match split {
            Some(at) => (
                arity_of(&rest[..at]).unwrap_or(1),
                rest.get(at..).unwrap_or(rest),
            ),
            None => (arity_of(rest).unwrap_or(1), ""),
        }
    } else {
        (0, "")
    };
    if ret_phrase.trim().is_empty() {
        return Err(SignatureRefusal::NoReturn);
    }
    let ret = kind_of(ret_phrase);
    if ret == ReturnKind::Unknown {
        return Err(SignatureRefusal::UnknownType(
            ret_phrase.trim().trim_end_matches('.').to_string(),
        ));
    }
    Ok(Signature {
        name,
        arity,
        ret,
        // The prose states the value, not a declaration's wrapper payload.
        payload: ReturnKind::Unknown,
    })
}

/// The declared contract of one function header: how many arguments a caller
/// supplies and the kind of value the function returns. The header is the
/// declaration without its body; `arrow` is the language's return form (`->`
/// in Rust, `:` in TypeScript), and `absent_unit` is true where a missing
/// annotation means `()` (Rust) and false where the type is inferred
/// (TypeScript).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    pub arity: usize,
    pub ret: ReturnKind,
    /// The value inside a wrapper (`Option<T>`, `Result<T, E>`, `T | null`).
    pub payload: ReturnKind,
    /// The return type as the source writes it; empty when it has none.
    pub ret_text: String,
}

/// Parse one declaration header. One parser serves the review's signature and
/// the audit's contract line, so the two cannot state different arities.
pub fn declared(
    name: &str,
    header: &str,
    arrow: bool,
    absent_unit: bool,
) -> Result<Declared, SignatureRefusal> {
    // The parameter list is the first `(` at angle-bracket depth zero: a
    // generic bound (`fn f<T: FnMut(i64)>`) may contain one first.
    let mut depth = 0i32;
    let mut open = None;
    let bytes = header.as_bytes();
    for (at, ch) in header.char_indices() {
        // `-> bool` inside a generic bound is not a closing `>`; only a `>`
        // that does not follow `-` closes the angle brackets.
        let arrow = at > 0 && bytes[at - 1] == b'-';
        match ch {
            '<' => depth += 1,
            '>' if !arrow => depth -= 1,
            '(' if depth == 0 => {
                open = Some(at);
                break;
            }
            _ => {}
        }
    }
    let open = open.ok_or_else(|| SignatureRefusal::NoSource(name.to_string()))?;
    let mut depth = 0i32;
    let mut close = None;
    for (offset, ch) in header[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close.ok_or_else(|| SignatureRefusal::NoSource(name.to_string()))?;
    let params = split_params(&header[open + 1..close]);
    let arity = params.iter().filter(|param| !is_receiver(param)).count();
    let after = &header[close + 1..];
    let ret_text = if arrow {
        after
            .find("->")
            .map(|at| {
                let rest = &after[at + 2..];
                rest.split(" where ").next().unwrap_or(rest).trim()
            })
            .unwrap_or("")
    } else {
        after
            .trim_start()
            .strip_prefix(':')
            .map(str::trim)
            .unwrap_or("")
    };
    // A body-less declaration ends at its `;` (`pub fn f() -> bool;`), and the
    // text after it is the next item, not the type. A `;` inside a type's own
    // braces (`{ a: number; }`) does not end it.
    // A `where` clause bounds the parameters; it is not the return type. It
    // may be on the same line or its own (`-> T\nwhere\n  T: Bound`).
    let ret_text = before_where(ret_text);
    let ret_text = &ret_text[..type_end(ret_text)];
    let ret = if ret_text.is_empty() {
        if absent_unit {
            ReturnKind::Unit
        } else {
            ReturnKind::Unknown
        }
    } else {
        kind_of_type(ret_text)
    };
    Ok(Declared {
        arity,
        ret,
        payload: payload_of_type(ret_text),
        ret_text: ret_text.to_string(),
    })
}

/// The value inside a wrapper: `Option<T>`/`Result<T, E>` take their first
/// argument, and a union with `null`/`undefined` takes its other member. A
/// non-wrapper type has no payload (the value is the type itself).
fn payload_of_type(type_text: &str) -> ReturnKind {
    let lower = type_text.trim().to_lowercase();
    if let Some(args) = generic_args(&lower) {
        if lower.starts_with("option") || lower.starts_with("result") {
            return args
                .first()
                .map(|arg| kind_of_type(arg))
                .unwrap_or(ReturnKind::Unknown);
        }
        return ReturnKind::Unknown;
    }
    let parts: Vec<&str> = lower
        .split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() > 1 {
        let mut payload = None;
        for part in parts {
            if matches!(part, "null" | "undefined") {
                continue;
            }
            let kind = kind_of_type(part);
            if payload.is_some_and(|seen| seen != kind) {
                return ReturnKind::Unknown;
            }
            payload = Some(kind);
        }
        return payload.unwrap_or(ReturnKind::Unknown);
    }
    ReturnKind::Unknown
}

/// The top-level arguments of a generic type, `Option<T>` -> `[T]`.
fn generic_args(text: &str) -> Option<Vec<&str>> {
    let open = text.find('<')?;
    let close = text.rfind('>')?;
    if close <= open {
        return None;
    }
    let inner = &text[open + 1..close];
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (at, ch) in inner.char_indices() {
        match ch {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(inner[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(inner[start..].trim());
    Some(out)
}

/// The text before a top-level `where` token, or the whole text.
pub(crate) fn before_where(text: &str) -> &str {
    for (at, _) in text.match_indices("where") {
        let before = text[..at].chars().last();
        let after = text[at + "where".len()..].chars().next();
        let starts = at == 0 || before.is_some_and(char::is_whitespace);
        let ends = after.is_none_or(|ch| ch.is_whitespace() || ch == '<');
        if starts && ends {
            return text[..at].trim_end();
        }
    }
    text
}

/// The byte offset where a return type ends: a top-level `;`, or the end. A
/// `>` with no matching `<` (an inner `->`) does not open a level.
fn type_end(text: &str) -> usize {
    let mut depth = 0i32;
    for (at, ch) in text.char_indices() {
        match ch {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth = (depth - 1).max(0),
            ';' if depth == 0 => return at,
            _ => {}
        }
    }
    text.len()
}

/// The signature a declaration header states. `arrow` is the language's return
/// form: a `->` declaration has a unit return when the annotation is absent,
/// while a `:` declaration infers it, which the kind table cannot read, so an
/// absent annotation refuses.
pub fn from_declared(name: &str, header: &str, arrow: bool) -> Result<Signature, SignatureRefusal> {
    from_header(name, header, arrow, arrow)
}

/// The same signature when the language separates `->` syntax from whether an
/// absent annotation means unit (Python has `->` but infers an absent return).
pub fn from_header(
    name: &str,
    header: &str,
    arrow: bool,
    absent_unit: bool,
) -> Result<Signature, SignatureRefusal> {
    let found = declared(name, header, arrow, absent_unit)?;
    Ok(Signature {
        name: name.to_string(),
        arity: found.arity,
        ret: found.ret,
        payload: found.payload,
    })
}

/// Derive a signature from a Rust source declaration. The line is 1-based.
pub fn from_source(source: &str, name: &str) -> Result<(Signature, usize), SignatureRefusal> {
    let needle = format!("fn {name}");
    let at = source
        .find(&needle)
        .ok_or_else(|| SignatureRefusal::NoSource(name.to_string()))?;
    let line = source[..at].matches('\n').count() + 1;
    let end = source[at..]
        .find('{')
        .map(|offset| at + offset)
        .unwrap_or(source.len());
    let signature = from_declared(name, &source[at..end], true)?;
    Ok((signature, line))
}

/// What a real doc comment states: a name from the adjacent declaration, and
/// only the fields the prose actually claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialSignature {
    pub name: String,
    pub arity: Option<usize>,
    pub ret: Option<ReturnKind>,
}

/// Derive the stated fields from a real documentation block. The name comes
/// from the adjacent declaration; the prose supplies what it knows.
pub fn from_doc_named(name: &str, text: &str) -> Result<PartialSignature, SignatureRefusal> {
    // Only a capitalized `Returns`/`Return` starts a signature sentence; a
    // lowercase "returns" inside a behaviour clause or an example is not the
    // function's return type. The clause ends at the first sentence break.
    let ret = ["Returns ", "Return "]
        .iter()
        .find_map(|marker| text.find(marker))
        .and_then(|index| {
            let clause = &text[index..];
            let clause = clause.split(". ").next().unwrap_or(clause);
            let kind = kind_of(clause);
            (kind != ReturnKind::Unknown).then_some(kind)
        });
    // Doc summaries rarely state an arity; the automatic corpus compares the
    // return kind only. The hand gold exercises arity explicitly.
    let arity = None;
    if ret.is_none() && arity.is_none() {
        return Err(SignatureRefusal::NoReturn);
    }
    Ok(PartialSignature {
        name: name.to_string(),
        arity,
        ret,
    })
}

/// Compare only the fields the prose states.
pub fn compare_partial(doc: &PartialSignature, source: &str, doc_span: &str) -> Verdict {
    match from_source(source, &doc.name) {
        Ok((signature, line)) => compare_known(doc, &signature, line, doc_span),
        Err(reason) => Verdict::Refusal(reason.label()),
    }
}

/// Compare the fields the prose states against a signature already read. One
/// comparison serves every language: the adapter only supplies the signature
/// and its line.
pub fn compare_known(
    doc: &PartialSignature,
    source: &Signature,
    line: usize,
    doc_span: &str,
) -> Verdict {
    if let Some(arity) = doc.arity
        && arity != source.arity
    {
        return Verdict::Mismatch {
            field: "arity",
            doc: format!("{arity}"),
            source: format!("{}", source.arity),
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}"),
        };
    }
    if let Some(ret) = doc.ret {
        if source.ret == ReturnKind::Unknown {
            return Verdict::Refusal("the source type is not in the kind table".to_string());
        }
        if !kinds_agree(ret, source.ret) {
            return Verdict::Mismatch {
                field: "return",
                doc: ret.label().to_string(),
                source: source.ret.label().to_string(),
                doc_span: doc_span.to_string(),
                source_span: format!("line {line}"),
            };
        }
        // A scalar claim against a wrapper states the payload. The wrapper's
        // payload kind must confirm it: `Option<String>` agrees with "a
        // string", `Option<Task>` refuses it, and `Option<i32>` contradicts it.
        let wrapped = matches!(source.ret, ReturnKind::Option | ReturnKind::Result);
        let scalar = !matches!(
            ret,
            ReturnKind::Option | ReturnKind::Result | ReturnKind::Unknown
        );
        if wrapped && scalar {
            if source.payload == ReturnKind::Unknown {
                return Verdict::Refusal("the payload type is not in the kind table".to_string());
            }
            if !kinds_agree(ret, source.payload) {
                return Verdict::Mismatch {
                    field: "return",
                    doc: ret.label().to_string(),
                    source: source.payload.label().to_string(),
                    doc_span: doc_span.to_string(),
                    source_span: format!("line {line}"),
                };
            }
        }
    }
    Verdict::Match
}

/// Compare a documentation sentence with a source declaration.
pub fn compare(doc: &str, source: &str, name: &str, doc_span: &str) -> Verdict {
    let doc_signature = match from_doc(doc) {
        Ok(signature) => signature,
        Err(reason) => return Verdict::Refusal(reason.label()),
    };
    let (source_signature, line) = match from_source(source, name) {
        Ok(found) => found,
        Err(reason) => return Verdict::Refusal(reason.label()),
    };
    if doc_signature.ret == ReturnKind::Unknown || source_signature.ret == ReturnKind::Unknown {
        return Verdict::Refusal("a type is not in the kind table".to_string());
    }
    if doc_signature.arity != source_signature.arity {
        return Verdict::Mismatch {
            field: "arity",
            doc: format!("{}", doc_signature.arity),
            source: format!("{}", source_signature.arity),
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}"),
        };
    }
    if doc_signature.ret != source_signature.ret {
        return Verdict::Mismatch {
            field: "return",
            doc: doc_signature.ret.label().to_string(),
            source: source_signature.ret.label().to_string(),
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}"),
        };
    }
    Verdict::Match
}

fn doc_name(sentence: &str) -> Option<String> {
    if let Some(start) = sentence.find('`')
        && let Some(end) = sentence[start + 1..].find('`')
    {
        return Some(sentence[start + 1..start + 1 + end].trim().to_string());
    }
    let lower = sentence.to_lowercase();
    let index = lower.find("function ")?;
    let rest = &sentence[index + "function ".len()..];
    let name = rest
        .split_whitespace()
        .next()?
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '_');
    if name.is_empty()
        || ["that", "which", "returns", "takes", "is", "a", "an", "the"].contains(&name)
    {
        return None;
    }
    Some(name.to_string())
}

fn arity_of(phrase: &str) -> Option<usize> {
    let lower = phrase.to_lowercase();
    if lower.contains("no parameter") || lower.contains("no argument") {
        return Some(0);
    }
    if lower.contains("self") && !lower.contains(" and ") {
        return Some(0);
    }
    for (word, count) in [
        ("two", 2),
        ("three", 3),
        ("four", 4),
        ("five", 5),
        ("one", 1),
    ] {
        if lower.split_whitespace().any(|token| token == word) {
            return Some(count);
        }
    }
    if let Some(digits) = lower
        .split_whitespace()
        .find_map(|token| token.parse::<usize>().ok())
    {
        return Some(digits);
    }
    if lower.contains("a ") || lower.contains("an ") || lower.contains("string") {
        return Some(1);
    }
    None
}

fn kind_of(phrase: &str) -> ReturnKind {
    let lower = phrase.to_lowercase();
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .filter(|word| !word.is_empty())
        .collect();
    let has = |cue: &str| words.contains(&cue);
    // A boolean/option/result marker is the kind even when the explanation
    // also mentions numbers or strings ("true if … a number").
    if has("true") || has("false") || has("bool") || has("boolean") || has("whether") {
        return ReturnKind::Bool;
    }
    // An explicit `Result`/`Ok` in the clause is the kind even when a
    // callback clause mentions `Some`.
    if lower.contains("`result`") || lower.contains("result<") || lower.contains("a result of") {
        return ReturnKind::Result;
    }
    if has("none") || has("option") || has("some") {
        return ReturnKind::Option;
    }
    if lower.contains("a result")
        || lower.contains("`result`")
        || lower.contains("result<")
        || lower.contains("`ok`")
        || lower.contains("ok(")
        || lower.contains("an error")
        || lower.contains("`err`")
    {
        return ReturnKind::Result;
    }
    if has("nothing") || has("unit") || lower.contains("no value") {
        return ReturnKind::Unit;
    }
    if has("tuple") || has("pair") || has("triple") || has("quadruple") {
        return ReturnKind::Tuple;
    }
    if paren_tuple(&lower) {
        return ReturnKind::Tuple;
    }
    if has("number")
        || has("integer")
        || has("index")
        || has("position")
        || has("length")
        || has("count")
        || has("size")
        || has("zero")
        || has("digit")
    {
        return ReturnKind::Number;
    }
    if has("string") || has("str") || has("word") || has("text") {
        return ReturnKind::String;
    }
    ReturnKind::Unknown
}

/// The kind a body constructs: a literal, `Some`, `Ok`, `Err`, a tuple, or
/// `()`. A field, a call, or a control-flow expression refuses (`Unknown`).
/// Every `return` must agree with the tail; one disagreement refuses.
pub fn kind_from_body(body: &str) -> ReturnKind {
    if ["panic!(", "unreachable!(", "todo!(", "unimplemented!("]
        .iter()
        .any(|marker| body.contains(marker))
    {
        return ReturnKind::Unknown;
    }
    let text = body.trim();
    if text.is_empty() {
        return ReturnKind::Unit;
    }
    let mut kinds: Vec<ReturnKind> = Vec::new();
    for expression in return_expressions(text) {
        let kind = kind_of_expression(expression);
        if kind == ReturnKind::Unknown {
            return ReturnKind::Unknown;
        }
        kinds.push(kind);
    }
    if text.ends_with(';') {
        // A trailing `return X;` is the value; any other trailing `;` is `()`.
        if !last_statement_is_return(text) {
            kinds.push(ReturnKind::Unit);
        }
    } else if let Some(tail) = tail_expression(text) {
        let kind = kind_of_expression(tail);
        if kind == ReturnKind::Unknown {
            return ReturnKind::Unknown;
        }
        kinds.push(kind);
    } else {
        return ReturnKind::Unknown;
    }
    let Some(first) = kinds.first().copied() else {
        return ReturnKind::Unit;
    };
    if kinds.iter().all(|kind| *kind == first) {
        first
    } else {
        ReturnKind::Unknown
    }
}

/// The payload a body constructs, unwrapped: `Some(1)` -> number, `Ok(())` ->
/// unit, `(a, b)` -> tuple. The declaration says the wrapper; the prose names
/// the payload, so a body check must compare the value, not only `option`.
pub fn payload_from_body(body: &str) -> ReturnKind {
    let Some(value) = single_body_value(body) else {
        return kind_from_body(body);
    };
    for prefix in ["Some(", "Ok(", "Err("] {
        if let Some(rest) = value.strip_prefix(prefix)
            && let Some(inner) = rest.strip_suffix(')')
        {
            return kind_of_expression(inner.trim());
        }
    }
    kind_from_body(body)
}

/// The body when it is one value expression (a tail or a single `return`).
fn single_body_value(body: &str) -> Option<&str> {
    let text = body.trim();
    let text = text.strip_prefix("return ").unwrap_or(text).trim();
    let text = text.trim_end_matches(';').trim();
    (!text.is_empty() && !text.contains(';') && !text.contains('\n')).then_some(text)
}

/// A prose summary names the success payload; `Option`/`Result` realizes it.
/// Returns `true` when `(doc == code) || wrapped && payload`.
pub fn kinds_agree(doc: ReturnKind, code: ReturnKind) -> bool {
    if doc == code {
        return true;
    }
    let wrapped = matches!(code, ReturnKind::Option | ReturnKind::Result);
    let payload = !matches!(
        doc,
        ReturnKind::Option | ReturnKind::Result | ReturnKind::Unknown
    );
    wrapped && payload
}

fn last_statement_is_return(text: &str) -> bool {
    let without = text.trim_end().strip_suffix(';').unwrap_or(text);
    tail_expression(without).is_some_and(|tail| tail.trim_start().starts_with("return"))
}

/// The text after the last `;` at the body's own depth.
fn tail_expression(text: &str) -> Option<&str> {
    let mut depth = 0i32;
    let mut last = None;
    for (index, ch) in text.char_indices() {
        match ch {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            ';' if depth == 0 => last = Some(index + 1),
            _ => {}
        }
    }
    match last {
        Some(at) => {
            let tail = text[at..].trim();
            (!tail.is_empty()).then_some(tail)
        }
        None => Some(text),
    }
}

/// Every `return` value, up to the `;` at the depth where it starts.
fn return_expressions(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    let mut depth = 0i32;
    while index < bytes.len() {
        let ch = bytes[index] as char;
        match ch {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => depth -= 1,
            _ => {}
        }
        if bytes[index..].starts_with(b"return")
            && (index == 0 || !is_ident_byte(bytes[index - 1]))
            && bytes
                .get(index + 6)
                .is_none_or(|next| !is_ident_byte(*next))
        {
            let start = index + "return".len();
            let here = depth;
            let mut cursor = start;
            let mut nested = 0i32;
            while cursor < bytes.len() {
                let byte = bytes[cursor] as char;
                match byte {
                    '{' | '(' | '[' => nested += 1,
                    '}' | ')' | ']' => {
                        if nested == 0 && here > 0 {
                            break;
                        }
                        nested -= 1;
                    }
                    ';' if nested == 0 && here == depth => break,
                    _ => {}
                }
                cursor += 1;
            }
            let expression = text[start..cursor].trim();
            out.push(if expression.is_empty() {
                "()"
            } else {
                expression
            });
            index = cursor;
            continue;
        }
        index += 1;
    }
    out
}

fn kind_of_expression(expression: &str) -> ReturnKind {
    let text = expression
        .trim()
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim();
    if text == "()" {
        return ReturnKind::Unit;
    }
    if text == "true" || text == "false" {
        return ReturnKind::Bool;
    }
    if text
        .strip_prefix("Some")
        .is_some_and(|rest| rest.trim_start().starts_with('('))
    {
        return ReturnKind::Option;
    }
    if text.starts_with("Ok(") || text.starts_with("Err(") {
        return ReturnKind::Result;
    }
    if text.starts_with('"') && text.ends_with('"') && text.len() > 1 {
        return ReturnKind::String;
    }
    if text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
    {
        return ReturnKind::Number;
    }
    if text.starts_with('(') && text.ends_with(')') && top_level_comma(&text[1..text.len() - 1]) {
        return ReturnKind::Tuple;
    }
    ReturnKind::Unknown
}

fn top_level_comma(text: &str) -> bool {
    let mut depth = 0i32;
    for ch in text.chars() {
        match ch {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// A matched parenthesis group with a top-level comma: a tuple phrase, not a
/// call and not two separate groups.
fn paren_tuple(text: &str) -> bool {
    let Some(open) = text.find('(') else {
        return false;
    };
    if text[..open]
        .chars()
        .last()
        .is_some_and(|ch| ch.is_alphanumeric() || ch == '_')
    {
        return false;
    }
    let mut depth = 0i32;
    for (index, ch) in text[open..].char_indices() {
        match ch {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => {
                depth -= 1;
                if depth == 0 {
                    return text[open + 1..open + index].contains(',');
                }
            }
            _ => {}
        }
    }
    false
}

/// The shared kind table: a declared type or a value phrase names one of the
/// kinds the fragment can state. A type outside the table is `Unknown`, which
/// every caller must treat as a named refusal, never a guess.
pub fn kind_of_type(type_text: &str) -> ReturnKind {
    let lower = type_text.trim().to_lowercase();
    if lower.is_empty() || lower == "()" || matches!(lower.as_str(), "void" | "never" | "undefined")
    {
        return ReturnKind::Unit;
    }
    // A union with `null`/`undefined` is a maybe value (`Task | null`).
    if lower
        .split('|')
        .any(|part| matches!(part.trim(), "null" | "undefined"))
    {
        return ReturnKind::Option;
    }
    // An object/struct literal is a record, not a scalar: a TS return type
    // `{ counts: number }` is outside the kind table even when a field is a
    // string.
    if lower.starts_with('{') {
        return ReturnKind::Unknown;
    }
    if lower.starts_with("vec")
        || lower.starts_with("&[")
        || lower.starts_with('[')
        || lower.contains("vec<")
    {
        return ReturnKind::Unknown;
    }
    if lower.contains("option") {
        return ReturnKind::Option;
    }
    if lower.contains("result") {
        return ReturnKind::Result;
    }
    if lower.starts_with('(') && lower.contains(',') {
        return ReturnKind::Tuple;
    }
    // Any other parameterised type is a container or a struct
    // (`HashMap<String, u32>` is not a string), so the scalar table does not
    // claim it.
    if lower.contains('<') {
        return ReturnKind::Unknown;
    }
    if lower.contains("str") || lower.contains("string") {
        ReturnKind::String
    } else if [
        "usize", "u32", "u64", "i32", "i64", "i128", "u128", "f32", "f64", "isize", "number",
        "int", "float",
    ]
    .iter()
    .any(|ty| lower.contains(ty))
    {
        ReturnKind::Number
    } else if lower.contains("bool") {
        ReturnKind::Bool
    } else {
        ReturnKind::Unknown
    }
}

fn split_params(params: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut current = String::new();
    for ch in params.chars() {
        match ch {
            '(' | '<' | '[' => {
                depth += 1;
                current.push(ch);
            }
            ')' | '>' | ']' => {
                depth -= 1;
                current.push(ch);
            }
            ',' if depth == 0 => {
                out.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn is_receiver(param: &str) -> bool {
    let param = param.trim();
    param == "self" || param == "&self" || param == "&mut self"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_where_clause_is_not_the_return_type() {
        let header = "pub fn largest<'a, T>(items: &'a [T]) -> Option<&'a T> where T: PartialOrd";
        let found = declared("largest", header, true, true).expect("declared");
        assert_eq!(found.ret_text, "Option<&'a T>");
        assert_eq!(found.arity, 1);
    }

    #[test]
    fn a_multiline_where_clause_is_not_the_return_type() {
        let header =
            "pub fn summarise<T>(rows: &[T]) -> String\nwhere\n    T: Restock + fmt::Debug,";
        let found = declared("summarise", header, true, true).expect("declared");
        assert_eq!(found.ret_text, "String");
    }

    #[test]
    fn a_container_is_not_a_scalar_kind() {
        // A map/set contains `str` in its key type; it is still not a string.
        assert_eq!(kind_of_type("HashMap<String, u32>"), ReturnKind::Unknown);
        assert_eq!(kind_of_type("{ counts: number }"), ReturnKind::Unknown);
        assert_eq!(kind_of_type("Task | null"), ReturnKind::Option);
        assert_eq!(kind_of_type("void"), ReturnKind::Unit);
        assert_eq!(kind_of_type("number"), ReturnKind::Number);
        assert_eq!(kind_of_type("&str"), ReturnKind::String);
        assert_eq!(kind_of_type("Result<i64, E>"), ReturnKind::Result);
    }

    #[test]
    fn a_declared_header_states_arity_and_return() {
        let found = declared(
            "with",
            "fn with(pairs: &[(&str, u32)]) -> Result<MemoryStock, OrderError>",
            true,
            true,
        )
        .expect("header");
        assert_eq!(found.arity, 1, "the slice is one argument");
        assert_eq!(found.ret, ReturnKind::Result);
        // A receiver is not an argument.
        let found =
            declared("stock", "fn stock(&self, sku: &Sku) -> u32", true, true).expect("header");
        assert_eq!(found.arity, 1);
        assert_eq!(found.ret, ReturnKind::Number);
        // A generic bound may carry the first `(`.
        let found = declared("f", "fn f<T: FnMut(i64)>(x: T) -> bool", true, true).expect("header");
        assert_eq!(found.arity, 1);
        assert_eq!(found.ret, ReturnKind::Bool);
        // TypeScript spells the return with a colon; absent is inferred, not unit.
        let found = declared(
            "replay",
            "export function replay(store: Store, inputs: number[]): number",
            false,
            false,
        )
        .expect("header");
        assert_eq!(found.arity, 2);
        assert_eq!(found.ret, ReturnKind::Number);
        let found = declared("f", "export function f(x: number)", false, false).expect("header");
        assert_eq!(found.ret, ReturnKind::Unknown);
    }

    #[test]
    fn a_payload_claim_meets_the_payload_kind() {
        let doc: PartialSignature = PartialSignature {
            name: "f".to_string(),
            arity: None,
            ret: Some(ReturnKind::String),
        };
        // `Option<String>` agrees with "a string"; `Option<i32>` contradicts it.
        let wrapped = declared("f", "fn f() -> Option<String>", true, true).expect("header");
        let signature = Signature {
            name: "f".to_string(),
            arity: wrapped.arity,
            ret: wrapped.ret,
            payload: wrapped.payload,
        };
        assert_eq!(compare_known(&doc, &signature, 1, "d:1"), Verdict::Match);
        let wrapped = declared("f", "fn f() -> Option<i32>", true, true).expect("header");
        let signature = Signature {
            name: "f".to_string(),
            arity: wrapped.arity,
            ret: wrapped.ret,
            payload: wrapped.payload,
        };
        assert!(matches!(
            compare_known(&doc, &signature, 1, "d:1"),
            Verdict::Mismatch { field, .. } if field == "return"
        ));
        // A named payload is unreadable: a refusal, not a match.
        let wrapped =
            declared("f", "export function f(): Task | null", false, false).expect("header");
        let signature = Signature {
            name: "f".to_string(),
            arity: wrapped.arity,
            ret: wrapped.ret,
            payload: wrapped.payload,
        };
        assert_eq!(
            compare_known(&doc, &signature, 1, "d:1"),
            Verdict::Refusal("the payload type is not in the kind table".to_string())
        );
    }

    #[test]
    fn a_body_constructs_one_kind_or_refuses() {
        assert_eq!(kind_from_body("true"), ReturnKind::Bool);
        assert_eq!(kind_from_body("Some(self.x)"), ReturnKind::Option);
        assert_eq!(kind_from_body("Ok(3)"), ReturnKind::Result);
        assert_eq!(kind_from_body("return true;"), ReturnKind::Bool);
        assert_eq!(kind_from_body("\"done\""), ReturnKind::String);
        assert_eq!(kind_from_body("(a, b)"), ReturnKind::Tuple);
        // A trailing `;` is unit, and a field or a call is not a literal.
        assert_eq!(kind_from_body("self.len;"), ReturnKind::Unit);
        assert_eq!(kind_from_body("self.len()"), ReturnKind::Unknown);
        assert_eq!(kind_from_body("if c { 1 } else { 2 }"), ReturnKind::Unknown);
        assert_eq!(
            kind_from_body("return true;\nreturn 3;"),
            ReturnKind::Unknown
        );
    }

    #[test]
    fn a_payload_is_the_value_the_wrapper_carries() {
        assert_eq!(payload_from_body("Some(1)"), ReturnKind::Number);
        assert_eq!(payload_from_body("Ok(3)"), ReturnKind::Number);
        assert_eq!(payload_from_body("Err(true)"), ReturnKind::Bool);
        assert_eq!(
            payload_from_body("return Some(\"done\");"),
            ReturnKind::String
        );
        assert_eq!(payload_from_body("(a, b)"), ReturnKind::Tuple);
        // A body that is not one value expression has no payload to compare.
        assert_eq!(payload_from_body("self.len()"), ReturnKind::Unknown);
    }

    #[test]
    fn a_generic_bound_does_not_supply_the_return_type() {
        let source = "fn f<P: FnMut(u8) -> bool>(p: P) -> usize { 0 }\n";
        let (signature, _) = from_source(source, "f").expect("source");
        assert_eq!(signature.ret, ReturnKind::Number);
        assert_eq!(signature.arity, 1);
    }

    #[test]
    fn an_explicit_result_beats_a_some_cue() {
        let kind = kind_of(
            "Returns a `Result` of `Ok(previous)` if the callback returned `Some(_)`, else `Err`",
        );
        assert_eq!(kind, ReturnKind::Result);
    }

    #[test]
    fn a_call_in_a_code_span_is_not_a_tuple() {
        assert_eq!(
            kind_of("the value for `confstr(key, ...)`"),
            ReturnKind::Unknown
        );
        assert_eq!(kind_of("a pair (left, right)"), ReturnKind::Tuple);
        assert_eq!(
            kind_of("Returns a triple partitioning the slice"),
            ReturnKind::Tuple
        );
        assert_eq!(
            kind_of("Returns `e^(self)`, (the exponential function)."),
            ReturnKind::Unknown
        );
    }

    #[test]
    fn a_prose_signature_is_derived() {
        let signature = from_doc("The `add` function takes two numbers and returns a number.")
            .expect("signature");
        assert_eq!(signature.name, "add");
        assert_eq!(signature.arity, 2);
        assert_eq!(signature.ret, ReturnKind::Number);
    }

    #[test]
    fn a_source_signature_is_derived_and_cited() {
        let (signature, line) = from_source(
            "\nfn first_word(s: &String) -> usize {\n    0\n}\n",
            "first_word",
        )
        .expect("source");
        assert_eq!(signature.arity, 1);
        assert_eq!(signature.ret, ReturnKind::Number);
        assert_eq!(line, 2);
    }

    #[test]
    fn a_prose_code_mismatch_cites_both_sides() {
        let verdict = compare(
            "The `first_word` function takes a string and returns the first word.",
            "fn first_word(s: &String) -> usize {\n    0\n}\n",
            "first_word",
            "rust-book:4264",
        );
        match verdict {
            Verdict::Mismatch {
                field,
                doc_span,
                source_span,
                ..
            } => {
                assert_eq!(field, "return");
                assert_eq!(doc_span, "rust-book:4264");
                assert_eq!(source_span, "line 1");
            }
            other => panic!("expected mismatch, got {other:?}"),
        }
    }

    #[test]
    fn an_unclassifiable_return_refuses() {
        let verdict = compare(
            "The `parse` function takes a string and returns a widget.",
            "fn parse(s: &str) -> Widget {\n    todo!()\n}\n",
            "parse",
            "doc:1",
        );
        assert!(matches!(verdict, Verdict::Refusal(_)), "{verdict:?}");
    }
}
