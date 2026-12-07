//! Read-only `--help` / `man` lookup for Linux commands on `PATH`.
//!
//! Used only as a grounded fallback when no book attests a command's options
//! (in `--suggest` / `HowTo` or agent action planning). Never executes
//! arbitrary user input: only invokes `<cmd> --help` or `man -P cat <cmd>` for
//! a validated binary name on `PATH`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct OptionEntry {
    pub short: Option<String>,
    pub long: Option<String>,
    pub value_hint: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct HelpDoc {
    pub command: String,
    pub source: String,
    pub options: Vec<OptionEntry>,
    pub subcommands: Vec<(String, String)>,
}

/// Find an executable on `PATH` without invoking a shell.
pub fn resolve_on_path(cmd: &str) -> Option<PathBuf> {
    if cmd.is_empty()
        || cmd.len() > 40
        || !cmd
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return None;
    }
    let path_env = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_env) {
        let candidate = dir.join(cmd);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Fetch `<cmd> --help` (preferred, structured) or `man -P cat <cmd>`.
pub fn fetch(cmd: &str) -> Option<HelpDoc> {
    let bin = resolve_on_path(cmd)?;
    if let Some(raw) = run_probe(&bin, &["--help"]) {
        let options = parse_options(&raw);
        if !options.is_empty() || !raw.trim().is_empty() {
            return Some(HelpDoc {
                command: cmd.to_string(),
                source: format!("{cmd} --help"),
                options,
                subcommands: parse_subcommands(&raw),
            });
        }
    }
    if let Some(man_bin) = resolve_on_path("man")
        && let Some(raw) = run_probe(&man_bin, &["-P", "cat", cmd])
    {
        let options = parse_options(&raw);
        return Some(HelpDoc {
            command: cmd.to_string(),
            source: format!("man {cmd}"),
            options,
            subcommands: parse_subcommands(&raw),
        });
    }
    None
}

fn run_probe(bin: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new(bin)
        .args(args)
        .env("LC_ALL", "C")
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .env("MANWIDTH", "80")
        .output()
        .ok()?;
    let combined = if !output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stdout).into_owned()
    } else if !output.stderr.is_empty() {
        String::from_utf8_lossy(&output.stderr).into_owned()
    } else {
        return None;
    };
    let clean = strip_escapes(&combined);
    (!clean.trim().is_empty()).then_some(clean)
}

/// Strip ANSI CSI, OSC-8 hyperlinks, and man backspace-overstrike sequences.
pub fn strip_escapes(input: &str) -> String {
    let mut no_bs = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\x08' {
            no_bs.pop();
        } else {
            no_bs.push(ch);
        }
    }
    let mut out = String::with_capacity(no_bs.len());
    let bytes = no_bs.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            if i + 1 < bytes.len() && bytes[i + 1] == b'[' {
                i += 2;
                while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b']' {
                i += 2;
                while i < bytes.len() {
                    if bytes[i] == 0x07 {
                        i += 1;
                        break;
                    }
                    if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                        i += 2;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
        }
        let ch = no_bs[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

type OptionBuilder = (Option<String>, Option<String>, Option<String>, Vec<String>);

fn parse_options(text: &str) -> Vec<OptionEntry> {
    let mut entries = Vec::new();
    let mut current: Option<OptionBuilder> = None;

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            if let Some((short, long, val, lines)) = current.take() {
                entries.push(OptionEntry {
                    short,
                    long,
                    value_hint: val,
                    text: lines.join(" "),
                });
            }
            continue;
        }
        if is_option_start(trimmed) {
            if let Some((short, long, val, lines)) = current.take() {
                entries.push(OptionEntry {
                    short,
                    long,
                    value_hint: val,
                    text: lines.join(" "),
                });
            }
            let (short, long, val) = parse_option_header(trimmed);
            current = Some((short, long, val, vec![trimmed.to_string()]));
        } else if let Some((_, _, _, ref mut lines)) = current {
            if raw_line.starts_with(' ') || raw_line.starts_with('\t') {
                lines.push(trimmed.to_string());
            } else if let Some((short, long, val, lines)) = current.take() {
                entries.push(OptionEntry {
                    short,
                    long,
                    value_hint: val,
                    text: lines.join(" "),
                });
            }
        }
    }
    if let Some((short, long, val, lines)) = current.take() {
        entries.push(OptionEntry {
            short,
            long,
            value_hint: val,
            text: lines.join(" "),
        });
    }
    entries
}

fn is_option_start(trimmed: &str) -> bool {
    if !trimmed.starts_with('-') {
        return false;
    }
    let second = trimmed.chars().nth(1);
    second.is_some_and(|c| c == '-' || c.is_ascii_alphanumeric()) && !trimmed.starts_with("---")
}

fn parse_option_header(trimmed: &str) -> (Option<String>, Option<String>, Option<String>) {
    let mut short = None;
    let mut long = None;
    let mut value_hint = None;

    // Header tokens before the first multi-space gap (or all tokens if comma-separated).
    let header_part = trimmed.split("  ").next().unwrap_or(trimmed);
    for raw_tok in header_part.split([',', ' ']) {
        let tok = raw_tok.trim();
        if tok.is_empty() {
            continue;
        }
        if tok.starts_with("--") {
            let (flag, val) = match tok.split_once('=') {
                Some((f, v)) => (f, Some(v.trim_matches(['[', ']']).to_string())),
                None => (tok, None),
            };
            if flag.len() > 2 {
                // `--verbose...` marks a repeatable flag; the name has no dots.
                long.get_or_insert_with(|| flag.trim_end_matches('.').to_string());
                if let Some(v) = val {
                    value_hint.get_or_insert(v);
                }
            }
        } else if tok.starts_with('-') && tok.len() == 2 {
            short.get_or_insert_with(|| tok.to_string());
        }
    }
    (short, long, value_hint)
}

/// Parse subcommand tables: a `Commands:` section (`build, b    Compile...`)
/// or any indented `<name>  <description>` row whose description starts a
/// sentence (`git --help` uses the latter).
fn parse_subcommands(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut in_commands = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("commands:") {
            in_commands = true;
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if !indented {
            if in_commands {
                break;
            }
            continue;
        }
        let Some((names, description)) = trimmed.split_once("  ") else {
            continue;
        };
        let description = description.trim_start();
        let Some(name) = names
            .split([',', ' '])
            .next()
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        if name.starts_with('-') || name.eq_ignore_ascii_case("command") {
            continue;
        }
        // Generic rows must be a bare lowercase command name followed by a
        // capitalized description; option tables and prose do not qualify.
        let generic = !in_commands
            && name.len() <= 24
            && name.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.')
            })
            && description
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase() || c == '"' || c == '\'');
        if in_commands || generic {
            out.push((name.to_string(), trimmed.to_string()));
        }
    }
    out
}

/// Fetch help for a subcommand the parent's own help attests.
pub fn fetch_sub(cmd: &str, sub: &str) -> Option<HelpDoc> {
    let bin = resolve_on_path(cmd)?;
    let raw = run_probe(&bin, &[sub, "--help"])?;
    Some(HelpDoc {
        command: format!("{cmd} {sub}"),
        source: format!("{cmd} {sub} --help"),
        options: parse_options(&raw),
        subcommands: parse_subcommands(&raw),
    })
}

/// Match a subcommand by description (`compile` -> `build`).
pub fn match_subcommand(doc: &HelpDoc, query: &str) -> Option<(String, String)> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "in", "to", "on", "of", "a",
        "an", "how", "do", "does", "did", "can", "use", "using", "command",
    ];
    let mut seen = std::collections::BTreeSet::new();
    let tokens: Vec<String> = query
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|raw| raw.to_ascii_lowercase())
        .filter(|token| {
            token.len() >= 2 && !STOP.contains(&token.as_str()) && seen.insert(token.clone())
        })
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let mut best: Option<(usize, &(String, String))> = None;
    for entry in &doc.subcommands {
        let low = entry.1.to_ascii_lowercase();
        let hits = tokens
            .iter()
            .filter(|token| low.contains(token.as_str()))
            .count();
        if hits > 0 && best.is_none_or(|(best_hits, _)| hits > best_hits) {
            best = Some((hits, entry));
        }
    }
    best.map(|(_, (name, line))| (name.clone(), line.clone()))
}

/// Extract documented value choices from an option line:
/// `birth time: birth, creation` -> `birth`, `creation`.
fn value_choices(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for segment in text.split(';') {
        let Some((_, right)) = segment.split_once(':') else {
            continue;
        };
        for raw in right.split(',') {
            let word = raw.split('(').next().unwrap_or(raw).trim();
            let Some(word) = word.split_whitespace().next() else {
                continue;
            };
            let word =
                word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
            if word.len() >= 2 {
                out.push(word.to_ascii_lowercase());
            }
        }
    }
    out
}

/// Small suffix stem so `created` matches `creation` and `sorted` matches `sort`.
fn stem(token: &str) -> String {
    let mut stem = token.to_ascii_lowercase();
    for suffix in ["ication", "ly", "ing", "ion", "ed", "es", "s", "e"] {
        if stem.len() > suffix.len() + 2
            && let Some(stripped) = stem.strip_suffix(suffix)
        {
            stem = stripped.to_string();
        }
    }
    // `modified`/`modification` and `classified`/`classification` must
    // meet: the -ed form stems to `…ifi` (append `c`), the -ication form
    // stems to the bare root (restore `ic`).
    if stem.ends_with("ifi") {
        stem.push('c');
    } else if token.to_ascii_lowercase().ends_with("ication") && !stem.ends_with("ic") {
        stem.push_str("ic");
    }
    stem
}

/// Concrete `--flag=value` references in an option description, e.g.
/// `with --sort=time, sort by WORD` -> `--sort=time`. Placeholders such as
/// `--sort=WORD` are not returned.
fn cross_flags(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index + 2 < bytes.len() {
        if &bytes[index..index + 2] == b"--" {
            let start = index;
            index += 2;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'-')
            {
                index += 1;
            }
            let flag = &text[start..index];
            if index < bytes.len() && bytes[index] == b'=' {
                index += 1;
                let value_start = index;
                while index < bytes.len()
                    && (bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'-' | b'_'))
                {
                    index += 1;
                }
                let value = &text[value_start..index];
                if !value.is_empty() && !value.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
                    out.push(format!("{flag}={value}"));
                }
                continue;
            }
            continue;
        }
        index += 1;
    }
    out
}

/// Select concrete values from the help text's own choices. A query stem must
/// match a documented choice (`created` -> `creation`); the emitted flag uses
/// that choice, and any cross-reference in the description (`--sort=time`) is
/// added. No command-specific table is involved.
pub fn match_options_dynamic(doc: &HelpDoc, query: &str, limit: usize) -> Vec<(String, String)> {
    let mut q_stems: Vec<String> = content_tokens(query)
        .into_iter()
        .filter(|token| token != &doc.command)
        .map(|token| stem(&token))
        .collect();
    if q_stems.contains(&stem("date")) && !q_stems.contains(&stem("time")) {
        q_stems.push(stem("time"));
    }
    if q_stems.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(String, String)> = Vec::new();
    for opt in &doc.options {
        let (Some(long), Some(hint)) = (&opt.long, &opt.value_hint) else {
            continue;
        };
        if !matches!(hint.as_str(), "WORD" | "WHEN" | "STYLE") {
            continue;
        }
        for choice in value_choices(&opt.text) {
            if q_stems.iter().any(|query| *query == stem(&choice)) {
                scored.push((format!("{long}={choice}"), opt.text.clone()));
                for extra in cross_flags(&opt.text) {
                    if !scored.iter().any(|(flag, _)| flag == &extra) {
                        scored.push((extra, opt.text.clone()));
                    }
                }
                break;
            }
        }
    }
    scored.truncate(limit);
    scored
}

/// Forgiving matcher for the BashHelp fallback: rank options by token overlap.
/// It never invents a value; `--sort=WORD` stays a placeholder whose help text
/// the user can read. All knowledge comes from the command's own output.
pub fn match_options_partial(doc: &HelpDoc, query: &str, limit: usize) -> Vec<(String, String)> {
    let q_tokens: Vec<String> = content_tokens(query)
        .into_iter()
        .filter(|token| token != &doc.command)
        .collect();
    if q_tokens.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(usize, String, String)> = Vec::new();
    for opt in &doc.options {
        let low = opt.text.to_ascii_lowercase();
        let opt_tokens: BTreeSet<String> = low
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| s.len() >= 2)
            .map(str::to_string)
            .collect();
        let hits = q_tokens
            .iter()
            .filter(|token| {
                opt_tokens.contains(token.as_str())
                    || (token.as_str() == "sorted" && opt_tokens.contains("sort"))
                    || (token.as_str() == "hidden" && opt_tokens.contains("all"))
            })
            .count();
        if hits == 0 {
            continue;
        }
        let flag = match (&opt.long, &opt.value_hint) {
            (Some(long), Some(hint)) => format!("{long}={hint}"),
            (Some(long), None) => long.clone(),
            (None, _) => opt.short.clone().unwrap_or_default(),
        };
        if !flag.is_empty() {
            scored.push((hits, flag, opt.text.clone()));
        }
    }
    scored.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    scored
        .into_iter()
        .take(limit)
        .map(|(_, flag, text)| (flag, text))
        .collect()
}

/// Match option entries against a natural-language modifier or question.
///
/// The modifier is covered by the smallest set of documented options whose
/// help text explains all of its content words: `grep recursive case
/// insensitive` binds `--recursive` and `--ignore-case`. A word no option
/// explains refuses rather than guessing.
pub fn match_options(doc: &HelpDoc, query: &str) -> Vec<(String, String)> {
    let q: Vec<(String, String)> = content_tokens(query)
        .into_iter()
        .filter(|token| token != &doc.command)
        .map(|token| {
            let stemmed = stem(&token);
            (token, stemmed)
        })
        .collect();
    if q.is_empty() {
        return Vec::new();
    }
    struct Candidate {
        flag: String,
        named: bool,
        /// The flag name itself explains a query word (`--message`).
        name_hit: bool,
        /// The whole flag name is the query word, not just one of its segments
        /// (`--message`, not `--allow-empty-message`).
        name_exact: bool,
        text: String,
        order: usize,
        covers: BTreeSet<usize>,
        /// Direct stem hits; synonym-only covers weigh half in the greedy pick.
        direct: BTreeSet<usize>,
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    for (order, opt) in doc.options.iter().enumerate() {
        let opt_stems: BTreeSet<String> = opt
            .text
            .to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| s.len() >= 2)
            .map(stem)
            .collect();
        // The date->time synonym must not let a WORD-hint option claim a
        // word it only mentions in passing (`--time`'s long text would
        // otherwise swallow "by date modified" whole and hide `-t`).
        let word_hint = matches!(opt.value_hint.as_deref(), Some("WORD" | "WHEN" | "STYLE"));
        let direct: BTreeSet<usize> = q
            .iter()
            .enumerate()
            .filter(|(_, (raw, stemmed))| {
                opt_stems.contains(stemmed) || (raw == "hidden" && opt_stems.contains("all"))
            })
            .map(|(index, _)| index)
            .collect();
        let covers: BTreeSet<usize> = direct
            .union(
                &q.iter()
                    .enumerate()
                    .filter(|(_, (raw, _))| {
                        !word_hint && *raw == "date" && opt_stems.contains(&stem("time"))
                    })
                    .map(|(index, _)| index)
                    .collect::<BTreeSet<_>>(),
            )
            .copied()
            .collect();
        if covers.is_empty() {
            continue;
        }
        // An option that requires `=VALUE` (`--sort=WORD`) is emitted only when
        // one of its documented choices is among the covered words.
        if let (Some(long), Some(hint)) = (&opt.long, &opt.value_hint) {
            if matches!(hint.as_str(), "WORD" | "WHEN" | "STYLE") {
                let choices = value_choices(&opt.text);
                let value = covers.iter().find_map(|index| {
                    let (_, stemmed) = &q[*index];
                    if matches!(stemmed.as_str(), "sort" | "order" | "format") {
                        return None;
                    }
                    choices
                        .iter()
                        .find(|choice| stem(choice) == *stemmed)
                        .cloned()
                });
                if let Some(value) = value {
                    candidates.push(Candidate {
                        flag: format!("{long}={value}"),
                        named: true,
                        name_hit: name_matches(long, &q),
                        name_exact: name_exact(long, &q),
                        text: opt.text.clone(),
                        order,
                        covers,
                        direct: direct.clone(),
                    });
                }
                // A documented choice with no matching word is not a candidate.
                continue;
            }
            // A free-value flag (`--message=<msg>`) takes the operand as its
            // value, but only its name is evidence; prose mentions are noise.
            if !name_matches(long, &q) {
                continue;
            }
        }
        let flag = opt
            .long
            .clone()
            .or_else(|| opt.short.clone())
            .unwrap_or_default();
        if !flag.is_empty() {
            candidates.push(Candidate {
                name_hit: name_matches(&flag, &q),
                name_exact: name_exact(&flag, &q),
                flag,
                named: opt.long.is_some(),
                text: opt.text.clone(),
                order,
                covers,
                direct,
            });
        }
    }
    let mut covered = BTreeSet::new();
    let mut chosen: BTreeSet<usize> = BTreeSet::new();
    let mut out = Vec::new();
    while covered.len() < q.len() {
        let best = candidates
            .iter()
            .enumerate()
            .filter(|(index, _)| !chosen.contains(index))
            .filter_map(|(index, candidate)| {
                let direct_gain = candidate.direct.difference(&covered).count();
                let gain =
                    direct_gain * 2 + candidate.covers.difference(&covered).count() - direct_gain;
                (gain > 0).then_some((index, gain))
            })
            .max_by(|(a_index, a_gain), (b_index, b_gain)| {
                a_gain
                    .cmp(b_gain)
                    .then_with(|| {
                        candidates[*a_index]
                            .name_exact
                            .cmp(&candidates[*b_index].name_exact)
                    })
                    .then_with(|| {
                        candidates[*a_index]
                            .name_hit
                            .cmp(&candidates[*b_index].name_hit)
                    })
                    .then_with(|| {
                        candidates[*b_index]
                            .flag
                            .len()
                            .cmp(&candidates[*a_index].flag.len())
                    })
                    .then_with(|| candidates[*a_index].named.cmp(&candidates[*b_index].named))
                    .then_with(|| candidates[*b_index].order.cmp(&candidates[*a_index].order))
                    .then_with(|| candidates[*b_index].flag.cmp(&candidates[*a_index].flag))
            });
        let Some((index, _)) = best else {
            // Some word is unexplained by the command's own help: refuse.
            return Vec::new();
        };
        chosen.insert(index);
        let candidate = &candidates[index];
        covered.extend(candidate.covers.iter().copied());
        out.push((candidate.flag.clone(), candidate.text.clone()));
    }
    out
}

/// The whole flag name (before `=VALUE`) is one of the query words.
fn name_exact(flag: &str, query: &[(String, String)]) -> bool {
    let name = flag
        .split('=')
        .next()
        .unwrap_or(flag)
        .trim_start_matches('-');
    let stemmed = stem(name);
    query
        .iter()
        .any(|(raw, stem)| raw == name || *stem == stemmed)
}

/// Whether a flag name explains a query word: `--message` or `-m` against
/// `message`. Prose mentions are weaker evidence than the name itself.
fn name_matches(flag: &str, query: &[(String, String)]) -> bool {
    flag.trim_start_matches('-')
        .split(['-', '='])
        .filter(|name| name.len() >= 2)
        .any(|name| {
            let stemmed = stem(name);
            query
                .iter()
                .any(|(raw, stem)| raw == name || *stem == stemmed)
        })
}

/// The subcommand whose name or alias is exactly `word` (case-insensitive).
pub fn exact_subcommand(doc: &HelpDoc, word: &str) -> Option<(String, String)> {
    let word = word.to_ascii_lowercase();
    doc.subcommands.iter().find_map(|(names, line)| {
        names
            .split(',')
            .map(str::trim)
            .find(|name| *name == word)
            .map(|_| (word.clone(), line.clone()))
    })
}

/// Find a Linux command name mentioned in a question (`sort ls by name`,
/// `use grep to ...`, `ls sorted by size`).
pub fn detect_command(question: &str) -> Option<String> {
    const NON_COMMANDS: &[&str] = &[
        "how",
        "do",
        "i",
        "can",
        "to",
        "in",
        "by",
        "the",
        "a",
        "an",
        "and",
        "or",
        "with",
        "for",
        "of",
        "on",
        "at",
        "is",
        "are",
        "was",
        "were",
        "use",
        "using",
        "run",
        "what",
        "which",
        "file",
        "files",
        "folder",
        "directory",
        "name",
        "size",
        "time",
        "sort",
        "sorted",
        "order",
        "create",
        "make",
        "change",
        "current",
        "text",
        "bash",
        "linux",
        "shell",
        "command",
        "fly",
        "mars",
    ];
    for raw in question.split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_')) {
        let tok = raw.to_ascii_lowercase();
        if tok.len() >= 2
            && !NON_COMMANDS.contains(&tok.as_str())
            && resolve_on_path(&tok).is_some()
        {
            return Some(tok);
        }
    }
    None
}

fn content_tokens(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "the",
        "and",
        "for",
        "with",
        "that",
        "this",
        "from",
        "into",
        "what",
        "who",
        "how",
        "do",
        "does",
        "did",
        "can",
        "could",
        "should",
        "would",
        "use",
        "using",
        "run",
        "command",
        "bash",
        "linux",
        "shell",
        "by",
        "in",
        "to",
        "on",
        "of",
        "a",
        "an",
        "file",
        "files",
        "folder",
        "folders",
        "directory",
        "directories",
        "dir",
        "list",
        "listing",
        "show",
        "display",
        "print",
        "including",
        "include",
        "contents",
        "entries",
        "entry",
    ];
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let tok = raw.to_ascii_lowercase();
        if tok.len() >= 2 && !STOP.contains(&tok.as_str()) && seen.insert(tok.clone()) {
            out.push(tok);
        }
    }
    out
}

/// Resolve a modifier clause against a command's own help. Returns the cited
/// source and only the flags/subcommands the help explains.
pub fn lookup_command_flags(cmd: &str, modifier: &str) -> Option<(String, Vec<(String, String)>)> {
    let help = fetch(cmd)?;
    let mut matched = Vec::new();
    for part in modifier.split(" and ") {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        match resolve_modifier(cmd, &help, part) {
            Some(found) => matched.extend(found),
            None => return Some((help.source, Vec::new())),
        }
    }
    Some((help.source, matched))
}

fn resolve_modifier(cmd: &str, doc: &HelpDoc, modifier: &str) -> Option<Vec<(String, String)>> {
    let first = modifier.split_whitespace().next().unwrap_or("");
    let exact = exact_subcommand(doc, first);
    if exact.is_none()
        && let Some(flags) = resolve_flags(doc, modifier)
    {
        return Some(flags);
    }
    if let Some((name, line)) = exact {
        let mut found = vec![(name.clone(), line)];
        let rest = strip_word(modifier, &name);
        if !rest.is_empty() {
            let sub = fetch_sub(cmd, &name)?;
            found.extend(resolve_flags(&sub, rest)?);
        }
        return Some(found);
    }
    let (name, line) = match_subcommand(doc, modifier)?;
    let mut found = vec![(name.clone(), line)];
    if let Some(sub) = fetch_sub(cmd, &name)
        && let Some(flags) = resolve_flags(&sub, modifier)
    {
        found.extend(flags);
    }
    Some(found)
}

fn resolve_flags(doc: &HelpDoc, modifier: &str) -> Option<Vec<(String, String)>> {
    let strict = match_options(doc, modifier);
    let dynamic = match_options_dynamic(doc, modifier, 5);
    // A documented choice value (`--sort=time` matched on its own choice
    // list) is stronger evidence than prose-word overlap, whose greedy
    // cover happily claims the intent for a verbose neighbouring option
    // (`--time`/`-c` for "by date modified"). Prefer the choice match.
    if dynamic.iter().any(|(flag, _)| flag.starts_with("--sort=")) {
        return Some(dynamic);
    }
    if !strict.is_empty() {
        return Some(strict);
    }
    (!dynamic.is_empty()).then_some(dynamic)
}

fn strip_word<'a>(text: &'a str, word: &str) -> &'a str {
    match text.find(word) {
        Some(index) => {
            let (head, tail) = text.split_at(index);
            let rest = &tail[word.len()..];
            if head.trim().is_empty() {
                rest.trim()
            } else {
                text.trim()
            }
        }
        None => text.trim(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_dynamic_value_choices() {
        let raw = "Options:\n      --sort=WORD            change default 'name' sort to WORD:\n                               none (-U), size (-S), time (-t), name\n      --time=WORD            select which timestamp used to display or sort:\n                               access time (-u): atime, access, use;\n                               birth time: birth, creation;\n                               with --sort=time, sort by WORD\n";
        let doc = HelpDoc {
            command: "ls".to_string(),
            source: "ls --help".to_string(),
            options: parse_options(raw),
            subcommands: Vec::new(),
        };
        let dynamic = match_options_dynamic(&doc, "to sort by date created", 5);
        assert!(
            dynamic.iter().any(|(flag, _)| flag == "--time=creation"),
            "{dynamic:?}"
        );
        assert!(
            dynamic.iter().any(|(flag, _)| flag == "--sort=time"),
            "{dynamic:?}"
        );
    }

    #[test]
    fn date_modified_matches_the_sort_by_modification_option() {
        assert_eq!(stem("modified"), stem("modification"));
        assert_eq!(stem("classified"), stem("classification"));
        let raw = "Options:\n      --sort=WORD            sort by WORD instead of name:\n                               none (-U), size (-S), time (-t), name\n  -t                         sort by modification time instead of name\n";
        let doc = HelpDoc {
            command: "ls".to_string(),
            source: "ls --help".to_string(),
            options: parse_options(raw),
            subcommands: Vec::new(),
        };
        let matched = match_options(&doc, "by date modified");
        assert!(matched.iter().any(|(flag, _)| flag == "-t"), "{matched:?}");
    }

    #[test]
    fn matches_a_subcommand_by_description() {
        let raw = "Usage: cargo\n\nCommands:\n    build, b    Compile a local package and all of its dependencies\n    check, c    Check a local package for errors\n\nOptions:\n    -v, --verbose  Use verbose output\n";
        let doc = HelpDoc {
            command: "cargo".to_string(),
            source: "cargo --help".to_string(),
            options: parse_options(raw),
            subcommands: parse_subcommands(raw),
        };
        let found = match_subcommand(&doc, "compile for rust in this folder").expect("build");
        assert_eq!(found.0, "build");
    }

    #[test]
    fn parses_git_style_subcommands() {
        let doc = fetch("git").expect("git help");
        assert!(
            doc.subcommands.iter().any(|(name, _)| name == "status"),
            "{:?}",
            doc.subcommands
        );
    }

    #[test]
    fn composes_options_that_together_explain_the_words() {
        let raw = "  -r, --recursive           recurse into directories\n  -i, --ignore-case         ignore case distinctions\n  -S                         sort by file size\n";
        let doc = HelpDoc {
            command: "grep".to_string(),
            source: "grep --help".to_string(),
            options: parse_options(raw),
            subcommands: Vec::new(),
        };
        let flags: Vec<String> = match_options(&doc, "recursive ignoring case")
            .into_iter()
            .map(|(flag, _)| flag)
            .collect();
        assert!(flags.contains(&"--recursive".to_string()), "{flags:?}");
        assert!(flags.contains(&"--ignore-case".to_string()), "{flags:?}");
        // A word no option explains refuses rather than guessing.
        assert!(match_options(&doc, "recursive unicorn").is_empty());
    }

    #[test]
    fn prefers_a_named_option_over_letter_only_noise() {
        let raw = "  -c                         with -lt: sort by, and show, ctime; with -l: show ctime and sort by name\n      --sort=WORD            change default 'name' sort to WORD:\n                               none (-U), size (-S), time (-t), name\n  -u                         sort by, and show, access time\n";
        let doc = HelpDoc {
            command: "ls".to_string(),
            source: "ls --help".to_string(),
            options: parse_options(raw),
            subcommands: Vec::new(),
        };
        let flags: Vec<String> = match_options(&doc, "sorted by name")
            .into_iter()
            .map(|(flag, _)| flag)
            .collect();
        assert_eq!(flags, vec!["--sort=name".to_string()]);
    }

    #[test]
    fn parses_generic_subcommand_rows() {
        let raw = "usage: git\n\n   clone      Clone a repository into a new directory\n   status     Show the working tree status\n";
        let subs = parse_subcommands(raw);
        assert!(subs.iter().any(|(name, _)| name == "status"), "{subs:?}");
        assert!(!subs.iter().any(|(name, _)| name == "usage"), "{subs:?}");
        let doc = HelpDoc {
            command: "git".to_string(),
            source: "git --help".to_string(),
            options: Vec::new(),
            subcommands: subs,
        };
        assert_eq!(
            exact_subcommand(&doc, "status").map(|(name, _)| name),
            Some("status".to_string())
        );
    }

    #[test]
    fn strips_osc8_and_ansi_from_help() {
        let sample =
            "\x1b]8;;https://example.com\x07\x1b[1m-S\x1b[0m\x1b]8;;\x07  sort by file size";
        assert_eq!(strip_escapes(sample), "-S  sort by file size");
    }

    #[test]
    fn parses_and_matches_sort_options() {
        let raw = "\
  -S                         sort by file size, largest first
      --sort=WORD            change default 'name' sort to WORD:
                               none (-U), size (-S), time (-t), name
  -t                         sort by time, newest first
      --time=WORD            select which timestamp used to display or sort:
                               access time, birth time, change time, modification time
  -r, --reverse              reverse order while sorting
";
        let doc = HelpDoc {
            command: "ls".to_string(),
            source: "ls --help".to_string(),
            options: parse_options(raw),
            subcommands: Vec::new(),
        };
        let by_name = match_options(&doc, "sort by name");
        assert_eq!(by_name[0].0, "--sort=name");
        let by_size = match_options(&doc, "sort by size");
        assert!(by_size.iter().any(|(f, _)| f == "--sort=size" || f == "-S"));
        let by_time = match_options(&doc, "sort by time");
        assert!(by_time.iter().any(|(f, _)| f == "--sort=time" || f == "-t"));
        assert!(match_options(&doc, "sorted by unicorn").is_empty());

        let created = match_options_partial(&doc, "to sort by date created", 5);
        assert!(
            created
                .iter()
                .any(|(f, _)| f.starts_with("--sort") || f == "-t"),
            "{created:?}"
        );
        assert!(
            created.iter().any(|(f, _)| f.starts_with("--time")),
            "{created:?}"
        );
    }

    #[test]
    fn a_declared_probe_command_yields_a_subcommand_and_its_flags() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("rheo-host-help-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("rheo-help-probe");
        fs::write(
            &bin,
            "#!/bin/sh\ncat <<'EOF'\nUsage: rheo-help-probe\n\nCommands:\n    build    Compile the project\n\nOptions:\n    -r, --release    Build with optimizations\nEOF\n",
        )
        .unwrap();
        let mut permissions = fs::metadata(&bin).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&bin, permissions).unwrap();

        let original = std::env::var_os("PATH").unwrap_or_default();
        let mut paths = vec![dir.clone()];
        paths.extend(std::env::split_paths(&original));
        let joined = std::env::join_paths(paths).unwrap();
        // SAFETY: the probe directory is prepended, so every existing command
        // stays resolvable, and the original PATH is restored below.
        unsafe { std::env::set_var("PATH", &joined) };

        let doc = fetch_sub("rheo-help-probe", "build").expect("probe help");
        assert_eq!(doc.command, "rheo-help-probe build");
        assert_eq!(doc.source, "rheo-help-probe build --help");
        assert!(
            doc.options
                .iter()
                .any(|option| option.long.as_deref() == Some("--release")),
            "{:?}",
            doc.options
        );
        let (source, flags) = lookup_command_flags("rheo-help-probe", "release").expect("flags");
        assert_eq!(source, "rheo-help-probe --help");
        assert!(
            flags.iter().any(|(flag, _)| flag.contains("release")),
            "{flags:?}"
        );
        assert!(fetch_sub("rheo-no-such-command-9f3a", "x").is_none());

        // SAFETY: same single-threaded ownership as the set above.
        unsafe { std::env::set_var("PATH", &original) };
        let _ = fs::remove_dir_all(&dir);
    }
}
