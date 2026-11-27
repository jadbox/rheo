//! Stage 0b: does a value-contract corpus exist?
//!
//! Counts candidate pairs where a function's doc states a value postcondition
//! (`returns the sum`, `never returns zero`, `returns x + y`) or a test asserts
//! a call's value (`assert_eq!(f(2, 3), 5)`). The count decides whether the
//! straight-line prover has a consumer.

use std::path::{Path, PathBuf};

fn files() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut roots = vec![root.join("src")];
    if let Ok(entries) = std::fs::read_dir(root.join("crates")) {
        for entry in entries.flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                roots.push(src);
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        collect(&root, &mut out);
    }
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

/// A doc sentence that states a value, not just a shape.
fn value_cue(text: &str) -> bool {
    let lower = text.to_lowercase();
    if !lower.contains("return") && !lower.contains("result is") {
        return false;
    }
    [
        "sum",
        "product",
        "difference",
        "quotient",
        "remainder",
        "count",
        "number of",
        "length",
        "size",
        "maximum",
        "minimum",
        "larger",
        "smaller",
        "zero",
        "true if",
        "false if",
        "true when",
        "false when",
        "the result",
        "x +",
        "a +",
        "+ b",
        "- b",
        "== ",
        "!= ",
        " / ",
        " * ",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

fn fn_name(line: &str) -> Option<&str> {
    let at = line.find("fn ")?;
    let prefix = line[..at].trim();
    let allowed = [
        "pub",
        "pub(crate)",
        "async",
        "unsafe",
        "const",
        "extern",
        "default",
    ];
    if !prefix.is_empty()
        && !prefix
            .split_whitespace()
            .all(|word| allowed.contains(&word))
    {
        return None;
    }
    let rest = &line[at + 3..];
    let name = rest
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .next()?;
    (!name.is_empty() && rest.contains('(')).then_some(name)
}

/// A free call's name: `add(2, 3)` -> `add`; a path or method is not v0.
fn callee_name(left: &str) -> Option<&str> {
    let at = left.find('(')?;
    let head = left[..at].trim();
    if head.contains("::") || head.contains('.') {
        return None;
    }
    let name = head
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .next()?;
    (!name.is_empty()).then_some(name)
}

/// Integer/bool literal arguments and expected value: the straight-line slice.
fn int_assert(left: &str, right: &str) -> bool {
    let Some(open) = left.find('(') else {
        return false;
    };
    let Some(close) = left.rfind(')') else {
        return false;
    };
    let args = &left[open + 1..close];
    let literal = |text: &str| {
        let text = text.trim();
        let unsigned = text.strip_prefix('-').unwrap_or(text);
        !unsigned.is_empty() && unsigned.chars().all(|ch| ch.is_ascii_digit() || ch == '_')
    };
    let expected = right
        .trim()
        .trim_end_matches(')')
        .trim_end_matches(';')
        .trim();
    let expected = expected == "true" || expected == "false" || literal(expected);
    let args_ok = args
        .split(',')
        .map(str::trim)
        .filter(|arg| !arg.is_empty())
        .all(literal);
    expected && args_ok
}

/// `assert_eq!(call(args), expected)` at top level: a value observation.
fn assert_pair(line: &str) -> Option<(&str, &str)> {
    let at = line.find("assert_eq!(")?;
    let rest = &line[at + "assert_eq!(".len()..];
    let mut depth = 0usize;
    let mut split = None;
    for (index, ch) in rest.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                split = Some(index);
                break;
            }
            _ => {}
        }
    }
    let comma = split?;
    let left = rest[..comma].trim();
    let right = rest[comma + 1..].trim();
    let expected = right
        .chars()
        .any(|ch| ch.is_ascii_digit() || ch == '"' || ch == '\'');
    (left.contains('(') && expected).then_some((left, right))
}

#[test]
fn value_contract_corpus_is_counted() {
    let files = files();
    let mut docs = Vec::new();
    let mut asserts = Vec::new();
    let mut local_asserts = Vec::new();
    let mut int_asserts = Vec::new();
    let mut domains: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let declared: std::collections::BTreeSet<&str> = text
            .lines()
            .filter_map(|line| fn_name(line.trim_start()))
            .collect();
        let mut block = String::new();
        let mut block_line = 0usize;
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("///") {
                if block.is_empty() {
                    block_line = index + 1;
                }
                block.push_str(rest);
                block.push(' ');
                continue;
            }
            if trimmed.starts_with('#') {
                continue;
            }
            if let Some(name) = fn_name(trimmed) {
                if value_cue(&block) {
                    docs.push(format!("{}:{}:{name}", path.display(), block_line));
                }
                block.clear();
                continue;
            }
            if let Some((left, right)) = assert_pair(trimmed) {
                let entry = format!("{}:{}:{left} == {right}", path.display(), index + 1);
                asserts.push(entry.clone());
                if let Some(callee) = callee_name(left)
                    && declared.contains(callee)
                {
                    local_asserts.push(entry.clone());
                    let domain = if left.contains('"') {
                        "string-arg"
                    } else if int_assert(left, right) {
                        int_asserts.push(entry);
                        "int-args-int-expected"
                    } else if left.contains('.') {
                        "path-or-method"
                    } else if left.contains("true") || left.contains("false") {
                        "bool-arg"
                    } else {
                        "other"
                    };
                    *domains.entry(domain).or_default() += 1;
                }
            }
            if !trimmed.is_empty() {
                block.clear();
            }
        }
    }
    println!(
        "value-contracts: files={} doc_candidates={} assert_candidates={} local_asserts={} int_asserts={} total={}",
        files.len(),
        docs.len(),
        asserts.len(),
        local_asserts.len(),
        int_asserts.len(),
        docs.len() + asserts.len()
    );
    for example in docs.iter().take(8) {
        println!("doc: {example}");
    }
    for example in local_asserts.iter().take(6) {
        println!("local: {example}");
    }
    for example in int_asserts.iter().take(10) {
        println!("int: {example}");
    }
    println!("domains: {domains:?}");
    assert!(!files.is_empty(), "no Rust sources found");
}
