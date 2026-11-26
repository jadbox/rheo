//! Parser and AST for the `.rhl` fragment.
//!
//! v0.1 is function-free Datalog with:
//! - typed constants and `?variables`;
//! - positive rule bodies (stratified negation is R0.1);
//! - strong negation in facts (`!p(...)`) for contradiction tests;
//! - a mandatory `@src("...")` span on every fact and rule.
//!
//! The parser is line-oriented on purpose. The fragment is small, and a hand
//! parser keeps the core dependency-free and the diagnostics readable.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Term {
    Const(String),
    Var(String),
}

impl Term {
    pub fn is_var(&self) -> bool {
        matches!(self, Self::Var(_))
    }

    pub fn as_var(&self) -> Option<&str> {
        match self {
            Self::Var(name) => Some(name),
            Self::Const(_) => None,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Const(name) | Self::Var(name) => name,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Atom {
    pub pred: String,
    pub args: Vec<Term>,
    pub negated: bool,
}

impl Atom {
    pub fn arity(&self) -> usize {
        self.args.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Span {
    pub source: Arc<str>,
    /// Position in the discourse order. Assigned by the parser on first
    /// appearance; the source string is the stable label.
    pub order: usize,
}

impl Span {
    pub fn new(source: impl Into<Arc<str>>) -> Self {
        Self {
            source: source.into(),
            order: 0,
        }
    }

    pub fn at(source: impl Into<Arc<str>>, order: usize) -> Self {
        Self {
            source: source.into(),
            order,
        }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "@src(\"{}\")", self.source)
    }
}

/// Interns span labels in first-appearance order. The order is the discourse
/// clock; no wall time and no per-fact timer.
#[derive(Default)]
struct SpanTable {
    sources: Vec<Arc<str>>,
    index: BTreeMap<String, usize>,
}

impl SpanTable {
    fn intern(&mut self, source: String) -> Span {
        if let Some(&order) = self.index.get(&source) {
            return Span {
                source: Arc::clone(&self.sources[order]),
                order,
            };
        }
        let order = self.sources.len();
        let source: Arc<str> = source.into();
        self.sources.push(Arc::clone(&source));
        self.index.insert(source.to_string(), order);
        Span { source, order }
    }
}

/// Half-open validity interval `[start, end)` over the discourse span order.
/// `end = None` means "from `start` onward".
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interval {
    pub start: Span,
    pub end: Option<Span>,
}

impl Interval {
    pub fn open(start: Span) -> Self {
        Self { start, end: None }
    }

    pub fn new(start: Span, end: Span) -> Self {
        Self {
            start,
            end: Some(end),
        }
    }

    pub fn start_order(&self) -> usize {
        self.start.order
    }

    pub fn end_order(&self) -> usize {
        self.end.as_ref().map_or(usize::MAX, |span| span.order)
    }

    pub fn contains(&self, as_of: usize) -> bool {
        match &self.end {
            Some(end) => self.start.order <= as_of && as_of < end.order,
            None => self.start.order <= as_of,
        }
    }

    pub fn contains_interval(&self, other: &Self) -> bool {
        self.start_order() <= other.start_order() && other.end_order() <= self.end_order()
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let start = if self.start.order >= other.start.order {
            self.start.clone()
        } else {
            other.start.clone()
        };
        let end_order = self.end_order().min(other.end_order());
        if start.order >= end_order {
            return None;
        }
        let end = match (&self.end, &other.end) {
            (Some(left), Some(right)) => Some(if left.order <= right.order {
                left.clone()
            } else {
                right.clone()
            }),
            (Some(left), None) => Some(left.clone()),
            (None, Some(right)) => Some(right.clone()),
            (None, None) => None,
        };
        Some(Self { start, end })
    }

    pub fn is_open_from(&self, span: &Span) -> bool {
        self.end.is_none() && self.start.order == span.order
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.end {
            Some(end) => write!(f, "{}..{}", self.start, end),
            None => write!(f, "{}..", self.start),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub atom: Atom,
    pub span: Span,
    pub line: usize,
}

/// An explicitly bounded fact: `valid atom @src("start") .. @src("end").`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidFact {
    pub atom: Atom,
    pub start: Span,
    pub end: Span,
    pub line: usize,
}

/// A term-level identity declaration: `alias @src("...") left right.`
/// Aliases range over ground constants only; predicates, arities, variables,
/// and negated atoms are refused by the parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alias {
    pub left: String,
    pub right: String,
    pub span: Span,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub head: Atom,
    pub body: Vec<Atom>,
    pub span: Span,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredDecl {
    pub name: String,
    pub args: Vec<String>,
    pub line: usize,
}

/// `closed predicate/arity.` marks a predicate whose absence is meaningful.
/// Only a negative literal in a rule body requires closure; a strong negative
/// fact (`!p(...)`) is explicit evidence and does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedDecl {
    pub name: String,
    pub arity: usize,
    pub line: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Program {
    pub sorts: Vec<String>,
    pub preds: Vec<PredDecl>,
    pub closed: Vec<ClosedDecl>,
    pub facts: Vec<Fact>,
    pub assumptions: Vec<Fact>,
    pub valids: Vec<ValidFact>,
    pub aliases: Vec<Alias>,
    pub rules: Vec<Rule>,
    pub queries: Vec<Atom>,
    pub query_lines: Vec<usize>,
    /// Span labels in first-appearance order. The discourse clock.
    pub spans: Vec<Arc<str>>,
}

impl Program {
    pub fn pred(&self, name: &str) -> Option<&PredDecl> {
        self.preds.iter().find(|decl| decl.name == name)
    }

    pub fn is_closed(&self, name: &str, arity: usize) -> bool {
        self.closed
            .iter()
            .any(|decl| decl.name == name && decl.arity == arity)
    }

    pub fn span_order(&self, source: &str) -> Option<usize> {
        self.spans
            .iter()
            .position(|candidate| candidate.as_ref() == source)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl ParseError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for ParseError {}

/// Parse a whole `.rhl` program.
pub fn parse_program(input: &str) -> Result<Program, ParseError> {
    let mut program = Program::default();
    let mut spans = SpanTable::default();
    for (index, raw) in input.lines().enumerate() {
        let line_no = index + 1;
        let line = strip_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let (keyword, rest) = split_keyword(line);
        match keyword {
            "sort" => program.sorts.push(parse_name_dot(rest, line_no)?),
            "pred" => program.preds.push(parse_pred_decl(rest, line_no)?),
            "closed" => program.closed.push(parse_closed_decl(rest, line_no)?),
            "fact" => program.facts.push(parse_fact(rest, line_no, &mut spans)?),
            "assume" => program
                .assumptions
                .push(parse_fact(rest, line_no, &mut spans)?),
            "valid" => program.valids.push(parse_valid(rest, line_no, &mut spans)?),
            "alias" => program
                .aliases
                .push(parse_alias(rest, line_no, &mut spans)?),
            "rule" => program.rules.push(parse_rule(rest, line_no, &mut spans)?),
            "query" => {
                let atom = parse_atom_at(expect_dot(rest, line_no)?, line_no)?;
                program.queries.push(atom);
                program.query_lines.push(line_no);
            }
            other => {
                return Err(ParseError::new(
                    line_no,
                    format!("unknown directive `{other}`"),
                ));
            }
        }
    }
    program.spans = spans.sources;
    validate_program(&program)?;
    Ok(program)
}

/// Parse one ground query atom. A trailing `.` is accepted.
pub fn parse_atom(input: &str) -> Result<Atom, ParseError> {
    let value = input.trim().trim_end_matches('.').trim();
    parse_atom_at(value, 1)
}

fn parse_name_dot(rest: &str, line: usize) -> Result<String, ParseError> {
    let value = expect_dot(rest, line)?;
    validate_ident(value, line)?;
    Ok(value.to_string())
}

fn parse_pred_decl(rest: &str, line: usize) -> Result<PredDecl, ParseError> {
    let value = expect_dot(rest, line)?;
    let (name, args) = parse_call(value, line)?;
    let args = if args.trim().is_empty() {
        Vec::new()
    } else {
        split_top_level(args, ',')
    };
    for arg in &args {
        validate_ident(arg.trim(), line)?;
    }
    Ok(PredDecl {
        name: name.to_string(),
        args: args.iter().map(|arg| arg.trim().to_string()).collect(),
        line,
    })
}

fn parse_closed_decl(rest: &str, line: usize) -> Result<ClosedDecl, ParseError> {
    let value = expect_dot(rest, line)?;
    let Some((name, arity)) = value.split_once('/') else {
        return Err(ParseError::new(line, "expected `closed predicate/arity.`"));
    };
    let name = name.trim();
    validate_ident(name, line)?;
    let arity = arity
        .trim()
        .parse::<usize>()
        .map_err(|_| ParseError::new(line, "closed arity must be a non-negative integer"))?;
    Ok(ClosedDecl {
        name: name.to_string(),
        arity,
        line,
    })
}

fn parse_fact(rest: &str, line: usize, spans: &mut SpanTable) -> Result<Fact, ParseError> {
    let (source, rest) = parse_src_str(rest, line)?;
    let span = spans.intern(source);
    let atom = parse_atom_at(expect_dot(rest, line)?, line)?;
    Ok(Fact { atom, span, line })
}

fn parse_valid(rest: &str, line: usize, spans: &mut SpanTable) -> Result<ValidFact, ParseError> {
    let rest = rest.trim();
    let boundary = rest
        .find("@src")
        .ok_or_else(|| ParseError::new(line, "expected `@src(...)` after the atom"))?;
    let atom_str = rest[..boundary].trim();
    if atom_str.is_empty() {
        return Err(ParseError::new(line, "expected an atom before `@src`"));
    }
    let atom = parse_atom_at(atom_str, line)?;
    let (start_source, rest) = parse_src_str(&rest[boundary..], line)?;
    let start = spans.intern(start_source);
    let rest = rest
        .trim_start()
        .strip_prefix("..")
        .ok_or_else(|| ParseError::new(line, "expected `..` between the two spans"))?;
    let (end_source, rest) = parse_src_str(rest, line)?;
    let end = spans.intern(end_source);
    let rest = expect_dot(rest, line)?;
    if !rest.trim().is_empty() {
        return Err(ParseError::new(
            line,
            "trailing text after the `valid` clause",
        ));
    }
    if end.order <= start.order {
        return Err(ParseError::new(
            line,
            "valid interval end must follow its start in discourse order",
        ));
    }
    Ok(ValidFact {
        atom,
        start,
        end,
        line,
    })
}

fn parse_alias(rest: &str, line: usize, spans: &mut SpanTable) -> Result<Alias, ParseError> {
    let (source, rest) = parse_src_str(rest, line)?;
    let span = spans.intern(source);
    let rest = expect_dot(rest, line)?;
    let (left, rest) = parse_alias_term(rest, line)?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return Err(ParseError::new(
            line,
            "expected whitespace between alias terms",
        ));
    }
    let (right, rest) = parse_alias_term(rest, line)?;
    if !rest.trim().is_empty() {
        return Err(ParseError::new(
            line,
            "expected two ground constants: `alias @src(\"...\") left right.`",
        ));
    }
    Ok(Alias {
        left,
        right,
        span,
        line,
    })
}

fn parse_alias_term(value: &str, line: usize) -> Result<(String, &str), ParseError> {
    let value = value.trim_start();
    if value.starts_with('"') {
        let (name, rest) = parse_quoted(value, line, "alias term")?;
        if name.is_empty() {
            return Err(ParseError::new(line, "alias term is empty"));
        }
        return Ok((name, rest));
    }
    let end = value.find(char::is_whitespace).unwrap_or(value.len());
    let name = &value[..end];
    if name.is_empty() {
        return Err(ParseError::new(line, "expected an alias term"));
    }
    if name.starts_with('?')
        || name.starts_with('!')
        || name.contains('(')
        || name.contains(')')
        || name.contains('/')
    {
        return Err(ParseError::new(
            line,
            "alias terms must be ground constants; predicates, arities, variables, and negations are refused",
        ));
    }
    validate_ident(name, line)?;
    Ok((name.to_string(), &value[end..]))
}

fn parse_rule(rest: &str, line: usize, spans: &mut SpanTable) -> Result<Rule, ParseError> {
    let (source, rest) = parse_src_str(rest, line)?;
    let span = spans.intern(source);
    let rest = expect_dot(rest, line)?;
    let (head_str, body_str) = rest
        .split_once(":-")
        .ok_or_else(|| ParseError::new(line, "expected `:-` between head and body"))?;
    let head = parse_atom_at(head_str, line)?;
    if head.negated {
        return Err(ParseError::new(line, "rule head must be positive"));
    }
    let body_parts = split_top_level(body_str, ',');
    if body_parts.is_empty() || body_parts.iter().all(|part| part.trim().is_empty()) {
        return Err(ParseError::new(line, "rule body is empty"));
    }
    let mut body = Vec::with_capacity(body_parts.len());
    for part in body_parts {
        body.push(parse_atom_at(part, line)?);
    }
    Ok(Rule {
        head,
        body,
        span,
        line,
    })
}

fn parse_atom_at(value: &str, line: usize) -> Result<Atom, ParseError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(ParseError::new(line, "expected an atom"));
    }
    let (negated, value) = if let Some(rest) = value.strip_prefix('!') {
        (true, rest.trim_start())
    } else {
        (false, value)
    };
    if value.is_empty() {
        return Err(ParseError::new(line, "expected a predicate after `!`"));
    }
    let (pred, args) = parse_call(value, line)?;
    let args = if args.trim().is_empty() {
        Vec::new()
    } else {
        split_top_level(args, ',')
    };
    let mut terms = Vec::with_capacity(args.len());
    for arg in args {
        terms.push(parse_term(arg.trim(), line)?);
    }
    Ok(Atom {
        pred: pred.to_string(),
        args: terms,
        negated,
    })
}

fn parse_term(value: &str, line: usize) -> Result<Term, ParseError> {
    if value.is_empty() {
        return Err(ParseError::new(line, "empty argument"));
    }
    if let Some(name) = value.strip_prefix('?') {
        validate_ident(name, line)?;
        Ok(Term::Var(name.to_string()))
    } else if value.starts_with('"') {
        let (name, rest) = parse_quoted(value, line, "quoted constant")?;
        if !rest.trim().is_empty() {
            return Err(ParseError::new(line, "trailing text after quoted constant"));
        }
        if name.is_empty() {
            return Err(ParseError::new(line, "quoted constant is empty"));
        }
        Ok(Term::Const(name))
    } else {
        validate_ident(value, line)?;
        Ok(Term::Const(value.to_string()))
    }
}

/// Parse a double-quoted string with `\\`, `\"`, `\n`, `\r`, and `\t`
/// escapes. Returns the unescaped contents and the remainder after the closing
/// quote.
fn parse_quoted<'a>(
    value: &'a str,
    line: usize,
    what: &str,
) -> Result<(String, &'a str), ParseError> {
    let Some(rest) = value.strip_prefix('"') else {
        return Err(ParseError::new(line, format!("expected a quoted {what}")));
    };
    let mut out = String::new();
    let mut chars = rest.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '"' => return Ok((out, &rest[index + 1..])),
            '\\' => {
                let Some((_, escaped)) = chars.next() else {
                    return Err(ParseError::new(
                        line,
                        format!("unterminated escape in {what}"),
                    ));
                };
                match escaped {
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    other => {
                        return Err(ParseError::new(
                            line,
                            format!("invalid escape `\\{other}` in {what}"),
                        ));
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    Err(ParseError::new(line, format!("unterminated {what}")))
}

fn parse_src_str(rest: &str, line: usize) -> Result<(String, &str), ParseError> {
    let rest = rest.trim_start();
    let rest = rest
        .strip_prefix("@src")
        .ok_or_else(|| ParseError::new(line, "expected `@src(\"...\")`"))?;
    let rest = rest
        .trim_start()
        .strip_prefix('(')
        .ok_or_else(|| ParseError::new(line, "expected `(` after @src"))?;
    let rest = rest.trim_start();
    let (source, rest) = parse_quoted(rest, line, "span")?;
    let rest = rest.trim_start();
    let rest = rest
        .strip_prefix(')')
        .ok_or_else(|| ParseError::new(line, "expected `)` after the span"))?;
    Ok((source, rest.trim_start()))
}

fn parse_call(value: &str, line: usize) -> Result<(&str, &str), ParseError> {
    let open = value
        .find('(')
        .ok_or_else(|| ParseError::new(line, "expected `(` after the predicate name"))?;
    let close = value
        .rfind(')')
        .ok_or_else(|| ParseError::new(line, "expected `)`"))?;
    if close != value.len() - 1 {
        return Err(ParseError::new(line, "trailing text after `)`"));
    }
    let name = value[..open].trim();
    validate_ident(name, line)?;
    Ok((name, &value[open + 1..close]))
}

fn expect_dot(rest: &str, line: usize) -> Result<&str, ParseError> {
    let trimmed = rest.trim();
    let value = trimmed
        .strip_suffix('.')
        .ok_or_else(|| ParseError::new(line, "expected `.` at the end of the clause"))?;
    Ok(value.trim())
}

fn validate_ident(value: &str, line: usize) -> Result<(), ParseError> {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return Err(ParseError::new(line, "expected an identifier"));
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(ParseError::new(
            line,
            format!("`{value}` is not a valid identifier"),
        ));
    }
    if !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return Err(ParseError::new(
            line,
            format!("`{value}` is not a valid identifier"),
        ));
    }
    Ok(())
}

fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_string && ch == '\\' {
            escaped = true;
            continue;
        }
        match ch {
            '"' => in_string = !in_string,
            '%' if !in_string => return &line[..index],
            _ => {}
        }
    }
    line
}

fn split_keyword(line: &str) -> (&str, &str) {
    match line.find(char::is_whitespace) {
        Some(index) => (&line[..index], line[index..].trim_start()),
        None => (line, ""),
    }
}

/// Split on a separator at parenthesis depth zero, outside quoted strings.
fn split_top_level(value: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (index, ch) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_string && ch == '\\' {
            escaped = true;
            continue;
        }
        match ch {
            '"' => in_string = !in_string,
            '(' if !in_string => depth += 1,
            ')' if !in_string => depth = depth.saturating_sub(1),
            ch if ch == separator && depth == 0 && !in_string => {
                parts.push(value[start..index].trim());
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(value[start..].trim());
    parts
}

fn validate_program(program: &Program) -> Result<(), ParseError> {
    let mut declared_closed: BTreeSet<(String, usize)> = BTreeSet::new();
    for decl in &program.closed {
        let Some(pred) = program.pred(&decl.name) else {
            return Err(ParseError::new(
                decl.line,
                format!("closed predicate `{}` is undeclared", decl.name),
            ));
        };
        if pred.args.len() != decl.arity {
            return Err(ParseError::new(
                decl.line,
                format!(
                    "closed `{}/{}` does not match predicate arity {}",
                    decl.name,
                    decl.arity,
                    pred.args.len()
                ),
            ));
        }
        if !declared_closed.insert((decl.name.clone(), decl.arity)) {
            return Err(ParseError::new(
                decl.line,
                format!(
                    "duplicate closed declaration `{}/{}`",
                    decl.name, decl.arity
                ),
            ));
        }
    }
    for fact in &program.facts {
        validate_atom(program, &fact.atom, "fact", fact.line)?;
        if fact.atom.args.iter().any(Term::is_var) {
            return Err(ParseError::new(fact.line, "facts must be ground"));
        }
    }
    for assumed in &program.assumptions {
        validate_atom(program, &assumed.atom, "assumed fact", assumed.line)?;
        if assumed.atom.args.iter().any(Term::is_var) {
            return Err(ParseError::new(
                assumed.line,
                "assumed facts must be ground",
            ));
        }
    }
    for valid in &program.valids {
        validate_atom(program, &valid.atom, "valid fact", valid.line)?;
        if valid.atom.args.iter().any(Term::is_var) {
            return Err(ParseError::new(valid.line, "valid facts must be ground"));
        }
        if valid.end.order <= valid.start.order {
            return Err(ParseError::new(
                valid.line,
                "valid interval end must follow its start in discourse order",
            ));
        }
    }
    for rule in &program.rules {
        validate_atom(program, &rule.head, "rule head", rule.line)?;
        for atom in &rule.body {
            validate_atom(program, atom, "rule body", rule.line)?;
        }
        let positive_vars: BTreeSet<&str> = rule
            .body
            .iter()
            .filter(|atom| !atom.negated)
            .flat_map(|atom| atom.args.iter())
            .filter_map(Term::as_var)
            .collect();
        if !rule.body.iter().any(|atom| !atom.negated) {
            return Err(ParseError::new(
                rule.line,
                "rule body needs at least one positive literal",
            ));
        }
        for atom in rule.body.iter().filter(|atom| atom.negated) {
            if !program.is_closed(&atom.pred, atom.args.len()) {
                return Err(ParseError::new(
                    rule.line,
                    format!(
                        "negative literal `!{}/{}` requires `closed {}/{}.`",
                        atom.pred,
                        atom.args.len(),
                        atom.pred,
                        atom.args.len()
                    ),
                ));
            }
            for var in atom.args.iter().filter_map(Term::as_var) {
                if !positive_vars.contains(var) {
                    return Err(ParseError::new(
                        rule.line,
                        format!(
                            "negative body variable `?{var}` is not bound by a positive literal"
                        ),
                    ));
                }
            }
        }
        for var in rule.head.args.iter().filter_map(Term::as_var) {
            if !positive_vars.contains(var) {
                return Err(ParseError::new(
                    rule.line,
                    format!("head variable `?{var}` is not bound by a positive body literal"),
                ));
            }
        }
    }
    for (index, query) in program.queries.iter().enumerate() {
        let line = program.query_lines.get(index).copied().unwrap_or(0);
        validate_atom(program, query, "query", line)?;
        if query.args.iter().any(Term::is_var) {
            return Err(ParseError::new(line, "queries must be ground in v0.1"));
        }
    }
    validate_sorts(program)?;
    validate_alias_sorts(program)?;
    Ok(())
}

/// Validate predicate argument sorts and constant/variable uses.
///
/// A predicate argument position names a declared sort. A constant must be
/// used in exactly one sort across the model and queries; a rule variable must
/// not be used in two sorts. This is a schema check, not a value membership
/// check: there is no constant inventory, only consistency with the declared
/// positions.
fn validate_sorts(program: &Program) -> Result<(), ParseError> {
    let declared: BTreeSet<&str> = program.sorts.iter().map(String::as_str).collect();
    // `sort` lines are an optional closed vocabulary. A program with no sort
    // declarations uses the predicate argument names as implicit sorts; a
    // program with any sort declaration must declare every predicate sort.
    if !declared.is_empty() {
        for decl in &program.preds {
            for sort in &decl.args {
                if !declared.contains(sort.as_str()) {
                    return Err(ParseError::new(
                        decl.line,
                        format!("predicate `{}` uses undeclared sort `{sort}`", decl.name),
                    ));
                }
            }
        }
    }

    let mut constants: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut constant_lines: BTreeMap<String, usize> = BTreeMap::new();
    for fact in &program.facts {
        add_constant_sorts(
            program,
            &fact.atom,
            &mut constants,
            &mut constant_lines,
            fact.line,
        );
    }
    for assumed in &program.assumptions {
        add_constant_sorts(
            program,
            &assumed.atom,
            &mut constants,
            &mut constant_lines,
            assumed.line,
        );
    }
    for valid in &program.valids {
        add_constant_sorts(
            program,
            &valid.atom,
            &mut constants,
            &mut constant_lines,
            valid.line,
        );
    }
    for rule in &program.rules {
        add_constant_sorts(
            program,
            &rule.head,
            &mut constants,
            &mut constant_lines,
            rule.line,
        );
        for atom in &rule.body {
            add_constant_sorts(
                program,
                atom,
                &mut constants,
                &mut constant_lines,
                rule.line,
            );
        }
    }
    for (index, query) in program.queries.iter().enumerate() {
        let line = program.query_lines.get(index).copied().unwrap_or(0);
        add_constant_sorts(program, query, &mut constants, &mut constant_lines, line);
    }
    for (name, sorts) in constants {
        if sorts.len() > 1 {
            return Err(ParseError::new(
                constant_lines.get(&name).copied().unwrap_or(0),
                format!(
                    "constant `{name}` is used as sorts: {}",
                    sorts.into_iter().collect::<Vec<_>>().join(", ")
                ),
            ));
        }
    }

    for rule in &program.rules {
        let mut variables: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for atom in std::iter::once(&rule.head).chain(rule.body.iter()) {
            let Some(decl) = program.pred(&atom.pred) else {
                continue;
            };
            for (term, sort) in atom.args.iter().zip(&decl.args) {
                if let Term::Var(name) = term {
                    variables
                        .entry(name.clone())
                        .or_default()
                        .insert(sort.clone());
                }
            }
        }
        for (name, sorts) in variables {
            if sorts.len() > 1 {
                return Err(ParseError::new(
                    rule.line,
                    format!(
                        "variable `?{name}` is used as sorts: {}",
                        sorts.into_iter().collect::<Vec<_>>().join(", ")
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Reject an alias whose two constants are attested only in disjoint sorts.
///
/// The engine is untyped at runtime; this parser gate keeps a term-level merge
/// from silently identifying an element with a category, an agent with a
/// document, and so on. A constant with no model occurrence has no evidence and
/// is allowed; an intersection is allowed because the constant is already used
/// in both sorts.
fn validate_alias_sorts(program: &Program) -> Result<(), ParseError> {
    if program.aliases.is_empty() {
        return Ok(());
    }
    let mut sorts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut lines: BTreeMap<String, usize> = BTreeMap::new();
    for fact in &program.facts {
        add_constant_sorts(program, &fact.atom, &mut sorts, &mut lines, fact.line);
    }
    for assumed in &program.assumptions {
        add_constant_sorts(program, &assumed.atom, &mut sorts, &mut lines, assumed.line);
    }
    for valid in &program.valids {
        add_constant_sorts(program, &valid.atom, &mut sorts, &mut lines, valid.line);
    }
    for rule in &program.rules {
        add_constant_sorts(program, &rule.head, &mut sorts, &mut lines, rule.line);
        for atom in &rule.body {
            add_constant_sorts(program, atom, &mut sorts, &mut lines, rule.line);
        }
    }
    for alias in &program.aliases {
        let left = sorts.get(&alias.left);
        let right = sorts.get(&alias.right);
        if let (Some(left), Some(right)) = (left, right)
            && left.is_disjoint(right)
        {
            return Err(ParseError::new(
                alias.line,
                format!(
                    "alias @src(\"{}\") {} ~ {} crosses sorts: {} vs {}",
                    alias.span.source,
                    alias.left,
                    alias.right,
                    left.iter().cloned().collect::<Vec<_>>().join(", "),
                    right.iter().cloned().collect::<Vec<_>>().join(", "),
                ),
            ));
        }
    }
    Ok(())
}

fn add_constant_sorts(
    program: &Program,
    atom: &Atom,
    sorts: &mut BTreeMap<String, BTreeSet<String>>,
    lines: &mut BTreeMap<String, usize>,
    line: usize,
) {
    let Some(decl) = program.pred(&atom.pred) else {
        return;
    };
    for (term, sort) in atom.args.iter().zip(&decl.args) {
        if let Term::Const(name) = term {
            sorts.entry(name.clone()).or_default().insert(sort.clone());
            lines.entry(name.clone()).or_insert(line);
        }
    }
}

fn validate_atom(
    program: &Program,
    atom: &Atom,
    what: &str,
    line: usize,
) -> Result<(), ParseError> {
    let Some(decl) = program.pred(&atom.pred) else {
        return Err(ParseError::new(
            line,
            format!("{what} uses undeclared predicate `{}`", atom.pred),
        ));
    };
    if decl.args.len() != atom.args.len() {
        return Err(ParseError::new(
            line,
            format!(
                "{what} `{}` has arity {}, expected {}",
                atom.pred,
                atom.args.len(),
                decl.args.len()
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = r#"
        sort agent.
        sort artifact.
        sort document.
        pred possess(agent, artifact).
        pred unsigned(document).
        pred sign(agent, document).

        fact @src("ch2:p03") possess(bob, seal).
        fact @src("ch1:p14") unsigned(treaty).
        rule @src("ch2:p08") sign(?a, ?d) :- possess(?a, seal), unsigned(?d).
        query sign(bob, treaty).
    "#;

    #[test]
    fn parses_the_fragment() {
        let program = parse_program(PROGRAM).unwrap();
        assert_eq!(program.sorts, vec!["agent", "artifact", "document"]);
        assert_eq!(program.facts.len(), 2);
        assert_eq!(program.rules.len(), 1);
        assert_eq!(program.queries.len(), 1);
        assert_eq!(program.preds.len(), 3);
    }

    #[test]
    fn facts_require_a_span() {
        let input = "pred p(agent).\nfact p(bob).";
        let error = parse_program(input).unwrap_err();
        assert!(error.to_string().contains("@src"));
    }

    #[test]
    fn rejects_an_unbound_head_variable() {
        let input = "pred p(agent).\npred q(agent).\nrule @src(\"x\") p(?x) :- q(bob).";
        let error = parse_program(input).unwrap_err();
        assert!(error.to_string().contains("not bound"));
    }

    #[test]
    fn rejects_an_undeclared_predicate() {
        let input = "fact @src(\"x\") p(bob).";
        let error = parse_program(input).unwrap_err();
        assert!(error.to_string().contains("undeclared"));
    }

    #[test]
    fn parses_a_ground_query() {
        let atom = parse_atom("sign(bob, treaty).").unwrap();
        assert_eq!(atom.pred, "sign");
        assert_eq!(atom.args.len(), 2);
        assert!(!atom.negated);
    }

    #[test]
    fn parses_a_valid_interval() {
        let input = r#"
            pred p(agent).
            valid p(bob) @src("a") .. @src("b").
        "#;
        let program = parse_program(input).unwrap();
        assert_eq!(program.valids.len(), 1);
        let valid = &program.valids[0];
        assert_eq!(valid.start.source.as_ref(), "a");
        assert_eq!(valid.end.source.as_ref(), "b");
        assert!(valid.start.order < valid.end.order);
        assert_eq!(program.span_order("b"), Some(1));
    }

    #[test]
    fn rejects_an_inverted_valid_interval() {
        let input = r#"
            pred p(agent).
            fact @src("a") p(bob).
            valid p(bob) @src("b") .. @src("a").
        "#;
        let error = parse_program(input).unwrap_err();
        assert!(error.to_string().contains("valid interval end"));
    }

    #[test]
    fn parses_an_assumption() {
        let input = "pred p(agent).\nassume @src(\"branch\") p(bob).";
        let program = parse_program(input).unwrap();
        assert_eq!(program.assumptions.len(), 1);
        assert_eq!(program.assumptions[0].span.source.as_ref(), "branch");
    }

    #[test]
    fn parses_an_alias() {
        let input = r#"
            sort agent.
            alias @src("ch2:p01") bob robert.
        "#;
        let program = parse_program(input).unwrap();
        assert_eq!(program.aliases.len(), 1);
        assert_eq!(program.aliases[0].left, "bob");
        assert_eq!(program.aliases[0].right, "robert");
        assert_eq!(program.aliases[0].span.source.as_ref(), "ch2:p01");
    }

    #[test]
    fn alias_requires_a_span() {
        let input = "sort agent.\nalias bob robert.";
        let error = parse_program(input).unwrap_err();
        assert!(error.to_string().contains("@src"));
    }

    #[test]
    fn alias_rejects_predicates_arities_variables_and_negations() {
        for input in [
            "alias @src(\"x\") p(a,b) q.",
            "alias @src(\"x\") p/2 q.",
            "alias @src(\"x\") ?a b.",
            "alias @src(\"x\") !a b.",
        ] {
            let error = parse_program(&format!("sort agent.\n{input}")).unwrap_err();
            assert!(
                error.to_string().contains("ground constants"),
                "{input}: {error}"
            );
        }
    }

    #[test]
    fn interval_intersection_is_half_open() {
        let outer = Interval::new(Span::at("a", 0), Span::at("c", 2));
        let inner = Interval::new(Span::at("b", 1), Span::at("d", 3));
        let intersection = outer.intersect(&inner).unwrap();
        assert_eq!(intersection.start_order(), 1);
        assert_eq!(intersection.end_order(), 2);
        assert!(intersection.contains(1));
        assert!(!intersection.contains(2));
        assert!(outer.contains_interval(&intersection));
    }

    #[test]
    fn terms_atoms_and_intervals_project() {
        let var = Term::Var("x".to_string());
        assert!(var.is_var());
        assert_eq!(var.as_var(), Some("x"));
        assert_eq!(Term::Const("a".to_string()).as_var(), None);
        assert_eq!(Term::Const("a".to_string()).name(), "a");
        let atom = Atom {
            pred: "p".to_string(),
            args: vec![Term::Const("a".to_string())],
            negated: false,
        };
        assert_eq!(atom.arity(), 1);
        let interval = Interval::open(Span::new("p1"));
        assert!(interval.end.is_none());
    }
}
