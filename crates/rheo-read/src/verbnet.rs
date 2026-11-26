//! Minimal local VerbNet loader: class ids, members, roles, and frames.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct VerbClass {
    pub id: String,
    pub members: BTreeSet<String>,
    pub roles: BTreeSet<String>,
    pub frames: Vec<String>,
}

pub struct VerbNet {
    pub classes: Vec<VerbClass>,
    by_verb: BTreeMap<String, Vec<usize>>,
    pub verbs: usize,
}

impl VerbNet {
    pub fn load(dir: &Path) -> Result<Self, String> {
        let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let mut classes = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("xml") {
                continue;
            }
            let input = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            if let Some(class) = parse_class(&input) {
                classes.push(class);
            }
        }
        let mut by_verb: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, class) in classes.iter().enumerate() {
            for member in &class.members {
                by_verb.entry(member.clone()).or_default().push(index);
            }
        }
        let verbs = by_verb.len();
        Ok(Self {
            classes,
            by_verb,
            verbs,
        })
    }

    pub fn classes_for(&self, verb: &str) -> Vec<&VerbClass> {
        self.by_verb
            .get(&verb.to_lowercase())
            .map(|indices| indices.iter().map(|index| &self.classes[*index]).collect())
            .unwrap_or_default()
    }

    pub fn expand(&self, seeds: &[&str]) -> BTreeMap<String, String> {
        let mut cues = BTreeMap::new();
        for seed in seeds {
            for class in self.classes_for(seed) {
                for member in &class.members {
                    cues.entry(member.clone())
                        .or_insert_with(|| class.id.clone());
                }
            }
        }
        cues
    }
}

fn parse_class(text: &str) -> Option<VerbClass> {
    let id = attr_after(text, "ID=\"")?;
    let mut members = BTreeSet::new();
    let mut rest = text;
    while let Some(index) = rest.find("<MEMBER ") {
        rest = &rest[index + 8..];
        if let Some(name) = attr_after(rest, "name=\"") {
            members.insert(name.to_lowercase());
        }
    }
    let mut roles = BTreeSet::new();
    let mut rest = text;
    while let Some(index) = rest.find("<THEMROLE ") {
        rest = &rest[index + 10..];
        if let Some(role) = attr_after(rest, "type=\"") {
            roles.insert(role.to_lowercase());
        }
    }
    let mut frames = Vec::new();
    let mut rest = text;
    while let Some(index) = rest.find("<FRAME>") {
        let frame = &rest[index..];
        if let Some(description) = attr_after(frame, "primary=\"") {
            frames.push(description);
        }
        rest = &frame[7..];
    }
    if members.is_empty() {
        return None;
    }
    Some(VerbClass {
        id,
        members,
        roles,
        frames,
    })
}

fn attr_after(text: &str, pattern: &str) -> Option<String> {
    let start = text.find(pattern)? + pattern.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_is_found_by_member_and_expands() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/verbnet-3.3/verbnet3.3");
        if !dir.is_dir() {
            eprintln!("skip: VerbNet not found");
            return;
        }
        let verbnet = VerbNet::load(&dir).expect("verbnet");
        assert!(verbnet.verbs > 0);
        let classes = verbnet.classes_for("run");
        assert!(!classes.is_empty(), "run has a class");
        assert!(classes.iter().any(|class| !class.members.is_empty()));
        let expanded = verbnet.expand(&["run"]);
        assert!(!expanded.is_empty());
        assert!(verbnet.classes_for("no-such-verb-9f3a").is_empty());
    }
}
