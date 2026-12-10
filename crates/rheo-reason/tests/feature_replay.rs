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
        role: rheo_reason::feature::Role::Production,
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

/// The variant keeps the same contract and changes the spelling: the filter
/// chains are one line each and the accumulator is `t = t + v`. The source-line
/// law refuses it; the contract generator must still see the operation.
const VARIANT: &str = "pub fn mean_iou(a: &[u8], b: &[u8], classes: usize) -> (f64, usize) {
    let mut sum = 0.0;
    let mut used = 0;
    for class in 0..classes {
        let intersection = a.iter().zip(b.iter()).filter(|(a, b)| **a == class && **b == class).count();
        let union = a.iter().zip(b.iter()).filter(|(a, b)| **a == class || **b == class).count();
        if union > 0 {
            sum = sum + intersection as f64 / union as f64;
            used = used + 1;
        }
    }
    (sum / used as f64, used)
}
";

const VARIANT_BODY: &str = "let mut sum = 0.0;
    let mut used = 0;
    for class in 0..classes {
        let intersection = a.iter().zip(b.iter()).filter(|(a, b)| **a == class && **b == class).count();
        let union = a.iter().zip(b.iter()).filter(|(a, b)| **a == class || **b == class).count();
        if union > 0 {
            sum = sum + intersection as f64 / union as f64;
            used = used + 1;
        }
    }
    (sum / used as f64, used)";

fn harness(reference: &str, candidate: &str) -> String {
    format!(
        r#"fn reference(a: &[usize], b: &[usize], classes: usize) -> (f64, usize) {{
{reference}
}}
fn candidate(a: &[usize], b: &[usize], classes: usize) -> (f64, usize) {{
{candidate}
}}
fn sets() -> Vec<Vec<usize>> {{
    let mut out: Vec<Vec<usize>> = vec![Vec::new()];
    let mut frontier = out.clone();
    for _ in 0..2 {{
        let mut next = Vec::new();
        for value in &frontier {{
            for label in 0..=2usize {{
                let mut longer = value.clone();
                longer.push(label);
                next.push(longer);
            }}
        }}
        out.extend(next.iter().cloned());
        frontier = next;
    }}
    out
}}
fn same(left: f64, right: f64) -> bool {{
    left == right || (left.is_nan() && right.is_nan())
}}
fn main() {{
    let sets = sets();
    let mut cases = 0usize;
    for a in &sets {{
        for b in &sets {{
            for classes in 0..=3usize {{
                cases += 1;
                let want = reference(a, b, classes);
                let got = candidate(a, b, classes);
                if !same(want.0, got.0) || want.1 != got.1 {{
                    println!("mismatch a={{a:?}} b={{b:?}} classes={{classes}} want={{want:?}} got={{got:?}}");
                    std::process::exit(1);
                }}
            }}
        }}
    }}
    println!("ok {{cases}}");
}}
"#
    )
}

fn run_harness(source: &str, tag: &str) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("rheo-feature-replay-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("grid.rs");
    std::fs::write(&file, source).expect("grid");
    let binary = dir.join("grid");
    let build = std::process::Command::new("rustc")
        .args(["--edition", "2021"])
        .arg(&file)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("rustc runs");
    if !build.status.success() {
        return (false, String::from_utf8_lossy(&build.stderr).into_owned());
    }
    let run = std::process::Command::new(&binary)
        .output()
        .expect("the grid runs");
    (
        run.status.success(),
        String::from_utf8_lossy(&run.stdout).into_owned(),
    )
}

/// P11.4: the alternative comes from the **contract**, not from the source's
/// shape. The variant is refused by the source-line law, explained to the same
/// Spec, and the contract generator emits the histogram; the compiled grid is
/// the witness, and a seeded mutant must die.
#[test]
fn the_histogram_is_generated_from_the_contract_for_a_body_the_line_law_refuses() {
    // The source-line law does not see this layout.
    let (_, refused) = rheo_reason::optimize::rescan_to_histogram(VARIANT);
    assert_eq!(refused, 0, "the line law must refuse the variant layout");

    // The contract still does: same Spec, same operation.
    let prose = rheo_rust::code_prose::explain_function(VARIANT).expect("the variant explains");
    let spec = rheo_reason::spec::project_prose("core", &prose).expect("the variant projects");
    let generated = rheo_reason::feature::histogram_body_from_spec(&spec)
        .expect("the contract generates the histogram");
    assert!(
        generated.matches("for (left, right) in").count() == 1
            && generated.matches("for class in").count() == 1,
        "the generated realization is one pass plus one class loop:\n{generated}"
    );

    // The witness: the generated body agrees with the variant on the grid.
    let (green, output) = run_harness(&harness(VARIANT_BODY, &generated), "green");
    let cases: usize = output
        .trim()
        .strip_prefix("ok ")
        .and_then(|count| count.parse().ok())
        .unwrap_or(0);
    assert!(green, "the generated histogram failed the grid: {output}");
    // 13 label sets (lengths 0..=2 over three labels) x 13 x classes 0..=3.
    assert_eq!(cases, 676, "the grid width is the denominator: {output}");

    let selection = feature(
        "mean_iou",
        vec![
            Realization {
                name: "per-class rescan (variant)".to_string(),
                profile: profile(2, Cost::Zero, Cost::Const),
                witness: Witness::Passed { cases },
            },
            Realization {
                name: "histogram (from the contract)".to_string(),
                profile: profile(1, Cost::Const, Cost::Linear),
                witness: Witness::Passed { cases },
            },
        ],
    );
    match choose(&selection) {
        Choice::Selected { name, profile, .. } => {
            assert_eq!(name, "histogram (from the contract)");
            assert_eq!(profile.passes, 1);
        }
        other => panic!("the contract-derived realization was not chosen: {other:?}"),
    }

    // The falsifier: the cheaper body with a seeded defect fails the same grid,
    // so it is refused and the reference is selected by name.
    // Double only the intersection count: doubling both would cancel in the
    // ratio, so the mutant must be asymmetric.
    let mutant = generated.replace(
        "intersection.get_mut(*left as usize) {\n            *slot += 1;",
        "intersection.get_mut(*left as usize) {\n            *slot += 2;",
    );
    assert_ne!(mutant, generated, "the mutant replaced the intersection count");
    let (green, output) = run_harness(&harness(VARIANT_BODY, &mutant), "mutant");
    assert!(!green, "the seeded mutant survived the grid");
    let first = output
        .lines()
        .find(|line| line.starts_with("mismatch"))
        .unwrap_or("the grid disagreed")
        .to_string();
    let with_mutant = feature(
        "mean_iou",
        vec![
            Realization {
                name: "per-class rescan (variant)".to_string(),
                profile: profile(2, Cost::Zero, Cost::Const),
                witness: Witness::Passed { cases },
            },
            Realization {
                name: "histogram (mutant)".to_string(),
                profile: profile(1, Cost::Const, Cost::Linear),
                witness: Witness::Failed { cases, first },
            },
        ],
    );
    match choose(&with_mutant) {
        Choice::Selected { name, .. } => assert_eq!(name, "per-class rescan (variant)"),
        other => panic!("a failing cheaper body was selected: {other:?}"),
    }
}
