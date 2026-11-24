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
use std::path::Path;

/// Fold a patch listing over its base into a complete program. Functions the
/// patch redefines win; the base's other functions (its entry point) are kept;
/// the patch's header (imports/uses) replaces the base's. Returns the merged
/// source.
pub fn merge_patch(root: &Path, file: &str, base: &str, patch: &str) -> Result<String, String> {
    // A minimal Cargo workspace so rust-analyzer loads the fragment as a crate,
    // regardless of the caller's (empty) root. The result is returned before the
    // scratch crate is removed.
    let workspace = root.join(format!(".rheo-merge-{}", std::process::id()));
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
    let patch = strip_snip(patch);

    let merged = (|| {
        let base_symbols = symbols(&workspace, &path, base)?;
        let patch_symbols = symbols(&workspace, &path, &patch)?;
        merge_symbols(base, &patch, &base_symbols, &patch_symbols)
    })();
    let _ = std::fs::remove_dir_all(&workspace);
    merged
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

/// Query the top-level symbols of `text` written to `path` under `root`.
fn symbols(root: &Path, path: &Path, text: &str) -> Result<Vec<Symbol>, String> {
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut session = Session::open(root)?;
    let symbols = session.document_symbols(path);
    drop(session);
    symbols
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
}
