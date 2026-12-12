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
    fn a_brace_in_a_comment_does_not_close_the_body() {
        let source = "fn f() -> u32 {\n    // }\n    /* } */\n    return 1u;\n}\nfn g() {}\n";
        let slice = function_slice(source, "f").expect("f");
        assert!(slice.contains("return 1u;"), "{slice}");
        assert!(!slice.contains("fn g"), "{slice}");
    }
}
