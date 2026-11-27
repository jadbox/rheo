//! Reader plugin capabilities.
//!
//! The contract is `plugin-api`'s, shared with the CLI: one `Plugin` identity,
//! one `PreContext`/`FallbackContext`, and separate capability vectors for
//! normalize, pre-ledger, fallback, and post-answer refinement. The reader's
//! pre answer is its typed `Reply`; the CLI's is `PluginAnswer`.

pub use plugin_api::{
    FallbackContext, FallbackOutput, FallbackPlugin, NormalizePlugin, Plugin, PreContext,
    PrePlugin, RefinePlugin,
};

use crate::query::{Reply, calculation_reply, optimize_reply};

/// A courtesy is not a claim. A leading one is stripped before routing; a
/// bare one is answered as a remark, with no span and no ledger row.
pub struct FormalityPlugin;

impl Plugin for FormalityPlugin {
    fn name(&self) -> &'static str {
        "formality"
    }
}

impl NormalizePlugin for FormalityPlugin {
    fn normalize(&self, question: &str) -> Option<String> {
        plugin_api::strip_formality(question)
    }
}

impl PrePlugin for FormalityPlugin {
    type Answer = Reply;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<Reply> {
        let formality = plugin_api::formality_only(ctx.question)?;
        Some(Reply::remark(
            ctx.question,
            plugin_api::formality_reply(formality),
        ))
    }
}

#[derive(Default)]
pub struct Registry {
    order: Vec<&'static str>,
    normalize: Vec<Box<dyn NormalizePlugin>>,
    pre: Vec<Box<dyn PrePlugin<Answer = Reply>>>,
    fallback: Vec<Box<dyn FallbackPlugin>>,
    refine: Vec<Box<dyn RefinePlugin<Answer = Reply>>>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Default reader registry with the built-in formality and `MathLpPlugin`.
    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        reg.register_normalize(Box::new(FormalityPlugin));
        reg.register_pre(Box::new(FormalityPlugin));
        reg.register_pre(Box::new(MathLpPlugin));
        reg
    }

    fn note(&mut self, name: &'static str) {
        if !self.order.contains(&name) {
            self.order.push(name);
        }
    }

    pub fn register_pre(&mut self, plugin: Box<dyn PrePlugin<Answer = Reply>>) {
        if !self
            .pre
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.pre.push(plugin);
        }
    }

    pub fn register_normalize(&mut self, plugin: Box<dyn NormalizePlugin>) {
        if !self
            .normalize
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.normalize.push(plugin);
        }
    }

    pub fn register_fallback(&mut self, plugin: Box<dyn FallbackPlugin>) {
        if !self
            .fallback
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.fallback.push(plugin);
        }
    }

    pub fn register_refine(&mut self, plugin: Box<dyn RefinePlugin<Answer = Reply>>) {
        if !self
            .refine
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.refine.push(plugin);
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.order.contains(&name)
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.order.clone()
    }

    pub fn normalize(&self, question: &str) -> String {
        let mut current = question.to_string();
        for plugin in &self.normalize {
            if let Some(next) = plugin.normalize(&current) {
                current = next;
            }
        }
        current
    }

    pub fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<Reply> {
        self.pre.iter().find_map(|plugin| plugin.resolve_pre(ctx))
    }

    pub fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        self.fallback
            .iter()
            .find_map(|plugin| plugin.resolve_fallback(ctx))
    }

    pub fn refine_reply(&self, question: &str, reply: &mut Reply, document: Option<&str>) {
        for plugin in &self.refine {
            plugin.refine_reply(question, reply, document);
        }
    }
}

/// Built-in math plugin: a thin `Reply` adapter over `plugin-calc` and
/// `plugin-lp`.
pub struct MathLpPlugin;

impl Plugin for MathLpPlugin {
    fn name(&self) -> &'static str {
        "math-lp"
    }
}

impl PrePlugin for MathLpPlugin {
    type Answer = Reply;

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
    }

    impl NormalizePlugin for TestNormPlugin {
        fn normalize(&self, question: &str) -> Option<String> {
            question
                .strip_prefix("pls ")
                .map(|rest| rest.trim().to_string())
        }
    }

    #[test]
    fn registry_runs_hooks_in_order() {
        let mut reg = Registry::new();
        reg.register_normalize(Box::new(TestNormPlugin));
        reg.register_pre(Box::new(MathLpPlugin));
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

    struct TestFallback;

    impl Plugin for TestFallback {
        fn name(&self) -> &'static str {
            "test-fallback"
        }
    }

    impl FallbackPlugin for TestFallback {
        fn resolve_fallback(&self, _ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
            None
        }
    }

    struct TestRefine;

    impl Plugin for TestRefine {
        fn name(&self) -> &'static str {
            "test-refine"
        }
    }

    impl RefinePlugin for TestRefine {
        type Answer = Reply;

        fn refine_reply(&self, _question: &str, answer: &mut Reply, _document: Option<&str>) {
            answer.notes.push("refined".to_string());
        }
    }

    #[test]
    fn a_courtesy_is_stripped_or_answered() {
        let reg = Registry::with_defaults();
        assert_eq!(reg.normalize("Hello, what is Germany?"), "what is Germany?");
        let reply = reg
            .resolve_pre(&PreContext {
                question: "hello",
                document: None,
            })
            .expect("a bare greeting is answered");
        assert!(matches!(reply.verdict, crate::query::Verdict::Remark(_)));
        assert!(reply.to_string().contains("Hello"));
        assert!(
            reg.resolve_pre(&PreContext {
                question: "what is Germany?",
                document: None,
            })
            .is_none()
        );
    }

    #[test]
    fn fallback_and_refine_hooks_are_wired() {
        let mut reg = Registry::new();
        reg.register_fallback(Box::new(TestFallback));
        reg.register_refine(Box::new(TestRefine));
        assert!(reg.has("test-fallback"));
        assert!(reg.has("test-refine"));
        assert!(
            reg.resolve_fallback(&FallbackContext {
                question: "q",
                document: None,
                suggest: false,
            })
            .is_none()
        );
        let mut reply = Reply::unknown("q", "missing");
        reg.refine_reply("q", &mut reply, None);
        assert!(reply.notes.iter().any(|note| note == "refined"));
    }
}
