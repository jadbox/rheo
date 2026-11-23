//! Language profile: the data that makes one LSP server a language.
//!
//! The client, session, and source walk are language-neutral. A profile names
//! the server, its override variable, the file extension, the language id,
//! and the probe buffer shape. The clause grammar is still Rust-flavored;
//! a second language needs planner vocabulary as well as a profile.

#[derive(Debug, Clone, Copy)]
pub struct LanguageProfile {
    pub name: &'static str,
    /// Server executable.
    pub server: &'static str,
    /// Environment variable that overrides `server`.
    pub server_env: &'static str,
    /// LSP `languageId`.
    pub language_id: &'static str,
    /// Source file suffix, including the dot.
    pub extension: &'static str,
    /// Human label for progress and error messages.
    pub index_label: &'static str,
    /// Query prefix for `workspace/symbol` (rust-analyzer accepts `#`).
    pub symbol_prefix: &'static str,
    /// Probe buffer opening line.
    pub probe_open: &'static str,
    /// Probe buffer indentation.
    pub probe_indent: &'static str,
    /// Probe buffer closing line.
    pub probe_close: &'static str,
}

pub const RUST: LanguageProfile = LanguageProfile {
    name: "rust",
    server: "rust-analyzer",
    server_env: "RHEO_RUST_ANALYZER",
    language_id: "rust",
    extension: ".rs",
    index_label: "rust-analyzer",
    symbol_prefix: "#",
    probe_open: "fn __rheo_api_probe() {",
    probe_indent: "    ",
    probe_close: "}",
};
