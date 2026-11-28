//! `rheo audit <path>`: every function, explained or refused with its reason.
//! A directory is audited file by file, with a total.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// `rheo ask "audit <path>"` (also `review`/`code review`): the inventory.
pub(crate) fn audit_path(path: &str) -> Result<ExitCode, String> {
    let path = PathBuf::from(path);
    if path.is_dir() {
        return audit_dir(&path);
    }
    audit_file(&path)
}

fn audit_file(path: &Path) -> Result<ExitCode, String> {
    let source =
        fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let language = rheo_reason::code_reader::language_of(path);
    let report = rheo_reason::code_reader::audit(language, &source);
    let explained = report
        .iter()
        .filter(|function| function.outcome.is_ok())
        .count();
    println!(
        "{}: {} functions, {explained} explained, {} refused",
        path.display(),
        report.len(),
        report.len() - explained
    );
    for function in &report {
        match &function.outcome {
            Ok(()) => println!("  {:<32} explained", function.name),
            Err(reason) => println!("  {:<32} refused: {reason}", function.name),
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn audit_dir(dir: &Path) -> Result<ExitCode, String> {
    let mut files = Vec::new();
    collect(dir, &mut files);
    files.sort();
    let (mut functions, mut explained, mut refused) = (0usize, 0usize, 0usize);
    for file in &files {
        let Ok(source) = fs::read_to_string(file) else {
            continue;
        };
        let language = rheo_reason::code_reader::language_of(file);
        let report = rheo_reason::code_reader::audit(language, &source);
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
    }
    println!("total: {functions} functions, {explained} explained, {refused} refused");
    Ok(ExitCode::SUCCESS)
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
            if matches!(name, "target" | "node_modules" | ".git" | "dist" | "build") {
                continue;
            }
            collect(&path, out);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext, "rs" | "ts" | "tsx" | "js" | "mjs" | "cjs" | "py"))
        {
            out.push(path);
        }
    }
}
