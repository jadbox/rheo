//! Stage 5b: prose → spec over the declared mechanism lexicon, driven by the
//! corpus file, plus a small dev set for the newly declared cues.

use rheo_reason::spec::{Verdict, compare, project_prose};
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn predict(contract: &str, body: &str) -> (Verdict, String, String) {
    let left = project_prose("contract", contract).expect("contract projects");
    let right = project_prose("body", body).expect("body projects");
    let verdict = compare(&left, &right);
    let shape = left
        .effects
        .iter()
        .map(|effect| format!("{}:{}", effect.kind, effect.subject))
        .collect::<Vec<_>>()
        .join(",");
    (verdict, shape, left.claim)
}

#[test]
fn the_prose_mechanism_corpus_projects_to_specs() {
    let path = manifest().join("tests/gold/contract-body-holdout.tsv");
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing {}", path.display());
        }
        eprintln!("skip: {}", path.display());
        return;
    };
    let mut exact = 0usize;
    let mut wrong = 0usize;
    let mut refused = 0usize;
    let mut rows = 0usize;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 5 || fields[1] != "prose" {
            continue;
        }
        rows += 1;
        let (id, contract, body, gold) = (fields[0], fields[2], fields[3], fields[4]);
        let (verdict, shape, claim) = predict(contract, body);
        let observed = match &verdict {
            Verdict::Satisfies => "satisfies",
            Verdict::Violates(_) => "violates",
            Verdict::Refuses(_) => "unknown",
        };
        let outcome = if observed == "unknown" {
            refused += 1;
            "refused"
        } else if observed == gold {
            exact += 1;
            "exact"
        } else {
            wrong += 1;
            "wrong"
        };
        println!(
            "{id}\tgold={gold}\tobserved={observed}\t{outcome}\tspec={shape}\tclaim={claim:?}"
        );
        if let Verdict::Violates(reason) = &verdict {
            println!("  reason: {reason}");
        }
    }
    println!("spec-mechanisms: pairs={rows} exact={exact} wrong={wrong} refused={refused}");
    assert!(rows >= 8, "only {rows} prose pairs");
    assert_eq!(wrong, 0, "a spec verdict contradicted the corpus");
    assert_eq!(exact, rows, "not every prose pair was decided");
}

#[test]
fn the_declared_dev_cues_project() {
    let cases = [
        (
            "the valve opens on low pressure",
            "the valve opens on high pressure",
            "violates",
        ),
        (
            "the heater turns off when the temperature is above the setpoint",
            "when the temperature is above the setpoint the heater is switched off",
            "satisfies",
        ),
        (
            "the sensor reports the temperature every second",
            "the sensor reports the temperature every 2 seconds",
            "violates",
        ),
        (
            "the pump stops when the pressure exceeds the limit",
            "the pump starts when the pressure exceeds the limit",
            "violates",
        ),
        ("the valve is closed", "the valve is closed", "satisfies"),
    ];
    let mut exact = 0usize;
    for (contract, body, gold) in cases {
        let (verdict, shape, _) = predict(contract, body);
        let observed = match verdict {
            Verdict::Satisfies => "satisfies",
            Verdict::Violates(_) => "violates",
            Verdict::Refuses(_) => "unknown",
        };
        println!("dev\tgold={gold}\tobserved={observed}\tspec={shape}");
        if observed == gold {
            exact += 1;
        }
    }
    assert_eq!(exact, cases.len(), "a dev cue did not project");
}
