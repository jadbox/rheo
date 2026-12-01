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

impl Language {
    /// The adapter's own name, for a refusal that must say what it read.
    pub fn name(self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::TypeScript => "TypeScript",
            Language::Python => "Python",
        }
    }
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

/// Whether the engine has a code adapter for this path. The CLI walks with
/// this predicate, so a new language is one arm here, not another list.
pub fn is_code_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("rs" | "ts" | "tsx" | "js" | "mjs" | "cjs" | "py")
    )
}

/// Whether the engine reads this path as prose.
pub fn is_prose_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("md" | "markdown" | "txt")
    )
}

/// One function and whether the explainer accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionAudit {
    pub name: String,
    /// The explanation on success, the named refusal otherwise.
    pub outcome: Result<String, String>,
}

/// The audit report for one code file: a count line and one line per
/// function. The CLI and the service print this same text, so a file cannot
/// read differently on the two surfaces.
pub fn audit_report(path: &Path) -> Result<String, String> {
    if !is_code_path(path) {
        return Err(format!("{} has no code adapter", path.display()));
    }
    let source =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let report = audit(language_of(path), &source);
    let explained = report
        .iter()
        .filter(|function| function.outcome.is_ok())
        .count();
    let mut out = format!(
        "{}: {} functions, {explained} explained, {} refused\n",
        path.display(),
        report.len(),
        report.len() - explained
    );
    for function in &report {
        match &function.outcome {
            Ok(prose) => out.push_str(&format!("  {:<24} explained: {prose}\n", function.name)),
            Err(reason) => out.push_str(&format!("  {:<24} refused: {reason}\n", function.name)),
        }
    }
    Ok(out)
}

/// Every function in `source`, with the explainer's verdict and its reason.
pub fn audit(language: Language, source: &str) -> Vec<FunctionAudit> {
    function_names(language, source)
        .into_iter()
        // A declaration with no body (a trait method, a `declare function`) is
        // not a function to explain. It is skipped, not reported as a refusal:
        // the same file must not count differently from `check`.
        .filter(|name| defined(language, source, name))
        .map(|name| FunctionAudit {
            outcome: explain(language, source, &name),
            name,
        })
        .collect()
}

/// The names an adapter prints for this source. One enumeration serves the
/// audit, `check`, and the name hint, so the tool cannot print a name it
/// cannot then resolve.
pub fn function_names(language: Language, source: &str) -> Vec<String> {
    match language {
        // The same enumeration `check` uses: library functions, not test
        // modules or macro templates, so the two verbs count one file alike.
        Language::Rust => rheo_reason::adapter::library_function_names(source),
        Language::TypeScript => rheo_ts::function_names(source),
        Language::Python => rheo_reason::code_py::function_names(source),
    }
}

/// The qualified forms a bare member name could mean (`put` ->
/// `PriceCache.put`). The audit prints the qualified name, so a refusal that
/// names it is the difference between a dead end and the string to type.
/// Silent when the bare name is itself a function, or nothing ends in it.
pub fn name_hint(language: Language, source: &str, wanted: &str) -> Option<String> {
    if wanted.contains('.') || wanted.contains("::") {
        return None;
    }
    let names = function_names(language, source);
    if names.iter().any(|name| name == wanted) {
        return None;
    }
    let suffix_dot = format!(".{wanted}");
    let suffix_colon = format!("::{wanted}");
    let mut matches: Vec<&str> = names
        .iter()
        .filter(|name| name.ends_with(&suffix_dot) || name.ends_with(&suffix_colon))
        .map(String::as_str)
        .collect();
    matches.sort_unstable();
    matches.dedup();
    match matches.as_slice() {
        [] => None,
        [only] => Some(format!("did you mean `{only}`?")),
        many => Some(format!(
            "did you mean one of {}?",
            many.iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// One refusal for an unknown function name: the context the caller knows
/// (a file, or `this source`) and, when the adapter can see it, the qualified
/// form the audit printed. Every verb that takes a name calls this, so `check`,
/// `optimize`, `edit`, `write`, and `explain` cannot phrase one miss two ways.
pub fn not_a_function(language: Language, source: &str, name: &str, context: &str) -> String {
    let base = format!("`{name}` is not a function in {context}");
    match name_hint(language, source, name) {
        Some(hint) => format!("{base}; {hint}"),
        None => base,
    }
}

/// Whether the file has a definition with a body under this name.
fn defined(language: Language, source: &str, name: &str) -> bool {
    match language {
        Language::Rust => rheo_reason::adapter::function_slice(source, name).is_some(),
        Language::TypeScript => rheo_ts::function_range(source, name).is_some(),
        Language::Python => true,
    }
}

/// Explain the function `name` in `source` with the language's adapter. A
/// name the adapter cannot see refuses through the one miss message, so a
/// bare member name is never answered with a dead end.
pub fn explain(language: Language, source: &str, name: &str) -> Result<String, String> {
    if !defined(language, source, name) {
        return Err(not_a_function(language, source, name, "the file"));
    }
    match language {
        Language::Rust => rheo_reason::adapter::function_slice(source, name)
            .ok_or_else(|| not_a_function(language, source, name, "the file"))
            .and_then(rheo_reason::code_prose::explain_function),
        Language::TypeScript => rheo_ts::explain_function(source, name),
        Language::Python => rheo_reason::code_py::explain_function(source, name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_less_declaration_is_not_a_refusal() {
        let source = "trait T {\n    fn f(&self) -> i64;\n}\n\npub fn g() -> i64 {\n    1\n}\n";
        let audit = audit(Language::Rust, source);
        let names: Vec<&str> = audit.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["g"], "{names:?}");
        assert!(audit[0].outcome.is_ok(), "{:?}", audit[0].outcome);
    }

    #[test]
    fn a_bare_member_name_hints_the_qualified_name_the_audit_prints() {
        let source = "class PriceCache {\n  put(symbol: string) {}\n}\n";
        assert_eq!(
            name_hint(Language::TypeScript, source, "put").as_deref(),
            Some("did you mean `PriceCache.put`?")
        );
        assert_eq!(
            not_a_function(Language::TypeScript, source, "put", "this source"),
            "`put` is not a function in this source; did you mean `PriceCache.put`?"
        );
        // A name already the tool's own, and one nothing ends in, are silent.
        assert_eq!(
            name_hint(Language::TypeScript, source, "PriceCache.put"),
            None
        );
        assert_eq!(name_hint(Language::TypeScript, source, "missing"), None);
    }

    #[test]
    fn the_walk_predicates_name_every_adapter() {
        use std::path::Path;
        for path in ["a.rs", "a.ts", "a.tsx", "a.js", "a.mjs", "a.cjs", "a.py"] {
            assert!(is_code_path(Path::new(path)), "{path} is code");
            assert!(!is_prose_path(Path::new(path)), "{path} is not prose");
        }
        for path in ["a.md", "a.markdown", "a.txt"] {
            assert!(is_prose_path(Path::new(path)), "{path} is prose");
            assert!(!is_code_path(Path::new(path)), "{path} is not code");
        }
        assert!(!is_code_path(Path::new("a.json")));
    }
}
