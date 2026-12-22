//! Code prompts in the one question surface: `plan <feature>`,
//! `audit|review|code review <path>`, `optimize <path>`,
//! `check <path>[:<fn>]` (the read-only report), `rebuild <path>:<fn>` (the
//! round-trip report), and `build … into <dir>`.
//!
//! The law lives in `rheo-reason`; the file mutation in `rheo-host`; this
//! module only routes a prompt and prints the report.

use crate::route::{Target, bare_function_name, resolve_target, unquote};
use rheo_reason::cut_certificate::{CutCertificate, CutReplay, CutSpan};
#[cfg(test)]
use rheo_reason::reference::ReferenceVerdict;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Every code file under a directory, skipping build and dependency trees.
fn collect_code(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let entries =
            fs::read_dir(&current).map_err(|error| format!("{}: {error}", current.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("");
                if rheo_code::code_reader::skipped_dir(name) {
                    continue;
                }
                stack.push(path);
            } else if rheo_code::code_reader::adapter_for(&path).is_some()
                || rheo_code::code_reader::is_prose_path(&path)
            {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(())
}

/// `rheo ask "audit <path>"` (also `review`/`code review`): the inventory.
pub(crate) fn audit_path(path: &str, explain: bool) -> Result<ExitCode, String> {
    let path = PathBuf::from(path);
    if path.is_dir() {
        return audit_dir(&path, explain);
    }
    audit_file(&path)
}

/// One file's check report, with the diff filter applied. `None` means the
/// filter selected no changed line, not an empty file.
fn check_file(
    file: &Path,
    diff: bool,
) -> Result<Option<(rheo_host::update::CheckReport, usize)>, String> {
    let lines = if diff {
        Some(changed_lines(file)?)
    } else {
        None
    };
    if let Some(lines) = &lines
        && lines.is_empty()
    {
        return Ok(None);
    }
    let report = rheo_host::update::check_file_lines(file, lines.as_deref())?;
    let read = report.exact.len() + report.not_exact.len();
    Ok(Some((report, read)))
}

/// The envelope rows for one file: the summary, then each body that differs,
/// was refused, or is visible but unread.
fn check_summary(report: &rheo_host::update::CheckReport) -> String {
    let file_level = report
        .refused
        .iter()
        .filter(|(name, _)| name == "<file>")
        .count();
    let total =
        report.exact.len() + report.not_exact.len() + report.reviewed.len() + report.refused.len()
            - file_level;
    if !report.reviewed.is_empty() {
        return format!(
            "{total} functions, {} reviewed, {} refused",
            report.reviewed.len(),
            report.refused.len()
        );
    }
    format!(
        "{total} functions, {} exact ({} byte-exact), {} not exact, {} refused",
        report.exact.len(),
        report.byte_exact,
        report.not_exact.len(),
        report.refused.len()
    )
}

fn check_rows(label: &str, report: &rheo_host::update::CheckReport) -> Vec<plugin_api::Json> {
    let mut rows = vec![rheo_effect::row(label, check_summary(report))];
    for name in &report.not_exact {
        rows.push(rheo_effect::row(
            format!("{label}:{name}"),
            "not exact: the body re-emits differently",
        ));
    }
    for (name, reason) in &report.refused {
        rows.push(rheo_effect::row(
            format!("{label}:{name}"),
            format!("refused: {reason}"),
        ));
    }
    for note in &report.notes {
        rows.push(rheo_effect::row(
            format!("{label}:review"),
            note.trim_end().to_string(),
        ));
    }
    for (name, reason) in &report.unread {
        rows.push(rheo_effect::row(
            format!("{label}:{name}"),
            format!("unread: {reason}"),
        ));
    }
    rows
}

/// One envelope for a check. `status` is `ok` when every body was read — a
/// canonical difference is named in `reason_code` and the rows — and `refused`
/// when a body could not be read.
fn check_envelope(
    target: &str,
    reports: &[(String, rheo_host::update::CheckReport)],
) -> rheo_effect::Envelope {
    let mut rows = Vec::new();
    let mut refused = 0usize;
    let mut differed = 0usize;
    for (label, report) in reports {
        rows.extend(check_rows(label, report));
        refused += report.refused.len();
        differed += report.not_exact.len();
    }
    let scope = reports
        .iter()
        .find_map(|(_, report)| report.scope.as_deref())
        .unwrap_or("round-trip fidelity only; tests not run");
    rows.push(rheo_effect::row("scope", scope));
    let source = rheo_effect::Basis::Explicit {
        target: target.to_string(),
    };
    let mut envelope = rheo_effect::Envelope::rows(Some(target.to_string()), source, rows);
    if refused > 0 {
        envelope = envelope.with_status(rheo_effect::Status::Refused);
        envelope.reason_code = "refused_bodies".to_string();
        envelope.reason = format!(
            "{refused} bod{} refused",
            if refused == 1 { "y" } else { "ies" }
        );
    } else if differed > 0 {
        envelope.reason_code = "not_exact".to_string();
        envelope.reason = format!(
            "{differed} bod{} re-emit differently",
            if differed == 1 { "y" } else { "ies" }
        );
    }
    envelope
}

fn check_exit(report: &rheo_host::update::CheckReport) -> ExitCode {
    if report.not_exact.is_empty() && report.refused.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_check(label: &str, report: &rheo_host::update::CheckReport) {
    println!("{label}: {}", check_summary(report));
    println!(
        "  scope: {}",
        report
            .scope
            .as_deref()
            .unwrap_or("round-trip fidelity only; tests not run")
    );
    if std::env::var_os("RHEO_FIDELITY").is_some() {
        println!(
            "  fidelity: {} reflowed by the writer, {} layout-only, {} canonical, {} structural",
            report.reflowed, report.layout_only, report.canonical, report.structural
        );
    }
    for name in &report.not_exact {
        println!("  {name:<24} not exact: the body re-emits differently");
    }
    for (name, reason) in &report.refused {
        println!("  {name:<24} refused: {reason}");
    }
    for note in &report.notes {
        println!("  {}", note.trim_end());
    }
    if !report.unread.is_empty() {
        println!(
            "  {} bodies are visible but unread (a method carries a receiver)",
            report.unread.len()
        );
        for (name, reason) in &report.unread {
            println!("  {name:<24} unread: {reason}");
        }
    }
}

/// `check cut <certificate.json>`: replay a recorded cut from its spans,
/// oracle/suite, and digest. The sources are read; the cut, the LSP, and the
/// suite are not re-run.
fn cut_certificate_path(path: &Path, json: bool) -> Result<ExitCode, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let span = |key: &str| -> Result<CutSpan, String> {
        let span = value
            .get(key)
            .ok_or_else(|| format!("the certificate has no `{key}` span"))?;
        let field = |name: &str| -> Result<&serde_json::Value, String> {
            span.get(name)
                .ok_or_else(|| format!("the `{key}` span has no `{name}`"))
        };
        Ok(CutSpan {
            source: field("source")?
                .as_str()
                .ok_or("span.source is not a string")?
                .to_string(),
            line: field("line")?.as_u64().ok_or("span.line is not a number")? as usize,
            name: field("name")?
                .as_str()
                .ok_or("span.name is not a string")?
                .to_string(),
            text: field("text")?
                .as_str()
                .ok_or("span.text is not a string")?
                .to_string(),
        })
    };
    let certificate = CutCertificate {
        kind: value
            .get("kind")
            .and_then(serde_json::Value::as_str)
            .ok_or("the certificate has no `kind`")?
            .to_string(),
        removed: span("removed")?,
        retained: span("retained")?,
        oracle: value
            .get("oracle")
            .and_then(serde_json::Value::as_str)
            .ok_or("the certificate has no `oracle`")?
            .to_string(),
        suite: value
            .get("suite")
            .and_then(serde_json::Value::as_str)
            .ok_or("the certificate has no `suite`")?
            .to_string(),
        reduction: value
            .get("reduction")
            .and_then(serde_json::Value::as_str)
            .ok_or("the certificate has no `reduction`")?
            .to_string(),
        digest: value
            .get("digest")
            .and_then(serde_json::Value::as_u64)
            .ok_or("the certificate has no `digest`")?,
    };
    let root = path.parent().unwrap_or(Path::new("."));
    let replay = certificate.replay(root);
    if json {
        let value = match &replay {
            CutReplay::Verified { receipt } => serde_json::json!({
                "status": "verified",
                "kind": receipt.kind,
                "removed": receipt.removed,
                "retained": receipt.retained,
                "oracle": receipt.oracle,
                "suite": receipt.suite,
                "reduction": receipt.reduction,
                "digest": receipt.digest,
            }),
            CutReplay::Tampered { reason } => serde_json::json!({
                "status": "tampered", "reason": reason
            }),
            CutReplay::Stale { reason } => serde_json::json!({
                "status": "stale", "reason": reason
            }),
            CutReplay::Refused { reason } => serde_json::json!({
                "status": "refused", "reason": reason
            }),
        };
        crate::json_out::print_compact(value, root)?;
    } else {
        print!("{}", replay.render());
    }
    Ok(if replay.verified() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn locator_line(locator: &str) -> Option<usize> {
    locator
        .strip_prefix("line:")
        .and_then(|rest| rest.split('-').next())
        .and_then(|line| line.parse::<usize>().ok())
}

fn model_source_projection(
    file: &Path,
    lines: Option<(usize, usize)>,
) -> Option<(String, Vec<rheo_host::model::SourceShapeMatch>)> {
    // Projecting every source line against the domain model is a whole-file
    // pass; on a large file it dominates a review. Small files keep the model
    // rows, large files stay fast and quiet.
    const MODEL_SHAPES_MAX_BYTES: u64 = 128 * 1024;
    if fs::metadata(file).ok()?.len() > MODEL_SHAPES_MAX_BYTES {
        return None;
    }
    let dir = rheo_host::model::model_dir(None).ok()?;
    let model = rheo_host::model::load(&dir).ok()??;
    let source = fs::read_to_string(file).ok()?;
    let mut matches = rheo_host::model::match_source_shapes(file, &source, &model).ok()?;
    if let Some((start, end)) = lines {
        matches.retain(|item| {
            locator_line(&item.locator).is_some_and(|line| start <= line && line <= end)
        });
    }
    if matches.is_empty() {
        return None;
    }
    Some((model.model_id, matches))
}

const MODEL_MATCH_ROWS: usize = 12;

fn append_model_matches(
    envelope: &mut rheo_effect::Envelope,
    matches: &[rheo_host::model::SourceShapeMatch],
) {
    if let rheo_effect::Body::Rows(rows) = &mut envelope.body {
        for item in matches.iter().take(MODEL_MATCH_ROWS) {
            let status = if item.known { "known" } else { "unknown" };
            rows.push(rheo_effect::row(
                format!("shape {}", item.locator),
                format!(
                    "{} {} {} ({} witness{})",
                    item.scheme,
                    item.shape_id,
                    status,
                    item.witnesses,
                    if item.witnesses == 1 { "" } else { "es" }
                ),
            ));
        }
        let omitted = matches.len().saturating_sub(MODEL_MATCH_ROWS);
        if omitted > 0 {
            rows.push(rheo_effect::row(
                "shape matches",
                format!("{omitted} more omitted; narrow with a line range or function"),
            ));
        }
    }
}

fn print_model_matches(model_id: &str, matches: &[rheo_host::model::SourceShapeMatch]) {
    println!("model: {model_id}");
    for item in matches.iter().take(MODEL_MATCH_ROWS) {
        let status = if item.known { "known" } else { "unknown" };
        println!(
            "  shape {} {} {} ({} witness{})",
            item.locator,
            item.scheme,
            status,
            item.witnesses,
            if item.witnesses == 1 { "" } else { "es" }
        );
    }
    let omitted = matches.len().saturating_sub(MODEL_MATCH_ROWS);
    if omitted > 0 {
        println!("  … {omitted} more shape matches omitted; narrow with a line range or function");
    }
}

/// Documented-contract findings for a whole-file check: a contract violation
/// or a real refusal is a finding; a doc with no recognized contract is not.
fn contract_findings(
    file: &Path,
    report: &rheo_host::update::CheckReport,
) -> Vec<(String, String)> {
    let Some(language) =
        rheo_code::code_reader::adapter_for(file).and_then(|adapter| adapter.language)
    else {
        return Vec::new();
    };
    let Ok(source) = fs::read_to_string(file) else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for name in report.exact.iter().chain(report.not_exact.iter()) {
        match contract_line(language, &source, name, file) {
            Some(ContractLine::Violated(detail)) => {
                findings.push((name.clone(), format!("contract: violated {detail}")));
            }
            Some(ContractLine::Refused(reason)) => {
                findings.push((name.clone(), format!("contract: refused: {reason}")));
            }
            _ => {}
        }
    }
    findings
}

fn attach_contract_findings(
    mut envelope: rheo_effect::Envelope,
    target: &str,
    findings: &[(String, String)],
) -> rheo_effect::Envelope {
    if findings.is_empty() {
        return envelope;
    }
    if let rheo_effect::Body::Rows(rows) = &mut envelope.body {
        for (name, detail) in findings {
            rows.push(rheo_effect::row(
                format!("{target}:{name}:contract"),
                detail.clone(),
            ));
        }
    }
    envelope = envelope.with_status(rheo_effect::Status::Refused);
    envelope.reason_code = "contract_violated".to_string();
    envelope.reason = format!("{} contract finding(s)", findings.len());
    envelope
}

/// `check <path>`: the read-only report, printed or as one envelope.
pub(crate) fn check_path(path: &str, diff: bool, json: bool) -> Result<ExitCode, String> {
    let file = Path::new(path);
    if !file.is_file() {
        return Err(format!("{} is not a file", file.display()));
    }
    let Some((report, _read)) = check_file(file, diff)? else {
        if json {
            crate::json_out::print_envelope(&check_envelope(path, &[]), Path::new(path));
        } else {
            println!("{}: no changed lines", file.display());
        }
        return Ok(ExitCode::SUCCESS);
    };
    let findings = contract_findings(file, &report);
    let code = if findings.is_empty() {
        check_exit(&report)
    } else {
        ExitCode::FAILURE
    };
    let projection = model_source_projection(file, None);
    if json {
        let label = file.display().to_string();
        let mut envelope = check_envelope(path, &[(label, report)]);
        envelope = attach_contract_findings(envelope, path, &findings);
        if let Some((model_id, matches)) = &projection {
            append_model_matches(&mut envelope, matches);
            crate::json_out::print_envelope_with_model(&envelope, Path::new(path), Some(model_id));
        } else {
            crate::json_out::print_envelope(&envelope, Path::new(path));
        }
    } else {
        print_check(&file.display().to_string(), &report);
        for (name, detail) in &findings {
            println!("  {name:<24} {detail}");
        }
        if let Some((model_id, matches)) = &projection {
            print_model_matches(model_id, matches);
        }
    }
    Ok(code)
}

/// The printed name a caller's spelling resolves to: the exact name first,
/// then a unique `.<name>`/`::<name>` suffix, the way `explain` resolves a
/// method's bare name. `None` means the file has no such body.
fn resolve_printed_name_in(names: &[String], name: &str) -> Option<String> {
    if names.iter().any(|printed| printed == name) {
        return Some(name.to_string());
    }
    if name.contains('.') || name.contains("::") {
        return None;
    }
    let dot = format!(".{name}");
    let colon = format!("::{name}");
    let mut matches = names
        .iter()
        .filter(|printed| printed.ends_with(&dot) || printed.ends_with(&colon));
    let only = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(only.clone())
}

fn resolve_printed_name(
    language: rheo_code::code_reader::Language,
    source: &str,
    name: &str,
) -> Option<String> {
    let names = rheo_code::code_reader::function_names(language, source);
    resolve_printed_name_in(&names, name)
}

fn resolve_symbol_name(
    language: rheo_code::code_reader::Language,
    source: &str,
    name: &str,
) -> Option<String> {
    let names = rheo_code::code_reader::symbol_names(language, source);
    resolve_printed_name_in(&names, name)
}

/// One body's rows out of the file's report: the name is the printed name, so
/// the selection is exact (law 15).
fn narrow_report(
    report: &rheo_host::update::CheckReport,
    name: &str,
) -> rheo_host::update::CheckReport {
    let mut out = rheo_host::update::CheckReport::default();
    if report.exact.iter().any(|exact| exact == name) {
        out.exact.push(name.to_string());
    }
    if report.not_exact.iter().any(|body| body == name) {
        out.not_exact.push(name.to_string());
    }
    if let Some((_, reason)) = report.refused.iter().find(|(body, _)| body == name) {
        out.refused.push((name.to_string(), reason.clone()));
    }
    if report.reviewed.iter().any(|body| body == name) {
        out.reviewed.push(name.to_string());
    }
    if let Some((_, reason)) = report.unread.iter().find(|(body, _)| body == name) {
        out.unread.push((name.to_string(), reason.clone()));
    }
    out.scope = report.scope.clone();
    out
}

/// One body has one verdict, not a census: the counts in `print_check` are the
/// file's, and borrowing them for a selection would misattribute them.
fn print_check_named(label: &str, report: &rheo_host::update::CheckReport, contract: Option<&str>) {
    // The contract verdict leads: the round-trip says the body re-emits, and
    // `exact` alone was read as "the doc holds". A finding is the headline.
    if let Some(contract) = contract {
        println!("  contract: {contract}");
        if contract.starts_with("refused") {
            println!(
                "  next: align the doc comment with the body (or fix the body), then re-run check"
            );
        }
    }
    if !report.exact.is_empty() {
        println!("{label}: exact");
    }
    if !report.reviewed.is_empty() {
        println!("{label}: reviewed");
    }
    if !report.not_exact.is_empty() {
        println!("{label}: not exact: the body re-emits differently");
    }
    for (_, reason) in &report.refused {
        println!("{label}: refused: {reason}");
    }
    for (_, reason) in &report.unread {
        println!("{label}: unread: {reason}");
    }
    println!(
        "  scope: {}",
        report
            .scope
            .as_deref()
            .unwrap_or("round-trip and documented contract only; tests not run")
    );
}

/// The one-body report's prose label: the name first, the file that holds it.
fn named_label(file: &str, name: &str) -> String {
    format!("`{name}` in {file}")
}

fn check_named_envelope(
    label: &str,
    report: &rheo_host::update::CheckReport,
    contract: Option<&str>,
) -> rheo_effect::Envelope {
    let mut rows = Vec::new();
    if !report.exact.is_empty() {
        rows.push(rheo_effect::row(label, "exact"));
    }
    if !report.reviewed.is_empty() {
        rows.push(rheo_effect::row(label, "reviewed"));
    }
    if !report.not_exact.is_empty() {
        rows.push(rheo_effect::row(
            label,
            "not exact: the body re-emits differently",
        ));
    }
    for (_, reason) in &report.refused {
        rows.push(rheo_effect::row(label, format!("refused: {reason}")));
    }
    for (_, reason) in &report.unread {
        rows.push(rheo_effect::row(label, format!("unread: {reason}")));
    }
    if let Some(contract) = contract {
        rows.push(rheo_effect::row(label, format!("contract: {contract}")));
    }
    let scope = report
        .scope
        .as_deref()
        .unwrap_or("round-trip and documented contract only; tests not run");
    rows.push(rheo_effect::row("scope", scope));
    let mut envelope = rheo_effect::Envelope::rows(
        Some(label.to_string()),
        rheo_effect::Basis::Explicit {
            target: label.to_string(),
        },
        rows,
    );
    let contract_failed =
        contract.is_some_and(|line| line.starts_with("violated") || line.starts_with("refused"));
    if !report.refused.is_empty() {
        envelope = envelope.with_status(rheo_effect::Status::Refused);
        envelope.reason_code = "refused_bodies".to_string();
        envelope.reason = "1 body refused".to_string();
    } else if !report.not_exact.is_empty() {
        envelope.reason_code = "not_exact".to_string();
        envelope.reason = "1 body re-emits differently".to_string();
    }
    if contract_failed {
        envelope = envelope.with_status(rheo_effect::Status::Refused);
        if report.refused.is_empty() && report.not_exact.is_empty() {
            envelope.reason_code = "contract_violated".to_string();
            envelope.reason = "the body violates its documented contract".to_string();
        }
    }
    envelope
}

/// `check <path>:<fn>`: the file's read-only report, narrowed to one body.
///
/// The name is resolved by the same enumeration `explain` reads, so a name the
/// audit prints is a name this accepts (law 15). The pass is the file's own
/// `check`: a language that has it answers here, and `rebuild` stays the
/// `rebuild` verb's work.
pub(crate) fn check_named(
    path: &str,
    name: &str,
    diff: bool,
    json: bool,
) -> Result<ExitCode, String> {
    let file = Path::new(path);
    if !file.is_file() {
        return Err(format!("{} is not a file", file.display()));
    }
    let file_label = file.display().to_string();
    // The file's own `check` answers first: an adapter without the pass refuses
    // with its true capabilities, before any name is resolved.
    let Some((report, _read)) = check_file(file, diff)? else {
        if json {
            crate::json_out::print_envelope(&check_envelope(path, &[]), Path::new(path));
        } else {
            println!("{file_label}: no changed lines");
        }
        return Ok(ExitCode::SUCCESS);
    };
    let Some(language) =
        rheo_code::code_reader::adapter_for(file).and_then(|adapter| adapter.language)
    else {
        return Err(format!("{} has no code adapter", file.display()));
    };
    let source =
        fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let (report, printed) = if let Some(printed) = resolve_printed_name(language, &source, name) {
        (report, printed)
    } else if language == rheo_code::code_reader::Language::Rust
        && let Some(printed) = resolve_symbol_name(language, &source, name)
    {
        let lines = if diff {
            Some(changed_lines(file)?)
        } else {
            None
        };
        let Some(scoped) =
            rheo_host::update::check_rust_symbol(&source, &printed, lines.as_deref())
        else {
            return Err(rheo_code::code_reader::not_a_function(
                language,
                &source,
                name,
                &file_label,
            ));
        };
        (scoped, printed)
    } else {
        // A file that read no body at all reports that reason: a miss about one
        // name would hide the file-level refusal.
        if let Some((_, reason)) = report.refused.iter().find(|(body, _)| body == "<file>") {
            return Err(format!("{file_label}: refused: {reason}"));
        }
        return Err(rheo_code::code_reader::not_a_function(
            language,
            &source,
            name,
            &file_label,
        ));
    };
    let narrowed = narrow_report(&report, &printed);
    // The envelope's target stays the `<path>:<fn>` spelling a caller can type;
    // the prose names the body first.
    let target = format!("{file_label}:{printed}");
    let label = named_label(&file_label, &printed);
    if narrowed.exact.is_empty()
        && narrowed.not_exact.is_empty()
        && narrowed.reviewed.is_empty()
        && narrowed.refused.is_empty()
        && narrowed.unread.is_empty()
    {
        if diff {
            if json {
                crate::json_out::print_envelope(&check_envelope(&target, &[]), Path::new(&target));
            } else {
                println!("{label}: no changed lines");
            }
            return Ok(ExitCode::SUCCESS);
        }
        return Err(format!(
            "`{printed}` names a body the check pass did not read in {file_label}"
        ));
    }
    let contract = contract_line(language, &source, &printed, file).map(|line| match line {
        ContractLine::Holds => "holds".to_string(),
        ContractLine::Violated(detail) => format!("violated {detail}"),
        ContractLine::Refused(reason) => format!("refused: {reason}"),
    });
    let contract_failed = contract
        .as_deref()
        .is_some_and(|line| line.starts_with("violated") || line.starts_with("refused"));
    let code = if contract_failed {
        ExitCode::FAILURE
    } else {
        check_exit(&narrowed)
    };
    let projection = model_source_projection(
        file,
        rheo_code::code_reader::function_line_range(language, &source, &printed),
    );
    if json {
        let mut envelope = check_named_envelope(&target, &narrowed, contract.as_deref());
        if let Some((model_id, matches)) = &projection {
            append_model_matches(&mut envelope, matches);
            crate::json_out::print_envelope_with_model(
                &envelope,
                Path::new(&target),
                Some(model_id),
            );
        } else {
            crate::json_out::print_envelope(&envelope, Path::new(&target));
        }
    } else {
        print_check_named(&label, &narrowed, contract.as_deref());
        if let Some((model_id, matches)) = &projection {
            print_model_matches(model_id, matches);
        }
    }
    Ok(code)
}

/// `check <dir>`: every code file under a directory, one report or one envelope.
fn check_dir(dir: &Path, diff: bool, json: bool) -> Result<ExitCode, String> {
    let mut files = Vec::new();
    collect_code(dir, &mut files)?;
    if files.is_empty() {
        return Err(format!("{} holds no code file to check", dir.display()));
    }
    let mut failed = false;
    let mut checked = 0usize;
    let mut read = 0usize;
    let mut reports = Vec::new();
    for file in &files {
        // A prose doc is the doc side's, not the code adapter's: a directory
        // check reports code only and does not fail on a README.
        if rheo_code::code_reader::is_prose_path(file) {
            continue;
        }
        checked += 1;
        match check_file(file, diff) {
            Ok(Some((report, bodies))) => {
                read += bodies;
                failed |= !report.not_exact.is_empty() || !report.refused.is_empty();
                if json {
                    reports.push((file.display().to_string(), report));
                } else {
                    print_check(&file.display().to_string(), &report);
                }
            }
            Ok(None) => {
                if !json {
                    println!("{}: no changed lines", file.display());
                }
            }
            Err(reason) => {
                failed = true;
                if json {
                    let mut report = rheo_host::update::CheckReport::default();
                    report.refused.push(("<file>".to_string(), reason));
                    reports.push((file.display().to_string(), report));
                } else {
                    println!("{}: {reason}", file.display());
                }
            }
        }
    }
    if checked == 0 {
        return Err(format!(
            "{} holds no code file to check; the prose side is `audit`/`optimize`",
            dir.display()
        ));
    }
    // A directory that reads no body is not a clean directory: a zero count
    // and a directory of exact bodies look identical on the exit code.
    if read == 0 {
        let reason = format!(
            "{checked} file(s) read, 0 function bodies; a directory that reads nothing is not clean"
        );
        if json {
            let envelope = rheo_effect::Envelope::refused(
                Some(dir.display().to_string()),
                rheo_effect::Basis::Explicit {
                    target: dir.display().to_string(),
                },
                "refused_bodies",
                &reason,
                rheo_effect::Next::command("name a file with function bodies, or run rheo doctor"),
            );
            crate::json_out::print_envelope(&envelope, dir);
        } else {
            return Err(format!("{}: refused: {reason}", dir.display()));
        }
        return Ok(ExitCode::FAILURE);
    }
    // Two names for one body in one module is the concision the corpus
    // actually contains. It is a report, not a failure: delegation changes an
    // API shape, so the author decides.
    let duplicates = rheo_host::update::duplicate_ts_bodies(&files);
    if !json && !duplicates.is_empty() {
        println!("same sentence: {} group(s)", duplicates.len());
        for group in &duplicates {
            println!("  {}: {}", group.path.display(), group.names.join(" = "));
            println!("    {}", group.sentence);
        }
    }
    if json {
        crate::json_out::print_envelope(&check_envelope(&dir.display().to_string(), &reports), dir);
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// The new-file line ranges of the working tree and index diffs for one path.
fn changed_lines(file: &Path) -> Result<Vec<(usize, usize)>, String> {
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    let name = file
        .file_name()
        .ok_or_else(|| format!("{} has no file name", file.display()))?;
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for staged in [false, true] {
        let mut command = std::process::Command::new("git");
        command.arg("-C").arg(dir).args(["diff", "-U0"]);
        if staged {
            command.arg("--cached");
        }
        let output = command
            .arg("--")
            .arg(name)
            .output()
            .map_err(|error| format!("git diff: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "git diff: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let Some(rest) = line.strip_prefix("@@ ") else {
                continue;
            };
            let Some(plus) = rest.split(' ').find(|part| part.starts_with('+')) else {
                continue;
            };
            let plus = &plus[1..];
            let (start, count) = match plus.split_once(',') {
                Some((start, count)) => (start, count.parse::<usize>().unwrap_or(1)),
                None => (plus, 1),
            };
            let start = start.parse::<usize>().unwrap_or(1);
            // A pure deletion reports a zero-length range at the new position;
            // the enclosing function still changed.
            ranges.push((start, start + count.saturating_sub(1)));
        }
    }
    ranges.sort_unstable();
    Ok(ranges)
}

/// `rheo ask "undo <path>"`: restore the newest backup.
pub(crate) fn undo_path(path: &str) -> Result<ExitCode, String> {
    let restored = rheo_host::update::undo_file(Path::new(path))?;
    println!("restored {} from {}", path, restored.display());
    Ok(ExitCode::SUCCESS)
}

/// A prose document the numeric prose audit can read. It is not rewritten;
/// the audit names the claims and any numeric contradiction.
/// The installed lexicon, loaded once, for the audit's pair/contrast classes.
/// `None` means no lexicon is installed: those classes are named as skipped,
/// never silently called consistent.
fn claim_wordnet() -> Option<&'static rheo_read::wordnet::WordNet> {
    static WORDNET: std::sync::OnceLock<Option<rheo_read::wordnet::WordNet>> =
        std::sync::OnceLock::new();
    WORDNET
        .get_or_init(|| {
            let (wordnet_dir, _) = crate::ask::find_lexicons()?;
            rheo_read::wordnet::WordNet::load_cached(
                &wordnet_dir,
                Some(&rheo_read::wordnet::shared_cache_dir()),
            )
            .ok()
        })
        .as_ref()
}

/// The finite verbs of the declared lexicon, loaded once. `None` means no
/// lexicon is installed; the numeric audit still runs, but a surface it cannot
/// bind is not silently called consistent.
pub(crate) fn claim_verbs() -> Option<&'static std::collections::BTreeSet<String>> {
    static FINITE: std::sync::OnceLock<Option<std::collections::BTreeSet<String>>> =
        std::sync::OnceLock::new();
    FINITE
        .get_or_init(|| {
            let (wordnet_dir, _) = crate::ask::find_lexicons()?;
            let wordnet = rheo_read::wordnet::WordNet::load_cached(
                &wordnet_dir,
                Some(&rheo_read::wordnet::shared_cache_dir()),
            )
            .ok()?;
            let mut finite = std::collections::BTreeSet::new();
            // The lemma list is the verbs; the suffix forms are their finite
            // spellings. A base lemma can be a noun (`budget`), so the lemma
            // itself is not inserted.
            for lemma in wordnet.verb_lemmas() {
                for form in rheo_read::cues::forms(lemma) {
                    let lower = form.to_lowercase();
                    if finite_form(&lower) {
                        finite.insert(lower);
                    }
                }
            }
            for form in wordnet.verb_forms() {
                let lower = form.to_lowercase();
                // An irregular past (`gave`, `sold`) is an inflection; a
                // gerund (`running`) is not the clause's finite verb.
                let irregular = wordnet.inflected_lemma(&lower) != lower && !lower.ends_with("ing");
                if irregular {
                    finite.insert(lower);
                }
            }
            for word in [
                "is", "are", "was", "were", "has", "have", "had", "do", "does", "did", "can",
                "could", "will", "would", "shall", "should", "may", "might", "must",
            ] {
                finite.insert(word.to_string());
            }
            Some(finite)
        })
        .as_ref()
}

/// A regular finite morphology: third-person `-s` or past `-ed`.
fn finite_form(word: &str) -> bool {
    (word.ends_with('s') && !word.ends_with("ss")) || word.ends_with("ed")
}

/// A document whose sentences yield no claim in the declared lexicon is a
/// surface the reader cannot bind. Refuse it by name, with the first sentence
/// that refused, instead of letting the numeric audit invent a subject from an
/// English table (the French probe bound `le` to two different quantities).
fn claim_gate(file: &Path, text: &str) -> Result<(), String> {
    let Some(verbs) = claim_verbs() else {
        return Ok(());
    };
    let label = file.display().to_string();
    // The relation must be a finite verb: a WordNet lemma also names nouns
    // (`budget`, `reserve`), which is how the French probe read as English.
    // The finite set is this adapter's, not the engine's.
    let document =
        rheo_read::query::prose::read_document(&label, text, &|word| verbs.contains(word));
    if std::env::var_os("RHEO_CLAIM_DEBUG").is_some() {
        eprintln!(
            "claim-gate: verbs={} specs={} skips={:?}",
            verbs.len(),
            document.specs.len(),
            document
                .skipped
                .iter()
                .map(|skip| &skip.reason)
                .collect::<Vec<_>>()
        );
    }
    if !document.specs.is_empty() {
        return Ok(());
    }
    let structural = |reason: &str| {
        matches!(
            reason,
            "heading" | "table row" | "code fence" | "horizontal rule"
        )
    };
    let first = document
        .skipped
        .iter()
        .find(|skip| !structural(&skip.reason))
        .or_else(|| document.skipped.first());
    let at = match first {
        Some(skip) => format!("first at line {}: {}", skip.span.line, skip.reason),
        None => "the document has no prose".to_string(),
    };
    Err(format!(
        "{label}: refused: no claim in the declared verb lexicon ({at}); \
         a non-English document is not read as English"
    ))
}

/// `review <doc> against <code>`: every document claim that names a function is
/// checked against its declaration. A mismatch names the field and both spans;
/// a claim that names no function is not compared. Rust, TypeScript, and Python
/// share one declaration parser and one kind table; another language refuses
/// by name.
fn review_against(doc: &str, code: &str) -> Result<ExitCode, String> {
    let code_path = Path::new(code);
    let Some(adapter) = rheo_code::code_reader::adapter_for(code_path) else {
        return Err(format!("{} has no code adapter", code_path.display()));
    };
    let Some(language) = adapter.language.filter(|_| adapter.declarations) else {
        return Err(format!(
            "`review <doc> against <code>` needs a declaration contract; {} has no contract adapter yet",
            adapter.name
        ));
    };
    let Some(verbs) = claim_verbs() else {
        return Err("a document review needs the declared lexicon; set RHEO_LEXICONS".to_string());
    };
    let text = fs::read_to_string(doc).map_err(|error| format!("{doc}: {error}"))?;
    let source = fs::read_to_string(code).map_err(|error| format!("{code}: {error}"))?;
    let document = rheo_read::query::prose::read_document(doc, &text, &|word| verbs.contains(word));
    let (mut compared, mut matches, mut mismatches, mut refused) = (0usize, 0usize, 0usize, 0usize);
    let (mut body_matches, mut body_mismatches) = (0usize, 0usize);
    for spec in &document.specs {
        let Some((claim, doc_span)) = rheo_read::query::prose::claim_partial(spec) else {
            continue;
        };
        let verdict =
            rheo_code::code_reader::compare_declared_claim(language, &claim, &source, &doc_span);
        compared += 1;
        let span = &spec.effects[0].span;
        match verdict {
            rheo_reason::signature::Verdict::Match => {
                matches += 1;
                println!("  match {}:{}: {}", span.source, span.line, spec.claim);
            }
            rheo_reason::signature::Verdict::Mismatch {
                field,
                doc,
                source,
                doc_span,
                source_span,
            } => {
                mismatches += 1;
                println!(
                    "  mismatch {doc_span}: {field} says `{doc}`, code says `{source}` \
                     ({source_span})"
                );
            }
            rheo_reason::signature::Verdict::Refusal(reason) => {
                refused += 1;
                println!("  refused {}:{}: {reason}", span.source, span.line);
            }
        }
        // The declaration names the wrapper; the body constructs the payload.
        // A body that constructs a different payload is a finding the
        // declaration cannot see (`Some("x")` under `Option<i32>`).
        if let Some(name) = rheo_read::query::prose::claim_function(spec)
            && let Some(body) = rheo_code::code_reader::function_body(language, &source, name)
            && let Some(verdict) = rheo_read::query::prose::compare_claim_body(spec, &body)
        {
            match verdict {
                rheo_reason::signature::Verdict::Match => body_matches += 1,
                rheo_reason::signature::Verdict::Mismatch { source, .. } => {
                    body_mismatches += 1;
                    println!(
                        "  body mismatch {}:{}: the body constructs `{source}`",
                        span.source, span.line
                    );
                }
                _ => {}
            }
        }
    }
    println!(
        "review: {} claims, {compared} compared, {matches} match, {mismatches} mismatch, \
         {refused} refused; body {body_matches} agree, {body_mismatches} disagree",
        document.specs.len()
    );
    if compared == 0 {
        return Err(format!(
            "no claim in {doc} names a function in {code}; nothing to compare"
        ));
    }
    Ok(if mismatches + body_mismatches > 0 {
        ExitCode::from(2)
    } else if refused > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn prose_report(file: &Path) -> Result<ExitCode, String> {
    let text = fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    claim_gate(file, &text)?;
    let (audit, classes) = claim_classes(&text, &file.display().to_string());
    println!(
        "{}: prose · {} sections · {} quantities · {} findings",
        file.display(),
        audit.sections,
        audit.claims.len(),
        audit.findings.len() + classes.findings()
    );
    print!("{}", audit.render());
    for line in &classes.lines {
        println!("{line}");
    }
    println!(
        "scope: attested claims; numeric bounds, explicit pairs, and contrasts; prose is not rewritten"
    );
    if !classes.classified {
        println!(
            "skipped: explicit pairs and contrasts need the declared lexicon; set RHEO_LEXICONS"
        );
    }
    Ok(if audit.contradicts() || classes.pairs > 0 {
        ExitCode::from(2)
    } else if audit.clean()
        && classes.revisions == 0
        && classes.temporal == 0
        && classes.contrasts == 0
        && classes.classified
    {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// Contract sections (`Raises:`) are judged by the contract law, not as
/// generic prose claims. Blank their lines, preserving line count so citations
/// stay in source coordinates.
fn without_contract_sections(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<&str> = Vec::with_capacity(lines.len());
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index];
        let trimmed = line.trim();
        let indent = line.len() - line.trim_start().len();
        if trimmed.eq_ignore_ascii_case("raises:") || trimmed.starts_with(":raises ") {
            out.push("");
            index += 1;
            if trimmed.eq_ignore_ascii_case("raises:") {
                while index < lines.len() {
                    let entry = lines[index];
                    let entry_trimmed = entry.trim();
                    if entry_trimmed.is_empty() {
                        out.push("");
                        index += 1;
                        continue;
                    }
                    let entry_indent = entry.len() - entry.trim_start().len();
                    if entry_indent <= indent {
                        break;
                    }
                    out.push("");
                    index += 1;
                }
            }
            continue;
        }
        out.push(line);
        index += 1;
    }
    out.join("\n")
}

/// `audit <file.py> --docstring`: the Python document surface. Each module,
/// class and function docstring is read as claims with a source line; a
/// docstring that yields no claim is a named refusal at its line, and a file
/// with no docstring refuses by name.
fn docstring_report(file: &Path) -> Result<ExitCode, String> {
    if !file.is_file() {
        return Err(format!("{} is not a file", file.display()));
    }
    if file.extension().and_then(|ext| ext.to_str()) != Some("py") {
        return Err(format!(
            "{} has no docstring surface; `--docstring` is declared for Python",
            file.display()
        ));
    }
    let source =
        fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let found = rheo_py::docstrings(&source);
    if found.is_empty() {
        return Err(format!(
            "{}: refused: no module, class or function docstring",
            file.display()
        ));
    }
    let Some(verbs) = claim_verbs() else {
        return Err(format!(
            "{}: a docstring review needs the declared lexicon; set RHEO_LEXICONS",
            file.display()
        ));
    };
    let label = file.display().to_string();
    let (mut claims, mut skips, mut refusals) = (0usize, 0usize, 0usize);
    println!("{label}: docstring · {} found", found.len());
    for doc in &found {
        let owner = if doc.owner.is_empty() {
            "<module>".to_string()
        } else {
            doc.owner.clone()
        };
        let prose = without_contract_sections(&doc.text);
        let document =
            rheo_read::query::prose::read_document_of(&label, &prose, &doc.owner, &|word| {
                verbs.contains(word)
            });
        println!(
            "  {owner} · line {} · {} claims · {} skips",
            doc.line,
            document.specs.len(),
            document.skipped.len()
        );
        for spec in &document.specs {
            let line = doc.line + spec.effects[0].span.line.saturating_sub(1);
            println!("    claim {label}:{line}: {}", spec.claim);
            claims += 1;
        }
        for skip in &document.skipped {
            let line = doc.line + skip.span.line.saturating_sub(1);
            println!("    skip {label}:{line}: {}", skip.reason);
            skips += 1;
        }
        if document.specs.is_empty() {
            refusals += 1;
            println!(
                "    refused: `{owner}` docstring at line {} carries no claim",
                doc.line
            );
        }
    }
    println!("docstring: {claims} claims, {skips} skips, {refusals} claim-free");
    Ok(if refusals > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// The audit's claim classes for one text: quantities, plus the consistency
/// law's explicit pairs, temporal conflicts, and contrasts. A class the
/// declared lexicon cannot run is named, never counted as consistent.
struct ClaimClasses {
    pairs: usize,
    /// Two positive values of one functional relation: a revision candidate,
    /// not a denial (`docs/decisions/0169`).
    revisions: usize,
    temporal: usize,
    contrasts: usize,
    classified: bool,
    lines: Vec<String>,
}

impl ClaimClasses {
    fn findings(&self) -> usize {
        self.pairs + self.revisions + self.temporal + self.contrasts
    }
}

fn claim_classes(text: &str, label: &str) -> (plugin_lp::prose::Audit, ClaimClasses) {
    let audit = plugin_lp::prose::audit(text);
    let mut classes = ClaimClasses {
        pairs: 0,
        revisions: 0,
        temporal: 0,
        contrasts: 0,
        classified: claim_wordnet().is_some(),
        lines: Vec::new(),
    };
    let Some(wordnet) = claim_wordnet() else {
        return (audit, classes);
    };
    let scope = rheo_read::query::Scope {
        start: 1,
        end: usize::MAX,
        label: label.to_string(),
    };
    let Ok(reply) = rheo_read::query::consistency::check(
        "audit",
        Some(text),
        &scope,
        wordnet,
        None,
        rheo_read::query::ConsistencyKind::List,
    ) else {
        return (audit, classes);
    };
    let rheo_read::query::Verdict::Consistency {
        pairs,
        temporal,
        contrasts,
        ..
    } = reply.verdict
    else {
        return (audit, classes);
    };
    // One finding is one line: a wrapped citation is flattened for display,
    // never rewritten in the proof.
    let flat = |quote: &str| quote.split_whitespace().collect::<Vec<_>>().join(" ");
    for pair in &pairs {
        if pair.revision {
            classes.lines.push(format!(
                "  revision p{}: `{}` vs p{}: `{}`",
                pair.positive.page,
                flat(&pair.positive.quote),
                pair.negative.page,
                flat(&pair.negative.quote)
            ));
            classes.revisions += 1;
            continue;
        }
        classes.lines.push(format!(
            "  contradiction p{}: `{}` vs p{}: `{}`",
            pair.positive.page,
            flat(&pair.positive.quote),
            pair.negative.page,
            flat(&pair.negative.quote)
        ));
    }
    for conflict in &temporal {
        classes.lines.push(format!(
            "  temporal conflict: {} ({} p{} -> {} p{}): state `{}`",
            conflict.subject,
            conflict.earlier_year,
            conflict.earlier.page,
            conflict.later_year,
            conflict.later.page,
            conflict.state
        ));
    }
    for contrast in &contrasts {
        classes.lines.push(format!(
            "  contrast: {} (p{} vs p{})",
            contrast.subject, contrast.first.page, contrast.second.page
        ));
    }
    classes.pairs = pairs.len() - classes.revisions;
    classes.temporal = temporal.len();
    classes.contrasts = contrasts.len();
    (audit, classes)
}

fn prose_summary(file: &Path) -> (usize, usize, usize) {
    let Ok(text) = fs::read_to_string(file) else {
        return (0, 0, 0);
    };
    let (audit, classes) = claim_classes(&text, &file.display().to_string());
    let status = if audit.contradicts() || classes.pairs > 0 {
        "inconsistent"
    } else if audit.clean()
        && classes.revisions == 0
        && classes.temporal == 0
        && classes.contrasts == 0
        && classes.classified
    {
        "consistent"
    } else {
        "ambiguous"
    };
    println!(
        "  {}: prose {status} · {} quantities · {} findings",
        file.display(),
        audit.claims.len(),
        audit.findings.len() + classes.findings()
    );
    (
        audit.claims.len(),
        audit.findings.len() + classes.findings(),
        usize::from(audit.contradicts() || classes.pairs > 0),
    )
}

fn optimize_tier(report: &rheo_host::update::OptimizeReport, name: &str) -> usize {
    // A join edit carries its mechanism in parentheses; the certificate names
    // the bare function and then `:`. Match the certificate owner.
    let owner = name.split(" (").next().unwrap_or(name);
    if report
        .certificates
        .iter()
        .any(|c| c.strip_prefix(owner).is_some_and(|r| r.starts_with(':')))
    {
        0
    } else if report.law_proven.iter().any(|n| n == name) {
        1
    } else {
        2
    }
}

/// The machine form of a preview or write report. `--json` must not print a
/// human diff and call it JSON.
fn emit_optimize_json(file: &Path, report: &rheo_host::update::OptimizeReport, written: bool) {
    let tiers = (0..3)
        .map(|tier| {
            report
                .edits
                .iter()
                .filter(|edit| optimize_tier(report, &edit.name) == tier)
                .count()
        })
        .collect::<Vec<_>>();
    let edits = report
        .edits
        .iter()
        .map(|edit| {
            serde_json::json!({
                "name": edit.name,
                "applies": edit.applies,
                "before": edit.before,
                "after": edit.after,
            })
        })
        .collect::<Vec<_>>();
    let value = serde_json::json!({
        "status": if written
            && (!report.rewritten.is_empty()
                || !report.folds.is_empty()
                || report.backup.is_some())
        {
            "written"
        } else if report.edits.is_empty() && report.folds.is_empty() {
            "canonical"
        } else {
            "proposed"
        },
        "target_kind": "code_file",
        "file": file.display().to_string(),
        "rewritten": report.rewritten,
        "unchanged": report.unchanged,
        "no_test": report.no_test,
        "certified": tiers[0],
        "law_witnessed": report.law_proven,
        "peephole": tiers[2],
        "folds": report.folds,
        "edits": edits,
        "refused": report.refused.iter().map(|(name, reason)| {
            serde_json::json!({"name": name, "reason": reason})
        }).collect::<Vec<_>>(),
        "certificates": report.certificates,
        "backup": report.backup.as_ref().map(|path| path.display().to_string()),
    });
    let mut value = value;
    crate::json_out::pin(&mut value, file);
    println!(
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string())
    );
}

/// Print one optimize report; the file name is the report's header.
fn print_optimize_report(file: &Path, report: &rheo_host::update::OptimizeReport, json: bool) {
    if json {
        emit_optimize_json(file, report, true);
        return;
    }
    println!(
        "{}: {} rewritten, {} unchanged, {} no test, {} refused",
        file.display(),
        report.rewritten.len(),
        report.unchanged.len(),
        report.no_test.len(),
        report.refused.len()
    );
    for name in &report.rewritten {
        println!("  {name:<24} rewritten");
    }
    for name in &report.unchanged {
        println!("  {name:<24} already canonical");
    }
    for name in &report.no_test {
        println!("  {name:<24} skipped: no test names it");
    }
    for name in &report.law_proven {
        println!("  {name:<24} by law witness (the crate suite is the oracle)");
    }
    for fold in &report.folds {
        println!("  fold: {fold}");
    }
    for certificate in &report.certificates {
        println!("  certificate: {certificate}");
    }
    if report.gate_refused_with_law > 0 {
        println!(
            "  {} refused bodies still have a law splice: {}",
            report.gate_refused_with_law,
            report.gate_refused_with_law_names.join(", ")
        );
    }
    for (name, reason) in &report.refused {
        println!("  {name:<24} refused: {reason}");
    }
    if let Some(backup) = &report.backup {
        println!("backup {}", backup.display());
    }
}

/// One proposed body as a unified diff: the unchanged head and tail are
/// context, the old middle is `-`, the new middle is `+`. The hunk header is
/// `@@ -start,count +start,count @@`, so the proposal reads like `git diff`.
fn print_body_diff(path: &std::path::Path, start: usize, before: &str, after: &str) {
    let old: Vec<&str> = before.trim_matches('\n').lines().collect();
    let new: Vec<&str> = after.trim_matches('\n').lines().collect();
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - head;
    let mut tail = 0;
    while tail < room && old[old.len() - 1 - tail] == new[new.len() - 1 - tail] {
        tail += 1;
    }
    const CONTEXT: usize = 2;
    let shown = head.min(CONTEXT);
    let tail_shown = tail.min(CONTEXT);
    let old_count = shown + (old.len() - head - tail) + tail_shown;
    let new_count = shown + (new.len() - head - tail) + tail_shown;
    let hunk = start + head - shown;
    let displayed = path.display().to_string();
    let displayed = displayed.strip_prefix("./").unwrap_or(&displayed);
    let displayed = displayed.strip_prefix('/').unwrap_or(displayed);
    println!("--- a/{displayed}");
    println!("+++ b/{displayed}");
    println!("@@ -{hunk},{old_count} +{hunk},{new_count} @@");
    for line in &old[head - shown..head] {
        println!(" {line}");
    }
    for line in &old[head..old.len() - tail] {
        println!("-{line}");
    }
    for line in &new[head..new.len() - tail] {
        println!("+{line}");
    }
    // The context is the lines adjacent to the change, not the last lines of
    // the whole body: a body with a long unchanged suffix must not push its
    // final lines into a hunk that does not contain them.
    for line in &old[old.len() - tail..old.len() - tail + tail_shown] {
        println!(" {line}");
    }
}

/// The proposal, the refusal, and no write: `simplify <path>` is a preview.
/// Edits rank by witness strength — certificate-bearing algorithmic
/// rewrites first, law-witnessed line laws next, plain peephole proposals
/// last — so a preview's signal is not buried under let-inlines.
fn print_preview(file: &Path, report: &rheo_host::update::OptimizeReport, json: bool) {
    if json {
        emit_optimize_json(file, report, false);
        return;
    }
    if report.edits.is_empty() && report.folds.is_empty() {
        println!("{}: already canonical", file.display());
    } else if report.edits.is_empty() {
        println!(
            "{}: {} fold{} ready (no line rewrites)",
            file.display(),
            report.folds.len(),
            if report.folds.len() == 1 { "" } else { "s" }
        );
        for fold in &report.folds {
            println!("  fold: {fold}");
        }
        println!(
            "  apply: call optimize with write:true (CLI: --write) — applies folds behind the suite"
        );
    } else {
        let tier = |name: &str| -> usize { optimize_tier(report, name) };
        // A recorded loser is not re-proposed. The pack keys by the body
        // digest; a changed body is a different site, so the record expires.
        let pack = rheo_reason::law_pack::local();
        let mut skipped = 0usize;
        let mut ranked: Vec<&rheo_host::update::OptimizeEdit> = Vec::new();
        for edit in &report.edits {
            if pack
                .as_ref()
                .is_some_and(|pack| pack.skips_body(&edit.before))
            {
                skipped += 1;
                continue;
            }
            ranked.push(edit);
        }
        ranked.sort_by_key(|edit| tier(&edit.name));
        let tiers = (0..3)
            .map(|t| ranked.iter().filter(|e| tier(&e.name) == t).count())
            .collect::<Vec<_>>();
        println!(
            "{}: {} rewrite{} proposed ({} certified, {} law-witnessed, {} peephole), {} refused",
            file.display(),
            report.edits.len(),
            if report.edits.len() == 1 { "" } else { "s" },
            tiers[0],
            tiers[1],
            tiers[2],
            report.refused.len()
        );
        let source = fs::read_to_string(file).unwrap_or_default();
        if skipped > 0 {
            println!("  {skipped} proposal(s) skipped: recorded losers in law-pack.txt");
        }
        for fold in &report.folds {
            println!("  fold: {fold}");
        }
        for edit in ranked {
            let note = if report.law_proven.iter().any(|n| n == &edit.name) {
                " (by law witness: the crate suite is the oracle)"
            } else if edit.applies {
                ""
            } else {
                " (no covering test; write:true would skip coverage)"
            };
            println!("  {}{note}", edit.name);
            let start = source
                .find(&edit.before)
                .map(|at| source[..at].lines().count() + 1)
                .unwrap_or(1);
            print_body_diff(file, start, &edit.before, &edit.after);
        }
    }
    for (name, reason) in &report.refused {
        println!("  {name:<24} refused: {reason}");
    }
    for certificate in &report.certificates {
        println!("  certificate: {certificate}");
    }
    if !report.edits.is_empty() {
        if rheo_code::code_reader::is_prose_path(file) {
            let copy = rheo_simplify::save::condensed_output_path(file);
            println!(
                "  save copy: call optimize with lossy:true, write:true — saves {} (CLI: `and save`)",
                copy.display()
            );
        }
        if file
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("wgsl"))
        {
            println!(
                "  apply: call optimize with write:true — writes in place (static proof + backup); CLI: `and overwrite` or --write"
            );
        } else {
            println!(
                "  apply: call optimize with write:true — writes in place (backup + covering tests); CLI: `and overwrite`/--write, or save a copy with `and save`"
            );
        }
    }
}

/// Write the optimizer's own splice as `<stem>.condensed.<ext>`. The source is
/// untouched: a copy is a proposal, so no test gate runs.
fn save_copy(file: &Path, report: &rheo_host::update::OptimizeReport) -> Result<(), String> {
    let Some(proposal) = &report.proposal else {
        return Ok(());
    };
    let copy = rheo_simplify::save::condensed_output_path(file);
    fs::write(&copy, proposal).map_err(|error| format!("{}: {error}", copy.display()))?;
    println!("saved copy {}", copy.display());
    Ok(())
}

/// WGSL has no cargo oracle and no semantic rewrite pass. Its safe cuts are
/// static: an unreachable helper cannot run; an adjacent pure `let` with the
/// same rhs reuses the first binding. The proof is the certificate.
fn optimize_wgsl(file: &Path, preview: bool) -> Result<rheo_host::update::OptimizeReport, String> {
    let source =
        fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let edits = rheo_wgsl::safe_edits(&source)?;
    let footgun_notes: Vec<String> = rheo_code::code_reader::wgsl_footgun_review(&source, None)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.trim_start().to_string())
        .collect();
    let mut report = rheo_host::update::OptimizeReport {
        rewritten: Vec::new(),
        unchanged: Vec::new(),
        no_test: Vec::new(),
        law_proven: Vec::new(),
        certificates: edits
            .iter()
            .map(|edit| format!("{}: {}", edit.name, edit.proof))
            .collect(),
        gate_refused_with_law: 0,
        gate_refused_with_law_names: Vec::new(),
        refused: Vec::new(),
        folds: footgun_notes,
        backup: None,
        edits: edits
            .iter()
            .map(|edit| rheo_host::update::OptimizeEdit {
                name: edit.name.clone(),
                before: edit.before.clone(),
                after: edit.after.clone(),
                applies: true,
            })
            .collect(),
        proposal: preview.then(|| rheo_wgsl::apply_edits(&source, &edits)),
    };
    if !preview && !edits.is_empty() {
        let updated = rheo_wgsl::apply_edits(&source, &edits);
        let backup = PathBuf::from(format!("{}.rheo-backup", file.display()));
        let (plan_root, relative) = crate::plan::resolve_file(&file.to_string_lossy())
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let spec = rheo_host::witness::OracleSpec::postcondition(
            relative.display().to_string(),
            rheo_host::session::content_digest(updated.as_bytes()),
        );
        fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
        crate::plan::apply_file_at_witness(
            &plan_root,
            &relative,
            Some(&source),
            &updated,
            "wgsl optimize",
            &spec.id,
            &spec,
            Some(&[]),
        )
        .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))?;
        report.rewritten = edits.iter().map(|edit| edit.name.clone()).collect();
        report.backup = Some(backup);
    }
    Ok(report)
}

fn oracle_spec(
    root: &std::path::Path,
    label: &str,
    command: &str,
    paths: Vec<String>,
) -> rheo_host::witness::OracleSpec {
    let parts: Vec<String> = command.split_whitespace().map(str::to_string).collect();
    if parts.first().map(String::as_str) == Some("cargo")
        && parts.get(1).map(String::as_str) == Some("test")
    {
        let mut argv = parts;
        if !argv.iter().any(|part| part == "--test-threads=1") {
            argv.push("--".to_string());
            argv.push("--test-threads=1".to_string());
        }
        rheo_host::witness::OracleSpec::command(
            label.to_string(),
            "crate",
            argv,
            paths,
            rheo_host::witness::BaselinePolicy::Strict,
            rheo_host::witness::RedRequirement::NotRequired,
        )
        .with_env(
            "CARGO_TARGET_DIR",
            root.join("target").display().to_string(),
        )
    } else {
        rheo_host::witness::OracleSpec::shell(
            label.to_string(),
            "workspace",
            command.to_string(),
            paths,
            rheo_host::witness::BaselinePolicy::Strict,
            rheo_host::witness::RedRequirement::NotRequired,
        )
    }
}

fn apply_file_updates(
    root: &std::path::Path,
    updates: Vec<(std::path::PathBuf, String, String)>,
    label: &str,
    oracle_label: &str,
) -> Result<crate::plan::PlanApplied, String> {
    let paths = updates
        .iter()
        .map(|(path, _, _)| path.display().to_string())
        .collect::<Vec<_>>();
    let rows = updates
        .into_iter()
        .map(|(path, before, after)| {
            rheo_code::proposal::Change::new(
                rheo_code::proposal::Kind::Update,
                rheo_code::proposal::Citation::new(path.clone(), 1, label.to_string()),
                rheo_code::proposal::Citation::new(path.clone(), 1, label.to_string()),
                format!("{label}: {}", path.display()),
                rheo_code::proposal::ProposalBasis::Inferred,
                Default::default(),
                rheo_code::proposal::Oracle::Command(oracle_label.to_string()),
            )
            .with_files(vec![rheo_code::proposal::FileChange {
                path,
                before: Some(before),
                after: Some(after),
            }])
        })
        .collect();
    let plan = crate::plan::ChangePlan::new(rows);
    let expected = plan.plan_hash.clone();
    let spec = oracle_spec(root, label, oracle_label, paths);
    crate::plan::apply_with_witness(
        &plan,
        root,
        None,
        Some(&expected),
        &std::collections::BTreeSet::new(),
        &spec,
        Some(&[]),
    )
    .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))
}

fn relative_to(
    root: &std::path::Path,
    file: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    file.strip_prefix(&root)
        .map(std::path::Path::to_path_buf)
        .map_err(|_| format!("{} is outside {}", file.display(), root.display()))
}

fn optimize_code_file(
    file: &Path,
    preview: bool,
    contexts: &mut BTreeMap<PathBuf, rheo_host::update::CrateContext>,
    test_command: Option<&str>,
) -> Result<rheo_host::update::OptimizeReport, String> {
    let kind = rheo_code::code_reader::adapter_for(file)
        .filter(|adapter| adapter.has(rheo_code::code_reader::Verb::Optimize))
        .and_then(|adapter| adapter.reader())
        .map(|reader| reader.optimize_kind());
    match kind {
        Some(rheo_reason::adapter::OptimizeKind::TypeScript) => {
            return if preview {
                rheo_host::update::preview_ts(file)
            } else {
                rheo_host::update::optimize_ts(file)
            };
        }
        Some(rheo_reason::adapter::OptimizeKind::Python) => {
            return if preview {
                rheo_host::update::preview_py(file)
            } else {
                rheo_host::update::optimize_py(file)
            };
        }
        Some(rheo_reason::adapter::OptimizeKind::Wgsl) => {
            return optimize_wgsl(file, preview);
        }
        _ => {}
    }
    let mut folds = Vec::new();
    if preview {
        if rheo_host::update::crate_of(file).is_some() {
            match rheo_host::update::preview_dedupe_identical_file(file) {
                Ok(Some(dedupe)) => folds.push(format!(
                    "duplicate {} -> {} (write applies behind the suite)",
                    dedupe.removed.join(", "),
                    dedupe.kept
                )),
                Ok(None) => {}
                Err(reason) => eprintln!("  {}: {reason}", file.display()),
            }
        }
        let Some(key) = rheo_host::update::crate_of(file) else {
            let mut report = rheo_host::update::preview_file(file)?;
            report.folds = folds;
            return Ok(report);
        };
        if !contexts.contains_key(&key) {
            contexts.insert(
                key.clone(),
                rheo_host::update::CrateContext::build_with(
                    file,
                    test_command.map(str::to_string),
                )?,
            );
        }
        let context = contexts.get(&key).expect("just inserted");
        let mut report = rheo_host::update::preview_file_in(file, context)?;
        report.folds = folds;
        return Ok(report);
    }
    let Some(key) = rheo_host::update::crate_of(file) else {
        // A file outside a crate keeps the legacy single-file path; the
        // shared plan writer still owns every crate write.
        match rheo_host::update::collapse_scalar_writers(file) {
            Ok(Some(group)) => folds.push(format!("scalar writers {}", group.names.join(", "))),
            Ok(None) => {}
            Err(reason) => eprintln!("  {}: {reason}", file.display()),
        }
        match rheo_host::update::dedupe_identical_file(file) {
            Ok(Some(dedupe)) => folds.push(format!(
                "duplicate {} -> {}",
                dedupe.removed.join(", "),
                dedupe.kept
            )),
            Ok(None) => {}
            Err(reason) => eprintln!("  {}: {reason}", file.display()),
        }
        let mut report = rheo_host::update::optimize_file(file)?;
        report.folds = folds;
        return Ok(report);
    };
    let root = key.canonicalize().unwrap_or_else(|_| key.clone());
    if let Some(plan) = rheo_host::update::plan_collapse_scalar_writers(file)? {
        let relative = relative_to(&root, file)?;
        let applied = apply_file_updates(
            &root,
            vec![(relative, plan.before.clone(), plan.after.clone())],
            "scalar writers fold",
            "cargo test --quiet",
        )?;
        let _ = applied;
        folds.push(format!("scalar writers {}", plan.names.join(", ")));
    }
    if let Some(plan) = rheo_host::update::plan_dedupe_identical_file(file)? {
        let mut updates = Vec::new();
        for (path, before, after) in &plan.changes {
            updates.push((relative_to(&root, path)?, before.clone(), after.clone()));
        }
        let applied = apply_file_updates(&root, updates, "duplicate fold", "cargo test --quiet")?;
        let _ = applied;
        folds.push(format!(
            "duplicate {} -> {}",
            plan.report.removed.join(", "),
            plan.report.kept
        ));
    }
    if !contexts.contains_key(&key) {
        contexts.insert(
            key.clone(),
            rheo_host::update::CrateContext::build_with(file, test_command.map(str::to_string))?,
        );
    }
    let context = contexts.get(&key).expect("just inserted");
    let mut report = rheo_host::update::plan_file_in(file, context)?;
    if let Some(after) = report.proposal.clone() {
        let before =
            fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
        let relative = relative_to(&root, file)?;
        let names = report.rewritten.clone();
        let oracle_label = context.oracle_label(&names);
        let legacy = file.with_file_name(format!(
            "{}.rheo-backup",
            file.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default()
        ));
        fs::write(&legacy, &before).map_err(|error| format!("{}: {error}", legacy.display()))?;
        let applied = apply_file_updates(
            &root,
            vec![(relative, before, after)],
            "optimize rewrites",
            &oracle_label,
        )?;
        report.proposal = None;
        report.backup = Some(applied.receipt);
    }
    report.folds = folds;
    Ok(report)
}

/// One directory, one effect. `simplify` previews by default and writes only
/// with an explicit mode; `optimize` keeps the gated in-place write.
fn code_dir(dir: &Path, simplify: Option<SimplifyMode>, json: bool) -> Result<ExitCode, String> {
    let mut files = if dir.join("Cargo.toml").is_file() || !crate::crawl::members(dir).is_empty() {
        // The human crawl: the guide, then each member's entry points and src.
        crate::crawl::crawl(dir)
    } else {
        let mut flat = Vec::new();
        collect_code(dir, &mut flat)?;
        flat
    };
    if files.is_empty() {
        collect_code(dir, &mut files)?;
    }
    if files.is_empty() {
        return Err(format!(
            "{} holds no code or prose file to optimize",
            dir.display()
        ));
    }
    let verb = if simplify.is_some() {
        "simplify"
    } else {
        "optimize"
    };
    println!("{verb} {} ({} files)", dir.display(), files.len());
    let mut totals = (0usize, 0usize, 0usize, 0usize);
    let mut prose = (0usize, 0usize, 0usize, 0usize);
    let mut code_files = 0usize;
    let mut failed = 0usize;
    let mut contexts: BTreeMap<PathBuf, rheo_host::update::CrateContext> = BTreeMap::new();
    let has_rust = files
        .iter()
        .any(|file| file.extension().is_some_and(|ext| ext == "rs"))
        || dir.join("Cargo.toml").is_file();
    let dir_test = crate::policy::root_for(dir)
        .map(|root| crate::policy::Policy::load(&root))
        .transpose()?
        .flatten()
        .and_then(|policy| policy.test);
    for file in &files {
        if rheo_code::code_reader::is_prose_path(file) {
            let (claims, findings, contradictions) = prose_summary(file);
            prose.0 += 1;
            prose.1 += claims;
            prose.2 += findings;
            prose.3 += contradictions;
            continue;
        }
        code_files += 1;
        let mode = simplify.unwrap_or(SimplifyMode::Overwrite);
        match optimize_code_file(
            file,
            mode != SimplifyMode::Overwrite,
            &mut contexts,
            dir_test.as_deref(),
        ) {
            Ok(report) if mode == SimplifyMode::Overwrite => {
                totals.0 += report.rewritten.len();
                totals.1 += report.unchanged.len();
                totals.2 += report.no_test.len();
                totals.3 += report.refused.len();
                let shown = file.strip_prefix(dir).unwrap_or(file).display();
                println!(
                    "  {shown}: {} rewritten, {} unchanged, {} no test, {} refused",
                    report.rewritten.len(),
                    report.unchanged.len(),
                    report.no_test.len(),
                    report.refused.len()
                );
            }
            Ok(report) => {
                totals.0 += report.edits.len();
                totals.1 += report.unchanged.len();
                totals.2 += report.no_test.len();
                totals.3 += report.refused.len();
                print_preview(file, &report, json);
                if mode == SimplifyMode::Save {
                    save_copy(file, &report)?;
                }
            }
            Err(reason) => {
                failed += 1;
                println!("  {}: {reason}", file.display());
            }
        }
    }
    if has_rust {
        let ledger = crate::dead_cut::analyze(dir);
        println!("dead code:");
        print!("{}", crate::dead_cut::render_ledger(&ledger));
        if matches!(simplify, Some(SimplifyMode::Overwrite)) {
            match crate::dead_cut::apply(dir, &ledger) {
                Ok(outcome) => print!("{}", crate::dead_cut::render_outcome(dir, &outcome)),
                Err(error) => {
                    failed += 1;
                    println!("  dead-code cut refused: {error}");
                }
            }
        }
    }
    println!(
        "total: {} {}, {} unchanged, {} no test, {} refused, {} failed",
        totals.0,
        if matches!(simplify, Some(SimplifyMode::Preview | SimplifyMode::Save)) {
            "proposed"
        } else {
            "rewritten"
        },
        totals.1,
        totals.2,
        totals.3,
        failed
    );
    if prose.0 > 0 {
        println!(
            "prose: {} docs · {} quantities · {} findings · {} contradictions · pairs, temporal, and contrasts included",
            prose.0, prose.1, prose.2, prose.3
        );
    }
    if code_files > 0 && failed == code_files {
        return Err(format!(
            "no file under {} could be optimized",
            dir.display()
        ));
    }
    Ok(ExitCode::SUCCESS)
}

/// A read is not a re-emission: `audit` names a body the writer would refuse,
/// so a green read cannot hide a red write.
fn note_emit(file: &Path) {
    if !rheo_code::code_reader::adapter_for(file)
        .is_some_and(|adapter| adapter.has(rheo_code::code_reader::Verb::Check))
    {
        return;
    }
    // The emit probe re-emits every body; on a large file that turns a quick
    // inventory into a minute-long check. Keep the note for small files and
    // let `check` be the explicit expensive pass.
    const EMIT_NOTE_MAX_BYTES: u64 = 128 * 1024;
    if fs::metadata(file).map(|meta| meta.len()).unwrap_or(0) > EMIT_NOTE_MAX_BYTES {
        return;
    }
    let Ok(report) = rheo_host::update::check_file(file) else {
        return;
    };
    if report.not_exact.is_empty() && report.refused.is_empty() {
        return;
    }
    eprintln!(
        "{}: emit {} exact, {} not exact, {} refused (see `check`)",
        file.display(),
        report.exact.len(),
        report.not_exact.len(),
        report.refused.len()
    );
}

/// `audit --dead-code <path>`: one evidence-bearing ledger over the project.
/// The LSP reference path and the name-scan guard share one report; a missing
/// server is `Unknown`, never a dead guess.
fn dead_code_path(path: &Path) -> Result<ExitCode, String> {
    let root = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent().unwrap_or(path).to_path_buf()
    };
    let ledger = rheo_host::view::WorkspaceView::open(&root)
        .and_then(|view| view.dead_code())
        .unwrap_or_else(|_| plugin_lsp::dead_code::analyze_dead_code(&root, true, None));
    for item in &ledger.functions {
        let display = root.join(&item.file);
        println!(
            "{}:{}  candidate ({} reference(s); {})",
            display.display(),
            item.name,
            item.references,
            ledger.mode
        );
        print!("{}", item.verdict.render());
    }
    if ledger.unresolved > 0 {
        println!(
            "{} function(s) unresolved by the LSP (not called dead)",
            ledger.unresolved
        );
    }
    if ledger.guarded > 0 {
        println!(
            "{} LSP candidate(s) reached by the name scan (not called dead)",
            ledger.guarded
        );
    }
    if ledger.platform > 0 {
        println!(
            "{} cfg-gated function(s) are Unknown (platform-specific; not called dead)",
            ledger.platform
        );
    }
    println!(
        "{} functions, {} unreferenced candidate(s) ({})",
        ledger.total_functions,
        ledger.functions.len(),
        ledger.mode
    );
    Ok(ExitCode::SUCCESS)
}

/// The Rust LSP's reference verdict for one function: `Live` with the
/// reference cites, `Dead` with the zero-reference evidence, or `Unknown` with
/// the named reason the server could not answer. The server is the oracle; its
/// absence is never a dead guess. The profile is explicit: the server binary
/// is the profile's, so a missing server is a named test without an env race.
/// Test-only: the production path reads the LSP through `contract_line`.
#[cfg(test)]
fn lsp_reference_verdict_with(
    root: &Path,
    file: &Path,
    name: &str,
    profile: plugin_lsp::LanguageProfile,
) -> ReferenceVerdict {
    let mut session = match plugin_lsp::Session::open_with(root, profile) {
        Ok(session) => session,
        Err(reason) => {
            return ReferenceVerdict::unknown(
                "lsp",
                format!("{} unavailable: {reason}", profile.index_label),
            );
        }
    };
    let symbols = match session.document_symbols(file) {
        Ok(symbols) => symbols,
        Err(reason) => {
            session.shutdown();
            return ReferenceVerdict::unknown(
                "lsp",
                format!(
                    "{} document symbols unavailable: {reason}",
                    profile.index_label
                ),
            );
        }
    };
    let verdict = lsp_reference_verdict_for(&mut session, root, file, name, &symbols, profile);
    session.shutdown();
    verdict
}

/// The per-symbol reference query used by the single-target oracle test.
#[cfg(test)]
fn lsp_reference_verdict_for(
    session: &mut plugin_lsp::Session,
    root: &Path,
    file: &Path,
    name: &str,
    symbols: &[plugin_lsp::Symbol],
    profile: plugin_lsp::LanguageProfile,
) -> ReferenceVerdict {
    let (container, bare) = name
        .rsplit_once(['.', ':'])
        .map_or((None, name), |(head, tail)| (Some(head), tail));
    let Some(symbol) = symbols.iter().find(|symbol| {
        symbol.name == bare
            && container
                .map(|head| symbol.container.as_deref() == Some(head))
                .unwrap_or(true)
    }) else {
        return ReferenceVerdict::unknown(
            "lsp",
            format!(
                "{} has no symbol `{name}` in {}",
                profile.index_label,
                file.display()
            ),
        );
    };
    let position = plugin_lsp::Position {
        line: symbol.line,
        character: symbol.character,
    };
    let definition = format!("{}:{}", file.display(), symbol.line + 1);
    match session.references(file, position) {
        Ok(references) if references.is_empty() => ReferenceVerdict::dead(
            "lsp",
            definition,
            vec![format!(
                "0 references from {} (workspace {})",
                profile.index_label,
                root.display()
            )],
        ),
        Ok(references) => ReferenceVerdict::live(
            "lsp",
            references
                .iter()
                .map(|(path, line, character)| {
                    format!("{}:{}:{}", path.display(), line + 1, character + 1)
                })
                .collect(),
        ),
        Err(reason) => ReferenceVerdict::unknown(
            "lsp",
            format!(
                "{} reference query failed for `{name}`: {reason}",
                profile.index_label
            ),
        ),
    }
}

fn word_count(text: &str, needle: &str) -> usize {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .filter(|word| *word == needle)
        .count()
}

/// A3: the formatter table. A language with no installed formatter refuses
/// by name instead of pretending the file was formatted.
fn format_path(target: &str) -> Result<ExitCode, String> {
    let target = unquote(target);
    let path = Path::new(&target);
    if !path.is_file() {
        return Err(format!("format takes one existing file, not `{target}`"));
    }
    let Some(adapter) = rheo_code::code_reader::adapter_for(path) else {
        return Err(format!("{} has no code adapter", path.display()));
    };
    let Some((program, args)) = adapter.reader().and_then(|reader| reader.formatter()) else {
        return Err(format!("{} has no formatter", adapter.name));
    };
    let before = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let output = std::process::Command::new(program)
        .args(args)
        .arg(path)
        .output()
        .map_err(|error| {
            format!(
                "{program}: {error} (no {} formatter installed)",
                adapter.name
            )
        })?;
    if !output.status.success() {
        return Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let after = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    println!(
        "{}: {}",
        path.display(),
        if before == after {
            "already formatted"
        } else {
            "formatted"
        }
    );
    Ok(ExitCode::SUCCESS)
}

/// `where is <name> used|referenced [in <path>]`: a text reference search.
/// Single-file (and single-tree) verbs never use the LSP.
fn where_used_prompt(prompt: &str) -> Option<(String, PathBuf)> {
    let lower = prompt.to_lowercase();
    let rest = lower.strip_prefix("where is ")?;
    for suffix in [" used", " referenced"] {
        if let Some((name, tail)) = rest.split_once(suffix) {
            let start = "where is ".len();
            let name = prompt.get(start..start + name.len())?.trim().to_string();
            if !crate::route::is_function_name(&name) {
                return None;
            }
            let tail = tail.trim();
            let root = tail
                .strip_prefix("in ")
                .map(|path| PathBuf::from(path.trim()))
                .unwrap_or_else(|| PathBuf::from("."));
            return Some((name, root));
        }
    }
    None
}

fn where_used(name: &str, root: &Path, json: bool) -> Result<ExitCode, String> {
    let mut files = Vec::new();
    collect_code(root, &mut files)?;
    let session = rheo_host::session::ProjectSession::open(root).ok();
    let mut hits: Vec<(PathBuf, usize, String)> = Vec::new();
    for file in &files {
        // A reference is code: prose docs and logs quote the name too, and a
        // line of English is not a use of the function.
        if rheo_code::code_reader::adapter_for(file).is_none() {
            continue;
        }
        let source = session
            .as_ref()
            .and_then(|session| session.read(file).ok().flatten())
            .or_else(|| fs::read_to_string(file).ok());
        let Some(source) = source else {
            continue;
        };
        for (at, line) in source.lines().enumerate() {
            if word_count(line, name) > 0 {
                hits.push((file.clone(), at + 1, line.trim().to_string()));
            }
        }
    }
    if json {
        let rows: Vec<plugin_api::Json> = hits
            .iter()
            .map(|(file, line, text)| {
                rheo_effect::row(format!("{}:{line}", file.display()), text.clone())
            })
            .collect();
        let target = root.display().to_string();
        let envelope = rheo_effect::Envelope::rows(
            Some(target.clone()),
            rheo_effect::Basis::Explicit { target },
            rows,
        );
        crate::json_out::print_envelope(&envelope, root);
        return Ok(ExitCode::SUCCESS);
    }
    for (file, line, text) in &hits {
        println!("{}:{line}  {text}", file.display());
    }
    println!("{name}: {} line(s) in {}", hits.len(), root.display());
    Ok(ExitCode::SUCCESS)
}

/// V21.5: token-tight advisory law checks for Rust files (at most 2 lines per
/// function). Advisory only; never changes the audit verdict or exit status.
fn law_advisories(path: &Path) -> Vec<String> {
    if !path.extension().is_some_and(|ext| ext == "rs") {
        return Vec::new();
    }
    let Ok(source) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Some(language) = rheo_code::code_reader::adapter_for(path).and_then(|a| a.language) else {
        return Vec::new();
    };
    let rel = path.to_string_lossy();
    let mut names = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        if let Some(pos) = trimmed.find("fn ") {
            let rest = &trimmed[pos + 3..];
            let name: String = rest
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect();
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let mut advisories = Vec::new();
    for name in names {
        let Some(sig) = rheo_host::holon_router::parse_rust_signature(&rel, &source, &name) else {
            continue;
        };
        let Some(body) = rheo_code::code_reader::function_source(language, &source, &name) else {
            continue;
        };
        let mut lines = Vec::new();
        if matches!(
            sig.return_effect,
            rheo_host::holon_router::ReturnEffect::Fallible { .. }
        ) && !body.contains("map_err(")
            && !body.contains("Err(")
            && !body.contains('?')
        {
            lines.push(format!(
                "advisory {name}: fallible return lacks explicit error context (explicit_error_context)"
            ));
        }
        if (body.contains("std::fs::write(") || body.contains("File::create("))
            && !body.contains(".tmp")
            && !body.contains("rename(")
        {
            lines.push(format!(
                "advisory {name}: direct write lacks temp+rename atomic staging (atomic_or_revert)"
            ));
        }
        if (body.contains("loop {") || body.contains("while true")) && !body.contains("break") {
            lines.push(format!(
                "advisory {name}: unbounded loop without break (bounded_budget)"
            ));
        }
        lines.truncate(2);
        advisories.extend(lines);
    }
    advisories
}

fn audit_file(path: &Path) -> Result<ExitCode, String> {
    // A document's claims are judged by the prose law, a body's by the code
    // reader. `audit` is one verb; the file decides the reader.
    if rheo_code::code_reader::is_prose_path(path) {
        return prose_report(path);
    }
    // One report, shared with the service, so `audit`, `explain`, and
    // `summarize` on a code file cannot drift.
    print!("{}", rheo_code::code_reader::audit_report(path)?);
    for advisory in law_advisories(path) {
        println!("{advisory}");
    }
    note_emit(path);
    Ok(ExitCode::SUCCESS)
}

/// `map <path>`: one line per function, `file:name<TAB><sentence>`. The
/// sentence is the logical form and the prompt the write verb consumes, so a
/// map can be grepped and a line can be replayed.
pub(crate) fn map_path(path: &str) -> Result<ExitCode, String> {
    let root = Path::new(path);
    let mut files = Vec::new();
    if root.is_dir() {
        collect(root, &mut files);
    } else {
        let Some(adapter) = rheo_code::code_reader::adapter_for(root) else {
            return Err(format!("{} has no code adapter", root.display()));
        };
        if !adapter.has(rheo_code::code_reader::Verb::Read) {
            return Err(format!(
                "{}: no `read` pass for {}; {}",
                root.display(),
                adapter.name,
                adapter.capabilities()
            ));
        }
        files.push(root.to_path_buf());
    }
    files.sort();
    let (mut total, mut explained, mut refused) = (0usize, 0usize, 0usize);
    let mut unread = false;
    for file in &files {
        let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
            continue;
        };
        let readable = adapter
            .language
            .filter(|_| adapter.has(rheo_code::code_reader::Verb::Read));
        let Some(language) = readable else {
            eprintln!(
                "{}: no `read` pass for {}; {}",
                file.display(),
                adapter.name,
                adapter.capabilities()
            );
            unread = true;
            continue;
        };
        let Ok(source) = fs::read_to_string(file) else {
            continue;
        };
        for function in rheo_code::code_reader::audit(language, &source) {
            total += 1;
            match &function.sentence {
                Ok(sentence) => {
                    explained += 1;
                    // `map` prints the replayable sentence; `audit` prints the
                    // contract line (`outcome`).
                    println!("{}:{}\t{sentence}", file.display(), function.name);
                }
                Err(reason) => {
                    refused += 1;
                    println!("{}:{}\tREFUSED\t{reason}", file.display(), function.name);
                }
            }
        }
    }
    eprintln!("{total} functions: {explained} mapped, {refused} refused");
    Ok(if unread {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// The documented-contract line for one function, when the source states a
/// contract. One law, each adapter its own syntax: Rust doc sections, a
/// TypeScript JSDoc `@throws`, a Python docstring `Raises:`. A section that is
/// absent is not a finding; a `Refused` is `Unknown`, not a failure.
enum ContractLine {
    Holds,
    Violated(String),
    Refused(String),
}

fn contract_line(
    language: rheo_code::code_reader::Language,
    source: &str,
    name: &str,
    path: &Path,
) -> Option<ContractLine> {
    use rheo_reason::contract::Verdict;
    let verdict =
        rheo_code::code_reader::documented_contract_verdict(language, source, name, path)?;
    match verdict {
        Verdict::Satisfied => Some(ContractLine::Holds),
        Verdict::Violated {
            law,
            doc_span,
            source_span,
        } => Some(ContractLine::Violated(format!(
            "`{law}` at {source_span} (doc {doc_span})"
        ))),
        Verdict::Refused(reason) if reason.starts_with("no ") => None,
        Verdict::Refused(reason) => {
            let mut detail = reason;
            if detail.contains("value sentence") {
                let doc = rheo_code::code_reader::reader(language)
                    .doc_claim(source, name)
                    .map(|(doc, _)| doc);
                if let Ok(body) = rheo_code::code_reader::explain(language, source, name)
                    && let Some(doc) = doc
                {
                    detail.push_str(&format!("; doc `{}`; body `{}`", doc.trim(), body));
                }
            }
            Some(ContractLine::Refused(detail))
        }
    }
}

fn audit_dir(dir: &Path, explain: bool) -> Result<ExitCode, String> {
    let mut files = Vec::new();
    collect(dir, &mut files);
    files.sort();
    let (mut functions, mut explained, mut refused) = (0usize, 0usize, 0usize);
    let mut unread = false;
    for file in &files {
        let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
            continue;
        };
        let readable = adapter
            .language
            .filter(|_| adapter.has(rheo_code::code_reader::Verb::Read));
        let Some(language) = readable else {
            // A recognised source with no reader is named, never omitted: a
            // zero-function total would hide it behind a success exit.
            println!(
                "{}: no `read` pass for {}; {}",
                file.strip_prefix(dir).unwrap_or(file).display(),
                adapter.name,
                adapter.capabilities()
            );
            unread = true;
            continue;
        };
        let Ok(source) = fs::read_to_string(file) else {
            continue;
        };
        let report = rheo_code::code_reader::audit(language, &source);
        if report.is_empty() {
            continue;
        }
        let ok = report
            .iter()
            .filter(|function| function.outcome.is_ok())
            .count();
        let bad = report.len() - ok;
        functions += report.len();
        explained += ok;
        refused += bad;
        let shown = file.strip_prefix(dir).unwrap_or(file);
        println!(
            "{}: {} functions, {ok} explained, {bad} refused",
            shown.display(),
            report.len()
        );
        if language == rheo_code::code_reader::Language::Wgsl {
            print!("{}", rheo_code::code_reader::wgsl_review(&source));
            print!(
                "{}",
                rheo_code::code_reader::wgsl_footgun_review(&source, None)
            );
            print!(
                "{}",
                rheo_code::code_reader::wgsl_binding_review(file, &source)
            );
        }
        note_emit(file);
        if explain {
            for function in &report {
                match &function.outcome {
                    Ok(prose) => println!(
                        "  {:<24} line {:<6} explained: {prose}",
                        function.name, function.line
                    ),
                    Err(reason) => println!(
                        "  {:<24} line {:<6} refused: {reason}",
                        function.name, function.line
                    ),
                }
                // The contract half of the audit: a documented obligation
                // checked against the body. A directory reports `Unknown`
                // without failing; a violation fails.
                match contract_line(language, &source, &function.name, file) {
                    Some(ContractLine::Holds) => println!(
                        "  {:<24} line {:<6} contract: holds",
                        function.name, function.line
                    ),
                    Some(ContractLine::Violated(detail)) => {
                        println!(
                            "  {:<24} line {:<6} contract: violated {detail}",
                            function.name, function.line
                        );
                        unread = true;
                    }
                    Some(ContractLine::Refused(reason)) => println!(
                        "  {:<24} line {:<6} contract: refused: {reason}",
                        function.name, function.line
                    ),
                    None => {}
                }
            }
        }
    }
    // A zero is not an answer. A directory of a language without an adapter
    // must say so, not report "0 functions" and exit success: a silent
    // omission is a false answer. A recognised source that was reported
    // unread has already named itself; its total is zero but the exit fails.
    if functions == 0 && !unread {
        return Err(format!(
            "{} holds no code file with an adapter (Rust, TypeScript, Python); \
             a prose document is read with `audit <file>`",
            dir.display()
        ));
    }
    println!("total: {functions} functions, {explained} explained, {refused} refused");
    Ok(if unread {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            // One skip list: `audit` must read the files `check` reads. A
            // generated `dist` is still code the tool can read; `target` and
            // `node_modules` are artifacts and dependencies.
            if matches!(name, "target" | "node_modules" | ".git") || name.starts_with('.') {
                continue;
            }
            collect(&path, out);
        } else if rheo_code::code_reader::adapter_for(&path).is_some() {
            out.push(path);
        }
    }
}

/// Whether the request names a terminal program.
fn is_cli_request(request: &str) -> bool {
    let lower = request.to_lowercase();
    ["cli", "command line", "command-line", "terminal"]
        .iter()
        .any(|cue| lower.contains(cue))
}

/// Whether a CLI request is the line-stream counting family, not any CLI
/// phrase (`create a CLI that searches a file` is a book example request).
fn is_line_stream_cli_request(request: &str) -> bool {
    let lower = request.to_lowercase();
    is_cli_request(request)
        && lower.contains("line")
        && (lower.contains("count")
            || lower.contains("non-empty")
            || lower.contains("nonempty")
            || lower.contains("empty")
            || lower.contains("predicate"))
}

/// Parse `update|change|modify [the] function <name> in <file> to
/// <mechanism>` into its parts, on whitespace tokens (paths with spaces
/// stay with the `rheo update` subcommand form).
fn parse_update_function(prompt: &str) -> Option<(String, String, String)> {
    let trimmed = prompt.trim();
    let lower = trimmed.to_lowercase();
    let rest = [
        "update function ",
        "change function ",
        "modify function ",
        "update the function ",
        "change the function ",
        "modify the function ",
    ]
    .iter()
    .find_map(|prefix| lower.strip_prefix(prefix))?;
    let request = &trimmed[trimmed.len() - rest.len()..];
    let mut tokens = request.split_whitespace();
    let name = tokens
        .next()?
        .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    if name.is_empty() || tokens.next() != Some("in") {
        return None;
    }
    let file = tokens.next()?;
    if tokens.next() != Some("to") {
        return None;
    }
    let mechanism = tokens.collect::<Vec<_>>().join(" ");
    if mechanism.is_empty() {
        return None;
    }
    Some((name.to_string(), file.to_string(), mechanism))
}

/// The mechanism as a clause: `return …` reads as the returns-clause the
/// construct grammar owns. Wording only; the mechanism is unchanged.
fn mechanism_clause(mechanism: &str) -> String {
    match mechanism.strip_prefix("return ") {
        Some(rest) => format!("returns {rest}"),
        None => mechanism.to_string(),
    }
}

/// Apply one before/after proposal through the shared transaction spine:
/// legacy backup projection, plan write, declarative witness, receipt, undo.
pub(crate) fn apply_file_proposal_plan(
    path: &Path,
    root: &Path,
    proposal: &rheo_host::update::WriteProposal,
    label: &str,
    witness_id: &str,
    command: &str,
    prefix: &str,
) -> Result<(PathBuf, Option<rheo_host::witness::Witness>), String> {
    let (plan_root, relative) = crate::plan::location(root, path)?;
    let backup = rheo_host::update::backup_path(path);
    fs::write(&backup, &proposal.before)
        .map_err(|error| format!("{}: {error}", backup.display()))?;
    let spec = rheo_host::witness::OracleSpec::shell(
        witness_id,
        "crate",
        command,
        vec![relative.display().to_string()],
        rheo_host::witness::BaselinePolicy::NewFailuresOnly,
        rheo_host::witness::RedRequirement::NotRequired,
    );
    let applied = match crate::plan::apply_file_at_witness(
        &plan_root,
        &relative,
        Some(&proposal.before),
        &proposal.after,
        label,
        &spec.id,
        &spec,
        None,
    ) {
        Ok(applied) => applied,
        Err(refusal) if refusal.code == "oracle" => {
            return Err(format!("{prefix} reverted: {}", refusal.detail));
        }
        Err(refusal) => return Err(format!("{}: {}", refusal.code, refusal.detail)),
    };
    if let Some(witness) = &applied.witness
        && !witness.after_failures.is_empty()
    {
        println!(
            "  {} pre-existing failing test(s): {}",
            witness.after_failures.len(),
            witness.after_failures.join(", ")
        );
    }
    Ok((backup, applied.witness))
}

fn proposal_root(
    path: &Path,
    language: Option<rheo_code::code_reader::Language>,
) -> Result<PathBuf, String> {
    Ok(match language {
        Some(rheo_code::code_reader::Language::TypeScript) => {
            rheo_host::update::package_root(path)?
        }
        Some(rheo_code::code_reader::Language::Python) => {
            path.parent().unwrap_or(Path::new(".")).to_path_buf()
        }
        _ => crate::policy::root_for(path)
            .unwrap_or_else(|| path.parent().unwrap_or(Path::new(".")).to_path_buf()),
    })
}

fn proposal_runner(
    language: Option<rheo_code::code_reader::Language>,
) -> (&'static str, &'static str) {
    match language {
        Some(rheo_code::code_reader::Language::TypeScript) => {
            ("write-typescript", "node --test --test-reporter=tap")
        }
        Some(rheo_code::code_reader::Language::Python) => (
            "write-python",
            "python3 -m unittest discover -p 'test_*.py'",
        ),
        _ => ("write-rust", "cargo test --quiet"),
    }
}

fn apply_write_plan(
    path: &Path,
    name: &str,
    proposal: &rheo_host::update::WriteProposal,
    language: Option<rheo_code::code_reader::Language>,
) -> Result<PathBuf, String> {
    let root = proposal_root(path, language)?;
    let (witness_id, command) = proposal_runner(language);
    apply_file_proposal_plan(
        path,
        &root,
        proposal,
        &format!("write {name}"),
        witness_id,
        command,
        "write",
    )
    .map(|(backup, _)| backup)
}

pub(crate) fn apply_update_ts_proposal(
    path: &Path,
    proposal: &rheo_host::update::WriteProposal,
    label: &str,
    prefix: &str,
) -> Result<PathBuf, String> {
    let root = rheo_host::update::package_root(path)?;
    apply_file_proposal_plan(
        path,
        &root,
        proposal,
        label,
        "write-typescript",
        "node --test --test-reporter=tap",
        prefix,
    )
    .map(|(backup, _)| backup)
}

pub(crate) fn apply_update_py_proposal(
    path: &Path,
    proposal: &rheo_host::update::WriteProposal,
    label: &str,
    prefix: &str,
) -> Result<PathBuf, String> {
    let root = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    apply_file_proposal_plan(
        path,
        &root,
        proposal,
        label,
        "write-python",
        "python3 -m unittest discover -p 'test_*.py'",
        prefix,
    )
    .map(|(backup, _)| backup)
}

pub(crate) fn apply_update_rust_proposal(
    path: &Path,
    proposal: &rheo_host::update::WriteProposal,
    label: &str,
    fresh_test: Option<&str>,
    superseded: Option<&str>,
) -> Result<PathBuf, String> {
    let root = rheo_host::update::crate_root_for(path)?;
    let command = match (fresh_test, superseded) {
        (Some(fresh), Some(test)) => format!(
            "cargo test --quiet {fresh} && if cargo test --quiet {test} >/dev/null 2>&1; then echo 'the test `{test}` still passes; the behavior did not change' >&2; exit 1; else exit 0; fi"
        ),
        _ => "cargo test --quiet".to_string(),
    };
    apply_file_proposal_plan(
        path,
        &root,
        proposal,
        label,
        "write-rust",
        &command,
        "update",
    )
    .map(|(backup, _)| backup)
}

/// `update function <name> in <file> to <mechanism>` as an ask prompt:
/// preview by default; `--yes` applies through the same guarded
/// write/test/revert boundary as the `update` subcommand.
pub(crate) fn maybe_update_function(
    args: &[String],
    prompt: &str,
) -> Result<Option<ExitCode>, String> {
    let Some((name, file, mechanism)) = parse_update_function(prompt) else {
        return Ok(None);
    };
    let common = crate::route::parse_common(args)?;
    let yes = common.as_ref().is_some_and(|common| common.yes)
        || args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--yes" | "-y" | "--write"));
    if !yes {
        println!("plan: update function {name} in {file} to {mechanism}");
        println!("preview only; re-run with --yes to apply (guarded by the crate's tests)");
        return Ok(Some(ExitCode::from(1)));
    }
    let root = common
        .and_then(|common| common.root)
        .unwrap_or_else(|| PathBuf::from("."));
    // One prompt grammar, three guarded applies: the file's extension picks
    // the adapter, whose own update law splices and runs the project tests.
    let mechanism = mechanism_clause(&mechanism);
    let lower_file = file.to_ascii_lowercase();
    let path = root.join(&file);
    let (proposed_name, backup) = if lower_file.ends_with(".py") {
        let source =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let (start, end) = rheo_py::function_range(&source, &name)
            .ok_or_else(|| format!("no function `{name}` in the file"))?;
        let slice = &source[start..end];
        let params = slice
            .split_once('(')
            .and_then(|(_, rest)| rest.rsplit_once(')'))
            .map(|(params, _)| params.trim())
            .ok_or_else(|| format!("`{name}` has no readable parameter list"))?;
        let prompt = format!("add a function named {name}({params}) that {mechanism}");
        let update = rheo_host::update::propose_apply_update_py(&path, &prompt)?;
        let backup = apply_update_py_proposal(
            &path,
            &update.proposal,
            &format!("update {}", update.name),
            "update",
        )?;
        (update.name, backup)
    } else if [".ts", ".tsx", ".js", ".jsx", ".mjs"]
        .iter()
        .any(|ext| lower_file.ends_with(ext))
    {
        let source =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let (start, end) = rheo_ts::function_range(&source, &name)
            .ok_or_else(|| format!("no function `{name}` in the file"))?;
        let header = rheo_ts::function_header(&source[start..end])
            .ok_or_else(|| format!("`{name}` has no readable header"))?;
        let tail = header
            .split_once(&name)
            .map(|(_, tail)| tail.trim())
            .ok_or_else(|| format!("`{name}` has no readable header"))?;
        let prompt = format!("add a function named {name}{tail} that {mechanism}");
        let update = rheo_host::update::propose_apply_update_ts(&path, &prompt)?;
        let backup = apply_update_ts_proposal(
            &path,
            &update.proposal,
            &format!("update {}", update.name),
            "update",
        )?;
        (update.name, backup)
    } else {
        let mode = rheo_host::update::Mode::Refactor;
        let update = rheo_host::update::propose_update(&path, prompt, &mode)?;
        let backup = apply_update_rust_proposal(
            &path,
            &update.proposal,
            &format!("update {}", update.name),
            None,
            None,
        )?;
        (update.name, backup)
    };
    println!("updated `{proposed_name}`; backup {}", backup.display());
    if let (Ok(before), Ok(after)) = (fs::read_to_string(&backup), fs::read_to_string(&path)) {
        crate::agent::print_diff_capped(&rheo_host::docdrift::unified_diff(&path, &before, &after));
    }
    Ok(Some(ExitCode::SUCCESS))
}

/// Parse `fix drift [comment|code] <file>[:<fn>]` into its parts. A colon
/// names one function; without one the target is the whole file. No
/// direction word means undecided: previews only, never an apply.
fn parse_fix_drift(prompt: &str) -> Option<(Option<bool>, String, Option<String>)> {
    let trimmed = prompt.trim();
    let lower = trimmed.to_ascii_lowercase();
    let (direction, rest) = if let Some(rest) = lower.strip_prefix("fix drift comments ") {
        (Some(true), &trimmed[trimmed.len() - rest.len()..])
    } else if let Some(rest) = lower.strip_prefix("fix drift comment ") {
        (Some(true), &trimmed[trimmed.len() - rest.len()..])
    } else if let Some(rest) = lower.strip_prefix("fix drift codes ") {
        (Some(false), &trimmed[trimmed.len() - rest.len()..])
    } else if let Some(rest) = lower.strip_prefix("fix drift code ") {
        (Some(false), &trimmed[trimmed.len() - rest.len()..])
    } else {
        let rest = lower.strip_prefix("fix drift ")?;
        (None, &trimmed[trimmed.len() - rest.len()..])
    };
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    match rest.rsplit_once(':') {
        Some((file, name))
            if !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_') =>
        {
            Some((direction, file.trim().to_string(), Some(name.to_string())))
        }
        _ => Some((direction, rest.to_string(), None)),
    }
}

/// The follow-up tip both preview paths end with: the two exact apply
/// commands for this target.
fn print_drift_tip(file: &str, name: Option<&str>) {
    println!("tip: apply a direction with --yes:");
    match name {
        Some(name) => {
            println!("  rheo -p \"fix drift comment {file}:{name}\" --yes");
            println!("  rheo -p \"fix drift code {file}:{name}\" --yes");
        }
        None => {
            println!("  rheo -p \"fix drift comments {file}\" --yes");
            println!("  rheo -p \"fix drift code {file}\" --yes");
        }
    }
}

/// `fix drift [comment|code] <file>[:<fn>]`: repair doc/body drift, the
/// comment rewritten to the body's laws or the body rewritten to the
/// comment's sentence. A colon targets one function; without one the whole
/// file's drifted descriptors are the target. The proposed diff always
/// prints — preview and apply alike — and applying needs a direction word
/// plus `--yes`, through the same gates as every other write.
fn apply_drift_code_fix(
    path: &Path,
    fix: &rheo_host::docdrift::CodeFix,
) -> Result<PathBuf, String> {
    let root = crate::policy::root_for(path)
        .unwrap_or_else(|| path.parent().unwrap_or(Path::new(".")).to_path_buf());
    let (plan_root, relative) = crate::plan::location(&root, path)?;
    let backup = path.with_extension("rs.rheo-backup");
    fs::write(&backup, &fix.before).map_err(|error| format!("{}: {error}", backup.display()))?;
    let spec = rheo_host::witness::OracleSpec::shell(
        "drift-code-fix",
        "crate",
        "cargo test --quiet",
        vec![relative.display().to_string()],
        rheo_host::witness::BaselinePolicy::NewFailuresOnly,
        rheo_host::witness::RedRequirement::NotRequired,
    );
    crate::plan::apply_file_at_witness(
        &plan_root,
        &relative,
        Some(&fix.before),
        &fix.after,
        "drift code fix",
        &spec.id,
        &spec,
        None,
    )
    .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))?;
    Ok(backup)
}

fn apply_drift_comment_fix(
    path: &Path,
    fix: &rheo_host::docdrift::CommentFix,
    label: &str,
) -> Result<PathBuf, String> {
    let before =
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let root = crate::policy::root_for(path)
        .unwrap_or_else(|| path.parent().unwrap_or(Path::new(".")).to_path_buf());
    let (plan_root, relative) = crate::plan::location(&root, path)?;
    let backup = path.with_extension("rs.rheo-backup");
    fs::write(&backup, &before).map_err(|error| format!("{}: {error}", backup.display()))?;
    let spec = rheo_host::witness::OracleSpec::postcondition(
        relative.display().to_string(),
        rheo_host::session::content_digest(fix.after.as_bytes()),
    );
    crate::plan::apply_file_at_witness(
        &plan_root,
        &relative,
        Some(&before),
        &fix.after,
        label,
        &spec.id,
        &spec,
        Some(&[]),
    )
    .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))?;
    Ok(backup)
}

pub(crate) fn maybe_fix_drift(args: &[String], prompt: &str) -> Result<Option<ExitCode>, String> {
    let Some((direction, file, name)) = parse_fix_drift(prompt) else {
        return Ok(None);
    };
    let common = crate::route::parse_common(args)?;
    let yes = common.as_ref().is_some_and(|common| common.yes)
        || args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--yes" | "-y" | "--write"));
    let root = common
        .and_then(|common| common.root)
        .unwrap_or_else(|| PathBuf::from("."));
    let path = {
        let candidate = PathBuf::from(&file);
        if candidate.is_absolute() {
            candidate
        } else {
            root.join(candidate)
        }
    };
    // One function, direction chosen: diff always, apply with --yes.
    if let (Some(true), Some(name)) = (direction, &name) {
        let fix = rheo_host::docdrift::comment_fix(&path, name)?;
        println!("plan: fix drift comment {file}:{name}");
        print!("{}", fix.diff);
        if !yes {
            println!("preview only; re-run with --yes to apply");
            return Ok(Some(ExitCode::SUCCESS));
        }
        rheo_host::docdrift::comment_fix_holds(&path, name, &fix.after)?;
        let backup = apply_drift_comment_fix(&path, &fix, "drift comment fix")?;
        println!("comment updated on `{name}`; backup {}", backup.display());
        return Ok(Some(ExitCode::SUCCESS));
    }
    if let (Some(false), Some(name)) = (direction, &name) {
        let fix = rheo_host::docdrift::code_fix(&path, name)?;
        println!("plan: fix drift code {file}:{name}");
        print!("{}", fix.diff);
        if !yes {
            println!("preview only; re-run with --yes to apply (guarded by the crate's tests)");
            return Ok(Some(ExitCode::SUCCESS));
        }
        let backup = apply_drift_code_fix(&path, &fix)?;
        println!("updated `{name}`; backup {}", backup.display());
        return Ok(Some(ExitCode::SUCCESS));
    }
    // One function, undecided: both previews side by side, never an apply.
    if let Some(name) = &name {
        if yes {
            return Err(format!(
                "choose a direction: re-run with `fix drift comment {file}:{name}` or `fix drift code {file}:{name}` plus --yes"
            ));
        }
        println!("plan: fix drift {file}:{name}");
        match rheo_host::docdrift::suggestion_for(&path, name) {
            Some((rheo_host::docdrift::FixDirection::Comment, evidence)) => {
                println!("suggest: fix the comment ({evidence})");
            }
            Some((rheo_host::docdrift::FixDirection::Code, evidence)) => {
                println!("suggest: fix the code ({evidence})");
            }
            None => {
                println!("suggest: no evidence either way; choose by which side is authoritative")
            }
        }
        println!("--- fix the comment ---");
        match rheo_host::docdrift::comment_fix(&path, name) {
            Ok(fix) => print!("{}", fix.diff),
            Err(reason) => println!("refused: {reason}"),
        }
        println!("--- fix the code ---");
        match rheo_host::docdrift::code_fix_preview(&path, name) {
            Ok(diff) => print!("{diff}"),
            Err(reason) => println!("refused: {reason}"),
        }
        print_drift_tip(&file, Some(name));
        return Ok(Some(ExitCode::SUCCESS));
    }
    // Whole file.
    let names = rheo_host::docdrift::drifted_functions(&path)?;
    if names.is_empty() {
        println!("no drift in {file}");
        return Ok(Some(ExitCode::SUCCESS));
    }
    match direction {
        Some(true) => {
            let fix = rheo_host::docdrift::comments_fix(&path)?;
            println!(
                "plan: fix drift comments {file} ({} functions)",
                names.len()
            );
            print!("{}", fix.diff);
            if !yes {
                println!("preview only; re-run with --yes to apply");
                return Ok(Some(ExitCode::SUCCESS));
            }
            rheo_host::docdrift::comments_fix_holds(&path, &names, &fix.after)?;
            let backup = apply_drift_comment_fix(&path, &fix, "drift comments fix")?;
            println!("comments updated; backup {}", backup.display());
        }
        Some(false) => {
            let mut refused = 0usize;
            for name in &names {
                let fix = match rheo_host::docdrift::code_fix(&path, name) {
                    Ok(fix) => fix,
                    Err(reason) => {
                        println!("plan: fix drift code {file}:{name}\nrefused: {reason}");
                        refused += 1;
                        continue;
                    }
                };
                println!("plan: fix drift code {file}:{name}");
                print!("{}", fix.diff);
                if yes {
                    match apply_drift_code_fix(&path, &fix) {
                        Ok(backup) => {
                            println!("updated `{name}`; backup {}", backup.display())
                        }
                        Err(reason) => {
                            println!("refused `{name}`: {reason}");
                            refused += 1;
                        }
                    }
                }
            }
            if !yes {
                println!("preview only; re-run with --yes to apply (guarded by the crate's tests)");
            }
            return Ok(Some(if refused == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }));
        }
        None => {
            if yes {
                return Err(format!(
                    "choose a direction: re-run with `fix drift comments {file}` or `fix drift code {file}` plus --yes"
                ));
            }
            println!("plan: fix drift {file} ({} drifted functions)", names.len());
            for name in &names {
                match rheo_host::docdrift::suggestion_for(&path, name) {
                    Some((rheo_host::docdrift::FixDirection::Comment, evidence)) => {
                        println!("suggest {name}: fix the comment ({evidence})");
                    }
                    Some((rheo_host::docdrift::FixDirection::Code, evidence)) => {
                        println!("suggest {name}: fix the code ({evidence})");
                    }
                    None => println!("suggest {name}: no evidence either way"),
                }
            }
            println!("--- fix the comments ---");
            match rheo_host::docdrift::comments_fix_preview(&path) {
                Ok(diff) => print!("{diff}"),
                Err(reason) => println!("refused: {reason}"),
            }
            println!("--- fix the code (per function) ---");
            for name in names.iter().take(8) {
                match rheo_host::docdrift::code_fix_preview(&path, name) {
                    Ok(diff) => {
                        println!("{name}:");
                        print!("{diff}");
                    }
                    Err(reason) => println!("{name}: refused: {reason}"),
                }
            }
            if names.len() > 8 {
                println!("… and {} more (code previews capped at 8)", names.len() - 8);
            }
            print_drift_tip(&file, None);
        }
    }
    Ok(Some(ExitCode::SUCCESS))
}

/// `what breaks if I remove <fn> in <file>`: the counterfactual inquiry
/// (P6.4) — everyspan that names the function, labelled hypothetical.
/// Nothing is removed; the answer is citations, not a deletion.
pub(crate) fn maybe_remove_impact(
    args: &[String],
    prompt: &str,
) -> Result<Option<ExitCode>, String> {
    let trimmed = prompt.trim();
    let lower = trimmed.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("what breaks if i remove ") else {
        return Ok(None);
    };
    let rest = &trimmed[trimmed.len() - rest.len()..];
    let Some((name_part, file_part)) = rest.rsplit_once(" in ") else {
        return Ok(None);
    };
    let name = name_part.trim().trim_matches('`');
    let file = file_part.trim();
    if name.is_empty()
        || file.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Ok(None);
    }
    let common = crate::route::parse_common(args)?;
    let root = common
        .and_then(|common| common.root)
        .unwrap_or_else(|| PathBuf::from("."));
    let path = {
        let candidate = PathBuf::from(file);
        if candidate.is_absolute() {
            candidate
        } else {
            root.join(candidate)
        }
    };
    let citations = rheo_host::docdrift::removal_impact(&path, name)?;
    println!("if `{name}` in {file} were removed (hypothetical — nothing is removed):");
    if citations.is_empty() {
        println!("  no citations: no doc, caller, or test in the crate names it");
    }
    for citation in &citations {
        println!(
            "  {}: {} — {}",
            citation.kind, citation.cite, citation.detail
        );
    }
    println!(
        "{} citation{} total",
        citations.len(),
        if citations.len() == 1 { "" } else { "s" }
    );
    Ok(Some(ExitCode::SUCCESS))
}

/// Record a program plan/build query in the model ledger when one exists,
/// using the plan's own participation receipt rather than re-deriving a
/// prompt-only demand.
fn record_program_query(
    request: &str,
    participation: &rheo_reason::form_spec::FormParticipation,
    refusal: Option<&str>,
) {
    let Ok(dir) = rheo_host::model::model_dir(None) else {
        return;
    };
    if !rheo_host::ledger::ledger_path(&dir).exists() {
        return;
    }
    let _ = rheo_host::ledger::record_query_participation(
        &dir,
        &rheo_host::privacy::query_key_for(request),
        participation,
        refusal.map(str::to_string),
    );
}

fn record_build_outcome(
    request: &str,
    program: &rheo_code::assemble::GeneratedProgram,
    dir: &std::path::Path,
    status: &str,
    witness: &str,
) {
    let connectors: Vec<String> = program
        .derived
        .iter()
        .filter_map(|item| item.strip_prefix("order_contract:").map(str::to_string))
        .collect();
    let artifacts: Vec<String> = program
        .files
        .iter()
        .map(|(path, _)| format!("file:{}:{}", dir.display(), path))
        .collect();
    let mut draft = rheo_host::outcome::OutcomeDraft::new("generate", request, status, witness)
        .with_participation(&program.participation)
        .with_connectors(connectors)
        .with_artifacts(artifacts);
    let targets = program.causal_targets();
    if status != "verified" && !targets.is_empty() {
        draft = draft.with_revision_targets(targets);
    }
    let model_dir = rheo_host::model::model_dir(None).ok();
    let _ = rheo_host::outcome::record_outcome(model_dir.as_deref(), draft);
}

/// Files whose emitted source changed. An unchanged retry is not a retry.
fn changed_program_files(
    before: &[(String, String)],
    after: &[(String, String)],
) -> Vec<(String, String)> {
    let before: std::collections::BTreeMap<&str, &str> = before
        .iter()
        .map(|(path, source)| (path.as_str(), source.as_str()))
        .collect();
    after
        .iter()
        .filter(|(path, source)| before.get(path.as_str()).copied() != Some(source.as_str()))
        .cloned()
        .collect()
}

fn record_program_refusal(request: &str, refusal: &str) {
    let Ok(dir) = rheo_host::model::model_dir(None) else {
        return;
    };
    if !rheo_host::ledger::ledger_path(&dir).exists() {
        return;
    }
    let learned = crate::library::learned_context();
    let catalog = rheo_reason::form_spec::FormCatalog::from_context(&learned);
    let participation = catalog.participation_from_prompt(request);
    let _ = rheo_host::ledger::record_query_participation(
        &dir,
        &format!("query:{}", request.trim()),
        &participation,
        Some(refusal.to_string()),
    );
}

fn movement_json(program: &rheo_code::assemble::GeneratedProgram) -> serde_json::Value {
    serde_json::json!({
        "participation": program.participation.to_json(),
        "active_information": program.active_information.as_ref().map(|graph| graph.to_json()),
        "mirror_report": program.mirror_report.as_ref().map(|mirror| mirror.to_json()),
    })
}

fn print_build_json(program: &rheo_code::assemble::GeneratedProgram, dir: &std::path::Path) {
    let mut value = movement_json(program);
    if let Some(object) = value.as_object_mut() {
        object.insert("status".to_string(), serde_json::json!("ok"));
        object.insert(
            "built".to_string(),
            serde_json::json!(dir.display().to_string()),
        );
        object.insert("derived".to_string(), serde_json::json!(program.derived));
        object.insert(
            "templated".to_string(),
            serde_json::json!(program.templated),
        );
        object.insert(
            "files".to_string(),
            serde_json::json!(
                program
                    .files
                    .iter()
                    .map(|(path, _)| path.clone())
                    .collect::<Vec<_>>()
            ),
        );
    }
    if let Ok(text) = serde_json::to_string_pretty(&value) {
        println!("{text}");
    }
}

fn build_say(json: bool, message: &str) {
    if json {
        eprintln!("{message}");
    } else {
        println!("{message}");
    }
}

/// `build <feature sentence> into <dir>`: assemble the plan, write the files,
/// then verify with the target crate's tests and its demo.
pub(crate) fn maybe_build(
    prompt: &str,
    root: Option<&std::path::Path>,
    json: bool,
) -> Result<Option<ExitCode>, String> {
    // A literal named-file action owns its payload; code words inside the
    // payload (`cli`, `for`, `match`) must not select a program build.
    if plugin_bash::writes_named_file(prompt) {
        return Ok(None);
    }
    let trimmed = prompt.trim();
    let lower = trimmed.to_lowercase();
    if let Some(rest) = lower.strip_prefix("build ") {
        let Some((_, dir)) = rest.rsplit_once(" into ") else {
            return Ok(None);
        };
        // The request keeps its case; the cue matched the lowercased copy.
        let (request, _) = trimmed["build ".len()..]
            .rsplit_once(" into ")
            .ok_or("a build needs `build <sentence> into <dir>`")?;
        let dir = std::path::Path::new(dir.trim());
        if dir.as_os_str().is_empty() {
            return Err(
                "a build needs a target directory: `build <sentence> into <dir>`".to_string(),
            );
        }
        return build_into(request, dir, json).map(Some);
    }
    // `create/make <sentence>` assembles into the current directory when
    // the sentence selects a program family; anything else falls through
    // to the construct grammar (functions, pages, lists).
    let create_rest = ["create ", "make "]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix));
    if let Some(rest) = create_rest {
        let request = trimmed[trimmed.len() - rest.len()..].trim();
        let claimable = rheo_reason::program_plan::plan_program(request).is_ok()
            || is_line_stream_cli_request(request)
            || rheo_code::assemble::is_marks_ts(request)
            || rheo_code::assemble::is_connect(request)
            || rheo_code::assemble::is_marks(request)
            || rheo_code::assemble::is_counting(request)
            || rheo_code::assemble::is_task_list(request)
            || rheo_code::assemble::is_word_count(request)
            || rheo_code::assemble::is_neighbour_count(request)
            || rheo_code::assemble::is_http(request)
            || rheo_code::assemble::is_retry(request);
        if !claimable {
            return Ok(None);
        }
        let dir = root.unwrap_or_else(|| std::path::Path::new("."));
        if dir.join("Cargo.toml").exists() {
            return Err(format!(
                "refused: `{}` already holds a crate; build into a fresh directory: `build <sentence> into <dir>`",
                dir.display()
            ));
        }
        return build_into(request, dir, json).map(Some);
    }
    Ok(None)
}

/// Strip a leading `build`/`create`/`make` verb and optional trailing
/// ` into <dir>` clause so `generate` and `ask` share one build parser.
pub(crate) fn strip_build_request(prompt: &str) -> Option<&str> {
    let trimmed = prompt.trim();
    let lower = trimmed.to_lowercase();
    for prefix in ["build ", "create ", "make "] {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim();
            let rest = match rest.to_lowercase().rsplit_once(" into ") {
                Some((head_len_str, _)) => rest[..head_len_str.len()].trim(),
                None => rest,
            };
            return (!rest.is_empty()).then_some(rest);
        }
    }
    None
}

/// Select and assemble the deterministic program family for one request.
pub(crate) fn assemble_request_program(
    request: &str,
) -> Result<(rheo_code::assemble::GeneratedProgram, bool), String> {
    if let Some(reason) = rheo_code::fidelity::request_gap(request) {
        return Err(reason);
    }
    let typescript = rheo_code::assemble::is_marks_ts(request);
    let learned = crate::library::learned_context();
    let program = if typescript {
        rheo_code::assemble::assemble_marks_ts(request)?
    } else if rheo_code::assemble::is_http(request) {
        rheo_code::assemble::assemble_http_with_learned(request, &learned)?
    } else if rheo_code::assemble::is_connect(request) || rheo_code::assemble::is_marks(request) {
        rheo_code::assemble::assemble_board_with_learned(request, &learned)?
    } else if rheo_code::assemble::is_counting(request) {
        rheo_code::assemble::assemble_counts_with_learned(request, &learned)?
    } else if rheo_code::assemble::is_task_list(request) {
        rheo_code::assemble::assemble_task_list_with_learned(request, &learned)?
    } else if rheo_code::assemble::is_word_count(request) {
        rheo_code::assemble::assemble_word_count_with_learned(request, &learned)?
    } else if rheo_code::assemble::is_neighbour_count(request) {
        rheo_code::assemble::assemble_neighbour_count_with_learned(request, &learned)?
    } else if rheo_code::assemble::is_retry(request) {
        rheo_code::assemble::assemble_retry_with_learned(request, &learned)?
    } else {
        match rheo_reason::program_plan::plan_program_with_learned(request, &learned) {
            Ok(plan) => {
                let catalog = rheo_reason::form_spec::FormCatalog::from_context(&learned);
                let application = rheo_reason::order_plan::apply_active_order(&plan, &catalog)?;
                let mut program = rheo_code::assemble::assemble(&application.plan, request)?;
                for applied in &application.applied {
                    program
                        .derived
                        .push(format!("order_contract:{}", applied.connector));
                }
                program
            }
            // A request that names a terminal program, in the words a person
            // uses ("command line", "CLI"), is a line-stream program, not a
            // grid. The cue is about how the request speaks, not one word.
            Err(reason) if reason.contains("grid") && is_line_stream_cli_request(request) => {
                rheo_code::assemble::assemble_lines_with_learned(request, &learned)?
            }
            Err(reason) => return Err(reason),
        }
    };
    if let Some(reason) = rheo_code::fidelity::program_gap(None, &program, "request") {
        return Err(reason);
    }
    Ok((program, typescript))
}

/// Assemble one sentence into a program under `dir`, then verify it with
/// the target's own tests and demo. Shared by `build … into <dir>` and
/// the `create/make …` form (current directory).
fn build_into(request: &str, dir: &std::path::Path, json: bool) -> Result<ExitCode, String> {
    // The sentence selects the family. A ranked frequency is its own
    // mechanism; a sentence with no grid may still be a line-stream CLI;
    // anything else refuses.
    let (mut program, typescript) = match assemble_request_program(request) {
        Ok(program) => program,
        Err(reason) => {
            record_program_refusal(request, "build_refused");
            return Err(reason);
        }
    };
    record_program_query(request, &program.participation, None);
    let plan_name = "cli";
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    for (path, source) in &program.files {
        let target = dir.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        std::fs::write(&target, source)
            .map_err(|error| format!("{}: {error}", target.display()))?;
    }
    build_say(
        json,
        &format!(
            "built `{}` into {}: {} derived, {} templated",
            plan_name,
            dir.display(),
            program.derived.len(),
            program.templated.len()
        ),
    );
    for name in &program.derived {
        build_say(json, &format!("  derived   {name}"));
    }
    for name in &program.templated {
        build_say(json, &format!("  template  {name}"));
    }
    if let Some(test_plan) = &program.test_plan {
        for citation in &test_plan.acceptance {
            let label = citation.file.display().to_string();
            if let Some(form) = label
                .strip_prefix("<learned-form:")
                .and_then(|form| form.strip_suffix('>'))
            {
                build_say(json, &format!("  learned   {form}: {}", citation.sentence));
            }
        }
    }
    // The program is accepted only if its own tests pass and the demo runs.
    // A real compiler/test failure is an outcome in the same movement: its
    // causal learned forms/connectors retract and a changed re-enfold retries.
    let max_iterations = std::env::var("RHEO_TEST_ITERATIONS")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(3)
        .clamp(1, 3);
    let mut test_iteration = 1u32;
    let test = loop {
        let test = if typescript {
            std::process::Command::new("node")
                .arg("--test")
                .current_dir(dir)
                .output()
                .map_err(|error| format!("node --test: {error}"))?
        } else {
            std::process::Command::new("cargo")
                .arg("test")
                .arg("--quiet")
                .current_dir(dir)
                .output()
                .map_err(|error| format!("cargo test: {error}"))?
        };
        if test.status.success() {
            break test;
        }
        let witness = format!(
            "build_test:{}:{}",
            test.status.code().unwrap_or(-1),
            rheo_host::learn::short_digest(&format!(
                "{}{}",
                String::from_utf8_lossy(&test.stdout),
                String::from_utf8_lossy(&test.stderr)
            ))
        );
        record_build_outcome(request, &program, dir, "restored", &witness);
        let targets = program.causal_targets();
        if test_iteration >= max_iterations {
            return Err(format!(
                "the generated program does not pass its tests:\n{}\nretracted causal target(s) {targets:?}; retry bound reached",
                String::from_utf8_lossy(&test.stderr)
            ));
        }
        let revised = match assemble_request_program(request) {
            Ok((revised, _)) => revised,
            Err(reason) => {
                return Err(format!(
                    "the generated program does not pass its tests:\n{}\nrecompiled plan refused after retracting causal target(s) {targets:?}: {reason}",
                    String::from_utf8_lossy(&test.stderr)
                ));
            }
        };
        let changes = changed_program_files(&program.files, &revised.files);
        if changes.is_empty() {
            let note = if targets.is_empty() {
                "no causal revision target was retracted; no alternative realization changed the program"
                    .to_string()
            } else {
                format!(
                    "recompiled plan unchanged; no alternative realization after retracting causal target(s) {targets:?}"
                )
            };
            return Err(format!(
                "the generated program does not pass its tests:\n{}\n{note}",
                String::from_utf8_lossy(&test.stderr)
            ));
        }
        for (path, source) in &changes {
            let target = dir.join(path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            std::fs::write(&target, source)
                .map_err(|error| format!("{}: {error}", target.display()))?;
        }
        build_say(
            json,
            &format!(
                "revision after failed test pass: causal target(s) {targets:?} retracted; rewrote {} file(s)",
                changes.len()
            ),
        );
        program = revised;
        test_iteration += 1;
    };
    let passed = String::from_utf8_lossy(&test.stdout)
        .lines()
        .filter(|line| line.contains("test result"))
        .map(str::to_string)
        .collect::<Vec<_>>()
        .join("; ");
    build_say(json, &passed);
    if program.test_plan.is_some() {
        let runner = rheo_host::test_runner::TestRunner::new(dir);
        let mut last_report = None;
        let mut last_path = None;
        let mut iterations = 0u32;
        let mut failed_note: Option<String> = None;
        for iteration in 1..=max_iterations {
            let Some(test_plan) = program.test_plan.as_ref() else {
                break;
            };
            let report = runner.run(test_plan)?;
            let report_path = runner.write_report(&report)?;
            iterations = iteration;
            if report.status() == rheo_code::test_plan::CaseStatus::Matched
                || iteration == max_iterations
            {
                last_report = Some(report);
                last_path = Some(report_path);
                break;
            }
            // A failed pass is an outcome in the model ledger. Causal targets
            // retract before recompiling; an unchanged plan is not retried.
            record_build_outcome(
                request,
                &program,
                dir,
                "restored",
                &format!("test_report:{}", report.stable_digest()),
            );
            let targets = program.causal_targets();
            let revised = match assemble_request_program(request) {
                Ok((revised, _)) => revised,
                Err(reason) => {
                    failed_note = Some(format!(
                        "recompiled plan refused after retracting causal target(s) {targets:?}: {reason}"
                    ));
                    last_report = Some(report);
                    last_path = Some(report_path);
                    break;
                }
            };
            let changes = changed_program_files(&program.files, &revised.files);
            if changes.is_empty() {
                failed_note = Some(format!(
                    "recompiled plan unchanged; no alternative realization after retracting causal target(s) {targets:?}"
                ));
                last_report = Some(report);
                last_path = Some(report_path);
                break;
            }
            for (path, source) in &changes {
                let target = dir.join(path);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|error| format!("{}: {error}", parent.display()))?;
                }
                std::fs::write(&target, source)
                    .map_err(|error| format!("{}: {error}", target.display()))?;
            }
            build_say(
                json,
                &format!(
                    "revision after failed pass: causal target(s) {targets:?} retracted; rewrote {} file(s)",
                    changes.len()
                ),
            );
            program = revised;
        }
        let report = last_report.ok_or_else(|| "test plan produced no report".to_string())?;
        let report_path =
            last_path.ok_or_else(|| "test plan produced no report path".to_string())?;
        if json {
            eprintln!("{}", report.render_text());
            eprintln!("iterations: {iterations}/{max_iterations}");
            eprintln!("test report: {}", report_path.display());
        } else {
            print!("{}", report.render_text());
            println!("iterations: {iterations}/{max_iterations}");
            println!("test report: {}", report_path.display());
        }
        if report.status() != rheo_code::test_plan::CaseStatus::Matched {
            record_build_outcome(
                request,
                &program,
                dir,
                "restored",
                &format!("test_report:{}", report.stable_digest()),
            );
            let note = failed_note.unwrap_or_else(|| {
                format!(
                    "retracted causal target(s) {:?}; no alternative realization remained",
                    program.causal_targets()
                )
            });
            return Err(format!(
                "the generated program did not match its test plan:\n{}\n{note}",
                report.render_text()
            ));
        }
        record_build_outcome(
            request,
            &program,
            dir,
            "verified",
            &format!("test_report:{}", report.stable_digest()),
        );
        if json {
            print_build_json(&program, dir);
        }
        return Ok(ExitCode::SUCCESS);
    }
    // A TypeScript crate is a library: its node tests are the demonstration.
    if typescript {
        build_say(json, "node --test: ok");
        record_build_outcome(request, &program, dir, "verified", "build:node_test_ok");
        if json {
            print_build_json(&program, dir);
        }
        return Ok(ExitCode::SUCCESS);
    }
    // A CLI reads its sample from stdin; a game renders demo frames.
    let is_cli = request.to_lowercase().contains("cli");
    let mut command = std::process::Command::new("cargo");
    command.arg("run").arg("--quiet").current_dir(dir);
    if is_cli {
        command
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|error| format!("cargo run: {error}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(b"a\n\nb\n");
        }
        let demo = child
            .wait_with_output()
            .map_err(|error| format!("cargo run: {error}"))?;
        if !demo.status.success() {
            let witness = format!(
                "build_demo:{}:{}",
                demo.status.code().unwrap_or(-1),
                rheo_host::learn::short_digest(&String::from_utf8_lossy(&demo.stderr))
            );
            record_build_outcome(request, &program, dir, "restored", &witness);
            return Err(format!(
                "the generated program does not run:\n{}\nretracted causal target(s) {:?}",
                String::from_utf8_lossy(&demo.stderr),
                program.causal_targets()
            ));
        }
        build_say(
            json,
            &format!("cli: {}", String::from_utf8_lossy(&demo.stdout).trim()),
        );
        record_build_outcome(request, &program, dir, "verified", "build:cli_demo_ok");
        if json {
            print_build_json(&program, dir);
        }
        return Ok(ExitCode::SUCCESS);
    }
    let demo = command
        .env("RHEO_DEMO", "1")
        .output()
        .map_err(|error| format!("cargo run: {error}"))?;
    if !demo.status.success() {
        let witness = format!(
            "build_demo:{}:{}",
            demo.status.code().unwrap_or(-1),
            rheo_host::learn::short_digest(&String::from_utf8_lossy(&demo.stderr))
        );
        record_build_outcome(request, &program, dir, "restored", &witness);
        return Err(format!(
            "the generated program does not run in demo mode:\n{}\nretracted causal target(s) {:?}",
            String::from_utf8_lossy(&demo.stderr),
            program.causal_targets()
        ));
    }
    let last = String::from_utf8_lossy(&demo.stdout)
        .lines()
        .rev()
        .find(|line| line.starts_with("demo:"))
        .unwrap_or("demo ran")
        .to_string();
    build_say(json, &last);
    record_build_outcome(request, &program, dir, "verified", "build:demo_ok");
    if json {
        print_build_json(&program, dir);
    }
    Ok(ExitCode::SUCCESS)
}

/// `plan <feature sentence>`: a program plan whose components are selected by
/// effect signature. A feature sentence without a grid is not a plan prompt.
pub(crate) fn maybe_program_plan(prompt: &str, json: bool) -> Result<Option<ExitCode>, String> {
    let lower = prompt.trim().to_lowercase();
    let Some(rest) = lower.strip_prefix("plan ") else {
        return Ok(None);
    };
    // `plan` is the grid-program verb. A request without a grid is a general
    // code plan the engine cannot state yet, not a document question: name
    // that boundary and the verbs that do reach a body, instead of a dead end.
    if !rheo_reason::program_plan::has_grid(rest) {
        return Err(
            "`plan` states a grid program (e.g. `plan a 30x15 snake`). A general \
             feature request has no plan law yet: `write <path>:<fn> from \
             \"<sentence>\"` replaces an existing body from the clause grammar, \
             and `audit`/`explain` read what exists"
                .to_string(),
        );
    }
    let plan = match rheo_host::model::model_dir(None) {
        Ok(dir) => match rheo_host::form_model::load_snapshot(Some(&dir)) {
            Ok(snapshot)
                if snapshot
                    .learning_ledger
                    .as_ref()
                    .is_some_and(|ledger| !ledger.feedback_removed().is_empty()) =>
            {
                snapshot.plan_program(rest)?
            }
            _ => rheo_reason::program_plan::plan_program(rest)?,
        },
        Err(_) => rheo_reason::program_plan::plan_program(rest)?,
    };
    record_program_query(rest, &plan.participation, None);
    let (derived, templates, missing) = plan.summary();
    if json {
        let value = serde_json::json!({
            "status": "ok",
            "plan": {
                "name": plan.name,
                "surface": plan.surface.label(),
                "derived": derived,
                "templates": templates,
                "missing": missing,
                "components": plan.components.iter().map(|component| serde_json::json!({
                    "kind": component.kind.label(),
                    "realization": component.realization.label(),
                    "obligation": component.obligation,
                    "params": component.params,
                    "support": component.support,
                })).collect::<Vec<_>>(),
                "fingerprint": rheo_reason::program_plan::plan_fingerprint(&plan),
            },
            "participation": plan.participation.to_json(),
            "active_information": plan.active_information().ok().map(|graph| graph.to_json()),
            "mirror_report": plan.mirror_report().to_json(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
        );
        return Ok(Some(ExitCode::SUCCESS));
    }
    println!(
        "plan `{}`: {derived} derived, {templates} template, {missing} missing",
        plan.name
    );
    for component in &plan.components {
        println!(
            "  {:<10} {:<50} {}",
            component.kind.label(),
            component.realization.label(),
            component.obligation
        );
    }
    Ok(Some(ExitCode::SUCCESS))
}

/// File-scope prompts in the one question surface:
/// `audit|review|code review <path>` (the inventory) and
/// `optimize <path>` (the canonical rewrite pass).
/// The local project is the current directory when it holds a manifest or a
/// code file; a naked `simplify` means `simplify ./` only there.
fn local_project() -> Option<String> {
    let here = Path::new(".");
    let manifest = [
        "Cargo.toml",
        "package.json",
        "pyproject.toml",
        "go.mod",
        "Makefile",
    ]
    .iter()
    .any(|name| here.join(name).is_file());
    let code = std::fs::read_dir(here).ok().is_some_and(|entries| {
        entries.flatten().any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ext| matches!(ext.to_str(), Some("rs" | "ts" | "tsx" | "py")))
        })
    });
    (manifest || code).then(|| ".".to_string())
}

/// A question that points at its source ("this file", "the shader") rather than
/// naming a second target. A concrete name is left to the verb's own parser.
fn deictic_object(text: &str) -> bool {
    // The object is the first clause: "Audit this WGSL file. Focus on X."
    // still points at the source, not at a path named "this WGSL file".
    let head = text
        .split(['.', ';', ','])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if head.is_empty() {
        return true;
    }
    let first = head.split_whitespace().next().unwrap_or("");
    matches!(first, "this" | "the" | "it" | "its") || first.ends_with("'s")
}

/// A prose object that names a function is a focus request, not a whole-file
/// audit: "Review the sphere metal path in shade_hit" is about `shade_hit`.
fn mentions_function(text: &str, names: &[String]) -> bool {
    text.split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .any(|token| names.iter().any(|name| name == token))
}

/// Resolve a target from the cwd first, then under `--root`. The error is the
/// cwd error, so a genuinely missing path still names the path.
fn resolve_target_in(root: Option<&std::path::Path>, text: &str) -> Result<Target, String> {
    match resolve_target(text) {
        Ok(target) => Ok(target),
        Err(reason) => {
            let Some(root) = root else {
                return Err(reason);
            };
            let path = root.join(text);
            if path.exists() {
                resolve_target(&path.to_string_lossy())
            } else {
                Err(reason)
            }
        }
    }
}

pub(crate) fn maybe_file_prompt(args: &[String]) -> Result<Option<ExitCode>, String> {
    let json = args.iter().any(|arg| arg == "--json");
    // Flags the common parser did not consume. A code route reads only its
    // own (`--explain`, `--dead-code`, `--docstring`, `--code`, `--prose`);
    // any other leftover is a typo, not a pass-through.
    let common = crate::route::parse_common(args)?;
    let root = common.as_ref().and_then(|common| common.root.clone());
    let source = common
        .as_ref()
        .and_then(|common| common.positionals.first().cloned());
    let rest = common
        .as_ref()
        .map(|common| common.rest.clone())
        .unwrap_or_default();
    // A literal named-file action is the shell planner's, including the
    // `write a file named ...` alias that would otherwise hit the code
    // `write <path>:<fn>` verb below.
    if let Some(common) = &common
        && plugin_bash::writes_named_file(&common.prompt)
    {
        return Ok(None);
    }
    // `--write` / `--yes` before the prompt means apply, not preview.
    let write = args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--write" | "--yes" | "-y"));
    // A source positional plus a code verb ("Audit this file.") is a request
    // about the source. A named path after the verb still wins.
    if let Some(source) = &source
        && (rheo_code::code_reader::is_code_path(std::path::Path::new(source))
            || rheo_code::code_reader::is_prose_path(std::path::Path::new(source)))
    {
        for arg in args {
            if arg == source {
                continue;
            }
            let trimmed = arg.trim();
            let lower = trimmed.to_lowercase();
            for (verb, explain) in [
                ("code review ", false),
                ("audit ", false),
                ("review ", false),
                ("explain ", true),
                ("describe ", true),
                ("summarize ", true),
                ("summarise ", true),
                ("map ", true),
            ] {
                if !lower.starts_with(verb) {
                    continue;
                }
                let object = trimmed[verb.len()..].trim();
                if resolve_target(object).is_err() && deictic_object(object) {
                    if verb == "map " {
                        if rheo_code::code_reader::is_code_path(std::path::Path::new(source)) {
                            return Ok(Some(map_path(source)?));
                        }
                        continue;
                    }
                    if verb == "review "
                        && rheo_code::code_reader::is_code_path(std::path::Path::new(source))
                        && let Ok(text) = fs::read_to_string(source)
                    {
                        let language =
                            rheo_code::code_reader::language_of(std::path::Path::new(source));
                        let names = rheo_code::code_reader::function_names(language, &text);
                        if mentions_function(object, &names) {
                            // A prose review that names a function is the code
                            // focus packet's; an explicit `audit` stays a
                            // whole-file audit.
                            continue;
                        }
                    }
                    return Ok(Some(audit_path(source, explain)?));
                }
            }
        }
    }
    for arg in args {
        let trimmed = arg.trim();
        // A2: a code path with a prose question is ambiguous; the parser never
        // guesses which surface owns it. One clarifying command, not a branch.
        if let Ok(routed) = crate::route::targets(trimmed, &|path| {
            std::fs::metadata(path).ok().map(|meta| meta.is_file())
        }) && routed.ambiguous
        {
            return Err(format!(
                "`{trimmed}` names a code target ({}) and a prose question (`{}`); \
                 pass `--code` or `--prose`",
                routed.form, routed.question
            ));
        }
        let lower = trimmed.to_lowercase();
        // A naked transformation verb is the local project: `ask "simplify"`
        // means `ask "simplify ./"` when the working directory is a code
        // project. A service passes its attached files instead.
        if matches!(
            lower.trim(),
            "simplify" | "optimize" | "optimise" | "improve" | "reduce" | "tidy" | "clean up"
        ) && let Some(project) = local_project()
        {
            let mode = if write {
                SimplifyMode::Overwrite
            } else {
                SimplifyMode::Preview
            };
            return Ok(Some(simplify_target(&project, mode, json)?));
        }
        // A3: one formatter per language, no LSP; absent is a named refusal.
        if lower.starts_with("format ") {
            let target = trimmed["format ".len()..].trim();
            if !target.is_empty() {
                return Ok(Some(format_path(target)?));
            }
        }
        // A3: a text reference search, never an LSP query. The name is read
        // from the prompt, the root from an optional `in <path>`.
        if let Some((name, root)) = where_used_prompt(trimmed) {
            return Ok(Some(where_used(&name, &root, json)?));
        }
        // `review <doc> against <code>`: the document's claims meet the code's
        // declarations. Both paths must exist, so the ordinary `review <path>`
        // audit is not stolen.
        if let Some(rest) = trimmed.strip_prefix("review ")
            && let Some((doc, code)) = rest.split_once(" against ")
        {
            let doc = unquote(doc);
            let code = unquote(code);
            if Path::new(&doc).is_file() && Path::new(&code).is_file() {
                return Ok(Some(review_against(&doc, &code)?));
            }
        }
        if lower.starts_with("write ") {
            let rest = &trimmed["write ".len()..];
            // `write <path>:<fn>` re-emits from the function's own sentence;
            // `... from <sentence>` writes a new one.
            let (target, sentence) = match rest.split_once(" from ") {
                Some((target, sentence)) => (target, Some(sentence)),
                None => (rest, None),
            };
            let Some((path, name)) = target
                .match_indices(':')
                .map(|(at, _)| (&target[..at], &target[at + 1..]))
                .find(|(path, _)| Path::new(path.trim()).is_file())
            else {
                // A natural authoring sentence (`write a hello world program
                // in Rust`) is not a malformed `write <path>:<fn>` verb; let
                // the construction/router boundary answer it by name.
                if sentence.is_none() && !target.contains(':') && !target.contains('/') {
                    return Ok(None);
                }
                return Err("a write needs `write <path>:<fn>`".to_string());
            };
            let sentence =
                sentence.map(|sentence| sentence.trim().trim_matches(['"', '\'']).trim());
            // The verb is one; the adapter is chosen by the file. A
            // TypeScript write uses the same sentence law, with the package's
            // own `node --test` in place of `cargo test`.
            let path = std::path::Path::new(path.trim());
            // One language decision for every verb: the reader registry maps
            // an extension to an adapter and declares the write verb. A
            // reading-only adapter is refused, not handed to the Rust writer.
            let Some(adapter) = rheo_code::code_reader::adapter_for(path) else {
                return Err(format!("{} has no code adapter", path.display()));
            };
            if !adapter.has(rheo_code::code_reader::Verb::Synthesize) {
                return Err(format!(
                    "`write` has no {} pass yet; {}",
                    adapter.name,
                    adapter.capabilities()
                ));
            }
            // `explain` prints `find<'a>`; the writer resolves the same name.
            let name = bare_function_name(name.trim());
            let proposal = match adapter.language {
                Some(rheo_code::code_reader::Language::TypeScript) => {
                    rheo_host::update::propose_ts_write(path, &name, sentence)?
                }
                Some(rheo_code::code_reader::Language::Python) => {
                    rheo_host::update::propose_py_write(path, &name, sentence)?
                }
                _ => rheo_host::update::propose_rust_write(path, &name, sentence, true)?,
            };
            let backup = apply_write_plan(path, &name, &proposal, adapter.language)?;
            println!("wrote {name}; backup {}", backup.display());
            return Ok(Some(ExitCode::SUCCESS));
        }
        if lower.starts_with("rebuild ") {
            println!("note: `rebuild` is now `check <path>:<fn>`");
            let spec = trimmed["rebuild ".len()..].trim();
            let (path, name) = spec
                .rsplit_once(':')
                .ok_or("a rebuild needs `rebuild <path>:<fn>`")?;
            return Ok(Some(rebuild(
                Path::new(path.trim()),
                &bare_function_name(name.trim()),
            )?));
        }
        if lower.starts_with("fill ") {
            let rest = &trimmed["fill ".len()..];
            let (path, clauses) = rest
                .split_once(" with ")
                .ok_or("a fill needs `fill <path> with <name>: <sentence> | …`")?;
            let clauses: Vec<(String, String)> = clauses
                .split(" | ")
                .filter_map(|clause| {
                    clause.split_once(':').map(|(name, mechanism)| {
                        (name.trim().to_string(), mechanism.trim().to_string())
                    })
                })
                .filter(|(name, mechanism)| !name.is_empty() && !mechanism.is_empty())
                .collect();
            if clauses.is_empty() {
                return Err("a fill needs at least one `<name>: <sentence>`".to_string());
            }
            let target = std::path::Path::new(path.trim());
            let fill = rheo_host::update::propose_fill_ts(target, &clauses)?;
            let backup = apply_write_plan(
                target,
                &clauses
                    .first()
                    .map(|(name, _)| name.clone())
                    .unwrap_or_default(),
                &fill.proposal,
                Some(rheo_code::code_reader::Language::TypeScript),
            )?;
            println!(
                "filled {}: {} rewritten, {} added",
                path.trim(),
                fill.rewritten.len(),
                fill.added.len()
            );
            for name in &fill.rewritten {
                println!("  {name:<24} rewritten");
            }
            for name in &fill.added {
                println!("  {name:<24} added");
            }
            println!("backup {}", backup.display());
            return Ok(Some(ExitCode::SUCCESS));
        }
        if lower.starts_with("edit ") {
            let rest = &trimmed["edit ".len()..];
            let (target, clauses) = rest
                .split_once(" with ")
                .ok_or("an edit needs `edit <path>:<fn> with '<old>' -> '<new>'`")?;
            let (old, new) = clauses
                .split_once(" -> ")
                .ok_or("an edit needs `with '<old>' -> '<new>'`")?;
            let old = old.trim().trim_matches('\'').trim();
            let new = new.trim().trim_matches('\'').trim();
            let (path, name) = target
                .rsplit_once(':')
                .ok_or("an edit needs `edit <path>:<fn> with '<old>' -> '<new>'`")?;
            let file = std::path::Path::new(path.trim());
            let typescript = matches!(
                rheo_code::code_reader::language_of(file),
                rheo_code::code_reader::Language::TypeScript
            );
            let proposal = if typescript {
                rheo_host::update::propose_edit_ts(file, name.trim(), old, new)?
            } else {
                rheo_host::update::propose_edit_rust(file, name.trim(), old, new)?
            };
            if proposal.unchanged {
                println!("{}: already canonical", name.trim());
            } else if typescript {
                let backup = apply_update_ts_proposal(
                    file,
                    &proposal,
                    &format!("edit {}", name.trim()),
                    "edit",
                )?;
                println!("edited {}; backup {}", name.trim(), backup.display());
            } else {
                let root = rheo_host::update::crate_root_for(file)?;
                let backup = apply_file_proposal_plan(
                    file,
                    &root,
                    &proposal,
                    &format!("edit {}", name.trim()),
                    "write-rust",
                    "cargo test --quiet",
                    "edit",
                )?
                .0;
                println!("edited {}; backup {}", name.trim(), backup.display());
            }
            return Ok(Some(ExitCode::SUCCESS));
        }
        if let Some(certificate) = trimmed.strip_prefix("check cut ") {
            let certificate = certificate.trim();
            if !certificate.is_empty() {
                return Ok(Some(cut_certificate_path(Path::new(certificate), json)?));
            }
        }
        if lower.starts_with("report ") {
            let target = trimmed["report ".len()..].trim().trim_matches('"').trim();
            if !target.is_empty()
                && let Ok(Target::File(file)) = resolve_target_in(root.as_deref(), target)
                && rheo_code::code_reader::is_prose_path(&file)
            {
                reject_unknown_flags(&rest)?;
                return Ok(Some(prose_report(&file)?));
            }
        }
        if lower.starts_with("check ") || lower.starts_with("check --diff ") {
            let (diff, mut path) = match trimmed.strip_prefix("check --diff ") {
                Some(path) => (true, path.trim()),
                None => (false, trimmed["check ".len()..].trim()),
            };
            if let Some(stripped) = [" contracts", " contract"]
                .iter()
                .find_map(|suffix| path.strip_suffix(suffix))
            {
                let candidate = stripped.trim();
                if resolve_target_in(root.as_deref(), candidate).is_ok() {
                    path = candidate;
                }
            }
            if !path.is_empty() {
                // `--root <dir>` names the workspace a relative target is
                // resolved under (the service passes its root this way).
                let resolved = match resolve_target(path) {
                    Ok(target) => Ok(target),
                    Err(error) => {
                        let root = args
                            .windows(2)
                            .find(|pair| pair[0] == "--root")
                            .map(|pair| pair[1].as_str())
                            .or_else(|| args.iter().find_map(|arg| arg.strip_prefix("--root=")));
                        match root {
                            Some(root) if !Path::new(path).is_absolute() => {
                                resolve_target(&format!("{root}/{path}")).map_err(|_| error)
                            }
                            _ => Err(error),
                        }
                    }
                };
                match resolved? {
                    Target::Function { file, name } => {
                        return Ok(Some(check_named(
                            &file.to_string_lossy(),
                            &name,
                            diff,
                            json,
                        )?));
                    }
                    Target::File(file) => {
                        return Ok(Some(check_path(&file.to_string_lossy(), diff, json)?));
                    }
                    Target::Dir(dir) => {
                        return Ok(Some(check_dir(&dir, diff, json)?));
                    }
                }
            }
        }
        if lower.starts_with("undo ") {
            let path = trimmed["undo ".len()..].trim();
            if !path.is_empty() {
                return Ok(Some(undo_path(path)?));
            }
        }
        // `optimize` is the same transformation intent as `simplify`; the
        // effect is the suffix, not the synonym (decision 0162). `optimize`
        // previews by default and takes the same `and save`/`and overwrite`.
        for verb in ["optimize ", "optimise ", "improve "] {
            if lower.starts_with(verb) {
                let raw = trimmed[verb.len()..].trim().trim_matches('"').trim();
                let (target, mut mode) = split_simplify_mode(raw);
                if write && mode == SimplifyMode::Preview {
                    mode = SimplifyMode::Overwrite;
                }
                if !target.is_empty() && is_code_rewrite_target(&target, true) {
                    reject_unknown_flags(&rest)?;
                    return Ok(Some(simplify_target(&target, mode, json)?));
                }
            }
        }
        // `simplify <path>` previews by default; `and overwrite` / `and save`
        // name the effect, never the synonym (decision 0162). `simplify
        // "<plan>"` stays the prose rewrite: the target decides, not the verb.
        for verb in ["simplify ", "clean up ", "reduce ", "tidy "] {
            if let Some(after_verb) = lower.strip_prefix(verb) {
                let raw = trimmed[verb.len()..].trim().trim_matches('"').trim();
                let (target, mut mode) = split_simplify_mode(raw);
                if write && mode == SimplifyMode::Preview {
                    mode = SimplifyMode::Overwrite;
                }
                if !target.is_empty() && is_code_rewrite_target(&target, true) {
                    reject_unknown_flags(&rest)?;
                    return Ok(Some(simplify_target(&target, mode, json)?));
                }
                if verb == "simplify "
                    && resolve_target(&target).is_err()
                    && !after_verb.trim().is_empty()
                    && !target.is_empty()
                {
                    return Ok(Some(simplify_plan(&target)?));
                }
            }
        }
        // `condense` is the same operation on a code file. A prose file and a
        // directory fall through to the prose/ambiguity routes below.
        if lower.starts_with("condense ") {
            let raw = trimmed["condense ".len()..].trim().trim_matches('"').trim();
            let (target, mut mode) = split_simplify_mode(raw);
            if write && mode == SimplifyMode::Preview {
                mode = SimplifyMode::Overwrite;
            }
            if !target.is_empty() && is_code_rewrite_target(&target, false) {
                reject_unknown_flags(&rest)?;
                return Ok(Some(simplify_target(&target, mode, json)?));
            }
        }
        // `compact <code path>` used to be a silent simplify alias. It is a
        // refusal: the preview is `simplify`, the rewrite takes a mode, and
        // detection is `audit --dead-code`.
        if lower.starts_with("compact ") {
            let target = trimmed["compact ".len()..].trim().trim_matches('"').trim();
            if !target.is_empty() && resolve_target(target).is_ok() {
                return Err(
                    "`compact` is not a rewrite verb: `simplify <path>` previews, \
                     `simplify <path> and save|and overwrite` writes; dead code is \
                     `audit --dead-code <path>`"
                        .to_string(),
                );
            }
        }
        if lower.starts_with("map ") {
            let text = trimmed["map ".len()..].trim();
            if !text.is_empty()
                && let Ok(target) = resolve_target(text)
            {
                return Ok(Some(match target {
                    Target::File(file) | Target::Function { file, .. } => {
                        map_path(&file.to_string_lossy())?
                    }
                    Target::Dir(dir) => map_path(&dir.to_string_lossy())?,
                }));
            }
        }
        // `explain|describe|summarize <code path>` is the audit's sentence
        // projection. A prose path falls through to compaction/reading; a
        // function target falls through to the agent's describe path.
        for verb in ["explain ", "describe ", "summarize ", "summarise "] {
            let Some(_) = lower.strip_prefix(verb) else {
                continue;
            };
            let target = trimmed[verb.len()..].trim().trim_matches('"').trim();
            if target.is_empty() {
                continue;
            }
            match resolve_target(target) {
                Ok(Target::File(file)) if rheo_code::code_reader::is_code_path(&file) => {
                    reject_unknown_flags(&rest)?;
                    return Ok(Some(audit_path(&file.to_string_lossy(), true)?));
                }
                Ok(Target::File(file)) if rheo_code::code_reader::is_prose_path(&file) => {
                    reject_unknown_flags(&rest)?;
                    return Ok(Some(prose_report(&file)?));
                }
                Ok(Target::Function { file, name })
                    if rheo_code::code_reader::is_code_path(&file) =>
                {
                    reject_unknown_flags(&rest)?;
                    let source = fs::read_to_string(&file)
                        .map_err(|error| format!("{}: {error}", file.display()))?;
                    let language = rheo_code::code_reader::language_of(&file);
                    let prose = rheo_code::code_reader::explain(language, &source, &name)?;
                    println!("{name}: {prose}");
                    // The declaration's own contract: what a caller may rely on
                    // without reading the mechanism.
                    let mut returns = None;
                    match rheo_code::code_reader::declaration_contract(language, &source, &name) {
                        Ok(line) => {
                            // "takes …; returns …" — the summary states the
                            // same return clause once.
                            returns = line
                                .rsplit_once("; ")
                                .map(|(_, ret)| ret.trim().to_string());
                            println!("  signature: {line}");
                        }
                        Err(reason) => println!("  signature: refused: {reason}"),
                    }
                    // The mechanism is the sentence's own contract in one
                    // line: which declared mechanism, and the return kind. A
                    // sentence outside the table refuses by name.
                    match rheo_reason::spec::project_prose("explain", &prose) {
                        Ok(spec) => match rheo_code::code_reader::mechanism_summary(&spec) {
                            Ok(mechanism) => println!(
                                "  mechanism: {mechanism}; {}",
                                returns
                                    .as_deref()
                                    .unwrap_or("its return kind is undeclared")
                            ),
                            Err(reason) => println!("  mechanism: refused: {reason}"),
                        },
                        Err(reason) => println!("  mechanism: refused: {reason}"),
                    }
                    // The documented contract is the other half of the audit:
                    // what the function requires and refuses, checked against
                    // the body. One law; each adapter supplies the syntax. A
                    // strict single-function query fails on a violation or an
                    // undecidable contract.
                    match contract_line(language, &source, &name, &file) {
                        Some(ContractLine::Holds) => println!("  contract: holds"),
                        Some(ContractLine::Violated(detail)) => {
                            println!("  contract: violated {detail}");
                            return Ok(Some(ExitCode::FAILURE));
                        }
                        Some(ContractLine::Refused(reason)) => {
                            println!("  contract: refused: {reason}");
                            return Ok(Some(ExitCode::FAILURE));
                        }
                        None => {}
                    }
                    if let Some(line) =
                        rheo_code::code_reader::body_contract(language, &source, &name)
                    {
                        println!("  contract: {line}");
                    }
                    return Ok(Some(ExitCode::SUCCESS));
                }
                Ok(Target::Dir(dir))
                    if verb.starts_with("explain") || verb.starts_with("describe") =>
                {
                    return Ok(Some(audit_path(&dir.to_string_lossy(), true)?));
                }
                Err(_) => {
                    if let Some(missing) = rheo_code::code_reader::path_like_token(target) {
                        let exists = Path::new(&missing).exists()
                            || root
                                .as_deref()
                                .is_some_and(|root| root.join(&missing).exists());
                        if !exists {
                            return Err(format!("{missing} is not a file or a directory"));
                        }
                        // A path mentioned inside a prose question exists:
                        // leave it to the shared target router, which focuses
                        // the code file instead of refusing an embedded path.
                        return Ok(None);
                    }
                }
                _ => {}
            }
        }
        // `audit` is a strong cue and reports a missing path; `review` is
        // also ordinary prose ("review the claims"), so it routes only to a
        // path that exists.
        for (prefix, strong) in [
            ("code review ", false),
            ("audit ", true),
            ("review ", false),
        ] {
            if lower.starts_with(prefix) {
                let mut text = trimmed[prefix.len()..].trim();
                // `--dead-code` is a read-only name-reference report, not a
                // document surface (decision 0162).
                let mut dead_code = args.iter().any(|arg| arg == "--dead-code");
                if let Some(rest) = text.strip_suffix("--dead-code") {
                    text = rest.trim();
                    dead_code = true;
                }
                if let Some(rest) = text.strip_prefix("--dead-code") {
                    text = rest.trim();
                    dead_code = true;
                }
                // `--docstring` is the document surface of a Python file, not
                // part of the path. It may be in the prompt or its own arg.
                let mut docstring = args.iter().any(|arg| arg == "--docstring");
                if let Some(rest) = text.strip_suffix("--docstring") {
                    text = rest.trim();
                    docstring = true;
                }
                if text.is_empty() {
                    continue;
                }
                let resolved = resolve_target_in(root.as_deref(), text);
                if resolved.is_err()
                    && !strong
                    && let Some(missing) = rheo_code::code_reader::path_like_token(text)
                {
                    return Err(format!("{missing} is not a file or a directory"));
                }
                if strong || resolved.is_ok() {
                    let path = match resolved {
                        Ok(Target::File(file) | Target::Function { file, .. }) => {
                            file.to_string_lossy().into_owned()
                        }
                        Ok(Target::Dir(dir)) => dir.to_string_lossy().into_owned(),
                        Err(reason) => return Err(reason),
                    };
                    if dead_code {
                        return Ok(Some(dead_code_path(Path::new(&path))?));
                    }
                    if docstring {
                        return Ok(Some(docstring_report(Path::new(&path))?));
                    }
                    return Ok(Some(audit_path(
                        &path,
                        args.iter().any(|arg| arg == "--explain"),
                    )?));
                }
            }
        }
        if matches!(lower.as_str(), "audit" | "code review" | "review") {
            return Err("an audit needs a path: `rheo ask \"audit <path>\"`".to_string());
        }
    }
    Ok(None)
}

/// `simplify "<plan>"`: merge visits that need nothing between them. The
/// report names each rewrite; a refused merge says which step blocks it.
fn simplify_plan(text: &str) -> Result<ExitCode, String> {
    let plan = rheo_reason::prose_plan::parse(text)?;
    let (simple, rewrites) = rheo_reason::prose_plan::simplify(&plan);
    println!("{}", rheo_reason::prose_plan::render(&simple));
    for rewrite in &rewrites {
        let mark = if rewrite.applied { "merged" } else { "kept" };
        println!("  {mark}: {}", rewrite.reason);
    }
    Ok(ExitCode::SUCCESS)
}

/// The effect is a suffix, never a synonym (decision 0162): preview writes
/// nothing, `and save` writes a copy, `and overwrite` (or `--apply`) writes in
/// place behind the backup and the covering tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SimplifyMode {
    Preview,
    Save,
    Overwrite,
}

/// Flags a file/function route reads from the common parser's leftovers.
/// Everything the common parser consumes (`-p`, `--json`, `--root`,
/// `--timeout`, ...) never reaches this list.
const FILE_PROMPT_FLAGS: &[&str] = &[
    "--explain",
    "--dead-code",
    "--docstring",
    "--code",
    "--prose",
];

fn reject_unknown_flags(rest: &[String]) -> Result<(), String> {
    if let Some(flag) = rest
        .iter()
        .find(|arg| arg.starts_with('-') && !FILE_PROMPT_FLAGS.contains(&arg.as_str()))
    {
        return Err(format!("unknown option `{flag}`"));
    }
    Ok(())
}

/// Split the effect off the target. The suffix is the same words the condenser
/// uses, so one surface has one mode table.
fn split_simplify_mode(text: &str) -> (String, SimplifyMode) {
    for (suffix, mode) in [
        (" and overwrite", SimplifyMode::Overwrite),
        (" --apply", SimplifyMode::Overwrite),
        (" --write", SimplifyMode::Overwrite),
        (" --yes", SimplifyMode::Overwrite),
        (" -y", SimplifyMode::Overwrite),
        (" and save", SimplifyMode::Save),
    ] {
        if text.len() >= suffix.len()
            && text[text.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            let target = text[..text.len() - suffix.len()].trim();
            if !target.is_empty() {
                return (target.to_string(), mode);
            }
        }
    }
    (text.to_string(), SimplifyMode::Preview)
}

/// `simplify <path>`: the action. One executor behind every human verb
/// (`simplify`, `clean up`, `reduce`, `tidy`); a directory runs the same pass
/// per file and reports the totals. The default is a preview.
/// The combined operation's code half. A prose file, a PDF, or an `.rhl`
/// program is not a code rewrite target; it falls through to the prose/rh.l
/// route. A directory is allowed only for optimize/simplify, where the
/// existing `code_dir` dispatch owns it.
fn is_code_rewrite_target(target: &str, allow_dir: bool) -> bool {
    match resolve_target(target) {
        Ok(Target::File(file)) => rheo_code::code_reader::is_code_path(&file),
        Ok(Target::Function { file, .. }) => rheo_code::code_reader::is_code_path(&file),
        Ok(Target::Dir(_)) => allow_dir,
        Err(_) => false,
    }
}

fn simplify_target(target: &str, mode: SimplifyMode, json: bool) -> Result<ExitCode, String> {
    match resolve_target(target)? {
        Target::File(file) => simplify_path(&file, mode, json),
        Target::Dir(dir) => code_dir(&dir, Some(mode), json),
        Target::Function { file, name } => match mode {
            SimplifyMode::Overwrite => {
                let report = rheo_host::update::optimize_function(&file, &name)?;
                print_optimize_report(&file, &report, json);
                Ok(ExitCode::SUCCESS)
            }
            _ => {
                let report = rheo_host::update::preview_function(&file, &name)?;
                print_preview(&file, &report, json);
                if mode == SimplifyMode::Save {
                    save_copy(&file, &report)?;
                }
                Ok(ExitCode::SUCCESS)
            }
        },
    }
}

/// One file: prose is a report, code is the optimizer. A preview prints the
/// proposal; an overwrite reuses the gated write law unchanged.
fn simplify_path(file: &Path, mode: SimplifyMode, json: bool) -> Result<ExitCode, String> {
    if rheo_code::code_reader::is_prose_path(file) {
        return prose_report(file);
    }
    let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
        return Err(format!("{} has no code adapter", file.display()));
    };
    if !adapter.has(rheo_code::code_reader::Verb::Optimize) {
        return Err(format!(
            "optimize has no {} write pass yet; {}; use `summarize` for a read-only summary or `audit` for the structural review",
            adapter.name,
            adapter.capabilities()
        ));
    }
    // 8.3: the workspace policy. A frozen path is never edited; a `write = true`
    // default turns the naked verb into a write.
    let root = crate::policy::root_for(file);
    let policy = match &root {
        Some(root) => crate::policy::Policy::load(root)?,
        None => None,
    };
    if let (Some(root), Some(policy)) = (&root, &policy)
        && policy.is_frozen(root, file)
    {
        return Err(format!(
            "frozen path `{}` is declared in rheo.toml and cannot be edited",
            file.display()
        ));
    }
    let mode = if mode == SimplifyMode::Preview
        && policy.as_ref().and_then(|policy| policy.write) == Some(true)
    {
        SimplifyMode::Overwrite
    } else {
        mode
    };
    let report = if mode == SimplifyMode::Overwrite {
        let mut contexts = BTreeMap::new();
        let report = optimize_code_file(
            file,
            false,
            &mut contexts,
            policy.as_ref().and_then(|policy| policy.test.as_deref()),
        )?;
        print_optimize_report(file, &report, json);
        report
    } else {
        let mut contexts = BTreeMap::new();
        let report = optimize_code_file(
            file,
            true,
            &mut contexts,
            policy.as_ref().and_then(|policy| policy.test.as_deref()),
        )?;
        print_preview(file, &report, json);
        if mode == SimplifyMode::Save {
            save_copy(file, &report)?;
        }
        report
    };
    // 8.3: `strict` turns a refusal or a no-test skip into a non-zero exit.
    if policy.as_ref().is_some_and(|policy| policy.strict)
        && (!report.refused.is_empty() || !report.no_test.is_empty())
    {
        return Ok(ExitCode::from(1));
    }
    Ok(ExitCode::SUCCESS)
}

/// `rebuild <path>:<fn>`: explain the function, project the sentence, and
/// synthesize it back. A report, never a rewrite: source is untouched.
fn rebuild(file: &Path, name: &str) -> Result<ExitCode, String> {
    let Some(adapter) = rheo_code::code_reader::adapter_for(file) else {
        return Err(format!("{} has no code adapter", file.display()));
    };
    let no_pass = || {
        format!(
            "`rebuild` has no {} pass yet; {}",
            adapter.name,
            adapter.capabilities()
        )
    };
    if !adapter.has(rheo_code::code_reader::Verb::Rebuild) {
        return Err(no_pass());
    }
    let source =
        fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    match adapter.language {
        Some(rheo_code::code_reader::Language::Rust) => {}
        Some(rheo_code::code_reader::Language::TypeScript) => return rebuild_ts(&source, name),
        Some(rheo_code::code_reader::Language::Python) => return rebuild_py(&source, name),
        _ => return Err(no_pass()),
    }
    let slice = function_slice(&source, name).ok_or_else(|| {
        rheo_code::code_reader::not_a_function(
            rheo_code::code_reader::Language::Rust,
            &source,
            name,
            &file.display().to_string(),
        )
    })?;
    // A refusal is the answer, not a crash: print it and exit with failure,
    // the way `explain` reports an unnamed body.
    let refused = |reason: &str| {
        println!("{name}: refused: {reason}");
        Ok(ExitCode::FAILURE)
    };
    let prose = match rheo_rust::code_prose::explain_function(slice) {
        Ok(prose) => prose,
        Err(reason) => return refused(&reason),
    };
    println!("{name}: {prose}");
    let spec = match rheo_rust::code_prose::guard_chain_effects(slice, "rebuild") {
        Some(effects) => rheo_reason::spec::Spec {
            claim: prose.clone(),
            effects,
        },
        None => match rheo_reason::spec::project_prose("rebuild", &prose) {
            Ok(spec) => spec,
            Err(reason) => return refused(&format!("projection: {reason}")),
        },
    };
    let Some(signature) = signature_of(slice) else {
        return refused("the function has no declared signature");
    };
    let made = match rheo_rust::synth_with(&spec, Some(signature)) {
        Ok(made) => made,
        Err(reason) => return refused(&format!("synthesis: {reason}")),
    };
    let body = body_of(slice).ok_or("the function has no body")?;
    // The reader strips comments before any law and never quotes them; the
    // verdict compares the code it actually read, as the corpus does.
    let body = rheo_rust::code_prose::strip_comments(body);
    let original = flat(&body);
    let rebuilt = flat(&made.body);
    if original == rebuilt {
        println!("{name}: identical");
        return Ok(ExitCode::SUCCESS);
    }
    println!("{name}: not identical");
    let at = original
        .chars()
        .zip(rebuilt.chars())
        .position(|(left, right)| left != right)
        .unwrap_or(original.len().min(rebuilt.len()));
    let start = at.saturating_sub(40);
    println!(
        "  original: …{}",
        original.chars().skip(start).take(120).collect::<String>()
    );
    println!(
        "  rebuilt:  …{}",
        rebuilt.chars().skip(start).take(120).collect::<String>()
    );
    Ok(ExitCode::SUCCESS)
}

/// The TypeScript spelling of `rebuild`: the same explain → project →
/// synthesize report, over the function's own range. A refusal is printed,
/// not a crash.
fn rebuild_ts(source: &str, name: &str) -> Result<ExitCode, String> {
    let refused = |reason: &str| {
        println!("{name}: refused: {reason}");
        Ok(ExitCode::FAILURE)
    };
    let Some((start, end)) = rheo_ts::function_range(source, name) else {
        return refused(&rheo_code::code_reader::not_a_function(
            rheo_code::code_reader::Language::TypeScript,
            source,
            name,
            "this source",
        ));
    };
    let slice = &source[start..end];
    let site = rheo_ts::call_site(source, name);
    let header = match &site {
        Some(_) => None,
        None => match rheo_ts::function_header(slice) {
            Some(header) => Some(header),
            None => return refused("the function has no header"),
        },
    };
    let prose = match rheo_ts::explain_slice(slice, name) {
        Ok(prose) => prose,
        Err(reason) => return refused(&reason),
    };
    println!("{name}: {prose}");
    let spec = match rheo_reason::spec::project_prose("rebuild", &prose) {
        Ok(spec) => spec,
        Err(reason) => return refused(&format!("projection: {reason}")),
    };
    let made = match (&site, &header) {
        (Some(site), _) => site.synthesize(&spec, source),
        (None, Some(header)) => {
            rheo_ts::synthesize_spec_in(&spec, header, rheo_ts::arrow_expression(slice))
                .map(|made| made.in_unit(rheo_ts::indent_unit(source)))
        }
        (None, None) => unreachable!("a non-call slice has a header"),
    };
    let made = match made {
        Ok(made) => made,
        Err(reason) => return refused(&format!("synthesis: {reason}")),
    };
    let original = rheo_ts::normalize_body(slice);
    let rebuilt = rheo_ts::normalize_body(&made.source);
    if original == rebuilt {
        println!("{name}: identical");
        return Ok(ExitCode::SUCCESS);
    }
    println!("{name}: not identical");
    let at = original
        .chars()
        .zip(rebuilt.chars())
        .position(|(left, right)| left != right)
        .unwrap_or(original.len().min(rebuilt.len()));
    let start = at.saturating_sub(40);
    println!(
        "  original: …{}",
        original.chars().skip(start).take(120).collect::<String>()
    );
    println!(
        "  rebuilt:  …{}",
        rebuilt.chars().skip(start).take(120).collect::<String>()
    );
    Ok(ExitCode::SUCCESS)
}

/// The Python spelling of `rebuild`: explain → project → synthesize over the
/// function's own range. A refusal is printed, not a crash.
fn rebuild_py(source: &str, name: &str) -> Result<ExitCode, String> {
    let refused = |reason: &str| {
        println!("{name}: refused: {reason}");
        Ok(ExitCode::FAILURE)
    };
    let Some((start, end)) = rheo_py::function_range(source, name) else {
        return refused(&rheo_code::code_reader::not_a_function(
            rheo_code::code_reader::Language::Python,
            source,
            name,
            "this source",
        ));
    };
    let slice = &source[start..end];
    let prose = match rheo_py::explain_function(source, name) {
        Ok(prose) => prose,
        Err(reason) => return refused(&reason),
    };
    println!("{name}: {prose}");
    let spec = match rheo_reason::spec::project_prose("rebuild", &prose) {
        Ok(spec) => spec,
        Err(reason) => return refused(&format!("projection: {reason}")),
    };
    let bare = rheo_py::bare_name(name);
    let params = match rheo_py::function_params(source, name) {
        Some(params) => params,
        None => return refused("the function has no parameter list"),
    };
    let ret = rheo_py::function_return(source, name);
    let made = match rheo_py::synthesize_spec_with(
        bare,
        &params,
        ret.as_deref(),
        rheo_py::is_async(source, name),
        &spec,
    ) {
        Ok(made) => made,
        Err(reason) => return refused(&format!("synthesis: {reason}")),
    };
    let original = rheo_py::normalize_source(slice);
    let rebuilt = rheo_py::normalize_source(&made.source);
    if original == rebuilt {
        println!("{name}: identical");
        return Ok(ExitCode::SUCCESS);
    }
    println!("{name}: not identical");
    let at = original
        .chars()
        .zip(rebuilt.chars())
        .position(|(left, right)| left != right)
        .unwrap_or(original.len().min(rebuilt.len()));
    let start = at.saturating_sub(40);
    println!(
        "  original: …{}",
        original.chars().skip(start).take(120).collect::<String>()
    );
    println!(
        "  rebuilt:  …{}",
        rebuilt.chars().skip(start).take(120).collect::<String>()
    );
    Ok(ExitCode::SUCCESS)
}

/// The slice of `fn <name>(…) { … }`: the engine owns the brace rule, so a
/// brace in a string or a char literal is not a block delimiter.
fn function_slice<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    rheo_reason::code_source::function_slice(source, name)
}

/// The declaration: `fn` through the `{`.
fn signature_of(slice: &str) -> Option<&str> {
    let open = slice.find('{')?;
    Some(slice[..open].trim())
}

/// The body between the outer braces.
fn body_of(slice: &str) -> Option<&str> {
    let open = slice.find('{')?;
    let close = slice.rfind('}')?;
    Some(&slice[open + 1..close])
}

/// The engine's comparison: whitespace beside punctuation is not a
/// difference. The round trip and `optimize` already compare this way.
fn flat(text: &str) -> String {
    rheo_reason::code_source::normalize_code(text)
}

#[cfg(test)]
mod tests {
    use super::{ContractLine, ReferenceVerdict, contract_line, lsp_reference_verdict_with};
    use rheo_code::code_reader::Language;
    use std::path::Path;

    #[test]
    fn a_missing_lsp_is_an_unknown_reference_verdict() {
        let dir = std::env::temp_dir().join(format!("rheo-missing-lsp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("lib.rs");
        std::fs::write(&file, "fn f() {}\n").expect("file");
        let profile = plugin_lsp::LanguageProfile {
            name: "missing",
            server: "rheo-missing-lsp",
            server_args: &[],
            server_env: "RHEO_MISSING_LSP",
            language_id: "rust",
            extension: ".rs",
            index_label: "missing",
            symbol_prefix: "#",
            ready_token: None,
            probe_open: "fn probe() {",
            probe_indent: "    ",
            probe_close: "}",
        };
        match lsp_reference_verdict_with(&dir, &file, "f", profile) {
            ReferenceVerdict::Unknown { oracle, reason } => {
                assert_eq!(oracle, "lsp");
                assert!(reason.contains("unavailable"), "{reason}");
                assert!(reason.contains("missing"), "{reason}");
            }
            other => panic!("expected Unknown, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_python_docstring_contract_uses_the_shared_verdict() {
        let path = Path::new("probe.py");
        let holds = "def parse(text):\n    \"\"\"Parse text.\n\n    Raises:\n        ValueError: if empty.\n    \"\"\"\n    if not text:\n        raise ValueError('empty')\n    return text\n";
        assert!(matches!(
            contract_line(Language::Python, holds, "parse", path),
            Some(ContractLine::Holds)
        ));
        let violated = "def parse(text):\n    \"\"\"Parse text.\n\n    Raises:\n        ValueError: if empty.\n    \"\"\"\n    return text\n";
        assert!(matches!(
            contract_line(Language::Python, violated, "parse", path),
            Some(ContractLine::Violated(_))
        ));
        let delegates = "def parse(text):\n    \"\"\"Parse text.\n\n    Raises:\n        ValueError: if empty.\n    \"\"\"\n    return helper(text)\n";
        assert!(matches!(
            contract_line(Language::Python, delegates, "parse", path),
            Some(ContractLine::Refused(_))
        ));
        let plain = "def parse(text):\n    return text\n";
        assert!(contract_line(Language::Python, plain, "parse", path).is_none());
    }

    #[test]
    fn the_directory_contract_line_reads_both_adapters() {
        let path = Path::new("probe.ts");
        let throw = "/**\n * @throws {RangeError} when empty\n */\nexport function f(xs: number[]): number {\n  if (xs.length === 0) {\n    throw new RangeError(\"empty\");\n  }\n  return xs[0];\n}\n";
        assert!(matches!(
            contract_line(Language::TypeScript, throw, "f", path),
            Some(ContractLine::Holds)
        ));
        let delegate = "/**\n * @throws {Error} when the parse fails\n */\nexport function g(input: string): number {\n  return parse(input);\n}\n";
        assert!(matches!(
            contract_line(Language::TypeScript, delegate, "g", path),
            Some(ContractLine::Refused(_))
        ));
        let impossible = "/**\n * @throws {Error} never\n */\nexport function h(): number {\n  return 1 + 2;\n}\n";
        assert!(matches!(
            contract_line(Language::TypeScript, impossible, "h", path),
            Some(ContractLine::Violated(_))
        ));
        // A doc with no contract section is not a finding.
        let plain = "export function k(): number {\n  return 1;\n}\n";
        assert!(contract_line(Language::TypeScript, plain, "k", path).is_none());
    }

    use super::*;

    #[test]
    fn a_qualified_name_is_a_function_name() {
        // The audit prints `PriceCache.put`; the selector must accept it.
        assert!(crate::route::is_function_name("put"));
        assert!(crate::route::is_function_name("PriceCache.put"));
        assert!(crate::route::is_function_name("Counter::bump"));
        assert!(!crate::route::is_function_name("a.b::c"));
        assert!(!crate::route::is_function_name(".put"));
        assert!(!crate::route::is_function_name("a b"));
        // A callable is named by its binding site; the label's quotes and
        // spaces are part of the name, and a repeat carries its line.
        assert!(crate::route::is_function_name("test(\"label\")"));
        assert!(crate::route::is_function_name("bench.add('rndm')"));
        assert!(crate::route::is_function_name("test('deep: 0')@12"));
        assert!(crate::route::is_function_name("test(\"\")"));
        assert!(!crate::route::is_function_name("test(\"open)"));
        assert!(!crate::route::is_function_name("test(label)"));
        assert!(!crate::route::is_function_name("test(\"label\")@x"));
    }

    #[test]
    fn a_printed_generic_name_resolves_to_the_function() {
        assert_eq!(bare_function_name("find<'a>"), "find");
        assert_eq!(bare_function_name("Item.label"), "Item.label");
        assert_eq!(bare_function_name("find"), "find");
        let dir = std::env::temp_dir().join(format!("rheo-name-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("lib.rs");
        std::fs::write(&file, "pub fn find<'a>(x: &'a str) -> &'a str { x }\n").unwrap();
        let target = format!("{}:find<'a>", file.display());
        assert_eq!(
            resolve_target(&target).map(|found| match found {
                Target::Function { name, .. } => name,
                other => format!("{other:?}"),
            }),
            Ok("find".to_string())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_mechanism_line_names_the_declared_mechanism() {
        let summary = |sentence: &str| {
            rheo_code::code_reader::mechanism_summary(
                &rheo_reason::spec::project_prose("x", sentence).expect("spec"),
            )
        };
        assert_eq!(
            summary(
                "`f` binds `let t` to `0`; for each `v` in `vs`, adds `v` to `t`; returns `t * 2`."
            ),
            Ok("sum of `vs`".to_string())
        );
        assert_eq!(
            summary(
                "`f` binds `counts: Record<string, number>` to `{}`; for each `v` in `vs` [adds `1` to `counts[v]`]; returns `counts`."
            ),
            Ok("accumulates `counts[v]` over `vs`".to_string())
        );
        assert_eq!(
            summary("`squares` maps each `value` in `values` to `value * value`."),
            Ok("maps each `value` in `values` to `value * value`".to_string())
        );
        assert_eq!(
            summary("`evens` keeps each `value` in `values` when `value % 2 == 0`."),
            Ok("keeps `values` when `value % 2 == 0`".to_string())
        );
        assert_eq!(
            summary(
                "`summary` returns `f\"{self.owner}: {self.balance}\"`, or `\"unknown\"` when the attempt raises `AttributeError`."
            ),
            Ok("the attempt falls back to `\"unknown\"` on `AttributeError`".to_string())
        );
        assert_eq!(
            summary(
                "`wrap` returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`."
            ),
            Ok("a guard chain".to_string())
        );
        assert_eq!(
            summary(
                "`find` returns the first `i` in `items` when `i.sku === sku`, or `None` when there is none."
            ),
            Ok("the first `i` in `items` when `i.sku === sku`".to_string())
        );
        assert_eq!(
            summary("`find` returns `items.iter().find(|i| i.sku == sku)`."),
            Ok("a call".to_string())
        );
        // A literal expression is a literal value; names are the arithmetic row.
        assert_eq!(summary("`f` returns `1 + 2`."), Ok("a literal".to_string()));
        assert_eq!(
            summary("`f` returns `a + b`."),
            Ok("an arithmetic value".to_string())
        );
        assert_eq!(
            summary("`f` returns `value === \"low\"`."),
            Ok("a comparison".to_string())
        );
        assert_eq!(
            summary("`f` returns `self.lines.is_empty()`."),
            Ok("a call".to_string())
        );
    }

    #[test]
    fn only_line_stream_cli_requests_take_the_lines_family() {
        assert!(super::is_line_stream_cli_request(
            "create a cli that counts non-empty lines"
        ));
        assert!(super::is_line_stream_cli_request(
            "create a CLI that counts empty lines"
        ));
        assert!(!super::is_line_stream_cli_request(
            "create a CLI that searches a file for a query"
        ));
    }

    #[test]
    fn v21_5_law_advisories_flag_fallible_and_unbounded_forms() {
        let dir = std::env::temp_dir().join(format!("rheo-v21-5-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("lib.rs");
        std::fs::write(
            &file,
            r#"
pub fn run(path: &Path) -> Result<(), String> {
    loop {
        let _ = path;
    }
}
"#,
        )
        .expect("file");
        let advisories = super::law_advisories(&file);
        assert!(
            advisories
                .iter()
                .any(|line| line.contains("explicit_error_context")),
            "{advisories:?}"
        );
        assert!(
            advisories
                .iter()
                .any(|line| line.contains("bounded_budget")),
            "{advisories:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod loser_tests {
    use rheo_reason::law_pack::{LawPack, site_digest};

    /// One predicate: the preview and the write both ask `skips_body`.
    #[test]
    fn a_recorded_loser_is_skipped_and_an_unrecorded_proposal_appears() {
        let body = "let close = rest.rfind('x').map(|at| at + 1).unwrap_or(0);";
        let mut pack = LawPack::builtin();
        assert!(!pack.skips_body(body), "unrecorded: shown");
        pack.record_loser(&site_digest(body), "debinding", "clarity-negative peephole");
        assert!(pack.skips_body(body), "recorded: skipped");
        // A changed body is a different site, so the record expires itself.
        let changed = "let close = rest.rfind('y').map(|at| at + 1).unwrap_or(0);";
        assert!(!pack.skips_body(changed), "changed body: shown");
    }

    #[test]
    fn unchanged_program_files_are_not_a_retry_and_changed_files_are_diffed() {
        let before = vec![
            ("src/main.rs".to_string(), "fn main() {}".to_string()),
            ("Cargo.toml".to_string(), "name = \"a\"".to_string()),
        ];
        assert!(crate::code_prompts::changed_program_files(&before, &before).is_empty());
        let after = vec![
            (
                "src/main.rs".to_string(),
                "fn main() { println!(); }".to_string(),
            ),
            ("Cargo.toml".to_string(), "name = \"a\"".to_string()),
        ];
        assert_eq!(
            crate::code_prompts::changed_program_files(&before, &after),
            vec![(
                "src/main.rs".to_string(),
                "fn main() { println!(); }".to_string()
            )]
        );
    }
}
