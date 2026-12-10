//! P11.4 slice 0: replay the known algorithmic wins as features.
//!
//! The engine has always been able to rewrite a shape it recognizes. The
//! question here is selection: with the feature's contract (its compiled
//! witness) and the declared cost order, does it choose the author's
//! realization? The two witnesses are the ones the laws already prove:
//! `mean_iou` (per-class rescan -> histogram) and the six-sum fusion.

use rheo_reason::feature::{choose, Choice, Feature, Realization, Witness};
use rheo_reason::refine::{Cost, ResourceProfile};

const RESCAN: &str = "let (a, b, classes) = x;
let mut sum = 0.0;
let mut used = 0;
for class in 0..classes {
    let intersection = a
        .iter()
        .zip(b.iter())
        .filter(|(a, b)| **a == class && **b == class)
        .count();
    let union = a
        .iter()
        .zip(b.iter())
        .filter(|(a, b)| **a == class || **b == class)
        .count();
    if union > 0 {
        sum += intersection as f64 / union as f64;
        used += 1;
    }
}";

const SUMS: &str = "let sf: f64 = x.iter().map(|(f, _)| *f).sum();
let sr: f64 = x.iter().map(|(_, r)| *r).sum();
let sfr: f64 = x.iter().map(|(f, r)| *f * *r).sum();
let srr: f64 = x.iter().map(|(_, r)| *r * *r).sum();
let sff: f64 = x.iter().map(|(f, _)| *f * *f).sum();
let raw: f64 = x.iter().map(|(f, r)| (f - r).abs()).sum();";

fn profile(passes: u32, allocs: Cost, space: Cost) -> ResourceProfile {
    ResourceProfile {
        passes,
        comparisons: Cost::Linear,
        allocs,
        extra_space: space,
    }
}

fn feature(name: &str, realizations: Vec<Realization>) -> Feature {
    Feature {
        name: name.to_string(),
        contract: "the covering test names the operation".to_string(),
        witnesses: vec!["the compiled differential grid".to_string()],
        realizations,
    }
}

#[test]
fn the_engine_chooses_the_histogram_over_the_per_class_rescan() {
    let _ = rheo_rust::oracle::install();
    let (cases, mutants) = rheo_reason::optimize::rescan_evidence()
        .expect("the rescan law's witness is installed");
    assert!(cases >= 4 && mutants >= 2, "witness {cases}/{mutants}");

    let (histogram, count) = rheo_reason::optimize::rescan_to_histogram(RESCAN);
    assert_eq!(count, 1, "the law did not fire:\n{histogram}");
    assert_eq!(
        histogram.matches("for (left, right) in").count(),
        1,
        "the histogram is not one pass:\n{histogram}"
    );
    assert_ne!(histogram, RESCAN, "the realization is a different operation");

    let feature = feature(
        "mean_iou",
        vec![
            Realization {
                name: "per-class rescan".to_string(),
                profile: profile(2, Cost::Zero, Cost::Const),
                witness: Witness::Passed { cases },
            },
            Realization {
                name: "histogram".to_string(),
                profile: profile(1, Cost::Const, Cost::Linear),
                witness: Witness::Passed { cases },
            },
        ],
    );
    match choose(&feature) {
        Choice::Selected {
            name,
            profile,
            cases: chosen,
        } => {
            assert_eq!(name, "histogram");
            assert_eq!(profile.passes, 1);
            assert_eq!(chosen, cases);
        }
        other => panic!("the author's realization was not chosen: {other:?}"),
    }
}

/// The falsifier: the cheaper body without a witness is not a candidate, even
/// though its cost is better. `|| None` is the no-oracle run the law refuses.
#[test]
fn a_cheaper_realization_without_its_witness_is_refused() {
    let _ = rheo_rust::oracle::install();
    let (_, count) = rheo_reason::optimize::rescan_with(RESCAN, || None);
    assert_eq!(count, 0, "the law fires without a certificate");
    let feature = feature(
        "mean_iou",
        vec![Realization {
            name: "histogram".to_string(),
            profile: profile(1, Cost::Const, Cost::Linear),
            witness: Witness::Unproved,
        }],
    );
    match choose(&feature) {
        Choice::Refused { tried, reasons } => {
            assert_eq!(tried, 1);
            assert!(reasons[0].contains("no witness"), "{reasons:?}");
        }
        other => panic!("an unproved cheaper body was selected: {other:?}"),
    }
}

#[test]
fn the_engine_chooses_one_pass_over_six_sums() {
    let _ = rheo_rust::oracle::install();
    let (cases, mutants) =
        rheo_reason::optimize::sum_evidence().expect("the sum law's witness is installed");
    assert!(cases >= 4 && mutants >= 2, "witness {cases}/{mutants}");
    let (fused, count) = rheo_reason::optimize::fused_sums(SUMS);
    assert_eq!(count, 1, "the law did not fire:\n{fused}");
    assert_eq!(
        fused.matches("for (").count(),
        1,
        "the fused sum is not one loop:\n{fused}"
    );
    let feature = feature(
        "combined_gate totals",
        vec![
            Realization {
                name: "six sum passes".to_string(),
                profile: profile(6, Cost::Zero, Cost::Const),
                witness: Witness::Passed { cases },
            },
            Realization {
                name: "one fused pass".to_string(),
                profile: profile(1, Cost::Zero, Cost::Const),
                witness: Witness::Passed { cases },
            },
        ],
    );
    match choose(&feature) {
        Choice::Selected { name, profile, .. } => {
            assert_eq!(name, "one fused pass");
            assert_eq!(profile.passes, 1);
        }
        other => panic!("the fused realization was not chosen: {other:?}"),
    }
}
