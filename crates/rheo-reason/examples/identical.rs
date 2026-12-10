//! Probe: identical-body free-function pairs in a source tree.
use std::path::Path;

fn main() {
    let root = std::env::args().nth(1).expect("a directory");
    let mut files = Vec::new();
    let mut stack = vec![Path::new(&root).to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    let mut total = 0usize;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for pair in rheo_reason::code_source::identical_pairs(&text) {
            println!("{}: {} -> {}", file.display(), pair.copy, pair.kept);
            total += 1;
        }
    }
    println!("pairs={total} files={}", files.len());
}
