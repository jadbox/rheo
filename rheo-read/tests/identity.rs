//! Identity gate: 200 Dune mentions, alias pairs, and negative merge pairs.

use rheo_read::index::{self, Roster};
use rheo_read::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

struct MentionRow {
    canonical: String,
    page: usize,
    surface: String,
}

#[test]
fn identity_is_measured_on_mentions_and_pairs() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text cache not found");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let roster = Roster::load(&root.join("corpora/profiles/dune/characters.tsv")).expect("roster");
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let mentions = load_mentions(&root.join("tests/gold/dune-mentions.tsv"));
    let pairs = load_pairs(&root.join("tests/gold/dune-identity-pairs.tsv"));
    let canon = canonical_aliases(&root.join("corpora/profiles/dune/characters.tsv"));

    let roster_index = index::build_filtered(&text, Some(&roster), Some(&wordnet));
    let deterministic = index::build_filtered(&text, None, Some(&wordnet));
    let annotated = index::build_nlp(&text, None, Some(&wordnet));

    let roster_score = score_mentions(&roster_index, &mentions, &canon);
    let deterministic_score = score_mentions(&deterministic, &mentions, &canon);
    let annotated_score = score_mentions(&annotated, &mentions, &canon);
    let deterministic_pairs = score_pairs(&deterministic, &pairs);
    let annotated_pairs = score_pairs(&annotated, &pairs);

    println!(
        "identity: roster recall={}/{} precision={:.4}; deterministic recall={}/{} precision={:.4} pairs={}/{} false_merges={}; anno recall={}/{} precision={:.4} pairs={}/{} false_merges={}",
        roster_score.correct,
        mentions.len(),
        roster_score.precision(),
        deterministic_score.correct,
        mentions.len(),
        deterministic_score.precision(),
        deterministic_pairs.correct,
        pairs.len(),
        deterministic_pairs.false_merges,
        annotated_score.correct,
        mentions.len(),
        annotated_score.precision(),
        annotated_pairs.correct,
        pairs.len(),
        annotated_pairs.false_merges
    );
    assert_eq!(
        roster_score.correct,
        mentions.len(),
        "roster mention recall"
    );
    assert_eq!(
        deterministic_pairs.correct,
        pairs.len(),
        "deterministic pair accuracy"
    );
    assert_eq!(
        deterministic_pairs.false_merges, 0,
        "deterministic false merges"
    );
    assert!(
        deterministic_score.correct >= annotated_score.correct,
        "anno mention recall"
    );
    assert!(
        deterministic_pairs.correct >= annotated_pairs.correct,
        "anno pair accuracy"
    );
    assert!(
        deterministic_pairs.false_merges <= annotated_pairs.false_merges,
        "anno false merges"
    );
}

struct MentionScore {
    correct: usize,
    found: usize,
}

impl MentionScore {
    fn precision(&self) -> f64 {
        if self.found == 0 {
            1.0
        } else {
            self.correct as f64 / self.found as f64
        }
    }
}

struct PairScore {
    correct: usize,
    false_merges: usize,
}

fn score_mentions(
    index: &index::IndexReport,
    gold: &[MentionRow],
    canon: &BTreeMap<String, BTreeSet<String>>,
) -> MentionScore {
    let mut correct = 0;
    let mut found = 0;
    for row in gold {
        let Some(entity) = index.admitted().find(|entity| {
            entity
                .mentions
                .iter()
                .any(|mention| mention.page == row.page && mention.surface == row.surface)
        }) else {
            continue;
        };
        found += 1;
        let aliases = canon.get(&row.canonical).expect("canonical");
        let entity_names: BTreeSet<String> = entity
            .aliases
            .iter()
            .chain(std::iter::once(&entity.display))
            .map(|name| name.to_lowercase())
            .collect();
        if entity_names.iter().any(|name| aliases.contains(name)) {
            correct += 1;
        }
    }
    MentionScore { correct, found }
}

fn score_pairs(index: &index::IndexReport, pairs: &[(String, String, String)]) -> PairScore {
    let mut correct = 0;
    let mut false_merges = 0;
    for (kind, left, right) in pairs {
        let left_id = id_for(index, left);
        let right_id = id_for(index, right);
        let same = left_id.is_some() && left_id == right_id;
        match (same, kind.as_str()) {
            (true, "same") | (false, "different") => correct += 1,
            (true, "different") => false_merges += 1,
            _ => {}
        }
    }
    PairScore {
        correct,
        false_merges,
    }
}

fn id_for<'a>(index: &'a index::IndexReport, surface: &str) -> Option<&'a str> {
    index
        .admitted()
        .find(|entity| {
            entity.aliases.iter().any(|alias| alias == surface) || entity.display == surface
        })
        .map(|entity| entity.id.as_str())
}

fn load_mentions(path: &Path) -> Vec<MentionRow> {
    fs::read_to_string(path)
        .expect("mentions")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            MentionRow {
                canonical: fields[0].to_string(),
                page: fields[1].parse().expect("page"),
                surface: fields[2].to_string(),
            }
        })
        .collect()
}

fn load_pairs(path: &Path) -> Vec<(String, String, String)> {
    fs::read_to_string(path)
        .expect("pairs")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            (
                fields[0].to_string(),
                fields[1].to_string(),
                fields[2].to_string(),
            )
        })
        .collect()
}

fn canonical_aliases(path: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::new();
    for line in fs::read_to_string(path).expect("characters").lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let mut names = BTreeSet::new();
        names.insert(fields[1].to_lowercase());
        if let Some(aliases) = fields.get(2) {
            for alias in aliases.split('|') {
                names.insert(alias.trim().to_lowercase());
            }
        }
        out.insert(fields[0].to_string(), names);
    }
    out
}

fn wordnet_dir() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn dune_text() -> Option<String> {
    if let Ok(path) = std::env::var("RHEO_DUNE_TEXT") {
        return fs::read_to_string(path).ok();
    }
    let home = std::env::var("HOME").ok()?;
    let candidates = [
        PathBuf::from(&home)
            .join(".cache/rheo-llm/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt"),
        PathBuf::from(
            "/tmp/opencode/rheo-ask-cache/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt",
        ),
    ];
    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            return Some(text);
        }
    }
    None
}
