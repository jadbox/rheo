//! Code → prose: the essential control shape of a function, in words.
//!
//! The first declared shape is a single `if <cond> { <then> } else { <else> }`.
//! The condition and both outcomes are read verbatim from the body; every
//! other body refuses. A misread branch would be a wrong explanation, so the
//! shape is narrow on purpose.

/// Explain a function whose body is a single `if`/`else`.
pub fn explain_function(source: &str) -> Result<String, String> {
    let (name, body) = function_body(source)?;
    let (condition, then, otherwise) = if_else(body)?;
    Ok(format!(
        "`{name}` returns `{then}` when `{condition}`; otherwise `{otherwise}`."
    ))
}

fn function_body(source: &str) -> Result<(String, &str), String> {
    let start = source.find("fn ").ok_or("no function")?;
    let rest = &source[start + "fn ".len()..];
    let name_end = rest.find('(').ok_or("no parameters")?;
    let name = rest[..name_end].trim();
    if name.is_empty() {
        return Err("no function name".to_string());
    }
    let open = rest.find('{').ok_or("no body")?;
    let close = matching(rest, open)?;
    Ok((name.to_string(), rest[open + 1..close].trim()))
}

fn if_else(body: &str) -> Result<(String, String, String), String> {
    let rest = body.strip_prefix("if ").ok_or("not a single conditional")?;
    let open = rest.find('{').ok_or("no then block")?;
    let condition = rest[..open]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let close = matching(rest, open)?;
    let then = outcome(&rest[open + 1..close])?;
    let after = rest[close + 1..].trim_start();
    let after = after.strip_prefix("else").ok_or("no else")?.trim_start();
    let open = after.find('{').ok_or("no else block")?;
    if !after[..open].trim().is_empty() {
        return Err("else-if or a label is not the shape".to_string());
    }
    let close = matching(after, open)?;
    let otherwise = outcome(&after[open + 1..close])?;
    if !after[close + 1..].trim().is_empty() {
        return Err("trailing steps".to_string());
    }
    Ok((condition, then, otherwise))
}

fn outcome(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.contains(['{', '}']) {
        return Err("nested block".to_string());
    }
    let text = text.strip_prefix("return ").unwrap_or(text).trim();
    let text = text.trim_end_matches(';').trim();
    if text.contains(';') || text.is_empty() {
        return Err("not one outcome expression".to_string());
    }
    Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The index of the `}` matching the `{` at `open`.
fn matching(text: &str, open: usize) -> Result<usize, String> {
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Ok(open + offset);
                }
            }
            _ => {}
        }
    }
    Err("unclosed block".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_if_else_explains() {
        let source = "pub fn classify(prompt: &str) -> Intent {\n    if prompt.starts_with(\"compact\") {\n        Intent::Compact\n    } else {\n        Intent::Query\n    }\n}\n";
        let text = explain_function(source).expect("explain");
        assert!(text.contains("`classify`"), "{text}");
        assert!(text.contains("prompt.starts_with(\"compact\")"), "{text}");
        assert!(text.contains("Intent::Compact"), "{text}");
        assert!(text.contains("Intent::Query"), "{text}");
    }

    #[test]
    fn a_loop_or_a_nested_block_refuses() {
        assert!(explain_function("fn f() { while x { y } }").is_err());
        assert!(explain_function("fn f() { if x { if y { a } else { b } } else { c } }").is_err());
        assert!(explain_function("fn f() { if x { a } }").is_err());
    }
}
