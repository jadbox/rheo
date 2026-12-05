use rheo_read::query::prose::read_document;
use rheo_reason::spec::derivations;

fn is_verb(word: &str) -> bool {
    matches!(
        word,
        "is" | "detected" | "implies" | "means" | "shows" | "entails" | "changes"
    )
}

fn demonstrative(text: &str) -> Vec<rheo_reason::spec::Derivation> {
    let doc = read_document("doc", text, &is_verb);
    derivations(&doc.specs)
        .into_iter()
        .filter(|d| d.rule == "demonstrative implication")
        .collect()
}

/// `This implies that S` takes the nearest complete claim as its antecedent:
/// the page states the implication, and the engine follows it to `S`.
#[test]
fn a_demonstrative_implication_follows_the_nearest_claim() {
    let text = "The particle is detected.\nThis implies that the field is real.\n";
    let d = demonstrative(text);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!(d[0].condition, "The particle is detected", "{d:?}");
    assert_eq!(d[0].consequent, "the field is real", "{d:?}");
    assert_eq!(d[0].rule_span.line, 2);
    assert_eq!(d[0].premise_span.line, 1);
}

/// A relative-clause fragment is not a claim, so `this` has no antecedent.
#[test]
fn a_fragment_antecedent_is_refused() {
    let text = "that it too changes continuously.\nThis implies that the field is real.\n";
    assert!(demonstrative(text).is_empty(), "{:?}", demonstrative(text));
}

/// Two demonstrative implications in a row do not chain off each other.
#[test]
fn a_demonstrative_implication_is_not_its_own_antecedent() {
    let text = "This implies that the field is real.\nThis means that the theory is sound.\n";
    assert!(demonstrative(text).is_empty(), "{:?}", demonstrative(text));
}
