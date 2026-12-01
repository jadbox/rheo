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

/// A verb an adapter answers. Capability is declared once, in [`adapter_for`],
/// so a refusal names what the adapter has instead of guessing from an
/// extension list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Read,
    Check,
    Optimize,
    Rebuild,
    Synthesize,
}

impl Verb {
    /// The lowercase name a refusal quotes (`no `check` pass`).
    pub fn name(self) -> &'static str {
        match self {
            Verb::Read => "read",
            Verb::Check => "check",
            Verb::Optimize => "optimize",
            Verb::Rebuild => "rebuild",
            Verb::Synthesize => "synthesize",
        }
    }

    fn third_person(self) -> &'static str {
        match self {
            Verb::Read => "reads",
            Verb::Check => "checks",
            Verb::Optimize => "optimizes",
            Verb::Rebuild => "rebuilds",
            Verb::Synthesize => "synthesizes",
        }
    }
}

/// One source adapter: the reader language it projects to, and the verbs it
/// answers. `language` is `None` for source the engine recognises but does not
/// read; `verbs` is then empty and the adapter still has a name to report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    pub name: &'static str,
    pub language: Option<Language>,
    pub verbs: &'static [Verb],
}

impl Adapter {
    pub fn has(self, verb: Verb) -> bool {
        self.verbs.contains(&verb)
    }

    /// `<Name> <verbs it has>`: the true half of a capability refusal.
    /// `Python reads`, `Go has no adapter yet`.
    pub fn capabilities(self) -> String {
        let mut names = self.verbs.iter().map(|verb| verb.third_person());
        let Some(first) = names.next() else {
            return format!("{} has no adapter yet", self.name);
        };
        let tail: Vec<&str> = names.collect();
        if tail.is_empty() {
            format!("{} {first}", self.name)
        } else {
            format!("{} {first}, {}", self.name, tail.join(", "))
        }
    }
}

const NONE: &[Verb] = &[];
const ALL: &[Verb] = &[
    Verb::Read,
    Verb::Check,
    Verb::Optimize,
    Verb::Rebuild,
    Verb::Synthesize,
];

/// The one table: extension -> adapter. An extension absent here is not source
/// (config, data, docs, images). A recognised source with no reader still names
/// itself, so a walk reports what it cannot read instead of omitting it.
const ADAPTERS: &[(&[&str], Adapter)] = &[
    (
        &["rs"],
        Adapter {
            name: "Rust",
            language: Some(Language::Rust),
            verbs: ALL,
        },
    ),
    (
        &["ts", "tsx", "js", "mjs", "cjs"],
        Adapter {
            name: "TypeScript",
            language: Some(Language::TypeScript),
            verbs: ALL,
        },
    ),
    (
        &["py"],
        Adapter {
            name: "Python",
            language: Some(Language::Python),
            // The Python emitter consumes the shared body IR; `check`,
            // `write`, and `optimize` are the passes it joins.
            verbs: &[Verb::Read, Verb::Check, Verb::Synthesize, Verb::Optimize],
        },
    ),
    unread(&["go"], "Go"),
    unread(&["c"], "C"),
    unread(&["cc", "cpp", "hpp"], "C++"),
    unread(&["h"], "C"),
    unread(&["java"], "Java"),
    unread(&["rb"], "Ruby"),
    unread(&["php"], "PHP"),
    unread(&["cs"], "C#"),
    unread(&["swift"], "Swift"),
    unread(&["kt"], "Kotlin"),
    unread(&["scala"], "Scala"),
];

/// A recognised source with no reader: it names its language and answers
/// nothing, so every verb refuses with a true clause.
const fn unread(
    extensions: &'static [&'static str],
    name: &'static str,
) -> (&'static [&'static str], Adapter) {
    (
        extensions,
        Adapter {
            name,
            language: None,
            verbs: NONE,
        },
    )
}

/// The adapter for this path, or `None` when the path is not source. This is
/// the verb table: a capability question is answered here, never by a second
/// extension list.
pub fn adapter_for(path: &Path) -> Option<Adapter> {
    let extension = path.extension().and_then(|ext| ext.to_str())?;
    ADAPTERS
        .iter()
        .find(|(extensions, _)| extensions.contains(&extension))
        .map(|(_, adapter)| *adapter)
}

/// Whether the engine has a code adapter for this path. The CLI walks with
/// this predicate, so a new language is one arm here, not another list. It
/// agrees with `adapter_for(path).language.is_some()`.
pub fn is_code_path(path: &Path) -> bool {
    adapter_for(path).is_some_and(|adapter| adapter.language.is_some())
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
    let Some(adapter) = adapter_for(path) else {
        return Err(format!("{} has no code adapter", path.display()));
    };
    let no_read = || {
        format!(
            "{}: no `read` pass for {}; {}",
            path.display(),
            adapter.name,
            adapter.capabilities()
        )
    };
    let Some(language) = adapter.language.filter(|_| adapter.has(Verb::Read)) else {
        return Err(no_read());
    };
    let source =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let report = audit(language, &source);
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

/// The body's own refusal fact: a loop that calls an effect and has no handler
/// around it. Earlier iterations are not undone by this body, so a failure is
/// a partial effect. The statement is read from the source, not guessed from a
/// method name; a handler inside the loop or enclosing it is silent.
pub fn body_contract(language: Language, source: &str, name: &str) -> Option<String> {
    let body = function_body(language, source, name)?;
    let (start, block) = loop_block(&body)?;
    if enclosing_try(&body, start) {
        return None;
    }
    let call = uncaught_call(language, &block)?;
    Some(format!(
        "a failure at `{call}` is not caught here; the earlier iterations are not undone by this body"
    ))
}

/// The declaration's own contract: how many arguments a caller supplies and the
/// kind of value the function returns. The sentence states the mechanism; this
/// states what a caller may rely on without reading it. A return type outside
/// the shared kind table is a named refusal, never a guess.
pub fn declaration_contract(
    language: Language,
    source: &str,
    name: &str,
) -> Result<String, String> {
    use rheo_reason::signature::declared;
    let found = match language {
        Language::Rust => {
            let slice = rheo_reason::adapter::function_slice(source, name)
                .ok_or_else(|| format!("no source declaration for `{name}`"))?;
            let open = slice
                .find('{')
                .ok_or_else(|| format!("`{name}` has no body"))?;
            declared(name, &slice[..open], true, true).map_err(|reason| reason.label())?
        }
        Language::TypeScript => {
            let (start, end) = rheo_ts::function_range(source, name)
                .ok_or_else(|| format!("no source declaration for `{name}`"))?;
            let header = rheo_ts::function_header(&source[start..end])
                .ok_or_else(|| format!("`{name}` has no declaration"))?;
            // TypeScript infers an unannotated return: that is not `()`.
            declared(name, &header, false, false).map_err(|reason| reason.label())?
        }
        Language::Python => {
            let (start, _end) = rheo_reason::code_py::function_range(source, name)
                .ok_or_else(|| format!("no source declaration for `{name}`"))?;
            let rest = &source[start..];
            // The `def` line is the declaration; the trailing `:` opens the
            // body, not part of the return annotation.
            let header = rest.lines().next().unwrap_or(rest).trim_end();
            let header = header.strip_suffix(':').unwrap_or(header);
            declared(name, header, true, false).map_err(|reason| reason.label())?
        }
    };
    let arguments = match found.arity {
        0 => "no arguments".to_string(),
        1 => "1 argument".to_string(),
        count => format!("{count} arguments"),
    };
    // A constructor has no return annotation by the language's own rule: it
    // returns the instance of its class. The qualified name carries the class,
    // so the contract is attested, not inferred from the body.
    if language == Language::TypeScript {
        if let Some(class) = name.strip_suffix(".constructor") {
            return Ok(format!("takes {arguments}; returns a new `{class}`"));
        }
        if name == "constructor" {
            return Ok(format!("takes {arguments}; returns a new instance"));
        }
    }
    // The declaration's own type is the contract; the kind table is the review's
    // comparison, not a label that hides `Task[]` behind a refusal.
    let value = if found.ret_text.is_empty() {
        if language == Language::Rust {
            // Rust's absent annotation is `()`.
            "returns nothing".to_string()
        } else if language == Language::Python {
            // An unannotated Python return is the language's own unknown, not
            // a refusal: the declaration truly says nothing.
            "no declared return".to_string()
        } else {
            return Err(format!("`{name}` declares no return type"));
        }
    } else if found.ret_text.trim() == "()" {
        "returns nothing".to_string()
    } else {
        format!(
            "returns `{}`",
            found
                .ret_text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    Ok(format!("takes {arguments}; {value}"))
}

/// The declaration's signature and source line for `name`, through the one
/// declaration parser. Rust reads the `fn` header; TypeScript reads the
/// function's own header, where an absent annotation is inferred rather than
/// unit.
pub fn declaration_signature(
    language: Language,
    source: &str,
    name: &str,
) -> Result<(rheo_reason::signature::Signature, usize), String> {
    use rheo_reason::signature::{SignatureRefusal, from_declared, from_source};
    match language {
        Language::Rust => from_source(source, name).map_err(|reason| reason.label()),
        Language::TypeScript => {
            let (start, end) = rheo_ts::function_range(source, name)
                .ok_or_else(|| SignatureRefusal::NoSource(name.to_string()).label())?;
            let header = rheo_ts::function_header(&source[start..end])
                .ok_or_else(|| SignatureRefusal::NoSource(name.to_string()).label())?;
            let line = source[..start].matches('\n').count() + 1;
            from_declared(name, &header, false)
                .map(|signature| (signature, line))
                .map_err(|reason| reason.label())
        }
        Language::Python => Err("Python has no declaration contract yet".to_string()),
    }
}

/// Compare a document claim against a declaration in any adapter. The
/// language supplies the signature; the shared kind table decides the verdict.
/// A return type outside the table is a named refusal, never a guess.
pub fn compare_declared_claim(
    language: Language,
    claim: &rheo_reason::signature::PartialSignature,
    source: &str,
    doc_span: &str,
) -> rheo_reason::signature::Verdict {
    match declaration_signature(language, source, &claim.name) {
        Ok((signature, line)) => {
            rheo_reason::signature::compare_known(claim, &signature, line, doc_span)
        }
        Err(reason) => rheo_reason::signature::Verdict::Refusal(reason),
    }
}

/// The body between a function's braces. A declaration without a block has no
/// body. The Rust slice begins at `fn`, so its first brace is the body; a
/// TypeScript declaration may carry an object return type or destructured
/// parameters, so its own header decides where the body opens.
pub fn function_body(language: Language, source: &str, name: &str) -> Option<String> {
    let (slice, open) = match language {
        Language::Rust => {
            let slice = rheo_reason::adapter::function_slice(source, name)?;
            let open = slice.find('{')?;
            (slice, open)
        }
        Language::TypeScript => {
            let (start, end) = rheo_ts::function_range(source, name)?;
            let slice = source.get(start..end)?;
            let declaration = rheo_ts::function_declaration(slice)?;
            let after = slice.find(declaration)? + declaration.len();
            (slice, after + slice[after..].find('{')?)
        }
        Language::Python => return None,
    };
    let close = matching_brace(slice, open)?;
    (open < close).then(|| slice[open + 1..close].to_string())
}

/// The first `for`/`while` block and its byte offset in the body.
fn loop_block(body: &str) -> Option<(usize, String)> {
    let mut offset = 0usize;
    for line in body.split_inclusive('\n') {
        let text = line.trim_start();
        if text.starts_with("for ") || text.starts_with("while ") {
            let open = offset + body[offset..].find('{')?;
            let close = matching_brace(body, open)?;
            return Some((offset, body[open + 1..close].to_string()));
        }
        offset += line.len();
    }
    None
}

/// Whether a `try` block encloses the loop (its handler already owns the
/// failure). A `try` before or after the loop is a different statement.
fn enclosing_try(body: &str, loop_start: usize) -> bool {
    let mut from = 0usize;
    while let Some(at) = body[from..].find("try") {
        let at = from + at;
        let after = at + 3;
        if body[..at]
            .chars()
            .last()
            .is_none_or(|ch| !ch.is_alphanumeric() && ch != '_')
            && let Some(open) = body[after..].find('{').map(|offset| after + offset)
            && let Some(close) = matching_brace(body, open)
            && at < loop_start
            && loop_start < close
        {
            return true;
        }
        from = after;
    }
    false
}

fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// The first fallible call in the loop with no handler in the block. A Rust
/// failure is attested by propagation (`?` or `try!`), never guessed from a
/// name: `HashMap::insert` returns `()` and cannot fail, and naming it would
/// invent a contract the source does not carry. A TypeScript exception is
/// untyped, so any call is a possible failure point.
fn uncaught_call(language: Language, block: &str) -> Option<String> {
    if ["try", "catch", "except"]
        .iter()
        .any(|cue| block.contains(cue))
    {
        return None;
    }
    if language == Language::Rust {
        return propagated_call(block);
    }
    for line in block.lines() {
        let text = line.trim();
        if text.is_empty()
            || [
                "if ", "for ", "while ", "return ", "let ", "const ", "}", "{",
            ]
            .iter()
            .any(|cue| text.starts_with(cue))
        {
            continue;
        }
        if text.contains('(') {
            return Some(text.trim_end_matches(';').trim().to_string());
        }
    }
    None
}

/// The expression whose failure the source propagates: `?` outside a string,
/// or a `try!(…)`. The call is named as the source writes it, without the
/// binding that receives it.
fn propagated_call(block: &str) -> Option<String> {
    if let Some(at) = block.find("try!(") {
        let start = at + "try!(".len();
        let close = block[start..].find(')')?;
        return Some(block[start..start + close].trim().to_string());
    }
    let mask = rheo_reason::adapter::code_mask(block);
    let at = block
        .char_indices()
        .find(|(at, ch)| *ch == '?' && mask.get(*at).copied().unwrap_or(false))
        .map(|(at, _)| at)?;
    let before = block[..at].trim_end();
    let start = ["= ", ", ", "; ", "{ ", "return "]
        .iter()
        .filter_map(|separator| before.rfind(separator).map(|at| at + separator.len()))
        .max()
        .unwrap_or(0);
    let call = before[start..].trim();
    (!call.is_empty()).then(|| call.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ts_constructor_returns_its_class() {
        // A constructor has no return annotation by rule; the instance is the
        // contract, and the qualified name carries the class.
        let source = "export class E {\n  constructor(name: string, code: number) {\n    this.name = name;\n  }\n}\n";
        assert_eq!(
            declaration_contract(Language::TypeScript, source, "E.constructor").as_deref(),
            Ok("takes 2 arguments; returns a new `E`")
        );
    }

    #[test]
    fn a_python_declaration_states_its_own_contract() {
        let source = "def squares(values):\n    return [value * value for value in values]\n";
        assert_eq!(
            declaration_contract(Language::Python, source, "squares").as_deref(),
            Ok("takes 1 argument; no declared return")
        );
        let source = "def count(self, xs: list[int]) -> int:\n    return len(xs)\n";
        assert_eq!(
            declaration_contract(Language::Python, source, "count").as_deref(),
            Ok("takes 1 argument; returns `int`")
        );
    }

    #[test]
    fn a_declaration_states_its_own_contract() {
        let source = "pub fn with(pairs: &[(&str, u32)]) -> Result<MemoryStock, OrderError> { Ok(MemoryStock::new()) }";
        assert_eq!(
            declaration_contract(Language::Rust, source, "with").as_deref(),
            Ok("takes 1 argument; returns `Result<MemoryStock, OrderError>`")
        );
        let source =
            "impl S {\n    fn is_empty(&self) -> bool {\n        self.lines.is_empty()\n    }\n}";
        assert_eq!(
            declaration_contract(Language::Rust, source, "is_empty").as_deref(),
            Ok("takes no arguments; returns `bool`")
        );
        // A record is outside the kind table: a named refusal, not a guess.
        let source = "impl S {\n    fn lines(&self) -> &[Line] {\n        &self.lines\n    }\n}";
        // A container is quoted, not hidden behind a kind it is not.
        assert_eq!(
            declaration_contract(Language::Rust, source, "lines").as_deref(),
            Ok("takes no arguments; returns `&[Line]`")
        );
        assert_eq!(
            declaration_contract(Language::Python, "def f(x):\n    return x\n", "f").as_deref(),
            Ok("takes 1 argument; no declared return")
        );
    }

    #[test]
    fn a_rust_failure_point_is_a_propagated_call_only() {
        // An ordinary call in a loop cannot fail; naming it invents a contract.
        let source = "fn f(xs: &[i64]) { for x in xs { map.insert(*x, 0); } }";
        assert_eq!(body_contract(Language::Rust, source, "f"), None);
        // A `let` whose `?` propagates names the call, not the binding.
        let source = "fn f(raw: &str) -> Result<()> { for part in raw.split(',') { let sku = parse(part)?; map.insert(sku, 0); } Ok(()) }";
        assert_eq!(
            body_contract(Language::Rust, source, "f").as_deref(),
            Some(
                "a failure at `parse(part)` is not caught here; the earlier iterations are not undone by this body"
            )
        );
    }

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

    #[test]
    fn the_registry_is_the_one_verb_table() {
        use std::path::Path;
        let all = &[
            Verb::Read,
            Verb::Check,
            Verb::Optimize,
            Verb::Rebuild,
            Verb::Synthesize,
        ];
        for path in ["a.rs", "a.ts", "a.tsx", "a.js", "a.mjs", "a.cjs"] {
            let adapter = adapter_for(Path::new(path)).unwrap_or_else(|| panic!("{path}"));
            assert_eq!(adapter.verbs, &all[..], "{path}");
            assert!(adapter.has(Verb::Read), "{path} reads");
            // The walk predicate and the registry cannot drift.
            assert_eq!(is_code_path(Path::new(path)), adapter.language.is_some());
        }
        let python = adapter_for(Path::new("a.py")).expect("Python reads");
        assert_eq!(python.language, Some(Language::Python));
        assert_eq!(
            python.verbs,
            &[Verb::Read, Verb::Check, Verb::Synthesize, Verb::Optimize][..]
        );
        assert_eq!(
            python.capabilities(),
            "Python reads, checks, synthesizes, optimizes"
        );

        for path in ["a.go", "a.c", "a.cc", "a.cpp", "a.h", "a.hpp", "a.java"] {
            let adapter = adapter_for(Path::new(path)).unwrap_or_else(|| panic!("{path}"));
            assert!(adapter.language.is_none(), "{path} has no reader");
            assert!(adapter.verbs.is_empty(), "{path} answers no verb");
            assert!(!is_code_path(Path::new(path)), "{path} is unread");
            assert!(
                adapter.capabilities().ends_with("has no adapter yet"),
                "{path}: {}",
                adapter.capabilities()
            );
        }

        // Config, data, and documents are not source: no adapter at all.
        for path in [
            "a.toml", "a.lock", "a.json", "a.yaml", "a.md", "a.txt", "a.pdf",
        ] {
            assert!(adapter_for(Path::new(path)).is_none(), "{path}");
        }
    }
}
