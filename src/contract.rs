//! Documented contracts checked against the declaration and body.
//!
//! Two laws, both exact and refusal-first:
//!
//! - `# Safety` in the doc means the function must be `unsafe fn`.
//! - `# Panics` in the doc means the body must contain a panic site. When the
//!   body has no site but calls another function, the panic may live in the
//!   callee, so the check refuses rather than claiming a violation.
//!
//! The body scan is lexical: comments, strings, raw strings, and char literals
//! are skipped; a body that cannot be delimited refuses.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contract {
    pub panics: bool,
    pub safety: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyFacts {
    pub unsafe_fn: bool,
    pub panic_site: bool,
    /// Calls in the body (excluding macros); a callee may panic.
    pub calls: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Satisfied,
    Violated {
        law: &'static str,
        doc_span: String,
        source_span: String,
    },
    Refused(String),
}

/// Read the contract sections from a doc block.
pub fn contract_from_doc(text: &str) -> Contract {
    let flat = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    Contract {
        panics: lines
            .iter()
            .any(|line| line.eq_ignore_ascii_case("# panics"))
            || flat.contains("panics if")
            || flat.contains("panics when"),
        safety: safety_contract(&lines),
    }
}

/// An exact `# Safety` heading is a caller contract only when its section
/// states an obligation. `# Safety Note` is informational; so is "this method
/// by itself is safe". `must`, UB, a valid pointer, or the caller is a
/// contract.
fn safety_contract(lines: &[&str]) -> bool {
    let mut exact = false;
    let mut collecting = false;
    let mut section = String::new();
    for line in lines {
        let lower = line.to_lowercase();
        if lower.starts_with('#') {
            collecting = lower == "# safety";
            exact |= collecting;
            continue;
        }
        if collecting {
            section.push_str(&lower);
            section.push(' ');
        }
    }
    exact
        && (section.contains("must")
            || section.contains("undefined behavior")
            || section.contains("valid pointer")
            || section.contains("caller"))
}

/// Read the declaration/// Read the declaration and body facts for `name`.
pub fn body_facts(source: &str, name: &str) -> Option<(BodyFacts, usize)> {
    let needle = format!("fn {name}");
    let at = source.find(&needle)?;
    let line = source[..at].matches('\n').count() + 1;
    let open = source[at..].find('{')? + at;
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let header = &source[line_start..open];
    let unsafe_fn = header.contains("unsafe fn");
    let close = matching_brace(source, open)?;
    let body = &source[open + 1..close];
    let panic_site = panic_site(body);
    let calls = call_count(body);
    Some((
        BodyFacts {
            unsafe_fn,
            panic_site,
            calls,
        },
        line,
    ))
}

/// Check the documented contract against the body.
pub fn check(doc: &str, source: &str, name: &str, doc_span: &str) -> Verdict {
    let contract = contract_from_doc(doc);
    if !contract.panics && !contract.safety {
        return Verdict::Refused("no # Panics or # Safety section".to_string());
    }
    let Some((facts, line)) = body_facts(source, name) else {
        return Verdict::Refused("no source body".to_string());
    };
    if contract.safety && !facts.unsafe_fn {
        return Verdict::Violated {
            law: "safety",
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}: fn {name} is safe"),
        };
    }
    if contract.panics && !facts.panic_site {
        if facts.calls > 0 {
            return Verdict::Refused("the panic may be in a callee".to_string());
        }
        return Verdict::Violated {
            law: "panics",
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}: no panic site in the body"),
        };
    }
    Verdict::Satisfied
}

/// Byte offset just past the matching `}` for the `{` at `open`.
fn matching_brace(source: &str, open: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut depth = 0i32;
    let mut index = open;
    while index < bytes.len() {
        match bytes[index] {
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                continue;
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                let mut nest = 1usize;
                while index < bytes.len() && nest > 0 {
                    if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                        nest += 1;
                        index += 2;
                    } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                        nest -= 1;
                        index += 2;
                    } else {
                        index += 1;
                    }
                }
                continue;
            }
            b'"' => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                        continue;
                    }
                    if bytes[index] == b'"' {
                        index += 1;
                        break;
                    }
                    index += 1;
                }
                continue;
            }
            b'r' if matches!(bytes.get(index + 1), Some(b'"' | b'#')) => {
                let mut hashes = 0usize;
                let mut cursor = index + 1;
                while bytes.get(cursor) == Some(&b'#') {
                    hashes += 1;
                    cursor += 1;
                }
                if bytes.get(cursor) == Some(&b'"') {
                    cursor += 1;
                    while cursor < bytes.len() {
                        if bytes[cursor] == b'"' {
                            let mut close = cursor + 1;
                            let mut seen = 0usize;
                            while seen < hashes && bytes.get(close) == Some(&b'#') {
                                seen += 1;
                                close += 1;
                            }
                            if seen == hashes {
                                cursor = close;
                                break;
                            }
                        }
                        cursor += 1;
                    }
                    index = cursor;
                    continue;
                }
                index += 1;
                continue;
            }
            b'\'' => {
                // A char literal `'{'` or an escape; a lifetime `'a` has no
                // closing quote within two bytes.
                if bytes.get(index + 2) == Some(&b'\'') {
                    index += 3;
                    continue;
                }
                if bytes.get(index + 1) == Some(&b'\\') && bytes.get(index + 3) == Some(&b'\'') {
                    index += 4;
                    continue;
                }
                index += 1;
                continue;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// Whether the body indexes into a collection (`bytes[position]`), which can
/// panic with an out-of-bounds index. A bracket after an identifier, `]`, or
/// `)` is an index; a type or array literal is not.
fn index_site(body: &str) -> bool {
    let bytes = body.as_bytes();
    for index in 1..bytes.len() {
        if bytes[index] != b'[' {
            continue;
        }
        let mut previous = index - 1;
        while previous > 0 && bytes[previous].is_ascii_whitespace() {
            previous -= 1;
        }
        let byte = bytes[previous];
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b']' || byte == b')' {
            return true;
        }
    }
    false
}

/// Count calls: an identifier followed by `(` that is not a macro or keyword.
fn call_count(body: &str) -> usize {
    let bytes = body.as_bytes();
    let mut count = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let word = &body[start..index];
            if bytes.get(index) == Some(&b'(')
                && !matches!(
                    word,
                    "if" | "for"
                        | "while"
                        | "match"
                        | "return"
                        | "fn"
                        | "in"
                        | "as"
                        | "loop"
                        | "move"
                        | "Some"
                        | "Ok"
                        | "Err"
                )
            {
                count += 1;
            }
            continue;
        }
        index += 1;
    }
    count
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Receiver {
    Free,
    SelfType,
    Field(String),
    Type(String),
    Unknown,
}

#[derive(Debug, Clone)]
struct Call {
    name: String,
    receiver: Receiver,
}

/// One parsed function in a file.
#[derive(Debug, Clone)]
struct FnFacts {
    unsafe_fn: bool,
    panic_site: bool,
    calls: Vec<Call>,
    /// The type whose `impl` contains this function, when there is one.
    impl_type: Option<String>,
    /// The body passes a function value (`T::lt`) to a callee; that callback
    /// may panic.
    indirect: bool,
    line: usize,
}

/// Every function in one file, with a same-file call graph. A documented panic
/// in a callee is resolved here instead of refused.
#[derive(Debug, Clone, Default)]
pub struct FileFacts {
    functions: BTreeMap<String, FnFacts>,
    methods: BTreeMap<(String, String), FnFacts>,
    ambiguous: BTreeSet<String>,
    ambiguous_methods: BTreeSet<(String, String)>,
    fields: BTreeMap<String, BTreeMap<String, String>>,
    /// Calls in each `#[should_panic]` test in this file.
    witnesses: Vec<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    Direct(usize),
    Via(Vec<String>),
    No(usize),
    Unknown(usize),
}

fn identifier(text: &str) -> Option<String> {
    let text = text.trim_start();
    let name: String = text
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect();
    if name.is_empty() || name.chars().next()?.is_ascii_digit() {
        return None;
    }
    Some(name)
}

fn strip_generics(text: &str) -> &str {
    let mut depth = 1i32;
    for (index, ch) in text.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return &text[index + 1..];
                }
            }
            _ => {}
        }
    }
    text
}

fn base_type(ty: &str) -> Option<String> {
    let mut text = ty.trim();
    loop {
        text = text.trim();
        if let Some(rest) = text.strip_prefix('&') {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix("mut ") {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix("pub ") {
            text = rest;
            continue;
        }
        break;
    }
    identifier(text)
}

impl FileFacts {
    pub fn parse(source: &str) -> Self {
        let mut facts = FileFacts::default();
        let lines: Vec<&str> = source.lines().collect();
        let mut offsets = vec![0usize];
        for (index, ch) in source.char_indices() {
            if ch == '\n' {
                offsets.push(index + 1);
            }
        }
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            let Some(at) = trimmed.find("fn ") else {
                continue;
            };
            let after = &trimmed[at + 3..];
            let name: String = after
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect();
            if name.is_empty() || after.starts_with('(') {
                continue;
            }
            let line_start = offsets[index];
            let Some(signature_end) = source[line_start..]
                .find('{')
                .map(|offset| line_start + offset)
            else {
                continue;
            };
            if source[line_start..signature_end].contains(';') {
                continue;
            }
            let header = &source[line_start..signature_end];
            let Some(close) = matching_brace(source, signature_end) else {
                continue;
            };
            let body = &source[signature_end + 1..close];
            let entry = FnFacts {
                unsafe_fn: header.contains("unsafe fn"),
                panic_site: panic_site(body),
                calls: call_names(body),
                impl_type: None,
                indirect: indirect_ref(body),
                line: index + 1,
            };
            if facts.functions.insert(name.clone(), entry).is_some() {
                facts.ambiguous.insert(name);
            }
        }
        facts.parse_types(source, &lines, &offsets);
        for (name, entry) in facts.functions.clone() {
            if let Some(owner) = &entry.impl_type {
                let key = (owner.clone(), name.clone());
                if facts.methods.insert(key.clone(), entry).is_some() {
                    facts.ambiguous_methods.insert(key);
                }
            }
        }
        for (index, line) in lines.iter().enumerate() {
            if !line.trim_start().starts_with("#[should_panic") {
                continue;
            }
            let Some(fn_line) = lines
                .iter()
                .skip(index + 1)
                .take(4)
                .position(|line| line.contains("fn "))
                .map(|offset| index + 1 + offset)
            else {
                continue;
            };
            let line_start = offsets[fn_line];
            let Some(open) = source[line_start..]
                .find('{')
                .map(|offset| line_start + offset)
            else {
                continue;
            };
            let Some(close) = matching_brace(source, open) else {
                continue;
            };
            facts.witnesses.push(test_calls(&source[open + 1..close]));
        }
        facts
    }

    fn parse_types(&mut self, source: &str, lines: &[&str], offsets: &[usize]) {
        let mut impls: Vec<(String, usize, usize)> = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if !(trimmed.starts_with("impl") || trimmed.contains(" impl ")) {
                continue;
            }
            let Some(at) = trimmed.find("impl") else {
                continue;
            };
            let rest = &trimmed[at + 4..];
            let type_name = if let Some((_, after)) = rest.split_once(" for ") {
                identifier(after)
            } else {
                let rest = rest.trim_start();
                let rest = rest.strip_prefix('<').map(strip_generics).unwrap_or(rest);
                identifier(rest)
            };
            let Some(type_name) = type_name else {
                continue;
            };
            let line_start = offsets[index];
            let Some(open) = source[line_start..]
                .find('{')
                .map(|offset| line_start + offset)
            else {
                continue;
            };
            let Some(close) = matching_brace(source, open) else {
                continue;
            };
            let end_line = source[..close].matches('\n').count();
            impls.push((type_name, index + 1, end_line + 1));
        }
        for (owner, start, end) in &impls {
            for (index, entry) in &mut self.functions {
                let _ = index;
                if entry.line >= *start && entry.line <= *end {
                    entry.impl_type.get_or_insert_with(|| owner.clone());
                }
            }
        }
        // Struct fields: `field: Type,` inside a `struct` body.
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            let Some(after) = trimmed.strip_prefix("struct ") else {
                continue;
            };
            let Some(name) = identifier(after) else {
                continue;
            };
            let line_start = offsets[index];
            let Some(open) = source[line_start..]
                .find('{')
                .map(|offset| line_start + offset)
            else {
                continue;
            };
            let Some(close) = matching_brace(source, open) else {
                continue;
            };
            let mut fields = BTreeMap::new();
            for part in source[open + 1..close].split(['\n', ',']) {
                let part = part.trim();
                let Some((field, ty)) = part.split_once(':') else {
                    continue;
                };
                let field = field.trim().trim_start_matches("pub ").trim();
                if !field.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
                    continue;
                }
                if let Some(base) = base_type(ty) {
                    fields.insert(field.to_string(), base);
                }
            }
            if !fields.is_empty() {
                self.fields.insert(name, fields);
            }
        }
    }

    pub fn panics(&self, name: &str) -> Reach {
        let mut visiting = BTreeSet::new();
        self.visit(name, &mut visiting)
    }

    fn visit(&self, name: &str, visiting: &mut BTreeSet<String>) -> Reach {
        if self.ambiguous.contains(name) {
            return Reach::Unknown(0);
        }
        let Some(facts) = self.functions.get(name) else {
            return Reach::Unknown(0);
        };
        if facts.panic_site {
            return Reach::Direct(facts.line);
        }
        if !visiting.insert(name.to_string()) {
            return Reach::No(facts.line);
        }
        let mut via = Vec::new();
        let mut unknown = false;
        for call in &facts.calls {
            if call.receiver != Receiver::Free && call.receiver != Receiver::SelfType {
                unknown = true;
                continue;
            }
            if !self.functions.contains_key(&call.name) {
                unknown = true;
                continue;
            }
            match self.visit(&call.name, visiting) {
                Reach::Direct(_) | Reach::Via(_) => {
                    via.push(call.name.clone());
                    break;
                }
                Reach::Unknown(_) => unknown = true,
                Reach::No(_) => {}
            }
        }
        visiting.remove(name);
        if !via.is_empty() {
            Reach::Via(via)
        } else if unknown {
            Reach::Unknown(facts.line)
        } else {
            Reach::No(facts.line)
        }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.functions.contains_key(name)
    }

    pub fn unsafe_fn(&self, name: &str) -> bool {
        self.functions
            .get(name)
            .is_some_and(|facts| facts.unsafe_fn)
    }

    pub fn line(&self, name: &str) -> usize {
        self.functions
            .get(name)
            .map(|facts| facts.line)
            .unwrap_or(0)
    }
}

/// Check a documented contract against the same-file call graph.
pub fn check_in_file(doc: &str, source: &str, name: &str, doc_span: &str) -> Verdict {
    let contract = contract_from_doc(doc);
    if !contract.panics && !contract.safety {
        return Verdict::Refused("no # Panics or # Safety section".to_string());
    }
    let facts = FileFacts::parse(source);
    if !facts.contains(name) {
        return Verdict::Refused("no parsed function body (declaration only)".to_string());
    }
    if contract.safety && !facts.unsafe_fn(name) {
        return Verdict::Violated {
            law: "safety",
            doc_span: doc_span.to_string(),
            source_span: format!("line {}: fn {name} is safe", facts.line(name)),
        };
    }
    if contract.panics {
        return match facts.panics(name) {
            Reach::Direct(_) => Verdict::Satisfied,
            Reach::Via(_) => Verdict::Satisfied,
            Reach::No(line) => Verdict::Violated {
                law: "panics",
                doc_span: doc_span.to_string(),
                source_span: format!("line {line}: no panic site in the body or same-file callees"),
            },
            Reach::Unknown(line) => Verdict::Refused(format!(
                "line {line}: the panic may be in a cross-file callee"
            )),
        };
    }
    Verdict::Satisfied
}

fn panic_site(body: &str) -> bool {
    [
        "panic!",
        "assert!",
        "assert_eq!",
        "assert_ne!",
        "unreachable!",
        "unwrap(",
        "expect(",
        "debug_assert!",
    ]
    .iter()
    .any(|marker| body.contains(marker))
        || index_site(body)
}

fn call_names(body: &str) -> Vec<Call> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let word = &body[start..index];
            if bytes.get(index) != Some(&b'(')
                || matches!(
                    word,
                    "if" | "for"
                        | "while"
                        | "match"
                        | "return"
                        | "fn"
                        | "in"
                        | "as"
                        | "loop"
                        | "move"
                        | "Some"
                        | "Ok"
                        | "Err"
                )
            {
                continue;
            }
            // A method through a field or a type-qualified path may leave this
            // file. It resolves only by a unique workspace name.
            let mut before = start;
            while before > 0 && bytes[before - 1].is_ascii_whitespace() {
                before -= 1;
            }
            let receiver = if before > 0 && bytes[before - 1] == b'.' {
                let mut receiver_end = before - 1;
                while receiver_end > 0 && bytes[receiver_end - 1].is_ascii_whitespace() {
                    receiver_end -= 1;
                }
                let receiver_start = body[..receiver_end]
                    .rfind(|ch: char| !ch.is_alphanumeric() && ch != '_')
                    .map(|at| at + 1)
                    .unwrap_or(0);
                let receiver = &body[receiver_start..receiver_end];
                if receiver == "self" || receiver == "Self" {
                    Receiver::SelfType
                } else if !receiver.is_empty()
                    && receiver.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
                {
                    Receiver::Field(receiver.to_string())
                } else {
                    Receiver::Unknown
                }
            } else if before >= 2 && bytes[before - 1] == b':' && bytes[before - 2] == b':' {
                let type_end = before - 2;
                let type_start = body[..type_end]
                    .rfind(|ch: char| !ch.is_alphanumeric() && ch != '_')
                    .map(|at| at + 1)
                    .unwrap_or(0);
                let owner = &body[type_start..type_end];
                if owner == "Self" {
                    Receiver::SelfType
                } else if !owner.is_empty() {
                    Receiver::Type(owner.to_string())
                } else {
                    Receiver::Unknown
                }
            } else {
                Receiver::Free
            };
            out.push(Call {
                name: word.to_string(),
                receiver,
            });
            continue;
        }
        index += 1;
    }
    out.sort_by(|left, right| left.name.cmp(&right.name));
    out.dedup_by(|left, right| left.name == right.name && left.receiver == right.receiver);
    out
}
/// Whether the body passes a path value (`T::lt`, `Self::cmp`) to another
/// function. A callback may panic; the body scan cannot see it.
fn indirect_ref(body: &str) -> bool {
    let bytes = body.as_bytes();
    let mut index = 0usize;
    while index + 2 < bytes.len() {
        if bytes[index] == b':' && bytes[index + 1] == b':' {
            let mut cursor = index + 2;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            let start = cursor;
            while cursor < bytes.len()
                && (bytes[cursor].is_ascii_alphanumeric() || bytes[cursor] == b'_')
            {
                cursor += 1;
            }
            if cursor > start {
                let mut next = cursor;
                while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                    next += 1;
                }
                if bytes.get(next) != Some(&b'(') {
                    return true;
                }
            }
            index = cursor;
            continue;
        }
        index += 1;
    }
    false
}

/// Every callee name in a test body, regardless of receiver; a witness is
/// evidence, not a resolved edge.
fn test_calls(body: &str) -> Vec<String> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            if bytes.get(index) == Some(&b'(') {
                out.push(body[start..index].to_string());
            }
            continue;
        }
        index += 1;
    }
    out.sort();
    out.dedup();
    out
}

/// Every file in a workspace, with a unique-name cross-file call graph and
/// `#[should_panic]` witnesses.
#[derive(Debug, Clone, Default)]
pub struct WorkspaceFacts {
    files: Vec<FileFacts>,
    index: BTreeMap<std::path::PathBuf, usize>,
    by_name: BTreeMap<String, Vec<usize>>,
    by_type_method: BTreeMap<(String, String), Vec<usize>>,
    structs: BTreeMap<String, BTreeMap<String, String>>,
    /// Calls made by every `#[should_panic]` test in the workspace.
    witness_calls: BTreeSet<String>,
}

fn unique_by_name(
    workspace: &WorkspaceFacts,
    name: &str,
) -> Option<(usize, Option<String>, String)> {
    let found = workspace.by_name.get(name)?;
    if found.len() != 1 {
        return None;
    }
    let target = found[0];
    let ty = workspace.files[target]
        .functions
        .get(name)
        .and_then(|entry| entry.impl_type.clone());
    Some((target, ty, name.to_string()))
}

impl WorkspaceFacts {
    pub fn build(files: impl IntoIterator<Item = (std::path::PathBuf, String)>) -> Self {
        let mut workspace = WorkspaceFacts::default();
        for (path, source) in files {
            let file = FileFacts::parse(&source);
            let index = workspace.files.len();
            for name in file.functions.keys() {
                workspace
                    .by_name
                    .entry(name.clone())
                    .or_default()
                    .push(index);
            }
            for calls in &file.witnesses {
                for call in calls {
                    workspace.witness_calls.insert(call.clone());
                }
            }
            workspace.index.insert(path, index);
            workspace.files.push(file);
        }
        workspace
    }

    pub fn check(&self, path: &std::path::Path, doc: &str, name: &str, doc_span: &str) -> Verdict {
        let contract = contract_from_doc(doc);
        if !contract.panics && !contract.safety {
            return Verdict::Refused("no # Panics or # Safety section".to_string());
        }
        let Some(&file) = self.index.get(path) else {
            return Verdict::Refused("file not indexed".to_string());
        };
        let facts = &self.files[file];
        if !facts.contains(name) {
            return Verdict::Refused("no parsed function body (declaration only)".to_string());
        }
        if contract.safety && !facts.unsafe_fn(name) {
            return Verdict::Violated {
                law: "safety",
                doc_span: doc_span.to_string(),
                source_span: format!("line {}: fn {name} is safe", facts.line(name)),
            };
        }
        if !contract.panics {
            return Verdict::Satisfied;
        }
        let unique = self.by_name.get(name).is_some_and(|files| files.len() == 1);
        if facts
            .witnesses
            .iter()
            .any(|calls| calls.iter().any(|call| call == name))
            || (unique && self.witness_calls.contains(name))
        {
            return Verdict::Satisfied;
        }
        let mut visiting = BTreeSet::new();
        let owner = facts
            .functions
            .get(name)
            .and_then(|entry| entry.impl_type.clone());
        match self.reach(file, owner.as_deref(), name, &mut visiting) {
            Reach::Direct(_) | Reach::Via(_) => Verdict::Satisfied,
            Reach::No(line) => Verdict::Violated {
                law: "panics",
                doc_span: doc_span.to_string(),
                source_span: format!("line {line}: no panic site in the body or callees"),
            },
            Reach::Unknown(line) => Verdict::Refused(format!(
                "line {line}: the panic may be in an ambiguous or cross-file callee"
            )),
        }
    }

    fn reach(
        &self,
        file: usize,
        type_name: Option<&str>,
        name: &str,
        visiting: &mut BTreeSet<(usize, String, String)>,
    ) -> Reach {
        let facts = &self.files[file];
        let ambiguous = match type_name {
            Some(owner) => facts
                .ambiguous_methods
                .contains(&(owner.to_string(), name.to_string())),
            None => facts.ambiguous.contains(name),
        };
        if ambiguous {
            return Reach::Unknown(0);
        }
        let entry = match type_name {
            Some(owner) => facts.methods.get(&(owner.to_string(), name.to_string())),
            None => facts.functions.get(name),
        };
        let Some(entry) = entry else {
            return Reach::Unknown(0);
        };
        if entry.panic_site {
            return Reach::Direct(entry.line);
        }
        let key = (file, type_name.unwrap_or("").to_string(), name.to_string());
        if !visiting.insert(key.clone()) {
            return Reach::No(entry.line);
        }
        let mut via = Vec::new();
        let mut unknown = false;
        for call in &entry.calls {
            let Some((target_file, target_type, target_name)) = self.resolve(file, type_name, call)
            else {
                unknown = true;
                continue;
            };
            match self.reach(target_file, target_type.as_deref(), &target_name, visiting) {
                Reach::Direct(_) | Reach::Via(_) => {
                    via.push(target_name);
                    break;
                }
                Reach::Unknown(_) => unknown = true,
                Reach::No(_) => {}
            }
        }
        visiting.remove(&key);
        if !via.is_empty() {
            Reach::Via(via)
        } else if entry.indirect || unknown {
            Reach::Unknown(entry.line)
        } else {
            Reach::No(entry.line)
        }
    }

    fn resolve(
        &self,
        file: usize,
        owner: Option<&str>,
        call: &Call,
    ) -> Option<(usize, Option<String>, String)> {
        let facts = &self.files[file];
        match &call.receiver {
            Receiver::Free => {
                if facts.functions.contains_key(&call.name) {
                    let ty = facts
                        .functions
                        .get(&call.name)
                        .and_then(|entry| entry.impl_type.clone());
                    Some((file, ty, call.name.clone()))
                } else {
                    let found = self.by_name.get(&call.name)?;
                    if found.len() != 1 {
                        return None;
                    }
                    let target = found[0];
                    let ty = self.files[target]
                        .functions
                        .get(&call.name)
                        .and_then(|entry| entry.impl_type.clone());
                    Some((target, ty, call.name.clone()))
                }
            }
            Receiver::SelfType => {
                if let Some(owner) = owner
                    && let Some(found) = self
                        .by_type_method
                        .get(&(owner.to_string(), call.name.clone()))
                    && found.len() == 1
                {
                    return Some((found[0], Some(owner.to_string()), call.name.clone()));
                }
                if facts.functions.contains_key(&call.name) {
                    let ty = facts
                        .functions
                        .get(&call.name)
                        .and_then(|entry| entry.impl_type.clone());
                    return Some((file, ty, call.name.clone()));
                }
                let found = self.by_name.get(&call.name)?;
                if found.len() != 1 {
                    return None;
                }
                let ty = self.files[found[0]]
                    .functions
                    .get(&call.name)
                    .and_then(|entry| entry.impl_type.clone());
                Some((found[0], ty, call.name.clone()))
            }
            Receiver::Field(field) => {
                if let Some(owner) = owner
                    && let Some(field_type) = self.structs.get(owner).and_then(|f| f.get(field))
                    && let Some(found) = self
                        .by_type_method
                        .get(&(field_type.clone(), call.name.clone()))
                    && found.len() == 1
                {
                    return Some((found[0], Some(field_type.clone()), call.name.clone()));
                }
                unique_by_name(self, &call.name)
            }
            Receiver::Type(ty) => {
                if let Some(found) = self.by_type_method.get(&(ty.clone(), call.name.clone()))
                    && found.len() == 1
                {
                    return Some((found[0], Some(ty.clone()), call.name.clone()));
                }
                unique_by_name(self, &call.name)
            }
            Receiver::Unknown => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_safety_section_requires_an_unsafe_fn() {
        let doc = "# Safety\n\n`p` must be valid.";
        let source = "pub unsafe fn read(p: *const u8) -> u8 {\n    *p\n}\n";
        assert_eq!(check(doc, source, "read", "doc:1"), Verdict::Satisfied);
        let source = "pub fn read(p: *const u8) -> u8 {\n    *p\n}\n";
        assert!(matches!(
            check(doc, source, "read", "doc:1"),
            Verdict::Violated { law: "safety", .. }
        ));
    }

    #[test]
    fn a_panics_section_needs_a_body_site_or_refuses_for_a_callee() {
        let doc = "# Panics\n\nPanics if `x` is zero.";
        let direct = "pub fn half(x: u32) -> u32 {\n    assert!(x != 0);\n    x / 2\n}\n";
        assert_eq!(check(doc, direct, "half", "doc:1"), Verdict::Satisfied);
        let callee = "pub fn half(x: u32) -> u32 {\n    checked(x)\n}\n";
        assert!(matches!(
            check(doc, callee, "half", "doc:1"),
            Verdict::Refused(_)
        ));
        let neither = "pub fn half(x: u32) -> u32 {\n    x / 2\n}\n";
        assert!(matches!(
            check(doc, neither, "half", "doc:1"),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn unsafety_prose_is_not_a_safety_section_and_indexing_is_a_panic_site() {
        let contract = contract_from_doc("A race without the possibility of unsafety: it is fine.");
        assert!(!contract.safety, "{contract:?}");
        let source = "pub fn at(&self, i: usize) -> u8 {\n    self.bytes[i]\n}\n";
        let (facts, _line) = body_facts(source, "at").expect("body");
        assert!(facts.panic_site, "{facts:?}");
    }

    #[test]
    fn a_same_file_callee_resolves_a_documented_panic() {
        let source = "fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\npub fn half(x: u32) -> u32 {\n    checked(x) / 2\n}\n";
        let verdict = check_in_file(
            "# Panics\n\nPanics if `x` is zero.",
            source,
            "half",
            "doc:1",
        );
        assert_eq!(verdict, Verdict::Satisfied);
        let pure = "fn pure(x: u32) -> u32 {\n    x\n}\npub fn half(x: u32) -> u32 {\n    pure(x) / 2\n}\n";
        assert!(matches!(
            check_in_file("# Panics\n\nPanics if `x` is zero.", pure, "half", "doc:1"),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn a_unique_cross_file_callee_and_a_should_panic_witness_resolve() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub fn half(x: u32) -> u32 {\n    checked(x) / 2\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("c.rs"),
                "#[should_panic]\nfn zero_panics() {\n    crate::half(0);\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        let verdict = workspace.check(
            std::path::Path::new("a.rs"),
            "# Panics\n\nPanics if `x` is zero.",
            "half",
            "doc:1",
        );
        assert_eq!(verdict, Verdict::Satisfied, "{verdict:?}");
    }

    #[test]
    fn a_callback_value_in_the_body_refuses() {
        let files = vec![(
            std::path::PathBuf::from("a.rs"),
            "pub fn sort(&mut self) {\n    stable_sort(self, T::lt);\n}\n".to_string(),
        )];
        let workspace = WorkspaceFacts::build(files);
        let verdict = workspace.check(
            std::path::Path::new("a.rs"),
            "# Panics\n\nThe comparator may panic.",
            "sort",
            "doc:1",
        );
        assert!(matches!(verdict, Verdict::Refused(_)), "{verdict:?}");
    }

    #[test]
    fn strings_and_comments_do_not_break_the_body_scan() {
        let source =
            "pub fn f() {\n    let _ = \"}{\";\n    // }\n    /* } */\n    panic!(\"x\");\n}\n";
        let (facts, _line) = body_facts(source, "f").expect("body");
        assert!(facts.panic_site);
    }
}
