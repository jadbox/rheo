//! Cross-domain join: a named quantity in a document against a Rust constant,
//! through a declared map.
//!
//! The map is the whole authority: `term<TAB>SYMBOL`. A term with no entry is
//! refused; a symbol with no constant is reported; a constant whose value is an
//! expression is `opaque`, never guessed. Values are canonical text, the same
//! shape both extractors produce.
//!
//! This module is the one join law shared by the CLI and the service.

use plugin_lsp::{ConstItem, extract_constants};
use rheo_read::quantities::{QuantityClaim, quantity_claims};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct JoinMap {
    entries: BTreeMap<String, String>,
}

impl JoinMap {
    pub fn parse(text: &str, label: &str) -> Result<Self, String> {
        let mut entries = BTreeMap::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (term, symbol) = line
                .split_once('\t')
                .ok_or_else(|| format!("{label}:{}: expected `term<TAB>SYMBOL`", index + 1))?;
            let term = normalize_term(term);
            let symbol = symbol.trim();
            if term.is_empty() || symbol.is_empty() {
                return Err(format!("{label}:{}: empty term or symbol", index + 1));
            }
            if let Some(existing) = entries.insert(term.clone(), symbol.to_string())
                && existing != symbol
            {
                return Err(format!(
                    "{label}:{}: `{term}` maps to both `{existing}` and `{symbol}`",
                    index + 1
                ));
            }
        }
        Ok(Self { entries })
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::parse(&text, &path.display().to_string())
    }

    pub fn get(&self, term: &str) -> Option<&str> {
        self.entries.get(term).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = (&String, &String)> {
        self.entries.iter()
    }
}

#[derive(Debug, Clone)]
pub struct Pair {
    pub claim: QuantityClaim,
    pub item: ConstItem,
}

#[derive(Debug, Clone, Default)]
pub struct JoinReport {
    pub agree: Vec<Pair>,
    pub contradict: Vec<Pair>,
    pub missing: Vec<(QuantityClaim, String)>,
    pub unmapped: Vec<QuantityClaim>,
    pub opaque: Vec<ConstItem>,
    pub ambiguous: Vec<(QuantityClaim, String, usize)>,
    pub mapped: usize,
    pub constants: usize,
}

impl JoinReport {
    /// 0 clean, 1 missing/unmapped/opaque/ambiguous, 2 contradiction.
    pub fn exit_code(&self) -> u8 {
        if !self.contradict.is_empty() {
            2
        } else if !self.missing.is_empty()
            || !self.unmapped.is_empty()
            || !self.opaque.is_empty()
            || !self.ambiguous.is_empty()
        {
            1
        } else {
            0
        }
    }

    pub fn to_json(&self, document: &str, constants: &str, map: &str) -> Value {
        let agree: Vec<Value> = self.agree.iter().map(pair_json).collect();
        let contradict: Vec<Value> = self.contradict.iter().map(pair_json).collect();
        let missing: Vec<Value> = self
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
        let unmapped: Vec<Value> = self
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
        let opaque: Vec<Value> = self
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
        let ambiguous: Vec<Value> = self
            .ambiguous
            .iter()
            .map(|(claim, symbol, count)| {
                json!({"term": claim.term, "symbol": symbol, "count": count})
            })
            .collect();
        let used = self.agree.len() + self.contradict.len();
        json!({
            "document": document,
            "constants": constants,
            "map": map,
            "agree": agree,
            "contradict": contradict,
            "missing_code": missing,
            "unmapped": unmapped,
            "opaque": opaque,
            "ambiguous": ambiguous,
            "coverage": {
                "mapped_terms": self.mapped,
                "used": used,
                "constants": self.constants,
            },
        })
    }

    pub fn format_text(&self, document: &str, constants: &str) -> String {
        let mut out = format!("join: {document} ↔ {constants}\n");
        for pair in &self.agree {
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
        for pair in &self.contradict {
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
        for (claim, symbol) in &self.missing {
            out.push_str(&format!(
                "  missing: `{}` -> `{}` (no constant)\n",
                claim.term, symbol
            ));
        }
        for claim in &self.unmapped {
            out.push_str(&format!(
                "  unmapped: `{}` = {} [p{} \"{}\"]\n",
                claim.term, claim.value, claim.page, claim.sentence
            ));
        }
        for item in &self.opaque {
            out.push_str(&format!(
                "  opaque: {} ({}:{})\n",
                item.name,
                item.file.display(),
                item.line
            ));
        }
        for (claim, symbol, count) in &self.ambiguous {
            out.push_str(&format!(
                "  ambiguous: `{}` -> `{}` matches {count} constants\n",
                claim.term, symbol
            ));
        }
        let used = self.agree.len() + self.contradict.len();
        out.push_str(&format!(
            "coverage: {used}/{} mapped terms used; {} constants\n",
            self.mapped, self.constants
        ));
        out
    }
}

pub fn join_quantities(claims: &[QuantityClaim], items: &[ConstItem], map: &JoinMap) -> JoinReport {
    let mut report = JoinReport {
        mapped: map.len(),
        constants: items.len(),
        ..JoinReport::default()
    };
    let mut used_symbols: BTreeSet<String> = BTreeSet::new();
    for claim in claims {
        let Some(symbol) = map.get(&claim.term) else {
            report.unmapped.push(claim.clone());
            continue;
        };
        used_symbols.insert(symbol.to_string());
        let matches: Vec<&ConstItem> = items.iter().filter(|item| item.name == symbol).collect();
        match matches.as_slice() {
            [] => report.missing.push((claim.clone(), symbol.to_string())),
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
                .push((claim.clone(), symbol.to_string(), many.len())),
        }
    }
    // A mapped symbol with no constant is a missing declaration too.
    for (term, symbol) in map.entries() {
        if !used_symbols.contains(symbol) && !items.iter().any(|item| &item.name == symbol) {
            report.missing.push((
                QuantityClaim {
                    term: term.clone(),
                    value: String::new(),
                    page: 0,
                    sentence: String::new(),
                },
                symbol.clone(),
            ));
        }
    }
    report
}

/// Read the document, constants, and map from disk and join them.
pub fn join_files(
    document: &Path,
    constants: &Path,
    map_path: &Path,
) -> Result<(JoinReport, String, String), String> {
    let text =
        fs::read_to_string(document).map_err(|error| format!("{}: {error}", document.display()))?;
    let source = fs::read_to_string(constants)
        .map_err(|error| format!("{}: {error}", constants.display()))?;
    let map = JoinMap::load(map_path)?;
    if map.is_empty() {
        return Err(format!("{}: empty map", map_path.display()));
    }
    let claims = quantity_claims(&text);
    let items = extract_constants(&source, constants);
    Ok((join_quantities(&claims, &items, &map), text, source))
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

fn normalize_term(term: &str) -> String {
    term.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim(term: &str, value: &str) -> QuantityClaim {
        QuantityClaim {
            term: term.to_string(),
            value: value.to_string(),
            page: 1,
            sentence: format!("The {term} is {value}."),
        }
    }

    fn item(name: &str, value: &str, line: u32) -> ConstItem {
        ConstItem {
            name: name.to_string(),
            value: value.to_string(),
            file: Path::new("consts.rs").to_path_buf(),
            line,
            opaque: false,
        }
    }

    #[test]
    fn agree_contradict_and_refuse() {
        let map = JoinMap::parse(
            "retry budget\tRETRY_BUDGET\ntimeout\tTIMEOUT\nlimit\tLIMIT\nport\tPORT\n",
            "map",
        )
        .unwrap();
        let claims = vec![
            claim("retry budget", "3"),
            claim("timeout", "30"),
            claim("limit", "4"),
            claim("latency", "5"),
        ];
        let items = vec![
            item("RETRY_BUDGET", "3", 1),
            item("TIMEOUT", "60", 2),
            ConstItem {
                opaque: true,
                ..item("LIMIT", "2", 3)
            },
        ];
        let report = join_quantities(&claims, &items, &map);
        assert_eq!(report.agree.len(), 1);
        assert_eq!(report.contradict.len(), 1);
        assert_eq!(report.unmapped.len(), 1); // latency
        assert_eq!(report.opaque.len(), 1); // LIMIT
        assert_eq!(report.missing.len(), 1); // port -> PORT, declared but absent
        assert_eq!(report.exit_code(), 2);
    }

    #[test]
    fn a_conflicting_map_is_refused() {
        assert!(JoinMap::parse("term\tA\nterm\tB\n", "map").is_err());
    }

    #[test]
    fn report_json_and_text_cite_both_sides() {
        let map = JoinMap::parse("retry budget\tRETRY_BUDGET\n", "map").unwrap();
        let claims = vec![claim("retry budget", "3")];
        let items = vec![item("RETRY_BUDGET", "3", 1)];
        let report = join_quantities(&claims, &items, &map);
        let json = report.to_json("doc.txt", "consts.rs", "map.tsv");
        assert_eq!(json["agree"][0]["term"], "retry budget");
        assert_eq!(json["agree"][0]["code_value"], "3");
        let text = report.format_text("doc.txt", "consts.rs");
        assert!(text.contains("agree: retry budget = 3"), "{text}");
        assert!(text.contains("consts.rs:1"), "{text}");
    }
}
