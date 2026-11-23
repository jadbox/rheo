use rheo_reason::{Answer, GroundAtom, Tier, evaluate, evaluate_owned, parse_program};
use std::process::Command;

const SIGN: &str = include_str!("../../../examples/sign.rhl");
const CONTRADICTION: &str = include_str!("../../../examples/contradiction.rhl");
const ALIASES: &str = include_str!("../../../examples/aliases.rhl");
const TEMPORAL: &str = include_str!("../../../examples/temporal.rhl");

fn temp_path(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rheo-llm-{label}-{}-{}.rhl",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn example_derives_the_signing() {
    let program = parse_program(SIGN).unwrap();
    let knowledge = evaluate(&program).unwrap();
    assert_eq!(knowledge.stats.observed, 2);
    assert_eq!(knowledge.stats.inferred, 1);
    let query = GroundAtom::new("sign", vec!["bob".to_string(), "treaty".to_string()]);
    match knowledge.answer(&query) {
        Answer::Proven { tier, root } => {
            assert_eq!(tier, Tier::Inferred);
            assert!(knowledge.proofs.verify().is_ok());
            assert!(knowledge.proofs.render(root).contains("possess(bob,seal)"));
        }
        other => panic!("expected a proof, got {other:?}"),
    }
}

#[test]
fn example_contradiction_is_not_merged() {
    let program = parse_program(CONTRADICTION).unwrap();
    let knowledge = evaluate(&program).unwrap();
    let query = GroundAtom::new("p", vec!["bob".to_string()]);
    assert!(matches!(
        knowledge.answer(&query),
        Answer::Contradiction { .. }
    ));
}

#[test]
fn cli_exit_codes_and_proofs() {
    let sign_path = temp_path("sign");
    std::fs::write(&sign_path, SIGN).unwrap();

    let proven = Command::new(env!("CARGO_BIN_EXE_rheo-llm"))
        .arg(&sign_path)
        .arg("-p")
        .arg("sign(bob, treaty)")
        .output()
        .unwrap();
    assert_eq!(proven.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&proven.stdout);
    assert!(stdout.contains("[inferred"));
    assert!(stdout.contains("possess(bob,seal)"));

    let unknown = Command::new(env!("CARGO_BIN_EXE_rheo-llm"))
        .arg(&sign_path)
        .arg("-p")
        .arg("sign(alice, treaty)")
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&unknown.stdout).contains("[unknown]"));

    let contradiction_path = temp_path("contradiction");
    std::fs::write(&contradiction_path, CONTRADICTION).unwrap();
    let contradiction = Command::new(env!("CARGO_BIN_EXE_rheo-llm"))
        .arg(&contradiction_path)
        .arg("-p")
        .arg("p(bob)")
        .output()
        .unwrap();
    assert_eq!(contradiction.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&contradiction.stdout).contains("[contradiction]"));

    let _ = std::fs::remove_file(sign_path);
    let _ = std::fs::remove_file(contradiction_path);
}

#[test]
fn cli_json_queries_and_proofs() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let sign_path = temp_path("json-sign");
    std::fs::write(&sign_path, SIGN).unwrap();

    let proven = Command::new(binary)
        .arg(&sign_path)
        .arg("-p")
        .arg("sign(bob, treaty)")
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(proven.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&proven.stdout);
    assert!(stdout.contains("\"status\":\"proven\""), "{stdout}");
    assert!(stdout.contains("\"tier\":\"inferred\""), "{stdout}");
    assert!(!stdout.contains("[inferred"), "{stdout}");

    let with_proof = Command::new(binary)
        .arg(&sign_path)
        .arg("-p")
        .arg("sign(bob, treaty)")
        .arg("--json")
        .arg("--proof")
        .output()
        .unwrap();
    assert_eq!(with_proof.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&with_proof.stdout);
    assert!(stdout.contains("\"proof\":\"sign(bob,treaty)"), "{stdout}");
    assert!(stdout.contains("possess(bob,seal)"), "{stdout}");

    let unknown = Command::new(binary)
        .arg(&sign_path)
        .arg("-p")
        .arg("sign(alice, treaty)")
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(unknown.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&unknown.stdout);
    assert!(stdout.contains("\"status\":\"unknown\""), "{stdout}");
    assert!(
        stdout.contains("\"missing\":\"sign(alice,treaty)\""),
        "{stdout}"
    );

    let _ = std::fs::remove_file(sign_path);
}

#[test]
fn cli_stats_json_has_hashes() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let sign_path = temp_path("json-stats");
    std::fs::write(&sign_path, SIGN).unwrap();
    let output = Command::new(binary)
        .arg(&sign_path)
        .arg("--stats")
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"facts\":3"), "{stdout}");
    assert!(stdout.contains("\"observed\":2"), "{stdout}");
    assert!(stdout.contains("\"state_hash\":\""), "{stdout}");
    assert!(stdout.contains("\"proof_hash\":\""), "{stdout}");
    let _ = std::fs::remove_file(sign_path);
}

#[test]
fn owned_evaluation_matches_the_borrowed_path() {
    for input in [SIGN, CONTRADICTION, ALIASES, TEMPORAL] {
        let program = parse_program(input).unwrap();
        let borrowed = evaluate(&program).unwrap();
        let owned = evaluate_owned(program).unwrap();
        assert_eq!(borrowed.state_hash(), owned.state_hash());
        assert_eq!(borrowed.pointwise_hash(), owned.pointwise_hash());
        assert_eq!(borrowed.proof_hash(), owned.proof_hash());
        assert_eq!(borrowed.stats.facts, owned.stats.facts);
        assert_eq!(borrowed.stats.rules, owned.stats.rules);
    }
}
