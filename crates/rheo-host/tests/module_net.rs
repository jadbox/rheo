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

/// The crate directory after the **last** `/crates/` in the path: a
/// build path can carry an earlier `crates/<crate>/../../crates/…`,
/// so the first match would attribute every file to one crate.
fn crate_of(file: &str) -> Option<String> {
    let at = file.rfind("/crates/")?;
    file[at + "/crates/".len()..]
        .split('/')
        .next()
        .filter(|name| !name.is_empty())
        .map(str::to_string)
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

/// P8.00 slice 3: the CLI-surface net, over the library law
/// (`rheo_host::surface::surface`) — one implementation, no test copy.
/// Measured 2026-12-08: flags 37 documented / 36 implemented / 1
/// missing (`--rebuild`, promised at docs/whitepaper.md:739 and absent
/// from every source); declared verbs 4 / 4 / 0. Existence only: a
/// resolved surface is not proof its behaviour matches the words.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn cli_surface_net_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let surface = rheo_host::surface::surface(&repo.join("crates"));
    eprintln!(
        "MN3-TOTAL flags={} found={} missing={:?} verbs={} found={} missing={:?} bps={}",
        surface.flags_documented,
        surface.flags_implemented,
        surface.flags_missing,
        surface.verbs_documented,
        surface.verbs_implemented,
        surface.verbs_missing,
        surface.missing_bps(),
    );
    assert!(
        surface.flags_documented >= 30,
        "expected the documented flag surface: {surface:?}"
    );
    assert_eq!(
        surface.flags_missing,
        vec!["--rebuild".to_string()],
        "the single deliberately recorded stale surface: {surface:?}"
    );
    assert!(surface.verbs_documented >= 4, "{surface:?}");
    assert!(surface.verbs_missing.is_empty(), "{surface:?}");
}

/// P8.00 slice 4: flag/binary scoping — MEASURED AND REFUSED.
/// The ledger above resolves a documented flag anywhere in the tree;
/// this asks the sharper question — is the flag documented for the
/// binary whose crate implements it? Attribution tries the nearest
/// preceding binary token in the sentence, then the enclosing bold
/// heading via a declared word table. Hand-labelled 2026-12-08: of the
/// 6 non-ok rows every attribution is wrong — `--json` (Library
/// heading) belongs to `rheo-cli`; `--no-library` and `--reader`
/// (CLI heading) belong to `rheo-serve`; `--layout` belongs to
/// `rheo-read`; `--rebuild` is genuine but the sentence's only binary
/// token is `rheo-math`. Precision 0/6, so nothing is wired: the guide
/// scopes flags by prose context ("the service routes…"), not by any
/// mechanical key. A lawful scoping key would have to be declared (a
/// per-binary surface pack), which is a different slice.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn cli_surface_scope_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let crates = repo.join("crates");
    // crate -> sources
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for path in rheo_read::contracts::rust_files(&crates) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let name = crate_of(&path.display().to_string()).unwrap_or_default();
        if !name.is_empty() {
            texts.entry(name).or_default().push_str(&text);
        }
    }
    let binary_crate = |binary: &str| -> Option<String> {
        let crate_name = if binary == "rheo" {
            "rheo-cli".to_string()
        } else {
            binary.to_string()
        };
        texts.contains_key(&crate_name).then_some(crate_name)
    };
    let mut guides = vec![repo.join("README.md"), repo.join("docs/whitepaper.md")];
    guides.retain(|path| path.is_file());
    let (mut pairs, mut ok, mut misplaced, mut missing) = (0usize, 0usize, 0usize, 0usize);
    let mut misplaced_rows: Vec<String> = Vec::new();
    let mut missing_rows: Vec<String> = Vec::new();
    for guide in &guides {
        let Ok(raw) = std::fs::read_to_string(guide) else {
            continue;
        };
        // Paragraphs carry the guide's own scoping key: the bold or `#`
        // heading above them.
        let mut heading = String::new();
        let mut paragraphs: Vec<(String, String)> = Vec::new();
        let mut current = String::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#')
                || (trimmed.starts_with("**") && trimmed.ends_with("**"))
            {
                if !current.trim().is_empty() {
                    paragraphs.push((heading.clone(), current.clone()));
                    current.clear();
                }
                heading = trimmed
                    .trim_matches(|ch: char| ch == '#' || ch == '*' || ch.is_whitespace())
                    .trim_end_matches('.')
                    .to_string();
                continue;
            }
            if trimmed.starts_with('|') || trimmed.starts_with("```") {
                continue;
            }
            if trimmed.is_empty() {
                if !current.trim().is_empty() {
                    paragraphs.push((heading.clone(), current.clone()));
                    current.clear();
                }
                continue;
            }
            current.push_str(line);
            current.push(' ');
        }
        if !current.trim().is_empty() {
            paragraphs.push((heading.clone(), current.clone()));
        }
        for (heading, paragraph) in &paragraphs {
        for sentence in rheo_reason::spec::spec_sentences(paragraph) {
            // Binary tokens and flag tokens with their byte offsets.
            let mut binaries: Vec<(usize, String)> = Vec::new();
            let mut flags: Vec<(usize, String)> = Vec::new();
            let mut at = 0usize;
            for token in sentence.split_whitespace() {
                let start = sentence[at..].find(token).map(|rel| at + rel).unwrap_or(at);
                at = start + token.len();
                let bare = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-' && ch != '_');
                // A URI scheme token (`rheo-library:///`) is a resource
                // name, not a binary; it never attributes a flag.
                if bare.starts_with("rheo")
                    && bare
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
                    && !token.contains("://")
                {
                    binaries.push((start, bare.to_string()));
                }
                if let Some(flag) = bare.strip_prefix("--") {
                    let flag: String = flag
                        .chars()
                        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
                        .collect();
                    if flag.len() >= 3 {
                        flags.push((start, format!("--{flag}")));
                    }
                }
            }
            for (flag_at, flag) in &flags {
                // Attribution needs a binary before the flag in the same
                // sentence; a lone binary anywhere is the fallback. A flag
                // preceding every binary mention is unattributed, never
                // guessed.
                let before = binaries
                    .iter()
                    .filter(|(pos, _)| pos < flag_at)
                    .max_by_key(|(pos, _)| *pos);
                // No binary before the flag: the guide's own scoping key
                // is the enclosing bold heading ("**Service.**").
                let heading_binary = || -> Option<String> {
                    let lower = heading.to_ascii_lowercase();
                    let table = [
                        ("service", "rheo-serve"),
                        ("reader", "rheo-read"),
                        ("cli", "rheo-cli"),
                        ("engine", "rheo-reason"),
                        ("library", "rheo-library"),
                        ("host", "rheo-host"),
                    ];
                    table
                        .iter()
                        .find(|(word, _)| lower.contains(word))
                        .map(|(_, binary)| binary.to_string())
                };
                let Some(binary) = before
                    .map(|(_, binary)| binary.clone())
                    .or_else(heading_binary)
                else {
                    continue;
                };
                let Some(crate_name) = binary_crate(&binary) else {
                    continue;
                };
                let Some(text) = texts.get(&crate_name) else {
                    continue;
                };
                pairs += 1;
                let here = text.contains(flag.as_str());
                let anywhere = texts.values().any(|body| body.contains(flag.as_str()));
                if here {
                    ok += 1;
                } else if anywhere {
                    misplaced += 1;
                    if misplaced_rows.len() < 15 {
                        misplaced_rows.push(format!("{flag} documented for {binary}, absent from {crate_name}"));
                    }
                } else {
                    missing += 1;
                    if missing_rows.len() < 15 {
                        missing_rows.push(format!("{flag} documented for {binary}, absent everywhere"));
                    }
                }
            }
        }
        }
    }
    for row in &misplaced_rows {
        eprintln!("MN4-MISPLACED {row}");
    }
    for row in &missing_rows {
        eprintln!("MN4-MISSING {row}");
    }
    eprintln!(
        "MN4-TOTAL pairs={pairs} ok={ok} misplaced={misplaced} missing={missing} crates={}",
        texts.len()
    );
    assert!(pairs > 0, "expected scoped flag pairs");
}
