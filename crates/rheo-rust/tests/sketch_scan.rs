//! S2.2a — the near-duplicate sketch scan.
//!
//! The exact duplicate quotient is exhausted. The scan is the `census`
//! projection (`census::sketch_scan`): it groups the workspace's bodies by their
//! `Spec` effect-kind sketch (spans, subjects, and literals dropped) from the
//! same explain pass as the census, and `op_coverage --sketch` prints it.
//!
//! The fixed pairs are the hermetic proofs: a sum and a count loop share one
//! `fold` with the step as a parameter; the three predicate totals share one
//! `fold` with the predicate; `error_count`/`warn_count` share one `count` with
//! the level. The scan is a diagnostic; a reusable function is warranted only
//! when the differing parts are 1-3 parameters, and the glue clusters are
//! `let/return` boilerplate.

use std::path::Path;

use rheo_reason::core_ir::{CoreIR, Node};

#[test]
fn a_two_sum_body_has_a_fusion_site_the_axiom_proves() {
    let source = "pub fn pair_sums(pairs: &[(f64, f64)]) -> (f64, f64) {\n    let sf: f64 = pairs.iter().map(|(f, _)| *f).sum();\n    let sr: f64 = pairs.iter().map(|(_, r)| *r).sum();\n    (sf, sr)\n}\n";
    let dir = std::env::temp_dir().join("rheo-census-fusion-sum");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(dir.join("src/lib.rs"), source).expect("lib");
    let facts = rheo_rust::census::bodies(&dir);
    let fact = facts
        .iter()
        .find(|fact| fact.name == "pair_sums")
        .expect("the two-sum body is accepted");
    let term = fact
        .fusion
        .as_ref()
        .expect("a two-sum run has a fusion site");
    assert!(term.key().contains("\"sum\""), "{}", term.key());
    let mut graph = rheo_reason::egraph::EGraph::new();
    let root = graph.add(term);
    assert_eq!(graph.saturate_fusion(fact.fusion_guards, 8), 1);
    let extracted = graph.extract(root).expect("extract");
    assert!(
        matches!(&extracted.node, Node::App { op, .. } if op == "fused"),
        "{extracted:?}"
    );
    assert_eq!(graph.extracted_profile(root).expect("profile").passes, 1);
}

#[test]
fn a_three_count_body_chains_to_one_fused_traversal() {
    let source = "pub fn counts3(rows: &[Row]) -> (usize, usize, usize) {\n    let a = rows.iter().filter(|row| row.a).count();\n    let b = rows.iter().filter(|row| row.b).count();\n    let c = rows.iter().filter(|row| row.c).count();\n    (a, b, c)\n}\n";
    let dir = std::env::temp_dir().join("rheo-census-fusion-chain");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(dir.join("src/lib.rs"), source).expect("lib");
    let facts = rheo_rust::census::bodies(&dir);
    let fact = facts
        .iter()
        .find(|fact| fact.name == "counts3")
        .expect("the three-count body is accepted");
    let term = fact
        .fusion
        .as_ref()
        .expect("a three-count run has a fusion site");
    let mut graph = rheo_reason::egraph::EGraph::new();
    let root = graph.add(term);
    assert!(graph.saturate_fusion(fact.fusion_guards, 8) >= 2);
    let extracted = graph.extract(root).expect("extract");
    assert!(
        matches!(&extracted.node, Node::App { op, args } if op == "fused" && args.len() == 4),
        "{extracted:?}"
    );
    assert_eq!(graph.extracted_profile(root).expect("profile").passes, 1);
}

#[test]
fn a_two_count_body_has_a_fusion_site_the_axiom_proves() {
    let source = "pub fn counts(rows: &[Row]) -> (usize, usize) {\n    let accepted = rows.iter().filter(|row| row.ok).count();\n    let rejected = rows.iter().filter(|row| !row.ok).count();\n    (accepted, rejected)\n}\n";
    let dir = std::env::temp_dir().join("rheo-census-fusion");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(dir.join("src/lib.rs"), source).expect("lib");
    let facts = rheo_rust::census::bodies(&dir);
    let fact = facts
        .iter()
        .find(|fact| fact.name == "counts")
        .expect("the two-count body is accepted");
    let term = fact
        .fusion
        .as_ref()
        .expect("a two-count run has a fusion site");
    let mut graph = rheo_reason::egraph::EGraph::new();
    let root = graph.add(term);
    assert_eq!(graph.saturate_fusion(fact.fusion_guards, 8), 1);
    let extracted = graph.extract(root).expect("extract");
    assert!(
        matches!(&extracted.node, Node::App { op, .. } if op == "fused"),
        "{extracted:?}"
    );
    assert_eq!(graph.extracted_profile(root).expect("profile").passes, 1);

    // The census glue Seq of quoted statements is not a fold pair, so the
    // axiom cannot fire on the body term itself.
    let core = rheo_rust::code_prose::core_of(source).expect("core");
    let mut raw = rheo_reason::egraph::EGraph::new();
    let raw_root = raw.add(&core);
    assert_eq!(raw.apply_banana_split(fact.fusion_guards), 0);
    assert!(
        !matches!(raw.extract(raw_root).expect("extract").node, Node::App { ref op, .. } if op == "fused")
    );
}

#[test]
fn a_sum_and_a_count_loop_share_the_fold_and_specialize_back() {
    let sum = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
    let count = "pub fn count_values(values: &[i64]) -> i64 {\n    let mut n = 0;\n    for value in values {\n        n += 1;\n    }\n    n\n}\n";
    let a = rheo_rust::code_prose::core_of(sum).expect("core");
    let b = rheo_rust::code_prose::core_of(count).expect("core");
    let g = rheo_reason::anti_unify::generalize(&a, &b).expect("the two folds share a skeleton");
    assert!(
        matches!(g.term.node, Node::Fold(_)),
        "the shared term is the fold, not a variable: {:?}",
        g.term
    );
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), a);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), b);
    println!("LGG fold shared; left and right specialize back");
}

#[test]
fn a_predicate_total_triad_generalizes_to_one_fold() {
    // A controlled S2.2a corpus: three domain totals that differ only in the
    // predicate. Each pair shares one `Fold` and leaves the predicate as a
    // metavariable; the reusable `total_where` is the specialization's target.
    let sources = [
        "pub fn europe_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.region == \"EU\").map(|o| o.amount).sum()\n}\n",
        "pub fn priority_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.priority >= 3).map(|o| o.amount).sum()\n}\n",
        "pub fn big_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.amount > 100).map(|o| o.amount).sum()\n}\n",
    ];
    let cores: Vec<CoreIR> = sources
        .iter()
        .map(|source| rheo_rust::code_prose::core_of(source).expect("core"))
        .collect();
    for i in 0..cores.len() {
        for j in (i + 1)..cores.len() {
            let g = rheo_reason::anti_unify::generalize(&cores[i], &cores[j])
                .expect("the three totals share one fold");
            assert!(matches!(g.term.node, Node::Fold(_)), "{:?}", g.term);
            assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), cores[i]);
            assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), cores[j]);
            let term = format!("{:?}", g.term);
            assert!(term.contains("filter_expr"), "{term}");
            assert!(term.contains("?0"), "the predicate is a parameter: {term}");
        }
    }
}

#[test]
fn a_count_level_pair_generalizes_to_one_fold() {
    // The real `rate-log` pair: `error_count` and `warn_count` differ only in
    // the level. One `count_level` replaces both; the predicate is the
    // parameter the LGG leaves behind.
    let error = "pub fn error_count(lines: &[Line]) -> usize {\n    lines.iter().filter(|line| line.level == Level::Error).count()\n}\n";
    let warn = "pub fn warn_count(lines: &[Line]) -> usize {\n    lines.iter().filter(|line| line.level == Level::Warn).count()\n}\n";
    let a = rheo_rust::code_prose::core_of(error).expect("core");
    let b = rheo_rust::code_prose::core_of(warn).expect("core");
    let g = rheo_reason::anti_unify::generalize(&a, &b).expect("the two counts share one fold");
    assert!(matches!(g.term.node, Node::Fold(_)), "{:?}", g.term);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), a);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), b);
    let term = format!("{:?}", g.term);
    assert!(term.contains("step: \"count\""), "{term}");
    assert!(term.contains("?0"), "the level is a parameter: {term}");
}

#[test]
fn a_predicate_and_value_pair_generalizes_to_one_fold() {
    // The 12-site order corpus: the predicate and the value column can differ
    // independently. A pair that differs in both leaves two metavariables and
    // specializes back; `total_by(orders, keep, value)` is the target.
    let eu = "pub fn eu_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.region == \"EU\").map(|o| o.amount).sum()\n}\n";
    let enterprise = "pub fn enterprise_eur_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.tier == \"enterprise\").map(|o| o.amount_eur).sum()\n}\n";
    let a = rheo_rust::code_prose::core_of(eu).expect("core");
    let b = rheo_rust::code_prose::core_of(enterprise).expect("core");
    let g = rheo_reason::anti_unify::generalize(&a, &b).expect("one fold, two parameters");
    assert!(matches!(g.term.node, Node::Fold(_)), "{:?}", g.term);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), a);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), b);
    let term = format!("{:?}", g.term);
    assert!(term.contains("?0"), "{term}");
    assert!(
        term.contains("?1"),
        "the value is the second parameter: {term}"
    );
}

fn fact(name: &str, source: &str, kinds: Vec<&'static str>) -> rheo_rust::census::BodyFact {
    let core = rheo_rust::code_prose::core_of(source).expect("core");
    rheo_rust::census::BodyFact {
        file: std::path::PathBuf::from(format!("{name}.rs")),
        name: name.to_string(),
        class: rheo_rust::census::Class::Operation("reduce"),
        key: Some(core.key()),
        ret: Some("i64".into()),
        owner: None,
        trait_impl: false,
        touches_private: false,
        cascade: None,
        chars: source.chars().count(),
        kinds,
        core: Some(core),
        site: None,
        guards: Default::default(),
        fusion: None,
        fusion_guards: Default::default(),
        source_lines: source.lines().count(),
        effects: rheo_rust::census::Effects::of(source),
        callees: Vec::new(),
    }
}

/// The effect set is read from the source: a sort of a borrowed vector is a
/// caller-visible ordering, and the shared helper that returns the first
/// element would change the caller's data.
#[test]
fn a_borrowed_order_is_an_effect() {
    use rheo_rust::census::Effects;
    let sorting = Effects::of(
        "pub fn f(items: &mut Vec<i64>) -> i64 { items.sort_by_key(|x| *x); *items.first().unwrap() }",
    );
    assert!(sorting.orders && sorting.mutates_input && sorting.can_panic);
    let reading = Effects::of("pub fn f(items: &[i64]) -> i64 { *items.iter().min().unwrap() }");
    assert!(!reading.orders && !reading.mutates_input && reading.can_panic);
}

#[test]
fn a_fold_cluster_is_a_candidate_and_a_guard_cluster_is_not() {
    // A domain skeleton (fold) is a reusable-function candidate: the LGG
    // restores both totals, the predicate is a parameter, and the call sites
    // shrink. This is the S2.2a shape.
    let totals = vec![
        fact(
            "eu_total",
            "pub fn eu_total(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.region == \"EU\")\n        .map(|o| o.amount)\n        .sum()\n}\n",
            vec!["reduce"],
        ),
        fact(
            "big_total",
            "pub fn big_total(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.amount > 100)\n        .map(|o| o.amount)\n        .sum()\n}\n",
            vec!["reduce"],
        ),
    ];
    let clusters = rheo_rust::census::sketch_scan(&totals);
    let receipt = clusters
        .iter()
        .find(|cluster| cluster.sketch == "reduce")
        .and_then(|cluster| cluster.receipt.as_ref())
        .expect("fold receipt");
    assert!(receipt.restores, "{receipt:?}");
    assert_eq!(receipt.skeleton, "fold", "{receipt:?}");
    assert!(receipt.domain, "{receipt:?}");
    assert!(
        receipt.params >= 1,
        "the predicate is a parameter: {receipt:?}"
    );
    assert!(receipt.saved_lines > 0, "{receipt:?}");
    assert!(receipt.delta_r_dist_bps >= 0, "{receipt:?}");
    assert!(receipt.candidate, "{receipt:?}");

    // A control skeleton (`Seq[return_if, value]`) is glue, not a domain
    // operation. The real guard cut measured +92 net lines (rule 224), so the
    // receipt must refuse it even though the LGG restores both members.
    let guards = vec![
        fact(
            "wood_pieces",
            "pub fn wood_pieces(&self) -> usize {\n    if self.wood_material == usize::MAX {\n        return 0;\n    }\n    self.wood_mesh(self.wood_material).len()\n}\n",
            vec!["retif", "return"],
        ),
        fact(
            "ceiling_triangles",
            "pub fn ceiling_triangles(&self) -> usize {\n    if self.ceiling_material == usize::MAX {\n        return 0;\n    }\n    self.ceiling_mesh(self.ceiling_material).iter().map(|p| p.triangles.len()).sum()\n}\n",
            vec!["retif", "return"],
        ),
    ];
    let clusters = rheo_rust::census::sketch_scan(&guards);
    let receipt = clusters
        .iter()
        .find(|cluster| cluster.sketch == "retif,return")
        .and_then(|cluster| cluster.receipt.as_ref())
        .expect("guard receipt");
    assert!(receipt.restores, "the guard LGG does restore: {receipt:?}");
    assert!(
        matches!(receipt.skeleton, "seq" | "branch"),
        "a control skeleton is glue: {receipt:?}"
    );
    assert!(
        !receipt.domain,
        "a control skeleton is not a domain operation"
    );
    assert!(!receipt.candidate, "{receipt:?}");
}

#[test]
fn a_projection_that_does_not_shrink_is_not_a_candidate() {
    // The real `filter,map` pair (`identifiers_of`/`literals_of`) projected
    // `saved=0` and the landed rewrite measured **+5** source lines: rustfmt
    // expanded the closure argument, so each call site grew. The receipt must
    // refuse a zero-or-negative projection; only a landing measures the delta.
    let short = vec![
        fact(
            "identifiers_of",
            "pub fn identifiers_of(toks: &[Token]) -> i64 {\n    toks.iter().filter(|t| t.is_id).map(|t| t.text).sum()\n}\n",
            vec!["reduce"],
        ),
        fact(
            "literals_of",
            "pub fn literals_of(toks: &[Token]) -> i64 {\n    toks.iter().filter(|t| t.is_literal).map(|t| t.text).sum()\n}\n",
            vec!["reduce"],
        ),
    ];
    let clusters = rheo_rust::census::sketch_scan(&short);
    let receipt = clusters
        .iter()
        .find(|cluster| cluster.sketch == "reduce")
        .and_then(|cluster| cluster.receipt.as_ref())
        .expect("fold receipt");
    assert!(receipt.restores, "{receipt:?}");
    assert_eq!(receipt.skeleton, "fold", "{receipt:?}");
    assert!(
        receipt.saved_lines <= 0,
        "the projection does not shrink: {receipt:?}"
    );
    assert!(
        !receipt.candidate,
        "a non-shrinking projection is refused: {receipt:?}"
    );
}

#[test]
fn a_net_negative_abstraction_is_refused() {
    // Two bodies differ in two distinctions (the filter predicate and the map
    // value) but save only one body: the abstraction adds as many distinctions
    // as it removes, so it is net-negative even though the call sites shrink.
    let a = "pub fn eu_amount(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.region == \"EU\")\n        .map(|o| o.amount)\n        .sum()\n}\n";
    let b = "pub fn big_value(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.amount > 100)\n        .map(|o| o.value)\n        .sum()\n}\n";
    let facts = vec![
        fact("eu_amount", a, vec!["reduce"]),
        fact("big_value", b, vec!["reduce"]),
    ];
    let clusters = rheo_rust::census::sketch_scan(&facts);
    let receipt = clusters
        .iter()
        .find(|cluster| cluster.sketch == "reduce")
        .and_then(|cluster| cluster.receipt.as_ref())
        .expect("fold receipt");
    assert!(receipt.restores, "{receipt:?}");
    assert_eq!(
        receipt.params, 2,
        "the predicate and the value are two distinctions: {receipt:?}"
    );
    assert!(receipt.delta_r_dist_bps < 0, "{receipt:?}");
    assert!(
        !receipt.candidate,
        "a net-negative abstraction is refused: {receipt:?}"
    );
}

#[test]
fn the_site_projection_lets_an_eclass_pair_restore() {
    let a_src = "pub fn ascending(items: &mut Vec<i64>) -> Option<i64> {\n    items.sort_by_key(|x| *x);\n    if let Some(x) = items.first() {\n        return Some(*x);\n    }\n    None\n}\n";
    // A pure tuple key: the sound `pure_key` guard refuses an operator
    // (`*x * 2`) because `min_by_key` evaluates a key a different number of
    // times. The pair still differs in one distinction, the key path.
    let b_src = "pub fn doubled(items: &mut Vec<i64>) -> Option<i64> {\n    items.sort_by_key(|x| (*x, 1));\n    if let Some(x) = items.first() {\n        return Some(*x);\n    }\n    None\n}\n";
    let mut a = fact("ascending", a_src, vec!["reduce"]);
    let (term, guards) = rheo_reason::optimize::site_term(a_src).expect("site a");
    a.site = Some(term);
    a.guards = guards;
    let mut b = fact("doubled", b_src, vec!["reduce"]);
    let (term, guards) = rheo_reason::optimize::site_term(b_src).expect("site b");
    b.site = Some(term);
    b.guards = guards;

    // Red-before: the body cores are quoted statement sequences, not the
    // e-graph site shape, so the pair is not a candidate.
    let mut plain_a = a.clone();
    plain_a.site = None;
    plain_a.guards = Default::default();
    let mut plain_b = b.clone();
    plain_b.site = None;
    plain_b.guards = Default::default();
    assert!(
        rheo_rust::census::reduction_receipt(&[plain_a, plain_b], "reduce")
            .is_none_or(|receipt| !receipt.candidate),
        "the quoted bodies do not generalize into a candidate"
    );

    // Green: both sites canonicalize to argmin(...), leaving the key as one
    // parameter, and the receipt is a candidate.
    let receipt = rheo_rust::census::reduction_receipt(&[a, b], "reduce").expect("receipt");
    assert!(receipt.restores, "{receipt:?}");
    assert_eq!(receipt.skeleton, "app", "{receipt:?}");
    assert_eq!(receipt.params, 1, "{receipt:?}");
    // The fixture sorts a borrowed `&mut` vector before taking the first
    // element: the projection restores, and the effect gate refuses the
    // hoist because the ordering is the caller's data.
    assert!(receipt.borrowed_order, "{receipt:?}");
    assert!(!receipt.candidate, "{receipt:?}");
}

/// S12.6: the census receipt and the inquiry agree on every measured
/// fixture — a Plan survivor exactly when `receipt.candidate`, and a named
/// disconnect otherwise. The inquiry decides from the receipt's fields as
/// data; it never re-measures.
fn inquiry_evidence(
    site: &str,
    receipt: &rheo_rust::census::ReductionReceipt,
) -> rheo_reason::inquiry::ReductionEvidence {
    rheo_reason::inquiry::ReductionEvidence {
        site: site.to_string(),
        skeleton: receipt.skeleton.to_string(),
        domain: receipt.domain,
        restores: receipt.restores,
        params: receipt.params,
        group: receipt.group,
        saved_lines: receipt.saved_lines,
        delta_r_dist_bps: receipt.delta_r_dist_bps,
    }
}

#[test]
fn the_code_inquiry_agrees_with_every_measured_receipt() {
    let cases: Vec<(&str, Vec<rheo_rust::census::BodyFact>, &str)> = vec![
        (
            "fold-candidate",
            vec![
                fact(
                    "eu_total",
                    "pub fn eu_total(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.region == \"EU\")\n        .map(|o| o.amount)\n        .sum()\n}\n",
                    vec!["reduce"],
                ),
                fact(
                    "big_total",
                    "pub fn big_total(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.amount > 100)\n        .map(|o| o.amount)\n        .sum()\n}\n",
                    vec!["reduce"],
                ),
            ],
            "reduce",
        ),
        (
            "no-shrink",
            vec![
                fact(
                    "identifiers_of",
                    "pub fn identifiers_of(toks: &[Token]) -> i64 {\n    toks.iter().filter(|t| t.is_id).map(|t| t.text).sum()\n}\n",
                    vec!["reduce"],
                ),
                fact(
                    "literals_of",
                    "pub fn literals_of(toks: &[Token]) -> i64 {\n    toks.iter().filter(|t| t.is_literal).map(|t| t.text).sum()\n}\n",
                    vec!["reduce"],
                ),
            ],
            "reduce",
        ),
        (
            "net-negative",
            vec![
                fact(
                    "eu_amount",
                    "pub fn eu_amount(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.region == \"EU\")\n        .map(|o| o.amount)\n        .sum()\n}\n",
                    vec!["reduce"],
                ),
                fact(
                    "big_value",
                    "pub fn big_value(orders: &[Order]) -> i64 {\n    orders\n        .iter()\n        .filter(|o| o.amount > 100)\n        .map(|o| o.value)\n        .sum()\n}\n",
                    vec!["reduce"],
                ),
            ],
            "reduce",
        ),
        (
            "guard-glue",
            vec![
                fact(
                    "wood_pieces",
                    "pub fn wood_pieces(&self) -> usize {\n    if self.wood_material == usize::MAX {\n        return 0;\n    }\n    self.wood_mesh(self.wood_material).len()\n}\n",
                    vec!["retif", "return"],
                ),
                fact(
                    "ceiling_triangles",
                    "pub fn ceiling_triangles(&self) -> usize {\n    if self.ceiling_material == usize::MAX {\n        return 0;\n    }\n    self.ceiling_mesh(self.ceiling_material).iter().map(|p| p.triangles.len()).sum()\n}\n",
                    vec!["retif", "return"],
                ),
            ],
            "retif,return",
        ),
    ];
    for (site, facts, sketch) in cases {
        let clusters = rheo_rust::census::sketch_scan(&facts);
        let receipt = clusters
            .iter()
            .find(|cluster| cluster.sketch == sketch)
            .and_then(|cluster| cluster.receipt.as_ref())
            .unwrap_or_else(|| panic!("{site}: receipt"));
        let outcome =
            rheo_reason::inquiry::reduction_code_inquiry(&inquiry_evidence(site, receipt));
        let planned = matches!(outcome, rheo_reason::inquiry::CodeOutcome::Plan { .. });
        assert_eq!(
            planned, receipt.candidate,
            "{site}: inquiry {outcome:?} vs receipt {receipt:?}"
        );
        if !planned {
            let disconnect = outcome.disconnect().expect("named disconnect");
            assert_eq!(
                disconnect.kind(),
                "missing_premise",
                "{site}: {disconnect:?}"
            );
        }
    }
}

#[test]
fn a_repeated_fold_pair_is_a_subterm_candidate() {
    // The sentence reader builds a Fold only when the chain is the whole
    // tail; a fold buried under a let/tail is quoted source text. So the
    // fold pair here is whole-body, differing only in the mapped value.
    let a = "pub fn total_a(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.region == \"EU\").map(|o| o.amount).sum()\n}\n";
    let b = "pub fn total_b(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.region == \"EU\").map(|o| o.value).sum()\n}\n";
    let facts = vec![
        fact("total_a", a, vec!["reduce"]),
        fact("total_b", b, vec!["reduce"]),
    ];
    let groups = rheo_rust::census::subterm_scan(&facts);
    let candidate = groups
        .iter()
        .find(|group| group.candidate && group.skeleton == "fold")
        .unwrap_or_else(|| panic!("expected a subterm candidate, got {groups:?}"));
    assert_eq!(candidate.skeleton, "fold", "{candidate:?}");
    assert_eq!(candidate.params, 1, "{candidate:?}");
    assert!(candidate.restores, "{candidate:?}");
    assert!(candidate.whole, "whole-body fold pair: {candidate:?}");

    // Quoted statement clauses are the sentence reader's fallback spelling,
    // not operations: no candidate may come from them.
    let glue = vec![
        fact(
            "g_a",
            "pub fn g_a(xs: &[i64]) -> i64 {\n    let y = xs.len();\n    y as i64\n}\n",
            vec!["bind", "return"],
        ),
        fact(
            "g_b",
            "pub fn g_b(xs: &[i64]) -> i64 {\n    let z = xs.is_empty();\n    if z { 0 } else { 1 }\n}\n",
            vec!["bind", "return"],
        ),
    ];
    let groups = rheo_rust::census::subterm_scan(&glue);
    assert!(
        groups.iter().all(|group| !group.candidate),
        "glue subterms are not candidates: {groups:?}"
    );
}

#[test]
fn the_workspace_sketch_scan_reports_its_clusters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates");
    let facts = rheo_rust::census::bodies(&root);
    let clusters = rheo_rust::census::sketch_scan(&facts);
    for cluster in clusters.iter().take(8) {
        let names: Vec<&str> = cluster
            .members
            .iter()
            .take(3)
            .map(|fact| fact.name.as_str())
            .collect();
        println!(
            "SCAN {} {} :: {:?}",
            cluster.members.len(),
            cluster.sketch,
            names
        );
    }
    assert!(
        clusters
            .iter()
            .any(|cluster| cluster.sketch.split(',').count() >= 2),
        "at least one multi-clause glue cluster"
    );
    assert!(
        clusters.iter().any(|cluster| cluster.operation),
        "at least one single-operation cluster"
    );
    assert!(
        clusters.iter().any(|cluster| cluster.receipt.is_some()),
        "at least one typed receipt"
    );
    for cluster in &clusters {
        if let Some(receipt) = &cluster.receipt
            && !receipt.domain
        {
            assert!(
                !receipt.candidate,
                "a control skeleton is never a candidate: {} {receipt:?}",
                cluster.sketch
            );
        }
    }
}
