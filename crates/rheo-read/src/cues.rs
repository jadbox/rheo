//! Sense-indexed cue expansion: seeds -> WordNet synset and VerbNet members.
//!
//! Expansion is a proposal. The profile's cue lexicon is the admitted subset;
//! the review loop decides what crosses from broad candidates to admitted cues.

use crate::verbnet::VerbNet;
use crate::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Seed {
    pub relation: String,
    pub synset: String,
    pub seed: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cue {
    pub relation: String,
    pub cue: String,
    pub source: String,
}

pub fn load_seeds(path: &Path) -> Result<Vec<Seed>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut seeds = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!(
                "{}:{}: expected relation, synset, seed",
                path.display(),
                index + 1
            ));
        }
        let relation = fields[0].trim();
        let synset = fields[1].trim();
        let seed = fields[2].trim().to_lowercase();
        if relation.is_empty() || synset.is_empty() || seed.is_empty() {
            return Err(format!("{}:{}: empty field", path.display(), index + 1));
        }
        seeds.push(Seed {
            relation: relation.to_string(),
            synset: synset.to_string(),
            seed,
        });
    }
    Ok(seeds)
}

pub fn expand(seeds: &[Seed], wordnet: &WordNet, verbnet: &VerbNet) -> Vec<Cue> {
    let mut cues: BTreeMap<(String, String), String> = BTreeMap::new();
    for seed in seeds {
        let lemma = wordnet.inflected_lemma(&seed.seed);
        insert(&mut cues, &seed.relation, &seed.seed, "seed");
        for form in forms(&lemma) {
            insert(&mut cues, &seed.relation, &form, "morph");
        }
        if let Some(words) = wordnet.synset_words(&seed.synset) {
            for word in words {
                let word = word.replace('_', " ");
                for form in forms(&word) {
                    insert(
                        &mut cues,
                        &seed.relation,
                        &form,
                        &format!("wordnet:{}", seed.synset),
                    );
                }
            }
        }
        for class in verbnet.classes_for(&lemma) {
            for member in &class.members {
                for form in forms(member) {
                    insert(
                        &mut cues,
                        &seed.relation,
                        &form,
                        &format!("verbnet:{}", class.id),
                    );
                }
            }
        }
    }
    cues.into_iter()
        .map(|((relation, cue), source)| Cue {
            relation,
            cue,
            source,
        })
        .collect()
}

pub fn write(cues: &[Cue], path: &Path) -> Result<(), String> {
    let mut output = String::from("# relation\tcue\tsource\n");
    for cue in cues {
        output.push_str(&format!("{}\t{}\t{}\n", cue.relation, cue.cue, cue.source));
    }
    fs::write(path, output).map_err(|error| format!("{}: {error}", path.display()))
}

fn insert(cues: &mut BTreeMap<(String, String), String>, relation: &str, cue: &str, source: &str) {
    let cue = cue.trim().to_lowercase();
    if cue.is_empty() {
        return;
    }
    cues.entry((relation.to_string(), cue))
        .or_insert_with(|| source.to_string());
}

pub fn forms(word: &str) -> BTreeSet<String> {
    let word = word.trim().to_lowercase();
    let mut out = BTreeSet::new();
    if word.is_empty() {
        return out;
    }
    out.insert(word.clone());
    if let Some((head, tail)) = word.split_once(' ') {
        for form in base_forms(head) {
            out.insert(format!("{form} {tail}"));
        }
        return out;
    }
    out.extend(base_forms(&word));
    out
}

fn base_forms(word: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    out.insert(word.to_string());
    match word {
        "be" => {
            for form in ["is", "are", "was", "were", "been", "being"] {
                out.insert(form.to_string());
            }
            return out;
        }
        "have" => {
            for form in ["has", "had", "having"] {
                out.insert(form.to_string());
            }
            return out;
        }
        "do" => {
            for form in ["does", "did", "done", "doing"] {
                out.insert(form.to_string());
            }
            return out;
        }
        "go" => {
            for form in ["goes", "went", "gone", "going"] {
                out.insert(form.to_string());
            }
            return out;
        }
        "die" => {
            for form in ["dies", "died", "dying"] {
                out.insert(form.to_string());
            }
            return out;
        }
        "strike" => {
            for form in ["strikes", "struck", "striking"] {
                out.insert(form.to_string());
            }
            return out;
        }
        "fall" => {
            for form in ["falls", "fell", "fallen", "falling"] {
                out.insert(form.to_string());
            }
            return out;
        }
        _ => {}
    }
    if let Some(base) = word.strip_suffix('e') {
        out.insert(format!("{word}s"));
        out.insert(format!("{word}d"));
        out.insert(format!("{base}ing"));
    } else if let Some(base) = word.strip_suffix('y')
        && base
            .chars()
            .last()
            .is_some_and(|ch| !"aeiou".contains(ch.to_ascii_lowercase()))
    {
        out.insert(format!("{base}ies"));
        out.insert(format!("{base}ied"));
        out.insert(format!("{word}ing"));
    } else if word.ends_with('s')
        || word.ends_with('x')
        || word.ends_with('z')
        || word.ends_with("ch")
        || word.ends_with("sh")
        || word.ends_with('o')
    {
        out.insert(format!("{word}es"));
        out.insert(format!("{word}ed"));
        out.insert(format!("{word}ing"));
    } else {
        out.insert(format!("{word}s"));
        out.insert(format!("{word}ed"));
        out.insert(format!("{word}ing"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_cover_regular_and_irregular_verbs() {
        assert!(base_forms("possess").contains("possessed"));
        assert!(base_forms("possess").contains("possesses"));
        assert!(base_forms("perish").contains("perished"));
        assert!(base_forms("die").contains("died"));
        assert!(base_forms("die").contains("dying"));
        assert!(forms("pass away").contains("passed away"));
        assert!(forms("pass away").contains("passing away"));
    }

    #[test]
    fn empty_cues_expand_and_write_a_header() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let verbnet_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/verbnet-3.3/verbnet3.3");
        let verbnet = VerbNet::load(&verbnet_dir).expect("verbnet");
        assert!(expand(&[], &wordnet, &verbnet).is_empty());
        let out = std::env::temp_dir().join(format!("rheo-cues-{}.tsv", std::process::id()));
        write(&[], &out).expect("write");
        assert_eq!(
            fs::read_to_string(&out).expect("read"),
            "# relation\tcue\tsource\n"
        );
        let _ = fs::remove_file(&out);
    }
}
