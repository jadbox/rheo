//! The Rust spelling of the sole-field constructor law.

use rheo_reason::adapter::Lexicon;

/// A Rust constructor with one shorthand field: `Type { name }`.
pub struct RustLexicon;

impl Lexicon for RustLexicon {
    fn sole_slot(&self, line: &str, name: &str) -> Option<String> {
        let text = line.trim();
        let (ty, rest) = text.split_once(" {")?;
        let ty = ty.trim();
        if ty.is_empty()
            || !ty
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == ':')
        {
            return None;
        }
        let inner = rest.trim_start().strip_suffix('}')?.trim();
        (inner == name).then(|| ty.to_string())
    }

    fn build(&self, slot: &str, name: &str, value: &str) -> String {
        format!("{slot} {{ {name}: {value} }}")
    }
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
}
