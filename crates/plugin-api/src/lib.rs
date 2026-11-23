//! The plugin protocol shared by the rheo CLI host and its statically linked
//! plugins.
//!
//! A plugin declares one capability at a time: prompt pre-resolution, fallback
//! resolution, command help, or action planning. The host registers each
//! capability separately, so adding a new hook does not grow a grab-bag trait
//! on every plugin. Contexts here carry only host-neutral types; a plugin crate
//! never depends on another plugin.

use std::path::Path;

/// `(source, quote)` for a command flag or document line.
pub type Basis = (String, String);

/// One page of an optional evidence document used for plan provenance.
#[derive(Debug, Clone)]
pub struct Page {
    pub number: usize,
    pub text: String,
}

/// `(source, matched lines/flags)` from a command's own help.
pub type HelpMatch = (String, Vec<(String, String)>);

/// A `--help` / `man` lookup: `(command, modifier) -> attested matches`.
pub type HelpLookup<'a> = dyn Fn(&str, &str) -> Option<HelpMatch> + 'a;

/// The question for a pre-ledger resolver (`calc`, `math-lp`).
pub struct PreContext<'a> {
    pub question: &'a str,
}

/// A resolved pre-ledger answer, with its machine-readable projection.
pub struct PreOutput {
    pub text: String,
    pub json: String,
    pub exit: u8,
}

/// A question that fell through to the cited-command-help fallback.
pub struct FallbackContext<'a> {
    pub question: &'a str,
    #[allow(dead_code)]
    pub suggest: bool,
}

#[derive(Debug, Clone)]
pub struct FallbackOutput {
    pub source: String,
    pub lines: Vec<(String, String)>,
}

/// Everything an action planner may read. `pages` is optional evidence;
/// `help` is the host-supplied command-help capability.
pub struct ActionContext<'a> {
    pub prompt: &'a str,
    pub root: &'a Path,
    pub pages: &'a [Page],
    pub help: &'a HelpLookup<'a>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basis_and_pages_are_plain_data() {
        let basis: Basis = ("p1".to_string(), "line".to_string());
        assert_eq!(basis.0, "p1");
        let page = Page {
            number: 1,
            text: "text".to_string(),
        };
        assert_eq!(page.text, "text");
    }
}
