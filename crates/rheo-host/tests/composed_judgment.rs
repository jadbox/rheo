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
    let Some(params) = signature.split('(').nth(1).and_then(|r| r.split(')').next()) else {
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
/// Measured: baseline 14, both compositions gain 0. Composing code
/// text with code text never yields the prose quad the comparator
/// needs; composition must happen at Spec/law level, not text level.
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
    let (mut total, mut baseline, mut composed) = (0usize, 0usize, 0usize);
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
        let params = param_names(&slice);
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
                substituted = substituted.replace(param, &arg.trim().chars().take(48).collect::<String>());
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
    }
    eprintln!("COMP-TOTAL answers_with_pred={total} baseline_agree={baseline} composed_gain={composed}");
    assert!(total > 0, "expected retained answers with readable predicates");
}
