//! Grounded document planning, deterministic rendering, and parse-back.
//!
//! The planner allocates attested findings to typed form slots, enforces
//! cardinality/grounding, deduplicates equivalent text, and refuses (or emits
//! an explicitly Hypothetical outline) when support is missing. Rendering uses
//! the shared declared document atoms; parse-back checks shape, order, counts,
//! citations, and hypothetical markers.

use crate::form_spec::{
    Cardinality, FormCatalog, FormDemand, FormSlot, FormSpec, FormTier, Grounding, PlanGoal,
    SlotKind, canonical,
};
use crate::template;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentFinding {
    pub id: String,
    pub topic: String,
    pub kind: SlotKind,
    pub text: String,
    pub span: Option<String>,
    pub tier: FormTier,
}

impl DocumentFinding {
    pub fn claim(
        id: impl Into<String>,
        topic: impl Into<String>,
        text: impl Into<String>,
        span: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            topic: topic.into(),
            kind: SlotKind::Claim,
            text: text.into(),
            span: Some(span.into()),
            tier: FormTier::Observed,
        }
    }

    pub fn evidence(
        id: impl Into<String>,
        topic: impl Into<String>,
        text: impl Into<String>,
        span: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            topic: topic.into(),
            kind: SlotKind::Evidence,
            text: text.into(),
            span: Some(span.into()),
            tier: FormTier::Observed,
        }
    }

    pub fn paragraph(
        id: impl Into<String>,
        topic: impl Into<String>,
        text: impl Into<String>,
        span: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            topic: topic.into(),
            kind: SlotKind::Paragraph,
            text: text.into(),
            span: Some(span.into()),
            tier: FormTier::Observed,
        }
    }

    pub fn explanation(
        id: impl Into<String>,
        topic: impl Into<String>,
        text: impl Into<String>,
        span: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            topic: topic.into(),
            kind: SlotKind::Explanation,
            text: text.into(),
            span: Some(span.into()),
            tier: FormTier::Inferred,
        }
    }

    pub fn section(
        id: impl Into<String>,
        topic: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            topic: topic.into(),
            kind: SlotKind::Section,
            text: text.into(),
            span: None,
            tier: FormTier::Observed,
        }
    }
}

fn count_word(word: &str) -> Option<usize> {
    if let Ok(number) = word.parse::<usize>() {
        return Some(number);
    }
    [
        ("one", 1usize),
        ("two", 2),
        ("three", 3),
        ("four", 4),
        ("five", 5),
        ("six", 6),
        ("seven", 7),
        ("eight", 8),
        ("nine", 9),
        ("ten", 10),
    ]
    .iter()
    .find(|(cue, _)| *cue == word)
    .map(|(_, number)| *number)
}

/// Parse `<count?> <shape phrase>` into `(count, singular shape)`.
fn parse_count_shape(phrase: &str) -> Option<(Option<usize>, String)> {
    let mut words = phrase.split_whitespace();
    let first = words.next()?;
    let (count, rest) = match count_word(first) {
        Some(count) => (Some(count), words.collect::<Vec<_>>().join(" ")),
        None => (None, phrase.to_string()),
    };
    let shape_phrase = rest.trim();
    let mut shape_phrase = shape_phrase
        .strip_prefix("a ")
        .or_else(|| shape_phrase.strip_prefix("an "))
        .unwrap_or(shape_phrase)
        .trim();
    if shape_phrase.is_empty() {
        return None;
    }
    shape_phrase = shape_phrase
        .strip_suffix("es")
        .or_else(|| shape_phrase.strip_suffix('s'))
        .unwrap_or(shape_phrase)
        .trim();
    (!shape_phrase.is_empty()).then(|| (count, shape_phrase.to_string()))
}

/// Parse a generic writing request into a goal without hardcoding genre names:
/// `generate 4 paragraphs about Clifford math` → shape `paragraph`, count 4;
/// `generate a paper about Clifford math` → shape `paper` from the guide;
/// `what is Clifford math in 3 paragraphs` → shape `paragraph`, count 3.
pub fn parse_writing_goal(request: &str) -> Option<PlanGoal> {
    let request = request.trim().trim_end_matches(['?', '.', '!']).trim();
    let lower = request.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("generate ")
        .or_else(|| lower.strip_prefix("write "))
        .or_else(|| lower.strip_prefix("draft "))
    {
        let rest = rest.trim();
        let (head, topic) = match rest.split_once(" about ") {
            Some((head, topic)) => (head.trim(), Some(topic.trim().to_string())),
            None => (rest, None),
        };
        let (count, shape) = parse_count_shape(head)?;
        let mut goal = PlanGoal::new("generate").shape(shape);
        if let Some(count) = count {
            goal = goal.count(count);
        }
        if let Some(topic) = topic
            && !topic.is_empty()
        {
            goal = goal.topic(topic);
        }
        return Some(goal);
    }
    // A question can ask for a writing shape directly: `what is X in 3
    // paragraphs`. The trailing count+shape is the writing cue; any other
    // question falls through to the ordinary reader.
    let at = lower.rfind(" in ")?;
    let (prefix, suffix) = (&lower[..at], lower[at + 4..].trim());
    let (Some(count), shape) = parse_count_shape(suffix)? else {
        return None;
    };
    let mut topic = prefix.trim();
    for cue in [
        "what is ",
        "what are ",
        "what was ",
        "explain ",
        "describe ",
        "define ",
        "tell me about ",
    ] {
        if let Some(rest) = topic.strip_prefix(cue) {
            topic = rest.trim();
            break;
        }
    }
    if topic.is_empty() {
        return None;
    }
    Some(
        PlanGoal::new("generate")
            .shape(shape)
            .count(count)
            .topic(topic.to_string()),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentInstance {
    pub slots: BTreeMap<String, Vec<DocumentFinding>>,
    pub hypothetical: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentPlan {
    pub form: FormSpec,
    pub demand: FormDemand,
    pub instances: Vec<DocumentInstance>,
    pub missing: Vec<String>,
    pub hypothetical: bool,
}

/// Plan a document or refuse when required grounded slots cannot be filled.
pub fn plan_document(
    goal: &PlanGoal,
    catalog: &FormCatalog,
    findings: &[DocumentFinding],
) -> Result<DocumentPlan, String> {
    plan_with(goal, catalog, findings, false)
}

/// Plan a document and represent missing support as an explicit Hypothetical
/// outline rather than fabricated content.
pub fn outline_document(
    goal: &PlanGoal,
    catalog: &FormCatalog,
    findings: &[DocumentFinding],
) -> Result<DocumentPlan, String> {
    plan_with(goal, catalog, findings, true)
}

fn plan_with(
    goal: &PlanGoal,
    catalog: &FormCatalog,
    findings: &[DocumentFinding],
    allow_hypothetical: bool,
) -> Result<DocumentPlan, String> {
    let shape = goal
        .shape
        .clone()
        .ok_or_else(|| "document goal needs a shape".to_string())?;
    let form = catalog
        .find(&shape)
        .cloned()
        .ok_or_else(|| format!("missing shape `{shape}`"))?;
    let demand = goal.demand(catalog);
    if !form.applicable(&demand) {
        return Err(format!("shape `{shape}` does not satisfy the goal demand"));
    }
    let slot_count_bound = form
        .slots
        .iter()
        .any(|slot| demand.cardinalities.contains_key(&slot.name));
    let instance_count = if slot_count_bound {
        1
    } else {
        goal.count.unwrap_or(1).max(1)
    };
    let ordered_slots = ordered_slots(&form);
    let topic = goal.topic.as_deref().map(normalize_topic);
    let mut used_ids = BTreeSet::new();
    let mut used_text = BTreeSet::new();
    let mut instances: Vec<DocumentInstance> = (0..instance_count)
        .map(|_| DocumentInstance {
            slots: BTreeMap::new(),
            hypothetical: BTreeSet::new(),
        })
        .collect();
    let mut missing_all = Vec::new();
    for optional_pass in [false, true] {
        for (instance_index, instance) in instances.iter_mut().enumerate() {
            for slot in &ordered_slots {
                let is_optional = matches!(slot.cardinality, Cardinality::Optional);
                if is_optional != optional_pass {
                    continue;
                }
                let target = target_count(slot, &demand);
                let mut selected = Vec::new();
                let mut eligible: Vec<&DocumentFinding> = findings
                    .iter()
                    .filter(|finding| finding_matches(finding, slot, topic.as_deref()))
                    .collect();
                eligible.sort_by_key(|finding| usize::from(finding.kind != slot.kind));
                for finding in eligible {
                    if selected.len() >= target {
                        break;
                    }
                    let text_key = normalize_text(&finding.text);
                    if used_ids.contains(&finding.id) || used_text.contains(&text_key) {
                        continue;
                    }
                    used_ids.insert(finding.id.clone());
                    used_text.insert(text_key);
                    selected.push(finding.clone());
                }
                if selected.len() < target && slot_required_count(slot, target, &selected) {
                    let label = if instance_count > 1 {
                        format!("{instance_index}:{}", slot.name)
                    } else {
                        slot.name.clone()
                    };
                    missing_all.push(label);
                    if allow_hypothetical {
                        instance.hypothetical.insert(slot.name.clone());
                    }
                }
                if !selected.is_empty() || instance.hypothetical.contains(&slot.name) {
                    instance.slots.insert(slot.name.clone(), selected);
                }
            }
        }
    }
    if !missing_all.is_empty() && !allow_hypothetical {
        return Err(format!(
            "missing required slot `{}`",
            missing_all.join("`, `")
        ));
    }
    let hypothetical = allow_hypothetical && !missing_all.is_empty();
    Ok(DocumentPlan {
        form,
        demand,
        instances,
        missing: missing_all,
        hypothetical,
    })
}

fn ordered_slots(form: &FormSpec) -> Vec<FormSlot> {
    let mut order = Vec::new();
    if !form.order.is_empty() {
        for (before, _) in &form.order {
            if !order.iter().any(|name| name == before) {
                order.push(before.clone());
            }
        }
        for (_, after) in &form.order {
            if !order.iter().any(|name| name == after) {
                order.push(after.clone());
            }
        }
    }
    for slot in &form.slots {
        if !order.iter().any(|name| canonical(name) == slot.name) {
            order.push(slot.name.clone());
        }
    }
    order
        .into_iter()
        .filter_map(|name| form.slot(&name).cloned())
        .collect()
}

fn target_count(slot: &FormSlot, demand: &FormDemand) -> usize {
    if let Some(count) = demand.cardinality_of(&slot.name) {
        return match &slot.cardinality {
            Cardinality::Many { max, .. } => max.map_or(count, |max| count.min(max)),
            Cardinality::Exact(exact) => *exact,
            _ => count,
        };
    }
    match &slot.cardinality {
        Cardinality::One => 1,
        Cardinality::Optional => 1,
        Cardinality::Exact(count) => *count,
        Cardinality::Many { min, max } => {
            let min = if *min == 0 && slot.required { 1 } else { *min };
            max.map_or(min, |max| min.min(max))
        }
    }
}

fn slot_required_count(slot: &FormSlot, target: usize, selected: &[DocumentFinding]) -> bool {
    if matches!(slot.cardinality, Cardinality::Optional) && selected.is_empty() {
        return false;
    }
    selected.len() < target
}

fn topic_matches(finding_topic: &str, goal_topic: Option<&str>) -> bool {
    match goal_topic {
        None => true,
        Some(topic) => normalize_topic(finding_topic) == topic,
    }
}

fn finding_matches(finding: &DocumentFinding, slot: &FormSlot, topic: Option<&str>) -> bool {
    if finding.tier == FormTier::Hypothetical {
        return false;
    }
    if !topic_matches(&finding.topic, topic) {
        return false;
    }
    if !kind_compatible(&slot.kind, &finding.kind) {
        return false;
    }
    if slot.grounding != Grounding::None && finding.span.as_deref().is_none_or(str::is_empty) {
        return false;
    }
    true
}

fn kind_compatible(slot: &SlotKind, finding: &SlotKind) -> bool {
    match slot {
        SlotKind::Claim => matches!(finding, SlotKind::Claim),
        SlotKind::Evidence => matches!(finding, SlotKind::Evidence | SlotKind::Claim),
        SlotKind::Explanation => matches!(finding, SlotKind::Explanation | SlotKind::Claim),
        SlotKind::Paragraph => matches!(finding, SlotKind::Paragraph | SlotKind::Claim),
        SlotKind::Section | SlotKind::Term => {
            matches!(
                finding,
                SlotKind::Section | SlotKind::Term | SlotKind::Claim
            )
        }
        SlotKind::Other(name) => finding.label() == name,
        other => *other == *finding || matches!(finding, SlotKind::Claim),
    }
}

fn normalize_topic(topic: &str) -> String {
    topic
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

fn normalize_text(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn atom_for_slot(slot: &FormSlot) -> &'static str {
    if slot.name == "explanation" || slot.kind == SlotKind::Explanation {
        return "doc_explanation";
    }
    if slot.name == "evidence" || slot.kind == SlotKind::Evidence {
        return "doc_evidence";
    }
    match slot.kind {
        SlotKind::Paragraph => "doc_paragraph",
        SlotKind::Section | SlotKind::Term => "doc_heading",
        _ => "doc_claim",
    }
}

/// Deterministically render a planned document from declared document atoms.
pub fn render_document(plan: &DocumentPlan) -> Result<String, String> {
    let mut blocks = Vec::new();
    if plan.hypothetical {
        blocks.push("# Hypothetical outline".to_string());
    }
    let ordered = ordered_slots(&plan.form);
    for instance in &plan.instances {
        for slot in &ordered {
            if instance.hypothetical.contains(&slot.name) {
                let needed = target_count(slot, &plan.demand);
                for _ in 0..needed.max(1) {
                    blocks.push(format!("[Hypothetical: {}]", slot.name));
                }
                continue;
            }
            let Some(findings) = instance.slots.get(&slot.name) else {
                continue;
            };
            for finding in findings {
                let atom = atom_for_slot(slot);
                let template = template::get(atom)
                    .ok_or_else(|| format!("document atom `{atom}` is not declared"))?;
                let mut bindings = BTreeMap::new();
                bindings.insert("text", finding.text.clone());
                if template.params.contains(&"citation") {
                    let span = finding
                        .span
                        .clone()
                        .ok_or_else(|| format!("finding `{}` has no source span", finding.id))?;
                    bindings.insert("citation", span);
                }
                let rendered = template::instantiate(atom, &bindings)?;
                blocks.push(rendered.trim_end_matches('\n').to_string());
            }
        }
    }
    if blocks.is_empty() {
        return Err("document rendered no blocks".to_string());
    }
    Ok(format!("{}\n", blocks.join("\n\n")))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParseReceipt {
    pub form: String,
    pub slots: BTreeMap<String, usize>,
    pub missing: Vec<String>,
    pub extra: usize,
    pub ungrounded: usize,
    pub hypothetical: Vec<String>,
    pub order_ok: bool,
    pub ok: bool,
}

impl ParseReceipt {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "form": self.form,
            "slots": self.slots,
            "missing": self.missing,
            "extra": self.extra,
            "ungrounded": self.ungrounded,
            "hypothetical": self.hypothetical,
            "order_ok": self.order_ok,
            "ok": self.ok,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ParsedBlock {
    Heading { text: String },
    Evidence { span: Option<String> },
    Explanation { span: Option<String> },
    Plain { span: Option<String> },
    Hypothetical { slot: String },
}

fn parse_block(block: &str) -> ParsedBlock {
    let block = block.trim();
    if let Some(slot) = block
        .strip_prefix("[Hypothetical: ")
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return ParsedBlock::Hypothetical {
            slot: slot.trim().to_string(),
        };
    }
    if let Some(text) = block.strip_prefix("## ") {
        return ParsedBlock::Heading {
            text: text.trim().to_string(),
        };
    }
    if let Some(rest) = block.strip_prefix("Evidence: ") {
        return ParsedBlock::Evidence {
            span: trailing_span(rest),
        };
    }
    if let Some(rest) = block.strip_prefix("Explanation: ") {
        return ParsedBlock::Explanation {
            span: trailing_span(rest),
        };
    }
    ParsedBlock::Plain {
        span: trailing_span(block),
    }
}

fn trailing_span(text: &str) -> Option<String> {
    let text = text.trim_end();
    let open = text.rfind(" [")?;
    let bracket = &text[open + 2..];
    let span = bracket.strip_suffix(']')?.trim();
    if span.is_empty() || span == "unattested" {
        None
    } else {
        Some(span.to_string())
    }
}

fn block_matches_slot(block: &ParsedBlock, slot: &FormSlot) -> bool {
    match block {
        ParsedBlock::Heading { .. } => matches!(slot.kind, SlotKind::Section | SlotKind::Term),
        ParsedBlock::Evidence { .. } => slot.name == "evidence" || slot.kind == SlotKind::Evidence,
        ParsedBlock::Explanation { .. } => {
            slot.name == "explanation" || slot.kind == SlotKind::Explanation
        }
        ParsedBlock::Plain { .. } => {
            matches!(slot.kind, SlotKind::Claim | SlotKind::Paragraph) && slot.name != "explanation"
        }
        ParsedBlock::Hypothetical { slot: named } => canonical(named) == slot.name,
    }
}

/// Parse rendered text back against the planned form and expected slot counts.
pub fn parse_document(
    text: &str,
    form: &FormSpec,
    demand: &FormDemand,
    expected_instances: usize,
) -> ParseReceipt {
    let mut receipt = ParseReceipt {
        form: form.id.clone(),
        order_ok: true,
        ..Default::default()
    };
    let blocks: Vec<ParsedBlock> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|block| !block.is_empty() && !block.starts_with("# Hypothetical outline"))
        .map(parse_block)
        .collect();
    let ordered = ordered_slots(form);
    let slot_count_bound = form
        .slots
        .iter()
        .any(|slot| demand.cardinalities.contains_key(&slot.name));
    let instance_count = if slot_count_bound {
        1
    } else {
        expected_instances.max(1)
    };
    let mut cursor = 0usize;
    for _ in 0..instance_count {
        for slot in &ordered {
            let expected = target_count(slot, demand);
            let mut consumed = 0usize;
            while cursor < blocks.len()
                && consumed < expected
                && block_matches_slot(&blocks[cursor], slot)
            {
                match &blocks[cursor] {
                    ParsedBlock::Hypothetical { slot: named } => {
                        if canonical(named) == slot.name {
                            receipt.hypothetical.push(named.clone());
                        } else {
                            receipt.order_ok = false;
                        }
                    }
                    ParsedBlock::Heading { .. } => {
                        if slot.grounding != Grounding::None {
                            receipt.ungrounded += 1;
                        }
                    }
                    block => {
                        let span = match block {
                            ParsedBlock::Evidence { span }
                            | ParsedBlock::Explanation { span }
                            | ParsedBlock::Plain { span } => span.clone(),
                            _ => None,
                        };
                        if slot.grounding != Grounding::None && span.is_none() {
                            receipt.ungrounded += 1;
                        }
                    }
                }
                consumed += 1;
                cursor += 1;
            }
            if consumed > 0 {
                *receipt.slots.entry(slot.name.clone()).or_insert(0) += consumed;
            }
            if consumed < expected && !matches!(slot.cardinality, Cardinality::Optional) {
                receipt.missing.push(slot.name.clone());
            }
        }
    }
    if cursor < blocks.len() {
        receipt.extra = blocks.len() - cursor;
        receipt.order_ok = false;
    }
    receipt.ok = receipt.missing.is_empty()
        && receipt.extra == 0
        && receipt.ungrounded == 0
        && receipt.order_ok;
    receipt
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_guide::parse_guide;

    const GUIDE: &str = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: claim optional
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: paragraph_default
```

```rheo-form paper
slots: title: term required, thesis: claim required, body: paragraph* required, conclusion: claim required
requires: body.count >= 1
order: title -> thesis -> body -> conclusion
grounding: thesis => finding; conclusion => finding; body => finding
cardinality: body.paragraphs = 4
renderer: paper_sections
```
"#;

    fn catalog() -> FormCatalog {
        let pack = parse_guide(GUIDE, Some("guide.md")).expect("guide");
        let mut catalog = FormCatalog::from_context(&crate::learned::LearnedContext::default());
        catalog
            .add_guide(pack.id(), pack.digest, pack.forms)
            .expect("catalog");
        catalog
    }

    fn paragraph_findings(topic: &str, count: usize) -> Vec<DocumentFinding> {
        let mut findings = Vec::new();
        for index in 0..count {
            findings.push(DocumentFinding::claim(
                format!("claim-{index}"),
                topic,
                format!("Claim number {index} about geometry."),
                format!("source#line:{index}"),
            ));
            findings.push(DocumentFinding::evidence(
                format!("evidence-{index}"),
                topic,
                format!("Evidence number {index} from the text."),
                format!("source#line:{}", 100 + index),
            ));
        }
        findings
    }

    #[test]
    fn generic_goal_parser_uses_guide_shape_names_not_genre_branches() {
        let four = parse_writing_goal("generate 4 paragraphs about Clifford math").expect("goal");
        assert_eq!(four.shape.as_deref(), Some("paragraph"));
        assert_eq!(four.count, Some(4));
        assert_eq!(four.topic.as_deref(), Some("clifford math"));
        let paper = parse_writing_goal("generate a paper about Clifford math").expect("goal");
        assert_eq!(paper.shape.as_deref(), Some("paper"));
        assert_eq!(paper.count, None);
        let poem = parse_writing_goal("draft a poem about light").expect("goal");
        assert_eq!(poem.shape.as_deref(), Some("poem"));
        let asked = parse_writing_goal("what is Clifford math in 3 paragraphs?").expect("goal");
        assert_eq!(asked.shape.as_deref(), Some("paragraph"));
        assert_eq!(asked.count, Some(3));
        assert_eq!(asked.topic.as_deref(), Some("clifford math"));
        assert!(parse_writing_goal("no cue").is_none());
    }

    #[test]
    fn four_paragraphs_plan_render_and_parse_back() {
        let catalog = catalog();
        let goal = PlanGoal::new("generate")
            .shape("paragraph")
            .topic("Clifford math")
            .count(4);
        let findings = paragraph_findings("Clifford math", 4);
        let plan = plan_document(&goal, &catalog, &findings).expect("plan");
        assert_eq!(plan.instances.len(), 4);
        assert!(!plan.hypothetical);
        let text = render_document(&plan).expect("render");
        assert_eq!(text.matches("Claim number").count(), 4);
        assert_eq!(text.matches("Evidence number").count(), 4);
        let receipt = parse_document(&text, &plan.form, &plan.demand, 4);
        assert!(receipt.ok, "{receipt:?}\n{text}");
        assert_eq!(receipt.slots.get("claim"), Some(&4));
        assert_eq!(receipt.slots.get("evidence"), Some(&4));
    }

    #[test]
    fn paper_uses_cardinality_default_and_paragraph_clusters() {
        let catalog = catalog();
        let goal = PlanGoal::new("generate")
            .shape("paper")
            .topic("Clifford math");
        let mut findings = vec![
            DocumentFinding::section("title", "Clifford math", "Clifford algebra"),
            DocumentFinding::claim(
                "thesis",
                "Clifford math",
                "Clifford algebras unify reflections.",
                "source#line:1",
            ),
            DocumentFinding::claim(
                "conclusion",
                "Clifford math",
                "The algebra is geometric.",
                "source#line:99",
            ),
        ];
        for index in 0..4 {
            findings.push(DocumentFinding::paragraph(
                format!("body-{index}"),
                "Clifford math",
                format!("Supported paragraph {index}."),
                format!("source#line:{}", 10 + index),
            ));
        }
        let plan = plan_document(&goal, &catalog, &findings).expect("paper plan");
        assert_eq!(plan.instances.len(), 1);
        assert_eq!(plan.instances[0].slots.get("body").map(Vec::len), Some(4));
        let text = render_document(&plan).expect("render");
        assert_eq!(text.matches("Supported paragraph").count(), 4);
        let receipt = parse_document(&text, &plan.form, &plan.demand, 1);
        assert!(receipt.ok, "{receipt:?}\n{text}");
        assert_eq!(receipt.slots.get("body"), Some(&4));
    }

    #[test]
    fn missing_slots_refuse_named_or_render_explicit_hypothetical() {
        let catalog = catalog();
        let goal = PlanGoal::new("generate")
            .shape("paragraph")
            .topic("Clifford math")
            .count(4);
        let mut findings = paragraph_findings("Clifford math", 2);
        findings.push(DocumentFinding::claim(
            "claim-2",
            "Clifford math",
            "unspanned claim",
            "source#line:2",
        ));
        // Remove the span from one claim: grounding refuses it.
        findings[4].span = None;
        let error = plan_document(&goal, &catalog, &findings).expect_err("missing");
        assert!(error.contains("missing required slot"), "{error}");
        assert!(
            error.contains("evidence") || error.contains("claim"),
            "{error}"
        );
        let outline = outline_document(&goal, &catalog, &findings).expect("outline");
        assert!(outline.hypothetical);
        assert!(!outline.missing.is_empty());
        let text = render_document(&outline).expect("render outline");
        assert!(text.contains("# Hypothetical outline"), "{text}");
        assert!(text.contains("[Hypothetical: claim]"), "{text}");
        let receipt = parse_document(&text, &outline.form, &outline.demand, 4);
        assert!(!receipt.hypothetical.is_empty(), "{receipt:?}\n---\n{text}");
        assert!(receipt.extra == 0);
    }

    #[test]
    fn duplicate_claims_are_deduplicated_and_reordered_output_fails_parse_back() {
        let catalog = catalog();
        let goal = PlanGoal::new("generate").shape("paragraph").topic("t");
        let mut findings = paragraph_findings("t", 1);
        findings.push(DocumentFinding::claim(
            "duplicate",
            "t",
            "Claim number 0 about geometry.",
            "source#line:8",
        ));
        let plan = plan_document(&goal, &catalog, &findings).expect("plan");
        assert_eq!(plan.instances[0].slots.get("claim").map(Vec::len), Some(1));
        let text = render_document(&plan).expect("render");
        let receipt = parse_document(&text, &plan.form, &plan.demand, 1);
        assert!(receipt.ok, "{receipt:?}");
        let mutated = text.replace("Evidence: ", "Claim after evidence: ");
        let bad = parse_document(&mutated, &plan.form, &plan.demand, 1);
        assert!(!bad.ok, "{bad:?}");
        assert!(!bad.order_ok || bad.ungrounded > 0 || !bad.missing.is_empty());
    }
}
