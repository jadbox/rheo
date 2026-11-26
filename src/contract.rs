//! Documented contracts checked against the declaration and body.
//!
//! Two laws, both exact and refusal-first:
//!
//! - `# Safety` in the doc means the function must be `unsafe fn`.
//! - `# Panics` in the doc means the body must contain a panic site. When the
//!   body has no site but calls another function, the panic may live in the
//!   callee, so the check refuses rather than claiming a violation.
//!
//! The body scan is lexical: comments, strings, raw strings, and char literals
//! are skipped; a body that cannot be delimited refuses.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contract {
    pub panics: bool,
    pub safety: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyFacts {
    pub unsafe_fn: bool,
    pub panic_site: bool,
    /// Calls in the body (excluding macros); a callee may panic.
    pub calls: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Satisfied,
    Violated {
        law: &'static str,
        doc_span: String,
        source_span: String,
    },
    Refused(String),
}

/// Read the contract sections from a doc block.
pub fn contract_from_doc(text: &str) -> Contract {
    let flat = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    Contract {
        panics: lines
            .iter()
            .any(|line| line.eq_ignore_ascii_case("# panics"))
            || flat.contains("panics if")
            || flat.contains("panics when"),
        safety: safety_contract(&lines),
    }
}

/// An exact `# Safety` heading is a caller contract only when its section
/// states an obligation. `# Safety Note` is informational; so is "this method
/// by itself is safe". `must`, UB, a valid pointer, or the caller is a
/// contract.
fn safety_contract(lines: &[&str]) -> bool {
    let mut exact = false;
    let mut collecting = false;
    let mut section = String::new();
    for line in lines {
        let lower = line.to_lowercase();
        if lower.starts_with('#') {
            collecting = lower == "# safety";
            exact |= collecting;
            continue;
        }
        if collecting {
            section.push_str(&lower);
            section.push(' ');
        }
    }
    exact
        && (section.contains("must")
            || section.contains("undefined behavior")
            || section.contains("valid pointer")
            || section.contains("caller"))
}

/// Read the declaration/// Read the declaration and body facts for `name`.
pub fn body_facts(source: &str, name: &str) -> Option<(BodyFacts, usize)> {
    let needle = format!("fn {name}");
    let at = source.find(&needle)?;
    let line = source[..at].matches('\n').count() + 1;
    let open = source[at..].find('{')? + at;
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let header = &source[line_start..open];
    let unsafe_fn = header.contains("unsafe fn");
    let close = matching_brace(source, open)?;
    let body = &source[open + 1..close];
    let panic_site = [
        "panic!",
        "assert!",
        "assert_eq!",
        "assert_ne!",
        "unreachable!",
        "unwrap(",
        "expect(",
        "debug_assert!",
    ]
    .iter()
    .any(|marker| body.contains(marker))
        || index_site(body);
    let calls = call_count(body);
    Some((
        BodyFacts {
            unsafe_fn,
            panic_site,
            calls,
        },
        line,
    ))
}

/// Check the documented contract against the body.
pub fn check(doc: &str, source: &str, name: &str, doc_span: &str) -> Verdict {
    let contract = contract_from_doc(doc);
    if !contract.panics && !contract.safety {
        return Verdict::Refused("no # Panics or # Safety section".to_string());
    }
    let Some((facts, line)) = body_facts(source, name) else {
        return Verdict::Refused("no source body".to_string());
    };
    if contract.safety && !facts.unsafe_fn {
        return Verdict::Violated {
            law: "safety",
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}: fn {name} is safe"),
        };
    }
    if contract.panics && !facts.panic_site {
        if facts.calls > 0 {
            return Verdict::Refused("the panic may be in a callee".to_string());
        }
        return Verdict::Violated {
            law: "panics",
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}: no panic site in the body"),
        };
    }
    Verdict::Satisfied
}

/// Byte offset just past the matching `}` for the `{` at `open`.
fn matching_brace(source: &str, open: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut depth = 0i32;
    let mut index = open;
    while index < bytes.len() {
        match bytes[index] {
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                continue;
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                let mut nest = 1usize;
                while index < bytes.len() && nest > 0 {
                    if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                        nest += 1;
                        index += 2;
                    } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                        nest -= 1;
                        index += 2;
                    } else {
                        index += 1;
                    }
                }
                continue;
            }
            b'"' => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                        continue;
                    }
                    if bytes[index] == b'"' {
                        index += 1;
                        break;
                    }
                    index += 1;
                }
                continue;
            }
            b'r' if matches!(bytes.get(index + 1), Some(b'"' | b'#')) => {
                let mut hashes = 0usize;
                let mut cursor = index + 1;
                while bytes.get(cursor) == Some(&b'#') {
                    hashes += 1;
                    cursor += 1;
                }
                if bytes.get(cursor) == Some(&b'"') {
                    cursor += 1;
                    while cursor < bytes.len() {
                        if bytes[cursor] == b'"' {
                            let mut close = cursor + 1;
                            let mut seen = 0usize;
                            while seen < hashes && bytes.get(close) == Some(&b'#') {
                                seen += 1;
                                close += 1;
                            }
                            if seen == hashes {
                                cursor = close;
                                break;
                            }
                        }
                        cursor += 1;
                    }
                    index = cursor;
                    continue;
                }
                index += 1;
                continue;
            }
            b'\'' => {
                // A char literal `'{'` or an escape; a lifetime `'a` has no
                // closing quote within two bytes.
                if bytes.get(index + 2) == Some(&b'\'') {
                    index += 3;
                    continue;
                }
                if bytes.get(index + 1) == Some(&b'\\') && bytes.get(index + 3) == Some(&b'\'') {
                    index += 4;
                    continue;
                }
                index += 1;
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// Whether the body indexes into a collection (`bytes[position]`), which can
/// panic with an out-of-bounds index. A bracket after an identifier, `]`, or
/// `)` is an index; a type or array literal is not.
fn index_site(body: &str) -> bool {
    let bytes = body.as_bytes();
    for index in 1..bytes.len() {
        if bytes[index] != b'[' {
            continue;
        }
        let mut previous = index - 1;
        while previous > 0 && bytes[previous].is_ascii_whitespace() {
            previous -= 1;
        }
        let byte = bytes[previous];
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b']' || byte == b')' {
            return true;
        }
    }
    false
}

/// Count calls: an identifier followed by `(` that is not a macro or keyword.
fn call_count(body: &str) -> usize {
    let bytes = body.as_bytes();
    let mut count = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let word = &body[start..index];
            if bytes.get(index) == Some(&b'(')
                && !matches!(
                    word,
                    "if" | "for"
                        | "while"
                        | "match"
                        | "return"
                        | "fn"
                        | "in"
                        | "as"
                        | "loop"
                        | "move"
                        | "Some"
                        | "Ok"
                        | "Err"
                )
            {
                count += 1;
            }
            continue;
        }
        index += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_safety_section_requires_an_unsafe_fn() {
        let doc = "# Safety\n\n`p` must be valid.";
        let source = "pub unsafe fn read(p: *const u8) -> u8 {\n    *p\n}\n";
        assert_eq!(check(doc, source, "read", "doc:1"), Verdict::Satisfied);
        let source = "pub fn read(p: *const u8) -> u8 {\n    *p\n}\n";
        assert!(matches!(
            check(doc, source, "read", "doc:1"),
            Verdict::Violated { law: "safety", .. }
        ));
    }

    #[test]
    fn a_panics_section_needs_a_body_site_or_refuses_for_a_callee() {
        let doc = "# Panics\n\nPanics if `x` is zero.";
        let direct = "pub fn half(x: u32) -> u32 {\n    assert!(x != 0);\n    x / 2\n}\n";
        assert_eq!(check(doc, direct, "half", "doc:1"), Verdict::Satisfied);
        let callee = "pub fn half(x: u32) -> u32 {\n    checked(x)\n}\n";
        assert!(matches!(
            check(doc, callee, "half", "doc:1"),
            Verdict::Refused(_)
        ));
        let neither = "pub fn half(x: u32) -> u32 {\n    x / 2\n}\n";
        assert!(matches!(
            check(doc, neither, "half", "doc:1"),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn unsafety_prose_is_not_a_safety_section_and_indexing_is_a_panic_site() {
        let contract = contract_from_doc("A race without the possibility of unsafety: it is fine.");
        assert!(!contract.safety, "{contract:?}");
        let source = "pub fn at(&self, i: usize) -> u8 {\n    self.bytes[i]\n}\n";
        let (facts, _line) = body_facts(source, "at").expect("body");
        assert!(facts.panic_site, "{facts:?}");
    }

    #[test]
    fn strings_and_comments_do_not_break_the_body_scan() {
        let source =
            "pub fn f() {\n    let _ = \"}{\";\n    // }\n    /* } */\n    panic!(\"x\");\n}\n";
        let (facts, _line) = body_facts(source, "f").expect("body");
        assert!(facts.panic_site);
    }
}
