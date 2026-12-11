//! Print the no-shape claim misses of a document, for shape discovery.
//!
//! `RHEO_NO_SHAPE_FILE=docs/philosophy.md cargo test -p rheo-read --test
//! no_shape_samples -- --ignored --nocapture`

use std::path::Path;

#[test]
#[ignore]
fn no_shape_samples() {
    let Ok(file) = std::env::var("RHEO_NO_SHAPE_FILE") else {
        eprintln!("skip: no RHEO_NO_SHAPE_FILE");
        return;
    };
    let Ok(text) = std::fs::read_to_string(&file) else {
        eprintln!("skip: cannot read {file}");
        return;
    };
    let Some((dir, _)) = std::path::Path::new("training/lexicons")
        .exists()
        .then(|| (std::path::PathBuf::from("training/lexicons"), ()))
        .or_else(|| {
            std::env::var("RHEO_LEXICONS")
                .ok()
                .map(|dir| (std::path::PathBuf::from(dir), ()))
        })
    else {
        eprintln!("skip: no lexicons");
        return;
    };
    let wordnet = rheo_read::wordnet::WordNet::load_cached(
        &dir,
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    let mut shown = 0usize;
    let mut total = 0usize;
    for (index, sentence) in text.split(['.', '!', '?']).map(str::trim).enumerate() {
        if sentence.len() < 24 || sentence.split_whitespace().count() < 4 {
            continue;
        }
        let parses = rheo_read::patterns::parse_sentence_with_wordnet(
            sentence,
            index,
            wordnet.verb_forms(),
            &wordnet,
        );
        if !parses.is_empty() {
            continue;
        }
        let lower = sentence.to_lowercase();
        let cue = [
            " not ", " never ", " no ", " is ", " are ", " was ", " were ", " has ", " have ",
            " can ", " will ", " would ", " could ", " should ", " must ", " do ", " does ",
            " did ",
        ]
        .iter()
        .any(|word| format!(" {lower} ").contains(word));
        if cue {
            continue;
        }
        total += 1;
        if shown < 40 {
            eprintln!("NO_SHAPE {sentence}");
            shown += 1;
        }
    }
    eprintln!("NO_SHAPE total={total} shown={shown}");
    let _ = Path::new(&file);
}
