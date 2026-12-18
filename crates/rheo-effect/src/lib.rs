//! The typed page IR and the one answer envelope for the CLI and the service.
//!
//! A page is a list of parts; a runtime effect is a catalog key with typed
//! arguments, never a Rust variant, so a kind can be data (and, later, a row
//! the book gate promoted). The envelope is the same shape on `--json` and
//! `/v1/chat/completions`: a status, the target, the source basis, a refusal
//! code and reason, the next commands, and either rows or one typed artifact.
//! A volatile effect is carried as its spec and rendered source, never frozen
//! as a value (a clock artifact states `now()`, not a timestamp).

pub use plugin_api::{Json, collapse_whitespace, fnv1a64, is_word_char};

pub mod request;
pub mod response;

/// The global cap on CPU parallelism for reader work (index/graph builds,
/// ledger loads). `RHEO_MAX_THREADS` overrides it; unset or unparsable
/// means 8, and the result never exceeds the machine's parallelism (and is
/// never 0: 1 is the sequential path). Read once per process.
pub fn max_threads() -> usize {
    static THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *THREADS.get_or_init(|| {
        let want = std::env::var("RHEO_MAX_THREADS")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(8);
        let available = std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(1);
        want.max(1).min(available.max(1))
    })
}

pub use request::{Flags, Intent, MissingTarget, Request, Target};
pub use response::{Act, Response, ResponseTier, Stance};

/// One part of a page: literal text, a runtime effect, or a resolved fragment.
/// The two non-text roles are distinct: an effect is a slot the renderer fills
/// at run time, a fragment is a value resolved at construction time. Both carry
/// their basis, because a page is not one source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PagePart {
    Text(String),
    Effect { effect: PageEffect, basis: Basis },
    Fragment { fragment: Fragment, basis: Basis },
}

impl PagePart {
    /// The part's provenance, or `None` for literal text.
    pub fn basis(&self) -> Option<&Basis> {
        match self {
            Self::Text(_) => None,
            Self::Effect { basis, .. } | Self::Fragment { basis, .. } => Some(basis),
        }
    }
}

/// A fragment resolved at construction time: its kind and the value its
/// resolver returned. No runtime code is emitted for it, so the document cannot
/// drift from the body that was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    pub kind: String,
    pub text: String,
}

/// One typed argument to a page effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgValue {
    Number(u64),
    /// A declared word: a scope, a zone, a format. It is typed by the row's
    /// `ArgKind::Choice`, so a word the row does not admit refuses.
    Word(String),
    /// Declared text the row carries as data: a page label, a phrase.
    Text(String),
}

impl ArgValue {
    /// The value as a row hole spells it.
    pub fn text(&self) -> String {
        match self {
            Self::Number(number) => number.to_string(),
            Self::Word(word) => word.clone(),
            Self::Text(text) => text.clone(),
        }
    }
}

/// A page effect's arguments, in the order the source stated them. The
/// catalog's schema names the arguments a kind accepts; a name the schema does
/// not know is a refusal, never an ignored slot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args(pub Vec<(String, ArgValue)>);

impl Args {
    pub fn new(numbers: impl IntoIterator<Item = (&'static str, u64)>) -> Self {
        Self(
            numbers
                .into_iter()
                .map(|(name, value)| (name.to_string(), ArgValue::Number(value)))
                .collect(),
        )
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        self.0.iter().find_map(|(declared, value)| match value {
            ArgValue::Number(number) if declared == name => Some(*number),
            _ => None,
        })
    }

    /// Add a declared word argument (a row's `ArgKind::Choice`).
    pub fn with_word(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.0
            .push((name.to_string(), ArgValue::Word(value.into())));
        self
    }

    pub fn word(&self, name: &str) -> Option<&str> {
        self.0.iter().find_map(|(declared, value)| match value {
            ArgValue::Word(word) if declared == name => Some(word.as_str()),
            _ => None,
        })
    }

    /// Add a declared text argument (a row's `ArgKind::Text`).
    pub fn with_text(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.0
            .push((name.to_string(), ArgValue::Text(value.into())));
        self
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.0.iter().find_map(|(declared, value)| match value {
            ArgValue::Text(text) if declared == name => Some(text.as_str()),
            _ => None,
        })
    }
}

/// A runtime effect a page may carry: a catalog key and its typed arguments.
/// The key is the catalog's vocabulary, never a Rust variant, so a learned row
/// is data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageEffect {
    pub kind: String,
    pub args: Args,
}

impl PageEffect {
    pub fn new(kind: impl Into<String>, args: Args) -> Self {
        Self {
            kind: kind.into(),
            args,
        }
    }
}

/// The render class: a value effect is a page template; a state effect
/// contributes a server skeleton, a handler, and a page fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderClass {
    Value,
    State,
}

/// The argument kinds a row may declare. `Number` is the only one a page
/// effect needs today; the enum keeps the schema typed and extensible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgKind {
    Number,
    /// One of a closed set of words. The set is the row's spelling of its
    /// accepted values; a word outside it refuses by name.
    Choice(&'static [&'static str]),
    /// Free text the row carries. A row that needs a shape validates it in its
    /// parser; the schema only says the slot is text.
    Text,
}

/// The environment a page effect needs from its caller: the page's signature
/// is the union of its parts' axes, so a static page stays zero-argument and a
/// roll-plus-clock page takes both. One axis order drives the signature and
/// the call site.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Env(u8);

impl Env {
    pub const SEED: Env = Env(1);
    pub const NOW: Env = Env(2);
    pub const STATE: Env = Env(4);

    pub const fn empty() -> Self {
        Env(0)
    }

    pub const fn contains(self, other: Env) -> bool {
        self.0 & other.0 == other.0
    }

    pub const fn union(self, other: Env) -> Env {
        Env(self.0 | other.0)
    }
}

impl std::ops::BitOr for Env {
    type Output = Env;

    fn bitor(self, rhs: Env) -> Env {
        Env(self.0 | rhs.0)
    }
}

/// The one axis order: the signature and the call site both read it, so a
/// two-axis page cannot swap its arguments silently.
pub const ENV_AXES: [(&str, Env); 3] = [
    ("seed", Env::SEED),
    ("now", Env::NOW),
    ("state", Env::STATE),
];

/// One target's row: the target it spells (a language or runtime name), the
/// template with `__NAME__` holes, and the helpers that template needs. A
/// target with no row refuses before code is emitted; the row is data, so a
/// second target is a second row, not a renderer branch.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub target: &'static str,
    pub template: &'static str,
    pub helpers: &'static str,
}

impl Row {
    fn holes(&self) -> Vec<String> {
        hole_names(self.template)
    }
}

/// One target's state contribution: a `State` effect is not a page-body
/// template. It adds imports and statics to the server, runs a handler before
/// the page renders, and appends one fragment whose expression reads the
/// page's `state`.
#[derive(Debug, Clone, Copy)]
pub struct StateRow {
    pub target: &'static str,
    pub imports: &'static [&'static str],
    /// Declarations placed above the page; holes are checked like a page row's.
    pub statics: &'static str,
    /// The handler when the page submits a form: the visitor increments.
    pub on_submit: &'static str,
    /// The handler when the page has no form: a render increments.
    pub on_render: &'static str,
    /// A Rust expression that renders this part, reading `views`.
    pub fragment: &'static str,
    pub helpers: &'static str,
}

impl StateRow {
    fn holes(&self) -> Vec<String> {
        let mut out = hole_names(self.statics);
        for name in hole_names(self.on_submit)
            .into_iter()
            .chain(hole_names(self.on_render))
            .chain(hole_names(self.fragment))
        {
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }
}

/// The `__NAME__` hole names in a template, in first-appearance order. A scan
/// consumes both delimiters, so a repeated hole is one name and a closing
/// delimiter never starts the next hole.
fn hole_names(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(at) = rest.find("__") {
        let after = &rest[at + 2..];
        let Some(close) = after.find("__") else {
            break;
        };
        let name = after[..close].to_ascii_lowercase();
        if !out.contains(&name) {
            out.push(name);
        }
        rest = &after[close + 2..];
    }
    out
}

/// One effect kind the catalog admits: the class, the cues that name it in a
/// placeholder, the argument schema, the parser that reads a cue's arguments,
/// and its rows: page rows for a `Value` kind, state rows for a `State` kind.
#[derive(Debug, Clone)]
pub struct EffectDefinition {
    pub kind: &'static str,
    pub class: RenderClass,
    /// The row's own provenance: a built-in row is declared; a learned row
    /// carries its book span (E8). A part copies it, never invents one.
    pub basis: Basis,
    /// What the page must be given for this row: the page's signature is the
    /// union of its parts' env, never a template ladder.
    pub env: Env,
    /// The lowercase spellings a placeholder may use for this kind
    /// (`[roll …]`, `[dice …]`). A cue is syntax; the kind is identity.
    pub cues: &'static [&'static str],
    pub args: &'static [(&'static str, ArgKind)],
    /// The targets this kind can be spelled for. A `Value` kind has page
    /// rows; a `State` kind has state rows. The class decides which table the
    /// load and the writer read, never a kind match.
    pub rows: &'static [Row],
    pub state_rows: &'static [StateRow],
    /// Read the cue and the text after it into the row's typed arguments.
    /// The cue is passed because two cues may name one kind with a different
    /// declared scope (`[server …]` vs `[client …]`).
    pub parse: fn(&str, &str) -> Result<Args, String>,
}

/// One fragment kind: the cues that name it in a placeholder, its provenance,
/// and the resolver that computes its value at construction time.
#[derive(Debug, Clone)]
pub struct FragmentDefinition {
    pub kind: &'static str,
    pub cues: &'static [&'static str],
    /// The fragment's provenance. A resolver that cannot attribute its value
    /// carries `Basis::None`, and a part with no basis refuses at validation.
    pub basis: Basis,
    /// Read the cue and the rest into the value the page carries. The resolver
    /// may refuse by name; it never emits runtime code.
    pub resolve: fn(&str, &str) -> Result<String, String>,
}

/// A closed catalog: one kind namespace for effects and fragments, unique kinds
/// at load, and one validation of a page's parts. A fragment and an effect must
/// not shadow one placeholder, so a kind is unique across both.
#[derive(Debug, Clone, Default)]
pub struct PageCatalog {
    effects: Vec<EffectDefinition>,
    fragments: Vec<FragmentDefinition>,
}

impl PageCatalog {
    pub fn new(
        effects: Vec<EffectDefinition>,
        fragments: Vec<FragmentDefinition>,
    ) -> Result<Self, String> {
        for (at, definition) in effects.iter().enumerate() {
            if effects[..at]
                .iter()
                .any(|prior| prior.kind == definition.kind)
            {
                return Err(format!("two effect rows for `{}`", definition.kind));
            }
            if fragments.iter().any(|row| row.kind == definition.kind) {
                return Err(format!(
                    "`{}` is both an effect and a fragment",
                    definition.kind
                ));
            }
            // The class decides the table. A base with both or neither is a
            // load error, so a writer never has to guess which one to read.
            match definition.class {
                RenderClass::Value => {
                    if definition.rows.is_empty() || !definition.state_rows.is_empty() {
                        return Err(format!(
                            "the value kind `{}` needs page rows and no state rows",
                            definition.kind
                        ));
                    }
                }
                RenderClass::State => {
                    if definition.state_rows.is_empty() || !definition.rows.is_empty() {
                        return Err(format!(
                            "the state kind `{}` needs state rows and no page rows",
                            definition.kind
                        ));
                    }
                }
            }
            let check = |target: &str, holes: Vec<String>| -> Result<(), String> {
                for hole in holes {
                    if !definition.args.iter().any(|(name, _)| *name == hole) {
                        return Err(format!(
                            "the `{target}` row for `{}` has an unknown hole `__{}__`",
                            definition.kind,
                            hole.to_ascii_uppercase()
                        ));
                    }
                }
                Ok(())
            };
            for (at, row) in definition.rows.iter().enumerate() {
                if definition.rows[..at]
                    .iter()
                    .any(|prior| prior.target == row.target)
                {
                    return Err(format!(
                        "`{}` has two rows for target `{}`",
                        definition.kind, row.target
                    ));
                }
                check(row.target, row.holes())?;
            }
            for (at, row) in definition.state_rows.iter().enumerate() {
                if definition.state_rows[..at]
                    .iter()
                    .any(|prior| prior.target == row.target)
                {
                    return Err(format!(
                        "`{}` has two state rows for target `{}`",
                        definition.kind, row.target
                    ));
                }
                check(row.target, row.holes())?;
            }
        }
        for (at, definition) in fragments.iter().enumerate() {
            if fragments[..at]
                .iter()
                .any(|prior| prior.kind == definition.kind)
            {
                return Err(format!("two fragment rows for `{}`", definition.kind));
            }
        }
        Ok(Self { effects, fragments })
    }

    pub fn lookup(&self, kind: &str) -> Option<&EffectDefinition> {
        self.effects.iter().find(|row| row.kind == kind)
    }

    pub fn lookup_fragment(&self, kind: &str) -> Option<&FragmentDefinition> {
        self.fragments.iter().find(|row| row.kind == kind)
    }

    /// Read a placeholder's inside text into the part it names. One surface for
    /// every kind: the cue selects an effect or a fragment, and an unknown cue
    /// refuses with the catalog's vocabulary instead of becoming page text.
    pub fn part(&self, inside: &str) -> Result<PagePart, String> {
        let inside = inside.trim();
        let (cue, rest) = match inside.split_once(char::is_whitespace) {
            Some((cue, rest)) => (cue, rest.trim()),
            None => (inside, ""),
        };
        let cue = cue.to_ascii_lowercase();
        if let Some(definition) = self
            .effects
            .iter()
            .find(|row| row.cues.iter().any(|known| *known == cue))
        {
            let args = (definition.parse)(&cue, rest)?;
            let effect = PageEffect::new(definition.kind, args);
            self.validate_effect(&effect)?;
            return Ok(PagePart::Effect {
                effect,
                basis: definition.basis.clone(),
            });
        }
        if let Some(definition) = self
            .fragments
            .iter()
            .find(|row| row.cues.iter().any(|known| *known == cue))
        {
            let text = (definition.resolve)(&cue, rest)?;
            return Ok(PagePart::Fragment {
                fragment: Fragment {
                    kind: definition.kind.to_string(),
                    text,
                },
                basis: definition.basis.clone(),
            });
        }
        let known: Vec<String> = self
            .effects
            .iter()
            .flat_map(|row| row.cues.iter().map(|cue| format!("`[{cue} …]`")))
            .chain(
                self.fragments
                    .iter()
                    .flat_map(|row| row.cues.iter().map(|cue| format!("`[{cue} …]`"))),
            )
            .collect();
        Err(format!(
            "unknown placeholder `{cue}`; I know {}",
            known.join(", ")
        ))
    }

    /// Every non-text part names a source: an unknown kind, an argument outside
    /// its schema, or a part with no basis refuses before anything renders.
    pub fn validate(&self, page: &Page) -> Result<(), String> {
        for part in &page.parts {
            match part {
                PagePart::Text(_) => {}
                PagePart::Effect { effect, basis } => {
                    self.validate_effect(effect)?;
                    if *basis == Basis::None {
                        return Err(format!(
                            "the effect `{}` has no source; a part must name its basis",
                            effect.kind
                        ));
                    }
                }
                PagePart::Fragment { fragment, basis } => {
                    if self.lookup_fragment(&fragment.kind).is_none() {
                        return Err(format!("unknown fragment kind `{}`", fragment.kind));
                    }
                    if *basis == Basis::None {
                        return Err(format!(
                            "the fragment `{}` has no source; a part must name its basis",
                            fragment.kind
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// A kind is admitted, every declared argument is present, and no argument
    /// the schema does not name is carried.
    pub fn validate_effect(&self, effect: &PageEffect) -> Result<(), String> {
        let definition = self
            .lookup(&effect.kind)
            .ok_or_else(|| format!("unknown effect kind `{}`", effect.kind))?;
        for (name, kind) in definition.args {
            let value = effect
                .args
                .0
                .iter()
                .find(|(declared, _)| declared == name)
                .map(|(_, value)| value);
            match (kind, value) {
                (_, None) => {
                    return Err(format!("`{}` needs the argument `{name}`", definition.kind));
                }
                (ArgKind::Number, Some(ArgValue::Number(_))) => {}
                (ArgKind::Choice(choices), Some(ArgValue::Word(word)))
                    if choices.contains(&word.as_str()) => {}
                (ArgKind::Choice(choices), Some(ArgValue::Word(word))) => {
                    return Err(format!(
                        "`{}` has no `{word}` for `{name}`; I know {}",
                        definition.kind,
                        choices.join(", ")
                    ));
                }
                (ArgKind::Number, Some(_)) => {
                    return Err(format!(
                        "`{}` expects `{name}` to be a number",
                        definition.kind
                    ));
                }
                (ArgKind::Choice(_), Some(_)) => {
                    return Err(format!(
                        "`{}` expects `{name}` to be a word",
                        definition.kind
                    ));
                }
                (ArgKind::Text, Some(ArgValue::Text(_))) => {}
                (ArgKind::Text, Some(_)) => {
                    return Err(format!("`{}` expects `{name}` to be text", definition.kind));
                }
            }
        }
        for (name, _) in &effect.args.0 {
            if !definition.args.iter().any(|(declared, _)| declared == name) {
                return Err(format!("`{}` has no argument `{name}`", definition.kind));
            }
        }
        Ok(())
    }

    /// The row a target spells for a kind, or a refusal naming both. A target
    /// with no row refuses before code is emitted.
    pub fn row(&self, target: &str, kind: &str) -> Result<&Row, String> {
        let definition = self
            .lookup(kind)
            .ok_or_else(|| format!("unknown effect kind `{kind}`"))?;
        definition
            .rows
            .iter()
            .find(|row| row.target == target)
            .ok_or_else(|| format!("`{kind}` has no row for target `{target}`"))
    }

    /// The helpers the target's row needs; empty for a self-contained row.
    pub fn row_helpers(&self, target: &str, effect: &PageEffect) -> Result<&'static str, String> {
        Ok(self.row(target, &effect.kind)?.helpers)
    }

    /// The state row a target spells for a state kind, or a refusal naming both.
    pub fn state_row(&self, target: &str, kind: &str) -> Result<&StateRow, String> {
        let definition = self
            .lookup(kind)
            .ok_or_else(|| format!("unknown effect kind `{kind}`"))?;
        definition
            .state_rows
            .iter()
            .find(|row| row.target == target)
            .ok_or_else(|| format!("`{kind}` has no state row for target `{target}`"))
    }

    /// Whether a kind is a state effect: the class, never the kind's name.
    /// Returns `true` when `self.lookup(kind)` is present and its class is `RenderClass::State`.
    pub fn is_state(&self, kind: &str) -> bool {
        self.lookup(kind)
            .is_some_and(|definition| definition.class == RenderClass::State)
    }

    /// The target's row with its holes filled. Validation is the parse-time
    /// duty, so a miss here is a programming error, not user input.
    pub fn render(&self, target: &str, effect: &PageEffect) -> Result<String, String> {
        self.validate_effect(effect)?;
        let definition = self
            .lookup(&effect.kind)
            .ok_or_else(|| format!("unknown effect kind `{}`", effect.kind))?;
        let row = self.row(target, &effect.kind)?;
        let mut text = row.template.to_string();
        for (name, _) in definition.args {
            let value = effect
                .args
                .0
                .iter()
                .find(|(declared, _)| declared == name)
                .map(|(_, value)| value.text())
                .ok_or_else(|| format!("`{}` needs `{name}`", definition.kind))?;
            text = text.replace(&format!("__{}__", name.to_ascii_uppercase()), &value);
        }
        Ok(text)
    }
}

/// A typed page: the parts an artifact renders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub parts: Vec<PagePart>,
}

impl Page {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            parts: vec![PagePart::Text(text.into())],
        }
    }

    pub fn single_text(&self) -> Option<String> {
        match self.parts.as_slice() {
            [PagePart::Text(text)] => Some(text.clone()),
            _ => None,
        }
    }

    pub fn has_effects(&self) -> bool {
        self.parts
            .iter()
            .any(|part| matches!(part, PagePart::Effect { .. }))
    }

    /// The environment the page needs from its caller: the union of its
    /// effects' axes in `ENV_AXES` order. A text-only page needs nothing.
    pub fn env(&self, catalog: &PageCatalog) -> Result<Env, String> {
        let mut env = Env::empty();
        for part in &self.parts {
            let PagePart::Effect { effect, .. } = part else {
                continue;
            };
            let row = catalog
                .lookup(&effect.kind)
                .ok_or_else(|| format!("unknown effect kind `{}`", effect.kind))?;
            env = env | row.env;
        }
        Ok(env)
    }

    /// The bases of the page's non-text parts, deduplicated in part order. A
    /// page with no effects or fragments is self-contained (`None`); a page
    /// whose parts share one source states it once.
    pub fn bases(&self) -> Vec<Basis> {
        let mut out: Vec<Basis> = Vec::new();
        for part in &self.parts {
            let Some(basis) = part.basis() else {
                continue;
            };
            if !out.contains(basis) {
                out.push(basis.clone());
            }
        }
        if out.is_empty() {
            vec![Basis::None]
        } else {
            out
        }
    }
}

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
    /// A declared source: a catalog row or a host declaration.
    Declared,
    /// A book row: the book's name, its page, and the listing region.
    Book {
        name: String,
        page: usize,
        region: String,
    },
    /// A library entry, named.
    Library { entry: String },
    /// An explicit target the request named.
    Explicit { target: String },
    /// One attested span.
    Attested { source: String, line: usize },
    /// A client- or server-declared external tool result. It is evidence from
    /// outside the document ledger: never `Observed`, never a ledger write.
    External { tool: String, uri: Option<String> },
    /// No source (a self-contained computation or a refusal before reading).
    None,
}

impl Basis {
    pub fn json(&self) -> Json {
        match self {
            Self::Declared => Json::object(vec![("kind", Json::string("declared"))]),
            Self::Book { name, page, region } => Json::object(vec![
                ("kind", Json::string("book")),
                ("name", Json::string(name)),
                ("page", Json::number(*page)),
                ("region", Json::string(region)),
            ]),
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
            Self::External { tool, uri } => {
                let mut pairs = vec![
                    ("kind", Json::string("external")),
                    ("tool", Json::string(tool)),
                ];
                if let Some(uri) = uri {
                    pairs.push(("uri", Json::string(uri)));
                }
                Json::object(pairs)
            }
            Self::None => Json::object(vec![("kind", Json::string("none"))]),
        }
    }
}

/// One answer row's shape: a label and its detail. A verb may add fields to its
/// own row object; the envelope requires only that the body is rows or one
/// artifact, never both.
pub fn row(label: impl Into<String>, detail: impl Into<String>) -> Json {
    Json::object(vec![
        ("label", Json::string(label)),
        ("detail", Json::string(detail)),
    ])
}

/// A typed artifact: the spec it came from and the source it rendered to.
/// The effect is never evaluated into the envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifact {
    pub spec: String,
    pub rendered: String,
    /// The deduped bases of the page's parts, in part order (A4).
    pub basis: Vec<Basis>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    Rows(Vec<Json>),
    Artifact(Artifact),
    Plan(PlanBody),
}

/// A read-only tool plan: the chosen steps, the deferred remainder, the bound,
/// and the provenance tiers the steps would produce.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanBody {
    pub steps: Vec<Json>,
    pub deferred: Vec<Json>,
    pub max_steps: usize,
    pub tiers: Vec<(String, usize)>,
}

/// The reader's envelope contract. `rheo-read` accepts `--contract-version N`
/// and refuses a mismatch; an older binary rejects the flag by name. Bump when
/// the envelope's refusal or row shape changes.
pub const ENVELOPE_CONTRACT: u32 = 1;

/// The reader's output version. A change to the reader's claims changes the
/// ledger and knowledge key, so it is one constant shared by the reader, the
/// CLI, and the service.
pub const READER_VERSION: u32 = 39;

/// The derived-knowledge sidecar's body version.
pub const KNOWLEDGE_VERSION: u32 = 1;

/// The content key of a text: one definition shared by the reader's ledger and
/// the service's session manifest. The offset/prime are the reader's historical
/// values; changing them would orphan every ledger.
pub fn document_hash(text: &str) -> u64 {
    let mut hash = 1469598103934665603u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

/// The four WordNet data files' content digest, for a cache key. A changed
/// lexicon must invalidate a ledger; the file name is part of the digest so a
/// rename is a change too.
pub fn lexicon_digest(dir: &std::path::Path) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for file in ["data.noun", "data.verb", "data.adj", "data.adv"] {
        for byte in file.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let Ok(bytes) = std::fs::read(dir.join(file)) else {
            continue;
        };
        for byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// The outer envelope keys, in writer order. A document query is the reader's
/// envelope on both surfaces, and a profile answer is this serializer; the
/// list is the parity witness, not a second shape.
pub const ENVELOPE_KEYS: [&str; 7] = [
    "status",
    "target",
    "source",
    "reason_code",
    "reason",
    "next",
    "rows",
];

/// Add the contract handshake to a `rheo-read` command. An old sibling rejects
/// the unknown flag, which `stale_reader` turns into a named refusal.
pub fn reader_contract(command: &mut std::process::Command) {
    command
        .env("RHEO_READER_MODE", "1")
        .arg("--contract-version")
        .arg(ENVELOPE_CONTRACT.to_string());
}

/// The actionable message for a reader that predates the handshake, else
/// `None`. A reader from the current build accepts the flag.
pub fn stale_reader(stderr: &str) -> Option<String> {
    (stderr.contains("--contract-version") && stderr.contains("unknown option")).then(|| {
        "the `rheo-read` binary is older than `rheo` and rejects the envelope \
         contract handshake; rebuild it with `cargo build -p rheo-read` or set RHEO_READ_BIN"
            .to_string()
    })
}

/// A refusal's concrete next step: a command or a question. The type has no
/// empty constructor, so a refusal cannot be built without one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Next(Vec<String>);

impl Next {
    /// One concrete command.
    pub fn command(step: impl Into<String>) -> Self {
        Self(vec![step.into()])
    }

    /// One concrete question.
    pub fn question(step: impl Into<String>) -> Self {
        Self(vec![step.into()])
    }

    /// Several concrete steps; empty is `None`, never an empty refusal.
    pub fn many(steps: &[&str]) -> Option<Self> {
        let steps: Vec<String> = steps
            .iter()
            .map(|step| step.trim().to_string())
            .filter(|step| !step.is_empty())
            .collect();
        (!steps.is_empty()).then_some(Self(steps))
    }

    pub fn as_slice(&self) -> &[String] {
        &self.0
    }
}

/// The one envelope. `source` is the answer's basis; `body` is either rows or
/// one artifact, never both.
#[derive(Debug, Clone, PartialEq)]
pub struct Envelope {
    /// Constructor-only: `status()` reads it, `with_status`/`refuse`/`unknown`
    /// write it. A direct flip cannot bypass the refusal's `next`.
    status: Status,
    pub target: Option<String>,
    pub source: Basis,
    pub reason_code: String,
    pub reason: String,
    pub next: Vec<String>,
    pub body: Body,
}

impl Envelope {
    pub fn rows(target: Option<String>, source: Basis, rows: Vec<Json>) -> Self {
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

    pub fn artifact(
        target: Option<String>,
        source: Basis,
        spec: String,
        rendered: String,
        basis: Vec<Basis>,
    ) -> Self {
        Self {
            status: Status::Ok,
            target,
            source,
            reason_code: "rendered".to_string(),
            reason: String::new(),
            next: Vec::new(),
            body: Body::Artifact(Artifact {
                spec,
                rendered,
                basis,
            }),
        }
    }

    pub fn refused(
        target: Option<String>,
        source: Basis,
        code: &str,
        reason: &str,
        next: Next,
    ) -> Self {
        Self {
            status: Status::Refused,
            target,
            source,
            reason_code: code.to_string(),
            reason: reason.to_string(),
            next: next.0,
            body: Body::Rows(Vec::new()),
        }
    }

    /// A read-only plan. It proposes calls; it does not execute one.
    pub fn plan(
        target: Option<String>,
        source: Basis,
        steps: Vec<Json>,
        deferred: Vec<Json>,
        max_steps: usize,
        tiers: Vec<(&str, usize)>,
    ) -> Self {
        Self {
            status: Status::Ok,
            target,
            source,
            reason_code: "planned".to_string(),
            reason: String::new(),
            next: Vec::new(),
            body: Body::Plan(PlanBody {
                steps,
                deferred,
                max_steps,
                tiers: tiers
                    .into_iter()
                    .map(|(name, count)| (name.to_string(), count))
                    .collect(),
            }),
        }
    }

    /// The envelope's verdict.
    pub fn status(&self) -> Status {
        self.status
    }

    /// Replace the verdict. The caller that changes the status is also the
    /// caller that must carry the reason and `next`; the constructor path is
    /// `refused`/`unknown`.
    pub fn with_status(mut self, status: Status) -> Self {
        self.status = status;
        self
    }

    /// Turn an existing envelope into a refusal, carrying the next step.
    pub fn refuse(&mut self, code: &str, reason: &str, next: Next) {
        self.status = Status::Refused;
        self.reason_code = code.to_string();
        self.reason = reason.to_string();
        self.next = next.0;
        self.body = Body::Rows(Vec::new());
    }

    /// Turn an existing envelope into an unknown answer, carrying the next step.
    pub fn unknown(&mut self, code: &str, reason: &str, next: Next) {
        self.status = Status::Unknown;
        self.reason_code = code.to_string();
        self.reason = reason.to_string();
        self.next = next.0;
        self.body = Body::Rows(Vec::new());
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
            Body::Rows(rows) => pairs.push(("rows", Json::array(rows.clone()))),
            Body::Artifact(artifact) => pairs.push((
                "artifact",
                Json::object(vec![
                    ("spec", Json::string(&artifact.spec)),
                    ("rendered", Json::string(&artifact.rendered)),
                    (
                        "basis",
                        Json::array(artifact.basis.iter().map(Basis::json).collect()),
                    ),
                ]),
            )),
            Body::Plan(plan) => pairs.push((
                "plan",
                Json::object(vec![
                    ("steps", Json::array(plan.steps.clone())),
                    ("deferred", Json::array(plan.deferred.clone())),
                    ("max_steps", Json::number(plan.max_steps)),
                    (
                        "tiers",
                        Json::object(
                            plan.tiers
                                .iter()
                                .map(|(name, count)| (name.as_str(), Json::number(*count)))
                                .collect(),
                        ),
                    ),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The state class is read from the table, never a kind name. A break
    /// (a `Value` comparison, or a count over the wrong table) fails here;
    /// `rheo-build` calls this as a method, so the test completes the
    /// caller/test evidence the ledger needs.
    #[test]
    fn is_state_reads_the_class_not_the_kind_name() {
        let catalog = PageCatalog::new(
            vec![
                EffectDefinition {
                    kind: "chance",
                    class: RenderClass::Value,
                    basis: Basis::Declared,
                    env: Env::empty(),
                    cues: &["roll"],
                    args: &[],
                    rows: &[Row {
                        target: "rust",
                        template: "roll()",
                        helpers: "",
                    }],
                    state_rows: &[],
                    parse: |_cue, _text| Ok(Args::default()),
                },
                EffectDefinition {
                    kind: "flag",
                    class: RenderClass::State,
                    basis: Basis::Declared,
                    env: Env::empty(),
                    cues: &["flag"],
                    args: &[],
                    rows: &[],
                    state_rows: &[StateRow {
                        target: "rust",
                        imports: &[],
                        statics: "",
                        on_submit: "",
                        on_render: "",
                        fragment: "",
                        helpers: "",
                    }],
                    parse: |_cue, _text| Ok(Args::default()),
                },
            ],
            vec![],
        )
        .expect("a value row and a state row");
        assert!(catalog.is_state("flag"));
        assert!(!catalog.is_state("chance"));
        assert!(!catalog.is_state("missing"));
    }

    #[test]
    fn a_plan_lists_steps_deferred_and_tiers() {
        let envelope = Envelope::plan(
            None,
            Basis::None,
            vec![Json::object(vec![
                ("index", Json::number(0)),
                ("tool", Json::string("alpha__webfetch")),
            ])],
            vec![Json::object(vec![
                ("index", Json::number(2)),
                ("tool", Json::string("beta__search")),
            ])],
            2,
            vec![("declared", 0), ("external", 1), ("observed", 0)],
        );
        let text = envelope.render();
        assert!(text.contains(r#""reason_code":"planned""#), "{text}");
        assert!(text.contains(r#""max_steps":2"#), "{text}");
        assert!(text.contains(r#""tool":"alpha__webfetch""#), "{text}");
        assert!(text.contains(r#""deferred":[{"index":2"#), "{text}");
        assert!(text.contains(r#""tiers":{"declared":0,"external":1,"observed":0}"#), "{text}");
        assert!(!text.contains(r#""rows""#), "{text}");
    }

    #[test]
    fn basis_has_one_json_shape_per_variant() {
        // Provenance is one type with six variants; the JSON is the surface.
        assert_eq!(
            render_json(&Basis::Declared.json()),
            r#"{"kind":"declared"}"#
        );
        assert_eq!(
            render_json(
                &Basis::Book {
                    name: "rust-book".to_string(),
                    page: 12,
                    region: "Listing 3-2".to_string(),
                }
                .json()
            ),
            r#"{"kind":"book","name":"rust-book","page":12,"region":"Listing 3-2"}"#
        );
        assert_eq!(
            render_json(
                &Basis::Library {
                    entry: "dzogchen".to_string()
                }
                .json()
            ),
            r#"{"kind":"library","entry":"dzogchen"}"#
        );
        assert_eq!(
            render_json(
                &Basis::Explicit {
                    target: "src/lib.rs".to_string()
                }
                .json()
            ),
            r#"{"kind":"explicit","target":"src/lib.rs"}"#
        );
        assert_eq!(
            render_json(
                &Basis::Attested {
                    source: "a.md".to_string(),
                    line: 7
                }
                .json()
            ),
            r#"{"kind":"attested","source":"a.md","line":7}"#
        );
        assert_eq!(render_json(&Basis::None.json()), r#"{"kind":"none"}"#);
        assert_eq!(
            render_json(
                &Basis::External {
                    tool: "webfetch".to_string(),
                    uri: Some("https://example.com/a".to_string()),
                }
                .json()
            ),
            r#"{"kind":"external","tool":"webfetch","uri":"https://example.com/a"}"#
        );
    }

    fn one_row_catalog() -> PageCatalog {
        PageCatalog::new(
            vec![EffectDefinition {
                kind: "chance",
                class: RenderClass::Value,
                basis: Basis::Declared,
                env: Env::SEED,
                cues: &["roll", "dice", "chance"],
                args: &[("dice", ArgKind::Number), ("sides", ArgKind::Number)],
                rows: &[Row {
                    target: "rust",
                    template: "roll(__DICE__, __SIDES__)",
                    helpers: "",
                }],
                state_rows: &[],
                parse: |_cue, text| {
                    let (dice, sides) = text.split_once('d').ok_or("a roll needs `NdM`")?;
                    Ok(Args::new([
                        (
                            "dice",
                            dice.parse().map_err(|_| "a roll needs `NdM`".to_string())?,
                        ),
                        (
                            "sides",
                            sides
                                .parse()
                                .map_err(|_| "a roll needs `NdM`".to_string())?,
                        ),
                    ]))
                },
            }],
            vec![],
        )
        .expect("one row")
    }

    #[test]
    fn a_placeholder_is_a_cue_and_a_row_parser() {
        let catalog = one_row_catalog();
        let PagePart::Effect { effect, .. } = catalog.part("Roll 2d6").expect("cue") else {
            panic!("a roll is an effect");
        };
        assert_eq!(effect.kind, "chance");
        assert_eq!(effect.args.number("dice"), Some(2));
        let PagePart::Effect { effect, .. } = catalog.part("dice 1d6").expect("alias") else {
            panic!("a roll is an effect");
        };
        assert_eq!(effect.args.number("sides"), Some(6));
        assert!(
            catalog
                .part("server UTC NOW")
                .expect_err("unknown cue")
                .contains("unknown placeholder `server`")
        );
    }

    #[test]
    fn a_catalog_renders_a_declared_row_and_refuses_an_unknown_one() {
        let catalog = one_row_catalog();
        let effect = PageEffect::new("chance", Args::new([("dice", 2), ("sides", 6)]));
        assert_eq!(catalog.render("rust", &effect).expect("row"), "roll(2, 6)");
        assert!(
            catalog
                .validate_effect(&PageEffect::new("clock", Args::default()))
                .expect_err("unknown kind")
                .contains("unknown effect kind")
        );
    }

    #[test]
    fn a_schema_is_exact_about_its_arguments() {
        let catalog = one_row_catalog();
        assert!(
            catalog
                .validate_effect(&PageEffect::new("chance", Args::new([("dice", 2)])))
                .expect_err("missing sides")
                .contains("needs the argument `sides`")
        );
        assert!(
            catalog
                .validate_effect(&PageEffect::new(
                    "chance",
                    Args::new([("dice", 2), ("sides", 6), ("faces", 1)]),
                ))
                .expect_err("undeclared faces")
                .contains("has no argument `faces`")
        );
    }

    fn page_with(parts: Vec<PagePart>) -> Page {
        Page { parts }
    }

    fn chance_part(basis: Basis) -> PagePart {
        PagePart::Effect {
            effect: PageEffect::new("chance", Args::new([("dice", 2), ("sides", 6)])),
            basis,
        }
    }

    #[test]
    fn a_mixed_page_names_both_bases() {
        let book = Basis::Book {
            name: "effects".to_string(),
            page: 12,
            region: "row 3".to_string(),
        };
        let page = page_with(vec![
            chance_part(Basis::Declared),
            PagePart::Text(" and ".to_string()),
            chance_part(book.clone()),
        ]);
        assert_eq!(page.bases(), vec![Basis::Declared, book]);
        // One source states one basis; text alone is self-contained.
        assert_eq!(
            page_with(vec![chance_part(Basis::Declared)]).bases(),
            vec![Basis::Declared]
        );
        assert_eq!(
            page_with(vec![PagePart::Text("hello".to_string())]).bases(),
            vec![Basis::None]
        );
    }

    #[test]
    fn a_duplicate_basis_is_deduplicated() {
        let page = page_with(vec![
            chance_part(Basis::Declared),
            chance_part(Basis::Declared),
        ]);
        assert_eq!(page.bases(), vec![Basis::Declared]);
    }

    fn fragment_catalog(basis: Basis) -> PageCatalog {
        PageCatalog::new(
            vec![],
            vec![FragmentDefinition {
                kind: "author",
                cues: &["author"],
                basis,
                resolve: |_cue, rest| Ok(rest.to_string()),
            }],
        )
        .expect("one fragment")
    }

    #[test]
    fn a_fragment_resolves_at_construction_and_names_its_source() {
        let catalog = fragment_catalog(Basis::Declared);
        let part = catalog.part("author Ada").expect("fragment");
        let PagePart::Fragment { fragment, .. } = &part else {
            panic!("an author is a fragment");
        };
        assert_eq!(fragment.kind, "author");
        assert_eq!(fragment.text, "Ada");
        let page = page_with(vec![PagePart::Text("by ".to_string()), part]);
        assert_eq!(page.bases(), vec![Basis::Declared]);
        catalog
            .validate(&page)
            .expect("a declared fragment is sourced");
    }

    #[test]
    fn a_fragment_without_a_basis_refuses() {
        // The resolver could not attribute its value; an unattributed part is
        // not a silence to render, it is a refusal.
        let catalog = fragment_catalog(Basis::None);
        let part = catalog.part("author Ada").expect("fragment");
        let error = catalog
            .validate(&page_with(vec![part]))
            .expect_err("no source")
            .to_string();
        assert!(error.contains("fragment `author` has no source"), "{error}");
    }

    #[test]
    fn an_unknown_fragment_kind_refuses_by_name() {
        let catalog = fragment_catalog(Basis::Declared);
        let page = page_with(vec![PagePart::Fragment {
            fragment: Fragment {
                kind: "ghost".to_string(),
                text: "Ada".to_string(),
            },
            basis: Basis::Declared,
        }]);
        let error = catalog
            .validate(&page)
            .expect_err("unknown kind")
            .to_string();
        assert!(error.contains("unknown fragment kind `ghost`"), "{error}");
    }

    #[test]
    fn an_effect_without_a_basis_refuses() {
        let catalog = one_row_catalog();
        let error = catalog
            .validate(&page_with(vec![chance_part(Basis::None)]))
            .expect_err("no source")
            .to_string();
        assert!(error.contains("effect `chance` has no source"), "{error}");
    }

    #[test]
    fn one_placeholder_cannot_be_both_an_effect_and_a_fragment() {
        let row = EffectDefinition {
            kind: "author",
            class: RenderClass::Value,
            basis: Basis::Declared,
            env: Env::empty(),
            cues: &["author"],
            args: &[],
            rows: &[Row {
                target: "rust",
                template: "",
                helpers: "",
            }],
            state_rows: &[],
            parse: |_cue, _text| Ok(Args::default()),
        };
        let error = PageCatalog::new(
            vec![row],
            vec![FragmentDefinition {
                kind: "author",
                cues: &["author"],
                basis: Basis::Declared,
                resolve: |_cue, rest| Ok(rest.to_string()),
            }],
        )
        .expect_err("one kind, two roles")
        .to_string();
        assert!(error.contains("both an effect and a fragment"), "{error}");
    }

    fn row_catalog(rows: &'static [Row]) -> Result<PageCatalog, String> {
        PageCatalog::new(
            vec![EffectDefinition {
                kind: "chance",
                class: RenderClass::Value,
                basis: Basis::Declared,
                env: Env::empty(),
                cues: &["roll"],
                args: &[("dice", ArgKind::Number)],
                rows,
                state_rows: &[],
                parse: |_cue, _text| Ok(Args::default()),
            }],
            vec![],
        )
    }

    #[test]
    fn a_hole_typo_refuses_at_load() {
        let error = row_catalog(&[Row {
            target: "rust",
            template: "roll(__DICE__, __SIDE__)",
            helpers: "",
        }])
        .expect_err("unknown hole")
        .to_string();
        assert!(error.contains("unknown hole `__SIDE__`"), "{error}");
    }

    #[test]
    fn a_missing_target_row_refuses_before_rendering() {
        let catalog = row_catalog(&[Row {
            target: "rust",
            template: "roll(__DICE__)",
            helpers: "",
        }])
        .expect("one row");
        let effect = PageEffect::new("chance", Args::new([("dice", 2)]));
        assert_eq!(catalog.render("rust", &effect).expect("row"), "roll(2)");
        let error = catalog
            .render("ts", &effect)
            .expect_err("no ts row")
            .to_string();
        assert!(error.contains("no row for target `ts`"), "{error}");
    }

    #[test]
    fn one_target_has_one_row_and_a_kind_has_a_row() {
        let two = row_catalog(&[
            Row {
                target: "rust",
                template: "",
                helpers: "",
            },
            Row {
                target: "rust",
                template: "",
                helpers: "",
            },
        ])
        .expect_err("two rows")
        .to_string();
        assert!(two.contains("two rows for target `rust`"), "{two}");
        let none = row_catalog(&[]).expect_err("no rows").to_string();
        assert!(none.contains("needs page rows"), "{none}");
    }

    #[test]
    fn two_rows_for_one_kind_refuse_at_load() {
        let row = EffectDefinition {
            kind: "chance",
            class: RenderClass::Value,
            basis: Basis::Declared,
            env: Env::empty(),
            cues: &["roll"],
            args: &[],
            rows: &[Row {
                target: "rust",
                template: "",
                helpers: "",
            }],
            state_rows: &[],
            parse: |_cue, _text| Ok(Args::default()),
        };
        let error = PageCatalog::new(vec![row.clone(), row], vec![])
            .expect_err("duplicate kind")
            .to_string();
        assert!(error.contains("two effect rows"), "{error}");
    }
    #[test]
    fn max_threads_is_bounded_and_at_least_one() {
        let available = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let threads = super::max_threads();
        assert!(threads >= 1 && threads <= available, "{threads}");
        // Stable within the process (the env read is cached).
        assert_eq!(threads, super::max_threads());
    }

}
