use rheo_read::query::prose::read_document;
use rheo_reason::spec::contraposition;

fn is_verb(word: &str) -> bool {
    word == "is"
}

#[test]
fn a_conditional_contraposes() {
    let text = "If the sky is dark, then the ground is wet.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = contraposition(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].condition, "not the ground is wet");
    assert_eq!(derived[0].premise, "the ground is wet");
    assert_eq!(derived[0].consequent, "not the sky is dark");
    assert_eq!(derived[0].rule, "contraposition");
    assert!(!derived[0].stated);
    assert_eq!(derived[0].premise_span.line, 1);
}

#[test]
fn a_negative_conditional_is_not_contraposed() {
    let text = "If the sky is not dark, then the ground is wet.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(contraposition(&doc.specs).is_empty());
}

#[test]
fn a_long_fragment_is_not_contraposed() {
    let text = "If the sky is dark, then the ground is wet and the game is lost and the crowd is sad and the referee is angry and the players are tired and the coach is worried and the fans are restless and the lights are bright and the grass is damp and the air is cold and the night is long.
";
    let doc = read_document("doc", text, &is_verb);
    assert!(contraposition(&doc.specs).is_empty());
}
