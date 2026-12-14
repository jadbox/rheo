//! Discover a callable API through rust-analyzer completions.
//!
//! A probe function is appended to a real file in an unsaved buffer. The
//! server resolves the typed prefix, offers auto-import candidates with their
//! documentation, and returns its own `use` edit. Nothing is hard-coded to a
//! crate or module.

use crate::client::{Completion, Session};
use crate::search;
use crate::text::{Position, TextEdit};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ApiCandidate {
    pub name: String,
    pub kind: u32,
    /// `std::fs::write`, from the server's `data.imports`.
    pub import_path: Option<String>,
    pub detail: Option<String>,
    pub docs: Option<String>,
    /// The server's own import edits (`use std::fs::write;`).
    pub import_edits: Vec<TextEdit>,
    pub score: i32,
}

impl ApiCandidate {
    pub fn import_text(&self) -> Option<String> {
        let path = self.import_path.as_ref()?;
        Some(format!("use {path};"))
    }

    pub fn summary(&self) -> String {
        let label = self.import_path.as_deref().unwrap_or(&self.name);
        let detail = self.detail.as_deref().unwrap_or("callable");
        format!("{label} — {detail}")
    }
}

/// Ask the language server for callables that start with `prefix`, ranked by
/// the request's context words and documentation.
pub fn discover_api(
    root: &Path,
    prefix: &str,
    context: &[String],
    file: Option<&Path>,
) -> Result<Vec<ApiCandidate>, String> {
    discover_api_with(root, prefix, context, file, crate::profile::RUST)
}

pub fn discover_api_with(
    root: &Path,
    prefix: &str,
    context: &[String],
    file: Option<&Path>,
    profile: crate::profile::LanguageProfile,
) -> Result<Vec<ApiCandidate>, String> {
    let prefix = prefix.trim();
    if !valid_prefix(prefix) {
        return Err(format!("`{prefix}` is not an identifier prefix"));
    }
    let Some(mut probe) = ApiProbe::open(root, &[prefix.to_string()], context, file, profile)?
    else {
        return Ok(Vec::new());
    };
    let candidates = probe.candidates_for(prefix);
    probe.shutdown();
    candidates
}

fn valid_prefix(prefix: &str) -> bool {
    prefix.len() >= 2
        && prefix
            .chars()
            .all(|ch| ch.is_ascii_alphabetic() || ch == '_')
}

/// One language-server session holding several identifier probes in an
/// unsaved buffer. Each prefix is a separate probe function so a resolve
/// request for one candidate cannot affect another prefix.
pub struct ApiProbe {
    session: Session,
    file: PathBuf,
    positions: std::collections::BTreeMap<String, Position>,
    words: BTreeSet<String>,
}

impl ApiProbe {
    pub fn open(
        root: &Path,
        prefixes: &[String],
        context: &[String],
        file: Option<&Path>,
        profile: crate::profile::LanguageProfile,
    ) -> Result<Option<Self>, String> {
        let mut valid = Vec::new();
        for raw in prefixes {
            let prefix = raw.trim();
            if valid_prefix(prefix) && !valid.iter().any(|known: &String| known == prefix) {
                valid.push(prefix.to_string());
            }
        }
        if valid.is_empty() {
            return Ok(None);
        }
        let file = match file {
            Some(file) => crate::resolve_file(root, file)?,
            None => first_source_file(root, profile)?,
        };
        let original = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let (probe, positions) = batch_probe_text(&original, &valid, profile);
        let session = Session::open_with_buffer_profile(root, &file, probe, profile)?;
        let words: BTreeSet<String> = context
            .iter()
            .map(|word| word.to_ascii_lowercase())
            .filter(|word| word.len() >= 3)
            .collect();
        Ok(Some(Self {
            session,
            file,
            positions,
            words,
        }))
    }

    pub fn candidates_for(&mut self, prefix: &str) -> Result<Vec<ApiCandidate>, String> {
        let Some(position) = self.positions.get(prefix).cloned() else {
            return Ok(Vec::new());
        };
        let mut items = self.session.completion(&self.file, position)?;
        items.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then(a.detail.cmp(&b.detail))
                .then(a.imports.cmp(&b.imports))
                .then_with(|| {
                    let left = a.edits.first().map(|edit| edit.new_text.as_str()).unwrap_or("");
                    let right = b.edits.first().map(|edit| edit.new_text.as_str()).unwrap_or("");
                    left.cmp(right)
                })
        });
        let lower_prefix = prefix.to_ascii_lowercase();
        let mut picked: Vec<Completion> = items
            .into_iter()
            .filter(|item| matches!(item.kind, 2 | 3))
            .filter(|item| item.name.to_ascii_lowercase().starts_with(&lower_prefix))
            .filter(|item| {
                item.detail.as_deref().is_none_or(|detail| {
                    !detail.contains("unsafe") && !detail.starts_with("macro_rules!")
                })
            })
            .take(32)
            .collect();
        for item in &mut picked {
            let _ = self.session.resolve(item);
        }
        let mut candidates: Vec<ApiCandidate> = picked
            .into_iter()
            .map(|item| {
                let docs = item.docs.clone();
                let mut score = 0;
                if item.name.eq_ignore_ascii_case(prefix) {
                    score += 3;
                }
                if !item.imports.is_empty() {
                    score += 1;
                }
                let docs_lower = docs.as_deref().unwrap_or("").to_ascii_lowercase();
                for word in &self.words {
                    if docs_lower.contains(word) {
                        score += 2;
                    }
                }
                if item
                    .detail
                    .as_deref()
                    .is_some_and(|detail| detail.contains("Result"))
                {
                    score += 1;
                }
                ApiCandidate {
                    kind: item.kind,
                    name: item.name,
                    import_path: item.imports.first().cloned(),
                    detail: item.detail,
                    docs,
                    import_edits: item.edits,
                    score,
                }
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then(a.name.cmp(&b.name))
                .then(a.import_path.cmp(&b.import_path))
        });
        candidates.dedup_by(|a, b| a.name == b.name && a.import_path == b.import_path);
        Ok(candidates)
    }

    pub fn shutdown(self) {
        self.session.shutdown();
    }
}

fn first_source_file(
    root: &Path,
    profile: crate::profile::LanguageProfile,
) -> Result<PathBuf, String> {
    let (files, _) = search::source_files(root, profile.extension)?;
    files
        .into_iter()
        .next()
        .ok_or_else(|| format!("no {} files under {}", profile.name, root.display()))
}

/// Append one probe item per prefix; each map value is the prefix position.
fn batch_probe_text(
    original: &str,
    prefixes: &[String],
    profile: crate::profile::LanguageProfile,
) -> (String, std::collections::BTreeMap<String, Position>) {
    let mut text = original.to_string();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push('\n');
    let mut line = text.matches('\n').count() as u32;
    let mut positions = std::collections::BTreeMap::new();
    for (index, prefix) in prefixes.iter().enumerate() {
        let open = profile.probe_open.replacen(
            "__rheo_api_probe",
            &format!("__rheo_api_probe_{index}"),
            1,
        );
        text.push_str(&open);
        text.push('\n');
        line += 1;
        text.push_str(profile.probe_indent);
        text.push_str(prefix);
        positions.insert(
            prefix.clone(),
            Position {
                line,
                character: (profile.probe_indent.len() + prefix.len()) as u32,
            },
        );
        text.push('\n');
        line += 1;
        text.push_str(profile.probe_close);
        text.push('\n');
        line += 1;
    }
    (text, positions)
}

/// Compose `<discovered>(path, value)?;` inside `function`, with the server's
/// import. The API name, signature, docs, and import all come from the server;
/// only the call template is ours.
pub(crate) fn plan_write_call(
    session: &mut Session,
    root: &Path,
    function: &str,
    value: &str,
    path_literal: &str,
    file: &Path,
) -> Result<crate::EditStep, String> {
    let profile = session.profile();
    let (source_path, symbol) = crate::mutate::select(session, root, function, Some(file), None)?;
    let signature = symbol
        .signature_text()
        .ok_or_else(|| format!("could not read the signature of `{function}`"))?;
    let params = signature_params(&signature)
        .ok_or_else(|| format!("could not parse the parameters of `{function}`"))?;
    let text = std::fs::read_to_string(&source_path)
        .map_err(|error| format!("{}: {error}", source_path.display()))?;
    let body_lines = text
        .lines()
        .skip(symbol.line as usize)
        .take((symbol.end_line.saturating_sub(symbol.line) + 1) as usize);
    let is_local = body_lines.into_iter().any(|line| {
        let line = line.trim_start();
        let Some(rest) = line
            .strip_prefix("let mut ")
            .or_else(|| line.strip_prefix("let "))
        else {
            return false;
        };
        rest.split(|ch: char| ch.is_whitespace() || ch == ':' || ch == '=')
            .next()
            .unwrap_or("")
            == value
    });
    if !params.iter().any(|param| param == value) && !is_local {
        return Err(format!(
            "`{value}` is not a parameter or local of `{function}` (parameters: {params:?})"
        ));
    }
    if !signature
        .split("->")
        .nth(1)
        .is_some_and(|ret| ret.contains("Result"))
    {
        return Err(format!(
            "`{function}` does not return a Result; name an error policy before writing a file"
        ));
    }
    let candidates = discover_api_with(
        root,
        "write",
        &["file".to_string(), value.to_string()],
        Some(&source_path),
        profile,
    )?;
    let candidate = candidates
        .iter()
        .find(|candidate| candidate.kind == 3 && candidate.import_path.is_some())
        .ok_or_else(|| "no importable write function was found".to_string())?;
    let import_path = candidate.import_path.as_ref().expect("import path");
    let call_name = import_path.rsplit("::").next().unwrap_or(&candidate.name);
    let path_first = docs_path_first(candidate.docs.as_deref().unwrap_or(""), call_name);
    let escaped = path_literal.replace('\\', "\\\\").replace('"', "\\\"");
    let quoted = format!("\"{escaped}\"");
    let args = if path_first {
        format!("{quoted}, {value}")
    } else {
        format!("{value}, {quoted}")
    };
    let call = format!("{call_name}({args})?;");
    let lines: Vec<&str> = text.lines().collect();
    if symbol.end_line <= symbol.line {
        return Err("one-line functions are not supported; expand the body first".to_string());
    }
    // Insert after the opening brace, before the existing body. Inserting
    // before the closing brace would put the call after a tail return.
    let open_line = (symbol.line..=symbol.end_line)
        .find(|line| lines[*line as usize].contains('{'))
        .ok_or_else(|| "could not find the function's opening brace".to_string())?;
    let open = lines[open_line as usize];
    let brace = open
        .find('{')
        .ok_or_else(|| "could not find the function's opening brace".to_string())?;
    if !open[brace + 1..].trim().is_empty() {
        return Err("one-line functions are not supported; expand the body first".to_string());
    }
    let indent: String = open.chars().take_while(|ch| ch.is_whitespace()).collect();
    let statement_indent = format!("{indent}    ");
    let call_edit = crate::TextEdit {
        range: crate::Range {
            start: Position {
                line: open_line + 1,
                character: 0,
            },
            end: Position {
                line: open_line + 1,
                character: 0,
            },
        },
        new_text: format!("{statement_indent}{call}\n"),
    };
    let mut edits = Vec::new();
    let import_text = format!("use {import_path};");
    if !text.lines().any(|line| line.trim() == import_text) {
        let edit = candidate
            .import_edits
            .iter()
            .find(|edit| (edit.range.start.line as usize) <= text.lines().count())
            .cloned()
            .unwrap_or_else(|| crate::construct_import(&text, import_path));
        edits.push(edit);
    }
    edits.push(call_edit);
    Ok(crate::EditStep {
        title: format!("write {value} to {quoted} in {function}"),
        files: vec![crate::client::file_edit(&source_path, edits)?],
        basis: Some((
            "rust-analyzer".to_string(),
            format!(
                "{import_path} — {}",
                crate::compact_docs(candidate.docs.as_deref().unwrap_or(""))
            ),
        )),
    })
}

fn signature_params(signature: &str) -> Option<Vec<String>> {
    let open = signature.find('(')?;
    let mut depth = 0usize;
    let mut close = None;
    for (offset, ch) in signature[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let inside = &signature[open + 1..close?];
    let mut params = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (index, ch) in inside.char_indices() {
        match ch {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                params.push(inside[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    let last = inside[start..].trim();
    if !last.is_empty() {
        params.push(last);
    }
    Some(
        params
            .into_iter()
            .filter_map(|param| {
                if param == "self"
                    || param.starts_with("&self")
                    || param.starts_with("&mut self")
                    || param.starts_with("mut self")
                {
                    return Some("self".to_string());
                }
                let name = param
                    .split(':')
                    .next()?
                    .trim()
                    .trim_start_matches("mut ")
                    .trim();
                (!name.is_empty()).then(|| name.to_string())
            })
            .collect(),
    )
}

/// The docs example shows the call; the first argument after the call name
/// tells us whether the path comes first.
fn docs_path_first(docs: &str, name: &str) -> bool {
    let needle = format!("{name}(");
    let mut code = String::new();
    let mut fenced = false;
    for line in docs.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            code.push_str(line);
            code.push('\n');
        }
    }
    let haystack = if code.is_empty() { docs } else { &code };
    let Some(index) = haystack.find(&needle) else {
        return true;
    };
    let after = &haystack[index + needle.len()..];
    let first = after.split(',').next().unwrap_or("").trim();
    let lower = first.to_ascii_lowercase();
    first.starts_with('"')
        || first.starts_with("b\"")
        || first.starts_with("r\"")
        || lower.contains("path")
        || lower.contains("file")
        || lower.contains("dest")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docs_example_order_comes_from_code_fences() {
        assert!(docs_path_first(
            "```rust\nfs::write(\"x\", b\"y\")?;\n```",
            "write"
        ));
        assert!(docs_path_first(
            "```rust\nwrite(path, contents)?;\n```",
            "write"
        ));
        assert!(!docs_path_first(
            "```rust\nwrite(contents, path)?;\n```",
            "write"
        ));
    }

    #[test]
    fn probe_line_is_the_prefix_line() {
        let (text, positions) = batch_probe_text(
            "fn a() {}\n",
            &["write".to_string()],
            crate::profile::RUST,
        );
        let lines: Vec<&str> = text.lines().collect();
        let position = positions.get("write").expect("write probe");
        assert_eq!(lines[position.line as usize], "    write");
        assert_eq!(position.character, 9);
    }

    #[test]
    fn a_candidate_summary_prefers_the_import_path() {
        let candidate = ApiCandidate {
            name: "write".to_string(),
            kind: 12,
            import_path: Some("std::fs::write".to_string()),
            detail: Some("fn(&str)".to_string()),
            docs: None,
            import_edits: Vec::new(),
            score: 0,
        };
        assert_eq!(candidate.summary(), "std::fs::write — fn(&str)");
        let bare = ApiCandidate {
            import_path: None,
            detail: None,
            ..candidate
        };
        assert_eq!(bare.summary(), "write — callable");
    }
}
