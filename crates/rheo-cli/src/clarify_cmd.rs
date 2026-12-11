//! `rheo clarify <dir>`: present the drift candidate queue as typed
//! prompts; `rheo clarify <dir> --answer KEY=TEXT …` retains answers as
//! user-attested provenance. Answers never become claims.

use std::path::PathBuf;
use std::process::ExitCode;

pub fn clarify_command(args: &[String]) -> Result<ExitCode, String> {
    let mut dir: Option<PathBuf> = None;
    let mut answers: Vec<(String, String)> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--answer" => {
                let pair = args.get(index + 1).ok_or("`--answer` requires KEY=TEXT")?;
                let (key, text) = pair
                    .split_once('=')
                    .ok_or_else(|| format!("`--answer {pair}` must be KEY=TEXT"))?;
                if key.is_empty() || text.trim().is_empty() {
                    return Err(format!("`--answer {pair}` must be KEY=TEXT"));
                }
                answers.push((key.to_string(), text.to_string()));
                index += 2;
            }
            other if !other.starts_with('-') && dir.is_none() => {
                dir = Some(PathBuf::from(other));
                index += 1;
            }
            other => return Err(format!("unknown clarify argument `{other}`")),
        }
    }
    let dir = dir.unwrap_or_else(|| PathBuf::from("."));
    let cache_dir = rheo_host::default_cache_dir();
    let (prompts, retained) = rheo_host::clarify::intake(&dir, &cache_dir, &answers)?;
    if answers.is_empty() {
        println!(
            "clarifications for {}: {} prompt(s)",
            dir.display(),
            prompts.len()
        );
        for prompt in &prompts {
            println!(
                "  [{}] {} — {}",
                prompt.kind,
                rheo_host::docdrift::prompt_key(prompt),
                prompt.prompt
            );
        }
        if prompts.is_empty() {
            println!("  none: no candidate dispositions");
        }
    } else {
        println!(
            "retained {retained} user-attested answer(s) as provenance (of {} given)",
            answers.len()
        );
    }
    Ok(ExitCode::SUCCESS)
}
