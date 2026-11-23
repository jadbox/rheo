//! Make-plan LP over a catalog: costs, flows, capacities, and demands.

use std::path::Path;
use std::process::Command;

fn make(goal: &str) -> serde_json::Value {
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/make-plan.rhl");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("make")
        .arg(&catalog)
        .arg("--goal")
        .arg(goal)
        .arg("--json")
        .output()
        .expect("run rheo-agent make");
    assert!(
        output.status.success(),
        "make {goal} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("json make plan")
}

#[test]
fn make_plan_meets_three_goals_at_known_cost() {
    for (goal, cost, counts) in [
        (
            "furnish",
            37.0,
            [
                ("buy_wood", 2.0),
                ("hire_labor", 2.0),
                ("make_chair", 3.0),
                ("make_table", 2.0),
            ],
        ),
        (
            "chairs_only",
            21.0,
            [
                ("buy_wood", 1.0),
                ("hire_labor", 1.0),
                ("make_chair", 5.0),
                ("make_table", 0.0),
            ],
        ),
        (
            "tables_only",
            36.0,
            [
                ("buy_wood", 2.0),
                ("hire_labor", 2.0),
                ("make_chair", 0.0),
                ("make_table", 3.0),
            ],
        ),
    ] {
        let value = make(goal);
        assert_eq!(value["status"], "optimal");
        assert_eq!(value["goal"], goal);
        assert!((value["cost"].as_f64().unwrap() - cost).abs() < 1e-6);
        for (action, expected) in counts {
            let got = value["counts"]
                .get(action)
                .and_then(|count| count.as_f64())
                .unwrap_or(0.0);
            assert!(
                (got - expected).abs() < 1e-6,
                "{goal}: {action} {got} != {expected}"
            );
        }
        assert_eq!(value["certificate"].as_str().unwrap().len(), 16);
        for demand in ["chair", "table"] {
            if let Some(amount) = value["balances"]
                .get(demand)
                .and_then(|amount| amount.as_f64())
            {
                assert!(amount >= -1e-6, "{goal}: {demand} balance");
            }
        }
    }
}
