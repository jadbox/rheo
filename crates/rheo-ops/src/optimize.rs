//! `rheo optimize <project|dir|file|fn>`: the first-class optimizer verb.
//!
//! The rewrite engine is the one `ask "optimize …"` already uses (the same
//! intent, route, and write gate). This verb names the surface: a path is
//! validated, the prompt is built once, and the read-only report is the
//! default. `--write` applies through the same `--write` route the ask surface
//! uses; a function target is a prompt focus, not a separate engine.
//!
//! A prose file is the condenser's, not the code optimizer's: the verb asks
//! for a condensation, and the reader's invariance witness decides whether a
//! write is allowed. Only text prose (`.md`/`.txt`) takes this path: a PDF is
//! readable but not rewritten in place. A directory keeps the code/prose
//! dispatch it has.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) fn optimize_command(args: &[String]) -> Result<ExitCode, String> {
    let mut target: Option<String> = None;
    let mut root: Option<String> = None;
    let mut json = false;
    let mut write = false;
    let mut lossy = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                index += 1;
                root = Some(
                    args.get(index)
                        .ok_or("optimize: `--root` needs a directory")?
                        .clone(),
                );
            }
            "--write" | "--overwrite" => write = true,
            "--json" => json = true,
            "--lossy" => lossy = true,
            "--help" | "-h" => {
                println!(
                    "usage: rheo optimize <project|dir|file|fn> [--root DIR] [--lossy] [--write] [--json]"
                );
                println!("  preview certified rewrites; --write applies through the suite gate");
                println!("  a prose file condenses under the reader's invariance witness");
                println!(
                    "  --lossy = shortened summary (drops detail; never sound); --write saves a copy"
                );
                println!("  a function target is a prompt focus: `FILE:FN` or `fn NAME in FILE`");
                return Ok(ExitCode::SUCCESS);
            }
            other if other.starts_with('-') => {
                return Err(format!("optimize: unexpected `{other}`"));
            }
            other if target.is_none() => target = Some(other.to_string()),
            other => return Err(format!("optimize: unexpected `{other}`")),
        }
        index += 1;
    }
    let target = target.unwrap_or_else(|| ".".to_string());
    let root_path = root.as_deref().map(Path::new);
    run_operation(root_path, &target, write, lossy, json)
}

pub(crate) fn run_operation(
    root: Option<&Path>,
    target: &str,
    write: bool,
    lossy: bool,
    json: bool,
) -> Result<ExitCode, String> {
    let base = match root {
        Some(raw) if raw.is_absolute() => raw.to_path_buf(),
        Some(raw) => std::env::current_dir()
            .map(|cwd| cwd.join(raw))
            .unwrap_or_else(|_| raw.to_path_buf()),
        None => PathBuf::from("."),
    };
    let resolve = |path: &str| {
        let path = Path::new(path);
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            base.join(path)
        }
    };
    // A function target names its file: `FILE:FN` becomes `FN in FILE`, the
    // prompt the rewrite engine reads; the file is the unit it rewrites.
    let (prompt, prose) = match target.rsplit_once(':') {
        Some((file, name)) if !file.is_empty() && !name.is_empty() && resolve(file).exists() => {
            (format!("optimize {name} in {file}"), false)
        }
        _ => {
            let path = resolve(target);
            if !path.exists() {
                return Err(format!(
                    "optimize: `{target}` does not name a file or directory"
                ));
            }
            let prose = rheo_code::code_reader::is_prose_path(&path);
            if prose {
                (format!("condense {target}"), true)
            } else {
                (format!("optimize {target}"), false)
            }
        }
    };
    if lossy && !prose {
        return Err("optimize: `--lossy` applies to a prose file, not code".to_string());
    }
    let mut ask = vec![prompt];
    if root.is_some() {
        ask.push("--root".to_string());
        ask.push(base.display().to_string());
    }
    if json {
        ask.push("--json".to_string());
    }
    if lossy {
        ask.push("--lossy".to_string());
    }
    if write {
        // A sound prose condense overwrites the source; a labelled lossy
        // condensation is a reading artifact and only saves beside it. The
        // code writer has its own `--write`.
        ask.push(
            if lossy {
                "--save-condensed"
            } else if prose {
                "--overwrite"
            } else {
                "--write"
            }
            .to_string(),
        );
    }
    crate::ask::ask_command(&ask)
}
