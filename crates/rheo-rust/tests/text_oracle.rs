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

/// The join plan, compiled: the nested equi-join and the inner-build/outer-probe
/// plan count the same pairs over every pair of lists of length 0..=3 over two
/// keys (225 cases), and five behavioral mutants die.
#[test]
fn the_join_plan_agrees_on_compiled_code() {
    let _ = rheo_rust::oracle::install();
    let mut lists: Vec<Vec<(u32, u32)>> = vec![Vec::new()];
    let mut frontier = vec![Vec::<(u32, u32)>::new()];
    for _ in 0..3 {
        let mut next = Vec::new();
        for prefix in &frontier {
            for key in 0..2u32 {
                let mut list = prefix.clone();
                list.push((key, list.len() as u32));
                next.push(list);
            }
        }
        lists.extend(next.iter().cloned());
        frontier = next;
    }
    let render = |list: &[(u32, u32)]| {
        let rows: Vec<String> = list.iter().map(|(k, t)| format!("({k}, {t})")).collect();
        format!("&[{}]", rows.join(", "))
    };
    let mut cases = Vec::new();
    for left in &lists {
        for right in &lists {
            cases.push(format!("({}, {})", render(left), render(right)));
        }
    }
    assert_eq!(cases.len(), 225);

    let reference = "let (xs, ys) = x;\nlet mut n = 0;\nfor (xk, _) in xs {\n    for (yk, _) in ys {\n        if xk == yk { n += 1; }\n    }\n}\nn";
    let candidate = "let (xs, ys) = x;\nlet mut index: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();\nfor (yk, _) in ys {\n    *index.entry(*yk).or_insert(0) += 1;\n}\nlet mut n = 0;\nfor (xk, _) in xs {\n    if let Some(c) = index.get(xk) { n += *c; }\n}\nn";
    let live = differential(&Differential {
        reference,
        candidate,
        input: "(&[(u32, u32)], &[(u32, u32)])",
        output: "usize",
        cases: &cases,
    });
    assert!(matches!(live, Verdict::Live { .. }), "{live:?}");

    let mutants = [
        (
            "overwrite bucket",
            candidate.replace(
                "*index.entry(*yk).or_insert(0) += 1;",
                "index.insert(*yk, 1);",
            ),
        ),
        ("off by one", candidate.replace("n += *c;", "n += *c + 1;")),
        (
            "drop a match",
            candidate.replace("n += *c;", "n += c.saturating_sub(1);"),
        ),
        (
            "constant key",
            candidate.replace("index.get(xk)", "index.get(&0)"),
        ),
        (
            "skip the first probe",
            candidate.replace("for (xk, _) in xs {", "for (xk, _) in xs.iter().skip(1) {"),
        ),
    ];
    for (name, mutant) in mutants {
        assert_ne!(mutant, candidate, "the {name} mutation did not apply");
        let verdict = differential(&Differential {
            reference,
            candidate: &mutant,
            input: "(&[(u32, u32)], &[(u32, u32)])",
            output: "usize",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "the {name} mutant survived: {verdict:?}"
        );
    }
}

/// The math theory's guard removal, compiled: `x >= 1.8 && x >= 1.75` and
/// `x >= 1.8` agree on every grid value around the boundary, and the weaker,
/// strict, and shifted mutants die.
#[test]
fn the_implied_guard_is_live_on_compiled_code() {
    let _ = rheo_rust::oracle::install();
    let reference = "if x >= 1.8 && x >= 1.75 { 1 } else { 0 }";
    let candidate = "if x >= 1.8 { 1 } else { 0 }";
    let cases: Vec<String> = [1.74, 1.75, 1.76, 1.799, 1.8, 1.801, 1.81, 2.0]
        .iter()
        .map(|value| format!("{value}f64"))
        .collect();
    let live = differential(&Differential {
        reference,
        candidate,
        input: "f64",
        output: "i32",
        cases: &cases,
    });
    assert!(matches!(live, Verdict::Live { .. }), "{live:?}");

    for (name, mutant) in [
        ("weaker", "if x >= 1.75 { 1 } else { 0 }"),
        ("strict", "if x > 1.8 { 1 } else { 0 }"),
        ("shifted", "if x >= 1.81 { 1 } else { 0 }"),
    ] {
        let verdict = differential(&Differential {
            reference,
            candidate: mutant,
            input: "f64",
            output: "i32",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "the {name} mutant survived: {verdict:?}"
        );
    }
}

/// The dual: `x <= 1.0 || x < 0.000001` and `x <= 1.0` agree on every grid
/// value, and a stronger disjunct, a strict bound, or a shift dies.
#[test]
fn the_dead_disjunct_is_live_on_compiled_code() {
    let _ = rheo_rust::oracle::install();
    let reference = "if x <= 1.0 || x < 0.000001 { 1 } else { 0 }";
    let candidate = "if x <= 1.0 { 1 } else { 0 }";
    let cases: Vec<String> = [0.0, 0.0000005, 0.5, 0.999, 1.0, 1.0000001, 2.0]
        .iter()
        .map(|value| format!("{value}f64"))
        .collect();
    let live = differential(&Differential {
        reference,
        candidate,
        input: "f64",
        output: "i32",
        cases: &cases,
    });
    assert!(matches!(live, Verdict::Live { .. }), "{live:?}");

    for (name, mutant) in [
        ("stronger", "if x < 0.000001 { 1 } else { 0 }"),
        ("strict", "if x < 1.0 { 1 } else { 0 }"),
        ("shifted", "if x <= 0.999 { 1 } else { 0 }"),
    ] {
        let verdict = differential(&Differential {
            reference,
            candidate: mutant,
            input: "f64",
            output: "i32",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "the {name} mutant survived: {verdict:?}"
        );
    }
}

#[test]
fn the_key_histogram_law_is_live_on_compiled_code() {
    let _ = rheo_rust::oracle::install();
    let source = "    let mut total = 0usize;\n    for &grade in grades {\n        let actual_count = blades.iter().filter(|b| b.count_ones() as usize == grade).count();\n        total += actual_count;\n    }\n    total";
    let (emitted, count) = rheo_reason::optimize::key_count_histogram(source);
    assert_eq!(count, 1, "the law did not fire\n{emitted}");
    let reference = format!("let (blades, grades) = x;\n{source}");
    let candidate = format!("let (blades, grades) = x;\n{emitted}");
    let cases: Vec<String> = vec![
        "(&[], &[])".to_string(),
        "(&[0usize], &[0usize])".to_string(),
        "(&[0, 1, 1], &[0, 1, 2])".to_string(),
        "(&[3, 7, 1, 7], &[0, 1, 2, 3])".to_string(),
    ];
    let verdict = differential(&Differential {
        reference: &reference,
        candidate: &candidate,
        input: "(&[usize], &[usize])",
        output: "usize",
        cases: &cases,
    });
    assert!(matches!(verdict, Verdict::Live { .. }), "{verdict:?}");
    for mutant in [
        emitted.replace("+= 1;", "+= 2;"),
        emitted.replace(".or_insert(0usize)", ".or_insert(1usize)"),
    ] {
        let candidate = format!("let (blades, grades) = x;\n{mutant}");
        let verdict = differential(&Differential {
            reference: &reference,
            candidate: &candidate,
            input: "(&[usize], &[usize])",
            output: "usize",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "a mutant survived: {verdict:?}\n{mutant}"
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
