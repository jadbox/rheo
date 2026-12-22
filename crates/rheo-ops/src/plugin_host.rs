//! Static build-time plugin host for the `rheo` CLI.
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

    #[cfg(test)]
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

    /// Split the prompt once, then ask each action plugin, in registration
    /// order, to plan each clause. The first claim wins; state (the shell
    /// cwd, one LSP session) spans clauses in prompt order.
    pub(crate) fn plan_action(&self, ctx: &ActionContext<'_>) -> Option<Result<Plan, PlanFailure>> {
        // A response directive is syntax, not a clause.
        let prompt = rheo_host::reflect::strip_json_directive(ctx.prompt);
        let clauses = split_clauses(&prompt, &|tail| {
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

/// Exact linear algebra and bounded linear word problems (`plugin-linalg`).
pub(crate) struct LinalgPlugin;

impl Plugin for LinalgPlugin {
    fn name(&self) -> &'static str {
        "linalg"
    }
}

impl PrePlugin for LinalgPlugin {
    type Answer = PreOutput;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PreOutput> {
        match plugin_linalg::answer(ctx.question) {
            plugin_linalg::Answer::NotLinearAlgebra => None,
            plugin_linalg::Answer::Solved(solved) => {
                let values: Vec<Json> = solved
                    .values
                    .iter()
                    .map(|(name, value)| {
                        Json::object(vec![
                            ("name", Json::string(name)),
                            ("value", Json::string(value)),
                        ])
                    })
                    .collect();
                let spans: Vec<Json> = solved.spans.iter().map(Json::string).collect();
                let mut lines = vec![solved.result.clone(), solved.proof.clone()];
                if !solved.spans.is_empty() {
                    lines.push(format!("spans: {}", solved.spans.join(", ")));
                }
                Some(PreOutput {
                    text: lines.join("\n"),
                    json: Json::object(vec![
                        ("status", Json::string("answer")),
                        ("kind", Json::string("linear_algebra")),
                        ("plugin", Json::string("linalg")),
                        ("operation", Json::string(solved.kind)),
                        ("expression", Json::string(&solved.expression)),
                        ("result", Json::string(&solved.result)),
                        ("proof", Json::string(&solved.proof)),
                        ("values", Json::array(values)),
                        ("spans", Json::array(spans)),
                    ])
                    .render(),
                    exit: 0,
                })
            }
            plugin_linalg::Answer::Unknown(reason) => Some(PreOutput {
                text: format!("unknown: {reason}"),
                json: Json::object(vec![
                    ("status", Json::string("unknown")),
                    ("kind", Json::string("linear_algebra")),
                    ("plugin", Json::string("linalg")),
                    ("reason", Json::string(&reason)),
                ])
                .render(),
                exit: 1,
            }),
            plugin_linalg::Answer::Refused(reason) => Some(PreOutput {
                text: format!("refused: {reason}"),
                json: Json::object(vec![
                    ("status", Json::string("refused")),
                    ("kind", Json::string("linear_algebra")),
                    ("plugin", Json::string("linalg")),
                    ("reason", Json::string(&reason)),
                ])
                .render(),
                exit: 1,
            }),
        }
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
                    (
                        "next",
                        Json::string("rephrase the calculation or define the missing value"),
                    ),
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
            Answer::Notebook(answer) => {
                let status = match &answer.report.status {
                    plugin_lp::NotebookStatus::Feasible => "feasible",
                    plugin_lp::NotebookStatus::Optimal => "optimal",
                    plugin_lp::NotebookStatus::Infeasible => "infeasible",
                    plugin_lp::NotebookStatus::Unbounded => "unbounded",
                    plugin_lp::NotebookStatus::Unknown(_) => "unknown",
                };
                let resources: Vec<Json> = answer
                    .resources
                    .iter()
                    .map(|resource| {
                        Json::object(vec![
                            ("label", Json::string(&resource.label)),
                            ("unit", Json::string(&resource.unit)),
                            ("capacity", Json::number(resource.capacity)),
                            ("used", Json::number(resource.used)),
                        ])
                    })
                    .collect();
                let tasks: Vec<Json> = answer
                    .tasks
                    .iter()
                    .map(|task| {
                        Json::object(vec![
                            ("name", Json::string(&task.name)),
                            ("selected", Json::bool(task.selected)),
                            ("value", task.value.map_or(Json::Null, Json::number)),
                        ])
                    })
                    .collect();
                let allocations: Vec<Json> = if let Some(effort) = &answer.effort {
                    effort
                        .allocations
                        .iter()
                        .map(|(name, value)| {
                            Json::object(vec![
                                ("name", Json::string(name)),
                                ("value", Json::number(*value)),
                                ("unit", Json::string(&effort.unit)),
                            ])
                        })
                        .collect()
                } else if let Some(fairness) = &answer.fairness {
                    fairness
                        .allocations
                        .iter()
                        .map(|(name, value)| {
                            Json::object(vec![
                                ("name", Json::string(name)),
                                ("value", Json::number(*value)),
                            ])
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let minimum = answer
                    .fairness
                    .as_ref()
                    .map_or(Json::Null, |fairness| Json::number(fairness.minimum));
                let whatif = answer.whatif.as_ref().map_or(Json::Null, |whatif| {
                    Json::object(vec![
                        ("measure", Json::string(&whatif.measure)),
                        ("unit", Json::string(&whatif.unit)),
                        ("baseline", Json::number(whatif.baseline)),
                        ("after", Json::number(whatif.after)),
                        ("delta", Json::number(whatif.delta)),
                    ])
                });
                let conflict: Vec<Json> = answer.report.conflict.iter().map(Json::string).collect();
                Some(PreOutput {
                    text: answer.render_text(),
                    json: Json::object(vec![
                        ("status", Json::string(status)),
                        ("kind", Json::string("notebook")),
                        ("resources", Json::array(resources)),
                        ("tasks", Json::array(tasks)),
                        ("allocations", Json::array(allocations)),
                        ("minimum", minimum),
                        ("whatif", whatif),
                        ("conflict", Json::array(conflict)),
                    ])
                    .render(),
                    exit: 0,
                })
            }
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
                    (
                        "next",
                        Json::string("rephrase the calculation or define the missing value"),
                    ),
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
        rheo_host::cmd_help::lookup_command_flags(cmd, modifier)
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
        match self.planner.clause_with(
            &clause,
            self.ctx.root,
            self.ctx.pages,
            self.ctx.help,
            &plugin_bash::Oracles {
                merge: &|file, base, patch| {
                    plugin_lsp::merge_patch(self.ctx.root, file, base, patch).ok()
                },
                bind: &|file, source, tokens, name| {
                    plugin_lsp::bind_symbol(self.ctx.root, file, source, tokens, name).ok()
                },
            },
        ) {
            Ok(steps) => Claim::Plan(
                steps
                    .into_iter()
                    .map(|step| Box::new(step) as Box<dyn StepKind>)
                    .collect(),
            ),
            // A failed code-example request is a refusal, not a flag-lookup
            // miss: a command `--help` listing would hide the real reason.
            Err(error) if plugin_bash::is_code_request(&clause) => Claim::Refuse(error),
            Err(error) => Claim::Help(error),
        }
    }
}

/// A typed construction request: one sentence becomes a composed HTML/Rust
/// artifact. Planning is pure; a destination becomes a WriteStep.
pub(crate) struct BuildPlugin;

impl Plugin for BuildPlugin {
    fn name(&self) -> &'static str {
        "build"
    }
}

impl ActionPlugin for BuildPlugin {
    fn detects_action(&self, prompt: &str) -> bool {
        rheo_build::recognizes(prompt)
    }

    fn planner<'a>(&'a self, ctx: &'a ActionContext<'a>) -> Box<dyn ClausePlanner + 'a> {
        Box::new(BuildPlanner { ctx })
    }
}

struct BuildPlanner<'a> {
    ctx: &'a ActionContext<'a>,
}

impl ClausePlanner for BuildPlanner<'_> {
    fn plan(&mut self, clause: &str) -> Claim {
        if !rheo_build::recognizes(clause) {
            return Claim::NotMine;
        }
        let mut request = match rheo_build::parse_request(clause) {
            Ok(Some(request)) => request,
            Ok(None) => return Claim::NotMine,
            // A sentence the construction grammar recognizes but cannot parse
            // (`make an HTML page with a form`) may still be a book example;
            // let the shell/code planner attempt it before refusing.
            Err(_error) if plugin_bash::recognizes_clause(clause) => return Claim::NotMine,
            Err(error) => return Claim::Refuse(error),
        };
        if request.source.needs_scope() {
            let documents: Vec<String> =
                self.ctx.document.map(str::to_string).into_iter().collect();
            if let Err(error) = rheo_build::bind_scope(&mut request, &documents) {
                return Claim::Refuse(error);
            }
        }
        let data = if request.source == rheo_build::SourceSpec::Literal {
            rheo_build::SourceData::default()
        } else {
            if self.ctx.pages.is_empty() {
                return Claim::Refuse(
                    "the source document was not loaded; name it or pass --document".to_string(),
                );
            }
            let text = self
                .ctx
                .pages
                .iter()
                .map(|page| format!("\u{c}=== page {} ===\n{}", page.number, page.text))
                .collect::<String>();
            rheo_build::SourceData::from_text(&text)
        };
        let build = match rheo_build::solve_request(request, &data) {
            Ok(build) => build,
            Err(error) => return Claim::Refuse(error),
        };
        let rendered = match rheo_build::render(&build.artifact) {
            Ok(rendered) => rendered,
            Err(error) => return Claim::Refuse(error),
        };
        let source = build.source.clone();
        let basis = build.basis;
        let step: Box<dyn StepKind> = match build.destination {
            Some(path) => {
                let title = match &source {
                    Some(source) => format!("build {} from {source}", path.display()),
                    None => format!("build {}", path.display()),
                };
                let previous = previous_content(self.ctx.root, &path);
                // A constructed Rust artifact is a fragment (one function), not
                // a whole file: writing it over an existing file would destroy
                // that file. Refuse rather than overwrite; the LSP edits in
                // place instead.
                if matches!(
                    build.artifact,
                    rheo_build::Artifact::Rust(rheo_build::Rust::Function { .. })
                ) && matches!(
                    &previous,
                    Some(plugin_api::Previous::Text(text)) if !text.trim().is_empty()
                ) {
                    return Claim::Refuse(format!(
                        "{} already has content; a constructed function is a fragment, not a whole file. Write it to a new file, or edit {} with the LSP",
                        path.display(),
                        path.display()
                    ));
                }
                Box::new(plugin_api::WriteStep {
                    title,
                    needs_verification: matches!(build.artifact, rheo_build::Artifact::Rust(_)),
                    path,
                    content: if rendered.ends_with('\n') {
                        rendered
                    } else {
                        format!("{rendered}\n")
                    },
                    previous,
                })
            }
            None => {
                // The artifact is the rendered bytes, exactly; the source line
                // and the hints are notes about it, never part of it.
                let mut step = plugin_api::ReportStep::new("constructed artifact", rendered)
                    .note("note: constructed, not observed")
                    .note("add `in <file>` to write this artifact");
                if let Some(source) = &source {
                    let basis = match basis {
                        rheo_build::SourceBasis::Explicit => "explicit",
                        rheo_build::SourceBasis::Scope => "scope",
                        rheo_build::SourceBasis::None => "none",
                    };
                    step = step.preamble(format!("source: {source} ({basis})"));
                }
                Box::new(step)
            }
        };
        Claim::Plan(vec![step])
    }
}

/// Code queries and edits through rust-analyzer, composed with bash clauses in
/// prompt order. Registered before `agent`: pure shell prompts fall through.
pub(crate) struct LspPlugin {
    pub(crate) profile: Option<plugin_lsp::LanguageProfile>,
}

impl LspPlugin {
    /// Detect the language profile from the workspace's own files.
    pub(crate) fn auto() -> Self {
        Self { profile: None }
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
            profile: self.profile.unwrap_or_else(|| plugin_lsp::detect(ctx.root)),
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
                Ok(mut session) => {
                    plugin_lsp::warm_up(&mut session, self.ctx.root);
                    self.session = Some(session);
                }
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

const MAX_PREVIOUS: u64 = 1 << 20;

/// Read the destination for an overwrite preview. A path outside the root is
/// not read: the write step will refuse it anyway, and the preview must not
/// leak content.
fn previous_content(
    root: &std::path::Path,
    path: &std::path::Path,
) -> Option<plugin_api::Previous> {
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let canonical = candidate.canonicalize().ok()?;
    if !canonical.starts_with(root) {
        return None;
    }
    let metadata = std::fs::metadata(&canonical).ok()?;
    if metadata.len() > MAX_PREVIOUS {
        return Some(plugin_api::Previous::TooLarge(metadata.len()));
    }
    std::fs::read_to_string(&canonical)
        .ok()
        .map(plugin_api::Previous::Text)
}

/// Strip a leading shell context and how-to framing so an imperative action can
/// be planned: "In bash, how do I make a file..." -> "make a file...".
pub(crate) fn clean_action_prompt(prompt: &str) -> String {
    rheo_host::clean_action_prompt(prompt)
}

/// Whether a prompt asks for a code artifact or edit, even when no planner
/// claims it. The caller can then refuse instead of reading the sentence as a
/// document question. A question mark or a question opener is not an intent.
const QUESTION_PREFIXES: &[&str] = &[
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

fn is_question(lower: &str) -> bool {
    QUESTION_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

/// Verbs that author a new artifact. Their sentence belongs to construction:
/// a shell command or a grep must never answer one, even when no goal matches
/// (the refusal names the goal boundary instead of writing a wrong program).
const AUTHORING_VERBS: &[&str] = &[
    "create",
    "make",
    "write",
    "build",
    "generate",
    "implement",
    "scaffold",
    "init",
    "initialize",
    // "Code a function ..." is an authoring verb in the user's own speech.
    "code",
];

/// Verbs that edit an artifact that already exists.
const EDITING_VERBS: &[&str] = &[
    "add", "import", "change", "replace", "rename", "refactor", "fix", "modify", "update",
    "remove", "delete",
];

fn first_word(lower: &str) -> &str {
    lower
        .split(|ch: char| !ch.is_alphanumeric())
        .next()
        .unwrap_or("")
}

/// Whether the sentence names a code noun (a language, a source file, a code
/// kind). The verb classes below share it; one table, not two that drift.
fn names_code_noun(lower: &str) -> bool {
    let tokens: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric() && ch != '.')
        .filter(|token| !token.is_empty())
        .collect();
    tokens.iter().any(|token| {
        matches!(
            *token,
            "code"
                | "file"
                | "project"
                | "crate"
                | "dependency"
                | "function"
                | "module"
                | "script"
                | "rust"
                | "python"
                | "typescript"
                | "javascript"
                | "golang"
                | "cargo"
                | "lsp"
                | "list"
                | "table"
                | "heading"
                | "server"
                | "page"
                | "form"
                | "site"
                | "endpoint"
                | "component"
                | "cli"
                | "api"
                | "compile"
                | "compiler"
                | "source"
        ) || [
            ".rs", ".py", ".ts", ".tsx", ".go", ".toml", ".json", ".jpg", ".jpeg", ".png", ".gif",
            ".svg",
        ]
        .iter()
        .any(|extension| token.ends_with(extension))
    }) || lower.contains("unit test")
        || lower.contains("test file")
}

/// Whether a prompt asks for a code artifact or edit, even when no planner
/// claims it. The caller can then refuse instead of reading the sentence as a
/// document question. A question mark or a question opener is not an intent.
/// Whether the text asks a question. A `?` inside a fenced code span is
/// code (`a ?? b`), not an interrogative: the construction router must see the
/// authoring verb, or a nullish coalescing tail sends the prompt to the reader.
fn asks_a_question(lower: &str) -> bool {
    let mut fenced = false;
    for ch in lower.chars() {
        if ch == '`' {
            fenced = !fenced;
        } else if ch == '?' && !fenced {
            return true;
        }
    }
    false
}

pub(crate) fn code_intent(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    if lower.is_empty() || asks_a_question(&lower) || is_question(&lower) {
        return false;
    }
    let verb = first_word(&lower);
    (AUTHORING_VERBS.contains(&verb) || EDITING_VERBS.contains(&verb)) && names_code_noun(&lower)
}

/// Whether a prompt *authors* a code artifact. An authoring verb owns its
/// sentence: when no construction goal matches, the request refuses by goal
/// boundary rather than falling to a shell or grep planner, which once wrote
/// and ran a Bun hello-world for `build a typescript function that sums a list`.
pub(crate) fn authors_code(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    if lower.is_empty() || asks_a_question(&lower) || is_question(&lower) {
        return false;
    }
    AUTHORING_VERBS.contains(&first_word(&lower)) && names_code_noun(&lower)
}

fn looks_actionable(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    if lower.is_empty() || is_question(&lower) {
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
    fn an_authoring_verb_over_a_code_kind_is_authorship() {
        // An authoring verb owns its sentence: if no goal matches, the request
        // refuses by goal boundary instead of becoming a shell command.
        assert!(authors_code("build a typescript function that sums a list"));
        assert!(authors_code("build a react login form"));
        assert!(authors_code("make an html list with items cat, dog"));
        assert!(!authors_code("rename the function foo"));
        assert!(!authors_code("what is ownership in Rust?"));
    }

    #[test]
    fn code_intent_requires_an_imperative_and_a_code_noun() {
        assert!(code_intent(
            "Import Bevy crate in a new rust project that creates a window that displays a blue square"
        ));
        assert!(code_intent(
            "change the bevy window blue square with someimg.jpg"
        ));
        assert!(!code_intent("What is ownership in Rust?"));
        assert!(!code_intent("How do I use canvas?"));
        assert!(!code_intent("create a folder called test"));
        assert!(!code_intent("create a profile"));
        assert!(!code_intent("write a poem"));
    }

    #[test]
    fn a_fenced_question_mark_is_not_a_question() {
        // A nullish-coalescing tail is code, not an interrogative: the router
        // once sent `… returns `a ?? b` …` to the reader.
        assert!(code_intent(
            "add a function named clientIp(req: Request): string that returns `req.x ?? \"y\"`"
        ));
        assert!(authors_code(
            "create a function named clientIp(req: Request): string that returns `req.x ?? \"y\"`"
        ));
        assert!(!authors_code("What is `a ?? b`?"));
        assert!(!authors_code("explain `a ?? b`"));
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
    use std::path::Path;

    #[test]
    fn agent_detects_contextual_how_to_file_creation() {
        let prompt = "In bash, how do I make a file test.txt with cat in it?";
        assert!(AgentPlugin.detects_action(prompt));
        let help = |_cmd: &str, _modifier: &str| None;
        let ctx = ActionContext {
            prompt,
            root: Path::new("/tmp"),
            pages: &[],
            document: None,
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
