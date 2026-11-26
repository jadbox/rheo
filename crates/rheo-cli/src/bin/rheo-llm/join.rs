//! Cross-domain join: a named quantity in a document against a Rust constant,
//! through a declared map.
//!
//! The map is the whole authority: `term<TAB>SYMBOL`. A term with no entry is
//! refused; a symbol with no constant is reported; a constant whose value is an
//! expression is `opaque`, never guessed. Values are canonical text, the same
//! shape both extractors produce.

use plugin_lsp::{ConstItem, extract_constants};
use rheo_read::quantities::{QuantityClaim, quantity_claims};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str =
    "usage: rheo-llm join <document> --constants <file.rs> --map <file.tsv> [--json]

A quantity in the document is joined to a Rust constant through the declared
map. The map is `term<TAB>SYMBOL`, one per line; an unmapped term refuses.
Exit: 0 agree, 1 missing/refused, 2 contradiction.";

struct Pair {
    claim: QuantityClaim,
    item: ConstItem,
}

struct Report {
    agree: Vec<Pair>,
    contradict: Vec<Pair>,
    missing: Vec<(QuantityClaim, String)>,
    unmapped: Vec<QuantityClaim>,
    opaque: Vec<ConstItem>,
    ambiguous: Vec<(QuantityClaim, String, usize)>,
    mapped: usize,
    constants: usize,
}

pub(crate) fn join_command(args: &[String]) -> Result<ExitCode, String> {
    let mut doc: Option<String> = None;
    let mut constants: Option<String> = None;
    let mut map_path: Option<String> = None;
    let mut json_mode = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            "--constants" => {
                constants = args.get(index + 1).cloned();
                index += 2;
            }
            "--map" => {
                map_path = args.get(index + 1).cloned();
                index += 2;
            }
            "--json" => {
                json_mode = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if doc.is_some() {
                    return Err("`join` accepts one document".to_string());
                }
                doc = Some(value.to_string());
                index += 1;
            }
        }
    }
    let doc = doc.ok_or_else(|| "`join` requires a document".to_string())?;
    let constants =
        constants.ok_or_else(|| "`join` requires `--constants <file.rs>`".to_string())?;
    let map_path = map_path.ok_or_else(|| "`join` requires `--map <file.tsv>`".to_string())?;

    let text = fs::read_to_string(&doc).map_err(|error| format!("{doc}: {error}"))?;
    let source = fs::read_to_string(&constants).map_err(|error| format!("{constants}: {error}"))?;
    let map = load_map(Path::new(&map_path))?;
    if map.is_empty() {
        return Err(format!("{map_path}: empty map"));
    }
    let claims = quantity_claims(&text);
    let items = extract_constants(&source, Path::new(&constants));
    let report = join(&claims, &items, &map);

    let exit = if !report.contradict.is_empty() {
        2
    } else if !report.missing.is_empty()
        || !report.unmapped.is_empty()
        || !report.opaque.is_empty()
        || !report.ambiguous.is_empty()
    {
        1
    } else {
        0
    };
    if json_mode {
        let value = to_json(&report, &doc, &constants, &map_path);
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
        );
    } else {
        print!("{}", format_text(&report, &doc, &constants));
    }
    Ok(ExitCode::from(exit))
}

fn load_map(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut map = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (term, symbol) = line.split_once('\t').ok_or_else(|| {
            format!(
                "{}:{}: expected `term<TAB>SYMBOL`",
                path.display(),
                index + 1
            )
        })?;
        let term = normalize_term(term);
        let symbol = symbol.trim();
        if term.is_empty() || symbol.is_empty() {
            return Err(format!(
                "{}:{}: empty term or symbol",
                path.display(),
                index + 1
            ));
        }
        if let Some(existing) = map.insert(term.clone(), symbol.to_string())
            && existing != symbol
        {
            return Err(format!(
                "{}:{}: `{term}` maps to both `{existing}` and `{symbol}`",
                path.display(),
                index + 1
            ));
        }
    }
    Ok(map)
}

fn normalize_term(term: &str) -> String {
    term.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn join(claims: &[QuantityClaim], items: &[ConstItem], map: &BTreeMap<String, String>) -> Report {
    let mut report = Report {
        agree: Vec::new(),
        contradict: Vec::new(),
        missing: Vec::new(),
        unmapped: Vec::new(),
        opaque: Vec::new(),
        ambiguous: Vec::new(),
        mapped: map.len(),
        constants: items.len(),
    };
    let mut used_symbols: BTreeSet<String> = BTreeSet::new();
    for claim in claims {
        let Some(symbol) = map.get(&claim.term) else {
            report.unmapped.push(claim.clone());
            continue;
        };
        used_symbols.insert(symbol.clone());
        let matches: Vec<&ConstItem> = items.iter().filter(|item| &item.name == symbol).collect();
        match matches.as_slice() {
            [] => report.missing.push((claim.clone(), symbol.clone())),
            [item] if item.opaque => report.opaque.push((*item).clone()),
            [item] if item.value == claim.value => report.agree.push(Pair {
                claim: claim.clone(),
                item: (*item).clone(),
            }),
            [item] => report.contradict.push(Pair {
                claim: claim.clone(),
                item: (*item).clone(),
            }),
            many => report
                .ambiguous
                .push((claim.clone(), symbol.clone(), many.len())),
        }
    }
    // A mapped symbol with no constant is a missing declaration too.
    for (term, symbol) in map {
        if !used_symbols.contains(symbol) && !items.iter().any(|item| &item.name == symbol) {
            let claim = QuantityClaim {
                term: term.clone(),
                value: String::new(),
                page: 0,
                sentence: String::new(),
            };
            report.missing.push((claim, symbol.clone()));
        }
    }
    report
}

fn pair_json(pair: &Pair) -> Value {
    json!({
        "term": pair.claim.term,
        "prose_value": pair.claim.value,
        "page": pair.claim.page,
        "sentence": pair.claim.sentence,
        "symbol": pair.item.name,
        "file": pair.item.file.display().to_string(),
        "line": pair.item.line,
        "code_value": pair.item.value,
    })
}

fn to_json(report: &Report, doc: &str, constants: &str, map: &str) -> Value {
    let agree: Vec<Value> = report.agree.iter().map(pair_json).collect();
    let contradict: Vec<Value> = report.contradict.iter().map(pair_json).collect();
    let missing: Vec<Value> = report
        .missing
        .iter()
        .map(|(claim, symbol)| {
            json!({
                "term": claim.term,
                "symbol": symbol,
                "page": claim.page,
                "sentence": claim.sentence,
            })
        })
        .collect();
    let unmapped: Vec<Value> = report
        .unmapped
        .iter()
        .map(|claim| {
            json!({
                "term": claim.term,
                "value": claim.value,
                "page": claim.page,
                "sentence": claim.sentence,
            })
        })
        .collect();
    let opaque: Vec<Value> = report
        .opaque
        .iter()
        .map(|item| {
            json!({
                "symbol": item.name,
                "file": item.file.display().to_string(),
                "line": item.line,
            })
        })
        .collect();
    let ambiguous: Vec<Value> = report
        .ambiguous
        .iter()
        .map(|(claim, symbol, count)| {
            json!({
                "term": claim.term,
                "symbol": symbol,
                "count": count,
            })
        })
        .collect();
    let used = report.agree.len() + report.contradict.len();
    json!({
        "document": doc,
        "constants": constants,
        "map": map,
        "agree": agree,
        "contradict": contradict,
        "missing_code": missing,
        "unmapped": unmapped,
        "opaque": opaque,
        "ambiguous": ambiguous,
        "coverage": {
            "mapped_terms": report.mapped,
            "used": used,
            "constants": report.constants,
        },
    })
}

fn format_text(report: &Report, doc: &str, constants: &str) -> String {
    let mut out = format!("join: {doc} ↔ {constants}\n");
    for pair in &report.agree {
        out.push_str(&format!(
            "  agree: {} = {}  [p{} \"{}\"] ↔ {}:{} {} = {}\n",
            pair.claim.term,
            pair.claim.value,
            pair.claim.page,
            pair.claim.sentence,
            pair.item.file.display(),
            pair.item.line,
            pair.item.name,
            pair.item.value
        ));
    }
    for pair in &report.contradict {
        out.push_str(&format!(
            "  contradict: {} = {} vs {}  [p{} \"{}\"] ↔ {}:{} {}\n",
            pair.claim.term,
            pair.claim.value,
            pair.item.value,
            pair.claim.page,
            pair.claim.sentence,
            pair.item.file.display(),
            pair.item.line,
            pair.item.name
        ));
    }
    for (claim, symbol) in &report.missing {
        out.push_str(&format!(
            "  missing: `{}` -> `{}` (no constant)\n",
            claim.term, symbol
        ));
    }
    for claim in &report.unmapped {
        out.push_str(&format!(
            "  unmapped: `{}` = {} [p{} \"{}\"]\n",
            claim.term, claim.value, claim.page, claim.sentence
        ));
    }
    for item in &report.opaque {
        out.push_str(&format!(
            "  opaque: {} ({}:{})\n",
            item.name,
            item.file.display(),
            item.line
        ));
    }
    for (claim, symbol, count) in &report.ambiguous {
        out.push_str(&format!(
            "  ambiguous: `{}` -> `{}` matches {count} constants\n",
            claim.term, symbol
        ));
    }
    let used = report.agree.len() + report.contradict.len();
    out.push_str(&format!(
        "coverage: {used}/{} mapped terms used; {} constants\n",
        report.mapped, report.constants
    ));
    out
}
