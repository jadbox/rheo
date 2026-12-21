//! Session-facing clarification intake: prompts from the drift candidate
//! queue, answers persisted strictly as user-attested provenance in an
//! append-only ledger under the host cache dir. Answers never become
//! claims; the ledger is evidence about intent, not about code.

use crate::docdrift::{self, ClarificationAnswer, ClarificationPrompt};
use std::path::{Path, PathBuf};

/// The ledger path: `{cache}/clarifications.jsonl`.
pub fn ledger_path(cache_dir: &Path) -> PathBuf {
    cache_dir.join("clarifications.jsonl")
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            _ => return None,
        }
    }
    Some(out)
}

fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let needle = format!("\"{name}\":\"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let mut escaped = false;
    for (index, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(&rest[..index]);
        }
    }
    None
}

fn encode(answer: &ClarificationAnswer) -> String {
    format!(
        "{{\"cite\":\"{}\",\"cause\":\"{}\",\"kind\":\"{}\",\"text\":\"{}\",\"provenance\":\"{}\"}}\n",
        escape(&answer.cite),
        escape(answer.cause),
        escape(answer.kind),
        escape(&answer.text),
        escape(answer.provenance)
    )
}

fn decode(line: &str) -> Option<ClarificationAnswer> {
    if unescape(field(line, "provenance")?)? != "user_attested" {
        return None;
    }
    Some(ClarificationAnswer {
        cite: unescape(field(line, "cite")?)?,
        cause: match unescape(field(line, "cause")?)?.as_str() {
            "extract_fragment_main" => "extract_fragment_main",
            "extract_scoped_no_law" => "extract_scoped_no_law",
            "blob_only" => "blob_only",
            "incomparable_shapes" => "incomparable_shapes",
            "pred_incomparable" => "pred_incomparable",
            "no_doc_laws" => "no_doc_laws",
            _ => return None,
        },
        kind: match unescape(field(line, "kind")?)?.as_str() {
            "lookup" => "lookup",
            "probe" => "probe",
            "question" => "question",
            _ => return None,
        },
        text: unescape(field(line, "text")?)?,
        provenance: "user_attested",
    })
}

/// Load every retained answer (malformed or foreign-provenance lines are
/// skipped, never trusted).
pub fn load_answers(cache_dir: &Path) -> Vec<ClarificationAnswer> {
    let path = ledger_path(cache_dir);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    text.lines().filter_map(decode).collect()
}

/// Append answers to the ledger (parent created). Returns the count.
pub fn append_answers(cache_dir: &Path, answers: &[ClarificationAnswer]) -> Result<usize, String> {
    if answers.is_empty() {
        return Ok(0);
    }
    std::fs::create_dir_all(cache_dir)
        .map_err(|error| format!("{}: {error}", cache_dir.display()))?;
    let path = ledger_path(cache_dir);
    let mut out = String::new();
    for answer in answers {
        out.push_str(&encode(answer));
    }
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    file.write_all(out.as_bytes())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(answers.len())
}

/// Present the candidate queue against a directory: recompute drift,
/// derive prompts, and retain the given `(key, text)` answers.
/// Returns `(prompts, retained_count)`.
pub fn intake(
    dir: &Path,
    cache_dir: &Path,
    answers: &[(String, String)],
) -> Result<(Vec<ClarificationPrompt>, usize), String> {
    let report = docdrift::report(dir);
    let prompts = docdrift::clarification_prompts(&report);
    let retained = docdrift::retain_clarification_answers(&prompts, answers);
    let count = append_answers(cache_dir, &retained)?;
    Ok((prompts, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_round_trip_as_provenance_only() {
        let dir = crate::test_support::temp_crate("clarify-ledger", &[]);
        let answer = ClarificationAnswer {
            cite: "a.rs:1".to_string(),
            cause: "extract_fragment_main",
            kind: "question",
            text: "when the prompt asks to apply edits".to_string(),
            provenance: "user_attested",
        };
        assert_eq!(
            append_answers(&dir, std::slice::from_ref(&answer)).unwrap(),
            1
        );
        let loaded = load_answers(&dir);
        assert_eq!(loaded.len(), 1, "{loaded:?}");
        assert_eq!(loaded[0], answer);
        // Foreign-provenance lines are never trusted.
        use std::io::Write;
        let path = ledger_path(&dir);
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        writeln!(
            file,
            "{{\"cite\":\"b.rs:1\",\"cause\":\"blob_only\",\"kind\":\"lookup\",\"text\":\"x\",\"provenance\":\"observed\"}}"
        )
        .unwrap();
        assert_eq!(load_answers(&dir).len(), 1);
    }
}
