//! Small core helpers shared by the CLI binary and the operation library.

use rheo_reason::json::Json;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The checkout root. The CLI lives in `crates/rheo-cli` and the shared
/// operation library in `crates/rheo-ops`; both sit two levels below root.
pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn render_audit(audit: &plugin_lp::prose::Audit, json: bool) -> (String, u8) {
    let exit = if audit.contradicts() {
        2
    } else if audit.clean() {
        0
    } else {
        1
    };
    if !json {
        return (audit.render(), exit);
    }
    use plugin_lp::prose::Finding;
    let claims: Vec<Json> = audit
        .claims
        .iter()
        .map(|claim| {
            Json::object(vec![
                ("section", Json::string(&claim.section)),
                ("sentence", Json::string(&claim.sentence)),
                ("unit", Json::string(&claim.unit)),
                ("value", Json::string(claim.value_text())),
                (
                    "role",
                    Json::string(match claim.role {
                        plugin_lp::prose::Role::Part => "part",
                        plugin_lp::prose::Role::Bound => "bound",
                    }),
                ),
            ])
        })
        .collect();
    let findings: Vec<Json> = audit
        .findings
        .iter()
        .map(|finding| match finding {
            Finding::DimensionError {
                section,
                sentence,
                left_unit,
                left_dimension,
                right_unit,
                right_dimension,
            } => Json::object(vec![
                ("kind", Json::string("dimension_error")),
                ("section", Json::string(section)),
                ("sentence", Json::string(sentence)),
                ("left_unit", Json::string(left_unit)),
                (
                    "left_dimension",
                    Json::string(format!("{left_dimension:?}")),
                ),
                ("right_unit", Json::string(right_unit)),
                (
                    "right_dimension",
                    Json::string(format!("{right_dimension:?}")),
                ),
            ]),
            Finding::Overrun(overrun) => Json::object(vec![
                ("kind", Json::string("overrun")),
                ("unit", Json::string(&overrun.unit)),
                ("total", Json::string(overrun.total_text())),
                ("limit", Json::string(overrun.limit_text())),
                (
                    "conflict",
                    Json::array(
                        overrun
                            .conflict(&audit.claims)
                            .into_iter()
                            .map(|claim| {
                                Json::object(vec![
                                    ("section", Json::string(&claim.section)),
                                    ("sentence", Json::string(&claim.sentence)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "cuts",
                    Json::array(
                        overrun
                            .cuts
                            .iter()
                            .map(|cut| {
                                Json::object(vec![
                                    ("section", Json::string(&cut.section)),
                                    ("sentence", Json::string(&cut.sentence)),
                                    ("remaining", Json::string(cut.remaining_text())),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]),
            Finding::Unattributed { unit, bounds } => Json::object(vec![
                ("kind", Json::string("unattributed")),
                ("unit", Json::string(unit)),
                (
                    "sections",
                    Json::array(
                        bounds
                            .iter()
                            .map(|index| Json::string(&audit.claims[*index].section))
                            .collect(),
                    ),
                ),
            ]),
        })
        .collect();
    let status = if audit.contradicts() {
        "inconsistent"
    } else if audit.clean() {
        "consistent"
    } else {
        "ambiguous"
    };
    let out = Json::object(vec![
        ("status", Json::string(status)),
        ("sections", Json::number(audit.sections as f64)),
        ("skipped", Json::number(audit.skipped as f64)),
        ("claims", Json::array(claims)),
        ("findings", Json::array(findings)),
    ])
    .render();
    (format!("{out}\n"), exit)
}

/// A question about contradictions with a real document is answered from the
/// numeric audit, and says so: non-numeric claims are out of scope.
pub(crate) fn numeric_questions(args: &[String]) -> Result<Option<ExitCode>, String> {
    let asks = args.iter().any(|arg| {
        let lower = arg.to_lowercase();
        !arg.starts_with('-') && (lower.contains("inconsisten") || lower.contains("contradict"))
    });
    if !asks {
        return Ok(None);
    }
    let Some(path) = args.iter().find(|arg| {
        !arg.starts_with('-') && std::path::Path::new(arg).is_file() && !arg.ends_with(".rhl")
    }) else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let audit = plugin_lp::prose::audit(&text);
    if audit.clean() {
        return Ok(None);
    }
    let json = args.iter().any(|arg| arg == "--json");
    let (out, exit) = render_audit(&audit, json);
    print!("{out}");
    if !json {
        println!("scope: numeric claims only; non-numeric contradictions are not checked");
    }
    Ok(Some(ExitCode::from(exit)))
}
