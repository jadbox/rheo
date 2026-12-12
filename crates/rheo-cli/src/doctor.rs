//! P2 8.2: `rheo doctor` checks the declared tools, lexicons, and sandbox.
//!
//! A required check fails the command; an optional one only warns. Every
//! failure carries a concrete next step, so a refusal is actionable. The
//! resolved policy and the gate command are printed, not implied.

use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ok,
    Warn,
    Fail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub status: Status,
    pub detail: String,
    pub next: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub checks: Vec<Check>,
}

impl Report {
    pub fn failed(&self) -> bool {
        self.checks.iter().any(|check| check.status == Status::Fail)
    }

    pub fn format(&self) -> String {
        let mut out = String::from("rheo doctor\n");
        for check in &self.checks {
            let label = match check.status {
                Status::Ok => "ok  ",
                Status::Warn => "warn",
                Status::Fail => "fail",
            };
            out.push_str(&format!("  {label}  {:<12} {}\n", check.name, check.detail));
            if let Some(next) = &check.next {
                out.push_str(&format!("              next: {next}\n"));
            }
        }
        out.push_str(
            "policy: sandbox=bwrap|none, write=preview-first, \
test command: RHEO_REQUIRE_INPUTS=1 cargo test --workspace\n",
        );
        if self.failed() {
            out.push_str("one or more required checks failed\n");
        }
        out
    }
}

/// The checks' inputs: a tool lookup and whether the lexicon is present. The
/// closure lets the test inject a missing tool without touching PATH.
pub struct Probe<'a> {
    pub has: &'a dyn Fn(&str) -> bool,
    pub lexicon: bool,
}

pub fn run(probe: &Probe<'_>) -> Report {
    let mut checks = Vec::new();
    checks.push(if probe.lexicon {
        Check {
            name: "lexicon",
            status: Status::Ok,
            detail: "WordNet 3.1 at training/lexicons/wordnet-3.1/dict".to_string(),
            next: None,
        }
    } else {
        Check {
            name: "lexicon",
            status: Status::Fail,
            detail: "WordNet 3.1 is missing".to_string(),
            next: Some(
                "run ./scripts/fetch-training.sh (WordNet 3.1 -> training/lexicons/wordnet-3.1/dict)"
                    .to_string(),
            ),
        }
    });
    for (tool, required, next) in [
        ("cargo", true, "install Rust: https://rustup.rs"),
        ("rustc", true, "install Rust: https://rustup.rs"),
        (
            "bwrap",
            false,
            "install bubblewrap (pacman -S bubblewrap) or pass --allow-unsandboxed",
        ),
        ("zimdump", false, "install zimdump for ZIM input (optional)"),
        (
            "kiwix-serve",
            false,
            "install kiwix-serve for ZIM input (optional)",
        ),
        (
            "obsidian",
            false,
            "install the Obsidian CLI for note append (optional)",
        ),
    ] {
        let present = (probe.has)(tool);
        checks.push(Check {
            name: tool,
            status: if present {
                Status::Ok
            } else if required {
                Status::Fail
            } else {
                Status::Warn
            },
            detail: if present {
                format!("{tool} is on PATH")
            } else {
                format!("{tool} is not on PATH")
            },
            next: if present {
                None
            } else {
                Some(next.to_string())
            },
        });
    }
    Report { checks }
}

/// A tool is on PATH when one of its directories holds an executable file.
pub(crate) fn on_path(tool: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|directory| {
                let candidate = directory.join(tool);
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

/// Run the workspace download script for the lexical resources. The script
/// owns the network; a missing script or a failed run is a named refusal.
pub(crate) fn fix_lexicon(root: &Path) -> Result<(), String> {
    let mut directory = Some(root);
    let mut script = None;
    while let Some(current) = directory {
        let candidate = current.join("scripts/fetch-training.sh");
        if candidate.is_file() {
            script = Some((current.to_path_buf(), candidate));
            break;
        }
        directory = current.parent();
    }
    let Some((workspace, script)) = script else {
        return Err(
            "doctor --fix: no scripts/fetch-training.sh; run it from the repository root"
                .to_string(),
        );
    };
    let status = std::process::Command::new("bash")
        .arg(&script)
        .current_dir(&workspace)
        .status()
        .map_err(|error| format!("doctor --fix: {}: {error}", script.display()))?;
    if !status.success() {
        return Err(format!(
            "doctor --fix: {} failed; see its output",
            script.display()
        ));
    }
    Ok(())
}

/// Whether the workspace lexicon is found at or above `root`.
pub(crate) fn find_lexicon(root: &Path) -> bool {
    let mut directory = Some(root);
    while let Some(current) = directory {
        if current.join("training/lexicons/wordnet-3.1/dict").is_dir() {
            return true;
        }
        directory = current.parent();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_complete_environment_has_no_failure() {
        let report = run(&Probe {
            has: &|_| true,
            lexicon: true,
        });
        assert!(!report.failed(), "{report:?}");
        assert!(report.format().contains("policy:"), "{report:?}");
    }

    #[test]
    fn a_missing_required_check_fails_with_a_next_step() {
        let report = run(&Probe {
            has: &|tool| tool != "cargo",
            lexicon: false,
        });
        assert!(report.failed());
        for check in report
            .checks
            .iter()
            .filter(|check| check.status == Status::Fail)
        {
            assert!(check.next.is_some(), "{check:?}");
        }
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "cargo" && check.status == Status::Fail)
        );
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "lexicon" && check.status == Status::Fail)
        );
        assert!(report.format().contains("next:"));
    }

    #[test]
    fn fix_lexicon_runs_the_workspace_script() {
        let dir = std::env::temp_dir().join(format!("rheo-doctor-fix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scripts")).expect("scripts");
        std::fs::write(
            dir.join("scripts/fetch-training.sh"),
            "#!/usr/bin/env bash\nset -e\ntouch \"$PWD/fetched\"\n",
        )
        .expect("script");
        fix_lexicon(&dir).expect("fix");
        assert!(dir.join("fetched").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_optional_tool_only_warns() {
        let report = run(&Probe {
            has: &|tool| tool != "bwrap",
            lexicon: true,
        });
        assert!(!report.failed(), "{report:?}");
        assert!(
            report
                .checks
                .iter()
                .any(|check| check.name == "bwrap" && check.status == Status::Warn)
        );
    }
}
