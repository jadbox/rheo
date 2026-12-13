//! The operation-coverage census, per tree.
//!
//! `cargo run -p rheo-rust --bin op_coverage` walks the default trees and
//! prints the table recorded in `tasks.md`. `--root name=path` replaces the set;
//! `--detail` adds the top operations and refusal causes.

use std::path::PathBuf;

use rheo_rust::census::{
    Class, bodies, bodies_ast, duplicate_groups, sketch_scan, subterm_scan, summarize,
};

fn main() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut roots = vec![
        ("rheo".to_string(), repo.join("crates")),
        ("dzog3d".to_string(), repo.join("../dzog3d")),
        ("dzoglang2d".to_string(), repo.join("../dzoglang2d")),
        ("tmpagent".to_string(), repo.join("tmpagent")),
    ];
    let mut explicit = Vec::new();
    let mut detail = false;
    let mut nonops = false;
    let mut dups = false;
    let mut ast = false;
    let mut sketch = false;
    let mut subterm = false;
    for arg in std::env::args().skip(1) {
        if let Some(spec) = arg.strip_prefix("--root=") {
            if let Some((name, path)) = spec.split_once('=') {
                explicit.push((name.to_string(), PathBuf::from(path)));
            }
        } else if arg == "--detail" {
            detail = true;
        } else if arg == "--nonops" {
            nonops = true;
        } else if arg == "--dups" {
            dups = true;
        } else if arg == "--ast" {
            ast = true;
        } else if arg == "--sketch" {
            sketch = true;
        } else if arg == "--subterm" {
            subterm = true;
        }
    }
    if !explicit.is_empty() {
        roots = explicit;
    }
    println!(
        "| tree | accepted | operations | coverage | quote | restate | sequence | control | state | loop | compute | effect | unbuilt | reader_refused |"
    );
    println!(
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |"
    );
    let mut details = Vec::new();
    let mut quotients = Vec::new();
    for (tree, root) in &roots {
        if !root.exists() {
            println!("| {tree} | absent | | | | | | | | | | | | |");
            continue;
        }
        let facts = if ast { bodies_ast(root) } else { bodies(root) };
        let summary = summarize(&facts);
        let n = |key: &str| summary.non_operations.get(key).copied().unwrap_or(0);
        let unbuilt: usize = summary.unbuilt.values().sum();
        println!(
            "| {tree} | {} | {} | {:.2}% | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            summary.accepted,
            summary.operation_count(),
            summary.coverage_bps() as f64 / 100.0,
            n("quote"),
            n("restate"),
            n("sequence"),
            n("control"),
            n("state"),
            n("loop"),
            n("compute"),
            n("effect"),
            unbuilt,
            summary.refused.values().sum::<usize>(),
        );
        if sketch {
            for cluster in sketch_scan(&facts).iter().take(20) {
                let names: Vec<String> = cluster
                    .members
                    .iter()
                    .take(3)
                    .map(|fact| format!("{}:{}", fact.file.display(), fact.name))
                    .collect();
                let receipt = match &cluster.receipt {
                    Some(receipt) => format!(
                        "candidate={} skeleton={} domain={} group={} params={} restores={} lines={}->{}+{} saved={} dr={} effect-mismatch={} borrowed-order={} shared-callers={}",
                        receipt.candidate,
                        receipt.skeleton,
                        receipt.domain,
                        receipt.group,
                        receipt.params,
                        receipt.restores,
                        receipt.source_lines,
                        receipt.shared_lines,
                        receipt.call_lines,
                        receipt.saved_lines,
                        receipt.delta_r_dist_bps,
                        receipt.effect_mismatch,
                        receipt.borrowed_order,
                        receipt.shared_callers,
                    ),
                    None => "no receipt (fewer than two cores)".to_string(),
                };
                println!(
                    "sketch\t{}\t{}\t{}\t{}",
                    cluster.members.len(),
                    cluster.sketch,
                    receipt,
                    names.join(", ")
                );
            }
        }
        if subterm {
            for group in subterm_scan(&facts).iter().take(20) {
                println!(
                    "subterm\t{}\tbodies={} params={} restores={} domain={} hot={} whole={} dr={} candidate={} artifacts={} sig={} :: {}",
                    group.skeleton,
                    group.bodies,
                    group.params,
                    group.restores,
                    group.domain,
                    group.hot,
                    group.whole,
                    group.delta_r_dist_bps,
                    group.candidate,
                    group.artifacts.join(","),
                    group.signature,
                    group
                        .occurrences
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
        }
        if dups {
            for group in duplicate_groups(&facts) {
                println!(
                    "dup\t{}\tret={}\towner={}\t{}",
                    group.artifact,
                    group.ret,
                    group.owner,
                    group.members.join(", ")
                );
            }
        }
        if nonops {
            let mut rows: Vec<String> = facts
                .iter()
                .filter_map(|fact| match &fact.class {
                    Class::NonOperation(reason)
                        if matches!(*reason, "quote" | "restate" | "loop") =>
                    {
                        Some(format!("{reason}\t{}:{}", fact.file.display(), fact.name))
                    }
                    _ => None,
                })
                .collect();
            rows.sort();
            for row in rows {
                println!("{row}");
            }
        }
        quotients.push(format!(
            "| {tree} | {} | {} | {:.2}% | {:.2}% |",
            summary.operation_count(),
            summary.distinct_keys(),
            summary.r_dist_bps() as f64 / 100.0,
            summary.r_surf_bps() as f64 / 100.0,
        ));
        if detail {
            let mut operations: Vec<_> = summary.operations.iter().collect();
            operations.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let mut causes: Vec<_> = summary.unbuilt.iter().collect();
            causes.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let ops = operations
                .into_iter()
                .take(8)
                .map(|(name, count)| format!("{name} {count}"))
                .collect::<Vec<_>>()
                .join(", ");
            let causes = causes
                .into_iter()
                .take(4)
                .map(|(reason, count)| format!("{reason} {count}"))
                .collect::<Vec<_>>()
                .join("; ");
            details.push(format!("| {tree} | {ops} | {causes} |"));
        }
    }
    if detail {
        println!("\n| tree | operations | distinct keys | R_dist | R_surf |");
        println!("| --- | ---: | ---: | ---: | ---: |");
        for row in &quotients {
            println!("{row}");
        }
        println!("\n| tree | top operations | top unbuilt causes |");
        println!("| --- | --- | --- |");
        for row in details {
            println!("{row}");
        }
    }
}
