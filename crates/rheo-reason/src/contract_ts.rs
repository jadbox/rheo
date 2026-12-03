//! The **TypeScript adapter** of the contract law: a JSDoc `@throws` tag must
//! correspond to a `throw` site in the body.
//!
//! The law — a documented obligation must hold of the body — is the Rust
//! adapter's (`crate::contract`); only the surface spelling differs. A body
//! that can delegate the throw (a call, an `await`, a `new`) refuses instead
//! of being called a violation, because the callee may throw.

use crate::contract::Verdict;

/// The `@throws`/`@exception` tags of a JSDoc block.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsContract {
    pub throws: Vec<String>,
}

/// Parse the `@throws {Type} reason` and `@exception {Type}` tags. The type is
/// kept for the citation; a tag with no type keeps its reason.
pub fn contract_from_doc(doc: &str) -> TsContract {
    let mut throws = Vec::new();
    for line in doc.lines() {
        // Accept a raw JSDoc block (`/** … */`) and the stripped form the
        // adapter produces (`* …`).
        let line = line
            .trim()
            .trim_start_matches('/')
            .trim_start_matches('*')
            .trim();
        let line = line.trim_end_matches("*/").trim();
        let rest = match line
            .strip_prefix("@throws")
            .or_else(|| line.strip_prefix("@exception"))
        {
            Some(rest) => rest.trim_start(),
            None => continue,
        };
        let name = match rest.strip_prefix('{') {
            Some(after) => after
                .split_once('}')
                .map(|(name, _)| name.trim())
                .unwrap_or(rest),
            None => rest.split_whitespace().next().unwrap_or(""),
        };
        if !name.is_empty() {
            throws.push(name.to_string());
        }
    }
    throws.sort();
    throws.dedup();
    TsContract { throws }
}

/// The throw/call facts of one function body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsBody {
    /// Throws whose nearest enclosing function is this body.
    pub throw_sites: usize,
    /// Throws inside a nested function/callback: they cannot escape this body.
    pub nested_throws: usize,
    /// Call sites: a `(` after an identifier, `)` or `]`. A body with a call
    /// may throw in the callee.
    pub calls: usize,
    pub awaits: usize,
}

/// Read the body's facts with the code mask: a `throw` in a string or a
/// comment is data.
pub fn body_facts(body: &str) -> TsBody {
    let mask = crate::code_source::code_mask(body);
    let chars: Vec<char> = body.chars().collect();
    let offsets: Vec<usize> = body.char_indices().map(|(at, _)| at).collect();
    let mut throw_sites = 0usize;
    let mut calls = 0usize;
    let mut awaits = 0usize;
    let mut word = String::new();
    for (index, ch) in chars.iter().copied().enumerate() {
        let code = mask.get(offsets[index]).copied().unwrap_or(true);
        if !code {
            word.clear();
            continue;
        }
        if ch.is_alphanumeric() || ch == '_' || ch == '$' {
            word.push(ch);
            continue;
        }
        match word.as_str() {
            "throw" => throw_sites += 1,
            "await" => awaits += 1,
            _ => {}
        }
        word.clear();
        if ch == '(' {
            // The callee is the identifier before the `(`; a control keyword
            // is not a call. `if (x)` must not make a quiet body look like it
            // delegates a throw.
            let mut end = index;
            while end > 0 && chars[end - 1].is_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0 && {
                let c = chars[start - 1];
                c.is_alphanumeric() || c == '_' || c == '$'
            } {
                start -= 1;
            }
            let callee: String = chars[start..end].iter().collect();
            let keyword = matches!(
                callee.as_str(),
                "if" | "for"
                    | "while"
                    | "switch"
                    | "catch"
                    | "function"
                    | "return"
                    | "await"
                    | "yield"
                    | "typeof"
                    | "void"
                    | "delete"
                    | "in"
                    | "of"
                    | "with"
            );
            let previous = chars[..index]
                .iter()
                .rev()
                .find(|ch| !ch.is_whitespace())
                .copied();
            if !keyword
                && previous.is_some_and(|ch| {
                    ch.is_alphanumeric() || ch == '_' || ch == '$' || ch == ')' || ch == ']'
                })
            {
                calls += 1;
            }
        }
    }
    if word == "throw" {
        throw_sites += 1;
    }
    if word == "await" {
        awaits += 1;
    }
    TsBody {
        throw_sites,
        nested_throws: 0,
        calls,
        awaits,
    }
}

/// Check the documented throws against the body. `doc_span` and the body's
/// span are the two citations.
pub fn check(doc: &str, body: &str, doc_span: &str, source_span: &str) -> Verdict {
    check_facts(doc, body_facts(body), doc_span, source_span)
}

/// Check with facts the adapter has already classified. A throw inside a
/// nested function is not this body's site: it cannot escape the outer call,
/// so the claim is `Unknown`, never `Satisfied`.
pub fn check_facts(doc: &str, facts: TsBody, doc_span: &str, source_span: &str) -> Verdict {
    let contract = contract_from_doc(doc);
    if contract.throws.is_empty() {
        return Verdict::Refused("no @throws section".to_string());
    }
    if facts.throw_sites > 0 {
        return Verdict::Satisfied;
    }
    if facts.nested_throws > 0 {
        return Verdict::Refused("a nested function may throw".to_string());
    }
    if facts.calls > 0 || facts.awaits > 0 {
        // The callee may throw; the doc may be right and the body silent.
        return Verdict::Refused("a callee may throw".to_string());
    }
    Verdict::Violated {
        law: "@throws",
        doc_span: doc_span.to_string(),
        source_span: source_span.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_throws_tag_with_a_throw_site_holds() {
        let doc = "/**\n * @throws {RangeError} when empty\n */";
        assert_eq!(contract_from_doc(doc).throws, vec!["RangeError"]);
        let body = "if (xs.length === 0) {\n  throw new RangeError(\"empty\");\n}\nreturn xs[0];";
        assert_eq!(check(doc, body, "doc:1", "line 4"), Verdict::Satisfied);
    }

    #[test]
    fn a_callee_may_throw_so_the_check_refuses() {
        let doc = "/** @throws {Error} when the parse fails */";
        let body = "const data = parse(input);\nreturn data;";
        assert!(matches!(
            check(doc, body, "doc:1", "line 4"),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn a_throws_tag_on_a_body_that_cannot_throw_is_a_violation() {
        let doc = "/** @throws {Error} never */";
        let body = "return 1 + 2;";
        let Verdict::Violated { law, .. } = check(doc, body, "doc:1", "line 4") else {
            panic!("a documented throw that cannot arise must be a violation");
        };
        assert_eq!(law, "@throws");
    }

    #[test]
    fn a_control_keyword_is_not_a_call() {
        // `if (` used to count as a call, so a quiet body with any `if`
        // refused instead of being a violation.
        let doc = "/** @throws {Error} never */";
        let body = "if (x) {\n  return 1;\n}\nreturn 2;";
        let facts = body_facts(body);
        assert_eq!(facts.calls, 0, "{facts:?}");
        assert!(matches!(
            check(doc, body, "doc:1", "line 4"),
            Verdict::Violated { .. }
        ));
    }

    #[test]
    fn a_nested_throw_is_not_the_outer_body_site() {
        let doc = "/** @throws {Error} never */";
        let facts = TsBody {
            throw_sites: 0,
            nested_throws: 1,
            calls: 0,
            awaits: 0,
        };
        assert!(matches!(
            check_facts(doc, facts, "doc:1", "line 4"),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn a_throw_in_a_string_is_data() {
        let body = "const s = \"throw new Error()\";\nreturn s;";
        let facts = body_facts(body);
        assert_eq!(facts.throw_sites, 0);
        assert_eq!(facts.calls, 0);
    }
}
