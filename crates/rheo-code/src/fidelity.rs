//! Request-to-backend fidelity checks.
//!
//! A bounded backend may refuse a request it cannot realize, but it must never
//! silently drop a named requirement (an AI policy, HTTP storage/redirects, a
//! conditional gate, or an acceptance code identifier) and still claim the
//! program was generated.

use crate::assemble::GeneratedProgram;
use crate::feature_spec::FeatureSpec;

fn contains_word(lower: &str, word: &str) -> bool {
    lower
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .any(|token| token == word)
}

fn feature_text(feature: &FeatureSpec) -> String {
    let mut text = String::new();
    for part in std::iter::once(feature.claim.as_str())
        .chain(feature.inputs.iter().map(String::as_str))
        .chain(feature.outputs.iter().map(String::as_str))
        .chain(feature.acceptance.iter().map(String::as_str))
        .chain(feature.definitions.iter().map(String::as_str))
        .chain(feature.rules.iter().map(String::as_str))
    {
        text.push_str(part);
        text.push('\n');
    }
    if let Some(storage) = &feature.storage {
        text.push_str(storage);
        text.push('\n');
    }
    if let Some(surface) = &feature.surface {
        text.push_str(surface);
        text.push('\n');
    }
    text
}

fn http_context(lower: &str) -> bool {
    lower.contains("http")
        || lower.contains("web server")
        || lower.contains("web route")
        || lower.contains("endpoint")
}

fn http_route_count(lower: &str) -> usize {
    lower
        .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';' | '(' | ')' | '"' | '\''))
        .filter(|token| token.starts_with('/') && token.len() > 1)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

fn http_method_count(lower: &str) -> usize {
    ["get", "post", "put", "delete", "patch"]
        .iter()
        .filter(|verb| lower.contains(&format!("{verb} /")))
        .count()
}

/// Refuse request cues that no bounded backend models, before a plan or
/// generated failure can misrepresent them.
pub fn request_gap(request: &str) -> Option<String> {
    let lower = request.to_ascii_lowercase();
    for domain in [
        "tower defense",
        "platformer",
        "first-person shooter",
        "roguelike",
        "multiplayer",
        "mmo",
        "sudoku",
        "chess",
    ] {
        let hit = if domain.contains(' ') {
            lower.contains(domain)
        } else {
            contains_word(&lower, domain)
        };
        if hit {
            return Some(format!(
                "unsupported domain noun: `{domain}`; no declared concept composes this domain"
            ));
        }
    }
    if contains_word(&lower, "ai")
        || lower.contains("opponent")
        || lower.contains("minimax")
        || lower.contains("computer player")
        || lower.contains("computer opponent")
        || contains_word(&lower, "bot")
    {
        return Some(
            "unsupported behavior: AI/opponent policy is not modelled; refusing rather than omitting it"
                .to_string(),
        );
    }
    if lower.contains("gate that opens")
        || lower.contains("opens when")
        || lower.contains("unlocks when")
        || lower.contains("unlock when")
    {
        return Some(
            "unsupported behavior: a conditional gate/state change is not modelled".to_string(),
        );
    }
    if contains_word(&lower, "snake")
        && (lower.contains("obstacle") || lower.contains("wall") || lower.contains("maze"))
    {
        return Some(
            "unsupported behavior: snake movement with obstacles is not modelled".to_string(),
        );
    }
    if contains_word(&lower, "authentication")
        || lower.contains("login")
        || lower.contains("log in")
        || lower.contains("password")
        || lower.contains("websocket")
        || contains_word(&lower, "boss")
    {
        return Some(
            "unsupported behavior: authentication/session/boss policy is not modelled".to_string(),
        );
    }
    if http_context(&lower) {
        if lower.contains("sqlite")
            || lower.contains("database")
            || lower.contains("stores ")
            || lower.contains("store ")
            || lower.contains("persist")
            || lower.contains("redirect")
            || lower.contains("302")
            || lower.contains("301")
        {
            return Some(
                "unsupported feature: HTTP storage/redirect behavior is not modelled".to_string(),
            );
        }
        if http_route_count(&lower) > 1 || http_method_count(&lower) > 1 {
            return Some(
                "unsupported feature: http_route builds one literal method/path route".to_string(),
            );
        }
    }
    None
}

/// Preflight a parsed feature row (declared fields included).
pub fn feature_gap(feature: &FeatureSpec) -> Option<String> {
    request_gap(&feature_text(feature))
}

fn anchors(feature: &FeatureSpec) -> Vec<String> {
    let mut out = Vec::new();
    let texts = std::iter::once(feature.claim.as_str())
        .chain(feature.inputs.iter().map(String::as_str))
        .chain(feature.outputs.iter().map(String::as_str))
        .chain(feature.acceptance.iter().map(String::as_str));
    for text in texts {
        let mut open = false;
        for part in text.split('`') {
            let part = part.trim();
            if open && is_symbol(part) && !out.iter().any(|known| known == part) {
                out.push(part.to_string());
            }
            open = !open;
        }
    }
    if out.is_empty() && is_symbol(feature.claim.trim()) {
        out.push(feature.claim.trim().to_string());
    }
    out
}

fn is_symbol(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':'))
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
}

fn program_source(program: &GeneratedProgram) -> String {
    program
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".rs") || path.ends_with(".ts"))
        .map(|(_, source)| source.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn source_declares(sources: &str, anchor: &str) -> bool {
    let name = anchor.rsplit_once("::").map_or(anchor, |(_, name)| name);
    sources.lines().any(|line| {
        let line = line.trim_start();
        if line.starts_with("//") || line.starts_with('#') {
            return false;
        }
        line.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
            .any(|word| word == name)
    })
}

/// Verify the generated program actually exposes every code identifier the
/// feature cites. Missing anchors are a gap, never a successful write.
pub fn program_gap(
    feature: Option<&FeatureSpec>,
    program: &GeneratedProgram,
    backend: &str,
) -> Option<String> {
    let feature = feature?;
    let sources = program_source(program);
    for anchor in anchors(feature) {
        if anchor == backend {
            continue;
        }
        if !source_declares(&sources, &anchor) {
            return Some(format!(
                "acceptance requires `{anchor}`, but the generated `{backend}` program does not expose it"
            ));
        }
    }
    None
}
