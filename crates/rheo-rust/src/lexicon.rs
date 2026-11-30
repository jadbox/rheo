//! The Rust spelling of the sole-field constructor law.

use rheo_reason::adapter::Lexicon;

/// A Rust constructor with one shorthand field: `Type { name }`.
pub struct RustLexicon;

impl Lexicon for RustLexicon {
    fn sole_slot(&self, line: &str, name: &str) -> Option<String> {
        let text = line.trim();
        if let Some((ty, rest)) = text.split_once(" {") {
            let ty = ty.trim();
            if ty.is_empty()
                || !ty
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == ':')
            {
                return None;
            }
            let inner = rest.trim_start().strip_suffix('}')?.trim();
            if inner == name {
                return Some(format!("field:{ty}"));
            }
        }
        let open = text.find('(')?;
        if !text.ends_with(')') {
            return None;
        }
        let callee = text[..open].trim();
        let inner = text[open + 1..text.len() - 1].trim();
        if inner != name || !callee.is_empty() && !is_callee(callee) {
            return None;
        }
        Some(format!("call:{callee}"))
    }

    fn build(&self, slot: &str, name: &str, value: &str) -> String {
        if let Some(callee) = slot.strip_prefix("call:") {
            format!("{callee}({value})")
        } else if let Some(ty) = slot.strip_prefix("field:") {
            format!("{ty} {{ {name}: {value} }}")
        } else {
            format!("{slot} {{ {name}: {value} }}")
        }
    }
}

/// A path-like callee: no control keyword, one argument slot.
fn is_callee(text: &str) -> bool {
    !matches!(
        text,
        "if" | "while" | "for" | "match" | "return" | "let" | "const" | "fn" | "loop"
    ) && text
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':' | '.'))
}

/// The one Rust lexicon.
pub const RUST: RustLexicon = RustLexicon;

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::optimize::inline_sole_field;

    #[test]
    fn a_rust_sole_field_is_inlined() {
        let (text, n) = inline_sole_field(
            "    let bytes = [0; 4];\n    Buffer { bytes }",
            &RUST,
        );
        assert_eq!(text, "    Buffer { bytes: [0; 4] }");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_rust_second_field_is_not_a_sole_field() {
        let (_, n) = inline_sole_field("  let bytes = [0; 4];\n  Buffer { bytes, len }", &RUST);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_rust_path_is_a_type() {
        let (text, n) = inline_sole_field("  let x = 1;\n  a::Type { x }", &RUST);
        assert_eq!(text, "  a::Type { x: 1 }");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_sole_call_argument_is_inlined() {
        let (text, n) = inline_sole_field("  let x = 1;\n  Some(x)", &RUST);
        assert_eq!(text, "  Some(1)");
        assert_eq!(n, 1);
        let (text, n) = inline_sole_field("  let x = 1;\n  Box::new(x)", &RUST);
        assert_eq!(text, "  Box::new(1)");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_call_with_another_argument_is_not_a_sole_slot() {
        let (_, n) = inline_sole_field("  let x = 1;\n  Some(x, 2)", &RUST);
        assert_eq!(n, 0);
    }
}
