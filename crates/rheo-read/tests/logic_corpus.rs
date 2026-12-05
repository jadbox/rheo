use rheo_read::query::prose::read_document;
use rheo_reason::spec::Derivation;

fn is_verb(word: &str) -> bool {
    matches!(
        word,
        "is" | "are"
            | "has"
            | "won"
            | "ends"
            | "pull"
            | "die"
            | "need"
            | "get"
            | "smart"
            | "fast"
            | "do"
            | "did"
            | "be"
    )
}

/// Ten natural-language arguments from forallx Calgary (CC BY 4.0). The
/// corpus asserts its premises and conclusions; three are valid modus
/// ponens/tollens, two are the invalid forms, and five need a law the
/// fragment does not have (disjunction, definition, a class syllogism, and an
/// unconnected conclusion).
#[test]
fn the_forallx_arguments_derive_the_valid_forms() {
    let text = include_str!("gold/logic-forallx-arguments.md");
    let doc = read_document("forallx", text, &is_verb);
    let derived: Vec<Derivation> = rheo_reason::spec::derivations(&doc.specs);
    let mp = derived.iter().filter(|d| d.rule == "modus ponens").count();
    let mt = derived.iter().filter(|d| d.rule == "modus tollens").count();
    println!(
        "forallx derivations: {} ({} modus ponens, {} modus tollens)",
        derived.len(),
        mp,
        mt
    );
    for d in &derived {
        println!("  [{}] {} => {}", d.rule, d.condition, d.consequent);
    }
    assert_eq!(
        mp, 1,
        "the comma-less `If Jane is smart then ...`: {derived:?}"
    );
    assert_eq!(mt, 2, "two modus tollens: {derived:?}");
    // The invalid forms must derive nothing: denying the antecedent and
    // affirming the consequent.
    assert!(
        !derived
            .iter()
            .any(|d| d.consequent.to_lowercase().contains("lincoln will not die")),
        "denying the antecedent derived: {derived:?}"
    );
    assert!(
        !derived
            .iter()
            .any(|d| d.consequent.to_lowercase().contains("the driver did it")),
        "affirming the consequent derived: {derived:?}"
    );
}
