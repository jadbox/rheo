//! Bash action planning with cited command help. Planning never executes.

use crate::{Host, PlanCertificate, PlanReport, PlanStep};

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
        // A code request cites its book. Try every library book whose name
        // attests a content word; an unrelated first hit (another HTML book)
        // must not shadow the book whose listing matches the requested object.
        let resources = self.basis_resources(&cleaned);
        if resources.is_empty() {
            return self.plan_with_source(&cleaned, None);
        }
        let mut last_error = None;
        for resource in resources {
            let Ok(document) = self.read_resource(&resource.uri) else {
                continue;
            };
            let source = plugin_bash::Source::new(&resource.name, &document.text);
            match self.plan_with_source(&cleaned, Some(source)) {
                Ok(report) => return Ok(report),
                Err(error) if error.contains("no code example") => last_error = Some(error),
                Err(error) => return Err(error),
            }
        }
        match last_error {
            Some(error) => Err(error),
            None => self.plan_with_source(&cleaned, None),
        }
    }

    fn plan_with_source(
        &self,
        cleaned: &str,
        source: Option<plugin_bash::Source>,
    ) -> Result<PlanReport, String> {
        let pages = source.as_ref().map(|source| source.pages()).unwrap_or(&[]);
        let root = self.root().to_path_buf();
        let mut derivation = Vec::new();
        let steps = plugin_bash::plan_with_derivation(
            cleaned,
            self.root(),
            pages,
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
            &mut derivation,
        )?;
        let steps: Vec<PlanStep> = steps
            .into_iter()
            .map(|step| PlanStep {
                command: step.command,
                basis: step.basis,
            })
            .collect();
        let certificate = source
            .as_ref()
            .map(|source| PlanCertificate::new(source, &steps, &derivation));
        Ok(PlanReport {
            steps,
            derivation,
            certificate,
        })
    }

    /// Library resources whose names attest a content word from the request,
    /// in token order and without duplicates.
    fn basis_resources(&self, prompt: &str) -> Vec<crate::Resource> {
        if !plugin_bash::needs_evidence(prompt) || !self.library_enabled() {
            return Vec::new();
        }
        let tokens = content_tokens(prompt);
        if tokens.is_empty() {
            return Vec::new();
        }
        let Ok(library) = self.library_resources() else {
            return Vec::new();
        };
        let mut out: Vec<crate::Resource> = Vec::new();
        for token in &tokens {
            for resource in &library {
                let name = resource.name.to_ascii_lowercase();
                let matched = name
                    .split(|ch: char| !ch.is_alphanumeric())
                    .any(|word| same_word(word, token));
                if matched && !out.iter().any(|known| known.uri == resource.uri) {
                    out.push(resource.clone());
                }
            }
        }
        out
    }
}

impl Host {
    /// A code-example request cites a book. Resolve the basis document from the
    /// global library and load it (PDF extraction included) into one `Source`:
    /// the pages and the hash every projection shares.
    #[cfg(test)]
    fn basis_source(&self, prompt: &str) -> Option<plugin_bash::Source> {
        if !plugin_bash::needs_evidence(prompt) || !self.library_enabled() {
            return None;
        }
        let resource = self.resolve_basis(prompt)?;
        let document = self.read_resource(&resource.uri).ok()?;
        Some(plugin_bash::Source::new(&resource.name, &document.text))
    }

    /// The library document whose name carries a strong content word from the
    /// prompt. A capitalized short token (`Go`, `Bun`) counts as content.
    #[cfg(test)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::HostOptions;

    #[test]
    fn a_plan_carries_a_checkable_derivation() {
        let root = crate::test_support::temp_crate("plan-derivation", &[]);
        let host = Host::new(HostOptions {
            root: root.clone(),
            cache_dir: crate::default_cache_dir(),
            pdf_script: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/pdf-to-text.sh"),
            library: true,
        });
        let prompt =
            "make a web server in Rust that serves a page saying 'hello cats' in an html page";
        let report = match host.plan(prompt) {
            Ok(report) => report,
            Err(error) if error.contains("no source document") => {
                eprintln!("skip: Rust book not resolvable");
                return;
            }
            Err(error) => panic!("{error}"),
        };
        assert!(
            report.derivation.iter().any(|step| step.rule == "retrieve"),
            "{:?}",
            report.derivation
        );
        assert!(
            report.derivation.iter().any(|step| step.rule == "cast"),
            "{:?}",
            report.derivation
        );
        let certificate = report.certificate.expect("certificate");
        let source = host.basis_source(prompt).expect("source");
        certificate.check(&source).expect("derivation checks");

        let mut tampered = certificate.clone();
        tampered.derivation[0].quote = "not in the source".to_string();
        assert!(tampered.check(&source).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_bound_part_derivation_names_the_lsp() {
        let root = crate::test_support::temp_crate("plan-bind-derivation", &[]);
        let host = Host::new(HostOptions {
            root: root.clone(),
            cache_dir: crate::default_cache_dir(),
            pdf_script: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/pdf-to-text.sh"),
            library: true,
        });
        let prompt = "make a function called bob() that returns 'hello cats!' in Rust";
        let report = match host.plan(prompt) {
            Ok(report) => report,
            Err(error) if error.contains("no source document") => return,
            Err(error) => panic!("{error}"),
        };
        let bind = report
            .derivation
            .iter()
            .find(|step| step.rule == "bind")
            .expect("bind step");
        assert_eq!(bind.oracle.as_deref(), Some("lsp"));
        let source = host.basis_source(prompt).expect("source");
        report
            .certificate
            .expect("certificate")
            .check(&source)
            .expect("checks");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_real_plan_certificate_checks_against_its_source() {
        let root = crate::test_support::temp_crate("plan-cert", &[]);
        let host = Host::new(HostOptions {
            root: root.clone(),
            cache_dir: crate::default_cache_dir(),
            pdf_script: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/pdf-to-text.sh"),
            library: true,
        });
        let prompt = "make a web server in Rust";
        let report = match host.plan(prompt) {
            Ok(report) => report,
            Err(error) if error.contains("no source document") => {
                eprintln!("skip: Rust book not resolvable");
                return;
            }
            Err(error) => panic!("{error}"),
        };
        let certificate = report.certificate.expect("a plan cites its source");
        let source = host.basis_source(prompt).expect("the same basis source");
        certificate.check(&source).expect("certificate checks");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_plan_certificate_checks_and_rejects_tampering() {
        let source = plugin_bash::Source::new(
            "book",
            "\u{c}=== page 1 ===\nFilename: main.rs\nfn main() {}\n",
        );
        let steps = vec![PlanStep {
            command: "cat > main.rs <<'EOF'\nfn main() {}\nEOF".to_string(),
            basis: Some(("p1".to_string(), "Filename: main.rs".to_string())),
        }];
        let certificate = PlanCertificate::new(&source, &steps, &[]);
        assert!(certificate.check(&source).is_ok());

        let mut bad_quote = certificate.clone();
        bad_quote.steps[0].quote = Some("not in the source".to_string());
        assert!(bad_quote.check(&source).is_err());

        let mut bad_hash = certificate.clone();
        bad_hash.hash = "0000000000000000".to_string();
        assert!(bad_hash.check(&source).is_err());
    }

    #[test]
    fn a_code_request_resolves_its_basis_book() {
        let root = crate::test_support::temp_crate("plan-basis", &[]);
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
        let root = crate::test_support::temp_crate("plan-battery", &[]);
        let host = Host::new(HostOptions {
            root: root.clone(),
            cache_dir: crate::default_cache_dir(),
            pdf_script: std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../scripts/pdf-to-text.sh"),
            library: true,
        });
        // The plain hello-world case accepts either attested Bun listing:
        // the book presents both `index.js` and `app.ts` hello-worlds, and
        // which one the planner ranks first is a corpus-edition detail
        // (it flipped when the TS passage entered the extracted book),
        // not part of the plan contract. The clause-specific cases below
        // keep exact filenames: they pin derivation, not ranking luck.
        let cases: [(&str, &[&str]); 5] = [
            (
                "make a hello world output program in Bun",
                &["index.js", "app.ts"],
            ),
            (
                "make a hello world output program in Bun that prints 'hello cat'",
                &["index.js"],
            ),
            (
                "make a hello world output program in Bun that make a web server that returns 'hello cats!' in an html page",
                &["server.js"],
            ),
            ("make a web server program in Bun", &["server.js"]),
            ("make a web server program in Go", &["main.go"]),
        ];
        let mut checked = 0;
        for (prompt, files) in cases {
            let plan = match host.plan(prompt) {
                Ok(plan) => plan,
                Err(error) if error.contains("no source document") => continue,
                Err(error) => panic!("{prompt}: {error}"),
            };
            checked += 1;
            assert!(
                plan.steps
                    .iter()
                    .any(|step| files.iter().any(|file| step.command.contains(file))),
                "{prompt}: no step writes any of {files:?}: {:?}",
                plan.steps
            );
        }
        let _ = std::fs::remove_dir_all(&root);
        if checked == 0 {
            eprintln!("skip: the library books are not resolvable");
        }
    }
}
