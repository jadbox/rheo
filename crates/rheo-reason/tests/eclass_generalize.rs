//! S2.1b: e-class-aware generalization. Two terms the e-graph proves equal
//! generalize through their canonical representative; two terms it does not
//! prove equal are refused.

use rheo_reason::anti_unify::{apply, generalize, generalize_with};
use rheo_reason::core_ir::{Atom, CoreIR, Node};
use rheo_reason::egraph::{EGraph, Guards};

fn place(name: &str) -> CoreIR {
    CoreIR {
        node: Node::Atom(Atom::Place(name.to_string())),
        span: None,
    }
}

fn var(name: &str) -> CoreIR {
    CoreIR {
        node: Node::Atom(Atom::Var(name.to_string())),
        span: None,
    }
}

fn lit(text: &str) -> CoreIR {
    CoreIR {
        node: Node::Atom(Atom::Lit(text.to_string())),
        span: None,
    }
}

fn app(op: &str, args: Vec<CoreIR>) -> CoreIR {
    CoreIR {
        node: Node::App {
            op: op.to_string(),
            args,
        },
        span: None,
    }
}

/// The e-graph's canonical representative: add, saturate, extract the minimal
/// member of the term's e-class.
fn canonical(term: &CoreIR) -> CoreIR {
    let mut graph = EGraph::new();
    let root = graph.add(term);
    graph.saturate(
        Guards {
            stable_sort: true,
            pure_key: true,
            order_unobserved: true,
            pure_source: true,
        },
        8,
    );
    graph.extract(root).unwrap_or_else(|| term.clone())
}

#[test]
fn an_eclass_equivalent_pair_generalizes_only_through_the_canonicalizer() {
    let xs = place("xs");
    // The identity-map axiom: a map of x to x is its source under a pure source.
    let identity = app("map", vec![xs.clone(), var("0"), lit("0")]);
    assert!(generalize(&identity, &xs).is_none(), "no shared structure: refused");
    let generalization =
        generalize_with(&identity, &xs, &canonical).expect("the e-class makes them equal");
    assert_eq!(generalization.term, xs);
    assert_eq!(apply(&generalization.term, &generalization.left), canonical(&identity));
    assert_eq!(apply(&generalization.term, &generalization.right), canonical(&xs));
}

#[test]
fn a_non_app_node_survives_canonicalization() {
    let seq = CoreIR {
        node: Node::Seq(vec![app("f", vec![place("x")])]),
        span: None,
    };
    let canonical_seq = canonical(&seq);
    assert!(
        matches!(canonical_seq.node, Node::Seq(_)),
        "a non-App node is preserved, not collapsed to a literal: {canonical_seq:?}"
    );
    assert_eq!(canonical_seq, seq);
}

#[test]
fn a_non_equivalent_pair_is_refused() {
    let identity = app("map", vec![place("xs"), var("0"), lit("0")]);
    assert!(
        generalize_with(&identity, &place("ys"), &canonical).is_none(),
        "an unproved e-class is not a generalization"
    );
}
