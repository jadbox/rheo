//! S4.1: the pairwise doc/body contract check over a source tree.
//!
//! The contract law lives in rheo_reason::contract; this module locates a
//! function's doc block and body and projects a violation into the one
//! two-span receipt. It is a locator, not a second checker.

use crate::ops::IllogicalityReceipt;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One pairwise finding: the doc citation, the body citation, and the law.
#[derive(Clone, Debug)]
pub struct ContractFinding {
    pub doc: String,
    pub body: String,
    pub law: String,
    pub receipt: IllogicalityReceipt,
}

/// A refused check: a doc block with no checkable contract section. It is a
/// named refusal, not a two-span finding.
#[derive(Clone, Debug)]
pub struct ContractRefusal {
    pub doc: String,
    pub body: String,
    pub reason: String,
}

/// A satisfied pair: the doc states a checkable contract and the body meets
/// it. This is the positive cross-projection receipt; both sides are cited.
#[derive(Clone, Debug)]
pub struct ContractProof {
    pub name: String,
    pub doc: String,
    pub body: String,
    pub law: String,
}

/// A located doc the checker disengaged: outside its fragment, assessed
/// rather than silent. Every located doc is either engaged (proof,
/// finding, or refusal) or disengaged with a named cause.
#[derive(Clone, Debug)]
pub struct ContractDisengagement {
    pub doc: String,
    pub cause: &'static str,
}

/// The contract outcomes under a directory: violations, refusals, proven
/// pairs, and disengagements. A proof is not a finding; it is the positive
/// side of the same checker.
#[derive(Clone, Debug, Default)]
pub struct ContractReport {
    pub findings: Vec<ContractFinding>,
    pub refusals: Vec<ContractRefusal>,
    pub proofs: Vec<ContractProof>,
    pub disengaged: Vec<ContractDisengagement>,
    pub disengaged_causes: BTreeMap<&'static str, usize>,
}

/// The violating pairs, refused checks, and proven pairs under dir.
pub fn report(dir: &Path) -> ContractReport {
    report_with_pack(dir, None)
}

/// `report` with a domain pack consulted where every existing path refuses:
/// a doc that names a bound prose term can prove independently of quoting
/// the body. `None` is exactly the old behaviour.
pub fn report_with_pack(
    dir: &Path,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
) -> ContractReport {
    report_with_pack_and_guide(dir, pack, None)
}

/// `report_with_pack` plus guide text: a sentence in the guide that names
/// the function and a bound term can stand as the doc when the function's
/// own doc disengages. The citation stays honest — `guide:<line>`.
pub fn report_with_pack_and_guide(
    dir: &Path,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
    guide: Option<&str>,
) -> ContractReport {
    let sources = rust_files(dir).into_iter().filter_map(|file| {
        std::fs::read_to_string(&file)
            .ok()
            .map(|text| (file, text))
    });
    report_sources(sources, pack, guide)
}

/// The same contract scan over already-validated `(path, source)` pairs from a
/// project session snapshot.
pub fn report_sources(
    sources: impl IntoIterator<Item = (PathBuf, String)>,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
    guide: Option<&str>,
) -> ContractReport {
    let mut report = ContractReport::default();
    for (file, text) in sources {
        scan_text_with_pack(&file, &text, &mut report, pack, guide);
    }
    report
        .findings
        .sort_by(|a, b| (&a.doc, &a.body).cmp(&(&b.doc, &b.body)));
    report
        .findings
        .dedup_by(|a, b| a.doc == b.doc && a.body == b.body);
    report
        .proofs
        .sort_by(|a, b| (&a.doc, &a.body).cmp(&(&b.doc, &b.body)));
    report
        .proofs
        .dedup_by(|a, b| a.doc == b.doc && a.body == b.body);
    report
}

/// Only the two-span violations: a refused check is not a finding.
pub fn findings(dir: &Path) -> Vec<ContractFinding> {
    report(dir).findings
}

/// Only the positive two-span pairs: the doc states the contract and the body
/// meets it.
pub fn proofs(dir: &Path) -> Vec<ContractProof> {
    report(dir).proofs
}

/// The first guide sentence naming `name` as a word and carrying a bound
/// prose term, with its 1-based line. Guide sentences are split on `.` —
/// enough for the return-shaped sentences the checker engages.
fn guide_sentence_for(
    guide: &str,
    name: &str,
    pack: &rheo_reason::domain_pack::DomainPack,
) -> Option<(String, usize)> {
    let mut offset = 0;
    for part in guide.split('.') {
        let start = offset;
        offset += part.len() + 1;
        let sentence = part.trim();
        if sentence.is_empty() {
            continue;
        }
        let named = sentence
            .split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '-'))
            .filter(|word| !word.is_empty())
            .any(|word| word == name);
        if named && pack_engages(sentence, Some(pack)) {
            let line = guide[..start].matches('\n').count() + 1;
            return Some((sentence.to_string(), line));
        }
    }
    None
}

/// Why a doc disengages, or `None` when it engages: a judgeable boolean
/// predicate or a Panics/Safety/Errors section engages; a boolean cue over
/// a prose condition, a non-boolean conditional return, and a plain return
/// description each disengage under their own cause.
/// Whether a pack binding engages this doc: a bound prose term appears in
/// it. Engagement only lets the checker run; the proof still needs the
/// body's membership and the member named in the doc.
fn pack_engages(doc: &str, pack: Option<&rheo_reason::domain_pack::DomainPack>) -> bool {
    let Some(pack) = pack else {
        return false;
    };
    let lower = doc.to_lowercase();
    pack.bindings()
        .iter()
        .any(|(prose, _)| lower.contains(&prose.to_lowercase()))
}

fn engagement_cause(doc: &str, source: &str, name: &str) -> Option<&'static str> {
    let lower = doc.to_lowercase();
    if lower.contains("# panics")
        || lower.contains("# safety")
        || lower.contains("# errors")
        || lower.contains("panics if")
        || lower.contains("panics when")
        || rheo_reason::contract::has_judgeable_doc_in(doc, source, name)
    {
        return None;
    }
    if rheo_reason::contract::has_select_return(doc)
        || rheo_reason::contract::has_delegated_flag_return(doc)
    {
        return None;
    }
    if rheo_reason::contract::states_return_predicate(doc) {
        return Some("prose_condition");
    }
    if return_guard_shape(&lower) {
        return Some("nonboolean_return");
    }
    Some("plain_description")
}

/// A conditional-return doc shape: `Returns `X` when/if <condition>`. The
/// return-guard law judges these; a plain return description does not match.
fn return_guard_shape(lower: &str) -> bool {
    lower.contains("returns") && (lower.contains(" when ") || lower.contains(" if "))
}

/// The law a satisfied doc states: a numeric guard, panics, safety, or errors.
fn contract_law(doc: &str) -> &'static str {
    let lower = doc.to_lowercase();
    if doc.contains(">=") || doc.contains("<=") || return_guard_shape(&lower) {
        "guard"
    } else if lower.contains("# panics") || lower.contains("panics if") {
        "panics"
    } else if lower.contains("# safety") {
        "safety"
    } else {
        "errors"
    }
}

/// Every `.rs` file under dir, vendored/generated directories skipped.
pub fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(rheo_reason::adapter::skipped_dir)
            {
                continue;
            }
            out.extend(rust_files(&path));
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out
}

/// One located public function and its doc block: the locator's output,
/// shared by the contract scan and the doc-drift prose path.
#[derive(Clone, Debug)]
pub struct LocatedFunction {
    pub path: PathBuf,
    pub name: String,
    /// The doc block text, lines joined without the `///` markers.
    pub doc: String,
    pub doc_cite: String,
    pub fn_cite: String,
    /// 0-based first and last line indices of the doc block in the file.
    pub doc_start_line: usize,
    pub doc_end_line: usize,
}

/// Every public function with a doc block under dir, in file order.
pub fn locate(dir: &Path) -> Vec<LocatedFunction> {
    let mut out = Vec::new();
    for file in rust_files(dir) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            out.extend(located_in(&file, &text));
        }
    }
    out
}

pub fn located_in(path: &Path, text: &str) -> Vec<LocatedFunction> {
    located_in_with(path, text, false)
}

/// The same locator, optionally including a public function with **no doc
/// block**. The graph's denominator is every public membrane, not only the
/// documented ones; a doc-less function is a silent row, not an absence.
pub fn located_in_with(
    path: &Path,
    text: &str,
    include_undocumented: bool,
) -> Vec<LocatedFunction> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let Some(at) = trimmed.find("fn ") else {
            continue;
        };
        let rest = &trimmed[at + 3..];
        let Some(paren) = rest.find('(') else {
            continue;
        };
        let name = rest[..paren].trim();
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            // A contract is a public API doc; a private helper's prose is not
            // a checkable obligation.
            || !trimmed.starts_with("pub ")
        {
            continue;
        }
        let mut doc_lines = Vec::new();
        let mut doc_line = index;
        let mut doc_end_line = index;
        let mut cursor = index;
        while cursor > 0 {
            let above = lines[cursor - 1].trim_start();
            if let Some(doc) = above.strip_prefix("///") {
                if doc_lines.is_empty() {
                    // The walk meets the block's last line first.
                    doc_end_line = cursor - 1;
                }
                doc_lines.push(doc.trim());
                doc_line = cursor - 1;
                cursor -= 1;
            } else if above.starts_with("#[") && above.ends_with(']') {
                // An attribute (`#[inline]`, `#[must_use]`) sits between the
                // doc block and the `fn`; it does not detach the contract.
                cursor -= 1;
            } else {
                break;
            }
        }
        if doc_lines.is_empty() && !include_undocumented {
            continue;
        }
        doc_lines.reverse();
        let doc = doc_lines.join("\n");
        out.push(LocatedFunction {
            path: path.to_path_buf(),
            name: name.to_string(),
            doc,
            doc_cite: if doc_lines.is_empty() {
                format!("{}:{}", path.display(), index + 1)
            } else {
                format!("{}:{}", path.display(), doc_line + 1)
            },
            fn_cite: format!("{}:{}", path.display(), index + 1),
            doc_start_line: doc_line,
            doc_end_line,
        });
    }
    out
}

/// The callee of a body that is one call and nothing else, optionally with a
/// trailing field access (`self.inverse_checked::<false>().0`) — a thin
/// delegator, whose contract is the callee's effect rather than its own body.
/// A body with a statement, a branch, or a second call is not a pure
/// delegation and returns `None`. The callee must be defined in the same file,
/// so the citation stays local.
fn sole_callee(text: &str, name: &str) -> Option<String> {
    let at = definition_at(text, name)?;
    let open = text[at..].find('{')? + at;
    let close = rheo_reason::code_source::matching_brace(text, open)?;
    let body = text[open + 1..close].trim();
    let mut each = body.trim();
    if let Some(rest) = each.strip_prefix("return ") {
        each = rest.trim();
    }
    let each = each.trim_end_matches(';').trim();
    // Peel a trailing tuple-field or named-field access.
    let mut expression = each;
    loop {
        let trimmed = expression.trim_end();
        let Some(dot) = trimmed.rfind('.') else {
            break;
        };
        let tail = &trimmed[dot + 1..];
        if tail.is_empty()
            || !tail
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            || !(trimmed[..dot].ends_with(')')
                || trimmed[..dot].ends_with('>')
                || trimmed[..dot].ends_with(']'))
        {
            break;
        }
        expression = &trimmed[..dot];
    }
    let call = expression.trim_end();
    if !call.ends_with(')') {
        return None;
    }
    // No statement, branch, or second call before the argument list.
    let open_call = matching_open(call)?;
    let head = call[..open_call].trim();
    if head.is_empty() || head.contains(char::is_whitespace) {
        return None;
    }
    // `self.inverse_checked::<false>()` names the callee before the turbofish.
    let head = head.split("::<").next().unwrap_or(head);
    let callee = head
        .rsplit("::")
        .next()
        .unwrap_or(head)
        .rsplit('.')
        .next()
        .unwrap_or(head);
    if callee.is_empty() || callee == name {
        return None;
    }
    // The callee must be defined here; a cross-file target is a named gap.
    definition_at(text, callee)?;
    Some(callee.to_string())
}

/// The byte offset of `fn <name>` where the token boundary holds, so a generic
/// definition (`fn inverse_checked<const …>`) is found and `foo_extra` is not.
fn definition_at(text: &str, name: &str) -> Option<usize> {
    let needle = format!("fn {name}");
    text.match_indices(&needle).find_map(|(at, _)| {
        let rest = &text[at + needle.len()..];
        let next = rest.chars().next()?;
        (next == '(' || next == '<' || next.is_whitespace()).then_some(at)
    })
}

/// The `(` that opens the last call in an expression of one call.
fn matching_open(call: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (at, ch) in call.char_indices().rev() {
        match ch {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The line of a definition in this file, for the callee's citation.
fn definition_line(text: &str, name: &str) -> Option<usize> {
    let at = definition_at(text, name)?;
    Some(text[..at].matches('\n').count() + 1)
}

/// One row of the explicit contract surface: the function's target, the
/// authored sentence, and the checker's verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceVerdict {
    Proved,
    Violated { law: &'static str },
    Refused(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceRow {
    pub target: String,
    pub sentence: String,
    pub verdict: SurfaceVerdict,
}

/// Check an authored `contracts.tsv` sidecar: one row per function, the second
/// witness **authored** rather than derived from the body. The docstring is
/// never rewritten; a function whose doc is a job label can carry a checkable
/// sentence here. A missing surface, file, or function is a named refusal,
/// never a silent skip. The returned rows are the denominator.
pub fn check_surface(dir: &Path, surface: &Path) -> Vec<SurfaceRow> {
    let Ok(text) = std::fs::read_to_string(surface) else {
        return vec![SurfaceRow {
            target: surface.display().to_string(),
            sentence: String::new(),
            verdict: SurfaceVerdict::Refused(format!("no surface file at {}", surface.display())),
        }];
    };
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((target, sentence)) = line.split_once('\t') else {
            rows.push(SurfaceRow {
                target: line.to_string(),
                sentence: String::new(),
                verdict: SurfaceVerdict::Refused(
                    "a surface row is `path:fn<TAB>sentence`".to_string(),
                ),
            });
            continue;
        };
        let Some((rel, name)) = target.rsplit_once(':') else {
            rows.push(SurfaceRow {
                target: target.to_string(),
                sentence: sentence.to_string(),
                verdict: SurfaceVerdict::Refused("the target is `path:fn`".to_string()),
            });
            continue;
        };
        let path = dir.join(rel);
        let Ok(source) = std::fs::read_to_string(&path) else {
            rows.push(SurfaceRow {
                target: target.to_string(),
                sentence: sentence.to_string(),
                verdict: SurfaceVerdict::Refused(format!("no file at {}", path.display())),
            });
            continue;
        };
        let verdict = match rheo_reason::contract::check_in_file_with_pack(
            sentence,
            &source,
            name,
            &format!("{}:1", path.display()),
            None,
        ) {
            rheo_reason::contract::Verdict::Satisfied => SurfaceVerdict::Proved,
            rheo_reason::contract::Verdict::Violated { law, .. } => {
                SurfaceVerdict::Violated { law }
            }
            rheo_reason::contract::Verdict::Refused(reason) => SurfaceVerdict::Refused(reason),
        };
        rows.push(SurfaceRow {
            target: target.to_string(),
            sentence: sentence.to_string(),
            verdict,
        });
    }
    rows
}

fn scan_text_with_pack(
    path: &Path,
    text: &str,
    report: &mut ContractReport,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
    guide: Option<&str>,
) {
    let text = text.to_string();
    for located in located_in(path, &text) {
        let LocatedFunction {
            name,
            doc,
            doc_cite: doc_span,
            fn_cite: body,
            ..
        } = located;
        let name = &name;
        // Only a doc in the checker's fragment is engaged: a boolean
        // return predicate, or a Panics/Safety/Errors section. A plain
        // return description (non-boolean values, bare numeric
        // thresholds) is out of scope here — doc-drift's fragment — not
        // a refusal: engaging shapes the checker cannot judge would
        // publish "no section" refusals for docs that state no section
        // obligation at all.
        // Guide fallback: a disengaged doc does not end the inquiry when the
        // guide names this function with a bound term. The guide sentence
        // becomes the checked doc, cited as `guide:<line>`.
        let disengaged = engagement_cause(&doc, &text, name).filter(|_| !pack_engages(&doc, pack));
        // A doc with no return cue cannot prove through the pack either; the
        // guide sentence is the intent-side doc for those rows.
        let needs_guide = disengaged.is_some() || !doc.to_lowercase().contains("return");
        let (doc, doc_span) = if needs_guide {
            match (pack, guide) {
                (Some(pack), Some(guide)) => match guide_sentence_for(guide, name, pack) {
                    // Only a guide sentence that actually proves stands as the
                    // doc; anything weaker leaves the row silent, not refused.
                    Some((sentence, line))
                        if matches!(
                            rheo_reason::contract::check_in_file_with_pack(
                                &sentence,
                                &text,
                                name,
                                &format!("guide:{line}"),
                                Some(pack),
                            ),
                            rheo_reason::contract::Verdict::Satisfied
                        ) =>
                    {
                        (sentence, format!("guide:{line}"))
                    }
                    _ => (doc, doc_span),
                },
                _ => (doc, doc_span),
            }
        } else {
            (doc, doc_span)
        };
        if let Some(cause) = disengaged
            && !doc_span.starts_with("guide:")
        {
            *report.disengaged_causes.entry(cause).or_default() += 1;
            report.disengaged.push(ContractDisengagement {
                doc: doc_span.clone(),
                cause,
            });
            continue;
        }
        let mut verdict =
            rheo_reason::contract::check_in_file_with_pack(&doc, &text, name, &doc_span, pack);
        // A thin delegator states nothing locally: `fn inverse(&self) -> Self
        // { self.inverse_checked::<false>().0 }`. When the body is exactly one
        // call, check the doc against that callee and cite the callee's line.
        // The local verdict is kept unless the callee proves the same doc.
        let mut body = body;
        // A panic/safety proof that holds through a call cites the callee: the
        // panic site is there, not in the delegator's line. The panics law
        // already propagates through known callees; this makes the receipt say
        // where the evidence is. One hop, as the law's boundary states.
        let section = doc.to_lowercase();
        if matches!(verdict, rheo_reason::contract::Verdict::Satisfied)
            && (section.contains("# panics") || section.contains("# safety"))
            && let Some(callee) = sole_callee(&text, name)
            && let Some(line) = definition_line(&text, &callee)
        {
            body = format!("{}:{} (unfolded {callee})", path.display(), line);
        }
        if !matches!(verdict, rheo_reason::contract::Verdict::Satisfied)
            && let Some(callee) = sole_callee(&text, name)
            && matches!(
                rheo_reason::contract::check_in_file_with_pack(
                    &doc, &text, &callee, &doc_span, pack
                ),
                rheo_reason::contract::Verdict::Satisfied
            )
            && let Some(line) = definition_line(&text, &callee)
        {
            body = format!("{}:{} (unfolded {callee})", path.display(), line);
            verdict = rheo_reason::contract::Verdict::Satisfied;
        }
        let law = match &verdict {
            rheo_reason::contract::Verdict::Violated { law, .. } => (*law).to_string(),
            // No section is no claimed obligation. Count it as disengaged, not
            // as a refused claim: the denominator is claims the doc states.
            rheo_reason::contract::Verdict::Refused(reason)
                if reason == rheo_reason::contract::NO_SECTION =>
            {
                let cause = "no_section";
                *report.disengaged_causes.entry(cause).or_default() += 1;
                report.disengaged.push(ContractDisengagement {
                    doc: doc_span,
                    cause,
                });
                continue;
            }
            rheo_reason::contract::Verdict::Refused(reason) => {
                report.refusals.push(ContractRefusal {
                    doc: doc_span,
                    body,
                    reason: reason.clone(),
                });
                continue;
            }
            rheo_reason::contract::Verdict::Satisfied => {
                // A satisfied prose condition is the condition organ's proof,
                // not the panic/guard law's: tag it so the law pack can measure
                // the organ on its own.
                let law = if rheo_reason::contract::is_echo(&doc, &text, name) {
                    "echo"
                } else if rheo_reason::contract::has_delegated_flag_return(&doc) {
                    "delegated-check"
                } else if rheo_reason::contract::has_select_return(&doc) {
                    "select"
                } else if rheo_reason::contract::is_prose_condition(&doc) {
                    "condition"
                } else {
                    contract_law(&doc)
                };
                report.proofs.push(ContractProof {
                    name: name.to_string(),
                    doc: doc_span.clone(),
                    body: body.clone(),
                    law: law.to_string(),
                });
                continue;
            }
        };
        let Some(receipt) = IllogicalityReceipt::from_contract(&verdict, Some(&doc)) else {
            continue;
        };
        report.findings.push(ContractFinding {
            doc: doc_span,
            body,
            law,
            receipt,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bound_prose_doc_proves_only_with_its_pack() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-pack",
            &[(
                "src/lib.rs",
                "static PRONOUNS: &[&str] = &[\"he\", \"she\"];\n\n/// Returns \u{60}true\u{60} when the token is a pronoun.\npub fn mentions_pronoun(token: &str) -> bool {\n    PRONOUNS.contains(&token)\n}\n",
            )],
        );
        let bindings = [rheo_reason::domain_pack::Binding {
            prose: "pronoun".to_string(),
            symbol: "PRONOUNS".to_string(),
            span: "pack:1".to_string(),
        }];
        let pack = rheo_reason::domain_pack::DomainPack::compile_parts(
            "test",
            &rheo_reason::domain_pack::PackParts {
                bindings: &bindings,
                ..Default::default()
            },
        )
        .expect("the pack compiles");
        let without = report(&dir);
        assert!(without.proofs.is_empty(), "{:?}", without.proofs);
        let with = report_with_pack(&dir, Some(&pack));
        assert_eq!(with.proofs.len(), 1, "{:?}", with.proofs);
        assert_eq!(with.proofs[0].law, "condition", "{:?}", with.proofs);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A value contract: the doc states "returns the <prose>", the pack binds
    /// the prose noun to a symbol, and the body returns that symbol. Without
    /// the pack or with a different symbol it refuses.
    #[test]
    fn a_bound_value_doc_proves_only_with_its_pack() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-value",
            &[(
                "src/lib.rs",
                "/// Returns the canonical name.\npub fn name_of(token: &str) -> String {\n    canonical_name(token)\n}\n/// Returns the canonical name and the token.\npub fn name_and(token: &str) -> String {\n    canonical_name(token)\n}\n/// Returns the canonical name.\npub fn suffixed(token: &str) -> String {\n    canonical_name(token).to_string()\n}\n/// Returns the canonical name.\npub fn concatenated(token: &str) -> String {\n    canonical_name(token) + \"!\"\n}\nfn canonical_name(token: &str) -> String {\n    token.to_lowercase()\n}\n",
            )],
        );
        let bindings = [rheo_reason::domain_pack::Binding {
            prose: "canonical name".to_string(),
            symbol: "canonical_name".to_string(),
            span: "pack:value".to_string(),
        }];
        let pack = rheo_reason::domain_pack::DomainPack::compile_parts(
            "value",
            &rheo_reason::domain_pack::PackParts {
                bindings: &bindings,
                ..Default::default()
            },
        )
        .expect("the pack compiles");
        assert!(
            report(&dir).proofs.is_empty(),
            "without the pack the noun is not a term"
        );
        let with = report_with_pack(&dir, Some(&pack));
        assert_eq!(with.proofs.len(), 1, "{:?}", with.proofs);
        assert_eq!(
            with.proofs[0].name, "name_of",
            "only the whole-noun, whole-call doc proves ({:?})",
            with.proofs
        );
        let wrong = [rheo_reason::domain_pack::Binding {
            prose: "canonical name".to_string(),
            symbol: "other_name".to_string(),
            span: "pack:value".to_string(),
        }];
        let wrong_pack = rheo_reason::domain_pack::DomainPack::compile_parts(
            "value",
            &rheo_reason::domain_pack::PackParts {
                bindings: &wrong,
                ..Default::default()
            },
        )
        .expect("the wrong pack compiles");
        assert!(
            report_with_pack(&dir, Some(&wrong_pack)).proofs.is_empty(),
            "a different symbol does not prove the value noun"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A guide sentence can stand as the doc when the function's own doc
    /// disengages — but only with both a pack and the guide text.
    #[test]
    fn a_guide_sentence_proves_what_a_plain_doc_cannot() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-guide",
            &[(
                "src/lib.rs",
                "static AUXILIARIES: &[&str] = &[\"am\", \"is\"];\n\n/// Whether the token is auxiliary-ish.\npub fn is_auxiliary(token: &str) -> bool {\n    AUXILIARIES.contains(&token)\n}\n",
            )],
        );
        let bindings = [rheo_reason::domain_pack::Binding {
            prose: "auxiliary".to_string(),
            symbol: "AUXILIARIES".to_string(),
            span: "pack:1".to_string(),
        }];
        let pack = rheo_reason::domain_pack::DomainPack::compile_parts(
            "test",
            &rheo_reason::domain_pack::PackParts {
                bindings: &bindings,
                ..Default::default()
            },
        )
        .expect("the pack compiles");
        let guide = "`is_auxiliary` returns true when the token is an auxiliary.";
        assert!(
            report_with_pack(&dir, Some(&pack)).proofs.is_empty(),
            "the plain doc alone disengages"
        );
        assert!(
            report_with_pack_and_guide(&dir, None, Some(guide))
                .proofs
                .is_empty(),
            "the guide sentence alone, without the pack, proves nothing"
        );
        let with = report_with_pack_and_guide(&dir, Some(&pack), Some(guide));
        assert_eq!(with.proofs.len(), 1, "{:?}", with.proofs);
        assert_eq!(with.proofs[0].law, "condition", "{:?}", with.proofs);
        assert!(
            with.proofs[0].doc.starts_with("guide:"),
            "{:?}",
            with.proofs[0].doc
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_doc_body_threshold_mismatch_is_a_two_span_finding() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-fixture",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.75\n}\n",
            )],
        );
        let findings = findings(&dir);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].doc.contains("lib.rs:"), "{findings:?}");
        assert!(findings[0].body.contains("lib.rs:"), "{findings:?}");
        assert_eq!(findings[0].law, "guard", "{findings:?}");
        let receipt = &findings[0].receipt;
        assert!(receipt.left.is_some() && receipt.right.is_some());
        assert_eq!(receipt.kind, "contract");
    }

    #[test]
    fn a_satisfied_pair_is_silent() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-satisfied",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.80\n}\n",
            )],
        );
        assert!(findings(&dir).is_empty());
    }

    /// The positive cross-projection: the doc states the contract and the body
    /// meets it. Both sides are cited; this is a proof, not a finding.
    #[test]
    fn a_satisfied_pair_cites_both_sides() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-proof",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.80\n}\n",
            )],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].name, "cleave");
        assert!(proofs[0].doc.contains("lib.rs:"), "{proofs:?}");
        assert!(proofs[0].body.contains("lib.rs:"), "{proofs:?}");
        assert_eq!(proofs[0].law, "guard");
        assert!(findings(&dir).is_empty());
    }

    /// A thin delegator's contract is its callee's effect: `delegating` states
    /// the panic its callee enforces, and the proof cites the callee's line.
    /// The local body alone has no assert, so without unfolding this is a false
    /// finding (measured on glam: 19 of 19 findings were this shape).
    #[test]
    fn a_thin_delegator_is_proven_by_its_callee() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-delegator",
            &[(
                "src/lib.rs",
                "/// # Panics\n///\n/// Panics if \u{60}energy >= 1.8\u{60}.\npub fn delegating(energy: f64) -> bool {\n    cleave(energy)\n}\n\nfn cleave(energy: f64) -> bool {\n    assert!(energy < 1.8);\n    true\n}\n",
            )],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].name, "delegating");
        assert!(proofs[0].body.contains("unfolded cleave"), "{proofs:?}");
        assert!(findings(&dir).is_empty());
    }

    /// A panic claim on a body that calls through a value cannot be read as
    /// quiet: the target is not a name, so the verdict is a named refusal.
    /// Measured on bevy_ecs: three `# Panics` findings came from `(self.0.f)(…)`.
    #[test]
    fn an_indirect_call_is_not_a_quiet_body() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-indirect",
            &[(
                "src/lib.rs",
                "/// # Panics\n///\n/// Panics if the type does not match.\npub fn apply(&self, value: u32) {\n    (self.callback)(value);\n}\n",
            )],
        );
        assert!(findings(&dir).is_empty(), "{:?}", findings(&dir));
        let refusals = report(&dir).refusals;
        assert_eq!(refusals.len(), 1, "{refusals:?}");
    }

    /// A turbofish call is a call the name parser misses; it refuses rather
    /// than reading the body as quiet. Measured on bevy_ecs.
    #[test]
    fn a_turbofish_call_is_not_a_quiet_body() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-turbofish",
            &[(
                "src/lib.rs",
                "/// # Panics\n///\n/// Panics if the value is broken.\npub fn replace(&mut self, value: u32) {\n    self.replace_related_with_difference::<u32>(value);\n}\n",
            )],
        );
        assert!(findings(&dir).is_empty(), "{:?}", findings(&dir));
        assert_eq!(report(&dir).refusals.len(), 1);
    }

    /// A prose return-guard with no numeric threshold and no section heading
    /// still engages the checker: the conditional-return shape is the gate.
    #[test]
    fn a_prose_return_guard_engages_without_a_threshold() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-retguard",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} if \u{60}hit\u{60}.\npub fn cleave(hit: bool, energy: f64) -> bool {\n    let full = hit || energy >= 1.75;\n    full\n}\n",
            )],
        );
        let findings = findings(&dir);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].law, "guard", "{findings:?}");
    }

    #[test]
    fn a_prose_return_guard_can_be_satisfied() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-retguard-ok",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} if \u{60}energy > 1.0\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy > 1.0\n}\n",
            )],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        // The doc quotes the body verbatim: a proof, but an echo — the
        // anti-tautology law labels it, and the context measure excludes it.
        assert_eq!(proofs[0].law, "echo", "{proofs:?}");
        assert!(findings(&dir).is_empty());
    }

    /// The `when` cue is the same return-guard law: a doc that states the
    /// condition with `when` engages exactly as `if` does.
    #[test]
    fn a_when_return_guard_is_judged_both_ways() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-when",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} when \u{60}energy > 1.0\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy > 1.0\n}\n",
            )],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].law, "echo", "{proofs:?}");

        let dir = rheo_host::test_support::temp_crate(
            "contracts-when-bad",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} when \u{60}energy > 1.0\u{60}.\npub fn cleave(energy: f64) -> bool {\n    energy > 2.0\n}\n",
            )],
        );
        let findings = findings(&dir);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].law, "guard", "{findings:?}");
    }

    /// `#[inline]` between the doc block and the `fn` does not detach the
    /// contract; Clifford's `# Panics`/`# Safety` docs sit behind it.
    #[test]
    fn a_doc_attribute_does_not_hide_the_contract() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-attr",
            &[(
                "src/lib.rs",
                "/// Returns \u{60}true\u{60} if \u{60}energy >= 1.8\u{60}.\n#[inline]\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.80\n}\n",
            )],
        );
        let proofs = proofs(&dir);
        assert_eq!(proofs.len(), 1, "{proofs:?}");
        assert_eq!(proofs[0].law, "guard");
        assert_eq!(proofs[0].name, "cleave");
    }

    /// A non-boolean return description is outside the checker's
    /// fragment: it is not engaged, so it is not a refusal either.
    /// Doc-drift judges that shape.
    #[test]
    fn a_non_boolean_return_doc_is_out_of_contract_scope() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-scope",
            &[(
                "src/lib.rs",
                "/// Returns `None` when `cue_count != 1`.\npub fn find(cue_count: i64) -> Option<i64> {\n    if cue_count == 1 { Some(1) } else { None }\n}\n",
            )],
        );
        let report = report(&dir);
        assert!(report.proofs.is_empty(), "{report:?}");
        assert!(report.findings.is_empty(), "{report:?}");
        assert!(report.refusals.is_empty(), "{report:?}");
    }

    /// A boolean cue over a prose condition (internal state the param
    /// fragment cannot express) is disengaged, not refused: no verdict
    /// at all, like the non-boolean shapes.
    #[test]
    fn a_prose_condition_behind_a_cue_is_out_of_contract_scope() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-prose-scope",
            &[(
                "src/lib.rs",
                "/// Returns true when the complex changed: a new atom or a new interval.\npub fn insert(changed: bool) -> bool {\n    changed\n}\n",
            )],
        );
        let report = report(&dir);
        assert!(report.proofs.is_empty(), "{report:?}");
        assert!(report.findings.is_empty(), "{report:?}");
        assert!(report.refusals.is_empty(), "{report:?}");
    }

    /// Every disengaged doc is classified, not silent: plain descriptions,
    /// non-boolean conditional returns, and prose conditions behind a cue
    /// each carry their own cause.
    #[test]
    fn disengaged_docs_are_classified_not_silent() {
        for (tag, source, cause) in [
            (
                "contracts-disengaged-plain",
                "/// Returns the changed flag.\npub fn f(changed: bool) -> bool {\n    changed\n}\n",
                "plain_description",
            ),
            (
                "contracts-disengaged-nonboolean",
                "/// Returns `None` when `cue_count != 1`.\npub fn find(cue_count: i64) -> Option<i64> {\n    if cue_count == 1 { Some(1) } else { None }\n}\n",
                "nonboolean_return",
            ),
            (
                "contracts-disengaged-prose",
                "/// Returns true when the complex changed: a new atom or a new interval.\npub fn insert(changed: bool) -> bool {\n    changed\n}\n",
                "prose_condition",
            ),
        ] {
            let dir = rheo_host::test_support::temp_crate(tag, &[("src/lib.rs", source)]);
            let report = report(&dir);
            assert!(report.proofs.is_empty(), "{report:?}");
            assert!(report.findings.is_empty(), "{report:?}");
            assert!(report.refusals.is_empty(), "{report:?}");
            assert_eq!(report.disengaged.len(), 1, "{report:?}");
            assert_eq!(report.disengaged[0].cause, cause, "{report:?}");
            assert_eq!(
                report.disengaged_causes.values().sum::<usize>(),
                1,
                "{report:?}"
            );
        }
    }

    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn disengaged_census_on_crates() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let report = report(&root);
        let mut rows: Vec<(&str, usize)> = report
            .disengaged_causes
            .iter()
            .map(|(cause, count)| (*cause, *count))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        for (cause, count) in &rows {
            eprintln!("DISENGAGED {cause} {count}");
        }
        eprintln!(
            "DISENGAGED total={} proofs={} findings={} refusals={}",
            report.disengaged.len(),
            report.proofs.len(),
            report.findings.len(),
            report.refusals.len()
        );
        assert_eq!(
            report.disengaged_causes.values().sum::<usize>(),
            report.disengaged.len()
        );
    }

    /// A section-shaped doc stays engaged after the alignment: the
    /// checker still answers for it.
    #[test]
    fn a_panics_section_doc_stays_engaged() {
        let dir = rheo_host::test_support::temp_crate(
            "contracts-panics-scope",
            &[(
                "src/lib.rs",
                "/// # Panics\n/// Panics if the value is empty.\npub fn need(value: &str) -> bool {\n    !value.is_empty()\n}\n",
            )],
        );
        let report = report(&dir);
        assert_eq!(
            report.findings.len() + report.refusals.len(),
            1,
            "{report:?}"
        );
        assert!(report.proofs.is_empty(), "{report:?}");
    }
}
