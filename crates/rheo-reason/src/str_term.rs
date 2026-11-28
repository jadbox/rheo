//! A closed term for string predicates.
//!
//! One term has two projections: Rust and Go. The `Spec` carries the Rust
//! rendering, but the term is what is parsed and what another adapter emits
//! from, so a new language is an emitter, not a second parser.
//!
//! The grammar is deliberately tiny:
//!
//! ```text
//! or    := and ( "||" and )*
//! and   := unary ( "&&" unary )*
//! unary := "!" unary | "(" or ")" | atom
//! atom  := <slot> "." <method> "(" <literal>? ")"
//! ```
//!
//! `<method>` is one of `ends_with`, `starts_with`, `contains` (string or
//! char literal) or `is_empty` (no argument). Anything else refuses: a
//! closure, a free call, a path, a comparison. Provenance is the enclosing
//! `Effect`'s span; the term itself carries no byte span yet.

use std::fmt;

/// A ground literal an atom may take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lit {
    Str(String),
    Char(char),
}

impl Lit {
    fn rust(&self) -> String {
        match self {
            Lit::Str(text) => format!("\"{text}\""),
            Lit::Char(ch) => format!("'{ch}'"),
        }
    }

    fn go(&self) -> String {
        match self {
            Lit::Str(text) => format!("\"{text}\""),
            Lit::Char(ch) => format!("\"{ch}\""),
        }
    }
}

/// The closed atom vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrOp {
    EndsWith,
    StartsWith,
    Contains,
    IsEmpty,
}

impl StrOp {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "ends_with" => Some(StrOp::EndsWith),
            "starts_with" => Some(StrOp::StartsWith),
            "contains" => Some(StrOp::Contains),
            "is_empty" => Some(StrOp::IsEmpty),
            _ => None,
        }
    }

    fn go(self) -> &'static str {
        match self {
            StrOp::EndsWith => "strings.HasSuffix",
            StrOp::StartsWith => "strings.HasPrefix",
            StrOp::Contains => "strings.Contains",
            StrOp::IsEmpty => "",
        }
    }
}

/// A closed boolean term over string atoms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrPred {
    Atom {
        slot: String,
        op: StrOp,
        arg: Option<Lit>,
    },
    Not(Box<StrPred>),
    And(Box<StrPred>, Box<StrPred>),
    Or(Box<StrPred>, Box<StrPred>),
}

impl StrPred {
    /// The single slot the term reads, or `None` when atoms disagree.
    pub fn slot(&self) -> Option<&str> {
        match self {
            StrPred::Atom { slot, .. } => Some(slot),
            StrPred::Not(inner) => inner.slot(),
            StrPred::And(left, right) | StrPred::Or(left, right) => {
                let left = left.slot()?;
                (right.slot()? == left).then_some(left)
            }
        }
    }

    /// Parse the closed grammar. Whitespace is insignificant.
    pub fn parse(text: &str) -> Option<StrPred> {
        let mut parser = Parser {
            chars: text.chars().collect(),
            at: 0,
        };
        let pred = parser.or()?;
        parser.skip_space();
        (parser.at == parser.chars.len()).then_some(pred)
    }

    /// Split a term into its atoms in source order.
    pub fn atoms(&self) -> Vec<&StrPred> {
        let mut out = Vec::new();
        self.collect_atoms(&mut out);
        out
    }

    fn collect_atoms<'a>(&'a self, out: &mut Vec<&'a StrPred>) {
        match self {
            StrPred::Atom { .. } => out.push(self),
            StrPred::Not(inner) => inner.collect_atoms(out),
            StrPred::And(left, right) | StrPred::Or(left, right) => {
                left.collect_atoms(out);
                right.collect_atoms(out);
            }
        }
    }

    /// The Rust projection. Parentheses are emitted only where precedence
    /// needs them, so a well-formed surface term round-trips byte for byte.
    pub fn emit_rust(&self) -> String {
        self.rust(0)
    }

    fn rust(&self, level: u8) -> String {
        match self {
            StrPred::Atom { slot, op, arg } => match (op, arg) {
                (StrOp::IsEmpty, None) => format!("{slot}.is_empty()"),
                (op, Some(arg)) => match op {
                    StrOp::EndsWith => format!("{slot}.ends_with({})", arg.rust()),
                    StrOp::StartsWith => format!("{slot}.starts_with({})", arg.rust()),
                    StrOp::Contains => format!("{slot}.contains({})", arg.rust()),
                    StrOp::IsEmpty => format!("{slot}.is_empty()"),
                },
                (_, None) => format!("{slot}.is_empty()"),
            },
            StrPred::Not(inner) => {
                let text = format!("!{}", inner.rust(2));
                if level > 2 { format!("({text})") } else { text }
            }
            StrPred::And(left, right) => {
                let text = format!("{} && {}", left.rust(1), right.rust(1));
                if level > 1 { format!("({text})") } else { text }
            }
            StrPred::Or(left, right) => {
                let text = format!("{} || {}", left.rust(0), right.rust(0));
                if level > 0 { format!("({text})") } else { text }
            }
        }
    }

    /// The Go projection of the same term. No `Spec` changes.
    pub fn emit_go(&self) -> String {
        self.go(0)
    }

    fn go(&self, level: u8) -> String {
        match self {
            StrPred::Atom { slot, op, arg } => match (op, arg) {
                (StrOp::IsEmpty, _) => format!("len({slot}) == 0"),
                (op, Some(arg)) => format!("{}({slot}, {})", op.go(), arg.go()),
                (_, None) => format!("len({slot}) == 0"),
            },
            StrPred::Not(inner) => {
                let text = format!("!{}", inner.go(2));
                if level > 2 { format!("({text})") } else { text }
            }
            StrPred::And(left, right) => {
                let text = format!("{} && {}", left.go(1), right.go(1));
                if level > 1 { format!("({text})") } else { text }
            }
            StrPred::Or(left, right) => {
                let text = format!("{} || {}", left.go(0), right.go(0));
                if level > 0 { format!("({text})") } else { text }
            }
        }
    }
}

impl fmt::Display for StrPred {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.emit_rust())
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

    fn or(&mut self) -> Option<StrPred> {
        let mut left = self.and()?;
        while self.eat("||") {
            let right = self.and()?;
            left = StrPred::Or(Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn and(&mut self) -> Option<StrPred> {
        let mut left = self.unary()?;
        while self.eat("&&") {
            let right = self.unary()?;
            left = StrPred::And(Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn unary(&mut self) -> Option<StrPred> {
        self.skip_space();
        if self.eat("!") {
            return Some(StrPred::Not(Box::new(self.unary()?)));
        }
        if self.eat("(") {
            let inner = self.or()?;
            if !self.eat(")") {
                return None;
            }
            return Some(inner);
        }
        self.atom()
    }

    fn atom(&mut self) -> Option<StrPred> {
        self.skip_space();
        let start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        {
            self.at += 1;
        }
        if self.at == start {
            return None;
        }
        let slot: String = self.chars[start..self.at].iter().collect();
        if !self.eat(".") {
            return None;
        }
        let method_start = self.at;
        while self
            .chars
            .get(self.at)
            .is_some_and(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        {
            self.at += 1;
        }
        if self.at == method_start {
            return None;
        }
        let method: String = self.chars[method_start..self.at].iter().collect();
        let op = StrOp::parse(&method)?;
        if !self.eat("(") {
            return None;
        }
        self.skip_space();
        let arg = if op == StrOp::IsEmpty {
            None
        } else {
            Some(self.literal()?)
        };
        self.skip_space();
        if !self.eat(")") {
            return None;
        }
        Some(StrPred::Atom { slot, op, arg })
    }

    fn literal(&mut self) -> Option<Lit> {
        self.skip_space();
        let quote = *self.chars.get(self.at)?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        self.at += 1;
        let start = self.at;
        while self.chars.get(self.at).is_some_and(|ch| *ch != quote) {
            self.at += 1;
        }
        if self.chars.get(self.at) != Some(&quote) {
            return None;
        }
        let text: String = self.chars[start..self.at].iter().collect();
        self.at += 1;
        if quote == '"' {
            Some(Lit::Str(text))
        } else {
            let mut chars = text.chars();
            let ch = chars.next()?;
            chars.next().is_none().then_some(Lit::Char(ch))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_predicate_round_trips_and_emits_two_languages() {
        let text = "subject.ends_with('s') && !subject.ends_with(\"ss\")";
        let pred = StrPred::parse(text).expect("parse");
        assert_eq!(pred.slot(), Some("subject"));
        assert_eq!(pred.emit_rust(), text);
        assert_eq!(
            pred.emit_go(),
            "strings.HasSuffix(subject, \"s\") && !strings.HasSuffix(subject, \"ss\")"
        );
        assert_eq!(pred.atoms().len(), 2);
    }

    #[test]
    fn precedence_and_is_empty_are_closed() {
        let pred = StrPred::parse("a.is_empty() || (b.starts_with(\"x\") && !c.contains('y'))")
            .expect("parse");
        assert_eq!(pred.slot(), None, "three slots are not one parameter");
        // `&&` binds tighter than `||`, so the redundant surface parentheses
        // are canonicalised away; the term is the meaning, not the keystrokes.
        assert_eq!(
            pred.emit_go(),
            "len(a) == 0 || strings.HasPrefix(b, \"x\") && !strings.Contains(c, \"y\")"
        );
        assert_eq!(
            pred.emit_rust(),
            "a.is_empty() || b.starts_with(\"x\") && !c.contains('y')"
        );
    }

    #[test]
    fn a_closure_or_a_free_call_refuses() {
        assert!(StrPred::parse("subject.ends_with(|c| c == 's')").is_none());
        assert!(StrPred::parse("free(subject)").is_none());
        assert!(StrPred::parse("a.starts_with('x') && 1 < 2").is_none());
        assert!(StrPred::parse("a.ends_with()").is_none());
    }
}
