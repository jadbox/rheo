//! Optimize's dead-code cut executor: one ledger, versioned-only deletion,
//! undo snapshot, and the crate oracle.

use plugin_lsp::dead_code::{DeadCodeLedger, DeadCut, DeadFileCandidate, DeadFunctionCandidate};
use crate::plan::versioned_clean;
use rheo_code::proposal::{Change, Citation, FileChange, Kind, Oracle, ProposalBasis};
use rheo_reason::code_source::function_item;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Default)]
pub(crate) struct DeadCutOutcome {
    pub applied_functions: Vec<String>,
    pub applied_files: Vec<String>,
    pub refused: Vec<String>,
    pub undo_session: Option<String>,
}

pub(crate) fn analyze(root: &Path) -> DeadCodeLedger {
    plugin_lsp::dead_code::analyze_dead_code(root, true, None)
}

pub(crate) fn render_ledger(ledger: &DeadCodeLedger) -> String {
    let mut out = String::new();
    out.push_str(&format!("{}\n", ledger.summary()));
    for item in &ledger.functions {
        let witness = match &item.cut {
            DeadCut::Removable => format!(
                "removable: compiler dead_code + 0 LSP references + name_scan {}",
                item.name_scan
            ),
            DeadCut::ReportOnly(reason) => format!("report-only: {reason}"),
        };
        out.push_str(&format!(
            "  function {}:{}-{} `{}` [{}] references={} compiler={}\n",
            item.file.display(),
            item.line,
            item.end_line,
            item.name,
            witness,
            item.references,
            item.compiler_dead
        ));
    }
    for file in &ledger.files {
        let witness = match &file.cut {
            DeadCut::Removable => {
                "removable: all items removable + private unreferenced mod".to_string()
            }
            DeadCut::ReportOnly(reason) => format!("report-only: {reason}"),
        };
        let module = file
            .module_file
            .as_ref()
            .map(|path| {
                format!(
                    "{}:{}",
                    path.display(),
                    file.module_line.unwrap_or_default()
                )
            })
            .unwrap_or_else(|| "?".to_string());
        out.push_str(&format!(
            "  file {} `{}` [{}] functions={} mod={}\n",
            file.file.display(),
            file.module_name,
            witness,
            file.functions.len(),
            module
        ));
    }
    for note in &ledger.notes {
        out.push_str(&format!("  note: {note}\n"));
    }
    out
}

fn relative_safe(root: &Path, relative: &Path) -> bool {
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return false;
    }
    let absolute = root.join(relative);
    absolute
        .canonicalize()
        .is_ok_and(|path| path.starts_with(root))
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (index, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(index + 1);
        }
    }
    starts
}

fn span_for_lines(
    text: &str,
    starts: &[usize],
    line: u32,
    end_line: u32,
) -> Option<(usize, usize)> {
    let line = line.checked_sub(1)? as usize;
    let start = *starts.get(line)?;
    let end = starts.get(end_line as usize).copied().unwrap_or(text.len());
    (start <= end && end <= text.len()).then_some((start, end))
}

fn function_range(
    text: &str,
    starts: &[usize],
    item: &DeadFunctionCandidate,
) -> Option<(usize, usize)> {
    let (start, end) = span_for_lines(text, starts, item.line, item.end_line)?;
    let slice = &text[start..end];
    let expected = function_item(text, &item.name)?;
    let trimmed = slice.trim_end_matches(['\r', '\n']);
    let expected = expected.trim();
    if trimmed.trim() == expected {
        Some((start, end))
    } else {
        // Item slices may start after leading whitespace on the first line.
        (trimmed.trim_start() == expected).then_some((start, end))
    }
}

fn mod_range(text: &str, starts: &[usize], file: &DeadFileCandidate) -> Option<(usize, usize)> {
    let line = file.module_line?;
    let line_start = *starts.get(line.checked_sub(1)? as usize)?;
    let line_end = starts.get(line as usize).copied().unwrap_or(text.len());
    let slice = &text[line_start..line_end];
    let normalized = slice
        .trim()
        .trim_end_matches(';')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let expected = format!("mod {}", file.module_name);
    (normalized == expected).then_some((line_start, line_end))
}

fn apply_ranges(text: &str, ranges: &[(usize, usize)]) -> Option<String> {
    let mut sorted = ranges.to_vec();
    sorted.sort_unstable();
    for window in sorted.windows(2) {
        if window[0].1 > window[1].0 {
            return None;
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for (start, end) in sorted {
        if start < cursor || end > text.len() {
            return None;
        }
        out.push_str(&text[cursor..start]);
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    Some(out)
}

fn verify_crate(root: &Path) -> Result<(), String> {
    if !root.join("Cargo.toml").is_file() {
        return Ok(());
    }
    let output = Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(root)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .map_err(|error| format!("cargo test: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let tail = String::from_utf8_lossy(&output.stderr)
            .lines()
            .rev()
            .take(8)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        Err(format!("cargo test failed\n{tail}"))
    }
}

pub(crate) fn apply(root: &Path, ledger: &DeadCodeLedger) -> Result<DeadCutOutcome, String> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut outcome = DeadCutOutcome::default();
    let mut selected_files: BTreeMap<PathBuf, &DeadFileCandidate> = BTreeMap::new();
    let mut selected_functions: BTreeMap<PathBuf, Vec<&DeadFunctionCandidate>> = BTreeMap::new();
    let mut whole_file_candidates: BTreeSet<PathBuf> = BTreeSet::new();

    for file in ledger.files.iter().filter(|file| file.cut.removable()) {
        whole_file_candidates.insert(file.file.clone());
        if !relative_safe(&root, &file.file) {
            outcome.refused.push(format!(
                "file {}: removable (unversioned; not deleted)",
                file.file.display()
            ));
            continue;
        }
        let target_clean = versioned_clean(&root, &file.file);
        let parent_clean = file
            .module_file
            .as_ref()
            .is_none_or(|parent| versioned_clean(&root, parent));
        if target_clean && parent_clean {
            selected_files.insert(file.file.clone(), file);
        } else {
            outcome.refused.push(format!(
                "file {}: removable (unversioned; not deleted)",
                file.file.display()
            ));
        }
    }
    for item in ledger.functions.iter().filter(|item| item.cut.removable()) {
        if selected_files.contains_key(&item.file) || whole_file_candidates.contains(&item.file) {
            continue;
        }
        if relative_safe(&root, &item.file) && versioned_clean(&root, &item.file) {
            selected_functions
                .entry(item.file.clone())
                .or_default()
                .push(item);
        } else {
            outcome.refused.push(format!(
                "function {}:{} `{}`: removable (unversioned; not deleted)",
                item.file.display(),
                item.line,
                item.name
            ));
        }
    }
    if selected_files.is_empty() && selected_functions.is_empty() {
        return Ok(outcome);
    }

    let mut ranges: BTreeMap<PathBuf, Vec<(usize, usize)>> = BTreeMap::new();
    let mut originals: BTreeMap<PathBuf, String> = BTreeMap::new();
    for (file, items) in &selected_functions {
        let text = fs::read_to_string(root.join(file))
            .map_err(|error| format!("{}: {error}", root.join(file).display()))?;
        let starts = line_starts(&text);
        for item in items {
            let Some(range) = function_range(&text, &starts, item) else {
                return Err(format!(
                    "{}: could not cut `{}` at the recorded span {}:{}",
                    file.display(),
                    item.name,
                    item.line,
                    item.end_line
                ));
            };
            ranges.entry(file.clone()).or_default().push(range);
        }
        originals.insert(file.clone(), text);
    }
    for candidate in selected_files.values() {
        let Some(parent) = &candidate.module_file else {
            return Err(format!(
                "file {}: missing module declaration",
                candidate.file.display()
            ));
        };
        let text = match originals.get(parent) {
            Some(text) => text.clone(),
            None => fs::read_to_string(root.join(parent))
                .map_err(|error| format!("{}: {error}", root.join(parent).display()))?,
        };
        let starts = line_starts(&text);
        let Some(range) = mod_range(&text, &starts, candidate) else {
            return Err(format!(
                "{}: could not remove `mod {};` at line {}",
                parent.display(),
                candidate.module_name,
                candidate.module_line.unwrap_or_default()
            ));
        };
        ranges.entry(parent.clone()).or_default().push(range);
        originals.entry(parent.clone()).or_insert(text);
    }

    let mut edits: BTreeMap<PathBuf, String> = BTreeMap::new();
    for (file, file_ranges) in &ranges {
        let text = originals
            .get(file)
            .ok_or_else(|| format!("{}: original text missing", file.display()))?;
        let Some(updated) = apply_ranges(text, file_ranges) else {
            return Err(format!(
                "{}: overlapping dead-code cut spans",
                file.display()
            ));
        };
        edits.insert(file.clone(), updated);
    }

    let mut rows = Vec::new();
    let oracle = Oracle::Command("cargo test --quiet".to_string());
    for (file, updated) in &edits {
        let before = originals.get(file).cloned().unwrap_or_default();
        let citation = selected_functions
            .get(file)
            .and_then(|items| items.first())
            .map(|item| Citation::new(file.clone(), item.line as usize, item.name.clone()))
            .unwrap_or_else(|| Citation::new(file.clone(), 1, "module wiring".to_string()));
        rows.push(
            Change::new(
                Kind::Update,
                Citation::new(file.clone(), citation.line, "dead-code cut".to_string()),
                citation,
                format!("update dead-code span(s) in {}", file.display()),
                ProposalBasis::Inferred,
                Default::default(),
                oracle.clone(),
            )
            .with_files(vec![FileChange {
                path: file.clone(),
                before: Some(before),
                after: Some(updated.clone()),
            }]),
        );
    }
    for (file, candidate) in &selected_files {
        let before = fs::read_to_string(root.join(file))
            .map_err(|error| format!("{}: {error}", root.join(file).display()))?;
        let line = candidate.module_line.map(|line| line as usize).unwrap_or(1);
        rows.push(
            Change::new(
                Kind::Delete,
                Citation::new(
                    candidate
                        .module_file
                        .clone()
                        .unwrap_or_else(|| file.clone()),
                    line,
                    format!("private module `{}`", candidate.module_name),
                ),
                Citation::new(file.clone(), 1, candidate.module_name.clone()),
                format!("delete dead file {}", file.display()),
                ProposalBasis::Inferred,
                Default::default(),
                oracle.clone(),
            )
            .with_files(vec![FileChange {
                path: file.clone(),
                before: Some(before),
                after: None,
            }]),
        );
    }
    let plan = crate::plan::ChangePlan::new(rows);
    let expected = plan.plan_hash.clone();
    let oracle_root = root.clone();
    let mut oracle_checked = false;
    let mut oracle_result: Result<(), String> = Ok(());
    let result = crate::plan::apply(
        &plan,
        &root,
        None,
        Some(&expected),
        &BTreeSet::new(),
        move |_| {
            if !oracle_checked {
                oracle_checked = true;
                oracle_result = verify_crate(&oracle_root);
            }
            oracle_result.clone()
        },
    );
    let applied = match result {
        Ok(applied) => applied,
        Err(refusal) => {
            let suffix = if refusal.code == "oracle" {
                "; dead-code cuts restored"
            } else {
                ""
            };
            return Err(format!("{}: {}{}", refusal.code, refusal.detail, suffix));
        }
    };
    for candidate in selected_files.values() {
        outcome.applied_files.push(format!(
            "{} (mod {} in {})",
            candidate.file.display(),
            candidate.module_name,
            candidate
                .module_file
                .as_ref()
                .map(|parent| parent.display().to_string())
                .unwrap_or_else(|| "?".to_string())
        ));
    }
    for (file, items) in &selected_functions {
        for item in items {
            outcome.applied_functions.push(format!(
                "{}:{}-{} `{}`",
                file.display(),
                item.line,
                item.end_line,
                item.name
            ));
        }
    }
    outcome.undo_session = Some(applied.session);
    Ok(outcome)
}

pub(crate) fn render_outcome(root: &Path, outcome: &DeadCutOutcome) -> String {
    let mut out = String::new();
    for item in &outcome.applied_functions {
        out.push_str(&format!("  removed function {item}\n"));
    }
    for item in &outcome.applied_files {
        out.push_str(&format!("  removed file {item}\n"));
    }
    for item in &outcome.refused {
        out.push_str(&format!("  refused {item}\n"));
    }
    if let Some(session) = &outcome.undo_session {
        out.push_str(&format!(
            "  undo: rheo undo --session {session} --root {}\n",
            root.display()
        ));
        out.push_str(
            "  note: version control is durable recovery; undo is the session-local last-plan safety net\n",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use plugin_lsp::dead_code::{DeadCodeLedger, DeadCut, DeadFunctionCandidate};
    use rheo_reason::reference::ReferenceVerdict;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-dead-cut-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("temp");
        dir
    }

    fn git(dir: &Path, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("git");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn commit_base(dir: &Path) {
        git(dir, &["init", "-q"]);
        git(dir, &["add", "."]);
        git(
            dir,
            &[
                "-c",
                "user.email=a@b",
                "-c",
                "user.name=a",
                "commit",
                "-qm",
                "base",
            ],
        );
    }

    fn ledger_for(file: &str, function: &str, line: u32, end_line: u32) -> DeadCodeLedger {
        DeadCodeLedger {
            root: PathBuf::from("."),
            lsp_used: true,
            mode: "test".to_string(),
            functions: vec![DeadFunctionCandidate {
                file: PathBuf::from(file),
                name: function.to_string(),
                line,
                end_line,
                references: 0,
                compiler_dead: true,
                name_scan: 1,
                verdict: ReferenceVerdict::dead(
                    "lsp",
                    format!("{file}:{line}"),
                    vec!["0 references".to_string()],
                ),
                cut: DeadCut::Removable,
                reasons: Vec::new(),
            }],
            files: Vec::new(),
            total_functions: 1,
            unresolved: 0,
            guarded: 0,
            platform: 0,
            notes: Vec::new(),
        }
    }

    #[test]
    fn versioned_clean_requires_tracked_head_and_no_diff() {
        let dir = temp("clean-git");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/lib.rs"), "fn dead() {}\n").unwrap();
        assert!(!crate::plan::versioned_clean(&dir, Path::new("src/lib.rs")));
        commit_base(&dir);
        assert!(crate::plan::versioned_clean(&dir, Path::new("src/lib.rs")));
        fs::write(dir.join("src/lib.rs"), "// change\nfn dead() {}\n").unwrap();
        assert!(!crate::plan::versioned_clean(&dir, Path::new("src/lib.rs")));
        git(&dir, &["checkout", "--", "src/lib.rs"]);
        assert!(crate::plan::versioned_clean(&dir, Path::new("src/lib.rs")));
        fs::write(dir.join("src/lib.rs"), "// staged\nfn dead() {}\n").unwrap();
        git(&dir, &["add", "src/lib.rs"]);
        assert!(!crate::plan::versioned_clean(&dir, Path::new("src/lib.rs")));
        git(&dir, &["checkout", "--", "src/lib.rs"]);
        fs::write(dir.join("src/new.rs"), "fn untracked() {}\n").unwrap();
        assert!(!versioned_clean(&dir, Path::new("src/new.rs")));
        let outside = temp("clean-nongit");
        fs::create_dir_all(outside.join("src")).unwrap();
        fs::write(outside.join("src/lib.rs"), "fn dead() {}\n").unwrap();
        assert!(!crate::plan::versioned_clean(&outside, Path::new("src/lib.rs")));
        let _ = fs::remove_dir_all(dir);
        let _ = fs::remove_dir_all(outside);
    }

    #[test]
    fn a_red_oracle_restores_the_cut_function() {
        let dir = temp("red");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"redcut\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .unwrap();
        let source = "fn dead_fn() -> i32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn fails() {\n        assert!(false);\n    }\n}\n";
        fs::write(dir.join("src/lib.rs"), source).unwrap();
        commit_base(&dir);
        let ledger = ledger_for("src/lib.rs", "dead_fn", 1, 3);
        let error = apply(&dir, &ledger).expect_err("red tree must restore");
        assert!(error.contains("dead-code cuts restored"), "{error}");
        assert_eq!(fs::read_to_string(dir.join("src/lib.rs")).unwrap(), source);
        let _ = fs::remove_dir_all(&dir);
    }
}
