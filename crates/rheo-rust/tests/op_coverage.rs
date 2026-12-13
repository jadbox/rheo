//! C7.2 — the census is not a test of one body: it is the denominator.
//!
//! Every body the Rust reader accepts is classified as a canonical `Body`
//! operation or a named reason it is not one. The test asserts the partition
//! and a floor; the exact table is printed and recorded in `tasks.md`.

use std::path::PathBuf;

use rheo_rust::census::{bodies, summarize};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// First census, 2026-12-03: rheo **67 bps** (29/4284), tmpagent **1417 bps**
/// (124/875). The floor is a small buffer; later runs may not lower it. A
/// coverage drop is a new sequence/quote/restate body, not a test edit.
const RHEO_FLOOR_BPS: u32 = 50;
const TMPAGENT_FLOOR_BPS: u32 = 1350;

#[test]
fn every_accepted_body_is_classified() {
    let roots = [
        ("rheo", repo().join("crates")),
        ("tmpagent", repo().join("tmpagent")),
    ];
    for (tree, root) in roots {
        if !root.exists() {
            println!("{tree}: absent");
            continue;
        }
        // `tmpagent` is a scratch corpus: a clean checkout carries a few
        // tracked fixtures, not the whole tree. The floor is measured on the
        // full corpus, so a partial tree is printed and not asserted.
        if tree == "tmpagent" && !root.join("daily-ts2-opt").exists() {
            println!("{tree}: partial corpus, floor not asserted");
            continue;
        }
        let facts = bodies(&root);
        let summary = summarize(&facts);
        assert!(summary.accepted > 0, "{tree}: no accepted bodies");
        assert!(
            !summary.operations.is_empty(),
            "{tree}: no canonical operation"
        );
        let non_operations: usize = summary.non_operations.values().sum();
        let unbuilt: usize = summary.unbuilt.values().sum();
        assert_eq!(
            summary.operation_count() + non_operations + unbuilt,
            summary.accepted,
            "{tree}: a body escaped the partition"
        );
        let floor = match tree {
            "rheo" => RHEO_FLOOR_BPS,
            "tmpagent" => TMPAGENT_FLOOR_BPS,
            _ => 0,
        };
        assert!(
            summary.coverage_bps() >= floor,
            "{tree}: coverage {} bps is below the floor {floor} bps",
            summary.coverage_bps()
        );
        println!(
            "{tree}\taccepted={}\toperations={}\tcoverage_bps={}\tquote={}\trestate={}\tsequence={}\tcontrol={}\tstate={}\tloop={}\tcompute={}\teffect={}\tunbuilt={}\treader_refused={}",
            summary.accepted,
            summary.operation_count(),
            summary.coverage_bps(),
            summary.non_operations.get("quote").copied().unwrap_or(0),
            summary.non_operations.get("restate").copied().unwrap_or(0),
            summary.non_operations.get("sequence").copied().unwrap_or(0),
            summary.non_operations.get("control").copied().unwrap_or(0),
            summary.non_operations.get("state").copied().unwrap_or(0),
            summary.non_operations.get("loop").copied().unwrap_or(0),
            summary.non_operations.get("compute").copied().unwrap_or(0),
            summary.non_operations.get("effect").copied().unwrap_or(0),
            unbuilt,
            summary.refused.values().sum::<usize>(),
        );
        let mut operations: Vec<_> = summary.operations.iter().collect();
        operations.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        println!(
            "{tree}\ttop_operations={:?}",
            operations.into_iter().take(6).collect::<Vec<_>>()
        );
        let mut unbuilt_reasons: Vec<_> = summary.unbuilt.iter().collect();
        unbuilt_reasons.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        println!(
            "{tree}\ttop_unbuilt={:?}",
            unbuilt_reasons.into_iter().take(4).collect::<Vec<_>>()
        );
    }
}
