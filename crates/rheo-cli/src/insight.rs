//! `rheo read` and `rheo grep`: content plus structural insight.

use rheo_host::insight::{GrepBatchItem, GrepOptions, ReadBatchItem, ReadOptions};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage_read() -> &'static str {
    "usage: rheo read <path> [--root DIR] [--start N] [--end N] [--function NAME] [--meta-only] [--batch-json JSON] [--json]\n\
       returns requested content plus kind/language, outline, hashes, contract/coverage insights, and next calls"
}

fn usage_grep() -> &'static str {
    "usage: rheo grep <pattern> [path] [--root DIR] [--regex] [--ignore-case] [--limit N] [--max-total N] [--context N] [--batch-json JSON] [--json]\n\
       groups matches by enclosing function/heading with per-file insights and next reads"
}

pub(crate) fn read_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut batch_json: Option<String> = None;
    let mut root = PathBuf::from(".");
    let mut options = ReadOptions::default();
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("{}", usage_read());
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--meta-only" | "--outline-only" => {
                options.meta_only = true;
                index += 1;
            }
            "--batch-json" => {
                batch_json = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--batch-json` requires a JSON array".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--root" => {
                root = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--root` requires a directory".to_string())?,
                );
                index += 2;
            }
            "--start" | "--start-line" => {
                options.start_line = Some(parse_usize(args, &mut index, "--start")?);
            }
            "--end" | "--end-line" => {
                options.end_line = Some(parse_usize(args, &mut index, "--end")?);
            }
            "--function" | "--fn" => {
                options.function = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--function` requires a name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            value if value.starts_with("--") => {
                return Err(format!("unknown read option `{value}`; {}", usage_read()));
            }
            value => {
                if path.is_some() {
                    return Err(format!("read takes one path; {}", usage_read()));
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    if let Some(raw_batch) = batch_json {
        let items: Vec<ReadBatchItem> = serde_json::from_str(&raw_batch)
            .map_err(|error| format!("invalid `--batch-json`: {error}"))?;
        let report = rheo_host::insight::read_batch_report(&root, &items)?;
        if json {
            println!(
                "{}",
                serde_json::to_string(&report).map_err(|error| error.to_string())?
            );
        } else {
            print!("{}", rheo_host::insight::render_read_batch(&report));
        }
        return if report.get("status").and_then(serde_json::Value::as_str) == Some("error") {
            Ok(ExitCode::from(1))
        } else {
            Ok(ExitCode::SUCCESS)
        };
    }
    let path = path.ok_or_else(|| usage_read().to_string())?;
    let report = rheo_host::insight::read_report(&root, &path, &options)?;
    if json {
        println!(
            "{}",
            serde_json::to_string(&report).map_err(|error| error.to_string())?
        );
    } else {
        print!("{}", rheo_host::insight::render_read(&report));
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn grep_command(args: &[String]) -> Result<ExitCode, String> {
    let mut pattern: Option<String> = None;
    let mut batch_json: Option<String> = None;
    let mut options = GrepOptions::default();
    let mut root = PathBuf::from(".");
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("{}", usage_grep());
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--batch-json" => {
                batch_json = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--batch-json` requires a JSON array".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--root" => {
                root = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--root` requires a directory".to_string())?,
                );
                index += 2;
            }
            "--regex" => {
                options.regex = true;
                index += 1;
            }
            "-i" | "--ignore-case" => {
                options.ignore_case = true;
                index += 1;
            }
            "--limit" => {
                options.limit = parse_usize(args, &mut index, "--limit")?;
            }
            "--max-total" | "--max-total-matches" => {
                options.max_total_matches = parse_usize(args, &mut index, "--max-total")?;
            }
            "--context" | "-C" => {
                options.context_lines = parse_usize(args, &mut index, "--context")?.min(3);
            }
            value if value.starts_with("--") => {
                return Err(format!("unknown grep option `{value}`; {}", usage_grep()));
            }
            value => {
                if pattern.is_none() {
                    pattern = Some(value.to_string());
                } else if options.path.is_none() {
                    options.path = Some(value.to_string());
                } else {
                    return Err(format!(
                        "grep takes a pattern and optional path; {}",
                        usage_grep()
                    ));
                }
                index += 1;
            }
        }
    }
    if let Some(raw_batch) = batch_json {
        let items: Vec<GrepBatchItem> = serde_json::from_str(&raw_batch)
            .map_err(|error| format!("invalid `--batch-json`: {error}"))?;
        let report = rheo_host::insight::grep_batch_report(&root, &items)?;
        if json {
            println!(
                "{}",
                serde_json::to_string(&report).map_err(|error| error.to_string())?
            );
        } else {
            print!("{}", rheo_host::insight::render_grep_batch(&report));
        }
        return if report.get("status").and_then(serde_json::Value::as_str) == Some("error") {
            Ok(ExitCode::from(1))
        } else {
            Ok(ExitCode::SUCCESS)
        };
    }
    let pattern = pattern.ok_or_else(|| usage_grep().to_string())?;
    let report = rheo_host::insight::grep_report(&root, &pattern, &options)?;
    if json {
        println!(
            "{}",
            serde_json::to_string(&report).map_err(|error| error.to_string())?
        );
    } else {
        print!("{}", rheo_host::insight::render_grep(&report));
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_usize(args: &[String], index: &mut usize, flag: &str) -> Result<usize, String> {
    let value = args
        .get(*index + 1)
        .ok_or_else(|| format!("`{flag}` requires a number"))?;
    let number = value
        .parse::<usize>()
        .map_err(|_| format!("`{flag}` expects a non-negative number, got `{value}`"))?;
    *index += 2;
    Ok(number)
}
