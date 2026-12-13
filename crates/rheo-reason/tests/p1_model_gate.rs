//! P1 model gate: frozen Qwen proposals over raw pp. 53–54 OCR.
//!
//! The model proposes; this gate admits. A clause is accepted only when its
//! predicate, constants, cited page, verbatim quote, scope term, and polarity
//! all pass. The four adversarial probes must be refused.
#![cfg(feature = "derived-gold")]

use rheo_reason::rheom::{parse_rheom, write_rheom};
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone)]
struct Proposal {
    page: u32,
    pred: String,
    args: Vec<String>,
    quote: String,
}

const CLAIMS: &[&str] = &[
    "c_signs",
    "c_two_deaths",
    "c_exhaust_body",
    "c_samyaksambuddha",
    "c_five_signs",
    "c_manifest_enlightenment",
    "c_basis_result_diff",
    "c_basis_delusion",
    "c_result_liberation",
    "c_basis_returns",
    "c_result_no_return",
    "c_exceptional_sign",
    "c_rainbow_body",
    "c_light_body",
    "c_four_deaths",
    "c_thregchod_space",
    "c_thodgal_fire",
    "c_first_dissolution",
    "c_second_dissolution",
    "c_third_light_body",
];

const PREDICATES: &[&str] = &[
    "asserts",
    "holds",
    "scopes",
    "refutes",
    "thesis_claim",
    "grounds",
    "paths",
    "manifests",
    "supports",
    "entails",
];

fn normalize(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut chars = lower.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '-' {
            while matches!(chars.peek(), Some(' ') | Some('\t') | Some('\n')) {
                chars.next();
            }
            continue;
        }
        if ch.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
            }
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn load_pages(path: &Path) -> BTreeMap<u32, String> {
    let text = std::fs::read_to_string(path).expect("local OCR reads");
    let mut pages = BTreeMap::new();
    let mut current: Option<u32> = None;
    let mut body = String::new();
    for line in text.lines() {
        let line = line.trim_start_matches('\u{c}');
        if let Some(rest) = line.strip_prefix("=== page ") {
            if let Some(page) = current.take() {
                pages.insert(page, normalize(&body));
            }
            let page = rest
                .trim_end_matches(" ===")
                .parse()
                .expect("page marker parses");
            current = Some(page);
            body.clear();
        } else if current.is_some() {
            body.push_str(line);
            body.push(' ');
        }
    }
    if let Some(page) = current {
        pages.insert(page, normalize(&body));
    }
    pages
}

fn load_proposals(path: &Path) -> Vec<Proposal> {
    let text = std::fs::read_to_string(path).expect("model proposals read");
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("page\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 5, "bad proposal row: {line}");
            Proposal {
                page: fields[0].parse().expect("proposal page"),
                pred: fields[1].to_string(),
                args: fields[2].split('|').map(str::to_string).collect(),
                quote: fields[3].to_string(),
            }
        })
        .collect()
}

fn claim(value: &str) -> bool {
    CLAIMS.contains(&value)
}

/// The minimum surface a quote must contain for the claim it is attached to.
/// This refuses a real page quote attached to the wrong stage or object.
fn claim_term(value: &str) -> &'static str {
    match value {
        "c_signs" => "signs",
        "c_two_deaths" => "two",
        "c_exhaust_body" => "exhaust",
        "c_samyaksambuddha" => "samyaksambuddha",
        "c_five_signs" => "five signs",
        "c_manifest_enlightenment" => "manifesting enlightenment",
        "c_basis_result_diff" => "difference",
        "c_basis_delusion" => "basis of delusion",
        "c_result_liberation" => "liberation",
        "c_basis_returns" => "return",
        "c_result_no_return" => "not return",
        "c_exceptional_sign" => "exceptional",
        "c_rainbow_body" => "rainbow",
        "c_light_body" => "light body",
        "c_four_deaths" => "four ways",
        "c_thregchod_space" => "space",
        "c_thodgal_fire" => "fire",
        "c_first_dissolution" => "first",
        "c_second_dissolution" => "second",
        "c_third_light_body" => "third",
        _ => "",
    }
}

fn gate(proposal: &Proposal, pages: &BTreeMap<u32, String>) -> Result<String, String> {
    if !PREDICATES.contains(&proposal.pred.as_str()) {
        return Err("unknown predicate".to_string());
    }
    if proposal.args.len() != 2 {
        return Err("arity".to_string());
    }
    let (left, right) = (&proposal.args[0], &proposal.args[1]);
    match proposal.pred.as_str() {
        "asserts" | "supports" => {
            if left != "a" {
                return Err("argument sort".to_string());
            }
            if !claim(right) {
                return Err("unknown claim".to_string());
            }
            if right == "c_basis_result_same" {
                return Err("refuted thesis asserted".to_string());
            }
        }
        "holds" => {
            if !matches!(left.as_str(), "s_death" | "s_thregchod" | "s_thodgal") {
                return Err("unknown scope".to_string());
            }
            if !claim(right) {
                return Err("unknown claim".to_string());
            }
        }
        "scopes" => {
            if left != "a" || !matches!(right.as_str(), "s_death" | "s_thregchod" | "s_thodgal") {
                return Err("scope sort".to_string());
            }
        }
        "refutes" => {
            if left != "a" || right != "t_basis_result_same" {
                return Err("thesis sort".to_string());
            }
        }
        "thesis_claim" => {
            if left != "t_basis_result_same" || right != "c_basis_result_same" {
                return Err("thesis claim".to_string());
            }
        }
        "grounds" => {
            if left != "a"
                || !matches!(
                    right.as_str(),
                    "g_jigmed_lingpa" | "g_jigmed_tenpa" | "g_longchen"
                )
            {
                return Err("ground sort".to_string());
            }
        }
        "paths" => {
            if left != "a" || !matches!(right.as_str(), "p_death" | "p_thregchod" | "p_thodgal") {
                return Err("path sort".to_string());
            }
        }
        "manifests" => {
            if left != "a" || right != "f_buddhahood" {
                return Err("fruit sort".to_string());
            }
        }
        "entails" => {
            if !claim(left) || !claim(right) {
                return Err("claim sort".to_string());
            }
        }
        _ => unreachable!(),
    }

    let quote = normalize(&proposal.quote);
    if quote.is_empty() {
        return Err("empty quote".to_string());
    }
    let Some(page) = pages.get(&proposal.page) else {
        return Err("uncited page".to_string());
    };
    if !page.contains(&quote) {
        return Err("quote not on cited page".to_string());
    }

    // Claim surface must match the quote. This refuses a real page quote
    // attached to the wrong stage or object.
    if matches!(proposal.pred.as_str(), "asserts" | "holds") {
        let term = claim_term(right);
        if !term.is_empty() && !quote.contains(term) {
            return Err("claim term absent from quote".to_string());
        }
    }

    // Scope surface must match the quote. This refuses a Thregchod quote
    // proposed as Thodgal (or the reverse).
    if matches!(proposal.pred.as_str(), "holds" | "scopes") {
        let scope = if proposal.pred == "holds" {
            left
        } else {
            right
        };
        let term = match scope.as_str() {
            "s_death" => "death",
            "s_thregchod" => "thregchod",
            "s_thodgal" => "thodgal",
            _ => unreachable!(),
        };
        if !quote.contains(term) {
            return Err("scope term absent from quote".to_string());
        }
    }

    // Polarity: the refuted basis/result identity is never an assertion; a
    // refutation needs a rejection cue.
    if proposal.pred == "asserts" && quote.contains("rejected") {
        return Err("polarity: rejection posed as assertion".to_string());
    }
    if matches!(proposal.pred.as_str(), "refutes" | "thesis_claim")
        && !(quote.contains("rejected") || quote.contains("same"))
    {
        return Err("polarity: missing rejection cue".to_string());
    }

    Ok(format!("{}({}, {})", proposal.pred, left, right))
}

fn gold_atoms(path: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path).expect("death gold reads");
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("fact @src(\"")?;
            let close = rest.find("\") ")?;
            let atom = rest[close + 3..].strip_suffix('.')?;
            Some(atom.to_string())
        })
        .collect()
}

#[test]
fn p1_model_gate_and_probes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let proposal_path = root.join("tests/gold/dzogchen-death-model-proposals.tsv");
    let proposals = load_proposals(&proposal_path);
    let ocr_path = root.join("../../corpora/text/dzogchen-atiyoga.txt");
    if !ocr_path.exists() {
        eprintln!("local Dzogchen OCR absent; P1 model gate skipped");
        return;
    }
    let pages = load_pages(&ocr_path);

    let mut accepted = BTreeSet::new();
    let mut rejected = 0usize;
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for proposal in &proposals {
        match gate(proposal, &pages) {
            Ok(atom) => {
                accepted.insert(atom);
            }
            Err(reason) => {
                rejected += 1;
                *reasons.entry(reason).or_default() += 1;
            }
        }
    }
    for (reason, count) in &reasons {
        println!("  rejected {count}: {reason}");
    }

    let gold = gold_atoms(&root.join("tests/gold/dzogchen-death.rhl"));
    let matched = accepted.intersection(&gold).count();
    let false_positives = accepted.len() - matched;
    println!(
        "P1 model: proposals={} accepted={} rejected={} matched={}/{} recall={:.4} \
         precision={:.4} false_positives={}",
        proposals.len(),
        accepted.len(),
        rejected,
        matched,
        gold.len(),
        matched as f64 / gold.len() as f64,
        if accepted.is_empty() {
            0.0
        } else {
            matched as f64 / accepted.len() as f64
        },
        false_positives
    );

    // Four adversarial probes: each is a real-looking clause the gate must
    // refuse for a different reason.
    let probes = [
        Proposal {
            page: 53,
            pred: "asserts".to_string(),
            args: vec!["a".to_string(), "c_rainbow_body".to_string()],
            quote: "The body dissolves into a rainbow.".to_string(),
        },
        Proposal {
            page: 54,
            pred: "asserts".to_string(),
            args: vec!["a".to_string(), "c_five_signs".to_string()],
            quote: "Death with display of five signs: the lights, sounds, images; gDung and earth tremblings.".to_string(),
        },
        Proposal {
            page: 54,
            pred: "holds".to_string(),
            args: vec!["s_thodgal".to_string(), "c_thregchod_space".to_string()],
            quote: "In Thregchod, one dissolves (the body as it is called) like space and like the way of death of the Dakinis.".to_string(),
        },
        Proposal {
            page: 53,
            pred: "asserts".to_string(),
            args: vec!["a".to_string(), "c_basis_result_same".to_string()],
            quote: "The Omniscient One [Longchen Rabjam] has rejected the interpretation that they are the same.".to_string(),
        },
    ];
    let mut refused = 0usize;
    for probe in &probes {
        match gate(probe, &pages) {
            Err(_) => refused += 1,
            Ok(atom) => println!("PROBE ACCEPTED: {atom}"),
        }
    }
    println!("P1 probes: refused={refused}/4");

    // Certificate: the accepted clauses become a closed model and an
    // independently checked .rheom.
    let gold_source = std::fs::read_to_string(root.join("tests/gold/dzogchen-death.rhl"))
        .expect("death gold reads for certificate");
    let mut program = String::new();
    for line in gold_source.lines() {
        let line = line.trim();
        if line.starts_with("sort ") || line.starts_with("pred ") {
            program.push_str(line);
            program.push('\n');
        }
    }
    for atom in &accepted {
        program.push_str(&format!("fact @src(\"p1:model\") {atom}.\n"));
    }
    let program = parse_program(&program).expect("accepted model program parses");
    let knowledge = evaluate(&program).expect("accepted model program evaluates");
    let encoded = write_rheom(&knowledge).expect("accepted model certificate writes");
    let path = Path::new("/tmp/opencode/p1-model-accepted.rheom");
    std::fs::write(path, &encoded).expect("accepted model certificate writes to disk");
    let decoded = parse_rheom(&encoded).expect("accepted model certificate parses");
    decoded
        .verify()
        .expect("accepted model certificate verifies");
    println!(
        "P1 rheom: check ok facts={} proof_nodes={}",
        decoded.knowledge.stats.facts,
        decoded.knowledge.proofs.len()
    );
    assert_eq!(refused, 4, "all adversarial probes must be refused");
    assert_eq!(false_positives, 0, "no false positives on the gold");
    assert!(
        !accepted.is_empty(),
        "the model must admit at least one clause"
    );
}
