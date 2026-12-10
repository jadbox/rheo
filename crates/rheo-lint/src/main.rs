//! `rheo-lint` — the surface linter.
//!
//! A linter for wires that go nowhere: a declared key bound to a target the
//! program never defines. The first law is the Go/Viper config binding
//! (`BindPFlag("key", Flags().Lookup("flag"))`); the shape is language-neutral
//! and the extractor lives in `rheo_code::surface`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if matches!(
                name,
                "vendor" | ".git" | "node_modules" | "target" | "testdata" | "generated"
            ) {
                continue;
            }
            walk(&path, out);
        } else if name.ends_with(".go") {
            out.push(path);
        }
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!(
            "rheo-lint [--json] [--fix] [--tests] <dir>\n\n\
             inert-binding: a key bound to a target the program never defines.\n\
             Test files are fixtures and are skipped unless --tests is set."
        );
        return ExitCode::SUCCESS;
    }
    let json = args.iter().any(|arg| arg == "--json");
    let fix = args.iter().any(|arg| arg == "--fix");
    let tests = args.iter().any(|arg| arg == "--tests");
    args.retain(|arg| arg != "--json" && arg != "--fix" && arg != "--tests");
    let Some(root) = args.first().map(PathBuf::from) else {
        eprintln!("usage: rheo-lint [--json] [--fix] <dir>");
        return ExitCode::from(2);
    };
    let mut files = Vec::new();
    walk(&root, &mut files);
    if !tests {
        // A test may bind a deliberately undefined flag to exercise the
        // library's error path. That is a fixture, not a production promise.
        files.retain(|file| {
            !file
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("_test.go"))
        });
    }
    files.sort();

    // Declarations are package-scoped: a flag defined in one file answers a
    // binding in another file of the same directory.
    let mut sources: BTreeMap<PathBuf, String> = BTreeMap::new();
    for file in &files {
        if let Ok(text) = std::fs::read_to_string(file) {
            sources.insert(file.clone(), text);
        }
    }
    let mut declared: BTreeMap<PathBuf, std::collections::BTreeSet<String>> = BTreeMap::new();
    for (file, text) in &sources {
        let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
        declared
            .entry(dir)
            .or_default()
            .extend(rheo_code::surface::go_flag_names(text));
    }

    let mut findings: Vec<rheo_code::surface::InertBinding> = Vec::new();
    for (file, text) in &sources {
        let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
        let empty = Default::default();
        let names = declared.get(&dir).unwrap_or(&empty);
        let path = file.display().to_string();
        findings.extend(rheo_code::surface::inert(
            &rheo_code::surface::go_bindings(&path, text),
            names,
        ));
    }
    findings.sort_by(|a, b| a.cite.cmp(&b.cite));

    if json {
        let rows: Vec<serde_json::Value> = findings
            .iter()
            .map(|f| {
                serde_json::json!({
                    "cite": f.cite,
                    "law": "inert-binding",
                    "key": f.key,
                    "target": f.target,
                })
            })
            .collect();
        println!("{}", serde_json::json!({ "findings": rows }));
    } else {
        for f in &findings {
            println!(
                "{}: inert-binding: key `{}` binds to undefined flag `{}`",
                f.cite, f.key, f.target
            );
        }
        if !findings.is_empty() && !fix {
            println!(
                "\n{} inert binding(s). Remove the binding or define the flag.",
                findings.len()
            );
        }
    }

    if fix {
        let mut fixed = 0;
        for finding in &findings {
            let Some((path, line)) = finding.cite.rsplit_once(':') else {
                continue;
            };
            let Ok(number) = line.parse::<usize>() else {
                continue;
            };
            let path = PathBuf::from(path);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let mut lines: Vec<&str> = text.lines().collect();
            if number == 0 || number > lines.len() {
                continue;
            }
            if !lines[number - 1].contains("BindPFlag(") {
                continue;
            }
            lines.remove(number - 1);
            let mut out = lines.join("\n");
            if text.ends_with('\n') {
                out.push('\n');
            }
            if std::fs::write(&path, out).is_ok() {
                fixed += 1;
                eprintln!("fixed {}:{}", path.display(), number);
            }
        }
        eprintln!("{fixed} inert binding(s) fixed");
        return ExitCode::SUCCESS;
    }

    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
