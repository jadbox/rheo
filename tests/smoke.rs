use rheo_llm::{Answer, GroundAtom, Tier, evaluate, parse_program};
use std::process::Command;

const SIGN: &str = include_str!("../examples/sign.rhl");
const CONTRADICTION: &str = include_str!("../examples/contradiction.rhl");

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
