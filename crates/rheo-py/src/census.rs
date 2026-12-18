//! The Python operation census: the same neutral facts as the Rust and TS
//! readers. The AST lens is tried first; a body outside its two shapes falls
//! back to the shared sentence path, so a refused sentence is visible rather
//! than hidden.

use std::path::{Path, PathBuf};

use rheo_reason::adapter::{Body, body_from_spec, project_prose};

/// One function body the Python readers accepted, with its file and name.
pub struct FunctionBody {
    pub file: PathBuf,
    pub name: String,
    pub body: Body,
}

/// Every accepted Python function under `root`, AST first, sentence fallback.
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
    for name in crate::function_names(source) {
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
    if let Ok(body) = crate::core_ast::body_from_ast(source, name) {
        return Some(body);
    }
    let sentence = crate::explain_function(source, name).ok()?;
    let spec = project_prose("body", &sentence).ok()?;
    body_from_spec(&spec).ok()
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
            if matches!(
                name,
                "node_modules" | "dist" | "build" | "target" | ".git" | "__pycache__" | "venv" | ".venv"
            ) {
                continue;
            }
            walk(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("py") {
            out.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_bodies_are_neutral_census_facts() {
        let source = "def total(items):\n    out = 0\n    for item in items:\n        out += item\n    return out\n\n\ndef sign(x):\n    if x > 0:\n        return 1\n    return 0\n";
        let bodies = function_bodies_in_source(Path::new("sample.py"), source);
        assert_eq!(bodies.len(), 2);
        let total = &bodies[0];
        assert_eq!(total.name, "total");
        assert_eq!(total.body.operation(), Ok("reduce"));
        let sign = &bodies[1];
        assert_eq!(sign.name, "sign");
        assert_eq!(sign.body.operation(), Err("sequence"));
    }
}
