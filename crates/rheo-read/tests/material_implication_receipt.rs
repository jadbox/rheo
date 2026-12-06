use rheo_read::query::prose::read_document;
use rheo_reason::spec::material_implication;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_negated_disjunct_gives_the_conditional() {
    let text = "Either the sky is not dark or the ground is wet.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = material_implication(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].condition, "the sky is dark");
    assert_eq!(derived[0].consequent, "the ground is wet");
    assert_eq!(derived[0].rule, "material implication");
}
