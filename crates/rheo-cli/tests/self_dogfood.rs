//! Self-dogfood: exercise Rheo’s own documentation and Rust source with its
//! attested-prose, code-explanation, and CLI JSON provenance surfaces.
//! Attested quotes are checked against live repo files; missing files, missing
//! quotes, missing spans, or missing provenance fail.

use rheo_reason::adapter::CodeAdapter;
use rheo_reason::cross_ledger::{CrossGapKind, CrossLedger, Projection, source_digest};
use rheo_reason::field::Field;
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
fn cross_projection_ledger_requires_lawful_own_form_connector() {
    let root = repo_root();

    // Shared words are not a connector: own prose and own code that merely
    // mention `provenance` refuse with the named no-lawful-connector gap.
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
    let code_slice =
        rheo_reason::adapter::function_slice(&code_source, function).expect("function slice");
    let explanation = rheo_rust::ADAPTER
        .explain(&code_source, function)
        .expect("function explanation");
    let code_core = rheo_rust::code_prose::core_of(code_slice).expect("function core");

    let mut lexical = CrossLedger::new();
    lexical
        .add_prose_reading(
            prose_rel,
            &format!("line {prose_line}"),
            &source_digest(&prose_source),
            &outcome,
        )
        .expect("prose reading");
    assert!(lexical.claims().iter().any(|node| {
        node.projection == Projection::Prose
            && node.form_key.is_some()
            && !node.grid_atoms.is_empty()
    }));
    lexical
        .add_code_explanation(
            code_rel,
            &format!("line {code_line}"),
            &source_digest(&code_source),
            function,
            &explanation,
        )
        .expect("code explanation");
    let gap = lexical
        .query_claim_distinction("provenance")
        .expect_err("code has no canonical form");
    assert_eq!(gap.kind, CrossGapKind::NoLawfulConnector);
    assert_eq!(gap.kind.code(), "no_lawful_connector");
    assert_eq!(gap.missing_projection, None);
    assert!(gap.detail.contains("one or both lack"));
    let missing_code = lexical
        .query_claim_distinction("answer")
        .expect_err("prose-only distinction");
    assert_eq!(missing_code.kind, CrossGapKind::MissingCodeSupport);
    assert_eq!(missing_code.missing_projection, Some(Projection::Code));
    let missing_prose = lexical
        .query_claim_distinction("complete")
        .expect_err("code-only distinction");
    assert_eq!(missing_prose.kind, CrossGapKind::MissingProseSupport);
    assert_eq!(missing_prose.missing_projection, Some(Projection::Prose));
    lexical
        .add_code_core(
            code_rel,
            &format!("line {code_line}"),
            &source_digest(&code_source),
            function,
            &explanation,
            &code_core,
        )
        .expect("code form");
    let refused = lexical
        .query_claim_distinction("provenance")
        .expect_err("incompatible canonical forms");
    assert_eq!(refused.kind, CrossGapKind::OrderRefused);
    assert_eq!(refused.kind.code(), "order_refused");
    assert_eq!(refused.order_refusal.as_deref(), Some("no_common_form"));
    assert!(refused.detail.contains("cross-projection order refused"));

    // A lawful own pair: the deterministic explanation sentence projects to a
    // Spec that joins the function's CoreIR through the one cross-order law.
    let form_rel = "crates/rheo-reason/src/local_frame.rs";
    let form_source = fs::read_to_string(root.join(form_rel)).expect("local_frame.rs");
    let form_function = "active_rules";
    let (form_start, _) = rheo_rust::ADAPTER
        .function_range(&form_source, form_function)
        .expect("function range");
    let form_line = form_source[..form_start].lines().count() + 1;
    let form_slice =
        rheo_reason::adapter::function_slice(&form_source, form_function).expect("function slice");
    let form_explanation = rheo_rust::ADAPTER
        .explain(&form_source, form_function)
        .expect("function explanation");
    let form_spec = rheo_reason::spec::project_prose("explanation", &form_explanation)
        .expect("own mechanism prose");
    let form_core = rheo_rust::code_prose::core_of(form_slice).expect("own core");
    let explanation_digest = source_digest(&form_explanation);
    let form_digest = source_digest(&form_source);

    let mut ledger = CrossLedger::new();
    ledger
        .add_prose_spec(
            "own:active_rules explanation",
            "line 1",
            &explanation_digest,
            &form_spec,
        )
        .expect("prose form");
    ledger
        .add_code_core(
            form_rel,
            &format!("line {form_line}"),
            &form_digest,
            form_function,
            &form_explanation,
            &form_core,
        )
        .expect("code form");
    let certificate = ledger
        .query_claim_distinction("rules")
        .expect("lawful own connector");
    assert_eq!(certificate.prose.projection, Projection::Prose);
    assert_eq!(certificate.code.projection, Projection::Code);
    assert_eq!(certificate.prose.source_digest, explanation_digest);
    assert_eq!(certificate.code.source_digest, form_digest);
    assert!(certificate.prose.span.contains("line 1"));
    assert!(certificate.code.span.contains(&form_line.to_string()));
    assert!(certificate.connector.id.starts_with("cross_"));
    assert!(!certificate.connector.common_atoms.is_empty());
    assert!(
        certificate
            .connector
            .common_atoms
            .iter()
            .any(|atom| atom.contains("seq"))
    );
    assert_eq!(certificate.connector.rule, "cross_order_highest");
    assert!(
        certificate
            .edges
            .iter()
            .any(|edge| edge.rule == "prose_spec_in_cross_order")
    );
    assert!(
        certificate
            .edges
            .iter()
            .any(|edge| edge.rule == "code_core_in_cross_order")
    );
    assert!(ledger.replay_claim(&certificate));
    let auto = ledger
        .query_shared_distinction()
        .expect("automatic lawful shared distinction");
    assert_eq!(auto.connector.rule, "cross_order_highest");
    assert!(ledger.replay_claim(&auto));

    let answer = rheo_host::cross_answer::answer_cross_projection(&ledger, "rules", None);
    assert_eq!(answer.receipt.status, "causal");
    assert!(answer.receipt.causal);
    assert_ne!(
        answer.receipt.baseline_digest,
        answer.receipt.counterfactual_digest
    );
    assert!(
        answer
            .receipt
            .changed_artifacts
            .iter()
            .any(|artifact| artifact.starts_with("connector:"))
    );
    let rendered = answer.envelope.render();
    assert!(rendered.contains(&certificate.connector.id), "{rendered}");
    assert!(rendered.contains("active_rules"), "{rendered}");
    assert!(rendered.contains("local_frame.rs"), "{rendered}");
    assert!(rendered.contains("prose_spec_in_cross_order"), "{rendered}");
    assert!(rendered.contains("code_core_in_cross_order"), "{rendered}");
    assert!(rheo_host::cross_answer::replay_cross_answer(
        &ledger, &answer
    ));
    let unused =
        rheo_host::cross_answer::answer_cross_projection(&ledger, "rules", Some("cross_unused"));
    assert_eq!(unused.receipt.status, "advisory");
    assert!(!unused.receipt.causal);
    assert_eq!(
        unused.receipt.baseline_digest,
        unused.receipt.counterfactual_digest
    );
    assert!(unused.receipt.changed_artifacts.is_empty());
    assert!(rheo_host::cross_answer::replay_cross_answer(
        &ledger, &unused
    ));

    let mut ambiguous = ledger.clone();
    ambiguous
        .add_code_core(
            form_rel,
            &format!("line {}", form_line + 1),
            &form_digest,
            "active_rules_alt",
            &form_explanation,
            &form_core,
        )
        .expect("second code form");
    let frontier = ambiguous
        .query_claim_distinction("rules")
        .expect_err("two lawful connectors must preserve the frontier");
    assert_eq!(frontier.kind, CrossGapKind::AmbiguousConnector);
    assert_eq!(frontier.kind.code(), "ambiguous_connector");
    assert!(frontier.candidates.len() >= 2, "{frontier:?}");
    assert!(frontier.detail.contains("frontier"));

    let mut changed = ledger.clone();
    changed
        .add_code_core(
            form_rel,
            &format!("line {}", form_line + 1),
            &source_digest("changed source"),
            form_function,
            &form_explanation,
            &form_core,
        )
        .expect("changed code form");
    assert!(!changed.replay_claim(&certificate));
    assert!(!rheo_host::cross_answer::replay_cross_answer(
        &changed, &answer
    ));
}

#[test]
fn self_dogfood_own_universal_prose_lowers_to_canonical_spec() {
    let root = repo_root();
    let relative = "docs/whitepaper.md";
    let quote = "Every claim is a clause with a span.";
    let source = fs::read_to_string(root.join(relative)).expect("whitepaper");
    assert!(source.contains(quote));
    let outcome = evaluate_document(quote, "Every claim is a clause.").expect("own universal");
    let specs = outcome.argument_specs(relative);
    let universal = specs
        .iter()
        .find(|spec| {
            spec.effects
                .first()
                .is_some_and(|effect| effect.kind == "forall")
        })
        .expect("own forall form");
    assert_eq!(universal.effects[0].binders, "x");
    assert_eq!(universal.effects[0].form, "quantifier");
    assert!(
        universal
            .effects
            .iter()
            .any(|effect| effect.kind == "implication")
    );
    assert!(
        universal
            .effects
            .iter()
            .any(|effect| effect.kind == "predicate")
    );
    assert!(
        universal
            .effects
            .iter()
            .all(|effect| effect.span.source == relative && effect.span.line >= 1)
    );
    let mut ledger = CrossLedger::new();
    ledger
        .add_prose_reading(relative, "line 1", &source_digest(&source), &outcome)
        .expect("own universal reading");
    assert!(ledger.claims().iter().any(|node| {
        node.projection == Projection::Prose
            && node
                .form_key
                .as_deref()
                .is_some_and(|key| key.starts_with("forall"))
    }));
}

#[test]
fn self_dogfood_field_core_covers_own_prose_spec_and_cross_projection() {
    let root = repo_root();
    let relative = "docs/whitepaper.md";
    let quote = "Every claim is a clause with a span.";
    let source = fs::read_to_string(root.join(relative)).expect("whitepaper");
    assert!(source.contains(quote));
    let outcome = evaluate_document(quote, "Every claim is a clause.").expect("own universal");
    assert!(outcome.replay_witness());
    let specs = outcome.argument_specs(relative);
    let field =
        rheo_reason::field_views::aggregate(specs.first(), None, None, None, Some(&outcome));
    assert!(!field.is_empty());
    assert_eq!(Field::replay(field.events()), field);
    let law = outcome
        .active_rules
        .first()
        .expect("own reading has an active law");
    assert!(field.law_receipt(law).causal);
    let mut ledger = CrossLedger::new();
    ledger
        .add_prose_reading(relative, "line 1", &source_digest(&source), &outcome)
        .expect("own universal reading");
    assert!(!ledger.field().is_empty());
    assert_eq!(
        Field::replay(ledger.field().events()),
        ledger.field().clone()
    );
    let certificate = ledger
        .query_shared_distinction()
        .err()
        .unwrap_or_else(|| panic!("own prose-only ledger must refuse without code"));
    assert_eq!(certificate.kind, CrossGapKind::MissingCodeSupport);
}
