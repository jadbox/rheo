//! The TypeScript operation census: the denominator the TS lens is measured
//! against.
//!
//! For every function, the AST lens is tried first; when it reads a body, the
//! classification is the engine's `Body::operation()`. A body the lens refuses
//! falls back to the sentence path, so the census never hides a body.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rheo_reason::adapter::{Body, body_from_spec, project_prose};

/// One census over a tree.
#[derive(Default)]
pub struct Census {
    /// Bodies the readers accepted.
    pub accepted: usize,
    /// Canonical operations, by name.
    pub operations: BTreeMap<&'static str, usize>,
    /// Named non-operations, by reason.
    pub non_operations: BTreeMap<&'static str, usize>,
    /// Functions the AST lens read (the sentence path may have lost them).
    pub ast_lifted: Vec<String>,
}

impl Census {
    pub fn operation_count(&self) -> usize {
        self.operations.values().sum()
    }

    pub fn coverage_bps(&self) -> u32 {
        if self.accepted == 0 {
            return 0;
        }
        (self.operation_count() * 10_000 / self.accepted) as u32
    }

    fn record(&mut self, body: &Body) {
        match body.operation() {
            Ok(name) => *self.operations.entry(name).or_default() += 1,
            Err(reason) => *self.non_operations.entry(reason).or_default() += 1,
        }
    }
}

/// One function body the TS readers accepted, with its file and name. The host
/// maps this to its own census fact; the adapter returns only engine types.
pub struct FunctionBody {
    pub file: PathBuf,
    pub name: String,
    pub body: Body,
}

/// Every accepted TS/JS function under `root`, AST first, sentence fallback.
pub fn function_bodies(root: &Path) -> Vec<FunctionBody> {
    let mut out = Vec::new();
    for path in files(root) {
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        out.extend(function_bodies_in_source(&path, &source));
    }
    out
}

/// Every accepted function in one already-read source string.
pub fn function_bodies_in_source(path: &Path, source: &str) -> Vec<FunctionBody> {
    let mut out = Vec::new();
    for name in crate::code_ts::function_names(source) {
        let Some(body) = body_for(source, &name) else {
            continue;
        };
        out.push(FunctionBody {
            file: path.to_path_buf(),
            name,
            body,
        });
    }
    out
}

fn body_for(source: &str, name: &str) -> Option<Body> {
    if let Ok(body) = crate::code_ts::body_from_ast(source, name) {
        return Some(body);
    }
    let sentence = crate::code_ts::explain_function(source, name).ok()?;
    let spec = project_prose("body", &sentence).ok()?;
    body_from_spec(&spec).ok()
}

/// Census every `.ts`/`.js` function under `root`, skipping generated trees.
pub fn census(root: &Path) -> Census {
    census_with(root, true)
}

/// The sentence-only control: the same corpus without the AST lens. The delta
/// is the lens's measured lift, not a claim.
pub fn census_sentence(root: &Path) -> Census {
    census_with(root, false)
}

fn census_with(root: &Path, ast: bool) -> Census {
    let mut census = Census::default();
    for path in files(root) {
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        census_source(&source, &path, &mut census, ast);
    }
    census
}

/// Census one source string, labelled by `path` for the `ast_lifted` list.
pub fn census_text(source: &str, path: &str) -> Census {
    let mut census = Census::default();
    census_source(source, Path::new(path), &mut census, true);
    census
}

fn census_source(source: &str, path: &Path, census: &mut Census, ast: bool) {
    for name in crate::code_ts::function_names(source) {
        if ast && let Ok(body) = crate::code_ts::body_from_ast(source, &name) {
            census.record(&body);
            census.accepted += 1;
            census.ast_lifted.push(format!("{}:{name}", path.display()));
            continue;
        }
        let Ok(sentence) = crate::code_ts::explain_function(source, &name) else {
            continue;
        };
        let Ok(spec) = project_prose("body", &sentence) else {
            continue;
        };
        let Ok(body) = body_from_spec(&spec) else {
            continue;
        };
        census.record(&body);
        census.accepted += 1;
    }
}

fn files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if matches!(name, "node_modules" | "dist" | "build" | "target" | ".git") {
                continue;
            }
            walk(&path, out);
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "js")
        ) && !path.to_string_lossy().ends_with(".d.ts")
        {
            out.push(path);
        }
    }
}
