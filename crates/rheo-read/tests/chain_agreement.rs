//! P8.00: the two chain projections agree at corpus scale (measured
//! 2026-12-08). The compact graph derives `definitional-chain` entailments
//! from its is-a atoms; the shared law in `rheo_read::chain` derives the
//! same conclusion from text-derived facts. On the 66-chain corpus every
//! graph chain is reproduced by the shared law (66/66): one law, two fact
//! sources.

fn pair(segment: &str) -> Option<(String, String)> {
    let clean: String = segment.chars().filter(|c| *c != '`').collect();
    let clean = clean
        .split(" (p")
        .next()
        .unwrap_or(&clean)
        .trim()
        .trim_end_matches('.')
        .to_string();
    let clean = clean.trim_start_matches("and ").trim();
    let (left, right) = clean
        .split_once(" is ")
        .or_else(|| clean.split_once(" are "))?;
    Some((
        left.trim().to_ascii_lowercase(),
        right.trim().to_ascii_lowercase(),
    ))
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn the_two_chain_projections_agree_on_every_corpus_chain() {
    let text = std::fs::read_to_string("tests/gold/claim-chain-large.md").expect("corpus");
    let index = rheo_read::index::build(&text, None);
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let graph = rheo_read::graph::build(&text, &index, &wordnet);
    let entailments = rheo_read::ops::entailments(&graph);
    let chains: Vec<_> = entailments
        .iter()
        .filter(|entailment| entailment.rule_id == "definitional-chain")
        .collect();
    let facts = rheo_read::chain::facts_from_text(&text);
    let mut parsed = 0usize;
    let mut agree = 0usize;
    for entailment in &chains {
        let parts: Vec<&str> = entailment.witness.split(" and ").collect();
        if parts.len() != 2 {
            continue;
        }
        let (Some(first), Some(second)) = (pair(parts[0]), pair(parts[1])) else {
            continue;
        };
        parsed += 1;
        if rheo_read::chain::definitional_chain(&facts, &first.0, &second.1).is_some() {
            agree += 1;
        }
    }
    // The compact front-end: facts taken from the graph's own admitted
    // copula claims, so one derivation feeds both projections.
    let graph_facts = rheo_read::chain::facts_from_graph(&graph);
    let mut graph_agree = 0usize;
    for entailment in &chains {
        let parts: Vec<&str> = entailment.witness.split(" and ").collect();
        if parts.len() != 2 {
            continue;
        }
        let (Some(first), Some(second)) = (pair(parts[0]), pair(parts[1])) else {
            continue;
        };
        if rheo_read::chain::definitional_chain(&graph_facts, &first.0, &second.1).is_some() {
            graph_agree += 1;
        }
    }
    eprintln!(
        "AGREE graph_chains={} parsed={parsed} agree={agree} facts={} graph_facts={} graph_agree={graph_agree}",
        chains.len(),
        facts.len(),
        graph_facts.len()
    );
    assert!(!chains.is_empty(), "expected the chain corpus");
    assert_eq!(
        parsed,
        chains.len(),
        "every graph chain parses for the check"
    );
    assert_eq!(agree, chains.len(), "one law: both projections agree");
    assert_eq!(
        graph_agree,
        chains.len(),
        "the graph's own facts feed the same law to every chain"
    );
}
