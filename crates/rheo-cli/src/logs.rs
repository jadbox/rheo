//! `rheo logs tail [PATTERN] [-f]`: read today's trace log, optionally filter
//! by substring, and follow appended events.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::process::ExitCode;
use std::time::Duration;

pub(crate) fn logs_command(args: &[String]) -> Result<ExitCode, String> {
    let Some(sub) = args.first().map(String::as_str) else {
        print_usage();
        return Ok(ExitCode::SUCCESS);
    };
    if matches!(sub, "-h" | "--help") {
        print_usage();
        return Ok(ExitCode::SUCCESS);
    }
    if sub != "tail" {
        return Err(format!(
            "logs: unknown subcommand `{sub}`; use `rheo logs tail [PATTERN] [-f]`"
        ));
    }
    let mut pattern: Option<String> = None;
    let mut follow = false;
    for arg in &args[1..] {
        match arg.as_str() {
            "-f" | "--follow" => follow = true,
            "-h" | "--help" => {
                print_usage();
                return Ok(ExitCode::SUCCESS);
            }
            other if other.starts_with('-') => {
                return Err(format!("logs tail: unknown option `{other}`"));
            }
            other => {
                if pattern.is_some() {
                    return Err("logs tail accepts at most one match pattern".to_string());
                }
                pattern = Some(other.to_string());
            }
        }
    }
    if rheo_host::trace::dir().is_none() {
        return Err("trace logging is disabled (RHEO_TRACE_LOG=0)".to_string());
    }
    let Some(path) = rheo_host::trace::today_path() else {
        return Ok(ExitCode::SUCCESS);
    };
    if !follow {
        match std::fs::read_to_string(&path) {
            Ok(text) => print_lines(&text, pattern.as_deref()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("{}: {error}", path.display())),
        }
        return Ok(ExitCode::SUCCESS);
    }
    follow_path(path, pattern.as_deref())?;
    Ok(ExitCode::SUCCESS)
}

fn print_usage() {
    println!(
        "usage: rheo logs tail [PATTERN] [-f]\n\
         \n\
         Print today's trace log (JSONL), optionally filtering lines containing\n\
         PATTERN. `-f` follows appended trace events; an empty day is silent.\n\
         Trace directory: $RHEO_TRACE_LOG (default ~/.cache/rheo/trace)."
    );
}

fn matches(line: &str, pattern: Option<&str>) -> bool {
    pattern.is_none_or(|pattern| line.contains(pattern))
}

fn print_lines(text: &str, pattern: Option<&str>) {
    for line in text.lines() {
        if matches(line, pattern) {
            println!("{line}");
        }
    }
}

fn follow_path(path: std::path::PathBuf, pattern: Option<&str>) -> Result<(), String> {
    let mut current = path;
    let mut reader: Option<File> = None;
    let mut offset = 0u64;
    if let Ok(mut file) = File::open(&current) {
        let mut text = String::new();
        if file.read_to_string(&mut text).is_ok() {
            print_lines(&text, pattern);
            let _ = std::io::stdout().flush();
        }
        offset = file.stream_position().unwrap_or(0);
        reader = Some(file);
    }
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let Some(today) = rheo_host::trace::today_path() else {
            return Ok(());
        };
        if today != current {
            current = today;
            offset = 0;
            pending.clear();
            reader = File::open(&current).ok();
        } else if reader.is_none() {
            reader = File::open(&current).ok();
            offset = 0;
            pending.clear();
        }
        if let Some(file) = reader.as_mut() {
            let len = file.metadata().map(|meta| meta.len()).unwrap_or(0);
            if len < offset {
                offset = 0;
                pending.clear();
            }
            if len > offset {
                file.seek(SeekFrom::Start(offset))
                    .map_err(|error| error.to_string())?;
                let mut chunk = Vec::new();
                std::io::Read::take(&mut *file, len - offset)
                    .read_to_end(&mut chunk)
                    .map_err(|error| error.to_string())?;
                offset += chunk.len() as u64;
                pending.extend_from_slice(&chunk);
                while let Some(at) = pending.iter().position(|byte| *byte == b'\n') {
                    let line_bytes: Vec<u8> = pending.drain(..=at).collect();
                    let line = String::from_utf8_lossy(&line_bytes[..line_bytes.len() - 1]);
                    if matches(&line, pattern) {
                        println!("{line}");
                        let _ = std::io::stdout().flush();
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_matches_request_text_substrings() {
        let line = r#"{"method":"tools/call","params":{"name":"ask","arguments":{"question":"hello cats"}}}"#;
        assert!(matches(line, None));
        assert!(matches(line, Some("hello cats")));
        assert!(matches(line, Some("tools/call")));
        assert!(!matches(line, Some("missing")));
    }

}
