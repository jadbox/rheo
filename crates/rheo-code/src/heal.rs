//! Existing-project heal: a targeted `Update` row with a red-before gate.
//!
//! Heal is not optimize: it never emits `Delete`, and it updates only the
//! named function or file. The current tree must fail the oracle before the
//! write (an assert-red or a compile-red); the same oracle must pass after the
//! write. `ChangeSet::apply` writes the row and restores it on any failure.

use crate::feature_spec::FeatureSpec;
use crate::generator::run_oracle;
use crate::proposal::{
    Accept, Applied, Change, ChangeSet, Citation, FileChange, Kind, Oracle, ProposalBasis,
};
use crate::transform::Refusal;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The kind of red the current tree produced before the write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedWitness {
    Assert,
    Compile,
}

impl RedWitness {
    pub fn label(self) -> &'static str {
        match self {
            Self::Assert => "assert",
            Self::Compile => "compile",
        }
    }

    /// A compile-only witness is a new surface, not a regression of an
    /// existing body.
    pub fn is_new_surface(self) -> bool {
        matches!(self, Self::Compile)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealApplied {
    pub applied: Applied,
    pub witness: RedWitness,
}

/// Apply one targeted update after proving the current tree is red.
pub fn apply_heal(root: &Path, change: &Change) -> Result<HealApplied, Refusal> {
    if change.kind != Kind::Update {
        return Err(Refusal::new(
            "heal_kind",
            "heal applies Update rows only; Generate is the codegen path and Delete is optimize"
                .to_string(),
        ));
    }
    if change.files.is_empty() {
        return Err(Refusal::new(
            "no_edits",
            "the heal row has no file edit".to_string(),
        ));
    }
    for file in &change.files {
        if let (Some(before), Some(after)) = (&file.before, &file.after) {
            let removed: Vec<String> = test_names(before)
                .difference(&test_names(after))
                .cloned()
                .collect();
            if !removed.is_empty() {
                return Err(Refusal::new(
                    "removed_test",
                    format!(
                        "{}: heal would remove test(s): {}",
                        file.path.display(),
                        removed.join(", ")
                    ),
                ));
            }
        }
    }
    let red = match run_oracle(root, change) {
        Ok(()) => {
            return Err(Refusal::new(
                "red_before",
                "the oracle is green on the current tree; the update has no witness".to_string(),
            ));
        }
        Err(reason) => reason,
    };
    let witness = if red.contains("could not compile")
        || red.contains("error[E")
        || red.contains("error: expected")
        || red.contains("error: cannot find")
    {
        RedWitness::Compile
    } else {
        RedWitness::Assert
    };
    let applied = ChangeSet::new(vec![change.clone()]).apply(
        root,
        &Accept::All,
        &BTreeSet::new(),
        |change| run_oracle(root, change),
    )?;
    Ok(HealApplied { applied, witness })
}

/// The names of test functions in a Rust source, for the no-test-removal gate.
fn test_names(source: &str) -> std::collections::BTreeSet<String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut names = std::collections::BTreeSet::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !trimmed.starts_with("#[") || !trimmed.ends_with("test]") {
            continue;
        }
        for next in &lines[index + 1..] {
            let next = next.trim();
            if next.starts_with('#') {
                continue;
            }
            if let Some(after) = next.split_once("fn ").map(|(_, rest)| rest) {
                let name: String = after
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect();
                if !name.is_empty() {
                    names.insert(name);
                }
            }
            break;
        }
    }
    names
}

/// Build an update that replaces exactly one Rust function's item. The rest of
/// the file is copied unchanged; the oracle is the caller's test command.
pub fn update_function(
    root: &Path,
    feature: &FeatureSpec,
    file: &str,
    name: &str,
    replacement: &str,
    oracle: Oracle,
) -> Result<Change, String> {
    let path = root.join(file);
    let source =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let slice = rheo_reason::code_source::function_item(&source, name)
        .ok_or_else(|| format!("{file}: `{name}` is not a function"))?;
    if !replacement.contains(&format!("fn {name}")) {
        return Err(format!("the replacement does not define `{name}`"));
    }
    let at = source
        .find(slice)
        .ok_or_else(|| format!("{file}: the function slice is not unique"))?;
    let suffix = &source[at + slice.len()..];
    let mut after = String::with_capacity(source.len() + replacement.len());
    after.push_str(&source[..at]);
    after.push_str(replacement.trim_end_matches('\n'));
    if !suffix.starts_with('\n') {
        after.push('\n');
    }
    after.push_str(suffix);
    let line = source[..at].lines().count() + 1;
    Ok(update_file_change(
        feature, file, &source, &after, line, name, oracle,
    ))
}

/// Build an update for a whole file. Unrelated files remain untouched; this is
/// the only path that can add a new function and its test in one edit.
pub fn update_file(
    root: &Path,
    feature: &FeatureSpec,
    file: &str,
    after: &str,
    oracle: Oracle,
) -> Result<Change, String> {
    let path = root.join(file);
    let before =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    if before == after {
        return Err(format!("{file} is unchanged"));
    }
    Ok(update_file_change(
        feature, file, &before, after, 1, file, oracle,
    ))
}

fn update_file_change(
    feature: &FeatureSpec,
    file: &str,
    before: &str,
    after: &str,
    line: usize,
    label: &str,
    oracle: Oracle,
) -> Change {
    Change::new(
        Kind::Update,
        feature.span.clone(),
        Citation::new(file, line, label.to_string()),
        format!("update {label}"),
        ProposalBasis::Inferred,
        Default::default(),
        oracle,
    )
    .with_files(vec![FileChange {
        path: PathBuf::from(file),
        before: Some(before.to_string()),
        after: Some(after.to_string()),
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_spec::parse_document;

    fn feature(claim: &str) -> FeatureSpec {
        parse_document(
            "docs/features.md",
            &format!(
                "Feature: {claim}\nInputs: the current value\nOutputs: the corrected value\nAcceptance: `{claim}` returns the corrected value\n"
            ),
        )
        .remove(0)
    }

    fn scratch(tag: &str, source: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-heal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).expect("scratch");
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"heal_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        fs::write(dir.join("src/lib.rs"), source).expect("lib");
        dir
    }

    #[test]
    fn a_red_function_is_healed_and_unrelated_code_survives() {
        let source = "pub fn broken() -> i32 {\n    1\n}\n\npub fn untouched() -> i32 {\n    7\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn broken_is_two() {\n        assert_eq!(broken(), 2);\n    }\n}\n";
        let root = scratch("assert", source);
        let change = update_function(
            &root,
            &feature("broken"),
            "src/lib.rs",
            "broken",
            "pub fn broken() -> i32 {\n    2\n}\n",
            Oracle::Command("cargo test --quiet".to_string()),
        )
        .expect("change");
        assert!(
            change
                .before_hashes
                .values()
                .all(std::option::Option::is_some)
        );
        let healed = apply_heal(&root, &change).expect("heal");
        assert_eq!(healed.witness, RedWitness::Assert);
        assert!(!healed.witness.is_new_surface());
        let text = fs::read_to_string(root.join("src/lib.rs")).expect("lib");
        assert!(
            text.contains("pub fn broken() -> i32 {\n    2\n}"),
            "{text}"
        );
        assert!(
            text.contains("pub fn untouched() -> i32 {\n    7\n}"),
            "{text}"
        );
        assert!(text.contains("fn broken_is_two"), "{text}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_green_preview_refuses_without_writing() {
        let source = "pub fn broken() -> i32 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn broken_is_two() {\n        assert_eq!(broken(), 2);\n    }\n}\n";
        let root = scratch("green", source);
        let change = update_function(
            &root,
            &feature("broken"),
            "src/lib.rs",
            "broken",
            "pub fn broken() -> i32 {\n    3\n}\n",
            Oracle::Command("cargo test --quiet".to_string()),
        )
        .expect("change");
        let error = apply_heal(&root, &change).expect_err("no red");
        assert_eq!(error.code, "red_before", "{error:?}");
        assert_eq!(
            fs::read_to_string(root.join("src/lib.rs")).expect("lib"),
            source
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_compile_red_is_named_and_healed() {
        let source = "pub fn existing() -> i32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn new_fn_is_one() {\n        assert_eq!(new_fn(), 1);\n    }\n}\n";
        let root = scratch("compile", source);
        let after = "pub fn existing() -> i32 {\n    1\n}\n\npub fn new_fn() -> i32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn new_fn_is_one() {\n        assert_eq!(new_fn(), 1);\n    }\n}\n";
        let change = update_file(
            &root,
            &feature("new_fn"),
            "src/lib.rs",
            after,
            Oracle::Command("cargo test --quiet".to_string()),
        )
        .expect("change");
        let healed = apply_heal(&root, &change).expect("heal");
        assert_eq!(healed.witness, RedWitness::Compile);
        assert!(healed.witness.is_new_surface());
        assert!(
            fs::read_to_string(root.join("src/lib.rs"))
                .expect("lib")
                .contains("pub fn new_fn() -> i32")
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_heal_that_drops_an_existing_test_is_refused() {
        let source = "pub fn broken() -> i32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn broken_is_two() {\n        assert_eq!(broken(), 2);\n    }\n}\n";
        let root = scratch("remove-test", source);
        let after = "pub fn broken() -> i32 {\n    2\n}\n";
        let change = update_file(
            &root,
            &feature("broken"),
            "src/lib.rs",
            after,
            Oracle::Command("cargo test --quiet".to_string()),
        )
        .expect("change");
        let error = apply_heal(&root, &change).expect_err("removed test");
        assert_eq!(error.code, "removed_test", "{error:?}");
        assert_eq!(
            fs::read_to_string(root.join("src/lib.rs")).expect("lib"),
            source
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_delete_row_is_not_heal() {
        let feature = feature("broken");
        let change = Change::new(
            Kind::Delete,
            feature.span.clone(),
            Citation::new("src/lib.rs", 1, "broken"),
            "delete".to_string(),
            ProposalBasis::Inferred,
            Default::default(),
            Oracle::Command("cargo test --quiet".to_string()),
        );
        let error = apply_heal(Path::new("."), &change).expect_err("delete");
        assert_eq!(error.code, "heal_kind", "{error:?}");
    }
}
