//! Measure how much of the read corpus the validated IR admits, and how much of
//! the sentence it can regenerate.
//!
//! A body that `explain` reads and `project_prose` projects may still not lower
//! to a `Block`: that type refuses the value-law bodies it cannot hold. Of those
//! it does hold, `sentence::of_block` renders the sentence back, so a difference
//! is a token the sentence carried and the IR did not.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn rust_files(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        visit(entry.path(), out);
    }
}

fn visit(path: PathBuf, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        if path.file_name().is_some_and(|name| name == "target") {
            return;
        }
        rust_files(&path, out);
        return;
    }
    if path.extension().is_some_and(|ext| ext == "rs") {
        out.push(path);
    }
}

fn clause_part(sentence: &str) -> &str {
    let s = sentence.trim_end_matches('.');
    let Some(rest) = s.strip_prefix('`') else {
        return s;
    };
    let Some(end) = rest.find('`') else {
        return s;
    };
    rest[end + 1..]
        .trim_start()
        .trim_start_matches(':')
        .trim_start()
}

fn main() {
    let root = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "crates".to_string());
    let mut files = Vec::new();
    rust_files(Path::new(&root), &mut files);
    let (mut bodies, mut read, mut projected, mut blocked) = (0usize, 0usize, 0usize, 0usize);
    let (mut equal, mut differ, mut unrepresentable) = (0usize, 0usize, 0usize);
    // The stronger law: the sentence a Block projects must read back to that
    // Block. A projection that differs from the reader's wording but re-reads
    // is a spelling; one that does not re-read is lost structure.
    let (mut reread_ok, mut reread_bad) = (0usize, 0usize);
    let mut reread_samples: Vec<(String, String)> = Vec::new();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut samples: Vec<(String, String, String)> = Vec::new();
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    for file in &files {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        for name in rheo_reason::code_source::library_function_names(&source) {
            let Some(slice) = rheo_reason::code_source::function_slice(&source, &name) else {
                continue;
            };
            bodies += 1;
            let Ok(explanation) = rheo_rust::code_prose::explain_function(slice) else {
                continue;
            };
            read += 1;
            let Ok(spec) = rheo_reason::spec::project_prose("body", &explanation) else {
                continue;
            };
            projected += 1;
            match rheo_reason::block::Block::from_spec(&spec) {
                Ok(block) => {
                    blocked += 1;
                    match rheo_reason::sentence::of_block(&block) {
                        Some(rendered) => {
                            match rheo_reason::sentence::of_block(&block).and_then(|text| {
                                rheo_reason::spec::project_prose("body", &text)
                                    .ok()
                                    .and_then(|spec| {
                                        rheo_reason::block::Block::from_spec(&spec).ok()
                                    })
                            }) {
                                Some(back) if rheo_reason::sentence::same_order(&back, &block) => {
                                    reread_ok += 1;
                                }
                                other => {
                                    reread_bad += 1;
                                    if reread_samples.len() < 4 {
                                        reread_samples.push((
                                            name.clone(),
                                            rheo_reason::sentence::of_block(&block)
                                                .unwrap_or_default(),
                                        ));
                                    }
                                    let _ = other;
                                }
                            }
                            let original = clause_part(&explanation).to_string();
                            if rendered == original {
                                equal += 1;
                            } else {
                                differ += 1;
                                let at = original
                                    .bytes()
                                    .zip(rendered.bytes())
                                    .position(|(a, b)| a != b)
                                    .unwrap_or(original.len().min(rendered.len()));
                                let low = at.saturating_sub(12);
                                let high_original = (at + 18).min(original.len());
                                let high_rendered = (at + 18).min(rendered.len());
                                let key = format!(
                                    "WAS {:?}\nEMI {:?}",
                                    &original[low..high_original],
                                    &rendered[low..high_rendered]
                                );
                                *classes.entry(key).or_default() += 1;
                                if samples.len() < 3 {
                                    samples.push((name.clone(), original, rendered));
                                }
                            }
                        }
                        None => unrepresentable += 1,
                    }
                }
                Err(reason) => *reasons.entry(reason).or_default() += 1,
            }
        }
    }
    println!("files {}", files.len());
    println!("bodies {bodies} · read {read} · projected {projected} · block {blocked}");
    if projected > 0 {
        println!(
            "block coverage {:.1}% of projected",
            100.0 * blocked as f64 / projected as f64
        );
    }
    println!(
        "sentence projection: equal {equal} · differ {differ} · unrepresentable {unrepresentable}"
    );
    println!("projection re-read: ok {reread_ok} · lost {reread_bad}");
    for (name, text) in &reread_samples {
        println!("LOST {name}\n  {text}");
    }
    for (name, original, rendered) in &samples {
        println!("DIFF {name}\n  was={original}\n  now={rendered}");
    }
    let mut sorted: Vec<_> = classes.into_iter().collect();
    sorted.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    for (key, count) in sorted.iter().take(12) {
        println!("CLASS {count:5}\n{key}");
    }
    for (reason, count) in &reasons {
        println!("  {count:5}  {reason}");
    }
}
