//! Schema errors carry the source line of the offending clause.

use rheo_reason::parse_program;

const PREDICATE: &str = include_str!("gold/schema-line-predicate.rhl");
const SORT: &str = include_str!("gold/schema-line-sort.rhl");
const ARITY: &str = include_str!("gold/schema-line-arity.rhl");
const NEGATION: &str = include_str!("gold/schema-line-negation.rhl");

#[test]
fn schema_errors_carry_source_lines() {
    for (fixture, line, needle) in [
        (PREDICATE, 4, "undeclared predicate `nope`"),
        (SORT, 3, "undeclared sort `ghost`"),
        (ARITY, 4, "has arity 2, expected 1"),
        (NEGATION, 7, "negative body variable `?y`"),
    ] {
        let error = parse_program(fixture).unwrap_err();
        assert_eq!(error.line, line, "{}", error.message);
        assert!(error.message.contains(needle), "{}", error.message);
        assert!(
            error.to_string().starts_with(&format!("line {line}:")),
            "{error}"
        );
    }
}
