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
    /// Optional paragraph cluster key. Findings with the same key are kept
    /// together when the planner allocates multiple instances.
    pub cluster: Option<String>,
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
            cluster: None,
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
            cluster: None,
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
            cluster: None,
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
            cluster: None,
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
            cluster: None,
        }
    }

    pub fn in_cluster(mut self, cluster: impl Into<String>) -> Self {
        self.cluster = Some(cluster.into());
        self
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

fn split_question_writing_shape(request: &str) -> Option<(&str, usize, String)> {
    let lower = request.to_ascii_lowercase();
    if ["generate ", "write ", "draft "]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
    {
        return None;
    }
    // A question can ask for a writing shape directly: `what is X in 3
    // paragraphs`. The trailing count+shape is the writing cue; any other
    // question falls through to the ordinary reader.
    let at = lower.rfind(" in ")?;
    let (Some(count), shape) = parse_count_shape(lower[at + 4..].trim())? else {
        return None;
    };
    let prefix = request[..at].trim();
    if prefix.is_empty() {
        return None;
    }
    Some((prefix, count, shape))
}

/// Strip a trailing writing-shape cue from a question-form prompt, keeping a
/// reader question for the attested library path: `What does a kidney do in 3
/// paragraphs?` → `What does a kidney do?`. Explicit `write`/`generate`/`draft`
/// requests keep their shape and are never rewritten.
pub fn question_without_writing_shape(request: &str) -> Option<String> {
    let request = request.trim().trim_end_matches(['?', '.', '!']).trim();
    let (prefix, _, _) = split_question_writing_shape(request)?;
    Some(format!("{prefix}?"))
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
    let (prefix, count, shape) = split_question_writing_shape(request)?;
    let topic = prefix.to_ascii_lowercase();
    let mut topic = topic.as_str();
    if let Some(rest) = topic.strip_prefix("what does ")
        && let Some(subject) = rest.strip_suffix(" do")
    {
        topic = subject.trim();
    } else {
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
    let clustered = findings.iter().any(|finding| finding.cluster.is_some());
    if clustered {
        let min_per_instance = ordered_slots
            .iter()
            .filter(|slot| slot.required)
            .map(|slot| target_count(slot, &demand))
            .sum::<usize>()
            .max(1);
        let buckets = cluster_buckets(findings, topic.as_deref(), instance_count, min_per_instance);
        for (instance_index, instance) in instances.iter_mut().enumerate() {
            let bucket = &buckets[instance_index];
            for optional_pass in [false, true] {
                for slot in &ordered_slots {
                    if matches!(slot.cardinality, Cardinality::Optional) != optional_pass {
                        continue;
                    }
                    fill_slot(
                        slot,
                        bucket,
                        &demand,
                        topic.as_deref(),
                        &mut used_ids,
                        &mut used_text,
                        &mut missing_all,
                        instance_index,
                        instance_count,
                        allow_hypothetical,
                        instance,
                    );
                }
            }
        }
    } else {
        for optional_pass in [false, true] {
            for (instance_index, instance) in instances.iter_mut().enumerate() {
                for slot in &ordered_slots {
                    if matches!(slot.cardinality, Cardinality::Optional) != optional_pass {
                        continue;
                    }
                    fill_slot(
                        slot,
                        findings,
                        &demand,
                        topic.as_deref(),
                        &mut used_ids,
                        &mut used_text,
                        &mut missing_all,
                        instance_index,
                        instance_count,
                        allow_hypothetical,
                        instance,
                    );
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

#[allow(clippy::too_many_arguments)]
fn fill_slot(
    slot: &FormSlot,
    candidates: &[DocumentFinding],
    demand: &FormDemand,
    topic: Option<&str>,
    used_ids: &mut BTreeSet<String>,
    used_text: &mut BTreeSet<String>,
    missing_all: &mut Vec<String>,
    instance_index: usize,
    instance_count: usize,
    allow_hypothetical: bool,
    instance: &mut DocumentInstance,
) {
    let target = target_count(slot, demand);
    let mut selected = Vec::new();
    let mut eligible: Vec<&DocumentFinding> = candidates
        .iter()
        .filter(|finding| finding_matches(finding, slot, topic))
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

/// Partition topic findings into one paragraph bucket per instance, keeping
/// same-cluster findings together; split the largest clusters when more
/// instances are requested and merge extra clusters into the last instance.
fn cluster_buckets(
    findings: &[DocumentFinding],
    topic: Option<&str>,
    instance_count: usize,
    min_per_instance: usize,
) -> Vec<Vec<DocumentFinding>> {
    if instance_count == 0 {
        return Vec::new();
    }
    let mut order: Vec<String> = Vec::new();
    let mut grouped: BTreeMap<String, Vec<DocumentFinding>> = BTreeMap::new();
    for finding in findings
        .iter()
        .filter(|finding| topic_matches(&finding.topic, topic))
    {
        let key = finding
            .cluster
            .clone()
            .unwrap_or_else(|| format!("__finding:{}", finding.id));
        if !grouped.contains_key(&key) {
            order.push(key.clone());
        }
        grouped.entry(key).or_default().push(finding.clone());
    }
    let mut buckets: Vec<Vec<DocumentFinding>> = order
        .into_iter()
        .filter_map(|key| grouped.remove(&key))
        .collect();
    let min_bucket = min_per_instance.max(1);
    if buckets.len() > 1 {
        let mut merged: Vec<Vec<DocumentFinding>> = Vec::new();
        for bucket in buckets {
            if let Some(last) = merged.last_mut()
                && last.len() < min_bucket
            {
                last.extend(bucket);
            } else if bucket.len() < min_bucket
                && let Some(last) = merged.last_mut()
            {
                last.extend(bucket);
            } else {
                merged.push(bucket);
            }
        }
        buckets = merged;
    }
    if buckets.len() > instance_count {
        let mut kept: Vec<Vec<DocumentFinding>> = buckets.drain(..instance_count).collect();
        let last = kept.last_mut().expect("instance_count > 0");
        for extra in buckets {
            last.extend(extra);
        }
        buckets = kept;
    }
    while buckets.len() < instance_count {
        let Some((index, size)) = buckets
            .iter()
            .enumerate()
            .filter(|(_, bucket)| bucket.len() >= min_bucket.saturating_mul(2).max(2))
            .max_by_key(|(_, bucket)| bucket.len())
            .map(|(index, bucket)| (index, bucket.len()))
        else {
            break;
        };
        let bucket = &mut buckets[index];
        let mid = size / 2;
        let tail = bucket.split_off(mid);
        buckets.insert(index + 1, tail);
    }
    while buckets.len() < instance_count {
        buckets.push(Vec::new());
    }
    buckets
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
        SlotKind::Explanation => matches!(finding, SlotKind::Explanation),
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

fn flush_paragraph(paragraph: &mut Vec<String>, blocks: &mut Vec<String>) -> Result<(), String> {
    if paragraph.is_empty() {
        return Ok(());
    }
    let mut sentences = paragraph.drain(..);
    let mut joined = sentences.next().expect("non-empty paragraph");
    for sentence in sentences {
        joined = template::instantiate(
            "doc_join",
            &BTreeMap::from([("left", joined), ("right", sentence)]),
        )?;
    }
    blocks.push(joined);
    Ok(())
}

fn sentence_text(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.ends_with(['.', '!', '?', ':', ';']) {
        trimmed.to_string()
    } else {
        format!("{trimmed}.")
    }
}

fn display_source(span: &str) -> String {
    match span.split_once('#') {
        Some((source, locator)) if !locator.is_empty() => {
            format!("{source} — {}", locator.replace(':', " "))
        }
        _ => span.to_string(),
    }
}

fn render_finding(
    atom: &str,
    finding: &DocumentFinding,
    sources: &mut Vec<String>,
    source_index: &mut BTreeMap<String, usize>,
) -> Result<String, String> {
    let template =
        template::get(atom).ok_or_else(|| format!("document atom `{atom}` is not declared"))?;
    let mut bindings = BTreeMap::new();
    let text_only = template.params.len() == 1 && template.params[0] == "text";
    let text = if text_only {
        finding.text.trim().to_string()
    } else {
        sentence_text(&finding.text)
    };
    bindings.insert("text", text);
    if template.params.contains(&"citation") {
        let span = finding
            .span
            .clone()
            .ok_or_else(|| format!("finding `{}` has no source span", finding.id))?;
        let number = match source_index.get(&span).copied() {
            Some(number) => number,
            None => {
                let number = sources.len() + 1;
                sources.push(span.clone());
                source_index.insert(span, number);
                number
            }
        };
        bindings.insert("citation", number.to_string());
    }
    let rendered = template::instantiate(atom, &bindings)?;
    Ok(rendered.trim_end_matches('\n').to_string())
}

/// Deterministically render a planned document from declared document atoms.
/// Prose slots in one instance form one readable paragraph; headings and
/// paragraph slots stay distinct blocks. Citations are compact inline markers
/// (`[1]`) with the numbered source list at the end of the document.
pub fn render_document(plan: &DocumentPlan) -> Result<String, String> {
    let mut blocks = Vec::new();
    let mut sources = Vec::new();
    let mut source_index = BTreeMap::new();
    let has_heading_slot = plan
        .form
        .slots
        .iter()
        .any(|slot| matches!(slot.kind, SlotKind::Section | SlotKind::Term));
    if !has_heading_slot && let Some(topic) = plan.demand.bindings.get("topic") {
        let label = topic
            .replace('_', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !label.is_empty() {
            let mut chars = label.chars();
            let title = match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => label,
            };
            let rendered = template::instantiate("doc_title", &BTreeMap::from([("text", title)]))?;
            blocks.push(rendered.trim_end_matches('\n').to_string());
        }
    }
    if plan.hypothetical {
        blocks.push("# Hypothetical outline".to_string());
    }
    let ordered = ordered_slots(&plan.form);
    for instance in &plan.instances {
        let mut paragraph: Vec<String> = Vec::new();
        for slot in &ordered {
            if instance.hypothetical.contains(&slot.name) {
                flush_paragraph(&mut paragraph, &mut blocks)?;
                let needed = target_count(slot, &plan.demand);
                for _ in 0..needed.max(1) {
                    blocks.push(format!("[Hypothetical: {}]", slot.name));
                }
                continue;
            }
            let Some(findings) = instance.slots.get(&slot.name) else {
                continue;
            };
            let atom = atom_for_slot(slot);
            let heading = matches!(slot.kind, SlotKind::Section | SlotKind::Term);
            let own_paragraph = matches!(slot.kind, SlotKind::Paragraph);
            for finding in findings {
                if heading || own_paragraph {
                    flush_paragraph(&mut paragraph, &mut blocks)?;
                    blocks.push(render_finding(
                        atom,
                        finding,
                        &mut sources,
                        &mut source_index,
                    )?);
                } else {
                    paragraph.push(render_finding(
                        atom,
                        finding,
                        &mut sources,
                        &mut source_index,
                    )?);
                }
            }
        }
        flush_paragraph(&mut paragraph, &mut blocks)?;
    }
    if !sources.is_empty() {
        let heading = template::instantiate(
            "doc_heading",
            &BTreeMap::from([("text", "Sources".to_string())]),
        )?;
        let mut section = heading.trim_end_matches('\n').to_string();
        for (index, span) in sources.iter().enumerate() {
            let entry = template::instantiate(
                "doc_source_entry",
                &BTreeMap::from([
                    ("number", (index + 1).to_string()),
                    ("citation", display_source(span)),
                ]),
            )?;
            section.push('\n');
            section.push_str(entry.trim_end_matches('\n'));
        }
        blocks.push(section);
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
    pub sources: usize,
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
            "sources": self.sources,
            "missing": self.missing,
            "extra": self.extra,
            "ungrounded": self.ungrounded,
            "hypothetical": self.hypothetical,
            "order_ok": self.order_ok,
            "ok": self.ok,
        })
    }
}

#[derive(Clone, Debug)]
struct ProseSlot {
    name: String,
    target: usize,
    required: bool,
    grounded: bool,
}

#[derive(Clone, Debug)]
enum ExpectedItem {
    Heading {
        slot: String,
        min: usize,
        max: usize,
        grounded: bool,
    },
    Paragraph {
        slot: String,
        min: usize,
        max: usize,
        grounded: bool,
    },
    Prose {
        slots: Vec<ProseSlot>,
        min: usize,
        max: usize,
        grounded: bool,
    },
}

fn flush_prose(items: &mut Vec<ExpectedItem>, prose: &mut Vec<ProseSlot>) {
    if prose.is_empty() {
        return;
    }
    let slots = std::mem::take(prose);
    let min = slots
        .iter()
        .filter(|slot| slot.required)
        .map(|slot| slot.target)
        .sum();
    let max = slots.iter().map(|slot| slot.target).sum();
    let grounded = slots.iter().any(|slot| slot.grounded);
    items.push(ExpectedItem::Prose {
        slots,
        min,
        max,
        grounded,
    });
}

fn expected_items(form: &FormSpec, demand: &FormDemand) -> Vec<ExpectedItem> {
    let mut items = Vec::new();
    let mut prose = Vec::new();
    for slot in ordered_slots(form) {
        let target = target_count(&slot, demand);
        if target == 0 {
            continue;
        }
        let min = if slot.required { target } else { 0 };
        let max = target;
        let grounded = slot.grounding != Grounding::None;
        match slot.kind {
            SlotKind::Section | SlotKind::Term => {
                flush_prose(&mut items, &mut prose);
                items.push(ExpectedItem::Heading {
                    slot: slot.name,
                    min,
                    max,
                    grounded,
                });
            }
            SlotKind::Paragraph => {
                flush_prose(&mut items, &mut prose);
                items.push(ExpectedItem::Paragraph {
                    slot: slot.name,
                    min,
                    max,
                    grounded,
                });
            }
            _ => prose.push(ProseSlot {
                name: slot.name,
                target,
                required: slot.required,
                grounded,
            }),
        }
    }
    flush_prose(&mut items, &mut prose);
    items
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum BodyBlock {
    Heading,
    Title,
    Prose(String),
}

fn source_entries(block: &str, order_ok: &mut bool) -> Option<Vec<String>> {
    let mut lines = block.lines();
    if lines.next()?.trim() != "## Sources" {
        return None;
    }
    let mut entries = Vec::new();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((number, rest)) = line.split_once(". ") else {
            *order_ok = false;
            continue;
        };
        let expected = entries.len() + 1;
        if number.trim().parse::<usize>().ok() != Some(expected) || rest.trim().is_empty() {
            *order_ok = false;
        }
        entries.push(rest.trim().to_string());
    }
    Some(entries)
}

/// Scan compact citation markers (`[1]`, `[unattested]`) and count total
/// markers and invalid/unresolved ones.
fn citation_scan(text: &str, sources: &[String]) -> (usize, usize) {
    let bytes = text.as_bytes();
    let mut total = 0usize;
    let mut invalid = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'[' {
            index += 1;
            continue;
        }
        let Some(close) = text[index + 1..].find(']') else {
            break;
        };
        let content = text[index + 1..index + 1 + close].trim();
        if !content.is_empty() && content.chars().all(|ch| ch.is_ascii_digit()) {
            total += 1;
            let number = content.parse::<usize>().unwrap_or(0);
            if number == 0 || number > sources.len() || sources[number - 1].trim().is_empty() {
                invalid += 1;
            }
            index += close + 2;
            continue;
        }
        if content == "unattested" {
            total += 1;
            invalid += 1;
            index += close + 2;
            continue;
        }
        index += 1;
    }
    (total, invalid)
}

/// Parse rendered text back against the planned form and expected slot counts.
pub fn parse_document(
    text: &str,
    form: &FormSpec,
    demand: &FormDemand,
    expected_instances: usize,
) -> ParseReceipt {
    let mut order_ok = true;
    let raw_blocks: Vec<&str> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|block| !block.is_empty() && !block.starts_with("# Hypothetical outline"))
        .collect();
    let mut end = raw_blocks.len();
    let mut sources = Vec::new();
    if let Some(last) = raw_blocks.last()
        && last.trim_start().starts_with("## Sources")
    {
        end -= 1;
        sources = source_entries(last, &mut order_ok).unwrap_or_default();
    }
    let mut body = Vec::new();
    let mut hypothetical = Vec::new();
    for block in &raw_blocks[..end] {
        let block = block.trim();
        if let Some(slot) = block
            .strip_prefix("[Hypothetical: ")
            .and_then(|rest| rest.strip_suffix(']'))
        {
            let slot = slot.trim();
            if form.slot(slot).is_none() {
                order_ok = false;
            }
            hypothetical.push(slot.to_string());
        } else if block.starts_with("## ") {
            body.push(BodyBlock::Heading);
        } else if block.starts_with("# ") {
            body.push(BodyBlock::Title);
        } else {
            body.push(BodyBlock::Prose(block.to_string()));
        }
    }
    let mut receipt = ParseReceipt {
        form: form.id.clone(),
        sources: sources.len(),
        hypothetical,
        order_ok,
        ..Default::default()
    };
    let items = expected_items(form, demand);
    let slot_count_bound = form
        .slots
        .iter()
        .any(|slot| demand.cardinalities.contains_key(&slot.name));
    let instance_count = if slot_count_bound {
        1
    } else {
        expected_instances.max(1)
    };
    let has_heading_slot = form
        .slots
        .iter()
        .any(|slot| matches!(slot.kind, SlotKind::Section | SlotKind::Term));
    let mut cursor = 0usize;
    if !has_heading_slot && matches!(body.first(), Some(BodyBlock::Title)) {
        cursor = 1;
    }
    for _ in 0..instance_count {
        for item in &items {
            match item {
                ExpectedItem::Heading {
                    slot,
                    min,
                    max,
                    grounded,
                } => {
                    let mut consumed = 0usize;
                    while cursor < body.len()
                        && consumed < *max
                        && matches!(body[cursor], BodyBlock::Heading)
                    {
                        consumed += 1;
                        cursor += 1;
                    }
                    if consumed > 0 {
                        *receipt.slots.entry(slot.clone()).or_insert(0) += consumed;
                        if *grounded {
                            receipt.ungrounded += consumed;
                        }
                    }
                    if consumed < *min {
                        receipt.missing.push(slot.clone());
                    }
                }
                ExpectedItem::Paragraph {
                    slot,
                    min,
                    max,
                    grounded,
                } => {
                    let mut consumed = 0usize;
                    while cursor < body.len() && consumed < *max {
                        let BodyBlock::Prose(block) = &body[cursor] else {
                            break;
                        };
                        let (total, invalid) = citation_scan(block, &sources);
                        if *grounded {
                            if total == 0 {
                                receipt.ungrounded += 1;
                            } else {
                                receipt.ungrounded += invalid;
                            }
                        } else {
                            receipt.ungrounded += invalid;
                        }
                        if total > 1 {
                            receipt.order_ok = false;
                        }
                        consumed += 1;
                        cursor += 1;
                    }
                    if consumed > 0 {
                        *receipt.slots.entry(slot.clone()).or_insert(0) += consumed;
                    }
                    if consumed < *min {
                        receipt.missing.push(slot.clone());
                    }
                }
                ExpectedItem::Prose {
                    slots,
                    min,
                    max,
                    grounded,
                } => {
                    let mut total = 0usize;
                    let mut invalid = 0usize;
                    let mut consumed_block = false;
                    if cursor < body.len()
                        && let BodyBlock::Prose(block) = &body[cursor]
                    {
                        let (tokens, bad) = citation_scan(block, &sources);
                        if *min > 0 || (tokens > 0 && tokens <= *max) {
                            total = tokens;
                            invalid = bad;
                            consumed_block = true;
                            cursor += 1;
                        }
                    }
                    if *grounded {
                        if consumed_block && total == 0 {
                            receipt.ungrounded += 1;
                        } else {
                            receipt.ungrounded += invalid;
                        }
                    } else {
                        receipt.ungrounded += invalid;
                    }
                    if total > *max {
                        receipt.extra += total - *max;
                        receipt.order_ok = false;
                    }
                    let mut remaining = total.min(*max);
                    for slot in slots.iter().filter(|slot| slot.required) {
                        let take = remaining.min(slot.target);
                        remaining -= take;
                        if take > 0 {
                            *receipt.slots.entry(slot.name.clone()).or_insert(0) += take;
                        }
                        if take < slot.target {
                            receipt.missing.push(slot.name.clone());
                        }
                    }
                    for slot in slots.iter().filter(|slot| !slot.required) {
                        let take = remaining.min(slot.target);
                        remaining -= take;
                        if take > 0 {
                            *receipt.slots.entry(slot.name.clone()).or_insert(0) += take;
                        }
                    }
                }
            }
        }
    }
    if cursor < body.len() {
        receipt.extra += body.len() - cursor;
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
        let does = parse_writing_goal("What does a kidney do in 3 paragraphs?").expect("goal");
        assert_eq!(does.shape.as_deref(), Some("paragraph"));
        assert_eq!(does.count, Some(3));
        assert_eq!(does.topic.as_deref(), Some("a kidney"));
        assert_eq!(
            question_without_writing_shape("What does a kidney do in 3 paragraphs?").as_deref(),
            Some("What does a kidney do?")
        );
        assert!(
            question_without_writing_shape("generate 4 paragraphs about Clifford math").is_none()
        );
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
        assert!(text.contains("## Sources"), "{text}");
        assert!(!text.contains("Evidence:"), "{text}");
        let receipt = parse_document(&text, &plan.form, &plan.demand, 4);
        assert!(receipt.ok, "{receipt:?}\n{text}");
        assert_eq!(receipt.slots.get("claim"), Some(&4));
        assert_eq!(receipt.slots.get("evidence"), Some(&4));
        assert_eq!(receipt.sources, 8);
        let unresolved = text.replace("[1]", "[99]");
        let bad = parse_document(&unresolved, &plan.form, &plan.demand, 4);
        assert!(!bad.ok && bad.ungrounded > 0, "{bad:?}\n{unresolved}");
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
        let mutated = format!("## {}", text.trim_start());
        let bad = parse_document(&mutated, &plan.form, &plan.demand, 1);
        assert!(!bad.ok, "{bad:?}");
        assert!(!bad.order_ok || bad.ungrounded > 0 || !bad.missing.is_empty());
    }

    #[test]
    fn clusters_group_paragraphs_and_optional_explanation_does_not_take_claims() {
        let catalog = catalog();
        let goal = PlanGoal::new("generate")
            .shape("paragraph")
            .topic("t")
            .count(3);
        let findings = vec![
            DocumentFinding::claim("a1", "t", "Alpha definition.", "s:1").in_cluster("alpha"),
            DocumentFinding::claim("a2", "t", "Alpha detail.", "s:2").in_cluster("alpha"),
            DocumentFinding::claim("b1", "t", "Beta lead.", "s:3").in_cluster("beta"),
            DocumentFinding::evidence("b2", "t", "Beta support.", "s:4").in_cluster("beta"),
            DocumentFinding::claim("c1", "t", "Gamma claim.", "s:5").in_cluster("gamma"),
            DocumentFinding::evidence("c2", "t", "Gamma evidence.", "s:6").in_cluster("gamma"),
            DocumentFinding::claim("extra", "t", "Unused extra claim.", "s:7").in_cluster("gamma"),
        ];
        let plan = plan_document(&goal, &catalog, &findings).expect("clustered plan");
        assert_eq!(plan.instances.len(), 3);
        let texts: Vec<Vec<String>> = plan
            .instances
            .iter()
            .map(|instance| {
                instance
                    .slots
                    .values()
                    .flatten()
                    .map(|finding| finding.text.clone())
                    .collect()
            })
            .collect();
        assert_eq!(texts[0], vec!["Alpha definition.", "Alpha detail."]);
        assert_eq!(texts[1], vec!["Beta lead.", "Beta support."]);
        assert_eq!(texts[2], vec!["Gamma claim.", "Gamma evidence."]);
        assert!(
            plan.instances
                .iter()
                .all(|instance| !instance.slots.contains_key("explanation"))
        );
        let text = render_document(&plan).expect("render");
        let receipt = parse_document(&text, &plan.form, &plan.demand, 3);
        assert!(receipt.ok, "{receipt:?}\n{text}");
        assert!(!text.contains("Unused extra claim"), "{text}");
    }
}
