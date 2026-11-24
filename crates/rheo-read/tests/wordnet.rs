//! The ask path loads lemma membership only, and caches the extraction.
//! It must answer exactly like the full loader, or it is a second reader.

use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

#[test]
fn ask_lexicon_matches_the_full_loader() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let cache = std::env::temp_dir().join(format!("rheo-wordnet-{}", std::process::id()));
    let _ = fs::remove_dir_all(&cache);
    fs::create_dir_all(&cache).expect("cache");

    let full = WordNet::load(&dir).expect("full");
    let fast = WordNet::load_ask(&dir, Some(&cache)).expect("ask");

    assert_eq!(fast.lemma_count, full.lemma_count);
    assert_eq!(fast.verb_forms(), full.verb_forms());
    assert_eq!(fast.verb_lemmas(), full.verb_lemmas());
    for word in ["ran", "running", "possessed", "children", "better", "owns"] {
        assert_eq!(
            fast.inflected_lemma(word),
            full.inflected_lemma(word),
            "{word}"
        );
        assert_eq!(fast.lemmatize(word), full.lemmatize(word), "{word}");
        assert_eq!(fast.is_content(word), full.is_content(word), "{word}");
    }

    let artifacts = fs::read_dir(&cache)
        .expect("cache")
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("wordnet-ask-")
        })
        .count();
    assert_eq!(artifacts, 1, "one artifact per lexicon directory");

    // The second load is served from the artifact and must agree again.
    let again = WordNet::load_ask(&dir, Some(&cache)).expect("cached");
    assert_eq!(again.lemma_count, full.lemma_count);
    assert_eq!(again.verb_forms(), full.verb_forms());
    let _ = fs::remove_dir_all(cache);
}

#[test]
fn full_cache_round_trips_synonyms_and_synsets() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let cache = std::env::temp_dir().join(format!("rheo-wn-full-{}", std::process::id()));
    let _ = fs::remove_dir_all(&cache);

    let full = WordNet::load(&dir).expect("full");
    let cached = WordNet::load_cached(&dir, Some(&cache)).expect("cached cold");
    let again = WordNet::load_cached(&dir, Some(&cache)).expect("cached warm");

    for net in [&cached, &again] {
        assert_eq!(net.lemma_count, full.lemma_count);
        assert_eq!(net.verb_forms(), full.verb_forms());
        assert_eq!(net.verb_lemmas(), full.verb_lemmas());
        for word in ["good", "happy", "big", "possessed", "ran"] {
            assert_eq!(net.synonyms(word), full.synonyms(word), "{word}");
        }
        for offset in ["02084071", "00001740"] {
            assert_eq!(
                net.synset_words(offset),
                full.synset_words(offset),
                "{offset}"
            );
        }
    }
    let _ = fs::remove_dir_all(&cache);
}
