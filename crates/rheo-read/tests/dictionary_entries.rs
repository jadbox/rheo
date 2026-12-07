//! Dictionary entries answer `what is X?` as definitions: the headword,
//! pronunciation, and etymology are entry furniture, the verbless fragment
//! after them is the definiens. A cross-reference entry (`See ascites`)
//! refuses, and no entry fragment leaks bracket debris into the object.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query;
use rheo_read::wordnet::WordNet;
use std::path::{Path, PathBuf};

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

#[test]
fn dictionary_entries_answer_what_is() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let text = "=== page 1 ===\n\
        hyperpnea, hyperpnoea (hi-purp-ne'ah) [G. hyper, overmuch, + pnoe, breathing.] A condition in which the respiration is deeper and more rapid than normal. \
        hyperten'sion [G. hyper, over, + L. tendere, to stretch.] Supertension. \
        abdomen (ab-dom-in) n. A part of the body between the thorax and the pelvis. \
        ABG arterial blood gas. \
        effusion [G. effusio.] See ascites.\n";
    let wordnet = WordNet::load_ask(&wordnet_dir, None).expect("wordnet");
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);

    let entries: Vec<&graph::ClaimRow> = graph
        .claims
        .iter()
        .filter(|claim| claim.pattern == "dictionary_definition")
        .collect();
    let subjects: Vec<&str> = entries.iter().map(|claim| claim.subject.as_str()).collect();
    for expected in ["hyperpnea", "hyperpnoea", "hypertension", "abdomen", "abg"] {
        assert!(subjects.contains(&expected), "{subjects:?}");
    }
    for entry in &entries {
        assert_eq!(entry.status, "admitted", "{entry:?}");
        for debris in ["[g", "hi-purp", "tendere", "overmuch", "ab-dom-in"] {
            assert!(
                !entry.object.to_lowercase().contains(debris),
                "{entry:?}"
            );
        }
    }

    let answer = query::ask("What is hyperpnea?", &index, &graph, &wordnet).expect("hyperpnea");
    assert!(
        answer.contains("condition in which the respiration is deeper"),
        "{answer}"
    );
    let answer = query::ask("What is hyperpnoea?", &index, &graph, &wordnet).expect("hyperpnoea");
    assert!(
        answer.contains("condition in which the respiration is deeper"),
        "{answer}"
    );
    let answer =
        query::ask("What is hypertension?", &index, &graph, &wordnet).expect("hypertension");
    // The cited bullet is the entry sentence; no synthesized `definition:`
    // line renders because the entry has no copula for that gate to attest.
    assert!(answer.to_lowercase().contains("supertension"), "{answer}");
    let answer = query::ask("What is abdomen?", &index, &graph, &wordnet).expect("abdomen");
    assert!(
        answer.contains("part of the body between the thorax and the pelvis"),
        "{answer}"
    );
    let answer = query::ask("What is ABG?", &index, &graph, &wordnet).expect("abg");
    assert!(answer.contains("arterial blood gas"), "{answer}");

    // A see-reference is not a definition: no definition claim answers for
    // effusion, and the reply never presents `ascites` as its definiens.
    let answer = query::ask("What is effusion?", &index, &graph, &wordnet).expect("effusion");
    assert!(!answer.contains("definition:"), "{answer}");
    assert!(
        answer.starts_with("unknown:") || answer.contains("passages, not a definition"),
        "{answer}"
    );
}
