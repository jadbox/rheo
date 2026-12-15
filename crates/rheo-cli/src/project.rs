//! Project profiles and the `report <dir>` inventory.
//!
//! `discover` answers "how do I build and test this tree"; `maybe_report` is
//! the project report. The crawl itself lives in `crate::crawl`. `condense`
//! stays a prose verb: on a directory it is ambiguous and refuses.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::crawl::{census, crawl, guide, is_entry_point, members};

pub(crate) struct ProjectProfile {
    pub name: &'static str,
    pub manifest: &'static str,
    pub repro: &'static str,
    pub check: Option<&'static str>,
    pub diagnostics: Option<&'static str>,
    pub test_script: bool,
}

pub(crate) const PROFILES: &[ProjectProfile] = &[
    ProjectProfile {
        name: "cargo",
        manifest: "Cargo.toml",
        repro: "cargo test",
        check: Some("cargo check"),
        diagnostics: Some("cargo check --message-format=json"),
        test_script: false,
    },
    ProjectProfile {
        name: "go",
        manifest: "go.mod",
        repro: "go test ./...",
        check: None,
        diagnostics: None,
        test_script: false,
    },
    ProjectProfile {
        name: "python",
        manifest: "pyproject.toml",
        repro: "pytest",
        check: None,
        diagnostics: None,
        test_script: false,
    },
    ProjectProfile {
        name: "node",
        manifest: "package.json",
        repro: "npm test",
        check: None,
        diagnostics: None,
        test_script: true,
    },
    ProjectProfile {
        name: "make",
        manifest: "Makefile",
        repro: "make test",
        check: None,
        diagnostics: None,
        test_script: false,
    },
];

pub(crate) fn discover(root: &Path) -> Option<&'static ProjectProfile> {
    PROFILES.iter().find(|profile| {
        let path = root.join(profile.manifest);
        if !path.is_file() {
            return false;
        }
        if profile.test_script {
            return fs::read_to_string(&path)
                .map(|text| text.contains("\"test\""))
                .unwrap_or(false);
        }
        true
    })
}

/// One cross-projection derivation: a conclusion and the two spans that
/// justify it. A row is admitted only with both citations; one side is a
/// named refusal, never a row. The kinds are the join shapes S5.2 already
/// computes, not a second checker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CrossDerivation {
    pub kind: &'static str,
    pub left: String,
    pub right: String,
    pub conclusion: String,
}

/// A refused derivation and why. A refusal is not a row and never a ratio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CrossRefusal {
    pub kind: &'static str,
    pub reason: &'static str,
}

impl CrossDerivation {
    /// The one two-citation guard every kind passes through. An empty left or
    /// right span is refused, so a fabricated one-sided finding cannot become
    /// a row.
    pub(crate) fn new(
        kind: &'static str,
        left: &str,
        right: &str,
        conclusion: String,
    ) -> Result<Self, CrossRefusal> {
        if left.trim().is_empty() || right.trim().is_empty() {
            return Err(CrossRefusal {
                kind,
                reason: "a derivation needs a left and a right citation",
            });
        }
        Ok(Self {
            kind,
            left: left.to_string(),
            right: right.to_string(),
            conclusion,
        })
    }
}

/// Project the already-computed cross-projection results into one ledger:
/// a contract proof is a positive `contract_pair`, a contract violation a
/// two-span `contract_finding`, an architecture contradiction, a missing
/// test, and a satisfied invariant's typed premise (`hypothesis`). No scan,
/// no new checker: the rows are the existing findings.
fn cross_derivations(
    contracts: &rheo_read::contracts::ContractReport,
    arch: &[crate::arch::ArchFinding],
    tests: &[crate::arch::TestFinding],
    hypotheses: &[crate::arch::ArchHypothesis],
) -> (Vec<CrossDerivation>, Vec<CrossRefusal>) {
    let mut rows = Vec::new();
    let mut refusals = Vec::new();
    let mut push = |kind: &'static str, left: &str, right: &str, conclusion: String| {
        match CrossDerivation::new(kind, left, right, conclusion) {
            Ok(row) => rows.push(row),
            Err(refusal) => refusals.push(refusal),
        }
    };
    for proof in &contracts.proofs {
        push(
            "contract_pair",
            &proof.doc,
            &proof.body,
            format!("{} meets its doc contract ({})", proof.name, proof.law),
        );
    }
    for finding in &contracts.findings {
        push(
            "contract_finding",
            &finding.doc,
            &finding.body,
            format!("the body is weaker than the doc ({})", finding.law),
        );
    }
    for finding in arch {
        push(
            "arch_contradiction",
            &finding.claim,
            &finding.manifest,
            format!(
                "{} -> {} contradicts the declared no-link",
                finding.from, finding.to
            ),
        );
    }
    for finding in tests {
        push(
            "missing_test",
            &finding.claim,
            &format!("{} ({})", finding.file, finding.name),
            format!("{} has no covering test", finding.name),
        );
    }
    for hypothesis in hypotheses {
        push(
            "hypothesis",
            &hypothesis.claim,
            &hypothesis.missing.join(", "),
            format!(
                "{} -> {} holds unless {}",
                hypothesis.from,
                hypothesis.to,
                hypothesis.missing.join(", ")
            ),
        );
    }
    (rows, refusals)
}

/// `report <dir>`: the project report, read-only, with the guide picked up
/// from the root `README.md` and the whitepaper in the root or `docs/`.
/// A bare `report` is `.`.
pub(crate) fn maybe_report(args: &[String]) -> Result<Option<ExitCode>, String> {
    // Read the prompt through the common parser, not `agent::prompt`: that
    // wrapper defers an unknown flag to the normal ask surface, which hid a
    // report behind a code-workspace refusal.
    let Some(common) = crate::route::parse_common(args)? else {
        return Ok(None);
    };
    let prompt = if common.prompts.is_empty() {
        common.prompt.clone()
    } else {
        common.prompts.join(" ")
    };
    if first_verb(&prompt) != Some("report") {
        return Ok(None);
    }
    if let Some(flag) = common.rest.first() {
        return Err(format!("unknown option `{flag}`"));
    }
    let dir = directory_in(&prompt).or_else(|| {
        prompt
            .trim()
            .eq_ignore_ascii_case("report")
            .then(|| PathBuf::from("."))
    });
    let Some(dir) = dir else {
        return Ok(None);
    };
    if args.iter().any(|arg| arg == "--json") {
        report_json(&dir)?;
    } else {
        report(&dir)?;
    }
    Ok(Some(ExitCode::SUCCESS))
}

/// `pack <dir> [<dir> ...]`: build one global law pack from named corpora
/// through `LawPack::merge`, write `law-pack.txt` in the working directory, and
/// print the per-law reach. Offline and read-only over the corpora (decision
/// 0205); the pack itself is the only artifact written.
pub(crate) fn maybe_pack(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(prompt) = crate::agent::prompt(args) else {
        return Ok(None);
    };
    if first_verb(&prompt) != Some("pack") {
        return Ok(None);
    }
    let rest = prompt.trim().trim_start_matches("pack").trim();
    if rest.is_empty() {
        return Err("usage: pack <dir> [<dir> ...]".to_string());
    }
    let dirs: Vec<PathBuf> = rest.split_whitespace().map(PathBuf::from).collect();
    // One reach table across every named corpus: a code dir is measured by the
    // contract checker, a prose dir by the span cut. A law no corpus exercises
    // stays absent, so it is zero and counted as unmeasured.
    let mut reach: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut wordnet: Option<rheo_read::wordnet::WordNet> = None;
    for dir in &dirs {
        if !dir.is_dir() {
            return Err(format!("{} is not a directory", dir.display()));
        }
        let code = dir.join("src").is_dir()
            || std::fs::read_dir(dir)
                .map(|entries| {
                    entries
                        .flatten()
                        .any(|entry| entry.path().extension().is_some_and(|ext| ext == "rs"))
                })
                .unwrap_or(false);
        if code {
            let pack = domain_pack()?;
            let session = rheo_host::session::ProjectSession::open(dir)?;
            let report = session.contract_report(pack.as_ref(), None)?;
            let unfolded = report
                .proofs
                .iter()
                .filter(|proof| proof.body.contains("(unfolded"))
                .count();
            let organ = report
                .proofs
                .iter()
                .filter(|proof| proof.law == "condition")
                .count();
            // The duplicate quotient is the **removable** bodies: a group of `k`
            // identical bodies is one operation with `k - 1` redundant spans,
            // not `k`. The census is the expensive half (it explains every body),
            // so it is opt-in: `RHEO_PACK_CENSUS=1` measures it, and without the
            // env var the law stays unmeasured rather than silently counted 0.
            if std::env::var_os("RHEO_PACK_CENSUS").is_some() {
                let duplicates: usize =
                    rheo_rust::census::duplicate_groups(&rheo_rust::census::bodies(dir))
                        .iter()
                        .map(|group| group.members.len().saturating_sub(1))
                        .sum();
                *reach.entry("duplicate-body").or_default() += duplicates;
            }
            *reach.entry("panic-fragment").or_default() += report.proofs.len() - organ;
            *reach.entry("condition-organ").or_default() += organ;
            *reach.entry("callee-unfolding").or_default() += unfolded;
            continue;
        }
        if wordnet.is_none() {
            let Some((wordnet_dir, _)) = crate::ask::find_lexicons() else {
                return Err("no WordNet found; set RHEO_LEXICONS".to_string());
            };
            wordnet = Some(
                rheo_read::wordnet::WordNet::load_cached(
                    &wordnet_dir,
                    Some(&rheo_read::wordnet::shared_cache_dir()),
                )
                .map_err(|error| format!("load WordNet: {error}"))?,
            );
        }
        let wordnet = wordnet.as_ref().expect("loaded");
        for entry in std::fs::read_dir(dir)
            .map_err(|error| error.to_string())?
            .flatten()
        {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "md") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let report = rheo_read::ops::compact_prose(
                &text,
                wordnet,
                None,
                rheo_read::ops::CompactOptions {
                    span_cut: true,
                    ..Default::default()
                },
            );
            let Ok(report) = report else {
                continue;
            };
            if let Some(cut) = &report.span_cut {
                for licence in &cut.licences {
                    *reach.entry(licence.law).or_default() += licence.dropped;
                }
            }
        }
    }
    let measured: Vec<(&str, usize)> = reach.into_iter().collect();
    let pack = rheo_reason::law_pack::LawPack::with_reach(&measured)?;
    std::fs::write("law-pack.txt", pack.render())
        .map_err(|error| format!("write law-pack.txt: {error}"))?;
    println!(
        "law pack: {} laws, digest {:016x}, corpora {}, unmeasured {} (cut laws), gates {} -> law-pack.txt",
        pack.laws.len(),
        pack.digest(),
        dirs.len(),
        pack.unmeasured(),
        pack.gates().count()
    );
    for law in &pack.laws {
        println!(
            "  {:<18} reach={:<6} unit={:<9} kind={}",
            law.name, law.reach, law.unit, law.kind
        );
    }
    Ok(Some(ExitCode::SUCCESS))
}

/// `condense <dir>` names two different operations: a prose condensation of a
/// document and a code compaction of a tree. Refuse with both remedies rather
/// than guess. A document target keeps the prose verb.
pub(crate) fn maybe_ambiguous_condense(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some((prompt, document)) = crate::agent::prompt_and_document(args) else {
        return Ok(None);
    };
    // A named document keeps the prose verb: only a directory is the
    // ambiguous object. `parse_request` strips the document from the prompt,
    // so a bare `condense` with a document is not a bare condense.
    if document.is_some() {
        return Ok(None);
    }
    if first_verb(&prompt) != Some("condense") {
        return Ok(None);
    }
    let bare = prompt.trim().eq_ignore_ascii_case("condense");
    let Some(dir) = directory_in(&prompt).or_else(|| bare.then(|| PathBuf::from("."))) else {
        return Ok(None);
    };
    let show = dir.display().to_string();
    let report = format!("rheo ask 'report {show}'");
    let optimize = format!("rheo ask 'optimize {show}'");
    if args.iter().any(|arg| arg == "--json") {
        let next =
            rheo_effect::Next::many(&[report.as_str(), optimize.as_str()]).expect("two remedies");
        let envelope = rheo_effect::Envelope::refused(
            Some(show.clone()),
            rheo_effect::Basis::None,
            "ambiguous_verb",
            "condense on a directory is ambiguous: a prose condensation or a code compaction",
            next,
        );
        crate::json_out::print_envelope(&envelope, &dir);
    } else {
        println!("refused: condense {show} is ambiguous.");
        println!("  prose compaction needs a document: rheo ask 'condense <document>'");
        println!("  project report:  {report}");
        println!("  code compaction: {optimize}");
    }
    Ok(Some(ExitCode::from(2)))
}

pub(crate) fn first_verb(prompt: &str) -> Option<&str> {
    prompt
        .split_whitespace()
        .next()
        .map(|word| word.trim_matches(|ch: char| !ch.is_ascii_alphabetic()))
}

/// A path token in the prompt that names an existing directory. `.`/`./` and a
/// token with a separator count; a bare word does not, so `condense the
/// document` is not a directory.
fn directory_in(prompt: &str) -> Option<PathBuf> {
    prompt.split_whitespace().find_map(|token| {
        let token = token.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';' | ':'));
        let path = Path::new(token);
        let pathish = token == "."
            || token.starts_with("./")
            || token.starts_with("../")
            || token.contains('/');
        (pathish && path.is_dir()).then(|| path.to_path_buf())
    })
}

/// The machine-readable core: the cross-projection ledger with UDR 0 and the
/// two-citation rows. This is a projection, not a new check.
pub(crate) fn cross_json(
    root: &Path,
    rows: &[CrossDerivation],
    refusals: &[CrossRefusal],
) -> serde_json::Value {
    serde_json::json!({
        "project": root.display().to_string(),
        "core": {
            "cross": {
                "count": rows.len(),
                "udr": 0,
                "refusals": refusals.iter().map(|refusal| serde_json::json!({
                    "kind": refusal.kind,
                    "reason": refusal.reason,
                })).collect::<Vec<_>>(),
                "rows": rows.iter().map(|row| serde_json::json!({
                    "kind": row.kind,
                    "left": row.left,
                    "right": row.right,
                    "conclusion": row.conclusion,
                })).collect::<Vec<_>>(),
            }
        }
    })
}

/// The domain pack the contract scan consults: `$RHEO_DOMAIN_PACK`, else
/// `./domain-pack.txt` when present. An empty env value disables it. A
/// malformed pack is a named refusal, never a silent fallback.
/// The guide texts (`README` + whitepaper) under `dir`, joined — the
/// intent-side docs a pack-bound claim can be proved from.
fn guide_text(dir: &Path) -> String {
    guide(dir)
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

fn domain_pack() -> Result<Option<rheo_reason::domain_pack::DomainPack>, String> {
    fn load(path: &str) -> Result<Option<rheo_reason::domain_pack::DomainPack>, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("domain pack {path}: {error}"))?;
        rheo_reason::domain_pack::DomainPack::parse(&text)
            .map(Some)
            .map_err(|error| format!("domain pack {path}: {error}"))
    }
    match std::env::var("RHEO_DOMAIN_PACK") {
        Ok(path) if path.is_empty() => Ok(None),
        Ok(path) => load(&path),
        Err(_) => match std::fs::read_to_string("domain-pack.txt") {
            Ok(_) => load("domain-pack.txt"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("domain pack domain-pack.txt: {error}")),
        },
    }
}

/// The machine-readable project core: the cross-projection ledger, computed
/// from the same checks, with no human preamble. This is the `report --json`
/// surface; the ledger is a report, not a cut.
/// One compacted prose document's cut row: the first cut's sentence and page,
/// the retained first page, the zero-diff render oracle, and the measured
/// characters of every cut. A document with no cut is absent; the render is
/// never rewritten.
struct ProseCutRow {
    document: String,
    removed: String,
    retained: String,
    oracle: String,
    chars: usize,
    cuts: usize,
}

fn prose_short(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > 80 {
        format!("{}…", flat.chars().take(79).collect::<String>())
    } else {
        flat
    }
}

/// The prose cut rows over the top-level `.md`/`.txt` documents of `dir`. The
/// report is read-only: the compacted render is the invariance witness, not a
/// written file. The first semantic cut is the row's removed sentence; the
/// total cut characters are the reduction.
fn prose_cut_rows(dir: &Path) -> Vec<ProseCutRow> {
    let mut docs: Vec<PathBuf> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_file()
                        && matches!(
                            path.extension().and_then(|extension| extension.to_str()),
                            Some("md" | "txt")
                        )
                })
                .collect()
        })
        .unwrap_or_default();
    docs.sort();
    if docs.is_empty() {
        return Vec::new();
    }
    let Some((wordnet_dir, _)) = crate::ask::find_lexicons() else {
        return Vec::new();
    };
    let Ok(wordnet) = rheo_read::wordnet::WordNet::load_cached(
        &wordnet_dir,
        Some(&rheo_read::wordnet::shared_cache_dir()),
    ) else {
        return Vec::new();
    };
    let workers = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(4)
        .min(docs.len().max(1));
    let chunk = docs.len().div_ceil(workers).max(1);
    let parts: Vec<Vec<ProseCutRow>> = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for group in docs.chunks(chunk) {
            let wordnet = &wordnet;
            handles.push(scope.spawn(move || {
                group
                    .iter()
                    .filter_map(|path| prose_cut_row(path, wordnet))
                    .collect()
            }));
        }
        handles
            .into_iter()
            .map(|handle| handle.join().expect("prose cut worker"))
            .collect()
    });
    let mut rows: Vec<ProseCutRow> = parts.into_iter().flatten().collect();
    rows.sort_by(|a, b| b.chars.cmp(&a.chars).then(a.document.cmp(&b.document)));
    rows
}

/// One top-level document's first cut row. The documents are independent;
/// the caller runs them in parallel and sorts the concatenation.
fn prose_cut_row(path: &Path, wordnet: &rheo_read::wordnet::WordNet) -> Option<ProseCutRow> {
    let text = fs::read_to_string(path).ok()?;
    let report = rheo_read::ops::compact_prose(
        &text,
        wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )
    .ok()?;
    if report.cuts.is_empty() {
        return None;
    }
    let cut = report
        .cuts
        .iter()
        .find(|cut| cut.first_page.is_some())
        .unwrap_or(&report.cuts[0]);
    let chars: usize = report
        .cuts
        .iter()
        .map(|cut| cut.sentence.chars().count())
        .sum();
    let retained = cut
        .first_page
        .map(|page| format!("p{page}"))
        .unwrap_or_else(|| "layout".to_string());
    let oracle = if report.invariance.sound {
        "zero-diff render (sound)".to_string()
    } else {
        format!(
            "zero-diff render (unsound: {})",
            report.refusal.as_deref().unwrap_or("ledger diff")
        )
    };
    Some(ProseCutRow {
        document: path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("document")
            .to_string(),
        removed: format!(
            "p{} [{}] \"{}\"",
            cut.page,
            cut.class.label(),
            prose_short(&cut.sentence)
        ),
        retained,
        oracle,
        chars,
        cuts: report.cuts.len(),
    })
}

/// The surface classes over the project: guide promises (`rheo <verb>` usage
/// lines) against the CLI `fn run` arms, plus Go key bindings against their
/// declarations. Each finding is a two-citation receipt; this is a report, not
/// a rewrite.
fn surface_receipts(dir: &Path) -> Vec<rheo_code::surface::SurfaceFinding> {
    use rheo_code::surface;
    let relative = |path: &Path| path.strip_prefix(dir).unwrap_or(path).display().to_string();
    let mut promises = Vec::new();
    for guide in guide(dir) {
        if let Ok(text) = fs::read_to_string(&guide) {
            promises.extend(surface::cli_promises(&relative(&guide), &text));
        }
    }
    let mut realizations = Vec::new();
    let mut findings = Vec::new();
    for path in crawl(dir) {
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("");
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let cite = relative(&path);
        if extension == "rs" && surface::is_cli_entry(&cite) && text.contains("fn run()") {
            realizations.extend(surface::cli_realizations(&cite, &text));
        }
        if extension == "rs" {
            findings.extend(surface::rust_verb_surface(&cite, &text));
        }
        if extension == "go" {
            let bindings = surface::go_bindings(&cite, &text);
            let declared: BTreeSet<String> = surface::go_flag_names(&text);
            findings.extend(surface::inert_findings(&bindings, &declared, &cite));
        }
    }
    findings.extend(surface::bind_findings(&promises, &realizations));
    findings
}

/// A proof the checker judged from the doc. An `echo` is a self-attested
/// label — the doc quotes the body — and must not inflate a "proven" count.
/// The refusal reasons, grouped: the denominator's failure partition.
fn refusal_causes(
    report: &rheo_read::contracts::ContractReport,
) -> std::collections::BTreeMap<String, usize> {
    let mut causes: std::collections::BTreeMap<String, usize> = Default::default();
    for refusal in &report.refusals {
        *causes.entry(refusal.reason.clone()).or_default() += 1;
    }
    causes
}

fn judged_proofs(report: &rheo_read::contracts::ContractReport) -> usize {
    report
        .proofs
        .iter()
        .filter(|proof| proof.law != "echo")
        .count()
}

fn report_json(dir: &Path) -> Result<(), String> {
    let root = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let pack = domain_pack()?;
    let guide_joined = guide_text(dir);
    let session = rheo_host::session::ProjectSession::open(dir)?;
    let contract_report = session.contract_report(pack.as_ref(), Some(&guide_joined))?;
    let arch = crate::arch::findings(dir);
    let tests = crate::arch::test_findings(dir);
    let hypotheses = crate::arch::hypotheses(dir);
    let (cross, refusals) = cross_derivations(&contract_report, &arch, &tests, &hypotheses);
    let facts = census(dir);
    let proposal = crate::proposal::proposals(&root, &facts, &contract_report, &arch, &tests);
    let (delete, update, generate) = proposal.counts();
    let mut json = cross_json(&root, &cross, &refusals);
    json["proposals"] = serde_json::json!({
        "delete": delete,
        "update": update,
        "generate": generate,
        "refused": proposal.refused,
    });
    let cuts = crate::proposal::cut_rows(&root, &facts);
    json["cuts"] = serde_json::json!({
        "rows": cuts.iter().map(|cut| serde_json::json!({
            "removed": cut.removed,
            "retained": cut.retained,
            "oracle": cut.oracle,
            "suite": cut.suite,
            "removed_lines": cut.lines,
            "removed_chars": cut.chars,
        })).collect::<Vec<_>>(),
        "removed_lines": cuts.iter().map(|cut| cut.lines).sum::<usize>(),
        "removed_chars": cuts.iter().map(|cut| cut.chars).sum::<usize>(),
    });
    let surface = surface_receipts(dir);
    json["surface_findings"] = serde_json::json!({
        "rows": surface.iter().map(|finding| serde_json::json!({
            "class": finding.class,
            "left": finding.left,
            "right": finding.right,
            "detail": finding.detail,
            "receipt": finding.receipt(),
        })).collect::<Vec<_>>(),
    });
    let prose = prose_cut_rows(dir);
    json["prose_cuts"] = serde_json::json!({
        "documents": prose.len(),
        "chars": prose.iter().map(|row| row.chars).sum::<usize>(),
        "rows": prose.iter().map(|row| serde_json::json!({
            "document": row.document,
            "removed": row.removed,
            "retained": row.retained,
            "oracle": row.oracle,
            "chars": row.chars,
            "cuts": row.cuts,
        })).collect::<Vec<_>>(),
    });
    let drift = rheo_host::docdrift::report(dir);
    let clarification_prompts = rheo_host::docdrift::clarification_prompts(&drift);
    let retained_answers = rheo_host::clarify::load_answers(&rheo_host::default_cache_dir());
    let mut clarifications_by_kind: std::collections::BTreeMap<&str, usize> =
        std::collections::BTreeMap::new();
    for prompt in &clarification_prompts {
        *clarifications_by_kind.entry(prompt.kind).or_default() += 1;
    }
    // Operation-in-context graph (P8.3): candidate operations collapsed by
    // canonical identity, edges cited, attestations as rows on nodes.
    let mut operation_graph = rheo_host::docdrift::operation_graph(&drift, dir, &retained_answers);
    // The holomovement join: each operation's own doc/body contract lands on
    // the same node as its callers, guards, refusals, and tests.
    operation_graph.join_contracts(&contract_report);
    // Exact caller edges from the language server when asked. The lexical scan
    // remains the labelled fallback: the two are never mixed.
    if std::env::var_os("RHEO_GRAPH_LSP").is_some()
        && let Some(exact) = rheo_host::docdrift::exact_callers(&mut operation_graph, dir)
    {
        json["denominators"]["cli_surface"]["operation_graph"]["exact_callers"] =
            serde_json::json!(exact);
    }
    // The CLI-surface ledger (P8.00): documented commands/flags against
    // implemented literals. Existence only — a resolved surface is not a
    // proof of matching behaviour, and a miss names which side may be stale.
    let cli_surface = rheo_host::surface::surface(dir);
    let route_surface = rheo_host::surface::routes(dir);
    let scoped_surface = rheo_host::surface::scoped_surface(dir);
    let capability_claims = rheo_host::surface::capability_claims(dir);
    json["denominators"] = serde_json::json!({
        "cli_surface": {
            "guides": cli_surface.guides,
            "flags_documented": cli_surface.flags_documented,
            "flags_implemented": cli_surface.flags_implemented,
            "flags_foreign": cli_surface.flags_foreign,
            "flags_hidden": cli_surface.flags_hidden,
            "flags_missing": cli_surface.flags_missing,
            "verbs_documented": cli_surface.verbs_documented,
            "verbs_implemented": cli_surface.verbs_implemented,
            "verbs_missing": cli_surface.verbs_missing,
            "missing_bps": cli_surface.missing_bps(),
            "http_surface": {
                "routes": route_surface.routes.len(),
                "witnessed": route_surface.witnessed,
                "coherent": route_surface.promised.len(),
                "mounts": route_surface.mounts.len(),
                "hidden": route_surface.hidden.len(),
                "missing": route_surface.missing.len(),
                "mount_rows": route_surface.mounts.iter().map(|promise| serde_json::json!({
                    "path": promise.path,
                    "cite": promise.cite,
                })).collect::<Vec<_>>(),
                "hidden_rows": route_surface.hidden.iter().map(|route| serde_json::json!({
                    "method": route.method,
                    "path": route.full_path(),
                    "cite": route.cite,
                    "refuse": route.refuse,
                })).collect::<Vec<_>>(),
                "missing_rows": route_surface.missing.iter().map(|promise| serde_json::json!({
                    "path": promise.path,
                    "cite": promise.cite,
                })).collect::<Vec<_>>(),
                "unwitnessed": route_surface.gaps.iter().map(|route| serde_json::json!({
                    "method": route.method,
                    "path": route.full_path(),
                    "cite": route.cite,
                })).collect::<Vec<_>>(),
            },
            "capability_claims": {
                "claims": capability_claims.len(),
                "supported": capability_claims.iter().filter(|claim| claim.supported()).count(),
                "partial": capability_claims.iter().filter(|claim| !claim.supported()).count(),
                "rows": capability_claims.iter().filter(|claim| claim.supported()).map(|claim| serde_json::json!({
                    "guide": claim.guide,
                    "crate": claim.crate_name,
                    "sentence": claim.sentence,
                    "surfaces": claim.surfaces.iter().map(|(span, _)| span).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            },
            "scoped": {
                "rows": scoped_surface.rows.len(),
                "ok": scoped_surface.count("ok"),
                "misplaced": scoped_surface.count("misplaced"),
                "missing": scoped_surface.count("missing"),
                "misses": scoped_surface.misses().iter().map(|row| serde_json::json!({
                    "flag": row.flag,
                    "binary": row.binary,
                    "status": row.status,
                })).collect::<Vec<_>>(),
            },
        },
        "contracts": {
            "proven": judged_proofs(&contract_report),
            "echo": contract_report.proofs.len() - judged_proofs(&contract_report),
            "total": contract_report.proofs.len(),
            "findings": contract_report.findings.len(),
            "refused": contract_report.refusals.len(),
            "refused_causes": refusal_causes(&contract_report),
            "disengaged": contract_report.disengaged.len(),
            "disengaged_causes": contract_report.disengaged_causes,
        },
        "doc_drift": {
            "proven": drift.proofs.len(),
            "findings": drift.findings.len(),
            "refused": drift.refusals.len(),
            "skipped": drift.skipped,
            "skipped_causes": drift.skipped_causes,
            "candidates": drift.candidate_docs().len(),
            "clarifications": {
                "prompts": clarification_prompts.len(),
                "by_kind": clarifications_by_kind,
                "retained": retained_answers.len(),
            },
            "operation_graph": {
                "operations": operation_graph.operations.len(),
                "fn_operations": operation_graph.fn_operations(),
                "module_operations": operation_graph.module_operations(),
                "with_callers": operation_graph.with_callers(),
                "with_callees": operation_graph.with_callees(),
                "with_guards": operation_graph.with_guards(),
                "with_refusals": operation_graph.with_refusals(),
                "with_tests": operation_graph.with_tests(),
                "complete_context": operation_graph.complete_context(),
                "with_contract": operation_graph.with_contract(),
                "proved_contract": operation_graph.proved_contract(),
                "judged_in_context": operation_graph.judged_in_context(),
                "complete_bps": operation_graph.complete_bps(),
                "complete_bps_fn": operation_graph.complete_bps_fn(),
                "motifs": operation_graph.motifs(),
                "motifs_fn": operation_graph.motifs_fn(),
                "attestation_rows": operation_graph.attestation_rows(),
                "attested_operations": operation_graph.attested_operations(),
            },
        },
    });
    crate::json_out::print_compact(json, &root)?;
    Ok(())
}

/// Attach the explicit contract surface to the operation graph: a proved
/// `contracts.tsv` row joins its operation, and a target with no doc-block
/// node becomes one so the exact-caller pass and the partition see it. A
/// violated or refused row is not a proof and attaches nothing.
fn attach_surface(
    graph: &mut rheo_host::docdrift::OperationGraph,
    dir: &Path,
    rows: &[rheo_read::contracts::SurfaceRow],
) {
    for row in rows {
        if row.verdict != rheo_read::contracts::SurfaceVerdict::Proved {
            continue;
        }
        let Some((relative, name)) = row.target.rsplit_once(':') else {
            continue;
        };
        let path = dir.join(relative);
        let mut matched = false;
        for node in &mut graph.operations {
            if node.name == name && node.file.ends_with(relative) && node.contract.is_none() {
                node.contract = Some(rheo_host::docdrift::OperationContract {
                    verdict: "proved",
                    doc: row.target.clone(),
                    body: node.id.clone(),
                    law: "surface".to_string(),
                });
                matched = true;
            }
        }
        if !matched {
            graph.operations.push(rheo_host::docdrift::OperationNode {
                id: format!("{}::{name}", path.display()),
                file: path.display().to_string(),
                name: name.to_string(),
                public: true,
                contract: Some(rheo_host::docdrift::OperationContract {
                    verdict: "proved",
                    doc: row.target.clone(),
                    body: format!("{}:1", path.display()),
                    law: "surface".to_string(),
                }),
                ..Default::default()
            });
        }
    }
}

/// The lexical plan line: public functions a test file or the file's own test
/// module names. The LSP law (`arch`) is the exact check; this is the cheap
/// inventory the report shows before a write.
fn test_surface(dir: &Path) -> (usize, usize) {
    let mut test_text = String::new();
    let mut sources: Vec<PathBuf> = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((current, depth)) = stack.pop() {
        if depth > 8 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if name.starts_with('.')
                    || (rheo_code::code_reader::skipped_dir(&name) && name != "tests")
                {
                    continue;
                }
                stack.push((path, depth + 1));
            } else if name.ends_with(".rs") {
                let in_tests = path
                    .components()
                    .any(|component| component.as_os_str() == "tests");
                if in_tests {
                    if let Ok(text) = fs::read_to_string(&path) {
                        test_text.push_str(&text);
                    }
                } else {
                    sources.push(path);
                }
            }
        }
    }
    let mut public = 0usize;
    let mut untested = 0usize;
    for path in sources {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let own_tests = &text[text.find("#[cfg(test)]").unwrap_or(text.len())..];
        for name in rheo_code::code_reader::function_names(
            rheo_code::code_reader::Language::Rust,
            &text,
        ) {
            let is_public = rheo_reason::adapter::function_slice(&text, &name)
                .and_then(|slice| text.find(slice))
                .map(|at| {
                    let line_start = text[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
                    let head = &text[line_start..at];
                    head.contains("pub ")
                })
                .unwrap_or(false);
            if !is_public {
                continue;
            }
            public += 1;
            let call = format!("{name}(");
            if !test_text.contains(&call) && !own_tests.contains(&call) {
                untested += 1;
            }
        }
    }
    (public, untested)
}

/// The smallest project report: the guide, the operation basis, and the
/// duplicate groups. It is a projection, not a rewrite.
fn report(dir: &Path) -> Result<(), String> {
    let __timing = std::time::Instant::now();
    let tick = |label: &str| {
        if std::env::var_os("RHEO_TIMING").is_some() {
            eprintln!("timing: {label} {:.1}s", __timing.elapsed().as_secs_f64());
        }
    };
    let root = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    println!("project: {}", root.display());
    let guides = guide(dir);
    tick("guide");
    if guides.is_empty() {
        println!("guide: none (no README.md or whitepaper.md)");
    } else {
        for path in &guides {
            let relative = path.strip_prefix(dir).unwrap_or(path);
            println!("guide: {}", relative.display());
        }
    }
    let plan = crawl(dir);
    let members = members(dir);
    let entries = plan.iter().filter(|path| is_entry_point(path)).count();
    println!(
        "crawl: {} members, {entries} entry points, {} files",
        members.len(),
        plan.len()
    );
    let mut adapters: std::collections::BTreeMap<&str, rheo_code::code_reader::Adapter> =
        std::collections::BTreeMap::new();
    for path in &plan {
        if let Some(adapter) = rheo_code::code_reader::adapter_for(path) {
            adapters.insert(adapter.name, adapter);
        }
    }
    if !adapters.is_empty() {
        println!(
            "adapters: {}",
            adapters
                .values()
                .map(|adapter| adapter.capabilities())
                .collect::<Vec<_>>()
                .join(" · ")
        );
    }
    let facts = census(dir);
    tick("census");
    let summary = rheo_rust::census::summarize(&facts);
    println!(
        "bodies: {} accepted, {} operations ({:.2}%), {} distinct, {} fusion sites",
        summary.accepted,
        summary.operation_count(),
        summary.coverage_bps() as f64 / 100.0,
        summary.distinct_keys(),
        summary.fusion_count(),
    );
    if !summary.non_operations.is_empty() {
        // A state run is not an operation; the shape breakdown says what the
        // bodies are instead of leaving a bare 0%.
        let shapes = summary
            .non_operations
            .iter()
            .take(8)
            .map(|(shape, count)| format!("{shape} {count}"))
            .collect::<Vec<_>>()
            .join(", ");
        println!("shapes: {shapes}");
    }
    // P6.3 denominators: one line per surface, up top, so calibration is
    // seen before detail. Computed once here; the sections below reuse.
    let pack = domain_pack()?;
    let guide_joined = guide_text(dir);
    let contract_report =
        rheo_host::session::ProjectSession::open(dir)
            .and_then(|session| session.contract_report(pack.as_ref(), Some(&guide_joined)))
            .unwrap_or_else(|_| {
                rheo_read::contracts::report_with_pack_and_guide(
                    dir,
                    pack.as_ref(),
                    Some(&guide_joined),
                )
            });
    let mut contract_program = rheo_reason::project_complex::ComplexProgram::new();
    for finding in &contract_report.findings {
        let doc_guard = finding
            .receipt
            .left
            .as_ref()
            .map(|citation| citation.quote.clone())
            .unwrap_or_default();
        let body_guard = finding
            .receipt
            .right
            .as_ref()
            .map(|citation| citation.quote.clone())
            .unwrap_or_default();
        contract_program.add_contract_pair(
            &finding.doc,
            &doc_guard,
            &finding.body,
            &body_guard,
            &finding.law,
        );
    }
    let pairs = contract_program.contract_pairs();
    tick("contracts");
    let (public_functions, untested_functions) = test_surface(dir);
    tick("tests");
    let drift = rheo_host::docdrift::report(dir);
    tick("drift");
    let any_denominators = !(contract_report.proofs.is_empty()
        && contract_report.findings.is_empty()
        && contract_report.refusals.is_empty()
        && drift.proofs.is_empty()
        && drift.findings.is_empty()
        && drift.refusals.is_empty()
        && drift.skipped == 0);
    let surface = rheo_host::surface::surface(dir);
    let route_surface = rheo_host::surface::routes(dir);
    let scoped_surface = rheo_host::surface::scoped_surface(dir);
    let capability_claims = rheo_host::surface::capability_claims(dir);
    tick("surface");
    let any_denominators = any_denominators
        || surface.total_documented() > 0
        || !route_surface.routes.is_empty()
        || public_functions > 0;
    if any_denominators {
        println!("denominators:");
        let judged = judged_proofs(&contract_report);
        println!(
            "  contracts judged {judged} \u{b7} echo {} \u{b7} pairs {} \u{b7} refused {}",
            contract_report.proofs.len() - judged,
            pairs.len(),
            contract_report.refusals.len()
        );
        if public_functions > 0 {
            println!(
                "  tests {public_functions} public \u{b7} {untested_functions} untested (lexical)"
            );
        }
        println!(
            "  doc drift proven {} \u{b7} findings {} \u{b7} refused {} \u{b7} skipped {}",
            drift.proofs.len(),
            drift.findings.len(),
            drift.refusals.len(),
            drift.skipped
        );
        let retained = rheo_host::clarify::load_answers(&rheo_host::default_cache_dir());
        let mut graph = rheo_host::docdrift::operation_graph(&drift, dir, &retained);
        graph.join_contracts(&contract_report);
        if std::env::var_os("RHEO_GRAPH_LSP").is_some() {
            // The explicit contract surface is a node source: an authored
            // proof attaches to its operation, and a target with no doc block
            // (invisible to the doc graph) becomes a first-class node so the
            // exact-caller pass and the partition see it.
            if dir.join("contracts.tsv").is_file() {
                let rows = rheo_read::contracts::check_surface(dir, &dir.join("contracts.tsv"));
                attach_surface(&mut graph, dir, &rows);
            }
            match rheo_host::docdrift::exact_callers(&mut graph, dir) {
                Some(exact) => println!("  exact callers {exact} operations (LSP references)"),
                None => println!("  exact callers unavailable (lexical fallback stands)"),
            }
        }
        if !graph.operations.is_empty() {
            println!(
                "  operation graph {} functions ({} fn, {} module) \u{b7} complete context {} ({:.2}% of fn) \u{b7} attested {} rows on {} functions",
                graph.operations.len(),
                graph.fn_operations(),
                graph.module_operations(),
                graph.complete_context(),
                graph.complete_bps_fn() as f64 / 100.0,
                graph.attestation_rows(),
                graph.attested_operations(),
            );
            println!(
                "  edges cited: callers {} \u{b7} callees {} \u{b7} guards {} \u{b7} refusals {} \u{b7} tests {}",
                graph.with_callers(),
                graph.with_callees(),
                graph.with_guards(),
                graph.with_refusals(),
                graph.with_tests(),
            );
            if std::env::var_os("RHEO_DEBUG_EDGES").is_some() {
                for node in &graph.operations {
                    if node.name != "is_state" {
                        continue;
                    }
                    println!(
                        "    edges {} callers={} tests={} edges_exact={}",
                        node.id,
                        node.callers.len(),
                        node.tests.len(),
                        node.edges_exact
                    );
                    for caller in &node.callers {
                        println!("      caller {} \u{b7} {}", caller.cite, caller.detail);
                    }
                    for test in &node.tests {
                        println!("      test {} \u{b7} {}", test.cite, test.detail);
                    }
                }
            }
            if std::env::var_os("RHEO_DEBUG_GRAPH").is_some() {
                for node in &graph.operations {
                    let Some(contract) = &node.contract else {
                        continue;
                    };
                    if contract.verdict != "proved"
                        || node.callers.is_empty()
                        || node.tests.is_empty()
                    {
                        continue;
                    }
                    println!(
                        "    judged {} \u{b7} doc {} \u{b7} body {} \u{b7} {} callers, {} tests",
                        node.id,
                        contract.doc,
                        contract.body,
                        node.callers.len(),
                        node.tests.len()
                    );
                    for caller in node.callers.iter().take(2) {
                        println!("      caller {} \u{b7} {}", caller.cite, caller.detail);
                    }
                    for test in node.tests.iter().take(2) {
                        println!("      test {} \u{b7} {}", test.cite, test.detail);
                    }
                }
            }
            println!(
                "  operation-in-context {} contract-engaged ({} proved) \u{b7} judged in context {} ({:.2}% of fn)",
                graph.with_contract(),
                graph.proved_contract(),
                graph.judged_in_context(),
                if graph.fn_operations() == 0 {
                    0.0
                } else {
                    graph.judged_in_context() as f64 * 100.0 / graph.fn_operations() as f64
                },
            );
            // The partition is the honest metric: every function row has a
            // status and a citation. `judged` is one class, not the target.
            let partition = rheo_host::telos::partition(&graph);
            let classes = [
                "judged",
                "independent",
                "echo",
                "contradicted",
                "oracle-refused",
                "refused",
                "silent",
            ];
            let counts = classes
                .iter()
                .map(|label| {
                    format!(
                        "{label} {}",
                        partition.counts.get(*label).copied().unwrap_or(0)
                    )
                })
                .collect::<Vec<_>>()
                .join(" · ");
            println!("  partition {counts} · {} rows", partition.total);
            // The membrane/environment coherence: what distinction the
            // returned value offers, and whether any exact caller observes it.
            let morphology = rheo_host::telos::morphology_census(&graph);
            println!(
                "  morphology observed {} · unobserved {} · collapsed {} · data {} · absent {} · unknown {}",
                morphology.get("observed").copied().unwrap_or(0),
                morphology.get("unobserved").copied().unwrap_or(0),
                morphology.get("collapsed").copied().unwrap_or(0),
                morphology.get("data").copied().unwrap_or(0),
                morphology.get("absent").copied().unwrap_or(0),
                morphology.get("unknown").copied().unwrap_or(0),
            );
            let morphology_findings = rheo_host::telos::morphology_findings(&graph);
            if !morphology_findings.is_empty() {
                println!(
                    "  morphology mismatch {} · a distinction computed and not read, or a branch collapsed",
                    morphology_findings.len()
                );
                for finding in morphology_findings.iter().take(8) {
                    println!(
                        "    mismatch {} · {} · returns `{}` · uses {}",
                        finding.membrane,
                        finding.kind,
                        finding.ret,
                        finding.uses.join(", ")
                    );
                }
            }
            // The first intention witness: how exact call sites consume a
            // returned value. The denominator is the exact caller count.
            let usage = rheo_host::docdrift::usage_census(&graph);
            let total_uses: usize = usage.values().sum();
            println!(
                "  intention usages {total_uses} · condition {} · value {} · discard {} · unwrap {} · other {}",
                usage.get("condition").copied().unwrap_or(0),
                usage.get("value").copied().unwrap_or(0),
                usage.get("discard").copied().unwrap_or(0),
                usage.get("unwrap").copied().unwrap_or(0),
                usage.get("other").copied().unwrap_or(0),
            );
            let review = rheo_host::docdrift::usage_review(&graph);
            if !review.is_empty() {
                println!(
                    "  intention review {} · a bool contract discarded at a call site",
                    review.len()
                );
            }
            let candidates = rheo_host::docdrift::predicate_candidates(&graph);
            if !candidates.is_empty() {
                println!(
                    "  predicate candidates {} · job label, condition-only exact uses, bool body (a Hypothesis)",
                    candidates.len()
                );
                for (id, uses, condition) in candidates.iter().take(5) {
                    let examples = rheo_host::docdrift::predicate_examples(&graph, id);
                    println!(
                        "    candidate {id} \u{b7} {uses} condition uses \u{b7} {} observed examples \u{b7} returns `true` when {condition}",
                        examples.len()
                    );
                }
            }
            // The completeness law: every function row is classified. A gap is
            // printed, never hidden.
            if partition.total != graph.fn_operations() {
                println!(
                    "  partition-gap {} rows vs {} functions",
                    partition.total,
                    graph.fn_operations()
                );
            }
            // The repair universe: a failing test is the external oracle, and
            // the contract is the edit guide. Both, or the site is not yet a
            // repair candidate.
            let tested = graph
                .operations
                .iter()
                .filter(|op| !op.name.is_empty() && !op.tests.is_empty())
                .count();
            let repairable = graph
                .operations
                .iter()
                .filter(|op| {
                    !op.name.is_empty() && !op.tests.is_empty() && op.contract.is_some()
                })
                .count();
            println!(
                "  repair universe {tested} tested · {repairable} tested with a contract (of {} fn)",
                graph.fn_operations()
            );
            if std::env::var_os("RHEO_PARTITION").is_some() {
                // P11.5: every row carries its status **and its role** — the
                // function's place in the whole, read from the same graph the
                // partition is built on. An oracle is not optimizable; an entry
                // point is not a candidate.
                let roles: std::collections::BTreeMap<String, String> = graph
                    .operations
                    .iter()
                    .filter(|op| !op.name.is_empty())
                    .map(|op| {
                        (
                            format!("{}::{}", op.file, op.name),
                            format!("{:?}", rheo_host::telos::role(op, &graph)).to_lowercase(),
                        )
                    })
                    .collect();
                for (status, row) in &partition.rows {
                    let role = roles.get(row).map(String::as_str).unwrap_or("unknown");
                    println!("      {status} {row} · role {role}");
                }
            }
            // A differential reference is refused by name with both sides: the
            // definition and the witness that compares it with production.
            for node in &graph.operations {
                let Some(receipt) = rheo_host::telos::differential_reference(node, &graph) else {
                    continue;
                };
                println!(
                    "  oracle-refused {}::{} · definition {} · witness {} · compared with {}",
                    node.file,
                    node.name,
                    node.contract
                        .as_ref()
                        .map(|contract| contract.body.as_str())
                        .unwrap_or(node.file.as_str()),
                    receipt.witness,
                    receipt.compared_with
                );
            }
            // Private differential references: the operation graph reads public
            // functions only, so the oracle lives in the file scan. Reported
            // beside the partition, never merged into its denominator.
            for path in rheo_read::contracts::rust_files(dir) {
                let Ok(source) = std::fs::read_to_string(&path) else {
                    continue;
                };
                for (name, reference) in rheo_host::telos::private_references(&source) {
                    println!(
                        "  oracle-refused(private) {}:{} {} · definition {}:{} · witness {}:{} · compared with {}",
                        path.display(),
                        reference.definition_line,
                        name,
                        path.display(),
                        reference.definition_line,
                        path.display(),
                        reference.witness_line,
                        reference.twin
                    );
                }
            }
            if std::env::var_os("RHEO_DEBUG_ECHO").is_some() {
                for echo in graph.echoes(20) {
                    println!("      echo {echo}");
                }
            }
            if std::env::var_os("RHEO_DEBUG_CONTEXT").is_some() {
                for node in graph.unjudged_proved(12) {
                    println!(
                        "      unjudged {} · callers {} · tests {} · exact {}",
                        node.0, node.1, node.2, node.3
                    );
                }
            }
            if !graph.unjudged_proved(usize::MAX).is_empty() {
                let unjudged = graph.unjudged_proved(usize::MAX);
                let no_test = unjudged.iter().filter(|row| row.1 > 0 && row.2 == 0).count();
                println!(
                    "  unjudged-proved {} ({} have exact callers and no naming test; the rest lack a caller)",
                    unjudged.len(),
                    no_test
                );
                for row in unjudged.iter().filter(|row| row.1 > 0 && row.2 == 0) {
                    println!("    unjudged-caller {}", row.0);
                }
            }
            if graph.configured_in_context() > 0 {
                let configurations = graph
                    .configurations()
                    .into_iter()
                    .map(|(configuration, count)| format!("{configuration} {count}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                println!(
                    "  configuration-judged {} (proved, with callers in a configuration this host does not build: {configurations})",
                    graph.configured_in_context()
                );
            }
        }
        if !route_surface.routes.is_empty() {
            println!(
                "  http surface {} routes \u{b7} {} coherent \u{b7} {} hidden \u{b7} {} mount \u{b7} {} missing \u{b7} {} test-witnessed",
                route_surface.routes.len(),
                route_surface.promised.len(),
                route_surface.hidden.len(),
                route_surface.mounts.len(),
                route_surface.missing.len(),
                route_surface.witnessed,
            );
            for (promise, route) in route_surface.promised.iter().take(6) {
                let promise_cite = std::path::Path::new(&promise.cite);
                let route_cite = std::path::Path::new(&route.cite);
                println!(
                    "    coherent route: {} {} ({} vs {})",
                    route.method,
                    route.full_path(),
                    promise_cite.display(),
                    route_cite.display()
                );
            }
            for promise in &route_surface.mounts {
                let cite = std::path::Path::new(&promise.cite);
                println!("    mount promise: {} ({})", promise.path, cite.display());
            }
            for route in route_surface.hidden.iter().take(12) {
                let cite = std::path::Path::new(&route.cite);
                println!(
                    "    hidden route: {} {} ({})",
                    route.method,
                    route.full_path(),
                    cite.display()
                );
            }
            if route_surface.hidden.len() > 12 {
                println!(
                    "    ... {} more hidden routes",
                    route_surface.hidden.len() - 12
                );
            }
            for promise in &route_surface.missing {
                let cite = std::path::Path::new(&promise.cite);
                println!("    missing route: {} ({})", promise.path, cite.display());
            }
        }
        if surface.total_documented() > 0 {
            println!(
                "  cli surface {} documented \u{b7} {} implemented \u{b7} {} missing \u{b7} {} foreign \u{b7} {} hidden ({:.2}%)",
                surface.total_documented(),
                surface.total_implemented(),
                surface.flags_missing.len() + surface.verbs_missing.len(),
                surface.flags_foreign.len(),
                surface.flags_hidden.len(),
                surface.missing_bps() as f64 / 100.0,
            );
            for flag in &surface.flags_missing {
                println!("    missing flag: {flag}");
            }
            for flag in &surface.flags_foreign {
                println!("    foreign flag: {flag} (an installer's flag, not this program's)");
            }
            for verb in &surface.verbs_missing {
                println!("    missing verb: {verb}");
            }
            let supported_capabilities: Vec<_> = capability_claims
                .iter()
                .filter(|claim| claim.supported())
                .collect();
            if !capability_claims.is_empty() {
                println!(
                    "  capability claims {} \u{b7} {} supported (every named surface resolves in its crate) \u{b7} {} partial",
                    capability_claims.len(),
                    supported_capabilities.len(),
                    capability_claims.len() - supported_capabilities.len(),
                );
                for claim in supported_capabilities.iter().take(5) {
                    let guide = std::path::Path::new(&claim.guide)
                        .strip_prefix(dir)
                        .unwrap_or(std::path::Path::new(&claim.guide));
                    println!(
                        "    supported: {} [{}] {}",
                        claim.crate_name,
                        guide.display(),
                        claim.sentence.chars().take(70).collect::<String>()
                    );
                }
            }
            if !scoped_surface.rows.is_empty() {
                println!(
                    "  cli surface scoped {} rows \u{b7} {} ok \u{b7} {} misplaced \u{b7} {} missing",
                    scoped_surface.rows.len(),
                    scoped_surface.count("ok"),
                    scoped_surface.count("misplaced"),
                    scoped_surface.count("missing"),
                );
                for row in scoped_surface.misses() {
                    println!(
                        "    {}: {} (attribution may be prose-scoped)",
                        row.flag, row.binary
                    );
                }
            }
        }
    }
    // The fusion sites the census projected: a body where the e-graph can
    // prove two (or more) scans are one traversal. A site is not an applied
    // rewrite; the covering test and the writer are separate gates.
    let fusions: Vec<&rheo_rust::census::BodyFact> =
        facts.iter().filter(|fact| fact.fusion.is_some()).collect();
    if !fusions.is_empty() {
        println!("fusion sites: {}", fusions.len());
        for fact in fusions.iter().take(10) {
            println!(
                "  {}:{} ({} pass)",
                fact.file.display(),
                fact.name,
                fact.fusion
                    .as_ref()
                    .map(|term| term.key())
                    .unwrap_or_default()
            );
        }
    }
    // The cascade sites: a finite boolean decision table whose optimized form
    // needs fewer checks than the source order. A site is a projection; the
    // writer and the covering test are separate gates.
    let cascades = rheo_rust::census::cascade_sites(&facts);
    if !cascades.is_empty() {
        println!("cascade sites: {}", cascades.len());
        for site in cascades.iter().take(10) {
            println!(
                "  {}:{} ({} -> {} checks, {} conditions)",
                site.file.display(),
                site.name,
                site.checks_before,
                site.checks_after,
                site.conditions
            );
        }
    }
    // S4.1: a doc/body contract pair is a finding with two citations. The
    // locator is in rheo-read; the law is the contract checker's. The pair
    // was proved in the one ComplexProgram above (the guards and the
    // contract oracle's weaker fact joined by a rule).
    let refusals = &contract_report.refusals;
    let proofs = &contract_report.proofs;
    if !pairs.is_empty() || !refusals.is_empty() || !proofs.is_empty() {
        let judged = judged_proofs(&contract_report);
        println!(
            "contracts: {judged} judged, {} echo, {} pairs, {} refusals",
            proofs.len() - judged,
            pairs.len(),
            refusals.len()
        );
        for (reason, count) in refusal_causes(&contract_report).iter().take(3) {
            println!("  refused {count}: {reason}");
        }
        for proof in proofs.iter().filter(|proof| proof.law != "echo").take(5) {
            println!(
                "  proven: {} {} vs {} ({})",
                proof.name, proof.doc, proof.body, proof.law
            );
        }
        for proof in proofs.iter().filter(|proof| proof.law == "echo").take(2) {
            println!(
                "  echo: {} {} vs {}",
                proof.name, proof.doc, proof.body
            );
        }
        for (doc, body, law) in pairs.iter().take(5) {
            println!("  {doc} vs {body} ({law})");
        }
        for refusal in refusals.iter().take(5) {
            println!(
                "  refused: {} vs {} ({})",
                refusal.doc, refusal.body, refusal.reason
            );
        }
    }
    // The explicit contract surface: an authored `contracts.tsv` at the
    // project root. Each row is an authored second witness checked against
    // the body; the function's docstring is never rewritten.
    let surface_path = dir.join("contracts.tsv");
    if surface_path.is_file() {
        let rows = rheo_read::contracts::check_surface(dir, &surface_path);
        let proved = rows
            .iter()
            .filter(|row| row.verdict == rheo_read::contracts::SurfaceVerdict::Proved)
            .count();
        println!(
            "  surface {} rows \u{b7} {proved} proved \u{b7} {} refused",
            rows.len(),
            rows.len() - proved
        );
        for row in rows.iter().filter(|row| row.verdict == rheo_read::contracts::SurfaceVerdict::Proved).take(5) {
            println!("    proved: {} \u{b7} {}", row.target, row.sentence);
        }
        for row in rows.iter().filter_map(|row| match &row.verdict {
            rheo_read::contracts::SurfaceVerdict::Refused(reason) => Some((&row.target, reason)),
            _ => None,
        }).take(5) {
            println!("    refused: {} \u{b7} {}", row.0, row.1);
        }
    }
    // Doc drift (P5.2b prose path): descriptor and file-top comments are
    // claims; the explained body must state the same laws.
    if !drift.proofs.is_empty() || !drift.findings.is_empty() || !drift.refusals.is_empty() {
        println!(
            "doc drift: {} proven, {} findings, {} refusals, {} skipped",
            drift.proofs.len(),
            drift.findings.len(),
            drift.refusals.len(),
            drift.skipped
        );
        for proof in drift.proofs.iter().take(5) {
            println!(
                "  proven: {} {} vs {} ({} laws)",
                proof.name, proof.doc, proof.body, proof.laws
            );
        }
        for finding in drift.findings.iter() {
            println!(
                "  drift: {} {} vs {} ({})",
                finding.name, finding.doc, finding.body, finding.derivation
            );
            if finding.name != "(file)"
                && let Some(file) = finding.body.rsplit_once(':').map(|(path, _)| path)
            {
                match rheo_host::docdrift::suggestion_for(std::path::Path::new(file), &finding.name)
                {
                    Some((rheo_host::docdrift::FixDirection::Comment, evidence)) => {
                        println!(
                            "  suggest: fix the comment ({evidence}) — fix drift comment {file}:{}",
                            finding.name
                        );
                    }
                    Some((rheo_host::docdrift::FixDirection::Code, evidence)) => {
                        println!(
                            "  suggest: fix the code ({evidence}) — fix drift code {file}:{}",
                            finding.name
                        );
                    }
                    None => {
                        println!(
                            "  fix: fix drift comment {file0}:{n} | fix drift code {file0}:{n}",
                            file0 = file,
                            n = finding.name
                        );
                    }
                }
            }
        }
        for refusal in drift.refusals.iter().take(5) {
            println!(
                "  drift refused: {} vs {} ({})",
                refusal.doc, refusal.body, refusal.reason
            );
        }
    }
    // The surface classes: contradicted, duplicate, and inert rows, each
    // with the promise and the realization/declaration as two citations.
    let surface = surface_receipts(dir);
    if surface.is_empty() {
        println!("surface findings: none");
    } else {
        println!("surface findings: {}", surface.len());
        for finding in &surface {
            println!("  {}", finding.receipt());
        }
    }
    // The exact quotient is every built body, typed by artifact, owner, and
    // return (rule 236); an operation-only key hid the non-operation groups
    // and printed none.
    let groups = rheo_rust::census::duplicate_groups(&facts);
    if groups.is_empty() {
        println!("duplicates: none");
    } else {
        let redundant: usize = groups.iter().map(|group| group.members.len() - 1).sum();
        println!("duplicates: {} groups, {redundant} redundant", groups.len());
        for group in groups.iter().take(20) {
            let shown = group
                .members
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let suffix = if group.members.len() > 3 {
                format!(" (+{} more)", group.members.len() - 3)
            } else {
                String::new()
            };
            println!(
                "  {} ret={} owner={}: {shown}{suffix}",
                group.artifact, group.ret, group.owner
            );
        }
    }
    // The cut ledger: one row per redundant duplicate body, naming the
    // removed span, the retained span, the oracle requirement, the suite, and
    // the measured reduction. A read-only ledger; the write still needs the
    // covering test.
    let cuts = crate::proposal::cut_rows(&root, &facts);
    if cuts.is_empty() {
        println!("cuts: none");
    } else {
        let lines: usize = cuts.iter().map(|cut| cut.lines).sum();
        let chars: usize = cuts.iter().map(|cut| cut.chars).sum();
        println!(
            "cuts: {} row{}, {lines} lines / {chars} chars removable",
            cuts.len(),
            if cuts.len() == 1 { "" } else { "s" }
        );
        for cut in cuts.iter().take(20) {
            println!(
                "  remove {} ({} lines) · retain {} · oracle: {} · suite: {}",
                cut.removed, cut.lines, cut.retained, cut.oracle, cut.suite
            );
        }
        if cuts.len() > 20 {
            println!("  (+{} more)", cuts.len() - 20);
        }
    }
    // The prose half of the same ledger: each compacted instance's first cut,
    // the retained first page, the zero-diff render oracle, and the measured
    // cut characters. The render is the invariance witness; nothing is written.
    let prose = prose_cut_rows(dir);
    if prose.is_empty() {
        println!("prose cuts: none");
    } else {
        let chars: usize = prose.iter().map(|row| row.chars).sum();
        println!(
            "prose cuts: {} document{}, {chars} chars removed",
            prose.len(),
            if prose.len() == 1 { "" } else { "s" }
        );
        for row in prose.iter().take(20) {
            println!(
                "  {}: remove {} · retain {} · oracle: {} · {} chars ({} cut{})",
                row.document,
                row.removed,
                row.retained,
                row.oracle,
                row.chars,
                row.cuts,
                if row.cuts == 1 { "" } else { "s" }
            );
        }
        if prose.len() > 20 {
            println!("  (+{} more)", prose.len() - 20);
        }
    }
    // The same built body on two or more different owners: the typed key
    // includes the owner, so it reports these as size-1 groups and hides a
    // real "one operation, many names". A trait impl is required scaffolding
    // and is already excluded.
    let cross = rheo_rust::census::cross_owner_groups(&facts);
    if cross.is_empty() {
        println!("cross-owner duplicates: none");
    } else {
        println!("cross-owner duplicates: {} groups", cross.len());
        for group in cross.iter().take(20) {
            println!(
                "  {} ret={} owners={}: {}",
                group.artifact,
                group.ret,
                group.owners.join(","),
                group.members.join(", ")
            );
        }
    }
    let workspace_dups = rheo_rust::census::workspace_duplicate_groups(&facts);
    if !workspace_dups.is_empty() {
        println!("workspace duplicates: {} groups", workspace_dups.len());
        for group in workspace_dups.iter().take(10) {
            println!(
                "  crates={} ret={}: {}",
                group.artifacts.join(","),
                group.ret,
                group.members.join(", ")
            );
        }
    }
    // The symbolic embedding: the law set this run was judged by, pinned by
    // digest. Read-only and offline-built; there is no runtime memory (0205).
    // Reach is the corpus's own measurement — a law the corpus never exercises
    // stays 0, which the line says rather than hides.
    let unfolded = contract_report
        .proofs
        .iter()
        .filter(|proof| proof.body.contains("(unfolded"))
        .count();
    let organ = contract_report
        .proofs
        .iter()
        .filter(|proof| proof.law == "condition")
        .count();
    let pack = rheo_reason::law_pack::LawPack::with_reach(&[
        ("panic-fragment", contract_report.proofs.len() - organ),
        ("condition-organ", organ),
        ("callee-unfolding", unfolded),
    ])
    .unwrap_or_else(|_| rheo_reason::law_pack::LawPack::builtin());
    println!(
        "law pack: {} laws, digest {:016x} (panic-fragment={}, callee-unfolding={unfolded}, unmeasured={}, gates={})",
        pack.laws.len(),
        pack.digest(),
        contract_report.proofs.len(),
        pack.unmeasured(),
        pack.gates().count()
    );
    let arch = crate::arch::findings(dir);
    // P7.4 self-fold queue: the ranked candidates for hyper-optimizing this
    // tree itself, from the instruments above — cross-crate duplicates and
    // sketch receipts that pass the delta gate. A candidate whose receipt
    // is not a candidate is not listed; ranking is by projected saving.
    let sketches = rheo_rust::census::sketch_scan(&facts);
    let candidates: Vec<(
        &rheo_rust::census::SketchCluster,
        &rheo_rust::census::ReductionReceipt,
    )> = sketches
        .iter()
        .filter_map(|cluster| {
            cluster
                .receipt
                .as_ref()
                .filter(|receipt| receipt.candidate)
                .map(|receipt| (cluster, receipt))
        })
        .collect();
    if !workspace_dups.is_empty() || !candidates.is_empty() {
        println!(
            "self-folds: {} cross-crate groups, {} sketch candidates",
            workspace_dups.len(),
            candidates.len()
        );
        for group in workspace_dups.iter().take(5) {
            let key: String = group.key.chars().take(60).collect();
            println!(
                "  duplicate {}: {} copies across {} — fold candidate if a shared home exists (accepted refusals: tasks.md P7.1)",
                key,
                group.members.len(),
                group.artifacts.join(",")
            );
        }
        for (cluster, receipt) in candidates.iter().take(5) {
            println!(
                "  sketch {}: ΔR_dist {} bps, ~{} lines saved, {} members — preview via optimize on a member file",
                cluster.sketch, receipt.delta_r_dist_bps, receipt.saved_lines, receipt.group
            );
        }
    }
    if arch.is_empty() {
        println!("architecture: none");
    } else {
        println!("architecture: {} contradiction(s)", arch.len());
        for finding in &arch {
            println!(
                "  {} vs {} ({} -> {})",
                finding.claim, finding.manifest, finding.from, finding.to
            );
        }
    }
    let tests = crate::arch::test_findings(dir);
    if tests.is_empty() {
        println!("tests: none missing");
    } else {
        println!("tests: {} missing", tests.len());
        for finding in tests.iter().take(20) {
            println!("  {} vs {} ({})", finding.claim, finding.file, finding.name);
        }
        if tests.len() > 20 {
            println!("  (+{} more)", tests.len() - 20);
        }
    }
    let hypotheses = crate::arch::hypotheses(dir);
    if !hypotheses.is_empty() {
        println!("architecture hypotheses: {}", hypotheses.len());
        for hypothesis in &hypotheses {
            println!(
                "  {} ({} -> {}) would be violated by {}",
                hypothesis.claim,
                hypothesis.from,
                hypothesis.to,
                hypothesis.missing.join(", ")
            );
        }
    }
    let proposal = crate::proposal::proposals(&root, &facts, &contract_report, &arch, &tests);
    let (delete, update, generate) = proposal.counts();
    println!("proposals: {delete} delete, {update} update, {generate} generate");
    for refusal in proposal.refused.iter().take(8) {
        println!("  refused: {refusal}");
    }
    if proposal.refused.len() > 8 {
        println!("  (+{} more refusals)", proposal.refused.len() - 8);
    }
    // S5.2 option A: one cross-projection derivation ledger. Each row joins
    // the prose/guide span to the manifest or body span the existing checks
    // already cite; a one-sided derivation is a named refusal, never a row.
    let (cross, cross_refused) = cross_derivations(&contract_report, &arch, &tests, &hypotheses);
    println!("cross-derivations: {}", cross.len());
    for row in &cross {
        println!(
            "  {}: {} -> {} — {}",
            row.kind, row.left, row.right, row.conclusion
        );
    }
    if !cross_refused.is_empty() {
        println!("cross-refusals: {}", cross_refused.len());
        for refusal in &cross_refused {
            println!("  {}: {}", refusal.kind, refusal.reason);
        }
    }
    // The semantic frontier: each guide-named operation is checked against
    // the matched body's `Body::key`/class. A matched operation is a checked
    // law; a matched non-operation is a two-citation finding (guide span +
    // body class); a name with no body is a missing law.
    let anchors = crate::crawl::guide_anchor_spans(&guides);
    let operations: Vec<&rheo_rust::census::BodyFact> =
        facts.iter().filter(|fact| fact.key.is_some()).collect();
    let mut checked: Vec<(
        &str,
        &std::path::PathBuf,
        usize,
        &rheo_rust::census::BodyFact,
    )> = Vec::new();
    let mut findings: Vec<(
        &str,
        &std::path::PathBuf,
        usize,
        &rheo_rust::census::BodyFact,
    )> = Vec::new();
    let mut missing: Vec<(&str, &std::path::PathBuf, usize)> = Vec::new();
    for (anchor, (path, line)) in anchors
        .iter()
        .filter(|(name, _)| crate::crawl::is_operation_anchor(name))
    {
        let matches: Vec<&rheo_rust::census::BodyFact> = facts
            .iter()
            .filter(|fact| fact.name == *anchor || fact.owner.as_deref() == Some(anchor.as_str()))
            .collect();
        if matches.is_empty() {
            missing.push((anchor.as_str(), path, *line));
        } else if let Some(fact) = matches.iter().find(|fact| fact.key.is_some()) {
            checked.push((anchor.as_str(), path, *line, fact));
        } else {
            findings.push((anchor.as_str(), path, *line, matches[0]));
        }
    }
    println!(
        "laws: {} guide anchors, {} checked operations, {} named-non-operations, {} declared-with-no-body",
        anchors.len(),
        checked.len(),
        findings.len(),
        missing.len()
    );
    for (anchor, path, line, fact) in checked.iter().take(3) {
        println!(
            "  checked: `{anchor}` [{}:{line}] -> {}:{}",
            path.display(),
            fact.file.display(),
            fact.name
        );
    }
    for (anchor, path, line, fact) in findings.iter().take(3) {
        println!(
            "  finding: `{anchor}` [{}:{line}] names {}:{} ({})",
            path.display(),
            fact.file.display(),
            fact.name,
            class_label(&fact.class)
        );
    }
    let mut classes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for (_, _, _, fact) in &findings {
        *classes.entry(class_name(&fact.class)).or_default() += 1;
    }
    let mut classes: Vec<(&str, usize)> = classes.into_iter().collect();
    classes.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    if !classes.is_empty() {
        println!(
            "  finding classes: {}",
            classes
                .iter()
                .map(|(name, count)| format!("{name} {count}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let mut derived = Vec::new();
    let mut admitted = 0usize;
    let mut glue = 0usize;
    let mut glue_clauses = 0usize;
    let mut gaps = 0usize;
    let mut quotes = 0usize;
    let mut noops = 0usize;
    let mut unreads = 0usize;
    let mut quote_examples: Vec<String> = Vec::new();
    let mut noop_examples: Vec<String> = Vec::new();
    let mut unread_reasons: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut contract_laws = 0usize;
    let mut contract_findings = 0usize;
    let mut body_laws = 0usize;
    let mut post_states = 0usize;
    let mut body_gaps = 0usize;
    let mut body_gap_reasons: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut contract_examples: Vec<String> = Vec::new();
    let mut post_state_examples: Vec<String> = Vec::new();
    let mut ledger: Vec<String> = Vec::new();
    let mut state_examples: Vec<String> = Vec::new();
    let mut gap_reasons: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for (anchor, path, line, fact) in &findings {
        match composition(fact) {
            Composition::Derived {
                clauses,
                operations,
                kinds,
            } if operations >= 2 => {
                derived.push((*anchor, *path, *line, *fact, clauses, operations, kinds));
            }
            Composition::Derived { .. } => admitted += 1,
            Composition::Glue { clauses, spec } => {
                glue += 1;
                glue_clauses += clauses;
                if state_examples.len() < 2 {
                    state_examples.push(format!(
                        "state `{anchor}`: {}",
                        spec.effects
                            .iter()
                            .take(3)
                            .map(|effect| format!(
                                "{} {} {}",
                                effect.kind, effect.subject, effect.relation
                            ))
                            .collect::<Vec<_>>()
                            .join("; ")
                    ));
                }
                let claim = claim_contract(fact, path, *line, &spec);
                let (status, detail) = match &claim {
                    Claim::Law { claim, .. } => ("claim law", format!(" — {claim}")),
                    Claim::Finding { claim, prose, body } => {
                        ("claim finding", format!(" — {claim} [{prose}] vs [{body}]"))
                    }
                    Claim::BodyLaw { guard } => ("body law", format!(" — guard {guard}")),
                    Claim::PostState { binds } => ("post-state", format!(" — binds {binds}")),
                    Claim::Gap(reason) => ("body gap", format!(" — {reason}")),
                };
                ledger.push(format!(
                    "`{anchor}` [{}:{line}] -> [{}:{}] {status}{detail}",
                    path.display(),
                    fact.file.display(),
                    fact.name
                ));
                match claim {
                    Claim::Law { claim, witness } => {
                        contract_laws += 1;
                        if contract_examples.len() < 3 {
                            contract_examples.push(format!("law `{anchor}` ({witness}): {claim}"));
                        }
                    }
                    Claim::Finding { claim, prose, body } => {
                        contract_findings += 1;
                        if contract_examples.len() < 3 {
                            contract_examples
                                .push(format!("finding `{anchor}`: {claim} [{prose}] vs [{body}]"));
                        }
                    }
                    Claim::BodyLaw { guard } => {
                        body_laws += 1;
                        if contract_examples.len() < 3 {
                            contract_examples.push(format!(
                                "body law `{anchor}`: {guard} [{}:{}]",
                                fact.file.display(),
                                fact.name
                            ));
                        }
                    }
                    Claim::PostState { binds } => {
                        post_states += 1;
                        if post_state_examples.len() < 3 {
                            post_state_examples.push(format!(
                                "post-state `{anchor}`: {binds} [{}:{}]",
                                fact.file.display(),
                                fact.name
                            ));
                        }
                    }
                    Claim::Gap(reason) => {
                        body_gaps += 1;
                        *body_gap_reasons.entry(reason).or_default() += 1;
                    }
                }
            }
            Composition::Quote => {
                quotes += 1;
                if quote_examples.len() < 3 {
                    quote_examples.push(format!(
                        "quote `{anchor}` [{}:{}] — the reader fell back; not an operation",
                        fact.file.display(),
                        fact.name
                    ));
                }
            }
            Composition::NoOp => {
                noops += 1;
                if noop_examples.len() < 3 {
                    noop_examples.push(format!(
                        "no-op `{anchor}` [{}:{}] — the body does nothing",
                        fact.file.display(),
                        fact.name
                    ));
                }
            }
            Composition::Unread(reason) => {
                unreads += 1;
                *unread_reasons.entry(reason).or_default() += 1;
            }
            Composition::Gap(reason) => {
                gaps += 1;
                *gap_reasons.entry(reason).or_default() += 1;
            }
        }
    }
    let clauses: usize = derived.iter().map(|(_, _, _, _, _, ops, _)| *ops).sum();
    println!(
        "  compositions: {} derived ({} operation clauses), {} single, {} glue ({} clauses), {} quote, {} no-op, {} unread, {} gap",
        derived.len(),
        clauses,
        admitted,
        glue,
        glue_clauses,
        quotes,
        noops,
        unreads,
        gaps
    );
    for example in quote_examples.iter().chain(noop_examples.iter()) {
        println!("    {example}");
    }
    if !unread_reasons.is_empty() {
        println!(
            "    unread reasons: {}",
            unread_reasons
                .iter()
                .map(|(reason, count)| format!("{reason} {count}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    println!(
        "  glue contracts: {contract_laws} claim laws, {contract_findings} claim findings, {body_laws} body laws, {post_states} post-state laws, {body_gaps} body gaps"
    );
    if !body_gap_reasons.is_empty() {
        println!(
            "    body gap reasons: {}",
            body_gap_reasons
                .iter()
                .map(|(reason, count)| format!("{reason} {count}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    for example in &contract_examples {
        println!("    {example}");
    }
    if !ledger.is_empty() {
        println!("  ledger (guide -> body):");
        for row in ledger.iter().take(12) {
            println!("    {row}");
        }
        if ledger.len() > 12 {
            println!("    (+{} more)", ledger.len() - 12);
        }
    }
    for example in &post_state_examples {
        println!("    {example}");
    }
    for example in &state_examples {
        println!("    {example}");
    }
    if !gap_reasons.is_empty() {
        println!(
            "    gap reasons: {}",
            gap_reasons
                .iter()
                .map(|(reason, count)| format!("{reason} {count}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    for (anchor, path, line, fact, clauses, operations, _) in derived.iter().take(3) {
        println!(
            "    derived: `{anchor}` [{}:{line}] -> {} ({} clauses, {} operations)",
            path.display(),
            fact.file.display(),
            clauses,
            operations
        );
    }
    // A composition claim: the guide paragraph around the anchor names every
    // operation class the body states. The body is the clause sequence; the
    // guide is the claim. Two citations when they agree, a named gap when the
    // guide does not name a class.
    let mut composition_laws = 0usize;
    // A gap names the missing class, or the reason the guide states nothing.
    let mut composition_gaps: Vec<(&str, Option<&'static str>)> = Vec::new();
    for (anchor, path, line, fact, _, _, kinds) in &derived {
        let mut stated = guide_operation_kinds(path, *line, anchor);
        for kind in guide_cataphoric_kinds(path, *line, anchor) {
            if !stated.contains(&kind) {
                stated.push(kind);
            }
        }
        for kind in guide_example_kinds(path, anchor) {
            if !stated.contains(&kind) {
                stated.push(kind);
            }
        }
        let missing = kinds.iter().find(|kind| !stated.contains(kind));
        if missing.is_none() {
            composition_laws += 1;
            println!(
                "    composition law: `{anchor}` [{}:{line}] names its {} operation classes ({})",
                path.display(),
                kinds.len(),
                kinds.join(", ")
            );
            continue;
        }
        // The code's own doc sentence is the second witness: a function whose
        // doc states the mechanism is checked against the body it describes.
        let doc = fs::read_to_string(&fact.file)
            .ok()
            .and_then(|source| doc_text(&source, anchor));
        let doc_kinds = doc.as_deref().map(statement_kinds).unwrap_or_default();
        if let Some(missing) = kinds.iter().find(|kind| !doc_kinds.contains(kind)) {
            composition_gaps.push((anchor, Some(missing)));
        } else {
            composition_laws += 1;
            println!(
                "    doc law: `{anchor}` [{}:{line}] -> {} states {} operation classes ({})",
                path.display(),
                fact.file.display(),
                kinds.len(),
                kinds.join(", ")
            );
        }
    }
    if !derived.is_empty() {
        println!(
            "composition claims: {composition_laws} laws, {} gaps (of {} derived)",
            composition_gaps.len(),
            derived.len()
        );
        for (anchor, missing) in composition_gaps.iter().take(3) {
            match missing {
                Some(kind) => println!("    gap: `{anchor}` does not state `{kind}`"),
                None => println!("    gap: `{anchor}` — the guide states no mechanism"),
            }
        }
    }
    if !missing.is_empty() {
        let shown: Vec<&str> = missing.iter().take(8).map(|(name, _, _)| *name).collect();
        println!("  declared-with-no-body: {}", shown.join(", "));
    }
    let mut undeclared: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for fact in &operations {
        let declared = anchors.contains_key(fact.name.as_str())
            || fact
                .owner
                .as_deref()
                .is_some_and(|owner| anchors.contains_key(owner));
        if !declared {
            *undeclared.entry(fact.name.as_str()).or_default() += 1;
        }
    }
    let mut frontier: Vec<(&str, usize)> = undeclared.into_iter().collect();
    frontier.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    println!(
        "  operation-with-no-declaration: {} names; top: {}",
        frontier.len(),
        frontier
            .iter()
            .take(8)
            .map(|(name, count)| format!("{name}({count})"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    tick("end");
    Ok(())
}

fn class_name(class: &rheo_rust::census::Class) -> &str {
    use rheo_rust::census::Class;
    match class {
        Class::Operation(_) => "operation",
        Class::NonOperation(reason) => reason,
        Class::Unbuilt(_) => "unbuilt",
        Class::Refused(_) => "refused",
    }
}

/// A guide-named non-operation read through its body's composed prose: a
/// `Derived` composition has at least one operation clause, an `Admitted` one
/// recovers a single operation the census classed otherwise, `Glue` is a
/// procedure with no operation clause, and `Gap` is unprojectable.
enum Composition {
    Derived {
        clauses: usize,
        operations: usize,
        /// The distinct operation classes the body states, in source order.
        kinds: Vec<&'static str>,
    },
    Glue {
        clauses: usize,
        spec: rheo_reason::spec::Spec,
    },
    /// The reader fell back to a quoted body: a named refusal, not an operation.
    Quote,
    /// The body has no effects: it does nothing, a no-op law.
    NoOp,
    /// The body could not be read (read/slice/explain/project): a named refusal.
    Unread(&'static str),
    Gap(String),
}

fn composition(fact: &rheo_rust::census::BodyFact) -> Composition {
    let Ok(source) = fs::read_to_string(&fact.file) else {
        return Composition::Unread("read");
    };
    let bare = fact.name.split('<').next().unwrap_or(&fact.name);
    let Some(slice) = rheo_reason::code_source::function_slice(&source, bare) else {
        return Composition::Unread("slice");
    };
    let Ok(prose) = rheo_rust::code_prose::explain_function(slice) else {
        return Composition::Unread("explain");
    };
    let Ok(spec) = rheo_reason::spec::project_prose("guide", &prose) else {
        return Composition::Unread("project");
    };
    let is_operation = is_operation_kind;
    let operations = spec
        .effects
        .iter()
        .filter(|effect| is_operation(effect.kind))
        .count();
    let mut kinds: Vec<&'static str> = Vec::new();
    for effect in &spec.effects {
        if is_operation(effect.kind) && !kinds.contains(&effect.kind) {
            kinds.push(effect.kind);
        }
    }
    if operations >= 1 {
        Composition::Derived {
            clauses: spec.effects.len(),
            operations,
            kinds,
        }
    } else if spec.effects.is_empty() {
        Composition::NoOp
    } else if spec.effects.iter().any(|effect| effect.kind == "quote") {
        Composition::Quote
    } else if spec.effects.len() <= 1 {
        Composition::Gap("a single non-quote effect".to_string())
    } else {
        Composition::Glue {
            clauses: spec.effects.len(),
            spec,
        }
    }
}

/// The engine's operation classes: a clause a composition is built from.
fn is_operation_kind(kind: &str) -> bool {
    matches!(
        kind,
        "reduce"
            | "first"
            | "first_index"
            | "map"
            | "map_ref"
            | "filter"
            | "compute"
            | "case"
            | "default"
            | "match_value"
            | "match_default"
            | "str_cond"
            | "action"
            | "append"
            | "insert_front"
            | "state"
            | "transform"
    )
}

/// The operation classes a text's sentences state, each read by
/// `project_prose`. A sentence that does not project states no mechanism.
fn statement_kinds(text: &str) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    for sentence in text.split(". ") {
        let sentence = sentence.trim().trim_end_matches('.');
        if sentence.is_empty() {
            continue;
        }
        let Ok(spec) = rheo_reason::spec::project_prose("claim", sentence) else {
            continue;
        };
        for effect in &spec.effects {
            if is_operation_kind(effect.kind) && !kinds.contains(&effect.kind) {
                kinds.push(effect.kind);
            }
        }
    }
    kinds
}

/// The guide's example sentence for `anchor`: a backticked sentence in the
/// guide that names the function. An ellipsis in an example stands for the
/// omitted arms of one shape, so it is removed before the sentence projects;
/// the sentence still states the shape. A code fence that does not project is
/// not a claim.
fn guide_example_kinds(path: &std::path::Path, anchor: &str) -> Vec<&'static str> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut kinds = Vec::new();
    for line in text.lines() {
        if !line.contains(anchor) || !line.contains('`') {
            continue;
        }
        let sentence = line.replace('`', "");
        let sentence = sentence
            .replace("…;", "")
            .replace("…,", "")
            .replace('…', "")
            .trim()
            .trim_matches(['(', ')', ' '])
            .to_string();
        // The example is a sentence *about* the anchor: it must open with the
        // name. A list that merely mentions it is not a claim.
        if sentence.split_whitespace().next() != Some(anchor) {
            continue;
        }
        let Ok(spec) = rheo_reason::spec::project_prose("example", &sentence) else {
            continue;
        };
        for effect in &spec.effects {
            if is_operation_kind(effect.kind) && !kinds.contains(&effect.kind) {
                kinds.push(effect.kind);
            }
        }
    }
    kinds
}

/// A cataphoric example: `<anchor>: ... ``<clause sequence>`` ...`. The anchor
/// must be the token immediately before the colon, so `... program: the value
/// parts ...` is not `assemble`'s example. The fenced clause sequence projects
/// through the same clause grammar the body uses.
fn cataphoric_kinds(paragraph: &str, anchor: &str) -> Vec<&'static str> {
    let mut kinds = Vec::new();
    let mut rest = paragraph;
    while let Some(at) = rest.find(anchor) {
        let after = &rest[at + anchor.len()..];
        let after = after.trim_start_matches('`').trim_start();
        if let Some(right) = after.strip_prefix(':')
            && let Some(open) = right.find("``")
        {
            let inside = &right[open + 2..];
            if let Some(close) = inside.find("``") {
                let clause = inside[..close].trim();
                if let Ok(spec) = rheo_reason::spec::project_prose("example", clause) {
                    for effect in &spec.effects {
                        if is_operation_kind(effect.kind) && !kinds.contains(&effect.kind) {
                            kinds.push(effect.kind);
                        }
                    }
                }
            }
        }
        rest = &rest[at + anchor.len()..];
    }
    kinds
}

fn guide_cataphoric_kinds(path: &std::path::Path, line: usize, anchor: &str) -> Vec<&'static str> {
    guide_paragraph(path, line)
        .map(|paragraph| cataphoric_kinds(&paragraph, anchor))
        .unwrap_or_default()
}

/// The operation classes the guide's own sentences state about `anchor`. The
/// claim is read by the same `project_prose` the body uses; a sentence that
/// does not project states no mechanism, so it names no class. No cue table.
fn guide_operation_kinds(path: &std::path::Path, line: usize, anchor: &str) -> Vec<&'static str> {
    let Some(paragraph) = guide_paragraph(path, line) else {
        return Vec::new();
    };
    let mut kinds = Vec::new();
    for sentence in paragraph.split(". ") {
        if !sentence.contains(anchor) {
            continue;
        }
        let sentence = sentence.trim().trim_end_matches('.');
        if sentence.is_empty() {
            continue;
        }
        let Ok(spec) = rheo_reason::spec::project_prose("guide", sentence) else {
            continue;
        };
        for effect in &spec.effects {
            if is_operation_kind(effect.kind) && !kinds.contains(&effect.kind) {
                kinds.push(effect.kind);
            }
        }
    }
    kinds
}

/// A glue procedure's body is a state `Spec`; the claim is the guide line at
/// the anchor, and the code's own doc summary is the second witness.
#[derive(Debug)]
enum Claim {
    Law {
        claim: String,
        witness: &'static str,
    },
    /// A claim and the body state differ: two citations, never one.
    Finding {
        claim: String,
        prose: String,
        body: String,
    },
    /// The doc/guide is silent; the body's own guard is the contract.
    BodyLaw {
        guard: String,
    },
    /// The body has no guard; its binds are the post-state contract.
    PostState {
        binds: String,
    },
    Gap(&'static str),
}

fn claim_contract(
    fact: &rheo_rust::census::BodyFact,
    guide_path: &std::path::Path,
    line: usize,
    body: &rheo_reason::spec::Spec,
) -> Claim {
    let body_guards = rheo_reason::spec::state_guards(body);
    let doc = fs::read_to_string(&fact.file)
        .ok()
        .and_then(|source| doc_text(&source, &fact.name));
    let guide = guide_paragraph(guide_path, line);
    for (text, witness) in [
        doc.map(|text| (text, "doc")),
        guide.map(|text| (text, "guide")),
    ]
    .into_iter()
    .flatten()
    {
        let Some((claim, spec)) = state_claim_in(&text) else {
            continue;
        };
        if rheo_reason::spec::state_guards(&spec).is_empty() {
            continue;
        }
        let matched = laws_match(&spec, body);
        let prose_citation = match witness {
            "guide" => format!("{}:{line}", guide_path.display()),
            _ => fact.file.display().to_string(),
        };
        return if matched {
            Claim::Law { claim, witness }
        } else {
            Claim::Finding {
                claim,
                prose: prose_citation,
                body: format!("{}:{}", fact.file.display(), fact.name),
            }
        };
    }
    if !body_guards.is_empty() {
        return Claim::BodyLaw {
            guard: body_guards.join(", "),
        };
    }
    let binds: Vec<String> = body
        .effects
        .iter()
        .filter(|effect| effect.kind == "bind")
        .map(|effect| format!("{} = {}", effect.subject, effect.relation))
        .collect();
    if !binds.is_empty() {
        return Claim::PostState {
            binds: binds.join(", "),
        };
    }
    Claim::Gap("no claim; body has no guard or bind")
}

/// A claim's laws are a subset of the body's laws: the guard and the returned
/// value must both be stated by the body, not the guard alone. The comparison
/// is the one engine law (`compare_laws`, the same judge doc-drift uses);
/// the `ComplexProgram` `supported` rule remains available for pack proofs
/// (`project_complex::supports`) with identical subset semantics over the
/// same `laws_from_spec` projection.
fn laws_match(prose: &rheo_reason::spec::Spec, body: &rheo_reason::spec::Spec) -> bool {
    matches!(
        rheo_reason::core_ir::compare_laws(
            &rheo_reason::core_ir::laws_from_spec(prose),
            &rheo_reason::core_ir::laws_from_spec(body),
            &|word: &str| {
                crate::code_prompts::claim_verbs().is_some_and(|forms| forms.contains(word))
            },
        ),
        rheo_reason::core_ir::ClaimComparison::Supported
    )
}

/// The first sentence of a doc/guide text that is a state claim.
fn state_claim_in(text: &str) -> Option<(String, rheo_reason::spec::Spec)> {
    for sentence in text.split_terminator(". ") {
        let sentence = sentence.trim().trim_end_matches('.').trim();
        if sentence.is_empty() {
            continue;
        }
        if let Some(spec) = rheo_reason::spec::project_state_claim("claim", sentence) {
            return Some((sentence.to_string(), spec));
        }
    }
    None
}

/// The guide claim is the **paragraph** around the anchor, not the line: a
/// line is often a table row, a heading, or a wrapped fragment. A table row,
/// a heading, and a fence are not prose claims and return `None`.
fn guide_paragraph(path: &std::path::Path, line: usize) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let target = lines.get(line.checked_sub(1)?)?.trim();
    if target.is_empty()
        || target.starts_with('#')
        || target.starts_with('|')
        || target.starts_with("```")
    {
        return None;
    }
    let mut start = line - 1;
    while start > 0 && !lines[start - 1].trim().is_empty() {
        start -= 1;
    }
    let mut end = line - 1;
    while end + 1 < lines.len() && !lines[end + 1].trim().is_empty() {
        end += 1;
    }
    let paragraph = lines[start..=end].join(" ");
    let paragraph = paragraph.trim();
    (!paragraph.is_empty()).then(|| paragraph.to_string())
}

/// All `///` doc lines above the function, joined; the state claim may be a
/// later sentence, so the whole doc is the claim text.
fn doc_text(source: &str, name: &str) -> Option<String> {
    let bare = name.split('<').next().unwrap_or(name);
    let lines: Vec<&str> = source.lines().collect();
    let at = lines.iter().position(|line| {
        let text = line.trim_start();
        let text = text
            .strip_prefix("pub(crate) ")
            .or_else(|| text.strip_prefix("pub "))
            .unwrap_or(text);
        text.starts_with(&format!("fn {bare}(")) || text.starts_with(&format!("fn {bare}<"))
    })?;
    let mut doc = Vec::new();
    for line in lines[..at].iter().rev() {
        let text = line.trim();
        if text.starts_with("#[") {
            continue;
        }
        if let Some(rest) = text.strip_prefix("///") {
            doc.push(rest.trim());
        } else {
            break;
        }
    }
    doc.reverse();
    (!doc.is_empty()).then(|| doc.join(" "))
}

fn class_label(class: &rheo_rust::census::Class) -> String {
    use rheo_rust::census::Class;
    match class {
        Class::Operation(name) => format!("operation {name}"),
        Class::NonOperation(reason) => format!("non-operation {reason}"),
        Class::Unbuilt(reason) => format!("unbuilt {reason}"),
        Class::Refused(reason) => format!("refused {reason}"),
    }
}

#[cfg(test)]
mod cataphoric_tests {
    use super::cataphoric_kinds;

    #[test]
    fn a_cataphoric_anchor_colon_projects_its_fenced_clause_sequence() {
        let paragraph = "A body the shape laws refuse falls to `reader_seq::explain_sequence`: one clause per top-level statement — ``binds `x` to `v`; then `s`; when `c`, then `return v`; for each `p` in `i`, appends `v` to `t`; returns `y` ``. The composer runs after the specific laws.";
        let kinds = cataphoric_kinds(paragraph, "reader_seq::explain_sequence");
        assert!(kinds.contains(&"state"), "{kinds:?}");
        // The colon follows `program`, not the anchor.
        let assemble = "Assembly is composition. `assemble::assemble` turns a plan into a program: the value parts come from the laws.";
        assert!(cataphoric_kinds(assemble, "assemble::assemble").is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::discover;
    use std::fs;
    use std::path::PathBuf;

    fn root(label: &str) -> PathBuf {
        let root = PathBuf::from("/tmp/opencode")
            .join("rheo-profile-tests")
            .join(format!("{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn manifests_select_one_profile() {
        let cargo = root("cargo");
        fs::write(cargo.join("Cargo.toml"), "[package]\n").expect("manifest");
        assert_eq!(discover(&cargo).map(|profile| profile.name), Some("cargo"));
        let _ = fs::remove_dir_all(&cargo);

        let go = root("go");
        fs::write(go.join("go.mod"), "module x\n").expect("manifest");
        assert_eq!(discover(&go).map(|profile| profile.name), Some("go"));
        let _ = fs::remove_dir_all(&go);

        let python = root("python");
        fs::write(python.join("pyproject.toml"), "[project]\n").expect("manifest");
        assert_eq!(
            discover(&python).map(|profile| profile.name),
            Some("python")
        );
        let _ = fs::remove_dir_all(&python);

        let make = root("make");
        fs::write(make.join("Makefile"), "test:\n").expect("manifest");
        assert_eq!(discover(&make).map(|profile| profile.name), Some("make"));
        let _ = fs::remove_dir_all(&make);
    }

    #[test]
    fn a_proved_surface_row_joins_or_creates_its_operation() {
        use super::attach_surface;
        use rheo_host::docdrift::{OperationGraph, OperationNode};
        use rheo_read::contracts::{SurfaceRow, SurfaceVerdict};

        let dir = root("surface");
        let file = dir.join("src/lib.rs").display().to_string();
        let mut graph = OperationGraph {
            operations: vec![OperationNode {
                id: "src/lib.rs::draw".to_string(),
                file: file.clone(),
                name: "draw".to_string(),
                ..Default::default()
            }],
        };
        let rows = vec![
            SurfaceRow {
                target: "src/lib.rs:draw".to_string(),
                sentence: "draw is fast".to_string(),
                verdict: SurfaceVerdict::Proved,
            },
            SurfaceRow {
                target: "src/lib.rs:paint".to_string(),
                sentence: "paint is fast".to_string(),
                verdict: SurfaceVerdict::Proved,
            },
            SurfaceRow {
                target: "src/lib.rs:erase".to_string(),
                sentence: "erase is fast".to_string(),
                verdict: SurfaceVerdict::Refused("no function".to_string()),
            },
        ];
        attach_surface(&mut graph, &dir, &rows);
        assert_eq!(
            graph.operations.len(),
            2,
            "draw joins, paint is created, erase is refused"
        );
        let draw = graph
            .operations
            .iter()
            .find(|node| node.name == "draw")
            .expect("draw");
        assert_eq!(
            draw.contract.as_ref().map(|contract| contract.law.as_str()),
            Some("surface")
        );
        let paint = graph
            .operations
            .iter()
            .find(|node| node.name == "paint")
            .expect("paint");
        assert!(paint.contract.is_some(), "a docless target is a node");
        assert!(
            !graph.operations.iter().any(|node| node.name == "erase"),
            "a refused row is not a proof"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_composition_claim_reads_an_abbreviated_example() {
        use super::guide_example_kinds;
        let dir = std::env::temp_dir().join(format!("rheo-example-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("guide.md");
        std::fs::write(
            &path,
            "(`kind_rank` returns `0` when `kind` is `\"definition\"`; …; otherwise `5`. )\n\ncovered functions are `kind_rank`, `kind_name`.\n",
        )
        .expect("write");
        let kinds = guide_example_kinds(&path, "kind_rank");
        assert!(kinds.contains(&"case"), "{kinds:?}");
        assert!(kinds.contains(&"default"), "{kinds:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_composition_claim_reads_the_guide_sentence() {
        use super::{guide_operation_kinds, is_operation_kind};
        assert!(is_operation_kind("reduce"));
        assert!(is_operation_kind("case"));
        assert!(!is_operation_kind("bind"));
        let dir = std::env::temp_dir().join(format!("rheo-claim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("guide.md");
        std::fs::write(
            &path,
            "Intro.\n\n`kind_rank` returns `0` when `kind` is `\"definition\"`; otherwise `5`.\n",
        )
        .expect("write");
        let kinds = guide_operation_kinds(&path, 3, "kind_rank");
        assert!(kinds.contains(&"case"), "{kinds:?}");
        assert!(kinds.contains(&"default"), "{kinds:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_claim_finding_cites_the_claim_and_the_body() {
        let dir = root("finding");
        let readme = dir.join("README.md");
        fs::write(&readme, "returns `0` when `x` is empty.\n").expect("readme");
        let source = dir.join("lib.rs");
        fs::write(&source, "pub fn f() {}\n").expect("source");
        let fact = rheo_rust::census::BodyFact {
            file: source.clone(),
            name: "f".to_string(),
            class: rheo_rust::census::Class::NonOperation("sequence"),
            key: None,
            ret: None,
            owner: None,
            trait_impl: false,
            touches_private: false,
            cascade: None,
            chars: 0,
            kinds: Vec::new(),
            core: None,
            site: None,
            guards: Default::default(),
            fusion: None,
            fusion_guards: Default::default(),
            source_lines: 0,
            callees: Vec::new(),
            effects: Default::default(),
        };
        let body = rheo_reason::spec::Spec {
            claim: String::new(),
            effects: vec![rheo_reason::spec::Effect {
                kind: "retif",
                subject: "x.is_empty()".to_string(),
                relation: "then".to_string(),
                object: "None".to_string(),
                declaration: String::new(),
                form: String::new(),
                binders: String::new(),
                span: rheo_reason::spec::Span {
                    source: "lib.rs".to_string(),
                    line: 1,
                },
            }],
        };
        let claim = super::claim_contract(&fact, &readme, 1, &body);
        let super::Claim::Finding {
            prose, body: cited, ..
        } = claim
        else {
            panic!("a mismatched return must be a finding: {claim:?}");
        };
        assert!(prose.ends_with("README.md:1"), "{prose}");
        assert!(cited.ends_with("lib.rs:f"), "{cited}");

        // The same value is the law: the guard and the return agree.
        fs::write(&readme, "returns `None` when `x` is empty.\n").expect("readme");
        let claim = super::claim_contract(&fact, &readme, 1, &body);
        assert!(
            matches!(claim, super::Claim::Law { .. }),
            "a matching claim must be a law: {claim:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_claim_must_match_the_guard_and_the_return() {
        let prose =
            rheo_reason::spec::project_state_claim("claim", "returns `None` when `x` is empty")
                .expect("prose");
        let same =
            rheo_reason::spec::project_state_claim("body", "returns `None` when `x` is empty")
                .expect("body");
        assert!(super::laws_match(&prose, &same));
        let wrong_value =
            rheo_reason::spec::project_state_claim("body", "returns `0` when `x` is empty")
                .expect("body");
        assert!(!super::laws_match(&prose, &wrong_value));
        let wrong_guard =
            rheo_reason::spec::project_state_claim("body", "returns `None` when `x` is full")
                .expect("body");
        assert!(!super::laws_match(&prose, &wrong_guard));
    }

    #[test]
    fn a_directory_token_is_recognized() {
        assert_eq!(
            super::directory_in("condense ./"),
            Some(PathBuf::from("./"))
        );
        assert_eq!(super::directory_in("condense ."), Some(PathBuf::from(".")));
        assert!(super::directory_in("condense ./src").is_some());
        assert_eq!(super::directory_in("condense the document"), None);
    }

    #[test]
    fn the_guide_is_auto_discovered() {
        let dir = root("guide");
        fs::write(dir.join("README.md"), "# x\n").expect("readme");
        fs::create_dir_all(dir.join("docs")).expect("docs");
        fs::write(dir.join("docs/whitepaper.md"), "# y\n").expect("whitepaper");
        let found: Vec<String> = super::guide(&dir)
            .iter()
            .map(|path| {
                path.strip_prefix(&dir)
                    .expect("relative")
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(found, vec!["README.md", "docs/whitepaper.md"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The crawl is the human order: the guide, then the member's entry
    /// points, then the rest of `src`.
    #[test]
    fn a_workspace_crawl_starts_with_the_guide_and_entry_points() {
        let root = root("crawl");
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .expect("manifest");
        fs::write(root.join("README.md"), "# x\n").expect("readme");
        fs::create_dir_all(root.join("docs")).expect("docs");
        fs::write(root.join("docs/whitepaper.md"), "# y\n").expect("whitepaper");
        fs::create_dir_all(root.join("crates/a/src")).expect("src");
        fs::write(root.join("crates/a/Cargo.toml"), "[package]\nname=\"a\"\n").expect("member");
        fs::write(root.join("crates/a/src/lib.rs"), "pub fn a() {}\n").expect("lib");
        fs::write(root.join("crates/a/src/main.rs"), "fn main() {}\n").expect("main");
        fs::write(root.join("crates/a/src/deep.rs"), "pub fn d() {}\n").expect("deep");
        let plan: Vec<String> = super::crawl(&root)
            .iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .expect("relative")
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(plan[0], "README.md");
        assert_eq!(plan[1], "docs/whitepaper.md");
        assert_eq!(plan[2], "crates/a/src/main.rs");
        assert_eq!(plan[3], "crates/a/src/lib.rs");
        assert!(
            plan.contains(&"crates/a/src/deep.rs".to_string()),
            "{plan:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_crawl_skips_vendored_and_generated_code() {
        let root = root("crawl-skip");
        fs::write(root.join("Cargo.toml"), "[package]\nname=\"a\"\n").expect("manifest");
        fs::create_dir_all(root.join("src")).expect("src");
        fs::write(root.join("src/lib.rs"), "pub fn a() {}\n").expect("lib");
        fs::create_dir_all(root.join("node_modules/pkg")).expect("node_modules");
        fs::write(root.join("node_modules/pkg/index.js"), "const x = 1;\n").expect("dep");
        fs::create_dir_all(root.join("vendor")).expect("vendor");
        fs::write(root.join("vendor/v.rs"), "pub fn v() {}\n").expect("vendored");
        let plan = super::crawl(&root);
        assert!(
            plan.iter().any(|path| path.ends_with("src/lib.rs")),
            "{plan:?}"
        );
        assert!(
            !plan
                .iter()
                .any(|path| path.to_string_lossy().contains("node_modules")),
            "{plan:?}"
        );
        assert!(
            !plan
                .iter()
                .any(|path| path.to_string_lossy().contains("vendor")),
            "{plan:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_code_root_finds_the_guide_above_it() {
        let root = root("guide-up");
        fs::write(root.join("Cargo.toml"), "[workspace]\n").expect("manifest");
        fs::write(root.join("README.md"), "# x\n").expect("readme");
        fs::create_dir_all(root.join("docs")).expect("docs");
        fs::write(root.join("docs/whitepaper.md"), "# y\n").expect("whitepaper");
        fs::create_dir_all(root.join("crates/a")).expect("code root");
        let found: Vec<String> = super::guide(&root.join("crates/a"))
            .iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .expect("relative")
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(found, vec!["README.md", "docs/whitepaper.md"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn node_needs_a_test_script() {
        let node = root("node");
        fs::write(node.join("package.json"), "{\"scripts\":{}}").expect("manifest");
        assert!(discover(&node).is_none());
        fs::write(node.join("package.json"), "{\"scripts\":{\"test\":\"x\"}}").expect("manifest");
        assert_eq!(discover(&node).map(|profile| profile.name), Some("node"));
        let _ = fs::remove_dir_all(&node);
    }

    #[test]
    fn a_derivation_without_a_right_citation_is_refused() {
        use super::CrossDerivation;
        let refusal = CrossDerivation::new(
            "missing_test",
            "docs/whitepaper.md:12",
            "",
            "orphan has no covering test".to_string(),
        )
        .expect_err("a one-sided derivation must refuse");
        assert_eq!(refusal.kind, "missing_test");
        assert!(refusal.reason.contains("right"), "{refusal:?}");

        // The same finding with both spans is the row.
        let row = CrossDerivation::new(
            "missing_test",
            "docs/whitepaper.md:12",
            "src/lib.rs:3 (orphan)",
            "orphan has no covering test".to_string(),
        )
        .expect("both citations admit");
        assert_eq!(row.kind, "missing_test");
        assert!(!row.left.is_empty() && !row.right.is_empty());
    }

    #[test]
    fn the_core_json_carries_the_two_citation_ledger_with_udr_zero() {
        let root = std::path::Path::new("/tmp/project");
        let row = super::CrossDerivation::new(
            "contract_pair",
            "docs/a.md:3",
            "src/lib.rs:9 (f)",
            "f meets its doc contract (guard)".to_string(),
        )
        .expect("a two-sided row");
        let json = super::cross_json(root, &[row], &[]);
        assert_eq!(json["project"], "/tmp/project");
        assert_eq!(json["core"]["cross"]["count"], 1);
        assert_eq!(json["core"]["cross"]["udr"], 0);
        let row = &json["core"]["cross"]["rows"][0];
        assert_eq!(row["kind"], "contract_pair");
        assert_eq!(row["left"], "docs/a.md:3");
        assert_eq!(row["right"], "src/lib.rs:9 (f)");
        assert!(!row["conclusion"].as_str().unwrap_or_default().is_empty());
    }

    #[test]
    fn the_real_tree_projects_a_cross_derivation() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let contracts = rheo_read::contracts::report(&root);
        let arch = crate::arch::findings(&root);
        let tests = crate::arch::test_findings(&root);
        let (rows, refusals) = super::cross_derivations(&contracts, &arch, &tests, &[]);
        assert!(!rows.is_empty(), "the real tree has a two-span derivation");
        assert!(refusals.is_empty(), "{refusals:?}");
        assert!(
            rows.iter().any(|row| row.kind == "missing_test"),
            "the real guide/test obligation is a row: {rows:?}"
        );
        assert!(
            rows.iter()
                .all(|row| !row.left.is_empty() && !row.right.is_empty()),
            "{rows:?}"
        );
    }
}
