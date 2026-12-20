//! Self-dogfood: exercise Rheo’s own documentation and Rust source with its
//! attested-prose, code-explanation, and CLI JSON provenance surfaces.
//! Attested quotes are checked against live repo files; missing files, missing
//! quotes, missing spans, or missing provenance fail.

use rheo_reason::adapter::CodeAdapter;
use rheo_reason::cross_ledger::{CrossLedger, Projection, source_digest};
use rheo_reason::first_order::evaluate_document;
use rheo_reason::propositional::Truth;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

#[test]
fn self_dogfood_docs_are_attested_and_decide() {
    let root = repo_root();
    let cases = [
        (
            "docs/whitepaper.md",
            "Every claim is a clause with a span.",
            "Every claim is a clause.",
            Truth::True,
        ),
        (
            "docs/testing.md",
            "Abstention is a result.",
            "Abstention is a result.",
            Truth::True,
        ),
        (
            "docs/testing.md",
            "Provenance is part of the answer.",
            "Provenance is part of the answer.",
            Truth::True,
        ),
    ];
    let mut attested = 0usize;
    let mut decided = 0usize;
    for (relative, quote, query, expected) in cases {
        let path = root.join(relative);
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
        let line = source
            .lines()
            .position(|text| text.contains(quote))
            .map(|index| index + 1)
            .unwrap_or_else(|| panic!("quote not found in {}: {quote}", path.display()));
        assert!(line >= 1);
        attested += 1;

        let outcome = evaluate_document(quote, query)
            .unwrap_or_else(|error| panic!("{relative}:{line}: {error}"));
        assert_eq!(outcome.truth, expected, "{relative}:{line}");
        assert!(!outcome.reading_provenance.is_empty(), "{relative}:{line}");
        assert!(
            outcome
                .reading_provenance
                .iter()
                .any(|trace| trace.line == Some(1) && !trace.atoms.is_empty()),
            "{relative}:{line}"
        );
        for trace in &outcome.reading_provenance {
            for atom in &trace.atoms {
                assert!(
                    outcome.frames.iter().any(|frame| &frame.key == atom),
                    "{relative}:{line} missing frame {atom}"
                );
            }
        }
        decided += 1;
    }
    assert_eq!(attested, 3);
    assert_eq!(decided, 3);

    let refusal_quote = "Every claim is a clause with a span.";
    let paper = fs::read_to_string(root.join("docs/whitepaper.md")).expect("whitepaper");
    assert!(paper.contains(refusal_quote));
    let line = paper
        .lines()
        .position(|text| text.contains(refusal_quote))
        .map(|index| index + 1)
        .expect("refusal source line");
    let error = evaluate_document(
        refusal_quote,
        "Every claim whose sentence is provenance is a clause.",
    )
    .expect_err("unsupported own-prose refusal");
    assert!(!error.reason.trim().is_empty(), "whitepaper:{line}");
    assert!(
        error.reason.contains("relative pronoun"),
        "whitepaper:{line}"
    );
    assert!(
        error.kind.code().starts_with("first_order_"),
        "whitepaper:{line}"
    );
}

#[test]
fn self_dogfood_rust_code_explains_deterministically_with_span() {
    let root = repo_root();
    let functions = [
        (
            "crates/rheo-reason/src/proofwriter.rs",
            "flatten_proof_value",
        ),
        ("crates/rheo-reason/src/local_frame.rs", "active_rules"),
    ];
    for (relative, function) in functions {
        let source = fs::read_to_string(root.join(relative))
            .unwrap_or_else(|error| panic!("read {relative}: {error}"));
        let (start, end) = rheo_rust::ADAPTER
            .function_range(&source, function)
            .unwrap_or_else(|| panic!("{relative}: {function} range"));
        assert!(start < end && end <= source.len(), "{relative}:{function}");
        let line = source[..start].lines().count() + 1;
        assert!(line >= 1);
        assert!(
            source[start..end].contains(&format!("fn {function}")),
            "{relative}:{line}"
        );
        let explanation = rheo_rust::ADAPTER
            .explain(&source, function)
            .unwrap_or_else(|error| panic!("{relative}:{line}: {error}"));
        assert!(!explanation.trim().is_empty(), "{relative}:{line}");
        let again = rheo_rust::ADAPTER
            .explain(&source, function)
            .unwrap_or_else(|error| panic!("{relative}:{line}: {error}"));
        assert_eq!(explanation, again, "code explanation must replay");
    }
}

#[test]
fn self_dogfood_cli_json_carries_provenance_and_missing_links() {
    let root = repo_root();
    let source = fs::read_to_string(root.join("docs/whitepaper.md")).expect("whitepaper");
    let quote = "Every claim is a clause with a span.";
    assert!(source.contains(quote));
    let dir = std::env::temp_dir().join(format!("rheo-self-dogfood-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("no-model")).expect("temp dir");
    let doc = dir.join("own-prose.md");
    fs::write(&doc, format!("{quote}\n")).expect("doc");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_MODEL_DIR", dir.join("no-model"))
        .args([
            doc.to_str().expect("path"),
            "true, false, or uncertain: Every claim is a clause.",
            "--json",
        ])
        .output()
        .expect("rheo JSON dogfood");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    let row = &value["rows"][0];
    assert_eq!(row["answer"], "TRUE", "{stdout}");
    assert!(
        row["reading_digest"]
            .as_str()
            .is_some_and(|digest| !digest.is_empty())
    );
    assert!(
        row["frames"]
            .as_array()
            .is_some_and(|frames| !frames.is_empty())
    );
    assert!(
        row["reading_provenance"]
            .as_array()
            .is_some_and(|traces| !traces.is_empty())
    );
    assert!(
        row["missing_links"]
            .as_array()
            .is_some_and(|links| links.is_empty())
    );
    assert!(
        row["active_rules"]
            .as_array()
            .is_some_and(|rules| !rules.is_empty())
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cross_projection_ledger_connects_own_prose_and_code() {
    let root = repo_root();
    let prose_rel = "docs/testing.md";
    let quote = "Provenance is part of the answer.";
    let prose_source = fs::read_to_string(root.join(prose_rel)).expect("testing.md");
    assert!(prose_source.contains(quote));
    let prose_line = prose_source
        .lines()
        .position(|line| line.contains(quote))
        .map(|index| index + 1)
        .expect("prose line");
    let outcome = evaluate_document(quote, quote).expect("own prose reading");

    let code_rel = "crates/rheo-reason/src/proofwriter.rs";
    let code_source = fs::read_to_string(root.join(code_rel)).expect("proofwriter.rs");
    let function = "provenance_complete";
    let (start, _) = rheo_rust::ADAPTER
        .function_range(&code_source, function)
        .expect("function range");
    let code_line = code_source[..start].lines().count() + 1;
    let explanation = rheo_rust::ADAPTER
        .explain(&code_source, function)
        .expect("function explanation");

    let mut ledger = CrossLedger::new();
    ledger
        .add_prose_reading(
            prose_rel,
            &format!("line {prose_line}"),
            &source_digest(&prose_source),
            &outcome,
        )
        .expect("prose projection");
    ledger
        .add_code_explanation(
            code_rel,
            &format!("line {code_line}"),
            &source_digest(&code_source),
            function,
            &explanation,
        )
        .expect("code projection");

    let certificate = ledger
        .query_distinction("provenance")
        .expect("shared provenance distinction");
    assert_eq!(certificate.prose.projection, Projection::Prose);
    assert_eq!(certificate.code.projection, Projection::Code);
    assert!(certificate.prose.span.contains(&prose_line.to_string()));
    assert!(certificate.code.span.contains(&code_line.to_string()));
    assert!(ledger.replay(&certificate));
    let claim_certificate = ledger
        .query_claim_distinction("provenance")
        .expect("shared semantic claim");
    assert_eq!(claim_certificate.prose.projection, Projection::Prose);
    assert_eq!(claim_certificate.code.projection, Projection::Code);
    assert!(claim_certificate.prose.subject.contains("provenance"));
    assert!(claim_certificate.prose.predicate.contains("part"));
    assert!(claim_certificate.code.subject.contains("provenance"));
    assert!(
        claim_certificate
            .edges
            .iter()
            .any(|edge| edge.rule == "prose_claim_attests_distinction")
    );
    assert!(
        claim_certificate
            .edges
            .iter()
            .any(|edge| edge.rule == "code_claim_attests_distinction")
    );
    assert!(ledger.replay_claim(&claim_certificate));
    let auto = ledger
        .query_shared_distinction()
        .expect("automatic shared distinction");
    assert!(ledger.replay(&auto));

    let missing_code = ledger
        .query_distinction("answer")
        .expect_err("prose-only distinction");
    assert_eq!(missing_code.missing_projection, Projection::Code);
    assert!(missing_code.detail.contains("code projection"));
    let missing_prose = ledger
        .query_distinction("complete")
        .expect_err("code-only distinction");
    assert_eq!(missing_prose.missing_projection, Projection::Prose);
    assert!(missing_prose.detail.contains("prose projection"));

    let mut changed = ledger.clone();
    changed
        .add_code_explanation(
            code_rel,
            &format!("line {}", code_line + 1),
            &source_digest("changed source"),
            function,
            "changed provenance explanation",
        )
        .expect("changed projection");
    assert!(!changed.replay(&certificate));
    assert!(!changed.replay_claim(&claim_certificate));
}
