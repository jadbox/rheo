//! Repair rule pack for the shared evidence ledger.
//!
//! The ledger records the red run, the offered candidate, the edit, the green
//! run, and the undo. The pack verifies their shape and digests. It does not
//! rerun the compiler; the digests are commitments.

use rheo_reason::canonical::{GroundAtom, fnv1a64};
use rheo_reason::complex::Tier;
use rheo_reason::evidence::{
    Ledger, Observation, RulePack, RuleVerifier, Step, Witness, observation,
};
use rheo_reason::syntax::Span;
use std::path::Path;

pub(crate) use rheo_repair::planner::digest_output;

pub(crate) fn digest_file(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(format!("{:016x}", fnv1a64(&bytes)))
}

pub(crate) fn digest_edits(source: &str, title: &str, edits: &[plugin_api::FileEdit]) -> String {
    let mut text = format!("{source}|{title}");
    for edit in edits {
        text.push('|');
        text.push_str(&edit.path.display().to_string());
        for change in &edit.edits {
            text.push_str(&format!(
                "|{}:{}:{}:{}|{}",
                change.range.start.line,
                change.range.start.character,
                change.range.end.line,
                change.range.end.character,
                change.new_text
            ));
        }
    }
    format!("{:016x}", fnv1a64(text.as_bytes()))
}

pub(crate) struct RepairFacts<'a> {
    pub repro: &'a str,
    pub session: &'a str,
    pub plan_id: &'a str,
    pub source: &'a str,
    pub action: &'a str,
    pub file: &'a Path,
    pub line: usize,
    pub red_digest: &'a str,
    pub green_digest: &'a str,
    pub edit_digest: &'a str,
    pub frozen: &'a [(std::path::PathBuf, String)],
    pub live: &'a Witness,
}

pub(crate) fn check(facts: &RepairFacts<'_>) -> Result<Ledger, String> {
    // A frozen path is a digest commitment, not a flag: re-read it before the
    // ledger is built. A changed frozen covering test refuses by name.
    for (path, digest) in facts.frozen {
        let current = digest_file(path)?;
        if current != *digest {
            return Err(format!(
                "frozen `{}` changed: {current} != {digest}",
                path.display()
            ));
        }
    }
    let ledger = build(facts);
    pack()?.verify(&ledger)?;
    Ok(ledger)
}

fn build(facts: &RepairFacts<'_>) -> Ledger {
    let live_digest = match facts.live {
        Witness::LiveTest { mutant_digest, .. } => mutant_digest.clone(),
        Witness::Unknown { .. } => facts.red_digest.to_string(),
    };
    let mut observations = vec![
        Observation {
            id: "red".to_string(),
            scheme: "process".to_string(),
            subject: facts.repro.to_string(),
            span: None,
            digest: Some(facts.red_digest.to_string()),
            tier: Tier::Observed,
            payload: Some("failed".to_string()),
        },
        Observation {
            id: "candidate".to_string(),
            scheme: "candidate".to_string(),
            subject: facts.action.to_string(),
            span: Some(Span::new(format!(
                "{}:{}",
                facts.file.display(),
                facts.line + 1
            ))),
            digest: None,
            tier: Tier::Observed,
            payload: Some(facts.source.to_string()),
        },
        Observation {
            id: "edit".to_string(),
            scheme: "edit".to_string(),
            subject: facts.file.display().to_string(),
            span: Some(Span::new(format!(
                "{}:{}",
                facts.file.display(),
                facts.line + 1
            ))),
            digest: Some(facts.edit_digest.to_string()),
            tier: Tier::Observed,
            payload: None,
        },
        Observation {
            id: "green".to_string(),
            scheme: "process".to_string(),
            subject: facts.repro.to_string(),
            span: None,
            digest: Some(facts.green_digest.to_string()),
            tier: Tier::Observed,
            payload: Some("passed".to_string()),
        },
        Observation {
            id: "live".to_string(),
            scheme: "live".to_string(),
            subject: facts.repro.to_string(),
            span: None,
            digest: Some(live_digest),
            tier: Tier::Observed,
            payload: Some(facts.live.payload()),
        },
    ];
    for (index, (path, digest)) in facts.frozen.iter().enumerate() {
        observations.push(Observation {
            id: format!("frozen-{index}"),
            scheme: "frozen".to_string(),
            subject: path.display().to_string(),
            span: None,
            digest: Some(digest.clone()),
            tier: Tier::Observed,
            payload: Some("frozen".to_string()),
        });
    }
    observations.push(Observation {
        id: "undo".to_string(),
        scheme: "undo".to_string(),
        subject: facts.plan_id.to_string(),
        span: None,
        digest: None,
        tier: Tier::Observed,
        payload: Some(facts.session.to_string()),
    });

    let red = GroundAtom::new("failed", vec![facts.repro.to_string()]);
    let candidate = GroundAtom::new("candidate", vec![facts.action.to_string()]);
    let edited = GroundAtom::new("edited", vec![facts.file.display().to_string()]);
    let green = GroundAtom::new("green", vec![facts.repro.to_string()]);
    let claim = GroundAtom::new("recoverable", vec![facts.plan_id.to_string()]);

    let mut steps = vec![
        Step {
            rule: "red_failed".to_string(),
            premises: Vec::new(),
            conclusion: red,
            observations: vec!["red".to_string()],
            payload: None,
            tier: Tier::Observed,
        },
        Step {
            rule: "candidate_offered".to_string(),
            premises: Vec::new(),
            conclusion: candidate,
            observations: vec!["candidate".to_string()],
            payload: None,
            tier: Tier::Observed,
        },
        Step {
            rule: "edit_applied".to_string(),
            premises: vec![0, 1],
            conclusion: edited,
            observations: vec!["edit".to_string()],
            payload: None,
            tier: Tier::Observed,
        },
        Step {
            rule: "green_passed".to_string(),
            premises: vec![2],
            conclusion: green,
            observations: vec!["green".to_string()],
            payload: None,
            tier: Tier::Observed,
        },
    ];
    // Only a true live test is a proof step. A false or unknown witness is
    // still an observation, so the receipt can report it; it cannot support
    // the recoverable claim.
    let proved_live = matches!(
        facts.live,
        Witness::LiveTest {
            red_before: true,
            mutant_killed: true,
            ..
        }
    );
    if proved_live {
        steps.push(Step {
            rule: "live_test".to_string(),
            premises: vec![3],
            conclusion: GroundAtom::new("lively", vec![facts.repro.to_string()]),
            observations: vec!["live".to_string()],
            payload: Some(facts.live.payload()),
            tier: Tier::Observed,
        });
    }
    let undo_premise = if proved_live { 4 } else { 3 };
    steps.push(Step {
        rule: "undo_ready".to_string(),
        premises: vec![undo_premise],
        conclusion: claim.clone(),
        observations: {
            let mut ids = vec!["undo".to_string(), "live".to_string()];
            ids.extend((0..facts.frozen.len()).map(|index| format!("frozen-{index}")));
            ids
        },
        payload: None,
        tier: Tier::Observed,
    });
    let root = steps.len() - 1;
    Ledger {
        semantics: "repair/v1".to_string(),
        claim,
        root,
        steps,
        observations,
    }
}

pub(crate) fn pack() -> Result<RulePack, String> {
    let mut pack = RulePack::new("repair/v1");
    pack.allow_scheme("process");
    pack.allow_scheme("candidate");
    pack.allow_scheme("edit");
    pack.allow_scheme("live");
    pack.allow_scheme("frozen");
    pack.allow_scheme("undo");
    pack.add(Red)?;
    pack.add(Candidate)?;
    pack.add(Edit)?;
    pack.add(Green)?;
    pack.add(Live)?;
    pack.add(Undo)?;
    Ok(pack)
}

struct Red;

impl RuleVerifier for Red {
    fn rule(&self) -> &str {
        "red_failed"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "failed" {
            return Err("red_failed needs failed(repro)".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        if observation.scheme != "process"
            || observation.payload.as_deref() != Some("failed")
            || observation.digest.as_deref().unwrap_or("").is_empty()
        {
            return Err("red_failed needs a failed process observation with a digest".to_string());
        }
        Ok(())
    }
}

struct Candidate;

impl RuleVerifier for Candidate {
    fn rule(&self) -> &str {
        "candidate_offered"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "candidate" {
            return Err("candidate_offered needs candidate(action)".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        if observation.scheme != "candidate"
            || observation.subject.is_empty()
            || observation.payload.as_deref().unwrap_or("").is_empty()
        {
            return Err("candidate needs a source and an action".to_string());
        }
        Ok(())
    }
}

struct Edit;

impl RuleVerifier for Edit {
    fn rule(&self) -> &str {
        "edit_applied"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "edited" {
            return Err("edit_applied needs edited(file)".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        if observation.digest.as_deref().unwrap_or("").is_empty() {
            return Err("edit needs a digest".to_string());
        }
        Ok(())
    }
}

struct Green;

impl RuleVerifier for Green {
    fn rule(&self) -> &str {
        "green_passed"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "green" {
            return Err("green_passed needs green(repro)".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        if observation.scheme != "process"
            || observation.payload.as_deref() != Some("passed")
            || observation.digest.as_deref().unwrap_or("").is_empty()
        {
            return Err(
                "green_passed needs a passed process observation with a digest".to_string(),
            );
        }
        Ok(())
    }
}

struct Live;

impl RuleVerifier for Live {
    fn rule(&self) -> &str {
        "live_test"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "lively" {
            return Err("live_test needs lively(repro)".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        let payload = observation.payload.as_deref().unwrap_or("");
        let red = payload.split(';').any(|part| part == "red_before=true");
        let killed = payload.split(';').any(|part| part == "mutant_killed=true");
        if observation.scheme != "live"
            || !red
            || !killed
            || observation.digest.as_deref().unwrap_or("").is_empty()
        {
            return Err(
                "live_test needs red_before=true, mutant_killed=true, and a digest".to_string(),
            );
        }
        Ok(())
    }
}

struct Undo;

impl RuleVerifier for Undo {
    fn rule(&self) -> &str {
        "undo_ready"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "recoverable" {
            return Err("undo_ready needs recoverable(plan)".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        if observation.scheme != "undo"
            || observation.subject.is_empty()
            || observation.payload.as_deref().unwrap_or("").is_empty()
        {
            return Err("undo_ready needs an undo plan and session".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(live: &Witness) -> RepairFacts<'_> {
        RepairFacts {
            repro: "cargo test",
            session: "session",
            plan_id: "plan",
            source: "compiler",
            action: "add import",
            file: Path::new("src/lib.rs"),
            line: 0,
            red_digest: "red",
            green_digest: "green",
            edit_digest: "edit",
            frozen: &[],
            live,
        }
    }

    #[test]
    fn a_live_test_is_a_proof_step() {
        let live = Witness::LiveTest {
            red_before: true,
            red_digest: "red".to_string(),
            mutant_killed: true,
            mutant_digest: "mutant".to_string(),
        };
        let ledger = check(&facts(&live)).expect("live ledger");
        assert!(ledger.steps.iter().any(|step| step.rule == "live_test"));
        assert_eq!(
            ledger.steps.last().map(|step| step.rule.as_str()),
            Some("undo_ready")
        );
    }

    #[test]
    fn a_weak_live_test_is_recorded_but_not_proved() {
        let live = Witness::LiveTest {
            red_before: true,
            red_digest: "red".to_string(),
            mutant_killed: false,
            mutant_digest: "mutant".to_string(),
        };
        let ledger = check(&facts(&live)).expect("weak ledger still verifies");
        assert!(!ledger.steps.iter().any(|step| step.rule == "live_test"));
        assert_eq!(
            ledger
                .observations
                .iter()
                .find(|observation| observation.id == "live")
                .and_then(|observation| observation.payload.as_deref()),
            Some("red_before=true;mutant_killed=false")
        );
    }

    #[test]
    fn a_frozen_covering_test_is_a_digest_commitment() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-repair-ledger-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tests")).expect("tests");
        let covering = dir.join("tests/sums.rs");
        std::fs::write(&covering, "#[test]\nfn total_sums() {}\n").expect("covering");
        let digest = digest_file(&covering).expect("digest");
        let live = Witness::LiveTest {
            red_before: true,
            red_digest: "red".to_string(),
            mutant_killed: true,
            mutant_digest: "mutant".to_string(),
        };
        let frozen = vec![(covering.clone(), digest.clone())];
        let facts = RepairFacts {
            repro: "cargo test -p six-step-red",
            session: "six-step",
            plan_id: "plan-six-step",
            source: "red total returns 7",
            action: "fold total to the sum",
            file: Path::new("src/lib.rs"),
            line: 0,
            red_digest: "red",
            green_digest: "green",
            edit_digest: "edit",
            frozen: &frozen,
            live: &live,
        };
        let ledger = check(&facts).expect("frozen ledger");
        let observation = ledger
            .observations
            .iter()
            .find(|observation| observation.id == "frozen-0")
            .expect("frozen observation");
        assert_eq!(observation.subject, covering.display().to_string());
        assert_eq!(observation.digest.as_deref(), Some(digest.as_str()));
        // The frozen covering test is edited: the receipt refuses by name.
        std::fs::write(&covering, "#[test]\nfn changed() {}\n").expect("tampered");
        let error = check(&facts).expect_err("a changed frozen test refuses");
        assert!(error.contains("frozen"), "{error}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_tampered_live_observation_fails() {
        let live = Witness::LiveTest {
            red_before: true,
            red_digest: "red".to_string(),
            mutant_killed: true,
            mutant_digest: "mutant".to_string(),
        };
        let mut ledger = check(&facts(&live)).expect("ledger");
        ledger
            .observations
            .iter_mut()
            .find(|observation| observation.id == "live")
            .expect("live observation")
            .payload = Some("red_before=true;mutant_killed=false".to_string());
        assert!(pack().expect("pack").verify(&ledger).is_err());
    }
}
