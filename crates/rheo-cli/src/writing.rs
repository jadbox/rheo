//! Grounded writing requests: parse a shape goal, compile the guide/catalog,
//! resolve attested findings, plan from those findings, render deterministically
//! through the shared document atoms, and parse the result back.

use rheo_host::domain::load_domain_model;
use rheo_host::form_document_ground::resolve_document_topic;
use rheo_host::form_model::{self, load_compiled};
use rheo_reason::form_document::{
    parse_document, parse_writing_goal, plan_document, render_document,
};
use rheo_reason::form_style::{check_poem_style, render_poem};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VALUE_FLAGS: &[&str] = &[
    "--root",
    "--profile",
    "--limit",
    "--cache-dir",
    "--lexicon",
    "--through-page",
    "--through-scope",
    "--as-of",
    "--chapter",
    "--section",
    "--pages",
    "--against",
    "--cert",
    "--what-if",
    "--roster",
    "--states",
    "--scope-tag",
    "--retract",
    "--query-atom",
    "--test",
    "--answer-cert",
    "--constants",
    "--map",
    "--top",
];

struct ParsedWriteArgs {
    question: String,
    json: bool,
    model_dir: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Option<ParsedWriteArgs> {
    let mut json = false;
    let mut model_dir = None;
    let mut parts = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--json" {
            json = true;
            index += 1;
        } else if arg == "--model-dir" {
            model_dir = Some(PathBuf::from(args.get(index + 1)?));
            index += 2;
        } else if arg == "-p" || arg == "--question" {
            parts.push(args.get(index + 1)?.clone());
            index += 2;
        } else if VALUE_FLAGS.contains(&arg) {
            index += 2;
        } else if arg.starts_with('-') {
            return None;
        } else {
            parts.push(arg.to_string());
            index += 1;
        }
    }
    if parts.is_empty() {
        return None;
    }
    // A named document is the normal reader path; writing goals are bare
    // questions over the shared model/library findings.
    if parts.len() > 1
        && parts.len() <= 2
        && (Path::new(&parts[0]).exists()
            || parts[0].contains('/')
            || Path::new(&parts[0]).extension().is_some())
    {
        return None;
    }
    if parts.len() == 1 && Path::new(&parts[0]).exists() {
        return None;
    }
    Some(ParsedWriteArgs {
        question: parts.join(" "),
        json,
        model_dir,
    })
}

pub(crate) struct WritingOutcome {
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

fn refusal(
    reason_code: &str,
    reason: String,
    shape: &str,
    topic: &str,
    compiled: &form_model::CompiledFormModel,
) -> WritingOutcome {
    let report = json!({
        "status": "refused",
        "reason_code": reason_code,
        "reason": reason,
        "shape": shape,
        "topic": topic,
        "catalog_digest": compiled.catalog.digest(),
        "guide_digests": compiled.catalog.guide_digests,
    });
    let guides: Vec<String> = compiled
        .catalog
        .guide_digests
        .iter()
        .map(|(id, digest)| format!("{id}={digest}"))
        .collect();
    let text = format!(
        "refused: {reason}\nshape: {shape}\ntopic: {topic}\nreceipt: catalog_digest={} guides={}\n",
        compiled.catalog_digest(),
        guides.join(",")
    );
    WritingOutcome {
        report,
        text,
        ok: false,
    }
}

/// Resolve and plan one writing request. `Ok(None)` means the question is not a
/// writing request (or names a shape only when no writing cue was given).
pub(crate) fn write_document(
    question: &str,
    explicit_model: Option<&Path>,
) -> Result<Option<WritingOutcome>, String> {
    let Some(goal) = parse_writing_goal(question) else {
        return Ok(None);
    };
    let shape = goal
        .shape
        .clone()
        .ok_or_else(|| "writing goal has no shape".to_string())?;
    let topic = goal.topic.clone().unwrap_or_default();
    let compiled = load_compiled(explicit_model)?;
    if compiled.catalog.find(&shape).is_none() {
        if is_explicit_writing_cue(question) {
            return Ok(Some(refusal(
                "missing_shape",
                format!("missing shape `{shape}`: no guide form declares it"),
                &shape,
                &topic,
                &compiled,
            )));
        }
        return Ok(None);
    }
    let dir = rheo_host::model::model_dir(explicit_model)?;
    let domain_model = load_domain_model(&dir)?;
    let documents = if crate::library::has_books() {
        crate::domain_answer::library_documents()
    } else {
        Vec::new()
    };
    let resolved = match domain_model {
        Some(model) => resolve_document_topic(&model, &topic, &documents),
        None => rheo_host::form_document_ground::ResolvedDocumentTopic {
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
            )));
        }
        (text, parse.to_json(), Value::Null)
    };
    let guides: Vec<String> = compiled
        .catalog
        .guide_digests
        .iter()
        .map(|(id, digest)| format!("{id}={digest}"))
        .collect();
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
        "catalog_digest": compiled.catalog_digest(),
        "guide_digests": compiled.catalog.guide_digests,
    });
    let text_out = format!(
        "{text}receipt: shape={} instances={} parse_ok={} findings={} catalog_digest={} guides={}\n",
        plan.form.id,
        plan.instances.len(),
        parse_value
            .get("ok")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        resolved.findings.len(),
        compiled.catalog_digest(),
        guides.join(",")
    );
    Ok(Some(WritingOutcome {
        report,
        text: text_out,
        ok: true,
    }))
}

pub(crate) fn maybe_answer(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(parsed) = parse_args(args) else {
        return Ok(None);
    };
    let Some(outcome) = write_document(&parsed.question, parsed.model_dir.as_deref())? else {
        return Ok(None);
    };
    if parsed.json || rheo_host::reflect::wants_json(&parsed.question) {
        println!(
            "{}",
            serde_json::to_string_pretty(&outcome.report).map_err(|error| error.to_string())?
        );
    } else {
        print!("{}", outcome.text);
    }
    Ok(Some(if outcome.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_host::domain::{
        Concept, DOMAIN_TIER_INFERRED, DomainFact, DomainLaw, DomainModel, DomainProvenance,
        DomainRecord, DomainRelation, DomainScope,
    };
    use std::fs;

    const GUIDE: &str = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form paragraph
slots: claim: claim required, evidence: span* required, explanation: claim optional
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
    fn writing_route_answers_and_refuses_through_the_shared_planner() {
        let dir = model_dir();
        let outcome = write_document("what is Clifford math in 3 paragraphs", Some(&dir))
            .expect("write")
            .expect("writing route");
        assert!(outcome.ok, "{}", outcome.report);
        assert_eq!(outcome.report["status"], "ok");
        assert_eq!(outcome.report["shape"], "paragraph");
        assert_eq!(outcome.report["instances"], 3);
        assert_eq!(outcome.report["parse"]["ok"], true);
        let answer = outcome.report["answer"].as_str().unwrap();
        assert!(
            answer.contains("[blessed:clifford-algebra#pack:1]"),
            "{answer}"
        );
        assert!(
            !outcome.report["catalog_digest"]
                .as_str()
                .unwrap()
                .is_empty()
        );
        assert!(outcome.report["guide_digests"].is_object());

        let too_many = write_document("what is Clifford math in 99 paragraphs", Some(&dir))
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
    fn argument_parser_ignores_document_paths() {
        let args = vec![
            "what is Clifford math in 3 paragraphs".to_string(),
            "--json".to_string(),
        ];
        let parsed = parse_args(&args).unwrap();
        assert!(parsed.json);
        assert_eq!(parsed.question, "what is Clifford math in 3 paragraphs");
        let with_doc = vec!["doc.md".to_string(), "what is X".to_string()];
        assert!(parse_args(&with_doc).is_none());
    }
}
