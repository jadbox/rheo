//! Pre-admission candidate protocol.
//!
//! A candidate is a proposed fact with a source and a span. It is not an
//! admitted clause. The gate admits only candidates whose page and quote match
//! a source attestation; everything else is refused or out of scope.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateSource {
    Attestation,
    Pattern(String),
    WordNet(String),
    VerbNet(String),
}

impl CandidateSource {
    pub fn label(&self) -> String {
        match self {
            Self::Attestation => "attestation".to_string(),
            Self::Pattern(name) => format!("pattern:{name}"),
            Self::WordNet(name) => format!("wordnet:{name}"),
            Self::VerbNet(name) => format!("verbnet:{name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub event: String,
    pub display: String,
    pub page: usize,
    pub sentence: String,
    pub source: CandidateSource,
    pub evidence: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attestation {
    pub id: String,
    pub event: String,
    pub page: usize,
    pub quote: String,
    pub roles: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateDecision {
    Admitted { quote: String },
    Refused { reason: String },
    OutOfScope { end_page: usize, page: usize },
}

pub fn gate(candidate: &Candidate, attestations: &[Attestation], end_page: usize) -> GateDecision {
    if candidate.page > end_page {
        return GateDecision::OutOfScope {
            end_page,
            page: candidate.page,
        };
    }
    for attestation in attestations {
        if (candidate.id.is_empty() || attestation.id == candidate.id)
            && attestation.event == candidate.event
            && attestation.page == candidate.page
            && normalize(&candidate.sentence).contains(&normalize(&attestation.quote))
        {
            return GateDecision::Admitted {
                quote: attestation.quote.clone(),
            };
        }
    }
    GateDecision::Refused {
        reason: "no source attestation".to_string(),
    }
}

pub fn normalize(text: &str) -> String {
    // A hyphen at a line end is a line-break hyphenation, not a word boundary:
    // `holo-\nmovement` is the word `holomovement`.
    let text = text.replace("-\r\n", "").replace("-\n", "");
    let text = text.as_str();
    let mut out = String::with_capacity(text.len());
    let mut space = true;
    for ch in text.chars() {
        // Apostrophes are spelling, not distinction (`can'cer` is `cancer`):
        // drop them on both sides of every comparison through here.
        if ch == '\'' || ch == '’' {
            continue;
        }
        if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate() -> Candidate {
        Candidate {
            id: "paul".to_string(),
            event: "death".to_string(),
            display: "Paul".to_string(),
            page: 183,
            sentence: "That was Paul they killed!".to_string(),
            source: CandidateSource::Pattern("death-cue".to_string()),
            evidence: "killed".to_string(),
        }
    }

    #[test]
    fn matching_attestation_is_admitted() {
        let attestations = vec![Attestation {
            id: "paul".to_string(),
            event: "death".to_string(),
            page: 183,
            quote: "That was Paul they killed".to_string(),
            roles: BTreeMap::from([("patient".to_string(), "paul".to_string())]),
        }];
        assert_eq!(
            gate(&candidate(), &attestations, 191),
            GateDecision::Admitted {
                quote: "That was Paul they killed".to_string()
            }
        );
    }

    #[test]
    fn unattested_candidate_is_refused() {
        let attestations = vec![Attestation {
            id: "alia".to_string(),
            event: "death".to_string(),
            page: 185,
            quote: "Alia struck the steps".to_string(),
            roles: BTreeMap::from([("patient".to_string(), "alia".to_string())]),
        }];
        assert_eq!(
            gate(&candidate(), &attestations, 191),
            GateDecision::Refused {
                reason: "no source attestation".to_string()
            }
        );
    }

    #[test]
    fn candidate_after_end_is_out_of_scope() {
        let attestations = vec![Attestation {
            id: "paul".to_string(),
            event: "death".to_string(),
            page: 183,
            quote: "That was Paul they killed".to_string(),
            roles: BTreeMap::from([("patient".to_string(), "paul".to_string())]),
        }];
        assert_eq!(
            gate(&candidate(), &attestations, 180),
            GateDecision::OutOfScope {
                end_page: 180,
                page: 183
            }
        );
    }

    #[test]
    fn source_labels_are_stable() {
        assert_eq!(CandidateSource::Attestation.label(), "attestation");
        assert_eq!(
            CandidateSource::Pattern("be".to_string()).label(),
            "pattern:be"
        );
        assert_eq!(
            CandidateSource::WordNet("w".to_string()).label(),
            "wordnet:w"
        );
        assert_eq!(
            CandidateSource::VerbNet("v".to_string()).label(),
            "verbnet:v"
        );
    }
}
