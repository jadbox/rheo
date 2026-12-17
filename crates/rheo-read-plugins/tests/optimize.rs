//! Domain-free optimization prompt gold and document-grounded cutting test.

use rheo_read_plugins::plugins;
use std::fs;
use std::path::Path;

#[test]
fn optimization_prompt_gold_is_exact_and_sound() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../rheo-reason/tests/gold/optimize-prompts.tsv");
    let input = fs::read_to_string(&path).expect("optimize gold");
    let mut checked = 0usize;
    let mut false_answers = 0usize;
    for (line, raw) in input.lines().enumerate() {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = raw.split('\t').collect();
        assert_eq!(fields.len(), 6, "{}:{}", path.display(), line + 1);
        let expected_status = fields[0];
        let prompt = fields[5];
        let reply = plugins::optimize_reply(prompt, None);
        match expected_status {
            "passthrough" => {
                assert!(reply.is_none(), "{prompt}: should fall through");
            }
            "refused" => {
                let reply =
                    reply.unwrap_or_else(|| panic!("{prompt}: expected refusal, fell through"));
                if reply.verdict.status() == "answer" {
                    false_answers += 1;
                }
                assert_eq!(
                    reply.verdict.status(),
                    "refused",
                    "{prompt}: expected refused, got {} ({:?})",
                    reply.verdict.status(),
                    reply.reason()
                );
            }
            "answer" => {
                let reply =
                    reply.unwrap_or_else(|| panic!("{prompt}: expected answer, fell through"));
                assert_eq!(
                    reply.verdict.status(),
                    "answer",
                    "{prompt}: got {} ({:?})",
                    reply.verdict.status(),
                    reply.reason()
                );
                let opt = reply.optimized().expect("optimized verdict");
                let want_obj: f64 = fields[1].parse().expect("expected obj");
                assert!(
                    (opt.objective - want_obj).abs() < 1e-6,
                    "{prompt}: objective {} != {want_obj}",
                    opt.objective
                );
                let want_var = fields[2];
                let want_val: f64 = fields[3].parse().expect("expected val");
                let got_val = opt
                    .values
                    .iter()
                    .find(|(n, _, _)| n == want_var)
                    .map(|(_, v, _)| *v)
                    .unwrap_or_else(|| {
                        panic!(
                            "{prompt}: missing variable `{want_var}` in {:?}",
                            opt.values
                        )
                    });
                assert!(
                    (got_val - want_val).abs() < 1e-6,
                    "{prompt}: {want_var} = {got_val} != {want_val}"
                );
                let want_robust = fields[4] == "true";
                assert_eq!(opt.robust, want_robust, "{prompt}: robust");
                assert_eq!(opt.certificate.len(), 16, "{prompt}: certificate");
            }
            other => panic!("unknown status `{other}`"),
        }
        checked += 1;
    }
    println!("optimize prompt gold: rows={checked} exact={checked} false={false_answers}");
    assert_eq!(checked, 26);
    assert_eq!(false_answers, 0);
}

#[test]
fn document_grounded_cutting_cites_page_and_converts_units() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sources/carpentry-for-boys.txt");
    let Ok(text) = fs::read_to_string(&path) else {
        eprintln!("skip: {} not found", path.display());
        return;
    };
    let reply = plugins::optimize_reply(
        "I have 10 feet of lumber. How many facing boards can I cut?",
        Some(&text),
    )
    .expect("optimization");
    assert_eq!(reply.verdict.status(), "answer");
    let opt = reply.optimized().expect("optimized");
    assert_eq!(opt.objective, 3.0);
    assert!(
        opt.conversions.iter().any(|c| c == "10 feet = 120 inches"),
        "conversions: {:?}",
        opt.conversions
    );
    let rows = reply.rows();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].page, 72);
    assert!(rows[0].quote.contains("37") && rows[0].quote.contains("inches"));
    assert!(
        rows[0]
            .proof
            .as_deref()
            .unwrap_or("")
            .starts_with("src:p72:")
    );
}
