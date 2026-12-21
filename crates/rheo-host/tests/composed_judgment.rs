fn split_args(inner: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in inner.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(cur.trim().to_string());
                cur = String::new();
                continue;
            }
            _ => {}
        }
        cur.push(ch);
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn call_args(line: &str, name: &str) -> Option<Vec<String>> {
    let start = line.find(&format!("{name}("))? + name.len() + 1;
    let mut depth = 1i32;
    let mut end = None;
    for (i, ch) in line[start..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(start + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end?;
    Some(split_args(&line[start..end]))
}

fn param_names(slice: &str) -> Vec<String> {
    let Some(signature) = rheo_reason::adapter::declared_signature(slice) else {
        return Vec::new();
    };
    let Some(params) = signature
        .split('(')
        .nth(1)
        .and_then(|r| r.split(')').next())
    else {
        return Vec::new();
    };
    params
        .split(',')
        .filter_map(|param| {
            let head = param.trim().split(':').next()?.trim();
            let head = head.trim_start_matches("mut ");
            let head = head
                .split_whitespace()
                .next_back()
                .unwrap_or(head)
                .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
            (!head.is_empty()).then(|| head.to_string())
        })
        .collect()
}

/// Composition-along-edges census (P8.3 holomovement slice, measured
/// 2026-12-08): for every retained answer with a readable body
/// predicate, baseline agreement (answer vs body predicate) is compared
/// against two composed forms — caller argument substitution into the
/// predicate, and caller guard span conjoined with the predicate.
/// Measured: baseline 14, text compositions gain 0. The law-level
/// variant (answer laws vs body laws ∪ caller guard laws) also gains
/// 0: only 47/95 answers yield laws at all (fragments are conditions,
/// not law-bearing sentences) and law baseline Supported is 0.
/// Composition at text or law level creates no agreement on this
/// corpus; the comparator's quad alignment is the binding boundary.
fn laws_of(text: &str, name: &str) -> Vec<rheo_reason::core_ir::CoreIR> {
    let Some(slice) = rheo_reason::code_source::function_slice(text, name) else {
        return Vec::new();
    };
    let Ok(sentence) = rheo_rust::code_prose::explain_function(slice) else {
        return Vec::new();
    };
    match rheo_reason::spec::project_prose("body", &sentence) {
        Ok(spec) => rheo_reason::core_ir::laws_from_spec(&spec),
        Err(_) => Vec::new(),
    }
}

fn enclosing_fn(file: &std::path::Path, at_line: usize) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let lines: Vec<&str> = text.lines().collect();
    let at_byte: usize = lines.iter().take(at_line - 1).map(|l| l.len() + 1).sum();
    let mut best: Option<(usize, String)> = None;
    for (index, line) in lines.iter().enumerate() {
        let mut rest = line.trim_start();
        loop {
            let stripped = ["pub(crate) ", "pub ", "async ", "unsafe ", "const "]
                .iter()
                .find_map(|prefix| rest.strip_prefix(prefix));
            match stripped {
                Some(next) => rest = next,
                None => break,
            }
        }
        let Some(after) = rest.strip_prefix("fn ") else {
            continue;
        };
        let name: String = after
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        if name.is_empty() {
            continue;
        }
        let Some(slice) = rheo_reason::code_source::function_slice(&text, &name) else {
            continue;
        };
        let slice_start = slice.as_ptr() as usize - text.as_ptr() as usize;
        if at_byte >= slice_start
            && at_byte < slice_start + slice.len()
            && best.as_ref().is_none_or(|(start, _)| slice_start > *start)
        {
            best = Some((slice_start, name));
        }
        let _ = index;
    }
    best.map(|(_, name)| name)
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn composed_judgment_gain_census() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let report = rheo_host::docdrift::report(&root);
    let answers = rheo_host::clarify::load_answers(&rheo_host::default_cache_dir());
    let graph = rheo_host::docdrift::operation_graph(&report, &root, &answers);
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wn = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet required for probe");
    let is_verb = |word: &str| wn.verb_forms().contains(word) || wn.verb_lemmas().contains(word);
    let mut texts: std::collections::BTreeMap<std::path::PathBuf, String> =
        std::collections::BTreeMap::new();
    let (mut total, mut baseline, mut composed, mut law_gain) = (0usize, 0usize, 0usize, 0usize);
    let (mut with_answer_laws, mut law_baseline) = (0usize, 0usize);
    for answer in &answers {
        let Some(node) = graph.node_for_cite(&answer.cite) else {
            continue;
        };
        if node.name.is_empty() {
            continue;
        }
        let file = std::path::PathBuf::from(&node.file);
        if !texts.contains_key(&file) {
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            texts.insert(file.clone(), text);
        }
        let text = texts[&file].clone();
        let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(&text, &node.name)
        else {
            continue;
        };
        total += 1;
        let base_agree = matches!(
            rheo_reason::contract::compare_predicates(&answer.text, &body_pred, &is_verb),
            rheo_reason::contract::PredicateComparison::Agree
        );
        if base_agree {
            baseline += 1;
        }
        let slice = rheo_reason::code_source::function_slice(&text, &node.name).unwrap_or_default();
        let params = param_names(slice);
        let mut gained = false;
        for caller in node.callers.iter().take(4) {
            let Some(args) = call_args(&caller.detail, &node.name) else {
                continue;
            };
            let mut substituted = body_pred.clone();
            for (param, arg) in params.iter().zip(args.iter()) {
                if param.len() < 2 {
                    continue;
                }
                substituted =
                    substituted.replace(param, &arg.trim().chars().take(48).collect::<String>());
            }
            let sub_agree = matches!(
                rheo_reason::contract::compare_predicates(&answer.text, &substituted, &is_verb),
                rheo_reason::contract::PredicateComparison::Agree
            );
            // Variant B: caller guard conjoined with the body predicate.
            let guard_text = caller
                .cite
                .rsplit_once(':')
                .and_then(|(cfile, cline)| {
                    let line_no: usize = cline.parse().ok()?;
                    let cpath = std::path::PathBuf::from(cfile);
                    let ctext = texts.get(&cpath)?;
                    let line_start = ctext
                        .lines()
                        .take(line_no - 1)
                        .map(|l| l.len() + 1)
                        .sum::<usize>();
                    let at = line_start + ctext[line_start..].find(&node.name)?;
                    rheo_rust::core_ast::guard_span(ctext, at)
                })
                .unwrap_or_default();
            let conjoined = format!("{guard_text} && {body_pred}");
            let conj_agree = !guard_text.is_empty()
                && matches!(
                    rheo_reason::contract::compare_predicates(&answer.text, &conjoined, &is_verb),
                    rheo_reason::contract::PredicateComparison::Agree
                );
            if conj_agree && !base_agree && !sub_agree {
                eprintln!(
                    "COMPJOIN {} fn={} cond={:?} guard={:?} body={:?}",
                    answer.cite,
                    node.name,
                    answer.text.chars().take(60).collect::<String>(),
                    guard_text.chars().take(100).collect::<String>(),
                    body_pred.chars().take(80).collect::<String>()
                );
            }
            if sub_agree && !base_agree {
                gained = true;
                // guard span at caller cite
                let span_note = caller
                    .cite
                    .rsplit_once(':')
                    .and_then(|(cfile, cline)| {
                        let line_no: usize = cline.parse().ok()?;
                        let ctext = texts.get(&std::path::PathBuf::from(cfile))?;
                        let line_start = ctext
                            .lines()
                            .take(line_no - 1)
                            .map(|l| l.len() + 1)
                            .sum::<usize>();
                        let at = line_start + ctext[line_start..].find(&node.name)?;
                        rheo_rust::core_ast::guard_span(ctext, at)
                    })
                    .unwrap_or_default();
                eprintln!(
                    "COMP {} fn={} cond={:?}\n  CALLER {:?}\n  GUARD {:?}\n  SUBST {:?} (body {:?})",
                    answer.cite,
                    node.name,
                    answer.text.chars().take(60).collect::<String>(),
                    caller.detail.chars().take(110).collect::<String>(),
                    span_note.chars().take(110).collect::<String>(),
                    substituted.chars().take(110).collect::<String>(),
                    body_pred.chars().take(80).collect::<String>()
                );
                break;
            }
        }
        if gained {
            composed += 1;
        }
        // Variant C (law-level): answer laws vs body laws conjoined with
        // caller guard laws (enclosing fn of each caller site).
        let answer_laws = rheo_reason::spec::project_prose("answer", &answer.text)
            .map(|spec| rheo_reason::core_ir::laws_from_spec(&spec))
            .unwrap_or_default();
        if !answer_laws.is_empty() {
            with_answer_laws += 1;
            let body_laws = laws_of(&text, &node.name);
            let base_supported = matches!(
                rheo_reason::core_ir::compare_laws(&answer_laws, &body_laws, &is_verb),
                rheo_reason::core_ir::ClaimComparison::Supported
            );
            law_baseline += base_supported as usize;
            if base_supported {
                eprintln!(
                    "LAWBASE {} fn={} cond={:?}",
                    answer.cite,
                    node.name,
                    answer.text.chars().take(80).collect::<String>()
                );
            }
            let mut composed_laws = body_laws.clone();
            let mut seen: std::collections::BTreeSet<String> =
                composed_laws.iter().map(|law| law.key()).collect();
            for caller in node.callers.iter().take(4) {
                let Some((cfile, cline)) = caller.cite.rsplit_once(':') else {
                    continue;
                };
                let Ok(line_no) = cline.parse::<usize>() else {
                    continue;
                };
                let cpath = std::path::PathBuf::from(cfile);
                let Some(caller_fn) = enclosing_fn(&cpath, line_no) else {
                    continue;
                };
                let Ok(ctext) = std::fs::read_to_string(&cpath) else {
                    continue;
                };
                for law in laws_of(&ctext, &caller_fn) {
                    let is_guard = matches!(
                        &law.node,
                        rheo_reason::core_ir::Node::Law(inner) if inner.guard.is_some()
                    );
                    if is_guard && seen.insert(law.key()) {
                        composed_laws.push(law);
                    }
                }
            }
            let law_supported = matches!(
                rheo_reason::core_ir::compare_laws(&answer_laws, &composed_laws, &is_verb),
                rheo_reason::core_ir::ClaimComparison::Supported
            );
            if law_supported && !base_supported && !base_agree {
                law_gain += 1;
                eprintln!(
                    "LAWGAIN {} fn={} cond={:?} answer_laws={} body_laws={} composed_laws={}",
                    answer.cite,
                    node.name,
                    answer.text.chars().take(60).collect::<String>(),
                    answer_laws
                        .iter()
                        .map(|l| l.key())
                        .collect::<Vec<_>>()
                        .join(" | "),
                    body_laws
                        .iter()
                        .map(|l| l.key())
                        .collect::<Vec<_>>()
                        .join(" | "),
                    composed_laws
                        .iter()
                        .map(|l| l.key())
                        .collect::<Vec<_>>()
                        .join(" | ")
                );
            }
        }
    }
    eprintln!(
        "COMP-TOTAL answers_with_pred={total} baseline_agree={baseline} composed_gain={composed} law_gain={law_gain} with_answer_laws={with_answer_laws} law_baseline={law_baseline}"
    );
    assert!(
        total > 0,
        "expected retained answers with readable predicates"
    );
}
