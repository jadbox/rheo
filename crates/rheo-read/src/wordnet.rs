//! Minimal local WordNet loader: lemmas, synonyms, and morphology.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

/// The default lexicon cache directory shared by test suites: temp-based, so a
/// fresh boot re-parses once. Override with `RHEO_LEXICON_CACHE`.
pub fn shared_cache_dir() -> PathBuf {
    std::env::var_os("RHEO_LEXICON_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("rheo-llm-lexicon"))
}

/// The four WordNet data files' content digest, for a cache key. A changed
/// lexicon must invalidate a ledger; the file name is part of the digest so a
/// rename is a change too.
pub fn lexicon_digest(dir: &Path) -> u64 {
    rheo_effect::lexicon_digest(dir)
}

pub struct WordNet {
    /// Sorted lemma membership. Always present; the ask path needs only this.
    lemmas: Vec<String>,
    synonyms: BTreeMap<String, BTreeSet<String>>,
    synsets: BTreeMap<String, BTreeSet<String>>,
    exceptions: BTreeMap<String, String>,
    verb_lemmas: BTreeSet<String>,
    verb_forms: BTreeSet<String>,
    /// Noun lemmas; used to tell a subject noun from a finite verb form
    /// (`knuckles causes`, `prevents fractures`).
    noun_lemmas: BTreeSet<String>,
    /// Adjective lemmas; a copula predicate (`is local`) and a subject
    /// modifier (`the local path`) share a surface with a noun.
    adjective_lemmas: BTreeSet<String>,
    /// `lemma -> antonym lemmas`, symmetric, from adjective `!` pointers.
    antonyms: BTreeMap<String, BTreeSet<String>>,
    pub noun_synsets: usize,
    pub verb_synsets: usize,
    pub lemma_count: usize,
    /// Canonical states and complementary antonyms, applied per invocation.
    /// Not part of the cached artifact: it is a profile, not WordNet data.
    states: crate::states::States,
}

fn check_dir(dir: &Path) -> Result<(), String> {
    if dir.join("data.noun").is_file() {
        Ok(())
    } else {
        Err(format!(
            "{}: no data.noun (wrong --wordnet?)",
            dir.display()
        ))
    }
}

/// Adjective antonymy (`!` pointers), symmetric and lemma-cleaned.
fn load_antonyms(dir: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let clean = |word: &str| word.split('(').next().unwrap_or(word).trim().to_lowercase();
    let path = dir.join("data.adj");
    let Ok(input) = fs::read_to_string(&path) else {
        return BTreeMap::new();
    };
    let mut offset_words: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut links: Vec<(Vec<String>, Vec<String>)> = Vec::new();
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
            let Some(word) = fields.get(4 + index * 2) else {
                break;
            };
            let word = clean(word).replace('_', " ");
            if !word.is_empty() {
                words.push(word);
            }
        }
        if words.is_empty() {
            continue;
        }
        let offset = fields[0].to_string();
        // Pointers follow the word list: a decimal count, then 4 fields each.
        let pointer_field = 4 + word_count * 2;
        let pointer_count = fields
            .get(pointer_field)
            .and_then(|n| n.parse::<usize>().ok());
        let mut antonym_offsets = Vec::new();
        if let Some(count) = pointer_count {
            let base = pointer_field + 1;
            for index in 0..count {
                let start = base + index * 4;
                let Some(symbol) = fields.get(start) else {
                    break;
                };
                if *symbol == "!"
                    && let Some(target) = fields.get(start + 1)
                {
                    antonym_offsets.push(target.to_string());
                }
            }
        }
        offset_words.insert(offset, words.clone());
        if !antonym_offsets.is_empty() {
            links.push((words, antonym_offsets));
        }
    }
    let mut antonyms: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (sources, targets) in links {
        for target_offset in targets {
            let Some(target_words) = offset_words.get(&target_offset) else {
                continue;
            };
            for source in &sources {
                for word in target_words {
                    antonyms
                        .entry(source.clone())
                        .or_default()
                        .insert(word.clone());
                    antonyms
                        .entry(word.clone())
                        .or_default()
                        .insert(source.clone());
                }
            }
        }
    }
    antonyms
}

fn hash(text: &Path) -> u64 {
    let mut value = 0xcbf29ce484222325u64;
    for byte in text.display().to_string().bytes() {
        value ^= u64::from(byte);
        value = value.wrapping_mul(0x100000001b3);
    }
    value
}

/// Whether a cache artifact is newer than every WordNet data file it derives
/// from.
fn fresh(path: &Path, dir: &Path) -> bool {
    let Ok(artifact) = fs::metadata(path) else {
        return false;
    };
    let Ok(written) = artifact.modified() else {
        return false;
    };
    for file in ["data.noun", "data.verb", "data.adj", "data.adv"] {
        if let Ok(metadata) = fs::metadata(dir.join(file))
            && let Ok(modified) = metadata.modified()
            && modified > written
        {
            return false;
        }
    }
    true
}

/// Write a cache artifact atomically (unique temp + rename) so a concurrent
/// reader never sees a half-written file.
fn write_atomic(path: &Path, body: &str) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_file_name(format!(
        ".{}.{}.{}.tmp",
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        std::process::id(),
        sequence
    ));
    if fs::write(&temp, body).is_ok() {
        if fs::rename(&temp, path).is_err() {
            let _ = fs::remove_file(&temp);
        }
    } else {
        let _ = fs::remove_file(&temp);
    }
}

impl WordNet {
    pub fn load(dir: &Path) -> Result<Self, String> {
        check_dir(dir)?;
        let mut synonyms: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut synsets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut verb_lemmas = BTreeSet::new();
        let mut verb_forms = BTreeSet::new();
        let mut noun_lemmas = BTreeSet::new();
        let mut adjective_lemmas = BTreeSet::new();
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
                    if file == "data.noun" {
                        noun_lemmas.insert(word.clone());
                    }
                    if file == "data.adj" {
                        adjective_lemmas.insert(word.clone());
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
                    if file == "noun.exc" {
                        noun_lemmas.insert(lemma.clone());
                    }
                    if file == "adj.exc" {
                        adjective_lemmas.insert(lemma.clone());
                    }
                    if file == "verb.exc" {
                        verb_lemmas.insert(lemma.clone());
                        verb_forms.insert(inflected);
                        verb_forms.insert(lemma);
                    }
                }
            }
        }
        let lemmas = synonyms.keys().cloned().collect::<Vec<_>>();
        let lemma_count = lemmas.len();
        let antonyms = load_antonyms(dir);
        Ok(Self {
            lemmas,
            synonyms,
            synsets,
            exceptions,
            verb_lemmas,
            verb_forms,
            noun_lemmas,
            adjective_lemmas,
            antonyms,
            noun_synsets,
            verb_synsets,
            lemma_count,
            states: crate::states::States::default(),
        })
    }

    fn has_lemma(&self, word: &str) -> bool {
        self.lemmas
            .binary_search_by(|probe| probe.as_str().cmp(word))
            .is_ok()
    }

    /// Load the full lexicon, caching the parsed maps in `cache` so separate
    /// suites share one artifact. The lexicon directory is never written.
    pub fn load_cached(dir: &Path, cache: Option<&Path>) -> Result<Self, String> {
        let artifact =
            cache.map(|cache| cache.join(format!("wordnet-full-{:016x}.lex", hash(dir))));
        if let Some(path) = &artifact
            && let Some(wordnet) = Self::read_full(path, dir)
        {
            return Ok(wordnet);
        }
        let wordnet = Self::load(dir)?;
        if let Some(path) = &artifact {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            write_atomic(path, &wordnet.write_full());
        }
        Ok(wordnet)
    }

    /// Load only what a query needs: lemma membership, exceptions, verb sets.
    /// Synonyms and synsets stay empty; the cue path must use `load`.
    ///
    /// Parsing WordNet costs ~0.7 s. The ask path caches the extracted maps in
    /// `cache` and reloads them in milliseconds; the lexicon directory itself is
    /// never written.
    pub fn load_ask(dir: &Path, cache: Option<&Path>) -> Result<Self, String> {
        let artifact = cache.map(|cache| cache.join(format!("wordnet-ask-{:016x}.lex", hash(dir))));
        if let Some(path) = &artifact
            && let Some(wordnet) = Self::read_ask(path, dir)
        {
            return Ok(wordnet);
        }
        let wordnet = Self::parse_ask(dir)?;
        if let Some(path) = &artifact {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(path, wordnet.write_ask());
        }
        Ok(wordnet)
    }

    fn parse_ask(dir: &Path) -> Result<Self, String> {
        check_dir(dir)?;
        let mut lemmas: BTreeSet<String> = BTreeSet::new();
        let mut verb_lemmas = BTreeSet::new();
        let mut verb_forms = BTreeSet::new();
        let mut noun_lemmas = BTreeSet::new();
        let mut adjective_lemmas = BTreeSet::new();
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
                if file == "data.noun" {
                    noun_synsets += 1;
                } else if file == "data.verb" {
                    verb_synsets += 1;
                }
                for index in 0..word_count {
                    let Some(word) = fields.get(4 + index * 2) else {
                        break;
                    };
                    let word = word.to_lowercase().replace('_', " ");
                    if word.is_empty() {
                        continue;
                    }
                    lemmas.insert(word.clone());
                    if file == "data.noun" {
                        noun_lemmas.insert(word.clone());
                    }
                    if file == "data.adj" {
                        adjective_lemmas.insert(word.clone());
                    }
                    if file == "data.verb" {
                        verb_lemmas.insert(word.clone());
                        verb_forms.insert(word);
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
                    if file == "noun.exc" {
                        noun_lemmas.insert(lemma.clone());
                    }
                    if file == "adj.exc" {
                        adjective_lemmas.insert(lemma.clone());
                    }
                    if file == "verb.exc" {
                        verb_lemmas.insert(lemma.clone());
                        verb_forms.insert(inflected);
                        verb_forms.insert(lemma);
                    }
                }
            }
        }
        let lemmas = lemmas.into_iter().collect::<Vec<_>>();
        let antonyms = load_antonyms(dir);
        Ok(Self {
            lemma_count: lemmas.len(),
            lemmas,
            synonyms: BTreeMap::new(),
            synsets: BTreeMap::new(),
            exceptions,
            verb_lemmas,
            verb_forms,
            noun_lemmas,
            adjective_lemmas,
            antonyms,
            noun_synsets,
            verb_synsets,
            states: crate::states::States::default(),
        })
    }

    pub fn lemmatize(&self, word: &str) -> String {
        let word = word.to_lowercase();
        if let Some(lemma) = self.exceptions.get(&word) {
            return lemma.clone();
        }
        if self.has_lemma(&word) {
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
            if self.has_lemma(&candidate) {
                return candidate;
            }
        }
        word
    }

    /// The noun lemma of a class term. A word that is both a noun lemma and a
    /// verb exception (`rose` is a flower, not the past of `rise`) keeps its
    /// noun reading; the class rules only see nouns.
    pub fn noun_lemma(&self, word: &str) -> String {
        let word = word.to_lowercase();
        if self.noun_lemmas.contains(&word) {
            return word;
        }
        if let Some(lemma) = self.exceptions.get(&word)
            && self.noun_lemmas.contains(lemma)
        {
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
        for candidate in candidates {
            if self.noun_lemmas.contains(&candidate) {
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
            if self.has_lemma(&candidate) {
                return candidate;
            }
        }
        word
    }

    pub fn is_content(&self, word: &str) -> bool {
        self.has_lemma(&self.lemmatize(word))
    }

    pub fn verb_lemmas(&self) -> &BTreeSet<String> {
        &self.verb_lemmas
    }

    /// Whether the word is a noun lemma or a plural/irregular form of one.
    /// Returns `true` when `!(self.noun_lemmas.contains(&word)) && !(let Some(lemma) = self.exceptions.get(&word)) && false`.
    pub fn is_noun(&self, word: &str) -> bool {
        let word = word.to_ascii_lowercase();
        if self.noun_lemmas.contains(&word) {
            return true;
        }
        if let Some(lemma) = self.exceptions.get(&word) {
            return self.noun_lemmas.contains(lemma);
        }
        for suffix in ["es", "s"] {
            if let Some(stem) = word.strip_suffix(suffix)
                && self.noun_lemmas.contains(stem)
            {
                return true;
            }
        }
        false
    }

    /// Whether the word is an adjective lemma or an irregular form of one.
    /// Returns `true` when `!(self.adjective_lemmas.contains(&word)) && !(let Some(lemma) = self.exceptions.get(&word)) && false`.
    pub fn is_adjective(&self, word: &str) -> bool {
        let word = word.to_ascii_lowercase();
        if self.adjective_lemmas.contains(&word) {
            return true;
        }
        if let Some(lemma) = self.exceptions.get(&word) {
            return self.adjective_lemmas.contains(lemma);
        }
        false
    }

    pub fn verb_forms(&self) -> &BTreeSet<String> {
        &self.verb_forms
    }

    /// The noun inventory, shared with the clause reader's noun/verb
    /// disambiguation. A noun that is also a verb form is not automatically a
    /// finite verb.
    pub fn noun_lemmas(&self) -> &BTreeSet<String> {
        &self.noun_lemmas
    }

    pub fn synset_words(&self, offset: &str) -> Option<&BTreeSet<String>> {
        self.synsets.get(offset)
    }

    /// Kind facts for the S11 inquiry similarity check: `(term, kind, span)`
    /// hypernym edges over every noun sense of each lemma, by synset BFS.
    /// The span is the child synset offset (`wordnet:<offset>`); the kind is
    /// the parent synset's first lemma. A lemma with no noun sense yields no
    /// facts, which the caller reads as an unbound term.
    pub fn noun_kind_facts(
        dir: &Path,
        lemmas: &[String],
    ) -> Result<Vec<(String, String, String)>, String> {
        let path = dir.join("data.noun");
        let input =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut synsets: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut hypernyms: BTreeMap<String, Vec<String>> = BTreeMap::new();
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
                if let Some(word) = fields.get(4 + index * 2) {
                    words.push(word.to_lowercase().replace('_', " "));
                }
            }
            if words.is_empty() {
                continue;
            }
            let pointer_field = 4 + word_count * 2;
            let pointer_count = fields
                .get(pointer_field)
                .and_then(|count| usize::from_str_radix(count, 16).ok())
                .unwrap_or(0);
            let mut parents = Vec::new();
            for index in 0..pointer_count {
                let base = pointer_field + 1 + index * 4;
                if fields.get(base) == Some(&"@")
                    && let Some(parent) = fields.get(base + 1)
                {
                    parents.push(parent.to_string());
                }
            }
            hypernyms.insert(fields[0].to_string(), parents);
            synsets.insert(fields[0].to_string(), words);
        }
        let label = |offset: &str| synsets.get(offset).and_then(|words| words.first()).cloned();
        let mut facts: BTreeSet<(String, String, String)> = BTreeSet::new();
        for lemma in lemmas {
            let lemma = lemma.trim().to_lowercase();
            // Morphology fallback: a plural query term (`bananas`) resolves
            // through its singular synsets; the requested form stays the
            // fact's term, so callers look up what they asked.
            let mut candidates = vec![lemma.clone()];
            if let Some(stem) = lemma.strip_suffix("ies") {
                candidates.push(format!("{stem}y"));
            }
            if lemma.ends_with('s') {
                candidates.push(lemma.trim_end_matches('s').to_string());
            }
            if let Some(stem) = lemma.strip_suffix("es") {
                candidates.push(stem.to_string());
            }
            let starts_for = |term: &str| -> Vec<String> {
                synsets
                    .iter()
                    .filter(|(_, words)| words.iter().any(|word| word == term))
                    .map(|(offset, _)| offset.clone())
                    .collect()
            };
            let mut starts = Vec::new();
            for candidate in &candidates {
                starts = starts_for(candidate);
                if !starts.is_empty() {
                    break;
                }
            }
            let mut visited: BTreeSet<String> = BTreeSet::new();
            let mut queue: VecDeque<String> = VecDeque::new();
            for start in &starts {
                queue.push_back(start.clone());
                if let Some(child) = label(start)
                    && child != lemma
                {
                    facts.insert((lemma.clone(), child, format!("wordnet:{start}")));
                }
            }
            while let Some(offset) = queue.pop_front() {
                if !visited.insert(offset.clone()) {
                    continue;
                }
                let Some(child) = label(&offset) else {
                    continue;
                };
                let span = format!("wordnet:{offset}");
                if let Some(parents) = hypernyms.get(&offset) {
                    for parent in parents {
                        if let Some(parent_label) = label(parent) {
                            facts.insert((child.clone(), parent_label, span.clone()));
                        }
                        queue.push_back(parent.clone());
                    }
                }
            }
        }
        Ok(facts.into_iter().collect())
    }

    fn write_ask(&self) -> String {
        let mut out = format!(
            "wn-ask 4\n{}\t{}\t{}\nL\n",
            self.noun_synsets, self.verb_synsets, self.lemma_count
        );
        for lemma in &self.lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("E\n");
        for (inflected, lemma) in &self.exceptions {
            out.push_str(inflected);
            out.push('\t');
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("V\n");
        for lemma in &self.verb_lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("N\n");
        for lemma in &self.noun_lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("F\n");
        for form in &self.verb_forms {
            out.push_str(form);
            out.push('\n');
        }
        out.push_str("J\n");
        for lemma in &self.adjective_lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("A\n");
        for (lemma, antonyms) in &self.antonyms {
            out.push_str(lemma);
            for antonym in antonyms {
                out.push('\t');
                out.push_str(antonym);
            }
            out.push('\n');
        }
        out
    }

    /// The full artifact: the ask sections plus synonyms and synsets.
    /// Versioned separately so an old `wn-ask` file is never misread.
    fn write_full(&self) -> String {
        let mut out = format!(
            "wn-full 3\n{}\t{}\t{}\nL\n",
            self.noun_synsets, self.verb_synsets, self.lemma_count
        );
        for lemma in &self.lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("E\n");
        for (inflected, lemma) in &self.exceptions {
            out.push_str(inflected);
            out.push('\t');
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("V\n");
        for lemma in &self.verb_lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("N\n");
        for lemma in &self.noun_lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("F\n");
        for form in &self.verb_forms {
            out.push_str(form);
            out.push('\n');
        }
        out.push_str("J\n");
        for lemma in &self.adjective_lemmas {
            out.push_str(lemma);
            out.push('\n');
        }
        out.push_str("A\n");
        for (lemma, antonyms) in &self.antonyms {
            out.push_str(lemma);
            for antonym in antonyms {
                out.push('\t');
                out.push_str(antonym);
            }
            out.push('\n');
        }
        out.push_str("S\n");
        for (word, synonyms) in &self.synonyms {
            out.push_str(word);
            for synonym in synonyms {
                out.push('\t');
                out.push_str(synonym);
            }
            out.push('\n');
        }
        out.push_str("Y\n");
        for (offset, words) in &self.synsets {
            out.push_str(offset);
            for word in words {
                out.push('\t');
                out.push_str(word);
            }
            out.push('\n');
        }
        out
    }

    /// `None` when the artifact is stale or unreadable; the caller re-parses.
    fn read_ask(path: &Path, dir: &Path) -> Option<Self> {
        let artifact = fs::metadata(path).ok()?;
        let written = artifact.modified().ok()?;
        for file in ["data.noun", "data.verb", "data.adj", "data.adv"] {
            if let Ok(metadata) = fs::metadata(dir.join(file))
                && let Ok(modified) = metadata.modified()
                && modified > written
            {
                return None;
            }
        }
        let input = fs::read_to_string(path).ok()?;
        let mut lines = input.lines();
        if lines.next()? != "wn-ask 4" {
            return None;
        }
        let counts: Vec<&str> = lines.next()?.split('\t').collect();
        if counts.len() != 3 {
            return None;
        }
        let noun_synsets = counts[0].parse().ok()?;
        let verb_synsets = counts[1].parse().ok()?;
        let lemma_count = counts[2].parse().ok()?;
        if lines.next()? != "L" {
            return None;
        }
        let mut lemmas = Vec::with_capacity(lemma_count);
        for line in lines.by_ref() {
            if line == "E" {
                break;
            }
            lemmas.push(line.to_string());
        }
        let mut exceptions = BTreeMap::new();
        for line in lines.by_ref() {
            if line == "V" {
                break;
            }
            let (inflected, lemma) = line.split_once('\t')?;
            exceptions.insert(inflected.to_string(), lemma.to_string());
        }
        let mut verb_lemmas = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "N" {
                break;
            }
            verb_lemmas.insert(line.to_string());
        }
        let mut noun_lemmas = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "F" {
                break;
            }
            noun_lemmas.insert(line.to_string());
        }
        let mut verb_forms = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "J" {
                break;
            }
            verb_forms.insert(line.to_string());
        }
        let mut adjective_lemmas = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "A" {
                break;
            }
            adjective_lemmas.insert(line.to_string());
        }
        let mut antonyms = BTreeMap::new();
        for line in lines {
            let mut fields = line.split('\t');
            let Some(lemma) = fields.next() else {
                continue;
            };
            antonyms
                .entry(lemma.to_string())
                .or_insert_with(BTreeSet::new)
                .extend(fields.map(str::to_string));
        }
        Some(Self {
            lemma_count: lemmas.len(),
            lemmas,
            synonyms: BTreeMap::new(),
            synsets: BTreeMap::new(),
            exceptions,
            verb_lemmas,
            verb_forms,
            noun_lemmas,
            adjective_lemmas,
            antonyms,
            noun_synsets,
            verb_synsets,
            states: crate::states::States::default(),
        })
    }

    /// `None` when the full artifact is stale or unreadable; re-parse.
    fn read_full(path: &Path, dir: &Path) -> Option<Self> {
        if !fresh(path, dir) {
            return None;
        }
        let input = fs::read_to_string(path).ok()?;
        let mut lines = input.lines();
        if lines.next()? != "wn-full 3" {
            return None;
        }
        let counts: Vec<&str> = lines.next()?.split('\t').collect();
        if counts.len() != 3 {
            return None;
        }
        let noun_synsets = counts[0].parse().ok()?;
        let verb_synsets = counts[1].parse().ok()?;
        let lemma_count = counts[2].parse().ok()?;
        if lines.next()? != "L" {
            return None;
        }
        let mut lemmas = Vec::with_capacity(lemma_count);
        for line in lines.by_ref() {
            if line == "E" {
                break;
            }
            lemmas.push(line.to_string());
        }
        let mut exceptions = BTreeMap::new();
        for line in lines.by_ref() {
            if line == "V" {
                break;
            }
            let (inflected, lemma) = line.split_once('\t')?;
            exceptions.insert(inflected.to_string(), lemma.to_string());
        }
        let mut verb_lemmas = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "N" {
                break;
            }
            verb_lemmas.insert(line.to_string());
        }
        let mut noun_lemmas = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "F" {
                break;
            }
            noun_lemmas.insert(line.to_string());
        }
        let mut verb_forms = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "J" {
                break;
            }
            verb_forms.insert(line.to_string());
        }
        let mut adjective_lemmas = BTreeSet::new();
        for line in lines.by_ref() {
            if line == "A" {
                break;
            }
            adjective_lemmas.insert(line.to_string());
        }
        let mut antonyms = BTreeMap::new();
        for line in lines.by_ref() {
            if line == "S" {
                break;
            }
            let mut fields = line.split('\t');
            let lemma = fields.next()?;
            antonyms
                .entry(lemma.to_string())
                .or_insert_with(BTreeSet::new)
                .extend(fields.map(str::to_string));
        }
        let mut synonyms = BTreeMap::new();
        for line in lines.by_ref() {
            if line == "Y" {
                break;
            }
            let mut fields = line.split('\t');
            let word = fields.next()?;
            synonyms
                .entry(word.to_string())
                .or_insert_with(BTreeSet::new)
                .extend(fields.map(str::to_string));
        }
        let mut synsets = BTreeMap::new();
        for line in lines {
            let mut fields = line.split('\t');
            let offset = fields.next()?;
            synsets
                .entry(offset.to_string())
                .or_insert_with(BTreeSet::new)
                .extend(fields.map(str::to_string));
        }
        Some(Self {
            lemma_count: lemmas.len(),
            lemmas,
            synonyms,
            synsets,
            exceptions,
            verb_lemmas,
            verb_forms,
            noun_lemmas,
            adjective_lemmas,
            antonyms,
            noun_synsets,
            verb_synsets,
            states: crate::states::States::default(),
        })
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

    pub fn antonym_of(&self, word: &str) -> Option<&BTreeSet<String>> {
        self.antonyms.get(&word.to_lowercase())
    }

    /// The canonical-states overlay applied this invocation.
    pub fn states(&self) -> &crate::states::States {
        &self.states
    }

    /// Set the canonical-states overlay. Returns the lexicon, so a caller
    /// loads WordNet and applies the profile in one chain.
    pub fn with_states(mut self, states: crate::states::States) -> Self {
        self.states = states;
        self
    }

    pub fn is_antonym(&self, a: &str, b: &str) -> bool {
        self.antonym_of(a)
            .is_some_and(|antonyms| antonyms.contains(&b.to_lowercase()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antonyms_are_symmetric_and_states_are_declared_elsewhere() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet = WordNet::load_cached(&dir, Some(&shared_cache_dir())).expect("wordnet");
        let antonyms = wordnet.antonym_of("open").expect("open has antonyms");
        assert!(antonyms.iter().any(|antonym| antonym == "closed"));
        assert!(wordnet.is_antonym("open", "closed"));
        assert!(!wordnet.is_antonym("open", "open"));
        assert_eq!(wordnet.states().loaded(), 0);
    }

    #[test]
    fn noun_kind_facts_follow_hypernym_pointers() {
        let dir = std::env::temp_dir().join(format!("rheo-wn-kinds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("data.noun"),
            concat!(
                "00000001 01 n 01 raven 0 001 @ 00000002 n 0000 | large black bird\n",
                "00000002 01 n 01 bird 0 001 @ 00000003 n 0000 | feathered animal\n",
                "00000003 01 n 01 animal 0 000 | living thing\n",
                "00000004 01 n 01 banana 0 001 @ 00000005 n 0000 | yellow fruit\n",
                "00000005 01 n 01 edible_fruit 0 000 | fruit\n",
            ),
        )
        .expect("noun");
        let facts =
            WordNet::noun_kind_facts(&dir, &["raven".into(), "bananas".into()]).expect("facts");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(facts.contains(&("raven".into(), "bird".into(), "wordnet:00000001".into())));
        assert!(facts.contains(&("bird".into(), "animal".into(), "wordnet:00000002".into())));
        assert!(facts.contains(&("bananas".into(), "banana".into(), "wordnet:00000004".into())));
    }
}

#[cfg(test)]
mod lexicon_digest_tests {
    use super::lexicon_digest;

    #[test]
    fn the_lexicon_digest_changes_with_the_data() {
        let dir = std::env::temp_dir().join(format!("rheo-wn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("data.noun"), "a").expect("noun");
        let first = lexicon_digest(&dir);
        std::fs::write(dir.join("data.noun"), "b").expect("noun");
        let second = lexicon_digest(&dir);
        assert_ne!(first, second);
        std::fs::write(dir.join("data.verb"), "c").expect("verb");
        assert_ne!(second, lexicon_digest(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
