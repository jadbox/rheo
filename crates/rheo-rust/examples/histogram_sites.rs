//! Probe: functions whose *contract* is the per-class rescan, wherever the
//! layout. The text law needs its exact lines; this reads the Spec.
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
                    if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                        matches!(
                            n,
                            "target" | "tests" | "examples" | "benches" | "vendor" | "generated"
                        )
                    }) {
                        continue;
                    }
                    stack.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    files.push(path);
                }
            }
        }
    }
    let mut hits = 0usize;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (printed, at) in rheo_reason::code_source::function_entries(&text) {
            let Some(slice) = rheo_reason::code_source::function_slice(&text, &printed) else {
                continue;
            };
            let Ok(prose) = rheo_rust::code_prose::explain_function(slice) else {
                continue;
            };
            let Ok(spec) = rheo_reason::spec::project_prose("probe", &prose) else {
                continue;
            };
            if rheo_reason::feature::histogram_body_from_spec(&spec).is_some() {
                hits += 1;
                let line = text[..at].matches('\n').count() + 1;
                println!("{}:{} {}", file.display(), line, printed);
            }
        }
    }
    println!("hits={hits} files={}", files.len());
    let _ = Path::new(&root);
}
