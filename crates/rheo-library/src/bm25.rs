//! BM25 embedder / scorer wrappers.
//!
//! BM25 is a corpus-level model: document weights are normalized by the corpus
//! average document length, `avgdl`. Every document in a ledger must therefore
//! be embedded with the *same* `avgdl`, and the query must be embedded with it
//! too. The ledger header stores that value; sync refits it on a full reindex.

use bm25::{EmbedderBuilder, Embedding, Language, LanguageMode, Scorer, TokenEmbedding, Tokenizer};

use crate::ledger::{EmbedderConfig, LedgerRecord};

/// The concrete embedder used for the index.
pub type IndexEmbedder = bm25::Embedder<u32, bm25::DefaultTokenizer>;

/// Fallback average document length, mirroring bm25's built-in fallback.
const FALLBACK_AVGDL: f32 = 256.0;
const QUERY_LANGUAGE: Language = Language::English;

/// Tokenized document length (BM25's `dl`): stop words removed and terms
/// stemmed, exactly as the crate's embedder will count them.
pub fn token_count(text: &str) -> usize {
    let tokenizer = bm25::DefaultTokenizer::new(LanguageMode::Fixed(QUERY_LANGUAGE));
    tokenizer.tokenize(text).len()
}

/// Corpus average document length from a total token count and document count.
pub fn corpus_avgdl(total_tokens: usize, docs: usize) -> f32 {
    if docs == 0 {
        return FALLBACK_AVGDL;
    }
    let avg = total_tokens as f32 / docs as f32;
    if avg <= 0.0 { FALLBACK_AVGDL } else { avg }
}

/// Build an embedder for a given corpus average document length.
pub fn build_embedder(avgdl: f32) -> IndexEmbedder {
    EmbedderBuilder::<u32>::with_avgdl(avgdl)
        .language_mode(LanguageMode::Fixed(QUERY_LANGUAGE))
        .build()
}

/// Embed `text` into the sparse `(token_index, weight)` space.
pub fn embed(embedder: &IndexEmbedder, text: &str) -> Vec<(u32, f32)> {
    embedder
        .embed(text)
        .0
        .into_iter()
        .map(|e| (e.index, e.value))
        .collect()
}

/// Reconstruct a bm25 embedding from its stored pairs.
fn to_embedding(pairs: &[(u32, f32)]) -> Embedding<u32> {
    Embedding(
        pairs
            .iter()
            .map(|&(index, value)| TokenEmbedding { index, value })
            .collect(),
    )
}

/// Build a scorer over the searchable records. Placeholders (empty embeddings)
/// are skipped: they can never score.
fn scorer_for(records: &[LedgerRecord]) -> Scorer<String, u32> {
    let mut scorer = Scorer::<String, u32>::new();
    for r in records.iter().filter(|r| r.is_searchable()) {
        scorer.upsert(&r.relpath, to_embedding(&r.embedding));
    }
    scorer
}

/// Rank `records` against `query` under `config`.
///
/// Returns `(relpath, score)` sorted by score descending, ties broken by
/// relpath ascending so the result is deterministic. Only documents with a
/// positive score are returned; when nothing matches, the alphabetically first
/// searchable record is returned with score `0.0` (a stable fallback).
pub fn query_ranked(
    records: &[LedgerRecord],
    query: &str,
    config: &EmbedderConfig,
    top: usize,
) -> Vec<(String, f32)> {
    let Some(first) = records
        .iter()
        .filter(|record| record.is_searchable())
        .min_by(|a, b| a.relpath.cmp(&b.relpath))
    else {
        return Vec::new();
    };
    let embedder = build_embedder(config.avgdl);
    let scorer = scorer_for(records);
    query_with_scorer(first, &scorer, &embedder, records, query, top)
}

/// Batch form for one ledger: postings are built once from the sparse record
/// embeddings, then each query is scored without cloning document ids into an
/// inverted HashSet per token. Prose preview sends several claim queries at
/// once; rebuilding the generic scorer per claim dominated write latency.
pub fn query_ranked_many(
    records: &[LedgerRecord],
    queries: &[String],
    config: &EmbedderConfig,
    top: usize,
) -> Vec<Vec<(String, f32)>> {
    let refs: Vec<&LedgerRecord> = records.iter().collect();
    query_ranked_many_refs(&refs, queries, config, top)
}

/// Zero-clone reference form of [`query_ranked_many`] so callers holding a
/// ledger map do not copy every record and embedding just to score queries.
pub fn query_ranked_many_refs(
    records: &[&LedgerRecord],
    queries: &[String],
    config: &EmbedderConfig,
    top: usize,
) -> Vec<Vec<(String, f32)>> {
    let searchable: Vec<&LedgerRecord> = records
        .iter()
        .copied()
        .filter(|record| record.is_searchable())
        .collect();
    let Some(first) = searchable
        .iter()
        .min_by(|a, b| a.relpath.cmp(&b.relpath))
    else {
        return vec![Vec::new(); queries.len()];
    };
    let embedder = build_embedder(config.avgdl);
    // token index -> (document index, first sparse weight) once per document.
    let mut postings: std::collections::HashMap<u32, Vec<(usize, f32)>> =
        std::collections::HashMap::new();
    for (doc_index, record) in searchable.iter().enumerate() {
        let mut seen = std::collections::HashSet::new();
        for &(index, value) in &record.embedding {
            if seen.insert(index) {
                postings.entry(index).or_default().push((doc_index, value));
            }
        }
    }
    let doc_count = searchable.len() as f32;
    queries
        .iter()
        .map(|query| {
            let query_embedding = embedder.embed(query);
            let mut scores = vec![0f32; searchable.len()];
            let mut touched = vec![false; searchable.len()];
            for token in query_embedding.iter() {
                let Some(docs) = postings.get(&token.index) else {
                    continue;
                };
                let frequency = docs.len() as f32;
                let idf = (1f32 + ((doc_count - frequency + 0.5) / (frequency + 0.5))).ln();
                for &(doc_index, value) in docs {
                    scores[doc_index] += idf * value;
                    touched[doc_index] = true;
                }
            }
            let scored: Vec<(String, f32)> = searchable
                .iter()
                .enumerate()
                .filter(|(index, _)| touched[*index] && scores[*index] > 0.0)
                .map(|(index, record)| (record.relpath.clone(), scores[index]))
                .collect();
            finalize_ranked(scored, first, records, query, top)
        })
        .collect()
}

fn query_with_scorer(
    first: &LedgerRecord,
    scorer: &Scorer<String, u32>,
    embedder: &IndexEmbedder,
    records: &[LedgerRecord],
    query: &str,
    top: usize,
) -> Vec<(String, f32)> {
    let query_embedding = embedder.embed(query);
    let scored: Vec<(String, f32)> = scorer
        .matches(&query_embedding)
        .into_iter()
        .filter(|s| s.score > 0.0)
        .map(|s| (s.id, s.score))
        .collect();
    let refs: Vec<&LedgerRecord> = records.iter().collect();
    finalize_ranked(scored, first, &refs, query, top)
}

fn finalize_ranked(
    mut scored: Vec<(String, f32)>,
    first: &LedgerRecord,
    records: &[&LedgerRecord],
    query: &str,
    top: usize,
) -> Vec<(String, f32)> {
    // Title tokens are evidence too: a question naming the work itself
    // ("who wrote The Undivided Universe?") must find that book even when
    // other books discuss it more often. Quadratic in matched title tokens.
    const TITLE_STOP: [&str; 8] = ["who", "wrote", "what", "the", "is", "a", "an", "of"];
    let query_tokens: std::collections::BTreeSet<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| token.len() >= 3 && !TITLE_STOP.contains(token))
        .map(str::to_string)
        .collect();
    let title_hits = |relpath: &str| -> f32 {
        let stem = std::path::Path::new(relpath)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(relpath);
        stem.to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|token| query_tokens.contains(*token))
            .count() as f32
    };
    let title_bonus = |relpath: &str| -> f32 {
        let hits = title_hits(relpath);
        if hits <= 0.0 || query_tokens.is_empty() {
            return 0.0;
        }
        // Weight title overlap by query-token coverage so a single generic
        // word in a filename (e.g. "law" for "newton second law") cannot
        // drown a much stronger multi-term body match, while full title
        // matches ("The Undivided Universe") keep the full quadratic boost.
        let coverage = (hits / query_tokens.len() as f32).min(1.0);
        hits * hits * 5.0 * coverage * coverage
    };
    for (relpath, score) in &mut scored {
        *score += title_bonus(relpath);
    }
    // A title match with no content overlap still enters the ranking.
    let ranked_ids: std::collections::BTreeSet<String> =
        scored.iter().map(|(relpath, _)| relpath.clone()).collect();
    for record in records {
        if !ranked_ids.contains(record.relpath.as_str()) {
            let bonus = title_bonus(&record.relpath);
            if bonus > 0.0 {
                scored.push((record.relpath.clone(), bonus));
            }
        }
    }
    // `matches` sorts by score only. Make ties deterministic.
    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });
    if scored.is_empty() {
        scored.push((first.relpath.clone(), 0.0));
    }
    scored.truncate(top.max(1));
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(relpath: &str, text: &str, avgdl: f32) -> LedgerRecord {
        let embedder = build_embedder(avgdl);
        LedgerRecord {
            relpath: relpath.to_string(),
            entry_name: relpath.to_string(),
            abs_path: format!("/tmp/{relpath}"),
            size: text.len() as u64,
            mtime_ns: 1,
            source: format!("/tmp/{relpath}"),
            pages: 1,
            token_count: token_count(text) as u32,
            embedding: embed(&embedder, text),
            embedder_config: EmbedderConfig {
                avgdl,
                ..EmbedderConfig::default()
            },
        }
    }

    #[test]
    fn ranks_the_matching_document_first() {
        let avgdl = 64.0;
        let records = vec![
            record(
                "rust.txt",
                "Ownership is a set of rules that govern memory in Rust",
                avgdl,
            ),
            record(
                "cooking.md",
                "Roast the stew in the oven with carrots and onions",
                avgdl,
            ),
        ];
        let config = EmbedderConfig {
            avgdl,
            ..EmbedderConfig::default()
        };
        let ranked = query_ranked(&records, "ownership memory rules", &config, 5);
        assert_eq!(ranked.first().map(|(r, _)| r.as_str()), Some("rust.txt"));
    }

    #[test]
    fn a_title_match_beats_content_mentions() {
        let avgdl = 16.0;
        let records = vec![
            record(
                "books/The_Undivided_universe.pdf",
                "Bohm discusses wholeness and enfoldment at length",
                avgdl,
            ),
            record(
                "books/hiley.pdf",
                "Bohm wrote about the undivided universe and Bohm wrote more",
                avgdl,
            ),
        ];
        let config = EmbedderConfig {
            avgdl,
            ..EmbedderConfig::default()
        };
        let ranked = query_ranked(&records, "who wrote The Undivided Universe?", &config, 5);
        assert_eq!(
            ranked.first().map(|(r, _)| r.as_str()),
            Some("books/The_Undivided_universe.pdf"),
            "{ranked:?}"
        );
    }

    #[test]
    fn partial_generic_title_match_does_not_beat_stronger_body() {
        let avgdl = 32.0;
        let records = vec![
            record(
                "books/business_law.txt",
                "statute contract court judge commerce second clause law law",
                avgdl,
            ),
            record(
                "books/university_physics.txt",
                "newton second law force mass acceleration newton second law newton second law momentum",
                avgdl,
            ),
        ];
        let config = EmbedderConfig {
            avgdl,
            ..EmbedderConfig::default()
        };
        let ranked = query_ranked(&records, "newton second law", &config, 5);
        assert_eq!(
            ranked.first().map(|(r, _)| r.as_str()),
            Some("books/university_physics.txt"),
            "{ranked:?}"
        );
    }

    #[test]
    fn ties_are_broken_by_relpath() {
        let avgdl = 16.0;
        let records = vec![record("b.md", "stew", avgdl), record("a.md", "stew", avgdl)];
        let config = EmbedderConfig {
            avgdl,
            ..EmbedderConfig::default()
        };
        let ranked = query_ranked(&records, "stew", &config, 5);
        let names: Vec<&str> = ranked.iter().map(|(r, _)| r.as_str()).collect();
        assert_eq!(names, vec!["a.md", "b.md"]);
    }

    #[test]
    fn no_overlap_falls_back_to_first_record() {
        let avgdl = 16.0;
        let records = vec![
            record("b.md", "oranges", avgdl),
            record("a.md", "apples", avgdl),
        ];
        let config = EmbedderConfig {
            avgdl,
            ..EmbedderConfig::default()
        };
        let ranked = query_ranked(&records, "zebra", &config, 5);
        assert_eq!(ranked, vec![("a.md".to_string(), 0.0)]);
    }

    #[test]
    fn corpus_avgdl_handles_empty() {
        assert_eq!(corpus_avgdl(0, 0), FALLBACK_AVGDL);
        assert_eq!(corpus_avgdl(0, 3), FALLBACK_AVGDL);
        assert_eq!(corpus_avgdl(30, 3), 10.0);
    }

    #[test]
    fn batch_ranking_matches_single_queries() {
        let avgdl = 16.0;
        let records = vec![
            record(
                "books/rust.md",
                "ownership memory rules borrow checker",
                avgdl,
            ),
            record(
                "books/bash.md",
                "shell words pipes and redirection in bash",
                avgdl,
            ),
            record(
                "books/writing.md",
                "clear prose sentence order and editing",
                avgdl,
            ),
        ];
        let config = EmbedderConfig {
            avgdl,
            ..EmbedderConfig::default()
        };
        let queries = vec![
            "ownership memory rules".to_string(),
            "shell pipes bash".to_string(),
            "prose editing".to_string(),
            "zebra".to_string(),
        ];
        let batch = query_ranked_many(&records, &queries, &config, 5);
        for (query, got) in queries.iter().zip(batch.iter()) {
            let want = query_ranked(&records, query, &config, 5);
            assert_eq!(
                got.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(),
                want.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(),
                "{query}: {got:?} vs {want:?}"
            );
            for (left, right) in got.iter().zip(want.iter()) {
                assert!(
                    (left.1 - right.1).abs() < 1e-5,
                    "{query}: {left:?} vs {right:?}"
                );
            }
        }
    }
}
