use rheo_read::query::prose::read_document;
use rheo_reason::spec::constructive_dilemma_in;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_dilemma_cites_three_spans() {
    let text = "Either the sky is dark or the ground is wet.\nIf the sky is dark, then the game is lost.\nIf the ground is wet, then the crowd is sad.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = constructive_dilemma_in(&doc.specs, |a, b| doc.same_block(a, b));
    assert_eq!(derived.len(), 1, "{derived:?}");
    let d = &derived[0];
    assert_eq!(d.condition, "Either the sky is dark or the ground is wet");
    assert_eq!(d.consequent, "the game is lost or the crowd is sad");
    assert_eq!(d.rule, "constructive dilemma");
    assert_eq!(d.extra_spans.len(), 1, "{derived:?}");
}

#[test]
fn a_missing_branch_derives_nothing() {
    let text = "Either the sky is dark or the ground is wet.\nIf the sky is dark, then the game is lost.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(constructive_dilemma_in(&doc.specs, |a, b| doc.same_block(a, b)).is_empty());
}

#[test]
fn a_cross_block_dilemma_is_refused() {
    let text = "Either the sky is dark or the ground is wet.\n\nIf the sky is dark, then the game is lost.\nIf the ground is wet, then the crowd is sad.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(constructive_dilemma_in(&doc.specs, |a, b| doc.same_block(a, b)).is_empty());
}

#[test]
fn an_or_both_disjunction_still_derives_the_dilemma() {
    let text = "Either the sky is dark, or the ground is wet, or both.\nIf the sky is dark, then the game is lost.\nIf the ground is wet, then the crowd is sad.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = constructive_dilemma_in(&doc.specs, |a, b| doc.same_block(a, b));
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(
        derived[0].consequent,
        "the game is lost or the crowd is sad"
    );
}
