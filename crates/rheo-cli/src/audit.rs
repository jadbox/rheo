//! `rheo audit <file>`: every function, explained or refused with its reason.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

pub(crate) fn audit_command(args: &[String]) -> Result<ExitCode, String> {
    let file = args.first().ok_or("usage: rheo audit <file>")?;
    let path = PathBuf::from(file);
    let source =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let language = rheo_reason::code_reader::language_of(&path);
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
