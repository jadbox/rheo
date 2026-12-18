//! Conservative sentence patterns over tokens: definitions, active/passive
//! relations, and explicit negation. Each parse carries a page and sentence
//! span. Multiple parses are kept; the gate decides.

use crate::closure::{is_auxiliary, is_determiner, is_pronoun};
use crate::reader::{pages, sentences, stopword, tokenize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PatternParse {
    pub page: usize,
    /// The source sentence, the clause's provenance parent.
    pub sentence: String,
    /// The clause this parse reads; equal to `sentence` when the sentence is
    /// one clause. A claim's identity is the clause, not its parent sentence.
    pub clause: String,
    pub pattern: String,
    pub subject: String,
    pub verb: String,
    pub object: String,
    pub negative: bool,
    pub roles: BTreeMap<String, String>,
}

pub fn parse_text(text: &str, verbs: &BTreeSet<String>) -> Vec<PatternParse> {
    parse_text_with(text, verbs, None)
}

/// Parse with the lexicon's noun morphology, so a noun that is also a verb
/// form is not automatically the clause's matrix verb.
pub fn parse_text_with_wordnet(
    text: &str,
    verbs: &BTreeSet<String>,
    wordnet: &crate::wordnet::WordNet,
) -> Vec<PatternParse> {
    parse_text_with(text, verbs, Some(wordnet))
}

fn parse_text_with(
    text: &str,
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Vec<PatternParse> {
    // Sentences parse independently; contiguous chunks run in parallel and
    // concatenate in document order, so the parse vector is identical to
    // the sequential pass at any thread count.
    let mut work: Vec<(usize, String)> = Vec::new();
    for page in pages(text) {
        for sentence in sentences(&page.text) {
            work.push((page.number, sentence));
        }
    }
    let threads = rheo_effect::max_threads();
    if threads <= 1 || work.len() < 256 {
        return work
            .iter()
            .flat_map(|(page, sentence)| parse_sentence_with(sentence, *page, verbs, nouns))
            .collect();
    }
    let chunk = work.len().div_ceil(threads);
    let mut parts: Vec<Vec<PatternParse>> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for piece in work.chunks(chunk) {
            handles.push(scope.spawn(move || {
                piece
                    .iter()
                    .flat_map(|(page, sentence)| parse_sentence_with(sentence, *page, verbs, nouns))
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            parts.push(handle.join().expect("parse worker"));
        }
    });
    parts.concat()
}

pub fn parse_sentence(sentence: &str, page: usize, verbs: &BTreeSet<String>) -> Vec<PatternParse> {
    parse_sentence_with(sentence, page, verbs, None)
}

/// The frame verbs that introduce a complement clause: a closed table, not a
/// mechanism. `admitted` is the authors' assertion; `candidate` is a proposal,
/// an attitude, or a report attributed to someone else.
const FRAME_TABLE: &[(&str, &str)] = &[
    ("say", "admitted"),
    ("state", "admitted"),
    ("note", "admitted"),
    ("observe", "admitted"),
    ("show", "admitted"),
    ("mean", "admitted"),
    ("know", "admitted"),
    ("find", "admitted"),
    ("conclude", "admitted"),
    ("follow", "admitted"),
    ("imply", "candidate"),
    ("propose", "candidate"),
    ("suggest", "candidate"),
    ("suppose", "candidate"),
    ("assume", "candidate"),
    ("believe", "candidate"),
    ("think", "candidate"),
    ("expect", "candidate"),
    ("hope", "candidate"),
    ("claim", "candidate"),
    ("argue", "candidate"),
    ("maintain", "candidate"),
    ("regard", "candidate"),
    ("consider", "candidate"),
    ("imagine", "candidate"),
    ("wonder", "candidate"),
];

/// A frame token's base form. A closed irregular map plus the table; a token
/// outside it is not a frame.
fn frame_lemma(token: &str) -> Option<&'static str> {
    let lower = token.to_ascii_lowercase();
    let base = match lower.as_str() {
        "said" | "says" => "say",
        "stated" | "states" => "state",
        "noted" | "notes" => "note",
        "observed" | "observes" => "observe",
        "shown" | "shows" => "show",
        "meant" | "means" => "mean",
        "knew" | "known" | "knows" => "know",
        "found" | "finds" => "find",
        "concluded" | "concludes" => "conclude",
        "followed" | "follows" | "following" => "follow",
        "implied" | "implies" | "implying" => "imply",
        "proposed" | "proposes" => "propose",
        "suggested" | "suggests" => "suggest",
        "supposed" | "supposes" => "suppose",
        "assumed" | "assumes" => "assume",
        "believed" | "believes" => "believe",
        "thought" | "thinks" => "think",
        "expected" | "expects" => "expect",
        "hoped" | "hopes" => "hope",
        "claimed" | "claims" => "claim",
        "argued" | "argues" => "argue",
        "maintained" | "maintains" => "maintain",
        "regarded" | "regards" => "regard",
        "considered" | "considers" => "consider",
        "imagined" | "imagines" | "imagining" => "imagine",
        "wondered" | "wonders" | "wondering" => "wonder",
        "saying" => "say",
        "stating" => "state",
        "noting" => "note",
        "observing" => "observe",
        "showing" => "show",
        "meaning" => "mean",
        "knowing" => "know",
        "finding" => "find",
        "concluding" => "conclude",
        "proposing" => "propose",
        "suggesting" => "suggest",
        "supposing" => "suppose",
        "assuming" => "assume",
        "believing" => "believe",
        "thinking" => "think",
        "expecting" => "expect",
        "hoping" => "hope",
        "claiming" => "claim",
        "arguing" => "argue",
        "maintaining" => "maintain",
        "regarding" => "regard",
        "considering" => "consider",
        other => {
            return FRAME_TABLE
                .iter()
                .find(|(name, _)| *name == other)
                .map(|(name, _)| *name);
        }
    };
    FRAME_TABLE
        .iter()
        .find(|(name, _)| *name == base)
        .map(|(name, _)| *name)
}

fn frame_tier(lemma: &str) -> &'static str {
    FRAME_TABLE
        .iter()
        .find(|(base, _)| *base == lemma)
        .map(|(_, tier)| *tier)
        .unwrap_or("candidate")
}

fn factive_frame(token: &str) -> bool {
    matches!(
        token.to_ascii_lowercase().as_str(),
        "clear" | "evident" | "obvious" | "true" | "known"
    )
}

/// The matrix/complement split at a complementizer `that`: the complement is a
/// full clause. A `that` after a noun (`the fact that ...`) is a relative
/// pronoun, not this law; the trigger filter rejects it.
fn split_complement(sentence: &str) -> Option<(String, String)> {
    let lower = sentence.to_ascii_lowercase();
    for marker in [" that ", " that,", " that;"] {
        if let Some(at) = lower.find(marker) {
            return Some((
                sentence[..at].to_string(),
                sentence[at + marker.len()..].to_string(),
            ));
        }
    }
    None
}

/// A contrast subordinator (`while`/`whereas`) is a clause boundary when both
/// sides are non-empty.
fn split_coordination(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    for marker in [" while ", " whereas "] {
        if let Some(at) = lower.find(marker) {
            let left = text[..at].trim();
            let right = text[at + marker.len()..].trim();
            if !left.is_empty() && !right.is_empty() {
                return vec![left.to_string(), right.to_string()];
            }
        }
    }
    vec![text.to_string()]
}

/// A relative clause after the complement's object is a postmodifier; the
/// matrix before it is the claim.
fn split_relative(text: &str) -> Option<&str> {
    let lower = text.to_ascii_lowercase();
    for marker in [" that ", " which ", " who "] {
        if let Some(at) = lower.find(marker) {
            let before = text[..at].trim();
            if !before.is_empty() {
                return Some(before);
            }
        }
    }
    None
}

/// `We say that S` states S; a proposal or an attributed report is a
/// candidate. The complement is the claim, the sentence is its provenance.
fn complement_frame(
    sentence: &str,
    page: usize,
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Option<Vec<PatternParse>> {
    if sentence.contains(['"', '\u{201c}', '\u{201d}']) {
        return None;
    }
    let (matrix, complement) = split_complement(sentence)?;
    let matrix_tokens = tokenize(&matrix);
    let trigger = matrix_tokens
        .iter()
        .rev()
        .find(|token| frame_lemma(token.as_str()).is_some() || factive_frame(token.as_str()))?;
    let lemma = frame_lemma(trigger);
    let factive = factive_frame(trigger);
    if lemma.is_none() && !factive {
        return None;
    }
    // A negated or hedged frame does not assert the complement.
    if matrix_tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "neither" | "nor" | "may" | "might" | "could" | "would"
        )
    }) {
        return None;
    }
    let complement = complement.trim_end_matches(['.', '!', '?']).trim();
    let complement_tokens = tokenize(complement);
    if complement_tokens.len() < 2 {
        return None;
    }
    let has_verb = complement_tokens
        .iter()
        .any(|token| is_copula_token(token) || is_auxiliary(token) || verbs.contains(token));
    if !has_verb {
        return None;
    }
    // The voice: first-person plural is the authors; an impersonal factive or
    // `it follows` is the authors; anything else is attributed to another.
    let authors = matrix_tokens
        .iter()
        .any(|token| matches!(token.as_str(), "we" | "us" | "our" | "i" | "my"))
        || (matrix_tokens.first().map(String::as_str) == Some("it")
            && (factive || lemma == Some("follow")));
    // The weakest frame in the matrix wins: "what we are proposing ... and
    // say that ..." is a proposal, not an assertion.
    let weakest = matrix_tokens
        .iter()
        .any(|token| frame_lemma(token).is_some_and(|lemma| frame_tier(lemma) == "candidate"));
    let tier = if !authors || weakest {
        "candidate"
    } else if factive {
        "admitted"
    } else {
        frame_tier(lemma?)
    };
    // The complement's coordinated clauses are all claims; a relative clause
    // inside a clause is a postmodifier, so the clause is truncated there. A
    // contrast subordinator (`while`/`whereas`) is a clause boundary.
    let mut parses = Vec::new();
    for clause in split_clauses(complement, verbs) {
        for part in split_coordination(&clause) {
            let matrix = split_relative(&part).unwrap_or(&part);
            parses.extend(parse_clause(sentence, matrix, page, verbs, nouns));
        }
    }
    if parses.is_empty() {
        return None;
    }
    for parse in &mut parses {
        parse
            .roles
            .insert("frame".to_string(), lemma.unwrap_or("factive").to_string());
        parse.roles.insert(
            "voice".to_string(),
            if authors { "authors" } else { "attributed" }.to_string(),
        );
        parse.roles.insert("tier".to_string(), tier.to_string());
    }
    Some(parses)
}

pub fn parse_sentence_with_wordnet(
    sentence: &str,
    page: usize,
    verbs: &BTreeSet<String>,
    wordnet: &crate::wordnet::WordNet,
) -> Vec<PatternParse> {
    parse_sentence_with(sentence, page, verbs, Some(wordnet))
}

fn parse_sentence_with(
    sentence: &str,
    page: usize,
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Vec<PatternParse> {
    if let Some(parses) = dictionary_definitions(sentence, page, verbs, nouns) {
        return parses;
    }
    // The frame's complement is the claim; the sentence (with the frame) is
    // its provenance. A proposal or an attributed report is a candidate.
    if let Some(parses) = complement_frame(sentence, page, verbs, nouns) {
        return parses;
    }
    let clauses = split_clauses(sentence, verbs);
    if clauses.len() > 1 {
        return clauses
            .into_iter()
            .flat_map(|clause| parse_clause(sentence, &clause, page, verbs, nouns))
            .collect();
    }
    parse_clause(sentence, sentence, page, verbs, nouns)
}

/// Closed part-of-speech abbreviations that may follow a dictionary
/// headword (`abdomen (ab-dom-in) n. ...`). A table, not a branch: the
/// segmentation suppression in `reader.rs` reads the same rows.
pub(crate) const DICTIONARY_POS: &[&str] = &[
    "n", "adj", "v", "adv", "abbr", "pl", "sing", "pref", "suff", "num", "pron", "prep", "conj",
    "interj",
];

/// Whether a span is only a dictionary headword list (`hyperplas'tic`,
/// `hyperpnea, hyperpnoea`): the segmentation tier that keeps a bare-period
/// head attached to its entry instead of splitting it off as its own span.
pub(crate) fn dictionary_head_only(span: &str) -> bool {
    let tokens = tokenize(span);
    if tokens.is_empty() || tokens.len() > 3 {
        return false;
    }
    // A list marker (`2.`) is not a headword.
    if !tokens
        .iter()
        .all(|token| token.chars().any(|c| c.is_alphabetic()))
    {
        return false;
    }
    if is_determiner(&tokens[0]) || is_pronoun(&tokens[0]) || particular_subject(&tokens) {
        return false;
    }
    tokens
        .iter()
        .all(|token| !is_auxiliary(token) && !is_copula_token(token) && !is_clause_marker(token))
}

/// Whether a span prefix already carries a finite verb (copula or
/// auxiliary): segmentation uses it to tell an entry's bracketed etymology
/// (after the headword, before any verb) from editorial brackets deep in a
/// prose sentence.
pub(crate) fn span_has_finite_verb(span: &str) -> bool {
    tokenize(span)
        .iter()
        .any(|token| is_copula_token(token) || is_auxiliary(token))
}

/// A stem check for inflected verb forms against the lemma set: regular
/// `-ing`/`-ed`/`-s` inflection tries the lemma and its `+e`/`y` rewrites.
fn verb_stem_in(token: &str, verbs: &BTreeSet<String>) -> bool {
    if verbs.contains(token) {
        return true;
    }
    let mut stems: Vec<String> = Vec::new();
    if let Some(base) = token.strip_suffix("ing") {
        stems.push(base.to_string());
        stems.push(format!("{base}e"));
    }
    if let Some(base) = token.strip_suffix("ied") {
        stems.push(format!("{base}y"));
    } else if let Some(base) = token.strip_suffix("ed") {
        stems.push(base.to_string());
        stems.push(format!("{base}e"));
    }
    if let Some(base) = token.strip_suffix("ies") {
        stems.push(format!("{base}y"));
    } else if let Some(base) = token.strip_suffix("es") {
        stems.push(base.to_string());
    }
    if let Some(base) = token.strip_suffix('s') {
        stems.push(base.to_string());
    }
    stems.iter().any(|stem| verbs.contains(stem))
}

/// A dictionary entry reads as a definition claim: `headword (pronunciation)
/// [etymology] pos. Fragment.` states `headword is Fragment`. The pattern is
/// `dictionary_definition`, not `definition`: the fragment is a
/// genus-differentia description, not a kind term, so it must never seed a
/// class chain. The arm works on the raw sentence (original case, brackets
/// intact) because tokenization drops exactly the evidence that marks an
/// entry. At least one marker is required — a bracket group, a POS token, an
/// all-caps head, or a bare-period head — and the fragment must be verbless:
/// a finite fragment is prose, not an entry.
fn dictionary_definitions(
    sentence: &str,
    page: usize,
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Option<Vec<PatternParse>> {
    let text = sentence.trim().trim_end_matches(['.', '!', '?']);
    if text.is_empty() {
        return None;
    }
    // Surface tokens with byte offsets (whitespace split).
    let mut tokens: Vec<(usize, usize, &str)> = Vec::new();
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next()?;
        if ch.is_whitespace() {
            i += ch.len_utf8();
            continue;
        }
        let start = i;
        while i < text.len() {
            let ch = text[i..].chars().next()?;
            if ch.is_whitespace() {
                break;
            }
            i += ch.len_utf8();
        }
        tokens.push((start, i, &text[start..i]));
    }
    if tokens.is_empty() {
        return None;
    }
    let is_pos = |surface: &str| -> Option<String> {
        if !surface.ends_with('.') {
            return None;
        }
        let lower = surface.trim_end_matches('.').to_ascii_lowercase();
        DICTIONARY_POS.contains(&lower.as_str()).then_some(lower)
    };
    // Heads: comma-separated parts until a bracket group, a POS token, or a
    // bare-period head end.
    let mut head_parts: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut pos_token: Option<String> = None;
    let mut bare_period = false;
    let mut idx = 0usize;
    // An all-caps first token is the whole head (`ABG arterial blood gas.`):
    // the rest of the sentence is the fragment, not more head words.
    let caps_head = tokens.first().is_some_and(|(_, _, surface)| {
        surface.len() >= 2 && surface.chars().all(|c| c.is_ascii_uppercase())
    });
    if caps_head {
        head_parts.push(tokens[0].2.trim_end_matches(',').to_string());
        idx = 1;
    }
    while !caps_head && idx < tokens.len() {
        let surface = tokens[idx].2;
        if surface.starts_with('(') || surface.starts_with('[') {
            break;
        }
        if let Some(pos) = is_pos(surface) {
            if current.is_empty() {
                return None;
            }
            pos_token = Some(pos);
            idx += 1;
            break;
        }
        if surface.ends_with('.') {
            bare_period = true;
            let word = surface.trim_end_matches('.');
            if !word.is_empty() {
                current.push(word);
            }
            idx += 1;
            break;
        }
        let comma = surface.ends_with(',');
        let word = surface.trim_end_matches([',', ';', ':']);
        if !word.is_empty() {
            current.push(word);
        }
        idx += 1;
        if comma {
            if current.is_empty() || head_parts.len() >= 3 {
                return None;
            }
            head_parts.push(current.join(" "));
            current.clear();
        }
    }
    if !current.is_empty() {
        head_parts.push(current.join(" "));
    }
    if head_parts.is_empty() || head_parts.len() > 3 {
        return None;
    }
    // Bracket groups: balanced `(...)` pronunciation or `[...]` etymology.
    // A parenthesized year/citation `(1960)` is not a pronunciation group.
    let mut groups = 0usize;
    while idx < tokens.len() && pos_token.is_none() && !bare_period {
        let (start, _, surface) = tokens[idx];
        let open = surface.chars().next()?;
        if open != '(' && open != '[' {
            break;
        }
        let mut stack: Vec<char> = Vec::new();
        let mut j = start;
        let content_start = start + open.len_utf8();
        let mut content_end = None;
        while j < text.len() {
            let ch = text[j..].chars().next()?;
            match ch {
                '(' | '[' => stack.push(ch),
                ')' | ']' => {
                    let want = if ch == ')' { '(' } else { '[' };
                    if stack.last() != Some(&want) {
                        return None;
                    }
                    stack.pop();
                    j += ch.len_utf8();
                    if stack.is_empty() {
                        content_end = Some(j - ch.len_utf8());
                        break;
                    }
                    continue;
                }
                _ => {}
            }
            j += ch.len_utf8();
        }
        let content_end = content_end?;
        let content = &text[content_start..content_end];
        let marked = if open == '(' {
            content
                .chars()
                .any(|c| c.is_lowercase() || c == '\'' || c == '’')
        } else {
            content.chars().any(|c| c.is_alphabetic())
        };
        if !marked {
            return None;
        }
        groups += 1;
        if groups > 3 {
            return None;
        }
        if text[j..].starts_with('.') {
            j += 1;
        }
        while idx < tokens.len() && tokens[idx].0 < j {
            idx += 1;
        }
        if idx < tokens.len() {
            let next = tokens[idx].2;
            if let Some(pos) = is_pos(next) {
                pos_token = Some(pos);
                idx += 1;
                break;
            }
            if next.starts_with('(') || next.starts_with('[') {
                continue;
            }
        }
        break;
    }
    // Head validation.
    for part in &head_parts {
        let words = tokenize(part);
        if words.is_empty() || words.len() > 3 {
            return None;
        }
        if is_determiner(&words[0]) || is_pronoun(&words[0]) || particular_subject(&words) {
            return None;
        }
        if words
            .iter()
            .any(|word| is_auxiliary(word) || is_copula_token(word) || is_clause_marker(word))
        {
            return None;
        }
        if !part.split_whitespace().all(|word| {
            word.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '\'' | '’' | '-'))
        }) {
            return None;
        }
    }
    let all_caps = head_parts.iter().all(|part| {
        let mut words = part.split_whitespace();
        matches!(words.next(), Some(word) if word.len() >= 2 && word.chars().all(|c| c.is_ascii_uppercase()))
            && words.next().is_none()
    });
    if groups == 0 && pos_token.is_none() && !bare_period && !all_caps {
        return None;
    }
    // The fragment: the rest of the sentence, which must be a verbless
    // noun phrase (a participle opener with a prepositional continuation
    // is the dictionary shape: `Marked by ...`, `Relating to ...`).
    let frag_start = tokens
        .get(idx)
        .map(|(start, _, _)| *start)
        .unwrap_or(text.len());
    let fragment = text[frag_start..].trim();
    if fragment.is_empty() {
        return None;
    }
    // A punctuated enumeration marker opens some senses (`1. Inflammation
    // of the lungs`, `(i) autointoxication`): it is list furniture, not
    // part of the definiens.
    let fragment = {
        let trimmed = fragment.trim();
        match trimmed.split_once(char::is_whitespace) {
            Some((first, rest))
                if (first.ends_with('.') || first.ends_with(')')) && {
                    let core = first.trim_matches(|c| c == '(' || c == ')' || c == '.');
                    !core.is_empty()
                        && core.len() <= 2
                        && (core.chars().all(|c| c.is_ascii_digit())
                            || (core.chars().count() == 1
                                && core.chars().next().is_some_and(|c| c.is_ascii_alphabetic())))
                } =>
            {
                rest.trim()
            }
            _ => trimmed,
        }
    };
    let fragment = fragment.replace("-\n", "").replace("-\r\n", "");
    // An all-caps run at a page top (`LIVER Litt'le's disease …`, `LIVER 569
    // LOBULUS`) is a running header joined to the next entry, not an acronym
    // head with a definition. A real all-caps entry (`ABG arterial blood
    // gas.`) is followed by a lowercase definiens.
    if all_caps
        && !fragment
            .chars()
            .find(|ch| !ch.is_whitespace())
            .is_some_and(|ch| ch.is_ascii_lowercase())
    {
        return None;
    }
    let ftokens = tokenize(&fragment);
    if ftokens.is_empty() {
        return None;
    }
    let first = ftokens[0].as_str();
    if matches!(
        first,
        "see" | "syn" | "synonym" | "cf" | "compare" | "note" | "and" | "but" | "or"
    ) || is_copula_token(first)
        || is_auxiliary(first)
    {
        return None;
    }
    let class_verb = |token: &str| {
        (verbs.contains(token) || verb_stem_in(token, verbs))
            && !nouns.is_some_and(|wordnet| wordnet.is_noun(token))
    };
    if class_verb(first) {
        let participle = first.ends_with("ing") || is_past_participle(first, verbs);
        let next_ok = ftokens.get(1).is_some_and(|token| is_preposition(token));
        if !participle || !next_ok {
            return None;
        }
    }
    for token in &ftokens[1..] {
        if is_clause_marker(token) {
            break;
        }
        if is_auxiliary(token) || is_copula_token(token) {
            return None;
        }
        if class_verb(token) && !token.ends_with("ing") && !is_past_participle(token, verbs) {
            return None;
        }
    }
    let object = phrase(&ftokens, false);
    // A one-character object is an enumeration remnant or a split initial,
    // never a definiens (`pneumonia ... i.` -> object `i`).
    if object.chars().count() < 2 {
        return None;
    }
    let mut roles = BTreeMap::new();
    if let Some(pos) = &pos_token {
        roles.insert("pos".to_string(), pos.clone());
    }
    Some(
        head_parts
            .iter()
            .map(|part| PatternParse {
                page,
                sentence: sentence.to_string(),
                clause: sentence.to_string(),
                pattern: "dictionary_definition".to_string(),
                subject: dictionary_subject(part),
                verb: "is".to_string(),
                object: object.clone(),
                negative: false,
                roles: roles.clone(),
            })
            .collect(),
    )
}

/// A headword's subject form: stress marks removed (`hyperten'sion` ->
/// `hypertension`), lowercased. A possessive keeps its mark (`Barrett's`).
fn dictionary_subject(part: &str) -> String {
    part.split_whitespace()
        .map(|word| {
            // Stress marks sit mid-word (`hyperten'sion` -> `hypertension`,
            // `Par'kinson's` -> `parkinson's`); only a trailing possessive
            // `'s` is distinction-bearing and survives.
            let (base, possessive) =
                match word.strip_suffix("'s").or_else(|| word.strip_suffix("’s")) {
                    Some(base) => (base, true),
                    None => (word, false),
                };
            let cleaned: String = base.chars().filter(|c| *c != '\'' && *c != '’').collect();
            if possessive {
                format!("{cleaned}'s").to_lowercase()
            } else {
                cleaned.to_lowercase()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A trailing parenthetical is an aside (`four right angles (90 degrees)`), not
/// part of the claim's object. Drop one balanced `(...)` at the end of the
/// clause before it is tokenized; the sentence remains the provenance. A
/// mid-sentence parenthetical keeps its prior classification.
fn without_parenthetical(text: &str) -> String {
    let trimmed_len = text
        .trim_end_matches(|ch: char| ch.is_whitespace() || ".;,:!?".contains(ch))
        .len();
    let trimmed = &text[..trimmed_len];
    if !trimmed.ends_with(')') {
        return text.to_string();
    }
    let Some(open) = trimmed.rfind('(') else {
        return text.to_string();
    };
    let inner = &trimmed[open + 1..trimmed.len() - 1];
    if inner.contains('(') || inner.contains(')') {
        return text.to_string();
    }
    format!("{}{}", &trimmed[..open], &text[trimmed_len..])
}

fn parse_clause(
    sentence: &str,
    clause: &str,
    page: usize,
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Vec<PatternParse> {
    // A property clause's trailing parenthetical is a unit/measure aside
    // (`four right angles (90 degrees)`); other clauses keep their text so the
    // ledger does not lose an aside that carries a verb or object.
    let source = if clause
        .split_whitespace()
        .any(|word| matches!(word.to_ascii_lowercase().as_str(), "has" | "have" | "had"))
    {
        without_parenthetical(clause)
    } else {
        clause.to_string()
    };
    let tokens = tokenize(&source);
    if tokens.is_empty() {
        return Vec::new();
    }
    let lower: Vec<String> = tokens.iter().map(|token| token.to_lowercase()).collect();
    // A contrast apposition: `X <verb> Y, not Z`. The positive clause is read
    // normally; the contrast is one negative candidate with the same predicate
    // and the alternative object. The right side must be a noun phrase, so a
    // new clause (`..., not that ...`) is not flattened.
    if let Some((left, right)) = clause
        .split_once(", not ")
        .or_else(|| clause.split_once(", never "))
    {
        let right_tokens = tokenize(right);
        if !right_tokens.is_empty() && !right_tokens.iter().any(|token| verbs.contains(token)) {
            let mut out = parse_clause(sentence, left.trim(), page, verbs, nouns);
            let anchor = out
                .iter()
                .find(|parse| {
                    !parse.negative
                        && matches!(
                            parse.pattern.as_str(),
                            "definition"
                                | "property"
                                | "value"
                                | "state"
                                | "relation_active"
                                | "rule"
                        )
                })
                .map(|parse| (parse.subject.clone(), parse.verb.clone()));
            if let Some((subject, verb)) = anchor {
                let object = phrase(&right_tokens, false);
                if !object.is_empty() {
                    out.push(PatternParse {
                        page,
                        sentence: sentence.to_string(),
                        clause: String::new(),
                        pattern: "negation".to_string(),
                        subject,
                        verb,
                        object,
                        negative: true,
                        roles: BTreeMap::new(),
                    });
                }
            }
            if !out.is_empty() {
                for parse in &mut out {
                    parse.clause = clause.to_string();
                }
                return out;
            }
        }
    }
    if let Some(mut parse) = cue_definition(sentence, page, &lower, verbs) {
        parse.clause = clause.to_string();
        return vec![parse];
    }
    if let Some(mut parse) = particular_claim(sentence, page, &lower, verbs, nouns) {
        parse.clause = clause.to_string();
        return vec![parse];
    }
    if let Some(mut parse) = negative_universal(sentence, page, &lower, verbs, nouns) {
        parse.clause = clause.to_string();
        return vec![parse];
    }
    if has_negation(&lower) {
        let mut out = rules(sentence, page, &lower, verbs);
        if out.is_empty() {
            out.extend(negation_parse(sentence, page, &lower, verbs, nouns));
        }
        if let Some(parse) = attribute_parse(sentence, page, &lower, nouns) {
            out.push(parse);
        }
        for parse in &mut out {
            parse.clause = clause.to_string();
        }
        return out;
    }
    let mut out = definitions(sentence, page, &lower, verbs, nouns);
    out.extend(rules(sentence, page, &lower, verbs));
    out.extend(relations(sentence, page, &lower, verbs, nouns));
    if let Some(parse) = attribute_parse(sentence, page, &lower, nouns) {
        out.push(parse);
    }
    // The sentence is the provenance parent; the clause is the claim's span.
    for parse in &mut out {
        parse.clause = clause.to_string();
    }
    out
}

/// The one clause splitter: a claim is a clause. A semicolon is a boundary;
/// a comma before but/so/and/just-as splits only when both sides carry a verb;
/// a colon splits only after a cataphoric lead-in. The sentence is the
/// clause's provenance parent, never a second claim.
/// A parenthetical that states a conclusion (`(... therefore ...)`) is a
/// self-contained clause context; its `as in:`/`e.g.,` lead-in is a frame,
/// not part of the claim. The surrounding prose is kept and processed too.
fn parenthetical_closure(text: &str) -> Option<(&str, &str, &str)> {
    let open = text.find('(')?;
    let close = text[open..].find(')')? + open;
    let inner = text[open + 1..close].trim();
    if !inner.to_lowercase().contains("therefore") {
        return None;
    }
    let inner = inner
        .strip_prefix("as in:")
        .or_else(|| inner.strip_prefix("e.g.,"))
        .or_else(|| inner.strip_prefix("for example,"))
        .unwrap_or(inner)
        .trim();
    let after = text[close + 1..]
        .trim()
        .trim_start_matches(['.', ',', ';', ':'])
        .trim();
    Some((text[..open].trim(), inner, after))
}

pub(crate) fn split_clauses_with(sentence: &str, is_verb: &dyn Fn(&str) -> bool) -> Vec<String> {
    // A non-breaking space is a space; a label colon followed by an NBSP
    // (`Premise 1:\u{a0}All cats...`) must split like an ASCII one.
    let normalized = sentence.replace('\u{a0}', " ");
    let sentence = normalized.as_str();
    // A parenthetical that states a conclusion is its own clause context.
    if let Some((before, inner, after)) = parenthetical_closure(sentence) {
        let mut out = split_clauses_with(before, is_verb);
        out.extend(split_clauses_with(inner, is_verb));
        out.extend(split_clauses_with(after, is_verb));
        return out;
    }
    let has_verb = |text: &str| {
        tokenize(text)
            .iter()
            .any(|token| is_verb(&token.to_lowercase()))
    };
    // A copular clause is a clause even when the copula is not in the verb
    // lexicon; the syllogism split must not refuse `A dog is a mammal`.
    let has_clause = |text: &str| {
        has_verb(text)
            || tokenize(text).iter().any(|token| {
                matches!(
                    token.to_lowercase().as_str(),
                    "is" | "are" | "was" | "were" | "be" | "been" | "am"
                )
            })
    };
    let mut parts = Vec::new();
    for segment in sentence.split(';') {
        let trimmed = segment.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Split on explicit coordinating clause boundaries `, whereas ` / `, but `
        // / `, so ` / `, and ` and the subordinator ` just as ` when both
        // sides have enough words to be independent clauses. A comma before
        // `and` is a clause boundary only when both sides carry a verb; noun
        // coordination (`a, b, and c`) does not.
        let mut rest = trimmed;
        loop {
            let split_at = [
                ", whereas ",
                ", but ",
                ", so ",
                ", and ",
                " just as ",
                ": ",
                ", therefore ",
                ", thus ",
                ", hence ",
                ", consequently ",
                " and are therefore ",
                " and is therefore ",
            ]
            .iter()
            .filter_map(|sep| {
                rest.find(sep).and_then(|idx| {
                    let left = &rest[..idx];
                    let right = &rest[idx + sep.len()..];
                    let guarded = match *sep {
                        " and are therefore " | " and is therefore " => {
                            has_verb(left) && right.split_whitespace().count() >= 2
                        }
                        ", and " | " just as " => has_verb(left) && has_verb(right),
                        ", therefore " | ", thus " | ", hence " | ", consequently " => {
                            has_clause(left) && has_clause(right)
                        }
                        // A colon introduces a claim only after a
                        // cataphoric lead-in (`the following syllogism:`),
                        // never a dialogue or thought frame (`He thought:`).
                        ": " => {
                            !rest.contains('"')
                                && !rest.contains('\u{201c}')
                                && !rest.contains('\u{201d}')
                                && is_cataphoric_lead_in(left)
                                && has_verb(right)
                        }
                        _ => true,
                    };
                    guarded.then_some((idx, sep.len()))
                })
            })
            .min_by_key(|(idx, _)| *idx);
            let Some((idx, sep_len)) = split_at else {
                parts.push(rest.trim().to_string());
                break;
            };
            let left = rest[..idx].trim();
            let right = rest[idx + sep_len..].trim();
            // A label colon may have a one-word lead-in (`Conclusion:`); every
            // other boundary still needs two independent clause-sized sides.
            let label_colon = &rest[idx..idx + sep_len] == ": ";
            let left_ok = if label_colon {
                !left.is_empty()
            } else {
                left.split_whitespace().count() >= 3
            };
            if left_ok && right.split_whitespace().count() >= 3 {
                let separator = &rest[idx..idx + sep_len];
                if matches!(
                    separator,
                    ", therefore " | ", thus " | ", hence " | ", consequently "
                ) {
                    // A stated syllogism in one sentence: `A is B, B is C,
                    // therefore A is C`. Split the premise list on `, ` when
                    // each side is an independent clause; the marked clause
                    // is a conclusion (rule 200), not a premise.
                    let mut premises = 0usize;
                    for premise in left.split(',').map(str::trim) {
                        if premise.split_whitespace().count() >= 2 && has_clause(premise) {
                            parts.push(premise.to_string());
                            premises += 1;
                        } else {
                            parts.push(left.to_string());
                            premises = 0;
                            break;
                        }
                    }
                    if premises == 0 {
                        parts.push(left.to_string());
                    }
                    parts.push(format!("Therefore, {right}"));
                    break;
                }
                if separator == " and are therefore " || separator == " and is therefore " {
                    // A coordinated predicate with an elided subject: the
                    // sentence states its own conclusion. The subject is the
                    // left clause's subject, and the marker makes the second
                    // clause provenance (rule 200), not a premise.
                    let copula = if separator.contains(" are ") {
                        "are"
                    } else {
                        "is"
                    };
                    let tokens: Vec<&str> = left.split_whitespace().collect();
                    if let Some(verb_at) = tokens
                        .iter()
                        .position(|token| is_verb(&token.to_lowercase()))
                    {
                        let subject = tokens[..verb_at].join(" ");
                        parts.push(left.to_string());
                        parts.push(format!("Therefore, {subject} {copula} {right}"));
                        break;
                    }
                }
                parts.push(left.to_string());
                rest = right;
            } else {
                parts.push(rest.trim().to_string());
                break;
            }
        }
    }
    parts
}

fn split_clauses(sentence: &str, verbs: &BTreeSet<String>) -> Vec<String> {
    split_clauses_with(sentence, &|word| verbs.contains(word))
}

/// A cataphoric lead-in noun announces the clause after a colon
/// (`the following syllogism: ...`); a dialogue or thought frame does not.
/// A list label (`Premise II:`, `4-Premise I:`, `Conclusion:`) is the same
/// shape: a short verbless noun phrase naming the following clause.
pub(crate) fn is_cataphoric_lead_in(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|ch: char| !ch.is_alphanumeric() && ch != '\'' && ch != '\u{2019}')
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect();
    if words.is_empty() || words.len() > 6 {
        return false;
    }
    let cues = [
        "following",
        "follows",
        "structure",
        "example",
        "examples",
        "syllogism",
        "syllogisms",
        "form",
        "forms",
        "rule",
        "rules",
        "step",
        "steps",
        "way",
        "ways",
        "definition",
        "definitions",
        "claim",
        "claims",
        "argument",
        "arguments",
        "premise",
        "premises",
        "conclusion",
        "conclusions",
        "list",
        "taxonomy",
        "hierarchy",
        "spec",
        "specification",
        "principle",
        "principles",
        "law",
        "laws",
        "case",
        "cases",
    ];
    words.iter().any(|word| cues.contains(&word.as_str()))
}

/// `No X are Y`: a universal negative class claim (Celarent's major premise).
fn negative_universal(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Option<PatternParse> {
    if tokens.first().map(String::as_str) != Some("no") {
        return None;
    }
    let copula = tokens.iter().position(|token| is_copula_token(token))?;
    if copula < 2 {
        return None;
    }
    // The subject and predicate of a class negative are noun phrases, not
    // clauses: another verb means the sentence describes an event. A token
    // that is also a noun (`trees`, `birds`) is the noun, not a verb.
    let class_verb =
        |token: &str| verbs.contains(token) && !nouns.is_some_and(|wordnet| wordnet.is_noun(token));
    if tokens[1..copula].iter().any(|token| class_verb(token))
        || tokens[copula + 1..].iter().any(|token| class_verb(token))
    {
        return None;
    }
    let subject = subject_phrase(&tokens[1..copula]);
    if matches!(subject.as_str(), "one" | "thing" | "body") {
        return None;
    }
    let object = phrase(&tokens[copula + 1..], false);
    if subject.is_empty() || object.is_empty() {
        return None;
    }
    Some(PatternParse {
        page,
        sentence: sentence.to_string(),
        clause: String::new(),
        pattern: "negative_definition".to_string(),
        subject,
        verb: tokens[copula].clone(),
        object,
        negative: true,
        roles: BTreeMap::new(),
    })
}

/// `Some X are Y` / `Some X are not Y`: a particular claim, not a universal
/// definition. It is a premise for Darii/Ferio, never a chain bridge.
fn particular_claim(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Option<PatternParse> {
    if !particular_subject(tokens) {
        return None;
    }
    let copula = tokens.iter().position(|token| is_copula_token(token))?;
    if copula < 2 {
        return None;
    }
    let class_verb =
        |token: &str| verbs.contains(token) && !nouns.is_some_and(|wordnet| wordnet.is_noun(token));
    if tokens[1..copula].iter().any(|token| class_verb(token)) {
        return None;
    }
    let negation = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "not" | "never" | "no"));
    let negative = negation.is_some_and(|at| at > copula);
    let object_start = if negative { negation? + 1 } else { copula + 1 };
    if tokens[object_start..].iter().any(|token| class_verb(token)) {
        return None;
    }
    let subject = subject_phrase(&tokens[1..copula]);
    let object = phrase(&tokens[object_start..], false);
    if subject.is_empty() || object.is_empty() {
        return None;
    }
    Some(PatternParse {
        page,
        sentence: sentence.to_string(),
        clause: String::new(),
        pattern: if negative {
            "particular_negative"
        } else {
            "particular_definition"
        }
        .to_string(),
        subject,
        verb: tokens[copula].clone(),
        object,
        negative,
        roles: BTreeMap::new(),
    })
}

/// `We call X Y` names a term and gives its definiens: a definition claim.
/// A cue with no second determiner (`we call the implicate order`) is a naming,
/// not a claim.
fn cue_definition(
    sentence: &str,
    page: usize,
    tokens: &[String],
    _verbs: &BTreeSet<String>,
) -> Option<PatternParse> {
    let cues: &[&[&str]] = &[
        &["we", "call", "the"],
        &["we", "call", "a"],
        &["we", "call"],
        &["call", "the"],
        &["call", "a"],
        &["call"],
        &["what", "is", "called", "the"],
        &["what", "is", "called", "a"],
        &["what", "is", "called"],
        &["will", "be", "called", "the"],
        &["will", "be", "called", "an"],
        &["will", "be", "called", "a"],
        &["will", "be", "called"],
        &["is", "called", "the"],
        &["is", "called", "a"],
        &["is", "called"],
        &["are", "called"],
    ];
    let start = cues.iter().find_map(|cue| {
        (tokens.len() > cue.len()
            && tokens[..cue.len()]
                .iter()
                .zip(*cue)
                .all(|(token, word)| token == word))
        .then_some(cue.len())
    });
    let Some(start) = start else {
        // Passive naming: `<definiens> is/will be called a/an/the <term>`.
        let passive_cues: &[&[&str]] = &[
            &["will", "be", "called", "the"],
            &["will", "be", "called", "an"],
            &["will", "be", "called", "a"],
            &["is", "called", "the"],
            &["is", "called", "an"],
            &["is", "called", "a"],
        ];
        for cue in passive_cues {
            if tokens.len() <= cue.len() + 1 {
                continue;
            }
            if let Some(pos) = (1..tokens.len() - cue.len()).find(|&i| {
                tokens[i..i + cue.len()]
                    .iter()
                    .zip(*cue)
                    .all(|(token, word)| token == word)
            }) {
                let term = &tokens[pos + cue.len()..];
                let definiens = &tokens[..pos];
                if !term.is_empty() && term.len() <= 3 && !definiens.is_empty() {
                    let subject = subject_phrase(term);
                    let object = phrase(definiens, false);
                    if !subject.is_empty() && !object.is_empty() {
                        return Some(PatternParse {
                            page,
                            sentence: sentence.to_string(),
                            clause: String::new(),
                            pattern: "definition".to_string(),
                            subject,
                            verb: "is".to_string(),
                            object,
                            negative: false,
                            roles: BTreeMap::new(),
                        });
                    }
                }
            }
        }
        return None;
    };
    let determiner = tokens[start..]
        .iter()
        .enumerate()
        .filter(|(_, token)| matches!(token.as_str(), "the" | "a" | "an"))
        .map(|(index, _)| start + index)
        .next_back()?;
    if determiner == start {
        return None;
    }
    let subject_tokens = &tokens[start..determiner];
    if subject_tokens
        .iter()
        .any(|token| matches!(token.as_str(), "we" | "call" | "which" | "that"))
    {
        return None;
    }
    let object_tokens = &tokens[determiner..];
    let subject = subject_phrase(subject_tokens);
    let object = phrase(object_tokens, false);
    if subject.is_empty() || object.is_empty() {
        return None;
    }
    Some(PatternParse {
        page,
        sentence: sentence.to_string(),
        clause: String::new(),
        pattern: "definition".to_string(),
        subject,
        verb: "is".to_string(),
        object,
        negative: false,
        roles: BTreeMap::new(),
    })
}

fn has_negation(tokens: &[String]) -> bool {
    tokens.iter().enumerate().any(|(index, token)| {
        if token == "no"
            && tokens
                .get(index + 1)
                .is_some_and(|next| next == "matter" || next == "doubt")
        {
            return false;
        }
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "without" | "cannot" | "none"
        ) || token.contains("n't")
    })
}

fn negation_parse(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Option<PatternParse> {
    let negation = tokens.iter().position(|token| {
        matches!(
            token.as_str(),
            "not" | "never" | "no" | "without" | "cannot" | "none"
        ) || token.contains("n't")
    })?;
    // An adjacent copula negative whose complement is the final word
    // (`The liver is not brown.`) is a denied property, even when that word
    // is also in the verb lexicon (`brown`); a following `by` or longer
    // predicate stays on the content-verb path (`was not possessed by`).
    if let Some(copula) = tokens[..negation]
        .iter()
        .rposition(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
        && copula + 1 == negation
        && tokens.get(negation + 1).is_some_and(|next| {
            tokens[negation + 1..].len() == 1
                || nouns.is_some_and(|wordnet| wordnet.is_adjective(next))
        })
    {
        let subject = phrase(&tokens[..copula], true);
        let object = phrase(&tokens[negation + 1..], false);
        if !subject.is_empty() && !object.is_empty() {
            return Some(PatternParse {
                page,
                sentence: sentence.to_string(),
                clause: String::new(),
                pattern: "negation".to_string(),
                subject,
                verb: tokens[copula].clone(),
                object,
                negative: true,
                roles: BTreeMap::new(),
            });
        }
    }
    let Some((verb_index, verb)) = tokens
        .iter()
        .enumerate()
        .skip(negation + 1)
        .find(|(_, token)| verbs.contains(*token))
    else {
        // A copular negative: `X is not Y`. The copula is the denied
        // predicate, so the subject is before it and the object after the
        // negation. This is only the fallback: a content verb after `not`
        // (`was not possessed by`) keeps its own predicate.
        let copula = tokens[..negation]
            .iter()
            .rposition(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))?;
        let subject = phrase(&tokens[..copula], true);
        let object = phrase(&tokens[negation + 1..], false);
        if subject.is_empty() || object.is_empty() {
            return None;
        }
        return Some(PatternParse {
            page,
            sentence: sentence.to_string(),
            clause: String::new(),
            pattern: "negation".to_string(),
            subject,
            verb: tokens[copula].clone(),
            object,
            negative: true,
            roles: BTreeMap::new(),
        });
    };
    // `No A <verb> B` denies the predicate of every A: the determiner is the
    // negation, and the subject is the noun phrase after it.
    let subject = if negation == 0 {
        phrase(&tokens[1..verb_index], true)
    } else {
        phrase(&tokens[..negation], true)
    };
    let object = phrase(&tokens[verb_index + 1..], false).replace_first("by ");
    if subject.is_empty() || object.is_empty() {
        return None;
    }
    Some(PatternParse {
        page,
        sentence: sentence.to_string(),
        clause: String::new(),
        pattern: "negation".to_string(),
        subject,
        verb: verb.clone(),
        object,
        negative: true,
        roles: BTreeMap::new(),
    })
}

/// The copula predicate kinds: a clause complement (`is that ...`), a numeric
/// value (`is 25/25`), a proper value (`is Go`), a hyphenated property
/// (`is single-valued`), a progressive state (`is running`), or a bare
/// predicate adjective (`is green`). A bare noun is left to the definition
/// rule; a participle is the passive rule.
fn predicate_kind(
    sentence: &str,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Option<&'static str> {
    let adverb = |word: &str| {
        word.ends_with("ly")
            || matches!(
                word,
                "now"
                    | "still"
                    | "always"
                    | "often"
                    | "already"
                    | "only"
                    | "even"
                    | "just"
                    | "also"
                    | "generally"
                    | "usually"
                    | "currently"
            )
    };
    let mut words = tokens.iter();
    let mut first = words.next()?;
    let mut manner = false;
    while adverb(first) {
        manner |= first.ends_with("ly");
        first = words.next()?;
    }
    if matches!(
        first.as_str(),
        "that" | "whether" | "what" | "how" | "why" | "if" | "because"
    ) {
        return Some("state");
    }
    if first.chars().all(|ch| ch.is_ascii_digit()) {
        return Some("value");
    }
    if first.contains('-') && first.chars().any(char::is_alphabetic) {
        return Some("property");
    }
    if first.ends_with("ing") && verbs.contains(first) {
        return Some("state");
    }
    if nouns.is_some_and(|wordnet| wordnet.is_adjective(first)) {
        return Some("property");
    }
    if is_determiner(first) {
        // `X is now a checked transaction`: a temporal/focus adverb still
        // introduces a definition. A manner adverb (`is understandably a
        // welcomed addition`) is a comment, not a definition.
        if manner {
            return None;
        }
        return Some("definition");
    }
    if is_preposition(first) || is_auxiliary(first) {
        return None;
    }
    if capitalized_in(sentence, first) {
        return Some("value");
    }
    if nouns.is_some_and(|wordnet| wordnet.is_noun(first)) {
        return None;
    }
    if verbs.contains(first) && is_past_participle(first, verbs) {
        return None;
    }
    Some("property")
}

fn capitalized_in(sentence: &str, word: &str) -> bool {
    let mut chars = word.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let capitalized = first.to_uppercase().collect::<String>() + chars.as_str();
    sentence
        .split_whitespace()
        .any(|surface| surface.trim_matches(|ch: char| !ch.is_alphanumeric()) == capitalized)
}

pub(crate) fn is_copula_token(token: &str) -> bool {
    matches!(
        token,
        "am" | "is" | "are" | "was" | "were" | "be" | "been" | "being"
    )
}

/// A particular quantifier (`some`, `most`, ...) makes a claim particular;
/// it is not a universal class definition and cannot seed a chain.
fn particular_subject(tokens: &[String]) -> bool {
    let first = tokens.first().map(String::as_str);
    matches!(
        first,
        Some("some" | "many" | "most" | "few" | "several" | "certain" | "various")
    ) || (matches!(first, Some("a" | "an")) && tokens.get(1).map(String::as_str) == Some("few"))
}

/// A subject span that keeps a leading determiner when it coordinates two
/// nouns (`a and b`, not `and b`); otherwise the ordinary noun phrase. A
/// leading inferential adverb (`Therefore, camels are animals`) is discourse,
/// not part of the subject.
/// A comma-delimited subject appositive (`X, a Y, is Z`) is a modifier, not
/// part of the subject. Only the immediate copular shape is admitted: the
/// middle starts with a determiner, has at least two words, and the matrix
/// after the second comma begins with the copula. A coordinated subject
/// (`a, b, and c are`) is refused.
fn appositive_subject_with(
    sentence: &str,
    is_matrix: &dyn Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let first = sentence.find(',')?;
    let rest = sentence[first + 1..].trim_start();
    let lower = rest.to_lowercase();
    if !(lower.starts_with("a ") || lower.starts_with("an ") || lower.starts_with("the ")) {
        return None;
    }
    let second = rest.find(',')?;
    let middle = rest[..second].trim();
    if middle.split_whitespace().count() < 2 {
        return None;
    }
    let after = rest[second + 1..].trim_start();
    let matrix = after.split_whitespace().next()?.to_lowercase();
    if !is_matrix(&matrix) {
        return None;
    }
    let left = sentence[..first].trim();
    if left.is_empty() {
        return None;
    }
    Some(tokenize(left))
}

fn appositive_subject(sentence: &str) -> Option<Vec<String>> {
    appositive_subject_with(sentence, &|word| {
        matches!(word, "is" | "are" | "was" | "were" | "be" | "been" | "am")
    })
}

fn subject_phrase(tokens: &[String]) -> String {
    let mut start = 0;
    while start < tokens.len()
        && matches!(
            tokens[start].as_str(),
            "therefore" | "thus" | "hence" | "consequently" | "accordingly"
        )
    {
        start += 1;
    }
    let tokens = &tokens[start..];
    if tokens.len() >= 2 && is_determiner(&tokens[0]) && matches!(tokens[1].as_str(), "and" | "or")
    {
        let mut end = tokens.len();
        while end > 0 && (is_auxiliary(&tokens[end - 1]) || is_determiner(&tokens[end - 1])) {
            end -= 1;
        }
        tokens[..end].join(" ")
    } else {
        phrase(tokens, true)
    }
}

/// The class-inclusion cue nouns: `A robin is a kind of bird` states the same
/// class relation as `A robin is a bird`. A cue noun is a table row, not a
/// mechanism; `member`/`part`/`example` are deliberately absent (they are not
/// subclass relations).
const KIND_CUES: &[&str] = &[
    "type", "kind", "sort", "form", "species", "class", "category", "instance", "subset",
    "variety", "genre", "branch", "family",
];

/// `X is a <cue> of Y` finds `(copula index, object start)`. The generic copula
/// would otherwise keep `type of Y` as the object and break the class chain.
fn kind_cue_at(tokens: &[String]) -> Option<(usize, usize)> {
    let index = tokens
        .iter()
        .position(|token| token == "am" || token == "is" || token == "are")?;
    if !matches!(
        tokens.get(index + 1).map(String::as_str),
        Some("a" | "an" | "one")
    ) {
        return None;
    }
    let cue = tokens.get(index + 2)?;
    // A case cue is two words (`a particular/special/limiting case of`); the
    // one-word cues keep the original shape.
    let of_at = if matches!(cue.as_str(), "particular" | "special" | "limiting") {
        if tokens.get(index + 3).map(String::as_str) != Some("case") {
            return None;
        }
        index + 4
    } else if KIND_CUES.contains(&cue.as_str()) {
        index + 3
    } else {
        return None;
    };
    if tokens.get(of_at).map(String::as_str) != Some("of") {
        return None;
    }
    Some((index, of_at + 1))
}

/// `X <modal> <comment> as a <particular|special|limiting> case of Y` states
/// the class relation `X is Y`; the comment is not the relation. Returns
/// `(subject_end, object_start)` where `subject_end` is the first modal/copula.
fn case_reduction_at(tokens: &[String]) -> Option<(usize, usize)> {
    for as_at in 0..tokens.len() {
        if tokens[as_at] != "as"
            || tokens.get(as_at + 1).map(String::as_str) != Some("a")
            || !matches!(
                tokens.get(as_at + 2).map(String::as_str),
                Some("particular" | "special" | "limiting")
            )
            || tokens.get(as_at + 3).map(String::as_str) != Some("case")
            || tokens.get(as_at + 4).map(String::as_str) != Some("of")
        {
            continue;
        }
        let subject_end = tokens[..as_at].iter().position(|token| {
            matches!(
                token.as_str(),
                "is" | "are" | "am" | "was" | "were" | "will" | "can" | "may" | "must" | "be"
            )
        })?;
        if subject_end == 0 {
            return None;
        }
        return Some((subject_end, as_at + 5));
    }
    None
}

fn definitions(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Vec<PatternParse> {
    let mut out = Vec::new();
    let particular = particular_subject(tokens);
    // `X is a kind/type/... of Y` is the definition `X is Y`. The cue consumes
    // the sentence: a particular or pronoun subject is a refusal, never the
    // garbage object `type of Y`.
    if let Some((index, object_start)) = kind_cue_at(tokens) {
        let subject = subject_phrase(&tokens[..index]);
        let object = phrase(&tokens[object_start..], false);
        let words: Vec<&str> = subject.split_whitespace().collect();
        if !particular
            && !subject.is_empty()
            && !object.is_empty()
            && !(words.len() == 1 && is_pronoun(words[0]))
        {
            push_definition(
                &mut out,
                sentence,
                page,
                "definition",
                subject,
                tokens[index].clone(),
                object,
            );
        }
        return out;
    }
    // `X is <comment> as a particular case of Y` is the class relation `X is
    // Y`. The comment ("important") is not the relation.
    if let Some((subject_end, object_start)) = case_reduction_at(tokens) {
        let subject = subject_phrase(&tokens[..subject_end]);
        let object = phrase(&tokens[object_start..], false);
        let words: Vec<&str> = subject.split_whitespace().collect();
        let before = out.len();
        if !particular
            && !subject.is_empty()
            && !object.is_empty()
            && !(words.len() == 1 && is_pronoun(words[0]))
        {
            push_definition(
                &mut out,
                sentence,
                page,
                "definition",
                subject,
                "is".to_string(),
                object,
            );
        }
        if out.len() > before
            && let Some(last) = out.last_mut()
        {
            // The class relation is asserted even when the comment is modal
            // (`will be important as a particular case of Y`).
            last.roles.insert("reduction".to_string(), "1".to_string());
        }
        return out;
    }
    // A bounded relative subject: `All that is clear about X is that ...`.
    // The relative clause is part of the subject span; the matrix copula is
    // the last one, after the relative clause. A complementizer `that` after a
    // copula (`The risk is that it is wrong`) is not this shape.
    if let Some(relative) = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "that" | "which" | "who"))
        && tokens
            .get(relative + 1)
            .is_some_and(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
        && let Some(matrix) = tokens.iter().rposition(|token| is_copula_token(token))
        && matrix > relative + 1
        && tokens.first().is_some_and(|token| {
            is_determiner(token)
                || matches!(
                    token.as_str(),
                    "all" | "each" | "every" | "most" | "some" | "any" | "no" | "one"
                )
        })
    {
        let subject = tokens[..matrix].join(" ");
        let object = phrase(&tokens[matrix + 1..], false);
        if !subject.is_empty()
            && !object.is_empty()
            && subject.split_whitespace().count() <= 14
            && let Some(kind) = predicate_kind(sentence, &tokens[matrix + 1..], verbs, nouns)
        {
            push_definition(
                &mut out,
                sentence,
                page,
                kind,
                subject,
                tokens[matrix].clone(),
                object,
            );
            return out;
        }
    }
    if let Some(index) = window(tokens, &["is", "defined", "as"])
        .or_else(|| window(tokens, &["are", "defined", "as"]))
        .or_else(|| window(tokens, &["was", "defined", "as"]))
        .or_else(|| window(tokens, &["were", "defined", "as"]))
    {
        push_definition(
            &mut out,
            sentence,
            page,
            "definition",
            phrase(&tokens[..index], true),
            "is defined as".to_string(),
            phrase(&tokens[index + 3..], false),
        );
        return out;
    }
    // Copula definition: `Ownership is a set of rules`. The definiendum is a
    // short noun phrase before the first copula; a clause that merely contains
    // `is` is filtered by that bound and by the term filter in `what_is`.
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "am" || token == "is" || token == "are")
    {
        let subject_tokens =
            appositive_subject(sentence).unwrap_or_else(|| tokens[..index].to_vec());
        let subject = subject_phrase(&subject_tokens);
        let object = phrase(&tokens[index + 1..], false);
        let words: Vec<&str> = subject.split_whitespace().collect();
        // A pronoun is a subject, not a clause lead: `It is raining` is a
        // state. A subordinator, relative pronoun, or existential `there` heads
        // a clause, not a definiendum; a passive `is moved` has no definiens.
        // A pronoun subject is one word: a multi-word `that ...` is a
        // complement clause.
        let pronoun_subject = words.len() == 1 && is_pronoun(words[0]);
        let clause = words.first().is_some_and(|word| {
            matches!(
                *word,
                "because"
                    | "although"
                    | "though"
                    | "if"
                    | "when"
                    | "while"
                    | "since"
                    | "as"
                    | "which"
                    | "there"
                    | "unlike"
                    | "like"
                    | "despite"
            )
        });
        let repeated = words.len() >= 2 && words[words.len() - 1] == words[words.len() - 2];
        // A multi-word subject that contains a clause boundary or reporting verb
        // is a clause, not a definiendum (`text asserts that process`).
        // Avoid rejecting nouns that also appear in WordNet's verb inventory
        // (`constant`, `type`, `name`, `value`, `package`, `function`).
        let verb_in_subject = words.len() > 1
            && words
                .iter()
                .any(|word| is_clause_marker(word) || is_reporting_verb(word));
        let object_head = tokens.get(index + 1);
        let article = object_head.is_some_and(|token| matches!(token.as_str(), "a" | "an" | "the"));
        let passive = !article
            && tokens
                .get(index + 1)
                .is_some_and(|token| is_past_participle(token, verbs));
        // A singular definition is a noun phrase: `is a set of rules`. A plural
        // one may omit the article (`are anonymous functions`) but not be an
        // adverb + adjective or an adjective + preposition.
        let object_second = tokens.get(index + 2);
        let adverb = object_head.is_some_and(|token| token.ends_with("ly"));
        let preposition = object_second.is_some_and(|token| {
            matches!(
                token.as_str(),
                "to" | "of" | "for" | "in" | "with" | "by" | "on" | "at" | "from" | "as" | "than"
            )
        });
        // A plural copula with a bare noun object is still a definition
        // (`Mammals are animals`, `All cats are felines`); a singular bare
        // adjective is a property (`Variables are local`). A plural noun that
        // is also an adjective takes the noun sense.
        let object_words = object.split_whitespace().count();
        let bare_noun = tokens[index] == "are"
            && object_words == 1
            && nouns.is_some_and(|wordnet| {
                wordnet.is_noun(&object)
                    && (!wordnet.is_adjective(&object) || object.ends_with('s'))
            });
        let noun_phrase =
            tokens[index] == "are" && (object_words >= 2 || bare_noun) && !adverb && !preposition;
        if words.len() <= 4
            && !particular
            && !clause
            && !pronoun_subject
            && !repeated
            && !verb_in_subject
            && !passive
            && (article || noun_phrase)
        {
            push_definition(
                &mut out,
                sentence,
                page,
                "definition",
                subject.clone(),
                tokens[index].clone(),
                object.clone(),
            );
        }
        // A copula predicate that is not the article/plural definition:
        // `X is complete`, `X is 25/25`, `X is Go`, `X is that ...`.
        if out.is_empty()
            && words.len() <= 8
            && !clause
            && !repeated
            && !verb_in_subject
            && !passive
            && !preposition
            && !tokens.iter().any(|token| {
                matches!(
                    token.as_str(),
                    "means" | "mean" | "requires" | "require" | "depends" | "depend" | "defined"
                )
            })
            && let Some(kind) = predicate_kind(sentence, &tokens[index + 1..], verbs, nouns)
        {
            // A pronoun is an individual, not a term: `I am a human` is an
            // **instance** claim, so it joins property/rule inheritance but
            // never the class closure. A state/property/value stays its kind.
            let pattern = if pronoun_subject && kind == "definition" {
                "instance"
            } else {
                kind
            };
            push_definition(
                &mut out,
                sentence,
                page,
                pattern,
                subject,
                tokens[index].clone(),
                object,
            );
        }
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "means" || token == "mean")
    {
        let subject = phrase(&tokens[..index], true);
        // `the mean self-acceleration` is an adjective, not a definition cue.
        // A definiendum is short; a clause that happens to contain `mean` is not.
        if subject.split_whitespace().count() <= 5 {
            push_definition(
                &mut out,
                sentence,
                page,
                "definition",
                subject,
                tokens[index].clone(),
                phrase(&tokens[index + 1..], false),
            );
        }
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "requires" || token == "require")
    {
        push_definition(
            &mut out,
            sentence,
            page,
            "requires",
            phrase(&tokens[..index], true),
            tokens[index].clone(),
            phrase(&tokens[index + 1..], false),
        );
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "depends" || token == "depend")
    {
        let object_start = tokens[index + 1..]
            .iter()
            .position(|token| token == "on")
            .map(|offset| index + 2 + offset)
            .unwrap_or(index + 1);
        push_definition(
            &mut out,
            sentence,
            page,
            "depends_on",
            phrase(&tokens[..index], true),
            "depends on".to_string(),
            phrase(&tokens[object_start..], false),
        );
    }
    if let Some(index) = tokens
        .iter()
        .position(|token| token == "has" || token == "have" || token == "had")
        && tokens
            .get(index + 1)
            .is_some_and(|token| token != "been" && !is_past_participle(token, verbs))
    {
        let subject = subject_phrase(&tokens[..index]);
        let object = phrase(&tokens[index + 1..], false);
        if !particular
            && !is_discourse_subject(&subject)
            && subject.split_whitespace().count() <= 8
            && !object.is_empty()
        {
            push_definition(
                &mut out,
                sentence,
                page,
                "has",
                subject,
                tokens[index].clone(),
                object,
            );
        }
    }
    out
}

/// An explicit attribute clause: `X's <attribute> is <value>` or
/// `the <attribute> of X is <value>`. The attribute is lexical (a WordNet
/// noun); the frame carries it in `roles["attribute"]`, never inferred from
/// similarity. Other parsers still run, so a definition is not lost.
fn attribute_parse(
    sentence: &str,
    page: usize,
    tokens: &[String],
    nouns: Option<&crate::wordnet::WordNet>,
) -> Option<PatternParse> {
    let copula = tokens
        .iter()
        .position(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))?;
    if copula < 3 {
        return None;
    }
    let left = &tokens[..copula];
    let (subject, attribute) = if let Some(pos) = left
        .iter()
        .position(|token| token.ends_with("'s") || token.ends_with("’s"))
    {
        if pos == 0 || pos + 2 != left.len() {
            return None;
        }
        let attribute = left[pos + 1].clone();
        let mut subject_tokens = left[..pos].to_vec();
        let base = left[pos]
            .strip_suffix("'s")
            .or_else(|| left[pos].strip_suffix("’s"))?;
        if !base.is_empty() {
            subject_tokens.push(base.to_string());
        }
        let subject = phrase(&subject_tokens, true);
        (subject, attribute)
    } else {
        let of = left.iter().position(|token| token == "of")?;
        if of == 0 || of + 2 > left.len() {
            return None;
        }
        let attribute_tokens: Vec<String> = left[..of]
            .iter()
            .filter(|token| !is_determiner(token))
            .cloned()
            .collect();
        if attribute_tokens.len() != 1 {
            return None;
        }
        let subject = phrase(&left[of + 1..], true);
        (subject, attribute_tokens[0].clone())
    };
    if subject.is_empty()
        || subject.split_whitespace().count() > 4
        || matches!(
            attribute.as_str(),
            "definition"
                | "meaning"
                | "kind"
                | "type"
                | "form"
                | "example"
                | "name"
                | "part"
                | "case"
                | "use"
                | "purpose"
        )
        || !(nouns.is_some_and(|wordnet| wordnet.is_noun(&attribute))
            || matches!(
                attribute.as_str(),
                "color"
                    | "colour"
                    | "weight"
                    | "height"
                    | "length"
                    | "width"
                    | "depth"
                    | "size"
                    | "shape"
                    | "state"
            ))
    {
        return None;
    }
    let mut value_start = copula + 1;
    let negative = tokens
        .get(value_start)
        .is_some_and(|token| matches!(token.as_str(), "not" | "never" | "no"))
        || tokens.get(value_start).is_some_and(|t| t.contains("n't"));
    if negative {
        value_start += 1;
    }
    let object = phrase(&tokens[value_start..], false);
    if object.is_empty() {
        return None;
    }
    let mut roles = BTreeMap::new();
    roles.insert("attribute".to_string(), attribute);
    Some(PatternParse {
        page,
        sentence: sentence.to_string(),
        clause: String::new(),
        pattern: "attribute".to_string(),
        subject,
        verb: tokens[copula].clone(),
        object,
        negative,
        roles,
    })
}

/// Declarative rules: modal obligations/permissions (`must`/`should`/`may`/`can`)
/// and present-tense passive rules (`is/are [adv] <past-participle>`).
fn rules(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
) -> Vec<PatternParse> {
    let mut out = Vec::new();
    // 0. Existential: `There is/are [no] <NP>`. The cue is explicit and the
    // object is the whole remainder, so the claim is safe to admit.
    if let Some(start) = tokens
        .iter()
        .position(|token| token == "there")
        .filter(|index| *index <= 2)
        && tokens
            .get(start + 1)
            .is_some_and(|token| matches!(token.as_str(), "is" | "are" | "was" | "were"))
    {
        let negative = tokens.get(start + 2).map(String::as_str) == Some("no");
        let object = phrase(&tokens[start + 2..], false);
        if !object.is_empty() {
            out.push(PatternParse {
                page,
                sentence: sentence.to_string(),
                clause: String::new(),
                pattern: "rule".to_string(),
                subject: "there".to_string(),
                verb: tokens[start + 1].clone(),
                object,
                negative,
                roles: BTreeMap::new(),
            });
            return out;
        }
    }
    // 1. Conditional rule: `If <condition>, <consequence>` or `<main> if <condition>`.
    if let Some(parse) = conditional_rule(sentence, page, tokens) {
        return vec![parse];
    }
    // 1. Modal rule: `<NP> must|should|may|can|cannot|can't|might [not] <verb/be> ...`
    if let Some(index) = tokens.iter().position(|token| {
        matches!(
            token.as_str(),
            "must" | "should" | "may" | "can" | "cannot" | "can't" | "might"
        )
    }) {
        let modal = tokens[index].as_str();
        let subject = subject_phrase(&tokens[..index]);
        if !subject.is_empty() && !is_discourse_subject(&subject) {
            let mut neg = matches!(modal, "cannot" | "can't");
            let mut cur = index + 1;
            while let Some(tok) = tokens.get(cur) {
                if matches!(tok.as_str(), "not" | "never") {
                    neg = true;
                    cur += 1;
                } else if matches!(
                    tok.as_str(),
                    "also" | "only" | "always" | "often" | "still" | "then" | "nevertheless"
                ) {
                    cur += 1;
                } else {
                    break;
                }
            }
            if let Some(head) = tokens.get(cur) {
                let is_verb_head = matches!(head.as_str(), "be" | "have") || verbs.contains(head);
                if is_verb_head {
                    let neg_part = if neg && !matches!(modal, "cannot" | "can't") {
                        " not"
                    } else {
                        ""
                    };
                    let (verb, obj_start) = if head == "be"
                        && tokens
                            .get(cur + 1)
                            .is_some_and(|next| is_past_participle(next, verbs))
                    {
                        (format!("{modal}{neg_part} be {}", tokens[cur + 1]), cur + 2)
                    } else {
                        (format!("{modal}{neg_part} {head}"), cur + 1)
                    };
                    let object = phrase(&tokens[obj_start..], false);
                    let passive_modal = head == "be" && obj_start == cur + 2;
                    // An intransitive modal (`All cats can fly`) has no object:
                    // the modal + verb is the whole predicate.
                    let intransitive = object.is_empty()
                        && !passive_modal
                        && verbs.contains(head)
                        && !is_past_participle(head, verbs);
                    if !object.is_empty() || passive_modal || intransitive {
                        out.push(PatternParse {
                            page,
                            sentence: sentence.to_string(),
                            clause: String::new(),
                            pattern: "rule".to_string(),
                            subject,
                            verb,
                            object,
                            negative: neg,
                            roles: BTreeMap::new(),
                        });
                        return out;
                    }
                }
            }
        }
    }

    // 2. Present-tense passive rule: `<NP> is|are [adv/not] <past-participle> ...`
    // Excludes `is/are defined as` (handled by `definitions`).
    if window(tokens, &["is", "defined", "as"]).is_none()
        && window(tokens, &["are", "defined", "as"]).is_none()
        && let Some((index, mut neg)) = copula(tokens)
    {
        let subject = phrase(&tokens[..index], true);
        if !subject.is_empty() && !is_discourse_subject(&subject) {
            let mut cur = index + 1;
            while let Some(tok) = tokens.get(cur) {
                if matches!(tok.as_str(), "not" | "never") {
                    neg = true;
                    cur += 1;
                } else if matches!(
                    tok.as_str(),
                    "always"
                        | "often"
                        | "usually"
                        | "only"
                        | "then"
                        | "also"
                        | "generally"
                        | "typically"
                        | "normally"
                        | "frequently"
                        | "automatically"
                        | "implicitly"
                        | "explicitly"
                ) {
                    cur += 1;
                } else {
                    break;
                }
            }
            if let Some(participle) = tokens.get(cur)
                && is_past_participle(participle, verbs)
            {
                let verb = if neg {
                    format!("{} not {participle}", tokens[index])
                } else {
                    format!("{} {participle}", tokens[index])
                };
                let object = phrase(&tokens[cur + 1..], false);
                out.push(PatternParse {
                    page,
                    sentence: sentence.to_string(),
                    clause: String::new(),
                    pattern: "rule".to_string(),
                    subject,
                    verb,
                    object,
                    negative: neg,
                    roles: BTreeMap::new(),
                });
            }
        }
    }
    // 3. Adjective rule: `<NP> is/are [adv] <adjective> <preposition> ...`
    // (`your code is thus easier to reason through`, `constants are valid for
    // the run`). The copula definition path rejects a preposition after the
    // object, so this shape is the precise admission for those sentences.
    if out.is_empty()
        && window(tokens, &["is", "defined", "as"]).is_none()
        && window(tokens, &["are", "defined", "as"]).is_none()
        && let Some((index, mut neg)) = copula(tokens)
    {
        let subject = phrase(&tokens[..index], true);
        if !subject.is_empty() && !is_discourse_subject(&subject) {
            let mut cur = index + 1;
            while let Some(token) = tokens.get(cur) {
                if matches!(token.as_str(), "not" | "never") {
                    neg = true;
                    cur += 1;
                } else if matches!(
                    token.as_str(),
                    "thus"
                        | "therefore"
                        | "also"
                        | "still"
                        | "always"
                        | "often"
                        | "only"
                        | "just"
                        | "merely"
                        | "simply"
                ) {
                    cur += 1;
                } else {
                    break;
                }
            }
            let object = phrase(&tokens[cur..], false);
            let words: Vec<&str> = object.split_whitespace().collect();
            if words.len() >= 2 && is_preposition(words[1]) && !is_article(words[0]) {
                out.push(PatternParse {
                    page,
                    sentence: sentence.to_string(),
                    clause: String::new(),
                    pattern: "rule".to_string(),
                    subject,
                    verb: format!("{} {}", tokens[index], words[0]),
                    object,
                    negative: neg,
                    roles: BTreeMap::new(),
                });
            }
        }
    }
    out
}

/// The copula, including its contracted negative forms. The bool is the
/// initial negation, so `aren't just immutable` behaves like `are not just
/// immutable`.
fn copula(tokens: &[String]) -> Option<(usize, bool)> {
    tokens
        .iter()
        .enumerate()
        .find_map(|(index, token)| match token.as_str() {
            "is" | "are" => Some((index, false)),
            "isn't" | "aren't" => Some((index, true)),
            _ => None,
        })
}

fn is_article(token: &str) -> bool {
    matches!(token, "a" | "an" | "the")
}

/// A conditional is one rule: condition -> consequence. A leading `if` splits
/// at the first comma; a mid-sentence `if` splits at the token. The parse is
/// precise enough to admit as a claim because the cue is explicit.
fn conditional_rule(sentence: &str, page: usize, tokens: &[String]) -> Option<PatternParse> {
    if matches!(tokens.first().map(String::as_str), Some("if" | "unless")) {
        let (condition, consequence) = sentence.split_once(',')?;
        let condition_tokens = tokenize(condition);
        let consequence_tokens = tokenize(consequence);
        let subject = phrase(condition_tokens.get(1..).unwrap_or(&[]), true);
        let object = phrase(&consequence_tokens, false);
        if subject.is_empty() || object.is_empty() {
            return None;
        }
        return Some(PatternParse {
            page,
            sentence: sentence.to_string(),
            clause: String::new(),
            pattern: "rule".to_string(),
            subject,
            verb: if tokens[0] == "unless" {
                "unless-then".to_string()
            } else {
                "if-then".to_string()
            },
            object,
            negative: tokens[0] == "unless",
            roles: BTreeMap::new(),
        });
    }
    let index = tokens.iter().position(|token| token == "if")?;
    if index < 2 || index + 1 >= tokens.len() {
        return None;
    }
    let subject = phrase(&tokens[..index], true);
    let object = phrase(&tokens[index + 1..], false);
    if subject.is_empty() || object.is_empty() {
        return None;
    }
    Some(PatternParse {
        page,
        sentence: sentence.to_string(),
        clause: String::new(),
        pattern: "rule".to_string(),
        subject,
        verb: "if-then".to_string(),
        object,
        negative: false,
        roles: BTreeMap::new(),
    })
}

fn push_definition(
    out: &mut Vec<PatternParse>,
    sentence: &str,
    page: usize,
    pattern: &str,
    subject: String,
    verb: String,
    object: String,
) {
    if subject.is_empty() || object.is_empty() {
        return;
    }
    out.push(PatternParse {
        page,
        sentence: sentence.to_string(),
        clause: String::new(),
        pattern: pattern.to_string(),
        subject,
        verb,
        object,
        negative: false,
        roles: BTreeMap::new(),
    });
}

fn relations(
    sentence: &str,
    page: usize,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Vec<PatternParse> {
    let mut out = Vec::new();
    let mut passive = BTreeSet::new();
    if let Some(by) = tokens.iter().position(|token| token == "by")
        && let Some((verb_index, verb)) = tokens[..by]
            .iter()
            .enumerate()
            .rev()
            .find(|(_, token)| verbs.contains(*token))
        && let Some(aux) = tokens[..verb_index]
            .iter()
            .rposition(|token| is_auxiliary(token))
    {
        let subject = phrase(&tokens[..aux], true);
        let object = phrase(&tokens[by + 1..], false);
        if !subject.is_empty() && !object.is_empty() {
            passive.insert(verb_index);
            out.push(PatternParse {
                page,
                sentence: sentence.to_string(),
                clause: String::new(),
                pattern: "relation_passive".to_string(),
                subject: subject.clone(),
                verb: verb.clone(),
                object: object.clone(),
                negative: false,
                roles: BTreeMap::from([
                    ("agent".to_string(), object),
                    ("patient".to_string(), subject),
                ]),
            });
        }
    }
    // `X is said to <verb> Y`: an attributed relation. The speech verb is an
    // evidential, not the relation; the infinitival verb is the relation.
    if let Some(to) = tokens.iter().position(|token| token == "to")
        && to > 0
        && matches!(
            tokens[to - 1].as_str(),
            "said" | "reported" | "believed" | "claimed" | "thought" | "known"
        )
        && let Some((verb_index, verb)) = tokens
            .iter()
            .enumerate()
            .skip(to + 1)
            .find(|(_, token)| verbs.contains(*token))
    {
        let speech = to - 1;
        if let Some(aux) = tokens[..speech]
            .iter()
            .rposition(|token| is_auxiliary(token))
        {
            let subject = phrase(&tokens[..aux], true);
            let object = phrase(&tokens[verb_index + 1..], false);
            if !subject.is_empty() && !object.is_empty() {
                out.push(PatternParse {
                    page,
                    sentence: sentence.to_string(),
                    clause: String::new(),
                    pattern: "relation_reported".to_string(),
                    subject: subject.clone(),
                    verb: verb.clone(),
                    object: object.clone(),
                    negative: false,
                    roles: BTreeMap::from([
                        ("agent".to_string(), subject),
                        ("patient".to_string(), object),
                    ]),
                });
            }
        }
    }

    let mut active = Vec::new();
    for (index, verb) in tokens.iter().enumerate() {
        // A regular inflection (`describes`, `develops`, `reflects`) is not a
        // WordNet lemma; the stem test is the same one the clause reader uses.
        // Measured: without it, `The paper describes the architecture.` had no
        // parse at all, and the Other/NoVerb causes carried ordinary
        // transitive sentences.
        if !verbs.contains(verb)
            || is_auxiliary(verb)
            || is_definition_verb(verb)
            || passive.contains(&index)
        {
            continue;
        }
        if index > 0 && tokens[index - 1] == "to" {
            continue;
        }
        // The matrix verb is chosen, not merely accepted: when the sentence
        // holds an inflected verb (`changes`), a bare noun homograph (`state`)
        // is not the matrix verb (rule 36). With no inflected candidate the
        // homograph stands, so a sentence whose only verb doubles as a noun is
        // not lost (measured: a blanket refusal cost 20 real claims).
        let inflected =
            |candidate: &str| !verbs.contains(candidate) && verb_stem_in(candidate, verbs);
        if nouns.is_some_and(|wordnet| wordnet.is_noun(verb))
            && !inflected(verb)
            && !tokens[..index].iter().any(|token| is_auxiliary(token))
            && tokens.iter().any(|token| inflected(token))
        {
            continue;
        }
        if tokens
            .get(index + 1)
            .is_some_and(|token| is_preposition(token))
            && !tokens[index + 1..].iter().any(|token| is_year(token))
        {
            // A verb followed by a preposition is usually a PP complement
            // (`lives in Paris`, `looked at the moon`), not a graph relation.
            // A following explicit year is a temporal event (`died in 1995`),
            // not a reason to drop the relation.
            continue;
        }
        if index > 0
            && matches!(
                tokens[index - 1].as_str(),
                "was" | "were" | "is" | "are" | "been" | "being"
            )
            && !tokens.iter().any(|token| token == "by")
        {
            continue;
        }
        let is_matrix = |word: &str| verbs.contains(word) || verb_stem_in(word, verbs);
        let subject_tokens = appositive_subject_with(sentence, &is_matrix)
            .unwrap_or_else(|| tokens[..index].to_vec());
        let subject = subject_phrase(&subject_tokens);
        let object = phrase(&tokens[index + 1..], false);
        if subject.is_empty() || object.is_empty() {
            continue;
        }
        active.push((
            index,
            PatternParse {
                page,
                sentence: sentence.to_string(),
                clause: String::new(),
                pattern: "relation_active".to_string(),
                subject: subject.clone(),
                verb: verb.clone(),
                object: object.clone(),
                negative: false,
                roles: BTreeMap::from([
                    ("agent".to_string(), subject),
                    ("patient".to_string(), object),
                ]),
            },
        ));
    }
    out.extend(matrix_relations(active, tokens, verbs, nouns));
    out
}

/// One clause has one matrix verb. With a noun inventory, select the first
/// unambiguous finite verb whose subject ends in a noun and whose object
/// begins a noun phrase; a noun/verb homograph is the fallback only when no
/// unambiguous verb survives. A copula before a candidate makes the candidate
/// part of its complement, not the matrix. Without an inventory the old
/// all-candidates behavior remains for callers that have only a verb set.
fn matrix_relations(
    active: Vec<(usize, PatternParse)>,
    tokens: &[String],
    verbs: &BTreeSet<String>,
    nouns: Option<&crate::wordnet::WordNet>,
) -> Vec<PatternParse> {
    let Some(nouns) = nouns else {
        return active.into_iter().map(|(_, parse)| parse).collect();
    };
    let nounish = |token: &str| nouns.is_noun(token);
    let quantity = |word: &str| {
        word.chars().all(|ch| ch.is_ascii_digit())
            || matches!(
                word,
                "one"
                    | "two"
                    | "three"
                    | "four"
                    | "five"
                    | "six"
                    | "seven"
                    | "eight"
                    | "nine"
                    | "ten"
                    | "many"
                    | "some"
                    | "any"
                    | "all"
                    | "each"
                    | "every"
                    | "no"
            )
    };
    let finite = |index: usize, parse: &PatternParse| {
        let pronoun =
            |word: &str| matches!(word, "i" | "you" | "he" | "she" | "it" | "we" | "they");
        // A capitalized word outside the lexicon is a name (`Stilgar`,
        // `Agarves`); the lowercased token alone cannot tell.
        let proper = |word: &str| {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                return false;
            };
            let capitalized = first.to_uppercase().collect::<String>() + chars.as_str();
            parse.sentence.split_whitespace().any(|surface| {
                surface.trim_matches(|ch: char| !ch.is_alphanumeric()) == capitalized
            })
        };
        let subject_words: Vec<&str> = parse.subject.split_whitespace().collect();
        let subject_head = subject_words.last().is_some_and(|word| {
            nounish(word)
                || pronoun(word)
                || quantity(word)
                || proper(word)
                // A one-word subject outside the lexicon is a name (`Stilgar`);
                // it is not a function word and not an auxiliary.
                || (subject_words.len() == 1
                    && !is_auxiliary(word)
                    && !is_definition_verb(word))
        });
        let object_words: Vec<&str> = parse.object.split_whitespace().collect();
        let object_start = object_words.first().is_some_and(|word| {
            !is_auxiliary(word)
                && !is_definition_verb(word)
                && (is_determiner(word)
                    || nounish(word)
                    || quantity(word)
                    || pronoun(word)
                    || proper(word)
                    // A one-word object outside the verb lexicon is a name
                    // (`Agarves`), not a clause.
                    || (object_words.len() == 1
                        && !is_determiner(word)
                        && !verbs.contains(*word)))
        });
        // Only a be-copula owns the clause; `has/have/had` before a participle
        // is a perfect auxiliary, not the matrix.
        let is_copula = |word: &String| {
            matches!(
                word.as_str(),
                "is" | "are" | "was" | "were" | "be" | "been" | "being"
            )
        };
        // A copula before the candidate owns the clause; the candidate is in
        // its complement unless a relative pronoun opens a new clause.
        let before = &tokens[..index];
        let under_copula = before.iter().any(is_copula)
            && !before
                .iter()
                .any(|word| matches!(word.as_str(), "that" | "which" | "who"));
        // `term aim is ...`: the object starts with a noun followed by a
        // copula, so the candidate is a noun in the copula's subject, not its
        // own matrix verb. A copula in a later quoted clause does not count.
        let object_copula = object_words
            .first()
            .is_some_and(|word| nounish(word) || proper(word))
            && object_words.get(1).is_some_and(|word| {
                matches!(
                    *word,
                    "is" | "are" | "was" | "were" | "be" | "been" | "being"
                )
            });
        // `Bright stars shimmer across ...`: a one-word subject followed by a
        // noun/verb homograph and then a verb is a compound subject plus an
        // intransitive predicate, not a relation. The candidate is the subject
        // head (`stars`), not the matrix verb.
        let compound_subject = subject_words.len() == 1
            && nounish(&parse.verb)
            && object_words
                .first()
                .is_some_and(|word| verbs.contains(*word));
        // A one-word subject and a one-word object that is a verb form is the
        // same intransitive shape.
        let intransitive = subject_words.len() == 1
            && object_words.len() == 1
            && object_words
                .first()
                .is_some_and(|word| verbs.contains(*word));
        subject_head
            && object_start
            && !under_copula
            && !object_copula
            && !compound_subject
            && !intransitive
    };
    let chosen = active
        .iter()
        .find(|(index, parse)| finite(*index, parse) && !nouns.is_noun(&parse.verb))
        .map(|(index, _)| *index)
        .or_else(|| {
            active
                .iter()
                .find(|(index, parse)| finite(*index, parse))
                .map(|(index, _)| *index)
        });
    let Some(chosen) = chosen else {
        return Vec::new();
    };
    active
        .into_iter()
        .find(|(index, _)| *index == chosen)
        .map(|(_, parse)| vec![parse])
        .unwrap_or_default()
}

fn phrase(tokens: &[String], subject: bool) -> String {
    let mut start = 0usize;
    let mut end = tokens.len();
    while start < end && (stopword(&tokens[start]) || is_determiner(&tokens[start])) {
        start += 1;
    }
    while end > start {
        let token = &tokens[end - 1];
        if (subject && is_auxiliary(token)) || stopword(token) || is_determiner(token) {
            end -= 1;
        } else {
            break;
        }
    }
    // A bare pronoun is the head of its own noun phrase: `It is raining`. The
    // stopword/determiner strip removes it, so restore it when nothing is left.
    if subject
        && start == end
        && let Some(first) = tokens.first()
        && is_pronoun(first)
    {
        return first.clone();
    }
    tokens[start..end].join(" ")
}

fn window(tokens: &[String], needle: &[&str]) -> Option<usize> {
    if needle.is_empty() || tokens.len() < needle.len() {
        return None;
    }
    (0..=tokens.len() - needle.len()).find(|index| {
        tokens[*index..*index + needle.len()]
            .iter()
            .zip(needle)
            .all(|(a, b)| a == b)
    })
}

fn is_year(token: &str) -> bool {
    let digits: String = token.chars().filter(char::is_ascii_digit).collect();
    digits.len() == 4
        && digits
            .parse::<u32>()
            .is_ok_and(|year| (1900..=2099).contains(&year))
}

pub(crate) fn is_preposition(token: &str) -> bool {
    matches!(
        token,
        "at" | "onto"
            | "to"
            | "with"
            | "in"
            | "on"
            | "for"
            | "from"
            | "behind"
            | "up"
            | "down"
            | "as"
            | "by"
            | "about"
            | "over"
            | "under"
            | "through"
            | "into"
            | "across"
            | "toward"
            | "towards"
    )
}

fn is_clause_marker(token: &str) -> bool {
    matches!(
        token,
        "that"
            | "which"
            | "who"
            | "whom"
            | "whose"
            | "where"
            | "when"
            | "while"
            | "because"
            | "although"
            | "though"
            | "since"
            | "if"
            | "whether"
            | "unless"
    )
}

fn is_reporting_verb(token: &str) -> bool {
    matches!(
        token,
        "asserts" | "assert" | "says" | "say" | "claims" | "claim" | "states" | "state"
    )
}

fn is_discourse_subject(subject: &str) -> bool {
    matches!(
        subject,
        "i" | "we" | "you" | "we'll" | "we've" | "you'll" | "you've" | "i'll" | "i've" | "let's"
    ) || subject.starts_with("we'll ")
        || subject.starts_with("we've ")
        || subject.starts_with("you'll ")
        || subject.starts_with("we ")
        || subject.starts_with("you ")
}

fn is_past_participle(token: &str, verbs: &BTreeSet<String>) -> bool {
    if !verbs.contains(token) {
        return false;
    }
    if token.len() >= 4
        && token.ends_with("ed")
        && !matches!(
            token,
            "need" | "seed" | "feed" | "weed" | "bleed" | "speed" | "breed"
        )
    {
        return true;
    }
    matches!(
        token,
        "built"
            | "made"
            | "set"
            | "put"
            | "run"
            | "known"
            | "shown"
            | "given"
            | "taken"
            | "written"
            | "read"
            | "found"
            | "bound"
            | "held"
            | "kept"
            | "sent"
            | "left"
            | "lost"
            | "seen"
            | "done"
            | "gone"
            | "begun"
            | "drawn"
            | "grown"
            | "thrown"
            | "chosen"
            | "broken"
            | "spoken"
            | "driven"
            | "hidden"
            | "forbidden"
            | "forgotten"
            | "split"
            | "cut"
            | "hit"
            | "cast"
    )
}

fn is_definition_verb(token: &str) -> bool {
    matches!(
        token,
        "require" | "requires" | "depend" | "depends" | "mean" | "means"
    )
}

trait ReplaceFirst {
    fn replace_first(self, prefix: &str) -> String;
}

impl ReplaceFirst for String {
    fn replace_first(self, prefix: &str) -> String {
        self.strip_prefix(prefix)
            .map(str::to_string)
            .unwrap_or(self)
    }
}

#[cfg(test)]
mod matrix_verb_tests {
    use super::*;

    #[test]
    #[ignore = "needs WordNet: set RHEO_LEXICONS"]
    fn a_noun_homograph_yields_to_an_inflected_verb() {
        let Ok(dir) = std::env::var("RHEO_LEXICONS") else {
            return;
        };
        let wordnet = crate::wordnet::WordNet::load_cached(
            std::path::Path::new(&dir),
            Some(&crate::wordnet::shared_cache_dir()),
        )
        .expect("wordnet");
        let check = |sentence: &str| {
            parse_sentence_with_wordnet(sentence, 0, wordnet.verb_forms(), &wordnet)
        };
        // `changes` is the matrix verb; `state` (a noun) is not.
        let parses = check("An action changes how that state evolves.");
        assert!(
            parses.iter().all(|parse| parse.verb != "state"),
            "a noun homograph is not the matrix verb: {parses:?}"
        );
        // The second sentence yields no relation parse at all (measured), so
        // the selector cannot be tested on it; the homograph rule is pinned by
        // the first sentence alone.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verbs() -> BTreeSet<String> {
        [
            "possess",
            "possessed",
            "kill",
            "killed",
            "strike",
            "struck",
            "hit",
            "imply",
            "implies",
            "require",
            "requires",
            "depend",
            "depends",
            "mean",
            "means",
            "possess",
            "unfold",
            "unfolds",
            "be",
            "is",
            "are",
            "was",
            "were",
            "been",
            "being",
            "define",
            "defined",
            "rain",
            "rains",
            "raining",
            "have",
            "has",
            "had",
            "fly",
            "flies",
            "flying",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    }

    #[test]
    fn a_subject_appositive_is_not_part_of_the_subject() {
        let parsed = parse_sentence(
            "The implicate order, a holistic order, is universal.",
            1,
            &verbs(),
        );
        assert!(
            parsed
                .iter()
                .any(|parse| parse.subject == "implicate order" && parse.object == "universal"),
            "{parsed:?}"
        );
        assert!(
            parsed
                .iter()
                .all(|parse| !parse.subject.contains("holistic")),
            "{parsed:?}"
        );
        // A coordinated subject is not an appositive.
        assert!(
            appositive_subject("The cat, the dog, and the bird are animals.").is_none(),
            "a coordinated subject must not be stripped"
        );
    }

    #[test]
    fn a_non_copular_subject_appositive_is_not_part_of_the_subject() {
        let parsed = parse_sentence(
            "The implicate order, a holistic order, unfolds the whole.",
            1,
            &verbs(),
        );
        assert!(
            parsed
                .iter()
                .any(|parse| parse.subject == "implicate order" && parse.object == "whole"),
            "{parsed:?}"
        );
        assert!(
            parsed
                .iter()
                .all(|parse| !parse.subject.contains("holistic")),
            "{parsed:?}"
        );
        // A coordinated subject is not an appositive, even before a content
        // matrix verb.
        assert!(
            appositive_subject_with("The cat, the dog, and the bird run.", &|word| word == "run")
                .is_none(),
            "a coordinated subject must not be stripped"
        );
    }

    #[test]
    fn a_pronoun_is_a_subject_but_not_a_definiendum() {
        for (sentence, kind) in [
            ("It is raining.", "state"),
            ("It is green.", "property"),
            ("They are complete.", "property"),
            ("This is 20.", "value"),
            ("That is green.", "property"),
        ] {
            let parsed = parse_sentence(sentence, 1, &verbs());
            assert!(
                parsed
                    .iter()
                    .any(|parse| parse.pattern == kind && is_pronoun(&parse.subject)),
                "{sentence}: expected {kind}: {parsed:?}"
            );
        }
        // A pronoun subject is not a term, so it never defines one.
        for sentence in ["It is a cat.", "They are mammals.", "That is a cat."] {
            let parsed = parse_sentence(sentence, 1, &verbs());
            assert!(
                parsed.iter().all(|parse| parse.pattern != "definition"),
                "{sentence}: a pronoun must not define a term: {parsed:?}"
            );
        }
        // `which` is interrogative/relative, never a declarative subject.
        let question = parse_sentence("Which is green.", 1, &verbs());
        assert!(question.is_empty(), "{question:?}");
    }

    #[test]
    fn an_intransitive_modal_is_a_rule() {
        // `All cats can fly` has no object; the modal + verb is the predicate.
        let parsed = parse_sentence("All cats can fly.", 1, &verbs());
        assert!(
            parsed.iter().any(|parse| parse.pattern == "rule"
                && parse.subject == "cats"
                && parse.verb.contains("can")),
            "{parsed:?}"
        );
        // The conclusion's discourse marker is not the subject.
        let conclusion = parse_sentence("Therefore, Fluffy can fly.", 1, &verbs());
        assert!(
            conclusion
                .iter()
                .any(|parse| parse.pattern == "rule" && parse.subject == "fluffy"),
            "{conclusion:?}"
        );
    }

    #[test]
    fn a_kind_of_cue_is_the_class_definition() {
        for (sentence, subject, object) in [
            ("A robin is a type of bird.", "robin", "bird"),
            ("Dogs are a kind of mammal.", "dogs", "mammal"),
            ("The whale is a species of mammal.", "whale", "mammal"),
            ("A circle is a form of ellipse.", "circle", "ellipse"),
        ] {
            let parsed = parse_sentence(sentence, 1, &verbs());
            assert!(
                parsed.iter().any(|parse| parse.pattern == "definition"
                    && parse.subject == subject
                    && parse.object == object),
                "{sentence}: {parsed:?}"
            );
            assert!(
                parsed
                    .iter()
                    .all(|parse| !parse.object.starts_with("type of")
                        && !parse.object.starts_with("kind of")
                        && !parse.object.starts_with("species of")),
                "{sentence}: the cue must consume the object: {parsed:?}"
            );
        }
        // A particular subject is not a universal premise, and a pronoun is not
        // a term: both refuse rather than keep `type of ...` as the object.
        for sentence in ["Some robins are a type of bird.", "It is a kind of test."] {
            let parsed = parse_sentence(sentence, 1, &verbs());
            assert!(
                parsed.iter().all(|parse| parse.pattern != "definition"),
                "{sentence}: {parsed:?}"
            );
        }
    }

    #[test]
    fn a_parenthetical_is_an_aside() {
        // `(90 degrees)` is an aside, not part of the object; without the strip
        // the object is `four right angles 90 degrees` and the property chain
        // cannot join the conclusion's `four right angles`.
        let parsed = parse_sentence(
            "All rectangles have four right angles (90 degrees).",
            1,
            &verbs(),
        );
        assert!(
            parsed
                .iter()
                .any(|parse| parse.pattern == "has" && parse.object == "four right angles"),
            "{parsed:?}"
        );
        assert!(
            parsed.iter().all(|parse| !parse.object.contains("90")),
            "{parsed:?}"
        );
        // A mid-sentence parenthetical is not stripped: it is not an aside.
        let mid = without_parenthetical("The clause (which is long) is true.");
        assert!(mid.contains("which is long"), "{mid:?}");
    }

    #[test]
    fn a_multi_word_label_splits_its_premise() {
        // `Example of a Sound Argument:` is a 5-word label whose cue is
        // `example`; `Premise 1:` then splits again, so the premise is a claim.
        let parsed = parse_sentence(
            "Example of a Sound Argument: Premise 1: All squares have four equal sides.",
            1,
            &verbs(),
        );
        assert!(
            parsed.iter().any(|parse| parse.pattern == "has"
                && parse.subject == "squares"
                && parse.object == "four equal sides"),
            "{parsed:?}"
        );
        assert!(
            parsed
                .iter()
                .all(|parse| !parse.subject.contains("sound argument")),
            "the label is not the subject: {parsed:?}"
        );
        // A curly apostrophe is one word, so the 6-word label still splits.
        let curly = parse_sentence(
            "Let\u{2019}s assume this is true Conclusion: Therefore, the shape has four equal sides.",
            1,
            &verbs(),
        );
        assert!(
            curly
                .iter()
                .any(|parse| parse.pattern == "has" && parse.subject == "shape"),
            "{curly:?}"
        );
    }

    #[test]
    fn copula_defines_a_short_subject_only() {
        let parsed = parse_sentence("Ownership is a set of rules.", 1, &verbs());
        assert!(
            parsed.iter().any(|parse| parse.pattern == "definition"),
            "{parsed:?}"
        );
        // A subordinate clause is not a definiendum.
        let clause = parse_sentence(
            "Because ownership is a new concept, it takes time.",
            1,
            &verbs(),
        );
        assert!(
            clause.iter().all(|parse| parse.pattern != "definition"),
            "{clause:?}"
        );
        // A passive `is <verb>` has no definiens.
        let passive = parse_sentence("Ownership is defined out of the discussion.", 1, &verbs());
        assert!(
            passive.iter().all(|parse| parse.pattern != "definition"),
            "{passive:?}"
        );
    }

    #[test]
    fn copula_predicates_have_distinct_kinds() {
        let relative = parse_sentence(
            "All that is clear about the theory is that it contains a rule.",
            1,
            &verbs(),
        );
        assert!(
            relative.iter().any(|parse| {
                parse.pattern == "state" && parse.subject.contains("all that is clear")
            }),
            "{relative:?}"
        );
        let coordinated = parse_sentence("A and B are complete.", 1, &verbs());
        assert!(
            coordinated
                .iter()
                .any(|parse| parse.pattern == "property" && parse.subject == "a and b"),
            "{coordinated:?}"
        );
        for (sentence, kind) in [
            ("The path is complete.", "property"),
            (
                "The web server is local, loopback-only, and dependency-free.",
                "property",
            ),
            ("The limit is 20.", "value"),
            ("The language is Go.", "value"),
            ("The risk is that it certifies a misreading.", "state"),
            ("Admission is now a checked transaction.", "definition"),
        ] {
            let parsed = parse_sentence(sentence, 1, &verbs());
            assert!(
                parsed.iter().any(|parse| parse.pattern == kind),
                "{sentence}: expected {kind}: {parsed:?}"
            );
        }
    }

    #[test]
    fn a_cataphoric_lead_in_splits_but_a_thought_frame_does_not() {
        let lead = parse_sentence("The following syllogism: a dog is a mammal.", 1, &verbs());
        assert!(
            lead.iter()
                .any(|parse| parse.subject == "dog" && parse.object == "mammal"),
            "{lead:?}"
        );
        let label = parse_sentence("Premise II: a dog is a mammal.", 1, &verbs());
        assert!(
            label.iter().any(|parse| parse.subject == "dog"),
            "{label:?}"
        );
        let thought = parse_sentence("He thought: a dog is a mammal.", 1, &verbs());
        assert!(
            thought.iter().all(|parse| parse.subject != "dog"),
            "{thought:?}"
        );
    }

    #[test]
    fn a_particular_quantifier_is_not_a_universal_definition() {
        let particular = parse_sentence("Some professors are musicians.", 1, &verbs());
        assert!(
            particular.iter().all(|parse| parse.pattern != "definition"),
            "{particular:?}"
        );
        let universal = parse_sentence("All professors are musicians.", 1, &verbs());
        assert!(
            universal
                .iter()
                .any(|parse| parse.subject == "professors" && parse.object == "musicians"),
            "{universal:?}"
        );
    }

    #[test]
    fn plural_copula_defines_a_noun_phrase() {
        let parsed = parse_sentence(
            "Closures are anonymous functions you can save in a variable.",
            1,
            &verbs(),
        );
        assert!(
            parsed
                .iter()
                .any(|parse| parse.pattern == "definition" && parse.subject == "closures"),
            "{parsed:?}"
        );
    }

    #[test]
    fn mean_as_an_adjective_is_not_a_definition() {
        let parsed = parse_sentence(
            "As explained earlier the quantum potential merely represents the mean self-acceleration of the particle.",
            1,
            &verbs(),
        );
        assert!(
            parsed.iter().all(|parse| parse.pattern != "definition"),
            "{parsed:?}"
        );
        // `means` with a short definiendum still is one.
        let parsed = parse_sentence("Process means the primitive notion.", 1, &verbs());
        assert!(
            parsed.iter().any(|parse| parse.pattern == "definition"),
            "{parsed:?}"
        );
    }

    #[test]
    fn active_and_passive_keep_roles() {
        let active = parse_sentence("The Baron possessed Alia.", 79, &verbs());
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].pattern, "relation_active");
        assert_eq!(active[0].subject, "baron");
        assert_eq!(active[0].object, "alia");
        assert_eq!(
            active[0].roles.get("agent").map(String::as_str),
            Some("baron")
        );
        assert_eq!(
            active[0].roles.get("patient").map(String::as_str),
            Some("alia")
        );

        let passive = parse_sentence("Alia was possessed by the Baron.", 79, &verbs());
        assert_eq!(passive.len(), 1);
        assert_eq!(passive[0].pattern, "relation_passive");
        assert_eq!(passive[0].subject, "alia");
        assert_eq!(passive[0].object, "baron");
        assert_eq!(
            passive[0].roles.get("agent").map(String::as_str),
            Some("baron")
        );
        assert_eq!(
            passive[0].roles.get("patient").map(String::as_str),
            Some("alia")
        );
    }

    #[test]
    fn negation_is_negative_and_not_positive() {
        let parses = parse_sentence("A model does not imply truth.", 1, &verbs());
        assert_eq!(parses.len(), 1);
        assert_eq!(parses[0].pattern, "negation");
        assert!(parses[0].negative);
        assert_eq!(parses[0].subject, "model");
        assert_eq!(parses[0].object, "truth");
    }

    #[test]
    fn a_leading_no_is_a_negation_of_the_subject() {
        for (sentence, subject) in [
            ("No model implies truth.", "model"),
            ("No response is compressed.", "response"),
        ] {
            let parses = parse_sentence(sentence, 1, &verbs());
            assert!(
                parses
                    .iter()
                    .any(|parse| parse.negative && parse.subject == subject),
                "{sentence}: {parses:?}"
            );
        }
    }

    #[test]
    fn multiple_definition_cues_keep_multiple_parses() {
        let parses = parse_sentence(
            "A rule requires a proof and the proof depends on a source.",
            1,
            &verbs(),
        );
        let patterns: BTreeSet<&str> = parses.iter().map(|parse| parse.pattern.as_str()).collect();
        assert!(patterns.contains("requires"));
        assert!(patterns.contains("depends_on"));
    }

    #[test]
    fn attribute_clauses_carry_the_attribute_role() {
        let parsed = parse_sentence("The liver's color is brown.", 1, &verbs());
        eprintln!("parsed={parsed:?}");
        assert!(
            parsed.iter().any(|parse| parse.pattern == "attribute"
                && parse.subject == "liver"
                && parse.roles.get("attribute").map(String::as_str) == Some("color")),
            "{parsed:?}"
        );
    }

    #[test]
    fn definitions_are_spanned() {
        let parses = parse_sentence("Process is defined as the primitive notion.", 1, &verbs());
        assert_eq!(parses.len(), 1);
        assert_eq!(parses[0].pattern, "definition");
        assert_eq!(parses[0].subject, "process");
        assert_eq!(parses[0].object, "primitive notion");
        assert_eq!(parses[0].page, 1);
    }

    #[test]
    fn modal_and_passive_rules_extract_cleanly() {
        let mut v = verbs();
        for extra in ["stay", "omitted", "used", "collected", "reserved", "store"] {
            v.insert(extra.to_string());
        }
        let modal = parse_sentence("Values must stay in one sort.", 2, &v);
        assert!(
            modal.iter().any(|p| p.pattern == "rule"
                && p.subject == "values"
                && p.verb == "must stay"
                && !p.negative),
            "{modal:?}"
        );
        let neg_modal = parse_sentence("Keywords can't be used as names.", 2, &v);
        assert!(
            neg_modal
                .iter()
                .any(|p| p.pattern == "rule" && p.subject == "keywords" && p.negative),
            "{neg_modal:?}"
        );
        let passive = parse_sentence("Basic types are collected into aggregates.", 2, &v);
        assert!(
            passive.iter().any(|p| p.pattern == "rule"
                && p.subject == "basic types"
                && p.verb == "are collected"),
            "{passive:?}"
        );
        // Compound sentence with negation in second clause preserves first clause.
        let compound = parse_sentence(
            "Go has 25 keywords that may be used only where syntax permits; keywords can't be used as names.",
            2,
            &v,
        );
        assert!(compound.iter().any(|p| p.pattern == "has"), "{compound:?}");
        assert!(
            compound.iter().any(|p| p.pattern == "rule" && p.negative),
            "{compound:?}"
        );
        // Discourse subjects are excluded from rules.
        let discourse = parse_sentence("We may see this later.", 2, &v);
        assert!(
            discourse.iter().all(|p| p.pattern != "rule"),
            "{discourse:?}"
        );
    }
    #[test]
    fn a_stated_syllogism_splits_into_premises_and_a_conclusion() {
        let clauses = split_clauses_with(
            "A dog is a mammal, a mammal is an animal, therefore a dog is an animal.",
            &|word| matches!(word, "possess" | "kill" | "strike"),
        );
        assert_eq!(
            clauses,
            vec![
                "A dog is a mammal",
                "a mammal is an animal",
                "Therefore, a dog is an animal.",
            ],
            "{clauses:?}"
        );
    }
    #[test]
    fn a_parenthetical_closure_is_its_own_clause_context() {
        let clauses = split_clauses_with(
            "In practice, chains state the closure (as in: a dog is a mammal, a mammal is an animal, therefore a dog is an animal). GACS has three tops.",
            &|word| matches!(word, "has"),
        );
        assert!(
            clauses.iter().any(|clause| clause == "a dog is a mammal"),
            "{clauses:?}"
        );
        assert!(
            clauses
                .iter()
                .any(|clause| clause == "a mammal is an animal"),
            "{clauses:?}"
        );
        assert!(
            clauses
                .iter()
                .any(|clause| clause.starts_with("Therefore,")),
            "{clauses:?}"
        );
        assert!(
            !clauses.iter().any(|clause| clause.contains("as in")),
            "{clauses:?}"
        );
    }

    #[test]
    fn a_label_colon_with_a_non_breaking_space_splits() {
        let clauses = split_clauses_with("Premise 1:\u{a0}All cats are mammals.", &|word| {
            word == "are"
        });
        assert!(
            clauses
                .iter()
                .any(|clause| clause == "All cats are mammals."),
            "{clauses:?}"
        );
    }
    #[test]
    fn a_dictionary_entry_is_a_definition_claim() {
        let cases: &[(&str, &[&str], &str)] = &[
            (
                "hyperpnea, hyperpnoea (hi-purp-ne'ah) [G. hyper, overmuch, + pnoe, breathing.] A condition in which the respiration is deeper and more rapid than normal.",
                &["hyperpnea", "hyperpnoea"],
                "condition in which the respiration is deeper and more rapid than normal",
            ),
            (
                "hyperten'sion [G. hyper, over, + L. tendere, to stretch.] Supertension.",
                &["hypertension"],
                "supertension",
            ),
            (
                "abdomen (ab-dom-in) n. A part of the body between the thorax and the pelvis.",
                &["abdomen"],
                "part of the body between the thorax and the pelvis",
            ),
            (
                "hyperplas'tic. Relating to hyperplasia.",
                &["hyperplastic"],
                "relating to hyperplasia",
            ),
            ("ABG arterial blood gas.", &["abg"], "arterial blood gas"),
            (
                "pneumonia (nu-mo'nJ-ah) [G. pneumdn, lung.] i. Inflammation of the lungs, pneumonitis.",
                &["pneumonia"],
                "inflammation of the lungs pneumonitis",
            ),
        ];
        for (sentence, subjects, object) in cases {
            let parses = parse_sentence(sentence, 1, &verbs());
            let entries: Vec<&PatternParse> = parses
                .iter()
                .filter(|parse| parse.pattern == "dictionary_definition")
                .collect();
            assert_eq!(entries.len(), subjects.len(), "{sentence}: {parses:?}");
            for (entry, subject) in entries.iter().zip(subjects.iter()) {
                assert_eq!(entry.subject, *subject, "{sentence}");
                assert_eq!(entry.object, *object, "{sentence}");
                assert_eq!(entry.verb, "is", "{sentence}");
                assert!(!entry.negative, "{sentence}");
                assert!(
                    !entry.object.contains('[') && !entry.object.contains('('),
                    "{sentence}"
                );
            }
        }
        let abdomen = parse_sentence("abdomen (ab-dom-in) n. A part of the body.", 1, &verbs());
        let entry = abdomen
            .iter()
            .find(|parse| parse.pattern == "dictionary_definition")
            .expect("abdomen entry");
        assert_eq!(entry.roles.get("pos").map(String::as_str), Some("n"));
    }

    #[test]
    fn a_finite_or_cross_reference_fragment_is_not_a_dictionary_entry() {
        let v = verbs();
        for sentence in [
            "Introduction [something] The system is stable.",
            "effusion [G. effusio.] See ascites.",
            "foo [G. bar. A fragment here.",
            "It (it) n. A thing.",
            "Some (som) n. A thing.",
            "Smith (1960) studied fossils.",
        ] {
            let parses = parse_sentence(sentence, 1, &v);
            assert!(
                !parses
                    .iter()
                    .any(|parse| parse.pattern == "dictionary_definition"),
                "{sentence}: {parses:?}"
            );
        }
        // A one-letter fragment is an enumeration remnant, never a definiens.
        let remnant = parse_sentence("pneumonia (nu-mo'nJ-ah) [G. pneumdn, lung.] i.", 1, &v);
        assert!(
            !remnant
                .iter()
                .any(|parse| parse.pattern == "dictionary_definition"),
            "{remnant:?}"
        );
        // A bracketed normal sentence is not an entry either: no marker
        // survives the finite-fragment guard.
        let prose = parse_sentence("The result (see Fig. 2) shows a rise.", 1, &v);
        assert!(
            !prose
                .iter()
                .any(|parse| parse.pattern == "dictionary_definition"),
            "{prose:?}"
        );
        // Running headers at a page top are not acronym headwords; a real
        // all-caps headword (`ABG arterial blood gas.`) is still admitted.
        for header in [
            "LIVER Litt'le's disease [William John Little, English surgeon.] Lateral sclerosis.",
            "LIVER 569 LOBULUS",
        ] {
            let parses = parse_sentence(header, 1, &v);
            assert!(
                !parses
                    .iter()
                    .any(|parse| parse.pattern == "dictionary_definition"),
                "{header}: {parses:?}"
            );
        }
        let acronym = parse_sentence("ABG arterial blood gas.", 1, &v);
        assert!(
            acronym
                .iter()
                .any(|parse| parse.pattern == "dictionary_definition" && parse.subject == "abg"),
            "{acronym:?}"
        );
    }

    #[test]
    fn a_copular_definition_still_parses_as_a_definition() {
        let parses = parse_sentence("A dog is a mammal.", 1, &verbs());
        assert!(
            parses
                .iter()
                .any(|parse| parse.pattern == "definition" && parse.subject.contains("dog")),
            "{parses:?}"
        );
        assert!(
            !parses
                .iter()
                .any(|parse| parse.pattern == "dictionary_definition"),
            "{parses:?}"
        );
    }
}
