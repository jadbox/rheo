//! S4.1 first slice: manifests and normative prose in one Complex prove a
//! two-span architectural contradiction.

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
    let (plugin, manifest_line) = deps
        .iter()
        .find(|(name, _)| name == "plugin-lsp")
        .expect("the plugin-lsp dependency");
    let whitepaper = std::fs::read_to_string(root.join("docs/whitepaper.md")).expect("whitepaper");
    let (wp_line, sentence) = whitepaper
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains("does not build the LSP or bash clients"))
        .map(|(index, line)| (index + 1, line.trim()))
        .expect("the architectural invariant");
    assert!(sentence.contains("rheo-read"), "{sentence}");
    let claim = format!("docs/whitepaper.md:{wp_line}");
    let manifest_span = format!("crates/rheo-read/Cargo.toml:{manifest_line}");

    let mut program = ComplexProgram::new();
    program.add_depends_on("rheo-read", plugin, &manifest_span);
    program.add_no_link(&claim, "rheo-read", plugin);
    assert_eq!(
        program.arch_contradictions(),
        vec![(claim.clone(), "rheo-read".to_string(), plugin.clone())],
        "the prose line and the manifest span must prove the contradiction"
    );

    // The proof is the evaluation, not a scan: no facts, no answer.
    assert!(ComplexProgram::new().arch_contradictions().is_empty());
    // A declared no-link with no dependency is not a contradiction.
    let mut quiet = ComplexProgram::new();
    quiet.add_no_link(&claim, "rheo-reason", plugin);
    assert!(quiet.arch_contradictions().is_empty());
    // A dependency with no declared no-link is not a contradiction either:
    // both facts are load-bearing premises.
    let mut one_sided = ComplexProgram::new();
    one_sided.add_depends_on("rheo-read", plugin, &manifest_span);
    assert!(one_sided.arch_contradictions().is_empty());
}
