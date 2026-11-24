//! Reconstruct a complete program from the book's incremental listings.
//!
//! A programming book builds one file across listings (the Rust book's
//! `20.1 …` web server is `20.1` through `20.5`). The later listing is a
//! *patch*: it shows only the function that changed and marks the elided part
//! with the book's `// --snip-`. `merge_patch` folds the patch over its base by
//! top-level function name, so the elided entry point is restored from the
//! source, never guessed. The language server supplies the structure — function
//! names and their line ranges — so rheo hard-codes no syntax.

use crate::client::{FUNCTION, Session, Symbol};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Fold a patch listing over its base into a complete program. Functions the
/// patch redefines win; the base's other functions (its entry point) are kept;
/// the patch's header (imports/uses) replaces the base's. Returns the merged
/// source.
pub fn merge_patch(root: &Path, file: &str, base: &str, patch: &str) -> Result<String, String> {
    let (workspace, path) = scratch_workspace(root, file)?;
    let patch = strip_snip(patch);

    (|| {
        let base_symbols = symbols(&workspace, &path, base)?;
        let patch_symbols = symbols(&workspace, &path, &patch)?;
        merge_symbols(base, &patch, &base_symbols, &patch_symbols)
    })()
}

/// Rename the symbol a part names and return just that declaration. The
/// request `creates a function called bob()` resolves the book's function
/// listing; the language server supplies the top-level symbols, rheo picks one
/// whose name shares a content word with the request (the book's
/// `another_function` for `function`), renames it to `bob`, and returns its
/// body — no syntax hard-coded. A request that names a symbol kind instead
/// (`defines a struct called Point`) matches the server's own kind name, so
/// `struct` selects the source's struct without a kind table in rheo.
pub fn bind_symbol(
    root: &Path,
    file: &str,
    source: &str,
    tokens: &[String],
    name: &str,
) -> Result<String, String> {
    let (workspace, path) = scratch_workspace(root, file)?;
    (|| {
        let symbols = symbols(&workspace, &path, source)?;
        let target = symbols
            .iter()
            .find(|symbol| {
                symbol.kind == FUNCTION
                    && symbol.container.is_none()
                    && shares_token(&symbol.name, tokens)
            })
            .or_else(|| {
                symbols
                    .iter()
                    .find(|symbol| symbol.container.is_none() && names_kind(symbol, tokens))
            })
            .ok_or_else(|| format!("no symbol matching {tokens:?} in {file}"))?;
        let lines: Vec<&str> = source.lines().collect();
        let block: String = lines[target.start_line as usize..=target.end_line as usize]
            .iter()
            .map(|line| replace_identifier(line, &target.name, name))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(block)
    })()
}

/// Whether the request names the symbol's kind, using the language server's own
/// kind name (`Struct`, `Enum`, `Function`) rather than a table in rheo.
fn names_kind(symbol: &Symbol, tokens: &[String]) -> bool {
    let kind = crate::client::kind_name(symbol.kind).to_ascii_lowercase();
    tokens.iter().any(|token| token == &kind)
}

/// A minimal Cargo workspace so rust-analyzer loads the fragment as a crate.
/// The scratch lives in the system temp directory, not under the caller's root:
/// the language server would otherwise index the whole repository before it
/// answers the first request.
fn scratch_workspace(
    root: &Path,
    file: &str,
) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let _ = root;
    // One scratch workspace per process: the language server stays warm across
    // parts, so the first bind pays the index cost and later binds do not.
    let workspace = std::env::temp_dir().join(format!("rheo-merge-{}", std::process::id()));
    let path = workspace.join(file);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    if !workspace.join("Cargo.toml").exists() {
        std::fs::write(
            workspace.join("Cargo.toml"),
            "[package]\nname = \"merge\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .map_err(|error| format!("{}: {error}", workspace.display()))?;
    }
    Ok((workspace, path))
}

/// Whether a symbol name shares a content word with the request's tokens.
fn shares_token(name: &str, tokens: &[String]) -> bool {
    name.split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .any(|part| {
            tokens
                .iter()
                .any(|token| token == &part.to_ascii_lowercase())
        })
}

/// Replace whole-identifier occurrences of `old` with `new`.
fn replace_identifier(line: &str, old: &str, new: &str) -> String {
    if old.is_empty() {
        return line.to_string();
    }
    let chars: Vec<char> = line.chars().collect();
    let old_chars: Vec<char> = old.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut index = 0;
    while index < chars.len() {
        let boundary_before = index == 0 || !is_ident_char(chars[index - 1]);
        let boundary_after = index + old_chars.len() >= chars.len()
            || !is_ident_char(chars[index + old_chars.len()]);
        if boundary_before && boundary_after && chars[index..].starts_with(&old_chars) {
            out.push_str(new);
            index += old_chars.len();
        } else {
            out.push(chars[index]);
            index += 1;
        }
    }
    out
}

fn is_ident_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn merge_symbols(
    base: &str,
    patch: &str,
    base_symbols: &[Symbol],
    patch_symbols: &[Symbol],
) -> Result<String, String> {
    let base_lines: Vec<&str> = base.lines().collect();
    let patch_lines: Vec<&str> = patch.lines().collect();

    let top_functions = |symbols: &[Symbol]| -> Vec<(String, usize, usize)> {
        symbols
            .iter()
            .filter(|symbol| symbol.kind == FUNCTION && symbol.container.is_none())
            .map(|symbol| {
                (
                    symbol.name.clone(),
                    symbol.start_line as usize,
                    symbol.end_line as usize,
                )
            })
            .collect()
    };
    let base_fns = top_functions(base_symbols);
    let patch_fns = top_functions(patch_symbols);

    // Header: the patch's lines before its first function (its imports/uses).
    // A patch that shows only a function (the Rust book's 20-3) has no header;
    // keep the base's then.
    let header_end = patch_fns
        .iter()
        .map(|(_, start, _)| *start)
        .min()
        .unwrap_or(patch_lines.len());
    let patch_header = &patch_lines[..header_end];
    let header: Vec<String> = if patch_header.iter().all(|line| line.trim().is_empty()) {
        let base_header_end = base_fns
            .iter()
            .map(|(_, start, _)| *start)
            .min()
            .unwrap_or(base_lines.len());
        base_lines[..base_header_end]
            .iter()
            .map(|line| line.to_string())
            .collect()
    } else {
        patch_header.iter().map(|line| line.to_string()).collect()
    };
    let mut out: Vec<String> = header;

    // Functions: base order, the patch's redefinition where it exists, then
    // patch-only functions appended.
    let patch_by_name: HashMap<&str, (usize, usize)> = patch_fns
        .iter()
        .map(|(name, start, end)| (name.as_str(), (*start, *end)))
        .collect();
    let mut emitted: HashSet<&str> = HashSet::new();
    for (name, start, end) in &base_fns {
        if let Some((p_start, p_end)) = patch_by_name.get(name.as_str()) {
            out.extend(
                patch_lines[*p_start..=*p_end]
                    .iter()
                    .map(|line| line.to_string()),
            );
        } else {
            out.extend(
                base_lines[*start..=*end]
                    .iter()
                    .map(|line| line.to_string()),
            );
        }
        emitted.insert(name.as_str());
    }
    for (name, start, end) in &patch_fns {
        if !emitted.contains(name.as_str()) {
            out.extend(
                patch_lines[*start..=*end]
                    .iter()
                    .map(|line| line.to_string()),
            );
        }
    }
    Ok(format!("{}\n", out.join("\n")))
}

static SESSION: OnceLock<Mutex<Option<(PathBuf, Session)>>> = OnceLock::new();

/// Query the top-level symbols of `text` written to `path` under `root`,
/// through one warm session per process. A rewrite of the same path is a
/// `didChange`, so the server sees the new text.
fn symbols(root: &Path, path: &Path, text: &str) -> Result<Vec<Symbol>, String> {
    let session = SESSION.get_or_init(|| Mutex::new(None));
    let mut session = session
        .lock()
        .map_err(|_| "language server lock".to_string())?;
    // Write under the lock: two plans must not overwrite each other's buffer
    // between the write and the symbol request.
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    let missing = session
        .as_ref()
        .is_none_or(|(workspace, _)| workspace != root);
    if missing {
        *session = Some((root.to_path_buf(), Session::open(root)?));
    }
    let (_, session) = session.as_mut().expect("session just opened");
    session.sync_document(path, text)?;
    session.document_symbols(path)
}

/// The book marks elision with `// --snip-`; strip it so the fragment parses.
fn strip_snip(code: &str) -> String {
    code.lines()
        .map(|line| line.replace("// --snip-", ""))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_snip_removes_the_elision_marker() {
        assert_eq!(
            strip_snip("use std::net;\n// --snip-fn handle_connection(s: S) {\n}"),
            "use std::net;\nfn handle_connection(s: S) {\n}"
        );
    }

    #[test]
    fn shares_token_matches_on_a_content_word() {
        assert!(shares_token(
            "another_function",
            &["function".to_string(), "called".to_string()]
        ));
        assert!(!shares_token(
            "main",
            &["function".to_string(), "called".to_string()]
        ));
    }

    #[test]
    fn replace_identifier_renames_whole_words_only() {
        assert_eq!(
            replace_identifier("fn another_function() {", "another_function", "bob"),
            "fn bob() {"
        );
        assert_eq!(
            replace_identifier("println!(\"Another function.\")", "another_function", "bob"),
            "println!(\"Another function.\")"
        );
    }
}
