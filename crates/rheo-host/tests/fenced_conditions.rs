//! The 67 fenced-condition docs, run through the contract checker.
//!
//! A doc that states a `# Panics`/`# Safety` condition as a fenced comparison is
//! the population the checker claims; proof-cite matching is not a gated
//! measurement, so this harness calls `check_in_file` per row and applies the
//! body-swap mutant (the same doc judged against the next function's body).

use std::path::PathBuf;

fn resolve(cite: &str) -> Option<PathBuf> {
    let cited = cite.rsplit_once(':')?.0;
    let rest = cited.strip_prefix("registry/")?;
    let (crate_name, rel) = rest.split_once('/')?;
    let home = std::env::var("HOME").ok()?;
    let base = std::path::Path::new(&home).join(".cargo/registry/src");
    for entry in std::fs::read_dir(base).ok()? {
        let candidate = entry.ok()?.path().join(crate_name).join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn doc_block(lines: &[&str], from: usize) -> String {
    let mut start = from;
    while start > 0 {
        let above = lines[start - 1].trim();
        if above.starts_with("///") || (above.starts_with("#[") && above.ends_with(']')) {
            start -= 1;
        } else {
            break;
        }
    }
    lines[start..=from]
        .iter()
        .filter_map(|line| line.trim().strip_prefix("///"))
        .map(|text| text.trim())
        .collect::<Vec<_>>()
        .join("\n")
}

fn body_end(lines: &[&str], from: usize) -> usize {
    let mut depth = 0i32;
    let mut started = false;
    let mut end = from;
    for (offset, line) in lines.iter().enumerate().skip(from) {
        depth += line.matches('{').count() as i32;
        depth -= line.matches('}').count() as i32;
        started |= line.contains('{');
        end = offset;
        if started && depth <= 0 {
            break;
        }
    }
    end
}

#[test]
fn the_fenced_conditions_through_the_checker() {
    let text = include_str!("gold/fenced-conditions.tsv");
    let mut rows = 0usize;
    let mut satisfied = 0usize;
    let mut refused = 0usize;
    let mut violated = 0usize;
    let mut survivors = 0usize;
    let mut samples = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.starts_with("cite\t") || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 2 {
            continue;
        }
        let (cite, function) = (fields[0], fields[1]);
        let Some(path) = resolve(cite) else {
            continue;
        };
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let lines: Vec<&str> = source.lines().collect();
        let line_no = cite
            .rsplit_once(':')
            .and_then(|(_, line)| line.parse::<usize>().ok())
            .unwrap_or(1)
            .saturating_sub(1);
        if line_no >= lines.len() {
            continue;
        }
        let doc = doc_block(&lines, line_no);
        if doc.is_empty() {
            continue;
        }
        rows += 1;
        let verdict = rheo_reason::contract::check_in_file(&doc, &source, function, cite);
        match &verdict {
            rheo_reason::contract::Verdict::Satisfied => {
                satisfied += 1;
                if samples.len() < 10 {
                    samples.push((function.to_string(), cite.to_string()));
                }
            }
            rheo_reason::contract::Verdict::Refused(_) => refused += 1,
            rheo_reason::contract::Verdict::Violated { .. } => violated += 1,
        }
        // Body-swap mutant: the next function after this body.
        let after = body_end(&lines, line_no) + 1;
        let next = lines
            .iter()
            .enumerate()
            .skip(after)
            .find_map(|(_, line)| {
                line.split("fn ")
                    .nth(1)
                    .and_then(|rest| rest.split(['(', '<', ' ']).next())
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
            });
        if matches!(verdict, rheo_reason::contract::Verdict::Satisfied)
            && let Some(next) = next
            && matches!(
                rheo_reason::contract::check_in_file(&doc, &source, &next, cite),
                rheo_reason::contract::Verdict::Satisfied
            )
        {
            survivors += 1;
        }
    }
    eprintln!(
        "FENCED rows={rows} satisfied={satisfied} refused={refused} violated={violated} survivors={survivors}"
    );
    for (function, cite) in &samples {
        eprintln!("  satisfied {function} [{cite}]");
    }
    assert!(rows >= 60, "the fenced gold has 67 rows, read {rows}");
}
