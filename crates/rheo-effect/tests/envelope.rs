use plugin_api::Json;
use rheo_effect::{Basis, Body, Envelope, Row};

fn keys(json: &Json) -> Vec<String> {
    match json {
        Json::Object(pairs) => pairs.iter().map(|(key, _)| key.clone()).collect(),
        _ => Vec::new(),
    }
}

fn has_key(json: &Json, wanted: &str) -> bool {
    match json {
        Json::Object(pairs) => pairs
            .iter()
            .any(|(key, value)| key == wanted || has_key(value, wanted)),
        Json::Array(values) => values.iter().any(|value| has_key(value, wanted)),
        _ => false,
    }
}

fn string_value(json: &Json) -> String {
    match json {
        Json::String(value) => value.clone(),
        Json::Array(values) => values
            .iter()
            .map(string_value)
            .collect::<Vec<_>>()
            .join(" "),
        Json::Object(pairs) => pairs
            .iter()
            .map(|(key, value)| format!("{key} {}", string_value(value)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

#[test]
fn rows_and_an_artifact_have_one_shape() {
    let rows = Envelope::rows(
        Some("crates/foo".to_string()),
        Basis::Explicit {
            target: "crates/foo".to_string(),
        },
        vec![Row {
            label: "add".to_string(),
            detail: "takes 2 arguments; returns `i64`".to_string(),
        }],
    )
    .json();
    for key in [
        "status",
        "target",
        "source",
        "reason_code",
        "reason",
        "next",
        "rows",
    ] {
        assert!(keys(&rows).iter().any(|found| found == key), "{rows:?}");
    }

    let artifact = Envelope::artifact(
        None,
        Basis::Library {
            entry: "roll server".to_string(),
        },
        "clock(seconds)".to_string(),
        "std::time::Instant::now()".to_string(),
    )
    .json();
    for key in ["status", "target", "source", "artifact"] {
        assert!(
            keys(&artifact).iter().any(|found| found == key),
            "{artifact:?}"
        );
    }
    assert!(has_key(&artifact, "spec"), "{artifact:?}");
    assert!(has_key(&artifact, "rendered"), "{artifact:?}");
    match Envelope::artifact(None, Basis::None, "x".into(), "y".into()).body {
        Body::Artifact { .. } => {}
        Body::Rows(_) => panic!("an artifact is not a row"),
    }
}

#[test]
fn a_clock_artifact_carries_its_spec_not_a_timestamp() {
    let clock = Envelope::artifact(
        None,
        Basis::Attested {
            source: "docs/effects.md".to_string(),
            line: 7,
        },
        "clock(seconds)".to_string(),
        "std::time::Instant::now()".to_string(),
    )
    .json();
    assert!(string_value(&clock).contains("clock(seconds)"), "{clock:?}");
    assert!(string_value(&clock).contains("now()"), "{clock:?}");
    assert!(!has_key(&clock, "timestamp"), "{clock:?}");
    assert!(!has_key(&clock, "now"), "{clock:?}");
}

#[test]
fn a_refusal_is_a_code_and_a_reason() {
    let refused = Envelope::refused(
        Some("docs/x.md".to_string()),
        Basis::Explicit {
            target: "docs/x.md".to_string(),
        },
        "unknown_effect",
        "the effect is not in the declared catalog",
        vec!["rheo effect list".to_string()],
    )
    .json();
    let text = string_value(&refused);
    assert!(text.contains("refused"), "{refused:?}");
    assert!(text.contains("unknown_effect"), "{refused:?}");
    assert!(text.contains("rheo effect list"), "{refused:?}");
}

#[test]
fn the_renderer_is_compact_and_escapes() {
    let rendered = Envelope::rows(
        None,
        Basis::None,
        vec![Row {
            label: "a\"b".to_string(),
            detail: "line\nnext".to_string(),
        }],
    )
    .render();
    assert!(rendered.starts_with('{'), "{rendered}");
    assert!(rendered.contains("\"status\":\"ok\""), "{rendered}");
    assert!(rendered.contains("a\\\"b"), "{rendered}");
    assert!(rendered.contains("line\\nnext"), "{rendered}");
    assert!(!rendered.contains(' '), "{rendered}");
}
