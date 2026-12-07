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
            .find_map(|prefix| segment.strip_prefix(prefix))
            .map(str::trim)
            .filter(|phrase| plausible_term(phrase))
    })?;
    let choice_segment = segments
        .iter()
        .find(|segment| segment.contains("should i "))?;
    let after = choice_segment
        .split_once("should i ")?
        .1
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
}
