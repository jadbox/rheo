//! Multi-predicate definition discovery: a declared cue table selects the
//! predicate, several real definitions build one gate, and a held-out family
//! maps to each predicate while unlisted values refuse.

use rheo_reason::translator::{
    DefinitionCues, DefinitionalGate, Lexicon, Schema, Translation, discover_definition_with_cues,
    translate, translate_open,
};

const CUES: &str = "\
names\tnames
store\tstores
is followed by\tfollowed_by
are collected into\tcollected_into
are gathered into\tgathered_into
are grouped into\tgrouped_into
are used in\tused_in
are combined into\tcombined_into
";

/// Real sentences from *The Go Programming Language*, ch. 2.
const DEFINITIONS: &[(&str, &str)] = &[
    (
        "A declaration names a program entity and specifies some or all of its properties.",
        "go:p47",
    ),
    ("Variables store values.", "go:p46"),
    (
        "The package declaration is followed by any import declarations, and then a sequence of package-level declarations of types, variables, constants, and functions, in any order.",
        "go:p47",
    ),
    (
        "Basic types are collected into aggregates like arrays and structs.",
        "go:p46",
    ),
    (
        "Functions are gathered into source files and packages.",
        "go:p46",
    ),
    (
        "Statements are grouped into functions for isolation and reuse.",
        "go:p46",
    ),
    (
        "Expressions are used in statements whose execution order is determined by control-flow statements like if and for.",
        "go:p46",
    ),
    (
        "Simple expressions are combined into larger ones with operations like addition and subtraction.",
        "go:p46",
    ),
];

const POSITIVES: &[(&str, &str)] = &[
    (
        "var_decl names a program entity and specifies some or all of its properties.",
        "names",
    ),
    ("vars store values.", "stores"),
    (
        "package_decl is followed by any import declarations, and then a sequence of package-level declarations of types, variables, constants, and functions, in any order.",
        "followed_by",
    ),
    (
        "types are collected into aggregates like arrays and structs.",
        "collected_into",
    ),
    (
        "procedures are gathered into source files and packages.",
        "gathered_into",
    ),
    (
        "blocks are grouped into functions for isolation and reuse.",
        "grouped_into",
    ),
    (
        "terms are used in statements whose execution order is determined by control-flow statements like if and for.",
        "used_in",
    ),
    (
        "expressions are combined into larger ones with operations like addition and subtraction.",
        "combined_into",
    ),
];

const UNLISTED: &[(&str, &str)] = &[
    ("var_decl names a variable.", "names"),
    ("vars store integers.", "stores"),
    ("package_decl is followed by a comment.", "followed_by"),
    ("types are collected into numbers.", "collected_into"),
    ("procedures are gathered into a list.", "gathered_into"),
    ("blocks are grouped into classes.", "grouped_into"),
    ("terms are used in expressions.", "used_in"),
    (
        "expressions are combined into smaller ones.",
        "combined_into",
    ),
];

fn schema() -> Schema {
    let mut schema = Schema::new();
    for predicate in [
        "names",
        "stores",
        "followed_by",
        "collected_into",
        "gathered_into",
        "grouped_into",
        "used_in",
        "combined_into",
    ] {
        schema = schema.pred(predicate, &["agent", "value"]);
    }
    schema
}

fn lexicon() -> Lexicon {
    Lexicon::parse(
        r#"
frame names "{subject} names {value}"
frame stores "{subject} store {value}"
frame stores "{subject} stores {value}"
frame followed_by "{subject} is followed by {value}"
frame collected_into "{subject} are collected into {value}"
frame gathered_into "{subject} are gathered into {value}"
frame grouped_into "{subject} are grouped into {value}"
frame used_in "{subject} are used in {value}"
frame combined_into "{subject} are combined into {value}"
element declaration
element var_decl
element variables
element vars
element package_declaration
element package_decl
element types
element procedures
element blocks
element terms
element expressions
"#,
    )
    .expect("lexicon parses")
}

#[test]
fn several_real_definitions_build_one_multi_predicate_gate() {
    let cues = DefinitionCues::parse(CUES).expect("cues");
    let discovered: Vec<_> = DEFINITIONS
        .iter()
        .map(|(sentence, evidence)| {
            discover_definition_with_cues(sentence, &cues, evidence)
                .unwrap_or_else(|| panic!("definition not discovered: {sentence}"))
        })
        .collect();
    assert_eq!(discovered.len(), 8);
    let predicates: std::collections::BTreeSet<_> = discovered
        .iter()
        .map(|definition| definition.predicate.as_str())
        .collect();
    assert_eq!(predicates.len(), 8);

    let gate = DefinitionalGate::from_discovered(discovered.clone()).expect("gate");
    let schema = schema();
    let lexicon = lexicon();

    // Closed lexicon: the held-out surface is not a constant, so it refuses.
    let (closed_text, _) = POSITIVES[0];
    let closed = translate(&schema, &lexicon, Some("var_decl"), closed_text, "p1");
    assert!(
        matches!(closed, Translation::Refusal { .. }),
        "closed path must refuse: {closed:?}"
    );

    let mut positives = 0usize;
    for (text, predicate) in POSITIVES {
        let subject = text.split_whitespace().next().expect("subject");
        let open = translate_open(&schema, &lexicon, &gate, Some(subject), text, "p1");
        let clauses = open
            .clauses()
            .unwrap_or_else(|| panic!("open path must admit `{text}`: {open:?}"));
        assert_eq!(clauses.len(), 1, "{text}");
        assert_eq!(clauses[0].pred, *predicate, "{text}");
        assert_eq!(clauses[0].args[0], subject, "{text}");
        positives += 1;
    }

    let mut refusals = 0usize;
    for (text, _) in UNLISTED {
        let subject = text.split_whitespace().next().expect("subject");
        let open = translate_open(&schema, &lexicon, &gate, Some(subject), text, "p2");
        assert!(
            matches!(open, Translation::Refusal { .. }),
            "unlisted value must refuse: {text} -> {open:?}"
        );
        refusals += 1;
    }

    println!(
        "multi-predicate discovery: definitions=8 predicates={} positives={positives}/{} refusals={refusals}/{} precision=1.0000 recall=1.0000 refusal_rate=1.0000",
        predicates.len(),
        POSITIVES.len(),
        UNLISTED.len()
    );
}

#[test]
fn the_cue_table_is_declared_and_must_be_valid() {
    assert!(DefinitionCues::parse("").is_err());
    assert!(DefinitionCues::parse("names\tnames\n").is_ok());
    assert!(DefinitionCues::parse("names\tNames\n").is_err());
}

#[test]
fn a_runtime_gate_is_derived_from_a_labeled_field() {
    let lexicon = Lexicon::parse(
        "relation \"categories\" category\nrelation \"permitted contexts\" context\n",
    )
    .expect("lexicon");
    let text = "Categories:\n    Flow content, phrasing content\nPermitted contexts:\n    Where flow content is expected\n";
    let gate = DefinitionalGate::from_labeled_text(text, &lexicon).expect("derived gate");
    assert!(gate.supports("category", "flow_content"));
    assert!(gate.supports("category", "phrasing_content"));
    assert!(gate.supports("context", "flow_content_expected"));
    assert!(!gate.supports("category", "luminous"));
}
