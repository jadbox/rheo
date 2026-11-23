use rheo_reason::rheom::{parse_rheom, read_rheom, verify_certificate, write_rheom};
use rheo_reason::{
    Answer, BranchDelta, GroundAtom, Knowledge, Tier, evaluate, parse_atom, parse_program,
};
use std::process::Command;

const SIGN: &str = include_str!("../../../examples/sign.rhl");
const ALIASES: &str = include_str!("../../../examples/aliases.rhl");
const TEMPORAL: &str = include_str!("../../../examples/temporal.rhl");
const SUBSUMPTION: &str = include_str!("../../../examples/subsumption.rhl");
const CONTRADICTION: &str = include_str!("../../../examples/contradiction.rhl");

fn knowledge(input: &str) -> Knowledge {
    evaluate(&parse_program(input).expect("program parses")).expect("program evaluates")
}

fn round_trip(knowledge: &Knowledge) {
    let first = knowledge.to_rheom().expect("serialize");
    let parsed = Knowledge::from_rheom(&first).expect("parse and verify");
    let second = parsed.to_rheom().expect("reserialize");
    assert_eq!(first, second, "byte-identical round-trip");
    assert_eq!(knowledge.state_hash(), parsed.state_hash());
    assert_eq!(knowledge.pointwise_hash(), parsed.pointwise_hash());
    assert_eq!(knowledge.proof_hash(), parsed.proof_hash());
    assert_eq!(knowledge.proofs.len(), parsed.proofs.len());
    assert_eq!(knowledge.complex.len(), parsed.complex.len());
    verify_certificate(&parsed).expect("certificate verifies");
}

#[test]
fn snapshots_round_trip_byte_identically() {
    for input in [SIGN, ALIASES, TEMPORAL, SUBSUMPTION, CONTRADICTION] {
        round_trip(&knowledge(input));
    }
    round_trip(&knowledge(
        r#"
        sort agent.
        pred p(agent).
        fact @src("a") p(bob).
        fact @src("b") p(bob).
        "#,
    ));
}

#[test]
fn a_loaded_snapshot_answers_and_queries_like_the_original() {
    let original = knowledge(SIGN);
    let loaded = Knowledge::from_rheom(&original.to_rheom().unwrap()).unwrap();
    let proven = GroundAtom::new("sign", vec!["bob".to_string(), "treaty".to_string()]);
    assert!(matches!(
        loaded.answer(&proven),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    let unknown = GroundAtom::new("sign", vec!["alice".to_string(), "treaty".to_string()]);
    assert!(matches!(loaded.answer(&unknown), Answer::Unknown { .. }));
    let open = parse_atom("sign(?a, ?d)").unwrap();
    let matches = loaded.query(&open).unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].binding.get("a").map(String::as_str), Some("bob"));
}

#[test]
fn branches_and_retractions_round_trip() {
    let base = knowledge(SIGN);
    let contains = GroundAtom::new("possess", vec!["alice".to_string(), "seal".to_string()]);
    let span = base.fresh_span("branch");
    let branch = base
        .branch(&BranchDelta::new().assume(contains, span))
        .unwrap();
    round_trip(&branch);

    let mut retracted = knowledge(TEMPORAL);
    retracted.retract_span("ch1:p14").unwrap();
    round_trip(&retracted);
}

#[test]
fn a_thousand_fact_snapshot_round_trips() {
    let mut input = String::from("pred edge(agent, agent).\npred two_hop(agent, agent).\n");
    for i in 0..1_000 {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");
    round_trip(&knowledge(&input));
}

#[test]
fn a_branch_with_a_hypothesized_seed_and_an_inferred_rule_round_trips() {
    let base = knowledge(
        r#"
        sort agent.
        pred p(agent).
        pred q(agent).
        fact @src("p") p(bob).
        rule @src("r") q(?x) :- p(?x).
        "#,
    );
    let span = base.fresh_span("branch");
    let atom = GroundAtom::new("q", vec!["bob".to_string()]);
    let branch = base.branch(&BranchDelta::new().assume(atom, span)).unwrap();
    round_trip(&branch);
}

#[test]
fn a_tampered_rule_step_fails_even_with_a_recomputed_header() {
    let valid = knowledge(SIGN);
    let mut tampered = read_rheom(&valid.to_rheom().unwrap()).unwrap();
    let node = tampered
        .proofs
        .nodes
        .iter_mut()
        .find(|node| matches!(node.support, rheo_reason::Support::Rule { .. }))
        .expect("a rule proof node");
    if let rheo_reason::Support::Rule { rule, .. } = &mut node.support {
        *rule = 99;
    }
    let encoded = write_rheom(&tampered).expect("tampered snapshot serializes");
    let parsed = parse_rheom(&encoded).expect("tampered snapshot parses");
    let error = parsed.verify().expect_err("tampered rule step must fail");
    assert!(error.contains("missing rule"), "{error}");
}

#[test]
fn a_rule_step_that_does_not_match_its_rule_fails() {
    let encoded = knowledge(
        r#"
        sort agent.
        pred p(agent).
        pred q(agent).
        pred r(agent).
        fact @src("p") p(bob).
        rule @src("r") q(?x) :- p(?x).
        rule @src("r") r(?x) :- p(?x).
        "#,
    )
    .to_rheom()
    .unwrap();
    let mut rule_index = 0usize;
    let mut wrong_rule = None;
    for line in encoded.lines() {
        if let Some(rest) = line.strip_prefix("rule ") {
            if rest.contains(" r(") {
                wrong_rule = Some(rule_index);
            }
            rule_index += 1;
        }
    }
    let wrong_rule = wrong_rule.expect("r rule index");
    let tampered = encoded.replacen(
        "node inferred q(bob) R 0 ",
        &format!("node inferred q(bob) R {wrong_rule} "),
        1,
    );
    assert_ne!(encoded, tampered);
    let parsed = parse_rheom(&tampered).expect("tampered snapshot parses");
    let error = parsed.verify().expect_err("mismatched rule step must fail");
    assert!(
        error.contains("display span")
            || error.contains("not an instance")
            || error.contains("premises"),
        "{error}"
    );
}

#[test]
fn a_tampered_fact_span_fails_even_with_a_recomputed_header() {
    let valid = knowledge(SIGN);
    let mut tampered = read_rheom(&valid.to_rheom().unwrap()).unwrap();
    let node = tampered
        .proofs
        .nodes
        .iter_mut()
        .find(|node| matches!(node.support, rheo_reason::Support::Fact(_)))
        .expect("a fact proof node");
    if let rheo_reason::Support::Fact(span) = &mut node.support {
        span.order = 99;
        span.source = "tampered:99".into();
    }
    let encoded = write_rheom(&tampered).expect("tampered snapshot serializes");
    let parsed = parse_rheom(&encoded).expect("tampered snapshot parses");
    let error = parsed.verify().expect_err("tampered fact span must fail");
    assert!(
        error.contains("missing from the complex") || error.contains("does not match a seed"),
        "{error}"
    );
}

#[test]
fn a_tampered_tier_fails_even_with_a_recomputed_header() {
    let valid = knowledge(SIGN);
    let mut tampered = read_rheom(&valid.to_rheom().unwrap()).unwrap();
    let node = tampered
        .proofs
        .nodes
        .iter_mut()
        .find(|node| matches!(node.support, rheo_reason::Support::Rule { .. }))
        .expect("a rule proof node");
    node.tier = rheo_reason::Tier::Observed;
    let encoded = write_rheom(&tampered).expect("tampered snapshot serializes");
    let parsed = parse_rheom(&encoded).expect("tampered snapshot parses");
    let error = parsed.verify().expect_err("tampered tier must fail");
    assert!(error.contains("tier"), "{error}");
}

#[test]
fn a_tampered_header_hash_fails() {
    let valid = knowledge(SIGN);
    let encoded = valid.to_rheom().unwrap();
    let tampered = encoded.replacen(
        &format!("state_hash {:016x}", valid.state_hash()),
        "state_hash 0000000000000000",
        1,
    );
    let parsed = parse_rheom(&tampered).expect("structure still parses");
    let error = parsed.verify().expect_err("hash mismatch must fail");
    assert!(error.contains("state hash mismatch"), "{error}");
}

#[test]
fn malformed_counts_and_missing_end_are_refused() {
    let encoded = knowledge(SIGN).to_rheom().unwrap();
    let bad_count = encoded.replacen("facts ", "facts 999", 1);
    assert!(parse_rheom(&bad_count).is_err());

    let no_end = encoded.replace("end\n", "");
    assert!(parse_rheom(&no_end).is_err());
}

fn temp_path(label: &str, extension: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rheo-llm-rheom-{label}-{}-{}.{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        extension
    ))
}

#[test]
fn cli_writes_and_checks_a_certificate() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let rhl = temp_path("sign", "rhl");
    let rheom = temp_path("sign", "rheom");
    std::fs::write(&rhl, SIGN).unwrap();

    let write = Command::new(binary)
        .arg("rheom")
        .arg(&rhl)
        .arg("-o")
        .arg(&rheom)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(write.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&write.stdout);
    assert!(stdout.contains("\"ok\":true"), "{stdout}");
    assert!(stdout.contains("\"proof_nodes\":3"), "{stdout}");

    let check = Command::new(binary)
        .arg("check")
        .arg(&rheom)
        .output()
        .unwrap();
    assert_eq!(check.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert!(stdout.contains("proof verify: ok"), "{stdout}");
    assert!(stdout.contains("certificate: ok"), "{stdout}");

    let check_json = Command::new(binary)
        .arg("check")
        .arg(&rheom)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(check_json.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&check_json.stdout);
    assert!(stdout.contains("\"ok\":true"), "{stdout}");
    assert!(stdout.contains("\"state_hash\":\""), "{stdout}");

    let valid = std::fs::read_to_string(&rheom).unwrap();
    let tampered = valid.replacen(" R 0 ", " R 99 ", 1);
    assert_ne!(valid, tampered);
    std::fs::write(&rheom, tampered).unwrap();
    let bad = Command::new(binary)
        .arg("check")
        .arg(&rheom)
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("missing rule"), "{stderr}");

    let bad_json = Command::new(binary)
        .arg("check")
        .arg(&rheom)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(bad_json.status.code(), Some(3));
    let stdout = String::from_utf8_lossy(&bad_json.stdout);
    assert!(stdout.contains("\"ok\":false"), "{stdout}");

    let _ = std::fs::remove_file(rhl);
    let _ = std::fs::remove_file(rheom);
}
