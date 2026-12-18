//! The line-law token stream: one adapter-lexed view of a source line.
//!
//! The laws read tokens, not bytes. The kind set is closed and small; an
//! adapter supplies only the spelling (comment markers, a template delimiter,
//! an f-string prefix, a declaration assignment). `DeclAssign` and `Assign`
//! are distinct (Go `:=` versus `=`), and an interpolation is paired tokens
//! with an expression, a spec, and a debug spelling. A quoted literal is
//! `Literal`; no law looks inside it for a name.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    Rust,
    Ts,
    Python,
    Go,
}

/// The syntax differences the line lexer needs, as data. A new language in
/// this lexer is one row here, not another conditional through the loop.
#[derive(Clone, Copy, Debug)]
pub struct SyntaxSpec {
    pub slash_comments: bool,
    pub hash_comments: bool,
    pub block_comments: bool,
    pub raw_strings: bool,
    pub regex_literals: bool,
    pub fstrings: bool,
    pub templates: bool,
    pub go_backticks: bool,
    pub dollar_idents: bool,
    pub rust_lifetimes: bool,
    pub literal_prefix: LiteralPrefix,
}

#[derive(Clone, Copy, Debug)]
pub enum LiteralPrefix {
    None,
    Rust,
    Python,
}

impl Language {
    /// The line lexer's syntax row for this language.
    pub const fn syntax(self) -> SyntaxSpec {
        match self {
            Self::Rust => SyntaxSpec {
                slash_comments: true,
                hash_comments: false,
                block_comments: true,
                raw_strings: true,
                regex_literals: false,
                fstrings: false,
                templates: false,
                go_backticks: false,
                dollar_idents: false,
                rust_lifetimes: true,
                literal_prefix: LiteralPrefix::Rust,
            },
            Self::Ts => SyntaxSpec {
                slash_comments: true,
                hash_comments: false,
                block_comments: true,
                raw_strings: false,
                regex_literals: true,
                fstrings: false,
                templates: true,
                go_backticks: false,
                dollar_idents: true,
                rust_lifetimes: false,
                literal_prefix: LiteralPrefix::None,
            },
            Self::Python => SyntaxSpec {
                slash_comments: false,
                hash_comments: true,
                block_comments: false,
                raw_strings: false,
                regex_literals: false,
                fstrings: true,
                templates: false,
                go_backticks: false,
                dollar_idents: false,
                rust_lifetimes: false,
                literal_prefix: LiteralPrefix::Python,
            },
            Self::Go => SyntaxSpec {
                slash_comments: true,
                hash_comments: false,
                block_comments: true,
                raw_strings: false,
                regex_literals: false,
                fstrings: false,
                templates: false,
                go_backticks: true,
                dollar_idents: false,
                rust_lifetimes: false,
                literal_prefix: LiteralPrefix::None,
            },
        }
    }

    /// Only Rust returns a bare tail expression; TypeScript, Python, and Go
    /// require an explicit `return`.
    /// Returns `true` when `self` is `Language::Rust`.
    pub fn implicit_tail(self) -> bool {
        matches!(self, Language::Rust)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TokenKind {
    Ident,
    DeclKw,
    ReturnKw,
    DeclAssign,
    Assign,
    /// `+=`, `-=`, `<<=`, …: a write of a computed value, not a declaration
    /// and not a plain assignment (AGENTS 16).
    CompoundAssign,
    Op,
    Literal,
    Comment,
    Delim,
    Terminator,
    InterpOpen,
    InterpClose,
    InterpSpec,
    InterpDebug,
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
}

/// The bytes a law may read as code. A literal, comment, interpolation
/// delimiter, format spec, and debug spelling are data; the expression inside
/// an interpolation is code.
pub fn mask(language: Language, text: &str) -> Vec<bool> {
    let mut mask = vec![true; text.len()];
    for token in lex(language, text) {
        if matches!(
            token.kind,
            TokenKind::Literal
                | TokenKind::Comment
                | TokenKind::InterpOpen
                | TokenKind::InterpClose
                | TokenKind::InterpSpec
                | TokenKind::InterpDebug
        ) {
            for slot in mask.iter_mut().take(token.end).skip(token.start) {
                *slot = false;
            }
        }
    }
    mask
}

pub fn rust_mask(text: &str) -> Vec<bool> {
    mask(Language::Rust, text)
}
pub fn ts_mask(text: &str) -> Vec<bool> {
    mask(Language::Ts, text)
}
pub fn py_mask(text: &str) -> Vec<bool> {
    mask(Language::Python, text)
}
pub fn go_mask(text: &str) -> Vec<bool> {
    mask(Language::Go, text)
}

pub fn lex(language: Language, text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    lex_into(language, text, 0, &mut out);
    out
}

fn push(out: &mut Vec<Token>, kind: TokenKind, start: usize, end: usize) {
    if end > start {
        out.push(Token { kind, start, end });
    }
}

fn lex_into(language: Language, text: &str, base: usize, out: &mut Vec<Token>) {
    let syntax = language.syntax();
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        let ch = bytes[at];
        if ch.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        // comments
        if syntax.slash_comments && ch == b'/' && bytes.get(at + 1) == Some(&b'/') {
            let start = at;
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
            push(out, TokenKind::Comment, base + start, base + at);
            continue;
        }
        if syntax.hash_comments && ch == b'#' {
            let start = at;
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
            push(out, TokenKind::Comment, base + start, base + at);
            continue;
        }
        if syntax.block_comments && ch == b'/' && bytes.get(at + 1) == Some(&b'*') {
            let start = at;
            at += 2;
            while at + 1 < bytes.len() && !(bytes[at] == b'*' && bytes[at + 1] == b'/') {
                at += 1;
            }
            at = (at + 2).min(bytes.len());
            push(out, TokenKind::Comment, base + start, base + at);
            continue;
        }
        // Rust raw strings: `r"…"`, `r#"…"#`, `br"…"`, `cr"…"`.
        if syntax.raw_strings
            && let Some(end) = crate::code_source::raw_string_end(bytes, at)
        {
            push(out, TokenKind::Literal, base + at, base + end);
            at = end;
            continue;
        }
        // A string's prefix (`b`, `c`, `r`, `u`) is part of the literal, not a
        // name: `bar(b"x")` must not become `bar(1"x")`.
        if let Some(prefix) = literal_prefix(syntax, bytes, at) {
            push(out, TokenKind::Literal, base + at, base + at + prefix);
            at = lex_string(bytes, at + prefix, base, out);
            continue;
        }
        // A TypeScript regex literal is data; a `//` inside it is not a
        // comment.
        if syntax.regex_literals
            && ch == b'/'
            && crate::code_source::regex_start(text, at)
            && let Some(end) = crate::code_source::regex_end(bytes, at)
        {
            push(out, TokenKind::Literal, base + at, base + end);
            at = end;
            continue;
        }
        // strings and interpolated strings
        if syntax.fstrings && fstring_start(bytes, at).is_some() {
            at = lex_fstring(bytes, at, base, out);
            continue;
        }
        if ch == b'"' || ch == b'\'' {
            // A Rust lifetime (`'a`, `'static`) is a quote plus a name, not a
            // char literal. A real char literal is `'x'` or `'\n'`.
            if ch == b'\''
                && syntax.rust_lifetimes
                && !crate::code_source::opens_single_quote(text, at)
            {
                push(out, TokenKind::Op, base + at, base + at + 1);
                at += 1;
                continue;
            }
            at = lex_string(bytes, at, base, out);
            continue;
        }
        if syntax.templates && ch == b'`' {
            at = lex_template(bytes, at, base, out);
            continue;
        }
        if syntax.go_backticks && ch == b'`' {
            let start = at;
            at += 1;
            while at < bytes.len() && bytes[at] != b'`' {
                at += 1;
            }
            if at < bytes.len() {
                at += 1;
            }
            push(out, TokenKind::Literal, base + start, base + at);
            continue;
        }
        // identifiers and keywords
        if ch.is_ascii_alphabetic() || ch == b'_' || (syntax.dollar_idents && ch == b'$') {
            let start = at;
            while at < bytes.len() {
                let c = bytes[at];
                if c.is_ascii_alphanumeric() || c == b'_' || (syntax.dollar_idents && c == b'$')
                {
                    at += 1;
                } else {
                    break;
                }
            }
            // A Unicode letter continues the name: `xé` is one token, not
            // `x` followed by a stray byte.
            while let Some(next) = text.get(at..).and_then(|rest| rest.chars().next()) {
                if next.is_alphabetic() || next.is_numeric() {
                    at += next.len_utf8();
                } else {
                    break;
                }
            }
            let word = &text[start..at];
            let kind = match word {
                "let" | "const" | "var" => TokenKind::DeclKw,
                "return" => TokenKind::ReturnKw,
                _ => TokenKind::Ident,
            };
            push(out, kind, base + start, base + at);
            continue;
        }
        // numbers
        if ch.is_ascii_digit() {
            let start = at;
            let mut dot = false;
            while at < bytes.len() {
                let c = bytes[at];
                if c.is_ascii_alphanumeric() || c == b'_' {
                    at += 1;
                    continue;
                }
                // A `.` is a decimal point only before a digit. `0..dims` is
                // a range and `1.max(2)` is a method: a bare dot ends the
                // number, so the identifier is its own token and a later read
                // of it is seen.
                if c == b'.' && !dot && bytes.get(at + 1).is_some_and(|next| next.is_ascii_digit())
                {
                    dot = true;
                    at += 1;
                    continue;
                }
                break;
            }
            push(out, TokenKind::Literal, base + start, base + at);
            continue;
        }
        // One longest-match operator run. `=` alone is an assignment; a run
        // that ends in `=` (other than `==`, `!=`, `<=`, `>=`, `=>`) is a
        // compound write; `:=` is a declaration. Testing only the next byte
        // would read the `=` of `==` or `+=` as an `Assign` (AGENTS 16).
        if text.is_char_boundary(at)
            && let Some(op) = operator_at(&text[at..])
        {
            let kind = match op {
                ":=" => TokenKind::DeclAssign,
                "=" => TokenKind::Assign,
                "==" | "===" | "!=" | "!==" | "<=" | ">=" | "=>" => TokenKind::Op,
                _ if op.ends_with('=') => TokenKind::CompoundAssign,
                _ => TokenKind::Op,
            };
            push(out, kind, base + at, base + at + op.len());
            at += op.len();
            continue;
        }
        if ch == b';' {
            push(out, TokenKind::Terminator, base + at, base + at + 1);
            at += 1;
            continue;
        }
        if matches!(ch, b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b':') {
            push(out, TokenKind::Delim, base + at, base + at + 1);
            at += 1;
            continue;
        }
        // A non-ASCII character is one token, not one byte: the span must
        // stay on a character boundary for every consumer's slice.
        let next = text.get(at..).and_then(|rest| rest.chars().next());
        let width = next.map(char::len_utf8).unwrap_or(1);
        let kind = if next.is_some_and(|ch| ch.is_alphabetic() || ch == '_') {
            TokenKind::Ident
        } else {
            TokenKind::Op
        };
        push(out, kind, base + at, base + at + width);
        at += width;
    }
}

/// The longest operator at the start of `text`, if any. Longest first, so
/// `>>=` is not read as `>>` then `=`.
fn operator_at(text: &str) -> Option<&'static str> {
    const OPERATORS: &[&str] = &[
        ">>>=", "===", "!==", "<<=", ">>=", "**=", "&&=", "||=", "??=", ">>>", "==", "!=", "<=",
        ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", ":=", "<<", ">>", "=>", "->", "&&",
        "||", "++", "--", "??", "?.", "::", "**", "..", "=",
    ];
    OPERATORS.iter().find(|op| text.starts_with(**op)).copied()
}

/// A string prefix immediately before its quote: Rust `b`/`c`, Python
/// `b`/`r`/`u` and `br`/`rb`. The prefix is part of the literal.
fn literal_prefix(syntax: SyntaxSpec, bytes: &[u8], at: usize) -> Option<usize> {
    let first = *bytes.get(at)?;
    let prefix = match syntax.literal_prefix {
        LiteralPrefix::Rust if matches!(first, b'b' | b'c') => 1,
        LiteralPrefix::Python if matches!(first, b'b' | b'r' | b'u' | b'B' | b'R' | b'U') => {
            if matches!(bytes.get(at + 1), Some(b'r' | b'R' | b'b' | b'B'))
                && matches!(first, b'b' | b'B')
            {
                2
            } else {
                1
            }
        }
        _ => return None,
    };
    if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_') {
        return None;
    }
    matches!(bytes.get(at + prefix), Some(b'"' | b'\'')).then_some(prefix)
}

fn lex_string(bytes: &[u8], start: usize, base: usize, out: &mut Vec<Token>) -> usize {
    let quote = bytes[start];
    let mut at = start + 1;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 2;
            continue;
        }
        if bytes[at] == quote {
            at += 1;
            break;
        }
        at += 1;
    }
    let end = at.min(bytes.len());
    push(out, TokenKind::Literal, base + start, base + end);
    end
}

/// The f-string prefix at `at`: `f`, `F`, `rf`, `fr` in either case, immediately
/// before a quote. A longer identifier is not a prefix.
fn fstring_start(bytes: &[u8], at: usize) -> Option<usize> {
    let first = *bytes.get(at)?;
    let prefix = if matches!(first, b'f' | b'F') && matches!(bytes.get(at + 1), Some(b'r' | b'R')) {
        2
    } else if matches!(first, b'f' | b'F') {
        1
    } else if matches!(first, b'r' | b'R') && matches!(bytes.get(at + 1), Some(b'f' | b'F')) {
        2
    } else {
        return None;
    };
    if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_') {
        return None;
    }
    let quote = *bytes.get(at + prefix)?;
    matches!(quote, b'"' | b'\'').then_some(prefix)
}

fn lex_fstring(bytes: &[u8], start: usize, base: usize, out: &mut Vec<Token>) -> usize {
    let prefix = fstring_start(bytes, start).unwrap_or(1);
    let quote = bytes[start + prefix];
    let mut at = start + prefix;
    // The prefix and opening quote are data.
    push(out, TokenKind::Literal, base + start, base + at + 1);
    at += 1;
    let mut text_start = at;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 2;
            continue;
        }
        if bytes[at] == quote && !(bytes.get(at + 1) == Some(&quote)) {
            push(out, TokenKind::Literal, base + text_start, base + at + 1);
            return at + 1;
        }
        if bytes[at] == b'{' {
            if bytes.get(at + 1) == Some(&b'{') {
                at += 2;
                continue;
            }
            push(out, TokenKind::Literal, base + text_start, base + at);
            let open = at;
            push(out, TokenKind::InterpOpen, base + open, base + open + 1);
            at += 1;
            let expr_start = at;
            let mut depth = 0i32;
            let mut spec = None;
            while at < bytes.len() {
                match bytes[at] {
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => {
                        if bytes[at] == b'}' && depth == 0 {
                            break;
                        }
                        depth -= 1;
                    }
                    b':' | b'!' | b'=' if depth == 0 && spec.is_none() => {
                        spec = Some(at);
                    }
                    _ => {}
                }
                at += 1;
            }
            let expr_end = spec.unwrap_or(at).min(at);
            if let Some(spec_at) = spec {
                // A format spec, conversion, or debug spelling makes the
                // whole interpolation data: the expression's spelling is
                // observable, so a substitution there changes the output.
                let kind = if bytes[spec_at] == b'=' {
                    TokenKind::InterpDebug
                } else {
                    TokenKind::InterpSpec
                };
                push(out, kind, base + expr_start, base + at);
            } else {
                lex_into(
                    Language::Python,
                    &String::from_utf8_lossy(&bytes[expr_start..expr_end]),
                    base + expr_start,
                    out,
                );
            }
            if at < bytes.len() && bytes[at] == b'}' {
                push(out, TokenKind::InterpClose, base + at, base + at + 1);
                at += 1;
            }
            text_start = at;
            continue;
        }
        at += 1;
    }
    push(
        out,
        TokenKind::Literal,
        base + text_start,
        base + bytes.len(),
    );
    bytes.len()
}

fn lex_template(bytes: &[u8], start: usize, base: usize, out: &mut Vec<Token>) -> usize {
    let mut at = start + 1;
    let mut text_start = start;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 2;
            continue;
        }
        if bytes[at] == b'`' {
            push(out, TokenKind::Literal, base + text_start, base + at + 1);
            return at + 1;
        }
        if bytes[at] == b'$' && bytes.get(at + 1) == Some(&b'{') {
            push(out, TokenKind::Literal, base + text_start, base + at);
            let open = at;
            push(out, TokenKind::InterpOpen, base + open, base + open + 2);
            at += 2;
            let expr_start = at;
            let mut depth = 0i32;
            while at < bytes.len() {
                match bytes[at] {
                    b'{' => depth += 1,
                    b'}' if depth == 0 => break,
                    b'}' => depth -= 1,
                    _ => {}
                }
                at += 1;
            }
            lex_into(
                Language::Ts,
                &String::from_utf8_lossy(&bytes[expr_start..at]),
                base + expr_start,
                out,
            );
            if at < bytes.len() && bytes[at] == b'}' {
                push(out, TokenKind::InterpClose, base + at, base + at + 1);
                at += 1;
            }
            text_start = at;
            continue;
        }
        at += 1;
    }
    push(
        out,
        TokenKind::Literal,
        base + text_start,
        base + bytes.len(),
    );
    bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rust_raw_string_is_one_literal() {
        let source = r##"bar(r#"x "s" y"#)"##;
        let mask = mask(Language::Rust, source);
        assert!(!mask[source.find("\"s\"").unwrap() + 1], "{source}");
        assert!(mask[source.find("bar").unwrap()]);
    }

    #[test]
    fn a_byte_string_prefix_is_not_a_name() {
        let source = "bar(b\"x\")";
        let mask = mask(Language::Rust, source);
        assert!(!mask[source.find("b\"").unwrap()], "{source}");
    }

    #[test]
    fn a_lifetime_is_not_a_char_literal() {
        let source = "fn f<'a>(x: &'a str) {}";
        let mask = mask(Language::Rust, source);
        assert!(mask[source.find("'a>").unwrap()], "{source}");
    }

    #[test]
    fn an_fr_prefix_is_interpolated() {
        let source = "fr\"{name}\"";
        let mask = mask(Language::Python, source);
        assert!(mask[source.find("name").unwrap()], "{source}");
    }

    #[test]
    fn a_ts_regex_is_data() {
        let source = "const x = /\"v\"/";
        let mask = mask(Language::Ts, source);
        assert!(!mask[source.find('v').unwrap()], "{source}");
    }

    #[test]
    fn a_go_raw_string_is_data() {
        let source = "x := `name`";
        let mask = mask(Language::Go, source);
        assert!(!mask[source.find("name").unwrap()], "{source}");
    }

    #[test]
    fn a_compound_assign_is_not_an_assign() {
        let of = |language, text: &str, kind| {
            lex(language, text)
                .iter()
                .filter(|token| token.kind == kind)
                .count()
        };
        assert_eq!(
            of(Language::Rust, "if a == b { t += v; }", TokenKind::Assign),
            0
        );
        assert_eq!(
            of(
                Language::Rust,
                "if a == b { t += v; }",
                TokenKind::CompoundAssign
            ),
            1
        );
        assert_eq!(of(Language::Rust, "t = v;", TokenKind::Assign), 1);
        assert_eq!(
            of(Language::Rust, "t <<= 2; u => v", TokenKind::CompoundAssign),
            1
        );
        assert_eq!(of(Language::Go, "x := f()", TokenKind::DeclAssign), 1);
        assert_eq!(of(Language::Go, "x := f()", TokenKind::Assign), 0);
        assert_eq!(of(Language::Ts, "a === b; c ??= d", TokenKind::Assign), 0);
        assert_eq!(
            of(Language::Ts, "a === b; c ??= d", TokenKind::CompoundAssign),
            1
        );
    }

    #[test]
    fn go_declaration_and_assignment_are_distinct() {
        let tokens = lex(Language::Go, "x := a + 1\nx = a + 1");
        assert!(
            tokens
                .iter()
                .any(|token| token.kind == TokenKind::DeclAssign)
        );
        assert!(tokens.iter().any(|token| token.kind == TokenKind::Assign));
    }

    #[test]
    fn an_fstring_spec_or_debug_is_not_a_code_read() {
        let simple = "f\"Hello {name}\"";
        let simple_mask = mask(Language::Python, simple);
        assert!(simple_mask[simple.find("name").unwrap()]);
        // A spec makes the whole interpolation data.
        let spec = "f\"{n:x}\"";
        let spec_mask = mask(Language::Python, spec);
        assert!(!spec_mask[spec.find('n').unwrap()], "{spec}");
        assert!(!spec_mask[spec.rfind('x').unwrap()], "{spec}");
        let debug = "f\"{x=}\"";
        let debug_mask = mask(Language::Python, debug);
        assert!(!debug_mask[debug.find('x').unwrap()], "{debug}");
    }

    #[test]
    fn a_range_does_not_swallow_the_identifier() {
        use super::{Language, TokenKind, lex};
        let line = "for y in 0..dims[1] {";
        let tokens = lex(Language::Rust, line);
        let words: Vec<&str> = tokens
            .iter()
            .filter(|token| token.kind == TokenKind::Ident)
            .map(|token| &line[token.start..token.end])
            .collect();
        assert!(words.contains(&"dims"), "{words:?}");
        assert!(
            !tokens
                .iter()
                .any(|token| &line[token.start..token.end] == "0..dims"),
            "the range swallowed the identifier"
        );
        // A decimal and a method still lex apart.
        let decimal = lex(Language::Rust, "1.5.max(2)");
        assert_eq!(&"1.5.max(2)"[decimal[0].start..decimal[0].end], "1.5");
    }

    #[test]
    fn a_template_interpolation_is_code() {
        let source = "`Hello ${name}`";
        let template_mask = mask(Language::Ts, source);
        assert!(template_mask[source.find("name").unwrap()]);
    }
}
