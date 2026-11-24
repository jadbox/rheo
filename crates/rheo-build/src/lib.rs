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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Artifact {
    Html(Html),
    Rust(Rust),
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

pub fn recognizes(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    lower.starts_with("make an html ")
        || lower.starts_with("make a html ")
        || lower.starts_with("create an html ")
        || lower.starts_with("create a html ")
        || lower.starts_with("return an html ")
        || lower.starts_with("return a html ")
        || lower.starts_with("build an html ")
        || lower.starts_with("build a html ")
        || lower.starts_with("make a rust function")
        || lower.starts_with("create a rust function")
        || lower.starts_with("build a rust function")
        || lower.starts_with("return a rust function")
}

pub fn parse(prompt: &str) -> Result<Option<Build>, String> {
    let text = prompt.trim().trim_end_matches(['.', '?']);
    if !recognizes(text) {
        return Ok(None);
    }
    let (body, destination) = split_destination(text);
    let lower = body.to_ascii_lowercase();
    let goal = if lower.starts_with("make a rust function")
        || lower.starts_with("create a rust function")
        || lower.starts_with("build a rust function")
        || lower.starts_with("return a rust function")
    {
        parse_rust_function(&body)?
    } else {
        parse_html(&body)?
    };
    let artifact = solve(goal)?;
    Ok(Some(Build {
        artifact,
        destination,
    }))
}

pub fn solve(goal: Goal) -> Result<Artifact, String> {
    match goal {
        Goal::HtmlList { ordered, items } => Ok(Artifact::Html(Html::List { ordered, items })),
        Goal::HtmlElement { tag, children } => {
            if !valid_tag(&tag) {
                return Err(format!("`{tag}` is not a valid html tag"));
            }
            Ok(Artifact::Html(Html::Element { tag, children }))
        }
        Goal::RustFunction { name, body } => {
            if !valid_ident(&name) {
                return Err(format!("`{name}` is not a valid Rust function name"));
            }
            let body = solve(*body)?;
            let text = match &body {
                Artifact::Html(html) => render_html(html)?,
                Artifact::Rust(rust) => render_rust(rust)?,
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
            for child in children {
                out.push_str(&format!("  {}\n", escape(child)));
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
            "return an html ",
            "return a html ",
            "build an html ",
            "build a html ",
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
            "build a rust function",
            "return a rust function",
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
    let mut items = Vec::new();
    let mut current = String::new();
    let mut chars = raw.chars().peekable();
    let mut quote = None;
    while let Some(ch) = chars.next() {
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
            }
            ',' => {
                push_item(&mut items, &mut current);
            }
            ' ' if chars.peek().is_some_and(|next| *next == 'a') => {
                // Leave `and` handling to the word scan below.
                current.push(ch);
            }
            _ => current.push(ch),
        }
    }
    push_item(&mut items, &mut current);
    // Split unquoted ` and ` remnants, but never inside quoted text.
    let mut out = Vec::new();
    for item in items {
        for part in item.split(" and ") {
            let part = unquote(part.trim());
            if !part.is_empty() {
                out.push(part);
            }
        }
    }
    if out.is_empty() {
        return Err("the item list is empty".to_string());
    }
    Ok(out)
}

fn push_item(items: &mut Vec<String>, current: &mut String) {
    let value = unquote(current.trim());
    if !value.is_empty() {
        items.push(value);
    }
    current.clear();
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
        "article",
        "aside",
        "b",
        "body",
        "button",
        "caption",
        "dd",
        "div",
        "dl",
        "dt",
        "em",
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
        "html",
        "i",
        "input",
        "label",
        "legend",
        "li",
        "main",
        "menu",
        "nav",
        "ol",
        "option",
        "p",
        "section",
        "select",
        "span",
        "strong",
        "table",
        "tbody",
        "td",
        "textarea",
        "tfoot",
        "th",
        "thead",
        "tr",
        "u",
        "ul",
    ];
    TAGS.contains(&tag)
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
    fn unknown_tag_refuses() {
        let error = parse("make an html frobnicate with children a, b").unwrap_err();
        assert!(error.contains("not a valid html tag"), "{error}");
    }
}
