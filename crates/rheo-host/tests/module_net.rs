//! Module net (P8.00): the level above the operation graph.
//!
//! The guide (README, whitepaper) speaks at module level; the graph speaks at
//! operation level. This census derives one functional summary per crate from
//! the graph — its operations, the guards they enforce, the refusals they
//! make — and scores every guide sentence that names that crate against the
//! summary by content-word overlap. It prints the ranked pairs for hand
//! labelling; nothing is wired and no verdict moves here.

use rheo_host::docdrift::{operation_graph, report};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const STOP: [&str; 24] = [
    "that", "this", "with", "from", "when", "then", "than", "into", "over", "also",
    "each", "their", "there", "these", "those", "which", "what", "have", "been", "does",
    "will", "must", "only", "same",
];

fn words(text: &str) -> BTreeSet<String> {
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| word.len() >= 4 && !STOP.contains(word))
        .map(str::to_string)
        .collect()
}

fn crate_of(file: &str) -> Option<String> {
    let mut parts = file.split('/');
    while let Some(part) = parts.next() {
        if part == "crates" {
            return parts.next().map(str::to_string);
        }
    }
    None
}

fn summary_of(ops: &[&rheo_host::docdrift::OperationNode]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for op in ops {
        if !op.name.is_empty() {
            out.push(op.name.clone());
        }
        for edge in op.guards.iter().chain(op.refusals.iter()) {
            if seen.insert(edge.detail.clone()) {
                out.push(edge.detail.clone());
            }
        }
    }
    out.join(" ")
}

/// camelCase or dashed surface -> snake_case identifier shape. An
/// uppercase run stays one word (`CoreIR` -> `core_ir`); a file
/// extension is dropped (`spec.rs` -> `spec`).
fn normalize_term(raw: &str) -> String {
    let raw = raw.trim().trim_matches('`');
    let raw = raw
        .rsplit("::")
        .next()
        .unwrap_or(raw)
        .rsplit('/')
        .next()
        .unwrap_or(raw)
        .trim_start_matches('-')
        .trim_end_matches("()");
    let raw = raw
        .strip_suffix(".rs")
        .or_else(|| raw.strip_suffix(".md"))
        .or_else(|| raw.strip_suffix(".ts"))
        .or_else(|| raw.strip_suffix(".py"))
        .unwrap_or(raw);
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for ch in raw.chars() {
        if ch.is_ascii_uppercase() {
            let boundary = prev.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit());
            if boundary {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(if ch == '-' { '_' } else { ch });
        }
        prev = Some(ch);
    }
    out
}

/// Guide prose only: fenced code, table rows, and heading markers are
/// structure, not sentences. Stripping them before splitting keeps a
/// heading or a table from becoming a claim blob.
fn prose_only(text: &str) -> String {
    let mut out = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.starts_with('|') {
            continue;
        }
        if trimmed.starts_with('#') {
            out.push('\n');
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Backticked spans in one sentence, in order.
fn backticked(sentence: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = sentence;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        let span = after[..close].trim();
        if !span.is_empty() && span.len() <= 60 {
            out.push(span.to_string());
        }
        rest = &after[close + 1..];
    }
    out
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn module_net_trial_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let crates = repo.join("crates");
    let report = report(&crates);
    let graph = operation_graph(&report, &crates, &[]);
    let mut by_crate: BTreeMap<String, Vec<&rheo_host::docdrift::OperationNode>> =
        BTreeMap::new();
    for op in &graph.operations {
        if let Some(name) = crate_of(&op.file) {
            by_crate.entry(name).or_default().push(op);
        }
    }
    let summaries: BTreeMap<String, String> = by_crate
        .iter()
        .map(|(name, ops)| (name.clone(), summary_of(ops)))
        .collect();
    eprintln!(
        "MN-GRAPH crates={} operations={}",
        summaries.len(),
        graph.operations.len()
    );
    let guides: Vec<PathBuf> = ["README.md", "docs/whitepaper.md"]
        .iter()
        .map(|rel| repo.join(rel))
        .filter(|path| path.is_file())
        .collect();
    let mut rows: Vec<(f64, String, String, String)> = Vec::new();
    let mut naming = 0usize;
    let mut classes: BTreeMap<&'static str, usize> = BTreeMap::new();
    for guide in &guides {
        let Ok(raw) = std::fs::read_to_string(guide) else {
            continue;
        };
        let text = prose_only(&raw);
        for sentence in rheo_reason::spec::spec_sentences(&text) {
            let lower = sentence.to_ascii_lowercase();
            for (crate_name, summary) in &summaries {
                let named = lower.contains(&format!("`{crate_name}`"))
                    || lower.contains(&format!("{crate_name} "));
                if !named {
                    continue;
                }
                naming += 1;
                let sentence_words = words(&sentence);
                if sentence_words.is_empty() {
                    continue;
                }
                let summary_words = words(summary);
                let hits: Vec<&String> = sentence_words
                    .iter()
                    .filter(|word| summary_words.contains(*word) && *word != crate_name)
                    .collect();
                if hits.is_empty() {
                    continue;
                }
                let score = hits.len() as f64 / sentence_words.len() as f64;
                let trimmed = sentence.trim_start();
                let is_table = trimmed.starts_with('|');
                let is_identity = lower.contains(&format!(" is `{crate_name}`"))
                    || lower.contains(&format!("`{crate_name}` is the"));
                let class = if is_table {
                    "table"
                } else if is_identity {
                    "identity"
                } else {
                    "capability"
                };
                *classes.entry(class).or_default() += 1;
                rows.push((
                    score,
                    crate_name.clone(),
                    sentence.trim().chars().take(150).collect(),
                    hits.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" "),
                ));
            }
        }
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    for (score, crate_name, sentence, hits) in rows.iter().take(40) {
        eprintln!("MN {score:.2} crate={crate_name} hits=[{hits}] sentence={sentence:?}");
    }
    let half = rows.iter().filter(|row| row.0 >= 0.5).count();
    eprintln!(
        "MN-TOTAL naming={naming} scored={} ge_half={half} classes={classes:?}",
        rows.len()
    );
    assert!(!summaries.is_empty(), "expected crate summaries");
}

/// P8.00 slice 2: the identifier-level guide-term pack. Only a
/// backticked term (the guide's own declared name) resolves, and only
/// exactly or as an identifier prefix of an operation the crate
/// actually has. Measures coverage (claims naming one resolvable
/// operation) and prints resolutions for hand labelling; no support
/// verdict is claimed — existence is not support.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn guide_term_pack_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let crates = repo.join("crates");
    let report = report(&crates);
    let graph = operation_graph(&report, &crates, &[]);
    // Per-crate operation identifiers: fn names plus resolved callee
    // targets (`=> path::name`).
    let mut identifiers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for op in &graph.operations {
        let Some(crate_name) = crate_of(&op.file) else {
            continue;
        };
        let set = identifiers.entry(crate_name).or_default();
        if !op.name.is_empty() {
            set.insert(op.name.clone());
        }
        for edge in &op.callees {
            if let Some((_, target)) = edge.detail.rsplit_once("=> ") {
                if let Some(name) = target.rsplit("::").next() {
                    if !name.is_empty() {
                        set.insert(name.trim().to_string());
                    }
                }
            }
        }
    }
    eprintln!(
        "MN2-IDENTS crates={} idents={}",
        identifiers.len(),
        identifiers.values().map(BTreeSet::len).sum::<usize>()
    );
    let guides: Vec<PathBuf> = ["README.md", "docs/whitepaper.md"]
        .iter()
        .map(|rel| repo.join(rel))
        .filter(|path| path.is_file())
        .collect();
    let (mut claims, mut with_term, mut terms, mut resolved_rows) = (0usize, 0usize, 0usize, 0usize);
    let mut unresolved_samples: Vec<String> = Vec::new();
    let mut resolved: Vec<(String, String, String)> = Vec::new();
    for guide in &guides {
        let Ok(raw) = std::fs::read_to_string(guide) else {
            continue;
        };
        let text = prose_only(&raw);
        for sentence in rheo_reason::spec::spec_sentences(&text) {
            let lower = sentence.to_ascii_lowercase();
            for (crate_name, idents) in &identifiers {
                let named = lower.contains(&format!("`{crate_name}`"))
                    || lower.contains(&format!("{crate_name} "));
                if !named {
                    continue;
                }
                claims += 1;
                let spans = backticked(&sentence);
                if spans.is_empty() {
                    continue;
                }
                with_term += 1;
                let mut hit = false;
                for span in &spans {
                    let term = normalize_term(span);
                    if term.len() < 4 || term == crate_name.replace('-', "_") {
                        continue;
                    }
                    terms += 1;
                    let found = idents.iter().find(|ident| {
                        **ident == term
                            || ident.strip_prefix(&term).is_some_and(|rest| rest.starts_with('_'))
                    });
                    match found {
                        Some(ident) => {
                            hit = true;
                            resolved.push((
                                crate_name.clone(),
                                term.clone(),
                                ident.clone(),
                            ));
                        }
                        None => {
                            if unresolved_samples.len() < 12 {
                                unresolved_samples.push(format!(
                                    "{crate_name}:{term} ({})",
                                    sentence.trim().chars().take(70).collect::<String>()
                                ));
                            }
                        }
                    }
                }
                if hit {
                    resolved_rows += 1;
                }
            }
        }
    }
    for (crate_name, term, ident) in resolved.iter().take(25) {
        eprintln!("MN2 {crate_name}: {term} -> {ident}");
    }
    for sample in &unresolved_samples {
        eprintln!("MN2-MISS {sample}");
    }
    eprintln!(
        "MN2-TOTAL claims={claims} with_backticked_term={with_term} terms={terms} resolved_terms={} resolved_claims={resolved_rows}",
        resolved.len()
    );
    assert!(terms > 0, "expected backticked terms in guide module claims");
}

/// P8.00 slice 3: the CLI-surface net. The guide names CLI surfaces
/// (`rheo-read --region`, `rheo clarify`), not operation identifiers,
/// so the checkable level between guide and code is the implemented
/// command/flag surface. A guide promise resolves when the literal
/// appears in the crate sources; an unresolved flag or verb is a
/// documented surface with no implementation (or a stale doc), printed
/// for triage. Existence only — never a claim that the behaviour
/// matches.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn cli_surface_net_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let crates = repo.join("crates");
    let mut sources = String::new();
    for path in rheo_read::contracts::rust_files(&crates) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            sources.push_str(&text);
            sources.push('\n');
        }
    }
    let guides: Vec<PathBuf> = ["README.md", "docs/whitepaper.md"]
        .iter()
        .map(|rel| repo.join(rel))
        .filter(|path| path.is_file())
        .collect();
    let mut flags: BTreeMap<String, usize> = BTreeMap::new();
    let mut verbs: BTreeMap<String, usize> = BTreeMap::new();
    for guide in &guides {
        let Ok(raw) = std::fs::read_to_string(guide) else {
            continue;
        };
        let text = prose_only(&raw);
        for token in text.split(|ch: char| ch.is_whitespace() || "`(),.;:>|".contains(ch)) {
            let token = token.trim();
            if let Some(flag) = token.strip_prefix("--") {
                let flag: String = flag
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
                    .collect();
                if flag.len() >= 3 {
                    *flags.entry(format!("--{flag}")).or_default() += 1;
                }
            }
        }
        // Verbs resolve only inside the guide's own backticked
        // invocation form (`rheo clarify <dir>`); bare prose ("rheo
        // answers") is not a declared command.
        for span in backticked(&text) {
            let words: Vec<&str> = span.split_whitespace().collect();
            if words.first().is_some_and(|word| word.starts_with("rheo")) {
                if let Some(verb) = words.get(1) {
                    let verb = verb
                        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-')
                        .to_string();
                    let is_verb = !verb.is_empty()
                        && verb.chars().next().is_some_and(|ch| ch.is_ascii_lowercase())
                        && verb
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
                    if is_verb {
                        *verbs.entry(verb).or_default() += 1;
                    }
                }
            }
        }
    }
    let flag_ok = |flag: &str| sources.contains(&format!("\"{flag}\"")) || sources.contains(flag);
    let (mut flags_found, mut flags_missing) = (0usize, 0usize);
    let mut miss_samples: Vec<String> = Vec::new();
    for (flag, count) in &flags {
        if flag_ok(flag) {
            flags_found += 1;
        } else {
            flags_missing += 1;
            if miss_samples.len() < 15 {
                miss_samples.push(format!("{flag} x{count}"));
            }
        }
    }
    let (mut verbs_found, mut verbs_missing) = (0usize, 0usize);
    let mut verb_misses: Vec<String> = Vec::new();
    for (verb, count) in &verbs {
        let literal = format!("\"{verb}\"");
        if sources.contains(&literal) {
            verbs_found += 1;
        } else {
            verbs_missing += 1;
            if verb_misses.len() < 12 {
                verb_misses.push(format!("{verb} x{count}"));
            }
        }
    }
    eprintln!(
        "MN3-TOTAL flags={} found={flags_found} missing={flags_missing} verbs={} found={verbs_found} missing={verbs_missing}",
        flags.len(),
        verbs.len()
    );
    for sample in &miss_samples {
        eprintln!("MN3-FLAGMISS {sample}");
    }
    for sample in &verb_misses {
        eprintln!("MN3-VERBMISS {sample}");
    }
    assert!(!flags.is_empty(), "expected documented flags");
}
