//! Language profile: the data that makes one LSP server a language.
//!
//! The client, session, and source walk are language-neutral. A profile names
//! the server, its override variable, the file extension, the language id,
//! and how to tell that the server has finished indexing. This is
//! infrastructure, not language logic: rheo learns a language's *code* from
//! its book, and only binds the server binary and LSP `languageId` here.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy)]
pub struct LanguageProfile {
    pub name: &'static str,
    /// Server executable.
    pub server: &'static str,
    /// Extra arguments before the server's own flags (tls needs `--stdio`).
    pub server_args: &'static [&'static str],
    /// Environment variable that overrides `server`.
    pub server_env: &'static str,
    /// LSP `languageId`.
    pub language_id: &'static str,
    /// Source file suffix, including the dot.
    pub extension: &'static str,
    /// Human label for progress and error messages.
    pub index_label: &'static str,
    /// Query prefix for `workspace/symbol` (rust-analyzer accepts `#`).
    pub symbol_prefix: &'static str,
    /// Substring of the `$/progress` end token that marks indexing complete,
    /// or `None` when the first `$/progress` `end` is the signal.
    pub ready_token: Option<&'static str>,
    /// Probe buffer opening line.
    pub probe_open: &'static str,
    /// Probe buffer indentation.
    pub probe_indent: &'static str,
    /// Probe buffer closing line.
    pub probe_close: &'static str,
}

pub const RUST: LanguageProfile = LanguageProfile {
    name: "rust",
    server: "rust-analyzer",
    server_args: &[],
    server_env: "RHEO_RUST_ANALYZER",
    language_id: "rust",
    extension: ".rs",
    index_label: "rust-analyzer",
    symbol_prefix: "#",
    ready_token: Some("cachePriming"),
    probe_open: "fn __rheo_api_probe() {",
    probe_indent: "    ",
    probe_close: "}",
};

pub const GO: LanguageProfile = LanguageProfile {
    name: "go",
    server: "gopls",
    server_args: &[],
    server_env: "RHEO_GOPLS",
    language_id: "go",
    extension: ".go",
    index_label: "gopls",
    symbol_prefix: "",
    ready_token: None,
    probe_open: "func __rheo_api_probe() {",
    probe_indent: "\t",
    probe_close: "}",
};

pub const PYTHON: LanguageProfile = LanguageProfile {
    name: "python",
    server: "pyright-langserver",
    server_args: &["--stdio"],
    server_env: "RHEO_PYRIGHT",
    language_id: "python",
    extension: ".py",
    index_label: "pyright",
    symbol_prefix: "",
    ready_token: None,
    probe_open: "def __rheo_api_probe():",
    probe_indent: "    ",
    probe_close: "    pass",
};

/// A classic `tsserver.js` for `typescript-language-server`: TypeScript 7
/// ships none (native `tsgo` instead), so the server needs an explicit
/// `initializationOptions.tsserver.path`. Resolution, in order: the
/// `$RHEO_TSSERVER` override, the workspace's own `typescript`, then a
/// global install (Bun, then nvm, then prefix locations) — each validated
/// by the file's existence, never by guessing a version.
pub fn tsserver_path(root: &Path) -> Option<PathBuf> {
    fn checked(path: PathBuf) -> Option<PathBuf> {
        path.is_file().then_some(path)
    }
    if let Some(path) = std::env::var_os("RHEO_TSSERVER").and_then(|path| checked(PathBuf::from(path))) {
        return Some(path);
    }
    if let Some(found) = checked(root.join("node_modules/typescript/lib/tsserver.js")) {
        return Some(found);
    }
    let home = std::env::var_os("HOME")?;
    let home = PathBuf::from(home);
    if let Some(found) = checked(
        home.join(".bun/install/global/node_modules/typescript/lib/tsserver.js"),
    ) {
        return Some(found);
    }
    let nvm_versions = home.join(".nvm/versions/node");
    let mut globals: Vec<PathBuf> = std::fs::read_dir(&nvm_versions)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join("lib/node_modules/typescript/lib/tsserver.js"))
        .filter(|path| path.is_file())
        .collect();
    globals.sort();
    if let Some(found) = globals.pop() {
        return Some(found);
    }
    checked(PathBuf::from(
        "/usr/local/lib/node_modules/typescript/lib/tsserver.js",
    ))
    .or_else(|| checked(PathBuf::from("/usr/lib/node_modules/typescript/lib/tsserver.js")))
}

pub const TYPESCRIPT: LanguageProfile = LanguageProfile {
    name: "typescript",
    server: "typescript-language-server",
    server_args: &["--stdio"],
    server_env: "RHEO_TYPESCRIPT_LANGUAGE_SERVER",
    language_id: "typescript",
    extension: ".ts",
    index_label: "typescript-language-server",
    symbol_prefix: "",
    ready_token: None,
    probe_open: "function __rheo_api_probe() {",
    probe_indent: "    ",
    probe_close: "}",
};

/// Pick the profile from the workspace's own manifest first, then from source
/// suffixes. A Cargo workspace with helper scripts is still Rust; a stray
/// `.py` file must not steal the LSP.
pub fn detect(root: &Path) -> LanguageProfile {
    if root.join("Cargo.toml").is_file() {
        return RUST;
    }
    if root.join("go.mod").is_file() {
        return GO;
    }
    if root.join("package.json").is_file()
        || root.join("bun.lockb").is_file()
        || root.join("bun.lock").is_file()
    {
        return TYPESCRIPT;
    }
    if root.join("pyproject.toml").is_file() || root.join("requirements.txt").is_file() {
        return PYTHON;
    }
    if has_extension(root, ".go") {
        return GO;
    }
    if has_extension(root, ".ts") {
        return TYPESCRIPT;
    }
    if has_extension(root, ".py") {
        return PYTHON;
    }
    RUST
}

/// A bounded walk for a source-file extension. The workspace's files name their
/// language; no directory of languages is hard-coded.
fn has_extension(root: &Path, extension: &str) -> bool {
    let mut stack = vec![root.to_path_buf()];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        if visited > 2_000 {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if file_type.is_dir() {
                if name.starts_with('.')
                    || matches!(name.as_str(), "target" | "node_modules" | "vendor")
                {
                    continue;
                }
                stack.push(entry.path());
            } else if name.ends_with(extension) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::detect;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn a_cargo_manifest_wins_over_helper_scripts() {
        let root = PathBuf::from("/tmp/opencode")
            .join("rheo-cargo-scripts")
            .join(std::process::id().to_string());
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("scripts")).expect("root");
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").expect("manifest");
        fs::write(root.join("scripts/helper.py"), "print(1)\n").expect("script");
        assert_eq!(detect(&root).name, "rust");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn detects_python_from_a_manifest() {
        let root = PathBuf::from("/tmp/opencode")
            .join("rheo-python-profile")
            .join(std::process::id().to_string());
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join("requirements.txt"), "requests\n").expect("manifest");
        assert_eq!(detect(&root).name, "python");
        let _ = fs::remove_dir_all(&root);
    }
}
