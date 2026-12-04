//! Review ledger and profile-fragment compiler.
//!
//! Pattern parses are proposals. A decision accepts or rejects each proposal.
//! Accepted proposals become a relation line, event attestation, role bindings,
//! and `.rhl` facts. Rejected proposals stay in the ledger as negative evidence.

use crate::cues;
use crate::patterns::PatternParse;
use crate::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub id: String,
    pub relation: String,
    pub label: String,
    pub cues: Vec<String>,
    pub roles: BTreeMap<String, String>,
    pub page: usize,
    pub sentence: String,
    pub verb: String,
    pub voice: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerRow {
    pub proposal: Proposal,
    pub status: String,
    pub reason: String,
}

pub fn roster(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut out = BTreeMap::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 2 {
            return Err(format!(
                "{}:{}: expected id, display, aliases",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        let display = fields[1].trim();
        out.insert(id.to_lowercase(), id.to_string());
        out.insert(display.to_lowercase(), id.to_string());
        if let Some(aliases) = fields.get(2) {
            for alias in aliases.split('|') {
                let alias = alias.trim().to_lowercase();
                if !alias.is_empty() {
                    out.insert(alias, id.to_string());
                }
            }
        }
    }
    Ok(out)
}

pub fn propose(
    parses: &[PatternParse],
    wordnet: &WordNet,
    roster: &BTreeMap<String, String>,
) -> Vec<Proposal> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for parse in parses {
        if parse.negative
            || parse.pattern != "relation_active"
                && parse.pattern != "relation_passive"
                && parse.pattern != "relation_reported"
        {
            continue;
        }
        if parse.pattern == "relation_active" && starts_preposition(&parse.object) {
            continue;
        }
        let relation = wordnet.inflected_lemma(&parse.verb);
        if relation.is_empty() {
            continue;
        }
        // A deterministic NP/chunk parser. The subject and object are regions
        // before a preposition/comma/conjunction; a possessive selects the
        // region tail; an object with a following finite verb is a clause, not
        // a patient. A later entity in a PP is never the patient.
        let mut roles = BTreeMap::new();
        if parse.pattern == "relation_passive" {
            // A relative subject (`… the baliset which had been sent …`) is
            // the antecedent, not the preceding sentence subject.
            let relative = parse
                .subject
                .split_whitespace()
                .any(|word| matches!(word, "which" | "who" | "that"))
                || parse
                    .sentence
                    .split_whitespace()
                    .any(|word| matches!(word, "which" | "who" | "that"));
            let patient = if relative {
                let words: Vec<String> = normalize_phrase(&parse.subject)
                    .split_whitespace()
                    .map(str::to_string)
                    .collect();
                resolve_tail(&words, roster)
            } else {
                resolve_np(&parse.sentence, &parse.subject, roster)
            };
            if let Some(patient) = patient {
                roles.insert("patient".to_string(), patient);
            }
            if let Some(agent) = resolve_by(&parse.object, roster) {
                roles.insert("agent".to_string(), agent);
            }
        } else if parse.pattern == "relation_reported" {
            // The reported complement is the object: `employ this form of
            // quantum mechanics` binds the term inside the PP, not the
            // leading light noun.
            let agent = resolve_np(&parse.sentence, &parse.subject, roster);
            let patient = resolve_phrase(&parse.object, roster).or_else(|| {
                resolve_object(
                    &parse.sentence,
                    &parse.object,
                    roster,
                    wordnet,
                    &parse.verb,
                    &parse.verb,
                )
            });
            if let Some(agent) = agent {
                roles.insert("agent".to_string(), agent);
            }
            if let Some(patient) = patient {
                roles.insert("patient".to_string(), patient);
            }
        } else if let Some((agent, patient)) = reduced_passive(parse, roster, wordnet) {
            roles.insert("patient".to_string(), patient);
            roles.insert("agent".to_string(), agent);
        } else {
            let agent = resolve_np(&parse.sentence, &parse.subject, roster);
            let patient = resolve_object(
                &parse.sentence,
                &parse.object,
                roster,
                wordnet,
                &parse.verb,
                &parse.verb,
            );
            if let Some(agent) = agent {
                roles.insert("agent".to_string(), agent);
            }
            if let Some(patient) = patient {
                roles.insert("patient".to_string(), patient);
            }
        }
        if roles.is_empty() {
            continue;
        }
        let key = (
            relation.clone(),
            parse.page,
            parse.sentence.clone(),
            roles.clone(),
        );
        if !seen.insert(key) {
            continue;
        }
        let mut cues_set: BTreeSet<String> = cues::forms(&relation);
        cues_set.insert(parse.verb.clone());
        let cues: Vec<String> = cues_set.into_iter().collect();
        out.push(Proposal {
            id: format!("p{}", out.len() + 1),
            label: format!("{relation} events"),
            relation,
            cues,
            roles,
            page: parse.page,
            sentence: parse.sentence.clone(),
            verb: parse.verb.clone(),
            voice: match parse.pattern.as_str() {
                "relation_passive" => "passive",
                "relation_reported" => "reported",
                _ => "active",
            }
            .to_string(),
        });
    }
    out
}

pub fn decisions(path: &Path) -> Result<BTreeMap<String, bool>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut out = BTreeMap::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split_whitespace();
        let action = fields.next().unwrap_or_default();
        let id = fields
            .next()
            .ok_or_else(|| format!("{}:{}: expected action and id", path.display(), index + 1))?;
        let accept = match action {
            "accept" => true,
            "reject" => false,
            other => {
                return Err(format!(
                    "{}:{}: unknown action `{other}`; expected accept or reject",
                    path.display(),
                    index + 1
                ));
            }
        };
        if out.insert(id.to_string(), accept).is_some() {
            return Err(format!(
                "{}:{}: duplicate decision for `{id}`",
                path.display(),
                index + 1
            ));
        }
    }
    Ok(out)
}

pub fn apply(proposals: &[Proposal], decisions: &BTreeMap<String, bool>) -> Vec<LedgerRow> {
    proposals
        .iter()
        .map(|proposal| {
            let (status, reason) = match decisions.get(&proposal.id) {
                Some(true) => ("accepted", "reviewed"),
                Some(false) => ("rejected", "reviewed"),
                None => ("pending", "no decision"),
            };
            LedgerRow {
                proposal: proposal.clone(),
                status: status.to_string(),
                reason: reason.to_string(),
            }
        })
        .collect()
}

pub fn write(rows: &[LedgerRow], dir: &Path) -> Result<(), String> {
    write_with_scenes(rows, dir, &BTreeMap::new())
}

pub fn write_with_scenes(
    rows: &[LedgerRow],
    dir: &Path,
    page_scene: &BTreeMap<usize, (String, usize)>,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut review = String::from("# id\tstatus\trelation\tpage\troles\tquote\n");
    for row in rows {
        let roles = row
            .proposal
            .roles
            .iter()
            .map(|(role, entity)| format!("{role}={entity}"))
            .collect::<Vec<_>>()
            .join(",");
        review.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            row.proposal.id,
            row.status,
            row.proposal.relation,
            row.proposal.page,
            roles,
            clean(&row.proposal.sentence)
        ));
    }
    fs::write(dir.join("review.tsv"), review).map_err(|error| error.to_string())?;
    let mut coverage_tsv = String::from(
        "# page	accepted	rejected	pending
",
    );
    for (page, (accepted, rejected, pending)) in coverage(rows) {
        coverage_tsv.push_str(&format!("{page}\t{accepted}\t{rejected}\t{pending}\n"));
    }
    fs::write(dir.join("coverage.tsv"), coverage_tsv).map_err(|error| error.to_string())?;

    let accepted: Vec<&LedgerRow> = rows.iter().filter(|row| row.status == "accepted").collect();
    let mut relations: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for row in &accepted {
        relations
            .entry(row.proposal.relation.clone())
            .or_default()
            .extend(row.proposal.cues.iter().cloned());
    }
    let mut profile = String::from("# reviewed relation fragments\n");
    for (relation, cues) in &relations {
        let label = accepted
            .iter()
            .find(|row| &row.proposal.relation == relation)
            .map(|row| row.proposal.label.as_str())
            .unwrap_or(relation);
        let roles = accepted
            .iter()
            .find(|row| &row.proposal.relation == relation)
            .map(|row| role_order(&row.proposal.roles))
            .unwrap_or_default();
        profile.push_str(&format!(
            "relation\t{relation}\t{label}\t{}\t{roles}\n",
            cues.iter().cloned().collect::<Vec<_>>().join("|")
        ));
    }
    fs::write(dir.join("profile.fragment.tsv"), profile).map_err(|error| error.to_string())?;

    let mut events = String::from("# id\tevent\tpage\tquote\n");
    let mut roles = String::from("# event\trole\tentity\n");
    let mut narrative = String::new();
    for row in &accepted {
        let event = event_id(&row.proposal);
        events.push_str(&format!(
            "{event}\t{}\t{}\t{}\n",
            row.proposal.relation,
            row.proposal.page,
            clean(&row.proposal.sentence)
        ));
        for (role, entity) in &row.proposal.roles {
            roles.push_str(&format!("{event}\t{role}\t{entity}\n"));
            narrative.push_str(&format!(
                "fact @src(\"review:p{}\") event_role({event}, {role}, {entity}).\n",
                row.proposal.page
            ));
        }
        narrative.push_str(&format!(
            "fact @src(\"review:p{}\") event({event}).\n",
            row.proposal.page
        ));
        narrative.push_str(&format!(
            "fact @src(\"review:p{}\") event_kind({event}, {}).\n",
            row.proposal.page, row.proposal.relation
        ));
        narrative.push_str(&format!(
            "fact @src(\"review:p{}\") event_page({event}, \"{}\").\n",
            row.proposal.page, row.proposal.page
        ));
        narrative.push_str(&format!(
            "fact @src(\"review:p{}\") event_quote({event}, \"{}\").\n",
            row.proposal.page,
            escape(&clean(&row.proposal.sentence))
        ));
        if let Some((scene, order)) = page_scene.get(&row.proposal.page) {
            narrative.push_str(&format!(
                "fact @src(\"review:p{}\") event_scene({event}, {scene}).\n",
                row.proposal.page
            ));
            narrative.push_str(&format!(
                "fact @src(\"review:p{}\") event_order({event}, \"{}\").\n",
                row.proposal.page, order
            ));
        }
    }
    fs::write(dir.join("events.fragment.tsv"), events).map_err(|error| error.to_string())?;
    fs::write(dir.join("roles.fragment.tsv"), roles).map_err(|error| error.to_string())?;
    fs::write(dir.join("narrative.fragment.rhl"), narrative).map_err(|error| error.to_string())?;
    Ok(())
}

pub fn coverage(rows: &[LedgerRow]) -> BTreeMap<usize, (usize, usize, usize)> {
    let mut out = BTreeMap::new();
    for row in rows {
        let entry = out.entry(row.proposal.page).or_insert((0, 0, 0));
        match row.status.as_str() {
            "accepted" => entry.0 += 1,
            "rejected" => entry.1 += 1,
            _ => entry.2 += 1,
        }
    }
    out
}

pub fn counts(rows: &[LedgerRow]) -> (usize, usize, usize, usize) {
    let mut accepted = 0;
    let mut rejected = 0;
    let mut pending = 0;
    for row in rows.iter() {
        if row.status == "accepted" {
            accepted += 1;
        }
        if row.status == "rejected" {
            rejected += 1;
        }
        if row.status == "pending" {
            pending += 1;
        }
    }
    (rows.len(), accepted, rejected, pending)
}

fn starts_preposition(phrase: &str) -> bool {
    phrase.split_whitespace().next().is_some_and(|word| {
        matches!(
            word,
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
    })
}

fn is_boundary(word: &str) -> bool {
    matches!(
        word,
        "at" | "on"
            | "in"
            | "of"
            | "to"
            | "for"
            | "from"
            | "with"
            | "by"
            | "behind"
            | "under"
            | "over"
            | "through"
            | "into"
            | "across"
            | "toward"
            | "towards"
            | "around"
            | "like"
            | "as"
            | "than"
            | "and"
            | "or"
            | "but"
            | "that"
            | "which"
            | "who"
            | "whom"
            | "whose"
            | "because"
            | "while"
            | "when"
            | "if"
            | "after"
            | "before"
            | "during"
            | "between"
            | "among"
            | "onto"
            | "upon"
            | "about"
    )
}

fn is_possessive(word: &str) -> bool {
    matches!(
        word,
        "her" | "his" | "their" | "its" | "my" | "your" | "our"
    )
}

fn is_pronoun(word: &str) -> bool {
    matches!(
        word,
        "it" | "its"
            | "he"
            | "him"
            | "his"
            | "she"
            | "her"
            | "hers"
            | "they"
            | "them"
            | "their"
            | "theirs"
            | "we"
            | "us"
            | "our"
            | "you"
            | "your"
            | "i"
            | "me"
            | "my"
            | "anyone"
            | "someone"
            | "everyone"
            | "nobody"
            | "himself"
            | "herself"
            | "itself"
            | "themselves"
    )
}

/// The region before the first preposition, comma, or conjunction.
fn region(phrase: &str) -> Vec<String> {
    normalize_phrase(phrase)
        .split_whitespace()
        .map(str::to_string)
        .take_while(|word| !is_boundary(word))
        .collect()
}

fn preceded_by_possessive(sentence: &str, phrase: &str) -> bool {
    let sentence_text = normalize_phrase(sentence);
    let sentence: Vec<&str> = sentence_text.split_whitespace().collect();
    let phrase_text = normalize_phrase(phrase);
    let phrase: Vec<&str> = phrase_text.split_whitespace().collect();
    if phrase.is_empty() || phrase.len() > sentence.len() {
        return false;
    }
    for index in 0..=sentence.len() - phrase.len() {
        if sentence.get(index..index + phrase.len()) == Some(phrase.as_slice()) {
            return index > 0 && is_possessive(sentence[index - 1]);
        }
    }
    false
}

/// The last alias occurrence in the phrase, not the first.
fn resolve_last(phrase: &str, roster: &BTreeMap<String, String>) -> Option<String> {
    let text = normalize_phrase(phrase);
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut best_end = 0usize;
    let mut best_len = 0usize;
    let mut found = BTreeSet::new();
    for (alias, id) in roster {
        let alias_words: Vec<&str> = alias.split_whitespace().collect();
        if alias_words.is_empty() || alias_words.len() > words.len() {
            continue;
        }
        for start in 0..=words.len() - alias_words.len() {
            if words[start..start + alias_words.len()] != alias_words[..] {
                continue;
            }
            let end = start + alias_words.len();
            if end > best_end || (end == best_end && alias_words.len() > best_len) {
                best_end = end;
                best_len = alias_words.len();
                found.clear();
                found.insert(id.clone());
            } else if end == best_end && alias_words.len() == best_len {
                found.insert(id.clone());
            }
        }
    }
    (found.len() == 1).then(|| found.into_iter().next().unwrap())
}

/// An alias ending at the last word: `knowledge`, `back`, `Duncan Idaho`.
fn resolve_tail(words: &[String], roster: &BTreeMap<String, String>) -> Option<String> {
    let last = words.last()?;
    let mut best = 0usize;
    let mut found = BTreeSet::new();
    for (alias, id) in roster {
        let alias_words: Vec<&str> = alias.split_whitespace().collect();
        if alias_words.is_empty() || alias_words.len() > words.len() {
            continue;
        }
        if alias_words.last() != Some(&last.as_str()) {
            continue;
        }
        if words[words.len() - alias_words.len()..] != alias_words[..] {
            continue;
        }
        if alias_words.len() > best {
            best = alias_words.len();
            found.clear();
            found.insert(id.clone());
        } else if alias_words.len() == best {
            found.insert(id.clone());
        }
    }
    (found.len() == 1).then(|| found.into_iter().next().unwrap())
}

fn resolve_np(sentence: &str, phrase: &str, roster: &BTreeMap<String, String>) -> Option<String> {
    let words = region(phrase);
    if words.is_empty() {
        // A fronted PP or `As ...` clause: the subject is later in the phrase.
        return resolve_phrase(phrase, roster);
    }
    if is_pronoun(&words[0]) {
        return None;
    }
    if preceded_by_possessive(sentence, phrase) {
        return resolve_tail(&words, roster);
    }
    if let Some(entity) = resolve_phrase(&words.join(" "), roster) {
        return Some(entity);
    }
    // No entity in the leading region. A title, discourse marker, or fronted
    // PP precedes the subject: take the last entity before the verb.
    let sentence_first = normalize_phrase(sentence)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    let phrase_first = normalize_phrase(phrase)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    if matches!(
        sentence_first.as_str(),
        "at" | "in"
            | "on"
            | "after"
            | "before"
            | "during"
            | "with"
            | "from"
            | "by"
            | "for"
            | "under"
            | "over"
            | "through"
            | "as"
            | "when"
            | "while"
            | "because"
            | "although"
            | "besides"
            | "however"
            | "then"
            | "now"
            | "and"
            | "but"
    ) || matches!(
        phrase_first.as_str(),
        "book"
            | "chapter"
            | "part"
            | "volume"
            | "section"
            | "contents"
            | "index"
            | "preface"
            | "appendix"
            | "note"
            | "besides"
            | "however"
    ) {
        return resolve_last(phrase, roster);
    }
    None
}

fn is_intransitive(verb: &str) -> bool {
    matches!(
        verb,
        "stand"
            | "stood"
            | "sit"
            | "sat"
            | "walk"
            | "walked"
            | "run"
            | "ran"
            | "move"
            | "moved"
            | "remain"
            | "remained"
            | "become"
            | "became"
            | "turn"
            | "turned"
            | "fall"
            | "fell"
            | "rise"
            | "rose"
            | "arrive"
            | "arrived"
            | "leave"
            | "left"
            | "come"
            | "came"
            | "go"
            | "went"
            | "appear"
            | "appeared"
            | "seem"
            | "seemed"
            | "happen"
            | "happened"
            | "live"
            | "lived"
            | "wait"
            | "waited"
            | "stay"
            | "stayed"
    )
}

fn is_body_part(word: &str) -> bool {
    matches!(
        word,
        "back"
            | "front"
            | "side"
            | "head"
            | "hand"
            | "hands"
            | "face"
            | "eye"
            | "eyes"
            | "arm"
            | "arms"
            | "leg"
            | "legs"
            | "body"
            | "shoulder"
            | "shoulders"
            | "heart"
            | "mind"
            | "voice"
            | "smile"
    )
}

fn is_perception(verb: &str) -> bool {
    matches!(
        verb,
        "see"
            | "saw"
            | "seen"
            | "seeing"
            | "hear"
            | "heard"
            | "hearing"
            | "watch"
            | "watched"
            | "watching"
            | "feel"
            | "felt"
            | "feeling"
    )
}

fn is_clause(words: &[String], wordnet: &WordNet) -> bool {
    for word in words.iter().skip(1) {
        if matches!(
            word.as_str(),
            "was"
                | "were"
                | "is"
                | "are"
                | "had"
                | "has"
                | "have"
                | "will"
                | "would"
                | "could"
                | "should"
                | "can"
                | "did"
                | "does"
                | "do"
        ) {
            return true;
        }
        if wordnet.verb_forms().contains(word) && !word.ends_with("ing") {
            return true;
        }
    }
    false
}

fn phrase_window<'a>(sentence: &'a str, phrase: &'a str) -> &'a str {
    let needle = normalize_phrase(phrase);
    let Some(first) = needle.split_whitespace().next() else {
        return phrase;
    };
    let lower = sentence.to_lowercase();
    let mut start = None;
    for (index, _) in lower.match_indices(first) {
        let before_ok = index == 0
            || !lower[..index]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        let after = index + first.len();
        let after_ok = after == lower.len()
            || !lower[after..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
        if before_ok && after_ok {
            start = Some(index);
            break;
        }
    }
    let Some(start) = start else {
        return phrase;
    };
    let rest = &sentence[start..];
    let end = rest
        .find([',', ';', ':', '—', '.', '!', '?'])
        .unwrap_or(rest.len());
    &rest[..end]
}

fn resolve_object(
    sentence: &str,
    phrase: &str,
    roster: &BTreeMap<String, String>,
    wordnet: &WordNet,
    verb: &str,
    _surface: &str,
) -> Option<String> {
    let window = phrase_window(sentence, phrase);
    let words = region(window);
    if words.is_empty() || is_pronoun(&words[0]) {
        return None;
    }
    let first = &words[0];
    if first.ends_with("ly") || wordnet.verb_forms().contains(first) || is_intransitive(verb) {
        return None;
    }
    if !is_perception(verb) && is_clause(&words, wordnet) {
        return None;
    }
    let sentence_norm = normalize_phrase(sentence);
    let phrase_norm = normalize_phrase(phrase);
    if sentence_norm.contains(&format!("it to {phrase_norm}"))
        || sentence_norm.contains(&format!("them to {phrase_norm}"))
        || sentence_norm.contains(&format!("{}:", verb))
    {
        return None;
    }
    if preceded_by_possessive(sentence, phrase) {
        if words.last().is_some_and(|word| is_body_part(word)) {
            return None;
        }
        return resolve_tail(&words, roster);
    }
    resolve_phrase(&words.join(" "), roster)
}

fn resolve_by(phrase: &str, roster: &BTreeMap<String, String>) -> Option<String> {
    resolve_phrase(phrase, roster)
}

fn reduced_passive(
    parse: &PatternParse,
    roster: &BTreeMap<String, String>,
    wordnet: &WordNet,
) -> Option<(String, String)> {
    if parse.subject.split_whitespace().count() < 3 || !wordnet.verb_forms().contains(&parse.verb) {
        return None;
    }
    let position = parse.object.find(" by ")?;
    let before = &parse.object[..position];
    let first = normalize_phrase(before)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    // `herself caught by everything` is an active complement, not a reduced
    // passive; `back from the dead by the Tleilaxu` is one.
    if is_pronoun(&first) || before.split_whitespace().count() > 4 {
        return None;
    }
    let agent = resolve_phrase(&parse.object[position + 4..], roster)?;
    let patient = resolve_last(&parse.subject, roster)?;
    Some((agent, patient))
}

fn resolve_phrase(phrase: &str, roster: &BTreeMap<String, String>) -> Option<String> {
    let normalized = normalize_phrase(phrase);
    if normalized.is_empty() {
        return None;
    }
    if let Some(id) = roster.get(&normalized) {
        return Some(id.clone());
    }
    let words: Vec<&str> = normalized.split_whitespace().collect();
    let mut best_len = 0usize;
    let mut found = BTreeSet::new();
    for (alias, id) in roster {
        let alias_words: Vec<&str> = alias.split_whitespace().collect();
        if alias_words.is_empty() || alias_words.len() > words.len() {
            continue;
        }
        if !words
            .windows(alias_words.len())
            .any(|window| window == alias_words.as_slice())
        {
            continue;
        }
        if alias_words.len() > best_len {
            best_len = alias_words.len();
            found.clear();
            found.insert(id.clone());
        } else if alias_words.len() == best_len {
            found.insert(id.clone());
        }
    }
    (found.len() == 1).then(|| found.into_iter().next().unwrap())
}

fn normalize_phrase(phrase: &str) -> String {
    let mut text = phrase.to_lowercase().replace('’', "'");
    if let Some(base) = text.strip_suffix("'s") {
        text = base.to_string();
    }
    let mut out = String::new();
    let mut space = true;
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '\'' {
            out.push(ch);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

fn role_order(roles: &BTreeMap<String, String>) -> String {
    ["patient", "agent"]
        .into_iter()
        .filter(|role| roles.contains_key(*role))
        .collect::<Vec<_>>()
        .join("|")
}

fn event_id(proposal: &Proposal) -> String {
    let relation: String = proposal
        .relation
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect();
    format!("e_{relation}_{}_{}", proposal.page, proposal.id)
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\n'], " ")
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wordnet() -> Option<WordNet> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return None;
        }
        Some(
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet"),
        )
    }

    #[test]
    fn roster_apply_and_counts_are_exact() {
        let dir = std::env::temp_dir().join(format!("rheo-review-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roster.tsv");
        fs::write(&path, "alice\tAlice\tA. Smith\n").unwrap();
        let map = roster(&path).expect("roster");
        assert_eq!(map.get("alice").map(String::as_str), Some("alice"));
        assert_eq!(map.get("a. smith").map(String::as_str), Some("alice"));
        assert!(roster(&dir.join("missing.tsv")).is_err());

        let proposal = Proposal {
            id: "p1".to_string(),
            relation: "opened".to_string(),
            label: "Alice opened the door".to_string(),
            cues: Vec::new(),
            roles: BTreeMap::new(),
            page: 1,
            sentence: "Alice opened the door.".to_string(),
            verb: "opened".to_string(),
            voice: "active".to_string(),
        };
        let mut decisions = BTreeMap::new();
        decisions.insert("p1".to_string(), true);
        let rows = apply(&[proposal], &decisions);
        assert_eq!(rows[0].status, "accepted");
        assert_eq!(counts(&rows), (1, 1, 0, 0));

        let Some(wordnet) = wordnet() else {
            return;
        };
        assert!(propose(&[], &wordnet, &map).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
