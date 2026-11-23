//! The first book+LP gold: a measured guide coefficient drives a make plan.

use rheo_math::{eval, format_exact, to_f64};
use rheo_read::query;
use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn a_measured_board_binds_into_the_make_plan() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sources/carpentry-for-boys.txt");
    let Ok(text) = fs::read_to_string(&source) else {
        eprintln!("skip: {} not found", source.display());
        return;
    };

    let width = measure(&text, "How wide are the facing boards?");
    assert_eq!(width.0, "7");
    assert_eq!(width.1, "inches");
    let length = measure(&text, "How long are the two facing boards?");
    assert_eq!(length.0, "37");
    assert_eq!(length.1, "inches");
    assert!(length.2.contains("31 inches"), "quote: {}", length.2);
    let top = measure(&text, "How long is the table top?");
    assert_eq!(top.0, "42");
    assert_eq!(top.1, "inches");

    // 2 boards x 37" and 2 boards x 31", 1" thick and 7" wide.
    let feet = eval("2 * 7 * 37 / 144 + 2 * 7 * 31 / 144").expect("exact board feet");
    assert_eq!(format_exact(&feet), "119/18");
    let feet = to_f64(&feet);

    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/carpentry-make.rhl");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("make")
        .arg(&catalog)
        .arg("--goal")
        .arg("furnish")
        .arg("--param")
        .arg(format!("make_table.lumber={feet:.12}"))
        .arg("--json")
        .output()
        .expect("run rheo-agent make");
    assert!(
        output.status.success(),
        "make failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json plan");
    assert_eq!(value["status"], "optimal");
    assert!((value["cost"].as_f64().unwrap() - 27.0).abs() < 1e-6);
    assert!((value["counts"]["make_table"].as_f64().unwrap() - 2.0).abs() < 1e-6);
    assert!((value["counts"]["make_chair"].as_f64().unwrap() - 3.0).abs() < 1e-6);
    assert_eq!(value["params"][0]["action"], "make_table");
    assert_eq!(value["params"][0]["resource"], "lumber");
    assert!((value["params"][0]["value"].as_f64().unwrap() - feet).abs() < 1e-9);
    assert_eq!(value["certificate"].as_str().unwrap().len(), 16);
}

fn measure(text: &str, question: &str) -> (String, String, String) {
    let reply = query::measurement_reply(question, Some(text)).expect("measurement question");
    let (value, unit, _, sentence) = reply.measured().expect("measurement");
    (value.to_string(), unit.to_string(), sentence.to_string())
}
