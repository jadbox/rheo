//! `rheo train library` and `rheo train <dir>`: learn the text-free shape model.
//!
//! The model and its file-hash manifest live under `./models/` by default
//! (override with `--model-dir` or `RHEO_MODEL_DIR`) and are git-ignored. The
//! training pass is read-only over the source tree and the global library;
//! already analyzed files are skipped by content hash in the manifest.

use rheo_host::model::{self, TrainReport};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn skip_keys_for_shape(dir: &Path) -> Result<BTreeSet<String>, String> {
    let Some(manifest) = model::load_manifest(dir)? else {
        return Ok(BTreeSet::new());
    };
    if manifest.extractor != model::MODEL_EXTRACTOR {
        return Err(format!(
            "`--skip-existing` refused: shape manifest extractor `{}` differs from `{}`; rerun without `--skip-existing`",
            manifest.extractor,
            model::MODEL_EXTRACTOR
        ));
    }
    Ok(manifest.sources.into_keys().collect())
}

fn skip_keys_for_domain(dir: &Path) -> Result<BTreeSet<String>, String> {
    let Some(manifest) = rheo_host::domain::load_domain_manifest(dir)? else {
        return Ok(BTreeSet::new());
    };
    if manifest.extractor != rheo_host::domain::DOMAIN_EXTRACTOR {
        return Err(format!(
            "`--skip-existing` refused: domain manifest extractor `{}` differs from `{}`; rerun without `--skip-existing`",
            manifest.extractor,
            rheo_host::domain::DOMAIN_EXTRACTOR
        ));
    }
    Ok(manifest.sources.into_keys().collect())
}

fn existing_shape_report(dir: &Path, skipped: usize) -> Result<TrainReport, String> {
    let existing = model::load(dir)?.unwrap_or_else(model::ShapeModel::empty);
    let (model_path, manifest_path) = model::model_paths(dir);
    Ok(TrainReport {
        model_id: existing.model_id,
        parent_id: existing.parent_id,
        skipped,
        shapes_total: existing.shapes.len(),
        model_path,
        manifest_path,
        ..TrainReport::default()
    })
}

fn existing_domain_report(
    dir: &Path,
    skipped: usize,
) -> Result<rheo_host::domain::DomainTrainReport, String> {
    let existing = rheo_host::domain::load_domain_model(dir)?
        .unwrap_or_else(rheo_host::domain::DomainModel::empty);
    let (model_path, manifest_path) = rheo_host::domain::domain_paths(dir);
    let ledger = existing.ledger_stats();
    let domains_total = existing.domains.len();
    Ok(rheo_host::domain::DomainTrainReport {
        model_id: existing.model_id,
        parent_id: existing.parent_id,
        skipped,
        domains_total,
        ledger,
        model_path,
        manifest_path,
        ..rheo_host::domain::DomainTrainReport::default()
    })
}

pub(crate) fn train_command(args: &[String]) -> Result<ExitCode, String> {
    let mut target: Option<String> = None;
    let mut model_dir: Option<PathBuf> = None;
    let mut root = PathBuf::from(".");
    let mut domain_source: Option<String> = None;
    let mut core_path: Option<PathBuf> = None;
    let mut blessed_catalog: Option<PathBuf> = None;
    let mut skip_existing = false;
    let mut json_out = false;
    let mut budget_ms = 200u64;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo train library [--skip-existing] [--model-dir DIR] [--json]\n\
                     \x20      rheo train <dir> [--model-dir DIR] [--json]\n\
                     \x20      rheo train domains [library|DIR] [--skip-existing] [--model-dir DIR] [--json]\n\
                     \x20      rheo train promote [--budget-ms N] [--model-dir DIR] [--json]\n\
                     \n\
                     Learn a text-free shape model (`shape-model.rheom`) and a file-hash\n\
                     cache (`shape-model.manifest.json`). Default model dir: ./models\n\
                     (or $RHEO_MODEL_DIR). `library` trains the shape model and the domain\n\
                     model over the full global library; `<dir>` recursively scans code and\n\
                     documents. Unchanged files whose hash matches the manifest are skipped;\n\
                     `--skip-existing` skips reading and hashing library books whose keys\n\
                     are already recorded in the manifest (refuses on extractor mismatch).\n\
                     The source tree is never modified. `usage` learns only from applied plan\n\
                     receipts with passed witnesses under --root. `--core FILE` and\n\
                     `--blessed-catalog FILE` seed domain training (library defaults:\n\
                     ./domains/core.rhl and ./domains/catalog.json)."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--model-dir" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--model-dir` requires a directory".to_string())?;
                model_dir = Some(PathBuf::from(value));
                index += 2;
            }
            "--core" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--core` requires a file".to_string())?;
                core_path = Some(PathBuf::from(value));
                index += 2;
            }
            "--blessed-catalog" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--blessed-catalog` requires a file".to_string())?;
                blessed_catalog = Some(PathBuf::from(value));
                index += 2;
            }
            "--root" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--root` requires a directory".to_string())?;
                root = PathBuf::from(value);
                index += 2;
            }
            "--skip-existing" => {
                skip_existing = true;
                index += 1;
            }
            "--budget-ms" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--budget-ms` requires milliseconds".to_string())?;
                budget_ms = value
                    .parse()
                    .map_err(|_| format!("invalid --budget-ms `{value}`"))?;
                index += 2;
            }
            "--json" => {
                json_out = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                return Err(format!("train: unknown option `{other}`"));
            }
            other => {
                if target.is_none() {
                    target = Some(other.to_string());
                } else if target.as_deref() == Some("domains") && domain_source.is_none() {
                    domain_source = Some(other.to_string());
                } else {
                    return Err(
                        "train accepts one target: `library`, `dir`, or `domains [library|dir]`"
                            .to_string(),
                    );
                }
                index += 1;
            }
        }
    }
    let target = target.ok_or("usage: rheo train library | rheo train <dir>")?;
    let dir = model::model_dir(model_dir.as_deref())?;
    if target == "promote" {
        let report = rheo_host::privacy::promote_bounded(&dir, budget_ms)?;
        if json_out {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
            );
        } else {
            println!(
                "promoted {} shape(s) from {} episode(s) ({} transition(s), {}ms, rollback {})",
                report.promoted_shapes.len(),
                report.processed_episodes,
                report.transitions,
                report.elapsed_ms,
                report.rollback_digest
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    if target == "domains" {
        let mut skipped_existing = 0usize;
        let (label, inputs) = if domain_source.as_deref() == Some("library") {
            crate::library::convert_missing_folder_pdfs(None);
            let skip = if skip_existing {
                skip_keys_for_domain(&dir)?
            } else {
                BTreeSet::new()
            };
            let (inputs, skipped) = rheo_host::learn::library_inputs_excluding(&skip)?;
            skipped_existing = skipped;
            if inputs.is_empty() && skipped_existing == 0 {
                return Err(
                    "global library is empty; add documents with `rheo add <file|folder>`"
                        .to_string(),
                );
            }
            ("library".to_string(), inputs)
        } else {
            let source_dir = match domain_source.as_deref() {
                Some(other) if other != "library" => PathBuf::from(other),
                _ => root.clone(),
            };
            let canonical = source_dir
                .canonicalize()
                .map_err(|error| format!("{}: {error}", source_dir.display()))?;
            let inputs = rheo_host::domain::scaffold_domain_inputs(&canonical)?;
            if inputs.is_empty() {
                return Err(format!(
                    "no supported domain sources under {}",
                    canonical.display()
                ));
            }
            (canonical.display().to_string(), inputs)
        };
        let core = core_path.or_else(|| {
            (domain_source.as_deref() == Some("library"))
                .then(|| PathBuf::from("domains/core.rhl"))
                .filter(|path| path.is_file())
        });
        let catalog = blessed_catalog.or_else(|| {
            (domain_source.as_deref() == Some("library"))
                .then(|| PathBuf::from("domains/catalog.json"))
                .filter(|path| path.is_file())
        });
        // Unified folding path: enfold universal laws, cross-language code
        // forms, and prose principle frames in one batched load/save.
        let is_library = domain_source.as_deref() == Some("library");
        if let Ok(mut pool) = rheo_host::privacy::load_staging(&dir) {
            let party_ref =
                rheo_host::privacy::blind_party(if is_library { "library" } else { "train" });
            let mut dirty = false;
            for input in &inputs {
                let Ok(ref text) = input.content else {
                    continue;
                };
                let origin = rheo_host::privacy::safe_origin_label(&if is_library {
                    format!("library:{}", input.key)
                } else {
                    "session:train".to_string()
                });
                let source_kind = if input.kind == "code" {
                    "code"
                } else {
                    "prose"
                };
                let (_, changed) = rheo_host::holon_router::enfold_into_pool(
                    &mut pool,
                    &party_ref,
                    &origin,
                    source_kind,
                    text,
                );
                dirty |= changed;
            }
            if dirty {
                let _ = rheo_host::privacy::save_staging(&dir, &pool);
            }
        }
        let mut accepted = Vec::new();
        let report = if inputs.is_empty() && skipped_existing > 0 {
            existing_domain_report(&dir, skipped_existing)?
        } else {
            let mut report = rheo_host::domain::train_domains_with_seeds_progress(
                &dir,
                inputs,
                core.as_deref(),
                catalog.as_deref(),
                &mut |event| print_domain_progress(&event, &mut accepted),
            )?;
            report.skipped += skipped_existing;
            report
        };
        let _ = absorb_domain_forms(&dir, &mut None)?;
        if json_out {
            println!(
                "{}",
                serde_json::to_string_pretty(&report.to_json(&label))
                    .map_err(|error| error.to_string())?
            );
        } else {
            println!(
                "trained domains {}: {} analyzed, {} skipped, {} refused; {} promoted, {} quarantined, {} expectations; {} domain(s) total",
                label,
                report.analyzed,
                report.skipped,
                report.refused,
                report.promoted,
                report.quarantined,
                report.expectations_added,
                report.domains_total
            );
            if report.auto_candidates > 0 {
                println!(
                    "  auto: {} admitted, {} quarantined, {} retracted; held-out {}/{}",
                    report.auto_admitted,
                    report.auto_quarantined,
                    report.auto_retracted,
                    report.held_out_matched,
                    report.held_out_checked
                );
            }
            for (cause, count) in &report.refused_causes {
                println!("  refused {count}: {cause}");
            }
            println!(
                "domain model: {} ({})",
                report.model_path.display(),
                report.model_id
            );
            println!(
                "  ledger: terms={} (multi-source={}, conflicts={}) · fingerprints={} (multi-source={}) · receipts={} · covered_by={}",
                report.ledger.terms,
                report.ledger.multi_source_terms,
                report.ledger.term_conflicts,
                report.ledger.fingerprints,
                report.ledger.multi_source_fingerprints,
                report.ledger.conflict_receipts,
                report.ledger.covered_by
            );
            print_exploration(&report);
            println!("manifest: {}", report.manifest_path.display());
        }
        let _ = rheo_host::form_model::refresh_holon_projections(Some(&dir))?;
        return Ok(ExitCode::SUCCESS);
    }
    let mut domain_report: Option<rheo_host::domain::DomainTrainReport> = None;
    let (label, report) = if target == "library" {
        crate::library::convert_missing_folder_pdfs(None);
        let shape_skip = if skip_existing {
            skip_keys_for_shape(&dir)?
        } else {
            BTreeSet::new()
        };
        let (inputs, shape_skipped) = rheo_host::learn::library_inputs_excluding(&shape_skip)?;
        if inputs.is_empty() && shape_skipped == 0 {
            return Err(
                "global library is empty; add documents with `rheo add <file|folder>`".to_string(),
            );
        }
        let mut report = if inputs.is_empty() {
            existing_shape_report(&dir, shape_skipped)?
        } else {
            let mut report = model::train_inputs(&dir, inputs)?;
            report.skipped += shape_skipped;
            report
        };
        let domain_skip = if skip_existing {
            skip_keys_for_domain(&dir)?
        } else {
            BTreeSet::new()
        };
        let (domain_inputs, domain_skipped) =
            rheo_host::learn::library_inputs_excluding(&domain_skip)?;
        if !domain_inputs.is_empty() {
            let core = core_path.clone().or_else(|| {
                PathBuf::from("domains/core.rhl")
                    .is_file()
                    .then(|| PathBuf::from("domains/core.rhl"))
            });
            let catalog = blessed_catalog.clone().or_else(|| {
                PathBuf::from("domains/catalog.json")
                    .is_file()
                    .then(|| PathBuf::from("domains/catalog.json"))
            });
            let mut accepted = Vec::new();
            let mut trained_domains = rheo_host::domain::train_domains_with_seeds_progress(
                &dir,
                domain_inputs,
                core.as_deref(),
                catalog.as_deref(),
                &mut |event| print_domain_progress(&event, &mut accepted),
            )?;
            trained_domains.skipped += domain_skipped;
            domain_report = Some(trained_domains);
            let mut shape_report = Some(&mut report);
            let _ = absorb_domain_forms(&dir, &mut shape_report)?;
        } else if domain_skipped > 0 {
            domain_report = Some(existing_domain_report(&dir, domain_skipped)?);
        }
        ("library".to_string(), report)
    } else if target == "usage" {
        let canonical = root
            .canonicalize()
            .map_err(|error| format!("{}: {error}", root.display()))?;
        let inputs = model::usage_inputs(&canonical)?;
        if inputs.is_empty() {
            return Err(format!(
                "no applied plan receipts under {}",
                canonical.join(".rheo/plans").display()
            ));
        }
        (
            format!("usage:{}", canonical.display()),
            model::train_inputs(&dir, inputs)?,
        )
    } else {
        let path = Path::new(&target);
        if !path.is_dir() {
            return Err(format!(
                "`{target}` is not a directory (use `rheo train library` for the global library)"
            ));
        }
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("{target}: {error}"))?;
        let report = model::train_dir(&dir, &canonical)?;
        (canonical.display().to_string(), report)
    };
    if json_out {
        let mut output = report.to_json(&label);
        if let Some(domain) = &domain_report {
            output["domains"] = domain.to_json(&label);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&output).map_err(|error| error.to_string())?
        );
    } else {
        print_report(&label, &report);
        if let Some(domain) = &domain_report {
            print_domain_report(&label, domain);
        }
    }
    let _ = rheo_host::form_model::refresh_holon_projections(Some(&dir))?;
    Ok(ExitCode::SUCCESS)
}

fn absorb_domain_forms(
    dir: &Path,
    shape_report: &mut Option<&mut model::TrainReport>,
) -> Result<usize, String> {
    let Some(domain_model) = rheo_host::domain::load_domain_model(dir)? else {
        return Ok(0);
    };
    let absorbed = rheo_host::model::absorb_domain_forms(dir, &domain_model)?;
    if absorbed > 0
        && let Some(updated) = rheo_host::model::load(dir)?
        && let Some(report) = shape_report.as_deref_mut()
    {
        report.model_id = updated.model_id.clone();
        report.parent_id = updated.parent_id.clone();
        report.shapes_total = updated.shapes.len();
        report.domain_forms_absorbed = absorbed;
    }
    Ok(absorbed)
}

fn print_domain_progress(event: &rheo_host::domain::DomainTrainEvent, accepted: &mut Vec<String>) {
    use rheo_host::domain::DomainTrainEvent;
    match event {
        DomainTrainEvent::SourceStarted {
            index,
            total,
            key,
            curiosity,
        } => {
            eprintln!("[domains] {index}/{total} processing {key} (curiosity={curiosity})");
        }
        DomainTrainEvent::HypothesisDecided {
            source,
            kind,
            name,
            status,
            cause,
        } => {
            eprintln!(
                "[explore] {status} {kind} {name} ({source}){}",
                cause
                    .as_deref()
                    .map(|cause| format!(": {cause}"))
                    .unwrap_or_default()
            );
        }
        DomainTrainEvent::CandidateSeen { name, kind, schema } => {
            eprintln!("[domains] candidate {name} [{kind}] schema={schema}");
        }
        DomainTrainEvent::AutoAccepted { name, kind, schema } => {
            if !accepted.iter().any(|existing| existing == name) {
                accepted.push(name.clone());
            }
            eprintln!("[domains] auto-accepted {name} [{kind}] schema={schema}");
        }
        DomainTrainEvent::CoveredBy {
            name,
            target,
            schema,
        } => {
            eprintln!("[domains] covered_by {name} -> {target} schema={schema}");
        }
        DomainTrainEvent::AutoQuarantined { name, cause } => {
            eprintln!("[domains] auto-quarantined {name}: {cause}");
        }
        DomainTrainEvent::SourceFinished {
            index,
            total,
            key,
            candidates,
            promoted,
            covered_by,
            quarantined,
            refused,
            skipped,
            auto_accepted,
        } => {
            if *skipped {
                eprintln!("[domains] {index}/{total} skipped (cached) {key}");
            } else {
                let accepted = accepted
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                let accepted = if accepted.is_empty() {
                    "none".to_string()
                } else {
                    accepted
                };
                let _ = auto_accepted;
                eprintln!(
                    "[domains] {index}/{total} done {key}: candidates={candidates} promoted={promoted} covered_by={covered_by} quarantined={quarantined} refused={refused}; accepted so far: {accepted}"
                );
            }
        }
    }
}

fn print_exploration(report: &rheo_host::domain::DomainTrainReport) {
    let exploration = &report.exploration;
    if exploration.curiosity.is_empty()
        && exploration.hypotheses.is_empty()
        && exploration.ablations.is_empty()
        && exploration.exchanges.is_empty()
    {
        return;
    }
    println!(
        "  exploration: {} source(s) ordered by curiosity; {} accepted, {} rejected; held-out {}/{}",
        exploration.curiosity.len(),
        exploration.accepted,
        exploration.rejected,
        exploration.held_out_matched,
        exploration.held_out_checked
    );
    for score in exploration.curiosity.iter().take(8) {
        println!(
            "    curiosity {} score={} forms={} reasons={}",
            score.source,
            score.score,
            score.forms_total,
            if score.reasons.is_empty() {
                "none".to_string()
            } else {
                score.reasons.join(",")
            }
        );
    }
    if !exploration.hypotheses.is_empty() {
        println!("    hypotheses:");
        for decision in &exploration.hypotheses {
            println!(
                "      [{}] {} {} {} @ {} {}",
                decision.status,
                decision.kind,
                decision.name,
                decision.locator,
                decision.source,
                decision
                    .cause
                    .as_deref()
                    .map(|cause| format!(" · {cause}"))
                    .unwrap_or_else(|| format!(" · {}", decision.witness))
            );
        }
    }
    if !exploration.by_scheme.is_empty() {
        for (scheme, stats) in &exploration.by_scheme {
            println!(
                "    held-out {}: {}/{} precision={}bps recall={}bps sources={}",
                scheme,
                stats.held_out_matched,
                stats.held_out_blocks,
                stats.precision_bps,
                stats.recall_bps,
                stats.sources
            );
        }
    }
    let useful = exploration
        .ablations
        .iter()
        .filter(|ablation| ablation.verdict == "useful" || ablation.verdict == "changed_schema")
        .count();
    println!(
        "    ablations: {} ({} useful); exchanges: {}",
        exploration.ablations.len(),
        useful,
        exploration.exchanges.len()
    );
    for ablation in &exploration.ablations {
        if ablation.verdict != "useful" && ablation.verdict != "changed_schema" {
            continue;
        }
        println!(
            "      {} {} {} on={} off={} delta={} [{}] {}",
            ablation.kind,
            ablation.target,
            ablation.metric,
            ablation.on,
            ablation.off,
            ablation.delta,
            ablation.verdict,
            ablation.witness
        );
    }
}

fn print_domain_report(label: &str, report: &rheo_host::domain::DomainTrainReport) {
    println!(
        "trained domains {label}: {} analyzed, {} skipped, {} refused; {} promoted, {} quarantined, {} expectations; {} domain(s) total",
        report.analyzed,
        report.skipped,
        report.refused,
        report.promoted,
        report.quarantined,
        report.expectations_added,
        report.domains_total
    );
    if report.auto_candidates > 0 {
        println!(
            "  auto: {} admitted, {} covered_by, {} quarantined, {} retracted; held-out {}/{}",
            report.auto_admitted,
            report.covered_by_added,
            report.auto_quarantined,
            report.auto_retracted,
            report.held_out_matched,
            report.held_out_checked
        );
    }
    for (cause, count) in &report.quarantined_causes {
        println!("  quarantined {count}: {cause}");
    }
    for (cause, count) in &report.refused_causes {
        println!("  refused {count}: {cause}");
    }
    println!(
        "domain model: {} ({})",
        report.model_path.display(),
        report.model_id
    );
    println!(
        "  ledger: terms={} (multi-source={}, conflicts={}) · fingerprints={} (multi-source={}) · receipts={} · covered_by={}",
        report.ledger.terms,
        report.ledger.multi_source_terms,
        report.ledger.term_conflicts,
        report.ledger.fingerprints,
        report.ledger.multi_source_fingerprints,
        report.ledger.conflict_receipts,
        report.ledger.covered_by
    );
    print_exploration(report);
    println!("domain manifest: {}", report.manifest_path.display());
}

fn print_report(label: &str, report: &TrainReport) {
    println!(
        "trained {label}: {} analyzed, {} skipped, {} refused; {} new shape(s), {} merged, {} total",
        report.analyzed,
        report.skipped,
        report.refused,
        report.shapes_added,
        report.shapes_merged,
        report.shapes_total
    );
    for (cause, count) in &report.refused_causes {
        println!("  refused {count}: {cause}");
    }
    println!(
        "model: {} ({})",
        report.model_path.display(),
        report.model_id
    );
    println!("manifest: {}", report.manifest_path.display());
}

fn report_shape_model(dir: &Path) -> Result<Option<rheo_host::model::ShapeModel>, String> {
    if let Some(ledger) = rheo_host::ledger::load(dir)?
        && let Some(model) = ledger.fold_shape_model()?
    {
        return Ok(Some(model));
    }
    model::load(dir)
}

fn report_domain_model(dir: &Path) -> Result<Option<rheo_host::domain::DomainModel>, String> {
    if let Some(ledger) = rheo_host::ledger::load(dir)?
        && let Some(model) = ledger.fold_domain_model()?
    {
        return Ok(Some(model));
    }
    rheo_host::domain::load_domain_model(dir)
}

fn relation_closure_json(
    catalog: &rheo_reason::form_spec::FormCatalog,
    id: &str,
) -> Option<Vec<serde_json::Value>> {
    catalog.relation_closure(id).map(|fields| {
        fields
            .into_iter()
            .map(|field| {
                serde_json::json!({
                    "id": field.id,
                    "requires": field.requires,
                    "conflicts": field.conflicts,
                    "used_by": field.used_by,
                    "provides": field.provides,
                    "provenance": field.provenance,
                    "tier": field.tier,
                })
            })
            .collect()
    })
}

pub(crate) fn model_command(args: &[String]) -> Result<ExitCode, String> {
    let mut action: Option<String> = None;
    let mut retract_id: Option<String> = None;
    let mut finding_query: Option<String> = None;
    let mut unfold_target: Option<String> = None;
    let mut verb_target: Option<String> = None;
    let mut surface: Option<String> = None;
    let mut source: Option<String> = None;
    let mut kind: Option<String> = None;
    let mut span: Option<String> = None;
    let mut text: Option<String> = None;
    let mut outcome: Option<String> = None;
    let mut witness: Option<String> = None;
    let mut connect_targets: Vec<String> = Vec::new();
    let mut consumer_request: Option<(rheo_host::form_order::OrderConsumer, String)> = None;
    let mut code_path: Option<PathBuf> = None;
    let mut reason: Option<String> = None;
    let mut model_dir: Option<PathBuf> = None;
    let mut json_out = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo model forms|compact|scrub-privacy|verify|stats|show|construction|domains|findings [QUERY]|ledger|retract <domain_id>|movement|connect <form>...|unfold <form|key> [--surface NAME]|enfold <form|key> --source SOURCE --span SPAN [--kind KIND] [--text TEXT]|feedback <form> --outcome TEXT --witness TEXT [--reason TEXT] [--model-dir DIR] [--json]\n\
                     \n\
                     Inspect the local learned shape model (`shape-model.rheom`), domain\n\
                     model (`domain-model.rheom`), and append-only learning ledger\n\
                     (`learning-ledger.rheom`). Default model dir: ./models (or\n\
                     $RHEO_MODEL_DIR). `construction` lists loop skeletons; `domains` lists\n\
                     promoted theories, quarantined candidates, expectations, and plans;\n\
                     `findings` projects canonical term/claim findings with exact spans and\n\
                     resolves an optional QUERY; `ledger` lists content-addressed\n\
                     observe/propose/judge/conflict/exchange/ablation/retract events.\n\
                     `retract` appends a retraction receipt so a false-positive domain stays\n\
                     in history but no longer answers; `movement` measures the whole\n\
                     holomovement with denominators and a stable digest; `connect <form>...`\n\
                     returns the highest connecting form, frontier or named refusal with\n\
                     common core, differences, parent bindings and active-information\n\
                     receipt (`--plan|--answer|--test REQUEST` ranks connectors by the\n\
                     selected consumer's artifact counterfactual);\n\
                     `unfold <form|key>\n\
                     --surface NAME` reconstructs prose, code, plan, test, answer, game_loop,\n\
                     cli_pipeline, http_route or storage_flow; `enfold <form|key>\n\
                     --source SOURCE --span SPAN` attaches a cited source span to a catalog\n\
                     form and returns the round-trippable holon receipt; `feedback <form>\n\
                     --outcome TEXT --witness TEXT` records a lower-level verified retraction\n\
                     for a catalog form and its dependents (use `retract` for domains)."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--model-dir" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--model-dir` requires a directory".to_string())?;
                model_dir = Some(PathBuf::from(value));
                index += 2;
            }
            "--code" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--code` requires a file path".to_string())?;
                code_path = Some(PathBuf::from(value));
                index += 2;
            }
            "--reason" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--reason` requires text".to_string())?;
                reason = Some(value.clone());
                index += 2;
            }
            "--plan" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--plan` requires a request".to_string())?;
                consumer_request =
                    Some((rheo_host::form_order::OrderConsumer::Plan, value.clone()));
                index += 2;
            }
            "--answer" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--answer` requires a request".to_string())?;
                consumer_request =
                    Some((rheo_host::form_order::OrderConsumer::Answer, value.clone()));
                index += 2;
            }
            "--test" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--test` requires a request".to_string())?;
                consumer_request =
                    Some((rheo_host::form_order::OrderConsumer::Test, value.clone()));
                index += 2;
            }
            "--surface" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--surface` requires a surface name".to_string())?;
                surface = Some(value.clone());
                index += 2;
            }
            "--source" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--source` requires a source identifier or path".to_string())?;
                source = Some(value.clone());
                index += 2;
            }
            "--kind" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--kind` requires a source kind".to_string())?;
                kind = Some(value.clone());
                index += 2;
            }
            "--span" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--span` requires a source span".to_string())?;
                span = Some(value.clone());
                index += 2;
            }
            "--text" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--text` requires the cited passage".to_string())?;
                text = Some(value.clone());
                index += 2;
            }
            "--outcome" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--outcome` requires an outcome label".to_string())?;
                outcome = Some(value.clone());
                index += 2;
            }
            "--witness" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--witness` requires a witness identifier".to_string())?;
                witness = Some(value.clone());
                index += 2;
            }
            "--json" => {
                json_out = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                return Err(format!("model: unknown option `{other}`"));
            }
            other => {
                if action.is_none() {
                    action = Some(other.to_string());
                } else if action.as_deref() == Some("retract") && retract_id.is_none() {
                    retract_id = Some(other.to_string());
                } else if action.as_deref() == Some("findings") && finding_query.is_none() {
                    finding_query = Some(other.to_string());
                } else if action.as_deref() == Some("unfold") && unfold_target.is_none() {
                    unfold_target = Some(other.to_string());
                } else if matches!(action.as_deref(), Some("enfold" | "feedback"))
                    && verb_target.is_none()
                {
                    verb_target = Some(other.to_string());
                } else if action.as_deref() == Some("connect") {
                    connect_targets.push(other.to_string());
                } else {
                    return Err(
                        "model accepts one action: verify, stats, show, construction, domains, findings [QUERY], ledger, retract <domain_id>, movement, connect <form>..., unfold <form|key>, enfold <form|key>, or feedback <form>"
                            .to_string(),
                    );
                }
                index += 1;
            }
        }
    }
    let action = action.ok_or(
        "usage: rheo model compact|scrub-privacy|verify|stats|show|construction|domains|findings [QUERY]|ledger|retract <domain_id>|movement|connect <form>...|unfold <form|key> [--surface NAME]|enfold <form|key> --source SOURCE --span SPAN [--kind KIND] [--text TEXT]|feedback <form> --outcome TEXT --witness TEXT [--model-dir DIR] [--json]",
    )?;
    let dir = model::model_dir(model_dir.as_deref())?;
    let (model_path, manifest_path) = model::model_paths(&dir);
    match action.as_str() {
        "compact" => {
            let (dropped, before_bytes, after_bytes) = rheo_host::ledger::compact(&dir)?;
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "dropped_projections": dropped,
                        "before_bytes": before_bytes,
                        "after_bytes": after_bytes,
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "compacted {}: dropped {} superseded projection(s) ({} -> {} bytes)",
                    dir.display(),
                    dropped,
                    before_bytes,
                    after_bytes
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "scrub-privacy" => {
            let report = rheo_host::privacy::scrub_model_dir(&dir)?;
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "scrubbed {}: dropped {} surface(s), blinded {} source(s), hashed {} query(s), rebuilt {} event(s)",
                    dir.display(),
                    report.surfaces_dropped,
                    report.sources_blinded,
                    report.queries_hashed,
                    report.events_rebuilt
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "verify" => {
            let snapshot = rheo_host::form_model::load_snapshot(Some(&dir))?;
            if snapshot.shape_model.is_none() && snapshot.domain_model.is_none() {
                return Err(format!("no shape or domain model at {}", dir.display()));
            }
            let shape = snapshot.shape_model.as_ref();
            let domain_model = snapshot.domain_model.as_ref();
            let ledger = snapshot.learning_ledger.as_ref();
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "snapshot_digest": &snapshot.snapshot_digest,
                        "holomovement_digest": &snapshot.holomovement_digest,
                        "catalog_digest": snapshot.catalog_digest(),
                        "layers": {
                            "shape": &snapshot.shape,
                            "domain": &snapshot.domain,
                            "structural": &snapshot.structural,
                            "guide": &snapshot.guide,
                            "ledger": &snapshot.ledger,
                        },
                        "model_id": shape.map(|model| model.model_id.clone()),
                        "parent_id": shape.and_then(|model| model.parent_id.clone()),
                        "shapes": shape.map(|model| model.shapes.len()),
                        "relations": shape.map(|model| model.relations.len()),
                        "sections": shape.map(|model| model.sections.len()),
                        "manifest": snapshot.shape_manifest.is_some(),
                        "domain_model_id": domain_model.map(|model| model.model_id.clone()),
                        "domain_parent_id": domain_model.and_then(|model| model.parent_id.clone()),
                        "domains": domain_model.map(|model| model.domains.len()),
                        "candidates": domain_model.map(|model| model.candidates.len()),
                        "expectations": domain_model.map(|model| model.expectations.len()),
                        "plans": domain_model.map(|model| model.plans.len()),
                        "links": domain_model.map(|model| model.links.len()),
                        "retracted": domain_model.map(|model| model.retracted.len()),
                        "terms": domain_model.map(|model| model.terms.len()),
                        "fingerprints": domain_model.map(|model| model.fingerprints.len()),
                        "conflict_receipts": domain_model.map(|model| model.conflict_receipts.len()),
                        "contributions": domain_model.map(|model| model.contributions.len()),
                        "ledger_id": ledger.map(|ledger| ledger.ledger_id.clone()),
                        "ledger_events": ledger.map(|ledger| ledger.events.len()),
                        "domain_manifest": snapshot.domain_manifest.is_some(),
                        "model": model_path.display().to_string(),
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                if let Some(model) = shape {
                    println!(
                        "verified {} ({} shapes, {} relations, {})",
                        model_path.display(),
                        model.shapes.len(),
                        model.relations.len(),
                        model.model_id
                    );
                }
                if let Some(domain_model) = domain_model {
                    println!(
                        "verified {} ({} domains, {} candidates, {} expectations, {})",
                        rheo_host::domain::domain_paths(&dir).0.display(),
                        domain_model.domains.len(),
                        domain_model.candidates.len(),
                        domain_model.expectations.len(),
                        domain_model.model_id
                    );
                }
                if let Some(ledger) = ledger {
                    println!(
                        "verified {} ({} events, {})",
                        rheo_host::ledger::ledger_path(&dir).display(),
                        ledger.events.len(),
                        ledger.ledger_id
                    );
                }
                if snapshot.structural.present {
                    println!(
                        "verified {} ({} spatial, {} kinetic, {} templates, {})",
                        dir.join(rheo_host::form_model::STRUCTURAL_FILE).display(),
                        snapshot.structural.spatial,
                        snapshot.structural.kinetic,
                        snapshot.structural.templates,
                        snapshot
                            .structural
                            .model_id
                            .as_deref()
                            .unwrap_or("no model_id"),
                    );
                }
                if snapshot.guide.present {
                    println!(
                        "verified {} ({} forms, {})",
                        dir.join(rheo_host::form_model::GUIDE_FILE).display(),
                        snapshot.guide.forms,
                        snapshot.guide.digest.as_deref().unwrap_or("?"),
                    );
                }
                println!("model snapshot: {}", snapshot.snapshot_digest);
            }
            Ok(ExitCode::SUCCESS)
        }
        "stats" => {
            let model = report_shape_model(&dir)?;
            let domain_model = report_domain_model(&dir)?;
            if model.is_none() && domain_model.is_none() {
                return Err(format!("no shape or domain model at {}", dir.display()));
            }
            let manifest = model::load_manifest(&dir)?;
            let ledger = rheo_host::ledger::load(&dir)?;
            let sources = manifest
                .as_ref()
                .map(|manifest| manifest.sources.len())
                .unwrap_or(0);
            let last_receipt = manifest
                .as_ref()
                .and_then(|manifest| manifest.last_receipt.clone());
            if json_out {
                let mut payload = if let Some(model) = &model {
                    serde_json::json!({
                        "status": "ok",
                        "model_id": model.model_id,
                        "parent_id": model.parent_id,
                        "shapes": model.shapes.len(),
                        "relations": model.relations.len(),
                        "schemes": model.scheme_counts(),
                        "support": model.support_by_scheme(),
                        "surface_bindings": model.surface_bindings.len(),
                        "sections": model.sections.len(),
                        "provenance_sources": model.provenance_sources().len(),
                        "manifest_sources": sources,
                        "last_receipt": last_receipt,
                        "model": model_path.display().to_string(),
                        "manifest": manifest_path.display().to_string(),
                    })
                } else {
                    serde_json::json!({
                        "status": "ok",
                        "model": model_path.display().to_string(),
                        "manifest": manifest_path.display().to_string(),
                    })
                };
                if let Some(ledger) = &ledger {
                    payload["ledger"] = serde_json::json!({
                        "ledger_id": ledger.ledger_id,
                        "events": ledger.events.len(),
                        "kinds": ledger.event_kinds(),
                    });
                }
                if let Some(domain_model) = &domain_model {
                    payload["domain"] = serde_json::json!({
                        "model_id": domain_model.model_id,
                        "parent_id": domain_model.parent_id,
                        "domains": domain_model.domains.len(),
                        "active_domains": domain_model.domains.iter().filter(|domain| !domain_model.is_retracted(&domain.id)).count(),
                        "candidates": domain_model.candidates.len(),
                        "expectations": domain_model.expectations.len(),
                        "plans": domain_model.plans.len(),
                        "links": domain_model.links.len(),
                        "retracted": domain_model.retracted.len(),
                        "ledger": domain_model.ledger_stats(),
                        "model": rheo_host::domain::domain_paths(&dir).0.display().to_string(),
                        "manifest": rheo_host::domain::domain_paths(&dir).1.display().to_string(),
                    });
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).map_err(|error| error.to_string())?
                );
            } else {
                if let Some(model) = &model {
                    println!("model: {} ({})", model_path.display(), model.model_id);
                    println!(
                        "shapes: {} · relations: {} · bindings: {} · sections: {} · sources: {} (manifest {})",
                        model.shapes.len(),
                        model.relations.len(),
                        model.surface_bindings.len(),
                        model.sections.len(),
                        model.provenance_sources().len(),
                        sources
                    );
                    for (scheme, support) in model.support_by_scheme() {
                        println!(
                            "  {scheme}: shapes={} supported={} single_source={} support={} sources={} bindings={}",
                            support.get("shapes").copied().unwrap_or(0),
                            support.get("supported_shapes").copied().unwrap_or(0),
                            support.get("single_source_shapes").copied().unwrap_or(0),
                            support.get("provenance").copied().unwrap_or(0),
                            support.get("sources").copied().unwrap_or(0),
                            support.get("surface_bindings").copied().unwrap_or(0)
                        );
                    }
                }
                if let Some(ledger) = &ledger {
                    println!(
                        "learning ledger: {} ({} events, {})",
                        rheo_host::ledger::ledger_path(&dir).display(),
                        ledger.events.len(),
                        ledger.ledger_id
                    );
                }
                if let Some(domain_model) = &domain_model {
                    let stats = domain_model.ledger_stats();
                    println!(
                        "domain model: {} ({})",
                        rheo_host::domain::domain_paths(&dir).0.display(),
                        domain_model.model_id
                    );
                    println!(
                        "domain ledger: terms={} (multi-source={}, conflicts={}) · fingerprints={} (multi-source={}, spans={}) · receipts={} · covered_by={} · contributions={}",
                        stats.terms,
                        stats.multi_source_terms,
                        stats.term_conflicts,
                        stats.fingerprints,
                        stats.multi_source_fingerprints,
                        stats.fingerprint_spans,
                        stats.conflict_receipts,
                        stats.covered_by,
                        stats.active_contributions
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "show" => {
            let model = model::load(&dir)?
                .ok_or_else(|| format!("no shape model at {}", model_path.display()))?;
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&model).map_err(|error| error.to_string())?
                );
            } else {
                println!("model {} (parent {:?})", model.model_id, model.parent_id);
                for shape in model.ranked_shapes() {
                    let rank = match model.shape_support(shape) {
                        rheo_host::model::ShapeSupport::Supported => "supported",
                        rheo_host::model::ShapeSupport::SingleSource => "single-source",
                    };
                    println!(
                        "  {} [{}] [{}] {} source(s)",
                        shape.id,
                        shape.scheme,
                        rank,
                        model.shape_sources(shape)
                    );
                    if shape.scheme == "construction" {
                        println!(
                            "    name: {} · constraints: {}",
                            shape.pattern["name"].as_str().unwrap_or("?"),
                            shape.constraints.join(", ")
                        );
                        for (role, ty) in &shape.slots {
                            println!("    slot {role}: {ty}");
                        }
                    }
                }
                if !model.surface_bindings.is_empty() {
                    println!("surface bindings:");
                    for binding in &model.surface_bindings {
                        println!(
                            "  {} {} -> {}",
                            binding["shape"].as_str().unwrap_or("?"),
                            binding["role"].as_str().unwrap_or("?"),
                            binding["surface"].as_str().unwrap_or("?")
                        );
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "construction" => {
            let model = model::load(&dir)?
                .ok_or_else(|| format!("no shape model at {}", model_path.display()))?;
            let shapes: Vec<&rheo_host::model::ShapeRecord> = model
                .shapes
                .iter()
                .filter(|shape| shape.scheme == "construction")
                .collect();
            if json_out {
                let rows: Vec<_> = shapes
                    .iter()
                    .map(|shape| {
                        let bindings: Vec<_> = model
                            .surface_bindings
                            .iter()
                            .filter(|binding| binding["shape"].as_str() == Some(shape.id.as_str()))
                            .cloned()
                            .collect();
                        serde_json::json!({
                            "id": shape.id,
                            "name": shape.pattern["name"],
                            "generalized": shape.pattern["generalized"].as_bool().unwrap_or(false),
                            "slots": shape.slots,
                            "constraints": shape.constraints,
                            "pattern": shape.pattern,
                            "surface_bindings": bindings,
                            "witnesses": shape.provenance.len(),
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "model_id": model.model_id,
                        "constructions": rows,
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else if shapes.is_empty() {
                println!("no construction shapes in {}", model.model_id);
            } else {
                for shape in shapes {
                    println!(
                        "{} {} ({})",
                        shape.id,
                        shape.pattern["name"].as_str().unwrap_or("?"),
                        shape.provenance.len()
                    );
                    println!("  constraints: {}", shape.constraints.join(", "));
                    for (role, ty) in &shape.slots {
                        println!("  slot {role}: {ty}");
                    }
                    for binding in model
                        .surface_bindings
                        .iter()
                        .filter(|binding| binding["shape"].as_str() == Some(shape.id.as_str()))
                    {
                        println!(
                            "  surface {} -> {}",
                            binding["role"].as_str().unwrap_or("?"),
                            binding["surface"].as_str().unwrap_or("?")
                        );
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "forms" => {
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&rheo_host::holon_router::forms_report_json(&dir))
                        .map_err(|error| error.to_string())?
                );
            } else {
                println!("{}", rheo_host::holon_router::render_forms_report(&dir));
            }
            Ok(ExitCode::SUCCESS)
        }
        "domains" => {
            let domain_model = report_domain_model(&dir)?.ok_or_else(|| {
                format!(
                    "no domain model at {}",
                    rheo_host::domain::domain_paths(&dir).0.display()
                )
            })?;
            let manifest = rheo_host::domain::load_domain_manifest(&dir)?;
            if json_out {
                let sources = manifest
                    .as_ref()
                    .map(|manifest| manifest.sources.clone())
                    .unwrap_or_default();
                let covered_by: Vec<_> = domain_model
                    .contributions
                    .iter()
                    .filter(|contribution| contribution.relation == "covered_by")
                    .cloned()
                    .collect();
                let mut exchanges = manifest
                    .as_ref()
                    .map(|manifest| manifest.exchanges.clone())
                    .unwrap_or_default();
                if let Some(shape_manifest) = rheo_host::model::load_manifest(&dir)? {
                    exchanges.extend(shape_manifest.exchanges);
                }
                if let Some(ledger) = rheo_host::ledger::load(&dir)? {
                    exchanges.extend(ledger.exchanges(None));
                }
                exchanges.sort();
                exchanges.dedup();
                let conflicts: Vec<_> = domain_model
                    .candidates
                    .iter()
                    .filter(|candidate| {
                        candidate.cause.as_deref().is_some_and(|cause| {
                            cause.starts_with("counterexample") || cause.contains("conflict")
                        })
                    })
                    .map(|candidate| {
                        serde_json::json!({
                            "candidate_id": candidate.id,
                            "name": candidate.name,
                            "kind": candidate.kind,
                            "status": candidate.status,
                            "cause": candidate.cause,
                        })
                    })
                    .collect();
                let source_status: Vec<_> = sources
                    .iter()
                    .map(|(source, row)| {
                        serde_json::json!({
                            "source": source,
                            "status": row.status,
                            "candidates": row.candidates,
                            "promoted": row.promoted,
                            "covered_by": row.covered_by,
                            "quarantined": row.quarantined,
                            "refused": row.refused,
                            "quarantine_causes": row.quarantine_causes,
                            "refused_causes": row.refused_causes,
                            "held_out_checked": row.held_out_checked,
                            "held_out_matched": row.held_out_matched,
                        })
                    })
                    .collect();
                let domain_sources: Vec<_> = domain_model
                    .domains
                    .iter()
                    .map(|domain| {
                        let source = domain
                            .provenance
                            .first()
                            .map(|provenance| provenance.source.clone())
                            .unwrap_or_default();
                        let status = sources
                            .get(&source)
                            .map(|row| row.status.clone())
                            .unwrap_or_default();
                        serde_json::json!({
                            "domain": domain.name,
                            "kind": domain.kind,
                            "source": source,
                            "source_status": status,
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "model_id": domain_model.model_id,
                        "parent_id": domain_model.parent_id,
                        "domains": domain_model.domains,
                        "domain_sources": domain_sources,
                        "sources": sources,
                        "source_status": source_status,
                        "candidates": domain_model.candidates,
                        "expectations": domain_model.expectations,
                        "plans": domain_model.plans,
                        "links": domain_model.links,
                        "retracted": domain_model.retracted,
                        "evidence": domain_model.evidence,
                        "contributions": domain_model.contributions,
                        "terms": domain_model.terms,
                        "fingerprints": domain_model.fingerprints,
                        "conflict_receipts": domain_model.conflict_receipts,
                        "ledger": domain_model.ledger_stats(),
                        "exchanges": exchanges,
                        "covered_by": covered_by,
                        "conflicts": conflicts,
                        "summary": {
                            "domains": domain_model.domains.len(),
                            "active_domains": domain_model.domains.iter().filter(|domain| !domain_model.is_retracted(&domain.id)).count(),
                            "sources": sources.len(),
                            "contributions": domain_model.contributions.len(),
                            "terms": domain_model.terms.len(),
                            "term_conflicts": domain_model.terms.iter().filter(|term| term.kind == "conflict").count(),
                            "fingerprints": domain_model.fingerprints.len(),
                            "multi_source_fingerprints": domain_model.fingerprints.iter().filter(|fingerprint| fingerprint.support > 1).count(),
                            "conflict_receipts": domain_model.conflict_receipts.len(),
                            "exchanges": exchanges.len(),
                            "covered_by": covered_by.len(),
                            "conflicts": conflicts.len(),
                        },
                        "last_receipt": manifest.as_ref().and_then(|manifest| manifest.last_receipt.clone()),
                        "model": rheo_host::domain::domain_paths(&dir).0.display().to_string(),
                        "manifest": rheo_host::domain::domain_paths(&dir).1.display().to_string(),
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "domain model: {} ({})",
                    domain_model.model_id,
                    domain_model.domains.len()
                );
                let ledger = domain_model.ledger_stats();
                println!(
                    "  ledger: terms={} (multi-source={}, conflicts={}) · fingerprints={} (multi-source={}) · receipts={} · covered_by={}",
                    ledger.terms,
                    ledger.multi_source_terms,
                    ledger.term_conflicts,
                    ledger.fingerprints,
                    ledger.multi_source_fingerprints,
                    ledger.conflict_receipts,
                    ledger.covered_by
                );
                for domain in &domain_model.domains {
                    println!(
                        "  {} [{}] {} law(s) · {:?} · expectation {}{}",
                        domain.display,
                        domain.tier,
                        domain.laws.len(),
                        domain.scope,
                        domain.expectation_id,
                        if domain_model.is_retracted(&domain.id) {
                            " · retracted"
                        } else {
                            ""
                        }
                    );
                    for relation in &domain.relations {
                        println!("    {} {} -> {}", relation.kind, relation.from, relation.to);
                    }
                    for law in &domain.laws {
                        println!("    law {}: {}", law.name, law.formula);
                    }
                }
                for candidate in &domain_model.candidates {
                    println!(
                        "  candidate {} [{}] {}{}",
                        candidate.name,
                        candidate.status,
                        candidate.cause.as_deref().unwrap_or(""),
                        if candidate.status == "quarantined" {
                            " (quarantined)"
                        } else {
                            ""
                        }
                    );
                }
                for expectation in &domain_model.expectations {
                    println!(
                        "  expectation {} {} {} -> {} ({})",
                        expectation.id,
                        expectation.kind,
                        expectation.host_kind,
                        expectation.role,
                        if expectation.satisfied_by.is_some() {
                            "satisfied"
                        } else {
                            "open"
                        }
                    );
                }
                for link in &domain_model.links {
                    println!(
                        "  link {} -> shape {} ({})",
                        link.domain_id, link.shape_id, link.witness
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "findings" => {
            if let Some(path) = &code_path {
                let text = std::fs::read_to_string(path)
                    .map_err(|error| format!("{}: {error}", path.display()))?;
                let findings = rheo_host::finding::code_findings(path, &text);
                if json_out {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "status": "ok",
                            "path": path.display().to_string(),
                            "findings": findings,
                        }))
                        .map_err(|error| error.to_string())?
                    );
                } else if findings.is_empty() {
                    println!("no code findings in {}", path.display());
                } else {
                    for finding in &findings {
                        println!(
                            "{} [{}] {} {} {} spans={}",
                            finding.id,
                            finding.form,
                            finding.key,
                            finding.status,
                            finding.tier,
                            finding.spans.len()
                        );
                    }
                }
                return Ok(ExitCode::SUCCESS);
            }
            let domain_model = report_domain_model(&dir)?.ok_or_else(|| {
                format!(
                    "no domain model at {}",
                    rheo_host::domain::domain_paths(&dir).0.display()
                )
            })?;
            let findings: Vec<_> = match &finding_query {
                Some(query) => domain_model.lookup_findings(query),
                None => domain_model.findings(),
            };
            let forms = report_shape_model(&dir)
                .ok()
                .flatten()
                .map(|shape| domain_model.form_efficacy(&shape))
                .unwrap_or_default();
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "model_id": domain_model.model_id,
                        "query": finding_query,
                        "findings": findings,
                        "forms": forms,
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else if findings.is_empty() {
                match &finding_query {
                    Some(query) => println!("no finding matched `{query}`"),
                    None => println!("no findings in {}", domain_model.model_id),
                }
            } else {
                for finding in &findings {
                    println!(
                        "{} [{}] {} support={} tier={} status={} spans={}",
                        finding.id,
                        finding.form,
                        finding.key,
                        finding.support,
                        finding.tier,
                        finding.status,
                        finding.spans.len()
                    );
                    if let Some(span) = finding.spans.first() {
                        println!(
                            "  witness {} {} {}",
                            span.source, span.locator, span.source_hash
                        );
                    }
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "ledger" => {
            let ledger = rheo_host::ledger::load(&dir)?.unwrap_or_default();
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "ledger_id": ledger.ledger_id,
                        "semantics": ledger.semantics,
                        "root": ledger.root,
                        "events": ledger.events.len(),
                        "kinds": ledger.event_kinds(),
                        "exchanges": ledger.exchanges(None),
                        "conflict_receipts": ledger.conflict_receipts(),
                        "observations": ledger.observations(None),
                        "ablations": ledger.ablate(),
                        "retractions": ledger.retractions(),
                        "unresolved_questions": ledger.unresolved_questions(),
                        "queries": ledger.queries(),
                        "feedback": ledger.feedback(),
                        "outcomes": ledger.outcomes(),
                        "holomovement_digest": ledger.holomovement_digest(),
                        "event_log": ledger.events,
                        "model": rheo_host::ledger::ledger_path(&dir).display().to_string(),
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "ledger: {} ({} events) · {}",
                    rheo_host::ledger::ledger_path(&dir).display(),
                    ledger.events.len(),
                    ledger.ledger_id
                );
                for (kind, count) in ledger.event_kinds() {
                    println!("  {kind}: {count}");
                }
                for exchange in ledger.exchanges(None) {
                    println!(
                        "  exchange {} {} -> {} [{}] ({}): {}",
                        exchange.id,
                        exchange.teacher,
                        exchange.student,
                        exchange.kind,
                        exchange.count,
                        exchange.witness
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        "movement" | "holon" => {
            let snapshot = rheo_host::form_model::load_snapshot(Some(&dir))?;
            let report = rheo_host::form_movement::movement_report(&snapshot)?;
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "holomovement {} · {} forms · {} active domain laws · {} surfaces · {} re-enfoldments",
                    report.holomovement_digest,
                    report.forms_activated,
                    report.domain_insights,
                    report.projected_surfaces,
                    report.re_enfoldments
                );
                println!(
                    "distinctions: {} · causal digests: {} · outcomes: {} · retractions: {} · refusals: {} · movement: {}",
                    report.distinct_distinctions,
                    report.causal_digests,
                    report.outcomes,
                    report.retractions,
                    report.refusals,
                    report.movement_digest
                );
                println!(
                    "order: {} · height {} · {} first-order connector(s) · {} higher-order form(s) (max level {}) · {}",
                    report.order_digest,
                    report.order_height,
                    report.first_order_connectors,
                    report.higher_orders,
                    report.higher_order_max_level,
                    report.higher_order_digest
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "connect" => {
            if connect_targets.is_empty() {
                return Err(
                    "usage: rheo model connect <form>... [--model-dir DIR] [--json]".to_string(),
                );
            }
            let snapshot = rheo_host::form_model::load_snapshot(Some(&dir))?;
            let report = match &consumer_request {
                Some((consumer, request)) => rheo_host::form_order::connect_report_for_consumer(
                    &snapshot,
                    &connect_targets,
                    Some(request),
                    *consumer,
                )?,
                None => rheo_host::form_order::connect_report(&snapshot, &connect_targets)?,
            };
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "order {} · {} · height {}",
                    report.order_digest, report.status, report.order_height
                );
                let print_connector = |connector: &rheo_host::form_order::ConnectorReport| {
                    println!(
                        "connector {} [{}] members: {}",
                        connector.id,
                        connector.tier,
                        connector
                            .members
                            .iter()
                            .map(|member| member.id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    if !connector.uncovered.is_empty() {
                        println!(
                            "  uncovered: {}",
                            connector
                                .uncovered
                                .iter()
                                .map(|member| member.id.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        );
                    }
                    println!(
                        "  common: {} slot(s), {} effect(s), {} requires, {} obligation(s); differences: {}",
                        connector.common.slots.len(),
                        connector.common.effects.len(),
                        connector.common.requires.len(),
                        connector.common.obligations.len(),
                        connector.differences.len()
                    );
                    println!(
                        "  body: {} · common: {} · differences: {}",
                        connector.body.variant,
                        if connector.body.common.is_empty() {
                            "none".to_string()
                        } else {
                            connector.body.common.join(", ")
                        },
                        connector.body.differences
                    );
                    if !connector.scope_conflicts.is_empty() {
                        println!(
                            "  scope conflicts: {}",
                            connector
                                .scope_conflicts
                                .iter()
                                .map(|conflict| format!(
                                    "{} excludes {} from {}",
                                    conflict.parent, conflict.excludes, conflict.conflicts_with
                                ))
                                .collect::<Vec<_>>()
                                .join("; ")
                        );
                    }
                };
                if let Some(connector) = &report.connector {
                    print_connector(connector);
                }
                for connector in &report.frontier {
                    print_connector(connector);
                }
                if let Some(refusal) = &report.refusal {
                    let mut detail = refusal.kind.clone();
                    if let Some(count) = refusal.count {
                        detail.push_str(&format!(" ({count})"));
                    }
                    if !refusal.members.is_empty() {
                        detail.push_str(&format!(
                            " · members: {}",
                            refusal
                                .members
                                .iter()
                                .map(|member| member.id.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    if !refusal.distinguishing.is_empty() {
                        detail.push_str(&format!(
                            " · {} distinguishing atom(s)",
                            refusal.distinguishing.len()
                        ));
                    }
                    println!("refused: {detail}");
                }
                println!(
                    "active information: {} · {}",
                    report.active_information.status, report.active_information.witness
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "unfold" => {
            let target = unfold_target
                .as_deref()
                .ok_or("usage: rheo model unfold <form|key> --surface NAME")?;
            let snapshot = rheo_host::form_model::load_snapshot(Some(&dir))?;
            let catalog = &snapshot.compiled.catalog;
            let form = catalog
                .all()
                .find(|form| {
                    form.id == target || rheo_reason::higher_form::form_key(form).0 == target
                })
                .ok_or_else(|| format!("model unfold: form or key `{target}` not found"))?;
            let surface_name = surface.as_deref().unwrap_or("prose");
            let surface = match surface_name {
                "prose" => rheo_reason::holomovement::ProjectionSurface::Prose,
                "code" => rheo_reason::holomovement::ProjectionSurface::Code,
                "plan" => rheo_reason::holomovement::ProjectionSurface::Plan,
                "test" => rheo_reason::holomovement::ProjectionSurface::Test,
                "answer" => rheo_reason::holomovement::ProjectionSurface::Answer,
                "game_loop" => rheo_reason::holomovement::ProjectionSurface::GameLoop,
                "cli_pipeline" => rheo_reason::holomovement::ProjectionSurface::CliPipeline,
                "http_route" => rheo_reason::holomovement::ProjectionSurface::HttpRoute,
                "storage_flow" => rheo_reason::holomovement::ProjectionSurface::StorageFlow,
                other => {
                    return Err(format!(
                        "model unfold: unknown surface `{other}` (use prose, code, plan, test, answer, game_loop, cli_pipeline, http_route, storage_flow)"
                    ));
                }
            };
            let enfolded = rheo_reason::holomovement::EnfoldedForm::from_form(form);
            let projection = rheo_reason::holomovement::unfold_form(&enfolded, surface);
            let refolded = projection.re_enfold()?;
            if refolded.key != enfolded.key {
                return Err("model unfold: re-enfoldment lost the form key".to_string());
            }
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "form": form.id,
                        "key": enfolded.key,
                        "surface": projection.surface.label(),
                        "text": projection.text,
                        "provenance": {
                            "model_id": enfolded.provenance.model_id,
                            "sources": enfolded.provenance.sources,
                            "locators": enfolded.provenance.locators,
                        },
                        "relations": catalog.relation_closure(&form.id).map(|fields| {
                            fields
                                .into_iter()
                                .map(|field| serde_json::json!({
                                    "id": field.id,
                                    "requires": field.requires,
                                    "conflicts": field.conflicts,
                                    "used_by": field.used_by,
                                    "provides": field.provides,
                                    "provenance": field.provenance,
                                    "tier": field.tier,
                                }))
                                .collect::<Vec<_>>()
                        }),
                        "re_enfolded_key": refolded.key,
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!("{}", projection.text);
            }
            Ok(ExitCode::SUCCESS)
        }
        "enfold" => {
            let target = verb_target
                .as_deref()
                .ok_or("usage: rheo model enfold <form|key> --source SOURCE --span SPAN [--kind KIND] [--text TEXT]")?;
            let source = source
                .as_deref()
                .ok_or("model enfold: `--source SOURCE` is required")?;
            let span = span
                .as_deref()
                .ok_or("model enfold: `--span SPAN` is required")?;
            let kind = kind.as_deref().unwrap_or("prose");
            let passage = match text {
                Some(text) => text,
                None => std::fs::read_to_string(source).map_err(|error| {
                    format!("model enfold: provide `--text` or a readable `--source` ({source}: {error})")
                })?,
            };
            let snapshot = rheo_host::form_model::load_snapshot(Some(&dir))?;
            let catalog = &snapshot.compiled.catalog;
            let form = catalog
                .all()
                .find(|form| {
                    form.id == target || rheo_reason::higher_form::form_key(form).0 == target
                })
                .ok_or_else(|| format!("model enfold: form or key `{target}` not found"))?;
            let enfolded = rheo_reason::holomovement::enfold(
                form,
                rheo_reason::holomovement::EnfoldSource {
                    kind: kind.to_string(),
                    source: source.to_string(),
                    text: passage,
                    span: span.to_string(),
                },
            )?;
            let mut event_id = None;
            if rheo_host::ledger::ledger_path(&dir).exists() {
                let mut ledger = rheo_host::ledger::load(&dir)?.unwrap_or_default();
                let record = rheo_host::ledger::DistinctionRecord {
                    key: enfolded.key.clone(),
                    form: form.id.clone(),
                    source: format!("{kind}:{source}"),
                    span: format!("{source}#{span}"),
                    transformation: format!("enfold:form`{}`->key", form.id),
                    falsifier: form.scope.falsifier.clone(),
                    tier: form.tier.label().to_string(),
                };
                let (id, added) = rheo_host::ledger::append_distinction(&mut ledger, &record)?;
                if added {
                    rheo_host::ledger::save(&dir, &ledger)?;
                }
                event_id = Some(id);
            }
            let relations = relation_closure_json(catalog, &form.id);
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "form": form.id,
                        "key": enfolded.key,
                        "kind": kind,
                        "source": source,
                        "span": span,
                        "provenance": {
                            "model_id": enfolded.provenance.model_id,
                            "sources": enfolded.provenance.sources,
                            "locators": enfolded.provenance.locators,
                        },
                        "scope": {
                            "excludes": enfolded.scope.excludes,
                            "falsifier": enfolded.scope.falsifier,
                        },
                        "relations": relations,
                        "event_id": event_id,
                        "receipt": enfolded.to_json(),
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "enfolded {} -> {} ({}:{} [{span}])",
                    form.id, enfolded.key, kind, source
                );
                if let Some(fields) = catalog.relation_closure(&form.id) {
                    println!(
                        "  relations: {} node(s): {}",
                        fields.len(),
                        fields
                            .iter()
                            .map(|field| field.id.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
                println!("  falsifier: {}", enfolded.scope.falsifier);
            }
            Ok(ExitCode::SUCCESS)
        }
        "feedback" => {
            let target = verb_target
                .as_deref()
                .ok_or("usage: rheo model feedback <form> --outcome TEXT --witness TEXT")?;
            let outcome = outcome
                .as_deref()
                .ok_or("model feedback: `--outcome TEXT` is required")?;
            let witness = witness
                .as_deref()
                .ok_or("model feedback: `--witness TEXT` is required")?;
            let mut ledger = rheo_host::ledger::load(&dir)?.unwrap_or_default();
            if let Some(existing) = ledger.feedback().into_iter().find(|feedback| {
                feedback.target == target
                    && feedback.outcome == outcome
                    && feedback.witness == witness
            }) {
                let value = serde_json::json!({
                    "status": "ok",
                    "target": existing.target,
                    "outcome": existing.outcome,
                    "witness": existing.witness,
                    "removed": existing.removed,
                    "replayed": true,
                });
                if json_out {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
                    );
                } else {
                    println!(
                        "feedback replay: `{target}` already retracted ({} node(s))",
                        existing.removed.len()
                    );
                }
                return Ok(ExitCode::SUCCESS);
            }
            let snapshot = rheo_host::form_model::load_snapshot(Some(&dir))?;
            let mut graph =
                rheo_reason::holomovement::FormGraph::from_catalog(&snapshot.compiled.catalog);
            let removed = graph.retract(target);
            if removed.is_empty() {
                return Err(format!(
                    "model feedback: unknown form target `{target}`; use `model retract <domain_id>` for domain insights"
                ));
            }
            let removed: Vec<String> = removed.into_iter().collect();
            let record = rheo_host::ledger::FeedbackRecord {
                target: target.to_string(),
                outcome: outcome.to_string(),
                witness: witness.to_string(),
                removed: removed.clone(),
            };
            let (event_id, added) =
                ledger.append_once(rheo_host::ledger::LearningEvent::Feedback { feedback: record });
            if added {
                rheo_host::ledger::save(&dir, &ledger)?;
            }
            rheo_host::form_model::refresh_holon_projections(Some(&dir))?;
            let refreshed = rheo_host::form_model::load_snapshot(Some(&dir))?;
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "target": target,
                        "outcome": outcome,
                        "witness": witness,
                        "removed": removed,
                        "event_id": event_id,
                        "replayed": !added,
                        "holomovement_digest": refreshed.holomovement_digest,
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "feedback `{target}` -> removed {} node(s): {}",
                    removed.len(),
                    removed.join(", ")
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "retract" => {
            let domain_id = retract_id
                .as_deref()
                .ok_or("usage: rheo model retract <domain_id> [--reason TEXT]")?;
            let model = rheo_host::domain::retract_domain(
                &dir,
                domain_id,
                reason.as_deref().unwrap_or("manual_retraction"),
            )?;
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "domain_id": domain_id,
                        "model_id": model.model_id,
                        "parent_id": model.parent_id,
                        "retracted": model.retracted,
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "retracted {domain_id} in domain model {} (parent {:?})",
                    model.model_id, model.parent_id
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!(
            "model: unknown action `{other}`; use verify, stats, show, construction, domains, findings, ledger, retract, movement, unfold, enfold, or feedback"
        )),
    }
}
