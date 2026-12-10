//! Scan a tree for private test references (the oracle the operation graph
//! cannot see): `private_refs <dir>`.
use std::path::{Path, PathBuf};

fn main() {
    let root = std::env::args().nth(1).expect("a directory");
    let mut stack = vec![PathBuf::from(&root)];
    let mut files = Vec::new();
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let skip = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                        matches!(
                            n,
                            "target" | "vendor" | "generated" | "node_modules" | "third_party"
                        )
                    });
                    if !skip {
                        stack.push(path);
                    }
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    files.push(path);
                }
            }
        }
    }
    let mut found = 0usize;
    for file in &files {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        for (name, reference) in rheo_host::telos::private_references(&source) {
            found += 1;
            println!(
                "{}:{} {} -> {} (witness :{})",
                file.display(),
                reference.definition_line,
                name,
                reference.twin,
                reference.witness_line
            );
        }
    }
    println!("private-references={found} files={}", files.len());
    let _ = Path::new(&root);
}
