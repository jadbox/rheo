//! Corpus loading, binding, planning, and measured gates.

use crate::bind::{bind, report as binding_report, same_binding, Family};
use crate::oewn::Oewn;
use crate::planner::{plan, render, Item, Scenario, Wash};
use crate::verbnet::VerbNet;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct Metrics {
    pub total: usize,
    pub answered: usize,
    pub correct: usize,
    pub wrong: usize,
    pub unknown: usize,
}

impl Metrics {
    pub fn precision(&self) -> f64 {
        if self.answered == 0 {
            1.0
        } else {
            self.correct as f64 / self.answered as f64
        }
    }

    pub fn coverage(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.answered as f64 / self.total as f64
        }
    }

    fn add(&mut self, outcome: &Outcome) {
        self.total += 1;
        match outcome {
            Outcome::Correct(..) => {
                self.answered += 1;
                self.correct += 1;
            }
            Outcome::Wrong(..) => {
                self.answered += 1;
                self.wrong += 1;
            }
            Outcome::Unknown(..) => self.unknown += 1,
        }
    }

    pub fn report(&self) -> String {
        format!(
            "items {}  answered {}  correct {}  wrong {}  unknown {}\nprecision {:.3}  coverage {:.3}",
            self.total,
            self.answered,
            self.correct,
            self.wrong,
            self.unknown,
            self.precision(),
            self.coverage()
        )
    }
}

#[derive(Debug, Default, Clone)]
pub struct RunReport {
    pub metrics: Metrics,
    pub lines: Vec<String>,
}

#[derive(Debug, Default, Clone)]
pub struct ParaphraseReport {
    pub metrics: ParaphraseMetrics,
    pub lines: Vec<String>,
}

enum Outcome {
    Correct(String, crate::planner::Info),
    Wrong(String),
    Unknown(String),
}

pub fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub fn default_oewn() -> PathBuf {
    workspace_root().join("training/lexicons/oewn-2025")
}

pub fn default_verbnet() -> PathBuf {
    workspace_root().join("training/lexicons/verbnet-3.3/verbnet3.3")
}

pub fn default_corpus() -> PathBuf {
    workspace_root().join("experiments/riddles/corpus.jsonl")
}

pub fn default_holdout() -> PathBuf {
    workspace_root().join("experiments/riddles/holdout.jsonl")
}

pub fn default_holdout_hash() -> PathBuf {
    workspace_root().join("experiments/riddles/holdout.sha256")
}

pub fn default_paraphrases() -> PathBuf {
    workspace_root().join("experiments/riddles/paraphrases.jsonl")
}

pub fn default_paraphrases_hash() -> PathBuf {
    workspace_root().join("experiments/riddles/paraphrases.sha256")
}

pub fn verify_frozen(path: &Path, hash_path: &Path) -> Result<(), String> {
    let expected = fs::read_to_string(hash_path)
        .map_err(|error| format!("{}: {error}", hash_path.display()))?
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();
    let actual = format!(
        "{:x}",
        Sha256::digest(fs::read(path).map_err(|error| error.to_string())?)
    );
    if actual != expected {
        return Err(format!(
            "frozen input mismatch: {} is {actual}, expected {expected}",
            path.display()
        ));
    }
    Ok(())
}

fn string(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing `{key}`"))
}

fn strings(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn load_corpus(path: &Path) -> Result<Vec<Item>, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let value: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
            item_from_value(&value)
        })
        .collect()
}

fn item_from_value(value: &Value) -> Result<Item, String> {
    let family = match string(value, "family")?.as_str() {
        "tool" => Family::Tool,
        "motion" => Family::Motion,
        other => return Err(format!("unknown family `{other}`")),
    };
    let wash = value.get("wash").and_then(Value::as_object).map(|wash| {
        Ok::<Wash, String>(Wash {
            patient: wash
                .get("patient")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            place: wash
                .get("place")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        })
    });
    let wash = match wash {
        Some(wash) => Some(wash?),
        None => None,
    };
    let scenario = match family {
        Family::Tool => Scenario::Tool {
            kind: string(value, "kind").unwrap_or_default(),
            task: string(value, "task").unwrap_or_default(),
            place: string(value, "place").unwrap_or_else(|_| "here".to_string()),
            liquid: false,
        },
        Family::Motion => Scenario::Motion {
            from: string(value, "from").unwrap_or_else(|_| "here".to_string()),
            to: string(value, "to").unwrap_or_default(),
            vehicle: string(value, "vehicle").unwrap_or_default(),
            cargo: string(value, "cargo").unwrap_or_default(),
            goal: value
                .get("goal")
                .and_then(Value::as_str)
                .map(str::to_string),
            wash,
        },
    };
    Ok(Item {
        id: string(value, "id")?,
        text: string(value, "text")?,
        scenario,
        options: strings(value, "options"),
        answer: string(value, "answer")?,
        spans: None,
        context: Vec::new(),
    })
}

fn option_hits(action: &str, options: &[String]) -> Vec<String> {
    options
        .iter()
        .filter(|option| {
            action == option.as_str()
                || action.starts_with(&format!("{option}__"))
                || action.contains(&format!("__{option}__"))
        })
        .cloned()
        .collect()
}

fn score(
    item: &Item,
    caps: &Oewn,
    vn: &VerbNet,
    purpose: bool,
    vehicle: bool,
    keep: Option<&Path>,
) -> Outcome {
    let rendered = match render(item, caps, vn, purpose, vehicle) {
        Ok(rendered) => rendered,
        Err(reason) => return Outcome::Unknown(reason),
    };
    if let Some(directory) = keep {
        let _ = fs::write(
            directory.join(format!("{}.rhl", item.id)),
            &rendered.catalog,
        );
    }
    let plan = match plan(&rendered) {
        Ok(plan) => plan,
        Err(reason) => return Outcome::Unknown(reason),
    };
    if let Err(error) = crate::ledger::check(item, &rendered, &plan) {
        return Outcome::Unknown(format!("ledger: {error}"));
    }
    let mut used: Vec<String> = plan
        .steps
        .iter()
        .flat_map(|step| option_hits(&step.action, &item.options))
        .collect();
    used.sort();
    used.dedup();
    if used.len() == 1 && used[0] == item.answer {
        Outcome::Correct(used[0].clone(), rendered.info)
    } else if used.len() == 1 {
        Outcome::Wrong(format!("{} (expected {})", used[0], item.answer))
    } else if used.is_empty() {
        Outcome::Unknown("plan used no option".to_string())
    } else {
        Outcome::Wrong(format!("{} (expected {})", used.join("+"), item.answer))
    }
}

fn describe(item: &Item, outcome: &Outcome) -> String {
    match outcome {
        Outcome::Correct(choice, info) => {
            let mut detail = format!("{:<18} {choice}", item.id);
            if let Some(capability) = &info.capability {
                detail.push_str(&format!(" [{} {}]", capability.sense, capability.verb));
                if let Some(via) = &capability.via {
                    detail.push_str(&format!(" via={via}"));
                }
                if let Some(effect) = capability.effect {
                    detail.push_str(&format!(
                        " effect={} axiom={}",
                        effect.name(),
                        effect.axiom()
                    ));
                    if let Some(frame) = effect.frame() {
                        detail
                            .push_str(&format!(" frame=verbnet:{}#{}", frame.class, frame.primary));
                    }
                }
            }
            if let Some(vehicle) = &info.vehicle {
                detail.push_str(&format!(" [vehicle {vehicle}]"));
            }
            detail
        }
        Outcome::Wrong(reason) => format!("{:<18} {reason}", item.id),
        Outcome::Unknown(reason) => format!("{:<18} unknown ({reason})", item.id),
    }
}

pub fn run_items(
    items: &[Item],
    caps: &Oewn,
    vn: &VerbNet,
    purpose: bool,
    vehicle: bool,
    keep: Option<&Path>,
) -> RunReport {
    let mut report = RunReport::default();
    for item in items {
        let outcome = score(item, caps, vn, purpose, vehicle, keep);
        report.lines.push(describe(item, &outcome));
        report.metrics.add(&outcome);
    }
    report
}

pub fn run_dev(
    path: &Path,
    caps: &Oewn,
    vn: &VerbNet,
    purpose: bool,
    vehicle: bool,
    keep: Option<&Path>,
) -> Result<RunReport, String> {
    let items = load_corpus(path)?;
    Ok(run_items(&items, caps, vn, purpose, vehicle, keep))
}

pub fn run_holdout(
    caps: &Oewn,
    vn: &VerbNet,
    purpose: bool,
    vehicle: bool,
    keep: Option<&Path>,
) -> Result<RunReport, String> {
    let path = default_holdout();
    verify_frozen(&path, &default_holdout_hash())?;
    let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let mut items = Vec::new();
    let mut lines = Vec::new();
    let mut refused = 0usize;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let value: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
        let id = string(&value, "id")?;
        let riddle = string(&value, "text")?;
        let answer = string(&value, "answer")?;
        match bind(&riddle, caps) {
            Ok(binding) => {
                lines.push(format!("{:<18} bind {}", id, binding_report(&binding)));
                items.push(Item::from_binding(&id, &riddle, &answer, &binding));
            }
            Err(reason) => {
                refused += 1;
                lines.push(format!("{:<18} unknown (bind: {reason})", id));
            }
        }
    }
    let mut report = run_items(&items, caps, vn, purpose, vehicle, keep);
    report.metrics.total += refused;
    report.metrics.unknown += refused;
    lines.extend(report.lines);
    report.lines = lines;
    Ok(report)
}

#[derive(Debug, Default, Clone)]
pub struct ParaphraseMetrics {
    pub total: usize,
    pub same: usize,
    pub refused: usize,
    pub different: usize,
    pub correct: usize,
    pub wrong: usize,
    pub unknown: usize,
}

pub fn run_paraphrases(
    caps: &Oewn,
    vn: &VerbNet,
    purpose: bool,
    vehicle: bool,
    keep: Option<&Path>,
) -> Result<ParaphraseReport, String> {
    let holdout_path = default_holdout();
    let paraphrase_path = default_paraphrases();
    verify_frozen(&holdout_path, &default_holdout_hash())?;
    verify_frozen(&paraphrase_path, &default_paraphrases_hash())?;
    let mut paraphrases: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for line in fs::read_to_string(&paraphrase_path)
        .map_err(|error| error.to_string())?
        .lines()
        .filter(|line| !line.trim().is_empty())
    {
        let value: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
        paraphrases.insert(string(&value, "id")?, string(&value, "text")?);
    }
    let mut metrics = ParaphraseMetrics::default();
    let mut lines = Vec::new();
    for line in fs::read_to_string(&holdout_path)
        .map_err(|error| error.to_string())?
        .lines()
        .filter(|line| !line.trim().is_empty())
    {
        let value: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
        let id = string(&value, "id")?;
        let original_text = string(&value, "text")?;
        let answer = string(&value, "answer")?;
        let Some(paraphrase) = paraphrases.get(&id) else {
            return Err(format!("missing paraphrase for {id}"));
        };
        metrics.total += 1;
        let original = bind(&original_text, caps);
        let variant = bind(paraphrase, caps);
        let (original, variant) = match (original, variant) {
            (Ok(original), Ok(variant)) => (original, variant),
            (Err(reason), _) | (_, Err(reason)) => {
                metrics.refused += 1;
                lines.push(format!("{:<18} refused ({reason})", id));
                continue;
            }
        };
        if !same_binding(&original, &variant) {
            metrics.different += 1;
            lines.push(format!("{:<18} different binding", id));
            continue;
        }
        metrics.same += 1;
        let item = Item::from_binding(&id, paraphrase, &answer, &variant);
        match score(&item, caps, vn, purpose, vehicle, keep) {
            Outcome::Correct(choice, info) => {
                metrics.correct += 1;
                lines.push(format!(
                    "{:<18} same {choice} [{}]",
                    id,
                    info.capability.map(|cap| cap.sense).unwrap_or_default()
                ));
            }
            Outcome::Wrong(reason) => {
                metrics.wrong += 1;
                lines.push(format!("{:<18} same {reason}", id));
            }
            Outcome::Unknown(reason) => {
                metrics.unknown += 1;
                lines.push(format!("{:<18} same unknown ({reason})", id));
            }
        }
    }
    Ok(ParaphraseReport { metrics, lines })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-riddle-harness-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn metrics_ratio_edges_and_report() {
        let empty = Metrics::default();
        assert_eq!(empty.precision(), 1.0);
        assert_eq!(empty.coverage(), 0.0);
        let metrics = Metrics {
            total: 4,
            answered: 2,
            correct: 1,
            wrong: 1,
            unknown: 2,
        };
        assert_eq!(metrics.precision(), 0.5);
        assert_eq!(metrics.coverage(), 0.5);
        let text = metrics.report();
        assert!(
            text.contains("items 4  answered 2  correct 1  wrong 1  unknown 2"),
            "{text}"
        );
        assert!(text.contains("precision 0.500  coverage 0.500"), "{text}");
    }

    #[test]
    fn the_default_corpus_is_under_experiments() {
        assert!(
            default_corpus().ends_with("experiments/riddles/corpus.jsonl"),
            "{}",
            default_corpus().display()
        );
    }

    #[test]
    fn a_corpus_line_loads_and_malformed_json_refuses() {
        let dir = scratch("load");
        let file = dir.join("corpus.jsonl");
        fs::write(
            &file,
            "{\"id\":\"r1\",\"text\":\"use a broom\",\"family\":\"tool\",\"kind\":\"broom\",\"task\":\"sweep\",\"options\":[\"broom\"],\"answer\":\"broom\"}\n",
        )
        .unwrap();
        let items = load_corpus(&file).expect("load");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "r1");
        assert_eq!(items[0].answer, "broom");
        fs::write(&file, "{not json}\n").unwrap();
        assert!(load_corpus(&file).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_corpus_runs_dev_with_zero_metrics() {
        let dir = scratch("run-dev");
        let file = dir.join("empty.jsonl");
        fs::write(&file, "").unwrap();
        let report = run_dev(
            &file,
            &Oewn::default(),
            &VerbNet::new(dir.join("no-verbnet")),
            true,
            false,
            None,
        )
        .expect("run_dev");
        assert_eq!(report.metrics.total, 0);
        assert_eq!(report.metrics.coverage(), 0.0);
        assert!(report.lines.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
