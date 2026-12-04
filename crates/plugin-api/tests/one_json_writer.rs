//! One JSON writer and one question normalizer. The three plugin copies of
//! `render`/`escape` and the two copies of `normalize` are gone; a second copy
//! fails this gate. The needles are joined at runtime so this test's own
//! source is not counted as a copy.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn one_json_writer_and_one_normalizer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    // The plugin protocol surface only. `rheo-reason` has its own engine JSON
    // and text normalizers; they are a different law, not these copies.
    for crate_name in ["personality-plugin", "world-plugin", "rheo-probability"] {
        rust_files(
            &root.join("crates").join(crate_name).join("src"),
            &mut files,
        );
    }
    let render = ["fn render", "(json: &Json) -> String"].concat();
    let normalize = ["fn normalize", "(text: &str) -> String"].concat();
    let mut writers = Vec::new();
    let mut normalizers = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let r = text.matches(&render).count();
        let n = text.matches(&normalize).count();
        if r > 0 {
            writers.push(format!("{}: {r}", path.display()));
        }
        if n > 0 {
            normalizers.push(format!("{}: {n}", path.display()));
        }
    }
    assert!(
        writers.is_empty(),
        "a second JSON writer returned: {writers:?}"
    );
    assert!(
        normalizers.is_empty(),
        "a second normalizer returned: {normalizers:?}"
    );
}
