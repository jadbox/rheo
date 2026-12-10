//! P11.3 prevalence: over `tmpagent/*`, how many crates hold a real selection
//! site (a duplicate group within one artifact, or a fusion site) versus the
//! accepted-body denominator.
use std::path::Path;

fn main() {
    let root = Path::new("tmpagent");
    let mut crates = 0usize;
    let mut bodies = 0usize;
    let mut with_site = 0usize;
    let mut sites = 0usize;
    let mut entries: Vec<_> = std::fs::read_dir(root)
        .expect("tmpagent")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    entries.sort();
    for dir in entries {
        crates += 1;
        let facts = rheo_rust::census::bodies(&dir);
        let accepted = facts.len();
        bodies += accepted;
        let mut groups = 0usize;
        for group in rheo_rust::census::duplicate_groups(&facts) {
            if group.members.len() > 1 {
                groups += 1;
            }
        }
        let summary = rheo_rust::census::summarize(&facts);
        let fusions = summary.fusion_count();
        let local = groups + fusions;
        if local > 0 {
            with_site += 1;
            sites += local;
        }
    }
    println!(
        "tmpagent: {crates} crates · {bodies} accepted bodies · {with_site} with a selection site · {sites} sites"
    );
}
