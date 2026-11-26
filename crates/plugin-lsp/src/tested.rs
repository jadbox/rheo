//! Public-function test coverage: source-level call graph.
//!
//! A public function is *tested* when it is reachable in the call graph from a
//! `#[test]` function. The graph is name-based and file-aware: a call resolves
//! to a definition in the same file first, then to a unique workspace
//! definition. An ambiguous call is counted, never silently resolved.

use crate::constants::scan;
use crate::json::Value;
use crate::search;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestedFunction {
    pub file: PathBuf,
    pub name: String,
    pub line: u32,
}

#[derive(Debug, Clone, Default)]
pub struct TestedReport {
    pub functions: usize,
    pub public: Vec<TestedFunction>,
    pub tested: Vec<TestedFunction>,
    pub untested: Vec<TestedFunction>,
    pub ambiguous_calls: usize,
}

impl TestedReport {
    pub fn format_text(&self, policy: &str) -> String {
        let mut out = format!("policy: {policy}\n");
        for function in &self.untested {
            out.push_str(&format!(
                "  untested: {}:{} {}\n",
                function.file.display(),
                function.line,
                function.name
            ));
        }
        out.push_str(&format!(
            "checked {} functions: {} public, {} tested, {} untested, {} ambiguous calls\n",
            self.functions,
            self.public.len(),
            self.tested.len(),
            self.untested.len(),
            self.ambiguous_calls
        ));
        out
    }
}

impl TestedReport {
    pub fn to_json(&self, policy: &str) -> Value {
        Value::object(vec![
            ("policy", Value::string(policy)),
            ("functions", Value::number(self.functions as f64)),
            (
                "public",
                Value::array(self.public.iter().map(function_json).collect()),
            ),
            (
                "tested",
                Value::array(self.tested.iter().map(function_json).collect()),
            ),
            (
                "untested",
                Value::array(self.untested.iter().map(function_json).collect()),
            ),
            (
                "ambiguous_calls",
                Value::number(self.ambiguous_calls as f64),
            ),
        ])
    }
}

fn function_json(function: &TestedFunction) -> Value {
    Value::object(vec![
        ("file", Value::string(function.file.display().to_string())),
        ("name", Value::string(&function.name)),
        ("line", Value::number(function.line as f64)),
    ])
}

struct Definition {
    reference: TestedFunction,
    public: bool,
    test: bool,
    calls: Vec<String>,
}

/// Scan one file; tests and public functions in that file form the graph.
pub fn scan_file(path: &Path, source: &str) -> TestedReport {
    coverage(parse_file(path, source))
}

/// Scan every Rust source file under `root`.
pub fn scan_workspace(root: &Path) -> Result<TestedReport, String> {
    let (files, _) = search::source_files(root, "rs")?;
    let mut definitions = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        definitions.extend(parse_file(&file, &source));
    }
    Ok(coverage(definitions))
}

fn parse_file(path: &Path, source: &str) -> Vec<Definition> {
    let tokens = scan(source);
    let lines: Vec<&str> = source.lines().collect();
    let mut definitions = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        if tokens[index].text != "fn" {
            index += 1;
            continue;
        }
        let Some(name_token) = tokens.get(index + 1).filter(|token| is_ident(&token.text)) else {
            index += 1;
            continue;
        };
        let name = name_token.text.clone();
        let line = name_token.line;
        let public = is_public(&tokens, index);
        let test = (line.saturating_sub(2)..=line).any(|line_number| {
            lines
                .get(line_number.saturating_sub(1) as usize)
                .is_some_and(|line| line.contains("#[test]"))
        });
        let mut cursor = index + 1;
        while cursor < tokens.len() && tokens[cursor].text != "{" && tokens[cursor].text != ";" {
            cursor += 1;
        }
        if tokens.get(cursor).map(|token| token.text.as_str()) != Some("{") {
            index += 1;
            continue;
        }
        let body_start = cursor;
        let mut depth = 0i32;
        while cursor < tokens.len() {
            match tokens[cursor].text.as_str() {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
        let body_end = cursor.min(tokens.len().saturating_sub(1));
        definitions.push(Definition {
            reference: TestedFunction {
                file: path.to_path_buf(),
                name,
                line,
            },
            public,
            test,
            calls: calls(&tokens[body_start..=body_end]),
        });
        index = cursor + 1;
    }
    definitions
}

fn is_public(tokens: &[crate::constants::Token], fn_index: usize) -> bool {
    let mut index = fn_index;
    while index > 0 {
        index -= 1;
        match tokens[index].text.as_str() {
            "pub" => {
                return !tokens.get(index + 1).is_some_and(|token| token.text == "(");
            }
            ";" | "{" | "}" => return false,
            _ => {}
        }
    }
    false
}

fn calls(tokens: &[crate::constants::Token]) -> Vec<String> {
    let mut out = Vec::new();
    for index in 1..tokens.len() {
        if tokens[index].text != "(" {
            continue;
        }
        let callee = &tokens[index - 1].text;
        if !is_ident(callee)
            || matches!(
                callee.as_str(),
                "if" | "for" | "while" | "match" | "return" | "fn" | "in" | "as" | "loop" | "move"
            )
        {
            continue;
        }
        out.push(callee.clone());
    }
    out.sort();
    out.dedup();
    out
}

fn coverage(definitions: Vec<Definition>) -> TestedReport {
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, definition) in definitions.iter().enumerate() {
        by_name
            .entry(definition.reference.name.as_str())
            .or_default()
            .push(index);
    }
    let mut reachable: BTreeSet<usize> = BTreeSet::new();
    let mut queue: VecDeque<usize> = definitions
        .iter()
        .enumerate()
        .filter(|(_, definition)| definition.test)
        .map(|(index, _)| index)
        .collect();
    let mut ambiguous_calls = 0usize;
    while let Some(index) = queue.pop_front() {
        if !reachable.insert(index) {
            continue;
        }
        let file = &definitions[index].reference.file;
        for call in &definitions[index].calls {
            let Some(targets) = by_name.get(call.as_str()) else {
                continue;
            };
            let same_file: Vec<usize> = targets
                .iter()
                .copied()
                .filter(|&target| definitions[target].reference.file == *file)
                .collect();
            let resolved: Vec<usize> = if !same_file.is_empty() {
                same_file
            } else if targets.len() == 1 {
                targets.clone()
            } else {
                // A bare name with several cross-file definitions cannot be
                // attributed; refuse the edge instead of marking a function
                // tested by coincidence.
                ambiguous_calls += 1;
                continue;
            };
            for target in resolved {
                if !reachable.contains(&target) {
                    queue.push_back(target);
                }
            }
        }
    }
    let mut public = Vec::new();
    let mut tested = Vec::new();
    let mut untested = Vec::new();
    for (index, definition) in definitions.iter().enumerate() {
        if !definition.public || definition.test {
            continue;
        }
        public.push(definition.reference.clone());
        if reachable.contains(&index) {
            tested.push(definition.reference.clone());
        } else {
            untested.push(definition.reference.clone());
        }
    }
    public.sort();
    tested.sort();
    untested.sort();
    TestedReport {
        functions: definitions.len(),
        public,
        tested,
        untested,
        ambiguous_calls,
    }
}

fn is_ident(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some(c) if c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_continued_string_does_not_shift_line_numbers() {
        let source = "const A: &str = \"one \\\n two\";\n\npub fn real() {}\n";
        let report = scan_file(Path::new("x.rs"), source);
        assert_eq!(report.public.len(), 1);
        assert_eq!(report.public[0].line, 4);
    }

    #[test]
    fn a_function_named_ok_is_not_skipped_as_a_constructor() {
        let source = "pub fn ok() -> bool { true }\n\n#[test]\nfn checks() { assert!(ok()); }\n";
        let report = scan_file(Path::new("x.rs"), source);
        assert_eq!(report.tested.len(), 1, "{report:?}");
        assert!(report.untested.is_empty(), "{report:?}");
    }

    #[test]
    fn a_report_projects_text_and_json() {
        let report = TestedReport {
            functions: 2,
            public: Vec::new(),
            tested: Vec::new(),
            untested: vec![TestedFunction {
                file: std::path::PathBuf::from("src/lib.rs"),
                name: "f".to_string(),
                line: 3,
            }],
            ambiguous_calls: 1,
        };
        let text = report.format_text("policy");
        assert!(text.contains("policy: policy"), "{text}");
        assert!(text.contains("untested: src/lib.rs:3 f"), "{text}");
        let json = report.to_json("policy");
        assert_eq!(json.get("functions").and_then(Value::as_f64), Some(2.0));
        assert_eq!(json.get("ambiguous_calls").and_then(Value::as_i64), Some(1));
    }

    #[test]
    fn a_call_under_a_logical_not_is_not_a_macro() {
        let source = "pub fn git_commit() -> bool { true }\n\n#[test]\nfn checks() { assert!(!git_commit()); }\n";
        let report = scan_file(Path::new("x.rs"), source);
        assert_eq!(report.tested.len(), 1, "{report:?}");
    }
}
