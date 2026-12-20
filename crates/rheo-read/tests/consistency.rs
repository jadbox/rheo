//! Document-level consistency: explicit positive/negative claims, cited.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query;
use rheo_read::wordnet::WordNet;
use std::path::{Path, PathBuf};

const CONTRADICTION: &str = "=== page 1 ===\nThe door is open.\nThe door is not open.\n";
const CONSISTENT: &str = "=== page 1 ===\nThe door is open.\nThe sky is blue.\n";
const STATE_CHANGE: &str = "=== page 1 ===\nThe door is open.\nThe door is closed.\n";
const NO_CLAIMS: &str = "=== page 1 ===\nContents\n1. Introduction\n2. Methods\n";
const MARY_TIMELINE: &str =
    "=== page 1 ===\nMary died in 1995.\n\x0C=== page 2 ===\nMary was married in 1999.\n";
const DOUBLE_MARRIAGE: &str =
    "=== page 1 ===\nMary married in 1995.\n\x0C=== page 2 ===\nMary married in 1999.\n";
const NO_RULE_TIMELINE: &str = "=== page 1 ===\nThe server started in 2020.\n\x0C=== page 2 ===\nThe server stopped in 2019.\n";
const BETTY_CONTRAST: &str = "=== page 1 ===\nBetty loves Tom for many reasons.\n\x0C=== page 2 ===\nBut then, without explanation, Betty marries Bob.\n";
const BOB_STATUS: &str = "=== page 1 ===\nBob never had a job.\nBob worked at the coal mine.\n";
const KILL_AGENT: &str =
    "=== page 1 ===\nBob killed Mary in 1995.\n\x0C=== page 2 ===\nBob was married in 1999.\n";
const KILL_PATIENT: &str = "=== page 1 ===\nMary was killed by Bob in 1995.\n\x0C=== page 2 ===\nMary was married in 1999.\n";

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn reply_with_states(text: &str, question: &str, states: &str) -> Result<String, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir();
    let path = dir.join(format!(
        "rheo-consistency-states-{}-{}.tsv",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, states).expect("states");
    let wordnet = WordNet::load_cached(
        &wordnet_dir().expect("wordnet"),
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet")
    .with_states(rheo_read::states::States::load(&path).expect("states"));
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    let reply = query::reply_with_text(question, &index, &graph, &wordnet, None, Some(text))?;
    let _ = std::fs::remove_file(&path);
    Ok(reply.to_string())
}

#[test]
fn complementary_antonyms_conflict_without_a_not() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let states = "pure\tpure\timpure\tcomplementary\n";
    let text = "The ground is pure.\nThe ground is impure.\n";
    let logical = reply_with_states(text, "is this document logical?", states).expect("logical");
    assert!(logical.contains("no: 1 inconsistency"), "{logical}");
    assert!(logical.contains("impure"), "{logical}");
}

#[test]
fn contrary_antonyms_are_a_state_change_not_a_contradiction() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let states = "open\topen\tclosed\tcontrary\n";
    let logical =
        reply_with_states(STATE_CHANGE, "is this document logical?", states).expect("logical");
    assert!(
        logical.contains("yes: no explicit contradiction"),
        "{logical}"
    );
}

#[test]
fn canonical_synonyms_collapse_to_one_claim() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let states = "pristine\tpure\t\t\nunstained\tpure\t\t\n";
    let text = "The ground is pure.\nThe ground is pristine.\nThe ground is unstained.\n";
    let logical = reply_with_states(text, "is this document logical?", states).expect("logical");
    assert!(
        logical.contains("yes: no explicit contradiction in 1"),
        "{logical}"
    );
}

fn reply_with_roster(text: &str, question: &str, roster_tsv: &str) -> Result<String, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir();
    let path = dir.join(format!(
        "rheo-consistency-roster-{}-{}.tsv",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, roster_tsv).expect("roster");
    let roster = rheo_read::index::Roster::load(&path).expect("roster");
    let wordnet = WordNet::load_cached(
        &wordnet_dir().expect("wordnet"),
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    let index = index::build(text, Some(&roster));
    let graph = graph::build(text, &index, &wordnet);
    let registry = rheo_read::plugin::Registry::new();
    let context = query::ReaderContext {
        index: &index,
        graph: &graph,
        wordnet: &wordnet,
        registry: &registry,
        roster: Some(&roster),
    };
    let reply = query::reply_with_plugins(question, &context, None, Some(text))?;
    let _ = std::fs::remove_file(&path);
    Ok(reply.to_string())
}

#[test]
fn a_roster_collapses_synonym_subjects() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let roster = "ground\tground\tbasis\n";
    let text = "The ground is pure.\nThe basis is pure.\n";
    let logical = reply_with_roster(text, "is this document logical?", roster).expect("logical");
    assert!(logical.contains("in 1 attested claims"), "{logical}");
}

#[test]
fn a_roster_never_merges_undeclared_referents() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let roster = "ground\tground\tbasis\n";
    let text = "The shravaka holds the self exists.\nThe madhyamika holds the self is empty.\n";
    let logical = reply_with_roster(text, "is this document logical?", roster).expect("logical");
    assert!(logical.contains("no explicit contradiction"), "{logical}");
    assert!(!logical.contains("1 inconsistency"), "{logical}");
}

#[test]
fn disjoint_years_are_a_state_change_not_a_contradiction() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let states = "pure\tpure\timpure\tcomplementary\n";
    let text = "The ground was pure in 1990.\nThe ground was impure in 2000.\n";
    let logical = reply_with_states(text, "is this document logical?", states).expect("logical");
    assert!(logical.contains("no explicit contradiction"), "{logical}");
}

#[test]
fn same_year_complementary_antonyms_conflict() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let states = "pure\tpure\timpure\tcomplementary\n";
    let text = "The ground was pure in 1990.\nThe ground was impure in 1990.\n";
    let logical = reply_with_states(text, "is this document logical?", states).expect("logical");
    assert!(logical.contains("no: 1 inconsistency"), "{logical}");
}

#[test]
fn an_attributive_state_feeds_the_weed() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let states = "pure\tpure\timpure\tcomplementary\n";
    let text = "The pure field abides.\nThe field is impure.\n";
    let logical = reply_with_states(text, "is this document logical?", states).expect("logical");
    assert!(logical.contains("no: 1 inconsistency"), "{logical}");
}

#[test]
fn undeclared_adjectives_are_not_states() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = "The red car is fast.\n";
    let logical = reply(text, "is this document logical?").expect("logical");
    assert!(logical.contains("in 1 attested claims"), "{logical}");
}

fn reply(text: &str, question: &str) -> Result<String, String> {
    let wordnet = WordNet::load_cached(
        &wordnet_dir().expect("wordnet"),
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    let reply = query::reply_with_text(question, &index, &graph, &wordnet, None, Some(text))?;
    Ok(reply.to_string())
}

const UNIVERSAL_NEGATIVE: &str =
    "=== page 1 ===\nEvery response is compressed.\nNo response is compressed.\n";

#[test]
fn a_universal_negative_contradicts_a_universal_positive() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    // `No A is B` is `every A is not B`; it denies `Every A is B`.
    let logical = reply(UNIVERSAL_NEGATIVE, "does the document contradict itself?").expect("reply");
    assert!(logical.contains("1 inconsistency"), "{logical}");
    let _ = UNIVERSAL_NEGATIVE;
}

const HEADED: &str = "=== page 1 ===
# Policy
Every response is compressed.
No response is compressed.
";

#[test]
fn a_heading_does_not_separate_claims() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    // A heading is a sentence, not a scope wall between its section's claims.
    let logical = reply(HEADED, "does the document contradict itself?").expect("reply");
    assert!(logical.contains("1 inconsistency"), "{logical}");
}

#[test]
fn an_explicit_contradiction_is_cited_both_ways() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let logical = reply(CONTRADICTION, "is this document logical?").expect("logical");
    assert!(logical.contains("no: 1 inconsistency"), "{logical}");
    assert!(logical.contains("The door is open."), "{logical}");
    assert!(logical.contains("The door is not open."), "{logical}");

    let illogical = reply(CONTRADICTION, "is this doc illogical?").expect("illogical");
    assert!(illogical.contains("yes: 1 inconsistency"), "{illogical}");

    let list =
        reply(CONTRADICTION, "what logical inconsistencies are in this?").expect("inconsistencies");
    assert!(list.contains("1 inconsistency"), "{list}");
    assert!(list.contains("p1"), "{list}");
}

#[test]
fn a_condition_scopes_the_contradiction() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    // Two opposite claims under different conditions are not one assertion,
    // and neither is an unconditional claim a contradiction of a conditional.
    let scoped = "=== page 1 ===\nWhen the tank is full, the door is open.\nWhen the tank is empty, the door is not open.\nThe pump is off.\n";
    let text = reply(scoped, "is this document logical?").expect("logical");
    assert!(
        text.contains("yes: no explicit contradiction in 2"),
        "{text}"
    );
    // The same condition: the opposite claim is one cited inconsistency.
    let same = "=== page 1 ===\nWhen the tank is full, the door is open.\nWhen the tank is full, the door is not open.\n";
    let text = reply(same, "is this document logical?").expect("logical");
    assert!(text.contains("no: 1 inconsistency"), "{text}");
    assert!(text.contains("door is open"), "{text}");
    assert!(text.contains("door is not open"), "{text}");
}

#[test]
fn a_consistent_document_names_the_checked_count() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(CONSISTENT, "is this document logical?").expect("logical");
    assert!(
        text.contains("yes: no explicit contradiction in 2"),
        "{text}"
    );
    assert!(text.contains("not a proof of global consistency"), "{text}");
}

#[test]
fn a_state_change_is_not_a_contradiction() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(STATE_CHANGE, "is this document logical?").expect("state");
    assert!(
        text.contains("yes: no explicit contradiction in 2"),
        "{text}"
    );
    assert!(!text.contains("inconsistency(ies)"), "{text}");
}

#[test]
fn a_document_with_no_claims_is_unknown_not_logical() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(NO_CLAIMS, "is this document logical?").expect("no claims");
    assert!(text.contains("unknown: no formalizable claims"), "{text}");
}

#[test]
fn a_later_event_after_death_is_a_cited_temporal_conflict() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(MARY_TIMELINE, "is this document logical?").expect("mary");
    assert!(text.contains("no: 1 inconsistency"), "{text}");
    assert!(text.contains("inferred: declared state profile"), "{text}");
    assert!(text.contains("Mary died in 1995."), "{text}");
    assert!(text.contains("Mary was married in 1999."), "{text}");
    assert!(text.contains("ends alive"), "{text}");
    assert!(text.contains("requires alive"), "{text}");
}

#[test]
fn a_second_marriage_without_a_divorce_conflicts_on_the_state() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(DOUBLE_MARRIAGE, "is this document logical?").expect("marriage");
    assert!(text.contains("no: 1 inconsistency"), "{text}");
    assert!(text.contains("ends single"), "{text}");
    assert!(text.contains("requires single"), "{text}");
}

#[test]
fn a_pair_with_no_declared_rule_is_not_called_illogical() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(NO_RULE_TIMELINE, "is this document logical?").expect("no rule");
    assert!(text.contains("yes: no explicit contradiction"), "{text}");
    assert!(!text.contains("temporal (inferred"), "{text}");
}

#[test]
fn a_contrast_is_a_note_not_an_inconsistency() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(BETTY_CONTRAST, "is this document logical?").expect("betty");
    assert!(text.contains("yes: no explicit contradiction"), "{text}");
    assert!(
        text.contains("narrative contrast (not a contradiction)"),
        "{text}"
    );
    assert!(text.contains("Betty loves Tom"), "{text}");
    assert!(text.contains("Betty marries Bob"), "{text}");
    assert!(!text.contains("inconsistency(ies)"), "{text}");
}

#[test]
fn a_negated_status_conflicts_with_an_affirmed_status() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(BOB_STATUS, "is this document logical?").expect("bob");
    assert!(text.contains("no: 1 inconsistency"), "{text}");
    assert!(text.contains("Bob worked at the coal mine."), "{text}");
    assert!(text.contains("Bob never had a job."), "{text}");
}

#[test]
fn a_transitive_verb_does_not_project_onto_its_agent() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    // `Bob killed Mary` makes Mary dead, not Bob: a later Bob-marriage is not
    // a conflict.
    let text = reply(KILL_AGENT, "is this document logical?").expect("kill agent");
    assert!(text.contains("yes: no explicit contradiction"), "{text}");
}

#[test]
fn a_passive_projects_the_result_onto_the_patient() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    // `Mary was killed` makes Mary the undergoer: a later Mary-marriage is a
    // conflict.
    let text = reply(KILL_PATIENT, "is this document logical?").expect("kill patient");
    assert!(text.contains("no: 1 inconsistency"), "{text}");
    assert!(text.contains("ends alive"), "{text}");
    assert!(text.contains("requires alive"), "{text}");
}

#[test]
fn unresolved_pronoun_subjects_are_not_contradictions() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let doc = "=== page 1 ===\nIt is necessary.\nThis is valid.\n\x0c=== page 2 ===\nIt is not necessary.\nThis is not valid.\n";
    let text = reply(doc, "what logical inconsistencies are in this document?").expect("pronouns");
    assert!(
        !text.contains("inconsistency(ies)") && !text.contains("contradicts"),
        "expected no contradiction on unresolved pronouns, got: {text}"
    );
    assert!(
        text.contains("unknown: no formalizable claims"),
        "expected abstention on unresolved pronouns, got: {text}"
    );
}

#[test]
fn a_version_scope_blocks_a_negative_pair() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let scoped =
        "=== page 1 ===\nThis input type is not valid in HTML 4.01.\nThis input type is valid.\n";
    let logical = reply_with_states(scoped, "is this document logical?", "").expect("scoped");
    assert!(
        logical.contains("yes: no explicit contradiction"),
        "{logical}"
    );
    let same = "=== page 1 ===\nThis input type is not valid in HTML 4.01.\nThis input type is valid in HTML 4.01.\n";
    let logical = reply_with_states(same, "is this document logical?", "").expect("same scope");
    assert!(logical.contains("no: 1 inconsistency"), "{logical}");
    assert!(logical.contains("HTML 4.01"), "{logical}");
}

#[test]
fn a_conditional_is_not_an_assertion() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = "=== page 1 ===\nThe end tag is optional if the body element is not immediately followed by a comment.\nThe end tag is not optional.\n";
    let logical = reply_with_states(text, "is this document logical?", "").expect("conditional");
    assert!(
        logical.contains("yes: no explicit contradiction"),
        "{logical}"
    );
}

#[test]
fn an_exclusive_definition_conflicts_without_a_declared_group() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    // Verbatim definition from *The Rust Programming Language*: a crate is
    // one of two forms. No states.tsv participates.
    let definition = "A crate can come in one of two forms: a binary crate or a library crate.\n";
    let text = format!("=== page 1 ===\n{definition}The crate is binary.\nThe crate is library.\n");
    let logical = reply_with_states(&text, "is this document logical?", "").expect("derived");
    assert!(logical.contains("no: 1 inconsistency"), "{logical}");
    assert!(logical.contains("binary"), "{logical}");
    assert!(logical.contains("library"), "{logical}");

    // Without the definition the same pair is a caution, not a contradiction.
    let control = "=== page 1 ===\nThe crate is binary.\nThe crate is library.\n";
    let logical = reply_with_states(control, "is this document logical?", "").expect("control");
    assert!(
        logical.contains("yes: no explicit contradiction"),
        "{logical}"
    );
}

#[test]
fn a_contradiction_question_with_in_this_document_keeps_its_cue() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let wordnet = WordNet::load_cached(
        &wordnet_dir().expect("wordnet"),
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    let text = "The gate is open. The gate is not open.\n";
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    for question in [
        "Find contradictions in this document",
        "Is there any contradiction in this document?",
    ] {
        let reply = query::reply_with_text(question, &index, &graph, &wordnet, None, Some(text))
            .expect("reply")
            .to_string();
        assert!(reply.contains("inconsistency"), "{question}: {reply}");
        assert!(reply.contains("gate"), "{question}: {reply}");
    }
}

#[test]
fn a_prior_imperative_or_greeting_does_not_steal_the_contradiction_subject() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let wordnet = WordNet::load_cached(
        &wordnet_dir().expect("wordnet"),
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    for prefix in [
        "Hello.\n\n",
        "Call `total` with integer slices. See details.\n\n",
    ] {
        let text = format!("{prefix}The gate is open. The gate is not open.\n");
        let index = index::build(&text, None);
        let graph = graph::build(&text, &index, &wordnet);
        let reply = query::reply_with_text(
            "Are there contradictions in this document?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(&text),
        )
        .expect("reply")
        .to_string();
        assert!(reply.contains("yes: 1 inconsistency"), "{prefix:?}: {reply}");
    }
}
