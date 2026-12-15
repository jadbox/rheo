//! `rheo update <file> "<prompt>" [--change <test>]`: the guarded apply.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Print what an apply changed (backup vs current), capped.
fn print_applied_diff(backup: &Path, after: &Path) {
    if let (Ok(before), Ok(now)) = (
        std::fs::read_to_string(backup),
        std::fs::read_to_string(after),
    ) {
        crate::agent::print_diff_capped(&rheo_host::docdrift::unified_diff(after, &before, &now));
    }
}

use rheo_host::update::Mode;

pub(crate) fn update_command(args: &[String]) -> Result<ExitCode, String> {
    let mut file = None;
    let mut prompt = None;
    let mut change = None;
    let mut root = PathBuf::from(".");
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--change" => {
                index += 1;
                change = Some(
                    args.get(index)
                        .ok_or("`--change` needs the superseded test name")?
                        .clone(),
                );
            }
            "--root" => {
                index += 1;
                root = PathBuf::from(args.get(index).ok_or("`--root` needs a directory")?);
            }
            arg if file.is_none() => file = Some(arg.to_string()),
            arg if prompt.is_none() => prompt = Some(arg.to_string()),
            other => return Err(format!("unexpected `{other}`")),
        }
        index += 1;
    }
    let file = file.ok_or("usage: rheo update <file> \"<prompt>\" [--change <test>]")?;
    let prompt = prompt.ok_or("usage: rheo update <file> \"<prompt>\" [--change <test>]")?;
    let path = root.join(&file);
    if !Path::new(&file).is_absolute() && !path.starts_with(&root) {
        return Err("the file is outside the workspace".to_string());
    }
    if file.ends_with(".py") {
        if change.is_some() {
            return Err("`--change` is not declared for Python".to_string());
        }
        let update = rheo_host::update::propose_apply_update_py(&path, &prompt)?;
        let backup = crate::code_prompts::apply_update_py_proposal(
            &path,
            &update.proposal,
            &format!("update {}", update.name),
            "update",
        )?;
        println!("updated `{}`; backup {}", update.name, backup.display());
        print_applied_diff(&backup, &path);
        return Ok(ExitCode::SUCCESS);
    }
    let typescript = file.ends_with(".ts")
        || file.ends_with(".tsx")
        || file.ends_with(".js")
        || file.ends_with(".mjs");
    if typescript {
        // `refactor function <name>`: the explanation *is* the spec, so no
        // mechanism is named; the function is re-emitted from its own file.
        let original = prompt.trim();
        let cue = "refactor function ";
        if original.to_lowercase().starts_with(cue) {
            let name = original[cue.len()..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            if name.is_empty() {
                return Err("a refactor needs a function name".to_string());
            }
            let proposal = rheo_host::update::propose_refactor_ts(&path, name)?;
            let backup = crate::code_prompts::apply_update_ts_proposal(
                &path,
                &proposal,
                &format!("refactor {name}"),
                "refactor",
            )?;
            println!("refactored `{name}`; backup {}", backup.display());
            print_applied_diff(&backup, &path);
            return Ok(ExitCode::SUCCESS);
        }
        if change.is_some() {
            return Err("`--change` is not declared for TypeScript".to_string());
        }
        let update = rheo_host::update::propose_apply_update_ts(&path, &prompt)?;
        let backup = crate::code_prompts::apply_update_ts_proposal(
            &path,
            &update.proposal,
            &format!("update {}", update.name),
            "update",
        )?;
        println!("updated `{}`; backup {}", update.name, backup.display());
        print_applied_diff(&backup, &path);
        return Ok(ExitCode::SUCCESS);
    }
    let mode = match change {
        Some(test) => Mode::Change { superseded: test },
        None => Mode::Refactor,
    };
    let update = rheo_host::update::propose_update(&path, &prompt, &mode)?;
    let fresh_test = matches!(mode, Mode::Change { .. }).then(|| format!("{}_tests", update.name));
    let backup = crate::code_prompts::apply_update_rust_proposal(
        &path,
        &update.proposal,
        &format!("update {}", update.name),
        fresh_test.as_deref(),
        update.superseded.first().map(String::as_str),
    )?;
    println!("updated `{}`; backup {}", update.name, backup.display());
    print_applied_diff(&backup, &path);
    for superseded in &update.superseded {
        println!("superseded test: {superseded}");
    }
    Ok(ExitCode::SUCCESS)
}
