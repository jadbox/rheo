//! Automatic prose↔code signatures from the repository's own doc comments.
//!
//! No hand-written doc sentence: the name comes from the adjacent declaration,
//! the prose supplies whatever return kind or arity it states, and pairs are
//! split by a stable hash into dev and held-out halves.

use rheo_reason::canonical::fnv1a64;
use rheo_reason::signature::{
    Verdict, compare_partial, from_doc_named, kind_from_body, kinds_agree,
};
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
    out.extend(std_files());
    out
}

/// The toolchain's Rust source, when installed. A second, much larger real
/// documentation source.
fn std_files() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let Some(home) = home else {
        return Vec::new();
    };
    let toolchains = home.join(".rustup/toolchains");
    let Ok(entries) = std::fs::read_dir(&toolchains) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let library = entry.path().join("lib/rustlib/src/rust/library");
        for name in ["core/src", "alloc/src", "std/src"] {
            let root = library.join(name);
            if root.is_dir() {
                collect(&root, &mut out);
            }
        }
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
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

struct Pair {
    name: String,
    source: String,
    body: String,
    doc: String,
    span: String,
}

fn pairs() -> Vec<Pair> {
    let mut out = Vec::new();
    for path in files() {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if !trimmed.starts_with("pub fn ") {
                continue;
            }
            let Some(name) = trimmed
                .strip_prefix("pub fn ")
                .and_then(|rest| rest.split(['(', '<', ' ']).next())
            else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let mut docs = Vec::new();
            let mut cursor = index;
            while cursor > 0 {
                let previous = lines[cursor - 1].trim_start();
                if let Some(rest) = previous.strip_prefix("///") {
                    docs.push(rest.trim());
                    cursor -= 1;
                    continue;
                }
                if previous.starts_with("#[")
                    || (previous.ends_with(']') && previous.contains("cfg"))
                {
                    cursor -= 1;
                    continue;
                }
                break;
            }
            if docs.is_empty() {
                continue;
            }
            docs.reverse();
            let mut source = String::new();
            for line in lines.iter().skip(index).take(8) {
                source.push_str(line);
                source.push('\n');
                if line.contains('{') {
                    break;
                }
            }
            let offset = text
                .lines()
                .take(index)
                .map(|line| line.len() + 1)
                .sum::<usize>();
            let body = rheo_reason::contract::body_of(&text, offset)
                .unwrap_or("")
                .to_string();
            out.push(Pair {
                name: name.to_string(),
                source,
                body,
                doc: docs.join(" "),
                span: format!("{}:{}", path.display(), index + 1),
            });
        }
    }
    out
}

#[test]
fn automatic_doc_comment_signatures_are_measured() {
    let pairs = pairs();
    let std_pairs = pairs
        .iter()
        .filter(|pair| pair.span.contains(".rustup"))
        .count();
    let repo_pairs = pairs.len() - std_pairs;
    assert!(pairs.len() >= 20, "only {} pairs", pairs.len());
    let mut stated = 0usize;
    let mut unstated = 0usize;
    let mut matches = 0usize;
    let mut mismatches = 0usize;
    let mut refusals = 0usize;
    let mut heldout = 0usize;
    let mut heldout_stated = 0usize;
    let mut heldout_matches = 0usize;
    let mut heldout_mismatches = 0usize;
    let mut heldout_refusals = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for pair in &pairs {
        let is_heldout = fnv1a64(pair.name.as_bytes()).is_multiple_of(2);
        let partial = match from_doc_named(&pair.name, &pair.doc) {
            Ok(partial) => partial,
            Err(_) => {
                unstated += 1;
                continue;
            }
        };
        stated += 1;
        if is_heldout {
            heldout += 1;
        }
        match compare_partial(&partial, &pair.source, &pair.span) {
            Verdict::Match => {
                matches += 1;
                if is_heldout {
                    heldout_matches += 1;
                    if std::env::var("RHEO_AUDIT").is_ok() && pair.name.len() % 3 == 0 {
                        println!(
                            "AUDIT match {} doc={:?} source={:?}",
                            pair.name, partial.ret, pair.source
                        );
                    }
                }
            }
            Verdict::Mismatch {
                field, doc, source, ..
            } => {
                mismatches += 1;
                if is_heldout {
                    heldout_mismatches += 1;
                }
                if is_heldout || std::env::var("RHEO_AUDIT").is_ok() {
                    println!(
                        "AUDIT mismatch {} heldout={is_heldout} field={field} doc={doc} source={source} | {}",
                        pair.name, pair.doc
                    );
                }
                failures.push(format!(
                    "{} ({}) {}: doc kind {doc} vs source {source} | {}",
                    pair.name, pair.span, field, pair.doc
                ));
            }
            Verdict::Refusal(_) => {
                refusals += 1;
                if is_heldout {
                    heldout_refusals += 1;
                }
            }
        }
        if is_heldout {
            heldout_stated += 1;
        }
    }
    let precision = matches as f64 / (matches + mismatches) as f64;
    // Of the docs that stated a comparable field, how many did the source confirm?
    let recall = matches as f64 / stated as f64;
    let refusal_rate = (refusals + unstated) as f64 / pairs.len() as f64;
    println!(
        "signature-auto: repo={repo_pairs} std={std_pairs} pairs={} stated={} heldout={heldout} heldout_stated={heldout_stated} matches={matches} heldout_matches={heldout_matches} mismatches={mismatches} heldout_mismatches={heldout_mismatches} refusals={refusals} heldout_refusals={heldout_refusals} unstated={unstated} precision={precision:.4} recall={recall:.4} refusal_rate={refusal_rate:.4}",
        pairs.len(),
        stated,
    );
    for failure in failures.iter().take(40) {
        println!("mismatch: {failure}");
    }
    // A real corpus contains doc imprecision (a tuple described by its
    // members, "formatted result" read as a Result). The gate is a precision
    // floor, not zero mismatches; the counts make the residue visible.
    assert!(
        precision >= 0.85,
        "precision {precision:.4} below the 0.85 floor: {failures:#?}"
    );
    // The audited residue, re-measured 2026-12-09 after the quoted-claim rule
    // fixed `has_select_return` (a backticked `Returns a vector …` example is
    // shown, not stated): `into_raw_parts` and `decode` describe a tuple by
    // its members, `as_str` is a true doc/code contradiction, and the three
    // `try_update` impls say "Returns a `Result` …" whose body reads as an
    // option (`Some(_)` in the same clause). A new name here is a parser
    // regression until audited.
    assert!(
        mismatches <= 6,
        "unaudited mismatch set grew to {mismatches}: {failures:#?}"
    );
    assert_eq!(
        heldout_mismatches, 0,
        "held-out mismatches are audited as zero: {failures:#?}"
    );
    assert!(
        std_pairs == 0 || heldout_stated >= 5,
        "held-out stated pairs too few: {heldout_stated}"
    );
}

#[test]
fn automatic_doc_body_kinds_are_measured() {
    let pairs = pairs();
    let mut stated = 0usize;
    let mut unstated = 0usize;
    let mut body_unknown = 0usize;
    let mut agree = 0usize;
    let mut disagree = 0usize;
    let mut heldout = 0usize;
    let mut heldout_agree = 0usize;
    let mut heldout_disagree = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for pair in &pairs {
        let Ok(partial) = from_doc_named(&pair.name, &pair.doc) else {
            unstated += 1;
            continue;
        };
        let Some(doc) = partial.ret else {
            unstated += 1;
            continue;
        };
        stated += 1;
        let body = kind_from_body(&pair.body);
        if body == rheo_reason::signature::ReturnKind::Unknown {
            body_unknown += 1;
            continue;
        }
        let is_heldout = fnv1a64(pair.name.as_bytes()).is_multiple_of(2);
        if is_heldout {
            heldout += 1;
        }
        if kinds_agree(doc, body) {
            agree += 1;
            if is_heldout {
                heldout_agree += 1;
            }
        } else {
            disagree += 1;
            if is_heldout {
                heldout_disagree += 1;
            }
            failures.push(format!(
                "{} ({}) doc={} body={} doc_sentence={:?} tail={:?}",
                pair.name,
                pair.span,
                doc.label(),
                body.label(),
                pair.doc,
                pair.body.trim().lines().last().unwrap_or("")
            ));
        }
    }
    let precision = agree as f64 / (agree + disagree) as f64;
    let recall = agree as f64 / stated as f64;
    let measured = agree + disagree;
    println!(
        "signature-body: pairs={} stated={} body_definite={} agree={} disagree={} body_unknown={} unstated={} heldout={} heldout_agree={} heldout_disagree={} precision={precision:.4} recall={recall:.4}",
        pairs.len(),
        stated,
        measured,
        agree,
        disagree,
        body_unknown,
        unstated,
        heldout,
        heldout_agree,
        heldout_disagree,
    );
    for failure in failures.iter().take(40) {
        println!("note: {failure}");
    }
    // The available prose states a kind for 326 of 2,648 documented functions,
    // and only a literal or constructor body can confirm it: the body
    // projection is a **low-yield** axis, not a 100+ benchmark. The floor is a
    // smoke test; the printed counts are the finding.
    assert!(
        measured >= 8,
        "only {measured} doc/body pairs with a definite kind"
    );
    assert!(precision >= 0.85, "precision {precision:.4} below floor");
    assert!(heldout >= 3, "held-out body pairs too few: {heldout}");
}
