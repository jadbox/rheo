//! A JSX value and a generic split across lines are values the laws do not
//! name: the span is quoted, so no mechanism is invented and no `</` is read
//! as a regex. `check` stays exact.

const JSX: &str = "export function Badge({ label }: { label: string }) {\n  const text = label.trim()\n  return (\n    <span className=\"badge\">{text}</span>\n  )\n}\n";
const GENERIC: &str = "export function Panel() {\n  const [value, setValue] = useState<Record<\n    string,\n    unknown\n  > | null>(null)\n  return value\n}\n";

/// The `check` criterion: the whole function, normalized, is the same body.
fn checked(source: &str, name: &str) -> (bool, bool) {
    let (start, end) = rheo_ts::function_range(source, name).expect("range");
    let slice = &source[start..end];
    let header = rheo_ts::function_header(slice).expect("header");
    let sentence = rheo_ts::explain_function(source, name).expect("sentence");
    let spec = rheo_reason::spec::project_prose("body", &sentence).expect("spec");
    let made = rheo_ts::synthesize_spec_in(&spec, &header, rheo_ts::arrow_expression(slice))
        .expect("emit")
        .in_unit(rheo_ts::indent_unit(source));
    let exact = rheo_ts::normalize_body(&made.source) == rheo_ts::normalize_body(slice);
    let byte_exact = exact && rheo_ts::squeeze(slice) == rheo_ts::squeeze(&made.source);
    (exact, byte_exact)
}

#[test]
fn a_jsx_value_is_quoted_and_reads() {
    let sentence = rheo_ts::explain_function(JSX, "Badge").expect("jsx");
    assert!(sentence.contains("returns `("), "{sentence}");
    assert_eq!(checked(JSX, "Badge"), (true, true));
}

#[test]
fn a_generic_split_across_lines_is_one_statement() {
    assert_eq!(checked(GENERIC, "Panel"), (true, true));
}
