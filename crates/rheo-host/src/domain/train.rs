//! Domain training loop: cache checks, extraction, admission application,
//! replay, receipts, and atomic model persistence.

use super::*;
use crate::learn::{self, TrainInput};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn source_cached(
    cache: &learn::TrainCache,
    manifest: &DomainManifest,
    ledger: &crate::ledger::LearningLedger,
    key: &str,
    hash: &str,
    kind: &str,
) -> bool {
    cache.hit(&manifest.sources, key, hash, kind)
        && manifest
            .sources
            .get(key)
            .and_then(|row| row.ledger_event.as_deref())
            .is_some_and(|event_id| ledger.events.iter().any(|record| record.id == event_id))
}

pub fn train_domains(dir: &Path, inputs: Vec<TrainInput>) -> Result<DomainTrainReport, String> {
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
    SourceStarted {
        index: usize,
        total: usize,
        key: String,
        curiosity: u32,
    },
    HypothesisDecided {
        source: String,
        kind: String,
        name: String,
        status: String,
        cause: Option<String>,
    },
    CandidateSeen {
        name: String,
        kind: String,
        schema: String,
    },
    AutoAccepted {
        name: String,
        kind: String,
        schema: String,
    },
    CoveredBy {
        name: String,
        target: String,
        schema: String,
    },
    AutoQuarantined {
        name: String,
        cause: String,
    },
    SourceFinished {
        index: usize,
        total: usize,
        key: String,
        candidates: usize,
        promoted: usize,
        covered_by: usize,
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
    let prior_manifest = manifest.clone();
    let mut ledger = crate::ledger::load(dir)?.unwrap_or_default();
    let mut ledger_dirty = false;
    for record in &manifest.exchanges {
        if ledger
            .append_once(crate::ledger::LearningEvent::Exchange {
                record: record.clone(),
            })
            .1
        {
            ledger_dirty = true;
        }
    }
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
    let (blessed_inputs, library_inputs): (Vec<_>, Vec<_>) = inputs
        .into_iter()
        .partition(|input| input.kind == "blessed");
    let blind_inputs = |items: Vec<TrainInput>| -> Vec<TrainInput> {
        items
            .into_iter()
            .map(|mut input| {
                input.key = crate::privacy::source_ref(&input.kind, &input.key);
                input
            })
            .collect()
    };
    let blessed_inputs = blind_inputs(blessed_inputs);
    let library_inputs = blind_inputs(library_inputs);
    let (blessed_scores, blessed_ordered) = crate::explore::curiosity_order(
        blessed_inputs,
        shape_model.as_ref(),
        old_model.as_ref(),
        Some(&prior_manifest),
    );
    let (library_scores, library_ordered) = crate::explore::curiosity_order(
        library_inputs,
        shape_model.as_ref(),
        old_model.as_ref(),
        Some(&prior_manifest),
    );
    let mut curiosity = blessed_scores;
    curiosity.extend(library_scores);
    inputs = blessed_ordered;
    inputs.extend(library_ordered);
    let curiosity_scores: BTreeMap<String, u32> = curiosity
        .iter()
        .map(|score| (score.source.clone(), score.score))
        .collect();
    let mut exploration = crate::explore::ExplorationReport {
        curiosity,
        ..crate::explore::ExplorationReport::default()
    };
    if let Some(shape) = &shape_model {
        exploration
            .ablations
            .extend(crate::explore::ablate_form_retrieval(shape));
    }
    let mut report = DomainTrainReport {
        model_id: model.model_id.clone(),
        parent_id: model.parent_id.clone(),
        blessed_packs,
        domains_total: model.domains.len(),
        model_path: domain_paths(dir).0,
        manifest_path: domain_paths(dir).1,
        ..DomainTrainReport::default()
    };
    let mut dirty = !cache_valid || ledger_dirty;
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
    let mut pending_contributions: Vec<(
        String,
        String,
        crate::domain_induct::PendingContribution,
    )> = Vec::new();
    // Expectations are knowledge, not a per-source side effect: collect all
    // new expectations and construction-shape role expectations before any
    // candidate is tested for promotion.
    for input in &inputs {
        let Ok(content) = &input.content else {
            continue;
        };
        let hash = crate::session::content_digest(content.as_bytes());
        if source_cached(&cache, &manifest, &ledger, &input.key, &hash, &input.kind) {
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
            curiosity: curiosity_scores.get(&input.key).copied().unwrap_or(0),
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
                    candidates: 0,
                    promoted: 0,
                    covered_by: 0,
                    quarantined: 0,
                    refused: 1,
                    skipped: false,
                    auto_accepted: Vec::new(),
                });
                continue;
            }
        };
        let hash = crate::session::content_digest(content.as_bytes());
        if source_cached(&cache, &manifest, &ledger, &input.key, &hash, &input.kind) {
            report.skipped += 1;
            on_event(DomainTrainEvent::SourceFinished {
                index,
                total: total_inputs,
                key: input.key.clone(),
                candidates: 0,
                promoted: 0,
                covered_by: 0,
                quarantined: 0,
                refused: 0,
                skipped: true,
                auto_accepted: Vec::new(),
            });
            continue;
        }
        let mut structured_surface = input.kind == "blessed";
        let mut observe_schema = "none".to_string();
        let mut observe_evidence = format!("source:{hash}");
        let mut observe_admitted = false;
        let mut observe_units = 0usize;
        let mut observe_claims = 0usize;
        let mut observe_references = 0usize;
        let mut observe_held_out_blocks = 0usize;
        let mut observe_held_out_matched = 0usize;
        let mut guided_shape_sections: Vec<learn::SectionRecord> = Vec::new();
        let mut extractions: Vec<Result<ExtractedSource, String>> = Vec::new();
        let guided_sections: usize;
        if input.kind != "blessed" {
            let proposal_path = input
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| input.path.with_file_name(format!("{name}.proposals.json")));
            let proposals = proposal_path.as_deref().filter(|path| path.is_file());
            let mut shape_sections: Vec<_> = shape_model
                .as_ref()
                .map(|model| {
                    model
                        .sections
                        .iter()
                        .filter(|section| {
                            section.source == input.key && section.source_hash == hash
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            shape_sections
                .sort_by_key(|section| std::cmp::Reverse(section.forms.values().sum::<usize>()));
            guided_shape_sections = shape_sections.clone();
            if let Some(book) = crate::domain_induct::ingest_book_with_proposals_and_shape(
                &content,
                &input.key,
                &hash,
                &input.kind,
                proposals,
                &shape_sections,
            ) {
                structured_surface = true;
                guided_sections = shape_sections
                    .iter()
                    .filter(|section| section.has_domain_form())
                    .count();
                extractions.push(Ok(ExtractedSource {
                    candidate: Some(book.candidate),
                    expectations: Vec::new(),
                    refusal: None,
                    evidence: Some(book.evidence),
                    contributions: book.contributions,
                }));
            } else {
                let (guided, sections) = extract_guided(
                    &input.key,
                    &input.kind,
                    &content,
                    &hash,
                    shape_model.as_ref(),
                )?;
                extractions = guided;
                guided_sections = sections;
            }
        } else {
            let (blessed, sections) = extract_guided(
                &input.key,
                &input.kind,
                &content,
                &hash,
                shape_model.as_ref(),
            )?;
            extractions = blessed;
            guided_sections = sections;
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
        let before_covered_by = report.covered_by_added;
        let before_quarantine_causes = report.quarantined_causes.clone();
        let before_held_out_checked = report.held_out_checked;
        let before_held_out_matched = report.held_out_matched;
        let before_causes = report.refused_causes.clone();
        let mut candidates_seen = 0usize;
        let mut promoted_here = 0usize;
        let mut quarantined_here = 0usize;
        for extracted_result in extractions {
            let mut extracted = match extracted_result {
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
            if let Some(evidence) = &extracted.evidence {
                observe_schema = evidence.schema.clone();
                observe_evidence = evidence.compute_id();
                observe_admitted = evidence.admitted;
                observe_units = evidence.units_total;
                observe_claims = evidence.claims;
                observe_references = evidence.references;
                observe_held_out_blocks = evidence.held_out_blocks;
                observe_held_out_matched = evidence.held_out_matched;
            } else if let Some(candidate) = &extracted.candidate {
                observe_schema = "prose".to_string();
                observe_evidence = candidate.id.clone();
                observe_admitted = false;
                observe_units = candidate.concepts.len();
            }
            let baseline_evidence = extracted.evidence.clone();
            let (decisions, hypothesis_ablations) =
                if extracted.candidate.is_some() && extracted.evidence.is_some() {
                    let candidate = extracted.candidate.take().unwrap();
                    let evidence = extracted.evidence.take().unwrap();
                    let book = crate::domain_induct::BookExtraction {
                        candidate,
                        evidence,
                        contributions: std::mem::take(&mut extracted.contributions),
                    };
                    let (book, decisions, ablations) = crate::explore::route_extraction_hypotheses(
                        book,
                        &content,
                        &input.key,
                        &hash,
                        Some(&model),
                    );
                    extracted.candidate = Some(book.candidate);
                    extracted.evidence = Some(book.evidence);
                    extracted.contributions = book.contributions;
                    (decisions, ablations)
                } else {
                    (Vec::new(), Vec::new())
                };
            for decision in &decisions {
                on_event(DomainTrainEvent::HypothesisDecided {
                    source: decision.source.clone(),
                    kind: decision.kind.clone(),
                    name: decision.name.clone(),
                    status: decision.status.clone(),
                    cause: decision.cause.clone(),
                });
                let hypothesis = crate::explore::Hypothesis {
                    id: decision.id.clone(),
                    source: decision.source.clone(),
                    source_hash: decision.source_hash.clone(),
                    kind: decision.kind.clone(),
                    name: decision.name.clone(),
                    role: decision.role.clone(),
                    section: decision.section.clone(),
                    locator: decision.locator.clone(),
                };
                if ledger
                    .append_once(crate::ledger::LearningEvent::Propose { hypothesis })
                    .1
                {
                    ledger_dirty = true;
                }
                if ledger
                    .append_once(crate::ledger::LearningEvent::Judge {
                        decision: decision.clone(),
                    })
                    .1
                {
                    ledger_dirty = true;
                }
            }
            exploration.hypotheses.extend(decisions);
            exploration.ablations.extend(hypothesis_ablations);
            // Usefulness attribution for accepted guided sources: compare
            // claim extraction and schema-routing evidence with shape hints
            // on/off, and record the shape-model -> domain-model exchange.
            if input.kind != "blessed"
                && !guided_shape_sections.is_empty()
                && extracted
                    .evidence
                    .as_ref()
                    .is_some_and(|evidence| evidence.admitted)
            {
                let recorded = ledger.shape_hint_ablations_for(&input.key, &hash);
                let ablation = if !recorded.is_empty() {
                    recorded
                } else {
                    baseline_evidence
                        .as_ref()
                        .map(|baseline| {
                            crate::explore::ablate_shape_hints_from_baseline(
                                &content,
                                &input.key,
                                &hash,
                                &input.kind,
                                &guided_shape_sections,
                                baseline,
                            )
                        })
                        .unwrap_or_default()
                };
                exploration.ablations.extend(ablation);
                if let Some(shape) = &shape_model {
                    let forms_total: usize = guided_shape_sections
                        .iter()
                        .flat_map(|section| section.forms.values())
                        .sum();
                    let record = crate::explore::ExchangeRecord::new(
                        "shape-model",
                        "domain-model",
                        &shape.model_id,
                        "shape_hints_to_domain",
                        "schema_projections.shape_forms",
                        guided_shape_sections.len(),
                        &format!(
                            "source={};hash={};sections={};forms={};claims={}",
                            input.key,
                            hash,
                            guided_shape_sections.len(),
                            forms_total,
                            extracted
                                .evidence
                                .as_ref()
                                .map(|evidence| evidence.claims)
                                .unwrap_or(0)
                        ),
                        vec![input.key.clone()],
                        true,
                        true,
                    );
                    if ledger
                        .append_once(crate::ledger::LearningEvent::Exchange {
                            record: record.clone(),
                        })
                        .1
                    {
                        ledger_dirty = true;
                    }
                    exploration.exchanges.push(record);
                }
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
                    let promoted_name =
                        (existing.status == "promoted").then(|| existing.name.clone());
                    if let Some(name) = promoted_name
                        && model.domains.iter().any(|domain| {
                            !model.is_retracted(&domain.id)
                                && domain.name == name
                                && auto_domain_from_source(&model, domain, &input.key)
                        })
                    {
                        active_auto_names.insert(name);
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
                    on_event(DomainTrainEvent::CandidateSeen {
                        name: candidate.name.clone(),
                        kind: candidate.kind.clone(),
                        schema: admission.schema.clone(),
                    });
                    report.held_out_checked += admission.held_out_blocks;
                    report.held_out_matched += admission.held_out_matched;
                    let plan = crate::domain_induct::plan_auto_admission(
                        &candidate, admission, &input.key, &model,
                    );
                    for (old_id, reason) in &plan.retractions {
                        if model.retract(old_id, reason).is_ok() {
                            report.auto_retracted += 1;
                        }
                    }
                    auto_supersede = plan.supersede.clone();
                    if plan.cause.as_deref() == Some("duplicate_domain")
                        && let Some(target_id) = plan.covered_by.as_ref()
                        && let Some(admission) = auto_evidence.as_ref()
                        && let Some(evidence_id) = candidate.admission.clone()
                        && let Some(locator) =
                            admission.units.first().map(|unit| unit.locator.clone())
                        && let Some(target) = model
                            .domains
                            .iter()
                            .find(|domain| domain.id == *target_id)
                            .cloned()
                    {
                        let contribution = crate::domain::Contribution {
                            id: String::new(),
                            source: input.key.clone(),
                            source_hash: admission.source_hash.clone(),
                            target_domain: target.id.clone(),
                            relation: "covered_by".to_string(),
                            term: candidate.name.clone(),
                            kind: candidate.kind.clone(),
                            scope: "source".to_string(),
                            tier: DOMAIN_TIER_INFERRED.to_string(),
                            locator,
                            evidence: Some(evidence_id),
                            witness: plan.covered_by_witness.clone(),
                        }
                        .seal();
                        if !model.contributions.contains(&contribution) {
                            model.contributions.push(contribution);
                            report.covered_by_added += 1;
                        }
                        if let Ok(pack) = build_lexicon_pack(&candidate) {
                            candidate.pack_name = Some(format!("lexicon-{}", candidate.name));
                            candidate.pack_hash = Some(pack.hash);
                            candidate.pack_text = Some(pack.to_text());
                        }
                        on_event(DomainTrainEvent::CoveredBy {
                            name: candidate.name.clone(),
                            target: target.name.clone(),
                            schema: admission.schema.clone(),
                        });
                        candidate.status = "covered_by".to_string();
                        candidate.cause = Some(format!("covered_by:{}", target.name));
                        model.candidates.push(candidate);
                        dirty = true;
                        continue;
                    }
                    if let Some(cause) = plan.cause.clone() {
                        if let Ok(pack) = build_lexicon_pack(&candidate) {
                            candidate.pack_name = Some(format!("lexicon-{}", candidate.name));
                            candidate.pack_hash = Some(pack.hash);
                            candidate.pack_text = Some(pack.to_text());
                        }
                        *report.quarantined_causes.entry(cause.clone()).or_default() += 1;
                        if auto_evidence.is_some() {
                            on_event(DomainTrainEvent::AutoQuarantined {
                                name: candidate.name.clone(),
                                cause: cause.clone(),
                            });
                            report.auto_quarantined += 1;
                        }
                        candidate.status = "quarantined".to_string();
                        candidate.cause = Some(cause);
                        report.quarantined += 1;
                        quarantined_here += 1;
                        report.quarantined_ids.push(candidate.id.clone());
                        model.candidates.push(candidate);
                        dirty = true;
                        continue;
                    }
                    auto_expectation = plan.expectation;
                }
                // Cross-source counterexample scan: same concept name with a
                // different kind, same law/subject with a different formula, or a
                // candidate claim/rule whose polarity contradicts the active
                // canonical fingerprint ledger.
                let conflict =
                    crate::domain::candidate_contradiction(&model, &candidate).or_else(|| {
                        model.domains.iter().find_map(|domain| {
                            if domain.name == candidate.name && domain.kind != candidate.kind {
                                return Some(format!(
                                    "counterexample:{}:{}",
                                    candidate.name, domain.name
                                ));
                            }
                            for law in &candidate.laws {
                                for old in &domain.laws {
                                    if old.name == law.name
                                        && old.kind == law.kind
                                        && old.formula != law.formula
                                        && domain.name == candidate.name
                                    {
                                        return Some(format!(
                                            "counterexample:{}:{}",
                                            candidate.name, law.name
                                        ));
                                    }
                                }
                            }
                            None
                        })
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
                            *report
                                .quarantined_causes
                                .entry("no_laws".to_string())
                                .or_default() += 1;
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
                                    && stored.satisfied_by.is_none()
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
                                        && stored.satisfied_by.is_none()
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
                                *report
                                    .quarantined_causes
                                    .entry(cause.to_string())
                                    .or_default() += 1;
                                report.quarantined += 1;
                                quarantined_here += 1;
                                if auto_evidence.is_some() {
                                    on_event(DomainTrainEvent::AutoQuarantined {
                                        name: candidate.name.clone(),
                                        cause: cause.to_string(),
                                    });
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
        let quarantine_causes_here: BTreeMap<String, usize> = report
            .quarantined_causes
            .iter()
            .filter_map(|(cause, count)| {
                let before = before_quarantine_causes.get(cause).copied().unwrap_or(0);
                let delta = count.saturating_sub(before);
                (delta > 0).then(|| (cause.clone(), delta))
            })
            .collect();
        let refused_here = report.refused.saturating_sub(before_refused);
        let covered_by_here = report.covered_by_added.saturating_sub(before_covered_by);
        let status = if promoted_here > 0 {
            "admitted"
        } else if covered_by_here > 0 {
            "covered_by"
        } else if !structured_surface {
            "no_structured_surface"
        } else if quarantined_here > 0 {
            "quarantined"
        } else if refused_here > 0 {
            "refused"
        } else {
            "no_structured_surface"
        };
        witness_digests.push(hash.clone());
        let finished_key = input.key.clone();
        let observe = crate::ledger::ObserveEvent {
            model: "domain-model".to_string(),
            schema: observe_schema,
            source: input.key.clone(),
            source_hash: hash.clone(),
            evidence: observe_evidence,
            units: observe_units,
            claims: observe_claims,
            references: observe_references,
            held_out_blocks: observe_held_out_blocks,
            held_out_matched: observe_held_out_matched,
            admitted: observe_admitted,
        };
        let (observe_id, added) =
            ledger.append_once(crate::ledger::LearningEvent::Observe { observe });
        if added {
            ledger_dirty = true;
        }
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
                refused: refused_here,
                refused_causes: refused_causes_here,
                quarantine_causes: quarantine_causes_here,
                covered_by: covered_by_here,
                status: status.to_string(),
                auto_admitted: report.auto_admitted.saturating_sub(before_auto_admitted),
                auto_quarantined: report
                    .auto_quarantined
                    .saturating_sub(before_auto_quarantined),
                auto_retracted: report.auto_retracted.saturating_sub(before_auto_retracted),
                held_out_checked: report
                    .held_out_checked
                    .saturating_sub(before_held_out_checked),
                held_out_matched: report
                    .held_out_matched
                    .saturating_sub(before_held_out_matched),
                ledger_event: Some(observe_id),
            },
        );
        report.analyzed += 1;
        on_event(DomainTrainEvent::SourceFinished {
            index,
            total: total_inputs,
            key: finished_key,
            candidates: candidates_seen,
            promoted: promoted_here,
            covered_by: covered_by_here,
            quarantined: quarantined_here,
            refused: refused_here,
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
                && !domain
                    .provenance
                    .first()
                    .is_some_and(|provenance| provenance.source == source)
                && crate::schema::schema_kinds(&draft.target_schema).contains(&draft.kind.as_str())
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
            evidence: None,
            witness: None,
        }
        .seal();
        if !model.contributions.contains(&contribution) {
            model.contributions.push(contribution);
            report.contributions_added += 1;
            dirty = true;
        }
    }
    exploration.accepted = exploration
        .hypotheses
        .iter()
        .filter(|decision| decision.status == "accepted")
        .count();
    exploration.rejected = exploration
        .hypotheses
        .iter()
        .filter(|decision| decision.status == "rejected")
        .count();
    exploration.held_out_checked = exploration
        .hypotheses
        .iter()
        .map(|decision| decision.held_out_checked)
        .sum();
    exploration.held_out_matched = exploration
        .hypotheses
        .iter()
        .map(|decision| decision.held_out_matched)
        .sum();
    exploration.by_scheme = crate::explore::scheme_held_out(&model);
    exploration
        .ablations
        .extend(crate::explore::ablate_proof_derivations(&model));
    exploration.ablations.sort_by(|left, right| {
        (&left.kind, &left.target, &left.metric).cmp(&(&right.kind, &right.target, &right.metric))
    });
    exploration.ablations.dedup();
    for ablation in &exploration.ablations {
        if ledger
            .append_once(crate::ledger::LearningEvent::Ablation {
                ablation: ablation.clone(),
            })
            .1
        {
            ledger_dirty = true;
        }
    }
    for receipt in &model.conflict_receipts {
        if ledger
            .append_once(crate::ledger::LearningEvent::Conflict {
                receipt: receipt.clone(),
            })
            .1
        {
            ledger_dirty = true;
        }
    }
    if ledger_dirty {
        dirty = true;
    }
    exploration.exchanges = ledger.exchanges(Some("domain-model"));
    exploration
        .curiosity
        .extend(crate::explore::finding_curiosity(&model));
    exploration
        .curiosity
        .extend(crate::explore::unresolved_curiosity(&ledger));
    report.exploration = exploration;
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
        for receipt in &model.conflict_receipts {
            ledger.append_once(crate::ledger::LearningEvent::Conflict {
                receipt: receipt.clone(),
            });
        }
        crate::ledger::repair_shape_manifest(dir, &mut ledger)?;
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
        manifest.exchanges = ledger.exchanges(Some("domain-model"));
        crate::ledger::append_domain_projection(&mut ledger, &model)?;
        crate::ledger::save(dir, &ledger)?;
        save_domain_model(dir, &model, &manifest)?;
    } else if crate::ledger::append_domain_projection(&mut ledger, &model)? {
        crate::ledger::save(dir, &ledger)?;
    }
    report.model_id = model.model_id.clone();
    report.parent_id = model.parent_id.clone();
    report.domains_total = model.domains.len();
    report.ledger = model.ledger_stats();
    Ok(report)
}
