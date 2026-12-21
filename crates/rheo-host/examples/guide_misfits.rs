//! Guide-claim vs code-fact misfits under a tree: `guide_misfits <root>`.
//!
//! Reads `<root>/README.md` as the guide and every `.rs` file under
//! `<root>/crates/` as code, then prints each retired-dependency misfit with
//! both citations.
use std::path::{Path, PathBuf};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().and_then(|n| n.to_str()) != Some("target") {
                collect(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("a root directory"));
    let guide_path = root.join("README.md");
    let guide = std::fs::read_to_string(&guide_path).expect("the guide reads");
    let mut files = Vec::new();
    collect(&root.join("crates"), &mut files);
    files.sort();
    let code: Vec<(PathBuf, String)> = files
        .iter()
        .filter_map(|path| {
            std::fs::read_to_string(path)
                .ok()
                .map(|text| (path.clone(), text))
        })
        .collect();
    let misfits = rheo_host::telos::retired_dependency_misfits(&guide_path, &guide, &code);
    for misfit in &misfits {
        println!(
            "misfit {} · guide {} · code {} · {}",
            misfit.dependency, misfit.guide_cite, misfit.code_cite, misfit.derivation
        );
    }
    println!("misfits={} files={}", misfits.len(), code.len());
}
