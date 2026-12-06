//! Document-level comparison and logic questions.
//!
//! The scope is the numeric audit: a document's `Bound` claims (a limit with a
//! unit) are compared unit by unit. Non-numeric prose is out of scope, and the
//! report says so.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use plugin_lp::prose::{Audit, Role};

#[derive(Debug, Clone)]
struct Bound {
    value: String,
    section: String,
}

struct Doc {
    audit: Audit,
    bounds: BTreeMap<String, Bound>,
}

fn load(path: &Path) -> Result<Doc, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let audit = plugin_lp::prose::audit(&text);
    let mut bounds = BTreeMap::new();
    for claim in &audit.claims {
        if claim.role != Role::Bound {
            continue;
        }
        bounds.insert(
            claim.unit.clone(),
            Bound {
                value: claim.value_text(),
                section: claim.section.clone(),
            },
        );
    }
    Ok(Doc { audit, bounds })
}

fn status(audit: &Audit) -> (&'static str, u8) {
    if audit.contradicts() {
        ("inconsistent", 2)
    } else if audit.clean() {
        ("consistent", 0)
    } else {
        ("ambiguous", 1)
    }
}

/// Existing document paths named in the question, in order and deduplicated.
fn paths_in(text: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for token in text.split_whitespace() {
        let token = token.trim_matches(|ch: char| {
            matches!(
                ch,
                '?' | '.' | ',' | ':' | ';' | '"' | '\'' | '`' | '(' | ')' | '[' | ']'
            )
        });
        let path = Path::new(token);
        if path.is_file() && rheo_code::code_reader::is_prose_path(path) {
            let path = path.to_path_buf();
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

/// Compare the numeric bounds of two documents. A pair with no numeric bounds
/// on either side is not this law's question: return `None` so the reader's
/// claim comparison owns it (8.4).
fn compare(left: &Path, right: &Path) -> Result<Option<ExitCode>, String> {
    let left_doc = load(left)?;
    let right_doc = load(right)?;
    if left_doc.bounds.is_empty() && right_doc.bounds.is_empty() {
        return Ok(None);
    }
    println!("compare {} vs {}", left.display(), right.display());
    let mut contradictions = 0usize;
    let mut shared = 0usize;
    for (unit, a) in &left_doc.bounds {
        if let Some(b) = right_doc.bounds.get(unit) {
            shared += 1;
            if a.value != b.value {
                contradictions += 1;
                println!(
                    "  contradiction: {unit} · {} says {} ({}); {} says {} ({})",
                    left.display(),
                    a.value,
                    a.section,
                    right.display(),
                    b.value,
                    b.section
                );
            }
        }
    }
    let only_left: Vec<&String> = left_doc
        .bounds
        .keys()
        .filter(|unit| !right_doc.bounds.contains_key(*unit))
        .collect();
    let only_right: Vec<&String> = right_doc
        .bounds
        .keys()
        .filter(|unit| !left_doc.bounds.contains_key(*unit))
        .collect();
    for unit in &only_left {
        println!("  only {}: {unit}", left.display());
    }
    for unit in &only_right {
        println!("  only {}: {unit}", right.display());
    }
    let (left_status, _) = status(&left_doc.audit);
    let (right_status, _) = status(&right_doc.audit);
    println!(
        "  internal: {} {left_status}; {} {right_status}",
        left.display(),
        right.display()
    );
    let (verdict, exit) = if contradictions > 0 {
        ("contradict", 2)
    } else if shared == 0 {
        ("no shared numeric bounds", 1)
    } else {
        ("compatible", 0)
    };
    println!(
        "  verdict: {verdict} · {shared} shared units, {} only left, {} only right",
        only_left.len(),
        only_right.len()
    );
    println!("scope: numeric bounds only; non-numeric claims are not compared");
    Ok(Some(ExitCode::from(exit)))
}

/// Library text docs, bounded so a question does not scan a whole shelf.
fn library_docs(limit_docs: usize, limit_bytes: u64) -> (Vec<PathBuf>, usize, usize) {
    let Ok(entries) = rheo_library::entry::enumerate() else {
        return (Vec::new(), 0, 0);
    };
    let mut out = Vec::new();
    let mut skipped = 0usize;
    let mut bytes = 0u64;
    for entry in entries {
        let mut candidates = Vec::new();
        if entry.path.is_file() && rheo_library::entry::is_text_path(&entry.path) {
            candidates.push(entry.path.clone());
        }
        for doc in &entry.docs {
            if doc.is_text {
                candidates.push(doc.text_path.clone());
            }
        }
        for path in candidates {
            if out.len() >= limit_docs {
                skipped += 1;
                continue;
            }
            let Ok(meta) = std::fs::metadata(&path) else {
                skipped += 1;
                continue;
            };
            if bytes + meta.len() > limit_bytes {
                skipped += 1;
                continue;
            }
            bytes += meta.len();
            out.push(path);
        }
    }
    (out, skipped, bytes as usize)
}

fn logic(path: &Path, text: &str) -> Result<ExitCode, String> {
    let doc = load(path)?;
    let (internal, mut exit) = status(&doc.audit);
    println!("{}: internal {internal}", path.display());
    if doc.audit.contradicts() {
        print!("{}", doc.audit.render());
    }
    let against_library =
        text.contains("in general") || text.contains("library") || text.contains("global");
    if !against_library {
        println!("scope: internal numeric bounds only");
        return Ok(ExitCode::from(exit));
    }
    let (library, skipped, bytes) = library_docs(64, 8 * 1024 * 1024);
    let mut conflicts = 0usize;
    let mut compared = 0usize;
    println!(
        "library: {} text docs, {bytes} bytes; {skipped} skipped by the bound",
        library.len()
    );
    for other in library {
        if other == path {
            continue;
        }
        let Ok(other_doc) = load(&other) else {
            continue;
        };
        for (unit, a) in &doc.bounds {
            if let Some(b) = other_doc.bounds.get(unit) {
                compared += 1;
                if a.value != b.value {
                    conflicts += 1;
                    println!(
                        "  contradiction: {unit} · {} says {}; {} says {}",
                        path.display(),
                        a.value,
                        other.display(),
                        b.value
                    );
                }
            }
        }
    }
    if conflicts > 0 {
        exit = exit.max(2);
    } else if compared == 0 && exit == 0 {
        exit = 1;
    }
    println!("  library comparison: {compared} shared units, {conflicts} contradictions");
    println!("scope: numeric bounds only; non-numeric claims are not compared");
    Ok(ExitCode::from(exit))
}

/// Answer a document comparison or logic question before the prose reader.
pub(crate) fn questions(args: &[String]) -> Result<Option<ExitCode>, String> {
    // The reader owns JSON prompts and a document passed as its own argument
    // (`ask doc.md "does this document contradict itself?"`). These commands
    // answer only when the question itself names the document paths.
    if args
        .iter()
        .any(|arg| arg == "--json" || arg.starts_with('{'))
    {
        return Ok(None);
    }
    let text = args
        .iter()
        .filter(|arg| !arg.starts_with('-') && !Path::new(arg).is_file())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    let lower = text.to_lowercase();
    if [
        "this document",
        "this doc",
        "this file",
        "the document",
        "the file",
        "itself",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
    {
        return Ok(None);
    }
    let paths = paths_in(&text);
    if paths.is_empty() {
        return Ok(None);
    }
    let compares = lower.contains(" vs ")
        || lower.contains("versus")
        || lower.contains("compare")
        || lower.contains("differ")
        || lower.contains("contradict");
    if paths.len() >= 2 && compares {
        if let Some(code) = compare(&paths[0], &paths[1])? {
            return Ok(Some(code));
        }
        return Ok(None);
    }
    if paths.len() == 1
        && (lower.contains("logical")
            || lower.contains("illogical")
            || lower.contains("consistent")
            || lower.contains("contradict"))
    {
        return Ok(Some(logic(&paths[0], &lower)?));
    }
    Ok(None)
}
