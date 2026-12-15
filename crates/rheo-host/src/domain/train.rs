//! Domain training loop: cache checks, extraction, admission application,
//! replay, receipts, and atomic model persistence.

use super::*;
use crate::learn::{self, TrainInput};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub fn train_domains(
    dir: &Path,
    inputs: Vec<TrainInput>,
) -> Result<DomainTrainReport, String> {
    train_domains_with_core(dir, inputs, None)
}

pub fn train_domains_with_core(
    dir: &Path,
    inputs: Vec<TrainInput>,
    core: Option<&Path>,
) -> Result<DomainTrainReport, String> {
    train_domains_with_seeds(dir, inputs, core, None)
}

#[derive(Clone, Debug)]
pub enum DomainTrainEvent {
    SourceStarted { index: usize, total: usize, key: String },
    AutoAccepted { name: String, kind: String, schema: String },
    SourceFinished {
        index: usize,
        total: usize,
        key: String,
        promoted: usize,
        quarantined: usize,
        refused: usize,
        skipped: bool,
        auto_accepted: Vec<String>,
    },
}

pub fn train_domains_with_seeds(
    dir: &Path,
    inputs: Vec<TrainInput>,
    core: Option<&Path>,
    blessed_catalog: Option<&Path>,
) -> Result<DomainTrainReport, String> {
    train_domains_with_seeds_progress(dir, inputs, core, blessed_catalog, &mut |_| {})
}

pub fn train_domains_with_seeds_progress(
    dir: &Path,
    mut inputs: Vec<TrainInput>,
    core: Option<&Path>,
    blessed_catalog: Option<&Path>,
    on_event: &mut dyn FnMut(DomainTrainEvent),
) -> Result<DomainTrainReport, String> {
    let mut blessed_packs = 0usize;
    if let Some(catalog) = blessed_catalog {
        let blessed = blessed_catalog_inputs(catalog)?;
        blessed_packs = blessed.len();
        inputs.extend(blessed);
    }
    if inputs.is_empty() {
        return Err("no supported domain sources to train".to_string());
    }
    let existing = load_domain_model(dir)?;
    let mut manifest = load_domain_manifest(dir)?.unwrap_or_default();
    let cache = learn::TrainCache::new(
        existing.as_ref().map(|model| model.model_id.as_str()),
        &manifest.extractor,
        &manifest.model_id,
        DOMAIN_EXTRACTOR,
    );
    let cache_valid = cache.valid;
    cache.prepare(&mut manifest.sources, &mut manifest.extractor);
    let old_model = existing.clone();
    let old_id = existing.as_ref().map(|model| model.model_id.clone());
    let mut model = existing.unwrap_or_else(DomainModel::empty);
    let shape_model = crate::model::load(dir)?;
    inputs.sort_by(|left, right| left.key.cmp(&right.key));
    let mut report = DomainTrainReport {
        model_id: model.model_id.clone(),
        parent_id: model.parent_id.clone(),
        blessed_packs,
        domains_total: model.domains.len(),
        model_path: domain_paths(dir).0,
        manifest_path: domain_paths(dir).1,
        ..DomainTrainReport::default()
    };
    let mut dirty = !cache_valid;
    let core_path = match core {
        Some(path) => Some(path.to_path_buf()),
        None => std::env::var_os("RHEO_DOMAIN_CORE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
    };
    if let Some(path) = &core_path {
        for expectation in core_expectations(path)? {
            if !model
                .expectations
                .iter()
                .any(|existing| existing.id == expectation.id)
            {
                model.expectations.push(expectation);
                report.expectations_added += 1;
                report.core_expectations += 1;
                dirty = true;
            }
        }
    }
    let mut witness_digests = Vec::new();
    let mut plan_ids = Vec::new();
    let mut pending_contributions: Vec<(String, String, crate::domain_induct::PendingContribution)> = Vec::new();
    // Expectations are knowledge, not a per-source side effect: collect all
    // new expectations and construction-shape role expectations before any
    // candidate is tested for promotion.
    for input in &inputs {
        let Ok(content) = &input.content else {
            continue;
        };
        let hash = crate::session::content_digest(content.as_bytes());
        if cache.hit(&manifest.sources, &input.key, &hash, &input.kind) {
            continue;
        }
        if let Ok(extracted) =
            extract_source_without_inferences(content, &input.key, &hash, &input.kind)
        {
            for expectation in extracted.expectations {
                if !model
                    .expectations
                    .iter()
                    .any(|existing| existing.id == expectation.id)
                {
                    model.expectations.push(expectation);
                    report.expectations_added += 1;
                    dirty = true;
                }
            }
        }
    }
    for expectation in shape_expectations(dir)? {
        if let Some(existing) = model
            .expectations
            .iter_mut()
            .find(|existing| existing.id == expectation.id)
        {
            if existing.origin_model_id != expectation.origin_model_id {
                existing.origin_model_id = expectation.origin_model_id.clone();
                dirty = true;
            }
        } else {
            model.expectations.push(expectation);
            report.expectations_added += 1;
            dirty = true;
        }
    }
    let total_inputs = inputs.len();
    for (position, input) in inputs.into_iter().enumerate() {
        let index = position + 1;
        on_event(DomainTrainEvent::SourceStarted {
            index,
            total: total_inputs,
            key: input.key.clone(),
        });
        let content = match input.content {
            Ok(text) => text,
            Err(reason) => {
                report.refused += 1;
                *report.refused_causes.entry(reason).or_default() += 1;
                on_event(DomainTrainEvent::SourceFinished {
                    index,
                    total: total_inputs,
                    key: input.key.clone(),
                    promoted: 0,
                    quarantined: 0,
                    refused: 1,
                    skipped: false,
                    auto_accepted: Vec::new(),
                });
                continue;
            }
        };
        let hash = crate::session::content_digest(content.as_bytes());
        if cache.hit(&manifest.sources, &input.key, &hash, &input.kind) {
            report.skipped += 1;
            on_event(DomainTrainEvent::SourceFinished {
                index,
                total: total_inputs,
                key: input.key.clone(),
                promoted: 0,
                quarantined: 0,
                refused: 0,
                skipped: true,
                auto_accepted: Vec::new(),
            });
            continue;
        }
        let (mut extractions, guided_sections) =
            extract_guided(&input.key, &input.kind, &content, &hash, shape_model.as_ref())?;
        if input.kind != "blessed" {
            let proposal_path = input
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| {
                    input
                        .path
                        .with_file_name(format!("{name}.proposals.json"))
                });
            let proposals = proposal_path
                .as_deref()
                .filter(|path| path.is_file());
            if let Some(book) = crate::domain_induct::ingest_book_with_proposals(
                &content,
                &input.key,
                &hash,
                &input.kind,
                proposals,
            ) {
                extractions.push(Ok(ExtractedSource {
                    candidate: Some(book.candidate),
                    expectations: Vec::new(),
                    refusal: None,
                    evidence: Some(book.evidence),
                    contributions: book.contributions,
                }));
            }
        }
        if guided_sections > 0 {
            report.guided_sources += 1;
            report.guided_sections += guided_sections;
        }
        dirty = true;
        let old_auto_domains: Vec<(String, String)> = model
            .domains
            .iter()
            .filter(|domain| {
                !model.is_retracted(&domain.id)
                    && auto_domain_from_source(&model, domain, &input.key)
            })
            .map(|domain| (domain.id.clone(), domain.name.clone()))
            .collect();
        let mut active_auto_names: BTreeSet<String> = BTreeSet::new();
        let mut auto_accepted_here: Vec<String> = Vec::new();
        let before_refused = report.refused;
        let before_auto_admitted = report.auto_admitted;
        let before_auto_quarantined = report.auto_quarantined;
        let before_auto_retracted = report.auto_retracted;
        let before_held_out_checked = report.held_out_checked;
        let before_held_out_matched = report.held_out_matched;
        let before_causes = report.refused_causes.clone();
        let mut candidates_seen = 0usize;
        let mut promoted_here = 0usize;
        let mut quarantined_here = 0usize;
        for extracted_result in extractions {
            let extracted = match extracted_result {
                Ok(extracted) => extracted,
                Err(reason) => {
                    report.refused += 1;
                    *report.refused_causes.entry(reason).or_default() += 1;
                    continue;
                }
            };
            if let Some(cause) = extracted.refusal {
                report.refused += 1;
                *report.refused_causes.entry(cause).or_default() += 1;
                continue;
            }
            for contribution in extracted.contributions.clone() {
                pending_contributions.push((input.key.clone(), hash.clone(), contribution));
            }
            if let Some(evidence) = extracted.evidence.clone() {
                let id = evidence.compute_id();
                if model.evidence.insert(id, evidence).is_none() {
                    dirty = true;
                }
            }
        let mut added_expectations = 0usize;
        for expectation in extracted.expectations {
            if !model
                .expectations
                .iter()
                .any(|existing| existing.id == expectation.id)
            {
                model.expectations.push(expectation);
                added_expectations += 1;
            }
        }
        report.expectations_added += added_expectations;
        if added_expectations > 0 {
            dirty = true;
        }
        if let Some(mut candidate) = extracted.candidate {
            candidates_seen += 1;
            if let Some(existing) = model
                .candidates
                .iter_mut()
                .find(|existing| existing.id == candidate.id)
            {
                let before = existing.provenance.len();
                existing.provenance.extend(candidate.provenance);
                existing.provenance.sort();
                existing.provenance.dedup();
                if existing.provenance.len() != before {
                    dirty = true;
                }
                continue;
            }
            let auto_evidence = candidate
                .admission
                .as_ref()
                .and_then(|evidence_id| model.evidence.get(evidence_id))
                .cloned();
            let mut auto_supersede = None;
            let mut auto_expectation = None;
            if let Some(admission) = &auto_evidence {
                report.auto_candidates += 1;
                report.held_out_checked += admission.held_out_blocks;
                report.held_out_matched += admission.held_out_matched;
                let plan = crate::domain_induct::plan_auto_admission(
                    &candidate,
                    admission,
                    &input.key,
                    &model,
                );
                for (old_id, reason) in &plan.retractions {
                    if model.retract(old_id, reason).is_ok() {
                        report.auto_retracted += 1;
                    }
                }
                auto_supersede = plan.supersede.clone();
                if let Some(cause) = plan.cause.clone() {
                    if let Ok(pack) = build_lexicon_pack(&candidate) {
                        candidate.pack_name = Some(format!("lexicon-{}", candidate.name));
                        candidate.pack_hash = Some(pack.hash);
                        candidate.pack_text = Some(pack.to_text());
                    }
                    candidate.status = "quarantined".to_string();
                    candidate.cause = Some(cause);
                    report.quarantined += 1;
                    quarantined_here += 1;
                    report.auto_quarantined += 1;
                    report.quarantined_ids.push(candidate.id.clone());
                    model.candidates.push(candidate);
                    dirty = true;
                    continue;
                }
                auto_expectation = plan.expectation;
            }
            // Cross-source counterexample scan: same concept name with a
            // different kind, or same law/subject with a different formula.
            let conflict = model.domains.iter().find_map(|domain| {
                if domain.name == candidate.name && domain.kind != candidate.kind {
                    return Some(format!("counterexample:{}:{}", candidate.name, domain.name));
                }
                for law in &candidate.laws {
                    for old in &domain.laws {
                        if old.name == law.name
                            && old.kind == law.kind
                            && old.formula != law.formula
                            && domain.name == candidate.name
                        {
                            return Some(format!("counterexample:{}:{}", candidate.name, law.name));
                        }
                    }
                }
                None
            });
            if let Some(reason) = conflict {
                candidate.status = "refused".to_string();
                candidate.cause = Some(reason.clone());
                model.candidates.push(candidate);
                report.refused += 1;
                *report.refused_causes.entry(reason).or_default() += 1;
                dirty = true;
            } else if candidate.laws.is_empty() {
                match build_lexicon_pack(&candidate) {
                    Ok(pack) => {
                        candidate.pack_name = Some(format!("lexicon-{}", candidate.name));
                        candidate.pack_hash = Some(pack.hash);
                        candidate.pack_text = Some(pack.to_text());
                        candidate.status = "quarantined".to_string();
                        candidate.cause = Some("no_laws".to_string());
                        report.quarantined += 1;
                        quarantined_here += 1;
                        report.quarantined_ids.push(candidate.id.clone());
                        model.candidates.push(candidate);
                        dirty = true;
                    }
                    Err(reason) => {
                        candidate.status = "refused".to_string();
                        candidate.cause = Some(reason.clone());
                        model.candidates.push(candidate);
                        report.refused += 1;
                        *report.refused_causes.entry(reason).or_default() += 1;
                        dirty = true;
                    }
                }
            } else {
                match build_domain_pack(&candidate) {
                    Err(reason) => {
                        candidate.status = "refused".to_string();
                        candidate.cause = Some(reason.clone());
                        model.candidates.push(candidate);
                        report.refused += 1;
                        *report.refused_causes.entry(reason).or_default() += 1;
                        dirty = true;
                    }
                    Ok(pack) => {
                        candidate.pack_name = Some(format!("domain-{}", candidate.name));
                        candidate.pack_hash = Some(pack.hash);
                        candidate.pack_text = Some(pack.to_text());
                        if let Some(expectation) = auto_expectation.clone()
                            && !model
                                .expectations
                                .iter()
                                .any(|existing| existing.id == expectation.id)
                        {
                            model.expectations.push(expectation);
                            report.expectations_added += 1;
                        }
                        let self_expectation = candidate
                            .provenance
                            .first()
                            .map(|provenance| provenance.source.clone())
                            .unwrap_or_default();
                        let matched: Vec<(TypedExpectation, String)> = model
                            .expectations
                            .iter()
                            .filter(|expectation| {
                                expectation.origin != self_expectation
                                    && !expectation
                                        .origin
                                        .starts_with(&format!("source:{self_expectation}:"))
                            })
                            .filter_map(|expectation| {
                                match_expectation(&candidate, expectation)
                                    .map(|witness| (expectation.clone(), witness))
                            })
                            .collect();
                        if let Some((expectation, witness)) = matched.first().cloned() {
                            let mut domain = DomainRecord {
                                id: String::new(),
                                name: candidate.name.clone(),
                                display: candidate.display.clone(),
                                kind: candidate.kind.clone(),
                                concepts: candidate.concepts.clone(),
                                signatures: candidate.signatures.clone(),
                                laws: candidate.laws.clone(),
                                relations: candidate.relations.clone(),
                                facts: candidate.facts.clone(),
                                pack_name: candidate.pack_name.clone().unwrap_or_default(),
                                pack_text: candidate.pack_text.clone().unwrap_or_default(),
                                pack_hash: pack.hash,
                                tier: candidate.tier.clone(),
                                scope: candidate.scope.clone(),
                                provenance: candidate.provenance.clone(),
                                licensed_quotes: candidate.licensed_quotes.clone(),
                                admission: candidate.admission.clone(),
                                expectation_id: expectation.id.clone(),
                                receipt_id: String::new(),
                            };
                            seal_domain(&mut domain);
                            seal_candidate(&mut candidate);
                            let mut plan = ModelPlan {
                                plan_id: String::new(),
                                model_id: String::new(),
                                candidate_id: candidate.id.clone(),
                                domain_id: domain.id.clone(),
                                expectation_id: expectation.id.clone(),
                                expectation_kind: expectation.kind.clone(),
                                expectation_role: expectation.role.clone(),
                                witness: witness.clone(),
                                source_hash: hash.clone(),
                                outcome: "promoted".to_string(),
                            };
                            plan.plan_id = plan.compute_id();
                            domain.receipt_id = plan.plan_id.clone();
                            candidate.status = "promoted".to_string();
                            candidate.cause = None;
                            candidate.expectation_id = Some(expectation.id.clone());
                            if !model.domains.iter().any(|old| old.id == domain.id) {
                                model.domains.push(domain.clone());
                            }
                            if let Some(evidence) = &auto_evidence {
                                report.auto_admitted += 1;
                                active_auto_names.insert(domain.name.clone());
                                auto_accepted_here.push(domain.name.clone());
                                on_event(DomainTrainEvent::AutoAccepted {
                                    name: domain.name.clone(),
                                    kind: domain.kind.clone(),
                                    schema: evidence.schema.clone(),
                                });
                                if let Some(old_id) = auto_supersede.clone()
                                    && old_id != domain.id
                                    && model.retract(&old_id, "auto_superseded").is_ok()
                                {
                                    report.auto_retracted += 1;
                                }
                            }
                            if let Some(stored) = model
                                .expectations
                                .iter_mut()
                                .find(|stored| stored.id == expectation.id)
                            {
                                stored.satisfied_by = Some(domain.id.clone());
                            }
                            if let Some(shape_id) = expectation.origin.strip_prefix("shape:") {
                                let link = CrossLink {
                                    kind: "fills_shape_role".to_string(),
                                    domain_id: domain.id.clone(),
                                    expectation_id: expectation.id.clone(),
                                    shape_id: shape_id.to_string(),
                                    shape_model_id: expectation
                                        .origin_model_id
                                        .clone()
                                        .unwrap_or_default(),
                                    witness: witness.clone(),
                                };
                                if !model.links.contains(&link) {
                                    model.links.push(link);
                                }
                            }
                            model.candidates.push(candidate);
                            plan_ids.push(plan.plan_id.clone());
                            model.plans.push(plan);
                            for (extra_expectation, extra_witness) in matched.iter().skip(1) {
                                if let Some(stored) = model
                                    .expectations
                                    .iter_mut()
                                    .find(|stored| stored.id == extra_expectation.id)
                                {
                                    stored.satisfied_by = Some(domain.id.clone());
                                }
                                let mut extra_plan = ModelPlan {
                                    plan_id: String::new(),
                                    model_id: String::new(),
                                    candidate_id: model
                                        .candidates
                                        .last()
                                        .map(|candidate| candidate.id.clone())
                                        .unwrap_or_default(),
                                    domain_id: domain.id.clone(),
                                    expectation_id: extra_expectation.id.clone(),
                                    expectation_kind: extra_expectation.kind.clone(),
                                    expectation_role: extra_expectation.role.clone(),
                                    witness: extra_witness.clone(),
                                    source_hash: hash.clone(),
                                    outcome: "promoted".to_string(),
                                };
                                extra_plan.plan_id = extra_plan.compute_id();
                                plan_ids.push(extra_plan.plan_id.clone());
                                model.plans.push(extra_plan);
                                if let Some(shape_id) =
                                    extra_expectation.origin.strip_prefix("shape:")
                                {
                                    let link = CrossLink {
                                        kind: "fills_shape_role".to_string(),
                                        domain_id: domain.id.clone(),
                                        expectation_id: extra_expectation.id.clone(),
                                        shape_id: shape_id.to_string(),
                                        shape_model_id: extra_expectation
                                            .origin_model_id
                                            .clone()
                                            .unwrap_or_default(),
                                        witness: extra_witness.clone(),
                                    };
                                    if !model.links.contains(&link) {
                                        model.links.push(link);
                                    }
                                }
                            }
                            report.promoted += 1;
                            promoted_here += 1;
                            report.promoted_ids.push(domain.id.clone());
                            for quote in &domain.licensed_quotes {
                                if !model.licensed_quotes.contains(quote) {
                                    model.licensed_quotes.push(quote.clone());
                                }
                            }
                        } else {
                            let cause = if auto_evidence.is_some() {
                                "router_expectation_mismatch"
                            } else if model.expectations.is_empty() {
                                "no_expectation"
                            } else {
                                "type_mismatch"
                            };
                            candidate.status = "quarantined".to_string();
                            candidate.cause = Some(cause.to_string());
                            report.quarantined += 1;
                            quarantined_here += 1;
                            if auto_evidence.is_some() {
                                report.auto_quarantined += 1;
                            }
                            report.quarantined_ids.push(candidate.id.clone());
                            model.candidates.push(candidate);
                        }
                        dirty = true;
                    }
                }
            }
        }
        }
        for (old_id, old_name) in &old_auto_domains {
            if model.is_retracted(old_id) || active_auto_names.contains(old_name) {
                continue;
            }
            if model.domains.iter().any(|domain| domain.id == *old_id)
                && model.retract(old_id, "auto_revalidation_failed").is_ok()
            {
                report.auto_retracted += 1;
                dirty = true;
            }
        }
        let refused_causes_here: BTreeMap<String, usize> = report
            .refused_causes
            .iter()
            .filter_map(|(cause, count)| {
                let before = before_causes.get(cause).copied().unwrap_or(0);
                let delta = count.saturating_sub(before);
                (delta > 0).then(|| (cause.clone(), delta))
            })
            .collect();
        witness_digests.push(hash.clone());
        let finished_key = input.key.clone();
        manifest.sources.insert(
            input.key,
            DomainTrainedSource {
                path: input.path.display().to_string(),
                hash,
                kind: input.kind,
                extractor: DOMAIN_EXTRACTOR.to_string(),
                candidates: candidates_seen,
                promoted: promoted_here,
                quarantined: quarantined_here,
                refused: report.refused.saturating_sub(before_refused),
                refused_causes: refused_causes_here,
                auto_admitted: report
                    .auto_admitted
                    .saturating_sub(before_auto_admitted),
                auto_quarantined: report
                    .auto_quarantined
                    .saturating_sub(before_auto_quarantined),
                auto_retracted: report
                    .auto_retracted
                    .saturating_sub(before_auto_retracted),
                held_out_checked: report
                    .held_out_checked
                    .saturating_sub(before_held_out_checked),
                held_out_matched: report
                    .held_out_matched
                    .saturating_sub(before_held_out_matched),
            },
        );
        report.analyzed += 1;
        on_event(DomainTrainEvent::SourceFinished {
            index,
            total: total_inputs,
            key: finished_key,
            promoted: promoted_here,
            quarantined: quarantined_here,
            refused: report.refused.saturating_sub(before_refused),
            skipped: false,
            auto_accepted: auto_accepted_here,
        });
    }
    for (source, source_hash, draft) in pending_contributions {
        let Some(spec) = crate::schema::spec(&draft.target_schema) else {
            continue;
        };
        let mut targets = model.domains.iter().filter(|domain| {
            !model.is_retracted(&domain.id)
                && domain.kind == spec.kind
                && crate::schema::schema_kinds(&draft.target_schema)
                    .contains(&draft.kind.as_str())
        });
        let Some(target) = targets.next() else {
            continue;
        };
        if targets.next().is_some() {
            continue;
        }
        let contribution = crate::domain::Contribution {
            id: String::new(),
            source,
            source_hash,
            target_domain: target.id.clone(),
            relation: draft.relation,
            term: draft.term,
            kind: draft.kind,
            scope: draft.scope,
            tier: DOMAIN_TIER_INFERRED.to_string(),
            locator: draft.locator,
        }
        .seal();
        if !model.contributions.contains(&contribution) {
            model.contributions.push(contribution);
            report.contributions_added += 1;
            dirty = true;
        }
    }
    if dirty || !dir.join(DOMAIN_FILE).exists() {
        model.normalize();
        let new_id = model.compute_id();
        model.model_id = new_id.clone();
        for plan in &mut model.plans {
            plan.model_id = new_id.clone();
        }
        if let Some(old) = &old_model {
            replay_domain_model(old, &model)?;
        }
        if old_id.as_deref() != Some(new_id.as_str()) {
            model.parent_id = old_id.clone();
        }
        model.verify()?;
        manifest.model_id = new_id.clone();
        report.promoted_ids.sort();
        report.promoted_ids.dedup();
        report.quarantined_ids.sort();
        report.quarantined_ids.dedup();
        witness_digests.sort();
        witness_digests.dedup();
        plan_ids.sort();
        plan_ids.dedup();
        manifest.last_receipt = Some(DomainReceipt {
            parent_id: model.parent_id.clone(),
            model_id: new_id,
            promoted: report.promoted_ids.clone(),
            quarantined: report.quarantined_ids.clone(),
            refused_causes: report.refused_causes.clone(),
            witness_digests,
            plans: plan_ids,
        });
        save_domain_model(dir, &model, &manifest)?;
    }
    report.model_id = model.model_id;
    report.parent_id = model.parent_id;
    report.domains_total = model.domains.len();
    Ok(report)
}

