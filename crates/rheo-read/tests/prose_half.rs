//! The prose half's first gate: a document line is a claim effect, and the
//! claim's render is its own sentence.
//!
//! Gold: 40 tracked `docs/**/*.md` documents, copied verbatim beside this test
//! with a `id<TAB>path<TAB>sha256` manifest. Deliberately not a table of
//! sentences: the files are the corpus.

use rheo_read::query::prose::read_document;
use rheo_read::wordnet::WordNet;
use rheo_reason::spec::{Spec, project_claim, render_prose};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn gold_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/prose-docs")
}

fn wordnet_dir() -> Option<PathBuf> {
    if let Ok(lex) = std::env::var("RHEO_LEXICONS") {
        let candidate = PathBuf::from(lex).join("wordnet-3.1/dict");
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    let local = root().join("training/lexicons/wordnet-3.1/dict");
    local.is_dir().then_some(local)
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

fn manifest() -> Vec<(String, String, String)> {
    let path = gold_dir().join("manifest.tsv");
    let text = fs::read_to_string(&path).expect("manifest");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 3, "manifest row: {line}");
            (
                fields[0].to_string(),
                fields[1].to_string(),
                fields[2].to_string(),
            )
        })
        .collect()
}

fn effect(spec: &Spec) -> &rheo_reason::spec::Effect {
    assert_eq!(spec.effects.len(), 1, "a claim is one effect: {spec:?}");
    &spec.effects[0]
}

#[test]
fn a_document_line_is_a_claim_effect_that_renders_itself() {
    let Some(wordnet) = load_wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let verbs = wordnet.verb_forms();
    let is_verb = |word: &str| verbs.contains(word);
    let rows = manifest();
    assert_eq!(rows.len(), 40, "the gold is 40 documents");
    let mut claims = 0usize;
    let mut skips = 0usize;
    let mut exact = 0usize;
    let mut full_subject_on_line = 0usize;
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for (id, path, _sha) in &rows {
        let text = fs::read_to_string(gold_dir().join(format!("{id}.md")))
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        let document = read_document(path, &text, &is_verb);
        assert!(
            !document.specs.is_empty(),
            "{path} read no claim; it is not in the pool"
        );
        let lines: Vec<&str> = text.lines().collect();
        for spec in &document.specs {
            claims += 1;
            assert_eq!(spec.claim, spec.claim.trim());
            assert!(
                render_prose(spec).is_ok_and(|rendered| rendered == spec.claim),
                "{path}:{line} does not render itself: {:?} != {:?}",
                render_prose(spec),
                spec.claim,
                line = effect(spec).span.line
            );
            exact += 1;
            let effect = effect(spec);
            assert_eq!(effect.kind, "predicate");
            assert_eq!(effect.span.source, *path);
            assert!(effect.span.line >= 1 && effect.span.line <= lines.len());
            let subject = effect.subject.as_str();
            let line = lines[effect.span.line - 1];
            assert!(
                line.contains(subject),
                "{path}:{}: line does not hold the subject `{subject}`",
                effect.span.line
            );
            full_subject_on_line += 1;
        }
        skips += document.skipped.len();
        for skip in &document.skipped {
            *reasons.entry(skip.reason.clone()).or_default() += 1;
        }
    }
    println!(
        "prose-half: docs={} claims={claims} skips={skips} render_exact={exact} subject_on_line={full_subject_on_line}",
        rows.len()
    );
    println!("skips by reason: {reasons:?}");
    assert_eq!(exact, claims);
    assert_eq!(full_subject_on_line, claims);
}

#[test]
fn the_bracketed_slot_is_part_of_the_object() {
    // A one-line claim keeps the bracketed slot in its object.
    let spec = project_claim("x.md", "The suite is green (20/20).", 1, &|word| {
        word == "is"
    })
    .expect("claim");
    let claim_effect = effect(&spec);
    assert_eq!(
        (
            claim_effect.subject.as_str(),
            claim_effect.relation.as_str(),
            claim_effect.object.as_str()
        ),
        ("The suite", "is", "green (20/20)"),
        "{:?}",
        spec.claim
    );
    assert_eq!(render_prose(&spec).expect("render"), spec.claim);

    // The README sentence wraps its subject. The auxiliary selector now
    // names it `subject spans lines` instead of reading `blind` as the
    // relation: a named skip, not a wrong claim.
    let Some(wordnet) = load_wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let verbs = wordnet.verb_forms();
    let is_verb = |word: &str| verbs.contains(word);
    let text = fs::read_to_string(gold_dir().join("README.md")).expect("README fixture");
    let document = read_document("README.md", &text, &is_verb);
    let lines: Vec<&str> = text.lines().collect();
    let bracket_line = lines
        .iter()
        .position(|line| line.contains("20/20 (1.00)"))
        .expect("the bracket is on a line")
        + 1;
    assert_eq!(bracket_line, 674);
    assert!(
        document.skipped.iter().any(|skip| {
            skip.reason == "subject spans lines"
                && (bracket_line.saturating_sub(1)..=bracket_line).contains(&skip.span.line)
        }),
        "the wrapped-subject claim is a named skip"
    );
    assert!(
        !document
            .specs
            .iter()
            .any(|spec| effect(spec).object.contains("20/20 (1.00)")),
        "no wrong relation claims the bracketed line"
    );
}

#[test]
fn a_claim_is_canonical_and_renders_itself() {
    // Runs of space are layout, like a hard wrap: the claim is the canonical
    // sentence and the render is exact by construction.
    let spec = project_claim("x.md", "The  suite   is  green.", 1, &|word| word == "is")
        .expect("a copular claim");
    assert_eq!(spec.claim, "The suite is green.");
    assert_eq!(render_prose(&spec).expect("render"), spec.claim);
    assert_eq!(spec.effects[0].span.line, 1);
}

#[test]
fn a_table_row_is_a_named_skip_not_a_claim() {
    let text = "| metric | value |\n|---|---|\n| tests | 807 |\n";
    let document = read_document("table.md", text, &|_| true);
    assert!(document.specs.is_empty(), "a table row is not prose");
    assert_eq!(document.skipped.len(), 3);
    for skip in &document.skipped {
        assert_eq!(skip.reason, "table row");
    }
    assert_eq!(document.skipped[1].span.line, 2);
}

#[test]
fn a_claim_free_sentence_is_a_skip_with_a_reason() {
    let document = read_document("quiet.md", "A quiet sentence.\n", &|_| false);
    assert!(document.specs.is_empty());
    assert_eq!(document.skipped.len(), 1);
    assert_eq!(document.skipped[0].span.line, 1);
    assert_eq!(
        document.skipped[0].reason,
        "no claim in the declared verb lexicon"
    );

    let question = read_document("ask.md", "Is it true?\n", &|_| true);
    assert!(question.specs.is_empty());
    assert_eq!(question.skipped[0].reason, "not a declarative claim");
}
