use rheo_read::query::prose::read_document;
use rheo_reason::spec::destructive_dilemma_in;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_negative_disjunction_derives_the_destructive_dilemma() {
    let text = "If the sky is dark, then the ground is wet.\nIf the game is on, then the crowd is loud.\nEither the ground is not wet or the crowd is not loud.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = destructive_dilemma_in(&doc.specs, |a, b| doc.same_block(a, b));
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(
        derived[0].consequent,
        "not the sky is dark or not the game is on"
    );
    assert_eq!(derived[0].extra_spans.len(), 1);
    assert_eq!(derived[0].rule, "destructive dilemma");
}

#[test]
fn a_positive_disjunction_is_not_destructive() {
    let text = "If the sky is dark, then the ground is wet.\nIf the game is on, then the crowd is loud.\nEither the ground is wet or the crowd is loud.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(destructive_dilemma_in(&doc.specs, |a, b| doc.same_block(a, b)).is_empty());
}
