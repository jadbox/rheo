//! S11 Uniform Inquiry: answers and disconnect receipts over admitted facts.
//!
//! The engine owns the logic; callers supply facts (from a document, a pack,
//! or a lexicon adapter) with spans. Nothing here names an entity: the same
//! code decides a similarity question from whatever kinds the facts admit.
//! A non-answer is a `Disconnect` — a closed kind naming exactly where the
//! reasoning stops — never a bare unknown or a plausible paragraph.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// One admitted `term is a kind` fact, with its source span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KindFact {
    pub term: String,
    pub kind: String,
    pub span: String,
}

impl KindFact {
    pub fn new(term: impl Into<String>, kind: impl Into<String>, span: impl Into<String>) -> Self {
        Self {
            term: term.into().trim().to_lowercase(),
            kind: kind.into().trim().to_lowercase(),
            span: span.into(),
        }
    }
}

/// Where an inquiry stops. Closed kinds: every non-proof is one of these,
/// with the spans that witness it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Disconnect {
    /// The query presupposes a shared property no admitted fact supplies.
    Presupposition {
        left: String,
        right: String,
        left_kinds: Vec<String>,
        right_kinds: Vec<String>,
        spans: Vec<String>,
    },
    /// A term has no admitted kind facts at all.
    UnboundTerm { term: String },
    /// The one premise that would settle the query (abduced, never assumed).
    MissingPremise { atom: String },
    /// No world survives; both spans of the killing pair.
    Contradiction { left: String, right: String },
    /// Survivors disagree under different declared assumptions.
    Divergence { detail: String },
    /// The inquiry exceeds its declared depth/world bound.
    OutOfBound { detail: String },
    /// A `should` question with no stated preference.
    NormativeGap { detail: String },
    /// A generation request with no candidate witness to verify.
    GenerationGap { detail: String },
    /// The proposition is attributed to a speaker; attribution is not
    /// assertion, so its truth is not demonstrated from the premises.
    AttributedOnly {
        speaker: String,
        proposition: String,
    },
}

impl Disconnect {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Presupposition { .. } => "presupposition",
            Self::UnboundTerm { .. } => "unbound_term",
            Self::MissingPremise { .. } => "missing_premise",
            Self::Contradiction { .. } => "contradiction",
            Self::Divergence { .. } => "divergence",
            Self::OutOfBound { .. } => "out_of_bound",
            Self::NormativeGap { .. } => "normative_gap",
            Self::GenerationGap { .. } => "generation_gap",
            Self::AttributedOnly { .. } => "attributed_only",
        }
    }

    /// The Data-register explanation: what was understood, where it stops.
    pub fn explain(&self) -> String {
        match self {
            Self::Presupposition { left, right, .. } => format!(
                "The question appears illogical: no admitted property is shared by {left} and {right}; little similarity between the two is demonstrated by the premises."
            ),
            Self::UnboundTerm { term } => format!(
                "I have no admitted kind for {term}, so no property of {term} can be demonstrated from the premises."
            ),
            Self::MissingPremise { atom } => {
                format!(
                    "The premises do not settle the question; the missing distinction is {atom}."
                )
            }
            Self::Contradiction { left, right } => {
                format!("No admitted world survives: {left} contradicts {right}.")
            }
            Self::Divergence { detail } => detail.clone(),
            Self::OutOfBound { detail } => detail.clone(),
            Self::NormativeGap { detail } => detail.clone(),
            Self::GenerationGap { detail } => detail.clone(),
            Self::AttributedOnly {
                speaker,
                proposition,
            } => format!(
                "\"{proposition}\" is attributed to {speaker}; attribution is not assertion, so its truth is not demonstrated from the premises."
            ),
        }
    }
}

/// The outcome of a similarity inquiry over admitted kind facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Similarity {
    /// Both terms are of the most specific common kind(s) within the bound.
    Shared {
        left: String,
        right: String,
        common: Vec<String>,
        spans: Vec<String>,
    },
    Disconnected(Disconnect),
}

impl Similarity {
    pub fn explain(&self) -> String {
        match self {
            Self::Shared {
                left,
                right,
                common,
                ..
            } => format!(
                "{left} and {right} share an admitted kind: {}.",
                common.join(", ")
            ),
            Self::Disconnected(disconnect) => disconnect.explain(),
        }
    }

    pub fn disconnect(&self) -> Option<&Disconnect> {
        match self {
            Self::Shared { .. } => None,
            Self::Disconnected(disconnect) => Some(disconnect),
        }
    }
}

fn ancestors(start: &str, edges: &BTreeMap<String, BTreeSet<String>>) -> BTreeMap<String, usize> {
    let mut distance = BTreeMap::new();
    let mut queue = VecDeque::new();
    distance.insert(start.to_string(), 0usize);
    queue.push_back(start.to_string());
    while let Some(node) = queue.pop_front() {
        let next = distance[&node] + 1;
        if let Some(parents) = edges.get(&node) {
            for parent in parents {
                if !distance.contains_key(parent) {
                    distance.insert(parent.clone(), next);
                    queue.push_back(parent.clone());
                }
            }
        }
    }
    distance
}

/// Decide whether two terms share an admitted kind. A common kind counts
/// when it lies deep in the hierarchy (depth from a root of at least 4 —
/// `animal` for raven/quokka), or when the sum of the two upward distances
/// to it is within the caller's `max_distance` bound (a supplied shared
/// property near both terms). Kinds reached only through the top of a
/// hierarchy (`whole`, `object`) are not a demonstrated similarity. Fact
/// order never changes the outcome.
pub fn common_kinds(
    left: &str,
    right: &str,
    facts: &[KindFact],
    max_distance: usize,
) -> Similarity {
    let left = left.trim().to_lowercase();
    let right = right.trim().to_lowercase();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut spans: BTreeMap<(String, String), String> = BTreeMap::new();
    for fact in facts {
        edges
            .entry(fact.term.clone())
            .or_default()
            .insert(fact.kind.clone());
        spans
            .entry((fact.term.clone(), fact.kind.clone()))
            .or_insert_with(|| fact.span.clone());
    }
    if !edges.contains_key(&left) {
        return Similarity::Disconnected(Disconnect::UnboundTerm { term: left });
    }
    if !edges.contains_key(&right) {
        return Similarity::Disconnected(Disconnect::UnboundTerm { term: right });
    }
    let from_left = ancestors(&left, &edges);
    let from_right = ancestors(&right, &edges);
    let mut best: Option<usize> = None;
    for (kind, dl) in &from_left {
        if let Some(dr) = from_right.get(kind) {
            let total = dl + dr;
            if best.is_none_or(|current| total < current) {
                best = Some(total);
            }
        }
    }
    // Depth from a root (a kind with no parents): a common kind deep in the
    // hierarchy is a demonstrated similarity however far the terms sit from
    // it (raven/quokka share `animal`); a common kind at the top (`whole`,
    // `object`) is not, however near. Depth >= 4 is the structural line.
    fn depth_from_root(
        node: &str,
        edges: &BTreeMap<String, BTreeSet<String>>,
        memo: &mut BTreeMap<String, usize>,
        visiting: &mut BTreeSet<String>,
    ) -> usize {
        if let Some(depth) = memo.get(node) {
            return *depth;
        }
        if !visiting.insert(node.to_string()) {
            return 0;
        }
        let depth = match edges.get(node) {
            Some(parents) if !parents.is_empty() => {
                1 + parents
                    .iter()
                    .map(|parent| depth_from_root(parent, edges, memo, visiting))
                    .max()
                    .unwrap_or(0)
            }
            _ => 0,
        };
        visiting.remove(node);
        memo.insert(node.to_string(), depth);
        depth
    }
    let mut depths: BTreeMap<String, usize> = BTreeMap::new();
    let mut visiting: BTreeSet<String> = BTreeSet::new();
    let deepest_common = from_left
        .keys()
        .filter(|kind| from_right.contains_key(*kind))
        .map(|kind| {
            (
                kind.clone(),
                depth_from_root(kind, &edges, &mut depths, &mut visiting),
            )
        })
        .max_by_key(|(_, depth)| *depth)
        .map(|(_, depth)| depth)
        .unwrap_or(0);
    let by_depth = deepest_common >= 4;
    let direct = |term: &str, edges: &BTreeMap<String, BTreeSet<String>>| -> Vec<String> {
        edges
            .get(term)
            .map(|parents| parents.iter().cloned().collect())
            .unwrap_or_default()
    };
    let edge_spans =
        |term: &str, kinds: &[String], spans: &BTreeMap<(String, String), String>| -> Vec<String> {
            let mut out: Vec<String> = kinds
                .iter()
                .filter_map(|kind| spans.get(&(term.to_string(), kind.clone())).cloned())
                .collect();
            out.sort();
            out.dedup();
            out
        };
    match best {
        Some(total) if by_depth || (total <= max_distance && total > 0) => {
            let mut common: Vec<String> = from_left
                .iter()
                .filter(|(kind, dl)| {
                    if by_depth {
                        depths.get(*kind) == Some(&deepest_common)
                    } else {
                        from_right.get(*kind).is_some_and(|dr| *dl + *dr == total)
                    }
                })
                .map(|(kind, _)| kind.clone())
                .collect();
            // Keep only the most specific: drop a kind that is a proper
            // ancestor of another kind at the same minimal distance.
            let ancestors_of: BTreeMap<String, BTreeSet<String>> = common
                .iter()
                .map(|kind| {
                    (
                        kind.clone(),
                        ancestors(kind, &edges).keys().cloned().collect(),
                    )
                })
                .collect();
            let snapshot = common.clone();
            common.retain(|kind| {
                !snapshot.iter().any(|other| {
                    other != kind
                        && ancestors_of
                            .get(other)
                            .is_some_and(|set| set.contains(kind))
                })
            });
            common.sort();
            let mut witness_spans = edge_spans(&left, &direct(&left, &edges), &spans);
            witness_spans.extend(edge_spans(&right, &direct(&right, &edges), &spans));
            witness_spans.sort();
            witness_spans.dedup();
            Similarity::Shared {
                left,
                right,
                common,
                spans: witness_spans,
            }
        }
        _ => {
            let left_kinds = direct(&left, &edges);
            let right_kinds = direct(&right, &edges);
            let mut witness_spans = edge_spans(&left, &left_kinds, &spans);
            witness_spans.extend(edge_spans(&right, &right_kinds, &spans));
            witness_spans.sort();
            witness_spans.dedup();
            Similarity::Disconnected(Disconnect::Presupposition {
                left,
                right,
                left_kinds,
                right_kinds,
                spans: witness_spans,
            })
        }
    }
}

fn strip_article(term: &str) -> String {
    let words: Vec<&str> = term.split_whitespace().collect();
    match words.first() {
        Some(word) if matches!(*word, "a" | "an" | "the") && words.len() > 1 => {
            words[1..].join(" ")
        }
        _ => term.to_string(),
    }
}

fn plausible_term(term: &str) -> bool {
    let words: Vec<&str> = term.split_whitespace().collect();
    !words.is_empty()
        && words.len() <= 4
        && words
            .iter()
            .all(|word| word.len() > 1 && word.chars().all(|c| c.is_ascii_alphabetic() || c == '-'))
}

/// A choice inquiry: a goal phrase and the candidate actions the question
/// itself offers. The binder recognises surface forms only; which actions
/// satisfy the goal is the pack's to prove, never the binder's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceQuestion {
    pub goal_phrase: String,
    pub options: Vec<String>,
}

/// Read "I want to <goal>. ... Should I <a> or <b>?" (any sentence order).
/// Quantities in other sentences (a distance, a price) are not read: form,
/// not magnitude.
pub fn parse_choice_question(text: &str) -> Option<ChoiceQuestion> {
    let lower = text.to_lowercase();
    let segments: Vec<&str> = lower
        .split(['.', '?'])
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect();
    let goal_phrase = segments.iter().find_map(|segment| {
        ["i want to ", "i need to ", "i have to ", "i must "]
            .iter()
            .find_map(|prefix| segment.split_once(prefix).map(|(_, rest)| rest))
            .map(str::trim)
            .filter(|phrase| {
                let words: Vec<&str> = phrase.split_whitespace().collect();
                !words.is_empty()
                    && words.len() <= 6
                    && words
                        .iter()
                        .all(|word| word.chars().all(|c| c.is_ascii_alphabetic() || c == '-'))
            })
    })?;
    let choice_segment = segments
        .iter()
        .find(|segment| segment.contains("should "))?;
    let after = choice_segment.split_once("should ")?.1.trim();
    let after = after
        .strip_prefix("i ")
        .or_else(|| after.strip_prefix("we "))
        .or_else(|| after.strip_prefix("you "))
        .unwrap_or(after)
        .trim()
        .trim_start_matches("use ");
    let (first, second) = after.split_once(" or ")?;
    let clean = |option: &str| {
        let option = option.trim().trim_start_matches("use ");
        let option = strip_article(option);
        plausible_term(&option).then_some(option)
    };
    Some(ChoiceQuestion {
        goal_phrase: goal_phrase.to_string(),
        options: vec![clean(first)?, clean(second)?],
    })
}

/// The outcome of a choice inquiry: the one admissible action, or the
/// disconnect that stops the proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChoiceOutcome {
    Admissible {
        goal: String,
        action: String,
        eliminated: Vec<(String, String)>,
    },
    Disconnected(Disconnect),
}

impl ChoiceOutcome {
    pub fn explain(&self) -> String {
        match self {
            Self::Admissible {
                goal,
                action,
                eliminated,
            } => {
                let mut text = format!(
                    "{action} is the only candidate that effects a precondition of {goal}."
                );
                for (option, reason) in eliminated {
                    text.push_str(&format!(" {option} does not: {reason}."));
                }
                text
            }
            Self::Disconnected(disconnect) => disconnect.explain(),
        }
    }

    pub fn disconnect(&self) -> Option<&Disconnect> {
        match self {
            Self::Admissible { .. } => None,
            Self::Disconnected(disconnect) => Some(disconnect),
        }
    }
}

/// Decide a choice inquiry against a pack. The pack is the authority: an
/// action is admissible exactly when the pack proves
/// admissible(action, goal) — a goal the pack does not bind is
/// unbound_term, several admissible actions are a divergence, and none
/// is the missing premise the abducer names.
pub fn admissible_choice(
    question: &ChoiceQuestion,
    pack: &crate::domain_pack::DomainPack,
) -> ChoiceOutcome {
    let goal = pack
        .resolve_symbol(&question.goal_phrase)
        .or_else(|| pack.resolve(&question.goal_phrase))
        .filter(|symbol| pack.derives("goal", &[symbol]));
    let Some(goal) = goal else {
        return ChoiceOutcome::Disconnected(Disconnect::UnboundTerm {
            term: question.goal_phrase.clone(),
        });
    };
    let mut admissible: Vec<String> = Vec::new();
    let mut eliminated: Vec<(String, String)> = Vec::new();
    for option in &question.options {
        let key = strip_article(option);
        if pack.derives("admissible", &[&key, &goal]) {
            admissible.push(key);
        } else {
            eliminated.push((
                key,
                format!("no admitted effect satisfies a precondition of {goal}"),
            ));
        }
    }
    match admissible.len() {
        1 => ChoiceOutcome::Admissible {
            goal,
            action: admissible.into_iter().next().expect("one"),
            eliminated,
        },
        0 => ChoiceOutcome::Disconnected(Disconnect::MissingPremise {
            atom: format!("effect(?a, ?c) with requires({goal}, ?c)"),
        }),
        _ => ChoiceOutcome::Disconnected(Disconnect::Divergence {
            detail: format!(
                "{} are all admissible for {goal}; the question states no criterion to choose among them.",
                admissible.join(" and ")
            ),
        }),
    }
}

/// One declared observer choice: a frame/pack (id + hash), an actor filter,
/// an objective — whatever assumption tuple the caller enumerates. The
/// span cites where the assumption is admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assumption {
    pub label: String,
    pub span: String,
}

/// Outcomes grouped by assumption: unconditional when every declared
/// assumption agrees, conditional rows when they do not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Indexed<T> {
    Unconditional(T),
    Conditional(Vec<(Assumption, T)>),
}

/// Group per-assumption outcomes. Input order never changes the result:
/// rows are sorted by assumption label and span, and duplicated
/// assumptions keep their first outcome in that order.
pub fn index_by_assumption<T: Clone + PartialEq>(rows: Vec<(Assumption, T)>) -> Option<Indexed<T>> {
    let mut rows = rows;
    rows.sort_by(|a, b| {
        a.0.label
            .cmp(&b.0.label)
            .then_with(|| a.0.span.cmp(&b.0.span))
    });
    rows.dedup_by(|next, kept| next.0.label == kept.0.label && next.0.span == kept.0.span);
    match rows.split_first() {
        None => None,
        Some(((_, first), rest)) if rest.iter().all(|(_, outcome)| outcome == first) => {
            Some(Indexed::Unconditional(first.clone()))
        }
        Some(_) => Some(Indexed::Conditional(rows)),
    }
}

/// A similarity inquiry evaluated under several declared frames at once:
/// each frame supplies its own kind facts. Agreement across frames is an
/// unconditional answer; disagreement is reported per frame, never picked.
pub fn similarity_indexed(
    left: &str,
    right: &str,
    frames: Vec<(Assumption, Vec<KindFact>)>,
    max_distance: usize,
) -> Option<Indexed<Similarity>> {
    let rows: Vec<(Assumption, Similarity)> = frames
        .into_iter()
        .map(|(assumption, facts)| (assumption, common_kinds(left, right, &facts, max_distance)))
        .collect();
    index_by_assumption(rows)
}

/// The one typed step a disconnect asks for (S11 clarification loop core):
/// exactly one premise, classified for the surface that renders it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextStep {
    Lookup(String),
    Probe(String),
    Question(String),
}

pub fn next_for(disconnect: &Disconnect) -> NextStep {
    match disconnect {
        Disconnect::MissingPremise { atom } => {
            NextStep::Question(format!("Supply the missing premise: {atom}"))
        }
        Disconnect::UnboundTerm { term } => {
            NextStep::Lookup(format!("an admitted kind for {term}"))
        }
        Disconnect::Presupposition { .. } => NextStep::Question(
            "State the intended shared property, or the sense in which the two are alike"
                .to_string(),
        ),
        Disconnect::Divergence { .. } => NextStep::Question(
            "State the criterion that chooses among the surviving assumptions".to_string(),
        ),
        Disconnect::Contradiction { .. } => NextStep::Probe(
            "Re-examine the two contradicting spans; one of them must be retracted or scoped"
                .to_string(),
        ),
        Disconnect::OutOfBound { detail } | Disconnect::NormativeGap { detail } => {
            NextStep::Question(detail.clone())
        }
        Disconnect::GenerationGap { detail } => NextStep::Question(detail.clone()),
        Disconnect::AttributedOnly { .. } => NextStep::Question(
            "State the proposition as an admitted fact, or supply a source that asserts it"
                .to_string(),
        ),
    }
}

/// One speech-attribution fact: `speaker` said `proposition` (display
/// text; `key` is its content-word key for matching questions to it).
/// Attribution is provenance, never assertion: the proposition does not
/// enter the facts as true.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeechFact {
    pub speaker: String,
    pub proposition: String,
    pub key: String,
    pub span: String,
}

/// The content-word key of a proposition: lowercase alphanumeric tokens in
/// order, auxiliaries dropped. `the door is locked` (stated) and
/// `is the door locked` (asked) share the key `the door locked`.
pub fn proposition_key(text: &str) -> String {
    const AUX: &[&str] = &[
        "is", "are", "was", "were", "be", "been", "being", "do", "does", "did", "has",
        "have", "had",
    ];
    // Light stemming: the CLI's autocorrect may stem a surface form
    // (`locked` -> `locke`) between premise and question; both sides of a
    // match pass through this key, so the stems converge either way.
    let stem = |token: &str| -> String {
        let mut token = token.to_string();
        for suffix in ["ing", "ed"] {
            if token.len() > 4 && token.ends_with(suffix) {
                token.truncate(token.len() - suffix.len());
                break;
            }
        }
        if token.len() > 4 && token.ends_with('s') {
            token.pop();
        }
        if token.len() > 3 && token.ends_with('e') {
            token.pop();
        }
        token
    };
    text.to_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty() && !AUX.contains(token))
        .map(stem)
        .collect::<Vec<_>>()
        .join(" ")
}

fn prompt_sentences(text: &str) -> Vec<String> {
    text.split_inclusive('.')
        .map(|sentence| sentence.trim().trim_end_matches('.').trim().to_string())
        .filter(|sentence| !sentence.is_empty())
        .collect()
}

const SPEECH_VERBS: &[&str] = &[
    "said", "says", "say", "wrote", "writes", "claimed", "claims", "stated", "states",
    "reported", "reports",
];

fn parse_speech_sentence(sentence: &str) -> Option<(String, String)> {
    let tokens: Vec<&str> = sentence.split_whitespace().collect();
    let verb_at = tokens.iter().position(|token| {
        SPEECH_VERBS.contains(
            &token
                .trim_matches(|ch: char| !ch.is_ascii_alphanumeric())
                .to_lowercase()
                .as_str(),
        )
    })?;
    if verb_at == 0 || verb_at > 3 {
        return None;
    }
    let speaker_tokens = &tokens[..verb_at];
    if !speaker_tokens
        .first()
        .is_some_and(|token| token.chars().next().is_some_and(|ch| ch.is_uppercase()))
    {
        return None;
    }
    if !speaker_tokens
        .iter()
        .all(|token| token.chars().all(|ch| ch.is_ascii_alphabetic() || ch == '.'))
    {
        return None;
    }
    let mut proposition_tokens = &tokens[verb_at + 1..];
    if proposition_tokens.first().is_some_and(|token| *token == "that") {
        proposition_tokens = &proposition_tokens[1..];
    }
    if proposition_tokens.is_empty() {
        return None;
    }
    Some((
        speaker_tokens.join(" "),
        proposition_tokens.join(" "),
    ))
}

/// Speech attributions stated in a prompt: ``Alice said the door is
/// locked.`` binds a `says` fact without asserting the proposition. A
/// nested attribution (`Bob said that Alice said …`) binds both layers.
pub fn parse_speech_attributions(text: &str) -> Vec<SpeechFact> {
    let mut out = Vec::new();
    for (index, sentence) in prompt_sentences(text).iter().enumerate() {
        if sentence.contains('?') {
            continue;
        }
        let Some((speaker, proposition)) = parse_speech_sentence(sentence) else {
            continue;
        };
        let span = format!("prompt:speech:{index}");
        out.push(SpeechFact {
            key: proposition_key(&proposition),
            proposition: proposition.clone(),
            speaker: speaker.clone(),
            span: span.clone(),
        });
        if let Some((inner_speaker, inner_proposition)) =
            parse_speech_sentence(&proposition)
        {
            out.push(SpeechFact {
                key: proposition_key(&inner_proposition),
                proposition: inner_proposition,
                speaker: inner_speaker,
                span,
            });
        }
    }
    out
}

/// Propositions a prompt asserts outright (their own declarative
/// sentences), as `(key, span)` — the asserted counterpart of attributed
/// content in the same prompt.
pub fn parse_asserted_propositions(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (index, sentence) in prompt_sentences(text).iter().enumerate() {
        if sentence.contains('?') || parse_speech_sentence(sentence).is_some() {
            continue;
        }
        let key = proposition_key(sentence);
        if !key.is_empty() {
            out.push((key, format!("prompt:assert:{index}")));
        }
    }
    out
}

/// A speech-attribution question: who said a proposition, or is an
/// attributed proposition thereby true?
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributionQuestion {
    WhoSaid { proposition: String, key: String },
    IsTrue { proposition: String, key: String },
}

/// `Who said (that) …?`, `Is it true that …?`, `Is the door locked?` —
/// the last interrogative sentence of the prompt, auxiliaries removed
/// into the proposition key.
/// Returns the value when `!(key.is_empty())`, or `None` otherwise.
pub fn parse_attribution_question(text: &str) -> Option<AttributionQuestion> {
    let end = text.rfind('?')?;
    let upto = &text[..end];
    let start = upto.rfind(['.', '?']).map_or(0, |at| at + 1);
    let question = upto[start..].trim();
    let lower = question.to_lowercase();
    let (kind, proposition) = if let Some(rest) = lower.strip_prefix("who said") {
        let rest = rest.trim().strip_prefix("that ").unwrap_or(rest.trim());
        // Slice the original by byte offset of the lowered match start.
        let at = question.to_lowercase().find(rest)?;
        (true, question[at..].trim().to_string())
    } else if let Some(rest) = lower.strip_prefix("is it true that") {
        let at = question.to_lowercase().find(rest)?;
        (false, question[at..].trim().to_string())
    } else if ["is ", "are ", "was ", "were "]
        .iter()
        .any(|aux| lower.starts_with(aux))
    {
        let aux_len = lower.split_whitespace().next()?.len();
        (false, question[aux_len..].trim().to_string())
    } else {
        return None;
    };
    let key = proposition_key(&proposition);
    if key.is_empty() {
        return None;
    }
    Some(if kind {
        AttributionQuestion::WhoSaid { proposition, key }
    } else {
        AttributionQuestion::IsTrue { proposition, key }
    })
}

/// The outcome of a speech-attribution inquiry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attribution {
    Said {
        speaker: String,
        proposition: String,
        spans: Vec<String>,
    },
    Asserted {
        proposition: String,
        spans: Vec<String>,
    },
    Disconnected(Disconnect),
}

impl Attribution {
    pub fn explain(&self) -> String {
        match self {
            Self::Said {
                speaker,
                proposition,
                ..
            } => format!("{speaker} said \"{proposition}\"."),
            Self::Asserted { proposition, .. } => {
                format!("\"{proposition}\" is asserted in the premises.")
            }
            Self::Disconnected(disconnect) => disconnect.explain(),
        }
    }

    pub fn disconnect(&self) -> Option<&Disconnect> {
        match self {
            Self::Disconnected(disconnect) => Some(disconnect),
            _ => None,
        }
    }
}

/// Decide an attribution question from attributed and asserted
/// propositions. Attribution never asserts: `IsTrue` over merely-attributed
/// content disconnects as `attributed_only`, naming the speaker.
pub fn attribution_answer(
    question: &AttributionQuestion,
    attributed: &[SpeechFact],
    asserted: &[(String, String)],
) -> Attribution {
    let (proposition, key) = match question {
        AttributionQuestion::WhoSaid { proposition, key } => (proposition, key),
        AttributionQuestion::IsTrue { proposition, key } => (proposition, key),
    };
    match question {
        AttributionQuestion::WhoSaid { .. } => {
            let hits: Vec<&SpeechFact> = attributed
                .iter()
                .filter(|fact| &fact.key == key)
                .collect();
            match hits.first() {
                Some(first) => Attribution::Said {
                    speaker: first.speaker.clone(),
                    proposition: first.proposition.clone(),
                    spans: hits.iter().map(|fact| fact.span.clone()).collect(),
                },
                None => Attribution::Disconnected(Disconnect::MissingPremise {
                    atom: format!("says(someone, \"{proposition}\")"),
                }),
            }
        }
        AttributionQuestion::IsTrue { .. } => {
            if let Some((_, span)) = asserted.iter().find(|(k, _)| k == key) {
                return Attribution::Asserted {
                    proposition: proposition.clone(),
                    spans: vec![span.clone()],
                };
            }
            match attributed.iter().find(|fact| &fact.key == key) {
                Some(fact) => Attribution::Disconnected(Disconnect::AttributedOnly {
                    speaker: fact.speaker.clone(),
                    proposition: proposition.clone(),
                }),
                None => Attribution::Disconnected(Disconnect::MissingPremise {
                    atom: proposition.clone(),
                }),
            }
        }
    }
}

/// A finite assignment problem: entities onto slots, premise facts, and
/// constraint atoms a surviving assignment must prove under the pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignmentProblem {
    pub entities: Vec<String>,
    pub slots: Vec<String>,
    pub premises: Vec<(String, Vec<String>)>,
    pub constraints: Vec<(String, Vec<String>)>,
}

/// One surviving assignment: entity -> slot.
pub type Assignment = std::collections::BTreeMap<String, String>;

fn fact_line(pred: &str, args: &[String], span: &str) -> String {
    let render = |arg: &str| -> String {
        if !arg.is_empty() && arg.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            arg.to_string()
        } else {
            format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
        }
    };
    let args = args
        .iter()
        .map(|arg| render(arg))
        .collect::<Vec<_>>()
        .join(", ");
    format!("fact @src(\"{span}\") {pred}({args}).")
}

fn assignment_knowledge(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
    assignment: &Assignment,
) -> Result<crate::Knowledge, Disconnect> {
    let mut text = pack.body.clone();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    for (pred, args) in &problem.premises {
        text.push_str(&fact_line(pred, args, "inquiry:premise"));
        text.push('\n');
    }
    for (entity, slot) in assignment {
        text.push_str(&fact_line(
            "position_of",
            &[entity.clone(), slot.clone()],
            "inquiry:assignment",
        ));
        text.push('\n');
    }
    let program = crate::parse_program(&text).map_err(|error| Disconnect::OutOfBound {
        detail: format!("assignment program does not parse: {error:?}"),
    })?;
    crate::evaluate(&program).map_err(|error| Disconnect::OutOfBound {
        detail: format!("assignment evaluation failed: {error:?}"),
    })
}

/// Every assignment of entities to slots (a bijection) whose knowledge
/// proves all constraints under the pack. Enumeration is host-side and
/// bounded: more than 7 entities, or an entity/slot count mismatch, is an
/// out-of-bound disconnect, never a truncated search.
pub fn assignments(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
) -> Result<Vec<Assignment>, Disconnect> {
    if problem.entities.len() != problem.slots.len() {
        return Err(Disconnect::OutOfBound {
            detail: format!(
                "{} entities cannot biject onto {} slots",
                problem.entities.len(),
                problem.slots.len()
            ),
        });
    }
    if problem.entities.len() > 7 {
        return Err(Disconnect::OutOfBound {
            detail: format!(
                "{} entities exceed the assignment bound of 7",
                problem.entities.len()
            ),
        });
    }
    fn permutations(items: &[String]) -> Vec<Vec<String>> {
        if items.len() <= 1 {
            return vec![items.to_vec()];
        }
        let mut out = Vec::new();
        for (index, head) in items.iter().enumerate() {
            let mut rest: Vec<String> = items.to_vec();
            rest.remove(index);
            for mut tail in permutations(&rest) {
                let mut row = vec![head.clone()];
                row.append(&mut tail);
                out.push(row);
            }
        }
        out
    }
    let mut survivors = Vec::new();
    for slots in permutations(&problem.slots) {
        let assignment: Assignment = problem.entities.iter().cloned().zip(slots).collect();
        let knowledge = assignment_knowledge(problem, pack, &assignment)?;
        let satisfied = problem.constraints.iter().all(|(pred, args)| {
            matches!(
                knowledge.answer(&crate::GroundAtom::new(pred.clone(), args.clone())),
                crate::Answer::Proven { .. }
            )
        });
        if satisfied {
            survivors.push(assignment);
        }
    }
    Ok(survivors)
}

/// The answers a query takes across every surviving assignment: the
/// intersection projection. No survivors is a missing-premise disconnect
/// naming the constraints no world can jointly prove.
pub fn projected_answers(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
    query: &str,
) -> Result<std::collections::BTreeSet<String>, Disconnect> {
    let survivors = assignments(problem, pack)?;
    if survivors.is_empty() {
        return Err(Disconnect::MissingPremise {
            atom: "a world proving every constraint jointly".into(),
        });
    }
    let atom = crate::parse_atom(query).map_err(|error| Disconnect::OutOfBound {
        detail: format!("query does not parse: {error:?}"),
    })?;
    let variable = atom
        .args
        .iter()
        .find_map(|arg| match arg {
            crate::Term::Var(name) => Some(name.clone()),
            _ => None,
        })
        .ok_or_else(|| Disconnect::OutOfBound {
            detail: "query has no variable to project".into(),
        })?;
    let mut answers = std::collections::BTreeSet::new();
    for (index, assignment) in survivors.iter().enumerate() {
        let knowledge = assignment_knowledge(problem, pack, assignment)?;
        let _ = index;
        for matched in knowledge
            .query(&atom)
            .map_err(|error| Disconnect::OutOfBound {
                detail: format!("query evaluation failed: {error:?}"),
            })?
        {
            if let Some(value) = matched.binding.get(&variable) {
                answers.insert(value.clone());
            }
        }
    }
    Ok(answers)
}

/// The measure of a ground query over the surviving worlds: exact
/// `(favourable, total)` counts, never a floating probability. A world is
/// favourable when its own knowledge proves the query, so conditional
/// measures (worlds ∩ evidence) are the same projection over a filtered
/// survivor set. The host owns the arithmetic; the engine owns each world.
pub fn measure_assignments(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
    query: &str,
) -> Result<(usize, usize), Disconnect> {
    let (pred, args) = ground_query(query, "measure")?;
    let survivors = assignments(problem, pack)?;
    let mut favourable = 0usize;
    for assignment in &survivors {
        let knowledge = assignment_knowledge(problem, pack, assignment)?;
        if matches!(
            knowledge.answer(&crate::GroundAtom::new(pred.clone(), args.clone())),
            crate::Answer::Proven { .. }
        ) {
            favourable += 1;
        }
    }
    Ok((favourable, survivors.len()))
}

fn ground_query(query: &str, label: &str) -> Result<(String, Vec<String>), Disconnect> {
    let atom = crate::parse_atom(query).map_err(|error| Disconnect::OutOfBound {
        detail: format!("query does not parse: {error:?}"),
    })?;
    if atom.negated || atom.args.iter().any(|arg| arg.is_var()) {
        return Err(Disconnect::OutOfBound {
            detail: format!("{label} query must be a positive ground atom"),
        });
    }
    Ok((
        atom.pred,
        atom.args.iter().map(|arg| arg.name().to_string()).collect(),
    ))
}

/// Entailment over one world: the pack's rules plus the problem's premise
/// facts, and whether the closure proves the (positive, ground) query.
/// This is the Entail projection of the inquiry law — story-logic
/// deductions are pack rules over premise facts, never a second prover.
/// A fallacious argument (affirming the consequent) is simply not proven:
/// no rule fires, so the answer flips with the premises, not with a label.
pub fn entails(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
    query: &str,
) -> Result<bool, Disconnect> {
    let (pred, args) = ground_query(query, "entailment")?;
    let knowledge = assignment_knowledge(problem, pack, &Assignment::new())?;
    Ok(matches!(
        knowledge.answer(&crate::GroundAtom::new(pred, args)),
        crate::Answer::Proven { .. }
    ))
}

/// Conditional measure: worlds ∩ evidence. The evidence atoms are a
/// disjunction of observations (a goat behind the opened door is
/// `position_of(goat_a, d3)` or `position_of(goat_b, d3)` — the goats are
/// indistinguishable to the observer); an empty evidence list is no
/// filter. Returns exact `(favourable, filtered_total)` counts over the
/// surviving worlds that pass the filter. Which worlds the actor can see
/// is the caller's declared filter, never engine intuition.
pub fn measure_filtered(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
    evidence: &[&str],
    query: &str,
) -> Result<(usize, usize), Disconnect> {
    let (pred, args) = ground_query(query, "measure")?;
    let mut evidence_atoms: Vec<(String, Vec<String>)> = Vec::new();
    for observation in evidence {
        evidence_atoms.push(ground_query(observation, "evidence")?);
    }
    let survivors = assignments(problem, pack)?;
    let mut favourable = 0usize;
    let mut filtered = 0usize;
    for assignment in &survivors {
        let knowledge = assignment_knowledge(problem, pack, assignment)?;
        let passes = evidence_atoms.is_empty()
            || evidence_atoms.iter().any(|(epred, eargs)| {
                matches!(
                    knowledge.answer(&crate::GroundAtom::new(epred.clone(), eargs.clone())),
                    crate::Answer::Proven { .. }
                )
            });
        if !passes {
            continue;
        }
        filtered += 1;
        if matches!(
            knowledge.answer(&crate::GroundAtom::new(pred.clone(), args.clone())),
            crate::Answer::Proven { .. }
        ) {
            favourable += 1;
        }
    }
    Ok((favourable, filtered))
}

/// A `should` under uncertainty is decided only by a stated preference:
/// the pack derives `chosen(actor, option)` exactly when a `prefers`
/// premise names the option. No preference premise is a normative gap
/// (the one typed Next asks for the value premise); several preferred
/// options diverge. The engine never smuggles a risk preference or a
/// moral rule of its own.
pub fn normative_choice(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
    actor: &str,
    options: &[&str],
) -> Result<String, Disconnect> {
    if !crate::block::identifier(actor)
        || options
            .iter()
            .any(|option| !crate::block::identifier(option))
    {
        return Err(Disconnect::OutOfBound {
            detail: "normative actor and options must be plain identifiers".into(),
        });
    }
    let mut chosen: Vec<String> = Vec::new();
    for option in options {
        if entails(problem, pack, &format!("chosen({actor}, {option})"))? {
            chosen.push(option.to_string());
        }
    }
    match chosen.len() {
        1 => Ok(chosen.into_iter().next().expect("one chosen")),
        0 => Err(Disconnect::NormativeGap {
            detail: format!(
                "no stated preference of {actor} among {}; a should under uncertainty needs a value premise",
                options.join(", ")
            ),
        }),
        _ => Err(Disconnect::Divergence {
            detail: format!(
                "{actor} prefers several options ({}); the premises state no criterion to choose among them",
                chosen.join(", ")
            ),
        }),
    }
}

/// Declared constraints for a linguistic witness check: data the caller
/// supplies (a pack), never engine intuition about good sentences.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WitnessConstraints {
    pub forbidden: Vec<String>,
    pub required: Vec<String>,
    pub no_letter: Option<char>,
    pub starts_with: Option<char>,
    pub max_words: Option<usize>,
}

/// The outcome of a witness check: the candidate proven word by word, or
/// the disconnect naming the exact word and constraint that stop it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WitnessOutcome {
    Proven { words: Vec<String> },
    Disconnected(Disconnect),
}

impl WitnessOutcome {
    pub fn explain(&self) -> String {
        match self {
            Self::Proven { words } => format!(
                "witness proven word by word: {} ({} words satisfy every declared constraint)",
                words.join(" "),
                words.len()
            ),
            Self::Disconnected(disconnect) => disconnect.explain(),
        }
    }

    pub fn disconnect(&self) -> Option<&Disconnect> {
        match self {
            Self::Proven { .. } => None,
            Self::Disconnected(disconnect) => Some(disconnect),
        }
    }
}

fn witness_words(sentence: &str) -> Vec<String> {
    sentence
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '\'')
                .to_lowercase()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// The witness-check projection (S12 linguistic): a candidate sentence is
/// proven or refused word by word against the declared constraints —
/// forbidden words, a banned letter, an initial-letter law, a length
/// bound, required words. Generation stays outside the answer path: no
/// candidate sentence is a `generation_gap`, counted in the denominator
/// like every other non-proof. A violated word constraint contradicts the
/// declaration at that word's position; a missing required word is the
/// missing premise, named.
pub fn check_witness(sentence: Option<&str>, constraints: &WitnessConstraints) -> WitnessOutcome {
    let Some(sentence) = sentence else {
        return WitnessOutcome::Disconnected(Disconnect::GenerationGap {
            detail: "no candidate sentence was supplied to check; write one and it will be checked word by word".to_string(),
        });
    };
    let words = witness_words(sentence);
    if words.is_empty() {
        return WitnessOutcome::Disconnected(Disconnect::GenerationGap {
            detail: "the candidate sentence is empty; there is no witness to check".to_string(),
        });
    }
    let refused = |position: usize, word: &str, constraint: String| {
        WitnessOutcome::Disconnected(Disconnect::Contradiction {
            left: format!("word {position} `{word}`"),
            right: constraint,
        })
    };
    for (index, word) in words.iter().enumerate() {
        let position = index + 1;
        if constraints
            .forbidden
            .iter()
            .any(|banned| banned.eq_ignore_ascii_case(word))
        {
            return refused(position, word, format!("forbidden({word})"));
        }
        if let Some(letter) = constraints.no_letter
            && word.contains(letter)
        {
            return refused(position, word, format!("no_letter({letter})"));
        }
        if let Some(letter) = constraints.starts_with
            && !word.starts_with(letter)
        {
            return refused(position, word, format!("starts_with({letter})"));
        }
    }
    if let Some(max_words) = constraints.max_words
        && words.len() > max_words
    {
        return WitnessOutcome::Disconnected(Disconnect::OutOfBound {
            detail: format!(
                "{} words exceed the declared bound of {max_words}",
                words.len()
            ),
        });
    }
    for required in &constraints.required {
        if !words.iter().any(|word| word.eq_ignore_ascii_case(required)) {
            return WitnessOutcome::Disconnected(Disconnect::MissingPremise {
                atom: format!("required_word({required})"),
            });
        }
    }
    WitnessOutcome::Proven { words }
}

fn exact_positive(text: &str, what: &str) -> Result<rheo_math::Exact, Disconnect> {
    let value = rheo_math::exact::parse(text).map_err(|error| Disconnect::OutOfBound {
        detail: format!("{what} `{text}` is not an exact number: {error}"),
    })?;
    if value <= rheo_math::Exact::from_integer(0.into()) {
        return Err(Disconnect::OutOfBound {
            detail: format!("{what} must be positive, got `{text}`"),
        });
    }
    Ok(value)
}

/// The exact average speed over legs `(distance, speed)`: total distance
/// over total time, in exact rationals. The arithmetic mean of speeds is
/// the average only when the legs take equal time — equal-distance legs
/// measure the harmonic mean instead, and the misconception is stating
/// one premise (the speeds) while silently assuming the other (the times).
pub fn average_speed(legs: &[(&str, &str)]) -> Result<String, Disconnect> {
    if legs.is_empty() {
        return Err(Disconnect::OutOfBound {
            detail: "an average speed needs at least one leg".into(),
        });
    }
    let mut distance = rheo_math::Exact::from_integer(0.into());
    let mut time = rheo_math::Exact::from_integer(0.into());
    for (index, (leg_distance, leg_speed)) in legs.iter().enumerate() {
        let d = exact_positive(leg_distance, &format!("leg {} distance", index + 1))?;
        let v = exact_positive(leg_speed, &format!("leg {} speed", index + 1))?;
        distance += d.clone();
        time += d / v;
    }
    Ok(rheo_math::exact::format_exact(&(distance / time)))
}

/// The return speed a target round-trip average demands, exactly.
/// `None` is the proven impossibility: the outbound leg already consumed
/// the whole time budget, so no finite return speed reaches the target
/// average (the return would have to be instantaneous, or faster than
/// time). A misconception answered with a number is a wrong answer here.
pub fn required_return_speed(
    distance: &str,
    speed_out: &str,
    target_average: &str,
) -> Result<Option<String>, Disconnect> {
    let d = exact_positive(distance, "distance")?;
    let v_out = exact_positive(speed_out, "outbound speed")?;
    let target = exact_positive(target_average, "target average speed")?;
    let zero = rheo_math::Exact::from_integer(0.into());
    let total_time = d.clone() * rheo_math::Exact::from_integer(2.into()) / target;
    let time_back = total_time - d.clone() / v_out;
    if time_back <= zero {
        return Ok(None);
    }
    Ok(Some(rheo_math::exact::format_exact(&(d / time_back))))
}

/// The answers a variable query takes in one premise world: the pack's
/// rules plus the premise facts, projected on the query's variable. This
/// is the Entail projection with a variable — relational counting (the
/// distinct sisters of Mary) is distinct answers, never a guessed count.
pub fn deduction_answers(
    problem: &AssignmentProblem,
    pack: &crate::domain_pack::DomainPack,
    query: &str,
) -> Result<std::collections::BTreeSet<String>, Disconnect> {
    let atom = crate::parse_atom(query).map_err(|error| Disconnect::OutOfBound {
        detail: format!("query does not parse: {error:?}"),
    })?;
    if atom.negated {
        return Err(Disconnect::OutOfBound {
            detail: "answer query must be positive".into(),
        });
    }
    let variable = atom
        .args
        .iter()
        .find_map(|arg| match arg {
            crate::Term::Var(name) => Some(name.clone()),
            _ => None,
        })
        .ok_or_else(|| Disconnect::OutOfBound {
            detail: "answer query has no variable to project (use entails for a ground query)"
                .into(),
        })?;
    let knowledge = assignment_knowledge(problem, pack, &Assignment::new())?;
    let mut answers = std::collections::BTreeSet::new();
    for matched in knowledge
        .query(&atom)
        .map_err(|error| Disconnect::OutOfBound {
            detail: format!("query evaluation failed: {error:?}"),
        })?
    {
        if let Some(value) = matched.binding.get(&variable) {
            answers.insert(value.clone());
        }
    }
    Ok(answers)
}

/// Declarative kind assertions in a prompt ("A quokka is an animal") as
/// cited facts: the clarification answer re-entering as a session span.
/// Interrogative segments are never assertions. This is the re-entry seam
/// of the clarification loop: the caller's answer becomes one `KindFact`
/// with its prompt span, at session tier, never lexicon truth.
pub fn parse_kind_assertions(text: &str) -> Vec<KindFact> {
    let mut out = Vec::new();
    for segment in text.split(['.', '?', '!']).map(str::trim) {
        if segment.is_empty() {
            continue;
        }
        let lower = segment.to_lowercase();
        if lower.starts_with("why ")
            || lower.starts_with("how ")
            || lower.starts_with("what ")
            || lower.starts_with("who ")
        {
            continue;
        }
        for article in [" is a ", " is an ", " is the "] {
            if let Some((term, kind)) = lower.split_once(article) {
                let term = strip_article(term.trim());
                let kind = kind.trim();
                if plausible_term(&term) && plausible_term(kind) {
                    out.push(KindFact::new(
                        term,
                        kind.to_string(),
                        format!("session:prompt:{segment}"),
                    ));
                }
                break;
            }
        }
    }
    out
}

/// Read an essence request ("Summarize whitepaper", "Essence of X",
/// "Brief me on X", "Tell me about X", "Explain X", "What is X?") into the
/// target phrase the reader resolves. Surface form only: whether the
/// phrase names a document is the caller's resolution, and an unresolved
/// phrase falls through to the ordinary question routes.
pub fn parse_essence_question(text: &str) -> Option<String> {
    let lower = text.trim().trim_end_matches('?').trim().to_lowercase();
    for prefix in [
        "what is the essence of ",
        "summarize ",
        "summarise ",
        "brief me on ",
        "tell me about ",
        "essence of ",
        "explain ",
        "what is ",
    ] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let rest = rest.trim().trim_end_matches(['.', '?']);
            if !rest.is_empty() && rest.chars().count() <= 80 {
                return Some(rest.to_string());
            }
        }
    }
    None
}

/// One option's admitted capability for a goal verb, with the lexicon span
/// that admits it. Distance is the gloss-purpose distance the lexicon
/// adapter measured; the engine chooses, the adapter only reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Affordance {
    pub option: String,
    pub verb: String,
    pub distance: u8,
    pub context: usize,
    pub span: String,
}

/// Decide a tool choice from admitted affordances: the unique option at
/// the smallest distance wins, a tie is a divergence, and no affordance
/// for any option is the named missing premise.
pub fn choose_by_affordance(
    goal: &str,
    options: &[String],
    affordances: &[Affordance],
) -> ChoiceOutcome {
    let mut best_for: std::collections::BTreeMap<String, &Affordance> =
        std::collections::BTreeMap::new();
    for affordance in affordances {
        let slot = best_for
            .entry(affordance.option.clone())
            .or_insert(affordance);
        if affordance.distance < slot.distance {
            *slot = affordance;
        }
    }
    let best_key = best_for
        .values()
        .map(|a| (a.distance, std::cmp::Reverse(a.context)))
        .min();
    let Some(best_key) = best_key else {
        return ChoiceOutcome::Disconnected(Disconnect::MissingPremise {
            atom: format!("affords(?tool, {goal})"),
        });
    };
    let min_distance = best_key.0;
    let winners: Vec<String> = options
        .iter()
        .filter(|option| {
            best_for
                .get(*option)
                .is_some_and(|a| (a.distance, std::cmp::Reverse(a.context)) == best_key)
        })
        .cloned()
        .collect();
    if winners.len() > 1 {
        return ChoiceOutcome::Disconnected(Disconnect::Divergence {
            detail: format!(
                "{} tie for {goal} at distance {min_distance}; the question states no criterion to choose among them.",
                winners.join(" and ")
            ),
        });
    }
    let action = winners.into_iter().next().expect("one winner");
    let eliminated: Vec<(String, String)> = options
        .iter()
        .filter(|option| *option != &action)
        .map(|option| {
            let reason = match best_for.get(option) {
                Some(a) => format!("affords {} only at distance {}", a.verb, a.distance),
                None => format!("no admitted purpose for {goal}"),
            };
            (option.clone(), reason)
        })
        .collect();
    ChoiceOutcome::Admissible {
        goal: goal.to_string(),
        action,
        eliminated,
    }
}

/// A bound circle-arrangement question: the assignment problem its
/// premises state, plus the projection atom the final question asks.
/// Binder surface only — which assignments survive is the pack's to prove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircleQuestion {
    pub problem: AssignmentProblem,
    pub query_pred: String,
    pub query_entity: String,
}

/// Read "A is on B's immediate left. … Who is on A's immediate right?"
/// sentences into an assignment problem over generated cycle slots. The
/// slot cycle is the declared circle frame (an assumption of the binder,
/// cited as such); entity order is first appearance.
pub fn parse_circle_question(text: &str) -> Option<CircleQuestion> {
    let lower = text.to_lowercase();
    let segments: Vec<&str> = lower
        .split(['.', '?'])
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect();
    let mut entities: Vec<String> = Vec::new();
    let mut constraints: Vec<(String, Vec<String>)> = Vec::new();
    let mut query: Option<(String, String)> = None;
    for segment in &segments {
        if let Some(rest) = segment.strip_prefix("who is on ") {
            let (entity, side) = rest.split_once("'s immediate ")?;
            let pred = match side.trim() {
                "left" => "immediate_left_of",
                "right" => "immediate_right_of",
                _ => return None,
            };
            let entity = entity.trim().to_string();
            if !plausible_term(&entity) {
                return None;
            }
            query = Some((pred.into(), entity));
            continue;
        }
        let Some((left, right)) = segment.split_once(" is on ") else {
            continue;
        };
        let Some((right_name, side)) = right.split_once("'s immediate ") else {
            continue;
        };
        let pred = match side.trim() {
            "left" => "immediate_left_of",
            "right" => "immediate_right_of",
            _ => continue,
        };
        let (left, right_name) = (left.trim(), right_name.trim());
        if !plausible_term(left) || !plausible_term(right_name) {
            continue;
        }
        for name in [left, right_name] {
            if !entities.iter().any(|e| e == name) {
                entities.push(name.to_string());
            }
        }
        constraints.push((pred.into(), vec![left.into(), right_name.into()]));
    }
    let (query_pred, query_entity) = query?;
    if entities.len() < 3 || constraints.is_empty() || !entities.contains(&query_entity) {
        return None;
    }
    let slots: Vec<String> = (0..entities.len()).map(|i| format!("s{i}")).collect();
    let premises: Vec<(String, Vec<String>)> = slots
        .iter()
        .enumerate()
        .map(|(i, slot)| {
            (
                "succ".into(),
                vec![slot.clone(), slots[(i + 1) % slots.len()].clone()],
            )
        })
        .collect();
    Some(CircleQuestion {
        problem: AssignmentProblem {
            entities,
            slots,
            premises,
            constraints,
        },
        query_pred,
        query_entity,
    })
}

/// A bound river-crossing question: the pack variant is the only thing the
/// binder decides (separate compartments change the plan's depth, and the
/// pack — not the binder — owns the dangers and actions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiverQuestion {
    pub compartments: bool,
}

/// Read a farmer/river crossing question. Requires the river, the farmer,
/// and the wolf/goat/cabbage trio in the text; a compartments phrase selects
/// the compartments pack.
/// Returns the value when `!(!lower.contains("river") || !lower.contains("farmer")) && !(!asks)`, or `None` otherwise.
pub fn parse_river_question(text: &str) -> Option<RiverQuestion> {
    let lower = text.to_lowercase();
    if !lower.contains("river") || !lower.contains("farmer") {
        return None;
    }
    if !["wolf", "goat", "cabbage"]
        .iter()
        .all(|item| lower.contains(item))
    {
        return None;
    }
    let asks = lower.contains("how can")
        || lower.contains("how does")
        || lower.contains("how do")
        || lower.contains("bring")
        || lower.contains("cross");
    if !asks {
        return None;
    }
    Some(RiverQuestion {
        compartments: lower.contains("separate compartments")
            || lower.contains("secure compartments"),
    })
}

/// Read a similarity question into its two terms. Recognised surface forms
/// only; anything else is None and another route may read it.
pub fn parse_similarity_question(question: &str) -> Option<(String, String)> {
    let text = question.trim().trim_end_matches('?').trim().to_lowercase();
    let text = text.rsplit(". ").next().unwrap_or(&text).trim();
    let pair = |left: &str, right: &str| -> Option<(String, String)> {
        let left = strip_article(left.trim());
        let right = strip_article(right.trim());
        (plausible_term(&left) && plausible_term(&right)).then_some((left, right))
    };
    if let Some(rest) = text
        .strip_prefix("why is ")
        .or_else(|| text.strip_prefix("how is "))
    {
        if let Some((left, right)) = rest.split_once(" similar to ") {
            return pair(left, right);
        }
        if let Some((left, right)) = rest.split_once(" like ") {
            return pair(left, right);
        }
        return None;
    }
    if let Some(rest) = text
        .strip_prefix("why are ")
        .or_else(|| text.strip_prefix("how are "))
    {
        let (left, right) = rest.split_once(" and ")?;
        let right = right
            .strip_suffix(" alike")
            .or_else(|| right.strip_suffix(" similar"))
            .unwrap_or(right);
        return pair(left, right);
    }
    if let Some(rest) = text.strip_prefix("what do ") {
        let (left, right) = rest.split_once(" and ")?;
        let right = right.strip_suffix(" have in common").unwrap_or(right);
        return pair(left, right);
    }
    if let Some(rest) = text.strip_prefix("what is the similarity between ") {
        let (left, right) = rest.split_once(" and ")?;
        return pair(left, right);
    }
    None
}

/// S12.6 — code is the same finite-world law. A candidate realization is a
/// world; discharged obligations, a restoring LGG, and oracles are its
/// filters; `Catalog::optimal_plans` searches the worlds and `Plan::verify`
/// checks the survivor. Inquiry only asks: a survivor is returned only when
/// the existing verdict owner also passes (`Synthesis::certified` for the
/// e-graph site, the census receipt's own gates for a compaction cluster,
/// each component's derived/template realization for generation). Nothing
/// here emits source and nothing here is a second optimizer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeOutcome {
    Plan {
        plan: crate::plan::Plan,
        receipt: String,
    },
    Disconnected(Disconnect),
}

impl CodeOutcome {
    pub fn explain(&self) -> String {
        match self {
            Self::Plan { receipt, .. } => receipt.clone(),
            Self::Disconnected(disconnect) => disconnect.explain(),
        }
    }

    pub fn disconnect(&self) -> Option<&Disconnect> {
        match self {
            Self::Plan { .. } => None,
            Self::Disconnected(disconnect) => Some(disconnect),
        }
    }
}

fn code_action(
    name: &str,
    requires: &[String],
    creates: &[String],
    cost: f64,
    span: &str,
) -> crate::plan::ActionDef {
    crate::plan::ActionDef {
        name: name.to_string(),
        command: name.to_string(),
        requires: requires.iter().cloned().collect(),
        creates: creates.iter().cloned().collect(),
        deletes: BTreeSet::new(),
        cost,
        consumes: BTreeMap::new(),
        produces: BTreeMap::new(),
        integer: true,
        span: span.to_string(),
    }
}

fn code_catalog(
    actions: Vec<crate::plan::ActionDef>,
    initial: BTreeSet<String>,
    goal: &str,
    goal_atoms: &[&str],
) -> crate::plan::Catalog {
    let mut goals = BTreeMap::new();
    goals.insert(
        goal.to_string(),
        goal_atoms.iter().map(|atom| atom.to_string()).collect(),
    );
    crate::plan::Catalog {
        actions,
        initial,
        goals,
        observations: BTreeMap::new(),
        probes: BTreeMap::new(),
        supplies: BTreeMap::new(),
        capacities: BTreeMap::new(),
        demands: BTreeMap::new(),
        forbidden: Vec::new(),
    }
}

fn plan_names(plan: &crate::plan::Plan) -> String {
    plan.steps
        .iter()
        .map(|step| step.action.as_str())
        .collect::<Vec<_>>()
        .join(" -> ")
}

/// The certified `sort_then_first -> argmin` site as Plan worlds: the
/// sort-then-first realization and the argmin realization are the candidate
/// worlds, the three site obligations are their filters, and the survivor
/// must still pass `Synthesis::certified(EGraph)` with the same candidate
/// term the host law emits. A failed obligation is the named missing
/// premise, so a perturbed twin (unstable sort, impure key, observed order)
/// flips the answer instead of inheriting it.
pub fn sort_first_code_inquiry(
    collection: &str,
    key: &str,
    guards: crate::egraph::Guards,
) -> CodeOutcome {
    let synthesis = crate::cegis::egraph_site(collection, key, guards);
    let obligations = [
        ("stable_sort", guards.stable_sort),
        ("pure_key", guards.pure_key),
        ("order_unobserved", guards.order_unobserved),
    ];
    let mut initial: BTreeSet<String> = ["site:sort_then_first".to_string()].into_iter().collect();
    let mut requires: Vec<String> = vec!["site:sort_then_first".to_string()];
    for (name, proved) in obligations {
        if proved {
            initial.insert(format!("proved:{name}"));
        }
        requires.push(format!("proved:{name}"));
    }
    let catalog = code_catalog(
        vec![
            code_action(
                "certify_argmin",
                &requires,
                &["certified:argmin".to_string()],
                1.0,
                "inquiry:sort_then_first",
            ),
            code_action(
                "keep_sort_then_first",
                &["site:sort_then_first".to_string()],
                &["realization:sort_then_first".to_string()],
                9.0,
                "inquiry:sort_then_first",
            ),
        ],
        initial,
        "argmin_certified",
        &["certified:argmin"],
    );
    match catalog.optimal_plans("argmin_certified", 2, crate::plan::PlanObjective::Steps) {
        Ok(plans) => {
            let plan = plans.into_iter().next().expect("one optimal plan");
            let term = crate::optimize::sort_then_first_term(collection, key);
            match synthesis.certified(crate::cegis::Theory::EGraph) {
                Ok(_) if synthesis.proposal.candidate == term => CodeOutcome::Plan {
                    receipt: format!("{}; plan: {}", synthesis.receipt(), plan_names(&plan)),
                    plan,
                },
                Ok(_) => CodeOutcome::Disconnected(Disconnect::Contradiction {
                    left: synthesis.receipt(),
                    right: "the inquiry candidate differs from the certified argmin term"
                        .to_string(),
                }),
                Err(error) => CodeOutcome::Disconnected(Disconnect::Contradiction {
                    left: synthesis.receipt(),
                    right: error,
                }),
            }
        }
        Err(_) => {
            let atom = obligations
                .iter()
                .find(|(_, proved)| !proved)
                .map(|(name, _)| format!("obligation({name})"))
                .unwrap_or_else(|| "a certified argmin realization".to_string());
            CodeOutcome::Disconnected(Disconnect::MissingPremise { atom })
        }
    }
}

/// Caller-measured evidence for one compaction cluster (the census's
/// `ReductionReceipt` fields, supplied as data). The engine decides the
/// world; it does not re-measure lines or shapes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReductionEvidence {
    pub site: String,
    pub skeleton: String,
    pub domain: bool,
    pub restores: bool,
    pub params: usize,
    pub group: usize,
    pub saved_lines: isize,
    pub delta_r_dist_bps: i64,
}

/// One `ReductionReceipt`-candidate cluster as Plan worlds: abstracting the
/// cluster is reachable only from a restoring LGG over a domain skeleton
/// whose projection shrinks and whose distinction delta is non-negative.
/// The objective prices distinctions (params), never lines alone, so a
/// line-shrinking but net-negative abstraction (`ΔR_dist < 0`) refuses by
/// name (rule 239).
pub fn reduction_code_inquiry(evidence: &ReductionEvidence) -> CodeOutcome {
    let gates: [(&str, bool, String); 4] = [
        (
            "lgg_restores",
            evidence.restores,
            "lgg_restores_all_members".to_string(),
        ),
        (
            "domain_skeleton",
            evidence.domain,
            format!("domain_skeleton (measured {})", evidence.skeleton),
        ),
        (
            "shrinks",
            evidence.saved_lines > 0,
            format!(
                "projected_saving > 0 lines (measured {})",
                evidence.saved_lines
            ),
        ),
        (
            "nonnegative_delta",
            evidence.delta_r_dist_bps >= 0,
            format!(
                "delta_r_dist >= 0 bps (measured {})",
                evidence.delta_r_dist_bps
            ),
        ),
    ];
    let mut initial: BTreeSet<String> = ["cluster".to_string()].into_iter().collect();
    let mut requires: Vec<String> = vec!["cluster".to_string()];
    for (atom, holds, _) in &gates {
        if *holds {
            initial.insert(atom.to_string());
        }
        requires.push(atom.to_string());
    }
    let catalog = code_catalog(
        vec![code_action(
            "abstract_cluster",
            &requires,
            &["abstracted".to_string()],
            evidence.params as f64 + 1.0,
            &format!("inquiry:reduction:{}", evidence.site),
        )],
        initial,
        "abstracted",
        &["abstracted"],
    );
    match catalog.optimal_plans("abstracted", 1, crate::plan::PlanObjective::Cost) {
        Ok(plans) => {
            let plan = plans.into_iter().next().expect("one optimal plan");
            CodeOutcome::Plan {
                receipt: format!(
                    "{}: skeleton={} group={} params={} delta_r_dist={}bps saved_lines={}; plan: {}",
                    evidence.site,
                    evidence.skeleton,
                    evidence.group,
                    evidence.params,
                    evidence.delta_r_dist_bps,
                    evidence.saved_lines,
                    plan_names(&plan),
                ),
                plan,
            }
        }
        Err(_) => {
            let atom = gates
                .iter()
                .find(|(_, holds, _)| !holds)
                .map(|(_, _, missing)| missing.clone())
                .unwrap_or_else(|| "an abstractable cluster".to_string());
            CodeOutcome::Disconnected(Disconnect::MissingPremise { atom })
        }
    }
}

/// One `program_plan` request as Plan worlds: each component is an action
/// that discharges its obligation (`derived`/`template` as declared), and
/// assembly is reachable only when every component discharges. A missing
/// component is therefore a generation gap naming the template row the
/// assembly lacks — the abduced `Next` — never a silently dropped part.
pub fn program_code_inquiry(request: &str) -> CodeOutcome {
    let planned = match crate::program_plan::plan_program(request) {
        Ok(plan) => plan,
        Err(error) => {
            return CodeOutcome::Disconnected(Disconnect::GenerationGap { detail: error });
        }
    };
    let mut actions = Vec::new();
    let mut discharged: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for component in &planned.components {
        discharged.push(format!("discharged:{}", component.kind.label()));
        match &component.realization {
            crate::program_plan::Realization::Missing(reason) => {
                missing.push(format!(
                    "component {} discharges nothing: {}",
                    component.kind.label(),
                    reason
                ));
            }
            _ => {
                let atom = format!("discharged:{}", component.kind.label());
                actions.push(code_action(
                    &format!("component_{}", component.kind.label()),
                    &[],
                    &[atom],
                    1.0,
                    &format!("inquiry:program:{}", component.kind.label()),
                ));
            }
        }
    }
    let depth = actions.len() + 1;
    actions.push(code_action(
        "assemble",
        &discharged,
        &["assembled".to_string()],
        1.0,
        "inquiry:program:assemble",
    ));
    let catalog = code_catalog(actions, BTreeSet::new(), "assembled", &["assembled"]);
    match catalog.optimal_plans("assembled", depth, crate::plan::PlanObjective::Steps) {
        Ok(plans) => {
            let plan = plans.into_iter().next().expect("one optimal plan");
            let (derived, templated, _) = planned.summary();
            CodeOutcome::Plan {
                receipt: format!(
                    "{}: {} derived, {} template, 0 missing; plan: {}",
                    planned.name,
                    derived,
                    templated,
                    plan_names(&plan),
                ),
                plan,
            }
        }
        Err(_) => {
            let detail = missing
                .into_iter()
                .next()
                .unwrap_or_else(|| "no assembly plan discharges every component".to_string());
            CodeOutcome::Disconnected(Disconnect::GenerationGap { detail })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(edges: &[(&str, &str)]) -> Vec<KindFact> {
        edges
            .iter()
            .map(|(term, kind)| KindFact::new(*term, *kind, format!("test:{term}->{kind}")))
            .collect()
    }

    /// A two-branch hierarchy meeting only at `entity`.
    fn facts() -> Vec<KindFact> {
        chain(&[
            ("raven", "bird"),
            ("bird", "animal"),
            ("animal", "organism"),
            ("organism", "living thing"),
            ("living thing", "whole"),
            ("whole", "object"),
            ("object", "physical entity"),
            ("physical entity", "entity"),
            ("crow", "bird"),
            ("writing desk", "desk"),
            ("desk", "furniture"),
            ("furniture", "artifact"),
            ("artifact", "instrumentality"),
            ("instrumentality", "whole"),
        ])
    }

    #[test]
    fn terms_meeting_only_at_the_root_are_a_presupposition_failure() {
        let outcome = common_kinds("raven", "writing desk", &facts(), 6);
        let disconnect = outcome.disconnect().expect("no shared kind");
        assert_eq!(disconnect.kind(), "presupposition");
        assert_eq!(
            disconnect.explain(),
            "The question appears illogical: no admitted property is shared by raven and writing desk; little similarity between the two is demonstrated by the premises."
        );
        if let Disconnect::Presupposition {
            left_kinds,
            right_kinds,
            spans,
            ..
        } = disconnect
        {
            assert_eq!(left_kinds, &["bird"]);
            assert_eq!(right_kinds, &["desk"]);
            assert_eq!(spans.len(), 2);
        } else {
            panic!("expected presupposition, got {disconnect:?}");
        }
    }

    #[test]
    fn terms_sharing_a_near_kind_share_it_whatever_the_fact_order() {
        let mut shuffled = facts();
        shuffled.reverse();
        let outcome = common_kinds("raven", "crow", &shuffled, 6);
        assert_eq!(
            outcome,
            Similarity::Shared {
                left: "raven".into(),
                right: "crow".into(),
                common: vec!["bird".into()],
                spans: vec!["test:crow->bird".into(), "test:raven->bird".into()],
            }
        );
        assert_eq!(
            outcome.explain(),
            "raven and crow share an admitted kind: bird."
        );
    }

    #[test]
    fn a_term_without_facts_is_unbound_not_illogical() {
        let outcome = common_kinds("raven", "quokka", &facts(), 6);
        assert_eq!(
            outcome.disconnect(),
            Some(&Disconnect::UnboundTerm {
                term: "quokka".into()
            })
        );
    }

    #[test]
    fn supplying_the_shared_property_flips_the_receipt() {
        let mut facts = facts();
        facts.push(KindFact::new(
            "raven",
            "black thing",
            "test:raven->black thing",
        ));
        facts.push(KindFact::new(
            "writing desk",
            "black thing",
            "test:writing desk->black thing",
        ));
        let outcome = common_kinds("raven", "writing desk", &facts, 6);
        assert!(matches!(outcome, Similarity::Shared { .. }), "{outcome:?}");
    }

    fn motion_pack(with_requires: bool, extra: &[(&str, &str)]) -> crate::domain_pack::DomainPack {
        use crate::domain_pack::{Binding, DomainPack, Fact, PackParts, Relation, RuleDecl, Term};
        let rel = |name: &str, arity: usize, span: &str| Relation {
            name: name.into(),
            arity,
            span: span.into(),
        };
        let relations = vec![
            rel("goal", 1, "pack:1"),
            rel("action", 1, "pack:2"),
            rel("requires", 2, "pack:3"),
            rel("effect", 2, "pack:4"),
            rel("admissible", 2, "pack:5"),
        ];
        let rules = vec![RuleDecl {
            text: "admissible(?a, ?g) :- action(?a), goal(?g), requires(?g, ?c), effect(?a, ?c)"
                .into(),
            span: "pack:6".into(),
            premise: String::new(),
            conclusion: String::new(),
        }];
        let terms = vec![
            Term {
                name: "wash_car".into(),
                kind: "goal".into(),
                span: "pack:7".into(),
            },
            Term {
                name: "walk".into(),
                kind: "action".into(),
                span: "pack:8".into(),
            },
            Term {
                name: "drive".into(),
                kind: "action".into(),
                span: "pack:9".into(),
            },
        ];
        let bindings = vec![Binding {
            prose: "wash my car".into(),
            symbol: "wash_car".into(),
            span: "pack:10".into(),
        }];
        let fact = |pred: &str, args: &[&str], span: &str| Fact {
            pred: pred.into(),
            args: args.iter().map(|arg| (*arg).into()).collect(),
            span: span.into(),
        };
        let mut facts = vec![
            fact("goal", &["wash_car"], "pack:11"),
            fact("action", &["walk"], "pack:12"),
            fact("effect", &["walk", "agent_at_wash"], "pack:13"),
            fact("action", &["drive"], "pack:14"),
            fact("effect", &["drive", "car_at_wash"], "pack:15"),
        ];
        if with_requires {
            facts.push(fact("requires", &["wash_car", "car_at_wash"], "pack:16"));
        }
        for (index, (action, condition)) in extra.iter().enumerate() {
            facts.push(fact("action", &[action], &format!("pack:x{index}a")));
            facts.push(fact(
                "effect",
                &[action, condition],
                &format!("pack:x{index}b"),
            ));
        }
        DomainPack::compile_parts(
            "motion-test",
            &PackParts {
                terms: &terms,
                relations: &relations,
                facts: &facts,
                rules: &rules,
                bindings: &bindings,
                ..PackParts::default()
            },
        )
        .expect("pack")
    }

    #[test]
    fn car_wash_choice_is_decided_by_the_pack_not_the_distance() {
        let pack = motion_pack(true, &[]);
        for text in [
            "I want to wash my car. The car wash is 50 meters away. Should I walk or drive?",
            "I want to wash my car. The car wash is 5 kilometers away. Should I walk or drive?",
            "I want to wash my car. The car wash is 50 meters (or 100 feet) away. Should walk or drive?",
        ] {
            let question = parse_choice_question(text).expect("choice form");
            assert_eq!(question.goal_phrase, "wash my car");
            assert_eq!(question.options, ["walk", "drive"]);
            let outcome = admissible_choice(&question, &pack);
            assert_eq!(
                outcome,
                ChoiceOutcome::Admissible {
                    goal: "wash_car".into(),
                    action: "drive".into(),
                    eliminated: vec![(
                        "walk".into(),
                        "no admitted effect satisfies a precondition of wash_car".into(),
                    )],
                },
                "{text}"
            );
        }
    }

    #[test]
    fn choice_disconnects_name_the_missing_link() {
        let pack = motion_pack(true, &[]);
        let unbound = ChoiceQuestion {
            goal_phrase: "buy coffee".into(),
            options: vec!["walk".into(), "drive".into()],
        };
        assert_eq!(
            admissible_choice(&unbound, &pack).disconnect(),
            Some(&Disconnect::UnboundTerm {
                term: "buy coffee".into()
            })
        );
        let no_requires = motion_pack(false, &[]);
        let question = parse_choice_question("I want to wash my car. Should I walk or drive?")
            .expect("choice form");
        let missing = admissible_choice(&question, &no_requires);
        assert_eq!(
            missing.disconnect().map(|d| d.kind()),
            Some("missing_premise")
        );
        let tied_pack = motion_pack(true, &[("glide", "car_at_wash")]);
        let tied = ChoiceQuestion {
            goal_phrase: "wash my car".into(),
            options: vec!["drive".into(), "glide".into()],
        };
        assert_eq!(
            admissible_choice(&tied, &tied_pack)
                .disconnect()
                .map(|d| d.kind()),
            Some("divergence")
        );
    }

    fn assumption(label: &str) -> Assumption {
        Assumption {
            label: label.into(),
            span: format!("pack:{label}"),
        }
    }

    #[test]
    fn twin_frames_disagree_conditionally_and_agree_unconditionally() {
        let plain = facts();
        let mut with_black = facts();
        with_black.push(KindFact::new(
            "raven",
            "black thing",
            "test:raven->black thing",
        ));
        with_black.push(KindFact::new(
            "writing desk",
            "black thing",
            "test:writing desk->black thing",
        ));
        let frames = vec![
            (assumption("ornithology"), plain.clone()),
            (assumption("colour"), with_black),
        ];
        let indexed =
            similarity_indexed("raven", "writing desk", frames, 6).expect("declared frames");
        match indexed {
            Indexed::Conditional(rows) => {
                assert_eq!(rows.len(), 2);
                assert_eq!(rows[0].0.label, "colour");
                assert!(matches!(rows[0].1, Similarity::Shared { .. }));
                assert_eq!(rows[1].0.label, "ornithology");
                assert_eq!(
                    rows[1].1.disconnect().map(|d| d.kind()),
                    Some("presupposition")
                );
            }
            other => panic!("expected conditional rows, got {other:?}"),
        }
        let agreed = similarity_indexed(
            "raven",
            "crow",
            vec![
                (assumption("frame-b"), facts()),
                (assumption("frame-a"), facts()),
            ],
            6,
        )
        .expect("declared frames");
        assert!(matches!(
            agreed,
            Indexed::Unconditional(Similarity::Shared { .. })
        ));
    }

    #[test]
    fn answering_the_next_step_unbinds_without_flipping_proofs() {
        let before = common_kinds("raven", "quokka", &facts(), 6);
        let disconnect = before.disconnect().expect("unbound");
        assert_eq!(
            next_for(disconnect),
            NextStep::Lookup("an admitted kind for quokka".into())
        );
        let mut answered = facts();
        answered.push(KindFact::new("quokka", "animal", "user:answer"));
        let after = common_kinds("raven", "quokka", &answered, 6);
        assert!(matches!(after, Similarity::Shared { .. }), "{after:?}");
        let proven_before = common_kinds("raven", "crow", &facts(), 6);
        let mut also_answered = facts();
        also_answered.push(KindFact::new("quokka", "animal", "user:answer"));
        assert_eq!(
            common_kinds("raven", "crow", &also_answered, 6),
            proven_before
        );
    }

    fn orientation_pack() -> crate::domain_pack::DomainPack {
        use crate::domain_pack::{DomainPack, PackParts, Relation, RuleDecl};
        let rel = |name: &str| Relation {
            name: name.into(),
            arity: 2,
            span: "pack:orientation:0".into(),
        };
        let relations = vec![
            rel("position_of"),
            rel("succ"),
            rel("immediate_left_of"),
            rel("immediate_right_of"),
            rel("next_to"),
        ];
        let rule = |text: &str, span: &str| RuleDecl {
            text: text.into(),
            span: span.into(),
            premise: String::new(),
            conclusion: String::new(),
        };
        let rules = vec![
            rule(
                "immediate_left_of(?x, ?y) :- position_of(?x, ?a), position_of(?y, ?b), succ(?b, ?a)",
                "pack:orientation:1",
            ),
            rule(
                "immediate_right_of(?x, ?y) :- immediate_left_of(?y, ?x)",
                "pack:orientation:2",
            ),
            rule(
                "next_to(?x, ?y) :- immediate_left_of(?x, ?y)",
                "pack:orientation:3",
            ),
            rule(
                "next_to(?x, ?y) :- immediate_left_of(?y, ?x)",
                "pack:orientation:4",
            ),
        ];
        DomainPack::compile_parts(
            "orientation-test",
            &PackParts {
                relations: &relations,
                rules: &rules,
                ..PackParts::default()
            },
        )
        .expect("orientation pack")
    }

    fn circle_problem(right: bool) -> AssignmentProblem {
        let slots: Vec<String> = (0..5).map(|i| format!("s{i}")).collect();
        let premises: Vec<(String, Vec<String>)> = slots
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                (
                    "succ".into(),
                    vec![slot.clone(), slots[(i + 1) % slots.len()].clone()],
                )
            })
            .collect();
        let pred = if right {
            "immediate_right_of"
        } else {
            "immediate_left_of"
        };
        // The chain atoms are constraints to prove, not premise facts:
        // asserting them would satisfy every assignment trivially.
        let constraints: Vec<(String, Vec<String>)> = [
            ("alan", "bob"),
            ("bob", "colin"),
            ("colin", "dave"),
            ("dave", "emily"),
        ]
        .iter()
        .map(|(a, b)| (pred.into(), vec![a.to_string(), b.to_string()]))
        .collect();
        AssignmentProblem {
            entities: ["alan", "bob", "colin", "dave", "emily"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            slots,
            premises,
            constraints,
        }
    }

    #[test]
    fn circle_assignment_projects_both_neighbours_and_the_twin_flips() {
        let pack = orientation_pack();
        let left_chain = circle_problem(false);
        let survivors = assignments(&left_chain, &pack).expect("assignments");
        assert_eq!(survivors.len(), 5, "rotations of one cycle: {survivors:?}");
        let right_of_alan = projected_answers(&left_chain, &pack, "immediate_right_of(?x, alan)")
            .expect("projection");
        assert_eq!(right_of_alan, vec!["bob".to_string()].into_iter().collect());
        let left_of_alan = projected_answers(&left_chain, &pack, "immediate_left_of(?x, alan)")
            .expect("projection");
        assert_eq!(
            left_of_alan,
            vec!["emily".to_string()].into_iter().collect()
        );
        let right_chain = circle_problem(true);
        let flipped = projected_answers(&right_chain, &pack, "immediate_left_of(?x, alan)")
            .expect("twin projection");
        assert_eq!(flipped, vec!["bob".to_string()].into_iter().collect());
    }

    #[test]
    fn measure_counts_favourable_worlds_exactly_and_the_twin_flips() {
        let pack = orientation_pack();
        let chain = circle_problem(false);
        assert_eq!(
            measure_assignments(&chain, &pack, "immediate_left_of(emily, alan)").expect("measure"),
            (5, 5)
        );
        assert_eq!(
            measure_assignments(&chain, &pack, "immediate_right_of(emily, alan)")
                .expect("twin measure"),
            (0, 5)
        );
        // Unconstrained 4-cycle: adjacency is 16 of 24 worlds; stating the
        // left relation filters survivors to the 8 where adjacency holds.
        let slots: Vec<String> = (0..4).map(|i| format!("s{i}")).collect();
        let premises: Vec<(String, Vec<String>)> = slots
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                (
                    "succ".into(),
                    vec![slot.clone(), slots[(i + 1) % 4].clone()],
                )
            })
            .collect();
        let open = AssignmentProblem {
            entities: ["a".into(), "b".into(), "c".into(), "d".into()].to_vec(),
            slots: slots.clone(),
            premises: premises.clone(),
            constraints: Vec::new(),
        };
        assert_eq!(
            measure_assignments(&open, &pack, "next_to(a, b)").expect("open measure"),
            (16, 24)
        );
        let stated = AssignmentProblem {
            constraints: vec![("immediate_left_of".into(), vec!["a".into(), "b".into()])],
            ..open.clone()
        };
        assert_eq!(
            measure_assignments(&stated, &pack, "next_to(a, b)").expect("stated measure"),
            (8, 8)
        );
        // A variable query is out of bound for a measure, never averaged.
        assert_eq!(
            measure_assignments(&open, &pack, "next_to(?x, b)").map_err(|d| d.kind()),
            Err("out_of_bound")
        );
    }

    #[test]
    fn assignment_bounds_and_empty_survivors_are_disconnects() {
        let pack = orientation_pack();
        let mut big = circle_problem(false);
        big.entities = (0..8).map(|i| format!("e{i}")).collect();
        big.slots = (0..8).map(|i| format!("s{i}")).collect();
        assert_eq!(
            assignments(&big, &pack).map_err(|d| d.kind()),
            Err("out_of_bound")
        );
        let mut impossible = circle_problem(false);
        impossible.constraints = vec![
            (
                "immediate_left_of".into(),
                vec!["alan".into(), "bob".into()],
            ),
            (
                "immediate_left_of".into(),
                vec!["bob".into(), "alan".into()],
            ),
        ];
        assert_eq!(
            projected_answers(&impossible, &pack, "immediate_right_of(?x, alan)")
                .map_err(|d| d.kind()),
            Err("missing_premise")
        );
    }

    #[test]
    fn affordance_choice_picks_the_unique_nearest_and_names_ties() {
        let affordances = vec![
            Affordance {
                option: "knife".into(),
                verb: "cut".into(),
                distance: 0,
                context: 0,
                span: "oewn:knife".into(),
            },
            Affordance {
                option: "saw".into(),
                verb: "cut".into(),
                distance: 1,
                context: 0,
                span: "oewn:saw".into(),
            },
        ];
        let outcome = choose_by_affordance(
            "cut",
            &["knife".into(), "spoon".into(), "saw".into()],
            &affordances,
        );
        assert!(
            matches!(&outcome, ChoiceOutcome::Admissible { action, .. } if action == "knife"),
            "{outcome:?}"
        );
        let tied = vec![
            Affordance {
                option: "bottle opener".into(),
                verb: "open".into(),
                distance: 0,
                context: 0,
                span: "oewn:opener".into(),
            },
            Affordance {
                option: "corkscrew".into(),
                verb: "open".into(),
                distance: 0,
                context: 0,
                span: "oewn:corkscrew".into(),
            },
        ];
        let outcome =
            choose_by_affordance("open", &["bottle opener".into(), "corkscrew".into()], &tied);
        assert_eq!(outcome.disconnect().map(|d| d.kind()), Some("divergence"));
        let none = choose_by_affordance("cut", &["spoon".into()], &[]);
        assert_eq!(none.disconnect().map(|d| d.kind()), Some("missing_premise"));
    }

    #[test]
    fn circle_questions_bind_to_the_orientation_problem() {
        let bound = parse_circle_question(
            "Alan is on Bob's immediate left. Bob is on Colin's immediate left. Colin is on Dave's immediate left. Dave is on Emily's immediate left. Who is on Alan's immediate right?",
        )
        .expect("circle form");
        assert_eq!(bound.query_pred, "immediate_right_of");
        assert_eq!(bound.query_entity, "alan");
        assert_eq!(bound.problem.entities.len(), 5);
        assert_eq!(bound.problem.constraints.len(), 4);
        assert!(bound.problem.premises.iter().all(|(p, _)| p == "succ"));
        let pack = orientation_pack();
        let answers = projected_answers(&bound.problem, &pack, "immediate_right_of(?x, alan)")
            .expect("projection");
        assert_eq!(answers, vec!["bob".to_string()].into_iter().collect());
        assert_eq!(parse_circle_question("Who was possessed?"), None);
    }

    #[test]
    fn river_questions_bind_by_capacity_phrase_only() {
        let classic = "A farmer wants to cross a river and take with him a wolf, a goat and a cabbage. How can he bring them across without anything being eaten?";
        assert_eq!(
            parse_river_question(classic),
            Some(RiverQuestion {
                compartments: false
            })
        );
        let compartments = "A farmer wants to cross a river and take with him a wolf, a goat and a cabbage. He has a boat with three secure separate compartments. How can he efficiently bring them across?";
        assert_eq!(
            parse_river_question(compartments),
            Some(RiverQuestion { compartments: true })
        );
        assert_eq!(parse_river_question("The river is wide."), None);
        assert_eq!(
            parse_river_question("How can a farmer cross a river?"),
            None
        );
    }

    #[test]
    fn similarity_questions_parse_by_surface_form_only() {
        assert_eq!(
            parse_similarity_question("Why is a raven like a writing desk?"),
            Some(("raven".into(), "writing desk".into()))
        );
        assert_eq!(
            parse_similarity_question("How are a raven and a crow alike?"),
            Some(("raven".into(), "crow".into()))
        );
        assert_eq!(
            parse_similarity_question("What do a raven and a crow have in common?"),
            Some(("raven".into(), "crow".into()))
        );
        assert_eq!(parse_similarity_question("Who was possessed?"), None);
        assert_eq!(parse_similarity_question("Why is the sky blue?"), None);
    }

    fn logic_pack() -> crate::domain_pack::DomainPack {
        use crate::domain_pack::{DomainPack, PackParts, Relation, RuleDecl};
        let rel = |name: &str, arity: usize, span: &str| Relation {
            name: name.into(),
            arity,
            span: span.into(),
        };
        let relations = vec![
            rel("has", 2, "pack:logic:1"),
            rel("conditional", 2, "pack:logic:2"),
            rel("holds", 1, "pack:logic:3"),
        ];
        let rule = |text: &str, span: &str| RuleDecl {
            text: text.into(),
            span: span.into(),
            premise: String::new(),
            conclusion: String::new(),
        };
        let rules = vec![
            rule("is_a(?x, ?z) :- is_a(?x, ?y), is_a(?y, ?z)", "pack:logic:4"),
            rule("has(?x, ?p) :- is_a(?x, ?y), has(?y, ?p)", "pack:logic:5"),
            rule(
                "holds(?s) :- conditional(?c, ?s), holds(?c)",
                "pack:logic:6",
            ),
        ];
        DomainPack::compile_parts(
            "logic",
            &PackParts {
                relations: &relations,
                rules: &rules,
                ..PackParts::default()
            },
        )
        .expect("logic pack")
    }

    fn deduction_problem(premises: &[(&str, &[&str])]) -> AssignmentProblem {
        AssignmentProblem {
            entities: Vec::new(),
            slots: Vec::new(),
            premises: premises
                .iter()
                .map(|(pred, args)| {
                    (
                        pred.to_string(),
                        args.iter().map(|a| a.to_string()).collect(),
                    )
                })
                .collect(),
            constraints: Vec::new(),
        }
    }

    #[test]
    fn entailment_follows_the_premises_and_the_fallacy_does_not_fire() {
        let pack = logic_pack();
        let chain =
            deduction_problem(&[("is_a", &["socrates", "man"]), ("is_a", &["man", "mortal"])]);
        assert!(entails(&chain, &pack, "is_a(socrates, mortal)").expect("chain"));
        // Twin: drop the bridge premise and the conclusion no longer follows.
        let broken = deduction_problem(&[("is_a", &["socrates", "man"])]);
        assert!(!entails(&broken, &pack, "is_a(socrates, mortal)").expect("broken chain"));
        let winged =
            deduction_problem(&[("is_a", &["eagle", "bird"]), ("has", &["bird", "feathers"])]);
        assert!(entails(&winged, &pack, "has(eagle, feathers)").expect("inheritance"));
        let modus_ponens = deduction_problem(&[
            ("conditional", &["tank_full", "pump_off"]),
            ("holds", &["tank_full"]),
        ]);
        assert!(entails(&modus_ponens, &pack, "holds(pump_off)").expect("modus ponens"));
        // Fallacy control: affirming the consequent proves nothing.
        let fallacy = deduction_problem(&[
            ("conditional", &["tank_full", "pump_off"]),
            ("holds", &["pump_off"]),
        ]);
        assert!(!entails(&fallacy, &pack, "holds(tank_full)").expect("fallacy"));
        assert_eq!(
            entails(&chain, &pack, "is_a(?x, mortal)").map_err(|d| d.kind()),
            Err("out_of_bound")
        );
    }

    fn normative_pack() -> crate::domain_pack::DomainPack {
        use crate::domain_pack::{DomainPack, PackParts, Relation, RuleDecl};
        let rel = |name: &str, arity: usize, span: &str| Relation {
            name: name.into(),
            arity,
            span: span.into(),
        };
        let relations = vec![
            rel("chosen", 2, "pack:normative:0"),
            rel("prefers", 2, "pack:normative:1"),
            rel("option", 1, "pack:normative:2"),
        ];
        let rules = vec![RuleDecl {
            text: "chosen(?a, ?o) :- prefers(?a, ?o), option(?o)".into(),
            span: "pack:normative:3".into(),
            premise: String::new(),
            conclusion: String::new(),
        }];
        DomainPack::compile_parts(
            "normative",
            &PackParts {
                relations: &relations,
                rules: &rules,
                ..PackParts::default()
            },
        )
        .expect("normative pack")
    }

    #[test]
    fn evidence_filters_worlds_and_a_missing_preference_is_a_normative_gap() {
        let pack = orientation_pack();
        let boxes = AssignmentProblem {
            entities: ["prize".into(), "token1".into(), "token2".into()].to_vec(),
            slots: ["box1".into(), "box2".into(), "box3".into()].to_vec(),
            premises: Vec::new(),
            constraints: Vec::new(),
        };
        // Unrevealed: the prize is in box2 in 2 of the 6 equally likely worlds.
        assert_eq!(
            measure_filtered(&boxes, &pack, &[], "position_of(prize, box2)").expect("unfiltered"),
            (2, 6)
        );
        // Twin: box3 is opened and empty; the surviving worlds halve the
        // measure to 2 of 4, because the observation filters them.
        assert_eq!(
            measure_filtered(
                &boxes,
                &pack,
                &["position_of(prize, box1)", "position_of(prize, box2)"],
                "position_of(prize, box2)",
            )
            .expect("filtered"),
            (2, 4)
        );
        let pack = normative_pack();
        let undecided = deduction_problem(&[("option", &["switch"]), ("option", &["stay"])]);
        let gap = normative_choice(&undecided, &pack, "agent", &["switch", "stay"])
            .expect_err("no value premise");
        assert_eq!(gap.kind(), "normative_gap", "{gap:?}");
        assert!(matches!(next_for(&gap), NextStep::Question(_)), "{gap:?}");
        let decided = deduction_problem(&[
            ("option", &["switch"]),
            ("option", &["stay"]),
            ("prefers", &["agent", "switch"]),
        ]);
        assert_eq!(
            normative_choice(&decided, &pack, "agent", &["switch", "stay"]).expect("chosen"),
            "switch"
        );
        let conflicted = deduction_problem(&[
            ("option", &["switch"]),
            ("option", &["stay"]),
            ("prefers", &["agent", "switch"]),
            ("prefers", &["agent", "stay"]),
        ]);
        assert_eq!(
            normative_choice(&conflicted, &pack, "agent", &["switch", "stay"])
                .map_err(|d| d.kind()),
            Err("divergence")
        );
    }

    fn witness_constraints() -> WitnessConstraints {
        WitnessConstraints {
            forbidden: vec!["very".into()],
            required: vec!["fox".into()],
            no_letter: None,
            starts_with: None,
            max_words: Some(12),
        }
    }

    #[test]
    fn a_witness_is_proven_word_by_word_or_refused_at_the_word() {
        let constraints = witness_constraints();
        let proven = check_witness(Some("A quick brown fox jumps."), &constraints);
        assert!(
            matches!(proven, WitnessOutcome::Proven { .. }),
            "{proven:?}"
        );
        assert!(proven.explain().contains("5 words"), "{proven:?}");
        // Twin: insert the forbidden word; refusal names its position.
        let refused = check_witness(Some("A very quick brown fox"), &constraints);
        assert_eq!(
            refused.disconnect(),
            Some(&Disconnect::Contradiction {
                left: "word 2 `very`".into(),
                right: "forbidden(very)".into(),
            }),
            "{refused:?}"
        );
        // Required word absent is the named missing premise.
        let missing = check_witness(Some("A quick brown dog"), &constraints);
        assert_eq!(
            missing.disconnect(),
            Some(&Disconnect::MissingPremise {
                atom: "required_word(fox)".into()
            }),
            "{missing:?}"
        );
        // A lipogram: the banned letter refuses at its first word.
        let lipogram = WitnessConstraints {
            no_letter: Some('e'),
            ..WitnessConstraints::default()
        };
        assert!(matches!(
            check_witness(Some("A swift fox jumps past a dog"), &lipogram),
            WitnessOutcome::Proven { .. }
        ));
        let broken = check_witness(Some("The swift fox jumps"), &lipogram);
        assert_eq!(
            broken.disconnect().map(|d| d.kind()),
            Some("contradiction"),
            "{broken:?}"
        );
        // Bare generation requests are a generation gap, never a witness.
        for candidate in [None, Some("  ")] {
            let gap = check_witness(candidate, &constraints);
            assert_eq!(
                gap.disconnect().map(|d| d.kind()),
                Some("generation_gap"),
                "{gap:?}"
            );
        }
        assert!(matches!(
            next_for(check_witness(None, &constraints).disconnect().expect("gap")),
            NextStep::Question(_)
        ));
    }

    #[test]
    fn average_speed_is_exact_and_the_impossible_return_is_none() {
        // Equal distances: the harmonic mean, not the arithmetic 45.
        assert_eq!(
            average_speed(&[("60", "30"), ("60", "60")]).expect("equal distances"),
            "40"
        );
        // Twin: equal times (2h each) — now the arithmetic mean is exact.
        assert_eq!(
            average_speed(&[("60", "30"), ("120", "60")]).expect("equal times"),
            "45"
        );
        // A stopped leg never arrives: no average exists.
        assert_eq!(
            average_speed(&[("60", "0")]).map_err(|d| d.kind()),
            Err("out_of_bound")
        );
        assert_eq!(
            required_return_speed("60", "30", "40").expect("possible return"),
            Some("60".to_string())
        );
        // Target 60 with the outbound leg taking the whole 2h budget: the
        // return would have to be instantaneous — proven impossible.
        assert_eq!(
            required_return_speed("60", "30", "60").expect("impossible return"),
            None
        );
        assert_eq!(
            required_return_speed("60", "30", "90").expect("past-impossible return"),
            None
        );
    }

    fn relational_pack() -> crate::domain_pack::DomainPack {
        use crate::domain_pack::{DomainPack, PackParts, Relation, RuleDecl};
        let rel = |name: &str, arity: usize, span: &str| Relation {
            name: name.into(),
            arity,
            span: span.into(),
        };
        let relations = vec![
            rel("sister_of", 2, "pack:relational:0"),
            rel("brother_of", 2, "pack:relational:1"),
            rel("sibling_of", 2, "pack:relational:2"),
            rel("female", 1, "pack:relational:3"),
            rel("male", 1, "pack:relational:4"),
            rel("distinct", 2, "pack:relational:5"),
            rel("level", 2, "pack:relational:6"),
            rel("clear_height", 2, "pack:relational:7"),
            rel("hurdle_height", 2, "pack:relational:8"),
            rel("greater", 2, "pack:relational:9"),
            rel("passes", 2, "pack:relational:10"),
        ];
        let rule = |text: &str, span: &str| RuleDecl {
            text: text.into(),
            span: span.into(),
            premise: String::new(),
            conclusion: String::new(),
        };
        let rules = vec![
            rule(
                "sister_of(?a, ?b) :- sibling_of(?a, ?b), female(?a), distinct(?a, ?b)",
                "pack:relational:11",
            ),
            rule(
                "brother_of(?a, ?b) :- sibling_of(?a, ?b), male(?a), distinct(?a, ?b)",
                "pack:relational:12",
            ),
            rule("distinct(?y, ?x) :- distinct(?x, ?y)", "pack:relational:13"),
            rule(
                "passes(?a, ?h) :- clear_height(?a, ?v), hurdle_height(?h, ?w), greater(?v, ?w)",
                "pack:relational:14",
            ),
        ];
        DomainPack::compile_parts(
            "relational",
            &PackParts {
                relations: &relations,
                rules: &rules,
                ..PackParts::default()
            },
        )
        .expect("relational pack")
    }

    fn sibling_group(people: &[&str], female: &[&str], reflexive_self: bool) -> AssignmentProblem {
        let mut premises: Vec<(String, Vec<String>)> = Vec::new();
        for person in female {
            premises.push(("female".into(), vec![person.to_string()]));
        }
        for a in people {
            for b in people {
                premises.push(("sibling_of".into(), vec![a.to_string(), b.to_string()]));
                if a != b || reflexive_self {
                    premises.push(("distinct".into(), vec![a.to_string(), b.to_string()]));
                }
            }
        }
        AssignmentProblem {
            entities: Vec::new(),
            slots: Vec::new(),
            premises,
            constraints: Vec::new(),
        }
    }

    #[test]
    fn self_inclusion_is_excluded_only_by_the_distinctness_premise() {
        let pack = relational_pack();
        let people = ["mary", "ann", "beth", "cara"];
        let group = sibling_group(&people, &people, false);
        let sisters = deduction_answers(&group, &pack, "sister_of(?x, mary)").expect("sisters");
        assert_eq!(
            sisters,
            ["ann".to_string(), "beth".to_string(), "cara".to_string()]
                .into_iter()
                .collect()
        );
        // Twin: assert distinctness reflexively and Mary becomes her own sister.
        let sloppy = sibling_group(&people, &people, true);
        let counted = deduction_answers(&sloppy, &pack, "sister_of(?x, mary)").expect("twin");
        assert!(counted.contains("mary"), "{counted:?}");
        assert_eq!(counted.len(), 4);
        // Hurdle inequality is exact order, stated as a premise.
        let clears = deduction_problem(&[
            ("clear_height", &["athlete", "m115"]),
            ("hurdle_height", &["hurdle", "m110"]),
            ("greater", &["m115", "m110"]),
        ]);
        assert!(entails(&clears, &pack, "passes(athlete, hurdle)").expect("hurdle"));
        let short = deduction_problem(&[
            ("clear_height", &["athlete", "m105"]),
            ("hurdle_height", &["hurdle", "m110"]),
            ("greater", &["m110", "m105"]),
        ]);
        assert!(!entails(&short, &pack, "passes(athlete, hurdle)").expect("twin hurdle"));
        assert_eq!(
            deduction_answers(&group, &pack, "sister_of(mary, mary)").map_err(|d| d.kind()),
            Err("out_of_bound")
        );
    }

    #[test]
    fn inquiry_answers_survive_permutation_renaming_and_repetition() {
        // Fact order and repeat runs: identical outcome, byte for byte.
        let mut shuffled = facts();
        shuffled.reverse();
        let first = common_kinds("raven", "crow", &facts(), 6);
        assert_eq!(first, common_kinds("raven", "crow", &shuffled, 6));
        assert_eq!(first, common_kinds("raven", "crow", &facts(), 6));
        // Option order: the winner and the eliminated set do not move.
        let pack = motion_pack(true, &[]);
        let forward = ChoiceQuestion {
            goal_phrase: "wash my car".into(),
            options: vec!["walk".into(), "drive".into()],
        };
        let backward = ChoiceQuestion {
            options: vec!["drive".into(), "walk".into()],
            ..forward.clone()
        };
        let outcome = |q: &ChoiceQuestion| admissible_choice(q, &pack);
        let (a, b) = (outcome(&forward), outcome(&backward));
        let action = |o: &ChoiceOutcome| match o {
            ChoiceOutcome::Admissible { action, .. } => action.clone(),
            other => panic!("expected admissible, got {other:?}"),
        };
        assert_eq!(action(&a), "drive");
        assert_eq!(action(&a), action(&b));
        assert_eq!(a, outcome(&forward), "repeat runs are identical");
        // Affordance option order does not change the winner.
        let affordances = vec![
            Affordance {
                option: "knife".into(),
                verb: "cut".into(),
                distance: 0,
                context: 0,
                span: "oewn:knife".into(),
            },
            Affordance {
                option: "spoon".into(),
                verb: "cut".into(),
                distance: 3,
                context: 0,
                span: "oewn:spoon".into(),
            },
        ];
        let pick = |options: &[String]| action(&choose_by_affordance("cut", options, &affordances));
        assert_eq!(
            pick(&["knife".into(), "spoon".into()]),
            pick(&["spoon".into(), "knife".into()])
        );
        // Entity order and entity names: the circle projection renames with
        // the entities and does not move with their listing order.
        let pack = orientation_pack();
        let chain = circle_problem(false);
        let expected =
            projected_answers(&chain, &pack, "immediate_right_of(?x, alan)").expect("projection");
        assert_eq!(
            expected,
            projected_answers(&chain, &pack, "immediate_right_of(?x, alan)")
                .expect("repeat projection")
        );
        let mut reordered = chain.clone();
        reordered.entities.reverse();
        assert_eq!(
            projected_answers(&reordered, &pack, "immediate_right_of(?x, alan)")
                .expect("reordered projection"),
            expected
        );
        let rename = |text: &str| {
            text.replace("alan", "maya")
                .replace("bob", "nina")
                .replace("colin", "omar")
                .replace("dave", "paul")
                .replace("emily", "rosa")
        };
        let renamed = AssignmentProblem {
            entities: chain.entities.iter().map(|e| rename(e)).collect(),
            slots: chain.slots.clone(),
            premises: chain.premises.clone(),
            constraints: chain
                .constraints
                .iter()
                .map(|(pred, args)| (pred.clone(), args.iter().map(|a| rename(a)).collect()))
                .collect(),
        };
        assert_eq!(
            projected_answers(&renamed, &pack, &rename("immediate_right_of(?x, alan)"))
                .expect("renamed projection"),
            ["nina".to_string()]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
        );
    }

    #[test]
    fn a_clarification_answer_reenters_as_a_cited_kind_fact() {
        let assertions =
            parse_kind_assertions("A quokka is an animal. Why is a raven like a quokka?");
        assert_eq!(assertions.len(), 1, "{assertions:?}");
        assert_eq!(assertions[0].term, "quokka");
        assert_eq!(assertions[0].kind, "animal");
        assert!(assertions[0].span.starts_with("session:prompt:"));
        assert!(parse_kind_assertions("Why is a raven like a writing desk?").is_empty());
        assert!(parse_kind_assertions("The door is red.").is_empty());
        // The answered fact unbinds the term without flipping a prior proof:
        // raven/quokka now shares animal; raven/crow is unchanged.
        let mut facts = facts();
        let before = common_kinds("raven", "crow", &facts, 6);
        facts.extend(assertions);
        facts.push(KindFact::new("raven", "animal", "test:raven->animal"));
        assert!(matches!(
            common_kinds("raven", "quokka", &facts, 6),
            Similarity::Shared { .. }
        ));
        // The proven answer itself is preserved (witness spans may grow
        // with the added evidence; the common kind does not change).
        let common_of = |outcome: &Similarity| match outcome {
            Similarity::Shared { common, .. } => common.clone(),
            other => panic!("expected shared, got {other:?}"),
        };
        assert_eq!(
            common_of(&common_kinds("raven", "crow", &facts, 6)),
            common_of(&before)
        );
    }

    #[test]
    fn essence_requests_parse_by_surface_form_only() {
        for (text, want) in [
            ("Summarize whitepaper", "whitepaper"),
            ("Summarise whitepaper.md", "whitepaper.md"),
            ("Essence of whitepaper", "whitepaper"),
            ("Brief me on whitepaper", "whitepaper"),
            ("Tell me about whitepaper.md", "whitepaper.md"),
            ("Explain whitepaper.md", "whitepaper.md"),
            ("What is whitepaper?", "whitepaper"),
            ("What is the essence of whitepaper?", "whitepaper"),
        ] {
            assert_eq!(
                parse_essence_question(text).as_deref(),
                Some(want),
                "{text}"
            );
        }
        assert_eq!(parse_essence_question("How does the engine work?"), None);
        assert_eq!(parse_essence_question("Summarize"), None);
    }

    fn all_guards() -> crate::egraph::Guards {
        crate::egraph::Guards {
            stable_sort: true,
            pure_key: true,
            order_unobserved: true,
            pure_source: true,
        }
    }

    #[test]
    fn sort_first_code_inquiry_agrees_with_the_host_chain_and_the_twin_refuses() {
        let source = "        candidates.sort_by_key(|(_, length)| *length);\n        if let Some((action, _)) = candidates.first() {\n            return Some(*action);\n        }";
        let guards = crate::optimize::proven_guards(source).expect("site guards");
        let outcome = sort_first_code_inquiry("candidates", "|(_, length)| *length", guards);
        let CodeOutcome::Plan { plan, receipt } = &outcome else {
            panic!("expected a certified argmin plan, got {outcome:?}");
        };
        assert_eq!(plan.steps.len(), 1, "{receipt}");
        assert_eq!(plan.steps[0].action, "certify_argmin");
        assert!(receipt.contains("argmin"), "{receipt}");
        assert!(receipt.contains("grid 121"), "{receipt}");
        // Agreement with the host chain on the same site: one rewrite to the
        // min_by_key spelling, carrying an argmin certificate.
        let (out, rewritten, certificate) =
            crate::optimize::sort_then_first_certified(source, crate::optimize::rust_spell);
        assert_eq!(rewritten, 1, "{out}");
        assert!(out.contains("min_by_key"), "{out}");
        let certificate = certificate.expect("host certificate");
        assert!(certificate.receipt().contains("argmin"), "{certificate:?}");
        // Perturbed twins: each failed obligation refuses by name.
        for (guards, atom) in [
            (
                crate::egraph::Guards {
                    stable_sort: false,
                    ..all_guards()
                },
                "obligation(stable_sort)",
            ),
            (
                crate::egraph::Guards {
                    pure_key: false,
                    ..all_guards()
                },
                "obligation(pure_key)",
            ),
            (
                crate::egraph::Guards {
                    order_unobserved: false,
                    ..all_guards()
                },
                "obligation(order_unobserved)",
            ),
        ] {
            let refused = sort_first_code_inquiry("candidates", "|(_, length)| *length", guards);
            assert_eq!(
                refused.disconnect(),
                Some(&Disconnect::MissingPremise {
                    atom: atom.to_string()
                }),
                "{refused:?}"
            );
            assert!(
                matches!(
                    next_for(refused.disconnect().expect("disconnect")),
                    NextStep::Question(_)
                ),
                "{refused:?}"
            );
        }
    }

    #[test]
    fn reduction_code_inquiry_refuses_a_net_negative_abstraction() {
        let candidate = ReductionEvidence {
            site: "eu_total/big_total".into(),
            skeleton: "fold".into(),
            domain: true,
            restores: true,
            params: 1,
            group: 2,
            saved_lines: 4,
            delta_r_dist_bps: 0,
        };
        let outcome = reduction_code_inquiry(&candidate);
        assert!(matches!(outcome, CodeOutcome::Plan { .. }), "{outcome:?}");
        assert!(
            outcome.explain().contains("delta_r_dist=0bps"),
            "{outcome:?}"
        );
        // Lines shrink but distinctions grow: refused by name (rule 239).
        let net_negative = ReductionEvidence {
            params: 2,
            delta_r_dist_bps: -5000,
            ..candidate.clone()
        };
        let refused = reduction_code_inquiry(&net_negative);
        assert_eq!(
            refused.disconnect(),
            Some(&Disconnect::MissingPremise {
                atom: "delta_r_dist >= 0 bps (measured -5000)".into()
            }),
            "{refused:?}"
        );
        let glue = ReductionEvidence {
            skeleton: "seq".into(),
            domain: false,
            ..candidate.clone()
        };
        assert_eq!(
            reduction_code_inquiry(&glue).disconnect().map(|d| d.kind()),
            Some("missing_premise")
        );
        let no_shrink = ReductionEvidence {
            saved_lines: 0,
            ..candidate.clone()
        };
        let refused = reduction_code_inquiry(&no_shrink);
        assert!(
            matches!(refused.disconnect(), Some(Disconnect::MissingPremise { atom }) if atom.contains("projected_saving")),
            "{refused:?}"
        );
    }

    #[test]
    fn program_code_inquiry_assembles_or_names_the_missing_component() {
        let snake = program_code_inquiry(
            "a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls",
        );
        let CodeOutcome::Plan { plan, receipt } = &snake else {
            panic!("expected an assembled plan, got {snake:?}");
        };
        assert!(
            receipt.contains("5 derived, 3 template, 0 missing"),
            "{receipt}"
        );
        assert_eq!(plan.steps.last().expect("assemble").action, "assemble");
        // The game name selects nothing: the frobnicator assembles identically.
        let frobnicator = program_code_inquiry(
            "a 30x15 frobnicator that wraps, eats food, grows, keeps score, wasd controls",
        );
        let CodeOutcome::Plan { plan: other, .. } = &frobnicator else {
            panic!("expected an assembled plan, got {frobnicator:?}");
        };
        let actions = |plan: &crate::plan::Plan| -> Vec<String> {
            plan.steps.iter().map(|s| s.action.clone()).collect()
        };
        assert_eq!(actions(plan), actions(other));
        // A missing component surfaces as the generation gap, with one Next.
        let pong = program_code_inquiry(
            "a 40x20 pong with two paddles, a bouncing ball, keeps score, arrows",
        );
        let disconnect = pong.disconnect().expect("generation gap");
        assert_eq!(disconnect.kind(), "generation_gap");
        assert!(
            disconnect.explain().contains("motion")
                && disconnect.explain().contains("reflect a velocity"),
            "{disconnect:?}"
        );
        assert!(
            matches!(next_for(disconnect), NextStep::Question(_)),
            "{disconnect:?}"
        );
        // No grid is the same gap kind, named by the planner.
        let gridless = program_code_inquiry("a snake that wraps");
        assert_eq!(
            gridless.disconnect().map(|d| d.kind()),
            Some("generation_gap")
        );
    }
}
