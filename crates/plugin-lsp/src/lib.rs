//! Language Server Protocol plugin: read and edit code through rust-analyzer.
//!
//! This crate is independent of `plugin-bash`. It owns the LSP session, the
//! language profile, and a clause planner for code queries and edits. Edits are
//! `plugin-api` steps; the CLI host composes them with shell steps in prompt
//! order.

mod api;
mod client;
pub use client::range_value;
pub mod compact;
pub mod constants;
pub mod dead_code;
pub mod json;
mod merge;
mod mutate;
mod profile;
pub mod resolve;
mod search;
mod tested;
mod text;
pub mod workspace;

pub use api::{ApiCandidate, ApiProbe, discover_api, discover_api_with};
pub use client::{Budget, CodeAction, FUNCTION, Hover, METHOD, Session, Symbol, kind_name, uri_path};

/// Whether a usable TypeScript server exists (a classic `tsserver.js`):
/// TypeScript 7 ships none, so a caller must skip rather than fail.
/// Returns `true` when `profile::tsserver_path(root)` is present.
pub fn typescript_server_available(root: &Path) -> bool {
    profile::tsserver_path(root).is_some()
}
pub use compact::{
    CodeCompactReport, CodeEdit, DeadCodeItem, DispatchBranch, DispatchFunctionReport, FunctionRef,
    ImplDiffKind, ImplGroup, PubReachabilityItem, ReachabilityStatus, SkeletonGroup, SuggestedFix,
    apply_edits_in_place, apply_edits_to_copy, compact_file, compact_workspace,
    compact_workspace_with, condensed_code_path, preview_edits, proposed_edits,
};
pub use constants::{ConstItem, extract_constants};
pub use dead_code::{
    DeadCodeLedger, DeadCut, DeadFileCandidate, DeadFunctionCandidate, analyze_dead_code,
};
pub use merge::{bind_symbol, merge_patch};
pub use profile::{GO, LanguageProfile, PYTHON, RUST, TYPESCRIPT, detect};
pub use resolve::{
    ApiNeed, ApiScope, ResolvedApi, need_from_spec, resolve_api, resolve_api_excluding,
    resolve_api_with_profile, resolve_best, resolve_best_excluding,
};
pub use workspace::WorkspaceIndex;
use std::path::{Path, PathBuf};

use plugin_api::{strip_prefix_ci, unquote};

pub use plugin_api::{
    Applied, EditStep, FileEdit, Json, Plan, Position, Range, ReportStep, StepHost, StepKind,
    StepOutcome, TextEdit, apply, apply_edits, apply_many, edit_plan, make_file_edit, one, position_of,
};
pub use search::{FunctionMatch, Located, find_functions};
pub use tested::{TestedFunction, TestedReport, scan_file, scan_sources, scan_workspace};

/// A read-only result: symbol lists, definitions, or formatting status.
#[derive(Debug, Clone)]
pub struct Report {
    pub title: String,
    pub lines: Vec<String>,
}

/// A planned code edit. Files and ranges come from the language server.
impl StepKind for Report {
    fn kind(&self) -> &'static str {
        "report"
    }

    fn is_read_only(&self) -> bool {
        true
    }

    fn preview(&self) -> Vec<String> {
        let mut lines = vec![self.title.clone()];
        lines.extend(self.lines.iter().take(20).cloned());
        lines
    }

    fn json(&self) -> Json {
        Json::object(vec![
            ("kind", Json::string("report")),
            ("title", Json::string(&self.title)),
            (
                "lines",
                Json::array(self.lines.iter().map(Json::string).collect()),
            ),
        ])
    }

    fn execute(&self, _host: &mut dyn StepHost) -> Result<StepOutcome, String> {
        Ok(StepOutcome::ok())
    }
}

impl StepKind for Located {
    fn kind(&self) -> &'static str {
        "located"
    }

    fn is_read_only(&self) -> bool {
        true
    }

    fn preview(&self) -> Vec<String> {
        let mut lines = vec![format!("functions containing {:?}", self.literal)];
        lines.extend(self.lines());
        lines
    }

    fn json(&self) -> Json {
        let functions: Vec<Json> = self
            .functions
            .iter()
            .map(|function| {
                let hits: Vec<Json> = function
                    .hits
                    .iter()
                    .map(|(line, text)| {
                        Json::object(vec![
                            ("line", Json::number(*line + 1)),
                            ("text", Json::string(text)),
                        ])
                    })
                    .collect();
                Json::object(vec![
                    ("file", Json::string(function.file.display().to_string())),
                    ("name", Json::string(&function.name)),
                    ("kind", Json::number(function.kind)),
                    ("kind_name", Json::string(crate::kind_name(function.kind))),
                    (
                        "container",
                        function
                            .container
                            .as_ref()
                            .map(Json::string)
                            .unwrap_or(Json::Null),
                    ),
                    ("start_line", Json::number(function.start_line + 1)),
                    ("end_line", Json::number(function.end_line + 1)),
                    (
                        "docs",
                        function
                            .docs
                            .as_ref()
                            .map(Json::string)
                            .unwrap_or(Json::Null),
                    ),
                    ("body", Json::string(&function.body)),
                    ("body_truncated", Json::bool(function.body_truncated)),
                    ("hits", Json::array(hits)),
                ])
            })
            .collect();
        Json::object(vec![
            ("kind", Json::string("located")),
            ("line_base", Json::number(1)),
            ("literal", Json::string(&self.literal)),
            ("functions", Json::array(functions)),
            (
                "notes",
                Json::array(self.notes.iter().map(Json::string).collect()),
            ),
        ])
    }

    fn execute(&self, _host: &mut dyn StepHost) -> Result<StepOutcome, String> {
        Ok(StepOutcome::ok())
    }
}

/// Whether any clause in `prompt` is an LSP clause. Cheap: no server.
/// Whether every detected clause is a read-only LSP query (`describe`,
/// `list`, `where`, `find`) with no mutation clause. Used by read-only `ask`.
pub fn read_only_query(prompt: &str) -> bool {
    let clauses = plugin_api::split_clauses(prompt.trim(), &|clause| {
        let clause = clause.trim();
        read_only_clause(clause) || mutating_clause(clause)
    });
    !clauses.is_empty()
        && clauses
            .iter()
            .all(|clause| read_only_clause(clause.trim()) && !mutating_clause(clause.trim()))
}

fn read_only_clause(clause: &str) -> bool {
    parse_describe(clause).is_some()
        || parse_list(clause).is_some()
        || parse_where(clause).is_some()
        || parse_find(clause).is_some()
}

fn mutating_clause(clause: &str) -> bool {
    parse_rename(clause).is_some()
        || parse_extract(clause).is_some()
        || parse_create(clause).is_some()
        || parse_update(clause).is_some()
        || parse_remove(clause).is_some()
        || parse_move(clause).is_some()
        || parse_write_call(clause).is_some()
        || parse_api(clause).is_some()
        || parse_import(clause).is_some()
        || parse_format(clause).is_some()
}

pub fn detects(prompt: &str) -> bool {
    // The whole prompt first: a quoted source may contain separators
    // (commas, `and`, `;`) that must not split the clause.
    if detects_clause(prompt.trim()) {
        return true;
    }
    plugin_api::split_clauses(prompt, &detects_clause)
        .iter()
        .any(|clause| detects_clause(clause.trim()))
}

pub fn detects_clause(clause: &str) -> bool {
    parse_rename(clause).is_some()
        || parse_extract(clause).is_some()
        || parse_list(clause).is_some()
        || parse_where(clause).is_some()
        || parse_describe(clause).is_some()
        || parse_create(clause).is_some()
        || parse_update(clause).is_some()
        || parse_remove(clause).is_some()
        || parse_move(clause).is_some()
        || parse_write_call(clause).is_some()
        || parse_api(clause).is_some()
        || parse_import(clause).is_some()
        || parse_find(clause).is_some()
        || parse_format(clause).is_some()
}

/// A construction/import idiom that is Rust-modeled (function templates,
/// `use` imports, `Result` error policy). For another language, refuse and
/// point at the language-neutral paths instead of guessing syntax.
fn rust_only(profile: LanguageProfile, what: &str) -> Option<Result<Plan, String>> {
    (profile.name != "rust").then(|| {
        Err(format!(
            "`{what}` is a Rust-modeled construction; name the book's code example, or use rename/move/format/replace/remove"
        ))
    })
}

/// Open the workspace's source files so a lazy server (tsserver) loads its
/// project before `workspace/symbol`. Idempotent and bounded; rust-analyzer
/// and gopls read from disk and ignore it.
pub fn warm_up(session: &mut Session, root: &Path) {
    let extension = session.profile().extension;
    if let Ok((files, _)) = search::source_files(root, extension) {
        for file in files.into_iter().take(50) {
            let _ = session.open_document(&file);
        }
    }
}

/// Plan one LSP clause. `None` means the clause is not an LSP clause.
pub fn plan_clause(
    session: &mut Session,
    clause: &str,
    root: &Path,
) -> Option<Result<Plan, String>> {
    let profile = session.profile();
    if let Some(create) = parse_create(clause) {
        if let Some(error) = rust_only(profile, "add a function") {
            return Some(error);
        }
        return Some(
            mutate::plan_create(
                session,
                root,
                &create.file,
                &create.source,
                create.name.as_deref(),
            )
            .map(plugin_api::edit_plan),
        );
    }
    if let Some(update) = parse_update(clause) {
        return Some(
            mutate::plan_replace(
                session,
                root,
                &update.name,
                &update.source,
                update.file.as_deref(),
                update.kind,
            )
            .map(plugin_api::edit_plan),
        );
    }
    if let Some(remove) = parse_remove(clause) {
        return Some(
            mutate::plan_remove(
                session,
                root,
                &remove.name,
                remove.file.as_deref(),
                remove.kind,
            )
            .map(plugin_api::edit_plan),
        );
    }
    if let Some(mv) = parse_move(clause) {
        return Some(plan_move(session, mv, root));
    }
    if let Some(call) = parse_write_call(clause) {
        if let Some(error) = rust_only(profile, "write a file from a function") {
            return Some(error);
        }
        return Some(
            api::plan_write_call(
                session,
                root,
                &call.name,
                &call.value,
                &call.path,
                &call.file,
            )
            .map(plugin_api::edit_plan),
        );
    }
    if let Some(api) = parse_api(clause) {
        if let Some(error) = rust_only(profile, "discover an API") {
            return Some(error);
        }
        return Some(plan_api(api, root, profile));
    }
    if let Some(import) = parse_import(clause) {
        if let Some(error) = rust_only(profile, "import a symbol") {
            return Some(error);
        }
        return Some(plan_import(import, root, profile));
    }
    if let Some(extract) = parse_extract(clause) {
        return Some(plan_extract(session, extract, root));
    }
    if let Some(rename) = parse_rename(clause) {
        return Some(plan_rename(session, rename, root));
    }
    if let Some(list) = parse_list(clause) {
        return Some(plan_list(session, list, root));
    }
    if let Some(find) = parse_where(clause) {
        return Some(plan_where(session, find, root));
    }
    if let Some(describe) = parse_describe(clause) {
        return Some(plan_describe(session, describe, root));
    }
    if let Some(find) = parse_find(clause) {
        return Some(plan_find(session, find, root));
    }
    if let Some(format) = parse_format(clause) {
        return Some(plan_format(session, format, root));
    }
    None
}

struct RenameClause {
    old: String,
    new: String,
    file: Option<PathBuf>,
    kind: Option<u32>,
}

struct ListClause {
    file: PathBuf,
    kind: Option<u32>,
}

struct WhereClause {
    name: String,
    file: Option<PathBuf>,
}

struct FormatClause {
    file: PathBuf,
}

struct CreateClause {
    source: String,
    name: Option<String>,
    file: PathBuf,
}

struct UpdateClause {
    name: String,
    source: String,
    file: Option<PathBuf>,
    kind: Option<u32>,
}

struct RemoveClause {
    name: String,
    file: Option<PathBuf>,
    kind: Option<u32>,
}

struct MoveClause {
    name: String,
    from: Option<PathBuf>,
    to: PathBuf,
    kind: Option<u32>,
}

struct ApiClause {
    prefix: String,
    context: Vec<String>,
    phrase: String,
    file: Option<PathBuf>,
}

struct ImportClause {
    name: String,
    context: Vec<String>,
    file: PathBuf,
}

struct WriteCallClause {
    name: String,
    value: String,
    path: String,
    file: PathBuf,
}

fn parse_rename(clause: &str) -> Option<RenameClause> {
    let text = trim_sentence(clause);
    let (prefix_len, kind) = [
        ("rename the function ", Some(FUNCTION)),
        ("rename the method ", Some(METHOD)),
        ("rename the struct ", Some(23)),
        ("rename the symbol ", None),
        ("rename function ", Some(FUNCTION)),
        ("rename method ", Some(METHOD)),
        ("rename symbol ", None),
        ("rename ", None),
    ]
    .iter()
    .find_map(|(prefix, kind)| strip_prefix_ci(text, prefix).map(|_| (prefix.len(), *kind)))?;
    let rest = &text[prefix_len..];
    let (old_raw, new_raw) =
        split_outside_quotes(rest, " to ").or_else(|| split_outside_quotes(rest, " as "))?;
    let old = unquote(old_raw.trim());
    let (new_raw, file) = split_tail_file(new_raw);
    let new = unquote(new_raw.trim());
    if !is_identifier(&old) || !is_identifier(&new) {
        return None;
    }
    Some(RenameClause {
        old,
        new,
        file,
        kind,
    })
}

struct ExtractClause {
    file: PathBuf,
    /// 1-based, inclusive.
    start: u32,
    end: u32,
}

/// `extract lines 2-4 of src/lib.rs into a function`. The range is explicit
/// because extraction is a selection, not a guess; naming the new function is
/// a follow-up rename the same session can do.
fn parse_extract(clause: &str) -> Option<ExtractClause> {
    let text = trim_sentence(clause);
    let rest = strip_prefix_ci(text, "extract lines ")?;
    let (span, tail) = rest.split_once(" of ")?;
    let (first, last) = span.split_once('-')?;
    let start: u32 = first.trim().parse().ok()?;
    let end: u32 = last.trim().parse().ok()?;
    if start == 0 || end < start {
        return None;
    }
    let tail = tail.trim();
    let file = match tail.split_once(" into ") {
        Some((file, _)) => file.trim(),
        None => tail,
    };
    let file = unquote(file);
    if file.is_empty() {
        return None;
    }
    Some(ExtractClause {
        file: PathBuf::from(file),
        start,
        end,
    })
}

fn parse_create(clause: &str) -> Option<CreateClause> {
    let text = trim_sentence(clause);
    let (rest, public) = [
        ("add a public function ", true),
        ("create a public function ", true),
        ("add the public function ", true),
        ("add a function ", false),
        ("add the function ", false),
        ("create a function ", false),
        ("create the function ", false),
        ("add function ", false),
        ("create function ", false),
    ]
    .iter()
    .find_map(|(prefix, public)| {
        strip_prefix_ci(text, prefix).map(|rest| (rest.trim_start(), *public))
    })?;
    let rest = strip_prefix_ci(rest, "named ")
        .or_else(|| strip_prefix_ci(rest, "called "))
        .unwrap_or(rest);
    if let Some((source, open, end)) = quoted_span_with_index(rest) {
        if !mutate::is_function_source(&source) {
            return None;
        }
        let file = file_from_after(&rest[end..])
            .or_else(|| split_tail_file_with(&rest[..open], &[" to ", " in "]).1)?;
        let name = mutate::function_name_in_source(&source);
        return Some(CreateClause { source, name, file });
    }
    let (name_part, file) = split_tail_file_with(rest, &[" to ", " in "]);
    let name = unquote(name_part.trim());
    if !is_identifier(&name) {
        return None;
    }
    let source = format!(
        "{}fn {name}() {{\n    todo!()\n}}",
        if public { "pub " } else { "" }
    );
    Some(CreateClause {
        source,
        name: Some(name),
        file: file?,
    })
}

fn parse_update(clause: &str) -> Option<UpdateClause> {
    let text = trim_sentence(clause);
    let (rest, kind) = [
        ("replace the function ", None),
        ("replace the method ", Some(METHOD)),
        ("update the function ", None),
        ("update the method ", Some(METHOD)),
        ("rewrite the function ", None),
        ("rewrite the method ", Some(METHOD)),
        ("replace function ", None),
        ("update function ", None),
        ("rewrite function ", None),
    ]
    .iter()
    .find_map(|(prefix, kind)| strip_prefix_ci(text, prefix).map(|rest| (rest, *kind)))?;
    let (source, open, end) = quoted_span_with_index(rest)?;
    if !mutate::is_function_source(&source) {
        return None;
    }
    let before = strip_tail_cue(&rest[..open], &[" with ", " to ", " as "]);
    let (name_part, file_before) = split_tail_file_with(before, &[" in ", " to "]);
    let name = unquote(name_part.trim());
    if !is_symbol_name(&name) {
        return None;
    }
    let file = file_before.or_else(|| file_from_after(&rest[end..]));
    Some(UpdateClause {
        name,
        source,
        file,
        kind,
    })
}

fn parse_remove(clause: &str) -> Option<RemoveClause> {
    let text = trim_sentence(clause);
    let (rest, kind) = [
        ("remove the function ", None),
        ("remove the method ", Some(METHOD)),
        ("delete the function ", None),
        ("delete the method ", Some(METHOD)),
        ("drop the function ", None),
        ("remove function ", None),
        ("delete function ", None),
    ]
    .iter()
    .find_map(|(prefix, kind)| strip_prefix_ci(text, prefix).map(|rest| (rest, *kind)))?;
    let (name_part, file) = split_tail_file_with(rest, &[" from ", " in "]);
    let name = unquote(name_part.trim());
    if !is_symbol_name(&name) {
        return None;
    }
    Some(RemoveClause { name, file, kind })
}

fn parse_move(clause: &str) -> Option<MoveClause> {
    let text = trim_sentence(clause);
    let (rest, kind) = [
        ("move the function ", Some(FUNCTION)),
        ("move the method ", Some(METHOD)),
        ("move function ", Some(FUNCTION)),
        ("move method ", Some(METHOD)),
        ("move ", None),
    ]
    .iter()
    .find_map(|(prefix, kind)| strip_prefix_ci(text, prefix).map(|rest| (rest, *kind)))?;
    let (left, to_raw) = split_outside_quotes(rest, " to ")?;
    let (name_part, from) = split_tail_file_with(left, &[" from "]);
    let name = unquote(name_part.trim());
    if !is_symbol_name(&name) {
        return None;
    }
    let to = clean_file(to_raw)?;
    Some(MoveClause {
        name,
        from,
        to,
        kind,
    })
}

fn parse_list(clause: &str) -> Option<ListClause> {
    let text = trim_sentence(clause);
    let kind_of = |word: &str| match word {
        "function" | "functions" => Some(FUNCTION),
        "method" | "methods" => Some(METHOD),
        "struct" | "structs" => Some(23),
        _ => None,
    };
    for prefix in ["list ", "show ", "what "] {
        let Some(rest) = strip_prefix_ci(text, prefix).map(str::trim_start) else {
            continue;
        };
        if prefix == "what " {
            let token = rest.split_whitespace().next()?;
            let word = token.trim_end_matches([',', '.', '?']);
            let kind = kind_of(&word.to_ascii_lowercase());
            if kind.is_none() && !matches!(word.to_ascii_lowercase().as_str(), "symbols" | "items")
            {
                return None;
            }
            let after = rest[token.len()..].trim_start();
            let after =
                strip_prefix_ci(after, "are in ").or_else(|| strip_prefix_ci(after, "are "))?;
            return Some(ListClause {
                file: clean_file(after)?,
                kind,
            });
        }
        let rest = strip_prefix_ci(rest, "the ").unwrap_or(rest).trim_start();
        let rest = strip_prefix_ci(rest, "all ")
            .or_else(|| strip_prefix_ci(rest, "public "))
            .or_else(|| strip_prefix_ci(rest, "private "))
            .unwrap_or(rest)
            .trim_start();
        let token = rest.split_whitespace().next()?;
        let word = token.trim_end_matches([',', '.', '?']);
        let kind = kind_of(&word.to_ascii_lowercase());
        if kind.is_none() && !matches!(word.to_ascii_lowercase().as_str(), "symbols" | "items") {
            return None;
        }
        let after = rest[token.len()..].trim_start();
        let after = strip_prefix_ci(after, "in ")
            .or_else(|| strip_prefix_ci(after, "of "))
            .or_else(|| strip_prefix_ci(after, "from "))?;
        return Some(ListClause {
            file: clean_file(after)?,
            kind,
        });
    }
    None
}

fn parse_where(clause: &str) -> Option<WhereClause> {
    let text = trim_sentence(clause);
    if let Some(rest) = strip_prefix_ci(text, "where is ") {
        let mut rest = rest.trim_start();
        rest = strip_prefix_ci(rest, "the function ")
            .or_else(|| strip_prefix_ci(rest, "the method "))
            .or_else(|| strip_prefix_ci(rest, "the struct "))
            .unwrap_or(rest);
        let rest = strip_where_suffix(rest);
        let (name, file) = split_tail_file(rest);
        let name = unquote(name.trim());
        if !is_symbol_name(&name) {
            return None;
        }
        return Some(WhereClause { name, file });
    }
    for prefix in ["find ", "locate "] {
        let Some(rest) = strip_prefix_ci(text, prefix).map(str::trim_start) else {
            continue;
        };
        let rest = strip_prefix_ci(rest, "the function ")
            .or_else(|| strip_prefix_ci(rest, "the method "))
            .unwrap_or(rest);
        let (name, file) = split_tail_file(rest);
        let name = unquote(name.trim());
        if !is_symbol_name(&name) {
            return None;
        }
        return Some(WhereClause { name, file });
    }
    None
}

fn parse_format(clause: &str) -> Option<FormatClause> {
    let text = trim_sentence(clause);
    for prefix in ["format ", "reformat ", "run rustfmt on "] {
        if let Some(rest) = strip_prefix_ci(text, prefix) {
            return Some(FormatClause {
                file: clean_file(rest)?,
            });
        }
    }
    None
}

fn plan_list(session: &mut Session, clause: ListClause, root: &Path) -> Result<Plan, String> {
    let path = resolve_file(root, &clause.file)?;
    let mut symbols = session.document_symbols(&path)?;
    if let Some(kind) = clause.kind {
        symbols.retain(|symbol| symbol.kind == kind);
    }
    symbols.sort_by_key(|symbol| (symbol.line, symbol.character));
    let relative = display_path(&path, root);
    for symbol in &mut symbols {
        if matches!(symbol.kind, FUNCTION | METHOD) {
            session.enrich(symbol);
        }
    }
    let lines = symbols
        .iter()
        .map(|symbol| {
            let container = symbol
                .container
                .as_ref()
                .map(|name| format!("{name}::"))
                .unwrap_or_default();
            let signature = symbol
                .signature_text()
                .unwrap_or_else(|| symbol.kind_name().to_string());
            let mut line = format!(
                "{}{} — {} — {}:{}",
                container,
                symbol.name,
                signature,
                relative,
                symbol.line + 1
            );
            if let Some(docs) = symbol.docs_text() {
                line.push_str(&format!(" — {docs}"));
            }
            line
        })
        .collect::<Vec<_>>();
    let lines = if lines.is_empty() {
        vec![format!(
            "no symbols (is the file part of a {} project?)",
            session.profile().name
        )]
    } else {
        lines
    };
    Ok(plugin_api::one(Report {
        title: format!("symbols in {relative}"),
        lines,
    }))
}

fn plan_where(session: &mut Session, clause: WhereClause, root: &Path) -> Result<Plan, String> {
    let symbols = if let Some(file) = &clause.file {
        let path = resolve_file(root, file)?;
        let mut symbols = session.document_symbols(&path)?;
        symbols.retain(|symbol| symbol.name == clause.name);
        symbols
    } else {
        session
            .workspace_symbols(&clause.name)?
            .into_iter()
            .filter(|symbol| symbol.name == clause.name && symbol.file.starts_with(root))
            .collect()
    };
    if symbols.is_empty() {
        return Err(format!("no symbol named `{}`", clause.name));
    }
    let mut lines = symbols
        .iter()
        .map(|symbol| {
            format!(
                "{}:{} — {} ({})",
                display_path(&symbol.file, root),
                symbol.line + 1,
                symbol.name,
                symbol.kind_name()
            )
        })
        .collect::<Vec<_>>();
    lines.sort();
    lines.dedup();
    Ok(plugin_api::one(Report {
        title: format!("definition of {}", clause.name),
        lines,
    }))
}

fn plan_rename(session: &mut Session, clause: RenameClause, root: &Path) -> Result<Plan, String> {
    let mut candidates = if let Some(file) = &clause.file {
        let path = resolve_file(root, file)?;
        session.document_symbols(&path)?
    } else {
        session.workspace_symbols(&clause.old)?
    };
    candidates.retain(|symbol| symbol.name == clause.old && symbol.file.starts_with(root));
    if let Some(kind) = clause.kind {
        candidates.retain(|symbol| symbol.kind == kind);
    }
    if candidates.is_empty() {
        return Err(format!("no symbol named `{}`", clause.old));
    }
    if candidates.len() > 1 && clause.kind.is_none() {
        let functions: Vec<Symbol> = candidates
            .iter()
            .filter(|symbol| symbol.kind == FUNCTION)
            .cloned()
            .collect();
        if functions.len() == 1 {
            candidates = functions;
        }
    }
    for symbol in &mut candidates {
        session.enrich(symbol);
    }
    if candidates.len() > 1 {
        let listing = candidates
            .iter()
            .map(|symbol| {
                let signature = symbol
                    .signature_text()
                    .unwrap_or_else(|| symbol.kind_name().to_string());
                format!(
                    "{}:{} ({signature})",
                    display_path(&symbol.file, root),
                    symbol.line + 1
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "`{}` is ambiguous; name the file or kind ({listing})",
            clause.old
        ));
    }
    let symbol = &candidates[0];
    let position = Position {
        line: symbol.line,
        character: symbol.character,
    };
    let files = session.rename(&symbol.file, position, &clause.new)?;
    let relative = display_path(&symbol.file, root);
    let quote = symbol
        .signature_text()
        .or_else(|| source_line(&symbol.file, symbol.line))
        .unwrap_or_else(|| format!("{}:{}", relative, symbol.line + 1));
    Ok(plugin_api::one(EditStep {
        title: format!(
            "rename {} to {} ({} file{})",
            clause.old,
            clause.new,
            files.len(),
            if files.len() == 1 { "" } else { "s" }
        ),
        files,
        basis: Some((session.profile().index_label.to_string(), quote)),
    }))
}

/// Apply rust-analyzer's "Extract into function" to a line range. The action
/// carries the full edit (signature, call site, and body), so it is applied as
/// one step and gated like any other edit.
/// Extraction cannot move an early `return`: the statement would return from
/// the new function, not the enclosing one, and the result does not type-check.
fn early_return(path: &Path, start: u32, end: u32) -> Result<bool, String> {
    let source =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(source
        .lines()
        .skip((start - 1) as usize)
        .take((end - start + 1) as usize)
        .any(|line| {
            line.split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|word| word == "return")
        }))
}

fn plan_extract(session: &mut Session, clause: ExtractClause, root: &Path) -> Result<Plan, String> {
    let path = resolve_file(root, &clause.file)?;
    if early_return(&path, clause.start, clause.end)? {
        return Err(format!(
            "extraction cannot move an early `return`; select a block without one ({})",
            display_path(&path, root)
        ));
    }
    let range = Range {
        start: Position {
            line: clause.start - 1,
            character: 0,
        },
        end: Position {
            line: clause.end,
            character: 0,
        },
    };
    let relative = display_path(&path, root);
    let actions = session.refactor_actions(&path, range)?;
    let action = actions
        .into_iter()
        .find(|action| {
            action.kind.as_deref() == Some("refactor.extract")
                && action.title.eq_ignore_ascii_case("Extract into function")
        })
        .ok_or_else(|| {
            format!(
                "no extract-function action at {relative}:{}-{}; select the statements, not the whole body",
                clause.start, clause.end
            )
        })?;
    Ok(plugin_api::one(EditStep {
        title: format!(
            "extract {relative}:{}-{} into a function",
            clause.start, clause.end
        ),
        files: action.edits,
        basis: Some((
            session.profile().index_label.to_string(),
            format!("{relative}:{}-{}", clause.start, clause.end),
        )),
    }))
}

fn parse_describe(clause: &str) -> Option<WhereClause> {
    let text = trim_sentence(clause);
    let mut body = None;
    for prefix in [
        "describe the function ",
        "describe the method ",
        "describe the symbol ",
        "describe ",
        "show the signature of ",
        "what is the signature of ",
        "signature of ",
    ] {
        if let Some(rest) = strip_prefix_ci(text, prefix) {
            body = Some(rest);
            break;
        }
    }
    if body.is_none()
        && let Some(rest) = strip_prefix_ci(text, "what does ")
    {
        for suffix in [" do", " return", " returns", " compute", " produce"] {
            if let Some(stripped) = strip_suffix_ci(rest, suffix) {
                body = Some(stripped);
                break;
            }
        }
    }
    let (name, file) = split_tail_file(body?.trim());
    let name = unquote(name.trim());
    if !is_symbol_name(&name) {
        return None;
    }
    Some(WhereClause { name, file })
}

fn plan_describe(session: &mut Session, clause: WhereClause, root: &Path) -> Result<Plan, String> {
    let mut symbols = if let Some(file) = &clause.file {
        let path = resolve_file(root, file)?;
        let mut symbols = session.document_symbols(&path)?;
        symbols.retain(|symbol| symbol.name == clause.name);
        symbols
    } else {
        session
            .workspace_symbols(&clause.name)?
            .into_iter()
            .filter(|symbol| symbol.name == clause.name && symbol.file.starts_with(root))
            .collect()
    };
    if symbols.is_empty() {
        return Err(format!("no symbol named `{}`", clause.name));
    }
    for symbol in &mut symbols {
        session.enrich(symbol);
    }
    symbols.sort_by_key(|symbol| (symbol.file.clone(), symbol.line));
    let mut lines = Vec::new();
    for symbol in &symbols {
        lines.push(format!(
            "{}:{} — {}",
            display_path(&symbol.file, root),
            symbol.line + 1,
            symbol.kind_name()
        ));
        if let Some(signature) = symbol.signature_text() {
            lines.push(format!("  signature: {signature}"));
        }
        if let Some(docs) = symbol.docs_text() {
            lines.push(format!("  docs: {docs}"));
        }
    }
    Ok(plugin_api::one(Report {
        title: format!("describe {}", clause.name),
        lines,
    }))
}

fn parse_api(clause: &str) -> Option<ApiClause> {
    let text = trim_sentence(clause);
    let body = [
        "find the standard library function that ",
        "find the standard library function to ",
        "find an api that ",
        "find the api that ",
        "find the built-in function that ",
        "find the builtin function that ",
        "find the built-in function to ",
        "find an api to ",
        "find the api to ",
        "find a function to ",
        "find the function to ",
        "what function ",
        "which function ",
        "what api ",
        "which api ",
    ]
    .iter()
    .find_map(|prefix| strip_prefix_ci(text, prefix))?;
    let (body, file) = split_tail_file_with(body, &[" in "]);
    let word = body.split_whitespace().next()?;
    let prefix = stem_verb(word);
    let context = context_words(body);
    (prefix.len() >= 3).then_some(ApiClause {
        prefix,
        context,
        phrase: body.trim().to_string(),
        file,
    })
}

fn plan_api(
    clause: ApiClause,
    root: &Path,
    profile: crate::LanguageProfile,
) -> Result<Plan, String> {
    let candidates = discover_api_with(
        root,
        &clause.prefix,
        &clause.context,
        clause.file.as_deref(),
        profile,
    )?;
    if candidates.is_empty() {
        return Err(format!(
            "no API the server knows starts with `{}`",
            clause.prefix
        ));
    }
    let mut lines = Vec::new();
    for candidate in candidates.iter().take(8) {
        lines.push(candidate.summary());
        if let Some(import) = candidate.import_text() {
            lines.push(format!("  import: {import}"));
        }
        if let Some(docs) = &candidate.docs {
            lines.push(format!("  docs: {}", compact_docs(docs)));
        }
    }
    Ok(plugin_api::one(Report {
        title: format!("APIs for \"{}\"", clause.phrase),
        lines,
    }))
}

fn parse_import(clause: &str) -> Option<ImportClause> {
    let text = trim_sentence(clause);
    let rest = [
        "import the function that ",
        "import a function that ",
        "import the api that ",
        "import an api that ",
        "import the function ",
        "add an import for ",
        "add the import ",
        "import ",
    ]
    .iter()
    .find_map(|prefix| strip_prefix_ci(text, prefix))?;
    let (name_part, file) = split_tail_file_with(rest, &[" in ", " to "]);
    let file = file?;
    let word = name_part.split_whitespace().next()?;
    let name = stem_verb(word);
    if !is_identifier(&name) {
        return None;
    }
    let context = context_words(name_part);
    Some(ImportClause {
        name,
        context,
        file,
    })
}

fn plan_import(
    clause: ImportClause,
    root: &Path,
    profile: crate::LanguageProfile,
) -> Result<Plan, String> {
    let path = resolve_file(root, &clause.file)?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    if let Some(line) = existing_import(&text, &clause.name) {
        return Ok(plugin_api::one(Report {
            title: format!(
                "{} already imports `{}`",
                display_path(&path, root),
                clause.name
            ),
            lines: vec![line],
        }));
    }
    let candidates = discover_api_with(
        root,
        &clause.name,
        &clause.context,
        Some(&clause.file),
        profile,
    )?;
    if candidates.is_empty() {
        return Err(format!(
            "no importable API the server knows starts with `{}`",
            clause.name
        ));
    }
    let importable: Vec<&ApiCandidate> = candidates
        .iter()
        .filter(|candidate| candidate.import_path.is_some())
        .collect();
    if importable.is_empty() {
        return Ok(plugin_api::one(Report {
            title: format!("`{}` is already in scope; no import needed", clause.name),
            lines: Vec::new(),
        }));
    }
    if importable.len() > 1 && importable[0].score == importable[1].score {
        let listing = importable
            .iter()
            .take(4)
            .map(|candidate| candidate.summary())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "`{}` is ambiguous; add a context word (e.g. `for files`): {listing}",
            clause.name
        ));
    }
    let candidate = importable[0];
    let import_path = candidate
        .import_path
        .as_ref()
        .ok_or_else(|| format!("`{}` has no import path", candidate.name))?;
    let import_text = format!("use {import_path};");
    if text.lines().any(|line| line.trim() == import_text) {
        return Ok(plugin_api::one(Report {
            title: format!(
                "{} already imports {import_path}",
                display_path(&path, root)
            ),
            lines: Vec::new(),
        }));
    }
    let edit = candidate
        .import_edits
        .iter()
        .find(|edit| (edit.range.start.line as usize) <= text.lines().count())
        .cloned()
        .unwrap_or_else(|| construct_import(&text, import_path));
    Ok(plugin_api::one(EditStep {
        title: format!("import {import_path} into {}", display_path(&path, root)),
        files: vec![client::file_edit(&path, vec![edit])?],
        basis: Some(("rust-analyzer".to_string(), import_text)),
    }))
}

pub fn construct_import(text: &str, import_path: &str) -> TextEdit {
    let lines: Vec<&str> = text.lines().collect();
    let mut last_use = None;
    let mut first_item = None;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if line.starts_with("use ") {
            last_use = Some(index as u32);
        }
        if !trimmed.is_empty()
            && !trimmed.starts_with("//")
            && !trimmed.starts_with("#![")
            && !trimmed.starts_with("/*")
            && first_item.is_none()
        {
            first_item = Some(index as u32);
        }
    }
    let line = last_use.map(|line| line + 1).or(first_item).unwrap_or(0);
    TextEdit {
        range: Range {
            start: Position { line, character: 0 },
            end: Position { line, character: 0 },
        },
        new_text: format!("use {import_path};\n"),
    }
}

fn parse_write_call(clause: &str) -> Option<WriteCallClause> {
    let text = trim_sentence(clause);
    let rest = [
        "make the function ",
        "make function ",
        "make ",
        "modify the function ",
        "modify function ",
        "modify ",
        "update the function ",
        "update function ",
        "change the function ",
        "change ",
    ]
    .iter()
    .find_map(|prefix| strip_prefix_ci(text, prefix))?;
    let (name_part, after) = split_outside_quotes(rest, " write ")?;
    let (value_part, path_file) = split_outside_quotes(after, " to ")?;
    let (path_part, file) = split_tail_file_with(path_file, &[" in "]);
    let file = file?;
    let name = unquote(name_part.trim());
    let value = unquote(value_part.trim());
    let value = value
        .strip_prefix("the ")
        .or_else(|| value.strip_prefix("a "))
        .or_else(|| value.strip_prefix("an "))
        .unwrap_or(&value)
        .to_string();
    let path = unquote(path_part.trim());
    if !is_identifier(&name)
        || !is_identifier(&value)
        || !(path.contains('.') || path.contains('/'))
    {
        return None;
    }
    Some(WriteCallClause {
        name,
        value,
        path,
        file,
    })
}

struct FindClause {
    literal: String,
    ignore_case: bool,
}

/// `show me the function that console prints 'hello world'`,
/// `which function contains "hello"`, `find the function with hello`.
fn parse_find(clause: &str) -> Option<FindClause> {
    let text = trim_sentence(clause);
    let lower = text.to_ascii_lowercase();
    // Mutation clauses quote source; they are not literal searches.
    if [
        "add ", "create ", "replace ", "update ", "rewrite ", "remove ", "delete ", "rename ",
        "make ", "modify ", "change ",
    ]
    .iter()
    .any(|verb| lower.starts_with(verb))
    {
        return None;
    }
    if !lower.contains("function") && !lower.contains(" fn ") {
        return None;
    }
    let ignore_case = lower.contains("ignoring case")
        || lower.contains("case insensitive")
        || lower.contains("case-insensitively");
    let cues = [
        " prints ",
        " print ",
        " contains ",
        " containing ",
        " uses ",
        " calls ",
        " outputs ",
        " saying ",
        " that says ",
        " with ",
    ];
    let cue = cues
        .iter()
        .filter_map(|cue| lower.find(cue).map(|index| (index, cue.len())))
        .min_by_key(|(index, _)| *index)?;
    let tail = &text[cue.0 + cue.1..];
    let mut literal = quoted_span(tail).unwrap_or_else(|| tail.trim().to_string());
    for suffix in [" ignoring case", " case insensitive", " case-insensitively"] {
        if literal.to_ascii_lowercase().ends_with(suffix) {
            let keep = literal.len() - suffix.len();
            literal.truncate(keep);
        }
    }
    let literal = literal.trim().to_string();
    if literal.chars().count() < 2 {
        return None;
    }
    Some(FindClause {
        literal,
        ignore_case,
    })
}

fn plan_find(session: &mut Session, clause: FindClause, root: &Path) -> Result<Plan, String> {
    let located = find_functions(session, root, &clause.literal, clause.ignore_case)?;
    if located.functions.is_empty() {
        return Err(format!(
            "no function contains `{}`{}",
            clause.literal,
            if clause.ignore_case {
                " (ignoring case)"
            } else {
                ""
            }
        ));
    }
    Ok(plugin_api::one(located))
}

fn quoted_span(text: &str) -> Option<String> {
    quoted_span_with_index(text).map(|(content, _, _)| content)
}

/// `(content, opening quote index, index after the closing quote)`.
fn quoted_span_with_index(text: &str) -> Option<(String, usize, usize)> {
    let mut quote = None;
    let mut start = 0usize;
    let mut open = 0usize;
    let mut escaped = false;
    for (index, ch) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && quote.is_some() {
            escaped = true;
            continue;
        }
        match quote {
            Some(open_quote) if ch == open_quote => {
                return Some((
                    unescape_quoted(&text[start..index]),
                    open,
                    index + ch.len_utf8(),
                ));
            }
            Some(_) => {}
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                open = index;
                start = index + ch.len_utf8();
            }
            None => {}
        }
    }
    None
}

/// A quoted source may carry `\"`; the captured text is the real source, not
/// the prompt escape.
fn unescape_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    let mut in_regex = false;
    let mut in_class = false;
    let mut last_significant: Option<char> = None;
    while index < chars.len() {
        let ch = chars[index];
        if in_regex {
            out.push(ch);
            if ch == '\\' && index + 1 < chars.len() {
                out.push(chars[index + 1]);
                index += 2;
                continue;
            }
            match ch {
                '[' => in_class = true,
                ']' => in_class = false,
                '/' if !in_class => in_regex = false,
                _ => {}
            }
            index += 1;
            continue;
        }
        if ch == '\\' && index + 1 < chars.len() {
            let next = chars[index + 1];
            // Layout escapes and the quote's own escapes unescape; every
            // other escape (a regex `\s`, `\d`, `\w`…) is the source's
            // own spelling and is kept verbatim.
            match next {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                '"' | '\'' | '\\' => out.push(next),
                other => {
                    out.push('\\');
                    out.push(other);
                }
            }
            if !next.is_whitespace() {
                last_significant = Some(next);
            }
            index += 2;
            continue;
        }
        if ch == '/' {
            let last_word: String = out
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let starts = matches!(
                last_significant,
                None | Some(
                    '=' | '(' | ',' | '[' | '!' | '&' | '|' | '?' | ';' | '{' | '}' | '+' | '-'
                    | '*' | '%' | '<' | '>' | '~' | '^' | ':'
                )
            ) || matches!(
                last_word.as_str(),
                "return" | "typeof" | "case" | "do" | "else" | "in" | "of" | "yield" | "await"
                    | "delete" | "void" | "instanceof" | "new"
            );
            let next = chars.get(index + 1);
            if starts && next != Some(&'/') && next != Some(&'*') {
                in_regex = true;
                in_class = false;
            }
        }
        out.push(ch);
        if !ch.is_whitespace() {
            last_significant = Some(ch);
        }
        index += 1;
    }
    out
}

fn file_from_after(text: &str) -> Option<PathBuf> {
    let text = text.trim_start();
    for prefix in ["to ", "in ", "into ", "from ", "at "] {
        if let Some(rest) = strip_prefix_ci(text, prefix) {
            return clean_file(rest);
        }
    }
    clean_file(text)
}

fn strip_tail_cue<'a>(text: &'a str, cues: &[&str]) -> &'a str {
    let lower = text.to_ascii_lowercase();
    for cue in cues {
        if let Some(index) = lower.rfind(cue) {
            return &text[..index];
        }
    }
    text
}

fn split_tail_file_with<'a>(text: &'a str, cues: &[&str]) -> (&'a str, Option<PathBuf>) {
    let lower = text.to_ascii_lowercase();
    for cue in cues {
        if let Some(index) = lower.rfind(cue)
            && let Some(file) = clean_file(&text[index + cue.len()..])
        {
            return (&text[..index], Some(file));
        }
    }
    (text, None)
}

fn plan_move(session: &mut Session, clause: MoveClause, root: &Path) -> Result<Plan, String> {
    let (source_path, symbol) = mutate::select(
        session,
        root,
        &clause.name,
        clause.from.as_deref(),
        clause.kind,
    )?;
    let destination = resolve_file(root, &clause.to)?;
    if destination == source_path {
        return Err("the source and destination are the same file".to_string());
    }
    let text = std::fs::read_to_string(&source_path)
        .map_err(|error| format!("{}: {error}", source_path.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    let source = lines
        .get(symbol.start_line as usize..=symbol.end_line as usize)
        .ok_or_else(|| format!("the declaration of `{}` is outside the file", clause.name))?
        .join("\n");
    let remove = mutate::plan_remove(session, root, &clause.name, Some(&source_path), clause.kind)?;
    let create = mutate::plan_create(session, root, &destination, &source, Some(&clause.name))?;
    Ok(vec![Box::new(remove), Box::new(create)])
}

fn plan_format(session: &mut Session, clause: FormatClause, root: &Path) -> Result<Plan, String> {
    let path = resolve_file(root, &clause.file)?;
    let files = session.format(&path)?;
    let relative = display_path(&path, root);
    if files.is_empty() {
        return Ok(plugin_api::one(Report {
            title: format!("{relative} is already formatted"),
            lines: Vec::new(),
        }));
    }
    Ok(plugin_api::one(EditStep {
        title: format!("format {relative}"),
        files,
        basis: None,
    }))
}

pub(crate) fn resolve_file(root: &Path, file: &Path) -> Result<PathBuf, String> {
    let candidate = if file.is_absolute() {
        file.to_path_buf()
    } else {
        root.join(file)
    };
    let canonical = candidate
        .canonicalize()
        .map_err(|error| format!("{}: {error}", candidate.display()))?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    if !canonical.starts_with(&root) {
        return Err(format!(
            "`{}` is outside the workspace root",
            candidate.display()
        ));
    }
    Ok(canonical)
}

pub(crate) fn display_path(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

fn source_line(path: &Path, line: u32) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines()
        .nth(line as usize)
        .map(|line| line.trim().to_string())
}


fn strip_suffix_ci<'a>(text: &'a str, suffix: &str) -> Option<&'a str> {
    let start = text.len().checked_sub(suffix.len())?;
    text.get(start..)
        .filter(|tail| tail.eq_ignore_ascii_case(suffix))
        .map(|_| &text[..start])
}

fn stem_verb(word: &str) -> String {
    let word = word.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
    let lowercase = word.to_ascii_lowercase();
    if lowercase.len() > 4 && lowercase.ends_with('s') && !lowercase.ends_with("ss") {
        word[..word.len() - 1].to_string()
    } else {
        word.to_string()
    }
}

pub(crate) fn existing_import(text: &str, name: &str) -> Option<String> {
    for line in text.lines() {
        if !line.starts_with("use ") {
            continue;
        }
        let trimmed = line.trim();
        let found = trimmed
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|word| word == name);
        if found {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn context_words(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "find",
        "the",
        "an",
        "api",
        "apis",
        "function",
        "functions",
        "method",
        "methods",
        "standard",
        "library",
        "built",
        "builtin",
        "crate",
        "crates",
        "to",
        "that",
        "for",
        "of",
        "in",
        "on",
        "with",
        "and",
        "or",
        "what",
        "which",
        "this",
        "use",
        "using",
        "import",
        "add",
    ];
    let mut seen = std::collections::BTreeSet::new();
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .filter(|word| word.len() >= 3 && !STOP.contains(word))
        .map(|word| {
            if word.len() > 4 && word.ends_with('s') && !word.ends_with("ss") {
                word[..word.len() - 1].to_string()
            } else {
                word.to_string()
            }
        })
        .filter(|word| seen.insert(word.clone()))
        .collect()
}

fn compact_docs(docs: &str) -> String {
    let paragraph = docs.split("\n\n").next().unwrap_or(docs);
    let text = paragraph.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= 240 {
        text
    } else {
        let mut out: String = text.chars().take(239).collect();
        out.push('…');
        out
    }
}

fn trim_sentence(text: &str) -> &str {
    let text = text.trim();
    if text.ends_with(['"', '\'']) {
        text
    } else {
        text.trim_end_matches(['.', '?', '!'])
    }
}

/// Code-looking names only: a pronoun or document noun is a reading request,
/// not a symbol query.
fn is_symbol_name(text: &str) -> bool {
    const NON_SYMBOLS: &[&str] = &[
        "it", "this", "that", "they", "he", "she", "them", "these", "those", "document", "book",
        "text", "paper", "author", "chapter", "section", "word", "term", "concept", "thing",
        "idea", "argument", "claim",
    ];
    is_identifier(text) && !NON_SYMBOLS.contains(&text.to_ascii_lowercase().as_str())
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}


/// Split `old in src/lib.rs` into `("old", Some("src/lib.rs"))`.
fn split_tail_file(text: &str) -> (&str, Option<PathBuf>) {
    split_tail_file_with(text, &[" in "])
}

fn strip_where_suffix(text: &str) -> &str {
    for suffix in [" defined", " declared", " located", " implemented"] {
        if let Some(stripped) = text.strip_suffix(suffix) {
            return stripped.trim_end();
        }
    }
    text
}

fn clean_file(text: &str) -> Option<PathBuf> {
    let mut candidate = unquote(text.trim());
    loop {
        let lower = candidate.to_ascii_lowercase();
        let prefix = ["the file ", "file "]
            .iter()
            .find(|prefix| lower.starts_with(**prefix))
            .map(|prefix| prefix.len());
        match prefix {
            Some(length) => candidate = candidate[length..].trim().to_string(),
            None => break,
        }
    }
    looks_like_path(&candidate).then(|| PathBuf::from(candidate))
}

fn looks_like_path(text: &str) -> bool {
    if text.contains('/') {
        return true;
    }
    // A file name carries an extension (`main.go`, `index.ts`, `lib.rs`); no
    // extension list is hard-coded.
    text.rfind('.').is_some_and(|dot| {
        let extension = &text[dot + 1..];
        (1..=8).contains(&extension.len()) && extension.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

fn split_outside_quotes<'a>(text: &'a str, separator: &str) -> Option<(&'a str, &'a str)> {
    let mut quote: Option<char> = None;
    for (index, ch) in text.char_indices() {
        match quote {
            Some(open) => {
                if ch == open {
                    quote = None;
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if text[index..].starts_with(separator) {
                    return Some((&text[..index], &text[index + separator.len()..]));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Value;

    fn scratch(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmpagent")
            .join(format!("lsp-unit-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn quoted_bodies_keep_regex_escapes_and_layout() {
        // Layout escapes unescape; regex escapes inside a literal stay
        // verbatim (`\s`, `\d`, `\r?\n` are the body's own spelling).
        assert_eq!(
            unescape_quoted(r#"def f(text):\n    return text.split(/\s+/).filter(Boolean).length"#),
            "def f(text):\n    return text.split(/\\s+/).filter(Boolean).length"
        );
        assert_eq!(
            unescape_quoted(r"text.split(/\r?\n/)"),
            r"text.split(/\r?\n/)"
        );
        assert_eq!(unescape_quoted(r"a\tb"), "a\tb");
        assert_eq!(unescape_quoted(r#"say \"hi\""#), "say \"hi\"");
    }

    #[test]
    fn parses_rename_clauses() {
        let clause = parse_rename("rename add to sum in src/lib.rs").expect("rename");
        assert_eq!(clause.old, "add");
        assert_eq!(clause.new, "sum");
        assert_eq!(clause.file, Some(PathBuf::from("src/lib.rs")));
        assert_eq!(clause.kind, None);

        let clause = parse_rename("rename the function \"add\" to 'sum'").expect("rename");
        assert_eq!(clause.old, "add");
        assert_eq!(clause.new, "sum");
        assert_eq!(clause.file, None);
        assert_eq!(clause.kind, Some(FUNCTION));

        assert!(parse_rename("rename add to not an identifier").is_none());
    }

    #[test]
    fn parses_move_clauses() {
        let clause =
            parse_move("move the function subtract from src/lib.rs to src/math.rs").expect("move");
        assert_eq!(clause.name, "subtract");
        assert_eq!(clause.from, Some(PathBuf::from("src/lib.rs")));
        assert_eq!(clause.to, PathBuf::from("src/math.rs"));
        assert_eq!(clause.kind, Some(FUNCTION));

        let clause = parse_move("move subtract to src/math.rs").expect("move");
        assert_eq!(clause.from, None);
        assert_eq!(clause.kind, None);

        assert!(parse_move("move it to src/math.rs").is_none());
    }

    #[test]
    fn parses_list_and_where_clauses() {
        let list = parse_list("list functions in src/lib.rs").expect("list");
        assert_eq!(list.file, PathBuf::from("src/lib.rs"));
        assert_eq!(list.kind, Some(FUNCTION));
        let list = parse_list("what symbols are in src/lib.rs").expect("list");
        assert_eq!(list.kind, None);

        let find = parse_where("where is the function add defined").expect("where");
        assert_eq!(find.name, "add");
        assert_eq!(find.file, None);
        let find = parse_where("find multiply in src/lib.rs").expect("where");
        assert_eq!(find.file, Some(PathBuf::from("src/lib.rs")));
    }

    #[test]
    fn parses_describe_clauses() {
        for text in [
            "describe add",
            "describe the function add",
            "show the signature of add",
            "what is the signature of add",
            "what does add do",
            "what does add return",
        ] {
            let clause = parse_describe(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(clause.name, "add", "{text}");
            assert_eq!(clause.file, None, "{text}");
        }
        assert_eq!(
            parse_describe("describe add in src/lib.rs")
                .expect("describe")
                .file,
            Some(PathBuf::from("src/lib.rs"))
        );
        assert!(parse_describe("what does it do").is_none());
        assert!(parse_where("where is it defined").is_none());

        // Identifiers and paths are case-sensitive.
        assert_eq!(
            parse_describe("describe MyFunction")
                .expect("describe")
                .name,
            "MyFunction"
        );
        assert_eq!(
            parse_describe("describe MyFunction in Src/Lib.rs")
                .expect("describe")
                .file,
            Some(PathBuf::from("Src/Lib.rs"))
        );
        assert_eq!(
            parse_where("where is MyFunction defined")
                .expect("where")
                .name,
            "MyFunction"
        );
        assert_eq!(
            parse_list("list all functions in Src/Lib.rs")
                .expect("list")
                .file,
            PathBuf::from("Src/Lib.rs")
        );
        assert_eq!(
            parse_format("format the file Src/Lib.rs")
                .expect("format")
                .file,
            PathBuf::from("Src/Lib.rs")
        );
        assert_eq!(
            parse_rename("rename add as sum").expect("rename").new,
            "sum"
        );
    }

    #[test]
    fn parses_api_and_import_queries() {
        let api = parse_api("find an API that writes a file").expect("api");
        assert_eq!(api.prefix, "write");
        assert!(
            api.context.contains(&"file".to_string()),
            "{:?}",
            api.context
        );
        let api = parse_api("find the standard library function to save a file").expect("api to");
        assert_eq!(api.prefix, "save");

        let import =
            parse_import("import the function that writes a file in src/lib.rs").expect("import");
        assert_eq!(import.name, "write");
        assert_eq!(import.file, PathBuf::from("src/lib.rs"));
        assert!(import.context.contains(&"file".to_string()));
    }

    #[test]
    fn parses_a_discovered_write_call() {
        let call =
            parse_write_call("make save_report write the report to \"report.txt\" in src/lib.rs")
                .expect("write call");
        assert_eq!(call.name, "save_report");
        assert_eq!(call.value, "report");
        assert_eq!(call.path, "report.txt");
        assert_eq!(call.file, PathBuf::from("src/lib.rs"));
        let call = parse_write_call("make save_report write an error to report.txt in src/lib.rs")
            .expect("article");
        assert_eq!(call.value, "error");
        assert!(
            parse_write_call("make save_report save the report to report.txt in src/lib.rs")
                .is_none()
        );
    }

    #[test]
    fn a_quoted_source_carries_escaped_quotes() {
        let create = parse_create(
            "add a function \"pub fn f() -> &'static str { \\\"x\\\" }\" to src/lib.rs",
        )
        .expect("escaped source");
        assert!(create.source.contains("\"x\""), "{}", create.source);
    }

    #[test]
    fn parses_function_mutations() {
        let create = parse_create("add a function square to src/lib.rs").expect("create");
        assert_eq!(create.name.as_deref(), Some("square"));
        assert_eq!(create.file, PathBuf::from("src/lib.rs"));
        assert!(create.source.contains("fn square()"), "{}", create.source);

        let named = parse_create("add a function named cube to src/lib.rs").expect("named");
        assert_eq!(named.name.as_deref(), Some("cube"));
        assert_eq!(named.file, PathBuf::from("src/lib.rs"));

        let create = parse_create(
            "add the function \"pub fn cube(v: i32) -> i32 { v * v * v }\" to src/lib.rs",
        )
        .expect("create source");
        assert_eq!(create.name.as_deref(), Some("cube"));
        assert!(
            create.source.starts_with("pub fn cube"),
            "{}",
            create.source
        );

        let update = parse_update(
            "replace the function subtract in src/lib.rs with \"fn subtract(a: i32) -> i32 { a }\"",
        )
        .expect("update");
        assert_eq!(update.name, "subtract");
        assert_eq!(update.file, Some(PathBuf::from("src/lib.rs")));

        let update = parse_update(
            "update the function subtract with \"fn subtract(a: i32) -> i32 { a }\" in src/lib.rs",
        )
        .expect("update file after source");
        assert_eq!(update.file, Some(PathBuf::from("src/lib.rs")));

        let remove = parse_remove("remove the function greet from src/lib.rs").expect("remove");
        assert_eq!(remove.name, "greet");
        assert_eq!(remove.file, Some(PathBuf::from("src/lib.rs")));
        assert_eq!(remove.kind, None);

        let method = parse_remove("remove the method add from src/lib.rs").expect("method");
        assert_eq!(method.kind, Some(METHOD));
        assert_eq!(
            parse_update("replace the method add in src/lib.rs with \"fn add(&mut self) {}\"")
                .expect("method update")
                .kind,
            Some(METHOD)
        );

        assert!(
            parse_find("replace the function subtract in src/lib.rs with \"fn subtract() {}\"")
                .is_none()
        );
        assert!(parse_find("remove the function greet from src/lib.rs").is_none());
    }

    #[test]
    fn parses_literal_function_searches() {
        let find =
            parse_find("Show me the function that console prints 'hello word'").expect("find");
        assert_eq!(find.literal, "hello word");
        assert!(!find.ignore_case);

        let find = parse_find("which function contains \"hello world\"").expect("find");
        assert_eq!(find.literal, "hello world");

        let find = parse_find("find the function with hello").expect("find");
        assert_eq!(find.literal, "hello");

        let find = parse_find("find the function that prints Hello ignoring case").expect("find");
        assert_eq!(find.literal, "Hello");
        assert!(find.ignore_case);

        assert!(parse_find("describe the function add").is_none());
        assert!(parse_find("rename the function 'add' to 'sum'").is_none());
        assert!(parse_find("list functions in src/lib.rs").is_none());
    }

    #[test]
    fn detects_code_clauses() {
        assert!(detects("rename add to sum in src/lib.rs"));
        assert!(detects_clause("format src/lib.rs"));
        assert!(detects("describe add, then run cargo check"));
        assert!(detects("describe add; run cargo check"));
        assert!(detects("rename add to sum and then run cargo check"));
        assert!(detects(
            "replace the function add in src/lib.rs with \"fn add(a: i32, b: i32) {}\""
        ));
        assert!(!detects(
            "create a file named notes.txt with the text \"x\""
        ));
    }

    #[test]
    fn extraction_refuses_a_block_with_an_early_return() {
        let root = scratch("early-return");
        let file = root.join("lib.rs");
        std::fs::write(
            &file,
            "pub fn f(x: Option<i32>) -> i32 {\n    if let Some(x) = x {\n        return x;\n    }\n    0\n}\n",
        )
        .expect("lib");
        assert!(early_return(&file, 2, 4).expect("read"));
        assert!(!early_return(&file, 5, 5).expect("read"));
    }

    #[test]
    fn apply_many_merges_edits_from_separate_steps() {
        let root = scratch("many");
        let file = root.join("lib.rs");
        std::fs::write(&file, "pub fn add() {}\npub fn sub() {}\n").expect("lib");
        let edit = |line: u32, old: &str, new: &str| FileEdit {
            path: file.clone(),
            edits: vec![TextEdit {
                range: Range {
                    start: Position { line, character: 7 },
                    end: Position {
                        line,
                        character: 7 + old.len() as u32,
                    },
                },
                new_text: new.to_string(),
            }],
            previews: Vec::new(),
        };
        let first = EditStep {
            title: "first".to_string(),
            files: vec![edit(0, "add", "sum")],
            basis: None,
        };
        let second = EditStep {
            title: "second".to_string(),
            files: vec![edit(1, "sub", "diff")],
            basis: None,
        };
        let applied = apply_many(&root, &[&first, &second]).expect("apply many");
        assert_eq!(applied.edits, 2);
        assert_eq!(
            std::fs::read_to_string(&file).expect("read"),
            "pub fn sum() {}\npub fn diff() {}\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn apply_stages_before_writing() {
        let root = scratch("stage");
        let good = root.join("good.rs");
        std::fs::write(&good, "pub fn add() {}\n").expect("good");
        let missing = root.join("missing.rs");
        let edit = |path: PathBuf| FileEdit {
            path,
            edits: vec![TextEdit {
                range: Range {
                    start: Position {
                        line: 0,
                        character: 7,
                    },
                    end: Position {
                        line: 0,
                        character: 10,
                    },
                },
                new_text: "sum".to_string(),
            }],
            previews: Vec::new(),
        };
        let step = EditStep {
            title: "two files".to_string(),
            files: vec![edit(good.clone()), edit(missing)],
            basis: None,
        };
        assert!(apply(&root, &step).is_err());
        // The first file must not be half-applied when the second cannot stage.
        assert_eq!(
            std::fs::read_to_string(&good).expect("good"),
            "pub fn add() {}\n"
        );
        let leftovers: Vec<_> = std::fs::read_dir(&root)
            .expect("dir")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains("rheo.tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn applies_edits_and_keeps_paths_inside_root() {
        let root = scratch("apply");
        let file = root.join("lib.rs");
        std::fs::write(&file, "pub fn add() {}\n").expect("write");
        let edit = EditStep {
            title: "rename".to_string(),
            files: vec![FileEdit {
                path: file.clone(),
                edits: vec![TextEdit {
                    range: Range {
                        start: Position {
                            line: 0,
                            character: 7,
                        },
                        end: Position {
                            line: 0,
                            character: 10,
                        },
                    },
                    new_text: "sum".to_string(),
                }],
                previews: Vec::new(),
            }],
            basis: None,
        };
        let applied = apply(&root, &edit).expect("apply");
        assert_eq!(applied.edits, 1);
        assert_eq!(
            std::fs::read_to_string(&file).expect("read"),
            "pub fn sum() {}\n"
        );

        let outside = root.parent().expect("parent").join("outside.rs");
        std::fs::write(&outside, "x").expect("outside");
        let escape = EditStep {
            title: "escape".to_string(),
            files: vec![FileEdit {
                path: outside.clone(),
                edits: vec![TextEdit {
                    range: Range {
                        start: Position {
                            line: 0,
                            character: 0,
                        },
                        end: Position {
                            line: 0,
                            character: 1,
                        },
                    },
                    new_text: "y".to_string(),
                }],
                previews: Vec::new(),
            }],
            basis: None,
        };
        assert!(apply(&root, &escape).is_err());
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_a_workspace_edit_payload() {
        let payload = Value::parse(
            r#"{"documentChanges":[{"textDocument":{"uri":"file:///tmp/x/lib.rs","version":null},"edits":[{"range":{"start":{"line":0,"character":7},"end":{"line":0,"character":10}},"newText":"sum"}]}]}"#,
        )
        .expect("json");
        // The path does not need to exist to parse; previews are built elsewhere.
        let files = parse_workspace_edit_for_test(&payload).expect("parse");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].0, PathBuf::from("/tmp/x/lib.rs"));
        assert_eq!(files[0].1[0].new_text, "sum");
    }

    fn parse_workspace_edit_for_test(
        value: &Value,
    ) -> Result<Vec<(PathBuf, Vec<TextEdit>)>, String> {
        let mut edits = Vec::new();
        for change in value
            .get("documentChanges")
            .and_then(Value::as_array)
            .unwrap_or(&[])
        {
            let uri = change
                .get("textDocument")
                .and_then(|document| document.get("uri"))
                .and_then(Value::as_str)
                .ok_or("uri")?;
            let path = client::uri_path(uri)?;
            let list = change
                .get("edits")
                .and_then(Value::as_array)
                .ok_or("edits")?;
            let mut parsed = Vec::new();
            for edit in list {
                let start = edit
                    .get("range")
                    .and_then(|range| range.get("start"))
                    .ok_or("start")?;
                let end = edit
                    .get("range")
                    .and_then(|range| range.get("end"))
                    .ok_or("end")?;
                parsed.push(TextEdit {
                    range: Range {
                        start: Position {
                            line: start.get("line").and_then(Value::as_i64).unwrap_or(0) as u32,
                            character: start.get("character").and_then(Value::as_i64).unwrap_or(0)
                                as u32,
                        },
                        end: Position {
                            line: end.get("line").and_then(Value::as_i64).unwrap_or(0) as u32,
                            character: end.get("character").and_then(Value::as_i64).unwrap_or(0)
                                as u32,
                        },
                    },
                    new_text: edit
                        .get("newText")
                        .and_then(Value::as_str)
                        .ok_or("newText")?
                        .to_string(),
                });
            }
            edits.push((path, parsed));
        }
        Ok(edits)
    }
}
