//! A bounded, test-driven edit search: the witness is the only oracle.
//!
//! Given a function and a failing test, enumerate single-token edits of the
//! function's body — comparison flips, boolean flips, integer ±1 — and keep the
//! first that turns the test green. The search never decides correctness: the
//! caller runs the witness on each candidate, and a candidate that does not
//! compile or does not pass is rejected by the run, not by a guess.
//!
//! This is the hand behind P12.2. It is deliberately small: it can restore a
//! changed condition or constant, and it must refuse a fix that needs a new
//! API. A refusal is a verdict, not a failure.

/// One candidate edit of the whole file, with its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub source: String,
    pub label: String,
}

/// What the search found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub source: String,
    pub label: String,
    pub tried: usize,
}

/// Why no edit was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoFunction,
    NoCandidate { tried: usize },
}

fn slice_at(source: &str, name: &str) -> Option<(usize, usize)> {
    let slice = rheo_reason::code_source::function_slice(source, name)?;
    let at = source.find(&slice)?;
    Some((at, at + slice.len()))
}

/// The candidate edits of one function's body, in a fixed order. A token that
/// is part of a longer operator is skipped (`<` inside `<=`, `=` inside `==`),
/// so a candidate is always a single, well-formed change.
pub fn candidates(source: &str, name: &str) -> Vec<Candidate> {
    let Some((start, end)) = slice_at(source, name) else {
        return Vec::new();
    };
    let slice = &source[start..end];
    let mut out: Vec<Candidate> = Vec::new();
    let mut push = |offset: usize, len: usize, replacement: &str, label: String| {
        let mut mutated = source.to_string();
        mutated.replace_range(start + offset..start + offset + len, replacement);
        if !out.iter().any(|candidate| candidate.source == mutated) {
            out.push(Candidate {
                source: mutated,
                label,
            });
        }
    };
    // Comparison and boolean operators. `<`/`>` alone are excluded: a generic
    // bracket is not a comparison, and the run would only waste a compile.
    for (needle, replacement) in [
        ("==", "!="),
        ("!=", "=="),
        ("<=", "<"),
        ("<", "<="),
        (">", ">="),
        (">=", ">"),
        ("&&", "||"),
        ("||", "&&"),
    ] {
        let mut from = 0;
        while let Some(rel) = slice[from..].find(needle) {
            let rel = from + rel;
            let after = slice.as_bytes().get(rel + needle.len()).copied();
            let skip = match needle {
                "==" | "!=" => after == Some(b'='),
                "<" | ">" => after == Some(b'='),
                _ => false,
                _ => false,
            };
            if !skip {
                push(
                    rel,
                    needle.len(),
                    replacement,
                    format!("{needle}->{replacement}"),
                );
            }
            from = rel + needle.len();
        }
    }
    // Boolean literals, at a word boundary.
    for (needle, replacement) in [("true", "false"), ("false", "true")] {
        let mut from = 0;
        while let Some(rel) = slice[from..].find(needle) {
            let rel = from + rel;
            let before = slice[..rel].chars().next_back();
            let after = slice[rel + needle.len()..].chars().next();
            let word = |ch: Option<char>| !ch.is_some_and(|ch| ch.is_alphanumeric() || ch == '_');
            if word(before) && word(after) {
                push(
                    rel,
                    needle.len(),
                    replacement,
                    format!("{needle}->{replacement}"),
                );
            }
            from = rel + needle.len();
        }
    }
    // Integer literals: ±1, only a plain decimal run (no float, no suffix, no
    // range operator swallowing the next name).
    let bytes = slice.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_digit() {
            index += 1;
            continue;
        }
        let first = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        let before = slice[..first].chars().next_back();
        let after = slice[index..].chars().next();
        let isolated = |ch: Option<char>| {
            !ch.is_some_and(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
        };
        if !isolated(before) || !isolated(after) {
            continue;
        }
        let Ok(value) = slice[first..index].parse::<i64>() else {
            continue;
        };
        if value > 1000 {
            continue;
        }
        for (next, label) in [(value + 1, "+1"), (value - 1, "-1")] {
            if next < 0 {
                continue;
            }
            let mut mutated = source.to_string();
            mutated.replace_range(start + first..start + index, &next.to_string());
            out.push(Candidate {
                source: mutated,
                label: format!("{value}->{next} ({label})"),
            });
        }
    }
    out
}

/// Run the witness on each candidate and return the first green one. `run`
/// writes the candidate, executes the test, and returns whether it passed; the
/// caller restores the original after the search.
pub fn search(
    source: &str,
    name: &str,
    mut run: impl FnMut(&str) -> bool,
) -> Result<Found, Refusal> {
    let candidates = candidates(source, name);
    if candidates.is_empty() {
        return Err(Refusal::NoFunction);
    }
    let tried = candidates.len();
    for candidate in candidates {
        if run(&candidate.source) {
            return Ok(Found {
                source: candidate.source,
                label: candidate.label,
                tried,
            });
        }
    }
    Err(Refusal::NoCandidate { tried })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    const SITE: &str = r#"
pub fn within(n: i32) -> bool {
    n < 10
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_boundary_is_exclusive() {
        assert!(super::within(9));
        assert!(!super::within(10));
    }
}
"#;
    const MUTANT: &str = r#"
pub fn within(n: i32) -> bool {
    n <= 10
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_boundary_is_exclusive() {
        assert!(super::within(9));
        assert!(!super::within(10));
    }
}
"#;

    fn run_with_rustc(source: &str, tag: &str) -> bool {
        let dir = std::env::temp_dir().join(format!("rheo-repair-search-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("site.rs");
        std::fs::write(&file, source).expect("site");
        let binary = dir.join("site");
        let build = Command::new("rustc")
            .args(["--edition", "2021", "--test"])
            .arg(&file)
            .arg("-o")
            .arg(&binary)
            .output()
            .expect("rustc runs");
        if !build.status.success() {
            return false;
        }
        Command::new(&binary)
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    }

    #[test]
    fn the_search_restores_a_changed_comparison() {
        let found = search(MUTANT, "within", |source| {
            run_with_rustc(source, "search")
        })
        .expect("a repair");
        assert_eq!(found.label, "<=-><");
        assert_eq!(found.source, SITE);
    }

    /// A boolean flip has one inverse; the search restores it. (A changed
    /// integer bound need not: `n < 10` and `n <= 9` are extensionally equal,
    /// so the witness cannot prefer one — the benchmark scores equivalence over
    /// a grid, not the historical spelling.)
    #[test]
    fn the_search_restores_a_flipped_boolean() {
        let enabled = "pub fn enabled() -> bool {\n    true\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn it_is_enabled() {\n        assert!(super::enabled());\n    }\n}\n";
        let disabled = enabled.replace("    true", "    false");
        let found = search(&disabled, "enabled", |source| {
            run_with_rustc(source, "boolean")
        })
        .expect("a repair");
        assert_eq!(found.label, "false->true");
        assert_eq!(found.source, enabled);
    }

    /// A fix that needs a new function is outside the grammar: the search
    /// refuses rather than invent one.
    #[test]
    fn a_fix_that_needs_a_new_api_is_refused() {
        let source = "pub fn keep(x: i32) -> bool {\n    x > 0\n}\n";
        let refusal = search(source, "keep", |_| false).expect_err("no edit");
        assert!(matches!(refusal, Refusal::NoCandidate { .. }));
    }
}
