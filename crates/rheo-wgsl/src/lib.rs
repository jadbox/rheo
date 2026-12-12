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
    fn a_brace_in_a_comment_does_not_close_the_body() {
        let source = "fn f() -> u32 {\n    // }\n    /* } */\n    return 1u;\n}\nfn g() {}\n";
        let slice = function_slice(source, "f").expect("f");
        assert!(slice.contains("return 1u;"), "{slice}");
        assert!(!slice.contains("fn g"), "{slice}");
    }
}
