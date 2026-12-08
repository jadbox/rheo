use rheo_read::ops::{CompactOptions, SentenceClass, class_closure, compact_prose};
use rheo_read::wordnet::WordNet;

fn wordnet() -> Option<WordNet> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.exists() {
        return None;
    }
    WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).ok()
}

#[test]
fn a_synonym_definition_entails_its_name() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    let run = |text: &str| {
        compact_prose(
            text,
            &wordnet,
            None,
            CompactOptions {
                chapter: None,
                pages: None,
                condense: false,
                core: false,
                span_cut: false,
            },
        )
        .expect("compact")
    };
    let report = run("Priya is an ophthalmologist.\n\nTherefore, Priya is an eye doctor.\n");
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "synonym")
        .unwrap_or_else(|| panic!("no synonym edge: {:?}", report.entailments));
    assert!(
        edge.witness.contains("ophthalmologist") && edge.witness.contains("eye doctor"),
        "{edge:?}"
    );
    // A non-synonym name does not derive.
    let mismatch = run("Priya is an ophthalmologist.\n\nTherefore, Priya is a carpenter.\n");
    assert!(
        mismatch
            .entailments
            .iter()
            .all(|edge| edge.rule_id != "synonym"),
        "{:?}",
        mismatch.entailments
    );
}

#[test]
fn an_irregular_plural_chains() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // `men` is also a WordNet noun lemma, so `noun_lemma` keeps it; the class
    // chain needs the singular `man` to bridge `Socrates -> man -> carrot`.
    let text = "Socrates is a man.\n\nAll men are carrots.\n\nTherefore, Socrates is a carrot.\n";
    let report = compact_prose(
        text,
        &wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact");
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "definitional-chain")
        .unwrap_or_else(|| panic!("no Socrates chain: {:?}", report.entailments));
    assert!(
        edge.witness.contains("Socrates") && edge.witness.contains("men"),
        "{edge:?}"
    );
}

#[test]
fn an_intransitive_modal_inherits_to_an_instance() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // A clause aside after a terminal is its own sentence, and an intransitive
    // modal (`can fly`) is a rule: the valid-but-unsound argument derives.
    let text = "Premise 1: All cats can fly. (We know this is false in reality)\n\n\
                Premise 2: Fluffy is a cat. (Let\u{2019}s assume this is true)\n\n\
                Conclusion: Therefore, Fluffy can fly.\n";
    let report = compact_prose(
        text,
        &wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact");
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "rule-inheritance")
        .unwrap_or_else(|| panic!("no cat chain: {:?}", report.entailments));
    assert!(
        edge.witness.contains("Fluffy") && edge.witness.contains("cats"),
        "{edge:?}"
    );
}

#[test]
fn a_pronoun_instance_inherits_a_rule_but_is_not_a_class() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    let text = "7. The Classic Syllogism (Mortality)\n\n\
                Premise 1: All humans need oxygen to live.\n\n\
                Premise 2: I am a human.\n\n\
                Conclusion: Therefore, I need oxygen to live.\n";
    let run = |text: &str| {
        compact_prose(
            text,
            &wordnet,
            None,
            CompactOptions {
                chapter: None,
                pages: None,
                condense: false,
                core: false,
                span_cut: false,
            },
        )
        .expect("compact")
    };
    let report = run(text);
    assert!(
        report
            .entailments
            .iter()
            .any(|edge| edge.rule_id == "rule-inheritance"
                && edge.witness.contains("I am a human")
                && edge.witness.contains("humans")),
        "{:?}",
        report.entailments
    );
    // An instance is an individual, never a class definition.
    assert!(
        report.claims.iter().any(|claim| claim.pattern == "instance"
            && claim.subject == "i"
            && claim.object == "human"),
        "{:?}",
        report.claims
    );
    assert!(
        report
            .claims
            .iter()
            .all(|claim| !(claim.pattern == "definition" && claim.subject == "i")),
        "{:?}",
        report.claims
    );
    // A mismatched instance does not inherit the human rule.
    let mismatch = run(&text.replace("I am a human.", "I am a robot."));
    assert!(
        mismatch
            .entailments
            .iter()
            .all(|edge| !(edge.rule_id == "rule-inheritance"
                && edge.witness.contains("I am a robot"))),
        "{:?}",
        mismatch.entailments
    );
}

#[test]
fn a_rule_inherits_to_its_instance() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    let text = "15. Employee Compliance\n\n\
                Premise 1: All employees working in the lab must wear safety goggles.\n\n\
                Premise 2: Dr. Evans is an employee working in the lab.\n\n\
                Conclusion: Therefore, Dr. Evans must wear safety goggles.\n";
    let run = |text: &str| {
        compact_prose(
            text,
            &wordnet,
            None,
            CompactOptions {
                chapter: None,
                pages: None,
                condense: false,
                core: false,
                span_cut: false,
            },
        )
        .expect("compact")
    };
    let report = run(text);
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "rule-inheritance")
        .unwrap_or_else(|| panic!("no rule inheritance: {:?}", report.entailments));
    assert!(
        edge.witness.contains("Evans") && edge.witness.contains("employees"),
        "{edge:?}"
    );
    // A mismatched class does not inherit the rule.
    let mismatch = run(&text.replace(
        "Dr. Evans is an employee working in the lab.",
        "Dr. Evans is a manager.",
    ));
    assert!(
        mismatch
            .entailments
            .iter()
            .all(|edge| edge.rule_id != "rule-inheritance"),
        "{:?}",
        mismatch.entailments
    );
}

#[test]
fn a_multi_word_label_does_not_glue_the_premise() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // A multi-word cataphoric label (`The following syllogism`) must not glue
    // `Premise 1` into the subject; the premise is then a class claim.
    let text = "The following syllogism: Premise 1: All squares have four equal sides. \
                Premise 2: The shape in front of me is a square. \
                Conclusion: Therefore, the shape in front of me has four equal sides.\n";
    let report = compact_prose(
        text,
        &wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact");
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "property-inheritance")
        .unwrap_or_else(|| panic!("no property chain: {:?}", report.entailments));
    assert!(
        edge.witness.contains("square") && edge.witness.contains("shape"),
        "{edge:?}"
    );
}

#[test]
fn a_parenthetical_does_not_break_the_property_chain() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // A parenthetical is an aside: the premise's object is `four right angles`,
    // so it joins the conclusion and the property-inheritance law fires.
    let text = "Premise 1: All rectangles have four right angles (90 degrees).\n\
                Premise 2: A square is a type of rectangle.\n\
                Conclusion: Therefore, a square has four right angles.\n";
    let report = compact_prose(
        text,
        &wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact");
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "property-inheritance")
        .unwrap_or_else(|| panic!("no property chain: {:?}", report.entailments));
    assert!(
        edge.witness.contains("square") && edge.witness.contains("rectangles"),
        "{edge:?}"
    );
}

#[test]
fn a_type_of_definition_chains() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // `is a type of` states the class relation, not the object `type of bird`.
    // The two premises derive the unstated `robin -> animal`.
    let text = "A robin is a type of bird.\n\nA bird is a type of animal.\n";
    let report = compact_prose(
        text,
        &wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact");

    let definition = |subject: &str, object: &str| {
        report.claims.iter().any(|claim| {
            claim.pattern == "definition" && claim.subject == subject && claim.object == object
        })
    };
    assert!(definition("robin", "bird"), "{:?}", report.claims);
    assert!(definition("bird", "animal"), "{:?}", report.claims);
    assert!(
        report
            .claims
            .iter()
            .all(|claim| !claim.object.starts_with("type of")),
        "the cue must consume the object: {:?}",
        report.claims
    );

    let closure = class_closure(&report.claims, &wordnet);
    assert!(closure.derived >= 1, "{closure:?}");
}

#[test]
fn an_adjective_syllogism_instantiates_the_property() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    let run = |text: &str| {
        compact_prose(
            text,
            &wordnet,
            None,
            CompactOptions {
                chapter: None,
                pages: None,
                condense: false,
                core: false,
                span_cut: false,
            },
        )
        .expect("compact")
    };
    let report =
        run("All men are mortal.\n\nSocrates is a man.\n\nTherefore, Socrates is mortal.\n");
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "property-instantiation")
        .unwrap_or_else(|| panic!("no property-instantiation edge: {:?}", report.entailments));
    assert!(
        edge.witness.contains("men are mortal") && edge.witness.contains("Socrates is a man"),
        "{edge:?}"
    );
    // The distributive conclusion is cut: the premises stay, the conclusion is
    // removed, and the ledger is unchanged.
    assert_eq!(report.entailed_count, 1, "{:?}", report.entailments);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    let compacted = report.compacted_text.as_deref().expect("a sound render");
    assert!(!compacted.contains("Socrates is mortal"), "{compacted}");
    assert!(compacted.contains("All men are mortal"), "{compacted}");
    assert!(compacted.contains("Socrates is a man"), "{compacted}");
    assert!(
        report
            .cuts
            .iter()
            .any(|cut| cut.sentence.contains("Socrates is mortal")),
        "{:?}",
        report.cuts
    );

    // A different subject or predicate is not the middle's property, and it is
    // never cut.
    for text in [
        "All men are mortal.\n\nSocrates is a man.\n\nTherefore, Plato is mortal.\n",
        "All men are mortal.\n\nSocrates is a man.\n\nTherefore, Socrates is a carrot.\n",
    ] {
        let report = run(text);
        assert!(
            report
                .entailments
                .iter()
                .all(|edge| edge.rule_id != "property-instantiation"),
            "{:?}",
            report.entailments
        );
        assert!(report.entailed_count == 0, "{:?}", report.cuts);
    }

    // A stated collective is refused by the distributivity guard by name: no
    // edge, no cut, and the conclusion stays in the render.
    let collective =
        run("All men are numerous.\n\nSocrates is a man.\n\nTherefore, Socrates is numerous.\n");
    assert!(
        collective
            .entailments
            .iter()
            .all(|edge| edge.rule_id != "property-instantiation"),
        "{:?}",
        collective.entailments
    );
    assert_eq!(collective.entailed_count, 0, "{:?}", collective.cuts);
    assert!(
        collective
            .compacted_text
            .as_deref()
            .is_some_and(|text| text.contains("Socrates is numerous")),
        "{:?}",
        collective.compacted_text
    );
}

#[test]
fn an_inflected_rule_inherits_to_its_instance_and_is_cut() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    let run = |text: &str| {
        compact_prose(
            text,
            &wordnet,
            None,
            CompactOptions {
                chapter: None,
                pages: None,
                condense: false,
                core: false,
                span_cut: false,
            },
        )
        .expect("compact")
    };
    let text = "Willard is a logician. All logicians wear funny hats. \
                So Willard wears a funny hat.\n";
    let report = run(text);
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "rule-inheritance")
        .unwrap_or_else(|| panic!("no inflected rule chain: {:?}", report.entailments));
    assert!(
        edge.witness.contains("Willard") && edge.witness.contains("logicians"),
        "{edge:?}"
    );
    assert!(
        report.entailed_count >= 1,
        "the inflected pair enters the core: {:?}",
        report.entailments
    );
    assert!(
        report
            .cuts
            .iter()
            .any(|cut| cut.class == SentenceClass::Entailed
                && cut.sentence.contains("Willard wears a funny hat")),
        "{:?}",
        report.cuts
    );
    // A different modifier, verb, or class is not the rule's instance.
    for variant in [
        "Willard is a logician. All logicians wear sad hats. \
         So Willard wears a funny hat.\n",
        "Willard is a logician. All logicians eat hats. \
         So Willard wears a funny hat.\n",
        "Willard is a musician. All logicians wear funny hats. \
         So Willard wears a funny hat.\n",
    ] {
        let report = run(variant);
        assert!(
            report
                .entailments
                .iter()
                .all(|edge| edge.rule_id != "rule-inheritance"),
            "{variant}: {:?}",
            report.entailments
        );
    }
}
