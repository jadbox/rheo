//! Style constraints on shared forms: deterministic poetry rendering,
//! code-style checks, non-copy similarity, and held-out admission evidence.

use crate::form_document::DocumentPlan;
use crate::form_spec::FormSpec;
use crate::template;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StyleCheck {
    pub ok: bool,
    pub violations: Vec<String>,
    pub metrics: BTreeMap<String, String>,
}

impl StyleCheck {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ok": self.ok,
            "violations": self.violations,
            "metrics": self.metrics,
        })
    }
}

fn style_usize(form: &FormSpec, key: &str) -> Result<Option<usize>, String> {
    match form.styles.get(key) {
        None => Ok(None),
        Some(value) => value
            .parse::<usize>()
            .map(Some)
            .map_err(|_| format!("style `{key}` is not a count: `{value}`")),
    }
}

fn poem_lines(plan: &DocumentPlan) -> Vec<crate::form_document::DocumentFinding> {
    let mut lines = Vec::new();
    for instance in &plan.instances {
        for slot in &plan.form.slots {
            if (slot.name == "line"
                || slot.name == "lines"
                || slot.kind == crate::form_spec::SlotKind::Paragraph)
                && let Some(findings) = instance.slots.get(&slot.name)
            {
                lines.extend(findings.iter().cloned());
            }
        }
    }
    if lines.is_empty() {
        for instance in &plan.instances {
            for findings in instance.slots.values() {
                lines.extend(findings.iter().cloned());
            }
        }
    }
    lines
}

fn last_word(line: &str) -> Option<String> {
    line.split(|ch: char| !ch.is_ascii_alphanumeric())
        .rfind(|word| !word.is_empty())
        .map(|word| word.to_ascii_lowercase())
}

fn check_rhyme(lines: &[String], scheme: &str) -> Result<(), String> {
    let pattern: Vec<char> = scheme.chars().filter(|ch| !ch.is_whitespace()).collect();
    if pattern.len() != lines.len() {
        return Err(format!(
            "style rhyme=`{scheme}` has {} marks but poem has {} lines",
            pattern.len(),
            lines.len()
        ));
    }
    let mut groups: BTreeMap<char, Vec<usize>> = BTreeMap::new();
    for (index, mark) in pattern.into_iter().enumerate() {
        groups.entry(mark).or_default().push(index);
    }
    for (mark, indices) in groups {
        if indices.len() < 2 {
            continue;
        }
        let first = last_word(&lines[indices[0]])
            .ok_or_else(|| format!("poem line {} has no word to rhyme", indices[0] + 1))?;
        for index in indices.iter().skip(1) {
            let word = last_word(&lines[*index])
                .ok_or_else(|| format!("poem line {} has no word to rhyme", index + 1))?;
            if word != first {
                return Err(format!(
                    "rhyme `{mark}`: line {} ends `{word}`, line {} ends `{first}`",
                    index + 1,
                    indices[0] + 1
                ));
            }
        }
    }
    Ok(())
}

/// Deterministically render a planned poem with the shared style atom
/// `doc_poem_line`, honoring form style constraints (`lines`, `stanza_lines`,
/// `rhyme`).
pub fn render_poem(plan: &DocumentPlan) -> Result<String, String> {
    let findings = poem_lines(plan);
    let lines: Vec<String> = findings
        .iter()
        .map(|finding| finding.text.clone())
        .collect();
    if lines.is_empty() {
        return Err("poem has no lines".to_string());
    }
    if let Some(expected) = style_usize(&plan.form, "lines")?
        && lines.len() != expected
    {
        return Err(format!(
            "style lines={expected}: poem rendered {} lines",
            lines.len()
        ));
    }
    if let Some(rhyme) = plan.form.styles.get("rhyme") {
        check_rhyme(&lines, rhyme)?;
    }
    let stanza_lines = style_usize(&plan.form, "stanza_lines")?.unwrap_or(lines.len());
    if stanza_lines == 0 {
        return Err("style stanza_lines must be positive".to_string());
    }
    let mut blocks = Vec::new();
    if let Some(title) = plan
        .instances
        .iter()
        .find_map(|instance| instance.slots.get("title"))
        .and_then(|findings| findings.first())
    {
        blocks.push(format!("## {}", title.text));
    }
    let mut out = String::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 && index % stanza_lines == 0 {
            out.push('\n');
        }
        let rendered =
            template::instantiate("doc_poem_line", &BTreeMap::from([("text", line.clone())]))?;
        out.push_str(&rendered);
    }
    let poem = out.trim_end_matches('\n').to_string();
    if blocks.is_empty() {
        Ok(format!("{poem}\n"))
    } else {
        Ok(format!("{}\n\n{poem}\n", blocks.join("\n\n")))
    }
}

/// Parse rendered poem lines and verify declared style constraints.
pub fn check_poem_style(text: &str, form: &FormSpec) -> StyleCheck {
    let mut check = StyleCheck::default();
    let lines: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("## "))
        .map(str::to_string)
        .collect();
    check
        .metrics
        .insert("lines".to_string(), lines.len().to_string());
    if let Some(expected) = style_usize(form, "lines").ok().flatten()
        && lines.len() != expected
    {
        check
            .violations
            .push(format!("style lines={expected}: found {}", lines.len()));
    }
    if let Some(rhyme) = form.styles.get("rhyme")
        && let Err(reason) = check_rhyme(&lines, rhyme)
    {
        check.violations.push(reason);
    }
    if let Some(stanza_lines) = style_usize(form, "stanza_lines").ok().flatten() {
        let stanzas = text
            .split("\n\n")
            .filter(|stanza| {
                stanza
                    .lines()
                    .any(|line| !line.trim().is_empty() && !line.trim_start().starts_with("## "))
            })
            .count();
        let expected_stanzas = lines.len().div_ceil(stanza_lines.max(1));
        check
            .metrics
            .insert("stanzas".to_string(), stanzas.to_string());
        if stanzas != expected_stanzas {
            check.violations.push(format!(
                "style stanza_lines={stanza_lines}: found {stanzas} stanzas, expected {expected_stanzas}"
            ));
        }
    }
    check.ok = check.violations.is_empty();
    check
}

/// Check a code body against a form's declared code-style constraints.
/// Supported keys: `naming_case=snake_case`, `line_width=N`, `top_doc=required`,
/// `test_layout=inline|external`.
pub fn check_code_style(source: &str, form: &FormSpec) -> StyleCheck {
    let mut check = StyleCheck::default();
    for (key, value) in &form.styles {
        match key.as_str() {
            "naming_case" if value == "snake_case" => {
                let mut functions = 0usize;
                for line in source.lines() {
                    let trimmed = line.trim_start();
                    let mut rest = trimmed;
                    while let Some(at) = rest.find("fn ") {
                        let after = &rest[at + 3..];
                        let name: String = after
                            .chars()
                            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                            .collect();
                        if name.is_empty() {
                            break;
                        }
                        functions += 1;
                        if name != name.to_ascii_lowercase()
                            || !name.chars().all(|ch| {
                                ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'
                            })
                        {
                            check
                                .violations
                                .push(format!("naming_case: `{name}` is not snake_case"));
                        }
                        rest = &after[name.len()..];
                    }
                }
                check
                    .metrics
                    .insert("functions".to_string(), functions.to_string());
            }
            "line_width" => match value.parse::<usize>() {
                Ok(width) => {
                    for (index, line) in source.lines().enumerate() {
                        let length = line.chars().count();
                        if length > width {
                            check.violations.push(format!(
                                "line_width={width}: line {} is {length} chars",
                                index + 1
                            ));
                        }
                    }
                }
                Err(_) => check
                    .violations
                    .push(format!("line_width `{value}` is not a number")),
            },
            "top_doc" if value == "required" => {
                let first = source.lines().find(|line| !line.trim().is_empty());
                if !first.is_some_and(|line| line.trim_start().starts_with("//!")) {
                    check
                        .violations
                        .push("top_doc=required: missing `//!` module doc".to_string());
                }
            }
            "test_layout" if value == "inline" => {
                if !source.contains("#[test]") {
                    check
                        .violations
                        .push("test_layout=inline: no inline #[test] found".to_string());
                }
            }
            "test_layout" if value == "external" => {
                if source.contains("#[cfg(test)]") {
                    check
                        .violations
                        .push("test_layout=external: inline test module found".to_string());
                }
            }
            other => check
                .violations
                .push(format!("unsupported code style constraint `{other}`")),
        }
    }
    check.ok = check.violations.is_empty();
    check
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SimilarityReport {
    pub window: usize,
    pub max_shared: usize,
    pub shared: BTreeSet<String>,
    pub ok: bool,
}

impl SimilarityReport {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "window": self.window,
            "max_shared": self.max_shared,
            "shared": self.shared,
            "ok": self.ok,
        })
    }
}

fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            current.push(ch.to_ascii_lowercase());
        } else if !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn windows(tokens: &[String], window: usize) -> BTreeSet<String> {
    if window == 0 || tokens.len() < window {
        return BTreeSet::new();
    }
    tokens
        .windows(window)
        .map(|slice| slice.join(" "))
        .collect()
}

/// Reject copied word windows above `max_shared` against training sources.
pub fn check_non_copy(
    candidate: &str,
    training_sources: &[String],
    window: usize,
    max_shared: usize,
) -> SimilarityReport {
    let candidate_windows = windows(&words(candidate), window);
    let mut training = BTreeSet::new();
    for source in training_sources {
        training.extend(windows(&words(source), window));
    }
    let shared: BTreeSet<String> = candidate_windows.intersection(&training).cloned().collect();
    SimilarityReport {
        window,
        max_shared,
        ok: shared.len() <= max_shared,
        shared,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldOutEvidence {
    pub held_out_cases: usize,
    pub passed: usize,
    pub grounding_ok: bool,
    pub editorial_ok: bool,
    pub copied_windows: usize,
    pub max_copied_windows: usize,
}

impl HeldOutEvidence {
    pub fn accepted(&self) -> bool {
        self.held_out_cases > 0
            && self.passed == self.held_out_cases
            && self.grounding_ok
            && self.editorial_ok
            && self.copied_windows <= self.max_copied_windows
    }
}

/// Combined style admission check for a code/style or document artifact.
pub fn evaluate_style_admission(
    artifact: &str,
    form: &FormSpec,
    training_sources: &[String],
    window: usize,
    evidence: &HeldOutEvidence,
) -> StyleCheck {
    let code_like = form.styles.contains_key("naming_case")
        || form.styles.contains_key("line_width")
        || form.styles.contains_key("top_doc");
    let mut check = if code_like {
        check_code_style(artifact, form)
    } else {
        check_poem_style(artifact, form)
    };
    let similarity = check_non_copy(
        artifact,
        training_sources,
        window,
        evidence.max_copied_windows,
    );
    if !similarity.ok {
        check.violations.push(format!(
            "non-copy gate: {} shared {window}-word windows exceed {}",
            similarity.shared.len(),
            evidence.max_copied_windows
        ));
    }
    if !evidence.accepted() {
        check.violations.push(format!(
            "held-out gate: {}/{} passed grounding={} editorial={} copied={}",
            evidence.passed,
            evidence.held_out_cases,
            evidence.grounding_ok,
            evidence.editorial_ok,
            evidence.copied_windows
        ));
    }
    check.metrics.insert(
        "copied_windows".to_string(),
        similarity.shared.len().to_string(),
    );
    check.ok = check.violations.is_empty();
    check
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_document::{DocumentFinding, parse_writing_goal, plan_document};
    use crate::form_guide::parse_guide;
    use crate::form_spec::FormCatalog;
    use crate::learned::LearnedContext;

    const GUIDE: &str = r#"# Writing Shapes
license: CC-BY-4.0

```rheo-form poem
slots: title: section optional, line: paragraph* required
grounding: line => finding
cardinality: line.lines = 4
style: lines=4; stanza_lines=2; rhyme=AABB
renderer: poem_stanza_atoms
```

```rheo-form rust_style
slots: function: paragraph* required
style: naming_case=snake_case; line_width=80; top_doc=required
renderer: rust_template_atoms
```
"#;

    fn catalog() -> FormCatalog {
        let pack = parse_guide(GUIDE, Some("guide.md")).expect("guide");
        let mut catalog = FormCatalog::from_context(&LearnedContext::default());
        catalog
            .add_guide(pack.id(), pack.digest, pack.forms)
            .expect("catalog");
        catalog
    }

    #[test]
    fn poem_form_renders_lines_with_rhyme_and_stanza_style() {
        let catalog = catalog();
        let goal = parse_writing_goal("generate a poem about light").expect("goal");
        assert_eq!(goal.shape.as_deref(), Some("poem"));
        let mut findings = vec![
            DocumentFinding::section("t", "light", "Light"),
            DocumentFinding::paragraph("l0", "light", "the morning brings bright light", "s:1"),
            DocumentFinding::paragraph("l1", "light", "the window holds the light", "s:2"),
            DocumentFinding::paragraph("l2", "light", "the evening falls to night", "s:3"),
            DocumentFinding::paragraph("l3", "light", "we wait beside the night", "s:4"),
        ];
        // Replace section kind: title slot is Section, make a Section title.
        findings[0] = DocumentFinding::section("t", "light", "Light");
        let plan = plan_document(&goal, &catalog, &findings).expect("poem plan");
        assert_eq!(
            plan.form.styles.get("rhyme").map(String::as_str),
            Some("AABB")
        );
        let text = render_poem(&plan).expect("poem render");
        assert!(text.contains("## Light"), "{text}");
        assert_eq!(text.matches("the morning").count(), 1);
        assert_eq!(text.matches("\n\n").count(), 2, "{text}");
        let check = check_poem_style(&text, &plan.form);
        assert!(check.ok, "{check:?}\n{text}");

        let bad = findings[1..].to_vec();
        let mut bad_findings = bad;
        bad_findings[1].text = "the window holds the day".to_string();
        let bad_plan = plan_document(&goal, &catalog, &bad_findings).expect("bad plan");
        assert!(render_poem(&bad_plan).is_err());
    }

    #[test]
    fn code_style_checks_naming_width_and_doc() {
        let catalog = catalog();
        let form = catalog.find("rust_style").expect("style form");
        let good = "//! Module doc.\nfn snake_case() -> i32 {\n    1\n}\n#[test]\nfn t() {}\n";
        let check = check_code_style(good, form);
        assert!(check.ok, "{check:?}");
        let bad = "fn BadName() {}\nthis line is intentionally made much longer than eighty characters to trip the line width constraint\n";
        let check = check_code_style(bad, form);
        assert!(!check.ok);
        assert!(
            check.violations.iter().any(|v| v.contains("BadName")),
            "{check:?}"
        );
        assert!(
            check.violations.iter().any(|v| v.contains("line_width")),
            "{check:?}"
        );
        assert!(
            check.violations.iter().any(|v| v.contains("top_doc")),
            "{check:?}"
        );
    }

    #[test]
    fn non_copy_and_held_out_gates_block_copied_or_untested_styles() {
        let training =
            vec!["the quick brown fox jumps over the lazy dog in the morning light".to_string()];
        let copied = "intro words the quick brown fox jumps over the lazy dog tail";
        let report = check_non_copy(copied, &training, 6, 0);
        assert!(!report.ok, "{report:?}");
        assert!(!report.shared.is_empty());
        let unique = "clifford algebras compose reflections into a single geometric product";
        assert!(check_non_copy(unique, &training, 6, 0).ok);

        let catalog = catalog();
        let form = catalog.find("rust_style").expect("style form");
        let evidence = HeldOutEvidence {
            held_out_cases: 2,
            passed: 2,
            grounding_ok: true,
            editorial_ok: true,
            copied_windows: 0,
            max_copied_windows: 0,
        };
        assert!(evidence.accepted());
        let good = "//! Module doc.\nfn snake_case() -> i32 {\n    1\n}\n";
        assert!(evaluate_style_admission(good, form, &training, 6, &evidence).ok);
        let copied_code = format!(
            "//! Module doc.\nfn snake_case() -> i32 {{\n    // {}\n    1\n}}\n",
            training[0]
        );
        let check = evaluate_style_admission(&copied_code, form, &training, 6, &evidence);
        assert!(!check.ok, "{check:?}");
        let failed_evidence = HeldOutEvidence {
            passed: 1,
            ..evidence
        };
        assert!(!failed_evidence.accepted());
        let check = evaluate_style_admission(good, form, &training, 6, &failed_evidence);
        assert!(!check.ok);
        assert!(
            check.violations.iter().any(|v| v.contains("held-out")),
            "{check:?}"
        );
    }
}
