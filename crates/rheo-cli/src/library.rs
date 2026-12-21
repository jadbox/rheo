//! Global document library: pure files + folder symlinks, with a BM25 ledger.
//!
//! The library directory (`$RHEO_LIBRARY_DIR` or `~/.config/rheo-llm/library`)
//! holds only content. A single ledger file sits next to it and caches BM25
//! embeddings for global queries.
//!
//! - `rheo add <file>` converts a PDF once (or copies a text file).
//! - `rheo add <folder>` symlinks the folder; its documents are indexed
//!   recursively and never copied.
//! - `rheo ls [--index]` lists entries, optionally rebuilding the ledger.
//! - `rheo rm <name>` unlinks an entry; folder contents are never touched.
//! - `ask` ranks library documents and prints the candidates it considered.

use crate::ask;
use rheo_library as lib;
use rheo_reason::json::Json;
use rheo_reason::learned::LearnedContext;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) fn library_dir() -> PathBuf {
    lib::library_dir()
}

/// Forms learned from the global library model through the one host compiler.
pub(crate) fn learned_context() -> LearnedContext {
    rheo_host::form_model::load_compiled(None)
        .map(|compiled| compiled.context)
        .unwrap_or_default()
}

pub(crate) fn has_books() -> bool {
    lib::has_entries()
}

pub(crate) fn add_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut name_override: Option<String> = None;
    let mut refresh = false;
    let mut cache_dir: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo add <file|folder> [--name <alias>] [--refresh] [--cache-dir DIR]\n\
                     \n\
                     Add a document to the global library. A PDF is converted once\n\
                     (text cache), a text/markdown/.rhl file is copied, and a folder is\n\
                     symlinked (its documents are indexed recursively; contents are\n\
                     never copied or modified). For a folder, each PDF is converted to\n\
                     a cached text mirror unless a sibling .txt/.md/.markdown exists;\n\
                     --refresh re-converts. The BM25 ledger is updated in the same\n\
                     step, so `ask` can use the entry immediately."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--name" => {
                name_override = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--name` requires a name".to_string())?
                        .clone(),
                );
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
            "--refresh" => {
                refresh = true;
                index += 1;
            }
            value if value.starts_with('-') => return Err(format!("unknown option `{value}`")),
            value => {
                if path.is_some() {
                    return Err("`add` accepts one file or folder at a time".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path =
        path.ok_or_else(|| "`add` requires a file or folder; see `rheo add --help`".to_string())?;
    let source = Path::new(&path);
    if source.is_dir() {
        add_folder(
            source,
            name_override.as_deref(),
            refresh,
            cache_dir.as_deref(),
        )
    } else if source.is_file() {
        add_file(
            &path,
            name_override.as_deref(),
            refresh,
            cache_dir.as_deref(),
        )
    } else {
        Err(format!("{path}: not a file or folder"))
    }
}

fn add_folder(
    source: &Path,
    name_override: Option<&str>,
    refresh: bool,
    cache_dir: Option<&str>,
) -> Result<ExitCode, String> {
    let canonical = source
        .canonicalize()
        .map_err(|error| format!("{}: {error}", source.display()))?;
    let default_name = canonical
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("folder");
    let name = sanitize_name(name_override.unwrap_or(default_name));
    if lib::scan_folder(&name, source).is_empty() {
        return Err(format!(
            "{}: no supported documents (.pdf/.txt/.md/.markdown/.rhl) to index",
            source.display()
        ));
    }

    let dir = lib::library_dir();
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let dest = dir.join(&name);
    let existing = fs::symlink_metadata(&dest);
    if let Ok(meta) = &existing
        && !meta.file_type().is_symlink()
    {
        return Err(format!(
            "{}: library already has a non-link entry named `{name}`",
            dest.display()
        ));
    }

    // Convert PDFs to text mirrors before indexing. This never writes into the
    // user's folder; a PDF with a sibling text file is left alone.
    let (converted, failed) = convert_folder_pdfs(&canonical, &name, cache_dir, refresh);

    if existing.is_ok() {
        fs::remove_file(&dest).map_err(|error| format!("{}: {error}", dest.display()))?;
        eprintln!("replaced existing link: {name}");
    }
    symlink_dir(&canonical, &dest)?;

    let outcome = lib::sync_entries(Some(&name))?;
    // Metadata-only rescan: cheap, and it reflects the conversion.
    let docs = lib::scan_folder(&name, source);
    let indexed = docs.iter().filter(|doc| doc.is_text).count();
    let mut notes = Vec::new();
    if converted > 0 {
        notes.push(format!("{converted} PDF(s) converted"));
    }
    if failed > 0 {
        notes.push(format!("{failed} PDF(s) failed"));
    }
    let extra = if notes.is_empty() {
        String::new()
    } else {
        format!(", {}", notes.join(", "))
    };
    println!(
        "added folder: {name} -> {} ({} docs, {indexed} indexed{extra})",
        canonical.display(),
        docs.len(),
    );
    print_sync(&outcome);
    Ok(ExitCode::SUCCESS)
}

/// Convert a folder's PDFs into the text mirror, skipping any PDF that already
/// has a sibling text file or (unless `refresh`) a fresh mirror.
fn convert_folder_pdfs(
    folder: &Path,
    name: &str,
    cache_dir: Option<&str>,
    refresh: bool,
) -> (usize, usize) {
    let mut converted = 0usize;
    let mut failed = 0usize;
    for (relative, pdf) in lib::folder_pdfs(folder) {
        let relpath = format!("{name}/{}", relative.display());
        if !refresh && lib::text_mirror_fresh(&relpath, &pdf) {
            continue;
        }
        eprintln!("converting: {relpath}");
        let mirror = lib::text_mirror(&relpath);
        match ask::load_document(&pdf.display().to_string(), cache_dir, refresh) {
            Ok(text) => {
                if let Some(parent) = mirror.parent()
                    && let Err(error) = fs::create_dir_all(parent)
                {
                    eprintln!("warning: {}: {error}", parent.display());
                    failed += 1;
                    continue;
                }
                if let Err(error) = fs::write(&mirror, text.as_bytes()) {
                    eprintln!("warning: {}: {error}", mirror.display());
                    failed += 1;
                } else {
                    converted += 1;
                }
            }
            Err(error) => {
                eprintln!("warning: {error}");
                failed += 1;
            }
        }
    }
    (converted, failed)
}

fn add_file(
    path: &str,
    name_override: Option<&str>,
    refresh: bool,
    cache_dir: Option<&str>,
) -> Result<ExitCode, String> {
    let source_path = Path::new(path);
    let ext = source_path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !lib::supported_extension(source_path) {
        return Err(format!("{path}: unsupported extension `.{ext}`"));
    }

    let raw_stem = name_override
        .map(str::to_string)
        .or_else(|| {
            source_path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "document".to_string());
    let stem = sanitize_name(&raw_stem);
    let dest_ext = if ext == "pdf" { "txt" } else { ext.as_str() };
    let dest_name = format!("{stem}.{dest_ext}");

    let text = ask::load_document(path, cache_dir, refresh)?;
    let pages = text.split('\u{c}').count();

    let dir = lib::library_dir();
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let dest = dir.join(&dest_name);
    if let Ok(meta) = fs::symlink_metadata(&dest)
        && meta.file_type().is_symlink()
    {
        return Err(format!(
            "{}: name conflicts with a folder link",
            dest.display()
        ));
    }
    fs::write(&dest, text.as_bytes()).map_err(|error| format!("{}: {error}", dest.display()))?;

    let canonical_src = source_path
        .canonicalize()
        .unwrap_or_else(|_| source_path.to_path_buf());
    let outcome = lib::sync_entries(Some(&dest_name))?;
    lib::note_source(&dest_name, &canonical_src.display().to_string())?;

    println!(
        "added: {dest_name} ({pages} pages, {} bytes) -> {}",
        text.len(),
        dest.display()
    );
    print_sync(&outcome);
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn ls_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut reindex = false;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo ls [--index] [--json]\n\
                     \n\
                     List the global library. `--index` rebuilds the BM25 ledger\n\
                     (refits the corpus average length and re-embeds every document)."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => json = true,
            "--index" => reindex = true,
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let ledger = if reindex {
        let outcome = lib::reindex()?;
        print_sync(&outcome);
        match lib::load_default() {
            Ok(ledger) => ledger,
            Err(error) => {
                eprintln!("warning: {error}; run `rheo ls --index` to rebuild");
                lib::Ledger::default()
            }
        }
    } else {
        match lib::sync_entries_with_ledger(None) {
            Ok((_, ledger)) => ledger,
            Err(error) => {
                // `ls` stays usable with a corrupt ledger; `--index` rebuilds it.
                eprintln!("warning: {error}");
                lib::Ledger::default()
            }
        }
    };

    let entries = lib::enumerate()?;
    let stats = entry_stats(&ledger, &entries);

    if json {
        let items: Vec<Json> = entries
            .iter()
            .map(|entry| {
                let stat = stats.get(&entry.name);
                Json::object(vec![
                    ("name", Json::string(&entry.name)),
                    ("path", Json::string(entry.path.display().to_string())),
                    ("kind", Json::string(entry_kind(entry))),
                    ("pages", Json::number(stat.map_or(0, |stat| stat.pages))),
                    ("bytes", Json::number(entry.bytes)),
                    ("docs", Json::number(entry.docs.len())),
                    (
                        "source",
                        Json::string(stat.map_or("", |stat| stat.source.as_str())),
                    ),
                    ("indexed", Json::number(stat.map_or(0, |stat| stat.indexed))),
                    (
                        "index_total",
                        Json::number(stat.map_or(0, |stat| stat.total)),
                    ),
                ])
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                ("library", Json::string(library_dir().display().to_string())),
                ("books", Json::array(items)),
            ])
            .render()
        );
        return Ok(ExitCode::SUCCESS);
    }

    if entries.is_empty() {
        println!("library is empty ({})", library_dir().display());
        println!("hint: `rheo add <file>` saves a book, `rheo add <folder>` links a folder");
        return Ok(ExitCode::SUCCESS);
    }

    println!("library ({}):", library_dir().display());
    for entry in &entries {
        let stat = stats.get(&entry.name);
        let indexed = stat.map_or(0, |stat| stat.indexed);
        let total = stat.map_or(0, |stat| stat.total);
        let pages = stat.map_or(0, |stat| stat.pages);
        let source = stat.map_or("", |stat| stat.source.as_str());
        let pending_note = if indexed < total {
            format!(
                " — {} pending conversion (no text mirror yet; convert with `rheo add <folder>`)",
                total - indexed
            )
        } else {
            String::new()
        };
        let source = if source.is_empty() {
            String::new()
        } else {
            format!("  <- {source}")
        };
        match entry.kind {
            lib::EntryKind::Folder if entry.broken => {
                println!("  {}/  (broken link){source}", entry.name);
            }
            lib::EntryKind::Folder => {
                println!(
                    "  {}/  (folder, {} docs, {pages} pages, {} bytes)  [index {indexed}/{total}]{pending_note}{source}",
                    entry.name,
                    entry.docs.len(),
                    entry.bytes
                );
            }
            lib::EntryKind::File => {
                println!(
                    "  {}  ({pages} pages, {} bytes)  [index {indexed}/{total}]{pending_note}{source}",
                    entry.name, entry.bytes
                );
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn rm_command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!(
            "usage: rheo rm <name>\n\
             \n\
             Remove a library entry. A folder link is unlinked only: the folder's\n\
             contents are never deleted."
        );
        return Ok(ExitCode::SUCCESS);
    }
    let query = args
        .first()
        .ok_or_else(|| "`rm` requires an entry name; see `rheo ls`".to_string())?;
    let entries = lib::enumerate()?;
    let matches: Vec<&lib::Entry> = entries
        .iter()
        .filter(|entry| name_matches(entry, query))
        .collect();
    if matches.is_empty() {
        return Err(format!("no entry matching `{query}` in library"));
    }
    let entry = if matches.len() > 1 {
        let exact: Vec<&lib::Entry> = matches
            .iter()
            .copied()
            .filter(|entry| exact_name(entry, query))
            .collect();
        if exact.len() != 1 {
            let names: Vec<&str> = matches.iter().map(|entry| entry.name.as_str()).collect();
            return Err(format!(
                "`{query}` matches multiple entries: {}",
                names.join(", ")
            ));
        }
        exact[0]
    } else {
        matches[0]
    };
    remove_entry(entry)
}

fn remove_entry(entry: &lib::Entry) -> Result<ExitCode, String> {
    let meta = fs::symlink_metadata(&entry.path)
        .map_err(|error| format!("{}: {error}", entry.path.display()))?;
    if meta.file_type().is_symlink() {
        // Unlink only. The target folder is never traversed.
        fs::remove_file(&entry.path)
            .map_err(|error| format!("{}: {error}", entry.path.display()))?;
    } else if entry.kind == lib::EntryKind::Folder {
        return Err(format!(
            "{}: refusing to remove a real directory (only library links are removed)",
            entry.path.display()
        ));
    } else {
        fs::remove_file(&entry.path)
            .map_err(|error| format!("{}: {error}", entry.path.display()))?;
    }
    let records = lib::forget_entry(&entry.name)?;
    lib::forget_text(&entry.name)?;
    println!("removed: {}", entry.name);
    if records > 0 {
        println!("  dropped {records} ledger record(s)");
    }
    Ok(ExitCode::SUCCESS)
}

/// `rheo ledger [add <name>|reindex]`.
pub(crate) fn ledger_command(args: &[String]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("-h") | Some("--help") => {
            println!(
                "usage: rheo ledger [add <name>|reindex]\n\
                 \n\
                 Build or refresh the global BM25 ledger cache.\n\
                   ledger add <name>  sync one library entry (incremental)\n\
                   ledger reindex     refit avgdl and re-embed every document\n\
                   ledger             same as `reindex`"
            );
            Ok(ExitCode::SUCCESS)
        }
        Some("add") => {
            let target = args
                .get(1)
                .ok_or_else(|| "`ledger add` requires an entry name; try `rheo ls`".to_string())?;
            let name = resolve_entry_name(target)?;
            let outcome = lib::sync_entries(Some(&name))?;
            println!("indexed: {name}");
            print_sync(&outcome);
            Ok(ExitCode::SUCCESS)
        }
        None | Some("reindex") | Some("index") => {
            let outcome = lib::reindex()?;
            print_sync(&outcome);
            Ok(ExitCode::SUCCESS)
        }
        Some(other) => Err(format!(
            "unknown ledger subcommand `{other}`; see `rheo ledger --help`"
        )),
    }
}

/// A source-name word matches a request word; a trailing version number is a
/// suffix (`HTML5` attests `html`), not a different name.
fn basis_word(word: &str, token: &str) -> bool {
    word == token || word.trim_end_matches(|ch: char| ch.is_ascii_digit()) == token
}

/// One cited passage or concept match found in a library document.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LibraryPassage {
    pub document: String,
    pub path: PathBuf,
    pub page: usize,
    pub quote: String,
    pub score: f32,
    pub matched: Vec<String>,
}

/// Content terms of a query, with the question/plan boilerplate removed.
pub(crate) fn query_terms(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "the",
        "and",
        "for",
        "with",
        "that",
        "this",
        "from",
        "into",
        "are",
        "was",
        "were",
        "has",
        "have",
        "had",
        "not",
        "but",
        "can",
        "will",
        "its",
        "their",
        "them",
        "then",
        "than",
        "when",
        "where",
        "which",
        "while",
        "onto",
        "upon",
        "over",
        "under",
        "about",
        "also",
        "all",
        "any",
        "each",
        "every",
        "it",
        "is",
        "of",
        "to",
        "in",
        "on",
        "at",
        "as",
        "by",
        "or",
        "if",
        "be",
        "do",
        "does",
        "how",
        "what",
        "why",
        "who",
        "use",
        "using",
        "make",
        "makes",
        "build",
        "building",
        "built",
        "plan",
        "plans",
        "needs",
        "need",
        "missing",
        "declared",
        "buildable",
        "two",
        "one",
        "a",
        "an",
    ];
    let mut seen = std::collections::BTreeSet::new();
    text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .map(|word| word.to_ascii_lowercase())
        .filter(|word| {
            word.len() >= 3
                && word.chars().any(|ch| ch.is_ascii_alphabetic())
                && !STOP.contains(&word.as_str())
        })
        .filter(|word| seen.insert(word.clone()))
        .collect()
}

fn word_matches(term: &str, word: &str) -> bool {
    let term = term.as_bytes();
    let word = word.as_bytes();
    if word.eq_ignore_ascii_case(term) {
        return true;
    }
    let (short, long) = if term.len() <= word.len() {
        (term, word)
    } else {
        (word, term)
    };
    if short.len() < 4 || !long[..short.len()].eq_ignore_ascii_case(short) {
        return false;
    }
    // Longer shared stems are safe prefixes; a four-letter stem needs an
    // inflectional suffix so `met` never matches `metal` or `file` `filter`.
    short.len() >= 5
        || [
            "s", "es", "ed", "d", "ing", "er", "ers", "est", "ly", "al", "ion", "ions",
        ]
        .iter()
        .any(|suffix| long[short.len()..].eq_ignore_ascii_case(suffix.as_bytes()))
}

/// Split one page into complete sentence candidates: join wrapped lines
/// (including hyphenated line breaks), split on terminal punctuation, and drop
/// fragments that begin mid-word or look like a bibliography entry. A citation
/// is a sentence, not an arbitrary OCR line.
fn page_sentences(page: &str) -> Vec<String> {
    let mut paragraphs: Vec<String> = Vec::new();
    let mut current = String::new();
    for raw in page.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            if !current.is_empty() {
                paragraphs.push(std::mem::take(&mut current));
            }
            continue;
        }
        if current.ends_with('-')
            && trimmed
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_lowercase())
        {
            current.pop();
        } else if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(trimmed);
    }
    if !current.is_empty() {
        paragraphs.push(current);
    }
    let mut sentences = Vec::new();
    for paragraph in paragraphs {
        let mut start = 0usize;
        for (at, ch) in paragraph.char_indices() {
            if !matches!(ch, '.' | '!' | '?') {
                continue;
            }
            let next = at + ch.len_utf8();
            let rest = &paragraph[next..];
            let boundary = rest.is_empty() || rest.chars().next().is_some_and(char::is_whitespace);
            if !boundary {
                continue;
            }
            let sentence = paragraph[start..next].trim();
            if !sentence.is_empty() {
                sentences.push(sentence.to_string());
            }
            start = next;
            while start < paragraph.len() {
                let Some(ch) = paragraph[start..].chars().next() else {
                    break;
                };
                if !ch.is_whitespace() {
                    break;
                }
                start += ch.len_utf8();
            }
        }
        let tail = paragraph[start..].trim();
        if !tail.is_empty() {
            sentences.push(tail.to_string());
        }
    }
    sentences
}

fn bibliography_like(sentence: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    let marker = lower.contains(" pp.")
        || lower.contains("j. math")
        || lower.contains("am. j.")
        || lower.contains(", am.")
        || lower.contains("university press")
        || lower.contains("academic press")
        || lower.contains("journal");
    let year = sentence.contains("(19") || sentence.contains("(20");
    marker || (year && sentence.matches(',').count() >= 2) || sentence.ends_with(',')
}

/// The best sentence in a document for the query terms: highest distinct-term
/// overlap, then earliest page/sentence. The overall overlap and any required
/// concept overlap both have floors, so an incidental word cannot cite.
fn passage_min_match(term_count: usize) -> usize {
    if term_count >= 6 { 3 } else { 2 }
}

/// Parse a document once into candidate sentences with their page index.
/// The filters are term-independent, so a batch of queries can share one pass
/// over a large book instead of re-splitting its megabytes per claim.
fn passage_sentences(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (page_index, page) in text.split('\u{c}').enumerate() {
        for sentence in page_sentences(page) {
            if sentence.len() < 24
                || sentence.chars().count() > 240
                || sentence.ends_with('-')
                || bibliography_like(&sentence)
                || !sentence
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_alphabetic() && ch.is_uppercase())
            {
                continue;
            }
            out.push((page_index, sentence));
        }
    }
    out
}

fn best_passage_sentences(
    sentences: &[(usize, String)],
    terms: &[String],
    requirement_terms: &[String],
) -> Option<(usize, String, Vec<String>)> {
    let min_match = passage_min_match(terms.len());
    let min_requirement = requirement_terms.len().min(2);
    let mut best: Option<(usize, usize, usize, String, Vec<String>)> = None;
    // Cross-domain questions (a concept from one book, a language from
    // another) rarely co-occur in one sentence. Require a majority only for
    // long queries; short queries keep the two-term floor.
    for (sentence_index, (page_index, sentence)) in sentences.iter().enumerate() {
        let mut matched: Vec<String> = Vec::new();
        for word in sentence.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
            if word.len() < 3 {
                continue;
            }
            for term in terms {
                if !matched.iter().any(|known| known == term) && word_matches(term, word) {
                    matched.push(term.clone());
                }
            }
        }
        if matched.len() < min_match {
            continue;
        }
        if !requirement_terms.is_empty() {
            let hits = matched
                .iter()
                .filter(|term| requirement_terms.contains(term))
                .count();
            if hits < min_requirement {
                continue;
            }
        }
        let score = matched.len();
        let replace = match &best {
            None => true,
            Some((best_score, best_page, best_line, _, _)) => {
                score > *best_score
                    || (score == *best_score
                        && (*page_index, sentence_index) < (*best_page, *best_line))
            }
        };
        if replace {
            best = Some((
                score,
                *page_index,
                sentence_index,
                sentence.clone(),
                matched,
            ));
        }
    }
    best.map(|(_, page, _, quote, matched)| (page + 1, quote, matched))
}

fn best_passage(
    text: &str,
    terms: &[String],
    requirement_terms: &[String],
) -> Option<(usize, String, Vec<String>)> {
    best_passage_sentences(&passage_sentences(text), terms, requirement_terms)
}

/// Which library documents a passage search may draw from. Evidence aspects
/// scope implementation passages to language-named books and concept passages
/// to the remaining books, without creating a second index.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PassageScope<'a> {
    All,
    TitleTerms(&'a [String]),
    WithoutTitleTerms(&'a [String]),
}

impl PassageScope<'_> {
    fn allows(self, relpath: &str) -> bool {
        match self {
            Self::All => true,
            Self::TitleTerms(terms) => title_matches_terms(relpath, terms),
            Self::WithoutTitleTerms(terms) => !title_matches_terms(relpath, terms),
        }
    }

    fn grants_topic(self) -> bool {
        matches!(self, Self::TitleTerms(_))
    }
}

fn title_matches_terms(relpath: &str, terms: &[String]) -> bool {
    relpath.split(|ch: char| !ch.is_alphanumeric()).any(|word| {
        let lower = word.to_ascii_lowercase();
        terms.iter().any(|term| word_matches(term, &lower))
    })
}

/// Search every indexed library document for passages matching `claim`. When
/// `requirement` names a missing concept, at least two of its terms must also
/// occur in the passage. Multiple books are searched and cited independently.
pub(crate) fn passages_for(
    claim: &str,
    requirement: Option<&str>,
    limit: usize,
    cache: &mut BTreeMap<PathBuf, String>,
) -> (bool, Vec<LibraryPassage>) {
    passages_for_scoped(claim, requirement, limit, cache, PassageScope::All)
}

/// The same search under one declared document scope: all documents, only
/// title-matching documents, or all documents except title-matches.
pub(crate) fn passages_for_scoped(
    claim: &str,
    requirement: Option<&str>,
    limit: usize,
    cache: &mut BTreeMap<PathBuf, String>,
    scope: PassageScope<'_>,
) -> (bool, Vec<LibraryPassage>) {
    if !lib::has_entries() {
        return (false, Vec::new());
    }
    let requirement_terms = requirement.map(query_terms).unwrap_or_default();
    let mut terms = query_terms(claim);
    for term in &requirement_terms {
        if !terms.iter().any(|known| known == term) {
            terms.push(term.clone());
        }
    }
    if terms.len() < 2 || limit == 0 {
        return (true, Vec::new());
    }
    let Ok((_, mut ledger)) = lib::sync_entries_with_ledger(None) else {
        return (true, Vec::new());
    };
    if !ledger.config.is_fitted() {
        let _ = lib::reindex();
        if let Ok(reloaded) = lib::ledger::load_default() {
            ledger = reloaded;
        }
    }
    if !ledger.config.is_fitted() {
        return (true, Vec::new());
    }
    let records: Vec<lib::ledger::LedgerRecord> = ledger
        .records
        .values()
        .filter(|record| scope.allows(&record.relpath))
        .cloned()
        .collect();
    if records.is_empty() {
        return (true, Vec::new());
    }
    let min_match = passage_min_match(terms.len());
    let query = terms.join(" ");
    let candidate_count = (limit * 3).clamp(5, 10);
    let ranked = lib::bm25::query_ranked(&records, &query, &ledger.config, candidate_count);
    let mut passages: Vec<LibraryPassage> = Vec::new();
    for (relpath, score) in ranked {
        if score <= 0.0 || passages.len() >= limit {
            continue;
        }
        let Some(record) = ledger.records.get(&relpath) else {
            continue;
        };
        let path = PathBuf::from(&record.abs_path);
        let text = cache
            .entry(path.clone())
            .or_insert_with(|| fs::read_to_string(&path).unwrap_or_default());
        if text.is_empty() {
            continue;
        }
        let Some((page, quote, matched)) = best_passage(text, &terms, &requirement_terms) else {
            continue;
        };
        // A document whose name names a query term (or the declared scope) is
        // on-topic at the two-term floor; an untitled match needs one more
        // term so an incidental word pair (rotation/transform in an HTML book)
        // cannot enter a cross-book passage set.
        let title_hit = scope.grants_topic() || title_matches_terms(&relpath, &terms);
        // An untitled document needs one more matching term than a titled
        // one; if the question has too few terms for that floor it cannot
        // cite there at all.
        let required = if title_hit { min_match } else { min_match + 1 };
        if matched.len() < required {
            continue;
        }
        if passages
            .iter()
            .any(|passage| passage.document == relpath && passage.quote == quote)
        {
            continue;
        }
        passages.push(LibraryPassage {
            document: relpath,
            path: path.clone(),
            page,
            quote,
            score,
            matched,
        });
    }
    (true, passages)
}

/// Batch form of `passages_for` with no requirement: load/sync the ledger once
/// and return one ranked passage list per query. Used by prose write so a
/// multi-claim document does not re-sync the library once per claim.
pub(crate) fn passages_for_many(
    queries: &[String],
    limit: usize,
    cache: &mut BTreeMap<PathBuf, String>,
) -> (bool, Vec<Vec<LibraryPassage>>) {
    let mut out: Vec<Vec<LibraryPassage>> = vec![Vec::new(); queries.len()];
    if !lib::has_entries() {
        return (false, out);
    }
    let Ok((_, mut ledger)) = lib::sync_entries_with_ledger(None) else {
        return (true, out);
    };
    if !ledger.config.is_fitted() {
        let _ = lib::reindex();
        if let Ok(reloaded) = lib::ledger::load_default() {
            ledger = reloaded;
        }
    }
    if !ledger.config.is_fitted() {
        return (true, out);
    }
    let records: Vec<&lib::ledger::LedgerRecord> = ledger.records.values().collect();
    let terms_by_query: Vec<Vec<String>> = queries.iter().map(|q| query_terms(q)).collect();
    let query_strings: Vec<String> = terms_by_query.iter().map(|terms| terms.join(" ")).collect();
    let candidate_count = (limit * 3).clamp(5, 10);
    let ranked_batches = if limit == 0 {
        vec![Vec::new(); queries.len()]
    } else {
        lib::bm25::query_ranked_many_refs(&records, &query_strings, &ledger.config, candidate_count)
    };
    let mut sentence_cache: BTreeMap<PathBuf, Vec<(usize, String)>> = BTreeMap::new();
    for (index, terms) in terms_by_query.iter().enumerate() {
        if terms.len() < 2 || limit == 0 {
            continue;
        }
        let mut passages: Vec<LibraryPassage> = Vec::new();
        for (relpath, score) in &ranked_batches[index] {
            if *score <= 0.0 || passages.len() >= limit {
                continue;
            }
            let Some(record) = ledger.records.get(relpath.as_str()) else {
                continue;
            };
            let path = PathBuf::from(&record.abs_path);
            let text = cache
                .entry(path.clone())
                .or_insert_with(|| fs::read_to_string(&path).unwrap_or_default());
            if text.is_empty() {
                continue;
            }
            let sentences = sentence_cache
                .entry(path.clone())
                .or_insert_with(|| passage_sentences(text));
            let Some((page, quote, matched)) = best_passage_sentences(sentences, terms, &[]) else {
                continue;
            };
            if passages
                .iter()
                .any(|passage| passage.document == *relpath && passage.quote == quote)
            {
                continue;
            }
            passages.push(LibraryPassage {
                document: relpath.clone(),
                path: path.clone(),
                page,
                quote,
                score: *score,
                matched,
            });
        }
        out[index] = passages;
    }
    (true, out)
}

/// Resolve multiple candidate basis documents for an action that needs a book.
/// Name-matched books come first (the language/tool hint), then BM25-ranked
/// candidates; a how-to/code request is tried against each book in order when
/// the first one has no matching example.
pub(crate) fn resolve_basis_candidates(
    question: &str,
    top: usize,
) -> Result<Vec<(String, PathBuf)>, String> {
    convert_missing_folder_pdfs(None);
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "how", "do", "does", "did",
        "can", "use", "using", "run", "in", "to", "on", "of", "a", "an",
    ];
    let mut seen = std::collections::BTreeSet::new();
    let mut tokens: Vec<String> = Vec::new();
    for token in question.split(|ch: char| !ch.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if STOP.contains(&lower.as_str()) {
            continue;
        }
        let capital = token.chars().next().is_some_and(char::is_uppercase);
        let keep = (capital && token.len() >= 2) || token.len() >= 3;
        if keep && seen.insert(lower.clone()) {
            tokens.push(lower);
        }
    }
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = lib::enumerate() {
        for token in &tokens {
            for entry in &entries {
                if entry.kind == lib::EntryKind::File {
                    let words = entry
                        .name
                        .to_ascii_lowercase()
                        .split(|ch: char| !ch.is_alphanumeric())
                        .any(|word| basis_word(word, token));
                    if words && !candidates.iter().any(|(_, path)| path == &entry.path) {
                        candidates.push((entry.name.clone(), entry.path.clone()));
                    }
                }
                for doc in &entry.docs {
                    if !doc.is_text {
                        continue;
                    }
                    let words = doc
                        .relpath
                        .to_ascii_lowercase()
                        .split(|ch: char| !ch.is_alphanumeric())
                        .any(|word| basis_word(word, token));
                    if words && !candidates.iter().any(|(_, path)| path == &doc.text_path) {
                        candidates.push((doc.relpath.clone(), doc.text_path.clone()));
                    }
                }
            }
        }
    }
    // A code request cites its book by name. Falling back only to BM25 for code
    // would answer from the nearest prose, not the source that attests the
    // language; refuse instead when no book carries the domain token.
    if plugin_bash::is_code_request(&crate::plugin_host::clean_action_prompt(question))
        && candidates.is_empty()
    {
        let remedy = if rheo_reason::program_plan::plan_program(question).is_ok() {
            "; or build it from the description: `build <description> into <dir>`"
        } else {
            "; add the book or name a file"
        };
        return Err(format!(
            "refused: no attested source for `{}`{remedy}",
            question.trim()
        ));
    }
    // Append BM25 candidates after the name matches so a second relevant book
    // can answer when the first lacks the matching code example.
    if let Ok(outcome) = lib::resolve_question(&retrieval_hint(question), top.max(3)) {
        let ledger = lib::ledger::load_default().ok();
        let mut ranked: Vec<(String, PathBuf)> = Vec::new();
        for (relpath, score) in &outcome.candidates {
            if *score <= 0.0 {
                continue;
            }
            let path = ledger
                .as_ref()
                .and_then(|ledger| ledger.records.get(relpath))
                .map(|record| PathBuf::from(&record.abs_path));
            if let Some(path) = path {
                ranked.push((relpath.clone(), path));
            }
        }
        if ranked.is_empty() {
            ranked.push((outcome.winner_relpath, outcome.winner_path));
        }
        for (relpath, path) in ranked {
            if candidates.iter().any(|(_, known)| known == &path) {
                continue;
            }
            candidates.push((relpath, path));
            if candidates.len() >= top.clamp(3, 5) {
                break;
            }
        }
    }
    Ok(candidates)
}

/// The retrieval hint for a library guess: the question's content words
/// without its interrogative frame. Delegates to the library crate, which
/// owns the ranking the hint feeds.
fn retrieval_hint(question: &str) -> String {
    lib::retrieval_hint(question)
}

/// Choose the best matching library document for a question.
///
/// New or stale PDFs in linked folders are converted first, so a document
/// dropped into a folder after it was added is searchable without a re-add.
/// Prints the winner to stderr; the ranked list is diagnostic and only shown
/// when `verbose` (`--explain`/`--why`). `top` limits how many candidates are
/// shown (never the winner).
pub(crate) fn resolve_for_question(
    question: &str,
    top: usize,
    cache_dir: Option<&str>,
    verbose: bool,
    quiet: bool,
) -> Result<(String, String, Option<String>), String> {
    convert_missing_folder_pdfs(cache_dir);
    let hint = retrieval_hint(question);
    let mut outcome = lib::resolve_question(&hint, top)?;
    break_near_tie_by_phrase(&mut outcome, &hint);
    let model_id = reorder_candidates_by_shape(&mut outcome, question);
    if let Some(model_id) = &model_id
        && !quiet
    {
        eprintln!("model: {model_id}");
    }
    print_candidates(&outcome, verbose, quiet);
    Ok((
        outcome.winner_path.display().to_string(),
        outcome.winner_relpath,
        model_id,
    ))
}

/// Break near-ties among BM25's top candidates on a multi-word query by
/// counting contiguous case-insensitive phrase occurrences. Never overrides a
/// clear BM25 winner (`> 15%` gap).
fn break_near_tie_by_phrase(outcome: &mut lib::AskOutcome, hint: &str) {
    let words: Vec<&str> = hint.split_whitespace().collect();
    if words.len() < 2 || outcome.candidates.len() < 2 {
        return;
    }
    let top_score = outcome.candidates[0].1;
    if top_score <= 0.0 || outcome.candidates[1].1 < top_score * 0.85 {
        return;
    }
    let phrase = words.join(" ").to_lowercase();
    let Ok(ledger) = lib::ledger::load_default() else {
        return;
    };
    let mut tied_indices: Vec<(usize, usize)> = Vec::new();
    for (idx, (relpath, score)) in outcome.candidates.iter().enumerate().take(5) {
        if *score < top_score * 0.85 {
            break;
        }
        let Some(record) = ledger.records.get(relpath) else {
            tied_indices.push((idx, 0));
            continue;
        };
        let count = fs::read_to_string(&record.abs_path)
            .map(|text| count_phrase_ci(&text, &phrase))
            .unwrap_or(0);
        tied_indices.push((idx, count));
    }
    let Some(&(best_idx, best_count)) = tied_indices
        .iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
    else {
        return;
    };
    let first_count = tied_indices
        .first()
        .map(|&(_, count)| count)
        .unwrap_or(0);
    if best_idx == 0 || best_count <= first_count {
        return;
    }
    let chosen = outcome.candidates.remove(best_idx);
    let relpath = chosen.0.clone();
    outcome.candidates.insert(0, chosen);
    if let Some(record) = ledger.records.get(&relpath) {
        let path = PathBuf::from(&record.abs_path);
        if path.is_file() {
            outcome.winner_path = path;
            outcome.winner_relpath = relpath;
        }
    }
}

fn count_phrase_ci(text: &str, phrase_lower: &str) -> usize {
    if phrase_lower.is_empty() {
        return 0;
    }
    text.to_ascii_lowercase().matches(phrase_lower).count()
}

/// The discourse shape a question asks for, when the model can distinguish it.
fn question_scheme(question: &str) -> Option<&'static str> {
    let lower = question.trim().to_ascii_lowercase();
    if lower.starts_with("compare ")
        || lower.contains("difference between")
        || lower.contains(" differ from ")
        || lower.starts_with("how does ") && lower.contains(" differ ")
    {
        return Some("contrast");
    }
    if lower.starts_with("why ") || lower.starts_with("why does ") {
        return Some("argument");
    }
    if lower.starts_with("what example ") || lower.starts_with("give an example of ") {
        return Some("example");
    }
    if lower.starts_with("what is ")
        || lower.starts_with("what are ")
        || lower.starts_with("define ")
        || lower.starts_with("who is ")
    {
        return Some("definition");
    }
    None
}

/// Model-assisted proposal: among BM25 candidates, prefer documents whose
/// learned provenance contains a shape matching the question's form. The model
/// never rewrites the answer or supplies a citation; it only reorders existing
/// library candidates, and only when the chosen model version is valid.
fn reorder_candidates_by_shape(outcome: &mut lib::AskOutcome, question: &str) -> Option<String> {
    let scheme = question_scheme(question)?;
    let dir = rheo_host::model::model_dir(None).ok()?;
    let model = rheo_host::model::load(&dir).ok()??;
    let mut matching: BTreeMap<String, usize> = BTreeMap::new();
    let mut total: BTreeMap<String, usize> = BTreeMap::new();
    for shape in &model.shapes {
        // Document block forms steer document/codegen structure; they are not
        // discourse shapes and must not dilute the question-form ratio.
        if shape.scheme == rheo_host::form_blocks::DOCUMENT_SCHEME {
            continue;
        }
        for item in &shape.provenance {
            let Some(source) = item.source.strip_prefix("library:") else {
                continue;
            };
            *total.entry(source.to_string()).or_default() += 1;
            if shape.scheme == scheme {
                *matching.entry(source.to_string()).or_default() += 1;
            }
        }
    }
    if matching.is_empty() {
        return None;
    }
    let score = |relpath: &str| -> f64 {
        let matched = matching.get(relpath).copied().unwrap_or(0) as f64;
        let all = total.get(relpath).copied().unwrap_or(0).max(1) as f64;
        matched / all
    };
    let original_order = outcome.candidates.clone();
    let top_ratio = original_order
        .first()
        .map(|(relpath, _)| score(relpath))
        .unwrap_or(0.0);
    let mut candidates = original_order.clone();
    candidates.sort_by(|left, right| {
        score(&right.0)
            .partial_cmp(&score(&left.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let first = candidates.first()?.clone();
    let changed = outcome
        .candidates
        .first()
        .is_none_or(|(relpath, _)| relpath != &first.0);
    let candidate_ratio = score(&first.0);
    if shape_reorder_is_worthwhile(changed, candidate_ratio, top_ratio) {
        outcome.candidates = candidates;
        let ledger = lib::ledger::load_default().ok();
        let path = ledger
            .as_ref()
            .and_then(|ledger| ledger.records.get(&first.0))
            .map(|record| PathBuf::from(&record.abs_path))
            .filter(|path| path.is_file())
            .or_else(|| {
                let direct = lib::library_dir().join(&first.0);
                direct.is_file().then_some(direct)
            })?;
        outcome.winner_path = path;
        outcome.winner_relpath = first.0.clone();
    } else {
        outcome.candidates = original_order;
    }
    Some(model.model_id)
}

/// Shape form is a weak prior, not a verdict. A reorder must clear both an
/// absolute form ratio and a meaningful improvement over BM25's winner, so a
/// thin shape-mix difference cannot turn an attested answer into an unknown on
/// a near-tie.
fn shape_reorder_is_worthwhile(changed: bool, candidate_ratio: f64, top_ratio: f64) -> bool {
    const MIN_SHAPE_RATIO: f64 = 0.5;
    const MIN_RATIO_IMPROVEMENT: f64 = 0.15;
    changed
        && candidate_ratio >= MIN_SHAPE_RATIO
        && candidate_ratio >= top_ratio + MIN_RATIO_IMPROVEMENT
}

/// Rank the documents directly inside an explicit folder (`ask <folder> "q"`).
pub(crate) fn resolve_folder(
    folder: &Path,
    question: &str,
    top: usize,
    cache_dir: Option<&str>,
    refresh: bool,
    quiet: bool,
) -> Result<(String, String), String> {
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("folder");
    let (converted, _) = convert_folder_pdfs(folder, name, cache_dir, refresh);
    if converted > 0 {
        eprintln!(
            "library: converted {converted} PDF(s) in {}",
            folder.display()
        );
    }
    let outcome = lib::resolve_in_folder(folder, question, top)?;
    print_candidates(&outcome, true, quiet);
    Ok((
        outcome.winner_path.display().to_string(),
        outcome.winner_relpath,
    ))
}

/// Convert new or stale PDFs in every linked folder before a library query.
/// Only missing extractions run; `add --refresh` is the explicit reconvert.
pub(crate) fn convert_missing_folder_pdfs(cache_dir: Option<&str>) {
    let Ok(entries) = lib::enumerate() else {
        return;
    };
    for entry in entries
        .iter()
        .filter(|entry| entry.kind == lib::EntryKind::Folder && !entry.broken)
    {
        let (converted, _) = convert_folder_pdfs(&entry.path, &entry.name, cache_dir, false);
        if converted > 0 {
            eprintln!("library: converted {converted} PDF(s) in {}", entry.name);
        }
    }
}

fn print_candidates(outcome: &lib::AskOutcome, verbose: bool, quiet: bool) {
    if quiet {
        return;
    }
    eprintln!("library: {}", outcome.winner_relpath);
    if outcome.full_reindex {
        eprintln!("  (ledger reindexed)");
    }
    if !verbose {
        return;
    }
    for (rank, (name, score)) in outcome.candidates.iter().enumerate() {
        eprintln!("  {}. {name}  ({score:.3})", rank + 1);
    }
}

fn resolve_entry_name(target: &str) -> Result<String, String> {
    let entries = lib::enumerate()?;
    let canonical = Path::new(target).canonicalize().ok();
    let chosen = entries.iter().find(|entry| {
        entry.name.eq_ignore_ascii_case(target)
            || exact_name(entry, target)
            || canonical.as_ref().is_some_and(|target| {
                entry.path.canonicalize().ok().as_deref() == Some(target.as_path())
            })
    });
    chosen
        .map(|entry| entry.name.clone())
        .ok_or_else(|| format!("no library entry matching `{target}`; use `rheo add` first"))
}

fn name_matches(entry: &lib::Entry, query: &str) -> bool {
    let query = query.trim();
    !query.is_empty()
        && (entry.name.eq_ignore_ascii_case(query)
            || stem(entry).eq_ignore_ascii_case(query)
            || entry
                .name
                .to_ascii_lowercase()
                .starts_with(&query.to_ascii_lowercase()))
}

fn exact_name(entry: &lib::Entry, query: &str) -> bool {
    entry.name.eq_ignore_ascii_case(query) || stem(entry).eq_ignore_ascii_case(query)
}

fn stem(entry: &lib::Entry) -> &str {
    Path::new(&entry.name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(&entry.name)
}

/// The text paths a library tag names. A folder entry yields its flattened
/// text docs; a file entry yields the file itself.
pub(crate) fn scope_paths(tag: &str) -> Result<Vec<PathBuf>, String> {
    let tag = tag.trim();
    if tag.is_empty() {
        return Err("library entry name is empty".to_string());
    }
    let entries = lib::enumerate()?;
    let entry = entries
        .iter()
        .find(|entry| exact_name(entry, tag))
        .or_else(|| entries.iter().find(|entry| name_matches(entry, tag)))
        .ok_or_else(|| format!("no library entry named `{tag}`"))?;
    let paths: Vec<PathBuf> = match entry.kind {
        lib::EntryKind::File => vec![entry.path.clone()],
        lib::EntryKind::Folder => entry
            .docs
            .iter()
            .filter(|doc| doc.is_text)
            .map(|doc| doc.text_path.clone())
            .collect(),
    };
    if paths.is_empty() {
        return Err(format!("library entry `{tag}` has no text documents"));
    }
    Ok(paths)
}

fn entry_kind(entry: &lib::Entry) -> &'static str {
    match entry.kind {
        lib::EntryKind::Folder => "folder",
        lib::EntryKind::File => "file",
    }
}

/// Per-entry view for `ls`: page and index counts come from the ledger, totals
/// from the library itself.
#[derive(Default)]
struct EntryStat {
    indexed: usize,
    total: usize,
    pages: usize,
    source: String,
}

fn entry_stats(ledger: &lib::Ledger, entries: &[lib::Entry]) -> BTreeMap<String, EntryStat> {
    let mut stats: BTreeMap<String, EntryStat> = entries
        .iter()
        .map(|entry| {
            let total = match entry.kind {
                lib::EntryKind::Folder => entry.docs.len(),
                lib::EntryKind::File => 1,
            };
            (
                entry.name.clone(),
                EntryStat {
                    total,
                    source: entry.source.clone(),
                    ..EntryStat::default()
                },
            )
        })
        .collect();
    for record in ledger.records.values() {
        if let Some(stat) = stats.get_mut(&record.entry_name) {
            if record.is_searchable() {
                stat.indexed += 1;
            }
            stat.pages += record.pages;
            if stat.source.is_empty() {
                stat.source = record.source.clone();
            }
        }
    }
    stats
}

fn print_sync(outcome: &lib::SyncOutcome) {
    let mode = if outcome.full_reindex {
        "full reindex"
    } else {
        "incremental"
    };
    println!(
        "index: {mode} — {} embedded, {} reused, {} removed, {} pending",
        outcome.embedded, outcome.reused, outcome.removed, outcome.pending
    );
    if outcome.pending > 0 {
        println!(
            "index: {} document(s) have no converted text yet and are not searchable;              convert them with `rheo add <folder>` (or wait for the running conversion)",
            outcome.pending
        );
    }
}

fn sanitize_name(raw: &str) -> String {
    let sanitized: String = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim_matches('_');
    if trimmed.is_empty() {
        "document".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(unix)]
fn symlink_dir(target: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link).map_err(|error| format!("{}: {error}", link.display()))
}

#[cfg(not(unix))]
fn symlink_dir(_target: &Path, link: &Path) -> Result<(), String> {
    Err(format!(
        "{}: folder symlinks are only supported on Unix",
        link.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_library_tag_is_not_a_scope() {
        assert!(scope_paths("").is_err());
        assert!(scope_paths("   ").is_err());
    }

    #[test]
    fn prefix_matching_does_not_stretch_short_terms() {
        assert!(!word_matches("metal", "met"));
        assert!(!word_matches("file", "filter"));
        assert!(word_matches("transform", "transformations"));
        assert!(word_matches("rotational", "rotation"));
        assert!(word_matches("read", "reading"));
    }

    #[test]
    fn retrieval_hint_drops_the_interrogative_frame() {
        // The frame's rhetoric (`difference between`, the conjunction) can
        // outrank the content words in BM25 length normalization and crown
        // the wrong book; the guess ranks content words only.
        assert_eq!(
            retrieval_hint("What is the difference between the liver and the kidney?"),
            "liver kidney"
        );
        assert_eq!(
            retrieval_hint("how does dialysis differ from kidney transplant?"),
            "dialysis kidney transplant"
        );
        assert_eq!(retrieval_hint("What is cancer?"), "cancer");
        assert_eq!(retrieval_hint(""), "");
    }

    #[test]
    fn a_library_passage_needs_matching_terms_and_names_its_page() {
        let terms = query_terms("bouncing ball reflects velocity at edge");
        let requirement = query_terms("reflect a velocity at an edge");
        let text = "A bouncing ball reflects its velocity at an edge.\n\u{c}\nA door is open.";
        let (page, quote, matched) = best_passage(text, &terms, &requirement).expect("passage");
        assert_eq!(page, 1);
        assert!(quote.contains("bouncing ball"), "{quote}");
        assert!(matched.len() >= 3, "{matched:?}");
        assert!(best_passage("A door is open.", &terms, &requirement).is_none());
        assert!(
            best_passage(
                "The velocity of a ball thrown upward changes.",
                &terms,
                &requirement
            )
            .is_none(),
            "two incidental words without the requirement must not cite"
        );
    }

    #[test]
    fn a_library_passage_is_a_complete_sentence_not_a_bibliography_or_hyphen_fragment() {
        let terms = query_terms("Clifford algebra");
        let text = "\
Bass, H. (1967). Clifford algebras and spinor norms over a commutative ring', Am. J. Math. 96,
\u{c}The Clifford alge-
bra is associative.
\u{c}By introducing additional structure, we convert these groupoids into orthogonal and symplectic Clifford algebras respectively.";
        let (page, quote, _) = best_passage(text, &terms, &[]).expect("passage");
        assert_eq!(page, 2, "{quote}");
        assert_eq!(quote, "The Clifford algebra is associative.", "{quote}");
        assert!(!quote.contains("Am. J."), "{quote}");
        assert!(quote.ends_with('.'), "{quote}");
    }

    #[test]
    fn a_thin_shape_ratio_difference_does_not_override_bm25() {
        assert!(!shape_reorder_is_worthwhile(true, 0.25, 0.142));
        assert!(!shape_reorder_is_worthwhile(true, 0.40, 0.10));
        assert!(shape_reorder_is_worthwhile(true, 1.0, 0.333));
        assert!(!shape_reorder_is_worthwhile(false, 1.0, 0.0));
    }

    #[test]
    fn sanitize_name_keeps_alnum_dash_underscore() {
        assert_eq!(
            sanitize_name("Learning the bash Shell"),
            "Learning_the_bash_Shell"
        );
        assert_eq!(sanitize_name("..."), "document");
    }
}
