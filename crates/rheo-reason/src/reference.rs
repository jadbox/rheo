//! One deadness verdict for every reference oracle.
//!
//! The compiler's `dead_code`, a TypeScript import census, and a name census
//! are different processes; the verdict is the form they share. A cut is
//! lawful only when the verdict is `Dead` with at least one supporting cite —
//! an absence of references is evidence, not silence.

/// The verdict a reference oracle returns for one target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReferenceVerdict {
    Dead {
        oracle: String,
        definition: String,
        /// The evidence: the dead items, the scanned file count, the zero
        /// references. An empty list is an unproved claim.
        evidence: Vec<String>,
    },
    Live {
        oracle: String,
        cites: Vec<String>,
    },
    Unknown {
        oracle: String,
        reason: String,
    },
}

impl ReferenceVerdict {
    pub fn dead(
        oracle: impl Into<String>,
        definition: impl Into<String>,
        evidence: Vec<String>,
    ) -> Self {
        Self::Dead {
            oracle: oracle.into(),
            definition: definition.into(),
            evidence,
        }
    }

    pub fn live(oracle: impl Into<String>, cites: Vec<String>) -> Self {
        Self::Live {
            oracle: oracle.into(),
            cites,
        }
    }

    pub fn unknown(oracle: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Unknown {
            oracle: oracle.into(),
            reason: reason.into(),
        }
    }

    pub fn oracle(&self) -> &str {
        match self {
            Self::Dead { oracle, .. } | Self::Live { oracle, .. } | Self::Unknown { oracle, .. } => {
                oracle
            }
        }
    }

    /// A dead target is proved only with at least one supporting cite. A
    /// reference is never a proof of death.
    pub fn proved(&self) -> bool {
        matches!(self, Self::Dead { evidence, .. } if !evidence.is_empty())
    }

    /// The receipt line every cut carries. A `Live` or `Unknown` verdict is a
    /// refusal, not a cut.
    pub fn render(&self) -> String {
        match self {
            Self::Dead {
                oracle,
                definition,
                evidence,
            } => format!(
                "oracle: {oracle} proves {definition} dead ({})\n",
                evidence.join("; ")
            ),
            Self::Live { oracle, cites } => format!(
                "oracle: {oracle} proves the target live ({})\n",
                cites.join(", ")
            ),
            Self::Unknown { oracle, reason } => {
                format!("oracle: {oracle} is unknown: {reason}\n")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ReferenceVerdict;

    #[test]
    fn a_dead_verdict_needs_its_evidence() {
        let proved = ReferenceVerdict::dead(
            "cargo dead_code",
            "src/dead.rs:1",
            vec!["6 items".to_string()],
        );
        assert!(proved.proved());
        assert!(proved.render().contains("oracle: cargo dead_code"));
        let empty = ReferenceVerdict::dead("cargo dead_code", "src/dead.rs:1", Vec::new());
        assert!(!empty.proved(), "an empty evidence list is not a proof");
    }

    #[test]
    fn a_live_or_unknown_verdict_refuses_the_cut() {
        assert!(!ReferenceVerdict::live("name census", vec!["a.ts:3".to_string()]).proved());
        assert!(!ReferenceVerdict::unknown("lsp", "no server").proved());
        assert!(
            ReferenceVerdict::live("name census", vec!["a.ts:3".to_string()])
                .render()
                .contains("live")
        );
    }
}
