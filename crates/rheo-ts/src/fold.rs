//! A TypeScript sum loop is one reduce, gated by the Node differential.
//!
//! The law reads the source body, not a printed sentence. It rewrites only the
//! one accumulator shape whose field cases it can generate exactly; the
//! compiled grid is the oracle.

use rheo_reason::adapter::{OracleDifferential as Differential, OracleVerdict as Verdict};

struct SumLoop {
    accumulator: String,
    item: String,
    collection: String,
    field: Option<String>,
}

/// let acc = 0; for (const item of coll) { acc = acc + expr; } return acc;
/// becomes: return coll.reduce((acc, item) => acc + expr, 0);
pub fn sum_loop_with(
    text: &str,
    prove: impl Fn(&Differential<'_>) -> Verdict,
) -> (String, usize) {
    // `text` is the whole function: the law reads the body between the braces
    // and returns the function with the body replaced, so the host splices one
    // slice.
    let (Some(open), Some(close)) = (text.find('{'), text.rfind('}')) else {
        return (text.to_string(), 0);
    };
    if close <= open {
        return (text.to_string(), 0);
    }
    let body = &text[open + 1..close];
    let Some(shape) = recognize(body) else {
        return (text.to_string(), 0);
    };
    let expression = match &shape.field {
        Some(field) => format!("{}.{}", shape.item, field),
        None => shape.item.clone(),
    };
    let cases = match &shape.field {
        Some(field) => vec![
            "[]".to_string(),
            format!("[{{{field}: 1}}]"),
            format!("[{{{field}: 1.5}}, {{{field}: 2.5}}]"),
            format!("[{{{field}: -1}}, {{{field}: 0}}]"),
        ],
        None => vec![
            "[]".to_string(),
            "[1]".to_string(),
            "[1.5, 2.5]".to_string(),
            "[-1, 0]".to_string(),
        ],
    };
    let reference = format!(
        "let {acc} = 0;\nfor (const {item} of x) {{\n  {acc} = {acc} + {expression};\n}}\nreturn {acc};",
        acc = shape.accumulator,
        item = shape.item,
    );
    let candidate = format!(
        "return x.reduce(({acc}, {item}) => {acc} + {expression}, 0);",
        acc = shape.accumulator,
        item = shape.item,
    );
    let verdict = prove(&Differential {
        reference: &reference,
        candidate: &candidate,
        input: "",
        output: "",
        cases: &cases,
    });
    if !matches!(verdict, Verdict::Live { .. }) {
        return (text.to_string(), 0);
    }
    let indent: String = body
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.chars().take_while(|ch| *ch == ' ' || *ch == '\t').collect())
        .unwrap_or_default();
    (
        format!(
            "{}\n{indent}return {coll}.reduce(({acc}, {item}) => {acc} + {expression}, 0);\n{}",
            &text[..=open],
            &text[close..],
            coll = shape.collection,
            acc = shape.accumulator,
            item = shape.item,
        ),
        1,
    )
}

fn recognize(text: &str) -> Option<SumLoop> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let [let_line, for_line, body_line, close_line, return_line] = lines.as_slice() else {
        return None;
    };
    let declaration = let_line.strip_prefix("let ")?;
    let (accumulator, value) = declaration.split_once(" = ")?;
    if value.trim() != "0;" || !is_ident(accumulator) {
        return None;
    }
    let rest = for_line.strip_prefix("for (const ")?.strip_suffix(") {")?;
    let (item, collection) = rest.split_once(" of ")?;
    if !is_ident(item) || !is_ident(collection) {
        return None;
    }
    let expression = if let Some(rest) = body_line.strip_prefix(&format!("{accumulator} += ")) {
        rest.strip_suffix(';')?
    } else {
        let rest = body_line.strip_prefix(&format!("{accumulator} = "))?;
        rest.strip_prefix(&format!("{accumulator} + "))?
            .strip_suffix(';')?
    };
    let field = if expression == item {
        None
    } else {
        let field = expression.strip_prefix(&format!("{item}."))?;
        if !is_ident(field) {
            return None;
        }
        Some(field.to_string())
    };
    if close_line != &"}" || return_line != &format!("return {accumulator};") {
        return None;
    }
    Some(SumLoop {
        accumulator: accumulator.to_string(),
        item: item.to_string(),
        collection: collection.to_string(),
        field,
    })
}

fn is_ident(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_' || ch == '$')
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
}
