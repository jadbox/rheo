//! `rheo-llm ask`: a cited narrative question surface.
//!
//! This is a pilot, not a general reader. It supports two question shapes:
//! main characters by a mention-count proxy, and source-attested explicit
//! deaths. Every row carries a page or a method. The answer is a table plus
//! caveats, not a free-form model paragraph.

use rheo_reason::json::Json;
use rheo_reason::realize::realize_answer;
use rheo_reason::translator::Lexicon;
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const DEFAULT_TOP: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Intent {
    Main,
    Deaths,
    Both,
}

struct Options {
    document: String,
    question: String,
    characters: Option<String>,
    deaths: Option<String>,
    top: usize,
    json: bool,
    explain: bool,
    refresh: bool,
    cache_dir: Option<String>,
    lexicon: Option<String>,
}

struct Character {
    id: String,
    display: String,
    aliases: Vec<Vec<String>>,
}

struct MainRow {
    id: String,
    display: String,
    mentions: usize,
}

struct DeathRow {
    id: String,
    display: String,
    page: usize,
    quote: String,
    sentence: String,
}

struct DeathGold {
    id: String,
    page: usize,
    quote: String,
}

struct CandidateDeath {
    display: String,
    page: usize,
    sentence: String,
}

struct Page {
    number: usize,
    text: String,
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
    let is_dune = title.contains("children of dune");

    let characters_path = match &options.characters {
        Some(path) => PathBuf::from(path),
        None if is_dune => default_narrative("dune-characters.tsv"),
        None => {
            return Err(
                "no character lexicon; pass `--characters <file.tsv>` (or use the Dune pilot)"
                    .to_string(),
            );
        }
    };
    let characters = load_characters(&characters_path)?;
    if characters.is_empty() {
        return Err(format!("{}: no characters", characters_path.display()));
    }
    let character_map: BTreeMap<String, &Character> = characters
        .iter()
        .map(|character| (character.id.clone(), character))
        .collect();
    let alias_index = build_aliases(&characters);

    let intent = match parse_intent(&options.question) {
        Ok(intent) => intent,
        Err(message) => {
            println!("{message}");
            return Ok(ExitCode::from(1));
        }
    };

    if intent != Intent::Main && options.deaths.is_none() && !is_dune {
        return Err("no death lexicon; pass `--deaths <file.tsv>`".to_string());
    }
    let deaths_path = match &options.deaths {
        Some(path) => Some(PathBuf::from(path)),
        None if is_dune => Some(default_narrative("dune-deaths.tsv")),
        None => None,
    };
    let death_rows = if intent != Intent::Main {
        let path = deaths_path
            .as_ref()
            .ok_or_else(|| "no death lexicon; pass `--deaths <file.tsv>`".to_string())?;
        let gold = load_deaths(path, &character_map)?;
        verify_deaths(&pages, &gold, &character_map)?
    } else {
        Vec::new()
    };

    let tokens = tokens(&full_text);
    let counts = mention_counts(&tokens, &alias_index);
    let mut main_rows: Vec<MainRow> = counts
        .iter()
        .filter_map(|(id, count)| {
            let character = character_map.get(id)?;
            Some(MainRow {
                id: id.clone(),
                display: character.display.clone(),
                mentions: *count,
            })
        })
        .collect();
    main_rows.sort_by(|left, right| {
        right
            .mentions
            .cmp(&left.mentions)
            .then_with(|| left.display.cmp(&right.display))
    });
    main_rows.truncate(options.top);

    let candidates = if intent != Intent::Main {
        death_candidates(&pages, &alias_index, &character_map, &death_rows)
    } else {
        Vec::new()
    };

    let main_deaths: Vec<&DeathRow> = death_rows
        .iter()
        .filter(|death| main_rows.iter().any(|main| main.id == death.id))
        .collect();

    if options.json {
        print_json(
            &options,
            intent,
            &main_rows,
            &death_rows,
            &main_deaths,
            &candidates,
            is_dune,
        );
    } else {
        print_text(
            &options,
            intent,
            &main_rows,
            &death_rows,
            &main_deaths,
            &candidates,
            is_dune,
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut document: Option<String> = None;
    let mut question: Vec<String> = Vec::new();
    let mut characters: Option<String> = None;
    let mut deaths: Option<String> = None;
    let mut top = DEFAULT_TOP;
    let mut json = false;
    let mut explain = false;
    let mut refresh = false;
    let mut cache_dir: Option<String> = None;
    let mut lexicon: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--characters" => {
                characters = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--characters` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--deaths" => {
                deaths = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--deaths` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--top" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--top` requires a number".to_string())?;
                top = value
                    .parse()
                    .map_err(|_| "`--top` requires a positive number".to_string())?;
                if top == 0 {
                    return Err("`--top` requires a positive number".to_string());
                }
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
    let document = document.ok_or_else(|| "`ask` requires a document; see --help".to_string())?;
    let question = question.join(" ");
    if question.trim().is_empty() {
        return Err("`ask` requires a question; see --help".to_string());
    }
    Ok(Options {
        document,
        question,
        characters,
        deaths,
        top,
        json,
        explain,
        refresh,
        cache_dir,
        lexicon,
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

fn parse_intent(question: &str) -> Result<Intent, String> {
    let lower = question.to_lowercase();
    if lower.contains("who killed") {
        return Err(
            "I can answer who died, not who killed. Supported questions:\n  \
             who are the main characters?\n  who died by the end?\n  both"
                .to_string(),
        );
    }
    let main = lower.contains("main character")
        || lower.contains("central character")
        || lower.contains("protagonist");
    let deaths = lower.contains("died")
        || lower.contains("dies")
        || lower.contains("dead")
        || lower.contains("death")
        || lower.contains("killed");
    match (main, deaths) {
        (true, true) => Ok(Intent::Both),
        (true, false) => Ok(Intent::Main),
        (false, true) => Ok(Intent::Deaths),
        (false, false) => Err(
            "I can answer:\n  who are the main characters?\n  who died by the end?\n  both"
                .to_string(),
        ),
    }
}

fn print_help() {
    print!(
        r#"usage: rheo-llm ask <document.pdf|.txt> "<question>" [options]

Questions:
  who are the main characters?
  who died by the end?
  both

Options:
      --characters FILE  Character TSV: id, display name, aliases
      --deaths FILE      Death attestations: id, PDF page, short quote
      --top N            Main-character proxy size (default: 8)
      --json             Machine-readable rows
      --explain          Show the method and unverified candidates
      --refresh          Re-extract a PDF; ignore the text cache
      --cache-dir DIR    PDF text cache (default: XDG cache)
      --lexicon FILE     Lexicon for claims mode (.rhl input)
  -h, --help             Show this help

Defaults:
  Children of Dune uses corpora/narrative/dune-characters.tsv and
  corpora/narrative/dune-deaths.tsv. Other books need --characters and,
  for death questions, --deaths.

The answer is a cited table plus caveats. "Main" is a mention-count proxy.
Deaths are source-attested explicit events; absence is not survival.
For a `.rhl` claim corpus, `--lexicon` renders exact claim sentences.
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

fn default_narrative(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpora/narrative")
        .join(name)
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

fn load_characters(path: &Path) -> Result<Vec<Character>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut characters = Vec::new();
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
                "{}:{}: empty character id or display name",
                path.display(),
                index + 1
            ));
        }
        if !seen.insert(id.to_string()) {
            return Err(format!(
                "{}:{}: duplicate character `{id}`",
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
                "{}:{}: character `{id}` has no alias",
                path.display(),
                index + 1
            ));
        }
        aliases.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        characters.push(Character {
            id: id.to_string(),
            display: display.to_string(),
            aliases,
        });
    }
    Ok(characters)
}

fn build_aliases(characters: &[Character]) -> Vec<(String, Vec<String>)> {
    let mut aliases = Vec::new();
    for character in characters {
        for alias in &character.aliases {
            aliases.push((character.id.clone(), alias.clone()));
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

fn load_deaths(
    path: &Path,
    characters: &BTreeMap<String, &Character>,
) -> Result<Vec<DeathGold>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut deaths = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 3 {
            return Err(format!(
                "{}:{}: expected id, page, quote",
                path.display(),
                index + 1
            ));
        }
        let id = fields[0].trim();
        if !characters.contains_key(id) {
            return Err(format!(
                "{}:{}: unknown character `{id}`",
                path.display(),
                index + 1
            ));
        }
        let page: usize = fields[1]
            .trim()
            .parse()
            .map_err(|_| format!("{}:{}: invalid page", path.display(), index + 1))?;
        let quote = fields[2].trim();
        if quote.is_empty() {
            return Err(format!(
                "{}:{}: empty death quote",
                path.display(),
                index + 1
            ));
        }
        deaths.push(DeathGold {
            id: id.to_string(),
            page,
            quote: quote.to_string(),
        });
    }
    Ok(deaths)
}

fn verify_deaths(
    pages: &[Page],
    gold: &[DeathGold],
    characters: &BTreeMap<String, &Character>,
) -> Result<Vec<DeathRow>, String> {
    let mut rows = Vec::new();
    for death in gold {
        let page = pages
            .iter()
            .find(|page| page.number == death.page)
            .ok_or_else(|| format!("death attestation: page {} not found", death.page))?;
        let sentence = find_sentence(&page.text, &death.quote).ok_or_else(|| {
            format!(
                "death attestation for `{}` not found on page {}: {}",
                death.id, death.page, death.quote
            )
        })?;
        let character = characters
            .get(&death.id)
            .ok_or_else(|| format!("unknown character `{}`", death.id))?;
        rows.push(DeathRow {
            id: death.id.clone(),
            display: character.display.clone(),
            page: death.page,
            quote: death.quote.clone(),
            sentence,
        });
    }
    rows.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    rows.dedup_by(|left, right| {
        left.id == right.id && left.page == right.page && left.quote == right.quote
    });
    Ok(rows)
}

fn find_sentence(text: &str, quote: &str) -> Option<String> {
    let quote = normalize(quote);
    sentences(text)
        .into_iter()
        .find(|sentence| normalize(sentence).contains(&quote))
}

fn death_candidates(
    pages: &[Page],
    aliases: &[(String, Vec<String>)],
    characters: &BTreeMap<String, &Character>,
    attested: &[DeathRow],
) -> Vec<CandidateDeath> {
    let cues: BTreeSet<&str> = [
        "died", "dead", "killed", "kill", "slain", "murdered", "corpse",
    ]
    .into_iter()
    .collect();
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
        "death in",
        "test",
        "killing ",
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
            if !words.iter().any(|word| cues.contains(word.as_str())) {
                continue;
            }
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
            for id in found {
                if attested
                    .iter()
                    .any(|death| death.id == id && death.page == page.number)
                {
                    continue;
                }
                let key = (id.clone(), page.number, sentence.clone());
                if !seen.insert(key) {
                    continue;
                }
                if let Some(character) = characters.get(&id) {
                    out.push(CandidateDeath {
                        display: character.display.clone(),
                        page: page.number,
                        sentence: sentence.clone(),
                    });
                }
            }
        }
    }
    out.sort_by(|left, right| {
        left.page
            .cmp(&right.page)
            .then_with(|| left.display.cmp(&right.display))
    });
    out.truncate(40);
    out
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

fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = true;
    for ch in text.chars() {
        let ch = if ch == '’' { '\'' } else { ch };
        if ch.is_alphanumeric() || ch == '\'' {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

fn print_text(
    options: &Options,
    intent: Intent,
    main_rows: &[MainRow],
    death_rows: &[DeathRow],
    main_deaths: &[&DeathRow],
    candidates: &[CandidateDeath],
    is_dune: bool,
) {
    println!("question: {}", options.question);
    println!(
        "plan: {} (document: {})",
        match intent {
            Intent::Main => "main characters",
            Intent::Deaths => "explicit deaths",
            Intent::Both => "main characters + explicit deaths",
        },
        options.document
    );
    if options.explain {
        println!("method: mention-count proxy + source-attested explicit deaths");
        if is_dune {
            println!("lexicon: corpora/narrative/dune-characters.tsv");
        }
    }

    if intent != Intent::Deaths {
        println!("\nmain characters (mention-count proxy):");
        for (index, row) in main_rows.iter().enumerate() {
            println!(
                "  {}. {} — {} mentions",
                index + 1,
                row.display,
                row.mentions
            );
        }
    }

    if intent != Intent::Main {
        println!("\nexplicit deaths (source-attested):");
        if death_rows.is_empty() {
            println!("  (no attestations)");
        }
        for row in death_rows {
            println!("  - {} — p{} — \"{}\"", row.display, row.page, row.quote);
        }
        if intent == Intent::Both {
            let names = main_deaths
                .iter()
                .map(|death| death.display.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            if names.is_empty() {
                println!("\nof the main characters: no attested death in the list");
            } else {
                println!("\nof the main characters: {names}");
            }
        }
    }

    if options.explain && !candidates.is_empty() {
        println!("\nunverified death candidates: {}", candidates.len());
        for candidate in candidates.iter().take(5) {
            println!(
                "  - {} — p{} — \"{}\"",
                candidate.display,
                candidate.page,
                truncate(&candidate.sentence, 140)
            );
        }
    }

    println!("\ncaveats:");
    if intent != Intent::Deaths {
        println!("  - \"main\" is a mention-count proxy; the text does not define it.");
    }
    if intent != Intent::Main {
        println!("  - death coverage is the attested subset; absence is not survival.");
    }
}

fn print_json(
    options: &Options,
    intent: Intent,
    main_rows: &[MainRow],
    death_rows: &[DeathRow],
    main_deaths: &[&DeathRow],
    candidates: &[CandidateDeath],
    is_dune: bool,
) {
    let main = main_rows
        .iter()
        .map(|row| {
            Json::object(vec![
                ("character", Json::string(&row.display)),
                ("mentions", Json::number(row.mentions)),
            ])
        })
        .collect();
    let deaths = death_rows
        .iter()
        .map(|row| {
            Json::object(vec![
                ("character", Json::string(&row.display)),
                ("page", Json::number(row.page)),
                ("quote", Json::string(&row.quote)),
                ("sentence", Json::string(&row.sentence)),
                ("status", Json::string("attested")),
            ])
        })
        .collect();
    let main_death_names = main_deaths
        .iter()
        .map(|row| Json::string(&row.display))
        .collect();
    let candidates_json = candidates
        .iter()
        .map(|row| {
            Json::object(vec![
                ("character", Json::string(&row.display)),
                ("page", Json::number(row.page)),
                ("sentence", Json::string(&row.sentence)),
                ("status", Json::string("candidate")),
            ])
        })
        .collect();
    let plan = match intent {
        Intent::Main => vec![Json::string("main")],
        Intent::Deaths => vec![Json::string("deaths")],
        Intent::Both => vec![Json::string("main"), Json::string("deaths")],
    };
    println!(
        "{}",
        Json::object(vec![
            ("document", Json::string(&options.document)),
            ("question", Json::string(&options.question)),
            ("plan", Json::Array(plan)),
            ("method", Json::string("mention-count proxy; source-attested deaths")),
            ("main", Json::Array(main)),
            ("deaths", Json::Array(deaths)),
            ("main_deaths", Json::Array(main_death_names)),
            ("candidates", Json::Array(candidates_json)),
            ("is_dune_pilot", Json::Bool(is_dune)),
            (
                "caveats",
                Json::Array(vec![
                    Json::string("\"main\" is a mention-count proxy; the text does not define it."),
                    Json::string(
                        "death coverage is the attested subset; absence is not survival.",
                    ),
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
