//! Shared host policy for the rheo CLI and the local service.
//!
//! The engine stays pure. This crate owns the shared operations both adapters
//! need: exact query projection, document loading, certificates, and workspace
//! plus global-library resources. Transport and rendering stay in the adapters.

use std::path::{Path, PathBuf};

pub mod clarify;
pub mod cmd_help;
pub mod conversation;
pub mod cross_answer;
pub mod doc_outline;
pub mod docdrift;
mod documents;
pub mod domain;
pub mod domain_induct;
pub mod environment;
pub mod explore;
pub mod field_view;
pub mod finding;
pub mod form;
pub mod form_admission;
pub mod form_blocks;
pub mod form_document_admission;
pub mod form_document_ground;
pub mod form_model;
pub mod form_movement;
pub mod form_mutation;
pub mod form_order;
pub mod form_writing;
pub mod guidance;
mod help;
pub mod holon_induction;
pub mod holon_kernel;
pub mod holon_ledger;
pub mod holon_router;
pub mod improve;
pub mod insight;
pub mod learn;
pub mod ledger;
pub mod model;
pub mod movement;
pub mod ocr;
pub mod outcome;
pub mod paths;
mod plan;
pub mod privacy;
mod program;
mod query;
pub mod reflect;
pub mod repair;
mod resources;
pub mod schema;
pub mod session;
pub mod shape_schema;
pub mod soft;
pub mod surface;
pub mod telos;
pub mod test_runner;
#[cfg(feature = "test-support")]
pub mod test_support;
pub mod trace;
pub mod turn;
pub mod update;
pub mod view;
pub mod witness;
pub mod write_report;

pub use documents::{
    DocProgress, default_cache_dir, load_document, load_document_to, load_document_with,
    load_layout_document, load_layout_document_with,
};
pub use help::{HelpReport, mcp_guide, readme_text};
pub use plan::clean_action_prompt;
pub use query::{QueryAnswer, QuerySession, answer, load, query};
pub use resources::{Document, Resource};

/// Paths and policy shared by every host adapter.
#[derive(Clone)]
pub struct Host {
    pub(crate) root: PathBuf,
    pub(crate) cache_dir: PathBuf,
    pub(crate) pdf_script: PathBuf,
    pub(crate) library: bool,
}

#[derive(Clone)]
pub struct HostOptions {
    pub root: PathBuf,
    pub cache_dir: PathBuf,
    pub pdf_script: PathBuf,
    pub library: bool,
}

#[derive(Debug, Clone)]
pub struct PlanStep {
    pub command: String,
    pub basis: Option<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct PlanReport {
    pub steps: Vec<PlanStep>,
    /// The attested construction steps: rule, source, quote, postcondition,
    /// and the oracle that discharged it.
    pub derivation: Vec<plugin_bash::DerivationStep>,
    /// The source provenance of the plan: the document hash and the page/quote
    /// each step cites. `check` verifies the hash and every quote.
    pub certificate: Option<PlanCertificate>,
}

#[derive(Debug, Clone)]
pub struct PlanCertificate {
    pub source: String,
    pub hash: String,
    pub steps: Vec<CertificateStep>,
    pub derivation: Vec<plugin_bash::DerivationStep>,
}

#[derive(Debug, Clone)]
pub struct CertificateStep {
    pub command: String,
    pub page: Option<usize>,
    pub quote: Option<String>,
}

impl PlanCertificate {
    pub fn new(
        source: &plugin_bash::Source,
        steps: &[PlanStep],
        derivation: &[plugin_bash::DerivationStep],
    ) -> Self {
        Self {
            source: source.name().to_string(),
            hash: source.hash_hex(),
            steps: steps
                .iter()
                .map(|step| {
                    let (page, quote) = match &step.basis {
                        Some((source, quote)) => (page_number(source), Some(quote.clone())),
                        None => (None, None),
                    };
                    CertificateStep {
                        command: step.command.clone(),
                        page,
                        quote,
                    }
                })
                .collect(),
            derivation: derivation.to_vec(),
        }
    }

    /// Check the certificate against the source it names. A tampered hash, a
    /// missing page, or a quote that is not on its page fails. The command is
    /// provenance, not re-derived: the certificate proves the cited source, not
    /// that the plan is the only possible one.
    pub fn check(&self, source: &plugin_bash::Source) -> Result<(), String> {
        if self.hash != source.hash_hex() {
            return Err(format!(
                "source hash mismatch: certificate {} != source {}",
                self.hash,
                source.hash_hex()
            ));
        }
        for (index, step) in self.steps.iter().enumerate() {
            if step.command.trim().is_empty() {
                return Err(format!("step {index}: empty command"));
            }
            if let (Some(page), Some(quote)) = (step.page, step.quote.as_deref())
                && !source.page_has(page, quote)
            {
                return Err(format!(
                    "step {index}: quote `{quote}` is not on page {page}"
                ));
            }
        }
        for (index, step) in self.derivation.iter().enumerate() {
            let page = page_number(&step.source);
            if let Some(page) = page
                && !source.page_has(page, &step.quote)
            {
                return Err(format!(
                    "derivation {index}: quote `{}` is not on page {page}",
                    step.quote
                ));
            }
        }
        Ok(())
    }
}

/// A basis page label (`p604`) -> 604. A command-help basis has no page.
fn page_number(source: &str) -> Option<usize> {
    let digits: String = source.chars().filter(|ch| ch.is_ascii_digit()).collect();
    digits.parse().ok()
}

impl Host {
    pub fn new(options: HostOptions) -> Self {
        Self {
            root: options.root,
            cache_dir: options.cache_dir,
            pdf_script: options.pdf_script,
            library: options.library,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn library_enabled(&self) -> bool {
        self.library
    }

    /// The prose text of a document: a text file read directly, a PDF
    /// extracted through the conversion script (host-cache keyed by path,
    /// size, and converter version).
    pub fn document_text(&self, path: &str, refresh: bool) -> Result<String, String> {
        documents::load_document_with(
            path,
            Some(&self.cache_dir),
            &self.pdf_script,
            refresh,
            documents::DocProgress::Off,
        )
    }

    /// The layout view of a PDF: page and line markers with x/y/font metrics.
    pub fn layout_document(&self, path: &str, refresh: bool) -> Result<String, String> {
        documents::load_layout_document(path, Some(&self.cache_dir), &self.pdf_script, refresh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_keeps_its_root_and_a_certificate_checks_its_source() {
        let root = std::env::temp_dir().join(format!("rheo-host-cert-{}", std::process::id()));
        let host = Host::new(HostOptions {
            root: root.clone(),
            cache_dir: root.join("cache"),
            pdf_script: root.join("pdf.sh"),
            library: false,
        });
        assert_eq!(host.root(), root);
        assert!(!host.library_enabled());

        let source = plugin_bash::Source::new(
            "book",
            "=== page 1 ===\nhello\n\u{c}=== page 2 ===\nworld\n",
        );
        let steps = vec![PlanStep {
            command: "echo hi".to_string(),
            basis: Some(("p1".to_string(), "hello".to_string())),
        }];
        let certificate = PlanCertificate::new(&source, &steps, &[]);
        assert_eq!(certificate.source, "book");
        assert_eq!(certificate.hash, source.hash_hex());
        assert_eq!(certificate.steps.len(), 1);
        assert_eq!(certificate.steps[0].page, Some(1));
        certificate.check(&source).expect("certificate checks");

        let mut tampered = certificate.clone();
        tampered.hash = "0".repeat(16);
        assert!(tampered.check(&source).is_err());

        let missing = PlanCertificate::new(
            &source,
            &[PlanStep {
                command: "echo".to_string(),
                basis: Some(("p2".to_string(), "absent".to_string())),
            }],
            &[],
        );
        assert!(missing.check(&source).is_err());
    }
}
