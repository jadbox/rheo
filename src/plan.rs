//! Bounded action planner and plan proof.
//!
//! A catalog is read from a `.rhl` file: actions, commands, preconditions,
//! effects, initial state, and goals. The planner searches only actions whose
//! preconditions are already met. The plan is a proof: every step names the
//! conditions it consumes and produces, and the final state contains the goal.

use crate::reason::Knowledge;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionDef {
    pub name: String,
    pub command: String,
    pub requires: BTreeSet<String>,
    pub creates: BTreeSet<String>,
    pub deletes: BTreeSet<String>,
    pub span: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStep {
    pub action: String,
    pub command: String,
    pub requires: Vec<String>,
    pub creates: Vec<String>,
    pub deletes: Vec<String>,
    pub span: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub goal: String,
    pub steps: Vec<PlanStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub kind: String,
    pub value: String,
    pub span: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub actions: Vec<ActionDef>,
    pub initial: BTreeSet<String>,
    pub goals: BTreeMap<String, BTreeSet<String>>,
    pub observations: BTreeMap<String, Observation>,
    pub probes: BTreeMap<String, Observation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    MissingGoal(String),
    NoPlan,
    ActionMissingCommand(String),
    ActionMissingSpan(String),
    DuplicateCommand(String),
    DuplicateObservation(String),
    DuplicateProbe(String),
    InvalidStep { step: usize, condition: String },
    GoalNotReached,
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingGoal(goal) => write!(f, "unknown goal `{goal}`"),
            Self::NoPlan => write!(f, "no plan within the search bound"),
            Self::ActionMissingCommand(action) => write!(f, "action `{action}` has no command"),
            Self::ActionMissingSpan(action) => write!(f, "action `{action}` has no source span"),
            Self::DuplicateCommand(action) => {
                write!(f, "action `{action}` declares more than one command")
            }
            Self::DuplicateObservation(condition) => {
                write!(
                    f,
                    "condition `{condition}` declares more than one observation"
                )
            }
            Self::DuplicateProbe(condition) => {
                write!(f, "condition `{condition}` declares more than one probe")
            }
            Self::InvalidStep { step, condition } => {
                write!(f, "step {step} is missing precondition `{condition}`")
            }
            Self::GoalNotReached => write!(f, "final state does not contain the goal"),
        }
    }
}

#[derive(Default)]
struct ActionBuilder {
    command: Option<String>,
    requires: BTreeSet<String>,
    creates: BTreeSet<String>,
    deletes: BTreeSet<String>,
    span: Option<String>,
}

impl Catalog {
    pub fn from_knowledge(knowledge: &Knowledge) -> Result<Self, PlanError> {
        let mut actions: BTreeMap<String, ActionBuilder> = BTreeMap::new();
        let mut initial = BTreeSet::new();
        let mut goals: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut observations: BTreeMap<String, Observation> = BTreeMap::new();
        let mut probes: BTreeMap<String, Observation> = BTreeMap::new();
        for (atom, support) in knowledge.complex.iter() {
            let span = support.spans.first().map(|span| span.source.to_string());
            match atom.pred.as_str() {
                "action" => {
                    let builder = actions.entry(atom.args[0].clone()).or_default();
                    builder.span = span;
                }
                "command" => {
                    let builder = actions.entry(atom.args[0].clone()).or_default();
                    if let Some(existing) = &builder.command {
                        if existing != &atom.args[1] {
                            return Err(PlanError::DuplicateCommand(atom.args[0].clone()));
                        }
                    } else {
                        builder.command = Some(atom.args[1].clone());
                    }
                }
                "requires" => {
                    actions
                        .entry(atom.args[0].clone())
                        .or_default()
                        .requires
                        .insert(atom.args[1].clone());
                }
                "creates" => {
                    actions
                        .entry(atom.args[0].clone())
                        .or_default()
                        .creates
                        .insert(atom.args[1].clone());
                }
                "deletes" => {
                    actions
                        .entry(atom.args[0].clone())
                        .or_default()
                        .deletes
                        .insert(atom.args[1].clone());
                }
                "initial" => {
                    initial.insert(atom.args[0].clone());
                }
                "goal" => {
                    goals
                        .entry(atom.args[0].clone())
                        .or_default()
                        .insert(atom.args[1].clone());
                }
                "observe" => {
                    let observation = Observation {
                        kind: atom.args[1].clone(),
                        value: atom.args[2].clone(),
                        span: span.unwrap_or_default(),
                    };
                    if let Some(existing) = observations.get(&atom.args[0]) {
                        if existing.kind != observation.kind || existing.value != observation.value
                        {
                            return Err(PlanError::DuplicateObservation(atom.args[0].clone()));
                        }
                    } else {
                        observations.insert(atom.args[0].clone(), observation);
                    }
                }
                "probe" => {
                    let probe = Observation {
                        kind: atom.args[1].clone(),
                        value: atom.args[2].clone(),
                        span: span.unwrap_or_default(),
                    };
                    if let Some(existing) = probes.get(&atom.args[0]) {
                        if existing.kind != probe.kind || existing.value != probe.value {
                            return Err(PlanError::DuplicateProbe(atom.args[0].clone()));
                        }
                    } else {
                        probes.insert(atom.args[0].clone(), probe);
                    }
                }
                _ => {}
            }
        }
        let mut defs = Vec::with_capacity(actions.len());
        for (name, builder) in actions {
            let command = builder
                .command
                .ok_or_else(|| PlanError::ActionMissingCommand(name.clone()))?;
            let span = builder
                .span
                .ok_or_else(|| PlanError::ActionMissingSpan(name.clone()))?;
            defs.push(ActionDef {
                name,
                command,
                requires: builder.requires,
                creates: builder.creates,
                deletes: builder.deletes,
                span,
            });
        }
        Ok(Self {
            actions: defs,
            initial,
            goals,
            observations,
            probes,
        })
    }

    pub fn plan(&self, goal: &str, max_depth: usize) -> Result<Plan, PlanError> {
        self.plan_from(goal, &self.initial, max_depth)
    }

    pub fn plan_from(
        &self,
        goal: &str,
        initial: &BTreeSet<String>,
        max_depth: usize,
    ) -> Result<Plan, PlanError> {
        let target = self
            .goals
            .get(goal)
            .ok_or_else(|| PlanError::MissingGoal(goal.to_string()))?;
        let mut queue = VecDeque::new();
        queue.push_back((
            initial.clone(),
            Vec::<PlanStep>::new(),
            BTreeSet::<String>::new(),
        ));
        while let Some((state, steps, used)) = queue.pop_front() {
            if target.is_subset(&state) {
                let plan = Plan {
                    goal: goal.to_string(),
                    steps,
                };
                plan.verify(initial, target)?;
                return Ok(plan);
            }
            if steps.len() >= max_depth {
                continue;
            }
            for action in &self.actions {
                if used.contains(&action.name) || !action.requires.is_subset(&state) {
                    continue;
                }
                let mut next = state.clone();
                for deleted in &action.deletes {
                    next.remove(deleted);
                }
                for created in &action.creates {
                    next.insert(created.clone());
                }
                let mut next_used = used.clone();
                next_used.insert(action.name.clone());
                let mut next_steps = steps.clone();
                next_steps.push(PlanStep {
                    action: action.name.clone(),
                    command: action.command.clone(),
                    requires: action.requires.iter().cloned().collect(),
                    creates: action.creates.iter().cloned().collect(),
                    deletes: action.deletes.iter().cloned().collect(),
                    span: action.span.clone(),
                });
                queue.push_back((next, next_steps, next_used));
            }
        }
        Err(PlanError::NoPlan)
    }
}

impl Plan {
    pub fn verify(
        &self,
        initial: &BTreeSet<String>,
        goal: &BTreeSet<String>,
    ) -> Result<(), PlanError> {
        let mut state = initial.clone();
        for (index, step) in self.steps.iter().enumerate() {
            if step.command.is_empty() {
                return Err(PlanError::ActionMissingCommand(step.action.clone()));
            }
            if step.span.is_empty() {
                return Err(PlanError::ActionMissingSpan(step.action.clone()));
            }
            for condition in &step.requires {
                if !state.contains(condition) {
                    return Err(PlanError::InvalidStep {
                        step: index + 1,
                        condition: condition.clone(),
                    });
                }
            }
            for condition in &step.deletes {
                state.remove(condition);
            }
            for condition in &step.creates {
                state.insert(condition.clone());
            }
        }
        if !goal.is_subset(&state) {
            return Err(PlanError::GoalNotReached);
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        let mut text = format!("plan: {}\n", self.goal);
        for (index, step) in self.steps.iter().enumerate() {
            text.push_str(&format!(
                "  {}. {}  [{}]\n",
                index + 1,
                step.command,
                step.span
            ));
            if !step.requires.is_empty() {
                text.push_str(&format!("     requires: {}\n", step.requires.join(", ")));
            }
            if !step.creates.is_empty() {
                text.push_str(&format!("     creates: {}\n", step.creates.join(", ")));
            }
            if !step.deletes.is_empty() {
                text.push_str(&format!("     deletes: {}\n", step.deletes.join(", ")));
            }
        }
        text
    }
}
