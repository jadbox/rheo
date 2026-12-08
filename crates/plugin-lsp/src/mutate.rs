//! Function-level mutations anchored by LSP symbol ranges.
//!
//! Creating inserts after the last top-level function; replacing keeps the
//! doc comments and attributes above the signature; removing deletes the full
//! declaration (docs and attributes included) and one adjacent blank line.
//! The server supplies the anchor; this module only computes a range edit.

use crate::client::{FUNCTION, METHOD, Session, Symbol, file_edit};
use crate::text::{Position, Range, TextEdit, offset_of};
use crate::{EditStep, display_path, resolve_file};
use std::path::{Path, PathBuf};

/// Insert `source` after the last top-level function in `file`.
pub(crate) fn plan_create(
    session: &mut Session,
    root: &Path,
    file: &Path,
    source: &str,
    name: Option<&str>,
) -> Result<EditStep, String> {
    if !is_function_source(source) {
        return Err("the new function source must contain a `fn` item".to_string());
    }
    let path = resolve_file(root, file)?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let symbols = session.document_symbols(&path)?;
    if let Some(name) = name
        && symbols
            .iter()
            .any(|symbol| symbol.name == name && symbol.container.is_none())
    {
        return Err(format!(
            "a top-level `{name}` already exists in {}",
            display_path(&path, root)
        ));
    }
    let line = insertion_line(&symbols, &text);
    let position = Position { line, character: 0 };
    let offset = offset_of(&text, position)?;
    let mut source = source.trim_end().to_string();
    if !source.ends_with('\n') {
        source.push('\n');
    }
    let new_text = if offset == 0 {
        source
    } else if text[..offset].ends_with('\n') {
        // The line after the anchor already starts a new line: one leading
        // newline makes a blank separator.
        format!("\n{source}")
    } else {
        // End of file without a trailing newline.
        format!("\n\n{source}")
    };
    let edit = TextEdit {
        range: Range {
            start: position,
            end: position,
        },
        new_text,
    };
    Ok(EditStep {
        title: format!(
            "add {} to {}",
            name.unwrap_or("a function"),
            display_path(&path, root)
        ),
        files: vec![file_edit(&path, vec![edit])?],
        basis: None,
    })
}

/// Replace the declaration of `name` (signature through closing brace). Doc
/// comments and attributes above the signature are kept.
pub(crate) fn plan_replace(
    session: &mut Session,
    root: &Path,
    name: &str,
    source: &str,
    file: Option<&Path>,
    kind: Option<u32>,
) -> Result<EditStep, String> {
    if !is_function_source(source) {
        return Err("the replacement source must contain a `fn` item".to_string());
    }
    match function_name_in_source(source) {
        Some(found) if found == name => {}
        Some(found) => {
            return Err(format!(
                "the replacement defines `{found}`, not `{name}`; use rename or match the name"
            ));
        }
        None => return Err("could not read the function name from the replacement".to_string()),
    }
    let (path, symbol) = select(session, root, name, file, kind)?;
    // Replacement source with its own docs/attributes replaces the old docs and
    // attributes too; without them, the existing docs above the signature stay.
    let start_line = if source_has_leading_meta(source) {
        symbol.start_line
    } else {
        symbol.line
    };
    let position = Position {
        line: start_line,
        character: 0,
    };
    let end = Position {
        line: symbol.end_line + 1,
        character: 0,
    };
    let edit = TextEdit {
        range: Range {
            start: position,
            end,
        },
        new_text: format!("{}\n", source.trim_end()),
    };
    Ok(EditStep {
        title: format!("replace {name} in {}", display_path(&path, root)),
        files: vec![file_edit(&path, vec![edit])?],
        basis: symbol_basis(&symbol, session.profile().index_label),
    })
}

/// Remove the declaration of `name` (docs and attributes included).
pub(crate) fn plan_remove(
    session: &mut Session,
    root: &Path,
    name: &str,
    file: Option<&Path>,
    kind: Option<u32>,
) -> Result<EditStep, String> {
    let (path, symbol) = select(session, root, name, file, kind)?;
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let lines: Vec<&str> = text.lines().collect();
    let mut start = symbol.start_line;
    let mut end = symbol.end_line;
    // Remove one adjacent blank line so two removes do not leave gaps.
    if start > 0
        && lines
            .get(start as usize - 1)
            .is_some_and(|line| line.trim().is_empty())
    {
        start -= 1;
    } else if lines
        .get(end as usize + 1)
        .is_some_and(|line| line.trim().is_empty())
    {
        end += 1;
    }
    let edit = TextEdit {
        range: Range {
            start: Position {
                line: start,
                character: 0,
            },
            end: Position {
                line: end + 1,
                character: 0,
            },
        },
        new_text: String::new(),
    };
    Ok(EditStep {
        title: format!("remove {name} from {}", display_path(&path, root)),
        files: vec![file_edit(&path, vec![edit])?],
        basis: symbol_basis(&symbol, session.profile().index_label),
    })
}

fn insertion_line(symbols: &[Symbol], text: &str) -> u32 {
    symbols
        .iter()
        .filter(|symbol| symbol.container.is_none() && symbol.kind == FUNCTION)
        .map(|symbol| symbol.end_line)
        .max()
        .map(|line| line + 1)
        .unwrap_or_else(|| text.lines().count() as u32)
}

pub(crate) fn select(
    session: &mut Session,
    root: &Path,
    name: &str,
    file: Option<&Path>,
    kind: Option<u32>,
) -> Result<(PathBuf, Symbol), String> {
    let mut symbols = if let Some(file) = file {
        let path = resolve_file(root, file)?;
        session.document_symbols(&path)?
    } else {
        session.workspace_symbols(name)?
    };
    symbols.retain(|symbol| {
        symbol.name == name
            && symbol.file.starts_with(root)
            && matches!(symbol.kind, FUNCTION | METHOD | 9)
            && kind.is_none_or(|kind| symbol.kind == kind)
    });
    if symbols.is_empty() {
        return Err(format!("no function named `{name}`"));
    }
    if symbols.len() > 1 {
        let top_level: Vec<Symbol> = symbols
            .iter()
            .filter(|symbol| symbol.container.is_none())
            .cloned()
            .collect();
        if top_level.len() == 1 {
            symbols = top_level;
        } else {
            let functions: Vec<Symbol> = symbols
                .iter()
                .filter(|symbol| symbol.kind == FUNCTION)
                .cloned()
                .collect();
            if functions.len() == 1 {
                symbols = functions;
            }
        }
    }
    for symbol in &mut symbols {
        session.enrich(symbol);
    }
    if symbols.len() > 1 {
        let listing = symbols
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
        return Err(format!("`{name}` is ambiguous; name the file ({listing})"));
    }
    let symbol = symbols.remove(0);
    Ok((symbol.file.clone(), symbol))
}

fn symbol_basis(symbol: &Symbol, index_label: &str) -> Option<(String, String)> {
    symbol
        .signature_text()
        .map(|signature| (index_label.to_string(), signature))
}

fn source_has_leading_meta(source: &str) -> bool {
    let source = source.trim_start();
    source.starts_with("///")
        || source.starts_with("//!")
        || source.starts_with("//")
        || source.starts_with("/**")
        || source.starts_with("/*")
        || source.starts_with("#[")
}

/// A quoted replacement is a function item, not an arbitrary snippet.
pub(crate) fn is_function_source(source: &str) -> bool {
    function_name_in_source(source).is_some()
}

/// Parse the first function item's name, skipping doc comments, attributes, and
/// visibility/async/unsafe prefixes.
pub(crate) fn function_name_in_source(source: &str) -> Option<String> {
    for line in source.lines() {
        let mut rest = line.trim_start();
        if rest.starts_with("///")
            || rest.starts_with("//!")
            || rest.starts_with("//")
            || rest.starts_with("#[")
            || rest.starts_with("/**")
        {
            continue;
        }
        loop {
            let stripped = [
                "pub(crate) ",
                "pub(super) ",
                "pub ",
                "export ",
                "const ",
                "async ",
                "unsafe ",
                "extern ",
            ]
            .iter()
            .find_map(|prefix| rest.strip_prefix(prefix));
            match stripped {
                Some(next) => rest = next,
                None => break,
            }
        }
        // `fn` (Rust), `func` (Go), `function` (TypeScript), `def` (Python).
        let Some(after) = ["fn ", "func ", "function ", "def "]
            .iter()
            .find_map(|keyword| rest.strip_prefix(keyword))
        else {
            continue;
        };
        let name: String = after
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        if !name.is_empty() {
            return Some(name);
        }
    }
    None
}
