//! Bounded action planner and plan proof.
//!
//! A catalog is read from a `.rhl` file: actions, commands, preconditions,
//! effects, initial state, and goals. The planner searches only actions whose
//! preconditions are already met. The plan is a proof: every step names the
//! conditions it consumes and produces, and the final state contains the goal.

use crate::reason::Knowledge;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub struct ActionDef {
    pub name: String,
    pub command: String,
    pub requires: BTreeSet<String>,
    pub creates: BTreeSet<String>,
    pub deletes: BTreeSet<String>,
    /// Unit cost for the make-plan LP; zero when the catalog does not price it.
    pub cost: f64,
    /// Resource units consumed by one execution.
    pub consumes: BTreeMap<String, f64>,
    /// Resource units produced by one execution.
    pub produces: BTreeMap<String, f64>,
    /// The action is indivisible; its count is an integer variable.
    pub integer: bool,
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

#[derive(Debug, Clone, PartialEq)]
pub struct Catalog {
    pub actions: Vec<ActionDef>,
    pub initial: BTreeSet<String>,
    pub goals: BTreeMap<String, BTreeSet<String>>,
    pub observations: BTreeMap<String, Observation>,
    pub probes: BTreeMap<String, Observation>,
    /// Initial resource inventory for the make-plan LP.
    pub supplies: BTreeMap<String, f64>,
    /// Gross consumption limit per resource.
    pub capacities: BTreeMap<String, f64>,
    /// Goal -> resource -> required net production.
    pub demands: BTreeMap<String, BTreeMap<String, f64>>,
    /// State invariants: a state holding every atom of a forbidden set is
    /// unreachable. A river bank with wolf+goat and no farmer is one.
    pub forbidden: Vec<BTreeSet<String>>,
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
    InvalidNumber { atom: String, value: String },
    DuplicateCost(String),
    DuplicateResource { action: String, resource: String },
    DuplicateSupply(String),
    DuplicateCapacity(String),
    DuplicateDemand { goal: String, resource: String },
    InvalidStep { step: usize, condition: String },
    GoalNotReached,
    NonIntegerCost(String),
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
            Self::InvalidNumber { atom, value } => {
                write!(f, "`{atom}` has an invalid number `{value}`")
            }
            Self::DuplicateCost(action) => {
                write!(f, "action `{action}` declares more than one cost")
            }
            Self::DuplicateResource { action, resource } => {
                write!(f, "action `{action}` declares `{resource}` twice")
            }
            Self::DuplicateSupply(resource) => {
                write!(f, "resource `{resource}` declares more than one supply")
            }
            Self::DuplicateCapacity(resource) => {
                write!(f, "resource `{resource}` declares more than one capacity")
            }
            Self::DuplicateDemand { goal, resource } => {
                write!(f, "goal `{goal}` declares `{resource}` twice")
            }
            Self::InvalidStep { step, condition } => {
                write!(f, "step {step} is missing precondition `{condition}`")
            }
            Self::GoalNotReached => write!(f, "final state does not contain the goal"),
            Self::NonIntegerCost(action) => {
                write!(f, "action `{action}` has a non-integer cost")
            }
        }
    }
}

#[derive(Default)]
struct ActionBuilder {
    command: Option<String>,
    requires: BTreeSet<String>,
    creates: BTreeSet<String>,
    deletes: BTreeSet<String>,
    cost: Option<f64>,
    consumes: BTreeMap<String, f64>,
    produces: BTreeMap<String, f64>,
    integer: bool,
    span: Option<String>,
}

/// What an optimal plan optimises. `Cost` admits exact-integer action
/// costs only; a fractional cost refuses by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanObjective {
    Steps,
    Cost,
}

impl Catalog {
    pub fn from_knowledge(knowledge: &Knowledge) -> Result<Self, PlanError> {
        let mut actions: BTreeMap<String, ActionBuilder> = BTreeMap::new();
        let mut initial = BTreeSet::new();
        let mut goals: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut observations: BTreeMap<String, Observation> = BTreeMap::new();
        let mut probes: BTreeMap<String, Observation> = BTreeMap::new();
        let mut supplies: BTreeMap<String, f64> = BTreeMap::new();
        let mut capacities: BTreeMap<String, f64> = BTreeMap::new();
        let mut demands: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
        let mut forbidden: Vec<BTreeSet<String>> = Vec::new();
        let number = |atom: &str, value: &str| -> Result<f64, PlanError> {
            let parsed = value.parse::<f64>().map_err(|_| PlanError::InvalidNumber {
                atom: atom.to_string(),
                value: value.to_string(),
            })?;
            if !parsed.is_finite() || parsed < 0.0 {
                return Err(PlanError::InvalidNumber {
                    atom: atom.to_string(),
                    value: value.to_string(),
                });
            }
            Ok(parsed)
        };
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
                "forbidden" => {
                    forbidden.push(atom.args.iter().cloned().collect());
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
                "cost" => {
                    let value = number("cost", &atom.args[1])?;
                    let builder = actions.entry(atom.args[0].clone()).or_default();
                    if builder.cost.is_some_and(|cost| cost != value) {
                        return Err(PlanError::DuplicateCost(atom.args[0].clone()));
                    }
                    builder.cost = Some(value);
                }
                "consumes" | "produces" => {
                    let value = number(&atom.pred, &atom.args[2])?;
                    let builder = actions.entry(atom.args[0].clone()).or_default();
                    let table = if atom.pred == "consumes" {
                        &mut builder.consumes
                    } else {
                        &mut builder.produces
                    };
                    if table
                        .insert(atom.args[1].clone(), value)
                        .is_some_and(|old| old != value)
                    {
                        return Err(PlanError::DuplicateResource {
                            action: atom.args[0].clone(),
                            resource: atom.args[1].clone(),
                        });
                    }
                }
                "integer" => {
                    actions.entry(atom.args[0].clone()).or_default().integer = true;
                }
                "supply" => {
                    let value = number("supply", &atom.args[1])?;
                    if supplies
                        .insert(atom.args[0].clone(), value)
                        .is_some_and(|old| old != value)
                    {
                        return Err(PlanError::DuplicateSupply(atom.args[0].clone()));
                    }
                }
                "capacity" => {
                    let value = number("capacity", &atom.args[1])?;
                    if capacities
                        .insert(atom.args[0].clone(), value)
                        .is_some_and(|old| old != value)
                    {
                        return Err(PlanError::DuplicateCapacity(atom.args[0].clone()));
                    }
                }
                "demand" => {
                    let value = number("demand", &atom.args[2])?;
                    let goal = demands.entry(atom.args[0].clone()).or_default();
                    if goal
                        .insert(atom.args[1].clone(), value)
                        .is_some_and(|old| old != value)
                    {
                        return Err(PlanError::DuplicateDemand {
                            goal: atom.args[0].clone(),
                            resource: atom.args[1].clone(),
                        });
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
                cost: builder.cost.unwrap_or(0.0),
                consumes: builder.consumes,
                produces: builder.produces,
                integer: builder.integer,
                span,
            });
        }
        Ok(Self {
            actions: defs,
            initial,
            goals,
            observations,
            probes,
            supplies,
            capacities,
            demands,
            forbidden,
        })
    }

    pub fn plan(&self, goal: &str, max_depth: usize) -> Result<Plan, PlanError> {
        self.plan_from(goal, &self.initial, max_depth)
    }

    pub fn plan_with_objective(
        &self,
        goal: &str,
        max_depth: usize,
        objective: PlanObjective,
    ) -> Result<Plan, PlanError> {
        self.search_from(goal, &self.initial, max_depth, objective, false)?
            .into_iter()
            .next()
            .ok_or(PlanError::NoPlan)
    }

    /// Every optimal plan under the declared objective (ties are survivors,
    /// never an arbitrary first hit), shortest first in discovery order.
    pub fn optimal_plans(
        &self,
        goal: &str,
        max_depth: usize,
        objective: PlanObjective,
    ) -> Result<Vec<Plan>, PlanError> {
        self.optimal_plans_from(goal, &self.initial, max_depth, objective)
    }

    pub fn plan_from(
        &self,
        goal: &str,
        initial: &BTreeSet<String>,
        max_depth: usize,
    ) -> Result<Plan, PlanError> {
        self.search_from(
            goal,
            initial,
            max_depth,
            PlanObjective::Steps,
            false,
        )?
        .into_iter()
        .next()
        .ok_or(PlanError::NoPlan)
    }

    fn optimal_plans_from(
        &self,
        goal: &str,
        initial: &BTreeSet<String>,
        max_depth: usize,
        objective: PlanObjective,
    ) -> Result<Vec<Plan>, PlanError> {
        self.search_from(goal, initial, max_depth, objective, true)
    }

    fn search_from(
        &self,
        goal: &str,
        initial: &BTreeSet<String>,
        max_depth: usize,
        objective: PlanObjective,
        collect_all: bool,
    ) -> Result<Vec<Plan>, PlanError> {
        let target = self
            .goals
            .get(goal)
            .ok_or_else(|| PlanError::MissingGoal(goal.to_string()))?
            .clone();
        let action_cost = |action: &ActionDef| -> Result<i64, PlanError> {
            match objective {
                PlanObjective::Steps => Ok(1),
                PlanObjective::Cost => {
                    if !action.cost.is_finite()
                        || action.cost < 0.0
                        || action.cost.fract() != 0.0
                        || action.cost > i64::MAX as f64
                    {
                        return Err(PlanError::NonIntegerCost(action.name.clone()));
                    }
                    Ok(action.cost as i64)
                }
            }
        };
        for action in &self.actions {
            action_cost(action)?;
        }
        let is_forbidden = |state: &BTreeSet<String>| {
            self.forbidden
                .iter()
                .any(|pattern| pattern.is_subset(state))
        };
        struct Entry {
            cost: i64,
            steps: Vec<PlanStep>,
            state: BTreeSet<String>,
            counter: usize,
        }
        impl PartialEq for Entry {
            fn eq(&self, other: &Self) -> bool {
                self.key() == other.key()
            }
        }
        impl Eq for Entry {}
        impl PartialOrd for Entry {
            fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }
        impl Ord for Entry {
            // Reversed: BinaryHeap pops the maximum, so the least key wins.
            fn cmp(&self, other: &Self) -> std::cmp::Ordering {
                other.key().cmp(&self.key())
            }
        }
        impl Entry {
            fn key(&self) -> (i64, usize, usize) {
                (self.cost, self.steps.len(), self.counter)
            }
        }
        let mut heap = std::collections::BinaryHeap::new();
        let mut counter = 0usize;
        let mut best: BTreeMap<BTreeSet<String>, (i64, usize)> = BTreeMap::new();
        let push = |heap: &mut std::collections::BinaryHeap<Entry>,
                    counter: &mut usize,
                    cost: i64,
                    steps: Vec<PlanStep>,
                    state: BTreeSet<String>| {
            heap.push(Entry {
                cost,
                steps,
                state,
                counter: *counter,
            });
            *counter += 1;
        };
        if is_forbidden(initial) {
            return Err(PlanError::NoPlan);
        }
        best.insert(initial.clone(), (0, 0));
        push(&mut heap, &mut counter, 0, Vec::new(), initial.clone());
        let mut optimal: Option<(i64, usize)> = None;
        let mut plans: Vec<Plan> = Vec::new();
        while let Some(entry) = heap.pop() {
            let key = (entry.cost, entry.steps.len());
            if let Some((best_cost, best_steps)) = best.get(&entry.state)
                && key > (*best_cost, *best_steps)
            {
                continue;
            }
            if let Some((opt_cost, opt_steps)) = optimal
                && key != (opt_cost, opt_steps)
            {
                break;
            }
            if target.is_subset(&entry.state) {
                let plan = Plan {
                    goal: goal.to_string(),
                    steps: entry.steps.clone(),
                };
                plan.verify(initial, &target)?;
                if !collect_all {
                    return Ok(vec![plan]);
                }
                optimal = Some(key);
                plans.push(plan);
                continue;
            }
            if optimal.is_some() || entry.steps.len() >= max_depth {
                continue;
            }
            for action in &self.actions {
                if !action.requires.is_subset(&entry.state) {
                    continue;
                }
                let mut next = entry.state.clone();
                for deleted in &action.deletes {
                    next.remove(deleted);
                }
                for created in &action.creates {
                    next.insert(created.clone());
                }
                if is_forbidden(&next) {
                    continue;
                }
                let mut next_steps = entry.steps.clone();
                next_steps.push(PlanStep {
                    action: action.name.clone(),
                    command: action.command.clone(),
                    requires: action.requires.iter().cloned().collect(),
                    creates: action.creates.iter().cloned().collect(),
                    deletes: action.deletes.iter().cloned().collect(),
                    span: action.span.clone(),
                });
                let next_cost = entry.cost + action_cost(action)?;
                let next_key = (next_cost, next_steps.len());
                if let Some(known) = best.get(&next)
                    && (next_key > *known || (!collect_all && next_key >= *known))
                {
                    continue;
                }
                let slot = best.entry(next.clone()).or_insert(next_key);
                if next_key < *slot {
                    *slot = next_key;
                }
                push(&mut heap, &mut counter, next_cost, next_steps, next);
            }
        }
        if plans.is_empty() {
            Err(PlanError::NoPlan)
        } else {
            Ok(plans)
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_catalog() -> Catalog {
        Catalog {
            actions: Vec::new(),
            initial: BTreeSet::new(),
            goals: BTreeMap::new(),
            observations: BTreeMap::new(),
            probes: BTreeMap::new(),
            supplies: BTreeMap::new(),
            capacities: BTreeMap::new(),
            demands: BTreeMap::new(),
            forbidden: Vec::new(),
        }
    }

    #[test]
    fn plan_with_objective_stops_at_one_plan_for_cost() {
        let mut catalog = empty_catalog();
        catalog.goals.insert(
            "target".into(),
            ["goal".to_string()].into_iter().collect(),
        );
        catalog.actions = vec![
            action("slow", &[], &["goal"], &[], 5.0),
            action("fast", &[], &["goal"], &[], 1.0),
        ];
        let plan = catalog
            .plan_with_objective("target", 1, PlanObjective::Cost)
            .expect("plan");
        assert_eq!(plan.steps[0].action, "fast");
    }

    #[test]
    fn a_catalog_refuses_a_missing_goal_and_a_plan_renders() {
        let catalog = empty_catalog();
        assert!(catalog.plan("target", 6).is_err());
        let plan = Plan {
            goal: "target".to_string(),
            steps: vec![PlanStep {
                action: "open".to_string(),
                command: "open door".to_string(),
                requires: Vec::new(),
                creates: vec!["door_open".to_string()],
                deletes: Vec::new(),
                span: "p1".to_string(),
            }],
        };
        let text = plan.render();
        assert!(text.contains("plan: target"), "{text}");
        assert!(text.contains("open door"), "{text}");
    }

    fn action(
        name: &str,
        requires: &[&str],
        creates: &[&str],
        deletes: &[&str],
        cost: f64,
    ) -> ActionDef {
        ActionDef {
            name: name.into(),
            command: name.into(),
            requires: requires.iter().map(|s| s.to_string()).collect(),
            creates: creates.iter().map(|s| s.to_string()).collect(),
            deletes: deletes.iter().map(|s| s.to_string()).collect(),
            cost,
            consumes: BTreeMap::new(),
            produces: BTreeMap::new(),
            integer: true,
            span: "test".into(),
        }
    }

    #[test]
    fn river_crossing_repeats_actions_and_respects_invariants() {
        let mut catalog = empty_catalog();
        catalog.initial = ["f_w", "w_w", "g_w", "c_w"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        catalog.goals.insert(
            "target".into(),
            ["f_e", "w_e", "g_e", "c_e"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        );
        for (item, code) in [
            ("alone", ""),
            ("wolf", "w"),
            ("goat", "g"),
            ("cabbage", "c"),
        ] {
            let east_req: Vec<String> = if item == "alone" {
                vec!["f_w".into()]
            } else {
                vec!["f_w".into(), format!("{code}_w")]
            };
            let east_cre: Vec<String> = if item == "alone" {
                vec!["f_e".into()]
            } else {
                vec!["f_e".into(), format!("{code}_e")]
            };
            let east_del: Vec<String> = if item == "alone" {
                vec!["f_w".into()]
            } else {
                vec!["f_w".into(), format!("{code}_w")]
            };
            let west_req: Vec<String> = if item == "alone" {
                vec!["f_e".into()]
            } else {
                vec!["f_e".into(), format!("{code}_e")]
            };
            let west_cre: Vec<String> = if item == "alone" {
                vec!["f_w".into()]
            } else {
                vec!["f_w".into(), format!("{code}_w")]
            };
            let west_del: Vec<String> = if item == "alone" {
                vec!["f_e".into()]
            } else {
                vec!["f_e".into(), format!("{code}_e")]
            };
            fn to_refs(v: &[String]) -> Vec<&str> {
                v.iter().map(|s| s.as_str()).collect()
            }
            catalog.actions.push(action(
                &format!("cross_east_{item}"),
                &to_refs(&east_req),
                &to_refs(&east_cre),
                &to_refs(&east_del),
                0.0,
            ));
            catalog.actions.push(action(
                &format!("cross_west_{item}"),
                &to_refs(&west_req),
                &to_refs(&west_cre),
                &to_refs(&west_del),
                0.0,
            ));
        }
        let forbidden = |atoms: &[&str]| atoms.iter().map(|s| s.to_string()).collect();
        catalog.forbidden = vec![
            forbidden(&["w_w", "g_w", "f_e"]),
            forbidden(&["g_w", "c_w", "f_e"]),
            forbidden(&["w_e", "g_e", "f_w"]),
            forbidden(&["g_e", "c_e", "f_w"]),
        ];
        let plans = catalog
            .optimal_plans("target", 7, PlanObjective::Steps)
            .expect("river plans");
        assert!(!plans.is_empty());
        assert!(plans.iter().all(|plan| plan.steps.len() == 7), "{plans:?}");
        assert!(
            plans.iter().all(|plan| {
                plan.steps
                    .iter()
                    .filter(|step| step.action == "cross_east_goat")
                    .count()
                    >= 2
            }),
            "the goat crosses east twice: {plans:?}"
        );
    }

    #[test]
    fn bridge_and_torch_minimises_cost_not_steps() {
        let times: [(&str, f64); 4] = [("a", 1.0), ("b", 2.0), ("c", 5.0), ("d", 10.0)];
        let mut catalog = empty_catalog();
        catalog.initial = ["a_w", "b_w", "c_w", "d_w", "torch_w"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        catalog.goals.insert(
            "target".into(),
            ["a_e", "b_e", "c_e", "d_e", "torch_e"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
        );
        for (person, time) in &times {
            catalog.actions.push(action(
                &format!("cross_east_{person}"),
                &[&format!("{person}_w"), "torch_w"],
                &[&format!("{person}_e"), "torch_e"],
                &[&format!("{person}_w"), "torch_w"],
                *time,
            ));
            catalog.actions.push(action(
                &format!("cross_west_{person}"),
                &[&format!("{person}_e"), "torch_e"],
                &[&format!("{person}_w"), "torch_w"],
                &[&format!("{person}_e"), "torch_e"],
                *time,
            ));
        }
        for (i, (p1, t1)) in times.iter().enumerate() {
            for (p2, t2) in times.iter().skip(i + 1) {
                catalog.actions.push(action(
                    &format!("cross_east_{p1}_{p2}"),
                    &[&format!("{p1}_w"), &format!("{p2}_w"), "torch_w"],
                    &[&format!("{p1}_e"), &format!("{p2}_e"), "torch_e"],
                    &[&format!("{p1}_w"), &format!("{p2}_w"), "torch_w"],
                    t1.max(*t2),
                ));
            }
        }
        let cost_of = |plan: &Plan| -> i64 {
            plan.steps
                .iter()
                .map(|step| {
                    catalog
                        .actions
                        .iter()
                        .find(|a| a.name == step.action)
                        .expect("action")
                        .cost as i64
                })
                .sum()
        };
        let cheapest = catalog
            .optimal_plans("target", 6, PlanObjective::Cost)
            .expect("bridge plans");
        assert!(!cheapest.is_empty());
        assert!(
            cheapest.iter().all(|plan| cost_of(plan) == 17),
            "{cheapest:?}"
        );
        let fewest = catalog
            .optimal_plans("target", 6, PlanObjective::Steps)
            .expect("fewest-crossing plans");
        assert!(
            fewest.iter().all(|plan| plan.steps.len() == 5),
            "{fewest:?}"
        );
    }
}
