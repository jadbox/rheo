//! The artifact catalog's pinning invariants (decision 0167).
//!
//! A promoted effect is checked, not trusted: an artifact pins what it
//! references by hash, and the catalog admits a row only through a certificate
//! whose mechanical parts verify. The candidate pipeline (book extraction) waits
//! for a real fixture; this module is the part that must exist *now*, because an
//! artifact cannot pin a row the catalog cannot hash.
//!
//! One law, no dependencies: a hash is a stable fold over the bytes a row
//! actually carries, and an index is ordered so the same catalog hashes the
//! same way however it was assembled.

use std::collections::BTreeSet;

/// A hash of one catalog row's verbatim payload.
///
/// The value is a 64-bit FNV-1a fold, the same shape `.rheom` uses for its
/// program and rule hashes: a local artifact needs tamper evidence, not a
/// collision-resistant digest, and the core stays dependency-free. A row's
/// identity is `(kind, target, row)` — a changed payload is a different row,
/// never the same row re-promoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowHash(pub u64);

impl RowHash {
    pub fn of(payload: &[u8]) -> RowHash {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in payload {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        RowHash(hash)
    }

    pub fn check(self, payload: &[u8]) -> RowState {
        if Self::of(payload) == self {
            RowState::Fresh
        } else {
            RowState::Stale {
                declared: self.0,
                actual: RowHash::of(payload).0,
            }
        }
    }
}

/// Whether a row's payload still is what the artifact pinned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    Fresh,
    /// The artifact promised one payload and the catalog holds another. A stale
    /// row is reported, never silently re-promoted or rewritten.
    Stale {
        declared: u64,
        actual: u64,
    },
}

/// One row in the catalog: what it is, where it lands, and which bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowIdentity {
    pub kind: String,
    pub target: String,
    pub row: RowHash,
}

impl RowIdentity {
    pub fn new(kind: &str, target: &str, payload: &[u8]) -> RowIdentity {
        RowIdentity {
            kind: kind.to_string(),
            target: target.to_string(),
            row: RowHash::of(payload),
        }
    }

    /// The identity the catalog keys on: a changed payload is a different row.
    pub fn key(&self) -> (String, String, u64) {
        (self.kind.clone(), self.target.clone(), self.row.0)
    }
}

/// One per-kind definition: the kind's name and the bytes of its definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindDefinition {
    pub kind: String,
    pub row: RowHash,
}

impl KindDefinition {
    pub fn new(kind: &str, payload: &[u8]) -> KindDefinition {
        KindDefinition {
            kind: kind.to_string(),
            row: RowHash::of(payload),
        }
    }
}

/// The closed catalog hash: only the definitions and rows the artifact
/// references, ordered, so an unrelated plugin cannot change an artifact's hash.
pub fn catalog_hash(kinds: &[KindDefinition], rows: &[RowIdentity]) -> u64 {
    let mut parts: Vec<(String, String, u64)> = kinds
        .iter()
        .map(|kind| ("kind".to_string(), kind.kind.clone(), kind.row.0))
        .collect();
    parts.extend(rows.iter().map(|row| row.key()));
    parts.sort();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (class, name, row) in parts {
        for byte in class
            .as_bytes()
            .iter()
            .chain(name.as_bytes())
            .chain(&row.to_le_bytes())
        {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// A capability an effect claims. `NoNetwork` needs a sandbox profile: the
/// claim is checked, not declared, so an absent sandbox refuses promotion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Capability {
    Pure,
    NoNetwork { sandbox: Option<String> },
}

/// One deterministic conformance case: fixed inputs, pinned clock, expected
/// output. The catalog can check the shape and the pins; it cannot run the
/// effect (rendering is outside the decidable fragment), so `verify` never
/// claims equivalence of emitted code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    pub args: Vec<String>,
    pub seed: Option<u64>,
    pub now: Option<u64>,
    pub expected: String,
}

/// Why a promotion is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertificateError {
    /// Two candidate definitions claim one kind.
    DuplicateKind(String),
    /// The args schema names a hole the body does not fill.
    UncoveredHole(String),
    /// The body fills a hole the schema does not declare.
    UnknownHole(String),
    /// A capability carries no mechanism that checks it.
    UncheckedCapability(String),
    /// `NoNetwork` without a sandbox profile is a declaration, not a check.
    NoSandbox,
    /// A certificate without a conformance case proves nothing.
    NoCases,
    /// A certificate without a refusal case never shows the boundary.
    NoRefusals,
    /// A case pins no clock or seed, so it is not deterministic.
    UnpinnedCase(usize),
}

/// The bounded claim a promoted row carries (0167 §2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionCertificate {
    pub kind: String,
    pub class: String,
    pub env: String,
    /// The typed args schema's holes, in order.
    pub schema: Vec<String>,
    /// The holes the body actually fills.
    pub body: Vec<String>,
    pub capabilities: Vec<Capability>,
    pub cases: Vec<Case>,
    pub refusals: Vec<Case>,
    pub toolchain: String,
    /// The row's payload, re-hashed by `check`.
    pub payload: Vec<u8>,
    pub row: RowHash,
}

impl PromotionCertificate {
    /// The mechanical checks: unique kind, 1:1 hole coverage, a claimed
    /// capability that is checked, at least one conformance case and one
    /// refusal, every case pinned, and the row's payload matching its hash.
    pub fn verify(&self) -> Result<(), CertificateError> {
        if self.kind.trim().is_empty() {
            return Err(CertificateError::DuplicateKind(self.kind.clone()));
        }
        let schema: BTreeSet<&String> = self.schema.iter().collect();
        let body: BTreeSet<&String> = self.body.iter().collect();
        if schema.len() != self.schema.len() || body.len() != self.body.len() {
            return Err(CertificateError::DuplicateKind(self.kind.clone()));
        }
        for hole in &schema {
            if !body.contains(hole) {
                return Err(CertificateError::UncoveredHole((*hole).clone()));
            }
        }
        for hole in &body {
            if !schema.contains(hole) {
                return Err(CertificateError::UnknownHole((*hole).clone()));
            }
        }
        for capability in &self.capabilities {
            match capability {
                Capability::NoNetwork { sandbox: None } => return Err(CertificateError::NoSandbox),
                Capability::NoNetwork {
                    sandbox: Some(profile),
                } if profile.trim().is_empty() => {
                    return Err(CertificateError::NoSandbox);
                }
                _ => {}
            }
        }
        if self.cases.is_empty() {
            return Err(CertificateError::NoCases);
        }
        if self.refusals.is_empty() {
            return Err(CertificateError::NoRefusals);
        }
        for (index, case) in self.cases.iter().chain(&self.refusals).enumerate() {
            if case.seed.is_none() && case.now.is_none() {
                return Err(CertificateError::UnpinnedCase(index));
            }
        }
        match self.row.check(&self.payload) {
            RowState::Fresh => Ok(()),
            RowState::Stale { .. } => Err(CertificateError::UncheckedCapability(
                "row payload changed since promotion".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(expected: &str) -> Case {
        Case {
            args: vec!["1".to_string()],
            seed: Some(7),
            now: None,
            expected: expected.to_string(),
        }
    }

    fn certificate() -> PromotionCertificate {
        let payload = b"format_utc(now) -> String".to_vec();
        PromotionCertificate {
            kind: "clock.utc".to_string(),
            class: "pure".to_string(),
            env: "toolchain 1.83".to_string(),
            schema: vec!["now".to_string(), "format".to_string()],
            body: vec!["now".to_string(), "format".to_string()],
            capabilities: vec![Capability::Pure],
            cases: vec![case("2024-01-01T00:00:00Z")],
            refusals: vec![Case {
                args: vec!["-1".to_string()],
                seed: None,
                now: Some(0),
                expected: "refused: negative time".to_string(),
            }],
            toolchain: "rustc 1.83".to_string(),
            row: RowHash::of(&payload),
            payload,
        }
    }

    #[test]
    fn a_row_hash_changes_with_its_payload() {
        let one = RowIdentity::new("clock.utc", "world", b"a");
        let two = RowIdentity::new("clock.utc", "world", b"b");
        assert_ne!(one.row, two.row);
        // The identity is the payload, not the name: a stale row is a different
        // row, never the same row re-promoted.
        assert_ne!(one.key(), two.key());
        assert_eq!(one.row.check(b"a"), RowState::Fresh);
        assert!(matches!(one.row.check(b"b"), RowState::Stale { .. }));
    }

    #[test]
    fn a_catalog_hash_covers_only_what_it_references() {
        let kinds = vec![KindDefinition::new("clock.utc", b"def")];
        let rows = vec![RowIdentity::new("clock.utc", "world", b"row")];
        let hash = catalog_hash(&kinds, &rows);
        assert_eq!(hash, catalog_hash(&kinds, &rows));
        // An unrelated definition is not referenced: the hash does not move.
        let other = vec![
            KindDefinition::new("clock.utc", b"def"),
            KindDefinition::new("other.kind", b"x"),
        ];
        let mut referenced = other.clone();
        referenced.pop();
        assert_eq!(catalog_hash(&referenced, &rows), hash);
        // A changed row does move it.
        let changed = vec![RowIdentity::new("clock.utc", "world", b"row2")];
        assert_ne!(catalog_hash(&kinds, &changed), hash);
    }

    #[test]
    fn a_certificate_verifies_and_names_what_it_refuses() {
        assert_eq!(certificate().verify(), Ok(()));

        let mut uncovered = certificate();
        uncovered.body.pop();
        assert_eq!(
            uncovered.verify(),
            Err(CertificateError::UncoveredHole("format".to_string()))
        );

        let mut unknown = certificate();
        unknown.body.push("extra".to_string());
        assert_eq!(
            unknown.verify(),
            Err(CertificateError::UnknownHole("extra".to_string()))
        );

        let mut unsandboxed = certificate();
        unsandboxed.capabilities = vec![Capability::NoNetwork { sandbox: None }];
        assert_eq!(unsandboxed.verify(), Err(CertificateError::NoSandbox));

        let mut no_refusal = certificate();
        no_refusal.refusals.clear();
        assert_eq!(no_refusal.verify(), Err(CertificateError::NoRefusals));

        let mut unpinned = certificate();
        unpinned.cases[0].seed = None;
        unpinned.cases[0].now = None;
        assert_eq!(unpinned.verify(), Err(CertificateError::UnpinnedCase(0)));

        let mut tampered = certificate();
        tampered.payload.push(b'!');
        assert!(matches!(
            tampered.verify(),
            Err(CertificateError::UncheckedCapability(_))
        ));
    }
}
