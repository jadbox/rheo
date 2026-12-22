//! Learned program evidence from corpus code listings.
//!
//! A book listing is a first-class code artifact with an exact line span. The
//! same page-form `Filename:` labels and fenced blocks that a reader sees are
//! lifted into synthetic code inputs, and declared Rust API/effect cues pair
//! code lines with nearby prose spans. This module stores no source bodies in
//! a model: callers turn these witnesses into text-free shapes and typed domain
//! facts/laws.

use std::path::Path;

/// One declared Rust API/effect cue. The table is data: adding a Rust surface
/// form is a row, not a new program genre or match arm.
pub(crate) struct RustEffectCue {
    pub surface: &'static str,
    pub api: &'static str,
    pub effect: &'static str,
    pub effect_kind: &'static str,
    pub role: &'static str,
    pub prose: &'static [&'static str],
}

pub(crate) static RUST_EFFECT_CUES: &[RustEffectCue] = &[
    RustEffectCue {
        surface: "env::args",
        api: "env_args",
        effect: "command_line_arguments",
        effect_kind: "input_effect",
        role: "input",
        prose: &["command line arguments"],
    },
    RustEffectCue {
        surface: "env::var",
        api: "env_var",
        effect: "environment_variable",
        effect_kind: "input_effect",
        role: "input",
        prose: &["environment variable", "environment variables"],
    },
    RustEffectCue {
        surface: "read_to_string",
        api: "read_to_string",
        effect: "file_contents",
        effect_kind: "file_effect",
        role: "input",
        prose: &["read the contents", "read a file", "file contents"],
    },
    RustEffectCue {
        surface: "File::open",
        api: "file_open",
        effect: "file_opening",
        effect_kind: "file_effect",
        role: "input",
        prose: &["open the file", "File::open"],
    },
    RustEffectCue {
        surface: "io::stdin",
        api: "io_stdin",
        effect: "standard_input",
        effect_kind: "input_effect",
        role: "input",
        prose: &["standard input", "user input"],
    },
    RustEffectCue {
        surface: "println!",
        api: "println",
        effect: "standard_output",
        effect_kind: "output_effect",
        role: "output",
        prose: &["standard output", "print"],
    },
    RustEffectCue {
        surface: "eprintln!",
        api: "eprintln",
        effect: "standard_error",
        effect_kind: "output_effect",
        role: "output",
        prose: &["standard error", "error messages"],
    },
    RustEffectCue {
        surface: "TcpListener",
        api: "tcp_listener",
        effect: "network_listening",
        effect_kind: "network_effect",
        role: "listen",
        prose: &["listen", "TCP connections"],
    },
    RustEffectCue {
        surface: "thread::spawn",
        api: "thread_spawn",
        effect: "thread_concurrency",
        effect_kind: "concurrency_effect",
        role: "concurrency",
        prose: &["new thread", "threads", "thread"],
    },
    RustEffectCue {
        surface: "ThreadPool",
        api: "thread_pool_use",
        effect: "pooled_concurrency",
        effect_kind: "concurrency_effect",
        role: "concurrency",
        prose: &["thread pool", "threads"],
    },
    RustEffectCue {
        surface: "fs::write",
        api: "fs_write",
        effect: "file_write",
        effect_kind: "file_effect",
        role: "output",
        prose: &["write to a file", "writing a file", "write the contents"],
    },
    RustEffectCue {
        surface: "File::create",
        api: "file_create",
        effect: "file_creation",
        effect_kind: "file_effect",
        role: "output",
        prose: &["create a file", "File::create"],
    },
    RustEffectCue {
        surface: "BufReader",
        api: "buf_reader",
        effect: "buffered_read",
        effect_kind: "file_effect",
        role: "input",
        prose: &["buffered reader", "BufReader"],
    },
    RustEffectCue {
        surface: "BufWriter",
        api: "buf_writer",
        effect: "buffered_write",
        effect_kind: "file_effect",
        role: "output",
        prose: &["buffered writer", "BufWriter"],
    },
    RustEffectCue {
        surface: "HashMap",
        api: "hash_map",
        effect: "hash_map_storage",
        effect_kind: "collection_effect",
        role: "store",
        prose: &["hash map", "HashMap"],
    },
    RustEffectCue {
        surface: "BTreeMap",
        api: "btree_map",
        effect: "ordered_map_storage",
        effect_kind: "collection_effect",
        role: "store",
        prose: &["BTreeMap", "ordered map"],
    },
    RustEffectCue {
        surface: "Vec::new",
        api: "vec_new",
        effect: "vector_storage",
        effect_kind: "collection_effect",
        role: "store",
        prose: &["vector", "Vec::new"],
    },
    RustEffectCue {
        surface: "TcpStream",
        api: "tcp_stream",
        effect: "network_stream",
        effect_kind: "network_effect",
        role: "transport",
        prose: &["TcpStream", "TCP stream"],
    },
    RustEffectCue {
        surface: "Command::new",
        api: "command_new",
        effect: "process_spawn",
        effect_kind: "process_effect",
        role: "exec",
        prose: &["Command::new", "subprocess", "child process"],
    },
    RustEffectCue {
        surface: "Mutex::new",
        api: "mutex_new",
        effect: "mutual_exclusion",
        effect_kind: "concurrency_effect",
        role: "sync",
        prose: &["mutex", "mutual exclusion"],
    },
    RustEffectCue {
        surface: "Arc::new",
        api: "arc_new",
        effect: "atomic_refcount",
        effect_kind: "concurrency_effect",
        role: "sync",
        prose: &["atomic reference", "multiple ownership"],
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodeListing {
    pub path: String,
    pub code: String,
    /// Source line number for each line in `code` (1-based).
    pub line_numbers: Vec<usize>,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EffectWitness {
    pub surface: &'static str,
    pub api: &'static str,
    pub effect: &'static str,
    pub effect_kind: &'static str,
    pub role: &'static str,
    pub code_line: usize,
    pub prose_line: Option<usize>,
    pub prose_name: Option<String>,
}

/// A conservative code-line test for page-form listings. It accepts code
/// punctuation and declaration keywords, never running prose or captions.
fn looks_like_code_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("Listing ")
        || trimmed.starts_with("$ ")
        || trimmed.starts_with("> ")
        || trimmed.starts_with("=== page ")
    {
        return false;
    }
    if trimmed.starts_with("//")
        || trimmed.starts_with("#[")
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
    {
        return true;
    }
    const STARTS: &[&str] = &[
        "use ", "fn ", "pub ", "let ", "const ", "static ", "struct ", "enum ", "impl ", "trait ",
        "mod ", "type ", "if ", "else ", "for ", "while ", "loop ", "loop{", "match ", "return ",
        "where ", "async ", "unsafe ", "extern ", "crate ", "self.", "}", "{", ")", ".", "?",
    ];
    if STARTS.iter().any(|prefix| trimmed.starts_with(prefix)) {
        return true;
    }
    [
        "{", "}", ";", "::", "->", "=>", "=", "!", "#[", "(", ")", "[", "]", "<", ">", "&mut ",
    ]
    .iter()
    .any(|punctuation| trimmed.contains(punctuation))
        && !trimmed.ends_with('.')
}

fn code_path(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('`').trim_matches('"');
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return None;
    }
    let path = Path::new(trimmed);
    (rheo_code::code_reader::adapter_for(path).is_some()).then(|| trimmed.to_string())
}

fn fenced_path(info: &str, lines: &[&str], fence_line: usize) -> Option<String> {
    let info = info.trim();
    if !info.is_empty() {
        if let Some(path) = code_path(info) {
            return Some(path);
        }
        let lower = info.to_ascii_lowercase();
        if matches!(lower.split_whitespace().next(), Some("rust" | "rs")) {
            return Some("snippet.rs".to_string());
        }
        if matches!(
            lower.split_whitespace().next(),
            Some("ts" | "typescript" | "js" | "javascript")
        ) {
            return Some("snippet.ts".to_string());
        }
        if matches!(lower.split_whitespace().next(), Some("py" | "python")) {
            return Some("snippet.py".to_string());
        }
    }
    for previous in lines[..fence_line].iter().rev().take(3) {
        let trimmed = previous.trim();
        if let Some(label) = trimmed.strip_prefix("Filename:") {
            return code_path(label);
        }
        if !trimmed.is_empty() {
            break;
        }
    }
    // Unlabelled Rust-looking fenced blocks still carry a language witness.
    let body = lines
        .iter()
        .skip(fence_line + 1)
        .take_while(|line| !line.trim_start().starts_with("```"))
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    (body.contains("fn main") || body.contains("use std::")).then(|| "snippet.rs".to_string())
}

fn push_listing(out: &mut Vec<CodeListing>, path: String, entries: Vec<(usize, String)>) {
    if entries.is_empty() {
        return;
    }
    let start_line = entries.first().map(|(line, _)| *line).unwrap_or(1);
    let end_line = entries.last().map(|(line, _)| *line).unwrap_or(start_line);
    if out.iter().any(|existing| {
        existing.path == path && existing.start_line <= end_line && start_line <= existing.end_line
    }) {
        return;
    }
    let line_numbers: Vec<usize> = entries.iter().map(|(line, _)| *line).collect();
    let code = entries
        .into_iter()
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join("\n");
    out.push(CodeListing {
        path,
        code,
        line_numbers,
        start_line,
        end_line,
    });
}

/// Extract labeled page-form listings and fenced code blocks from one
/// normalized document. Line numbers are 1-based source lines.
pub(crate) fn code_listings(lines: &[&str]) -> Vec<CodeListing> {
    let mut out = Vec::new();
    // Fenced blocks first. The fence line itself is not part of the code.
    let mut index = 0usize;
    while index < lines.len() {
        let trimmed = lines[index].trim_start();
        if let Some(rest) = trimmed
            .strip_prefix("```")
            .or_else(|| trimmed.strip_prefix("~~~"))
        {
            let fence = &trimmed[..trimmed.len() - rest.len()];
            let info = rest.split_whitespace().next().unwrap_or("");
            let mut body = Vec::new();
            let mut next = index + 1;
            while next < lines.len() && !lines[next].trim_start().starts_with(fence) {
                body.push((next + 1, lines[next].to_string()));
                next += 1;
            }
            if next < lines.len()
                && let Some(path) = fenced_path(info, lines, index)
            {
                push_listing(&mut out, path, body);
            }
            index = next.saturating_add(1);
            continue;
        }
        index += 1;
    }
    // Page-form labels (`Filename: src/main.rs`) in PDF text mirrors.
    let mut index = 0usize;
    while index < lines.len() {
        let trimmed = lines[index].trim();
        let Some(label) = trimmed.strip_prefix("Filename:") else {
            index += 1;
            continue;
        };
        let Some(path) = code_path(label) else {
            index += 1;
            continue;
        };
        let mut entries = Vec::new();
        let mut next = index + 1;
        while next < lines.len() {
            let line = lines[next];
            let candidate = line.trim();
            if candidate.is_empty() || candidate.starts_with("=== page ") {
                next += 1;
                continue;
            }
            if candidate.starts_with("Listing ") || !looks_like_code_line(candidate) {
                break;
            }
            entries.push((next + 1, line.to_string()));
            next += 1;
        }
        if !entries.is_empty() {
            push_listing(&mut out, path, entries);
        }
        index = next.max(index + 1);
    }
    out.sort_by_key(|listing| (listing.start_line, listing.end_line, listing.path.clone()));
    out
}

fn boundary_contains(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut from = 0usize;
    while let Some(at) = haystack[from..].find(needle) {
        let start = from + at;
        let end = start + needle.len();
        let before = haystack[..start].chars().next_back();
        let after = haystack[end..].chars().next();
        let boundary =
            |ch: Option<char>| ch.is_none_or(|ch| !ch.is_ascii_alphanumeric() && ch != '_');
        // A macro name ends with `!`, so the preceding boundary is what
        // prevents `println!` from matching inside `eprintln!`.
        if boundary(before) && boundary(after) {
            return true;
        }
        from = end;
    }
    false
}

fn prose_witness(
    lines: &[&str],
    listing: &CodeListing,
    cue: &RustEffectCue,
) -> Option<(usize, String)> {
    let mut best: Option<(usize, usize, String)> = None;
    let window = 80usize;
    let start = listing.start_line.saturating_sub(window).max(1);
    let end = (listing.end_line + window).min(lines.len());
    if start > end {
        return None;
    }
    for line_no in start..=end {
        if line_no >= listing.start_line && line_no <= listing.end_line {
            continue;
        }
        let text = lines[line_no - 1];
        let lower = text.to_ascii_lowercase();
        let Some(cue_text) = cue
            .prose
            .iter()
            .find(|phrase| lower.contains(&phrase.to_lowercase()))
        else {
            continue;
        };
        let trimmed = text.trim();
        if trimmed.is_empty() || looks_like_code_line(trimmed) {
            continue;
        }
        let distance = if line_no < listing.start_line {
            listing.start_line - line_no
        } else {
            line_no - listing.end_line
        };
        let candidate = (distance, line_no, crate::domain::normalize_id(cue_text));
        if best.as_ref().is_none_or(|current| {
            candidate.0 < current.0 || (candidate.0 == current.0 && candidate.1 < current.1)
        }) {
            best = Some(candidate);
        }
    }
    best.map(|(_, line, name)| (line, name))
}

/// Pair code listing lines with nearby prose spans for the declared Rust
/// API/effect cues. Only witnesses present in the listing are emitted.
pub(crate) fn effect_witnesses(lines: &[&str], listing: &CodeListing) -> Vec<EffectWitness> {
    let mut out: Vec<EffectWitness> = Vec::new();
    let code_lines: Vec<&str> = listing.code.lines().collect();
    for cue in RUST_EFFECT_CUES {
        let Some((position, _)) = code_lines
            .iter()
            .enumerate()
            .find(|(_, line)| boundary_contains(line, cue.surface))
        else {
            continue;
        };
        let code_line = listing
            .line_numbers
            .get(position)
            .copied()
            .unwrap_or(listing.start_line);
        if out
            .iter()
            .any(|existing| existing.code_line == code_line && existing.api == cue.api)
        {
            continue;
        }
        let (prose_line, prose_name) = match prose_witness(lines, listing, cue) {
            Some((line, name)) => (Some(line), Some(name)),
            None => (None, None),
        };
        out.push(EffectWitness {
            surface: cue.surface,
            api: cue.api,
            effect: cue.effect,
            effect_kind: cue.effect_kind,
            role: cue.role,
            code_line,
            prose_line,
            prose_name,
        });
    }
    out
}

pub(crate) fn rust_effect_witnesses(lines: &[&str]) -> Vec<(CodeListing, Vec<EffectWitness>)> {
    let mut out = Vec::new();
    for listing in code_listings(lines) {
        if !listing.path.ends_with(".rs") {
            continue;
        }
        let witnesses = effect_witnesses(lines, &listing);
        if !witnesses.is_empty() {
            out.push((listing, witnesses));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listing_extraction_keeps_page_form_line_spans_and_skips_prose() {
        let text = "Intro prose.\n=== page 1 ===\nFilename: src/main.rs\nuse std::env;\nfn main() {\nlet args = env::args().collect();\n}\nListing 1-1: reads arguments.\nMore prose.\n";
        let lines: Vec<&str> = text.lines().collect();
        let listings = code_listings(&lines);
        assert_eq!(listings.len(), 1);
        assert_eq!(listings[0].path, "src/main.rs");
        assert_eq!(listings[0].start_line, 4);
        assert_eq!(listings[0].line_numbers, vec![4, 5, 6, 7]);
        assert!(listings[0].code.contains("env::args"));
        let witnesses = effect_witnesses(&lines, &listings[0]);
        assert!(
            witnesses
                .iter()
                .any(|w| w.api == "env_args" && w.code_line == 6)
        );
        assert!(witnesses.iter().all(|w| w.prose_line.is_none()));
    }

    #[test]
    fn prose_pairing_finds_nearby_explanation_line() {
        let text = "The program reads command line arguments for its input.\nFilename: src/main.rs\nfn main() {\nlet args = env::args().collect();\n}\nListing 1-1: arguments.\n";
        let lines: Vec<&str> = text.lines().collect();
        let listing = code_listings(&lines).into_iter().next().unwrap();
        let witnesses = effect_witnesses(&lines, &listing);
        let args = witnesses.iter().find(|w| w.api == "env_args").unwrap();
        assert_eq!(args.prose_line, Some(1));
        assert_eq!(args.prose_name.as_deref(), Some("command_line_arguments"));
    }

    #[test]
    fn eprintln_is_not_matched_as_println() {
        let text = "Error details go to standard error.\nFilename: src/main.rs\nfn main() {\neprintln!(\"boom\");\n}\n";
        let lines: Vec<&str> = text.lines().collect();
        let listing = code_listings(&lines).into_iter().next().unwrap();
        let witnesses = effect_witnesses(&lines, &listing);
        assert!(witnesses.iter().any(|w| w.api == "eprintln"));
        assert!(!witnesses.iter().any(|w| w.api == "println"));
    }

    #[test]
    fn fenced_rust_block_is_a_listing() {
        let text = "# Example\n\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\n";
        let lines: Vec<&str> = text.lines().collect();
        let listings = code_listings(&lines);
        assert_eq!(listings.len(), 1);
        assert_eq!(listings[0].path, "snippet.rs");
        assert!(listings[0].line_numbers.contains(&4));
        let witnesses = effect_witnesses(&lines, &listings[0]);
        assert!(witnesses.iter().any(|w| w.api == "println"));
    }

    #[test]
    fn expanded_rust_stdlib_cues_witness_collections_io_process_and_sync() {
        let text = "We store counts in a hash map and protect state with a mutex.\n```rust\nfn main() {\n    let map = HashMap::new();\n    let shared = Arc::new(Mutex::new(map));\n    let _ = fs::write(\"out.txt\", \"ok\");\n    let _ = Command::new(\"ls\");\n}\n```\n";
        let lines: Vec<&str> = text.lines().collect();
        let listings = code_listings(&lines);
        let witnesses = effect_witnesses(&lines, &listings[0]);
        for api in [
            "hash_map",
            "arc_new",
            "mutex_new",
            "fs_write",
            "command_new",
        ] {
            assert!(
                witnesses.iter().any(|w| w.api == api),
                "missing cue {api}: {witnesses:?}"
            );
        }
        let hash_map = witnesses.iter().find(|w| w.api == "hash_map").unwrap();
        assert_eq!(hash_map.role, "store");
        assert_eq!(hash_map.prose_line, Some(1));
    }
}
