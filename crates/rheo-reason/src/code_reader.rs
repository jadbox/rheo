//! One entry for a source file: its language and its body explainer.
//!
//! The laws are shared; a language is a syntax adapter. Adding a language
//! means one arm here and one adapter module, not another route.

use std::path::Path;

/// The source languages the body explainer reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
    Python,
}

/// A file's language from its extension. An unknown extension is Rust: the
/// first adapter, and the one the CLI's contract paths already assume.
pub fn language_of(path: &Path) -> Language {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("ts" | "tsx" | "js" | "mjs" | "cjs") => Language::TypeScript,
        Some("py") => Language::Python,
        _ => Language::Rust,
    }
}

/// One function and whether the explainer accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionAudit {
    pub name: String,
    /// The explanation on success, the named refusal otherwise.
    pub outcome: Result<String, String>,
}

/// Every function in `source`, with the explainer's verdict and its reason.
pub fn audit(language: Language, source: &str) -> Vec<FunctionAudit> {
    let names = match language {
        Language::Rust => crate::code_source::function_names(source),
        Language::TypeScript => crate::code_ts::function_names(source),
        Language::Python => crate::code_py::function_names(source),
    };
    names
        .into_iter()
        .map(|name| FunctionAudit {
            outcome: explain(language, source, &name),
            name,
        })
        .collect()
}

/// Explain the function `name` in `source` with the language's adapter.
pub fn explain(language: Language, source: &str, name: &str) -> Result<String, String> {
    match language {
        Language::Rust => crate::code_source::function_slice(source, name)
            .ok_or_else(|| format!("no function `{name}` in the file"))
            .and_then(crate::code_prose::explain_function),
        Language::TypeScript => crate::code_ts::explain_function(source, name),
        Language::Python => crate::code_py::explain_function(source, name),
    }
}
