//! Data-only declarative `study` specs: zero per-domain Rust.
//!
//! Farm (robust water interval), diet (exact mg/g and calories/kcal conversions),
//! and carpentry (live document measurement binding with page citation).

use std::path::Path;
use std::process::Command;

fn run_study(spec: &str, text: Option<&Path>) -> serde_json::Value {
    let spec_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/gold/lp")
        .join(spec);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_rheo-agent"));
    cmd.arg("study").arg(&spec_path).arg("--json");
    if let Some(doc) = text {
        cmd.arg("--text").arg(doc);
    }
    let output = cmd.output().expect("run rheo-agent study");
    assert!(
        output.status.success(),
        "study {spec} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("json study output")
}

#[test]
fn farm_and_diet_specs_solve_with_units_and_robust_intervals() {
    // Farm: robust over water in [28000, 32000] liters -> worst-case 28000 ->
    // wheat=6, corn=4, profit=2400 USD.
    let farm = run_study("farm-spec.json", None);
    assert_eq!(farm["status"], "optimal");
    assert_eq!(farm["robust"], true);
    assert!((farm["objective"].as_f64().unwrap() - 2400.0).abs() < 1e-6);
    assert!((farm["values"]["wheat"].as_f64().unwrap() - 6.0).abs() < 1e-6);
    assert!((farm["values"]["corn"].as_f64().unwrap() - 4.0).abs() < 1e-6);
    assert_eq!(farm["certificate"].as_str().unwrap().len(), 16);
    assert!(!farm["sources"].as_array().unwrap().is_empty());

    // Diet: converts 12 g -> 12000 mg and 5 kcal -> 5000 calories ->
    // oats=5, beans=0, cost=10 USD.
    let diet = run_study("diet-spec.json", None);
    assert_eq!(diet["status"], "optimal");
    assert_eq!(diet["robust"], false);
    assert!((diet["objective"].as_f64().unwrap() - 10.0).abs() < 1e-6);
    assert!((diet["values"]["oats"].as_f64().unwrap() - 5.0).abs() < 1e-6);
    let convs: Vec<&str> = diet["conversions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(convs.contains(&"12 g = 12000 mg"), "conversions: {convs:?}");
    assert!(
        convs.contains(&"5 kcal = 5000 calories"),
        "conversions: {convs:?}"
    );
}

#[test]
fn carpentry_study_binds_live_book_measurement_with_citation() {
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sources/carpentry-for-boys.txt");
    if !doc.is_file() {
        eprintln!("skip: {} not found", doc.display());
        return;
    }
    let result = run_study("carpentry-study.json", Some(&doc));
    assert_eq!(result["status"], "optimal");
    assert_eq!(result["objective"], 3.0);
    assert_eq!(result["values"]["facing_board"], 3.0);
    assert_eq!(result["integer"], true);
    let convs: Vec<&str> = result["conversions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(
        convs.contains(&"10 feet = 120 inches"),
        "conversions: {convs:?}"
    );
    let sources: Vec<&str> = result["sources"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert!(
        sources
            .iter()
            .any(|s| s.starts_with("p72:") && s.contains("37")),
        "sources: {sources:?}"
    );
    assert_eq!(result["certificate"].as_str().unwrap().len(), 16);
}
