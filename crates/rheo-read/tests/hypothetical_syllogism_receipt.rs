use rheo_read::query::prose::read_document;
use rheo_reason::spec::hypothetical_syllogism_in;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_pure_chain_derives_the_conditional() {
    let text = "If the sky is dark, then the ground is wet.\nIf the ground is wet, then the game is lost.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = hypothetical_syllogism_in(&doc.specs, |a, b| doc.same_block(a, b));
    assert_eq!(derived.len(), 1, "{derived:?}");
    let d = &derived[0];
    assert_eq!(d.condition, "the sky is dark", "{derived:?}");
    assert_eq!(d.premise, "the ground is wet", "{derived:?}");
    assert_eq!(d.consequent, "the game is lost", "{derived:?}");
    assert_eq!(d.rule, "hypothetical syllogism");
    assert!(!d.stated);
    assert_eq!(d.premise_span.line, 1, "{derived:?}");
    assert_eq!(d.rule_span.line, 2, "{derived:?}");
}

#[test]
fn a_stated_conditional_conclusion_is_marked() {
    let text = "If the sky is dark, then the ground is wet.\nIf the ground is wet, then the game is lost.\nTherefore, if the sky is dark, then the game is lost.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = hypothetical_syllogism_in(&doc.specs, |a, b| doc.same_block(a, b));
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert!(derived[0].stated, "{derived:?}");
}

#[test]
fn a_mismatched_middle_derives_nothing() {
    let text = "If the sky is dark, then the ground is wet.\nIf the game is lost, then the crowd is sad.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(
        hypothetical_syllogism_in(&doc.specs, |a, b| doc.same_block(a, b)).is_empty()
    );
}

#[test]
fn a_chain_across_paragraphs_is_refused_by_scope() {
    let text = "If the sky is dark, then the ground is wet.\n\nIf the ground is wet, then the game is lost.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(hypothetical_syllogism_in(&doc.specs, |a, b| doc.same_block(a, b)).is_empty());
}
