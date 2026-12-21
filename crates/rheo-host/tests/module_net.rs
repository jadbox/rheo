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
    "that", "this", "with", "from", "when", "then", "than", "into", "over", "also", "each",
    "their", "there", "these", "those", "which", "what", "have", "been", "does", "will", "must",
    "only", "same",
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
    let mut by_crate: BTreeMap<String, Vec<&rheo_host::docdrift::OperationNode>> = BTreeMap::new();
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
                    hits.iter()
                        .map(|w| w.as_str())
                        .collect::<Vec<_>>()
                        .join(" "),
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
            if let Some((_, target)) = edge.detail.rsplit_once("=> ")
                && let Some(name) = target.rsplit("::").next()
                && !name.is_empty()
            {
                set.insert(name.trim().to_string());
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
    let (mut claims, mut with_term, mut terms, mut resolved_rows) =
        (0usize, 0usize, 0usize, 0usize);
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
                            || ident
                                .strip_prefix(&term)
                                .is_some_and(|rest| rest.starts_with('_'))
                    });
                    match found {
                        Some(ident) => {
                            hit = true;
                            resolved.push((crate_name.clone(), term.clone(), ident.clone()));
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
    assert!(
        terms > 0,
        "expected backticked terms in guide module claims"
    );
}

/// P8.00 slice 3: the CLI-surface net, over the library law
/// (`rheo_host::surface::surface`) — one implementation, no test copy.
/// Measured 2026-12-10: flags 40 documented / 40 implemented / 0 missing;
/// declared verbs 4 / 4 / 0. The 2026-12-08 drift (`--rebuild`, promised
/// at docs/whitepaper.md and absent from every source) was repaired in the
/// whitepaper: the code already implements `check`. Existence only: a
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
    assert!(
        surface.flags_missing.is_empty(),
        "the documented flag surface must resolve: {surface:?}"
    );
    assert!(surface.verbs_documented >= 4, "{surface:?}");
    assert!(surface.verbs_missing.is_empty(), "{surface:?}");
}

/// P8.00 slice 4: flag/binary scoping, over the library law
/// (`rheo_host::surface::scoped_surface`) with the declared per-binary
/// pack. Hand-label every non-ok row before any wiring.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn cli_surface_scope_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let scoped = rheo_host::surface::scoped_surface(&repo.join("crates"));
    for row in &scoped.rows {
        if row.status == "ok" {
            eprintln!("MN4-OK {} -> {}", row.flag, row.binary);
        } else {
            eprintln!(
                "MN4-{} {} documented for {}",
                row.status.to_ascii_uppercase(),
                row.flag,
                row.binary
            );
        }
    }
    eprintln!(
        "MN4-TOTAL rows={} ok={} misplaced={} missing={}",
        scoped.rows.len(),
        scoped.count("ok"),
        scoped.count("misplaced"),
        scoped.count("missing"),
    );
    assert!(!scoped.rows.is_empty(), "expected scoped flag rows");
}

/// P8.00 slice 5: module capability claims. Each guide sentence naming a
/// crate is scoped (paragraph marker through the pack, or the named
/// crate) and every backticked surface is resolved against that crate's
/// sources. Hand-label every supported claim before any wiring.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn capability_claim_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let claims = rheo_host::surface::capability_claims(&repo.join("crates"));
    let supported: Vec<_> = claims.iter().filter(|claim| claim.supported()).collect();
    for claim in claims.iter().filter(|claim| !claim.supported()) {
        let missing: Vec<&str> = claim
            .surfaces
            .iter()
            .filter(|(_, found)| !found)
            .map(|(span, _)| span.as_str())
            .collect();
        // Cite the guide line: the sentence's first words locate it.
        let line = std::fs::read_to_string(&claim.guide)
            .ok()
            .and_then(|raw| {
                let needle: String = claim.sentence.chars().take(40).collect();
                let at = raw.find(&needle)?;
                Some(raw[..at].matches('\n').count() + 1)
            })
            .unwrap_or(0);
        eprintln!(
            "MN5-PARTIAL crate={} cite={}:{line} missing={missing:?} sentence={:?}",
            claim.crate_name,
            claim.guide.rsplit('/').next().unwrap_or(&claim.guide),
            claim.sentence
        );
    }
    for claim in &supported {
        eprintln!(
            "MN5-SUPPORTED crate={} surfaces={:?} sentence={:?}",
            claim.crate_name,
            claim
                .surfaces
                .iter()
                .map(|(span, _)| span.as_str())
                .collect::<Vec<_>>(),
            claim.sentence
        );
    }
    // Mutant battery: every supported claim must die when a surface is
    // tampered, and a two-owner flag must refuse (ambiguity).
    let (mut kills, mut total) = (0usize, 0usize);
    for claim in &supported {
        let (k, t) = claim.mutants_dead(&repo.join("crates"));
        if k != t {
            eprintln!(
                "MN5-SURVIVOR crate={} killed={k}/{t} surfaces={:?}",
                claim.crate_name,
                claim
                    .surfaces
                    .iter()
                    .map(|(span, _)| span.as_str())
                    .collect::<Vec<_>>()
            );
        }
        kills += k;
        total += t;
    }
    eprintln!("MN5-MUTANTS kills={kills} total={total}");
    eprintln!(
        "MN5-TOTAL claims={} with_surfaces={} supported={}",
        claims.len(),
        claims
            .iter()
            .filter(|claim| !claim.surfaces.is_empty())
            .count(),
        supported.len()
    );
    assert_eq!(kills, total, "a supported claim survived a mutant");
    assert!(!claims.is_empty(), "expected module capability claims");
}

/// P8.00 slice 5 partition pin: every partial capability claim hand-labelled.
/// The 2026-12-08 residue was one genuine doc drift (`--rebuild`) and seven
/// prose-level names (vocabulary, concepts, a code fragment, an external
/// dependency, a decision id, a historical file). The drift was repaired in
/// the whitepaper on 2026-12-10 (the code implements `check`), so the residue
/// is the seven prose rows. The cross-crate row (`artifactChanges`/`--sarif`
/// in rheo-cli's SARIF reader) resolved once per-surface ownership and
/// unique-implementer rules landed.
#[test]
fn capability_partial_partition_is_pinned() {
    let gold = include_str!("gold/capability-partials.tsv");
    let rows: Vec<Vec<&str>> = gold
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.split('\t').collect())
        .collect();
    assert_eq!(rows.len(), 7, "{rows:?}");
    let count = |label: &str| rows.iter().filter(|row| row[3] == label).count();
    assert_eq!(count("drift"), 0, "{rows:?}");
    assert_eq!(count("cross_crate"), 0, "{rows:?}");
    assert_eq!(count("prose"), 7, "{rows:?}");
}
