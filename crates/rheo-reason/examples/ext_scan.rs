//! External code→prose scan: explain each library function in a real crate
//! and check that every backticked span occurs in the body (comments excluded).
//!
//! Run:
//! `cargo run -q -p rheo-reason --example ext_scan -- <crate-dir> [...]`
//!
//! `#[cfg(test)]` ranges are skipped so the count is library code. The scan is
//! coverage, not derivation: a verbatim quote passes, and the round trip is
//! the bar for an explanation.

use rheo_reason::code_prose::{explain_function, strip_comments};
use rheo_reason::test_contract::code_only;
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn function_item(code: &str, at: usize) -> bool {
    let line_start = code[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let prefix = code[line_start..at].trim();
    prefix.is_empty()
        || prefix.split_whitespace().all(|word| {
            matches!(
                word,
                "pub" | "pub(crate)" | "async" | "const" | "unsafe" | "extern" | "default"
            )
        })
}

fn matching(code: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in code[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// Byte ranges of `#[cfg(test)]` modules, so library code is counted alone.
fn test_ranges(code: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(at) = code[from..].find("#[cfg(test)]") {
        let at = from + at;
        from = at + "#[cfg(test)]".len();
        let Some(brace) = code[at..].find('{') else {
            continue;
        };
        let open = at + brace;
        let Some(close) = matching(code, open) else {
            continue;
        };
        out.push((at, close));
        from = close + 1;
    }
    out
}

fn compact(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn faithful(explanation: &str, slice: &str) -> bool {
    let parts: Vec<&str> = explanation.split('`').collect();
    if parts.len() < 4 {
        return false;
    }
    let code = strip_comments(slice);
    parts.iter().skip(1).step_by(2).all(|part| {
        compact(slice).contains(&compact(part)) || compact(&code).contains(&compact(part))
    })
}

fn main() {
    let mut exact = 0usize;
    let mut refused = 0usize;
    let mut wrong = 0usize;
    let mut shown = 0usize;
    for root in std::env::args().skip(1).map(PathBuf::from) {
        let mut sources = Vec::new();
        files(&root.join("src"), &mut sources);
        let (mut ce, mut cr, mut cw) = (0usize, 0usize, 0usize);
        for file in &sources {
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let code = code_only(&text);
            let tests = test_ranges(&code);
            let mut from = 0usize;
            while let Some(at) = code[from..].find("fn ") {
                let at = from + at;
                from = at + 3;
                if !function_item(&code, at) || tests.iter().any(|(s, e)| at >= *s && at <= *e) {
                    continue;
                }
                let Some(brace) = code[at..].find('{') else {
                    continue;
                };
                let open = at + brace;
                let Some(close) = matching(&code, open) else {
                    continue;
                };
                let slice = &text[at..=close];
                let name = text[at + 3..].split('(').next().unwrap_or("").trim();
                match explain_function(slice) {
                    Ok(explanation) if faithful(&explanation, slice) => ce += 1,
                    Ok(explanation) => {
                        cw += 1;
                        if shown < 10 {
                            println!("WRONG\t{}\t{name}\t{explanation}", file.display());
                            shown += 1;
                        }
                    }
                    Err(_) => cr += 1,
                }
            }
        }
        println!(
            "crate\t{}\texact={ce} refused={cr} wrong={cw}",
            root.file_name().unwrap_or_default().to_string_lossy()
        );
        exact += ce;
        refused += cr;
        wrong += cw;
    }
    println!("total\texact={exact} refused={refused} wrong={wrong}");
}
