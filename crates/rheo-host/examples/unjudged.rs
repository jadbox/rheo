//! P11.6: the witness leg. List the proved rows that have an exact caller and
//! no naming test — the candidates a discriminating test would move from
//! `independent` to `judged`. Read-only.
//!
//! `cargo run -p rheo-host --example unjudged -- <dir>`

use std::path::Path;

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "crates".to_string());
    let dir = Path::new(&dir);
    let pack = std::fs::read_to_string("domain-pack.txt")
        .ok()
        .and_then(|text| rheo_reason::domain_pack::DomainPack::parse(&text).ok());
    let guide = ["README.md", "docs/whitepaper.md"]
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect::<Vec<_>>()
        .join("\n");
    let contracts = rheo_read::contracts::report_with_pack_and_guide(
        dir,
        pack.as_ref(),
        (!guide.is_empty()).then_some(guide.as_str()),
    );
    let drift = rheo_host::docdrift::report(dir);
    let mut graph = rheo_host::docdrift::operation_graph(&drift, dir, &[]);
    let joined = graph.join_contracts(&contracts);
    let exact = rheo_host::docdrift::exact_callers(&mut graph, dir);
    eprintln!(
        "contracts proven {} · joined {joined} · exact callers {:?}",
        contracts.proofs.len(),
        exact
    );
    let mut rows: Vec<(&str, &str, usize, &str)> = Vec::new();
    for op in &graph.operations {
        let Some(contract) = &op.contract else {
            continue;
        };
        if contract.verdict != "proved" || contract.law == "echo" {
            continue;
        }
        if op.edges_exact && !op.callers.is_empty() && op.tests.is_empty() {
            rows.push((&op.file, &op.name, op.callers.len(), &contract.law));
        }
    }
    rows.sort();
    for (file, name, callers, law) in &rows {
        println!("{file}::{name}\tcallers={callers}\t{law}");
    }
    println!("TOTAL {}", rows.len());
    // The highest-value conversions: rows proved only by restating the body,
    // with both world edges already exact. An independent doc would make each
    // one judged, so this is the echo frontier.
    let mut echoes: Vec<(&str, &str, usize, usize)> = Vec::new();
    for op in &graph.operations {
        let Some(contract) = &op.contract else {
            continue;
        };
        if contract.verdict != "proved" || contract.law != "echo" {
            continue;
        }
        if op.edges_exact && !op.callers.is_empty() && !op.tests.is_empty() {
            echoes.push((&op.file, &op.name, op.callers.len(), op.tests.len()));
        }
    }
    echoes.sort();
    for (file, name, callers, tests) in &echoes {
        println!("ECHO {file}::{name}\tcallers={callers}\ttests={tests}");
    }
    println!("ECHO_TOTAL {}", echoes.len());
}
