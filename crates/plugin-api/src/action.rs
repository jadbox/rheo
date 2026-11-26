//! Action planning: one clause authority, one claim per clause, one plan.
//!
//! The host splits a prompt into clauses and asks each registered action
//! plugin, in order, to plan one clause. A plugin never splits the prompt
//! itself and never calls another plugin.

use crate::{ActionContext, EditStep, Json, Plan, StepHost, StepKind, StepOutcome};

/// Why an action plan failed. Only a help-resolution failure may fall back to
/// the cited `--help` surface; a code-intelligence refusal is hard.
#[derive(Debug, Clone)]
pub enum PlanFailure {
    Help(String),
    Refuse(String),
}

/// One plugin's answer for one clause.
pub enum Claim {
    /// The clause belongs to another plugin.
    NotMine,
    /// The clause is planned.
    Plan(Plan),
    /// The clause needs command help the planner could not resolve.
    Help(String),
    /// The clause is this plugin's, but planning refused.
    Refuse(String),
}

/// A stateful clause planner. The host keeps one planner per plugin so state
/// such as the current directory spans clauses in prompt order.
pub trait ClausePlanner {
    fn plan(&mut self, clause: &str) -> Claim;
    /// Release any session or other resource. Called once after the plan.
    fn finish(&mut self) {}
}

/// A prompt action planner.
pub trait ActionPlugin: crate::Plugin {
    fn detects_action(&self, prompt: &str) -> bool;
    fn planner<'a>(&'a self, ctx: &'a ActionContext<'a>) -> Box<dyn ClausePlanner + 'a>;
}

/// Split a prompt into action clauses (`and then`, `and`, `;`, `then`).
///
/// `starts_clause` decides whether the text after an `and` begins a new
/// clause. Segmentation is host-neutral; boundary vocabulary comes from the
/// plugins.
pub fn split_clauses(prompt: &str, starts_clause: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let chars: Vec<(usize, char)> = prompt.char_indices().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let (byte_at, ch) = chars[i];
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if matches!(ch, '"' | '\'') {
            quote = Some(ch);
            current.push(ch);
            i += 1;
            continue;
        }
        let rest = &prompt[byte_at..];
        let sep = if rest.starts_with("; ") {
            Some(2)
        } else if rest.to_ascii_lowercase().starts_with(" and then ") {
            Some(10)
        } else if rest.to_ascii_lowercase().starts_with(", then ") {
            Some(7)
        } else if rest.to_ascii_lowercase().starts_with(" and ") && starts_clause(&rest[5..]) {
            Some(5)
        } else if rest.to_ascii_lowercase().starts_with(" then ") {
            Some(6)
        } else {
            None
        };
        if let Some(len) = sep {
            let trimmed = current.trim().to_string();
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
            current.clear();
            let target_byte = byte_at + len;
            while i < chars.len() && chars[i].0 < target_byte {
                i += 1;
            }
            continue;
        }
        current.push(ch);
        i += 1;
    }
    let trimmed = current.trim().to_string();
    if !trimmed.is_empty() {
        out.push(trimmed);
    }
    out
}

/// A step that only reports an observation. It never changes the workspace.
#[derive(Debug, Clone)]
pub struct ReportStep {
    pub title: String,
    pub lines: Vec<String>,
}

impl StepKind for ReportStep {
    fn kind(&self) -> &'static str {
        "report"
    }

    fn is_read_only(&self) -> bool {
        true
    }

    fn preview(&self) -> Vec<String> {
        let mut lines = vec![self.title.clone()];
        lines.extend(self.lines.iter().take(20).cloned());
        lines
    }

    fn json(&self) -> Json {
        Json::object(vec![
            ("kind", Json::string("report")),
            ("title", Json::string(&self.title)),
            (
                "lines",
                Json::array(self.lines.iter().map(Json::string).collect()),
            ),
        ])
    }

    fn execute(&self, _host: &mut dyn StepHost) -> Result<StepOutcome, String> {
        Ok(StepOutcome::ok())
    }
}

/// Helper for one-step plans.
pub fn one(step: impl StepKind + 'static) -> Plan {
    vec![Box::new(step)]
}

/// Convert one planned edit into a plan.
pub fn edit_plan(step: EditStep) -> Plan {
    one(step)
}

impl PlanFailure {
    pub fn message(&self) -> &str {
        match self {
            Self::Help(message) | Self::Refuse(message) => message,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clauses_split_only_at_declared_boundaries() {
        let starts = |fragment: &str| fragment.starts_with("delete");
        assert_eq!(
            split_clauses("create a file and delete it", &starts),
            vec!["create a file".to_string(), "delete it".to_string()]
        );
        assert_eq!(
            split_clauses("create a file called \"a and b\"", &starts),
            vec!["create a file called \"a and b\"".to_string()]
        );
    }

    #[test]
    fn edit_plan_wraps_one_step() {
        let step = EditStep {
            title: "edit".to_string(),
            files: Vec::new(),
            basis: None,
        };
        assert_eq!(edit_plan(step).len(), 1);
    }

    #[test]
    fn a_plan_failure_carries_its_message() {
        assert_eq!(PlanFailure::Help("help".to_string()).message(), "help");
        assert_eq!(PlanFailure::Refuse("no".to_string()).message(), "no");
    }
}
