//! One answer envelope for the CLI and the service.
//!
//! The same request returns the same shape on `--json` and
//! `/v1/chat/completions`: a status, the target, the source basis, a refusal
//! code and reason, the next commands, and either rows or one typed artifact.
//! A volatile effect is carried as its spec and rendered source, never frozen
//! as a value (a clock artifact states `now()`, not a timestamp).

use plugin_api::Json;

/// The three answers the engine gives: a result, a named refusal, or
/// `Unknown` with the missing link. There is no fourth "partial".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Refused,
    Unknown,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Refused => "refused",
            Self::Unknown => "unknown",
        }
    }
}

/// Where an answer came from. The basis is attribution, not confidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Basis {
    /// A library entry, named.
    Library { entry: String },
    /// An explicit target the request named.
    Explicit { target: String },
    /// One attested span.
    Attested { source: String, line: usize },
    /// No source (a self-contained computation or a refusal before reading).
    None,
}

impl Basis {
    pub fn json(&self) -> Json {
        match self {
            Self::Library { entry } => Json::object(vec![
                ("kind", Json::string("library")),
                ("entry", Json::string(entry)),
            ]),
            Self::Explicit { target } => Json::object(vec![
                ("kind", Json::string("explicit")),
                ("target", Json::string(target)),
            ]),
            Self::Attested { source, line } => Json::object(vec![
                ("kind", Json::string("attested")),
                ("source", Json::string(source)),
                ("line", Json::number(line)),
            ]),
            Self::None => Json::object(vec![("kind", Json::string("none"))]),
        }
    }
}

/// One answer row: a label and its detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub detail: String,
}

/// A typed artifact: the spec it came from and the source it rendered to.
/// The effect is never evaluated into the envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    pub spec: String,
    pub rendered: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    Rows(Vec<Row>),
    Artifact(Artifact),
}

/// The one envelope. `source` is the answer's basis; `body` is either rows or
/// one artifact, never both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub status: Status,
    pub target: Option<String>,
    pub source: Basis,
    pub reason_code: String,
    pub reason: String,
    pub next: Vec<String>,
    pub body: Body,
}

impl Envelope {
    pub fn rows(target: Option<String>, source: Basis, rows: Vec<Row>) -> Self {
        Self {
            status: Status::Ok,
            target,
            source,
            reason_code: "answered".to_string(),
            reason: String::new(),
            next: Vec::new(),
            body: Body::Rows(rows),
        }
    }

    pub fn artifact(target: Option<String>, source: Basis, spec: String, rendered: String) -> Self {
        Self {
            status: Status::Ok,
            target,
            source,
            reason_code: "rendered".to_string(),
            reason: String::new(),
            next: Vec::new(),
            body: Body::Artifact(Artifact { spec, rendered }),
        }
    }

    pub fn refused(
        target: Option<String>,
        source: Basis,
        code: &str,
        reason: &str,
        next: Vec<String>,
    ) -> Self {
        Self {
            status: Status::Refused,
            target,
            source,
            reason_code: code.to_string(),
            reason: reason.to_string(),
            next,
            body: Body::Rows(Vec::new()),
        }
    }

    /// The deterministic JSON text for `--json` and the HTTP envelope. The
    /// tree is the shape; this is its one writer, so both surfaces agree.
    pub fn render(&self) -> String {
        render_json(&self.json())
    }

    pub fn json(&self) -> Json {
        let mut pairs = vec![
            ("status", Json::string(self.status.as_str())),
            (
                "target",
                match &self.target {
                    Some(target) => Json::string(target),
                    None => Json::Null,
                },
            ),
            ("source", self.source.json()),
            ("reason_code", Json::string(&self.reason_code)),
            ("reason", Json::string(&self.reason)),
            (
                "next",
                Json::array(self.next.iter().map(Json::string).collect()),
            ),
        ];
        match &self.body {
            Body::Rows(rows) => pairs.push((
                "rows",
                Json::array(
                    rows.iter()
                        .map(|row| {
                            Json::object(vec![
                                ("label", Json::string(&row.label)),
                                ("detail", Json::string(&row.detail)),
                            ])
                        })
                        .collect(),
                ),
            )),
            Body::Artifact(artifact) => pairs.push((
                "artifact",
                Json::object(vec![
                    ("spec", Json::string(&artifact.spec)),
                    ("rendered", Json::string(&artifact.rendered)),
                ]),
            )),
        }
        Json::object(pairs)
    }
}

fn render_json(json: &Json) -> String {
    match json {
        Json::Null => "null".to_string(),
        Json::Bool(value) => value.to_string(),
        Json::Number(value) => value.clone(),
        Json::String(value) => {
            let mut out = String::with_capacity(value.len() + 2);
            out.push('"');
            for ch in value.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
                    ch => out.push(ch),
                }
            }
            out.push('"');
            out
        }
        Json::Array(values) => format!(
            "[{}]",
            values.iter().map(render_json).collect::<Vec<_>>().join(",")
        ),
        Json::Object(pairs) => format!(
            "{{{}}}",
            pairs
                .iter()
                .map(|(key, value)| format!("\"{}\":{}", key, render_json(value)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}
