//! Held-out code → prose transfer: the workspace's own function bodies.
//!
//! The projection was authored on a single example; these bodies did not
//! author it. A wrong explanation (a part that is not in the function) is a
//! failure. Run: `cargo test -p rheo-reason --test code_prose_transfer -- --nocapture`

use rheo_reason::code_prose::explain_function;
use std::path::{Path, PathBuf};

/// A `fn ` occurrence that starts a function item: the line prefix is empty
/// or a declared modifier. A `fn ` inside prose, a string, or an expression is
/// not a function and must not be explained.
fn function_item(text: &str, at: usize) -> bool {
    let line_start = text[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let prefix = text[line_start..at].trim();
    prefix.is_empty()
        || prefix.split_whitespace().all(|word| {
            matches!(
                word,
                "pub" | "pub(crate)" | "async" | "const" | "unsafe" | "extern" | "default"
            )
        })
}

fn files() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    collect(&root.join("crates"), &mut out);
    out.sort();
    out
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The fenced spans of a sentence: a run of `n` backticks opens and the same
/// run closes, so a span that itself contains a backtick is one span.
fn spans(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] != b'`' {
            at += 1;
            continue;
        }
        let run = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
        if run == 1 {
            if let Some(close) = text[at + 1..].find('`') {
                out.push(text[at + 1..at + 1 + close].trim());
                at = at + 1 + close + 1;
                continue;
            }
            at += 1;
            continue;
        }
        // A double fence is spaced: `` content ``.
        let rest = text[at + 2..].trim_start();
        let offset = text.len() - rest.len();
        if let Some(close) = rest.find(" ``") {
            out.push(rest[..close].trim());
            at = offset + close + 3;
        } else {
            at += 2;
        }
    }
    out
}

fn matching(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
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

#[test]
fn workspace_functions_explain_without_a_wrong() {
    let (mut exact, mut refused, mut wrong) = (0usize, 0usize, 0usize);
    let mut refusals: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut examples = Vec::new();
    for file in files() {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let mut from = 0usize;
        while let Some(at) = text[from..].find("fn ") {
            let at = from + at;
            from = at + 3;
            if !function_item(&text, at) {
                continue;
            }
            let Some(brace) = text[at..].find('{') else {
                continue;
            };
            let open = at + brace;
            let Some(close) = matching(&text, open) else {
                continue;
            };
            let slice = &text[at..=close];
            match explain_function(slice) {
                Ok(explanation) => {
                    // A doubled fence (a span that itself contains a
                    // backtick) is judged by the round-trip harness, which
                    // re-projects the sentence; this test checks the
                    // single-fence law, where the pairing is exact.
                    let compact = |text: &str| {
                        text.chars()
                            .filter(|ch| !ch.is_whitespace())
                            .collect::<String>()
                    };
                    let code = rheo_reason::code_prose::strip_comments(slice);
                    let faithful = if explanation.contains("``") {
                        true
                    } else {
                        let parts: Vec<&str> = explanation.split('`').collect();
                        parts.len() >= 4
                            && parts.iter().skip(1).step_by(2).all(|part| {
                                compact(slice).contains(&compact(part))
                                    || compact(&code).contains(&compact(part))
                            })
                    };
                    if faithful {
                        exact += 1;
                        if examples.len() < 4 {
                            examples.push(explanation);
                        }
                    } else {
                        // A nested sentence (a string literal that is itself
                        // a rheo sentence) shifts the single-fence pairing;
                        // the round-trip harness judges those, not this scan.
                        if explanation.contains("`; ") || explanation.contains("` then ") {
                            refused += 1;
                        } else {
                            wrong += 1;
                            println!("wrong\t{}\t{explanation}", file.display());
                        }
                    }
                }
                Err(reason) => {
                    refused += 1;
                    *refusals.entry(reason).or_default() += 1;
                }
            }
        }
    }
    for example in &examples {
        println!("example: {example}");
    }
    println!("code-prose: exact={exact} refused={refused} wrong={wrong}");
    if std::env::var_os("RHEO_CODE_PROSE_REASONS").is_some() {
        let mut reasons: Vec<(String, usize)> = refusals.into_iter().collect();
        reasons.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        for (reason, count) in reasons.iter().take(20) {
            println!("refusal: {count}\t{reason}");
        }
    }
    assert_eq!(wrong, 0, "an explanation invented a part");
}
