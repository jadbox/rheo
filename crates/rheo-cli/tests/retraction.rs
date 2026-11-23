use rheo_reason::{Answer, GroundAtom, evaluate, parse_program};
use std::collections::BTreeSet;
use std::process::Command;
use std::time::{Duration, Instant};

const ALT: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    fact @src("a") p(bob).
    fact @src("b") q(bob).
    rule @src("r-p") h(?x) :- p(?x).
    rule @src("r-q") h(?x) :- q(?x).
"#;

const ALT_WITHOUT_P: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    fact @src("b") q(bob).
    rule @src("r-p") h(?x) :- p(?x).
    rule @src("r-q") h(?x) :- q(?x).
"#;

fn atom(pred: &str, args: &[&str]) -> GroundAtom {
    GroundAtom::new(pred, args.iter().map(|arg| arg.to_string()).collect())
}

#[test]
fn retraction_matches_a_from_scratch_rebuild() {
    let mut knowledge = evaluate(&parse_program(ALT).unwrap()).unwrap();
    let retraction = knowledge.retract_atom(&atom("p", &["bob"])).unwrap();
    let rebuilt = evaluate(&parse_program(ALT_WITHOUT_P).unwrap()).unwrap();

    assert_eq!(retraction.retracted, 1);
    assert!(retraction.affected_predicates.contains(&"p".to_string()));
    assert!(retraction.affected_predicates.contains(&"h".to_string()));
    assert!(retraction.deleted_inferred >= 1);
    assert_eq!(knowledge.state_hash(), rebuilt.state_hash());
    assert_eq!(knowledge.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(knowledge.proof_hash(), rebuilt.proof_hash());
    assert_eq!(knowledge.stats.facts, 2);
    assert_eq!(knowledge.stats.observed, 1);
    assert_eq!(knowledge.stats.inferred, 1);

    assert!(matches!(
        knowledge.answer(&atom("p", &["bob"])),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("q", &["bob"])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("h", &["bob"])),
        Answer::Proven { .. }
    ));
}

#[test]
fn retracting_the_only_support_removes_the_conclusion() {
    let input = r#"
        pred p(agent).
        pred h(agent).
        fact @src("a") p(bob).
        rule @src("r") h(?x) :- p(?x).
    "#;
    let empty = r#"
        pred p(agent).
        pred h(agent).
        rule @src("r") h(?x) :- p(?x).
    "#;
    let mut knowledge = evaluate(&parse_program(input).unwrap()).unwrap();
    let retraction = knowledge.retract_atom(&atom("p", &["bob"])).unwrap();
    let rebuilt = evaluate(&parse_program(empty).unwrap()).unwrap();

    assert_eq!(retraction.retracted, 1);
    assert_eq!(knowledge.stats.facts, 0);
    assert_eq!(knowledge.state_hash(), rebuilt.state_hash());
    assert_eq!(knowledge.proof_hash(), rebuilt.proof_hash());
    assert!(matches!(
        knowledge.answer(&atom("h", &["bob"])),
        Answer::Unknown { .. }
    ));
}

#[test]
fn cli_retract_by_span() {
    let path = std::env::temp_dir().join(format!(
        "rheo-llm-retract-{}-{}.rhl",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(&path, ALT).unwrap();
    let binary = env!("CARGO_BIN_EXE_rheo-llm");

    let output = Command::new(binary)
        .arg("retract")
        .arg(&path)
        .arg("--span")
        .arg("a")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("retracted: 1"));
    assert!(stdout.contains("state hash:"));

    let missing = Command::new(binary)
        .arg("retract")
        .arg(&path)
        .arg("--span")
        .arg("nope")
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("no observed fact"));

    let _ = std::fs::remove_file(path);
}

fn scale_program(skip: &BTreeSet<usize>) -> String {
    let mut input = String::from("pred edge(agent, agent).\npred summary(agent).\n");
    for i in 0..10_000 {
        if skip.contains(&i) {
            continue;
        }
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("fact @src(\"hub\") edge(n5000, hub).\n");
    input.push_str("rule @src(\"r\") summary(?x) :- edge(?x, hub).\n");
    input
}

#[test]
fn hundred_retractions_on_10k_match_a_rebuild() {
    let program = parse_program(&scale_program(&BTreeSet::new())).unwrap();
    let mut knowledge = evaluate(&program).unwrap();

    let mut skip = BTreeSet::new();
    let mut samples = Vec::with_capacity(100);
    for i in 0..100 {
        skip.insert(i);
        let query = atom("edge", &[&format!("n{i}"), &format!("n{}", i + 1)]);
        let started = Instant::now();
        let retraction = knowledge.retract_atom(&query).unwrap();
        samples.push(started.elapsed());
        assert_eq!(retraction.retracted, 1);
    }

    samples.sort_unstable();
    let p95 = samples[94];
    let rebuilt = evaluate(&parse_program(&scale_program(&skip)).unwrap()).unwrap();
    assert_eq!(knowledge.state_hash(), rebuilt.state_hash());
    assert_eq!(knowledge.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(knowledge.proof_hash(), rebuilt.proof_hash());
    assert_eq!(knowledge.stats.facts, 9_902);
    if std::env::var("RHEO_LLM_STRICT_TIMING").is_ok() {
        assert!(
            p95 < Duration::from_millis(50),
            "100x10k retraction p95 exceeded 50 ms: {p95:?}"
        );
    }
    println!(
        "100 retractions on 10k: p95 {:?}, state/pointwise/proof hashes match rebuild, facts {}",
        p95, knowledge.stats.facts
    );
}
