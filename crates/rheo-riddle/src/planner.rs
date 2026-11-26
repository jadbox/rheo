//! Action schemas, catalog generation, and planner invocation.

use crate::bind::{Binding, Family};
use crate::oewn::{Capability, Oewn};
use crate::verbnet::VerbNet;
use rheo_reason::plan::{Catalog, Plan};
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone)]
pub struct Wash {
    pub patient: String,
    pub place: String,
}

#[derive(Debug, Clone)]
pub enum Scenario {
    Tool {
        kind: String,
        task: String,
        place: String,
        liquid: bool,
    },
    Motion {
        from: String,
        to: String,
        vehicle: String,
        cargo: String,
        goal: Option<String>,
        wash: Option<Wash>,
    },
}

#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,
    pub text: String,
    pub scenario: Scenario,
    pub options: Vec<String>,
    pub answer: String,
    pub spans: Option<Spans>,
    pub context: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Spans {
    pub kind: (usize, usize),
    pub options: HashMap<String, (usize, usize)>,
    pub cargo: Option<(usize, usize)>,
}

#[derive(Debug, Clone)]
pub struct Info {
    pub capability: Option<Capability>,
    pub vehicle: Option<String>,
}

#[derive(Debug, Clone)]
struct Generated {
    requires: Vec<String>,
    creates: Vec<String>,
    deletes: Vec<String>,
    source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Schema {
    Take,
    Use,
    Walk,
    Drive,
    Wash,
}

pub struct Rendered {
    pub catalog: String,
    pub info: Info,
    pub goal: String,
}

impl Item {
    pub fn from_binding(id: &str, text: &str, answer: &str, binding: &Binding) -> Self {
        let mut spans = Spans {
            kind: binding.kind.span,
            options: HashMap::new(),
            cargo: binding.cargo.as_ref().map(|bound| bound.span),
        };
        for option in &binding.options {
            spans.options.insert(option.value.clone(), option.span);
        }
        let options = binding
            .options
            .iter()
            .map(|option| option.value.clone())
            .collect();
        let scenario = match binding.family {
            Family::Tool => Scenario::Tool {
                kind: binding.kind.value.clone(),
                task: binding.kind.value.clone(),
                place: "here".to_string(),
                liquid: binding.liquid.is_some(),
            },
            Family::Motion => Scenario::Motion {
                from: binding
                    .from
                    .as_ref()
                    .map(|bound| bound.value.clone())
                    .unwrap_or_else(|| "here".to_string()),
                to: binding
                    .to
                    .as_ref()
                    .map(|bound| bound.value.clone())
                    .unwrap_or_default(),
                vehicle: binding
                    .vehicle
                    .as_ref()
                    .map(|bound| bound.value.clone())
                    .unwrap_or_default(),
                cargo: binding
                    .cargo
                    .as_ref()
                    .map(|bound| bound.value.clone())
                    .unwrap_or_default(),
                goal: binding.goal.clone(),
                wash: None,
            },
        };
        Self {
            id: id.to_string(),
            text: text.to_string(),
            scenario,
            options,
            answer: answer.to_string(),
            spans: Some(spans),
            context: binding.context.clone(),
        }
    }
}

pub fn render(
    item: &Item,
    caps: &Oewn,
    vn: &VerbNet,
    purpose: bool,
    vehicle_type: bool,
) -> Result<Rendered, String> {
    let mut lines = vec![
        format!("% riddle: {}", item.id),
        format!("% text: {}", item.text),
        String::new(),
        "sort action.".to_string(),
        "sort condition.".to_string(),
        "sort goal.".to_string(),
        "sort command.".to_string(),
        String::new(),
        "pred action(action).".to_string(),
        "pred command(action, command).".to_string(),
        "pred requires(action, condition).".to_string(),
        "pred creates(action, condition).".to_string(),
        "pred deletes(action, condition).".to_string(),
        "pred initial(condition).".to_string(),
        "pred goal(goal, condition).".to_string(),
        String::new(),
    ];

    let mut bindings: Vec<(Schema, BTreeMap<&str, String>)> = Vec::new();
    let mut facts: Vec<(String, String)> = Vec::new();
    let mut info = Info {
        capability: None,
        vehicle: None,
    };
    let mut selected: Option<String> = None;
    let mut capability: Option<Capability> = None;

    match &item.scenario {
        Scenario::Tool {
            kind,
            task,
            place,
            liquid,
        } => {
            let (tool, cap) =
                choose_tool(kind, &item.options, *liquid, &item.context, caps, purpose)?;
            selected = Some(tool.clone());
            capability = Some(cap.clone());
            info.capability = Some(cap.clone());
            for option in &item.options {
                let mut take = BTreeMap::new();
                take.insert("agent", "me".to_string());
                take.insert("tool", option.clone());
                take.insert("place", place.clone());
                bindings.push((Schema::Take, take));
                let mut use_schema = BTreeMap::new();
                use_schema.insert("agent", "me".to_string());
                use_schema.insert("tool", option.clone());
                use_schema.insert("kind", kind.clone());
                use_schema.insert("task", task.clone());
                bindings.push((Schema::Use, use_schema));
                facts.push((format!("at(me,{place})"), format!("riddle:{}", item.id)));
                facts.push((
                    format!("at({option},{place})"),
                    format!("riddle:{}", item.id),
                ));
            }
            facts.push((format!("affords({tool},{kind})"), cap.sense.clone()));
        }
        Scenario::Motion {
            from,
            to,
            vehicle,
            cargo,
            goal: _,
            wash,
        } => {
            let mut walk = BTreeMap::new();
            walk.insert("agent", "me".to_string());
            walk.insert("from", from.clone());
            walk.insert("to", to.clone());
            bindings.push((Schema::Walk, walk));
            let mut drive = BTreeMap::new();
            drive.insert("agent", "me".to_string());
            drive.insert("vehicle", vehicle.clone());
            drive.insert("cargo", cargo.clone());
            drive.insert("from", from.clone());
            drive.insert("to", to.clone());
            bindings.push((Schema::Drive, drive));
            if let Some(wash) = wash {
                let mut action = BTreeMap::new();
                action.insert("agent", "me".to_string());
                action.insert("patient", wash.patient.clone());
                action.insert("place", wash.place.clone());
                bindings.push((Schema::Wash, action));
            }
            facts.push((format!("at(me,{from})"), format!("riddle:{}", item.id)));
            facts.push((
                format!("at({vehicle},{from})"),
                format!("riddle:{}", item.id),
            ));
            facts.push((format!("at({cargo},{from})"), format!("riddle:{}", item.id)));
            let sense = if vehicle_type {
                caps.is_a(vehicle, "vehicle")
            } else {
                None
            };
            if let Some(sense) = sense {
                facts.push((format!("vehicle({vehicle})"), sense.clone()));
                info.vehicle = Some(sense);
            }
        }
    }

    let goal = match &item.scenario {
        Scenario::Tool { task, .. } => format!("done__{task}"),
        Scenario::Motion { goal, .. } => goal.clone().ok_or("motion item has no goal")?,
    };

    for (schema, binding) in &bindings {
        let name = action_name(*schema, binding);
        let Generated {
            requires,
            creates,
            deletes,
            source: frame_source,
        } = schema.effects(vn)?;
        let mut source = if *schema == Schema::Use
            && selected.as_deref() == binding.get("tool").map(String::as_str)
            && capability.is_some()
        {
            format!(
                "schema:use/{}",
                capability
                    .as_ref()
                    .map(|cap| cap.sense.as_str())
                    .unwrap_or("")
            )
        } else if let Some(source) = frame_source {
            source
        } else if *schema == Schema::Wash {
            caps.verb_sense("wash", "cleanse with a cleaning agent")
                .unwrap_or_else(|| "schema:wash".to_string())
        } else {
            format!("schema:{}", schema.name())
        };
        let mut suffix = String::new();
        if let Some(spans) = &item.spans {
            let span = match schema {
                Schema::Take | Schema::Use => binding
                    .get("tool")
                    .and_then(|tool| spans.options.get(tool))
                    .copied(),
                Schema::Drive | Schema::Wash => spans.cargo,
                _ => None,
            };
            if let Some((start, end)) = span {
                suffix = format!("#text:{start}-{end}");
            }
        }
        source = format!("{source}/riddle:{}/{name}{suffix}", item.id);
        lines.push(format!("fact @src(\"{source}\") action({name})."));
        let command = schema.command(binding);
        lines.push(format!(
            "fact @src(\"{source}\") command({name}, \"{command}\")."
        ));
        for (key, values) in [
            ("requires", &requires),
            ("creates", &creates),
            ("deletes", &deletes),
        ] {
            for template in dedupe(values) {
                let atom = encode(&substitute(template.as_str(), binding));
                lines.push(format!("fact @src(\"{source}\") {key}({name}, {atom})."));
            }
        }
        lines.push(String::new());
    }

    for (fact, source) in dedupe_facts(facts) {
        lines.push(format!(
            "fact @src(\"{source}\") initial({}).",
            encode(&fact)
        ));
    }
    lines.push(String::new());
    let mut goal_source = format!("riddle:{}", item.id);
    if let Some(spans) = &item.spans {
        let span = spans.cargo.or(Some(spans.kind));
        if let Some((start, end)) = span {
            goal_source = format!("{goal_source}#text:{start}-{end}");
        }
    }
    lines.push(format!(
        "fact @src(\"{goal_source}\") goal(target, {goal})."
    ));
    lines.push(String::new());

    Ok(Rendered {
        catalog: lines.join("\n"),
        info,
        goal,
    })
}

pub fn plan(rendered: &Rendered) -> Result<Plan, String> {
    let program = parse_program(&rendered.catalog).map_err(|error| error.to_string())?;
    let knowledge = evaluate(&program).map_err(|error| error.to_string())?;
    let catalog = Catalog::from_knowledge(&knowledge).map_err(|error| error.to_string())?;
    catalog.plan("target", 6).map_err(|error| error.to_string())
}

fn choose_tool(
    kind: &str,
    options: &[String],
    liquid: bool,
    context: &[String],
    caps: &Oewn,
    purpose: bool,
) -> Result<(String, Capability), String> {
    if !purpose {
        return Err("capabilities disabled".to_string());
    }
    if liquid {
        let vessels: Vec<(String, Capability)> = options
            .iter()
            .filter_map(|option| {
                caps.vessel(option).map(|sense| {
                    (
                        option.clone(),
                        Capability {
                            sense,
                            verb: "contain".to_string(),
                            distance: 0,
                            gloss: "vessel (holds liquids)".to_string(),
                            via: None,
                            effect: None,
                        },
                    )
                })
            })
            .collect();
        if vessels.is_empty() {
            return Err(format!("`{kind}` of a liquid requires a vessel"));
        }
        if vessels.len() != 1 {
            return Err(format!(
                "ambiguous vessel for a liquid: {}",
                vessels
                    .iter()
                    .map(|(option, _)| option.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        return vessels
            .into_iter()
            .next()
            .ok_or_else(|| "no vessel winner".to_string());
    }
    let mut best_distance: Option<u8> = None;
    let mut winners: Vec<(String, Capability)> = Vec::new();
    let context: Vec<&str> = context.iter().map(String::as_str).collect();
    for option in options {
        let Some(capability) = caps.best_with_context(option, kind, &context) else {
            continue;
        };
        match best_distance {
            None => {
                best_distance = Some(capability.distance);
                winners = vec![(option.clone(), capability)];
            }
            Some(distance) if capability.distance < distance => {
                best_distance = Some(capability.distance);
                winners = vec![(option.clone(), capability)];
            }
            Some(distance) if capability.distance == distance => {
                winners.push((option.clone(), capability));
            }
            _ => {}
        }
    }
    if winners.is_empty() {
        return Err(format!("no OEWN purpose for `{kind}`"));
    }
    if winners.len() != 1 {
        return Err(format!(
            "ambiguous purpose for `{kind}`: {}",
            winners
                .iter()
                .map(|(option, _)| option.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    winners
        .into_iter()
        .next()
        .ok_or_else(|| "no tool winner".to_string())
}

impl Schema {
    fn name(self) -> &'static str {
        match self {
            Self::Take => "take",
            Self::Use => "use",
            Self::Walk => "walk",
            Self::Drive => "drive",
            Self::Wash => "wash",
        }
    }

    fn params(self) -> &'static [&'static str] {
        match self {
            Self::Take => &["agent", "tool", "place"],
            Self::Use => &["agent", "tool", "kind", "task"],
            Self::Walk => &["agent", "from", "to"],
            Self::Drive => &["agent", "vehicle", "cargo", "from", "to"],
            Self::Wash => &["agent", "patient", "place"],
        }
    }

    fn command(self, binding: &BTreeMap<&str, String>) -> String {
        let value = |key: &str| binding.get(key).map(String::as_str).unwrap_or("");
        match self {
            Self::Take => format!("take the {}", value("tool")),
            Self::Use => format!("use the {} to {}", value("tool"), value("kind")),
            Self::Walk => format!("walk to the {}", value("to")),
            Self::Drive => format!("drive the {} to the {}", value("vehicle"), value("to")),
            Self::Wash => format!("wash the {}", value("patient")),
        }
    }

    fn effects(self, vn: &VerbNet) -> Result<Generated, String> {
        match self {
            Self::Take => {
                let effects = vn.effects(
                    "get-13.5.1",
                    "take",
                    "NP V NP",
                    &[("Agent", "agent"), ("Theme", "tool"), ("Goal", "agent")],
                )?;
                let mut requires = effects.requires;
                requires.push("at({agent},{place})".to_string());
                requires.push("at({tool},{place})".to_string());
                Ok(Generated {
                    requires,
                    creates: effects.creates,
                    deletes: effects.deletes,
                    source: Some("verbnet:get-13.5.1#NP_V_NP".to_string()),
                })
            }
            Self::Walk => {
                let effects = vn.effects(
                    "run-51.3.2",
                    "walk",
                    "NP V PP.location",
                    &[("Theme", "agent")],
                )?;
                Ok(Generated {
                    requires: effects.requires,
                    creates: effects.creates,
                    deletes: effects.deletes,
                    source: Some("verbnet:run-51.3.2#NP_V_PP.location".to_string()),
                })
            }
            Self::Drive => {
                let effects = vn.effects(
                    "drive-11.5",
                    "drive",
                    "NP V NP PP.destination",
                    &[("Agent", "agent"), ("Theme", "cargo")],
                )?;
                let mut requires = effects.requires;
                requires.push("vehicle({vehicle})".to_string());
                Ok(Generated {
                    requires,
                    creates: effects.creates,
                    deletes: effects.deletes,
                    source: Some("verbnet:drive-11.5#NP_V_NP_PP.destination".to_string()),
                })
            }
            Self::Use => Ok(Generated {
                requires: vec![
                    "holding({agent},{tool})".to_string(),
                    "affords({tool},{kind})".to_string(),
                ],
                creates: vec!["done({task})".to_string()],
                deletes: Vec::new(),
                source: None,
            }),
            Self::Wash => Ok(Generated {
                requires: vec!["at({patient},{place})".to_string()],
                creates: vec!["washed({patient})".to_string()],
                deletes: Vec::new(),
                source: None,
            }),
        }
    }
}

fn action_name(schema: Schema, binding: &BTreeMap<&str, String>) -> String {
    let mut name = sanitize(schema.name());
    for param in schema.params() {
        name.push_str("__");
        name.push_str(&sanitize(
            binding.get(param).map(String::as_str).unwrap_or(""),
        ));
    }
    name
}

fn substitute(template: &str, binding: &BTreeMap<&str, String>) -> String {
    let mut text = template.to_string();
    for (key, value) in binding {
        text = text.replace(&format!("{{{key}}}"), value);
    }
    text
}

fn encode(atom: &str) -> String {
    let atom = atom.trim();
    let Some(open) = atom.find('(') else {
        return sanitize(atom);
    };
    if !atom.ends_with(')') {
        return sanitize(atom);
    }
    let predicate = sanitize(&atom[..open]);
    let args = &atom[open + 1..atom.len() - 1];
    let parts: Vec<String> = args.split(',').map(sanitize).collect();
    std::iter::once(predicate)
        .chain(parts)
        .collect::<Vec<_>>()
        .join("__")
}

fn sanitize(value: &str) -> String {
    let mut out = String::new();
    let mut last = false;
    for character in value.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            out.push(character);
            last = false;
        } else if !last {
            out.push('_');
            last = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn dedupe(values: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    values
        .iter()
        .filter(|value| seen.insert((*value).clone()))
        .cloned()
        .collect()
}

fn dedupe_facts(facts: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut seen = std::collections::HashSet::new();
    facts
        .into_iter()
        .filter(|(fact, _)| seen.insert(fact.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool_item(kind: &str) -> Item {
        Item {
            id: "r1".to_string(),
            text: "use a broom".to_string(),
            scenario: Scenario::Tool {
                kind: kind.to_string(),
                task: "sweep".to_string(),
                place: "here".to_string(),
                liquid: false,
            },
            options: vec!["broom".to_string()],
            answer: "broom".to_string(),
            spans: None,
            context: Vec::new(),
        }
    }

    #[test]
    fn render_refuses_an_unknown_capability() {
        let result = render(
            &tool_item("rodent"),
            &Oewn::default(),
            &VerbNet::new("/nonexistent/verbnet"),
            true,
            false,
        );
        assert!(result.is_err(), "{:?}", result.map(|_| ()));
        let error = result.err().unwrap();
        assert!(
            error.contains("capability") || error.contains("rodent"),
            "{error}"
        );
    }

    #[test]
    fn plan_refuses_a_bad_catalog() {
        let rendered = Rendered {
            catalog: "this is not a program".to_string(),
            info: Info {
                capability: None,
                vehicle: None,
            },
            goal: "target".to_string(),
        };
        assert!(plan(&rendered).is_err());
    }
}
