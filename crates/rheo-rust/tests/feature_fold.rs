//! The feature fold census: each crate is a feature; its supporting functions
//! are counted, and any body duplicated inside the feature is named. This is
//! the denominator the self-perfection claim needs beyond "no duplicate body in
//! the workspace": a feature with no internal duplicate and no cross-file copy
//! is canonical *for that feature*.
//!
//! Read-only. Run with `--nocapture` to see the table.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rheo_rust::census::bodies;

fn crate_of(file: &Path) -> String {
    let text = file.to_string_lossy();
    text.split("/crates/")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("(outside)")
        .to_string()
}

#[test]
fn the_feature_fold_census() {
    let root = Path::new("../../crates");
    let all = bodies(root);
    assert!(!all.is_empty(), "the census read the workspace");

    let mut features: BTreeMap<String, Vec<&rheo_rust::census::BodyFact>> = BTreeMap::new();
    for body in &all {
        features.entry(crate_of(&body.file)).or_default().push(body);
    }

    let mut total_bodies = 0usize;
    let mut total_ops = 0usize;
    let mut total_dup_groups = 0usize;
    let mut total_dup_members = 0usize;
    for (feature, members) in &features {
        let files: BTreeSet<&Path> = members.iter().map(|body| body.file.as_path()).collect();
        let operations = members.iter().filter(|body| body.key.is_some()).count();
        // A body is a duplicate candidate when its typed identity (key, return,
        // owner) is shared with another body in the same feature.
        let mut groups: BTreeMap<(&str, &str, &str), Vec<&str>> = BTreeMap::new();
        for body in members {
            let Some(key) = body.key.as_deref() else {
                continue;
            };
            let identity = (
                key,
                body.ret.as_deref().unwrap_or(""),
                body.owner.as_deref().unwrap_or(""),
            );
            groups.entry(identity).or_default().push(body.name.as_str());
        }
        let duplicates: Vec<(&(&str, &str, &str), &Vec<&str>)> = groups
            .iter()
            .filter(|(_, names)| names.len() > 1)
            .collect();
        let dup_groups = duplicates.len();
        let dup_members: usize = duplicates.iter().map(|(_, names)| names.len()).sum();
        eprintln!(
            "FEATURE {feature} files={} bodies={} ops={} distinct={} dup_groups={dup_groups} dup_members={dup_members}",
            files.len(),
            members.len(),
            operations,
            groups.len(),
        );
        for ((key, ret, owner), names) in &duplicates {
            let short: String = key.chars().take(48).collect();
            eprintln!(
                "  dup {feature}: {names:?} [ret={ret} owner={owner}] key={short}"
            );
        }
        total_bodies += members.len();
        total_ops += operations;
        total_dup_groups += dup_groups;
        total_dup_members += dup_members;
    }
    eprintln!(
        "FEATURE-TOTAL features={} bodies={total_bodies} ops={total_ops} dup_groups={total_dup_groups} dup_members={total_dup_members}",
        features.len()
    );
    assert_eq!(total_bodies, all.len(), "every body belongs to one feature");
}
