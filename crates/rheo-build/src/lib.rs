//! Typed construction: parse one sentence into a small goal tree, solve it
//! into a typed artifact, and render it through one target profile.
//!
//! This is deliberately not a general English parser. A sentence is accepted
//! only when it matches the construction grammar; unknown tags, empty item
//! lists, and ambiguous destinations refuse.

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    HtmlList { ordered: bool, items: Vec<String> },
    HtmlElement { tag: String, children: Vec<String> },
    RustFunction { name: String, body: Box<Goal> },
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSpec {
    Literal,
    Pages {
        path: String,
        first: usize,
        last: usize,
    },
    Sections {
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub source: SourceSpec,
    pub goal: Goal,
    pub destination: Option<PathBuf>,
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
    Rust(Rust),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Html {
    List { ordered: bool, items: Vec<String> },
    Element { tag: String, children: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rust {
    Function { name: String, body: Box<Rust> },
    StringLiteral(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build {
    pub artifact: Artifact,
    pub destination: Option<PathBuf>,
}

const VERBS: &[&str] = &[
    "make", "create", "develop", "return", "produce", "build", "generate",
];

pub fn recognizes(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    let artifact = VERBS.iter().any(|verb| {
        lower.starts_with(&format!("{verb} an html "))
            || lower.starts_with(&format!("{verb} a html "))
            || lower.starts_with(&format!("{verb} a rust function"))
    });
    let source = VERBS
        .iter()
        .any(|verb| lower.starts_with(&format!("{verb} ")))
        && (lower.contains(" from pages ")
            || lower.contains(" from page ")
            || lower.contains(" from the section titles ")
            || lower.contains(" from section titles "));
    artifact || source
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
    }))
}

pub fn parse_request(prompt: &str) -> Result<Option<Request>, String> {
    let text = prompt.trim().trim_end_matches(['.', '?']);
    if !recognizes(text) {
        return Ok(None);
    }
    let (body, destination) = split_destination(text);
    if let Some((source, prefix)) = parse_source(&body)? {
        let goal = source_goal(prefix, &source)?;
        return Ok(Some(Request {
            source,
            goal,
            destination,
        }));
    }
    Ok(Some(Request {
        source: SourceSpec::Literal,
        goal: parse_goal(&body)?,
        destination,
    }))
}

pub fn source_path(prompt: &str) -> Option<String> {
    match parse_request(prompt).ok().flatten()?.source {
        SourceSpec::Pages { path, .. } | SourceSpec::Sections { path } => Some(path),
        SourceSpec::Literal => None,
    }
}

fn parse_goal(body: &str) -> Result<Goal, String> {
    let lower = body.to_ascii_lowercase();
    if VERBS
        .iter()
        .any(|verb| lower.starts_with(&format!("{verb} a rust function")))
    {
        parse_rust_function(body)
    } else {
        parse_html(body)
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
        let (range, path) = rest
            .split_once(" of ")
            .ok_or_else(|| "expected `pages A-B of <document>`".to_string())?;
        let (first, last) = parse_range(range)?;
        let path = path.trim().trim_matches('"');
        if path.is_empty() {
            return Err("the page source needs a document path".to_string());
        }
        return Ok(Some((
            SourceSpec::Pages {
                path: path.to_string(),
                first,
                last,
            },
            prefix,
        )));
    }
    for cue in ["section titles of ", "sections of "] {
        if let Some(path) = source.strip_prefix(cue) {
            let path = path.trim().trim_matches('"');
            if path.is_empty() {
                return Err("the section source needs a document path".to_string());
            }
            return Ok(Some((
                SourceSpec::Sections {
                    path: path.to_string(),
                },
                prefix,
            )));
        }
    }
    Ok(None)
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
    if lower.contains("html list") || lower.contains("bulleted list") {
        return Ok(Goal::HtmlList {
            ordered: false,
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
    Err("expected `make a markdown file` or `make an html list`".to_string())
}

pub fn solve_request(request: Request, source: &SourceData) -> Result<Build, String> {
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
                    items: pages
                        .iter()
                        .map(|page| {
                            page.text
                                .lines()
                                .map(str::trim)
                                .find(|line| !line.is_empty())
                                .unwrap_or("")
                                .to_string()
                        })
                        .collect(),
                }),
                _ => return Err("a page source supports text or an html list".to_string()),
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
                _ => return Err("a section source supports text or an html list".to_string()),
            }
        }
    };
    Ok(Build {
        artifact,
        destination: request.destination,
    })
}

pub fn solve(goal: Goal) -> Result<Artifact, String> {
    match goal {
        Goal::HtmlList { ordered, items } => Ok(Artifact::Html(Html::List { ordered, items })),
        Goal::HtmlElement { tag, children } => {
            if !valid_tag(&tag) {
                return Err(format!("`{tag}` is not a valid html tag"));
            }
            if is_void_tag(&tag) && !children.is_empty() {
                return Err(format!(
                    "`{tag}` is a void element and cannot have children"
                ));
            }
            Ok(Artifact::Html(Html::Element { tag, children }))
        }
        Goal::Text => Ok(Artifact::Text(String::new())),
        Goal::RustFunction { name, body } => {
            if !valid_ident(&name) {
                return Err(format!("`{name}` is not a valid Rust function name"));
            }
            let body = solve(*body)?;
            let text = match &body {
                Artifact::Html(html) => render_html(html)?,
                Artifact::Rust(rust) => render_rust(rust)?,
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
        Artifact::Rust(rust) => render_rust(rust),
        Artifact::Text(text) => Ok(text.clone()),
    }
}

fn render_html(html: &Html) -> Result<String, String> {
    match html {
        Html::List { ordered, items } => {
            let tag = if *ordered { "ol" } else { "ul" };
            let mut out = format!("<{tag}>\n");
            for item in items {
                out.push_str(&format!("  <li>{}</li>\n", escape(item)));
            }
            out.push_str(&format!("</{tag}>"));
            Ok(out)
        }
        Html::Element { tag, children } => {
            let mut out = format!("<{tag}>\n");
            let child_tag = child_tag(tag);
            for child in children {
                match child_tag {
                    Some(child_tag) => {
                        out.push_str(&format!("  <{child_tag}>{}</{child_tag}>\n", escape(child)));
                    }
                    None => out.push_str(&format!("  {}\n", escape(child))),
                }
            }
            out.push_str(&format!("</{tag}>"));
            Ok(out)
        }
    }
}

fn render_rust(rust: &Rust) -> Result<String, String> {
    match rust {
        Rust::StringLiteral(text) => Ok(format!("\"{}\"", escape_rust(text))),
        Rust::Function { name, body } => {
            let body = render_rust(body)?;
            Ok(format!(
                "fn {name}() -> String {{\n    String::from({body})\n}}\n"
            ))
        }
    }
}

fn parse_html(text: &str) -> Result<Goal, String> {
    let body = strip_prefixes(
        text,
        &[
            "make an html ",
            "make a html ",
            "create an html ",
            "create a html ",
            "develop an html ",
            "develop a html ",
            "return an html ",
            "return a html ",
            "produce an html ",
            "produce a html ",
            "build an html ",
            "build a html ",
            "generate an html ",
            "generate a html ",
        ],
    )
    .ok_or_else(|| "expected `make an html ...`".to_string())?;
    let body_lower = body.to_ascii_lowercase();
    if body_lower.starts_with("list")
        || body_lower.starts_with("li list")
        || body_lower.starts_with("bullet list")
        || body_lower.starts_with("numbered list")
    {
        let ordered = body_lower.contains("numbered") || body_lower.contains("ordered");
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
    if tag.is_empty() || !valid_tag(tag) {
        return Err(format!("`{tag}` is not a valid html tag"));
    }
    let children = items_after(rest)?;
    Ok(Goal::HtmlElement {
        tag: tag.to_string(),
        children,
    })
}

fn parse_rust_function(text: &str) -> Result<Goal, String> {
    let body = strip_prefixes(
        text,
        &[
            "make a rust function",
            "create a rust function",
            "develop a rust function",
            "return a rust function",
            "produce a rust function",
            "build a rust function",
            "generate a rust function",
        ],
    )
    .ok_or_else(|| "expected `make a rust function`".to_string())?;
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
    let inner = inner.strip_prefix("an ").unwrap_or(inner);
    let inner = inner.strip_prefix("a ").unwrap_or(inner);
    let inner = if inner.to_ascii_lowercase().starts_with("html ") {
        format!("make an {inner}")
    } else {
        format!("make an html {inner}")
    };
    let goal = parse_html(&inner)?;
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

fn split_destination(text: &str) -> (String, Option<PathBuf>) {
    let lower = text.to_ascii_lowercase();
    let mut best = None;
    for (index, _) in lower.match_indices(" in ") {
        let tail = text[index + 4..].trim();
        if ["html", "rs", "md", "json", "txt"].iter().any(|extension| {
            tail.to_ascii_lowercase()
                .ends_with(&format!(".{extension}"))
        }) {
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

fn valid_tag(tag: &str) -> bool {
    const TAGS: &[&str] = &[
        "a",
        "abbr",
        "address",
        "area",
        "article",
        "aside",
        "audio",
        "b",
        "base",
        "bdi",
        "bdo",
        "blockquote",
        "body",
        "br",
        "button",
        "canvas",
        "caption",
        "cite",
        "code",
        "col",
        "colgroup",
        "data",
        "datalist",
        "dd",
        "del",
        "details",
        "dfn",
        "dialog",
        "div",
        "dl",
        "dt",
        "em",
        "embed",
        "fieldset",
        "figcaption",
        "figure",
        "footer",
        "form",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "head",
        "header",
        "hgroup",
        "hr",
        "html",
        "i",
        "iframe",
        "img",
        "input",
        "ins",
        "kbd",
        "label",
        "legend",
        "li",
        "link",
        "main",
        "map",
        "mark",
        "menu",
        "meta",
        "meter",
        "nav",
        "noscript",
        "object",
        "ol",
        "optgroup",
        "option",
        "output",
        "p",
        "param",
        "picture",
        "pre",
        "progress",
        "q",
        "rp",
        "rt",
        "ruby",
        "s",
        "samp",
        "script",
        "search",
        "section",
        "select",
        "slot",
        "small",
        "source",
        "span",
        "strong",
        "style",
        "sub",
        "summary",
        "sup",
        "svg",
        "table",
        "tbody",
        "td",
        "template",
        "textarea",
        "tfoot",
        "th",
        "thead",
        "time",
        "title",
        "tr",
        "track",
        "u",
        "ul",
        "var",
        "video",
        "wbr",
    ];
    TAGS.contains(&tag)
}

fn child_tag(tag: &str) -> Option<&'static str> {
    match tag {
        "ul" | "ol" | "menu" => Some("li"),
        "select" | "datalist" | "optgroup" => Some("option"),
        "dl" => Some("dt"),
        "table" => Some("tr"),
        "tr" => Some("td"),
        "figure" => Some("figcaption"),
        _ => None,
    }
}

fn is_void_tag(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

fn valid_ident(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_rust(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn parses_page_and_section_sources() {
        let request =
            parse_request("make a markdown file from pages 14–26 of book.pdf in notes.md")
                .unwrap()
                .unwrap();
        assert_eq!(
            request.source,
            SourceSpec::Pages {
                path: "book.pdf".to_string(),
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
                path: "book.pdf".to_string()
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
}
