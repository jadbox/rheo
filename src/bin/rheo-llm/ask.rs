//! `rheo-llm ask`: a cited narrative question surface.
//!
//! This is a pilot, not a general reader. It supports the entity and event
//! questions declared by a document profile. Every row carries a page or a
//! method. The answer is a table plus caveats, not a free-form paragraph.

use rheo_reason::candidates::{
    Attestation, Candidate, CandidateSource, GateDecision, gate, normalize,
};
use rheo_reason::json::Json;
use rheo_reason::realize::realize_answer;
use rheo_reason::translator::Lexicon;
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const DEFAULT_LIMIT: usize = 8;

#[derive(Clone, PartialEq, Eq)]
enum Query {
    Entities,
    Events(String),
}

struct Options {
    document: String,
    question: String,
    profile: Option<String>,
    limit: Option<usize>,
    json: bool,
    explain: bool,
    refresh: bool,
    cache_dir: Option<String>,
    lexicon: Option<String>,
    through_page: Option<usize>,
    through_scope: Option<String>,
    against: Option<String>,
}

struct Entity {
    id: String,
    display: String,
    aliases: Vec<Vec<String>>,
}

struct EntityRow {
    id: String,
    display: String,
    mentions: usize,
}

struct EventRow {
    id: String,
    event: String,
    display: String,
    page: usize,
    quote: String,
    sentence: String,
    scene: String,
    order: usize,
}

struct VerifiedEvent {
    id: String,
    event: String,
    display: String,
    page: usize,
    quote: String,
    sentence: String,
}

#[derive(Clone)]
struct Scene {
    id: String,
    order: usize,
    start: usize,
    end: usize,
}

struct Page {
    number: usize,
    text: String,
}

struct Scope {
    end_page: usize,
    end_scope: Option<String>,
    admitted: usize,
    refused: usize,
    out_of_scope: usize,
}

struct ProfileIntent {
    id: String,
    phrases: Vec<String>,
    target: String,
}

struct Profile {
    dir: PathBuf,
    title: String,
    match_text: String,
    entities: PathBuf,
    events: Option<PathBuf>,
    scopes: Option<PathBuf>,
    narrative: Option<PathBuf>,
    salience: String,
    limit: usize,
    entity_label: String,
    event_label: String,
    intersection_label: String,
    intents: Vec<ProfileIntent>,
    event_cues: BTreeMap<String, BTreeSet<String>>,
}

struct Answer<'a> {
    options: &'a Options,
    queries: &'a [Query],
    profile: &'a Profile,
    entity_rows: &'a [EntityRow],
    event_rows: &'a [EventRow],
    intersection: &'a [&'a EventRow],
    candidates: &'a [Candidate],
    scope: &'a Scope,
    validation: Option<&'a str>,
}

pub(crate) fn ask_command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    let options = parse_options(args)?;
    if Path::new(&options.document)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rhl"))
    {
        return ask_claims(&options);
    }
    let text = load_document(
        &options.document,
        options.cache_dir.as_deref(),
        options.refresh,
    )?;
    let pages = parse_pages(&text);
    if pages.is_empty() {
        return Err(format!("{}: no text pages", options.document));
    }
    let full_text = pages
        .iter()
        .map(|page| page.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let title = full_text
        .chars()
        .take(6000)
        .collect::<String>()
        .to_lowercase();
    let profile = load_profile(options.profile.as_deref(), &title)?;
    let entities = load_entities(&profile.entities)?;
    if entities.is_empty() {
        return Err(format!("{}: no entities", profile.entities.display()));
    }
    let entity_map: BTreeMap<String, &Entity> = entities
        .iter()
        .map(|entity| (entity.id.clone(), entity))
        .collect();
    let alias_index = build_aliases(&entities);

    let scenes = profile
        .scopes
        .as_ref()
        .map(|path| load_scenes(path))
        .transpose()?;
    let last_page = pages.iter().map(|page| page.number).max().unwrap_or(1);
    let end_page = determine_end_page(&options, scenes.as_deref(), last_page)?;
    let end_scope = scenes
        .as_deref()
        .and_then(|scenes| scene_for_page(scenes, end_page))
        .map(|scene| scene.id.clone());

    let queries = match parse_plan(&profile, &options.question) {
        Ok(queries) => queries,
        Err(message) => {
            println!("{message}");
            return Ok(ExitCode::from(1));
        }
    };
    let wants_entities = queries.iter().any(|query| matches!(query, Query::Entities));
    let event_types: Vec<String> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Events(event) => Some(event.clone()),
            Query::Entities => None,
        })
        .collect();

    let mut event_rows = Vec::new();
    let mut refused = Vec::new();
    let mut out_of_scope = 0usize;
    if !event_types.is_empty() {
        let events_path = profile
            .events
            .as_ref()
            .ok_or_else(|| format!("profile `{}` has no event table", profile.title))?;
        let attestations = load_events(events_path, &entity_map)?;
        for event in &event_types {
            if !attestations
                .iter()
                .any(|attestation| &attestation.event == event)
            {
                return Err(format!(
                    "profile `{}` has no attestations for event `{event}`",
                    profile.title
                ));
            }
        }
        let verified = verify_events(&pages, &attestations, &entity_map)?;
        let mut candidates = Vec::new();
        for event in &verified {
            candidates.push(Candidate {
                id: event.id.clone(),
                event: event.event.clone(),
                display: event.display.clone(),
                page: event.page,
                sentence: event.sentence.clone(),
                source: CandidateSource::Attestation,
                evidence: event.quote.clone(),
            });
        }
        candidates.extend(event_candidates(
            &pages,
            &alias_index,
            &entity_map,
            &profile.event_cues,
            &event_types,
        ));
        let (admitted, refused_candidates, scope_refused) = gate_events(
            candidates,
            &attestations,
            scenes.as_deref(),
            end_page,
            &event_types,
        );
        event_rows = admitted;
        refused = refused_candidates;
        out_of_scope = scope_refused;
    }

    let limit = options.limit.unwrap_or(profile.limit);
    if limit == 0 {
        return Err("`--limit` requires a positive number".to_string());
    }
    let tokens = tokens(&full_text);
    let counts = mention_counts(&tokens, &alias_index);
    let mut all_entity_rows: Vec<EntityRow> = counts
        .iter()
        .filter_map(|(id, count)| {
            let entity = entity_map.get(id)?;
            Some(EntityRow {
                id: id.clone(),
                display: entity.display.clone(),
                mentions: *count,
            })
        })
        .collect();
    all_entity_rows.sort_by(|left, right| {
        right
            .mentions
            .cmp(&left.mentions)
            .then_with(|| left.display.cmp(&right.display))
    });
    let entity_rows = if wants_entities {
        &all_entity_rows[..limit.min(all_entity_rows.len())]
    } else {
        &[]
    };

    let intersection: Vec<&EventRow> = if wants_entities {
        event_rows
            .iter()
            .filter(|event| entity_rows.iter().any(|entity| entity.id == event.id))
            .collect()
    } else {
        Vec::new()
    };

    let scope = Scope {
        end_page,
        end_scope,
        admitted: event_rows.len(),
        refused: refused.len(),
        out_of_scope,
    };
    let against = options
        .against
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| profile.narrative.clone());
    let validation = if let Some(path) = against {
        validate_narrative(
            &path,
            &all_entity_rows,
            &entities,
            &event_rows,
            scenes.as_deref(),
            &scope,
            &event_types,
        )?;
        Some("ok".to_string())
    } else {
        None
    };
    let answer = Answer {
        options: &options,
        queries: &queries,
        profile: &profile,
        entity_rows,
        event_rows: &event_rows,
        intersection: &intersection,
        candidates: &refused,
        scope: &scope,
        validation: validation.as_deref(),
    };
    if options.json {
        print_json(&answer);
    } else {
        print_text(&answer);
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut document: Option<String> = None;
    let mut question: Vec<String> = Vec::new();
    let mut profile: Option<String> = None;
    let mut limit: Option<usize> = None;
    let mut json = false;
    let mut explain = false;
    let mut refresh = false;
    let mut cache_dir: Option<String> = None;
    let mut lexicon: Option<String> = None;
    let mut through_page: Option<usize> = None;
    let mut through_scope: Option<String> = None;
    let mut against: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--profile" => {
                profile = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--profile` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--limit" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--limit` requires a number".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "`--limit` requires a positive number".to_string())?;
                if parsed == 0 {
                    return Err("`--limit` requires a positive number".to_string());
                }
                limit = Some(parsed);
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--lexicon" => {
                lexicon = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--lexicon` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--through-page" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--through-page` requires a page number".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "`--through-page` requires a positive number".to_string())?;
                if parsed == 0 {
                    return Err("`--through-page` requires a positive number".to_string());
                }
                through_page = Some(parsed);
                index += 2;
            }
            "--through-scope" => {
                through_scope = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--through-scope` requires a scope id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--against" => {
                against = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--against` requires a narrative .rhl".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--explain" => {
                explain = true;
                index += 1;
            }
            "--refresh" => {
                refresh = true;
                index += 1;
            }
            "--" => {
                for value in args.iter().skip(index + 1) {
                    push_positional(&mut document, &mut question, value)?;
                }
                break;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                push_positional(&mut document, &mut question, value)?;
                index += 1;
            }
        }
    }
    if through_page.is_some() && through_scope.is_some() {
        return Err("`--through-page` and `--through-scope` are mutually exclusive".to_string());
    }
    let document = document.ok_or_else(|| "`ask` requires a document; see --help".to_string())?;
    let question = question.join(" ");
    if question.trim().is_empty() {
        return Err("`ask` requires a question; see --help".to_string());
    }
    Ok(Options {
        document,
        question,
        profile,
        limit,
        json,
        explain,
        refresh,
        cache_dir,
        lexicon,
        through_page,
        through_scope,
        against,
    })
}

fn push_positional(
    document: &mut Option<String>,
    question: &mut Vec<String>,
    value: &str,
) -> Result<(), String> {
    if document.is_none() {
        *document = Some(value.to_string());
    } else {
        question.push(value.to_string());
    }
    Ok(())
}

fn parse_plan(profile: &Profile, question: &str) -> Result<Vec<Query>, String> {
    let lower = question.to_lowercase();
    let mut queries = Vec::new();
    for intent in &profile.intents {
        if !intent
            .phrases
            .iter()
            .any(|phrase| lower.contains(&phrase.to_lowercase()))
        {
            continue;
        }
        let query = match intent.target.as_str() {
            "entities:salience" => Query::Entities,
            target if target.starts_with("events:") => {
                let event = target.trim_start_matches("events:").to_string();
                if !profile.event_cues.contains_key(&event) {
                    return Err(format!(
                        "profile `{}` intent `{}` names unknown event `{event}`",
                        profile.title, intent.id
                    ));
                }
                Query::Events(event)
            }
            target => {
                return Err(format!(
                    "profile `{}` intent `{}` has unknown target `{target}`",
                    profile.title, intent.id
                ));
            }
        };
        if !queries.contains(&query) {
            queries.push(query);
        }
    }
    if queries.is_empty() {
        let mut message = format!("profile `{}` can answer:", profile.title);
        for intent in &profile.intents {
            message.push_str(&format!("\n  {}: {}", intent.id, intent.phrases.join(", ")));
        }
        return Err(message);
    }
    Ok(queries)
}

fn load_profile(explicit: Option<&str>, title: &str) -> Result<Profile, String> {
    if let Some(dir) = explicit {
        return load_profile_dir(Path::new(dir));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpora/profiles");
    let entries = fs::read_dir(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let mut matches = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        if !entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            continue;
        }
        let dir = entry.path();
        if !dir.join("profile.tsv").is_file() {
            continue;
        }
        let profile = load_profile_dir(&dir)?;
        if title.contains(&profile.match_text) {
            matches.push(profile);
        }
    }
    match matches.len() {
        0 => Err("no profile matched this document; pass `--profile <dir>`".to_string()),
        1 => Ok(matches.remove(0)),
        _ => Err("multiple profiles matched; pass `--profile <dir>`".to_string()),
    }
}

fn load_profile_dir(dir: &Path) -> Result<Profile, String> {
    let path = dir.join("profile.tsv");
    let input =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut title = None;
    let mut match_text = None;
    let mut entities = None;
    let mut events = None;
    let mut scopes = None;
    let mut narrative = None;
    let mut salience = "mentions".to_string();
    let mut limit = DEFAULT_LIMIT;
    let mut entity_label = "entities".to_string();
    let mut event_label = "events".to_string();
    let mut intersection_label = "in both".to_string();
    let mut intents = Vec::new();
    let mut event_cues: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        let line_no = index + 1;
        match fields.first().copied() {
            Some("title") if fields.len() == 2 => title = Some(fields[1].to_string()),
            Some("match") if fields.len() == 2 => {
                match_text = Some(fields[1].to_lowercase());
            }
            Some("entities") if fields.len() == 2 => {
                entities = Some(resolve_path(dir, fields[1]));
            }
            Some("events") if fields.len() == 2 => {
                events = Some(resolve_path(dir, fields[1]));
            }
            Some("scopes") if fields.len() == 2 => {
                scopes = Some(resolve_path(dir, fields[1]));
            }
            Some("narrative") if fields.len() == 2 => {
                narrative = Some(resolve_path(dir, fields[1]));
            }
            Some("salience") if fields.len() == 2 => salience = fields[1].to_string(),
            Some("limit") if fields.len() == 2 => {
                limit = fields[1]
                    .parse()
                    .map_err(|_| format!("{}:{line_no}: invalid limit", path.display()))?;
                if limit == 0 {
                    return Err(format!(
                        "{}:{line_no}: limit must be positive",
                        path.display()
                    ));
                }
            }
            Some("entity_label") if fields.len() == 2 => entity_label = fields[1].to_string(),
            Some("event_label") if fields.len() == 2 => event_label = fields[1].to_string(),
            Some("intersection_label") if fields.len() == 2 => {
                intersection_label = fields[1].to_string();
            }
            Some("intent") if fields.len() == 4 => {
                let phrases = fields[2]
                    .split('|')
                    .map(|phrase| phrase.trim().to_string())
                    .filter(|phrase| !phrase.is_empty())
                    .collect::<Vec<_>>();
                if fields[1].is_empty() || phrases.is_empty() || fields[3].is_empty() {
                    return Err(format!("{}:{line_no}: invalid intent", path.display()));
                }
                intents.push(ProfileIntent {
                    id: fields[1].to_string(),
                    phrases,
                    target: fields[3].to_string(),
                });
            }
            Some("event") if fields.len() == 3 => {
                let cues = fields[2]
                    .split('|')
                    .flat_map(tokens)
                    .collect::<BTreeSet<_>>();
                if fields[1].is_empty() || cues.is_empty() {
                    return Err(format!("{}:{line_no}: invalid event cues", path.display()));
                }
                event_cues.insert(fields[1].to_string(), cues);
            }
            Some(key) => {
                return Err(format!(
                    "{}:{line_no}: unknown or malformed profile key `{key}`",
                    path.display()
                ));
            }
            None => {}
        }
    }
    let title = title.unwrap_or_else(|| {
        dir.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("profile")
            .to_string()
    });
    let match_text = match_text.ok_or_else(|| format!("{}: missing `match`", path.display()))?;
    let entities = entities.ok_or_else(|| format!("{}: missing `entities`", path.display()))?;
    if salience != "mentions" {
        return Err(format!(
            "{}: unsupported salience `{salience}`; expected mentions",
            path.display()
        ));
    }
    for intent in &intents {
        if let Some(event) = intent.target.strip_prefix("events:") {
            if !event_cues.contains_key(event) {
                return Err(format!(
                    "{}: intent `{}` names unknown event `{event}`",
                    path.display(),
                    intent.id
                ));
            }
        } else if intent.target != "entities:salience" {
            return Err(format!(
                "{}: intent `{}` has unknown target `{}`",
                path.display(),
                intent.id,
                intent.target
            ));
        }
    }
    Ok(Profile {
        dir: dir.to_path_buf(),
        title,
        match_text,
        entities,
        events,
        scopes,
        narrative,
        salience,
        limit,
        entity_label,
        event_label,
        intersection_label,
        intents,
        event_cues,
    })
}

fn resolve_path(dir: &Path, value: &str) -> PathBuf {
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        dir.join(path)
    }
}

fn print_help() {
    print!(
        r#"usage: rheo-llm ask <document.pdf|.txt|.rhl> "<question>" [options]

The document profile defines the supported questions, entities, events,
salience method, scope table, and labels. The CLI does not hard-code "main" or
"death".

Options:
      --profile DIR      Profile directory (default: auto-detect by title)
      --against FILE     Validate the answer against a narrative .rhl
      --limit N          Entity proxy size (default: profile limit)
      --through-page N   Scope events through this page
      --through-scope ID Scope events through this profile scope
      --json             Machine-readable rows
      --explain          Show profile, method, gate counts, refused candidates
      --refresh          Re-extract a PDF; ignore the text cache
      --cache-dir DIR    PDF text cache (default: XDG cache)
      --lexicon FILE     Lexicon for claims mode (.rhl input)
  -h, --help             Show this help

Profiles:
  corpora/profiles/<name>/profile.tsv
  A profile names its entities, events, scopes, labels, intents, and event cues.
  Children of Dune is auto-detected; other documents need --profile.

The answer is a cited table plus caveats. Entity rankings use the profile's
declared salience proxy. Events are admitted only by source attestation;
absence is not evidence of absence.
"#
    );
}

enum ClaimsIntent {
    All,
    About(String),
}

fn ask_claims(options: &Options) -> Result<ExitCode, String> {
    let lexicon_path = options
        .lexicon
        .as_ref()
        .ok_or_else(|| "claims mode requires `--lexicon <file.lex>`".to_string())?;
    let intent = match parse_claims_intent(&options.question) {
        Ok(intent) => intent,
        Err(message) => {
            println!("{message}");
            return Ok(ExitCode::from(1));
        }
    };
    let input = fs::read_to_string(&options.document)
        .map_err(|error| format!("{}: {error}", options.document))?;
    let program =
        parse_program(&input).map_err(|error| format!("{}: {error}", options.document))?;
    let knowledge = evaluate(&program)?;
    let lexicon_input =
        fs::read_to_string(lexicon_path).map_err(|error| format!("{lexicon_path}: {error}"))?;
    let lexicon =
        Lexicon::parse(&lexicon_input).map_err(|error| format!("{lexicon_path}: {error}"))?;

    let mut rows = Vec::new();
    for (atom, support) in knowledge.complex.iter() {
        if atom.pred != "asserts" || atom.args.len() != 2 {
            continue;
        }
        let sentence = match realize_answer(&lexicon, &knowledge, atom, usize::MAX) {
            Ok(Some(sentence)) => sentence,
            Ok(None) => {
                return Err(format!("no proof sentence for `{}`", atom.key()));
            }
            Err(error) => {
                return Err(format!("{}: {error}", atom.key()));
            }
        };
        if let ClaimsIntent::About(term) = &intent
            && !sentence.text.to_lowercase().contains(&term.to_lowercase())
        {
            continue;
        }
        let span = support
            .spans
            .first()
            .map(|span| span.source.to_string())
            .unwrap_or_default();
        rows.push((sentence.text, span));
    }
    rows.sort();
    if rows.is_empty() {
        println!("no claims matched `{}`", options.question);
        return Ok(ExitCode::from(1));
    }

    if options.json {
        let items = rows
            .iter()
            .map(|(claim, span)| {
                Json::object(vec![
                    ("claim", Json::string(claim)),
                    ("span", Json::string(span)),
                    ("status", Json::string("observed")),
                ])
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                ("document", Json::string(&options.document)),
                ("question", Json::string(&options.question)),
                ("plan", Json::Array(vec![Json::string("claims")])),
                ("claims", Json::Array(items)),
                (
                    "method",
                    Json::string("engine facts + lexicon phrases + source spans"),
                ),
            ])
            .render()
        );
    } else {
        println!("question: {}", options.question);
        println!("plan: claims (source-attested)");
        if options.explain {
            println!("method: engine `asserts` facts + lexicon phrases + source spans");
        }
        println!("\nclaims:");
        for (claim, span) in &rows {
            println!("  - {claim}  [@src(\"{span}\")]");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_claims_intent(question: &str) -> Result<ClaimsIntent, String> {
    let lower = question.to_lowercase();
    if let Some(index) = lower.find("about ") {
        let term = question[index + 6..]
            .trim()
            .trim_end_matches(['?', '.', '!'])
            .trim()
            .to_string();
        if term.is_empty() {
            return Err("`about` needs a term".to_string());
        }
        return Ok(ClaimsIntent::About(term));
    }
    if lower.contains("claim") || lower.contains("assert") {
        return Ok(ClaimsIntent::All);
    }
    Err("I can answer:\n  what are the main claims?\n  what does it say about <term>?".to_string())
}

fn load_document(path: &str, cache_dir: Option<&str>, refresh: bool) -> Result<String, String> {
    let source = Path::new(path);
    if !source.is_file() {
        return Err(format!("{path}: not a file"));
    }
    let is_pdf = source
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    if !is_pdf {
        return fs::read_to_string(source).map_err(|error| format!("{path}: {error}"));
    }

    let cache = cache_dir
        .map(PathBuf::from)
        .unwrap_or_else(default_cache_dir);
    fs::create_dir_all(&cache).map_err(|error| format!("{}: {error}", cache.display()))?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("document");
    let stem = sanitize(stem);
    let key = file_key(source)?;
    let output = cache.join(format!("{stem}-{key:016x}.txt"));
    if output.is_file() && !refresh {
        eprintln!("cache: {}", output.display());
    } else {
        let script = pdf_script_path();
        if !script.is_file() {
            return Err(format!(
                "PDF script not found: {} (set RHEO_PDF_SCRIPT)",
                script.display()
            ));
        }
        eprintln!("extracting: {path}");
        let status = Command::new("bash")
            .arg(&script)
            .arg("--output")
            .arg(&output)
            .arg(source)
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .status()
            .map_err(|error| format!("pdf-to-text.sh: {error}"))?;
        if !status.success() {
            return Err(format!("pdf-to-text.sh failed with {status}"));
        }
        eprintln!("cache: {}", output.display());
    }
    fs::read_to_string(&output).map_err(|error| format!("{}: {error}", output.display()))
}

fn default_cache_dir() -> PathBuf {
    if let Some(cache) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(cache).join("rheo-llm");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".cache/rheo-llm");
    }
    std::env::temp_dir().join("rheo-llm-cache")
}

fn pdf_script_path() -> PathBuf {
    std::env::var_os("RHEO_PDF_SCRIPT")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/pdf-to-text.sh"))
}

fn sanitize(value: &str) -> String {
    let value: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let value = value.trim_matches('_');
    if value.is_empty() {
        "document".to_string()
    } else {
        value.to_string()
    }
}

fn file_key(path: &Path) -> Result<u64, String> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    canonical.hash(&mut hasher);
    if let Ok(metadata) = fs::metadata(path) {
        metadata.len().hash(&mut hasher);
        if let Ok(modified) = metadata.modified()
            && let Ok(duration) = modified.duration_since(std::time::UNIX_EPOCH)
        {
            duration.as_nanos().hash(&mut hasher);
        }
    }
    Ok(hasher.finish())
}

fn parse_pages(text: &str) -> Vec<Page> {
    let mut pages = Vec::new();
    let mut next = 1usize;
    for chunk in text.split('\u{c}') {
        let chunk = chunk.trim_start_matches('\n');
        let (number, body) = match chunk.strip_prefix("=== page ") {
            Some(rest) => match rest.find(" ===") {
                Some(end) => {
                    let number = rest[..end].trim().parse().unwrap_or(next);
                    (number, &rest[end + 4..])
                }
                None => (next, chunk),
            },
            None => (next, chunk),
        };
        let body = body
            .lines()
            .filter(|line| !line.trim_start().starts_with("file:///"))
            .collect::<Vec<_>>()
            .join("\n");
        if !body.trim().is_empty() {
            pages.push(Page { number, text: body });
            next = number + 1;
        }
    }
    pages
}

fn load_entities(path: &Path) -> Result<Vec<Entity>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut entities = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!(
                "{}:{}: expected id, display name, aliases",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        let display = fields[1].trim();
        if id.is_empty() || display.is_empty() {
            return Err(format!(
                "{}:{}: empty entity id or display name",
                path.display(),
                index + 1
            ));
        }
        if !seen.insert(id.to_string()) {
            return Err(format!(
                "{}:{}: duplicate entity `{id}`",
                path.display(),
                index + 1
            ));
        }
        let mut aliases = Vec::new();
        for alias in fields[2].split('|') {
            let tokens = tokens(alias);
            if !tokens.is_empty() && !aliases.contains(&tokens) {
                aliases.push(tokens);
            }
        }
        if aliases.is_empty() {
            return Err(format!(
                "{}:{}: entity `{id}` has no alias",
                path.display(),
                index + 1
            ));
        }
        aliases.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        entities.push(Entity {
            id: id.to_string(),
            display: display.to_string(),
            aliases,
        });
    }
    Ok(entities)
}

fn build_aliases(entities: &[Entity]) -> Vec<(String, Vec<String>)> {
    let mut aliases = Vec::new();
    for entity in entities {
        for alias in &entity.aliases {
            aliases.push((entity.id.clone(), alias.clone()));
        }
    }
    aliases.sort_by(|left, right| {
        right
            .1
            .len()
            .cmp(&left.1.len())
            .then_with(|| left.0.cmp(&right.0))
            .then_with(|| left.1.cmp(&right.1))
    });
    aliases
}

fn mention_counts(tokens: &[String], aliases: &[(String, Vec<String>)]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut index = 0usize;
    while index < tokens.len() {
        let mut matched = false;
        for (id, alias) in aliases {
            if tokens[index..].starts_with(alias) {
                *counts.entry(id.clone()).or_insert(0) += 1;
                index += alias.len();
                matched = true;
                break;
            }
        }
        if !matched {
            index += 1;
        }
    }
    counts
}

fn load_events(
    path: &Path,
    entities: &BTreeMap<String, &Entity>,
) -> Result<Vec<Attestation>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut events = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!(
                "{}:{}: expected id, event, page, quote",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        let event = fields[1].trim();
        if !entities.contains_key(id) {
            return Err(format!(
                "{}:{}: unknown entity `{id}`",
                path.display(),
                index + 1
            ));
        }
        if event.is_empty() {
            return Err(format!(
                "{}:{}: empty event type",
                path.display(),
                index + 1
            ));
        }
        let page: usize = fields[2]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid page", path.display(), index + 1))?;
        let quote = fields[3].trim();
        if quote.is_empty() {
            return Err(format!(
                "{}:{}: empty event quote",
                path.display(),
                index + 1
            ));
        }
        events.push(Attestation {
            id: id.to_string(),
            event: event.to_string(),
            page,
            quote: quote.to_string(),
        });
    }
    Ok(events)
}

fn load_scenes(path: &Path) -> Result<Vec<Scene>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut scenes = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!(
                "{}:{}: expected scene, order, start page, end page",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        let order: usize = fields[1]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid scene order", path.display(), index + 1))?;
        let start: usize = fields[2]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid start page", path.display(), index + 1))?;
        let end: usize = fields[3]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid end page", path.display(), index + 1))?;
        if id.is_empty() || start == 0 || end < start {
            return Err(format!(
                "{}:{}: invalid scene bounds",
                path.display(),
                index + 1
            ));
        }
        if let Some(previous) = scenes.last() {
            let previous: &Scene = previous;
            if order <= previous.order || start <= previous.start {
                return Err(format!(
                    "{}:{}: scenes must be ordered and non-overlapping",
                    path.display(),
                    index + 1
                ));
            }
        }
        scenes.push(Scene {
            id: id.to_string(),
            order,
            start,
            end,
        });
    }
    if scenes.is_empty() {
        return Err(format!("{}: no scenes", path.display()));
    }
    Ok(scenes)
}

fn determine_end_page(
    options: &Options,
    scenes: Option<&[Scene]>,
    last_page: usize,
) -> Result<usize, String> {
    if let Some(page) = options.through_page {
        if page > last_page {
            return Err(format!(
                "`--through-page {page}` is beyond the document's last page {last_page}"
            ));
        }
        return Ok(page);
    }
    if let Some(id) = &options.through_scope {
        let scenes = scenes
            .ok_or_else(|| "`--through-scope` requires a profile with a scope table".to_string())?;
        let scene = scenes
            .iter()
            .find(|scene| &scene.id == id)
            .ok_or_else(|| format!("unknown scope `{id}`"))?;
        return Ok(scene.end);
    }
    Ok(scenes
        .and_then(|scenes| scenes.last())
        .map(|scene| scene.end)
        .unwrap_or(last_page))
}

#[allow(clippy::too_many_arguments)]
fn validate_narrative(
    path: &Path,
    entities: &[EntityRow],
    characters: &[Entity],
    event_rows: &[EventRow],
    scenes: Option<&[Scene]>,
    scope: &Scope,
    event_types: &[String],
) -> Result<(), String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let program = parse_program(&input).map_err(|error| format!("{}: {error}", path.display()))?;
    let knowledge = evaluate(&program)?;
    let mut roster = BTreeSet::new();
    let mut displays = BTreeMap::new();
    let mut mentions = BTreeMap::new();
    let mut scene_order = BTreeMap::new();
    let mut scene_pages = BTreeMap::new();
    let mut coverage = BTreeMap::new();
    let mut events: BTreeMap<String, (String, String, usize, String, usize, String)> =
        BTreeMap::new();
    for (atom, _) in knowledge.complex.iter() {
        match atom.pred.as_str() {
            "entity" if atom.args.len() == 1 => {
                roster.insert(atom.args[0].clone());
            }
            "display" if atom.args.len() == 2 => {
                displays.insert(atom.args[0].clone(), atom.args[1].clone());
            }
            "mention" if atom.args.len() == 2 => {
                let count = parse_count(&atom.args[1], path)?;
                mentions.insert(atom.args[0].clone(), count);
            }
            "scene" if atom.args.len() == 1 => {
                scene_order.entry(atom.args[0].clone()).or_insert(0);
            }
            "scene_order" if atom.args.len() == 2 => {
                let order = parse_count(&atom.args[1], path)?;
                scene_order.insert(atom.args[0].clone(), order);
            }
            "scene_pages" if atom.args.len() == 3 => {
                let start = parse_count(&atom.args[1], path)?;
                let end = parse_count(&atom.args[2], path)?;
                scene_pages.insert(atom.args[0].clone(), (start, end));
            }
            "event" if atom.args.len() == 1 => {
                events.entry(atom.args[0].clone()).or_insert_with(|| {
                    (
                        String::new(),
                        String::new(),
                        0,
                        String::new(),
                        0,
                        String::new(),
                    )
                });
            }
            "event_entity" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().0 = atom.args[1].clone();
            }
            "event_kind" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().1 = atom.args[1].clone();
            }
            "event_page" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().2 =
                    parse_count(&atom.args[1], path)?;
            }
            "event_scene" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().3 = atom.args[1].clone();
            }
            "event_order" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().4 =
                    parse_count(&atom.args[1], path)?;
            }
            "event_quote" if atom.args.len() == 2 => {
                events.entry(atom.args[0].clone()).or_default().5 = atom.args[1].clone();
            }
            "coverage" if atom.args.len() == 2 => {
                coverage.insert(atom.args[0].clone(), parse_count(&atom.args[1], path)?);
            }
            _ => {}
        }
    }

    expect_count(&coverage, "entity", characters.len(), path)?;
    expect_count(&coverage, "event", events.len(), path)?;
    if let Some(scenes) = scenes {
        expect_count(&coverage, "scene", scenes.len(), path)?;
    }
    if roster.len() != characters.len() {
        return Err(format!(
            "{}: roster has {} entities, profile has {}",
            path.display(),
            roster.len(),
            characters.len()
        ));
    }
    for character in characters {
        if !roster.contains(&character.id) {
            return Err(format!(
                "{}: roster is missing entity `{}`",
                path.display(),
                character.id
            ));
        }
        if displays.get(&character.id) != Some(&character.display) {
            return Err(format!(
                "{}: display mismatch for `{}`",
                path.display(),
                character.id
            ));
        }
        let expected = entities
            .iter()
            .find(|row| row.id == character.id)
            .map(|row| row.mentions)
            .unwrap_or(0);
        let actual = mentions.get(&character.id).copied().unwrap_or(0);
        if actual != expected {
            return Err(format!(
                "{}: mention mismatch for `{}`: corpus {actual}, ask {expected}",
                path.display(),
                character.id
            ));
        }
    }
    if let Some(scenes) = scenes {
        if scene_order.len() != scenes.len() {
            return Err(format!(
                "{}: scene count mismatch: corpus {}, profile {}",
                path.display(),
                scene_order.len(),
                scenes.len()
            ));
        }
        for scene in scenes {
            if scene_order.get(&scene.id) != Some(&scene.order) {
                return Err(format!(
                    "{}: scene order mismatch for `{}`",
                    path.display(),
                    scene.id
                ));
            }
            if scene_pages.get(&scene.id) != Some(&(scene.start, scene.end)) {
                return Err(format!(
                    "{}: scene pages mismatch for `{}`",
                    path.display(),
                    scene.id
                ));
            }
        }
    }
    if !event_types.is_empty() {
        let expected: BTreeSet<(String, String, usize, String, usize, String)> = events
            .values()
            .filter(|(_, kind, page, _, _, _)| {
                event_types.contains(kind) && *page <= scope.end_page
            })
            .cloned()
            .collect();
        let actual: BTreeSet<(String, String, usize, String, usize, String)> = event_rows
            .iter()
            .map(|row| {
                (
                    row.id.clone(),
                    row.event.clone(),
                    row.page,
                    row.scene.clone(),
                    row.order,
                    row.quote.clone(),
                )
            })
            .collect();
        if actual != expected {
            let missing: Vec<_> = expected.difference(&actual).collect();
            let extra: Vec<_> = actual.difference(&expected).collect();
            return Err(format!(
                "{}: event mismatch; missing {:?}; extra {:?}",
                path.display(),
                missing,
                extra
            ));
        }
    }
    Ok(())
}

fn parse_count(value: &str, path: &Path) -> Result<usize, String> {
    value
        .parse()
        .map_err(|_| format!("{}: invalid count `{value}`", path.display()))
}

fn expect_count(
    coverage: &BTreeMap<String, usize>,
    kind: &str,
    expected: usize,
    path: &Path,
) -> Result<(), String> {
    match coverage.get(kind) {
        Some(actual) if *actual == expected => Ok(()),
        Some(actual) => Err(format!(
            "{}: coverage {kind}={actual}, expected {expected}",
            path.display()
        )),
        None => Err(format!("{}: missing coverage({kind})", path.display())),
    }
}

fn scene_for_page(scenes: &[Scene], page: usize) -> Option<&Scene> {
    scenes
        .iter()
        .find(|scene| scene.start <= page && page <= scene.end)
}

fn verify_events(
    pages: &[Page],
    attestations: &[Attestation],
    entities: &BTreeMap<String, &Entity>,
) -> Result<Vec<VerifiedEvent>, String> {
    let mut rows = Vec::new();
    for event in attestations {
        let page = pages
            .iter()
            .find(|page| page.number == event.page)
            .ok_or_else(|| format!("event attestation: page {} not found", event.page))?;
        let sentence = find_sentence(&page.text, &event.quote).ok_or_else(|| {
            format!(
                "event attestation for `{}` not found on page {}: {}",
                event.id, event.page, event.quote
            )
        })?;
        let entity = entities
            .get(&event.id)
            .ok_or_else(|| format!("unknown entity `{}`", event.id))?;
        rows.push(VerifiedEvent {
            id: event.id.clone(),
            event: event.event.clone(),
            display: entity.display.clone(),
            page: event.page,
            quote: event.quote.clone(),
            sentence,
        });
    }
    rows.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    rows.dedup_by(|left, right| {
        left.id == right.id
            && left.event == right.event
            && left.page == right.page
            && left.quote == right.quote
    });
    Ok(rows)
}

fn find_sentence(text: &str, quote: &str) -> Option<String> {
    let quote = normalize(quote);
    sentences(text)
        .into_iter()
        .find(|sentence| normalize(sentence).contains(&quote))
}

fn event_candidates(
    pages: &[Page],
    aliases: &[(String, Vec<String>)],
    entities: &BTreeMap<String, &Entity>,
    event_cues: &BTreeMap<String, BTreeSet<String>>,
    event_types: &[String],
) -> Vec<Candidate> {
    let filters = [
        "if ",
        "would ",
        "could ",
        "might ",
        "perhaps",
        "maybe",
        "reported",
        "announced",
        "believe",
        "think",
        "seemed",
        "pretend",
        "mock",
        "vision",
        "dream",
        "threat",
        "test",
    ];
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for page in pages {
        for sentence in sentences(&page.text) {
            let normalized = normalize(&sentence);
            if filters.iter().any(|filter| normalized.contains(filter)) {
                continue;
            }
            let words = tokens(&sentence);
            let mut found = Vec::new();
            let mut index = 0usize;
            while index < words.len() {
                let mut matched = false;
                for (id, alias) in aliases {
                    if words[index..].starts_with(alias) {
                        if !found.contains(id) {
                            found.push(id.clone());
                        }
                        index += alias.len();
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    index += 1;
                }
            }
            if found.is_empty() {
                continue;
            }
            for event in event_types {
                let Some(cues) = event_cues.get(event) else {
                    continue;
                };
                if !words.iter().any(|word| cues.contains(word.as_str())) {
                    continue;
                }
                for id in &found {
                    let key = (id.clone(), event.clone(), page.number, sentence.clone());
                    if !seen.insert(key) {
                        continue;
                    }
                    if let Some(entity) = entities.get(id) {
                        out.push(Candidate {
                            id: id.clone(),
                            event: event.clone(),
                            display: entity.display.clone(),
                            page: page.number,
                            sentence: sentence.clone(),
                            source: CandidateSource::Pattern(format!("{event}-cue")),
                            evidence: sentence.clone(),
                        });
                    }
                }
            }
        }
    }
    out.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    out.truncate(80);
    out
}

fn gate_events(
    candidates: Vec<Candidate>,
    attestations: &[Attestation],
    scenes: Option<&[Scene]>,
    end_page: usize,
    event_types: &[String],
) -> (Vec<EventRow>, Vec<Candidate>, usize) {
    let mut admitted: BTreeMap<(String, String, usize, String), EventRow> = BTreeMap::new();
    let mut refused = Vec::new();
    let mut out_of_scope = 0usize;
    for candidate in candidates {
        if !event_types.contains(&candidate.event) {
            continue;
        }
        match gate(&candidate, attestations, end_page) {
            GateDecision::Admitted { quote } => {
                let (scene, order) = scenes
                    .and_then(|scenes| scene_for_page(scenes, candidate.page))
                    .map(|scene| (scene.id.clone(), scene.order))
                    .unwrap_or_default();
                admitted
                    .entry((
                        candidate.id.clone(),
                        candidate.event.clone(),
                        candidate.page,
                        quote.clone(),
                    ))
                    .or_insert(EventRow {
                        id: candidate.id,
                        event: candidate.event,
                        display: candidate.display,
                        page: candidate.page,
                        quote,
                        sentence: candidate.sentence,
                        scene,
                        order,
                    });
            }
            GateDecision::Refused { .. } => {
                if candidate.source != CandidateSource::Attestation {
                    refused.push(candidate);
                }
            }
            GateDecision::OutOfScope { .. } => out_of_scope += 1,
        }
    }
    refused.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    refused.dedup_by(|left, right| {
        left.id == right.id
            && left.event == right.event
            && left.page == right.page
            && left.sentence == right.sentence
    });
    refused.truncate(40);
    let mut rows: Vec<EventRow> = admitted.into_values().collect();
    rows.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    (rows, refused, out_of_scope)
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut iter = text.char_indices().peekable();
    while let Some((index, ch)) = iter.next() {
        if matches!(ch, '.' | '!' | '?') {
            let next = iter.peek().map(|(_, next)| *next);
            if next.is_none() || next.is_some_and(char::is_whitespace) {
                let sentence = text[start..=index].trim();
                if !sentence.is_empty() {
                    out.push(sentence.to_string());
                }
                start = index + ch.len_utf8();
            }
        }
    }
    let tail = text[start..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

fn tokens(text: &str) -> Vec<String> {
    normalize(text)
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

fn print_text(answer: &Answer<'_>) {
    let options = answer.options;
    let queries = answer.queries;
    let profile = answer.profile;
    let entity_rows = answer.entity_rows;
    let event_rows = answer.event_rows;
    let intersection = answer.intersection;
    let candidates = answer.candidates;
    let scope = answer.scope;
    let has_entities = queries.iter().any(|query| matches!(query, Query::Entities));
    let event_types: Vec<&str> = queries
        .iter()
        .filter_map(|query| match query {
            Query::Events(event) => Some(event.as_str()),
            Query::Entities => None,
        })
        .collect();
    let scope_label = match &scope.end_scope {
        Some(scope_id) => format!("p{} (scope {scope_id})", scope.end_page),
        None => format!("p{}", scope.end_page),
    };
    let plan = queries
        .iter()
        .map(|query| match query {
            Query::Entities => profile.entity_label.clone(),
            Query::Events(_) => profile.event_label.clone(),
        })
        .collect::<Vec<_>>()
        .join(" + ");
    println!("question: {}", options.question);
    println!(
        "plan: {plan} (document: {}; scope: through {scope_label})",
        options.document
    );
    if options.explain {
        println!("profile: {} ({})", profile.title, profile.dir.display());
        println!(
            "method: {} proxy + candidate gate + source attestations",
            profile.salience
        );
        println!(
            "gate: admitted {}; refused {}; out of scope {}",
            scope.admitted, scope.refused, scope.out_of_scope
        );
    }

    if has_entities {
        println!("\n{} ({} proxy):", profile.entity_label, profile.salience);
        for (index, row) in entity_rows.iter().enumerate() {
            println!(
                "  {}. {} — {} mentions",
                index + 1,
                row.display,
                row.mentions
            );
        }
    }

    if !event_types.is_empty() {
        println!("\n{} (source-attested):", profile.event_label);
        if event_rows.is_empty() {
            println!("  (no attestations)");
        }
        for row in event_rows {
            let scene = if row.scene.is_empty() {
                String::new()
            } else {
                format!(" — scope {} (order {})", row.scene, row.order)
            };
            let event = if event_types.len() > 1 {
                format!(" [{}]", row.event)
            } else {
                String::new()
            };
            println!(
                "  - {} — p{}{}{} — \"{}\"",
                row.display, row.page, scene, event, row.quote
            );
        }
        if has_entities {
            let names = intersection
                .iter()
                .map(|event| event.display.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            if names.is_empty() {
                println!(
                    "\n{}: no admitted event in the list",
                    profile.intersection_label
                );
            } else {
                println!("\n{}: {names}", profile.intersection_label);
            }
        }
    }

    if options.explain && !candidates.is_empty() {
        println!(
            "\nrefused {} candidates: {}",
            profile.event_label,
            candidates.len()
        );
        for candidate in candidates.iter().take(5) {
            println!(
                "  - {} — p{} — {} — \"{}\"",
                candidate.display,
                candidate.page,
                candidate.source.label(),
                truncate(&candidate.sentence, 140)
            );
        }
    }

    println!("\ncaveats:");
    if has_entities {
        println!(
            "  - `{}` uses a `{}` proxy; the text does not define importance.",
            profile.entity_label, profile.salience
        );
    }
    if !event_types.is_empty() {
        println!(
            "  - `{}` coverage is the admitted subset; absence is not evidence of absence.",
            profile.event_label
        );
        println!("  - scope is through {scope_label}; later pages are out of scope.");
    }
    if let Some(status) = answer.validation {
        println!(
            "
validation: {status}"
        );
    }
}

fn print_json(answer: &Answer<'_>) {
    let options = answer.options;
    let queries = answer.queries;
    let profile = answer.profile;
    let entity_rows = answer.entity_rows;
    let event_rows = answer.event_rows;
    let intersection = answer.intersection;
    let candidates = answer.candidates;
    let scope = answer.scope;
    let entities = entity_rows
        .iter()
        .map(|row| {
            Json::object(vec![
                ("entity", Json::string(&row.display)),
                ("mentions", Json::number(row.mentions)),
            ])
        })
        .collect();
    let events = event_rows
        .iter()
        .map(|row| {
            Json::object(vec![
                ("entity", Json::string(&row.display)),
                ("event", Json::string(&row.event)),
                ("page", Json::number(row.page)),
                ("scope", Json::string(&row.scene)),
                ("order", Json::number(row.order)),
                ("quote", Json::string(&row.quote)),
                ("sentence", Json::string(&row.sentence)),
                ("status", Json::string("admitted")),
            ])
        })
        .collect();
    let intersection_json = intersection
        .iter()
        .map(|row| Json::string(&row.display))
        .collect();
    let candidates_json = candidates
        .iter()
        .map(|row| {
            Json::object(vec![
                ("entity", Json::string(&row.display)),
                ("event", Json::string(&row.event)),
                ("page", Json::number(row.page)),
                ("sentence", Json::string(&row.sentence)),
                ("source", Json::string(row.source.label())),
                ("status", Json::string("refused")),
            ])
        })
        .collect();
    let plan = queries
        .iter()
        .map(|query| match query {
            Query::Entities => Json::string(&profile.entity_label),
            Query::Events(_) => Json::string(&profile.event_label),
        })
        .collect();
    println!(
        "{}",
        Json::object(vec![
            ("document", Json::string(&options.document)),
            ("question", Json::string(&options.question)),
            ("profile", Json::string(&profile.title)),
            ("entity_label", Json::string(&profile.entity_label)),
            ("event_label", Json::string(&profile.event_label)),
            (
                "intersection_label",
                Json::string(&profile.intersection_label)
            ),
            ("salience", Json::string(&profile.salience)),
            ("plan", Json::Array(plan)),
            (
                "method",
                Json::string("mention-count proxy; candidate gate; source attestations")
            ),
            ("entities", Json::Array(entities)),
            ("events", Json::Array(events)),
            ("intersection", Json::Array(intersection_json)),
            ("candidates", Json::Array(candidates_json)),
            (
                "scope",
                Json::object(vec![
                    ("end_page", Json::number(scope.end_page)),
                    (
                        "end_scope",
                        scope.end_scope.as_ref().map_or(Json::Null, Json::string)
                    ),
                ])
            ),
            (
                "validation",
                answer.validation.map_or(Json::Null, Json::string)
            ),
            (
                "gate",
                Json::object(vec![
                    ("admitted", Json::number(scope.admitted)),
                    ("refused", Json::number(scope.refused)),
                    ("out_of_scope", Json::number(scope.out_of_scope)),
                ])
            ),
            (
                "caveats",
                Json::Array(vec![
                    Json::string(format!(
                        "`{}` uses a `{}` proxy; the text does not define importance.",
                        profile.entity_label, profile.salience
                    )),
                    Json::string(format!(
                        "`{}` coverage is the admitted subset; absence is not evidence of absence.",
                        profile.event_label
                    )),
                    Json::string("pages after the scope are out of scope."),
                ]),
            ),
        ])
        .render()
    );
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let mut out: String = text.chars().take(limit).collect();
    out.push('…');
    out
}
