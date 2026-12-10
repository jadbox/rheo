//! The discernment gate: a labelled corpus of the four telos verdicts.
//!
//! `canonical` (already minimal), `suboptimal` (a cheaper realization passes
//! the witnesses), `oracle-refused` (the fold deletes the witness), and
//! `unfounded` (no telos). Precision must be 1.00; a wrong label is a refusal
//! of the gate, not a lower score.

use rheo_host::docdrift::{ImpactCitation, OperationContract, OperationGraph, OperationNode};
use rheo_host::telos::{classify, Verdict};

fn cite(kind: &'static str, cite: &str, detail: &str) -> ImpactCitation {
    ImpactCitation {
        kind,
        cite: cite.to_string(),
        detail: detail.to_string(),
    }
}

fn row(fields: &[&str]) -> (OperationNode, Option<String>, String) {
    let kind = fields[0];
    let mut node = OperationNode {
        name: fields[1].to_string(),
        file: fields[2].to_string(),
        ..Default::default()
    };
    if fields[3] != "none" {
        node.contract = Some(OperationContract {
            verdict: match fields[3] {
                "proved" => "proved",
                "violated" => "violated",
                _ => "refused",
            },
            doc: format!("{}:1", fields[2]),
            body: format!("{}:2", fields[2]),
            law: fields[4].to_string(),
        });
    }
    let callers: usize = fields[5].parse().expect("callers");
    let tests: usize = fields[6].parse().expect("tests");
    node.callers = (0..callers)
        .map(|index| cite("call", &format!("caller{index}.rs:3"), "call"))
        .collect();
    node.tests = (0..tests)
        .map(|index| cite("test", &format!("{}.rs:{}", kind, 40 + index), fields[7]))
        .collect();
    node.edges_exact = callers > 0 && tests > 0;
    // The reference is a private helper; every other row is API.
    node.public = fields[0] != "oracle";
    let chosen = (fields[8] != "-").then(|| fields[8].to_string());
    (
        node,
        chosen,
        fields[9].to_string(),
    )
}

#[test]
fn the_discernment_corpus_is_labelled_at_precision_one() {
    let corpus = include_str!("gold/discernment.tsv");
    let mut nodes = Vec::new();
    let mut rows = Vec::new();
    for line in corpus
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 10, "a corpus row has ten fields: {line}");
        let (node, chosen, want) = row(&fields);
        nodes.push(node);
        rows.push((fields[1].to_string(), chosen, want));
    }
    // The production implementation the oracle's test compares against.
    // The public implementations the references are compared with. The real
    // `mean_iou` has no in-tree production caller either; visibility is the
    // discriminator, not a caller.
    for name in ["fast", "mean_iou", "argmin"] {
        nodes.push(OperationNode {
            name: name.to_string(),
            file: "b.rs".to_string(),
            public: true,
            ..Default::default()
        });
    }
    let graph = OperationGraph { operations: nodes };

    let mut right = 0usize;
    let mut wrong = Vec::new();
    for (name, chosen, want) in &rows {
        let op = graph
            .operations
            .iter()
            .find(|op| &op.name == name)
            .expect("the row's operation");
        let got = match classify(op, &graph, chosen.as_deref()) {
            Verdict::Canonical => "canonical",
            Verdict::Suboptimal(_) => "suboptimal",
            Verdict::OracleRefused(_) => "oracle-refused",
            Verdict::Unfounded => "unfounded",
            Verdict::Contradicted(_) => "contradicted",
            Verdict::Undecided(_) => "undecided",
        };
        if got == want {
            right += 1;
        } else {
            wrong.push(format!("{name}: want {want}, got {got}"));
        }
    }
    let precision = right as f64 / rows.len() as f64;
    assert_eq!(rows.len(), 22, "four kinds, the real oracle, production and live rows, safety findings, suboptimal run_bot, and canonical transitions");
    assert_eq!(precision, 1.0, "{wrong:?}");
}
