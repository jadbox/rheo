//! Target profiles: one vocabulary for verbs and targets, one table for the
//! HTML tag set.
//!
//! A target is a row, not a branch. Adding a target means adding its phrase to
//! [`TARGETS`] and its goal/artifact arm to the solver; the sentence grammar
//! never grows a new prefix chain.

/// The construction verbs. Every target accepts every verb.
pub(crate) const VERBS: &[&str] = &[
    "make", "create", "develop", "return", "produce", "build", "generate", "code",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Html,
    RustFunction,
    RustServer,
    Markdown,
}

/// `(phrase after the verb, target)`. The phrases are disjoint.
pub(crate) const TARGETS: &[(&str, Target)] = &[
    ("an html ", Target::Html),
    ("a html ", Target::Html),
    ("a rust function", Target::RustFunction),
    ("a rust web server", Target::RustServer),
    ("a rust webserver", Target::RustServer),
    ("a rust http server", Target::RustServer),
    ("a rust server", Target::RustServer),
    ("a markdown ", Target::Markdown),
];

/// The parenthetical after a verb that names a document source.
pub(crate) const SOURCE_TAILS: &[&str] = &[
    " from pages ",
    " from page ",
    " from the section titles ",
    " from section titles ",
    " from the section headings ",
    " from section headings ",
    " from the chapter titles ",
    " from chapter titles ",
    " from the chapter headings ",
    " from chapter headings ",
    " from the sections ",
    " from sections ",
    " from the chapters ",
    " from chapters ",
    " from the headings ",
    " from headings ",
];

/// The target named after `verb ` in `lower`, with the byte offset of the
/// target phrase's end. `lower` must be an ASCII lowercase copy of the body,
/// so offsets are valid in the original.
pub(crate) fn target_of(lower: &str) -> Option<(Target, usize)> {
    for verb in VERBS {
        let Some(rest) = lower
            .strip_prefix(verb)
            .and_then(|rest| rest.strip_prefix(' '))
        else {
            continue;
        };
        let base = verb.len() + 1;
        for (phrase, target) in TARGETS {
            if rest.starts_with(phrase) {
                return Some((*target, base + phrase.len()));
            }
        }
    }
    None
}

pub(crate) fn valid_tag(tag: &str) -> bool {
    TAGS.contains(&tag)
}

pub(crate) fn is_void_tag(tag: &str) -> bool {
    VOID_TAGS.contains(&tag)
}

pub(crate) fn child_tag(tag: &str) -> Option<&'static str> {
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

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A Markdown cell or list item: no raw newline, no unescaped pipe.
pub(crate) fn markdown_escape(text: &str) -> String {
    text.replace('\n', " ").replace('|', "\\|")
}

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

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
