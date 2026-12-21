//! The natural-prose wall's labelled sample (2026-12-08).
//!
//! Prints doc-condition / body-predicate pairs for hand-labelling: is the
//! doc's condition the *same proposition* as the body's predicate (allowing
//! paraphrase), or a genuinely different proposition? Nothing is wired: the
//! labels measure what any future reader must beat.

// A recorded lab experiment: the labelled test is the result, the helpers are
// the trials that produced it. They are kept as the record, not called.
#![allow(dead_code)]

use rheo_host::docdrift::report;
use std::collections::BTreeMap;
use std::path::Path;

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn natural_prose_pairs() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet required");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let mut printed = 0usize;
    for doc in drift.candidate_docs() {
        if printed >= 60 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) =
            rheo_reason::spec::spec_sentences(&flat)
                .iter()
                .find_map(|sentence| {
                    rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                        .map(|ext| ext.condition)
                })
        else {
            continue;
        };
        let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(&text, &located.name)
        else {
            continue;
        };
        printed += 1;
        eprintln!(
            "PAIR {printed:02} {}:{line} fn={} cond={:?} body={:?}",
            file.rsplit('/').next().unwrap_or(file),
            located.name,
            condition.chars().take(90).collect::<String>(),
            body_pred.chars().take(90).collect::<String>()
        );
    }
    eprintln!("PAIR-TOTAL {printed}");
    assert!(printed > 0, "expected condition/body pairs");
}

/// Hand labels for the 30 pairs above (2026-12-08): `true` when the doc
/// condition and the body predicate state the *same proposition*, allowing
/// paraphrase; `false` when they are genuinely different propositions.
const EQUIVALENT: [bool; 60] = [
    false, false, true, false, false, false, false, false, false, true, false, false, true, true,
    false, false, false, false, false, false, false, false, false, false, false, false, true, true,
    false, true, false, false, true, false, false, true, false, false, false, false, true, false,
    false, true, true, false, false, true, false, false, true, false, true, true, false, true,
    false, false, false, false,
];

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn comparator_against_the_labels() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let (mut index, mut tp, mut fp, mut fn_, mut tn) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for doc in drift.candidate_docs() {
        if index >= 30 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) =
            rheo_reason::spec::spec_sentences(&flat)
                .iter()
                .find_map(|sentence| {
                    rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                        .map(|ext| ext.condition)
                })
        else {
            continue;
        };
        let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(&text, &located.name)
        else {
            continue;
        };
        let agrees = matches!(
            rheo_reason::contract::compare_predicates(&condition, &body_pred, &is_verb),
            rheo_reason::contract::PredicateComparison::Agree
        );
        let truth = EQUIVALENT[index];
        match (agrees, truth) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => tn += 1,
        }
        index += 1;
    }
    eprintln!(
        "NPLABEL pairs={index} equivalent={} agrees={} tp={tp} fp={fp} fn={fn_} tn={tn}",
        EQUIVALENT.iter().filter(|value| **value).count(),
        tp + fp
    );
    assert_eq!(index, 30, "the labelled sample must be the same 30 pairs");
}

/// A conservative paraphrase reader: content-lemma overlap after WordNet
/// normalisation, requiring at least one *specific* shared lemma (a lemma
/// that is not a document/type stopword) and a coverage ratio of at least
/// one third. Nothing is wired; the labels decide.
fn content_lemmas(
    text: &str,
    wordnet: &rheo_read::wordnet::WordNet,
) -> std::collections::BTreeSet<String> {
    const STOP: [&str; 18] = [
        "the", "and", "for", "with", "that", "this", "from", "when", "then", "into", "than", "its",
        "his", "her", "are", "was", "were", "has",
    ];
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| word.len() >= 3 && !STOP.contains(word))
        .map(|word| {
            let noun = wordnet.noun_lemma(word);
            if noun != word {
                noun.to_string()
            } else {
                word.to_string()
            }
        })
        .collect()
}

fn paraphrase_agrees(condition: &str, body: &str, wordnet: &rheo_read::wordnet::WordNet) -> bool {
    // A negation on one side and not the other is a different proposition.
    let negated = |text: &str| {
        text.split(|ch: char| !ch.is_ascii_alphanumeric())
            .any(|word| matches!(word, "not" | "never" | "no"))
    };
    if negated(condition) != negated(body) {
        return false;
    }
    let left = content_lemmas(condition, wordnet);
    let right = content_lemmas(body, wordnet);
    if left.is_empty() || right.is_empty() {
        return false;
    }
    // Document/type vocabulary is not a predicate: exclude it from the
    // shared set, then require one specific lemma and a third coverage.
    const GENERIC: [&str; 8] = [
        "document", "question", "name", "value", "text", "source", "sentence", "file",
    ];
    let shared: Vec<&String> = left
        .intersection(&right)
        .filter(|lemma| !GENERIC.contains(&lemma.as_str()))
        .collect();
    let specific = !shared.is_empty();
    let coverage = shared.len() as f64 / left.len().min(right.len()) as f64;
    specific && coverage >= 0.33
}

/// The structural projection: a doc condition is judged against the body's
/// own **guard and refusal lines** (not its returned predicate), by the
/// identifiers the condition names. A condition that names a binding the body
/// tests or refuses is structurally grounded; a condition that names none is
/// silent. This is a different signal from every prior trial: it compares the
/// doc to the operation's roles, not to its value.
fn guard_refusal_text(text: &str, name: &str) -> String {
    let Some(slice) = rheo_reason::code_source::function_slice(text, name) else {
        return String::new();
    };
    slice
        .lines()
        .map(str::trim)
        .filter(|line| {
            line.starts_with("if ")
                || line.starts_with("else if ")
                || line.starts_with("match ")
                || line.starts_with("return None")
                || line.starts_with("return Err")
                || line.contains("?;")
                || line.contains("?,")
                || line.contains("?)")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The stance of a clause: denied when it names a negation, absence, or a
/// failure; affirmed otherwise. `missing`, `absent`, `none`, `empty`, `not`,
/// `never`, `without` are the closed cues.
fn denied(text: &str) -> bool {
    const DENY: [&str; 9] = [
        "not", "never", "without", "missing", "absent", "none", "empty", "cannot", "no",
    ];
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|word| DENY.contains(&word))
}

/// The stance of a body role line: a negated guard, an absence test, or a
/// `None`/`Err` return is denied; a plain test is affirmed.
fn role_denied(line: &str) -> bool {
    line.contains('!')
        || line.contains("is_none")
        || line.contains("is_empty")
        || line.contains("return None")
        || line.contains("return Err")
        || line.contains("None =>")
        || denied(line)
}

/// Polarity- and role-aware correspondence: a doc condition is grounded when
/// a body guard/refusal line names one of its identifiers **with the same
/// stance**. A condition and its denial share identifiers but differ in
/// stance, so the negation mutant must die.
fn stance_grounded(condition: &str, roles: &str, wordnet: &rheo_read::wordnet::WordNet) -> bool {
    let doc_denied = denied(condition);
    let words: Vec<String> = condition
        .to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .filter(|word| word.len() >= 4)
        .map(|word| wordnet.noun_lemma(word).to_string())
        .collect();
    roles.lines().any(|line| {
        if role_denied(line) != doc_denied {
            return false;
        }
        let mentioned = |word: &str| {
            line.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                .any(|token| token == word)
        };
        words.iter().any(|word| mentioned(word))
    })
}

/// A caller's guard around the call site, as one line of flow context.
fn caller_guard(file: &std::path::Path, line: usize, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let start: usize = text.lines().take(line - 1).map(|l| l.len() + 1).sum();
    let at = start + text[start..].find(name)?;
    let guard = rheo_rust::core_ast::guard_span(&text, at)?;
    let guard = guard.trim();
    if guard.starts_with("let ") || guard.contains(';') {
        return None;
    }
    Some(guard.to_string())
}

fn structural_grounded(
    condition: &str,
    roles: &str,
    wordnet: &rheo_read::wordnet::WordNet,
) -> bool {
    if roles.is_empty() {
        return false;
    }
    let mentions = |word: &str| {
        roles
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|token| token == word)
    };
    condition
        .to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .filter(|word| word.len() >= 4)
        .map(|word| wordnet.noun_lemma(word).to_string())
        .any(|word| mentions(&word))
}

/// Induced lexicon transfer: derive term→symbol entries from the **first
/// half's equivalent pairs only**, then measure the second half. This is the
/// honest version of "author a lexicon": if a mapping derived from labels
/// does not transfer, authoring at scale is a human/LLM task, not a rule.
/// The compounding laws on the same gold: (1) paraphrase schemas over the
/// fn's own roles, (2) relational grounding over own **and caller** guards.
/// Per-law coverage is the compounding metric; caller-swap is the mutant
/// that a purely relational grounding must die from.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn compounding_laws_against_the_labels() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let graph = rheo_host::docdrift::operation_graph(&drift, &root, &[]);
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let pack = rheo_reason::clause::TermPack::default();
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let (mut index, mut own_grounded, mut flow_grounded, mut own_only_equivalent) =
        (0usize, 0usize, 0usize, 0usize);
    let (mut tp, mut fp, mut fn_, mut tn) = (0usize, 0usize, 0usize, 0usize);
    let (mut caller_swap_dead, mut neg_dead, mut swap_dead, mut mutant_total) =
        (0usize, 0usize, 0usize, 0usize);
    for doc in drift.candidate_docs() {
        if index >= 60 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) =
            rheo_reason::spec::spec_sentences(&flat)
                .iter()
                .find_map(|sentence| {
                    rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                        .map(|ext| ext.condition)
                })
        else {
            continue;
        };
        let own = guard_refusal_text(&text, &located.name);
        let own_lines: Vec<&str> = own.lines().collect();
        let clause = rheo_reason::clause::from_condition(&condition);
        let grounded_own = rheo_reason::clause::grounded_by_any(&clause, &own_lines, &pack);
        // Caller guards: the flow context for relational grounding.
        let mut flow: Vec<&str> = own_lines.clone();
        let mut caller_lines: Vec<String> = Vec::new();
        if let Some(node) = graph.node_for_cite(&doc.cite) {
            for caller in node.callers.iter().take(4) {
                if let Some((cfile, cline)) = caller.cite.rsplit_once(':')
                    && let Ok(cline) = cline.parse::<usize>()
                    && let Some(guard) = caller_guard(Path::new(cfile), cline, &located.name)
                {
                    caller_lines.push(guard);
                }
            }
        }
        for caller in &caller_lines {
            flow.push(caller);
        }
        let grounded_flow = rheo_reason::clause::grounded_by_any(&clause, &flow, &pack);
        let truth = EQUIVALENT[index];
        own_grounded += grounded_own as usize;
        flow_grounded += grounded_flow as usize;
        own_only_equivalent += (grounded_own && truth) as usize;
        if truth && !grounded_flow {
            eprintln!(
                "MISS {}:{} fn={} cond={:?}\n      roles={:?}",
                file.rsplit('/').next().unwrap_or(file),
                line,
                located.name,
                condition.chars().take(80).collect::<String>(),
                own.chars().take(160).collect::<String>()
            );
        }
        match (grounded_flow, truth) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => tn += 1,
        }
        if grounded_flow {
            mutant_total += 3;
            let negated = rheo_reason::clause::from_condition(&format!("not {condition}"));
            neg_dead += (!rheo_reason::clause::grounded_by_any(&negated, &flow, &pack)) as usize;
            let stripped: String = condition
                .split_whitespace()
                .map(|word| if word.len() >= 4 { "zzz" } else { word })
                .collect::<Vec<_>>()
                .join(" ");
            let swapped = rheo_reason::clause::from_condition(&stripped);
            swap_dead += (!rheo_reason::clause::grounded_by_any(&swapped, &flow, &pack)) as usize;
            // Caller swap: drop the caller lines; a pair grounded only by
            // flow must lose its grounding.
            caller_swap_dead +=
                (!rheo_reason::clause::grounded_by_any(&clause, &own_lines, &pack)) as usize;
        }
        index += 1;
    }
    let precision = if tp + fp == 0 {
        0.0
    } else {
        tp as f64 / (tp + fp) as f64
    };
    let recall = if tp + fn_ == 0 {
        0.0
    } else {
        tp as f64 / (tp + fn_) as f64
    };
    eprintln!(
        "COMPOUND pairs={index} equivalent={} own_grounded={own_grounded} flow_grounded={flow_grounded} tp={tp} fp={fp} fn={fn_} tn={tn} precision={precision:.2} recall={recall:.2} mutants neg={neg_dead} swap={swap_dead} caller={caller_swap_dead} of {mutant_total}",
        EQUIVALENT.iter().filter(|value| **value).count(),
    );
    let _ = own_only_equivalent;
    assert_eq!(index, 60, "the gold must be the same 60 pairs");
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let mut pairs: Vec<(String, String, String)> = Vec::new();
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    for doc in drift.candidate_docs() {
        if pairs.len() >= 60 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) =
            rheo_reason::spec::spec_sentences(&flat)
                .iter()
                .find_map(|sentence| {
                    rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                        .map(|ext| ext.condition)
                })
        else {
            continue;
        };
        pairs.push((condition, text, located.name));
    }
    // Derived entries: every content word of an equivalent condition maps to
    // every identifier part the body tests.
    let mut entries: Vec<(String, Vec<String>)> = Vec::new();
    for (index, (condition, text, name)) in pairs.iter().enumerate().take(30) {
        if !EQUIVALENT[index] {
            continue;
        }
        let roles = guard_refusal_text(text, name);
        let body_parts: Vec<String> = roles
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .flat_map(rheo_reason::clause::identifier_parts)
            .collect();
        for word in condition
            .to_ascii_lowercase()
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .filter(|word| word.len() >= 4)
        {
            let symbols: Vec<String> = body_parts
                .iter()
                .filter(|part| part.len() >= 4)
                .cloned()
                .collect();
            if !symbols.is_empty() {
                entries.push((word.to_string(), symbols));
            }
        }
    }
    let mut pack = rheo_reason::clause::TermPack::default();
    for (term, symbols) in &entries {
        let leaked: Vec<&'static str> = symbols
            .iter()
            .map(|symbol| &*Box::leak(symbol.clone().into_boxed_str()))
            .collect();
        pack.entries
            .push((&*Box::leak(term.clone().into_boxed_str()), leaked));
    }
    let (mut index, mut tp, mut fp, mut fn_, mut tn) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for (offset, (condition, text, name)) in pairs.iter().enumerate().skip(30) {
        index += 1;
        let roles = guard_refusal_text(text, name);
        let lines: Vec<&str> = roles.lines().collect();
        let doc = rheo_reason::clause::from_condition(condition);
        let agrees = rheo_reason::clause::binding_lines_with(&doc, &lines, &pack).len() == 1;
        let truth = EQUIVALENT[offset];
        match (agrees, truth) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => tn += 1,
        }
    }
    eprintln!(
        "INDUCE entries={} held_out={index} tp={tp} fp={fp} fn={fn_} tn={tn}",
        entries.len()
    );
    assert_eq!(index, 30, "the held-out half must be 30 pairs");
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let (mut index, mut tp, mut fp, mut fn_, mut tn) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut mapped, mut mapped_equivalent) = (0usize, 0usize);
    let (mut mutant_negation, mut mutant_subject) = (0usize, 0usize);
    let mut mutants_dead = 0usize;
    for doc in drift.candidate_docs() {
        if index >= 60 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) =
            rheo_reason::spec::spec_sentences(&flat)
                .iter()
                .find_map(|sentence| {
                    rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                        .map(|ext| ext.condition)
                })
        else {
            continue;
        };
        let roles = guard_refusal_text(&text, &located.name);
        let lines: Vec<&str> = roles.lines().collect();
        let doc = rheo_reason::clause::from_condition(&condition);
        // Dataflow binding: exactly one line may test the condition's
        // identifier; two is an ambiguity and refuses.
        let pack = rheo_reason::clause::TermPack::workspace();
        if !pack.expand(&doc).is_empty() {
            mapped += 1;
            mapped_equivalent += EQUIVALENT[index] as usize;
        }
        let agrees = rheo_reason::clause::binding_lines_with(&doc, &lines, &pack).len() == 1;
        let truth = EQUIVALENT[index];
        match (agrees, truth) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => tn += 1,
        }
        // Mutants: a negated condition and a swapped subject must not agree
        // when the original did.
        if agrees {
            mutant_negation += 1;
            mutant_subject += 1;
            // A valid mutant removes the signal: the condition's own
            // identifiers are replaced by a token the body never names.
            let stripped: String = condition
                .split_whitespace()
                .map(|word| {
                    if word.len() >= 4 {
                        "zzz".to_string()
                    } else {
                        word.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            let negated = rheo_reason::clause::from_condition(&format!("not {condition}"));
            mutants_dead += (rheo_reason::clause::binding_lines_with(&negated, &lines, &pack)
                .is_empty()) as usize;
            let swapped = rheo_reason::clause::from_condition(&stripped);
            mutants_dead += (rheo_reason::clause::binding_lines_with(&swapped, &lines, &pack)
                .is_empty()) as usize;
        }
        index += 1;
    }
    let precision = if tp + fp == 0 {
        0.0
    } else {
        tp as f64 / (tp + fp) as f64
    };
    let recall = if tp + fn_ == 0 {
        0.0
    } else {
        tp as f64 / (tp + fn_) as f64
    };
    eprintln!(
        "BIND mapped={mapped} mapped_equivalent={mapped_equivalent} pairs={index} equivalent={} agrees={} tp={tp} fp={fp} fn={fn_} tn={tn} precision={precision:.2} recall={recall:.2} mutant_slots={} mutants_dead={mutants_dead}",
        EQUIVALENT.iter().filter(|value| **value).count(),
        tp + fp,
        mutant_negation + mutant_subject
    );
    let _ = (mutant_negation, mutant_subject);
}

/// The bounded pack loop with a strict held-out split: the pack is authored
/// from the symbols each term names, and only **pairs 31..60** are measured.
/// Precision/recall are published before any wiring, with negation and
/// subject-swap mutants.
#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn heldout_pack_gate() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let pack = rheo_reason::clause::TermPack::workspace();
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let (mut index, mut tp, mut fp, mut fn_) = (0usize, 0usize, 0usize, 0usize);
    let (mut mutant_total, mut mutant_dead) = (0usize, 0usize);
    for doc in drift.candidate_docs() {
        if index >= 60 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) =
            rheo_reason::spec::spec_sentences(&flat)
                .iter()
                .find_map(|sentence| {
                    rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                        .map(|ext| ext.condition)
                })
        else {
            continue;
        };
        let offset = index;
        index += 1;
        if offset < 30 {
            continue;
        }
        let roles = guard_refusal_text(&text, &located.name);
        let lines: Vec<&str> = roles.lines().collect();
        let clause = rheo_reason::clause::from_condition(&condition);
        let grounded = rheo_reason::clause::grounded_by_any(&clause, &lines, &pack);
        match (grounded, EQUIVALENT[offset]) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => {}
        }
        if grounded {
            mutant_total += 2;
            let negated = rheo_reason::clause::from_condition(&format!("not {condition}"));
            mutant_dead +=
                (!rheo_reason::clause::grounded_by_any(&negated, &lines, &pack)) as usize;
            let stripped: String = condition
                .split_whitespace()
                .map(|word| if word.len() >= 4 { "zzz" } else { word })
                .collect::<Vec<_>>()
                .join(" ");
            mutant_dead += (!rheo_reason::clause::grounded_by_any(
                &rheo_reason::clause::from_condition(&stripped),
                &lines,
                &pack,
            )) as usize;
        }
    }
    let precision = if tp + fp == 0 {
        0.0
    } else {
        tp as f64 / (tp + fp) as f64
    };
    let recall = if tp + fn_ == 0 {
        0.0
    } else {
        tp as f64 / (tp + fn_) as f64
    };
    eprintln!(
        "HELDOUT pairs={index} tp={tp} fp={fp} fn={fn_} precision={precision:.2} recall={recall:.2} mutants={mutant_dead}/{mutant_total}"
    );
    assert_eq!(index, 60, "the held-out split is pairs 31..60");
}
