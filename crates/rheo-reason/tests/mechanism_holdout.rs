//! Held-out mechanism set: new sentences over the declared cues, measured
//! once through the 5d round trip (prose contract -> synthesized code -> code
//! spec -> prose body). A refusal is a coverage gap; a wrong verdict is a bug.

use rheo_reason::spec::{Verdict, compare, project_code_source, project_prose};
use rheo_reason::spec_rust::{synth};
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_held_out_mechanisms_round_trip() {
    let path = manifest().join("tests/gold/mechanism-holdout.tsv");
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
        if fields.len() < 5 || fields[1] != "mechanism" {
            continue;
        }
        rows += 1;
        let (id, contract, body, gold) = (fields[0], fields[2], fields[3], fields[4]);
        let Ok(contract_spec) = project_prose("contract", contract) else {
            refused += 1;
            println!("{id}\tgold={gold}\tobserved=unknown\trefused\tcontract did not project");
            continue;
        };
        let Ok(generated) = synth(&contract_spec) else {
            refused += 1;
            println!("{id}\tgold={gold}\tobserved=unknown\trefused\tsynth refused");
            continue;
        };
        let Ok(code) = project_code_source("generated", &generated.source) else {
            refused += 1;
            println!("{id}\tgold={gold}\tobserved=unknown\trefused\tcode did not project");
            continue;
        };
        let Ok(prose) = project_prose("body", body) else {
            refused += 1;
            println!("{id}\tgold={gold}\tobserved=unknown\trefused\tbody did not project");
            continue;
        };
        let verdict = compare(&code, &prose);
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
            "{id}\tgold={gold}\tobserved={observed}\t{outcome}\tfn={}",
            generated.name
        );
        if let Verdict::Violates(reason) = &verdict {
            println!("  reason: {reason}");
        }
    }
    println!("mechanism-holdout: pairs={rows} exact={exact} wrong={wrong} refused={refused}");
    assert!(rows >= 10, "only {rows} held-out rows");
    assert_eq!(wrong, 0, "a held-out verdict contradicted the corpus");
    assert_eq!(exact + refused, rows);
}
