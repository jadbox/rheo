//! One change-plan transaction for every mutation.
//!
//! `ChangePlan` wraps the shared `Change` rows in a deterministic hash and
//! applies all selected rows through one writer: safe-root checks, versioned
//! clean deletion, frozen paths, before-image hashes, one undo snapshot, one
//! oracle pass, restore on red, and one `change-plan/v1` receipt.

use rheo_code::proposal::{Change, Kind, Oracle, ProposalBasis};
use rheo_code::transform::Refusal;
use rheo_host::session::ProjectSession;
use rheo_host::witness::{self, OracleSpec, Witness};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const PLAN_SEMANTICS: &str = "change-plan/v1";

#[derive(Clone, Debug)]
pub(crate) struct ChangePlan {
    pub rows: Vec<Change>,
    pub plan_hash: String,
    pub plan_id: String,
}

#[derive(Clone, Debug)]
pub(crate) struct PlanApplied {
    pub plan_id: String,
    pub plan_hash: String,
    pub session: String,
    pub rows: Vec<String>,
    pub files: Vec<PathBuf>,
    pub receipt: PathBuf,
    pub backup: PathBuf,
    pub snapshot_before: String,
    pub snapshot_after: String,
    pub witness: Option<Witness>,
}

#[derive(Clone, Debug)]
struct DiskState {
    existed: bool,
    text: String,
}

impl ChangePlan {
    pub(crate) fn new(rows: Vec<Change>) -> Self {
        let plan_hash = plan_hash(&rows);
        let plan_id = plan_id_for(&plan_hash);
        Self {
            rows,
            plan_hash,
            plan_id,
        }
    }

    pub(crate) fn preview_json(&self, root: &Path) -> Value {
        let rows: Vec<Value> = self.rows.iter().map(row_json).collect();
        let files = touched_paths(&self.rows)
            .into_iter()
            .map(|path| path.display().to_string())
            .collect::<Vec<_>>();
        let session = ProjectSession::open(root).ok();
        json!({
            "semantics": PLAN_SEMANTICS,
            "plan_id": self.plan_id,
            "plan_hash": self.plan_hash,
            "status": "preview",
            "root": root.display().to_string(),
            "snapshot": session.as_ref().map(|session| session.snapshot_id()),
            "policy_digest": session.as_ref().map(|session| session.policy_digest()),
            "rows": rows,
            "files": files,
        })
    }
}

fn plan_id_for(hash: &str) -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("plan_{stamp:013}_{}", &hash[..hash.len().min(8)])
}

fn hash_text(text: &str) -> String {
    format!("{:016x}", rheo_effect::document_hash(text))
}

fn hash_option(text: Option<&str>) -> String {
    match text {
        Some(text) => hash_text(text),
        None => "-".to_string(),
    }
}

fn row_key(change: &Change) -> String {
    let mut files: Vec<(String, String, String)> = change
        .files
        .iter()
        .map(|file| {
            (
                file.path.display().to_string(),
                hash_option(file.before.as_deref()),
                hash_option(file.after.as_deref()),
            )
        })
        .collect();
    files.sort();
    row_key_parts(
        change.kind,
        &change.id,
        &change.spec.file.display().to_string(),
        change.spec.line,
        &change.spec.sentence,
        &change.code.file.display().to_string(),
        change.code.line,
        &change.code.sentence,
        change.basis,
        &change.oracle.label(),
        &files,
    )
}

#[allow(clippy::too_many_arguments)]
fn row_key_parts(
    kind: Kind,
    id: &str,
    spec_file: &str,
    spec_line: usize,
    spec_sentence: &str,
    code_file: &str,
    code_line: usize,
    code_sentence: &str,
    basis: ProposalBasis,
    oracle: &str,
    files: &[(String, String, String)],
) -> String {
    let files = files
        .iter()
        .map(|(path, before, after)| format!("{path}:{before}:{after}"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{}|{}|{}:{}|{}|{}:{}|{}|{}|{}|{}",
        kind.label(),
        id,
        spec_file,
        spec_line,
        spec_sentence,
        code_file,
        code_line,
        code_sentence,
        basis.label(),
        oracle,
        files
    )
}

fn plan_hash(rows: &[Change]) -> String {
    let keys = rows.iter().map(row_key).collect::<Vec<_>>().join("\n");
    hash_text(&keys)
}

fn files_json(change: &Change) -> Vec<Value> {
    change
        .files
        .iter()
        .map(|file| {
            json!({
                "path": file.path.display().to_string(),
                "before_exists": file.before.is_some(),
                "before_hash": file.before.as_deref().map(hash_text),
                "after_exists": file.after.is_some(),
                "after_hash": file.after.as_deref().map(hash_text),
            })
        })
        .collect()
}

fn contract_for_citations(
    spec: &rheo_code::proposal::Citation,
    code: &rheo_code::proposal::Citation,
) -> (String, Value) {
    let candidates = [("spec", spec), ("code", code)];
    let mut projected = None;
    let mut refusal = None;
    for (label, citation) in candidates {
        match rheo_reason::spec::project_prose(label, &citation.sentence) {
            Ok(spec) => {
                projected = Some(spec);
                break;
            }
            Err(reason) => {
                refusal.get_or_insert(reason);
            }
        }
    }
    let (status, digest_input, effects) = match &projected {
        Some(spec) => {
            let effects: Vec<Value> = spec
                .effects
                .iter()
                .map(|effect| {
                    json!({
                        "kind": effect.kind,
                        "span": {
                            "source": effect.span.source,
                            "line": effect.span.line,
                        },
                    })
                })
                .collect();
            ("projected", spec.key(), effects)
        }
        None => (
            "refused",
            format!(
                "claim:{}|{}|{}",
                spec.sentence,
                code.sentence,
                refusal.as_deref().unwrap_or_default()
            ),
            Vec::new(),
        ),
    };
    let digest = hash_text(&digest_input);
    write_contract_json(digest, status, spec, code, effects, refusal)
}

fn write_contract_json(
    digest: String,
    status: &str,
    spec: &rheo_code::proposal::Citation,
    code: &rheo_code::proposal::Citation,
    effects: Vec<Value>,
    refusal: Option<String>,
) -> (String, Value) {
    (
        digest.clone(),
        json!({
            "status": status,
            "digest": digest,
            "spec_span": {
                "file": spec.file.display().to_string(),
                "line": spec.line,
                "sentence": spec.sentence,
            },
            "code_span": {
                "file": code.file.display().to_string(),
                "line": code.line,
                "sentence": code.sentence,
            },
            "effects": effects,
            "reason": refusal,
        }),
    )
}

fn row_json(change: &Change) -> Value {
    let (contract_digest, contract) = contract_for_citations(&change.spec, &change.code);
    json!({
        "row_hash": row_key(change),
        "id": change.id,
        "kind": change.kind.label(),
        "spec": {
            "file": change.spec.file.display().to_string(),
            "line": change.spec.line,
            "sentence": change.spec.sentence,
        },
        "code": {
            "file": change.code.file.display().to_string(),
            "line": change.code.line,
            "sentence": change.code.sentence,
        },
        "contract_digest": contract_digest,
        "contract": contract,
        "diff": change.diff,
        "basis": change.basis.label(),
        "oracle": change.oracle.label(),
        "files": files_json(change),
    })
}

/// The latest earlier receipt's plan hash in this session, for lineage.
fn previous_plan_hash(dir: &Path, current_plan_id: &str) -> Option<String> {
    let mut entries: Vec<(String, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|ext| ext == "json")
                && path.file_stem().and_then(|stem| stem.to_str()) != Some(current_plan_id)
        })
        .map(|path| {
            (
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path,
            )
        })
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));
    for (_, path) in entries.into_iter().rev() {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if let Some(hash) = value.get("plan_hash").and_then(Value::as_str) {
            return Some(hash.to_string());
        }
    }
    None
}

fn touched_paths(rows: &[Change]) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = rows
        .iter()
        .flat_map(|row| row.files.iter().map(|file| file.path.clone()))
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

fn safe_path(root: &Path, path: &Path) -> Result<PathBuf, Refusal> {
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(Refusal::new(
            "path",
            format!("{} is not a path under the root", path.display()),
        ));
    }
    let absolute = root.join(path);
    if let Ok(canonical_root) = root.canonicalize() {
        // Check the nearest existing ancestor so a generated file in a new
        // directory is still inside the root, and a symlink escape refuses.
        let mut probe = absolute.as_path();
        while !probe.exists() {
            let Some(parent) = probe.parent() else {
                break;
            };
            probe = parent;
        }
        if let Ok(canonical) = probe.canonicalize()
            && !canonical.starts_with(&canonical_root)
        {
            return Err(Refusal::new(
                "path",
                format!("{} escapes the root", path.display()),
            ));
        }
    }
    Ok(absolute)
}

pub(crate) fn versioned_clean(root: &Path, file: &Path) -> bool {
    let abs = root.join(file);
    let Ok(canonical) = abs.canonicalize() else {
        return false;
    };
    let Some(output) = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()
        .filter(|output| output.status.success())
    else {
        return false;
    };
    let top = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim().to_string());
    let Ok(relative) = canonical.strip_prefix(&top) else {
        return false;
    };
    let relative = relative.display().to_string();
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&top)
            .args(args)
            .output()
            .ok()
            .is_some_and(|output| output.status.success())
    };
    git(&["ls-files", "--error-unmatch", "--", &relative])
        && git(&["cat-file", "-e", &format!("HEAD:{relative}")])
        && Command::new("git")
            .arg("-C")
            .arg(&top)
            .args([
                "status",
                "--porcelain",
                "--untracked-files=no",
                "--",
                &relative,
            ])
            .output()
            .ok()
            .is_some_and(|output| output.status.success() && output.stdout.is_empty())
}

fn read_session_state(session: &ProjectSession, path: &Path) -> Result<DiskState, Refusal> {
    match session.read(path) {
        Ok(Some(text)) => Ok(DiskState {
            existed: true,
            text,
        }),
        Ok(None) => Ok(DiskState {
            existed: false,
            text: String::new(),
        }),
        Err(error) => Err(Refusal::new("stale_snapshot", error)),
    }
}

pub(crate) fn apply<F>(
    plan: &ChangePlan,
    root: &Path,
    session: Option<&str>,
    expected_hash: Option<&str>,
    frozen: &BTreeSet<PathBuf>,
    oracle: F,
) -> Result<PlanApplied, Refusal>
where
    F: FnMut(&Change) -> Result<(), String>,
{
    let mut closure = oracle;
    apply_inner(
        plan,
        root,
        session,
        expected_hash,
        frozen,
        Some(&mut closure),
        None,
        None,
    )
}

/// Apply with one declarative witness specification instead of a closure.
pub(crate) fn apply_with_witness(
    plan: &ChangePlan,
    root: &Path,
    session: Option<&str>,
    expected_hash: Option<&str>,
    frozen: &BTreeSet<PathBuf>,
    spec: &OracleSpec,
    baseline_failures: Option<&[String]>,
) -> Result<PlanApplied, Refusal> {
    apply_inner(
        plan,
        root,
        session,
        expected_hash,
        frozen,
        None,
        Some((spec, baseline_failures)),
        None,
    )
}

type PostCheck<'a> = &'a dyn Fn(&Path) -> Result<(), String>;

/// The same write gate plus a deterministic post-check run on the after-tree
/// before the plan is committed. A failure restores the backup and records a
/// restored receipt; used by the codegen test planner.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_with_witness_and_check(
    plan: &ChangePlan,
    root: &Path,
    session: Option<&str>,
    expected_hash: Option<&str>,
    frozen: &BTreeSet<PathBuf>,
    spec: &OracleSpec,
    baseline_failures: Option<&[String]>,
    check: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<PlanApplied, Refusal> {
    apply_inner(
        plan,
        root,
        session,
        expected_hash,
        frozen,
        None,
        Some((spec, baseline_failures)),
        Some(check),
    )
}

type OracleClosure<'a> = &'a mut dyn FnMut(&Change) -> Result<(), String>;

#[allow(clippy::too_many_arguments)]
fn apply_inner(
    plan: &ChangePlan,
    root: &Path,
    session: Option<&str>,
    expected_hash: Option<&str>,
    frozen: &BTreeSet<PathBuf>,
    mut oracle: Option<OracleClosure<'_>>,
    witness_spec: Option<(&OracleSpec, Option<&[String]>)>,
    post_check: Option<PostCheck<'_>>,
) -> Result<PlanApplied, Refusal> {
    if plan.rows.is_empty() {
        return Err(Refusal::new("no_edits", "the change plan has no rows"));
    }
    if let Some(expected) = expected_hash
        && expected != plan.plan_hash
    {
        return Err(Refusal::new(
            "stale_plan",
            format!(
                "plan hash `{expected}` does not match current preview `{}`",
                plan.plan_hash
            ),
        ));
    }
    let recomputed = plan_hash(&plan.rows);
    if recomputed != plan.plan_hash {
        return Err(Refusal::new(
            "stale_plan",
            "the plan rows changed after preview",
        ));
    }
    let root_input = root
        .canonicalize()
        .map_err(|error| Refusal::new("root", format!("{}: {error}", root.display())))?;
    let project_session =
        ProjectSession::open(&root_input).map_err(|error| Refusal::new("session", error))?;
    let root = project_session.root().to_path_buf();
    let mut all_frozen = frozen.clone();
    all_frozen.extend(project_session.frozen().iter().cloned());
    let session = crate::undo::session_id(session);
    let snapshot_before = project_session.snapshot_id().to_string();
    let spec_id = witness_spec.map(|(spec, _)| spec.id.clone());

    let mut initial: BTreeMap<PathBuf, DiskState> = BTreeMap::new();
    let mut working: BTreeMap<PathBuf, DiskState> = BTreeMap::new();
    for path in touched_paths(&plan.rows) {
        let state = read_session_state(&project_session, &path)?;
        working.insert(path.clone(), state.clone());
        initial.insert(path, state);
    }

    // Validate every row against the chained working image before writing.
    for change in &plan.rows {
        if change.files.is_empty() {
            return Err(Refusal::new(
                "no_edits",
                format!(
                    "{} has no file edit; it is a review, not a write",
                    change.id
                ),
            ));
        }
        if let Oracle::Refused(reason) = &change.oracle {
            return Err(Refusal::new("oracle", reason.clone()));
        }
        for (path, expected) in &change.before_hashes {
            let state = working
                .get(path)
                .ok_or_else(|| Refusal::new("read", format!("{}: not in plan", path.display())))?;
            match expected {
                Some(hash) => {
                    if !state.existed || rheo_effect::document_hash(&state.text) != *hash {
                        return Err(Refusal::new(
                            "stale",
                            format!("{} changed after the preview", path.display()),
                        ));
                    }
                }
                None => {
                    if state.existed {
                        return Err(Refusal::new(
                            "exists",
                            format!(
                                "{} exists; a generation must not overwrite it",
                                path.display()
                            ),
                        ));
                    }
                }
            }
        }
        for file in &change.files {
            if all_frozen.contains(&file.path) {
                return Err(Refusal::new(
                    "frozen",
                    format!("{} is frozen", file.path.display()),
                ));
            }
            safe_path(&root, &file.path)?;
            if file.after.is_none() && !versioned_clean(&root, &file.path) {
                return Err(Refusal::new(
                    "unversioned",
                    format!(
                        "{}: removable (unversioned; not deleted)",
                        file.path.display()
                    ),
                ));
            }
            let state = working.get(&file.path).ok_or_else(|| {
                Refusal::new("read", format!("{}: not in plan", file.path.display()))
            })?;
            let matches = match (&file.before, state.existed) {
                (Some(before), true) => before == &state.text,
                (None, false) => true,
                _ => false,
            };
            if !matches {
                return Err(if file.before.is_none() {
                    Refusal::new(
                        "exists",
                        format!(
                            "{} exists; a generation must not overwrite it",
                            file.path.display()
                        ),
                    )
                } else {
                    Refusal::new(
                        "stale",
                        format!("{} changed after the preview", file.path.display()),
                    )
                });
            }
            working.insert(
                file.path.clone(),
                DiskState {
                    existed: file.after.is_some(),
                    text: file.after.clone().unwrap_or_default(),
                },
            );
        }
    }

    // Capture baseline/red-before facts before the first byte changes.
    let witness_probe = match witness_spec {
        Some((spec, baseline)) => Some(
            witness::probe_before(&project_session, spec, baseline)
                .map_err(|error| Refusal::new("oracle", error))?,
        ),
        None => None,
    };

    let touched = touched_paths(&plan.rows);
    let backup_dir = root.join(".rheo/undo").join(&session).join(&plan.plan_id);
    let mut backup = crate::undo::Backup::capture(&root, &session, &plan.plan_id, &touched, false)
        .map_err(|error| Refusal::new("backup", error))?;

    let mut write_error = None;
    for path in &touched {
        let state = working.get(path).expect("working state");
        let full = root.join(path);
        let result = if state.existed {
            if let Some(parent) = full.parent() {
                if let Err(error) = fs::create_dir_all(parent) {
                    Err(Refusal::new(
                        "write",
                        format!("{}: {error}", parent.display()),
                    ))
                } else {
                    fs::write(&full, &state.text).map_err(|error| {
                        Refusal::new("write", format!("{}: {error}", full.display()))
                    })
                }
            } else {
                fs::write(&full, &state.text)
                    .map_err(|error| Refusal::new("write", format!("{}: {error}", full.display())))
            }
        } else if full.exists() {
            fs::remove_file(&full)
                .map_err(|error| Refusal::new("remove", format!("{}: {error}", full.display())))
        } else {
            Ok(())
        };
        if let Err(error) = result {
            write_error = Some(error);
            break;
        }
    }
    if let Some(error) = write_error {
        let _ = backup.restore(&root);
        backup.discard();
        return Err(error);
    }

    let recorded_witness: Option<Witness>;
    let snapshot_after;
    if let Some((spec, _)) = witness_spec {
        let after_session =
            ProjectSession::open(&root).map_err(|error| Refusal::new("session", error))?;
        let probe = witness_probe.expect("probe captured");
        let witness = witness::finish_witness(&project_session, &after_session, spec, probe)
            .map_err(|error| Refusal::new("oracle", error))?;
        let _ = &after_session;
        if !witness.passed() {
            let reason = witness.summary.clone();
            let _ = backup.restore(&root);
            backup.discard();
            let receipt = write_receipt(
                &root,
                plan,
                &session,
                "restored",
                &initial,
                Some(&reason),
                &backup_dir,
                &snapshot_before,
                &snapshot_before,
                Some(&witness),
            )
            .ok();
            record_plan_outcome(plan, spec_id.as_deref(), "restored", receipt.as_deref());
            return Err(Refusal::new(
                "oracle",
                format!(
                    "{reason}; reverted plan {}{}",
                    plan.plan_id,
                    receipt
                        .as_ref()
                        .map(|path| format!(" (receipt {})", path.display()))
                        .unwrap_or_default()
                ),
            ));
        }
        let final_session =
            ProjectSession::open(&root).map_err(|error| Refusal::new("session", error))?;
        snapshot_after = final_session.snapshot_id().to_string();
        recorded_witness = Some(witness);
    } else {
        let mut oracle_error = None;
        for change in &plan.rows {
            if let Some(callback) = oracle.as_deref_mut()
                && let Err(reason) = callback(change)
            {
                oracle_error = Some(reason);
                break;
            }
        }
        if let Some(reason) = oracle_error {
            let _ = backup.restore(&root);
            backup.discard();
            let witness = closure_witness(
                &root,
                plan,
                "restored",
                &snapshot_before,
                &snapshot_before,
                &initial,
                Some(&reason),
            );
            let receipt = write_receipt(
                &root,
                plan,
                &session,
                "restored",
                &initial,
                Some(&reason),
                &backup_dir,
                &snapshot_before,
                &snapshot_before,
                Some(&witness),
            )
            .ok();
            record_plan_outcome(plan, spec_id.as_deref(), "restored", receipt.as_deref());
            return Err(Refusal::new(
                "oracle",
                format!(
                    "{reason}; reverted plan {}{}",
                    plan.plan_id,
                    receipt
                        .as_ref()
                        .map(|path| format!(" (receipt {})", path.display()))
                        .unwrap_or_default()
                ),
            ));
        }
        let after_session =
            ProjectSession::open(&root).map_err(|error| Refusal::new("session", error))?;
        snapshot_after = after_session.snapshot_id().to_string();
        let witness = closure_witness(
            &root,
            plan,
            "applied",
            &snapshot_before,
            &snapshot_after,
            &initial,
            None,
        );
        recorded_witness = Some(witness);
    }

    if let Some(check) = post_check
        && let Err(reason) = check(&root)
    {
        let _ = backup.restore(&root);
        backup.discard();
        let receipt = write_receipt(
            &root,
            plan,
            &session,
            "restored",
            &initial,
            Some(&reason),
            &backup_dir,
            &snapshot_before,
            &snapshot_before,
            recorded_witness.as_ref(),
        )
        .ok();
        record_plan_outcome(plan, spec_id.as_deref(), "restored", receipt.as_deref());
        return Err(Refusal::new(
            "oracle",
            format!(
                "{reason}; reverted plan {}{}",
                plan.plan_id,
                receipt
                    .as_ref()
                    .map(|path| format!(" (receipt {})", path.display()))
                    .unwrap_or_default()
            ),
        ));
    }

    backup
        .finish(&root)
        .map_err(|error| Refusal::new("undo", error))?;
    let receipt = write_receipt(
        &root,
        plan,
        &session,
        "applied",
        &initial,
        None,
        &backup_dir,
        &snapshot_before,
        &snapshot_after,
        recorded_witness.as_ref(),
    )?;
    record_plan_outcome(plan, spec_id.as_deref(), "verified", Some(&receipt));
    crate::gc::auto_prune(&root);
    Ok(PlanApplied {
        plan_id: plan.plan_id.clone(),
        plan_hash: plan.plan_hash.clone(),
        session,
        rows: plan.rows.iter().map(|row| row.id.clone()).collect(),
        files: touched,
        receipt,
        backup: backup_dir,
        snapshot_before,
        snapshot_after,
        witness: recorded_witness,
    })
}

fn record_plan_outcome(
    plan: &ChangePlan,
    spec_id: Option<&str>,
    status: &str,
    receipt: Option<&Path>,
) {
    // The generation surface records its own outcome with the program's
    // active forms and order connectors; fix/repair records candidate-level
    // outcomes with compiler/test witnesses. Do not duplicate either here.
    if spec_id.is_some_and(|id| {
        id == "generate" || id.contains("fix") || id.contains("repair")
    }) {
        return;
    }
    let touched = touched_paths(&plan.rows);
    let act = plan_outcome_act(plan, spec_id, &touched);
    let witness = receipt
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|text| format!("{:016x}", rheo_effect::document_hash(&text)))
        .map(|digest| format!("receipt:{digest}"))
        .unwrap_or_else(|| format!("plan:{}:{status}", plan.plan_hash));
    let mut artifacts: Vec<String> = plan
        .rows
        .iter()
        .map(|row| format!("row:{}", row.id))
        .collect();
    artifacts.extend(
        touched
            .into_iter()
            .map(|path| format!("file:{}", path.display())),
    );
    let draft = rheo_host::outcome::OutcomeDraft::new(
        act,
        format!("plan:{}", plan.plan_hash),
        status,
        witness,
    )
    .with_artifacts(artifacts);
    let _ = rheo_host::outcome::record_outcome(None, draft);
}

fn plan_outcome_act(plan: &ChangePlan, spec_id: Option<&str>, touched: &[PathBuf]) -> &'static str {
    if plan.rows.iter().all(|row| row.kind == Kind::Generate) {
        "generate"
    } else if spec_id.is_some_and(|id| id.contains("repair") || id.contains("fix")) {
        "fix"
    } else if !touched.is_empty()
        && touched
            .iter()
            .all(|path| !rheo_code::code_reader::is_code_path(path))
    {
        "document"
    } else {
        "code"
    }
}

fn file_change_row(
    relative: &Path,
    before: Option<&str>,
    after: &str,
    label: &str,
    oracle_label: &str,
) -> Change {
    let kind = if before.is_some() {
        Kind::Update
    } else {
        Kind::Generate
    };
    Change::new(
        kind,
        rheo_code::proposal::Citation::new(relative.to_path_buf(), 1, label.to_string()),
        rheo_code::proposal::Citation::new(relative.to_path_buf(), 1, label.to_string()),
        format!("{label}: {}", relative.display()),
        ProposalBasis::Inferred,
        Default::default(),
        Oracle::Command(oracle_label.to_string()),
    )
    .with_files(vec![rheo_code::proposal::FileChange {
        path: relative.to_path_buf(),
        before: before.map(str::to_string),
        after: Some(after.to_string()),
    }])
}

/// Apply one file update with a spec witness.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_file_at_witness(
    root: &Path,
    relative: &Path,
    before: Option<&str>,
    after: &str,
    label: &str,
    oracle_label: &str,
    spec: &OracleSpec,
    baseline_failures: Option<&[String]>,
) -> Result<PlanApplied, Refusal> {
    let row = file_change_row(relative, before, after, label, oracle_label);
    let plan = ChangePlan::new(vec![row]);
    let expected = plan.plan_hash.clone();
    apply_with_witness(
        &plan,
        root,
        None,
        Some(&expected),
        &BTreeSet::new(),
        spec,
        baseline_failures,
    )
}

/// Apply one file update with a postcondition witness pinning the after hash.
pub(crate) fn apply_file_at_postcondition(
    root: &Path,
    relative: &Path,
    before: Option<&str>,
    after: &str,
    label: &str,
) -> Result<PlanApplied, Refusal> {
    let expected_hash = rheo_host::session::content_digest(after.as_bytes());
    let spec = OracleSpec::postcondition(relative.display().to_string(), expected_hash);
    apply_file_at_witness(
        root,
        relative,
        before,
        after,
        label,
        &spec.id,
        &spec,
        Some(&[]),
    )
}

/// Resolve one plan root and relative file path from a workspace root and a
/// target path. The target may be new; its nearest existing parent is used to
/// normalize the path. One spelling for every writer.
pub(crate) fn location(root: &Path, path: &Path) -> Result<(PathBuf, PathBuf), String> {
    let root_canon = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root_canon.join(path)
    };
    let normalized = if absolute.exists() {
        absolute.canonicalize().unwrap_or_else(|_| absolute.clone())
    } else {
        match (absolute.parent(), absolute.file_name()) {
            (Some(parent), Some(name)) => parent
                .canonicalize()
                .map(|parent| parent.join(name))
                .unwrap_or_else(|_| absolute.clone()),
            _ => absolute.clone(),
        }
    };
    if let Ok(relative) = normalized.strip_prefix(&root_canon) {
        return Ok((root_canon, relative.to_path_buf()));
    }
    resolve_file(&path.display().to_string())
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Resolve a CLI file target to `(root, relative)` using the nearest existing
/// directory as the root. Used by whole-file content writers that do not
/// require a git repository.
pub(crate) fn resolve_file(file: &str) -> Result<(PathBuf, PathBuf), String> {
    let path = if Path::new(file).is_absolute() {
        PathBuf::from(file)
    } else {
        std::env::current_dir()
            .map_err(|error| format!("cwd: {error}"))?
            .join(file)
    };
    let mut dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    if let Some(name) = path.file_name() {
        suffix.push(name.to_os_string());
    }
    while !dir.exists() {
        if let Some(name) = dir.file_name() {
            suffix.push(name.to_os_string());
        }
        match dir.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => dir = parent.to_path_buf(),
            _ => return Err(format!("{file}: no existing ancestor directory")),
        }
    }
    let root = dir
        .canonicalize()
        .map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut relative = PathBuf::new();
    for part in suffix.into_iter().rev() {
        relative.push(part);
    }
    Ok((root, relative))
}

fn closure_witness(
    root: &Path,
    plan: &ChangePlan,
    status: &str,
    snapshot_before: &str,
    snapshot_after: &str,
    initial: &BTreeMap<PathBuf, DiskState>,
    reason: Option<&str>,
) -> Witness {
    let paths: Vec<String> = touched_paths(&plan.rows)
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    let oracle_command = plan
        .rows
        .iter()
        .find_map(|row| match &row.oracle {
            Oracle::Command(command) => Some(command.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "postconditions".to_string());
    let spec = OracleSpec::shell(
        "change-plan",
        "crate",
        oracle_command,
        paths.clone(),
        rheo_host::witness::BaselinePolicy::Strict,
        rheo_host::witness::RedRequirement::NotRequired,
    );
    let before_digests: BTreeMap<String, String> = touched_paths(&plan.rows)
        .into_iter()
        .map(|path| {
            let key = path.display().to_string();
            let digest = initial
                .get(&path)
                .filter(|state| state.existed)
                .map(|state| rheo_host::session::content_digest(state.text.as_bytes()))
                .unwrap_or_else(|| "-".to_string());
            (key, digest)
        })
        .collect();
    let after_digests: BTreeMap<String, String> = touched_paths(&plan.rows)
        .into_iter()
        .map(|path| {
            let key = path.display().to_string();
            let digest = fs::read_to_string(root.join(&path))
                .map(|text| rheo_host::session::content_digest(text.as_bytes()))
                .unwrap_or_else(|_| "-".to_string());
            (key, digest)
        })
        .collect();
    let passed = status == "applied";
    Witness {
        spec_digest: spec.digest(),
        spec,
        snapshot_before: snapshot_before.to_string(),
        snapshot_after: snapshot_after.to_string(),
        scope: "crate".to_string(),
        baseline: rheo_host::witness::BaselinePolicy::Strict,
        baseline_failures: Vec::new(),
        after_failures: Vec::new(),
        paths,
        before_digests,
        after_digests,
        red_before: rheo_host::witness::RedBefore::NotRequired,
        red_compile: false,
        red_stderr_tail: String::new(),
        before_timed_out: false,
        after_timed_out: false,
        elapsed_ms: 0,
        outcome: if passed {
            rheo_host::witness::WitnessOutcome::Passed
        } else {
            rheo_host::witness::WitnessOutcome::Failed
        },
        exit_code: Some(if passed { 0 } else { 1 }),
        stdout_digest: rheo_host::session::content_digest(b""),
        stderr_digest: reason
            .map(|text| rheo_host::session::content_digest(text.as_bytes()))
            .unwrap_or_else(|| rheo_host::session::content_digest(b"")),
        stdout_tail: String::new(),
        stderr_tail: reason.unwrap_or("").to_string(),
        summary: if passed {
            "passed".to_string()
        } else {
            reason.unwrap_or("oracle failed").to_string()
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn write_receipt(
    root: &Path,
    plan: &ChangePlan,
    session: &str,
    status: &str,
    initial: &BTreeMap<PathBuf, DiskState>,
    oracle_error: Option<&str>,
    undo_dir: &Path,
    snapshot_before: &str,
    snapshot_after: &str,
    witness: Option<&Witness>,
) -> Result<PathBuf, Refusal> {
    crate::receipt::ensure_ignore(root);
    let dir = root.join(".rheo/plans").join(session);
    fs::create_dir_all(&dir)
        .map_err(|error| Refusal::new("receipt", format!("{}: {error}", dir.display())))?;
    let mut files: Vec<Value> = Vec::new();
    let mut seen = BTreeSet::new();
    for row in &plan.rows {
        for file in &row.files {
            if !seen.insert(file.path.clone()) {
                continue;
            }
            let before = initial.get(&file.path);
            let before_exists = before.is_some_and(|state| state.existed);
            let before_hash = before
                .filter(|state| state.existed)
                .map(|state| hash_text(&state.text));
            let (after_exists, after_hash) = if status == "restored" {
                (before_exists, before_hash.clone())
            } else {
                (file.after.is_some(), file.after.as_deref().map(hash_text))
            };
            files.push(json!({
                "path": file.path.display().to_string(),
                "before_exists": before_exists,
                "before_hash": before_hash,
                "after_exists": after_exists,
                "after_hash": after_hash,
            }));
        }
    }
    let rows: Vec<Value> = plan.rows.iter().map(row_json).collect();
    let contract_digests: Vec<String> = rows
        .iter()
        .filter_map(|row| row.get("contract_digest").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    let contract_digest = hash_text(&contract_digests.join("\n"));
    let declaration_spans: Vec<Value> = plan
        .rows
        .iter()
        .map(|row| {
            json!({
                "spec": {"file": row.spec.file.display().to_string(), "line": row.spec.line},
                "code": {"file": row.code.file.display().to_string(), "line": row.code.line},
            })
        })
        .collect();
    // Two identical edits share one plan hash; a self-parent would look like
    // a cycle to verification, so identical lineage is recorded as root.
    let parent_plan_hash =
        previous_plan_hash(&dir, &plan.plan_id).filter(|hash| hash != &plan.plan_hash);
    let preconditions: Vec<Value> = files
        .iter()
        .map(|file| {
            json!({
                "path": file.get("path"),
                "exists": file.get("before_exists"),
                "hash": file.get("before_hash"),
            })
        })
        .collect();
    let postconditions: Vec<Value> = files
        .iter()
        .map(|file| {
            json!({
                "path": file.get("path"),
                "exists": file.get("after_exists"),
                "hash": file.get("after_hash"),
            })
        })
        .collect();
    let fresh_oracle = status == "applied" || oracle_error.is_some();
    let oracle_passed = status == "applied";
    let record = json!({
        "semantics": PLAN_SEMANTICS,
        "plan_id": plan.plan_id,
        "session": session,
        "plan_hash": plan.plan_hash,
        "status": status,
        "root": root.display().to_string(),
        "rows": rows,
        "contract_digest": contract_digest,
        "declaration_spans": declaration_spans,
        "parent_plan_hash": parent_plan_hash,
        "files": files,
        "preconditions": preconditions,
        "postconditions": postconditions,
        "fresh_oracle": fresh_oracle,
        "oracle_passed": oracle_passed,
        "oracle_error": oracle_error,
        "snapshot_before": snapshot_before,
        "snapshot_after": snapshot_after,
        "workspace_snapshot": {
            "before": snapshot_before,
            "after": snapshot_after,
        },
        "policy_digest": ProjectSession::open(root).map(|session| session.policy_digest().to_string()).unwrap_or_default(),
        "witness": witness.map(Witness::to_json),
        "undo_dir": undo_dir.strip_prefix(root).unwrap_or(undo_dir).display().to_string(),
        "recovery": "version control is durable recovery; undo is the session-local last-plan safety net",
    });
    let path = dir.join(format!("{}.json", plan.plan_id));
    fs::write(
        &path,
        serde_json::to_string_pretty(&record)
            .map_err(|error| Refusal::new("receipt", error.to_string()))?,
    )
    .map_err(|error| Refusal::new("receipt", format!("{}: {error}", path.display())))?;
    Ok(path)
}

/// Record an edit-plan transaction that ran through the agent executor using
/// the same `change-plan/v1` receipt schema as `apply_with_witness`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_edit_receipt(
    root: &Path,
    session: &str,
    plan_id: &str,
    rows: Vec<Change>,
    status: &str,
    oracle_command: &str,
    oracle_error: Option<&str>,
    initial: &BTreeMap<PathBuf, Option<String>>,
    snapshot_before: &str,
    snapshot_after: &str,
    undo_dir: &Path,
) -> Result<PathBuf, Refusal> {
    let mut plan = ChangePlan::new(rows);
    plan.plan_id = plan_id.to_string();
    let states: BTreeMap<PathBuf, DiskState> = initial
        .iter()
        .map(|(path, before)| {
            (
                path.clone(),
                DiskState {
                    existed: before.is_some(),
                    text: before.clone().unwrap_or_default(),
                },
            )
        })
        .collect();
    let paths: Vec<String> = initial
        .keys()
        .map(|path| path.display().to_string())
        .collect();
    let spec = OracleSpec::shell(
        "agent-edit",
        "crate",
        oracle_command.to_string(),
        paths.clone(),
        rheo_host::witness::BaselinePolicy::Strict,
        rheo_host::witness::RedRequirement::NotRequired,
    );
    let before_digests: BTreeMap<String, String> = initial
        .iter()
        .map(|(path, before)| {
            (
                path.display().to_string(),
                before
                    .as_deref()
                    .map(|text| rheo_host::session::content_digest(text.as_bytes()))
                    .unwrap_or_else(|| "-".to_string()),
            )
        })
        .collect();
    let after_digests: BTreeMap<String, String> = plan
        .rows
        .iter()
        .flat_map(|row| row.files.iter())
        .map(|file| {
            (
                file.path.display().to_string(),
                file.after
                    .as_deref()
                    .map(|text| rheo_host::session::content_digest(text.as_bytes()))
                    .unwrap_or_else(|| "-".to_string()),
            )
        })
        .collect();
    let passed = status == "applied";
    let witness = Witness {
        spec_digest: spec.digest(),
        spec,
        snapshot_before: snapshot_before.to_string(),
        snapshot_after: snapshot_after.to_string(),
        scope: "crate".to_string(),
        baseline: rheo_host::witness::BaselinePolicy::Strict,
        baseline_failures: Vec::new(),
        after_failures: Vec::new(),
        paths,
        before_digests,
        after_digests,
        red_before: rheo_host::witness::RedBefore::NotRequired,
        red_compile: false,
        red_stderr_tail: String::new(),
        before_timed_out: false,
        after_timed_out: false,
        elapsed_ms: 0,
        outcome: if passed {
            rheo_host::witness::WitnessOutcome::Passed
        } else {
            rheo_host::witness::WitnessOutcome::Failed
        },
        exit_code: Some(if passed { 0 } else { 1 }),
        stdout_digest: rheo_host::session::content_digest(b""),
        stderr_digest: oracle_error
            .map(|text| rheo_host::session::content_digest(text.as_bytes()))
            .unwrap_or_else(|| rheo_host::session::content_digest(b"")),
        stdout_tail: String::new(),
        stderr_tail: oracle_error.unwrap_or("").to_string(),
        summary: if passed {
            "agent edit passed".to_string()
        } else {
            oracle_error
                .unwrap_or("agent edit did not verify")
                .to_string()
        },
    };
    write_receipt(
        root,
        &plan,
        session,
        status,
        &states,
        oracle_error,
        undo_dir,
        snapshot_before,
        snapshot_after,
        Some(&witness),
    )
}

/// Verify a `change-plan/v1` receipt against its rows and current files.
#[cfg(test)]
pub(crate) fn verify_receipt_file(path: &Path, as_json: bool) -> Result<usize, String> {
    verify_receipt_file_with(path, as_json, false)
}

pub(crate) fn verify_receipt_file_with(
    path: &Path,
    as_json: bool,
    replay: bool,
) -> Result<usize, String> {
    let value: Value = serde_json::from_str(
        &fs::read_to_string(path)
            .map_err(|error| format!("receipt {}: {error}", path.display()))?,
    )
    .map_err(|error| format!("receipt {}: {error}", path.display()))?;
    verify_receipt_value(path, &value, Some(as_json), replay)
}

fn verify_receipt_value(
    path: &Path,
    value: &Value,
    output: Option<bool>,
    replay: bool,
) -> Result<usize, String> {
    if value.get("semantics").and_then(Value::as_str) != Some(PLAN_SEMANTICS) {
        return Err(format!(
            "receipt {}: not a change-plan receipt",
            path.display()
        ));
    }
    let plan_id = value
        .get("plan_id")
        .and_then(Value::as_str)
        .ok_or("change-plan receipt: missing plan_id")?;
    let recorded_hash = value
        .get("plan_hash")
        .and_then(Value::as_str)
        .ok_or("change-plan receipt: missing plan_hash")?;
    let root = value
        .get("root")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| {
            path.parent()
                .and_then(Path::parent)
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(|| PathBuf::from("."));
    let rows = value
        .get("rows")
        .and_then(Value::as_array)
        .ok_or("change-plan receipt: missing rows")?;
    let mut keys = Vec::new();
    for row in rows {
        let kind = match row.get("kind").and_then(Value::as_str).unwrap_or("") {
            "delete" => Kind::Delete,
            "update" => Kind::Update,
            "generate" => Kind::Generate,
            other => return Err(format!("change-plan receipt: unknown row kind `{other}`")),
        };
        let basis = match row.get("basis").and_then(Value::as_str).unwrap_or("") {
            "observed" => ProposalBasis::Observed,
            "inferred" => ProposalBasis::Inferred,
            "declared" => ProposalBasis::Declared,
            other => return Err(format!("change-plan receipt: unknown basis `{other}`")),
        };
        let spec = row.get("spec").ok_or("change-plan receipt: missing spec")?;
        let code = row.get("code").ok_or("change-plan receipt: missing code")?;
        let files = row
            .get("files")
            .and_then(Value::as_array)
            .ok_or("change-plan receipt: missing files")?
            .iter()
            .map(|file| {
                (
                    file.get("path")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    file.get("before_hash")
                        .and_then(Value::as_str)
                        .unwrap_or("-")
                        .to_string(),
                    file.get("after_hash")
                        .and_then(Value::as_str)
                        .unwrap_or("-")
                        .to_string(),
                )
            })
            .collect::<Vec<_>>();
        let spec_sentence = spec.get("sentence").and_then(Value::as_str).unwrap_or("");
        let code_sentence = code.get("sentence").and_then(Value::as_str).unwrap_or("");
        let key = row_key_parts(
            kind,
            row.get("id").and_then(Value::as_str).unwrap_or(""),
            spec.get("file").and_then(Value::as_str).unwrap_or(""),
            spec.get("line").and_then(Value::as_u64).unwrap_or(0) as usize,
            spec_sentence,
            code.get("file").and_then(Value::as_str).unwrap_or(""),
            code.get("line").and_then(Value::as_u64).unwrap_or(0) as usize,
            code_sentence,
            basis,
            row.get("oracle").and_then(Value::as_str).unwrap_or(""),
            &files,
        );
        let recorded_row = row.get("row_hash").and_then(Value::as_str).unwrap_or("");
        if recorded_row != key {
            return Err(format!(
                "change-plan receipt: row `{}` hash mismatch",
                row.get("id").and_then(Value::as_str).unwrap_or("?")
            ));
        }
        let spec_citation = rheo_code::proposal::Citation::new(
            spec.get("file").and_then(Value::as_str).unwrap_or(""),
            spec.get("line").and_then(Value::as_u64).unwrap_or(0) as usize,
            spec_sentence,
        );
        let code_citation = rheo_code::proposal::Citation::new(
            code.get("file").and_then(Value::as_str).unwrap_or(""),
            code.get("line").and_then(Value::as_u64).unwrap_or(0) as usize,
            code_sentence,
        );
        let (expected_contract, _) = contract_for_citations(&spec_citation, &code_citation);
        if row.get("contract_digest").and_then(Value::as_str) != Some(expected_contract.as_str()) {
            return Err(format!(
                "change-plan receipt: row `{}` contract digest mismatch",
                row.get("id").and_then(Value::as_str).unwrap_or("?")
            ));
        }
        keys.push(key);
    }
    let recomputed = hash_text(&keys.join("\n"));
    if recomputed != recorded_hash {
        return Err(format!(
            "change-plan receipt: plan hash {} does not match recorded {}",
            recomputed, recorded_hash
        ));
    }
    let files = value
        .get("files")
        .and_then(Value::as_array)
        .ok_or("change-plan receipt: missing files")?;
    for file in files {
        let relative = file
            .get("path")
            .and_then(Value::as_str)
            .ok_or("change-plan receipt: file path missing")?;
        let expected_exists = file
            .get("after_exists")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let expected_hash = file.get("after_hash").and_then(Value::as_str);
        let full = root.join(relative);
        match fs::read_to_string(&full) {
            Ok(text) => {
                if !expected_exists {
                    return Err(format!(
                        "change-plan receipt: `{relative}` should be absent"
                    ));
                }
                if expected_hash != Some(hash_text(&text).as_str()) {
                    return Err(format!(
                        "change-plan receipt: `{relative}` changed after the plan"
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if expected_exists {
                    return Err(format!("change-plan receipt: `{relative}` is missing"));
                }
            }
            Err(error) => return Err(format!("change-plan receipt: `{relative}`: {error}")),
        }
    }
    let status = value
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("applied");
    if status == "applied" {
        if value.get("fresh_oracle").and_then(Value::as_bool) != Some(true) {
            return Err("change-plan receipt: applied receipt has no fresh oracle".to_string());
        }
        if value.get("oracle_passed").and_then(Value::as_bool) != Some(true) {
            return Err("change-plan receipt: applied receipt did not pass its oracle".to_string());
        }
    } else if status == "restored"
        && value.get("fresh_oracle").and_then(Value::as_bool) == Some(false)
    {
        return Err("change-plan receipt: restored receipt records no oracle run".to_string());
    }
    if let Some(recorded_contract) = value.get("contract_digest").and_then(Value::as_str) {
        let mut row_digests = Vec::new();
        for row in rows {
            if let Some(digest) = row.get("contract_digest").and_then(Value::as_str) {
                row_digests.push(digest.to_string());
            }
        }
        let expected_contract = hash_text(&row_digests.join("\n"));
        if recorded_contract != expected_contract {
            return Err("change-plan receipt: contract digest mismatch".to_string());
        }
    } else {
        return Err("change-plan receipt: missing contract_digest".to_string());
    }
    let session_name = value
        .get("session")
        .and_then(Value::as_str)
        .unwrap_or("default");
    let session = ProjectSession::open(&root)
        .map_err(|error| format!("change-plan receipt: session: {error}"))?;
    if value
        .get("snapshot_after")
        .and_then(Value::as_str)
        .is_none()
        && status == "applied"
    {
        return Err("change-plan receipt: missing snapshot_after".to_string());
    }
    let mut parent = value
        .get("parent_plan_hash")
        .and_then(Value::as_str)
        .filter(|parent| *parent != recorded_hash)
        .map(str::to_string);
    let mut seen_parents = std::collections::BTreeSet::new();
    let plan_dir = root.join(".rheo/plans").join(session_name);
    while let Some(parent_hash) = parent {
        if !seen_parents.insert(parent_hash.clone()) {
            return Err("change-plan receipt: parent plan cycle".to_string());
        }
        let found = fs::read_dir(&plan_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .filter_map(|path| {
                let text = fs::read_to_string(&path).ok()?;
                let value: Value = serde_json::from_str(&text).ok()?;
                (value.get("plan_id").and_then(Value::as_str) != Some(plan_id))
                    .then_some(())
                    .and_then(|_| {
                        (value.get("plan_hash").and_then(Value::as_str)
                            == Some(parent_hash.as_str()))
                        .then_some(value)
                    })
            })
            .next();
        let Some(parent_value) = found else {
            return Err(format!(
                "change-plan receipt: parent plan `{parent_hash}` not found"
            ));
        };
        parent = parent_value
            .get("parent_plan_hash")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    if let Some(recorded_digest) = value.get("test_report_digest").and_then(Value::as_str) {
        let report_path = value
            .get("test_report_path")
            .and_then(Value::as_str)
            .ok_or("change-plan receipt: test_report_digest without test_report_path")?;
        let report_path = PathBuf::from(report_path);
        let report_path = if report_path.is_absolute() {
            report_path
        } else {
            root.join(report_path)
        };
        let report_text = fs::read_to_string(&report_path).map_err(|error| {
            format!(
                "change-plan receipt: test report {}: {error}",
                report_path.display()
            )
        })?;
        let report: Value = serde_json::from_str(&report_text)
            .map_err(|error| format!("change-plan receipt: test report JSON: {error}"))?;
        if report.get("digest").and_then(Value::as_str) != Some(recorded_digest) {
            return Err("change-plan receipt: test report digest mismatch".to_string());
        }
        if status == "applied" && report.get("outcome").and_then(Value::as_str) != Some("matched") {
            return Err("change-plan receipt: applied test report did not match".to_string());
        }
        if let Some(plan_digest) = value.get("test_plan_digest").and_then(Value::as_str) {
            if report.get("plan_id").and_then(Value::as_str) != Some(plan_digest) {
                return Err("change-plan receipt: test report plan digest mismatch".to_string());
            }
            let plan_value = value
                .get("test_plan")
                .ok_or("change-plan receipt: test_plan_digest without test_plan")?;
            let plan = rheo_code::test_plan::plan_from_json(plan_value)
                .map_err(|error| format!("change-plan receipt: test plan: {error}"))?;
            if plan.id() != plan_digest {
                return Err("change-plan receipt: test plan digest mismatch".to_string());
            }
            if replay && status == "applied" {
                let runner = rheo_host::test_runner::TestRunner::new(&root);
                let replayed = runner
                    .run(&plan)
                    .map_err(|error| format!("change-plan receipt: test replay: {error}"))?;
                if replayed.stable_digest() != recorded_digest {
                    return Err(
                        "change-plan receipt: replayed test report digest mismatch".to_string()
                    );
                }
            }
        }
    }
    let recorded_witness = match value.get("witness") {
        Some(Value::Null) | None => None,
        Some(witness) => Some(
            Witness::from_json(witness).map_err(|error| format!("change-plan receipt: {error}"))?,
        ),
    };
    if let Some(witness) = &recorded_witness {
        if witness.spec.digest() != witness.spec_digest {
            return Err("change-plan receipt: witness spec digest mismatch".to_string());
        }
        if status == "applied" && !witness.passed() {
            return Err(format!(
                "change-plan receipt: witness did not pass ({})",
                witness.summary
            ));
        }
        for (relative, expected) in &witness.after_digests {
            let full = root.join(relative);
            let actual = match fs::read(&full) {
                Ok(bytes) => rheo_host::session::content_digest(&bytes),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => "-".to_string(),
                Err(error) => return Err(format!("change-plan receipt: {relative}: {error}")),
            };
            if &actual != expected {
                return Err(format!(
                    "change-plan receipt: witness after-image `{relative}` changed"
                ));
            }
        }
        if replay && status == "applied" {
            witness::replay_witness(&session, witness)
                .map_err(|error| format!("change-plan receipt: {error}"))?;
        }
    } else if status == "applied" {
        return Err("change-plan receipt: missing witness".to_string());
    }
    let count = files.len();
    if let Some(as_json) = output {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "semantics": PLAN_SEMANTICS,
                    "status": "verified",
                    "plan_id": plan_id,
                    "plan_hash": recorded_hash,
                    "snapshot": session.snapshot_id(),
                    "witness": recorded_witness.as_ref().map(|witness| json!({
                        "outcome": witness.outcome.label(),
                        "summary": witness.summary,
                        "red_before": witness.red_before.label(),
                        "spec_digest": witness.spec_digest,
                    })),
                    "files": count,
                }))
                .map_err(|error| error.to_string())?
            );
        } else {
            println!(
                "receipt: verified change-plan {plan_id} ({} file(s), plan_hash {})",
                count, recorded_hash
            );
        }
    }
    Ok(count)
}

pub(crate) fn verify_receipt_path(path: &Path, _as_json: bool) -> Result<Value, String> {
    let value: Value = serde_json::from_str(
        &fs::read_to_string(path)
            .map_err(|error| format!("receipt {}: {error}", path.display()))?,
    )
    .map_err(|error| format!("receipt {}: {error}", path.display()))?;
    verify_receipt_value(path, &value, None, false)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_code::proposal::{Citation, FileChange};

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-plan-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn row(kind: Kind, path: &str, before: Option<&str>, after: Option<&str>) -> Change {
        Change::new(
            kind,
            Citation::new("docs/spec.md", 1, "law"),
            Citation::new(path, 1, "code"),
            "",
            ProposalBasis::Observed,
            Default::default(),
            Oracle::Command("test".to_string()),
        )
        .with_files(vec![FileChange {
            path: PathBuf::from(path),
            before: before.map(str::to_string),
            after: after.map(str::to_string),
        }])
    }

    #[test]
    fn plan_hash_is_deterministic_and_content_sensitive() {
        let a = row(Kind::Update, "a.txt", Some("old"), Some("new"));
        let b = row(Kind::Update, "a.txt", Some("old"), Some("other"));
        assert_eq!(
            plan_hash(std::slice::from_ref(&a)),
            plan_hash(std::slice::from_ref(&a))
        );
        assert_ne!(plan_hash(&[a]), plan_hash(&[b]));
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

    #[test]
    fn an_identical_replan_does_not_record_a_self_parent_cycle() {
        let root = temp("duplicate-plan");
        fs::write(root.join("a.txt"), "old").unwrap();
        commit_base(&root);
        let plan = ChangePlan::new(vec![row(Kind::Update, "a.txt", Some("old"), Some("new"))]);
        let spec = OracleSpec::shell(
            "same",
            "worktree",
            "true",
            vec!["a.txt".to_string()],
            rheo_host::witness::BaselinePolicy::Strict,
            rheo_host::witness::RedRequirement::NotRequired,
        );
        let applied = apply_with_witness(
            &plan,
            &root,
            None,
            Some(&plan.plan_hash),
            &BTreeSet::new(),
            &spec,
            Some(&[]),
        )
        .expect("first apply");
        verify_receipt_file(&applied.receipt, false).expect("first verifies");
        fs::write(root.join("a.txt"), "old").unwrap();
        let second = apply_with_witness(
            &plan,
            &root,
            None,
            Some(&plan.plan_hash),
            &BTreeSet::new(),
            &spec,
            Some(&[]),
        )
        .expect("second apply");
        assert_eq!(second.plan_hash, plan.plan_hash);
        let receipt: Value =
            serde_json::from_str(&fs::read_to_string(&second.receipt).unwrap()).unwrap();
        assert!(
            receipt.get("parent_plan_hash").and_then(Value::as_str)
                != Some(plan.plan_hash.as_str()),
            "{receipt}"
        );
        verify_receipt_file(&second.receipt, false).expect("second verifies");
        // A legacy receipt that recorded itself as its parent still verifies.
        fs::write(
            &second.receipt,
            serde_json::to_string_pretty(&json!({
                "parent_plan_hash": plan.plan_hash,
                "plan_id": receipt["plan_id"],
                "session": receipt["session"],
                "plan_hash": receipt["plan_hash"],
                "status": receipt["status"],
                "root": receipt["root"],
                "rows": receipt["rows"],
                "contract_digest": receipt["contract_digest"],
                "declaration_spans": receipt["declaration_spans"],
                "files": receipt["files"],
                "fresh_oracle": receipt["fresh_oracle"],
                "oracle_passed": receipt["oracle_passed"],
                "oracle_error": receipt["oracle_error"],
                "snapshot_before": receipt["snapshot_before"],
                "snapshot_after": receipt["snapshot_after"],
                "policy_digest": receipt["policy_digest"],
                "witness": receipt["witness"],
                "undo_dir": receipt["undo_dir"],
                "semantics": receipt["semantics"],
            }))
            .unwrap(),
        )
        .unwrap();
        verify_receipt_file(&second.receipt, false).expect("legacy self-parent verifies");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mixed_plan_applies_verifies_and_undoes_as_one_transaction() {
        let root = temp("mixed");
        fs::write(root.join("a.txt"), "old").unwrap();
        fs::write(root.join("del.txt"), "bye").unwrap();
        commit_base(&root);
        let rows = vec![
            row(Kind::Update, "a.txt", Some("old"), Some("new")),
            row(Kind::Generate, "new.txt", None, Some("created")),
            row(Kind::Delete, "del.txt", Some("bye"), None),
        ];
        let plan = ChangePlan::new(rows);
        let spec = OracleSpec::shell(
            "mixed",
            "worktree",
            "true",
            vec![
                "a.txt".to_string(),
                "del.txt".to_string(),
                "new.txt".to_string(),
            ],
            rheo_host::witness::BaselinePolicy::Strict,
            rheo_host::witness::RedRequirement::NotRequired,
        );
        let applied = apply_with_witness(
            &plan,
            &root,
            None,
            Some(&plan.plan_hash),
            &BTreeSet::new(),
            &spec,
            Some(&[]),
        )
        .expect("mixed apply");
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "new");
        assert_eq!(fs::read_to_string(root.join("new.txt")).unwrap(), "created");
        assert!(!root.join("del.txt").exists());
        assert!(applied.receipt.is_file());
        assert_eq!(
            verify_receipt_file(&applied.receipt, false).expect("verify"),
            3
        );
        fs::write(root.join("a.txt"), "tampered").unwrap();
        assert!(verify_receipt_file(&applied.receipt, false).is_err());
        fs::write(root.join("a.txt"), "new").unwrap();

        let undo = crate::undo::undo_command(&[
            "--root".to_string(),
            root.display().to_string(),
            "--session".to_string(),
            "default".to_string(),
        ])
        .expect("undo");
        assert_eq!(undo, std::process::ExitCode::SUCCESS);
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(root.join("del.txt")).unwrap(), "bye");
        assert!(!root.join("new.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unversioned_delete_refuses_and_mutates_nothing() {
        let root = temp("unversioned-delete");
        fs::write(root.join("a.txt"), "old").unwrap();
        let plan = ChangePlan::new(vec![row(Kind::Delete, "a.txt", Some("old"), None)]);
        let error = apply(
            &plan,
            &root,
            None,
            Some(&plan.plan_hash),
            &BTreeSet::new(),
            |_| Ok(()),
        )
        .unwrap_err();
        assert_eq!(error.code, "unversioned");
        assert!(root.join("a.txt").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_red_oracle_restores_every_file_in_a_mixed_plan() {
        let root = temp("red-mixed");
        fs::write(root.join("a.txt"), "old").unwrap();
        fs::write(root.join("del.txt"), "bye").unwrap();
        commit_base(&root);
        let plan = ChangePlan::new(vec![
            row(Kind::Update, "a.txt", Some("old"), Some("new")),
            row(Kind::Generate, "new.txt", None, Some("created")),
            row(Kind::Delete, "del.txt", Some("bye"), None),
        ]);
        let error = apply(
            &plan,
            &root,
            None,
            Some(&plan.plan_hash),
            &BTreeSet::new(),
            |_| Err("suite red".to_string()),
        )
        .unwrap_err();
        assert_eq!(error.code, "oracle");
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(root.join("del.txt")).unwrap(), "bye");
        assert!(!root.join("new.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_policy_frozen_path_refuses_even_without_caller_frozen() {
        let root = temp("frozen-policy");
        fs::write(root.join("a.txt"), "old").unwrap();
        fs::write(root.join("rheo.toml"), "frozen = [\"a.txt\"]\n").unwrap();
        let plan = ChangePlan::new(vec![row(Kind::Update, "a.txt", Some("old"), Some("new"))]);
        let error = apply(
            &plan,
            &root,
            None,
            Some(&plan.plan_hash),
            &BTreeSet::new(),
            |_| Ok(()),
        )
        .unwrap_err();
        assert_eq!(error.code, "frozen", "{error:?}");
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn one_change_plan_names_its_outcome_act_from_paths_and_oracle() {
        let doc = ChangePlan::new(vec![row(
            Kind::Update,
            "docs/readme.md",
            Some("old"),
            Some("new"),
        )]);
        assert_eq!(
            plan_outcome_act(&doc, None, &[PathBuf::from("docs/readme.md")]),
            "document"
        );
        let code = ChangePlan::new(vec![row(
            Kind::Update,
            "src/lib.rs",
            Some("old"),
            Some("new"),
        )]);
        assert_eq!(
            plan_outcome_act(&code, None, &[PathBuf::from("src/lib.rs")]),
            "code"
        );
        assert_eq!(
            plan_outcome_act(&code, Some("fix-repro"), &[PathBuf::from("src/lib.rs")]),
            "fix"
        );
        let generated =
            ChangePlan::new(vec![row(Kind::Generate, "src/main.rs", None, Some("new"))]);
        assert_eq!(
            plan_outcome_act(&generated, None, &[PathBuf::from("src/main.rs")]),
            "generate"
        );
    }

    #[test]
    fn stale_plan_hash_refuses_without_writing() {
        let root = temp("stale-hash");
        fs::write(root.join("a.txt"), "old").unwrap();
        let plan = ChangePlan::new(vec![row(Kind::Update, "a.txt", Some("old"), Some("new"))]);
        let error = apply(
            &plan,
            &root,
            None,
            Some("0000000000000000"),
            &BTreeSet::new(),
            |_| Ok(()),
        )
        .unwrap_err();
        assert_eq!(error.code, "stale_plan");
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");
        let _ = fs::remove_dir_all(&root);
    }
}
