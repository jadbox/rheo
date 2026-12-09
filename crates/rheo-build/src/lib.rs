//! Typed construction: parse one sentence into a small goal tree, solve it
//! into a typed artifact, and render it through one target profile.
//!
//! This is deliberately not a general English parser. A sentence is accepted
//! only when it matches the construction grammar; unknown tags, empty item
//! lists, and ambiguous destinations refuse.

mod profile;
mod rewrite;

use profile::Target;
use std::path::PathBuf;

pub use rheo_effect::{
    ArgKind, Args, EffectDefinition, Page, PageCatalog, PageEffect, PagePart, RenderClass, Row,
    StateRow,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    HtmlList {
        ordered: bool,
        items: Vec<String>,
    },
    HtmlElement {
        tag: String,
        children: Vec<String>,
    },
    MarkdownList {
        ordered: bool,
        items: Vec<String>,
    },
    MarkdownTable {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    MarkdownHeading {
        level: u8,
        text: String,
    },
    RustFunction {
        name: String,
        body: Box<Goal>,
    },
    /// An HTTP server over one page, optionally at one route.
    RustServer {
        route: Option<String>,
        page: Page,
    },
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceBasis {
    None,
    Explicit,
    Scope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSpec {
    Literal,
    Pages {
        path: Option<String>,
        first: usize,
        last: usize,
    },
    Sections {
        path: Option<String>,
    },
}

impl SourceSpec {
    pub fn path(&self) -> Option<&str> {
        match self {
            SourceSpec::Pages { path, .. } | SourceSpec::Sections { path } => path.as_deref(),
            SourceSpec::Literal => None,
        }
    }

    /// True when the sentence names a source kind but not its document.
    /// Returns `true` when `matches!( self, SourceSpec::Pages { path: None, .. } | SourceSpec::Sections { path: None } )`.
    pub fn needs_scope(&self) -> bool {
        matches!(
            self,
            SourceSpec::Pages { path: None, .. } | SourceSpec::Sections { path: None }
        )
    }

    pub fn bind(&mut self, document: &str) {
        match self {
            SourceSpec::Pages { path, .. } | SourceSpec::Sections { path } => {
                *path = Some(document.to_string());
            }
            SourceSpec::Literal => {}
        }
    }

    pub fn describe(&self) -> String {
        match self {
            SourceSpec::Literal => "a literal".to_string(),
            SourceSpec::Pages { first, last, .. } if first == last => format!("page {first}"),
            SourceSpec::Pages { first, last, .. } => format!("pages {first}-{last}"),
            SourceSpec::Sections { .. } => "the section titles".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub source: SourceSpec,
    pub goal: Goal,
    pub destination: Option<PathBuf>,
    pub basis: SourceBasis,
}

/// Bind an unnamed source to the one document explicitly in scope. Zero or more
/// than one document refuses; an explicit source is never overridden.
pub fn bind_scope(request: &mut Request, documents: &[String]) -> Result<(), String> {
    if !request.source.needs_scope() {
        return Ok(());
    }
    match documents {
        [] => Err(format!(
            "{} needs a source document; pass --document or name it in the prompt",
            request.source.describe()
        )),
        [one] => {
            request.source.bind(one);
            Ok(())
        }
        _ => Err(format!(
            "{} is ambiguous: more than one document is in scope; name one",
            request.source.describe()
        )),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePage {
    pub number: usize,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSection {
    pub title: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceData {
    pub pages: Vec<SourcePage>,
    pub sections: Vec<SourceSection>,
}

impl SourceData {
    pub fn from_text(text: &str) -> Self {
        let pages = rheo_read::reader::pages(text)
            .into_iter()
            .map(|page| SourcePage {
                number: page.number,
                text: page.text,
            })
            .collect();
        let sections = rheo_read::structure::detect(text)
            .into_iter()
            .map(|scope| SourceSection {
                title: scope.title,
                start: scope.start,
                end: scope.end,
            })
            .collect();
        Self { pages, sections }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Artifact {
    Html(Html),
    Markdown(Markdown),
    Rust(Rust),
    /// Any LSP language. The language id travels with the source so the
    /// service can fence it (`go`, `python`, `typescript`, …); the artifact is
    /// not a separate variant per language.
    Code {
        language: String,
        source: String,
    },
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Html {
    List { ordered: bool, items: Vec<String> },
    Element { tag: String, children: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Markdown {
    List {
        ordered: bool,
        items: Vec<String>,
    },
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Heading {
        level: u8,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rust {
    Function { name: String, body: Box<Rust> },
    StringLiteral(String),
    Server { route: Option<String>, page: Page },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    pub artifact: Artifact,
    pub destination: Option<PathBuf>,
    pub source: Option<String>,
    pub basis: SourceBasis,
    /// The branch assumption, when the artifact is a counterfactual projection.
    pub assumption: Option<String>,
}

/// A typed branch result, independent of the reasoner that produced it.
/// `project_branch` turns it into a constructed report; the assumption is
/// carried into `Build` so the plan can name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchProjection {
    pub query: String,
    pub assumption: String,
    pub before: String,
    pub after: String,
    pub changed: bool,
    pub witnesses: Vec<BranchWitness>,
    pub destination: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchWitness {
    pub document: String,
    pub page: usize,
    pub range_end: usize,
    pub sentence: String,
    pub tier: String,
}

/// Render a branch result as a Markdown report. The artifact is `constructed`:
/// it projects a hypothetical branch, never an observed fact. If a destination
/// is set, the plan writes it; the report names the assumption.
pub fn project_branch(projection: BranchProjection) -> Result<Build, String> {
    let assumption = projection.assumption.trim();
    let query = projection.query.trim();
    if assumption.is_empty() {
        return Err("a branch projection needs an assumption".to_string());
    }
    if query.is_empty() {
        return Err("a branch projection needs a query".to_string());
    }
    let mut out = String::from("# Branch report\n\n");
    out.push_str(&format!("- assumption: `{assumption}`\n"));
    out.push_str(&format!("- query: `{query}`\n"));
    out.push_str(&format!("- before: {}\n", projection.before));
    out.push_str(&format!("- after: {}\n", projection.after));
    out.push_str(&format!("- changed: {}\n\n", projection.changed));
    if projection.witnesses.is_empty() {
        out.push_str("No witnesses in this branch.\n");
    } else {
        out.push_str("| document | pages | sentence | tier |\n");
        out.push_str("| --- | --- | --- | --- |\n");
        for witness in &projection.witnesses {
            let pages = if witness.page == witness.range_end {
                format!("p{}", witness.page)
            } else {
                format!("p{}–p{}", witness.page, witness.range_end)
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                profile::markdown_escape(&witness.document),
                pages,
                profile::markdown_escape(&witness.sentence),
                profile::markdown_escape(&witness.tier),
            ));
        }
    }
    out.push_str("\nconstructed, not observed.\n");
    Ok(Build {
        artifact: Artifact::Text(out),
        destination: projection.destination,
        source: None,
        basis: SourceBasis::None,
        assumption: Some(assumption.to_string()),
    })
}

/// A creation request names a code artifact, whether or not the typed grammar
/// can build it. This only routes; it never licenses a synthesis.
/// Returns `true` when `verb && artifact`.
pub fn code_request(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    let verb = [
        "code ",
        "implement ",
        "write a ",
        "create a ",
        "build a ",
        "make a ",
    ]
    .iter()
    .any(|cue| lower.starts_with(cue));
    let artifact = [
        "function", "server", "program", "app", "module", "script", "page", "html", "rust",
        "python",
    ]
    .iter()
    .any(|noun| lower.contains(noun));
    verb && artifact
}

/// The construction grammar's closed goal set, named in a refusal.
pub const GOAL_BOUNDARY: &str = "HTML list/element, Markdown list/table/heading, a Rust function over a text/HTML/Markdown body, a Rust web server over one text/effect page (optionally one route), or text";

/// The refusal a construction outside the closed goal set names. One writer:
/// the CLI's answer envelope and a bare `-p` run say the same sentence.
pub fn refusal(prompt: &str) -> String {
    format!(
        "`{}` names no constructible goal. I build: {GOAL_BOUNDARY}. For a whole program from one sentence, use `build <description> into <dir>`.",
        prompt.trim()
    )
}

pub fn recognizes(prompt: &str) -> bool {
    let text = prompt.trim();
    canonical_recognizes(&text.to_ascii_lowercase())
        || rewrite::canonical(text)
            .is_some_and(|canonical| canonical_recognizes(&canonical.to_ascii_lowercase()))
}

fn canonical_recognizes(lower: &str) -> bool {
    profile::target_of(lower).is_some()
        || (profile::VERBS
            .iter()
            .any(|verb| lower.starts_with(&format!("{verb} ")))
            && profile::SOURCE_TAILS
                .iter()
                .any(|tail| lower.contains(tail)))
}

/// Apply a chat follow-up to the previous construction request. Only an
/// explicit substitution (`make it say <new> instead of <old>`) is accepted;
/// a bare pronoun has no antecedent the engine can resolve.
/// Verbs that revise an existing artifact. One closed class; the object after
/// the verb decides whether this is a pronoun frame (`make it say …`) or an
/// explicit `change <old> to <new>`. The verb list is not crossed with
/// particles: `to` and `say` are stripped as optional slots.
const REVISE_VERBS: &[&str] = &["make", "change", "remake", "update", "set", "edit", "have"];

/// A follow-up edit on the previous construction request.
enum Revision {
    /// Replace the value slot.
    Value {
        new: String,
        expected: Option<String>,
        said: bool,
    },
    /// Add a declared feature to the artifact.
    ViewCounter,
}

/// Apply a chat follow-up to the previous construction request.
///
/// A revision either replaces the typed value slot or adds a declared feature.
/// When the old value is omitted (`make it say hello cat`) it is read from the
/// previous request's goal, so the surface never has to guess which phrase to
/// replace. An explicit `instead of <old>` is a guard: it must match the typed
/// slot or the revision refuses.
/// Returns the value when `!(!same_value(&old, &slot))`, or `None` otherwise.
pub fn apply_followup(previous: &str, followup: &str) -> Option<String> {
    match revision(followup)? {
        Revision::Value {
            new,
            expected,
            said,
        } => {
            let slot = value_slot(previous)?;
            let old = match expected {
                Some(old) => old,
                None if said => slot.clone(),
                None => return None,
            };
            if !same_value(&old, &slot) {
                return None;
            }
            replace_ci(previous, &old, &new)
        }
        Revision::ViewCounter => {
            let page = value_slot(previous)?;
            // The render-counter grammar is the one declared counter: every
            // GET increments and the page shows the count. Synthesize its
            // canonical sentence from the typed page, not from the surface.
            Some(format!(
                "Code a rust web server that returns {page} with a number that is the number of times the page is rendered"
            ))
        }
    }
}

/// Parse a follow-up edit. `said` is true for `make it say …`; without an
/// expected old value, the frame must say it in order to be a value revision
/// rather than an instruction (`make it write to a file`).
fn revision(text: &str) -> Option<Revision> {
    let mut tail = text.trim().trim_end_matches(['.', '?', '!']).trim();
    for cue in ["now ", "and ", "then ", "ok ", "okay "] {
        if let Some(rest) = plugin_api::strip_prefix_ci(tail, cue) {
            tail = rest.trim();
        }
    }
    if is_view_counter(tail) {
        return Some(Revision::ViewCounter);
    }
    if let Some(rest) = plugin_api::strip_prefix_ci(tail, "replace ") {
        let (old, new) = rewrite::split_ci(rest, " with ")?;
        let (old, new) = (clean_value(old), clean_value(new));
        return (!old.is_empty() && !new.is_empty()).then_some(Revision::Value {
            new,
            expected: Some(old),
            said: false,
        });
    }
    let (verb, rest) = tail.split_once(' ')?;
    if !REVISE_VERBS
        .iter()
        .any(|known| verb.eq_ignore_ascii_case(known))
    {
        return None;
    }
    let rest = rest.trim();
    if let Some((object, after)) = rest.split_once(' ')
        && is_pronoun(object)
    {
        let mut after = plugin_api::strip_prefix_ci(after, "to ").unwrap_or(after).trim();
        let said = plugin_api::strip_prefix_ci(after, "say ").is_some();
        if let Some(rest) = plugin_api::strip_prefix_ci(after, "say ") {
            after = rest.trim();
        }
        let (new, expected) = substitution(after)?;
        return Some(Revision::Value {
            new,
            expected,
            said,
        });
    }
    // `change hello world to hello cat`
    let (old, new) = rewrite::split_ci(rest, " to ")?;
    let (old, new) = (clean_value(old), clean_value(new));
    (!old.is_empty() && !new.is_empty()).then_some(Revision::Value {
        new,
        expected: Some(old),
        said: false,
    })
}

/// One declared feature: a view counter. A generic counter is a different
/// artifact (a form/button), so only view/visit wording is accepted.
fn is_view_counter(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    (lower.contains("counter") && (lower.contains("view") || lower.contains("visit")))
        || lower.contains("view count")
        || lower.contains("visit count")
}

/// Split the value from its optional guard: `hello cat instead of hello world`.
fn substitution(text: &str) -> Option<(String, Option<String>)> {
    let (new, old) = rewrite::split_ci(text, " instead of ")
        .or_else(|| rewrite::split_ci(text, " rather than "))
        .map_or((text, None), |(new, old)| (new, Some(old)));
    let new = clean_value(new);
    if new.is_empty() {
        return None;
    }
    Some((new, old.map(clean_value).filter(|old| !old.is_empty())))
}

fn is_pronoun(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "it" | "that" | "this" | "them"
    )
}

fn clean_value(text: &str) -> String {
    text.trim()
        .trim_matches(['"', '\'', '“', '”', '‘', '’'])
        .trim()
        .to_string()
}

fn same_value(left: &str, right: &str) -> bool {
    left.trim().eq_ignore_ascii_case(right.trim())
}

/// The value slot of the previous request. A new artifact family adds one arm
/// here, not a new verb list.
fn value_slot(previous: &str) -> Option<String> {
    match parse_request(previous).ok()??.goal {
        Goal::RustServer { page, .. } => page.single_text().or_else(|| {
            // A state page's text is one of its parts; the first non-empty one
            // is the value a follow-up names.
            page.parts.iter().find_map(|part| match part {
                PagePart::Text(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
                _ => None,
            })
        }),
        _ => None,
    }
}

/// Replace the first whole-word occurrence of `from`, preserving the case of
/// everything around it.
fn replace_ci(text: &str, from: &str, to: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find(&from.to_ascii_lowercase())?;
    let before = text[..at].chars().next_back();
    let after = text[at + from.len()..].chars().next();
    if before.is_some_and(|ch| ch.is_alphanumeric()) || after.is_some_and(|ch| ch.is_alphanumeric())
    {
        return None;
    }
    Some(format!("{}{}{}", &text[..at], to, &text[at + from.len()..]))
}

pub fn parse(prompt: &str) -> Result<Option<Build>, String> {
    let Some(request) = parse_request(prompt)? else {
        return Ok(None);
    };
    if request.source != SourceSpec::Literal {
        return Err("source construction requires a document loader".to_string());
    }
    let artifact = solve(request.goal)?;
    Ok(Some(Build {
        artifact,
        destination: request.destination,
        source: None,
        basis: SourceBasis::None,
        assumption: None,
    }))
}

/// Whether the builder *claims* a sentence: it names a target **and** the
/// grammar types it. A target-prefixed sentence the grammar cannot type is not
/// a construct here; another adapter gets the sentence and its own refusal.
/// Returns `true` when `recognizes(prompt) && parse_request(prompt).ok().flatten().is_some()`.
pub fn claims(prompt: &str) -> bool {
    recognizes(prompt) && parse_request(prompt).ok().flatten().is_some()
}

pub fn parse_request(prompt: &str) -> Result<Option<Request>, String> {
    let text = prompt.trim().trim_end_matches(['.', '?']);
    if canonical_recognizes(&text.to_ascii_lowercase()) {
        return parse_canonical(text);
    }
    match rewrite::canonical(text) {
        Some(canonical) if canonical_recognizes(&canonical.to_ascii_lowercase()) => {
            parse_canonical(&canonical)
        }
        _ => Ok(None),
    }
}

fn parse_canonical(text: &str) -> Result<Option<Request>, String> {
    let (body, destination) = split_destination(text);
    if let Some((source, prefix)) = parse_source(&body)? {
        let goal = source_goal(prefix, &source)?;
        let basis = if source.needs_scope() {
            SourceBasis::Scope
        } else {
            SourceBasis::Explicit
        };
        return Ok(Some(Request {
            source,
            goal,
            destination,
            basis,
        }));
    }
    Ok(Some(Request {
        source: SourceSpec::Literal,
        goal: parse_goal(&body)?,
        destination,
        basis: SourceBasis::None,
    }))
}

pub fn source_path(prompt: &str) -> Option<String> {
    parse_request(prompt)
        .ok()
        .flatten()?
        .source
        .path()
        .map(str::to_string)
}

fn parse_goal(body: &str) -> Result<Goal, String> {
    let lower = body.to_ascii_lowercase();
    let Some((target, offset)) = profile::target_of(&lower) else {
        return Err("expected a construction target such as `an html list`".to_string());
    };
    let rest = body[offset..].trim_start();
    match target {
        Target::Html => parse_html(rest),
        Target::RustFunction => parse_rust_function(rest),
        Target::RustServer => parse_rust_server(rest),
        Target::Markdown => parse_markdown(rest),
    }
}

fn parse_source(body: &str) -> Result<Option<(SourceSpec, &str)>, String> {
    let lower = body.to_ascii_lowercase();
    let Some(index) = lower.find(" from ") else {
        return Ok(None);
    };
    let prefix = body[..index].trim();
    let source = body[index + " from ".len()..].trim();
    let source_lower = source.to_ascii_lowercase();
    let source = source_lower
        .strip_prefix("the ")
        .map(|_| &source["the ".len()..])
        .unwrap_or(source);
    let source = source.trim();

    if let Some(rest) = strip_prefixes(source, &["pages ", "page "]) {
        let (range, path) = match rest.split_once(" of ") {
            Some((range, path)) => (range, Some(clean_source_path(path)?)),
            None => (rest, None),
        };
        let (first, last) = parse_range(range)?;
        return Ok(Some((SourceSpec::Pages { path, first, last }, prefix)));
    }
    if let Some(path) = section_source(source) {
        return Ok(Some((SourceSpec::Sections { path: path? }, prefix)));
    }
    Ok(None)
}

/// `section titles [of <doc>]`, `chapters [in <doc>]`, and their siblings.
fn section_source(source: &str) -> Option<Result<Option<String>, String>> {
    for cue in [
        "section titles",
        "section headings",
        "chapter titles",
        "chapter headings",
        "chapters",
        "sections",
        "headings",
    ] {
        let Some(rest) = strip_prefixes(source, &[cue]) else {
            continue;
        };
        let rest = rest.trim();
        if rest.is_empty() {
            return Some(Ok(None));
        }
        if let Some(doc) = rest
            .strip_prefix("of ")
            .or_else(|| rest.strip_prefix("in "))
        {
            return Some(clean_source_path(doc).map(Some));
        }
        return Some(Err(format!("expected `{cue} of <document>`")));
    }
    None
}

fn clean_source_path(path: &str) -> Result<String, String> {
    let path = path.trim().trim_matches('"');
    if path.is_empty() {
        Err("the source needs a document path".to_string())
    } else {
        Ok(path.to_string())
    }
}

fn parse_range(range: &str) -> Result<(usize, usize), String> {
    let range = range.replace(['–', '—'], "-");
    let normalized = range.to_ascii_lowercase().replace(" to ", "-");
    let (first, last) = if let Some((first, last)) = normalized.split_once('-') {
        (first.trim(), last.trim())
    } else if let Some((first, last)) = normalized.split_once("..") {
        (first.trim(), last.trim())
    } else {
        (normalized.trim(), normalized.trim())
    };
    let first = first
        .parse()
        .map_err(|_| format!("`{range}` is not a page range"))?;
    let last = last
        .parse()
        .map_err(|_| format!("`{range}` is not a page range"))?;
    if first == 0 || last < first {
        return Err(format!("`{range}` is not a page range"));
    }
    Ok((first, last))
}

fn source_goal(prefix: &str, source: &SourceSpec) -> Result<Goal, String> {
    let lower = prefix.to_ascii_lowercase();
    let ordered =
        lower.contains("numbered") || (lower.contains("ordered") && !lower.contains("unordered"));
    if lower.contains("markdown") && lower.contains("list") {
        return Ok(Goal::MarkdownList {
            ordered,
            items: Vec::new(),
        });
    }
    if (lower.contains("html") && lower.contains("list")) || lower.contains("bulleted list") {
        return Ok(Goal::HtmlList {
            ordered,
            items: Vec::new(),
        });
    }
    if lower.contains("markdown")
        || lower.contains("text")
        || lower.contains("file")
        || matches!(source, SourceSpec::Pages { .. })
    {
        return Ok(Goal::Text);
    }
    Err(
        "expected `make a markdown file`, `make an html list`, or `make a markdown list`"
            .to_string(),
    )
}

pub fn solve_request(request: Request, source: &SourceData) -> Result<Build, String> {
    let document = request.source.path().map(str::to_string);
    let basis = request.basis;
    let artifact = match &request.source {
        SourceSpec::Literal => solve(request.goal)?,
        SourceSpec::Pages { first, last, .. } => {
            let pages: Vec<&SourcePage> = source
                .pages
                .iter()
                .filter(|page| page.number >= *first && page.number <= *last)
                .collect();
            if pages.is_empty() {
                return Err(format!("no pages {first}-{last} in the source"));
            }
            match request.goal {
                Goal::Text => Artifact::Text(
                    pages
                        .iter()
                        .map(|page| page.text.trim())
                        .collect::<Vec<_>>()
                        .join("\n\n"),
                ),
                Goal::HtmlList { ordered, .. } => Artifact::Html(Html::List {
                    ordered,
                    items: page_titles(&pages),
                }),
                Goal::MarkdownList { ordered, .. } => Artifact::Markdown(Markdown::List {
                    ordered,
                    items: page_titles(&pages),
                }),
                _ => {
                    return Err(
                        "a page source supports text, a markdown list, or an html list".to_string(),
                    );
                }
            }
        }
        SourceSpec::Sections { .. } => {
            let titles: Vec<String> = source.sections.iter().map(|s| s.title.clone()).collect();
            if titles.is_empty() {
                return Err("the document has no detected sections".to_string());
            }
            match request.goal {
                Goal::Text => Artifact::Text(titles.join("\n")),
                Goal::HtmlList { ordered, .. } => Artifact::Html(Html::List {
                    ordered,
                    items: titles,
                }),
                Goal::MarkdownList { ordered, .. } => Artifact::Markdown(Markdown::List {
                    ordered,
                    items: titles,
                }),
                _ => {
                    return Err(
                        "a section source supports text, a markdown list, or an html list"
                            .to_string(),
                    );
                }
            }
        }
    };
    Ok(Build {
        artifact,
        destination: request.destination,
        source: document,
        basis,
        assumption: None,
    })
}

fn page_titles(pages: &[&SourcePage]) -> Vec<String> {
    pages
        .iter()
        .map(|page| {
            page.text
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

pub fn solve(goal: Goal) -> Result<Artifact, String> {
    match goal {
        Goal::HtmlList { ordered, items } => Ok(Artifact::Html(Html::List { ordered, items })),
        Goal::HtmlElement { tag, children } => {
            if !profile::valid_tag(&tag) {
                return Err(format!("`{tag}` is not a valid html tag"));
            }
            if profile::is_void_tag(&tag) && !children.is_empty() {
                return Err(format!(
                    "`{tag}` is a void element and cannot have children"
                ));
            }
            Ok(Artifact::Html(Html::Element { tag, children }))
        }
        Goal::MarkdownList { ordered, items } => {
            if items.is_empty() {
                return Err("a markdown list needs at least one item".to_string());
            }
            Ok(Artifact::Markdown(Markdown::List { ordered, items }))
        }
        Goal::MarkdownTable { headers, rows } => {
            if headers.is_empty() {
                return Err("a markdown table needs headers".to_string());
            }
            if rows.is_empty() {
                return Err("a markdown table needs at least one row".to_string());
            }
            if rows.iter().any(|row| row.len() != headers.len()) {
                return Err(
                    "every table row must have the same number of cells as the headers".to_string(),
                );
            }
            Ok(Artifact::Markdown(Markdown::Table { headers, rows }))
        }
        Goal::MarkdownHeading { level, text } => {
            if !(1..=6).contains(&level) {
                return Err("a heading level is 1 through 6".to_string());
            }
            if text.is_empty() {
                return Err("a markdown heading needs text".to_string());
            }
            Ok(Artifact::Markdown(Markdown::Heading { level, text }))
        }
        Goal::Text => Ok(Artifact::Text(String::new())),
        Goal::RustServer { route, page } => Ok(Artifact::Rust(Rust::Server { route, page })),
        Goal::RustFunction { name, body } => {
            if !valid_ident(&name) {
                return Err(format!("`{name}` is not a valid Rust function name"));
            }
            let body = solve(*body)?;
            let text = match &body {
                Artifact::Html(html) => render_html(html)?,
                Artifact::Markdown(markdown) => render_markdown(markdown)?,
                Artifact::Rust(rust) => render_rust(rust)?,
                Artifact::Code { source, .. } => source.clone(),
                Artifact::Text(text) => text.clone(),
            };
            Ok(Artifact::Rust(Rust::Function {
                name,
                body: Box::new(Rust::StringLiteral(text)),
            }))
        }
    }
}

pub fn render(artifact: &Artifact) -> Result<String, String> {
    match artifact {
        Artifact::Html(html) => render_html(html),
        Artifact::Markdown(markdown) => render_markdown(markdown),
        Artifact::Rust(rust) => render_rust(rust),
        Artifact::Code { source, .. } => Ok(source.clone()),
        Artifact::Text(text) => Ok(text.clone()),
    }
}

fn render_html(html: &Html) -> Result<String, String> {
    match html {
        Html::List { ordered, items } => {
            let tag = if *ordered { "ol" } else { "ul" };
            let mut out = format!("<{tag}>\n");
            for item in items {
                out.push_str(&format!("  <li>{}</li>\n", profile::escape(item)));
            }
            out.push_str(&format!("</{tag}>"));
            Ok(out)
        }
        Html::Element { tag, children } => {
            let mut out = format!("<{tag}>\n");
            let child_tag = profile::child_tag(tag);
            for child in children {
                match child_tag {
                    Some(child_tag) => {
                        out.push_str(&format!(
                            "  <{child_tag}>{}</{child_tag}>\n",
                            profile::escape(child)
                        ));
                    }
                    None => out.push_str(&format!("  {}\n", profile::escape(child))),
                }
            }
            out.push_str(&format!("</{tag}>"));
            Ok(out)
        }
    }
}

fn render_markdown(markdown: &Markdown) -> Result<String, String> {
    match markdown {
        Markdown::List { ordered, items } => {
            let mut out = String::new();
            for (index, item) in items.iter().enumerate() {
                let item = profile::markdown_escape(item);
                if *ordered {
                    out.push_str(&format!("{}. {item}\n", index + 1));
                } else {
                    out.push_str(&format!("- {item}\n"));
                }
            }
            Ok(out.trim_end().to_string())
        }
        Markdown::Table { headers, rows } => {
            let cells = |row: &[String]| {
                row.iter()
                    .map(|cell| profile::markdown_escape(cell))
                    .collect::<Vec<_>>()
                    .join(" | ")
            };
            let mut out = format!("| {} |\n", cells(headers));
            let rule = headers
                .iter()
                .map(|_| "---")
                .collect::<Vec<_>>()
                .join(" | ");
            out.push_str(&format!("| {rule} |\n"));
            for row in rows {
                out.push_str(&format!("| {} |\n", cells(row)));
            }
            Ok(out.trim_end().to_string())
        }
        Markdown::Heading { level, text } => Ok(format!(
            "{} {}",
            "#".repeat(*level as usize),
            profile::markdown_escape(text)
        )),
    }
}

fn render_server(page: &str) -> String {
    let title = page_title(page);
    let body = format!(
        "<html>\n<body>\n<h1>{}</h1>\n</body>\n</html>",
        profile::escape(&title)
    );
    SERVER_TEMPLATE
        .replace("__PAGE__", &escape_rust(&body))
        .replace("__TITLE__", &profile::escape(&title))
}

#[cfg(test)]
#[path = "rows/format_utc.rs"]
mod format_utc;

/// The clock row's helper: the same file this crate compiles and tests,
/// embedded verbatim, so the generated program runs one implementation.
const CLOCK_HELPERS: &str = include_str!("rows/format_utc.rs");

/// The builder's target: the Rust effect server. A second target is a second
/// row per kind, never a renderer branch.
const RUST: &str = "rust";

/// The builder's one catalog row: a chance draw on the Rust server target. A
/// row is data; the renderer looks it up, so a second kind adds a row, never a
/// `match` arm.
const CHANCE_ROWS: &[Row] = &[Row {
    target: RUST,
    template: "    {\n        let (faces, total) = roll(&mut rng, __DICE__, __SIDES__);\n        out.push_str(&total.to_string());\n        notes.push_str(&format!(\"<!-- __DICE__d__SIDES__: {} = {}; seed {} -->\\n\", detail(&faces), total, seed));\n    }\n",
    helpers: "",
}];

/// The clock row: the fixed instant the page was given, ISO 8601. The row
/// formats the passed `now`, never the build-time clock, so a fixed-instance
/// page is byte-identical across renders.
const CLOCK_ROWS: &[Row] = &[Row {
    target: RUST,
    template: "    out.push_str(&format_utc(now));\n",
    helpers: CLOCK_HELPERS,
}];

/// The counter row. A state effect is not a page template: it declares the
/// static, runs a handler, and appends the count. The page's own markup picks
/// the handler: a form means the visitor increments (POST); no form means the
/// page counts its own renders (GET).
const COUNTER_STATE_ROWS: &[StateRow] = &[StateRow {
    target: RUST,
    imports: &["use std::sync::atomic::{AtomicUsize, Ordering};"],
    statics: "static VIEWS: AtomicUsize = AtomicUsize::new(0);\nconst MULTIPLIER: usize = __MULTIPLIER__;\n\n",
    on_submit: r#"    if request.starts_with("POST ") {
        VIEWS.fetch_add(MULTIPLIER, Ordering::SeqCst);
        return stream.write_all(
            b"HTTP/1.1 303 See Other\r\nLocation: /\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    }
    let views = VIEWS.load(Ordering::SeqCst) as u64;
"#,
    on_render: "    let views = (VIEWS.fetch_add(MULTIPLIER, Ordering::SeqCst) + MULTIPLIER) as u64;\n",
    fragment: "    out.push_str(&state.to_string());\n",
    helpers: "",
}];

/// The counter placeholder: `[counter visits]`. The label names the count; a
/// prompt that declares a multiplier carries it in the goal's part, not here.
fn parse_counter(_cue: &str, rest: &str) -> Result<Args, String> {
    let label = rest.trim();
    if label.is_empty() {
        return Err("a counter needs a label: `[counter visits]`".to_string());
    }
    Ok(Args::new([("multiplier", 1)]).with_text("label", label))
}

/// The closed artifact catalog. One row today (`chance`); the chance law and its
/// bounds live in `rheo-probability`, the Rust spelling lives here.
fn catalog() -> &'static PageCatalog {
    static CATALOG: std::sync::OnceLock<PageCatalog> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| {
        PageCatalog::new(
            vec![
                EffectDefinition {
                    kind: "chance",
                    class: RenderClass::Value,
                    basis: rheo_effect::Basis::Declared,
                    env: rheo_effect::Env::SEED,
                    cues: &["roll", "dice", "chance"],
                    args: &[("dice", ArgKind::Number), ("sides", ArgKind::Number)],
                    rows: CHANCE_ROWS,
                    state_rows: &[],
                    parse: parse_chance,
                },
                EffectDefinition {
                    kind: "clock",
                    class: RenderClass::Value,
                    basis: rheo_effect::Basis::Declared,
                    env: rheo_effect::Env::NOW,
                    cues: &["server"],
                    args: &[
                        ("scope", ArgKind::Choice(&["server"])),
                        ("zone", ArgKind::Choice(&["utc"])),
                        ("instant", ArgKind::Choice(&["now"])),
                        ("format", ArgKind::Choice(&["iso8601"])),
                    ],
                    rows: CLOCK_ROWS,
                    state_rows: &[],
                    parse: parse_clock,
                },
                EffectDefinition {
                    kind: "counter",
                    class: RenderClass::State,
                    basis: rheo_effect::Basis::Declared,
                    env: rheo_effect::Env::STATE,
                    cues: &["counter", "visits"],
                    args: &[("label", ArgKind::Text), ("multiplier", ArgKind::Number)],
                    rows: &[],
                    state_rows: COUNTER_STATE_ROWS,
                    parse: parse_counter,
                },
            ],
            vec![],
        )
        .expect("two catalog rows")
    })
}

/// The `chance` row's parser: `NdM` inside the engine's bounds.
fn parse_chance(_cue: &str, rest: &str) -> Result<Args, String> {
    let (dice, sides) = roll_space(rest)?;
    Ok(Args::new([
        ("dice", u64::from(dice)),
        ("sides", u64::from(sides)),
    ]))
}

/// The clock row's parser: `[server UTC NOW]`. The cue is the scope; the rest
/// is the declared zone, instant, and format. A word outside the row's
/// vocabulary refuses by name.
fn parse_clock(cue: &str, rest: &str) -> Result<Args, String> {
    let scope = cue.to_ascii_lowercase();
    if scope != "server" {
        return Err(format!("the clock has no `{scope}` scope; I know server"));
    }
    let words: Vec<String> = rest
        .split_whitespace()
        .map(|word| word.to_ascii_lowercase())
        .collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if !words.is_empty() && words != ["utc", "now"] {
        return Err(format!(
            "the clock takes `UTC NOW`; I read `{}`",
            words.join(" ")
        ));
    }
    Ok(Args::default()
        .with_word("scope", "server")
        .with_word("zone", "utc")
        .with_word("instant", "now")
        .with_word("format", "iso8601"))
}

fn render_effect_server(route: &str, page: &Page) -> Result<String, String> {
    render_effect_server_with(catalog(), route, page)
}

/// The writer is a function of the catalog and the page: the global catalog is
/// one instantiation, and a test can hand in a catalog that knows its kinds.
fn render_effect_server_with(
    catalog: &PageCatalog,
    route: &str,
    page: &Page,
) -> Result<String, String> {
    // Every non-text part names a source before anything renders. A fragment
    // has no runtime row: it is resolved at construction time, so a fragment
    // that reached the writer is an unresolved part, not a value.
    catalog.validate(page)?;
    let env = page.env(catalog)?;
    // The signature and the call site read one axis order, so a two-axis page
    // cannot swap its arguments silently.
    let mut signature = Vec::new();
    let mut call = Vec::new();
    for (axis, bit) in rheo_effect::ENV_AXES {
        if !env.contains(bit) {
            continue;
        }
        signature.push(format!("{axis}: u64"));
        call.push(match axis {
            "seed" => "seed()".to_string(),
            "now" => "now()".to_string(),
            // A state part's handler computes the count before the call.
            "state" => "views".to_string(),
            other => return Err(format!("no caller obtains {other}")),
        });
    }
    let seed = env.contains(rheo_effect::Env::SEED);
    // A state part contributes server-side pieces; the page body gets its
    // fragment. One state part per page until a part names its own static.
    let has_form = page
        .parts
        .iter()
        .any(|part| matches!(part, PagePart::Text(text) if text.contains("<form")));
    let mut state_imports: Vec<&str> = Vec::new();
    let mut statics = String::new();
    let mut handler = String::new();
    let mut state_parts = 0usize;
    let mut body = String::new();
    let mut helpers: Vec<&str> = Vec::new();
    let mut writes_notes = false;
    for part in &page.parts {
        match part {
            PagePart::Text(text) => {
                body.push_str(&format!("    out.push_str(\"{}\");\n", escape_rust(text)));
            }
            // The class, not the kind, decides which table is read: a value
            // part is a page template, a state part adds server pieces and a
            // fragment.
            PagePart::Effect { effect, .. } if catalog.is_state(&effect.kind) => {
                state_parts += 1;
                let row = catalog.state_row(RUST, &effect.kind)?;
                for import in row.imports {
                    if !state_imports.contains(import) {
                        state_imports.push(import);
                    }
                }
                statics.push_str(&fill_holes(row.statics, effect));
                // A page that submits a form increments on the visitor's POST;
                // a page with no form counts its own renders. The page's own
                // markup is the fact, not a hidden flag.
                let handler_row = if has_form {
                    row.on_submit
                } else {
                    row.on_render
                };
                handler.push_str(&fill_holes(handler_row, effect));
                body.push_str(&fill_holes(row.fragment, effect));
                if !row.helpers.is_empty() && !helpers.contains(&row.helpers) {
                    helpers.push(row.helpers);
                }
            }
            // A part kind, not an effect kind: the effect's spelling is the
            // catalog row's, so this match never grows with a new effect.
            PagePart::Effect { effect, .. } => {
                let rendered = catalog.render(RUST, effect)?;
                writes_notes |= rendered.contains("notes.");
                body.push_str(&rendered);
                let helper = catalog.row_helpers(RUST, effect)?;
                if !helper.is_empty() && !helpers.contains(&helper) {
                    helpers.push(helper);
                }
            }
            // A fragment is resolved data, never runtime code; the rust server
            // has no row for one yet, so it refuses by name rather than
            // emitting an empty string.
            PagePart::Fragment { fragment, .. } => {
                return Err(format!(
                    "the rust server has no row for fragment `{}`; a fragment is resolved, not run",
                    fragment.kind
                ));
            }
        }
    }
    // The buffer's mutability follows the rows: a page whose parts write no
    // notes declares a shared empty one, so the emitted program compiles
    // without an unused-mut warning.
    let notes = if writes_notes {
        "    let mut notes = String::new();\n"
    } else {
        "    let notes = String::new();\n"
    };
    let prologue: String = [
        if seed {
            "    let mut rng = Rng(seed);\n"
        } else {
            ""
        },
        "    let mut out = String::new();\n",
        notes,
    ]
    .concat();
    let helper_text = if helpers.is_empty() {
        String::new()
    } else {
        format!("{}\n", helpers.join("\n"))
    };
    if state_parts > 1 {
        return Err("a page carries one state part; two need two statics".to_string());
    }
    let time_import = if env.contains(rheo_effect::Env::SEED) || env.contains(rheo_effect::Env::NOW)
    {
        "use std::time::{SystemTime, UNIX_EPOCH};"
    } else {
        ""
    };
    let state_imports = if state_imports.is_empty() {
        String::new()
    } else {
        format!("\n{}", state_imports.join("\n"))
    };
    let dice = if seed { DICE } else { "" };
    let seed_fn = if seed { SEED_FN } else { "" };
    let feature_tests = if seed { DICE_TESTS } else { "" };
    let now_fn = if env.contains(rheo_effect::Env::NOW) {
        NOW_FN
    } else {
        ""
    };
    Ok(EFFECT_SERVER_TEMPLATE
        .replace("__ROUTE__", &escape_rust(route))
        .replace("__TIME_IMPORT__", time_import)
        .replace("__STATE_IMPORTS__", &state_imports)
        .replace("__STATICS__", &statics)
        .replace("__HANDLER__", &handler)
        .replace("__DICE__", dice)
        .replace("__HELPERS__", &helper_text)
        .replace(
            "__SIGNATURE__",
            &format!("fn page({}) -> String {{", signature.join(", ")),
        )
        .replace("__PROLOGUE__", &prologue)
        .replace("__CALL_ARGS__", &call.join(", "))
        .replace("__SEED_FN__", seed_fn)
        .replace("__FEATURE_TESTS__", feature_tests)
        .replace("__NOW_FN__", now_fn)
        .replace("__PAGE_BODY__", &body))
}

/// The dice machinery, emitted only when a part needs the RNG: a clock-only
/// page's program does not carry a dead dice module.
const DICE: &str = r#"struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        let limit = u64::MAX - (u64::MAX % bound);
        loop {
            let value = self.next();
            if value < limit {
                return value % bound;
            }
        }
    }
}

fn roll(rng: &mut Rng, dice: usize, sides: u64) -> (Vec<u32>, u32) {
    let mut faces = Vec::with_capacity(dice);
    let mut total = 0;
    for _ in 0..dice {
        let face = (rng.below(sides) + 1) as u32;
        faces.push(face);
        total += face;
    }
    (faces, total)
}

fn detail(faces: &[u32]) -> String {
    faces
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" + ")
}

"#;

/// The seed caller, emitted only when a part needs the RNG.
const SEED_FN: &str = "fn seed() -> u64 {\n    SystemTime::now()\n        .duration_since(UNIX_EPOCH)\n        .map(|duration| duration.as_nanos() as u64)\n        .unwrap_or(0)\n}\n\n";

/// The now caller, emitted only when a part needs the clock.
const NOW_FN: &str = "fn now() -> u64 {\n    SystemTime::now()\n        .duration_since(UNIX_EPOCH)\n        .map(|duration| duration.as_secs())\n        .unwrap_or(0)\n}\n\n";

const EFFECT_SERVER_TEMPLATE: &str = r#"use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
__TIME_IMPORT____STATE_IMPORTS__

const ROUTE: &str = "__ROUTE__";

__STATICS____DICE____HELPERS____SIGNATURE__
__PROLOGUE____PAGE_BODY__
    format!("<html>\n<body>\n<p>{out}</p>\n{notes}</body>\n</html>")
}

fn response(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
}

fn serve(stream: &mut TcpStream) -> std::io::Result<()> {
    let mut request = [0u8; 2048];
    let read = stream.read(&mut request)?;
    let request = String::from_utf8_lossy(&request[..read]);
__HANDLER__    let path = request.split_whitespace().nth(1).unwrap_or("/");
    let path = path.split('?').next().unwrap_or(path);
    let (status, body) = if path == ROUTE {
        ("200 OK", page(__CALL_ARGS__))
    } else {
        (
            "404 Not Found",
            "<html>\n<body>\n<p>not found</p>\n</body>\n</html>".to_string(),
        )
    };
    stream.write_all(response(status, &body).as_bytes())
}

__SEED_FN____NOW_FN__fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:8080")?;
    for stream in listener.incoming() {
        if let Ok(mut stream) = stream {
            serve(&mut stream)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use std::thread;

__FEATURE_TESTS__

    #[test]
    fn the_route_serves_and_other_paths_do_not() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address: SocketAddr = listener.local_addr().expect("address");
        let server = thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    serve(&mut stream).expect("serve");
                }
            }
        });
        let get = |path: &str| {
            let mut client = TcpStream::connect(address).expect("connect");
            client
                .write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes())
                .expect("request");
            let mut reply = String::new();
            client.read_to_string(&mut reply).expect("reply");
            reply
        };
        assert!(get(ROUTE).contains("200 OK"));
        if ROUTE != "/" {
            assert!(get("/").contains("404 Not Found"));
        }
        server.join().expect("join");
    }
}
"#;

fn page_title(page: &str) -> String {
    if page.eq_ignore_ascii_case("hello world") {
        return "Hello, world!".to_string();
    }
    page.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

const DICE_TESTS: &str = r#"    #[test]
    fn a_seed_rolls_the_declared_dice() {
        let mut rng = Rng(42);
        let (faces, total) = roll(&mut rng, 2, 6);
        assert_eq!(faces.len(), 2);
        assert!(faces.iter().all(|face| (1..=6).contains(face)));
        assert_eq!(total, faces.iter().sum());
    }

    #[test]
    fn the_page_is_deterministic_for_a_seed() {
        assert_eq!(page(42), page(42));
        assert!(page(42).contains("seed 42"));
    }

"#;

const SERVER_TEMPLATE: &str = r#"use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

const PAGE: &str = "__PAGE__";

fn response() -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        PAGE.len(),
        PAGE
    )
}

fn serve(stream: &mut TcpStream) -> std::io::Result<()> {
    let mut request = [0u8; 1024];
    let _ = stream.read(&mut request)?;
    stream.write_all(response().as_bytes())
}

fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:8080")?;
    for stream in listener.incoming() {
        if let Ok(mut stream) = stream {
            serve(&mut stream)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use std::thread;

    #[test]
    fn the_page_is_the_static_response() {
        assert!(response().starts_with("HTTP/1.1 200 OK"));
        assert!(response().contains("<h1>__TITLE__</h1>"));
    }

    #[test]
    fn a_request_gets_the_page() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address: SocketAddr = listener.local_addr().expect("address");
        let server = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                serve(&mut stream).expect("serve");
            }
        });
        let mut client = std::net::TcpStream::connect(address).expect("connect");
        client
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .expect("request");
        let mut reply = String::new();
        client.read_to_string(&mut reply).expect("reply");
        server.join().expect("join");
        assert!(reply.contains("200 OK"));
        assert!(reply.contains("<h1>__TITLE__</h1>"));
    }
}
"#;

fn render_rust(rust: &Rust) -> Result<String, String> {
    match rust {
        Rust::StringLiteral(text) => Ok(format!("\"{}\"", escape_rust(text))),
        Rust::Server { route, page } => match route {
            Some(route) => render_effect_server(route, page),
            // A page with parts is a program, not a constant: a counter or a
            // roll needs the effect server even when the prompt named no route.
            None if page.has_effects() => render_effect_server("/", page),
            None => Ok(render_server(&page.single_text().unwrap_or_default())),
        },
        Rust::Function { name, body } => {
            let body = render_rust(body)?;
            Ok(format!(
                "fn {name}() -> String {{\n    String::from({body})\n}}\n"
            ))
        }
    }
}

fn parse_html(body: &str) -> Result<Goal, String> {
    let body_lower = body.to_ascii_lowercase();
    if body_lower.starts_with("list")
        || body_lower.starts_with("li list")
        || body_lower.starts_with("bullet list")
        || body_lower.starts_with("numbered list")
        || body_lower.starts_with("ordered list")
        || body_lower.starts_with("unordered list")
    {
        let ordered = body_lower.contains("numbered")
            || (body_lower.contains("ordered") && !body_lower.contains("unordered"));
        let items = items_after(body)?;
        if items.is_empty() {
            return Err("an html list needs at least one item".to_string());
        }
        return Ok(Goal::HtmlList { ordered, items });
    }
    if body_lower.starts_with("element ") || body_lower.starts_with("tag ") {
        let rest = body
            .split_once(' ')
            .map(|(_, rest)| rest)
            .ok_or_else(|| "expected an html tag".to_string())?;
        let (tag, rest) = rest
            .split_once(' ')
            .ok_or_else(|| "expected `with children`".to_string())?;
        let children = items_after(rest)?;
        return Ok(Goal::HtmlElement {
            tag: tag.trim().to_string(),
            children,
        });
    }
    let (tag, rest) = body
        .split_once(' ')
        .ok_or_else(|| "expected `with children`".to_string())?;
    if tag.is_empty() || !profile::valid_tag(tag) {
        return Err(format!("`{tag}` is not a valid html tag"));
    }
    let children = items_after(rest)?;
    Ok(Goal::HtmlElement {
        tag: tag.to_string(),
        children,
    })
}

fn parse_markdown(body: &str) -> Result<Goal, String> {
    let lower = body.to_ascii_lowercase();
    if lower.starts_with("list")
        || lower.starts_with("bullet list")
        || lower.starts_with("numbered list")
        || lower.starts_with("ordered list")
    {
        let ordered = lower.contains("numbered")
            || (lower.contains("ordered") && !lower.contains("unordered"));
        let items = items_after(body)?;
        if items.is_empty() {
            return Err("a markdown list needs at least one item".to_string());
        }
        return Ok(Goal::MarkdownList { ordered, items });
    }
    if lower.starts_with("table") {
        return parse_markdown_table(&body["table".len()..]);
    }
    if lower.starts_with("heading") || lower.starts_with("title") {
        let skip = if lower.starts_with("heading") {
            "heading".len()
        } else {
            "title".len()
        };
        return parse_markdown_heading(&body[skip..]);
    }
    Err("expected `markdown list`, `markdown table`, or `markdown heading`".to_string())
}

fn parse_markdown_table(rest: &str) -> Result<Goal, String> {
    let rest = rest.trim();
    let rest = rest.strip_prefix("with ").unwrap_or(rest);
    let (headers_raw, rows_raw) = rest
        .split_once(" and rows ")
        .ok_or_else(|| "expected `headers A, B and rows x, y | z, w`".to_string())?;
    let headers_raw = headers_raw.strip_prefix("headers ").unwrap_or(headers_raw);
    let headers = parse_items(headers_raw)?;
    let mut rows = Vec::new();
    for row in split_unquoted(rows_raw, '|') {
        let cells = parse_items(&row)?;
        if cells.len() != headers.len() {
            return Err(format!(
                "a table row has {} cells; expected {}",
                cells.len(),
                headers.len()
            ));
        }
        rows.push(cells);
    }
    if rows.is_empty() {
        return Err("a markdown table needs at least one row".to_string());
    }
    Ok(Goal::MarkdownTable { headers, rows })
}

fn parse_markdown_heading(rest: &str) -> Result<Goal, String> {
    let rest = rest.trim();
    let (level, text) = parse_heading_level(rest);
    let text = text.trim();
    let text = strip_prefixes(text, &["called ", "named "]).unwrap_or(text);
    let text = unquote(text.trim());
    if text.is_empty() {
        return Err("a markdown heading needs text".to_string());
    }
    Ok(Goal::MarkdownHeading { level, text })
}

fn parse_heading_level(rest: &str) -> (u8, &str) {
    let lower = rest.to_ascii_lowercase();
    if let Some(after) = lower.strip_prefix("level ") {
        let digits: String = after.chars().take_while(|ch| ch.is_ascii_digit()).collect();
        if let Ok(level) = digits.parse::<u8>()
            && (1..=6).contains(&level)
        {
            let consumed = "level ".len() + digits.len();
            return (level, &rest[consumed..]);
        }
    }
    (2, rest)
}

/// The clause that names the returned page. A bare `that returns …` is the
/// declared form; a request subject (`that the root api call returns …`) names
/// the request, not the page, so only the tail after `returns` is kept.
fn server_clause(body: &str) -> Option<&str> {
    let lower = body.to_ascii_lowercase();
    for cue in [
        "that returns ",
        "returning ",
        "that serves ",
        "that serves up ",
    ] {
        if lower.starts_with(cue) {
            return Some(&body[cue.len()..]);
        }
    }
    let rest = lower.strip_prefix("that ")?;
    let at = rest.find(" returns ")?;
    if rest[..at].trim().is_empty() {
        return None;
    }
    Some(&body["that ".len() + at + " returns ".len()..])
}

/// `html with the text hello world` names the page `hello world`; `the text`
/// and `an html page that says` are the same slot in different clothing.
fn page_content(rest: &str) -> &str {
    let lower = rest.to_ascii_lowercase();
    for cue in [
        "html page with the text ",
        "html page with text ",
        "html with the text ",
        "html with text ",
        "html page that says ",
        "html that says ",
        "html page saying ",
        "html saying ",
        "html page containing ",
        "html containing ",
        "the text ",
    ] {
        if lower.starts_with(cue) {
            return &rest[cue.len()..];
        }
    }
    rest
}

fn parse_rust_server(body: &str) -> Result<Goal, String> {
    let body = body.trim_start_matches([' ', ',']);
    let lower = body.to_ascii_lowercase();
    // A counter page is the one declared stateful template.
    if let Some(goal) = parse_counter_server(body)? {
        return Ok(goal);
    }
    // A render counter increments on every GET and shows the count.
    if let Some(goal) = parse_render_counter(body)? {
        return Ok(goal);
    }
    // State the declared templates do not carry refuses by name.
    if let Some(cue) = dynamic_cue(&lower) {
        return Err(format!(
            "`{cue}` needs state the declared template does not carry"
        ));
    }
    // An optional route precedes the page clause: `endpoint /roll that returns
    // html saying …`. Without a route the page is served at the root.
    let route = route_path(body);
    let rest = match &route {
        Some(route) => {
            let at = body
                .find(route)
                .ok_or_else(|| "a route needs a simple path".to_string())?;
            body[at + route.len()..]
                .trim_start_matches([',', ' '])
                .trim()
        }
        None => body,
    };
    // The clause may name the request (`that the root api call returns …`) or
    // the page directly (`that returns …`). The subject is not the page.
    let rest = server_clause(rest).ok_or("a web server needs `that returns a <page> page`")?;
    let rest = rest.trim();
    let rest_lower = rest.to_ascii_lowercase();
    let rest = ["a static ", "static ", "an ", "a "]
        .iter()
        .find_map(|prefix| {
            rest_lower
                .strip_prefix(prefix)
                .map(|_| &rest[prefix.len()..])
        })
        .unwrap_or(rest)
        .trim();
    let rest = page_content(rest).trim();
    let stripped = [" html page", " web page", " page"]
        .iter()
        .find_map(|suffix| {
            rest.to_ascii_lowercase()
                .strip_suffix(suffix)
                .map(|_| rest[..rest.len() - suffix.len()].trim())
        });
    // The suffix is the page's type marker only when the remainder is a phrase
    // that can head one: `hello cats on the` ends in a determiner, so `page`
    // closes the content instead (`hello cats on the page`).
    let page_text = match stripped {
        Some(content) if !ends_in_function_word(content) => content,
        _ => rest,
    };
    let page_text = clean_value(page_text);
    if page_text.is_empty() {
        return Err("a web server needs a page phrase".to_string());
    }
    if page_text.contains(['{', '}', '<', '>']) {
        return Err("a page phrase is text, not code".to_string());
    }
    let page = parse_page(&page_text)?;
    match (route, page.has_effects()) {
        (Some(route), true) => Ok(Goal::RustServer {
            route: Some(route),
            page,
        }),
        (Some(_), false) => {
            Err("a route needs an effect; a static page is served at the root".to_string())
        }
        (None, true) => {
            Err("a roll placeholder needs an endpoint; say `endpoint /roll`".to_string())
        }
        (None, false) => Ok(Goal::RustServer { route: None, page }),
    }
}

/// A page is text and effect placeholders. `hello [Roll 2d6]` is one text part
/// and one `chance` effect; `[dice 1d6]` is the same kind by another cue; a page
/// with no placeholder is one text part. The catalog owns the cue and the
/// argument parser, so a new kind is a row, not a second scan. A bracket the
/// catalog does not know refuses by name; it never becomes page text.
fn parse_page(page: &str) -> Result<Page, String> {
    let mut parts = Vec::new();
    let mut rest = page;
    loop {
        let Some(at) = rest.find('[') else {
            if !rest.is_empty() {
                parts.push(PagePart::Text(rest.to_string()));
            }
            break;
        };
        let Some(close) = rest[at..].find(']').map(|close| at + close) else {
            return Err("an effect placeholder needs a closing `]`".to_string());
        };
        // One surface for every kind: the cue selects an effect or a fragment,
        // and the part carries its row's basis. An unknown cue refuses; it never
        // becomes page text.
        let part = catalog().part(&rest[at + 1..close])?;
        if at > 0 {
            parts.push(PagePart::Text(rest[..at].to_string()));
        }
        parts.push(part);
        rest = &rest[close + 1..];
    }
    if parts.is_empty() {
        parts.push(PagePart::Text(String::new()));
    }
    Ok(Page { parts })
}

/// One roll placeholder's space: `NdM`, inside the engine's bounds. One bounds
/// law for the page and the CLI roll.
fn roll_space(inside: &str) -> Result<(u32, u32), String> {
    let (dice, sides) =
        parse_dice(inside).ok_or_else(|| "a roll placeholder needs `NdM`".to_string())?;
    if !rheo_probability::valid_space(dice, sides) {
        return Err("a roll placeholder needs 1-64 dice and 2-1000000 sides".to_string());
    }
    Ok((dice, sides))
}

/// The first simple path after `endpoint`/`route`/`handler`.
fn route_path(body: &str) -> Option<String> {
    let lower = body.to_ascii_lowercase();
    for cue in ["endpoint ", "route ", "handler "] {
        let Some(at) = lower.find(cue) else {
            continue;
        };
        let rest = body[at + cue.len()..].trim_start();
        let path = rest
            .split_whitespace()
            .next()?
            .trim_matches(['"', '\'', '`', ',']);
        if path.starts_with('/')
            && path
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '_' | '-'))
        {
            return Some(path.to_string());
        }
    }
    None
}

fn parse_dice(text: &str) -> Option<(u32, u32)> {
    let (left, right) = text.split_once('d')?;
    let sides: u32 = right.parse().ok()?;
    let dice = if left.is_empty() {
        1
    } else {
        left.parse().ok()?
    };
    Some((dice, sides))
}

/// A page with a placeholder and a submit button that increments it. The page
/// text is kept; the count is the process's atomic state.
/// One counter part: the count a state row appends to the page.
fn counter_part(label: &str, multiplier: u64) -> PagePart {
    PagePart::Effect {
        effect: PageEffect::new(
            "counter",
            Args::new([("multiplier", multiplier)]).with_text("label", label),
        ),
        basis: rheo_effect::Basis::Declared,
    }
}

/// A page with a placeholder and a submit button that increments it. The page
/// text is kept; the count is the process's atomic state.
fn parse_counter_server(body: &str) -> Result<Option<Goal>, String> {
    let lower = body.to_ascii_lowercase();
    if !(lower.contains("increment") && (lower.contains("form") || lower.contains("button"))) {
        return Ok(None);
    }
    let Some(text) = body.split_once("page with ").map(|(_, text)| text) else {
        return Ok(None);
    };
    let page = text
        .split_once(" with a form")
        .map(|(page, _)| page)
        .unwrap_or(text);
    let page = page.trim().trim_matches('"').trim().to_string();
    let Some((before, rest)) = page.split_once("[[") else {
        return Ok(None);
    };
    let Some((label, after)) = rest.split_once("]]") else {
        return Ok(None);
    };
    // The text around the counter is an ordinary page: a roll or a clock in it
    // is a part, so the counter composes with a value effect.
    let mut parts = if before.is_empty() {
        Vec::new()
    } else {
        parse_page(before)?.parts
    };
    parts.push(counter_part(label.trim(), 1));
    // The page counts submissions, so it needs the control a visitor submits.
    let mut tail = after.to_string();
    if !page.contains("<form") {
        tail.push_str("\n<form method=\"post\"><button type=\"submit\">+1</button></form>");
    }
    if !tail.is_empty() {
        parts.extend(parse_page(&tail)?.parts);
    }
    Ok(Some(Goal::RustServer {
        route: None,
        page: Page { parts },
    }))
}

/// A page that shows how many times it has been rendered.
fn parse_render_counter(body: &str) -> Result<Option<Goal>, String> {
    let lower = body.to_ascii_lowercase();
    let counts = lower.contains("number of times")
        || lower.contains("times the page is rendered")
        || lower.contains("number of views");
    if !(counts && lower.contains("rendered")) {
        return Ok(None);
    }
    let Some(rest) = ["that returns ", "returning ", "that serves "]
        .iter()
        .find_map(|cue| body.strip_prefix(cue))
    else {
        return Ok(None);
    };
    let rest = rest.trim();
    let rest = rest.strip_prefix("a ").unwrap_or(rest);
    let page = rest
        .split_once(" on the page with ")
        .map(|(page, _)| page)
        .or_else(|| rest.split_once(" with a number").map(|(page, _)| page))
        .unwrap_or(rest)
        .trim()
        .trim_matches('"')
        .trim();
    if page.is_empty() {
        return Ok(None);
    }
    // A declared multiplier is part of the count; any other arithmetic is not.
    let mut multiplier = 1u32;
    if let Some(at) = lower.find("multiplied by ") {
        let after = &lower[at + "multiplied by ".len()..];
        let word = after
            .split(|ch: char| !ch.is_alphanumeric())
            .next()
            .unwrap_or("");
        multiplier = match word {
            "one" => 1,
            "two" => 2,
            "three" => 3,
            "four" => 4,
            "five" => 5,
            "six" => 6,
            "seven" => 7,
            "eight" => 8,
            "nine" => 9,
            "ten" => 10,
            _ => word
                .parse::<u32>()
                .map_err(|_| "a render counter needs a literal multiplier".to_string())?,
        };
    }
    for cue in ["plus ", "minus ", "divided by "] {
        if lower.contains(cue) {
            return Err(format!("`{cue}` is outside the render counter"));
        }
    }
    // The count is a state part between the page's text and the sentence that
    // names it; the writer appends the count where the part sits.
    let parts = vec![
        PagePart::Text(page.to_string()),
        PagePart::Text(" Page rendered ".to_string()),
        counter_part("views", u64::from(multiplier)),
        PagePart::Text(" times.".to_string()),
    ];
    Ok(Some(Goal::RustServer {
        route: None,
        page: Page { parts },
    }))
}

/// A word that needs state, a route, or a submit handler.
fn dynamic_cue(lower: &str) -> Option<&'static str> {
    const CUES: [&str; 8] = [
        "dynamic",
        "counter",
        "increment",
        "form",
        "button",
        "submit",
        "post",
        "session",
    ];
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    CUES.iter().copied().find(|cue| words.contains(cue))
}

/// A determiner, preposition, or conjunction cannot head a noun phrase.
fn ends_in_function_word(phrase: &str) -> bool {
    phrase.split_whitespace().last().is_some_and(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "the" | "a" | "an" | "on" | "at" | "in" | "of" | "to" | "for" | "with" | "and" | "or"
        )
    })
}

fn parse_rust_function(body: &str) -> Result<Goal, String> {
    let body = body.trim_start_matches([' ', ',']);
    let (name, rest) = parse_name(body);
    let rest_lower = rest.to_ascii_lowercase();
    let inner = rest_lower
        .find("returns a string that contains ")
        .map(|index| &rest[index + "returns a string that contains ".len()..])
        .or_else(|| {
            rest_lower
                .find("returning a string that contains ")
                .map(|index| &rest[index + "returning a string that contains ".len()..])
        })
        .or_else(|| {
            rest_lower
                .find("returns a string containing ")
                .map(|index| &rest[index + "returns a string containing ".len()..])
        })
        .ok_or_else(|| "expected `that returns a string that contains ...`".to_string())?;
    let inner = inner.trim();
    let lower = inner.to_ascii_lowercase();
    let raw = if lower.starts_with("html ") || lower.starts_with("markdown ") {
        format!("a {inner}")
    } else {
        inner.to_string()
    };
    let goal = parse_goal(&format!("make {raw}"))?;
    Ok(Goal::RustFunction {
        name,
        body: Box::new(goal),
    })
}

fn parse_name(text: &str) -> (String, &str) {
    let trimmed = text.trim_start();
    for prefix in ["named ", "called "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if let Some((name, tail)) = rest.split_once(' ') {
                return (name.trim().to_string(), tail);
            }
            return (rest.trim().to_string(), "");
        }
    }
    ("render".to_string(), trimmed)
}

fn items_after(text: &str) -> Result<Vec<String>, String> {
    let text = text.trim();
    for cue in [
        "with items ",
        "with children ",
        "with child ",
        "with ",
        "containing ",
    ] {
        if let Some(raw) = text.strip_prefix(cue) {
            return parse_items(raw.trim());
        }
    }
    let lower = text.to_ascii_lowercase();
    let index = [
        " with items ",
        " with children ",
        " with child ",
        " with ",
        " containing ",
    ]
    .iter()
    .filter_map(|cue| lower.find(cue).map(|index| (index, cue.len())))
    .min_by_key(|(index, _)| *index)
    .map(|(index, len)| index + len)
    .ok_or_else(|| "expected `with items ...`".to_string())?;
    let raw = text[index..].trim();
    let raw = raw
        .strip_prefix("items ")
        .or_else(|| raw.strip_prefix("children "))
        .or_else(|| raw.strip_prefix("child "))
        .or_else(|| raw.strip_prefix("items"))
        .or_else(|| raw.strip_prefix("children"))
        .or_else(|| raw.strip_prefix("child"))
        .or_else(|| raw.strip_prefix("li "))
        .unwrap_or(raw);
    parse_items(raw)
}

fn parse_items(raw: &str) -> Result<Vec<String>, String> {
    if raw.to_ascii_lowercase().contains("bullet point") {
        let mut items = Vec::new();
        for part in raw.split(" and ") {
            let part = part.trim();
            let Some((_, value)) = part.split_once(" is ") else {
                return Err("expected `bullet point N is value`".to_string());
            };
            items.push(unquote(value.trim()));
        }
        return Ok(items);
    }
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    for ch in raw.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                current.push(ch);
            }
            ',' => {
                if !current.trim().is_empty() {
                    parts.push(current.trim().to_string());
                }
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        parts.push(current.trim().to_string());
    }
    let mut out = Vec::new();
    for part in parts {
        for piece in split_unquoted_and(&part) {
            let value = unquote(piece.trim());
            if !value.is_empty() {
                out.push(value);
            }
        }
    }
    if out.is_empty() {
        return Err("the item list is empty".to_string());
    }
    Ok(out)
}

fn split_unquoted_and(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            index += 1;
            continue;
        }
        if matches!(ch, '\'' | '"') {
            quote = Some(ch);
            current.push(ch);
            index += 1;
            continue;
        }
        if ch == ' '
            && chars
                .get(index + 1..index + 4)
                .is_some_and(|word| word.iter().collect::<String>().eq_ignore_ascii_case("and"))
            && chars.get(index + 4).is_none_or(|next| next.is_whitespace())
        {
            out.push(current.trim().to_string());
            current.clear();
            index += 4;
            continue;
        }
        current.push(ch);
        index += 1;
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn split_unquoted(text: &str, separator: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    for ch in text.chars() {
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        if matches!(ch, '\'' | '"') {
            quote = Some(ch);
            current.push(ch);
            continue;
        }
        if ch == separator {
            if !current.trim().is_empty() {
                out.push(current.trim().to_string());
            }
            current.clear();
            continue;
        }
        current.push(ch);
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

/// A destination is a final `in <path>`: one whitespace-free token with an
/// extension. The law is the path's shape, not a list of languages — a new
/// adapter's extension needs no row here, and prose ("in the file") has a
/// space so it is not a destination.
fn destination_token(tail: &str) -> bool {
    let tail = tail.trim();
    !tail.is_empty()
        && !tail.contains(char::is_whitespace)
        && tail.rsplit_once('.').is_some_and(|(stem, extension)| {
            !stem.is_empty()
                && !extension.is_empty()
                && extension.chars().all(|ch| ch.is_ascii_alphanumeric())
        })
}

pub(crate) fn split_destination(text: &str) -> (String, Option<PathBuf>) {
    let lower = text.to_ascii_lowercase();
    let mut best = None;
    for (index, _) in lower.match_indices(" in ") {
        let tail = text[index + 4..].trim();
        if destination_token(tail) {
            best = Some((index, tail.to_string()));
        }
    }
    if let Some((index, tail)) = best {
        (text[..index].trim().to_string(), Some(PathBuf::from(tail)))
    } else {
        (text.to_string(), None)
    }
}

fn strip_prefixes<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|prefix| {
        text.strip_prefix(prefix).or_else(|| {
            text.to_ascii_lowercase()
                .starts_with(prefix)
                .then(|| &text[prefix.len()..])
        })
    })
}

fn unquote(text: &str) -> String {
    let trimmed = text.trim();
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        inner.to_string()
    } else if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.to_string()
    } else {
        trimmed.to_string()
    }
}

fn valid_ident(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Fill a template's `__NAME__` holes from an effect's typed arguments. The
/// catalog checked the holes at load, so a leftover is a programming error.
fn fill_holes(template: &str, effect: &PageEffect) -> String {
    let mut out = template.to_string();
    for (name, value) in &effect.args.0 {
        out = out.replace(&format!("__{}__", name.to_ascii_uppercase()), &value.text());
    }
    out
}

fn escape_rust(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    fn chance(dice: u64, sides: u64) -> crate::PagePart {
        crate::PagePart::Effect {
            effect: crate::PageEffect::new(
                "chance",
                crate::Args::new([("dice", dice), ("sides", sides)]),
            ),
            basis: rheo_effect::Basis::Declared,
        }
    }

    #[test]
    fn an_unknown_placeholder_refuses_instead_of_becoming_text() {
        // A bracket whose cue is not in the catalog is an effect the builder
        // does not know; answering it as literal text is a wrong artifact.
        let prompt =
            "Code a rust web server endpoint /roll that returns html saying \"hello [frobnicate]\"";
        let error = crate::parse_request(prompt).expect_err("unknown placeholder");
        assert!(
            error.contains("unknown placeholder `frobnicate`"),
            "{error}"
        );
    }

    #[test]
    fn a_placeholder_cue_belongs_to_the_catalog() {
        // `Dice` is the chance row's cue; the builder has no per-cue scan.
        let prompt =
            "Code a rust web server endpoint /roll that returns html saying \"hello [Dice 1d6]\"";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        match &request.goal {
            crate::Goal::RustServer { page, .. } => {
                assert_eq!(page.parts[1], chance(1, 6));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_static_web_server_is_a_goal() {
        let prompt = "Code a rust web server that returns a static hello world page";
        assert!(crate::code_request(prompt));
        assert!(crate::recognizes(prompt), "the server target is declared");
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(source.contains("TcpListener"), "{source}");
        assert!(source.contains("Hello, world!"), "{source}");
        assert!(source.contains("fn a_request_gets_the_page"), "{source}");
    }

    #[test]
    fn a_roll_web_server_composes_the_probability_page() {
        let prompt =
            "Code a rust web server endpoint /roll that returns html saying \"hello [Roll 2d6]\"";
        assert!(crate::recognizes(prompt));
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        match &request.goal {
            crate::Goal::RustServer { route, page } => {
                assert_eq!(route.as_deref(), Some("/roll"));
                assert_eq!(
                    page.parts,
                    vec![crate::PagePart::Text("hello ".to_string()), chance(2, 6),]
                );
            }
            other => panic!("{other:?}"),
        }
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(
            source.contains("const ROUTE: &str = \"/roll\";"),
            "{source}"
        );
        assert!(source.contains("roll(&mut rng, 2, 6)"), "{source}");
        assert!(source.contains("0x9E37_79B9_7F4A_7C15"), "{source}");
        assert!(source.contains("fn page(seed"), "{source}");
    }

    #[test]
    fn a_parsed_effect_carries_its_rows_basis() {
        let page = super::parse_page("hello [Roll 2d6]").expect("page");
        match &page.parts[1] {
            crate::PagePart::Effect { basis, .. } => {
                assert_eq!(*basis, rheo_effect::Basis::Declared);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_page_may_carry_more_than_one_effect() {
        let prompt = "Code a rust web server endpoint /roll that returns html saying \"hello [Roll 1d6] and [Roll 2d8]\"";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        match &request.goal {
            crate::Goal::RustServer { route, page } => {
                assert_eq!(route.as_deref(), Some("/roll"));
                assert_eq!(page.parts.len(), 4);
                assert!(matches!(
                    page.parts[0],
                    crate::PagePart::Text(ref text) if text == "hello "
                ));
                assert_eq!(page.parts[1], chance(1, 6));
                assert!(matches!(
                    page.parts[2],
                    crate::PagePart::Text(ref text) if text == " and "
                ));
                assert_eq!(page.parts[3], chance(2, 8));
            }
            other => panic!("{other:?}"),
        }
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(source.contains("roll(&mut rng, 1, 6)"), "{source}");
        assert!(source.contains("roll(&mut rng, 2, 8)"), "{source}");
    }

    #[test]
    fn a_roll_placeholder_needs_an_endpoint() {
        let prompt = "Code a rust web server that returns hello [Roll 2d6]";
        let error = crate::parse_request(prompt).unwrap_err();
        assert!(error.contains("endpoint"), "{error}");
    }

    #[test]
    fn the_roll_server_source_is_byte_identical() {
        let prompt = "Code a rust web server endpoint /roll that returns html saying \"hello [Roll 2d6] and [Roll 2d8]\"";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert_eq!(source, include_str!("../tests/fixtures/roll_server.rs"));
    }

    #[test]
    fn a_clock_page_renders_without_the_rng() {
        let prompt = "Code a rust web server endpoint /clock that returns html saying \"time [server UTC NOW]\"";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(source.contains("fn page(now: u64) -> String {"), "{source}");
        assert!(source.contains("page(now())"), "{source}");
        assert!(source.contains("format_utc(now)"), "{source}");
        assert!(source.contains("fn now() -> u64"), "{source}");
        assert!(!source.contains("let mut rng = Rng(seed)"), "{source}");
        // No part writes a note, so the buffer is not declared mutable.
        assert!(source.contains("let notes = String::new();"), "{source}");
        assert!(!source.contains("let mut notes"), "{source}");
        // No part needs the RNG, so the dice module is not carried at all.
        assert!(!source.contains("struct Rng"), "{source}");
        assert!(!source.contains("fn roll("), "{source}");
        assert!(!source.contains("fn seed()"), "{source}");
    }

    #[test]
    fn a_mixed_page_composes_a_roll_and_a_clock() {
        let prompt = "Code a rust web server endpoint /roll that returns html saying \"hello [Roll 2d6] and [server UTC NOW]\"";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(
            source.contains("fn page(seed: u64, now: u64) -> String {"),
            "{source}"
        );
        assert!(source.contains("page(seed(), now())"), "{source}");
        assert!(source.contains("roll(&mut rng, 2, 6)"), "{source}");
        assert!(source.contains("format_utc(now)"), "{source}");
        assert_eq!(source.matches("fn format_utc(").count(), 1, "{source}");
        assert_eq!(crate::render(&build.artifact).expect("render"), source);
    }

    #[test]
    fn a_fragment_has_no_rust_server_row() {
        // A fragment is resolved data, never emitted code. The writer refuses
        // one by name instead of rendering an empty string.
        let catalog = PageCatalog::new(
            vec![],
            vec![rheo_effect::FragmentDefinition {
                kind: "author",
                cues: &["author"],
                basis: rheo_effect::Basis::Declared,
                resolve: |_cue, rest| Ok(rest.to_string()),
            }],
        )
        .expect("one fragment");
        let page = crate::Page {
            parts: vec![
                crate::PagePart::Text("by ".to_string()),
                crate::PagePart::Fragment {
                    fragment: rheo_effect::Fragment {
                        kind: "author".to_string(),
                        text: "Ada".to_string(),
                    },
                    basis: rheo_effect::Basis::Declared,
                },
            ],
        };
        let error = render_effect_server_with(&catalog, "/author", &page).expect_err("no row");
        assert!(error.contains("no row for fragment `author`"), "{error}");
    }

    #[test]
    fn the_epoch_is_iso_8601() {
        assert_eq!(format_utc::format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc::format_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(
            format_utc::format_utc(1_700_000_000),
            "2023-11-14T22:13:20Z"
        );
    }

    #[test]
    fn a_destination_is_a_path_shaped_tail() {
        // Any adapter's extension is a destination; prose is not.
        let (body, path) = crate::split_destination("make a function in src/tool.ts");
        assert_eq!(body, "make a function");
        assert_eq!(path, Some(std::path::PathBuf::from("src/tool.ts")));
        let (body, path) = crate::split_destination("say hello in the file");
        assert_eq!(body, "say hello in the file");
        assert_eq!(path, None);
        let (_, path) = crate::split_destination("build a page in out/server.py");
        assert_eq!(path, Some(std::path::PathBuf::from("out/server.py")));
    }

    #[test]
    fn a_route_without_a_roll_still_refuses() {
        let prompt = "Code a rust web server endpoint /roll that returns hello world";
        let error = crate::parse_request(prompt).unwrap_err();
        assert!(
            error.contains("static page") || error.contains("route"),
            "{error}"
        );
    }

    use super::*;

    #[test]
    fn a_render_counter_page_stops_at_the_count_clause() {
        let prompt = "Code a rust web server that returns hello world with a number that is the number of times the page is rendered";
        let build = crate::parse(prompt).expect("parse").expect("request");
        let crate::Artifact::Rust(crate::Rust::Server { page, .. }) = build.artifact else {
            panic!("a render counter is a server page");
        };
        assert_eq!(page.parts[0], PagePart::Text("hello world".to_string()));
        assert!(page.parts.iter().any(
            |part| matches!(part, PagePart::Effect { effect, .. } if effect.kind == "counter")
        ));
        let source = crate::render(&crate::Artifact::Rust(crate::Rust::Server {
            route: None,
            page,
        }))
        .expect("render");
        assert!(source.contains("Page rendered"), "{source}");
        assert!(source.contains("AtomicUsize"), "{source}");
        assert!(!source.contains("<form"), "{source}");
    }

    #[test]
    fn a_followup_revises_the_typed_page_slot() {
        let previous =
            "Code me a Rust server that root api call returns html with the text hello world";
        for followup in [
            "Now make it say hello cat instead of hello world.",
            "Now make it say hello cat.",
            "Change hello world to hello cat.",
            "Replace hello world with hello cat.",
        ] {
            let rewritten = crate::apply_followup(previous, followup).expect(followup);
            assert!(rewritten.contains("hello cat"), "{followup}: {rewritten}");
            assert!(
                !rewritten.contains("hello world"),
                "{followup}: {rewritten}"
            );
            assert!(crate::recognizes(&rewritten), "{followup}: {rewritten}");
        }
        assert!(
            crate::apply_followup(previous, "Now make it say hello cat instead of goodbye.")
                .is_none(),
            "a guard that names a different old value refuses"
        );
        assert!(
            crate::apply_followup(previous, "Now make it write to a file.").is_none(),
            "an instruction is not a value revision"
        );
        let once = crate::apply_followup(previous, "Now make it say hello cat.").expect("once");
        let twice = crate::apply_followup(&once, "Now make it say hello dog instead of hello cat.")
            .expect("chain");
        assert!(twice.contains("hello dog"), "{twice}");
        assert!(!twice.contains("hello cat"), "{twice}");

        let counter = crate::apply_followup(previous, "Now add a view counter").expect("counter");
        assert!(crate::recognizes(&counter), "{counter}");
        let build = crate::parse(&counter).expect("parse").expect("request");
        let crate::Artifact::Rust(crate::Rust::Server { page, .. }) = build.artifact else {
            panic!("a counter is a server page");
        };
        assert_eq!(page.parts[0], PagePart::Text("hello world".to_string()));
        let renamed = crate::apply_followup(
            &counter,
            "Now make it say hello cat instead of hello world.",
        )
        .expect("counter rename");
        let build = crate::parse(&renamed).expect("parse").expect("request");
        let crate::Artifact::Rust(crate::Rust::Server { page, .. }) = build.artifact else {
            panic!("a counter is a server page");
        };
        assert_eq!(page.parts[0], PagePart::Text("hello cat".to_string()));
    }

    #[test]
    fn an_indirect_object_and_a_request_subject_name_the_same_page() {
        let prompt =
            "Code me a Rust server that root api call returns html with the text hello world";
        assert!(crate::recognizes(prompt), "the server target is declared");
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        match &request.goal {
            crate::Goal::RustServer { route, page } => {
                assert!(route.is_none());
                assert_eq!(page.single_text().as_deref(), Some("hello world"));
            }
            other => panic!("{other:?}"),
        }
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(source.contains("Hello, world!"), "{source}");
    }

    #[test]
    fn a_page_marker_is_content_when_it_closes_the_phrase() {
        let prompt = "Code a rust web server that returns a static hello cats on the page";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        match &request.goal {
            crate::Goal::RustServer { route, page } => {
                assert!(route.is_none());
                assert_eq!(
                    page.single_text().as_deref(),
                    Some("hello cats on the page")
                );
            }
            other => panic!("{other:?}"),
        }
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(
            source.contains("<h1>Hello Cats On The Page</h1>"),
            "{source}"
        );
        println!("{source}");
    }

    #[test]
    fn parses_an_html_list() {
        let build = parse("make an html list with items cat, dog, fish in list.html")
            .unwrap()
            .unwrap();
        assert_eq!(
            build.artifact,
            Artifact::Html(Html::List {
                ordered: false,
                items: vec!["cat".into(), "dog".into(), "fish".into()]
            })
        );
        assert_eq!(build.destination, Some(PathBuf::from("list.html")));
    }

    #[test]
    fn parses_bullet_points() {
        let build =
            parse("make an html list with bullet point 1 is About and bullet point 2 is Portfolio")
                .unwrap()
                .unwrap();
        assert_eq!(
            build.artifact,
            Artifact::Html(Html::List {
                ordered: false,
                items: vec!["About".into(), "Portfolio".into()]
            })
        );
    }

    #[test]
    fn builds_markdown_targets() {
        let build =
            parse("make a markdown table with headers Name, Age and rows Alice, 30 | Bob, 25")
                .unwrap()
                .unwrap();
        assert_eq!(
            render(&build.artifact).unwrap(),
            "| Name | Age |\n| --- | --- |\n| Alice | 30 |\n| Bob | 25 |"
        );

        let build = parse("make a markdown numbered list with items one, two")
            .unwrap()
            .unwrap();
        assert_eq!(render(&build.artifact).unwrap(), "1. one\n2. two");

        let build = parse("make a markdown heading level 3 Trailer")
            .unwrap()
            .unwrap();
        assert_eq!(render(&build.artifact).unwrap(), "### Trailer");
    }

    #[test]
    fn a_branch_projection_names_the_assumption_and_stays_constructed() {
        let build = project_branch(BranchProjection {
            query: "event_role(e1, patient, agarves)".to_string(),
            assumption: "event_role(e1, patient, agarves)".to_string(),
            before: "proven:Observed".to_string(),
            after: "unknown".to_string(),
            changed: true,
            witnesses: Vec::new(),
            destination: Some(PathBuf::from("branch.md")),
        })
        .expect("projection");
        assert_eq!(
            build.assumption.as_deref(),
            Some("event_role(e1, patient, agarves)")
        );
        let rendered = render(&build.artifact).expect("render");
        assert!(
            rendered.contains("assumption: `event_role(e1, patient, agarves)`"),
            "{rendered}"
        );
        assert!(rendered.contains("before: proven:Observed"), "{rendered}");
        assert!(rendered.contains("after: unknown"), "{rendered}");
        assert!(
            rendered.contains("constructed, not observed."),
            "{rendered}"
        );
        assert_eq!(build.destination, Some(PathBuf::from("branch.md")));

        let error = project_branch(BranchProjection {
            query: "event(e1)".to_string(),
            assumption: " ".to_string(),
            before: String::new(),
            after: String::new(),
            changed: false,
            witnesses: Vec::new(),
            destination: None,
        })
        .expect_err("empty assumption");
        assert!(error.contains("assumption"), "{error}");
    }

    #[test]
    fn solves_nested_rust_function() {
        let build = parse(
            "make a rust function named list_html that returns a string that contains an html list with items cat, dog",
        )
        .unwrap()
        .unwrap();
        let rendered = render(&build.artifact).unwrap();
        assert!(rendered.contains("fn list_html() -> String"));
        assert!(rendered.contains("<ul>"));
        assert!(rendered.contains("<li>cat</li>"));
    }

    #[test]
    fn a_render_counter_page_renders_and_counts() {
        let prompt = "Code a rust web server that returns a hello cats on the page with a number that is the number of times the page is rendered.";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let crate::Goal::RustServer { page, .. } = &request.goal else {
            panic!("a counter is a server page");
        };
        assert_eq!(page.parts[0], PagePart::Text("hello cats".to_string()));
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(source.contains("AtomicUsize"), "{source}");
        assert!(source.contains("Page rendered"), "{source}");
        assert!(!source.contains("<form"), "{source}");
    }

    #[test]
    fn a_multiplied_render_counter_counts_by_the_multiplier() {
        let prompt = "Code a rust web server that returns a hello cats on the page with a number that is the number of times the page is rendered multiplied by two.";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let crate::Goal::RustServer { page, .. } = &request.goal else {
            panic!("a counter is a server page");
        };
        let counter = page
            .parts
            .iter()
            .find_map(|part| match part {
                PagePart::Effect { effect, .. } if effect.kind == "counter" => Some(effect),
                _ => None,
            })
            .expect("a counter part");
        assert_eq!(counter.args.number("multiplier"), Some(2));
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(source.contains("const MULTIPLIER: usize = 2;"), "{source}");
        // The count is read from the state axis, and the handler adds the
        // multiplier; no literal count is baked into the page.
        assert!(
            source.contains("out.push_str(&state.to_string())"),
            "{source}"
        );
        assert!(
            source.contains("VIEWS.fetch_add(MULTIPLIER, Ordering::SeqCst) + MULTIPLIER"),
            "{source}"
        );
    }

    #[test]
    fn a_counter_page_has_no_dice_tests() {
        let prompt = "Code a rust web server that returns a page with \"hello cats! You are visitor [[total page views]]\" with a form submit button that when pressed increments the view counter.";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(
            source.contains("the_route_serves_and_other_paths_do_not"),
            "{source}"
        );
        assert!(
            !source.contains("a_seed_rolls_the_declared_dice"),
            "a counter page has no dice test: {source}"
        );
        assert!(!source.contains("Rng(42)"), "{source}");
    }

    #[test]
    fn a_dice_page_keeps_its_dice_tests() {
        let prompt = "Code a rust web server that returns a page with \"hello [Roll 2d6] and visitor [[views]]\" with a form submit button that when pressed increments the view counter.";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(
            source.contains("a_seed_rolls_the_declared_dice"),
            "a dice page keeps its dice test: {source}"
        );
        assert!(source.contains("Rng(42)"), "{source}");
    }

    #[test]
    fn a_counter_page_renders_atomic_state() {
        let prompt = "Code a rust web server that returns a page with \"hello cats! You are visitor [[total page views]]\" with a form submit button that when pressed increments the view counter.";
        let request = crate::parse_request(prompt)
            .expect("parse")
            .expect("request");
        let crate::Goal::RustServer { page, .. } = &request.goal else {
            panic!("a counter is a server page");
        };
        assert!(
            page.parts.iter().any(|part| matches!(
                part,
                PagePart::Text(text) if text.contains("You are visitor ")
            )),
            "{page:?}"
        );
        let counter = page
            .parts
            .iter()
            .find_map(|part| match part {
                PagePart::Effect { effect, .. } if effect.kind == "counter" => Some(effect),
                _ => None,
            })
            .expect("a counter part");
        assert_eq!(counter.args.text("label"), Some("total page views"));
        let build = crate::solve_request(request, &crate::SourceData::default()).expect("solve");
        let source = crate::render(&build.artifact).expect("render");
        assert!(source.contains("AtomicUsize"), "{source}");
        assert!(source.contains("fetch_add"), "{source}");
        assert!(source.contains("<form method="), "{source}");
        assert!(source.contains("You are visitor "), "{source}");
        assert!(source.contains("let views = VIEWS.load"), "{source}");
    }

    #[test]
    fn a_counter_page_composes_with_a_roll() {
        // The one falsifier E6 names: a state part and a value part on one page.
        let prompt = "Code a rust web server that returns a page with \"hello [Roll 2d6] and visitor [[views]]\" with a form submit button that when pressed increments the view counter.";
        let build = crate::parse(prompt).expect("parse").expect("request");
        let source = crate::render(&build.artifact).expect("render");
        assert!(
            source.contains("fn page(seed: u64, state: u64) -> String {"),
            "{source}"
        );
        assert!(source.contains("page(seed(), views)"), "{source}");
        assert!(source.contains("roll(&mut rng, 2, 6)"), "{source}");
        assert!(
            source.contains("out.push_str(&state.to_string())"),
            "{source}"
        );
        assert!(source.contains("VIEWS.load(Ordering::SeqCst)"), "{source}");
    }

    #[test]
    fn a_dynamic_page_refuses_the_static_template() {
        let prompt = "Code a rust web server that returns a dynamic page with has a counter and a form with a button to increment counter on submit.";
        let error = crate::parse_request(prompt).expect_err("the dynamic page refuses");
        assert!(error.contains("needs state"), "{error}");
    }

    #[test]
    fn parses_page_and_section_sources() {
        let request =
            parse_request("make a markdown file from pages 14–26 of book.pdf in notes.md")
                .unwrap()
                .unwrap();
        assert_eq!(
            request.source,
            SourceSpec::Pages {
                path: Some("book.pdf".to_string()),
                first: 14,
                last: 26
            }
        );
        assert_eq!(request.goal, Goal::Text);
        assert_eq!(request.destination, Some(PathBuf::from("notes.md")));

        let request =
            parse_request("make an html list from the section titles of book.pdf in outline.html")
                .unwrap()
                .unwrap();
        assert_eq!(
            request.source,
            SourceSpec::Sections {
                path: Some("book.pdf".to_string())
            }
        );
        assert_eq!(
            request.goal,
            Goal::HtmlList {
                ordered: false,
                items: vec![]
            }
        );
    }

    #[test]
    fn solves_source_requests() {
        let data = SourceData::from_text(
            "=== page 1 ===\nFirst page.\n\u{c}=== page 2 ===\nSecond page.\n",
        );
        let request = parse_request("make a markdown file from pages 1-2 of book.txt")
            .unwrap()
            .unwrap();
        let build = solve_request(request, &data).unwrap();
        let rendered = render(&build.artifact).unwrap();
        assert!(rendered.contains("First page"), "{rendered}");
        assert!(rendered.contains("Second page"), "{rendered}");
    }

    #[test]
    fn bare_sources_parse_as_scope_requests() {
        let request = parse_request("save pages 14-26 as markdown in notes.md")
            .unwrap()
            .unwrap();
        assert!(matches!(
            request.source,
            SourceSpec::Pages {
                path: None,
                first: 14,
                last: 26
            }
        ));
        assert_eq!(request.basis, SourceBasis::Scope);
        assert_eq!(request.destination, Some(PathBuf::from("notes.md")));

        let request = parse_request("turn the section titles into an html list")
            .unwrap()
            .unwrap();
        assert_eq!(request.source, SourceSpec::Sections { path: None });
        assert_eq!(request.basis, SourceBasis::Scope);
    }

    #[test]
    fn scope_binds_one_document_and_refuses_zero_or_many() {
        let mut request = parse_request("turn the section titles into an html list")
            .unwrap()
            .unwrap();
        let error = bind_scope(&mut request, &[]).unwrap_err();
        assert!(error.contains("needs a source document"), "{error}");
        let error =
            bind_scope(&mut request, &["a.pdf".to_string(), "b.pdf".to_string()]).unwrap_err();
        assert!(error.contains("more than one"), "{error}");
        bind_scope(&mut request, &["book.pdf".to_string()]).unwrap();
        assert_eq!(request.source.path(), Some("book.pdf"));
        assert_eq!(
            request.source,
            SourceSpec::Sections {
                path: Some("book.pdf".to_string())
            }
        );
    }

    #[test]
    fn explicit_source_wins_over_scope() {
        let mut request = parse_request("make an html list from the section titles of book.pdf")
            .unwrap()
            .unwrap();
        bind_scope(
            &mut request,
            &["other.pdf".to_string(), "third.pdf".to_string()],
        )
        .unwrap();
        assert_eq!(request.source.path(), Some("book.pdf"));
        assert_eq!(request.basis, SourceBasis::Explicit);
    }

    #[test]
    fn accepts_the_common_verbs() {
        for verb in [
            "make", "create", "develop", "return", "produce", "build", "generate",
        ] {
            let prompt = format!("{verb} an html list with items a, b");
            let build = parse(&prompt).unwrap().unwrap();
            assert!(matches!(build.artifact, Artifact::Html(Html::List { .. })));
        }
    }

    #[test]
    fn unknown_tag_refuses() {
        let error = parse("make an html frobnicate with children a, b").unwrap_err();
        assert!(error.contains("not a valid html tag"), "{error}");
    }

    #[test]
    fn recognizes_construction_prompts_and_extracts_the_source() {
        assert!(recognizes(
            "make an html list with items cat, dog, fish in list.html"
        ));
        assert!(!recognizes("who wrote this chapter?"));
        assert_eq!(
            source_path("make a markdown file from pages 14-26 of book.pdf in notes.md"),
            Some("book.pdf".to_string())
        );
        assert_eq!(source_path("who wrote this chapter?"), None);
    }
}
