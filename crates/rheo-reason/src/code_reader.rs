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
