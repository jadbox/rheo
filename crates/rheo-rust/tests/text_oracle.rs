//! The emitted count fusion, compiled and run: the two-pass reference and the
//! law's own output over every small bit vector.

use rheo_rust::oracle::{Differential, Verdict, differential};

fn cases() -> Vec<String> {
    // Every independent pair (a, b) for each row: 4^len vectors, so a mutant
    // that reads the wrong column cannot hide behind a symmetric input.
    let mut out = Vec::new();
    for len in 0..=3usize {
        for code in 0..4usize.pow(len as u32) {
            let rows: Vec<String> = (0..len)
                .map(|i| {
                    let pair = (code >> (2 * i)) & 3;
                    format!("[{}, {}]", pair & 1, (pair >> 1) & 1)
                })
                .collect();
            out.push(format!("&[{}]", rows.join(", ")));
        }
    }
    out
}


/// The e-graph's argmin realization, compiled: the stable sort + first and the
/// one-scan minimum return the same element, and the tie/max mutants die.
#[test]
fn the_argmin_realization_agrees_on_compiled_code() {
    let _ = rheo_rust::oracle::install();
    let mut cases = Vec::new();
    let mut frontier = vec![Vec::<(i64, usize)>::new()];
    cases.push("&[]".to_string());
    for _ in 0..4 {
        let mut next = Vec::new();
        for prefix in &frontier {
            for key in 0..3i64 {
                let mut list = prefix.clone();
                list.push((key, list.len()));
                next.push(list);
            }
        }
        for list in &next {
            let rows: Vec<String> = list.iter().map(|(k, t)| format!("({k}, {t})")).collect();
            cases.push(format!("&[{}]", rows.join(", ")));
        }
        frontier = next;
    }
    let reference = "let mut v = x.to_vec(); v.sort_by_key(|e| e.0); v.first().map(|e| e.1)";
    let live = differential(&Differential {
        reference,
        candidate: "x.iter().min_by_key(|e| e.0).map(|e| e.1)",
        input: "&[(i64, usize)]",
        output: "Option<usize>",
        cases: &cases,
    });
    assert!(matches!(live, Verdict::Live { .. }), "{live:?}");

    for (name, candidate) in [
        (
            "last tie",
            "x.iter().rev().min_by_key(|e| e.0).map(|e| e.1)",
        ),
        ("max", "x.iter().max_by_key(|e| e.0).map(|e| e.1)"),
    ] {
        let verdict = differential(&Differential {
            reference,
            candidate,
            input: "&[(i64, usize)]",
            output: "Option<usize>",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "the {name} mutant survived: {verdict:?}"
        );
    }
}

#[test]
fn the_law_output_matches_the_two_pass_reference_on_compiled_code() {
    // The engine is process-free; this boundary installs the Rust oracle.
    let _ = rheo_rust::oracle::install();
    let source = "    let field = base_bits.iter().filter(|bit| bit[0] != 0).count();\n    let stale = base_bits.iter().filter(|bit| bit[1] != 0).count();\n";
    let (emitted, count) = rheo_reason::optimize::two_pass_counts(source);
    assert_eq!(count, 1, "the law did not fire\n{emitted}");
    // The law's statements are the candidate; the reference is the two scans.
    let candidate = format!("{}\n(field, stale)", emitted.replace("base_bits", "x"));
    let reference =
        "(x.iter().filter(|bit| bit[0] != 0).count(), x.iter().filter(|bit| bit[1] != 0).count())";
    let cases = cases();
    let verdict = differential(&Differential {
        reference,
        candidate: &candidate,
        input: "&[[i32; 2]]",
        output: "(usize, usize)",
        cases: &cases,
    });
    assert!(matches!(verdict, Verdict::Live { .. }), "{verdict:?}");

    // Two seeded mutants must die: the second counter doubled, and the second
    // predicate reading the first column.
    for mutant in [
        emitted.replace("stale += 1;", "stale += 2;"),
        emitted.replace("bit[1] != 0", "bit[0] != 0"),
    ] {
        let candidate = format!("{}\n(field, stale)", mutant.replace("base_bits", "x"));
        let verdict = differential(&Differential {
            reference,
            candidate: &candidate,
            input: "&[[i32; 2]]",
            output: "(usize, usize)",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "a mutant survived: {verdict:?}\n{mutant}"
        );
    }
}
