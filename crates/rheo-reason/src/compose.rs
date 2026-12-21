//! Domain-neutral book-law composition: lowers any source-attested algebraic
//! law (Clifford algebra, calculus, physics, finance) into `CoreIR` and emits a
//! cited, testable Rust realization.
//!
//! Zero domain hardcoding: the engine knows only typed parameters, named
//! output expressions, verifiable law assertions, and mandatory source
//! citations (`Observed` provenance).

use crate::core_ir::{CoreIR, Law, Node};

/// One source-attested book law (equation + provenance + verifiable assertions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookLaw {
    pub name: String,
    pub source_doc: String,
    pub page: usize,
    pub quote: String,
    pub params: Vec<(String, String)>,
    pub return_type: String,
    pub bindings: Vec<(String, String)>,
    pub result_expr: String,
    /// Executable Rust assertions verifying the book's algebraic invariants.
    pub assertions: Vec<(String, String)>,
}

impl BookLaw {
    /// Lower the book law into the shared 8-primitive `CoreIR`.
    pub fn lower(&self) -> CoreIR {
        let mut steps: Vec<CoreIR> = self
            .bindings
            .iter()
            .map(|(name, expr)| CoreIR {
                node: Node::Let {
                    name: name.clone(),
                    value: Box::new(CoreIR::lit(expr.clone())),
                    body: Box::new(CoreIR::lit("()")),
                },
                span: None,
            })
            .collect();
        steps.push(CoreIR::app(
            format!("return:{}", self.name),
            vec![CoreIR::lit(self.result_expr.clone())],
        ));
        CoreIR {
            node: Node::Law(Law {
                quantifiers: self.params.iter().map(|(p, _)| p.clone()).collect(),
                guard: None,
                body: Box::new(CoreIR {
                    node: Node::Seq(steps),
                    span: None,
                }),
                modality: "observed".to_string(),
                interval: Some((self.page, self.page)),
                span: None,
            }),
            span: None,
        }
    }

    /// Emit a self-contained, cited Rust module implementing this book law,
    /// including `#[cfg(test)]` checks for every declared invariant.
    pub fn emit_rust(&self) -> Result<String, String> {
        if self.name.is_empty()
            || !self
                .name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("invalid law name `{}`", self.name));
        }
        if self.source_doc.trim().is_empty() || self.quote.trim().is_empty() {
            return Err("a book law requires a non-empty source document and quote".to_string());
        }
        let params: String = self
            .params
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut out = String::new();
        out.push_str(&format!(
            "/// Synthesized from {} p{} [Observed].\n",
            self.source_doc, self.page
        ));
        out.push_str(&format!(
            "/// Quote: \"{}\"\n",
            self.quote.replace('\n', " ")
        ));
        out.push_str(&format!(
            "pub fn {}({params}) -> {} {{\n",
            self.name, self.return_type
        ));
        for (name, expr) in &self.bindings {
            out.push_str(&format!("    let {name} = {expr};\n"));
        }
        out.push_str(&format!("    {}\n}}\n", self.result_expr));
        if !self.assertions.is_empty() {
            out.push_str("\n#[cfg(test)]\nmod tests {\n    use super::*;\n");
            for (test_name, body) in &self.assertions {
                out.push_str(&format!(
                    "\n    #[test]\n    fn {test_name}() {{\n        {body}\n    }}\n"
                ));
            }
            out.push_str("}\n");
        }
        Ok(out)
    }
}

/// Extract a single domain-neutral `BookLaw` from a clean algebraic equation
/// line (`lhs = rhs`, e.g. `F = m * a`, `scalar = a1 * b1 + a2 * b2`,
/// `profit = revenue - cost`). Refuses prose sentences, comparisons (`==`/`<=`),
/// constant-only assignments (`x = 5`), and self-referential updates.
/// Returns the value when `trimmed.split_once('=').is_some() && parse_arithmetic_rhs(rhs).is_some() && !(rhs_raw.contains('=')) && !(!is_ident(lhs)) && !(!has_op || vars.is_empty() || vars.iter().any(|v| v == lhs))`, or `None` otherwise.
pub fn extract_equation_law(source_doc: &str, page: usize, line: &str) -> Option<BookLaw> {
    let trimmed = line.trim().trim_end_matches(['.', ',', ';']);
    if trimmed.contains("==")
        || trimmed.contains("!=")
        || trimmed.contains("<=")
        || trimmed.contains(">=")
    {
        return None;
    }
    let (lhs_raw, rhs_raw) = trimmed.split_once('=')?;
    if rhs_raw.contains('=') {
        return None;
    }
    let lhs = lhs_raw.trim();
    if !is_ident(lhs) {
        return None;
    }
    let rhs = rhs_raw.trim();
    let (vars, has_op) = parse_arithmetic_rhs(rhs)?;
    if !has_op || vars.is_empty() || vars.iter().any(|v| v == lhs) {
        return None;
    }
    let fn_name = format!("compute_{}", lhs.to_ascii_lowercase());
    Some(BookLaw {
        name: fn_name,
        source_doc: source_doc.to_string(),
        page,
        quote: trimmed.to_string(),
        params: vars.into_iter().map(|v| (v, "f64".to_string())).collect(),
        return_type: "f64".to_string(),
        bindings: vec![(lhs.to_string(), rhs.to_string())],
        result_expr: lhs.to_string(),
        assertions: Vec::new(),
    })
}

/// Walk any plain-text book (split on form-feed `\x0c` pages) and extract
/// every clean algebraic equation into a cited `BookLaw`.
pub fn extract_laws_from_text(source_doc: &str, text: &str) -> Vec<BookLaw> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (idx, page_text) in text.split('\x0c').enumerate() {
        let page = idx + 1;
        for line in page_text.lines() {
            if let Some(law) = extract_equation_law(source_doc, page, line)
                && seen.insert((law.name.clone(), law.quote.clone()))
            {
                out.push(law);
            }
        }
    }
    out
}

fn is_ident(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Validate that `rhs` is a pure arithmetic expression over ASCII identifiers,
/// numbers, `+ - * /`, and balanced parentheses (no adjacent identifiers, so
/// prose sentences are rejected). Returns `(ordered_unique_vars, has_operator)`.
fn parse_arithmetic_rhs(rhs: &str) -> Option<(Vec<String>, bool)> {
    let bytes = rhs.as_bytes();
    let mut i = 0;
    let mut vars = Vec::new();
    let mut has_op = false;
    let mut depth = 0i32;
    let mut expect_value = true;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'(' {
            if !expect_value {
                return None;
            }
            depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            if expect_value || depth == 0 {
                return None;
            }
            depth -= 1;
            i += 1;
            continue;
        }
        if matches!(b, b'+' | b'-' | b'*' | b'/') {
            if expect_value {
                // Allow unary minus before a value.
                if b != b'-' {
                    return None;
                }
            } else {
                has_op = true;
                expect_value = true;
            }
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            if !expect_value {
                return None;
            }
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &rhs[start..i];
            if !vars.iter().any(|v| v == ident) {
                vars.push(ident.to_string());
            }
            expect_value = false;
            continue;
        }
        if b.is_ascii_digit() {
            if !expect_value {
                return None;
            }
            let mut dots = 0;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                if bytes[i] == b'.' {
                    dots += 1;
                    if dots > 1 {
                        return None;
                    }
                }
                i += 1;
            }
            expect_value = false;
            continue;
        }
        return None;
    }

    if depth != 0 || expect_value {
        return None;
    }
    Some((vars, has_op))
}
