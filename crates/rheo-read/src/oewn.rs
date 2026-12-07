//! Open English WordNet purpose reader (migrated from the retired
//! rheo-riddle crate in S12): what a device is for, read from gloss purpose
//! clauses and hypernym distance — never a tool table. A capability is
//! admitted only when the gloss states the purpose (or a causal effect
//! axiom maps the stated effect to the goal); everything else abstains.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

const ARTIFACT_ROOTS: &[&str] = &[
    "00022119-n",
    "04459089-n",
    "03569147-n",
    "04523967-n",
    "03187746-n",
    "03099154-n",
    "03580409-n",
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

/// A physical effect a device gloss states, mapped to a goal by one
/// causal axiom each. The gloss supplies the effect; the axiom is the
/// only general step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    MovesAir,
    Heats,
    EmitsLight,
    RemovesClosure,
}

impl Effect {
    pub fn name(self) -> &'static str {
        match self {
            Self::MovesAir => "moves_air",
            Self::Heats => "heats",
            Self::EmitsLight => "emits_light",
            Self::RemovesClosure => "removes_closure",
        }
    }

    pub fn axiom(self) -> &'static str {
        match self {
            Self::MovesAir => "moving air lowers temperature",
            Self::Heats => "heat raises temperature",
            Self::EmitsLight => "light makes a thing visible",
            Self::RemovesClosure => "removing a closure opens the thing",
        }
    }

    pub fn from_gloss(gloss: &str) -> Vec<Self> {
        let text = gloss.to_lowercase();
        let mut effects = Vec::new();
        if text.contains("current of air") || text.contains("moves air") || text.contains("airflow")
        {
            effects.push(Self::MovesAir);
        }
        if text.contains("heat results")
            || text.contains("heats ")
            || text.contains("cooks food")
            || text.contains("for baking")
            || text.contains("roasting")
        {
            effects.push(Self::Heats);
        }
        if text.contains("electric lamp")
            || text.contains("visible illumination")
            || text.contains("source of light")
            || text.contains("emits light")
        {
            effects.push(Self::EmitsLight);
        }
        if text.contains("removing caps")
            || text.contains("removes caps")
            || text.contains("opener")
            || text.contains("pulls corks")
        {
            effects.push(Self::RemovesClosure);
        }
        effects
    }

    pub fn for_goal(goal: &str) -> Option<Self> {
        match goal {
            "cool" => Some(Self::MovesAir),
            "warm" | "heat" => Some(Self::Heats),
            "see" | "illuminate" => Some(Self::EmitsLight),
            "open" => Some(Self::RemovesClosure),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Capability {
    pub sense: String,
    pub verb: String,
    pub distance: u8,
    pub gloss: String,
    pub via: Option<String>,
    pub effect: Option<Effect>,
    pub context: usize,
}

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

#[derive(Debug, Default)]
pub struct Oewn {
    entries: BTreeMap<String, Entry>,
    synsets: BTreeMap<String, Synset>,
    verb_lemmas: BTreeSet<String>,
    lemma_synsets: BTreeMap<String, BTreeSet<String>>,
    synset_lemmas: BTreeMap<String, BTreeSet<String>>,
    edges: BTreeMap<String, BTreeSet<String>>,
    children: BTreeMap<String, BTreeSet<String>>,
    synset_ids: BTreeMap<String, Vec<String>>,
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
        let mut verb_lemmas = BTreeSet::new();
        for (id, synset) in &synsets {
            let members: BTreeSet<String> = synset.members.iter().cloned().collect();
            self.synset_lemmas.insert(id.clone(), members.clone());
            for member in &members {
                if synset.pos == "v" && !member.contains(' ') && !member.contains('_') {
                    verb_lemmas.insert(member.clone());
                }
                self.lemma_synsets
                    .entry(member.clone())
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
        let mut ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in self.entries.values() {
            for sense in entry.nouns.iter().chain(entry.verbs.iter()) {
                let ids_for = ids.entry(sense.synset.clone()).or_default();
                if !ids_for.contains(&sense.id) {
                    ids_for.push(sense.id.clone());
                }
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
        let mut seen = BTreeSet::new();
        let mut stack = vec![synset.to_string()];
        loop {
            let Some(current) = stack.pop() else {
                return false;
            };
            if !seen.insert(current.clone()) {
                continue;
            }
            if ARTIFACT_ROOTS.contains(&current.as_str()) {
                return true;
            }
            if let Some(body) = self.synsets.get(&current) {
                stack.extend(body.hypernyms.iter().cloned());
            }
        }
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

    fn purpose_verbs(&self, gloss: &str) -> BTreeSet<String> {
        let mut verbs = BTreeSet::new();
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

    fn sense_verbs(&self, synset: &str) -> BTreeSet<String> {
        let Some(body) = self.synsets.get(synset) else {
            return BTreeSet::new();
        };
        let mut verbs = body
            .definition
            .first()
            .map(|gloss| self.purpose_verbs(gloss))
            .unwrap_or_default();
        if verbs.is_empty() {
            for parent in &body.hypernyms {
                if let Some(parent) = self.synsets.get(parent)
                    && let Some(gloss) = parent.definition.first()
                {
                    verbs.extend(self.purpose_verbs(gloss));
                }
            }
        }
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
        if let (Some(goal_synsets), Some(verb_synsets)) = (goal_synsets, verb_synsets)
            && !goal_synsets.is_disjoint(verb_synsets)
        {
            return Some(0);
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
                        context: context_score(&gloss, context),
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
                            context: context_score(&gloss, context),
                        },
                        context,
                    );
                }
            }
        }
        best
    }

    pub fn is_a(&self, lemma: &str, ancestor: &str) -> Option<String> {
        let entry = self.entry(lemma)?;
        for sense in &entry.nouns {
            let mut seen = BTreeSet::new();
            let mut stack = vec![sense.synset.clone()];
            while let Some(current) = stack.pop() {
                if !seen.insert(current.clone()) {
                    continue;
                }
                if let Some(body) = self.synsets.get(&current) {
                    if body.members.iter().any(|member| member == ancestor) {
                        return Some(format!("oewn:2025:{}", sense.id));
                    }
                    stack.extend(body.hypernyms.iter().cloned());
                }
            }
        }
        None
    }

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
        // A liquid object admits only vessels, whatever the gloss purpose:
        // a basket carries solids and leaks water. The sense is the
        // vessel proof, cited like any other capability.
        if matches!(goal, "carry" | "hold" | "contain")
            && context
                .iter()
                .any(|word| self.is_a(word, "liquid").is_some())
        {
            return self.is_a(lemma, "vessel").map(|sense| Capability {
                gloss: "vessel (holds liquids)".to_string(),
                sense,
                verb: "contain".to_string(),
                distance: 0,
                via: None,
                effect: None,
                context: context_score("vessel (holds liquids)", context),
            });
        }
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
            if let Some(children) = self.children.get(&sense.synset) {
                for child in children {
                    let via = self
                        .synsets
                        .get(child)
                        .and_then(|body| body.members.first())
                        .cloned();
                    best = self.better(best, child, goal, via.as_deref(), true, context);
                }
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
}

fn choose(best: Option<Capability>, candidate: Capability, context: &[&str]) -> Option<Capability> {
    match best {
        None => Some(candidate),
        Some(current) => {
            let candidate_key = (
                candidate.distance,
                std::cmp::Reverse(context_score(&candidate.gloss, context)),
                candidate.sense.clone(),
                candidate.verb.clone(),
            );
            let current_key = (
                current.distance,
                std::cmp::Reverse(context_score(&current.gloss, context)),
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

fn purpose_patterns() -> &'static [regex::Regex] {
    static PATTERNS: OnceLock<Vec<regex::Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r"\bused (?:to|for|as) ([^;.,]+)",
            r"\bfor ([a-z]+ing)\b",
            r"\b([a-z]+ing) (?:instrument|implement|tool|device|utensil|machine|appliance|vessel|container|receptacle)\b",
            r"\bby ([a-z]+ing)\b",
            r"\bserves? as [^;.,]*?\bto ([a-z]+)\b",
        ]
        .into_iter()
        .map(|pattern| regex::Regex::new(pattern).expect("purpose pattern"))
        .collect()
    })
}

fn split_words() -> &'static regex::Regex {
    static PATTERN: OnceLock<regex::Regex> = OnceLock::new();
    PATTERN.get_or_init(|| regex::Regex::new(r"\bor\b|\band\b|,").expect("split pattern"))
}

fn words() -> &'static regex::Regex {
    static PATTERN: OnceLock<regex::Regex> = OnceLock::new();
    PATTERN.get_or_init(|| regex::Regex::new(r"[a-z]+").expect("word pattern"))
}

#[cfg(test)]
mod tests {
    use super::{Effect, Oewn};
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
}
