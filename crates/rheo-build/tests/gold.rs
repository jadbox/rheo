//! Construction gold: exact artifacts or exact refusals.

use std::fs;
use std::path::Path;

#[test]
fn construction_gold_is_exact() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold");
    let cases = fs::read_to_string(dir.join("cases.tsv")).expect("cases");
    let mut count = 0usize;
    for line in cases.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        assert!((4..=5).contains(&fields.len()), "case line: {line}");
        let destination = fields.get(4).copied().unwrap_or("");
        let (name, prompt, expected, source) = (fields[0], fields[1], fields[2], fields[3]);
        count += 1;
        let data = if source == "-" {
            rheo_build::SourceData::default()
        } else {
            rheo_build::SourceData::from_text(
                &fs::read_to_string(dir.join(source)).expect("source"),
            )
        };
        let result = rheo_build::parse_request(prompt)
            .and_then(|request| request.ok_or_else(|| "not a construction request".to_string()))
            .and_then(|request| {
                let actual_destination = request
                    .destination
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                if actual_destination != destination {
                    return Err(format!(
                        "destination mismatch: `{actual_destination}` != `{destination}`"
                    ));
                }
                rheo_build::solve_request(request, &data)
            })
            .and_then(|build| rheo_build::render(&build.artifact));
        if let Some(reason) = expected.strip_prefix("!refuse:") {
            let error = result.expect_err(&format!("{name}: expected refusal"));
            assert!(
                error.contains(reason),
                "{name}: `{error}` does not contain `{reason}`"
            );
        } else {
            let actual = result.unwrap_or_else(|error| panic!("{name}: {error}"));
            let expected =
                fs::read_to_string(dir.join("expected").join(expected)).expect("expected artifact");
            assert_eq!(
                actual.trim_end(),
                expected.trim_end(),
                "{name}: artifact mismatch"
            );
        }
    }
    assert_eq!(count, 34, "construction gold case count");
}
