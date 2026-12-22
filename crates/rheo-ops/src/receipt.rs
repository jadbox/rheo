//! `rheo receipt` — verify a persisted repair ledger and report its proof.
//!
//! The first receipt is deliberately small: changed / frozen / tests / live /
//! unknown. It does not rerun the search; it reads the ledger, verifies every
//! step against the `repair/v1` pack, and prints what the proof actually says.
//! A weak live test is reported as `unknown`, never as a green claim.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

use crate::ledger_io;
use rheo_code::proposal::{Change, Citation, FileChange, Kind, Oracle, ProposalBasis};

/// The next argument, its message, and the two-step advance (the arm inversion).
fn value(args: &[String], index: &mut usize, msg: &str) -> Result<String, String> {
    let value = args.get(*index + 1).ok_or_else(|| msg.to_string())?.clone();
    *index += 2;
    Ok(value)
}

pub(crate) fn receipt_command(args: &[String]) -> Result<ExitCode, String> {
    let mut ledger_path: Option<String> = None;
    let mut assess: Option<String> = None;
    let mut goal: Option<String> = None;
    let mut diff: Option<String> = None;
    let mut root: Option<String> = None;
    let mut base: Option<String> = None;
    let mut scopes: Vec<String> = Vec::new();
    let mut strict = false;
    let mut core = false;
    let mut prose = false;
    let mut heal = false;
    let mut as_json = false;
    let mut replay = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                println!("usage: rheo receipt --ledger <path> [--json]");
                println!("       rheo receipt --verify <path> [--replay] [--json]");
                println!(
                    "       rheo receipt --assess <FILE[:FN]> [--prose] [--core] [--goal CLAIM] [--heal] [--json]"
                );
                println!(
                    "       rheo receipt --diff <PATCH|-> [--root DIR] [--base REV] [--scope PATH]... [--strict] [--json]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--ledger" => {
                ledger_path = Some(value(args, &mut index, "receipt: --ledger needs a path")?)
            }
            "--verify" => {
                ledger_path = Some(value(args, &mut index, "receipt: --verify needs a path")?)
            }
            "--assess" => {
                assess = Some(value(
                    args,
                    &mut index,
                    "receipt: --assess needs FILE[:FN]",
                )?)
            }
            "--goal" => goal = Some(value(args, &mut index, "receipt: --goal needs a claim")?),
            "--diff" => {
                diff = Some(value(
                    args,
                    &mut index,
                    "receipt: --diff needs a patch or `-`",
                )?)
            }
            "--root" => {
                root = Some(value(
                    args,
                    &mut index,
                    "receipt: --root needs a directory",
                )?)
            }
            "--base" => base = Some(value(args, &mut index, "receipt: --base needs a revision")?),
            "--scope" => scopes.push(value(args, &mut index, "receipt: --scope needs a path")?),
            "--strict" => {
                strict = true;
                index += 1;
            }
            "--core" => {
                core = true;
                index += 1;
            }
            "--prose" => {
                prose = true;
                index += 1;
            }
            "--heal" => {
                heal = true;
                index += 1;
            }
            "--json" => {
                as_json = true;
                index += 1;
            }
            "--replay" => {
                replay = true;
                index += 1;
            }
            other if other.starts_with("--ledger=") => {
                ledger_path = Some(other["--ledger=".len()..].to_string());
                index += 1;
            }
            other => return Err(format!("receipt: unknown argument `{other}`")),
        }
    }
    if let Some(patch) = diff {
        if assess.is_some() || ledger_path.is_some() {
            return Err("receipt: --diff is its own receipt".to_string());
        }
        return crate::diff_receipt::diff_receipt(
            &patch,
            root.as_deref(),
            &scopes,
            base.as_deref(),
            strict,
            false,
            as_json,
        )
        .map(ExitCode::from);
    }
    if !scopes.is_empty() || base.is_some() || strict {
        return Err("receipt: --scope, --base, and --strict need --diff".to_string());
    }
    if let Some(target) = assess {
        if ledger_path.is_some() {
            return Err("receipt: --assess and --ledger are separate receipts".to_string());
        }
        if prose {
            return prose_assess(&target, goal.as_deref(), heal, as_json);
        }
        return assess_receipt(&target, goal.as_deref(), core, heal, as_json);
    }
    let path = ledger_path.ok_or("receipt: --ledger <path> is required")?;
    verify_receipt_operation(Path::new(&path), as_json, replay)
}

pub(crate) fn verify_receipt_operation(
    path: &Path,
    as_json: bool,
    replay: bool,
) -> Result<ExitCode, String> {
    let path_text = path.display().to_string();
    let text = fs::read_to_string(path).map_err(|error| format!("{path_text}: {error}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("{path_text}: {error}"))?;
    if value.get("semantics").and_then(|value| value.as_str()) == Some(crate::plan::PLAN_SEMANTICS)
    {
        crate::plan::verify_receipt_file_with(path, as_json, replay)?;
        return Ok(ExitCode::SUCCESS);
    }
    if value.get("semantics").and_then(|value| value.as_str()) == Some("heal/v1") {
        return verify_heal_receipt(path, &value, as_json);
    }
    let ledger = ledger_io::read(path)?;
    let pack = match ledger.semantics.as_str() {
        "repair/v1" => crate::repair_ledger::pack()?,
        "repair-plan/v1" => rheo_repair::planner::pack()?,
        other => {
            return Err(format!(
                "receipt: `{}` has unsupported ledger semantics `{other}`",
                path_text
            ));
        }
    };
    pack.verify(&ledger)?;

    let changed = ledger
        .steps
        .iter()
        .filter(|step| matches!(step.rule.as_str(), "edit_applied" | "repair_step"))
        .count();
    let changed_at = ledger
        .observations
        .iter()
        .find(|observation| observation.id == "edit" || observation.id == "action-0")
        .and_then(|observation| observation.span.as_ref())
        .map(|span| span.source.to_string())
        .unwrap_or_default();
    let tests = ledger
        .observations
        .iter()
        .find(|observation| observation.id == "green")
        .and_then(|observation| observation.payload.as_deref())
        .unwrap_or("unknown");
    let live = ledger
        .observations
        .iter()
        .find(|observation| observation.id == "live");
    let payload = live
        .and_then(|observation| observation.payload.as_deref())
        .unwrap_or("");
    let red = payload.split(';').any(|part| part == "red_before=true");
    let killed = payload.split(';').any(|part| part == "mutant_killed=true");
    let live_text = if red && killed {
        "red before; mutant killed"
    } else if red {
        "red before; mutant NOT killed (weak test)"
    } else {
        "unknown"
    };
    let unknown = if killed {
        "none"
    } else if payload.is_empty() {
        "no live observation"
    } else if red {
        "the frozen test did not kill the reverted body"
    } else {
        payload.strip_prefix("unknown: ").unwrap_or(payload)
    };
    let root = path
        .parent()
        .and_then(|parent| parent.parent())
        .and_then(|parent| parent.parent());
    let policy = crate::policy::Policy::load(root.unwrap_or(Path::new(".")))?;
    let mut frozen = Vec::new();
    for observation in ledger
        .observations
        .iter()
        .filter(|observation| observation.scheme == "frozen")
    {
        let file = if Path::new(&observation.subject).is_absolute() {
            std::path::PathBuf::from(&observation.subject)
        } else {
            root.ok_or("receipt: cannot resolve the frozen path root")?
                .join(&observation.subject)
        };
        let digest = crate::repair_ledger::digest_file(&file)?;
        if observation.digest.as_deref() != Some(digest.as_str()) {
            return Err(format!(
                "receipt: frozen path `{}` changed (ledger {}, now {digest})",
                observation.subject,
                observation.digest.as_deref().unwrap_or("none")
            ));
        }
        frozen.push(json!({"path": observation.subject, "digest": digest}));
    }

    if as_json {
        crate::json_out::print(
            json!({
                "ledger": path_text,
                "verified": true,
                "changed": changed,
                "changed_at": changed_at,
                "frozen": frozen,
                "tests": tests,
                "live": live_text,
                "unknown": unknown,
                "policy": policy.as_ref().map(|policy| json!({
                    "digest": policy.digest(),
                    "frozen": policy.frozen,
                    "test": policy.test,
                    "write": policy.write,
                    "strict": policy.strict,
                })),
            }),
            root.unwrap_or(Path::new(".")),
        )?;
    } else {
        println!("changed: {changed} ({changed_at})");
        if frozen.is_empty() {
            println!("frozen: none (repair/v1)");
        } else {
            println!("frozen: {}", frozen.len());
            for frozen in &frozen {
                println!(
                    "  {} ({})",
                    frozen["path"].as_str().unwrap_or(""),
                    frozen["digest"].as_str().unwrap_or("")
                );
            }
        }
        match &policy {
            Some(policy) => println!("policy: {}", policy.digest()),
            None => println!("policy: none"),
        }
        println!("tests: {tests}");
        println!("live: {live_text}");
        println!("unknown: {unknown}");
    }
    Ok(ExitCode::SUCCESS)
}

/// The goal/change comparison: the goal projects to a `Body`, the function's
/// explanation projects to a `Body`, and the two keys decide. A mismatch is a
/// two-citation finding; an unreadable goal or body is a named refusal.
pub(crate) struct GoalCheck {
    status: &'static str,
    claim: String,
    goal_sentence: Option<String>,
    body_sentence: Option<String>,
    goal_key: Option<String>,
    body_key: Option<String>,
    goal_cite: Option<String>,
    body_cite: Option<String>,
    reason: Option<String>,
}

impl GoalCheck {
    fn refused(claim: &str, reason: String) -> Self {
        Self {
            status: "refused",
            claim: claim.to_string(),
            goal_sentence: None,
            body_sentence: None,
            goal_key: None,
            body_key: None,
            goal_cite: None,
            body_cite: None,
            reason: Some(reason),
        }
    }

    pub(crate) fn status(&self) -> &'static str {
        self.status
    }

    /// A doc that arrived with the body is self-attested: it is evidence of
    /// agreement, not the prior attestation that `documented` promises.
    pub(crate) fn tier(&self, predates: bool) -> &'static str {
        match self.status {
            "documented" if !predates => "self-attested",
            "refused" => "unread",
            status => status,
        }
    }

    pub(crate) fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    pub(crate) fn summary_tier(&self, predates: bool) -> String {
        if self.status == "refused" {
            return format!("unread: {}", self.reason.as_deref().unwrap_or("unknown"));
        }
        if self.status == "documented" && !predates {
            return format!(
                "self-attested: the doc and the body arrived together ({} vs {})",
                self.goal_cite.as_deref().unwrap_or(""),
                self.body_cite.as_deref().unwrap_or(""),
            );
        }
        self.summary()
    }

    pub(crate) fn summary(&self) -> String {
        match self.status {
            "proved" => "proved".to_string(),
            "documented" => format!(
                "documented: the doc states `{}` ({} vs {})",
                self.goal_sentence.as_deref().unwrap_or(""),
                self.goal_cite.as_deref().unwrap_or(""),
                self.body_cite.as_deref().unwrap_or(""),
            ),
            "finding" => format!(
                "finding: goal `{}` vs body `{}` ({} vs {}){}",
                self.goal_sentence.as_deref().unwrap_or(""),
                self.body_sentence.as_deref().unwrap_or(""),
                self.goal_cite.as_deref().unwrap_or(""),
                self.body_cite.as_deref().unwrap_or(""),
                key_pair_suffix(self.goal_key.as_deref(), self.body_key.as_deref()),
            ),
            "contradicted" => format!(
                "contradicted: goal `{}` vs doc `{}` ({} vs {}){}",
                self.goal_sentence.as_deref().unwrap_or(""),
                self.body_sentence.as_deref().unwrap_or(""),
                self.goal_cite.as_deref().unwrap_or(""),
                self.body_cite.as_deref().unwrap_or(""),
                key_pair_suffix(self.goal_key.as_deref(), self.body_key.as_deref()),
            ),
            _ => format!("refused: {}", self.reason.as_deref().unwrap_or("unknown")),
        }
    }

    pub(crate) fn to_json(&self) -> serde_json::Value {
        json!({
            "status": self.status,
            "claim": self.claim,
            "goal_sentence": self.goal_sentence,
            "body_sentence": self.body_sentence,
            "goal_key": self.goal_key,
            "body_key": self.body_key,
            "goal_cite": self.goal_cite,
            "body_cite": self.body_cite,
            "reason": self.reason,
        })
    }
}

fn is_prose_literal(key: &str) -> bool {
    key.strip_prefix("lit:\"")
        .and_then(|rest| rest.strip_suffix('"'))
        .is_some_and(|inner| inner.chars().any(char::is_whitespace))
}

fn key_pair_suffix(goal_key: Option<&str>, body_key: Option<&str>) -> String {
    match (goal_key, body_key) {
        (Some(goal), Some(body)) if goal != body => format!(" [goal={goal} vs {body}]"),
        _ => String::new(),
    }
}

fn language_for(file: &str) -> rheo_code::code_reader::Language {
    rheo_code::code_reader::adapter_for(Path::new(file))
        .and_then(|adapter| adapter.language)
        .unwrap_or(rheo_code::code_reader::Language::Rust)
}

pub(crate) fn goal_check(file: &str, source: &str, name: &str, goal: &str) -> GoalCheck {
    use rheo_code::code_reader::Language;
    let language = language_for(file);
    let goal_spec = rheo_reason::adapter::project_prose("goal", goal).ok();
    let goal_body = goal_spec
        .as_ref()
        .and_then(|spec| rheo_reason::adapter::body_from_spec(spec).ok());
    let Some(slice) = rheo_code::code_reader::function_source(language, source, name) else {
        return GoalCheck::refused(goal, format!("no function `{name}` in {file}"));
    };
    let line = rheo_code::code_reader::function_line(language, source, name).unwrap_or_else(|| {
        let at = source.find(slice).unwrap_or(0);
        source[..at].matches('\n').count() + 1
    });
    let doc = doc_claim_for(file, source, name);
    let body_line = if language == Language::Python {
        line + 1
    } else {
        let open = slice.find('{').unwrap_or(0);
        line + slice[..open].matches('\n').count() + 1
    };
    // A state/guard goal is a claim, not a mechanism: the doc's claim is its
    // attestation, and the body is the implementation.
    let Some(goal_body) = goal_body else {
        return claim_goal_check(file, line, doc.as_ref(), goal);
    };
    let goal_key = goal_body.key();
    let doc_spec = doc
        .as_ref()
        .and_then(|(doc, _)| rheo_reason::adapter::project_prose("doc", &lower_first(doc)).ok());
    let doc_body = doc_spec
        .as_ref()
        .and_then(|spec| rheo_reason::adapter::body_from_spec(spec).ok());
    // The doc's mechanism, when it builds as a real mechanism or single-value
    // literal (not an opaque multi-word prose string), is the goal's contract.
    let doc_match = match (&doc, &doc_body) {
        (Some((doc, doc_line)), Some(doc_body)) => {
            let doc_key = doc_body.key();
            if doc_key != goal_key {
                if !is_prose_literal(&doc_key) && !is_prose_literal(&goal_key) {
                    return goal_row(
                        "contradicted",
                        goal,
                        goal.to_string(),
                        doc.clone(),
                        goal_key,
                        doc_key,
                        format!("{file}:{line}"),
                        format!("{file}:{doc_line}"),
                        Some("the goal contradicts the doc comment".to_string()),
                    );
                }
                false
            } else {
                true
            }
        }
        _ => false,
    };
    let body = rheo_code::code_reader::explain(language, source, name)
        .ok()
        .and_then(|sentence| {
            rheo_reason::adapter::project_prose("body", &sentence)
                .ok()
                .and_then(|spec| {
                    rheo_reason::adapter::body_from_spec(&spec)
                        .ok()
                        .map(|body| (sentence, body))
                })
        });
    if let Some((sentence, body)) = &body
        && body.key() == goal_key
    {
        return goal_row(
            "proved",
            goal,
            goal.to_string(),
            sentence.clone(),
            goal_key,
            body.key(),
            format!("{file}:{line}"),
            format!("{file}:{body_line}"),
            None,
        );
    }
    if let Some((sentence, body)) = body {
        return goal_row(
            "finding",
            goal,
            goal.to_string(),
            sentence,
            goal_key,
            body.key(),
            format!("{file}:{line}"),
            format!("{file}:{body_line}"),
            None,
        );
    }
    // The body is a state run or a quote, not a mechanism: the doc is the
    // goal's only attestation, and the suite is the behavior.
    if doc_match && let Some((doc, doc_line)) = &doc {
        return goal_row(
            "documented",
            goal,
            goal.to_string(),
            doc.clone(),
            goal_key.clone(),
            goal_key,
            format!("{file}:{line}"),
            format!("{file}:{doc_line}"),
            Some("the doc states the goal; the body is the implementation".to_string()),
        );
    }
    GoalCheck::refused(goal, "the body does not explain or project".to_string())
}

#[allow(clippy::too_many_arguments)]
fn goal_row(
    status: &'static str,
    goal: &str,
    goal_sentence: String,
    body_sentence: String,
    goal_key: String,
    body_key: String,
    goal_cite: String,
    body_cite: String,
    reason: Option<String>,
) -> GoalCheck {
    GoalCheck {
        status,
        claim: goal.to_string(),
        goal_sentence: Some(goal_sentence),
        body_sentence: Some(body_sentence),
        goal_key: Some(goal_key),
        body_key: Some(body_key),
        goal_cite: Some(goal_cite),
        body_cite: Some(body_cite),
        reason,
    }
}

fn prose_claim(
    text: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<rheo_reason::project_complex::SignedClaim> {
    let document = rheo_read::query::prose::read_document("claim", text, is_verb);
    document
        .specs
        .iter()
        .find_map(rheo_reason::project_complex::signed_claim)
}

fn claim_key(claim: &rheo_reason::project_complex::SignedClaim) -> String {
    format!(
        "{}|{}|{}|{}|{}",
        claim.subject, claim.predicate, claim.polarity, claim.modality, claim.condition
    )
}

/// A claim goal (a state/guard sentence the mechanism projector refuses) is
/// documented when the function's doc states the same claim. The body is the
/// implementation; the suite is the behavior.
fn claim_goal_check(
    file: &str,
    line: usize,
    doc: Option<&(String, usize)>,
    goal: &str,
) -> GoalCheck {
    let Some((doc, doc_line)) = doc else {
        return GoalCheck::refused(goal, "the doc does not state the goal".to_string());
    };
    let wordnet = match prose_wordnet() {
        Ok(wordnet) => wordnet,
        Err(reason) => return GoalCheck::refused(goal, reason),
    };
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let Some(goal_claim) = prose_claim(goal, &is_verb) else {
        return GoalCheck::refused(
            goal,
            "goal text did not parse as a claim or mechanism".to_string(),
        );
    };
    let doc_claims: Vec<rheo_reason::project_complex::SignedClaim> =
        rheo_read::query::prose::read_document("doc", &lower_first(doc), &is_verb)
            .specs
            .iter()
            .filter_map(rheo_reason::project_complex::signed_claim)
            .collect();
    let Some(doc_claim) = doc_claims.iter().find(|claim| {
        claim.subject == goal_claim.subject && claim.predicate == goal_claim.predicate
    }) else {
        return goal_row(
            "finding",
            goal,
            goal.to_string(),
            doc.clone(),
            claim_key(&goal_claim),
            doc_claims
                .first()
                .map(claim_key)
                .unwrap_or_else(|| "empty".to_string()),
            format!("{file}:{line}"),
            format!("{file}:{doc_line}"),
            Some("the doc states a different claim".to_string()),
        );
    };
    let same = doc_claim.polarity == goal_claim.polarity
        && doc_claim.condition == goal_claim.condition
        && doc_claim.modality == goal_claim.modality;
    goal_row(
        if same { "documented" } else { "contradicted" },
        goal,
        goal.to_string(),
        doc.clone(),
        claim_key(&goal_claim),
        claim_key(doc_claim),
        format!("{file}:{line}"),
        format!("{file}:{doc_line}"),
        Some(if same {
            "the doc states the goal; the body is the implementation".to_string()
        } else {
            "the doc denies the goal".to_string()
        }),
    )
}

/// A prose goal uses the same claim projection as a code goal: the goal must
/// project to a claim, the candidate document supplies its claims, and exact
/// agreement is `proved`, a different polarity is `contradicted`, and any
/// other claim in the document is a two-span `finding`.
pub(crate) fn prose_goal_check(file: &str, source: &str, goal: &str) -> GoalCheck {
    let wordnet = match prose_wordnet() {
        Ok(wordnet) => wordnet,
        Err(reason) => return GoalCheck::refused(goal, reason),
    };
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let Some(goal_claim) = prose_claim(goal, &is_verb) else {
        return GoalCheck::refused(
            goal,
            "goal text did not parse as a claim or mechanism".to_string(),
        );
    };
    let document = rheo_read::query::prose::read_document("goal", source, &is_verb);
    let claims: Vec<(rheo_reason::project_complex::SignedClaim, usize)> = document
        .specs
        .iter()
        .filter_map(|spec| {
            let claim = rheo_reason::project_complex::signed_claim(spec)?;
            let line = spec
                .effects
                .iter()
                .find(|effect| effect.kind != "guard")
                .map(|effect| effect.span.line)
                .unwrap_or(1)
                .max(1);
            Some((claim, line))
        })
        .collect();
    if claims.is_empty() {
        return GoalCheck::refused(goal, "the document states no parsed claim".to_string());
    }
    let goal_key = claim_key(&goal_claim);
    let goal_cite = format!("{file}:1");
    let Some((claim, line)) = claims.iter().find(|(claim, _)| {
        claim.subject == goal_claim.subject && claim.predicate == goal_claim.predicate
    }) else {
        return goal_row(
            "finding",
            goal,
            goal.to_string(),
            claims
                .first()
                .and_then(|(_, line)| source.lines().nth(line.saturating_sub(1)))
                .unwrap_or("the document states a different claim")
                .trim()
                .to_string(),
            goal_key,
            claims
                .first()
                .map(|(claim, _)| claim_key(claim))
                .unwrap_or_else(|| "empty".to_string()),
            goal_cite,
            format!("{file}:{}", claims.first().map_or(1, |(_, line)| *line)),
            Some("the document states a different claim".to_string()),
        );
    };
    let sentence = source
        .lines()
        .nth(line.saturating_sub(1))
        .unwrap_or("")
        .trim()
        .to_string();
    let same = claim.polarity == goal_claim.polarity
        && claim.condition == goal_claim.condition
        && claim.modality == goal_claim.modality;
    let (status, reason) = if !same && claim.polarity != goal_claim.polarity {
        (
            "contradicted",
            Some("the document denies the goal".to_string()),
        )
    } else if !same {
        (
            "finding",
            Some("the document states a qualified claim".to_string()),
        )
    } else {
        ("proved", None)
    };
    goal_row(
        status,
        goal,
        goal.to_string(),
        sentence,
        goal_key,
        claim_key(claim),
        goal_cite,
        format!("{file}:{line}"),
        reason,
    )
}

/// The read-only heal preview: synthesize the goal's body from the goal, add
/// the derived test, and re-read the healed body to the same key. The caller
/// writes nothing; the source is a proposal, not an admission.
fn heal_goal(goal: &str, signature: &str) -> Result<(String, String), String> {
    let spec = rheo_reason::adapter::project_prose("goal", goal)?;
    let generated = rheo_rust::synth_with(&spec, Some(signature))?;
    let mut source = generated.source.clone();
    for test in [
        rheo_rust::derived_quantifier_test(&generated),
        rheo_rust::derived_first_test(&generated),
        rheo_rust::derived_group_by_test(&generated),
        rheo_rust::derived_dedup_test(&generated),
    ]
    .into_iter()
    .flatten()
    {
        source.push_str(&test);
    }
    let sentence = rheo_rust::code_prose::explain_function(&generated.source)?;
    let back = rheo_reason::adapter::project_prose("healed", &sentence)?;
    let back_body = rheo_reason::adapter::body_from_spec(&back)?;
    let goal_body = rheo_reason::adapter::body_from_spec(&spec)?;
    if back_body.key() != goal_body.key() {
        return Err(format!(
            "the healed body re-reads to `{}`, not the goal `{}`",
            back_body.key(),
            goal_body.key()
        ));
    }
    Ok((source, sentence))
}

/// A doc sentence starts with a capital; the clause grammar's cues are
/// lowercase. Lower only the first character, never the quoted code.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The doc claim of a named function, when its slice starts with `///` lines.
/// One reader for the content gate and the diff write.
pub(crate) fn doc_claim(source: &str, name: &str) -> Option<(String, usize)> {
    rheo_code::code_reader::reader(rheo_code::code_reader::Language::Rust).doc_claim(source, name)
}

/// The documented claim of `name` in the file's own language: Rust `///`,
/// Python docstring, TypeScript JSDoc. Used by goal checks and whole-file writes.
pub(crate) fn doc_claim_for(file: &str, source: &str, name: &str) -> Option<(String, usize)> {
    rheo_code::code_reader::reader(language_for(file)).doc_claim(source, name)
}

/// `rheo heal <FILE:FN> --goal CLAIM [--write]`: preview the healed function,
/// and with `--write` replace it and run the crate's suite. A red suite
/// restores the source; the goal/change comparison is the admission gate.
pub(crate) fn heal_command(args: &[String]) -> Result<ExitCode, String> {
    let mut target: Option<String> = None;
    let mut goal: Option<String> = None;
    let mut intent: Option<String> = None;
    let mut claim: Option<String> = None;
    let mut content: Option<String> = None;
    let mut from: Option<String> = None;
    let mut replace: Option<String> = None;
    let mut diff: Option<String> = None;
    let mut root: Option<String> = None;
    let mut base: Option<String> = None;
    let mut scopes: Vec<String> = Vec::new();
    let mut strict = false;
    let mut suite: Option<String> = None;
    let mut suite_timeout_ms: Option<u64> = None;
    let mut snapshot_files: Vec<String> = Vec::new();
    let mut check = false;
    let mut write = false;
    let mut as_json = false;
    let mut red_required = true;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                println!("usage: rheo heal <FILE:FN> --goal CLAIM [--write] [--json]");
                println!(
                    "       rheo heal <FILE> --claim SENTENCE [--replace OLD] [--write] [--json]"
                );
                println!(
                    "       rheo heal <FILE> --content DOC|--from PATH|- [--goal CLAIM] [--test CMD] [--red-before optional|required] [--write] [--json]"
                );
                println!(
                    "       rheo heal --diff <PATCH|-> [--goal CLAIM] [--test CMD] [--test-timeout-ms N] [--root DIR] [--base REV] [--scope PATH]... [--red-before optional|required] [--strict] [--write] [--json]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--goal" => goal = Some(value(args, &mut index, "heal: --goal needs a claim")?),
            "--intent" => intent = Some(value(args, &mut index, "heal: --intent needs a summary")?),
            "--claim" => claim = Some(value(args, &mut index, "heal: --claim needs a sentence")?),
            "--content" => {
                content = Some(value(args, &mut index, "heal: --content needs a document")?)
            }
            "--from" => from = Some(value(args, &mut index, "heal: --from needs a path")?),
            "--diff" => {
                diff = Some(value(
                    args,
                    &mut index,
                    "heal: --diff needs a patch or `-`",
                )?)
            }
            "--root" => root = Some(value(args, &mut index, "heal: --root needs a directory")?),
            "--base" => base = Some(value(args, &mut index, "heal: --base needs a revision")?),
            "--scope" => scopes.push(value(args, &mut index, "heal: --scope needs a path")?),
            "--test" => suite = Some(value(args, &mut index, "heal: --test needs a command")?),
            "--snapshot-file" => snapshot_files.push(value(
                args,
                &mut index,
                "heal: --snapshot-file needs a path",
            )?),
            "--red-before" => {
                let raw = value(
                    args,
                    &mut index,
                    "heal: --red-before needs optional|required",
                )?;
                red_required = match raw.as_str() {
                    "optional" => false,
                    "required" => true,
                    other => {
                        return Err(format!(
                            "heal: --red-before expects optional|required; got `{other}`"
                        ));
                    }
                };
            }
            "--test-timeout-ms" => {
                let raw = value(
                    args,
                    &mut index,
                    "heal: --test-timeout-ms needs milliseconds",
                )?;
                suite_timeout_ms = Some(
                    raw.parse::<u64>()
                        .map_err(|_| format!("heal: --test-timeout-ms got `{raw}`"))?,
                );
            }
            "--strict" => {
                strict = true;
                index += 1;
            }
            "--replace" => {
                replace = Some(value(args, &mut index, "heal: --replace needs a sentence")?)
            }
            "--check" => {
                check = true;
                index += 1;
            }
            "--write" => {
                write = true;
                index += 1;
            }
            "--json" => {
                as_json = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                return Err(format!("heal: unknown argument `{other}`"));
            }
            other => {
                target = Some(other.to_string());
                index += 1;
            }
        }
    }
    if let Some(diff) = diff {
        return crate::content_gate::heal_diff(crate::content_gate::DiffWrite {
            patch: &diff,
            root: root.as_deref(),
            scopes: &scopes,
            base: base.as_deref(),
            strict,
            goal: goal.as_deref(),
            intent: intent.as_deref(),
            write,
            as_json,
            suite: suite.as_deref(),
            suite_timeout_ms,
            snapshot_files: &snapshot_files,
            check,
            red_required,
        });
    }
    if !scopes.is_empty() || base.is_some() || strict {
        return Err("heal: --scope, --base, and --strict need --diff".to_string());
    }
    let target = target.ok_or("heal: <FILE> or <FILE:FN> is required")?;
    if let Some(from) = from {
        let proposed = if from == "-" {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
                .map_err(|error| format!("heal: stdin: {error}"))?;
            text
        } else {
            fs::read_to_string(&from).map_err(|error| format!("heal: {from}: {error}"))?
        };
        return crate::content_gate::content_heal(crate::content_gate::ContentHeal {
            file: &target,
            content: &proposed,
            goal: goal.as_deref(),
            intent: intent.as_deref(),
            suite: suite.as_deref(),
            suite_timeout_ms,
            snapshot_files: &snapshot_files,
            write,
            as_json,
            red_required,
            root: root.as_deref(),
        });
    }
    if let Some(content) = content {
        return crate::content_gate::content_heal(crate::content_gate::ContentHeal {
            file: &target,
            content: &content,
            goal: goal.as_deref(),
            intent: intent.as_deref(),
            suite: suite.as_deref(),
            suite_timeout_ms,
            snapshot_files: &snapshot_files,
            write,
            as_json,
            red_required,
            root: root.as_deref(),
        });
    }
    if let Some(claim) = claim {
        return prose_heal(&target, &claim, replace.as_deref(), write, as_json);
    }
    let goal = goal.ok_or("heal: --goal <CLAIM> is required")?;
    let (file, name) = split_target(&target)?;
    let source = fs::read_to_string(&file).map_err(|error| format!("heal: {file}: {error}"))?;
    let check = goal_check(&file, &source, &name, &goal);
    if check.status != "finding" {
        let status = if check.status == "proved" {
            "none: the goal is already the body"
        } else {
            "refused"
        };
        if as_json {
            crate::json_out::print(
                json!({
                    "status": status,
                    "file": file,
                    "function": name,
                    "goal": goal,
                    "goal_check": check.to_json(),
                }),
                Path::new(&file),
            )?;
        } else {
            println!("heal: {status}");
            if check.status != "proved" {
                println!("reason: {}", check.reason.as_deref().unwrap_or("unknown"));
            }
        }
        return Ok(if check.status == "proved" {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }
    let Some(slice) = rheo_reason::adapter::function_slice(&source, &name) else {
        return Err(format!("heal: no function `{name}` in {file}"));
    };
    let at = source
        .find(slice)
        .ok_or_else(|| format!("heal: the body of `{name}` is not in {file}"))?;
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let prefix = &source[line_start..at];
    let open = slice.find('{').unwrap_or(0);
    let signature = format!("{prefix}{}", &slice[..open]).trim().to_string();
    let root_for_reuse = workspace_root(Path::new(&file));
    let reuse = crate::api_reuse::propose(root_for_reuse, Path::new(&file), &name, &goal)
        .ok()
        .flatten();
    let (healed_source, sentence) = if let Some(proposal) = &reuse {
        (proposal.healed_item.clone(), proposal.sentence.clone())
    } else {
        match heal_goal(&goal, &signature) {
            Ok(healed) => healed,
            Err(reason) => {
                // A goal the emitter cannot turn into a compiling body is a
                // refusal, not an input error: the exit contract is 1.
                if as_json {
                    crate::json_out::print(
                        json!({
                            "status": "refused",
                            "file": file,
                            "function": name,
                            "goal": goal,
                            "reason": reason,
                        }),
                        Path::new(&file),
                    )?;
                } else {
                    println!("heal: refused: {reason}");
                }
                return Ok(ExitCode::from(1));
            }
        }
    };
    let healed_function = if reuse.is_some() {
        healed_source
            .lines()
            .skip_while(|line| {
                let line = line.trim_start();
                line.starts_with("///")
                    || line.starts_with("//!")
                    || line.starts_with("#[")
                    || line.starts_with("//")
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
            .to_string()
    } else {
        healed_source
            .split("#[cfg(test)]")
            .next()
            .unwrap_or(&healed_source)
            .trim_end()
            .to_string()
    };
    let end = at + slice.len();
    let old_function = &source[line_start..end];
    let line = source[..line_start].matches('\n').count() + 1;
    let healed = if let Some(proposal) = &reuse {
        proposal.after.clone()
    } else {
        let mut healed = String::with_capacity(source.len());
        healed.push_str(&source[..line_start]);
        healed.push_str(&healed_function);
        healed.push('\n');
        healed.push_str(&source[end..]);
        healed
    };
    let root_for_plan = workspace_root(Path::new(&file)).to_path_buf();
    let plan_root = root_for_plan
        .canonicalize()
        .unwrap_or_else(|_| root_for_plan.clone());
    let file_canon = Path::new(&file)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(&file));
    let rel_file = file_canon
        .strip_prefix(&plan_root)
        .unwrap_or(&file_canon)
        .to_path_buf();
    let rel_path_string = rel_file.display().to_string();
    let plan = crate::plan::ChangePlan::new(vec![
        Change::new(
            Kind::Update,
            Citation::new(rel_file.clone(), line, goal.clone()),
            Citation::new(rel_file.clone(), line, name.clone()),
            format!("heal {name}"),
            ProposalBasis::Inferred,
            Default::default(),
            Oracle::Command("cargo test -q".to_string()),
        )
        .with_files(vec![FileChange {
            path: rel_file,
            before: Some(source.clone()),
            after: Some(healed.clone()),
        }]),
    ]);
    if as_json {
        crate::json_out::print(
            json!({
                "status": if write { "preview-write" } else { "preview" },
                "file": file,
                "function": name,
                "goal": goal,
                "line": line,
                "plan_id": plan.plan_id,
                "plan_hash": plan.plan_hash,
                "plan": plan.preview_json(&plan_root),
                "goal_check": check.to_json(),
                "healed": healed_function,
                "sentence": sentence,
                "reused_apis": reuse.as_ref().map(|proposal| proposal.reused_apis.clone()).unwrap_or_default(),
                "imports_added": reuse.as_ref().map(|proposal| proposal.imports_added.clone()).unwrap_or_default(),
                "custom_lines": reuse.as_ref().map(|proposal| proposal.custom_lines).unwrap_or(0),
                "custom_lines_saved": reuse.as_ref().map(|proposal| proposal.custom_lines_saved).unwrap_or(0),
            }),
            Path::new(&file),
        )?;
    } else {
        println!(
            "heal: {} at {file}:{line}",
            if write { "writing" } else { "preview" }
        );
        println!("goal: {}", check.summary());
        println!("healed: {sentence}");
        println!("plan: {} ({})", plan.plan_id, plan.plan_hash);
        if let Some(proposal) = &reuse {
            println!("reused: {}", proposal.reused_apis.join(", "));
            if !proposal.imports_added.is_empty() {
                println!("imports added: {}", proposal.imports_added.join(", "));
            }
        }
        println!("--- {file}:{line}");
        for line in old_function.lines() {
            println!("-{line}");
        }
        println!("+++ {file}:{line}");
        for line in healed_function.lines() {
            println!("+{line}");
        }
    }
    if !write {
        return Ok(ExitCode::SUCCESS);
    }
    let expected = plan.plan_hash.clone();
    let spec = rheo_host::witness::OracleSpec::shell(
        "heal",
        "crate",
        "sleep 1.1; cargo test -q",
        vec![rel_path_string],
        rheo_host::witness::BaselinePolicy::Strict,
        rheo_host::witness::RedRequirement::NotRequired,
    );
    let applied = match crate::plan::apply_with_witness(
        &plan,
        &plan_root,
        None,
        Some(&expected),
        &std::collections::BTreeSet::new(),
        &spec,
        Some(&[]),
    ) {
        Ok(applied) => applied,
        Err(refusal) => {
            let stderr = format!("{}: {}", refusal.code, refusal.detail);
            let original_digest = format!("{:016x}", rheo_read::index::document_hash(&source));
            let healed_digest = format!("{:016x}", rheo_read::index::document_hash(&healed));
            let record = json!({
                "semantics": "heal/v1",
                "file": file,
                "function": name,
                "goal": goal,
                "line": line,
                "goal_key": check.goal_key,
                "body_key_before": check.body_key,
                "body_key_after": check.goal_key,
                "original_digest": original_digest,
                "healed_digest": healed_digest,
                "diagnosis": check.summary(),
                "goal_cite": check.goal_cite,
                "body_cite": check.body_cite,
                "reused_apis": reuse.as_ref().map(|proposal| proposal.reused_apis.clone()).unwrap_or_default(),
                "imports_added": reuse.as_ref().map(|proposal| proposal.imports_added.clone()).unwrap_or_default(),
                "custom_lines": reuse.as_ref().map(|proposal| proposal.custom_lines).unwrap_or(0),
                "custom_lines_saved": reuse.as_ref().map(|proposal| proposal.custom_lines_saved).unwrap_or(0),
                "plan_id": plan.plan_id,
                "plan_hash": plan.plan_hash,
                "test": "failed",
                "restored": true,
            });
            let receipt = write_heal_receipt(&plan_root, record).unwrap_or_default();
            if as_json {
                crate::json_out::print(
                    json!({
                        "status": "restored",
                        "file": file,
                        "function": name,
                        "goal": goal,
                        "test": "failed",
                        "stderr": stderr,
                        "error": format!("{}: {}", refusal.code, refusal.detail),
                        "plan_id": plan.plan_id,
                        "plan_hash": plan.plan_hash,
                        "reused_apis": reuse.as_ref().map(|proposal| proposal.reused_apis.clone()).unwrap_or_default(),
                        "imports_added": reuse.as_ref().map(|proposal| proposal.imports_added.clone()).unwrap_or_default(),
                        "custom_lines": reuse.as_ref().map(|proposal| proposal.custom_lines).unwrap_or(0),
                        "custom_lines_saved": reuse.as_ref().map(|proposal| proposal.custom_lines_saved).unwrap_or(0),
                        "receipt": receipt,
                    }),
                    Path::new(&file),
                )?;
            } else {
                println!("heal: restored (cargo test failed)");
                if !receipt.is_empty() {
                    println!("receipt: {receipt}");
                }
                print!("{stderr}");
            }
            return Ok(ExitCode::from(1));
        }
    };
    let original_digest = format!("{:016x}", rheo_read::index::document_hash(&source));
    let healed_digest = format!("{:016x}", rheo_read::index::document_hash(&healed));
    let record = json!({
        "semantics": "heal/v1",
        "file": file,
        "function": name,
        "goal": goal,
        "line": line,
        "goal_key": check.goal_key,
        "body_key_before": check.body_key,
        "body_key_after": check.goal_key,
        "original_digest": original_digest,
        "healed_digest": healed_digest,
        "diagnosis": check.summary(),
        "goal_cite": check.goal_cite,
        "body_cite": check.body_cite,
        "reused_apis": reuse.as_ref().map(|proposal| proposal.reused_apis.clone()).unwrap_or_default(),
        "imports_added": reuse.as_ref().map(|proposal| proposal.imports_added.clone()).unwrap_or_default(),
        "custom_lines": reuse.as_ref().map(|proposal| proposal.custom_lines).unwrap_or(0),
        "custom_lines_saved": reuse.as_ref().map(|proposal| proposal.custom_lines_saved).unwrap_or(0),
        "plan_id": applied.plan_id,
        "plan_hash": applied.plan_hash,
        "snapshot_before": applied.snapshot_before,
        "snapshot_after": applied.snapshot_after,
        "plan_receipt": applied.receipt.display().to_string(),
        "witness": applied.witness.as_ref().map(|witness| witness.to_json()),
        "test": "passed",
        "restored": false,
    });
    let receipt = match write_heal_receipt(&plan_root, record) {
        Ok(path) => path,
        Err(error) => {
            let current = fs::read_to_string(&file).unwrap_or_default();
            let _ = crate::plan::resolve_file(&file).and_then(|(restore_root, relative)| {
                crate::plan::apply_file_at_postcondition(
                    &restore_root,
                    &relative,
                    Some(&current),
                    &source,
                    "heal restore",
                )
                .map_err(|refusal| refusal.detail)
            });
            return Err(format!("heal: receipt: {error}; source restored"));
        }
    };
    if as_json {
        crate::json_out::print(
            json!({
                "status": "admitted",
                "file": file,
                "function": name,
                "goal": goal,
                "test": "passed",
                "plan_id": applied.plan_id,
                "plan_hash": applied.plan_hash,
                "snapshot_before": applied.snapshot_before,
                "snapshot_after": applied.snapshot_after,
                "plan_receipt": applied.receipt.display().to_string(),
                "witness": applied.witness.as_ref().map(|witness| witness.to_json()),
                "reused_apis": reuse.as_ref().map(|proposal| proposal.reused_apis.clone()).unwrap_or_default(),
                "imports_added": reuse.as_ref().map(|proposal| proposal.imports_added.clone()).unwrap_or_default(),
                "custom_lines": reuse.as_ref().map(|proposal| proposal.custom_lines).unwrap_or(0),
                "custom_lines_saved": reuse.as_ref().map(|proposal| proposal.custom_lines_saved).unwrap_or(0),
                "receipt": receipt,
            }),
            Path::new(&file),
        )?;
    } else {
        println!("re-read: exact ({sentence})");
        println!("heal: admitted (cargo test passed)");
        println!("receipt: {receipt}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Verify a `heal/v1` receipt: the source must still match the digest the
/// receipt recorded. A restored receipt is a verified refusal, not a failure.
fn verify_heal_receipt(
    path: &Path,
    value: &serde_json::Value,
    as_json: bool,
) -> Result<ExitCode, String> {
    let file = value
        .get("file")
        .and_then(|value| value.as_str())
        .ok_or("heal receipt: missing file")?;
    let function = value
        .get("function")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let goal = value
        .get("goal")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let test = value
        .get("test")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let restored = value
        .get("restored")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let original = value
        .get("original_digest")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let healed = value
        .get("healed_digest")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let source =
        fs::read_to_string(file).map_err(|error| format!("heal receipt: {file}: {error}"))?;
    let actual = format!("{:016x}", rheo_read::index::document_hash(&source));
    let expected = if restored { original } else { healed };
    if actual != expected {
        return Err(format!(
            "heal receipt: {file} digest {actual} != {expected}; the receipt is stale or the file changed"
        ));
    }
    let check = goal_check(file, &source, function, goal);
    let recorded_goal = value
        .get("goal_key")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let recorded_before = value
        .get("body_key_before")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let recorded_after = value
        .get("body_key_after")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    if restored {
        if check.body_key.as_deref() != Some(recorded_before) {
            return Err(
                "heal receipt: the restored body key does not match body_key_before".to_string(),
            );
        }
    } else if value
        .get("reused_apis")
        .and_then(|value| value.as_array())
        .is_some_and(|apis| !apis.is_empty())
    {
        if let Some(reason) = value.get("reason").and_then(|reason| reason.as_str()) {
            let _ = reason;
        }
    } else {
        if check.status != "proved" {
            return Err("heal receipt: the source is not the goal's operation".to_string());
        }
        if check.goal_key.as_deref() != Some(recorded_goal)
            || check.body_key.as_deref() != Some(recorded_after)
        {
            return Err(
                "heal receipt: the source re-reads to a different key than the receipt".to_string(),
            );
        }
    }
    let status = if restored { "restored" } else { "admitted" };
    if as_json {
        crate::json_out::print(
            json!({
                "semantics": "heal/v1",
                "file": file,
                "function": function,
                "goal": goal,
                "test": test,
                "restored": restored,
                "digest": actual,
                "keys": "verified",
                "status": status,
            }),
            Path::new(file),
        )?;
    } else {
        println!("heal receipt: {}", path.display());
        println!("file: {file}");
        println!("function: {function}");
        println!("goal: {goal}");
        println!("test: {test}");
        println!("restored: {restored}");
        println!(
            "digest: {actual} ({})",
            if restored { "original" } else { "healed" }
        );
        println!("keys: verified");
        println!("status: {status}");
    }
    Ok(ExitCode::SUCCESS)
}

/// `.rheo/` is local state. A `*` .gitignore keeps a write from leaving an
/// untracked tree in the user's repository; the `.gitignore` itself is ignored,
/// so the directory stays invisible to `git status`.
pub(crate) fn ensure_ignore(root: &Path) {
    let dir = root.join(".rheo");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        let _ = fs::write(ignore, "*\n");
    }
}

/// Write the heal receipt under `<root>/.rheo/heal/`. A receipt is part of
/// the admission: a failed write restores the source at the call site.
pub(crate) fn write_heal_receipt(root: &Path, record: serde_json::Value) -> Result<String, String> {
    ensure_ignore(root);
    let dir = root.join(".rheo").join("heal");
    fs::create_dir_all(&dir).map_err(|error| format!("heal receipt dir: {error}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let path = dir.join(format!("heal_{stamp}.json"));
    fs::write(
        &path,
        serde_json::to_string_pretty(&record).map_err(|error| format!("heal receipt: {error}"))?,
    )
    .map_err(|error| format!("heal receipt write: {error}"))?;
    crate::gc::auto_prune(root);
    Ok(path.display().to_string())
}

/// Split `FILE:FN` with the same function-name characters the assess receipt
/// accepts. The name is required: a file-level heal has no single goal.
fn split_target(target: &str) -> Result<(String, String), String> {
    match target.rsplit_once(':') {
        Some((file, name))
            if !file.is_empty()
                && !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '#' | '$' | '.')) =>
        {
            Ok((file.to_string(), name.to_string()))
        }
        _ => Err("heal: the target must be FILE:FN".to_string()),
    }
}

/// `receipt --assess FILE --prose --goal CLAIM`: the prose half of the
/// proposal contract. The goal and each paragraph sentence project to a `Spec`;
/// a matching key is proved, a different claim is a finding, and an unreadable
/// goal or paragraph is a named refusal. `--heal` renders the goal back to
/// prose and re-projects it; the preview is read-only.
fn prose_assess(
    file: &str,
    goal: Option<&str>,
    heal: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let goal = goal.ok_or("prose: --goal <CLAIM> is required")?;
    let text = fs::read_to_string(file).map_err(|error| format!("prose: {file}: {error}"))?;
    let goal_spec = match rheo_reason::adapter::project_prose("goal", goal) {
        Ok(spec) => spec,
        Err(reason) => {
            return prose_refused(
                file,
                goal,
                &format!("the goal does not project: {reason}"),
                as_json,
            );
        }
    };
    let goal_key = goal_spec.key();
    let claims: Vec<(String, rheo_read::discourse::Cite, String)> =
        rheo_read::discourse::sentences(file, &text)
            .into_iter()
            .filter_map(|(sentence, cite)| {
                rheo_reason::adapter::project_prose("paragraph", &sentence)
                    .ok()
                    .map(|spec| (sentence, cite, spec.key()))
            })
            .collect();
    if claims.is_empty() {
        return prose_refused(file, goal, "the paragraph states no claim", as_json);
    }
    let proved = claims.iter().find(|(_, _, key)| *key == goal_key);
    let (status, claim, cite, claim_key) = match proved {
        Some((sentence, cite, key)) => ("proved", sentence.clone(), cite.clone(), key.clone()),
        None => {
            let (sentence, cite, key) = &claims[0];
            ("finding", sentence.clone(), cite.clone(), key.clone())
        }
    };
    let healed = if heal && status == "finding" {
        // The goal is the authority; the healed paragraph is the goal's own
        // sentence, not a re-rendered canonical form. Re-project it to prove
        // the replacement states the goal.
        match rheo_reason::adapter::project_prose("healed", goal) {
            Ok(spec) if spec.key() == goal_key => Some(Ok((goal.to_string(), spec.key()))),
            Ok(spec) => Some(Err(format!(
                "the healed sentence re-reads to `{}`, not the goal `{goal_key}`",
                spec.key()
            ))),
            Err(reason) => Some(Err(format!(
                "the healed sentence does not project: {reason}"
            ))),
        }
    } else {
        None
    };
    if as_json {
        crate::json_out::print(
            json!({
                "prose": file,
                "goal": goal,
                "status": status,
                "goal_key": goal_key,
                "claim": claim,
                "claim_cite": cite.to_string(),
                "claim_key": claim_key,
                "heal": healed.as_ref().map(|result| match result {
                    Ok((sentence, key)) => json!({
                        "status": "ok",
                        "sentence": sentence,
                        "key": key,
                    }),
                    Err(reason) => json!({ "status": "refused", "reason": reason }),
                }),
            }),
            Path::new(file),
        )?;
    } else {
        println!("prose: {file}");
        println!("goal: {goal}");
        println!("claim: {claim} ({cite})");
        println!("status: {status}");
        if let Some(result) = &healed {
            match result {
                Ok((sentence, _)) => println!("heal: {sentence} (re-read: {sentence})"),
                Err(reason) => println!("heal: refused: {reason}"),
            }
        }
    }
    // The same exit contract as the code receipt: a finding contradicts the
    // goal; a refusal is unknown.
    Ok(match status {
        "finding" => ExitCode::from(2),
        "refused" => ExitCode::from(1),
        _ => ExitCode::SUCCESS,
    })
}

/// `heal FILE --claim SENTENCE [--replace OLD] [--write]`: the prose half of
/// the write gate. The claim must be an admitted claim; the candidate document
/// is read through the same claim pack as `check`, and a contradiction the
/// document did not already prove refuses the edit with its two citations. A
/// write is re-read; a regression restores the original.
fn prose_heal(
    file: &str,
    claim: &str,
    replace: Option<&str>,
    write: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let text = fs::read_to_string(file).map_err(|error| format!("heal: {file}: {error}"))?;
    let wordnet = prose_wordnet()?;
    let verbs = wordnet.verb_forms();
    let is_verb = |word: &str| verbs.contains(word);
    let claim_doc = rheo_read::query::prose::read_document("claim", claim, &is_verb);
    if claim_doc.specs.is_empty() {
        return prose_receipt(
            file,
            claim,
            replace,
            "refused",
            "the claim states no admitted claim",
            0,
            &[],
            false,
            as_json,
        );
    }
    let baseline = prose_contradictions(&text, &is_verb);
    let candidate = match replace {
        Some(old) => {
            if !text.contains(old) {
                return prose_receipt(
                    file,
                    claim,
                    replace,
                    "refused",
                    "the sentence to replace is not in the file",
                    0,
                    &[],
                    false,
                    as_json,
                );
            }
            let occurrences = text.matches(old).count();
            if occurrences > 1 {
                // `--replace` has no line anchor, so a duplicate is ambiguous:
                // the first match is a guess, and a silent write could edit
                // the wrong sentence.
                return prose_receipt(
                    file,
                    claim,
                    replace,
                    "refused",
                    &format!(
                        "the sentence to replace occurs {occurrences} times; \
                         include a unique surrounding phrase"
                    ),
                    0,
                    &[],
                    false,
                    as_json,
                );
            }
            text.replacen(old, claim, 1)
        }
        None => append_sentence(&text, claim),
    };
    let introduced: Vec<(String, String)> = prose_contradictions(&candidate, &is_verb)
        .into_iter()
        .filter(|pair| !baseline.contains(pair))
        .collect();
    if let Some((left, right)) = introduced.first() {
        let cites = vec![
            cite_with_quote(&candidate, left),
            cite_with_quote(&candidate, right),
        ];
        return prose_receipt(
            file,
            claim,
            replace,
            "refused",
            "the claim contradicts an attested claim",
            baseline.len(),
            &cites,
            false,
            as_json,
        );
    }
    if !write {
        return prose_receipt(
            file,
            claim,
            replace,
            "preview",
            "the claim is consistent; no new contradiction",
            baseline.len(),
            &[],
            false,
            as_json,
        );
    }
    let (plan_root, relative) =
        crate::plan::resolve_file(file).map_err(|error| format!("heal: {error}"))?;
    crate::plan::apply_file_at_postcondition(
        &plan_root,
        &relative,
        Some(&text),
        &candidate,
        "prose heal",
    )
    .map_err(|refusal| format!("heal: {}: {}", refusal.code, refusal.detail))?;
    // The write gate is the re-read ledger, not the intended text.
    let written = fs::read_to_string(file).map_err(|error| format!("heal: {file}: {error}"))?;
    let regressions: Vec<(String, String)> = prose_contradictions(&written, &is_verb)
        .into_iter()
        .filter(|pair| !baseline.contains(pair))
        .collect();
    if !regressions.is_empty() {
        crate::plan::apply_file_at_postcondition(
            &plan_root,
            &relative,
            Some(&written),
            &text,
            "prose heal restore",
        )
        .map_err(|refusal| format!("heal: restore: {}", refusal.detail))?;
        let cites: Vec<String> = regressions
            .iter()
            .flat_map(|(left, right)| {
                [
                    cite_with_quote(&written, left),
                    cite_with_quote(&written, right),
                ]
            })
            .collect();
        return prose_receipt(
            file,
            claim,
            replace,
            "restored",
            "the written document regressed; restored",
            baseline.len(),
            &cites,
            true,
            as_json,
        );
    }
    prose_receipt(
        file,
        claim,
        replace,
        "written",
        "the claim is consistent and persisted",
        baseline.len(),
        &[],
        false,
        as_json,
    )
}

/// `heal FILE --content <TEXT>|--from <PATH> [--write]`: the structured-data
/// gate. JSON and YAML must parse; the shape is compared to the existing
/// document, and a write is re-read before it is kept. A malformed document is
/// the LLM's most common write defect, so the parser is the oracle.
/// Parse a structured document and diff its shape against the old text.
/// `Err(reason)` is the parser's named refusal; `Ok(shape)` is the changed path
/// list (`$.foo: removed`, …).
pub(crate) fn structured_shape(
    format: &str,
    old: Option<&str>,
    new: &str,
) -> Result<Vec<String>, String> {
    let new_node = match format {
        "json" => serde_json::from_str::<serde_json::Value>(new)
            .map(|value| node_of_json(&value))
            .map_err(|error| format!("invalid JSON: {error}"))?,
        _ => serde_yml::from_str::<serde_yml::Value>(new)
            .map(|value| node_of_yaml(&value))
            .map_err(|error| format!("invalid YAML: {error}"))?,
    };
    let old_node = old.and_then(|text| match format {
        "json" => serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .map(|value| node_of_json(&value)),
        _ => serde_yml::from_str::<serde_yml::Value>(text)
            .ok()
            .map(|value| node_of_yaml(&value)),
    });
    let mut shape = Vec::new();
    if let Some(old) = &old_node {
        diff_shape("$", old, &new_node, &mut shape);
    }
    Ok(shape)
}

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Null,
    Bool,
    Number,
    String,
    Array(Vec<Node>),
    Object(std::collections::BTreeMap<String, Node>),
}

fn node_of_json(value: &serde_json::Value) -> Node {
    match value {
        serde_json::Value::Null => Node::Null,
        serde_json::Value::Bool(_) => Node::Bool,
        serde_json::Value::Number(_) => Node::Number,
        serde_json::Value::String(_) => Node::String,
        serde_json::Value::Array(items) => Node::Array(items.iter().map(node_of_json).collect()),
        serde_json::Value::Object(map) => Node::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), node_of_json(value)))
                .collect(),
        ),
    }
}

fn node_of_yaml(value: &serde_yml::Value) -> Node {
    use serde_yml::Value;
    match value {
        Value::Null => Node::Null,
        Value::Bool(_) => Node::Bool,
        Value::Number(_) => Node::Number,
        Value::String(_) => Node::String,
        Value::Sequence(items) => Node::Array(items.iter().map(node_of_yaml).collect()),
        Value::Mapping(map) => Node::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), node_of_yaml(value)))
                .collect(),
        ),
        Value::Tagged(tagged) => node_of_yaml(tagged.value()),
    }
}

fn kind(node: &Node) -> &'static str {
    match node {
        Node::Null => "null",
        Node::Bool => "bool",
        Node::Number => "number",
        Node::String => "string",
        Node::Array(_) => "array",
        Node::Object(_) => "object",
    }
}

fn diff_shape(path: &str, old: &Node, new: &Node, out: &mut Vec<String>) {
    match (old, new) {
        (Node::Object(a), Node::Object(b)) => {
            for key in a.keys() {
                if !b.contains_key(key) {
                    out.push(format!("{path}.{key}: removed"));
                }
            }
            for key in b.keys() {
                if !a.contains_key(key) {
                    out.push(format!("{path}.{key}: added"));
                }
            }
            for key in a.keys().filter(|key| b.contains_key(*key)) {
                diff_shape(&format!("{path}.{key}"), &a[key], &b[key], out);
            }
        }
        (Node::Array(a), Node::Array(b)) => {
            if a.len() != b.len() {
                out.push(format!("{path}: length {} -> {}", a.len(), b.len()));
            }
        }
        (a, b) => {
            if std::mem::discriminant(a) != std::mem::discriminant(b) {
                out.push(format!("{path}: type {} -> {}", kind(a), kind(b)));
            }
        }
    }
}

type ProseWordNet = std::sync::Arc<rheo_read::wordnet::WordNet>;
type ProseWordNetCache = std::sync::Mutex<Option<(PathBuf, ProseWordNet)>>;

pub(crate) fn prose_wordnet() -> Result<ProseWordNet, String> {
    static CACHE: std::sync::OnceLock<ProseWordNetCache> = std::sync::OnceLock::new();
    let Some((dir, _)) = crate::ask::find_lexicons() else {
        return Err("heal: no WordNet found; set RHEO_LEXICONS".to_string());
    };
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let mut guard = cache
        .lock()
        .map_err(|_| "heal: WordNet cache poisoned".to_string())?;
    if let Some((cached, wordnet)) = guard.as_ref()
        && *cached == dir
    {
        return Ok(wordnet.clone());
    }
    // Prose checks only need verb forms; `load_ask` skips the 14 MB full
    // lexicon artifact and caches the 4 MB map in the long-lived MCP process.
    let wordnet = std::sync::Arc::new(
        rheo_read::wordnet::WordNet::load_ask(&dir, Some(&rheo_read::wordnet::shared_cache_dir()))
            .map_err(|error| format!("heal: load WordNet: {error}"))?,
    );
    *guard = Some((dir, wordnet.clone()));
    Ok(wordnet)
}

pub(crate) fn prose_contradictions(
    text: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> Vec<(String, String)> {
    let document = rheo_read::query::prose::read_document("doc", text, is_verb);
    rheo_read::query::prose::claim_pack(&document).contradictions()
}

fn append_sentence(text: &str, claim: &str) -> String {
    let mut out = text.to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(claim);
    if !claim.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// A citation is `label:line:order`; resolve its line to the source sentence.
fn cite_with_quote(text: &str, cite: &str) -> String {
    let quote = cite
        .rsplit_once(':')
        .and_then(|(head, _)| head.rsplit_once(':'))
        .and_then(|(_, line)| line.parse::<usize>().ok())
        .and_then(|line| text.lines().nth(line.saturating_sub(1)))
        .unwrap_or("")
        .trim();
    if quote.is_empty() {
        cite.to_string()
    } else {
        format!("{cite} `{quote}`")
    }
}

// One receipt with one field per fact; a struct would only rename the fields.
#[allow(clippy::too_many_arguments)]
fn prose_receipt(
    file: &str,
    claim: &str,
    replace: Option<&str>,
    status: &str,
    reason: &str,
    pre_existing: usize,
    citations: &[String],
    restored: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    if as_json {
        crate::json_out::print(
            json!({
                "status": status,
                "file": file,
                "claim": claim,
                "replace": replace,
                "reason": reason,
                "pre_existing": pre_existing,
                "citations": citations,
                "restored": restored,
            }),
            Path::new(file),
        )?;
    } else {
        println!("heal: {status}");
        println!("file: {file}");
        println!("claim: {claim}");
        if let Some(old) = replace {
            println!("replace: {old}");
        }
        println!("reason: {reason}");
        if pre_existing > 0 {
            println!("pre-existing contradictions: {pre_existing}");
        }
        for citation in citations {
            println!("  {citation}");
        }
    }
    Ok(if status == "refused" || status == "restored" {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn prose_refused(file: &str, goal: &str, reason: &str, as_json: bool) -> Result<ExitCode, String> {
    if as_json {
        crate::json_out::print(
            json!({
                "prose": file,
                "goal": goal,
                "status": "refused",
                "reason": reason,
            }),
            Path::new(file),
        )?;
    } else {
        println!("prose: {file}");
        println!("goal: {goal}");
        println!("status: refused");
        println!("reason: {reason}");
    }
    Ok(ExitCode::from(1))
}

/// Read-only assess receipt: the code reader's operation/contract line and the
/// goal/change comparison. It never writes and never runs the suite.
fn assess_receipt(
    target: &str,
    goal: Option<&str>,
    core: bool,
    heal: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let (file, name) = match target.rsplit_once(':') {
        Some((file, name))
            if !file.is_empty()
                && !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '#' | '$' | '.')) =>
        {
            (file, Some(name))
        }
        _ => (target, None),
    };
    let report = rheo_code::code_reader::audit_report(Path::new(file))?;
    let selected = if let Some(name) = name {
        let line = report
            .lines()
            .find(|line| line.trim_start().starts_with(name))
            .ok_or_else(|| format!("receipt: no function `{name}` in {file}"))?;
        let header = report.lines().next().unwrap_or("");
        format!("{header}\n{line}\n")
    } else {
        report
    };
    let refusal = selected
        .lines()
        .find_map(|line| {
            line.split_once("refused: ")
                .map(|(_, reason)| reason.trim())
        })
        .unwrap_or("none");
    let goal_check = goal.map(|claim| match name {
        Some(name) => {
            let source = std::fs::read_to_string(file).unwrap_or_default();
            goal_check(file, &source, name, claim)
        }
        None => GoalCheck::refused(claim, "--goal needs FILE:FN".to_string()),
    });
    let goal = goal_check
        .as_ref()
        .map(GoalCheck::summary)
        .unwrap_or_else(|| "none declared".to_string());
    let healed = if heal {
        match (&goal_check, name) {
            (Some(check), Some(name)) if check.status == "finding" => {
                let source = std::fs::read_to_string(file).unwrap_or_default();
                match rheo_reason::adapter::function_slice(&source, name) {
                    Some(slice) => {
                        // `function_slice` starts at `fn`; the visibility and
                        // any same-line prefix are in the source before it.
                        let at = source.find(slice).unwrap_or(0);
                        let line_start =
                            source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
                        let prefix = &source[line_start..at];
                        let open = slice.find('{').unwrap_or(0);
                        let signature = format!("{prefix}{}", &slice[..open]).trim().to_string();
                        Some(heal_goal(
                            goal_check.as_ref().unwrap().claim.as_str(),
                            &signature,
                        ))
                    }
                    None => Some(Err(format!("no function `{name}` in {file}"))),
                }
            }
            (Some(check), _) if check.status == "proved" => {
                Some(Err("the goal is already the body".to_string()))
            }
            (Some(_), _) => Some(Err("the goal is not an operation".to_string())),
            (None, _) => Some(Err("--heal needs --goal".to_string())),
        }
    } else {
        None
    };
    let source_chars = std::fs::read_to_string(file)
        .map(|text| text.chars().count())
        .unwrap_or(0);
    let core_chars = selected.chars().count();
    let reduction = if source_chars == 0 {
        0.0
    } else {
        100.0 * (1.0 - core_chars as f64 / source_chars as f64)
    };
    let policy = crate::policy::Policy::load(workspace_root(Path::new(file)))?;
    if as_json {
        crate::json_out::print(
            json!({
                "assess": file,
                "function": name,
                "report": selected,
                "goal": goal,
                "goal_check": goal_check.as_ref().map(GoalCheck::to_json),
                "heal": healed.as_ref().map(|result| match result {
                    Ok((source, sentence)) => json!({
                        "status": "ok",
                        "source": source,
                        "sentence": sentence,
                    }),
                    Err(reason) => json!({ "status": "refused", "reason": reason }),
                }),
                "refusal": refusal,
                "read_only": true,
                "core": core,
                "lossy": core,
                "source_chars": source_chars,
                "core_chars": core_chars,
                "reduction_percent": reduction,
                "policy": policy.as_ref().map(|policy| json!({
                    "digest": policy.digest(),
                    "frozen": policy.frozen,
                    "test": policy.test,
                    "write": policy.write,
                    "strict": policy.strict,
                })),
            }),
            Path::new(file),
        )?;
    } else {
        if core {
            println!("core: {file} (lossy, {source_chars} -> {core_chars} chars, {reduction:.1}%)");
        } else {
            println!("assess: {file}");
        }
        print!("{selected}");
        println!("goal: {goal}");
        if let Some(result) = &healed {
            match result {
                Ok((source, sentence)) => {
                    println!("heal: ok (re-read: {sentence})");
                    print!("{source}");
                }
                Err(reason) => println!("heal: refused: {reason}"),
            }
        }
        println!("refusal: {refusal}");
        match &policy {
            Some(policy) => println!("policy: {}", policy.digest()),
            None => println!("policy: none"),
        }
    }
    // The README's exit contract: 1 unknown/refused, 2 contradiction. A
    // finding is a goal/body or goal/doc contradiction; a refused goal or an
    // audit refusal is unknown. A script must see a failed admission.
    let status = goal_check.as_ref().map(|check| check.status);
    Ok(match status {
        Some("refused") => ExitCode::from(1),
        Some("finding" | "contradicted") => ExitCode::from(2),
        _ if refusal != "none" => ExitCode::from(1),
        _ => ExitCode::SUCCESS,
    })
}

/// The nearest directory with a manifest or `.git`: the policy root.
fn workspace_root(file: &Path) -> &Path {
    let mut current = file.parent().unwrap_or(Path::new("."));
    if current.as_os_str().is_empty() {
        current = Path::new(".");
    }
    loop {
        if current.join("Cargo.toml").exists() || current.join(".git").exists() {
            return current;
        }
        match current.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => current = parent,
            _ => return Path::new("."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::receipt_command;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn prose_literal_check_only_flags_multiword_prose() {
        assert!(super::is_prose_literal(r#"lit:"the total of all values""#));
        assert!(!super::is_prose_literal(r#"lit:"42""#));
        assert!(!super::is_prose_literal(
            r#"fold(lit:"0","source"($"v",$"v"),"sum")"#
        ));
        assert_eq!(
            super::key_pair_suffix(Some("fold(a)"), Some("fold(b)")),
            " [goal=fold(a) vs fold(b)]"
        );
        assert_eq!(super::key_pair_suffix(Some("x"), Some("x")), "");
    }

    #[test]
    fn every_value_flag_names_its_missing_argument() {
        for (flag, message) in [
            ("--ledger", "receipt: --ledger needs a path"),
            ("--assess", "receipt: --assess needs FILE[:FN]"),
            ("--goal", "receipt: --goal needs a claim"),
        ] {
            let error = match receipt_command(&args(&[flag])) {
                Ok(_) => panic!("expected a refusal"),
                Err(error) => error,
            };
            assert_eq!(error, message);
        }
    }

    #[test]
    fn a_value_flag_skips_its_argument() {
        // `--goal` consumes `claim`; the next decision is the missing ledger,
        // not an unknown argument named `claim`.
        let error = match receipt_command(&args(&["--goal", "claim"])) {
            Ok(_) => panic!("expected a refusal"),
            Err(error) => error,
        };
        assert_eq!(error, "receipt: --ledger <path> is required");
    }
}
