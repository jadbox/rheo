//! The deterministic planner. It reads the request's slots (`url`, `query`)
//! against the exact catalog, proposes at most the two most important lookups,
//! and defers the rest. It never guesses a tool and never calls one.

use crate::catalog::{Capability, Catalog, Origin, ToolCall, ToolSpec};
use crate::mcp::{Importance, MAX_LOOKUPS_PER_REQUEST};

/// The most web fetches one evocation may make, independent of the two-lookup
/// budget. A plan that names more refuses before any call.
pub const MAX_WEB_FETCHES_PER_REQUEST: usize = 2;
use serde_json::{Value, json};

/// The slots a resource request supplies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slots {
    pub url: Option<String>,
    pub query: Option<String>,
}

/// One proposed call.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub call: ToolCall,
    pub importance: Importance,
}

/// The chosen lookups and the deferred remainder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Selection {
    pub steps: Vec<Step>,
    pub deferred: Vec<Step>,
}

/// A named refusal; `next` is the remedy, never a dead end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: String,
    pub next: String,
}

impl Refusal {
    fn new(code: &str, next: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            next: next.into(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.next)
    }
}

/// Build the candidate steps from the request slots. A capability with more
/// than one implementer is ambiguous, not a guess; a capability with none is
/// simply absent.
pub fn lookups(catalog: &Catalog, slots: &Slots) -> Result<Vec<Step>, Refusal> {
    let mut steps = Vec::new();
    if let Some(url) = &slots.url {
        match catalog.implementers(Capability::WebFetch).as_slice() {
            [] => {}
            [spec] => steps.push(Step {
                call: ToolCall::new(spec.name.clone(), json!({ url_field(spec): url })),
                importance: Importance::Primary,
            }),
            many => {
                return Err(Refusal::new(
                    "plan_ambiguous",
                    format!("more than one web_fetch tool is declared: {}", names(many)),
                ));
            }
        }
    }
    if let Some(query) = &slots.query {
        let searchers = search_tools(catalog);
        match searchers.as_slice() {
            [] => {}
            [spec] => steps.push(Step {
                call: ToolCall::new(spec.name.clone(), json!({ query_field(spec): query })),
                importance: Importance::Secondary,
            }),
            many => {
                return Err(Refusal::new(
                    "plan_ambiguous",
                    format!("more than one web_search tool is declared: {}", names(many)),
                ));
            }
        }
    }
    if steps.is_empty() {
        return Err(Refusal::new(
            "plan_no_lookup",
            "declare a web_fetch or web_search tool, or name a tool explicitly",
        ));
    }
    Ok(steps)
}

/// Rank the candidates and keep at most `max_steps` of the two most important.
/// The bound is the request budget, never more than two lookups.
pub fn select(mut candidates: Vec<Step>, max_steps: usize) -> Result<Selection, Refusal> {
    if max_steps == 0 {
        return Err(Refusal::new(
            "plan_max_steps",
            "raise `max_steps` above zero or send a single explicit tool call",
        ));
    }
    candidates.sort_by_key(|step| step.importance);
    let limit = max_steps.min(MAX_LOOKUPS_PER_REQUEST).min(candidates.len());
    let deferred = candidates.split_off(limit);
    Ok(Selection {
        steps: candidates,
        deferred,
    })
}

/// The whole plan: slots to candidates, candidates to the bounded selection.
pub fn plan(catalog: &Catalog, slots: &Slots, max_steps: usize) -> Result<Selection, Refusal> {
    select(lookups(catalog, slots)?, max_steps)
}

/// A tool that consumes only a search query. A native engine tool or a fetch
/// tool is not a search implementer.
fn search_tools(catalog: &Catalog) -> Vec<&ToolSpec> {
    catalog
        .specs()
        .filter(|spec| spec.origin != Origin::Native && spec.capability != Capability::WebFetch)
        .filter(|spec| {
            let Some(required) = spec.schema.get("required").and_then(Value::as_array) else {
                return false;
            };
            let required: Vec<&str> = required.iter().filter_map(Value::as_str).collect();
            !required.is_empty()
                && required.contains(&"query")
                && required.iter().all(|field| *field == "query")
                && spec
                    .schema
                    .get("properties")
                    .and_then(|properties| properties.get("query"))
                    .and_then(|query| query.get("type"))
                    .and_then(Value::as_str)
                    == Some("string")
        })
        .collect()
}

/// The declared field that carries the URL; the schema is the authority.
fn url_field(spec: &ToolSpec) -> &'static str {
    field(spec, &["url", "uri", "href"]).unwrap_or("url")
}

fn query_field(spec: &ToolSpec) -> &'static str {
    field(spec, &["query", "pattern"]).unwrap_or("query")
}

fn field(spec: &ToolSpec, aliases: &[&'static str]) -> Option<&'static str> {
    let properties = spec.schema.get("properties").and_then(Value::as_object);
    aliases.iter().copied().find(|alias| {
        properties.is_some_and(|properties| properties.contains_key(*alias))
            || spec
                .schema
                .get("required")
                .and_then(Value::as_array)
                .is_some_and(|required| required.iter().any(|field| field.as_str() == Some(*alias)))
    })
}

fn names(specs: &[&ToolSpec]) -> String {
    specs
        .iter()
        .map(|spec| spec.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// An explicit `{"tool": name, "arguments": {...}}` call.
pub fn explicit_call(text: &str) -> Option<(String, serde_json::Value)> {
    let value: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let name = value.get("tool")?.as_str()?;
    let arguments = value
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    Some((name.to_string(), arguments))
}

/// An explicit `{"lookup": {"url": ..., "query": ...}}` request.
pub fn request_slots(text: &str) -> Option<Slots> {
    let value: serde_json::Value = serde_json::from_str(text.trim()).ok()?;
    let lookup = value.get("lookup")?.as_object()?;
    Some(Slots {
        url: lookup
            .get("url")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        query: lookup
            .get("query")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
    })
}

/// The human projection of the same selection: one numbered step per lookup,
/// with its arguments, importance, capability, and executor. It drops no step
/// the envelope carries.
pub fn describe(catalog: &Catalog, slots: &Slots, max_steps: usize) -> String {
    match plan(catalog, slots, max_steps) {
        Ok(selection) => describe_selection(catalog, &selection),
        Err(refusal) => format!("refused: {refusal}"),
    }
}

pub fn describe_selection(catalog: &Catalog, selection: &Selection) -> String {
    let mut out = format!(
        "plan ({} lookup{}):",
        selection.steps.len(),
        if selection.steps.len() == 1 { "" } else { "s" }
    );
    for (index, step) in selection.steps.iter().enumerate() {
        let (capability, executor) = match catalog.get(&step.call.name) {
            Ok(spec) => (
                spec.capability.label().to_string(),
                if spec.external() { "agent" } else { "local" }.to_string(),
            ),
            Err(_) => ("other".to_string(), "unknown".to_string()),
        };
        out.push_str(&format!(
            "\n  {}. {} {}  [{}, {}, {}]",
            index + 1,
            step.call.name,
            arguments_text(&step.call.arguments),
            step.importance.label(),
            capability,
            executor
        ));
    }
    if !selection.deferred.is_empty() {
        let names = selection
            .deferred
            .iter()
            .map(|step| step.call.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("\n  deferred: {names}"));
    }
    out
}

fn arguments_text(arguments: &serde_json::Value) -> String {
    serde_json::to_string(arguments).unwrap_or_default()
}

/// The read-only plan envelope: steps, deferred, the bound, and the tiers.
/// A refusal is the same envelope, refused with its `next`.
pub fn envelope(catalog: &Catalog, slots: &Slots, max_steps: usize) -> String {
    match plan(catalog, slots, max_steps) {
        Ok(selection) => envelope_selection(catalog, &selection, max_steps),
        Err(refusal) => refusal_envelope(&refusal),
    }
}

pub fn envelope_selection(catalog: &Catalog, selection: &Selection, max_steps: usize) -> String {
    let steps: Vec<rheo_effect::Json> = selection
        .steps
        .iter()
        .enumerate()
        .map(|(index, step)| step_json(catalog, index, step))
        .collect();
    let deferred: Vec<rheo_effect::Json> = selection
        .deferred
        .iter()
        .enumerate()
        .map(|(index, step)| step_json(catalog, steps.len() + index, step))
        .collect();
    let external = selection
        .steps
        .iter()
        .filter(|step| catalog.get(&step.call.name).is_ok_and(|spec| spec.external()))
        .count();
    let declared = steps.len() - external;
    let bound = max_steps.min(MAX_LOOKUPS_PER_REQUEST);
    rheo_effect::Envelope::plan(
        None,
        rheo_effect::Basis::None,
        steps,
        deferred,
        bound,
        vec![
            ("declared", declared),
            ("external", external),
            ("observed", 0),
        ],
    )
    .render()
}

pub fn refusal_envelope(refusal: &Refusal) -> String {
    let mut envelope = rheo_effect::Envelope::rows(None, rheo_effect::Basis::None, Vec::new());
    envelope.refuse(
        &refusal.code,
        &refusal.next,
        rheo_effect::Next::command(&refusal.next),
    );
    envelope.render()
}

/// A lookup with no slot is a question, not a refusal. The envelope carries
/// the missing slot and a concrete next question.
pub fn clarify_envelope(missing: &str) -> String {
    let question = format!("Which {missing}? Name a URL, a query, or a `replace ...` request.");
    let mut envelope = rheo_effect::Envelope::rows(
        None,
        rheo_effect::Basis::None,
        vec![rheo_effect::row("clarify", missing)],
    );
    envelope.reason_code = "clarify".to_string();
    envelope.next = vec![question];
    envelope.render()
}

pub fn clarify_text(missing: &str) -> String {
    format!("clarify: which {missing}? Name a URL, a query, or a `replace ...` request.")
}

/// The one shape of a prompt the shared harness understands. `Transform` is a
/// marker only: `rheo-tool` never depends on `rheo-code`; the caller parses it.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Calls(Selection),
    Transform,
    Clarify { missing: &'static str },
    Refuse(Refusal),
}

/// Classify a prompt against the harness catalog. `None` is not a tool shape:
/// the prose/code handlers own it.
pub fn shape(text: &str) -> Option<Shape> {
    shape_with(&crate::harness::catalog().ok()?, text)
}

pub fn shape_with(catalog: &Catalog, text: &str) -> Option<Shape> {
    if let Some(slots) = request_slots(text) {
        if slots.url.is_none() && slots.query.is_none() {
            return Some(Shape::Clarify {
                missing: "url or query",
            });
        }
        return Some(match plan(catalog, &slots, MAX_LOOKUPS_PER_REQUEST) {
            Ok(selection) => Shape::Calls(selection),
            Err(refusal) => Shape::Refuse(refusal),
        });
    }
    let lower = text.trim().to_ascii_lowercase();
    (lower.starts_with("replace ") && lower.contains(" with ") && lower.contains(" in "))
        .then_some(Shape::Transform)
}

fn step_json(catalog: &Catalog, index: usize, step: &Step) -> rheo_effect::Json {
    let (origin, capability) = match catalog.get(&step.call.name) {
        Ok(spec) => (spec.origin.label(), spec.capability.label()),
        Err(_) => ("unknown", "other"),
    };
    rheo_effect::Json::object(vec![
        ("index", rheo_effect::Json::number(index)),
        ("tool", rheo_effect::Json::string(&step.call.name)),
        ("origin", rheo_effect::Json::string(origin)),
        ("capability", rheo_effect::Json::string(capability)),
        (
            "importance",
            rheo_effect::Json::string(step.importance.label()),
        ),
        ("arguments", effect_json(&step.call.arguments)),
    ])
}

fn effect_json(value: &serde_json::Value) -> rheo_effect::Json {
    use serde_json::Value;
    match value {
        Value::Null => rheo_effect::Json::Null,
        Value::Bool(value) => rheo_effect::Json::bool(*value),
        Value::Number(value) => rheo_effect::Json::number(value),
        Value::String(value) => rheo_effect::Json::string(value),
        Value::Array(values) => rheo_effect::Json::array(values.iter().map(effect_json).collect()),
        Value::Object(pairs) => rheo_effect::Json::object(
            pairs
                .iter()
                .map(|(key, value)| (key.as_str(), effect_json(value)))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn catalog() -> Catalog {
        let tools = json!([
            {"type":"function","function":{"name":"webfetch","parameters":{
                "type":"object","properties":{"url":{"type":"string"}},"required":["url"]}}},
            {"type":"function","function":{"name":"search","parameters":{
                "type":"object","properties":{"query":{"type":"string"}},"required":["query"]}}},
            {"type":"function","function":{"name":"notes","parameters":{
                "type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}}
        ]);
        Catalog::parse(Some(&tools), &[]).expect("catalog")
    }

    #[test]
    fn a_shape_is_a_call_a_transform_a_clarify_or_none() {
        let catalog = crate::harness::catalog().expect("harness");
        let calls = shape_with(
            &catalog,
            r#"{"lookup":{"url":"https://example.com/","query":"changes"}}"#,
        )
        .expect("calls");
        match calls {
            Shape::Calls(selection) => assert_eq!(selection.steps.len(), 2),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            shape_with(&catalog, "replace \"dogs\" with \"cats\" in notes.md"),
            Some(Shape::Transform)
        );
        assert_eq!(
            shape_with(&catalog, r#"{"lookup":{}}"#),
            Some(Shape::Clarify {
                missing: "url or query"
            })
        );
        assert_eq!(shape_with(&catalog, "what is a dog?"), None);
    }

    #[test]
    fn a_url_is_primary_and_a_query_is_secondary() {
        let selection = plan(
            &catalog(),
            &Slots {
                url: Some("https://example.com/".into()),
                query: Some("what changed".into()),
            },
            2,
        )
        .expect("plan");
        assert_eq!(selection.steps.len(), 2);
        assert_eq!(selection.steps[0].call.name, "webfetch");
        assert_eq!(selection.steps[0].importance, Importance::Primary);
        assert_eq!(
            selection.steps[0].call.arguments,
            json!({"url": "https://example.com/"})
        );
        assert_eq!(selection.steps[1].call.name, "search");
        assert_eq!(selection.steps[1].importance, Importance::Secondary);
    }

    #[test]
    fn the_bound_defers_the_rest_instead_of_failing() {
        let selection = select(
            vec![
                Step {
                    call: ToolCall::new("gamma", json!({})),
                    importance: Importance::Ancillary,
                },
                Step {
                    call: ToolCall::new("alpha", json!({})),
                    importance: Importance::Primary,
                },
                Step {
                    call: ToolCall::new("beta", json!({})),
                    importance: Importance::Secondary,
                },
            ],
            1,
        )
        .expect("select");
        assert_eq!(selection.steps.len(), 1);
        assert_eq!(selection.steps[0].call.name, "alpha");
        assert_eq!(selection.deferred.len(), 2);
    }

    #[test]
    fn the_budget_caps_at_two_even_when_max_steps_is_larger() {
        let selection = select(
            (0..4)
                .map(|index| Step {
                    call: ToolCall::new(format!("tool{index}"), json!({})),
                    importance: Importance::Primary,
                })
                .collect(),
            10,
        )
        .expect("select");
        assert_eq!(selection.steps.len(), MAX_LOOKUPS_PER_REQUEST);
        assert_eq!(selection.deferred.len(), 2);
    }

    #[test]
    fn no_capability_or_a_zero_bound_refuses_by_name() {
        let empty = Catalog::parse(Some(&json!([])), &[]).expect("empty");
        assert_eq!(
            plan(
                &empty,
                &Slots {
                    url: Some("https://x/".into()),
                    query: None
                },
                2
            )
            .unwrap_err()
            .code,
            "plan_no_lookup"
        );
        assert_eq!(
            plan(
                &catalog(),
                &Slots {
                    url: Some("https://x/".into()),
                    query: None
                },
                0
            )
            .unwrap_err()
            .code,
            "plan_max_steps"
        );
    }

    #[test]
    fn a_third_web_fetch_is_deferred_by_importance() {
        let selection = select(
            vec![
                Step {
                    call: ToolCall::new("webfetch", json!({"url": "https://c/"})),
                    importance: Importance::Ancillary,
                },
                Step {
                    call: ToolCall::new("webfetch", json!({"url": "https://a/"})),
                    importance: Importance::Primary,
                },
                Step {
                    call: ToolCall::new("webfetch", json!({"url": "https://b/"})),
                    importance: Importance::Secondary,
                },
            ],
            2,
        )
        .expect("select");
        assert_eq!(selection.steps.len(), 2);
        assert_eq!(selection.steps[0].call.arguments["url"], "https://a/");
        assert_eq!(selection.steps[1].call.arguments["url"], "https://b/");
        assert_eq!(selection.deferred.len(), 1);
        assert_eq!(selection.deferred[0].call.arguments["url"], "https://c/");
    }

    #[test]
    fn the_envelope_is_the_same_on_every_surface() {
        let catalog = crate::harness::catalog().expect("harness");
        let slots = Slots {
            url: Some("https://example.com/".into()),
            query: Some("changes".into()),
        };
        let text = envelope(&catalog, &slots, MAX_LOOKUPS_PER_REQUEST);
        let value: serde_json::Value = serde_json::from_str(&text).expect("envelope");
        assert_eq!(value["reason_code"], "planned");
        assert_eq!(value["plan"]["steps"][0]["tool"], "webfetch");
        assert_eq!(value["plan"]["tiers"]["external"], 2);
        let again = envelope(&catalog, &slots, MAX_LOOKUPS_PER_REQUEST);
        assert_eq!(text, again);
    }

    #[test]
    fn two_search_tools_are_ambiguous_not_a_guess() {
        let tools = json!([
            {"type":"function","function":{"name":"websearch","parameters":{
                "type":"object","properties":{"query":{"type":"string"}},"required":["query"]}}},
            {"type":"function","function":{"name":"search","parameters":{
                "type":"object","properties":{"query":{"type":"string"}},"required":["query"]}}}
        ]);
        let catalog = Catalog::parse(Some(&tools), &[]).expect("catalog");
        let refusal = plan(
            &catalog,
            &Slots {
                url: None,
                query: Some("rust".into()),
            },
            2,
        )
        .unwrap_err();
        assert_eq!(refusal.code, "plan_ambiguous");
        assert!(refusal.next.contains("websearch"), "{refusal}");
    }
}
