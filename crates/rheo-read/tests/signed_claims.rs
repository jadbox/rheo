//! The doc-to-pack projection: a document's signed claims enter ONE complex,
//! each scoped by its guard.

use rheo_read::query::prose::{
    DeclaredInput, ScopeEntry, claim_pack, claim_pack_scope, claim_pack_with_declared,
    read_document,
};

fn is(word: &str) -> bool {
    matches!(word, "is" | "are")
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn undivided_book() -> Option<std::path::PathBuf> {
    let root = root();
    [
        std::env::var_os("RHEO_UNDIVIDED_MD").map(std::path::PathBuf::from),
        std::env::var_os("RHEO_UNDIVIDED").map(std::path::PathBuf::from),
        Some(root.join("../The_Undivided_universe.md")),
        Some(root.join("corpora/text/The_Undivided_universe.md")),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_file())
}

#[test]
fn a_condition_scopes_the_contradiction_in_a_document() {
    let text = "When the tank is full, the pump is off.\nWhen the tank is full, the pump is not off.\nThe pump is off.\n";
    let document = read_document("doc", text, &is);
    assert_eq!(document.specs.len(), 3, "{:?}", document.skipped);
    let pack = claim_pack(&document);
    assert_eq!(pack.signed_claims(), 3, "three signed claims");
    // The same condition: opposite polarity is proven; the unconditional claim
    // is a different assertion.
    assert_eq!(
        pack.contradictions(),
        vec![("doc:1:0".to_string(), "doc:2:1".to_string())]
    );
}

#[test]
fn a_known_opposite_pair_is_the_packs_contradiction() {
    let text = "The door is open.\nThe door is not open.\n";
    let document = read_document("gate", text, &is);
    assert_eq!(document.specs.len(), 2, "{:?}", document.skipped);
    let pack = claim_pack(&document);
    assert_eq!(pack.signed_claims(), 2);
    assert_eq!(
        pack.contradictions(),
        vec![("gate:1:0".to_string(), "gate:2:1".to_string())]
    );
}

#[test]
fn the_undivided_claims_enter_the_pack_without_a_false_pair() {
    let Some(path) = undivided_book() else {
        assert!(
            std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
            "RHEO_REQUIRE_INPUTS=1 set, but the Undivided book is missing"
        );
        eprintln!(
            "skip: Undivided book not found; set RHEO_UNDIVIDED_MD or place it under corpora/text"
        );
        return;
    };
    let text = std::fs::read_to_string(&path).expect("book");
    let dir = root().join("training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load_cached(
        &dir,
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    let verbs = wordnet.verb_forms();
    let document = read_document("book", &text, &|word| verbs.contains(word));
    let guarded = document
        .specs
        .iter()
        .filter(|spec| spec.effects.iter().any(|effect| effect.kind == "guard"))
        .count();
    let predicate_claims = document
        .specs
        .iter()
        .filter(|spec| {
            spec.effects.iter().any(|effect| {
                effect.kind == "predicate"
                    && !effect.subject.trim().is_empty()
                    && !effect.object.trim().is_empty()
            })
        })
        .count();
    let pack = claim_pack(&document);
    println!(
        "undivided: specs={} predicate={} guarded={} signed={} pairs={}",
        document.specs.len(),
        predicate_claims,
        guarded,
        pack.signed_claims(),
        pack.contradictions().len()
    );
    assert!(guarded >= 200, "guarded claims: {guarded}");
    // A claim's atom is its predicate frame; an event or disjunction spec is
    // not a signed predicate claim. Every predicate claim must be signed.
    assert_eq!(
        pack.signed_claims(),
        predicate_claims,
        "every predicate claim is a signed atom"
    );
    // The condition scoping is sound: claims of different conditions are not a
    // contradiction, and the corpus yields no false pair.
    assert!(
        pack.contradictions().is_empty(),
        "{:?}",
        pack.contradictions()
    );
}

#[test]
fn a_declared_turn_contradicts_the_document_in_one_pack() {
    let document = read_document("gate", "The door is open.\n", &is);
    let declared = vec![DeclaredInput {
        subject: "door".to_string(),
        predicate: "open".to_string(),
        polarity: "negative".to_string(),
        modality: "is".to_string(),
        condition: None,
        turn: 7,
    }];
    let pack = claim_pack_with_declared(&document, &declared);
    let pairs = pack.declared_contradictions();
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    let receipt = pairs[0].receipt();
    assert!(receipt.contains("gate:1:0"), "{receipt}");
    assert!(receipt.contains("session turn 7"), "{receipt}");
    assert!(receipt.contains("declared"), "{receipt}");
    assert!(receipt.contains("observed"), "{receipt}");
    // The declared claim is a separate tier, never an observed signed claim.
    assert_eq!(pack.signed_claims(), 1);

    let other = vec![DeclaredInput {
        subject: "door".to_string(),
        predicate: "closed".to_string(),
        polarity: "negative".to_string(),
        modality: "is".to_string(),
        condition: None,
        turn: 7,
    }];
    assert!(
        claim_pack_with_declared(&document, &other)
            .declared_contradictions()
            .is_empty()
    );
}

#[test]
fn a_shared_content_key_enters_one_scope_pack_once() {
    let text = "The door is open.\n";
    let entries = vec![
        ScopeEntry {
            key: "content-1".to_string(),
            label: "library:book".to_string(),
            text: text.to_string(),
        },
        ScopeEntry {
            key: "content-1".to_string(),
            label: "session:3:door".to_string(),
            text: text.to_string(),
        },
    ];
    let pack = claim_pack_scope(&entries, &is, &[]);
    assert_eq!(
        pack.signed_claims(),
        1,
        "the shared content key enters once"
    );

    let declared = vec![DeclaredInput {
        subject: "door".to_string(),
        predicate: "open".to_string(),
        polarity: "negative".to_string(),
        modality: "is".to_string(),
        condition: None,
        turn: 4,
    }];
    let pack = claim_pack_scope(&entries, &is, &declared);
    let pairs = pack.declared_contradictions();
    assert_eq!(pairs.len(), 1, "{pairs:?}");
    let receipt = pairs[0].receipt();
    assert!(receipt.contains("library:book:1:0"), "{receipt}");
    assert!(receipt.contains("session turn 4"), "{receipt}");

    // A different content key is a different observation.
    let separate = vec![
        ScopeEntry {
            key: "content-1".to_string(),
            label: "library:book".to_string(),
            text: text.to_string(),
        },
        ScopeEntry {
            key: "content-2".to_string(),
            label: "session:3:door".to_string(),
            text: text.to_string(),
        },
    ];
    assert_eq!(claim_pack_scope(&separate, &is, &[]).signed_claims(), 2);
}
