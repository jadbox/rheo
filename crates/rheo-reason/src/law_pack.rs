//! A law pack: the engine's symbolic embedding.
//!
//! An LLM quantises common patterns into continuous weights and answers by
//! similarity. Rheo quantises reason, logic, and laws into an inspectable
//! symbolic form and answers by proof. The pack is that form: a deterministic,
//! digest-pinned list of `(law, obligations, evidence, measured reach)`.
//!
//! The pack carries *form*, never content — no sentences, no identifiers, no
//! user data. It is built offline from named corpora and loaded read-only; a
//! tampered pack refuses by digest. There is no runtime store, no session, no
//! tenant, and no promotion daemon (decision 0205).

use crate::license::CutLaw;

/// One law in the pack: what it removes or proves, what it requires, the
/// measurement that admits it, and how far it reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LawEntry {
    pub name: String,
    pub obligations: Vec<String>,
    /// The measurement that admits the law, in words with its denominator.
    pub evidence: String,
    /// Bodies or contracts the law applied to on the pinned corpus.
    pub reach: usize,
    /// What `reach` counts: `proofs`, `sentences`, or `bodies`. Two laws with
    /// different units are not comparable, so the pairing/merge test refuses a
    /// unit mismatch rather than comparing unlike numbers.
    pub unit: &'static str,
    /// `cut` (a law with corpus sites, whose reach counts them), `gate` (a
    /// pass/fail property with no corpus reach: a tampered proof refuses, a
    /// generated file is not edited), or `retired` (a cut law whose zero reach
    /// on every packed corpus retired it as a cause). Neither a gate nor a
    /// retired law is an unmeasured cut: a zero is their nature or their verdict,
    /// not a missing corpus.
    pub kind: &'static str,
}

/// A set of laws, digest-pinned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LawPack {
    pub laws: Vec<LawEntry>,
    /// Offline losers: a site-body digest, the law that was refused or
    /// reverted there, and the measured cause. A loser is never re-proposed;
    /// a changed body has a different digest, so the record expires itself.
    pub losers: Vec<Loser>,
}

/// A recorded failure, keyed by the body it was tried on.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Loser {
    pub site: String,
    pub law: String,
    pub cause: String,
}

/// The site digest of a proposed rewrite's body: whitespace collapsed so a
/// reflow is the same site, then FNV-1a 64. A pack keys a loser by it.
pub fn site_digest(body: &str) -> String {
    let canonical: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut hash = 1469598103934665603u64;
    for byte in canonical.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    format!("body:{hash:016x}")
}

/// The pack in the working directory (`law-pack.txt`), if one is present. A
/// missing or tampered pack is no pack, never a silent empty one.
pub fn local() -> Option<LawPack> {
    let text = std::fs::read_to_string("law-pack.txt").ok()?;
    LawPack::parse(&text).ok()
}

impl LawPack {
    /// The laws the engine ships, with the measurements that admit them.
    pub fn builtin() -> Self {
        let mut laws: Vec<LawEntry> = CutLaw::ALL
            .iter()
            .map(|law| LawEntry {
                name: law.name().to_string(),
                obligations: law
                    .obligations()
                    .iter()
                    .map(|name| name.to_string())
                    .collect(),
                evidence: "prose corpus: 40-doc span cut sound, 474 dropped".to_string(),
                reach: 0,
                unit: "sentences",
                kind: "cut",
            })
            .collect();
        laws.push(LawEntry {
            name: "condition-organ".to_string(),
            obligations: Vec::new(),
            evidence: "rustdoc 4/22, code-shaped 4/18, blind 0/14; precision 1.00, zero survivors"
                .to_string(),
            reach: 0,
            unit: "proofs",
            kind: "cut",
        });
        laws.push(LawEntry {
            name: "callee-unfolding".to_string(),
            obligations: Vec::new(),
            evidence: "glam 19 findings -> 0; 2 unfolded proofs on blind crates".to_string(),
            reach: 0,
            unit: "proofs",
            kind: "cut",
        });
        laws.push(LawEntry {
            name: "certificate-replay".to_string(),
            obligations: Vec::new(),
            evidence: "gate: a tampered .rheom step or pack body refuses (engine tests)"
                .to_string(),
            reach: 0,
            unit: "proofs",
            kind: "gate",
        });
        laws.push(LawEntry {
            name: "duplicate-body".to_string(),
            obligations: Vec::new(),
            evidence: "census: 0 internal duplicate bodies; folds net -16 and -10; the body \
                       projection of the `duplicate` law"
                .to_string(),
            reach: 0,
            unit: "bodies",
            kind: "cut",
        });
        laws.push(LawEntry {
            name: "generator".to_string(),
            obligations: Vec::new(),
            evidence: "gate: a generated projection is edited only in its generator".to_string(),
            reach: 0,
            unit: "bodies",
            kind: "gate",
        });
        laws.push(LawEntry {
            name: "boundary".to_string(),
            obligations: Vec::new(),
            evidence:
                "gate: layout-code and layout-furniture retired at 0; a fence/table is a boundary"
                    .to_string(),
            reach: 0,
            unit: "sentences",
            kind: "gate",
        });
        laws.push(LawEntry {
            name: "panic-fragment".to_string(),
            obligations: Vec::new(),
            evidence: "eight pinned crates: 1,331 proofs, 10 findings, 382 refusals".to_string(),
            reach: 0,
            unit: "proofs",
            kind: "cut",
        });
        // Two layout causes were retired by their own zero reach: a fenced block
        // is a boundary (rule 270), and a page marker/number is a page boundary
        // (a 60-page OCR slice with 183 standalone numbers produced no cause).
        for law in &mut laws {
            if matches!(law.name.as_str(), "layout-code" | "layout-furniture") {
                law.kind = "retired";
                law.evidence = format!(
                    "retired: zero reach on 12 corpora (incl. a 60-page OCR slice); {}",
                    law.evidence
                );
            }
        }
        laws.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            laws,
            losers: Vec::new(),
        }
    }

    /// The shipped laws with every reach zero: the base for an offline build.
    /// A law the corpus does not measure must be `0` and counted, never a
    /// builtin default inherited from another corpus.
    pub fn blank() -> Self {
        let mut pack = Self::builtin();
        for law in &mut pack.laws {
            law.reach = 0;
        }
        pack
    }

    /// Record a loser: a law refused or reverted at a site. Idempotent; the
    /// digest covers it, so a tampered record refuses like any other row.
    pub fn record_loser(&mut self, site: &str, law: &str, cause: &str) {
        let entry = Loser {
            site: site.to_string(),
            law: law.to_string(),
            cause: cause.to_string(),
        };
        if !self.losers.contains(&entry) {
            self.losers.push(entry);
            self.losers.sort();
        }
    }

    /// Would this proposal be re-proposed? A recorded (site, law) loser is
    /// skipped; an unrecorded site or law is not.
    pub fn is_loser(&self, site: &str, law: &str) -> bool {
        self.losers
            .iter()
            .any(|loser| loser.site == site && loser.law == law)
    }

    /// Would this pack suppress a proposal whose body is `body`? A site
    /// digest the pack records is a measured loser, so the change is not
    /// re-proposed; a changed body digests differently and expires itself.
    /// This is the one predicate both the preview and the write consult.
    pub fn skips_body(&self, body: &str) -> bool {
        let site = site_digest(body);
        self.losers.iter().any(|loser| loser.site == site)
    }

    /// Cut laws the corpus never exercised. A gate is not unmeasured: its zero
    /// reach is its nature (a pass/fail property has no sites).
    pub fn unmeasured(&self) -> usize {
        self.laws
            .iter()
            .filter(|law| law.kind == "cut" && law.reach == 0)
            .count()
    }

    /// The gates in this pack, with the evidence that checks them.
    pub fn gates(&self) -> impl Iterator<Item = &LawEntry> {
        self.laws.iter().filter(|law| law.kind == "gate")
    }

    /// The offline build: the shipped laws with their reach set from a
    /// measurement of a named corpus. An unknown law name refuses.
    pub fn with_reach(reach: &[(&str, usize)]) -> Result<Self, String> {
        let mut pack = Self::blank();
        for (name, value) in reach {
            let Some(law) = pack.laws.iter_mut().find(|law| law.name == *name) else {
                return Err(format!("{name} is not a shipped law"));
            };
            law.reach = *value;
        }
        Ok(pack)
    }

    /// The global pack: one law set whose reach is the sum of what each
    /// per-corpus pack measured. A law absent from a pack keeps the reach it
    /// has; a law present in both keeps the first evidence (the law is one, the
    /// corpus differs). The result is the offline global law model.
    pub fn merge(packs: &[LawPack]) -> Result<Self, String> {
        let Some(first) = packs.first() else {
            return Err("no packs to merge".to_string());
        };
        let mut merged = first.clone();
        for pack in &packs[1..] {
            if pack.laws.len() != merged.laws.len() {
                return Err("the packs do not share one law set".to_string());
            }
            for law in &pack.laws {
                let Some(target) = merged.laws.iter_mut().find(|entry| entry.name == law.name)
                else {
                    return Err(format!("{} is not in the first pack", law.name));
                };
                if target.unit != law.unit {
                    return Err(format!(
                        "{} counts {:?} in one pack and {:?} in another",
                        law.name, target.unit, law.unit
                    ));
                }
                target.reach += law.reach;
            }
        }
        Ok(merged)
    }

    /// FNV-1a 64 over the rendered body: the digest a caller pins.
    pub fn digest(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in self.body().bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }

    fn body(&self) -> String {
        let mut out = self
            .laws
            .iter()
            .map(|law| {
                format!(
                    "{}\t{}\t{}\t{}\t{}\t{}",
                    law.name,
                    law.obligations.join(","),
                    law.evidence,
                    law.reach,
                    law.unit,
                    law.kind
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        for loser in &self.losers {
            out.push_str(&format!(
                "\nLOSE\t{}\t{}\t{}",
                loser.site, loser.law, loser.cause
            ));
        }
        out
    }

    /// The deterministic text: a digest header and one row per law.
    pub fn render(&self) -> String {
        format!("LAWPACK 4 {:016x}\n{}", self.digest(), self.body())
    }

    /// Parse and verify a pack. A body that does not match its digest refuses.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let header = lines.next().ok_or("empty pack")?;
        let mut parts = header.split_whitespace();
        if parts.next() != Some("LAWPACK") {
            return Err("not a law pack".to_string());
        }
        if parts.next() != Some("4") {
            return Err("unsupported law-pack version".to_string());
        }
        let digest = parts
            .next()
            .and_then(|hex| u64::from_str_radix(hex, 16).ok())
            .ok_or("the header has no digest")?;
        let mut laws = Vec::new();
        let mut losers = Vec::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields[0] == "LOSE" {
                if fields.len() != 4 {
                    return Err(format!("malformed loser row: {line}"));
                }
                losers.push(Loser {
                    site: fields[1].to_string(),
                    law: fields[2].to_string(),
                    cause: fields[3].to_string(),
                });
                continue;
            }
            if fields.len() != 6 {
                return Err(format!("malformed law row: {line}"));
            }
            let reach = fields[3]
                .parse::<usize>()
                .map_err(|_| format!("bad reach: {}", fields[3]))?;
            laws.push(LawEntry {
                name: fields[0].to_string(),
                obligations: fields[1]
                    .split(',')
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .collect(),
                evidence: fields[2].to_string(),
                reach,
                unit: match fields[4] {
                    "proofs" => "proofs",
                    "sentences" => "sentences",
                    "bodies" => "bodies",
                    other => return Err(format!("unknown unit: {other}")),
                },
                kind: match fields[5] {
                    "cut" => "cut",
                    "gate" => "gate",
                    "retired" => "retired",
                    other => return Err(format!("unknown law kind: {other}")),
                },
            });
        }
        let mut pack = Self { laws, losers };
        pack.losers.sort();
        if pack.digest() != digest {
            return Err(format!(
                "the pack body does not match its digest: {} != {digest:016x}",
                pack.digest()
            ));
        }
        Ok(pack)
    }
}

/// Whether a law name is declared in the one obligation vocabulary.
pub fn names_are_declared(pack: &LawPack) -> Option<String> {
    for law in &pack.laws {
        for obligation in &law.obligations {
            if !crate::license::is_declared(obligation) {
                return Some(format!("{} cites undeclared {obligation}", law.name));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_pack_round_trips_and_names_are_declared() {
        let pack = LawPack::builtin();
        assert!(pack.laws.len() >= 8, "{}", pack.laws.len());
        assert_eq!(names_are_declared(&pack), None);
        let text = pack.render();
        let parsed = LawPack::parse(&text).expect("round trip");
        assert_eq!(parsed, pack);
    }

    #[test]
    fn a_tampered_pack_refuses_by_digest() {
        let pack = LawPack::builtin();
        let text = pack.render();
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        // Change a reach value without touching the header.
        let last = lines.len() - 1;
        let fields: Vec<&str> = lines[last].split('\t').collect();
        assert_eq!(fields.len(), 6);
        lines[last] = format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            fields[0], fields[1], fields[2], 99999, fields[4], fields[5]
        );
        let tampered = lines.join("\n");
        let error = LawPack::parse(&tampered).expect_err("tamper refuses");
        assert!(error.contains("digest"), "{error}");
    }

    #[test]
    fn the_offline_build_sets_reach_and_changes_the_digest() {
        let base = LawPack::builtin();
        let built = LawPack::with_reach(&[("condition-organ", 65), ("panic-fragment", 999)])
            .expect("a shipped law");
        let organ = built
            .laws
            .iter()
            .find(|law| law.name == "condition-organ")
            .unwrap();
        assert_eq!(organ.reach, 65);
        assert_ne!(built.digest(), base.digest(), "reach is part of the digest");
        assert_eq!(LawPack::parse(&built.render()).expect("round trip"), built);
        assert!(LawPack::with_reach(&[("no-such-law", 1)]).is_err());
    }

    #[test]
    fn the_global_pack_sums_each_corpus_reach() {
        let a = LawPack::with_reach(&[("panic-fragment", 4), ("callee-unfolding", 2)]).unwrap();
        let b = LawPack::with_reach(&[("panic-fragment", 11)]).unwrap();
        let merged = LawPack::merge(&[a.clone(), b.clone()]).expect("one law set");
        let reach = |pack: &LawPack, name: &str| {
            pack.laws
                .iter()
                .find(|law| law.name == name)
                .map(|law| law.reach)
                .unwrap()
        };
        assert_eq!(
            reach(&merged, "panic-fragment"),
            reach(&a, "panic-fragment") + reach(&b, "panic-fragment")
        );
        assert_eq!(
            reach(&merged, "callee-unfolding"),
            reach(&a, "callee-unfolding") + reach(&b, "callee-unfolding")
        );
        assert_eq!(
            LawPack::parse(&merged.render()).expect("round trip"),
            merged
        );
        assert!(LawPack::merge(&[]).is_err());
    }

    #[test]
    fn a_unit_mismatch_refuses_to_merge() {
        let a = LawPack::with_reach(&[("panic-fragment", 1)]).unwrap();
        let mut b = LawPack::with_reach(&[("panic-fragment", 2)]).unwrap();
        if let Some(law) = b.laws.iter_mut().find(|law| law.name == "panic-fragment") {
            law.unit = "bodies";
        }
        let error = LawPack::merge(&[a, b]).expect_err("units differ");
        assert!(error.contains("counts"), "{error}");
    }

    #[test]
    fn every_law_declares_its_unit() {
        for law in LawPack::builtin().laws {
            assert!(
                matches!(law.unit, "proofs" | "sentences" | "bodies"),
                "{} has unit {}",
                law.name,
                law.unit
            );
            assert!(
                matches!(law.kind, "cut" | "gate" | "retired"),
                "{} has kind {}",
                law.name,
                law.kind
            );
        }
    }

    #[test]
    fn the_four_added_laws_are_in_the_pack() {
        let pack = LawPack::builtin();
        // Three are gates (a tamper, a generator, a boundary); one is the body
        // projection of the duplicate law and is a cut with a census reach.
        for name in ["certificate-replay", "generator", "boundary"] {
            let law = pack
                .laws
                .iter()
                .find(|law| law.name == name)
                .unwrap_or_else(|| panic!("{name} missing"));
            assert_eq!(law.kind, "gate", "{name} is a gate");
            assert!(law.evidence.contains("gate:"), "{name} has no gate");
        }
        let body = pack
            .laws
            .iter()
            .find(|law| law.name == "duplicate-body")
            .expect("duplicate-body missing");
        assert_eq!(body.kind, "cut");
        assert_eq!(body.unit, "bodies");
    }

    #[test]
    fn a_recorded_loser_is_skipped_and_an_unrecorded_one_is_not() {
        let mut pack = LawPack::builtin();
        assert!(!pack.is_loser("body:abc", "two_pass_counts"));
        pack.record_loser("body:abc", "two_pass_counts", "no covering test");
        assert!(pack.is_loser("body:abc", "two_pass_counts"));
        // A different site or a different law is a different proposal.
        assert!(!pack.is_loser("body:def", "two_pass_counts"));
        assert!(!pack.is_loser("body:abc", "rescan_to_histogram"));
        // The record is part of the digest and round-trips.
        let text = pack.render();
        let parsed = LawPack::parse(&text).expect("round trip");
        assert_eq!(parsed, pack);
        assert!(parsed.is_loser("body:abc", "two_pass_counts"));
        let mut tampered = text.replace("no covering test", "fine");
        tampered = tampered.replacen(
            &format!("{:016x}", pack.digest()),
            &format!("{:016x}", pack.digest().wrapping_add(1)),
            1,
        );
        assert!(
            LawPack::parse(&tampered).is_err(),
            "a tampered loser refuses"
        );
    }

    #[test]
    fn a_gate_is_not_counted_as_unmeasured() {
        let pack = LawPack::builtin();
        let gates = pack.gates().count();
        assert_eq!(
            gates, 3,
            "the three gates are certificate, generator, boundary"
        );
        // Every gate has zero reach; none of them is an unmeasured cut.
        assert!(pack.gates().all(|law| law.reach == 0));
        // The two retired layout causes are not unmeasured either.
        let retired = pack.laws.iter().filter(|law| law.kind == "retired").count();
        assert_eq!(retired, 2, "layout-code and layout-furniture retire");
        assert_eq!(
            pack.unmeasured(),
            pack.laws.len() - gates - retired,
            "gates and retired laws are not unmeasured cuts"
        );
        let measured = LawPack::with_reach(&[
            ("panic-fragment", 1),
            ("callee-unfolding", 1),
            ("condition-organ", 1),
            ("duplicate-body", 1),
            ("entailed", 1),
            ("scaffolding", 1),
            ("layout-nonclaim", 1),
            ("layout-other", 1),
            ("duplicate", 1),
            ("layout-code", 1),
            ("layout-furniture", 1),
        ])
        .unwrap();
        assert_eq!(measured.unmeasured(), 0, "every cut law is measured");
    }

    #[test]
    fn every_cut_law_is_in_the_pack() {
        let pack = LawPack::builtin();
        for law in CutLaw::ALL {
            assert!(
                pack.laws.iter().any(|entry| entry.name == law.name()),
                "{} missing",
                law.name()
            );
        }
    }
}
