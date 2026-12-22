//! Grounded writing requests: parse a shape goal, compile the guide/catalog,
//! resolve attested findings, plan from those findings, render deterministically
//! through the shared document atoms, and parse the result back.

use crate::form_document_ground::{ResolvedDocumentTopic, resolve_document_topic};
use crate::form_model;
use rheo_reason::form_document::{
    parse_document, parse_writing_goal, plan_document, render_document,
};
use rheo_reason::form_style::{check_poem_style, render_poem};
use serde_json::{Value, json};
use std::path::Path;

pub struct WritingOutcome {
    pub report: Value,
    pub text: String,
    pub ok: bool,
}

fn is_explicit_writing_cue(question: &str) -> bool {
    let lower = question.trim().to_ascii_lowercase();
    ["generate ", "write ", "draft "]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

/// Resolve a requested writing shape to a supported learned document form
/// (`procedure` -> `doc_procedure`) when no authored form owns the name.
fn learned_document_shape(
    compiled: &form_model::CompiledFormModel,
    requested: &str,
) -> Option<String> {
    let id = format!("doc_{requested}");
    let mut forms: Vec<&rheo_reason::form_spec::FormSpec> = compiled
        .catalog
        .learned
        .iter()
        .filter(|form| form.scheme == rheo_reason::form_spec::FormScheme::Document && form.id == id)
        .collect();
    forms.sort_by(|left, right| {
        right
            .provenance
            .sources
            .len()
            .cmp(&left.provenance.sources.len())
            .then_with(|| left.id.cmp(&right.id))
    });
    forms.first().map(|form| form.id.clone())
}

fn guide_label(id: &str) -> String {
    Path::new(id)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| id.to_string())
}

fn record_writing_outcome(
    model_dir: &Path,
    question: &str,
    status: &str,
    witness: &str,
    shape: Option<&str>,
    revision_target: Option<&str>,
) {
    let mut draft = crate::outcome::OutcomeDraft::new("document", question, status, witness)
        .with_artifacts(vec![format!("shape:{}", shape.unwrap_or("unknown"))]);
    if let Some(shape) = shape {
        draft = draft.with_forms(vec![shape.to_string()]);
    }
    if let Some(target) = revision_target {
        draft = draft.with_revision_targets(vec![target.to_string()]);
    }
    let _ = crate::outcome::record_outcome(Some(model_dir), draft);
}

#[allow(clippy::too_many_arguments)]
fn refusal(
    reason_code: &str,
    reason: String,
    shape: &str,
    topic: &str,
    compiled: &form_model::CompiledFormModel,
    snapshot_digest: &str,
    model_dir: &Path,
    question: &str,
    revision_target: Option<&str>,
) -> WritingOutcome {
    let witness = format!(
        "writing_refusal:{reason_code}:{}",
        crate::learn::short_digest(&reason)
    );
    record_writing_outcome(
        model_dir,
        question,
        "refused",
        &witness,
        Some(shape),
        revision_target,
    );
    let report = json!({
        "status": "refused",
        "reason_code": reason_code,
        "reason": reason,
        "shape": shape,
        "topic": topic,
        "model_snapshot": snapshot_digest,
        "catalog_digest": compiled.catalog.digest(),
        "guide_digests": compiled.catalog.guide_digests,
    });
    let guides: Vec<String> = compiled
        .catalog
        .guide_digests
        .iter()
        .map(|(id, digest)| format!("{}={digest}", guide_label(id)))
        .collect();
    let text = format!(
        "refused: {reason}\nshape: {shape}\ntopic: {topic}\nreceipt: catalog_digest={} guides={} model_snapshot={snapshot_digest}\n",
        compiled.catalog_digest(),
        guides.join(",")
    );
    WritingOutcome {
        report,
        text,
        ok: false,
    }
}

/// Every readable text resource in the global library, with its exact source
/// key. The service and CLI share this loader so a writing citation names the
/// same document on both surfaces.
pub fn library_documents() -> Vec<crate::finding::LibraryDocument> {
    let Ok(inputs) = crate::learn::library_inputs() else {
        return Vec::new();
    };
    inputs
        .into_iter()
        .filter_map(|input| {
            let text = input.content.ok()?;
            let source_hash = crate::learn::short_digest(&text);
            Some(crate::finding::LibraryDocument {
                source: input.key,
                source_hash,
                text,
            })
        })
        .collect()
}

/// Fast pre-route check: decides whether a normalized prompt should enter
/// `write_document()` at all. Explicit `write`/`generate`/`draft` cues always
/// enter; trailing-shape questions (`What does X do in 3 paragraphs?`) enter
/// only when the cached domain model actually has a matching topic finding.
pub fn should_enter_writing(
    prompt: &crate::holon_router::NormalizedPrompt,
    explicit_model: Option<&Path>,
) -> bool {
    if prompt.requested_shape.is_none() {
        return false;
    }
    if prompt.explicit_writing {
        return true;
    }
    let Some(goal) = rheo_reason::form_document::parse_writing_goal(&prompt.raw) else {
        return false;
    };
    let Some(topic) = goal
        .topic
        .as_deref()
        .filter(|topic| !topic.trim().is_empty())
    else {
        return false;
    };
    let Ok(snapshot) = form_model::load_snapshot(explicit_model) else {
        return false;
    };
    let Some(model) = snapshot.domain_model.as_ref() else {
        return false;
    };
    resolve_document_topic(model, topic, &[]).matched
}

/// Resolve and plan one writing request. `Ok(None)` means the question is not a
/// writing request (or names a shape only when no writing cue was given).
pub fn write_document(
    question: &str,
    explicit_model: Option<&Path>,
    include_library: bool,
) -> Result<Option<WritingOutcome>, String> {
    let Some(mut goal) = parse_writing_goal(question) else {
        return Ok(None);
    };
    let requested_shape = goal
        .shape
        .clone()
        .ok_or_else(|| "writing goal has no shape".to_string())?;
    let topic = goal.topic.clone().unwrap_or_default();
    let snapshot = form_model::load_snapshot(explicit_model)?;
    let model_dir = snapshot.dir.clone();
    let form_model::CompiledModelSnapshot {
        compiled,
        snapshot_digest,
        domain_model,
        ..
    } = snapshot;
    let shape = if compiled.catalog.find(&requested_shape).is_some() {
        requested_shape
    } else if let Some(learned) = learned_document_shape(&compiled, &requested_shape) {
        goal = goal.shape(learned.clone());
        learned
    } else {
        requested_shape
    };
    if compiled.catalog.find(&shape).is_none() {
        if is_explicit_writing_cue(question) {
            return Ok(Some(refusal(
                "missing_shape",
                format!("missing shape `{shape}`: no guide form declares it"),
                &shape,
                &topic,
                &compiled,
                &snapshot_digest,
                &model_dir,
                question,
                None,
            )));
        }
        return Ok(None);
    }
    let documents = if include_library {
        library_documents()
    } else {
        Vec::new()
    };
    let resolved = match domain_model {
        Some(model) => resolve_document_topic(&model, &topic, &documents),
        None => ResolvedDocumentTopic {
            query: topic.clone(),
            canonical: topic.to_ascii_lowercase().replace(' ', "_"),
            label: topic.clone(),
            matched: false,
            findings: Vec::new(),
        },
    };
    if !resolved.matched {
        return Ok(Some(refusal(
            "unknown_topic",
            format!("unknown topic `{topic}`: no attested finding or alias matches"),
            &shape,
            &topic,
            &compiled,
            &snapshot_digest,
            &model_dir,
            question,
            None,
        )));
    }
    let goal = goal.topic(resolved.canonical.clone());
    let plan = match plan_document(&goal, &compiled.catalog, &resolved.findings) {
        Ok(plan) => plan,
        Err(reason) => {
            let code = if reason.contains("missing required slot") {
                "missing_slot"
            } else {
                "plan_refused"
            };
            return Ok(Some(refusal(
                code,
                reason,
                &shape,
                &resolved.canonical,
                &compiled,
                &snapshot_digest,
                &model_dir,
                question,
                None,
            )));
        }
    };
    let poem_style = plan.form.styles.contains_key("rhyme")
        || plan.form.styles.contains_key("stanza_lines")
        || plan.form.styles.contains_key("lines");
    let (text, parse_value, style_value) = if poem_style {
        let text = match render_poem(&plan) {
            Ok(text) => text,
            Err(reason) => {
                return Ok(Some(refusal(
                    "style_refused",
                    reason,
                    &shape,
                    &resolved.canonical,
                    &compiled,
                    &snapshot_digest,
                    &model_dir,
                    question,
                    Some(&plan.form.id),
                )));
            }
        };
        let style = check_poem_style(&text, &plan.form);
        if !style.ok {
            return Ok(Some(refusal(
                "style_violation",
                style.violations.join("; "),
                &shape,
                &resolved.canonical,
                &compiled,
                &snapshot_digest,
                &model_dir,
                question,
                Some(&plan.form.id),
            )));
        }
        let parse = json!({
            "form": plan.form.id,
            "ok": style.ok,
            "style": style.to_json(),
        });
        (text, parse, style.to_json())
    } else {
        let text = match render_document(&plan) {
            Ok(text) => text,
            Err(reason) => {
                return Ok(Some(refusal(
                    "render_refused",
                    reason,
                    &shape,
                    &resolved.canonical,
                    &compiled,
                    &snapshot_digest,
                    &model_dir,
                    question,
                    Some(&plan.form.id),
                )));
            }
        };
        let parse = parse_document(&text, &plan.form, &plan.demand, plan.instances.len());
        if !parse.ok {
            return Ok(Some(refusal(
                "parse_back_failed",
                format!("rendered output did not parse back as `{shape}`: {parse:?}"),
                &shape,
                &resolved.canonical,
                &compiled,
                &snapshot_digest,
                &model_dir,
                question,
                Some(&plan.form.id),
            )));
        }
        (text, parse.to_json(), Value::Null)
    };
    let guides: Vec<String> = compiled
        .catalog
        .guide_digests
        .iter()
        .map(|(id, digest)| format!("{}={digest}", guide_label(id)))
        .collect();
    let parse_ok = parse_value
        .get("ok")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let receipt = format!(
        "shape={} · instances={} · parse_ok={} · findings={} · catalog={} · guide={} · model_snapshot={snapshot_digest}",
        plan.form.id,
        plan.instances.len(),
        parse_ok,
        resolved.findings.len(),
        compiled.catalog_digest(),
        guides.join(",")
    );
    let report = json!({
        "status": "ok",
        "shape": plan.form.id,
        "topic": resolved.canonical,
        "topic_label": resolved.label,
        "instances": plan.instances.len(),
        "answer": text,
        "parse": parse_value,
        "style": style_value,
        "findings": resolved.findings.len(),
        "model_snapshot": snapshot_digest,
        "catalog_digest": compiled.catalog_digest(),
        "guide_digests": compiled.catalog.guide_digests,
        "meta": {
            "shape": plan.form.id,
            "instances": plan.instances.len(),
            "parse_ok": parse_ok,
            "findings": resolved.findings.len(),
            "model_snapshot": snapshot_digest,
            "catalog_digest": compiled.catalog_digest(),
            "guide_digests": compiled.catalog.guide_digests,
            "receipt": receipt,
        },
    });
    let text_out = format!("{}\n\n---\n{}\n", text.trim_end(), receipt);
    record_writing_outcome(
        &model_dir,
        question,
        "verified",
        &format!(
            "writing:{}:{}:parse_ok={parse_ok}",
            plan.form.id,
            crate::learn::short_digest(&text)
        ),
        Some(&plan.form.id),
        None,
    );
    Ok(Some(WritingOutcome {
        report,
        text: text_out,
        ok: true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        Concept, DOMAIN_TIER_INFERRED, DomainFact, DomainLaw, DomainModel, DomainProvenance,
        DomainRecord, DomainRelation, DomainScope,
    };
    use std::fs;
    use std::path::PathBuf;

    const GUIDE: &str = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: explanation optional
requires: claim.required
order: claim -> evidence -> explanation
grounding: claim => finding; span => source-span
renderer: paragraph_default
```
"#;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-writing-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn test_pack(
        concepts: &[Concept],
        laws: &[DomainLaw],
        facts: &[DomainFact],
        provenance: &DomainProvenance,
    ) -> (String, u64) {
        use rheo_reason::domain_pack::{
            DomainPack, Fact as PackFact, PackParts, Relation as PackRelation, RuleDecl,
            Term as PackTerm,
        };
        let span = format!("{}:{}", provenance.source, provenance.locator);
        let terms: Vec<PackTerm> = concepts
            .iter()
            .map(|concept| PackTerm {
                name: concept.name.clone(),
                kind: concept.kind.clone(),
                span: span.clone(),
            })
            .collect();
        let relations: Vec<PackRelation> = [
            "has_component",
            "specializes",
            "vector",
            "element_of",
            "square_law",
        ]
        .iter()
        .map(|name| PackRelation {
            name: (*name).to_string(),
            arity: if *name == "vector" || *name == "square_law" {
                1
            } else {
                2
            },
            span: span.clone(),
        })
        .collect();
        let pack_facts: Vec<PackFact> = facts
            .iter()
            .map(|fact| PackFact {
                pred: fact.pred.clone(),
                args: fact.args.clone(),
                span: span.clone(),
            })
            .collect();
        let rules: Vec<RuleDecl> = laws
            .iter()
            .map(|law| RuleDecl {
                text: law.formula.clone(),
                span: span.clone(),
                premise: String::new(),
                conclusion: String::new(),
            })
            .collect();
        let pack = DomainPack::compile_parts(
            "domain-clifford_algebra",
            &PackParts {
                terms: &terms,
                relations: &relations,
                facts: &pack_facts,
                rules: &rules,
                ..PackParts::default()
            },
        )
        .expect("test pack");
        (pack.to_text(), pack.hash)
    }

    fn model() -> DomainModel {
        let provenance = DomainProvenance {
            source: "blessed:clifford-algebra".to_string(),
            source_hash: "hash-model".to_string(),
            kind: "blessed".to_string(),
            locator: "pack:1".to_string(),
            license: "curated".to_string(),
        };
        let concepts = vec![
            Concept {
                name: "clifford_algebra".to_string(),
                kind: "algebraic_structure".to_string(),
            },
            Concept {
                name: "carrier".to_string(),
                kind: "vector_space".to_string(),
            },
            Concept {
                name: "quadratic_form".to_string(),
                kind: "quadratic_form".to_string(),
            },
            Concept {
                name: "scalar".to_string(),
                kind: "field".to_string(),
            },
            Concept {
                name: "vector".to_string(),
                kind: "type".to_string(),
            },
        ];
        let relations = vec![
            DomainRelation {
                kind: "has_component".to_string(),
                from: "clifford_algebra".to_string(),
                to: "carrier".to_string(),
            },
            DomainRelation {
                kind: "has_component".to_string(),
                from: "clifford_algebra".to_string(),
                to: "quadratic_form".to_string(),
            },
            DomainRelation {
                kind: "specializes".to_string(),
                from: "clifford_algebra".to_string(),
                to: "algebraic_structure".to_string(),
            },
        ];
        let laws = vec![DomainLaw {
            name: "square_law".to_string(),
            formula: "square_law(?x) :- vector(?x), element_of(?x, carrier)".to_string(),
            kind: "rule".to_string(),
        }];
        let facts = vec![
            DomainFact {
                pred: "vector".to_string(),
                args: vec!["v".to_string()],
            },
            DomainFact {
                pred: "element_of".to_string(),
                args: vec!["v".to_string(), "carrier".to_string()],
            },
        ];
        let (pack_text, pack_hash) = test_pack(&concepts, &laws, &facts, &provenance);
        let mut record = DomainRecord {
            id: String::new(),
            name: "clifford_algebra".to_string(),
            display: "clifford algebra".to_string(),
            kind: "algebraic_structure".to_string(),
            concepts,
            signatures: Vec::new(),
            laws,
            relations,
            facts,
            pack_name: "domain-clifford_algebra".to_string(),
            pack_text,
            pack_hash,
            tier: DOMAIN_TIER_INFERRED.to_string(),
            scope: DomainScope::Shared,
            provenance: vec![provenance],
            licensed_quotes: Vec::new(),
            admission: None,
            expectation_id: "expectation_1".to_string(),
            receipt_id: "receipt_1".to_string(),
        };
        record.id = record.compute_id();
        let mut model = DomainModel::empty();
        model.domains.push(record);
        model.normalize();
        model.model_id = model.compute_id();
        model
    }

    fn model_dir() -> PathBuf {
        let dir = scratch("model");
        fs::write(dir.join("writing-guide.md"), GUIDE).unwrap();
        let model = model();
        fs::write(
            dir.join("domain-model.rheom"),
            serde_json::to_string_pretty(&model).unwrap(),
        )
        .unwrap();
        dir
    }

    #[test]
    fn should_enter_writing_gates_trailing_shape_questions_by_domain_match() {
        let dir = model_dir();
        let clifford =
            crate::holon_router::NormalizedPrompt::parse("what is Clifford math in 3 paragraphs");
        assert!(should_enter_writing(&clifford, Some(&dir)));
        let kidney =
            crate::holon_router::NormalizedPrompt::parse("What does a kidney do in 3 paragraphs?");
        assert!(!should_enter_writing(&kidney, Some(&dir)));
        let explicit = crate::holon_router::NormalizedPrompt::parse("write a poem about kidney");
        assert!(should_enter_writing(&explicit, Some(&dir)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn writing_route_answers_and_refuses_through_the_shared_planner() {
        let dir = model_dir();
        let outcome = write_document("what is Clifford math in 3 paragraphs", Some(&dir), false)
            .expect("write")
            .expect("writing route");
        assert!(outcome.ok, "{}", outcome.report);
        assert_eq!(outcome.report["status"], "ok");
        assert_eq!(outcome.report["shape"], "paragraph");
        assert_eq!(outcome.report["instances"], 3);
        assert_eq!(outcome.report["parse"]["ok"], true);
        assert_eq!(outcome.report["meta"]["parse_ok"], true);
        assert!(
            outcome
                .text
                .contains("\n---\nshape=paragraph · instances=3 · parse_ok=true")
        );
        let answer = outcome.report["answer"].as_str().unwrap();
        assert!(answer.contains("## Sources"), "{answer}");
        assert!(
            answer.contains("blessed:clifford-algebra — pack 1"),
            "{answer}"
        );
        assert!(answer.contains(" [1]"), "{answer}");
        assert!(!answer.contains("Evidence:"), "{answer}");
        let definition = answer
            .find("Clifford algebra is an algebraic structure with components")
            .expect("definition sentence");
        let rule = answer.find("For every vector x").expect("rule sentence");
        let term = answer
            .find("Carrier is a vector space.")
            .expect("term sentence");
        assert!(definition < rule && rule < term, "{answer}");
        assert!(
            !outcome.report["catalog_digest"]
                .as_str()
                .unwrap()
                .is_empty()
        );
        assert!(outcome.report["guide_digests"].is_object());
        let snapshot = form_model::load_snapshot(Some(&dir)).expect("writing model snapshot");
        assert_eq!(outcome.report["model_snapshot"], snapshot.snapshot_digest);
        assert_eq!(
            outcome.report["meta"]["model_snapshot"],
            snapshot.snapshot_digest
        );

        let too_many = write_document("what is Clifford math in 99 paragraphs", Some(&dir), false)
            .expect("write")
            .expect("writing route");
        assert!(!too_many.ok);
        assert_eq!(too_many.report["reason_code"], "missing_slot");
        assert!(
            too_many.report["reason"]
                .as_str()
                .unwrap()
                .contains("missing required slot")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_document_write_records_one_movement_outcome() {
        let dir = model_dir();
        crate::ledger::save(&dir, &crate::ledger::LearningLedger::default()).unwrap();
        let outcome = write_document("what is Clifford math in 2 paragraphs", Some(&dir), false)
            .expect("write")
            .expect("writing route");
        assert!(outcome.ok, "{}", outcome.report);
        let outcome = write_document("what is Clifford math in 2 paragraphs", Some(&dir), false)
            .expect("write replay")
            .expect("writing route replay");
        assert!(outcome.ok, "{}", outcome.report);
        let ledger = crate::ledger::load(&dir).unwrap().unwrap();
        let outcomes = ledger.outcomes();
        assert_eq!(outcomes.len(), 1, "{outcomes:?}");
        assert_eq!(outcomes[0].act, "document");
        assert_eq!(outcomes[0].status, "verified");
        assert!(
            outcomes[0]
                .active_forms
                .iter()
                .any(|form| form == "paragraph")
        );
        assert!(outcomes[0].witness.starts_with("writing:"));
        assert!(outcomes[0].snapshot_digest.is_some());
        let snapshot = form_model::load_snapshot(Some(&dir)).unwrap();
        let report = crate::form_movement::movement_report(&snapshot).unwrap();
        assert_eq!(report.outcomes, 1);
        assert_eq!(report.outcomes_by_act.get("document"), Some(&1));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn learned_document_shape_resolves_to_a_doc_form_and_writes() {
        let dir = model_dir();
        let draft = crate::form_blocks::extract(
            "# Procedure\n\n1. Read the input value.\n2. Return the output.\n",
        )
        .into_iter()
        .find(|draft| draft.blocks == vec!["procedure"])
        .expect("procedure draft");
        let shape = crate::model::ShapeRecord::new(
            crate::form_blocks::DOCUMENT_SCHEME,
            draft.shape_slots(),
            draft.shape_pattern(),
            vec![crate::model::ShapeProvenance {
                source: "library:docs/procedure.md".to_string(),
                source_hash: "hash".to_string(),
                kind: "library".to_string(),
                locator: draft.locator,
            }],
        );
        let mut shape_model = crate::model::ShapeModel::empty();
        shape_model.upsert(shape);
        shape_model.normalize();
        shape_model.model_id = shape_model.compute_id();
        let manifest = crate::model::ShapeManifest {
            model_id: shape_model.model_id.clone(),
            ..Default::default()
        };
        crate::model::save(&dir, &shape_model, &manifest).unwrap();
        let outcome = write_document("write a procedure about Clifford math", Some(&dir), false)
            .expect("write")
            .expect("writing route");
        assert!(outcome.ok, "{}", outcome.report);
        assert_eq!(outcome.report["shape"], "doc_procedure");
        assert_eq!(outcome.report["parse"]["ok"], true);
        let answer = outcome.report["answer"].as_str().unwrap();
        assert!(answer.contains("Clifford algebra"), "{answer}");
        let _ = fs::remove_dir_all(&dir);
    }
}
