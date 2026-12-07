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
        out.push_str(&format!("/// Quote: \"{}\"\n", self.quote.replace('\n', " ")));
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
