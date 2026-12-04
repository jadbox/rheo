//! One proof-graph implementation.
//!
//! A shared branch appends nodes to the base graph's id space via
//! `ProofGraph::with_base`; it is not a second body. Red before the cut: two
//! `fn add_fact` and two `fn add_rule` bodies across `proof.rs` and
//! `overlay.rs`. Green after: one of each, and no `OverlayProofs`.

const PROOF: &str = include_str!("../src/proof.rs");
const OVERLAY: &str = include_str!("../src/overlay.rs");

fn count(source: &str, needle: &str) -> usize {
    source.matches(needle).count()
}

#[test]
fn one_proof_graph_implementation() {
    let add_fact = count(PROOF, "fn add_fact(") + count(OVERLAY, "fn add_fact(");
    let add_rule = count(PROOF, "fn add_rule(") + count(OVERLAY, "fn add_rule(");
    let render_into = count(PROOF, "fn render_into(") + count(OVERLAY, "fn render_into(");
    let duplicate_struct =
        count(PROOF, "struct OverlayProofs") + count(OVERLAY, "struct OverlayProofs");
    eprintln!(
        "one proof graph: add_fact={add_fact}, add_rule={add_rule}, \
         render_into={render_into}, OverlayProofs={duplicate_struct} \
         (red before: 2, 2, 2, 1)"
    );
    assert_eq!(add_fact, 1, "duplicate `add_fact` bodies: {add_fact}");
    assert_eq!(add_rule, 1, "duplicate `add_rule` bodies: {add_rule}");
    assert_eq!(
        render_into, 1,
        "duplicate `render_into` bodies: {render_into}"
    );
    assert_eq!(
        duplicate_struct, 0,
        "the overlay carries its own proof struct"
    );
}
