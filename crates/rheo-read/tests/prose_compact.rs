//! Prose compaction projection tests & falsifiers (Phase 1).

use rheo_read::graph::{ClaimRow, GraphReport};
use rheo_read::index::Roster;
use rheo_read::ops::{
    CompactOptions, SentenceClass, compact_prose, entailments, verify_compaction_invariance,
};
use rheo_read::reader::pages;
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn wordnet_dir() -> Option<PathBuf> {
    if let Ok(lex) = std::env::var("RHEO_LEXICONS") {
        let candidate = PathBuf::from(lex).join("wordnet-3.1/dict");
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    let local = root().join("training/lexicons/wordnet-3.1/dict");
    if local.is_dir() {
        return Some(local);
    }
    let main_repo = PathBuf::from(
        "/home/jdunlap/github/jadbox/implicate_order/rheo-llm/training/lexicons/wordnet-3.1/dict",
    );
    if main_repo.is_dir() {
        return Some(main_repo);
    }
    None
}

fn load_wordnet() -> Option<WordNet> {
    let dir = wordnet_dir();
    if dir.is_none() && std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS=1 set, but WordNet dict not found");
    }
    let dir = dir?;
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir()))
            .expect("load wordnet"),
    )
}

/// The 14 MB WordNet artifact is loaded once per test process, not per test.
fn wordnet() -> Option<&'static WordNet> {
    static WORDNET: OnceLock<Option<WordNet>> = OnceLock::new();
    WORDNET.get_or_init(load_wordnet).as_ref()
}

fn go_text() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RHEO_GO_TEXT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates = vec![
        PathBuf::from("/mnt/storage/opencode/rheo-llm/go/the-go-programming-language.txt"),
        root().join("corpora/text/the-go-programming-language.txt"),
    ];
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(
            PathBuf::from(home)
                .join(".cache/rheo-llm/The_Go_Programming_Language-2140ecb688638efe.txt"),
        );
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn undivided_md() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RHEO_UNDIVIDED_MD") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let candidates = [
        root().join("../The_Undivided_universe.md"),
        PathBuf::from("/home/jdunlap/github/jadbox/implicate_order/The_Undivided_universe.md"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

#[test]
fn compact_classifies_essential_duplicate_scaffolding_unparsed_and_weeds() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let doc = "=== page 1 ===\n\
A declaration is a binding of a name.\n\
Bright stars shimmer across the winter sky.\n\
We'll see more examples in the next chapter.\n\
\x0c=== page 2 ===\n\
46.\n\
A declaration is a binding of a name.\n\
<!-- page break -->\n\
The sprint takes 5 weeks + 3 dollars.\n";

    let report = compact_prose(
        doc,
        wordnet,
        None::<&Roster>,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact_prose");

    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert_eq!(report.invariance.claim_diff.len(), 0);
    assert_eq!(report.invariance.event_diff.len(), 0);
    assert_eq!(report.invariance.number_diff.len(), 0);

    let find_class = |needle: &str| {
        report
            .sentences
            .iter()
            .find(|s| s.sentence.contains(needle))
            .unwrap_or_else(|| panic!("missing sentence `{needle}`"))
    };

    assert_eq!(
        find_class("A declaration is a binding of a name.").class,
        SentenceClass::Essential
    );
    // Second occurrence on page 2 is a duplicate citing page 1.
    let dup = report
        .sentences
        .iter()
        .find(|s| s.page == 2 && s.sentence.contains("A declaration is a binding"))
        .expect("duplicate on page 2");
    assert_eq!(dup.class, SentenceClass::Duplicate);
    assert_eq!(dup.first_page, Some(1));

    // Unparsed prose is NEVER called dead/scaffolding and is kept intact.
    let unparsed = find_class("Bright stars shimmer");
    assert_eq!(unparsed.class, SentenceClass::Unparsed);

    // 1st/2nd-person meta-discourse and page furniture are scaffolding.
    assert_eq!(
        find_class("We'll see more examples").class,
        SentenceClass::Scaffolding
    );
    assert_eq!(find_class("46.").class, SentenceClass::Scaffolding);

    // Integrated weed catches dimensional error.
    assert!(
        report
            .weed_findings
            .iter()
            .any(|w| w.kind == "dimension_error"),
        "expected dimension_error in weed: {:?}",
        report.weed_findings
    );

    let compacted = report.compacted_text.as_ref().expect("compacted_text");
    assert!(compacted.contains("Bright stars shimmer"));
    assert!(compacted.contains("A declaration is a binding of a name."));
    assert!(!compacted.contains("We'll see more examples"));
}

#[test]
fn falsifier_dropping_essential_claim_fails_invariance_gate() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let doc = "\
=== page 1 ===
A declaration is a binding of a name.
Keywords must not be used as names.
";
    let report = compact_prose(
        doc,
        wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact_prose");
    assert!(report.invariance.sound);
    let compacted = report.compacted_text.expect("compacted");

    // Mutate compacted output to drop one essential claim.
    let mutated = compacted.replace("A declaration is a binding of a name.\n", "");
    let check = verify_compaction_invariance(doc, &mutated, wordnet, None);
    assert!(
        !check.sound,
        "invariance gate must fail when claim is dropped"
    );
    assert!(
        !check.claim_diff.is_empty(),
        "expected non-empty claim_diff"
    );
}

#[test]
fn cli_compact_emits_json_and_respects_pages_slice() {
    let Some(wn) = wordnet_dir() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-compact-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let doc_path = dir.join("sample.txt");
    fs::write(
        &doc_path,
        "=== page 1 ===\n\
A declaration is a binding of a name.\n\
\x0c=== page 2 ===\n\
We'll see more in the next chapter.\n\
A declaration is a binding of a name.\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rheo-read"))
        .args([
            "--compact",
            "--text",
            doc_path.to_str().unwrap(),
            "--wordnet",
            wn.to_str().unwrap(),
            "--pages",
            "1-2",
            "--json",
        ])
        .output()
        .expect("run rheo-read --compact");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(parsed["invariance"]["sound"], true);
    assert_eq!(parsed["counts"]["essential"], 1);
    assert_eq!(parsed["counts"]["duplicate"], 1);
    assert_eq!(parsed["counts"]["scaffolding"], 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn go_ch2_slice_compacts_with_zero_ledger_diff() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let Some(text_path) = go_text() else {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("RHEO_REQUIRE_INPUTS=1 set, but Go book text not found");
        }
        return;
    };
    let full = fs::read_to_string(&text_path).expect("read Go book");
    let mut slice = String::new();
    for page in pages(&full) {
        if (46..=49).contains(&page.number) {
            if !slice.is_empty() {
                slice.push('\u{c}');
            }
            slice.push_str(&format!("=== page {} ===\n{}\n", page.number, page.text));
        }
    }

    let report = compact_prose(
        &slice,
        wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: Some((46, 49)),
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact Go ch2");

    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert!(
        report.essential_count >= 1,
        "expected essential claims in Go ch2, got {}",
        report.essential_count
    );
    assert!(
        report.scaffolding_count >= 1,
        "expected scaffolding (meta-discourse/furniture) in Go ch2"
    );
    // Unparsed sentences must remain in compacted_text, never dropped as dead.
    let compacted = report.compacted_text.as_ref().expect("compacted_text");
    for s in report
        .sentences
        .iter()
        .filter(|s| s.class == SentenceClass::Unparsed)
    {
        assert!(
            compacted.contains(&s.sentence),
            "unparsed sentence was dropped: {}",
            s.sentence
        );
    }
}

#[test]
fn undivided_universe_ch15_compacts_without_false_pronoun_contradictions() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let Some(md_path) = undivided_md() else {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("RHEO_REQUIRE_INPUTS=1 set, but The_Undivided_universe.md not found");
        }
        return;
    };
    let text = fs::read_to_string(&md_path).expect("read Undivided Universe");
    if pages(&text).len() <= 1 {
        // Phase 0's `<!-- page break -->` splitter is not yet present on this
        // commit; test compaction on a bounded slice without `--chapter 15`.
        let slice: String = text.lines().take(200).collect::<Vec<_>>().join("\n");
        let report = compact_prose(
            &slice,
            wordnet,
            None,
            CompactOptions {
                chapter: None,
                pages: None,
                condense: false,
                core: false,
                span_cut: false,
            },
        )
        .expect("compact Undivided Universe slice");
        assert!(report.invariance.sound, "{:?}", report.invariance);
        return;
    }
    let report = compact_prose(
        &text,
        wordnet,
        None,
        CompactOptions {
            chapter: Some(15),
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact Undivided Universe ch15");

    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert_eq!(
        report
            .weed_findings
            .iter()
            .filter(|w| w.kind == "contradiction")
            .count(),
        0,
        "unexpected contradictions in ch15: {:?}",
        report.weed_findings
    );
    let compacted = report.compacted_text.as_ref().expect("compacted_text");
    assert!(!compacted.contains("<!-- page break -->"));
}

fn claim(
    id: &str,
    sentence: &str,
    subject: &str,
    verb: &str,
    object: &str,
    page: usize,
) -> ClaimRow {
    ClaimRow {
        id: id.to_string(),
        pattern: "copula".to_string(),
        subject: subject.to_string(),
        verb: verb.to_string(),
        object: object.to_string(),
        page,
        sentence: sentence.to_string(),
        clause: sentence.to_string(),
        status: "admitted".to_string(),
    }
}

#[test]
fn entails_identity_and_conjunction_over_one_graph() {
    let graph = GraphReport {
        document_hash: 0,
        events: Vec::new(),
        claims: vec![
            claim(
                "c1",
                "The artifact is logic and code.",
                "artifact",
                "is",
                "logic and code",
                1,
            ),
            claim("c2", "The artifact is logic.", "artifact", "is", "logic", 2),
            claim("c3", "The artifact is logic.", "artifact", "is", "logic", 3),
            claim("c4", "The artifact is prose.", "artifact", "is", "prose", 4),
        ],
    };
    let pairs = entailments(&graph);
    assert!(
        pairs
            .iter()
            .any(|e| e.rule_id == "and-elimination" && e.premise == "c1" && e.conclusion == "c2"),
        "{pairs:?}"
    );
    assert!(
        pairs
            .iter()
            .any(|e| e.rule_id == "identity" && e.premise == "c2" && e.conclusion == "c3"),
        "{pairs:?}"
    );
    assert!(!pairs.iter().any(|e| e.conclusion == "c4"), "{pairs:?}");
}

#[test]
fn compact_reports_an_entailed_pair_on_a_compound_sentence() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let doc = "=== page 1 ===\nA declaration is a binding of a name and a type.\n\u{000c}=== page 2 ===\nA declaration is a binding of a name.\n";
    let report = compact_prose(doc, wordnet, None, CompactOptions::default()).expect("compact");
    assert!(report.entailed_count >= 1, "{:?}", report.entailments);
    assert_eq!(
        report.entailed_sentence_count, 1,
        "{:?}",
        report.entailments
    );
    let simple = report.sentences.iter().find(|s| s.page == 2).expect("p2");
    assert_eq!(simple.class, SentenceClass::Entailed, "{simple:?}");
    let compacted = report.compacted_text.as_ref().expect("compacted");
    assert!(
        compacted.contains("A declaration is a binding of a name and a type."),
        "{compacted}"
    );
    assert!(!compacted.contains("=== page 2 ==="), "{compacted}");
    assert!(report.invariance.sound, "{:?}", report.invariance);
}

#[test]
fn a_prose_gap_is_a_review_candidate_not_a_cut() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let doc = "=== page 1 ===\nThe practice is to observe any of the eight categories of precepts of individual emancipation.\n\u{000c}=== page 2 ===\nThe practice is to observe any one of the eight categories of precepts.\nGray, Princeton University Press, 1973, 64.\n";
    let report = compact_prose(doc, wordnet, None, CompactOptions::default()).expect("compact");
    assert!(report.prose_gap_count >= 1, "{:?}", report.near_duplicates);
    assert!(
        report
            .near_duplicates
            .iter()
            .any(|pair| pair.a.contains("practice") || pair.b.contains("practice")),
        "{:?}",
        report.near_duplicates
    );
    assert!(
        !report
            .near_duplicates
            .iter()
            .any(|pair| { pair.a.contains("Princeton") || pair.b.contains("Princeton") }),
        "a reference is not a premise candidate: {:?}",
        report.near_duplicates
    );
    // A candidate is never a cut: the text and the invariance are unchanged.
    assert!(report.invariance.sound, "{:?}", report.invariance);
    let compacted = report.compacted_text.as_ref().expect("compacted");
    assert!(
        compacted.contains("The practice is to observe any one"),
        "{compacted}"
    );
}
