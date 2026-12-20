//! Assemble a runnable program from a plan.
//!
//! The assembler is a **composition**, not a generator with a game branch. It
//! takes the plan's components, obtains the value parts from the existing laws
//! (`project_prose` + `synth_with`), obtains the effect parts from declared
//! templates, and joins them. A component it cannot discharge refuses by name,
//! and so does a family it does not build.
//!
//! The first family is *grid-body*: a board, a wrapping one-cell motion, a
//! spawn kept off the body, a body that grows, a key map, a score, a render,
//! and a tick loop. Snake is an instance; Tetris and Pac-Man need new
//! components, not a new path.

use rheo_reason::form_spec::{FormCatalog, FormParticipation};
use rheo_reason::holomovement::{
    ActiveArtifact, ActiveInformationGraph, ActivePremise, MirrorReport,
    mirror_report_from_participation,
};
use rheo_reason::learned::LearnedContext;
use rheo_reason::presentation::Role;
use rheo_reason::program_plan::{
    CliSurface, ComponentKind, PlanSurface, ProgramComponent, ProgramPlan, Realization,
    application_plan, apply_learned,
};
use rheo_reason::template::LearnedTemplate;
use std::collections::BTreeMap;

/// A generated program: its files, and the provenance of each part.
use crate::test_plan::TestPlan;

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedProgram {
    pub files: Vec<(String, String)>,
    /// Parts discharged by a named law.
    pub derived: Vec<String>,
    /// Parts discharged by a declared template.
    pub templated: Vec<String>,
    /// A deterministic behavior plan; execution lives in `rheo-host`.
    pub test_plan: Option<TestPlan>,
    /// Participatory query receipt for the plan/prompt that produced this
    /// program: active forms, latent forms and falsifiers.
    pub participation: FormParticipation,
    /// Active-information graph from demand through premises to every emitted
    /// artifact; advisory forms are separated from causal ones.
    pub active_information: Option<ActiveInformationGraph>,
    /// Limited-mirror report naming omissions and revision triggers.
    pub mirror_report: Option<MirrorReport>,
}

impl GeneratedProgram {
    pub fn file(&self, path: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|(name, _)| name == path)
            .map(|(_, source)| source.as_str())
    }

    /// Causal learned forms and applied order connectors that changed this
    /// emitted program. Advisory premises and unrelated builtin forms are
    /// excluded: only these targets are falsified by a failed outcome.
    pub fn causal_targets(&self) -> Vec<String> {
        let mut targets = std::collections::BTreeSet::new();
        if let Some(graph) = &self.active_information {
            for premise in &graph.premises {
                if !premise.causal {
                    continue;
                }
                if let Some(rest) = premise.id.strip_prefix("learned:")
                    && let Some((_scheme, form)) = rest.split_once('/')
                {
                    targets.insert(form.to_string());
                }
            }
        }
        for item in &self.derived {
            if let Some(connector) = item.strip_prefix("order_contract:") {
                targets.insert(connector.to_string());
            }
        }
        targets.into_iter().collect()
    }

    /// Cite the active premise and mirror receipt in every emitted source and
    /// test artifact that does not already carry the full header.
    pub fn cite_movement(&mut self) {
        let Some(graph) = &self.active_information else {
            return;
        };
        let Some(mirror) = &self.mirror_report else {
            return;
        };
        let premise = graph
            .premises
            .iter()
            .find(|premise| premise.causal)
            .map(|premise| premise.id.clone())
            .unwrap_or_else(|| "demand:prompt".to_string());
        let artifact = graph
            .artifacts
            .first()
            .map(|artifact| artifact.id.clone())
            .unwrap_or_else(|| "program".to_string());
        let line = format!(
            "//! Movement premise: {premise} -> {artifact}; mirror receipt: {} omission(s), {} revision trigger(s); graph {}\n",
            mirror.omissions.len(),
            mirror.revision_triggers.len(),
            graph.digest()
        );
        for (path, source) in &mut self.files {
            if !(path.ends_with(".rs") || path.ends_with(".ts")) {
                continue;
            }
            if source.contains("Active information:")
                || source.contains("Limited mirror:")
                || source.contains("Movement premise:")
            {
                continue;
            }
            *source = format!("{line}{source}");
        }
    }
}

fn derived_component(kind: ComponentKind, obligation: &str, law: &'static str) -> ProgramComponent {
    ProgramComponent {
        kind,
        obligation: obligation.to_string(),
        realization: Realization::Derived(law),
        params: Vec::new(),
        support: Vec::new(),
    }
}

fn template_component(
    kind: ComponentKind,
    obligation: &str,
    template: &'static str,
    support: &[&'static str],
) -> ProgramComponent {
    ProgramComponent {
        kind,
        obligation: obligation.to_string(),
        realization: Realization::Template(template),
        params: Vec::new(),
        support: support.to_vec(),
    }
}

pub(crate) fn prompt_graph(
    participation: &FormParticipation,
    output_digest: String,
    surface: &str,
) -> Option<ActiveInformationGraph> {
    let mut ids: Vec<String> = participation.active.to_vec();
    if ids.is_empty() {
        ids.push("demand:prompt".to_string());
    }
    let mut premises = Vec::new();
    let mut artifacts = Vec::new();
    let mut edges = Vec::new();
    for (index, id) in ids.into_iter().enumerate() {
        let premise_id = if id.starts_with("form:") || id.starts_with("demand:") {
            id
        } else {
            format!("form:{id}")
        };
        premises.push(ActivePremise {
            id: premise_id.clone(),
            causal: true,
            witness: Some(format!(
                "prompt:{surface}:{}",
                participation.demand_effects.join(",")
            )),
        });
        let artifact_id = format!("program:{surface}:{index}");
        artifacts.push(ActiveArtifact {
            id: artifact_id.clone(),
            premise: premise_id.clone(),
            witness: Some(format!("output:{output_digest}")),
        });
        edges.push(("demand".to_string(), premise_id.clone()));
        edges.push((premise_id, artifact_id));
    }
    let graph = ActiveInformationGraph {
        demand: participation.demand_effects.clone(),
        premises,
        artifacts,
        advisory: Vec::new(),
        edges,
        output_digest,
    };
    graph.verify().ok()?;
    Some(graph)
}

fn files_digest(files: &[(String, String)]) -> String {
    let mut text = String::new();
    for (path, source) in files {
        text.push_str(path);
        text.push('\0');
        text.push_str(source);
        text.push('\0');
    }
    format!("{:016x}", rheo_reason::canonical::fnv1a64(text.as_bytes()))
}

pub(crate) fn movement_for_prompt(
    request: &str,
    learned: &LearnedContext,
    files: &[(String, String)],
    surface: &str,
) -> (
    FormParticipation,
    Option<ActiveInformationGraph>,
    Option<MirrorReport>,
) {
    let catalog = FormCatalog::from_context(learned);
    let participation = catalog.participation_from_prompt(request);
    let mirror = Some(mirror_report_from_participation(&participation, surface));
    let graph = prompt_graph(&participation, files_digest(files), surface);
    (participation, graph, mirror)
}

/// Header lines citing active premises, artifacts and the limited mirror.
pub(crate) fn movement_header(plan: &ProgramPlan) -> String {
    let mut out = String::new();
    let graph = plan.active_information().ok();
    if let Some(graph) = &graph {
        out.push_str("//!\n//! Active information:\n");
        for premise in &graph.premises {
            if !premise.causal {
                continue;
            }
            out.push_str(&format!(
                "//! - premise {} [causal] {}\n",
                premise.id,
                premise.witness.as_deref().unwrap_or("")
            ));
        }
        if !graph.advisory.is_empty() {
            out.push_str(&format!("//! - advisory forms: {}\n", graph.advisory.len()));
        }
        for artifact in &graph.artifacts {
            out.push_str(&format!(
                "//! - artifact {} <- {}\n",
                artifact.id, artifact.premise
            ));
        }
    }
    let mirror = plan.mirror_report();
    if !mirror.omissions.is_empty() || !mirror.revision_triggers.is_empty() {
        let receipt = graph
            .as_ref()
            .map(|graph| graph.digest())
            .unwrap_or_default();
        out.push_str(&format!(
            "//!\n//! Limited mirror: surface `{}` omits {} latent form(s); {} revision trigger(s); receipt {receipt}\n",
            plan.surface.label(),
            mirror.omissions.len(),
            mirror.revision_triggers.len()
        ));
    }
    out
}

pub(crate) fn learned_application_header(request: &str, plan: &ProgramPlan) -> String {
    let mut header = format!("//! Generated by rheo from: {request}\n");
    if !plan.learned.is_empty() {
        header.push_str("//!\n//! Learned forms");
        if let Some(model) = &plan.learned_model {
            header.push_str(&format!(" (model {model})"));
        }
        header.push_str(":\n");
        for contribution in &plan.learned {
            header.push_str(&format!(
                "//! - {} [{}{}]\n",
                contribution.summary(),
                if contribution.is_causal() {
                    "causal "
                } else {
                    ""
                },
                contribution.causal_label()
            ));
        }
    }
    header.push_str(&movement_header(plan));
    header
}

pub(crate) fn append_replay(mut source: String, plan: &ProgramPlan) -> String {
    if let Some(replay) = rheo_reason::learned::replay_source(plan) {
        if !source.ends_with('\n') {
            source.push('\n');
        }
        source.push('\n');
        source.push_str(&replay);
    }
    source
}

/// Code/test-digest report for learned contributions on an emitted program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnedCodeReceipt {
    pub code_digest: String,
    pub causal: Vec<String>,
    pub commentary: Vec<String>,
}

pub fn learned_code_receipt(plan: &ProgramPlan, source: &str) -> LearnedCodeReceipt {
    let mut causal = Vec::new();
    let mut commentary = Vec::new();
    for contribution in &plan.learned {
        let label = format!(
            "{}/{}:{}",
            contribution.scheme,
            contribution.form,
            contribution.causal_label()
        );
        if contribution.is_causal() {
            causal.push(label);
        } else {
            commentary.push(label);
        }
    }
    LearnedCodeReceipt {
        code_digest: format!(
            "{:016x}",
            rheo_reason::canonical::fnv1a64(source.as_bytes())
        ),
        causal,
        commentary,
    }
}

/// A line-stream CLI: read lines from stdin, keep the ones the request's
/// predicate admits, count them, print the count.
pub fn assemble_lines(request: &str) -> Result<GeneratedProgram, String> {
    assemble_lines_with_learned(request, &LearnedContext::default())
}

pub(crate) fn lines_predicate(request: &str) -> Result<&'static str, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let lower = request
        .to_lowercase()
        .replace("command line", "cli")
        .replace("command-line", "cli");
    if lower.contains("non-empty") || lower.contains("nonempty") {
        Ok("!line.trim().is_empty()")
    } else if lower.contains("empty") {
        Ok("line.trim().is_empty()")
    } else if lower.contains("line") && lower.contains("count") {
        Ok("true")
    } else {
        Err("a lines cli needs a predicate: `non-empty` or `empty`".to_string())
    }
}

pub(crate) fn lines_fixture(predicate: &str) -> (&'static str, &'static str) {
    if predicate.contains("!line.trim().is_empty()") {
        ("a\\n\\nb\\n", "2")
    } else if predicate.contains("line.trim().is_empty()") {
        ("\\n\\na\\n", "2")
    } else {
        ("a\\nb\\n", "2")
    }
}

pub fn plan_lines(request: &str) -> Result<ProgramPlan, String> {
    let predicate = lines_predicate(request)?;
    let components = vec![
        derived_component(
            ComponentKind::Parse,
            "read lines from stdin",
            "line stream parse",
        ),
        derived_component(
            ComponentKind::Validate,
            "keep only lines that satisfy the predicate",
            "line predicate",
        ),
        template_component(
            ComponentKind::Respond,
            "count accepted lines and print the total",
            "lines_main",
            &["lines_test"],
        ),
    ];
    Ok(application_plan(
        "linecount",
        PlanSurface::Cli(CliSurface::Lines {
            predicate: predicate.to_string(),
        }),
        components,
    ))
}

/// Assemble the line-stream CLI with learned template overrides applied.
pub fn assemble_lines_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_lines(request)?, learned)?;
    assemble_lines_from_plan(request, &plan)
}

pub fn assemble_lines_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let PlanSurface::Cli(CliSurface::Lines { predicate }) = &plan.surface else {
        return Err("assemble_lines_from_plan needs a lines CLI surface".to_string());
    };
    let binary = plan.name.as_str();
    let (sample, expected) = lines_fixture(predicate);
    let mut bindings = BTreeMap::new();
    bindings.insert("predicate", predicate.clone());
    bindings.insert("binary", binary.to_string());
    bindings.insert("sample", sample.to_string());
    bindings.insert("expected", expected.to_string());
    let (main, main_name) = bind_with_learned("lines_main", &bindings, &plan.learned_templates)?;
    let (test, test_name) = bind_with_learned("lines_test", &bindings, &plan.learned_templates)?;
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n[workspace]\n"
    );
    let header = learned_application_header(request, plan);
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            (
                "src/main.rs".to_string(),
                append_replay(format!("{header}\n{main}"), plan),
            ),
            ("tests/run.rs".to_string(), test),
        ],
        derived: vec!["predicate".to_string()],
        templated: vec![
            main_name.unwrap_or_else(|| "lines_main".to_string()),
            test_name.unwrap_or_else(|| "lines_test".to_string()),
        ],
        test_plan: None,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

/// A persistent task list: a command-line store with add/list/done/pending,
/// a text state file, and a stdin title. The state and branching are generated
/// modules, not the caller's glue.
/// Returns `true` when `request.to_lowercase().replace("to-do", "todo")` contains `"task"` or `"todo"`; `request.to_lowercase().replace("to-do", "todo")` contains `"cli"` or `"command line"` or `"list"`; `request.to_lowercase().replace("to-do", "todo")` contains any cue from `["file", "save", "store", "persist"]`; `request.to_lowercase().replace("to-do", "todo")` does not contain `"word"`; `request.to_lowercase().replace("to-do", "todo")` does not contain `"line count"`.
pub fn is_task_list(request: &str) -> bool {
    let lower = request.to_lowercase().replace("to-do", "todo");
    let unit = lower.contains("task") || lower.contains("todo");
    let cli = lower.contains("cli") || lower.contains("command line") || lower.contains("list");
    let persist = ["file", "save", "store", "persist"]
        .iter()
        .any(|cue| lower.contains(cue));
    unit && cli && persist && !lower.contains("word") && !lower.contains("line count")
}

pub fn plan_task_list(request: &str) -> Result<ProgramPlan, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let components = vec![
        derived_component(
            ComponentKind::Parse,
            "parse task commands and titles",
            "task command parse",
        ),
        derived_component(
            ComponentKind::Validate,
            "check task command transitions",
            "task transition law",
        ),
        template_component(
            ComponentKind::Persist,
            "persist tasks in a text store",
            "task_store",
            &[],
        ),
        template_component(
            ComponentKind::Entry,
            "run task commands and print results",
            "task_main",
            &["task_lib", "task_test"],
        ),
    ];
    Ok(application_plan(
        "tasklist",
        PlanSurface::Cli(CliSurface::Tasks),
        components,
    ))
}

pub fn assemble_task_list(request: &str) -> Result<GeneratedProgram, String> {
    let plan = plan_task_list(request)?;
    assemble_task_list_from_plan(request, &plan)
}

pub fn assemble_task_list_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_task_list(request)?, learned)?;
    assemble_task_list_from_plan(request, &plan)
}

pub fn assemble_task_list_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let binary = "tasklist";
    let mut bindings = BTreeMap::new();
    bindings.insert("binary", binary.to_string());
    let (lib, lib_name) = bind_with_learned("task_lib", &bindings, &plan.learned_templates)?;
    let (store, store_name) = bind_with_learned("task_store", &bindings, &plan.learned_templates)?;
    let (main, main_name) = bind_with_learned("task_main", &bindings, &plan.learned_templates)?;
    let (test, test_name) = bind_with_learned("task_test", &bindings, &plan.learned_templates)?;
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\nname = \"{binary}\"\npath = \"src/lib.rs\"\n\n[[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n[workspace]\n"
    );
    let header = learned_application_header(request, plan);
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/lib.rs".to_string(), format!("{header}\n{lib}")),
            (
                "src/store.rs".to_string(),
                format!("//! Generated by rheo from: {request}\n\n{store}"),
            ),
            (
                "src/main.rs".to_string(),
                append_replay(format!("{header}\n{main}"), plan),
            ),
            ("tests/cli.rs".to_string(), test),
        ],
        derived: Vec::new(),
        templated: vec![
            lib_name.unwrap_or_else(|| "task_lib".to_string()),
            store_name.unwrap_or_else(|| "task_store".to_string()),
            main_name.unwrap_or_else(|| "task_main".to_string()),
            test_name.unwrap_or_else(|| "task_test".to_string()),
        ],
        test_plan: None,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

/// Whether the request asks for a word-frequency report over a stream.
/// Returns `true` when `request.to_lowercase()` contains `"word"` or `"token"`; `request.to_lowercase()` contains `"most common"` or `"frequency"` or `"counts each"` or `"count how many times"`.
pub fn is_counting(request: &str) -> bool {
    let lower = request.to_lowercase();
    let words = lower.contains("word") || lower.contains("token");
    let ranked = lower.contains("most common")
        || lower.contains("frequency")
        || lower.contains("counts each")
        || lower.contains("count how many times");
    words && ranked
}

/// Whether the request asks for a word count over a stream: the unit is a
/// word, the action is counting, and the source is a stream. The shape decides,
/// not the wording — "counts words in files" and "a CLI that counts tokens" are
/// the same request.
/// Returns `true` when `request.to_lowercase().replace("command line", "cli").replace("command-line", "cli")` contains `"word"` or `"token"`; `request.to_lowercase().replace("command line", "cli").replace("command-line", "cli")` contains `"count"`; `request.to_lowercase().replace("command line", "cli").replace("command-line", "cli")` contains any cue from `["file", "stdin", "input", "stream", "cli"]`.
pub fn is_word_count(request: &str) -> bool {
    let lower = request
        .to_lowercase()
        .replace("command line", "cli")
        .replace("command-line", "cli");
    let unit = lower.contains("word") || lower.contains("token");
    let counting = lower.contains("count");
    let stream = ["file", "stdin", "input", "stream", "cli"]
        .iter()
        .any(|cue| lower.contains(cue));
    unit && counting && stream
}

/// The word-count family: one number, the words on the stream.
pub fn plan_word_count(request: &str) -> Result<ProgramPlan, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let components = vec![
        derived_component(
            ComponentKind::Parse,
            "tokenize the input stream",
            "stream tokenization",
        ),
        derived_component(
            ComponentKind::Transform,
            "count words across the stream",
            "word count",
        ),
        template_component(
            ComponentKind::Respond,
            "count words and print the total",
            "words_main",
            &["words_test"],
        ),
    ];
    Ok(application_plan(
        "wordcount",
        PlanSurface::Cli(CliSurface::Words),
        components,
    ))
}

pub fn assemble_word_count(request: &str) -> Result<GeneratedProgram, String> {
    let plan = plan_word_count(request)?;
    assemble_word_count_from_plan(request, &plan)
}

pub fn assemble_word_count_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_word_count(request)?, learned)?;
    assemble_word_count_from_plan(request, &plan)
}

pub fn assemble_word_count_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let binary = "wordcount";
    let mut bindings = BTreeMap::new();
    bindings.insert("binary", binary.to_string());
    bindings.insert("sample", "a b\\nc\\n".to_string());
    bindings.insert("expected", "3".to_string());
    let (main, main_name) = bind_with_learned("words_main", &bindings, &plan.learned_templates)?;
    let (test, test_name) = bind_with_learned("words_test", &bindings, &plan.learned_templates)?;
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n[workspace]\n"
    );
    let header = learned_application_header(request, plan);
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            (
                "src/main.rs".to_string(),
                append_replay(format!("{header}\n{main}"), plan),
            ),
            ("tests/run.rs".to_string(), test),
        ],
        derived: vec!["unit".to_string()],
        templated: vec![
            main_name.unwrap_or_else(|| "words_main".to_string()),
            test_name.unwrap_or_else(|| "words_test".to_string()),
        ],
        test_plan: None,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

/// The counting family: a map from token to count, ordered by count and cut
/// at a limit. The limit is the sentence's own number.
pub(crate) fn counts_limit(request: &str) -> usize {
    let lower = request.to_lowercase();
    [
        ("twenty", 20),
        ("ten", 10),
        ("five", 5),
        ("three", 3),
        ("two", 2),
    ]
    .iter()
    .find(|(word, _)| lower.contains(word))
    .map(|(_, number)| *number)
    .or_else(|| {
        lower
            .split(|ch: char| !ch.is_ascii_digit())
            .find(|digits| !digits.is_empty())
            .and_then(|digits| digits.parse::<usize>().ok())
    })
    .unwrap_or(10)
}

pub fn plan_counts(request: &str) -> Result<ProgramPlan, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let limit = counts_limit(request);
    let components = vec![
        derived_component(
            ComponentKind::Parse,
            "tokenize the input stream",
            "stream tokenization",
        ),
        derived_component(
            ComponentKind::Transform,
            "rank token frequencies and cut at the limit",
            "frequency ranking",
        ),
        template_component(
            ComponentKind::Respond,
            "print the ranked frequency report",
            "counts_main",
            &["counts_test"],
        ),
    ];
    Ok(application_plan(
        "wordcount",
        PlanSurface::Cli(CliSurface::Counts { limit }),
        components,
    ))
}

pub fn assemble_counts(request: &str) -> Result<GeneratedProgram, String> {
    let plan = plan_counts(request)?;
    assemble_counts_from_plan(request, &plan)
}

pub fn assemble_counts_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_counts(request)?, learned)?;
    assemble_counts_from_plan(request, &plan)
}

pub fn assemble_counts_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let PlanSurface::Cli(CliSurface::Counts { limit }) = &plan.surface else {
        return Err("assemble_counts_from_plan needs a counts CLI surface".to_string());
    };
    let binary = "wordcount";
    let mut bindings = BTreeMap::new();
    bindings.insert("limit", limit.to_string());
    bindings.insert("binary", binary.to_string());
    bindings.insert("sample", "a b\\nb c\\nb\\n".to_string());
    bindings.insert("expected", "3\\tb\\n1\\ta\\n1\\tc".to_string());
    let (main, main_name) = bind_with_learned("counts_main", &bindings, &plan.learned_templates)?;
    let (test, test_name) = bind_with_learned("counts_test", &bindings, &plan.learned_templates)?;
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n[workspace]\n"
    );
    let header = learned_application_header(request, plan);
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            (
                "src/main.rs".to_string(),
                append_replay(format!("{header}\n{main}"), plan),
            ),
            ("tests/run.rs".to_string(), test),
        ],
        derived: Vec::new(),
        templated: vec![
            main_name.unwrap_or_else(|| "counts_main".to_string()),
            test_name.unwrap_or_else(|| "counts_test".to_string()),
        ],
        test_plan: None,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

/// The constant the derived functions quote, for any rectangular run board.
fn runs_const(columns: usize, rows: usize, run: usize) -> String {
    let lines = geometry_runs(columns, rows, run);
    let body = lines
        .iter()
        .map(|line| {
            format!(
                "    [{}],",
                line.iter()
                    .map(|index| index.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "const LINES: [[usize; {run}]; {}] = [\n{body}\n];\n\n",
        lines.len()
    )
}

/// Every run of `run` cells along a row, a column, or a diagonal of a
/// `columns` x `rows` board, in row-major indices. The geometry is the law:
/// 3x3 runs of 3 is eight lines, 7x6 runs of 4 is sixty-nine.
fn geometry_runs(columns: usize, rows: usize, run: usize) -> Vec<Vec<usize>> {
    let mut lines: Vec<Vec<usize>> = Vec::new();
    if run == 0 || columns < run || rows < run {
        return lines;
    }
    let cell = |row: usize, col: usize| row * columns + col;
    for row in 0..rows {
        for start in 0..=columns - run {
            lines.push((0..run).map(|at| cell(row, start + at)).collect());
        }
    }
    for col in 0..columns {
        for start in 0..=rows - run {
            lines.push((0..run).map(|at| cell(start + at, col)).collect());
        }
    }
    for row in 0..=rows - run {
        for col in 0..=columns - run {
            lines.push((0..run).map(|at| cell(row + at, col + at)).collect());
        }
    }
    for row in 0..=rows - run {
        for col in run - 1..columns {
            lines.push((0..run).map(|at| cell(row + at, col - at)).collect());
        }
    }
    lines
}

/// Whether the request asks for the marks game in TypeScript.
/// Returns `true` when `is_marks(request)` holds; `request.to_lowercase()` contains `"typescript"` or `" ts "` or ends with `" ts"`.
pub fn is_marks_ts(request: &str) -> bool {
    let lower = request.to_lowercase();
    is_marks(request)
        && (lower.contains("typescript") || lower.contains(" ts ") || lower.ends_with(" ts"))
}

/// The same board schema, the other language: the quantifier is `.some`, the
/// statements are TypeScript, and only the spans are language-specific.
pub fn assemble_marks_ts(request: &str) -> Result<GeneratedProgram, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let size = 3usize;
    let lines = geometry_runs(size, size, size);
    let body = lines
        .iter()
        .map(|line| {
            format!(
                "[{}]",
                line.iter()
                    .map(|i| i.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut game = format!("export const LINES: number[][] = [{body}];\n\n");
    let cases: [(String, &str); 5] = [
        (
            "`place` when `cell >= 9 || board[cell] != ' '`, then `return false`; then `board[cell] = mark`; returns `true`.".to_string(),
            "export function place(board: string[], cell: number, mark: string): boolean",
        ),
        (
            format!(
                "`winner` for each `line` in `LINES` [when `board[line[0]] != ' ' && board[line[0]] == board[line[1]] && board[line[0]] == board[line[2]]`, then `return {some}`]; returns `{null}`.",
                some = span_some(Lang::Ts, "board[line[0]]"),
                null = span_null(Lang::Ts),
            ),
            "export function winner(board: string[]): string | null",
        ),
        (
            "`has_winner` returns whether any `line` in `LINES` satisfies `board[line[0]] != ' ' && board[line[0]] == board[line[1]] && board[line[0]] == board[line[2]]`.".to_string(),
            "export function hasWinner(board: string[]): boolean",
        ),
        (
            "`turn` when `mark == 'X'`, then `return 'O'`; returns `'X'`.".to_string(),
            "export function turn(mark: string): string",
        ),
        (
            render_sentence(3, 3, Lang::Ts),
            "export function render(board: string[]): string",
        ),
    ];
    let mut derived = Vec::new();
    for (prose, header) in cases {
        let spec = rheo_reason::spec::project_prose("assembled", &prose)?;
        let made = rheo_ts::synthesize_spec(&spec, header)?;
        derived.push(made.name);
        game.push_str(&made.source);
        game.push('\n');
    }
    let game = format!(
        "// Generated by rheo from: {request}

{game}"
    );
    let test = bind("marks_ts_test", &BTreeMap::new())?;
    let package =
        "{\n  \"name\": \"tictactoe\",\n  \"private\": true,\n  \"type\": \"module\"\n}\n"
            .to_string();
    let files = vec![
        ("package.json".to_string(), package),
        ("src/game.ts".to_string(), game),
        ("src/game.test.ts".to_string(), test),
    ];
    let (participation, active_information, mirror_report) =
        movement_for_prompt(request, &LearnedContext::default(), &files, "typescript");
    let mut program = GeneratedProgram {
        files,
        derived,
        templated: vec!["marks_ts_test".to_string()],
        test_plan: None,
        participation,
        active_information,
        mirror_report,
    };
    program.cite_movement();
    Ok(program)
}

/// The target language of a span. The laws are shared; a *declared expression*
/// has one meaning and several spellings.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Rust,
    Ts,
}

/// A range of integers: `0..3` in Rust, `[0, 1, 2]` in TypeScript.
pub fn span_range(lang: Lang, from: usize, to: usize) -> String {
    match lang {
        Lang::Rust => format!("{from}..{to}"),
        Lang::Ts => format!(
            "[{}]",
            (from..to)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Null: `None` or `null`.
pub fn span_null(lang: Lang) -> &'static str {
    match lang {
        Lang::Rust => "None",
        Lang::Ts => "null",
    }
}

/// A nullable value: `Some(v)` or `v`.
pub fn span_some(lang: Lang, value: &str) -> String {
    match lang {
        Lang::Rust => format!("Some({value})"),
        Lang::Ts => value.to_string(),
    }
}

/// A read through a reference: `*name` or `name`.
pub fn span_deref(lang: Lang, name: &str) -> String {
    match lang {
        Lang::Rust => format!("*{name}"),
        Lang::Ts => name.to_string(),
    }
}

/// The empty text a builder starts from: `String::new()` or `""`.
pub fn span_empty_text(lang: Lang) -> &'static str {
    match lang {
        Lang::Rust => "String::new()",
        Lang::Ts => "\"\"",
    }
}

/// One render sentence for every language: text is accumulated with `writes`,
/// so only the empty value and the range spelling differ.
pub fn render_sentence(columns: usize, rows: usize, lang: Lang) -> String {
    format!(
        "`render` binds `mut out` to `{empty}`; for each `row` in `{rows}` [for each `col` in `{cols}` [writes `board[row * {columns} + col]` to `out`; when `col < {last}`, then writes `' '` to `out`]; writes `'\\n'` to `out`]; returns `out`.",
        empty = span_empty_text(lang),
        rows = span_range(lang, 0, rows),
        cols = span_range(lang, 0, columns),
        last = columns - 1,
    )
}

/// A board game's shape, not its name: columns, rows, run length, and whether
/// gravity applies. Tic-tac-toe and Connect Four are two values of this.
pub struct Board<'a> {
    pub columns: usize,
    pub rows: usize,
    pub run: usize,
    pub gravity: bool,
    pub binary: &'a str,
    main: &'static str,
    test: &'static str,
}

/// Build the application plan for one board shape.
pub fn plan_board_game(board: &Board<'_>, _request: &str) -> Result<ProgramPlan, String> {
    let components = vec![
        derived_component(
            ComponentKind::Board,
            "board is a rectangle of cells",
            "literal board size",
        ),
        derived_component(
            ComponentKind::Place,
            if board.gravity {
                "a mark drops to the lowest free row"
            } else {
                "a mark is placed on a free cell"
            },
            if board.gravity {
                "drop law"
            } else {
                "place law"
            },
        ),
        derived_component(
            ComponentKind::Win,
            "a run of equal marks wins",
            "run winner law",
        ),
        derived_component(ComponentKind::Turn, "the next mark alternates", "turn law"),
        derived_component(
            ComponentKind::Render,
            "every board cell is rendered once",
            "render law",
        ),
        template_component(
            ComponentKind::Entry,
            "run the board game and its tests",
            board.main,
            &[board.test],
        ),
    ];
    Ok(application_plan(
        board.binary,
        PlanSurface::Board {
            columns: board.columns,
            rows: board.rows,
            run: board.run,
            gravity: board.gravity,
            binary: board.binary.to_string(),
            main_template: board.main.to_string(),
            test_template: board.test.to_string(),
        },
        components,
    ))
}

/// The sentences are generated from the schema: a run of four and a run of
/// three are the same law with a different bound.
pub fn assemble_board_game(board: &Board<'_>, request: &str) -> Result<GeneratedProgram, String> {
    let plan = plan_board_game(board, request)?;
    assemble_board_game_using(board, request, &plan.learned_templates, Some(&plan))
}

/// Assemble a board plan through the shared plan surface and learned templates.
pub fn assemble_board_game_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let PlanSurface::Board {
        columns,
        rows,
        run,
        gravity,
        binary,
        main_template,
        test_template,
    } = &plan.surface
    else {
        return Err("assemble_board_game_from_plan needs a board surface".to_string());
    };
    let main = match main_template.as_str() {
        "connect_main" => "connect_main",
        "marks_main" => "marks_main",
        other => return Err(format!("unknown board main template `{other}`")),
    };
    let test = match test_template.as_str() {
        "connect_test" => "connect_test",
        "marks_test" => "marks_test",
        "marks_rect_test" => "marks_rect_test",
        other => return Err(format!("unknown board test template `{other}`")),
    };
    let board = Board {
        columns: *columns,
        rows: *rows,
        run: *run,
        gravity: *gravity,
        binary,
        main,
        test,
    };
    assemble_board_game_using(&board, request, &plan.learned_templates, Some(plan))
}

fn assemble_board_game_using(
    board: &Board<'_>,
    request: &str,
    templates: &[LearnedTemplate],
    plan: Option<&ProgramPlan>,
) -> Result<GeneratedProgram, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let cells = board.columns * board.rows;
    let mut derived = Vec::new();
    let mut source = runs_const(board.columns, board.rows, board.run);
    if board.gravity {
        let sentence = format!(
            "`drop` for each `row` in `(0..{rows}).rev()` [when `board[row * {columns} + column] == ' '` [sets `board[row * {columns} + column]` to `mark`; returns `Some(row * {columns} + column)`]]; returns `None`.",
            rows = board.rows,
            columns = board.columns,
        );
        source.push_str(&derived_function(
            &sentence,
            &format!(
                "fn drop(board: &mut [char; {cells}], column: usize, mark: char) -> Option<usize>"
            ),
            &mut derived,
        )?);
    } else {
        let sentence = format!(
            "`place` when `cell >= {cells} || board[cell] != ' '`, then `return false`; then `board[cell] = mark`; returns `true`.",
        );
        source.push_str(&derived_function(
            &sentence,
            &format!("fn place(board: &mut [char; {cells}], cell: usize, mark: char) -> bool"),
            &mut derived,
        )?);
    }
    // A win is the same run law at any length: the first cell is non-empty and
    // every later cell equals it.
    let mut terms = vec!["board[line[0]] != ' '".to_string()];
    for at in 1..board.run {
        terms.push(format!("board[line[0]] == board[line[{at}]]"));
    }
    let sentence = format!(
        "`winner` for each `line` in `LINES` [when `{condition}`, then `return {some}`]; returns `{null}`.",
        condition = terms.join(" && "),
        some = span_some(Lang::Rust, "board[line[0]]"),
        null = span_null(Lang::Rust),
    );
    source.push_str(&derived_function(
        &sentence,
        &format!("fn winner(board: &[char; {cells}]) -> Option<char>"),
        &mut derived,
    )?);
    let any_sentence = format!(
        "`has_winner` returns whether any `line` in `LINES` satisfies `{condition}`.",
        condition = terms.join(" && "),
    );
    source.push_str(&derived_function(
        &any_sentence,
        &format!("fn has_winner(board: &[char; {cells}]) -> bool"),
        &mut derived,
    )?);
    let draw = format!(
        "`is_draw` when `has_winner(board)`, then `return false`; for each `cell` in `board` [when `{deref} == ' '`, then `return false`]; returns `true`.",
        deref = span_deref(Lang::Rust, "cell"),
    );
    source.push_str(&derived_function(
        &draw,
        &format!("fn is_draw(board: &[char; {cells}]) -> bool"),
        &mut derived,
    )?);
    source.push_str(&derived_function(
        "`turn` returns `'O'` when `mark == 'X'`; otherwise `'X'`.",
        "fn turn(mark: char) -> char",
        &mut derived,
    )?);
    let render = render_sentence(board.columns, board.rows, Lang::Rust);
    source.push_str(&derived_function(
        &render,
        &format!("fn render(board: &[char; {cells}]) -> String"),
        &mut derived,
    )?);
    let mut template_bindings = BTreeMap::new();
    template_bindings.insert("cells", cells.to_string());
    template_bindings.insert("run", board.run.to_string());
    let (main, main_name) = bind_with_learned(board.main, &template_bindings, templates)?;
    let (test, test_name) = bind_with_learned(board.test, &template_bindings, templates)?;
    source.push_str(&main);
    source.push('\n');
    source.push_str(&test);
    source.push('\n');
    let binary = board.binary;
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n[workspace]\n"
    );
    let header = match plan {
        Some(plan) => learned_application_header(request, plan),
        None => format!("//! Generated by rheo from: {request}\n"),
    };
    let main_source = match plan {
        Some(plan) => append_replay(format!("{header}\n{source}"), plan),
        None => format!("{header}\n{source}"),
    };
    let participation = plan
        .map(|plan| plan.participation.clone())
        .unwrap_or_default();
    let active_information = plan.and_then(|plan| plan.active_information().ok());
    let mirror_report = Some(match plan {
        Some(plan) => plan.mirror_report(),
        None => mirror_report_from_participation(&participation, "board"),
    });
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/main.rs".to_string(), main_source),
        ],
        derived,
        templated: vec![
            main_name.unwrap_or_else(|| board.main.to_string()),
            test_name.unwrap_or_else(|| board.test.to_string()),
        ],
        test_plan: None,
        participation,
        active_information,
        mirror_report,
    };
    program.cite_movement();
    Ok(program)
}

/// A `WxH` board, when the request states one.
pub(crate) fn board_grid(lower: &str) -> Option<(usize, usize)> {
    for token in lower.split(|ch: char| !(ch.is_ascii_digit() || ch == 'x')) {
        let Some((width, height)) = token.split_once('x') else {
            continue;
        };
        let (Ok(width), Ok(height)) = (width.parse::<usize>(), height.parse::<usize>()) else {
            continue;
        };
        if width >= 3 && height >= 3 {
            return Some((width, height));
        }
    }
    None
}

/// The win length a sentence states: `first to five`, `five in a row`,
/// `run of four`, or a bare number beside `wins`.
pub(crate) fn win_length(lower: &str) -> Option<usize> {
    let words = [
        ("three", 3),
        ("four", 4),
        ("five", 5),
        ("six", 6),
        ("seven", 7),
    ];
    let cue = [
        "first to ",
        "in a row",
        "in a line",
        "run of ",
        "wins with ",
    ];
    if cue.iter().any(|cue| lower.contains(cue)) {
        for (word, number) in words {
            if lower.contains(word) {
                return Some(number);
            }
        }
        for token in lower.split(|ch: char| !ch.is_ascii_digit()) {
            if let Ok(number) = token.parse::<usize>()
                && (3..=7).contains(&number)
            {
                return Some(number);
            }
        }
    }
    None
}

/// Whether the request asks for a marks game. A named tic-tac-toe is the 3x3
/// case; `places marks` plus a stated grid and win length is the general one.
/// Returns `true` when `request.to_lowercase()` contains `"tic tac toe"` or `"tictactoe"` or `"tic-tac-toe"` or `"noughts and crosses"`; `request.to_lowercase()` contains `"3x3"` or `"3 x 3"`. Also returns `true` when `request.to_lowercase()` contains `"places marks"`; `board_grid(&request.to_lowercase())` is present; `win_length(&request.to_lowercase())` is present.
pub fn is_marks(request: &str) -> bool {
    let lower = request.to_lowercase();
    let named = lower.contains("tic tac toe")
        || lower.contains("tictactoe")
        || lower.contains("tic-tac-toe")
        || lower.contains("noughts and crosses");
    if named && (lower.contains("3x3") || lower.contains("3 x 3")) {
        return true;
    }
    lower.contains("places marks") && board_grid(&lower).is_some() && win_length(&lower).is_some()
}

pub fn assemble_marks(request: &str) -> Result<GeneratedProgram, String> {
    let lower = request.to_lowercase();
    let (columns, rows) = board_grid(&lower).unwrap_or((3, 3));
    let run = win_length(&lower).unwrap_or(3);
    let classical = columns == 3 && rows == 3 && run == 3;
    let board = Board {
        columns,
        rows,
        run,
        gravity: false,
        binary: if classical { "tictactoe" } else { "marks" },
        main: "marks_main",
        test: if classical {
            "marks_test"
        } else {
            "marks_rect_test"
        },
    };
    assemble_board_game(&board, request)
}

/// Whether the request asks for a Connect Four style board.
/// Returns `true` when `request.to_lowercase()` contains `"connect four"` or `"connect 4"`.
pub fn is_connect(request: &str) -> bool {
    let lower = request.to_lowercase();
    lower.contains("connect four") || lower.contains("connect 4")
}

pub fn assemble_connect(request: &str) -> Result<GeneratedProgram, String> {
    let board = Board {
        columns: 7,
        rows: 6,
        run: 4,
        gravity: true,
        binary: "connectfour",
        main: "connect_main",
        test: "connect_test",
    };
    assemble_board_game(&board, request)
}

/// Build the plan for a board-game request (marks or connect-four shape).
pub fn plan_board_request(request: &str) -> Result<ProgramPlan, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let lower = request.to_lowercase();
    let board = if is_connect(request) {
        Board {
            columns: 7,
            rows: 6,
            run: 4,
            gravity: true,
            binary: "connectfour",
            main: "connect_main",
            test: "connect_test",
        }
    } else if is_marks(request) {
        let (columns, rows) = board_grid(&lower).unwrap_or((3, 3));
        let run = win_length(&lower).unwrap_or(3);
        let classical = columns == 3 && rows == 3 && run == 3;
        Board {
            columns,
            rows,
            run,
            gravity: false,
            binary: if classical { "tictactoe" } else { "marks" },
            main: "marks_main",
            test: if classical {
                "marks_test"
            } else {
                "marks_rect_test"
            },
        }
    } else {
        return Err("a board request needs marks or connect-four cues".to_string());
    };
    plan_board_game(&board, request)
}

/// Assemble a board request with learned forms attached to its plan.
pub fn assemble_board_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_board_request(request)?, learned)?;
    assemble_board_game_from_plan(request, &plan)
}

/// Assemble a program from the plan's composed components.
///
/// There is one driver: every component supplies its realization (a declared
/// template, a law's derived function, or auxiliary support templates). There
/// is no game-family branch; changing the composed concepts changes the
/// emitted program and nothing here names a product.
pub fn assemble(plan: &ProgramPlan, request: &str) -> Result<GeneratedProgram, String> {
    for component in &plan.components {
        if let Realization::Missing(reason) = &component.realization {
            return Err(format!(
                "the plan is not buildable: `{}` is missing ({reason})",
                component.kind.label()
            ));
        }
    }
    let bindings = bindings_for(plan)?;
    let has_state = plan
        .components
        .iter()
        .any(|component| component.kind == ComponentKind::State);
    if !has_state {
        return Err("the plan has no state component".to_string());
    }

    let mut derived = Vec::new();
    let mut templated = Vec::new();
    let mut parts = Vec::new();
    if let Some(kinetic) = &plan.kinetic {
        parts.push(rheo_reason::kinetic::source(kinetic));
    }
    if let Some(presentation) = rheo_reason::presentation::asset_source(&plan.presentation) {
        parts.push(presentation);
    }
    for component in &plan.components {
        match &component.realization {
            Realization::Missing(reason) => {
                return Err(format!(
                    "the plan is not buildable: `{}` is missing ({reason})",
                    component.kind.label()
                ));
            }
            Realization::Template(name) => {
                emit_template(
                    name,
                    &plan.learned_templates,
                    &bindings,
                    &mut templated,
                    &mut parts,
                )?;
            }
            Realization::Derived(law) => {
                let text = derive_law(plan, component, law, &mut derived)?;
                if let Some(text) = text {
                    parts.push(text);
                }
            }
        }
        for support in &component.support {
            emit_template(
                support,
                &plan.learned_templates,
                &bindings,
                &mut templated,
                &mut parts,
            )?;
        }
    }
    if templated.is_empty() {
        return Err("the plan emitted no templates".to_string());
    }
    if let Some(spatial) = &plan.spatial {
        let body = parts.join("\n\n");
        parts.insert(0, rheo_reason::spatial::layout_source_used(spatial, &body));
    }

    let mut source = format!(
        "//! Generated by rheo from: {request}\n//!\n\
         //! The value parts are the laws' output; the effects are declared\n\
         //! templates. Do not edit by hand: regenerate, or fix the law.\n"
    );
    if !plan.learned.is_empty() {
        source.push_str("//!\n//! Learned forms");
        if let Some(model) = &plan.learned_model {
            source.push_str(&format!(" (model {model})"));
        }
        source.push_str(":\n");
        for contribution in &plan.learned {
            source.push_str(&format!(
                "//! - {} [{}{}]\n",
                contribution.summary(),
                if contribution.is_causal() {
                    "causal "
                } else {
                    ""
                },
                contribution.causal_label()
            ));
        }
    }
    source.push_str(&movement_header(plan));
    source.push_str("\nuse std::io::{Read, Write};\n\n");
    source.push_str(parts.join("\n\n").trim_end());
    source.push('\n');
    if let Some(replay) = rheo_reason::learned::replay_source(plan) {
        source.push('\n');
        source.push_str(&replay);
    }

    let binary = binary_name(&plan.name);
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n\
         [workspace]\n"
    );
    let test_plan = Some(crate::test_planner::plan_for_program(
        plan, &binary, request,
    )?);
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/main.rs".to_string(), source),
        ],
        derived,
        templated,
        test_plan,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

fn emit_template(
    name: &str,
    learned_templates: &[rheo_reason::template::LearnedTemplate],
    bindings: &BTreeMap<&'static str, String>,
    templated: &mut Vec<String>,
    parts: &mut Vec<String>,
) -> Result<(), String> {
    let replacement = rheo_reason::template::learned_replacement(name, learned_templates)?;
    let emitted_name = replacement.map(|template| template.name.as_str());
    let covered_by_learned = templated.iter().any(|seen| {
        learned_templates
            .iter()
            .any(|template| &template.name == seen && template.atom_names().contains(&name))
    });
    if covered_by_learned
        || templated
            .iter()
            .any(|seen| seen == name || emitted_name.is_some_and(|learned| seen == learned))
    {
        return Ok(());
    }
    let (text, learned_name) = bind_with_learned(name, bindings, learned_templates)?;
    templated.push(learned_name.unwrap_or_else(|| name.to_string()));
    parts.push(text);
    Ok(())
}

pub(crate) fn bind_with_learned(
    name: &str,
    bindings: &BTreeMap<&'static str, String>,
    learned_templates: &[rheo_reason::template::LearnedTemplate],
) -> Result<(String, Option<String>), String> {
    if let Some(learned) = rheo_reason::template::learned_replacement(name, learned_templates)? {
        let source = rheo_reason::template::instantiate_learned(learned, bindings)?;
        let header = format!(
            "// Learned template `{}` replaces `{name}` (atoms: {})\n",
            learned.name,
            learned.atom_names().join(" + ")
        );
        Ok((format!("{header}{source}"), Some(learned.name.clone())))
    } else {
        Ok((bind(name, bindings)?, None))
    }
}

/// Emit the derived function a law realization names, if it has a body.
fn derive_law(
    plan: &ProgramPlan,
    component: &rheo_reason::program_plan::ProgramComponent,
    law: &str,
    derived: &mut Vec<String>,
) -> Result<Option<String>, String> {
    let text = match (component.kind, law) {
        (_, "literal board size") | (_, "literal dispatch") => return Ok(None),
        (ComponentKind::Motion, "conditional chain") => derived_function(
            "returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`.",
            "fn wrap(value: i32, limit: i32) -> i32",
            derived,
        )?,
        (ComponentKind::Motion, "clamp law") => derived_function(
            "returns `0` when `value < 0`; returns `limit - 1` when `value >= limit`; otherwise `value`.",
            "fn clamp(value: i32, limit: i32) -> i32",
            derived,
        )?,
        (ComponentKind::Growth, "state mutation") => derived_function(
            "inserts `head` at the front of `snake`; drops the last `snake` element when `grow` is false.",
            "fn advance(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool)",
            derived,
        )?,
        (ComponentKind::Score, "literal arithmetic") => {
            let grid = plan.components.iter().any(|component| {
                component.kind == ComponentKind::State
                    && component.realization == Realization::Template("grid_state")
            });
            let argument = if grid { "eaten" } else { "cleared" };
            derived_function(
                &format!("returns `{argument} * {}`", plan.score_step),
                &format!("fn score_for({argument}: i64) -> i64"),
                derived,
            )?
        }
        (kind, other) => {
            return Err(format!(
                "the `{}` component's derived law `{other}` has no emitter",
                kind.label()
            ));
        }
    };
    Ok(Some(text))
}

/// Hole values shared by the declared templates. The set is a naming
/// vocabulary for template holes; it never selects or omits a form.
fn bindings_for(plan: &ProgramPlan) -> Result<BTreeMap<&'static str, String>, String> {
    let state = plan
        .components
        .iter()
        .find(|component| component.kind == ComponentKind::State)
        .ok_or("the plan has no state component")?;
    let state_template = match &state.realization {
        Realization::Template(name) => *name,
        other => {
            return Err(format!(
                "the state component is not a declared template: {}",
                other.label()
            ));
        }
    };
    let mut bindings = BTreeMap::new();
    let width = plan.width.to_string();
    let height = plan.height.to_string();
    let score_step = plan.score_step.to_string();
    let start_x = plan.start.0.to_string();
    let start_y = plan.start.1.to_string();
    let common: Vec<(&'static str, &str)> = vec![
        ("state", "game"),
        ("state_ty", "Game"),
        ("width", &width),
        ("height", &height),
        ("start_x", &start_x),
        ("start_y", &start_y),
        ("render", "render"),
        ("walls", "walls"),
        ("score", "score_for"),
        ("score_step", &score_step),
        ("demo_var", "RHEO_DEMO"),
        ("demo_frames", "3"),
        ("multiplier", "6364136223846793005"),
        ("increment", "1442695040888963407"),
    ];
    for (hole, value) in common {
        bindings.insert(hole, value.to_string());
    }
    let config_values = [
        ("start_lives", plan.config.lives.max(1)),
        ("release_interval", plan.config.release_interval.max(1)),
        ("wave_interval", plan.config.wave_interval.max(1)),
        ("wave_evade_ticks", plan.config.wave_evade_ticks),
        ("window_ticks", plan.config.window_ticks),
    ];
    for (hole, value) in config_values {
        bindings.insert(hole, value.to_string());
    }
    let adversary_count = if plan
        .components
        .iter()
        .any(|component| component.kind == ComponentKind::Adversary)
    {
        plan.config.adversaries.to_string()
    } else {
        "0".to_string()
    };
    match state_template {
        "role_state" => {
            for (hole, value) in [
                ("spawn", "spawn_collectibles"),
                ("place_adversaries", "place_adversaries"),
                ("adversary_count", adversary_count.as_str()),
                ("advance_clock", "advance_clock"),
                ("release_adversaries", "release_adversaries"),
                ("advance_wave_clock", "advance_wave_clock"),
                ("apply_wave_mode", "apply_wave_mode"),
                ("move_actor", "move_actor"),
                ("advance_adversaries", "advance_adversaries"),
                ("advance_window", "advance_window"),
                ("resolve_contact", "resolve_contact"),
                ("on_mode_contact", "on_mode_contact"),
                ("on_harm_contact", "on_harm_contact"),
                ("collect_at_actor", "collect_at_actor"),
                ("collect_common", "collect_common"),
                ("collect_special", "collect_special"),
                ("open_window", "open_window"),
                ("on_window_open", "on_window_open"),
                ("on_window_close", "on_window_close"),
                ("goal_met", "goal_met"),
                ("transition_mode", "transition_mode"),
                ("lose_life", "lose_life"),
                ("respawn_actor", "respawn_actor"),
                ("tick_ms", "250"),
                ("controls", "arrows or wasd move, q quits"),
            ] {
                bindings.insert(hole, value.to_string());
            }
        }
        "grid_state" => {
            let clamping = plan.components.iter().any(|component| {
                component.kind == ComponentKind::Motion
                    && component.realization == Realization::Derived("clamp law")
            });
            let edge_left = if clamping {
                "0".to_string()
            } else {
                format!("{} - 1", plan.width)
            };
            let cx = (plan.width / 2).to_string();
            let cy = (plan.height / 2).to_string();
            let up = "b'w' | b'k'".to_string();
            let down = "b's' | b'j'".to_string();
            let left = "b'a' | b'h'".to_string();
            let right = "b'd' | b'l'".to_string();
            let grid: Vec<(&'static str, &str)> = vec![
                ("point", "(i32, i32)"),
                ("body", "snake"),
                ("spawn", "food"),
                ("spawn_fn", "food_at"),
                ("step", "step"),
                ("delta", "delta"),
                ("advance", "advance"),
                ("wrap", if clamping { "clamp" } else { "wrap" }),
                ("edge_left", &edge_left),
                ("cx", &cx),
                ("cy", &cy),
                ("tick_ms", "120"),
                ("controls", "wasd/hjkl move, q quits"),
                ("spawn_glyph", "*"),
                ("head_glyph", "@"),
                ("body_glyph", "o"),
                ("empty_glyph", "."),
                ("up", &up),
                ("down", &down),
                ("left", &left),
                ("right", &right),
            ];
            for (hole, value) in grid {
                bindings.insert(hole, value.to_string());
            }
        }
        "chase_state" => {
            for (hole, value) in [
                ("spawn", "spawn_collectibles"),
                ("place_adversaries", "place_adversaries"),
                ("adversary_count", adversary_count.as_str()),
                ("move_actor", "move_actor"),
                ("advance_adversaries", "advance_adversaries"),
                ("resolve_contact", "resolve_contact"),
                ("collect_at_actor", "collect_at_actor"),
                ("goal_met", "goal_met"),
                ("tick_ms", "180"),
                ("controls", "arrows or wasd move, q quits"),
            ] {
                bindings.insert(hole, value.to_string());
            }
        }
        "move_state" => {
            for (hole, value) in [
                ("move_actor", "move_actor"),
                ("tick_ms", "180"),
                ("controls", "arrows or wasd move, q quits"),
            ] {
                bindings.insert(hole, value.to_string());
            }
        }
        "collect_state" => {
            for (hole, value) in [
                ("spawn", "spawn_collectibles"),
                ("move_actor", "move_actor"),
                ("collect_at_actor", "collect_at_actor"),
                ("goal_met", "goal_met"),
                ("tick_ms", "180"),
                ("controls", "arrows or wasd move, q quits"),
            ] {
                bindings.insert(hole, value.to_string());
            }
        }
        "falling_state" => {
            for (hole, value) in [
                ("kinds", "5"),
                ("spawn", "spawn"),
                ("step", "step"),
                ("lock", "lock"),
                ("clear", "clear_lines"),
                ("tick_ms", "400"),
                ("controls", "arrows or h/l move, k rotate, j drop, q quits"),
            ] {
                bindings.insert(hole, value.to_string());
            }
        }
        "ball_state" => {
            for (hole, value) in [
                ("spawn", "spawn"),
                ("bricks_fill", "bricks_fill"),
                ("paddle_move", "paddle_move"),
                ("step", "step"),
                ("collide", "collide"),
                ("tick_ms", "120"),
                ("controls", "arrows or a/d move, q quits"),
            ] {
                bindings.insert(hole, value.to_string());
            }
        }
        other => {
            return Err(format!(
                "no binding vocabulary for state template `{other}`"
            ));
        }
    }
    let presentation = &plan.presentation;
    let actor = presentation.skin(Role::Actor);
    let adversary = presentation.skin(Role::Adversary);
    let collectible = presentation.skin(Role::Collectible);
    let wall = presentation.skin(Role::Wall);
    let presentation_bindings: Vec<(&'static str, String)> = vec![
        ("actor_glyph", actor.glyph.to_string()),
        (
            "actor_up_glyph",
            presentation.glyph_for(Role::Actor, "up").to_string(),
        ),
        (
            "actor_down_glyph",
            presentation.glyph_for(Role::Actor, "down").to_string(),
        ),
        (
            "actor_left_glyph",
            presentation.glyph_for(Role::Actor, "left").to_string(),
        ),
        (
            "actor_right_glyph",
            presentation.glyph_for(Role::Actor, "right").to_string(),
        ),
        (
            "adversary_pursue_glyph",
            presentation
                .glyph_for(Role::Adversary, "pursue")
                .to_string(),
        ),
        (
            "adversary_evade_glyph",
            presentation.glyph_for(Role::Adversary, "evade").to_string(),
        ),
        (
            "adversary_return_glyph",
            presentation
                .glyph_for(Role::Adversary, "return")
                .to_string(),
        ),
        ("collectible_glyph", collectible.glyph.to_string()),
        (
            "collectible_special_glyph",
            presentation
                .glyph_for(Role::Collectible, "special")
                .to_string(),
        ),
        ("wall_glyph", wall.glyph.to_string()),
        ("actor_r", actor.rgb.0.to_string()),
        ("actor_g", actor.rgb.1.to_string()),
        ("actor_b", actor.rgb.2.to_string()),
        ("adversary_r", adversary.rgb.0.to_string()),
        ("adversary_g", adversary.rgb.1.to_string()),
        ("adversary_b", adversary.rgb.2.to_string()),
        ("collectible_r", collectible.rgb.0.to_string()),
        ("collectible_g", collectible.rgb.1.to_string()),
        ("collectible_b", collectible.rgb.2.to_string()),
        ("wall_r", wall.rgb.0.to_string()),
        ("wall_g", wall.rgb.1.to_string()),
        ("wall_b", wall.rgb.2.to_string()),
        ("actor_fill", actor.fill.clone()),
        ("adversary_fill", adversary.fill.clone()),
        ("collectible_fill", collectible.fill.clone()),
        ("wall_fill", wall.fill.clone()),
        ("bg_fill", presentation.background().to_string()),
    ];
    for (hole, value) in presentation_bindings {
        bindings.insert(hole, value);
    }
    Ok(bindings)
}

/// Bind one template from the plan's role map: only its own holes.
fn bind(name: &str, bindings: &BTreeMap<&'static str, String>) -> Result<String, String> {
    let template =
        rheo_reason::template::get(name).ok_or_else(|| format!("no declared template `{name}`"))?;
    let subset: BTreeMap<&str, String> = template
        .params
        .iter()
        .filter_map(|param| bindings.get(param).map(|value| (*param, value.clone())))
        .collect();
    rheo_reason::template::instantiate(name, &subset)
}

/// One derived function: a prose mechanism and the declared signature.
fn derived_function(
    prose: &str,
    signature: &str,
    derived: &mut Vec<String>,
) -> Result<String, String> {
    let spec = rheo_reason::spec::project_prose("assembled", prose)?;
    let made = rheo_rust::synth_with(&spec, Some(signature))?;
    derived.push(made.name.clone());
    let mut source = made.source;
    source.push('\n');
    Ok(source)
}

/// A crate and binary name from the plan's own noun.
fn binary_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "program".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::program_plan::ProgramComponent;

    fn snake_plan() -> ProgramPlan {
        rheo_reason::program_plan::plan_program(
            "a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls",
        )
        .expect("plan")
    }

    #[test]
    fn every_part_of_a_snake_comes_from_a_law_or_a_template() {
        let plan = snake_plan();
        let program = assemble(&plan, "a 30x15 snake").expect("assemble");
        assert_eq!(program.derived, vec!["wrap", "advance", "score_for"]);
        assert!(program.templated.iter().any(|name| name == "tick_loop"));
        let source = program.file("src/main.rs").expect("main");
        for part in [
            "fn wrap(value: i32, limit: i32) -> i32",
            "fn advance(snake: &mut Vec<(i32, i32)>",
            "fn score_for(eaten: i64) -> i64",
            "fn step(head: (i32, i32)",
            "fn delta(key: u8) -> Option<(i32, i32)>",
            "fn food_at(seed: &mut u64",
            "fn render(game: &Game)",
            "fn main()",
        ] {
            assert!(source.contains(part), "missing `{part}` in:\n{source}");
        }
        assert!(program.file("Cargo.toml").is_some());
    }

    #[test]
    fn a_plan_with_a_missing_part_refuses_and_names_it() {
        let mut plan = snake_plan();
        for component in &mut plan.components {
            if component.kind == ComponentKind::Render {
                component.realization = Realization::Missing("template `terminal_render`".into());
            }
        }
        let reason = assemble(&plan, "x").expect_err("missing");
        assert!(reason.contains("render"), "{reason}");
    }

    #[test]
    fn graphics_are_supplied_by_the_presentation_not_the_maze_template() {
        let terminal = rheo_reason::program_plan::plan_program(
            "a 20x20 maze with ghosts, pellets, score, arrows",
        )
        .expect("terminal");
        let terminal_program = assemble(&terminal, "maze").expect("assemble");
        let terminal_source = terminal_program.file("src/main.rs").expect("main");
        assert!(!terminal_source.contains("role_render_vector"));
        assert!(terminal_source.contains("'E'"), "neutral adversary glyph");
        assert!(
            !terminal_source.contains("CLASSIC"),
            "no canned Pac-Man level"
        );
        assert!(!terminal_source.contains("#............##............#"));

        let manifest = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../rheo-reason/tests/fixtures/vector/manifest.json"
        );
        let neutral_vector = rheo_reason::program_plan::plan_program(&format!(
            "a 20x20 maze with ghosts, pellets, score, arrows graphics: vector-svg assets: {manifest}"
        ))
        .expect("vector");
        let neutral_program = assemble(&neutral_vector, "maze").expect("assemble");
        let neutral_source = neutral_program.file("src/main.rs").expect("main");
        assert!(
            neutral_source.contains("Presentation assets manifest:"),
            "{neutral_source}"
        );
        assert!(
            neutral_source.contains("fn presentation_asset"),
            "{neutral_source}"
        );
        assert!(neutral_source.contains("fn draw_asset"), "{neutral_source}");
        assert!(
            !neutral_source.contains("fn draw_shape"),
            "{neutral_source}"
        );
        assert!(
            !neutral_source.contains("ADVERSARY_SHAPE"),
            "{neutral_source}"
        );
        assert!(
            neutral_program
                .templated
                .iter()
                .any(|name| name == "chase_render_vector")
        );
    }

    #[test]
    fn spatial_constants_and_direction_glyphs_drive_the_maze() {
        let plan = rheo_reason::program_plan::plan_program(
            "a 28x31 maze with pellets, ghosts, score, arrows and wasd tunnels graphics: terminal actor=C actor.right=> adversary=M collectible=. wall=#",
        )
        .expect("portal plan");
        assert_eq!(
            plan.spatial.as_ref().map(|spatial| spatial.form),
            Some("portal_maze")
        );
        let program = assemble(&plan, "maze").expect("assemble");
        let source = program.file("src/main.rs").expect("main");
        assert!(source.contains("const LAYOUT: [&str; 31]"));
        assert!(source.contains("const ADVERSARY_STARTS: [(i32, i32); 4]"));
        assert!(source.contains("const PORTAL_ROW: i32 ="));
        assert!(source.contains("(1, 0) => '>',"), "{source}");
        assert!(source.contains("PORTAL_ROW && game.dir.0 != 0"));
        assert!(source.contains("ADVERSARY_STARTS[(i as usize)"));
        let code = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//!"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!code.contains("Pac-Man"));
        assert!(!code.contains("player"));
        assert!(!code.contains("pellets"));
        assert!(!code.contains("ghost"));
    }

    fn compact_window_template() -> rheo_reason::template::LearnedTemplate {
        use rheo_reason::template::{LearnedTemplate, LearnedTemplateAtom, TemplateBinding};
        LearnedTemplate {
            name: "compact_power_window".to_string(),
            replaces: Some("timed_window".to_string()),
            params: vec![
                "state".to_string(),
                "state_ty".to_string(),
                "open_window".to_string(),
                "advance_window".to_string(),
                "transition_mode".to_string(),
                "window_ticks".to_string(),
            ],
            atoms: vec![
                LearnedTemplateAtom {
                    template: "timed_window".to_string(),
                    bindings: BTreeMap::from([
                        (
                            "window_ticks".to_string(),
                            TemplateBinding::Const("12".to_string()),
                        ),
                        (
                            "on_window_open".to_string(),
                            TemplateBinding::Const("learned_open".to_string()),
                        ),
                        (
                            "on_window_close".to_string(),
                            TemplateBinding::Const("learned_close".to_string()),
                        ),
                        (
                            "open_window".to_string(),
                            TemplateBinding::Port("open_window".to_string()),
                        ),
                        (
                            "advance_window".to_string(),
                            TemplateBinding::Port("advance_window".to_string()),
                        ),
                        (
                            "state".to_string(),
                            TemplateBinding::Port("state".to_string()),
                        ),
                        (
                            "state_ty".to_string(),
                            TemplateBinding::Port("state_ty".to_string()),
                        ),
                    ]),
                },
                LearnedTemplateAtom {
                    template: "window_mode_rule".to_string(),
                    bindings: BTreeMap::from([
                        (
                            "on_window_open".to_string(),
                            TemplateBinding::Const("learned_open".to_string()),
                        ),
                        (
                            "on_window_close".to_string(),
                            TemplateBinding::Const("learned_close".to_string()),
                        ),
                        (
                            "transition_mode".to_string(),
                            TemplateBinding::Port("transition_mode".to_string()),
                        ),
                        (
                            "state".to_string(),
                            TemplateBinding::Port("state".to_string()),
                        ),
                        (
                            "state_ty".to_string(),
                            TemplateBinding::Port("state_ty".to_string()),
                        ),
                    ]),
                },
            ],
            sources: vec!["digest:test".to_string()],
            provenance: vec!["digest:test#1".to_string()],
        }
    }

    #[test]
    fn learned_template_composition_changes_game_and_cli_without_raw_source() {
        use rheo_reason::learned::LearnedContext;
        let request = "a 20x20 maze with power pellets, ghosts, score, arrows";
        let plain = rheo_reason::program_plan::plan_program(request).expect("plain");
        let plain_source = assemble(&plain, request)
            .expect("assemble plain")
            .file("src/main.rs")
            .unwrap()
            .to_string();
        let context = LearnedContext {
            model_id: Some("digest_test".to_string()),
            templates: vec![compact_window_template()],
            ..Default::default()
        };
        let plan = rheo_reason::program_plan::plan_program_with_learned(request, &context)
            .expect("learned plan");
        assert!(
            plan.learned
                .iter()
                .any(|item| item.scheme == "template" && item.form == "compact_power_window")
        );
        let program = assemble(&plan, request).expect("assemble learned");
        let source = program.file("src/main.rs").unwrap();
        assert!(
            source.contains("// Learned template `compact_power_window` replaces `timed_window`"),
            "{source}"
        );
        assert!(source.contains("const WINDOW_TICKS: u32 = 12;"), "{source}");
        assert!(
            source.contains("fn learned_open(game: &mut Game)"),
            "{source}"
        );
        assert_eq!(
            source.matches("fn learned_open(game: &mut Game)").count(),
            1,
            "{source}"
        );
        assert!(
            !source.contains("fn on_window_open(game: &mut Game)"),
            "the learned atom already owns the window rule: {source}"
        );
        assert!(
            !source.contains("const WINDOW_TICKS: u32 = 24;"),
            "{source}"
        );
        assert_ne!(source, plain_source);
        assert!(
            program
                .templated
                .iter()
                .any(|name| name == "compact_power_window")
        );

        let lines_context = LearnedContext {
            model_id: Some("digest_test".to_string()),
            templates: vec![rheo_reason::template::LearnedTemplate {
                name: "nonempty_line_filter".to_string(),
                replaces: Some("lines_main".to_string()),
                params: Vec::new(),
                atoms: vec![rheo_reason::template::LearnedTemplateAtom {
                    template: "lines_main".to_string(),
                    bindings: BTreeMap::from([(
                        "predicate".to_string(),
                        rheo_reason::template::TemplateBinding::Const(
                            "!line.trim().is_empty()".to_string(),
                        ),
                    )]),
                }],
                sources: vec!["digest:test".to_string()],
                provenance: vec!["digest:test#2".to_string()],
            }],
            ..Default::default()
        };
        let lines_request = "a cli that counts lines from stdin";
        let baseline = assemble_lines(lines_request).expect("baseline lines");
        let learned =
            assemble_lines_with_learned(lines_request, &lines_context).expect("learned lines");
        let baseline_source = baseline.file("src/main.rs").unwrap();
        let learned_source = learned.file("src/main.rs").unwrap();
        assert!(baseline_source.contains("if true {"), "{baseline_source}");
        assert!(
            learned_source.contains("if !line.trim().is_empty() {"),
            "{learned_source}"
        );
        assert!(
            learned_source.contains("Learned template `nonempty_line_filter`"),
            "{learned_source}"
        );
        assert_ne!(baseline_source, learned_source);
        assert!(
            learned
                .templated
                .iter()
                .any(|name| name == "nonempty_line_filter")
        );
    }

    #[test]
    fn gameplay_mechanics_are_separate_composed_forms_configurable_without_a_branch() {
        let default_plan = rheo_reason::program_plan::plan_program(
            "a 28x31 maze with power pellets, ghosts, lives, release waves, score, arrow keys and wasd",
        )
        .expect("default plan");
        let configured_plan = rheo_reason::program_plan::plan_program(
            "a 28x31 maze with pellets, ghosts, score, arrow keys and wasd lives=5 release=5 wave=17 wave_evade=3 window=9",
        )
        .expect("configured plan");
        assert_eq!(configured_plan.components, default_plan.components);
        for kind in [
            ComponentKind::Resource,
            ComponentKind::Power,
            ComponentKind::Goal,
        ] {
            assert!(
                configured_plan
                    .components
                    .iter()
                    .any(|component| component.kind == kind),
                "missing {kind:?} component"
            );
        }
        assert_eq!(
            configured_plan
                .components
                .iter()
                .filter(|component| component.kind == ComponentKind::Schedule)
                .count(),
            2
        );
        let default_program = assemble(&default_plan, "maze").expect("default assemble");
        let configured_program = assemble(&configured_plan, "maze").expect("configured assemble");
        assert_eq!(configured_program.templated, default_program.templated);
        for template in [
            "resource_pool",
            "respawn",
            "tick_clock",
            "release_schedule",
            "wave_clock",
            "wave_mode_rule",
            "timed_window",
            "window_mode_rule",
            "collect_common",
            "collect_special",
            "role_placement",
            "role_paths",
            "exhaustion_goal",
        ] {
            assert!(
                configured_program
                    .templated
                    .iter()
                    .any(|name| name == template),
                "missing template {template}"
            );
        }
        let source = configured_program.file("src/main.rs").expect("main");
        assert!(source.contains("NO_COLOR"), "{source}");
        assert!(source.contains("LIVES {}"), "{source}");
        for part in [
            "const START_LIVES: u32 = 5;",
            "const RELEASE_INTERVAL: u32 = 5;",
            "const WAVE_INTERVAL: u32 = 17;",
            "const WAVE_EVADE_TICKS: u32 = 3;",
            "const WINDOW_TICKS: u32 = 9;",
            "fn lose_life(game: &mut Game) -> bool",
            "fn respawn_actor(game: &mut Game)",
            "fn advance_clock(game: &mut Game)",
            "fn release_adversaries(game: &mut Game)",
            "fn advance_wave_clock(game: &mut Game)",
            "fn apply_wave_mode(game: &mut Game)",
            "fn open_window(game: &mut Game)",
            "fn advance_window(game: &mut Game)",
            "fn on_window_open(game: &mut Game)",
            "fn on_window_close(game: &mut Game)",
            "fn collect_common(game: &mut Game) -> bool",
            "fn collect_special(game: &mut Game)",
            "fn goal_met(game: &Game) -> bool",
            "const MODE_TRANSITIONS:",
        ] {
            assert!(source.contains(part), "missing `{part}` in:\n{source}");
        }
        let start = source.find("fn advance_adversaries").expect("advance fn");
        let end = start + source[start..].find("\n}\n").expect("advance end") + 3;
        assert!(
            !source[start..end].contains("mode_window"),
            "window timer must live in timed_window, not advance_adversaries"
        );
        let start = source.find("fn resolve_contact").expect("contact fn");
        let end = start + source[start..].find("\n}\n").expect("contact end") + 3;
        for forbidden in [
            "lives",
            "lose_life",
            "respawn_actor",
            "score_for",
            "mode_window",
        ] {
            assert!(
                !source[start..end].contains(forbidden),
                "resolve_contact must only detect and dispatch; found `{forbidden}`"
            );
        }
        let window_start = source.find("fn open_window").expect("window fn");
        let window_advance = window_start
            + source[window_start..]
                .find("fn advance_window")
                .expect("advance window");
        assert!(
            !source[window_start..window_advance].contains("modes"),
            "timed_window must own the timer, not mode transitions"
        );
        let rule_start = source.find("fn on_window_open").expect("window rule fn");
        let rule_end =
            rule_start + source[rule_start..].find("\n}\n").expect("window rule end") + 3;
        assert!(
            !source[rule_start..rule_end].contains("mode_window"),
            "window_mode_rule owns transitions, not timer arithmetic"
        );
        assert!(!source.contains("fn maze("));
    }

    #[test]
    fn learned_library_forms_are_provenance_in_the_generated_source() {
        use rheo_reason::learned::{LearnedContext, LearnedForm};
        let context = LearnedContext {
            model_id: Some("model_test".to_string()),
            forms: vec![
                LearnedForm {
                    scheme: "construction".to_string(),
                    name: "generalized_loop".to_string(),
                    constraints: vec!["phases_sequential".to_string()],
                    slots: vec![
                        "state".to_string(),
                        "input".to_string(),
                        "render".to_string(),
                    ],
                    phases: vec![],
                    tokens: vec![],
                    expression: String::new(),
                    sources: vec!["library:books/rust_book.pdf".to_string()],
                    provenance: vec![],
                },
                LearnedForm {
                    scheme: "conditional".to_string(),
                    name: "conditional".to_string(),
                    constraints: vec![],
                    slots: vec!["premise".to_string(), "conclusion".to_string()],
                    phases: vec![],
                    tokens: vec!["conditional".to_string()],
                    expression: String::new(),
                    sources: vec!["library:books/Improve_your_Writing_Skills.pdf".to_string()],
                    provenance: vec![],
                },
                LearnedForm {
                    scheme: "law".to_string(),
                    name: "uses_component".to_string(),
                    constraints: vec![],
                    slots: vec![],
                    phases: vec![],
                    tokens: vec!["uses".to_string(), "component".to_string()],
                    expression: "uses_component(?x, ?y) :- has_component(?x, ?y).".to_string(),
                    sources: vec!["library:books/rust_book.pdf".to_string()],
                    provenance: vec![],
                },
            ],
            ..Default::default()
        };
        let plan = rheo_reason::program_plan::plan_program_with_learned(
            "a 20x20 maze with ghosts, pellets, score, arrows",
            &context,
        )
        .expect("plan");
        let program = assemble(&plan, "maze").expect("assemble");
        let source = program.file("src/main.rs").expect("main");
        assert!(
            source.contains("Learned forms (model model_test):"),
            "{source}"
        );
        assert!(source.contains("construction/generalized_loop"), "{source}");
        assert!(
            source.contains("library:books/Improve_your_Writing_Skills.pdf"),
            "{source}"
        );
        assert!(source.contains("mod learned_law_replay"), "{source}");
        assert!(source.contains("learned_laws_replay"), "{source}");
        let plain = rheo_reason::program_plan::plan_program(
            "a 20x20 maze with ghosts, pellets, score, arrows",
        )
        .expect("plain plan");
        let plain_program = assemble(&plain, "maze").expect("assemble plain");
        let plain_source = plain_program.file("src/main.rs").expect("main");
        assert_ne!(
            plain_source, source,
            "learned model must change generated code"
        );
        assert!(!plain_source.contains("mod learned_law_replay"));
        assert!(!plain_source.contains("Learned forms"));
    }

    #[test]
    fn a_component_outside_the_family_refuses_by_name() {
        let mut plan = snake_plan();
        plan.components.push(ProgramComponent {
            kind: ComponentKind::Collision,
            obligation: "a contact".to_string(),
            realization: Realization::Derived("contact"),
            params: Vec::new(),
            support: Vec::new(),
        });
        let reason = assemble(&plan, "x").expect_err("collision");
        assert!(reason.contains("collision"), "{reason}");
    }
}

#[cfg(test)]
mod geometry_tests {

    #[test]
    fn a_rectangular_board_has_runs_of_four() {
        // Connect Four: seven columns, six rows, four in a line.
        let lines = super::geometry_runs(7, 6, 4);
        // 6*4 horizontal + 7*3 vertical + 2 * (3*4) diagonal.
        assert_eq!(lines.len(), 24 + 21 + 12 + 12);
        assert!(lines.iter().all(|line| line.len() == 4));
        // Row-major from row 0: the first horizontal window is 0..=3.
        assert_eq!(lines[0], vec![0, 1, 2, 3]);
        // The last horizontal window is the bottom row's 38..=41.
        assert_eq!(lines[23], vec![38, 39, 40, 41]);
        assert!(lines.iter().all(|line| line.iter().all(|cell| *cell < 42)));
    }

    #[test]
    fn the_line_geometry_generalizes() {
        let three = super::geometry_runs(3, 3, 3);
        assert_eq!(three.len(), 8);
        assert!(three.iter().all(|line| line.len() == 3));
        assert_eq!(three[0], vec![0, 1, 2]);
        assert_eq!(three[3], vec![0, 3, 6]);
        assert_eq!(three[6], vec![0, 4, 8]);
        assert_eq!(three[7], vec![2, 4, 6]);
        // A second size: four rows, four columns, two diagonals of four.
        let four = super::geometry_runs(4, 4, 4);
        assert_eq!(four.len(), 10);
        assert!(four.iter().all(|line| line.len() == 4));
        assert_eq!(four[0], vec![0, 1, 2, 3]);
        assert_eq!(four[4], vec![0, 4, 8, 12]);
        assert_eq!(four[8], vec![0, 5, 10, 15]);
        assert_eq!(four[9], vec![3, 6, 9, 12]);
    }
}

/// Whether the request asks for the neighbour count of a grid. This is a
/// count-only program: the sentence states no birth/survival rule, so the
/// family computes counts and does not invent a next generation.
/// Returns `true` when `request.to_lowercase()` contains `"neighbour"` or `"neighbor"`; `request.to_lowercase()` contains `"count"`; `rheo_reason::program_plan::grid(&request.to_lowercase())` is present.
pub fn is_neighbour_count(request: &str) -> bool {
    let lower = request.to_lowercase();
    (lower.contains("neighbour") || lower.contains("neighbor"))
        && lower.contains("count")
        && rheo_reason::program_plan::grid(&lower).is_some()
}

/// A count-only grid: the neighbour law, its test, and a demo that prints the
/// counts. The board size is the sentence's.
pub fn plan_neighbour_count(request: &str) -> Result<ProgramPlan, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let lower = request.to_lowercase();
    let (width, height) = rheo_reason::program_plan::grid(&lower)
        .ok_or("a neighbour count needs a grid: `<width>x<height>`")?;
    let components = vec![
        derived_component(
            ComponentKind::Parse,
            "read the live-cell grid",
            "grid parse",
        ),
        derived_component(
            ComponentKind::Transform,
            "count live neighbours for every cell",
            "neighbour count law",
        ),
        derived_component(
            ComponentKind::Respond,
            "print the neighbour count demo",
            "literal output",
        ),
    ];
    Ok(application_plan(
        "neighbours",
        PlanSurface::Cli(CliSurface::Neighbour { width, height }),
        components,
    ))
}

pub fn assemble_neighbour_count(request: &str) -> Result<GeneratedProgram, String> {
    let plan = plan_neighbour_count(request)?;
    assemble_neighbour_count_from_plan(request, &plan)
}

pub fn assemble_neighbour_count_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_neighbour_count(request)?, learned)?;
    assemble_neighbour_count_from_plan(request, &plan)
}

pub fn assemble_neighbour_count_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let PlanSurface::Cli(CliSurface::Neighbour { width, height }) = &plan.surface else {
        return Err("assemble_neighbour_count_from_plan needs a neighbour surface".to_string());
    };
    let source = format!(
        r#"//! Generated by rheo from: {request}

const WIDTH: usize = {width};
const HEIGHT: usize = {height};

pub fn neighbours(live: &[bool], x: usize, y: usize) -> usize {{
    let mut count = 0;
    for dy in -1i32..=1 {{
        for dx in -1i32..=1 {{
            if dx == 0 && dy == 0 {{
                continue;
            }}
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            if nx < 0 || ny < 0 || nx >= WIDTH as i32 || ny >= HEIGHT as i32 {{
                continue;
            }}
            if live[ny as usize * WIDTH + nx as usize] {{
                count += 1;
            }}
        }}
    }}
    count
}}

pub fn counts(live: &[bool]) -> Vec<usize> {{
    (0..WIDTH * HEIGHT)
        .map(|at| neighbours(live, at % WIDTH, at / WIDTH))
        .collect()
}}

fn main() {{
    let mut live = vec![false; WIDTH * HEIGHT];
    live[0] = true;
    live[1] = true;
    live[6] = true;
    println!("demo: {{:?}}", counts(&live));
}}

#[cfg(test)]
mod tests {{
    use super::*;

    #[test]
    fn corners_and_edges_count_only_on_the_board() {{
        let mut live = vec![false; WIDTH * HEIGHT];
        live[0] = true;
        live[1] = true;
        live[6] = true;
        assert_eq!(neighbours(&live, 0, 0), 2);
        assert_eq!(neighbours(&live, 1, 0), 2);
        assert_eq!(neighbours(&live, 0, 1), 3);
        assert_eq!(counts(&live).len(), WIDTH * HEIGHT);
    }}
}}
"#
    );
    let header = learned_application_header(request, plan);
    let source = append_replay(
        source.replacen(
            &format!("//! Generated by rheo from: {request}\n"),
            &header,
            1,
        ),
        plan,
    );
    let cargo = "[package]\nname = \"neighbours\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n         [[bin]]\nname = \"neighbours\"\npath = \"src/main.rs\"\n\n[workspace]\n"
        .to_string();
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/main.rs".to_string(), source),
        ],
        derived: vec!["neighbours".to_string(), "counts".to_string()],
        templated: Vec::new(),
        test_plan: None,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

#[cfg(test)]
mod neighbour_tests {
    use super::*;

    #[test]
    fn a_neighbour_count_is_a_grid_family() {
        let request = "a 5x5 grid that counts neighbours";
        assert!(is_neighbour_count(request));
        let program = assemble_neighbour_count(request).expect("assemble");
        assert_eq!(program.derived, vec!["neighbours", "counts"]);
        let source = &program.files[1].1;
        assert!(source.contains("fn neighbours("), "{source}");
        assert!(source.contains("WIDTH: usize = 5"), "{source}");
    }

    #[test]
    fn a_neighbourless_request_is_not_this_family() {
        assert!(!is_neighbour_count("a 5x5 grid of marks"));
    }
}

#[cfg(test)]
mod marks_variant_tests {
    use super::*;

    #[test]
    fn a_stated_grid_and_win_length_are_the_marks_family() {
        let request = "a 10x10 grid game that places marks and checks rows, first to five wins";
        assert!(is_marks(request));
        let program = assemble_marks(request).expect("assemble");
        assert!(
            program
                .templated
                .iter()
                .any(|name| name == "marks_rect_test")
        );
        let source = &program.files[1].1;
        assert!(
            source.contains("fn winner(board: &[char; 100])"),
            "{source}"
        );
        assert!(source.contains("[' '; 100]"), "{source}");
    }

    #[test]
    fn a_marks_request_without_a_win_length_is_not_this_family() {
        assert!(!is_marks("a 10x10 grid game that places marks"));
    }
}

/// Whether the request asks for a small HTTP route server.
pub fn is_http(request: &str) -> bool {
    let lower = request.to_lowercase();
    (lower.contains("http") || lower.contains("web server") || lower.contains("web route"))
        && (lower.contains("server") || lower.contains("route") || lower.contains("endpoint"))
}

pub(crate) fn http_route_parts(request: &str) -> (String, String, String) {
    let method = if request.to_lowercase().contains("post") {
        "POST"
    } else {
        "GET"
    }
    .to_string();
    let path = request
        .split_whitespace()
        .map(|token| {
            token.trim_matches(|ch: char| matches!(ch, '`' | '"' | '\'' | ',' | '.' | ';'))
        })
        .find(|token| token.starts_with('/') && token.len() > 1)
        .unwrap_or("/hello")
        .to_string();
    let lower = request.to_lowercase();
    let body = lower
        .find("returns")
        .or_else(|| lower.find("returning"))
        .map(|at| {
            let rest = request[at..]
                .split_once(|ch: char| ch.is_whitespace())
                .map(|(_, rest)| rest.trim())
                .unwrap_or("");
            rest.split_whitespace()
                .take(4)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .map(|text| {
            text.trim_matches(|ch: char| matches!(ch, '`' | '"' | '\'' | ',' | '.' | ';'))
                .chars()
                .filter(|ch| !matches!(ch, '{' | '}' | '"' | ';' | '\n'))
                .collect::<String>()
        })
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "hello".to_string());
    (method, path, body)
}

pub fn plan_http(request: &str) -> Result<ProgramPlan, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    if !is_http(request) {
        return Err("an http request needs a server/route cue".to_string());
    }
    let (method, path, body) = http_route_parts(request);
    let components = vec![
        derived_component(
            ComponentKind::Parse,
            "parse the HTTP request line",
            "http request parse",
        ),
        derived_component(
            ComponentKind::Route,
            "dispatch method and path to the declared route",
            "literal route dispatch",
        ),
        template_component(
            ComponentKind::Respond,
            "write the HTTP response and expose route_response",
            "http_main",
            &[],
        ),
    ];
    Ok(application_plan(
        "http_route",
        PlanSurface::Http { method, path, body },
        components,
    ))
}

pub fn assemble_http(request: &str) -> Result<GeneratedProgram, String> {
    let plan = plan_http(request)?;
    assemble_http_from_plan(request, &plan)
}

pub fn assemble_http_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_http(request)?, learned)?;
    assemble_http_from_plan(request, &plan)
}

pub fn assemble_http_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let PlanSurface::Http { method, path, body } = &plan.surface else {
        return Err("assemble_http_from_plan needs an HTTP surface".to_string());
    };
    let binary = "http_route";
    let mut bindings = BTreeMap::new();
    bindings.insert("method", method.clone());
    bindings.insert("path", path.clone());
    bindings.insert("body", body.clone());
    let (main, main_name) = bind_with_learned("http_main", &bindings, &plan.learned_templates)?;
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n[workspace]\n"
    );
    let header = learned_application_header(request, plan);
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            (
                "src/main.rs".to_string(),
                append_replay(format!("{header}\n{main}"), plan),
            ),
        ],
        derived: Vec::new(),
        templated: vec![main_name.unwrap_or_else(|| "http_main".to_string())],
        test_plan: None,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

/// Whether the request asks for a connect-and-retry program: a connection to a
/// server plus a retry law. No grid is implied.
/// Returns `true` when `request.to_lowercase()` contains `"connect"`; `request.to_lowercase()` contains `"server"` or `"tcp"` or `"socket"`; `request.to_lowercase()` contains `"retry"` or `"retries"`.
pub fn is_retry(request: &str) -> bool {
    let lower = request.to_lowercase();
    let connects = lower.contains("connect")
        && (lower.contains("server") || lower.contains("tcp") || lower.contains("socket"));
    let retries = lower.contains("retry") || lower.contains("retries");
    connects && retries
}

/// The retry count the sentence states: a small number word or digit.
pub(crate) fn retry_attempts(lower: &str) -> u32 {
    for (word, number) in [
        ("once", 1),
        ("twice", 2),
        ("three", 3),
        ("four", 4),
        ("five", 5),
        ("six", 6),
        ("seven", 7),
        ("eight", 8),
        ("nine", 9),
        ("ten", 10),
    ] {
        if lower.contains(word) {
            return number;
        }
    }
    lower
        .split(|ch: char| !ch.is_ascii_digit())
        .find(|digits| !digits.is_empty())
        .and_then(|digits| digits.parse().ok())
        .filter(|number| (1..=10).contains(number))
        .unwrap_or(5)
}

/// A connect-and-retry program: a generic retry law with a doubling delay, a
/// deterministic test, and a demo that simulates two refusals. The real
/// connection lives in `main`; tests never touch the network.
pub fn plan_retry(request: &str) -> Result<ProgramPlan, String> {
    if let Some(reason) = crate::fidelity::request_gap(request) {
        return Err(reason);
    }
    let attempts = retry_attempts(&request.to_lowercase());
    let components = vec![
        derived_component(
            ComponentKind::Retry,
            "retry an operation with exponential backoff",
            "doubling retry law",
        ),
        derived_component(
            ComponentKind::Respond,
            "print success or the final failure",
            "literal output",
        ),
    ];
    Ok(application_plan(
        "retry",
        PlanSurface::Cli(CliSurface::Retry { attempts }),
        components,
    ))
}

pub fn assemble_retry(request: &str) -> Result<GeneratedProgram, String> {
    let plan = plan_retry(request)?;
    assemble_retry_from_plan(request, &plan)
}

pub fn assemble_retry_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<GeneratedProgram, String> {
    let plan = apply_learned(plan_retry(request)?, learned)?;
    assemble_retry_from_plan(request, &plan)
}

pub fn assemble_retry_from_plan(
    request: &str,
    plan: &ProgramPlan,
) -> Result<GeneratedProgram, String> {
    let PlanSurface::Cli(CliSurface::Retry { attempts }) = &plan.surface else {
        return Err("assemble_retry_from_plan needs a retry surface".to_string());
    };
    let source = format!(
        r#"//! Generated by rheo from: {request}

use std::io;
use std::thread;
use std::time::Duration;

const ATTEMPTS: u32 = {attempts};
const DELAY_MS: u64 = 100;

/// Try `connect` until it succeeds or `attempts` are spent. The delay doubles
/// after each failure; the last error is returned.
pub fn retry<T, F>(attempts: u32, mut connect: F) -> Result<T, String>
where
    F: FnMut() -> io::Result<T>,
{{
    let mut delay = DELAY_MS;
    let mut last = String::new();
    for attempt in 0..attempts {{
        match connect() {{
            Ok(value) => return Ok(value),
            Err(error) => {{
                last = error.to_string();
                if attempt + 1 < attempts {{
                    thread::sleep(Duration::from_millis(delay));
                    delay = delay.saturating_mul(2);
                }}
            }}
        }}
    }}
    Err(last)
}}

fn main() {{
    if std::env::var("RHEO_DEMO").is_ok() {{
        let mut tries = 0;
        let result: Result<u8, String> = retry(ATTEMPTS, || {{
            tries += 1;
            if tries < 3 {{
                Err(io::Error::new(io::ErrorKind::Other, "refused"))
            }} else {{
                Ok(1)
            }}
        }});
        println!("demo: {{result:?}} after {{tries}} attempts");
        return;
    }}
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:9".to_string());
    match retry(ATTEMPTS, || std::net::TcpStream::connect(&address)) {{
        Ok(stream) => {{
            let peer = stream
                .peer_addr()
                .map(|addr| addr.to_string())
                .unwrap_or_else(|_| address.clone());
            println!("connected to {{peer}}");
        }}
        Err(error) => println!("failed: {{error}}"),
    }}
}}

#[cfg(test)]
mod tests {{
    use super::*;

    #[test]
    fn retries_until_success() {{
        let mut tries = 0;
        let value: Result<u8, String> = retry(3, || {{
            tries += 1;
            if tries < 3 {{
                Err(io::Error::new(io::ErrorKind::Other, "refused"))
            }} else {{
                Ok(7)
            }}
        }});
        assert_eq!(value, Ok(7));
        assert_eq!(tries, 3);
    }}

    #[test]
    fn gives_up_after_the_last_attempt() {{
        let mut tries = 0;
        let value: Result<u8, String> = retry(2, || {{
            tries += 1;
            Err(io::Error::new(io::ErrorKind::Other, "refused"))
        }});
        assert!(value.is_err());
        assert_eq!(tries, 2);
    }}
}}
"#
    );
    let header = learned_application_header(request, plan);
    let source = append_replay(
        source.replacen(
            &format!("//! Generated by rheo from: {request}\n"),
            &header,
            1,
        ),
        plan,
    );
    let cargo = "[package]\nname = \"retry\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
         [[bin]]\nname = \"retry\"\npath = \"src/main.rs\"\n\n[workspace]\n"
        .to_string();
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/main.rs".to_string(), source),
        ],
        derived: vec!["retry".to_string()],
        templated: Vec::new(),
        test_plan: None,
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok(program)
}

#[cfg(test)]
mod retry_tests {
    use super::*;

    #[test]
    fn a_connect_and_retry_is_its_own_family() {
        let request =
            "a program that connects to a TCP server and retries five times with doubling delay";
        assert!(is_retry(request));
        let program = assemble_retry(request).expect("assemble");
        assert_eq!(program.derived, vec!["retry"]);
        let source = &program.files[1].1;
        assert!(source.contains("fn retry<T, F>"), "{source}");
        assert!(source.contains("const ATTEMPTS: u32 = 5"), "{source}");
    }

    #[test]
    fn a_retry_without_a_connection_is_not_this_family() {
        assert!(!is_retry("a program that retries five times"));
    }

    #[test]
    fn causal_targets_select_causal_learned_forms_and_order_connectors_only() {
        let program = GeneratedProgram {
            files: Vec::new(),
            derived: vec![
                "order_contract:connector_ab".to_string(),
                "wrap".to_string(),
            ],
            templated: Vec::new(),
            test_plan: None,
            participation: FormParticipation::default(),
            active_information: Some(ActiveInformationGraph {
                demand: Vec::new(),
                premises: vec![
                    ActivePremise {
                        id: "learned:operation/portal_form".to_string(),
                        causal: true,
                        witness: None,
                    },
                    ActivePremise {
                        id: "form:game_loop".to_string(),
                        causal: true,
                        witness: None,
                    },
                    ActivePremise {
                        id: "learned:operation/advisory_form".to_string(),
                        causal: false,
                        witness: None,
                    },
                ],
                artifacts: Vec::new(),
                advisory: vec!["learned:operation/advisory_form".to_string()],
                edges: Vec::new(),
                output_digest: "digest".to_string(),
            }),
            mirror_report: None,
        };
        assert_eq!(
            program.causal_targets(),
            vec!["connector_ab".to_string(), "portal_form".to_string()]
        );
    }
}
