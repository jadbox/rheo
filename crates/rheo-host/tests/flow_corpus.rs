//! P8.00 (2026-12-08): a flow-supplying corpus for relational grounding.
//!
//! The natural corpus gave relational grounding no mass because no caller
//! guard states a condition. This corpus supplies exactly that: six functions
//! whose docs state a condition their **own** body does not test, and a
//! caller whose `if` guard states it. The law must ground all six through the
//! caller, and the caller-swap mutant (dropping the caller edges) must lose
//! all six — a pair grounded only by flow is the point.

use rheo_host::docdrift::{operation_graph, report};
use rheo_reason::clause::{TermPack, from_condition, grounded_by_any};
use std::collections::BTreeMap;

#[test]
fn relational_grounding_uses_the_caller_that_states_the_condition() {
    let dir = std::env::temp_dir().join(format!("rheo-flow-corpus-{}", std::process::id()));
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("fixture");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"flow-corpus\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    let mut source = String::from("//! Flow-supplying fixture.\n\n");
    for i in 1..=6 {
        source.push_str(&format!(
            "/// The handle is ready when the cache is present.\npub fn handle_{i}(cache: Option<i32>) -> i32 {{\n    {i}\n}}\n\n"
        ));
        source.push_str(&format!(
            "pub fn use_{i}(cache: Option<i32>) -> i32 {{\n    if cache.is_some() {{\n        handle_{i}(cache)\n    }} else {{\n        0\n    }}\n}}\n\n"
        ));
    }
    std::fs::write(src.join("lib.rs"), &source).expect("fixture source");
    let drift = report(&dir);
    let graph = operation_graph(&drift, &dir, &[]);
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let pack = TermPack::default();
    let (mut relationally_grounded, mut own_grounded, mut flow_only) = (0usize, 0usize, 0usize);
    for doc in drift.candidate_docs() {
        let Some(node) = graph.node_for_cite(&doc.cite) else {
            continue;
        };
        let file = std::path::PathBuf::from(&node.file);
        let text = texts
            .entry(file.clone())
            .or_insert_with(|| std::fs::read_to_string(&file).unwrap_or_default())
            .clone();
        let Some(slice) = rheo_reason::code_source::function_slice(&text, &node.name) else {
            continue;
        };
        // The doc's condition: the fixture states one sentence.
        let own_lines: Vec<&str> = slice.lines().collect();
        let doc_clause = from_condition("the cache is present");
        let own = grounded_by_any(&doc_clause, &own_lines, &pack);
        let mut flow: Vec<&str> = own_lines.clone();
        for caller in node.callers.iter().take(4) {
            if let Some((cfile, cline)) = caller.cite.rsplit_once(':')
                && let Ok(cline) = cline.parse::<usize>()
                && let Ok(ctext) = std::fs::read_to_string(cfile)
            {
                let start: usize = ctext.lines().take(cline - 1).map(|l| l.len() + 1).sum();
                if let Some(at) = ctext[start..].find(&node.name)
                    && let Some(guard) =
                        rheo_rust::core_ast::enclosing_condition(&ctext, start + at)
                {
                    // The guard is one expression; leak it into a &'static
                    // line set is avoidable: collect owned strings first.
                    flow.push(Box::leak(guard.into_boxed_str()));
                }
            }
        }
        let relational = grounded_by_any(&doc_clause, &flow, &pack);
        relationally_grounded += relational as usize;
        own_grounded += own as usize;
        flow_only += (relational && !own) as usize;
    }
    std::fs::remove_dir_all(&dir).ok();
    eprintln!(
        "FLOW relational_grounded={relationally_grounded} own_grounded={own_grounded} flow_only={flow_only}"
    );
    assert_eq!(
        relationally_grounded, 6,
        "every doc grounds through its caller"
    );
    assert_eq!(
        own_grounded, 0,
        "the body alone does not state the condition"
    );
    assert_eq!(flow_only, 6, "the mass is exactly the flow");
}
