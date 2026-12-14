//! The deterministic codegen adapter: one `FeatureSpec` → one additive
//! `Change` set.
//!
//! The first backend is the existing typed program plan and assembler. It
//! selects a family from the plan's components, never from a game name, and
//! refuses by name when a component or the grid is absent. It never emits
//! `Delete`; every file is a `Generate` with no before image and a suite
//! oracle. A feature with no backend is a named gap, not a template guess.

use crate::assemble::{GeneratedProgram, assemble};
use crate::feature_spec::{FeatureSpec, FeatureStatus};
use crate::proposal::{Change, Citation, FileChange, Kind, Oracle, ProposalBasis};
use rheo_reason::program_plan::plan_program;
use std::path::PathBuf;

/// One feature's deterministic generation result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generation {
    pub feature_id: String,
    pub changes: Vec<Change>,
    /// Parts the assembler proved or declared, for the receipt.
    pub derived: Vec<String>,
    pub templated: Vec<String>,
    /// Why no code was proposed; `None` for a ready generation.
    pub gap: Option<String>,
}

impl Generation {
    pub fn ready(&self) -> bool {
        self.gap.is_none() && !self.changes.is_empty()
    }
}

/// Map one defined feature to existing deterministic backends.
///
/// The feature claim is the program sentence the plan reads; inputs, outputs,
/// and acceptance are the requirement's citation, not additional grammar. A
/// claim the plan cannot read, or a component the assembler cannot discharge,
/// is a gap.
pub fn generate_feature(feature: &FeatureSpec) -> Generation {
    if feature.status != FeatureStatus::Defined {
        return gap(
            feature,
            format!("feature is {}", feature.status.label()),
        );
    }
    let request = feature.claim.trim();
    if request.is_empty() {
        return gap(feature, "feature claim is empty".to_string());
    }
    let plan = match plan_program(request) {
        Ok(plan) => plan,
        Err(reason) => return gap(feature, reason),
    };
    let program = match assemble(&plan, request) {
        Ok(program) => program,
        Err(reason) => return gap(feature, reason),
    };
    changes_from_program(feature, &program, &plan.name)
}

fn changes_from_program(
    feature: &FeatureSpec,
    program: &GeneratedProgram,
    plan_name: &str,
) -> Generation {
    if program.files.is_empty() {
        return gap(feature, "the assembler returned no files".to_string());
    }
    let files: Vec<FileChange> = program
        .files
        .iter()
        .map(|(path, source)| FileChange {
            path: PathBuf::from(path),
            before: None,
            after: Some(source.clone()),
        })
        .collect();
    let first = &files[0].path;
    let diff = files
        .iter()
        .map(|file| format!("new file {}", file.path.display()))
        .collect::<Vec<_>>()
        .join("\n");
    let oracle = oracle_for(&files);
    let change = Change::new(
        Kind::Generate,
        feature.span.clone(),
        Citation::new(
            first.clone(),
            0,
            format!("generated `{plan_name}` program"),
        ),
        diff,
        ProposalBasis::Inferred,
        Default::default(),
        oracle,
    )
    .with_files(files);
    Generation {
        feature_id: feature.id.clone(),
        changes: vec![change],
        derived: program.derived.clone(),
        templated: program.templated.clone(),
        gap: None,
    }
}

fn gap(feature: &FeatureSpec, reason: impl Into<String>) -> Generation {
    Generation {
        feature_id: feature.id.clone(),
        changes: Vec::new(),
        derived: Vec::new(),
        templated: Vec::new(),
        gap: Some(reason.into()),
    }
}

fn has_file(files: &[FileChange], name: &str) -> bool {
    files
        .iter()
        .any(|file| file.path.to_str() == Some(name))
}

fn oracle_for(files: &[FileChange]) -> Oracle {
    if has_file(files, "Cargo.toml") {
        return Oracle::Command("cargo test --quiet".to_string());
    }
    if has_file(files, "package.json") {
        return Oracle::Command("node --test".to_string());
    }
    Oracle::Refused(
        "the generated files declare no test command; a generation needs an oracle".to_string(),
    )
}

/// A sequence of features: every row gets a result, including a gap.
pub fn generate_features(features: &[FeatureSpec]) -> Vec<Generation> {
    features.iter().map(generate_feature).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_spec::parse_document;

    fn feature(claim: &str) -> FeatureSpec {
        parse_document(
            "docs/features.md",
            &format!(
                "Feature: {claim}\nInputs: the game state\nOutputs: the next state\nAcceptance: the game advances\n"
            ),
        )
        .remove(0)
    }

    #[test]
    fn a_maze_feature_generates_one_additive_change() {
        let feature = feature(
            "a 20x20 maze with ghosts, pellets, walls, score, and arrows",
        );
        let generation = generate_feature(&feature);
        assert!(generation.ready(), "{generation:?}");
        assert_eq!(generation.changes.len(), 1);
        let change = &generation.changes[0];
        assert_eq!(change.kind, Kind::Generate);
        assert_eq!(change.spec, feature.span);
        assert!(change.files.iter().all(|file| file.before.is_none()));
        assert!(has_file(&change.files, "Cargo.toml"));
        assert!(has_file(&change.files, "src/main.rs"));
        assert!(matches!(change.oracle, Oracle::Command(ref command) if command == "cargo test --quiet"));
        assert!(!generation.derived.is_empty());
        assert!(!generation.templated.is_empty());
    }

    #[test]
    fn a_missing_backend_is_a_named_gap() {
        let feature = feature("a 20x20 breakout with a paddle, a ball, bricks, and score");
        let generation = generate_feature(&feature);
        assert!(!generation.ready());
        assert!(generation.changes.is_empty());
        assert!(generation.gap.as_deref().is_some_and(|gap| gap.contains("motion")));
    }

    #[test]
    fn an_ambiguous_feature_is_not_generated() {
        let feature = parse_document(
            "doc.md",
            "Feature: score\nInputs: pellet\nOutputs: points\n",
        )
        .remove(0);
        let generation = generate_feature(&feature);
        assert!(!generation.ready());
        assert!(generation.gap.as_deref().is_some_and(|gap| gap.contains("ambiguous")));
    }

    #[test]
    fn generation_never_emits_delete() {
        let feature = feature("a 20x20 maze with ghosts, pellets, walls, score, and arrows");
        let generation = generate_feature(&feature);
        assert!(generation
            .changes
            .iter()
            .all(|change| change.kind != Kind::Delete));
    }
}
