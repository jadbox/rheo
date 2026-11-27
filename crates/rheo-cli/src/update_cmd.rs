//! `rheo update <file> "<prompt>" [--change <test>]`: the guarded apply.

use std::path::PathBuf;
use std::process::ExitCode;

use rheo_host::update::{Mode, apply_update};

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
    let mode = match change {
        Some(test) => Mode::Change { superseded: test },
        None => Mode::Refactor,
    };
    let applied = apply_update(&root, &file, &prompt, mode)?;
    println!(
        "updated `{}`; backup {}",
        applied.name,
        applied.backup.display()
    );
    for superseded in &applied.superseded {
        println!("superseded test: {superseded}");
    }
    Ok(ExitCode::SUCCESS)
}
