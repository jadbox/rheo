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

#[test]
fn a_negative_factive_frame_projects_the_positive() {
    for text in [
        "It is false that it is not raining.\n",
        "It's not the case that it is not raining.\n",
    ] {
        let doc = read_document("doc", text, &is_verb);
        assert!(
            doc.specs.iter().any(|spec| spec
                .effects
                .iter()
                .any(|effect| effect.kind == "predicate" && effect.object == "raining")),
            "{text}: {:?}",
            doc.specs
        );
    }
}

#[test]
fn a_contracted_inner_is_a_named_gap() {
    let doc = read_document(
        "doc",
        "It's not the case that it's not raining.\n",
        &is_verb,
    );
    assert!(
        doc.specs.is_empty(),
        "the contracted inner is unparsed: {:?}",
        doc.specs
    );
}
