//! The derived-knowledge sidecar: the reader's reasoning, not its render.
//!
//! The `--ask` ledger persists the index and the claim/event graph. The
//! entailment edges, the class closure, and the weed receipts are rebuilt on
//! every compact; this module persists them so a second read does not reason
//! over the same book again. The render is never cached (decision 0067), and a
//! derived edge is never `Observed`.
//!
//! The key names every input that can change the reasoning: the document, the
//! roster, the lexicon, the reader, the envelope contract, and this module's
//! version. A changed component is a different cache; an absent cache is a
//! rebuild; a cache whose manifest or body does not match is a refusal, not a
//! silent rebuild.

use crate::index;
use crate::ledger::{clean, manifest, parse_hash};
use crate::ops::{Citation, ClosureReport, DerivedKnowledge, Entailment, WeedFinding};
use std::fs;
use std::path::{Path, PathBuf};

/// Bump when the sidecar's body meaning changes. It is part of the key.
pub const KNOWLEDGE_VERSION: u32 = rheo_effect::KNOWLEDGE_VERSION;

/// One cache identity. Every component is an input to the derived body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnowledgeKey {
    pub document: u64,
    pub roster: u64,
    pub lexicon: u64,
    pub reader: u32,
    pub envelope: u32,
    pub knowledge: u32,
}

impl KnowledgeKey {
    pub fn new(document: u64, roster: u64, lexicon: u64, reader: u32) -> Self {
        Self {
            document,
            roster,
            lexicon,
            reader,
            envelope: rheo_effect::ENVELOPE_CONTRACT,
            knowledge: KNOWLEDGE_VERSION,
        }
    }

    /// The directory name. One key, one directory; no flag.
    pub fn dir_name(&self) -> String {
        format!(
            "knowledge-{:016x}-{:016x}-l{:016x}-r{}-c{}-k{}",
            self.document, self.roster, self.lexicon, self.reader, self.envelope, self.knowledge
        )
    }

    pub fn path(&self, cache: &Path) -> PathBuf {
        cache.join(self.dir_name())
    }
}

/// The ask cache root. One default for the reader and the CLI, so a library
/// read and a sidecar read share the same directory.
pub fn default_cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RHEO_ASK_CACHE") {
        return PathBuf::from(dir);
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".cache/rheo-llm/ask"))
        .unwrap_or_else(|| std::env::temp_dir().join("rheo-llm-ask"))
}

/// A cache read's three outcomes. `Invalid` is a refusal, never a rebuild: a
/// tampered cache must not be hidden by a fresh run.
#[derive(Debug)]
pub enum Loaded {
    Hit(DerivedKnowledge),
    Missing,
    Invalid(String),
}

/// Read the sidecar at `dir`. The manifest must name this key, and the body
/// must hash to the manifest's digest.
pub fn load(dir: &Path, key: &KnowledgeKey) -> Loaded {
    if !dir.is_dir() {
        return Loaded::Missing;
    }
    let manifest = match manifest(dir.join("knowledge.manifest.tsv")) {
        Ok(manifest) => manifest,
        Err(_) => return Loaded::Missing,
    };
    let named = |name: &str, expected: u64| -> Result<(), String> {
        let actual = parse_hash(&manifest, name)?;
        if actual != expected {
            return Err(format!("knowledge key: {name} changed"));
        }
        Ok(())
    };
    if let Err(error) = named("document", key.document)
        .and_then(|_| named("roster", key.roster))
        .and_then(|_| named("lexicon", key.lexicon))
    {
        return Loaded::Invalid(error);
    }
    for (name, expected) in [
        ("reader", key.reader),
        ("envelope", key.envelope),
        ("knowledge", key.knowledge),
    ] {
        match manifest
            .get(name)
            .and_then(|value| value.parse::<u32>().ok())
        {
            Some(actual) if actual == expected => {}
            _ => return Loaded::Invalid(format!("knowledge key: {name} changed")),
        }
    }
    let entailments = match fs::read_to_string(dir.join("entailments.tsv")) {
        Ok(text) => text,
        Err(_) => return Loaded::Invalid("knowledge: missing entailments.tsv".to_string()),
    };
    let closure = match fs::read_to_string(dir.join("closure.tsv")) {
        Ok(text) => text,
        Err(_) => return Loaded::Invalid("knowledge: missing closure.tsv".to_string()),
    };
    let weed = match fs::read_to_string(dir.join("weed.tsv")) {
        Ok(text) => text,
        Err(_) => return Loaded::Invalid("knowledge: missing weed.tsv".to_string()),
    };
    let digest = parse_hash(&manifest, "hash").unwrap_or(0);
    if digest != body_digest(&[&entailments, &closure, &weed]) {
        return Loaded::Invalid("knowledge: the body does not match its digest".to_string());
    }
    let Some(entailments) = parse_entailments(&entailments) else {
        return Loaded::Invalid("knowledge: a malformed entailment row".to_string());
    };
    let Some(closure) = parse_closure(&closure) else {
        return Loaded::Invalid("knowledge: a malformed closure row".to_string());
    };
    let Some(weed) = parse_weed(&weed) else {
        return Loaded::Invalid("knowledge: a malformed weed row".to_string());
    };
    Loaded::Hit(DerivedKnowledge {
        entailments,
        closure,
        weed,
    })
}

/// Write the sidecar. The manifest is written last, so a partial body is a
/// missing/invalid cache, never a hit.
pub fn save(dir: &Path, key: &KnowledgeKey, knowledge: &DerivedKnowledge) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let entailments = entailments_tsv(&knowledge.entailments);
    let closure = closure_tsv(&knowledge.closure);
    let weed = weed_tsv(&knowledge.weed);
    for (name, body) in [
        ("entailments.tsv", &entailments),
        ("closure.tsv", &closure),
        ("weed.tsv", &weed),
    ] {
        fs::write(dir.join(name), body)
            .map_err(|error| format!("{}: {error}", dir.join(name).display()))?;
    }
    let manifest = format!(
        "document\t{:016x}\nroster\t{:016x}\nlexicon\t{:016x}\nreader\t{}\nenvelope\t{}\nknowledge\t{}\nhash\t{:016x}\n",
        key.document,
        key.roster,
        key.lexicon,
        key.reader,
        key.envelope,
        key.knowledge,
        body_digest(&[&entailments, &closure, &weed])
    );
    fs::write(dir.join("knowledge.manifest.tsv"), manifest)
        .map_err(|error| format!("{}: {error}", dir.join("knowledge.manifest.tsv").display()))
}

/// The roster's content digest: aliases and displays sorted, so a reordered
/// roster file is the same roster and an edited one is not.
pub fn roster_digest(roster: Option<&index::Roster>) -> u64 {
    roster.map(index::Roster::digest).unwrap_or(0)
}

fn body_digest(parts: &[&str]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for part in parts {
        for byte in part.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn entailments_tsv(entailments: &[Entailment]) -> String {
    let mut out = String::new();
    for edge in entailments {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            clean(&edge.premise),
            clean(&edge.rule_id),
            clean(&edge.conclusion),
            edge.page,
            clean(&edge.interval),
            clean(&edge.witness)
        ));
    }
    out
}

fn closure_tsv(closure: &ClosureReport) -> String {
    let mut out = format!(
        "counts\t{}\t{}\t{}\t{}\t{}\t{}\n",
        closure.direct,
        closure.derived,
        closure.covered,
        closure.top,
        closure.reduction,
        closure.redundant
    );
    for pair in &closure.pairs {
        out.push_str(&format!("pair\t{}\n", clean(pair)));
    }
    for pair in &closure.redundant_pairs {
        out.push_str(&format!("redundant\t{}\n", clean(pair)));
    }
    out
}

fn weed_tsv(weed: &[WeedFinding]) -> String {
    let mut out = String::new();
    for finding in weed {
        let (left_page, left_quote) = citation(&finding.left);
        let (right_page, right_quote) = citation(&finding.right);
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            clean(&finding.kind),
            finding
                .page
                .map(|page| page.to_string())
                .unwrap_or_default(),
            clean(&finding.detail),
            left_page,
            clean(&left_quote),
            right_page,
            clean(&right_quote)
        ));
    }
    out
}

fn citation(citation: &Option<Citation>) -> (String, String) {
    match citation {
        Some(citation) => (citation.page.to_string(), citation.quote.clone()),
        None => (String::new(), String::new()),
    }
}

fn parse_entailments(input: &str) -> Option<Vec<Entailment>> {
    let mut out = Vec::new();
    for line in input.lines().filter(|line| !line.is_empty()) {
        let cells: Vec<&str> = line.split('\t').collect();
        if cells.len() != 6 {
            return None;
        }
        out.push(Entailment {
            premise: cells[0].to_string(),
            rule_id: cells[1].to_string(),
            conclusion: cells[2].to_string(),
            page: cells[3].parse().ok()?,
            interval: cells[4].to_string(),
            witness: cells[5].to_string(),
        });
    }
    Some(out)
}

fn parse_closure(input: &str) -> Option<ClosureReport> {
    let mut closure = ClosureReport {
        direct: 0,
        derived: 0,
        covered: 0,
        top: 0,
        pairs: Vec::new(),
        reduction: 0,
        redundant: 0,
        redundant_pairs: Vec::new(),
        properties: Vec::new(),
        property_derived: 0,
        aliases: Vec::new(),
        refused_aliases: Vec::new(),
    };
    let mut counts = false;
    for line in input.lines().filter(|line| !line.is_empty()) {
        let cells: Vec<&str> = line.split('\t').collect();
        match cells.as_slice() {
            [
                "counts",
                direct,
                derived,
                covered,
                top,
                reduction,
                redundant,
            ] => {
                closure.direct = direct.parse().ok()?;
                closure.derived = derived.parse().ok()?;
                closure.covered = covered.parse().ok()?;
                closure.top = top.parse().ok()?;
                closure.reduction = reduction.parse().ok()?;
                closure.redundant = redundant.parse().ok()?;
                counts = true;
            }
            ["pair", pair] => closure.pairs.push((*pair).to_string()),
            ["redundant", pair] => closure.redundant_pairs.push((*pair).to_string()),
            _ => return None,
        }
    }
    counts.then_some(closure)
}

fn parse_weed(input: &str) -> Option<Vec<WeedFinding>> {
    let mut out = Vec::new();
    for line in input.lines().filter(|line| !line.is_empty()) {
        let cells: Vec<&str> = line.split('\t').collect();
        if cells.len() != 7 {
            return None;
        }
        let page = if cells[1].is_empty() {
            None
        } else {
            Some(cells[1].parse().ok()?)
        };
        let left = citation_from(cells[3], cells[4])?;
        let right = citation_from(cells[5], cells[6])?;
        out.push(WeedFinding {
            kind: cells[0].to_string(),
            page,
            detail: cells[2].to_string(),
            left,
            right,
        });
    }
    Some(out)
}

fn citation_from(page: &str, quote: &str) -> Option<Option<Citation>> {
    if page.is_empty() && quote.is_empty() {
        return Some(None);
    }
    if page.is_empty() || quote.is_empty() {
        return None;
    }
    Some(Some(Citation {
        page: page.parse().ok()?,
        quote: quote.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> DerivedKnowledge {
        DerivedKnowledge {
            entailments: vec![Entailment {
                premise: "c1".to_string(),
                rule_id: "definitional-chain".to_string(),
                conclusion: "c2".to_string(),
                page: 3,
                interval: "p3-p4".to_string(),
                witness: "a -> b -> c".to_string(),
            }],
            closure: ClosureReport {
                direct: 1,
                derived: 1,
                covered: 2,
                top: 1,
                pairs: vec!["a -> c via b".to_string()],
                reduction: 1,
                redundant: 0,
                redundant_pairs: Vec::new(),
                properties: Vec::new(),
                property_derived: 0,
                aliases: Vec::new(),
                refused_aliases: Vec::new(),
            },
            weed: vec![WeedFinding {
                kind: "contradiction".to_string(),
                page: Some(2),
                detail: "p2 `open` vs p3 `closed`".to_string(),
                left: Some(Citation {
                    page: 2,
                    quote: "The door is open.".to_string(),
                }),
                right: Some(Citation {
                    page: 3,
                    quote: "The door is not open.".to_string(),
                }),
            }],
        }
    }

    fn key() -> KnowledgeKey {
        KnowledgeKey::new(1, 2, 3, 27)
    }

    #[test]
    fn the_sidecar_round_trips_and_reuses_the_derived_body() {
        let dir = std::env::temp_dir().join(format!("rheo-knowledge-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = key().path(&dir);
        save(&path, &key(), &fixture()).expect("save");
        let Loaded::Hit(loaded) = load(&path, &key()) else {
            panic!("a saved sidecar is a hit");
        };
        assert_eq!(loaded, fixture());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_tampered_body_is_a_refusal_not_a_rebuild() {
        let dir = std::env::temp_dir().join(format!("rheo-knowledge-t-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = key().path(&dir);
        save(&path, &key(), &fixture()).expect("save");
        fs::write(
            path.join("weed.tsv"),
            "contradiction\t2\tforged\t2\tx\t3\ty\n",
        )
        .expect("tamper");
        assert!(matches!(load(&path, &key()), Loaded::Invalid(_)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_changed_component_is_a_different_key() {
        let base = key();
        assert_ne!(base.dir_name(), KnowledgeKey::new(9, 2, 3, 27).dir_name());
        assert_ne!(base.dir_name(), KnowledgeKey::new(1, 9, 3, 27).dir_name());
        assert_ne!(base.dir_name(), KnowledgeKey::new(1, 2, 9, 27).dir_name());
        assert_ne!(base.dir_name(), KnowledgeKey::new(1, 2, 3, 28).dir_name());
        let mut other = base;
        other.envelope += 1;
        assert_ne!(base.dir_name(), other.dir_name());
        other = base;
        other.knowledge += 1;
        assert_ne!(base.dir_name(), other.dir_name());
    }

    #[test]
    fn an_absent_sidecar_is_a_miss() {
        let dir = std::env::temp_dir().join(format!("rheo-knowledge-m-{}", std::process::id()));
        assert!(matches!(load(&dir, &key()), Loaded::Missing));
    }
}
