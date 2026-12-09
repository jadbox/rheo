//! S4.1 first slice: manifests and normative prose in one Complex prove a
//! two-span architectural contradiction.
//!
//! The real tree's `rheo-read -> plugin-lsp` dependency was cut (d0a9a0a8),
//! so on the shipped manifest the invariant **holds**: that is a hypothesis
//! naming the premise which would break it, never a contradiction. The law
//! itself is proven on that seeded premise.

use std::path::Path;

use rheo_reason::project_complex::{ComplexProgram, manifest_dependencies};

fn workspace() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_manifest_and_the_whitepaper_contradict_on_one_complex() {
    let root = workspace();
    let manifest = std::fs::read_to_string(root.join("crates/rheo-read/Cargo.toml"))
        .expect("manifest");
    let deps = manifest_dependencies(&manifest);
    let whitepaper = std::fs::read_to_string(root.join("docs/whitepaper.md")).expect("whitepaper");
    let (wp_line, sentence) = whitepaper
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains("does not build the LSP or bash clients"))
        .map(|(index, line)| (index + 1, line.trim()))
        .expect("the architectural invariant");
    assert!(sentence.contains("rheo-read"), "{sentence}");
    let claim = format!("docs/whitepaper.md:{wp_line}");

    // The shipped tree: the dependency is gone, so the no-link holds. A
    // satisfied invariant proves nothing and must stay silent.
    assert!(
        !deps.iter().any(|(name, _)| name == "plugin-lsp"),
        "rheo-read depends on plugin-lsp again: {deps:?}"
    );
    let mut shipped = ComplexProgram::new();
    shipped.add_no_link(&claim, "rheo-read", "plugin-lsp");
    assert!(
        shipped.arch_contradictions().is_empty(),
        "a satisfied invariant is not a contradiction"
    );

    // The law is the evaluation: the premise the prose forbids, stated, is a
    // two-span contradiction.
    let mut program = ComplexProgram::new();
    program.add_depends_on("rheo-read", "plugin-lsp", "crates/rheo-read/Cargo.toml:16");
    program.add_no_link(&claim, "rheo-read", "plugin-lsp");
    assert_eq!(
        program.arch_contradictions(),
        vec![(
            claim.clone(),
            "rheo-read".to_string(),
            "plugin-lsp".to_string()
        )],
        "the prose line and the manifest span must prove the contradiction"
    );

    // The proof is the evaluation, not a scan: no facts, no answer.
    assert!(ComplexProgram::new().arch_contradictions().is_empty());
    // A declared no-link with no dependency is not a contradiction.
    let mut quiet = ComplexProgram::new();
    quiet.add_no_link(&claim, "rheo-reason", "plugin-lsp");
    assert!(quiet.arch_contradictions().is_empty());
    // A dependency with no declared no-link is not a contradiction either:
    // both facts are load-bearing premises.
    let mut one_sided = ComplexProgram::new();
    one_sided.add_depends_on(
        "rheo-read",
        "plugin-lsp",
        "crates/rheo-read/Cargo.toml:16",
    );
    assert!(one_sided.arch_contradictions().is_empty());
}
