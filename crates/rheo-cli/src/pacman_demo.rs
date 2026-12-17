//! `rheo demo-pacman`: one reproducible measured demo receipt.
//!
//! Fixed prompt + fixed demo model digest → plan forms/learned contributions →
//! generated project → runtime plan tests + generated crate tests → planted
//! rule mutants killed → media frames/digests → JSON report.

use rheo_code::assemble::assemble;
use rheo_host::form_model::load_compiled;
use rheo_host::form_mutation::run_rule_mutants;
use rheo_host::test_runner::TestRunner;
use rheo_reason::canonical::fnv1a64;
use rheo_reason::program_plan::plan_program_with_learned;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

pub(crate) fn demo_command(args: &[String]) -> Result<ExitCode, String> {
    let mut out = PathBuf::from("tmpagents/pacman-demo");
    let mut json_out = false;
    let mut model_dir: Option<PathBuf> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo demo-pacman [--out DIR] [--model-dir DIR] [--json]\n\n\
                     Runs the fixed Pac-Man demo through one receipt: model digests, forms,\n\
                     learned contributions, codegen, runtime + crate tests, rule mutants,\n\
                     frames/screenshot/video, advisory media note, and refusals."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--out" => {
                out = PathBuf::from(
                    args.get(index + 1)
                        .ok_or("--out requires a directory")?,
                );
                index += 2;
            }
            "--model-dir" => {
                model_dir = Some(PathBuf::from(
                    args.get(index + 1)
                        .ok_or("--model-dir requires a directory")?,
                ));
                index += 2;
            }
            "--json" => {
                json_out = true;
                index += 1;
            }
            other => return Err(format!("demo-pacman: unknown argument `{other}`")),
        }
    }
    let report = run_demo(&out, model_dir.as_deref())?;
    let text = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    fs::write(out.join("demo-report.json"), &text).map_err(|error| error.to_string())?;
    if json_out {
        println!("{text}");
    } else {
        println!("{}", summary_line(&report));
        println!("report: {}", out.join("demo-report.json").display());
    }
    Ok(ExitCode::SUCCESS)
}

fn run_demo(out: &Path, explicit_model: Option<&Path>) -> Result<Value, String> {
    let root = crate::workspace_root();
    let src_manifest = root.join("crates/rheo-reason/tests/fixtures/vector/manifest.json");
    let fixture_model = root.join("crates/rheo-reason/tests/fixtures/demo-model");
    let default_model = root.join("models");
    let _ = fs::remove_dir_all(out);
    fs::create_dir_all(out).map_err(|error| error.to_string())?;
    let requested = explicit_model
        .map(Path::to_path_buf)
        .or_else(|| std::env::var_os("RHEO_MODEL_DIR").map(PathBuf::from))
        .unwrap_or_else(|| {
            if default_model.join("shape-model.rheom").is_file() {
                default_model
            } else {
                fixture_model
            }
        });
    let model_dir = prepare_model_dir(&requested, &out.join("model"))?;
    let model = load_compiled(Some(&model_dir)).unwrap_or_default();
    let model_digest = model_dir_digest(&model_dir);
    let catalog_digest = model.catalog_digest();
    let guide_digests = model.catalog.guide_digests.clone();
    let prompt = format!(
        "a 28x31 maze with pellets, ghosts, score, arrow keys and wasd with wrap tunnels graphics: vector-svg assets: {}",
        src_manifest.display()
    );
    let game = out.join("game");
    fs::create_dir_all(&game).map_err(|error| error.to_string())?;
    let plan = plan_program_with_learned(&prompt, &model.context)
        .map_err(|reason| format!("demo plan: {reason}"))?;
    let program = assemble(&plan, &prompt).map_err(|reason| format!("demo assemble: {reason}"))?;
    for (path, source) in &program.files {
        let target = game.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&target, source).map_err(|error| error.to_string())?;
    }
    let main_source = program.file("src/main.rs").unwrap_or_default().to_string();
    let test_plan = program
        .test_plan
        .clone()
        .ok_or("demo program has no test plan")?;
    let runner = TestRunner::new(&game);
    let report = runner
        .run(&test_plan)
        .map_err(|reason| format!("demo runtime tests: {reason}"))?;
    let report_path = runner
        .write_report(&report)
        .map_err(|error| format!("demo report: {error}"))?;
    let crate_tests_ok = cargo_test(&game).map(|()| true).unwrap_or(false);
    let mutants = run_rule_mutants(&game, &test_plan, &main_source)
        .map_err(|reason| format!("demo mutants: {reason}"))?;
    let mutants_killed = mutants.iter().filter(|result| result.killed).count();
    let frames_dir = out.join("frames");
    let binary = game.join(&test_plan.target);
    let frames = render_frames(&binary, &frames_dir);
    let screenshot = rasterize_first_frame(&frames_dir, &out.join("screenshot.png"));
    let video = encode_video(&frames_dir, &out.join("demo.mp4"));
    let mut refusals = Vec::new();
    if let Err(reason) = &screenshot {
        refusals.push(format!("media: {reason}"));
    }
    if let Err(reason) = &video {
        refusals.push(format!("media: {reason}"));
    }
    let media = json!({
        "frames": frames,
        "screenshot": screenshot.as_ref().ok().map(|path| file_json(path)),
        "video": video.as_ref().ok().map(|path| file_json(path)),
        "advisory_review": {
            "mode": "deterministic",
            "advisory": true,
            "note": "frames are generated SVG snapshots; human review still required"
        }
    });
    let forms: Vec<String> = rheo_reason::form::match_forms(&plan)
        .into_iter()
        .map(|matched| matched.form.name.to_string())
        .collect();
    let learned: Vec<Value> = plan
        .learned
        .iter()
        .map(|item| {
            json!({
                "scheme": item.scheme,
                "form": item.form,
                "obligation": item.obligation,
                "sources": item.sources,
                "replay": item.replay.as_ref().map(|replay| json!({
                    "rule": replay.rule,
                    "derived": replay.derived,
                    "runtime": replay.runtime,
                })),
            })
        })
        .collect();
    let law_replay = report.law_replay.as_ref().map(|replay| {
        json!({
            "matched": replay.matched,
            "derived": replay.derived,
            "expected": replay.expected,
        })
    });
    let model_files: Vec<Value> = ["shape-model.rheom", "domain-model.rheom", "structural-model.rheom"]
        .iter()
        .filter_map(|name| {
            let path = model_dir.join(name);
            path.is_file().then(|| file_json(&path))
        })
        .collect();
    Ok(json!({
        "schema": "pacman-demo/v1",
        "prompt": prompt,
        "model": {
            "dir": model_dir.display().to_string(),
            "model_id": model.context.model_id,
            "digest": model_digest,
            "catalog_digest": catalog_digest,
            "guide_digests": guide_digests,
            "files": model_files,
            "learned_forms": model.context.forms.len(),
            "learned_templates": model.context.templates.len(),
            "library_sources": model.context.forms.iter().filter(|form| form.sources.iter().any(|source| source.starts_with("library:"))).count(),
        },
        "plan": {
            "forms": forms,
            "spatial_form": plan.spatial.as_ref().map(|spatial| spatial.form),
            "spatial_atoms": plan.spatial.as_ref().map(|spatial| spatial.form_names()).unwrap_or_default(),
            "kinetic_forms": plan.kinetic.as_ref().map(|kinetic| kinetic.forms.clone()).unwrap_or_default(),
            "learned": learned,
        },
        "codegen": {
            "files": program.files.iter().map(|(path, source)| {
                json!({"path": path, "digest": format!("{:016x}", fnv1a64(source.as_bytes()))})
            }).collect::<Vec<_>>(),
            "derived": program.derived,
            "templated": program.templated,
            "source_digest": format!("{:016x}", fnv1a64(main_source.as_bytes())),
        },
        "tests": {
            "plan_id": test_plan.id(),
            "cases": report.cases.len(),
            "matched": report.counts().0,
            "failed": report.counts().1,
            "refused": report.counts().2,
            "status": report.status().label(),
            "report": file_json(&report_path),
            "report_digest": report.stable_digest(),
            "crate_tests_ok": crate_tests_ok,
            "law_replay": law_replay,
        },
        "mutants": {
            "total": mutants.len(),
            "killed": mutants_killed,
            "results": mutants,
        },
        "media": media,
        "refusals": refusals,
    }))
}

fn summary_line(report: &Value) -> String {
    format!(
        "pacman-demo: tests {}/{} matched, mutants {}/{}, learned {}, model {}, report {}",
        report["tests"]["matched"],
        report["tests"]["cases"],
        report["mutants"]["killed"],
        report["mutants"]["total"],
        report["plan"]["learned"].as_array().map(Vec::len).unwrap_or(0),
        report["model"]["model_id"].as_str().unwrap_or("unknown"),
        report["tests"]["report_digest"].as_str().unwrap_or("")
    )
}

fn prepare_model_dir(candidate: &Path, target: &Path) -> Result<PathBuf, String> {
    if ["shape-model.rheom", "domain-model.rheom", "structural-model.rheom"]
        .iter()
        .any(|name| candidate.join(name).is_file())
    {
        return Ok(candidate.to_path_buf());
    }
    let mut copied = false;
    let _ = fs::create_dir_all(target);
    for name in ["shape-model", "domain-model", "structural-model"] {
        let json = candidate.join(format!("{name}.json"));
        if json.is_file() {
            let destination = target.join(format!("{name}.rheom"));
            fs::copy(&json, &destination).map_err(|error| {
                format!("copy model fixture {}: {error}", json.display())
            })?;
            copied = true;
        }
    }
    if copied {
        Ok(target.to_path_buf())
    } else {
        Err(format!(
            "no model files in {} (expected .rheom or fixture .json)",
            candidate.display()
        ))
    }
}

fn model_dir_digest(dir: &Path) -> String {
    let mut text = String::new();
    for name in ["shape-model.rheom", "domain-model.rheom", "structural-model.rheom"] {
        let path = dir.join(name);
        if let Ok(bytes) = fs::read(&path) {
            text.push_str(name);
            text.push(':');
            text.push_str(&format!("{:016x}", fnv1a64(&bytes)));
            text.push('\n');
        }
    }
    format!("{:016x}", fnv1a64(text.as_bytes()))
}

fn file_json(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap_or_default();
    json!({
        "path": path.display().to_string(),
        "digest": format!("{:016x}", fnv1a64(&bytes)),
        "bytes": bytes.len(),
    })
}

fn cargo_test(root: &Path) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(root)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

fn render_frames(binary: &Path, dir: &Path) -> Vec<Value> {
    let _ = fs::remove_dir_all(dir);
    let _ = fs::create_dir_all(dir);
    let _ = Command::new(binary)
        .env("RHEO_FRAMES", "3")
        .env("RHEO_TICK_MS", "0")
        .env("RHEO_WAVE_EVADE", "0")
        .env("RHEO_VECTOR_DIR", dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let mut frames: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("svg"))
        .collect();
    frames.sort();
    frames.iter().map(|path| file_json(path)).collect()
}

fn rasterize_first_frame(frames: &Path, png: &Path) -> Result<PathBuf, String> {
    let mut svgs: Vec<PathBuf> = fs::read_dir(frames)
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("svg"))
        .collect();
    svgs.sort();
    let svg = svgs.first().ok_or("no SVG frame was rendered")?;
    for (program, args) in [
        ("rsvg-convert", vec!["-o".to_string(), png.display().to_string(), svg.display().to_string()]),
        ("convert", vec![svg.display().to_string(), png.display().to_string()]),
    ] {
        let available = Command::new("sh")
            .arg("-c")
            .arg(format!("command -v {program} >/dev/null 2>&1"))
            .status()
            .is_ok_and(|status| status.success());
        if !available {
            continue;
        }
        let status = Command::new(program)
            .args(&args)
            .status()
            .map_err(|error| format!("{program}: {error}"))?;
        if status.success() && png.is_file() {
            return Ok(png.to_path_buf());
        }
    }
    Err("no SVG rasterizer (`rsvg-convert` or `convert`) available".to_string())
}

fn encode_video(frames: &Path, video: &Path) -> Result<PathBuf, String> {
    let available = Command::new("sh")
        .arg("-c")
        .arg("command -v ffmpeg >/dev/null 2>&1")
        .status()
        .is_ok_and(|status| status.success());
    if !available {
        return Err("ffmpeg is not available".to_string());
    }
    let pngs: Vec<PathBuf> = fs::read_dir(frames)
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("svg"))
        .collect();
    if pngs.is_empty() {
        return Err("no SVG frames to encode".to_string());
    }
    let work = frames.join("png");
    let _ = fs::create_dir_all(&work);
    let mut converted = 0usize;
    for (index, svg) in pngs.iter().enumerate() {
        let png = work.join(format!("frame-{:03}.png", index));
        if rasterize_first_frame_single(svg, &png).is_ok() {
            converted += 1;
        }
    }
    if converted == 0 {
        return Err("no frame could be rasterized for video".to_string());
    }
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-framerate",
            "2",
            "-i",
            &work.join("frame-%03d.png").display().to_string(),
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            &video.display().to_string(),
        ])
        .status()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    if status.success() && video.is_file() {
        Ok(video.to_path_buf())
    } else {
        Err("ffmpeg failed to encode the demo video".to_string())
    }
}

fn rasterize_first_frame_single(svg: &Path, png: &Path) -> Result<(), String> {
    for (program, args) in [
        ("rsvg-convert", vec!["-o".to_string(), png.display().to_string(), svg.display().to_string()]),
        ("convert", vec![svg.display().to_string(), png.display().to_string()]),
    ] {
        let status = Command::new(program).args(&args).status();
        if status.is_ok_and(|status| status.success()) && png.is_file() {
            return Ok(());
        }
    }
    Err("no rasterizer".to_string())
}
