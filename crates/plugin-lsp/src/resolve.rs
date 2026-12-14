//! Typed utility resolution: find an existing project, dependency, or standard
//! library API before emitting custom code.
//!
//! The resolver is deterministic: workspace symbols first, then installed
//! crate/std APIs through completion auto-import. Missing, ambiguous, or
//! unavailable LSP answers return no candidate; they never become a guessed
//! call. Documentation ranks candidates; it never admits one alone.

use crate::client::Symbol;
use crate::profile;
use crate::workspace::WorkspaceIndex;
use plugin_api::TextEdit;
use rheo_reason::spec::Spec;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApiNeed {
    /// Effect verbs or actions (`write`, `sum`, `read`, ...).
    pub actions: Vec<String>,
    /// Input/output nouns and context words (`file`, `values`, ...).
    pub context: Vec<String>,
    /// Expected return type, when the caller declares one.
    pub output_type: Option<String>,
    /// `result` / `option` / `plain` when the caller declared an error policy.
    pub error_policy: Option<String>,
    /// Prefer a utility in this file when one exists.
    pub file: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ApiScope {
    Project,
    Dependency,
    Standard,
}

impl ApiScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Dependency => "dependency",
            Self::Standard => "standard",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ResolvedApi {
    pub name: String,
    pub import_path: Option<String>,
    pub signature: Option<String>,
    pub docs: Option<String>,
    pub file: Option<PathBuf>,
    pub line: Option<u32>,
    pub scope: ApiScope,
    pub score: i32,
    pub import_edits: Vec<TextEdit>,
}

impl ResolvedApi {
    pub fn call_name(&self) -> &str {
        self.import_path
            .as_deref()
            .and_then(|path| path.rsplit("::").next())
            .unwrap_or(&self.name)
    }
}

/// Build a typed need from the existing `Spec`/effect IR and the goal text.
pub fn need_from_spec(spec: &Spec, goal: &str) -> ApiNeed {
    let mut actions = Vec::new();
    let mut context = Vec::new();
    for effect in &spec.effects {
        if !effect.kind.is_empty() {
            actions.push(effect.kind.to_string());
        }
        for value in [&effect.subject, &effect.relation, &effect.object] {
            if !value.trim().is_empty() {
                context.push(value.trim().to_string());
            }
        }
    }
    let lower = goal.to_ascii_lowercase();
    for word in lower.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
        if word.len() >= 3
            && !matches!(
                word,
                "the"
                    | "and"
                    | "for"
                    | "with"
                    | "that"
                    | "this"
                    | "from"
                    | "into"
                    | "returns"
                    | "return"
                    | "value"
                    | "values"
                    | "function"
            )
        {
            context.push(word.to_string());
        }
    }
    let error_policy = if lower.contains("result") || lower.contains("error") {
        Some("result".to_string())
    } else if lower.contains("option") || lower.contains("maybe") {
        Some("option".to_string())
    } else {
        None
    };
    let output_type = spec.effects.iter().rev().find_map(|effect| {
        (effect.kind == "return" && !effect.object.trim().is_empty())
            .then(|| effect.object.trim().to_string())
    });
    let mut seen = BTreeSet::new();
    actions.retain(|item| seen.insert(item.clone()));
    let mut seen = BTreeSet::new();
    context.retain(|item| seen.insert(item.clone()));
    ApiNeed {
        actions,
        context,
        output_type,
        error_policy,
        file: None,
    }
}

fn tokens(need: &ApiNeed) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in need
        .actions
        .iter()
        .chain(need.context.iter())
        .chain(need.output_type.iter())
    {
        for token in raw.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            let lower = token.to_ascii_lowercase();
            if lower.len() >= 2 && seen.insert(lower.clone()) {
                out.push(lower);
            }
        }
    }
    out
}

fn signature_return(signature: &str) -> Option<String> {
    let (_, after) = signature.rsplit_once("->")?;
    let ret = after
        .split('{')
        .next()
        .unwrap_or(after)
        .split(" where ")
        .next()
        .unwrap_or(after)
        .trim();
    if ret.is_empty() {
        None
    } else {
        Some(ret.to_string())
    }
}

fn normalize_type(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '&' && *ch != '\'')
        .collect::<String>()
        .to_ascii_lowercase()
        .replace("std::", "")
        .replace("core::", "")
        .replace("alloc::", "")
}

fn split_generic(text: &str) -> (String, Vec<String>) {
    let Some(open) = text.find('<') else {
        return (text.to_string(), Vec::new());
    };
    let Some(close) = text.rfind('>') else {
        return (text.to_string(), Vec::new());
    };
    if close <= open {
        return (text.to_string(), Vec::new());
    }
    let base = text[..open].to_string();
    let mut args = Vec::new();
    let mut depth = 0i32;
    let mut start = open + 1;
    for (offset, ch) in text[open + 1..close].char_indices() {
        match ch {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                args.push(text[start..open + 1 + offset].to_string());
                start = open + 1 + offset + 1;
            }
            _ => {}
        }
    }
    if start < close {
        args.push(text[start..close].to_string());
    }
    (
        base,
        args.into_iter().map(|arg| normalize_type(&arg)).collect(),
    )
}

fn base_last(base: &str) -> &str {
    base.rsplit("::").next().unwrap_or(base)
}

fn type_compatible(expected: &str, actual: &str) -> bool {
    let expected = normalize_type(expected);
    let actual = normalize_type(actual);
    if expected == actual {
        return true;
    }
    let (expected_base, expected_args) = split_generic(&expected);
    let (actual_base, actual_args) = split_generic(&actual);
    if base_last(&expected_base) != base_last(&actual_base) {
        return false;
    }
    if expected_args.is_empty() || actual_args.is_empty() {
        return true;
    }
    if !type_compatible(&expected_args[0], &actual_args[0]) {
        return false;
    }
    match (expected_args.get(1), actual_args.get(1)) {
        (Some(left), Some(right)) => type_compatible(left, right),
        _ => true,
    }
}

fn output_compatible(need: &ApiNeed, signature: Option<&str>) -> bool {
    let Some(expected) = need.output_type.as_deref() else {
        return true;
    };
    let Some(signature) = signature else {
        return false;
    };
    let Some(actual) = signature_return(signature) else {
        return false;
    };
    type_compatible(expected, &actual)
}

fn error_compatible(need: &ApiNeed, signature: Option<&str>) -> bool {
    let Some(policy) = need.error_policy.as_deref() else {
        return true;
    };
    let Some(signature) = signature else {
        return false;
    };
    match policy {
        "result" => signature.contains("Result"),
        "option" => signature.contains("Option"),
        _ => true,
    }
}

fn stem_forms(word: &str) -> Vec<String> {
    let word = word.to_ascii_lowercase();
    let mut out = vec![word.clone()];
    if word.len() > 3 && word.ends_with('s') && !word.ends_with("ss") {
        let mut base = word[..word.len() - 1].to_string();
        if base.ends_with("ie") {
            base.truncate(base.len() - 2);
            base.push('y');
        }
        if !out.contains(&base) {
            out.push(base);
        }
    }
    out
}

fn text_matches(haystack: &str, word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    if haystack.contains(&word) {
        return true;
    }
    stem_forms(&word)
        .into_iter()
        .skip(1)
        .any(|stemmed| haystack.contains(&stemmed))
}

/// Evidence from the callable's name and signature. A candidate with no
/// semantic name/signature match is refused even when its docs repeat the
/// request verbatim.
fn semantic_score(name: &str, signature: Option<&str>, need: &ApiNeed) -> i32 {
    let haystack = format!(
        "{} {}",
        name.to_ascii_lowercase(),
        signature.unwrap_or("").to_ascii_lowercase()
    );
    let mut score = 0;
    for action in &need.actions {
        if text_matches(&haystack, action) {
            score += 4;
        }
    }
    for word in &need.context {
        if text_matches(&haystack, word) {
            score += 2;
        }
    }
    score
}

fn doc_score(name: &str, docs: Option<&str>, need: &ApiNeed) -> i32 {
    let haystack = format!(
        "{} {}",
        name.to_ascii_lowercase(),
        docs.unwrap_or("").to_ascii_lowercase()
    );
    let mut score = 0;
    for action in &need.actions {
        if text_matches(&haystack, action) {
            score += 1;
        }
    }
    for word in &need.context {
        if text_matches(&haystack, word) {
            score += 1;
        }
    }
    score.min(6)
}

fn compatibility_bonus(need: &ApiNeed, signature: Option<&str>) -> i32 {
    let mut score = 0;
    if output_compatible(need, signature) && need.output_type.is_some() {
        score += 2;
    }
    if error_compatible(need, signature) && need.error_policy.is_some() {
        score += 1;
    }
    score
}

fn score_candidate(
    need: &ApiNeed,
    name: &str,
    docs: Option<&str>,
    signature: Option<&str>,
) -> Option<i32> {
    if !output_compatible(need, signature) || !error_compatible(need, signature) {
        return None;
    }
    let semantic = semantic_score(name, signature, need);
    if semantic <= 0 {
        return None;
    }
    Some(semantic * 2 + doc_score(name, docs, need) + compatibility_bonus(need, signature))
}

fn project_import_path(
    root: &Path,
    file: &Path,
    name: &str,
    target: Option<&Path>,
) -> Option<String> {
    let relative = file.strip_prefix(root).unwrap_or(file);
    if target.is_some_and(|target| target == relative) {
        return None;
    }
    let mut parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect();
    let src_at = parts.iter().position(|part| part == "src")?;
    parts = parts[src_at + 1..].to_vec();
    let last = parts.last_mut()?;
    if last == "mod.rs" {
        parts.pop();
    } else {
        if let Some(stem) = last.strip_suffix(".rs") {
            *last = stem.to_string();
        }
        if parts
            .last()
            .is_some_and(|part| part == "lib" || part == "main")
        {
            parts.pop();
        }
    }
    let mut path = String::from("crate");
    for part in parts {
        if !part.is_empty() {
            path.push_str("::");
            path.push_str(&part);
        }
    }
    path.push_str("::");
    path.push_str(name);
    Some(path)
}

fn package_name(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package && trimmed.starts_with("name") {
            let (_, value) = trimmed.split_once('=')?;
            return Some(value.trim().trim_matches('"').replace('-', "_"));
        }
    }
    None
}

fn is_installed_dependency(root: &Path, import_path: &str) -> bool {
    let first = import_path.split("::").next().unwrap_or("");
    if first.is_empty() {
        return false;
    }
    if matches!(first, "std" | "core" | "alloc") {
        return true;
    }
    if matches!(first, "crate" | "self" | "super") {
        return false;
    }
    let Ok(manifest) = fs::read_to_string(root.join("Cargo.toml")) else {
        return false;
    };
    if package_name(&manifest).as_deref() == Some(first) {
        return false;
    }
    let alt = first.replace('_', "-");
    let mut section = String::new();
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line.trim_matches(['[', ']']).trim().to_string();
            if let Some(rest) = section.strip_prefix("dependencies.")
                && (rest == first || rest == alt)
            {
                return true;
            }
            continue;
        }
        let dependency_section = matches!(
            section.as_str(),
            "dependencies" | "dev-dependencies" | "build-dependencies" | "workspace.dependencies"
        ) || section.starts_with("target.")
            && section.contains("dependencies");
        if !dependency_section {
            continue;
        }
        let key = line
            .split('=')
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches('"');
        if key == first || key == alt {
            return true;
        }
    }
    false
}

fn dependency_path_roots(root: &Path, manifest: &str) -> Vec<PathBuf> {
    let mut section = String::new();
    let mut roots = Vec::new();
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or(raw).trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line.trim_matches(['[', ']']).trim().to_string();
            continue;
        }
        let dependency_section = matches!(
            section.as_str(),
            "dependencies" | "dev-dependencies" | "build-dependencies" | "workspace.dependencies"
        ) || section.starts_with("target.")
            && section.contains("dependencies");
        if !dependency_section || !line.contains('=') {
            continue;
        }
        let value = line.split_once('=').map(|(_, value)| value).unwrap_or("");
        if let Some(at) = value.find("path") {
            let tail = &value[at + 4..];
            if let Some(open) = tail.find('"')
                && let Some(close) = tail[open + 1..].find('"')
            {
                let path = &tail[open + 1..open + 1 + close];
                roots.push(root.join(path));
            }
        }
    }
    roots
}

fn nearest_manifest(file: &Path) -> Option<PathBuf> {
    for ancestor in file.ancestors() {
        if ancestor.join("Cargo.toml").is_file() {
            return Some(
                ancestor
                    .join("Cargo.toml")
                    .canonicalize()
                    .unwrap_or_else(|_| ancestor.join("Cargo.toml")),
            );
        }
    }
    None
}

fn is_project_file(root: &Path, file: &Path, root_manifest: &str, dep_roots: &[PathBuf]) -> bool {
    let root_canon = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let file_canon = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let Ok(relative) = file_canon.strip_prefix(&root_canon) else {
        return false;
    };
    for dep in dep_roots {
        if let Ok(dep) = dep
            .canonicalize()
            .or_else(|_| Ok::<_, std::io::Error>(dep.clone()))
            && file_canon.starts_with(&dep)
        {
            return false;
        }
        if relative.starts_with(dep.strip_prefix(root).unwrap_or(dep)) {
            return false;
        }
    }
    let root_manifest_path = root_canon.join("Cargo.toml");
    match nearest_manifest(&file_canon) {
        Some(manifest) => {
            manifest == root_manifest_path
                || (root_manifest.contains("[workspace]") && manifest.starts_with(&root_canon))
        }
        None => false,
    }
}

fn is_public_in_source(file: &Path, name: &str) -> bool {
    let Ok(source) = fs::read_to_string(file) else {
        return false;
    };
    let Some(item) = rheo_reason::code_source::function_item(&source, name) else {
        return false;
    };
    for line in item.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("///") || trimmed.starts_with("#[") || trimmed.starts_with("//") {
            continue;
        }
        return trimmed
            .split_whitespace()
            .any(|word| word == "pub" || word.starts_with("pub("));
    }
    false
}

/// Rank callables that satisfy the need. Project utilities come first, then
/// installed dependency crates, then the standard library. The optional
/// excluded `(file, name)` is the target function itself, never its own
/// utility.
pub fn resolve_api_excluding(
    root: &Path,
    need: &ApiNeed,
    exclude: Option<(&Path, &str)>,
) -> Vec<ResolvedApi> {
    resolve_api_with_profile(root, need, profile::RUST, exclude)
}

pub fn resolve_api_with_profile(
    root: &Path,
    need: &ApiNeed,
    language: crate::LanguageProfile,
    exclude: Option<(&Path, &str)>,
) -> Vec<ResolvedApi> {
    let terms = tokens(need);
    if terms.is_empty() {
        return Vec::new();
    }
    let mut resolved: Vec<ResolvedApi> = Vec::new();
    let target = need.file.as_deref();
    let target_source = target.and_then(|file| {
        let path = if file.is_absolute() {
            file.to_path_buf()
        } else {
            root.join(file)
        };
        fs::read_to_string(path).ok()
    });
    let root_manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let dep_roots = dependency_path_roots(root, &root_manifest);

    let mut index = WorkspaceIndex::open(root, language, None);
    if index.available() {
        let mut symbols: Vec<Symbol> = Vec::new();
        for term in terms.iter().take(6) {
            if let Ok(found) = index.workspace_symbols(term) {
                for mut symbol in found {
                    if symbol.kind != crate::client::FUNCTION || symbol.name.is_empty() {
                        continue;
                    }
                    if symbols.iter().any(|known: &Symbol| {
                        known.name == symbol.name
                            && known.file == symbol.file
                            && known.line == symbol.line
                    }) {
                        continue;
                    }
                    index.enrich(&mut symbol);
                    symbols.push(symbol);
                }
            }
        }
        for symbol in symbols {
            let file = symbol
                .file
                .canonicalize()
                .unwrap_or_else(|_| symbol.file.clone());
            if !is_project_file(root, &file, &root_manifest, &dep_roots) {
                continue;
            }
            if target.is_some_and(|target| {
                let target_path = if target.is_absolute() {
                    target.to_path_buf()
                } else {
                    root.join(target)
                };
                let target_canon = target_path.canonicalize().unwrap_or(target_path);
                target_canon == file && symbol.name == exclude.map(|(_, name)| name).unwrap_or("")
            }) {
                continue;
            }
            if !is_public_in_source(&file, &symbol.name)
                && target.map(|target_path| {
                    let target_path = if target_path.is_absolute() {
                        target_path.to_path_buf()
                    } else {
                        root.join(target_path)
                    };
                    target_path.canonicalize().unwrap_or(target_path)
                }) != Some(file.clone())
            {
                continue;
            }
            let signature = symbol.signature_text();
            let Some(score) = score_candidate(
                need,
                &symbol.name,
                symbol.docs_text().as_deref(),
                signature.as_deref(),
            ) else {
                continue;
            };
            let rel_file = file.strip_prefix(root).unwrap_or(&file).to_path_buf();
            let import_path = project_import_path(root, &file, &symbol.name, target);
            let import_edits = match (&import_path, &target_source) {
                (Some(path), Some(source)) => {
                    vec![crate::construct_import(source, path)]
                }
                _ => Vec::new(),
            };
            resolved.push(ResolvedApi {
                name: symbol.name.clone(),
                import_path,
                signature,
                docs: symbol.docs_text(),
                file: Some(rel_file),
                line: Some(symbol.line + 1),
                scope: ApiScope::Project,
                score: score + 100,
                import_edits,
            });
        }
        index.shutdown();
    }
    if !resolved.is_empty() {
        resolved.sort_by(|left, right| {
            left.scope
                .cmp(&right.scope)
                .then(right.score.cmp(&left.score))
                .then(left.name.cmp(&right.name))
                .then(left.import_path.cmp(&right.import_path))
        });
        resolved.dedup_by(|left, right| {
            left.name == right.name && left.import_path == right.import_path
        });
        return resolved;
    }

    // Installed dependency and standard-library completions. Prefix queries
    // come from the need's actions first, then context words, in request order.
    let mut seen_prefixes = BTreeSet::new();
    let mut prefixes: Vec<String> = Vec::new();
    for raw in need.actions.iter().chain(need.context.iter()) {
        for token in raw.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            let lower = token.to_ascii_lowercase();
            if lower.len() < 2
                || !lower
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            {
                continue;
            }
            for form in stem_forms(&lower) {
                if form.len() >= 2 && seen_prefixes.insert(form.clone()) {
                    prefixes.push(form);
                }
            }
        }
    }
    let context: Vec<String> = need
        .actions
        .iter()
        .chain(need.context.iter())
        .map(|word| word.to_ascii_lowercase())
        .collect();
    let mut probe = crate::api::ApiProbe::open(root, &prefixes, &context, target, language)
        .ok()
        .flatten();
    for prefix in prefixes.iter().take(6) {
        let Some(active) = probe.as_mut() else {
            break;
        };
        let Ok(candidates) = active.candidates_for(prefix) else {
            continue;
        };
        let before = resolved.len();
        for candidate in candidates {
            let Some(import_path) = candidate.import_path.clone() else {
                continue;
            };
            if !is_installed_dependency(root, &import_path) {
                continue;
            }
            let scope = if matches!(
                import_path.split("::").next(),
                Some("std" | "core" | "alloc")
            ) {
                ApiScope::Standard
            } else {
                ApiScope::Dependency
            };
            let signature = candidate.detail.clone();
            let Some(score) = score_candidate(
                need,
                &candidate.name,
                candidate.docs.as_deref(),
                signature.as_deref(),
            ) else {
                continue;
            };
            let base = match scope {
                ApiScope::Project => 100,
                ApiScope::Dependency => 20,
                ApiScope::Standard => 10,
            };
            resolved.push(ResolvedApi {
                name: candidate.name.clone(),
                import_path: Some(import_path),
                signature,
                docs: candidate.docs,
                file: None,
                line: None,
                scope,
                score: score + base,
                import_edits: candidate.import_edits,
            });
        }
        if resolved.len() > before {
            break;
        }
    }
    if let Some(probe) = probe {
        probe.shutdown();
    }
    resolved.sort_by(|left, right| {
        left.scope
            .cmp(&right.scope)
            .then(right.score.cmp(&left.score))
            .then(left.name.cmp(&right.name))
            .then(left.import_path.cmp(&right.import_path))
    });
    resolved
        .dedup_by(|left, right| left.name == right.name && left.import_path == right.import_path);
    resolved
}

pub fn resolve_api(root: &Path, need: &ApiNeed) -> Vec<ResolvedApi> {
    resolve_api_excluding(root, need, None)
}

/// The unique best candidate. A tie at the top is ambiguity and returns
/// `None`, never a coin flip.
pub fn resolve_best_excluding(
    root: &Path,
    need: &ApiNeed,
    exclude: Option<(&Path, &str)>,
) -> Option<ResolvedApi> {
    let resolved = resolve_api_excluding(root, need, exclude);
    if resolved.len() > 1
        && resolved[0].scope == resolved[1].scope
        && resolved[0].score == resolved[1].score
    {
        return None;
    }
    resolved.into_iter().next()
}

pub fn resolve_best(root: &Path, need: &ApiNeed) -> Option<ResolvedApi> {
    resolve_best_excluding(root, need, None)
}
