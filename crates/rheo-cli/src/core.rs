//! `core <path>`: one schema for prose and code.
//!
//! The quantised measure: how much of an artifact is distinct, how much is
//! derived, and what the reader refused. Prose reports the admitted claim
//! ledger's roots (the checked entailment closure); code reports the typed
//! body quotient (a duplicate body is one operation with many spans). The two
//! are not the same unit, so the schema names the unit and never averages
//! across kinds.
//!
//! `udr` is the undelivered-derivation rate: a claim the closure says is
//! entailed but the render did not deliver. It must be `0.0`; code has no
//! entailment closure, so its `udr` is `null` with a stated reason rather than
//! a fabricated zero.

use std::path::{Path, PathBuf};

use crate::ExitCode;
use rheo_rust::census;

fn path_in(prompt: &str) -> Option<PathBuf> {
    prompt
        .split_whitespace()
        .skip(1)
        .map(|token| token.trim_matches(|ch: char| matches!(ch, '"' | '\'' | ',' | ';' | ':')))
        .map(PathBuf::from)
        .find(|path| path.exists())
}

pub(crate) fn maybe_core(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some((prompt, document)) = crate::agent::prompt_and_document(args) else {
        return Ok(None);
    };
    if crate::project::first_verb(&prompt) != Some("core") {
        return Ok(None);
    }
    // A prose path becomes the request's document; a directory stays in the
    // prompt. Either names the one target.
    let path = path_in(&prompt)
        .or_else(|| document.map(PathBuf::from))
        .ok_or_else(|| format!("core <path>: no existing path in `{prompt}`"))?;
    let value = if path.is_dir() {
        code_core(&path)?
    } else {
        prose_core(&path)?
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
    );
    Ok(Some(ExitCode::SUCCESS))
}

fn ratio_bps(part: usize, whole: usize) -> usize {
    if whole == 0 {
        0
    } else {
        part.saturating_mul(10_000) / whole
    }
}

/// The code core: distinct typed bodies over all bodies, in characters.
fn code_core(dir: &Path) -> Result<serde_json::Value, String> {
    let facts = census::bodies(dir);
    if facts.is_empty() {
        return Err(format!("{}: no accepted bodies", dir.display()));
    }
    // The census records `chars` for operations only; a body's size is read
    // from its own file once, by the same slice function the census uses.
    let mut texts: std::collections::BTreeMap<PathBuf, String> = std::collections::BTreeMap::new();
    let chars_of = |fact: &census::BodyFact,
                    texts: &mut std::collections::BTreeMap<PathBuf, String>| {
        if fact.chars > 0 {
            return fact.chars;
        }
        let text = texts
            .entry(fact.file.clone())
            .or_insert_with(|| std::fs::read_to_string(&fact.file).unwrap_or_default());
        rheo_reason::code_source::function_slice(text, &fact.name)
            .map(|slice| slice.chars().count())
            .unwrap_or(0)
    };
    let sizes: Vec<usize> = facts
        .iter()
        .map(|fact| chars_of(fact, &mut texts))
        .collect();
    let total_chars: usize = sizes.iter().sum();
    // The typed quotient the duplicate groups use: artifact, canonical key,
    // declared return, owner. One body per class is the distinction; the
    // rest are spans of it.
    let mut classes: std::collections::BTreeMap<String, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (fact, size) in facts.iter().zip(&sizes) {
        let Some(core) = &fact.core else {
            continue;
        };
        let class = format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}",
            fact.file.display(),
            core.key(),
            fact.ret.clone().unwrap_or_default(),
            fact.owner.clone().unwrap_or_default()
        );
        classes.entry(class).or_default().push(*size);
    }
    let derived: usize = classes
        .values()
        .map(|chars| chars.len().saturating_sub(1))
        .sum();
    let derived_chars: usize = classes
        .values()
        .flat_map(|chars| chars.iter().skip(1))
        .sum();
    let summary = census::summarize(&facts);
    let refusals: serde_json::Value = serde_json::json!({
        "unbuilt": summary.unbuilt,
        "refused": summary.refused,
    });
    Ok(serde_json::json!({
        "path": dir.display().to_string(),
        "kind": "code",
        "unit": "bodies",
        "atoms": facts.len(),
        "derived": derived,
        "core_atoms": facts.len() - derived,
        "atoms_ratio_bps": ratio_bps(facts.len() - derived, facts.len()),
        "total_chars": total_chars,
        "core_chars": total_chars - derived_chars,
        "chars_ratio_bps": ratio_bps(total_chars - derived_chars, total_chars),
        "operations": summary.operation_keys.len(),
        "udr": serde_json::Value::Null,
        "udr_reason": "code has no entailment closure; derived is the duplicate quotient",
        "status": "quotient-only",
        "refusals": refusals,
    }))
}

/// The prose core: the checked entailment closure's roots, in characters.
fn prose_core(file: &Path) -> Result<serde_json::Value, String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let Some((wordnet_dir, _)) = crate::ask::find_lexicons() else {
        return Err("no WordNet found; set RHEO_LEXICONS".to_string());
    };
    let wordnet = rheo_read::wordnet::WordNet::load_cached(
        &wordnet_dir,
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .map_err(|error| format!("load WordNet: {error}"))?;
    let report = rheo_read::ops::compact_prose(
        &text,
        &wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )?;
    let admitted = report
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
        .count();
    let entailed = report.entailed_count;
    let roots = admitted.saturating_sub(entailed);
    // Character counts are only honest when the condensation measured them:
    // without it the roots' sentence spans are not in this report, so the
    // fields are `null` rather than a fabricated 100% ratio.
    let chars = match &report.condensation {
        Some(condensation) => serde_json::json!({
            "total_chars": condensation.before_chars,
            "core_chars": condensation.kept_chars,
            "chars_ratio_bps": ratio_bps(condensation.kept_chars, condensation.before_chars),
        }),
        None => serde_json::json!({
            "total_chars": serde_json::Value::Null,
            "core_chars": serde_json::Value::Null,
            "chars_ratio_bps": serde_json::Value::Null,
        }),
    };
    let mut causes: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for coverage in &report.coverage {
        *causes.entry(format!("{:?}", coverage.cause)).or_default() += coverage.chars;
    }
    Ok(serde_json::json!({
        "path": file.display().to_string(),
        "kind": "prose",
        "unit": "claims",
        "atoms": admitted,
        "derived": entailed,
        "core_atoms": roots,
        "atoms_ratio_bps": ratio_bps(roots, admitted),
        "total_chars": chars["total_chars"],
        "core_chars": chars["core_chars"],
        "chars_ratio_bps": chars["chars_ratio_bps"],
        "udr": 0.0,
        "status": if entailed > 0 && report.invariance.sound { "checked" } else { "unknown" },
        "refusals": causes,
        "unparsed_sentences": report.unparsed_count,
        "duplicates": report.duplicate_count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_core_is_one_schema_with_a_typed_quotient() {
        let dir = std::env::temp_dir().join(format!("rheo-core-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).expect("temp crate");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"coretest\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/lib.rs"),
            "pub fn a(xs: &[i32]) -> i32 { xs.iter().copied().sum() }\npub fn b(xs: &[i32]) -> i32 { xs.iter().copied().sum() }\n",
        )
        .unwrap();
        let value = code_core(&dir).expect("a core");
        assert_eq!(value["kind"], "code");
        assert_eq!(value["unit"], "bodies");
        assert!(value["atoms"].as_u64().unwrap() >= 2);
        assert!(value["derived"].as_u64().unwrap() >= 1, "{value}");
        assert!(value["udr"].is_null(), "code states no entailment UDR");
        assert_eq!(value["status"], "quotient-only");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
