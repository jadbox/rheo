use rheo_read::query::prose::read_document;
use rheo_reason::spec::{modus_tollens, modus_tollens_in};

fn is_verb(word: &str) -> bool {
    matches!(
        word,
        "am" | "can" | "crack" | "is" | "are" | "bark" | "detect" | "detects" | "raining"
    )
}

/// The Wikipedia *Modus tollens* page's own example: the dog argument. The
/// conditional is a subordinate clause, the second premise denies the
/// consequent, and the page's conclusion is a paraphrase of `not C`.
#[test]
fn a_natural_logic_page_argument_derives_by_modus_tollens() {
    let text = "If the dog detects an intruder, the dog will bark.\n\
                The dog did not bark.\n\
                Therefore, no intruder was detected by the dog.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_tollens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].rule, "modus tollens", "{derived:?}");
    assert_eq!(
        derived[0].condition, "the dog detects an intruder",
        "{derived:?}"
    );
    assert_eq!(derived[0].consequent, "not the dog detects an intruder");
    assert_eq!(derived[0].premise, "The dog did not bark.");
    assert_eq!(derived[0].rule_span.line, 1);
    assert_eq!(derived[0].premise_span.line, 2);
    // The page states the conclusion as a paraphrase, so the literal
    // `not C` is derived but not matched to the page's wording.
    assert!(!derived[0].stated, "{derived:?}");
}

#[test]
fn a_stated_conclusion_matches_its_own_negation() {
    let text = "If it is raining, then the ground is wet.\n\
                The ground is not wet.\n\
                Therefore, it is not raining.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_tollens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].rule, "modus tollens", "{derived:?}");
    assert_eq!(derived[0].consequent, "it is not raining");
    assert!(derived[0].stated, "{derived:?}");
}

/// Denying the antecedent (`not P`, therefore `not Q`) is invalid. The
/// assertion denies the condition, not the consequent, so no rule fires.
#[test]
fn denying_the_antecedent_derives_nothing() {
    let text = "If it is raining, the ground is wet.\n\
                It is not raining.\n\
                Therefore, the ground is not wet.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(
        modus_tollens(&doc.specs).is_empty(),
        "{:?}",
        modus_tollens(&doc.specs)
    );
}

/// A conclusion is what the argument derives, never a premise.
#[test]
fn a_conclusion_is_not_a_negative_premise() {
    let text = "If it is raining, the ground is wet.\n\
                \u{2234} The ground is not wet.\n";
    let doc = read_document("doc", text, &is_verb);
    assert!(
        modus_tollens(&doc.specs).is_empty(),
        "{:?}",
        modus_tollens(&doc.specs)
    );
}

#[test]
fn a_premise_from_another_paragraph_is_not_used() {
    let text = "If it is raining, then the ground is wet.\n\nThe ground is not wet.\n";
    let doc = read_document("doc", text, &is_verb);
    assert_eq!(modus_tollens(&doc.specs).len(), 1);
    let scoped = modus_tollens_in(&doc.specs, |a, b| doc.same_block(a, b));
    assert!(scoped.is_empty(), "{scoped:?}");
}

#[test]
fn a_repeated_negative_rule_is_one_derivation() {
    let text = "If the dog detects an intruder, the dog will bark.\n\
                If the dog detects an intruder, the dog will bark.\n\
                The dog did not bark.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_tollens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].rule, "modus tollens");
}

#[test]
fn the_two_forms_are_counted_separately() {
    let text = "If the dog detects an intruder, the dog will bark.\n\
                The dog did not bark.\n\
                \n\
                If it is raining, the ground is wet.\n\
                It is raining.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_tollens(&doc.specs);
    assert_eq!(derived.len(), 2, "{derived:?}");
    assert_eq!(
        derived.iter().filter(|d| d.rule == "modus tollens").count(),
        1,
        "{derived:?}"
    );
    assert_eq!(
        derived.iter().filter(|d| d.rule == "modus ponens").count(),
        1,
        "{derived:?}"
    );
}

/// The Undivided Universe's B29 argument (p244): "in order to be consistent
/// this would require that j° be positive definite ... j° ... is not, in
/// general, positive definite ... this approach cannot be made consistent."
/// The purpose-conditional and the factive frame project the two premises; the
/// negation of the consequent denies the condition.
#[test]
fn the_undivided_b29_argument_derives_by_modus_tollens() {
    let text = "But, as we have already pointed out in chapter 10, section 10.4, \
                in order to be consistent this would require that j° be positive \
                definite. However, it is clear that j° as given in (11.2) is not, \
                in general, positive definite. Thus if the energy is well defined \
                and positive, j° is positive while if it is negative, then jO is \
                also negative. It is therefore already clear that this approach \
                cannot be made consistent.";
    let is_verb = |word: &str| {
        matches!(
            word,
            "pointed"
                | "be"
                | "require"
                | "given"
                | "is"
                | "are"
                | "made"
                | "would"
                | "cannot"
                | "can"
        )
    };
    let doc = read_document("doc", text, &is_verb);
    let derived = modus_tollens(&doc.specs);
    assert_eq!(derived.len(), 1, "{derived:?}");
    assert_eq!(derived[0].rule, "modus tollens", "{derived:?}");
    assert_eq!(derived[0].condition, "be consistent", "{derived:?}");
    assert!(
        derived[0].consequent.contains("not"),
        "the conclusion denies the condition: {derived:?}"
    );
    assert!(
        derived[0].premise.contains("positive definite"),
        "the premise denies the consequent: {derived:?}"
    );
}
