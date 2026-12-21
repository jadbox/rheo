//! WGSL syntax for the shared engine: names, slices, and the entry-point
//! table. The body sentence and the laws stay in `rheo-reason`; this crate is
//! a lexer, a block splitter, and a table.
//!
//! WGSL is Rust-shaped for the statements the engine reads (`fn`, `let`,
//! `if`, `for`, `return`), so the shared Rust sentence reader explains a body.
//! What this crate owns is the spelling: comments, attributes, and the
//! `fn … { … }` block.

use rheo_reason::adapter::matching_brace;

/// A masked copy of the source: comments are spaces, so a `fn` or a brace
/// inside one is not syntax. WGSL block comments nest, so the lexer counts
/// them; the byte length is unchanged.
fn masked(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] == b'/' && bytes.get(at + 1) == Some(&b'/') {
            let start = at;
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
            out[start..at].fill(b' ');
        } else if bytes[at] == b'/' && bytes.get(at + 1) == Some(&b'*') {
            let start = at;
            at += 2;
            let mut depth = 1usize;
            while at < bytes.len() && depth > 0 {
                if bytes[at] == b'/' && bytes.get(at + 1) == Some(&b'*') {
                    depth += 1;
                    at += 2;
                } else if bytes[at] == b'*' && bytes.get(at + 1) == Some(&b'/') {
                    depth -= 1;
                    at += 2;
                } else {
                    at += 1;
                }
            }
            out[start..at.min(bytes.len())].fill(b' ');
        } else {
            at += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| source.to_string())
}

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn fn_token(bytes: &[u8], at: usize) -> bool {
    bytes.get(at) == Some(&b'f')
        && bytes.get(at + 1) == Some(&b'n')
        && at.checked_sub(1).is_none_or(|before| !is_ident(bytes[before]))
        && bytes
            .get(at + 2)
            .is_none_or(|after| after.is_ascii_whitespace())
}

/// The name after a `fn` token, and its byte range.
fn name_after(bytes: &[u8], fn_at: usize) -> Option<(usize, usize)> {
    let mut at = fn_at + 2;
    while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
        at += 1;
    }
    let start = at;
    while bytes.get(at).is_some_and(|byte| is_ident(*byte)) {
        at += 1;
    }
    (start < at).then_some((start, at))
}

/// The byte range of `fn name` through its closing brace.
pub fn function_range(source: &str, name: &str) -> Option<(usize, usize)> {
    let masked = masked(source);
    let bytes = masked.as_bytes();
    let mut at = 0usize;
    while let Some(offset) = masked[at..].find("fn") {
        let fn_at = at + offset;
        if !fn_token(bytes, fn_at) {
            at = fn_at + 2;
            continue;
        }
        if let Some((start, end)) = name_after(bytes, fn_at)
            && &masked[start..end] == name
        {
            let open = masked[end..].find('{')? + end;
            let close = matching_brace(&masked, open)?;
            return Some((fn_at, close + 1));
        }
        at = fn_at + 2;
    }
    None
}

/// The function's source slice, `fn` through the closing brace.
pub fn function_slice<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let (start, end) = function_range(source, name)?;
    source.get(start..end)
}

/// Every `fn` name, in source order, once per definition.
pub fn function_names(source: &str) -> Vec<String> {
    let masked = masked(source);
    let bytes = masked.as_bytes();
    let mut names: Vec<String> = Vec::new();
    let mut at = 0usize;
    while let Some(offset) = masked[at..].find("fn") {
        let fn_at = at + offset;
        if fn_token(bytes, fn_at)
            && let Some((start, end)) = name_after(bytes, fn_at)
        {
            let name = &masked[start..end];
            if !names.iter().any(|known| known == name) {
                names.push(name.to_string());
            }
        }
        at = fn_at + 2;
    }
    names
}

/// A stage attribute (`@vertex`, `@fragment`, `@compute`) before the function.
pub fn entry_point(source: &str, name: &str) -> bool {
    let Some((fn_at, _)) = function_range(source, name) else {
        return false;
    };
    let masked = masked(source);
    let bytes = masked.as_bytes();
    let mut at = fn_at;
    loop {
        while at > 0 && bytes[at - 1].is_ascii_whitespace() {
            at -= 1;
        }
        if at == 0 || matches!(bytes[at - 1], b';' | b'}' | b'{') {
            return false;
        }
        // An attribute with arguments ends at `)`: step over the list.
        let mut cursor = at;
        if bytes[cursor - 1] == b')' {
            let mut depth = 0usize;
            let mut index = cursor;
            while index > 0 {
                index -= 1;
                match bytes[index] {
                    b')' => depth += 1,
                    b'(' => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            cursor = index;
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        let end = cursor;
        let mut start = end;
        while start > 0 && is_ident(bytes[start - 1]) {
            start -= 1;
        }
        if start == end
            || start
                .checked_sub(1)
                .and_then(|index| bytes.get(index))
                != Some(&b'@')
        {
            return false;
        }
        if matches!(&masked[start..end], "vertex" | "fragment" | "compute") {
            return true;
        }
        at = start - 1;
    }
}

/// One function's structural facts. Counts, not verdicts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metrics {
    pub name: String,
    pub lines: usize,
    pub depth: usize,
    pub callees: usize,
    pub texture_samples: usize,
    pub dynamic_indexes: usize,
    pub array_types: usize,
}

/// The compile-time review: the factors Perplexity's sources support (unused
/// helpers, source size, arrays, dynamic indexing) plus the structural
/// outliers. A review list, never a claim that a construct is 10x slower.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Review {
    pub functions: usize,
    pub unused: Vec<String>,
    pub largest: Vec<(String, usize)>,
    pub deepest: Vec<(String, usize)>,
    pub dynamic_indexes: usize,
    pub array_types: usize,
    pub texture_samples: usize,
    pub struct_copies: usize,
    pub largest_struct: Option<(String, usize)>,
}

/// One line-cited static WGSL performance/hazard finding (heuristic, not a
/// measured GPU benchmark).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footgun {
    pub line: usize,
    pub function: String,
    pub kind: &'static str,
    pub message: String,
}

const LARGE_LOCAL_ARRAY: usize = 16;
const LARGE_HELPER_LINES: usize = 50;
const LOOP_DEPTH_WARN: usize = 2;
const FANOUT_CALL_WARN: usize = 3;
const HIGH_LOOP_BOUND: usize = 32;

const EXPENSIVE_LOOP_MATH: &[&str] = &[
    "pow",
    "exp",
    "exp2",
    "log",
    "log2",
    "sin",
    "cos",
    "tan",
    "asin",
    "acos",
    "atan",
    "atan2",
    "sqrt",
    "inverseSqrt",
];

fn line_number_at(source: &str, byte_offset: usize) -> usize {
    source[..byte_offset.min(source.len())]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}

fn is_keyword_at(code: &str, keyword: &str) -> bool {
    let Some(rest) = code.strip_prefix(keyword) else {
        return false;
    };
    match rest.as_bytes().first() {
        None => true,
        Some(b) => !is_ident(*b),
    }
}

fn parse_array_length(text: &str) -> Option<(String, usize)> {
    let idx = text.find("array<")?;
    let inner = &text[idx + 6..];
    let mut depth = 0usize;
    let mut comma = None;
    let mut close = None;
    for (offset, byte) in inner.bytes().enumerate() {
        match byte {
            b'<' => depth += 1,
            b'>' => {
                if depth == 0 {
                    close = Some(offset);
                    break;
                }
                depth -= 1;
            }
            b',' if depth == 0 => comma = Some(offset),
            _ => {}
        }
    }
    let (comma, close) = (comma?, close?);
    let ty = inner[..comma].trim();
    let len_raw = inner[comma + 1..close].trim().trim_end_matches(['u', 'i']);
    let len = len_raw.parse::<usize>().ok()?;
    Some((format!("array<{ty}, {len}>"), len))
}

fn local_var_array_name(trimmed: &str) -> Option<(String, Option<(String, usize)>)> {
    if !is_keyword_at(trimmed, "var") {
        return None;
    }
    let mut rest = trimmed[3..].trim_start();
    // Skip address-space qualifier like `var<function>` if present.
    if rest.starts_with('<') {
        let close = rest.find('>')?;
        rest = rest[close + 1..].trim_start();
    }
    let name_len = rest
        .bytes()
        .take_while(|byte| is_ident(*byte))
        .count();
    if name_len == 0 {
        return None;
    }
    let name = rest[..name_len].to_string();
    let tail = &rest[name_len..];
    if !tail.contains("array<") {
        return None;
    }
    Some((name, parse_array_length(tail)))
}

fn loop_has_high_bound(trimmed: &str) -> Option<usize> {
    if !is_keyword_at(trimmed, "for") {
        return None;
    }
    let open = trimmed.find('(')?;
    let close = trimmed[open..].find(')').map(|o| open + o)?;
    let parts: Vec<&str> = trimmed[open + 1..close].split(';').collect();
    let cond = parts.get(1)?.trim();
    let rhs = if let Some((_, rhs)) = cond.split_once("<=") {
        rhs.trim()
    } else if let Some((_, rhs)) = cond.split_once('<') {
        rhs.trim()
    } else {
        return None;
    };
    let digits = rhs.trim_end_matches(['u', 'i']);
    let bound = digits.parse::<usize>().ok()?;
    (bound >= HIGH_LOOP_BOUND).then_some(bound)
}

fn has_call_token(text: &str, name: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while let Some(offset) = text[at..].find(name) {
        let start = at + offset;
        let end = start + name.len();
        let before_ok = start.checked_sub(1).is_none_or(|i| !is_ident(bytes[i]));
        let after_ok = bytes
            .get(end..)
            .is_some_and(|rest| rest.iter().copied().find(|b| !b.is_ascii_whitespace()) == Some(b'('));
        if before_ok && after_ok {
            return true;
        }
        at = start + name.len();
    }
    false
}

fn dynamic_index_of_var(text: &str, var_name: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while let Some(offset) = text[at..].find(var_name) {
        let start = at + offset;
        let end = start + var_name.len();
        let before_ok = start.checked_sub(1).is_none_or(|i| !is_ident(bytes[i]));
        if before_ok {
            let rest = text[end..].trim_start();
            if let Some(after) = rest.strip_prefix('[')
                && let Some(close) = after.find(']')
            {
                let raw = after[..close].trim();
                let is_int_literal = !raw.is_empty() && {
                    let digits = raw
                        .strip_suffix(['u', 'i'])
                        .filter(|prefix| !prefix.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit()))
                        .unwrap_or(raw);
                    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
                };
                if !raw.is_empty() && !is_int_literal {
                    return true;
                }
            }
        }
        at = start + var_name.len();
    }
    false
}

/// Static line-cited WGSL performance and stage-hazard findings. Pure syntax
/// and call-graph heuristics — never a measured GPU benchmark.
pub fn footguns(source: &str, line_ranges: Option<&[(usize, usize)]>) -> Vec<Footgun> {
    let masked = masked(source);
    let fn_ranges = ranges(source);
    let mut fn_lines: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    let mut fn_has_loop: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (name, start, end) in &fn_ranges {
        let body = &masked[*start..*end];
        let lines = body.bytes().filter(|b| *b == b'\n').count() + 1;
        fn_lines.insert(name.clone(), lines);
        if body.lines().any(|line| {
            let t = line.trim_start();
            is_keyword_at(t, "for") || is_keyword_at(t, "while") || is_keyword_at(t, "loop")
        }) {
            fn_has_loop.insert(name.clone());
        }
    }

    let in_scope = |line: usize| match line_ranges {
        None => true,
        Some(ranges) => ranges.iter().any(|(from, to)| line >= *from && line <= *to),
    };

    let mut findings = Vec::new();
    let mut scan_offset = 0usize;
    let mut scan_line = 1usize;
    for (name, start, end) in &fn_ranges {
        // Track base line monotonically across sorted function ranges: O(N) total
        // instead of rescanning from byte 0 on every line of a large shader.
        let (base_line, body_lines) = if *start >= scan_offset {
            scan_line += source.as_bytes()[scan_offset..*start]
                .iter()
                .filter(|b| **b == b'\n')
                .count();
            scan_offset = *start;
            (scan_line, fn_lines.get(name).copied().unwrap_or(1))
        } else {
            (
                line_number_at(source, *start),
                fn_lines.get(name).copied().unwrap_or(1),
            )
        };
        if let Some(ranges) = line_ranges {
            let fn_end_line = base_line + body_lines;
            if !ranges
                .iter()
                .any(|(from, to)| fn_end_line >= *from && base_line <= *to)
            {
                continue;
            }
        }
        let body = &masked[*start..*end];
        let mut brace_depth = 0usize;
        let mut loop_stack: Vec<usize> = Vec::new();
        let mut branch_stack: Vec<usize> = Vec::new();
        let mut local_arrays: Vec<String> = Vec::new();
        let mut saw_texture_read = false;
        let mut call_counts: std::collections::BTreeMap<String, (usize, usize)> =
            std::collections::BTreeMap::new();

        for (line_idx, raw_line) in body.split_inclusive('\n').enumerate() {
            let line_no = base_line + line_idx;
            let trimmed = raw_line.trim();
            let opens_loop = is_keyword_at(trimmed, "for")
                || is_keyword_at(trimmed, "while")
                || is_keyword_at(trimmed, "loop");
            let opens_branch = is_keyword_at(trimmed, "if")
                || is_keyword_at(trimmed, "else")
                || is_keyword_at(trimmed, "switch");

            let pending_loop_depth = loop_stack.len() + usize::from(opens_loop);
            let pending_branch_depth = branch_stack.len() + usize::from(opens_branch);

            if opens_loop {
                if pending_loop_depth >= LOOP_DEPTH_WARN && in_scope(line_no) {
                    findings.push(Footgun {
                        line: line_no,
                        function: name.clone(),
                        kind: "nested_loop",
                        message: format!(
                            "nested loop (depth {pending_loop_depth}) — watch O(N*M) work"
                        ),
                    });
                }
                if let Some(bound) = loop_has_high_bound(trimmed)
                    && in_scope(line_no)
                {
                    findings.push(Footgun {
                        line: line_no,
                        function: name.clone(),
                        kind: "high_bound_loop",
                        message: format!(
                            "loop bound {bound} (>= {HIGH_LOOP_BOUND}) — verify body cost and early exit"
                        ),
                    });
                }
            }

            if let Some((var_name, array_info)) = local_var_array_name(trimmed) {
                if let Some((ty, len)) = array_info
                    && len >= LARGE_LOCAL_ARRAY
                    && in_scope(line_no)
                {
                    findings.push(Footgun {
                        line: line_no,
                        function: name.clone(),
                        kind: "large_local_array",
                        message: format!(
                            "local var `{var_name}: {ty}` (register-spill / occupancy risk)"
                        ),
                    });
                }
                local_arrays.push(var_name);
            }

            let has_tex_sample = has_call_token(trimmed, "textureSample")
                || has_call_token(trimmed, "textureSampleBias")
                || has_call_token(trimmed, "textureSampleCompare");
            let has_tex_any = has_tex_sample
                || has_call_token(trimmed, "textureSampleLevel")
                || has_call_token(trimmed, "textureLoad")
                || has_call_token(trimmed, "textureStore");
            if has_tex_any {
                saw_texture_read = true;
            }
            if !loop_stack.is_empty() && has_tex_any && in_scope(line_no) {
                let advice = if has_tex_sample {
                    "implicit-derivative sample inside loop — uniformity/latency hazard; prefer textureSampleLevel(..., 0.0) if mip 0 is valid"
                } else {
                    "texture read/write inside loop — latency amplification hazard"
                };
                findings.push(Footgun {
                    line: line_no,
                    function: name.clone(),
                    kind: "texture_in_loop",
                    message: advice.to_string(),
                });
            }

            let has_derivative = has_call_token(trimmed, "dpdx")
                || has_call_token(trimmed, "dpdy")
                || has_call_token(trimmed, "fwidth")
                || has_tex_sample;
            if pending_branch_depth >= 1
                && loop_stack.is_empty()
                && has_derivative
                && !opens_branch
                && in_scope(line_no)
            {
                findings.push(Footgun {
                    line: line_no,
                    function: name.clone(),
                    kind: "derivative_in_branch",
                    message: "implicit derivative / textureSample inside branch — uniformity hazard"
                        .to_string(),
                });
            }

            if !loop_stack.is_empty() && in_scope(line_no) {
                if let Some(arr) = local_arrays
                    .iter()
                    .find(|var_name| dynamic_index_of_var(trimmed, var_name))
                {
                    findings.push(Footgun {
                        line: line_no,
                        function: name.clone(),
                        kind: "dynamic_local_array_in_loop",
                        message: format!(
                            "dynamic index into local array `{arr}` inside loop — register-spill risk"
                        ),
                    });
                }
                let math_hits: Vec<&str> = EXPENSIVE_LOOP_MATH
                    .iter()
                    .copied()
                    .filter(|fn_name| has_call_token(trimmed, fn_name))
                    .collect();
                if !math_hits.is_empty() {
                    findings.push(Footgun {
                        line: line_no,
                        function: name.clone(),
                        kind: "expensive_math_in_loop",
                        message: format!(
                            "expensive math inside loop ({}) — hoist invariants if possible",
                            math_hits.join(", ")
                        ),
                    });
                }
            }

            if saw_texture_read && is_keyword_at(trimmed, "discard") && in_scope(line_no) {
                findings.push(Footgun {
                    line: line_no,
                    function: name.clone(),
                    kind: "late_discard",
                    message: "`discard` after texture access — can defeat early-Z rejection"
                        .to_string(),
                });
            }

            let mut line_loop_called = std::collections::BTreeSet::new();
            for callee in calls(trimmed) {
                if callee == name {
                    continue;
                }
                if let Some(callee_len) = fn_lines.get(callee) {
                    if *callee_len >= LARGE_HELPER_LINES {
                        let entry = call_counts
                            .entry(callee.to_string())
                            .or_insert((0, line_no));
                        entry.0 += 1;
                    }
                    if !loop_stack.is_empty()
                        && fn_has_loop.contains(callee)
                        && line_loop_called.insert(callee)
                        && in_scope(line_no)
                    {
                        findings.push(Footgun {
                            line: line_no,
                            function: name.clone(),
                            kind: "loop_calls_loop",
                            message: format!(
                                "loop calls `{callee}` (which also contains a loop) — O(N*M) risk"
                            ),
                        });
                    }
                }
            }

            let mut line_opens_loop = opens_loop;
            let mut line_opens_branch = opens_branch;
            for byte in raw_line.bytes() {
                match byte {
                    b'{' => {
                        brace_depth += 1;
                        if line_opens_loop {
                            loop_stack.push(brace_depth);
                            line_opens_loop = false;
                        }
                        if line_opens_branch {
                            branch_stack.push(brace_depth);
                            line_opens_branch = false;
                        }
                    }
                    b'}' => {
                        while loop_stack.last().is_some_and(|d| *d >= brace_depth) {
                            loop_stack.pop();
                        }
                        while branch_stack.last().is_some_and(|d| *d >= brace_depth) {
                            branch_stack.pop();
                        }
                        brace_depth = brace_depth.saturating_sub(1);
                    }
                    _ => {}
                }
            }
        }

        for (callee, (count, first_line)) in call_counts {
            if count >= FANOUT_CALL_WARN && in_scope(first_line) {
                let callee_len = fn_lines.get(&callee).copied().unwrap_or(0);
                findings.push(Footgun {
                    line: first_line,
                    function: name.clone(),
                    kind: "large_helper_fanout",
                    message: format!(
                        "large helper `{callee}` ({callee_len} lines) called {count}x — inlining / register-pressure risk"
                    ),
                });
            }
        }
    }
    findings.sort_by_key(|f| (f.line, f.kind));
    findings
}

/// One source cut with its static proof. A safe edit never needs a GPU
/// benchmark: an unreachable function cannot execute, and a duplicate pure
/// `let` in the same block has the same value as its first binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeEdit {
    pub name: String,
    pub start: usize,
    pub end: usize,
    pub before: String,
    pub after: String,
    pub proof: String,
}

/// Every function name with its byte range, scanning the masked source once.
fn ranges(source: &str) -> Vec<(String, usize, usize)> {
    let masked = masked(source);
    let bytes = masked.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(offset) = masked[at..].find("fn") {
        let fn_at = at + offset;
        if fn_token(bytes, fn_at)
            && let Some((start, end)) = name_after(bytes, fn_at)
            && let Some(open) = masked[end..].find('{').map(|offset| end + offset)
            && let Some(close) = matching_brace(&masked, open)
        {
            out.push((masked[start..end].to_string(), fn_at, close + 1));
            at = close + 1;
            continue;
        }
        at = fn_at + 2;
    }
    out
}

/// Identifiers followed by `(` in a masked body.
fn calls(body: &str) -> Vec<&str> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at].is_ascii_alphabetic() || bytes[at] == b'_' {
            let start = at;
            while at < bytes.len() && is_ident(bytes[at]) {
                at += 1;
            }
            let mut after = at;
            while after < bytes.len() && bytes[after].is_ascii_whitespace() {
                after += 1;
            }
            if bytes.get(after) == Some(&b'(') {
                out.push(&body[start..at]);
            }
        } else {
            at += 1;
        }
    }
    out
}

fn dynamic_indexes(body: &str) -> usize {
    let bytes = body.as_bytes();
    let mut count = 0usize;
    for (at, byte) in bytes.iter().enumerate() {
        if *byte != b'[' {
            continue;
        }
        let mut next = at + 1;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        if bytes
            .get(next)
            .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        {
            count += 1;
        }
    }
    count
}

/// The declared structs and their field-line counts. Approximate by design:
/// a review census, not a layout calculator.
fn struct_fields(masked: &str) -> std::collections::BTreeMap<String, usize> {
    let bytes = masked.as_bytes();
    let mut out = std::collections::BTreeMap::new();
    let mut at = 0usize;
    while let Some(offset) = masked[at..].find("struct") {
        let start = at + offset;
        if start > 0 && is_ident(bytes[start - 1]) {
            at = start + 6;
            continue;
        }
        let mut name_at = start + 6;
        while name_at < bytes.len() && bytes[name_at].is_ascii_whitespace() {
            name_at += 1;
        }
        let name_start = name_at;
        while name_at < bytes.len() && is_ident(bytes[name_at]) {
            name_at += 1;
        }
        let name = &masked[name_start..name_at];
        while name_at < bytes.len() && bytes[name_at].is_ascii_whitespace() {
            name_at += 1;
        }
        if bytes.get(name_at) != Some(&b'{') {
            at = start + 6;
            continue;
        }
        let Some(close) = matching_brace(masked, name_at) else {
            break;
        };
        let fields = masked[name_at + 1..close]
            .lines()
            .filter(|line| {
                let line = line.trim_start();
                !line.is_empty() && line.contains(':')
            })
            .count();
        out.insert(name.to_string(), fields);
        at = close + 1;
    }
    out
}

/// The by-value struct parameters: `fn f(hit: Hit)` is a copy; a
/// `ptr<function, Hit>` is not. A review count, not a verdict.
fn struct_params(
    source: &str,
    structs: &std::collections::BTreeMap<String, usize>,
) -> (usize, Option<(String, usize)>) {
    let masked = masked(source);
    let mut count = 0usize;
    let mut largest: Option<(String, usize)> = None;
    for (_, start, _) in ranges(source) {
        let Some(open) = masked[start..].find('(').map(|offset| start + offset) else {
            continue;
        };
        let mut depth = 0usize;
        let mut close = None;
        for (offset, byte) in masked[open..].bytes().enumerate() {
            match byte {
                b'(' => depth += 1,
                b')' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        close = Some(open + offset);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(close) = close else {
            continue;
        };
        let params = &masked[open + 1..close];
        // Split the parameter list at top-level commas; `array<a, 4>` and
        // `ptr<function, T>` carry commas inside angle brackets.
        let mut angle = 0usize;
        let mut paren = 0usize;
        let mut from = 0usize;
        for (at, byte) in params.bytes().enumerate() {
            match byte {
                b'<' => angle += 1,
                b'>' => angle = angle.saturating_sub(1),
                b'(' => paren += 1,
                b')' => paren = paren.saturating_sub(1),
                b',' if angle == 0 && paren == 0 => {
                    count_param(&params[from..at], structs, &mut count, &mut largest);
                    from = at + 1;
                }
                _ => {}
            }
        }
        count_param(&params[from..], structs, &mut count, &mut largest);
    }
    (count, largest)
}

fn count_param(
    param: &str,
    structs: &std::collections::BTreeMap<String, usize>,
    count: &mut usize,
    largest: &mut Option<(String, usize)>,
) {
    let Some((_, ty)) = param.rsplit_once(':') else {
        return;
    };
    let ty = ty.trim();
    if ty.starts_with("ptr<") || ty.starts_with("array<") {
        return;
    }
    let name: String = ty
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .collect();
    if let Some(fields) = structs.get(&name) {
        *count += 1;
        if largest.as_ref().is_none_or(|(_, known)| *fields > *known) {
            *largest = Some((name, *fields));
        }
    }
}

/// The review census for one shader module.
pub fn review(source: &str) -> Review {
    let masked = masked(source);
    let ranges = ranges(source);
    let names: std::collections::BTreeSet<&str> =
        ranges.iter().map(|(name, _, _)| name.as_str()).collect();
    let mut callees_by: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    let mut metrics = Vec::new();
    let mut dynamic = 0usize;
    let mut arrays = 0usize;
    let mut textures = 0usize;
    let structs = struct_fields(&masked);
    let (struct_copies, largest_struct) = struct_params(source, &structs);
    for (name, start, end) in &ranges {
        let body = &masked[*start..*end];
        let mut callees = 0usize;
        let mut called = Vec::new();
        for callee in calls(body) {
            if callee != name && names.contains(callee) {
                callees += 1;
                called.push(callee.to_string());
            }
        }
        callees_by.insert(name.clone(), called);
        let mut depth = 0usize;
        let mut deepest = 0usize;
        for byte in body.bytes() {
            match byte {
                b'{' => {
                    depth += 1;
                    deepest = deepest.max(depth);
                }
                b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        let dynamic_indexes = dynamic_indexes(body);
        let array_types = body.matches("array<").count();
        let texture_samples = body.matches("textureSample").count();
        dynamic += dynamic_indexes;
        arrays += array_types;
        textures += texture_samples;
        metrics.push(Metrics {
            name: name.clone(),
            lines: body.bytes().filter(|byte| *byte == b'\n').count() + 1,
            depth: deepest,
            callees,
            texture_samples,
            dynamic_indexes,
            array_types,
        });
    }
    // Reachability from the stage entry points, not just "has a caller": a
    // helper called only by a dead helper is dead too.
    let mut reachable: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut stack: Vec<String> = ranges
        .iter()
        .filter(|(name, _, _)| entry_point(source, name))
        .map(|(name, _, _)| name.clone())
        .collect();
    while let Some(name) = stack.pop() {
        if !reachable.insert(name.clone()) {
            continue;
        }
        if let Some(callees) = callees_by.get(&name) {
            stack.extend(callees.iter().cloned());
        }
    }
    let unused = ranges
        .iter()
        .map(|(name, _, _)| name.clone())
        .filter(|name| !reachable.contains(name))
        .collect();
    let mut largest: Vec<(String, usize)> = metrics
        .iter()
        .map(|metrics| (metrics.name.clone(), metrics.lines))
        .collect();
    largest.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    largest.truncate(5);
    let mut deepest: Vec<(String, usize)> = metrics
        .iter()
        .map(|metrics| (metrics.name.clone(), metrics.depth))
        .collect();
    deepest.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    deepest.truncate(5);
    Review {
        functions: ranges.len(),
        unused,
        largest,
        deepest,
        dynamic_indexes: dynamic,
        array_types: arrays,
        texture_samples: textures,
        struct_copies,
        largest_struct,
    }
}

fn line_bounds(source: &str, at: usize) -> (usize, usize) {
    let start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let end = source[at..]
        .find('\n')
        .map(|offset| at + offset + 1)
        .unwrap_or(source.len());
    (start, end)
}

/// The item start through attached attributes and comments, never a blank
/// separator. A removed function must not orphan its `@...` line.
fn item_start(source: &str, fn_at: usize) -> usize {
    let mut start = line_bounds(source, fn_at).0;
    while start > 0 {
        let prev_end = start - 1;
        let prev_start = source[..prev_end]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let line = source[prev_start..prev_end].trim();
        if line.is_empty() {
            break;
        }
        if line.starts_with('@')
            || line.starts_with("//")
            || line.starts_with("/*")
            || line.starts_with('*')
            || line.starts_with("*/")
        {
            start = prev_start;
        } else {
            break;
        }
    }
    start
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A single-line `let name = rhs;` whose rhs is a pure expression: no call,
/// constructor, or statement. Consecutive pure lets with identical rhs are
/// the duplicate-operation fold.
fn pure_let(trimmed: &str, original: &str, indent: &str) -> Option<(String, String, String)> {
    if original.contains("//") || original.contains("/*") {
        return None;
    }
    if !trimmed.starts_with("let ") || !trimmed.ends_with(';') {
        return None;
    }
    let rest = trimmed[4..trimmed.len() - 1].trim();
    let (name, rhs) = rest.split_once('=')?;
    let name = name.trim();
    let rhs = rhs.trim();
    if !is_name(name) || rhs.is_empty() {
        return None;
    }
    if rhs.contains('(') || rhs.contains('{') || rhs.contains(';') {
        return None;
    }
    Some((name.to_string(), rhs.to_string(), indent.to_string()))
}

fn has_attribute(source: &str, fn_at: usize) -> bool {
    let start = item_start(source, fn_at);
    source[start..fn_at]
        .lines()
        .any(|line| line.trim_start().starts_with('@'))
}

/// Safe source cuts with static proofs:
/// - an unreachable helper cannot run from any `@vertex`/`@fragment`/`@compute`
///   root;
/// - adjacent pure `let`s with an identical rhs can reuse the first binding.
///
/// No entry point means no proof root: refuse rather than cut every function.
pub fn safe_edits(source: &str) -> Result<Vec<SafeEdit>, String> {
    let ranges = ranges(source);
    if !ranges
        .iter()
        .any(|(name, _, _)| entry_point(source, name))
    {
        return Err(
            "no @vertex/@fragment/@compute entry point: no safe cut root".to_string(),
        );
    }
    let masked = masked(source);
    let names: std::collections::BTreeSet<String> =
        ranges.iter().map(|(name, _, _)| name.clone()).collect();
    let mut roots: std::collections::BTreeSet<String> = ranges
        .iter()
        .filter(|(name, start, _)| {
            entry_point(source, name) || has_attribute(source, *start)
        })
        .map(|(name, _, _)| name.clone())
        .collect();
    // A global initializer can call a helper outside every function body; it
    // is a root too. Blank the function ranges before scanning.
    let mut global = masked.as_bytes().to_vec();
    for (_, start, end) in &ranges {
        global[*start..*end].fill(b' ');
    }
    let global = String::from_utf8_lossy(&global);
    for callee in calls(&global) {
        if names.contains(callee) {
            roots.insert(callee.to_string());
        }
    }
    let mut callees_by: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (name, start, end) in &ranges {
        for callee in calls(&masked[*start..*end]) {
            if names.contains(callee) {
                callees_by
                    .entry(name.clone())
                    .or_default()
                    .push(callee.to_string());
            }
        }
    }
    let mut reachable = roots.clone();
    let mut stack: Vec<String> = roots.into_iter().collect();
    while let Some(name) = stack.pop() {
        if let Some(callees) = callees_by.get(&name) {
            for callee in callees {
                if reachable.insert(callee.clone()) {
                    stack.push(callee.clone());
                }
            }
        }
    }
    let unused: std::collections::BTreeSet<String> = names
        .into_iter()
        .filter(|name| !reachable.contains(name))
        .collect();
    let mut edits = Vec::new();
    for (name, start, end) in &ranges {
        if !unused.contains(name) {
            continue;
        }
        let start = item_start(source, *start);
        let end = if source[*end..].starts_with('\n') {
            *end + 1
        } else {
            *end
        };
        edits.push(SafeEdit {
            name: format!("unused fn {name}"),
            before: source[start..end].to_string(),
            after: String::new(),
            proof: format!(
                "`{name}` is unreachable from every stage entry point, attribute root, and global initializer"
            ),
            start,
            end,
        });
    }
    for (name, start, end) in &ranges {
        if unused.contains(name) {
            continue;
        }
        let mut at = *start;
        let end = *end;
        let mut previous: Option<(String, String, String)> = None;
        while at < end {
            let (line_start, line_end) = line_bounds(source, at);
            if line_end <= at {
                break;
            }
            let original = &source[line_start..line_end];
            let code = &masked[line_start..line_end];
            let trimmed = code.trim();
            let indent = &code[..code.len() - code.trim_start().len()];
            if let Some((let_name, rhs, indent)) = pure_let(trimmed, original, indent) {
                if let Some((previous_rhs, previous_name, previous_indent)) = &previous
                    && previous_rhs == &rhs
                    && previous_indent == &indent
                    && previous_name != &let_name
                {
                    let newline = if original.ends_with("\r\n") {
                        "\r\n"
                    } else if original.ends_with('\n') {
                        "\n"
                    } else {
                        ""
                    };
                    edits.push(SafeEdit {
                        name: format!("duplicate let {let_name} -> {previous_name}"),
                        before: original.to_string(),
                        after: format!("{indent}let {let_name} = {previous_name};{newline}"),
                        proof: format!(
                            "adjacent pure `let` with the same right-hand side; `{previous_name}` is in scope"
                        ),
                        start: line_start,
                        end: line_end,
                    });
                }
                previous = Some((rhs, let_name, indent));
            } else {
                previous = None;
            }
            at = line_end;
        }
    }
    edits.sort_by_key(|edit| edit.start);
    let mut kept = Vec::new();
    let mut last_end = 0;
    for edit in edits {
        if edit.start >= last_end {
            last_end = edit.end;
            kept.push(edit);
        }
    }
    Ok(kept)
}

/// Apply non-overlapping safe edits in source order.
pub fn apply_edits(source: &str, edits: &[SafeEdit]) -> String {
    let mut ordered: Vec<&SafeEdit> = edits.iter().filter(|edit| edit.start < edit.end).collect();
    ordered.sort_by_key(|edit| edit.start);
    let mut out = source.to_string();
    for edit in ordered.into_iter().rev() {
        out.replace_range(edit.start..edit.end.min(out.len()), &edit.after);
    }
    out
}

/// The WGSL adapter's syntax surface for the shared engine.
pub struct WgslAdapter;

pub static ADAPTER: WgslAdapter = WgslAdapter;

impl rheo_reason::adapter::CodeAdapter for WgslAdapter {
    fn name(&self) -> &'static str {
        "WGSL"
    }

    fn optimize_kind(&self) -> rheo_reason::adapter::OptimizeKind {
        rheo_reason::adapter::OptimizeKind::Wgsl
    }

    fn function_names(&self, source: &str) -> Vec<String> {
        function_names(source)
    }

    fn function_range(&self, source: &str, name: &str) -> Option<(usize, usize)> {
        function_range(source, name)
    }

    fn explain(&self, source: &str, name: &str) -> Result<String, String> {
        let slice = function_slice(source, name)
            .ok_or_else(|| format!("`{name}` is not a function"))?;
        rheo_rust::code_prose::explain_function(slice)
    }

    fn entry_point(&self, source: &str, name: &str) -> bool {
        entry_point(source, name)
    }

    fn declaration_contract(&self, source: &str, name: &str) -> Result<String, String> {
        let slice = function_slice(source, name)
            .ok_or_else(|| format!("no source declaration for `{name}`"))?;
        let open = slice
            .find('{')
            .ok_or_else(|| format!("`{name}` has no body"))?;
        let found = rheo_reason::adapter::declared(name, &slice[..open], true, true)
            .map_err(|reason| reason.label())?;
        Ok(rheo_reason::adapter::declaration_sentence(
            &found,
            rheo_reason::adapter::AbsentReturn::Nothing,
        ))
    }

    fn declaration_signature(
        &self,
        _source: &str,
        _name: &str,
    ) -> Result<(rheo_reason::adapter::Signature, usize), String> {
        Err("WGSL has no declaration contract yet".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHADER: &str = "\
// fn commented(c: u32) -> u32 { return c; }
/* outer /* nested */ fn hidden() {} */
struct Camera { position: vec4<f32>, }

@group(0) @binding(0) var<uniform> camera: Camera;

/// A helper.
fn pulse(p: vec3<f32>) -> f32 {
    if (p.x > 0.0) {
        return p.x;
    }
    let band = sin(p.y);
    return band;
}

@compute @workgroup_size(4, 4, 4)
fn update(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x == 0u) { return; }
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(0.0);
}
";

    #[test]
    fn names_skip_comments_and_strings() {
        assert_eq!(function_names(SHADER), ["pulse", "update", "vs"]);
    }

    #[test]
    fn a_slice_is_the_whole_body_and_skips_nested_braces() {
        let pulse = function_slice(SHADER, "pulse").expect("pulse");
        assert!(pulse.starts_with("fn pulse("), "{pulse}");
        assert!(pulse.contains("let band = sin(p.y);"), "{pulse}");
        assert!(pulse.ends_with('}'), "{pulse}");
        assert!(!pulse.contains("fn update"), "{pulse}");
        assert!(function_slice(SHADER, "hidden").is_none());
        assert!(function_slice(SHADER, "commented").is_none());
    }

    #[test]
    fn a_stage_attribute_is_an_entry_point() {
        assert!(entry_point(SHADER, "update"));
        assert!(entry_point(SHADER, "vs"));
        assert!(!entry_point(SHADER, "pulse"));
        assert!(!entry_point(SHADER, "hidden"));
    }

    #[test]
    fn the_review_finds_unused_helpers_and_structural_facts() {
        let source = r#"
struct Big {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
}

fn used(x: u32) -> u32 { return x; }
fn unused_helper() -> u32 { return 1u; }
fn caller() -> u32 { return used(1u); }
fn sample(t: texture_2d<f32>, s: sampler) -> vec4<f32> {
    return textureSample(t, s, vec2<f32>(0.0));
}

fn takes_big(x: Big) -> f32 { return x.a; }
@compute @workgroup_size(1)
fn main() {
    var<workgroup> data: array<u32, 8>;
    let i = 0u;
    if (data[i] > 0u) { if (data[1] > 0u) { } }
    caller();
}
"#;
        let review = review(source);
        assert_eq!(review.functions, 6, "{review:?}");
        assert!(review.unused.contains(&"unused_helper".to_string()), "{review:?}");
        assert!(review.unused.contains(&"sample".to_string()), "{review:?}");
        assert!(!review.unused.contains(&"used".to_string()), "{review:?}");
        assert!(!review.unused.contains(&"main".to_string()), "{review:?}");
        assert!(review.array_types >= 1, "{review:?}");
        assert!(review.texture_samples >= 1, "{review:?}");
        assert!(review.dynamic_indexes >= 1, "{review:?}");
        assert!(review.struct_copies >= 1, "{review:?}");
        assert_eq!(review.largest_struct, Some(("Big".to_string(), 4)), "{review:?}");
        assert!(review.largest.iter().any(|(name, _)| name == "sample"), "{review:?}");
        assert!(review.deepest[0].1 >= 3, "{review:?}");
    }

    #[test]
    fn safe_edits_cut_unreachable_functions_and_duplicate_lets() {
        let source = r#"
@group(0) @binding(0) var<uniform> camera: Camera;

fn dead() -> f32 {
    return 1.0;
}

@compute @workgroup_size(1)
fn main() {
    let d = 2.0;
    let a = d * d;
    let b = d * d;
    let c = a + b;
}
"#;
        let edits = safe_edits(source).expect("safe edits");
        assert!(
            edits.iter().any(|edit| edit.name == "unused fn dead"),
            "{edits:?}"
        );
        assert!(
            edits
                .iter()
                .any(|edit| edit.name == "duplicate let b -> a"),
            "{edits:?}"
        );
        let edited = apply_edits(source, &edits);
        assert!(!edited.contains("fn dead"), "{edited}");
        assert!(edited.contains("let b = a;"), "{edited}");
        assert!(edited.contains("let c = a + b;"), "{edited}");
    }

    #[test]
    fn safe_edits_refuse_without_an_entry_point() {
        let error = safe_edits("fn helper() -> f32 { return 1.0; }").expect_err("no root");
        assert!(error.contains("no @vertex/@fragment/@compute"), "{error}");
    }

    #[test]
    fn safe_edits_keep_a_helper_called_by_a_global_initializer() {
        let source = r#"
const VALUE: f32 = helper();
fn helper() -> f32 { return 1.0; }
@compute @workgroup_size(1)
fn main() {
    let x = VALUE;
}
"#;
        let edits = safe_edits(source).expect("safe edits");
        assert!(
            !edits.iter().any(|edit| edit.name == "unused fn helper"),
            "{edits:?}"
        );
    }

    #[test]
    fn safe_edits_keep_a_reachable_helper() {
        let source = r#"
fn helper() -> f32 { return 1.0; }
@compute @workgroup_size(1)
fn main() {
    let x = helper();
}
"#;
        assert!(safe_edits(source).expect("safe edits").is_empty());
    }

    #[test]
    fn a_brace_in_a_comment_does_not_close_the_body() {
        let source = "fn f() -> u32 {\n    // }\n    /* } */\n    return 1u;\n}\nfn g() {}\n";
        let slice = function_slice(source, "f").expect("f");
        assert!(slice.contains("return 1u;"), "{slice}");
        assert!(!slice.contains("fn g"), "{slice}");
    }

    #[test]
    fn footguns_detects_loop_memory_stage_hazards_and_respects_line_ranges() {
        let source = r#"
fn inner_loop(n: u32) -> f32 {
    var acc = 0.0;
    for (var j = 0u; j < n; j = j + 1u) {
        acc = acc + f32(j);
    }
    return acc;
}

@fragment
fn fs_main(uv: vec2<f32>, flag: bool) -> @location(0) vec4<f32> {
    var cache: array<f32, 32>;
    var sum = 0.0;
    for (var i = 0u; i < 64u; i = i + 1u) {
        for (var k = 0u; k < 4u; k = k + 1u) {
            sum = sum + textureSample(tex, samp, uv).r;
            sum = sum + cache[i];
            sum = sum + pow(sum, 2.2);
            sum = sum + inner_loop(k);
        }
    }
    if (flag) {
        sum = sum + dpdx(uv.x);
    }
    let c = textureSampleLevel(tex, samp, uv, 0.0);
    if (c.a < 0.5) {
        discard;
    }
    return vec4<f32>(sum);
}
"#;
        let all = footguns(source, None);
        let kinds: Vec<&str> = all.iter().map(|f| f.kind).collect();
        for expected in [
            "large_local_array",
            "high_bound_loop",
            "nested_loop",
            "texture_in_loop",
            "dynamic_local_array_in_loop",
            "expensive_math_in_loop",
            "loop_calls_loop",
            "derivative_in_branch",
            "late_discard",
        ] {
            assert!(kinds.contains(&expected), "missing {expected}: {all:?}");
        }
        let scoped = footguns(source, Some(&[(12, 12)]));
        assert!(
            scoped.iter().all(|f| f.line == 12),
            "expected only line 12 findings: {scoped:?}"
        );
        assert!(
            scoped.iter().any(|f| f.kind == "large_local_array"),
            "{scoped:?}"
        );

        let clean = r#"
@fragment
fn fs_clean(uv: vec2<f32>) -> @location(0) vec4<f32> {
    let c = textureSampleLevel(tex, samp, uv, 0.0);
    var small: array<f32, 4>;
    small[0] = c.r;
    return vec4<f32>(small[0]);
}
"#;
        assert!(footguns(clean, None).is_empty(), "{:?}", footguns(clean, None));
    }
}
