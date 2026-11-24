//! Bash action planning with cited command help. Planning never executes.

use crate::{Host, PlanReport, PlanStep};

pub fn clean_action_prompt(prompt: &str) -> String {
    const CONTEXT: &[&str] = &[
        "in bash, ",
        "in bash ",
        "using bash, ",
        "using bash ",
        "with bash, ",
        "with bash ",
        "bash: ",
        "bash, ",
    ];
    const FRAMING: &[&str] = &[
        "please ",
        "how do i ",
        "how can i ",
        "how would i ",
        "how should i ",
        "how to ",
        "what is the command to ",
        "what's the command to ",
    ];
    let mut text = prompt.trim().to_string();
    for _ in 0..2 {
        let lower = text.to_ascii_lowercase();
        if let Some(prefix) = CONTEXT.iter().find(|prefix| lower.starts_with(**prefix)) {
            text = text[prefix.len()..].trim().to_string();
            continue;
        }
        if let Some(prefix) = FRAMING.iter().find(|prefix| lower.starts_with(**prefix)) {
            text = text[prefix.len()..].trim().to_string();
            continue;
        }
        break;
    }
    text
}

impl Host {
    pub fn plan(&self, prompt: &str) -> Result<PlanReport, String> {
        let cleaned = clean_action_prompt(prompt);
        if !plugin_bash::recognizes(&cleaned) {
            return Err("not a recognized bash action".to_string());
        }
        let steps = plugin_bash::plan(&cleaned, self.root(), &[], &|command, modifier| {
            self.help(command, modifier)
                .ok()
                .map(|report| (report.source, report.matches))
        })?;
        Ok(PlanReport {
            steps: steps
                .into_iter()
                .map(|step| PlanStep {
                    command: step.command,
                    basis: step.basis,
                })
                .collect(),
        })
    }
}
