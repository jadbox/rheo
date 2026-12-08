//! S3.2: the boolean rule schemas the Reference states as equivalences.
//!
//! A line `a != b` is the same as `!(a == b)` states a rule schema, not a
//! claim about an entity. The schema is probed over the four boolean
//! assignments; it is admitted only when every case agrees. The probe is a
//! boolean-algebra test, not a second execution model: it evaluates two
//! expressions over two variables.

/// One equivalence the text states, with its citation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equivalence {
    pub left: String,
    pub right: String,
    pub span: String,
}

/// The probe's verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Live { cases: usize },
    Refuted { witness: String },
    Unknown { reason: String },
}

/// The equivalences a document states: a line with the cue `is the same as`
/// and two backticked expressions. A wrapped statement is a named gap.
pub fn equivalences(label: &str, text: &str) -> Vec<Equivalence> {
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if !line.to_lowercase().contains(" is the same as ") {
            continue;
        }
        let spans: Vec<&str> = line.split('`').skip(1).step_by(2).collect();
        let (Some(left), Some(right)) = (spans.first(), spans.get(1)) else {
            continue;
        };
        if left.trim().is_empty() || right.trim().is_empty() {
            continue;
        }
        out.push(Equivalence {
            left: left.trim().to_string(),
            right: right.trim().to_string(),
            span: format!("{label}:{}", index + 1),
        });
    }
    out
}

/// A conditional rule schema the text states: `If C, then S`. The antecedent
/// is a type/property statement with no term model here, so the schema is
/// extracted and left unprobed; it is not an evaluation and not a claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conditional {
    pub condition: String,
    pub conclusion: String,
    pub span: String,
    /// The pack terms the condition's backticked names resolve to. Empty when
    /// no pack declares them: the antecedent has no term model, not a guess.
    pub terms: Vec<String>,
}

/// The conditionals a document states on one line. A wrapped `If …, then …`
/// is a named gap; the cue and the comma are both required.
pub fn conditionals(
    label: &str,
    text: &str,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
) -> Vec<Conditional> {
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let lower = line.to_lowercase();
        let Some(if_at) = lower.find("if ") else {
            continue;
        };
        let Some(then_at) = lower[if_at..].find(", then ") else {
            continue;
        };
        let condition = line[if_at + 3..if_at + then_at].trim();
        let rest = &line[if_at + then_at + ", then ".len()..];
        let conclusion = rest.trim().trim_end_matches('.').trim();
        if condition.is_empty() || conclusion.is_empty() {
            continue;
        }
        let mut terms = Vec::new();
        if let Some(pack) = pack {
            for name in condition.split('`').skip(1).step_by(2) {
                if let Some(term) = pack.resolve(name)
                    && !terms.contains(&term)
                {
                    terms.push(term);
                }
            }
        }
        out.push(Conditional {
            condition: condition.to_string(),
            conclusion: conclusion.to_string(),
            span: format!("{label}:{}", index + 1),
            terms,
        });
    }
    out
}

/// Probe an equivalence over `a, b in {true, false}`. A parse failure is
/// `Unknown`, never a pass; a mismatch names the first witness.
pub fn probe(schema: &Equivalence) -> Verdict {
    let mut cases = 0usize;
    for (a, b) in [(true, true), (true, false), (false, true), (false, false)] {
        let left = match boolean(&schema.left, a, b) {
            Ok(value) => value,
            Err(reason) => return Verdict::Unknown { reason },
        };
        let right = match boolean(&schema.right, a, b) {
            Ok(value) => value,
            Err(reason) => return Verdict::Unknown { reason },
        };
        if left != right {
            return Verdict::Refuted {
                witness: format!(
                    "a={a} b={b}: `{}` is {left}, `{}` is {right}",
                    schema.left, schema.right
                ),
            };
        }
        cases += 1;
    }
    Verdict::Live { cases }
}

/// Evaluate one boolean expression over `a` and `b`. The grammar is the
/// Reference's own: `!`, comparisons, `&`, `^`, `|`, `&&`, `||`, and
/// parentheses. `bool` is ordered (`false < true`), so `a >= b` is evaluated
/// as the ordering the text names.
pub fn boolean(text: &str, a: bool, b: bool) -> Result<bool, String> {
    let tokens = lex(text)?;
    let mut parser = Parser {
        tokens,
        at: 0,
        a,
        b,
    };
    let value = parser.or()?;
    if parser.at != parser.tokens.len() {
        return Err(format!("trailing tokens in `{text}`"));
    }
    Ok(value)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Value(bool),
    Name(char),
    Op(&'static str),
    Open,
    Close,
}

fn lex(text: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' => {}
            'a' | 'b' => out.push(Token::Name(ch)),
            't' if text[..].contains("true") => {
                for expected in "rue".chars() {
                    if chars.next() != Some(expected) {
                        return Err(format!("bad literal in `{text}`"));
                    }
                }
                out.push(Token::Value(true));
            }
            'f' => {
                for expected in "alse".chars() {
                    if chars.next() != Some(expected) {
                        return Err(format!("bad literal in `{text}`"));
                    }
                }
                out.push(Token::Value(false));
            }
            '(' => out.push(Token::Open),
            ')' => out.push(Token::Close),
            '!' | '=' | '<' | '>' | '&' | '|' | '^' => {
                let pair = match (ch, chars.peek().copied()) {
                    ('=', Some('=')) => "==",
                    ('!', Some('=')) => "!=",
                    ('<', Some('=')) => "<=",
                    ('>', Some('=')) => ">=",
                    ('&', Some('&')) => "&&",
                    ('|', Some('|')) => "||",
                    ('&', _) => "&",
                    ('|', _) => "|",
                    ('^', _) => "^",
                    ('!', _) => "!",
                    ('<', _) => "<",
                    ('>', _) => ">",
                    _ => return Err(format!("unsupported character `{ch}`")),
                };
                if pair.len() == 2 {
                    chars.next();
                }
                out.push(Token::Op(pair));
            }
            other => return Err(format!("unsupported character `{other}`")),
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    a: bool,
    b: bool,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    fn eat(&mut self, token: &Token) -> bool {
        if self.peek() == Some(token) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn or(&mut self) -> Result<bool, String> {
        let mut value = self.and()?;
        while self.eat(&Token::Op("||")) {
            value = value || self.and()?;
        }
        Ok(value)
    }

    fn and(&mut self) -> Result<bool, String> {
        let mut value = self.bitor()?;
        while self.eat(&Token::Op("&&")) {
            value = value && self.bitor()?;
        }
        Ok(value)
    }

    fn bitor(&mut self) -> Result<bool, String> {
        let mut value = self.bitxor()?;
        while self.eat(&Token::Op("|")) {
            value |= self.bitxor()?;
        }
        Ok(value)
    }

    fn bitxor(&mut self) -> Result<bool, String> {
        let mut value = self.bitand()?;
        while self.eat(&Token::Op("^")) {
            value ^= self.bitand()?;
        }
        Ok(value)
    }

    fn bitand(&mut self) -> Result<bool, String> {
        let mut value = self.compare()?;
        while self.eat(&Token::Op("&")) {
            value &= self.compare()?;
        }
        Ok(value)
    }

    fn compare(&mut self) -> Result<bool, String> {
        let mut value = self.unary()?;
        loop {
            let Some(Token::Op(op)) = self.peek().cloned() else {
                return Ok(value);
            };
            if !matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                return Ok(value);
            }
            self.at += 1;
            let right = self.unary()?;
            value = match op {
                "==" => value == right,
                "!=" => value != right,
                "<" => !value && right,
                "<=" => !value || right,
                ">" => value && !right,
                _ => value || !right,
            };
        }
    }

    fn unary(&mut self) -> Result<bool, String> {
        if self.eat(&Token::Op("!")) {
            return Ok(!self.unary()?);
        }
        match self.peek().cloned() {
            Some(Token::Value(value)) => {
                self.at += 1;
                Ok(value)
            }
            Some(Token::Name('a')) => {
                self.at += 1;
                Ok(self.a)
            }
            Some(Token::Name('b')) => {
                self.at += 1;
                Ok(self.b)
            }
            Some(Token::Open) => {
                self.at += 1;
                let value = self.or()?;
                if !self.eat(&Token::Close) {
                    return Err("unclosed parenthesis".to_string());
                }
                Ok(value)
            }
            other => Err(format!("unexpected token {other:?}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema(left: &str, right: &str) -> Equivalence {
        Equivalence {
            left: left.to_string(),
            right: right.to_string(),
            span: "test:1".to_string(),
        }
    }

    #[test]
    fn a_boolean_equivalence_is_probed_over_four_cases() {
        assert_eq!(
            probe(&schema("a != b", "!(a == b)")),
            Verdict::Live { cases: 4 }
        );
        assert_eq!(
            probe(&schema("a >= b", "a == b | a > b")),
            Verdict::Live { cases: 4 }
        );
        assert_eq!(
            probe(&schema("a < b", "a >= b")),
            Verdict::Refuted {
                witness: "a=true b=true: `a < b` is false, `a >= b` is true".to_string()
            }
        );
    }

    #[test]
    fn a_malformed_expression_is_unknown_not_a_pass() {
        assert!(matches!(
            probe(&schema("a = b", "a")),
            Verdict::Unknown { .. }
        ));
    }

    #[test]
    fn the_cue_and_two_code_spans_are_both_required() {
        let text =
            "* `a != b` is the same as `!(a == b)`\nA plain sentence.\n* `a` is the same as\n";
        assert_eq!(
            equivalences("bool.md", text),
            vec![Equivalence {
                left: "a != b".to_string(),
                right: "!(a == b)".to_string(),
                span: "bool.md:1".to_string(),
            }]
        );
    }
}
