//! Local image assessment: an advisory tool, not an engine act.
//!
//! The engine does not read pixels. A local Gemma-4-12B model (through
//! `llama-mtmd-cli`) describes the image; the text is a hypothesis, never an
//! attested claim. JPG, PNG, and short MP4/WebM (sampled).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const DEFAULT_TIMEOUT: u64 = 180;
/// A video is sampled, not decoded as motion: at most four seconds and four
/// one-second frames. A longer clip refuses; trim it first.
const MAX_VIDEO_SECONDS: f64 = 4.0;
const MAX_VIDEO_FRAMES: usize = 4;
/// One image or one explicit labelled strip of up to 3 frames (1, 2x1, 1x2,
/// 3x1, or 1x3; never mixed grids). Auto-detected contact sheets must name `panels`.
pub(crate) const MAX_FRAMES_PER_REQUEST: usize = 3;
const IMAGE_MAX_TOKENS: u32 = 2048;

pub(crate) fn panel_limit() -> &'static str {
    "Rheo image review accepts at most 3 panels per call (1, 2, or 3 in a single horizontal or vertical strip; never mixed grids)"
}

pub(crate) fn panel_choices() -> &'static str {
    "1, 2x1, 1x2, 3x1, or 1x3 (max 3 panels, single strip only)"
}

const ROLE: &str =
    "You are a careful visual scene analyst. Assess this image for a general reader.";
const REVIEW_ROLE: &str = "You are a skeptical visual defect reviewer. Inspect this image for artifacts and answer the reviewer's question; do not invent details.";
const COMBINED_ROLE: &str = "You are a careful visual scene analyst and skeptical defect reviewer. Produce one advisory assessment with two labelled passes, `DESCRIPTION` then `REVIEW`; do not invent details.";
const VIDEO_ROLE: &str =
    "You are a careful video analyst. Assess this short clip for a general reader.";
const VIDEO_SECTIONS: &str = r#"1. OVERALL (SCENE): Write one compact, sketchable scene paragraph (about 80-140 words) for a reader who cannot see the clip. Identify the kind of clip (screen recording, camera footage, render, animation), the viewer's viewpoint and framing, the focal point, foreground/midground/background layers, left/centre/right anchors, where the light comes from, palette, materials, scale, and anything cropped or off-frame. Anchor every adjective in visible cues; do not invent a story, engine, franchise, or off-frame content. Write so a blind reader could sketch the layout.

2. OBJECTS: List every clearly visible object, person, creature, text block, UI element, or region. Give a short visible-only description, relative position (left/right/foreground/background), and count when countable; omit pixel boxes, because the frames move. Always include this inventory even when the question asks only about motion, style, or defects.

3. MOTION: Describe what changes over the clip: movement, cuts, scrolling, counters, lighting, or anything that appears, disappears, or transforms. Name the order when you can.

4. VISUAL LANGUAGE / VIBE: In 2-4 tight sentences, name the clip's visual language: genre or period, dominant palette, lighting and shadow behavior, materials and geometry, emotional atmosphere, and — when visible — the production constraints/era it evokes (e.g. low-poly geometry, tiled low-resolution textures, flat lighting, limited palette, aliasing or dithering, 1990s software/real-time rendering versus modern cinematic rendering). Give a compact phrase for the overall vibe and anchor every stylistic term in visible cues; use "evokes/looks like" for comparisons and never invent an engine, franchise, or title unless it is visible.

5. ODDITIES: Compare consecutive frames for temporal consistency. Patterned surfaces (tiles, text, brick, floor, ceiling) must slide, scale, or deform coherently with the camera; if a pattern pops, reshuffles, changes shape or color, or flickers between frames, report it as a temporal defect with the region and frame interval even when overall camera motion is smooth. Do not dismiss such changes as intentional style unless they persist smoothly across frames. Report rendering artifacts, broken layout, clipping, holes, tearing, seam artifacts, camera glitches, duplicated elements, inconsistent lighting, unreadable text, aliasing, or impossible geometry. If none, say "clean".

Be concrete and describe only what is visibly present. Do not infer objects from genre expectations; mark any uncertain identification as uncertain. Do not transcribe long text; summarize it."#;

const DESCRIPTION_SECTIONS: &str = r#"1. OVERALL (SCENE): Write one vivid, sketchable scene paragraph (about 130-190 words) for a reader who cannot see the image. Begin with the kind of image and the viewer's viewpoint and framing (eye level, tilted up/down, what is cropped or runs off-frame). Name the focal point and what draws the eye first, then walk the scene spatially: depth layers (foreground, midground, background), left/centre/right anchors, relative size, overlap, and what things sit on. Describe the main subject's visible posture or arrangement and the materials, colours, textures, wear, clutter, and where the light comes from, its colours and shadow behaviour. Connect details into prose rather than a bare list, with a few concrete standout details instead of generic labels. Anchor palette, materials, geometry, texture sharpness, and aliasing in visible cues; every adjective must match something visible and never invent a story, engine, franchise, or off-frame content. Write so a blind reader could sketch the layout, and keep pixel boxes out of this paragraph. End section 1 with one standalone line: `Visual clarity scene coherency: N%` where N is an integer 0-100 rating how well the composition holds together visually (perspective, scale, lighting, shadows, surface grids, and object placement agree); be strict and lower the score for misaligned surfaces, floating or cut-off shapes, inconsistent lighting, impossible geometry, or an unclear focal structure.

2. OBJECTS: List every clearly visible object, person, creature, text block, UI element, or region. For each, give a short visible-only description, relative position (left/right/foreground/background), and count when countable. Put approximate pixel bounding boxes in the form [x1=..., y1=..., x2=..., y2=...] where x runs 0..width and y runs 0..height in the stated image size; never normalize to 0-1000 or swap axes, and omit the box when unsure. Always include this inventory even when the question asks only about style or defects.

3. VISUAL LANGUAGE / VIBE: In 2-4 tight sentences, name the image's visual language: genre or period, dominant palette, lighting and shadow behavior, materials and geometry, emotional atmosphere, and — when visible — the production constraints/era it evokes (e.g. low-poly geometry, tiled low-resolution textures, flat lighting, limited palette, aliasing or dithering, 1990s software/real-time rendering versus modern cinematic rendering). Give a compact phrase for the overall vibe and anchor every stylistic term in visible cues; use "evokes/looks like" for comparisons and never invent an engine, franchise, or title unless it is visible.

Be concrete and describe only what is visibly present. Do not infer objects from genre expectations; mark any uncertain identification as uncertain. Do not transcribe long text; summarize it."#;

const REVIEW_SECTIONS: &str = r#"4. ODDITIES: Report anything that looks wrong or notable: rendering artifacts, broken layout, clipping, missing or duplicated elements, inconsistent lighting or shadows, unreadable or corrupted text, aliasing, impossible geometry, watermarks or logos. Check patterned surfaces (floor/wall/ceiling tiles, panels, text): colored patches or shapes must follow the surface's perspective and grid; hard-edged patches that cut across the grid, float, overlap seams, or break perspective are likely artifacts, not style. If none, say "clean" and note incidental overlays.

Be concrete and judge only visible evidence. Do not infer objects from genre expectations; mark any uncertain identification as uncertain. Do not transcribe long text; summarize it."#;
/// `rheo ask "assess image.jpg"`, `rheo ask image.png "inspect this"`, and
/// `rheo ask image.png "<any question>"`. A source image turns the question
/// into the focus of the assessment; it is never parsed as a filename.
pub(crate) fn maybe_image_prompt(args: &[String]) -> Result<Option<ExitCode>, String> {
    let json = args.iter().any(|arg| arg == "--json");
    let timeout = timeout_seconds(args);
    let panels = panels_arg(args)?;
    let region = region_arg(args)?;
    let roles = roles_arg(args)?;
    let root = args
        .windows(2)
        .find(|pair| pair[0] == "--root")
        .map(|pair| PathBuf::from(&pair[1]));
    let positionals = positional_args(args);
    let (leading, leading_question) = leading_vision_paths(&positionals);
    if leading.len() > 1 {
        if leading.iter().any(|path| has_video_extension(path)) {
            return Err(
                "media review accepts one video at a time; pass images as separate paths"
                    .to_string(),
            );
        }
        return run_images(
            &leading,
            root.as_deref(),
            json,
            timeout,
            &leading_question,
            panels,
            region,
            &roles,
        )
        .map(Some);
    }
    // Verb-first: `assess <path>`, with an optional trailing question.
    for arg in args {
        let trimmed = arg.trim();
        let lower = trimmed.to_lowercase();
        for verb in ["assess ", "inspect "] {
            if !lower.starts_with(verb) {
                continue;
            }
            let rest = trimmed[verb.len()..].trim();
            let (path, question) = split_path_question(rest);
            if path.is_empty() {
                continue;
            }
            if has_image_extension(path) {
                return run(
                    path,
                    root.as_deref(),
                    json,
                    timeout,
                    question,
                    panels,
                    region,
                    &roles,
                )
                .map(Some);
            }
            if has_video_extension(path) {
                if panels.count() > 1 {
                    return Err(
                        "`--panels` is for images; a video is sampled frame by frame".to_string(),
                    );
                }
                if !roles.is_empty() {
                    return Err(
                        "`--roles` is for image panels; a video is sampled frame by frame"
                            .to_string(),
                    );
                }
                return run_video(path, root.as_deref(), json, timeout, question, region).map(Some);
            }
            // A non-vision file after the verb is a named refusal, not a
            // prose fall-through: the user asked for an assessment. A
            // path-like missing target refuses the same way instead of
            // reaching the document/library reader when a file is absent.
            if Path::new(path).is_file() || path_like(path) {
                return Err(format!(
                    "`{}` supports .jpg, .jpeg, .png, .mp4, and .webm; `{path}` is not one",
                    verb.trim()
                ));
            }
        }
    }
    // Source-first: the image is a positional; every other positional (or
    // `-p` prompt) is the focus question. No verb is required. A path-like
    // media name is a source even when the file is missing, so it gets an
    // image-not-found refusal instead of falling through to the library.
    let image = args.iter().find(|arg| {
        if arg.starts_with('-') {
            return false;
        }
        let path = unquote_path(arg);
        has_vision_extension(path)
            && (Path::new(path).is_file()
                || root.as_ref().is_some_and(|root| root.join(path).is_file())
                || path_like(path))
    });
    if let Some(image) = image {
        let path = unquote_path(image);
        let question = question_from_args(args, path);
        if has_video_extension(path) {
            if panels.count() > 1 {
                return Err(
                    "`--panels` is for images; a video is sampled frame by frame".to_string(),
                );
            }
            if !roles.is_empty() {
                return Err(
                    "`--roles` is for image panels; a video is sampled frame by frame".to_string(),
                );
            }
            return run_video(path, root.as_deref(), json, timeout, &question, region).map(Some);
        }
        return run(
            path,
            root.as_deref(),
            json,
            timeout,
            &question,
            panels,
            region,
            &roles,
        )
        .map(Some);
    }
    Ok(None)
}

/// Explicit `inspect_media` routing: the operation is a media assessment no
/// matter what the path extension or existence is, never a library question.
pub(crate) fn inspect_media_command(args: &[String]) -> Result<ExitCode, String> {
    let json = args.iter().any(|arg| arg == "--json");
    let timeout = timeout_seconds(args);
    let panels = panels_arg(args)?;
    let region = region_arg(args)?;
    let roles = roles_arg(args)?;
    let root = args
        .windows(2)
        .find(|pair| pair[0] == "--root")
        .map(|pair| PathBuf::from(&pair[1]));
    let positionals = positional_args(args);
    let (leading, question) = leading_vision_paths(&positionals);
    if leading.is_empty() {
        let path = first_positional(args)
            .ok_or_else(|| "inspect_media: `path` is required".to_string())?;
        let path = unquote_path(path).to_string();
        return Err(format!(
            "inspect_media supports .jpg, .jpeg, .png, .mp4, and .webm; `{path}` is not one"
        ));
    }
    if leading.iter().any(|path| has_video_extension(path)) {
        if leading.len() > 1 {
            return Err(
                "media review accepts one video at a time; pass images as separate paths"
                    .to_string(),
            );
        }
        let path = &leading[0];
        if panels.count() > 1 {
            return Err("`--panels` is for images; a video is sampled frame by frame".to_string());
        }
        if !roles.is_empty() {
            return Err(
                "`--roles` is for image panels; a video is sampled frame by frame".to_string(),
            );
        }
        return run_video(path, root.as_deref(), json, timeout, &question, region);
    }
    if leading.len() > 1 {
        return run_images(
            &leading,
            root.as_deref(),
            json,
            timeout,
            &question,
            panels,
            region,
            &roles,
        );
    }
    run(
        &leading[0],
        root.as_deref(),
        json,
        timeout,
        &question,
        panels,
        region,
        &roles,
    )
}

fn positional_args(args: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
            continue;
        }
        match arg.as_str() {
            "--root" | "--timeout" | "--panels" | "--region" | "--roles" => {
                skip = true;
                continue;
            }
            "--json" => continue,
            _ => {}
        }
        if arg.starts_with('-') {
            continue;
        }
        out.push(arg.as_str());
    }
    out
}

fn leading_vision_paths(positionals: &[&str]) -> (Vec<String>, String) {
    let mut paths = Vec::new();
    let mut question = Vec::new();
    let mut taking_paths = true;
    for token in positionals {
        let path = unquote_path(token);
        if taking_paths && has_vision_extension(path) {
            paths.push(path.to_string());
        } else {
            taking_paths = false;
            question.push(token.trim().to_string());
        }
    }
    (paths, question.join(" "))
}

/// A path-like token, not prose: no spaces, and either a slash or an
/// extension marker. Used to refuse a missing media path instead of asking
/// the library.
fn path_like(text: &str) -> bool {
    !text.is_empty()
        && !text.chars().any(char::is_whitespace)
        && (text.contains('/') || text.contains('.') || text.starts_with('~'))
}

fn first_positional(args: &[String]) -> Option<&str> {
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
            continue;
        }
        match arg.as_str() {
            "--root" | "--timeout" | "--panels" | "--region" | "--roles" => {
                skip = true;
                continue;
            }
            "--json" => continue,
            _ => {}
        }
        if arg.starts_with('-') {
            continue;
        }
        return Some(arg.as_str());
    }
    None
}

fn unquote_path(text: &str) -> &str {
    text.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_end_matches(['.', ',', ';', ':'])
}

/// The first token is the image when it has an image extension; the rest is
/// the focus question. Otherwise the whole text is the path.
fn split_path_question(rest: &str) -> (&str, &str) {
    let rest = rest.trim();
    let (first, tail) = match rest.split_once(char::is_whitespace) {
        Some((first, tail)) => (first, tail.trim()),
        None => (rest, ""),
    };
    let first = unquote_path(first);
    if has_vision_extension(first) {
        (first, tail)
    } else {
        (unquote_path(rest), "")
    }
}

/// The question is every non-flag argument except the image itself. `--root`
/// and `--timeout` consume a value; the image is removed by string match.
fn question_from_args(args: &[String], image: &str) -> String {
    let mut parts = Vec::new();
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
            continue;
        }
        match arg.as_str() {
            "--root" | "--timeout" | "--panels" | "--region" | "--roles" => {
                skip = true;
                continue;
            }
            _ => {}
        }
        if arg.starts_with('-') {
            continue;
        }
        if unquote_path(arg) == image {
            continue;
        }
        parts.push(arg.trim().to_string());
    }
    parts.join(" ")
}

fn generic_question(question: &str) -> bool {
    let lower = question.trim().trim_end_matches('.').to_lowercase();
    matches!(
        lower.as_str(),
        "assess this"
            | "assess this image"
            | "assess this video"
            | "describe this video"
            | "what is in this video"
            | "inspect this"
            | "inspect this image"
            | "analyze this"
            | "analyse this"
            | "analyze this image"
            | "analyse this image"
            | "describe this"
            | "describe this image"
            | "what is this"
            | "what is in this image"
    )
}

/// Whether the reviewer asks for a comparison or side-by-side layout.
/// Comparison prompts are allowed: each image or panel is assessed alone and
/// the caller compares the returned descriptions as text.
fn asks_comparison(question: &str) -> bool {
    let lower = question.to_ascii_lowercase();
    lower.contains("side by side") || lower.contains("side-by-side") || lower.contains("compare")
}

#[cfg(test)]
fn denies_comparison_prompt(question: &str) -> bool {
    asks_comparison(question)
}

fn review_glitch_intent(question: &str) -> bool {
    let lower = question.to_lowercase();
    [
        "glitch",
        "artifact",
        "defect",
        "review",
        "quality",
        "seam",
        "tearing",
        "flicker",
        "popping",
        "corrupt",
        "broken",
        "coherence",
        "clipping",
        "hole",
        "holes",
        "posterization",
        "fidelity",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

fn focused_question(question: &str) -> bool {
    let question = question.trim();
    !question.is_empty() && !generic_question(question)
}

fn wants_two_way_verdict(question: &str) -> bool {
    let lower = question.to_lowercase();
    lower.contains("clean") && lower.contains("defects present")
}

fn asks_source_fidelity(question: &str) -> bool {
    let lower = question.to_lowercase();
    [
        "fidelity",
        "reference frame",
        "original frame",
        "matches the source",
        "match the source",
        "source match",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

#[derive(Clone, Copy, Debug)]
enum Scope {
    Panel { index: usize, count: usize },
    Image { index: usize, count: usize },
}

fn push_context(
    prompt: &mut String,
    dimensions: Option<(u32, u32)>,
    scope: Option<Scope>,
    region: Option<Region>,
    role: Option<&str>,
) {
    if let Some((width, height)) = dimensions {
        prompt.push_str(&format!(
            "Image size: {width}x{height} (width={width}px, height={height}px). Use these exact pixel limits in every box; never normalize coordinates to 0-1000.\n\n"
        ));
    }
    match scope {
        Some(Scope::Panel { index, count }) => {
            let side = match (index, count) {
                (1, 2) => "left",
                (2, 2) => "right",
                (1, 4) => "top-left",
                (2, 4) => "top-right",
                (3, 4) => "bottom-left",
                (4, 4) => "bottom-right",
                _ => "selected",
            };
            prompt.push_str(&format!(
                "This is panel {index} of {count} (the {side} panel); coordinates are relative to this panel. Assess only this crop; the other panel is not visible. If the question asks to compare panels, do not compare: describe this crop only, and write `Unknown: other panel not visible` for any part that needs another panel; the caller compares the returned panel descriptions.\n\n"
            ));
            prompt.push_str(
                "The panels may show different kinds of image; do not assume they match.\n\n",
            );
        }
        Some(Scope::Image { index, count }) => {
            if count > 1 {
                prompt.push_str(&format!(
                    "This is image {index} of {count}; coordinates are relative to this image. Assess only this image; the other images are not visible. If the question asks to compare, do not compare: describe this image only, and write `Unknown: other image not visible` for any part that needs another image; the caller compares the returned image descriptions.\n\n"
                ));
                prompt.push_str(
                    "The images may show different kinds of image; do not assume they match.\n\n",
                );
            } else {
                prompt.push_str(
                    "Assess only this image. If the question asks to compare it with another image, do not compare: describe this image only, and write `Unknown: other image not visible` for any part that needs another image; the caller compares the returned descriptions.\n\n",
                );
            }
        }
        None => {}
    }
    match scope {
        Some(Scope::Panel { .. }) => {
            if let Some(role) = role {
                prompt.push_str(&format!(
                    "This panel's role: {role}. Treat it as that kind of image; a role of `observed page` or `photo` is not a 3D render. Do not infer another kind.\n\n"
                ));
            } else {
                prompt.push_str(
                    "No panel role was supplied; infer the kind only from this crop.\n\n",
                );
            }
        }
        Some(Scope::Image { count, .. }) => {
            if let Some(role) = role {
                prompt.push_str(&format!(
                    "This image's role: {role}. Treat it as that kind of image; a role of `observed page` or `photo` is not a 3D render. Do not infer another kind.\n\n"
                ));
            } else if count > 1 {
                prompt.push_str(
                    "No image role was supplied; infer the kind only from this image.\n\n",
                );
            }
        }
        None => {
            if let Some(role) = role {
                prompt.push_str(&format!(
                    "This image's role: {role}. Treat it as that kind of image; a role of `observed page` or `photo` is not a 3D render. Do not infer another kind.\n\n"
                ));
            }
        }
    }
    if let Some(region) = region {
        prompt.push_str(&format!(
            "The reviewer's region of interest is [{}, {}, {}, {}] in full-image pixels. Judge each reported defect inside or outside that region; mark one outside it as `outside the region`.\n\n",
            region.x1, region.y1, region.x2, region.y2
        ));
    }
}

fn push_answer_requirement(prompt: &mut String, question: &str, sections: &str) {
    if focused_question(question) {
        prompt.push_str("The reviewer asks:\n");
        prompt.push_str(question);
        prompt.push_str(&format!(
            "\n\nStart with `ANSWER:` followed by one or two direct sentences that answer the reviewer's question. Never assume an element mentioned in the question is present: report only what is directly visible in the pixels, and write `NOT VISIBLE` for any requested element or defect that is absent or obscured. If part of the question cannot be determined from the supplied image (for example source fidelity with no reference image), write `Unknown: <missing evidence>` for that part instead of guessing. Then address the question in the {sections} below without repeating the overall summary.\n\n"
        ));
    }
}

#[cfg(test)]
fn build_description_prompt(
    question: &str,
    dimensions: Option<(u32, u32)>,
    panel: Option<(usize, usize)>,
    region: Option<Region>,
    role: Option<&str>,
) -> String {
    build_description_prompt_scoped(
        question,
        dimensions,
        panel.map(|(index, count)| Scope::Panel { index, count }),
        region,
        role,
    )
}

fn build_description_prompt_scoped(
    question: &str,
    dimensions: Option<(u32, u32)>,
    scope: Option<Scope>,
    region: Option<Region>,
    role: Option<&str>,
) -> String {
    let mut prompt = String::from(ROLE);
    prompt.push_str("\n\n");
    push_context(&mut prompt, dimensions, scope, region, role);
    let question = question.trim();
    if focused_question(question)
        && !review_glitch_intent(question)
        && !wants_two_way_verdict(question)
    {
        prompt.push_str("The reviewer asks (use this only to focus the description; do not output a verdict or defect review):\n");
        prompt.push_str(question);
        prompt.push_str("\n\n");
    }
    prompt.push_str(DESCRIPTION_SECTIONS);
    prompt
}

#[cfg(test)]
fn build_review_prompt(
    question: &str,
    dimensions: Option<(u32, u32)>,
    panel: Option<(usize, usize)>,
    region: Option<Region>,
    role: Option<&str>,
) -> String {
    build_review_prompt_scoped(
        question,
        dimensions,
        panel.map(|(index, count)| Scope::Panel { index, count }),
        region,
        role,
    )
}

fn build_review_prompt_scoped(
    question: &str,
    dimensions: Option<(u32, u32)>,
    scope: Option<Scope>,
    region: Option<Region>,
    role: Option<&str>,
) -> String {
    let mut prompt = String::from(REVIEW_ROLE);
    prompt.push_str("\n\n");
    push_context(&mut prompt, dimensions, scope, region, role);
    let question = question.trim();
    push_answer_requirement(&mut prompt, question, "review section");
    prompt.push_str(REVIEW_SECTIONS);
    push_review_rules(&mut prompt, question);
    prompt
}

#[cfg(test)]
fn build_combined_prompt(
    question: &str,
    dimensions: Option<(u32, u32)>,
    panel: Option<(usize, usize)>,
    region: Option<Region>,
    role: Option<&str>,
) -> String {
    build_combined_prompt_scoped(
        question,
        dimensions,
        panel.map(|(index, count)| Scope::Panel { index, count }),
        region,
        role,
    )
}

fn build_combined_prompt_scoped(
    question: &str,
    dimensions: Option<(u32, u32)>,
    scope: Option<Scope>,
    region: Option<Region>,
    role: Option<&str>,
) -> String {
    let mut prompt = String::from(COMBINED_ROLE);
    prompt.push_str("\n\n");
    push_context(&mut prompt, dimensions, scope, region, role);
    let question = question.trim();
    if focused_question(question)
        && !review_glitch_intent(question)
        && !wants_two_way_verdict(question)
    {
        prompt
            .push_str("Focus for the description (do not turn the description into a verdict):\n");
        prompt.push_str(question);
        prompt.push_str("\n\n");
    }
    prompt.push_str("Write the first pass under the exact heading `DESCRIPTION`.\n\n");
    prompt.push_str(DESCRIPTION_SECTIONS);
    prompt.push_str("\n\nWrite the second pass under the exact heading `REVIEW`.\n\n");
    push_answer_requirement(&mut prompt, question, "review section");
    prompt.push_str(REVIEW_SECTIONS);
    push_review_rules(&mut prompt, question);
    prompt
}

fn combined_passes_from(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1" | "true" | "on" | "yes" | "combined" | "single" | "single-pass")
    )
}

fn combined_passes_enabled() -> bool {
    combined_passes_from(vision_setting("RHEO_VISION_COMBINE").as_deref())
}

fn normalize_combined_assessment(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains("DESCRIPTION") && trimmed.contains("REVIEW") {
        return trimmed.to_string();
    }
    if !trimmed.contains("DESCRIPTION") && !trimmed.contains("REVIEW") {
        if let Some(at) = trimmed.find("4. ODDITIES") {
            let (description, review) = trimmed.split_at(at);
            if !description.trim().is_empty() && !review.trim().is_empty() {
                return format!(
                    "DESCRIPTION\n{}\n\nREVIEW\n{}",
                    description.trim(),
                    review.trim()
                );
            }
        }
        return format!(
            "DESCRIPTION\n{trimmed}\n\nREVIEW\n(combined single pass; review rules were included in the prompt)"
        );
    }
    if trimmed.contains("DESCRIPTION") {
        return format!(
            "{trimmed}\n\nREVIEW\n(combined single pass; review rules were included in the prompt)"
        );
    }
    format!("DESCRIPTION\n{trimmed}")
}

fn push_review_rules(prompt: &mut String, question: &str) {
    if focused_question(question) {
        prompt.push_str(
            "\n\nIf the reviewer names specific defects, finish with a FOCUS CHECK: one line per item, marked present, not visible, or uncertain; cite a location when present.",
        );
        if asks_source_fidelity(question) {
            prompt.push_str(
                "\n\nSource fidelity rule: source fidelity means agreement with a supplied source/reference image. If no source/reference is visible in the supplied image(s), write `source fidelity: Unknown (no reference image supplied)`; judge only the coherence of what is shown.",
            );
        }
    }
    if review_glitch_intent(question) {
        prompt.push_str(
            "\n\nCritical review rule: act as a skeptical defect reviewer, not a polite describer. Explicitly check: (1) hard-edged flat-color blocks, bars, or patches that float, cut across the surface grid, or do not follow perspective; (2) solid black irregular/rectangular cutouts in a lit scene = holes or missing texture; (3) straight horizontal/vertical cuts, offset or duplicated strips = tearing or seams. Do not dismiss these as intentional low-poly/UI style unless they are clearly integral and coherent. Put the most serious defects under ODDITIES.",
        );
        if wants_two_way_verdict(question) {
            prompt.push_str(
                " The reviewer requested the verdict labels `CLEAN` or `DEFECTS PRESENT`: finish with exactly one line, `VERDICT: CLEAN` when none of those defects is present, or `VERDICT: DEFECTS PRESENT` when any is present. Do not use any other verdict wording.",
            );
        } else {
            prompt.push_str(
                " If you report any of (1)-(3), floating/misaligned tiles, clipping, or broken geometry, the final line MUST be `VERDICT: critical defects present`; use `VERDICT: usable with defects` only for minor lighting/aliasing with none of those; use `VERDICT: clean` only if none. Do not use any other verdict wording.",
            );
        }
    }
}

fn build_video_prompt(question: &str, duration: f64, scan: Option<&TemporalScan>) -> String {
    let mut prompt = String::from(VIDEO_ROLE);
    prompt.push_str(&format!(
        "\n\nThe clip is {duration:.1} seconds; the sampler keeps 6 frames per second.\n\n"
    ));
    if let Some(scan) = scan {
        prompt.push_str("Deterministic temporal evidence (computed from every native frame; a pointer to inspect, not a verdict):\n");
        prompt.push_str(&scan.telemetry());
        prompt.push_str("\nInspect those regions across consecutive frames for popping, flicker, reshuffling, shape/color change, holes, tearing, or seam artifacts; do not call them intentional style without tracing coherent motion.");
        if !scan.scene_changes.is_empty() {
            prompt.push_str(" The scan reports an abrupt scene change: treat it as a temporal discontinuity to verify and name its timestamp in MOTION/ODDITIES rather than as style.");
        }
        prompt.push_str("\n\n");
    }
    let question = question.trim();
    push_answer_requirement(&mut prompt, question, "five sections");
    prompt.push_str(VIDEO_SECTIONS);
    if focused_question(question) {
        prompt.push_str("\n\nIf the reviewer names specific defects, finish with a FOCUS CHECK: one line per item, marked present, not visible, or uncertain.");
        if asks_source_fidelity(question) {
            prompt.push_str(
                "\n\nSource fidelity rule: source fidelity means agreement with a supplied source/reference image. If no source/reference is visible in the supplied clip, write `source fidelity: Unknown (no reference image supplied)`; judge only coherence of what is shown.",
            );
        }
    }
    if asks_comparison(question) {
        prompt.push_str("\n\nComparison rule: if the question asks to compare this clip with another clip or frame, do not compare: describe this clip only, and write `Unknown: other image not visible` for any part that needs another clip; the caller compares the returned descriptions.");
    }
    if review_glitch_intent(question) {
        prompt.push_str("\n\nCritical review rule: act as a skeptical defect reviewer, not a polite describer. Explicitly check across consecutive frames: (1) hard-edged flat-color blocks/bars/patches that pop, reshuffle, flicker, float, or break the surface grid; (2) solid black irregular/rectangular cutouts in a lit scene = holes/missing texture; (3) straight horizontal/vertical cuts, offset or duplicated strips/bands = tearing/seams; (4) clipping or broken geometry. Do not rationalize these as intentional low-poly/UI style. Put the most serious defects under ODDITIES with frame intervals.");
        if wants_two_way_verdict(question) {
            prompt.push_str(" The reviewer requested the verdict labels `CLEAN` or `DEFECTS PRESENT`: finish with exactly one line, `VERDICT: CLEAN` when none of those defects is present, or `VERDICT: DEFECTS PRESENT` when any is present. Do not use any other verdict wording.");
        } else {
            prompt.push_str(" If you report any of (1)-(4), the final line MUST be `VERDICT: critical defects present`; use `VERDICT: usable with defects` only for minor aliasing/lighting with none of those; use `VERDICT: clean` only if none. Do not use any other verdict wording.");
        }
    }
    prompt
}

fn has_video_extension(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("mp4" | "webm")
    )
}

fn has_vision_extension(path: &str) -> bool {
    has_image_extension(path) || has_video_extension(path)
}

fn has_image_extension(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("jpg" | "jpeg" | "png")
    )
}

fn timeout_seconds(args: &[String]) -> u64 {
    if let Some(at) = args.iter().position(|arg| arg == "--timeout")
        && let Some(value) = args.get(at + 1)
        && let Ok(seconds) = value.parse::<u64>()
        && seconds > 0
    {
        return seconds;
    }
    vision_setting("RHEO_VISION_TIMEOUT")
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .unwrap_or(DEFAULT_TIMEOUT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region {
    x1: u32,
    y1: u32,
    x2: u32,
    y2: u32,
}

fn parse_region(value: Option<&str>) -> Result<Option<Region>, String> {
    let value = value
        .map(str::to_string)
        .or_else(|| vision_setting("RHEO_VISION_REGION"));
    let Some(value) = value else {
        return Ok(None);
    };
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    let [x1, y1, x2, y2] = parts.as_slice() else {
        return Err("`--region` needs x1,y1,x2,y2 in pixels".to_string());
    };
    let parse = |part: &str| {
        part.parse::<u32>()
            .map_err(|_| "`--region` needs four pixel integers x1,y1,x2,y2".to_string())
    };
    let (x1, y1, x2, y2) = (parse(x1)?, parse(y1)?, parse(x2)?, parse(y2)?);
    if x1 >= x2 || y1 >= y2 {
        return Err("`--region` needs x1 < x2 and y1 < y2".to_string());
    }
    Ok(Some(Region { x1, y1, x2, y2 }))
}

fn region_arg(args: &[String]) -> Result<Option<Region>, String> {
    let value = args
        .windows(2)
        .rev()
        .find(|pair| pair[0] == "--region")
        .map(|pair| pair[1].as_str());
    parse_region(value)
}

fn parse_roles(value: Option<&str>) -> Result<Vec<String>, String> {
    let value = value
        .map(str::to_string)
        .or_else(|| vision_setting("RHEO_VISION_ROLES"));
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let roles: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|role| !role.is_empty())
        .map(str::to_string)
        .collect();
    if roles.is_empty() {
        return Err("`--roles` needs at least one name".to_string());
    }
    Ok(roles)
}

fn roles_arg(args: &[String]) -> Result<Vec<String>, String> {
    let value = args
        .windows(2)
        .rev()
        .find(|pair| pair[0] == "--roles")
        .map(|pair| pair[1].as_str());
    parse_roles(value)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Grid {
    cols: usize,
    rows: usize,
}

impl Grid {
    const ONE: Grid = Grid { cols: 1, rows: 1 };

    fn count(self) -> usize {
        self.cols * self.rows
    }
}

/// Parse an explicit strip grid: 1, 2/2x1, 1x2, 3/3x1, or 1x3. Mixed grids
/// (e.g. 2x2) and counts over 3 are refused.
pub(crate) fn parse_panel_grid(value: &str) -> Result<Grid, String> {
    let value = value
        .trim()
        .trim_matches(|ch| matches!(ch, '"' | '\'' | '`'))
        .trim();
    let (cols, rows) = match value.split_once('x').or_else(|| value.split_once('X')) {
        Some((cols, rows)) => (cols, rows),
        None => (value, "1"),
    };
    let parse = |part: &str| {
        part.parse::<usize>().map_err(|_| {
            format!(
                "{}: `panels` needs {} (got `{value}`)",
                panel_limit(),
                panel_choices()
            )
        })
    };
    let cols = parse(cols)?;
    let rows = parse(rows)?;
    let is_strip = cols == 1 || rows == 1;
    if cols < 1 || rows < 1 || !is_strip || cols * rows > MAX_FRAMES_PER_REQUEST {
        return Err(format!(
            "{}: `panels` got `{value}` (use {})",
            panel_limit(),
            panel_choices()
        ));
    }
    Ok(Grid { cols, rows })
}

fn parse_panels(value: Option<&str>) -> Result<Grid, String> {
    let value = value
        .map(str::to_string)
        .or_else(|| vision_setting("RHEO_VISION_PANELS"));
    let Some(value) = value else {
        return Ok(Grid::ONE);
    };
    parse_panel_grid(&value)
}

fn panels_arg(args: &[String]) -> Result<Grid, String> {
    let value = args
        .windows(2)
        .rev()
        .find(|pair| pair[0] == "--panels")
        .map(|pair| pair[1].as_str());
    parse_panels(value)
}

/// Execute one typed media inspection operation.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_operation(
    video: bool,
    paths: &[String],
    question: &str,
    panels: Option<&str>,
    region: Option<&str>,
    roles: Option<&str>,
    root: Option<&Path>,
) -> Result<ExitCode, String> {
    let grid = parse_panels(panels)?;
    let region = parse_region(region)?;
    let roles = parse_roles(roles)?;
    let timeout = timeout_seconds(&[]);
    if paths.is_empty() {
        return Err("inspect_media: `path` is required".to_string());
    }
    if video {
        if paths.len() > 1 {
            return Err(
                "media review accepts one video at a time; pass images as separate paths"
                    .to_string(),
            );
        }
        let path = &paths[0];
        if grid.count() > 1 {
            return Err("`--panels` is for images; a video is sampled frame by frame".to_string());
        }
        if !roles.is_empty() {
            return Err(
                "`--roles` is for image panels; a video is sampled frame by frame".to_string(),
            );
        }
        return run_video(path, root, false, timeout, question, region);
    }
    if paths.len() > 1 {
        if paths.iter().any(|path| has_video_extension(path)) {
            return Err(
                "media review accepts one video at a time; pass images as separate paths"
                    .to_string(),
            );
        }
        return run_images(paths, root, false, timeout, question, grid, region, &roles);
    }
    let path = &paths[0];
    if has_video_extension(path) {
        if grid.count() > 1 {
            return Err("`--panels` is for images; a video is sampled frame by frame".to_string());
        }
        if !roles.is_empty() {
            return Err(
                "`--roles` is for image panels; a video is sampled frame by frame".to_string(),
            );
        }
        return run_video(path, root, false, timeout, question, region);
    }
    if !has_vision_extension(path) {
        return Err(format!(
            "inspect_media supports .jpg, .jpeg, .png, .mp4, and .webm; `{path}` is not one"
        ));
    }
    run(path, root, false, timeout, question, grid, region, &roles)
}

fn composite_grid_error(prefix: &str, cols: usize, rows: usize, multi_image: bool) -> String {
    let grid = format!("{cols}x{rows}");
    if parse_panel_grid(&grid).is_ok() {
        if multi_image {
            format!(
                "{prefix}image appears to be a composite of multiple frames ({grid} detected); split it into single-frame images or use `panels:\"{grid}\"` for that image alone"
            )
        } else {
            format!(
                "{prefix}image appears to be a composite of multiple frames ({grid} detected); pass `panels:\"{grid}\"` (and optional `roles`) to assess the labelled grid as one image, or split it into single-frame images"
            )
        }
    } else {
        format!(
            "{prefix}image appears to be a composite of multiple frames ({grid} detected); `{grid}` is unsupported (use {}), so split it into single-frame images or a supported grid",
            panel_choices()
        )
    }
}

pub(crate) fn command_exists(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

/// Built-in default assets for the local Gemma-4-12B vision stack, used when
/// neither the environment nor the user config file names a path.
pub(crate) const DEFAULT_VISION_MODEL: &str =
    "/mnt/storage/models/llama.cpp/gemma4/gemma-4-12B-it-qat-UD-Q4_K_XL.gguf";
pub(crate) const DEFAULT_VISION_MMPROJ: &str =
    "/mnt/storage/models/llama.cpp/gemma4/mmproj-BF16.gguf";
pub(crate) const DEFAULT_VISION_DRAFT: &str =
    "/mnt/storage/models/llama.cpp/gemma4/mtp-gemma-4-12B-it.gguf";

fn vision_default(name: &str) -> Option<String> {
    match name {
        "RHEO_VISION_MODEL" => Some(DEFAULT_VISION_MODEL.to_string()),
        "RHEO_VISION_MMPROJ" => Some(DEFAULT_VISION_MMPROJ.to_string()),
        "RHEO_VISION_DRAFT" => {
            let path = Path::new(DEFAULT_VISION_DRAFT);
            path.is_file().then(|| DEFAULT_VISION_DRAFT.to_string())
        }
        _ => None,
    }
}

/// Resolve one vision setting: process environment first, then the optional
/// user config file `$RHEO_VISION_CONFIG` or
/// `$XDG_CONFIG_HOME/rheo-llm/vision.env`, then the built-in default assets.
/// Environment and config values still override the defaults.
pub(crate) fn vision_setting(name: &str) -> Option<String> {
    if let Ok(value) = std::env::var(name) {
        let value = value.trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    vision_config_value(name).or_else(|| vision_default(name))
}

fn vision_config_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RHEO_VISION_CONFIG") {
        let path = PathBuf::from(path);
        if matches!(path.to_str(), Some("0" | "off" | "none")) {
            return None;
        }
        return Some(path);
    }
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("rheo-llm").join("vision.env"))
}

fn vision_config_value(name: &str) -> Option<String> {
    let path = vision_config_path()?;
    let text = fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != name {
            continue;
        }
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(value)
            .trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

/// Resolve a vision asset from `name`. An unset or blank variable means no
/// path is configured; there is no machine-specific default.
pub(crate) fn env_path(name: &str) -> Option<PathBuf> {
    vision_setting(name).map(PathBuf::from)
}

struct Vision {
    bin: String,
    model: PathBuf,
    mmproj: PathBuf,
}

fn vision() -> Result<Vision, String> {
    let bin = vision_setting("RHEO_VISION_BIN").unwrap_or_else(|| "llama-mtmd-cli".to_string());
    let model = env_path("RHEO_VISION_MODEL");
    let mmproj = env_path("RHEO_VISION_MMPROJ");
    let mut missing = Vec::new();
    if !command_exists(&bin) {
        missing.push(format!(
            "binary `{bin}` (install llama.cpp, or set RHEO_VISION_BIN)"
        ));
    }
    match &model {
        Some(model) if model.is_file() => {}
        Some(model) => missing.push(format!(
            "model `{}` (set RHEO_VISION_MODEL; Gemma-4-12B QAT UD-Q4_K_XL)",
            model.display()
        )),
        None => missing.push(
            "model (set RHEO_VISION_MODEL to the Gemma-4-12B QAT UD-Q4_K_XL GGUF)".to_string(),
        ),
    }
    match &mmproj {
        Some(mmproj) if mmproj.is_file() => {}
        Some(mmproj) => missing.push(format!(
            "mmproj `{}` (set RHEO_VISION_MMPROJ; the matching Gemma-4 projector)",
            mmproj.display()
        )),
        None => missing
            .push("mmproj (set RHEO_VISION_MMPROJ to the matching Gemma-4 projector)".to_string()),
    }
    if !missing.is_empty() {
        return Err(format!(
            "image assessment needs llama.cpp and Gemma-4-12B:\n  missing {}",
            missing.join("\n  missing ")
        ));
    }
    Ok(Vision {
        bin,
        model: model.expect("validated above"),
        mmproj: mmproj.expect("validated above"),
    })
}

enum Backend {
    Server(String),
    Cli(Vision),
}

fn server_enabled() -> bool {
    if vision_setting("RHEO_VISION_URL").is_some() {
        return true;
    }
    !matches!(
        vision_setting("RHEO_VISION_SERVER").as_deref(),
        Some("0" | "off")
    )
}

fn missing_image_hint(target: &Path) -> String {
    let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return String::new();
    };
    let stem = target
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let prefix: String = stem.chars().take(6).collect();
    let Ok(entries) = std::fs::read_dir(parent) else {
        return String::new();
    };
    let mut images: Vec<(usize, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                return None;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let score = if !prefix.is_empty() && lower.starts_with(&prefix) {
                0
            } else if stem
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|tok| tok.len() >= 3 && lower.contains(tok))
            {
                1
            } else {
                2
            };
            Some((score, name))
        })
        .collect();
    if images.is_empty() {
        return String::new();
    }
    images.sort();
    let sample: Vec<String> = images.into_iter().take(3).map(|(_, name)| name).collect();
    format!("; nearby images: {}", sample.join(", "))
}

fn image_missing_error(path: &str, root: Option<&Path>) -> String {
    let file = PathBuf::from(path);
    if file.is_absolute() {
        let hint = missing_image_hint(&file);
        return format!(
            "image not found: {path} (absolute path does not exist; check the path or retry once the writer finishes{hint})"
        );
    }
    let Some(root) = root else {
        let cwd = std::env::current_dir()
            .map(|dir| dir.display().to_string())
            .unwrap_or_else(|_| ".".to_string());
        let hint = missing_image_hint(&Path::new(&cwd).join(path));
        return format!(
            "image not found: {path} (relative to {cwd}; pass root/--root or an absolute path{hint})"
        );
    };
    let hint = missing_image_hint(&root.join(path));
    format!(
        "image not found: {path} (not under {}{hint})",
        root.display()
    )
}

#[allow(clippy::too_many_arguments)]
fn run(
    path: &str,
    root: Option<&Path>,
    json: bool,
    timeout: u64,
    question: &str,
    grid: Grid,
    region: Option<Region>,
    roles: &[String],
) -> Result<ExitCode, String> {
    let mut file = PathBuf::from(path);
    if !file.is_file() {
        if file.is_absolute() {
            return Err(image_missing_error(path, root));
        }
        let Some(root_dir) = root else {
            return Err(image_missing_error(path, None));
        };
        let candidate = root_dir.join(path);
        if !candidate.is_file() {
            return Err(image_missing_error(path, Some(root_dir)));
        }
        file = candidate;
    }
    let shown = file.display().to_string();
    let mut lease = None;
    let backend = if server_enabled() {
        let (url, guard) = crate::vision_server::lease()?;
        lease = Some(guard);
        Backend::Server(url)
    } else {
        Backend::Cli(vision()?)
    };
    let _lease = lease;
    let bytes = std::fs::read(&file).map_err(|error| format!("{shown}: {error}"))?;
    let dimensions = dimensions(&bytes);
    if let Some((cols, rows)) = composite_grid(&file, dimensions)
        && grid.count() <= 1
        && cols * rows > 1
    {
        return Err(composite_grid_error("", cols, rows, false));
    }
    if let Some(region) = region {
        if grid.count() > 1 {
            return Err(
                "`--region` is one image; use the full image or split the panels first".to_string(),
            );
        }
        let Some((width, height)) = dimensions else {
            return Err("`--region` needs a readable image size".to_string());
        };
        if region.x2 > width || region.y2 > height {
            return Err(format!(
                "`--region` [{}, {}, {}, {}] is outside the {width}x{height} frame",
                region.x1, region.y1, region.x2, region.y2
            ));
        }
    }
    if grid.count() > 1 {
        if !roles.is_empty() && roles.len() != grid.count() {
            return Err(format!(
                "`--roles` has {} names for {} panels",
                roles.len(),
                grid.count()
            ));
        }
        let Some((width, height)) = dimensions else {
            return Err(format!(
                "panel mode needs a readable image size; `{shown}` has no PNG/JPEG header"
            ));
        };
        return run_panels(
            &file, &shown, width, height, grid, question, roles, json, timeout, &backend,
        );
    }
    if !roles.is_empty() {
        return Err(
            "`--roles` needs an explicit strip grid (use --panels 2x1, 1x2, 3x1, or 1x3)"
                .to_string(),
        );
    }
    let scope = asks_comparison(question).then_some(Scope::Image { index: 1, count: 1 });
    let (assessment, boxes) = assess_image(
        &file, dimensions, question, scope, &backend, timeout, region, None,
    )?;
    if json {
        crate::json_out::print(
            serde_json::json!({
                "status": "assessed",
                "image": shown,
                "width": dimensions.map(|(width, _)| width),
                "height": dimensions.map(|(_, height)| height),
                "model": "Gemma-4-12B",
                "runtime": "llama.cpp",
                "advisory": true,
                "question": question,
                "boxes": boxes_json(&boxes),
                "assessment": assessment,
            }),
            &file,
        )
        .map_err(|error| format!("image: {error}"))?;
    } else {
        match dimensions {
            Some((width, height)) => println!("image: {shown} ({width}x{height})"),
            None => println!("image: {shown}"),
        }
        if !question.trim().is_empty() {
            println!("question: {}", question.trim());
        }
        println!(
            "model: Gemma-4-12B via llama.cpp (local; advisory, not attested; boxes are estimates)"
        );
        println!();
        println!("{assessment}");
    }
    Ok(ExitCode::SUCCESS)
}

const TEMPORAL_WIDTH: usize = 160;
const TEMPORAL_HEIGHT: usize = 90;
const TEMPORAL_FRAME_BYTES: usize = TEMPORAL_WIDTH * TEMPORAL_HEIGHT * 3;
const TEMPORAL_GRID: usize = 4;
const SCENE_CUT_MIN_DELTA: f64 = 18.0;
const SCENE_CUT_RATIO: f64 = 2.5;
const SCENE_CUT_CELL_DELTA: f64 = 14.0;
const SCENE_CUT_CELL_FRACTION: f64 = 0.75;
const TEMPORAL_LABELS: [[&str; TEMPORAL_GRID]; TEMPORAL_GRID] = [
    [
        "top-left",
        "top-center-left",
        "top-center-right",
        "top-right",
    ],
    [
        "upper-left",
        "upper-center-left",
        "upper-center-right",
        "upper-right",
    ],
    [
        "lower-left",
        "lower-center-left",
        "lower-center-right",
        "lower-right",
    ],
    [
        "bottom-left",
        "bottom-center-left",
        "bottom-center-right",
        "bottom-right",
    ],
];

#[derive(Debug, Clone, PartialEq)]
struct TemporalRegion {
    region: &'static str,
    mean_delta: f64,
    ratio: f64,
    peak_delta: f64,
    peak_from: usize,
    peak_to: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct TemporalSpike {
    region: &'static str,
    from: usize,
    to: usize,
    delta: f64,
    ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct SceneChange {
    from: usize,
    to: usize,
    at_seconds: f64,
    delta: f64,
    baseline: f64,
    ratio: f64,
    changed_cells: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct TemporalScan {
    frames: usize,
    fps: f64,
    mean_delta: f64,
    median_delta: f64,
    unstable: Vec<TemporalRegion>,
    spike_transitions: usize,
    spikes: Vec<TemporalSpike>,
    scene_changes: Vec<SceneChange>,
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.total_cmp(right));
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) / 2.0
    } else {
        sorted[mid]
    }
}

impl TemporalScan {
    /// Compute a deterministic per-cell temporal-difference scan from raw
    /// `rgb24` frames at the fixed 160x90 scale. This is pixel telemetry that
    /// points the reviewer at unstable regions; it is never an attested claim.
    #[cfg(test)]
    fn from_rgb(rgb: &[u8]) -> Option<Self> {
        Self::from_rgb_with_fps(rgb, 30.0)
    }

    fn from_rgb_with_fps(rgb: &[u8], fps: f64) -> Option<Self> {
        let fps = if fps.is_finite() && fps > 0.0 {
            fps
        } else {
            30.0
        };
        let frames = rgb.len() / TEMPORAL_FRAME_BYTES;
        if frames == 0 {
            return None;
        }
        if frames == 1 {
            return Some(Self {
                frames,
                fps,
                mean_delta: 0.0,
                median_delta: 0.0,
                unstable: Vec::new(),
                spike_transitions: 0,
                spikes: Vec::new(),
                scene_changes: Vec::new(),
            });
        }
        let transitions = frames - 1;
        let mut global = Vec::with_capacity(transitions);
        let mut changed_cells_series = Vec::with_capacity(transitions);
        let mut cell_series: Vec<Vec<f64>> = (0..TEMPORAL_GRID * TEMPORAL_GRID)
            .map(|_| Vec::with_capacity(transitions))
            .collect();
        for transition in 0..transitions {
            let previous =
                &rgb[transition * TEMPORAL_FRAME_BYTES..(transition + 1) * TEMPORAL_FRAME_BYTES];
            let current = &rgb
                [(transition + 1) * TEMPORAL_FRAME_BYTES..(transition + 2) * TEMPORAL_FRAME_BYTES];
            let mut total_sum = 0.0f64;
            let mut cell_sums = [0.0f64; TEMPORAL_GRID * TEMPORAL_GRID];
            let mut cell_counts = [0usize; TEMPORAL_GRID * TEMPORAL_GRID];
            for y in 0..TEMPORAL_HEIGHT {
                let row = y * TEMPORAL_GRID / TEMPORAL_HEIGHT;
                for x in 0..TEMPORAL_WIDTH {
                    let col = x * TEMPORAL_GRID / TEMPORAL_WIDTH;
                    let at = (y * TEMPORAL_WIDTH + x) * 3;
                    let red = (f64::from(current[at]) - f64::from(previous[at])).abs();
                    let green = (f64::from(current[at + 1]) - f64::from(previous[at + 1])).abs();
                    let blue = (f64::from(current[at + 2]) - f64::from(previous[at + 2])).abs();
                    let delta = (red + green + blue) / 3.0;
                    let cell = row * TEMPORAL_GRID + col;
                    cell_sums[cell] += delta;
                    cell_counts[cell] += 1;
                    total_sum += delta;
                }
            }
            let pixels = (TEMPORAL_WIDTH * TEMPORAL_HEIGHT) as f64;
            global.push(total_sum / pixels);
            let mut changed_cells = 0usize;
            for cell in 0..TEMPORAL_GRID * TEMPORAL_GRID {
                let value = cell_sums[cell] / cell_counts[cell].max(1) as f64;
                if value >= SCENE_CUT_CELL_DELTA {
                    changed_cells += 1;
                }
                cell_series[cell].push(value);
            }
            changed_cells_series.push(changed_cells);
        }
        let mean_delta = global.iter().sum::<f64>() / transitions as f64;
        let median_delta = median(&global);
        let ratio_denominator = median_delta.max(1.0);
        let mut unstable: Vec<TemporalRegion> = Vec::new();
        for (cell, series) in cell_series.iter().enumerate() {
            let mean = series.iter().sum::<f64>() / series.len() as f64;
            let ratio = mean / ratio_denominator;
            if mean >= (median_delta * 1.5).max(4.0) {
                let mut peak_index = 0usize;
                for (index, value) in series.iter().enumerate() {
                    if *value > series[peak_index] {
                        peak_index = index;
                    }
                }
                let row = cell / TEMPORAL_GRID;
                let col = cell % TEMPORAL_GRID;
                unstable.push(TemporalRegion {
                    region: TEMPORAL_LABELS[row][col],
                    mean_delta: mean,
                    ratio,
                    peak_delta: series[peak_index],
                    peak_from: peak_index + 1,
                    peak_to: peak_index + 2,
                });
            }
        }
        unstable.sort_by(|left, right| right.mean_delta.total_cmp(&left.mean_delta));
        unstable.truncate(3);
        let mut spikes_by_transition: BTreeMap<usize, TemporalSpike> = BTreeMap::new();
        for (cell, series) in cell_series.iter().enumerate() {
            let row = cell / TEMPORAL_GRID;
            let col = cell % TEMPORAL_GRID;
            for (transition, value) in series.iter().enumerate() {
                let mut others = series.clone();
                others.remove(transition);
                let baseline = median(&others);
                if baseline <= 0.0 {
                    continue;
                }
                let ratio = *value / baseline;
                if ratio < 1.8 || *value < (median_delta * 1.5).max(8.0) {
                    continue;
                }
                let candidate = TemporalSpike {
                    region: TEMPORAL_LABELS[row][col],
                    from: transition + 1,
                    to: transition + 2,
                    delta: *value,
                    ratio,
                };
                let replace = match spikes_by_transition.get(&transition) {
                    Some(existing) => candidate.ratio > existing.ratio,
                    None => true,
                };
                if replace {
                    spikes_by_transition.insert(transition, candidate);
                }
            }
        }
        let spike_transitions = spikes_by_transition.len();
        let mut spikes: Vec<TemporalSpike> = spikes_by_transition.into_values().collect();
        spikes.sort_by(|left, right| right.ratio.total_cmp(&left.ratio));
        spikes.truncate(3);
        let cells = (TEMPORAL_GRID * TEMPORAL_GRID) as f64;
        let mut scene_changes = Vec::new();
        for transition in 0..transitions {
            let delta = global[transition];
            let changed_cells = changed_cells_series[transition];
            let changed_fraction = changed_cells as f64 / cells;
            if delta < SCENE_CUT_MIN_DELTA || changed_fraction < SCENE_CUT_CELL_FRACTION {
                continue;
            }
            let others: Vec<f64> = global
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != transition)
                .map(|(_, value)| *value)
                .collect();
            let baseline = median(&others);
            let ratio = delta / baseline.max(1.0);
            if ratio < SCENE_CUT_RATIO {
                continue;
            }
            let neighbor_max = [
                transition.checked_sub(1),
                (transition + 1 < transitions).then_some(transition + 1),
            ]
            .into_iter()
            .flatten()
            .map(|index| global[index])
            .fold(0.0f64, f64::max);
            if neighbor_max > 0.0 && delta < neighbor_max * 1.5 {
                continue;
            }
            scene_changes.push(SceneChange {
                from: transition + 1,
                to: transition + 2,
                at_seconds: (transition + 1) as f64 / fps,
                delta,
                baseline,
                ratio,
                changed_cells,
            });
        }
        Some(Self {
            frames,
            fps,
            mean_delta,
            median_delta,
            unstable,
            spike_transitions,
            spikes,
            scene_changes,
        })
    }

    fn telemetry(&self) -> String {
        if self.frames < 2 {
            return format!(
                "{} native frame decoded; no frame-to-frame temporal signal.",
                self.frames
            );
        }
        let mut text = format!(
            "deterministic temporal scan of all {} native frames: mean frame delta {:.1}/255 (median {:.1}/255).",
            self.frames, self.mean_delta, self.median_delta
        );
        if self.unstable.is_empty() {
            text.push_str(" No region exceeds 1.5x the median frame delta.");
        } else {
            text.push_str(" Most temporally unstable regions: ");
            let listed: Vec<String> = self
                .unstable
                .iter()
                .map(|region| {
                    format!(
                        "{} (mean {:.1}/255, {:.1}x global; peak {:.1} at frames {}->{});",
                        region.region,
                        region.mean_delta,
                        region.ratio,
                        region.peak_delta,
                        region.peak_from,
                        region.peak_to
                    )
                })
                .collect();
            text.push_str(&listed.join(" "));
        }
        if self.spike_transitions > 0 {
            text.push_str(&format!(
                " Localized per-region jumps above 1.8x that region's median at {} frame transition(s)",
                self.spike_transitions
            ));
            if !self.spikes.is_empty() {
                let examples: Vec<String> = self
                    .spikes
                    .iter()
                    .map(|spike| {
                        format!(
                            "{} at frames {}->{} ({:.1}/255, {:.1}x)",
                            spike.region, spike.from, spike.to, spike.delta, spike.ratio
                        )
                    })
                    .collect();
                text.push_str(&format!(": {}", examples.join("; ")));
            }
            text.push('.');
        } else {
            text.push_str(" No localized region spikes above 1.8x its median.");
        }
        if self.scene_changes.is_empty() {
            text.push_str(" No abrupt scene change detected.");
        } else {
            text.push_str(" Abrupt scene change");
            if self.scene_changes.len() > 1 {
                text.push('s');
            }
            text.push_str(" at ");
            let listed: Vec<String> = self
                .scene_changes
                .iter()
                .map(|change| {
                    format!(
                        "{:.2}s (frames {}->{}; mean delta {:.1}/255, {:.1}x local baseline, {}/16 cells changed)",
                        change.at_seconds,
                        change.from,
                        change.to,
                        change.delta,
                        change.ratio,
                        change.changed_cells
                    )
                })
                .collect();
            text.push_str(&listed.join("; "));
            text.push('.');
        }
        text
    }

    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "frames": self.frames,
            "fps": round2(self.fps),
            "mean_frame_delta": round2(self.mean_delta),
            "median_frame_delta": round2(self.median_delta),
            "unstable_regions": self.unstable.iter().map(|region| serde_json::json!({
                "region": region.region,
                "mean_delta": round2(region.mean_delta),
                "ratio": round2(region.ratio),
                "peak_delta": round2(region.peak_delta),
                "peak_frames": format!("{}->{}", region.peak_from, region.peak_to),
            })).collect::<Vec<_>>(),
            "spike_transitions": self.spike_transitions,
            "spikes": self.spikes.iter().map(|spike| serde_json::json!({
                "region": spike.region,
                "frames": format!("{}->{}", spike.from, spike.to),
                "delta": round2(spike.delta),
                "ratio": round2(spike.ratio),
            })).collect::<Vec<_>>(),
            "scene_changes": self.scene_changes.iter().map(|change| serde_json::json!({
                "at_seconds": round2(change.at_seconds),
                "frames": format!("{}->{}", change.from, change.to),
                "delta": round2(change.delta),
                "baseline": round2(change.baseline),
                "ratio": round2(change.ratio),
                "changed_cells": change.changed_cells,
            })).collect::<Vec<_>>(),
        })
    }
}

fn parse_fps(text: &str) -> Option<f64> {
    let text = text.trim();
    let (num, den) = text.split_once('/')?;
    let num = num.parse::<f64>().ok()?;
    let den = den.parse::<f64>().ok()?;
    (num > 0.0 && den > 0.0 && num.is_finite() && den.is_finite()).then_some(num / den)
}

fn probe_video_fps(file: &Path) -> Option<f64> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=avg_frame_rate,r_frame_rate",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(file)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(parse_fps)
}

fn temporal_scan(file: &Path, duration: f64) -> Result<TemporalScan, String> {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(file)
        .args([
            "-an",
            "-vf",
            &format!("scale={TEMPORAL_WIDTH}:{TEMPORAL_HEIGHT}:flags=area"),
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "-",
        ])
        .output()
        .map_err(|error| format!("ffmpeg temporal scan: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!(
            "ffmpeg temporal scan failed{}",
            if tail.is_empty() {
                String::new()
            } else {
                format!(": {tail}")
            }
        ));
    }
    let frames = output.stdout.len() / TEMPORAL_FRAME_BYTES;
    let fps = probe_video_fps(file).unwrap_or_else(|| {
        if frames > 0 && duration > 0.0 {
            frames as f64 / duration
        } else {
            30.0
        }
    });
    TemporalScan::from_rgb_with_fps(&output.stdout, fps)
        .ok_or_else(|| "ffmpeg produced no frames for the temporal scan".to_string())
}

/// A short video: probe the duration, sample at most four one-second frames,
/// and send each frame through the same image assessment. Longer clips refuse
/// rather than silently truncating.
fn run_video(
    path: &str,
    root: Option<&Path>,
    json: bool,
    timeout: u64,
    question: &str,
    region: Option<Region>,
) -> Result<ExitCode, String> {
    if !command_exists("ffmpeg") {
        return Err("video assessment needs `ffmpeg` (install ffmpeg)".to_string());
    }
    if !command_exists("ffprobe") {
        return Err("video assessment needs `ffprobe` (install ffmpeg)".to_string());
    }
    let mut file = PathBuf::from(path);
    if !file.is_file() {
        if file.is_absolute() {
            return Err(format!(
                "video not found: {path} (absolute path does not exist; check the path or retry once the writer finishes)"
            ));
        }
        let Some(root) = root else {
            let cwd = std::env::current_dir()
                .map(|dir| dir.display().to_string())
                .unwrap_or_else(|_| ".".to_string());
            return Err(format!(
                "video not found: {path} (relative to {cwd}; pass root/--root or an absolute path)"
            ));
        };
        let candidate = root.join(path);
        if !candidate.is_file() {
            return Err(format!(
                "video not found: {path} (not under {})",
                root.display()
            ));
        }
        file = candidate;
    }
    let shown = file.display().to_string();
    let duration = probe_video_duration(&file)?;
    if !duration.is_finite() || duration <= 0.0 {
        return Err(format!("`{shown}` has no readable duration"));
    }
    if video_exceeds_limit(duration) {
        return Err(format!(
            "video is {duration:.2}s; the maximum is {MAX_VIDEO_SECONDS:.2}s; trim it to 4 seconds or less"
        ));
    }

    let scan = temporal_scan(&file, duration)?;
    let telemetry = scan.telemetry();
    let mut lease = None;
    let backend = if server_enabled() {
        let (url, guard) = crate::vision_server::lease()?;
        lease = Some(guard);
        Backend::Server(url)
    } else {
        Backend::Cli(vision()?)
    };
    let _lease = lease;
    if let Backend::Server(url) = &backend {
        let prompt = build_video_prompt(question, duration, Some(&scan));
        let assessment = request_server_video(url, &file, &prompt, timeout)?;
        if assessment.trim().is_empty() {
            return Err("the vision model returned no text".to_string());
        }
        if json {
            crate::json_out::print(
                serde_json::json!({
                    "status": "assessed",
                    "video": shown,
                    "duration_seconds": duration,
                    "mode": "direct",
                    "fps": 6,
                    "assessment": assessment.trim(),
                    "temporal_scan": scan.json(),
                    "model": "Gemma-4-12B",
                    "runtime": "llama.cpp",
                    "advisory": true,
                    "question": question,
                }),
                &file,
            )
            .map_err(|error| format!("image: {error}"))?;
        } else {
            println!("video: {shown} ({duration:.2}s, 6 fps)");
            if !question.trim().is_empty() {
                println!("question: {}", question.trim());
            }
            println!("temporal scan: {telemetry}");
            println!("model: Gemma-4-12B via llama.cpp (local; advisory, not attested)");
            println!();
            println!("{}", assessment.trim());
        }
        return Ok(ExitCode::SUCCESS);
    }

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("rheo-video-{}-{stamp}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let _cleanup = TempDir(dir.clone());
    let pattern = dir.join("frame-%02d.png");
    let output = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-t",
            &MAX_VIDEO_SECONDS.to_string(),
            "-i",
        ])
        .arg(&file)
        .args([
            "-an",
            "-vf",
            "fps=1",
            "-frames:v",
            &MAX_VIDEO_FRAMES.to_string(),
        ])
        .arg(&pattern)
        .output()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(8)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!(
            "ffmpeg failed for `{shown}`{}",
            if tail.is_empty() {
                String::new()
            } else {
                format!(":\n{tail}")
            }
        ));
    }
    let mut frames: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
        .collect();
    frames.sort();
    if frames.is_empty() {
        return Err(format!("ffmpeg produced no frames for `{shown}`"));
    }

    let mut results = Vec::with_capacity(frames.len());
    for (index, frame) in frames.iter().enumerate() {
        let number = index + 1;
        let time = (index as f64 + 0.5).min(duration);
        let bytes = fs::read(frame).map_err(|error| format!("{}: {error}", frame.display()))?;
        let dimensions = dimensions(&bytes);
        if let Some(region) = region {
            let Some((width, height)) = dimensions else {
                return Err(format!(
                    "`--region` needs a readable frame size; frame {number} has no PNG header"
                ));
            };
            if region.x2 > width || region.y2 > height {
                return Err(format!(
                    "`--region` [{}, {}, {}, {}] is outside the {width}x{height} frame {number}",
                    region.x1, region.y1, region.x2, region.y2
                ));
            }
        }
        let focus = format!(
            "{}\n\nWhole-clip deterministic temporal evidence (advisory pointer): {}",
            video_frame_question(question, number, frames.len(), duration),
            telemetry
        );
        let (assessment, boxes) = assess_image(
            frame, dimensions, &focus, None, &backend, timeout, region, None,
        )?;
        results.push((number, time, assessment, boxes));
    }

    if json {
        crate::json_out::print(
            serde_json::json!({
                "status": "assessed",
                "video": shown,
                "duration_seconds": duration,
                "frames": results.iter().map(|(number, time, assessment, boxes)| {
                    serde_json::json!({
                        "index": number,
                        "time_seconds": time,
                        "boxes": boxes_json(boxes),
                        "assessment": assessment,
                    })
                }).collect::<Vec<_>>(),
                "temporal_scan": scan.json(),
                "model": "Gemma-4-12B",
                "runtime": "llama.cpp",
                "advisory": true,
                "question": question,
            }),
            &file,
        )
        .map_err(|error| format!("image: {error}"))?;
    } else {
        println!(
            "video: {shown} ({duration:.2}s, {} frame(s))",
            results.len()
        );
        if !question.trim().is_empty() {
            println!("question: {}", question.trim());
        }
        println!("temporal scan: {telemetry}");
        println!(
            "model: Gemma-4-12B via llama.cpp (local; advisory, not attested; boxes are estimates)"
        );
        for (number, time, assessment, _) in &results {
            println!();
            println!("## frame {number} (t≈{time:.1}s)");
            println!("{assessment}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn video_exceeds_limit(duration: f64) -> bool {
    duration > MAX_VIDEO_SECONDS
}

fn probe_video_duration(file: &Path) -> Result<f64, String> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(file)
        .output()
        .map_err(|error| format!("ffprobe: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!(
            "ffprobe failed for `{}`{}",
            file.display(),
            if stderr.is_empty() {
                String::new()
            } else {
                format!(": {stderr}")
            }
        ));
    }
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("ffprobe returned no duration for `{}`", file.display()))
}

fn video_frame_question(question: &str, number: usize, count: usize, duration: f64) -> String {
    let question = question.trim();
    if question.is_empty() {
        format!(
            "This is frame {number} of {count} sampled from a {duration:.1}s video. Describe the scene and objects, and note any motion or change from the previous frame."
        )
    } else {
        format!("This is frame {number} of {count} sampled from a {duration:.1}s video. {question}")
    }
}

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_vision_prompt(
    image: &Path,
    prompt: &str,
    backend: &Backend,
    timeout: u64,
) -> Result<String, String> {
    let assessment = match backend {
        Backend::Server(url) => request_server(url, image, prompt, timeout)?,
        Backend::Cli(vision) => run_cli(vision, image, prompt, timeout)?,
    };
    let assessment = assessment.trim();
    if assessment.is_empty() {
        return Err("the vision model returned no text".to_string());
    }
    Ok(assessment.to_string())
}

/// Run the description and review passes for one image, then validate boxes
/// and merge both reports into one advisory answer.
fn assess_dual_image(
    image: &Path,
    dimensions: Option<(u32, u32)>,
    description_prompt: &str,
    review_prompt: &str,
    backend: &Backend,
    timeout: u64,
) -> Result<(String, Option<BoxStats>), String> {
    let (description, review) = match backend {
        Backend::Server(_) => std::thread::scope(|scope| {
            let description =
                scope.spawn(|| run_vision_prompt(image, description_prompt, backend, timeout));
            let review = scope.spawn(|| run_vision_prompt(image, review_prompt, backend, timeout));
            let description = description
                .join()
                .unwrap_or_else(|_| Err("description pass panicked".to_string()));
            let review = review
                .join()
                .unwrap_or_else(|_| Err("review pass panicked".to_string()));
            (description, review)
        }),
        Backend::Cli(_) => (
            run_vision_prompt(image, description_prompt, backend, timeout),
            run_vision_prompt(image, review_prompt, backend, timeout),
        ),
    };
    let description = description?;
    let review = review?;
    let combined = format!("DESCRIPTION\n{description}\n\nREVIEW\n{review}");
    Ok(finalize_assessment(combined, dimensions))
}

fn finalize_assessment(
    combined: String,
    dimensions: Option<(u32, u32)>,
) -> (String, Option<BoxStats>) {
    match dimensions {
        Some(dimensions) => {
            let (checked, stats) = box_check(combined.trim(), dimensions);
            (checked, Some(stats))
        }
        None => (combined, None),
    }
}

#[allow(clippy::too_many_arguments)]
fn assess_image(
    image: &Path,
    dimensions: Option<(u32, u32)>,
    question: &str,
    scope: Option<Scope>,
    backend: &Backend,
    timeout: u64,
    region: Option<Region>,
    role: Option<&str>,
) -> Result<(String, Option<BoxStats>), String> {
    if combined_passes_enabled() {
        let prompt = build_combined_prompt_scoped(question, dimensions, scope, region, role);
        let response = run_vision_prompt(image, &prompt, backend, timeout)?;
        let combined = normalize_combined_assessment(&response);
        return Ok(finalize_assessment(combined, dimensions));
    }
    let description_prompt =
        build_description_prompt_scoped(question, dimensions, scope, region, role);
    let review_prompt = build_review_prompt_scoped(question, dimensions, scope, region, role);
    assess_dual_image(
        image,
        dimensions,
        &description_prompt,
        &review_prompt,
        backend,
        timeout,
    )
}

fn run_cli(vision: &Vision, image: &Path, prompt: &str, timeout: u64) -> Result<String, String> {
    let _slot = crate::vision_server::acquire_inspect_slot()?;
    let arguments = vec![
        "-m".to_string(),
        vision.model.display().to_string(),
        "--mmproj".to_string(),
        vision.mmproj.display().to_string(),
        "--jinja".to_string(),
        "--image".to_string(),
        image.display().to_string(),
        "-p".to_string(),
        prompt.to_string(),
        "-n".to_string(),
        IMAGE_MAX_TOKENS.to_string(),
        "--temp".to_string(),
        "0.1".to_string(),
        "-ngl".to_string(),
        "999".to_string(),
        "-fa".to_string(),
        "on".to_string(),
        "--image-min-tokens".to_string(),
        "1024".to_string(),
        "-c".to_string(),
        "32768".to_string(),
    ];
    let mut command = if timeout > 0 && command_exists("timeout") {
        let mut command = Command::new("timeout");
        command.args([
            "--signal=TERM",
            "--kill-after=5",
            &timeout.to_string(),
            &vision.bin,
        ]);
        command.args(&arguments);
        command
    } else {
        let mut command = Command::new(&vision.bin);
        command.args(&arguments);
        command
    };
    let output = command
        .output()
        .map_err(|error| format!("{}: {error}", vision.bin))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        let reason = if output.status.code() == Some(124) {
            format!("timed out after {timeout}s")
        } else {
            format!("exit {}", output.status)
        };
        return Err(format!(
            "the vision model failed ({reason}){}",
            if tail.is_empty() {
                String::new()
            } else {
                format!(":\n{tail}")
            }
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn request_server(url: &str, image: &Path, prompt: &str, timeout: u64) -> Result<String, String> {
    if !command_exists("curl") {
        return Err("the shared vision server needs `curl`".to_string());
    }
    if !command_exists("base64") {
        return Err("the shared vision server needs `base64`".to_string());
    }
    let _slot = crate::vision_server::acquire_inspect_slot()?;
    let encoded = Command::new("base64")
        .arg("-w0")
        .arg(image)
        .output()
        .map_err(|error| format!("base64: {error}"))?;
    if !encoded.status.success() {
        return Err(format!(
            "base64 failed for {}: {}",
            image.display(),
            String::from_utf8_lossy(&encoded.stderr).trim()
        ));
    }
    let base64 = String::from_utf8_lossy(&encoded.stdout).trim().to_string();
    let mime = match image
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        _ => "image/jpeg",
    };
    let payload = serde_json::json!({
        "model": "default",
        "messages": [{
            "role": "user",
            "content": [
                {"type": "text", "text": prompt},
                {"type": "image_url", "image_url": {"url": format!("data:{mime};base64,{base64}")}},
            ],
        }],
        "max_tokens": IMAGE_MAX_TOKENS,
        "temperature": 0.1,
        "chat_template_kwargs": {"enable_thinking": false},
    });
    post_chat(url, &payload, timeout)
}

fn request_server_video(
    url: &str,
    video: &Path,
    prompt: &str,
    timeout: u64,
) -> Result<String, String> {
    if !command_exists("curl") {
        return Err("the shared vision server needs `curl`".to_string());
    }
    if !command_exists("base64") {
        return Err("the shared vision server needs `base64`".to_string());
    }
    let _slot = crate::vision_server::acquire_inspect_slot()?;
    let encoded = Command::new("base64")
        .arg("-w0")
        .arg(video)
        .output()
        .map_err(|error| format!("base64: {error}"))?;
    if !encoded.status.success() {
        return Err(format!(
            "base64 failed for {}: {}",
            video.display(),
            String::from_utf8_lossy(&encoded.stderr).trim()
        ));
    }
    let base64 = String::from_utf8_lossy(&encoded.stdout).trim().to_string();
    let mime = match video
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("webm") => "video/webm",
        _ => "video/mp4",
    };
    let payload = serde_json::json!({
        "model": "default",
        "messages": [{
            "role": "user",
            "content": [
                {"type": "text", "text": prompt},
                {"type": "video_url", "video_url": {"url": format!("data:{mime};base64,{base64}")}},
            ],
        }],
        "max_tokens": 1024,
        "temperature": 0.1,
        "chat_template_kwargs": {"enable_thinking": false},
    });
    post_chat(url, &payload, timeout)
}

fn post_chat(url: &str, payload: &serde_json::Value, timeout: u64) -> Result<String, String> {
    let body = serde_json::to_vec(payload).map_err(|error| format!("vision: {error}"))?;
    use std::io::Write;
    let mut child = Command::new("curl")
        .args([
            "-sS",
            "--max-time",
            &timeout.to_string(),
            "-X",
            "POST",
            &format!("{url}/v1/chat/completions"),
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("curl: {error}"))?;
    child
        .stdin
        .as_mut()
        .ok_or("curl: no stdin")?
        .write_all(&body)
        .map_err(|error| format!("curl: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("curl: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = if output.status.code() == Some(28) {
            format!("timed out after {timeout}s")
        } else {
            format!("exit {}", output.status)
        };
        return Err(format!(
            "the vision server failed ({reason}): {}",
            stderr.trim()
        ));
    }
    let response: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("vision server response: {error}"))?;
    response["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| {
            format!(
                "vision server response has no text: {}",
                String::from_utf8_lossy(&output.stdout).trim()
            )
        })
}

fn boxes_json(boxes: &Option<BoxStats>) -> serde_json::Value {
    boxes
        .as_ref()
        .map(|stats| {
            serde_json::json!({
                "total": stats.total,
                "valid": stats.valid,
                "invalid": stats.invalid,
                "examples": stats.examples,
                "convention": stats.convention,
            })
        })
        .unwrap_or(serde_json::Value::Null)
}

#[allow(clippy::too_many_arguments)]
fn run_images(
    paths: &[String],
    root: Option<&Path>,
    json: bool,
    timeout: u64,
    question: &str,
    grid: Grid,
    region: Option<Region>,
    roles: &[String],
) -> Result<ExitCode, String> {
    if paths.len() > MAX_FRAMES_PER_REQUEST {
        return Err(
            "Rheo image review accepts at most 3 images per call; pass 2-3 image paths or use one single-strip image with `panels` (1, 2x1, 1x2, 3x1, or 1x3)"
                .to_string(),
        );
    }
    if grid.count() > 1 {
        return Err(
            "`--panels` is for one composite image; pass separate images without `--panels`"
                .to_string(),
        );
    }
    if region.is_some() {
        return Err("`--region` is one image; pass a single image or drop the region".to_string());
    }
    if !roles.is_empty() && roles.len() != paths.len() {
        return Err(format!(
            "`--roles` has {} names for {} images",
            roles.len(),
            paths.len()
        ));
    }
    let mut lease = None;
    let backend = if server_enabled() {
        let (url, guard) = crate::vision_server::lease()?;
        lease = Some(guard);
        Backend::Server(url)
    } else {
        Backend::Cli(vision()?)
    };
    let _lease = lease;
    let mut results = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let mut file = PathBuf::from(path);
        if !file.is_file() {
            if file.is_absolute() {
                return Err(image_missing_error(path, root));
            }
            let Some(root_dir) = root else {
                return Err(image_missing_error(path, None));
            };
            let candidate = root_dir.join(path);
            if !candidate.is_file() {
                return Err(image_missing_error(path, Some(root_dir)));
            }
            file = candidate;
        }
        let shown = file.display().to_string();
        let bytes = std::fs::read(&file).map_err(|error| format!("{shown}: {error}"))?;
        let dimensions = dimensions(&bytes);
        if let Some((cols, rows)) = composite_grid(&file, dimensions) {
            return Err(composite_grid_error(
                &format!("{shown}: "),
                cols,
                rows,
                true,
            ));
        }
        let role = roles.get(index).map(String::as_str);
        let (assessment, boxes) = assess_image(
            &file,
            dimensions,
            question,
            Some(Scope::Image {
                index: index + 1,
                count: paths.len(),
            }),
            &backend,
            timeout,
            None,
            role,
        )
        .map_err(|error| format!("image {}: {error}", index + 1))?;
        results.push((shown, dimensions, assessment, boxes));
    }
    if json {
        crate::json_out::print(
            serde_json::json!({
                "status": "assessed",
                "mode": "per_image",
                "count": results.len(),
                "roles": roles,
                "model": "Gemma-4-12B",
                "runtime": "llama.cpp",
                "advisory": true,
                "question": question,
                "images": results.iter().enumerate().map(|(index, (shown, dimensions, assessment, boxes))| {
                    serde_json::json!({
                        "image": index + 1,
                        "path": shown,
                        "role": roles.get(index),
                        "width": dimensions.map(|(width, _)| width),
                        "height": dimensions.map(|(_, height)| height),
                        "boxes": boxes_json(boxes),
                        "assessment": assessment,
                    })
                }).collect::<Vec<_>>(),
            }),
            Path::new(&results[0].0),
        )
        .map_err(|error| format!("image: {error}"))?;
    } else {
        println!("images: {}", results.len());
        if !roles.is_empty() {
            println!("roles: {}", roles.join(", "));
        }
        if !question.trim().is_empty() {
            println!("question: {}", question.trim());
        }
        println!(
            "model: Gemma-4-12B via llama.cpp (local; advisory, not attested; boxes are estimates)"
        );
        for (index, (shown, dimensions, assessment, _)) in results.iter().enumerate() {
            println!();
            let role = roles
                .get(index)
                .map(|role| format!(", role: {role}"))
                .unwrap_or_default();
            let size = dimensions
                .map(|(width, height)| format!(", {width}x{height}"))
                .unwrap_or_default();
            println!(
                "## image {}/{}{role} ({shown}{size})",
                index + 1,
                results.len()
            );
            println!("{assessment}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[allow(clippy::too_many_arguments)]
fn run_panels(
    file: &Path,
    shown: &str,
    width: u32,
    height: u32,
    grid: Grid,
    question: &str,
    roles: &[String],
    json: bool,
    timeout: u64,
    backend: &Backend,
) -> Result<ExitCode, String> {
    let Grid { cols, rows } = grid;
    let count = grid.count();
    if width < cols as u32 || height < rows as u32 {
        return Err(format!(
            "{width}x{height} is too small for a {cols}x{rows} panel grid; use fewer panels"
        ));
    }
    if !command_exists("ffmpeg") {
        return Err("panel mode needs ffmpeg (install it, or use panels=1)".to_string());
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("rheo-panels-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    let cell_width = width / cols as u32;
    let cell_height = height / rows as u32;
    let mut results = Vec::new();
    for row in 0..rows {
        for col in 0..cols {
            let index = row * cols + col + 1;
            let x = col as u32 * cell_width;
            let y = row as u32 * cell_height;
            let panel_w = if col + 1 == cols {
                width - x
            } else {
                cell_width
            };
            let panel_h = if row + 1 == rows {
                height - y
            } else {
                cell_height
            };
            let out = dir.join(format!("panel-{index}.png"));
            let filter = format!("crop={panel_w}:{panel_h}:{x}:{y}");
            let status = Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-i"])
                .arg(file)
                .args(["-vf", &filter, "-frames:v", "1"])
                .arg(&out)
                .status()
                .map_err(|error| format!("ffmpeg: {error}"))?;
            if !status.success() {
                return Err(format!("panel {index} crop failed"));
            }
            let (assessment, boxes) = assess_image(
                &out,
                Some((panel_w, panel_h)),
                question,
                Some(Scope::Panel { index, count }),
                backend,
                timeout,
                None,
                roles.get(index - 1).map(String::as_str),
            )
            .map_err(|error| format!("panel {index}: {error}"))?;
            results.push((index, panel_w, panel_h, assessment, boxes));
        }
    }
    if json {
        crate::json_out::print(
            serde_json::json!({
                "status": "assessed",
                "image": shown,
                "width": width,
                "height": height,
                "cols": cols,
                "rows": rows,
                "panel_width": cell_width,
                "panel_height": cell_height,
                "mode": "per_panel",
                "roles": roles,
                "model": "Gemma-4-12B",
                "runtime": "llama.cpp",
                "advisory": true,
                "question": question,
                "panels": results.iter().map(|(index, panel_w, panel_h, assessment, boxes)| {
                    serde_json::json!({
                        "panel": index,
                        "role": roles.get(index - 1),
                        "width": panel_w,
                        "height": panel_h,
                        "boxes": boxes_json(boxes),
                        "assessment": assessment,
                    })
                }).collect::<Vec<_>>(),
            }),
            file,
        )
        .map_err(|error| format!("image: {error}"))?;
    } else {
        println!("image: {shown} ({width}x{height})");
        if rows == 1 {
            println!("panels: {count} ({cell_width}x{cell_height})");
        } else {
            println!(
                "panels: {count} ({cols} cols x {rows} rows, {cell_width}x{cell_height} each)"
            );
        }
        if !roles.is_empty() {
            println!("roles: {}", roles.join(", "));
        }
        if !question.trim().is_empty() {
            println!("question: {}", question.trim());
        }
        println!(
            "model: Gemma-4-12B via llama.cpp (local; advisory, not attested; boxes are estimates)"
        );
        for (index, panel_w, panel_h, assessment, _) in &results {
            println!();
            let role = roles
                .get(index - 1)
                .map(|role| format!(", role: {role}"))
                .unwrap_or_default();
            println!("## panel {index}/{count}{role} ({panel_w}x{panel_h})");
            println!("{assessment}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct BoxStats {
    total: usize,
    valid: usize,
    invalid: usize,
    examples: Vec<String>,
    convention: Option<&'static str>,
}

#[derive(Clone)]
struct ParsedBox {
    open: usize,
    close: usize,
    values: (u32, u32, u32, u32),
    labelled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AxisOrder {
    XFirst,
    YFirst,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CoordinateScale {
    Pixel,
    Normalized,
}

fn scale_axis(value: u32, dimension: u32) -> u32 {
    let scaled = (u64::from(value) * u64::from(dimension) + 500) / 1000;
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

fn convert_box(
    parsed: &ParsedBox,
    order: AxisOrder,
    scale: CoordinateScale,
    width: u32,
    height: u32,
) -> (u32, u32, u32, u32) {
    let (a, b, c, d) = parsed.values;
    if parsed.labelled {
        return match scale {
            CoordinateScale::Pixel => (a, b, c, d),
            CoordinateScale::Normalized => (
                scale_axis(a, width),
                scale_axis(b, height),
                scale_axis(c, width),
                scale_axis(d, height),
            ),
        };
    }
    let (x1, y1, x2, y2) = match order {
        AxisOrder::XFirst => (a, b, c, d),
        AxisOrder::YFirst => (b, a, d, c),
    };
    match scale {
        CoordinateScale::Pixel => (x1, y1, x2, y2),
        CoordinateScale::Normalized => (
            scale_axis(x1, width),
            scale_axis(y1, height),
            scale_axis(x2, width),
            scale_axis(y2, height),
        ),
    }
}

fn box_reason(box_: (u32, u32, u32, u32), width: u32, height: u32) -> Option<String> {
    let (x1, y1, x2, y2) = box_;
    if x1 >= x2 {
        Some(format!("x1 {x1} >= x2 {x2}"))
    } else if y1 >= y2 {
        Some(format!("y1 {y1} >= y2 {y2}"))
    } else if x2 > width {
        Some(format!("x2 {x2} > width {width}"))
    } else if y2 > height {
        Some(format!("y2 {y2} > height {height}"))
    } else {
        None
    }
}

fn valid_boxes(
    boxes: &[ParsedBox],
    order: AxisOrder,
    scale: CoordinateScale,
    dimensions: (u32, u32),
) -> usize {
    boxes
        .iter()
        .filter(|parsed| {
            let converted = convert_box(parsed, order, scale, dimensions.0, dimensions.1);
            box_reason(converted, dimensions.0, dimensions.1).is_none()
        })
        .count()
}

/// Validate pixel boxes, or convert a consistent legacy `[y1, x1, y2, x2]`
/// / 0..1000 normalized convention to pixel `[x1, y1, x2, y2]` before checking
/// them against the frame. Rewritten boxes are labelled so the convention is
/// unambiguous in the stored response.
fn box_check(text: &str, (width, height): (u32, u32)) -> (String, BoxStats) {
    let mut parsed = Vec::new();
    let mut from = 0usize;
    while let Some(open) = text[from..].find('[') {
        let open = from + open;
        let Some(close) = text[open..].find(']').map(|offset| open + offset) else {
            break;
        };
        let content = &text[open + 1..close];
        if content.len() <= 120
            && let Some(values) = parse_box(content)
        {
            parsed.push(ParsedBox {
                open,
                close,
                values,
                labelled: content.contains('='),
            });
        }
        from = close + 1;
    }
    if parsed.is_empty() {
        return (text.to_string(), BoxStats::default());
    }
    let dimensions = (width, height);
    let list_count = parsed.iter().filter(|parsed| !parsed.labelled).count();
    let all_le_1000 = parsed.iter().all(|parsed| {
        let (a, b, c, d) = parsed.values;
        [a, b, c, d].iter().all(|value| *value <= 1000)
    });
    let edge_1000_hits = parsed
        .iter()
        .map(|parsed| {
            let (a, b, c, d) = parsed.values;
            [a, b, c, d].iter().filter(|value| **value == 1000).count()
        })
        .sum::<usize>();
    let normalized_plausible =
        all_le_1000 && edge_1000_hits >= 2 && (width > 1000 || height > 1000);
    let pixel_x = valid_boxes(
        &parsed,
        AxisOrder::XFirst,
        CoordinateScale::Pixel,
        dimensions,
    );
    let pixel_y = valid_boxes(
        &parsed,
        AxisOrder::YFirst,
        CoordinateScale::Pixel,
        dimensions,
    );
    let best_pixel = pixel_x.max(pixel_y);
    let (order, scale) = if all_le_1000 {
        let norm_x = valid_boxes(
            &parsed,
            AxisOrder::XFirst,
            CoordinateScale::Normalized,
            dimensions,
        );
        let norm_y = valid_boxes(
            &parsed,
            AxisOrder::YFirst,
            CoordinateScale::Normalized,
            dimensions,
        );
        let best_norm = norm_x.max(norm_y);
        if best_norm > best_pixel || (normalized_plausible && best_norm >= best_pixel) {
            let order = if list_count == 0 {
                AxisOrder::XFirst
            } else if pixel_y > pixel_x {
                AxisOrder::YFirst
            } else if pixel_x > pixel_y {
                AxisOrder::XFirst
            } else if norm_y >= norm_x {
                AxisOrder::YFirst
            } else {
                AxisOrder::XFirst
            };
            (order, CoordinateScale::Normalized)
        } else if pixel_y > pixel_x {
            (AxisOrder::YFirst, CoordinateScale::Pixel)
        } else {
            (AxisOrder::XFirst, CoordinateScale::Pixel)
        }
    } else if pixel_y > pixel_x {
        (AxisOrder::YFirst, CoordinateScale::Pixel)
    } else {
        (AxisOrder::XFirst, CoordinateScale::Pixel)
    };
    let convention = match (order, scale) {
        (AxisOrder::XFirst, CoordinateScale::Pixel) => None,
        (AxisOrder::YFirst, CoordinateScale::Pixel) => Some("y1,x1,y2,x2"),
        (AxisOrder::XFirst, CoordinateScale::Normalized) => Some("normalized 0..1000"),
        (AxisOrder::YFirst, CoordinateScale::Normalized) => Some("normalized y1,x1,y2,x2 0..1000"),
    };
    let mut checked = text.to_string();
    if convention.is_some() {
        for occurrence in parsed.iter().rev() {
            let (x1, y1, x2, y2) = convert_box(occurrence, order, scale, width, height);
            let replacement = format!("[x1={x1}, y1={y1}, x2={x2}, y2={y2}]");
            checked.replace_range(occurrence.open..=occurrence.close, &replacement);
        }
    }
    let mut stats = BoxStats {
        total: parsed.len(),
        convention,
        ..Default::default()
    };
    for occurrence in &parsed {
        let converted = convert_box(occurrence, order, scale, width, height);
        match box_reason(converted, width, height) {
            None => stats.valid += 1,
            Some(reason) => {
                stats.invalid += 1;
                if stats.examples.len() < 3 {
                    let (x1, y1, x2, y2) = converted;
                    stats
                        .examples
                        .push(format!("[{x1},{y1},{x2},{y2}] {reason}"));
                }
            }
        }
    }
    let note = if stats.invalid == 0 {
        match stats.convention {
            Some(convention) => format!(
                "box check: {} boxes, all within {width}x{height} (converted from {convention}; coordinates are pixels)",
                stats.total
            ),
            None => format!(
                "box check: {} boxes, all within {width}x{height}",
                stats.total
            ),
        }
    } else {
        let base = format!(
            "box check: {} of {} boxes out of frame ({}); coordinates are estimates",
            stats.invalid,
            stats.total,
            stats.examples.join("; ")
        );
        match stats.convention {
            Some(convention) => format!("{base} (interpreted as {convention})"),
            None => {
                let looks_normalized = parsed.iter().all(|occ| {
                    let (a, b, c, d) = occ.values;
                    a <= 1000 && b <= 1000 && c <= 1000 && d <= 1000
                }) && (width < 1000 || height < 1000);
                if looks_normalized {
                    format!(
                        "{base} (values in 0..=1000 often indicate normalized coords, not pixels)"
                    )
                } else {
                    base
                }
            }
        }
    };
    (format!("{checked}\n\n{note}"), stats)
}

fn parse_box(content: &str) -> Option<(u32, u32, u32, u32)> {
    if content.contains('=') {
        return Some((
            labelled(content, "x1")?,
            labelled(content, "y1")?,
            labelled(content, "x2")?,
            labelled(content, "y2")?,
        ));
    }
    let values: Vec<u32> = content
        .split(',')
        .map(|value| value.trim().parse::<u32>())
        .collect::<Result<_, _>>()
        .ok()?;
    match values.as_slice() {
        [x1, y1, x2, y2] => Some((*x1, *y1, *x2, *y2)),
        _ => None,
    }
}

fn labelled(content: &str, key: &str) -> Option<u32> {
    let at = content.find(key)? + key.len();
    let rest = content[at..].trim_start();
    let rest = rest.strip_prefix('=').unwrap_or(rest).trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// Detect a regular tiled contact sheet/composite above the active frame limit.
///
/// The scan decodes one small luma raster with ffmpeg (longest side 512),
/// projects column/row boundary differences, and accepts only an equal grid
/// whose every seam is either a uniform separator band or a strong boundary
/// discontinuity. It is best-effort and returns `None` when ffmpeg is absent
/// or the image cannot be decoded.
const COMPOSITE_SEAM_PIXEL_DELTA: f32 = 10.0;
const COMPOSITE_SEAM_COVERAGE: f32 = 0.48;
const COMPOSITE_STRIP_SEAM_COVERAGE: f32 = 0.55;

fn composite_grid(path: &Path, dimensions: Option<(u32, u32)>) -> Option<(usize, usize)> {
    let (width, height) = dimensions?;
    if !command_exists("ffmpeg") || width == 0 || height == 0 {
        return None;
    }
    let longest = width.max(height) as f64;
    let scale = (512.0 / longest).min(1.0);
    let scaled_w = ((width as f64 * scale).round() as u32).max(1);
    let scaled_h = ((height as f64 * scale).round() as u32).max(1);
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={scaled_w}:{scaled_h}:flags=bilinear"),
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-",
        ])
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.len() != (scaled_w * scaled_h * 3) as usize {
        return None;
    }
    detect_composite_grid(scaled_w as usize, scaled_h as usize, &output.stdout)
}

fn detect_composite_grid(width: usize, height: usize, rgb: &[u8]) -> Option<(usize, usize)> {
    let pixels = width * height;
    if pixels == 0 || rgb.len() < pixels * 3 {
        return None;
    }
    let mut luma = vec![0f32; pixels];
    let mut col_sum = vec![0f64; width];
    let mut col_sq = vec![0f64; width];
    let mut row_sum = vec![0f64; height];
    let mut row_sq = vec![0f64; height];
    for y in 0..height {
        for x in 0..width {
            let i = (y * width + x) * 3;
            let value = (f32::from(rgb[i]) + f32::from(rgb[i + 1]) + f32::from(rgb[i + 2])) / 3.0;
            luma[y * width + x] = value;
            let value = f64::from(value);
            col_sum[x] += value;
            col_sq[x] += value * value;
            row_sum[y] += value;
            row_sq[y] += value * value;
        }
    }
    let mut dc = vec![0f32; width];
    let mut dr = vec![0f32; height];
    let mut dc_covered = vec![0usize; width];
    let mut dr_covered = vec![0usize; height];
    for y in 0..height {
        for x in 1..width {
            let delta = (luma[y * width + x] - luma[y * width + x - 1]).abs();
            dc[x] += delta;
            if delta >= COMPOSITE_SEAM_PIXEL_DELTA {
                dc_covered[x] += 1;
            }
        }
    }
    if height > 0 {
        for value in &mut dc {
            *value /= height as f32;
        }
    }
    let dc_coverage: Vec<f32> = dc_covered
        .iter()
        .map(|count| *count as f32 / height.max(1) as f32)
        .collect();
    for y in 1..height {
        let mut sum = 0f32;
        let mut covered = 0usize;
        for x in 0..width {
            let delta = (luma[y * width + x] - luma[(y - 1) * width + x]).abs();
            sum += delta;
            if delta >= COMPOSITE_SEAM_PIXEL_DELTA {
                covered += 1;
            }
        }
        dr[y] = sum / width as f32;
        dr_covered[y] = covered;
    }
    let dr_coverage: Vec<f32> = dr_covered
        .iter()
        .map(|count| *count as f32 / width.max(1) as f32)
        .collect();
    if width <= 1 || height <= 1 {
        return None;
    }
    let col_sep: Vec<bool> = (0..width)
        .map(|x| {
            let n = height as f64;
            let mean = col_sum[x] / n;
            let var = (col_sq[x] / n - mean * mean).max(0.0);
            var < 4.0 && mean < 8.0
        })
        .collect();
    let row_sep: Vec<bool> = (0..height)
        .map(|y| {
            let n = width as f64;
            let mean = row_sum[y] / n;
            let var = (row_sq[y] / n - mean * mean).max(0.0);
            var < 4.0 && mean < 8.0
        })
        .collect();
    let mut scratch = vec![0f32; height.max(width)];
    let mut dc_med = vec![0f32; width];
    for x in 1..width {
        for y in 0..height {
            scratch[y] = (luma[y * width + x] - luma[y * width + x - 1]).abs();
        }
        dc_med[x] = median_f32(&mut scratch[..height]);
    }
    let mut dr_med = vec![0f32; height];
    for y in 1..height {
        for x in 0..width {
            scratch[x] = (luma[y * width + x] - luma[(y - 1) * width + x]).abs();
        }
        dr_med[y] = median_f32(&mut scratch[..width]);
    }
    let med_c = median_f32(&mut dc[1..].to_vec());
    let med_r = median_f32(&mut dr[1..].to_vec());
    let thr_c = (med_c * 2.2).max(8.0);
    let thr_r = (med_r * 2.2).max(8.0);
    let mut best: Option<(usize, usize)> = None;
    for cols in 1..=8usize {
        if cols > 1 && width / cols < 16 {
            continue;
        }
        for rows in 1..=8usize {
            if rows > 1 && height / rows < 16 {
                continue;
            }
            let frames = cols * rows;
            if frames <= 1 || frames > 64 {
                continue;
            }
            if let Some((bc, br)) = best
                && bc * br >= frames
            {
                continue;
            }
            let vertical_coverage = if rows > 1 {
                COMPOSITE_SEAM_COVERAGE
            } else {
                COMPOSITE_STRIP_SEAM_COVERAGE
            };
            let horizontal_coverage = if cols > 1 {
                COMPOSITE_SEAM_COVERAGE
            } else {
                COMPOSITE_STRIP_SEAM_COVERAGE
            };
            let ok = (1..cols).all(|i| {
                let b = width * i / cols;
                seam_ok(
                    b,
                    width,
                    2,
                    &dc,
                    &dc_med,
                    &col_sep,
                    &dc_coverage,
                    thr_c,
                    vertical_coverage,
                )
            }) && (1..rows).all(|j| {
                let b = height * j / rows;
                seam_ok(
                    b,
                    height,
                    2,
                    &dr,
                    &dr_med,
                    &row_sep,
                    &dr_coverage,
                    thr_r,
                    horizontal_coverage,
                )
            });
            if ok && !mirror_symmetric_strip(width, height, &luma, cols, rows) {
                best = Some((cols, rows));
            }
        }
    }
    best
}

fn mirror_symmetric_strip(
    width: usize,
    height: usize,
    luma: &[f32],
    cols: usize,
    rows: usize,
) -> bool {
    let mut sum = 0f64;
    let mut count = 0usize;
    match (cols, rows) {
        (2, 1) => {
            for y in 0..height {
                for x in 0..width / 2 {
                    sum +=
                        f64::from((luma[y * width + x] - luma[y * width + (width - 1 - x)]).abs());
                    count += 1;
                }
            }
        }
        (1, 2) => {
            for y in 0..height / 2 {
                for x in 0..width {
                    sum +=
                        f64::from((luma[y * width + x] - luma[(height - 1 - y) * width + x]).abs());
                    count += 1;
                }
            }
        }
        _ => return false,
    }
    count > 0 && sum / count as f64 <= 4.0
}

fn median_f32(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mid = values.len() / 2;
    values.select_nth_unstable_by(mid, |a, b| a.total_cmp(b));
    values[mid]
}

#[allow(clippy::too_many_arguments)]
fn seam_ok(
    boundary: usize,
    length: usize,
    radius: usize,
    profile: &[f32],
    medians: &[f32],
    separators: &[bool],
    coverage: &[f32],
    threshold: f32,
    min_coverage: f32,
) -> bool {
    if boundary == 0 || boundary >= length {
        return false;
    }
    let separator = separators
        [boundary.saturating_sub(radius + 1)..=(boundary + radius + 1).min(length - 1)]
        .iter()
        .any(|value| *value);
    let search = if separator { radius.max(16) } else { radius };
    let lo = boundary.saturating_sub(search).max(1);
    let hi = (boundary + search).min(length - 1);
    if lo > hi {
        return false;
    }
    let (mut peak, mut at) = (0f32, lo);
    for (offset, value) in profile[lo..=hi].iter().enumerate() {
        if *value > peak {
            peak = *value;
            at = lo + offset;
        }
    }
    if peak < threshold {
        return false;
    }
    if coverage.get(at).copied().unwrap_or(0.0) < min_coverage {
        return false;
    }
    if at >= 1 && medians[at] < 6.0 {
        return false;
    }
    let mut background = Vec::with_capacity(4);
    for delta in [-8isize, -6, 6, 8] {
        let k = at as isize + delta;
        if k >= 1 && (k as usize) < length {
            background.push(profile[k as usize]);
        }
    }
    let bg = median_f32(&mut background);
    peak / (bg + 1.0) >= 1.7
}

/// PNG or JPEG dimensions from the header; a named image with an unreadable
/// header is still assessed (the model can read it), just without a size line.
fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    png_size(bytes).or_else(|| jpeg_size(bytes))
}

fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() >= 24 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some((width, height));
    }
    None
}

fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut at = 2usize;
    while at + 9 < bytes.len() {
        if bytes[at] != 0xFF {
            at += 1;
            continue;
        }
        let marker = bytes[at + 1];
        if (0xD0..=0xD9).contains(&marker) || marker == 0x01 {
            at += 2;
            continue;
        }
        let length = u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]) as usize;
        if matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        ) {
            let height = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]) as u32;
            let width = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]) as u32;
            return Some((width, height));
        }
        at += 2 + length;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_dimensions_are_read_from_the_header() {
        let bytes = [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R',
            0, 0, 0, 7, 0, 0, 0, 5,
        ];
        assert_eq!(dimensions(&bytes), Some((7, 5)));
    }

    #[test]
    fn boxes_outside_the_frame_are_counted() {
        let text = "one [10, 20, 30, 40]; two [x1=0, y1=0, x2=60, y2=10]; three [0, 0, 10, 2000]";
        let (checked, stats) = box_check(text, (50, 50));
        assert_eq!(stats.total, 3);
        assert_eq!(stats.valid, 1);
        assert_eq!(stats.invalid, 2);
        assert!(
            checked.contains("box check: 2 of 3 boxes out of frame"),
            "{checked}"
        );
        assert!(checked.contains("x2 60 > width 50"), "{checked}");
        assert!(checked.contains("y2 2000 > height 50"), "{checked}");
    }

    #[test]
    fn labelled_normalized_boxes_on_a_large_portrait_frame_are_converted() {
        let text = "Cat [x1=400, y1=385, x2=580, y2=600]; desk [x1=380, y1=740, x2=1000, y2=1000]";
        let (checked, stats) = box_check(text, (1181, 1568));
        assert_eq!(stats.total, 2);
        assert_eq!(stats.valid, 2);
        assert_eq!(stats.invalid, 0);
        assert_eq!(stats.convention, Some("normalized 0..1000"));
        assert!(
            checked.contains("[x1=472, y1=604, x2=685, y2=941]"),
            "{checked}"
        );
        assert!(
            checked.contains("[x1=449, y1=1160, x2=1181, y2=1568]"),
            "{checked}"
        );
    }

    #[test]
    fn compliant_boxes_get_a_clean_check() {
        let (checked, stats) = box_check("a [1, 2, 30, 40] b [0,0,50,50]", (50, 50));
        assert_eq!(stats.invalid, 0);
        assert!(
            checked.contains("box check: 2 boxes, all within 50x50"),
            "{checked}"
        );
    }

    #[test]
    fn normalized_y_first_boxes_are_converted_to_pixels() {
        let text =
            "HUD [930, 350, 1000, 530]; gun [750, 600, 1000, 1000]; red [340, 900, 630, 950]";
        let (checked, stats) = box_check(text, (1280, 720));
        assert_eq!(stats.total, 3);
        assert_eq!(stats.valid, 3);
        assert_eq!(stats.invalid, 0);
        assert_eq!(stats.convention, Some("normalized y1,x1,y2,x2 0..1000"));
        assert!(
            checked.contains("[x1=448, y1=670, x2=678, y2=720]"),
            "{checked}"
        );
        assert!(
            checked.contains("[x1=768, y1=540, x2=1280, y2=720]"),
            "{checked}"
        );
        assert!(
            checked.contains("[x1=1152, y1=245, x2=1216, y2=454]"),
            "{checked}"
        );
        assert!(
            checked.contains("box check: 3 boxes, all within 1280x720"),
            "{checked}"
        );
    }

    #[test]
    fn video_extensions_are_mp4_and_webm() {
        assert!(has_video_extension("clip.mp4"));
        assert!(has_video_extension("clip.WEBM"));
        assert!(!has_video_extension("clip.png"));
        assert!(!has_video_extension("clip"));
        assert!(has_vision_extension("shot.jpeg"));
        assert!(has_vision_extension("clip.mp4"));
    }

    #[test]
    fn a_video_prompt_asks_for_motion_without_boxes() {
        let prompt = build_video_prompt("", 3.0, None);
        assert!(prompt.contains("6 frames per second"), "{prompt}");
        assert!(prompt.contains("MOTION"), "{prompt}");
        assert!(prompt.contains("omit pixel boxes"), "{prompt}");
        let focused = build_video_prompt("Is the door closed?", 2.0, None);
        assert!(focused.contains("Is the door closed?"), "{focused}");
    }

    #[test]
    fn a_video_over_four_seconds_is_refused() {
        assert!(!video_exceeds_limit(4.0));
        assert!(!video_exceeds_limit(3.99));
        assert!(video_exceeds_limit(4.001));
        assert!(video_exceeds_limit(5.0));
    }

    #[test]
    fn a_video_frame_question_names_the_frame_and_duration() {
        let text = video_frame_question("", 2, 3, 2.5);
        assert!(text.contains("frame 2 of 3"), "{text}");
        assert!(text.contains("2.5s video"), "{text}");
        let focused = video_frame_question("Is the door closed?", 1, 1, 1.0);
        assert!(focused.contains("Is the door closed?"), "{focused}");
    }

    #[test]
    fn explicit_strip_grids_accept_one_to_three_and_reject_mixed_or_bigger() {
        assert_eq!(parse_panel_grid("1"), Ok(Grid::ONE));
        assert_eq!(parse_panel_grid("1x1"), Ok(Grid::ONE));
        assert_eq!(parse_panel_grid("2"), Ok(Grid { cols: 2, rows: 1 }));
        assert_eq!(parse_panel_grid("2x1"), Ok(Grid { cols: 2, rows: 1 }));
        assert_eq!(parse_panel_grid("1x2"), Ok(Grid { cols: 1, rows: 2 }));
        assert_eq!(parse_panel_grid("3"), Ok(Grid { cols: 3, rows: 1 }));
        assert_eq!(parse_panel_grid("3x1"), Ok(Grid { cols: 3, rows: 1 }));
        assert_eq!(parse_panel_grid("1x3"), Ok(Grid { cols: 1, rows: 3 }));
        assert_eq!(parse_panel_grid("\"3x1\""), Ok(Grid { cols: 3, rows: 1 }));
        assert_eq!(parse_panel_grid("'1x3'"), Ok(Grid { cols: 1, rows: 3 }));
        for value in ["2x2", "4", "4x1", "1x4", "5", "5x1", "3x2", "4x4"] {
            let error = parse_panel_grid(value).expect_err(value);
            assert!(error.contains("at most 3 panels per call"), "{error}");
            assert!(
                error.contains("single horizontal or vertical strip"),
                "{error}"
            );
            assert!(error.contains("max 3 panels, single strip only"), "{error}");
        }
    }

    #[test]
    fn four_panel_crops_name_their_position_and_never_compare_panels() {
        for (index, label) in ["top-left", "top-right", "bottom-left", "bottom-right"]
            .iter()
            .enumerate()
        {
            let prompt = build_review_prompt(
                "Compare the panels for seams.",
                Some((64, 32)),
                Some((index + 1, 4)),
                None,
                Some("lighting"),
            );
            assert!(
                prompt.contains(&format!("panel {} of 4", index + 1)),
                "{prompt}"
            );
            assert!(prompt.contains(&format!("the {label} panel")), "{prompt}");
            assert!(prompt.contains("role: lighting"), "{prompt}");
            assert!(prompt.contains("do not compare"), "{prompt}");
            assert!(prompt.contains("other panel is not visible"), "{prompt}");
        }
    }

    #[test]
    fn two_panel_crop_names_its_side_and_role() {
        let prompt = build_review_prompt(
            "Compare the panels.",
            Some((64, 32)),
            Some((1, 2)),
            None,
            Some("source"),
        );
        assert!(prompt.contains("panel 1 of 2"), "{prompt}");
        assert!(prompt.contains("the left panel"), "{prompt}");
        assert!(prompt.contains("role: source"), "{prompt}");
        assert!(prompt.contains("do not compare"), "{prompt}");
    }

    #[test]
    fn combined_prompt_keeps_description_and_review_contracts() {
        let prompt = build_combined_prompt(
            "Review this frame for glitches.",
            Some((128, 64)),
            Some((2, 4)),
            None,
            Some("render"),
        );
        assert!(prompt.contains("DESCRIPTION"), "{prompt}");
        assert!(prompt.contains("REVIEW"), "{prompt}");
        assert!(prompt.contains("sketchable scene paragraph"), "{prompt}");
        assert!(prompt.contains("Critical review rule"), "{prompt}");
        assert!(prompt.contains("VERDICT:"), "{prompt}");
        assert!(prompt.contains("panel 2 of 4"), "{prompt}");
        assert!(prompt.contains("the top-right panel"), "{prompt}");
        assert!(prompt.contains("role: render"), "{prompt}");
    }

    #[test]
    fn combined_assessment_headings_are_normalized() {
        let explicit = normalize_combined_assessment("DESCRIPTION\nA door.\n\nREVIEW\nclean");
        assert_eq!(explicit, "DESCRIPTION\nA door.\n\nREVIEW\nclean");
        let split = normalize_combined_assessment("1. OVERALL: A door.\n\n4. ODDITIES: clean");
        assert!(split.starts_with("DESCRIPTION\n"), "{split}");
        assert!(split.contains("\n\nREVIEW\n4. ODDITIES"), "{split}");
        let bare = normalize_combined_assessment("A test scene.");
        assert!(bare.contains("DESCRIPTION\nA test scene."), "{bare}");
        assert!(bare.contains("REVIEW"), "{bare}");
        assert!(!combined_passes_from(None));
        assert!(combined_passes_from(Some("1")));
        assert!(combined_passes_from(Some("combined")));
        assert!(!combined_passes_from(Some("0")));
        assert!(!combined_passes_from(Some("dual")));
    }

    #[test]
    fn composite_grid_detects_tiled_and_two_frame_strips() {
        let (w, h) = (128usize, 64usize);
        let mut strip = vec![0u8; w * 3 * h];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 3;
                let base = if x < 64 { 20 } else { 200 };
                let value = base + (y as u8 / 4) * 3;
                strip[i] = value;
                strip[i + 1] = value;
                strip[i + 2] = value;
            }
        }
        assert_eq!(detect_composite_grid(w, h, &strip), Some((2, 1)));
        let mut grid = vec![0u8; w * 3 * h];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 3;
                let cell = usize::from(x >= 64) + 2 * usize::from(y >= 32);
                let base = [20u8, 90, 160, 230][cell];
                let value = base.wrapping_add(((x % 64) as u8 / 3) ^ ((y % 32) as u8 / 2));
                grid[i] = value;
                grid[i + 1] = value;
                grid[i + 2] = value;
            }
        }
        assert_eq!(detect_composite_grid(w, h, &grid), Some((2, 2)));

        // A 3x1 strip of distinct frames is also a composite.
        let mut three = vec![0u8; 192 * 3 * 64];
        for y in 0..64 {
            for x in 0..192 {
                let col = x / 64;
                let value =
                    [30u8, 130, 220][col].wrapping_add(((x % 64) as u8 / 3) ^ ((y % 32) as u8 / 2));
                let i = (y * 192 + x) * 3;
                three[i] = value;
                three[i + 1] = value;
                three[i + 2] = value;
            }
        }
        assert_eq!(detect_composite_grid(192, 64, &three), Some((3, 1)));
        let supported = composite_grid_error("", 3, 1, false);
        assert!(supported.contains("pass `panels:\"3x1\"`"), "{supported}");
        let supported_v = composite_grid_error("", 1, 3, false);
        assert!(
            supported_v.contains("pass `panels:\"1x3\"`"),
            "{supported_v}"
        );
        let mixed = composite_grid_error("", 2, 2, false);
        assert!(mixed.contains("`2x2` is unsupported"), "{mixed}");
        assert!(!mixed.contains("pass `panels:\"2x2\"`"), "{mixed}");
        let multi = composite_grid_error("card.png: ", 3, 1, true);
        assert!(multi.contains("use `panels:\"3x1\"`"), "{multi}");
        let multi_mixed = composite_grid_error("card.png: ", 2, 2, true);
        assert!(
            !multi_mixed.contains("use `panels:\"2x2\"`"),
            "{multi_mixed}"
        );
    }

    #[test]
    fn a_scene_with_partial_vertical_edges_is_not_a_contact_sheet() {
        // Architectural edges cover only half the frame height; a real tiled
        // contact sheet seam changes almost every row.
        let (w, h) = (192usize, 64usize);
        let mut scene = vec![128u8; w * 3 * h];
        for y in 0..h / 2 {
            for x in 64..128 {
                let i = (y * w + x) * 3;
                scene[i] = 20;
                scene[i + 1] = 20;
                scene[i + 2] = 20;
            }
        }
        assert_eq!(detect_composite_grid(w, h, &scene), None);
    }

    #[test]
    fn a_symmetric_scene_with_a_centered_dark_gap_is_not_a_contact_sheet() {
        let (w, h) = (128usize, 64usize);
        let mut scene = vec![0u8; w * 3 * h];
        for y in 0..h {
            for x in 0..w {
                let edge = x.min(w - 1 - x);
                let value = if (w / 2 - 1..=w / 2).contains(&x) {
                    0
                } else if edge % 8 < 4 {
                    30
                } else {
                    220
                };
                let i = (y * w + x) * 3;
                scene[i] = value;
                scene[i + 1] = value;
                scene[i + 2] = value;
            }
        }
        assert_eq!(detect_composite_grid(w, h, &scene), None);
    }

    #[test]
    fn a_dark_scene_with_a_small_detail_is_not_a_contact_sheet() {
        let (w, h) = (128usize, 64usize);
        let mut scene = vec![0u8; w * 3 * h];
        for y in 20..23 {
            for x in 20..23 {
                let i = (y * w + x) * 3;
                scene[i] = 255;
                scene[i + 1] = 255;
                scene[i + 2] = 255;
            }
        }
        assert_eq!(detect_composite_grid(w, h, &scene), None);
    }

    #[test]
    fn a_tiled_sheet_with_black_gutters_is_detected() {
        let (w, h) = (160usize, 96usize);
        let mut sheet = vec![0u8; w * 3 * h];
        let gutter = 8usize;
        let cell_w = (w - gutter * 3) / 2;
        let cell_h = (h - gutter * 3) / 2;
        let tones = [40u8, 120, 200, 250];
        for row in 0..2 {
            for col in 0..2 {
                let x0 = gutter + col * (cell_w + gutter);
                let y0 = gutter + row * (cell_h + gutter);
                let tone = tones[row * 2 + col];
                for y in y0..y0 + cell_h {
                    for x in x0..x0 + cell_w {
                        let i = (y * w + x) * 3;
                        sheet[i] = tone;
                        sheet[i + 1] = tone;
                        sheet[i + 2] = tone;
                    }
                }
            }
        }
        assert_eq!(detect_composite_grid(w, h, &sheet), Some((2, 2)));
    }

    fn synthetic_scene_cut(frames: usize, cut_at: usize) -> Vec<u8> {
        let mut rgb = vec![0u8; frames * TEMPORAL_FRAME_BYTES];
        for frame in 0..frames {
            let value = if frame < cut_at { 40u8 } else { 220u8 };
            let at = frame * TEMPORAL_FRAME_BYTES;
            rgb[at..at + TEMPORAL_FRAME_BYTES].fill(value);
        }
        rgb
    }

    fn synthetic_rgb(frames: usize, bump_transition: Option<usize>) -> Vec<u8> {
        let mut rgb = vec![0u8; frames * TEMPORAL_FRAME_BYTES];
        for frame in 0..frames {
            for y in 0..TEMPORAL_HEIGHT {
                for x in 0..TEMPORAL_WIDTH {
                    let mut value = (100 + frame * 4) as u8;
                    if let Some(transition) = bump_transition
                        && frame == transition + 1
                        && y >= TEMPORAL_HEIGHT * 3 / 4
                        && (TEMPORAL_WIDTH / 4..TEMPORAL_WIDTH / 2).contains(&x)
                    {
                        value = value.saturating_add(100);
                    }
                    let at = (frame * TEMPORAL_FRAME_BYTES) + (y * TEMPORAL_WIDTH + x) * 3;
                    rgb[at] = value;
                    rgb[at + 1] = value;
                    rgb[at + 2] = value;
                }
            }
        }
        rgb
    }

    #[test]
    fn temporal_scan_flags_a_localized_floor_region_and_its_transition() {
        let rgb = synthetic_rgb(8, Some(3));
        let scan = TemporalScan::from_rgb(&rgb).expect("scan");
        assert_eq!(scan.frames, 8);
        assert!(
            scan.unstable
                .iter()
                .any(|region| region.region == "bottom-center-left"),
            "{scan:?}"
        );
        assert!(scan.spike_transitions >= 1, "{scan:?}");
        assert!(
            scan.spikes
                .iter()
                .any(|spike| spike.region == "bottom-center-left" && spike.to == 5),
            "{scan:?}"
        );
        let telemetry = scan.telemetry();
        assert!(telemetry.contains("8 native frames"), "{telemetry}");
        assert!(telemetry.contains("bottom-center-left"), "{telemetry}");
        let prompt = build_video_prompt("Review the clip for glitches.", 2.0, Some(&scan));
        assert!(
            prompt.contains("Deterministic temporal evidence"),
            "{prompt}"
        );
        assert!(prompt.contains("bottom-center-left"), "{prompt}");
        assert!(prompt.contains("Critical review rule"), "{prompt}");
    }

    #[test]
    fn temporal_scan_reports_a_static_clip_without_spikes() {
        let rgb = synthetic_rgb(4, None);
        let scan = TemporalScan::from_rgb(&rgb).expect("scan");
        assert_eq!(scan.frames, 4);
        assert!(scan.unstable.is_empty(), "{scan:?}");
        assert_eq!(scan.spike_transitions, 0);
        assert!(scan.scene_changes.is_empty(), "{scan:?}");
        assert!(
            scan.telemetry().contains("No localized region spikes"),
            "{}",
            scan.telemetry()
        );
        assert!(
            scan.telemetry().contains("No abrupt scene change detected"),
            "{}",
            scan.telemetry()
        );
    }

    #[test]
    fn temporal_scan_reports_an_abrupt_scene_change_at_seconds() {
        let rgb = synthetic_scene_cut(6, 4);
        let scan = TemporalScan::from_rgb_with_fps(&rgb, 2.0).expect("scan");
        assert_eq!(scan.frames, 6);
        assert_eq!(scan.scene_changes.len(), 1, "{scan:?}");
        let change = &scan.scene_changes[0];
        assert_eq!((change.from, change.to), (4, 5));
        assert!((change.at_seconds - 2.0).abs() < 1e-9, "{change:?}");
        assert_eq!(change.changed_cells, 16);
        assert!(change.delta >= 150.0, "{change:?}");
        let telemetry = scan.telemetry();
        assert!(
            telemetry.contains("Abrupt scene change at 2.00s"),
            "{telemetry}"
        );
        assert_eq!(scan.json()["scene_changes"][0]["at_seconds"], 2.0);
        let prompt = build_video_prompt("Review the clip.", 3.0, Some(&scan));
        assert!(prompt.contains("abrupt scene change"), "{prompt}");
    }

    #[test]
    fn video_frame_rates_are_parsed_from_ffprobe() {
        assert_eq!(parse_fps("30/1"), Some(30.0));
        assert_eq!(parse_fps("30000/1001"), Some(30000.0 / 1001.0));
        assert_eq!(parse_fps("0/0"), None);
        assert_eq!(parse_fps("bad"), None);
    }

    #[test]
    fn a_glitch_review_asks_for_a_critical_verdict_and_flags_pattern_breaks() {
        let prompt = build_review_prompt("Review this frame for glitches.", None, None, None, None);
        assert!(prompt.contains("Critical review rule"), "{prompt}");
        assert!(prompt.contains("VERDICT:"), "{prompt}");
        assert!(prompt.contains("patterned surfaces"), "{prompt}");
        assert!(prompt.contains("hard-edged"), "{prompt}");
        assert!(
            prompt.contains("Do not use any other verdict wording"),
            "{prompt}"
        );
        let description =
            build_description_prompt("Review this frame for glitches.", None, None, None, None);
        assert!(description.contains("VISUAL LANGUAGE"), "{description}");
        assert!(description.contains("1990s"), "{description}");
        assert!(
            !description.contains("Critical review rule"),
            "{description}"
        );
        assert!(!description.contains("VERDICT:"), "{description}");
        let neutral = build_review_prompt("Describe this image.", None, None, None, None);
        assert!(!neutral.contains("Critical review rule"), "{neutral}");
    }

    #[test]
    fn scene_description_is_sketchable_and_boxes_are_labelled_pixels() {
        let prompt =
            build_description_prompt("Describe this image.", Some((1280, 720)), None, None, None);
        for needle in [
            "1. OVERALL",
            "2. OBJECTS",
            "3. VISUAL LANGUAGE / VIBE",
            "sketchable scene paragraph",
            "viewer's viewpoint and framing",
            "foreground, midground, background",
            "left/centre/right anchors",
            "where the light comes from",
            "every adjective must match something visible",
            "blind reader could sketch the layout",
            "keep pixel boxes out of this paragraph",
            "Visual clarity scene coherency: N%",
            "Use these exact pixel limits in every box",
            "Connect details into prose rather than a bare list",
            "concrete standout details instead of generic labels",
            "clearly visible object",
            "relative position",
            "x1=...",
            "never normalize to 0-1000",
            "Do not infer objects",
            "Always include this inventory",
        ] {
            assert!(prompt.contains(needle), "missing {needle}: {prompt}");
        }
        assert!(!prompt.contains("4. ODDITIES"), "{prompt}");
    }

    #[test]
    fn scene_contents_are_always_requested_alongside_vibe_and_glitches() {
        for (question, dimensions) in [
            ("What is the visual vibe?", Some((640, 360))),
            ("Review this frame for glitches.", None),
        ] {
            let description = build_description_prompt(question, dimensions, None, None, None);
            for section in ["1. OVERALL", "2. OBJECTS", "3. VISUAL LANGUAGE / VIBE"] {
                assert!(
                    description.contains(section),
                    "missing {section}: {description}"
                );
            }
            assert!(!description.contains("4. ODDITIES"), "{description}");
            assert!(
                description.contains("clearly visible object"),
                "{description}"
            );
            assert!(description.contains("relative position"), "{description}");
            assert!(
                description.contains("Do not infer objects"),
                "{description}"
            );
            assert!(
                description.contains("Always include this inventory"),
                "{description}"
            );
            let review = build_review_prompt(question, dimensions, None, None, None);
            assert!(review.contains("4. ODDITIES"), "{review}");
            assert!(!review.contains("1. OVERALL"), "{review}");
        }
        let video = build_video_prompt("What is the visual vibe?", 3.0, None);
        for section in [
            "1. OVERALL",
            "2. OBJECTS",
            "3. MOTION",
            "4. VISUAL LANGUAGE / VIBE",
            "5. ODDITIES",
        ] {
            assert!(video.contains(section), "missing {section}: {video}");
        }
        assert!(video.contains("sketchable scene paragraph"), "{video}");
        assert!(video.contains("clearly visible object"), "{video}");
        assert!(video.contains("Do not infer objects"), "{video}");
        assert!(video.contains("Always include this inventory"), "{video}");
    }

    #[test]
    fn a_requested_verdict_lexicon_and_source_abstention_are_kept_out_of_description() {
        let question = "Frame 0 of rebuilt X5 Q2 support-walk clip (observed start). Evaluate source fidelity/coherence and give one VERDICT line: CLEAN or DEFECTS PRESENT.";
        let description = build_description_prompt(question, Some((1280, 720)), None, None, None);
        assert!(!description.contains("VERDICT:"), "{description}");
        assert!(
            !description.contains("Critical review rule"),
            "{description}"
        );
        assert!(
            description.contains("sketchable scene paragraph"),
            "{description}"
        );

        let review = build_review_prompt(question, Some((1280, 720)), None, None, None);
        assert!(review.contains("Start with `ANSWER:`"), "{review}");
        assert!(review.contains("Unknown: <missing evidence>"), "{review}");
        assert!(
            review.contains("source fidelity: Unknown (no reference image supplied)"),
            "{review}"
        );
        assert!(review.contains("VERDICT: CLEAN"), "{review}");
        assert!(review.contains("VERDICT: DEFECTS PRESENT"), "{review}");
        assert!(
            review.contains("Do not use any other verdict wording"),
            "{review}"
        );
        assert!(
            !review.contains("VERDICT: critical defects present"),
            "{review}"
        );
        assert!(!review.contains("usable with defects"), "{review}");
    }

    #[test]
    fn jpeg_dimensions_are_read_from_sof() {
        let bytes = [
            0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x05, 0x00, 0x07, 0x03,
        ];
        assert_eq!(dimensions(&bytes), Some((7, 5)));
    }

    #[test]
    fn comparison_prompts_are_denied_for_images_and_videos() {
        for prompt in [
            "show them side by side",
            "side-by-side review",
            "Compare the source and render",
        ] {
            assert!(denies_comparison_prompt(prompt), "{prompt}");
        }
        for prompt in [
            "assess this image",
            "describe the scene",
            "inspect artifacts",
        ] {
            assert!(!denies_comparison_prompt(prompt), "{prompt}");
        }
    }
}
