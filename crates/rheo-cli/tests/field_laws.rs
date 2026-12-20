use rheo_code::feature_spec::{FeatureStatus, parse_document_with_learned};
use rheo_code::generator::generate_feature;
use rheo_reason::argument::ArgumentLexicon;
use rheo_reason::field::{CellSpan, Field};
use rheo_reason::field_views::project_prose_with_learned;
use rheo_reason::local_frame::LearnedRewrite;
use rheo_reason::propositional::{Truth, evaluate_document};

#[test]
fn shared_lexicon_and_learned_laws_cross_logic_prose_and_codegen() {
    let question_text = "Either either acids corrode metal or oxygen deficiency causes subnormal or ill health or grasshoppers have shells.\nThose that suggest either acids corrode metal or oxygen deficiency causes subnormal or ill health are wrong.";
    let question = "Grasshoppers have shells.";
    let answer = evaluate_document(question_text, question).expect("argument glossary");
    assert_eq!(answer.truth, Truth::True);
    let lexicon = ArgumentLexicon::from_document(question_text, question);
    assert!(lexicon.contains_clause("grasshoppers have shells"));
    assert_eq!(Field::replay(lexicon.field().events()), lexicon.field());

    let prose_text = "gives back `10` when `n == 1`; otherwise `0`.";
    let expected_prose =
        rheo_reason::spec::project_prose("doc.md", "returns `10` when `n == 1`; otherwise `0`.")
            .expect("canonical prose");
    assert!(project_prose_with_learned("doc.md", prose_text, &Field::new()).is_err());

    let feature_source = "docs/feature.md";
    let feature_text = "Requirement: a 20x20 maze with ghosts, pellets, score, and arrows\nInputs: a grid\nOutputs: a game\nAcceptance: the suite passes\n";
    assert_eq!(
        parse_document_with_learned(feature_source, feature_text, &Field::new())[0].status,
        FeatureStatus::Missing
    );

    let mut laws = Field::new();
    let prose_rule = LearnedRewrite::new(
        "learned:rewrite:gives_back",
        &["gives", "back"],
        "returns",
        "gives back -> returns",
        CellSpan::new("doc.md", 1),
        "falsified if gives back is not returns",
    );
    let prose_admission =
        laws.propose_law(prose_rule.cell(), |field| match project_prose_with_learned(
            "doc.md", prose_text, field,
        ) {
            Ok(spec) => format!("ok:{}", spec.key()),
            Err(error) => format!("err:{error}"),
        });
    assert!(prose_admission.admitted && prose_admission.receipt.causal);

    let feature_rule = LearnedRewrite::new(
        "learned:rewrite:requirement_label",
        &["requirement:"],
        "feature:",
        "requirement: -> feature:",
        CellSpan::new(feature_source, 1),
        "falsified if requirement is not a feature block",
    );
    let feature_admission = laws.propose_law(feature_rule.cell(), |field| {
        parse_document_with_learned(feature_source, feature_text, field)
            .iter()
            .map(|row| format!("{}:{}:{}", row.status.label(), row.claim, row.id))
            .collect::<Vec<_>>()
            .join("|")
    });
    assert!(feature_admission.admitted && feature_admission.receipt.causal);

    let prose = project_prose_with_learned("doc.md", prose_text, &laws).expect("learned prose");
    assert_eq!(prose.key(), expected_prose.key());
    let rows = parse_document_with_learned(feature_source, feature_text, &laws);
    assert_eq!(rows[0].status, FeatureStatus::Defined);
    let generation = generate_feature(&rows[0]);
    assert!(generation.ready(), "{generation:?}");
    assert!(!generation.changes.is_empty());

    assert!(laws.retract_law("learned:rewrite:gives_back", "held-out falsification") >= 1);
    assert!(
        laws.retract_law(
            "learned:rewrite:requirement_label",
            "held-out falsification"
        ) >= 1
    );
    assert!(project_prose_with_learned("doc.md", prose_text, &laws).is_err());
    assert_eq!(
        parse_document_with_learned(feature_source, feature_text, &laws)[0].status,
        FeatureStatus::Missing
    );
}
