//! `rheo train library` and `rheo train <dir>`: learn the text-free shape model.
//!
//! The model and its file-hash manifest live under `./models/` by default
//! (override with `--model-dir` or `RHEO_MODEL_DIR`) and are git-ignored. The
//! training pass is read-only over the source tree and the global library;
//! already analyzed files are skipped by content hash in the manifest.

use rheo_host::model::{self, TrainReport};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) fn train_command(args: &[String]) -> Result<ExitCode, String> {
    let mut target: Option<String> = None;
    let mut model_dir: Option<PathBuf> = None;
    let mut root = PathBuf::from(".");
    let mut json_out = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo train library [--model-dir DIR] [--json]\n\
                     \x20      rheo train <dir> [--model-dir DIR] [--json]\n\
                     \n\
                     Learn a text-free shape model (`shape-model.rheom`) and a file-hash\n\
                     cache (`shape-model.manifest.json`). Default model dir: ./models\n\
                     (or $RHEO_MODEL_DIR). `library` trains over the full global library;\n\
                     `<dir>` recursively scans code and documents. Unchanged files whose\n\
                     hash matches the manifest are skipped; the source tree is never modified.\n\
                     `usage` learns only from applied plan receipts with passed witnesses under --root."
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
            "--root" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--root` requires a directory".to_string())?;
                root = PathBuf::from(value);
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
                if target.is_some() {
                    return Err("train accepts one target: `library` or a directory".to_string());
                }
                target = Some(other.to_string());
                index += 1;
            }
        }
    }
    let target = target.ok_or("usage: rheo train library | rheo train <dir>")?;
    let dir = model::model_dir(model_dir.as_deref())?;
    let (label, report) = if target == "library" {
        crate::library::convert_missing_folder_pdfs(None);
        let inputs = model::library_inputs()?;
        if inputs.is_empty() {
            return Err(
                "global library is empty; add documents with `rheo add <file|folder>`".to_string(),
            );
        }
        ("library".to_string(), model::train_inputs(&dir, inputs)?)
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
        println!(
            "{}",
            serde_json::to_string_pretty(&report.to_json(&label))
                .map_err(|error| error.to_string())?
        );
    } else {
        print_report(&label, &report);
    }
    Ok(ExitCode::SUCCESS)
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

pub(crate) fn model_command(args: &[String]) -> Result<ExitCode, String> {
    let mut action: Option<String> = None;
    let mut model_dir: Option<PathBuf> = None;
    let mut json_out = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo model verify|stats|show [--model-dir DIR] [--json]\n\
                     \n\
                     Inspect the local learned shape model (`shape-model.rheom`). Default\n\
                     model dir: ./models (or $RHEO_MODEL_DIR)."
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
            "--json" => {
                json_out = true;
                index += 1;
            }
            other if other.starts_with('-') => {
                return Err(format!("model: unknown option `{other}`"));
            }
            other => {
                if action.is_some() {
                    return Err("model accepts one action: verify, stats, or show".to_string());
                }
                action = Some(other.to_string());
                index += 1;
            }
        }
    }
    let action = action.ok_or("usage: rheo model verify|stats|show [--model-dir DIR] [--json]")?;
    let dir = model::model_dir(model_dir.as_deref())?;
    let (model_path, manifest_path) = model::model_paths(&dir);
    match action.as_str() {
        "verify" => {
            let model = model::load(&dir)?
                .ok_or_else(|| format!("no shape model at {}", model_path.display()))?;
            model.verify()?;
            let manifest = model::load_manifest(&dir)?;
            if let Some(manifest) = &manifest {
                manifest.verify()?;
                if !manifest.model_id.is_empty() && manifest.model_id != model.model_id {
                    return Err(format!(
                        "shape manifest model_id `{}` does not match model `{}`",
                        manifest.model_id, model.model_id
                    ));
                }
            }
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "model_id": model.model_id,
                        "parent_id": model.parent_id,
                        "shapes": model.shapes.len(),
                        "relations": model.relations.len(),
                        "manifest": manifest.is_some(),
                        "model": model_path.display().to_string(),
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!(
                    "verified {} ({} shapes, {} relations, {})",
                    model_path.display(),
                    model.shapes.len(),
                    model.relations.len(),
                    model.model_id
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        "stats" => {
            let model = model::load(&dir)?
                .ok_or_else(|| format!("no shape model at {}", model_path.display()))?;
            let manifest = model::load_manifest(&dir)?;
            let sources = manifest
                .as_ref()
                .map(|manifest| manifest.sources.len())
                .unwrap_or(0);
            let last_receipt = manifest
                .as_ref()
                .and_then(|manifest| manifest.last_receipt.clone());
            if json_out {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "status": "ok",
                        "model_id": model.model_id,
                        "parent_id": model.parent_id,
                        "shapes": model.shapes.len(),
                        "relations": model.relations.len(),
                        "schemes": model.scheme_counts(),
                        "provenance_sources": model.provenance_sources().len(),
                        "manifest_sources": sources,
                        "last_receipt": last_receipt,
                        "model": model_path.display().to_string(),
                        "manifest": manifest_path.display().to_string(),
                    }))
                    .map_err(|error| error.to_string())?
                );
            } else {
                println!("model: {} ({})", model_path.display(), model.model_id);
                println!(
                    "shapes: {} · relations: {} · sources: {} (manifest {})",
                    model.shapes.len(),
                    model.relations.len(),
                    model.provenance_sources().len(),
                    sources
                );
                for (scheme, count) in model.scheme_counts() {
                    println!("  {scheme}: {count}");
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
                for shape in &model.shapes {
                    println!(
                        "  {} [{}] {} source(s)",
                        shape.id,
                        shape.scheme,
                        shape.provenance.len()
                    );
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!(
            "model: unknown action `{other}`; use verify, stats, or show"
        )),
    }
}
