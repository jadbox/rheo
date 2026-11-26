//! Open English WordNet 2025 reader and capability layer.
//!
//! No tool-to-task table. Purpose comes from gloss clauses; a direct hyponym
//! may narrow an underspecified noun; effects come from `effects.rs`. Own
//! purpose overrides a class purpose; a non-synonym verb relation must be
//! grounded in the gloss.

use crate::effects::Effect;
use regex::Regex;
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock};

const ARTIFACT_ROOTS: &[&str] = &[
    "00022119-n", // artifact
    "04459089-n", // tool
    "03569147-n", // implement
    "04523967-n", // utensil
    "03187746-n", // device
    "03099154-n", // container
    "03580409-n", // instrumentality
];

const STOP: &[&str] = &[
    "a",
    "an",
    "the",
    "to",
    "of",
    "or",
    "and",
    "with",
    "for",
    "in",
    "on",
    "at",
    "by",
    "from",
    "into",
    "over",
    "up",
    "down",
    "out",
    "off",
    "its",
    "their",
    "his",
    "her",
    "one",
    "another",
    "such",
    "as",
    "that",
    "which",
    "is",
    "are",
    "be",
    "used",
    "use",
    "especially",
    "usually",
    "often",
    "food",
    "foods",
    "liquid",
    "liquids",
    "material",
    "objects",
    "things",
];

#[derive(Debug, Clone, Default)]
struct Sense {
    id: String,
    synset: String,
}

#[derive(Debug, Clone, Default)]
struct Entry {
    nouns: Vec<Sense>,
    verbs: Vec<Sense>,
}

#[derive(Debug, Clone, Default)]
struct Synset {
    definition: Vec<String>,
    members: Vec<String>,
    hypernyms: Vec<String>,
    pos: String,
}

#[derive(Debug, Clone)]
pub struct Capability {
    pub sense: String,
    pub verb: String,
    pub distance: u8,
    pub gloss: String,
    pub via: Option<String>,
    pub effect: Option<Effect>,
}

#[derive(Debug, Default)]
pub struct Oewn {
    entries: HashMap<String, Entry>,
    synsets: HashMap<String, Synset>,
    verb_lemmas: HashSet<String>,
    lemma_synsets: HashMap<String, HashSet<String>>,
    synset_lemmas: HashMap<String, HashSet<String>>,
    edges: HashMap<String, HashSet<String>>,
    children: HashMap<String, HashSet<String>>,
    synset_ids: HashMap<String, Vec<String>>,
    artifact_cache: Mutex<HashMap<String, bool>>,
    verbs_cache: Mutex<HashMap<String, HashSet<String>>>,
    effects_cache: Mutex<HashMap<String, Vec<Effect>>>,
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn senses(body: &Value, pos: &str) -> Vec<Sense> {
    let Some(items) = body
        .get(pos)
        .and_then(|value| value.get("sense"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|sense| {
            Some(Sense {
                id: sense.get("id")?.as_str()?.to_string(),
                synset: sense.get("synset")?.as_str()?.to_string(),
            })
        })
        .collect()
}

impl Oewn {
    pub fn load(directory: &Path) -> Result<Self, String> {
        let mut oewn = Self::default();
        let entries =
            fs::read_dir(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
        for entry in entries {
            let path = entry.map_err(|error| error.to_string())?.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if !name.ends_with(".json") || name.starts_with("index.") {
                continue;
            }
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let value: Value = serde_json::from_str(&text)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            if name.starts_with("entries-") {
                oewn.load_entries(&value);
            } else if name.starts_with("noun.") || name.starts_with("verb.") {
                oewn.load_synsets(&value);
            }
        }
        if oewn.entries.is_empty() || oewn.synsets.is_empty() {
            return Err(format!(
                "{}: missing OEWN entries or synsets; run scripts/fetch-training.sh",
                directory.display()
            ));
        }
        oewn.index();
        Ok(oewn)
    }

    fn load_entries(&mut self, value: &Value) {
        let Some(map) = value.as_object() else {
            return;
        };
        for (lemma, body) in map {
            let entry = Entry {
                nouns: senses(body, "n"),
                verbs: senses(body, "v"),
            };
            if !entry.nouns.is_empty() || !entry.verbs.is_empty() {
                self.entries.insert(lemma.clone(), entry);
            }
        }
    }

    fn load_synsets(&mut self, value: &Value) {
        let Some(map) = value.as_object() else {
            return;
        };
        for (id, body) in map {
            if !body.is_object() || body.get("definition").is_none() {
                continue;
            }
            self.synsets.insert(
                id.clone(),
                Synset {
                    definition: strings(body.get("definition")),
                    members: strings(body.get("members")),
                    hypernyms: strings(body.get("hypernym")),
                    pos: body
                        .get("partOfSpeech")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                },
            );
        }
    }

    fn index(&mut self) {
        let synsets = std::mem::take(&mut self.synsets);
        let mut verb_lemmas = HashSet::new();
        for (id, synset) in &synsets {
            let members: HashSet<String> = synset.members.iter().cloned().collect();
            self.synset_lemmas.insert(id.clone(), members.clone());
            for member in members {
                if synset.pos == "v" && !member.contains(' ') && !member.contains('_') {
                    verb_lemmas.insert(member.clone());
                }
                self.lemma_synsets
                    .entry(member)
                    .or_default()
                    .insert(id.clone());
            }
            if synset.pos == "n" {
                for parent in &synset.hypernyms {
                    self.children
                        .entry(parent.clone())
                        .or_default()
                        .insert(id.clone());
                }
            }
        }
        self.verb_lemmas = verb_lemmas;
        for (id, synset) in &synsets {
            if synset.pos != "v" {
                continue;
            }
            for parent in &synset.hypernyms {
                if synsets
                    .get(parent)
                    .map(|body| body.pos == "v")
                    .unwrap_or(false)
                {
                    self.edges
                        .entry(id.clone())
                        .or_default()
                        .insert(parent.clone());
                    self.edges
                        .entry(parent.clone())
                        .or_default()
                        .insert(id.clone());
                }
            }
        }
        let mut ids: HashMap<String, Vec<String>> = HashMap::new();
        for entry in self.entries.values() {
            for sense in entry.nouns.iter().chain(entry.verbs.iter()) {
                ids.entry(sense.synset.clone())
                    .or_default()
                    .push(sense.id.clone());
            }
        }
        self.synset_ids = ids;
        self.synsets = synsets;
    }

    fn entry(&self, lemma: &str) -> Option<&Entry> {
        if let Some(entry) = self.entries.get(lemma) {
            return Some(entry);
        }
        let spaced = lemma.replace('_', " ");
        if let Some(entry) = self.entries.get(&spaced) {
            return Some(entry);
        }
        let underscored = lemma.replace(' ', "_");
        self.entries.get(&underscored)
    }

    pub fn has_noun(&self, lemma: &str) -> bool {
        self.entry(lemma)
            .map(|entry| !entry.nouns.is_empty())
            .unwrap_or(false)
    }

    fn is_artifact(&self, synset: &str) -> bool {
        if let Some(cached) = lock(&self.artifact_cache).get(synset) {
            return *cached;
        }
        let mut seen = HashSet::new();
        let mut stack = vec![synset.to_string()];
        let result = loop {
            let Some(current) = stack.pop() else {
                break false;
            };
            if !seen.insert(current.clone()) {
                continue;
            }
            if ARTIFACT_ROOTS.contains(&current.as_str()) {
                break true;
            }
            if let Some(body) = self.synsets.get(&current) {
                stack.extend(body.hypernyms.iter().cloned());
            }
        };
        lock(&self.artifact_cache).insert(synset.to_string(), result);
        result
    }

    pub fn lemma_of(&self, word: &str) -> Option<String> {
        let word = word.to_lowercase();
        if self.verb_lemmas.contains(&word) {
            return Some(word);
        }
        let stem = word.strip_suffix("ing")?;
        let mut candidates = vec![stem.to_string(), format!("{stem}e")];
        let bytes = stem.as_bytes();
        if bytes.len() > 2 && bytes[bytes.len() - 1] == bytes[bytes.len() - 2] {
            candidates.push(stem[..stem.len() - 1].to_string());
        }
        candidates
            .into_iter()
            .find(|candidate| self.verb_lemmas.contains(candidate))
    }

    fn purpose_verbs(&self, gloss: &str) -> HashSet<String> {
        let mut verbs = HashSet::new();
        for pattern in purpose_patterns() {
            for captures in pattern.captures_iter(gloss) {
                let chunk = &captures[1];
                for part in split_words().split(chunk) {
                    for word in words().find_iter(part) {
                        let token = word.as_str();
                        if STOP.contains(&token) {
                            continue;
                        }
                        if let Some(lemma) = self.lemma_of(token) {
                            verbs.insert(lemma);
                        }
                    }
                }
            }
        }
        let lower = gloss.to_lowercase();
        if lower.contains("cutting") && lower.contains(" open") {
            verbs.insert("open".to_string());
        }
        verbs
    }

    fn sense_verbs(&self, synset: &str) -> HashSet<String> {
        if let Some(cached) = lock(&self.verbs_cache).get(synset) {
            return cached.clone();
        }
        let Some(body) = self.synsets.get(synset) else {
            return HashSet::new();
        };
        let mut verbs = body
            .definition
            .first()
            .map(|gloss| self.purpose_verbs(gloss))
            .unwrap_or_default();
        if verbs.is_empty() {
            for parent in &body.hypernyms {
                if let Some(parent) = self.synsets.get(parent) {
                    if let Some(gloss) = parent.definition.first() {
                        verbs.extend(self.purpose_verbs(gloss));
                    }
                }
            }
        }
        lock(&self.verbs_cache).insert(synset.to_string(), verbs.clone());
        verbs
    }

    fn grounded(&self, synset: &str, goal: &str) -> bool {
        let Some(body) = self.synsets.get(synset) else {
            return false;
        };
        let mut glosses = body.definition.clone();
        for parent in &body.hypernyms {
            if let Some(parent) = self.synsets.get(parent) {
                glosses.extend(parent.definition.clone());
            }
        }
        glosses.iter().any(|gloss| {
            gloss
                .to_lowercase()
                .split(|character: char| !character.is_alphanumeric())
                .any(|word| word.starts_with(goal))
        })
    }

    fn distance(&self, goal: &str, verb: &str) -> Option<u8> {
        if goal == verb {
            return Some(0);
        }
        let goal_synsets = self.lemma_synsets.get(goal);
        let verb_synsets = self.lemma_synsets.get(verb);
        if let (Some(goal_synsets), Some(verb_synsets)) = (goal_synsets, verb_synsets) {
            if !goal_synsets.is_disjoint(verb_synsets) {
                return Some(0);
            }
        }
        let goal_synsets = goal_synsets?;
        for synset in goal_synsets {
            if let Some(neighbors) = self.edges.get(synset) {
                for neighbor in neighbors {
                    if self
                        .synset_lemmas
                        .get(neighbor)
                        .map(|lemmas| lemmas.contains(verb))
                        .unwrap_or(false)
                    {
                        return Some(1);
                    }
                }
            }
        }
        None
    }

    fn sense_effects(&self, synset: &str) -> Vec<Effect> {
        if let Some(cached) = lock(&self.effects_cache).get(synset) {
            return cached.clone();
        }
        let Some(body) = self.synsets.get(synset) else {
            return Vec::new();
        };
        let mut glosses = body.definition.clone();
        for parent in &body.hypernyms {
            if let Some(parent) = self.synsets.get(parent) {
                glosses.extend(parent.definition.clone());
            }
        }
        let mut effects = Vec::new();
        for gloss in glosses {
            for effect in Effect::from_gloss(&gloss) {
                if !effects.contains(&effect) {
                    effects.push(effect);
                }
            }
        }
        lock(&self.effects_cache).insert(synset.to_string(), effects.clone());
        effects
    }

    fn sense_id(&self, synset: &str) -> String {
        self.synset_ids
            .get(synset)
            .and_then(|ids| ids.first())
            .cloned()
            .unwrap_or_else(|| synset.to_string())
    }

    fn better(
        &self,
        best: Option<Capability>,
        synset: &str,
        goal: &str,
        via: Option<&str>,
        purpose: bool,
        context: &[&str],
    ) -> Option<Capability> {
        let gloss = self
            .synsets
            .get(synset)
            .and_then(|body| body.definition.first())
            .cloned()
            .unwrap_or_default();
        let mut best = best;
        if purpose {
            for verb in self.sense_verbs(synset) {
                let Some(distance) = self.distance(goal, &verb) else {
                    continue;
                };
                if distance > 0 && !self.grounded(synset, goal) {
                    continue;
                }
                best = choose(
                    best,
                    Capability {
                        sense: format!("oewn:2025:{}", self.sense_id(synset)),
                        verb,
                        distance,
                        gloss: gloss.clone(),
                        via: via.map(str::to_string),
                        effect: None,
                    },
                    context,
                );
            }
        } else if let Some(required) = Effect::for_goal(goal) {
            for effect in self.sense_effects(synset) {
                if effect == required {
                    best = choose(
                        best,
                        Capability {
                            sense: format!("oewn:2025:{}", self.sense_id(synset)),
                            verb: effect.name().to_string(),
                            distance: 0,
                            gloss: gloss.clone(),
                            via: via.map(str::to_string),
                            effect: Some(effect),
                        },
                        context,
                    );
                }
            }
        }
        best
    }

    /// Best purpose capability, then a direct hyponym's purpose, then effects.
    pub fn best(&self, lemma: &str, goal: &str) -> Option<Capability> {
        self.best_with_context(lemma, goal, &[])
    }

    /// Context breaks a same-distance tie; it never overrides distance.
    pub fn best_with_context(
        &self,
        lemma: &str,
        goal: &str,
        context: &[&str],
    ) -> Option<Capability> {
        let entry = self.entry(lemma)?;
        let senses: Vec<&Sense> = entry
            .nouns
            .iter()
            .filter(|sense| self.is_artifact(&sense.synset))
            .collect();
        let mut best = None;
        for sense in &senses {
            best = self.better(best, &sense.synset, goal, None, true, context);
        }
        if best.is_some() {
            return best;
        }
        for sense in &senses {
            for child in self.children.get(&sense.synset).into_iter().flatten() {
                let via = self
                    .synsets
                    .get(child)
                    .and_then(|body| body.members.first())
                    .cloned();
                best = self.better(best, child, goal, via.as_deref(), true, context);
            }
        }
        if best.is_some() {
            return best;
        }
        for sense in &senses {
            best = self.better(best, &sense.synset, goal, None, false, context);
        }
        best
    }

    pub fn is_a(&self, lemma: &str, ancestor: &str) -> Option<String> {
        let entry = self.entry(lemma)?;
        for sense in &entry.nouns {
            let mut seen = HashSet::new();
            let mut stack = vec![sense.synset.clone()];
            while let Some(current) = stack.pop() {
                if !seen.insert(current.clone()) {
                    continue;
                }
                if let Some(body) = self.synsets.get(&current) {
                    if body
                        .members
                        .iter()
                        .any(|member| member.as_str() == ancestor)
                    {
                        return Some(format!("oewn:2025:{}", sense.id));
                    }
                    stack.extend(body.hypernyms.iter().cloned());
                }
            }
        }
        None
    }

    pub fn vessel(&self, lemma: &str) -> Option<String> {
        self.is_a(lemma, "vessel")
    }

    pub fn liquid(&self, lemma: &str) -> Option<String> {
        self.is_a(lemma, "liquid")
    }

    pub fn verb_sense(&self, lemma: &str, needle: &str) -> Option<String> {
        let entry = self.entry(lemma)?;
        let needle = needle.to_lowercase();
        for sense in &entry.verbs {
            let gloss = self
                .synsets
                .get(&sense.synset)
                .and_then(|body| body.definition.first())
                .map(|gloss| gloss.to_lowercase())
                .unwrap_or_default();
            if gloss.contains(&needle) {
                return Some(format!("oewn:2025:{}", sense.id));
            }
        }
        None
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poison| poison.into_inner())
}

fn choose(best: Option<Capability>, candidate: Capability, context: &[&str]) -> Option<Capability> {
    match best {
        None => Some(candidate),
        Some(current) => {
            let candidate_key = (
                candidate.distance,
                Reverse(context_score(&candidate.gloss, context)),
                candidate.sense.clone(),
                candidate.verb.clone(),
            );
            let current_key = (
                current.distance,
                Reverse(context_score(&current.gloss, context)),
                current.sense.clone(),
                current.verb.clone(),
            );
            if candidate_key < current_key {
                Some(candidate)
            } else {
                Some(current)
            }
        }
    }
}

fn context_score(gloss: &str, context: &[&str]) -> usize {
    let words: Vec<String> = gloss
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect();
    context
        .iter()
        .filter(|term| term.len() > 2)
        .filter(|term| {
            words
                .iter()
                .any(|word| word.starts_with(&term.to_lowercase()))
        })
        .count()
}

fn purpose_patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r"\bused (?:to|for|as) ([^;.,]+)",
            r"\bfor ([a-z]+ing)\b",
            r"\b([a-z]+ing) (?:instrument|implement|tool|device|utensil|machine|appliance|vessel|container|receptacle)\b",
            r"\bby ([a-z]+ing)\b",
            r"\bserves? as [^;.,]*?\bto ([a-z]+)\b",
        ]
        .into_iter()
        .map(|pattern| Regex::new(pattern).expect("purpose pattern"))
        .collect()
    })
}

fn split_words() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"\bor\b|\band\b|,").expect("split pattern"))
}

fn words() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"[a-z]+").expect("word pattern"))
}

#[cfg(test)]
mod tests {
    use super::Oewn;
    use crate::effects::Effect;
    use std::path::PathBuf;

    fn oewn() -> Option<Oewn> {
        let directory =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/oewn-2025");
        if !directory.exists() {
            eprintln!("skip: OEWN 2025 data absent");
            return None;
        }
        Some(Oewn::load(&directory).expect("OEWN"))
    }

    #[test]
    fn context_picks_the_matching_hyponym() {
        let Some(oewn) = oewn() else { return };
        let teeth = oewn
            .best_with_context("brush", "clean", &["teeth"])
            .expect("toothbrush");
        let bottle = oewn
            .best_with_context("brush", "clean", &["bottle"])
            .expect("bottlebrush");
        assert_eq!(teeth.via.as_deref(), Some("toothbrush"));
        assert_eq!(bottle.via.as_deref(), Some("bottlebrush"));
    }

    #[test]
    fn oewn_is_shareable() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Oewn>();
    }

    #[test]
    fn a_knife_cuts_and_a_spoon_does_not() {
        let Some(oewn) = oewn() else { return };
        assert_eq!(oewn.best("knife", "cut").expect("knife").verb, "cut");
        assert!(oewn.best("spoon", "cut").is_none());
    }

    #[test]
    fn an_underspecified_brush_narrows_to_paintbrush() {
        let Some(oewn) = oewn() else { return };
        let capability = oewn.best("brush", "paint").expect("paintbrush");
        assert_eq!(capability.via.as_deref(), Some("paintbrush"));
    }

    #[test]
    fn a_fan_cools_by_moving_air() {
        let Some(oewn) = oewn() else { return };
        let capability = oewn.best("fan", "cool").expect("fan");
        assert_eq!(capability.effect, Some(Effect::MovesAir));
    }

    #[test]
    fn a_bucket_is_a_vessel_and_a_basket_is_not() {
        let Some(oewn) = oewn() else { return };
        assert!(oewn.vessel("bucket").is_some());
        assert!(oewn.vessel("basket").is_none());
        assert!(oewn.liquid("water").is_some());
    }

    #[test]
    fn verb_sense_refuses_an_unknown_lemma() {
        let oewn = Oewn::default();
        assert_eq!(oewn.verb_sense("broom", "sweep"), None);
        assert_eq!(oewn.verb_sense("", ""), None);
    }
}
