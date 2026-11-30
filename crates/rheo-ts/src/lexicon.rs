//! The TypeScript spelling of the sole-field constructor law.

use rheo_reason::adapter::Lexicon;

/// A returned object with one shorthand field: `return { name };`.
pub struct TsLexicon;

impl Lexicon for TsLexicon {
    fn sole_slot(&self, line: &str, name: &str) -> Option<String> {
        let text = line.trim();
        let rest = text.strip_prefix("return ")?.strip_suffix(';')?.trim();
        let inner = rest.strip_prefix('{')?.strip_suffix('}')?.trim();
        (inner == name).then(|| "object".to_string())
    }

    fn build(&self, _slot: &str, name: &str, value: &str) -> String {
        format!("return {{ {name}: {value} }};")
    }
}

/// The one TypeScript lexicon.
pub const TS: TsLexicon = TsLexicon;

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::optimize::inline_sole_field;

    #[test]
    fn a_typescript_sole_field_is_inlined() {
        let (text, n) = inline_sole_field(
            "  const n = count(xs);\n  return { n };",
            &TS,
        );
        assert_eq!(text, "  return { n: count(xs) };");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_typescript_second_field_is_not_a_sole_field() {
        let (_, n) = inline_sole_field("  const n = 1;\n  return { n, m };", &TS);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_typescript_self_reference_is_kept() {
        let (_, n) = inline_sole_field("  const n = n + 1;\n  return { n };", &TS);
        assert_eq!(n, 0);
    }
}
