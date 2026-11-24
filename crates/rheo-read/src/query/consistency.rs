//! The state-consistency algebra: one law over states, polarity, and time.
//!
//! A document reduces to a set of *state attributions* (`Fact`) and *events*
//! (`Event`). A `Fact` says a subject is (or is not) in a state; an `Event`
//! says a subject entered a state at a time. Contradiction is a subject
//! required to be in a state that a prior event ended, or in a state and its
//! negation. The algebra knows only states, antonymy, years, and one existence
//! state; event meaning lives in [`crate::state`].

use std::collections::{BTreeMap, BTreeSet};

use crate::query::reply::{Contrast, Evidence, Inconsistency, TemporalConflict};
use crate::state;
use crate::wordnet::WordNet;

pub struct Fact {
    pub subject: String,
    pub state: String,
    pub polarity: bool,
    pub year: Option<u32>,
    pub page: usize,
    pub sentence: String,
}

pub struct Event {
    pub subject: String,
    pub result: String,
    pub verb: String,
    pub year: Option<u32>,
    pub page: usize,
    pub sentence: String,
}

pub struct Analysis {
    pub pairs: Vec<Inconsistency>,
    pub temporal: Vec<TemporalConflict>,
    pub contrasts: Vec<Contrast>,
}

fn evidence(page: usize, sentence: &str) -> Evidence {
    let proof = rheo_reason::reader_cert::source_proof(page, sentence);
    Evidence {
        page,
        quote: sentence.to_string(),
        id: Some(proof.clone()),
        proof: Some(proof),
    }
}

type Citation = (usize, String);
type PolarityMap = BTreeMap<(String, String), (Option<Citation>, Option<Citation>)>;

pub fn analyze(facts: Vec<Fact>, events: Vec<Event>, wordnet: &WordNet) -> Analysis {
    // 1. Polarity: a subject cannot be in a state and its negation.
    let mut polarity: PolarityMap = BTreeMap::new();
    for fact in &facts {
        let entry = polarity
            .entry((fact.subject.clone(), fact.state.clone()))
            .or_default();
        let slot = if fact.polarity {
            &mut entry.0
        } else {
            &mut entry.1
        };
        if slot.is_none() {
            *slot = Some((fact.page, fact.sentence.clone()));
        }
    }
    let mut pairs = Vec::new();
    for (positive, negative) in polarity.values() {
        if let (Some((page, sentence)), Some((negative_page, negative_sentence))) =
            (positive, negative)
        {
            pairs.push(Inconsistency {
                positive: evidence(*page, sentence),
                negative: evidence(*negative_page, negative_sentence),
            });
        }
    }
    // 2. Requirements: an event ends its pre-state and every assertion
    //    presupposes existence. A later assertion that requires a state ended
    //    earlier, with no restart, is a temporal conflict.
    let mut ended: BTreeMap<(String, String), Vec<Ending>> = BTreeMap::new();
    let mut started: BTreeMap<(String, String), Vec<u32>> = BTreeMap::new();
    for event in &events {
        if let Some(year) = event.year {
            started
                .entry((event.subject.clone(), event.result.clone()))
                .or_default()
                .push(year);
            if let Some(pre) = state::pre_state(&event.result, wordnet) {
                ended
                    .entry((event.subject.clone(), pre))
                    .or_default()
                    .push(Ending {
                        year,
                        terminal: event.result == state::TERMINAL,
                        page: event.page,
                        sentence: event.sentence.clone(),
                    });
            }
        }
    }

    // Every positive assertion (with a year) presupposes existence, and every
    // event also requires its pre-state.
    let mut requirements: Vec<(String, String, String, u32, usize, String)> = Vec::new();
    for fact in &facts {
        if fact.polarity
            && let Some(year) = fact.year
        {
            requirements.push((
                fact.subject.clone(),
                state::EXISTENCE.to_string(),
                fact.state.clone(),
                year,
                fact.page,
                fact.sentence.clone(),
            ));
        }
    }
    for event in &events {
        if let Some(year) = event.year {
            let mut states = vec![state::EXISTENCE.to_string()];
            if let Some(pre) = state::pre_state(&event.result, wordnet)
                && !states.contains(&pre)
            {
                states.push(pre);
            }
            for required in states {
                requirements.push((
                    event.subject.clone(),
                    required,
                    event.verb.clone(),
                    year,
                    event.page,
                    event.sentence.clone(),
                ));
            }
        }
    }

    let mut temporal = Vec::new();
    let mut seen: BTreeSet<(String, String, u32, u32, usize, usize)> = BTreeSet::new();
    for (subject, required, label, year, page, sentence) in &requirements {
        let Some(endings) = ended.get(&(subject.clone(), required.clone())) else {
            continue;
        };
        for ending in endings {
            if ending.year >= *year {
                continue;
            }
            let restarted = !ending.terminal
                && started
                    .get(&(subject.clone(), required.clone()))
                    .is_some_and(|years| {
                        years
                            .iter()
                            .any(|start| *start > ending.year && *start < *year)
                    });
            if restarted {
                continue;
            }
            let key = (
                subject.clone(),
                required.clone(),
                ending.year,
                *year,
                ending.page,
                *page,
            );
            if !seen.insert(key) {
                continue;
            }
            temporal.push(TemporalConflict {
                subject: subject.clone(),
                event: label.clone(),
                state: required.clone(),
                basis: "declared state profile".to_string(),
                earlier_year: ending.year,
                later_year: *year,
                earlier: evidence(ending.page, &ending.sentence),
                later: evidence(*page, sentence),
            });
        }
    }

    // 3. Narrative contrast: same subject, different state, a contrast marker
    //    in the later sentence. A note, never a hard count.
    let mut by_subject: BTreeMap<String, Vec<&Fact>> = BTreeMap::new();
    for fact in &facts {
        if fact.polarity {
            by_subject
                .entry(fact.subject.clone())
                .or_default()
                .push(fact);
        }
    }
    let mut contrasts = Vec::new();
    let mut seen_contrast: BTreeSet<(String, usize, String, usize, String)> = BTreeSet::new();
    for (subject, rows) in &by_subject {
        for first in rows {
            for second in rows {
                if first.page >= second.page
                    || first.state == second.state
                    || !super::contrast_marker(&second.sentence)
                {
                    continue;
                }
                let key = (
                    subject.clone(),
                    first.page,
                    first.sentence.clone(),
                    second.page,
                    second.sentence.clone(),
                );
                if seen_contrast.insert(key) {
                    contrasts.push(Contrast {
                        subject: subject.clone(),
                        first: evidence(first.page, &first.sentence),
                        second: evidence(second.page, &second.sentence),
                    });
                }
            }
        }
    }

    Analysis {
        pairs,
        temporal,
        contrasts,
    }
}

struct Ending {
    year: u32,
    terminal: bool,
    page: usize,
    sentence: String,
}
