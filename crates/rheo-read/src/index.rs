//! Document-local ledger: entity/term candidates, aliases, mentions, pronouns.
//!
//! Deterministic first pass. Candidates are explicit; only strong identities are
//! admitted. No model, no fuzzy merge without evidence.

use crate::ledger::{clean, escape, manifest, parse_hash, slug, tsv};
use crate::reader::{pages, sentences, stopword, tokenize};
use crate::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub page: usize,
    pub surface: String,
    pub sentence: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    pub id: String,
    pub display: String,
    pub kind: String,
    pub status: String,
    pub aliases: BTreeSet<String>,
    pub mentions: Vec<Mention>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityCandidate {
    pub left: String,
    pub right: String,
    pub reason: String,
    pub pages: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    pub term: String,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PronounRow {
    pub page: usize,
    pub sentence: String,
    pub pronoun: String,
    pub entity: Option<String>,
    pub candidates: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexReport {
    pub document_hash: u64,
    pub pages: usize,
    pub sentences: usize,
    pub entities: Vec<Entity>,
    pub identity_candidates: Vec<IdentityCandidate>,
    pub terms: Vec<Term>,
    pub pronouns: Vec<PronounRow>,
    /// Chapters and parts detected from standalone headings. Empty when the
    /// text has none; a query scoped to a chapter then refuses.
    pub structure: Vec<crate::structure::DocScope>,
}

#[derive(Debug, Clone, Default)]
pub struct Roster {
    aliases: BTreeMap<String, String>,
    displays: BTreeMap<String, String>,
}

impl Roster {
    /// The roster's content digest. A reordered file is the same roster; an
    /// edited alias is not, so a cache keyed on it invalidates.
    pub fn digest(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |text: &str| {
            for byte in text.bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            hash ^= 0xff;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for (alias, display) in &self.aliases {
            eat(alias);
            eat(display);
        }
        for (display, name) in &self.displays {
            eat(display);
            eat(name);
        }
        hash
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let input =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let mut roster = Roster::default();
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
            let id = slug(fields[0].trim());
            let display = fields[1].trim().to_string();
            roster.displays.insert(id.clone(), display.clone());
            roster.aliases.insert(normalize(&id), id.clone());
            roster.aliases.insert(normalize(&display), id.clone());
            if let Some(aliases) = fields.get(2) {
                for alias in aliases.split('|') {
                    let alias = normalize(alias);
                    if !alias.is_empty() {
                        roster.aliases.insert(alias, id.clone());
                    }
                }
            }
        }
        Ok(roster)
    }

    pub fn display(&self, id: &str) -> Option<&str> {
        self.displays.get(id).map(String::as_str)
    }

    /// The canonical id for a declared surface form (id, display, or alias).
    /// `None` means the roster is silent, so the caller keeps the surface.
    pub fn canonical(&self, surface: &str) -> Option<String> {
        self.aliases.get(&normalize(surface)).cloned()
    }
}

#[derive(Default)]
struct RawEntity {
    id: String,
    display: String,
    roster: bool,
    has_title: bool,
    acronym: bool,
    aliases: BTreeSet<String>,
    mentions: Vec<Mention>,
}

pub fn build(text: &str, roster: Option<&Roster>) -> IndexReport {
    build_filtered(text, roster, None)
}

pub fn build_filtered(
    text: &str,
    roster: Option<&Roster>,
    wordnet: Option<&WordNet>,
) -> IndexReport {
    build_internal(text, roster, wordnet)
}

fn build_internal(text: &str, roster: Option<&Roster>, wordnet: Option<&WordNet>) -> IndexReport {
    let pages = pages(text);
    let structure = crate::structure::detect(text);
    let mut raw: BTreeMap<String, RawEntity> = BTreeMap::new();
    let mut sentence_list = Vec::new();
    let mut term_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut entity_words = BTreeSet::new();

    // Phase 1 (parallel): per-sentence scans are independent — term tokens,
    // candidate surfaces, and lowercase-roster alias hits. Phase 2 replays
    // the insertions sequentially in document order, so the raw map, the
    // sentence list, and every tie-break match the sequential build.
    struct SentenceScan {
        page: usize,
        block: usize,
        sentence: String,
        terms: Vec<String>,
        surfaces: Vec<String>,
        roster_hits: Vec<(String, String)>,
    }
    let mut scans: Vec<SentenceScan> = Vec::new();
    for page in &pages {
        for (block, paragraph) in paragraphs(&page.text).into_iter().enumerate() {
            for sentence in sentences(&paragraph) {
                scans.push(SentenceScan {
                    page: page.number,
                    block,
                    sentence,
                    terms: Vec::new(),
                    surfaces: Vec::new(),
                    roster_hits: Vec::new(),
                });
            }
        }
    }
    let scan_sentence = |scan: &mut SentenceScan| {
        scan.terms = tokenize(&scan.sentence)
            .into_iter()
            .filter(|token| {
                token.len() >= 4
                    && token.chars().all(|ch| ch.is_alphabetic())
                    && !term_stopword(token)
            })
            .collect();
        scan.surfaces = surfaces(&scan.sentence);
        // A roster may declare a lowercase term (`quantum mechanics`); the
        // capitalised surface pass never sees it. Match the declared alias
        // as a whole phrase so the roster stays the authority.
        if let Some(roster) = roster {
            let normalized: Vec<String> = normalize(&scan.sentence)
                .split_whitespace()
                .map(str::to_string)
                .collect();
            for (alias, id) in &roster.aliases {
                if !alias.chars().next().is_some_and(|ch| ch.is_lowercase()) {
                    continue;
                }
                let alias_words: Vec<&str> = alias.split_whitespace().collect();
                if alias_words.is_empty() || alias_words.len() > normalized.len() {
                    continue;
                }
                if normalized.windows(alias_words.len()).any(|window| {
                    window
                        .iter()
                        .map(String::as_str)
                        .eq(alias_words.iter().copied())
                }) {
                    let surface = roster.display(id).unwrap_or(alias);
                    scan.roster_hits.push((surface.to_string(), id.clone()));
                }
            }
        }
    };
    let threads = rheo_effect::max_threads();
    if threads <= 1 || scans.len() < 256 {
        for scan in &mut scans {
            scan_sentence(scan);
        }
    } else {
        let chunk = scans.len().div_ceil(threads);
        std::thread::scope(|scope| {
            for piece in scans.chunks_mut(chunk) {
                scope.spawn(move || {
                    for scan in piece {
                        scan_sentence(scan);
                    }
                });
            }
        });
    }
    for scan in &scans {
        sentence_list.push((scan.page, scan.block, scan.sentence.clone()));
        for token in &scan.terms {
            *term_counts.entry(token.clone()).or_insert(0) += 1;
        }
        for surface in &scan.surfaces {
            insert_mention(
                &mut raw,
                &mut entity_words,
                surface,
                scan.page,
                &scan.sentence,
                roster,
                None,
            );
        }
        for (surface, id) in &scan.roster_hits {
            insert_mention(
                &mut raw,
                &mut entity_words,
                surface,
                scan.page,
                &scan.sentence,
                Some(roster.expect("roster hits require a roster")),
                Some(id.clone()),
            );
        }
    }

    let mut key_to_id = BTreeMap::new();
    let mut used = BTreeSet::new();
    for (key, entry) in &raw {
        let id = if entry.roster {
            key.clone()
        } else {
            let base = slug(key);
            let mut id = base.clone();
            let mut suffix = 2usize;
            while used.contains(&id) {
                id = format!("{base}_{suffix}");
                suffix += 1;
            }
            id
        };
        used.insert(id.clone());
        key_to_id.insert(key.clone(), id);
    }

    let mut entities: Vec<Entity> = raw
        .into_iter()
        .map(|(key, entry)| {
            let id = key_to_id
                .get(&key)
                .cloned()
                .unwrap_or_else(|| slug(&entry.display));
            let admitted = if roster.is_some() {
                entry.roster
            } else if let Some(wordnet) = wordnet {
                entry.roster
                    || (entry.mentions.len() >= 3
                        && (entry.acronym || !wordnet.is_content(&entry.display)))
            } else {
                entry.roster
                    || entry.mentions.len() >= 2
                    || (entry.acronym && entry.mentions.len() >= 2)
            };
            let display = if entry.roster {
                entry.display
            } else {
                frequent_display(&entry.mentions).unwrap_or(entry.display)
            };
            let display = if display.is_empty() { key } else { display };
            let kind = kind_of(&display, entry.has_title, entry.acronym);
            Entity {
                id,
                display,
                kind,
                status: if admitted { "admitted" } else { "candidate" }.to_string(),
                aliases: entry.aliases,
                mentions: entry.mentions,
            }
        })
        .collect();
    entities.sort_by(|left, right| left.display.cmp(&right.display));
    let identity_candidates = identity_candidates(&entities);

    let mut terms: Vec<Term> = term_counts
        .into_iter()
        .filter(|(term, _)| !entity_words.contains(term))
        .map(|(term, count)| Term { term, count })
        .collect();
    terms.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.term.cmp(&right.term))
    });
    terms.truncate(1000);

    let pronouns = pronouns(&sentence_list, &entities);

    IndexReport {
        document_hash: document_hash(text),
        pages: pages.len(),
        sentences: sentence_list.len(),
        entities,
        identity_candidates,
        terms,
        pronouns,
        structure,
    }
}

impl IndexReport {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let manifest = manifest(dir.join("index.manifest.tsv"))?;
        let document_hash = parse_hash(&manifest, "hash")?;
        let pages = parse_usize(&manifest, "pages")?;
        let sentences = parse_usize(&manifest, "sentences")?;
        let mut entities: BTreeMap<String, Entity> = BTreeMap::new();
        for (index, line) in tsv(dir.join("entities.tsv"))?.into_iter().enumerate() {
            if line.len() != 6 {
                return Err(format!("entities.tsv:{}: expected 6 columns", index + 1));
            }
            let aliases = line[5]
                .split('|')
                .filter(|alias| !alias.is_empty())
                .map(str::to_string)
                .collect();
            entities.insert(
                line[0].clone(),
                Entity {
                    id: line[0].clone(),
                    display: line[1].clone(),
                    kind: line[2].clone(),
                    status: line[3].clone(),
                    aliases,
                    mentions: Vec::new(),
                },
            );
        }
        for (index, line) in tsv(dir.join("aliases.tsv"))?.into_iter().enumerate() {
            if line.len() != 3 {
                return Err(format!("aliases.tsv:{}: expected 3 columns", index + 1));
            }
            if let Some(entity) = entities.get_mut(&line[0]) {
                entity.aliases.insert(line[1].clone());
            }
        }
        for (index, line) in tsv(dir.join("mentions.tsv"))?.into_iter().enumerate() {
            if line.len() != 4 {
                return Err(format!("mentions.tsv:{}: expected 4 columns", index + 1));
            }
            if let Some(entity) = entities.get_mut(&line[0]) {
                entity.mentions.push(Mention {
                    page: line[1]
                        .parse()
                        .map_err(|_| format!("mentions.tsv:{}: invalid page", index + 1))?,
                    surface: line[2].clone(),
                    sentence: line[3].clone(),
                });
            }
        }
        let mut structure = Vec::new();
        if let Ok(input) = fs::read_to_string(dir.join("structure.tsv")) {
            for line in input.lines() {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let fields: Vec<&str> = line.split('\t').collect();
                if fields.len() != 5 {
                    continue;
                }
                structure.push(crate::structure::DocScope {
                    level: fields[0].to_string(),
                    number: fields[1].to_string(),
                    title: fields[2].to_string(),
                    start: fields[3].parse().unwrap_or(0),
                    end: fields[4].parse().unwrap_or(0),
                });
            }
        }
        let mut terms = Vec::new();
        for line in tsv(dir.join("terms.tsv"))? {
            terms.push(Term {
                term: line[0].clone(),
                count: line[1]
                    .parse()
                    .map_err(|_| "terms.tsv: invalid count".to_string())?,
            });
        }
        let mut identity_candidates = Vec::new();
        for line in tsv(dir.join("identity_candidates.tsv"))? {
            identity_candidates.push(IdentityCandidate {
                left: line[0].clone(),
                right: line[1].clone(),
                reason: line[2].clone(),
                pages: line[3].clone(),
            });
        }
        let mut pronouns = Vec::new();
        for line in tsv(dir.join("pronouns.tsv"))? {
            pronouns.push(PronounRow {
                page: line[0]
                    .parse()
                    .map_err(|_| "pronouns.tsv: invalid page".to_string())?,
                pronoun: line[1].clone(),
                entity: (!line[2].is_empty()).then(|| line[2].clone()),
                candidates: line[3]
                    .split('|')
                    .filter(|candidate| !candidate.is_empty())
                    .map(str::to_string)
                    .collect(),
                sentence: line[4].clone(),
            });
        }
        let mut entities: Vec<Entity> = entities.into_values().collect();
        entities.sort_by(|left, right| left.display.cmp(&right.display));
        Ok(Self {
            document_hash,
            pages,
            sentences,
            entities,
            identity_candidates,
            terms,
            pronouns,
            structure,
        })
    }

    pub fn admitted(&self) -> impl Iterator<Item = &Entity> {
        self.entities
            .iter()
            .filter(|entity| entity.status == "admitted")
    }

    pub fn write(&self, dir: &Path) -> Result<(), String> {
        fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        fs::write(
            dir.join("index.manifest.tsv"),
            format!(
                "# key\tvalue\nhash\t{:016x}\nversion\tindex-v1\npages\t{}\nsentences\t{}\n",
                self.document_hash, self.pages, self.sentences
            ),
        )
        .map_err(|error| error.to_string())?;
        let mut entities = String::from("# id\tdisplay\tkind\tstatus\tmentions\taliases\n");
        for entity in &self.entities {
            entities.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\n",
                entity.id,
                clean(&entity.display),
                entity.kind,
                entity.status,
                entity.mentions.len(),
                entity
                    .aliases
                    .iter()
                    .map(|alias| clean(alias))
                    .collect::<Vec<_>>()
                    .join("|")
            ));
        }
        fs::write(dir.join("entities.tsv"), entities).map_err(|error| error.to_string())?;

        let mut mentions = String::from("# entity\tpage\tsurface\tsentence\n");
        let mut aliases = String::from("# entity\talias\tsource\n");
        for entity in &self.entities {
            for mention in &entity.mentions {
                mentions.push_str(&format!(
                    "{}\t{}\t{}\t{}\n",
                    entity.id,
                    mention.page,
                    clean(&mention.surface),
                    clean(&mention.sentence)
                ));
            }
            for alias in &entity.aliases {
                aliases.push_str(&format!(
                    "{}\t{}\t{}\n",
                    entity.id,
                    clean(alias),
                    if entity.status == "admitted" {
                        "surface"
                    } else {
                        "candidate"
                    }
                ));
            }
        }
        fs::write(dir.join("mentions.tsv"), mentions).map_err(|error| error.to_string())?;
        fs::write(dir.join("aliases.tsv"), aliases).map_err(|error| error.to_string())?;

        let mut structure = String::from("# level\tnumber\ttitle\tstart\tend\n");
        for scope in &self.structure {
            structure.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                scope.level,
                scope.number,
                clean(&scope.title),
                scope.start,
                scope.end
            ));
        }
        fs::write(dir.join("structure.tsv"), structure).map_err(|error| error.to_string())?;

        let mut identity = String::from("# left\tright\treason\tpages\n");
        for candidate in &self.identity_candidates {
            identity.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                clean(&candidate.left),
                clean(&candidate.right),
                clean(&candidate.reason),
                candidate.pages
            ));
        }
        fs::write(dir.join("identity_candidates.tsv"), identity)
            .map_err(|error| error.to_string())?;

        let mut terms = String::from("# term\tcount\n");
        for term in &self.terms {
            terms.push_str(&format!("{}\t{}\n", clean(&term.term), term.count));
        }
        fs::write(dir.join("terms.tsv"), terms).map_err(|error| error.to_string())?;

        let mut pronouns = String::from("# page\tpronoun\tentity\tcandidates\tsentence\n");
        for row in &self.pronouns {
            pronouns.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                row.page,
                row.pronoun,
                row.entity.clone().unwrap_or_default(),
                row.candidates.join("|"),
                clean(&row.sentence)
            ));
        }
        fs::write(dir.join("pronouns.tsv"), pronouns).map_err(|error| error.to_string())?;

        let mut ledger = String::from(
            "sort entity.\nsort kind.\nsort count.\nsort value.\n\
             pred entity(entity).\npred display(entity, value).\n\
             pred entity_type(entity, kind).\npred alias(entity, value).\n\
             pred mention(entity, count).\npred mention_page(entity, count, count).\n\
             pred coverage(kind, count).\n",
        );
        let admitted: Vec<&Entity> = self.admitted().collect();
        for entity in &admitted {
            ledger.push_str(&format!(
                "fact @src(\"index:doc\") entity({}).\n",
                entity.id
            ));
            ledger.push_str(&format!(
                "fact @src(\"index:doc\") display({}, \"{}\").\n",
                entity.id,
                escape(&entity.display)
            ));
            ledger.push_str(&format!(
                "fact @src(\"index:doc\") entity_type({}, {}).\n",
                entity.id, entity.kind
            ));
            for alias in &entity.aliases {
                ledger.push_str(&format!(
                    "fact @src(\"index:doc\") alias({}, \"{}\").\n",
                    entity.id,
                    escape(alias)
                ));
            }
            let mut per_page: BTreeMap<usize, usize> = BTreeMap::new();
            for mention in &entity.mentions {
                *per_page.entry(mention.page).or_insert(0) += 1;
            }
            ledger.push_str(&format!(
                "fact @src(\"index:doc\") mention({}, \"{}\").\n",
                entity.id,
                entity.mentions.len()
            ));
            for (page, count) in per_page {
                ledger.push_str(&format!(
                    "fact @src(\"index:doc\") mention_page({}, \"{}\", \"{}\").\n",
                    entity.id, page, count
                ));
            }
        }
        ledger.push_str(&format!(
            "fact @src(\"index:doc\") coverage(entity, \"{}\").\n",
            admitted.len()
        ));
        fs::write(dir.join("ledger.rhl"), ledger).map_err(|error| error.to_string())
    }

    pub fn summary(&self) -> String {
        let admitted = self.admitted().count();
        let candidates = self.entities.len() - admitted;
        let unresolved = self
            .pronouns
            .iter()
            .filter(|row| row.entity.is_none())
            .count();
        format!(
            "index: pages={} sentences={} entities={} candidates={} mentions={} pronouns_unresolved={} identity_candidates={}",
            self.pages,
            self.sentences,
            admitted,
            candidates,
            self.entities
                .iter()
                .map(|entity| entity.mentions.len())
                .sum::<usize>(),
            unresolved,
            self.identity_candidates.len()
        )
    }
}

fn parse_usize(manifest: &BTreeMap<String, String>, key: &str) -> Result<usize, String> {
    manifest
        .get(key)
        .ok_or_else(|| format!("manifest: missing {key}"))?
        .parse()
        .map_err(|_| format!("manifest: invalid {key}"))
}

fn insert_mention(
    raw: &mut BTreeMap<String, RawEntity>,
    entity_words: &mut BTreeSet<String>,
    surface: &str,
    page: usize,
    sentence: &str,
    roster: Option<&Roster>,
    key_override: Option<String>,
) {
    let norm = normalize(surface);
    if norm.is_empty() {
        return;
    }
    let roster_id = roster.and_then(|roster| {
        roster
            .aliases
            .get(&norm)
            .or_else(|| title_stripped(&norm).and_then(|stripped| roster.aliases.get(&stripped)))
    });
    let (key, roster_match) = match roster_id {
        Some(id) => (id.clone(), true),
        None => {
            if title_only(&norm) {
                return;
            }
            let key = key_override.unwrap_or_else(|| title_stripped(&norm).unwrap_or(norm.clone()));
            (key, false)
        }
    };
    let entry = raw.entry(key.clone()).or_default();
    if roster_match {
        entry.id = key.clone();
        entry.roster = true;
        entry.display = roster
            .and_then(|roster| roster.display(&key))
            .map(str::to_string)
            .unwrap_or_else(|| display_surface(surface));
    } else if display_surface(surface).split_whitespace().count()
        > entry.display.split_whitespace().count()
    {
        entry.display = display_surface(surface);
    }
    if entry.display.is_empty() {
        entry.display = display_surface(surface);
    }
    entry.has_title |= has_title(&norm);
    entry.acronym |= is_acronym(surface);
    entry.aliases.insert(display_surface(surface));
    entry.mentions.push(Mention {
        page,
        surface: surface.to_string(),
        sentence: sentence.to_string(),
    });
    for word in normalize(surface).split_whitespace() {
        entity_words.insert(word.to_string());
    }
}

fn identity_candidates(entities: &[Entity]) -> Vec<IdentityCandidate> {
    let mut out = Vec::new();
    let admitted: Vec<&Entity> = entities
        .iter()
        .filter(|entity| entity.status == "admitted")
        .collect();
    for (index, left) in admitted.iter().enumerate() {
        let left_norm = normalize(&left.display);
        let Some(left_head) = left_norm.split_whitespace().last() else {
            continue;
        };
        for right in admitted.iter().skip(index + 1) {
            let right_norm = normalize(&right.display);
            let Some(right_head) = right_norm.split_whitespace().last() else {
                continue;
            };
            if left_head != right_head || !has_title(&left_norm) && !has_title(&right_norm) {
                continue;
            }
            let mut pages: BTreeSet<usize> = BTreeSet::new();
            pages.extend(left.mentions.iter().map(|mention| mention.page));
            pages.extend(right.mentions.iter().map(|mention| mention.page));
            out.push(IdentityCandidate {
                left: left.id.clone(),
                right: right.id.clone(),
                reason: "shared_head".to_string(),
                pages: pages
                    .into_iter()
                    .take(8)
                    .map(|page| page.to_string())
                    .collect::<Vec<_>>()
                    .join("|"),
            });
        }
    }
    out.sort_by(|left, right| {
        left.left
            .cmp(&right.left)
            .then_with(|| left.right.cmp(&right.right))
    });
    out
}

fn frequent_display(mentions: &[Mention]) -> Option<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for mention in mentions {
        *counts.entry(display_surface(&mention.surface)).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by_key(|(surface, count)| (*count, std::cmp::Reverse(surface.len())))
        .map(|(surface, _)| surface)
}

fn term_stopword(word: &str) -> bool {
    stopword(word)
        || matches!(
            word,
            "your"
                | "yours"
                | "them"
                | "themselves"
                | "himself"
                | "herself"
                | "itself"
                | "about"
                | "over"
                | "even"
                | "still"
                | "upon"
                | "before"
                | "after"
                | "down"
                | "again"
                | "against"
                | "between"
                | "during"
                | "through"
                | "under"
                | "while"
                | "where"
                | "which"
                | "whose"
                | "being"
                | "having"
                | "doing"
                | "would"
                | "could"
                | "should"
                | "might"
                | "must"
                | "shall"
                | "will"
                | "does"
                | "did"
                | "done"
                | "was"
                | "were"
                | "been"
                | "has"
                | "have"
                | "had"
                | "this"
                | "that"
                | "these"
                | "those"
                | "there"
                | "their"
                | "they"
                | "then"
                | "than"
                | "with"
                | "from"
                | "into"
                | "onto"
                | "within"
                | "without"
                | "because"
                | "although"
                | "though"
                | "since"
                | "until"
                | "unless"
                | "however"
                | "therefore"
                | "thus"
                | "also"
                | "just"
                | "only"
                | "very"
                | "more"
                | "most"
                | "less"
                | "least"
                | "many"
                | "much"
                | "some"
                | "any"
                | "all"
                | "each"
                | "every"
                | "both"
                | "few"
                | "several"
                | "other"
                | "another"
                | "same"
                | "such"
                | "own"
                | "what"
                | "who"
                | "whom"
                | "why"
                | "how"
                | "when"
                | "here"
                | "now"
                | "once"
                | "ever"
                | "never"
                | "always"
                | "often"
                | "sometimes"
                | "soon"
                | "later"
                | "early"
                | "already"
                | "yet"
                | "well"
                | "back"
                | "away"
                | "out"
                | "off"
                | "above"
                | "below"
                | "among"
                | "around"
                | "across"
                | "along"
                | "behind"
                | "beyond"
                | "near"
                | "toward"
                | "towards"
        )
}

fn surfaces(sentence: &str) -> Vec<String> {
    let tokens = surface_tokens(sentence);
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        if !starts_entity(&tokens[index]) {
            index += 1;
            continue;
        }
        let start = index;
        index += 1;
        while index < tokens.len() && starts_entity(&tokens[index]) {
            index += 1;
        }
        out.push(tokens[start..index].join(" "));
    }
    out
}

fn surface_tokens(sentence: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in sentence.chars() {
        let ch = if ch == '’' { '\'' } else { ch };
        if ch.is_alphanumeric() || ch == '\'' {
            current.push(ch);
        } else if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn starts_entity(token: &str) -> bool {
    let token = token.trim_matches('\'');
    if token.len() < 2 || !token.chars().any(char::is_alphabetic) {
        return false;
    }
    let lower = token.to_lowercase();
    if common_capital(&lower) {
        return false;
    }
    token.chars().next().is_some_and(char::is_uppercase)
}

fn common_capital(token: &str) -> bool {
    matches!(
        token,
        "the"
            | "a"
            | "an"
            | "and"
            | "but"
            | "if"
            | "when"
            | "then"
            | "there"
            | "this"
            | "that"
            | "these"
            | "those"
            | "he"
            | "she"
            | "it"
            | "they"
            | "we"
            | "you"
            | "i"
            | "his"
            | "her"
            | "their"
            | "its"
            | "our"
            | "my"
            | "your"
            | "what"
            | "who"
            | "which"
            | "whose"
            | "whom"
            | "whatever"
            | "whoever"
            | "whenever"
            | "wherever"
            | "whether"
            | "why"
            | "how"
            | "where"
            | "yes"
            | "no"
            | "not"
            | "now"
            | "for"
            | "nor"
            | "or"
            | "so"
            | "yet"
            | "as"
            | "at"
            | "by"
            | "in"
            | "of"
            | "on"
            | "to"
            | "up"
            | "with"
            | "from"
            | "into"
            | "over"
            | "under"
            | "after"
            | "before"
            | "during"
            | "while"
            | "because"
            | "although"
            | "though"
            | "since"
            | "until"
            | "unless"
            | "however"
            | "therefore"
            | "thus"
            | "meanwhile"
            | "perhaps"
            | "maybe"
            | "still"
            | "even"
            | "only"
            | "just"
            | "very"
            | "more"
            | "most"
            | "less"
            | "least"
            | "many"
            | "much"
            | "some"
            | "any"
            | "all"
            | "each"
            | "every"
            | "both"
            | "few"
            | "several"
            | "one"
            | "two"
            | "three"
            | "first"
            | "second"
            | "last"
            | "next"
            | "new"
            | "old"
            | "good"
            | "bad"
            | "great"
            | "small"
            | "large"
            | "long"
            | "short"
            | "high"
            | "low"
            | "other"
            | "another"
            | "same"
            | "such"
            | "own"
            | "whole"
            | "part"
            | "way"
            | "thing"
            | "time"
            | "do"
            | "does"
            | "did"
            | "can"
            | "could"
            | "will"
            | "would"
            | "should"
            | "must"
            | "may"
            | "might"
            | "shall"
            | "have"
            | "has"
            | "had"
            | "am"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "being"
            | "i'm"
            | "i've"
            | "i'll"
            | "i'd"
            | "he'd"
            | "she'd"
            | "they'd"
            | "we'd"
            | "you'd"
            | "it'd"
            | "who'd"
            | "what'd"
            | "there'd"
            | "you're"
            | "you've"
            | "we're"
            | "we've"
            | "they're"
            | "they've"
            | "it's"
            | "that's"
            | "there's"
            | "what's"
            | "who's"
            | "he's"
            | "she's"
            | "don't"
            | "doesn't"
            | "didn't"
            | "can't"
            | "won't"
            | "isn't"
            | "wasn't"
            | "aren't"
            | "weren't"
            | "hasn't"
            | "haven't"
            | "hadn't"
            | "couldn't"
            | "shouldn't"
            | "wouldn't"
    )
}

pub(crate) fn normalize(surface: &str) -> String {
    let mut text = surface.to_lowercase().replace('’', "'");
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
    let out = out.trim().to_string();
    out.strip_prefix("the ").unwrap_or(&out).to_string()
}

fn title_stripped(normalized: &str) -> Option<String> {
    let mut words: Vec<&str> = normalized.split_whitespace().collect();
    while words.first().is_some_and(|word| is_title(word)) {
        words.remove(0);
    }
    if words.is_empty() || words.len() == normalized.split_whitespace().count() {
        None
    } else {
        Some(words.join(" "))
    }
}

fn title_only(normalized: &str) -> bool {
    let words: Vec<&str> = normalized.split_whitespace().collect();
    !words.is_empty() && words.iter().all(|word| is_title(word))
}

fn has_title(normalized: &str) -> bool {
    normalized.split_whitespace().any(is_title)
}

fn is_title(word: &str) -> bool {
    matches!(
        word,
        "baron"
            | "lady"
            | "princess"
            | "duke"
            | "duchess"
            | "sir"
            | "madam"
            | "reverend"
            | "mother"
            | "father"
            | "lord"
            | "king"
            | "queen"
            | "emperor"
            | "empress"
            | "prince"
            | "saint"
            | "doctor"
            | "dr"
            | "captain"
            | "general"
            | "commander"
            | "count"
            | "countess"
    )
}

fn is_acronym(surface: &str) -> bool {
    let letters: String = surface.chars().filter(|ch| ch.is_alphabetic()).collect();
    letters.len() >= 2 && letters.chars().all(char::is_uppercase)
}

fn kind_of(display: &str, has_title: bool, acronym: bool) -> String {
    let lower = display.to_lowercase();
    if has_title
        || lower
            .split_whitespace()
            .any(|word| matches!(word, "he" | "she" | "him" | "her"))
    {
        return "person".to_string();
    }
    if acronym
        || [
            "house",
            "guild",
            "fremen",
            "bene",
            "landsraad",
            "choam",
            "family",
            "order",
            "council",
            "empire",
            "confederacy",
        ]
        .iter()
        .any(|word| lower.contains(word))
    {
        return "group".to_string();
    }
    if [
        "arrakis", "dune", "caladan", "arrakeen", "sietch", "planet", "city", "desert", "sea",
        "moon",
    ]
    .iter()
    .any(|word| lower.contains(word))
    {
        return "place".to_string();
    }
    "unknown".to_string()
}

fn display_surface(surface: &str) -> String {
    surface
        .replace("’s", "")
        .replace("'s", "")
        .trim()
        .to_string()
}

fn paragraphs(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(str::trim)
        .filter(|paragraph| !paragraph.is_empty())
        .map(str::to_string)
        .collect()
}

fn pronouns(sentences: &[(usize, usize, String)], entities: &[Entity]) -> Vec<PronounRow> {
    let mut by_sentence: BTreeMap<(usize, String), Vec<(String, String)>> = BTreeMap::new();
    for entity in entities {
        for mention in &entity.mentions {
            by_sentence
                .entry((mention.page, mention.sentence.clone()))
                .or_default()
                .push((entity.id.clone(), entity.kind.clone()));
        }
    }
    let mut out = Vec::new();
    for (index, (page, block, sentence)) in sentences.iter().enumerate() {
        let mut raw: BTreeSet<(String, String)> = by_sentence
            .get(&(*page, sentence.clone()))
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect();
        // A pronoun may refer across the preceding sentences of its own
        // paragraph (`Hilary has won. She is in the White House. Therefore,
        // she has not won.`). The window is two preceding sentences in the
        // same paragraph on the same page; the candidate kind filters a
        // person pronoun from a group or place noun.
        for (previous_page, previous_block, previous) in sentences[..index].iter().rev().take(2) {
            if previous_page != page || previous_block != block {
                break;
            }
            if let Some(previous_entities) = by_sentence.get(&(*page, previous.clone())) {
                raw.extend(previous_entities.iter().cloned());
            }
        }
        for token in tokenize(sentence) {
            if !is_pronoun(&token) {
                continue;
            }
            let candidates: Vec<String> = raw
                .iter()
                .filter(|(_, kind)| match token.to_ascii_lowercase().as_str() {
                    "he" | "she" | "him" | "her" | "his" | "hers" => {
                        matches!(kind.as_str(), "person" | "unknown")
                    }
                    "it" => !matches!(kind.as_str(), "person" | "unknown"),
                    _ => true,
                })
                .map(|(id, _)| id.clone())
                .collect();
            out.push(PronounRow {
                page: *page,
                sentence: sentence.clone(),
                pronoun: token,
                entity: None,
                candidates,
            });
        }
    }
    out
}

fn is_pronoun(token: &str) -> bool {
    matches!(
        token,
        "he" | "him" | "his" | "she" | "her" | "hers" | "they" | "them" | "their" | "it" | "its"
    )
}

pub fn document_hash(text: &str) -> u64 {
    rheo_effect::document_hash(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_keep_titles_and_possessives() {
        let text = "Baron Vladimir Harkonnen watched Alia's face. The Baron left.";
        let values = surfaces(text);
        assert!(values.contains(&"Baron Vladimir Harkonnen".to_string()));
        assert!(values.contains(&"Alia's".to_string()));
        assert!(values.contains(&"Baron".to_string()));
    }

    #[test]
    fn normalization_strips_possessives_and_determiners() {
        assert_eq!(normalize("Alia's"), "alia");
        assert_eq!(normalize("the Baron"), "baron");
        assert_eq!(normalize("Baron Harkonnen"), "baron harkonnen");
    }

    #[test]
    fn a_roster_and_an_index_round_trip_through_disk() {
        let dir = std::env::temp_dir().join(format!("rheo-index-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let roster_path = dir.join("roster.tsv");
        fs::write(&roster_path, "alice\tAlice\tA. Smith\n").unwrap();
        let roster = Roster::load(&roster_path).expect("roster");
        assert_eq!(roster.canonical("Alice").as_deref(), Some("alice"));
        assert_eq!(roster.canonical("A. Smith").as_deref(), Some("alice"));
        assert!(roster.canonical("nobody").is_none());
        assert!(Roster::load(&dir.join("missing.tsv")).is_err());

        let text = "=== page 1 ===\nAlice opened the door. Alice smiled.\n";
        let report = build(text, Some(&roster));
        assert!(report.pages >= 1);
        assert!(report.sentences >= 1);
        assert!(report.summary().contains("index: pages="));
        let admitted = report.admitted().count();
        assert!(admitted <= report.entities.len());

        let out = dir.join("index");
        report.write(&out).expect("write");
        let loaded = IndexReport::load(&out).expect("load");
        assert_eq!(loaded.pages, report.pages);
        assert_eq!(loaded.sentences, report.sentences);
        assert_eq!(loaded.entities.len(), report.entities.len());
        assert_eq!(loaded.summary(), report.summary());
        let _ = fs::remove_dir_all(&dir);
    }
}
