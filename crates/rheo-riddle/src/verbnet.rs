//! VerbNet frame reader for action roles and effects.
//!
//! Only effects the frames state are generated:
//!
//!   walk   run-51.3.2        NP V PP.location          Theme moves
//!   drive  drive-11.5        NP V NP PP.destination    Agent and Theme move
//!   take   get-13.5.1        NP V NP                   Theme transfers to Goal
//!
//! The member and frame are verified. `wash`/`use` are lexical effects and are
//! not generated here.

use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Effects {
    pub requires: Vec<String>,
    pub creates: Vec<String>,
    pub deletes: Vec<String>,
}

pub struct VerbNet {
    directory: PathBuf,
}

fn clean(role: &str) -> &str {
    role.trim_start_matches('?')
}

impl VerbNet {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    fn document(&self, class_id: &str) -> Result<(PathBuf, String), String> {
        let path = self.directory.join(format!("{class_id}.xml"));
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok((path, strip_doctype(&text)))
    }

    pub fn verify_member(&self, class_id: &str, verb: &str) -> Result<(), String> {
        let (path, text) = self.document(class_id)?;
        let document =
            Document::parse(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        if document
            .descendants()
            .any(|node| node.has_tag_name("MEMBER") && node.attribute("name") == Some(verb))
        {
            Ok(())
        } else {
            Err(format!("verbnet: `{verb}` is not a member of {class_id}"))
        }
    }

    fn frame<'a>(&self, document: &'a Document, primary: &str) -> Result<Node<'a, 'a>, String> {
        document
            .descendants()
            .find(|node| {
                node.has_tag_name("FRAME")
                    && node
                        .children()
                        .find(|child| child.has_tag_name("DESCRIPTION"))
                        .and_then(|description| description.attribute("primary"))
                        == Some(primary)
            })
            .ok_or_else(|| format!("verbnet: no frame `{primary}`"))
    }

    fn predicates(frame: Node) -> Vec<(String, Vec<String>)> {
        let Some(semantics) = frame
            .children()
            .find(|child| child.has_tag_name("SEMANTICS"))
        else {
            return Vec::new();
        };
        semantics
            .children()
            .filter(|child| child.has_tag_name("PRED"))
            .map(|pred| {
                let args = pred
                    .descendants()
                    .filter(|node| node.has_tag_name("ARG"))
                    .filter_map(|arg| arg.attribute("value").map(str::to_string))
                    .collect();
                (pred.attribute("value").unwrap_or("").to_string(), args)
            })
            .collect()
    }

    /// Effects from the selected frame. `roles` maps VerbNet roles to schema
    /// parameters, e.g. `[("Agent", "agent"), ("Theme", "cargo")]`.
    pub fn effects(
        &self,
        class_id: &str,
        primary: &str,
        roles: &[(&str, &str)],
    ) -> Result<Effects, String> {
        let (path, text) = self.document(class_id)?;
        let document =
            Document::parse(&text).map_err(|error| format!("{}: {error}", path.display()))?;
        let frame = self.frame(&document, primary)?;
        let predicates = Self::predicates(frame);
        let role = |name: &str| {
            roles
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .map(|(_, parameter)| *parameter)
        };
        let mut moving = HashSet::new();
        let mut starts: HashMap<String, String> = HashMap::new();
        let mut ends: HashMap<String, String> = HashMap::new();
        let mut possession = false;
        for (name, args) in &predicates {
            if (name == "motion" || name == "transfer") && args.len() > 1 {
                moving.insert(clean(&args[1]).to_string());
            }
            if name == "path_rel" && args.len() >= 3 {
                let when = args[0].as_str();
                let theme = clean(&args[1]).to_string();
                if when.starts_with("start") {
                    starts.insert(theme.clone(), args[2].clone());
                } else if when.starts_with("end") {
                    ends.insert(theme.clone(), args[2].clone());
                }
                if args.get(3).map(String::as_str) == Some("ch_of_poss") {
                    possession = true;
                }
            }
        }
        let mut effects = Effects::default();
        let mut participants: Vec<&String> = moving.iter().collect();
        participants.sort();
        for participant in participants {
            let Some(parameter) = role(participant) else {
                continue;
            };
            if starts.contains_key(participant) || ends.contains_key(participant) {
                effects
                    .requires
                    .push(format!("at({{{parameter}}},{{from}})"));
                effects.creates.push(format!("at({{{parameter}}},{{to}})"));
                effects
                    .deletes
                    .push(format!("at({{{parameter}}},{{from}})"));
            }
        }
        if possession {
            if let (Some(theme), Some(goal)) =
                (role("Theme"), role("Goal").or_else(|| role("Agent")))
            {
                effects
                    .creates
                    .push(format!("holding({{{goal}}},{{{theme}}})"));
            }
        }
        effects.requires.sort();
        effects.requires.dedup();
        effects.creates.sort();
        effects.creates.dedup();
        effects.deletes.sort();
        effects.deletes.dedup();
        if effects.requires.is_empty() && effects.creates.is_empty() {
            return Err(format!(
                "verbnet: {class_id} `{primary}` has no usable effects"
            ));
        }
        Ok(effects)
    }

    pub fn slug(primary: &str) -> String {
        primary
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || matches!(character, '_' | '.') {
                    character
                } else {
                    '_'
                }
            })
            .collect::<String>()
            .trim_matches('_')
            .to_string()
    }
}

fn strip_doctype(text: &str) -> String {
    let Some(start) = text.find("<!DOCTYPE") else {
        return text.to_string();
    };
    let Some(end) = text[start..].find('>') else {
        return text.to_string();
    };
    format!("{}{}", &text[..start], &text[start + end + 1..])
}

pub fn default_directory(root: &Path) -> PathBuf {
    root.join("training/lexicons/verbnet-3.3/verbnet3.3")
}

#[cfg(test)]
mod tests {
    use super::VerbNet;
    use std::path::PathBuf;

    fn verbnet() -> Option<VerbNet> {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/verbnet-3.3/verbnet3.3");
        if !directory.exists() {
            eprintln!("skip: VerbNet data absent");
            return None;
        }
        Some(VerbNet::new(directory))
    }

    #[test]
    fn drive_moves_agent_and_theme() {
        let Some(verbnet) = verbnet() else { return };
        verbnet
            .verify_member("drive-11.5", "drive")
            .expect("member");
        let effects = verbnet
            .effects(
                "drive-11.5",
                "NP V NP PP.destination",
                &[("Agent", "agent"), ("Theme", "cargo")],
            )
            .expect("effects");
        assert!(effects.creates.contains(&"at({agent},{to})".to_string()));
        assert!(effects.creates.contains(&"at({cargo},{to})".to_string()));
    }

    #[test]
    fn take_transfers_to_holding() {
        let Some(verbnet) = verbnet() else { return };
        let effects = verbnet
            .effects(
                "get-13.5.1",
                "NP V NP",
                &[("Agent", "agent"), ("Theme", "tool"), ("Goal", "agent")],
            )
            .expect("effects");
        assert_eq!(effects.creates, vec!["holding({agent},{tool})"]);
    }
}
