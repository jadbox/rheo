//! `rheo-llm` CLI.
//!
//! v0.1:
//!   rheo-llm <file.rhl> -p "sign(bob, treaty)"
//!   rheo-llm <file.rhl> -p "unsigned(treaty)" --as-of ch1:p14
//!   rheo-llm <file.rhl> --stats [--json]
//!   rheo-llm <file.rhl>            # answers the `query` lines
//!   rheo-llm audit <file.rhl> [--json]
//!   rheo-llm branch <file.rhl> --assume "<atom>" [--span <src>] -p "<query>"
//!   rheo-llm retract <file.rhl> --span <src> [-p "<query>"] [--audit] [--json]
//!   rheo-llm rheom <file.rhl> [-o <file.rheom>] [--json]
//!   rheo-llm check <file.rheom> [--json]
//!   rheo-llm check-reader <reader.cert> --text <document> [--rebuild [--profile DIR] [--wordnet DIR] [--roster TSV]] [--json]
//!   rheo-llm plan <file.rhl> --goal <name> [--max-depth <n>]
//!   rheo-llm fold <file.rhl> [--predicate <pred>]
//!   rheo-llm numbers <document> [--json]      numeric contradictions, sections that carry them
//!   rheo-llm prose-rename --text <doc> --substitute OLD=NEW [--roster TSV] [--json]
//!   rheo-llm modality-check [--spec <file>] [--map <tsv>] [--root <dir>] [--json]
//!   rheo-llm policy-check [--policy <file>] [--manifest <file>] [--root <dir>] [--structural] [--json]
//!
//! Exit codes: 0 proven/valid, 1 unknown, 2 contradiction, 3 error.

#[path = "rheo-llm/agent.rs"]
mod agent;
#[path = "rheo-llm/ask.rs"]
mod ask;
#[path = "rheo-llm/check_ledger.rs"]
mod check_ledger;
#[path = "rheo-llm/cmd_help.rs"]
mod cmd_help;
#[path = "rheo-llm/fix.rs"]
mod fix;
#[path = "rheo-llm/join.rs"]
mod join;
#[path = "rheo-llm/ledger_io.rs"]
mod ledger_io;
#[path = "rheo-llm/library.rs"]
mod library;
#[path = "rheo-llm/plugin_host.rs"]
mod plugin_host;
#[path = "../../plugins.rs"]
mod plugins;
#[path = "rheo-llm/project.rs"]
mod project;
#[path = "rheo-llm/repair.rs"]
mod repair;
#[path = "rheo-llm/repair_ledger.rs"]
mod repair_ledger;
#[path = "rheo-llm/route.rs"]
mod route;

#[path = "rheo-llm/sarif.rs"]
mod sarif;
#[path = "rheo-llm/undo.rs"]
mod undo;

use rheo_reason::fold::FoldView;
use rheo_reason::json::Json;
use rheo_reason::plan::Catalog;
use rheo_reason::realize::realize_answer;
use rheo_reason::rheom::{parse_rheom, write_rheom};
use rheo_reason::translator::Lexicon;
use rheo_reason::{
    Answer, Atom, BranchDelta, GroundAtom, Knowledge, Term, evaluate, ground, parse_atom,
    parse_program,
};
use std::collections::BTreeMap;
/// The checkout root. The CLI lives in `crates/rheo-cli`; corpora, examples,
/// and scripts stay at the workspace root.
pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rheo-llm: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    match raw.first().map(String::as_str) {
        Some("help") => return help_command(&raw[1..]),
        Some("ask") => return ask::ask_command(&raw[1..]),
        Some("add") => return library::add_command(&raw[1..]),
        Some("rm") => return library::rm_command(&raw[1..]),
        Some("ls") => return library::ls_command(&raw[1..]),
        Some("ledger") => return library::ledger_command(&raw[1..]),
        Some("suggest") => {
            return Err(
                "`rheo suggest` was removed; use `rheo ask <document> --suggest` \
                 (suggestion-intent prompts turn it on automatically)"
                    .to_string(),
            );
        }
        Some("plugins") => {
            let registry = plugin_host::CliRegistry::load();
            println!("plugins (static): {}", registry.names().join(", "));
            return Ok(ExitCode::SUCCESS);
        }
        Some("version") | Some("--version") | Some("-V") => {
            print_version();
            return Ok(ExitCode::SUCCESS);
        }
        Some("pdf") => return pdf_command(&raw[1..]),
        Some("audit") => return audit_command(&raw[1..]),
        Some("branch") => return branch_command(&raw[1..]),
        Some("retract") => return retract_command(&raw[1..]),
        Some("rheom") => return rheom_command(&raw[1..]),
        Some("check") => return check_command(&raw[1..]),
        Some("check-reader") => return ask::check_reader_command(&raw[1..]),
        Some("check-answer") => return ask::check_answer_command(&raw[1..]),
        Some("check-scope") => return ask::check_scope_command(&raw[1..]),
        Some("prose-rename") => return ask::prose_rename_command(&raw[1..]),
        Some("modality-check") => return ask::modality_check_command(&raw[1..]),
        Some("policy-check") => return ask::policy_check_command(&raw[1..]),
        Some("undo") => return undo::undo_command(&raw[1..]),
        Some("check-ledger") => return check_ledger::command(&raw[1..]),
        Some("branch-report") => return ask::branch_report_command(&raw[1..]),
        Some("fold") => return fold_command(&raw[1..]),
        Some("simplify") => return simplify_command(&raw[1..]),
        Some("numbers") => return numbers_command(&raw[1..]),
        Some("join") => return join::join_command(&raw[1..]),
        Some("serve") => return rheo_serve::cli_command(&raw[1..]),
        Some("plan") => return plan_command(&raw[1..]),
        _ => {}
    }
    if raw.is_empty() {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    // `--root` applies to action prompts on the default path. Lift it before
    // routing so a question carrying `--root` is not rejected by the reader.
    let (args, root) = lift_root(raw)?;

    // A document argument (or a document named inside a prompt) is a reading
    // task, not a `.rhl` program. `ask` extracts a PDF once and caches the text,
    // so `rheo -p "..." book.pdf`, `rheo -p "./book.pdf who died?"`, and
    // `rheo ask book.pdf "..."` are the same command.
    // Pre-ledger plugins (math first) answer before document resolution; the
    // `agent` plugin then detects action prompts and plans shell steps.
    if let Some(code) = ask::pre_resolve(&args)? {
        return Ok(code);
    }
    if let Some(code) = agent::maybe_run_with_root(&args, root.as_deref())? {
        return Ok(code);
    }

    if routes_to_ask(&args) {
        return ask::ask_command(&args);
    }

    let mut path: Option<String> = None;
    let mut query_args: Vec<String> = Vec::new();
    let mut as_of_source: Option<String> = None;
    let mut stats = false;
    let mut json = false;
    let mut proof = false;
    let mut minimal = false;
    let mut say = false;
    let mut lexicon_path: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                print_help();
                return Ok(ExitCode::SUCCESS);
            }
            "--stats" => {
                stats = true;
                index += 1;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--proof" => {
                proof = true;
                index += 1;
            }
            "--minimal" => {
                proof = true;
                minimal = true;
                index += 1;
            }
            "--say" => {
                say = true;
                index += 1;
            }
            "--lexicon" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--lexicon` requires a path".to_string())?;
                lexicon_path = Some(value.clone());
                index += 2;
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query_args.push(value.clone());
                index += 2;
            }
            "--as-of" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--as-of` requires a span".to_string())?;
                as_of_source = Some(value.clone());
                index += 2;
            }
            "--" => {
                for value in args.iter().skip(index + 1) {
                    if path.is_some() {
                        return Err("multiple input files".to_string());
                    }
                    path = Some(value.clone());
                }
                break;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("multiple input files".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }

    if say && json {
        return Err("`--say` supports text output only".to_string());
    }
    if lexicon_path.is_some() && !say {
        return Err("`--lexicon` requires `--say`".to_string());
    }
    let path = path.ok_or_else(|| "missing input file; see --help".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let session = rheo_host::load(&input, &path)?;
    let lexicon = if say {
        let path = lexicon_path
            .as_ref()
            .ok_or_else(|| "`--say` requires `--lexicon <path>`".to_string())?;
        let input = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        Some(Lexicon::parse(&input).map_err(|error| format!("{path}: {error}"))?)
    } else {
        None
    };
    let as_of = if let Some(source) = &as_of_source {
        session.span_order(source).ok_or_else(|| {
            let known = session
                .program()
                .spans
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            format!("unknown span `{source}`; known spans: {known}")
        })?
    } else {
        usize::MAX
    };

    // `-p` may be an open atom: one indexed scan with variable binding.
    // `query` lines inside a program stay ground in v0.1.
    let queries: Vec<Atom> = if !query_args.is_empty() {
        query_args
            .iter()
            .map(|query| parse_atom(query).map_err(|error| error.to_string()))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        session.queries().to_vec()
    };

    if json {
        let mut fields = vec![
            ("file", Json::string(&path)),
            (
                "as_of",
                as_of_source.as_ref().map_or(Json::Null, Json::string),
            ),
        ];
        let mut exit = 0u8;
        let mut results = Vec::new();
        for query in &queries {
            let (value, code) = match ground(query, &BTreeMap::new()) {
                Some(grounded) => {
                    let answer = session.answer(&grounded, Some(as_of), proof);
                    if minimal {
                        (
                            with_minimal_json(session.knowledge(), &grounded, as_of, answer.json),
                            answer.exit,
                        )
                    } else {
                        (answer.json, answer.exit)
                    }
                }
                None => open_answer_json(session.knowledge(), query, as_of, proof, minimal),
            };
            results.push(value);
            exit = exit.max(code);
        }
        if stats || queries.is_empty() {
            fields.push(("stats", stats_json(session.knowledge())));
        }
        if !queries.is_empty() {
            fields.push(("results", Json::Array(results)));
        }
        println!("{}", Json::object(fields).render());
        return Ok(ExitCode::from(exit));
    }

    if stats {
        print_stats(session.knowledge());
    }
    if let Some(source) = &as_of_source {
        println!("as of @src(\"{source}\")");
    }

    if queries.is_empty() {
        if !stats {
            print_stats(session.knowledge());
        }
        return Ok(ExitCode::SUCCESS);
    }

    let mut exit = 0u8;
    for query in &queries {
        let Some(grounded) = ground(query, &BTreeMap::new()) else {
            exit = exit.max(print_open(
                session.knowledge(),
                query,
                as_of,
                proof,
                minimal,
            ));
            continue;
        };
        if let Some(lexicon) = &lexicon {
            exit = exit.max(print_sentence(
                lexicon,
                session.knowledge(),
                &grounded,
                as_of,
            )?);
        } else {
            exit = exit.max(print_answer(session.knowledge(), &grounded, as_of, minimal));
        }
    }
    Ok(ExitCode::from(exit))
}

/// Remove `--root <dir>` (or `--root=<dir>`) from the invocation. The sandbox
/// root applies to action prompts only, but it must not make a question fail.
fn lift_root(args: Vec<String>) -> Result<(Vec<String>, Option<PathBuf>), String> {
    let mut rest = Vec::with_capacity(args.len());
    let mut root = None;
    let mut index = 0usize;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--root" {
            let value = args
                .get(index + 1)
                .ok_or_else(|| "`--root` requires a directory".to_string())?;
            root = Some(PathBuf::from(value));
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--root=") {
            root = Some(PathBuf::from(value));
            index += 1;
        } else {
            rest.push(arg.clone());
            index += 1;
        }
    }
    Ok((rest, root))
}

/// A document argument or an in-prompt document path routes to `ask`.
/// `.rhl` stays a program: only a marked `Use the file: x.rhl` reaches `ask`.
fn routes_to_ask(args: &[String]) -> bool {
    let mut index = 0usize;
    let mut has_question = false;
    let mut has_file = false;
    while index < args.len() {
        match args[index].as_str() {
            "-p" | "--question" => {
                has_question = true;
                if args.get(index + 1).is_some_and(|question| {
                    ask::document_in_question(question).is_some()
                        || ask::prompt_has_compaction_target(question)
                }) {
                    return true;
                }
                index += 2;
            }
            value if value.starts_with('-') => index += 1,
            value => {
                let path = Path::new(value);
                if path.is_file() {
                    has_file = true;
                }
                if ask::is_document_file(path) {
                    return true;
                }
                if !path.is_file() && ask::document_in_question(value).is_some() {
                    return true;
                }
                index += 1;
            }
        }
    }
    has_question && !has_file && library::has_books()
}

fn print_sentence(
    lexicon: &Lexicon,
    knowledge: &Knowledge,
    query: &GroundAtom,
    as_of: usize,
) -> Result<u8, String> {
    match realize_answer(lexicon, knowledge, query, as_of) {
        Ok(Some(sentence)) => {
            println!(
                "{}  [@src(\"{}\"), {}]",
                sentence.text,
                sentence.span,
                sentence.tier.label()
            );
            Ok(0)
        }
        Ok(None) => match knowledge.answer_at(query, as_of) {
            Answer::Unknown { missing } => {
                println!("{}  [unknown]", query.key());
                println!("  missing: {}", missing.key());
                Ok(1)
            }
            Answer::Contradiction { .. } => {
                println!("{}  [contradiction]", query.key());
                Ok(2)
            }
            Answer::Proven { .. } => unreachable!("proven answer produced no sentence"),
        },
        Err(error) => Err(error.to_string()),
    }
}

/// The query as written, with variables preserved.
fn open_key(atom: &Atom) -> String {
    let args = atom
        .args
        .iter()
        .map(|term| match term {
            Term::Var(name) => format!("?{name}"),
            Term::Const(value) => value.clone(),
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{}({args})", atom.pred)
}

fn print_open(knowledge: &Knowledge, query: &Atom, as_of: usize, proof: bool, minimal: bool) -> u8 {
    let key = open_key(query);
    let matches = match knowledge.query_at(query, as_of) {
        Ok(matches) => matches,
        Err(error) => {
            println!("{key}  [refused]");
            println!("  {error}");
            return 2;
        }
    };
    if matches.is_empty() {
        println!("{key}  [no match]");
        return 1;
    }
    println!("{key}  [{} matches]", matches.len());
    for found in &matches {
        let binding = found
            .binding
            .iter()
            .map(|(name, value)| format!("?{name}={value}"))
            .collect::<Vec<_>>()
            .join(" ");
        println!(
            "  {}  [{}]  {binding}",
            found.atom.key(),
            found.tier.label()
        );
        if minimal {
            print_minimal_proof(&knowledge.proofs, found.root);
        } else if proof {
            print!("{}", knowledge.proofs.render(found.root));
        }
    }
    0
}

fn open_answer_json(
    knowledge: &Knowledge,
    query: &Atom,
    as_of: usize,
    proof: bool,
    minimal: bool,
) -> (Json, u8) {
    let key = open_key(query);
    let matches = match knowledge.query_at(query, as_of) {
        Ok(matches) => matches,
        Err(error) => {
            return (
                Json::object(vec![
                    ("query", Json::string(&key)),
                    ("status", Json::string("refused")),
                    ("reason", Json::string(error.to_string())),
                ]),
                2,
            );
        }
    };
    if matches.is_empty() {
        return (
            Json::object(vec![
                ("query", Json::string(&key)),
                ("status", Json::string("unknown")),
                ("missing", Json::string(&key)),
            ]),
            1,
        );
    }
    let rows = matches
        .iter()
        .map(|found| {
            let mut fields = vec![
                ("atom", Json::string(found.atom.key())),
                ("tier", Json::string(found.tier.label())),
                ("root", Json::number(found.root)),
            ];
            if !found.binding.is_empty() {
                fields.push((
                    "binding",
                    Json::object(
                        found
                            .binding
                            .iter()
                            .map(|(name, value)| (name.as_str(), Json::string(value)))
                            .collect(),
                    ),
                ));
            }
            if minimal {
                match knowledge.proofs.minimal(found.root) {
                    Ok(min) => {
                        fields.push(("proof", Json::string(min.graph.render(min.root))));
                        fields.push(("minimal", minimal_json(&min)));
                    }
                    Err(error) => {
                        fields.push(("minimal_error", Json::string(error)));
                    }
                }
            } else if proof {
                fields.push(("proof", Json::string(knowledge.proofs.render(found.root))));
            }
            Json::object(fields)
        })
        .collect();
    (
        Json::object(vec![
            ("query", Json::string(&key)),
            ("status", Json::string("proven")),
            ("matches", Json::Array(rows)),
        ]),
        0,
    )
}

fn print_minimal_proof(proofs: &rheo_reason::proof::ProofGraph, root: usize) {
    match proofs.minimal(root) {
        Ok(min) => {
            print!("{}", min.graph.render(min.root));
            let check = if min.graph.verify().is_ok() {
                "ok"
            } else {
                "err"
            };
            let irreducible = min.graph.is_irreducible(min.root);
            println!(
                "  [minimal: supports {} -> {}, root_sig {:016x}, check {}, irreducible {}]",
                min.supports_before, min.supports_after, min.root_signature, check, irreducible
            );
        }
        Err(error) => {
            print!("{}", proofs.render(root));
            println!("  [minimal error: {error}]");
        }
    }
}

fn minimal_json(min: &rheo_reason::proof::MinimalProof) -> Json {
    let check = min.graph.verify().is_ok();
    let irreducible = min.graph.is_irreducible(min.root);
    Json::object(vec![
        ("supports_before", Json::number(min.supports_before)),
        ("supports_after", Json::number(min.supports_after)),
        (
            "root_signature",
            Json::string(format!("{:016x}", min.root_signature)),
        ),
        ("check", Json::Bool(check)),
        ("irreducible", Json::Bool(irreducible)),
    ])
}

fn with_minimal_json(knowledge: &Knowledge, query: &GroundAtom, as_of: usize, base: Json) -> Json {
    let Answer::Proven { tier: _, root } = knowledge.answer_at(query, as_of) else {
        return base;
    };
    let Json::Object(mut fields) = base else {
        return base;
    };
    match knowledge.proofs.minimal(root) {
        Ok(min) => {
            fields.insert(
                "proof".to_string(),
                Json::string(min.graph.render(min.root)),
            );
            fields.insert("minimal".to_string(), minimal_json(&min));
        }
        Err(error) => {
            fields.insert("minimal_error".to_string(), Json::string(error));
        }
    }
    Json::Object(fields)
}

fn print_answer(knowledge: &Knowledge, query: &GroundAtom, as_of: usize, minimal: bool) -> u8 {
    match knowledge.answer_at(query, as_of) {
        Answer::Proven { tier: _, root } => {
            if minimal {
                print_minimal_proof(&knowledge.proofs, root);
            } else {
                // The proof root already carries the atom, tier, and span.
                print!("{}", knowledge.proofs.render(root));
            }
            0
        }
        Answer::Unknown { missing } => {
            println!("{}  [unknown]", query.key());
            println!("  missing: {}", missing.key());
            1
        }
        Answer::Contradiction { positive, negative } => {
            println!("{}  [contradiction]", query.key());
            println!("  positive:");
            if minimal {
                print_minimal_proof(&knowledge.proofs, positive);
            } else {
                print!("{}", knowledge.proofs.render(positive));
            }
            println!("  negative:");
            if minimal {
                print_minimal_proof(&knowledge.proofs, negative);
            } else {
                print!("{}", knowledge.proofs.render(negative));
            }
            2
        }
    }
}

fn answer_json(knowledge: &Knowledge, query: &GroundAtom, as_of: usize, proof: bool) -> (Json, u8) {
    let answer = rheo_host::answer(knowledge, query, Some(as_of), proof);
    (answer.json, answer.exit)
}

fn stats_json(knowledge: &Knowledge) -> Json {
    let stats = &knowledge.stats;
    Json::object(vec![
        ("facts", Json::number(stats.facts)),
        ("observed", Json::number(stats.observed)),
        ("inferred", Json::number(stats.inferred)),
        ("predicted", Json::number(stats.predicted)),
        ("hypothesized", Json::number(stats.hypothesized)),
        ("hypothetical", Json::number(stats.hypothetical)),
        ("rules", Json::number(stats.rules)),
        ("raw_rules", Json::number(stats.raw_rules)),
        ("subsumed_rules", Json::number(stats.subsumed_rules)),
        ("declared_facts", Json::number(stats.declared_facts)),
        ("observed_atoms", Json::number(stats.observed_atoms)),
        ("raw_body_literals", Json::number(stats.raw_body_literals)),
        (
            "canonical_body_literals",
            Json::number(stats.canonical_body_literals),
        ),
        ("propagated_guards", Json::number(stats.propagated_guards)),
        ("join_body_literals", Json::number(stats.join_body_literals)),
        ("join_nodes", Json::number(stats.join_nodes)),
        ("alias_edges", Json::number(stats.alias_edges)),
        ("merged_terms", Json::number(stats.merged_terms)),
        ("iterations", Json::number(stats.iterations)),
        ("term_components", Json::number(stats.term_components)),
        ("elapsed_ms", Json::float(stats.elapsed_ms)),
        (
            "state_hash",
            Json::string(format!("{:016x}", knowledge.state_hash())),
        ),
        (
            "pointwise_hash",
            Json::string(format!("{:016x}", knowledge.pointwise_hash())),
        ),
        (
            "proof_hash",
            Json::string(format!("{:016x}", knowledge.proof_hash())),
        ),
    ])
}

fn branch_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut proof = false;
    let mut path: Option<String> = None;
    let mut assume: Option<String> = None;
    let mut span_label = "branch".to_string();
    let mut query: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo-llm branch <file.rhl> --assume \"<atom>\" \
                     [--span <src>] -p \"<query>\" [--json] [--proof]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--proof" => {
                proof = true;
                index += 1;
            }
            "--assume" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--assume` requires a ground atom".to_string())?;
                assume = Some(value.clone());
                index += 2;
            }
            "--span" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--span` requires a source label".to_string())?;
                span_label = value.clone();
                index += 2;
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`branch` accepts one file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`branch` requires a file".to_string())?;
    let assume = assume.ok_or_else(|| "`branch` requires `--assume`".to_string())?;
    let query = query.ok_or_else(|| "`branch` requires `-p`".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let base = evaluate(&program)?;
    let atom = ground_query(&assume)?;
    let span = base.fresh_span(span_label.clone());
    let knowledge = base.branch(&BranchDelta::new().assume(atom.clone(), span))?;
    let query = ground_query(&query)?;

    if json {
        let (value, code) = answer_json(&knowledge, &query, usize::MAX, proof);
        println!(
            "{}",
            Json::object(vec![
                ("mode", Json::string("branch")),
                ("file", Json::string(&path)),
                ("assume", Json::string(atom.key())),
                ("span", Json::string(&span_label)),
                (
                    "base_state_hash",
                    Json::string(format!("{:016x}", base.state_hash()))
                ),
                (
                    "branch_state_hash",
                    Json::string(format!("{:016x}", knowledge.state_hash()))
                ),
                (
                    "branch_proof_hash",
                    Json::string(format!("{:016x}", knowledge.proof_hash()))
                ),
                ("results", Json::Array(vec![value])),
            ])
            .render()
        );
        return Ok(ExitCode::from(code));
    }

    println!("branch: assume {} @src(\"{}\")", atom.key(), span_label);
    let code = print_answer(&knowledge, &query, usize::MAX, false);
    Ok(ExitCode::from(code))
}

/// Numeric consistency over a document: parts accrue, deadlines bound them.
fn numbers_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path: Option<String> = None;
    for value in args {
        match value.as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm numbers <document> [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`numbers` accepts one document".to_string());
                }
                path = Some(value.to_string());
            }
        }
    }
    let path = path.ok_or_else(|| "`numbers` requires a document".to_string())?;
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let (out, exit) = numeric_report(&text, json);
    print!("{out}");
    Ok(ExitCode::from(exit))
}

/// Render an audit as text or JSON. Exit 1 when a contradiction exists, so a
/// caller can gate on the question rather than parse prose.
pub(crate) fn numeric_report(text: &str, json: bool) -> (String, u8) {
    let audit = plugin_lp::prose::audit(text);
    render_audit(&audit, json)
}

fn render_audit(audit: &plugin_lp::prose::Audit, json: bool) -> (String, u8) {
    let exit = if audit.contradicts() {
        2
    } else if audit.clean() {
        0
    } else {
        1
    };
    if !json {
        return (audit.render(), exit);
    }
    use plugin_lp::prose::Finding;
    let claims: Vec<Json> = audit
        .claims
        .iter()
        .map(|claim| {
            Json::object(vec![
                ("section", Json::string(&claim.section)),
                ("sentence", Json::string(&claim.sentence)),
                ("unit", Json::string(&claim.unit)),
                ("value", Json::string(claim.value_text())),
                (
                    "role",
                    Json::string(match claim.role {
                        plugin_lp::prose::Role::Part => "part",
                        plugin_lp::prose::Role::Bound => "bound",
                    }),
                ),
            ])
        })
        .collect();
    let findings: Vec<Json> = audit
        .findings
        .iter()
        .map(|finding| match finding {
            Finding::DimensionError {
                section,
                sentence,
                left_unit,
                left_dimension,
                right_unit,
                right_dimension,
            } => Json::object(vec![
                ("kind", Json::string("dimension_error")),
                ("section", Json::string(section)),
                ("sentence", Json::string(sentence)),
                ("left_unit", Json::string(left_unit)),
                (
                    "left_dimension",
                    Json::string(format!("{left_dimension:?}")),
                ),
                ("right_unit", Json::string(right_unit)),
                (
                    "right_dimension",
                    Json::string(format!("{right_dimension:?}")),
                ),
            ]),
            Finding::Overrun(overrun) => Json::object(vec![
                ("kind", Json::string("overrun")),
                ("unit", Json::string(&overrun.unit)),
                ("total", Json::string(overrun.total_text())),
                ("limit", Json::string(overrun.limit_text())),
                (
                    "conflict",
                    Json::array(
                        overrun
                            .conflict(&audit.claims)
                            .into_iter()
                            .map(|claim| {
                                Json::object(vec![
                                    ("section", Json::string(&claim.section)),
                                    ("sentence", Json::string(&claim.sentence)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "cuts",
                    Json::array(
                        overrun
                            .cuts
                            .iter()
                            .map(|cut| {
                                Json::object(vec![
                                    ("section", Json::string(&cut.section)),
                                    ("sentence", Json::string(&cut.sentence)),
                                    ("remaining", Json::string(cut.remaining_text())),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]),
            Finding::Unattributed { unit, bounds } => Json::object(vec![
                ("kind", Json::string("unattributed")),
                ("unit", Json::string(unit)),
                (
                    "sections",
                    Json::array(
                        bounds
                            .iter()
                            .map(|index| Json::string(&audit.claims[*index].section))
                            .collect(),
                    ),
                ),
            ]),
        })
        .collect();
    let status = if audit.contradicts() {
        "inconsistent"
    } else if audit.clean() {
        "consistent"
    } else {
        "ambiguous"
    };
    let out = Json::object(vec![
        ("status", Json::string(status)),
        ("sections", Json::number(audit.sections as f64)),
        ("skipped", Json::number(audit.skipped as f64)),
        ("claims", Json::array(claims)),
        ("findings", Json::array(findings)),
    ])
    .render();
    (format!("{out}\n"), exit)
}

/// A question about contradictions with a real document is answered from the
/// numeric audit, and says so: non-numeric claims are out of scope.
pub(crate) fn numeric_questions(args: &[String]) -> Result<Option<ExitCode>, String> {
    let asks = args.iter().any(|arg| {
        let lower = arg.to_lowercase();
        !arg.starts_with('-') && (lower.contains("inconsisten") || lower.contains("contradict"))
    });
    if !asks {
        return Ok(None);
    }
    let Some(path) = args.iter().find(|arg| {
        !arg.starts_with('-') && std::path::Path::new(arg).is_file() && !arg.ends_with(".rhl")
    }) else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let audit = plugin_lp::prose::audit(&text);
    // A logical inconsistency question belongs to the reader unless the numbers
    // themselves conflict; otherwise `ask` keeps its existing answer.
    if audit.clean() {
        return Ok(None);
    }
    let json = args.iter().any(|arg| arg == "--json");
    let (out, exit) = render_audit(&audit, json);
    print!("{out}");
    if !json {
        println!("scope: numeric claims only; non-numeric contradictions are not checked");
    }
    Ok(Some(ExitCode::from(exit)))
}

fn audit_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path: Option<String> = None;
    for value in args {
        match value.as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm audit <file.rhl> [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`audit` accepts one file".to_string());
                }
                path = Some(value.to_string());
            }
        }
    }
    let path = path.ok_or_else(|| "`audit` requires a file".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    if let Err(error) = knowledge.proofs.verify() {
        let message = format!("proof audit failed: {error}");
        if json {
            println!(
                "{}",
                Json::object(vec![
                    ("ok", Json::Bool(false)),
                    ("file", Json::string(&path)),
                    ("error", Json::string(message)),
                ])
                .render()
            );
            return Ok(ExitCode::from(3));
        }
        return Err(message);
    }
    let contradictions = knowledge.complex.contradictions();

    if json {
        let contradiction_json = contradictions
            .iter()
            .map(|contradiction| {
                Json::object(vec![
                    ("atom", Json::string(contradiction.atom.key())),
                    ("positive", Json::string(contradiction.positive.to_string())),
                    ("negative", Json::string(contradiction.negative.to_string())),
                ])
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                ("ok", Json::Bool(contradictions.is_empty())),
                ("file", Json::string(&path)),
                ("facts", Json::number(knowledge.stats.facts)),
                ("observed", Json::number(knowledge.stats.observed)),
                ("inferred", Json::number(knowledge.stats.inferred)),
                ("predicted", Json::number(knowledge.stats.predicted)),
                ("hypothesized", Json::number(knowledge.stats.hypothesized)),
                ("hypothetical", Json::number(knowledge.stats.hypothetical)),
                ("rules", Json::number(knowledge.stats.rules)),
                ("proof_nodes", Json::number(knowledge.proofs.len())),
                ("aliases", Json::number(knowledge.stats.alias_edges)),
                ("merged_terms", Json::number(knowledge.stats.merged_terms)),
                ("contradictions", Json::Array(contradiction_json)),
            ])
            .render()
        );
        return Ok(if contradictions.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        });
    }

    println!("audit: {path}");
    println!(
        "facts: {} (observed {}, inferred {}, predicted {}, hypothesized {}, hypothetical {})",
        knowledge.stats.facts,
        knowledge.stats.observed,
        knowledge.stats.inferred,
        knowledge.stats.predicted,
        knowledge.stats.hypothesized,
        knowledge.stats.hypothetical
    );
    println!("rules: {}", knowledge.stats.rules);
    println!("proof nodes: {}", knowledge.proofs.len());
    println!("proof verify: ok");
    println!(
        "aliases: {} (merged terms {})",
        knowledge.stats.alias_edges, knowledge.stats.merged_terms
    );
    for alias in knowledge.aliases.edges() {
        println!("alias: {} ~ {}  [{}]", alias.left, alias.right, alias.span);
    }
    println!("contradictions: {}", contradictions.len());
    for contradiction in &contradictions {
        println!(
            "contradiction: {}  positive {}  negative {}",
            contradiction.atom.key(),
            contradiction.positive,
            contradiction.negative
        );
        if let Some(root) = knowledge
            .proofs
            .root(&contradiction.atom, &contradiction.positive)
        {
            print!("{}", knowledge.proofs.render(root));
        }
        if let Some(root) = knowledge
            .proofs
            .root(&contradiction.atom.negated(), &contradiction.negative)
        {
            print!("{}", knowledge.proofs.render(root));
        }
    }

    if contradictions.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(2))
    }
}

fn retract_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut proof = false;
    let mut audit = false;
    let mut path: Option<String> = None;
    let mut span: Option<String> = None;
    let mut query: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo-llm retract <file.rhl> --span <src> \
                     [-p \"<query>\"] [--audit] [--json] [--proof]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--proof" => {
                proof = true;
                index += 1;
            }
            "--audit" => {
                audit = true;
                index += 1;
            }
            "--span" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--span` requires a source label".to_string())?;
                span = Some(value.clone());
                index += 2;
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`retract` accepts one file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`retract` requires a file".to_string())?;
    let span = span.ok_or_else(|| "`retract` requires `--span`".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let mut knowledge = evaluate(&program)?;
    let retraction = knowledge.retract_span(&span)?;
    let query = query.map(|query| ground_query(&query)).transpose()?;
    let contradictions = if audit {
        knowledge
            .proofs
            .verify()
            .map_err(|error| format!("proof audit failed: {error}"))?;
        knowledge.complex.contradictions().len()
    } else {
        0
    };
    let audit_code = if audit && contradictions > 0 { 2 } else { 0 };

    if json {
        let mut fields = vec![
            ("ok", Json::Bool(true)),
            ("file", Json::string(&path)),
            ("span", Json::string(&span)),
            ("retracted", Json::number(retraction.retracted)),
            (
                "affected_predicates",
                Json::Array(
                    retraction
                        .affected_predicates
                        .iter()
                        .map(Json::string)
                        .collect(),
                ),
            ),
            (
                "deleted_inferred",
                Json::number(retraction.deleted_inferred),
            ),
            ("facts", Json::number(knowledge.stats.facts)),
            ("observed", Json::number(knowledge.stats.observed)),
            ("inferred", Json::number(knowledge.stats.inferred)),
            ("predicted", Json::number(knowledge.stats.predicted)),
            ("hypothesized", Json::number(knowledge.stats.hypothesized)),
            ("hypothetical", Json::number(knowledge.stats.hypothetical)),
            (
                "state_hash",
                Json::string(format!("{:016x}", knowledge.state_hash())),
            ),
            (
                "pointwise_hash",
                Json::string(format!("{:016x}", knowledge.pointwise_hash())),
            ),
            ("elapsed_ms", Json::float(retraction.elapsed_ms)),
        ];
        if audit {
            fields.push(("proof_verify", Json::Bool(true)));
            fields.push(("contradictions", Json::number(contradictions)));
        }
        let mut code = audit_code;
        if let Some(query) = &query {
            let (value, answer_code) = answer_json(&knowledge, query, usize::MAX, proof);
            fields.push(("results", Json::Array(vec![value])));
            code = answer_code;
        }
        println!("{}", Json::object(fields).render());
        return Ok(ExitCode::from(code));
    }

    println!("retract: {path} @src(\"{span}\")");
    println!("retracted: {}", retraction.retracted);
    println!(
        "affected predicates: {}",
        retraction.affected_predicates.join(", ")
    );
    println!("deleted inferred: {}", retraction.deleted_inferred);
    println!(
        "facts: {} (observed {}, inferred {}, predicted {}, hypothesized {}, hypothetical {})",
        knowledge.stats.facts,
        knowledge.stats.observed,
        knowledge.stats.inferred,
        knowledge.stats.predicted,
        knowledge.stats.hypothesized,
        knowledge.stats.hypothetical
    );
    println!("state hash: {:016x}", knowledge.state_hash());
    println!("pointwise hash: {:016x}", knowledge.pointwise_hash());
    println!("retraction: {:.2} ms", retraction.elapsed_ms);
    if audit {
        println!("proof verify: ok");
        println!("contradictions: {contradictions}");
    }
    let code = query
        .as_ref()
        .map(|query| print_answer(&knowledge, query, usize::MAX, false))
        .unwrap_or(audit_code);
    Ok(ExitCode::from(code.max(audit_code)))
}

fn rheom_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path: Option<String> = None;
    let mut output: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm rheom <file.rhl> [-o <file.rheom>] [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "-o" | "--output" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-o` requires a path".to_string())?;
                output = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`rheom` accepts one input file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`rheom` requires a file".to_string())?;
    if json && output.is_none() {
        return Err("`rheom --json` requires `-o`".to_string());
    }
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    let encoded = write_rheom(&knowledge)?;
    if let Some(output) = output {
        std::fs::write(&output, &encoded).map_err(|error| format!("{output}: {error}"))?;
        if json {
            println!(
                "{}",
                Json::object(vec![
                    ("ok", Json::Bool(true)),
                    ("file", Json::string(&path)),
                    ("output", Json::string(&output)),
                    ("bytes", Json::number(encoded.len())),
                    ("facts", Json::number(knowledge.stats.facts)),
                    ("proof_nodes", Json::number(knowledge.proofs.len())),
                    (
                        "state_hash",
                        Json::string(format!("{:016x}", knowledge.state_hash()))
                    ),
                    (
                        "proof_hash",
                        Json::string(format!("{:016x}", knowledge.proof_hash()))
                    ),
                ])
                .render()
            );
        } else {
            println!(
                "rheom: {path} -> {output} ({} bytes, {} facts, {} proof nodes)",
                encoded.len(),
                knowledge.stats.facts,
                knowledge.proofs.len()
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    print!("{encoded}");
    Ok(ExitCode::SUCCESS)
}

fn plan_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut goal: Option<String> = None;
    let mut max_depth = 6usize;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm plan <file.rhl> --goal <name> [--max-depth <n>]");
                return Ok(ExitCode::SUCCESS);
            }
            "--goal" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--goal` requires a name".to_string())?;
                goal = Some(value.clone());
                index += 2;
            }
            "--max-depth" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--max-depth` requires a number".to_string())?;
                max_depth = value
                    .parse()
                    .map_err(|_| "`--max-depth` requires a number".to_string())?;
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`plan` accepts one input file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`plan` requires a file".to_string())?;
    let goal = goal.ok_or_else(|| "`plan` requires `--goal`".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    let catalog = Catalog::from_knowledge(&knowledge).map_err(|error| error.to_string())?;
    let plan = catalog
        .plan(&goal, max_depth)
        .map_err(|error| error.to_string())?;
    print!("{}", plan.render());
    Ok(ExitCode::SUCCESS)
}

fn fold_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut predicate: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm fold <file.rhl> [--predicate <pred>]");
                return Ok(ExitCode::SUCCESS);
            }
            "--predicate" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--predicate` requires a name".to_string())?;
                predicate = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`fold` accepts one input file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`fold` requires a file".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    let view = FoldView::build(&knowledge).map_err(|error| error.to_string())?;
    match predicate {
        Some(predicate) => {
            let cut = view
                .cut_by_predicate(&knowledge, &predicate)
                .map_err(|error| error.to_string())?;
            print!("{}", cut.render());
        }
        None => print!("{}", view.render()),
    }
    Ok(ExitCode::SUCCESS)
}

fn simplify_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut query: Option<String> = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm simplify <file.rhl> [-p \"<query>\"] [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query = Some(value.clone());
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`simplify` accepts one input file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`simplify` requires a file".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    if let Some(query) = query {
        let min = rheo_reason::simplify::minimal_for_query(&input, &query)?;
        if json {
            println!("{}", min.to_json().render());
        } else {
            println!("query: {}", min.query);
            println!(
                "supports: {} -> {}, kept_rules: {}/{}, check: {}, irreducible: {}, root_signature: {:016x}",
                min.supports_before,
                min.supports_after,
                min.kept_rules,
                min.total_rules,
                min.verified,
                min.irreducible,
                min.root_signature
            );
            let core = min.core_program.trim();
            if !core.is_empty() {
                println!("\n--- minimal .rhl ---");
                println!("{core}");
            }
        }
        return Ok(ExitCode::SUCCESS);
    }

    let report = rheo_reason::simplify::simplify_program(&input)?;
    let compacted = report.render_compacted()?;
    if json {
        let mut rendered = report.to_json();
        if let Json::Object(ref mut fields) = rendered {
            fields.insert("compacted_program".to_string(), Json::string(compacted));
        }
        println!("{}", rendered.render());
    } else {
        println!("{}", report.format_text());
        let trimmed = compacted.trim();
        if !trimmed.is_empty() {
            println!("\n--- condensed .rhl ---");
            println!("{trimmed}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn check_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path: Option<String> = None;
    for value in args {
        match value.as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm check <file.rheom> [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`check` accepts one file".to_string());
                }
                path = Some(value.to_string());
            }
        }
    }
    let path = path.ok_or_else(|| "`check` requires a file".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    match parse_rheom(&input) {
        Ok(rheom) => match rheom.verify() {
            Ok(()) => {
                if json {
                    println!(
                        "{}",
                        Json::object(vec![
                            ("ok", Json::Bool(true)),
                            ("file", Json::string(&path)),
                            ("facts", Json::number(rheom.knowledge.stats.facts)),
                            ("proof_nodes", Json::number(rheom.knowledge.proofs.len())),
                            (
                                "state_hash",
                                Json::string(format!("{:016x}", rheom.state_hash))
                            ),
                            (
                                "pointwise_hash",
                                Json::string(format!("{:016x}", rheom.pointwise_hash))
                            ),
                            (
                                "proof_hash",
                                Json::string(format!("{:016x}", rheom.proof_hash))
                            ),
                        ])
                        .render()
                    );
                } else {
                    println!("check: {path}");
                    println!("format: {}", rheo_reason::rheom::FORMAT);
                    println!("facts: {}", rheom.knowledge.stats.facts);
                    println!("proof nodes: {}", rheom.knowledge.proofs.len());
                    println!("state hash: {:016x}", rheom.state_hash);
                    println!("pointwise hash: {:016x}", rheom.pointwise_hash);
                    println!("proof hash: {:016x}", rheom.proof_hash);
                    println!("proof verify: ok");
                    println!("certificate: ok");
                }
                Ok(ExitCode::SUCCESS)
            }
            Err(error) => {
                if json {
                    println!(
                        "{}",
                        Json::object(vec![
                            ("ok", Json::Bool(false)),
                            ("file", Json::string(&path)),
                            ("error", Json::string(error)),
                        ])
                        .render()
                    );
                } else {
                    eprintln!("check: {error}");
                }
                Ok(ExitCode::from(3))
            }
        },
        Err(error) => {
            if json {
                println!(
                    "{}",
                    Json::object(vec![
                        ("ok", Json::Bool(false)),
                        ("file", Json::string(&path)),
                        ("error", Json::string(error)),
                    ])
                    .render()
                );
            } else {
                eprintln!("check: {error}");
            }
            Ok(ExitCode::from(3))
        }
    }
}

fn ground_query(input: &str) -> Result<GroundAtom, String> {
    let atom = parse_atom(input).map_err(|error| error.to_string())?;
    if atom.args.iter().any(Term::is_var) {
        return Err("query must be ground in v0.1".to_string());
    }
    ground(&atom, &BTreeMap::new()).ok_or_else(|| "query must be ground in v0.1".to_string())
}

fn print_stats(knowledge: &Knowledge) {
    let stats = &knowledge.stats;
    println!(
        "facts: {} (observed {}, inferred {}, predicted {}, hypothesized {}, hypothetical {})",
        stats.facts,
        stats.observed,
        stats.inferred,
        stats.predicted,
        stats.hypothesized,
        stats.hypothetical
    );
    println!(
        "rules: {} (raw {}, subsumed {})",
        stats.rules, stats.raw_rules, stats.subsumed_rules
    );
    println!(
        "body literals: {} (raw {})",
        stats.canonical_body_literals, stats.raw_body_literals
    );
    println!(
        "declared facts: {} (observed atoms {})",
        stats.declared_facts, stats.observed_atoms
    );
    println!(
        "aliases: {} (merged terms {})",
        stats.alias_edges, stats.merged_terms
    );
    println!(
        "compaction: {:.2}x (fact {:.2}x, rule {:.2}x, body {:.2}x)",
        stats.clause_reduction(),
        stats.fact_reduction(),
        stats.rule_reduction(),
        stats.body_reduction()
    );
    println!("iterations: {}", stats.iterations);
    println!(
        "join plan: {} guards, {} residual literals, {} nodes",
        stats.propagated_guards, stats.join_body_literals, stats.join_nodes
    );
    println!("term components: {}", stats.term_components);
    println!("elapsed: {:.2} ms", stats.elapsed_ms);
    println!("state hash: {:016x}", knowledge.state_hash());
    println!("pointwise hash: {:016x}", knowledge.pointwise_hash());
    println!("proof hash: {:016x}", knowledge.proof_hash());
}

fn print_version() {
    println!("rheo-llm {}", env!("CARGO_PKG_VERSION"));
}

fn help_command(args: &[String]) -> Result<ExitCode, String> {
    let Some(command) = args.first().map(String::as_str) else {
        print_help();
        return Ok(ExitCode::SUCCESS);
    };
    let help = vec!["--help".to_string()];
    match command {
        "help" | "query" => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        "version" => {
            print_version();
            Ok(ExitCode::SUCCESS)
        }
        "ask" => ask::ask_command(&help),
        "suggest" => Err("`suggest` is a flag now: `rheo ask <document> --suggest`".to_string()),
        "add" => library::add_command(&help),
        "ls" => library::ls_command(&help),
        "rm" => library::rm_command(&help),
        "ledger" => library::ledger_command(&help),
        "pdf" => pdf_command(&help),
        "audit" => audit_command(&help),
        "branch" => branch_command(&help),
        "retract" => retract_command(&help),
        "rheom" => rheom_command(&help),
        "check" => check_command(&help),
        "plan" => plan_command(&help),
        "fold" => fold_command(&help),
        "simplify" => simplify_command(&help),
        "serve" => rheo_serve::cli_command(&help),
        other => Err(format!("unknown command `{other}`; see --help")),
    }
}

fn positive_number(value: &str, option: &str) -> Result<u32, String> {
    let number: u32 = value
        .parse()
        .map_err(|_| format!("`{option}` requires a positive number"))?;
    if number == 0 {
        return Err(format!("`{option}` requires a positive number"));
    }
    Ok(number)
}

fn default_text_path(input: &str) -> PathBuf {
    let path = Path::new(input);
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
    {
        path.with_extension("txt")
    } else {
        PathBuf::from(format!("{input}.txt"))
    }
}

fn temp_text_path() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("rheo-llm-pdf-{}-{nanos}.txt", std::process::id()))
}

fn pdf_command(args: &[String]) -> Result<ExitCode, String> {
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut first: Option<u32> = None;
    let mut last: Option<u32> = None;
    let mut engine = "auto".to_string();
    let mut dpi: Option<u32> = None;
    let mut lang: Option<String> = None;
    let mut psm: Option<u32> = None;
    let mut force_ocr = false;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                print_pdf_help();
                return Ok(ExitCode::SUCCESS);
            }
            "-o" | "--out" => {
                output = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--out` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--first" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--first` requires a page number".to_string())?;
                first = Some(positive_number(value, "--first")?);
                index += 2;
            }
            "--last" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--last` requires a page number".to_string())?;
                last = Some(positive_number(value, "--last")?);
                index += 2;
            }
            "--engine" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--engine` requires a name".to_string())?;
                if !matches!(value.as_str(), "auto" | "text" | "tesseract" | "easyocr") {
                    return Err(format!(
                        "unknown engine `{value}`; expected auto, text, tesseract, or easyocr"
                    ));
                }
                engine = value.clone();
                index += 2;
            }
            "--dpi" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--dpi` requires a number".to_string())?;
                dpi = Some(positive_number(value, "--dpi")?);
                index += 2;
            }
            "--lang" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--lang` requires a language".to_string())?;
                if value.is_empty() {
                    return Err("`--lang` requires a language".to_string());
                }
                lang = Some(value.clone());
                index += 2;
            }
            "--psm" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--psm` requires a number".to_string())?;
                psm = Some(
                    value
                        .parse()
                        .map_err(|_| "`--psm` requires a number".to_string())?,
                );
                index += 2;
            }
            "--force-ocr" => {
                force_ocr = true;
                index += 1;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--" => {
                for value in args.iter().skip(index + 1) {
                    if input.is_some() {
                        return Err("`pdf` accepts one input file".to_string());
                    }
                    input = Some(value.clone());
                }
                break;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if input.is_some() {
                    return Err("`pdf` accepts one input file".to_string());
                }
                input = Some(value.to_string());
                index += 1;
            }
        }
    }
    let input = input.ok_or_else(|| "`pdf` requires an input PDF; see --help".to_string())?;
    if !Path::new(&input).is_file() {
        return Err(format!("{input}: not a file"));
    }
    if first.is_some() && last.is_some() && last < first {
        return Err("`--last` must not be before `--first`".to_string());
    }
    let output = output.unwrap_or_else(|| default_text_path(&input).to_string_lossy().into_owned());
    if output != "-" && Path::new(&output) == Path::new(&input) {
        return Err("output would overwrite the input".to_string());
    }
    if json && output == "-" {
        return Err("`--json` cannot be used with `--out -`".to_string());
    }
    let to_stdout = output == "-";
    let target = if to_stdout {
        temp_text_path()
    } else {
        PathBuf::from(&output)
    };
    let script = std::env::var_os("RHEO_PDF_SCRIPT")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root().join("scripts/pdf-to-text.sh"));
    if !script.is_file() {
        return Err(format!(
            "PDF script not found: {} (set RHEO_PDF_SCRIPT)",
            script.display()
        ));
    }
    let target_existed = target.exists();

    let mut command = Command::new("bash");
    command
        .arg(&script)
        .arg("--output")
        .arg(&target)
        .stderr(Stdio::inherit());
    if let Some(first) = first {
        command.arg("--first").arg(first.to_string());
    }
    if let Some(last) = last {
        command.arg("--last").arg(last.to_string());
    }
    command.arg("--engine").arg(&engine);
    if let Some(dpi) = dpi {
        command.arg("--dpi").arg(dpi.to_string());
    }
    if let Some(lang) = &lang {
        command.arg("--lang").arg(lang);
    }
    if let Some(psm) = psm {
        command.arg("--psm").arg(psm.to_string());
    }
    if force_ocr {
        command.arg("--force-ocr");
    }
    command.arg(&input);

    if to_stdout {
        command.stdout(Stdio::null());
        let status = command
            .status()
            .map_err(|error| format!("pdf-to-text.sh: {error}"))?;
        if !status.success() {
            let _ = std::fs::remove_file(&target);
            return Err(format!("pdf-to-text.sh failed with {status}"));
        }
        let bytes = match std::fs::read(&target) {
            Ok(bytes) => bytes,
            Err(error) => {
                let _ = std::fs::remove_file(&target);
                return Err(format!("{}: {error}", target.display()));
            }
        };
        let _ = std::fs::remove_file(&target);
        let mut stdout = std::io::stdout().lock();
        stdout
            .write_all(&bytes)
            .map_err(|error| format!("stdout: {error}"))?;
        stdout.flush().map_err(|error| format!("stdout: {error}"))?;
        return Ok(ExitCode::SUCCESS);
    }

    if json {
        command.stdout(Stdio::piped());
        let result = command
            .output()
            .map_err(|error| format!("pdf-to-text.sh: {error}"))?;
        if !result.status.success() {
            let error = format!("pdf-to-text.sh failed with {}", result.status);
            if !target_existed {
                let _ = std::fs::remove_file(&target);
            }
            println!(
                "{}",
                Json::object(vec![
                    ("ok", Json::Bool(false)),
                    ("input", Json::string(&input)),
                    ("error", Json::string(error)),
                ])
                .render()
            );
            return Ok(ExitCode::from(3));
        }
        if !target.exists() {
            return Err(format!(
                "pdf-to-text.sh reported success but wrote no output: {}",
                target.display()
            ));
        }
        let report = String::from_utf8_lossy(&result.stdout).trim().to_string();
        let bytes = std::fs::metadata(&target)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
        println!(
            "{}",
            Json::object(vec![
                ("ok", Json::Bool(true)),
                ("input", Json::string(&input)),
                ("output", Json::string(&output)),
                ("bytes", Json::number(bytes)),
                ("first", first.map_or(Json::Null, Json::number)),
                ("last", last.map_or(Json::Null, Json::number)),
                ("engine", Json::string(&engine)),
                ("report", Json::string(report)),
            ])
            .render()
        );
        return Ok(ExitCode::SUCCESS);
    }

    let status = command
        .status()
        .map_err(|error| format!("pdf-to-text.sh: {error}"))?;
    if !status.success() {
        if !target_existed {
            let _ = std::fs::remove_file(&target);
        }
        return Err(format!("pdf-to-text.sh failed with {status}"));
    }
    if !target.exists() {
        return Err(format!(
            "pdf-to-text.sh reported success but wrote no output: {}",
            target.display()
        ));
    }
    Ok(ExitCode::SUCCESS)
}

fn print_pdf_help() {
    print!(
        r#"usage: rheo-llm pdf <file.pdf> [options]

Extract page-marked text with scripts/pdf-to-text.sh. A PDF with a text layer
uses pdftotext; an image-only scan uses Tesseract.

options:
  -o, --out FILE   Output text (default: <input>.txt); `-` prints to stdout
      --first N     First PDF page, 1-based
      --last N      Last PDF page, 1-based
      --engine E    auto | text | tesseract | easyocr (default: auto)
      --dpi N       OCR render resolution (default: 300)
      --lang L      OCR language (default: eng)
      --psm N       Tesseract page segmentation mode (default: 3)
      --force-ocr   Ignore an existing text layer
      --json        Report output path, bytes, and script summary
  -h, --help        Show this help

environment:
  RHEO_PDF_SCRIPT   Alternate pdf-to-text.sh

dependencies:
  poppler (pdfinfo, pdftotext, pdftoppm), tesseract + tesseract-data-eng;
  easyocr is optional.

The output is page-marked text, not .rhl. Encode the relevant pages with a
lexicon and schema before querying.
"#
    );
}

fn print_help() {
    println!(
        "rheo-llm {} — exact, provenance-native reasoning over a discourse complex",
        env!("CARGO_PKG_VERSION")
    );
    print!(
        r#"
Usage:
  rheo-llm <file.rhl> -p "<query>" [-p "<query>" ...] [--json] [--proof]
  rheo-llm <file.rhl> --stats [--json]
  rheo-llm <file.rhl>
  rheo-llm ask <document> "<question>" [-p "<question>" ...] [options]
  rheo-llm add <file|folder> [--name <alias>]  add a file or link a folder
  rheo-llm ls [--index] [--json]           list the library; --index rebuilds the ledger
  rheo-llm rm <name>                       remove an entry (folder contents untouched)
  rheo-llm ledger [add <name>|reindex]     build/refresh the BM25 ledger cache
  rheo-llm -p "create a folder called test ..."  action plan; approve, then run
  rheo-llm <document.pdf> -p "<question>"   same as ask; extracts and caches
  rheo-llm -p "<question> ./book.pdf"       a document named in the prompt
  rheo-llm pdf <file.pdf> [options]
  rheo-llm audit <file.rhl> [--json]
  rheo-llm branch <file.rhl> --assume "<atom>" [--span <src>] -p "<query>"
  rheo-llm retract <file.rhl> --span <src> [-p "<query>"] [--audit] [--json]
  rheo-llm rheom <file.rhl> [-o <file.rheom>] [--json]
  rheo-llm check <file.rheom> [--json]
  rheo-llm check-reader <cert> --text <document> [--rebuild [--profile DIR] [--wordnet DIR] [--roster TSV]] [--json]
  rheo-llm check-answer <answer.json> --source <document> --profile DIR [--cache-dir DIR] [--json]
  rheo-llm undo [--root DIR] [--session ID] [--json]
  rheo-llm check-ledger --root DIR --plan ID
  rheo-llm ask --root DIR "Fix the failing request" [--repro "<cmd>"] [--lsp auto|rust|go|python|typescript|none] [--sarif FILE|-] [--trace FILE] [--session ID]
  rheo-llm check-scope <cert> [--scope <dir|glob>] [--json]
  rheo-llm branch-report <document> --retract <atom> --query-atom <atom> [--out <file>] [--yes]
  rheo-llm plan <file.rhl> --goal <name> [--max-depth <n>]
  rheo-llm fold <file.rhl> [--predicate <pred>]
  rheo-llm simplify <file.rhl> [-p "<query>"] [--json]
  rheo-llm numbers <document> [--json]      numeric contradictions, sections that carry them
  rheo-llm join <document> --constants <file.rs> --map <file.tsv> [--json]
  rheo-llm prose-rename --text <doc> --substitute OLD=NEW [--roster TSV] [--json]
  rheo-llm modality-check [--spec <file>] [--map <tsv>] [--root <dir>] [--json]
  rheo-llm policy-check [--policy <file>] [--manifest <file>] [--root <dir>] [--structural] [--public-tested] [--json]
  rheo-llm serve <start|stop|status|run> [--bind ADDR] [--root DIR]
  rheo-llm help [command]
  rheo-llm --version

Commands:
  (default)   answer queries from a .rhl program; variables bind in one scan
  ask         cited questions over a document: rows and proof, or unknown
  add         add a file or link a folder into the global library
  ls          list the global library; --index rebuilds the BM25 ledger
  rm          remove a library entry (folder contents stay untouched)
  ledger      build or refresh the global BM25 ledger cache
  pdf         extract page-marked text from a PDF (poppler/tesseract)
  audit       verify the proof DAG and scan contradictions
  branch      answer under a hypothesis
  retract     remove a source span and re-derive
  rheom       write a .rheom certificate
  check       verify a .rheom certificate independently
  plan        plan actions from a catalog
  fold        render the fold view
  simplify    classify .rhl rules or extract a minimal query-scoped core
  numbers     numeric contradictions in a document, and the sections that carry them
  join        compare document quantities to Rust constants through a declared map
  serve       OpenAI-compatible chat + MCP tools/resources on a local port

Plugins:
  calc        exact arithmetic and unit conversion
  math-lp     exact arithmetic, units, and LP (rheo-read)
  lsp         rust-analyzer symbols, docs, rename, and formatting
  agent       action plans (approve sequential bash) + bash --help/man lookup

Options:
  -p <query>     answer a query; `?var` binds in one indexed scan; repeatable
  --document <file>  the one document in scope for an unnamed construction source
  --as-of <span> answer at a discourse span
  --stats        print fact, rule, timing, and hash counts
  --json         machine-readable output; ask emits status, reason, and rows
  --no-verify    skip the post-edit `cargo check` gate
  --test <cmd>   run a behavior test after the plan; a failure is a counterexample
  --session ID   plan/undo session (default `RHEO_SESSION` or `default`)
  --allow-unsandboxed  run action commands without bwrap (explicit opt-out)
  --what-if A    ask: retract `<event-id>=false` or derive `auto` from a prompt
  --proof        include rendered proofs in JSON output
  --minimal      minimize proofs by support deletion and verify irreducibility
  --say          emit a cited sentence from a proven atom
  --lexicon      phrase lexicon for --say (requires --say)
  --predicate    fold view: select a head predicate
  --goal         plan goal name
  --max-depth    plan search bound
  --assume       branch assumption (ground atom)
  --span         source label for the assumption or retraction
  -o <path>      write the .rheom snapshot or PDF text
  --             end options for the default and pdf commands
  -h, --help     show this help
  --version      print version

`rheo` is the short alias for `rheo-llm`, from the same checkout.

Examples:
  ./rheo-llm tests/gold/dzogchen-inner.rhl \
      -p "holds(s_inner, c_ati_quintessence)"
  ./rheo-llm tests/gold/dzogchen-inner.rhl \
      -p "holds(s_inner, c_ati_quintessence)" --json --proof
  ./rheo-llm examples/sign.rhl -p "sign(bob, treaty)" -p "sign(alice, treaty)"
  ./rheo-llm examples/sign.rhl --stats
  ./rheo-llm rheom examples/sign.rhl -o /tmp/sign.rheom
  ./rheo-llm check /tmp/sign.rheom --json
  ./rheo-llm ask book.pdf "who are the main characters and who died by the end?"
  ./rheo-llm -p "who died by the end?" book.pdf   # ask, extracting once
  ./rheo-llm -p "./book.pdf who was luke?"         # document in the prompt
  ./rheo-llm ask book.txt "If Mipham had not summarized X, who would summarize it?"
  ./rheo-llm pdf book.pdf --first 14 --last 26 --out book.txt
  ./rheo-llm pdf book.pdf --first 1 --last 1 --out -   # text to stdout

PDF:
  A `.pdf` argument, or a document path inside the prompt (`./book.pdf who was
  luke?` or `Use the file: book.pdf`), is routed to `ask`, which extracts
  page-marked text once into the cache and then answers; `--refresh`
  re-extracts. `pdf` alone delegates to scripts/pdf-to-text.sh and prints
  page-marked text, not .rhl. Encode the relevant pages with a lexicon and
  schema before querying. A missing script or OCR dependency is an explicit
  error.

Environment:
  RHEO_LLM_BIN       run this binary instead of cargo
  RHEO_LLM_RELEASE   set to 1 to build and run with --release
  RHEO_PDF_SCRIPT    alternate pdf-to-text.sh

Exit codes: 0 proven/valid, 1 unknown, 2 contradiction, 3 error.
"#
    );
}

#[cfg(test)]
mod tests {
    use super::routes_to_ask;

    #[test]
    fn a_document_argument_is_a_reading_task_not_a_program() {
        let path = std::env::temp_dir().join(format!("rheo-pdf-{}.pdf", std::process::id()));
        std::fs::write(&path, b"%PDF-1.4").expect("write");
        assert!(routes_to_ask(&[path.display().to_string()]));
        assert!(!routes_to_ask(&["who died.pdf".to_string()]));
        assert!(!routes_to_ask(&["book.rhl".to_string()]));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_prompt_can_name_its_document() {
        let path = std::env::temp_dir().join(format!("rheo-docq-{}.txt", std::process::id()));
        std::fs::write(&path, "text").expect("write");
        let bare = format!("{} who was luke?", path.display());
        assert!(routes_to_ask(&["-p".to_string(), bare]));
        let marked = format!("who was luke? Use the file: {}", path.display());
        assert!(routes_to_ask(&["-p".to_string(), marked]));
        // With no document, routing depends on whether the global library has
        // entries; only assert the empty-library case.
        if !crate::library::has_books() {
            assert!(!routes_to_ask(&[
                "-p".to_string(),
                "who was luke?".to_string()
            ]));
        }
        let _ = std::fs::remove_file(path);
    }
}
