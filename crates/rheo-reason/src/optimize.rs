//! The optimizer's rewrites over emitted text. A law is stated on the
//! statement sequence, not on a language: a binding immediately returned is
//! the expression, and the name was only a detour.

/// `let x = e;` (or `const x = e;`) followed by `return x;` becomes
/// `return e;`. A name used anywhere else in the body is left alone, so the
/// rewrite cannot drop a use.
pub fn inline_returns(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut inlined = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        let line = lines[at];
        let indent = " ".repeat(line.len() - line.trim_start().len());
        if let Some((name, value)) = binding(line)
            && let Some(next) = lines.get(at + 1)
            && next.trim_end() == format!("{indent}return {name};")
            && !uses_elsewhere(&lines, &name, at)
        {
            out.push(format!("{indent}return {value};"));
            inlined += 1;
            at += 2;
            continue;
        }
        out.push(line.to_string());
        at += 1;
    }
    (out.join("\n"), inlined)
}

/// `  let x = e;` or `  const x = e;` with a single-line value.
fn binding(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let rest = trimmed
        .strip_prefix("let ")
        .or_else(|| trimmed.strip_prefix("const "))?;
    let rest = rest.trim_end().strip_suffix(';')?;
    let (name, value) = rest.split_once(" = ")?;
    let name = name.trim();
    let value = value.trim();
    if name.is_empty()
        || value.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    Some((name.to_string(), value.to_string()))
}

/// Whether the name appears anywhere except the binding line and its return.
fn uses_elsewhere(lines: &[&str], name: &str, skip: usize) -> bool {
    lines.iter().enumerate().any(|(at, line)| {
        at != skip
            && at != skip + 1
            && line
                .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                .any(|word| word == name)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_intermediate_binding_is_inlined() {
        let (text, n) = inline_returns("  const x = f();\n  return x;");
        assert_eq!(text, "  return f();");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_binding_used_twice_is_kept() {
        let (text, n) = inline_returns("  const x = f();\n  g(x);\n  return x;");
        assert_eq!(n, 0);
        assert!(text.contains("const x = f();"));
    }

    #[test]
    fn a_different_return_is_kept() {
        let (_, n) = inline_returns("  const x = f();\n  return y;");
        assert_eq!(n, 0);
    }
}
