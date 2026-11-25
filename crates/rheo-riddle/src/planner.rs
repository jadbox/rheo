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
pub struct Item {
    pub id: String,
    pub text: String,
    pub family: Family,
    pub kind: String,
    pub task: String,
    pub options: Vec<String>,
    pub place: String,
    pub from: String,
    pub to: String,
    pub vehicle: String,
    pub cargo: String,
    pub goal: Option<String>,
    pub wash: Option<Wash>,
    pub answer: String,
    pub spans: Option<Spans>,
    pub liquid: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Spans {
    pub kind: (usize, usize),
    pub options: HashMap<String, (usize, usize)>,
    pub cargo: Option<(usize, usize)>,
    pub to: Option<(usize, usize)>,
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

pub struct Rendered {
    pub catalog: String,
    pub info: Info,
}

impl Item {
    pub fn from_binding(id: &str, text: &str, answer: &str, binding: &Binding) -> Self {
        let mut options = HashMap::new();
        for option in &binding.options {
            options.insert(option.value.clone(), option.span);
        }
        let spans = Spans {
            kind: binding.kind.span,
            options,
            cargo: binding.cargo.as_ref().map(|bound| bound.span),
            to: binding.to.as_ref().map(|bound| bound.span),
        };
        match binding.family {
            Family::Tool => Self {
                id: id.to_string(),
                text: text.to_string(),
                family: Family::Tool,
                kind: binding.kind.value.clone(),
                task: binding.kind.value.clone(),
                options: binding
                    .options
                    .iter()
                    .map(|option| option.value.clone())
                    .collect(),
                place: "here".to_string(),
                from: "here".to_string(),
                to: "here".to_string(),
                vehicle: "car".to_string(),
                cargo: "car".to_string(),
                goal: None,
                wash: None,
                answer: answer.to_string(),
                spans: Some(spans),
                liquid: binding.liquid.is_some(),
            },
            Family::Motion => Self {
                id: id.to_string(),
                text: text.to_string(),
                family: Family::Motion,
                kind: binding.kind.value.clone(),
                task: binding.kind.value.clone(),
                options: binding
                    .options
                    .iter()
                    .map(|option| option.value.clone())
                    .collect(),
                place: "here".to_string(),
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
                answer: answer.to_string(),
                spans: Some(spans),
                liquid: false,
            },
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

    let mut bindings: Vec<(&str, BTreeMap<&str, String>)> = Vec::new();
    let mut facts: Vec<(String, String)> = Vec::new();
    let mut info = Info {
        capability: None,
        vehicle: None,
    };
    let mut selected: Option<String> = None;
    let mut capability: Option<Capability> = None;

    match item.family {
        Family::Tool => {
            let (tool, cap) = choose_tool(item, caps, purpose)?;
            selected = Some(tool.clone());
            capability = Some(cap.clone());
            info.capability = Some(cap.clone());
            for option in &item.options {
                let mut take = BTreeMap::new();
                take.insert("agent", "me".to_string());
                take.insert("tool", option.clone());
                take.insert("place", item.place.clone());
                bindings.push(("take", take));
                let mut use_schema = BTreeMap::new();
                use_schema.insert("agent", "me".to_string());
                use_schema.insert("tool", option.clone());
                use_schema.insert("kind", item.kind.clone());
                use_schema.insert("task", item.task.clone());
                bindings.push(("use", use_schema));
                facts.push((
                    format!("at(me,{})", item.place),
                    format!("riddle:{}", item.id),
                ));
                facts.push((
                    format!("at({option},{})", item.place),
                    format!("riddle:{}", item.id),
                ));
            }
            facts.push((
                format!("affords({},{})", tool, item.kind),
                cap.sense.clone(),
            ));
        }
        Family::Motion => {
            let mut walk = BTreeMap::new();
            walk.insert("agent", "me".to_string());
            walk.insert("from", item.from.clone());
            walk.insert("to", item.to.clone());
            bindings.push(("walk", walk));
            let mut drive = BTreeMap::new();
            drive.insert("agent", "me".to_string());
            drive.insert("vehicle", item.vehicle.clone());
            drive.insert("cargo", item.cargo.clone());
            drive.insert("from", item.from.clone());
            drive.insert("to", item.to.clone());
            bindings.push(("drive", drive));
            if let Some(wash) = &item.wash {
                let mut action = BTreeMap::new();
                action.insert("agent", "me".to_string());
                action.insert("patient", wash.patient.clone());
                action.insert("place", wash.place.clone());
                bindings.push(("wash", action));
            }
            facts.push((
                format!("at(me,{})", item.from),
                format!("riddle:{}", item.id),
            ));
            facts.push((
                format!("at({},{})", item.vehicle, item.from),
                format!("riddle:{}", item.id),
            ));
            facts.push((
                format!("at({},{})", item.cargo, item.from),
                format!("riddle:{}", item.id),
            ));
            let sense = if vehicle_type {
                caps.is_a(&item.vehicle, "vehicle")
            } else {
                None
            };
            if let Some(sense) = sense {
                facts.push((format!("vehicle({})", item.vehicle), sense.clone()));
                info.vehicle = Some(sense);
            }
        }
    }

    let goal = item
        .goal
        .clone()
        .unwrap_or_else(|| format!("done__{}", item.task));

    for (schema_name, binding) in &bindings {
        let name = action_name(schema_name, binding);
        let Generated {
            requires,
            creates,
            deletes,
            source: frame_source,
        } = schema_effects(schema_name, vn)?;
        let mut source = if *schema_name == "use"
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
        } else if *schema_name == "wash" {
            caps.verb_sense("wash", "cleanse with a cleaning agent")
                .unwrap_or_else(|| "schema:wash".to_string())
        } else {
            format!("schema:{schema_name}")
        };
        let mut suffix = String::new();
        if let Some(spans) = &item.spans {
            let span = match *schema_name {
                "take" | "use" => binding
                    .get("tool")
                    .and_then(|tool| spans.options.get(tool))
                    .copied(),
                "drive" | "wash" => spans.cargo,
                _ => None,
            };
            if let Some((start, end)) = span {
                suffix = format!("#text:{start}-{end}");
            }
        }
        source = format!("{source}/riddle:{}/{name}{suffix}", item.id);
        lines.push(format!("fact @src(\"{source}\") action({name})."));
        let command = command(schema_name, binding);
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
    })
}

pub fn plan(rendered: &Rendered) -> Result<Plan, String> {
    let program = parse_program(&rendered.catalog).map_err(|error| error.to_string())?;
    let knowledge = evaluate(&program).map_err(|error| error.to_string())?;
    let catalog = Catalog::from_knowledge(&knowledge).map_err(|error| error.to_string())?;
    catalog.plan("target", 6).map_err(|error| error.to_string())
}

fn choose_tool(item: &Item, caps: &Oewn, purpose: bool) -> Result<(String, Capability), String> {
    if !purpose {
        return Err("capabilities disabled".to_string());
    }
    if item.liquid {
        let vessels: Vec<(String, Capability)> = item
            .options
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
            return Err(format!("`{}` of a liquid requires a vessel", item.kind));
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
        return Ok(vessels.into_iter().next().expect("one vessel"));
    }
    let mut best_distance: Option<u8> = None;
    let mut winners: Vec<(String, Capability)> = Vec::new();
    for option in &item.options {
        let Some(capability) = caps.best(option, &item.kind) else {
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
        return Err(format!("no OEWN purpose for `{}`", item.kind));
    }
    if winners.len() != 1 {
        return Err(format!(
            "ambiguous purpose for `{}`: {}",
            item.kind,
            winners
                .iter()
                .map(|(option, _)| option.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(winners.into_iter().next().expect("one winner"))
}

fn schema_effects(schema: &str, vn: &VerbNet) -> Result<Generated, String> {
    match schema {
        "take" => {
            vn.verify_member("get-13.5.1", "take")?;
            let effects = vn.effects(
                "get-13.5.1",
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
        "walk" => {
            vn.verify_member("run-51.3.2", "walk")?;
            let effects = vn.effects("run-51.3.2", "NP V PP.location", &[("Theme", "agent")])?;
            Ok(Generated {
                requires: effects.requires,
                creates: effects.creates,
                deletes: effects.deletes,
                source: Some("verbnet:run-51.3.2#NP_V_PP.location".to_string()),
            })
        }
        "drive" => {
            vn.verify_member("drive-11.5", "drive")?;
            let effects = vn.effects(
                "drive-11.5",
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
        "use" => Ok(Generated {
            requires: vec![
                "holding({agent},{tool})".to_string(),
                "affords({tool},{kind})".to_string(),
            ],
            creates: vec!["done({task})".to_string()],
            deletes: Vec::new(),
            source: None,
        }),
        "wash" => Ok(Generated {
            requires: vec!["at({patient},{place})".to_string()],
            creates: vec!["washed({patient})".to_string()],
            deletes: Vec::new(),
            source: None,
        }),
        other => Err(format!("unknown schema `{other}`")),
    }
}

fn command(schema: &str, binding: &BTreeMap<&str, String>) -> String {
    let value = |key: &str| binding.get(key).map(String::as_str).unwrap_or("");
    match schema {
        "take" => format!("take the {}", value("tool")),
        "use" => format!("use the {} to {}", value("tool"), value("kind")),
        "walk" => format!("walk to the {}", value("to")),
        "drive" => format!("drive the {} to the {}", value("vehicle"), value("to")),
        "wash" => format!("wash the {}", value("patient")),
        _ => schema.to_string(),
    }
}

fn action_name(schema: &str, binding: &BTreeMap<&str, String>) -> String {
    let params: &[&str] = match schema {
        "take" => &["agent", "tool", "place"],
        "use" => &["agent", "tool", "kind", "task"],
        "walk" => &["agent", "from", "to"],
        "drive" => &["agent", "vehicle", "cargo", "from", "to"],
        "wash" => &["agent", "patient", "place"],
        _ => &[],
    };
    let mut name = sanitize(schema);
    for param in params {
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

pub fn encode(atom: &str) -> String {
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
