//! Contract/body projection: a held-out set of code contracts and prose
//! mechanisms. The question asks whether the body does what the contract
//! guarantees. The engine has no projection gate, so this measures the lexical
//! baseline and its refusals, not a capability.
//!
//! Run explicitly:
//! `RHEO_REQUIRE_INPUTS=1 cargo test -p rheo-read --test contract_body_holdout -- --ignored --nocapture`

use rheo_read::{graph, index, query, wordnet::WordNet};
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wordnet() -> Option<WordNet> {
    let dir = manifest().join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Observed {
    Contradiction,
    Consistent,
    Unknown,
}

#[test]
#[ignore = "held-out measurement; run explicitly"]
fn contract_body_projection_is_measured() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let path = manifest().join("../rheo-reason/tests/gold/contract-body-holdout.tsv");
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing {}", path.display());
        }
        eprintln!("skip: no held-out set");
        return;
    };
    let rows: Vec<Vec<&str>> = text
        .lines()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('\t').collect())
        .collect();
    let (mut exact, mut refused, mut wrong) = (0, 0, 0);
    for row in &rows {
        let (id, kind, contract, body, verdict) = (row[0], row[1], row[2], row[3], row[4]);
        let document = format!("=== page 1 ===\n{contract}\n{body}\n");
        let index = index::build(&document, None);
        let graph = graph::build(&document, &index, &wordnet);
        let reply = query::reply_with_text(
            "is this document logical?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(&document),
        )
        .expect("reply")
        .to_string();
        let observed = if reply
            .lines()
            .any(|line| line.starts_with("unknown:") || line.starts_with("refused:"))
        {
            Observed::Unknown
        } else if reply.lines().any(|line| line.starts_with("no: ")) {
            Observed::Contradiction
        } else {
            Observed::Consistent
        };
        let predicted = match observed {
            Observed::Contradiction => "violates",
            Observed::Consistent => "satisfies",
            Observed::Unknown => "unknown",
        };
        let outcome = match observed {
            Observed::Unknown => {
                refused += 1;
                "refused"
            }
            _ if predicted == verdict => {
                exact += 1;
                "exact"
            }
            _ => {
                wrong += 1;
                "wrong"
            }
        };
        println!("{id}\t{kind}\tgold={verdict}\tobserved={predicted}\t{outcome}");
    }
    let total = rows.len().max(1);
    println!(
        "contract-body: rows={} exact={exact} wrong={wrong} refused={refused} exactness={:.4} refusal_rate={:.4}",
        rows.len(),
        exact as f64 / total as f64,
        refused as f64 / total as f64
    );
}
