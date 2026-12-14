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

use std::path::Path;
use std::process::ExitCode;

pub(crate) fn optimize_command(args: &[String]) -> Result<ExitCode, String> {
    let mut target: Option<String> = None;
    let mut root: Option<String> = None;
    let mut json = false;
    let mut write = false;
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
            "--help" | "-h" => {
                println!(
                    "usage: rheo optimize <project|dir|file|fn> [--root DIR] [--write] [--json]"
                );
                println!("  preview certified rewrites; --write applies through the suite gate");
                println!("  a prose file condenses only under the reader's invariance witness");
                println!("  a function target is a prompt focus: `FILE:FN` or `fn NAME in FILE`");
                return Ok(ExitCode::SUCCESS);
            }
            other if other.starts_with('-') => {
                return Err(format!("optimize: unexpected `{other}`"))
            }
            other if target.is_none() => target = Some(other.to_string()),
            other => return Err(format!("optimize: unexpected `{other}`")),
        }
        index += 1;
    }
    let target = target.unwrap_or_else(|| ".".to_string());
    // A function target names its file: `FILE:FN` becomes `fn FN in FILE`, the
    // prompt the rewrite engine reads; the file is the unit it rewrites.
    let (prompt, prose) = match target.rsplit_once(':') {
        Some((file, name)) if !file.is_empty() && !name.is_empty() && Path::new(file).exists() => {
            (format!("optimize fn {name} in {file}"), false)
        }
        _ => {
            let path = Path::new(&target);
            if !path.exists() {
                return Err(format!(
                    "optimize: `{target}` does not name a file or directory"
                ));
            }
            let prose = rheo_code::code_reader::is_prose_path(path);
            if prose {
                (format!("condense {target}"), true)
            } else {
                (format!("optimize {target}"), false)
            }
        }
    };
    let mut ask = vec![prompt];
    if let Some(root) = root {
        ask.push("--root".to_string());
        ask.push(root);
    }
    if json {
        ask.push("--json".to_string());
    }
    if write {
        // The prose writer names its effect `--overwrite`; the code writer
        // names it `--write`. One flag at this surface, the route's own word
        // below it.
        ask.push(if prose { "--overwrite" } else { "--write" }.to_string());
    }
    crate::ask::ask_command(&ask)
}
