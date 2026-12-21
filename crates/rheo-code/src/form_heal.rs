//! Form-level updates to an existing generated game.
//!
//! A form update regenerates the program from the original request plus one
//! form-level change (sprite manifest, mode window, release interval, or
//! collision resource), then applies it through the existing red-before /
//! green-after heal gate. No hand edits are required.

use crate::assemble::assemble;
use crate::feature_spec::FeatureSpec;
use crate::form_contract::{self, FormContractLine};
use crate::heal::{RedWitness, apply_heal, update_file};
use crate::proposal::Oracle;
use crate::transform::Refusal;
use rheo_reason::learned::LearnedContext;
use rheo_reason::program_plan::plan_program_with_learned;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormUpdate {
    /// Replace presentation art through a new asset manifest.
    Sprite { manifest: String },
    /// Change the timed mode window duration.
    Mode { window_ticks: u32 },
    /// Change the adversary release interval.
    Release { interval: u32 },
    /// Change the collision resource/life pool.
    Collision { lives: u32 },
}

impl FormUpdate {
    pub fn label(&self) -> String {
        match self {
            Self::Sprite { manifest } => format!("sprite assets: {manifest}"),
            Self::Mode { window_ticks } => format!("mode window={window_ticks}"),
            Self::Release { interval } => format!("release interval={interval}"),
            Self::Collision { lives } => format!("collision lives={lives}"),
        }
    }

    pub fn marker(&self) -> String {
        match self {
            Self::Sprite { manifest } => format!("Presentation assets manifest: {manifest}"),
            Self::Mode { window_ticks } => {
                format!("const WINDOW_TICKS: u32 = {window_ticks};")
            }
            Self::Release { interval } => {
                format!("const RELEASE_INTERVAL: u32 = {interval};")
            }
            Self::Collision { lives } => format!("const START_LIVES: u32 = {lives};"),
        }
    }

    pub fn apply_to_request(&self, request: &str) -> String {
        match self {
            Self::Sprite { manifest } => {
                let request = set_directive(request, "graphics:", "vector-svg");
                set_directive(&request, "assets:", manifest)
            }
            Self::Mode { window_ticks } => set_config(request, "window", &window_ticks.to_string()),
            Self::Release { interval } => set_config(request, "release", &interval.to_string()),
            Self::Collision { lives } => set_config(request, "lives", &lives.to_string()),
        }
    }
}

/// Backend boundary for a form-level update: document/style backends can
/// implement the same trait and go through `heal_form_with` without copying the
/// red-before/green-after update loop.
pub trait FormUpdateOracle {
    fn label(&self) -> String;
    fn marker(&self) -> String;
    fn apply_to_request(&self, request: &str) -> String;
    fn render_update(
        &self,
        updated_request: &str,
        learned: &LearnedContext,
    ) -> Result<(String, Vec<FormContractLine>), String>;
}

impl FormUpdateOracle for FormUpdate {
    fn label(&self) -> String {
        FormUpdate::label(self)
    }

    fn marker(&self) -> String {
        FormUpdate::marker(self)
    }

    fn apply_to_request(&self, request: &str) -> String {
        FormUpdate::apply_to_request(self, request)
    }

    fn render_update(
        &self,
        updated_request: &str,
        learned: &LearnedContext,
    ) -> Result<(String, Vec<FormContractLine>), String> {
        let plan = plan_program_with_learned(updated_request, learned)
            .map_err(|reason| format!("form update plan: {reason}"))?;
        let program = assemble(&plan, updated_request)
            .map_err(|reason| format!("form update assemble: {reason}"))?;
        let after = program
            .file("src/main.rs")
            .ok_or_else(|| "updated program has no src/main.rs".to_string())?
            .to_string();
        let contract = form_contract::explain_program(&plan, &after)?;
        Ok((after, contract))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormHealReceipt {
    pub update: String,
    pub red_witness: RedWitness,
    pub oracle: String,
    pub changed_file: String,
    pub contract_lines: Vec<FormContractLine>,
}

/// Heal an existing generated artifact with a form-level update through the
/// shared red-before/green-after loop.
pub fn heal_form(
    root: &Path,
    update: &FormUpdate,
    learned: &LearnedContext,
) -> Result<FormHealReceipt, Refusal> {
    heal_form_with(root, update, learned)
}

pub fn heal_form_with<O: FormUpdateOracle>(
    root: &Path,
    update: &O,
    learned: &LearnedContext,
) -> Result<FormHealReceipt, Refusal> {
    let path = root.join("src/main.rs");
    let before = fs::read_to_string(&path)
        .map_err(|error| Refusal::new("form_update", format!("{}: {error}", path.display())))?;
    let request = before
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("//! Generated by rheo from: "))
        .ok_or_else(|| {
            Refusal::new(
                "form_update",
                "existing source has no generated request provenance header".to_string(),
            )
        })?
        .to_string();
    let updated_request = update.apply_to_request(&request);
    let (after, contract_lines) = update
        .render_update(&updated_request, learned)
        .map_err(|reason| Refusal::new("form_plan", reason))?;
    if semantic_body(&after) == semantic_body(&before) {
        return Err(Refusal::new(
            "form_unchanged",
            format!(
                "form update `{}` did not change src/main.rs",
                update.label()
            ),
        ));
    }
    let marker = update.marker();
    let oracle = format!(
        "cargo test --quiet && grep -F -- '{}' src/main.rs >/dev/null",
        shell_quote(&marker)
    );
    let feature = FeatureSpec::defined(
        "<form-update>",
        1,
        &update.label(),
        Vec::new(),
        Vec::new(),
        vec![format!("`{}` is present and tests pass", update.label())],
    );
    let change = update_file(
        root,
        &feature,
        "src/main.rs",
        &after,
        Oracle::Command(oracle.clone()),
    )
    .map_err(|reason| Refusal::new("form_change", reason))?;
    let healed = apply_heal(root, &change)?;
    let written = fs::read_to_string(&path)
        .map_err(|error| Refusal::new("form_update", format!("{}: {error}", path.display())))?;
    if written != after {
        return Err(Refusal::new(
            "form_reread",
            "healed source does not match the regenerated form output".to_string(),
        ));
    }
    Ok(FormHealReceipt {
        update: update.label(),
        red_witness: healed.witness,
        oracle,
        changed_file: "src/main.rs".to_string(),
        contract_lines,
    })
}

fn semantic_body(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//! Generated by rheo from:"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn set_config(request: &str, key: &str, value: &str) -> String {
    let mut tokens: Vec<String> = request
        .split_whitespace()
        .filter(|token| {
            let token = token.trim_end_matches([',', ';', '.']);
            !token.starts_with(&format!("{key}=")) && !token.starts_with(&format!("{key}:"))
        })
        .map(str::to_string)
        .collect();
    tokens.push(format!("{key}={value}"));
    tokens.join(" ")
}

fn set_directive(request: &str, key: &str, value: &str) -> String {
    let lower = request.to_lowercase();
    if let Some(start) = lower.find(key) {
        let after = start + key.len();
        let line_end = lower[after..]
            .find('\n')
            .map(|offset| after + offset)
            .unwrap_or(request.len());
        let mut end = line_end;
        for other in rheo_reason::directives::KEYS {
            if other == key {
                continue;
            }
            if let Some(offset) = lower[after..line_end].find(other) {
                end = end.min(after + offset);
            }
        }
        let replacement = format!("{key} {value}");
        let mut out = String::new();
        out.push_str(request[..start].trim_end());
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&replacement);
        let tail = request[end..].trim();
        if !tail.is_empty() {
            out.push(' ');
            out.push_str(tail);
        }
        out
    } else {
        format!("{} {key} {value}", request.trim_end())
    }
}

fn shell_quote(value: &str) -> String {
    value.replace('\'', "'\\''")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch(tag: &str, request: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!(
            "rheo-form-heal-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        let plan = plan_program_with_learned(request, &LearnedContext::default()).expect("plan");
        let program = assemble(&plan, request).expect("assemble");
        for (path, body) in &program.files {
            let target = root.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, body).unwrap();
        }
        root
    }

    #[test]
    fn form_updates_heal_generated_games_with_red_green_witness() {
        let request =
            "a 20x20 maze with power pellets, ghosts, lives, release waves, score, arrow keys";
        let manifest = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../rheo-reason/tests/fixtures/vector/manifest.json"
        )
        .to_string();
        let cases = [
            (
                "mode",
                FormUpdate::Mode { window_ticks: 12 },
                "const WINDOW_TICKS: u32 = 12;",
            ),
            (
                "release",
                FormUpdate::Release { interval: 4 },
                "const RELEASE_INTERVAL: u32 = 4;",
            ),
            (
                "collision",
                FormUpdate::Collision { lives: 5 },
                "const START_LIVES: u32 = 5;",
            ),
            (
                "sprite",
                FormUpdate::Sprite {
                    manifest: manifest.clone(),
                },
                "Presentation assets manifest:",
            ),
        ];
        for (tag, update, expected) in cases {
            let root = scratch(tag, request);
            let receipt = heal_form(&root, &update, &LearnedContext::default())
                .unwrap_or_else(|reason| panic!("{tag}: {reason:?}"));
            assert_eq!(receipt.red_witness, RedWitness::Assert, "{tag}");
            assert_eq!(receipt.changed_file, "src/main.rs", "{tag}");
            assert!(!receipt.contract_lines.is_empty(), "{tag}");
            let source = fs::read_to_string(root.join("src/main.rs")).expect("source");
            assert!(source.contains(expected), "{tag}: missing `{expected}`");
            let status = std::process::Command::new("cargo")
                .args(["test", "--quiet"])
                .current_dir(&root)
                .env("CARGO_TARGET_DIR", root.join("target"))
                .status()
                .expect("cargo test");
            assert!(status.success(), "{tag}: healed tree did not stay green");
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn an_unchanged_form_update_refuses_without_a_write() {
        let request =
            "a 20x20 maze with power pellets, ghosts, lives, release waves, score, arrow keys";
        let root = scratch("unchanged", request);
        let before = fs::read_to_string(root.join("src/main.rs")).unwrap();
        let reason = heal_form(
            &root,
            &FormUpdate::Mode { window_ticks: 24 },
            &LearnedContext::default(),
        )
        .expect_err("unchanged");
        assert_eq!(reason.code, "form_unchanged", "{reason:?}");
        assert_eq!(
            fs::read_to_string(root.join("src/main.rs")).unwrap(),
            before
        );
        let _ = fs::remove_dir_all(&root);
    }

    struct StyleOracle;
    impl FormUpdateOracle for StyleOracle {
        fn label(&self) -> String {
            "style: compact".to_string()
        }
        fn marker(&self) -> String {
            "//! style: compact".to_string()
        }
        fn apply_to_request(&self, request: &str) -> String {
            request.to_string()
        }
        fn render_update(
            &self,
            updated_request: &str,
            _learned: &LearnedContext,
        ) -> Result<(String, Vec<FormContractLine>), String> {
            Ok((
                format!(
                    "//! Generated by rheo from: {updated_request}\n//! style: compact\nfn main() {{\n    println!(\"ok\");\n}}\n"
                ),
                Vec::new(),
            ))
        }
    }

    #[test]
    fn a_style_oracle_uses_the_shared_form_heal_loop() {
        let root = std::env::temp_dir().join(format!(
            "rheo-style-heal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"style_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .unwrap();
        fs::write(
            root.join("src/main.rs"),
            "//! Generated by rheo from: original\nfn main() {\n    println!(\"ok\");\n}\n",
        )
        .unwrap();
        let receipt =
            heal_form_with(&root, &StyleOracle, &LearnedContext::default()).expect("style heal");
        assert_eq!(receipt.red_witness, RedWitness::Assert);
        assert!(
            fs::read_to_string(root.join("src/main.rs"))
                .unwrap()
                .contains("//! style: compact")
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn form_update_requests_edit_target_tokens_only() {
        let update = FormUpdate::Release { interval: 4 };
        assert_eq!(
            update.apply_to_request("a 20x20 maze release=16 window=24"),
            "a 20x20 maze window=24 release=4"
        );
        let sprite = FormUpdate::Sprite {
            manifest: "/tmp/a.json".to_string(),
        };
        let request =
            sprite.apply_to_request("a 20x20 maze graphics: terminal assets: /tmp/old.json");
        assert!(request.contains("graphics: vector-svg"), "{request}");
        assert!(request.contains("assets: /tmp/a.json"), "{request}");
        assert!(!request.contains("old.json"), "{request}");
    }
}
