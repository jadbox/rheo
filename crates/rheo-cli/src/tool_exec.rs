//! The CLI's local tool executor. The shared catalog selects the tool; this
//! module executes the local reads (`read`, `grep`, `glob`), turns a web tool
//! into a call for the agent, and refuses a write or shell to its owner.

use crate::route::{self, Common};
use rheo_tool::catalog::Capability;
use rheo_tool::policy::guard_path;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MAX_ROWS: usize = 200;
const MAX_FILE: u64 = 1024 * 1024;

pub(crate) fn maybe_tool(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(common) = route::parse_common(args)? else {
        return Ok(None);
    };
    let catalog = rheo_tool::harness::catalog().map_err(|reason| format!("tools: {reason}"))?;
    if let Some(shape) = rheo_tool::plan::shape_with(&catalog, &common.prompt) {
        match shape {
            rheo_tool::plan::Shape::Calls(selection) => {
                if common.json {
                    println!(
                        "{}",
                        rheo_tool::plan::envelope_selection(
                            &catalog,
                            &selection,
                            rheo_tool::MAX_LOOKUPS_PER_REQUEST
                        )
                    );
                } else {
                    println!(
                        "{}",
                        rheo_tool::plan::describe_selection(&catalog, &selection)
                    );
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            rheo_tool::plan::Shape::Clarify { missing } => {
                if common.json {
                    println!("{}", rheo_tool::plan::clarify_envelope(missing));
                } else {
                    println!("{}", rheo_tool::plan::clarify_text(missing));
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            rheo_tool::plan::Shape::Refuse(refusal) => {
                if common.json {
                    println!("{}", rheo_tool::plan::refusal_envelope(&refusal));
                } else {
                    println!("refused: {refusal}");
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            // The marker: `maybe_transform` owns the parser and the write.
            rheo_tool::plan::Shape::Transform => return Ok(None),
        }
    }
    let Some((name, arguments)) = rheo_tool::plan::explicit_call(&common.prompt) else {
        return Ok(None);
    };
    // A native engine name keeps the existing path.
    if name.starts_with("rheo_") {
        return Ok(None);
    }
    let spec = match catalog.get(&name) {
        Ok(spec) => spec,
        Err(reason) => return Ok(Some(refuse(&common, "tool", &reason))),
    };
    if let Err(reason) = rheo_tool::schema::validate(&spec.schema, &arguments) {
        return Ok(Some(refuse(&common, "schema", &reason)));
    }
    let root = match root(&common) {
        Ok(root) => root,
        Err(reason) => return Ok(Some(refuse(&common, "root", &reason))),
    };
    let code = match spec.capability {
        Capability::FileRead => read(&common, &root, &arguments),
        Capability::Grep => grep(&common, &root, &arguments),
        Capability::Glob => glob(&common, &root, &arguments),
        Capability::Download => download(&common, &root, &arguments),
        Capability::WebFetch | Capability::WebSearch => {
            if common.json {
                let mut value = json!({"tool": name, "arguments": arguments});
                crate::json_out::pin(&mut value, &root);
                println!("{}", value);
            } else {
                println!(
                    "call: {name} {}\n  the agent executes this tool",
                    serde_json::to_string(&arguments).unwrap_or_default()
                );
            }
            ExitCode::SUCCESS
        }
        Capability::FileWrite => refuse(
            &common,
            "requires_agent",
            "a write goes through `replace ... and overwrite` for prose or the code adapter",
        ),
        _ => refuse(
            &common,
            "requires_agent",
            &format!("`{name}` is executed by the agent harness"),
        ),
    };
    Ok(Some(code))
}

fn root(common: &Common) -> Result<PathBuf, String> {
    let root = common.root.clone().unwrap_or_else(|| PathBuf::from("."));
    root.canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))
}

fn read(common: &Common, root: &Path, arguments: &Value) -> ExitCode {
    let Some(file) = arguments.get("filePath").and_then(Value::as_str) else {
        return refuse(common, "schema", "schema: missing filePath");
    };
    let path = match guard_path(root, Path::new(file)) {
        Ok(path) => path,
        Err(reason) => return refuse(common, "path", &reason),
    };
    if path.is_dir() {
        let mut entries: Vec<String> = match std::fs::read_dir(&path) {
            Ok(entries) => entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .collect(),
            Err(error) => return refuse(common, "read", &error.to_string()),
        };
        entries.sort();
        let rows = entries
            .iter()
            .map(|entry| rheo_effect::row("entry", entry.clone()))
            .collect();
        return emit(common, file.to_string(), rows, entries.join("\n"));
    }
    match rheo_code::transform::read_text(&path) {
        Ok(text) => emit(
            common,
            file.to_string(),
            vec![rheo_effect::row("file", text.clone())],
            text,
        ),
        Err(refusal) => refuse(common, refusal.code, &refusal.detail),
    }
}

fn grep(common: &Common, root: &Path, arguments: &Value) -> ExitCode {
    let Some(pattern) = arguments.get("pattern").and_then(Value::as_str) else {
        return refuse(common, "schema", "schema: missing pattern");
    };
    let scope = match arguments.get("path").and_then(Value::as_str) {
        Some(path) => match guard_path(root, Path::new(path)) {
            Ok(path) => path,
            Err(reason) => return refuse(common, "path", &reason),
        },
        None => root.to_path_buf(),
    };
    let mut files = Vec::new();
    walk(&scope, &mut files);
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    for file in files {
        let Some(text) = text_file(&file) else {
            continue;
        };
        let relative = relative(root, &file);
        for (index, line) in text.lines().enumerate() {
            if line.contains(pattern) {
                if rows.len() == MAX_ROWS {
                    return refuse(
                        common,
                        "truncated",
                        &format!("more than {MAX_ROWS} matches; narrow the pattern or path"),
                    );
                }
                let entry = format!("{relative}:{}: {line}", index + 1);
                rows.push(rheo_effect::row("match", entry.clone()));
                lines.push(entry);
            }
        }
    }
    emit(common, pattern.to_string(), rows, lines.join("\n"))
}

fn glob(common: &Common, root: &Path, arguments: &Value) -> ExitCode {
    let Some(pattern) = arguments.get("pattern").and_then(Value::as_str) else {
        return refuse(common, "schema", "schema: missing pattern");
    };
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut rows = Vec::new();
    let mut lines = Vec::new();
    for file in files {
        let relative = relative(root, &file);
        if glob_match(pattern, &relative) {
            if rows.len() == MAX_ROWS {
                return refuse(
                    common,
                    "truncated",
                    &format!("more than {MAX_ROWS} paths; narrow the glob"),
                );
            }
            rows.push(rheo_effect::row("path", relative.clone()));
            lines.push(relative);
        }
    }
    emit(common, pattern.to_string(), rows, lines.join("\n"))
}

fn download(common: &Common, root: &Path, arguments: &Value) -> ExitCode {
    let (Some(url), Some(file), Some(content)) = (
        arguments.get("url").and_then(Value::as_str),
        arguments.get("filePath").and_then(Value::as_str),
        arguments.get("content").and_then(Value::as_str),
    ) else {
        return refuse(
            common,
            "schema",
            "schema: missing url, filePath, or content",
        );
    };
    let download = match rheo_tool::download::prepare(url, file, content) {
        Ok(download) => download,
        Err(refusal) => return refuse(common, refusal.code, &refusal.detail),
    };
    let written = match rheo_tool::download::write(root, &download) {
        Ok(written) => written,
        Err(refusal) => return refuse(common, refusal.code, &refusal.detail),
    };
    if common.json {
        crate::json_out::print_json_text(&written.envelope(), root);
    } else {
        println!("{}", written.describe());
    }
    ExitCode::SUCCESS
}

fn emit(common: &Common, target: String, rows: Vec<rheo_effect::Json>, text: String) -> ExitCode {
    if common.json {
        let envelope = rheo_effect::Envelope::rows(
            Some(target.clone()),
            rheo_effect::Basis::Explicit { target },
            rows,
        );
        crate::json_out::print_envelope(
            &envelope,
            common.root.as_deref().unwrap_or(Path::new(".")),
        );
    } else {
        print!("{text}");
        if !text.ends_with('\n') {
            println!();
        }
    }
    ExitCode::SUCCESS
}

fn refuse(common: &Common, code: &str, detail: &str) -> ExitCode {
    if common.json {
        let mut value = json!({"status": "refused", "reason_code": code, "reason": detail});
        crate::json_out::pin(
            &mut value,
            common.root.as_deref().unwrap_or(Path::new(".")),
        );
        println!("{}", value);
    } else {
        println!("refused: {code}: {detail}");
    }
    ExitCode::from(2)
}

fn text_file(path: &Path) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() > MAX_FILE {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if rheo_code::code_reader::skipped_dir(name) {
                continue;
            }
            walk(&path, out);
        } else if out.len() < MAX_ROWS * 4 {
            out.push(path);
        }
    }
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// `*` matches within one path segment, `**` across segments.
fn glob_match(pattern: &str, text: &str) -> bool {
    if pattern.is_empty() {
        return text.is_empty();
    }
    if let Some(rest) = pattern.strip_prefix("**") {
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        if glob_match(rest, text) {
            return true;
        }
        return text
            .char_indices()
            .any(|(index, _)| glob_match(rest, &text[index + 1..]));
    }
    if let Some(rest) = pattern.strip_prefix('*') {
        if glob_match(rest, text) {
            return true;
        }
        return text
            .char_indices()
            .take_while(|(_, ch)| *ch != '/')
            .any(|(index, _)| glob_match(rest, &text[index + 1..]));
    }
    match (pattern.chars().next(), text.chars().next()) {
        (Some(left), Some(right)) if left == right => {
            glob_match(&pattern[left.len_utf8()..], &text[right.len_utf8()..])
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::glob_match;

    #[test]
    fn a_glob_crosses_segments_only_with_double_star() {
        assert!(glob_match("*.md", "notes.md"));
        assert!(!glob_match("*.md", "sub/notes.md"));
        assert!(glob_match("**/*.md", "sub/notes.md"));
        assert!(glob_match("sub/*.md", "sub/notes.md"));
        assert!(!glob_match("sub/*.md", "sub/deep/notes.md"));
    }
}
