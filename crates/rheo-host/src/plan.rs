//! Bash action planning with cited command help. Planning never executes.

use crate::{Host, PlanReport, PlanStep};

pub fn clean_action_prompt(prompt: &str) -> String {
    const CONTEXT: &[&str] = &[
        "in bash, ",
        "in bash ",
        "using bash, ",
        "using bash ",
        "with bash, ",
        "with bash ",
        "bash: ",
        "bash, ",
    ];
    const FRAMING: &[&str] = &[
        "please ",
        "how do i ",
        "how can i ",
        "how would i ",
        "how should i ",
        "how to ",
        "what is the command to ",
        "what's the command to ",
    ];
    let mut text = prompt.trim().to_string();
    for _ in 0..2 {
        let lower = text.to_ascii_lowercase();
        if let Some(prefix) = CONTEXT.iter().find(|prefix| lower.starts_with(**prefix)) {
            text = text[prefix.len()..].trim().to_string();
            continue;
        }
        if let Some(prefix) = FRAMING.iter().find(|prefix| lower.starts_with(**prefix)) {
            text = text[prefix.len()..].trim().to_string();
            continue;
        }
        break;
    }
    crate::reflect::strip_json_directive(&text)
}

impl Host {
    pub fn plan(&self, prompt: &str) -> Result<PlanReport, String> {
        let cleaned = clean_action_prompt(prompt);
        if !plugin_bash::recognizes(&cleaned) {
            return Err("not a recognized bash action".to_string());
        }
        // A code request cites its book. The CLI resolves the basis document
        // in `agent.rs`; the service goes through here, so resolve it too.
        let pages = self.basis_pages(&cleaned);
        let root = self.root().to_path_buf();
        let steps = plugin_bash::plan_with(
            &cleaned,
            self.root(),
            &pages,
            &|command, modifier| {
                self.help(command, modifier)
                    .ok()
                    .map(|report| (report.source, report.matches))
            },
            &plugin_bash::Oracles {
                merge: &|file, base, patch| plugin_lsp::merge_patch(&root, file, base, patch).ok(),
                bind: &|file, source, tokens, name| {
                    plugin_lsp::bind_symbol(&root, file, source, tokens, name).ok()
                },
            },
        )?;
        Ok(PlanReport {
            steps: steps
                .into_iter()
                .map(|step| PlanStep {
                    command: step.command,
                    basis: step.basis,
                })
                .collect(),
        })
    }
}

impl Host {
    /// A code-example request cites a book. Resolve the basis document from the
    /// global library, load it (PDF extraction included), and split it into
    /// pages; empty when the prompt needs no evidence or no book matches.
    fn basis_pages(&self, prompt: &str) -> Vec<plugin_bash::Page> {
        if !plugin_bash::needs_evidence(prompt) || !self.library_enabled() {
            return Vec::new();
        }
        let Some(resource) = self.resolve_basis(prompt) else {
            return Vec::new();
        };
        let Ok(document) = self.read_resource(&resource.uri) else {
            return Vec::new();
        };
        parse_pages(&document.text)
    }

    /// The library document whose name carries a strong content word from the
    /// prompt. A capitalized short token (`Go`, `Bun`) counts as content.
    fn resolve_basis(&self, prompt: &str) -> Option<crate::Resource> {
        let tokens = content_tokens(prompt);
        if tokens.is_empty() {
            return None;
        }
        let library = self.library_resources().ok()?;
        for token in &tokens {
            for resource in &library {
                let name = resource.name.to_ascii_lowercase();
                if name
                    .split(|ch: char| !ch.is_alphanumeric())
                    .any(|word| same_word(word, token))
                {
                    return Some(resource.clone());
                }
            }
        }
        None
    }
}

/// Whether a source name's word is the request's word. A trailing version
/// number is a name suffix, not a different word: `HTML5` attests `html`.
fn same_word(name: &str, token: &str) -> bool {
    name == token || name.trim_end_matches(|ch: char| ch.is_ascii_digit()) == token
}

/// Content words from a request. A capitalized token is a proper noun (a
/// language or tool name) and is kept even when short; a lowercase token must
/// be a content word.
fn content_tokens(prompt: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "how", "do", "does", "did",
        "can", "use", "using", "run", "in", "to", "on", "of", "a", "an", "make", "create", "write",
        "file", "program", "i", "me", "my",
    ];
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for token in prompt.split(|ch: char| !ch.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if STOP.contains(&lower.as_str()) {
            continue;
        }
        let capital = token.chars().next().is_some_and(char::is_uppercase);
        let keep = (capital && token.len() >= 2) || token.len() >= 3;
        if keep && seen.insert(lower.clone()) {
            out.push(lower);
        }
    }
    out
}

/// Split page-marked text (`\f=== page N ===`) into planner pages.
fn parse_pages(text: &str) -> Vec<plugin_bash::Page> {
    let mut pages = Vec::new();
    let mut next = 1usize;
    for chunk in text.split('\u{c}') {
        let chunk = chunk.trim_start_matches('\n');
        let (number, body) = match chunk.strip_prefix("=== page ") {
            Some(rest) => match rest.find(" ===") {
                Some(end) => {
                    let number = rest[..end].trim().parse().unwrap_or(next);
                    (number, &rest[end + 4..])
                }
                None => (next, chunk),
            },
            None => (next, chunk),
        };
        let body = body
            .lines()
            .filter(|line| !line.trim_start().starts_with("file:///"))
            .collect::<Vec<_>>()
            .join("\n");
        if !body.trim().is_empty() {
            pages.push(plugin_bash::Page { number, text: body });
            next = number + 1;
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HostOptions;

    #[test]
    fn a_code_request_resolves_its_basis_book() {
        let root = std::env::temp_dir().join(format!("rheo-plan-basis-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let host = Host::new(HostOptions {
            root: root.clone(),
            cache_dir: crate::default_cache_dir(),
            pdf_script: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/pdf-to-text.sh"),
            library: true,
        });
        let plan = host.plan("How do I make a hello world output program in Bun?");
        let _ = std::fs::remove_dir_all(&root);
        let plan = match plan {
            Ok(plan) => plan,
            Err(error) if error.contains("no source document") => {
                eprintln!("skip: Bun book not resolvable from the library");
                return;
            }
            Err(error) => panic!("{error}"),
        };
        // The book's own listing and run command, not a hard-coded hello-world.
        assert!(
            plan.steps
                .iter()
                .any(|step| step.command.contains("console.log")),
            "{plan:?}"
        );
        assert!(
            plan.steps.iter().any(|step| step.command.contains("bun ")),
            "{plan:?}"
        );
    }

    /// A matrix of program-creation prompts against the real library: each must
    /// resolve a book and write the expected file. A quoted output, a web
    /// server, and a `returns` clause are all covered.
    #[test]
    fn program_creation_prompts_plan_from_their_books() {
        let root = std::env::temp_dir().join(format!("rheo-plan-battery-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&root);
        let host = Host::new(HostOptions {
            root: root.clone(),
            cache_dir: crate::default_cache_dir(),
            pdf_script: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/pdf-to-text.sh"),
            library: true,
        });
        let cases = [
            ("make a hello world output program in Bun", "index.js"),
            (
                "make a hello world output program in Bun that prints 'hello cat'",
                "index.js",
            ),
            (
                "make a hello world output program in Bun that make a web server that returns 'hello cats!' in an html page",
                "server.js",
            ),
            ("make a web server program in Bun", "server.js"),
            ("make a web server program in Go", "main.go"),
        ];
        let mut checked = 0;
        for (prompt, file) in cases {
            let plan = match host.plan(prompt) {
                Ok(plan) => plan,
                Err(error) if error.contains("no source document") => continue,
                Err(error) => panic!("{prompt}: {error}"),
            };
            checked += 1;
            assert!(
                plan.steps.iter().any(|step| step.command.contains(file)),
                "{prompt}: no step writes {file}: {:?}",
                plan.steps
            );
        }
        let _ = std::fs::remove_dir_all(&root);
        if checked == 0 {
            eprintln!("skip: the library books are not resolvable");
        }
    }
}
