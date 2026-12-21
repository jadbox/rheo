//! P8.00 (2026-12-08): real-corpus search for flow-grounded doc conditions.
//!
//! The authored corpora prove the law; this census asks whether any local
//! real code supplies the same shape — a doc condition its own body does not
//! state but a caller's guard does. Every flow-only grounding is printed with
//! the caller line for hand-labelling.

use rheo_host::docdrift::{operation_graph, report};
use rheo_reason::clause::{TermPack, from_condition, grounded_by_any, identifier_parts};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn caller_guards(
    file: &Path,
    name: &str,
    callers: &[rheo_host::docdrift::ImpactCitation],
) -> Vec<String> {
    let Ok(_text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for caller in callers.iter().take(6) {
        let Some((cfile, cline)) = caller.cite.rsplit_once(':') else {
            continue;
        };
        let Ok(cline) = cline.parse::<usize>() else {
            continue;
        };
        let Ok(ctext) = std::fs::read_to_string(cfile) else {
            continue;
        };
        let start: usize = ctext.lines().take(cline - 1).map(|l| l.len() + 1).sum();
        if let Some(at) = ctext[start..].find(name)
            && let Some(guard) = rheo_rust::core_ast::enclosing_condition(&ctext, start + at)
        {
            let guard = guard.trim();
            if !guard.starts_with("let ") && !guard.contains(';') {
                out.push(guard.to_string());
            }
        }
    }
    out
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn real_corpus_flow() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roots = [
        repo.join("crates"),
        repo.join("../dzog3d/crates"),
        repo.join("../dzoglang2d/crates"),
        repo.join("tmpagent"),
    ];
    let dict = repo.join("training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let pack = TermPack::default();
    let (mut pairs, mut own, mut flow, mut flow_only) = (0usize, 0usize, 0usize, 0usize);
    let mut samples: Vec<String> = Vec::new();
    for root in roots.iter().filter(|root| root.is_dir()) {
        let drift = report(root);
        let graph = operation_graph(&drift, root, &[]);
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        for doc in drift.candidate_docs() {
            let Some(node) = graph.node_for_cite(&doc.cite) else {
                continue;
            };
            let file = PathBuf::from(&node.file);
            let text = texts
                .entry(file.clone())
                .or_insert_with(|| std::fs::read_to_string(&file).unwrap_or_default())
                .clone();
            let Some(slice) = rheo_reason::code_source::function_slice(&text, &node.name) else {
                continue;
            };
            let Some((file_part, line)) = doc.cite.rsplit_once(':') else {
                continue;
            };
            let located = rheo_read::contracts::located_in(&file, &text)
                .into_iter()
                .find(|located| located.doc_cite.rsplit(':').next() == Some(line));
            let Some(located) = located else {
                continue;
            };
            let flat = located.doc.replace('\n', " ");
            let Some(condition) =
                rheo_reason::spec::spec_sentences(&flat)
                    .iter()
                    .find_map(|sentence| {
                        rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                            .map(|ext| ext.condition)
                    })
            else {
                continue;
            };
            let _ = file_part;
            pairs += 1;
            let clause = from_condition(&condition);
            let own_lines: Vec<&str> = slice.lines().collect();
            let grounded_own = grounded_by_any(&clause, &own_lines, &pack);
            own += grounded_own as usize;
            let guards = caller_guards(&file, &node.name, &node.callers);
            let mut flow_lines: Vec<&str> = own_lines.clone();
            for guard in &guards {
                flow_lines.push(guard);
            }
            let grounded_flow = grounded_by_any(&clause, &flow_lines, &pack);
            flow += grounded_flow as usize;
            if grounded_flow && !grounded_own {
                flow_only += 1;
                if samples.len() < 20 {
                    let beyond: String = guards
                        .iter()
                        .find(|guard| {
                            let parts: Vec<String> = identifier_parts(guard);
                            identifier_parts(&condition)
                                .iter()
                                .any(|part| parts.contains(part))
                        })
                        .cloned()
                        .unwrap_or_default();
                    samples.push(format!(
                        "FLOWONLY {}:{} fn={} cond={:?} caller={:?}",
                        file.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or_default(),
                        doc.cite.rsplit(':').next().unwrap_or_default(),
                        node.name,
                        condition.chars().take(70).collect::<String>(),
                        beyond.chars().take(70).collect::<String>()
                    ));
                }
            }
        }
    }
    for sample in &samples {
        eprintln!("{sample}");
    }
    eprintln!("REALFLOW pairs={pairs} own={own} flow={flow} flow_only={flow_only}");
    assert!(
        pairs > 0,
        "expected candidate conditions across the real corpora"
    );
}
