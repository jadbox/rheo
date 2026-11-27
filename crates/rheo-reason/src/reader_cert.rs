//! A source-attested certificate for the reader ledger.
//!
//! The `.rheom` certificate (`0006`) is for a logical closure: rules, proof
//! steps, roots. The reader is a different animal. Its facts are **observed**
//! events, not derived atoms. The proof of an observed event is its source:
//! the page, the quote, and the gate that admitted it.
//!
//! This format is deliberately small and line-oriented:
//!
//! ```text
//! reader 1
//! text <fnv1a64 of the extracted text>
//! entity <id> <display>
//! fact <id> <kind> <page> observed <role=id,...> <quote>
//! hash <fnv1a64 of every line above>
//! ```
//!
//! `verify` checks the text hash, every quote against its page, every role
//! against the entity list, the id uniqueness, and the certificate hash. It
//! does not upgrade an observed fact; a derived fact belongs in `.rheom`.

use crate::canonical::fnv1a64;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// The reader certificate format marker.
pub const FORMAT: &str = "reader 1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub id: String,
    pub kind: String,
    pub page: usize,
    pub roles: BTreeMap<String, String>,
    pub quote: String,
}

#[derive(Debug, Clone)]
pub struct Certificate {
    /// `discovery` or `profile`: which extractor produced the facts.
    pub kind: String,
    pub text_hash: u64,
    pub entities: BTreeMap<String, String>,
    pub facts: Vec<Fact>,
    pub hash: u64,
}

impl Certificate {
    /// Build and hash a certificate. Facts are sorted by id.
    pub fn new(
        text: &str,
        kind: &str,
        entities: impl IntoIterator<Item = (String, String)>,
        facts: impl IntoIterator<Item = Fact>,
    ) -> Self {
        let mut facts: Vec<Fact> = facts.into_iter().collect();
        facts.sort_by(|left, right| left.id.cmp(&right.id));
        let mut certificate = Self {
            kind: kind.to_string(),
            text_hash: fnv1a64(text.as_bytes()),
            entities: entities.into_iter().collect(),
            facts,
            hash: 0,
        };
        certificate.hash = fnv1a64(certificate.body().as_bytes());
        certificate
    }

    /// Every line before the hash line, each newline-terminated.
    pub fn body(&self) -> String {
        let mut out = String::new();
        out.push_str(FORMAT);
        out.push('\n');
        out.push_str(&format!("config\t{}\n", escape(&self.kind)));
        out.push_str(&format!("text\t{:016x}\n", self.text_hash));
        for (id, display) in &self.entities {
            out.push_str(&format!("entity\t{}\t{}\n", escape(id), escape(display)));
        }
        for fact in &self.facts {
            let roles = fact
                .roles
                .iter()
                .map(|(role, entity)| format!("{role}={entity}"))
                .collect::<Vec<_>>()
                .join(",");
            out.push_str(&format!(
                "fact\t{}\t{}\t{}\tobserved\t{}\t{}\n",
                escape(&fact.id),
                escape(&fact.kind),
                fact.page,
                escape(&roles),
                escape(&fact.quote)
            ));
        }
        out
    }

    pub fn render(&self) -> String {
        format!("{}hash\t{:016x}\n", self.body(), self.hash)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        fs::write(path, self.render()).map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn parse(input: &str) -> Result<Self, String> {
        let mut lines = input.lines();
        let Some(first) = lines.next() else {
            return Err("empty certificate".to_string());
        };
        if first != FORMAT {
            return Err(format!("expected `{FORMAT}`, got `{first}`"));
        }
        let mut kind = None;
        let mut text_hash = None;
        let mut entities = BTreeMap::new();
        let mut facts = Vec::new();
        let mut hash = None;
        for (index, line) in lines.enumerate() {
            let line_no = index + 2;
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.first().copied() {
                Some("config") if fields.len() == 2 => {
                    kind = Some(unescape(fields[1]));
                }
                Some("text") if fields.len() == 2 => {
                    text_hash = Some(parse_hex(fields[1], line_no)?);
                }
                Some("entity") if fields.len() == 3 => {
                    entities.insert(unescape(fields[1]), unescape(fields[2]));
                }
                Some("fact") if fields.len() == 7 => {
                    if fields[4] != "observed" {
                        return Err(format!(
                            "line {line_no}: reader facts are observed, not `{}`",
                            fields[4]
                        ));
                    }
                    let page: usize = fields[3]
                        .parse()
                        .map_err(|_| format!("line {line_no}: page"))?;
                    let roles = parse_roles(fields[5], line_no)?;
                    facts.push(Fact {
                        id: unescape(fields[1]),
                        kind: unescape(fields[2]),
                        page,
                        roles,
                        quote: unescape(fields[6]),
                    });
                }
                Some("hash") if fields.len() == 2 => {
                    hash = Some(parse_hex(fields[1], line_no)?);
                }
                _ => return Err(format!("line {line_no}: malformed `{line}`")),
            }
        }
        Ok(Self {
            kind: kind.ok_or_else(|| "missing config kind".to_string())?,
            text_hash: text_hash.ok_or_else(|| "missing text hash".to_string())?,
            entities,
            facts,
            hash: hash.ok_or_else(|| "missing certificate hash".to_string())?,
        })
    }

    /// Check the certificate against the exact text and its pages.
    pub fn verify(&self, text: &str, pages: &[(usize, String)]) -> Result<(), String> {
        let actual = fnv1a64(text.as_bytes());
        if actual != self.text_hash {
            return Err(format!(
                "text hash mismatch: declared {:016x}, computed {actual:016x}",
                self.text_hash
            ));
        }
        let body_hash = fnv1a64(self.body().as_bytes());
        if body_hash != self.hash {
            return Err(format!(
                "certificate hash mismatch: declared {:016x}, computed {body_hash:016x}",
                self.hash
            ));
        }
        let mut seen = BTreeSet::new();
        for fact in &self.facts {
            if !seen.insert(fact.id.clone()) {
                return Err(format!("duplicate fact id `{}`", fact.id));
            }
            if fact.page == 0 || fact.quote.trim().is_empty() || fact.kind.is_empty() {
                return Err(format!("incomplete fact `{}`", fact.id));
            }
            let Some((_, page)) = pages.iter().find(|(number, _)| *number == fact.page) else {
                return Err(format!("fact `{}`: no page {}", fact.id, fact.page));
            };
            let quote = normalize(&fact.quote);
            if !normalize(page).contains(&quote) {
                return Err(format!(
                    "fact `{}`: quote not on page {}: {}",
                    fact.id, fact.page, fact.quote
                ));
            }
            for (role, entity) in &fact.roles {
                if !self.entities.contains_key(entity) {
                    return Err(format!(
                        "fact `{}`: role `{role}` names unknown entity `{entity}`",
                        fact.id
                    ));
                }
            }
        }
        Ok(())
    }
}

/// A pointer from an answer row to a source occurrence: page and quote hash.
/// The row carries the quote; the certificate is not a source dump.
pub fn source_proof(page: usize, quote: &str) -> String {
    format!("src:p{page}:{:016x}", fnv1a64(quote.as_bytes()))
}

fn parse_roles(text: &str, line: usize) -> Result<BTreeMap<String, String>, String> {
    let mut roles = BTreeMap::new();
    if text.trim().is_empty() {
        return Ok(roles);
    }
    for pair in text.split(',') {
        let Some((role, entity)) = pair.split_once('=') else {
            return Err(format!("line {line}: malformed role `{pair}`"));
        };
        roles.insert(role.to_string(), entity.to_string());
    }
    Ok(roles)
}

fn parse_hex(text: &str, line: usize) -> Result<u64, String> {
    u64::from_str_radix(text.trim(), 16).map_err(|_| format!("line {line}: bad hash `{text}`"))
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (String, Vec<(usize, String)>, Certificate) {
        let text = "=== page 1 ===\nStilgar killed Agarves.\n";
        let pages = vec![(1, "Stilgar killed Agarves.".to_string())];
        let cert = Certificate::new(
            text,
            "discovery",
            [
                ("stilgar".to_string(), "Stilgar".to_string()),
                ("agarves".to_string(), "Agarves".to_string()),
            ],
            [Fact {
                id: "e_kill_1".to_string(),
                kind: "kill".to_string(),
                page: 1,
                roles: BTreeMap::from([
                    ("agent".to_string(), "stilgar".to_string()),
                    ("patient".to_string(), "agarves".to_string()),
                ]),
                quote: "Stilgar killed Agarves.".to_string(),
            }],
        );
        (text.to_string(), pages, cert)
    }

    #[test]
    fn a_certificate_round_trips_and_verifies() {
        let (text, pages, cert) = sample();
        let parsed = Certificate::parse(&cert.render()).expect("parse");
        parsed.verify(&text, &pages).expect("verify");
    }

    #[test]
    fn tampering_is_refused() {
        let (text, pages, cert) = sample();
        let mut wrong_quote = cert.clone();
        wrong_quote.facts[0].quote = "Stilgar killed Paul.".to_string();
        assert!(wrong_quote.verify(&text, &pages).is_err());

        let mut wrong_page = cert.clone();
        wrong_page.facts[0].page = 2;
        assert!(wrong_page.verify(&text, &pages).is_err());

        let mut wrong_role = cert.clone();
        wrong_role.facts[0]
            .roles
            .insert("agent".to_string(), "paul".to_string());
        assert!(wrong_role.verify(&text, &pages).is_err());

        let mut wrong_hash = cert.clone();
        wrong_hash.hash ^= 1;
        assert!(wrong_hash.verify(&text, &pages).is_err());

        let mut wrong_text = text.clone();
        wrong_text.push('!');
        assert!(cert.verify(&wrong_text, &pages).is_err());
    }

    #[test]
    fn source_proof_is_stable() {
        assert_ne!(source_proof(1, "a b"), source_proof(1, "a   b"));
        assert_ne!(source_proof(1, "a b"), source_proof(2, "a b"));
    }

    #[test]
    fn a_certificate_writes_and_reads_back() {
        let (_, _, cert) = sample();
        let dir = std::env::temp_dir().join(format!("rheo-cert-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cert.rheom");
        cert.write(&path).expect("write");
        let loaded = Certificate::parse(&fs::read_to_string(&path).expect("read")).expect("parse");
        assert_eq!(loaded.render(), cert.render());
        assert!(cert.write(&dir.join("missing/cert.rheom")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
