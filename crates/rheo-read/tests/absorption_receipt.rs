use rheo_read::query::prose::read_document;
use rheo_reason::spec::absorption;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_conditional_absorbs_its_antecedent() {
    let text = "If the sky is dark, then the ground is wet.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = absorption(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].condition, "the sky is dark");
    assert_eq!(
        derived[0].consequent,
        "the sky is dark and the ground is wet"
    );
    assert_eq!(derived[0].rule, "absorption");
}
