use super::*;

use super::crypto::{hex, sha256};

use std::collections::BTreeSet;

use std::fs;

#[test]
fn sha256_and_hmac_match_known_vectors() {
    assert_eq!(
        hex(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hmac_sha256_hex("key", "The quick brown fox jumps over the lazy dog"),
        "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
}

#[test]
fn private_paths_blind_stably_and_public_library_stays_canonical() {
    let first = source_ref_with_salt("salt", "code", "/private/acme/auth.rs");
    let second = source_ref_with_salt("salt", "code", "/private/acme/auth.rs");
    assert_eq!(first, second);
    assert!(first.starts_with("blind:"));
    assert!(!first.contains("acme") && !first.contains("auth"));
    assert_ne!(
        first,
        source_ref_with_salt("salt", "code", "/private/acme/other.rs")
    );
    assert_eq!(
        source_ref_with_salt("salt", "library", "library:book.md"),
        "library:book.md"
    );
}

#[test]
fn sentinel_query_stays_out_of_hashed_key_and_signature() {
    let key = query_key_for("PROJECT_ZEPHYR_SECRET_42");
    assert!(is_hashed_query_key(&key), "{key}");
    assert!(!key.contains("ZEPHYR"));
    let signature = abstract_gap_signature("model_unmatched");
    assert_eq!(signature, "missing_definition");
}

#[test]
fn public_surface_allowlist_accepts_connectives_and_rejects_private_symbols() {
    assert!(is_public_surface("therefore"));
    assert!(is_public_surface("fn"));
    assert!(is_public_surface("="));
    assert!(is_public_surface("parse"));
    assert!(!is_public_surface("AcmeSecretVault"));
    assert!(!is_public_surface("unlock_token"));
}

#[test]
fn scrub_model_dir_removes_every_leak_class_and_rechains_the_ledger() {
    let dir = std::env::temp_dir().join(format!(
        "rheo-privacy-scrub-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut model = crate::model::ShapeModel::empty();
    let mut shape = crate::model::ShapeRecord::new(
        "claim",
        Default::default(),
        serde_json::json!({"form": "claim"}),
        vec![crate::model::ShapeProvenance {
            source: "/private/acme/auth.rs".to_string(),
            source_hash: "h".to_string(),
            kind: "code".to_string(),
            locator: "line:1".to_string(),
        }],
    );
    shape.id = shape.compute_id();
    model.upsert(shape);
    model.normalize();
    model.model_id = model.compute_id();
    model.surface_bindings.push(serde_json::json!({
        "shape": model.shapes[0].id,
        "role": "token",
        "surface": "AcmeSecretVault",
        "source_hash": "h"
    }));
    model.model_id = model.compute_id();
    fs::write(
        dir.join(crate::model::MODEL_FILE),
        serde_json::to_string_pretty(&model).unwrap(),
    )
    .unwrap();
    let mut manifest = crate::model::ShapeManifest {
        model_id: model.model_id.clone(),
        ..Default::default()
    };
    manifest.sources.insert(
        "dir:/private/acme/auth.rs".to_string(),
        crate::model::TrainedSource {
            path: "/private/acme/auth.rs".to_string(),
            hash: "h".to_string(),
            kind: "code".to_string(),
            extractor: crate::model::MODEL_EXTRACTOR.to_string(),
            shapes: 1,
            ledger_event: None,
        },
    );
    fs::write(
        dir.join(crate::model::MANIFEST_FILE),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let mut ledger = crate::ledger::LearningLedger::default();
    ledger.append(crate::ledger::LearningEvent::Query {
        participation: crate::ledger::QueryParticipation::from_participation(
            "query:PROJECT_ZEPHYR_SECRET_42",
            &rheo_reason::form_spec::FormParticipation {
                active: vec!["claim".to_string()],
                ..Default::default()
            },
            None,
        ),
    });
    ledger.append(crate::ledger::LearningEvent::Unresolved {
        query_key: "PROJECT_ZEPHYR_SECRET_42".to_string(),
        tokens: vec!["ZEPHYR".to_string(), "SECRET".to_string()],
        reason: "model_unmatched".to_string(),
        model_id: "model_probe".to_string(),
    });
    ledger.append(crate::ledger::LearningEvent::Projection {
        model: "shape-model".to_string(),
        model_id: model.model_id.clone(),
        projection: serde_json::to_value(&model).unwrap(),
    });
    fs::write(
        crate::ledger::ledger_path(&dir),
        serde_json::to_string_pretty(&ledger).unwrap(),
    )
    .unwrap();

    assert!(crate::model::load(&dir).is_err());
    let report = scrub_model_dir(&dir).expect("scrub");
    assert!(report.surfaces_dropped >= 1, "{report:?}");
    assert!(report.sources_blinded >= 1, "{report:?}");
    assert!(report.queries_hashed >= 1, "{report:?}");
    assert!(report.unresolved_scrubbed >= 1, "{report:?}");
    assert!(report.events_rebuilt == 3, "{report:?}");
    let scrubbed = crate::model::load(&dir).unwrap().unwrap();
    scrubbed.verify().unwrap();
    assert!(scrubbed.surface_bindings.is_empty());
    assert!(
        scrubbed.shapes[0].provenance[0]
            .source
            .starts_with("blind:")
    );
    let manifest = crate::model::load_manifest(&dir).unwrap().unwrap();
    assert!(manifest.sources.keys().all(|key| key.starts_with("blind:")));
    let ledger = crate::ledger::load(&dir).unwrap().unwrap();
    ledger.verify().unwrap();
    for file in [
        crate::model::MODEL_FILE,
        crate::model::MANIFEST_FILE,
        crate::ledger::LEDGER_FILE,
    ] {
        let text = fs::read_to_string(dir.join(file)).unwrap();
        for leaked in ["ZEPHYR", "SECRET_42", "AcmeSecretVault", "acme", "auth.rs"] {
            assert!(!text.contains(leaked), "{file} leaked {leaked}: {text}");
        }
    }
    let projection = ledger.fold_shape_model().unwrap().unwrap();
    assert_eq!(projection.model_id, scrubbed.model_id);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn private_store_isolates_parties_and_forget_removes_raw_bytes() {
    let root = std::env::temp_dir().join(format!(
        "rheo-private-store-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&root);
    let alice = PrivateStore::open(&root, "alice").expect("alice store");
    let bob = PrivateStore::open(&root, "bob").expect("bob store");
    assert!(alice.scope().is_session());
    alice
        .record(PrivateEpisode {
            id: String::new(),
            party: "alice".to_string(),
            session: "s1".to_string(),
            act: "ask".to_string(),
            raw_facts: vec!["ALICE_PARTY_SECRET".to_string()],
            claims: Vec::new(),
            prompts: vec!["what is ALICE_PARTY_SECRET".to_string()],
            paths: Vec::new(),
            symbols: Vec::new(),
            quotes: Vec::new(),
            proofs: Vec::new(),
            outcome: "verified".to_string(),
            structure: serde_json::json!({"relation": "is", "subject": "secret"}),
        })
        .expect("record alice");
    assert!(alice.contains_fact("ALICE_PARTY_SECRET"));
    assert!(!bob.contains_fact("ALICE_PARTY_SECRET"));
    assert!(bob.load().unwrap().is_empty());
    let alice_files = fs::read_to_string(alice.file()).unwrap();
    assert!(alice_files.contains("ALICE_PARTY_SECRET"));
    let bob_dir = root.join(".rheo/private").join(blind_party("bob"));
    if bob_dir.exists() {
        assert!(fs::read_dir(&bob_dir).unwrap().next().is_none());
    }
    assert!(PrivateStore::forget_party(&root, "alice").unwrap());
    assert!(!alice.contains_fact("ALICE_PARTY_SECRET"));
    assert!(
        !root
            .join(".rheo/private")
            .join(blind_party("alice"))
            .exists()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn abstraction_gate_blinds_disjoint_identifiers_to_one_candidate() {
    let make = |symbol: &str, path: &str, fact: &str| PrivateEpisode {
        id: String::new(),
        party: "p".to_string(),
        session: "s".to_string(),
        act: "change".to_string(),
        raw_facts: vec![fact.to_string()],
        claims: Vec::new(),
        prompts: vec![format!("change {symbol} at {path}")],
        paths: vec![path.to_string()],
        symbols: vec![symbol.to_string()],
        quotes: Vec::new(),
        proofs: Vec::new(),
        outcome: "verified".to_string(),
        structure: serde_json::json!({
            "kind": "change_plan",
            "row_kind": "update",
            "file": path,
            "symbol": symbol,
            "count": 42,
        }),
    };
    let left = abstract_episode(&make("AcmeSecretVault", "/private/acme/auth.rs", "FACT_A"));
    let right = abstract_episode(&make("OtherHiddenType", "/srv/other/token.rs", "FACT_B"));
    assert_eq!(left, right, "{left:?} vs {right:?}");
    let text = serde_json::to_string(&left).unwrap();
    for leaked in [
        "AcmeSecretVault",
        "OtherHiddenType",
        "acme",
        "auth.rs",
        "FACT_A",
        "42",
    ] {
        assert!(!text.contains(leaked), "candidate leaked {leaked}: {text}");
    }
    assert!(left.contains_slot_variables());
}

#[test]
fn staging_requires_two_parties_and_promotes_lgg_common_core() {
    let dir = std::env::temp_dir().join(format!(
        "rheo-staging-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let unique = BlindedCandidate {
        kind: "operation".to_string(),
        pattern: serde_json::json!({
            "a": "?slot_0", "b": "?slot_1", "c": "?slot_2", "d": "?slot_3",
            "e": "?slot_4", "f": "?slot_5", "g": "?slot_6", "h": "?slot_7",
            "i": "?slot_8", "j": "?slot_9"
        }),
        tags: BTreeSet::new(),
    };
    let first = stage_candidate(&dir, "alice", &unique).unwrap();
    assert!(matches!(first, StageOutcome::Staged));
    let second = stage_candidate(&dir, "alice", &unique).unwrap();
    assert!(matches!(second, StageOutcome::AlreadySeen));
    let pool = load_staging(&dir).unwrap();
    assert_eq!(pool.records.len(), 1);
    assert_eq!(pool.records[0].parties.len(), 1);

    let left = BlindedCandidate {
        kind: "repair".to_string(),
        pattern: serde_json::json!({"precondition": "?slot_0", "action": "?slot_1", "postcondition": "verified"}),
        tags: BTreeSet::from(["verified".to_string()]),
    };
    let right = BlindedCandidate {
        kind: "repair".to_string(),
        pattern: serde_json::json!({"precondition": "?slot_0", "action": "verified", "postcondition": "verified"}),
        tags: BTreeSet::from(["verified".to_string()]),
    };
    let a = stage_candidate(&dir, "alice", &left).unwrap();
    assert!(matches!(a, StageOutcome::Staged));
    let b = stage_candidate(&dir, "bob", &right).unwrap();
    let StageOutcome::Promoted(promoted) = b else {
        panic!("expected promotion, got {b:?}");
    };
    assert_eq!(promoted.kind, "repair");
    assert!(promoted.slot_count() <= MAX_PROMOTION_SLOTS);
    assert!(promoted.contains_slot_variables());
    let promoted_ids = promote_staging(&dir).unwrap();
    assert!(!promoted_ids.is_empty(), "no promoted shape id");
    let model = crate::model::load(&dir).unwrap().unwrap();
    model.verify().unwrap();
    assert!(
        model
            .shapes
            .iter()
            .any(|shape| shape.scheme == "repair" && shape.scope == Scope::Shared)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ledger_refuses_session_scoped_queries_and_domain_scope_rejects_session() {
    use rheo_reason::form_spec::FormParticipation;
    let mut ledger = crate::ledger::LearningLedger::default();
    let mut participation = crate::ledger::QueryParticipation::from_participation(
        query_key_for("secret question"),
        &FormParticipation {
            active: vec!["claim".to_string()],
            ..Default::default()
        },
        None,
    );
    participation.party = Some("alice".to_string());
    assert!(
        ledger
            .append_checked(crate::ledger::LearningEvent::Query { participation })
            .is_err()
    );
    assert!(
        crate::domain::DomainScope::Session {
            party: "alice".to_string()
        }
        .is_session()
    );
}

#[test]
fn episode_stream_is_blinded_and_promotion_is_bounded_and_idempotent() {
    let dir = std::env::temp_dir().join(format!(
        "rheo-episodes-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let first = EpisodeRecord::new(
        "change",
        "alice",
        "PROJECT_ZEPHYR_SECRET_42 /private/acme/auth.rs",
        vec!["claim".to_string()],
        "refused",
        "ambiguous_match at /private/acme/auth.rs",
        "exit",
        1240,
    );
    emit_episode_at(&dir, &first).unwrap();
    let verified_a = EpisodeRecord::new(
        "change",
        "alice",
        "fix",
        vec!["claim".to_string()],
        "verified",
        "",
        "oracle",
        80,
    );
    emit_episode_at(&dir, &verified_a).unwrap();
    let refused_b = EpisodeRecord::new(
        "change",
        "bob",
        "fix",
        Vec::new(),
        "refused",
        "ambiguous_match",
        "exit",
        1310,
    );
    emit_episode_at(&dir, &refused_b).unwrap();
    let verified_b = EpisodeRecord::new(
        "change",
        "bob",
        "fix",
        Vec::new(),
        "verified",
        "",
        "oracle",
        90,
    );
    emit_episode_at(&dir, &verified_b).unwrap();
    let raw = fs::read_to_string(dir.join(EPISODE_FILE)).unwrap();
    for leaked in ["ZEPHYR", "SECRET_42", "acme", "auth.rs", "alice", "bob"] {
        assert!(
            !raw.contains(leaked),
            "episode stream leaked {leaked}: {raw}"
        );
    }
    let bench_dir = dir.join("bench");
    let started = std::time::Instant::now();
    for _ in 0..50 {
        emit_episode_at(&bench_dir, &verified_a).unwrap();
    }
    let per_call_ms = started.elapsed().as_secs_f64() * 1000.0 / 50.0;
    assert!(
        per_call_ms < 5.0,
        "episode hot path overhead {per_call_ms:.3}ms >= 5ms"
    );
    assert!(!dir.join(crate::ledger::LEDGER_FILE).exists());
    let episodes = read_episodes(&dir).unwrap();
    assert_eq!(episodes.len(), 4);
    let transitions = learn_transitions(&dir).unwrap();
    assert!(!transitions.is_empty());
    assert!(
        transitions
            .iter()
            .all(|candidate| candidate.kind == "repair"
                && !candidate.pattern.to_string().contains("acme"))
    );
    let report = promote_bounded(&dir, 5_000).unwrap();
    assert_eq!(report.processed_episodes, 4);
    assert!(report.transitions > 0);
    assert!(!report.promoted_shapes.is_empty(), "{report:?}");
    assert!(!report.rollback_digest.is_empty());
    assert!(dir.join("promotion-receipt.json").exists());
    let second = promote_bounded(&dir, 5_000).unwrap();
    assert!(second.promoted_shapes.is_empty(), "{second:?}");
    assert_eq!(second.transitions, report.transitions);
    let model = crate::model::load(&dir).unwrap().unwrap();
    model.verify().unwrap();
    assert!(model.shapes.iter().any(|shape| shape.scheme == "repair"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn counterfactual_ablation_keeps_causal_forms_and_decays_noop_forms() {
    use rheo_reason::form_spec::{
        FormBody, FormCatalog, FormDemand, FormProvenance, FormScheme, FormSpec, FormTier,
    };
    let dir = std::env::temp_dir().join(format!(
        "rheo-utility-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut causal = FormSpec::new(
        "causal_form",
        FormScheme::Core,
        FormBody::Composite {
            members: Vec::new(),
        },
        FormTier::Inferred,
    );
    causal.effects = vec!["persist".to_string()];
    causal.provenance = FormProvenance {
        model_id: Some("m".to_string()),
        sources: vec!["blind:abc".to_string()],
        locators: vec!["form".to_string()],
    };
    let mut noop = FormSpec::new(
        "noop_form",
        FormScheme::Core,
        FormBody::Composite {
            members: Vec::new(),
        },
        FormTier::Inferred,
    );
    noop.effects = vec!["ghost".to_string()];
    noop.provenance = causal.provenance.clone();
    let catalog = FormCatalog {
        builtin: vec![causal.clone(), noop.clone()],
        learned: Vec::new(),
        guide_digests: Default::default(),
    };
    let demand = FormDemand::new().effect("persist".to_string());
    assert!(ablate_form_causality(&catalog, &demand, "causal_form"));
    assert!(!ablate_form_causality(&catalog, &demand, "noop_form"));
    record_form_ablation(&dir, &catalog, &demand, "causal_form", "oracle:causal").unwrap();
    record_form_ablation(&dir, &catalog, &demand, "noop_form", "oracle:noop").unwrap();
    let ledger = crate::ledger::load(&dir).unwrap().unwrap();
    assert!(ledger.form_utility("causal_form").causal_hits >= 1);
    assert!(!ledger.form_utility("causal_form").decayed);
    assert!(ledger.form_utility("noop_form").decayed);
    let decayed = ledger.decayed_forms();
    assert!(decayed.contains("noop_form"));
    assert!(!decayed.contains("causal_form"));
    let participation = catalog.participation_with_decayed(&demand, &decayed);
    assert!(participation.active.contains(&"causal_form".to_string()));
    assert!(!participation.active.contains(&"noop_form".to_string()));
    assert!(
        participation
            .latent
            .iter()
            .any(|form| { form.id == "noop_form" && form.cause == "decayed_by_ablation" })
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn demand_from_prompt_drops_function_words_and_copulas() {
    let catalog = rheo_reason::form_spec::FormCatalog::from_context(
        &rheo_reason::learned::LearnedContext::default(),
    );
    let demand = catalog.demand_from_prompt("what is a closure in Rust?");
    assert!(!demand.effects.contains("in"), "{:?}", demand.effects);
    assert!(!demand.effects.contains("is"), "{:?}", demand.effects);
    assert!(!demand.slots.contains("a"), "{:?}", demand.slots);
}

#[test]
fn privacy_verifiers_reject_private_paths_bad_surfaces_and_session_scope() {
    assert!(verify_source_privacy("/private/acme/auth.rs").is_err());
    assert!(verify_source_privacy("usage:/private/plan.json").is_err());
    assert!(verify_source_privacy("library:books/book.txt").is_ok());
    assert!(verify_source_privacy("blind:abc").is_ok());
    assert!(verify_surface_privacy("AcmeSecretVault").is_err());
    assert!(verify_surface_privacy("therefore").is_ok());
    assert!(verify_scope(&Scope::Shared).is_ok());
    assert!(verify_scope(&Scope::session("alice")).is_err());
}
