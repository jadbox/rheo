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

use crate::query::Reply;
use std::sync::OnceLock;

type RegistryFactory = fn() -> Registry;
static DEFAULT_FACTORY: OnceLock<RegistryFactory> = OnceLock::new();

/// Install the application plugin factory once. The reader core stays free of
/// concrete plugin crates; composition lives in `rheo-read-plugins`.
pub fn install_default_registry(factory: RegistryFactory) {
    let _ = DEFAULT_FACTORY.set(factory);
}

/// The installed application registry, or an empty registry when no
/// composition root installed one.
pub fn default_registry() -> Registry {
    DEFAULT_FACTORY
        .get()
        .copied()
        .map(|factory| factory())
        .unwrap_or_else(Registry::new)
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
    fn registry_runs_normalize_hooks_in_order() {
        let mut reg = Registry::new();
        reg.register_normalize(Box::new(TestNormPlugin));
        assert_eq!(reg.names(), vec!["test-norm"]);
        assert_eq!(reg.normalize("pls 2 + 2"), "2 + 2");
        assert!(reg.resolve_pre(&PreContext {
            question: "2 + 2",
            document: None,
        }).is_none());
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
