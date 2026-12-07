//! The ask ledger: one document's index and graph, cached as TSVs.
//!
//! The single load-or-build path shared by the `rheo-read` binary
//! (`--ask`, `--branch`) and the CLI's in-process reader shapes, so every
//! route answers from the same ledger (filtered admission, roster content
//! digest, ask lexicon) instead of rebuilding index+graph per question.
//! The ledger directory name is unchanged from the bin's historical cache,
//! so existing entries are reused.

use crate::{graph, index, knowledge, states::States, wordnet::WordNet};
use rheo_effect::READER_VERSION;
use std::path::{Path, PathBuf};

/// A loaded ask document: the ledger, lexicon, and roster it needs.
pub struct AskLedger {
    pub index: index::IndexReport,
    pub graph: graph::GraphReport,
    pub wordnet: WordNet,
    pub roster: Option<index::Roster>,
    pub text: String,
    pub document_hash: u64,
    pub roster_hash: u64,
    pub lexicon_hash: u64,
    pub ledger_dir: PathBuf,
    /// True when both TSVs loaded and matched this document.
    pub hit: bool,
    /// Why the cache missed (load error or document hash changed); `None`
    /// on a hit. Callers print it under their own progress policy.
    pub miss_reason: Option<String>,
}

pub fn load_or_build(
    text: String,
    roster: Option<index::Roster>,
    states: Option<States>,
    wordnet_dir: &Path,
    cache_dir: &Path,
) -> Result<AskLedger, String> {
    let profile = std::env::var_os("RHEO_PROFILE").is_some();
    let started = std::time::Instant::now();
    let document_hash = index::document_hash(&text);
    let roster_hash = knowledge::roster_digest(roster.as_ref());
    let lexicon_hash = crate::wordnet::lexicon_digest(wordnet_dir);
    let mut wordnet = WordNet::load_ask(wordnet_dir, Some(cache_dir))?;
    if profile {
        eprintln!("profile ask_ledger lexicon: {:?}", started.elapsed());
    }
    if let Some(states) = states {
        wordnet = wordnet.with_states(states);
    }
    let ledger_dir = cache_dir.join(format!(
        "ledger-{document_hash:016x}-{roster_hash:016x}-l{lexicon_hash:016x}-v{READER_VERSION}"
    ));
    let (index, graph, hit, miss_reason) = match (
        index::IndexReport::load(&ledger_dir),
        graph::GraphReport::load(&ledger_dir),
    ) {
        (Ok(index), Ok(graph))
            if index.document_hash == document_hash && graph.document_hash == document_hash =>
        {
            (index, graph, true, None)
        }
        (load_index, load_graph) => {
            let reason = match (load_index, load_graph) {
                (Err(error), _) | (_, Err(error)) => error,
                _ => "document hash changed".to_string(),
            };
            eprintln!(
                "indexing document ({} pages)…",
                text.matches("=== page").count()
            );
            let stage = std::time::Instant::now();
            let index = index::build_filtered(&text, roster.as_ref(), Some(&wordnet));
            if profile {
                eprintln!("profile ask_ledger index: {:?}", stage.elapsed());
            }
            eprintln!("building claim graph…");
            let stage = std::time::Instant::now();
            let graph = graph::build(&text, &index, &wordnet);
            if profile {
                eprintln!("profile ask_ledger graph: {:?}", stage.elapsed());
            }
            let stage = std::time::Instant::now();
            index.write(&ledger_dir)?;
            graph.write(&ledger_dir)?;
            if profile {
                eprintln!("profile ask_ledger write: {:?}", stage.elapsed());
            }
            (index, graph, false, Some(reason))
        }
    };
    Ok(AskLedger {
        index,
        graph,
        wordnet,
        roster,
        text,
        document_hash,
        roster_hash,
        lexicon_hash,
        ledger_dir,
        hit,
        miss_reason,
    })
}
