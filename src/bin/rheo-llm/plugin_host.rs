//! Static build-time plugin host for the `rheo-llm` CLI.
//!
//! Plugins register in `plugins.rs` at the repository root via
//! `plugins::register(&mut registry)`. Hooks cover prompt ingest (`normalize`),
//! pre-ledger resolution (`math-lp`), post-unknown fallback, command `--help`
//! lookup, and action planning/execution (`agent`).

use crate::cmd_help;
use plugin_bash::{self, Step};
use plugin_lp::Answer;
use plugin_lsp::{self, EditStep, Report};
use rheo_reason::json::Json;
use std::path::Path;

pub(crate) struct FallbackContext<'a> {
    pub(crate) question: &'a str,
    #[allow(dead_code)]
    pub(crate) suggest: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FallbackOutput {
    pub(crate) source: String,
    pub(crate) lines: Vec<(String, String)>,
}

/// One step of a mixed plan: a shell command, a code edit, or a read report.
#[derive(Debug, Clone)]
pub(crate) enum PlanStep {
    Shell(Step),
    Edit(EditStep),
    /// A literal search resolved to function ranges by the language server.
    Located(plugin_lsp::Located),
    Report(Report),
}

impl PlanStep {
    pub(crate) fn is_read_only(&self) -> bool {
        matches!(self, Self::Report(_) | Self::Located(_))
    }
}

pub(crate) struct PreContext<'a> {
    pub(crate) question: &'a str,
}

pub(crate) struct PreOutput {
    pub(crate) text: String,
    pub(crate) json: String,
    pub(crate) exit: u8,
}

pub(crate) struct ActionContext<'a> {
    pub(crate) prompt: &'a str,
    pub(crate) root: &'a Path,
    pub(crate) pages: &'a [plugin_bash::Page],
    pub(crate) help: &'a plugin_bash::HelpLookup<'a>,
}

pub(crate) trait CliPlugin: Send + Sync {
    fn name(&self) -> &'static str;

    fn normalize(&self, _question: &str) -> Option<String> {
        None
    }

    fn resolve_fallback(&self, _ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        None
    }

    fn lookup_command_flags(
        &self,
        _cmd: &str,
        _modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)> {
        None
    }

    fn resolve_pre(&self, _ctx: &PreContext<'_>) -> Option<PreOutput> {
        None
    }

    fn detects_action(&self, _prompt: &str) -> bool {
        false
    }

    fn plan_action(&self, _ctx: &ActionContext<'_>) -> Option<Result<Vec<PlanStep>, String>> {
        None
    }
}

#[derive(Default)]
pub(crate) struct CliRegistry {
    plugins: Vec<Box<dyn CliPlugin>>,
}

impl CliRegistry {
    pub(crate) fn load() -> Self {
        let mut reg = Self {
            plugins: Vec::new(),
        };
        crate::plugins::register(&mut reg);
        reg
    }

    pub(crate) fn register(&mut self, plugin: Box<dyn CliPlugin>) {
        if !self.has(plugin.name()) {
            self.plugins.push(plugin);
        }
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.plugins.iter().any(|plugin| plugin.name() == name)
    }

    pub(crate) fn names(&self) -> Vec<&'static str> {
        self.plugins.iter().map(|plugin| plugin.name()).collect()
    }

    pub(crate) fn normalize(&self, question: &str) -> String {
        let mut out = question.to_string();
        for plugin in &self.plugins {
            if let Some(next) = plugin.normalize(&out) {
                out = next;
            }
        }
        out
    }

    pub(crate) fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        for plugin in &self.plugins {
            if let Some(out) = plugin.resolve_fallback(ctx) {
                return Some(out);
            }
        }
        None
    }

    pub(crate) fn lookup_command_flags(
        &self,
        cmd: &str,
        modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)> {
        for plugin in &self.plugins {
            if let Some(found) = plugin.lookup_command_flags(cmd, modifier) {
                return Some(found);
            }
        }
        None
    }

    pub(crate) fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PreOutput> {
        for plugin in &self.plugins {
            if let Some(out) = plugin.resolve_pre(ctx) {
                return Some(out);
            }
        }
        None
    }

    pub(crate) fn detects_action(&self, prompt: &str) -> bool {
        self.plugins
            .iter()
            .any(|plugin| plugin.detects_action(prompt))
    }

    pub(crate) fn plan_action(
        &self,
        ctx: &ActionContext<'_>,
    ) -> Option<(&'static str, Result<Vec<PlanStep>, String>)> {
        for plugin in &self.plugins {
            if let Some(out) = plugin.plan_action(ctx) {
                return Some((plugin.name(), out));
            }
        }
        None
    }
}

/// Basic prompt/response math: exact arithmetic and unit conversion.
pub(crate) struct CalcPlugin;

impl CliPlugin for CalcPlugin {
    fn name(&self) -> &'static str {
        "calc"
    }

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PreOutput> {
        match plugin_calc::parse(ctx.question) {
            Ok(Some(calc)) => Some(PreOutput {
                text: format!("= {}\n{}", calc.exact, calc.proof),
                json: Json::object(vec![
                    ("status", Json::string("answer")),
                    ("kind", Json::string("calculation")),
                    ("expression", Json::string(&calc.expression)),
                    ("exact", Json::string(&calc.exact)),
                    ("proof", Json::string(&calc.proof)),
                ])
                .render(),
                exit: 0,
            }),
            Ok(None) => None,
            Err(reason) => Some(PreOutput {
                text: format!("refused: {reason}"),
                json: Json::object(vec![
                    ("status", Json::string("refused")),
                    ("reason", Json::string(&reason)),
                ])
                .render(),
                exit: 1,
            }),
        }
    }
}

/// Soyster robust LP (`plugin-lp`).
pub(crate) struct MathLpPlugin;

impl CliPlugin for MathLpPlugin {
    fn name(&self) -> &'static str {
        "math-lp"
    }

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PreOutput> {
        match plugin_lp::answer(ctx.question, None) {
            Answer::Solved {
                solution,
                citations,
            } => {
                let mut text = String::new();
                text.push_str(&format!(
                    "status: optimal\nobjective ({}): {}",
                    solution.objective_label, solution.objective
                ));
                if let Some(unit) = &solution.objective_unit {
                    text.push(' ');
                    text.push_str(unit);
                }
                text.push('\n');
                for (name, value, integer) in &solution.values {
                    text.push_str(&format!(
                        "  {name} = {value}{}\n",
                        if *integer { " (integer)" } else { "" }
                    ));
                }
                text.push_str(&format!("certificate: {}", solution.certificate));
                let values: Vec<Json> = solution
                    .values
                    .iter()
                    .map(|(name, value, integer)| {
                        Json::object(vec![
                            ("name", Json::string(name)),
                            ("value", Json::number(*value)),
                            ("integer", Json::bool(*integer)),
                        ])
                    })
                    .collect();
                let citations: Vec<Json> = citations
                    .iter()
                    .map(|citation| {
                        Json::object(vec![
                            ("label", Json::string(&citation.label)),
                            ("value", Json::string(&citation.value)),
                            ("unit", Json::string(&citation.unit)),
                            ("page", Json::number(citation.page)),
                            ("sentence", Json::string(&citation.sentence)),
                        ])
                    })
                    .collect();
                Some(PreOutput {
                    text,
                    json: Json::object(vec![
                        ("status", Json::string("answer")),
                        ("kind", Json::string("optimization")),
                        (
                            "sense",
                            Json::string(match solution.sense {
                                plugin_lp::Sense::Maximize => "maximize",
                                plugin_lp::Sense::Minimize => "minimize",
                            }),
                        ),
                        ("objective_label", Json::string(&solution.objective_label)),
                        ("objective", Json::number(solution.objective)),
                        ("values", Json::array(values)),
                        ("certificate", Json::string(&solution.certificate)),
                        ("citations", Json::array(citations)),
                    ])
                    .render(),
                    exit: 0,
                })
            }
            Answer::Refused(reason) => Some(PreOutput {
                text: format!("refused: {reason}"),
                json: Json::object(vec![
                    ("status", Json::string("refused")),
                    ("reason", Json::string(&reason)),
                ])
                .render(),
                exit: 1,
            }),
            _ => None,
        }
    }
}

/// Resolve one modifier clause against a command's own help: exact flag
/// words, then documented values, then a subcommand whose own help explains
/// the remaining words (`git status short` -> `git status --short`).
fn resolve_modifier(
    cmd: &str,
    doc: &cmd_help::HelpDoc,
    modifier: &str,
) -> Option<Vec<(String, String)>> {
    // An exact subcommand name is unambiguous: `cargo build with verbose` is
    // the build command, not the global `--verbose` flag.
    let first = modifier.split_whitespace().next().unwrap_or("");
    let exact = cmd_help::exact_subcommand(doc, first);
    if exact.is_none()
        && let Some(flags) = resolve_flags(doc, modifier)
    {
        return Some(flags);
    }
    if let Some((name, line)) = exact {
        let mut found = vec![(name.clone(), line)];
        let rest = strip_word(modifier, &name);
        if !rest.is_empty() {
            let sub = cmd_help::fetch_sub(cmd, &name)?;
            found.extend(resolve_flags(&sub, rest)?);
        }
        return Some(found);
    }
    // A paraphrase match (`compile` -> `build`) names no words to carry over;
    // its own help may still explain modifiers, but a miss is not a failure.
    let (name, line) = cmd_help::match_subcommand(doc, modifier)?;
    let mut found = vec![(name.clone(), line)];
    if let Some(sub) = cmd_help::fetch_sub(cmd, &name)
        && let Some(flags) = resolve_flags(&sub, modifier)
    {
        found.extend(flags);
    }
    Some(found)
}

/// Flags only: covered words and flag names first, then documented `=VALUE`
/// choices that the other words do not cover (`date created` -> `creation`).
fn resolve_flags(doc: &cmd_help::HelpDoc, modifier: &str) -> Option<Vec<(String, String)>> {
    let strict = cmd_help::match_options(doc, modifier);
    if !strict.is_empty() {
        return Some(strict);
    }
    let dynamic = cmd_help::match_options_dynamic(doc, modifier, 5);
    (!dynamic.is_empty()).then_some(dynamic)
}

/// Remove the matched subcommand word from a clause, keeping the rest.
fn strip_word<'a>(text: &'a str, word: &str) -> &'a str {
    match text.find(word) {
        Some(index) => {
            let (head, tail) = text.split_at(index);
            let rest = &tail[word.len()..];
            if head.trim().is_empty() {
                rest.trim()
            } else {
                text.trim()
            }
        }
        None => text.trim(),
    }
}

/// The default agent plugin: action planning/execution plus the read-only
/// `--help`/`man` fallback and flag lookup that planning depends on.
pub(crate) struct AgentPlugin;

impl CliPlugin for AgentPlugin {
    fn name(&self) -> &'static str {
        "agent"
    }

    fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        let cmd = cmd_help::detect_command(ctx.question)?;
        let help = cmd_help::fetch(&cmd)?;
        let mut matches = cmd_help::match_options(&help, ctx.question);
        if matches.is_empty() {
            matches = cmd_help::match_options_partial(&help, ctx.question, 5);
        }
        if matches.is_empty()
            && let Some(subcommand) = cmd_help::match_subcommand(&help, ctx.question)
        {
            matches.push(subcommand);
        }
        if matches.is_empty() {
            return None;
        }
        let lines = matches
            .into_iter()
            .take(5)
            .map(|(flag, quote)| (format!("{cmd} {flag}"), quote))
            .collect();
        Some(FallbackOutput {
            source: help.source,
            lines,
        })
    }

    fn lookup_command_flags(
        &self,
        cmd: &str,
        modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)> {
        let help = cmd_help::fetch(cmd)?;
        let mut matched = Vec::new();
        // Independent modifier clauses each bind to their own attested option:
        // `with human readable sizes and sorted by size` -> `-h --sort=size`.
        for part in modifier.split(" and ") {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            match resolve_modifier(cmd, &help, part) {
                Some(found) => matched.extend(found),
                // The help was read; nothing in it explains this clause.
                None => return Some((help.source, Vec::new())),
            }
        }
        Some((help.source, matched))
    }

    fn detects_action(&self, prompt: &str) -> bool {
        looks_actionable(&clean_action_prompt(prompt))
    }

    fn plan_action(&self, ctx: &ActionContext<'_>) -> Option<Result<Vec<PlanStep>, String>> {
        let prompt = clean_action_prompt(ctx.prompt);
        if !looks_actionable(&prompt) {
            return None;
        }
        Some(
            plugin_bash::plan(&prompt, ctx.root, ctx.pages, ctx.help)
                .map(|steps| steps.into_iter().map(PlanStep::Shell).collect()),
        )
    }
}

/// Code queries and edits through rust-analyzer, composed with bash clauses in
/// prompt order. Registered before `agent`: pure shell prompts fall through.
pub(crate) struct LspPlugin;

impl CliPlugin for LspPlugin {
    fn name(&self) -> &'static str {
        "lsp"
    }

    fn detects_action(&self, prompt: &str) -> bool {
        plugin_lsp::detects(&clean_action_prompt(prompt))
    }

    fn plan_action(&self, ctx: &ActionContext<'_>) -> Option<Result<Vec<PlanStep>, String>> {
        let prompt = clean_action_prompt(ctx.prompt);
        let clauses = plugin_bash::split_clauses(&prompt);
        if !clauses
            .iter()
            .any(|clause| plugin_lsp::detects_clause(clause))
        {
            return None;
        }
        Some(plan_mixed(&clauses, ctx))
    }
}

/// One LSP session per prompt, one bash planner state across shell clauses.
fn plan_mixed(clauses: &[String], ctx: &ActionContext<'_>) -> Result<Vec<PlanStep>, String> {
    let mut session = plugin_lsp::Session::open(ctx.root)?;
    let mut planner = plugin_bash::Planner::new(ctx.root);
    let planned = (|| -> Result<Vec<PlanStep>, String> {
        let mut steps = Vec::new();
        for clause in clauses {
            if let Some(step) = plugin_lsp::plan_clause(&mut session, clause, ctx.root) {
                steps.push(match step? {
                    plugin_lsp::Step::Report(report) => PlanStep::Report(report),
                    plugin_lsp::Step::Located(located) => PlanStep::Located(located),
                    plugin_lsp::Step::Edit(edit) => PlanStep::Edit(edit),
                });
                continue;
            }
            for step in planner.clause(clause, ctx.root, ctx.pages, ctx.help)? {
                steps.push(PlanStep::Shell(step));
            }
        }
        Ok(steps)
    })();
    session.shutdown();
    planned
}

/// Strip a leading shell context and how-to framing so an imperative action can
/// be planned: "In bash, how do I make a file..." -> "make a file...".
pub(crate) fn clean_action_prompt(prompt: &str) -> String {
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
    text
}

/// Conservative action detection: a supported imperative prefix, and not a
/// question. Unsupported action verbs fall through to the normal answer path.
fn looks_actionable(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    const QUESTIONS: &[&str] = &[
        "who ",
        "what ",
        "when ",
        "where ",
        "why ",
        "how ",
        "which ",
        "whose ",
        "does ",
        "did ",
        "is ",
        "are ",
        "was ",
        "were ",
        "can ",
        "could ",
        "should ",
        "would ",
        "will ",
        "tell ",
        "explain ",
        "describe ",
        "summarize ",
        "summarise ",
        "show me ",
    ];
    if QUESTIONS.iter().any(|prefix| lower.starts_with(prefix)) {
        return false;
    }
    plugin_bash::recognizes(prompt)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Named(&'static str);

    impl CliPlugin for Named {
        fn name(&self) -> &'static str {
            self.0
        }

        fn resolve_fallback(&self, _ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
            Some(FallbackOutput {
                source: self.0.to_string(),
                lines: Vec::new(),
            })
        }
    }

    #[test]
    fn registry_runs_plugins_in_registration_order() {
        let mut registry = CliRegistry::default();
        registry.register(Box::new(Named("first")));
        registry.register(Box::new(Named("second")));
        assert_eq!(registry.names(), vec!["first", "second"]);
        let output = registry
            .resolve_fallback(&FallbackContext {
                question: "",
                suggest: false,
            })
            .expect("first plugin wins");
        assert_eq!(output.source, "first");
    }

    #[test]
    fn agent_detection_requires_a_real_command_after_run() {
        assert!(AgentPlugin.detects_action("run ls sorted by name"));
        assert!(!AgentPlugin.detects_action("run the solver"));
        assert!(!AgentPlugin.detects_action("what is ownership?"));
        assert!(AgentPlugin.detects_action("create a folder called test"));
    }
}

#[cfg(test)]
mod action_prompt_tests {
    use super::*;

    #[test]
    fn agent_detects_contextual_how_to_file_creation() {
        let prompt = "In bash, how do I make a file test.txt with cat in it?";
        assert!(AgentPlugin.detects_action(prompt));
        let help = |_cmd: &str, _modifier: &str| None;
        let ctx = ActionContext {
            prompt,
            root: Path::new("/tmp"),
            pages: &[],
            help: &help,
        };
        let steps = AgentPlugin
            .plan_action(&ctx)
            .expect("action")
            .expect("plan");
        assert_eq!(steps.len(), 1);
        let PlanStep::Shell(step) = &steps[0] else {
            panic!("expected a shell step: {steps:?}");
        };
        assert!(
            step.command.contains("printf '%s\\n' 'cat' > test.txt"),
            "{steps:?}"
        );
    }

    #[test]
    fn how_to_without_an_action_still_falls_through() {
        assert!(!AgentPlugin.detects_action("How do I use canvas?"));
        assert!(!AgentPlugin.detects_action("What is ownership in Rust?"));
    }

    #[test]
    fn detects_a_code_example_request() {
        assert!(AgentPlugin.detects_action("How do I make a hello world rust file?"));
    }
}
