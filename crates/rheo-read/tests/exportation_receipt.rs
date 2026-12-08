use rheo_read::query::prose::read_document;
use rheo_reason::spec::exportation;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_conjunctive_antecedent_exports() {
    let text = "If the sky is dark and the ground is wet, then the game is lost.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = exportation(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].condition, "the sky is dark");
    assert_eq!(
        derived[0].consequent,
        "the ground is wet -> the game is lost"
    );
    assert_eq!(derived[0].rule, "exportation");
}
