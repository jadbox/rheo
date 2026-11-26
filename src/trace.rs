//! Trace learner: fold successful action traces into a candidate law.
//!
//! A law is a command template plus observed effect templates. It is admitted
//! only when at least two distinct project names agree and it predicts a
//! held-out trace. This is not gradient training; it is schema growth.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedEffect {
    pub condition: String,
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceStep {
    pub action: String,
    pub command: String,
    pub requires: Vec<String>,
    pub effects: Vec<ObservedEffect>,
    pub span: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    pub goal: String,
    pub name: String,
    pub valid: bool,
    pub initial: Vec<String>,
    pub steps: Vec<TraceStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Law {
    pub action: String,
    pub command_template: String,
    pub requires_template: Vec<String>,
    pub effects_template: Vec<ObservedEffect>,
    pub support: usize,
    pub spans: BTreeSet<String>,
    pub instances: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearnReport {
    pub laws: Vec<Law>,
    pub heldout_ok: usize,
    pub heldout_total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceError {
    MissingGoal,
    MissingName,
    BadLine(String),
    BadEffect(String),
}

impl fmt::Display for TraceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingGoal => write!(f, "trace has no goal"),
            Self::MissingName => write!(f, "trace has no name"),
            Self::BadLine(line) => write!(f, "bad trace line: {line}"),
            Self::BadEffect(effect) => write!(f, "bad effect: {effect}"),
        }
    }
}

impl Trace {
    pub fn parse(input: &str) -> Result<Self, TraceError> {
        let mut goal = None;
        let mut name = None;
        let mut valid = false;
        let mut initial = Vec::new();
        let mut steps = Vec::new();
        for line in input.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.first().copied() {
                Some("goal") if fields.len() == 2 => goal = Some(fields[1].to_string()),
                Some("name") if fields.len() == 2 => name = Some(fields[1].to_string()),
                Some("valid") if fields.len() == 2 => valid = fields[1] == "1",
                Some("initial") if fields.len() == 2 => {
                    initial = fields[1]
                        .split(',')
                        .filter(|condition| !condition.is_empty())
                        .map(str::to_string)
                        .collect();
                }
                Some("step") if fields.len() == 6 => {
                    let requires = fields[3]
                        .split(',')
                        .filter(|condition| !condition.is_empty())
                        .map(str::to_string)
                        .collect();
                    let effects = fields[4]
                        .split('|')
                        .filter(|effect| !effect.is_empty())
                        .map(|effect| {
                            let mut parts = effect.splitn(3, ':');
                            let condition = parts.next().unwrap_or("");
                            let kind = parts.next().unwrap_or("");
                            let value = parts.next().unwrap_or("");
                            if condition.is_empty() || kind.is_empty() || value.is_empty() {
                                return Err(TraceError::BadEffect(effect.to_string()));
                            }
                            Ok(ObservedEffect {
                                condition: condition.to_string(),
                                kind: kind.to_string(),
                                value: value.to_string(),
                            })
                        })
                        .collect::<Result<Vec<_>, TraceError>>()?;
                    steps.push(TraceStep {
                        action: fields[1].to_string(),
                        command: fields[2].to_string(),
                        requires,
                        effects,
                        span: fields[5].to_string(),
                    });
                }
                _ => return Err(TraceError::BadLine(line.to_string())),
            }
        }
        Ok(Self {
            goal: goal.ok_or(TraceError::MissingGoal)?,
            name: name.ok_or(TraceError::MissingName)?,
            valid,
            initial,
            steps,
        })
    }

    pub fn render(&self) -> String {
        let mut text = format!(
            "# rheo-agent trace v1\ngoal\t{}\nname\t{}\nvalid\t{}\n",
            self.goal,
            self.name,
            if self.valid { "1" } else { "0" }
        );
        if !self.initial.is_empty() {
            text.push_str(&format!("initial\t{}\n", self.initial.join(",")));
        }
        for step in &self.steps {
            let effects = step
                .effects
                .iter()
                .map(|effect| format!("{}:{}:{}", effect.condition, effect.kind, effect.value))
                .collect::<Vec<_>>()
                .join("|");
            text.push_str(&format!(
                "step\t{}\t{}\t{}\t{}\t{}\n",
                step.action,
                step.command,
                step.requires.join(","),
                effects,
                step.span
            ));
        }
        text
    }
}

fn template(value: &str, name: &str) -> String {
    value.replace(name, "{name}")
}

fn step_law(name: &str, step: &TraceStep) -> Law {
    Law {
        action: step.action.clone(),
        command_template: template(&step.command, name),
        requires_template: step
            .requires
            .iter()
            .map(|condition| template(condition, name))
            .collect(),
        effects_template: step
            .effects
            .iter()
            .map(|effect| ObservedEffect {
                condition: template(&effect.condition, name),
                kind: effect.kind.clone(),
                value: template(&effect.value, name),
            })
            .collect(),
        support: 0,
        spans: BTreeSet::new(),
        instances: Vec::new(),
    }
}

pub fn learn(traces: &[Trace]) -> Vec<Law> {
    let mut groups: BTreeMap<String, Vec<(&str, &TraceStep)>> = BTreeMap::new();
    for trace in traces.iter().filter(|trace| trace.valid) {
        for step in &trace.steps {
            groups
                .entry(step.action.clone())
                .or_default()
                .push((&trace.name, step));
        }
    }
    let mut laws = Vec::new();
    for (action, instances) in groups {
        let names: BTreeSet<&str> = instances.iter().map(|(name, _)| *name).collect();
        if names.len() < 2 {
            continue;
        }
        let first = instances[0];
        let candidate = step_law(first.0, first.1);
        if instances
            .iter()
            .all(|(name, step)| step_law(name, step) == candidate)
        {
            let mut law = candidate;
            law.support = instances.len();
            law.spans = instances
                .iter()
                .map(|(_, step)| step.span.clone())
                .collect();
            law.instances = names.iter().map(|name| (*name).to_string()).collect();
            law.action = action;
            laws.push(law);
        }
    }
    laws
}

pub fn predict(law: &Law, name: &str) -> (String, Vec<ObservedEffect>) {
    let command = law.command_template.replace("{name}", name);
    let effects = law
        .effects_template
        .iter()
        .map(|effect| ObservedEffect {
            condition: effect.condition.replace("{name}", name),
            kind: effect.kind.clone(),
            value: effect.value.replace("{name}", name),
        })
        .collect();
    (command, effects)
}

impl Law {
    /// Render admitted law facts for a catalog. `name` fills `{name}` in the
    /// command, preconditions, and effects.
    pub fn catalog_facts(&self, name: &str) -> String {
        let span = self
            .spans
            .iter()
            .next()
            .cloned()
            .unwrap_or_else(|| "learned".to_string());
        let command = self
            .command_template
            .replace("{name}", name)
            .replace('"', "\\\"");
        let mut text = format!(
            "fact @src(\"{span}\") action({}).\nfact @src(\"{span}\") command({}, \"{command}\").\n",
            self.action, self.action
        );
        for condition in &self.requires_template {
            text.push_str(&format!(
                "fact @src(\"{span}\") requires({}, {}).\n",
                self.action,
                condition.replace("{name}", name)
            ));
        }
        for effect in &self.effects_template {
            let condition = effect.condition.replace("{name}", name);
            let value = effect.value.replace("{name}", name).replace('"', "\\\"");
            text.push_str(&format!(
                "fact @src(\"{span}\") creates({}, {}).\n",
                self.action, condition
            ));
            text.push_str(&format!(
                "fact @src(\"{span}\") observe({}, {}, \"{value}\").\n",
                condition, effect.kind
            ));
        }
        text
    }
}

pub fn learn_with_heldout(traces: &[Trace], heldout: &[Trace]) -> LearnReport {
    let laws = learn(traces);
    let mut heldout_ok = 0usize;
    let mut heldout_total = 0usize;
    for trace in heldout.iter().filter(|trace| trace.valid) {
        for step in &trace.steps {
            let Some(law) = laws.iter().find(|law| law.action == step.action) else {
                continue;
            };
            heldout_total += 1;
            let (command, effects) = predict(law, &trace.name);
            if command == step.command
                && effects == step.effects
                && law.requires_template == step.requires
            {
                heldout_ok += 1;
            }
        }
    }
    LearnReport {
        laws,
        heldout_ok,
        heldout_total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trace_round_trips_through_its_text_form() {
        let input =
            "goal\topen\nname\tagent\nvalid\t1\nstep\topen\topen file\t\tdoor:open:true\ttext:1\n";
        let trace = Trace::parse(input).expect("trace");
        let rendered = trace.render();
        let again = Trace::parse(&rendered).expect("round trip");
        assert_eq!(again.goal, trace.goal);
        assert_eq!(again.name, trace.name);
        assert_eq!(again.steps.len(), 1);
        assert!(Trace::parse("name\tx\n").is_err());
    }

    #[test]
    fn a_law_renders_its_catalog_facts() {
        let law = Law {
            action: "open".to_string(),
            command_template: "open {name}".to_string(),
            requires_template: vec!["found".to_string()],
            effects_template: Vec::new(),
            support: 1,
            spans: ["p1".to_string()].into_iter().collect(),
            instances: vec!["instance".to_string()],
        };
        let facts = law.catalog_facts("door");
        assert!(facts.contains("action(open)."), "{facts}");
        assert!(facts.contains("command(open, \"open door\")."), "{facts}");
        assert!(facts.contains("requires(open, found)."), "{facts}");
    }
}
