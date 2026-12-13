#![cfg(feature = "derived-lexicons")]
use rheo_reason::translator::{Clause, Lexicon, Schema, Translation, translate};
use rheo_reason::{Answer, GroundAtom, Tier, evaluate, ground, parse_atom, parse_program};
use std::collections::{BTreeMap, BTreeSet};

const GOLD: &str = include_str!("gold/html5-heldout.gold");
const LEXICON: &str = include_str!("../../../corpora/lexicon/html5.lex");

#[derive(Debug, Clone)]
struct Record {
    id: String,
    kind: String,
    split: String,
    span: String,
    subject: Option<String>,
    surface: String,
    expected: Vec<Clause>,
    coverage: String,
    refuse: bool,
}

fn load_gold() -> Vec<Record> {
    GOLD.lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 9, "bad heldout row: {line}");
            let subject = (fields[4] != "-").then(|| fields[4].to_string());
            let refuse = fields[6] == "REFUSE";
            let expected = if refuse {
                Vec::new()
            } else {
                fields[6]
                    .split(';')
                    .map(|atom| {
                        let atom = parse_atom(atom).expect("heldout atom parses");
                        let ground =
                            ground(&atom, &BTreeMap::new()).expect("heldout atom is ground");
                        Clause::admitted(ground.pred, ground.args, fields[3])
                    })
                    .collect()
            };
            Record {
                id: fields[0].to_string(),
                kind: fields[1].to_string(),
                split: fields[2].to_string(),
                span: fields[3].to_string(),
                subject,
                surface: fields[5].to_string(),
                expected,
                coverage: fields[7].to_string(),
                refuse,
            }
        })
        .collect()
}

fn keys(clauses: &[Clause]) -> BTreeSet<String> {
    clauses.iter().map(Clause::key).collect()
}

fn dev_values(records: &[Record]) -> BTreeSet<(String, String)> {
    records
        .iter()
        .filter(|record| record.split == "dev")
        .flat_map(|record| record.expected.iter())
        .map(|clause| (clause.pred.clone(), clause.args[1].clone()))
        .collect()
}

fn dev_lexicon(values: &BTreeSet<(String, String)>) -> Lexicon {
    let mut lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    lexicon
        .constants
        .retain(|constant| values.contains(&(constant.pred.clone(), constant.value.clone())));
    lexicon
}

#[test]
fn an_unseen_paraphrase_refuses_rather_than_guessing() {
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let schema = Schema::html5();
    for surface in [
        "A div holds flow content.",
        "Flow content is allowed inside a div.",
        "You may put flow content in a div.",
        "A div can surround flow content.",
    ] {
        let translation = translate(&schema, &lexicon, Some("div"), surface, "p1");
        assert!(
            matches!(translation, Translation::Refusal { .. }),
            "unseen paraphrase must refuse: {surface} -> {translation:?}"
        );
    }
}

#[test]
fn heldout_translator_metrics_and_engine_oracle_are_reported_separately() {
    let records = load_gold();
    assert_eq!(records.len(), 287, "heldout gold size");
    let values = dev_values(&records);
    assert!(!values.is_empty(), "dev must supply a vocabulary");
    let lexicon = dev_lexicon(&values);
    let schema = Schema::html5();

    let heldout: Vec<&Record> = records
        .iter()
        .filter(|record| record.split == "heldout")
        .collect();
    let covered: Vec<&Record> = heldout
        .iter()
        .copied()
        .filter(|record| !record.refuse && record.coverage == "covered")
        .collect();
    let expected_refusals: Vec<&Record> = heldout
        .iter()
        .copied()
        .filter(|record| record.refuse || record.coverage == "uncovered")
        .collect();
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut misses = 0usize;
    let mut exact_covered = 0usize;
    let mut clauses_total = 0usize;
    let mut span_ok = 0usize;
    let mut correct_refusals = 0usize;
    let mut false_accepts = 0usize;
    let mut spurious_refusals = 0usize;
    let mut ambiguous = 0usize;
    let mut refusal_reasons: BTreeMap<String, usize> = BTreeMap::new();

    for record in &heldout {
        let translation = translate(
            &schema,
            &lexicon,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        let actual = translation.clauses().unwrap_or(&[]);
        clauses_total += actual.len();
        span_ok += actual
            .iter()
            .filter(|clause| clause.span == record.span)
            .count();
        let expects_refusal = record.refuse || record.coverage == "uncovered";
        if expects_refusal {
            if translation.is_refusal() {
                correct_refusals += 1;
                if let Translation::Refusal { reason, .. } = &translation {
                    *refusal_reasons
                        .entry(reason.label().to_string())
                        .or_insert(0usize) += 1;
                }
            } else if translation.is_ambiguous() {
                ambiguous += 1;
            } else {
                false_accepts += 1;
            }
            continue;
        }
        if translation.is_refusal() {
            spurious_refusals += 1;
            if let Translation::Refusal { reason, .. } = &translation {
                refusal_reasons
                    .entry(format!("spurious:{}", reason.label()))
                    .and_modify(|count| *count += 1)
                    .or_insert(1);
            }
        }
        if translation.is_ambiguous() {
            ambiguous += 1;
        }
        let expected = keys(&record.expected);
        let got = keys(actual);
        tp += expected.intersection(&got).count();
        fp += got.difference(&expected).count();
        misses += expected.difference(&got).count();
        if expected == got && actual.iter().all(|clause| clause.span == record.span) {
            exact_covered += 1;
        }
    }

    let precision = tp as f64 / (tp + fp).max(1) as f64;
    let recall = tp as f64 / (tp + misses).max(1) as f64;
    let f1 = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    let exact_rate = exact_covered as f64 / covered.len().max(1) as f64;
    let refusal_precision =
        correct_refusals as f64 / (correct_refusals + spurious_refusals).max(1) as f64;
    let refusal_recall = correct_refusals as f64 / expected_refusals.len().max(1) as f64;
    let span_accuracy = span_ok as f64 / clauses_total.max(1) as f64;
    let expected_atoms: usize = covered.iter().map(|record| record.expected.len()).sum();

    println!(
        "R6.1 heldout: records={} dev={} heldout={} covered={} positive_atoms={} \
         precision={precision:.4} recall={recall:.4} f1={f1:.4} exact={exact_covered}/{} \
         refusals: expected={} correct={correct_refusals} precision={refusal_precision:.4} recall={refusal_recall:.4} \
         spurious={spurious_refusals} false_accepts={false_accepts} ambiguous={ambiguous} \
         span={span_ok}/{clauses_total} ({span_accuracy:.4})",
        records.len(),
        records
            .iter()
            .filter(|record| record.split == "dev")
            .count(),
        heldout.len(),
        covered.len(),
        expected_atoms,
        covered.len(),
        expected_refusals.len(),
    );
    println!("R6.1 refusal reasons: {refusal_reasons:?}");

    assert_eq!(covered.len(), 56, "heldout covered record count");
    assert_eq!(expected_atoms, 70, "heldout positive atom count");
    assert_eq!(expected_refusals.len(), 57);
    assert!(f1 >= 0.99, "heldout translator F1 {f1}");
    assert!(precision >= 0.99);
    assert!(recall >= 0.99);
    assert_eq!(spurious_refusals, 0, "covered records must translate");
    assert_eq!(correct_refusals, expected_refusals.len());
    assert_eq!(false_accepts, 0, "uncovered/undefined must refuse");
    assert_eq!(ambiguous, 0);
    assert_eq!(refusal_precision, 1.0);
    assert_eq!(refusal_recall, 1.0);
    assert_eq!(
        span_ok, clauses_total,
        "every clause must cite the record span"
    );
    assert_eq!(exact_covered, covered.len());

    // Paraphrase invariance: every surface for an atom reaches that atom.
    let mut groups: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for record in heldout.iter().copied().filter(|record| {
        !record.refuse && record.coverage == "covered" && record.kind != "undefined"
    }) {
        let translation = translate(
            &schema,
            &lexicon,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        let got = keys(translation.clauses().unwrap_or(&[]));
        for expected in &record.expected {
            groups.entry(expected.key()).or_default().push(record);
            assert!(
                got.contains(&expected.key()),
                "{} missing {}",
                record.id,
                expected.key()
            );
        }
    }
    let paraphrase_groups = groups
        .values()
        .filter(|records| records.iter().any(|record| record.kind == "paraphrase"))
        .count();
    println!(
        "R6.1 paraphrase invariance: {} atoms, {} groups with paraphrases",
        groups.len(),
        paraphrase_groups
    );
    assert!(paraphrase_groups >= 10);

    // Definition sensitivity: same surface, direct vs transitive containment.
    let direct = lexicon
        .relation_for("direct", "contained in")
        .expect("direct mapping");
    let transitive = lexicon
        .relation_for("transitive", "contained in")
        .expect("transitive mapping");
    assert_eq!(direct, "contains");
    assert_eq!(transitive, "descendant_contains");
    for (pred, expected_tier) in [
        ("contains", None),
        ("descendant_contains", Some(Tier::Inferred)),
    ] {
        let program = format!(
            r#"
            sort element.
            sort category.
            pred contains(element, element).
            pred descendant_contains(element, element).
            pred violates(element, element).
            pred interactive_element(element).
            pred category(element, category).
            fact @src("heldout:p21") contains(details, button).
            fact @src("heldout:p21") contains(button, details).
            fact @src("heldout:p21") category(details, interactive_content).
            rule @src("heldout:p21") interactive_element(?e) :- category(?e, interactive_content).
            rule @src("heldout:p21") descendant_contains(?x, ?z) :- contains(?x, ?y), contains(?y, ?z).
            rule @src("heldout:p21") violates(?p, ?c) :- interactive_element(?c), {pred}(?p, ?c).
            "#
        );
        let knowledge = evaluate(&parse_program(&program).unwrap()).unwrap();
        let query = ground(
            &parse_atom("violates(details, details)").unwrap(),
            &BTreeMap::new(),
        )
        .unwrap();
        match expected_tier {
            None => assert!(matches!(knowledge.answer(&query), Answer::Unknown { .. })),
            Some(tier) => match knowledge.answer(&query) {
                Answer::Proven { tier: actual, .. } => assert_eq!(actual, tier),
                other => panic!("expected transitive violation, got {other:?}"),
            },
        }
    }
    println!("R6.1 definition sensitivity: direct=Unknown, transitive=Inferred");

    // Engine oracle: only covered expected clauses, no translator.
    let mut subjects = BTreeSet::new();
    let mut facts = BTreeSet::new();
    for record in &covered {
        if let Some(subject) = &record.subject {
            subjects.insert(subject.clone());
        }
        for clause in &record.expected {
            facts.insert((
                clause.pred.clone(),
                clause.args.clone(),
                record.span.clone(),
            ));
        }
    }
    let mut program = String::from(
        "sort element.\n\
         sort value.\n\
         sort context.\n\
         pred element(element).\n\
         pred category(element, value).\n\
         pred context(element, context).\n\
         pred content(element, value).\n\
         pred interactive_element(element).\n",
    );
    for subject in &subjects {
        program.push_str(&format!(
            "fact @src(\"heldout:element\") element({subject}).\n"
        ));
    }
    for (pred, args, span) in &facts {
        program.push_str(&format!(
            "fact @src(\"{span}\") {pred}({}).\n",
            args.join(", ")
        ));
    }
    program.push_str(
        "rule @src(\"heldout:p21\") interactive_element(?e) :- element(?e), category(?e, interactive_content).\n",
    );
    let knowledge = evaluate(&parse_program(&program).unwrap()).unwrap();
    let mut proven = 0usize;
    for (pred, args, _span) in &facts {
        let query = GroundAtom::new(pred.clone(), args.clone());
        match knowledge.answer(&query) {
            Answer::Proven {
                tier: Tier::Observed,
                ..
            } => proven += 1,
            other => panic!("oracle {} did not prove: {other:?}", query.key()),
        }
    }
    let derived_subject = facts
        .iter()
        .find(|(pred, args, _)| pred == "category" && args[1] == "interactive_content")
        .map(|(_, args, _)| args[0].clone())
        .expect("a covered interactive category");
    let derived = ground(
        &parse_atom(&format!("interactive_element({derived_subject})")).unwrap(),
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(matches!(
        knowledge.answer(&derived),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    let unknown = ground(
        &parse_atom(&format!("category({derived_subject}, imaginary_category)")).unwrap(),
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(matches!(knowledge.answer(&unknown), Answer::Unknown { .. }));
    let engine_accuracy = proven as f64 / facts.len().max(1) as f64;
    let end_to_end = exact_rate * engine_accuracy;
    println!(
        "R6.1 engine oracle: {proven}/{} covered clauses observed; \
         interactive_element({derived_subject})=Inferred; unknown=Unknown; \
         accuracy={engine_accuracy:.4}; end_to_end={end_to_end:.4}",
        facts.len()
    );
    assert_eq!(proven, facts.len());
    assert_eq!(engine_accuracy, 1.0);
    assert_eq!(end_to_end, 1.0);
}
