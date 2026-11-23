//! Static build-time plugin host for the `rheo-llm` CLI.
//!
//! A plugin declares capabilities one at a time: `pre`, `normalize`,
//! `fallback`, `help`, or `action`. `plugins.rs` registers each capability
//! separately and the registry keeps one vector per capability. Shared
//! contexts live in `plugin-api`; plugin crates never depend on one another.
//! The host still owns plan composition, approval, execution, and
//! verification (see `docs/decisions/0118-plugin-foundation.md`).

use crate::cmd_help;
pub(crate) use plugin_api::{
    ActionContext, FallbackContext, FallbackOutput, PreContext, PreOutput,
};
use plugin_api::{
    ActionPlugin, Claim, ClausePlanner, FallbackPlugin, HelpProvider, NormalizePlugin, Plan,
    PlanFailure, Plugin, PrePlugin, StepKind, Verifier, split_clauses,
};
use plugin_lp::Answer;
use rheo_reason::json::Json;
use std::path::Path;

/// Capability-separated plugin registry. Registration order is precedence
/// within a capability; the name order follows first registration.
#[derive(Default)]
pub(crate) struct CliRegistry {
    order: Vec<&'static str>,
    normalize: Vec<Box<dyn NormalizePlugin>>,
    pre: Vec<Box<dyn PrePlugin<Answer = PreOutput>>>,
    fallback: Vec<Box<dyn FallbackPlugin>>,
    help: Vec<Box<dyn HelpProvider>>,
    actions: Vec<Box<dyn ActionPlugin>>,
    verifiers: Vec<Box<dyn Verifier>>,
}

impl CliRegistry {
    pub(crate) fn load() -> Self {
        let mut reg = Self::default();
        crate::plugins::register(&mut reg);
        reg
    }

    fn note(&mut self, name: &'static str) {
        if !self.order.contains(&name) {
            self.order.push(name);
        }
    }

    #[allow(dead_code)]
    pub(crate) fn register_normalize(&mut self, plugin: Box<dyn NormalizePlugin>) {
        if !self
            .normalize
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.normalize.push(plugin);
        }
    }

    pub(crate) fn register_pre(&mut self, plugin: Box<dyn PrePlugin<Answer = PreOutput>>) {
        if !self
            .pre
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.pre.push(plugin);
        }
    }

    pub(crate) fn register_fallback(&mut self, plugin: Box<dyn FallbackPlugin>) {
        if !self
            .fallback
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.fallback.push(plugin);
        }
    }

    pub(crate) fn register_help(&mut self, plugin: Box<dyn HelpProvider>) {
        if !self
            .help
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.help.push(plugin);
        }
    }

    pub(crate) fn register_action(&mut self, plugin: Box<dyn ActionPlugin>) {
        if !self
            .actions
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.note(plugin.name());
            self.actions.push(plugin);
        }
    }

    /// A verifier is a service, not a prompt capability: it does not change
    /// the visible plugin order.
    pub(crate) fn register_verifier(&mut self, plugin: Box<dyn Verifier>) {
        if !self
            .verifiers
            .iter()
            .any(|existing| existing.name() == plugin.name())
        {
            self.verifiers.push(plugin);
        }
    }

    pub(crate) fn verifier(&self, root: &std::path::Path) -> Option<&dyn Verifier> {
        self.verifiers
            .iter()
            .map(|verifier| verifier.as_ref())
            .find(|verifier| verifier.detects(root))
    }

    pub(crate) fn normalize(&self, question: &str) -> String {
        let mut out = question.to_string();
        for plugin in &self.normalize {
            if let Some(next) = plugin.normalize(&out) {
                out = next;
            }
        }
        out
    }

    /// Whether an external-source fallback exists. The ask surface uses this
    /// instead of naming the `agent` plugin.
    pub(crate) fn has_fallback(&self) -> bool {
        !self.fallback.is_empty()
    }

    pub(crate) fn names(&self) -> Vec<&'static str> {
        self.order.clone()
    }

    pub(crate) fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PreOutput> {
        self.pre.iter().find_map(|plugin| plugin.resolve_pre(ctx))
    }

    pub(crate) fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        self.fallback
            .iter()
            .find_map(|plugin| plugin.resolve_fallback(ctx))
    }

    pub(crate) fn lookup_command_flags(
        &self,
        cmd: &str,
        modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)> {
        self.help
            .iter()
            .find_map(|plugin| plugin.lookup_command_flags(cmd, modifier))
    }

    pub(crate) fn detects_action(&self, prompt: &str) -> bool {
        self.actions
            .iter()
            .any(|plugin| plugin.detects_action(prompt))
    }

    /// Split the prompt once, then ask each action plugin, in registration
    /// order, to plan each clause. The first claim wins; state (the shell
    /// cwd, one LSP session) spans clauses in prompt order.
    pub(crate) fn plan_action(&self, ctx: &ActionContext<'_>) -> Option<Result<Plan, PlanFailure>> {
        let clauses = split_clauses(ctx.prompt, &|tail| {
            plugin_bash::starts_action(tail) || plugin_lsp::detects_clause(tail)
        });
        let mut planners: Vec<Box<dyn ClausePlanner + '_>> = self
            .actions
            .iter()
            .map(|plugin| plugin.planner(ctx))
            .collect();
        let mut plan: Plan = Vec::new();
        let mut claimed_any = false;
        for clause in &clauses {
            let mut claimed = false;
            for planner in &mut planners {
                match planner.plan(clause) {
                    Claim::NotMine => continue,
                    Claim::Plan(steps) => {
                        plan.extend(steps);
                        claimed = true;
                        claimed_any = true;
                        break;
                    }
                    Claim::Help(error) => {
                        for planner in &mut planners {
                            planner.finish();
                        }
                        return Some(Err(PlanFailure::Help(error)));
                    }
                    Claim::Refuse(error) => {
                        for planner in &mut planners {
                            planner.finish();
                        }
                        return Some(Err(PlanFailure::Refuse(error)));
                    }
                }
            }
            if !claimed && claimed_any {
                for planner in &mut planners {
                    planner.finish();
                }
                return Some(Err(PlanFailure::Refuse(format!(
                    "cannot plan `{clause}` after an action clause"
                ))));
            }
        }
        for planner in &mut planners {
            planner.finish();
        }
        (!plan.is_empty()).then_some(Ok(plan))
    }
}

/// Basic prompt/response math: exact arithmetic and unit conversion.
pub(crate) struct CalcPlugin;

impl Plugin for CalcPlugin {
    fn name(&self) -> &'static str {
        "calc"
    }
}

impl PrePlugin for CalcPlugin {
    type Answer = PreOutput;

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

impl Plugin for MathLpPlugin {
    fn name(&self) -> &'static str {
        "math-lp"
    }
}

impl PrePlugin for MathLpPlugin {
    type Answer = PreOutput;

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

impl Plugin for AgentPlugin {
    fn name(&self) -> &'static str {
        "agent"
    }
}

impl FallbackPlugin for AgentPlugin {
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
            suggestion: None,
        })
    }
}

impl HelpProvider for AgentPlugin {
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
}

impl ActionPlugin for AgentPlugin {
    fn detects_action(&self, prompt: &str) -> bool {
        looks_actionable(&clean_action_prompt(prompt))
    }

    fn planner<'a>(&'a self, ctx: &'a ActionContext<'a>) -> Box<dyn ClausePlanner + 'a> {
        Box::new(ShellPlanner {
            planner: plugin_bash::Planner::new(ctx.root),
            ctx,
        })
    }
}

struct ShellPlanner<'a> {
    planner: plugin_bash::Planner,
    ctx: &'a ActionContext<'a>,
}

impl ClausePlanner for ShellPlanner<'_> {
    fn plan(&mut self, clause: &str) -> Claim {
        let clause = clean_action_prompt(clause);
        if !plugin_bash::recognizes_clause(&clause) {
            return Claim::NotMine;
        }
        match self
            .planner
            .clause(&clause, self.ctx.root, self.ctx.pages, self.ctx.help)
        {
            Ok(steps) => Claim::Plan(
                steps
                    .into_iter()
                    .map(|step| Box::new(step) as Box<dyn StepKind>)
                    .collect(),
            ),
            Err(error) => Claim::Help(error),
        }
    }
}

/// Code queries and edits through rust-analyzer, composed with bash clauses in
/// prompt order. Registered before `agent`: pure shell prompts fall through.
pub(crate) struct LspPlugin {
    pub(crate) profile: plugin_lsp::LanguageProfile,
}

impl LspPlugin {
    pub(crate) fn rust() -> Self {
        Self {
            profile: plugin_lsp::RUST,
        }
    }
}

impl Plugin for LspPlugin {
    fn name(&self) -> &'static str {
        "lsp"
    }
}

impl ActionPlugin for LspPlugin {
    fn detects_action(&self, prompt: &str) -> bool {
        plugin_lsp::detects(&clean_action_prompt(prompt))
    }

    fn planner<'a>(&'a self, ctx: &'a ActionContext<'a>) -> Box<dyn ClausePlanner + 'a> {
        Box::new(LspPlanner {
            ctx,
            profile: self.profile,
            session: None,
        })
    }
}

/// One lazily opened LSP session. A shell-only prompt never pays for it.
struct LspPlanner<'a> {
    ctx: &'a ActionContext<'a>,
    profile: plugin_lsp::LanguageProfile,
    session: Option<plugin_lsp::Session>,
}

impl ClausePlanner for LspPlanner<'_> {
    fn plan(&mut self, clause: &str) -> Claim {
        if !plugin_lsp::detects_clause(clause) {
            return Claim::NotMine;
        }
        if self.session.is_none() {
            match plugin_lsp::Session::open_with(self.ctx.root, self.profile) {
                Ok(session) => self.session = Some(session),
                Err(error) => return Claim::Refuse(error),
            }
        }
        let session = self.session.as_mut().expect("session opened");
        match plugin_lsp::plan_clause(session, clause, self.ctx.root) {
            Some(Ok(plan)) => Claim::Plan(plan),
            Some(Err(error)) => Claim::Refuse(error),
            None => Claim::NotMine,
        }
    }

    fn finish(&mut self) {
        if let Some(session) = self.session.take() {
            session.shutdown();
        }
    }
}

/// Plan a bash prompt without executing it. The service and the agent share
/// this path; the host owns the command-help lookup.
pub(crate) fn plan_shell(prompt: &str, root: &Path) -> Result<Vec<plugin_bash::Step>, String> {
    let cleaned = clean_action_prompt(prompt);
    if !plugin_bash::recognizes(&cleaned) {
        return Err("not a recognized bash action".to_string());
    }
    plugin_bash::plan(&cleaned, root, &[], &|cmd, modifier| {
        AgentPlugin.lookup_command_flags(cmd, modifier)
    })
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

    impl Plugin for Named {
        fn name(&self) -> &'static str {
            self.0
        }
    }

    impl FallbackPlugin for Named {
        fn resolve_fallback(&self, _ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
            Some(FallbackOutput {
                source: self.0.to_string(),
                lines: Vec::new(),
                suggestion: None,
            })
        }
    }

    #[test]
    fn registry_runs_plugins_in_registration_order() {
        let mut registry = CliRegistry::default();
        registry.register_fallback(Box::new(Named("first")));
        registry.register_fallback(Box::new(Named("second")));
        assert_eq!(registry.names(), vec!["first", "second"]);
        let output = registry
            .resolve_fallback(&FallbackContext {
                question: "",
                document: None,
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
        let mut planner = AgentPlugin.planner(&ctx);
        let Claim::Plan(steps) = planner.plan(prompt) else {
            panic!("expected a shell plan");
        };
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].command(), Some("printf '%s\\n' 'cat' > test.txt"));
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
