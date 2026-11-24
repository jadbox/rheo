//! Shared host policy for the rheo CLI and the local service.
//!
//! The engine stays pure. This crate owns the shared operations both adapters
//! need: exact query projection, document loading, certificates, and workspace
//! plus global-library resources. Transport and rendering stay in the adapters.

use std::path::{Path, PathBuf};

mod documents;
mod query;
mod resources;

pub use documents::{default_cache_dir, load_document};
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
}
