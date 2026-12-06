use plugin_api::Json;
use rheo_effect::{Basis, Body, Envelope, Next, row};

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
        vec![row("add", "takes 2 arguments; returns `i64`")],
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
        vec![Basis::Library {
            entry: "roll server".to_string(),
        }],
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
    match Envelope::artifact(None, Basis::None, "x".into(), "y".into(), Vec::new()).body {
        Body::Artifact { .. } => {}
        Body::Plan(_) => panic!("an artifact is not a plan"),
        Body::Rows(_) => panic!("an artifact is not a row"),
    }
}

#[test]
fn an_artifact_lists_every_part_basis() {
    let mixed = Envelope::artifact(
        None,
        Basis::None,
        "page".to_string(),
        "hello".to_string(),
        vec![
            Basis::Declared,
            Basis::Book {
                name: "effects".to_string(),
                page: 12,
                region: "row 3".to_string(),
            },
        ],
    )
    .render();
    assert!(mixed.contains("\"declared\""), "{mixed}");
    assert!(mixed.contains("\"book\""), "{mixed}");
    assert!(mixed.contains("\"basis\""), "{mixed}");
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
        vec![Basis::Attested {
            source: "docs/effects.md".to_string(),
            line: 7,
        }],
    )
    .json();
    assert!(string_value(&clock).contains("clock(seconds)"), "{clock:?}");
    assert!(string_value(&clock).contains("now()"), "{clock:?}");
    assert!(!has_key(&clock, "timestamp"), "{clock:?}");
    assert!(!has_key(&clock, "now"), "{clock:?}");
}

#[test]
fn the_envelope_keys_are_the_parity_witness() {
    let envelope = Envelope::rows(
        Some("notes.txt".to_string()),
        Basis::None,
        vec![Json::string("row")],
    );
    let Json::Object(pairs) = envelope.json() else {
        panic!("an envelope is an object");
    };
    let keys: Vec<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, rheo_effect::ENVELOPE_KEYS);
}

#[test]
fn an_external_tool_result_has_its_own_basis() {
    let envelope = Envelope::rows(
        None,
        Basis::External {
            tool: "webfetch".to_string(),
            uri: Some("https://example.com/a".to_string()),
        },
        vec![row("external", "example body")],
    )
    .json();
    let Json::Object(pairs) = &envelope else {
        panic!("an envelope is an object");
    };
    let source = pairs
        .iter()
        .find(|(key, _)| key == "source")
        .map(|(_, value)| value)
        .expect("source");
    let Json::Object(source) = source else {
        panic!("a basis is an object");
    };
    assert!(source.iter().any(|(key, value)| {
        key == "kind" && matches!(value, Json::String(kind) if kind == "external")
    }));
    assert!(source.iter().any(|(key, value)| {
        key == "tool" && matches!(value, Json::String(tool) if tool == "webfetch")
    }));
    let text = envelope.render();
    assert!(text.contains("\"kind\":\"external\""), "{text}");
    assert!(!text.contains("\"kind\":\"attested\""), "{text}");
}

#[test]
fn a_stale_reader_is_named() {
    let message = rheo_effect::stale_reader("rheo-read: unknown option --contract-version")
        .expect("the handshake refusal is recognised");
    assert!(message.contains("cargo build -p rheo-read"), "{message}");
    assert!(message.contains("RHEO_READ_BIN"), "{message}");
    assert!(rheo_effect::stale_reader("rheo-read: no mode").is_none());
    assert_eq!(rheo_effect::ENVELOPE_CONTRACT, 1);
}

#[test]
fn a_refusal_carries_a_next_step() {
    assert!(
        Next::many(&[]).is_none(),
        "an empty refusal is not constructible"
    );
    let next = Next::command("rheo doctor");
    assert_eq!(next.as_slice(), ["rheo doctor"]);
    let refused = Envelope::refused(
        None,
        Basis::None,
        "unsupported_request",
        "no source supports the question",
        next,
    );
    assert_eq!(refused.next, vec!["rheo doctor".to_string()]);
    assert!(refused.next.iter().all(|step| !step.trim().is_empty()));

    let mut envelope = Envelope::rows(None, Basis::None, Vec::new());
    envelope.unknown(
        "no_attested_answer",
        "no attested answer",
        Next::question("which document states it?"),
    );
    assert_eq!(envelope.next, vec!["which document states it?".to_string()]);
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
        Next::command("rheo effect list"),
    )
    .json();
    let text = string_value(&refused);
    assert!(text.contains("refused"), "{refused:?}");
    assert!(text.contains("unknown_effect"), "{refused:?}");
    assert!(text.contains("rheo effect list"), "{refused:?}");
}

#[test]
fn the_renderer_is_compact_and_escapes() {
    let rendered = Envelope::rows(None, Basis::None, vec![row("a\"b", "line\nnext")]).render();
    assert!(rendered.starts_with('{'), "{rendered}");
    assert!(rendered.contains("\"status\":\"ok\""), "{rendered}");
    assert!(rendered.contains("a\\\"b"), "{rendered}");
    assert!(rendered.contains("line\\nnext"), "{rendered}");
    assert!(!rendered.contains(' '), "{rendered}");
}

#[test]
fn the_status_is_constructor_only_and_read_by_accessor() {
    let mut envelope = Envelope::rows(None, Basis::None, Vec::new());
    assert_eq!(envelope.status(), rheo_effect::Status::Ok);
    envelope = envelope.with_status(rheo_effect::Status::Unknown);
    assert_eq!(envelope.status(), rheo_effect::Status::Unknown);
    // The refusal constructor always carries a concrete next step.
    let refused = Envelope::refused(
        None,
        Basis::None,
        "unsupported_request",
        "no source supports the question",
        Next::command("rheo doctor"),
    );
    assert_eq!(refused.status(), rheo_effect::Status::Refused);
    assert!(!refused.next.is_empty(), "a refusal must carry a next step");
}
