//! One compiler path from the three local model layers to learned form context.
//!
//! `shape-model.rheom`, `domain-model.rheom`, and `structural-model.rheom` all
//! compile into one `LearnedContext` and one `FormCatalog`. Provenance is kept
//! per form; no adapter reconstructs model ids differently.

use crate::{domain, model};
use rheo_reason::form_spec::FormCatalog;
use rheo_reason::learned::{LearnedContext, LearnedForm, LearnedKinetic, LearnedSpatial};
use rheo_reason::template::{LearnedTemplate, LearnedTemplateAtom, TemplateBinding};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub const STRUCTURAL_FILE: &str = "structural-model.rheom";
pub const GUIDE_FILE: &str = "writing-guide.md";

pub type StructuralModel = (
    Option<String>,
    Vec<LearnedSpatial>,
    Vec<LearnedKinetic>,
    Vec<LearnedTemplate>,
);

/// Compiled model layers: the context consumed by planning plus its catalog.
#[derive(Clone, Debug, Default)]
pub struct CompiledFormModel {
    pub context: LearnedContext,
    pub catalog: FormCatalog,
}

impl CompiledFormModel {
    pub fn catalog_digest(&self) -> String {
        self.catalog.digest()
    }
}

/// Load and compile every form layer from the model directory.
pub fn load_context(explicit: Option<&Path>) -> Result<LearnedContext, String> {
    let dir = model::model_dir(explicit)?;
    let mut forms = Vec::new();
    let mut shape_id: Option<String> = None;
    let mut domain_id: Option<String> = None;
    let shape_model = model::load(&dir)?;
    if let Some(model) = &shape_model {
        shape_id = Some(model.model_id.clone());
        for shape in &model.shapes {
            let library_provenance: Vec<&model::ShapeProvenance> = shape
                .provenance
                .iter()
                .filter(|provenance| provenance.source.starts_with("library:"))
                .collect();
            if library_provenance.is_empty() {
                continue;
            }
            let sources: Vec<String> = library_provenance
                .iter()
                .map(|provenance| provenance.source.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let provenance: Vec<String> = library_provenance
                .iter()
                .map(|item| format!("{}#{}", item.source, item.locator))
                .collect();
            let name = shape
                .pattern
                .get("name")
                .and_then(serde_json::Value::as_str)
                .or_else(|| {
                    shape
                        .pattern
                        .get("form")
                        .and_then(serde_json::Value::as_str)
                })
                .or_else(|| {
                    shape
                        .pattern
                        .get("relation")
                        .and_then(serde_json::Value::as_str)
                })
                .or_else(|| {
                    shape
                        .pattern
                        .get("kind")
                        .and_then(serde_json::Value::as_str)
                })
                .unwrap_or(&shape.scheme)
                .to_string();
            let phases = shape
                .pattern
                .get("phases")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let mut tokens = BTreeSet::new();
            collect_pattern_tokens(&shape.pattern, &mut tokens);
            let expression = shape
                .pattern
                .get("expression")
                .or_else(|| shape.pattern.get("formula"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string();
            forms.push(LearnedForm {
                scheme: shape.scheme.clone(),
                name,
                constraints: shape.constraints.clone(),
                slots: shape.slots.keys().cloned().collect(),
                phases,
                tokens: tokens.into_iter().collect(),
                expression,
                sources,
                provenance,
            });
        }
    }
    if let Some(domain_model) = domain::load_domain_model(&dir)? {
        domain_id = Some(domain_model.model_id.clone());
        for term in &domain_model.terms {
            let abstract_kind = matches!(
                term.kind.as_str(),
                "effect_role"
                    | "output_effect"
                    | "file_effect"
                    | "concurrency_effect"
                    | "network_effect"
                    | "relation"
                    | "law"
                    | "property"
                    | "expression"
                    | "branch"
                    | "field"
            );
            if term.kind == "conflict" || (term.support < 2 && !abstract_kind) {
                continue;
            }
            let sources: Vec<String> = term
                .sources
                .iter()
                .filter(|source| source.starts_with("library:"))
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if sources.is_empty() {
                continue;
            }
            let mut tokens = BTreeSet::new();
            push_words(&term.name, &mut tokens);
            push_words(&term.kind, &mut tokens);
            for alias in &term.aliases {
                push_words(alias, &mut tokens);
            }
            forms.push(LearnedForm {
                scheme: "term".to_string(),
                name: term.name.clone(),
                constraints: Vec::new(),
                slots: Vec::new(),
                phases: Vec::new(),
                tokens: tokens.into_iter().collect(),
                expression: format!("{} : {}", term.name, term.kind),
                provenance: sources
                    .iter()
                    .map(|source| format!("{source}#term:{}", term.name))
                    .collect(),
                sources,
            });
        }
        for domain in &domain_model.domains {
            if domain_model.is_retracted(&domain.id) {
                continue;
            }
            let library_provenance: Vec<&domain::DomainProvenance> = domain
                .provenance
                .iter()
                .filter(|provenance| provenance.source.starts_with("library:"))
                .collect();
            if library_provenance.is_empty() {
                continue;
            }
            let sources: Vec<String> = library_provenance
                .iter()
                .map(|provenance| provenance.source.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let provenance: Vec<String> = library_provenance
                .iter()
                .map(|item| format!("{}#{}", item.source, item.locator))
                .collect();
            for law in &domain.laws {
                let mut tokens = BTreeSet::new();
                push_words(&law.name, &mut tokens);
                push_words(&law.kind, &mut tokens);
                push_words(&law.formula, &mut tokens);
                push_words(&domain.kind, &mut tokens);
                push_words(&domain.name, &mut tokens);
                forms.push(LearnedForm {
                    scheme: "law".to_string(),
                    name: law.name.clone(),
                    constraints: Vec::new(),
                    slots: Vec::new(),
                    phases: Vec::new(),
                    tokens: tokens.into_iter().collect(),
                    expression: law.formula.clone(),
                    sources: sources.clone(),
                    provenance: provenance.clone(),
                });
            }
        }
    }
    let (structural_id, spatial, kinetic, templates) =
        load_structural_model(&dir.join(STRUCTURAL_FILE))?;
    let base_model_id = match (shape_id, domain_id) {
        (Some(shape), Some(domain)) => Some(format!("shape:{shape} domain:{domain}")),
        (Some(shape), None) => Some(shape),
        (None, Some(domain)) => Some(format!("domain:{domain}")),
        (None, None) => None,
    };
    let model_id = match (base_model_id, structural_id) {
        (Some(base), Some(structural)) => Some(format!("{base} structural:{structural}")),
        (Some(base), None) => Some(base),
        (None, Some(structural)) => Some(format!("structural:{structural}")),
        (None, None) => None,
    };
    Ok(LearnedContext {
        model_id,
        forms,
        spatial,
        kinetic,
        templates,
    })
}

/// Load every form layer and expose one shared-IR catalog alongside context.
pub fn load_compiled(explicit: Option<&Path>) -> Result<CompiledFormModel, String> {
    let dir = model::model_dir(explicit)?;
    let context = load_context(explicit)?;
    let mut catalog = FormCatalog::from_context(&context);
    let guide = dir.join(GUIDE_FILE);
    if guide.is_file() {
        catalog = rheo_reason::form_guide::load_into_catalog(catalog, &guide)?;
    }
    Ok(CompiledFormModel { context, catalog })
}

/// Load a structural model of layout and guarded-transition examples. Each
/// example set is induced through the generic spatial/kinetic inducers; a
/// malformed or inconsistent example set refuses by name.
pub fn load_structural_model(path: &Path) -> Result<StructuralModel, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((None, Vec::new(), Vec::new(), Vec::new()));
        }
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let model_id = value
        .get("model_id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let string_list = |item: Option<&serde_json::Value>| -> Vec<String> {
        item.and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut spatial = Vec::new();
    for entry in value
        .get("spatial")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or("structural spatial form needs a name")?
            .to_string();
        let examples: Vec<Vec<String>> = entry
            .get("examples")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("structural spatial form `{name}` needs examples"))?
            .iter()
            .map(|example| string_list(Some(example)))
            .collect();
        let composition = rheo_reason::spatial::induce(&examples)
            .map_err(|reason| format!("structural spatial form `{name}`: {reason}"))?;
        spatial.push(LearnedSpatial {
            name,
            composition,
            sources: string_list(entry.get("sources")),
            provenance: string_list(entry.get("provenance")),
        });
    }
    let mut kinetic = Vec::new();
    for entry in value
        .get("kinetic")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or("structural kinetic form needs a name")?
            .to_string();
        let examples = |key: &str| -> Result<Vec<rheo_reason::kinetic::GuardedExample>, String> {
            let mut out = Vec::new();
            for item in entry
                .get(key)
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
            {
                let field = |key: &str| {
                    item.get(key)
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                        .ok_or_else(|| format!("structural kinetic form `{name}` needs `{key}`"))
                };
                let role = field("role")?;
                let state = field("state")?;
                let event = field("event")?;
                let next = field("next")?;
                let features: Vec<(String, String)> = item
                    .get("features")
                    .and_then(serde_json::Value::as_object)
                    .map(|map| {
                        map.iter()
                            .filter_map(|(key, value)| {
                                value.as_str().map(|value| (key.clone(), value.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                out.push(rheo_reason::kinetic::GuardedExample {
                    role,
                    state,
                    event,
                    features: features.into_iter().collect(),
                    next,
                });
            }
            Ok(out)
        };
        let positives = examples("positives")?;
        let negatives = examples("negatives")?;
        let induced = rheo_reason::kinetic::induce_guarded(&positives, &negatives)
            .map_err(|reason| format!("structural kinetic form `{name}`: {reason}"))?;
        kinetic.push(LearnedKinetic {
            name,
            kinetic: induced,
            sources: string_list(entry.get("sources")),
            provenance: string_list(entry.get("provenance")),
        });
    }
    let mut templates = Vec::new();
    for entry in value
        .get("templates")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or("structural template needs a name")?
            .to_string();
        let replaces = entry
            .get("replaces")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        let params = string_list(entry.get("params"));
        let mut atoms = Vec::new();
        for atom in entry
            .get("atoms")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
        {
            let template = atom
                .get("template")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("structural template `{name}` atom needs a template"))?
                .to_string();
            let mut bindings = std::collections::BTreeMap::new();
            for (hole, value) in atom
                .get("bindings")
                .and_then(serde_json::Value::as_object)
                .into_iter()
                .flatten()
            {
                let binding = if let Some(port) = value.get("port").and_then(serde_json::Value::as_str) {
                    TemplateBinding::Port(port.to_string())
                } else if let Some(constant) =
                    value.get("const").and_then(serde_json::Value::as_str)
                {
                    TemplateBinding::Const(constant.to_string())
                } else {
                    return Err(format!(
                        "structural template `{name}` atom `{template}` binding `{hole}` needs `port` or `const`"
                    ));
                };
                bindings.insert(hole.clone(), binding);
            }
            atoms.push(LearnedTemplateAtom { template, bindings });
        }
        templates.push(LearnedTemplate {
            name,
            replaces,
            params,
            atoms,
            sources: string_list(entry.get("sources")),
            provenance: string_list(entry.get("provenance")),
        });
    }
    Ok((model_id, spatial, kinetic, templates))
}

fn push_words(text: &str, out: &mut BTreeSet<String>) {
    let mut word = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            word.push(ch.to_ascii_lowercase());
        } else if !word.is_empty() {
            out.insert(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.insert(word);
    }
}

fn collect_pattern_tokens(value: &serde_json::Value, out: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                if matches!(key.as_str(), "kind" | "form" | "operation" | "relation")
                    && let Some(text) = item.as_str()
                {
                    out.insert(text.to_ascii_lowercase());
                }
                collect_pattern_tokens(item, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_pattern_tokens(item, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_model_compiles_through_one_path() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-form-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(STRUCTURAL_FILE);
        let body = serde_json::json!({
            "model_id": "structural_test",
            "kinetic": [{
                "name": "guarded_modes",
                "positives": [
                    {"role":"adversary","state":"pursue","event":"special","features":{"window":"open"},"next":"evade"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"open"},"next":"return"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"closed"},"next":"pursue"}
                ],
                "negatives": [{"role":"adversary","state":"evade","event":"contact","features":{"window":"unknown"},"next":"return"}],
                "sources": ["structural:test"],
                "provenance": ["structural:test#1"]
            }],
            "templates": [{
                "name": "nonempty_line_filter",
                "replaces": "lines_main",
                "params": [],
                "atoms": [{"template": "lines_main", "bindings": {"predicate": {"const": "!line.trim().is_empty()"}}}],
                "sources": ["structural:test"],
                "provenance": ["structural:test#2"]
            }]
        });
        fs::write(&path, serde_json::to_string_pretty(&body).unwrap()).unwrap();
        let guide = "# Writing Shapes\nlicense: CC-BY-4.0\n\n```rheo-form paragraph\nslots: claim: claim required, evidence: span* required\norder: claim -> evidence\ngrounding: claim => finding; span => source-span\nrenderer: paragraph_default\n```\n";
        fs::write(dir.join(GUIDE_FILE), guide).unwrap();
        let (id, spatial, kinetic, templates) = load_structural_model(&path).expect("structural");
        assert_eq!(id.as_deref(), Some("structural_test"));
        assert!(spatial.is_empty());
        assert_eq!(kinetic.len(), 1);
        assert_eq!(templates.len(), 1);
        assert_eq!(templates[0].name, "nonempty_line_filter");
        let context = LearnedContext {
            model_id: id,
            kinetic,
            templates,
            ..Default::default()
        };
        let catalog = FormCatalog::from_context(&context);
        assert!(catalog.find("guarded_modes").is_some());
        assert!(catalog.find("nonempty_line_filter").is_some());
        assert_eq!(catalog.summary().1, 2);
        let compiled = load_compiled(Some(&dir)).expect("compiled model");
        assert_eq!(
            compiled.context.model_id.as_deref(),
            Some("structural:structural_test")
        );
        assert!(compiled.catalog.find("guarded_modes").is_some());
        assert!(compiled.catalog.find("role_state").is_some());
        assert!(compiled.catalog.find("paragraph").is_some());
        assert_eq!(compiled.catalog.guide_digests.len(), 1);
        assert!(compiled.catalog.summary().0 > 10);
        let digest = compiled.catalog_digest();
        fs::write(
            dir.join(GUIDE_FILE),
            guide.replace("renderer: paragraph_default", "renderer: paragraph_alt"),
        )
        .unwrap();
        let changed = load_compiled(Some(&dir)).expect("changed model");
        assert_ne!(digest, changed.catalog_digest());
        let _ = fs::remove_dir_all(&dir);
    }
}
