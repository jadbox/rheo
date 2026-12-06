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
use std::sync::OnceLock;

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

/// The 14 MB WordNet artifact is loaded once per test process, not per test.
fn wordnet() -> Option<&'static WordNet> {
    static WORDNET: OnceLock<Option<WordNet>> = OnceLock::new();
    WORDNET.get_or_init(load_wordnet).as_ref()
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
    let claims: Vec<&rheo_reason::spec::Effect> = spec
        .effects
        .iter()
        .filter(|effect| effect.kind != "guard")
        .collect();
    assert_eq!(claims.len(), 1, "a claim is one non-guard effect: {spec:?}");
    claims[0]
}

#[test]
fn a_document_line_is_a_claim_effect_that_renders_itself() {
    let Some(wordnet) = wordnet() else {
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
    let mut binding_on_line = 0usize;
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut skip_chars: BTreeMap<String, usize> = BTreeMap::new();
    let mut claim_chars = 0usize;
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
            // A disjunction is a claim effect too; its surface is `Either A or
            // B`, and its clause is the citation seam.
            assert!(
                matches!(effect.kind, "predicate" | "disjunction"),
                "{}:{}: {} is not a claim effect",
                path,
                effect.span.line,
                effect.kind
            );
            assert_eq!(effect.span.source, *path);
            assert!(effect.span.line >= 1 && effect.span.line <= lines.len());
            // The citation is the seam: the subject's tail, the relation, and
            // the object's head on the cited line. A wrap before the seam is
            // layout, so the whole subject need not be on that one line.
            let subject_tail = effect.subject.split_whitespace().last().unwrap_or_default();
            let object_head = effect.object.split_whitespace().next().unwrap_or_default();
            let line = lines[effect.span.line - 1];
            // A split seam cites the value's line (the object head), labelled
            // `split`; a whole seam holds all three pieces.
            let split = effect.form == "split";
            assert!(
                line.contains(object_head)
                    && (split
                        || (line.contains(subject_tail) && line.contains(effect.relation.trim()))),
                "{path}:{}: the cited line is not the claim's citation: `{line}`",
                effect.span.line
            );
            binding_on_line += 1;
        }
        skips += document.skipped.len();
        for spec in &document.specs {
            claim_chars += spec.claim.chars().count();
        }
        for skip in &document.skipped {
            let count = reasons.entry(skip.reason.clone()).or_default();
            *count += 1;
            let line = lines[skip.span.line.saturating_sub(1)];
            *skip_chars.entry(skip.reason.clone()).or_default() += line.chars().count();
            if std::env::var_os("RHEO_PROSE_SKIP_SAMPLES").is_some() && *count <= 30 {
                println!("skip sample [{}]: {}", skip.reason, line.trim());
            }
        }
    }
    println!(
        "prose-half: docs={} claims={claims} skips={skips} render_exact={exact} binding_on_line={binding_on_line}",
        rows.len()
    );
    println!("skips by reason: {reasons:?}");
    println!("claim chars: {claim_chars}");
    println!("skip chars by reason: {skip_chars:?}");
    assert_eq!(exact, claims);
    assert_eq!(binding_on_line, claims);
}

#[test]
fn an_auxiliary_is_a_relation_without_the_lexicon() {
    // `does` is a closed auxiliary, not a WordNet content verb; the clause
    // still has a relation and a surface that re-renders.
    let document = read_document("x.md", "It does not parse.\n", &|_| false);
    assert_eq!(document.specs.len(), 1, "{:?}", document.skipped);
    assert_eq!(document.specs[0].claim, "It does not parse.");
    assert_eq!(document.specs[0].effects[0].relation, "does");
}

#[test]
fn a_blockquote_is_one_wrapped_paragraph() {
    // Each `> ` line is not its own paragraph: the wrapped sentence has to
    // join before the sentence boundary is decided.
    let text = "> Observed never upgrades;\n> inference is labelled.\n";
    let document = read_document("quote.md", text, &|word| word == "upgrades");
    // The blockquote is one paragraph; the joined sentence is two clauses.
    assert_eq!(document.blocks.len(), 1, "one wrapped blockquote paragraph");
    assert_eq!(document.specs.len(), 1, "{:?}", document.skipped);
    assert_eq!(document.specs[0].claim, "inference is labelled.");
    assert_eq!(document.skipped.len(), 1, "{:?}", document.skipped);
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

    // The README sentence wraps its subject. The citation is the seam: the
    // line holding the subject's tail, the relation (the auxiliary), and the
    // object's head; the wrap above it is layout, not a skip.
    let Some(wordnet) = wordnet() else {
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
    let claim = document
        .specs
        .iter()
        .find(|spec| effect(spec).object.contains("20/20 (1.00)"))
        .expect("the wrapped-subject claim is read");
    let cited = effect(claim).span.line;
    assert_eq!(cited, bracket_line, "the span is the seam line");
    assert_eq!(
        effect(claim).relation,
        "is",
        "the auxiliary is the relation"
    );
    assert!(
        !document
            .skipped
            .iter()
            .any(|skip| skip.reason == "subject spans lines"),
        "no wrapped subject is a blanket skip"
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
    assert_eq!(document.skipped[0].reason, "noun phrase, not a clause");

    let question = read_document("ask.md", "Is it true?\n", &|_| true);
    assert!(question.specs.is_empty());
    assert_eq!(question.skipped[0].reason, "not a declarative claim");
}
