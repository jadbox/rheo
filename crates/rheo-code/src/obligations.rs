//! Typed obligations extracted from a feature spec and checked against a
//! declared backend capability table before generation.
//!
//! A backend may be bounded, but it must not silently drop a declared surface,
//! storage, command, route, presentation, layout, or behavior obligation. The
//! selected backend names any obligation it cannot discharge.

use crate::feature_spec::FeatureSpec;
use rheo_reason::field::{Cell, Field};
use rheo_reason::field_views::FieldProjection;
use rheo_reason::form_spec::{FormBody, FormScheme, FormSpec, FormTier};
use rheo_reason::order::{Highest, highest};
use rheo_reason::requirements::Requirements;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObligationKind {
    Surface,
    Storage,
    Interface,
    Operation,
    Acceptance,
    Presentation,
    Layout,
}

impl ObligationKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Surface => "surface",
            Self::Storage => "storage",
            Self::Interface => "interface",
            Self::Operation => "operation",
            Self::Acceptance => "acceptance",
            Self::Presentation => "presentation",
            Self::Layout => "layout",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Obligation {
    pub kind: ObligationKind,
    pub value: String,
}

impl Obligation {
    fn new(kind: ObligationKind, value: impl Into<String>) -> Self {
        Self {
            kind,
            value: value.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    SqliteKv,
    HttpRoute,
    MarksTs,
    Board,
    Counts,
    WordCount,
    TaskList,
    Neighbours,
    Retry,
    LineCount,
    Application,
}

impl Backend {
    pub fn all() -> [Self; 11] {
        [
            Self::SqliteKv,
            Self::HttpRoute,
            Self::MarksTs,
            Self::Board,
            Self::Counts,
            Self::WordCount,
            Self::TaskList,
            Self::Neighbours,
            Self::Retry,
            Self::LineCount,
            Self::Application,
        ]
    }

    /// Stable realization-form id. `Counts` and `WordCount` share the
    /// `wordcount` binary label but are distinct realization forms.
    pub fn realization_id(self) -> String {
        format!("backend:{:?}", self).to_ascii_lowercase()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SqliteKv => "sqlite_kv",
            Self::HttpRoute => "http_route",
            Self::MarksTs => "marks_ts",
            Self::Board => "board",
            Self::Counts => "wordcount",
            Self::WordCount => "wordcount",
            Self::TaskList => "tasklist",
            Self::Neighbours => "neighbours",
            Self::Retry => "retry",
            Self::LineCount => "linecount",
            Self::Application => "application",
        }
    }

    fn operations(self) -> &'static [&'static str] {
        match self {
            Self::SqliteKv => &["sqlite_kv"],
            Self::HttpRoute => &["http_route"],
            Self::MarksTs => &["typescript_marks"],
            Self::Board => &["board"],
            Self::Counts | Self::WordCount => &["word_count"],
            Self::TaskList => &["task_list"],
            Self::Neighbours => &["neighbours"],
            Self::Retry => &["retry"],
            Self::LineCount => &["line_count"],
            Self::Application => &[
                "game_loop",
                "application",
                "pickup",
                "adversary",
                "falling",
                "paddle",
                "wrap",
                "bounce",
                "path_following",
                "projectile",
                "resource_placement",
            ],
        }
    }

    /// The backend's declared capabilities as one set of typed capability
    /// atoms. These are the contact points of its capability form.
    pub fn capabilities(self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for surface in ["cli", "http", "board", "game", "application"] {
            if self.supports_surface(surface) {
                out.insert(format!("surface:{surface}"));
            }
        }
        if self.supports_storage("sqlite") {
            out.insert("storage:sqlite".to_string());
        }
        if self.supports_declared_command() {
            out.insert("interface:command".to_string());
        }
        if self.supports_http_route() {
            out.insert("interface:http-route".to_string());
        }
        for operation in self.operations() {
            out.insert(format!("operation:{operation}"));
        }
        if self.supports_presentation() {
            out.insert("presentation:any".to_string());
        }
        if self.supports_layout() {
            out.insert("layout:any".to_string());
        }
        out
    }

    /// One backend as a capability form in the shared `FormSpec` IR.
    pub fn capability_form(self) -> FormSpec {
        let mut form = FormSpec::new(
            self.realization_id(),
            FormScheme::Operation,
            FormBody::Atom {
                effect: "codegen".to_string(),
                backend: self.label().to_string(),
                params: Vec::new(),
                fields: Vec::new(),
            },
            FormTier::Builtin,
        )
        .with_scope(
            &[],
            format!(
                "a declared obligation outside backend `{}` capabilities refuses it",
                self.label()
            ),
        );
        form.effects = self.capabilities().into_iter().collect();
        form.obligations = vec!["no declared obligation is dropped".to_string()];
        form.provenance.sources = vec!["builtin:rheo-code".to_string()];
        form
    }

    pub fn all_capability_forms() -> Vec<FormSpec> {
        Self::all().into_iter().map(Self::capability_form).collect()
    }

    fn supports_surface(self, surface: &str) -> bool {
        match self {
            Self::SqliteKv
            | Self::Counts
            | Self::WordCount
            | Self::TaskList
            | Self::Neighbours
            | Self::Retry
            | Self::LineCount => surface == "cli",
            Self::HttpRoute => surface == "http",
            Self::MarksTs | Self::Board => matches!(surface, "board" | "game"),
            Self::Application => matches!(surface, "game" | "application"),
        }
    }

    fn supports_storage(self, storage: &str) -> bool {
        matches!(self, Self::SqliteKv) && storage == "sqlite"
    }

    fn supports_declared_command(self) -> bool {
        matches!(self, Self::SqliteKv)
    }

    fn supports_http_route(self) -> bool {
        matches!(self, Self::HttpRoute)
    }

    fn supports_presentation(self) -> bool {
        matches!(self, Self::Application)
    }

    fn supports_layout(self) -> bool {
        matches!(self, Self::Application)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Obligations {
    pub items: Vec<Obligation>,
}

impl Obligations {
    pub fn from_feature(feature: &FeatureSpec) -> Self {
        let mut items = Vec::new();
        let claim = feature.claim.trim();
        let lower = claim.to_ascii_lowercase();

        let surface = feature
            .surface
            .as_deref()
            .map(|surface| surface.trim().to_ascii_lowercase())
            .unwrap_or_else(|| infer_surface(feature));
        if !surface.is_empty() {
            items.push(Obligation::new(ObligationKind::Surface, surface));
        }
        if let Some(storage) = &feature.storage {
            items.push(Obligation::new(
                ObligationKind::Storage,
                storage.trim().to_ascii_lowercase(),
            ));
        }
        if crate::assemble::is_http(claim) || lower.contains("http") {
            let (method, path, _) = crate::assemble::http_route_parts(claim);
            items.push(Obligation::new(
                ObligationKind::Interface,
                format!("http {method} {path}"),
            ));
        }
        for command in &feature.commands {
            let word = command
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if !word.is_empty() {
                items.push(Obligation::new(
                    ObligationKind::Interface,
                    format!("command {word}"),
                ));
            }
        }
        for operation in operations(feature) {
            items.push(Obligation::new(ObligationKind::Operation, operation));
        }
        for row in &feature.acceptance {
            items.push(Obligation::new(ObligationKind::Acceptance, row.clone()));
        }
        if let Some(graphics) = &feature.graphics {
            items.push(Obligation::new(
                ObligationKind::Presentation,
                graphics.trim().to_string(),
            ));
        }
        if feature.level.is_some() {
            items.push(Obligation::new(
                ObligationKind::Layout,
                "explicit level".to_string(),
            ));
        }
        Self { items }
    }

    pub fn select_backend(&self, feature: &FeatureSpec) -> Result<Backend, String> {
        if let Some(storage) = &feature.storage {
            let storage = storage.trim().to_ascii_lowercase();
            if storage != "sqlite" {
                return Err(format!("unsupported storage: {storage}"));
            }
            return Ok(Backend::SqliteKv);
        }
        let claim = feature.claim.trim();
        let surface = feature
            .surface
            .as_deref()
            .map(|surface| surface.trim().to_ascii_lowercase());
        if crate::assemble::is_http(claim) || surface.as_deref() == Some("http") {
            return Ok(Backend::HttpRoute);
        }
        if crate::assemble::is_marks_ts(claim) {
            return Ok(Backend::MarksTs);
        }
        if crate::assemble::is_connect(claim) || crate::assemble::is_marks(claim) {
            return Ok(Backend::Board);
        }
        if crate::assemble::is_counting(claim) {
            return Ok(Backend::Counts);
        }
        if crate::assemble::is_task_list(claim) {
            return Ok(Backend::TaskList);
        }
        if crate::assemble::is_word_count(claim) {
            return Ok(Backend::WordCount);
        }
        if crate::assemble::is_neighbour_count(claim) {
            return Ok(Backend::Neighbours);
        }
        if crate::assemble::is_retry(claim) {
            return Ok(Backend::Retry);
        }
        if crate::assemble::plan_lines(claim).is_ok() {
            return Ok(Backend::LineCount);
        }
        if crate::sqlite_kv::matches(feature) {
            return Ok(Backend::SqliteKv);
        }
        if !feature.commands.is_empty() || surface.as_deref() == Some("cli") {
            return Err("missing storage: sqlite".to_string());
        }
        Ok(Backend::Application)
    }

    pub fn demand_form(&self) -> FormSpec {
        let effects: Vec<String> = self
            .items
            .iter()
            .filter_map(capability_atom)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let digest = rheo_reason::canonical::fnv1a64(effects.join("|").as_bytes());
        let mut form = FormSpec::new(
            format!("demand:{digest:016x}"),
            FormScheme::Operation,
            FormBody::Atom {
                effect: "demand".to_string(),
                backend: "obligation".to_string(),
                params: Vec::new(),
                fields: Vec::new(),
            },
            FormTier::Inferred,
        )
        .with_scope(
            &[],
            "an obligation outside the joined capability form refuses the backend",
        );
        form.effects = effects;
        form.obligations = vec!["carry every declared obligation".to_string()];
        form.provenance.sources = vec!["builtin:rheo-code".to_string()];
        form
    }

    /// Check the selected backend against every declared/inferred obligation,
    /// using the backend's capability form as the contact surface.
    pub fn check_backend(&self, backend: Backend) -> Result<(), String> {
        let capabilities = backend.capabilities();
        for item in &self.items {
            let Some(capability) = capability_atom(item) else {
                continue;
            };
            if capabilities.contains(&capability) {
                continue;
            }
            return Err(match item.kind {
                ObligationKind::Operation => format!(
                    "backend `{}` does not model obligation `{}`",
                    backend.label(),
                    item.value
                ),
                ObligationKind::Interface if item.value.starts_with("http ") => format!(
                    "backend `{}` cannot satisfy declared {} route",
                    backend.label(),
                    item.value
                ),
                ObligationKind::Presentation => format!(
                    "backend `{}` cannot satisfy declared presentation `{}`",
                    backend.label(),
                    item.value
                ),
                _ => format!(
                    "backend `{}` cannot satisfy declared {} `{}`",
                    backend.label(),
                    item.kind.label(),
                    item.value
                ),
            });
        }
        let demand = self.demand_form();
        if demand.effects.is_empty() {
            return Ok(());
        }
        let backend_form = backend.capability_form();
        match highest(&[demand.clone(), backend_form]) {
            Highest::Found(found) => {
                if demand
                    .effects
                    .iter()
                    .all(|effect| found.form.common_effects.contains(effect))
                {
                    Ok(())
                } else {
                    Err(format!(
                        "backend `{}` capability form does not cover every obligation",
                        backend.label()
                    ))
                }
            }
            Highest::Refused(refusal) => Err(format!(
                "backend `{}` capability order refused: {refusal:?}",
                backend.label()
            )),
            Highest::Frontier(_) => Err(format!(
                "backend `{}` capability order is a frontier",
                backend.label()
            )),
        }
    }
}

fn capability_atom(item: &Obligation) -> Option<String> {
    let value = item.value.trim().to_ascii_lowercase();
    match item.kind {
        ObligationKind::Surface => Some(format!("surface:{value}")),
        ObligationKind::Storage => Some(format!("storage:{value}")),
        ObligationKind::Interface => {
            if item.value.starts_with("http ") {
                Some("interface:http-route".to_string())
            } else if item.value.starts_with("command ") {
                Some("interface:command".to_string())
            } else {
                Some(format!("interface:{value}"))
            }
        }
        ObligationKind::Operation => Some(format!("operation:{value}")),
        ObligationKind::Acceptance => None,
        ObligationKind::Presentation => Some("presentation:any".to_string()),
        ObligationKind::Layout => Some("layout:any".to_string()),
    }
}

impl FieldProjection for Obligations {
    fn project_into(&self, field: &mut Field) {
        for (index, item) in self.items.iter().enumerate() {
            field.observe(
                Cell::new(
                    vec![
                        "obligation".to_string(),
                        index.to_string(),
                        "kind".to_string(),
                    ],
                    item.kind.label(),
                )
                .with_law("obligation:view")
                .with_contact(false),
            );
            field.observe(
                Cell::new(
                    vec![
                        "obligation".to_string(),
                        index.to_string(),
                        "value".to_string(),
                    ],
                    item.value.clone(),
                )
                .with_law("obligation:view")
                .with_contact(false),
            );
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut rows: std::collections::BTreeMap<usize, (Option<String>, Option<String>)> =
            std::collections::BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.len() != 3 || cell.path[0] != "obligation" {
                continue;
            }
            let index = cell.path[1]
                .parse::<usize>()
                .map_err(|_| format!("obligation projection: invalid index `{}`", cell.path[1]))?;
            let row = rows.entry(index).or_default();
            match cell.path[2].as_str() {
                "kind" => row.0 = Some(cell.label.clone()),
                "value" => row.1 = Some(cell.label.clone()),
                other => {
                    return Err(format!("obligation projection: unknown field `{other}`"));
                }
            }
        }
        let mut items = Vec::new();
        for index in 0..rows.len() {
            let (kind, value) = rows
                .get(&index)
                .ok_or_else(|| format!("obligation projection: gap at index {index}"))?;
            let kind = match kind.as_deref() {
                Some("surface") => ObligationKind::Surface,
                Some("storage") => ObligationKind::Storage,
                Some("interface") => ObligationKind::Interface,
                Some("operation") => ObligationKind::Operation,
                Some("acceptance") => ObligationKind::Acceptance,
                Some("presentation") => ObligationKind::Presentation,
                Some("layout") => ObligationKind::Layout,
                other => {
                    return Err(format!("obligation projection: unknown kind `{other:?}`"));
                }
            };
            items.push(Obligation {
                kind,
                value: value
                    .clone()
                    .ok_or_else(|| format!("obligation projection: index {index} missing value"))?,
            });
        }
        Ok(Self { items })
    }
}

fn infer_surface(feature: &FeatureSpec) -> String {
    let claim = feature.claim.trim();
    if crate::assemble::is_http(claim) {
        return "http".to_string();
    }
    if crate::assemble::is_marks_ts(claim)
        || crate::assemble::is_connect(claim)
        || crate::assemble::is_marks(claim)
    {
        return "board".to_string();
    }
    if feature.storage.is_some()
        || !feature.commands.is_empty()
        || crate::assemble::is_counting(claim)
        || crate::assemble::is_task_list(claim)
        || crate::assemble::is_word_count(claim)
        || crate::assemble::is_neighbour_count(claim)
        || crate::assemble::is_retry(claim)
        || crate::assemble::plan_lines(claim).is_ok()
    {
        return "cli".to_string();
    }
    "game".to_string()
}

fn push_operation(operations: &mut Vec<String>, name: &str) {
    if !operations.iter().any(|known| known == name) {
        operations.push(name.to_string());
    }
}

fn operations(feature: &FeatureSpec) -> Vec<String> {
    let claim = feature.claim.trim();
    let mut operations = Vec::new();
    if crate::sqlite_kv::matches(feature) {
        push_operation(&mut operations, "sqlite_kv");
    }
    if crate::assemble::is_http(claim) {
        push_operation(&mut operations, "http_route");
    }
    if crate::assemble::is_marks_ts(claim) {
        push_operation(&mut operations, "typescript_marks");
    } else if crate::assemble::is_connect(claim) || crate::assemble::is_marks(claim) {
        push_operation(&mut operations, "board");
    }
    if crate::assemble::is_counting(claim) || crate::assemble::is_word_count(claim) {
        push_operation(&mut operations, "word_count");
    }
    if crate::assemble::is_task_list(claim) {
        push_operation(&mut operations, "task_list");
    }
    if crate::assemble::is_neighbour_count(claim) {
        push_operation(&mut operations, "neighbours");
    }
    if crate::assemble::is_retry(claim) {
        push_operation(&mut operations, "retry");
    }
    if crate::assemble::plan_lines(claim).is_ok() {
        push_operation(&mut operations, "line_count");
    }
    let requirements = Requirements::parse(claim);
    for (flag, name) in [
        (requirements.pickup, "pickup"),
        (requirements.adversary, "adversary"),
        (requirements.falling, "falling"),
        (requirements.paddle, "paddle"),
        (requirements.wrap, "wrap"),
        (requirements.bounce, "bounce"),
        (requirements.path_following, "path_following"),
        (requirements.projectile, "projectile"),
        (requirements.resource_placement, "resource_placement"),
    ] {
        if flag {
            push_operation(&mut operations, name);
        }
    }
    if operations.is_empty() {
        push_operation(&mut operations, "application");
    }
    operations
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_spec::parse_document;

    fn feature(text: &str) -> FeatureSpec {
        parse_document("docs/features.md", text).remove(0)
    }

    #[test]
    fn obligations_are_extracted_and_matched_by_the_capability_table() {
        let http = feature(
            "Feature: a Rust HTTP server with GET /hello that returns hello\nInputs: GET /hello\nOutputs: hello\nAcceptance: the route returns hello\n",
        );
        let obligations = Obligations::from_feature(&http);
        assert!(
            obligations
                .items
                .iter()
                .any(|item| { item.kind == ObligationKind::Surface && item.value == "http" })
        );
        assert!(obligations.items.iter().any(|item| {
            item.kind == ObligationKind::Interface && item.value == "http GET /hello"
        }));
        let backend = obligations.select_backend(&http).expect("backend");
        assert_eq!(backend, Backend::HttpRoute);
        obligations.check_backend(backend).expect("http covered");
        let error = obligations
            .check_backend(Backend::Board)
            .expect_err("board cannot satisfy HTTP");
        assert!(error.contains("cannot satisfy"), "{error}");
    }

    #[test]
    fn declared_surface_storage_commands_and_presentation_gaps_are_named() {
        let cli_without_storage = feature(
            "Feature: a CLI that says hello\nInputs: stdin\nOutputs: a greeting\nAcceptance: it greets\nSurface: cli\n",
        );
        let obligations = Obligations::from_feature(&cli_without_storage);
        assert!(obligations.select_backend(&cli_without_storage).is_err());
        let board_with_graphics = feature(
            "Feature: a 3x3 tic-tac-toe with X and O\nInputs: moves\nOutputs: a result\nAcceptance: X wins\nGraphics: vector-svg\n",
        );
        let obligations = Obligations::from_feature(&board_with_graphics);
        let backend = obligations
            .select_backend(&board_with_graphics)
            .expect("board");
        let error = obligations
            .check_backend(backend)
            .expect_err("graphics dropped");
        assert!(error.contains("presentation"), "{error}");
        let board_with_storage = feature(
            "Feature: a 3x3 tic-tac-toe with X and O\nInputs: moves\nOutputs: a result\nAcceptance: X wins\nStorage: sqlite\n",
        );
        let obligations = Obligations::from_feature(&board_with_storage);
        let backend = obligations
            .select_backend(&board_with_storage)
            .expect("sqlite");
        assert_eq!(backend, Backend::SqliteKv);
        let error = obligations
            .check_backend(backend)
            .expect_err("board claim in sqlite");
        assert!(
            error.contains("cannot satisfy") || error.contains("does not model"),
            "{error}"
        );
    }

    #[test]
    fn obligations_round_trip_through_field_and_capability_forms_join_by_order() {
        use rheo_reason::field::Field;
        use rheo_reason::field_views::FieldProjection;
        let http = feature(
            "Feature: a Rust HTTP server with GET /hello that returns hello\nInputs: GET /hello\nOutputs: hello\nAcceptance: the route returns hello\n",
        );
        let obligations = Obligations::from_feature(&http);
        let mut field = Field::new();
        obligations.project_into(&mut field);
        let replayed =
            Obligations::from_field(&Field::replay(field.events())).expect("obligation replay");
        assert_eq!(replayed, obligations);
        let demand = obligations.demand_form();
        let backend = Backend::HttpRoute.capability_form();
        match highest(&[demand.clone(), backend]) {
            Highest::Found(found) => assert!(
                demand
                    .effects
                    .iter()
                    .all(|effect| found.form.common_effects.contains(effect)),
                "{found:?}"
            ),
            other => panic!("expected capability contact, got {other:?}"),
        }
        assert_eq!(Backend::all_capability_forms().len(), 11);
        assert!(obligations.check_backend(Backend::HttpRoute).is_ok());
        assert!(obligations.check_backend(Backend::Board).is_err());
    }

    #[test]
    fn game_behavior_obligations_are_typed_without_product_names() {
        let maze = feature(
            "Feature: a 20x20 frobnicator with ghosts and coins\nInputs: arrows\nOutputs: a game\nAcceptance: the game advances\n",
        );
        let obligations = Obligations::from_feature(&maze);
        for name in ["pickup", "adversary"] {
            assert!(
                obligations
                    .items
                    .iter()
                    .any(|item| { item.kind == ObligationKind::Operation && item.value == name }),
                "missing {name}: {obligations:?}"
            );
        }
        assert!(obligations.check_backend(Backend::Application).is_ok());
    }
}
