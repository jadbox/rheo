//! Markdown writing-guide adapter: `rheo-form` blocks compile to shared
//! `FormSpec` entries. The guide is source data, never a parallel form system.

use crate::canonical::fnv1a64;
use crate::form_spec::{
    Cardinality, FormBody, FormCatalog, FormMember, FormProvenance, FormScheme, FormSlot, FormSpec,
    FormTier, Grounding, SlotKind, canonical,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuidePack {
    pub name: String,
    pub path: Option<String>,
    pub license: Option<String>,
    pub digest: String,
    pub forms: Vec<FormSpec>,
}

impl GuidePack {
    pub fn id(&self) -> String {
        match &self.path {
            Some(path) => path.clone(),
            None => self.name.clone(),
        }
    }
}

pub fn parse_guide(source: &str, path: Option<&str>) -> Result<GuidePack, String> {
    let digest = format!("{:016x}", fnv1a64(source.as_bytes()));
    let mut name = "Writing Shapes".to_string();
    let mut license = None;
    let mut forms = Vec::new();
    let mut seen_ids = std::collections::BTreeSet::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index].trim();
        if let Some(header) = line.strip_prefix("```rheo-form") {
            let id = header.trim().to_string();
            if id.is_empty() {
                return Err("guide: `rheo-form` block needs a form id".to_string());
            }
            if !seen_ids.insert(id.clone()) {
                return Err(format!("guide: duplicate form id `{id}`"));
            }
            let open_line = index + 1;
            index += 1;
            let mut body = Vec::new();
            let mut closed = false;
            while index < lines.len() {
                let candidate = lines[index].trim();
                if candidate == "```" {
                    closed = true;
                    break;
                }
                body.push(candidate);
                index += 1;
            }
            if !closed {
                return Err(format!(
                    "guide: form `{id}` (line {open_line}) is not closed"
                ));
            }
            forms.push(parse_form(&id, &body, path, &digest)?);
            index += 1;
            continue;
        }
        if !line.starts_with("```") {
            let lower = line.to_ascii_lowercase();
            if let Some(rest) = lower.strip_prefix("license:") {
                let value = line[line.len() - rest.len()..].trim();
                if value.is_empty() {
                    return Err("guide: `license:` is empty".to_string());
                }
                license = Some(value.to_string());
            } else if let Some(title) = line.strip_prefix("# ")
                && !title.trim().is_empty()
            {
                name = title.trim().to_string();
            }
        }
        index += 1;
    }
    if forms.is_empty() {
        return Err("guide: no `rheo-form` blocks found".to_string());
    }
    Ok(GuidePack {
        name,
        path: path.map(str::to_string),
        license,
        digest,
        forms,
    })
}

fn parse_form(
    id: &str,
    body: &[&str],
    path: Option<&str>,
    digest: &str,
) -> Result<FormSpec, String> {
    let mut slots: Vec<FormSlot> = Vec::new();
    let mut requires = Vec::new();
    let mut order = Vec::new();
    let mut effects = Vec::new();
    let mut defaults = BTreeMap::new();
    let mut styles = BTreeMap::new();
    let mut grounding_rules: Vec<(String, Grounding)> = Vec::new();
    let mut seen_keys = std::collections::BTreeSet::new();
    for raw in body {
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let (key, value) = raw
            .split_once(':')
            .ok_or_else(|| format!("guide form `{id}`: expected `key: value`, got `{raw}`"))?;
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if !seen_keys.insert(key.clone()) && !matches!(key.as_str(), "requires") {
            return Err(format!("guide form `{id}`: duplicate field `{key}`"));
        }
        match key.as_str() {
            "slots" => {
                if value.is_empty() {
                    return Err(format!("guide form `{id}`: `slots` is empty"));
                }
                for item in value.split(',') {
                    let item = item.trim();
                    if item.is_empty() {
                        continue;
                    }
                    let slot = parse_slot(id, item)?;
                    if slots.iter().any(|known| known.name == slot.name) {
                        return Err(format!("guide form `{id}`: duplicate slot `{}`", slot.name));
                    }
                    slots.push(slot);
                }
            }
            "requires" => {
                for item in value.split([',', ';']) {
                    let item = item.trim();
                    if !item.is_empty() {
                        requires.push(item.to_string());
                    }
                }
            }
            "order" => {
                if !order.is_empty() {
                    return Err(format!("guide form `{id}`: duplicate `order`"));
                }
                let phases: Vec<&str> = value.split("->").map(str::trim).collect();
                if phases.len() < 2 || phases.iter().any(|phase| phase.is_empty()) {
                    return Err(format!(
                        "guide form `{id}`: `order` needs at least two phases joined by `->`"
                    ));
                }
                order = phases
                    .windows(2)
                    .map(|pair| (pair[0].to_string(), pair[1].to_string()))
                    .collect();
            }
            "grounding" => {
                for item in value.split([';', ',']) {
                    let item = item.trim();
                    if item.is_empty() {
                        continue;
                    }
                    let (slot_key, grounding) = item.split_once("=>").ok_or_else(|| {
                        format!("guide form `{id}`: grounding `{item}` needs `slot => kind`")
                    })?;
                    grounding_rules.push((
                        slot_key.trim().to_string(),
                        Grounding::parse(grounding.trim()),
                    ));
                }
            }
            "renderer" => {
                let renderers: Vec<&str> = value
                    .split(|ch: char| ch.is_whitespace() || ch == ',' || ch == ';')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .collect();
                if renderers.is_empty() {
                    return Err(format!("guide form `{id}`: `renderer` is empty"));
                }
                for renderer in renderers {
                    if !renderer
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
                    {
                        return Err(format!(
                            "guide form `{id}`: renderer `{renderer}` is not an atom id"
                        ));
                    }
                    effects.push(renderer.to_string());
                }
            }
            "style" => {
                for item in value.split([';', ',']) {
                    let item = item.trim();
                    if item.is_empty() {
                        continue;
                    }
                    let (key, style_value) = item
                        .split_once('=')
                        .or_else(|| item.split_once(':'))
                        .ok_or_else(|| {
                            format!("guide form `{id}`: style `{item}` needs `key = value`")
                        })?;
                    let key = key.trim();
                    let style_value = style_value.trim();
                    if key.is_empty()
                        || !key
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
                    {
                        return Err(format!("guide form `{id}`: style key `{key}` is invalid"));
                    }
                    if style_value.is_empty() {
                        return Err(format!("guide form `{id}`: style `{key}` is empty"));
                    }
                    if styles
                        .insert(key.to_string(), style_value.to_string())
                        .is_some()
                    {
                        return Err(format!("guide form `{id}`: duplicate style key `{key}`"));
                    }
                }
            }
            "cardinality" => {
                for item in value.split([';', ',']) {
                    let item = item.trim();
                    if item.is_empty() {
                        continue;
                    }
                    let (slot_path, count) = item
                        .split_once('=')
                        .or_else(|| item.split_once(':'))
                        .ok_or_else(|| {
                            format!("guide form `{id}`: cardinality `{item}` needs `slot = N`")
                        })?;
                    let slot_path = slot_path.trim();
                    let slot_name = slot_path.split('.').next().unwrap_or(slot_path);
                    let slot_name = canonical(slot_name);
                    if !slots.iter().any(|slot| slot.name == slot_name) {
                        return Err(format!(
                            "guide form `{id}`: cardinality references unknown slot `{slot_name}`"
                        ));
                    }
                    let count = count.trim().parse::<usize>().map_err(|_| {
                        format!("guide form `{id}`: cardinality `{item}` is not a count")
                    })?;
                    defaults.insert(slot_path.to_string(), count.to_string());
                }
            }
            other => {
                return Err(format!("guide form `{id}`: unsupported field `{other}`"));
            }
        }
    }
    if slots.is_empty() {
        return Err(format!("guide form `{id}`: no `slots` declared"));
    }
    for (before, after) in &order {
        for phase in [before, after] {
            if !slots.iter().any(|slot| slot.name == canonical(phase)) {
                return Err(format!(
                    "guide form `{id}`: order references unknown slot `{phase}`"
                ));
            }
        }
    }
    for (slot_key, grounding) in grounding_rules {
        let kind = SlotKind::from_slot_name(&slot_key);
        let mut matched = false;
        for slot in &mut slots {
            if slot.name == canonical(&slot_key) || slot.kind == kind {
                slot.grounding = grounding.clone();
                matched = true;
            }
        }
        if !matched {
            return Err(format!(
                "guide form `{id}`: grounding references unknown slot/kind `{slot_key}`"
            ));
        }
    }
    let members = slots
        .iter()
        .map(|slot| FormMember {
            component: slot.name.clone(),
            obligation: format!(
                "{} slot `{}` ({}, {})",
                slot.kind.label(),
                slot.name,
                slot.cardinality.label(),
                slot.grounding.label()
            ),
            realization: "slot".to_string(),
            support: Vec::new(),
        })
        .collect();
    let mut spec = FormSpec::new(
        id.to_string(),
        FormScheme::Composite,
        FormBody::Composite { members },
        FormTier::Observed,
    );
    spec.slots = slots;
    spec.requires = requires;
    spec.order = order;
    spec.effects = effects;
    spec.defaults = defaults;
    spec.styles = styles;
    spec.obligations = spec
        .slots
        .iter()
        .filter(|slot| slot.grounding != Grounding::None)
        .map(|slot| format!("grounding: {} => {}", slot.name, slot.grounding.label()))
        .collect();
    let guide_path = path.unwrap_or("<guide>");
    spec.provenance = FormProvenance {
        model_id: Some(format!("guide:{digest}")),
        sources: vec![format!("guide:{guide_path}")],
        locators: vec![format!("guide:{guide_path}#{digest}#{id}")],
    };
    Ok(spec)
}

fn parse_slot(id: &str, item: &str) -> Result<FormSlot, String> {
    let (name_part, kind_part) = item
        .split_once(':')
        .ok_or_else(|| format!("guide form `{id}`: slot `{item}` needs `name: kind`"))?;
    let name_part = name_part.trim();
    let kind_part = kind_part.trim();
    if name_part.is_empty() || kind_part.is_empty() {
        return Err(format!("guide form `{id}`: malformed slot `{item}`"));
    }
    let (name, name_marker) = split_marker(name_part);
    let mut tokens = kind_part.split_whitespace();
    let kind_token = tokens
        .next()
        .ok_or_else(|| format!("guide form `{id}`: slot `{name_part}` needs a kind"))?;
    let (kind_name, kind_marker) = split_marker(kind_token);
    let kind = SlotKind::from_slot_name(kind_name);
    if matches!(&kind, SlotKind::Other(other) if *other == kind_name.to_ascii_lowercase()) {
        return Err(format!(
            "guide form `{id}`: slot `{name}` has unknown kind `{kind_name}`"
        ));
    }
    let marker = kind_marker.or(name_marker);
    let mut cardinality = match marker {
        Some(marker) => Cardinality::from_marker(marker).ok_or_else(|| {
            format!("guide form `{id}`: slot `{name}` has bad cardinality marker `{marker}`")
        })?,
        None => Cardinality::One,
    };
    let mut required = !matches!(
        cardinality,
        Cardinality::Optional | Cardinality::Many { min: 0, .. }
    );
    let mut grounding = Grounding::None;
    for token in tokens {
        match token.to_ascii_lowercase().as_str() {
            "required" => required = true,
            "optional" => {
                required = false;
                cardinality = Cardinality::Optional;
            }
            other if other.starts_with("grounding=") => {
                grounding = Grounding::parse(&other["grounding=".len()..]);
            }
            other => {
                return Err(format!(
                    "guide form `{id}`: slot `{name}` has unknown modifier `{other}`"
                ));
            }
        }
    }
    Ok(FormSlot {
        name: canonical(name).to_string(),
        kind,
        cardinality,
        required,
        grounding,
    })
}

fn split_marker(text: &str) -> (&str, Option<&'static str>) {
    for (suffix, marker) in [("*", "*"), ("?", "?"), ("+", "+")] {
        if let Some(base) = text.strip_suffix(suffix) {
            return (base.trim(), Some(marker));
        }
    }
    (text.trim(), None)
}

/// Read a guide file and add its forms and digest to a catalog.
pub fn load_into_catalog(
    mut catalog: FormCatalog,
    path: &std::path::Path,
) -> Result<FormCatalog, String> {
    let source = std::fs::read_to_string(path)
        .map_err(|error| format!("guide `{}`: {error}", path.display()))?;
    let pack = parse_guide(&source, Some(&path.display().to_string()))?;
    catalog.add_guide(pack.id(), pack.digest, pack.forms)?;
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_spec::PlanGoal;
    use crate::learned::LearnedContext;
    use std::fs;

    const GUIDE: &str = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: explanation optional
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: paragraph_default
```

```rheo-form paper
slots: title: term required, thesis: claim required, body: paragraph* required, conclusion: claim required
requires: body.count >= 1
order: title -> thesis -> body -> conclusion
grounding: thesis => finding; conclusion => finding
cardinality: body.paragraphs = 4
renderer: paper_sections
```
"#;

    #[test]
    fn guide_blocks_compile_to_forms_without_code_changes() {
        let pack = parse_guide(GUIDE, None).expect("guide");
        assert_eq!(pack.name, "Writing Shapes");
        assert_eq!(pack.license.as_deref(), Some("CC-BY-4.0"));
        assert_eq!(pack.forms.len(), 2);
        let paragraph = pack
            .forms
            .iter()
            .find(|form| form.id == "paragraph")
            .expect("paragraph");
        assert_eq!(paragraph.scheme, FormScheme::Composite);
        assert_eq!(paragraph.tier, FormTier::Observed);
        assert_eq!(
            paragraph.slot("evidence").expect("evidence").kind,
            SlotKind::Evidence
        );
        assert_eq!(
            paragraph.slot("evidence").expect("evidence").cardinality,
            Cardinality::Many { min: 0, max: None }
        );
        assert!(paragraph.slot("evidence").expect("evidence").required);
        assert_eq!(
            paragraph
                .slot("explanation")
                .expect("explanation")
                .cardinality,
            Cardinality::Optional
        );
        assert_eq!(
            paragraph.slot("claim").expect("claim").grounding,
            Grounding::Finding
        );
        assert_eq!(
            paragraph.slot("evidence").expect("evidence").grounding,
            Grounding::SourceSpan
        );
        assert_eq!(
            paragraph.order,
            vec![
                ("claim".to_string(), "evidence".to_string()),
                ("evidence".to_string(), "explanation".to_string())
            ]
        );
        assert!(paragraph.provenance.sources[0].starts_with("guide:"));

        let paper = pack
            .forms
            .iter()
            .find(|form| form.id == "paper")
            .expect("paper");
        assert_eq!(
            paper.defaults.get("body.paragraphs").map(String::as_str),
            Some("4")
        );
        assert_eq!(paper.effects, vec!["paper_sections".to_string()]);

        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        catalog
            .add_guide(pack.id(), &pack.digest, pack.forms.clone())
            .expect("catalog");
        assert!(catalog.find("paragraph").is_some());
        let demand = PlanGoal::new("generate")
            .shape("paper")
            .topic("clifford_algebra")
            .demand(&catalog);
        assert_eq!(demand.cardinality_of("body"), Some(4));
        assert!(catalog.find("paper").expect("paper").applicable(&demand));
        assert_eq!(catalog.guide_digests.len(), 1);

        let mut changed = catalog.clone();
        let changed_pack = parse_guide(&GUIDE.replace("4", "5"), None).expect("changed guide");
        changed
            .add_guide("changed", &changed_pack.digest, Vec::new())
            .expect("digest change");
        assert_ne!(catalog.digest(), changed.digest());
    }

    #[test]
    fn malformed_guides_refuse_by_name() {
        let cases = [
            (
                "```rheo-form x\nslots: claim: claim\n```\n```rheo-form x\nslots: thesis: claim\n```",
                "duplicate form id",
            ),
            (
                "```rheo-form x\nslots: claim claim\n```",
                "needs `name: kind`",
            ),
            (
                "```rheo-form x\nslots: claim: wobble\n```",
                "unknown kind `wobble`",
            ),
            (
                "```rheo-form x\nslots: claim: claim\nbogus: thing\n```",
                "unsupported field `bogus`",
            ),
            (
                "```rheo-form x\nslots: claim: claim\norder: claim -> missing\n```",
                "unknown slot `missing`",
            ),
            (
                "```rheo-form x\nslots: claim: claim\ngrounding: evidence => finding\n```",
                "unknown slot/kind `evidence`",
            ),
            (
                "```rheo-form x\nslots: claim: claim\ncardinality: body = 4\n```",
                "unknown slot `body`",
            ),
            ("```rheo-form x\nslots: claim: claim\n", "not closed"),
            ("plain prose only", "no `rheo-form` blocks found"),
        ];
        for (source, expected) in cases {
            let error = parse_guide(source, None).expect_err(expected);
            assert!(
                error.contains(expected),
                "expected `{expected}`, got `{error}`"
            );
        }
    }

    #[test]
    fn guide_file_loads_through_the_model_compiler() {
        let root = std::env::temp_dir().join(format!(
            "rheo-guide-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("writing-guide.md"), GUIDE).unwrap();
        let compiled = crate::form_guide::load_into_catalog(
            FormCatalog::from_context(&LearnedContext::default()),
            &root.join("writing-guide.md"),
        )
        .expect("load guide");
        assert!(compiled.find("paragraph").is_some());
        assert!(compiled.find("paper").is_some());
        assert_eq!(compiled.guide_digests.len(), 1);
        let digest = compiled.digest();
        fs::write(root.join("writing-guide.md"), GUIDE.replace("4", "6")).unwrap();
        let changed = crate::form_guide::load_into_catalog(
            FormCatalog::from_context(&LearnedContext::default()),
            &root.join("writing-guide.md"),
        )
        .expect("load changed");
        assert_ne!(digest, changed.digest());
        let _ = fs::remove_dir_all(&root);
    }
}
