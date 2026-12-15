//! The guarded apply for an update proposal: backup, splice, test, revert.
//!
//! This is the impure boundary. The engine synthesizes and the service
//! proposes; only this step writes, runs `cargo test`, and restores the
//! original on a failure. A refactor runs the crate's tests; a change requires
//! the derived test to pass and the named old test to fail (reported as
//! superseded, not deleted).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use rheo_reason::adapter::matching_brace;
use rheo_rust::update_request;

/// A write is closed when the emitted body, read back, states the same
/// sentence it was given. A body that says something else is not a success:
/// the translator once emitted Rust idioms into a TypeScript file, and the
/// write reported success on code that did not compile.
/// A rewritten function is kept only when the engine can explain its own
/// emission and project that sentence. A body that cannot be re-read is a
/// refusal, not a write.
fn reads_back(source: &str) -> bool {
    rheo_rust::code_prose::explain_function(source)
        .ok()
        .and_then(|text| rheo_reason::spec::project_prose("simplify", &text).ok())
        .is_some()
}

fn states_the_sentence(
    explained: Result<String, String>,
    spec: &rheo_reason::spec::Spec,
) -> Result<(), String> {
    let explained = explained.map_err(|reason| format!("the body does not read back: {reason}"))?;
    let reread = rheo_reason::spec::project_prose("write", &explained)
        .map_err(|reason| format!("the body's sentence does not project: {reason}"))?;
    if same_effects(spec, &reread) || fold_rewritten(spec, &reread) {
        Ok(())
    } else {
        Err(format!("the body states `{explained}`"))
    }
}

/// A fold's canonical writer is the reduction call, and the reader states that
/// call as a bind rather than the loop. The value is the same when the
/// reduction covers the same iterator with the same operation, the tail
/// matches, and every other binding matches — the declared loop→reduce
/// rewrite. A different operation or tail is not this relation.
fn fold_rewritten(original: &rheo_reason::spec::Spec, reread: &rheo_reason::spec::Spec) -> bool {
    let Some(fold_at) = original
        .effects
        .iter()
        .position(|effect| effect.kind == "fold")
    else {
        return false;
    };
    let fold = &original.effects[fold_at];
    // The seed is the bind the loop accumulates into: the reread states it as
    // the reduction. It is not necessarily adjacent to the fold — the prefix
    // binds may sit between.
    let Some((seed, reduce)) = original
        .effects
        .iter()
        .filter(|effect| effect.kind == "bind")
        .find_map(|seed| {
            reread
                .effects
                .iter()
                .find(|effect| {
                    effect.kind == "bind"
                        && effect.subject == seed.subject
                        && is_reduction(&effect.relation, &fold.relation, &fold.object)
                })
                .map(|reduce| (seed, reduce))
        })
    else {
        return false;
    };
    let _ = reduce;
    // Every other effect agrees in order; the return compares its value, not
    // the owner name the original sentence carries.
    let rest = |left: bool| -> Vec<&rheo_reason::spec::Effect> {
        let effects = if left {
            &original.effects
        } else {
            &reread.effects
        };
        effects
            .iter()
            .filter(|effect| {
                !(effect.kind == "fold"
                    || (effect.kind == "bind" && effect.subject == seed.subject)
                    || effect.kind == "return")
            })
            .collect()
    };
    let (left, right) = (rest(true), rest(false));
    if left.len() != right.len() {
        return false;
    }
    // A value is stated as a quoted span (decision 0180): the two laws may
    // quote it or not, and the span's text is the value either way.
    let code = rheo_reason::adapter::unfence_code;
    if !left.iter().zip(&right).all(|(left, right)| {
        left.kind == right.kind
            && left.subject == right.subject
            && code(&left.relation) == code(&right.relation)
            && code(&left.object) == code(&right.object)
            && left.binders == right.binders
    }) {
        return false;
    }
    // The two return laws orient the value differently (`relation` in the
    // fold block, `object` in the clause law); the value is what matters.
    let tail = |spec: &rheo_reason::spec::Spec| {
        spec.effects
            .iter()
            .rev()
            .find(|effect| effect.kind == "return")
            .map(|effect| {
                if effect.relation == "then" {
                    code(&effect.object)
                } else {
                    code(&effect.relation)
                }
            })
    };
    tail(original) == tail(reread)
}

/// Whether `relation` is the reduction call over `iter` for `op`: the Rust
/// `.iter().copied().sum()`/`.product()`, or TypeScript's
/// `.reduce((a, b) => a + b, …)`.
fn is_reduction(relation: &str, iter: &str, op: &str) -> bool {
    // A value is stated as a quoted span (decision 0180); its text is the code.
    let relation = rheo_reason::adapter::unfence_code(relation);
    let relation = relation.trim();
    let iter = iter.trim();
    let Some(rest) = relation.strip_prefix(iter) else {
        return false;
    };
    match op {
        "sum" => (rest.starts_with(".reduce(") && rest.contains("a + b")) || rest.contains(".sum"),
        "product" => {
            (rest.starts_with(".reduce(") && rest.contains("a * b")) || rest.contains(".product")
        }
        _ => false,
    }
}

/// Two sentences state the same body when their effects agree. The surface
/// wording, the claim text and the span are not the body: `returns 0` and
/// `returns `0`` are one effect, and a translator's canonical sentence may
/// spell a name with fences the user did not type.
/// Whether two operands are the same term. A fenced span's identity is its
/// token stream, not its layout: the writer re-indents a quoted block, so the
/// body it emits states the same sentence with different whitespace.
/// `flatten` collapses whitespace outside quotes, so a string literal's spaces
/// are still data.
fn same_code(left: &str, right: &str) -> bool {
    left == right
        || rheo_reason::prose::flatten(left.trim()) == rheo_reason::prose::flatten(right.trim())
}

fn same_effects(left: &rheo_reason::spec::Spec, right: &rheo_reason::spec::Spec) -> bool {
    left.effects.len() == right.effects.len()
        && left
            .effects
            .iter()
            .zip(&right.effects)
            .all(|(left, right)| {
                // The declaration word (`let`/`const`) is the writer's
                // translation choice, and a user sentence does not carry the
                // emitted form; the essential function is kind/subject/
                // relation/object, compared by term rather than by layout.
                left.kind == right.kind
                    && same_code(&left.subject, &right.subject)
                    && same_code(&left.relation, &right.relation)
                    && same_code(&left.object, &right.object)
            })
}

/// One miss message for every verb that takes a function name. A bare member
/// name is answered with the qualified form the audit printed, never with a
/// dead end; `check`, `optimize`, `edit` and `write` must phrase it alike.
fn not_a_function(file: &Path, source: &str, name: &str) -> String {
    let context = file.display().to_string();
    rheo_code::code_reader::not_a_function(
        rheo_code::code_reader::language_of(file),
        source,
        name,
        &context,
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Same behavior: the crate's tests are the oracle; a failure reverts.
    Refactor,
    /// New behavior: the derived test must pass and `superseded` must fail.
    Change { superseded: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub name: String,
    pub backup: PathBuf,
    pub superseded: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateProposal {
    pub name: String,
    pub proposal: WriteProposal,
    pub superseded: Vec<String>,
}

/// A pure Rust update proposal: the current text and the updated splice.
pub fn propose_update(file: &Path, prompt: &str, mode: &Mode) -> Result<UpdateProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let update = update_request(prompt, &source)?;
    let (start, end) = update.range;
    if start > end || end > source.len() {
        return Err("the update range is outside the file".to_string());
    }
    let crate_dir = crate_root(file)?;
    if matches!(mode, Mode::Refactor) && !covering_test(&crate_dir, &update.name) {
        return Err(format!(
            "no test names `{}`; the refactor has no oracle",
            update.name
        ));
    }
    let mut insert = update.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = match mode {
        Mode::Refactor => format!("{}{}{}", &source[..start], insert, &source[end..]),
        Mode::Change { .. } => format!(
            "{}{}{}{}",
            &source[..start],
            insert,
            update.test,
            &source[end..]
        ),
    };
    let superseded = match mode {
        Mode::Change { superseded } => vec![superseded.clone()],
        Mode::Refactor => Vec::new(),
    };
    Ok(UpdateProposal {
        name: update.name,
        proposal: WriteProposal {
            before: source,
            after: spliced,
            unchanged: false,
        },
        superseded,
    })
}

pub fn apply_update(root: &Path, file: &str, prompt: &str, mode: Mode) -> Result<Applied, String> {
    let path = root.join(file);
    if !path.starts_with(root) {
        return Err("the file is outside the workspace".to_string());
    }
    let source =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let update = update_request(prompt, &source)?;
    let (start, end) = update.range;
    if start > end || end > source.len() {
        return Err("the update range is outside the file".to_string());
    }
    // A refactor is a rewrite with an oracle only if a test names the
    // function. Without one, `cargo test` passes vacuously.
    let crate_dir = crate_root(&path)?;
    if matches!(&mode, Mode::Refactor) && !covering_test(&crate_dir, &update.name) {
        return Err(format!(
            "no test names `{}`; the refactor has no oracle",
            update.name
        ));
    }
    // A replacement that ends with a newline before a remainder that starts
    // with one would add a blank line; the splice keeps the original spacing.
    let mut insert = update.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = match &mode {
        Mode::Refactor => format!("{}{}{}", &source[..start], insert, &source[end..]),
        Mode::Change { .. } => format!(
            "{}{}{}{}",
            &source[..start],
            insert,
            update.test,
            &source[end..]
        ),
    };
    // A second update must not destroy the first backup: keep a numbered
    // family so every step can be undone.
    let backup = backup_path(&path);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(&path, &spliced).map_err(|error| format!("{}: {error}", path.display()))?;
    let outcome = match &mode {
        Mode::Refactor => run_test(&crate_dir, None, None).map(|()| Applied {
            name: update.name.clone(),
            backup: backup.clone(),
            superseded: Vec::new(),
        }),
        Mode::Change { superseded } => {
            let new_test = format!("{}_tests", update.name);
            match run_test(&crate_dir, Some(&new_test), None) {
                Err(reason) => Err(reason),
                Ok(()) => match run_test(&crate_dir, Some(superseded), None) {
                    Ok(()) => Err(format!(
                        "the test `{superseded}` still passes; the behavior did not change"
                    )),
                    Err(_) => Ok(Applied {
                        name: update.name.clone(),
                        backup: backup.clone(),
                        superseded: vec![superseded.clone()],
                    }),
                },
            }
        }
    };
    if outcome.is_err() {
        let _ = std::fs::copy(&backup, &path);
    }
    outcome
}

/// The result of a read-only check: the body re-emits exactly, it does not,
/// or the sentence is outside the declared law.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CheckReport {
    pub exact: Vec<String>,
    pub not_exact: Vec<String>,
    pub refused: Vec<(String, String)>,
    /// Bodies the adapter can see but does not read. A silent omission is not
    /// a pass: the count is part of the report.
    pub unread: Vec<(String, String)>,
    /// Of the exact bodies, the ones whose bytes also match. `exact` is
    /// comment-blind (see `normalize_body`), so a body that keeps its comments
    /// is byte-exact and a body that loses them is not.
    pub byte_exact: usize,
    /// Of the exact-but-not-byte-exact bodies: layout-only (the token stream is
    /// identical, only line breaks or indentation differ) and structural (the
    /// writer reordered or re-split statements).
    pub layout_only: usize,
    /// The body is the same arithmetic term in a canonical spelling (`x * 2`
    /// re-emitted as `2 * x`): one body, not a different one.
    pub canonical: usize,
    pub structural: usize,
    /// Bodies whose printed form differs from the source even though the write
    /// path keeps the source bytes. The writer's layout divergence, measured
    /// without acting on it.
    pub reflowed: usize,
}

/// `check <path>`: explain, project, re-emit, compare — and write nothing.
/// No cargo, no backup: this is the pre-edit and post-edit probe.
/// A set of functions in one module whose sentences are the same body: two
/// names for one program under the laws. Reported, never rewritten: delegation
/// changes an API shape. Duplicates across modules are not reported — two
/// route entry points or two adapters may share a body by design; the
/// meaningful redundancy is two names in one module.
#[derive(Debug, Clone)]
pub struct DuplicateBody {
    pub path: PathBuf,
    pub sentence: String,
    pub names: Vec<String>,
}

/// The same-sentence groups of a TypeScript/JavaScript module set.
pub fn duplicate_ts_bodies(files: &[PathBuf]) -> Vec<DuplicateBody> {
    let mut out = Vec::new();
    for file in files {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let mut by_sentence: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for name in rheo_ts::function_names(&source) {
            let Ok(sentence) = rheo_ts::explain_function(&source, &name) else {
                continue;
            };
            // The owner is not the body: two names with one sentence are one
            // program. The sentence's own words, whitespace-folded, are the
            // identity.
            let body = sentence
                .strip_prefix('`')
                .and_then(|rest| rest.find('`').map(|close| &rest[close + 1..]))
                .unwrap_or(&sentence)
                .trim();
            let key = body.split_whitespace().collect::<Vec<_>>().join(" ");
            if key.is_empty() {
                continue;
            }
            by_sentence.entry(key).or_default().push(name);
        }
        for (sentence, names) in by_sentence {
            if names.len() > 1 {
                out.push(DuplicateBody {
                    path: file.clone(),
                    sentence,
                    names,
                });
            }
        }
    }
    out
}

pub fn check_file(file: &Path) -> Result<CheckReport, String> {
    check_file_lines(file, None)
}

/// A check limited to line ranges (1-based, inclusive) from a diff. A function
/// is in scope when its body intersects one of them.
pub fn check_file_lines(
    file: &Path,
    lines: Option<&[(usize, usize)]>,
) -> Result<CheckReport, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    // The verb asks the adapter, not an extension list: the registry is the
    // one declaration of which languages answer `check`.
    let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
        return Err(format!("{} has no code adapter", file.display()));
    };
    let no_pass = || {
        format!(
            "`check` has no {} pass yet; {}",
            adapter.name,
            adapter.capabilities()
        )
    };
    if !adapter.has(rheo_code::code_reader::Verb::Check) {
        return Err(no_pass());
    }
    match adapter.language {
        Some(rheo_code::code_reader::Language::TypeScript) => check_ts(&source, lines),
        Some(rheo_code::code_reader::Language::Rust) => check_rust(&source, lines),
        Some(rheo_code::code_reader::Language::Python) => check_py(&source, lines),
        // A `Check` verb with no dispatch is a registry error, not a crash:
        // refuse it with the same true clause.
        _ => Err(no_pass()),
    }
}

fn line_of(source: &str, at: usize) -> usize {
    source[..at].bytes().filter(|byte| *byte == b'\n').count() + 1
}

fn in_scope(source: &str, start: usize, end: usize, lines: Option<&[(usize, usize)]>) -> bool {
    let Some(lines) = lines else {
        return true;
    };
    let (first, last) = (line_of(source, start), line_of(source, end));
    lines.iter().any(|(from, to)| first <= *to && last >= *from)
}

fn check_rust(source: &str, lines: Option<&[(usize, usize)]>) -> Result<CheckReport, String> {
    let mut report = CheckReport::default();
    for name in rheo_reason::code_source::library_function_names(source) {
        let Some(slice) = rheo_reason::code_source::function_slice(source, &name) else {
            continue;
        };
        let Some(at) = source.find(slice) else {
            continue;
        };
        let Some(open) = slice.find('{') else {
            continue;
        };
        let Some(close) = slice.rfind('}') else {
            continue;
        };
        if !in_scope(source, at, at + close, lines) {
            continue;
        }
        let body = &slice[open + 1..close];
        let made = rheo_rust::code_prose::explain_function(slice)
            .and_then(|explanation| {
                rheo_reason::spec::project_prose("body", &explanation)
                    .map(|spec| (spec, explanation))
            })
            .and_then(|(spec, explanation)| {
                rheo_rust::synth_with(&spec, Some(slice[..open].trim()))
                    .map(|made| (made, explanation, spec))
            });
        match made {
            Ok((made, explanation, spec)) => {
                let current = normalize_body(body);
                let emitted = normalize_body(&made.body);
                if current == emitted {
                    // The write path is a patch over the source, not a reprint:
                    // if the patch leaves the text as it was, the body is
                    // byte-exact even though the printed form differs.
                    if patch_text(body.trim(), made.body.trim()).as_deref() == Some(body.trim()) {
                        report.byte_exact += 1;
                    } else if squeezed(body) == squeezed(&made.body) {
                        report.layout_only += 1;
                    } else {
                        report.structural += 1;
                    }
                    // The writer's own text, before the patch keeps the source:
                    // a body it would have reflowed is reported, not churned.
                    if body.trim() != made.body.trim() {
                        report.reflowed += 1;
                    }
                    report.exact.push(name);
                } else if rheo_reason::adapter::SpannedTerm::same_term(body, &made.body) {
                    // One term, canonically spelled: the writer's commutative
                    // order is not a different body.
                    report.canonical += 1;
                    report.exact.push(name);
                } else if spec
                    .effects
                    .iter()
                    .any(|effect| matches!(effect.kind, "fold" | "loop_sum" | "loop_product"))
                {
                    // A loop the projector reads as a reduction: the writer's
                    // canonical body is the fold, one body in two spellings.
                    report.canonical += 1;
                    report.exact.push(name);
                } else if rheo_rust::code_prose::explain_function(&made.source).is_ok_and(|again| {
                    // 0172's law, projected to Rust: a rewrite whose sentence
                    // round-trips is a spelling of it (`collect::<T>()` versus
                    // the return type's `collect()`).
                    !sentence_body(&explanation).is_empty()
                        && sentence_body(&explanation) == sentence_body(&again)
                }) {
                    report.canonical += 1;
                    report.exact.push(name);
                } else {
                    if std::env::var_os("RHEO_CHECK_DETAIL").is_some() {
                        // The first normalized divergence, as `check_py` prints
                        // it: a pair whose heads look identical hides its cause
                        // in the tail, and the index is what names the law.
                        let at = current
                            .bytes()
                            .zip(emitted.bytes())
                            .position(|(a, b)| a != b)
                            .unwrap_or(current.len().min(emitted.len()));
                        let low = at.saturating_sub(50);
                        let high = (at + 60).min(current.len());
                        let made_high = (at + 60).min(emitted.len());
                        eprintln!(
                            "DIAG {name}: norms differ at {at}\n  CUR {:?}\n  EMI {:?}",
                            &current[low..high],
                            &emitted[low..made_high]
                        );
                    }
                    report.not_exact.push(name);
                }
            }
            Err(reason) => report.refused.push((name, reason)),
        }
    }
    Ok(report)
}

/// A sentence without its leading `` `name` `` prefix or its signature line.
/// A method re-read under its bare name states the same body, and the name is
/// not the body.
fn sentence_body(sentence: &str) -> &str {
    let body = sentence.split("\n  signature:").next().unwrap_or(sentence);
    if let Some(rest) = body.strip_prefix('`')
        && let Some(end) = rest.find('`')
    {
        return rest[end + 1..].trim_start_matches([',', ':', ' ']);
    }
    body
}

fn check_py(source: &str, lines: Option<&[(usize, usize)]>) -> Result<CheckReport, String> {
    let mut report = CheckReport::default();
    let names = rheo_py::function_names(source);
    // A file that spells functions but yields no body is a refusal, not a
    // clean pass: a scan that reads nothing is not a pass (law 19).
    if names.is_empty() && rheo_py::declares_a_function(source) {
        report.refused.push((
            "<file>".to_string(),
            "the file names functions but none was read".to_string(),
        ));
        return Ok(report);
    }
    for name in names {
        let Some((start, end)) = rheo_py::function_range(source, &name) else {
            report.refused.push((
                name,
                "the printer named a body its own range cannot find".to_string(),
            ));
            continue;
        };
        if !in_scope(source, start, end, lines) {
            continue;
        }
        // The printed name carries its owner and decorator; the writer emits
        // the source's own `def` spelling.
        let bare = rheo_py::bare_name(&name).to_string();
        let made = rheo_py::explain_function(source, &name).and_then(|explanation| {
            let spec = rheo_reason::spec::project_prose("body", &explanation)?;
            let params = rheo_py::function_params(source, &name)
                .ok_or_else(|| "the function has no parameter list".to_string())?;
            let ret = rheo_py::function_return(source, &name);
            let made = rheo_py::synthesize_spec_with(
                &bare,
                &params,
                ret.as_deref(),
                rheo_py::is_async(source, &name),
                &spec,
            )?;
            Ok((spec, made))
        });
        match made {
            Ok((spec, made)) => {
                // A comment on the `def` line is the signature's own note: the
                // sentence does not carry it, so the writer keeps the source's.
                let current = rheo_py::own_text(source, start, end);
                let made = rheo_py::with_header_comment(
                    &made.source,
                    rheo_py::header_comment(&current).as_deref(),
                );
                let current_norm = rheo_py::normalize_source(&current);
                let made_norm = rheo_py::normalize_source(&made);
                if std::env::var_os("RHEO_CHECK_DETAIL").is_some() {
                    if current_norm == made_norm {
                        eprintln!(
                            "DIAG {name}: norms equal, {} vs {} bytes",
                            current.len(),
                            made.len()
                        );
                    } else {
                        let at = current_norm
                            .bytes()
                            .zip(made_norm.bytes())
                            .position(|(a, b)| a != b)
                            .unwrap_or(current_norm.len().min(made_norm.len()));
                        let low = at.saturating_sub(50);
                        let high = (at + 60).min(current_norm.len());
                        let made_high = (at + 60).min(made_norm.len());
                        eprintln!(
                            "DIAG {name}: norms differ at {at}\n  CUR {:?}\n  EMI {:?}\n  TAIL {:?}",
                            &current_norm[low..high],
                            &made_norm[low..made_high],
                            &made[made.len().saturating_sub(90)..]
                        );
                    }
                }
                if made_norm == current_norm {
                    if made.trim() == rheo_py::own_text(source, start, end).trim() {
                        report.byte_exact += 1;
                    } else {
                        report.layout_only += 1;
                    }
                    report.exact.push(name);
                } else if spec
                    .effects
                    .iter()
                    .any(|effect| matches!(effect.kind, "fold" | "loop_sum" | "loop_product"))
                {
                    // The source is a loop the projector reads as a reduction;
                    // the writer's canonical body is `sum(...)`. One body, two
                    // spellings.
                    report.canonical += 1;
                    report.exact.push(name);
                } else {
                    // The written body states the same sentence: the rewrite is
                    // a spelling of it (`elif` for a chain of exiting guards, a
                    // layout change), so nothing was lost. A body whose sentence
                    // changed is not canonical and stays not-exact.
                    let original = rheo_py::explain_function(source, &name).unwrap_or_default();
                    let canonical = rheo_py::explain_function(&made, &bare).is_ok_and(|again| {
                        !sentence_body(&original).is_empty()
                            && sentence_body(&original) == sentence_body(&again)
                    });
                    if canonical {
                        report.canonical += 1;
                        report.exact.push(name);
                    } else {
                        if std::env::var_os("RHEO_CHECK_DETAIL").is_some() {
                            eprintln!(
                                "{name}\n current: {}\n emitted: {}",
                                rheo_py::normalize_source(&rheo_py::own_text(source, start, end)),
                                rheo_py::normalize_source(&made)
                            );
                        }
                        report.not_exact.push(name);
                    }
                }
            }
            Err(reason) => report.refused.push((name, reason)),
        }
    }
    Ok(report)
}

/// Whether two slices explain to the same sentence. The explanation is the
/// claim; a brace, an optional terminator, or another spelling it does not
/// carry is form, not a second body.
fn same_claim(source: &str, made: &str, name: &str) -> bool {
    let Ok(before) = rheo_ts::explain_slice(source, name) else {
        return false;
    };
    let Ok(after) = rheo_ts::explain_slice(made, name) else {
        return false;
    };
    before == after
}

fn check_ts(source: &str, lines: Option<&[(usize, usize)]>) -> Result<CheckReport, String> {
    let mut report = CheckReport::default();
    let names = rheo_ts::function_names(source);
    // A file that spells functions but yields no body is a refusal, not a
    // clean pass: a scan that reads nothing is not a pass (law 19).
    if names.is_empty() && rheo_ts::declares_a_function(source) {
        // A declaration source (`.d.ts`) spells signatures, not bodies: there
        // is nothing to read, so it is a skip and not a failed read.
        if rheo_ts::declarations_only(source) {
            return Ok(report);
        }
        // A same-line repeat is a body known by name but not bound to either
        // call: report it by name, not as a silent zero.
        let collisions = rheo_ts::name_collisions(source);
        if !collisions.is_empty() {
            report.refused.extend(collisions);
            return Ok(report);
        }
        report.refused.push((
            "<file>".to_string(),
            "the file names functions but none was read".to_string(),
        ));
        return Ok(report);
    }
    for name in names {
        let Some((start, end)) = rheo_ts::function_range(source, &name) else {
            continue;
        };
        if !in_scope(source, start, end, lines) {
            continue;
        }
        let slice = &source[start..end];
        let site = rheo_ts::call_site(source, &name);
        let made = rheo_ts::explain_function(source, &name).and_then(|explanation| {
            rheo_reason::spec::project_prose("body", &explanation).and_then(|spec| {
                let made = match &site {
                    // A callable is written as its call: the source's own
                    // arguments stay, and only the callback's body is emitted.
                    Some(site) => site.synthesize(&spec, source)?,
                    None => {
                        let header = rheo_ts::function_header(slice)
                            .ok_or_else(|| "the function has no body".to_string())?;
                        ts_synth(&spec, &header, source, slice)?
                    }
                };
                Ok((made, explanation, spec))
            })
        });
        match made {
            // The whole function is the comparison: a TypeScript body may be
            // a bare expression while the source keeps its `return`.
            Ok((made, _, spec)) => {
                if rheo_ts::normalize_body(&made.source) == rheo_ts::normalize_body(slice) {
                    if patch_text(slice.trim(), made.source.trim()).as_deref() == Some(slice.trim())
                    {
                        report.byte_exact += 1;
                    } else if rheo_ts::squeeze(slice) == rheo_ts::squeeze(&made.source) {
                        report.layout_only += 1;
                    } else {
                        report.structural += 1;
                    }
                    report.exact.push(name);
                } else if rheo_ts::squeeze(slice) == rheo_ts::squeeze(&made.source) {
                    // Token-identical, layout different: a minified source
                    // writes `function f(a){` where the writer writes
                    // `function f(a) {`. The body is the same body.
                    report.layout_only += 1;
                    report.exact.push(name);
                } else if rheo_ts::canonical_body(&made.source) == rheo_ts::canonical_body(slice) {
                    // One body, two spellings: a `var`/`let` declaration word
                    // or a trailing comma before `}`. The writer states the
                    // canonical spelling; the source's is optional punctuation.
                    report.canonical += 1;
                    report.exact.push(name);
                } else if spec
                    .effects
                    .iter()
                    .any(|effect| matches!(effect.kind, "fold" | "loop_sum" | "loop_product"))
                {
                    // A loop the projector reads as a reduction: the writer's
                    // canonical body is the fold; one body, two spellings.
                    report.canonical += 1;
                    report.exact.push(name);
                } else if same_claim(slice, &made.source, &name) {
                    // Two spellings say the same thing: the sentence is the
                    // claim, so a brace the writer adds around a single arm is
                    // form, not a different body.
                    report.canonical += 1;
                    report.exact.push(name);
                } else {
                    if std::env::var_os("RHEO_CHECK_DETAIL").is_some() {
                        eprintln!(
                            "{name}
 current: {}
 emitted: {}",
                            rheo_ts::normalize_body(slice),
                            rheo_ts::normalize_body(&made.source)
                        );
                    }
                    report.not_exact.push(name);
                }
            }
            Err(reason) => report.refused.push((name, reason)),
        }
    }
    // A body the adapter can see but cannot read is reported, not skipped.
    report.unread = rheo_ts::unread_names(source);
    Ok(report)
}

/// `undo <path>`: restore the newest numbered backup and leave it in place,
/// so a second undo steps further back.
pub fn undo_file(file: &Path) -> Result<PathBuf, String> {
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut newest = file.with_file_name(format!("{name}.rheo-backup"));
    if !newest.exists() {
        return Err(format!("no backup for {}", file.display()));
    }
    for index in 1u32.. {
        let candidate = file.with_file_name(format!("{name}.rheo-backup.{index}"));
        if !candidate.exists() {
            break;
        }
        newest = candidate;
    }
    std::fs::copy(&newest, file).map_err(|error| format!("{}: {error}", file.display()))?;
    // A backup is consumed by an undo, so a second undo steps further back.
    let _ = std::fs::remove_file(&newest);
    Ok(newest)
}

/// `edit <path>:<fn> with "<old>" -> "<new>"`: replace one clause of the
/// reader's own sentence and return the pure proposal.
pub fn propose_edit_rust(
    file: &Path,
    name: &str,
    old: &str,
    new: &str,
) -> Result<WriteProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let slice = rheo_reason::code_source::function_slice(&source, name)
        .ok_or_else(|| not_a_function(file, &source, name))?;
    let sentence = rheo_rust::code_prose::explain_function(slice)?;
    let (old, new) = edit_clause(&sentence, old, new)?;
    let edited = sentence.replacen(&old, &new, 1);
    // Name a no-op: the canonical body may already be the file's body.
    if let Ok(spec) = rheo_reason::spec::project_prose("write", &edited)
        && let Some(open) = slice.find('{')
        && let Ok(made) = rheo_rust::synth_with(&spec, Some(slice[..open].trim()))
    {
        let close = slice.rfind('}').unwrap_or(slice.len());
        let current = rheo_reason::code_source::normalize_code(&slice[open + 1..close]);
        if rheo_reason::code_source::normalize_code(&made.body) == current {
            return Ok(WriteProposal {
                before: source.clone(),
                after: source,
                unchanged: true,
            });
        }
    }
    if std::env::var_os("RHEO_PROJECT_TRACE").is_some() {
        eprintln!("trace sentence: {edited}");
        if let Ok(spec) = rheo_reason::spec::project_prose("write", &edited) {
            let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
            eprintln!("trace kinds: {kinds:?}");
            for effect in &spec.effects {
                eprintln!(
                    "  {} | {} | {} | {}",
                    effect.kind, effect.subject, effect.relation, effect.object
                );
            }
        }
    }
    propose_rust_write(file, name, Some(&edited), false)
}

/// `edit <path>:<fn> with "<old>" -> "<new>"`: apply the Rust proposal and
/// gate it by the crate's tests.
pub fn edit_rust(file: &Path, name: &str, old: &str, new: &str) -> Result<WriteReport, String> {
    let proposal = propose_edit_rust(file, name, old, new)?;
    if proposal.unchanged {
        return Ok(WriteReport {
            name: name.to_string(),
            backup: file.to_path_buf(),
            unchanged: true,
            preexisting: Vec::new(),
        });
    }
    let source = proposal.before;
    let spliced = proposal.after;
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    let report = |preexisting: Vec<String>| WriteReport {
        name: name.to_string(),
        backup: backup.clone(),
        unchanged: false,
        preexisting,
    };
    match cargo_test_failures(file) {
        Ok(failures) if failures.is_empty() => Ok(report(Vec::new())),
        Ok(failures) => {
            std::fs::write(file, &source)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let baseline = cargo_test_failures(file).unwrap_or_default();
            std::fs::write(file, &spliced)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let new_failures: Vec<String> = failures
                .iter()
                .filter(|name| !baseline.contains(*name))
                .cloned()
                .collect();
            if new_failures.is_empty() {
                Ok(report(failures.into_iter().collect()))
            } else {
                let _ = std::fs::copy(&backup, file);
                Err(format!(
                    "edit reverted: new failing tests: {}",
                    new_failures.join(", ")
                ))
            }
        }
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("edit reverted: {reason}"))
        }
    }
}

/// The `old`/`new` a sentence actually carries. A prompt may still be written
/// in the pre-compound wording (`sets t to t + v`), which now reads as a plain
/// assignment: on a miss, retry it as `adds v to t` and read the replacement
/// the same way, so one edit keeps the compound form.
fn edit_clause(sentence: &str, old: &str, new: &str) -> Result<(String, String), String> {
    if sentence.matches(old).count() == 1 {
        return Ok((old.to_string(), new.to_string()));
    }
    if let Some(compound) = compound_from_sets(old)
        && sentence.matches(&compound).count() == 1
    {
        let new = compound_from_sets(new).unwrap_or_else(|| new.to_string());
        return Ok((compound, new));
    }
    Err(format!(
        "the clause `{old}` occurs {} times in: {sentence}",
        sentence.matches(old).count()
    ))
}

/// `sets `t` to `t + v`` in the older wording is `adds `v` to `t`` in the
/// current one. The sentence builder is the reader's, so an edit prompt cannot
/// drift from the vocabulary the seam holds.
fn compound_from_sets(clause: &str) -> Option<String> {
    let rest = clause.trim().strip_prefix("sets ")?;
    let (target, value) = rest.split_once(" to ")?;
    let target = unfence(target);
    if target.is_empty() {
        return None;
    }
    let value = unfence(value);
    let (left, rest) = value.split_once(' ')?;
    if unfence(left) != target {
        return None;
    }
    let (symbol, right) = rest.trim_start().split_once(' ')?;
    let op = match symbol {
        "+" => "+=",
        "-" => "-=",
        "*" => "*=",
        "/" => "/=",
        _ => return None,
    };
    let right = right.trim();
    if right.is_empty() {
        return None;
    }
    rheo_reason::adapter::compound_place_clause(target, op, right)
}

/// Strip one code fence: a leading and a trailing run of backticks.
fn unfence(text: &str) -> &str {
    let text = text.trim();
    let open = text.find(|ch| ch != '`').unwrap_or(text.len());
    if open == 0 {
        return text;
    }
    let rest = &text[open..];
    let close = rest.rfind(|ch| ch != '`').map(|at| at + 1).unwrap_or(0);
    rest[..close].trim()
}

/// `edit` for TypeScript: one clause of the reader's sentence, as a pure
/// before/after proposal.
pub fn propose_edit_ts(
    file: &Path,
    name: &str,
    old: &str,
    new: &str,
) -> Result<WriteProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let _package = package_root(file)?;
    let sentence = rheo_ts::explain_function(&source, name)?;
    let (old, new) = edit_clause(&sentence, old, new)?;
    let edited = sentence.replacen(&old, &new, 1);
    let (start, end) = rheo_ts::function_range(&source, name)
        .ok_or_else(|| not_a_function(file, &source, name))?;
    let slice = &source[start..end];
    let header = rheo_ts::function_header(slice).ok_or_else(|| format!("`{name}` has no body"))?;
    let spec = rheo_reason::spec::project_prose("write", &edited)?;
    let made =
        ts_synth(&spec, &header, &source, slice).map_err(|reason| format!("{name}: {reason}"))?;
    let mut spliced = source.clone();
    spliced.replace_range(start..end, made.source.trim_end_matches('\n'));
    Ok(WriteProposal {
        before: source,
        after: spliced,
        unchanged: false,
    })
}

/// `edit` for TypeScript: apply the proposal through the package's tests.
pub fn edit_ts(file: &Path, name: &str, old: &str, new: &str) -> Result<WriteReport, String> {
    let proposal = propose_edit_ts(file, name, old, new)?;
    let source = proposal.before;
    let spliced = proposal.after;
    let package = package_root(file)?;
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    let report = |preexisting: Vec<String>| WriteReport {
        name: name.to_string(),
        backup: backup.clone(),
        unchanged: false,
        preexisting,
    };
    match node_test_failures(&package) {
        Ok(failures) if failures.is_empty() => Ok(report(Vec::new())),
        Ok(failures) => {
            std::fs::write(file, &source)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let baseline = node_test_failures(&package).unwrap_or_default();
            std::fs::write(file, &spliced)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let new_failures: Vec<String> = failures
                .iter()
                .filter(|name| !baseline.contains(*name))
                .cloned()
                .collect();
            if new_failures.is_empty() {
                Ok(report(failures.into_iter().collect()))
            } else {
                let _ = std::fs::copy(&backup, file);
                Err(format!(
                    "edit reverted: new failing tests: {}",
                    new_failures.join(", ")
                ))
            }
        }
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("edit reverted: {reason}"))
        }
    }
}

/// `lib.rs.rheo-backup`, then `lib.rs.rheo-backup.1`, `.2`, … so an earlier
/// undo point is never overwritten, and two files that share a stem
/// (`utils.mjs`, `utils.cjs`) keep separate backups.
pub fn backup_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let first = path.with_file_name(format!("{name}.rheo-backup"));
    if !first.exists() {
        return first;
    }
    for index in 1u32.. {
        let candidate = path.with_file_name(format!("{name}.rheo-backup.{index}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!("a free backup index")
}

/// The TypeScript guarded apply: synthesize, replace the named function,
/// back it up, run `node --test` in the nearest package, and revert on a
/// failure. The oracle is the user's own tests.
/// A pure TypeScript update proposal: synthesize and splice before testing.
pub fn propose_apply_update_ts(file: &Path, prompt: &str) -> Result<UpdateProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let generated = rheo_ts::synthesize(prompt)?;
    let (start, end) = rheo_ts::function_range(&source, &generated.name)
        .ok_or_else(|| format!("no function `{}` in the file", generated.name))?;
    let package = package_root(file)?;
    if !ts_covering_test(&package, &generated.name) {
        return Err(format!(
            "no test names `{}`; the update has no oracle",
            generated.name
        ));
    }
    let mut insert = generated.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = format!("{}{}{}", &source[..start], insert, &source[end..]);
    Ok(UpdateProposal {
        name: generated.name,
        proposal: WriteProposal {
            before: source,
            after: spliced,
            unchanged: false,
        },
        superseded: Vec::new(),
    })
}

pub fn apply_update_ts(root: &Path, file: &str, prompt: &str) -> Result<Applied, String> {
    let path = root.join(file);
    // A relative path may not escape the workspace; an absolute one is the
    // user's explicit target.
    if !Path::new(file).is_absolute() && !path.starts_with(root) {
        return Err("the file is outside the workspace".to_string());
    }
    let source =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let generated = rheo_ts::synthesize(prompt)?;
    let (start, end) = rheo_ts::function_range(&source, &generated.name)
        .ok_or_else(|| format!("no function `{}` in the file", generated.name))?;
    let package = package_root(&path)?;
    if !ts_covering_test(&package, &generated.name) {
        return Err(format!(
            "no test names `{}`; the update has no oracle",
            generated.name
        ));
    }
    let mut insert = generated.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = format!("{}{}{}", &source[..start], insert, &source[end..]);
    let backup = backup_path(&path);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(&path, &spliced).map_err(|error| format!("{}: {error}", path.display()))?;
    match run_ts_tests(&package) {
        Ok(()) => Ok(Applied {
            name: generated.name,
            backup,
            superseded: Vec::new(),
        }),
        Err(reason) => {
            let _ = std::fs::copy(&backup, &path);
            Err(reason)
        }
    }
}

/// Refactor a TypeScript function from its own explanation: the file's
/// sentence is projected to a spec and re-emitted with the file's header. The
/// package's tests are the oracle; a failure restores the numbered backup.
/// A pure TypeScript refactor proposal from the function's own explanation.
pub fn propose_refactor_ts(file: &Path, name: &str) -> Result<WriteProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let (start, end) = rheo_ts::function_range(&source, name)
        .ok_or_else(|| format!("no function `{name}` in the file"))?;
    let slice = &source[start..end];
    if rheo_ts::is_callable(&source, name) {
        return Err(format!(
            "{name}: a callable is refactored through its call, not a declaration"
        ));
    }
    let header = rheo_ts::function_header(slice).ok_or("the function has no body")?;
    let prose = rheo_ts::explain_slice(slice, name)?;
    let spec = rheo_reason::spec::project_prose("update", &prose)?;
    let generated = ts_synth(&spec, &header, &source, slice)?;
    let package = package_root(file)?;
    if !ts_covering_test(&package, name) {
        return Err(format!(
            "no test names `{name}`; the refactor has no oracle"
        ));
    }
    let mut insert = generated.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = format!("{}{}{}", &source[..start], insert, &source[end..]);
    Ok(WriteProposal {
        before: source,
        after: spliced,
        unchanged: false,
    })
}

pub fn refactor_ts(root: &Path, file: &str, name: &str) -> Result<Applied, String> {
    let path = root.join(file);
    if !Path::new(file).is_absolute() && !path.starts_with(root) {
        return Err("the file is outside the workspace".to_string());
    }
    let source =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let (start, end) = rheo_ts::function_range(&source, name)
        .ok_or_else(|| format!("no function `{name}` in the file"))?;
    let slice = &source[start..end];
    if rheo_ts::is_callable(&source, name) {
        return Err(format!(
            "{name}: a callable is refactored through its call, not a declaration"
        ));
    }
    let header = rheo_ts::function_header(slice).ok_or("the function has no body")?;
    // The slice is already bounded, so explain it directly: a class member's
    // slice carries no class, and its qualified name is only resolvable here.
    let prose = rheo_ts::explain_slice(slice, name)?;
    let spec = rheo_reason::spec::project_prose("update", &prose)?;
    let generated = ts_synth(&spec, &header, &source, slice)?;
    let package = package_root(&path)?;
    // A refactor is a rewrite with an oracle only if a test names the
    // function; without one, the test run is vacuous.
    if !ts_covering_test(&package, name) {
        return Err(format!(
            "no test names `{name}`; the refactor has no oracle"
        ));
    }
    let mut insert = generated.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = format!("{}{}{}", &source[..start], insert, &source[end..]);
    let backup = backup_path(&path);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(&path, &spliced).map_err(|error| format!("{}: {error}", path.display()))?;
    match run_ts_tests(&package) {
        Ok(()) => Ok(Applied {
            name: name.to_string(),
            backup,
            superseded: Vec::new(),
        }),
        Err(reason) => {
            let _ = std::fs::copy(&backup, &path);
            Err(reason)
        }
    }
}

/// The text with every non-code byte blanked: comments, strings, char
/// literals, and raw strings become spaces (newlines kept). A covering test
/// is a call in code, not a name in prose about a call.
fn masked_code(text: &str) -> String {
    let mask = rheo_reason::code_source::code_mask(text);
    let mut out = String::with_capacity(text.len());
    for (at, ch) in text.char_indices() {
        if mask.get(at).copied().unwrap_or(false) {
            out.push(ch);
        } else if ch == '\n' {
            out.push('\n');
        } else {
            out.push(' ');
        }
    }
    out
}

/// Does masked code call `name`? The identifier must start at a boundary, so
/// `my_target(` does not cover `target`, and a turbofish call
/// (`target::<u64>(...)`) counts.
fn names_call(code: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    for needle in [
        format!("{name}("),
        format!("{name} ("),
        format!("{name}::<"),
    ] {
        let mut from = 0;
        while let Some(rel) = code[from..].find(&needle) {
            let at = from + rel;
            let boundary = at == 0
                || !code.as_bytes()[at - 1].is_ascii_alphanumeric()
                    && code.as_bytes()[at - 1] != b'_';
            if boundary {
                return true;
            }
            from = at + 1;
        }
    }
    false
}

/// Does a test name `name`? The crate's `tests/` files and the
/// `#[cfg(test)]` regions of its sources are scanned in masked code: a plain
/// source mention, a comment, or a string is not a test.
fn covering_test(crate_dir: &Path, name: &str) -> bool {
    let mentions = |text: &str| names_call(&masked_code(text), name);
    let mut sources = Vec::new();
    collect_rs(&crate_dir.join("src"), &mut sources);
    for file in &sources {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for region in cfg_test_regions(&text) {
            if mentions(region) {
                return true;
            }
        }
    }
    let mut integration = Vec::new();
    collect_rs(&crate_dir.join("tests"), &mut integration);
    integration.iter().any(|file| {
        std::fs::read_to_string(file)
            .map(|text| mentions(&text))
            .unwrap_or(false)
    })
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if rheo_code::code_reader::skipped_dir(name) {
                continue;
            }
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn cfg_test_regions(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(at) = text[from..].find("#[cfg(test)]") {
        let at = from + at;
        from = at + "#[cfg(test)]".len();
        let Some(open) = text[at..].find('{') else {
            continue;
        };
        let open = at + open;
        let Some(close) = matching_brace(text, open) else {
            continue;
        };
        out.push(&text[at..=close]);
        from = close + 1;
    }
    out
}

/// A `*.test.ts`/`*.spec.ts` under the package must name the function.
/// The callee classes a TypeScript file declares in the doc block directly
/// above a function: `@pure` is the one explicit marker. No marker is
/// `Unknown`, never pure.
/// The callee classes a Rust file declares in the doc block directly above a
/// function: `# Effects: pure`, the convention that sits beside `# Safety`
/// and `# Panics`. No marker is `Unknown`, never pure.
/// The class a declaration's doc block states: idempotent first, then pure.
/// No marker is `None`; an inferred closed body is the caller's fallback.
fn declared_class(prefix: &str) -> Option<rheo_reason::effect::Class> {
    if doc_block_marks(prefix, "@idempotent") || doc_block_marks(prefix, "# effects: idempotent") {
        Some(rheo_reason::effect::Class::IDEMPOTENT)
    } else if doc_block_marks(prefix, "@pure") || doc_block_marks(prefix, "# effects: pure") {
        Some(rheo_reason::effect::Class::PURE)
    } else {
        None
    }
}

/// The classes a crate declares once and with one class. A second declaration
/// of a name makes it `Unknown`, for the same reason two locals do.
fn declared_crate_classes_rust(crate_dir: &Path) -> rheo_reason::effect::Declared {
    let mut files = Vec::new();
    collect_crate_rs(crate_dir, &mut files);
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut declared: std::collections::BTreeMap<String, rheo_reason::effect::Class> =
        std::collections::BTreeMap::new();
    for file in files {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        for name in rheo_reason::code_source::library_function_names(&source) {
            let Some(slice) = rheo_reason::code_source::function_slice(&source, &name) else {
                continue;
            };
            let Some(at) = source.find(slice) else {
                continue;
            };
            let class = declared_class(&source[..at]).unwrap_or_else(|| {
                if body_of_rust(slice).is_some_and(rheo_reason::effect::closed_body_is_pure) {
                    rheo_reason::effect::Class::PURE
                } else {
                    rheo_reason::effect::Class::Unknown
                }
            });
            *seen.entry(name.clone()).or_default() += 1;
            declared.insert(name, class);
        }
    }
    known_classes(seen, declared)
}

/// The crate-wide facts a Rust file run needs: the declared classes and the
/// text that may name a covering test. A directory pass builds one per crate;
/// rebuilding it for every file made the scan O(files x functions x crate) and
/// a 120-file crate could not finish in ten minutes.
pub struct CrateContext {
    crate_dir: PathBuf,
    classes: rheo_reason::effect::Declared,
    test_text: Vec<(TestScope, String)>,
    /// The policy's `test` command (8.3); `None` uses `cargo test`.
    test_command: Option<String>,
}

/// Where a covering test lives: the crate's lib unit tests, or one integration
/// test binary. Running the covering scope is the write oracle; the whole crate
/// also runs unrelated flaky tests.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TestScope {
    Lib,
    Integration(String),
}

impl CrateContext {
    pub fn build(file: &Path) -> Result<Self, String> {
        Self::build_with(file, None)
    }

    /// Build a context with the policy's declared test command.
    pub fn build_with(file: &Path, test_command: Option<String>) -> Result<Self, String> {
        let crate_dir = crate_root(file)?;
        let classes = declared_crate_classes_rust(&crate_dir);
        let mut sources = Vec::new();
        collect_rs(&crate_dir.join("src"), &mut sources);
        let mut test_text = Vec::new();
        for file in &sources {
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            for region in cfg_test_regions(&text) {
                test_text.push((TestScope::Lib, masked_code(region)));
            }
        }
        let mut integration = Vec::new();
        collect_rs(&crate_dir.join("tests"), &mut integration);
        for file in &integration {
            if let Ok(text) = std::fs::read_to_string(file) {
                let stem = file
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("tests")
                    .to_string();
                test_text.push((TestScope::Integration(stem), masked_code(&text)));
            }
        }
        Ok(Self {
            crate_dir,
            classes,
            test_text,
            test_command,
        })
    }

    /// The crate root this context was built for.
    pub fn dir(&self) -> &Path {
        &self.crate_dir
    }

    /// The same covering rule as `covering_test`, over the masked text
    /// prepared once at build time.
    fn covers(&self, name: &str) -> bool {
        self.covering_scope(name).is_some()
    }

    /// The test scope whose masked code calls `name`. The scope is the
    /// oracle: a unit-covered function runs the lib tests, an
    /// integration-covered one runs that test binary, never the whole crate.
    fn covering_scope(&self, name: &str) -> Option<TestScope> {
        self.test_text
            .iter()
            .find(|(_, text)| names_call(text, name))
            .map(|(scope, _)| scope.clone())
    }

    /// The covering-suite oracle used by the shared `ChangePlan` writer.
    pub fn covering_oracle(&self, names: &[String]) -> Result<(), String> {
        let mut scopes: Vec<TestScope> = names
            .iter()
            .filter_map(|name| self.covering_scope(name))
            .collect();
        scopes.sort_by_key(|scope| format!("{scope:?}"));
        scopes.dedup();
        if scopes.is_empty() {
            run_test(&self.crate_dir, None, self.test_command.as_deref())
        } else {
            scopes.iter().try_for_each(|scope| {
                run_test_scope(&self.crate_dir, scope, self.test_command.as_deref())
            })
        }
    }

    pub fn oracle_label(&self, names: &[String]) -> String {
        if let Some(command) = &self.test_command {
            return command.clone();
        }
        let mut scopes: Vec<TestScope> = names
            .iter()
            .filter_map(|name| self.covering_scope(name))
            .collect();
        scopes.sort_by_key(|scope| format!("{scope:?}"));
        scopes.dedup();
        if scopes.is_empty() {
            return "cargo test --quiet".to_string();
        }
        let parts: Vec<String> = scopes
            .iter()
            .map(|scope| match scope {
                TestScope::Lib => {
                    if self.crate_dir.join("src/lib.rs").is_file() {
                        "--lib".to_string()
                    } else {
                        "--bins".to_string()
                    }
                }
                TestScope::Integration(bin) => format!("--test {bin}"),
            })
            .collect();
        format!("cargo test --quiet {}", parts.join(" "))
    }
}

/// The crate root above a file, for the directory pass to key its contexts.
pub fn crate_of(file: &Path) -> Option<PathBuf> {
    crate_root(file).ok()
}

/// A crate walk that skips build output and hidden directories.
fn collect_crate_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if rheo_code::code_reader::skipped_dir(name) {
                continue;
            }
            collect_crate_rs(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The classes one Rust file may rely on: its own declarations plus names it
/// imports by an explicit `crate`/`super`/`self` path. A bare `std` or external
/// path stays `Unknown`: the body is not in this crate.
fn file_classes_rust(
    source: &str,
    crate_classes: &rheo_reason::effect::Declared,
) -> rheo_reason::effect::Declared {
    use rheo_reason::effect::CalleeClass;
    let mut classes = declared_rust_classes(source);
    let local: std::collections::BTreeSet<String> =
        rheo_reason::code_source::library_function_names(source)
            .into_iter()
            .collect();
    for (original, alias) in imported_rust_names(source) {
        if local.contains(&alias) {
            continue;
        }
        let class = crate_classes.class(&original);
        if class.is_pure() || class.is_idempotent() {
            classes.insert(alias, class);
        }
    }
    classes
}

/// The `(original, local)` pairs a file imports by an explicit crate path.
fn imported_rust_names(source: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in source.lines() {
        let text = line.trim();
        let Some(rest) = text.strip_prefix("use ") else {
            continue;
        };
        let path = rest.trim_end_matches(';').trim();
        if !(path.starts_with("crate::")
            || path.starts_with("super::")
            || path.starts_with("self::"))
        {
            continue;
        }
        let items: Vec<&str> = if let Some(open) = path.find('{') {
            let close = path.rfind('}').unwrap_or(path.len());
            path[open + 1..close]
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .collect()
        } else {
            vec![path.rsplit("::").next().unwrap_or("")]
        };
        for item in items {
            if item == "*" {
                continue;
            }
            let (original, alias) = match item.split_once(" as ") {
                Some((original, alias)) => (original.trim(), alias.trim()),
                None => (item, item),
            };
            if !original.is_empty() {
                out.push((original.to_string(), alias.to_string()));
            }
        }
    }
    out
}

fn declared_rust_classes(source: &str) -> rheo_reason::effect::Declared {
    let mut classes = rheo_reason::effect::Declared::new();
    for name in rheo_reason::code_source::library_function_names(source) {
        let Some(slice) = rheo_reason::code_source::function_slice(source, &name) else {
            continue;
        };
        let Some(at) = source.find(slice) else {
            continue;
        };
        let class = declared_class(&source[..at]).unwrap_or_else(|| {
            if body_of_rust(slice).is_some_and(rheo_reason::effect::closed_body_is_pure) {
                rheo_reason::effect::Class::PURE
            } else {
                rheo_reason::effect::Class::Unknown
            }
        });
        if class != rheo_reason::effect::Class::Unknown {
            classes.insert(name, class);
        }
    }
    classes
}

fn body_of_rust(slice: &str) -> Option<&str> {
    let open = slice.find('{')?;
    let close = slice.rfind('}')?;
    (close > open).then(|| &slice[open + 1..close])
}

fn declared_package_classes_ts(package: &Path) -> rheo_reason::effect::Declared {
    let mut files = Vec::new();
    collect_package_ts(package, &mut files);
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut class: std::collections::BTreeMap<String, rheo_reason::effect::Class> =
        std::collections::BTreeMap::new();
    for file in files {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        for name in rheo_ts::function_names(&source) {
            let Some((start, end)) = rheo_ts::function_range(&source, &name) else {
                continue;
            };
            let slice = &source[start..end];
            let declared = declared_class(&source[..start]).unwrap_or_else(|| {
                if body_of_ts(slice).is_some_and(rheo_reason::effect::closed_body_is_pure) {
                    rheo_reason::effect::Class::PURE
                } else {
                    rheo_reason::effect::Class::Unknown
                }
            });
            *seen.entry(name.clone()).or_default() += 1;
            class.insert(name, declared);
        }
    }
    known_classes(seen, class)
}

/// The classes one TypeScript file may rely on: its own pure declarations,
/// plus names it imports from a **relative** path. A bare import comes from a
/// dependency whose body this engine cannot see, so it stays `Unknown`; that
/// is the difference between a local proof and a name coincidence.
fn file_classes_ts(
    source: &str,
    package: &rheo_reason::effect::Declared,
) -> rheo_reason::effect::Declared {
    use rheo_reason::effect::{CalleeClass, Class};
    let mut classes = rheo_reason::effect::Declared::new();
    let mut local: std::collections::BTreeMap<String, Class> = std::collections::BTreeMap::new();
    for name in rheo_ts::function_names(source) {
        let Some((start, end)) = rheo_ts::function_range(source, &name) else {
            continue;
        };
        let slice = &source[start..end];
        let class = declared_class(&source[..start]).unwrap_or_else(|| {
            if body_of_ts(slice).is_some_and(rheo_reason::effect::closed_body_is_pure) {
                Class::PURE
            } else {
                Class::Unknown
            }
        });
        // A duplicate local name with a different class is not one class.
        match local.entry(name) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(class);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                if *entry.get() != class {
                    entry.insert(Class::Unknown);
                }
            }
        }
    }
    for (name, class) in &local {
        if *class != Class::Unknown {
            classes.insert(name, *class);
        }
    }
    for line in source.lines() {
        let text = line.trim();
        if !text.starts_with("import ") {
            continue;
        }
        let Some((names, from)) = text.split_once(" from ") else {
            continue;
        };
        let spec = from
            .trim()
            .trim_end_matches(';')
            .trim_matches(|ch| ch == '"' || ch == '\'');
        if !(spec.starts_with("./") || spec.starts_with("../")) {
            continue;
        }
        let inner = names
            .trim_start_matches("import ")
            .trim()
            .trim_start_matches('{')
            .trim_end_matches('}');
        for part in inner.split(',') {
            let mut words = part.split_whitespace();
            let original = words.next().unwrap_or("");
            let local_name = if part.contains(" as ") {
                words.last().unwrap_or(original)
            } else {
                original
            };
            if local.contains_key(local_name) {
                continue;
            }
            let class = package.class(original);
            if class.is_pure() || class.is_idempotent() {
                classes.insert(local_name, class);
            }
        }
    }
    classes
}

/// A package walk that skips dependencies and build output but keeps `dist`:
/// a call in one generated file may target a helper in another.
fn collect_package_ts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if name.starts_with('.') || matches!(name, "node_modules" | "target") {
            continue;
        }
        if path.is_dir() {
            collect_package_ts(&path, out);
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "tsx" | "js" | "mjs" | "cjs")
        ) {
            out.push(path);
        }
    }
}

fn body_of_ts(slice: &str) -> Option<&str> {
    if slice.contains("function ") {
        let open = slice.find('{')?;
        let close = slice.rfind('}')?;
        return (close > open).then(|| &slice[open + 1..close]);
    }
    let arrow = slice.find("=>")?;
    Some(slice[arrow + 2..].trim().trim_end_matches(';'))
}

/// A name declared once and pure is pure. A second declaration makes the name
/// `Unknown`: two functions may share a name and only one be pure.
fn known_classes(
    seen: std::collections::BTreeMap<String, usize>,
    declared: std::collections::BTreeMap<String, rheo_reason::effect::Class>,
) -> rheo_reason::effect::Declared {
    let mut classes = rheo_reason::effect::Declared::new();
    for (name, count) in seen {
        let class = declared
            .get(&name)
            .copied()
            .unwrap_or(rheo_reason::effect::Class::Unknown);
        if count == 1 && class != rheo_reason::effect::Class::Unknown {
            classes.insert(name, class);
        }
    }
    classes
}

/// Whether the comment block immediately above a declaration carries a marker.
/// The scan stops at the first non-comment line, so a marker on another
/// function does not leak.
fn doc_block_marks(prefix: &str, marker: &str) -> bool {
    // `start` is the declaration's own first byte, so the last line is a
    // fragment (`export `). The block above it is the documentation.
    let mut lines: Vec<&str> = prefix.lines().collect();
    if !prefix.ends_with('\n') {
        lines.pop();
    }
    for line in lines.iter().rev() {
        let text = line.trim();
        if text.is_empty() {
            continue;
        }
        if text.starts_with('*')
            || text.starts_with("/**")
            || text.starts_with("//")
            || text.starts_with("/*")
        {
            if text.to_lowercase().contains(marker) {
                return true;
            }
            continue;
        }
        break;
    }
    false
}

fn ts_covering_test(package: &Path, name: &str) -> bool {
    let needle = format!("{name}(");
    let mut files = Vec::new();
    collect_ts(package, &mut files);
    files.iter().any(|file| {
        let test = file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.contains(".test.") || name.contains(".spec."));
        test && std::fs::read_to_string(file)
            .map(|text| text.contains(&needle))
            .unwrap_or(false)
    })
}

fn collect_ts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let skip = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| matches!(name, "node_modules" | "target" | "dist"));
        if skip {
            continue;
        }
        if path.is_dir() {
            collect_ts(&path, out);
        } else if rheo_code::code_reader::adapter_for(&path).is_some_and(|adapter| {
            // A test may be any file the TypeScript adapter reads; a
            // `.mjs` suite is as much a test as a `.ts` one.
            adapter.language == Some(rheo_code::code_reader::Language::TypeScript)
        }) {
            out.push(path);
        }
    }
}

/// The Python guarded apply: synthesize, replace the named function, back it
/// up, run `python3 -m unittest`, and revert on a failure.
/// A pure Python update proposal: synthesize and splice before testing.
pub fn propose_apply_update_py(file: &Path, prompt: &str) -> Result<UpdateProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let generated = rheo_py::synthesize(prompt)?;
    let (start, end) = rheo_py::function_range(&source, &generated.name)
        .ok_or_else(|| format!("no function `{}` in the file", generated.name))?;
    let dir = file
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    if !py_covering_test(&dir, &generated.name) {
        return Err(format!(
            "no test names `{}`; the update has no oracle",
            generated.name
        ));
    }
    let mut insert = generated.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = format!("{}{}{}", &source[..start], insert, &source[end..]);
    Ok(UpdateProposal {
        name: generated.name,
        proposal: WriteProposal {
            before: source,
            after: spliced,
            unchanged: false,
        },
        superseded: Vec::new(),
    })
}

pub fn apply_update_py(root: &Path, file: &str, prompt: &str) -> Result<Applied, String> {
    let path = root.join(file);
    if !path.starts_with(root) {
        return Err("the file is outside the workspace".to_string());
    }
    let source =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let generated = rheo_py::synthesize(prompt)?;
    let (start, end) = rheo_py::function_range(&source, &generated.name)
        .ok_or_else(|| format!("no function `{}` in the file", generated.name))?;
    let dir = path
        .parent()
        .ok_or("the file has no directory")?
        .to_path_buf();
    if !py_covering_test(&dir, &generated.name) {
        return Err(format!(
            "no test names `{}`; the update has no oracle",
            generated.name
        ));
    }
    let mut insert = generated.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = format!("{}{}{}", &source[..start], insert, &source[end..]);
    let backup = backup_path(&path);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(&path, &spliced).map_err(|error| format!("{}: {error}", path.display()))?;
    match run_python_test(&dir) {
        Ok(()) => Ok(Applied {
            name: generated.name,
            backup,
            superseded: Vec::new(),
        }),
        Err(reason) => {
            let _ = std::fs::copy(&backup, &path);
            Err(reason)
        }
    }
}

/// A `test_*.py`/`*_test.py` under the directory must name the function.
fn py_covering_test(dir: &Path, name: &str) -> bool {
    let needle = format!("{name}(");
    let mut files = Vec::new();
    collect_py(dir, &mut files);
    files.iter().any(|file| {
        let test = file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("test_") || name.ends_with("_test.py"));
        test && std::fs::read_to_string(file)
            .map(|text| text.contains(&needle))
            .unwrap_or(false)
    })
}

fn collect_py(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_py(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "py") {
            out.push(path);
        }
    }
}

fn run_python_test(dir: &Path) -> Result<(), String> {
    let output = Command::new("python3")
        .args(["-m", "unittest", "discover", "-p", "test_*.py"])
        .current_dir(dir)
        .output()
        .map_err(|error| format!("python3 -m unittest: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "python3 -m unittest failed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

/// One body the optimizer would rewrite: the source text it replaces and the
/// text it proposes. Preview prints this; the write law never reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizeEdit {
    pub name: String,
    pub before: String,
    pub after: String,
    /// Whether `and overwrite` would apply it: a covering test names the body,
    /// or a line law witnesses the splice (the crate suite is then the oracle,
    /// and the edit is listed under `law_proven`). A preview shows the proposal
    /// either way; the test gate lives in the write law, not in the proposal.
    pub applies: bool,
}

/// The result of a file-scope optimization pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizeReport {
    pub rewritten: Vec<String>,
    pub unchanged: Vec<String>,
    pub no_test: Vec<String>,
    /// Rewrites a line law proposed and the law itself witnesses (its own
    /// exact substitution or splice), so the crate suite is the oracle. A
    /// sentence-writer rewrite still needs a covering test.
    pub law_proven: Vec<String>,
    /// A text law that carries a proof: the e-graph step count, the live
    /// oracle grid, and the extracted realization.
    pub certificates: Vec<String>,
    /// The deferred-slice probe: bodies the reader refused whose source law
    /// chain still passes every guard. Report only; a reorder needs the trigger.
    pub gate_refused_with_law: usize,
    pub gate_refused_with_law_names: Vec<String>,
    pub refused: Vec<(String, String)>,
    /// Abstraction folds the preview can see without writing (for example a
    /// duplicate-body pair). A line rewrite is not the same tier.
    pub folds: Vec<String>,
    pub backup: Option<PathBuf>,
    /// The proposed rewrites, filled by a preview pass and empty on a write.
    pub edits: Vec<OptimizeEdit>,
    /// The whole file after every splice. A preview writes nothing; the save
    /// command copies exactly this, so a copy is the optimizer's own output.
    pub proposal: Option<String>,
}

/// One shared empty report, so each pass starts from one shape.
fn empty_report() -> OptimizeReport {
    OptimizeReport {
        rewritten: Vec::new(),
        unchanged: Vec::new(),
        no_test: Vec::new(),
        law_proven: Vec::new(),
        certificates: Vec::new(),
        gate_refused_with_law: 0,
        gate_refused_with_law_names: Vec::new(),
        refused: Vec::new(),
        folds: Vec::new(),
        backup: None,
        edits: Vec::new(),
        proposal: None,
    }
}

/// The start of a function's item: walk back over its doc comment and
/// attributes, so a helper inserted above the doc never splits it.
fn item_start(source: &str, fn_at: usize) -> usize {
    let mut at = source[..fn_at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    loop {
        let Some(prev_end) = at.checked_sub(1) else {
            return at;
        };
        let prev_start = source[..prev_end].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let prev = source[prev_start..prev_end].trim_start();
        if prev.starts_with("///") || prev.starts_with("//!") || prev.starts_with("#[") {
            at = prev_start;
        } else {
            return at;
        }
    }
}

/// The arm inversion is a source rewrite, so its oracle is the crate's covering
/// test: a write folds only a function its tests name; a preview shows every
/// fold and marks an uncovered one. The helper lands above the doc block, so
/// the edit's `before`/`after` carry the whole item.
struct ArmFold {
    source: String,
    edits: Vec<OptimizeEdit>,
    folded: Vec<String>,
    uncovered: Vec<String>,
    refused: Vec<(String, String)>,
}

/// The S4.2 cascade pass: a function that reads as a finite boolean cascade is
/// rewritten to the table driver's minimum decision. A write needs a covering
/// test; a preview is shown regardless (the table is the oracle).
struct CascadeArms {
    source: String,
    edits: Vec<OptimizeEdit>,
    rewritten: Vec<String>,
    uncovered: Vec<String>,
}

/// The host's one gate: the applier returns its `CertifiedEdit`; a non-live
/// or mismatched certificate refuses before the source is used. The applier
/// already gated its candidate; this is the host's independent check.
fn apply_synthesis(
    edit: &rheo_rust::core_ast::CertifiedEdit,
    theory: rheo_reason::adapter::Theory,
) -> Result<(), String> {
    rheo_reason::adapter::apply_synthesis(&edit.synthesis, theory).map(|_| ())
}

fn cascade_arms(
    source: &str,
    only: Option<&str>,
    preview: bool,
    context: &CrateContext,
) -> CascadeArms {
    let mut source = source.to_string();
    let mut edits = Vec::new();
    let mut rewritten = Vec::new();
    let mut uncovered = Vec::new();
    for name in rheo_reason::code_source::library_function_names(&source) {
        if only.is_some_and(|wanted| wanted != name) {
            continue;
        }
        let Ok(applied) = rheo_rust::core_ast::apply_cascade(&source, &name) else {
            continue;
        };
        if apply_synthesis(&applied, rheo_reason::adapter::Theory::Table).is_err() {
            continue;
        }
        if applied.source == source {
            continue;
        }
        if !context.covers(&name) && !preview {
            uncovered.push(name);
            continue;
        }
        let before = rheo_reason::code_source::function_slice(&source, &name)
            .unwrap_or_default()
            .to_string();
        let after = rheo_reason::code_source::function_slice(&applied.source, &name)
            .unwrap_or_default()
            .to_string();
        edits.push(OptimizeEdit {
            name: format!("{name} (cascade)"),
            before,
            after,
            applies: true,
        });
        source = applied.source;
        rewritten.push(name);
    }
    CascadeArms {
        source,
        edits,
        rewritten,
        uncovered,
    }
}

/// The S4.4 math pass: a redundant guard (`A >= n && A >= m`) is removed by the
/// exact-rational implication. A write needs a covering test; a preview shows
/// the diff.
struct MathArms {
    source: String,
    edits: Vec<OptimizeEdit>,
    rewritten: Vec<String>,
    uncovered: Vec<String>,
}

fn math_arms(source: &str, only: Option<&str>, preview: bool, context: &CrateContext) -> MathArms {
    let mut source = source.to_string();
    let mut edits = Vec::new();
    let mut rewritten = Vec::new();
    let mut uncovered = Vec::new();
    for name in rheo_reason::code_source::library_function_names(&source) {
        if only.is_some_and(|wanted| wanted != name) {
            continue;
        }
        let Ok((applied, removed)) = rheo_rust::core_ast::apply_math_guard(&source, &name) else {
            continue;
        };
        if apply_synthesis(&applied, rheo_reason::adapter::Theory::Math).is_err() {
            continue;
        }
        if applied.source == source {
            continue;
        }
        if !context.covers(&name) && !preview {
            uncovered.push(name);
            continue;
        }
        let before = rheo_reason::code_source::function_slice(&source, &name)
            .unwrap_or_default()
            .to_string();
        let after = rheo_reason::code_source::function_slice(&applied.source, &name)
            .unwrap_or_default()
            .to_string();
        edits.push(OptimizeEdit {
            name: format!("{name} (dead guard {removed})"),
            before,
            after,
            applies: true,
        });
        source = applied.source;
        rewritten.push(name);
    }
    MathArms {
        source,
        edits,
        rewritten,
        uncovered,
    }
}

fn fold_arms(source: &str, only: Option<&str>, preview: bool, context: &CrateContext) -> ArmFold {
    let mut source = source.to_string();
    let mut edits = Vec::new();
    let mut folded = Vec::new();
    let mut uncovered = Vec::new();
    let mut refused = Vec::new();
    for name in rheo_reason::code_source::library_function_names(&source) {
        if only.is_some_and(|wanted| wanted != name) {
            continue;
        }
        let groups = rheo_rust::arm_table::find(&source, &name);
        if groups.is_empty() {
            continue;
        }
        let covered = context.covers(&name);
        if !covered && !preview {
            uncovered.push(name);
            continue;
        }
        let Some(slice) = rheo_reason::code_source::function_slice(&source, &name) else {
            continue;
        };
        let Some(fn_at) = source.find(slice) else {
            continue;
        };
        let start = item_start(&source, fn_at);
        let (rewritten, helper_at) = rheo_rust::arm_table::emit_at(&source, &name, &groups);
        let Some(after_slice) = rheo_reason::code_source::function_slice(&rewritten, &name) else {
            continue;
        };
        let Some(after_at) = rewritten.find(after_slice) else {
            continue;
        };
        // The measured item gate: the helper + function, formatted by the same
        // tool the project formats with. A line-growing fold is refused; a
        // line-neutral fold needs a positive distinction delta. The numbers
        // ride in the edit name so a preview is explicit.
        let before_item = &source[start..fn_at + slice.len()];
        let after_item = &rewritten[helper_at..after_at + after_slice.len()];
        let (lines, formatted) = item_line_delta(before_item, after_item);
        let delta = groups
            .iter()
            .filter_map(|group| group.table())
            .map(|table| table.delta_r_dist_bps())
            .max()
            .unwrap_or(0);
        if lines > 0 || (lines == 0 && delta <= 0) {
            refused.push((
                name.clone(),
                format!("the fold's item is {lines:+} lines (Δ{delta} bps); not a reduction"),
            ));
            continue;
        }
        let raw = if formatted { "" } else { " raw" };
        // Two display edits: the new helper above the item, and the arm rows.
        // The proposal is one whole-file splice; the edits are its readable
        // projection, not a second application.
        let doc_at = item_start(&rewritten, after_at);
        let helper_text = rewritten[helper_at..doc_at].to_string();
        let anchor_end = source[start..]
            .find('\n')
            .map(|offset| start + offset + 1)
            .unwrap_or(start);
        let anchor = &source[start..anchor_end];
        if !helper_text.trim().is_empty() {
            edits.push(OptimizeEdit {
                name: format!("{name} (value-flag helper, line {lines:+}{raw})"),
                before: anchor.to_string(),
                after: format!("{helper_text}{anchor}"),
                applies: covered,
            });
        }
        edits.push(OptimizeEdit {
            name: format!("{name} (value-flag arms, line {lines:+}{raw}, Δ{delta} bps)"),
            before: source[fn_at..fn_at + slice.len()].to_string(),
            after: rewritten[after_at..after_at + after_slice.len()].to_string(),
            applies: covered,
        });
        folded.push(name);
        source = rewritten;
    }
    ArmFold {
        source,
        edits,
        folded,
        uncovered,
        refused,
    }
}

/// The post-rustfmt line delta of one function item (helper + body). The source
/// is already formatted; only the proposal is run through `rustfmt`. If the
/// tool is absent, the raw delta is returned and named `raw` by the caller.
fn item_line_delta(before: &str, after: &str) -> (i64, bool) {
    let before_lines = before.lines().count() as i64;
    match formatted_line_count(after) {
        Some(lines) => (lines as i64 - before_lines, true),
        None => (after.lines().count() as i64 - before_lines, false),
    }
}

fn formatted_line_count(text: &str) -> Option<usize> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.as_mut()?.write_all(text.as_bytes()).ok()?;
    let output = child.wait_with_output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).lines().count())
}

/// One prompt, one pass: explain every library function, synthesize its
/// canonical body, and apply the rewrites whose test covers them. The whole
/// file is backed up once and `cargo test` runs once; a failure restores it.
/// A recorded loser blocks a write: the offline pack is evidence, and
/// re-applying a measured loser is not a proposal. Keyed by the body the law
/// was tried on, so a changed body is a new site and the record expires.
fn recorded_loser(
    pack: Option<&rheo_reason::law_pack::LawPack>,
    original: &str,
    names: &[&str],
) -> Option<String> {
    let pack = pack?;
    names.iter().find_map(|name| {
        let body = rheo_reason::code_source::function_slice(original, name)?;
        pack.skips_body(body).then(|| (*name).to_string())
    })
}

pub fn optimize_file(file: &Path) -> Result<OptimizeReport, String> {
    optimize_file_with(file, None, false, None)
}

/// `simplify <file>`: the same rewrites, returned as a diff, written nowhere.
pub fn preview_file(file: &Path) -> Result<OptimizeReport, String> {
    optimize_file_with(file, None, true, None)
}

/// One file in a crate whose context the caller already built. A directory
/// pass uses this so the crate's classes and test text are scanned once.
pub fn optimize_file_in(file: &Path, context: &CrateContext) -> Result<OptimizeReport, String> {
    optimize_file_with(file, None, false, Some(context))
}

/// The preview form of `optimize_file_in`.
pub fn preview_file_in(file: &Path, context: &CrateContext) -> Result<OptimizeReport, String> {
    optimize_file_with(file, None, true, Some(context))
}

/// One named function in a Rust file. The report carries that function only.
pub fn optimize_function(file: &Path, name: &str) -> Result<OptimizeReport, String> {
    optimize_function_with(file, name, false)
}

/// `simplify <file>:<fn>`: one named function, previewed.
pub fn preview_function(file: &Path, name: &str) -> Result<OptimizeReport, String> {
    optimize_function_with(file, name, true)
}

fn optimize_function_with(
    file: &Path,
    name: &str,
    preview: bool,
) -> Result<OptimizeReport, String> {
    let typescript = rheo_code::code_reader::adapter_for(file).is_some_and(|adapter| {
        adapter.has(rheo_code::code_reader::Verb::Optimize)
            && adapter.language == Some(rheo_code::code_reader::Language::TypeScript)
    });
    if typescript {
        return optimize_ts_with(file, Some(name), preview);
    }
    let python = rheo_code::code_reader::adapter_for(file).is_some_and(|adapter| {
        adapter.has(rheo_code::code_reader::Verb::Optimize)
            && adapter.language == Some(rheo_code::code_reader::Language::Python)
    });
    if python {
        return optimize_py_with(file, Some(name), preview);
    }
    optimize_file_with(file, Some(name), preview, None)
}

/// `optimize <file>` for Python: explain, project, re-emit each function from
/// the shared body IR, and apply the rewrites a covering test runs. The batch
/// is backed up once; a new failure restores it.
pub fn optimize_py(file: &Path) -> Result<OptimizeReport, String> {
    optimize_py_with(file, None, false)
}

/// `simplify <file>` for Python, previewed.
pub fn preview_py(file: &Path) -> Result<OptimizeReport, String> {
    optimize_py_with(file, None, true)
}

fn optimize_py_with(
    file: &Path,
    only: Option<&str>,
    preview: bool,
) -> Result<OptimizeReport, String> {
    let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
        return Err(format!("{} has no code adapter", file.display()));
    };
    let no_pass = || {
        format!(
            "optimize has no {} write pass yet; {}",
            adapter.name,
            adapter.capabilities()
        )
    };
    if !adapter.has(rheo_code::code_reader::Verb::Optimize) {
        return Err(no_pass());
    }
    if adapter.language != Some(rheo_code::code_reader::Language::Python) {
        return Err(no_pass());
    }
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let root = py_test_dir(
        file.parent()
            .ok_or_else(|| format!("{} has no parent directory", file.display()))?,
    );
    // A preview is cheap: it checks the static covering gate and does not run
    // the suite. The write pass also requires the suite to be collectable.
    let (preexisting, ran) = if preview {
        (Vec::new(), 0)
    } else {
        py_test_report(root)?
    };
    let mut report = empty_report();
    let mut candidates: Vec<(usize, usize, String, String, bool)> = Vec::new();
    let mut seen = false;
    for name in rheo_py::function_names(&source) {
        if only.is_some_and(|wanted| wanted != name) {
            continue;
        }
        seen = true;
        let Some((start, end)) = rheo_py::function_range(&source, &name) else {
            report.refused.push((
                name,
                "the printer named a body its own range cannot find".to_string(),
            ));
            continue;
        };
        // The printed name carries its owner and decorator; the writer emits
        // the source's own `def` spelling.
        let bare = rheo_py::bare_name(&name).to_string();
        let own = rheo_py::own_text(&source, start, end);
        // The shared source-laws run in the Rust/TS order. The Python row is
        // syntax: a bare binding, no terminator, `#`. The call-argument law's
        // position proof now refuses a deferred slot (comprehension, generator,
        // lambda, conditional, short-circuit), so a one-use value cannot be
        // moved from one evaluation to zero or many.
        let (lawed, inlined) = rheo_reason::optimize::inline_returns_with_syntax(
            &own,
            &[""],
            &rheo_reason::optimize::PY_LINE,
        );
        let (lawed, folded) = rheo_reason::optimize::fold_return_locals_with_syntax(
            &lawed,
            &[""],
            &rheo_reason::optimize::PY_LINE,
        );
        let (lawed, called) = rheo_reason::optimize::inline_call_argument_with_syntax(
            &lawed,
            &[""],
            &rheo_reason::optimize::PY_LINE,
        );
        let laws = inlined + folded + called;
        let made: Result<String, String> = if laws > 0 {
            Ok(lawed)
        } else {
            rheo_py::explain_function(&source, &name)
                .and_then(|prose| {
                    let spec = rheo_reason::spec::project_prose("optimize", &prose)?;
                    let params = rheo_py::function_params(&source, &name)
                        .ok_or_else(|| "the function has no parameter list".to_string())?;
                    let ret = rheo_py::function_return(&source, &name);
                    rheo_py::synthesize_spec_with(
                        &bare,
                        &params,
                        ret.as_deref(),
                        rheo_py::is_async(&source, &name),
                        &spec,
                    )
                })
                .map(|made| {
                    rheo_py::with_header_comment(
                        &made.source,
                        rheo_py::header_comment(&own).as_deref(),
                    )
                })
        };
        match made {
            Ok(made) => {
                // A writer that loses the `def` line has deleted the function;
                // the prose pass may change the body's sentence, but it may
                // not change the header. A body-only candidate is refused.
                let bare_def = format!("def {bare}(");
                let bare_async = format!("async def {bare}(");
                let has_header = made
                    .lines()
                    .find(|line| {
                        let trimmed = line.trim_start();
                        !trimmed.is_empty() && !trimmed.starts_with('#')
                    })
                    .is_some_and(|line| {
                        let trimmed = line.trim_start();
                        trimmed.starts_with(&bare_def) || trimmed.starts_with(&bare_async)
                    });
                if !has_header {
                    report
                        .refused
                        .push((name, "the written body has no function header".to_string()));
                    continue;
                }
                if rheo_py::normalize_source(&made) == rheo_py::normalize_source(&own) {
                    report.unchanged.push(name);
                    continue;
                }
                // A rewrite is applied only when the project's own tests run
                // and name the function; otherwise it is a no-test skip. A
                // preview still shows it, marked as one overwrite would skip.
                let covered = py_covering_test(root, &bare) && (preview || ran > 0);
                if !covered {
                    report.no_test.push(name.clone());
                    if !preview {
                        continue;
                    }
                }
                candidates.push((
                    start,
                    end,
                    name,
                    indented_at(&source, start, &made),
                    covered,
                ));
            }
            Err(reason) => report.refused.push((name, reason)),
        }
    }
    if let Some(wanted) = only
        && !seen
    {
        return Err(format!(
            "`{wanted}` is not a function in {}",
            file.display()
        ));
    }
    if candidates.is_empty() {
        return Ok(report);
    }
    let mut spliced = source.clone();
    for (start, end, _, text, _) in candidates.iter().rev() {
        spliced.replace_range(*start..*end, text.trim_end_matches('\n'));
    }
    py_compile(&spliced)?;
    if preview {
        report.edits = candidates
            .iter()
            .map(|(start, end, name, text, applies)| OptimizeEdit {
                name: name.clone(),
                before: source[*start..*end].to_string(),
                after: text.trim_end_matches('\n').to_string(),
                applies: *applies,
            })
            .collect();
        report.proposal = Some(spliced);
        return Ok(report);
    }
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    let (after, _) = py_test_report(root)?;
    let new: Vec<String> = after
        .into_iter()
        .filter(|failure| !preexisting.contains(failure))
        .collect();
    if !new.is_empty() {
        std::fs::copy(&backup, file).map_err(|error| format!("{}: {error}", file.display()))?;
        return Err(format!(
            "batch reverted: new failing tests: {}",
            new.join(", ")
        ));
    }
    report.rewritten = candidates
        .into_iter()
        .map(|(_, _, name, _, _)| name)
        .collect();
    report.backup = Some(backup);
    Ok(report)
}

/// The deferred slice's counter: a body the reader refuses, but whose source
/// law chain passes every guard. Report only; a reorder would need the trigger.
fn gate_refused_with_law_rust(body: &str, classes: &rheo_reason::effect::Declared) -> bool {
    let (lawed, changed, _) = rust_source_laws(body, classes);
    changed > 0
        && rheo_reason::optimize::erased_binding_with_locals(
            body,
            &lawed,
            &["let ", "const "],
            &["let "],
        )
        .is_none()
        && rheo_reason::optimize::borrowed_initializer(body, &lawed, &["let ", "const "]).is_none()
        && (!has_comment(body) || has_comment(&lawed))
}

fn gate_refused_with_law_ts(body: &str, classes: &rheo_reason::effect::Declared) -> bool {
    let (lawed, changed) = ts_source_laws(body, classes, None);
    changed > 0
        && rheo_reason::optimize::erased_binding(body, &lawed, &["let ", "const ", "var "])
            .is_none()
        && rheo_reason::optimize::borrowed_initializer(body, &lawed, &["let ", "const ", "var "])
            .is_none()
        && (!has_comment(body) || has_comment(&lawed))
}
/// The declarations an adapter counts as locals. A Rust `const` is a named
/// item the sentence carries; a TypeScript `const` is an ordinary local.
const RUST_LOCALS: &[&str] = &["let"];
const TS_LOCALS: &[&str] = &["let", "const", "var"];

/// The source-law chain for a Rust body: the rewrite and how many laws fired.
/// The normal path and the gate-refused probe read one chain, so the probe
/// cannot drift from what a reorder would apply.
fn rust_source_laws(
    slice: &str,
    classes: &rheo_reason::effect::Declared,
) -> (
    String,
    usize,
    Option<rheo_reason::adapter::CegisCertificate>,
) {
    install_oracles();
    // The algorithm laws run first: the rescan, sum run, argmin, and sort are
    // removed before the line laws see the index/first reads.
    let (text, sums) = rheo_reason::optimize::fused_sums(slice);
    let (text, counts) = rheo_reason::optimize::two_pass_counts(&text);
    let (text, mapped) = rheo_reason::optimize::map_count(&text);
    let (text, hist) = rheo_reason::optimize::rescan_to_histogram(&text);
    let (text, key_hist) = rheo_reason::optimize::key_count_histogram(&text);
    let (text, arg) = rheo_reason::optimize::argmin_loop(&text);
    // The site's own proof: the law returns the certificate that gated it, so
    // the printed proof is the rewrite's, not a fixed fixture.
    let (text, sort, certificate) =
        rheo_reason::optimize::sort_then_first_certified(&text, |term| {
            rheo_rust::core_emit::argmin(term).ok()
        });
    let (text, a) = rheo_reason::optimize::inline_returns_with_locals(&text, RUST_LOCALS);
    let (text, b) = rheo_reason::optimize::fold_return_locals_with_locals(&text, RUST_LOCALS);
    let (text, c) = rheo_reason::optimize::inline_condition_binding_with_locals(&text, RUST_LOCALS);
    let (text, d) = rheo_reason::optimize::inline_call_argument_with_locals(&text, RUST_LOCALS);
    let (text, e) =
        rheo_reason::optimize::inline_sole_field_with_locals(&text, &rheo_rust::RUST, RUST_LOCALS);
    let (text, f) = rheo_reason::optimize::drop_dead_stores(&text);
    let (text, g) = rheo_reason::optimize::collapse_loops(&text, classes);
    let (text, h) = rheo_reason::optimize::drop_dead_calls(&text, classes);
    let (text, i) = rheo_reason::optimize::drop_dead_discards(&text, classes);
    let (text, j) = rheo_reason::optimize::fold_loops(&text);
    let (text, k) = rheo_reason::optimize::find_loops(&text);
    (
        text,
        hist + sums
            + counts
            + mapped
            + arg
            + sort
            + a
            + b
            + c
            + d
            + e
            + f
            + g
            + h
            + i
            + j
            + k
            + key_hist,
        certificate,
    )
}

/// Install both compiled oracles once. A host may optimize Rust and TypeScript
/// files in one process; the registry keys them by language.
fn install_oracles() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = rheo_rust::oracle::install();
        let _ = rheo_ts::oracle::install();
    });
}

/// The source-law chain for a TypeScript body.
fn ts_source_laws(
    slice: &str,
    classes: &rheo_reason::effect::Declared,
    name: Option<&str>,
) -> (String, usize) {
    install_oracles();
    // The join law first: one first-match lookup becomes one Map build + get.
    // The applier is certificate-gated; the package's node test is the oracle.
    let (text, lookup) = match name {
        Some(name) => match rheo_ts::lookup::apply_lookup(slice, name) {
            Ok(applied) => (applied.source, 1),
            Err(_) => (slice.to_string(), 0),
        },
        None => (slice.to_string(), 0),
    };
    // The algorithm law next: a sum loop is one reduce, gated by node.
    let (text, sum) = rheo_ts::fold::sum_loop_with(&text, |target| {
        rheo_reason::adapter::judge_oracle(rheo_reason::adapter::OracleKind::Ts, target)
    });
    let (text, filter) = rheo_ts::fold::filter_loop_with(&text, |target| {
        rheo_reason::adapter::judge_oracle(rheo_reason::adapter::OracleKind::Ts, target)
    });
    let (text, a) = rheo_reason::optimize::inline_returns_with_syntax(
        &text,
        TS_LOCALS,
        &rheo_reason::optimize::TS_LINE,
    );
    let (text, b) = rheo_reason::optimize::fold_return_locals_with_syntax(
        &text,
        TS_LOCALS,
        &rheo_reason::optimize::TS_LINE,
    );
    let (text, c) = rheo_reason::optimize::inline_condition_binding_with_locals(&text, TS_LOCALS);
    let (text, d) = rheo_reason::optimize::inline_call_argument_with_syntax(
        &text,
        TS_LOCALS,
        &rheo_reason::optimize::TS_LINE,
    );
    let (text, e) =
        rheo_reason::optimize::inline_sole_field_with_locals(&text, &rheo_ts::TS, TS_LOCALS);
    let (text, f) = rheo_reason::optimize::drop_dead_stores(&text);
    let (text, g) = rheo_reason::optimize::collapse_loops(&text, classes);
    let (text, h) = rheo_reason::optimize::drop_dead_calls(&text, classes);
    let (text, i) = rheo_reason::optimize::drop_dead_discards(&text, classes);
    let (text, j) = rheo_reason::optimize::drop_return_await(&text);
    (
        text,
        lookup + sum + filter + a + b + c + d + e + f + g + h + i + j,
    )
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum OptimizeRun {
    Preview,
    Plan,
    Write,
}

fn optimize_file_with(
    file: &Path,
    only: Option<&str>,
    preview: bool,
    context: Option<&CrateContext>,
) -> Result<OptimizeReport, String> {
    let mode = if preview {
        OptimizeRun::Preview
    } else {
        OptimizeRun::Write
    };
    optimize_file_mode(file, only, mode, context)
}

/// Compute the write-mode rewrite without touching the file. The caller
/// applies the returned proposal through the shared `ChangePlan` writer.
pub fn plan_file_in(file: &Path, context: &CrateContext) -> Result<OptimizeReport, String> {
    optimize_file_mode(file, None, OptimizeRun::Plan, Some(context))
}

fn optimize_file_mode(
    file: &Path,
    only: Option<&str>,
    mode: OptimizeRun,
    context: Option<&CrateContext>,
) -> Result<OptimizeReport, String> {
    let preview = matches!(mode, OptimizeRun::Preview);
    // The write pass is declared by the adapter, not by an extension list: a
    // reading-only adapter still explains the file, and the refusal names the
    // verb it does have.
    let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
        return Err(format!("{} has no code adapter", file.display()));
    };
    let no_pass = || {
        format!(
            "optimize has no {} write pass yet; {}",
            adapter.name,
            adapter.capabilities()
        )
    };
    if !adapter.has(rheo_code::code_reader::Verb::Optimize) {
        return Err(no_pass());
    }
    if adapter.language != Some(rheo_code::code_reader::Language::Rust) {
        return Err(no_pass());
    }
    let original =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    // The code projection of the transitive reduction: a private forwarding
    // wrapper is a stated edge implied by its callee, so elide the wrapper and
    // substitute its calls. A named-function request keeps its target, since
    // the user asked for that body, not the file's chain.
    let (source, removed_wrappers) = if only.is_none() {
        rheo_reason::code_source::reduce_forwarders(&original)
    } else {
        (original.clone(), Vec::new())
    };
    let removed_edits: Vec<OptimizeEdit> = removed_wrappers
        .iter()
        .filter_map(|name| {
            let slice = rheo_reason::code_source::function_slice(&original, name)?;
            Some(OptimizeEdit {
                name: format!("{name} (forwarding wrapper)"),
                before: slice.to_string(),
                after: String::new(),
                applies: true,
            })
        })
        .collect();
    // The certified join pass runs before the line laws: the engine's
    // `cegis::join_site` plan, the Rust emitter, and a re-read. Its functions
    // are skipped below so a text law does not re-read a plan as a sentence.
    let (source, join_edits, join_receipts, joined) = {
        let mut source = source;
        let mut edits = Vec::new();
        let mut receipts = Vec::new();
        let mut joined = std::collections::BTreeSet::new();
        for _ in 0..32 {
            let Some(applied) = rheo_rust::join_apply::apply_join_first(&source, only) else {
                break;
            };
            edits.push(OptimizeEdit {
                name: format!("{} (equi-join)", applied.name),
                before: applied.before.clone(),
                after: applied.after.clone(),
                applies: true,
            });
            receipts.push(format!("{}: {}", applied.name, applied.receipt()));
            joined.insert(applied.name.clone());
            source = applied.source;
            if only.is_some() {
                break;
            }
        }
        (source, edits, receipts, joined)
    };
    let owned;
    let context = match context {
        Some(context) => context,
        None => {
            owned = CrateContext::build(file)?;
            &owned
        }
    };
    let mut report = empty_report();
    report.certificates.extend(join_receipts);
    // The S4.2 cascade pass runs before the line laws on the optimized source.
    let cascade = cascade_arms(&source, only, preview, context);
    let source = cascade.source;
    report.no_test.extend(cascade.uncovered.clone());
    let math = math_arms(&source, only, preview, context);
    let source = math.source;
    report.no_test.extend(math.uncovered.clone());
    let arm = fold_arms(&source, only, preview, context);
    let source = arm.source;
    report.no_test.extend(arm.uncovered);
    report.refused.extend(arm.refused);
    let classes = file_classes_rust(&source, &context.classes);
    let mut candidates: Vec<(usize, usize, String, String, bool)> = Vec::new();
    let mut seen = false;
    for name in rheo_reason::code_source::library_function_names(&source) {
        if only.is_some_and(|wanted| wanted != name) {
            continue;
        }
        seen = true;
        if joined.contains(&name) {
            continue;
        }
        let Some(slice) = rheo_reason::code_source::function_slice(&source, &name) else {
            continue;
        };
        // Locate the slice itself: `fn <name>(` can occur earlier in a doc
        // comment or a string, and splicing there corrupts the file.
        let Some(at) = source.find(slice) else {
            continue;
        };
        let Some(rel_open) = slice.find('{') else {
            continue;
        };
        let open = at + rel_open;
        // The slice ends at the function's own closing brace, found with the
        // one masked brace rule; a raw scan counts `'{'` inside a char literal.
        let Some(rel_close) = slice.rfind('}') else {
            continue;
        };
        let close = at + rel_close;
        // Comments are not code, so a rewrite would drop them. That is a
        // reason to refuse a *change*, not to refuse a body that is already
        // canonical: the equality test below is comment-blind, so a commented
        // body the laws would not alter is `unchanged`, not a refusal.
        let explanation = match rheo_rust::code_prose::explain_function(slice) {
            Ok(explanation) => explanation,
            Err(reason) => {
                if gate_refused_with_law_rust(&source[open + 1..close], &classes) {
                    report.gate_refused_with_law += 1;
                    report.gate_refused_with_law_names.push(name.clone());
                }
                report.refused.push((name, reason));
                continue;
            }
        };
        let spec = match rheo_reason::spec::project_prose("body", &explanation) {
            Ok(spec) => spec,
            Err(reason) => {
                if gate_refused_with_law_rust(&source[open + 1..close], &classes) {
                    report.gate_refused_with_law += 1;
                    report.gate_refused_with_law_names.push(name.clone());
                }
                report.refused.push((name, reason));
                continue;
            }
        };
        let header = &slice[..rel_open];
        // The synthesis is the comprehension gate: a body the writer cannot
        // build is not rewritten.
        let generated = match rheo_rust::synth_with(&spec, Some(header.trim())) {
            Ok(generated) => generated,
            Err(reason) => {
                if gate_refused_with_law_rust(&source[open + 1..close], &classes) {
                    report.gate_refused_with_law += 1;
                    report.gate_refused_with_law_names.push(name.clone());
                }
                report.refused.push((name, reason));
                continue;
            }
        };
        // The laws edit the **source**. A printed body may differ from the
        // source in ways the writer chose (a dropped binding, a re-split arm),
        // so the print is spliced only behind a closed round trip: the same
        // sentence must re-explain from the printed source. The sentence gates
        // the whole pass: the body must explain and project before any law.
        let current = &source[open + 1..close];
        let (lawed, lawed_changed, certificate) = rust_source_laws(current, &classes);

        // When the line laws are silent, the sentence's own writer is the
        // rewrite: a closed round trip (`explain(synth) == explain(source)`)
        // proves the printed body is the same mechanism, not the writer's
        // error. The covering test and the crate's own test run are the other
        // two proofs.
        let rewritten_body = if lawed_changed > 0 {
            if std::env::var_os("RHEO_OPT_DEBUG").is_some() {
                eprintln!("{name}: {lawed_changed} law(s)\n--- lawed ---\n{lawed}\n---");
            }
            // Only the law's lines changed; every other line is the source's,
            // so comments and layout survive by construction.
            let candidate = dedent(lawed.trim_matches('\n'));
            // A line law is a witness for its own move, but not for the
            // reader: the rewritten function must still explain and project.
            // An unreadable body is refused here, not shipped (the tuple
            // `min_by_key` returns a reference the ArgMin reader does not
            // read, and a `check` after the fact cannot undo a write).
            let rewritten_source = format!("{header}{{\n{candidate}\n}}");
            if !reads_back(&rewritten_source) {
                report.refused.push((
                    name.clone(),
                    "the law's body does not read back".to_string(),
                ));
                continue;
            }
            if let Some(certificate) = certificate {
                report
                    .certificates
                    .push(format!("{name}: {}", certificate.receipt()));
            }
            candidate
        } else {
            let closed = rheo_rust::code_prose::explain_function(&generated.source)
                .is_ok_and(|text| text == explanation);
            let candidate = generated.body.trim_matches('\n').to_string();
            if !closed || squeezed(&candidate) == squeezed(current) {
                report.unchanged.push(name);
                continue;
            }
            if std::env::var_os("RHEO_OPT_DEBUG").is_some() {
                eprintln!("{name}: the sentence's writer\n--- written ---\n{candidate}\n---");
            }
            candidate
        };
        // A computed binding borrowed by its single use must keep its owner:
        // `strip_lead(name, &value_text)` cannot become `…&(expr?)` when the
        // result outlives the statement.
        if let Some(borrowed) = rheo_reason::optimize::borrowed_initializer(
            current,
            &rewritten_body,
            &["let ", "const "],
        ) {
            report.refused.push((
                name,
                format!("the rewrite would borrow a temporary (`{borrowed}`)"),
            ));
            continue;
        }
        // The proof obligation: a rewrite may not erase a binding that names a
        // computation. `let x = 1;` is a literal and may go; `let program =
        // parse(&input)?;` is a step the source named.
        // A source law is its own witness: a fold of pure locals is proved by
        // the law (single read, pure value, one splice), and the crate suite is
        // the oracle. The erasure guard is for the sentence writer, which has
        // no such proof.
        if lawed_changed == 0
            && let Some(erased) = rheo_reason::optimize::erased_binding_with_locals(
                current,
                &rewritten_body,
                &["let ", "const "],
                &["let "],
            )
        {
            report
                .refused
                .push((name, format!("the rewrite erases the binding `{erased}`")));
            continue;
        }
        let covering = context.covers(&name);
        // A line law is its own witness: the splice is the law's statement,
        // and the crate suite is the oracle. That is a weaker tier than a
        // covering test, so it is kept separate (`law_witness`) rather than
        // folded into `covering`; both apply, but only the first is a proof
        // about this site. A sentence-writer rewrite has no such witness and
        // still needs a covering test.
        let law_witness = !covering && lawed_changed > 0;
        if law_witness {
            report.law_proven.push(name.clone());
        }
        let covered = covering || law_witness;
        if !covered {
            report.no_test.push(name.clone());
            if !preview {
                continue;
            }
        }
        // A comment is documentation the sentence cannot carry. A rewrite that
        // would drop one is refused, not applied.
        if has_comment(current) && !has_comment(&rewritten_body) {
            report
                .refused
                .push((name, "the rewrite would drop a comment".to_string()));
            continue;
        }
        let indented = at_indent(&rewritten_body, &body_indent(current));
        candidates.push((open + 1, close, name, indented, covered));
    }
    if let Some(wanted) = only
        && !seen
    {
        return Err(not_a_function(file, &source, wanted));
    }
    if candidates.is_empty()
        && removed_wrappers.is_empty()
        && join_edits.is_empty()
        && arm.edits.is_empty()
        && cascade.edits.is_empty()
        && math.edits.is_empty()
    {
        return Ok(report);
    }
    let mut ordered = candidates.clone();
    ordered.sort_by_key(|(start, _, _, _, _)| *start);
    for pair in ordered.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err(format!(
                "`{}` and `{}` have overlapping slices",
                pair[0].2, pair[1].2
            ));
        }
    }
    let mut spliced = source.clone();
    for (start, end, _, indented, _) in candidates.iter().rev() {
        // The whitespace before the closing brace was inside the replaced
        // range; put it back, or a method's `}` falls to column zero.
        let close_indent = spliced[..*end].rsplit('\n').next().unwrap_or("");
        spliced.replace_range(*start..*end, &format!("\n{indented}\n{close_indent}"));
    }
    if preview {
        report.edits = arm.edits;
        report.edits.extend(removed_edits.clone());
        report.edits.extend(join_edits.iter().cloned());
        report.edits.extend(cascade.edits.clone());
        report.edits.extend(math.edits.clone());
        report.edits.extend(
            candidates
                .iter()
                .map(|(start, end, name, indented, applies)| OptimizeEdit {
                    name: name.clone(),
                    before: source[*start..*end].trim_matches('\n').to_string(),
                    after: indented.clone(),
                    applies: *applies,
                }),
        );
        report.proposal = Some(spliced);
        return Ok(report);
    }
    // A recorded loser is evidence, not advice: a file whose pass would
    // re-apply one at the same body is refused by name, never written.
    let mut rewritten_names: Vec<&str> = candidates
        .iter()
        .map(|(_, _, name, _, _)| name.as_str())
        .collect();
    rewritten_names.extend(removed_wrappers.iter().map(String::as_str));
    rewritten_names.extend(arm.folded.iter().map(String::as_str));
    rewritten_names.extend(cascade.rewritten.iter().map(String::as_str));
    rewritten_names.extend(math.rewritten.iter().map(String::as_str));
    if let Some(name) = recorded_loser(
        rheo_reason::law_pack::local().as_ref(),
        &original,
        &rewritten_names,
    ) {
        return Err(format!(
            "{}: `{name}` is a recorded loser in law-pack.txt; the write is refused",
            file.display()
        ));
    }
    let written: Vec<String> = arm
        .folded
        .iter()
        .chain(joined.iter())
        .chain(candidates.iter().map(|(_, _, name, _, _)| name))
        .chain(removed_wrappers.iter())
        .chain(cascade.rewritten.iter())
        .chain(math.rewritten.iter())
        .cloned()
        .collect();
    if matches!(mode, OptimizeRun::Plan) {
        report.rewritten = written;
        report.proposal = Some(spliced);
        return Ok(report);
    }
    let backup = backup_path(file);
    std::fs::write(&backup, &original).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    match context.covering_oracle(&written) {
        Ok(()) => {
            report.rewritten = written;
            report.backup = Some(backup);
            Ok(report)
        }
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("batch reverted: {reason}"))
        }
    }
}

/// The result of filling a file from named mechanism sentences.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillReport {
    /// Existing functions rewritten in place.
    pub rewritten: Vec<String>,
    /// New functions appended to the file.
    pub added: Vec<String>,
    pub backup: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct FillProposal {
    pub proposal: WriteProposal,
    pub rewritten: Vec<String>,
    pub added: Vec<String>,
}

/// Fill a TypeScript file from `(function, mechanism)` pairs: synthesis only,
/// before any byte changes.
pub fn propose_fill_ts(file: &Path, clauses: &[(String, String)]) -> Result<FillProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let package = package_root(file)?;
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();
    let mut rewritten = Vec::new();
    let mut added = Vec::new();
    let mut appended = String::new();
    for (name, mechanism) in clauses {
        let spec = rheo_reason::spec::project_prose("fill", mechanism)
            .map_err(|reason| format!("{name}: {reason}"))?;
        match rheo_ts::function_range(&source, name) {
            Some((start, end)) => {
                let slice = &source[start..end];
                if rheo_ts::is_callable(&source, name) {
                    return Err(format!(
                        "{name}: a callable is written through its call, not a declaration"
                    ));
                }
                let header = rheo_ts::function_header(slice)
                    .ok_or_else(|| format!("{name}: the function has no body"))?;
                let generated = ts_synth(&spec, &header, &source, slice)
                    .map_err(|reason| format!("{name}: {reason}"))?;
                if !ts_covering_test(&package, name) {
                    return Err(format!("no test names `{name}`; the fill has no oracle"));
                }
                rewritten.push(name.clone());
                replacements.push((start, end, generated.source));
            }
            None => {
                let request = format!("add a function named {name} that {mechanism}");
                let generated =
                    rheo_ts::synthesize(&request).map_err(|reason| format!("{name}: {reason}"))?;
                appended.push_str(&generated.source);
                added.push(name.clone());
            }
        }
    }
    let mut spliced = source.clone();
    for (start, end, text) in replacements.iter().rev() {
        let mut insert = text.clone();
        if insert.ends_with('\n') && source[*end..].starts_with('\n') {
            insert.pop();
        }
        spliced.replace_range(*start..*end, &insert);
    }
    if !appended.is_empty() {
        if !spliced.ends_with('\n') {
            spliced.push('\n');
        }
        spliced.push('\n');
        spliced.push_str(&appended);
    }
    Ok(FillProposal {
        proposal: WriteProposal {
            before: source,
            after: spliced,
            unchanged: false,
        },
        rewritten,
        added,
    })
}

/// Fill a TypeScript file from `(function, mechanism)` pairs: apply through
/// the package's tests.
pub fn fill_ts(file: &Path, clauses: &[(String, String)]) -> Result<FillReport, String> {
    let fill = propose_fill_ts(file, clauses)?;
    let source = fill.proposal.before;
    let spliced = fill.proposal.after;
    let package = package_root(file)?;
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    match run_ts_tests(&package) {
        Ok(()) => Ok(FillReport {
            rewritten: fill.rewritten,
            added: fill.added,
            backup: Some(backup),
        }),
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("fill reverted: {reason}"))
        }
    }
}

/// A Rust write: the report names the function and the backup.
pub struct WriteReport {
    pub name: String,
    pub backup: PathBuf,
    /// The re-emitted body is the body already in the file.
    pub unchanged: bool,
    /// Tests that were already failing before this write. A user fills a
    /// crate one function at a time; a stub elsewhere is not this write's
    /// fault, so only *new* failures revert it.
    pub preexisting: Vec<String>,
}

/// `write <path>:<fn> from "<sentence>"`: synthesize the function from the
/// sentence with its own declared signature, splice it into the file, and run
/// the crate's tests. A failure restores the file from the backup.
pub fn write_rust(file: &Path, name: &str, sentence: Option<&str>) -> Result<WriteReport, String> {
    write_rust_checked(file, name, sentence, true)
}

/// A pure Rust write proposal: the current text and the re-emitted function,
/// synthesized and restated before any byte changes.
#[derive(Debug, Clone)]
pub struct WriteProposal {
    pub before: String,
    pub after: String,
    pub unchanged: bool,
}

pub fn propose_rust_write(
    file: &Path,
    name: &str,
    sentence: Option<&str>,
    verify: bool,
) -> Result<WriteProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let slice = rheo_reason::code_source::function_slice(&source, name)
        .ok_or_else(|| not_a_function(file, &source, name))?;
    let open = slice.find('{').ok_or("the function has no body")?;
    // `function_slice` starts at `fn`; the declaration may carry `pub`, so the
    // signature begins at the start of its line.
    let at = source
        .find(slice)
        .ok_or("the function slice is not in the file")?;
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let signature = format!("{}{}", &source[line_start..at], &slice[..open]);
    let signature = signature.trim();
    let indent: String = source[line_start..at]
        .chars()
        .take_while(|ch| matches!(ch, ' ' | '\t'))
        .collect();
    // No sentence given: the function's own explanation is the sentence. This
    // is the dogfood path — re-emit a body from what the reader said it does.
    let owned;
    let sentence = match sentence {
        Some(sentence) => sentence,
        None => {
            owned = rheo_rust::code_prose::explain_function(slice)?;
            &owned
        }
    };
    let attempt =
        |text: &str| -> Result<(rheo_reason::spec::Generated, rheo_reason::spec::Spec), String> {
            let spec = rheo_reason::spec::project_prose("write", text)
                .map_err(|reason| format!("{name}: {reason}"))?;
            let made = rheo_rust::synth_with(&spec, Some(signature))
                .map_err(|reason| format!("{name}: {reason}"))?;
            Ok((made, spec))
        };
    // A natural phrase maps through the declared lexicon first; a sentence that
    // is already in the clause grammar is used as it stands. The direct error
    // is the answer when both decline.
    use rheo_reason::code_phrase::TranslateError;
    let (made, spec) = match rheo_reason::code_phrase::translate(
        rheo_reason::code_phrase::Language::Rust,
        sentence,
    ) {
        Ok(mapped) => attempt(&mapped).or_else(|_| attempt(sentence))?,
        // The sentence is already in the clause grammar; another law reads it.
        Err(TranslateError::NotAPhrase) => attempt(sentence)?,
        // A recognised phrase the translator cannot map is its own refusal:
        // the raw projector must not invent a clause from plain English.
        Err(TranslateError::Refused(reason)) => return Err(format!("{name}: {reason}")),
    };
    // The synthesized source carries its own test module; the file already has
    // its tests, so only the function is spliced.
    let function = made
        .source
        .split("#[cfg(test)]")
        .next()
        .unwrap_or(&made.source)
        .trim_end();
    if verify
        && let Err(mismatch) =
            states_the_sentence(rheo_rust::code_prose::explain_function(function), &spec)
    {
        return Err(format!(
            "{name}: the emitted body does not restate the sentence it was given \
             ({mismatch}); refused before writing"
        ));
    }
    let indented = function
        .lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut spliced = source.clone();
    spliced.replace_range(line_start..at + slice.len(), &indented);
    Ok(WriteProposal {
        before: source,
        after: spliced,
        unchanged: false,
    })
}

/// `verify` is on for a user sentence and off for an `edit`: an edit replaces
/// one clause of the reader's own sentence, and the structural re-statement of
/// a quoted loop may differ in shape while carrying the same edited clause.
fn write_rust_checked(
    file: &Path,
    name: &str,
    sentence: Option<&str>,
    verify: bool,
) -> Result<WriteReport, String> {
    let proposal = propose_rust_write(file, name, sentence, verify)?;
    let source = proposal.before;
    let spliced = proposal.after;
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    let report = |preexisting: Vec<String>| WriteReport {
        name: name.to_string(),
        backup: backup.clone(),
        unchanged: false,
        preexisting,
    };
    match cargo_test_failures(file) {
        Ok(failures) if failures.is_empty() => Ok(report(Vec::new())),
        Ok(failures) => {
            // Compare with the file as it was: a stub elsewhere in the crate
            // may already be failing, and that is not this write's defect.
            std::fs::write(file, &source)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let baseline = cargo_test_failures(file).unwrap_or_default();
            std::fs::write(file, &spliced)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let new_failures: Vec<String> = failures
                .iter()
                .filter(|name| !baseline.contains(*name))
                .cloned()
                .collect();
            if new_failures.is_empty() {
                // Report what is *still* failing, not the baseline: this write
                // may have fixed some of it.
                Ok(report(failures.into_iter().collect()))
            } else {
                let _ = std::fs::copy(&backup, file);
                Err(format!(
                    "write reverted: new failing tests: {}",
                    new_failures.join(", ")
                ))
            }
        }
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("write reverted: {reason}"))
        }
    }
}

/// A writer's top-level `def` re-spelled at the owner's indentation. A method
/// spliced back into a class must keep the class indent on every body line.
fn indented_at(source: &str, start: usize, text: &str) -> String {
    let line_start = source[..start]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let indent = &source[line_start..start];
    let text = text.trim_end_matches('\n');
    if indent.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + indent.len() * 4);
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
            if !line.is_empty() {
                out.push_str(indent);
            }
        }
        out.push_str(line);
    }
    out
}

/// `write <path>:<fn> from "<sentence>"` for TypeScript: the same sentence
/// law and the same splice as `edit_ts`, with the package's `node --test` as
/// the oracle. A new failure restores the file from the backup.
/// `write <file>:<fn>` for Python: the same sentence law, the shared body IR,
/// and the Python emitter. The restate gate is the same; the contract check is
/// `python3 -m py_compile` (there is no Python test runner in this pass).
pub fn propose_py_write(
    file: &Path,
    name: &str,
    sentence: Option<&str>,
) -> Result<WriteProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let Some((start, end)) = rheo_py::function_range(&source, name) else {
        return Err(format!("`{name}` is not a function in {}", file.display()));
    };
    let slice = &source[start..end];
    // The printed name carries its owner and decorator; the writer emits the
    // source's own `def` spelling.
    let bare = rheo_py::bare_name(name).to_string();
    let params = rheo_py::function_params(&source, name)
        .ok_or_else(|| format!("`{name}` has no parameter list"))?;
    let owned;
    let sentence = match sentence {
        Some(sentence) => sentence,
        None => {
            owned = rheo_py::explain_function(&source, name)?;
            &owned
        }
    };
    let spec = rheo_reason::spec::project_prose("write", sentence)
        .map_err(|reason| format!("{name}: {reason}"))?;
    let ret = rheo_py::function_return(&source, name);
    let made = rheo_py::synthesize_spec_with(
        &bare,
        &params,
        ret.as_deref(),
        rheo_py::is_async(&source, name),
        &spec,
    )
    .map_err(|reason| format!("{name}: {reason}"))?;
    if let Err(mismatch) =
        states_the_sentence(rheo_py::explain_function(&made.source, &bare), &spec)
    {
        return Err(format!(
            "{name}: the emitted body does not restate the sentence it was given \
             ({mismatch}); refused before writing"
        ));
    }
    let mut spliced = source.clone();
    let emitted = indented_at(&source, start, &made.source);
    spliced.replace_range(start..end, &emitted);
    let root = file
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", file.display()))?;
    if !py_covering_test(root, &bare) {
        return Err(format!(
            "no Python test covers `{name}`; refused before writing"
        ));
    }
    py_compile(&spliced)?;
    Ok(WriteProposal {
        unchanged: emitted.trim_end() == slice.trim_end(),
        before: source,
        after: spliced,
    })
}

/// `write <path>:<fn> from "<sentence>"` for TypeScript: the same sentence
/// law and the same splice as `edit_ts`, with the package's `node --test` as
/// the oracle. A new failure restores the file from the backup.
/// `write <file>:<fn>` for Python: the same sentence law, the shared body IR,
/// and the Python emitter. The restate gate is the same; the contract check is
/// `python3 -m py_compile` (there is no Python test runner in this pass).
pub fn write_py(file: &Path, name: &str, sentence: Option<&str>) -> Result<WriteReport, String> {
    let proposal = propose_py_write(file, name, sentence)?;
    let source = proposal.before;
    let spliced = proposal.after;
    let unchanged = proposal.unchanged;
    // The behavioural gate: a covering test must exist, and only a *new*
    // failure reverts the write. A project's pre-existing failure is not this
    // write's defect.
    let root = file
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", file.display()))?;
    let (preexisting, ran) = py_test_report(root)?;
    if ran == 0 {
        return Err(format!(
            "no Python test ran under `unittest discover` for `{name}`; refused before writing"
        ));
    }
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    let (after, _) = py_test_report(root)?;
    let new: Vec<String> = after
        .into_iter()
        .filter(|failure| !preexisting.contains(failure))
        .collect();
    if !new.is_empty() {
        std::fs::copy(&backup, file).map_err(|error| format!("{}: {error}", file.display()))?;
        return Err(format!(
            "write reverted: new failing tests: {}",
            new.join(", ")
        ));
    }
    Ok(WriteReport {
        name: name.to_string(),
        backup,
        unchanged,
        preexisting,
    })
}

/// The directory a Python test run starts in. A bare `cand.py` has an empty
/// parent; `current_dir("")` is ENOENT, so it means the current directory.
fn py_test_dir(root: &Path) -> &Path {
    if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    }
}

/// The failing Python tests under `unittest discover`, by test name. A
/// collection error is a failure too, so a broken harness is visible.
fn py_test_report(root: &Path) -> Result<(Vec<String>, usize), String> {
    let root = py_test_dir(root);
    let (failures, ran) = py_unittest_report(root)?;
    if ran > 0 {
        return Ok((failures, ran));
    }
    // A pytest-style project keeps bare `test_*` functions that `unittest`
    // does not discover; the harness runs them.
    py_function_harness(root)
}

/// The bare-function harness: import each `test*.py`, call every `test_*`
/// function, and report the failures and the count. No pytest dependency.
const PY_FUNCTION_HARNESS: &str = r#"
import importlib.util, inspect, pathlib, sys
sys.path.insert(0, ".")
ran = 0
for path in sorted(pathlib.Path(".").rglob("test*.py")):
    if any(part in (".venv", "__pycache__", ".git") for part in path.parts):
        continue
    try:
        spec = importlib.util.spec_from_file_location(path.stem, path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
    except Exception as error:
        print(f"FAIL {path}::<import>: {type(error).__name__}: {error}")
        continue
    for name, fn in inspect.getmembers(mod, inspect.isfunction):
        if name.startswith("test"):
            ran += 1
            try:
                fn()
            except Exception as error:
                print(f"FAIL {path}::{name}: {type(error).__name__}: {error}")
print(f"RAN {ran}")
"#;

fn py_function_harness(root: &Path) -> Result<(Vec<String>, usize), String> {
    let output = Command::new("python3")
        .args(["-c", PY_FUNCTION_HARNESS])
        .current_dir(root)
        .output()
        .map_err(|error| format!("python3 test harness: {error}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut failures: Vec<String> = Vec::new();
    let mut ran = 0usize;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("FAIL ") {
            // `FAIL <path>::<test>: <Type>: <message>`: the failure's kind is
            // part of its signature, so a test that failed one way before and
            // another way after is a new failure, not a pre-existing one.
            let mut parts = rest.splitn(3, ": ");
            let name = parts.next().unwrap_or(rest).trim();
            let detail = parts.next().map(str::trim).unwrap_or("");
            let signature = if detail.is_empty() {
                name.to_string()
            } else {
                format!("{name}: {detail}")
            };
            if !failures.contains(&signature) {
                failures.push(signature);
            }
        }
        if let Some(rest) = line.strip_prefix("RAN ")
            && let Ok(count) = rest.trim().parse::<usize>()
        {
            ran = count;
        }
    }
    Ok((failures, ran))
}

fn py_unittest_report(root: &Path) -> Result<(Vec<String>, usize), String> {
    let output = Command::new("python3")
        .args(["-m", "unittest", "discover", "-s", ".", "-p", "test*.py"])
        .current_dir(root)
        .output()
        .map_err(|error| format!("python3 -m unittest: {error}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut failures: Vec<String> = Vec::new();
    let mut ran = 0usize;
    // The exception line of a traceback starts at column zero: `AssertionError:
    // …` or `NameError: …`. It names the failure's kind, and a kind that
    // changes between the two runs is a new failure.
    let mut pending: Option<String> = None;
    for line in text.lines() {
        if let Some(rest) = line
            .strip_prefix("FAIL: ")
            .or_else(|| line.strip_prefix("ERROR: "))
        {
            pending = Some(rest.split(" (").next().unwrap_or(rest).trim().to_string());
            continue;
        }
        if let Some(name) = pending.clone()
            && let Some((kind, message)) = line.split_once(": ")
            && kind.chars().next().is_some_and(char::is_uppercase)
            && kind
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
        {
            let signature = format!("{name}: {kind}: {message}");
            if !failures.contains(&signature) {
                failures.push(signature);
            }
            pending = None;
        }
        if let Some(rest) = line.trim().strip_prefix("Ran ")
            && let Some(count) = rest.split(' ').next()
            && let Ok(count) = count.parse::<usize>()
        {
            ran = count;
        }
    }
    Ok((failures, ran))
}

/// A Python syntax gate: the spliced source must compile before it is kept.
fn py_compile(source: &str) -> Result<(), String> {
    // One path per call: a test suite runs these concurrently, and a file
    // named only by the process id is shared state between two writes.
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("rheo-write-{}-{sequence}.py", std::process::id()));
    std::fs::write(&path, source).map_err(|error| format!("{}: {error}", path.display()))?;
    let output = Command::new("python3")
        .arg("-m")
        .arg("py_compile")
        .arg(&path)
        .output()
        .map_err(|error| format!("python3 -m py_compile: {error}"))?;
    let _ = std::fs::remove_file(&path);
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "python3 -m py_compile failed\n{}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

pub fn propose_ts_write(
    file: &Path,
    name: &str,
    sentence: Option<&str>,
) -> Result<WriteProposal, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let _package = package_root(file)?;
    let (start, end) = rheo_ts::function_range(&source, name)
        .ok_or_else(|| not_a_function(file, &source, name))?;
    let slice = &source[start..end];
    let site = rheo_ts::call_site(&source, name);
    // No sentence given: the function's own explanation is the sentence. This
    // is the dogfood path, as in the Rust write.
    let owned;
    let sentence = match sentence {
        Some(sentence) => sentence,
        None => {
            owned = rheo_ts::explain_function(&source, name)?;
            &owned
        }
    };
    // A natural phrase maps through the declared TypeScript lexicon first; a
    // sentence already in the clause grammar is used as it stands.
    let attempt = |text: &str| -> Result<rheo_reason::spec::Spec, String> {
        rheo_reason::spec::project_prose("write", text)
            .map_err(|reason| format!("{name}: {reason}"))
    };
    use rheo_reason::code_phrase::TranslateError;
    let spec = match rheo_reason::code_phrase::translate(
        rheo_reason::code_phrase::Language::TypeScript,
        sentence,
    ) {
        Ok(mapped) => attempt(&mapped).or_else(|_| attempt(sentence))?,
        Err(TranslateError::NotAPhrase) => attempt(sentence)?,
        Err(TranslateError::Refused(reason)) => return Err(format!("{name}: {reason}")),
    };
    let made = match &site {
        Some(site) => site
            .synthesize(&spec, &source)
            .map_err(|reason| format!("{name}: {reason}"))?,
        None => {
            let header = rheo_ts::function_declaration(slice)
                .ok_or_else(|| format!("`{name}` has no body"))?;
            ts_synth(&spec, header, &source, slice).map_err(|reason| format!("{name}: {reason}"))?
        }
    };
    if let Err(mismatch) = states_the_sentence(rheo_ts::explain_slice(&made.source, name), &spec) {
        return Err(format!(
            "{name}: the emitted body does not restate the sentence it was given \
             ({mismatch}); refused before writing"
        ));
    }
    let mut spliced = source.clone();
    spliced.replace_range(start..end, made.source.trim_end_matches('\n'));
    Ok(WriteProposal {
        before: source,
        after: spliced,
        unchanged: false,
    })
}

pub fn write_ts(file: &Path, name: &str, sentence: Option<&str>) -> Result<WriteReport, String> {
    let proposal = propose_ts_write(file, name, sentence)?;
    let source = proposal.before;
    let spliced = proposal.after;
    let package = package_root(file)?;
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    // The same gate as the Rust write: a test that was already failing is not
    // this write's defect, so only a *new* failure reverts it.
    let report = |preexisting: Vec<String>| WriteReport {
        name: name.to_string(),
        backup: backup.clone(),
        unchanged: false,
        preexisting,
    };
    match node_test_failures(&package) {
        Ok(failures) if failures.is_empty() => Ok(report(Vec::new())),
        Ok(failures) => {
            std::fs::write(file, &source)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let baseline = node_test_failures(&package).unwrap_or_default();
            std::fs::write(file, &spliced)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let new_failures: Vec<String> = failures
                .iter()
                .filter(|name| !baseline.contains(*name))
                .cloned()
                .collect();
            if new_failures.is_empty() {
                Ok(report(failures.into_iter().collect()))
            } else {
                let _ = std::fs::copy(&backup, file);
                Err(format!(
                    "write reverted: new failing tests: {}",
                    new_failures.join(", ")
                ))
            }
        }
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("write reverted: {reason}"))
        }
    }
}

/// The scalar-writer collapse: the functions the macro replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScalarWriterReport {
    pub names: Vec<String>,
}

/// Replace a group of byte-identical scalar writers (`value.to_le_bytes()`)
/// with one macro and its invocations, and gate the write by the crate suite.
/// This is the typed-delegate shape: the bodies differ only in the parameter
/// type, so one macro emits every spelling.
pub struct ScalarWriterPlan {
    pub before: String,
    pub after: String,
    pub names: Vec<String>,
}

/// The scalar-writer fold without writing: before/after text for the shared
/// `ChangePlan` writer.
pub fn plan_collapse_scalar_writers(file: &Path) -> Result<Option<ScalarWriterPlan>, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let Some(group) = rheo_reason::code_source::scalar_writers(&source) else {
        return Ok(None);
    };
    let insert_at = group
        .spans
        .iter()
        .map(|(start, _)| *start)
        .min()
        .unwrap_or(0);
    let mut spliced = source.clone();
    for (start, end) in group.spans.iter().rev() {
        let mut end = *end;
        if spliced[end..].starts_with('\n') {
            end += 1;
        }
        spliced.replace_range(*start..end, "");
    }
    spliced.insert_str(insert_at.min(spliced.len()), &group.block);
    if spliced == source {
        return Ok(None);
    }
    Ok(Some(ScalarWriterPlan {
        before: source,
        after: spliced,
        names: group.names,
    }))
}

pub fn collapse_scalar_writers(file: &Path) -> Result<Option<ScalarWriterReport>, String> {
    let Some(plan) = plan_collapse_scalar_writers(file)? else {
        return Ok(None);
    };
    let source = plan.before;
    let spliced = plan.after;
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    match cargo_test_failures(file) {
        Ok(failures) if failures.is_empty() => Ok(Some(ScalarWriterReport { names: plan.names })),
        Ok(failures) => {
            std::fs::write(file, &source)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            let baseline = cargo_test_failures(file).unwrap_or_default();
            let new_failures: Vec<String> = failures
                .iter()
                .filter(|name| !baseline.contains(*name))
                .cloned()
                .collect();
            if new_failures.is_empty() {
                {
                    let (path, text) = (file, &spliced);
                    let _ = std::fs::write(path, text);
                }
                return Ok(Some(ScalarWriterReport { names: plan.names }));
            }
            let _ = std::fs::copy(&backup, file);
            Err(format!(
                "scalar writers reverted: new failing tests: {}",
                new_failures.join(", ")
            ))
        }
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("scalar writers reverted: {reason}"))
        }
    }
}

/// A duplicate cut: the copies removed and the name retained.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupeReport {
    pub removed: Vec<String>,
    pub kept: String,
    pub backup: Option<PathBuf>,
}

/// Cut identical-body free-function copies in one file: delete the copy
/// (doc comment included), rename its call sites to the retained name, and
/// gate the write by the crate suite. A new failing test restores the file.
///
/// Only the shape the engine can prove is cut: a same-file free function with
/// an identical signature (name excluded) and body. A method on another
/// `impl` binds a different type and is refused by `identical_pairs`.
struct DedupeEntry {
    file: PathBuf,
    name: String,
    start: usize,
    end: usize,
    key: (String, String, String),
}

struct DedupePlan {
    texts: Vec<(PathBuf, String)>,
    entries: Vec<DedupeEntry>,
    cuts: Vec<(usize, String)>,
    keepers: std::collections::BTreeSet<usize>,
}

/// The duplicate fold without writing: the names and the retained name.
pub fn preview_dedupe_identical_file(file: &Path) -> Result<Option<DedupeReport>, String> {
    let Some(plan) = dedupe_plan(file)? else {
        return Ok(None);
    };
    Ok(Some(DedupeReport {
        removed: plan
            .cuts
            .iter()
            .map(|(index, _)| plan.entries[*index].name.clone())
            .collect(),
        kept: plan.cuts[0].1.clone(),
        backup: None,
    }))
}

fn dedupe_plan(file: &Path) -> Result<Option<DedupePlan>, String> {
    let dir = crate_dir(file)?;
    // The library modules only: an example, a test, or a bench is a separate
    // compilation unit, and a `pub(crate)` body is not visible there.
    let src = dir.join("src");
    let files = rust_files_under(if src.is_dir() { &src } else { dir });
    let mut texts: Vec<(PathBuf, String)> = Vec::new();
    for path in &files {
        if let Ok(text) = std::fs::read_to_string(path) {
            texts.push((path.clone(), text));
        }
    }
    let mut entries: Vec<DedupeEntry> = Vec::new();
    for (path, text) in &texts {
        for (printed, at) in rheo_reason::code_source::function_entries(text) {
            // The same visibility law as `identical_pairs`: a bare `pub` name
            // is API, and deleting or renaming it is a contract change.
            if rheo_reason::code_source::external_public(text, at) {
                continue;
            }
            let Some(slice) = rheo_reason::code_source::function_slice(text, &printed) else {
                continue;
            };
            if slice.contains("self") {
                continue;
            }
            let Some(open) = slice.find('{') else {
                continue;
            };
            let header = slice[..open]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let header = match header.split_once('(') {
                Some((before, after)) => {
                    let mut words: Vec<&str> = before.split(' ').collect();
                    if let Some(last) = words.last_mut() {
                        *last = "?";
                    }
                    format!("{}({after}", words.join(" "))
                }
                None => header,
            };
            let body = slice[open..]
                .trim_end_matches('}')
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if body.is_empty() {
                continue;
            }
            let start = item_start(text, at);
            let prefix = text[start..at].trim().to_string();
            entries.push(DedupeEntry {
                file: path.clone(),
                name: printed,
                start,
                end: at + slice.len(),
                key: (header, body, prefix),
            });
        }
    }
    // Identical copies across files are one operation; a same-file pair is the
    // same law with one file. A group with one occurrence is not a duplicate.
    let mut groups: std::collections::BTreeMap<(String, String, String), Vec<usize>> =
        Default::default();
    for (index, entry) in entries.iter().enumerate() {
        groups.entry(entry.key.clone()).or_default().push(index);
    }
    let mut cuts: Vec<(usize, String)> = Vec::new(); // (copy index, kept name)
    for members in groups.values() {
        if members.len() < 2 {
            continue;
        }
        // A crate-wide sweep cuts every pair at once; scoping to the file the
        // caller named keeps the suite gate's failure surface small.
        if !members.iter().any(|member| entries[*member].file == file) {
            continue;
        }
        let kept = &entries[members[0]];
        let cross_file = members
            .iter()
            .any(|member| entries[*member].file != kept.file);
        // A name with any other definition (a different body) cannot be
        // imported safely: the modules would disagree about what it means.
        let name_occurrences = entries
            .iter()
            .filter(|entry| entry.name == kept.name)
            .count();
        if cross_file && name_occurrences > members.len() {
            continue;
        }
        for member in &members[1..] {
            let copy = &entries[*member];
            // Across modules only a same-name copy is a pure duplicate: a
            // rename there can collide with a local name, so it is refused.
            if cross_file && copy.name != kept.name {
                continue;
            }
            cuts.push((*member, kept.name.clone()));
        }
    }
    if cuts.is_empty() {
        return Ok(None);
    }
    // The retained definitions become reachable from every caller module.
    let mut keepers: std::collections::BTreeSet<usize> = Default::default();
    for (_, kept) in &cuts {
        if let Some(index) = entries.iter().position(|entry| &entry.name == kept) {
            keepers.insert(index);
        }
    }
    Ok(Some(DedupePlan {
        texts,
        entries,
        cuts,
        keepers,
    }))
}

pub struct DedupeFilePlan {
    pub report: DedupeReport,
    pub changes: Vec<(PathBuf, String, String)>,
}

/// The duplicate fold without writing: every changed file has before/after
/// text for the shared `ChangePlan` writer.
pub fn plan_dedupe_identical_file(file: &Path) -> Result<Option<DedupeFilePlan>, String> {
    let Some(DedupePlan {
        texts,
        entries,
        cuts,
        keepers,
    }) = dedupe_plan(file)?
    else {
        return Ok(None);
    };
    let dir = crate_dir(file)?;
    // Apply: delete the copies, rename their calls crate-wide, make the kept
    // function `pub(crate)`, and import it where it is now called.
    let mut next: std::collections::BTreeMap<PathBuf, String> = texts.iter().cloned().collect();
    let mut by_file: std::collections::BTreeMap<PathBuf, Vec<(usize, usize)>> = Default::default();
    for (index, _) in &cuts {
        let entry = &entries[*index];
        by_file
            .entry(entry.file.clone())
            .or_default()
            .push((entry.start, entry.end));
    }
    for (path, mut spans) in by_file {
        let text = next.get_mut(&path).expect("read above");
        spans.sort_by_key(|(start, _)| *start);
        for (start, end) in spans.iter().rev() {
            let mut end = *end;
            if text[end..].starts_with('\n') {
                end += 1;
            }
            text.replace_range(*start..end, "");
        }
    }
    for (index, kept) in &cuts {
        let copy = &entries[*index].name;
        if copy == kept {
            continue;
        }
        for text in next.values_mut() {
            *text = text.replace(&format!("{copy}("), &format!("{kept}("));
        }
    }
    for index in &keepers {
        let entry = &entries[*index];
        let Some(text) = next.get_mut(&entry.file) else {
            continue;
        };
        let slice = rheo_reason::code_source::function_slice(text, &entry.name)
            .unwrap_or_default()
            .to_string();
        if !slice.starts_with("pub")
            && !slice.starts_with("pub(crate)")
            && let Some(at) = text.find(&format!("fn {}(", entry.name))
        {
            text.replace_range(at..at, "pub(crate) ");
        }
    }
    // The module a kept function lives in, from the crate's `src` root.
    let module_of = |path: &Path| -> Option<String> {
        let src = dir.join("src");
        let rel = path.strip_prefix(&src).ok()?;
        let mut parts: Vec<String> = rel
            .with_extension("")
            .components()
            .map(|part| part.as_os_str().to_string_lossy().to_string())
            .collect();
        if parts.last().is_some_and(|last| last == "mod") {
            parts.pop();
        }
        (!parts.is_empty()).then(|| format!("crate::{}", parts.join("::")))
    };
    // Only a file whose copy was deleted needs the retained name imported. A
    // caller that never held a copy already resolves its own name.
    let removed_files: std::collections::BTreeSet<PathBuf> = cuts
        .iter()
        .map(|(index, _)| entries[*index].file.clone())
        .collect();
    for (index, kept) in &cuts {
        let entry = &entries[*index];
        let _ = entry;
        let Some(keeper) = keepers
            .iter()
            .find(|index| entries[**index].name == *kept)
            .map(|index| &entries[*index])
        else {
            continue;
        };
        let Some(module) = module_of(&keeper.file) else {
            continue;
        };
        let import = format!("use {module}::{};", keeper.name);
        for (path, text) in next.iter_mut() {
            if *path == keeper.file || !removed_files.contains(path) {
                continue;
            }
            if !text.contains(&format!("{}(", keeper.name)) {
                continue;
            }
            if text.contains(&import) {
                continue;
            }
            let lines: Vec<&str> = text.lines().collect();
            let last_use = lines
                .iter()
                .enumerate()
                .filter(|(_, line)| line.starts_with("use "))
                .map(|(at, _)| at)
                .next_back();
            let insert_at = last_use.map(|at| at + 1).unwrap_or(0);
            let mut rebuilt = String::new();
            for (at, line) in lines.iter().enumerate() {
                if at == insert_at {
                    rebuilt.push_str(&import);
                    rebuilt.push('\n');
                }
                rebuilt.push_str(line);
                rebuilt.push('\n');
            }
            if insert_at >= lines.len() {
                rebuilt.push_str(&import);
                rebuilt.push('\n');
            }
            *text = rebuilt;
        }
    }
    if next
        .iter()
        .all(|(path, text)| texts.iter().any(|(p, t)| p == path && t == text))
    {
        return Ok(None);
    }
    let changes: Vec<(PathBuf, String, String)> = next
        .iter()
        .filter_map(|(path, text)| {
            let before = texts
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, t)| t.clone())?;
            (before != *text).then(|| (path.clone(), before, text.clone()))
        })
        .collect();
    if changes.is_empty() {
        return Ok(None);
    }
    Ok(Some(DedupeFilePlan {
        report: DedupeReport {
            removed: cuts
                .iter()
                .map(|(index, _)| entries[*index].name.clone())
                .collect(),
            kept: cuts[0].1.clone(),
            backup: None,
        },
        changes,
    }))
}

pub fn dedupe_identical_file(file: &Path) -> Result<Option<DedupeReport>, String> {
    let Some(plan) = plan_dedupe_identical_file(file)? else {
        return Ok(None);
    };
    let before: Vec<(PathBuf, String)> = plan
        .changes
        .iter()
        .map(|(path, before, _)| (path.clone(), before.clone()))
        .collect();
    for (path, _, after) in &plan.changes {
        std::fs::write(path, after).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    let restore = |texts: &[(PathBuf, String)]| {
        for (path, text) in texts {
            let _ = std::fs::write(path, text);
        }
    };
    match cargo_test_failures(file) {
        Ok(failures) if failures.is_empty() => Ok(Some(plan.report)),
        Ok(failures) => {
            restore(&before);
            let baseline = cargo_test_failures(file).unwrap_or_default();
            let new_failures: Vec<String> = failures
                .iter()
                .filter(|name| !baseline.contains(*name))
                .cloned()
                .collect();
            if !new_failures.is_empty() {
                return Err(format!(
                    "dedupe reverted: new failing tests: {}",
                    new_failures.join(", ")
                ));
            }
            for (path, _, after) in &plan.changes {
                let _ = std::fs::write(path, after);
            }
            Ok(Some(plan.report))
        }
        Err(reason) => {
            restore(&before);
            Err(format!("dedupe reverted: {reason}"))
        }
    }
}

/// The `.rs` files under a crate directory, `target` excluded.
fn rust_files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == "target") {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }
    out
}

/// The crate directory of a Rust file./// The crate directory of a Rust file.
fn crate_dir(file: &Path) -> Result<&Path, String> {
    let mut dir = file.parent().ok_or("the file has no directory")?;
    loop {
        if dir.join("Cargo.toml").is_file() {
            return Ok(dir);
        }
        dir = dir.parent().ok_or("no Cargo.toml above the file")?;
    }
}

/// The names of the failing tests, or the compiler's message when the crate
/// does not build (no test can run, so nothing is masked).
fn cargo_test_failures(file: &Path) -> Result<std::collections::BTreeSet<String>, String> {
    let dir = crate_dir(file)?;
    let output = std::process::Command::new("cargo")
        .arg("test")
        .arg("--quiet")
        .current_dir(dir)
        .output()
        .map_err(|error| format!("cargo test: {error}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        return Ok(std::collections::BTreeSet::new());
    }
    if text.contains("could not compile") {
        return Err(text);
    }
    // libtest prints a `failures:` block; the first is the stdout section,
    // the second lists the names. A name is indented and has no `----`.
    let mut names = std::collections::BTreeSet::new();
    let mut in_block = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "failures:" {
            in_block = true;
            continue;
        }
        if !in_block {
            continue;
        }
        if trimmed.is_empty() {
            // A blank line ends the first block; the second block is names.
            continue;
        }
        if trimmed.starts_with("----") || trimmed.starts_with("test result") {
            in_block = false;
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            names.insert(trimmed.to_string());
        }
    }
    if names.is_empty() {
        return Err(text);
    }
    Ok(names)
}

/// One pass over a TypeScript file: explain each function, re-emit it from its
/// sentence with its own header, splice every rewrite, and run the package's
/// tests once. A failure restores the whole file.
pub fn optimize_ts(file: &Path) -> Result<OptimizeReport, String> {
    optimize_ts_with(file, None, false)
}

/// `simplify <file>` for TypeScript, previewed.
pub fn preview_ts(file: &Path) -> Result<OptimizeReport, String> {
    optimize_ts_with(file, None, true)
}

fn optimize_ts_with(
    file: &Path,
    only: Option<&str>,
    preview: bool,
) -> Result<OptimizeReport, String> {
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    // A preview needs no test harness: a bare directory (no `package.json`)
    // still previews, because nothing is written and nothing is run. Only the
    // write pass roots the package it will test.
    let package = match package_root(file) {
        Ok(package) => Some(package),
        Err(reason) if !preview => return Err(reason),
        Err(_) => None,
    };
    let mut report = empty_report();
    let package_classes = package
        .as_deref()
        .map(declared_package_classes_ts)
        .unwrap_or_default();
    let classes = file_classes_ts(&source, &package_classes);
    let mut candidates: Vec<(usize, usize, String, String, bool)> = Vec::new();
    let mut seen = false;
    for name in rheo_ts::function_names(&source) {
        if only.is_some_and(|wanted| wanted != name) {
            continue;
        }
        seen = true;
        // The optimizer's laws read a body, not a call wrapper; a callable is
        // left to its own writer.
        if rheo_ts::is_callable(&source, &name) {
            report.unchanged.push(name);
            continue;
        }
        let Some((start, end)) = rheo_ts::function_range(&source, &name) else {
            continue;
        };
        // A real package can hand the reader a range its own source cannot
        // hold (a Svelte rune file did: 9490 > 9452). A range outside the file
        // is a named refusal, never a panic at the splice.
        if start > end || end > source.len() {
            report.refused.push((
                name.clone(),
                format!("the function range {start}..{end} is outside the file"),
            ));
            continue;
        }
        let slice = &source[start..end];
        let Some(header) = rheo_ts::function_header(slice) else {
            continue;
        };
        let prose = match rheo_ts::explain_slice(slice, &name) {
            Ok(prose) => prose,
            Err(reason) => {
                if gate_refused_with_law_ts(slice, &classes) {
                    report.gate_refused_with_law += 1;
                    report.gate_refused_with_law_names.push(name.clone());
                }
                report.refused.push((name, reason));
                continue;
            }
        };
        let spec = match rheo_reason::spec::project_prose("optimize", &prose) {
            Ok(spec) => spec,
            Err(reason) => {
                if gate_refused_with_law_ts(slice, &classes) {
                    report.gate_refused_with_law += 1;
                    report.gate_refused_with_law_names.push(name.clone());
                }
                report.refused.push((name, reason));
                continue;
            }
        };
        let generated = match ts_synth(&spec, &header, &source, slice) {
            Ok(generated) => generated,
            Err(reason) => {
                if gate_refused_with_law_ts(slice, &classes) {
                    report.gate_refused_with_law += 1;
                    report.gate_refused_with_law_names.push(name.clone());
                }
                report.refused.push((name, reason));
                continue;
            }
        };
        // The laws edit the source, not the print: a binding the source wrote
        // plainly is inlined where it stands, so comments and layout survive.
        let (source_lawed, source_laws) = ts_source_laws(slice, &classes, Some(&name));

        // The print is the canonical fallback for a body no source law fires on.
        let (generated_source, inlined) = rheo_reason::optimize::inline_returns_with_syntax(
            &generated.source,
            TS_LOCALS,
            &rheo_reason::optimize::TS_LINE,
        );
        let (generated_source, _tail_folded) =
            rheo_reason::optimize::fold_return_locals_with_syntax(
                &generated_source,
                TS_LOCALS,
                &rheo_reason::optimize::TS_LINE,
            );
        let (generated_source, called) = rheo_reason::optimize::inline_call_argument_with_syntax(
            &generated_source,
            TS_LOCALS,
            &rheo_reason::optimize::TS_LINE,
        );
        let (generated_source, built) = rheo_reason::optimize::inline_sole_field_with_locals(
            &generated_source,
            &rheo_ts::TS,
            TS_LOCALS,
        );
        let (generated_source, dropped) =
            rheo_reason::optimize::drop_dead_stores(&generated_source);
        if std::env::var_os("RHEO_OPT_DEBUG").is_some() {
            eprintln!(
                "{name}: source {source_laws} law(s); print {inlined} inlined, {called} called, {built} built, {dropped} dropped\n--- source lawed ---\n{source_lawed}\n--- generated ---\n{generated_source}\n--- source ---\n{slice}\n---"
            );
        }
        let candidate = if source_laws > 0 {
            source_lawed
        } else {
            // The print is spliced only behind a closed round trip: the same
            // sentence must re-explain from it. Without this a writer error (a
            // signature-only candidate) was written and only `node --test`
            // caught it.
            let closed =
                rheo_ts::explain_slice(&generated_source, &name).is_ok_and(|text| text == prose);
            if !closed {
                report.unchanged.push(name);
                continue;
            }
            generated_source
        };
        // A candidate that differs only in layout is not a rewrite: the
        // normalized body is the same program, and a blank line is not a
        // finding. Compare before proposing, whatever produced it.
        // The token stream decides: a candidate that differs only in layout
        // (a blank line, an indentation) is the same program, not a finding.
        if squeezed(slice) == squeezed(&candidate) {
            report.unchanged.push(name);
            continue;
        }
        // No package, no covering test: the preview reports `no test`, which is
        // what a bare directory can prove — unless a **line law** states the
        // splice, in which case the law is its own witness and the package's
        // test script is the oracle (the same law as the Rust path).
        let covering = package
            .as_deref()
            .is_some_and(|package| ts_covering_test(package, &name));
        let law_witness = !covering && source_laws > 0;
        if law_witness {
            report.law_proven.push(name.clone());
        }
        let covered = covering || law_witness;
        if !covered {
            report.no_test.push(name.clone());
            if !preview {
                continue;
            }
        }
        // A comment is documentation the sentence cannot carry. A rewrite that
        // would drop one is refused, not applied.
        // A comment is documentation the sentence cannot carry. A rewrite that
        // would drop one is refused, not applied. A kept arm keeps its
        // comment: the splice leaves the line untouched.
        if has_comment(slice) && !has_comment(&candidate) {
            report
                .refused
                .push((name, "the rewrite would drop a comment".to_string()));
            continue;
        }
        // The same proof obligation as Rust: a line law is its own witness;
        // the erasure guard protects the sentence writer.
        if source_laws == 0
            && let Some(erased) = rheo_reason::optimize::erased_binding(
                slice,
                &candidate,
                &["let ", "const ", "var "],
            )
        {
            report
                .refused
                .push((name, format!("the rewrite erases the binding `{erased}`")));
            continue;
        }
        // A rewrite is not an improvement if it is taller: a returned ternary
        // and a guard plus a return state the same sentence, and the taller
        // form is a translation choice, not a simplification.
        let height = |body: &str| body.lines().filter(|line| !line.trim().is_empty()).count();
        // A certified law may be taller: the lookup's index build is an
        // algorithmic win (comparisons, not lines). The sentence writer keeps
        // the height guard; a law is its own witness.
        if source_laws == 0 && height(&candidate) > height(slice) {
            report
                .refused
                .push((name, "the canonical form is taller".to_string()));
            continue;
        }
        candidates.push((start, end, name, candidate, covered));
    }
    if let Some(wanted) = only
        && !seen
    {
        return Err(not_a_function(file, &source, wanted));
    }
    if candidates.is_empty() {
        return Ok(report);
    }
    // A method nested in a function is two candidates over one span. The
    // outer sentence-writer print is the wider claim; prefer the inner, local
    // rewrite and name the outer as covered. A partial overlap is ambiguous and
    // refuses before any splice.
    let mut ordered = candidates.clone();
    ordered.sort_by_key(|(start, end, _, _, _)| (*start, std::cmp::Reverse(*end)));
    let mut kept: Vec<(usize, usize, String, String, bool)> = Vec::new();
    for candidate in ordered {
        match kept.last() {
            Some(last) if candidate.0 < last.1 => {
                if candidate.1 <= last.1 {
                    let outer = kept.pop().expect("last");
                    report.refused.push((
                        outer.2,
                        "a nested inner rewrite covers this range".to_string(),
                    ));
                    kept.push(candidate);
                } else {
                    return Err(format!(
                        "`{}` and `{}` have overlapping slices",
                        kept.last().expect("last").2,
                        candidate.2
                    ));
                }
            }
            _ => kept.push(candidate),
        }
    }
    let candidates = kept;
    let mut spliced = source.clone();
    // Splice from the **highest start** down: the candidate list is in name
    // order, not source order, and a shorter replacement at a lower start
    // would invalidate a higher range (a real Svelte rune file panicked here).
    let mut splice_order = candidates.clone();
    splice_order.sort_by_key(|(start, _, _, _, _)| *start);
    for (start, end, _, text, _) in splice_order.iter().rev() {
        let insert = ts_insert(&source, *end, text);
        spliced.replace_range(*start..*end, &insert);
    }
    if preview {
        report.edits = candidates
            .iter()
            .map(|(start, end, name, text, applies)| OptimizeEdit {
                name: name.clone(),
                before: source[*start..*end].to_string(),
                after: ts_insert(&source, *end, text),
                applies: *applies,
            })
            .collect();
        report.proposal = Some(spliced);
        return Ok(report);
    }
    let backup = backup_path(file);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    let package = package
        .as_deref()
        .ok_or_else(|| "the write pass needs the package that runs its test".to_string())?;
    // A pre-existing failure keeps its identity: capture what failed before the
    // rewrite; a rewrite that adds no new failure is still accepted.
    let baseline = ts_suite(package)
        .map(|(_, output)| failing_signatures(&output))
        .unwrap_or_default();
    std::fs::write(file, &spliced).map_err(|error| format!("{}: {error}", file.display()))?;
    match run_ts_tests_against(package, &baseline) {
        Ok(()) => {
            report.rewritten = candidates
                .iter()
                .map(|(_, _, name, _, _)| name.clone())
                .collect();
            report.backup = Some(backup);
            Ok(report)
        }
        Err(reason) => {
            let _ = std::fs::copy(&backup, file);
            Err(format!("batch reverted: {reason}"))
        }
    }
}

/// The TypeScript splice for one candidate: the printed body already ends in a
/// newline, and the source's own newline follows the slice; keep one.
fn ts_insert(source: &str, end: usize, text: &str) -> String {
    let mut insert = text.to_string();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    insert
}

/// Emit a TypeScript body in the file's own indentation unit. The emitter's
/// two spaces are a default; a tab-indented file keeps its tabs.
fn ts_synth(
    spec: &rheo_reason::spec::Spec,
    header: &str,
    source: &str,
    slice: &str,
) -> Result<rheo_ts::GeneratedTs, String> {
    rheo_ts::synthesize_spec_in(spec, header, rheo_ts::arrow_expression(slice))
        .map(|made| made.in_unit(rheo_ts::indent_unit(source)))
}

/// Whether a body carries a comment. A comment is text the sentence cannot
/// carry, so a rewrite that would drop one is refused: the code may be the
/// same, the documentation is not.
/// Rewrite a commented body line by line: generated lines replace the code,
/// and every comment-only line stays where the reader put it. `None` when the
/// two bodies do not align, which is a refusal rather than a guess.
fn patch_text(current: &str, generated: &str) -> Option<String> {
    let comment = |line: &str| {
        let text = line.trim();
        text.starts_with("//")
            || text.starts_with("/*")
            || text.starts_with('*')
            || text.starts_with("*/")
    };
    // A rewrite may not change bytes without changing tokens: a body whose
    // token stream is identical is written back as it stands, layout included.
    if squeezed(current) == squeezed(generated) {
        return Some(current.to_string());
    }
    let current_lines: Vec<&str> = current.lines().collect();
    let generated_lines: Vec<&str> = generated.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut at = 0usize;
    let mut matched = false;
    for line in &current_lines {
        if comment(line) {
            out.push((*line).to_string());
            continue;
        }
        if at < generated_lines.len() && normalize_body(generated_lines[at]) == normalize_body(line)
        {
            out.push((*line).to_string());
            at += 1;
            matched = true;
            continue;
        }
        // Lines the law inserted here come before this one.
        let ahead = generated_lines[at..]
            .iter()
            .position(|candidate| normalize_body(candidate) == normalize_body(line));
        if let Some(inserted) = ahead {
            for candidate in &generated_lines[at..at + inserted] {
                out.push((*candidate).to_string());
            }
            out.push((*line).to_string());
            at += inserted + 1;
            matched = true;
        }
        // A line the law removed is skipped.
    }
    for candidate in &generated_lines[at..] {
        out.push((*candidate).to_string());
    }
    matched.then(|| out.join("\n"))
}

/// The body's own leading whitespace, taken from its first non-empty line.
/// A top-level function's body is four spaces deep; a method in an `impl` is
/// eight, and the splice must not flatten them together.
fn body_indent(body: &str) -> String {
    body.lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| line[..line.len() - line.trim_start().len()].to_string())
        .unwrap_or_default()
}

/// Put a body's relative lines back at the depth the source had. A method in an
/// `impl` is two levels deep, not one.
fn at_indent(body: &str, indent: &str) -> String {
    body.lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Strip the common indent, so a body can be placed at the source's indent.
fn dedent(body: &str) -> String {
    let indent = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    body.lines()
        .map(|line| line.get(indent..).unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The token stream: comments, whitespace and terminators gone. Two bodies that
/// agree here are the same program written differently.
fn squeezed(body: &str) -> String {
    normalize_body(body)
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

fn has_comment(body: &str) -> bool {
    rheo_rust::code_prose::strip_comments(body) != body
        || rheo_reason::code_source::strip_block_comments(body) != body
}

fn normalize_body(body: &str) -> String {
    // The reader strips comments before any law and never quotes them, so the
    // comparison sees the code it actually read (decision 0145). Both comment
    // forms: a block comment is as invisible to a law as a line one.
    let body = rheo_rust::code_prose::strip_comments(body);
    let body = rheo_reason::code_source::strip_block_comments(&body);
    let body = rheo_reason::code_source::normalize_code(&body);
    // A terminator is the emitter's, not the meaning's: `x()` and `x();` are
    // the same statement, so a body that differs only there needs no rewrite.
    // A `;` inside `';'` is data, so only code positions lose it.
    let mask = rheo_reason::code_source::code_mask(&body);
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len());
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        let code = mask.get(at).copied().unwrap_or(true);
        if ch == ';' && code {
            at += 1;
            continue;
        }
        // A trailing comma before `}` is optional punctuation: `None => g()`
        // and `None => g(),` are the same arm. Inside a string it is data.
        if ch == ',' && code {
            let mut next = at + 1;
            while chars.get(next).is_some_and(|c| c.is_whitespace()) {
                next += 1;
            }
            if chars.get(next) == Some(&'}') {
                at += 1;
                continue;
            }
        }
        out.push(ch);
        at += 1;
    }
    out
}

pub fn package_root(file: &Path) -> Result<PathBuf, String> {
    let mut dir = file.parent();
    while let Some(current) = dir {
        if current.join("package.json").is_file() {
            return Ok(if current.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                current.to_path_buf()
            });
        }
        dir = current.parent();
    }
    Err(
        "no package.json above the TypeScript file; the write pass roots the package there \
         and runs `node --test`"
            .to_string(),
    )
}

/// Run the package's own test script when it declares one, else `node --test`.
/// The script is the package's oracle: a failure reverts the batch; a missing
/// runner falls back to `node --test`, and when neither runs the refusal names
/// the runner the package asked for.
/// Run the package's suite and return `(success, combined output)`.
fn ts_suite(dir: &Path) -> Result<(bool, String), String> {
    if let Some(script) = test_script(dir) {
        let manager = package_manager(dir);
        match Command::new(manager)
            .args(["run", "test"])
            .current_dir(dir)
            .output()
        {
            Ok(output) => {
                let text = format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                );
                return Ok((output.status.success(), text));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let _ = script;
            }
            Err(error) => return Err(format!("`{manager} run test`: {error}")),
        }
    }
    let output = Command::new("node")
        .arg("--test")
        .current_dir(dir)
        .output()
        .map_err(|error| format!("node --test: {error}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok((output.status.success(), text))
}

/// Failing-test identities in a runner's output: a `FAIL` file (vitest/jest),
/// a TAP `not ok`, or a jest `✕`. A pre-existing failure keeps its identity
/// when every failure after the rewrite was already failing before it.
fn failing_signatures(output: &str) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for line in output.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("FAIL ") {
            let file = rest.split(" > ").next().unwrap_or(rest).trim();
            let file = file.trim_start_matches("./");
            if !file.is_empty() {
                out.insert(file.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("not ok ") {
            let name = rest.split(" - ").nth(1).unwrap_or(rest).trim();
            if !name.is_empty() {
                out.insert(name.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("✕ ") {
            out.insert(rest.trim().to_string());
        } else if let Some(rest) = line.strip_prefix("(fail) ") {
            // Bun appends a timing suffix: `name [3.42ms]`. The identity is
            // the name, not the duration.
            let name = rest.trim();
            let name = name
                .rsplit_once(" [")
                .filter(|(_, timing)| {
                    let timing = timing.trim_end_matches(']');
                    let number = timing
                        .trim_end_matches("ms")
                        .trim_end_matches('s')
                        .parse::<f64>();
                    number.is_ok()
                })
                .map(|(name, _)| name)
                .unwrap_or(name);
            out.insert(name.to_string());
        }
    }
    out
}

/// Run the suite; a failure is acceptable only when its signatures were all
/// failing before the rewrite (the pre-existing-failure identity).
fn run_ts_tests_against(
    dir: &Path,
    baseline: &std::collections::BTreeSet<String>,
) -> Result<(), String> {
    let (ok, output) = ts_suite(dir)?;
    if ok {
        return Ok(());
    }
    let after = failing_signatures(&output);
    if after.is_empty() {
        // An unknown runner output is not an identity: refuse rather than
        // accepting every failure.
        return Err(format!(
            "the package suite failed without a named failure\n{output}"
        ));
    }
    if after.is_subset(baseline) {
        return Ok(());
    }
    Err(format!("the package suite has new failures\n{output}"))
}

fn run_ts_tests(dir: &Path) -> Result<(), String> {
    let empty = std::collections::BTreeSet::new();
    run_ts_tests_against(dir, &empty)
}
/// The package's declared `scripts.test`, if any. A missing or unreadable
/// manifest is no script; the caller falls back to `node --test`.
fn test_script(package: &Path) -> Option<String> {
    let text = std::fs::read_to_string(package.join("package.json")).ok()?;
    let scripts = text.find("\"scripts\"")?;
    let open = text[scripts..].find('{')? + scripts;
    let close = script_brace(&text, open)?;
    let body = &text[open + 1..close];
    let key = body.find("\"test\"")?;
    let colon = body[key..].find(':')? + key;
    let rest = body[colon + 1..].trim_start();
    let quote = rest.find('"')?;
    let rest = &rest[quote + 1..];
    let mut script = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            script.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => return Some(script),
            other => script.push(other),
        }
    }
    None
}

/// The package manager the lockfile names; `npm` when none is present.
/// The brace matching the `{` at `open`, outside a quoted span (a script may
/// contain braces or quotes).
fn script_brace(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut quote = false;
    let mut escaped = false;
    for (at, byte) in bytes.iter().enumerate().skip(open) {
        if quote {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                quote = false;
            }
            continue;
        }
        match *byte {
            b'"' => quote = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}
fn package_manager(package: &Path) -> &'static str {
    if package.join("bun.lockb").is_file() || package.join("bun.lock").is_file() {
        "bun"
    } else if package.join("pnpm-lock.yaml").is_file() {
        "pnpm"
    } else if package.join("yarn.lock").is_file() {
        "yarn"
    } else {
        "npm"
    }
}
/// The names of the failing tests under TAP, or the runner's message when no
/// test could run at all.
fn node_test_failures(dir: &Path) -> Result<std::collections::BTreeSet<String>, String> {
    let output = Command::new("node")
        .args(["--test", "--test-reporter=tap"])
        .current_dir(dir)
        .output()
        .map_err(|error| format!("node --test: {error}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if output.status.success() {
        return Ok(std::collections::BTreeSet::new());
    }
    let mut names = std::collections::BTreeSet::new();
    // `not ok 3 - adds` names the test; the TAP diagnostic's `code:` names the
    // failure kind. Both are part of the signature: a test that failed one way
    // before a write and another way after is a new failure.
    let mut pending: Option<String> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("# Subtest") || trimmed.starts_with("ok ") {
            if let Some(name) = pending.take() {
                names.insert(name);
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("not ok ") {
            if let Some(name) = pending.take() {
                names.insert(name);
            }
            let name = rest.split_once(" - ").map(|(_, name)| name).unwrap_or(rest);
            pending = Some(name.trim().to_string());
            continue;
        }
        if pending.is_some()
            && let Some(rest) = line.trim_start().strip_prefix("code: ")
        {
            let code = rest.trim().trim_matches('\'').to_string();
            let name = pending.take().unwrap_or_default();
            names.insert(format!("{name} ({code})"));
        }
    }
    if let Some(name) = pending {
        names.insert(name);
    }
    if names.is_empty() {
        return Err(text);
    }
    Ok(names)
}

/// The crate directory containing `file`.
pub fn crate_root_for(file: &Path) -> Result<PathBuf, String> {
    crate_root(file)
}

fn crate_root(file: &Path) -> Result<PathBuf, String> {
    let mut dir = file.parent();
    while let Some(current) = dir {
        if current.join("Cargo.toml").is_file() {
            // A relative file walks up to the empty path; `.` is the crate
            // root, while `""` is not a valid working directory.
            return Ok(if current.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                current.to_path_buf()
            });
        }
        dir = current.parent();
    }
    Err(format!("no Cargo.toml above {}", file.display()))
}

fn run_test(dir: &Path, filter: Option<&str>, test_command: Option<&str>) -> Result<(), String> {
    let args: Vec<&str> = filter.into_iter().collect();
    run_test_args(dir, &args, test_command)
}

fn run_test_scope(dir: &Path, scope: &TestScope, test_command: Option<&str>) -> Result<(), String> {
    match scope {
        TestScope::Lib => {
            if dir.join("src/lib.rs").is_file() {
                run_test_args(dir, &["--lib"], test_command)
            } else {
                run_test_args(dir, &["--bins"], test_command)
            }
        }
        TestScope::Integration(bin) => run_test_args(dir, &["--test", bin], test_command),
    }
}

fn run_test_args(dir: &Path, args: &[&str], test_command: Option<&str>) -> Result<(), String> {
    // 8.3: a declared `test` command replaces `cargo test`.
    if let Some(command) = test_command {
        let parts: Vec<&str> = command.split_whitespace().collect();
        let Some((program, rest)) = parts.split_first() else {
            return Err("rheo.toml: the test command is empty".to_string());
        };
        let output = Command::new(program)
            .args(rest)
            .current_dir(dir)
            .env_remove("CARGO_TARGET_DIR")
            .output()
            .map_err(|error| format!("test command `{command}`: {error}"))?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(8)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!("test command `{command}` failed\n{tail}"));
    }
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.arg("test").arg("--quiet");
    for arg in args {
        command.arg(arg);
    }
    // Serial: the write-gate tests spawn the CLI and write fixtures; under the
    // default parallel harness they interfere, so a good rewrite is reverted
    // by a flaky test. The gate must be deterministic.
    command.args(["--", "--test-threads=1"]);
    let output = command
        .current_dir(dir)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .map_err(|error| format!("cargo test: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let text = format!(
            "cargo test failed in {}:\n{}{}",
            dir.display(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        // A timing test can fail once under load and pass alone; without this
        // confirmation a flaky test silently cancels a sound rewrite (measured:
        // dzog3d's `gpe::tests::field_step_cost_scales_to_1p5m_cells`, 550
        // ns/cell under load vs 137.9 alone). Re-run each failing test alone
        // once; only a failure that reproduces reverts the write, and the flake
        // is reported, never hidden.
        let failed = failing_tests(&text);
        if !failed.is_empty() && failed.iter().all(|name| run_exact(dir, args, name).is_ok()) {
            eprintln!(
                "rheo: {} failing test(s) passed alone on retry (flaky): {}",
                failed.len(),
                failed.join(", ")
            );
            return Ok(());
        }
        Err(text)
    }
}

/// The failing test names in a cargo run: `test <name> ... FAILED` (and the
/// quiet form `<name> --- FAILED`), plus the final `failures:` block. A
/// doctest name (`src/lib.rs - foo (line 3)`) is excluded: it belongs to a
/// separate binary and cannot be re-run by `--exact` in the same scope.
pub(crate) fn failing_tests(output: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut in_failures = false;
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed == "failures:" {
            in_failures = true;
            continue;
        }
        if in_failures {
            if trimmed.is_empty()
                || trimmed.starts_with("test result")
                || trimmed.starts_with("error:")
                || trimmed.starts_with("----")
            {
                in_failures = false;
            } else if !trimmed.contains(char::is_whitespace) {
                names.push(trimmed.to_string());
                continue;
            }
        }
        let rest = trimmed.strip_prefix("test ").unwrap_or(trimmed);
        let Some((name, verdict)) = rest
            .rsplit_once(" ... ")
            .or_else(|| rest.rsplit_once(" --- "))
        else {
            continue;
        };
        if verdict.trim() != "FAILED" {
            continue;
        }
        let name = name.trim();
        if name.is_empty() || name.contains(" - ") {
            continue;
        }
        names.push(name.to_string());
    }
    names.sort();
    names.dedup();
    names
}

/// Re-run one test alone, in the same scope, to tell a flake from a defect.
fn run_exact(dir: &Path, args: &[&str], name: &str) -> Result<(), String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.arg("test").arg("--quiet");
    for arg in args {
        command.arg(arg);
    }
    command.args(["--", "--test-threads=1", "--exact", name]);
    let output = command
        .current_dir(dir)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .map_err(|error| format!("cargo test: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("`{name}` failed alone"))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        check_file, edit_clause, optimize_function, reads_back, recorded_loser, rust_source_laws,
        squeezed,
    };

    /// A duplicate body is not a duplicate contract: a distinct doc block is
    /// the function's own words, and folding it away would lose them.
    #[test]
    fn a_duplicate_with_a_different_doc_is_not_folded() {
        let dir = crate::test_support::temp_crate(
            "host-dedupe-doc",
            &[
                (
                    "Cargo.toml",
                    "[package]\nname = \"dedupe-doc\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
                ),
                (
                    "src/lib.rs",
                    "/// Doubles a value.\nfn twice_a(x: i64) -> i64 {\n    x * 2\n}\n\n/// Doubles a value, alternate spelling.\nfn twice_b(x: i64) -> i64 {\n    x * 2\n}\n\npub fn both(x: i64) -> i64 {\n    twice_a(x) + twice_b(x)\n}\n",
                ),
            ],
        );
        let file = dir.join("src/lib.rs");
        assert!(
            crate::update::dedupe_identical_file(&file)
                .expect("dedupe")
                .is_none(),
            "two docs, two contracts: no fold"
        );
        assert!(
            std::fs::read_to_string(&file)
                .expect("source")
                .contains("alternate spelling")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A recorded loser is refused at the write, not only hidden in a preview:
    /// the same predicate (`skips_body`) answers both, and a changed body
    /// expires the record.
    #[test]
    fn a_recorded_loser_refuses_the_write() {
        let source = "pub fn total(xs: &[i32]) -> i32 {\n    let evens = xs.iter().filter(|x| *x % 2 == 0).count();\n    let odds = xs.iter().filter(|x| *x % 2 != 0).count();\n    (evens + odds) as i32\n}\n";
        let body = rheo_reason::code_source::function_slice(source, "total").expect("slice");
        let mut pack = rheo_reason::law_pack::LawPack::builtin();
        assert!(
            recorded_loser(Some(&pack), source, &["total"]).is_none(),
            "unrecorded: the write is not blocked"
        );
        pack.record_loser(
            &rheo_reason::law_pack::site_digest(body),
            "two_pass_counts",
            "measured loser",
        );
        assert_eq!(
            recorded_loser(Some(&pack), source, &["total"]).as_deref(),
            Some("total"),
            "recorded: the write is refused by name"
        );
        let changed = source.replace("(evens + odds)", "(evens * odds)");
        assert!(
            recorded_loser(Some(&pack), &changed, &["total"]).is_none(),
            "a changed body is a new site"
        );
        assert!(
            recorded_loser(None, source, &["total"]).is_none(),
            "no pack: no filter"
        );
    }

    #[test]
    fn the_sort_law_carries_its_certificate() {
        let source = "        candidates.sort_by_key(|(_, length)| *length);\n        if let Some((action, _)) = candidates.first() {\n            return Some(*action);\n        }";
        let classes = rheo_reason::effect::Declared::new();
        let (text, changed, certificate) = rust_source_laws(source, &classes);
        assert!(changed > 0, "{text}");
        // The injected writer spells the site's term verbatim: the key closure
        // keeps its tuple destructure, and the sort is gone.
        assert!(
            text.contains("candidates.iter().min_by_key(|(_, length)| *length)"),
            "{text}"
        );
        assert!(!text.contains("sort_by_key"), "{text}");
        let certificate = certificate.expect("the sort law carries a certificate");
        assert!(
            certificate.receipt().starts_with("egraph "),
            "{}",
            certificate.receipt()
        );
        assert!(
            certificate.receipt().contains("proof "),
            "{}",
            certificate.receipt()
        );
    }

    #[test]
    fn the_host_gate_refuses_a_mismatched_certificate() {
        let synthesis = rheo_reason::adapter::synthesize(&rheo_reason::adapter::Shape::Math(
            rheo_reason::adapter::MathShape {
                subject: "distance".to_string(),
                first: rheo_reason::adapter::Guard {
                    op: rheo_reason::adapter::GuardOp::Le,
                    bound: "1.0".to_string(),
                },
                second: rheo_reason::adapter::Guard {
                    op: rheo_reason::adapter::GuardOp::Lt,
                    bound: "1.0e-6".to_string(),
                },
                join: rheo_reason::adapter::GuardJoin::Or,
            },
        ));
        let edit = rheo_rust::core_ast::CertifiedEdit {
            source: String::new(),
            synthesis,
        };
        assert!(super::apply_synthesis(&edit, rheo_reason::adapter::Theory::Math).is_ok());
        assert!(super::apply_synthesis(&edit, rheo_reason::adapter::Theory::Table).is_err());
    }

    /// The engine's own `choose_action`: the source reads back, and after the
    /// whole-body guard (C7.132) the reference-return `min_by_key` sequence
    /// reads back too. A labeled loop is the negative the gate still refuses.
    #[test]
    fn a_reference_return_argmin_sequence_reads_back() {
        let source = r#"fn choose_action<'a>(
    diagnostic: &Diagnostic,
    actions: &'a [plugin_lsp::CodeAction],
) -> Option<&'a plugin_lsp::CodeAction> {
    if actions.is_empty() {
        return None;
    }
    if let Some(preferred) = actions.iter().find(|action| action.preferred) {
        return Some(preferred);
    }
    let imports: Vec<&plugin_lsp::CodeAction> = actions
        .iter()
        .filter(|action| action.title.to_ascii_lowercase().starts_with("import "))
        .collect();
    let pool: Vec<&plugin_lsp::CodeAction> = if imports.is_empty() {
        actions.iter().collect()
    } else {
        imports
    };
    if let Some(identifier) = backticked_identifier(&diagnostic.message) {
        let mut candidates: Vec<(&&plugin_lsp::CodeAction, usize)> = pool
            .iter()
            .filter_map(|action| {
                let text = action_text(action);
                (text.contains(&identifier)).then_some((action, text.len()))
            })
            .collect();
        candidates.sort_by_key(|(_, length)| *length);
        if let Some((action, _)) = candidates.first() {
            return Some(*action);
        }
    }
    pool.first().copied()
}"#;
        let rewritten = source
            .replace(
                "        let mut candidates:",
                "        let candidates:",
            )
            .replace(
                "        candidates.sort_by_key(|(_, length)| *length);\n",
                "",
            )
            .replace(
                "        if let Some((action, _)) = candidates.first() {",
                "        if let Some((action, _)) = candidates.iter().min_by_key(|(_, length)| *length) {",
            );
        assert!(reads_back(source), "the source must read back");
        assert!(
            reads_back(&rewritten),
            "the guarded reference-return sequence reads back"
        );
        assert!(
            !reads_back("fn p(x: i32) -> i32 { 'a: loop { break 'a x; } }"),
            "a labeled loop is not read back"
        );
    }

    #[test]
    fn two_names_for_one_body_in_a_module_are_a_group() {
        let dir = crate::test_support::temp_crate(
            "dup-a",
            &[(
                "a.ts",
                "export function a(): number {\n  return this.x;\n}\nexport function b(): number {\n  return this.x;\n}\nexport function c(): number {\n  return 2;\n}\n",
            )],
        );
        let file = dir.join("a.ts");
        let groups = super::duplicate_ts_bodies(std::slice::from_ref(&file));
        assert_eq!(groups.len(), 1, "{groups:?}");
        assert_eq!(groups[0].names, vec!["a".to_string(), "b".to_string()]);
        assert!(groups[0].sentence.contains("this.x"), "{groups:?}");
        assert_eq!(groups[0].path, file);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_same_body_in_two_modules_is_not_a_duplicate() {
        let body = "export const load = async ({ fetch }) => {\n  await check(fetch);\n};\n";
        let dir = crate::test_support::temp_crate(
            "dup-b",
            &[("one/+page.ts", body), ("two/+page.ts", body)],
        );
        let one = dir.join("one/+page.ts");
        let two = dir.join("two/+page.ts");
        let groups = super::duplicate_ts_bodies(&[one, two]);
        assert!(groups.is_empty(), "{groups:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_arm_is_a_reachable_no_op() {
        let source = "export function f(n: number): number {\n  // keep this\n  if (n > 0) {\n    // dead note, but documentation\n  }\n  return n;\n}\n";
        let report = crate::update::check_ts(source, None).expect("check");
        assert!(report.not_exact.is_empty(), "{report:?}");
        assert!(report.refused.is_empty(), "{report:?}");
        assert_eq!(report.exact.len(), 1, "{report:?}");
    }

    #[test]
    fn a_layout_only_candidate_is_not_a_rewrite() {
        let before = "function f(opts) {\n  const resolved = opts.a ? g(opts.a) : h(opts.b);\n\n  opts.a = resolved.x();\n  return opts;\n}\n";
        let after = "function f(opts) {\n  const resolved = opts.a ? g(opts.a) : h(opts.b);\n  opts.a = resolved.x();\n  return opts;\n}\n";
        // A blank line is layout: the token stream is the same program, so the
        // candidate is `unchanged`, not a rewrite.
        assert_eq!(squeezed(before), squeezed(after));
        let rewrite = "function f(opts) {\n  opts.a = (opts.a ? g(opts.a) : h(opts.b)).x();\n  return opts;\n}\n";
        assert_ne!(squeezed(before), squeezed(rewrite));
    }

    #[test]
    fn a_ts_reduction_tail_is_a_value_not_a_quoted_phrase() {
        let source = "export type Item = { id: string; tags: string[]; score: number };\n\nexport class Store {\n  private items = new Map<string, Item>();\n\n  add(item: Item): void {\n    if (this.items.has(item.id)) {\n      throw new Error(`duplicate ${item.id}`);\n    }\n    this.items.set(item.id, item);\n  }\n\n  top(n: number): Item[] {\n    return [...this.items.values()]\n      .filter((item) => item.score > 0)\n      .sort((a, b) => b.score - a.score)\n      .slice(0, n);\n  }\n\n  tagCounts(): Record<string, number> {\n    const counts: Record<string, number> = {};\n    for (const item of this.items.values()) {\n      for (const tag of item.tags) {\n        counts[tag] = (counts[tag] ?? 0) + 1;\n      }\n    }\n    return counts;\n  }\n\n  async load(url: string): Promise<number> {\n    const res = await fetch(url);\n    const data = (await res.json()) as Item[];\n    data.forEach((item) => this.add(item));\n    return data.length;\n  }\n}\n";
        let report = crate::update::check_ts(source, None).expect("check");
        assert!(report.not_exact.is_empty(), "{report:?}");
        assert!(report.refused.is_empty(), "{report:?}");
        assert_eq!(report.byte_exact, 4, "{report:?}");
        assert_eq!(report.exact.len(), 4, "{report:?}");
    }

    #[test]
    fn a_ts_loop_sum_is_one_canonical_body() {
        let source = "export function total(xs: number[]): number {\n  let total = 0;\n  for (const x of xs) {\n    total += x;\n  }\n  return total;\n}\n";
        let report = crate::update::check_ts(source, None).expect("check");
        assert!(report.not_exact.is_empty(), "{report:?}");
        assert_eq!(report.canonical, 1, "{report:?}");
    }

    #[test]
    fn a_ts_destructuring_loop_pattern_is_the_surface() {
        let source = "export function total(pairs: [string, number][]): number {\n  let total = 0;\n  for (const [, value] of pairs) {\n    total += value;\n  }\n  return total;\n}\n";
        let report = crate::update::check_ts(source, None).expect("check");
        assert!(report.not_exact.is_empty(), "{report:?}");
        assert_eq!(report.exact, vec!["total".to_string()], "{report:?}");
    }

    #[test]
    fn a_rust_loop_sum_is_one_canonical_body() {
        let source = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
        let report = crate::update::check_rust(source, None).expect("check");
        assert!(report.not_exact.is_empty(), "{report:?}");
        assert_eq!(report.canonical, 1, "{report:?}");
        assert_eq!(report.exact, vec!["total".to_string()]);
    }

    #[test]
    fn a_python_write_needs_a_covering_test_and_reverts_a_new_failure() {
        let dir = crate::test_support::temp_crate(
            "host-pywrite",
            &[(
                "sample.py",
                "def squares(values):\n    return [value * value for value in values]\n",
            )],
        );
        let file = dir.join("sample.py");
        // No test covers the function: refused before writing.
        let error = match crate::update::write_py(&file, "squares", None) {
            Ok(_) => panic!("a write without a covering test must refuse"),
            Err(error) => error,
        };
        assert!(error.contains("no Python test covers"), "{error}");
        // A test file that names the function but runs no test refuses
        // rather than passing with zero tests.
        std::fs::write(
            dir.join("test_sample.py"),
            "from sample import squares\n\ndef helper():\n    squares([1])\n",
        )
        .unwrap();
        let error = match crate::update::write_py(&file, "squares", None) {
            Ok(_) => panic!("no test must refuse"),
            Err(error) => error,
        };
        assert!(error.contains("no Python test ran"), "{error}");
        // A pytest-style bare function is discovered by the harness: a body
        // that changes the value is reverted.
        std::fs::write(
            dir.join("test_sample.py"),
            "from sample import squares\n\ndef test_squares():\n    assert squares([2, 3]) == [4, 9]\n",
        )
        .unwrap();
        let before = std::fs::read_to_string(&file).unwrap();
        let error = match crate::update::write_py(
            &file,
            "squares",
            Some("maps each `value` in `values` to `value + 1`."),
        ) {
            Ok(_) => panic!("a body that fails the test must revert"),
            Err(error) => error,
        };
        assert!(error.contains("write reverted"), "{error}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        // A sentence whose emitted body does not restate refuses before
        // writing: this one's synthesis does not read back at all. (The
        // earlier `largest` case went stale when max synthesis landed —
        // it now restates faithfully and reverts at the test gate like
        // the value+1 case above, so it no longer selects this stage.)
        let error = match crate::update::write_py(
            &file,
            "squares",
            Some("sets `total` to the sum of `values`, then returns `total`."),
        ) {
            Ok(_) => panic!("a different body must refuse"),
            Err(error) => error,
        };
        assert!(error.contains("does not restate"), "{error}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
        // The function's own sentence re-emits the same body; the tests pass.
        let report = crate::update::write_py(&file, "squares", None).expect("own sentence");
        assert!(report.unchanged);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_destructured_comprehension_binder_is_exact() {
        let source = "def compare(before: list[Item], after: list[Item]) -> list[str]:\n    return [f\"{old.sku}: {old.qty}->{new.qty}\" for old, new in zip(before, after) if old.qty != new.qty]\n";
        let report = crate::update::check_py(source, None).expect("check");
        assert!(report.refused.is_empty(), "{report:?}");
        assert_eq!(report.exact, vec!["compare".to_string()], "{report:?}");
    }

    #[test]
    fn a_restated_body_compares_terms_not_layout() {
        // The writer re-indents a quoted block; the sentence is the same.
        let a =
            rheo_reason::spec::project_prose("p", "`f` then `if x {\n    y();\n}`; returns `1`.")
                .expect("a");
        let b = rheo_reason::spec::project_prose("p", "`f` then `if x { y(); }`; returns `1`.")
            .expect("b");
        assert!(crate::update::same_effects(&a, &b));
        // A string literal's spaces are data, not layout.
        let c = rheo_reason::spec::project_prose("p", "`f` then `g(\"a  b\")`; returns `1`.")
            .expect("c");
        let d = rheo_reason::spec::project_prose("p", "`f` then `g(\"a b\")`; returns `1`.")
            .expect("d");
        assert!(!crate::update::same_effects(&c, &d));
    }

    #[test]
    fn a_where_clause_is_not_the_return_type() {
        let source = "pub fn summarise<T>(rows: &[T]) -> String\nwhere\n    T: Restock + fmt::Debug,\n{\n    rows.iter().map(|r| r.label()).collect::<Vec<_>>().join(\"; \")\n}\n";
        let report = crate::update::check_rust(source, None).expect("check");
        assert!(report.refused.is_empty(), "{report:?}");
    }

    #[test]
    fn a_ts_failure_signature_carries_its_code() {
        // Two failing tests are not one failure: TAP's `code:` separates an
        // assertion from a runtime error, so a rewrite cannot trade one for
        // the other.
        let dir = crate::test_support::temp_crate(
            "host-tap",
            &[
                ("package.json", "{\"type\":\"module\"}"),
                (
                    "t.test.mjs",
                    "import { test } from \"node:test\";\nimport assert from \"node:assert/strict\";\n\ntest(\"adds\", () => {\n  assert.equal(1, 2);\n});\n\ntest(\"errors\", () => {\n  throw new ReferenceError(\"boom\");\n});\n",
                ),
            ],
        );
        let failures = crate::update::node_test_failures(&dir).expect("tap");
        assert_eq!(failures.len(), 2, "{failures:?}");
        assert!(
            failures.iter().any(|name| name.contains("ERR_ASSERTION")),
            "{failures:?}"
        );
        assert!(
            failures
                .iter()
                .any(|name| name.contains("ERR_TEST_FAILURE")),
            "{failures:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pre_existing_failure_keeps_its_kind() {
        // A test that failed with `AssertionError` before a write and fails
        // with `NameError` after it is a *new* failure: the signature carries
        // the exception kind, not only the test's name.
        let dir = crate::test_support::temp_crate(
            "host-pykind",
            &[(
                "test_sample.py",
                "import unittest\n\nclass T(unittest.TestCase):\n    def test_thing(self):\n        self.assertEqual(1, 2)\n",
            )],
        );
        let test_file = dir.join("test_sample.py");
        let (before, ran) = crate::update::py_unittest_report(&dir).unwrap();
        assert_eq!(ran, 1, "{before:?}");
        assert!(
            before
                .iter()
                .any(|failure| failure.contains("AssertionError")),
            "{before:?}"
        );
        std::fs::write(
            &test_file,
            "import unittest\n\nclass T(unittest.TestCase):\n    def test_thing(self):\n        raise NameError(\"boom\")\n",
        )
        .unwrap();
        assert_eq!(
            crate::update::py_test_dir(std::path::Path::new("")),
            std::path::Path::new(".")
        );
        let (after, _) = crate::update::py_unittest_report(&dir).unwrap();
        assert!(
            after.iter().any(|failure| failure.contains("NameError")),
            "{after:?}"
        );
        assert_ne!(before, after);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_python_optimize_rewrites_a_loop_the_tests_cover() {
        let dir = crate::test_support::temp_crate(
            "host-pyopt",
            &[
                (
                    "sample.py",
                    "def total(prices):\n    total = 0\n    for price in prices:\n        total += price\n    return total\n",
                ),
                (
                    "test_sample.py",
                    "import unittest\nfrom sample import total\n\nclass T(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 6)\n",
                ),
            ],
        );
        let file = dir.join("sample.py");
        let report = crate::update::optimize_py(&file).expect("optimize");
        assert_eq!(report.rewritten, vec!["total".to_string()], "{report:?}");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("return sum(prices)"), "{text}");
        // The test the optimizer ran still passes.
        let (_, ran) = crate::update::py_test_report(&dir).expect("tests");
        assert!(ran > 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_python_check_and_optimize_name_the_reader() {
        let dir = crate::test_support::temp_crate(
            "host-py",
            &[("account.py", "def deposit(amount):\n    return amount\n")],
        );
        let file = dir.join("account.py");
        // `check` is a Python pass now: the body re-emits from its own
        // sentence.
        let report = check_file(&file).unwrap();
        assert_eq!(report.exact, vec!["deposit"], "{report:?}");
        assert!(report.not_exact.is_empty(), "{report:?}");
        assert!(report.refused.is_empty(), "{report:?}");
        // `optimize` is a Python pass now: a value body is already canonical.
        let report = optimize_function(&file, "deposit").expect("python optimize");
        assert_eq!(report.unchanged, vec!["deposit".to_string()], "{report:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_python_multiline_call_is_one_statement() {
        let source = "def check(x: int) -> int:\n    return x + 1\n\n\ndef run(x: int) -> int:\n    y = check(\n        x,\n    )\n    return y\n";
        let report = crate::update::check_py(source, None).expect("check");
        assert!(report.not_exact.is_empty(), "{report:?}");
        assert!(report.refused.is_empty(), "{report:?}");
        assert_eq!(report.exact, vec!["check", "run"], "{report:?}");
        let broken = "def broken(x):\n    y = check(\n        x,\n    return y\n";
        let report = crate::update::check_py(broken, None).expect("check");
        assert_eq!(report.refused.len(), 1, "{report:?}");
        assert!(
            report.refused[0].1.contains("unterminated `(`"),
            "{report:?}"
        );
    }

    #[test]
    fn a_python_file_that_names_functions_but_reads_none_refuses() {
        // `def broken` has no parameter list, so the scan yields no body. A
        // silent 0/0 pass is not a pass (law 19). A genuinely empty file is.
        let report = crate::update::check_py("def broken\n", None).expect("check");
        assert!(report.exact.is_empty(), "{report:?}");
        assert_eq!(report.refused.len(), 1, "{report:?}");
        assert!(
            report.refused[0]
                .1
                .contains("names functions but none was read"),
            "{report:?}"
        );
        let report = crate::update::check_py("", None).expect("empty file");
        assert!(report.refused.is_empty(), "{report:?}");
    }

    #[test]
    fn a_python_body_with_no_block_is_a_refusal_not_a_pass() {
        let report = crate::update::check_py("def f(x):\n", None).expect("check");
        assert!(report.exact.is_empty(), "{report:?}");
        assert_eq!(report.refused.len(), 1, "{report:?}");
        assert_eq!(report.refused[0].0, "f", "{report:?}");
    }

    #[test]
    fn a_python_duplicate_method_name_counts_two_bodies() {
        let source = "class A:\n    def plain(self):\n        return 1\n\n\nclass B:\n    def plain(self):\n        return 2\n";
        let report = crate::update::check_py(source, None).expect("check");
        assert!(report.refused.is_empty(), "{report:?}");
        assert_eq!(
            report.exact,
            vec!["A.plain".to_string(), "B.plain".to_string()],
            "{report:?}"
        );
    }

    #[test]
    fn a_python_write_resolves_a_class_method_name() {
        let source = "class A:\n    def plain(self):\n        return 1\n";
        let dir = crate::test_support::temp_crate(
            "host-pymethod",
            &[
                ("sample.py", source),
                (
                    "test_sample.py",
                    "import unittest\nfrom sample import A\n\nclass T(unittest.TestCase):\n    def test_plain(self):\n        self.assertEqual(A().plain(), 1)\n",
                ),
            ],
        );
        let file = dir.join("sample.py");
        let report = crate::update::write_py(&file, "A.plain", Some("returns `1`."))
            .expect("a printed class method name is accepted");
        assert!(report.unchanged, "{}", report.name);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unread_source_is_named_by_its_language() {
        let dir = crate::test_support::temp_crate("host-go", &[("stats.go", "package main\n")]);
        let file = dir.join("stats.go");
        assert_eq!(
            check_file(&file).unwrap_err(),
            "`check` has no Go pass yet; Go has no adapter yet"
        );
        assert_eq!(
            optimize_function(&file, "top").unwrap_err(),
            "optimize has no Go write pass yet; Go has no adapter yet"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_old_compound_clause_finds_the_new_sentence() {
        let sentence = "`skip` binds `mut index` to `0`; while `index < text.len()` [adds `1` to `index`]; returns `index`.";
        let (old, new) = edit_clause(
            sentence,
            "sets `index` to `index + 1`",
            "sets `index` to `index + 2`",
        )
        .expect("the old wording finds the clause");
        assert_eq!(old, "adds `1` to `index`");
        assert_eq!(new, "adds `2` to `index`");
    }

    #[test]
    fn a_plain_assignment_still_matches_literally() {
        let sentence = "`f` binds `mut x` to `0`; sets `x` to `x + 1`; returns `x`.";
        let (old, new) = edit_clause(sentence, "sets `x` to `x + 1`", "sets `x` to `x + 2`")
            .expect("a plain assignment is literal");
        assert_eq!(old, "sets `x` to `x + 1`");
        assert_eq!(new, "sets `x` to `x + 2`");
    }

    #[test]
    fn a_value_flag_match_is_previewed_with_its_helper_and_rows() {
        let dir = crate::test_support::temp_crate(
            "host-arms",
            &[
                (
                    "Cargo.toml",
                    "[package]\nname = \"arms-probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                ),
                ("src/lib.rs", ARMS),
            ],
        );
        let report = crate::update::preview_file(&dir.join("src/lib.rs")).expect("preview");
        assert!(
            report
                .edits
                .iter()
                .any(|edit| edit.name.starts_with("parse (value-flag helper, line -")),
            "{report:?}"
        );
        assert!(
            report.edits.iter().any(|edit| {
                edit.name.starts_with("parse (value-flag arms, line -") && edit.name.contains("Δ")
            }),
            "{report:?}"
        );
        let proposal = report.proposal.expect("proposal");
        assert!(proposal.contains("fn value(args: &[String]"));
        assert!(proposal.contains("value(args, &mut index"));
        assert!(proposal.contains("`--path` requires a file"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_value_flag_fold_needs_a_covering_test() {
        let bare = ARMS.replace(
            "#[cfg(test)]\nmod tests {\n    #[test]\n    fn parse_binds() {\n        let args: Vec<String> = [\"--path\", \"a\", \"--other\", \"b\"]\n            .into_iter()\n            .map(str::to_string)\n            .collect();\n        let (path, other, _) = super::parse(&args).expect(\"parse\");\n        assert_eq!(path.as_deref(), Some(\"a\"));\n        assert_eq!(other.as_deref(), Some(\"b\"));\n    }\n}\n",
            "",
        );
        let dir = crate::test_support::temp_crate(
            "host-arms-bare",
            &[
                (
                    "Cargo.toml",
                    "[package]\nname = \"arms-bare\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                ),
                ("src/lib.rs", &bare),
            ],
        );
        let file = dir.join("src/lib.rs");
        let preview = crate::update::preview_file(&file).expect("preview");
        assert!(
            preview
                .edits
                .iter()
                .filter(|edit| edit.name.starts_with("parse (value-flag"))
                .all(|edit| !edit.applies),
            "an uncovered fold is shown but not applied: {preview:?}"
        );
        let report = crate::update::optimize_file(&file).expect("write");
        assert!(
            report.no_test.iter().any(|name| name == "parse"),
            "{report:?}"
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), bare);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_comment_string_or_longer_name_is_not_a_covering_test() {
        // The old text rule accepted any `target(` substring in test text:
        // a comment, a string, or the tail of `my_target(`. Masked code
        // rejects all three; only a real call (turbofish included) covers.
        let dir = crate::test_support::temp_crate(
            "host-cover-mask",
            &[
                (
                    "Cargo.toml",
                    "[package]\nname = \"cover-mask\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                ),
                (
                    "src/lib.rs",
                    "pub fn target() {} pub fn my_target() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn mentions_only() {\n        // target() in a comment\n        let prose = \"target() in a string\";\n        my_target();\n        let _ = prose;\n    }\n}\n",
                ),
            ],
        );
        assert!(
            !crate::update::covering_test(&dir, "target"),
            "a comment, a string, and a longer name are not an oracle"
        );
        std::fs::write(
            dir.join("src/lib.rs"),
            "pub fn target() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn calls_it() { target(); }\n}\n",
        )
        .unwrap();
        assert!(crate::update::covering_test(&dir, "target"));
        assert!(crate::update::names_call("target::<u64>()", "target"));
        assert!(!crate::update::names_call("my_target()", "target"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_growing_fold_is_refused() {
        // One-line arms: the helper costs more lines than the arms it replaces.
        let source = r#"pub fn parse(args: &[String]) -> Result<(), String> {
    let mut a = None;
    let mut b = None;
    let mut c = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--a" => { a = Some(args.get(index + 1).ok_or("a")?.clone()); index += 2; }
            "--b" => { b = Some(args.get(index + 1).ok_or("b")?.clone()); index += 2; }
            "--c" => { c = Some(args.get(index + 1).ok_or("c")?.clone()); index += 2; }
            _ => return Err("unknown".to_string()),
        }
    }
    Ok(())
}
"#;
        let dir = crate::test_support::temp_crate(
            "host-arms-grow",
            &[
                (
                    "Cargo.toml",
                    "[package]\nname = \"arms-grow\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                ),
                ("src/lib.rs", source),
            ],
        );
        let file = dir.join("src/lib.rs");
        let report = crate::update::preview_file(&file).expect("preview");
        assert!(
            report
                .edits
                .iter()
                .all(|edit| !edit.name.starts_with("parse (value-flag")),
            "a growing fold is not proposed: {report:?}"
        );
        assert!(
            report
                .refused
                .iter()
                .any(|(name, reason)| name == "parse" && reason.contains("not a reduction")),
            "{report:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    const ARMS: &str = r#"pub fn parse(args: &[String]) -> Result<(Option<String>, Option<String>, Option<String>), String> {
    let mut index = 0usize;
    let mut path = None;
    let mut other = None;
    let mut third = None;
    while index < args.len() {
        match args[index].as_str() {
            "--path" => {
                path = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--path` requires a file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--other" => {
                other = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--other` requires text".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--third" => {
                third = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--third` requires an id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            _ => return Err("unknown".to_string()),
        }
    }
    Ok((path, other, third))
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_binds() {
        let args: Vec<String> = ["--path", "a", "--other", "b"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let (path, other, _) = super::parse(&args).expect("parse");
        assert_eq!(path.as_deref(), Some("a"));
        assert_eq!(other.as_deref(), Some("b"));
    }
}
"#;

    #[test]
    fn a_rust_const_is_not_a_source_law_substitution() {
        let source = "pub fn divmod100(value: u32) -> (u32, u32) {
    debug_assert!(value < 10_000);
    const EXP: u32 = 19;
    const SIG: u32 = (1 << EXP) / 100 + 1;
    let div = (value * SIG) >> EXP;
    (div, value - div * 100)
}

pub fn divmod100_let(value: u32) -> (u32, u32) {
    debug_assert!(value < 10_000);
    let exp: u32 = 19;
    let sig: u32 = (1 << exp) / 100 + 1;
    let div = (value * sig) >> exp;
    (div, value - div * 100)
}
";
        let dir = crate::test_support::temp_crate(
            "host-const-law",
            &[
                (
                    "Cargo.toml",
                    "[package]\nname = \"const-law-probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                ),
                ("src/lib.rs", source),
            ],
        );
        let file = dir.join("src/lib.rs");
        let report = crate::update::preview_file(&file).expect("preview");
        // The const body is preserved: no law substitutes it, and the sentence
        // writer has no candidate that carries the const's name.
        assert!(
            report.unchanged.iter().any(|name| name == "divmod100"),
            "{report:?}"
        );
        assert!(
            report.edits.iter().all(|edit| edit.name != "divmod100"),
            "{report:?}"
        );
        // The same shape with a local still folds.
        assert!(
            report.edits.iter().any(|edit| edit.name == "divmod100_let"),
            "{report:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_ts_const_is_still_a_local_for_the_source_laws() {
        let dir = crate::test_support::temp_crate(
            "host-const-ts",
            &[(
                "src/lib.ts",
                "export function divmod100(value: number): number {
  const SIG = 4;
  const div = (value * SIG) / 2;
  return div;
}
",
            )],
        );
        let file = dir.join("src/lib.ts");
        let report = crate::update::preview_ts(&file).expect("preview");
        assert!(
            report.edits.iter().any(|edit| edit.name == "divmod100"),
            "{report:?}"
        );
        assert!(
            report
                .refused
                .iter()
                .all(|(name, _reason)| name != "divmod100"),
            "{report:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod fold_gate_tests {
    use super::*;

    fn project(sentence: &str) -> rheo_reason::spec::Spec {
        rheo_reason::spec::project_prose("w", sentence).expect(sentence)
    }

    #[test]
    fn a_reduce_rewrites_a_fold() {
        for (fold, reduce) in [
            (
                "`doubled` binds `let t` to `0`; for each `v` in `vs`, adds `v` to `t`; returns `t * 2`.",
                "`doubled` binds `t` to `vs.reduce((a, b) => a + b, 0)`; returns `t * 2`.",
            ),
            (
                "`scaled` binds `let t: number` to `0`; binds `let k: number` to `2`; for each `v` in `vs`, adds `v` to `t`; returns `t * k`.",
                "`scaled` binds `let k` to `2`; binds `t` to `vs.reduce((a, b) => a + b, 0)`; returns `t * k`.",
            ),
        ] {
            assert!(fold_rewritten(&project(fold), &project(reduce)), "{fold}");
        }
        // A different tail is a different value.
        let fold = project(
            "`doubled` binds `let t` to `0`; for each `v` in `vs`, adds `v` to `t`; returns `t * 2`.",
        );
        let other =
            project("`doubled` binds `t` to `vs.reduce((a, b) => a + b, 0)`; returns `t * 3`.");
        assert!(!fold_rewritten(&fold, &other));
        // A different reduction is a different value.
        let product =
            project("`doubled` binds `t` to `vs.reduce((a, b) => a * b, 0)`; returns `t * 2`.");
        assert!(!fold_rewritten(&fold, &product));
    }
}

#[cfg(test)]
mod test_runner_tests {
    use super::*;

    #[test]
    fn failing_signatures_cover_the_runners() {
        assert_eq!(
            failing_signatures(" FAIL  src/a.test.ts > suite > x\n"),
            ["src/a.test.ts".to_string()].into_iter().collect()
        );
        assert_eq!(
            failing_signatures("not ok 2 - adds\n"),
            ["adds".to_string()].into_iter().collect()
        );
        assert_eq!(
            failing_signatures("(fail) provider > parses JSON [3.26ms]\n"),
            ["provider > parses JSON".to_string()].into_iter().collect()
        );
        assert!(failing_signatures("all good\n").is_empty());
    }

    #[test]
    fn a_declared_test_script_and_its_manager_are_read() {
        let dir = crate::test_support::temp_crate(
            "runner",
            &[(
                "package.json",
                "{\n  \"scripts\": {\n    \"test\": \"node --test\",\n    \"build\": \"tsc\"\n  }\n}\n",
            )],
        );
        assert_eq!(test_script(&dir).as_deref(), Some("node --test"));
        assert_eq!(package_manager(&dir), "npm");
        std::fs::write(dir.join("bun.lock"), "").expect("bun.lock");
        assert_eq!(package_manager(&dir), "bun");
        // The declared script is the oracle: a failing one is an error.
        std::fs::write(
            dir.join("package.json"),
            "{\"scripts\": {\"test\": \"exit 1\"}}",
        )
        .expect("package.json");
        assert!(run_ts_tests(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod gate_probe_tests {
    use super::*;

    #[test]
    fn a_refused_body_with_a_lawed_move_is_counted() {
        let classes = rheo_reason::effect::Declared::default();
        // The reader would refuse this shape, but the law chain moves it and
        // every guard passes: the probe counts it.
        assert!(gate_refused_with_law_rust(
            "let x = 1;\nreturn x;",
            &classes
        ));
        // Two reads are not a single-use substitution: no law fires.
        assert!(!gate_refused_with_law_rust(
            "let x = compute();\npaint(x);\npaint(x);",
            &classes
        ));
        assert!(gate_refused_with_law_ts("const x = 1\nreturn x", &classes));
    }
}

#[cfg(test)]
mod flaky_gate_tests {
    use super::{failing_tests, run_test_args};

    #[test]
    fn a_failing_test_is_named_and_a_doctest_is_not_retried() {
        let output = "\
running 2 tests
test tests::field_step_cost_scales_to_1p5m_cells ... FAILED
test tests::a_quiet_one ... ok

failures:
    tests::field_step_cost_scales_to_1p5m_cells
---- src/lib.rs - foo (line 3) stdout ----
test src/lib.rs - foo (line 3) ... FAILED
";
        assert_eq!(
            failing_tests(output),
            vec!["tests::field_step_cost_scales_to_1p5m_cells".to_string()]
        );
        assert!(failing_tests("error[E0308]: mismatched types").is_empty());
    }

    fn crate_with(body: &str, dir: &std::path::Path) {
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"rheo-flaky-probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("src/lib.rs"), body).unwrap();
    }

    /// A test that fails once and passes alone is a flake: the write gate must
    /// not revert a sound rewrite because of it. The marker makes the failure
    /// deterministic, so the retry is the only thing under test.
    #[test]
    fn a_failing_test_that_passes_alone_does_not_revert_the_write() {
        let dir = std::env::temp_dir().join(format!("rheo-flaky-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate_with(
            r#"
#[cfg(test)]
mod tests {
    #[test]
    fn fails_once() {
        use std::io::Write;
        let log = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/runs");
        let run = std::fs::read_to_string(&log).map(|text| text.lines().count()).unwrap_or(0);
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&log).unwrap();
        writeln!(file, "run").unwrap();
        if run == 0 {
            panic!("first run fails");
        }
    }
}
"#,
            &dir,
        );
        let outcome = run_test_args(&dir, &["--lib"], None);
        let runs = std::fs::read_to_string(dir.join("target/runs"))
            .map(|text| text.lines().count())
            .unwrap_or(0);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            outcome.is_ok(),
            "a flake must not cancel the write: {outcome:?}"
        );
        assert_eq!(runs, 2, "the failing test ran once, then alone once");
    }

    /// A failure that reproduces still reverts the write.
    #[test]
    fn a_reproducible_failure_still_reports() {
        let dir = std::env::temp_dir().join(format!("rheo-red-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate_with(
            "#[cfg(test)]\nmod tests {\n    #[test]\n    fn always_fails() { panic!(\"red\"); }\n}\n",
            &dir,
        );
        let outcome = run_test_args(&dir, &["--lib"], None);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(outcome.is_err(), "a reproducible failure must revert");
    }
}
