//! Safe persistence choices for condensed outputs: never overwrite silently.

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

/// Compute `<dir>/<stem>.condensed.<ext>` (or `<dir>/<stem>.condensed`).
pub fn condensed_output_path(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new(""));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() => parent.join(format!("{stem}.condensed.{ext}")),
        _ => parent.join(format!("{stem}.condensed")),
    }
}

fn flag_value<'a>(rest: &'a [String], flag: &str) -> Option<&'a str> {
    rest.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].as_str())
}

/// Apply `--overwrite`, `--save-condensed`, `--out <FILE>`, or prompt in an
/// interactive TTY (`[o]verwrite / [s]ave as <file.condensed.ext> / [c]ancel`).
/// Non-TTY runs never block on stdin; they return the available `save_options`.
pub fn offer_or_save_condensed(
    source_path: &Path,
    content: &str,
    rest: &[String],
    json_mode: bool,
) -> Result<(Option<String>, Value), String> {
    let overwrite_flag = rest.iter().any(|a| a == "--overwrite");
    let save_condensed_flag = rest.iter().any(|a| a == "--save-condensed");
    let out_flag = flag_value(rest, "--out").map(PathBuf::from);
    let condensed_path = condensed_output_path(source_path);

    let options_json = |saved: Option<&Path>| {
        json!({
            "overwrite": source_path.display().to_string(),
            "condensed": condensed_path.display().to_string(),
            "saved": saved.map(|p| p.display().to_string()),
        })
    };

    if overwrite_flag && save_condensed_flag {
        return Err("`--overwrite` and `--save-condensed` are mutually exclusive".to_string());
    }
    if let Some(target) = out_flag.as_ref() {
        fs::write(target, content).map_err(|e| format!("{}: {e}", target.display()))?;
        return Ok((
            Some(target.display().to_string()),
            options_json(Some(target)),
        ));
    }
    if overwrite_flag {
        fs::write(source_path, content).map_err(|e| format!("{}: {e}", source_path.display()))?;
        return Ok((
            Some(source_path.display().to_string()),
            options_json(Some(source_path)),
        ));
    }
    if save_condensed_flag {
        fs::write(&condensed_path, content)
            .map_err(|e| format!("{}: {e}", condensed_path.display()))?;
        return Ok((
            Some(condensed_path.display().to_string()),
            options_json(Some(&condensed_path)),
        ));
    }
    if !json_mode && std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        eprint!(
            "Save condensed output? [o]verwrite {} / [s]ave as {} / [c]ancel (default: c): ",
            source_path.display(),
            condensed_path.display()
        );
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_ok() {
            let choice = line.trim().to_ascii_lowercase();
            if matches!(choice.as_str(), "o" | "overwrite") {
                fs::write(source_path, content)
                    .map_err(|e| format!("{}: {e}", source_path.display()))?;
                eprintln!("saved: {}", source_path.display());
                return Ok((
                    Some(source_path.display().to_string()),
                    options_json(Some(source_path)),
                ));
            }
            if matches!(choice.as_str(), "s" | "save") {
                fs::write(&condensed_path, content)
                    .map_err(|e| format!("{}: {e}", condensed_path.display()))?;
                eprintln!("saved: {}", condensed_path.display());
                return Ok((
                    Some(condensed_path.display().to_string()),
                    options_json(Some(&condensed_path)),
                ));
            }
        }
    } else if !json_mode {
        println!(
            "save options: overwrite `{}` (--overwrite) | save condensed `{}` (--save-condensed)",
            source_path.display(),
            condensed_path.display()
        );
    }
    Ok((None, options_json(None)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condensed_path_preserves_extension() {
        assert_eq!(
            condensed_output_path(Path::new("docs/notes.md")),
            PathBuf::from("docs/notes.condensed.md")
        );
        assert_eq!(
            condensed_output_path(Path::new("rules.rhl")),
            PathBuf::from("rules.condensed.rhl")
        );
        assert_eq!(
            condensed_output_path(Path::new("README")),
            PathBuf::from("README.condensed")
        );
    }

    #[test]
    fn a_save_copy_option_writes_the_condensed_file() {
        let dir = std::env::temp_dir().join(format!("rheo-save-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let source = dir.join("doc.txt");
        fs::write(&source, "original\n").unwrap();
        let (saved, options) = offer_or_save_condensed(
            &source,
            "condensed\n",
            &["--save-condensed".to_string()],
            true,
        )
        .expect("save");
        let saved = saved.expect("path");
        assert_eq!(fs::read_to_string(&saved).unwrap(), "condensed\n");
        assert_eq!(fs::read_to_string(&source).unwrap(), "original\n");
        assert!(options["saved"].as_str().is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
