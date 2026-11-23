use rheo_reason::{Answer, GroundAtom, Tier, evaluate, ground, parse_atom, parse_program};
use std::collections::BTreeMap;
use std::process::Command;

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

const TEMPORAL: &str = include_str!("../../../examples/temporal.rhl");

fn query(input: &str) -> GroundAtom {
    let atom = parse_atom(input).unwrap();
    ground(&atom, &BTreeMap::new()).unwrap()
}

#[test]
fn state_change_is_an_interval_boundary() {
    let program = parse_program(TEMPORAL).unwrap();
    let knowledge = evaluate(&program).unwrap();
    let start = program.span_order("ch1:p14").unwrap();
    let boundary = program.span_order("ch4:p21").unwrap();

    let unsigned = query("unsigned(treaty)");
    let signed = query("signed(treaty)");
    let sign = query("sign(bob, treaty)");

    assert!(matches!(
        knowledge.answer_at(&unsigned, start),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer_at(&signed, start),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer_at(&unsigned, boundary),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer_at(&signed, boundary),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer_at(&sign, start),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer_at(&sign, boundary),
        Answer::Unknown { .. }
    ));

    let interval = knowledge.complex.interval_at(&sign, start).unwrap();
    assert_eq!(interval.start_order(), start);
    assert_eq!(interval.end_order(), boundary);
}

#[test]
fn cli_as_of_selects_the_state() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let example = root().join("examples/temporal.rhl");

    let before = Command::new(binary)
        .arg(&example)
        .arg("-p")
        .arg("unsigned(treaty)")
        .arg("--as-of")
        .arg("ch1:p14")
        .output()
        .unwrap();
    assert_eq!(before.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&before.stdout).contains("observed"));

    let after = Command::new(binary)
        .arg(&example)
        .arg("-p")
        .arg("unsigned(treaty)")
        .arg("--as-of")
        .arg("ch4:p21")
        .output()
        .unwrap();
    assert_eq!(after.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&after.stdout).contains("[unknown]"));

    let derived = Command::new(binary)
        .arg(&example)
        .arg("-p")
        .arg("sign(bob, treaty)")
        .arg("--as-of")
        .arg("ch1:p14")
        .output()
        .unwrap();
    assert_eq!(derived.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&derived.stdout).contains("inferred"));

    let unknown_span = Command::new(binary)
        .arg(&example)
        .arg("-p")
        .arg("unsigned(treaty)")
        .arg("--as-of")
        .arg("not:a:span")
        .output()
        .unwrap();
    assert_eq!(unknown_span.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&unknown_span.stderr).contains("unknown span"));
}
