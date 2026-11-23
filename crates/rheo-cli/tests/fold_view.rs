//! Fold/unfold proof projection: rule schemas are the implicate view; the
//! ground proof DAG is the explicate cut. Folding must cover every rule node
//! exactly once and cuts must keep the full premise closure.

#[path = "../../../tests/common/mod.rs"]
mod common;

use common::gold::atom;
use rheo_reason::fold::FoldView;
use rheo_reason::proof::Support;
use rheo_reason::trace::{ObservedEffect, Trace, learn};
use rheo_reason::{Answer, evaluate, parse_program};

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}
use std::process::Command;
use std::time::Instant;

fn evaluate_fixture(name: &str) -> rheo_reason::Knowledge {
    let path = root().join(name);
    let source = std::fs::read_to_string(path).expect("fixture reads");
    evaluate(&parse_program(&source).expect("fixture parses")).expect("fixture evaluates")
}

#[test]
fn folds_cover_every_rule_node_and_unfold_exactly() {
    let rust = evaluate_fixture("tests/gold/rust-ownership.rhl");
    let view = FoldView::build(&rust).expect("rust folds");
    let rule_nodes: Vec<usize> = rust
        .proofs
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| matches!(node.support, Support::Rule { .. }).then_some(index))
        .collect();
    assert!(!rule_nodes.is_empty());
    assert_eq!(
        view.rule_nodes(),
        rule_nodes.iter().copied().collect(),
        "every rule node belongs to exactly one fold"
    );
    assert_eq!(view.folds.len(), 8, "eight rule schemas");

    let ground_bytes: usize = rule_nodes
        .iter()
        .map(|node| rust.proofs.render(*node).len())
        .sum();
    let folded_bytes = view.render().len();
    assert!(
        folded_bytes < ground_bytes,
        "folded render {folded_bytes} < ground {ground_bytes}"
    );

    let cut = view
        .cut_by_predicate(&rust, "rejected")
        .expect("rejected cut");
    cut.verify(&rust).expect("rejected cut verifies");
    assert!(!cut.roots.is_empty());
    assert!(cut.nodes.len() >= cut.roots.len());
    assert!(cut.folds.iter().all(|fold| fold.partial));

    let query = atom("accepted(s2)");
    let cut = view
        .cut_by_query(&rust, &query, usize::MAX)
        .expect("accepted query cut");
    cut.verify(&rust).expect("query cut verifies");
    let Answer::Proven { root, .. } = rust.answer(&query) else {
        panic!("accepted(s2) is not proven");
    };
    assert!(cut.roots.contains(&root));

    assert!(view.cut_by_predicate(&rust, "missing_predicate").is_err());
    println!(
        "fold view: rust folds={} rule_nodes={} ground_bytes={} folded_bytes={} cut_nodes={}",
        view.folds.len(),
        rule_nodes.len(),
        ground_bytes,
        folded_bytes,
        cut.nodes.len()
    );
}

#[test]
fn dzogchen_folds_and_cuts_are_exact() {
    let dzogchen = evaluate_fixture("tests/gold/dzogchen-paths.rhl");
    let view = FoldView::build(&dzogchen).expect("dzogchen folds");
    assert_eq!(view.folds.len(), 3, "three canonical rules");
    let rule_nodes = dzogchen
        .proofs
        .nodes
        .iter()
        .filter(|node| matches!(node.support, Support::Rule { .. }))
        .count();
    assert_eq!(view.rule_nodes().len(), rule_nodes);

    let cut = view
        .cut_by_predicate(&dzogchen, "scoped_claim")
        .expect("scoped claim cut");
    cut.verify(&dzogchen).expect("scoped claim cut verifies");

    let query = atom("scoped_claim(a, c_five_paths, s_dzogchen)");
    let cut = view
        .cut_by_query(&dzogchen, &query, usize::MAX)
        .expect("scoped claim query cut");
    cut.verify(&dzogchen).expect("query cut verifies");
    assert!(
        cut.folds
            .iter()
            .any(|fold| fold.head_pred == "scoped_claim")
    );
    println!(
        "fold view: dzogchen folds={} rule_nodes={} cut_nodes={}",
        view.folds.len(),
        rule_nodes,
        cut.nodes.len()
    );
}

#[test]
fn folds_scale_on_ten_thousand_facts() {
    let facts = 10_000usize;
    let mut input = String::from("pred edge(agent, agent).\npred two_hop(agent, agent).\n");
    for i in 0..facts {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");
    let program = parse_program(&input).expect("scale fixture parses");
    let knowledge = evaluate(&program).expect("scale fixture evaluates");
    let started = Instant::now();
    let view = FoldView::build(&knowledge).expect("scale folds");
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(view.folds.len(), 1, "one rule schema");
    assert_eq!(view.folds[0].instances.len(), facts - 1);
    let rule_nodes = knowledge
        .proofs
        .nodes
        .iter()
        .filter(|node| matches!(node.support, Support::Rule { .. }))
        .count();
    assert_eq!(view.rule_nodes().len(), rule_nodes);
    println!(
        "fold view: 10k facts folds={} instances={} build_ms={elapsed:.3}",
        view.folds.len(),
        view.folds[0].instances.len()
    );
}

#[test]
fn fold_cli_prints_the_selected_cut() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let fixture = root().join("tests/gold/dzogchen-paths.rhl");
    let output = Command::new(binary)
        .arg("fold")
        .arg(&fixture)
        .arg("--predicate")
        .arg("scoped_claim")
        .output()
        .expect("fold command runs");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("cut roots=13"), "{stdout}");
    assert!(stdout.contains("scoped_claim"), "{stdout}");
    assert!(stdout.contains("(partial)"), "{stdout}");
}

#[test]
fn a_learned_action_law_is_admitted_into_the_fold_view() {
    let trace = |name: &str| {
        format!(
            "goal\thtml5_video_page\nname\t{name}\nvalid\t1\nstep\twrite_video\tprintf '<video controls src=movie.mp4></video>' > index.html\tc_cwd_site,c_dir_site\tc_file_index:file:site/index.html\tcookbook:p103\n"
        )
    };
    let traces = vec![
        Trace::parse(&trace("one")).unwrap(),
        Trace::parse(&trace("two")).unwrap(),
    ];
    let laws = learn(&traces);
    assert_eq!(laws.len(), 1);
    assert_eq!(
        laws[0].instances,
        vec!["one".to_string(), "two".to_string()]
    );
    let rust = evaluate_fixture("tests/gold/rust-ownership.rhl");
    let view = FoldView::build(&rust).unwrap().admit(&laws[0]);
    assert_eq!(view.actions.len(), 1);
    assert_eq!(view.actions[0].action, "write_video");
    assert_eq!(view.actions[0].support, 2);
    assert!(view.render().contains("action write_video"));
    // Keep the type visible in this test: the learned effect is a directory.
    let effect = ObservedEffect {
        condition: "c_file_index".to_string(),
        kind: "file".to_string(),
        value: "site/index.html".to_string(),
    };
    assert_eq!(
        view.actions[0].effects,
        vec!["c_file_index:file:site/index.html"]
    );
    assert_eq!(effect.kind, "file");
    assert_eq!(
        view.actions[0].spans.iter().next().unwrap(),
        "cookbook:p103"
    );
    println!(
        "fold view action: {} instances={} support={}",
        view.actions[0].action,
        view.actions[0].instances.len(),
        view.actions[0].support
    );
}
