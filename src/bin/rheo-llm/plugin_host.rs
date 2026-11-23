//! Static build-time plugin host for the `rheo-llm` CLI.
//!
//! Plugins register in `plugins.rs` at the repository root via
//! `plugins::register(&mut registry)`. Hooks cover prompt ingest (`normalize`),
//! pre-ledger resolution (`math-lp`), post-unknown fallback, command `--help`
//! lookup, and action planning/execution (`agent`).

use crate::cmd_help;
use plugin_bash::{self, Step};
use plugin_lp::Answer;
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

    fn plan_action(&self, _ctx: &ActionContext<'_>) -> Option<Result<Vec<Step>, String>> {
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

    pub(crate) fn plan_action(&self, ctx: &ActionContext<'_>) -> Option<Result<Vec<Step>, String>> {
        for plugin in &self.plugins {
            if let Some(out) = plugin.plan_action(ctx) {
                return Some(out);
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
        let matched = cmd_help::match_options(&help, modifier);
        if !matched.is_empty() {
            return Some((help.source, matched));
        }
        let dynamic = cmd_help::match_options_dynamic(&help, modifier, 5);
        if !dynamic.is_empty() {
            return Some((help.source, dynamic));
        }
        if let Some(subcommand) = cmd_help::match_subcommand(&help, modifier) {
            return Some((help.source, vec![subcommand]));
        }
        Some((help.source, Vec::new()))
    }

    fn detects_action(&self, prompt: &str) -> bool {
        looks_actionable(&clean_action_prompt(prompt))
    }

    fn plan_action(&self, ctx: &ActionContext<'_>) -> Option<Result<Vec<Step>, String>> {
        let prompt = clean_action_prompt(ctx.prompt);
        if !looks_actionable(&prompt) {
            return None;
        }
        Some(plugin_bash::plan(&prompt, ctx.root, ctx.pages, ctx.help))
    }
}

/// Strip a leading shell context and how-to framing so an imperative action can
/// be planned: "In bash, how do I make a file..." -> "make a file...".
fn clean_action_prompt(prompt: &str) -> String {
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
    // "make a hello world rust file" / "write a program" can be satisfied by
    // an attested code example in the selected library document.
    if (lower.starts_with("make a ")
        || lower.starts_with("create a ")
        || lower.starts_with("write a "))
        && (lower.contains(" file") || lower.contains(" program"))
    {
        return true;
    }
    // Append needs a quoted payload; otherwise "add a chapter" is a request,
    // not a file write.
    if lower.starts_with("append ") || lower.starts_with("add ") {
        return lower.contains('"') || lower.contains('\'');
    }
    // `run <cmd>` only counts when `<cmd>` is a real command, so "run the
    // solver" falls through to the math/answer path instead of becoming a shell
    // step.
    if let Some(rest) = lower
        .strip_prefix("run ")
        .or_else(|| lower.strip_prefix("execute "))
    {
        let command = rest.split_whitespace().next().unwrap_or("");
        return !command.is_empty() && plugin_bash::command_on_path(command);
    }
    const ACTIONS: &[&str] = &[
        "cd ",
        "change current directory",
        "change the current directory",
        "change working directory",
        "change directory",
        "go to ",
        "enter ",
        "create a folder",
        "create folder",
        "make a folder",
        "create a directory",
        "create directory",
        "make a directory",
        "mkdir ",
        "create a file",
        "create file",
        "make a file",
        "write a file",
        "touch ",
        "list files",
        "list directory",
    ];
    ACTIONS.iter().any(|prefix| lower.starts_with(prefix))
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
        assert!(
            steps[0].command.contains("printf '%s\\n' 'cat' > test.txt"),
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
