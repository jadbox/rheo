//!`rheo-read`: offline candidate reader report.
//
//!```text
//!rheo-read --text hiley.txt --gold hiley-heldout.tsv \
//!          --wordnet training/lexicons/wordnet-3.1/dict \
//!          --verbnet training/lexicons/verbnet-3.3/verbnet3.3
// ```

use crate::branch;
use crate::cues;
use crate::graph;
use crate::index;
use crate::ops;
use crate::patterns;
use crate::query;
use crate::reader::{Reader, evaluate, load_gold, seed_verbs};
use crate::review;
use crate::scope;
use crate::verbnet::VerbNet;
use crate::wordnet::WordNet;
use rheo_reason::support::SupportProfile;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Bump when the reader's output changes. The one constant lives in
/// `rheo-effect`, shared with the service's knowledge keys.
use rheo_effect::READER_VERSION;

/// The basis an answer carries: a library-resolved document names its entry;
/// an explicit target names its path. `RHEO_LIBRARY_ENTRY` is set by the `rheo`
/// CLI when the resolver picked a library book.
fn basis_for(target: Option<&str>, document_hash: u64, entry: Option<&str>) -> rheo_effect::Basis {
    if let Some(entry) = entry {
        return rheo_effect::Basis::Library {
            entry: entry.to_string(),
        };
    }
    rheo_effect::Basis::Explicit {
        target: target
            .map(str::to_string)
            .unwrap_or_else(|| format!("document:{document_hash:016x}")),
    }
}

#[cfg(test)]
mod basis_tests {
    use super::*;

    #[test]
    fn a_library_entry_names_the_basis() {
        assert!(matches!(
            basis_for(Some("a.txt"), 0, Some("books/a.pdf")),
            rheo_effect::Basis::Library { .. }
        ));
        assert!(matches!(
            basis_for(Some("a.txt"), 0, None),
            rheo_effect::Basis::Explicit { .. }
        ));
    }
}

/// The standalone `rheo-read` entry and the reader mode embedded in `rheo`.
pub fn main_entry() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rheo-read: {message}");
            ExitCode::from(3)
        }
    }
}

/// The dispatch switches: parsed once, read by every handler.
#[derive(Default)]
struct Options {
    region_mode: bool,
    term_mode: bool,
    index_mode: bool,
    graph_mode: bool,
    branch_mode: bool,
    ask_mode: bool,
    review_mode: bool,
    patterns_mode: bool,
    rename_mode: bool,
    compact_mode: bool,
    pack_mode: bool,
    condense_mode: bool,
    span_cut_mode: bool,
    core_mode: bool,
    modality_mode: bool,
    policy_mode: bool,
    structural_mode: bool,
    public_tested_mode: bool,
    json_mode: bool,
    explain_mode: bool,
    any_mode: bool,
    all_mode: bool,
    overview_mode: bool,
    suggest_mode: bool,
    why: bool,
    suggest_limit: usize,
}

fn check_certificate(
    cert_path: String,
    text: String,
    wordnet: String,
    roster: Option<String>,
) -> Result<ExitCode, String> {
    let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
    let roster = match roster {
        Some(path) => Some(index::Roster::load(Path::new(&path))?),
        None => None,
    };
    let wordnet = WordNet::load(Path::new(&wordnet))?;
    let report = index::build_filtered(&text, roster.as_ref(), Some(&wordnet));
    let graph = graph::build(&text, &report, &wordnet);
    let input =
        std::fs::read_to_string(&cert_path).map_err(|error| format!("{cert_path}: {error}"))?;
    let certificate = rheo_reason::reader_cert::Certificate::parse(&input)?;
    if certificate.kind != "discovery" {
        return Err(format!(
            "certificate kind `{}` is not a discovery certificate",
            certificate.kind
        ));
    }
    let page_pairs: Vec<(usize, String)> = crate::reader::pages(&text)
        .into_iter()
        .map(|page| (page.number, page.text))
        .collect();
    certificate.verify(&text, &page_pairs)?;
    let entities: std::collections::BTreeMap<String, String> = report
        .admitted()
        .map(|entity| (entity.id.clone(), entity.display.clone()))
        .collect();
    if certificate.entities != entities {
        return Err("certificate entities differ from the rebuilt index".to_string());
    }
    let facts: std::collections::BTreeMap<
        String,
        (
            String,
            usize,
            std::collections::BTreeMap<String, String>,
            String,
        ),
    > = graph
        .admitted()
        .map(|event| {
            (
                event.id.clone(),
                (
                    event.kind.clone(),
                    event.page,
                    event.roles.clone(),
                    event.sentence.clone(),
                ),
            )
        })
        .collect();
    if certificate.facts.len() != facts.len() {
        return Err("certificate fact count differs from the rebuilt graph".to_string());
    }
    for fact in &certificate.facts {
        let Some(expected) = facts.get(&fact.id) else {
            return Err(format!("fact `{}` is not in the rebuilt graph", fact.id));
        };
        if expected.0 != fact.kind
            || expected.1 != fact.page
            || expected.2 != fact.roles
            || expected.3 != fact.quote
        {
            return Err(format!("fact `{}` differs from the rebuilt graph", fact.id));
        }
    }
    println!(
        "certificate: rebuilt ok ({} facts, text {:016x})",
        certificate.facts.len(),
        certificate.text_hash
    );
    Ok(ExitCode::SUCCESS)
}

fn write_patterns(
    text: String,
    verbs_file: Option<String>,
    out: Option<String>,
) -> Result<ExitCode, String> {
    let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
    let mut verbs = std::collections::BTreeSet::new();
    for seed in seed_verbs() {
        for form in cues::forms(seed) {
            verbs.insert(form);
        }
    }
    if let Some(verbs_file) = verbs_file {
        let input = std::fs::read_to_string(&verbs_file)
            .map_err(|error| format!("{verbs_file}: {error}"))?;
        for line in input.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            for form in cues::forms(line) {
                verbs.insert(form);
            }
        }
    }
    let parses = patterns::parse_text(&text, &verbs);
    let mut output = String::from(
        "# page	pattern	subject	verb	object	negative	sentence
",
    );
    for parse in &parses {
        output.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            parse.page,
            parse.pattern,
            parse.subject,
            parse.verb,
            parse.object,
            parse.negative,
            parse.sentence.replace(['\t', '\n'], " ")
        ));
    }
    if let Some(out) = out {
        std::fs::write(&out, output).map_err(|error| format!("{out}: {error}"))?;
    } else {
        print!("{output}");
    }
    println!("patterns: parses={}", parses.len());
    Ok(ExitCode::SUCCESS)
}

fn write_cues(
    seeds: String,
    out: String,
    wordnet: String,
    verbnet: String,
) -> Result<ExitCode, String> {
    let wordnet = WordNet::load(Path::new(&wordnet))?;
    let verbnet = VerbNet::load(Path::new(&verbnet))?;
    let seeds = cues::load_seeds(Path::new(&seeds))?;
    let cues = cues::expand(&seeds, &wordnet, &verbnet);
    cues::write(&cues, Path::new(&out))?;
    println!(
        "cues: relations={} seeds={} cues={}",
        cues.iter()
            .map(|cue| cue.relation.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        seeds.len(),
        cues.len()
    );
    Ok(ExitCode::SUCCESS)
}

fn write_review(
    text: String,
    roster: String,
    out: String,
    wordnet: String,
    verbs_file: Option<String>,
    decisions: Option<String>,
    scenes: Option<String>,
) -> Result<ExitCode, String> {
    let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
    let roster = review::roster(Path::new(&roster))?;
    let wordnet = WordNet::load(Path::new(&wordnet))?;
    let mut verbs = std::collections::BTreeSet::new();
    for seed in seed_verbs() {
        for form in cues::forms(seed) {
            verbs.insert(form);
        }
    }
    if let Some(verbs_file) = verbs_file {
        let input = std::fs::read_to_string(&verbs_file)
            .map_err(|error| format!("{verbs_file}: {error}"))?;
        for line in input.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            for form in cues::forms(line) {
                verbs.insert(form);
            }
        }
    }
    let parses = patterns::parse_text_with_wordnet(&text, &verbs, &wordnet);
    let proposals = review::propose(&parses, &wordnet, &roster);
    let decisions = match decisions {
        Some(path) => review::decisions(Path::new(&path))?,
        None => std::collections::BTreeMap::new(),
    };
    let rows = review::apply(&proposals, &decisions);
    let page_scene = match scenes {
        Some(path) => load_scenes(Path::new(&path))?,
        None => std::collections::BTreeMap::new(),
    };
    review::write_with_scenes(&rows, Path::new(&out), &page_scene)?;
    let (total, accepted, rejected, pending) = review::counts(&rows);
    let pages = review::coverage(&rows).len();
    println!(
        "review: proposals={total} accepted={accepted} rejected={rejected} pending={pending} pages={pages} out={out}"
    );
    Ok(ExitCode::SUCCESS)
}

fn check_scope_cert(path: String, scope: Option<String>, json: bool) -> Result<ExitCode, String> {
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let certificate: serde_json::Value =
        serde_json::from_str(&input).map_err(|error| format!("{path}: {error}"))?;
    let sources = if let Some(scope) = scope.as_deref() {
        let mut sources = Vec::new();
        for document in resolve_scope_paths(scope)? {
            if let Ok(text) = std::fs::read_to_string(&document) {
                sources.push((document.display().to_string(), text));
            }
        }
        Some(sources)
    } else {
        None
    };
    match query::multidoc::verify_certificate(&certificate, sources.as_deref()) {
        Ok(()) => {
            if json {
                println!("{}", serde_json::json!({"ok": true}));
            } else {
                println!("scope certificate: ok");
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            if json {
                println!("{}", serde_json::json!({"ok": false, "error": error}));
            } else {
                eprintln!("scope certificate: {error}");
            }
            Ok(ExitCode::from(1))
        }
    }
}

/// The parsed surface: every flag and value, before precedence is applied.
struct Raw {
    options: Options,
    text: Option<String>,
    scope: Option<String>,
    scope_texts: Vec<String>,
    retract: Option<String>,
    query_atom: Option<String>,
    check_scope: Option<String>,
    gold: Option<String>,
    wordnet: Option<String>,
    verbnet: Option<String>,
    seeds: Option<String>,
    layout: Option<String>,
    source: Option<String>,
    chapter: Option<usize>,
    section: Option<String>,
    pages: Option<(usize, usize)>,
    question: Option<String>,
    what_if: Option<String>,
    cache: Option<String>,
    support_profile: Option<SupportProfile>,
    roster: Option<String>,
    states: Option<String>,
    decisions: Option<String>,
    verbs_file: Option<String>,
    scenes: Option<String>,
    out: Option<String>,
    cert: Option<String>,
    check_cert: Option<String>,
    substitutions: Vec<String>,
    declares: Vec<String>,
    spec: Option<String>,
    map: Option<String>,
    root: Option<String>,
    policy: Option<String>,
    manifest: Option<String>,
}

/// The ask path's inputs: the switches plus the data it reads.
struct AskArgs {
    options: Options,
    text: Option<String>,
    scope: Option<String>,
    scope_texts: Vec<String>,
    wordnet: Option<String>,
    chapter: Option<usize>,
    section: Option<String>,
    pages: Option<(usize, usize)>,
    question: Option<String>,
    what_if: Option<String>,
    cache: Option<String>,
    support_profile: Option<SupportProfile>,
    roster: Option<String>,
    states: Option<String>,
    cert: Option<String>,
}

/// The branch path's inputs.
struct BranchArgs {
    options: Options,
    text: Option<String>,
    scope: Option<String>,
    scope_texts: Vec<String>,
    retract: Option<String>,
    query_atom: Option<String>,
    wordnet: Option<String>,
    cache: Option<String>,
    roster: Option<String>,
    cert: Option<String>,
}

/// The validated intent: one variant, so illegal flag combinations cannot exist.
enum Command {
    Region {
        layout: String,
        question: String,
        source: Option<String>,
    },
    Term {
        layout: String,
        question: String,
        source: Option<String>,
    },
    CheckCert {
        cert: String,
        text: String,
        wordnet: String,
        roster: Option<String>,
    },
    Index {
        text: String,
        out: String,
        roster: Option<String>,
        wordnet: Option<String>,
    },
    Graph {
        text: String,
        out: String,
        wordnet: String,
        roster: Option<String>,
    },
    CheckScope {
        cert: String,
        scope: Option<String>,
        json: bool,
    },
    Branch(Box<BranchArgs>),
    Ask(Box<AskArgs>),
    Review {
        text: String,
        roster: String,
        out: String,
        wordnet: String,
        verbs_file: Option<String>,
        decisions: Option<String>,
        scenes: Option<String>,
    },
    Patterns {
        text: String,
        verbs_file: Option<String>,
        out: Option<String>,
    },
    Rename {
        text: String,
        substitutions: Vec<String>,
        wordnet: Option<String>,
        roster: Option<String>,
        json: bool,
    },
    Pack {
        text: Option<String>,
        scope_texts: Vec<String>,
        wordnet: Option<String>,
        declares: Vec<String>,
        json: bool,
    },
    Compact {
        text: String,
        chapter: Option<usize>,
        pages: Option<(usize, usize)>,
        wordnet: Option<String>,
        roster: Option<String>,
        cache: Option<String>,
        condense: bool,
        core: bool,
        span_cut: bool,
        json: bool,
    },
    ModalityCheck {
        spec: Option<String>,
        map: Option<String>,
        root: Option<String>,
        json: bool,
    },
    PolicyCheck {
        policy: Option<String>,
        manifest: Option<String>,
        root: Option<String>,
        structural: bool,
        public_tested: bool,
        json: bool,
    },
    Seeds {
        seeds: String,
        out: String,
        wordnet: String,
        verbnet: String,
    },
    Reader {
        text: String,
        gold: String,
        wordnet: String,
        verbnet: String,
    },
}

fn require(value: Option<String>, message: &str) -> Result<String, String> {
    value.ok_or_else(|| message.to_string())
}

impl Raw {
    /// Precedence, in one place. The first matching mode wins, and its required
    /// values become non-optional at construction, so no handler re-checks them.
    fn into_command(mut self) -> Result<Command, String> {
        if self.options.region_mode {
            return Ok(Command::Region {
                layout: require(self.layout.take(), "`--region` requires `--layout`")?,
                question: require(self.question.take(), "`--region` requires `--question`")?,
                source: self.source.take(),
            });
        }
        if self.options.term_mode {
            return Ok(Command::Term {
                layout: require(self.layout.take(), "`--term` requires `--layout`")?,
                question: require(self.question.take(), "`--term` requires `--question`")?,
                source: self.source.take(),
            });
        }
        if let Some(cert) = self.check_cert.take() {
            return Ok(Command::CheckCert {
                cert,
                text: require(self.text.take(), "`--check-cert` requires `--text`")?,
                wordnet: require(self.wordnet.take(), "`--check-cert` requires `--wordnet`")?,
                roster: self.roster.take(),
            });
        }
        if self.options.index_mode {
            return Ok(Command::Index {
                text: require(self.text.take(), "`--index` requires `--text`")?,
                out: require(self.out.take(), "`--index` requires `--out`")?,
                roster: self.roster.take(),
                wordnet: self.wordnet.take(),
            });
        }
        if self.options.graph_mode {
            return Ok(Command::Graph {
                text: require(self.text.take(), "`--graph` requires `--text`")?,
                out: require(self.out.take(), "`--graph` requires `--out`")?,
                wordnet: require(self.wordnet.take(), "`--graph` requires `--wordnet`")?,
                roster: self.roster.take(),
            });
        }
        if let Some(cert) = self.check_scope.take() {
            return Ok(Command::CheckScope {
                cert,
                scope: self.scope.take(),
                json: self.options.json_mode,
            });
        }
        if self.options.branch_mode {
            return Ok(Command::Branch(Box::new(BranchArgs {
                options: self.options,
                text: self.text,
                scope: self.scope,
                scope_texts: self.scope_texts,
                retract: self.retract,
                query_atom: self.query_atom,
                wordnet: self.wordnet,
                cache: self.cache,
                roster: self.roster,
                cert: self.cert,
            })));
        }
        if self.options.ask_mode {
            return Ok(Command::Ask(Box::new(AskArgs {
                options: self.options,
                text: self.text,
                scope: self.scope,
                scope_texts: self.scope_texts,
                wordnet: self.wordnet,
                chapter: self.chapter,
                section: self.section,
                pages: self.pages,
                question: self.question,
                what_if: self.what_if,
                cache: self.cache,
                support_profile: self.support_profile,
                roster: self.roster,
                states: self.states,
                cert: self.cert,
            })));
        }
        if self.options.review_mode {
            return Ok(Command::Review {
                text: require(self.text.take(), "`--review` requires `--text`")?,
                roster: require(self.roster.take(), "`--review` requires `--roster`")?,
                out: require(self.out.take(), "`--review` requires `--out`")?,
                wordnet: require(self.wordnet.take(), "`--review` requires `--wordnet`")?,
                verbs_file: self.verbs_file.take(),
                decisions: self.decisions.take(),
                scenes: self.scenes.take(),
            });
        }
        if self.options.patterns_mode {
            return Ok(Command::Patterns {
                text: require(self.text.take(), "`--patterns` requires `--text`")?,
                verbs_file: self.verbs_file.take(),
                out: self.out.take(),
            });
        }
        if self.options.rename_mode {
            return Ok(Command::Rename {
                text: require(self.text.take(), "`--rename` requires `--text`")?,
                substitutions: std::mem::take(&mut self.substitutions),
                wordnet: self.wordnet.take(),
                roster: self.roster.take(),
                json: self.options.json_mode,
            });
        }
        if self.options.pack_mode {
            return Ok(Command::Pack {
                text: self.text.take(),
                scope_texts: std::mem::take(&mut self.scope_texts),
                wordnet: self.wordnet.take(),
                declares: std::mem::take(&mut self.declares),
                json: self.options.json_mode,
            });
        }
        if self.options.compact_mode {
            return Ok(Command::Compact {
                text: require(self.text.take(), "`--compact` requires `--text`")?,
                chapter: self.chapter.take(),
                pages: self.pages.take(),
                wordnet: self.wordnet.take(),
                roster: self.roster.take(),
                cache: self.cache.take(),
                condense: self.options.condense_mode,
                core: self.options.core_mode,
                span_cut: self.options.span_cut_mode,
                json: self.options.json_mode,
            });
        }
        if self.options.modality_mode {
            return Ok(Command::ModalityCheck {
                spec: self.spec.take(),
                map: self.map.take(),
                root: self.root.take(),
                json: self.options.json_mode,
            });
        }
        if self.options.policy_mode {
            return Ok(Command::PolicyCheck {
                policy: self.policy.take(),
                manifest: self.manifest.take(),
                root: self.root.take(),
                structural: self.options.structural_mode,
                public_tested: self.options.public_tested_mode,
                json: self.options.json_mode,
            });
        }
        if let Some(seeds) = self.seeds.take() {
            let wordnet = require(self.wordnet.take(), "missing `--wordnet`")?;
            let verbnet = require(self.verbnet.take(), "missing `--verbnet`")?;
            let out = require(self.out.take(), "`--seeds` requires `--out`")?;
            return Ok(Command::Seeds {
                seeds,
                out,
                wordnet,
                verbnet,
            });
        }
        let wordnet = require(self.wordnet.take(), "missing `--wordnet`")?;
        let verbnet = require(self.verbnet.take(), "missing `--verbnet`")?;
        let text = require(self.text.take(), "missing `--text`")?;
        let gold = require(self.gold.take(), "missing `--gold`")?;
        Ok(Command::Reader {
            text,
            gold,
            wordnet,
            verbnet,
        })
    }
}

fn parse_args(args: &[String]) -> Result<Raw, String> {
    let mut options = Options {
        suggest_limit: 5,
        ..Options::default()
    };
    let mut text = None;
    let mut scope: Option<String> = None;
    let mut scope_texts: Vec<String> = Vec::new();
    let mut retract: Option<String> = None;
    let mut query_atom: Option<String> = None;
    let mut check_scope: Option<String> = None;
    let mut gold = None;
    let mut wordnet = None;
    let mut verbnet = None;
    let mut seeds = None;
    let mut layout: Option<String> = None;
    let mut source: Option<String> = None;
    let mut chapter: Option<usize> = None;
    let mut section: Option<String> = None;
    let mut pages: Option<(usize, usize)> = None;
    let mut question = None;
    let mut what_if: Option<String> = None;
    let mut cache = None;
    let mut support_profile = Some(SupportProfile::english());
    let mut roster = None;
    let mut states = None;
    let mut decisions = None;
    let mut verbs_file = None;
    let mut scenes = None;
    let mut out = None;
    let mut cert = None;
    let mut check_cert = None;
    let mut substitutions: Vec<String> = Vec::new();
    let mut declares: Vec<String> = Vec::new();
    let mut spec = None;
    let mut map = None;
    let mut root = None;
    let mut policy = None;
    let mut manifest = None;
    let mut contract_version: Option<u32> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--text" => text = Some(crate::flag_value(args, &mut index, "--text", "a path")?),
            "--scope" => {
                scope = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--scope",
                    "a path, directory, or glob",
                )?)
            }
            "--scope-text" => scope_texts.push(crate::flag_value(
                args,
                &mut index,
                "--scope-text",
                "a path",
            )?),
            "--check-scope" => {
                check_scope = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--check-scope",
                    "a certificate",
                )?)
            }
            "--branch" => {
                options.branch_mode = true;
                index += 1;
            }
            "--retract" => {
                retract = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--retract",
                    "a ground atom",
                )?)
            }
            "--query-atom" => {
                query_atom = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--query-atom",
                    "a ground atom",
                )?)
            }
            "--any" => {
                options.any_mode = true;
                index += 1;
            }
            "--all" => {
                options.all_mode = true;
                index += 1;
            }
            "--gold" => gold = Some(crate::flag_value(args, &mut index, "--gold", "a TSV")?),
            "--wordnet" => {
                wordnet = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--wordnet",
                    "a directory",
                )?)
            }
            "--verbnet" => {
                verbnet = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--verbnet",
                    "a directory",
                )?)
            }
            "--index" => {
                options.index_mode = true;
                index += 1;
            }
            "--graph" => {
                options.graph_mode = true;
                index += 1;
            }
            "--ask" => {
                options.ask_mode = true;
                index += 1;
            }
            "--region" => {
                options.region_mode = true;
                index += 1;
            }
            "--term" => {
                options.term_mode = true;
                index += 1;
            }
            "--layout" => {
                layout = Some(crate::flag_value(
                    args, &mut index, "--layout", "a path",
                )?)
            }
            "--source" => {
                source = Some(crate::flag_value(
                    args, &mut index, "--source", "a name",
                )?)
            }
            "--overview" => {
                options.ask_mode = true;
                options.overview_mode = true;
                index += 1;
            }
            "--suggest" => {
                options.ask_mode = true;
                options.suggest_mode = true;
                index += 1;
            }
            "--limit" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--limit` requires a number".to_string())?;
                options.suggest_limit = value
                    .parse::<usize>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| "`--limit` requires a positive number".to_string())?;
                index += 2;
            }
            "--chapter" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--chapter` requires a number".to_string())?;
                chapter = Some(
                    value
                        .parse()
                        .map_err(|_| "`--chapter` requires a number".to_string())?,
                );
                index += 2;
            }
            "--section" => {
                section = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--section",
                    "a number",
                )?)
            }
            "--pages" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--pages` requires A-B".to_string())?;
                pages = Some(parse_pages_option(value)?);
                index += 2;
            }
            "--why" => {
                options.why = true;
                index += 1;
            }
            "--json" => {
                options.json_mode = true;
                index += 1;
            }
            "--contract-version" => {
                contract_version = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "--contract-version requires a number".to_string())?
                        .parse()
                        .map_err(|_| "--contract-version requires a number".to_string())?,
                );
                index += 2;
            }
            "--explain" => {
                options.explain_mode = true;
                index += 1;
            }
            "--question" => {
                question = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--question",
                    "text",
                )?)
            }
            "--what-if" => {
                what_if = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--what-if",
                    "`<id>=false` or `auto`",
                )?)
            }
            "--cache" => {
                cache = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--cache",
                    "a directory",
                )?)
            }
            "--support-profile" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--support-profile` requires a file or `none`".to_string())?;
                support_profile = if value == "none" {
                    None
                } else {
                    let input = std::fs::read_to_string(value)
                        .map_err(|error| format!("{value}: {error}"))?;
                    Some(SupportProfile::parse(&input))
                };
                index += 2;
            }
            "--cert" => cert = Some(crate::flag_value(args, &mut index, "--cert", "a path")?),
            "--check-cert" => {
                check_cert = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--check-cert",
                    "a path",
                )?)
            }
            "--patterns" => {
                options.patterns_mode = true;
                index += 1;
            }
            "--review" => {
                options.review_mode = true;
                index += 1;
            }
            "--roster" => {
                roster = Some(crate::flag_value(
                    args, &mut index, "--roster", "a TSV",
                )?)
            }
            "--states" => {
                states = Some(crate::flag_value(
                    args, &mut index, "--states", "a TSV",
                )?)
            }
            "--decisions" => {
                decisions = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--decisions",
                    "a TSV",
                )?)
            }
            "--verbs" => {
                verbs_file = Some(crate::flag_value(
                    args, &mut index, "--verbs", "a file",
                )?)
            }
            "--scenes" => {
                scenes = Some(crate::flag_value(
                    args, &mut index, "--scenes", "a TSV",
                )?)
            }
            "--seeds" => seeds = Some(crate::flag_value(args, &mut index, "--seeds", "a TSV")?),
            "--out" => out = Some(crate::flag_value(args, &mut index, "--out", "a path")?),
            "--rename" => {
                options.rename_mode = true;
                index += 1;
            }
            "--compact" => {
                options.compact_mode = true;
                index += 1;
            }
            "--pack" => {
                options.pack_mode = true;
                index += 1;
            }
            "--declare" => declares.push(crate::flag_value(
                args,
                &mut index,
                "--declare",
                "subject|predicate|polarity|modality|turn",
            )?),
            "--span-cut" => {
                options.span_cut_mode = true;
                index += 1;
            }
            "--condense" => {
                // The user-facing path: a condensation is the default
                // product, and the lossless render is its witness.
                options.condense_mode = true;
                options.compact_mode = true;
                index += 1;
            }
            "--core" => {
                // The Golden core: definitions and normative sentences.
                options.core_mode = true;
                options.condense_mode = true;
                options.compact_mode = true;
                index += 1;
            }
            "--substitute" => substitutions.push(crate::flag_value(
                args,
                &mut index,
                "--substitute",
                "OLD=NEW",
            )?),
            "--modality-check" => {
                options.modality_mode = true;
                index += 1;
            }
            "--spec" => spec = Some(crate::flag_value(args, &mut index, "--spec", "a file")?),
            "--map" => {
                map = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--map",
                    "a TSV file",
                )?)
            }
            "--root" => {
                root = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--root",
                    "a directory",
                )?)
            }
            "--policy-check" => {
                options.policy_mode = true;
                index += 1;
            }
            "--structural" => {
                options.structural_mode = true;
                index += 1;
            }
            "--public-tested" => {
                options.public_tested_mode = true;
                index += 1;
            }
            "--policy" => {
                policy = Some(crate::flag_value(
                    args, &mut index, "--policy", "a file",
                )?)
            }
            "--manifest" => {
                manifest = Some(crate::flag_value(
                    args,
                    &mut index,
                    "--manifest",
                    "a Cargo.toml path",
                )?)
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => return Err(format!("unexpected argument `{value}`; see --help")),
        }
    }
    if let Some(version) = contract_version
        && version != rheo_effect::ENVELOPE_CONTRACT
    {
        return Err(format!(
            "reader contract {version} is not {}; rebuild rheo-read",
            rheo_effect::ENVELOPE_CONTRACT
        ));
    }
    Ok(Raw {
        options,
        text,
        scope,
        scope_texts,
        retract,
        query_atom,
        check_scope,
        gold,
        wordnet,
        verbnet,
        seeds,
        layout,
        source,
        chapter,
        section,
        pages,
        question,
        what_if,
        cache,
        support_profile,
        roster,
        states,
        decisions,
        verbs_file,
        scenes,
        out,
        cert,
        check_cert,
        substitutions,
        declares,
        spec,
        map,
        root,
        policy,
        manifest,
    })
}

fn run_branch(args: Box<BranchArgs>) -> Result<ExitCode, String> {
    let BranchArgs {
        options,
        text,
        scope,
        scope_texts,
        retract,
        query_atom,
        wordnet,
        cache,
        roster,
        cert,
    } = *args;

    let retract = retract.ok_or_else(|| "`--branch` requires `--retract`".to_string())?;
    let query_atom = query_atom.ok_or_else(|| "`--branch` requires `--query-atom`".to_string())?;
    let wordnet = wordnet.ok_or_else(|| "`--branch` requires `--wordnet`".to_string())?;
    if scope.is_some() || !scope_texts.is_empty() {
        if options.any_mode == options.all_mode {
            return Err("a scoped branch needs exactly one of `--any` or `--all`".to_string());
        }
        let quantifier = if options.any_mode {
            query::multidoc::Quantifier::Any
        } else {
            query::multidoc::Quantifier::All
        };
        return run_scope_branch(
            &query_atom,
            &retract,
            scope.as_deref(),
            &scope_texts,
            quantifier,
            &wordnet,
            roster.as_deref(),
            cert.as_deref(),
            cache.as_deref(),
            options.json_mode,
            options.why,
        );
    }
    let text = text.ok_or_else(|| "`--branch` requires `--text` or `--scope`".to_string())?;
    let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
    let roster = match roster {
        Some(path) => Some(index::Roster::load(Path::new(&path))?),
        None => None,
    };
    let cache_dir = cache
        .map(std::path::PathBuf::from)
        .unwrap_or_else(crate::knowledge::default_cache_dir);
    let ledger =
        crate::ask_ledger::load_or_build(text, roster, None, Path::new(&wordnet), &cache_dir)?;
    let graph = ledger.graph;
    let branch = branch::branch_graph(&graph, &retract, &query_atom)?;
    if let Some(path) = &cert {
        std::fs::write(path, &branch.certificate).map_err(|error| format!("{path}: {error}"))?;
        eprintln!(
            "branch certificate: {} bytes -> {path}",
            branch.certificate.len()
        );
    }
    if options.json_mode {
        // The branch is a hypothetical state: the answer row states it, and
        // the before/after states are the witnesses.
        let detail = format!(
            "branch {}: before {}, after {} (changed: {})",
            branch.state_hash, branch.before, branch.after, branch.changed
        );
        let answer = plugin_api::Json::Object(vec![
            ("label".to_string(), plugin_api::Json::string("answer")),
            ("detail".to_string(), plugin_api::Json::string(&detail)),
            (
                "assumption".to_string(),
                plugin_api::Json::string(&branch.assumption),
            ),
            ("query".to_string(), plugin_api::Json::string(&branch.query)),
            (
                "before".to_string(),
                plugin_api::Json::string(&branch.before),
            ),
            ("after".to_string(), plugin_api::Json::string(&branch.after)),
            (
                "changed".to_string(),
                plugin_api::Json::bool(branch.changed),
            ),
            (
                "branch".to_string(),
                plugin_api::Json::string(&branch.state_hash),
            ),
            (
                "certificate_bytes".to_string(),
                plugin_api::Json::number(branch.certificate.len()),
            ),
        ]);
        let witness = |label: &str, state: &str| {
            plugin_api::Json::Object(vec![
                ("label".to_string(), plugin_api::Json::string("witness")),
                ("detail".to_string(), plugin_api::Json::string(state)),
                ("state".to_string(), plugin_api::Json::string(label)),
            ])
        };
        let rows = vec![
            answer,
            witness("before", &branch.before),
            witness("after", &branch.after),
        ];
        let mut envelope = rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, rows);
        envelope.reason_code = "branch".to_string();
        println!("{}", envelope.render());
    } else {
        println!("{branch}");
    }
    Ok(ExitCode::SUCCESS)
}

/// A loaded ask document: the ledger, lexicon, and roster it needs.
struct AskDocument {
    report: index::IndexReport,
    graph: graph::GraphReport,
    wordnet: WordNet,
    roster: Option<index::Roster>,
    text: String,
    document_hash: u64,
    roster_hash: u64,
    ledger_dir: std::path::PathBuf,
}

fn load_ask_document(
    text: Option<&str>,
    roster: Option<&str>,
    cache: Option<&str>,
    states: Option<&str>,
    cert: Option<&str>,
    wordnet: &str,
    explain: bool,
) -> Result<AskDocument, String> {
    let text = text.ok_or_else(|| "`--ask` requires `--text` or `--scope`".to_string())?;
    let text = std::fs::read_to_string(text).map_err(|error| format!("{text}: {error}"))?;
    let cache_dir = cache
        .map(std::path::PathBuf::from)
        .unwrap_or_else(crate::knowledge::default_cache_dir);
    let roster = match roster {
        Some(path) => Some(index::Roster::load(Path::new(path))?),
        None => None,
    };
    let states = match states {
        Some(path) => Some(crate::states::States::load(Path::new(path))?),
        None => None,
    };
    let ledger =
        crate::ask_ledger::load_or_build(text, roster, states, Path::new(wordnet), &cache_dir)?;
    if let Some(reason) = &ledger.miss_reason {
        eprintln!("ledger: rebuild ({reason})");
    }
    if ledger.hit {
        if explain {
            eprintln!("ledger: cached {}", ledger.ledger_dir.display());
        }
    } else {
        eprintln!("{}", ledger.index.summary());
        eprintln!("{}", ledger.graph.summary());
    }
    let crate::ask_ledger::AskLedger {
        index: report,
        graph,
        wordnet,
        roster,
        text,
        document_hash,
        roster_hash,
        ledger_dir,
        ..
    } = ledger;
    if let Some(path) = cert {
        let facts = graph
            .admitted()
            .map(|event| rheo_reason::reader_cert::Fact {
                id: event.id.clone(),
                kind: event.kind.clone(),
                page: event.page,
                roles: event.roles.clone(),
                quote: event.sentence.clone(),
            });
        let entities = report
            .admitted()
            .map(|entity| (entity.id.clone(), entity.display.clone()));
        let certificate =
            rheo_reason::reader_cert::Certificate::new(&text, "discovery", entities, facts);
        certificate.write(std::path::Path::new(path))?;
        eprintln!(
            "certificate: {} facts, {} bytes -> {path}",
            certificate.facts.len(),
            certificate.render().len()
        );
    }
    Ok(AskDocument {
        report,
        graph,
        wordnet,
        roster,
        text,
        document_hash,
        roster_hash,
        ledger_dir,
    })
}

/// Strip a leading list marker (`1. `, `2) `, `- `, `* `) from a sub-question.
fn strip_list_marker(text: &str) -> &str {
    let trimmed = text.trim();
    if let Some(rest) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("• "))
    {
        return rest.trim();
    }
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && matches!(bytes.get(i), Some(b'.' | b')')) && bytes.get(i + 1) == Some(&b' ') {
        return trimmed[i + 2..].trim();
    }
    trimmed
}

/// Split a coordinated compound question (`What does X do, and what does it
/// NOT do?`, `How is X built; why is Y refused?`) when the second clause is
/// itself a full interrogative (>= 3 words starting with a WH word or auxiliary).
fn split_coordinated_question(question: &str) -> Vec<String> {
    const STARTERS: &[&str] = &[
        "who", "whom", "whose", "what", "which", "how", "when", "where", "why", "is", "are",
        "was", "were", "do", "does", "did", "can", "could", "will", "would", "shall", "should",
        "may", "might", "must", "has", "have", "had",
    ];
    let lower = question.to_ascii_lowercase();
    for sep in [", and ", ", or ", "; "] {
        if let Some(at) = lower.find(sep) {
            let left = question[..at].trim().trim_end_matches('?').trim();
            let right = question[at + sep.len()..].trim();
            let first = right
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_ascii_lowercase();
            let left_words = left.split_whitespace().count();
            let right_words = right.split_whitespace().count();
            if left_words >= 3 && right_words >= 3 && STARTERS.contains(&first.as_str()) {
                let mut out = vec![format!("{left}?")];
                out.extend(split_coordinated_question(right));
                return out;
            }
        }
    }
    vec![question.to_string()]
}

/// Split a prompt into its interrogative sentences (each ending at `?`),
/// stripping leading list markers and splitting coordinated compound questions.
/// Fragments without a question mark are context, not questions.
fn split_interrogatives(question: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in question.chars() {
        current.push(ch);
        if ch == '?' {
            let trimmed = strip_list_marker(&current).to_string();
            if !trimmed.is_empty() && trimmed != "?" {
                out.extend(split_coordinated_question(&trimmed));
            }
            current.clear();
        }
    }
    out
}

fn run_ask(args: Box<AskArgs>) -> Result<ExitCode, String> {
    let AskArgs {
        options,
        text,
        scope,
        scope_texts,
        wordnet,
        chapter,
        section,
        pages,
        question,
        what_if,
        cache,
        support_profile,
        roster,
        states,
        cert,
    } = *args;

    let question = match question {
        Some(question) => question,
        None if options.overview_mode || options.suggest_mode => String::new(),
        None => return Err("`--ask` requires `--question`".to_string()),
    };
    let wordnet = wordnet.ok_or_else(|| "`--ask` requires `--wordnet`".to_string())?;
    if scope.is_some() || !scope_texts.is_empty() {
        if options.any_mode == options.all_mode {
            return Err("a scope query needs exactly one of `--any` or `--all`".to_string());
        }
        if options.overview_mode || options.suggest_mode {
            return Err("`--overview`/`--suggest` are not scope queries".to_string());
        }
        let quantifier = if options.any_mode {
            query::multidoc::Quantifier::Any
        } else {
            query::multidoc::Quantifier::All
        };
        return run_scope(
            &question,
            scope.as_deref(),
            &scope_texts,
            quantifier,
            &wordnet,
            roster.as_deref(),
            cert.as_deref(),
            cache.as_deref(),
            options.json_mode,
            options.why,
        );
    }
    // The envelope names the document the answer came from; the content is
    // moved into `AskDocument`, so the path is captured first.
    let target = text.clone();
    let AskDocument {
        report,
        graph,
        wordnet,
        roster,
        text,
        document_hash,
        roster_hash,
        ledger_dir,
    } = load_ask_document(
        text.as_deref(),
        roster.as_deref(),
        cache.as_deref(),
        states.as_deref(),
        cert.as_deref(),
        &wordnet,
        options.explain_mode,
    )?;
    if options.overview_mode {
        let text = query::overview(&report, &graph);
        if options.json_mode {
            // The overview is prose: it is the answer's text, in the one
            // envelope, not raw text on a JSON channel.
            let row = plugin_api::Json::Object(vec![
                ("label".to_string(), plugin_api::Json::string("answer")),
                ("detail".to_string(), plugin_api::Json::string(&text)),
            ]);
            let source = basis_for(
                target.as_deref(),
                document_hash,
                std::env::var("RHEO_LIBRARY_ENTRY").ok().as_deref(),
            );
            let mut envelope = rheo_effect::Envelope::rows(target, source, vec![row]);
            envelope.reason_code = "overview".to_string();
            println!("{}", envelope.render());
        } else {
            print!("{text}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    if options.suggest_mode && question.is_empty() {
        let suggestions =
            query::suggest::queries(&report, &graph, &wordnet, &text, options.suggest_limit);
        if options.json_mode {
            // The one envelope: the count is the answer, each suggested
            // question is a witness carrying its own basis. A suggestion is
            // inferred from the document, never observed, and the row says so.
            let answer = plugin_api::Json::Object(vec![
                ("label".to_string(), plugin_api::Json::string("answer")),
                (
                    "detail".to_string(),
                    plugin_api::Json::string(format!(
                        "{} questions the document can answer",
                        suggestions.len()
                    )),
                ),
                (
                    "count".to_string(),
                    plugin_api::Json::number(suggestions.len()),
                ),
                (
                    "suggested_not_observed".to_string(),
                    plugin_api::Json::bool(true),
                ),
                (
                    "document_hash".to_string(),
                    plugin_api::Json::string(format!("{document_hash:016x}")),
                ),
            ]);
            let mut rows = vec![answer];
            for suggestion in suggestions_json(&suggestions) {
                let mut row = vec![
                    ("label".to_string(), plugin_api::Json::string("witness")),
                    (
                        "detail".to_string(),
                        plugin_api::Json::string(
                            suggestion
                                .get("text")
                                .and_then(serde_json::Value::as_str)
                                .unwrap_or_default(),
                        ),
                    ),
                ];
                if let serde_json::Value::Object(fields) = suggestion {
                    for (key, value) in fields {
                        row.push((key, plugin_json(&value)));
                    }
                }
                rows.push(plugin_api::Json::Object(row));
            }
            let target = target
                .clone()
                .unwrap_or_else(|| format!("document:{document_hash:016x}"));
            let source = basis_for(
                Some(target.as_str()),
                document_hash,
                std::env::var("RHEO_LIBRARY_ENTRY").ok().as_deref(),
            );
            let mut envelope = rheo_effect::Envelope::rows(Some(target), source, rows);
            envelope.reason_code = "suggested".to_string();
            println!("{}", envelope.render());
        } else {
            print_suggestions("suggestions (suggested, not observed):", &suggestions);
        }
        return Ok(ExitCode::SUCCESS);
    }
    let scope = match resolve_scope(&report, chapter, section, pages) {
        Ok(scope) => scope,
        Err(message) => {
            if options.json_mode {
                println!(
                    "{}",
                    serde_json::json!({
                        "question": question,
                        "status": "refused",
                        "reason": message,
                        "rows": [],
                    })
                );
            } else {
                println!("refused: {message}");
            }
            return Ok(ExitCode::from(1));
        }
    };
    if let Some(assumption) = &what_if {
        if assumption == "auto" {
            match query::what_if_prompt(&question, &report, &graph, &wordnet, scope.clone(), &text)
            {
                Ok(Some(report)) => {
                    print_what_if(&report, options.json_mode, document_hash);
                    return Ok(if report.after.status == "answer" {
                        ExitCode::SUCCESS
                    } else {
                        ExitCode::from(1)
                    });
                }
                Ok(None) => {
                    return Err(
                        "`--what-if auto` found no counterfactual in the prompt".to_string()
                    );
                }
                Err(message) => {
                    if options.json_mode {
                        let mut envelope =
                            rheo_effect::Envelope::rows(None, rheo_effect::Basis::None, Vec::new());
                        envelope = envelope.with_status(rheo_effect::Status::Unknown);
                        envelope.reason_code = "no_attested_answer".to_string();
                        envelope.reason = message;
                        envelope.next = vec!["rephrase the question or add a source".to_string()];
                        println!("{}", envelope.render());
                    } else {
                        println!("unknown: {message}");
                    }
                    return Ok(ExitCode::from(1));
                }
            }
        }
        let report = query::what_if_with_text(
            &question,
            &report,
            &graph,
            &wordnet,
            scope.clone(),
            &text,
            assumption,
        )?;
        print_what_if(&report, options.json_mode, document_hash);
        return Ok(if report.after.status == "answer" {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }
    match query::what_if_prompt(&question, &report, &graph, &wordnet, scope.clone(), &text) {
        Ok(Some(report)) => {
            print_what_if(&report, options.json_mode, document_hash);
            return Ok(if report.after.status == "answer" {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            });
        }
        Ok(None) => {}
        Err(message) => {
            if options.json_mode {
                let mut envelope =
                    rheo_effect::Envelope::rows(None, rheo_effect::Basis::None, Vec::new());
                envelope = envelope.with_status(rheo_effect::Status::Unknown);
                envelope.reason_code = "no_attested_answer".to_string();
                envelope.reason = message;
                envelope.next = vec!["rephrase the question or add a source".to_string()];
                println!("{}", envelope.render());
            } else {
                println!("unknown: {message}");
            }
            return Ok(ExitCode::from(1));
        }
    }
    let registry = crate::plugin::default_registry();
    let context = query::ReaderContext {
        index: &report,
        graph: &graph,
        wordnet: &wordnet,
        registry: &registry,
        roster: roster.as_ref(),
    };
    // A multi-question prompt answers each interrogative in turn (text
    // mode): the reader's own last-interrogative focus would otherwise
    // silently drop every question but the last.
    let sub_questions = split_interrogatives(&question);
    if sub_questions.len() > 1 && !options.json_mode {
        let mut code = ExitCode::SUCCESS;
        let mut prev_subject: Option<String> = None;
        for raw_sub in &sub_questions {
            let sub = match prev_subject.as_deref() {
                Some(subject) => query::resolve_adjacent_pronoun(raw_sub, subject),
                None => raw_sub.clone(),
            };
            if let Some(subject) = query::extract_single_proper_subject(&sub) {
                prev_subject = Some(subject);
            }
            match query::reply_with_plugins(&sub, &context, scope.clone(), Some(&text)) {
                Ok(mut reply) => {
                    if let Some(profile) = support_profile.clone() {
                        reply = reply.with_support_profile(profile);
                    }
                    reply.retry_support();
                    if reply.verdict.status() != "answer" {
                        code = ExitCode::from(1);
                        println!("question: {sub}");
                    }
                    println!("{}", reply);
                }
                Err(message) => {
                    code = ExitCode::from(1);
                    println!("unknown: {message}");
                }
            }
            println!();
        }
        return Ok(code);
    }
    let mut reply = match query::reply_with_plugins(&question, &context, scope.clone(), Some(&text))
    {
        Ok(reply) => reply,
        Err(message) => query::Reply::refused(&question, message).hint(query::hints(&graph)),
    };
    if let Some(profile) = support_profile.clone() {
        reply = reply.with_support_profile(profile);
    }
    reply.retry_support();
    if options.why {
        let rows = reply.rows();
        eprintln!(
            "why: outcome={}; status={}; reason_code={}; rows={}; scope={}",
            reply.outcome().label(),
            reply.verdict.status(),
            reply.reason_code(),
            rows.len(),
            reply
                .scope
                .as_ref()
                .map(|scope| scope.label.as_str())
                .unwrap_or("whole document")
        );
        if let Some(row) = rows.first() {
            eprintln!(
                "why: first p{} support={}",
                row.page,
                row.support.status.label()
            );
        }
    }
    let answer = reply.to_string();
    // Only answers are cached: a refusal is cheap to recompute and would
    // go stale the moment the grammar or the hint changes.
    if options.explain_mode {
        eprintln!("explain: {}", report.summary());
        eprintln!("explain: {}", graph.summary());
        eprintln!("explain: ledger={}", ledger_dir.display());
        eprintln!("explain: plan/proof is in the answer");
    }
    if options.json_mode {
        // A4: the answer is the first row and its witnesses follow. A witness
        // is a row too, so an agent never parses `detail` to find a page. The
        // question is the request: it names the target, never a body field.
        let witnesses = reply
            .rows()
            .into_iter()
            .map(|row| {
                let mut pairs = vec![
                    ("label".to_string(), plugin_api::Json::string("witness")),
                    ("detail".to_string(), plugin_api::Json::string(&row.quote)),
                    ("page".to_string(), plugin_api::Json::number(row.page)),
                ];
                if let Some(id) = row.id {
                    pairs.push(("id".to_string(), plugin_api::Json::string(id)));
                }
                if let Some(proof) = row.proof {
                    pairs.push(("proof".to_string(), plugin_api::Json::string(proof)));
                }
                pairs.push((
                    "support".to_string(),
                    plugin_api::Json::object(vec![
                        (
                            "status",
                            plugin_api::Json::string(row.support.status.label()),
                        ),
                        ("detail", plugin_api::Json::string(row.support.detail)),
                    ]),
                ));
                plugin_api::Json::Object(pairs)
            })
            .collect::<Vec<_>>();
        let mut fields = serde_json::Map::new();
        fields.insert(
            "outcome".to_string(),
            serde_json::json!(reply.outcome().label()),
        );
        if let Some(count) = reply.verdict.count() {
            fields.insert("count".to_string(), serde_json::json!(count));
        }
        fields.insert(
            "scope".to_string(),
            serde_json::json!(reply.scope.as_ref().map(|scope| {
                serde_json::json!({
                    "start": scope.start,
                    "end": scope.end,
                    "label": scope.label,
                })
            })),
        );
        fields.insert("retries".to_string(), serde_json::json!(reply.retries));
        fields.insert("notes".to_string(), serde_json::json!(reply.notes));
        fields.insert("hint".to_string(), serde_json::json!(reply.hint));
        let composition = reply.composition();
        if let Err(error) = composition.validate() {
            return Err(format!("reader composition: {error}"));
        }
        fields.insert("composition".to_string(), composition.to_json());
        fields.insert(
            "document_hash".to_string(),
            serde_json::json!(format!("{:016x}", document_hash)),
        );
        fields.insert("roster".to_string(), serde_json::json!(roster_hash != 0));
        if let Some(opt) = reply.optimized() {
            let values: serde_json::Map<String, serde_json::Value> = opt
                .values
                .iter()
                .map(|(name, value, _)| (name.clone(), serde_json::json!(value)))
                .collect();
            fields.insert(
                "optimization".to_string(),
                serde_json::json!({
                    "sense": opt.sense,
                    "objective_label": opt.objective_label,
                    "objective_unit": opt.objective_unit,
                    "objective": opt.objective,
                    "values": values,
                    "integer": opt.integer,
                    "robust": opt.robust,
                    "tolerance": opt.tolerance,
                    "conversions": opt.conversions,
                    "certificate": opt.certificate,
                }),
            );
        }
        if let Some((value, unit, page, sentence)) = reply.measured() {
            fields.insert(
                "measurement".to_string(),
                serde_json::json!({
                    "value": value,
                    "unit": unit,
                    "page": page,
                    "sentence": sentence,
                }),
            );
        }
        if let Some((expression, exact, proof)) = reply.calculated() {
            fields.insert(
                "calculation".to_string(),
                serde_json::json!({
                    "expression": expression,
                    "exact": exact,
                    "proof": proof,
                }),
            );
        }
        if let Some(value) = reply.value() {
            fields.insert(
                "value".to_string(),
                serde_json::json!({
                    "expression": value.expression,
                    "num": value.fraction.num(),
                    "den": value.fraction.den(),
                }),
            );
        }
        if let Some((left, right, shared, same)) = reply.comparison() {
            fields.insert(
                "comparison".to_string(),
                serde_json::json!({
                    "left": {"start": left.start, "end": left.end, "label": left.label},
                    "right": {"start": right.start, "end": right.end, "label": right.label},
                    "shared": shared,
                    "same": same,
                }),
            );
        }
        if let Some((compare, limit, attested)) = reply.threshold() {
            fields.insert(
                "threshold".to_string(),
                serde_json::json!({
                    "compare": compare.to_string(),
                    "limit": limit,
                    "holds": compare.holds(attested, limit),
                }),
            );
        }
        if options.suggest_mode {
            let suggestions = query::suggest::for_reply(
                &question,
                &reply,
                &report,
                &graph,
                &wordnet,
                &text,
                options.suggest_limit,
            );
            fields.insert(
                "suggestions".to_string(),
                serde_json::json!(suggestions_json(&suggestions)),
            );
        }
        if !reply.contradictions().is_empty() {
            // The document asserts and denies the asked claim. The answer is
            // still the document's answer, but a machine client must see the
            // contradiction without parsing the note text.
            fields.insert(
                "contradictions".to_string(),
                serde_json::json!(reply.contradictions()),
            );
        }
        let mut answer_row = vec![
            ("label".to_string(), plugin_api::Json::string("answer")),
            ("detail".to_string(), plugin_api::Json::string(&answer)),
        ];
        answer_row.extend(
            fields
                .into_iter()
                .map(|(key, value)| (key, plugin_json(&value))),
        );
        let mut rows = vec![plugin_api::Json::Object(answer_row)];
        rows.extend(witnesses);
        let target = target.unwrap_or_else(|| format!("document:{document_hash:016x}"));
        let source = basis_for(
            Some(target.as_str()),
            document_hash,
            std::env::var("RHEO_LIBRARY_ENTRY").ok().as_deref(),
        );
        let status = match reply.outcome() {
            query::Outcome::Answered => rheo_effect::Status::Ok,
            query::Outcome::Unknown => rheo_effect::Status::Unknown,
            query::Outcome::Refused => rheo_effect::Status::Refused,
        };
        // A refusal is named by `reason`, not carried as a body: the envelope
        // contract is a refusal with an empty body, so the same text is not
        // stated twice.
        if status == rheo_effect::Status::Refused {
            rows.clear();
        }
        let mut envelope = rheo_effect::Envelope::rows(Some(target), source, rows);
        envelope = envelope.with_status(status);
        envelope.reason_code = if reply.contradicted() {
            "contradiction".to_string()
        } else {
            reply.reason_code().to_string()
        };
        envelope.reason = reply.reason().unwrap_or_default().to_string();
        if status != rheo_effect::Status::Ok {
            envelope.next = vec!["rephrase the question or add a source".to_string()];
        }
        println!("{}", envelope.render());
    } else {
        print!("{answer}");
        if options.suggest_mode {
            let suggestions = query::suggest::for_reply(
                &question,
                &reply,
                &report,
                &graph,
                &wordnet,
                &text,
                options.suggest_limit,
            );
            if !suggestions.is_empty() {
                print_suggestions("suggestions (suggested, not observed):", &suggestions);
            }
        }
    }
    Ok(ExitCode::from(if reply.contradicted() {
        2
    } else {
        reply.outcome().exit_code()
    }))
}

fn run_reader(
    text: String,
    gold: String,
    wordnet: String,
    verbnet: String,
) -> Result<ExitCode, String> {
    let gold = load_gold(Path::new(&gold))?;
    let wordnet = WordNet::load(Path::new(&wordnet))?;
    let verbnet = VerbNet::load(Path::new(&verbnet))?;
    let reader = Reader::new(wordnet, verbnet);
    let report = reader.read(&text);
    let metrics = evaluate(&report.candidates, &gold);
    println!(
        "hiley reader: pages={} sentences={} gold={} candidates={} recall={}/{} \
         candidate_matches={} candidate_precision={:.4} admitted_candidates={} \
         admitted_claims={} admission_precision={:.4} spans={}/{} span_coverage={:.4}",
        report.stats.pages,
        report.stats.sentences,
        metrics.gold,
        metrics.candidates,
        metrics.recall,
        metrics.gold,
        metrics.candidate_matches,
        metrics.candidate_precision,
        metrics.admitted_candidates,
        metrics.admitted,
        metrics.admission_precision,
        metrics.spans,
        metrics.admitted_candidates,
        metrics.span_coverage
    );
    println!(
        "wordnet: lemmas={} noun_synsets={} verb_synsets={} cues={}",
        reader.wordnet().lemma_count,
        reader.wordnet().noun_synsets,
        reader.wordnet().verb_synsets,
        report.stats.wordnet_cues
    );
    println!(
        "verbnet: classes={} verbs={} cues={}",
        reader.verbnet().classes.len(),
        reader.verbnet().verbs,
        report.stats.verbnet_cues
    );
    println!(
        "sources: pattern={} wordnet={} verbnet={}",
        report.stats.pattern_candidates,
        report.stats.wordnet_candidates,
        report.stats.verbnet_candidates
    );
    if metrics.recall == metrics.gold
        && metrics.admission_precision == 1.0
        && metrics.span_coverage == 1.0
    {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

fn resolve_default_wordnet(explicit: Option<String>) -> Result<PathBuf, String> {
    if let Some(path) = explicit {
        return Ok(PathBuf::from(path));
    }
    if let Ok(lex) = std::env::var("RHEO_LEXICONS") {
        let candidate = PathBuf::from(lex).join("wordnet-3.1/dict");
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }
    let cwd = PathBuf::from("training/lexicons/wordnet-3.1/dict");
    if cwd.is_dir() {
        return Ok(cwd);
    }
    Err("missing `--wordnet` (and `training/lexicons/wordnet-3.1/dict` not found)".to_string())
}

fn run_prose_rename(
    text_path: String,
    substitutions: Vec<String>,
    wordnet: Option<String>,
    roster: Option<String>,
    json: bool,
) -> Result<ExitCode, String> {
    let mut pairs = Vec::with_capacity(substitutions.len());
    for spec in &substitutions {
        let Some((old, new)) = spec.split_once('=') else {
            return Err(format!("refused: `{spec}` is not OLD=NEW"));
        };
        pairs.push((old.to_string(), new.to_string()));
    }
    let text =
        std::fs::read_to_string(&text_path).map_err(|error| format!("{text_path}: {error}"))?;
    let wordnet_dir = resolve_default_wordnet(wordnet)?;
    let wordnet =
        WordNet::load_cached(&wordnet_dir, Some(&crate::wordnet::shared_cache_dir()))?;
    let roster = match roster {
        Some(path) => Some(index::Roster::load(Path::new(&path))?),
        None => None,
    };
    let report = ops::prose_rename(&text, &pairs, &wordnet, roster.as_ref())?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report.to_json(&text_path)).map_err(|e| e.to_string())?
        );
    } else {
        print!("{}", report.format_text(&text_path));
    }
    Ok(if report.sound {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

#[allow(clippy::too_many_arguments)]
fn run_pack(
    text_path: Option<String>,
    scope_texts: Vec<String>,
    wordnet: Option<String>,
    declares: Vec<String>,
    json: bool,
) -> Result<ExitCode, String> {
    let mut entries = Vec::new();
    if let Some(text_path) = text_path.as_deref() {
        let text =
            std::fs::read_to_string(text_path).map_err(|error| format!("{text_path}: {error}"))?;
        entries.push(crate::query::prose::ScopeEntry {
            key: format!("{:016x}", rheo_effect::document_hash(&text)),
            label: text_path.to_string(),
            text,
        });
    }
    for scope_text in &scope_texts {
        let text = std::fs::read_to_string(scope_text)
            .map_err(|error| format!("{scope_text}: {error}"))?;
        entries.push(crate::query::prose::ScopeEntry {
            key: format!("{:016x}", rheo_effect::document_hash(&text)),
            label: scope_text.clone(),
            text,
        });
    }
    if entries.is_empty() {
        return Err("`--pack` requires `--text` or `--scope-text`".to_string());
    }
    let mut declared = Vec::new();
    for raw in declares {
        let parts: Vec<&str> = raw.split('|').collect();
        if parts.len() != 5 {
            return Err(format!(
                "`--declare` must be subject|predicate|polarity|modality|turn, got `{raw}`"
            ));
        }
        let polarity = parts[2].trim();
        if !matches!(polarity, "positive" | "negative") {
            return Err(format!(
                "`--declare` polarity must be positive or negative: `{raw}`"
            ));
        }
        let turn = parts[4]
            .trim()
            .parse::<usize>()
            .map_err(|_| format!("`--declare` turn is not a number: `{raw}`"))?;
        declared.push(crate::query::prose::DeclaredInput {
            subject: parts[0].trim().to_string(),
            predicate: parts[1].trim().to_string(),
            polarity: polarity.to_string(),
            modality: parts[3].trim().to_string(),
            condition: None,
            turn,
        });
    }
    let wordnet = match wordnet {
        Some(dir) => Some(WordNet::load_cached(
            Path::new(&dir),
            Some(&crate::wordnet::shared_cache_dir()),
        )?),
        None => None,
    };
    let is_verb: Box<dyn Fn(&str) -> bool> = match &wordnet {
        Some(wordnet) => {
            let verbs = wordnet.verb_forms();
            Box::new(move |word| verbs.contains(word))
        }
        None => Box::new(|word| matches!(word, "is" | "are" | "was" | "were")),
    };
    let pack = crate::query::prose::claim_pack_scope(&entries, is_verb.as_ref(), &declared);
    let pairs = pack.declared_contradictions();
    if json {
        let rows: Vec<serde_json::Value> = pairs
            .iter()
            .map(|pair| {
                serde_json::json!({
                    "observed": pair.observed.claim,
                    "declared": pair.declared.claim,
                    "turn": pair.declared.turn,
                    "receipt": pair.receipt(),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "scopes": entries.len(),
                "signed": pack.signed_claims(),
                "declared": declared.len(),
                "contradictions": rows,
            }))
            .map_err(|error| error.to_string())?
        );
    } else {
        for pair in &pairs {
            println!("{}", pair.receipt());
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[allow(clippy::too_many_arguments)]
fn run_compact(
    text_path: String,
    chapter: Option<usize>,
    pages: Option<(usize, usize)>,
    wordnet: Option<String>,
    roster: Option<String>,
    cache: Option<String>,
    condense: bool,
    core: bool,
    span_cut: bool,
    json: bool,
) -> Result<ExitCode, String> {
    let text =
        std::fs::read_to_string(&text_path).map_err(|error| format!("{text_path}: {error}"))?;
    let wordnet_dir = resolve_default_wordnet(wordnet)?;
    let wordnet =
        WordNet::load_cached(&wordnet_dir, Some(&crate::wordnet::shared_cache_dir()))?;
    let roster = match roster {
        Some(path) => Some(index::Roster::load(Path::new(&path))?),
        None => None,
    };
    let roster_hash = crate::knowledge::roster_digest(roster.as_ref());
    // A sidecar caches the reasoning, not the render. A chapter/page slice has
    // its own graph, so it rebuilds; a full document can reuse the body.
    let cache_dir = cache.map(std::path::PathBuf::from);
    let document_hash = index::document_hash(&text);
    let lexicon = crate::wordnet::lexicon_digest(&wordnet_dir);
    let key = crate::knowledge::KnowledgeKey::new(
        document_hash,
        crate::knowledge::roster_digest(roster.as_ref()),
        lexicon,
        READER_VERSION,
    );
    let slice = chapter.is_some() || pages.is_some();
    let ledger_dir = cache_dir.as_ref().map(|dir| {
        dir.join(format!(
            "ledger-{document_hash:016x}-{roster_hash:016x}-l{lexicon:016x}-v{READER_VERSION}"
        ))
    });
    // The graph is the expensive sidecar (4.4 s). The index is cheap and its
    // TSV form is a query view, so it is always rebuilt: a compact render needs
    // the in-memory index, and a lossy round trip is not a cache.
    let (cached_graph, graph_state) = match (&ledger_dir, slice) {
        (Some(dir), false) => match graph::GraphReport::load(dir) {
            Ok(graph) if graph.document_hash == document_hash => (Some(graph), Some("cached")),
            Ok(_) => (None, Some("rebuild (document hash changed)")),
            Err(error) => {
                eprintln!("ledger: rebuild ({error})");
                (None, Some("rebuild"))
            }
        },
        _ => (None, None),
    };
    let options = ops::CompactOptions {
        span_cut,
        chapter,
        pages,
        condense,
        core,
    };
    let (knowledge, cached) = match &cache_dir {
        Some(dir) if !slice => match crate::knowledge::load(&key.path(dir), &key) {
            crate::knowledge::Loaded::Hit(knowledge) => (Some(knowledge), true),
            crate::knowledge::Loaded::Missing => (None, false),
            crate::knowledge::Loaded::Invalid(error) => return Err(error),
        },
        _ => (None, false),
    };
    let report = if slice {
        // A slice has its own graph; the compact builds the full index and the
        // slice graph, so there is no full graph to load or write.
        ops::compact_prose_with_knowledge(
            &text,
            &wordnet,
            roster.as_ref(),
            options,
            None,
            knowledge.as_ref(),
        )?
    } else {
        eprintln!(
            "indexing document ({} pages)…",
            text.matches("=== page").count()
        );
        let index = index::build_filtered(&text, roster.as_ref(), Some(&wordnet));
        let graph = match cached_graph {
            Some(graph) => graph,
            None => {
                eprintln!("building claim graph…");
                let graph = graph::build(&text, &index, &wordnet);
                if let Some(dir) = &ledger_dir {
                    graph.write(dir)?;
                }
                graph
            }
        };
        ops::compact_prose_with_read(
            &text,
            &wordnet,
            roster.as_ref(),
            options,
            None,
            ops::CachedRead {
                index: &index,
                graph: &graph,
                knowledge: knowledge.as_ref(),
            },
        )?
    };
    if let Some(dir) = &cache_dir
        && !slice
        && !cached
    {
        let body = crate::ops::DerivedKnowledge {
            entailments: report.entailments.clone(),
            closure: report.closure.clone(),
            weed: report.weed_findings.clone(),
        };
        crate::knowledge::save(&key.path(dir), &key, &body)?;
    }
    if let Some(state) = graph_state {
        eprintln!("ledger: {state}");
    }
    if cache_dir.is_some() && !slice {
        eprintln!("knowledge: {}", if cached { "cached" } else { "rebuilt" });
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report.to_json(&text_path)).map_err(|e| e.to_string())?
        );
    } else {
        print!("{}", report.format_text(&text_path));
    }
    Ok(if report.invariance.sound {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn run_modality_check(
    spec: Option<String>,
    map: Option<String>,
    root: Option<String>,
    json: bool,
) -> Result<ExitCode, String> {
    let spec_path = PathBuf::from(spec.unwrap_or_else(|| "docs/whitepaper.md".to_string()));
    let root_path = PathBuf::from(root.unwrap_or_else(|| ".".to_string()));
    let mapping = match map {
        Some(path) => ops::load_modality_map(Path::new(&path))?,
        None => ops::default_modality_map(),
    };
    let report = ops::check_modality(&spec_path, &mapping, &root_path)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report.to_json()).map_err(|e| e.to_string())?
        );
    } else {
        print!("{}", report.format_text());
    }
    Ok(if report.violations.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn run_policy_check(
    policy: Option<String>,
    manifest: Option<String>,
    root: Option<String>,
    structural: bool,
    public_tested: bool,
    json: bool,
) -> Result<ExitCode, String> {
    let policy_path = PathBuf::from(policy.unwrap_or_else(|| "AGENTS.md".to_string()));
    if structural || public_tested {
        let root = PathBuf::from(root.unwrap_or_else(|| ".".to_string()));
        let report = ops::check_structural(&policy_path, &root, public_tested)?;
        if json {
            println!(
                "{}",
                serde_json::to_string_pretty(&report.to_json()).map_err(|e| e.to_string())?
            );
        } else {
            print!("{}", report.format_text());
        }
        return Ok(if report.violations() == 0 && report.refused.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        });
    }
    let manifest_path = PathBuf::from(manifest.unwrap_or_else(|| "Cargo.toml".to_string()));
    let report = ops::check_policy(&policy_path, &manifest_path)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report.to_json()).map_err(|e| e.to_string())?
        );
    } else {
        print!("{}", report.format_text());
    }
    Ok(if report.violations.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    match parse_args(&args)?.into_command()? {
        Command::Region {
            layout,
            question,
            source,
        } => {
            let path = layout;
            let text =
                std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
            let source = source.unwrap_or_else(|| path.clone());
            if let Some(view) = crate::layout::region_view(&text, &question, &source) {
                println!("{view}");
                return Ok(ExitCode::SUCCESS);
            }
            println!("unknown: no region named in the question");
            Ok(ExitCode::from(1))
        }
        Command::Term {
            layout,
            question,
            source,
        } => {
            let path = layout;
            let text =
                std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
            let source = source.unwrap_or_else(|| path.clone());
            if let Some(view) = crate::layout::term_view(&text, &question, &source) {
                println!("{view}");
                return Ok(ExitCode::SUCCESS);
            }
            println!("unknown: no occurrence in the layout");
            Ok(ExitCode::from(1))
        }
        Command::CheckCert {
            cert,
            text,
            wordnet,
            roster,
        } => check_certificate(cert, text, wordnet, roster),
        Command::Index {
            text,
            out,
            roster,
            wordnet,
        } => {
            let text =
                std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
            let roster = match roster {
                Some(path) => Some(index::Roster::load(Path::new(&path))?),
                None => None,
            };
            let wordnet = match wordnet {
                Some(path) => Some(WordNet::load(Path::new(&path))?),
                None => None,
            };
            let report = index::build_filtered(&text, roster.as_ref(), wordnet.as_ref());
            report.write(Path::new(&out))?;
            println!("{} out={out}", report.summary());
            Ok(ExitCode::SUCCESS)
        }
        Command::Graph {
            text,
            out,
            wordnet,
            roster,
        } => {
            let text =
                std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
            let roster = match roster {
                Some(path) => Some(index::Roster::load(Path::new(&path))?),
                None => None,
            };
            let wordnet = WordNet::load(Path::new(&wordnet))?;
            eprintln!(
                "indexing document ({} pages)…",
                text.matches("=== page").count()
            );
            let report = index::build_filtered(&text, roster.as_ref(), Some(&wordnet));
            report.write(Path::new(&out))?;
            eprintln!("building claim graph…");
            let graph = graph::build(&text, &report, &wordnet);
            graph.write(Path::new(&out))?;
            println!("{} out={out}", report.summary());
            println!("{}", graph.summary());
            Ok(ExitCode::SUCCESS)
        }
        Command::CheckScope { cert, scope, json } => check_scope_cert(cert, scope, json),
        Command::Review {
            text,
            roster,
            out,
            wordnet,
            verbs_file,
            decisions,
            scenes,
        } => write_review(text, roster, out, wordnet, verbs_file, decisions, scenes),
        Command::Patterns {
            text,
            verbs_file,
            out,
        } => write_patterns(text, verbs_file, out),
        Command::Rename {
            text,
            substitutions,
            wordnet,
            roster,
            json,
        } => run_prose_rename(text, substitutions, wordnet, roster, json),
        Command::Pack {
            text,
            scope_texts,
            wordnet,
            declares,
            json,
        } => run_pack(text, scope_texts, wordnet, declares, json),
        Command::Compact {
            text,
            chapter,
            pages,
            wordnet,
            roster,
            cache,
            condense,
            core,
            span_cut,
            json,
        } => run_compact(
            text, chapter, pages, wordnet, roster, cache, condense, core, span_cut, json,
        ),
        Command::ModalityCheck {
            spec,
            map,
            root,
            json,
        } => run_modality_check(spec, map, root, json),
        Command::PolicyCheck {
            policy,
            manifest,
            root,
            structural,
            public_tested,
            json,
        } => run_policy_check(policy, manifest, root, structural, public_tested, json),
        Command::Seeds {
            seeds,
            out,
            wordnet,
            verbnet,
        } => write_cues(seeds, out, wordnet, verbnet),
        Command::Branch(args) => run_branch(args),
        Command::Ask(args) => run_ask(args),
        Command::Reader {
            text,
            gold,
            wordnet,
            verbnet,
        } => run_reader(text, gold, wordnet, verbnet),
    }
}

fn load_scenes(path: &Path) -> Result<std::collections::BTreeMap<usize, (String, usize)>, String> {
    let input =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut out = std::collections::BTreeMap::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!(
                "{}:{}: expected scene, order, start, end",
                path.display(),
                index + 1
            ));
        }
        let order: usize = fields[1]
            .parse()
            .map_err(|_| format!("{}:{}: invalid order", path.display(), index + 1))?;
        let start: usize = fields[2]
            .parse()
            .map_err(|_| format!("{}:{}: invalid start", path.display(), index + 1))?;
        let end: usize = fields[3]
            .parse()
            .map_err(|_| format!("{}:{}: invalid end", path.display(), index + 1))?;
        for page in start..=end {
            out.insert(page, (fields[0].to_string(), order));
        }
    }
    Ok(out)
}

fn parse_pages_option(value: &str) -> Result<(usize, usize), String> {
    let (start, end) = match value.split_once('-') {
        Some((start, end)) => (start.trim(), end.trim()),
        None => (value.trim(), value.trim()),
    };
    let start: usize = start
        .parse()
        .map_err(|_| format!("`--pages {value}`: not a page"))?;
    let end: usize = end
        .parse()
        .map_err(|_| format!("`--pages {value}`: not a page"))?;
    if start == 0 || end < start {
        return Err(format!(
            "`--pages {value}`: expected A-B with A >= 1 and B >= A"
        ));
    }
    Ok((start, end))
}

/// `--chapter N` resolves through detected structure; no structure, no guess.
fn resolve_scope(
    index: &index::IndexReport,
    chapter: Option<usize>,
    section: Option<String>,
    pages: Option<(usize, usize)>,
) -> Result<Option<query::Scope>, String> {
    let mut resolved = Vec::new();
    if let Some((start, end)) = pages {
        resolved.push((start, end, format!("pages {start}-{end}")));
    }
    if let Some(number) = chapter {
        resolved.push(scope::resolve(
            &scope::Cue::Chapter(number.to_string()),
            &index.structure,
        )?);
    }
    if let Some(number) = &section {
        resolved.push(scope::resolve(
            &scope::Cue::Section(number.clone()),
            &index.structure,
        )?);
    }
    if resolved.is_empty() {
        return Ok(None);
    }
    let (start, end, label) = scope::intersect(&resolved)?;
    Ok(Some(query::Scope { start, end, label }))
}

type ScopeBuilt = (String, String, index::IndexReport, graph::GraphReport, bool);

fn build_scope_documents(
    paths: Vec<PathBuf>,
    roster: Option<&index::Roster>,
    wordnet: &WordNet,
    roster_hash: u64,
    cache_dir: &Path,
) -> Result<Vec<ScopeBuilt>, String> {
    let mut bytes = 0u64;
    for path in &paths {
        bytes += std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    }
    query::multidoc::check_scope_bounds(paths.len(), bytes)?;
    // Ledger loads are independent per document; parallelize over paths
    // and keep the result in path order (the fold's determinism depends
    // on it, not on completion order).
    let load_one = |path: &Path| -> (
        String,
        String,
        index::IndexReport,
        graph::GraphReport,
        bool,
        bool,
    ) {
        let text = std::fs::read_to_string(path).ok();
        let indexed = text.is_some();
        let text = text.unwrap_or_default();
        let (index, graph, hit) = if indexed {
            scope_ledger(&text, roster, wordnet, cache_dir, roster_hash)
        } else {
            let index = index::build("", roster);
            let graph = graph::build("", &index, wordnet);
            (index, graph, false)
        };
        (path.display().to_string(), text, index, graph, indexed, hit)
    };
    let threads = rheo_effect::max_threads();
    let mut loaded: Vec<(
        String,
        String,
        index::IndexReport,
        graph::GraphReport,
        bool,
        bool,
    )> = Vec::with_capacity(paths.len());
    if threads <= 1 || paths.len() < 8 {
        for path in &paths {
            loaded.push(load_one(path));
        }
    } else {
        let chunk = paths.len().div_ceil(threads);
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for piece in paths.chunks(chunk) {
                let load_one = &load_one;
                handles
                    .push(scope.spawn(move || {
                        piece.iter().map(|path| load_one(path)).collect::<Vec<_>>()
                    }));
            }
            for handle in handles {
                loaded.extend(handle.join().expect("scope ledger worker"));
            }
        });
    }
    let mut built = Vec::new();
    let mut hits = 0usize;
    let mut misses = 0usize;
    for (id, text, index, graph, indexed, hit) in loaded {
        if hit {
            hits += 1;
        } else {
            misses += 1;
        }
        built.push((id, text, index, graph, indexed));
    }
    eprintln!(
        "scope: {} documents (cache {hits} hits, {misses} misses)",
        built.len()
    );
    Ok(built)
}

fn scope_ledger(
    text: &str,
    roster: Option<&index::Roster>,
    wordnet: &WordNet,
    cache_dir: &Path,
    roster_hash: u64,
) -> (index::IndexReport, graph::GraphReport, bool) {
    let document_hash = index::document_hash(text);
    let ledger_dir = cache_dir.join(format!(
        "scope-ledger-{document_hash:016x}-{roster_hash:016x}-v{READER_VERSION}"
    ));
    match (
        index::IndexReport::load(&ledger_dir),
        graph::GraphReport::load(&ledger_dir),
    ) {
        (Ok(index), Ok(graph))
            if index.document_hash == document_hash && graph.document_hash == document_hash =>
        {
            (index, graph, true)
        }
        _ => {
            let index = index::build_filtered(text, roster, Some(wordnet));
            let graph = graph::build(text, &index, wordnet);
            let _ = index.write(&ledger_dir);
            let _ = graph.write(&ledger_dir);
            (index, graph, false)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_scope(
    question: &str,
    scope: Option<&str>,
    scope_texts: &[String],
    quantifier: query::multidoc::Quantifier,
    wordnet: &str,
    roster: Option<&str>,
    cert: Option<&str>,
    cache: Option<&str>,
    json_mode: bool,
    why: bool,
) -> Result<ExitCode, String> {
    let cache_dir = cache
        .map(PathBuf::from)
        .unwrap_or_else(crate::knowledge::default_cache_dir);
    let wordnet = WordNet::load_ask(Path::new(wordnet), Some(&cache_dir))?;
    let roster = match roster {
        Some(path) => Some(index::Roster::load(Path::new(path))?),
        None => None,
    };
    let roster_hash = crate::knowledge::roster_digest(roster.as_ref());
    let registry = crate::plugin::default_registry();
    if let Some(reply) = registry.resolve_pre(&crate::plugin::PreContext {
        question,
        document: None,
    }) {
        let text = reply.to_string();
        let text = text.trim();
        if json_mode {
            let row = plugin_api::Json::Object(vec![
                ("label".to_string(), plugin_api::Json::string("answer")),
                ("detail".to_string(), plugin_api::Json::string(text)),
                ("question".to_string(), plugin_api::Json::string(question)),
            ]);
            let mut envelope =
                rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, vec![row]);
            envelope.reason_code = "answered".to_string();
            println!("{}", envelope.render());
        } else {
            println!("{text}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let normalized = registry.normalize(question);
    let question = normalized.as_str();
    let mut paths: Vec<PathBuf> = scope_texts.iter().map(PathBuf::from).collect();
    let label = if let Some(scope) = scope {
        paths.extend(resolve_scope_paths(scope)?);
        scope.to_string()
    } else {
        "explicit list".to_string()
    };
    paths.sort();
    paths.dedup();

    let built = build_scope_documents(paths, roster.as_ref(), &wordnet, roster_hash, &cache_dir)?;
    let docs: Vec<query::multidoc::ScopedDocument<'_>> = built
        .iter()
        .map(
            |(id, text, index, graph, indexed)| query::multidoc::ScopedDocument {
                id: id.clone(),
                text,
                index,
                graph,
                indexed: *indexed,
            },
        )
        .collect();
    let reply = query::multidoc::ask_scope(question, &docs, quantifier, &label, &wordnet);
    if let Some(path) = cert {
        let certificate = reply.certificate(&label);
        std::fs::write(
            path,
            serde_json::to_string_pretty(&certificate).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{path}: {error}"))?;
        eprintln!("scope certificate: {path}");
    }
    if why {
        let (indexed, total) = reply.coverage();
        match reply.witnesses().first() {
            Some(first) => eprintln!(
                "why: outcome={}; kind={}; first={} p{} [{}]; order=definition>passage>mention>measurement>witness; coverage {indexed}/{total}",
                reply.outcome().label(),
                first.kind,
                first.document,
                first.page,
                first.tier.label()
            ),
            None => eprintln!(
                "why: outcome={}; no witness; coverage {indexed}/{total}",
                reply.outcome().label()
            ),
        }
    }
    if json_mode {
        print_scope_envelope(&reply, &label);
    } else {
        println!("{reply}");
    }
    Ok(ExitCode::from(reply.outcome().exit_code()))
}

#[allow(clippy::too_many_arguments)]
/// A scope answer in the one envelope: the reply is the answer, each member
/// document is a witness of the coverage. A refusal is an empty body (0179).
fn print_scope_envelope(reply: &query::multidoc::ScopeReply, label: &str) {
    let value = reply.json();
    let mut answer = vec![
        ("label".to_string(), plugin_api::Json::string("answer")),
        (
            "detail".to_string(),
            plugin_api::Json::string(reply.to_string()),
        ),
    ];
    if let serde_json::Value::Object(fields) = &value {
        for (key, field) in fields {
            answer.push((key.clone(), plugin_json(field)));
        }
    }
    let mut rows = vec![plugin_api::Json::Object(answer)];
    if let Some(serde_json::Value::Array(members)) = value.get("members") {
        for member in members {
            let detail = member
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .or_else(|| member.get("status").and_then(serde_json::Value::as_str))
                .unwrap_or_default();
            rows.push(plugin_api::Json::Object(vec![
                ("label".to_string(), plugin_api::Json::string("witness")),
                ("detail".to_string(), plugin_api::Json::string(detail)),
                ("member".to_string(), plugin_json(member)),
            ]));
        }
    }
    let status = match reply.outcome() {
        query::Outcome::Answered => rheo_effect::Status::Ok,
        query::Outcome::Unknown => rheo_effect::Status::Unknown,
        query::Outcome::Refused => rheo_effect::Status::Refused,
    };
    if status == rheo_effect::Status::Refused {
        rows.clear();
    }
    let source = basis_for(
        Some(label),
        0,
        std::env::var("RHEO_LIBRARY_ENTRY").ok().as_deref(),
    );
    let mut envelope = rheo_effect::Envelope::rows(Some(label.to_string()), source, rows);
    envelope = envelope.with_status(status);
    envelope.reason_code = value
        .get("reason_code")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("answered")
        .to_string();
    if status != rheo_effect::Status::Ok {
        envelope.next = vec!["name an existing document".to_string()];
    }
    println!("{}", envelope.render());
}

#[allow(clippy::too_many_arguments)]
fn run_scope_branch(
    query: &str,
    retract: &str,
    scope: Option<&str>,
    scope_texts: &[String],
    quantifier: query::multidoc::Quantifier,
    wordnet: &str,
    roster: Option<&str>,
    cert: Option<&str>,
    cache: Option<&str>,
    json_mode: bool,
    why: bool,
) -> Result<ExitCode, String> {
    let cache_dir = cache
        .map(PathBuf::from)
        .unwrap_or_else(crate::knowledge::default_cache_dir);
    let wordnet = WordNet::load_ask(Path::new(wordnet), Some(&cache_dir))?;
    let roster = match roster {
        Some(path) => Some(index::Roster::load(Path::new(path))?),
        None => None,
    };
    let roster_hash = crate::knowledge::roster_digest(roster.as_ref());
    let mut paths: Vec<PathBuf> = scope_texts.iter().map(PathBuf::from).collect();
    let label = if let Some(scope) = scope {
        paths.extend(resolve_scope_paths(scope)?);
        scope.to_string()
    } else {
        "explicit list".to_string()
    };
    paths.sort();
    paths.dedup();

    let built = build_scope_documents(paths, roster.as_ref(), &wordnet, roster_hash, &cache_dir)?;
    let docs: Vec<query::multidoc::ScopedDocument<'_>> = built
        .iter()
        .map(
            |(id, text, index, graph, indexed)| query::multidoc::ScopedDocument {
                id: id.clone(),
                text,
                index,
                graph,
                indexed: *indexed,
            },
        )
        .collect();
    let reply = query::multidoc::ask_scope_branch(query, &docs, quantifier, retract, &label);
    if let Some(path) = cert {
        let certificate = reply.certificate(&label);
        std::fs::write(
            path,
            serde_json::to_string_pretty(&certificate).map_err(|error| error.to_string())?,
        )
        .map_err(|error| format!("{path}: {error}"))?;
        eprintln!("scope certificate: {path}");
    }
    if why {
        eprintln!(
            "why: hypothetical={}; after={}; outcome={}; coverage {}/{}",
            retract,
            match &reply.verdict {
                query::multidoc::ScopeVerdict::Unknown { .. } => "unknown",
                _ => "answer",
            },
            reply.outcome().label(),
            reply.coverage().0,
            reply.coverage().1
        );
    }
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&reply.json()).map_err(|error| error.to_string())?
        );
    } else {
        println!("{reply}");
    }
    // A branch that computes `after: unknown` is a successful answer about
    // the branch; only a malformed branch or I/O error is a failure.
    Ok(ExitCode::SUCCESS)
}

fn resolve_scope_paths(scope: &str) -> Result<Vec<PathBuf>, String> {
    let path = Path::new(scope);
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    if path.is_dir() {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(path).map_err(|error| format!("{scope}: {error}"))? {
            let entry = entry.map_err(|error| error.to_string())?;
            let candidate = entry.path();
            if candidate.is_file() && is_text_path(&candidate) {
                files.push(candidate);
            }
        }
        files.sort();
        return Ok(files);
    }
    let parent = path.parent().unwrap_or(Path::new("."));
    let pattern = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{scope}: not a path or glob"))?;
    let mut files = Vec::new();
    for entry in
        std::fs::read_dir(parent).map_err(|error| format!("{}: {error}", parent.display()))?
    {
        let entry = entry.map_err(|error| error.to_string())?;
        let candidate = entry.path();
        if candidate.is_file()
            && is_text_path(&candidate)
            && candidate
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| glob_match(pattern, name))
        {
            files.push(candidate);
        }
    }
    files.sort();
    Ok(files)
}

fn is_text_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "txt" | "md" | "markdown"
            )
        })
        .unwrap_or(false)
}

fn glob_match(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    let (mut pi, mut ni) = (0usize, 0usize);
    let (mut star, mut mark) = (None, 0usize);
    while ni < name.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || pattern[pi] == name[ni]) {
            pi += 1;
            ni += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}

fn print_what_if(report: &query::WhatIfReport, json_mode: bool, document_hash: u64) {
    if json_mode {
        // The one envelope: the after state is the answer, its rows are the
        // witnesses, and the before state travels as one witness. A refused
        // after state has an empty body (0179).
        let reason = report.after.reason.clone().unwrap_or_default();
        let status = match report.after.status {
            "answer" => rheo_effect::Status::Ok,
            "refused" => rheo_effect::Status::Refused,
            _ => rheo_effect::Status::Unknown,
        };
        let detail = if reason.is_empty() {
            format!(
                "what-if `{}`: before {}, after {} (changed: {})",
                report.assumption, report.before.status, report.after.status, report.changed
            )
        } else {
            reason.clone()
        };
        let answer = plugin_api::Json::Object(vec![
            ("label".to_string(), plugin_api::Json::string("answer")),
            ("detail".to_string(), plugin_api::Json::string(&detail)),
            (
                "assumption".to_string(),
                plugin_api::Json::string(&report.assumption),
            ),
            (
                "main_question".to_string(),
                plugin_api::Json::string(&report.question),
            ),
            (
                "retracted".to_string(),
                plugin_api::Json::Array(
                    report
                        .retracted
                        .iter()
                        .map(plugin_api::Json::string)
                        .collect(),
                ),
            ),
            (
                "changed".to_string(),
                plugin_api::Json::bool(report.changed),
            ),
            (
                "before_status".to_string(),
                plugin_api::Json::string(report.before.status),
            ),
            (
                "after_status".to_string(),
                plugin_api::Json::string(report.after.status),
            ),
            (
                "certificate".to_string(),
                plugin_api::Json::string(&report.certificate),
            ),
            (
                "document_hash".to_string(),
                plugin_api::Json::string(format!("{document_hash:016x}")),
            ),
        ]);
        let witness = |row: &query::Evidence| {
            plugin_api::Json::Object(vec![
                ("label".to_string(), plugin_api::Json::string("witness")),
                ("detail".to_string(), plugin_api::Json::string(&row.quote)),
                ("page".to_string(), plugin_api::Json::number(row.page)),
                ("quote".to_string(), plugin_api::Json::string(&row.quote)),
                (
                    "id".to_string(),
                    match &row.id {
                        Some(id) => plugin_api::Json::string(id),
                        None => plugin_api::Json::Null,
                    },
                ),
                (
                    "proof".to_string(),
                    match &row.proof {
                        Some(proof) => plugin_api::Json::string(proof),
                        None => plugin_api::Json::Null,
                    },
                ),
                (
                    "support".to_string(),
                    plugin_api::Json::Object(vec![
                        (
                            "status".to_string(),
                            plugin_api::Json::string(row.support.status.label()),
                        ),
                        (
                            "detail".to_string(),
                            plugin_api::Json::string(&row.support.detail),
                        ),
                    ]),
                ),
            ])
        };
        let mut rows = vec![answer];
        rows.extend(report.after.rows.iter().map(witness));
        // The before state is one witness of the branch, not a second answer.
        let mut before_fields = vec![
            ("label".to_string(), plugin_api::Json::string("witness")),
            (
                "detail".to_string(),
                plugin_api::Json::string(format!("before: {}", report.before.status)),
            ),
            ("state".to_string(), plugin_api::Json::string("before")),
            (
                "status".to_string(),
                plugin_api::Json::string(report.before.status),
            ),
            (
                "reason".to_string(),
                plugin_api::Json::string(report.before.reason.clone().unwrap_or_default()),
            ),
        ];
        before_fields.push((
            "rows".to_string(),
            plugin_api::Json::Array(report.before.rows.iter().map(witness).collect()),
        ));
        rows.push(plugin_api::Json::Object(before_fields));
        if status == rheo_effect::Status::Refused {
            rows.clear();
        }
        let source = rheo_effect::Basis::Declared;
        let mut envelope = rheo_effect::Envelope::rows(None, source, rows);
        envelope = envelope.with_status(status);
        envelope.reason_code = if reason.is_empty() {
            if report.changed {
                "changed".to_string()
            } else {
                "unchanged".to_string()
            }
        } else {
            "no_attested_answer".to_string()
        };
        envelope.reason = reason;
        if status != rheo_effect::Status::Ok {
            envelope.next = vec!["rephrase the question or add a source".to_string()];
        }
        println!("{}", envelope.render());
    } else {
        print!("{report}");
    }
}

fn print_help() {
    println!(
        "rheo-read — offline WordNet/VerbNet candidate reader\n\
         usage: rheo-read --text <file.txt> --gold <gold.tsv> \
         --wordnet <dir> --verbnet <dir>\n\
         or:    rheo-read --seeds <seeds.tsv> --out <cues.tsv> \
         --wordnet <dir> --verbnet <dir>\n\
         or:    rheo-read --index --text <file.txt> --out <dir> [--roster <characters.tsv>] \
        \n\
         or:    rheo-read --graph --text <file.txt> --out <dir> [--roster <characters.tsv>] \
         --wordnet <dir>\n\
         or:    rheo-read --ask --text <file.txt> --question \"<q>\" \
         [--roster <characters.tsv>] [--states <states.tsv>] --wordnet <dir> \
         [--cache <dir>] [--support-profile <file|none>] [--json] [--explain] [--why]\n\
         or:    rheo-read --ask --scope <dir|glob> --any|--all \
         --question \"<q>\" --wordnet <dir> [--scope-text <file> ...] \
         [--cache <dir>] [--cert <scope.json>] [--json] [--why]\n\
         or:    rheo-read --region --layout <layout.txt> --question \"<q>\" \
         [--source <name>]\n\
         or:    rheo-read --term --layout <layout.txt> --question \"<q>\" \
         [--source <name>]\n\
         or:    rheo-read --branch --text <file.txt> --retract <atom> \
         --query-atom <atom> --wordnet <dir> [--roster <characters.tsv>] \
         [--cert <branch.rheom>] [--json]\n\
         or:    rheo-read --branch --scope <dir|glob> --any|--all \
         --retract <atom> --query-atom <atom> --wordnet <dir> \
         [--cert <scope.json>] [--json]\n\
         or:    rheo-read --check-scope <scope.json> [--scope <dir|glob>] \
         [--json]\n\
         or:    rheo-read --overview --text <file.txt> [--roster <characters.tsv>] \
         --wordnet <dir>\n\
         or:    rheo-read --patterns --text <file.txt> [--out <patterns.tsv>] \
         [--verbs <file>]\n\
         or:    rheo-read --review --text <file.txt> --roster <characters.tsv> \
         --wordnet <dir> --out <dir> [--decisions <tsv>] [--verbs <file>] \
         [--scenes <scenes.tsv>]\n\
         or:    rheo-read --condense --text <file.txt> [--chapter N] [--pages A-B] \
         or:    rheo-read --core --text <file.txt> [--chapter N] [--pages A-B] \
         or:    rheo-read --compact --text <file.txt> [--chapter N] [--pages A-B] \
         [--json] [--wordnet <dir>] [--roster <characters.tsv>] [--cache <dir>]\n\
         or:    rheo-read --pack [--text <file.txt>] [--scope-text <file.txt> ...] --declare <subject|predicate|polarity|modality|turn> [--wordnet <dir>] [--json]\n\
         prints candidate recall or writes cues, patterns, and review ledgers"
    );
}

fn plugin_json(value: &serde_json::Value) -> plugin_api::Json {
    match value {
        serde_json::Value::Null => plugin_api::Json::Null,
        serde_json::Value::Bool(value) => plugin_api::Json::Bool(*value),
        serde_json::Value::Number(value) => plugin_api::Json::Number(value.to_string()),
        serde_json::Value::String(value) => plugin_api::Json::String(value.clone()),
        serde_json::Value::Array(values) => {
            plugin_api::Json::Array(values.iter().map(plugin_json).collect())
        }
        serde_json::Value::Object(fields) => plugin_api::Json::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), plugin_json(value)))
                .collect(),
        ),
    }
}

fn suggestions_json(suggestions: &[query::suggest::Suggestion]) -> Vec<serde_json::Value> {
    suggestions
        .iter()
        .map(|s| {
            let basis: Vec<serde_json::Value> = s
                .basis
                .iter()
                .map(|row| {
                    serde_json::json!({
                        "page": row.page,
                        "quote": row.quote,
                        "id": row.id,
                        "proof": row.proof,
                        "support": {
                            "status": row.support.status.label(),
                            "detail": row.support.detail,
                        },
                    })
                })
                .collect();
            serde_json::json!({
                "kind": s.kind,
                "text": s.text,
                "reason": s.reason,
                "suggested_not_observed": true,
                "substitutions": s.substitutions,
                "basis": basis,
            })
        })
        .collect()
}

fn print_suggestions(header: &str, suggestions: &[query::suggest::Suggestion]) {
    if suggestions.is_empty() {
        println!("suggestions: none");
        return;
    }
    println!("{header}");
    for item in suggestions {
        let mut lines = item.text.lines();
        if let Some(first) = lines.next() {
            println!("  - [{}] {first}", item.kind);
            for line in lines {
                println!("    {line}");
            }
        }
        println!("    reason: {}", item.reason);
        if !item.substitutions.is_empty() {
            println!("    substitutions: {}", item.substitutions.join(", "));
        }
        for row in &item.basis {
            let proof = row.proof.as_deref().unwrap_or("-");
            println!("    basis: p{} ({proof})", row.page);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn value_flags_bind_and_skip_their_argument() {
        let raw = parse_args(&args(&["--text", "a.md", "--gold", "g.tsv"])).expect("parsed");
        assert_eq!(raw.text.as_deref(), Some("a.md"));
        assert_eq!(raw.gold.as_deref(), Some("g.tsv"));
        assert_eq!(raw.section, None);
    }

    #[test]
    fn a_repeated_value_flag_pushes() {
        let raw =
            parse_args(&args(&["--scope-text", "a.md", "--scope-text", "b.md"])).expect("parsed");
        assert_eq!(
            raw.scope_texts,
            vec!["a.md".to_string(), "b.md".to_string()]
        );
    }

    #[test]
    fn a_missing_value_names_the_flag() {
        let error = parse_args(&args(&["--text"])).err().expect("refused");
        assert_eq!(error, "`--text` requires a path");
    }
}
