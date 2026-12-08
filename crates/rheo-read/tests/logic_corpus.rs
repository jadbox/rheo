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
    // Only asserting rules can commit the invalid forms. Absorption,
    // contraposition, and exportation derive **conditionals**
    // (`A -> (A and B)`, `not B -> not A`), so their `consequent` is not an
    // asserted conclusion.
    let asserting = |d: &Derivation| matches!(d.rule, "modus ponens" | "modus tollens");
    assert!(
        !derived
            .iter()
            .any(|d| asserting(d) && d.consequent.to_lowercase().contains("lincoln will not die")),
        "denying the antecedent derived: {derived:?}"
    );
    assert!(
        !derived
            .iter()
            .any(|d| asserting(d) && d.consequent.to_lowercase().contains("the driver did it")),
        "affirming the consequent derived: {derived:?}"
    );
    // The two forallx disjunctions are elliptical (`Either the butler or the
    // gardener did it`, `Either Elizabeth is in Massachusetts or in DC`): one
    // disjunct has no verb, so `split_disjunction` refuses by name rather than
    // reconstructing the elided subject or predicate.
    let ds = derived
        .iter()
        .filter(|d| d.rule == "disjunctive syllogism")
        .count();
    assert_eq!(
        ds, 0,
        "an elliptical disjunct is a named boundary, not a guess: {derived:?}"
    );
}

/// A full-clause disjunction is clean: both disjuncts carry a verb, and the
/// negative premise matches one, so the other derives.
#[test]
fn a_full_clause_disjunctive_syllogism_derives() {
    let text = "Either the butler is guilty or the gardener is guilty. \
                The butler is not guilty. Therefore, the gardener is guilty.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = rheo_reason::spec::derivations(&doc.specs);
    let ds: Vec<_> = derived
        .iter()
        .filter(|d| d.rule == "disjunctive syllogism")
        .collect();
    assert_eq!(ds.len(), 1, "{derived:?}");
    assert!(
        ds[0].consequent.to_lowercase().contains("gardener"),
        "{derived:?}"
    );
}

/// The other order: `not B` gives `A`.
#[test]
fn a_disjunctive_syllogism_derives_the_other_disjunct() {
    let text = "Either the butler is guilty or the gardener is guilty. \
                The gardener is not guilty. Therefore, the butler is guilty.\n";
    let doc = read_document("doc", text, &is_verb);
    let derived = rheo_reason::spec::derivations(&doc.specs);
    let ds: Vec<_> = derived
        .iter()
        .filter(|d| d.rule == "disjunctive syllogism")
        .collect();
    assert_eq!(ds.len(), 1, "{derived:?}");
    assert!(
        ds[0].consequent.to_lowercase().contains("butler"),
        "{derived:?}"
    );
}

#[test]
fn a_pronoun_conclusion_is_stated() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let wordnet = rheo_read::wordnet::WordNet::load_cached(
        &dir,
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    let text = "If Jane is smart then she is fast.\nJane is smart.\nTherefore, Jane is fast.\nIf Hilary has won the election, then she is in the White House.\nShe is not in the White House.\nTherefore, she has not won the election.\n";
    let report = rheo_read::ops::compact_prose(
        text,
        &wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )
    .expect("compact");
    let jane = report
        .derivations
        .iter()
        .find(|derivation| {
            derivation.rule == "modus ponens"
                && derivation.consequent.to_lowercase().contains("she is fast")
        })
        .expect("the Jane modus ponens derivation");
    assert!(jane.stated, "{:?}", report.derivations);
    let hilary = report
        .derivations
        .iter()
        .find(|derivation| {
            derivation.rule == "modus tollens"
                && derivation
                    .consequent
                    .to_lowercase()
                    .contains("not won the election")
        })
        .expect("the Hilary modus tollens derivation");
    assert!(hilary.stated, "{:?}", report.derivations);
}
