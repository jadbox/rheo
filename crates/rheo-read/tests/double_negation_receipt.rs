use rheo_read::query::prose::read_document;
use rheo_reason::spec::double_negation;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_double_negation_gives_the_positive_claim() {
    let text = "It is not not raining.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = double_negation(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].premise, "It is not not raining");
    assert_eq!(derived[0].consequent, "It is raining");
    assert_eq!(derived[0].rule, "double negation");
}
