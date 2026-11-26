//! Compiler-free constant extraction: `const` and `static` items with a
//! literal value and a line span.
//!
//! This is the code side of the cross-domain join. It reads source bytes, skips
//! comments and string bodies, and records only values it can state exactly.
//! An expression value is `opaque`, never guessed. The extractor is deliberately
//! independent of rust-analyzer: a constant is a lexical fact, so the join does
//! not depend on a language server being up.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstItem {
    pub name: String,
    /// Canonical literal text: decimal integer, canonical float, quoted string,
    /// or `true`/`false`.
    pub value: String,
    pub file: PathBuf,
    pub line: u32,
    /// The value was an expression or an unsupported literal; it is not joined.
    pub opaque: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) text: String,
    pub(crate) line: u32,
}

/// Extract every `const`/`static` item from Rust source. Nested functions and
/// blocks are still scanned; the item grammar is lexical, not semantic.
pub fn extract_constants(source: &str, file: &Path) -> Vec<ConstItem> {
    let tokens = scan(source);
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        let keyword = tokens[index].text.as_str();
        if keyword != "const" && keyword != "static" {
            index += 1;
            continue;
        }
        let mut cursor = index + 1;
        if keyword == "static" && tokens.get(cursor).map(|t| t.text.as_str()) == Some("mut") {
            cursor += 1;
        }
        // `const fn` is a qualifier, not an item.
        if tokens.get(cursor).map(|t| t.text.as_str()) == Some("fn") {
            index += 1;
            continue;
        }
        let Some(name_token) = tokens.get(cursor).filter(|t| is_identifier(&t.text)) else {
            index += 1;
            continue;
        };
        let name = name_token.text.clone();
        let line = name_token.line;
        cursor += 1;
        while cursor < tokens.len() && tokens[cursor].text != "=" && tokens[cursor].text != ";" {
            cursor += 1;
        }
        if tokens.get(cursor).map(|t| t.text.as_str()) != Some("=") {
            index += 1;
            continue;
        }
        cursor += 1;
        let start = cursor;
        let mut depth = 0i32;
        while cursor < tokens.len() {
            match tokens[cursor].text.as_str() {
                "{" | "(" | "[" => depth += 1,
                "}" | ")" | "]" => depth -= 1,
                ";" if depth == 0 => break,
                _ => {}
            }
            cursor += 1;
        }
        let value_tokens: Vec<&str> = tokens[start..cursor]
            .iter()
            .map(|token| token.text.as_str())
            .collect();
        let (value, opaque) = literal_value(&value_tokens);
        out.push(ConstItem {
            name,
            value,
            file: file.to_path_buf(),
            line,
            opaque,
        });
        index = cursor.max(index + 1);
    }
    out
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some(c) if c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// A single literal becomes a canonical value; anything else is opaque.
fn literal_value(tokens: &[&str]) -> (String, bool) {
    let joined = tokens.join("");
    match tokens {
        ["true"] => ("true".to_string(), false),
        ["false"] => ("false".to_string(), false),
        [single] if single.starts_with('"') => (single.to_string(), false),
        [single] if single.starts_with("r\"") || single.starts_with("r#") => {
            (single.to_string(), false)
        }
        ["-", number] => match canonical_number(number) {
            Some(value) => (format!("-{value}"), false),
            None => (joined, true),
        },
        [number] => match canonical_number(number) {
            Some(value) => (value, false),
            None => (joined, true),
        },
        _ => (joined, true),
    }
}

/// Integers lose `_` and type suffixes; hex/octal/binary become decimal when
/// they fit `u128`. Floats lose `_` and `f32`/`f64`.
fn canonical_number(token: &str) -> Option<String> {
    let digits = token.to_ascii_lowercase().replace('_', "");
    if let Some(hex) = digits.strip_prefix("0x") {
        let end = hex.chars().take_while(|c| c.is_ascii_hexdigit()).count();
        let (number, suffix) = hex.split_at(end);
        return (is_suffix(suffix) && !number.is_empty())
            .then(|| u128::from_str_radix(number, 16).ok().map(|v| v.to_string()))
            .flatten();
    }
    if let Some(octal) = digits.strip_prefix("0o") {
        let end = octal.chars().take_while(|c| matches!(c, '0'..='7')).count();
        let (number, suffix) = octal.split_at(end);
        return (is_suffix(suffix) && !number.is_empty())
            .then(|| u128::from_str_radix(number, 8).ok().map(|v| v.to_string()))
            .flatten();
    }
    if let Some(binary) = digits.strip_prefix("0b") {
        let end = binary
            .chars()
            .take_while(|c| matches!(c, '0' | '1'))
            .count();
        let (number, suffix) = binary.split_at(end);
        return (is_suffix(suffix) && !number.is_empty())
            .then(|| u128::from_str_radix(number, 2).ok().map(|v| v.to_string()))
            .flatten();
    }
    let (number, suffix) = split_suffix(&digits);
    if suffix == "f32" || suffix == "f64" || (suffix.is_empty() && number.contains(['.', 'e'])) {
        return number.parse::<f64>().ok().map(|value| format!("{value}"));
    }
    if is_suffix(suffix) && !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) {
        return Some(number.to_string());
    }
    None
}

fn is_suffix(suffix: &str) -> bool {
    matches!(
        suffix,
        "" | "u128"
            | "i128"
            | "u64"
            | "i64"
            | "u32"
            | "i32"
            | "u16"
            | "i16"
            | "u8"
            | "i8"
            | "usize"
            | "isize"
            | "f32"
            | "f64"
    )
}

fn split_suffix(digits: &str) -> (&str, &str) {
    for suffix in [
        "u128", "i128", "u64", "i64", "u32", "i32", "u16", "i16", "u8", "i8", "usize", "isize",
        "f32", "f64",
    ] {
        if let Some(base) = digits.strip_suffix(suffix) {
            return (base, suffix);
        }
    }
    (digits, "")
}

pub(crate) fn scan(source: &str) -> Vec<Token> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    let mut line = 1u32;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\n' {
            line += 1;
            index += 1;
            continue;
        }
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            index += 2;
            let mut depth = 1usize;
            while index < bytes.len() && depth > 0 {
                if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                    depth += 1;
                    index += 2;
                } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                    depth -= 1;
                    index += 2;
                } else {
                    if bytes[index] == b'\n' {
                        line += 1;
                    }
                    index += 1;
                }
            }
            continue;
        }
        if byte == b'"' {
            let start = index;
            index += 1;
            while index < bytes.len() {
                if bytes[index] == b'\\' {
                    // A backslash at end of line continues the string; the
                    // newline still advances the source line.
                    if bytes.get(index + 1) == Some(&b'\n') {
                        line += 1;
                    }
                    index += 2;
                    continue;
                }
                if bytes[index] == b'"' {
                    index += 1;
                    break;
                }
                if bytes[index] == b'\n' {
                    line += 1;
                }
                index += 1;
            }
            tokens.push(Token {
                text: source[start..index.min(bytes.len())].to_string(),
                line,
            });
            continue;
        }
        if byte == b'r' && matches!(bytes.get(index + 1), Some(b'"' | b'#')) {
            let start = index;
            index += 1;
            let mut hashes = 0usize;
            while bytes.get(index) == Some(&b'#') {
                hashes += 1;
                index += 1;
            }
            if bytes.get(index) == Some(&b'"') {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'"' {
                        let mut close = index + 1;
                        let mut seen = 0usize;
                        while seen < hashes && bytes.get(close) == Some(&b'#') {
                            seen += 1;
                            close += 1;
                        }
                        if seen == hashes {
                            index = close;
                            break;
                        }
                    }
                    if bytes[index] == b'\n' {
                        line += 1;
                    }
                    index += 1;
                }
                tokens.push(Token {
                    text: source[start..index.min(bytes.len())].to_string(),
                    line,
                });
                continue;
            }
        }
        if byte == b'\'' {
            // A character literal `'x'` or `'\n'`; else a lifetime, kept as `'`.
            let start = index;
            index += 1;
            if bytes.get(index) == Some(&b'\\') {
                index += 2;
                while index < bytes.len() && bytes[index] != b'\'' {
                    index += 1;
                }
                if index < bytes.len() {
                    index += 1;
                }
                tokens.push(Token {
                    text: source[start..index.min(bytes.len())].to_string(),
                    line,
                });
            } else if bytes.get(index + 1) == Some(&b'\'') {
                index += 2;
                tokens.push(Token {
                    text: source[start..index.min(bytes.len())].to_string(),
                    line,
                });
            } else {
                tokens.push(Token {
                    text: "'".to_string(),
                    line,
                });
            }
            continue;
        }
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            tokens.push(Token {
                text: source[start..index].to_string(),
                line,
            });
            continue;
        }
        if byte.is_ascii_digit() {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'_' | b'.'))
            {
                index += 1;
            }
            tokens.push(Token {
                text: source[start..index].to_string(),
                line,
            });
            continue;
        }
        let start = index;
        // The fallback is a single character, not a byte: a multi-byte
        // punctuation mark must not be sliced inside its UTF-8 sequence.
        let width = source[index..]
            .chars()
            .next()
            .map(char::len_utf8)
            .unwrap_or(1);
        index += width;
        tokens.push(Token {
            text: source[start..index].to_string(),
            line,
        });
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_literal_constants_with_lines() {
        let source = r#"
const RETRY_BUDGET: u32 = 3;
static TIMEOUT_SECS: u64 = 30;
const NAME: &str = "rheo";
const FLAG: bool = true;
"#;
        let items = extract_constants(source, Path::new("lib.rs"));
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].name, "RETRY_BUDGET");
        assert_eq!(items[0].value, "3");
        assert_eq!(items[0].line, 2);
        assert_eq!(items[1].name, "TIMEOUT_SECS");
        assert_eq!(items[1].value, "30");
        assert_eq!(items[2].value, "\"rheo\"");
        assert_eq!(items[3].value, "true");
        assert!(items.iter().all(|item| !item.opaque));
    }

    #[test]
    fn normalizes_radix_and_suffixes() {
        let source = "const A: u32 = 0x1F;\nconst B: u64 = 1_000;\nconst C: f64 = 3.5;\n";
        let items = extract_constants(source, Path::new("lib.rs"));
        assert_eq!(items[0].value, "31");
        assert_eq!(items[1].value, "1000");
        assert_eq!(items[2].value, "3.5");
    }

    #[test]
    fn an_expression_value_is_opaque() {
        let source = "const A: u32 = 1 + 2;\nconst B: u32 = other();\n";
        let items = extract_constants(source, Path::new("lib.rs"));
        assert!(items[0].opaque);
        assert!(items[1].opaque);
    }

    #[test]
    fn comments_strings_and_const_fn_are_not_constants() {
        let source = r#"
// const FAKE: u32 = 9;
/* const ALSO_FAKE: u32 = 8; */
const S: &str = "const NOT_ME: u32 = 7;";
const fn helper() -> u32 { 1 }
const REAL: u32 = 4;
"#;
        let items = extract_constants(source, Path::new("lib.rs"));
        assert_eq!(items.len(), 2, "items: {items:?}");
        assert_eq!(items[0].name, "S");
        assert_eq!(items[0].value, "\"const NOT_ME: u32 = 7;\"");
        assert_eq!(items[1].name, "REAL");
        assert_eq!(items[1].value, "4");
        assert!(
            items
                .iter()
                .all(|item| !matches!(item.name.as_str(), "FAKE" | "ALSO_FAKE" | "NOT_ME"))
        );
    }
}
