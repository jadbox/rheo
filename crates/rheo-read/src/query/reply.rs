//! The reply type: one verdict, two projections.
//!
//! `Display` is the transcript the terminal prints; the fields are what the
//! front-end serialises. The two are projections of one value, so they cannot
//! drift apart.

use crate::query::numeric::{Compare, Fraction};
use rheo_reason::reader_cert::source_proof;
use rheo_reason::support::{Support, SupportProfile, SupportStatus};
use std::fmt;

// ---------------------------------------------------------------- reply type

pub struct Reply {
    pub question: String,
    pub verdict: Verdict,
    pub notes: Vec<String>,
    /// What the ledger can answer, so a refusal names a next step.
    pub hint: Option<String>,
    /// The page range the question was asked in, when it was scoped.
    pub scope: Option<Scope>,
    /// The support markers used to refine row support. `None` keeps the
    /// role/mention tier.
    pub support_profile: Option<SupportProfile>,
    /// The verdict is a claim's polarity matched by the fold. The sentence's
    /// own negation (or modal auxiliary) is the claim, not a disqualifying
    /// support marker, so the support gate does not filter its row.
    pub polar: bool,
    /// Candidate replacements and dropped unsupported rows.
    pub retries: Vec<String>,
    /// The document this answer came from, naming its source in the
    /// transcript. `None` keeps the historical rendering byte-identical.
    pub source: Option<String>,
}

/// A page range the question was restricted to, with the name it was asked by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub start: usize,
    pub end: usize,
    pub label: String,
}

fn retry_labels(rows: &mut Vec<Row>, profile: Option<&SupportProfile>, retries: &mut Vec<String>) {
    let support: Vec<Support> = rows
        .iter()
        .map(|row| match profile {
            Some(profile) => Support::check_mention(&row.sentence, &row.label, profile),
            None => Support::mention(&row.sentence, &row.label),
        })
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut drop = vec![false; rows.len()];
    for row in rows.iter() {
        if !seen.insert(row.label.clone()) {
            continue;
        }
        let indices: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, candidate)| candidate.label == row.label)
            .map(|(index, _)| index)
            .collect();
        if indices
            .iter()
            .any(|at| support[*at].status == SupportStatus::Supported)
        {
            for at in indices {
                drop[at] = support[at].status != SupportStatus::Supported;
            }
            retries.push(format!("{}: kept supported candidate", row.label));
        }
    }
    let mut at = 0usize;
    rows.retain(|_| {
        let remove = drop.get(at).copied().unwrap_or(false);
        at += 1;
        !remove
    });
}

/// The answer contract shared by the reader, scope, and CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// At least one supported answer row.
    Answered,
    /// A well-formed question with no attested answer.
    Unknown,
    /// A request the engine cannot answer under its contract.
    Refused,
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Unknown => "unknown",
            Self::Refused => "refused",
        }
    }

    /// The CLI contract: answer is success; unknown and refused are a
    /// non-zero result. Usage errors remain 3 at the argument layer.
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Answered => 0,
            Self::Unknown | Self::Refused => 1,
        }
    }

    /// A stable reason code. The prose reason stays in `reason`.
    pub fn reason_code(self) -> &'static str {
        match self {
            Self::Answered => "answered",
            Self::Unknown => "no_attested_answer",
            Self::Refused => "unsupported_request",
        }
    }
}

impl Reply {
    pub fn new(question: &str, verdict: Verdict) -> Self {
        Self {
            question: question.to_string(),
            verdict,
            notes: Vec::new(),
            hint: None,
            scope: None,
            support_profile: None,
            polar: false,
            retries: Vec::new(),
            source: None,
        }
    }

    pub fn outcome(&self) -> Outcome {
        self.verdict.outcome()
    }

    /// The asked claim is both asserted and denied by the document. That is a
    /// contradiction (exit 2), not a note on a successful answer.
    pub fn contradicted(&self) -> bool {
        self.notes
            .iter()
            .any(|note| note.starts_with("contradicted:"))
    }

    /// The contradiction notes, without their prefix, for a machine field.
    pub fn contradictions(&self) -> Vec<String> {
        self.notes
            .iter()
            .filter_map(|note| note.strip_prefix("contradicted: "))
            .map(str::to_string)
            .collect()
    }

    pub fn reason_code(&self) -> &'static str {
        self.outcome().reason_code()
    }

    pub fn unknown(question: &str, reason: impl Into<String>) -> Self {
        Self::new(question, Verdict::Unknown(reason.into()))
    }

    pub fn refused(question: &str, reason: impl Into<String>) -> Self {
        Self::new(question, Verdict::Refused(reason.into()))
    }

    /// A courtesy, not a claim: no span, no ledger row.
    pub fn remark(question: &str, text: impl Into<String>) -> Self {
        Self::new(question, Verdict::Remark(text.into()))
    }

    pub fn hint(mut self, hint: Option<String>) -> Self {
        self.hint = hint;
        self
    }

    pub fn at(mut self, scope: Scope) -> Self {
        self.scope = Some(scope);
        self
    }

    pub fn with_support_profile(mut self, profile: SupportProfile) -> Self {
        self.support_profile = Some(profile);
        self
    }

    /// Retry within the verdict's candidate rows: if one row for an answer
    /// label is supported, drop the unsupported alternatives for that label.
    /// A label with no supported row keeps its rows, so the gate still sees it.
    pub fn retry_support(&mut self) {
        let profile = self.support_profile.clone();
        let polar = self.polar;
        let mut empty_passage = None;
        match &mut self.verdict {
            Verdict::Entities { rows, .. } => {
                let support: Vec<(String, Support)> = rows
                    .iter()
                    .map(|row| {
                        let support = match &profile {
                            Some(profile) => {
                                Support::check(&row.sentence, &row.roles, &row.voice, profile)
                            }
                            None => Support::roles_voice(&row.sentence, &row.roles, &row.voice),
                        };
                        (row.label.clone(), support)
                    })
                    .collect();
                let mut keep = vec![true; rows.len()];
                let mut seen = std::collections::BTreeSet::new();
                for (label, _) in &support {
                    if !seen.insert(label.clone()) {
                        continue;
                    }
                    let indices: Vec<usize> = support
                        .iter()
                        .enumerate()
                        .filter(|(_, (candidate, _))| candidate == label)
                        .map(|(index, _)| index)
                        .collect();
                    if indices
                        .iter()
                        .any(|at| support[*at].1.status == SupportStatus::Supported)
                    {
                        for at in indices {
                            keep[at] = support[at].1.status == SupportStatus::Supported;
                        }
                        self.retries
                            .push(format!("{label}: kept supported candidate"));
                    }
                }
                let mut at = 0usize;
                rows.retain(|_| {
                    let keep = keep.get(at).copied().unwrap_or(true);
                    at += 1;
                    keep
                });
            }
            Verdict::Count { rows, .. } | Verdict::Threshold { rows, .. } => {
                retry_labels(rows, profile.as_ref(), &mut self.retries);
            }
            Verdict::First { rows, .. } => {
                retry_labels(rows, profile.as_ref(), &mut self.retries);
            }
            Verdict::Definition {
                term,
                claims,
                evidence: _,
            } => {
                if let Some(profile) = &profile {
                    let support: Vec<bool> = claims
                        .iter()
                        .map(|claim| {
                            Support::check(
                                &claim.sentence,
                                &[
                                    ("subject".to_string(), claim.subject.clone()),
                                    ("object".to_string(), claim.object.clone()),
                                ],
                                "",
                                profile,
                            )
                            .status
                                == SupportStatus::Supported
                        })
                        .collect();
                    if support.iter().any(|supported| *supported) {
                        let mut at = 0usize;
                        claims.retain(|_| {
                            let keep = support.get(at).copied().unwrap_or(false);
                            at += 1;
                            keep
                        });
                        self.retries.push(format!(
                            "{term}: kept the supported definition and its mentions"
                        ));
                    }
                }
            }
            Verdict::Passages { term, rows } => {
                if !polar && let Some(profile) = &profile {
                    // A row is a mention of its own label (a comparison's
                    // fallback cites each side under its own name); the
                    // verdict term is the fallback label only when a row
                    // carries none.
                    //
                    // For non-polar open wh-/normative/comparison passage queries
                    // (`What ...?`, `Why ...?`, `How ...?`, `When ...?`, `Which ...?`,
                    // `What are X's obligations?`, `What is the difference between X and Y?`),
                    // a verbatim quoted sentence carrying `not`, `never`, `shall`, `may`,
                    // or `if` IS often the exact attested answer — dropping it would leave
                    // lower-ranked unrelated sentences standing alone. Keep exact mention
                    // hits and explicitly label any marker carried by the quote.
                    let q_lower = self.question.to_ascii_lowercase();
                    let q_first = q_lower
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_matches(|ch: char| !ch.is_alphanumeric());
                    let is_attested_passage_note = self
                        .notes
                        .iter()
                        .any(|note| note.contains("attested passage addressing"));
                    let asks_open_or_normative = is_attested_passage_note
                        || matches!(
                            q_first,
                            "what" | "why" | "how" | "when" | "which" | "where" | "who"
                        )
                        || [
                        "obligat",
                        "shall",
                        "must",
                        "may ",
                        "should",
                        "requir",
                        "exclud",
                        "except",
                        "unless",
                        "permit",
                        "allow",
                        "forbid",
                        "prohibit",
                        "terminat",
                        "cancel",
                        "not ",
                        "difference between",
                        "differ",
                        "compare",
                        "distinguish",
                        " vs ",
                    ]
                    .iter()
                    .any(|cue| q_lower.contains(cue));
                    let mut marker_notes = Vec::new();
                    rows.retain(|row| {
                        // A proof-carrying row is a source-attested claim
                        // (its citation is the proof), not a mere mention
                        // to re-check: entry-span sentences routinely name
                        // their subject by abbreviation or not at all.
                        if row.proof.is_some() {
                            return true;
                        }
                        let label = if row.label.is_empty() {
                            term.as_str()
                        } else {
                            row.label.as_str()
                        };
                        let checked = Support::check_mention(&row.sentence, label, profile);
                        if checked.status == SupportStatus::Supported {
                            return true;
                        }
                        if asks_open_or_normative
                            && Support::mention(&row.sentence, label).status
                                == SupportStatus::Supported
                            && checked.detail.contains(" marker ")
                        {
                            marker_notes.push(format!("carries {}", checked.detail));
                            return true;
                        }
                        false
                    });
                    for note in marker_notes {
                        if !self.notes.contains(&note) {
                            self.notes.push(note);
                        }
                    }
                    if rows.is_empty() {
                        empty_passage = Some(term.clone());
                    }
                }
            }
            _ => {}
        }
        if let Some(term) = empty_passage {
            // The rows are gone, so a claim note would contradict the verdict.
            self.verdict = Verdict::Unknown(format!("no supported passage for `{term}`"));
            self.notes.clear();
        }
    }

    fn support_frame(&self, sentence: &str, roles: &[(String, String)], voice: &str) -> Support {
        match &self.support_profile {
            Some(profile) => Support::check(sentence, roles, voice, profile),
            None => Support::roles_voice(sentence, roles, voice),
        }
    }

    fn support_mention(&self, sentence: &str, label: &str) -> Support {
        match &self.support_profile {
            Some(profile) => Support::check_mention(sentence, label, profile),
            None => Support::mention(sentence, label),
        }
    }

    fn support_text(&self, sentence: &str) -> Support {
        match &self.support_profile {
            Some(profile) => Support::check_text(sentence, profile),
            None => Support::provenance(),
        }
    }

    /// The solved optimization plan, when the question is an optimization.
    pub fn optimized(&self) -> Option<&Optimization> {
        self.verdict.optimized()
    }

    /// The measurement, when the answer is a number with a unit.
    pub fn measured(&self) -> Option<(&str, &str, usize, &str)> {
        self.verdict.measured()
    }

    /// The exact calculation, when the answer is arithmetic.
    pub fn calculated(&self) -> Option<(&str, &str, &str)> {
        self.verdict.calculated()
    }

    /// The exact arithmetic behind a count, when the question asked for it.
    pub fn value(&self) -> Option<&Value> {
        match &self.verdict {
            Verdict::Count { value, .. } => value.as_ref(),
            _ => None,
        }
    }

    /// The rows an agent can cite. Empty unless the verdict is an answer.
    pub fn rows(&self) -> Vec<Evidence> {
        match &self.verdict {
            Verdict::Witness(witness) => vec![Evidence {
                support: self.support_frame(&witness.sentence, &witness.roles, &witness.voice),
                page: witness.page,
                quote: witness.sentence.clone(),
                id: Some(witness.proof.clone()),
                proof: Some(witness.proof.clone()),
            }],
            Verdict::Witnesses(witnesses) => witnesses
                .iter()
                .map(|witness| Evidence {
                    support: self.support_frame(&witness.sentence, &witness.roles, &witness.voice),
                    page: witness.page,
                    quote: witness.sentence.clone(),
                    id: Some(witness.proof.clone()),
                    proof: Some(witness.proof.clone()),
                })
                .collect(),
            Verdict::Definition {
                claims, evidence, ..
            } => claims
                .iter()
                .map(|claim| Evidence {
                    support: self.support_frame(
                        &claim.sentence,
                        &[
                            ("subject".to_string(), claim.subject.clone()),
                            ("object".to_string(), claim.object.clone()),
                        ],
                        "",
                    ),
                    page: claim.page,
                    quote: claim.sentence.clone(),
                    id: Some(source_proof(claim.page, &claim.sentence)),
                    proof: Some(source_proof(claim.page, &claim.sentence)),
                })
                .chain(evidence.iter().map(|row| {
                    let proof = row
                        .proof
                        .clone()
                        .unwrap_or_else(|| source_proof(row.page, &row.sentence));
                    Evidence {
                        support: Support::provenance(),
                        page: row.page,
                        quote: row.sentence.clone(),
                        id: Some(proof.clone()),
                        proof: Some(proof),
                    }
                }))
                .collect(),
            Verdict::Passages { term, rows } => rows
                .iter()
                .map(|row| Evidence {
                    support: self.support_mention(&row.sentence, term),
                    page: row.page,
                    quote: row.sentence.clone(),
                    id: Some(source_proof(row.page, &row.sentence)),
                    proof: Some(source_proof(row.page, &row.sentence)),
                })
                .collect(),
            Verdict::Procedure { topic, steps, .. } => steps
                .iter()
                .map(|step| Evidence {
                    support: self.support_mention(&step.sentence, topic),
                    page: step.page,
                    quote: step.sentence.clone(),
                    id: Some(source_proof(step.page, &step.sentence)),
                    proof: Some(source_proof(step.page, &step.sentence)),
                })
                .collect(),
            Verdict::First { rows, .. } => rows
                .iter()
                .map(|row| Evidence {
                    support: self.support_mention(&row.sentence, &row.label),
                    page: row.page,
                    quote: row.sentence.clone(),
                    id: Some(row.label.clone()),
                    proof: Some(row.label.clone()),
                })
                .collect(),
            Verdict::Entities { rows, .. } => rows
                .iter()
                .map(|row| Evidence {
                    support: self.support_frame(&row.sentence, &row.roles, &row.voice),
                    page: row.page,
                    quote: row.sentence.clone(),
                    id: Some(row.id.clone()),
                    proof: Some(row.id.clone()),
                })
                .collect(),
            Verdict::Count { rows, .. } | Verdict::Threshold { rows, .. } => rows
                .iter()
                .map(|row| Evidence {
                    support: self.support_mention(&row.sentence, &row.label),
                    page: row.page,
                    quote: row.sentence.clone(),
                    id: Some(row.label.clone()),
                    proof: Some(row.label.clone()),
                })
                .collect(),
            Verdict::Comparison {
                left_only,
                right_only,
                ..
            } => left_only
                .iter()
                .chain(right_only.iter())
                .cloned()
                .map(|mut row| {
                    row.support = self.support_text(&row.quote);
                    row
                })
                .collect(),
            Verdict::Known(view) => view
                .mentions
                .iter()
                .map(|(page, sentence)| Evidence {
                    support: self.support_mention(sentence, &view.label),
                    page: *page,
                    quote: sentence.clone(),
                    id: Some(source_proof(*page, sentence)),
                    proof: Some(source_proof(*page, sentence)),
                })
                .collect(),
            Verdict::Most { groups, .. } => groups
                .iter()
                .flat_map(|group| group.proofs.iter().cloned())
                .collect(),
            Verdict::Calculated { .. } => Vec::new(),
            Verdict::Optimized(opt) => opt
                .citations
                .iter()
                .map(|row| {
                    let proof = row
                        .proof
                        .clone()
                        .unwrap_or_else(|| source_proof(row.page, &row.sentence));
                    Evidence {
                        support: self.support_text(&row.sentence),
                        page: row.page,
                        quote: row.sentence.clone(),
                        id: Some(proof.clone()),
                        proof: Some(proof),
                    }
                })
                .collect(),
            Verdict::Measurement {
                subject,
                page,
                sentence,
                ..
            } => vec![Evidence {
                support: self.support_mention(sentence, subject),
                page: *page,
                quote: sentence.clone(),
                id: Some(source_proof(*page, sentence)),
                proof: Some(source_proof(*page, sentence)),
            }],
            Verdict::Consistency {
                pairs,
                temporal,
                contrasts,
                ..
            } => pairs
                .iter()
                .flat_map(|pair| [pair.positive.clone(), pair.negative.clone()])
                .chain(
                    temporal
                        .iter()
                        .flat_map(|conflict| [conflict.earlier.clone(), conflict.later.clone()]),
                )
                .chain(
                    contrasts
                        .iter()
                        .flat_map(|contrast| [contrast.first.clone(), contrast.second.clone()]),
                )
                .collect(),
            Verdict::Remark(_) | Verdict::Unknown(_) | Verdict::Refused(_) => Vec::new(),
        }
    }

    /// Why there is no answer. `None` when there is one.
    pub fn reason(&self) -> Option<&str> {
        match &self.verdict {
            Verdict::Unknown(reason) | Verdict::Refused(reason) => Some(reason),
            _ => None,
        }
    }

    /// `(left, right, shared, same)` for a scope comparison.
    pub fn comparison(&self) -> Option<(&Scope, &Scope, usize, bool)> {
        match &self.verdict {
            Verdict::Comparison {
                left,
                right,
                shared,
                left_only,
                right_only,
            } => Some((
                left,
                right,
                *shared,
                left_only.is_empty() && right_only.is_empty(),
            )),
            _ => None,
        }
    }

    /// `(compare, limit, attested)` for a threshold question.
    pub fn threshold(&self) -> Option<(Compare, u128, u128)> {
        match &self.verdict {
            Verdict::Threshold {
                attested,
                compare,
                limit,
                ..
            } => Some((*compare, *limit, *attested)),
            _ => None,
        }
    }
}

/// The polarity of a document-level consistency question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsistencyKind {
    /// `Is this document logical?`
    Logical,
    /// `Is this document illogical?`
    Illogical,
    /// `What logical inconsistencies are in this?`
    List,
    /// `Does this document contradict itself?`: the same judgment, asked for a
    /// yes/no rather than a list.
    Contradicts,
}

/// One explicit positive/negative claim pair.
#[derive(Debug, Clone)]
pub struct Inconsistency {
    pub positive: Evidence,
    pub negative: Evidence,
    /// Two positive values of one functional relation, with no shared instant.
    /// The discourse order is the only order, so a later entry may revise an
    /// earlier one: the pair is a revision candidate, not a denial.
    pub revision: bool,
}

/// A numeric or dimensional finding that is a logical inconsistency: a sum of
/// incompatible dimensions, an overrun, or an unattributable bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumericConflict {
    pub kind: String,
    pub section: String,
    pub sentence: String,
    pub detail: String,
}

/// A temporal conflict under the declared profile: a later event requires a
/// state that an earlier event ended, with no restart between them.
#[derive(Debug, Clone)]
pub struct TemporalConflict {
    pub subject: String,
    pub event: String,
    pub state: String,
    pub basis: String,
    pub earlier_year: u32,
    pub later_year: u32,
    pub earlier: Evidence,
    pub later: Evidence,
}

/// A same-subject change with a contrast marker (`but`, `however`). It is a
/// narrative note, never counted as an inconsistency.
#[derive(Debug, Clone)]
pub struct Contrast {
    pub subject: String,
    pub first: Evidence,
    pub second: Evidence,
}

pub enum Verdict {
    /// A yes/no question matched a witness event.
    Witness(Witness),
    /// Coordinated subjects: one witness per subject, every row cited.
    Witnesses(Vec<Witness>),
    /// A definition lookup, keyed by term.
    Definition {
        term: String,
        claims: Vec<Definition>,
        /// The mention/passage rows the answer had before the definition
        /// claim. A supported claim replaces them; with no supported claim
        /// the mentions stay, so the gate still sees them.
        evidence: Vec<Row>,
    },
    /// Sentences that mention a term the document does not admit as an entity.
    /// Occurrence, not definition.
    Passages { term: String, rows: Vec<Row> },
    /// An assembled procedure: verbatim steps in attested order from one
    /// source region, each cited. `complete` is false when the attested
    /// sequence has gaps (named in the reply's notes), never bridged.
    Procedure {
        topic: String,
        steps: Vec<ProcedureStep>,
        complete: bool,
    },
    /// The earliest page with a witness.
    First { page: usize, rows: Vec<Row> },
    /// Entity rows, optionally narrowed to an intersection.
    Entities {
        plan: Vec<String>,
        rows: Vec<EntityRow>,
        both: Option<Vec<String>>,
    },
    /// An exact arithmetic answer; computed, not observed.
    Calculated {
        expression: String,
        exact: String,
        proof: String,
    },
    /// A checked LP/MILP optimization answer; solved, not observed.
    Optimized(Optimization),
    /// A number and unit stated in the document.
    Measurement {
        subject: String,
        value: String,
        unit: String,
        page: usize,
        sentence: String,
    },
    /// A count, optionally after exact arithmetic.
    Count {
        count: u128,
        value: Option<Value>,
        rows: Vec<Row>,
    },
    /// A comparison against a count.
    Threshold {
        attested: u128,
        compare: Compare,
        limit: u128,
        rows: Vec<Row>,
    },
    /// An entity the document knows: type and mentions, not a definition.
    Known(EntityView),
    /// The same predicate in two scopes: shared, and what exists on one side.
    Comparison {
        left: Scope,
        right: Scope,
        shared: usize,
        left_only: Vec<Evidence>,
        right_only: Vec<Evidence>,
    },
    /// The largest or smallest per-entity group.
    Most {
        count: usize,
        groups: Vec<Group>,
        tie: bool,
    },
    /// Document-level consistency: explicit positive/negative pairs.
    Consistency {
        checked: usize,
        kind: ConsistencyKind,
        pairs: Vec<Inconsistency>,
        temporal: Vec<TemporalConflict>,
        contrasts: Vec<Contrast>,
        numeric: Vec<NumericConflict>,
    },
    /// A courtesy, not a document claim: no span and no ledger row.
    Remark(String),
    /// No answer, with the reason.
    Unknown(String),
    /// The question is outside the fragment: negation, division by zero,
    /// an ambiguous entity. Not the same as `Unknown`: the ledger is not
    /// silent, the question is malformed.
    Refused(String),
}

impl Verdict {
    /// The yes/no and unknown shapes report alone; every other shape opens
    /// with the question it is answering.
    fn headed(&self) -> bool {
        !matches!(
            self,
            Verdict::Witness(_)
                | Verdict::Witnesses(_)
                | Verdict::Remark(_)
                | Verdict::Unknown(_)
                | Verdict::Refused(_)
        )
    }

    pub fn status(&self) -> &'static str {
        match self {
            Verdict::Unknown(_) => "unknown",
            Verdict::Refused(_) => "refused",
            _ => "answer",
        }
    }

    pub fn is_failure(&self) -> bool {
        matches!(self, Verdict::Unknown(_) | Verdict::Refused(_))
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Verdict::Unknown(_))
    }

    pub fn outcome(&self) -> Outcome {
        match self {
            Verdict::Unknown(_) => Outcome::Unknown,
            Verdict::Refused(_) => Outcome::Refused,
            _ => Outcome::Answered,
        }
    }

    pub fn reason_code(&self) -> &'static str {
        self.outcome().reason_code()
    }
    /// The solved optimization plan, when the question is an optimization.
    pub fn optimized(&self) -> Option<&Optimization> {
        match self {
            Verdict::Optimized(opt) => Some(opt),
            _ => None,
        }
    }

    /// The measurement, when the answer is a number with a unit.
    pub fn measured(&self) -> Option<(&str, &str, usize, &str)> {
        match self {
            Verdict::Measurement {
                value,
                unit,
                page,
                sentence,
                ..
            } => Some((value.as_str(), unit.as_str(), *page, sentence.as_str())),
            _ => None,
        }
    }

    /// The exact calculation, when the answer is arithmetic.
    pub fn calculated(&self) -> Option<(&str, &str, &str)> {
        match self {
            Verdict::Calculated {
                expression,
                exact,
                proof,
            } => Some((expression.as_str(), exact.as_str(), proof.as_str())),
            _ => None,
        }
    }

    /// The count a numeric answer is built on, for machine readers.
    pub fn count(&self) -> Option<u128> {
        match self {
            Verdict::Count { count, .. } => Some(*count),
            Verdict::Threshold { attested, .. } => Some(*attested),
            Verdict::Most { count, .. } => Some(*count as u128),
            _ => None,
        }
    }
}

pub struct Optimization {
    pub sense: &'static str,
    pub objective_label: String,
    pub objective_unit: Option<String>,
    pub objective: f64,
    pub values: Vec<(String, f64, bool)>,
    pub integer: bool,
    pub robust: bool,
    pub tolerance: f64,
    pub conversions: Vec<String>,
    pub certificate: String,
    pub citations: Vec<Row>,
}

pub struct Witness {
    pub kind: String,
    pub page: usize,
    pub sentence: String,
    pub proof: String,
    pub roles: Vec<(String, String)>,
    pub voice: String,
}

pub struct Definition {
    pub page: usize,
    pub sentence: String,
    pub subject: String,
    pub object: String,
}

/// One attested step of a procedure: the source sentence verbatim, its
/// page, and the order marker the source itself carries, when it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcedureStep {
    pub page: usize,
    pub sentence: String,
    pub marker: Option<String>,
}

pub struct Row {
    pub label: String,
    pub page: usize,
    pub sentence: String,
    pub proof: Option<String>,
}

/// A count after arithmetic: the expression as asked, the exact result.
pub struct Value {
    pub expression: String,
    pub fraction: Fraction,
}

pub struct EntityRow {
    pub label: String,
    pub page: usize,
    pub sentence: String,
    pub roles: Vec<(String, String)>,
    /// The event this row projects; `proof` is its rendered atom list.
    pub id: String,
    pub proof: String,
    pub voice: String,
}

pub struct EntityView {
    pub label: String,
    pub kind: String,
    /// The full mention count; `mentions` is the prose subset.
    pub total: usize,
    /// Contents/index lines omitted from the display.
    pub omitted: usize,
    pub mentions: Vec<(usize, String)>,
    /// One composed identification extracted from the entity's own
    /// mentions (`Paul Atreides, who had become Muad'Dib, …`), when a
    /// mention states one; the mentions themselves stay unedited.
    pub composed: Option<String>,
}

pub struct Group {
    pub label: String,
    pub page: usize,
    pub proofs: Vec<Evidence>,
}

/// One machine-readable row: the page, the sentence, and the support.
#[derive(Debug, Clone)]
pub struct Evidence {
    pub page: usize,
    pub quote: String,
    /// The ledger id when there is one, else the display label.
    pub id: Option<String>,
    pub proof: Option<String>,
    /// What the row's wording supports, as far as its shape permits.
    pub support: Support,
}

/// Render a reply while honoring a requested trailing shape (`in 3 paragraphs`)
/// strictly from attested rows, or explicitly noting why the shape could not
/// be applied. Never invents unattested prose and never drops the request
/// silently.
pub fn render_with_shape(reply: &Reply, shape: &str, count: Option<usize>) -> String {
    let shape_label = match count {
        Some(n) if n != 1 => format!("{n} {shape}s"),
        Some(n) => format!("{n} {shape}"),
        None => shape.to_string(),
    };
    let is_paragraph = shape.eq_ignore_ascii_case("paragraph");
    if is_paragraph
        && let Some(requested) = count
        && requested > 0
        && let Verdict::Passages { term, rows } = &reply.verdict
        && !rows.is_empty()
    {
        let source_name = reply.source.as_deref().unwrap_or("the source");
        let is_comparison_fallback = term.contains(" / ");
        let mut paragraphs: Vec<String> = Vec::new();
        let mut trailing_notes: Vec<String> = Vec::new();
        if is_comparison_fallback {
            let mut seen = std::collections::BTreeSet::new();
            for row in rows {
                if paragraphs.len() >= requested {
                    break;
                }
                if !seen.insert(row.label.as_str()) {
                    continue;
                }
                let quote = row.sentence.split_whitespace().collect::<Vec<_>>().join(" ");
                paragraphs.push(format!(
                    "On p{}, {source_name} states for `{}`: \"{}\"",
                    row.page, row.label, quote
                ));
            }
            let comparison_note = reply
                .notes
                .iter()
                .find(|note| note.contains("no attested sentence compares"));
            if let Some(note) = comparison_note {
                if paragraphs.len() < requested {
                    let sides: Vec<&str> = term.split(" / ").map(str::trim).collect();
                    if sides.len() == 2 {
                        paragraphs.push(format!(
                            "No single sentence in {source_name} directly compares `{}` and `{}`; the paragraphs above present each side's attested entry separately rather than an unattested synthesis of their difference.",
                            sides[0], sides[1]
                        ));
                    } else {
                        paragraphs.push(format!("{note}."));
                    }
                } else {
                    trailing_notes.push(note.clone());
                }
            }
            for note in &reply.notes {
                if !note.contains("no attested sentence compares") {
                    trailing_notes.push(note.clone());
                }
            }
        } else {
            for row in rows.iter().take(requested) {
                let quote = row.sentence.split_whitespace().collect::<Vec<_>>().join(" ");
                let label = if row.label.is_empty() {
                    term.as_str()
                } else {
                    row.label.as_str()
                };
                paragraphs.push(format!(
                    "On p{}, {source_name} states for `{label}`: \"{quote}\"",
                    row.page
                ));
            }
            trailing_notes.extend(reply.notes.iter().cloned());
        }
        if paragraphs.len() < requested {
            trailing_notes.push(format!(
                "requested {shape_label}; {} grounded paragraph(s) emitted from attested passages (no unattested prose invented)",
                paragraphs.len()
            ));
        }
        let mut out = String::new();
        out.push_str(&format!("question: {}\n", reply.question));
        if let Some(source) = &reply.source {
            out.push_str(&format!("source: {source}\n"));
        }
        out.push('\n');
        out.push_str(&paragraphs.join("\n\n"));
        out.push('\n');
        if !trailing_notes.is_empty() {
            out.push('\n');
            for note in trailing_notes {
                out.push_str(&format!("note: {note}\n"));
            }
        }
        if let Some(hint) = &reply.hint {
            out.push_str(&format!("hint: {hint}\n"));
        }
        return out;
    }
    let mut out = reply.to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!(
        "note: requested shape `{shape_label}` was not applied: no grounded writing form matched; returning attested answer as-is\n"
    ));
    out
}

impl fmt::Display for Reply {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.verdict.headed() {
            writeln!(formatter, "question: {}", self.question)?;
        }
        if let Some(source) = &self.source
            && !matches!(self.verdict, Verdict::Unknown(_) | Verdict::Refused(_))
        {
            writeln!(formatter, "source: {source}")?;
        }
        write!(formatter, "{}", self.verdict)?;
        // A blank line before the notes: in markdown renderings (the chat
        // surface) a note glued to the last row reads as part of that row.
        if !self.notes.is_empty() {
            writeln!(formatter)?;
        }
        for note in &self.notes {
            writeln!(formatter, "note: {note}")?;
        }
        // The whole document is the default; print a scope only when it was
        // asked for. The JSON always carries it.
        if let Some(scope) = &self.scope
            && scope.label != "whole document"
        {
            writeln!(
                formatter,
                "scope: {} (p{}–p{})",
                scope.label, scope.start, scope.end
            )?;
        }
        if let Some(hint) = &self.hint {
            writeln!(formatter, "hint: {hint}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Verdict::Witness(witness) => {
                writeln!(
                    formatter,
                    "yes: {} — p{} — \"{}\"",
                    witness.kind, witness.page, witness.sentence
                )?;
                writeln!(formatter, "  proof: {}", witness.proof)?;
                writeln!(formatter, "  roles: {}", joined(&witness.roles))
            }
            Verdict::Witnesses(witnesses) => {
                writeln!(formatter, "each attested: {} witnesses", witnesses.len())?;
                for witness in witnesses {
                    writeln!(
                        formatter,
                        "  - {} — p{} — \"{}\"",
                        witness.kind, witness.page, witness.sentence
                    )?;
                    writeln!(formatter, "    proof: {}", witness.proof)?;
                    writeln!(formatter, "    roles: {}", joined(&witness.roles))?;
                }
                Ok(())
            }
            Verdict::Definition {
                term,
                claims,
                evidence,
            } => {
                for claim in claims {
                    writeln!(
                        formatter,
                        "  - p{} — \"{}\"",
                        claim.page,
                        plugin_api::compact_quote(&claim.sentence)
                    )?;
                    // The synthesized line is printed only when the claim
                    // actually defines the queried term; a subject/object
                    // split of some other sentence is not a definition of
                    // this term and must not be dressed as one.
                    let core_term = super::definition_core_before_context(term)
                        .unwrap_or_else(|| term.clone())
                        .to_lowercase();
                    let naming = {
                        let lower = claim.sentence.to_lowercase();
                        lower.contains(&format!("is called {core_term}"))
                            || lower.contains(&format!("called a {core_term}"))
                            || lower.contains(&format!("called an {core_term}"))
                    };
                    let subject = claim.subject.trim().to_lowercase();
                    let subject = [
                        "the ", "a ", "an ", "each ", "every ", "any ", "all ", "some ",
                        "this ", "these ", "those ",
                    ]
                    .iter()
                    .find_map(|article| subject.strip_prefix(article))
                    .unwrap_or(&subject)
                    .to_string();
                    let exact_subject = subject == *term
                        || subject == core_term
                        || subject == format!("{core_term}s")
                        || subject == format!("{core_term}es");
                    // A compound question (`Rust language`) is defined
                    // under its name: the claim's subject is `Rust`, while
                    // the whole queried term is `Rust language`.
                    let compound_name = core_term
                        .split_once(' ')
                        .map(|(name, _)| name.trim().to_lowercase());
                    if (exact_subject
                        || compound_name.as_deref() == Some(subject.as_str())
                        || (term.contains(' ') && super::definiendum(&claim.subject, term)))
                        && !naming
                        && super::definitional_sentence(&claim.sentence, term)
                    {
                        writeln!(
                            formatter,
                            "    definition: {} = {}",
                            claim.subject, claim.object
                        )?;
                    }
                }
                if !evidence.is_empty() {
                    writeln!(formatter, "evidence:")?;
                    write_rows_capped(formatter, evidence, 6)?;
                }
                Ok(())
            }
            Verdict::Passages { term, rows } => {
                writeln!(formatter, "passages: {term}")?;
                write_rows(formatter, rows)
            }
            Verdict::Procedure {
                topic,
                steps,
                complete,
            } => {
                if *complete {
                    writeln!(formatter, "procedure: {topic} (as written in the source)")?;
                } else {
                    writeln!(
                        formatter,
                        "incomplete procedure: {topic} (as written in the source; gaps named below)"
                    )?;
                }
                for (index, step) in steps.iter().enumerate() {
                    writeln!(
                        formatter,
                        "  {}. [p{}] {}",
                        index + 1,
                        step.page,
                        row_text(&step.sentence)
                    )?;
                }
                Ok(())
            }
            Verdict::First { page, rows } => {
                writeln!(formatter, "first: p{page}")?;
                write_rows(formatter, rows)
            }
            Verdict::Entities { plan, rows, both } => {
                writeln!(formatter, "plan: {}", plan.join(" + "))?;
                writeln!(formatter)?;
                for row in rows {
                    writeln!(
                        formatter,
                        "  - {} — p{} — \"{}\" [{}]",
                        row.label,
                        row.page,
                        row.sentence,
                        joined(&row.roles)
                    )?;
                    writeln!(formatter, "    proof: {}", row.proof)?;
                }
                if let Some(both) = both {
                    writeln!(formatter)?;
                    writeln!(formatter, "in both: {}", both.join(", "))?;
                }
                Ok(())
            }
            Verdict::Calculated {
                expression,
                exact,
                proof,
            } => {
                writeln!(formatter, "computed: {expression}")?;
                writeln!(formatter, "exact: {exact}")?;
                writeln!(formatter, "proof: {proof}")
            }
            Verdict::Optimized(opt) => {
                let unit_suffix = opt
                    .objective_unit
                    .as_deref()
                    .map(|u| format!(" {u}"))
                    .unwrap_or_default();
                let obj = format_opt_num(opt.objective, opt.integer);
                writeln!(
                    formatter,
                    "solved ({}): {} = {obj}{unit_suffix}",
                    opt.sense, opt.objective_label
                )?;
                for (name, value, is_int) in &opt.values {
                    if *value > 1e-9 || opt.values.len() <= 4 {
                        writeln!(formatter, "  {name} = {}", format_opt_num(*value, *is_int))?;
                    }
                }
                for conv in &opt.conversions {
                    writeln!(formatter, "  conversion: {conv}")?;
                }
                if !opt.citations.is_empty() {
                    write_rows(formatter, &opt.citations)?;
                }
                if opt.robust {
                    writeln!(
                        formatter,
                        "  mode: robust (worst-case over interval bounds)"
                    )?;
                }
                writeln!(formatter, "  certificate: {}", opt.certificate)
            }
            Verdict::Measurement {
                subject,
                value,
                unit,
                page,
                sentence,
            } => {
                writeln!(formatter, "measurement: {subject} = {value} {unit}")?;
                writeln!(formatter, "  - p{page} — \"{sentence}\"")
            }
            Verdict::Count { count, value, rows } => {
                writeln!(formatter, "count: {count}")?;
                if let Some(value) = value {
                    writeln!(
                        formatter,
                        "value: {} = {}",
                        value.expression, value.fraction
                    )?;
                }
                write_rows(formatter, rows)
            }
            Verdict::Threshold {
                attested,
                compare,
                limit,
                rows,
            } => {
                writeln!(formatter, "attested: {attested}")?;
                writeln!(formatter, "compare: {attested} {compare} {limit}")?;
                writeln!(
                    formatter,
                    "verdict: {}",
                    if compare.holds(*attested, *limit) {
                        "yes"
                    } else {
                        "no"
                    }
                )?;
                write_rows(formatter, rows)
            }
            Verdict::Comparison {
                left,
                right,
                shared,
                left_only,
                right_only,
            } => {
                writeln!(
                    formatter,
                    "comparison: {} (p{}–p{}) vs {} (p{}–p{})",
                    left.label, left.start, left.end, right.label, right.start, right.end
                )?;
                writeln!(formatter, "shared: {shared}")?;
                for (title, rows) in [
                    ("only in the left", left_only),
                    ("only in the right", right_only),
                ] {
                    writeln!(formatter, "{title}: {}", rows.len())?;
                    for evidence in rows {
                        writeln!(formatter, "  - p{} — \"{}\"", evidence.page, evidence.quote)?;
                    }
                }
                let same = left_only.is_empty() && right_only.is_empty();
                writeln!(
                    formatter,
                    "verdict: {}",
                    if same { "same" } else { "differs" }
                )?;
                Ok(())
            }
            Verdict::Known(view) => {
                if view.total > view.mentions.len() {
                    writeln!(
                        formatter,
                        "  - {} — {} — {} mentions (showing {})",
                        view.label,
                        view.kind,
                        view.total,
                        view.mentions.len()
                    )?;
                } else {
                    writeln!(
                        formatter,
                        "  - {} — {} — {} mentions",
                        view.label, view.kind, view.total
                    )?;
                }
                if let Some(composed) = &view.composed {
                    writeln!(formatter, "    composed: {composed}")?;
                }
                for (page, sentence) in &view.mentions {
                    writeln!(formatter, "    - p{page} — \"{sentence}\"")?;
                }
                Ok(())
            }
            Verdict::Most { count, groups, tie } => {
                writeln!(formatter, "count: {count}")?;
                for group in groups {
                    writeln!(
                        formatter,
                        "  - {} — {count} event(s) — p{}",
                        group.label, group.page
                    )?;
                    for evidence in &group.proofs {
                        writeln!(
                            formatter,
                            "    proof: {} — p{}",
                            evidence.id.as_deref().unwrap_or_default(),
                            evidence.page
                        )?;
                    }
                }
                if *tie {
                    writeln!(formatter, "ties: reported, not broken")?;
                }
                Ok(())
            }
            Verdict::Consistency {
                checked,
                kind,
                pairs,
                temporal,
                contrasts,
                numeric,
            } => {
                let hard = pairs.len() + temporal.len() + numeric.len();
                let lead = match (kind, hard) {
                    (ConsistencyKind::Logical, 0) => {
                        format!("yes: no explicit contradiction in {checked} attested claims")
                    }
                    (ConsistencyKind::Logical, _) => {
                        format!("no: {hard} inconsistency(ies) in {checked} attested claims")
                    }
                    (ConsistencyKind::Illogical, 0) => {
                        format!("no: no explicit contradiction in {checked} attested claims")
                    }
                    (ConsistencyKind::Illogical, _) => {
                        format!("yes: {hard} inconsistency(ies) in {checked} attested claims")
                    }
                    (ConsistencyKind::List, 0) => {
                        format!("none: no explicit contradiction in {checked} attested claims")
                    }
                    (ConsistencyKind::List, _) => {
                        format!("{hard} inconsistency(ies) in {checked} attested claims")
                    }
                    (ConsistencyKind::Contradicts, 0) => {
                        format!("no: no explicit contradiction in {checked} attested claims")
                    }
                    (ConsistencyKind::Contradicts, _) => {
                        format!("yes: {hard} inconsistency(ies) in {checked} attested claims")
                    }
                };
                writeln!(formatter, "{lead}")?;
                for pair in pairs {
                    writeln!(
                        formatter,
                        "  - p{} \"{}\" contradicts p{} \"{}\"",
                        pair.positive.page,
                        pair.positive.quote,
                        pair.negative.page,
                        pair.negative.quote
                    )?;
                }
                for conflict in temporal {
                    writeln!(
                        formatter,
                        "  - temporal (inferred: {}): p{} \"{}\" ({} ends {}), then p{} \"{}\" ({} {} requires {})",
                        conflict.basis,
                        conflict.earlier.page,
                        conflict.earlier.quote,
                        conflict.earlier_year,
                        conflict.state,
                        conflict.later.page,
                        conflict.later.quote,
                        conflict.later_year,
                        conflict.event,
                        conflict.state
                    )?;
                }
                for contrast in contrasts {
                    writeln!(
                        formatter,
                        "  - narrative contrast (not a contradiction): {} p{} \"{}\" / p{} \"{}\"",
                        contrast.subject,
                        contrast.first.page,
                        contrast.first.quote,
                        contrast.second.page,
                        contrast.second.quote
                    )?;
                }
                for conflict in numeric {
                    writeln!(
                        formatter,
                        "  - [{}] {}: {}",
                        conflict.kind, conflict.section, conflict.detail
                    )?;
                    writeln!(formatter, "    \"{}\"", conflict.sentence)?;
                }
                Ok(())
            }
            Verdict::Remark(text) => writeln!(formatter, "{text}"),
            Verdict::Unknown(reason) => writeln!(formatter, "unknown: {reason}"),
            Verdict::Refused(reason) => writeln!(formatter, "refused: {reason}"),
        }
    }
}

/// A quoted row sentence, cut at a word boundary past the cap so a long
/// entry does not become a wall in the transcript. The row's full text
/// stays in the JSON projection.
pub(super) fn row_text(sentence: &str) -> String {
    const MAX_ROW_CHARS: usize = 320;
    if sentence.chars().count() <= MAX_ROW_CHARS {
        return sentence.to_string();
    }
    let mut cut: String = sentence.chars().take(MAX_ROW_CHARS).collect();
    if let Some(at) = cut.rfind(' ') {
        cut.truncate(at);
    }
    cut.push('\u{2026}');
    cut
}

fn write_rows(formatter: &mut fmt::Formatter<'_>, rows: &[Row]) -> fmt::Result {
    for row in rows {
        writeln!(
            formatter,
            "  - {} — p{} — \"{}\"",
            row.label,
            row.page,
            row_text(&row.sentence)
        )?;
        if let Some(proof) = &row.proof {
            writeln!(formatter, "    proof: {proof}")?;
        }
    }
    Ok(())
}

/// Evidence is corroboration, not the answer: show the first few rows and
/// count the rest, in the wording the scope rendering already uses.
fn write_rows_capped(formatter: &mut fmt::Formatter<'_>, rows: &[Row], max: usize) -> fmt::Result {
    let shown = rows.len().min(max);
    write_rows(formatter, &rows[..shown])?;
    if rows.len() > shown {
        writeln!(formatter, "  ... {} more cited", rows.len() - shown)?;
    }
    Ok(())
}

fn joined(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(role, entity)| format!("{role}={entity}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_opt_num(value: f64, integer: bool) -> String {
    if integer || (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        let s = format!("{value:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity_row(id: &str, sentence: &str) -> EntityRow {
        EntityRow {
            label: "Namri".to_string(),
            page: 1,
            sentence: sentence.to_string(),
            roles: vec![("patient".to_string(), "Namri".to_string())],
            id: id.to_string(),
            proof: id.to_string(),
            voice: "active".to_string(),
        }
    }

    #[test]
    fn a_passage_without_supported_evidence_abstains() {
        let mut reply = Reply::new(
            "what is observation",
            Verdict::Passages {
                term: "observation".to_string(),
                rows: vec![Row {
                    label: "observation".to_string(),
                    page: 1,
                    sentence: "Nothing ever upgrades.".to_string(),
                    proof: None,
                }],
            },
        );
        reply.support_profile = Some(SupportProfile::english());
        reply.retry_support();
        assert!(matches!(reply.verdict, Verdict::Unknown(_)));
    }

    #[test]
    fn render_with_shape_builds_three_grounded_comparison_paragraphs_and_notes_shortfalls() {
        let mut reply = Reply::new(
            "what's the difference between liver and kidney?",
            Verdict::Passages {
                term: "liver / kidney".to_string(),
                rows: vec![
                    Row {
                        label: "liver".to_string(),
                        page: 590,
                        sentence: "The liver is the largest gland of the body. It secretes bile.".to_string(),
                        proof: None,
                    },
                    Row {
                        label: "kidney".to_string(),
                        page: 546,
                        sentence: "The kidney excretes urine and lies behind the peritoneum.".to_string(),
                        proof: None,
                    },
                ],
            },
        );
        reply.source = Some("Stedman.txt".to_string());
        reply.notes.push(
            "no attested sentence compares `liver` and `kidney`; each side's attested definition or passages, not a definition of the difference"
                .to_string(),
        );

        let three = render_with_shape(&reply, "paragraph", Some(3));
        assert!(three.contains("On p590, Stedman.txt states for `liver`:"), "{three}");
        assert!(three.contains("On p546, Stedman.txt states for `kidney`:"), "{three}");
        assert!(three.contains("No single sentence in Stedman.txt directly compares `liver` and `kidney`"), "{three}");
        let body = three.split_once("\n\n").unwrap().1.trim();
        assert_eq!(body.split("\n\n").count(), 3, "{three}");

        let five = render_with_shape(&reply, "paragraph", Some(5));
        assert!(five.contains("requested 5 paragraphs; 3 grounded paragraph(s) emitted"), "{five}");

        let haiku = render_with_shape(&reply, "haiku", Some(2));
        assert!(haiku.contains("requested shape `2 haikus` was not applied"), "{haiku}");
    }

    fn definition(page: usize, sentence: &str) -> Definition {
        Definition {
            page,
            sentence: sentence.to_string(),
            subject: "refused".to_string(),
            object: "the question".to_string(),
        }
    }

    fn mention(page: usize, sentence: &str) -> Row {
        Row {
            label: "refused".to_string(),
            page,
            sentence: sentence.to_string(),
            proof: None,
        }
    }

    #[test]
    fn a_naming_sentence_gets_no_synthesized_definition_line() {
        let verdict = Verdict::Definition {
            term: "goroutine".to_string(),
            claims: vec![
                Definition {
                    page: 236,
                    sentence: "In Go, each concurrently executing activity is called a goroutine."
                        .to_string(),
                    subject: "goroutine".to_string(),
                    object: "go each concurrently executing activity".to_string(),
                },
                Definition {
                    page: 262,
                    sentence: "The main goroutine is responsible for de-duplicating items."
                        .to_string(),
                    subject: "goroutine".to_string(),
                    object: "responsible for de-duplicating items".to_string(),
                },
                Definition {
                    page: 237,
                    sentence: "When a program starts, its only goroutine is the one that calls the main function."
                        .to_string(),
                    subject: "program starts its only goroutine".to_string(),
                    object: "calls the main function".to_string(),
                },
            ],
            evidence: Vec::new(),
        };
        let rendered = format!("{verdict}");
        assert!(rendered.contains("p236"), "{rendered}");
        assert!(
            !rendered.contains("definition: goroutine = go each"),
            "naming sentence must not be re-dressed: {rendered}"
        );
        assert!(
            !rendered.contains("definition: goroutine = responsible"),
            "a property sentence about a subtype is not the definition: {rendered}"
        );
        assert!(
            !rendered.contains("definition: program starts"),
            "head-containing subject is not the term itself: {rendered}"
        );
    }

    #[test]
    fn a_supported_definition_keeps_its_mentions() {
        let mut reply = Reply::new(
            "what is refused",
            Verdict::Definition {
                term: "refused".to_string(),
                claims: vec![
                    definition(
                        7,
                        "refused means the question is outside the fragment and says why.",
                    ),
                    definition(8, "A clause without one is refused."),
                ],
                evidence: vec![
                    mention(7, "A clause without one is refused."),
                    mention(9, "Retain both fixes and refusals."),
                ],
            },
        );
        reply.support_profile = Some(SupportProfile::english());
        reply.retry_support();
        let Verdict::Definition {
            claims, evidence, ..
        } = &reply.verdict
        else {
            panic!("definition");
        };
        assert_eq!(claims.len(), 1);
        assert!(claims[0].sentence.starts_with("refused means"));
        assert!(
            !evidence.is_empty(),
            "the definition keeps the term's passages as evidence"
        );
    }

    #[test]
    fn an_unsupported_definition_keeps_its_mentions() {
        let mut reply = Reply::new(
            "what is refused",
            Verdict::Definition {
                term: "refused".to_string(),
                claims: vec![definition(8, "A clause without one is refused.")],
                evidence: vec![mention(8, "A clause without one is refused.")],
            },
        );
        reply.support_profile = Some(SupportProfile::english());
        reply.retry_support();
        let Verdict::Definition {
            claims, evidence, ..
        } = &reply.verdict
        else {
            panic!("definition");
        };
        assert_eq!(claims.len(), 1);
        assert_eq!(evidence.len(), 1);
    }

    #[test]
    fn a_supported_row_replaces_an_unsupported_alternative() {
        let mut reply = Reply::new(
            "who died",
            Verdict::Entities {
                plan: vec!["death".to_string()],
                rows: vec![
                    entity_row("e_neg", "Namri did not die."),
                    entity_row("e_pos", "Namri died."),
                ],
                both: None,
            },
        );
        reply.support_profile = Some(SupportProfile::english());
        reply.retry_support();
        let Verdict::Entities { rows, .. } = &reply.verdict else {
            panic!("entities");
        };
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "e_pos");
        assert!(!reply.retries.is_empty());
    }

    fn report_scope() -> Scope {
        Scope {
            start: 1,
            end: 2,
            label: "p1-2".to_string(),
        }
    }

    fn report_witness() -> Witness {
        Witness {
            kind: "role".to_string(),
            page: 3,
            sentence: "Alice opened the door.".to_string(),
            proof: "proof".to_string(),
            roles: vec![("agent".to_string(), "alice".to_string())],
            voice: "active".to_string(),
        }
    }

    #[test]
    fn the_outcome_contract_is_stable() {
        assert_eq!(Outcome::Answered.label(), "answered");
        assert_eq!(Outcome::Unknown.label(), "unknown");
        assert_eq!(Outcome::Refused.label(), "refused");
        assert_eq!(Outcome::Answered.exit_code(), 0);
        assert_eq!(Outcome::Unknown.exit_code(), 1);
        assert_eq!(Outcome::Refused.exit_code(), 1);
        assert_eq!(Outcome::Answered.reason_code(), "answered");
        assert_eq!(Outcome::Unknown.reason_code(), "no_attested_answer");
        assert_eq!(Outcome::Refused.reason_code(), "unsupported_request");
    }

    #[test]
    fn a_reply_is_built_and_projects_its_verdict() {
        let unknown = Reply::unknown("q?", "not attested")
            .at(report_scope())
            .with_support_profile(SupportProfile::default());
        assert_eq!(unknown.outcome(), Outcome::Unknown);
        assert_eq!(unknown.reason_code(), "no_attested_answer");
        assert_eq!(unknown.reason(), Some("not attested"));
        assert!(unknown.rows().is_empty());
        let refused = Reply::refused("q?", "outside the fragment");
        assert_eq!(refused.outcome(), Outcome::Refused);
        assert_eq!(refused.reason_code(), "unsupported_request");
        assert_eq!(refused.reason(), Some("outside the fragment"));
    }

    #[test]
    fn calculated_measured_count_and_threshold_are_projected() {
        let calculated = Reply::new(
            "q",
            Verdict::Calculated {
                expression: "3 + 4".to_string(),
                exact: "7".to_string(),
                proof: "p".to_string(),
            },
        );
        assert_eq!(calculated.calculated(), Some(("3 + 4", "7", "p")));
        assert_eq!(calculated.verdict.calculated(), Some(("3 + 4", "7", "p")));

        let measured = Reply::new(
            "q",
            Verdict::Measurement {
                subject: "shelf".to_string(),
                value: "5".to_string(),
                unit: "kg".to_string(),
                page: 2,
                sentence: "The shelf weighs 5 kg.".to_string(),
            },
        );
        assert_eq!(
            measured.measured(),
            Some(("5", "kg", 2, "The shelf weighs 5 kg."))
        );

        let count = Reply::new(
            "q",
            Verdict::Count {
                count: 3,
                value: Some(Value {
                    expression: "1 + 2".to_string(),
                    fraction: Fraction::new(3, 1),
                }),
                rows: Vec::new(),
            },
        );
        assert!(count.value().is_some());
        assert!(count.rows().is_empty());

        let threshold = Reply::new(
            "q",
            Verdict::Threshold {
                attested: 5,
                compare: Compare::Gt,
                limit: 3,
                rows: Vec::new(),
            },
        );
        assert_eq!(threshold.threshold(), Some((Compare::Gt, 3, 5)));
    }

    #[test]
    fn comparison_optimization_and_witness_rows_are_projected() {
        let comparison = Reply::new(
            "q",
            Verdict::Comparison {
                left: report_scope(),
                right: report_scope(),
                shared: 2,
                left_only: Vec::new(),
                right_only: Vec::new(),
            },
        );
        let (left, right, shared, same) = comparison.comparison().expect("comparison");
        assert_eq!((left, right), (&report_scope(), &report_scope()));
        assert_eq!(shared, 2);
        assert!(same);

        let optimized = Reply::new(
            "q",
            Verdict::Optimized(Optimization {
                sense: "maximize",
                objective_label: "profit".to_string(),
                objective_unit: None,
                objective: 10.0,
                values: Vec::new(),
                integer: false,
                robust: false,
                tolerance: 0.0,
                conversions: Vec::new(),
                certificate: String::new(),
                citations: Vec::new(),
            }),
        );
        assert!(optimized.optimized().is_some());
        assert!(optimized.verdict.optimized().is_some());

        let witness = Reply::new("q", Verdict::Witness(report_witness()));
        let rows = witness.rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].page, 3);
        assert_eq!(rows[0].quote, "Alice opened the door.");
    }

    #[test]
    fn the_verdict_contract_covers_answer_unknown_and_refused() {
        let unknown = Verdict::Unknown("missing".to_string());
        assert_eq!(unknown.status(), "unknown");
        assert!(unknown.is_unknown());
        assert_eq!(unknown.outcome(), Outcome::Unknown);
        assert_eq!(unknown.reason_code(), "no_attested_answer");

        let refused = Verdict::Refused("bad".to_string());
        assert_eq!(refused.status(), "refused");
        assert!(!refused.is_unknown());
        assert_eq!(refused.outcome(), Outcome::Refused);
        assert_eq!(refused.reason_code(), "unsupported_request");

        let calculated = Verdict::Calculated {
            expression: "1 + 1".to_string(),
            exact: "2".to_string(),
            proof: "p".to_string(),
        };
        assert_eq!(calculated.status(), "answer");
        assert!(!calculated.is_unknown());
        assert_eq!(calculated.outcome(), Outcome::Answered);
        assert_eq!(calculated.reason_code(), "answered");
        assert!(calculated.optimized().is_none());
        assert!(calculated.measured().is_none());
    }
}

#[cfg(test)]
mod generated_witness_headed {
    use super::*;

    // Generated by scripts/witness_gen.py — do not edit; regenerate.
    // Negated payload match: only variants outside `Verdict::Witness(_) | Verdict::Witnesses(_) | Verdict::Remark(_) | Verdict::Unknown(_) | Verdict::Refused(_)` hold.
    #[test]
    fn verdict_headed_matches_the_variants() {
        for (index, (value, want)) in [
            (
                Verdict::Witness(Witness {
                    kind: String::new(),
                    page: 0,
                    sentence: String::new(),
                    proof: String::new(),
                    roles: vec![],
                    voice: String::new(),
                }),
                false,
            ),
            (Verdict::Witnesses(vec![]), false),
            (Verdict::Unknown(String::new()), false),
            (Verdict::Refused(String::new()), false),
            (Verdict::Remark(String::new()), false),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(value.headed(), want, "case {index}");
        }
    }
    #[test]
    fn a_contradiction_note_is_contradicted() {
        let mut reply = Reply::new("q", Verdict::Remark("x".to_string()));
        reply
            .notes
            .push("contradicted: p1 asserts and p1 denies `the door is open`".to_string());
        assert!(reply.contradicted());
        assert_eq!(
            reply.contradictions(),
            vec!["p1 asserts and p1 denies `the door is open`".to_string()]
        );
    }
}
