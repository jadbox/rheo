//! Minimal local WordNet loader: lemmas, synonyms, and morphology.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub struct WordNet {
    synonyms: BTreeMap<String, BTreeSet<String>>,
    synsets: BTreeMap<String, BTreeSet<String>>,
    exceptions: BTreeMap<String, String>,
    verb_lemmas: BTreeSet<String>,
    verb_forms: BTreeSet<String>,
    pub noun_synsets: usize,
    pub verb_synsets: usize,
    pub lemmas: usize,
}

impl WordNet {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut synonyms: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut synsets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut verb_lemmas = BTreeSet::new();
        let mut verb_forms = BTreeSet::new();
        let mut noun_synsets = 0;
        let mut verb_synsets = 0;
        for file in ["data.noun", "data.verb", "data.adj", "data.adv"] {
            let path = dir.join(file);
            if !path.is_file() {
                continue;
            }
            let input = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            for line in input.lines() {
                if line.starts_with(' ') || line.is_empty() {
                    continue;
                }
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() < 5 {
                    continue;
                }
                let Ok(word_count) = usize::from_str_radix(fields[3], 16) else {
                    continue;
                };
                let mut words = Vec::new();
                for index in 0..word_count {
                    let field = 4 + index * 2;
                    let Some(word) = fields.get(field) else {
                        break;
                    };
                    let word = word.to_lowercase().replace('_', " ");
                    if !word.is_empty() {
                        words.push(word);
                    }
                }
                if words.is_empty() {
                    continue;
                }
                if file == "data.noun" {
                    noun_synsets += 1;
                } else if file == "data.verb" {
                    verb_synsets += 1;
                }
                synsets
                    .entry(fields[0].to_string())
                    .or_default()
                    .extend(words.iter().cloned());
                for word in &words {
                    synonyms
                        .entry(word.clone())
                        .or_default()
                        .extend(words.iter().cloned());
                    if file == "data.verb" {
                        verb_lemmas.insert(word.clone());
                        verb_forms.insert(word.clone());
                    }
                }
            }
        }
        let mut exceptions = BTreeMap::new();
        for file in ["noun.exc", "verb.exc", "adj.exc", "adv.exc"] {
            let path = dir.join(file);
            if !path.is_file() {
                continue;
            }
            let input = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            for line in input.lines() {
                let mut fields = line.split_whitespace();
                if let (Some(inflected), Some(lemma)) = (fields.next(), fields.next()) {
                    let inflected = inflected.to_lowercase();
                    let lemma = lemma.to_lowercase();
                    exceptions.insert(inflected.clone(), lemma.clone());
                    if file == "verb.exc" {
                        verb_lemmas.insert(lemma.clone());
                        verb_forms.insert(inflected);
                        verb_forms.insert(lemma);
                    }
                }
            }
        }
        let lemmas = synonyms.len();
        Ok(Self {
            synonyms,
            synsets,
            exceptions,
            verb_lemmas,
            verb_forms,
            noun_synsets,
            verb_synsets,
            lemmas,
        })
    }

    pub fn lemmatize(&self, word: &str) -> String {
        let word = word.to_lowercase();
        if let Some(lemma) = self.exceptions.get(&word) {
            return lemma.clone();
        }
        if self.synonyms.contains_key(&word) {
            return word;
        }
        let mut candidates = Vec::new();
        if let Some(base) = word.strip_suffix("ies") {
            candidates.push(format!("{base}y"));
        }
        if let Some(base) = word.strip_suffix("es") {
            candidates.push(base.to_string());
        }
        if let Some(base) = word.strip_suffix('s') {
            candidates.push(base.to_string());
        }
        if let Some(base) = word.strip_suffix("ing") {
            candidates.push(base.to_string());
            candidates.push(format!("{base}e"));
        }
        if let Some(base) = word.strip_suffix("ed") {
            candidates.push(base.to_string());
            candidates.push(format!("{base}e"));
        }
        for candidate in candidates {
            if self.synonyms.contains_key(&candidate) {
                return candidate;
            }
        }
        word
    }

    pub fn inflected_lemma(&self, word: &str) -> String {
        let word = word.to_lowercase();
        if let Some(lemma) = self.exceptions.get(&word) {
            return lemma.clone();
        }
        let mut candidates = Vec::new();
        if let Some(base) = word.strip_suffix("ies") {
            candidates.push(format!("{base}y"));
        }
        if let Some(base) = word.strip_suffix("es") {
            candidates.push(base.to_string());
        }
        if let Some(base) = word.strip_suffix('s') {
            candidates.push(base.to_string());
        }
        if let Some(base) = word.strip_suffix("ing") {
            candidates.push(base.to_string());
            candidates.push(format!("{base}e"));
        }
        if let Some(base) = word.strip_suffix("ed") {
            candidates.push(base.to_string());
            candidates.push(format!("{base}e"));
        }
        for candidate in candidates {
            if self.synonyms.contains_key(&candidate) {
                return candidate;
            }
        }
        word
    }

    pub fn is_content(&self, word: &str) -> bool {
        self.synonyms.contains_key(&self.lemmatize(word))
    }

    pub fn verb_lemmas(&self) -> &BTreeSet<String> {
        &self.verb_lemmas
    }

    pub fn verb_forms(&self) -> &BTreeSet<String> {
        &self.verb_forms
    }

    pub fn synset_words(&self, offset: &str) -> Option<&BTreeSet<String>> {
        self.synsets.get(offset)
    }

    pub fn synonyms(&self, word: &str) -> BTreeSet<String> {
        let lemma = self.lemmatize(word);
        self.synonyms
            .get(&lemma)
            .map(|words| {
                words
                    .iter()
                    .filter(|word| **word != lemma)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}
