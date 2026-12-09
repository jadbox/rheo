//! One closed term algebra for expressions in the `Spec`.
//!
//! `Term` is the single representation of an expression: arithmetic,
//! comparison, boolean, and a closed string/sequence vocabulary. A term has
//! two projections, Rust and Go; a new language is an emitter, not a parser.
//! Nothing outside the closed table is admitted: no closures, free calls,
//! paths, blocks, `?`, or `&`. Depth is bounded.
//!
//! Every node carries a byte span into the text it was parsed from; the
//! enclosing `Effect` keeps the source/line span for provenance.

use std::fmt;

/// A byte range in the parsed text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermSpan {
    pub start: usize,
    pub end: usize,
}

/// A ground literal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lit {
    Int(i64),
    Bool(bool),
    Str(String),
    Char(char),
}

/// The closed operator table. Arity is fixed per op.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Gt,
    Eq,
    And,
    Or,
    Not,
    EndsWith,
    StartsWith,
    Contains,
    IsEmpty,
}

impl Op {
    fn arity(self) -> usize {
        match self {
            Op::Not | Op::IsEmpty => 1,
            Op::EndsWith | Op::StartsWith | Op::Contains => 2,
            _ => 2,
        }
    }

    fn precedence(self) -> u8 {
        match self {
            Op::Or => 1,
            Op::And => 2,
            Op::Lt | Op::Gt | Op::Eq => 3,
            Op::Add | Op::Sub => 4,
            Op::Mul | Op::Div => 5,
            Op::Not => 6,
            Op::EndsWith | Op::StartsWith | Op::Contains | Op::IsEmpty => 7,
        }
    }

    fn go(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "*",
            Op::Div => "/",
            Op::Lt => "<",
            Op::Gt => ">",
            Op::Eq => "==",
            Op::And => "&&",
            Op::Or => "||",
            Op::Not => "!",
            Op::EndsWith => "strings.HasSuffix",
            Op::StartsWith => "strings.HasPrefix",
            Op::Contains => "strings.Contains",
            Op::IsEmpty => "",
        }
    }
}

/// A term node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Lit(Lit),
    Var(String),
    App { op: Op, args: Vec<SpannedTerm> },
}

/// A node with the byte range it occupies in the parsed text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpannedTerm {
    pub term: Term,
    pub span: TermSpan,
}

const MAX_DEPTH: usize = 4;

/// A stable order for commutative operands: literals, then names, then
/// applications, each by its rendered text.
fn rank(node: &SpannedTerm) -> (u8, String) {
    let class = match &node.term {
        Term::Lit(_) => 0,
        Term::Var(_) => 1,
        Term::App { .. } => 2,
    };
    (class, node.emit(Some((u8::MAX, false)), false))
}

impl SpannedTerm {
    /// Parse the closed grammar. Whitespace is insignificant.
    pub fn parse(text: &str) -> Option<SpannedTerm> {
        let mut parser = Parser {
            chars: text.chars().collect(),
            at: 0,
        };
        let term = parser.or(0)?;
        parser.skip_space();
        (parser.at == parser.chars.len()).then_some(term)
    }

    /// The single variable the term reads, or `None` when it reads several.
    pub fn slot(&self) -> Option<&str> {
        self.term.slot()
    }

    /// The Rust projection. Parentheses appear only where precedence needs
    /// them, so a well-formed surface term round-trips byte for byte. The
    /// commutative operators are canonicalised (literals first, then names,
    /// then applications; identities folded), so `x * 2` and `2 * x` are the
    /// same term and a synthesis is a *different* spelling of the same body.
    pub fn emit_rust(&self) -> String {
        let canonical = self.canonical();
        canonical.emit(None, false)
    }

    /// A canonical spelling of the term: operands of `+` and `*` are ordered
    /// and the additive/multiplicative identities are folded.
    pub fn canonical(&self) -> SpannedTerm {
        let canon = |node: &SpannedTerm| node.canonical();
        match &self.term {
            Term::App { op, args } if matches!(op, Op::Add | Op::Mul) => {
                let mut left = canon(&args[0]);
                let mut right = canon(&args[1]);
                if matches!(left.term, Term::Lit(Lit::Int(0))) && *op == Op::Add {
                    return right;
                }
                if matches!(right.term, Term::Lit(Lit::Int(0))) && *op == Op::Add {
                    return left;
                }
                if matches!(left.term, Term::Lit(Lit::Int(1))) && *op == Op::Mul {
                    return right;
                }
                if matches!(right.term, Term::Lit(Lit::Int(1))) && *op == Op::Mul {
                    return left;
                }
                if let (Term::Lit(Lit::Int(0)), _) = (&left.term, ())
                    && *op == Op::Mul
                {
                    return left;
                }
                if let (_, Term::Lit(Lit::Int(0))) = (&left.term, &right.term)
                    && *op == Op::Mul
                {
                    return right;
                }
                if rank(&right) < rank(&left) {
                    std::mem::swap(&mut left, &mut right);
                }
                SpannedTerm {
                    term: Term::App {
                        op: *op,
                        args: vec![left, right],
                    },
                    span: self.span,
                }
            }
            Term::App { op, args } => SpannedTerm {
                term: Term::App {
                    op: *op,
                    args: args.iter().map(canon).collect(),
                },
                span: self.span,
            },
            Term::Lit(_) | Term::Var(_) => self.clone(),
        }
    }

    /// Whether two surface expressions are the same term. The canonical form
    /// decides, so a commutative reordering (`x * 2` / `2 * x`) is one body,
    /// not a different one.
    /// Returns `true` when `match ( SpannedTerm::parse(&clean(left)), SpannedTerm::parse(&clean(right)), ) { (Some(a), Some(b)) => a.emit_rust() == b.emit_rust(), _ => false, }`.
    pub fn same_term(left: &str, right: &str) -> bool {
        let clean = |text: &str| text.trim().trim_end_matches(';').trim().to_string();
        match (
            SpannedTerm::parse(&clean(left)),
            SpannedTerm::parse(&clean(right)),
        ) {
            (Some(a), Some(b)) => a.emit_rust() == b.emit_rust(),
            _ => false,
        }
    }

    /// The Go projection of the same term.
    pub fn emit_go(&self) -> String {
        let canonical = self.canonical();
        canonical.emit(None, true)
    }

    fn emit(&self, parent: Option<(u8, bool)>, go: bool) -> String {
        match &self.term {
            Term::Lit(lit) => lit_text(lit, go),
            Term::Var(name) => name.clone(),
            Term::App { op, args } => {
                let text = match op {
                    Op::Not => format!("!{}", args[0].emit(Some((op.precedence(), go)), go)),
                    Op::IsEmpty => {
                        let slot = args[0].emit(None, go);
                        if go {
                            format!("len({slot}) == 0")
                        } else {
                            format!("{slot}.is_empty()")
                        }
                    }
                    Op::EndsWith | Op::StartsWith | Op::Contains => {
                        let receiver = args[0].emit(None, go);
                        let arg = args[1].emit(None, go);
                        if go {
                            format!("{}({receiver}, {arg})", op.go())
                        } else {
                            let method = match op {
                                Op::EndsWith => "ends_with",
                                Op::StartsWith => "starts_with",
                                Op::Contains => "contains",
                                _ => unreachable!(),
                            };
                            format!("{receiver}.{method}({arg})")
                        }
                    }
                    _ => {
                        let left = args[0].emit(Some((op.precedence(), false)), go);
                        let right = args[1].emit(Some((op.precedence(), true)), go);
                        format!("{left} {} {right}", op.go())
                    }
                };
                let need = parent.is_some_and(|(precedence, _)| op.precedence() < precedence);
                if need { format!("({text})") } else { text }
            }
        }
    }

    /// The atoms (leaf applications) in source order; an unqualified variable
    /// is its own atom.
    pub fn atoms(&self) -> Vec<&SpannedTerm> {
        let mut out = Vec::new();
        self.collect_atoms(&mut out);
        out
    }

    fn collect_atoms<'a>(&'a self, out: &mut Vec<&'a SpannedTerm>) {
        match &self.term {
            // Boolean connectives are structure; every other application is an
            // atom of the predicate.
            Term::App {
                op: Op::And | Op::Or | Op::Not,
                args,
            } => {
                for arg in args {
                    arg.collect_atoms(out);
                }
            }
            Term::App { .. } => out.push(self),
            Term::Var(_) | Term::Lit(_) => out.push(self),
        }
    }
}

impl Term {
    fn slot(&self) -> Option<&str> {
        match self {
            Term::Var(name) => Some(name),
            Term::App { args, .. } => {
                let mut found: Option<&str> = None;
                for arg in args {
                    let Some(slot) = arg.slot() else {
                        continue;
                    };
                    match found {
                        Some(existing) if existing != slot => return None,
                        None => found = Some(slot),
                        _ => {}
                    }
                }
                found
            }
            Term::Lit(_) => None,
        }
    }
}

impl fmt::Display for SpannedTerm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.emit_rust())
    }
}

fn lit_text(lit: &Lit, go: bool) -> String {
    match lit {
        Lit::Int(value) => value.to_string(),
        Lit::Bool(value) => value.to_string(),
        Lit::Str(text) => format!("\"{text}\""),
        Lit::Char(ch) => {
            if go {
                format!("\"{ch}\"")
            } else {
                format!("'{ch}'")
            }
        }
    }
}

struct Parser {
    chars: Vec<char>,
    at: usize,
}

impl Parser {
    fn skip_space(&mut self) {
        while self.chars.get(self.at).is_some_and(|ch| ch.is_whitespace()) {
            self.at += 1;
        }
    }

    fn eat(&mut self, text: &str) -> bool {
        self.skip_space();
        let width = text.chars().count();
        if self.chars.len() >= self.at + width
            && self.chars[self.at..self.at + width]
                .iter()
                .copied()
                .eq(text.chars())
        {
            self.at += width;
            return true;
        }
        false
    }

    fn span(&self, start: usize) -> TermSpan {
        TermSpan {
            start,
            end: self.at,
        }
    }

    fn or(&mut self, depth: usize) -> Option<SpannedTerm> {
        self.level(depth, &[("||", Op::Or)], Self::and)
    }

    fn and(&mut self, depth: usize) -> Option<SpannedTerm> {
        self.level(depth, &[("&&", Op::And)], Self::comparison)
    }

    fn comparison(&mut self, depth: usize) -> Option<SpannedTerm> {
        self.level(
            depth,
            &[("<", Op::Lt), (">", Op::Gt), ("==", Op::Eq)],
            Self::sum,
        )
    }

    fn sum(&mut self, depth: usize) -> Option<SpannedTerm> {
        self.level(depth, &[("+", Op::Add), ("-", Op::Sub)], Self::product)
    }

    fn product(&mut self, depth: usize) -> Option<SpannedTerm> {
        self.level(depth, &[("*", Op::Mul), ("/", Op::Div)], Self::unary)
    }

    fn level(
        &mut self,
        depth: usize,
        ops: &[(&str, Op)],
        next: fn(&mut Self, usize) -> Option<SpannedTerm>,
    ) -> Option<SpannedTerm> {
        let start = self.at;
        let mut left = next(self, depth)?;
        loop {
            let mark = self.at;
            let mut matched = None;
            for (text, op) in ops {
                if self.eat(text) {
                    matched = Some(*op);
                    break;
                }
            }
            let Some(op) = matched else {
                self.at = mark;
                break;
            };
            let right = next(self, depth)?;
            if depth + 1 > MAX_DEPTH {
                return None;
            }
            left = SpannedTerm {
                term: Term::App {
                    op,
                    args: vec![left, right],
                },
                span: self.span(start),
            };
        }
        Some(left)
    }

    fn unary(&mut self, depth: usize) -> Option<SpannedTerm> {
        self.skip_space();
        let start = self.at;
        if self.eat("!") {
            let inner = self.unary(depth + 1)?;
            return Some(SpannedTerm {
                term: Term::App {
                    op: Op::Not,
                    args: vec![inner],
                },
                span: self.span(start),
            });
        }
        if self.eat("-") {
            let inner = self.unary(depth + 1)?;
            return Some(SpannedTerm {
                term: Term::App {
                    op: Op::Sub,
                    args: vec![
                        SpannedTerm {
                            term: Term::Lit(Lit::Int(0)),
                            span: self.span(start),
                        },
                        inner,
                    ],
                },
                span: self.span(start),
            });
        }
        self.atom(depth)
    }

    fn atom(&mut self, depth: usize) -> Option<SpannedTerm> {
        self.skip_space();
        let start = self.at;
        if self.eat("(") {
            let inner = self.or(depth + 1)?;
            if !self.eat(")") {
                return None;
            }
            return Some(SpannedTerm {
                term: inner.term,
                span: self.span(start),
            });
        }
        if let Some(lit) = self.literal() {
            return Some(SpannedTerm {
                term: Term::Lit(lit),
                span: self.span(start),
            });
        }
        let name_start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        {
            self.at += 1;
        }
        if self.at == name_start {
            return None;
        }
        let name: String = self.chars[name_start..self.at].iter().collect();
        if matches!(name.as_str(), "true" | "false") {
            return Some(SpannedTerm {
                term: Term::Lit(Lit::Bool(name == "true")),
                span: self.span(start),
            });
        }
        if !self.eat(".") {
            return Some(SpannedTerm {
                term: Term::Var(name),
                span: self.span(start),
            });
        }
        let method_start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        {
            self.at += 1;
        }
        let method: String = self.chars[method_start..self.at].iter().collect();
        let op = match method.as_str() {
            "ends_with" => Op::EndsWith,
            "starts_with" => Op::StartsWith,
            "contains" => Op::Contains,
            "is_empty" => Op::IsEmpty,
            _ => return None,
        };
        if !self.eat("(") {
            return None;
        }
        let mut args = vec![SpannedTerm {
            term: Term::Var(name),
            span: TermSpan {
                start,
                end: method_start - 1,
            },
        }];
        if op != Op::IsEmpty {
            args.push(self.atom(depth + 1)?);
        }
        if !self.eat(")") {
            return None;
        }
        if depth + 1 > MAX_DEPTH || args.len() != op.arity() {
            return None;
        }
        Some(SpannedTerm {
            term: Term::App { op, args },
            span: self.span(start),
        })
    }

    fn literal(&mut self) -> Option<Lit> {
        self.skip_space();
        let start = self.at;
        let ch = *self.chars.get(self.at)?;
        if ch == '"' || ch == '\'' {
            self.at += 1;
            let inner = self.at;
            while self.chars.get(self.at).is_some_and(|next| *next != ch) {
                self.at += 1;
            }
            if self.chars.get(self.at) != Some(&ch) {
                return None;
            }
            let text: String = self.chars[inner..self.at].iter().collect();
            self.at += 1;
            if ch == '"' {
                return Some(Lit::Str(text));
            }
            let mut chars = text.chars();
            let value = chars.next()?;
            return chars.next().is_none().then_some(Lit::Char(value));
        }
        if ch.is_ascii_digit() {
            while self
                .chars
                .get(self.at)
                .is_some_and(|next| next.is_ascii_digit())
            {
                self.at += 1;
            }
            let text: String = self.chars[start..self.at].iter().collect();
            return text.parse::<i64>().ok().map(Lit::Int);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_predicate_round_trips_and_emits_two_languages() {
        let text = "subject.ends_with('s') && !subject.ends_with(\"ss\")";
        let term = SpannedTerm::parse(text).expect("parse");
        assert_eq!(term.slot(), Some("subject"));
        assert_eq!(term.emit_rust(), text);
        assert_eq!(
            term.emit_go(),
            "strings.HasSuffix(subject, \"s\") && !strings.HasSuffix(subject, \"ss\")"
        );
        assert_eq!(term.atoms().len(), 2);
        assert!(term.span.end > term.span.start);
    }

    #[test]
    fn arithmetic_and_comparison_are_one_grammar() {
        let term = SpannedTerm::parse("a + b * 2 > c").expect("parse");
        // Commutative operands are canonicalised: `b * 2` -> `2 * b`.
        assert_eq!(term.emit_rust(), "a + 2 * b > c");
        assert_eq!(term.emit_go(), "a + 2 * b > c");
        // Precedence adds parentheses only where they are needed.
        let term = SpannedTerm::parse("(a + b) * 2").expect("parse");
        // A literal moves to the left of a commutative operator, and the
        // parenthesised sum keeps its parentheses under the product.
        assert_eq!(term.emit_rust(), "2 * (a + b)");
        assert_eq!(term.emit_go(), "2 * (a + b)");
    }

    #[test]
    fn a_commutative_reordering_is_the_same_term() {
        assert!(SpannedTerm::same_term("eaten * 10", "10 * eaten"));
        assert!(SpannedTerm::same_term("a + b", "b + a"));
        assert!(!SpannedTerm::same_term("a - b", "b - a"));
        assert!(!SpannedTerm::same_term("a * b", "a + b"));
    }

    #[test]
    fn the_closed_table_refuses_everything_else() {
        for text in [
            "subject.ends_with(|c| c == 's')",
            "free(subject)",
            "a.ends_with()",
            "x?",
            "&x",
            "{ x }",
        ] {
            assert!(SpannedTerm::parse(text).is_none(), "{text}");
        }
        // A mixed boolean is a legal term; whether it is a *string predicate*
        // is the law's decision, not the grammar's.
        assert!(SpannedTerm::parse("a.starts_with('x') && 1 < 2").is_some());
    }
}
