use rheo_read::query::prose::read_document;
use rheo_reason::spec::{modus_ponens, modus_ponens_in};

fn is_verb(word: &str) -> bool {
    matches!(word, "is" | "will" | "go")
}

#[test]
fn a_conclusion_marker_is_a_clause_boundary_and_not_the_subject() {
    let text = "It is raining outside.\nIf it is raining outside, then Jenny is miserable.\n∴ Jenny is miserable.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_ponens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].consequent, "Jenny is miserable", "{derived:?}");
    assert_eq!(derived[0].premise, "It is raining outside.", "{derived:?}");
    assert_eq!(derived[0].rule_span.line, 2);
    assert_eq!(derived[0].premise_span.line, 1);
    assert!(derived[0].stated);
}

#[test]
fn an_invalid_affirming_the_consequent_derives_nothing() {
    // The conclusion is `\u2234 The driver did it`; it is not a premise, and the
    // assertion `The maid didn't do it` does not satisfy the conditional.
    let text = "If the driver did it, the maid didn't do it.\nThe maid didn't do it.\n∴ The driver did it.\n";
    let doc = read_document("doc", text, &|word| matches!(word, "did" | "do"));
    let derived = modus_ponens(&doc.specs);
    assert!(derived.is_empty(), "{derived:?}");
}

#[test]
fn a_written_therefore_marks_the_conclusion() {
    let text = "If today is Tuesday, then John will go to work.\nToday is Tuesday.\nTherefore, John will go to work.\n";
    let doc = read_document("doc", text, &|word| matches!(word, "is" | "will" | "go"));
    let derived = modus_ponens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].consequent, "John will go to work", "{derived:?}");
    assert!(derived[0].stated);
}

#[test]
fn a_written_so_marks_the_conclusion() {
    let text = "If today is Tuesday, then John will go to work.\nToday is Tuesday.\nSo, John will go to work.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_ponens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert!(derived[0].stated, "{derived:?}");
}

#[test]
fn a_premise_from_another_paragraph_is_not_used() {
    // The conditional is in one argument; the assertion is in another passage.
    // The document-wide scan still finds it; the argument scope refuses it.
    let text = "If it is raining outside, then Jenny is miserable.\n\nIt is raining outside.\n";
    let doc = read_document("doc", text, &is_verb);
    assert_eq!(modus_ponens(&doc.specs).len(), 1);
    let scoped = modus_ponens_in(&doc.specs, |a, b| doc.same_block(a, b));
    assert!(scoped.is_empty(), "{scoped:?}");
}

#[test]
fn a_repeated_rule_is_one_derivation() {
    let text = "The dragon is awake.\nIf the dragon is awake, then the princess is hiding.\nIf the dragon is awake, then the princess is hiding.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_ponens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(
        derived[0].consequent, "the princess is hiding",
        "{derived:?}"
    );
    assert!(!derived[0].stated);
}
