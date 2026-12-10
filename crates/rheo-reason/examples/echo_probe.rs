//! Probe: documented boolean functions whose body is one atom the worded
//! contract grammar maps, and what the checker says about a worded doc.
use std::path::Path;

fn main() {
    let root = std::env::args().nth(1).expect("a directory");
    let mut files = Vec::new();
    let mut stack = vec![Path::new(&root).to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    let mut candidates = 0usize;
    let mut proved_worded = 0usize;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            let rest = trimmed
                .strip_prefix("pub fn ")
                .or_else(|| trimmed.strip_prefix("pub(crate) fn "))
                .or_else(|| trimmed.strip_prefix("fn "));
            let Some(rest) = rest else { continue };
            let Some(name) = rest.split('(').next() else {
                continue;
            };
            if !rest.contains("-> bool") || name.is_empty() {
                continue;
            }
            let doc: Vec<&str> = lines[..at]
                .iter()
                .rev()
                .take_while(|line| line.trim_start().starts_with("///"))
                .copied()
                .collect();
            if doc.is_empty() {
                continue;
            }
            // The body: the next non-empty line joined until the closing brace.
            let mut body = String::new();
            for line in lines.iter().skip(at) {
                body.push_str(line);
                if line.contains('}') && !line.trim_start().starts_with("pub fn") {
                    break;
                }
            }
            let Some(slice) = rheo_reason::code_source::function_slice(&text, name) else {
                continue;
            };
            let one_line = slice
                .split_once('{')
                .map(|(_, body)| body.trim_end_matches('}').trim().to_string())
                .unwrap_or_default();
            let atom = one_line.trim_end_matches(';').trim();
            let mapped = atom.contains(".contains(")
                || atom.contains(".starts_with(")
                || atom.contains(".ends_with(")
                || atom.ends_with(".is_empty()")
                || atom.ends_with(".is_some()");
            if !mapped || one_line.lines().count() != 1 {
                continue;
            }
            candidates += 1;
            // A worded sentence: strip backticks from the atom's spelling.
            let worded = format!("Returns `true` when `{}`.", atom.trim_end_matches(';'));
            let verdict = rheo_reason::contract::check(&worded, &text, name, "probe");
            let echo = rheo_reason::contract::is_echo(&worded, &text, name);
            if matches!(verdict, rheo_reason::contract::Verdict::Satisfied) {
                proved_worded += 1;
                println!("WORDED {}:{} {} echo={} :: {}", file.display(), at + 1, name, echo, atom);
            } else {
                println!("REFUSED {}:{} {} :: {:?} :: {}", file.display(), at + 1, name, verdict, atom);
            }
        }
    }
    println!("candidates={candidates} proved_worded={proved_worded}");
}
