//! Self-dogfood: exercise Rheo’s own documentation and Rust source with its
//! attested-prose and code-explanation surfaces. Attested quotes are checked
//! against the live repo files; missing files or missing quotes fail.

use rheo_reason::adapter::CodeAdapter;
use rheo_reason::first_order::evaluate_document;
use rheo_reason::propositional::Truth;
use std::fs;
use std::path::PathBuf;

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
    assert_eq!(attested, 2);
    assert_eq!(decided, 2);
}

#[test]
fn self_dogfood_rust_code_explains_deterministically_with_span() {
    let root = repo_root();
    let relative = "crates/rheo-reason/src/proofwriter.rs";
    let path = root.join(relative);
    let source = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let (start, end) = rheo_rust::ADAPTER
        .function_range(&source, "flatten_proof_value")
        .expect("flatten_proof_value range");
    assert!(start < end && end <= source.len(), "{relative}");
    let line = source[..start].lines().count() + 1;
    assert!(line >= 1);
    assert!(source[start..end].contains("fn flatten_proof_value"));
    let explanation = rheo_rust::ADAPTER
        .explain(&source, "flatten_proof_value")
        .expect("adapter explanation");
    assert!(!explanation.trim().is_empty(), "{relative}:{line}");
    let again = rheo_rust::ADAPTER
        .explain(&source, "flatten_proof_value")
        .expect("adapter explanation replay");
    assert_eq!(explanation, again, "code explanation must replay");
    assert!(
        explanation
            .to_ascii_lowercase()
            .contains("flatten_proof_value")
            || explanation.to_ascii_lowercase().contains("value"),
        "{relative}:{line}: {explanation}"
    );
}
