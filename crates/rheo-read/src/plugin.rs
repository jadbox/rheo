//! Static build-time plugin system for `rheo-llm`.
//!
//! Plugins hook into four stages of prompt resolution:
//! 1. `normalize` (ingest): rewrite/normalize a prompt before classification.
//! 2. `resolve_pre` (pre-ledger): answer directly before the document ledger
//!    (the `math-lp` plugin uses `plugin-calc` for arithmetic and `plugin-lp` for LP).
//! 3. `resolve_fallback` (post-unknown): supply attested external-source
//!    answers when the document ledger returns `unknown` (e.g. `--help`/`man`).
//! 4. `refine_reply` (post-response): annotate or refine a built `Reply`.

use crate::query::{Reply, calculation_reply, optimize_reply};

pub struct PreContext<'a> {
    pub question: &'a str,
    pub document: Option<&'a str>,
}

pub struct FallbackContext<'a> {
    pub question: &'a str,
    pub document: Option<&'a str>,
    pub suggest: bool,
}

#[derive(Debug, Clone)]
pub struct FallbackOutput {
    pub source: String,
    pub lines: Vec<(String, String)>,
    pub suggestion: Option<(String, String, String)>,
}

pub trait Plugin: Send + Sync {
    fn name(&self) -> &'static str;

    fn normalize(&self, _question: &str) -> Option<String> {
        None
    }

    fn resolve_pre(&self, _ctx: &PreContext<'_>) -> Option<Reply> {
        None
    }

    fn resolve_fallback(&self, _ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        None
    }

    fn refine_reply(&self, _question: &str, _reply: &mut Reply, _document: Option<&str>) {}
}

#[derive(Default)]
pub struct Registry {
    plugins: Vec<Box<dyn Plugin>>,
}

impl Registry {
    pub fn new() -> Self {
        Self {
            plugins: Vec::new(),
        }
    }

    /// Default reader registry with the built-in `MathLpPlugin`.
    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        reg.register(Box::new(MathLpPlugin));
        reg
    }

    pub fn register(&mut self, plugin: Box<dyn Plugin>) {
        if !self.has(plugin.name()) {
            self.plugins.push(plugin);
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.plugins.iter().any(|p| p.name() == name)
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.plugins.iter().map(|p| p.name()).collect()
    }

    pub fn normalize(&self, question: &str) -> String {
        let mut current = question.to_string();
        for plugin in &self.plugins {
            if let Some(next) = plugin.normalize(&current) {
                current = next;
            }
        }
        current
    }

    pub fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<Reply> {
        for plugin in &self.plugins {
            if let Some(reply) = plugin.resolve_pre(ctx) {
                return Some(reply);
            }
        }
        None
    }

    pub fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        for plugin in &self.plugins {
            if let Some(out) = plugin.resolve_fallback(ctx) {
                return Some(out);
            }
        }
        None
    }

    pub fn refine_reply(&self, question: &str, reply: &mut Reply, document: Option<&str>) {
        for plugin in &self.plugins {
            plugin.refine_reply(question, reply, document);
        }
    }
}

/// Built-in math plugin: a thin `Reply` adapter over `plugin-calc` and `plugin-lp`.
pub struct MathLpPlugin;

impl Plugin for MathLpPlugin {
    fn name(&self) -> &'static str {
        "math-lp"
    }

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<Reply> {
        optimize_reply(ctx.question, ctx.document).or_else(|| calculation_reply(ctx.question))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestNormPlugin;
    impl Plugin for TestNormPlugin {
        fn name(&self) -> &'static str {
            "test-norm"
        }
        fn normalize(&self, question: &str) -> Option<String> {
            question
                .strip_prefix("pls ")
                .map(|rest| rest.trim().to_string())
        }
    }

    #[test]
    fn registry_runs_hooks_in_order() {
        let mut reg = Registry::new();
        reg.register(Box::new(TestNormPlugin));
        reg.register(Box::new(MathLpPlugin));
        assert_eq!(reg.names(), vec!["test-norm", "math-lp"]);
        let norm = reg.normalize("pls 2 + 2");
        assert_eq!(norm, "2 + 2");
        let reply = reg
            .resolve_pre(&PreContext {
                question: &norm,
                document: None,
            })
            .expect("math plugin");
        assert_eq!(reply.verdict.status(), "answer");
    }

    #[test]
    fn empty_registry_skips_math_lp() {
        let reg = Registry::new();
        assert!(!reg.has("math-lp"));
        assert!(
            reg.resolve_pre(&PreContext {
                question: "2 + 2",
                document: None,
            })
            .is_none()
        );
    }
}
