//! One reader for a named function in Rust source.
//!
//! The slice is `fn <name>(…) { … }` with balanced braces; the contract is the
//! `///` block immediately above the function's own line (attributes may
//! intervene). Four hand copies of this logic had drifted apart; this is the
//! one.

/// Every literal `fn <name>` item, once, in source order. A `fn` inside a
/// string or comment is not an item.
pub fn function_names(source: &str) -> Vec<String> {
    function_entries(source)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// A function item's printed name and the byte offset of its `fn`.
///
/// The name is the audit's name, so the tool cannot print a name it cannot
/// then resolve: a name that occurs more than once is qualified by its owner
/// (`Item.label`), because a bare duplicate silently drops a body. A name
/// that occurs once stays bare (`get`), not `Store.get`. Functions inside
/// inline modules always carry their module path (`tests::checks`).
pub fn function_entries(source: &str) -> Vec<(String, usize)> {
    let code = crate::test_contract::code_only(source);
    let owners = owner_blocks(source);
    let modules = module_blocks(source);
    let mut found: Vec<(String, usize)> = Vec::new();
    let mut from = 0usize;
    while let Some(at) = code[from..].find("fn ") {
        let at = from + at;
        from = at + 3;
        let line_start = code[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
        let prefix = code[line_start..at].trim();
        let item = prefix.is_empty()
            || prefix.split_whitespace().all(|word| {
                matches!(
                    word,
                    "pub" | "pub(crate)" | "async" | "const" | "unsafe" | "extern" | "default"
                )
            });
        if !item {
            continue;
        }
        let name: String = source[at + 3..]
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        if !name.is_empty() {
            found.push((name, at));
        }
    }
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (name, _) in &found {
        *counts.entry(name.clone()).or_default() += 1;
    }
    let mut out: Vec<(String, usize)> = Vec::new();
    for (name, at) in found {
        let mut printed = if counts.get(&name).copied().unwrap_or(0) > 1 {
            match enclosing_owner(&owners, at) {
                Some(owner) => format!("{owner}.{name}"),
                None => name,
            }
        } else {
            name
        };
        let module = enclosing_module(&modules, at);
        if !module.is_empty() {
            printed = format!("{module}::{printed}");
        }
        if !out.iter().any(|(known, _)| known == &printed) {
            out.push((printed, at));
        }
    }
    out
}

/// An `impl`/`trait` block: the owner name the audit prints and its extent.
struct OwnerBlock {
    name: String,
    open: usize,
    close: usize,
    /// An `impl Trait for T` or a `trait` block: required scaffolding, not a
    /// free-standing operation a caller could hoist.
    trait_impl: bool,
}

/// The `impl`/`trait` blocks of one source, parsed once so a per-body scan
/// does not re-mask the whole file for every function.
pub struct OwnerIndex {
    blocks: Vec<OwnerBlock>,
}

impl OwnerIndex {
    pub fn new(source: &str) -> Self {
        Self {
            blocks: owner_blocks(source),
        }
    }

    /// The innermost owner and whether it is a trait impl (or trait block).
    pub fn enclosing_owner_and_trait_at(&self, at: usize) -> (Option<String>, bool) {
        match self
            .blocks
            .iter()
            .filter(|block| block.open < at && at < block.close)
            .max_by_key(|block| block.open)
        {
            Some(block) => (Some(block.name.clone()), block.trait_impl),
            None => (None, false),
        }
    }
}

/// The innermost `impl`/`trait` owner containing `at`: the type a method
/// belongs to, so two constructors of different types never share a key.
pub fn enclosing_owner_at(source: &str, at: usize) -> Option<String> {
    enclosing_owner_and_trait_at(source, at).0
}

/// The innermost owner and whether it is a trait impl (or a trait block), in
/// one parse: the owner types a body, the flag says whether the body is the
/// required scaffolding of a trait rather than a hoistable operation.
pub fn enclosing_owner_and_trait_at(source: &str, at: usize) -> (Option<String>, bool) {
    OwnerIndex::new(source).enclosing_owner_and_trait_at(at)
}

/// The innermost `impl`/`trait` block containing `at`.
fn enclosing_owner(blocks: &[OwnerBlock], at: usize) -> Option<&str> {
    blocks
        .iter()
        .filter(|block| block.open < at && at < block.close)
        .max_by_key(|block| block.open)
        .map(|block| block.name.as_str())
}

struct ModuleBlock {
    name: String,
    open: usize,
    close: usize,
}

/// The module path containing `at`: `outer::inner` for a function inside
/// inline modules, empty at file scope.
fn enclosing_module(blocks: &[ModuleBlock], at: usize) -> String {
    let mut containing: Vec<&ModuleBlock> = blocks
        .iter()
        .filter(|block| block.open < at && at < block.close)
        .collect();
    containing.sort_by_key(|block| block.open);
    containing
        .iter()
        .map(|block| block.name.as_str())
        .collect::<Vec<_>>()
        .join("::")
}

/// Every inline `mod name { … }` block. Out-of-line `mod name;` declarations
/// have no body here.
fn module_blocks(source: &str) -> Vec<ModuleBlock> {
    let mask = code_mask(source);
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(at) = keyword_at(source, &mask, "mod", from) {
        from = at + 3;
        let Some(name_start) = source[from..]
            .char_indices()
            .find(|(_, ch)| !ch.is_whitespace())
            .map(|(offset, _)| from + offset)
        else {
            break;
        };
        let name: String = source[name_start..]
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        if name.is_empty() {
            continue;
        }
        let after_name = name_start + name.len();
        let Some(brace) = source[after_name..]
            .char_indices()
            .find(|(offset, ch)| {
                let at = after_name + offset;
                mask.get(at).copied().unwrap_or(false) && !ch.is_whitespace()
            })
            .map(|(offset, _)| after_name + offset)
        else {
            break;
        };
        if source.as_bytes().get(brace) != Some(&b'{') {
            continue;
        }
        if let Some(close) = masked_brace(source, &mask, brace) {
            out.push(ModuleBlock {
                name,
                open: brace,
                close,
            });
        }
    }
    out
}

/// Every `impl`/`trait` block with the owner's printed name.
fn owner_blocks(source: &str) -> Vec<OwnerBlock> {
    let mask = code_mask(source);
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some((at, keyword)) = next_owner(source, &mask, from) {
        from = at + keyword.len();
        let Some(open) = find_code(source, &mask, "{", from) else {
            break;
        };
        // A declaration (`impl Trait for T;`) has no block.
        if find_code(source, &mask, ";", from).is_some_and(|semi| semi < open) {
            from = open + 1;
            continue;
        }
        let header = &source[at + keyword.len()..open];
        let Some(name) = owner_name(header) else {
            from = open + 1;
            continue;
        };
        let Some(close) = masked_brace(source, &mask, open) else {
            break;
        };
        let trait_impl = keyword == "trait" || header.contains(" for ");
        out.push(OwnerBlock {
            name,
            open,
            close,
            trait_impl,
        });
        from = open + 1;
    }
    out
}

/// The next `impl`/`trait` keyword at a token boundary.
fn next_owner<'a>(source: &'a str, mask: &[bool], from: usize) -> Option<(usize, &'a str)> {
    let impl_at = keyword_at(source, mask, "impl", from);
    let trait_at = keyword_at(source, mask, "trait", from);
    match (impl_at, trait_at) {
        (Some(left), Some(right)) if left < right => Some((left, "impl")),
        (Some(_), Some(right)) => Some((right, "trait")),
        (Some(left), None) => Some((left, "impl")),
        (None, Some(right)) => Some((right, "trait")),
        (None, None) => None,
    }
}

/// A keyword in code, with an identifier boundary on both sides.
fn keyword_at(source: &str, mask: &[bool], needle: &str, from: usize) -> Option<usize> {
    let mut at = from;
    loop {
        let found = find_code(source, mask, needle, at)?;
        at = found + needle.len();
        let before = !source[..found].ends_with(|ch: char| ch.is_alphanumeric() || ch == '_');
        let after = source[at..].chars().next();
        let after = after.is_none_or(|ch| ch.is_whitespace() || ch == '<');
        if before && after {
            return Some(found);
        }
    }
}

/// The owner a header names: the target of `impl … for X`, else the type the
/// trait or inherent block is for. A path takes its last segment.
fn owner_name(header: &str) -> Option<String> {
    let target = match header.rsplit_once(" for ") {
        Some((_, target)) => target,
        None => {
            let text = header.trim_start();
            if text.starts_with('<') {
                skip_generics(text).unwrap_or(text)
            } else {
                text
            }
        }
    };
    let name: String = target
        .trim_start()
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == ':')
        .collect();
    let name = name.rsplit("::").next().unwrap_or(&name);
    (!name.is_empty()).then(|| name.to_string())
}

/// The brace extent of the block opened at `open`.
fn masked_brace(source: &str, mask: &[bool], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in source[open..].char_indices() {
        if !mask[open + offset] {
            continue;
        }
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// The source with every `#[cfg(test)]` module removed. Two files with the
/// same production text compare equal whatever their test layout.
pub fn without_tests(source: &str) -> String {
    let mut out = source.to_string();
    for (start, end) in cfg_test_ranges(source).into_iter().rev() {
        out.replace_range(start..=end, "");
    }
    out
}

/// Every top-level `#[cfg(test)]` item from source, in order. Returns `None`
/// when a test item is nested (moving it to the end would change its module
/// path), so callers can fall back to function-level reversion.
pub fn tests_source(source: &str) -> Option<String> {
    let mask = code_mask(source);
    let ranges = cfg_test_ranges_masked(source, &mask);
    let mut blocks = Vec::new();
    for (start, end) in ranges {
        let mut depth = 0i32;
        for (at, ch) in source[..start].char_indices() {
            if !mask.get(at).copied().unwrap_or(false) {
                continue;
            }
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        if depth != 0 {
            return None;
        }
        blocks.push(&source[start..=end]);
    }
    Some(blocks.join("\n\n"))
}

/// The literal functions outside `#[cfg(test)]` modules.
pub fn library_function_names(source: &str) -> Vec<String> {
    library_function_slices(source)
        .into_iter()
        .map(|(name, _, _)| name)
        .collect()
}

/// Every literal function with a body, including tests and nested modules,
/// parsed against one mask.
pub fn function_slices(source: &str) -> Vec<(String, usize, usize)> {
    let mask = code_mask(source);
    function_slices_masked(source, &mask, true)
}

/// Functions carrying a test attribute (`#[test]`, `#[tokio::test]`, …).
pub fn test_function_slices(source: &str) -> Vec<(String, usize, usize)> {
    function_slices(source)
        .into_iter()
        .filter(|(_, at, _)| has_test_attribute(source, *at))
        .collect()
}

fn has_test_attribute(source: &str, at: usize) -> bool {
    let Some(mut end) = source[..at].rfind('\n') else {
        return false;
    };
    loop {
        let start = source[..end]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let line = source[start..end].trim();
        if line.starts_with("#[") {
            if line.contains("test") {
                return true;
            }
        } else if !(line.is_empty()
            || line.starts_with("//")
            || line.starts_with('*')
            || line.starts_with("/*"))
        {
            return false;
        }
        if start == 0 {
            return false;
        }
        end = start - 1;
    }
}

/// The library functions with their byte ranges, parsed against one mask.
/// A caller that walks every function must not re-mask the whole file per
/// name: on a large file that is quadratic (a 17k-line file took minutes).
pub fn library_function_slices(source: &str) -> Vec<(String, usize, usize)> {
    let mask = code_mask(source);
    function_slices_masked(source, &mask, false)
}

fn function_slices_masked(
    source: &str,
    mask: &[bool],
    include_tests: bool,
) -> Vec<(String, usize, usize)> {
    let excluded_tests = if include_tests {
        Vec::new()
    } else {
        cfg_test_ranges_masked(source, mask)
    };
    // A `fn` inside `macro_rules!` is template text, not a function: its body
    // is a fragment and its braces are the macro's.
    let templates = block_ranges_masked(source, mask, "macro_rules!");
    function_entries(source)
        .into_iter()
        .filter(|(_, at)| {
            !excluded_tests
                .iter()
                .any(|(start, end)| at >= start && at <= end)
                && !templates
                    .iter()
                    .any(|(start, end)| at >= start && at <= end)
        })
        // A declaration with no body (a trait method) is not a function here.
        .filter_map(|(name, at)| {
            let slice = cut_function_masked(source, mask, at)?;
            Some((name, at, at + slice.len()))
        })
        .collect()
}

fn cfg_test_ranges(source: &str) -> Vec<(usize, usize)> {
    block_ranges(source, "#[cfg(test)]")
}

fn cfg_test_ranges_masked(source: &str, mask: &[bool]) -> Vec<(usize, usize)> {
    block_ranges_masked(source, mask, "#[cfg(test)]")
}

/// The brace extent of every `needle` in code, from the needle to its close.
fn block_ranges(source: &str, needle: &str) -> Vec<(usize, usize)> {
    // The mask, not `code_only`: a `'{'` or `'}'` in a char literal is data,
    // and counting it truncates the range, letting test functions through.
    let mask = code_mask(source);
    block_ranges_masked(source, &mask, needle)
}

fn block_ranges_masked(source: &str, mask: &[bool], needle: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(at) = find_code(source, mask, needle, from) {
        from = at + needle.len();
        // A `#[cfg(test)]` on a statement (`use ...;`) is that statement, not
        // a block that runs to the next brace; treating it as a block removed
        // production code and made a derive change look test-only.
        let mut open = None;
        let mut semi = None;
        for (offset, ch) in source[at..].char_indices() {
            if !mask[at + offset] {
                continue;
            }
            match ch {
                ';' => {
                    semi = Some(at + offset);
                    break;
                }
                '{' => {
                    open = Some(at + offset);
                    break;
                }
                _ => {}
            }
        }
        if let Some(semi) = semi {
            out.push((at, semi));
            from = semi + 1;
            continue;
        }
        let Some(open) = open else {
            continue;
        };
        let mut depth = 0usize;
        for (offset, ch) in source[open..].char_indices() {
            if !mask[open + offset] {
                continue;
            }
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        out.push((at, open + offset));
                        from = open + offset + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// The first occurrence of `needle` whose start is code.
fn find_code(text: &str, mask: &[bool], needle: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(found) = text[at..].find(needle) {
        let candidate = at + found;
        if mask[candidate] {
            return Some(candidate);
        }
        at = candidate + needle.len();
    }
    None
}

/// Skip a balanced `<…>` generic list at the start of `text`, returning what
/// follows the closing `>`.
fn skip_generics(text: &str) -> Option<&str> {
    if !text.starts_with('<') {
        return None;
    }
    let mut depth = 0usize;
    for (at, ch) in text.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[at + 1..]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Resolve one printed name: exact first, then a unique module-suffix for a
/// bare request. A duplicate bare name refuses instead of picking a body.
fn function_entry(source: &str, name: &str) -> Option<(String, usize)> {
    let entries = function_entries(source);
    if let Some((printed, at)) = entries.iter().find(|(printed, _)| printed == name) {
        return Some((printed.clone(), *at));
    }
    if name.contains('.') || name.contains("::") {
        return None;
    }
    let suffix = format!("::{name}");
    let mut matches = entries
        .iter()
        .filter(|(printed, _)| printed.ends_with(&suffix));
    let (printed, at) = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some((printed.clone(), *at))
}

pub fn function_slice<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    // Resolve the printed name exactly: `Item.label` is the body inside
    // `Item`'s block, and a bare `label` that occurs twice is not a name the
    // audit prints, so it refuses instead of silently dropping a body.
    let (_, at) = function_entry(source, name)?;
    cut_function(source, at)
}

/// The byte range of a named Rust function item. It comes from the same
/// entry resolution as [`function_slice`], so a duplicate slice cannot move
/// the range to an earlier body.
pub fn function_range(source: &str, name: &str) -> Option<(usize, usize)> {
    let (_, at) = function_entry(source, name)?;
    let slice = cut_function(source, at)?;
    Some((at, at + slice.len()))
}

/// A function item: from its line start (including visibility, doc comments
/// and attributes) through its closing brace.
pub fn function_item<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let (_, at) = function_entry(source, name)?;
    let start = item_start(source, at);
    let end = at + cut_function(source, at)?.len();
    Some(&source[start..end])
}

/// The scalar writer shape: `fn name(bytes: &mut Vec<u8>, value: T)` whose
/// body is exactly `bytes.extend_from_slice(&value.to_le_bytes());`. Four such
/// functions differ only in `T`; one macro emits them and the duplicate bodies
/// disappear from the source.
pub struct ScalarWriters {
    /// The emitted macro block and invocations, ready to replace the functions.
    pub block: String,
    /// The function names the block defines.
    pub names: Vec<String>,
    /// The byte spans of the originals, in order.
    pub spans: Vec<(usize, usize)>,
}

/// The item's start: the `fn` line, walked back over its doc comment and
/// attributes so removing the item removes its documentation too.
fn item_start(source: &str, at: usize) -> usize {
    let mut start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    loop {
        let Some(previous) = start.checked_sub(1) else {
            return start;
        };
        let line_start = source[..previous]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let line = source[line_start..previous].trim_start();
        // Inner docs/attributes (`//!`, `#![...]`) belong to the enclosing
        // module, never to the first item after them.
        if line.starts_with("///") || line.starts_with("#[") {
            start = line_start;
        } else {
            return start;
        }
    }
}

/// Whether a slice is the scalar-writer body over `bytes` and `value`.
fn scalar_writer_body(slice: &str) -> bool {
    let Some(open) = slice.find('{') else {
        return false;
    };
    let body = slice[open + 1..]
        .trim_end_matches('}')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    body == "bytes.extend_from_slice(&value.to_le_bytes());"
}

/// The scalar type a parameter declares, if it is a fixed-width scalar.
fn scalar_type(slice: &str) -> Option<String> {
    let header = slice.split_once('{')?.0;
    let params = header.split_once('(')?.1.split_once(')')?.0;
    let (bytes, value) = params.split_once(',')?;
    if bytes.split_whitespace().collect::<Vec<_>>().join(" ") != "bytes: &mut Vec<u8>" {
        return None;
    }
    let ty = value.trim().strip_prefix("value:").map(str::trim)?;
    const SCALARS: [&str; 14] = [
        "u8", "u16", "u32", "u64", "u128", "i8", "i16", "i32", "i64", "i128", "f32", "f64",
        "usize", "isize",
    ];
    SCALARS.contains(&ty).then(|| ty.to_string())
}

/// The scalar-writer group in one file, as one macro plus its invocations.
pub fn scalar_writers(source: &str) -> Option<ScalarWriters> {
    if source.contains("macro_rules! write_le") {
        return None;
    }
    let mut members: Vec<(String, String, usize, usize)> = Vec::new(); // name, type, start, end
    for (printed, at) in function_entries(source) {
        let Some(slice) = function_slice(source, &printed) else {
            continue;
        };
        if !scalar_writer_body(slice) {
            continue;
        }
        let Some(ty) = scalar_type(slice) else {
            continue;
        };
        members.push((printed, ty, item_start(source, at), at + slice.len()));
    }
    if members.len() < 2 {
        return None;
    }
    members.sort_by_key(|(_, _, start, _)| *start);
    let mut block = String::from(
        "macro_rules! write_le {\n    ($name:ident, $ty:ty) => {\n        fn $name(bytes: &mut Vec<u8>, value: $ty) {\n            bytes.extend_from_slice(&value.to_le_bytes());\n        }\n    };\n}\n",
    );
    for (name, ty, _, _) in &members {
        block.push_str(&format!("write_le!({name}, {ty});\n"));
    }
    Some(ScalarWriters {
        block,
        names: members.iter().map(|(name, _, _, _)| name.clone()).collect(),
        spans: members
            .iter()
            .map(|(_, _, start, end)| (*start, *end))
            .collect(),
    })
}

/// One identical-body pair in one file: the kept definition and the copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdenticalPair {
    /// The printed name of the retained function.
    pub kept: String,
    /// The printed name of the copy (the same name for a redefinition).
    pub copy: String,
    /// The byte span of the copy's item (attributes/doc comments included).
    pub start: usize,
    pub end: usize,
}

/// Functions in one file with an identical signature and body. A method in a
/// different `impl` is not a pair: `self` binds different types. Only the
/// free-function shape is comparable, and a same-file copy needs no import.
pub fn identical_pairs(source: &str) -> Vec<IdenticalPair> {
    let entries = function_entries(source);
    let mut seen: Vec<(String, String, String, usize)> = Vec::new(); // (header, body, printed, at)
    let mut out = Vec::new();
    for (printed, at) in entries {
        // A public name is API, not a copy: removing it or renaming its call
        // sites is a contract change, whatever the line delta. Measured: the
        // dzog3d `theme.rs` pair (`bundle_camera -> parse_camera_public`, both
        // `pub fn`) was −4 lines and a public rename. `pub(crate)`/`pub(super)`
        // stay inside the crate, so the one-helper-by-path cut is allowed.
        if external_public(source, at) {
            continue;
        }
        let Some(slice) = cut_function(source, at) else {
            continue;
        };
        if slice.contains("self") {
            continue;
        }
        let (header, body) = match slice.split_once('{') {
            Some((header, body)) => (header, body),
            None => continue,
        };
        // The name is not part of the signature: `fn first(` and
        // `fn second(` are one signature when their parameters and return
        // match.
        let header = header.split_whitespace().collect::<Vec<_>>().join(" ");
        let header = match header.split_once('(') {
            Some((before, after)) => {
                let mut words: Vec<&str> = before.split(' ').collect();
                if let Some(last) = words.last_mut() {
                    *last = "?";
                }
                format!("{}({after}", words.join(" "))
            }
            None => header,
        };
        let body = body
            .trim_end_matches('}')
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if body.is_empty() {
            continue;
        }
        if let Some((_, _, kept, _)) = seen.iter().find(|(h, b, _, _)| *h == header && *b == body) {
            out.push(IdenticalPair {
                kept: kept.clone(),
                copy: printed.clone(),
                start: at,
                end: at + slice.len(),
            });
            continue;
        }
        seen.push((header, body, printed, at));
    }
    out
}

/// Whether the function at `at` is declared externally `pub` (the public API).
/// `pub(crate)`, `pub(super)`, and `pub(in …)` are crate-internal and may be
/// renamed by a duplicate cut; a bare `pub` may not.
pub fn external_public(source: &str, at: usize) -> bool {
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let prefix = source[line_start..at].trim();
    prefix.split_whitespace().any(|word| word == "pub")
}

/// The item at a `fn` offset, through its closing brace. A trait signature
/// ends at `;` and has no slice.
fn cut_function(source: &str, at: usize) -> Option<&str> {
    let mask = code_mask(source);
    cut_function_masked(source, &mask, at)
}

fn cut_function_masked<'a>(source: &'a str, mask: &[bool], at: usize) -> Option<&'a str> {
    let mut depth = 0i32;
    let mut open = None;
    for (offset, ch) in source[at..].char_indices() {
        if !mask[at + offset] {
            continue;
        }
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '{' if depth <= 0 => {
                open = Some(at + offset);
                break;
            }
            ';' if depth <= 0 => return None,
            _ => {}
        }
    }
    let open = open?;
    let close = masked_brace(source, mask, open)?;
    Some(&source[at..=close])
}

/// The declared parameter names of the function slice, in order.
pub fn parameter_names(slice: &str) -> Vec<String> {
    let Some(open) = slice.find('(') else {
        return Vec::new();
    };
    let Some(close) = slice[open..].find(')').map(|offset| open + offset) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for param in slice[open + 1..close].split(',') {
        let param = param.trim();
        if param.is_empty() {
            continue;
        }
        let Some((name, _)) = param.split_once(':') else {
            continue;
        };
        let name = name
            .trim()
            .trim_start_matches("mut ")
            .trim_start_matches('&')
            .trim();
        if !name.is_empty() && name != "self" {
            names.push(name.to_string());
        }
    }
    names
}

/// A private forwarding wrapper: a free function whose whole body is a call to
/// another function in the same source, forwarding its own parameters in
/// order. It is a pure alias of the callee, so every call to it may be
/// substituted with the callee and its definition elided. A public function, a
/// method, a body that is a statement (`f(x);`), or a forwarding wrapper whose
/// call changes the argument order is not a forwarder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forwarder {
    pub name: String,
    pub callee: String,
}

/// A private identity: `fn f(x) -> T { x }`, a pure alias of its argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub name: String,
}

/// The whole-body call of a function body: `callee(args)` with balanced
/// parentheses, no terminator, and no trailing text.
fn tail_call(body: &str) -> Option<(String, Vec<String>)> {
    let flat = crate::prose::flatten(body);
    let flat = flat.trim();
    if flat.is_empty() || flat.ends_with(';') {
        return None;
    }
    let open = flat.find('(')?;
    let callee = flat[..open].trim();
    if callee.is_empty()
        || !callee
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':'))
        || callee.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        || matches!(
            callee,
            "if" | "match" | "for" | "while" | "loop" | "return" | "let" | "unsafe"
        )
    {
        return None;
    }
    let close = paren_close(flat, open)?;
    if !flat[close + 1..].trim().is_empty() {
        return None;
    }
    let args = split_top(&flat[open + 1..close]);
    Some((callee.to_string(), args))
}

/// The parenthesis matching the `(` at `open`; a string is data, so a `)`
/// inside one is not a close.
fn paren_close(text: &str, open: usize) -> Option<usize> {
    let mask = code_mask(text);
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        if !mask[open + offset] {
            continue;
        }
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// Split a call's argument text on depth-zero commas.
fn split_top(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..index].trim().to_string());
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(text[start..].trim().to_string());
    out.retain(|arg| !arg.is_empty());
    out
}

/// Whether the item at `at` is a free, private Rust function with no attached
/// doc block or attribute. An attached doc block is documentation; eliding the
/// item without it would orphan the comment on the next function, so the law
/// refuses instead of guessing.
fn private_free(source: &str, at: usize) -> bool {
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let prefix = source[line_start..at].trim();
    if prefix.starts_with("pub") || prefix.contains("async") {
        return false;
    }
    // The contiguous non-empty lines above the item.
    for line in source[..line_start].lines().rev() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if trimmed.starts_with("///") || trimmed.starts_with("#[") {
            return false;
        }
    }
    true
}

/// The named function's forwarder form, or `None` when it is not one.
pub fn forwarder(source: &str, name: &str) -> Option<Forwarder> {
    // `main` is an entry point, not a wrapper: eliding it would leave the
    // program with no entry.
    if name.contains('.') || name == "main" {
        return None;
    }
    let at = function_entries(source)
        .into_iter()
        .find(|(printed, _)| printed == name)?
        .1;
    if !private_free(source, at) {
        return None;
    }
    let slice = cut_function(source, at)?;
    let open = slice.find('{')?;
    let close = slice.rfind('}')?;
    let (callee, args) = tail_call(&slice[open + 1..close])?;
    if callee == name {
        return None;
    }
    let params = parameter_names(slice);
    if args.len() != params.len() || args.iter().zip(&params).any(|(arg, param)| arg != param) {
        return None;
    }
    Some(Forwarder {
        name: name.to_string(),
        callee,
    })
}

/// The named function's identity form, or `None` when its whole body is not
/// its sole parameter.
pub fn identity(source: &str, name: &str) -> Option<Identity> {
    if name.contains('.') || name == "main" {
        return None;
    }
    let at = function_entries(source)
        .into_iter()
        .find(|(printed, _)| printed == name)?
        .1;
    if !private_free(source, at) {
        return None;
    }
    let slice = cut_function(source, at)?;
    let open = slice.find('{')?;
    let close = slice.rfind('}')?;
    let body = crate::prose::flatten(&slice[open + 1..close]);
    let params = parameter_names(slice);
    if params.len() == 1 && body.trim() == params[0] {
        return Some(Identity {
            name: name.to_string(),
        });
    }
    None
}

/// Elide every private forwarding wrapper and identity in one pass: remove
/// their definitions, then substitute each call with the resolved callee (a
/// forwarder) or its argument (an identity). A name that remains referenced
/// somewhere other than a call is left in place, so a function pointer is
/// never silently broken.
pub fn reduce_forwarders(source: &str) -> (String, Vec<String>) {
    let slices = library_function_slices(source);
    let names: Vec<String> = slices.iter().map(|(name, _, _)| name.clone()).collect();
    let known: std::collections::BTreeSet<&str> = names.iter().map(String::as_str).collect();
    let mut ranges_by_name: std::collections::BTreeMap<String, (usize, usize)> =
        std::collections::BTreeMap::new();
    let mut forwarders = std::collections::BTreeMap::new();
    let mut identities = std::collections::BTreeMap::new();
    for (name, at, end) in &slices {
        let start = source[..*at]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let mut item_end = *end;
        if source[item_end..].starts_with('\n') {
            item_end += 1;
        }
        ranges_by_name.insert(name.clone(), (start, item_end));
        if name.contains('.') || name == "main" || !private_free(source, *at) {
            continue;
        }
        let slice = &source[*at..*end];
        let Some(open) = slice.find('{') else {
            continue;
        };
        let Some(close) = slice.rfind('}') else {
            continue;
        };
        let body = &slice[open + 1..close];
        if let Some((callee, args)) = tail_call(body)
            && callee != *name
        {
            let params = parameter_names(slice);
            if args.len() == params.len() && args.iter().zip(&params).all(|(a, p)| a == p) {
                if known.contains(callee.as_str()) {
                    forwarders.insert(name.clone(), callee);
                }
            } else if params.len() == 1 && crate::prose::flatten(body).trim() == params[0] {
                identities.insert(name.clone(), ());
            }
        } else if parameter_names(slice).len() == 1 {
            let params = parameter_names(slice);
            if crate::prose::flatten(body).trim() == params[0] {
                identities.insert(name.clone(), ());
            }
        }
    }
    // A forwarder whose callee is itself a forwarder resolves to the final
    // callee. A cycle has no final callee: inlining it would loop or leave a
    // dangling call, so every member is refused.
    let resolve = |start: &str| -> Option<String> {
        let mut current = start.to_string();
        let mut seen = std::collections::BTreeSet::new();
        loop {
            if !seen.insert(current.clone()) {
                return None;
            }
            match forwarders.get(&current) {
                Some(next) => current = next.clone(),
                None => return Some(current),
            }
        }
    };
    let resolved: std::collections::BTreeMap<String, String> = forwarders
        .keys()
        .filter_map(|name| resolve(name).map(|callee| (name.clone(), callee)))
        .collect();
    let mut remove: std::collections::BTreeSet<String> = resolved.keys().cloned().collect();
    remove.extend(identities.keys().cloned());

    // A forwarder referenced as a value (`let f = wrapper;`) is not a call and
    // cannot be substituted; refuse it.
    remove.retain(|name| {
        only_called(source, name)
            && resolved
                .get(name)
                .is_none_or(|callee| only_called(source, callee))
    });

    let mut reduced = source.to_string();
    let mut ranges: Vec<(usize, usize)> = remove
        .iter()
        .filter_map(|name| ranges_by_name.get(name).copied())
        .collect();
    ranges.sort_unstable();
    for (start, end) in ranges.iter().rev() {
        reduced.replace_range(*start..*end, "");
    }
    // Substitution after removal: no definition remains to confuse a call site.
    // A forwarder chain may end at an identity: `f0 -> … -> f5` and `f5(x) = x`
    // resolve to the argument, but the first substitution leaves `f5(x)`. Run
    // the law to a fixed point so the definition that was removed cannot leave
    // a dangling call.
    let mut reduced = substitute_calls(&reduced, &resolved, &identities);
    for _ in 0..8 {
        let next = substitute_calls(&reduced, &resolved, &identities);
        if next == reduced {
            break;
        }
        reduced = next;
    }
    let mut removed: Vec<String> = remove.into_iter().collect();
    removed.sort();
    (tidy(&reduced), removed)
}

/// Whether every code occurrence of `name` is a call `name(`, not a value.
fn only_called(source: &str, name: &str) -> bool {
    let mask = code_mask(source);
    let needles = name.as_bytes();
    let bytes = source.as_bytes();
    let mut at = 0usize;
    while let Some(found) = source[at..].find(name) {
        let start = at + found;
        at = start + name.len();
        if !mask[start] {
            continue;
        }
        let before = start == 0
            || !source[..start].chars().next_back().is_some_and(|ch| {
                ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == ':'
            });
        let mut next = start + needles.len();
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        let called = next < bytes.len() && bytes[next] == b'(';
        if !before || !called {
            return false;
        }
    }
    true
}

/// Substitute every code call of a forwarder with its resolved callee and
/// every identity call with its argument.
fn substitute_calls(
    text: &str,
    forwarders: &std::collections::BTreeMap<String, String>,
    identities: &std::collections::BTreeMap<String, ()>,
) -> String {
    let mask = code_mask(text);
    let bytes = text.as_bytes();
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut at = 0usize;
    while at < text.len() {
        let ch = text[at..].chars().next().unwrap_or(' ');
        if !(ch.is_ascii_alphabetic() || ch == '_') {
            at += ch.len_utf8();
            continue;
        }
        let start = at;
        let mut end = at;
        while end < text.len() {
            let c = text[end..].chars().next().unwrap_or(' ');
            if c.is_ascii_alphanumeric() || c == '_' {
                end += c.len_utf8();
            } else {
                break;
            }
        }
        at = end;
        let name = &text[start..end];
        if !mask[start] {
            continue;
        }
        let before_word = text[..start].trim_end();
        if before_word.ends_with("fn") || before_word.ends_with("struct") {
            continue;
        }
        let before = start == 0
            || !text[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == ':');
        let mut open = end;
        while open < bytes.len() && bytes[open].is_ascii_whitespace() {
            open += 1;
        }
        if !before || open >= bytes.len() || bytes[open] != b'(' || !mask[open] {
            continue;
        }
        if let Some(callee) = forwarders.get(name) {
            edits.push((start, end, callee.clone()));
        } else if identities.contains_key(name) {
            let Some(close) = paren_close(text, open) else {
                continue;
            };
            let args = split_top(&text[open + 1..close]);
            if args.len() == 1 {
                // A bare name or literal needs no parentheses; an expression
                // keeps them, so the argument's precedence cannot change.
                let arg = &args[0];
                let bare = arg
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.'));
                let replacement = if bare {
                    arg.clone()
                } else {
                    format!("({arg})")
                };
                edits.push((start, close + 1, replacement));
            }
        }
    }
    let mut out = text.to_string();
    for (start, end, replacement) in edits.into_iter().rev() {
        out.replace_range(start..end, &replacement);
    }
    out
}

/// Collapse the blank run a removed item leaves and drop a leading blank line.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut blank = false;
    for line in text.lines() {
        if line.trim().is_empty() {
            if blank {
                continue;
            }
            blank = true;
            out.push('\n');
        } else {
            blank = false;
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim_start_matches('\n').to_string()
}

/// The `///` block immediately above the function's own line. A blank line or
/// an ordinary comment ends it; attributes are skipped.
pub fn documented_contract(source: &str, name: &str) -> Option<String> {
    let (_, at) = function_entry(source, name)?;
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let mut doc = Vec::new();
    for line in source[..line_start].lines().rev() {
        let trimmed = line.trim();
        if trimmed.starts_with("#[") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("///") {
            doc.push(rest.trim());
            continue;
        }
        break;
    }
    doc.reverse();
    // Keep the source's lines: a contract heading (`# Safety`) is a line, and
    // a flat join would erase it. A one-line summary is unchanged.
    let doc = doc.join("\n").trim().to_string();
    (!doc.is_empty()).then_some(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_fstring_interpolation_is_code_only_for_a_plain_read() {
        let plain = "return f\"Hello {name}\"";
        let mask = code_mask_py(plain);
        assert!(mask[plain.find("name").unwrap()]);
        let rf = "return rf\"{name}\"";
        assert!(code_mask_py(rf)[rf.find("name").unwrap()]);
        // A format specifier, conversion, debug spelling, and a plain string
        // are data: substituting there changes the output.
        let spec = "return f\"{n:x}\"";
        assert!(!code_mask_py(spec)[spec.find('x').unwrap()]);
        let debug = "return f\"{y=}\"";
        assert!(!code_mask_py(debug)[debug.find('y').unwrap()]);
        let quoted = "return \"name\"";
        assert!(!code_mask_py(quoted)[quoted.find("name").unwrap()]);
    }

    #[test]
    fn a_prose_conjunction_is_not_an_expression() {
        assert!(!is_expression(
            "an HTML div that displays Image cannot be displayed and a link to src"
        ));
        assert!(is_expression("include_lower and include_upper"));
        assert!(is_expression("x1 and y2"));
        assert!(is_expression("fooBar or bazQux"));
        assert!(!is_expression(
            "the upper 128 bits of the product of x and y"
        ));
    }

    #[test]
    fn a_declaration_is_unit_when_it_returns_no_value() {
        assert!(declares_unit("fn a()"));
        assert!(declares_unit("pub fn a() "));
        assert!(declares_unit("fn a() -> () {"));
        assert!(declares_unit("fn a() -> () "));
        assert!(!declares_unit("fn a() -> i32 {"));
        // A `->` inside a parameter type is not the return.
        assert!(declares_unit("fn a(key: impl Fn(NodeId) -> (Tier, u64))"));
        assert!(!declares_unit(
            "fn a(key: impl Fn(NodeId) -> (Tier, u64)) -> u8"
        ));
        assert!(!declares_unit("fn a() -> Result<(), E> {"));
    }

    #[test]
    fn a_block_doc_example_is_not_a_declaration() {
        // `/ ** … * /` (no space in the real text) nests, and a `fn` inside a
        // shown example is data: bitflags declares 33 functions in traits.rs,
        // its doc example declares none.
        let source = "pub trait Flags {\n    /**\n    ```\n    fn bits(&self) -> u8 { self.0 }\n    fn from_bits(bits: u8) -> Self { Self(bits) }\n    ```\n    */\n    fn empty() -> Self;\n}\n";
        assert_eq!(
            function_entries(source),
            vec![("empty".to_string(), source.find("fn empty").unwrap())]
        );
        let nested = "/* outer /* inner */ fn ghost() {} */\nfn real() {}\n";
        assert_eq!(
            function_entries(nested)
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>(),
            vec!["real".to_string()]
        );
    }

    #[test]
    fn a_repeated_name_is_qualified_by_its_owner() {
        let source = "trait Priced {\n    fn label(&self) -> String { String::new() }\n}\n\
                      impl Priced for Item {\n    fn label(&self) -> String { String::from(\"i\") }\n}\n\
                      impl Priced for Service {\n    fn label(&self) -> String { String::from(\"s\") }\n}\n";
        assert_eq!(
            library_function_names(source),
            vec![
                "Priced.label".to_string(),
                "Item.label".to_string(),
                "Service.label".to_string()
            ]
        );
        // A bare duplicate is not a name the audit prints, so it refuses
        // rather than silently dropping the other two bodies.
        assert!(function_slice(source, "label").is_none());
        assert!(function_slice(source, "Item.label").is_some_and(|slice| slice.contains("\"i\"")));
        assert!(
            function_slice(source, "Service.label").is_some_and(|slice| slice.contains("\"s\""))
        );
    }

    #[test]
    fn module_functions_are_qualified_and_resolvable() {
        let source = "pub fn top() -> i64 { 1 }\n\nmod inner {\n    pub fn helper() -> i64 { 2 }\n\n    pub mod deep {\n        pub fn leaf() -> i64 { 3 }\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn checks() { assert_eq!(super::top(), 1); }\n}\n\nmod alpha {\n    /// Returns four.\n    pub fn shared() -> i64 { 4 }\n}\n\nmod beta {\n    pub fn shared() -> i64 { 5 }\n}\n";
        let names = function_names(source);
        assert_eq!(
            names,
            vec![
                "top".to_string(),
                "inner::helper".to_string(),
                "inner::deep::leaf".to_string(),
                "tests::checks".to_string(),
                "alpha::shared".to_string(),
                "beta::shared".to_string(),
            ]
        );
        assert_eq!(
            library_function_names(source),
            vec![
                "top".to_string(),
                "inner::helper".to_string(),
                "inner::deep::leaf".to_string(),
                "alpha::shared".to_string(),
                "beta::shared".to_string(),
            ]
        );
        assert_eq!(
            function_slices(source)
                .into_iter()
                .map(|(name, _, _)| name)
                .collect::<Vec<_>>(),
            names
        );
        assert!(
            function_slice(source, "tests::checks")
                .is_some_and(|slice| slice.contains("super::top()"))
        );
        assert!(
            function_slice(source, "checks").is_some_and(|slice| slice.contains("super::top()"))
        );
        assert!(function_range(source, "tests::checks").is_some());
        assert!(function_slice(source, "shared").is_none());
        assert!(
            function_slice(source, "alpha::shared").is_some_and(|slice| slice.contains("{ 4 }"))
        );
        assert!(
            function_slice(source, "inner::deep::leaf")
                .is_some_and(|slice| slice.contains("{ 3 }"))
        );
        assert_eq!(
            documented_contract(source, "alpha::shared").as_deref(),
            Some("Returns four.")
        );
    }

    #[test]
    fn a_trait_impl_is_flagged_but_an_inherent_impl_is_not() {
        let source = "impl<T> Serialize for Bulk<T> {\n    fn serialize(&self) {}\n}\n\
                      impl<T> Point<T> {\n    fn geometric_norm(&self) {}\n}\n";
        let trait_at = source.find("fn serialize").expect("trait method");
        let inherent_at = source.find("fn geometric_norm").expect("inherent method");
        assert!(enclosing_owner_and_trait_at(source, trait_at).1);
        assert!(!enclosing_owner_and_trait_at(source, inherent_at).1);
        assert_eq!(
            enclosing_owner_at(source, inherent_at).as_deref(),
            Some("Point")
        );
    }

    #[test]
    fn a_closure_is_an_expression() {
        // A logical operator word is an operator: both sides are values, and
        // the keyword is the only non-operator token (`a and b`, `x is not None`).
        for chain in [
            "value or 0",
            "include_lower and include_upper",
            "version is not None and inclusive",
            "prereleases is not False",
        ] {
            assert!(is_expression(chain), "{chain}");
        }
        assert!(is_expression("|x: i64| ScopeWitness { x }"));
        assert!(is_expression("|x: &str| { let y = x; y }"));
        assert!(is_expression("move |x: i64| x + 1"));
        // A lifetime is not a char literal: `&'static str` must not swallow
        // the closure's body.
        assert!(is_expression("|x: &'static str| x"));
        assert!(is_expression("Option<&'a str>"));
    }

    #[test]
    fn a_short_word_in_a_string_is_not_a_lifetime() {
        // The next quote decides: a string closes itself, while a lifetime's
        // neighbour is a char literal or another lifetime.
        let opens = |text: &str| opens_single_quote(text, text.find('\'').expect("a quote"));
        for value in [
            "assert.equal(f('L:/'), 'L:/')",
            "assert.equal(f('L:'), 'L:/')",
            "assert.strictEqual(f('hi+(@(!())))'), 'x')",
            "assert.strictEqual(f('a: b'), 'a: b')",
            "'font-style: italic;'",
        ] {
            assert!(opens(value), "{value}");
        }
        // Rust keeps its lifetimes: a short name in a type position whose
        // neighbour is a char literal or a second lifetime is not a string.
        for value in ["&'a str", "'a, 'b", "&'a str = 'x'", "for<'a: 'b>"] {
            assert!(!opens(value), "{value}");
        }
        // A lifetime at the end of its text has no closing quote.
        assert!(!opens("&'a"));
    }

    #[test]
    fn mentions_is_the_one_dependency_test() {
        // The optimizer's shape: a statement names a binding.
        assert!(mentions("let x = 1;", "x"));
        assert!(!mentions("let xy = 1;", "x"));
        assert!(mentions("empty$2", "empty$2"));
        // The plan's shape: a supply names an item.
        assert!(mentions("ladder", "ladder"));
        assert!(!mentions("ladder", "paint"));
    }

    const SOURCE: &str = r#"/// returns 1 when x > 10; otherwise 0
pub fn classify(x: i64) -> i64 {
    if x > 10 { 1 } else { 0 }
}

pub fn plain(a: i64, b: i64) -> i64 { a + b }
"#;

    #[test]
    fn the_slice_and_its_parameters_are_read_once() {
        let slice = function_slice(SOURCE, "classify").expect("slice");
        assert!(slice.starts_with("fn classify("), "{slice}");
        assert_eq!(parameter_names(slice), vec!["x"]);
        assert_eq!(
            documented_contract(SOURCE, "classify").as_deref(),
            Some("returns 1 when x > 10; otherwise 0")
        );
        let slice = function_slice(SOURCE, "plain").expect("slice");
        assert_eq!(parameter_names(slice), vec!["a", "b"]);
        assert_eq!(documented_contract(SOURCE, "plain"), None);
    }
}

/// A code-shaped expression, not prose: balanced delimiters (string and char
/// literals skipped), no statement punctuation, and at least one code token.
/// The check is lexical; a compiler or an oracle is the real judge.
/// Remove `/* … */` outside strings, keeping newlines and everything else.
/// A block comment is documentation: it is stripped before any law, in every
/// language that has one, so the comparison and the reader agree.
pub fn strip_block_comments(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    let mut string = None;
    while let Some(ch) = chars.next() {
        if let Some(open) = string {
            out.push(ch);
            if ch == open {
                string = None;
            }
            continue;
        }
        if matches!(ch, '"' | '\'' | '`') {
            string = Some(ch);
            out.push(ch);
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            while let Some(ch) = chars.next() {
                if ch == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

/// A declaration's keyword and its bare name: a let x is (let, x). The keyword
/// belongs to the declaration, the name to the binding.
pub(crate) fn declaration(text: &str) -> (&'static str, String) {
    for keyword in ["let", "const", "var", "mut"] {
        if let Some(rest) = text.trim().strip_prefix(keyword)
            && let Some(rest) = rest.strip_prefix(' ')
        {
            return (keyword, rest.trim().to_string());
        }
    }
    ("", text.trim().to_string())
}

/// The name tokens of a piece of text: runs of identifier characters, where
/// `$` counts as one because JavaScript says it does.
pub(crate) fn names(text: &str) -> Vec<&str> {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
        .filter(|token| !token.is_empty())
        .collect()
}

/// Whether `text` names `name` as a whole token. This is *the* dependency
/// test: the prose plan asks it of a trip's supply, and the optimizer asks it
/// of the lines between two writes. One spelling, two consumers.
pub(crate) fn mentions(text: &str, name: &str) -> bool {
    names(text).contains(&name)
}

/// Whether the `/` at `at` opens a regular-expression literal. A slash after
/// a value — a name, a number, `)`, `]`, a closing quote — is division; after
/// an operator, a bracket, a comma, a semicolon or a keyword it opens a regex.
pub fn opens_regex(text: &str, at: usize) -> bool {
    let before = text[..at].trim_end();
    let word = before
        .rsplit(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
        .next()
        .unwrap_or("");
    if matches!(
        word,
        "return"
            | "typeof"
            | "case"
            | "in"
            | "of"
            | "new"
            | "delete"
            | "void"
            | "await"
            | "yield"
            | "instanceof"
            | "do"
            | "else"
            | "throw"
    ) {
        return true;
    }
    match before.chars().last() {
        None => true,
        Some(ch) => matches!(
            ch,
            '(' | '['
                | '{'
                | ','
                | ';'
                | '='
                | ':'
                | '!'
                | '&'
                | '|'
                | '?'
                | '+'
                | '-'
                | '*'
                | '%'
                | '>'
                | '~'
                | '^'
        ),
    }
}

/// The index of the `/` closing the regex literal that opens at `index`. A
/// literal cannot span a line, and brackets inside a character class are part
/// of the pattern.
pub fn skip_regex(bytes: &[u8], mut index: usize) -> usize {
    let mut class = false;
    index += 1;
    while index < bytes.len() {
        match bytes[index] as char {
            '\\' => index += 1,
            '[' => class = true,
            ']' => class = false,
            '/' if !class => return index,
            '\n' => return index,
            _ => {}
        }
        index += 1;
    }
    index
}

/// Whether `text` holds a `|` outside a string and a regex literal — the
/// clause's own composition. A pipe inside a regex is a character of the code;
/// a pipe in `|c| c == 's'` is a closure, which the closed laws refuse.
pub(crate) fn pipe_outside_regex(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        let ch = bytes[at];
        if ch == b'"' || ch == b'\'' || ch == b'`' {
            let quote = ch;
            at += 1;
            while at < bytes.len() {
                if bytes[at] == b'\\' {
                    at += 2;
                    continue;
                }
                if bytes[at] == quote {
                    at += 1;
                    break;
                }
                at += 1;
            }
            continue;
        }
        if ch == b'/' && opens_regex(text, at) {
            at = skip_regex(bytes, at) + 1;
            continue;
        }
        if ch == b'|' {
            // `||` is logical or: both bars are the operator, not the clause's
            // composition. A single bar — a closure or a union — is.
            let logical = bytes.get(at + 1) == Some(&b'|') || (at > 0 && bytes[at - 1] == b'|');
            if !logical {
                return true;
            }
        }
        at += 1;
    }
    false
}

/// A conditional value: `c ? a : b` (TypeScript), `a if c else b` (Python),
/// or `if c { a } else { b }` (Rust). One shape, three spellings; the mask
/// keeps a string's `if`/`?` from counting. Both branches and the condition
/// must be non-empty, so prose with a stray `if` is not a value.
fn conditional_expression(text: &str) -> bool {
    let mask = code_mask(text);
    let top = |needle: &str| {
        text.match_indices(needle).any(|(at, _)| {
            mask.get(at).copied().unwrap_or(false)
                && mask
                    .get(at + needle.len().saturating_sub(1))
                    .copied()
                    .unwrap_or(false)
        })
    };
    if top(" ? ") && top(" : ") {
        let Some((condition, branches)) = text.split_once(" ? ") else {
            return false;
        };
        let Some((then, other)) = branches.split_once(" : ") else {
            return false;
        };
        return !condition.trim().is_empty() && !then.trim().is_empty() && !other.trim().is_empty();
    }
    if top(" if ") && top(" else ") {
        let Some((then, rest)) = text.split_once(" if ") else {
            return false;
        };
        let Some((condition, other)) = rest.split_once(" else ") else {
            return false;
        };
        return !then.trim().is_empty() && !condition.trim().is_empty() && !other.trim().is_empty();
    }
    text.starts_with("if ")
        && top(" else ")
        && text
            .split_once(" else ")
            .is_some_and(|(then, other)| !then.trim().is_empty() && !other.trim().is_empty())
}

pub fn is_expression(text: &str) -> bool {
    expression(text, true)
}

/// The same scan without the prose/code marker. A span the sentence quoted is
/// code by provenance (decision 0180): the marker rule exists only to tell an
/// unquoted phrase from an expression, and it is not asked of a quoted span.
/// Returns `true` when `expression(text, false)`.
pub fn is_code_expression(text: &str) -> bool {
    expression(text, false)
}

fn expression(text: &str, marker_required: bool) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    // A unary keyword binds one value: `void 0` is JavaScript's `undefined`,
    // `typeof x` and `await f()` are values too. The operand decides.
    // A unary keyword whose operand decides the form: `yield` is an
    // expression like `await`, so a bare `yield x` is a statement expression.
    // `not x` is Python's unary negation; the other spellings are `!x`.
    for prefix in ["void ", "typeof ", "await ", "yield ", "delete ", "not "] {
        if let Some(operand) = text.strip_prefix(prefix) {
            return is_expression(operand);
        }
    }
    // A bare name or literal is a value with no syntax of its own.
    // `$` is an identifier character in JavaScript and TypeScript: a bundle
    // name like `empty$2` is a value, not a syntax error.
    let single = text
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$');
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    // A triple quote is one span: three single quotes leave the scanner inside
    // a docstring, and then a `:` in prose is read as a block header.
    let mut triple = false;
    let mut escaped = false;
    let mut evidence = false;
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0usize;
    // The last significant character, to tell a regex literal from a division.
    let mut previous = '\0';
    while at < chars.len() {
        let ch = chars[at];
        at += 1;
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if open == '`' && ch == '$' && chars.get(at) == Some(&'{') {
                // An interpolation is code: skip its balanced braces (and any
                // nested string or template) so an inner backtick is not the
                // template's close.
                match skip_interpolation(&chars, at) {
                    Some(next) => at = next,
                    None => return false,
                }
            } else if ch == open {
                if triple {
                    if chars.get(at) == Some(&open) && chars.get(at + 1) == Some(&open) {
                        at += 2;
                        quote = None;
                        triple = false;
                    }
                } else {
                    quote = None;
                }
            }
            continue;
        }
        if !ch.is_whitespace() {
            let starts_value = matches!(
                previous,
                '\0' | '('
                    | ','
                    | '='
                    | ':'
                    | '['
                    | '!'
                    | '&'
                    | '|'
                    | '?'
                    | '{'
                    | ';'
                    | '+'
                    | '-'
                    | '*'
                    | '%'
                    | '>'
                    | '~'
                    | '^'
            );
            if ch == '/'
                && starts_value
                && chars.get(at) != Some(&'/')
                && chars.get(at) != Some(&'*')
            {
                // A regex literal: skip to the closing unescaped slash, keeping
                // character classes intact. Its brackets are data.
                let mut in_class = false;
                let mut escaped = false;
                while at < chars.len() {
                    let inner = chars[at];
                    at += 1;
                    if escaped {
                        escaped = false;
                    } else if inner == '\\' {
                        escaped = true;
                    } else if inner == '[' {
                        in_class = true;
                    } else if inner == ']' {
                        in_class = false;
                    } else if inner == '/' && !in_class {
                        break;
                    }
                }
                evidence = true;
                previous = '/';
                continue;
            }
            previous = ch;
        }
        match ch {
            // A Rust lifetime (`&'static str`, `'a`) is not a character
            // literal: it has no closing quote. Reading one as a quote
            // swallows the rest of the value and refuses a closure.
            '\'' if !opens_single_quote(
                text,
                chars[..at - 1].iter().map(|ch| ch.len_utf8()).sum(),
            ) =>
            {
                evidence = true;
                previous = '\'';
                continue;
            }
            '"' | '\'' | '`' => {
                quote = Some(ch);
                triple = chars.get(at) == Some(&ch) && chars.get(at + 1) == Some(&ch);
                if triple {
                    at += 2;
                }
                evidence = true;
            }
            '(' | '[' | '{' => {
                depth += 1;
                evidence = true;
            }
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            // A statement separator outside any delimiter is not a value;
            // inside a template or an object literal it is data.
            ';' if depth == 0 => return false,
            // `?` is the try operator, postfix on a value.
            '.' | '!' | ':' | '&' | '*' | '+' | '-' | '/' | '%' | '<' | '>' | '=' | '|' | '?' => {
                evidence = true;
            }
            _ => {}
        }
    }
    // A cast is an expression: `byte as char`, `raw as f64`. Both sides are
    // values; the keyword is the only non-operator token.
    let cast = text.split_once(" as ").is_some_and(|(left, right)| {
        !left.trim().is_empty()
            && !right.trim().is_empty()
            && !right.trim().contains([';', '{', '}'])
    });
    // A keyword operator carries the same evidence as a symbol operator:
    // `x instanceof Y`, `key in object`, `a and b`, `x is not None`. Both
    // sides are values, and the keyword is the only non-operator token.
    // A logical word (`and`, `or`, `is`) is an operator only when an operand
    // carries a code marker: `include_lower and include_upper` is code, `a
    // binding and tail` is prose. The JS/Rust word operators need no marker.
    // An operand of a word operator is a value when it is a single token, a
    // syntactic form (a call, a member, an underscore or a digit), or a
    // nested word-operator chain. A capital alone is not a marker: `HTML and
    // CSS` is prose, while `version is not None and inclusive` is code.
    let operand = |side: &str| {
        let side = side.trim();
        if side.is_empty() {
            return false;
        }
        if side.split_whitespace().count() == 1 {
            return true;
        }
        // A multi-word side needs syntax, not a number in a phrase: `the
        // upper 128 bits of the product` is prose, not a value.
        side.chars().any(|ch| matches!(ch, '_' | '.' | '(' | '[')) || is_expression(side)
    };
    let keyword_operator = ["instanceof", " in "].iter().any(|operator| {
        text.split_once(operator)
            .is_some_and(|(left, right)| !left.trim().is_empty() && !right.trim().is_empty())
    }) || [" and ", " or ", " is ", " is not ", " not in "]
        .iter()
        .any(|operator| {
            text.split_once(operator).is_some_and(|(left, right)| {
                !left.trim().is_empty()
                    && !right.trim().is_empty()
                    && (!marker_required || (operand(left) && operand(right)))
            })
        });
    depth == 0
        && quote.is_none()
        && (single || evidence || cast || keyword_operator || conditional_expression(text))
}

/// A quoted span is one operand; the words between spans decide. Two adjacent
/// prose words (`the `x` and `y` joined by `z``) are a sentence, not a value.
/// A joining operator (` and `, ` as `, ` is not `) leaves the text code, so a
/// word-operator chain of quoted values still passes.
pub(crate) fn prose_between_spans(text: &str) -> bool {
    if !text.contains('`') {
        return false;
    }
    // A fence is a run of backticks; a shorter run inside it is data (a
    // template literal inside a triple-fenced span). An unclosed run is not a
    // fence at all: it stays in the text, where the word test decides.
    let chars: Vec<char> = text.chars().collect();
    let mut residual = String::new();
    let mut at = 0usize;
    while at < chars.len() {
        if chars[at] != '`' {
            residual.push(chars[at]);
            at += 1;
            continue;
        }
        let mut run = 0usize;
        while chars.get(at + run) == Some(&'`') {
            run += 1;
        }
        let mut scan = at + run;
        let mut close = None;
        while scan < chars.len() {
            if chars[scan] == '`' {
                let mut width = 0usize;
                while chars.get(scan + width) == Some(&'`') {
                    width += 1;
                }
                if width >= run {
                    close = Some(scan + width);
                    break;
                }
                scan += width;
            } else {
                scan += 1;
            }
        }
        match close {
            Some(after) => {
                residual.push(' ');
                at = after;
            }
            None => {
                // Not a fence: keep the run as ordinary text and move on.
                residual.push(' ');
                at += run;
            }
        }
    }
    let joins = |word: &str| {
        matches!(
            word,
            "and"
                | "or"
                | "is"
                | "not"
                | "in"
                | "as"
                | "instanceof"
                | "await"
                | "typeof"
                | "void"
                | "yield"
                | "delete"
        )
    };
    // Adjacent prose words are whitespace-separated and wholly alphabetic.
    // `p.ext` is one token, not two words; punctuation splits nothing, and a
    // word only counts as adjacent to its whitespace neighbour.
    let words: Vec<&str> = residual.split_whitespace().collect();
    words.windows(2).any(|pair| {
        pair[0].chars().all(char::is_alphabetic)
            && pair[1].chars().all(char::is_alphabetic)
            && !joins(pair[0])
            && !joins(pair[1])
    })
}

/// Whether the `'` at `at` opens a quoted run rather than a Rust lifetime.
///
/// A char literal closes at once (`'a'`). A lifetime is `'ident` followed by
/// a type continuation (space, `>`, `,`, `)`, `]`, `}`, `:`, `+`) or the end;
/// it never scans across code to a later quote. The next quote on the line is
/// the discriminator: in Rust it can only be another lifetime or a char
/// literal; in a value language it is the string's own close. So `'a` in
/// `&'a str = 'x'` is a lifetime and `'a` in `f('a: b')` is a string. A closed
/// run whose identifier is followed by anything else (`-`, `.`, `(`, `[`,
/// `{`, `!/?`, `=`, `;`) is a string (`'font-style: italic;'`), provided it
/// closes on the line.
/// The end of a `${ … }` interpolation, one past its closing brace.
fn skip_interpolation(chars: &[char], start: usize) -> Option<usize> {
    let mut at = start;
    let mut depth = 0i32;
    while at < chars.len() {
        let ch = chars[at];
        at += 1;
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            '\'' | '"' => {
                while at < chars.len() {
                    let inner = chars[at];
                    at += 1;
                    if inner == '\\' {
                        at += 1;
                    } else if inner == ch {
                        break;
                    }
                }
            }
            '`' => at = skip_template(chars, at)?,
            _ => {}
        }
    }
    None
}

/// The end of a template literal, one past its closing backtick. `at` is just
/// after the opening backtick.
fn skip_template(chars: &[char], start: usize) -> Option<usize> {
    let mut at = start;
    while at < chars.len() {
        let ch = chars[at];
        at += 1;
        match ch {
            '\\' => at += 1,
            '`' => return Some(at),
            '$' if chars.get(at) == Some(&'{') => at = skip_interpolation(chars, at)?,
            _ => {}
        }
    }
    None
}

pub fn opens_single_quote(text: &str, at: usize) -> bool {
    if closes_char(text, at) {
        return true;
    }
    let rest = &text[at + 1..];
    let mut end = 0usize;
    for (index, ch) in rest.char_indices() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            end = index + ch.len_utf8();
        } else {
            break;
        }
    }
    let after = rest[end..].chars().next();
    // A lifetime is a quote and a *short* name (`'a`, `'static`): an empty run
    // is a string whose first character is not a name character (`' - '`), and
    // a long run followed by a space is prose in a string
    // (`'unexpected value; …'`), not a lifetime.
    let name = &rest[..end];
    let shape = end > 0
        && (end <= 2 || name == "static")
        && matches!(
            after,
            None | Some(' ' | '\t' | '\n' | '\r' | '>' | ',' | ')' | ']' | '}' | ':' | '+')
        );
    if shape {
        let Some(close) = rest.find('\'') else {
            return false;
        };
        if rest[..close].contains(['\n', '\r']) {
            return false;
        }
        // The next quote continues Rust, not this run's string: a char
        // literal, or another lifetime's short identifier in a type position.
        let neighbour = &rest[close + 1..];
        let mut next = 0usize;
        for (index, ch) in neighbour.char_indices() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                next = index + ch.len_utf8();
            } else {
                break;
            }
        }
        let next_after = neighbour[next..].chars().next();
        let continues = closes_char(rest, close)
            || (next > 0
                && (next <= 2 || &neighbour[..next] == "static")
                && matches!(
                    next_after,
                    None | Some(' ' | '\t' | '\n' | '\r' | '>' | ',' | ')' | ']' | '}' | ':' | '+')
                ));
        if continues {
            return false;
        }
    }
    rest.find('\'')
        .is_some_and(|close| !rest[..close].contains(['\n', '\r']))
}

#[cfg(test)]
mod char_mask_tests {
    use super::code_mask;

    #[test]
    fn char_literals_do_not_open_a_string() {
        let text = "if token.is_empty()\n    || token.contains('(')\n    || token.contains('\"')\n    || token.contains('\\'')\n    || token.contains('<')\n{\n    return false;\n}";
        let mask = code_mask(text);
        for (at, ch) in text.char_indices() {
            if ch == '{' || ch == '}' {
                assert!(mask[at], "brace at {at} masked as data:\n{text}");
            }
        }
        let bars = text.match_indices("||").count();
        assert_eq!(
            text.match_indices("||").filter(|(at, _)| mask[*at]).count(),
            bars,
            "a || line was masked"
        );
    }
}

#[cfg(test)]
mod raw_mask_tests {
    use super::code_mask;

    #[test]
    fn a_quote_inside_a_raw_string_is_data() {
        let text = r##"let a = r#"say "hi" and `x`"#; let z = 1;"##;
        let mask = code_mask(text);
        for needle in [r#""hi""#, "`x`"] {
            let at = text.find(needle).expect(needle);
            assert!(!mask[at], "{needle} read as code:\n{text}");
        }
        let z = text.find("let z").expect("code after");
        assert!(mask[z], "the code after the raw string is masked:\n{text}");
    }

    #[test]
    fn a_raw_string_has_no_escapes() {
        let text = r##"let a = r"c:\"; let z = `x`;"##;
        let mask = code_mask(text);
        let tick = text.find('`').expect("backtick");
        assert!(!mask[tick], "a template's own backtick is data:\n{text}");
        let z = text.find("let z").expect("code after");
        assert!(mask[z], "the code after the literal is masked:\n{text}");
        let content = text.find("c:\\").expect("content");
        assert!(!mask[content], "the raw string content is code:\n{text}");
    }

    #[test]
    fn a_byte_raw_string_is_one_literal() {
        let text = r##"let a = br#"`y`"#; let b = 2;"##;
        let mask = code_mask(text);
        let tick = text.find('`').expect("backtick");
        assert!(
            !mask[tick],
            "a backtick in a byte raw string is code:\n{text}"
        );
        let b = text.find("let b").expect("code after");
        assert!(
            mask[b],
            "the code after the byte raw string is masked:\n{text}"
        );
    }
}

#[cfg(test)]
mod slice_tests {
    use super::{function_item, function_slice, library_function_names, without_tests};

    #[test]
    fn a_function_item_keeps_visibility_doc_and_attrs_but_not_module_docs() {
        let source = "//! Module docs.\n/// Adds one.\n#[inline]\npub fn add(value: i64) -> i64 {\n    value + 1\n}\n";
        let item = function_item(source, "add").expect("item");
        assert!(item.starts_with("/// Adds one."), "{item}");
        assert!(item.contains("#[inline]"), "{item}");
        assert!(item.contains("pub fn add"), "{item}");
        assert!(!item.contains("Module docs"), "{item}");
    }

    #[test]
    fn a_test_statement_does_not_swallow_the_production() {
        let source = "#[cfg(test)]\nuse std::fmt;\npub fn after() -> i32 { 2 }\n";
        let out = without_tests(source);
        assert!(!out.contains("cfg(test)"), "{out}");
        assert!(out.contains("fn after"), "{out}");
    }

    #[test]
    fn production_after_a_test_module_survives_without_tests() {
        let source = "pub fn before() -> i32 { 1 }\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\npub fn after() -> i32 { 2 }\n";
        let out = without_tests(source);
        assert!(!out.contains("#[cfg(test)]"), "{out}");
        assert!(out.contains("fn before"), "{out}");
        assert!(out.contains("fn after"), "{out}");
    }

    #[test]
    fn a_doc_comment_mention_is_not_the_definition() {
        let source =
            "/// Calls fn hidden( in prose.\npub fn hidden(value: i64) -> i64 {\n    value\n}\n";
        let slice = function_slice(source, "hidden").expect("slice");
        assert!(slice.starts_with("fn hidden("), "{slice}");
        assert!(slice.ends_with('}'), "{slice}");
    }

    #[test]
    fn a_char_literal_brace_does_not_close_the_body() {
        let source = "fn open(text: &str) -> Option<usize> {\n    let brace = text.find('{')?;\n    Some(brace)\n}\nfn next() {}\n";
        let slice = function_slice(source, "open").expect("slice");
        assert!(slice.contains("Some(brace)"), "{slice}");
        assert!(!slice.contains("fn next"), "{slice}");
    }

    #[test]
    fn a_generic_function_is_a_slice() {
        let source = "pub fn retry<T, F>(value: T) -> T {\n    value\n}\npub fn retry_all() {}\n";
        let slice = function_slice(source, "retry").expect("slice");
        assert!(slice.starts_with("fn retry<T, F>("), "{slice}");
        assert!(!slice.contains("retry_all"), "{slice}");
        assert_eq!(
            library_function_names(source),
            vec!["retry".to_string(), "retry_all".to_string()]
        );
    }

    #[test]
    fn a_test_module_is_not_a_library() {
        let source = "pub fn count() -> i64 { 1 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn brace() {\n        let _ = '{';\n        let _ = '}';\n    }\n}\n";
        assert_eq!(library_function_names(source), vec!["count".to_string()]);
    }
}

#[cfg(test)]
mod expression_tests {
    use super::{code_mask, is_expression, normalize_code, prose_between_spans};

    #[test]
    fn normalization_keeps_literal_whitespace() {
        assert_ne!(
            normalize_code("const a = `x  y`;"),
            normalize_code("const a = `x y`;")
        );
        assert_eq!(
            normalize_code("const  a = 1;"),
            normalize_code("const a = 1;")
        );
    }

    #[test]
    fn an_inner_template_is_not_the_close() {
        let text = "`a ${b ? `c ${d}` : \"\"} e`";
        assert!(is_expression(text), "{text}");
    }

    #[test]
    fn a_template_literal_is_data() {
        let text = "returns `a\nwhen x\nb`.";
        let mask = code_mask(text);
        let at = text.find("when").expect("cue");
        assert!(!mask[at], "a cue inside a template is data");
    }

    #[test]
    fn prose_between_spans_is_not_one_value() {
        assert!(prose_between_spans(
            "the `...a` and `...b` joined by `\"/\"`"
        ));
        assert!(prose_between_spans("the `x` value of the flag"));
        assert!(!prose_between_spans("`a` and `b`"));
        assert!(!prose_between_spans("`a.b` as `u8`"));
        assert!(!prose_between_spans(
            "``` p.ext ? p.ext.startsWith(\".\") ? p.ext : `.${p.ext}` : \"\" ```"
        ));
        assert!(!prose_between_spans("plain"));
    }

    #[test]
    fn code_is_an_expression_and_prose_is_not() {
        for code in [
            "lower",
            "a + b",
            "question.trim().to_lowercase()",
            "(indexed, self.members.len())",
            "matches!(classify(&lower, &tokenize(&lower)), Shape::YesNo)",
            "\"[\"what is \", \"who is \"]\".trim()",
            "{ length: newLastLength, className: last.className }",
            "`.tok-fg-${index} { color: ${color}; }`",
            "`text-decoration: ${decorations.join(' ')};`",
        ] {
            assert!(is_expression(code), "{code}");
        }
        for prose in [
            "the value of the flag",
            "a binding and tail",
            "",
            "x; y",
            "unbalanced (",
            "unbalanced }",
        ] {
            assert!(!is_expression(prose), "{prose}");
        }
    }
}

/// Two bodies are the same code when they differ only in whitespace that the
/// language ignores: a newline before `.method()` and `a.method()` are the
/// same program. Fold whitespace, then drop it beside punctuation.
pub fn normalize_code(text: &str) -> String {
    // Whitespace inside a string or template literal is data: two bodies that
    // differ there are different programs, so only code whitespace collapses.
    let mask = code_mask(text);
    let chars: Vec<char> = text.chars().collect();
    let offsets: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let mut out = String::with_capacity(text.len());
    let mut pending = false;
    for (at, ch) in chars.iter().copied().enumerate() {
        let code = mask.get(offsets[at]).copied().unwrap_or(true);
        if code && ch.is_whitespace() {
            pending = true;
            continue;
        }
        if pending {
            pending = false;
            let keep = if code {
                let previous = out.chars().last();
                let binds_left = matches!(ch, '.' | ',' | ')' | ']' | '}' | ';' | '?' | ':');
                let opens = matches!(previous, Some('(' | '[' | '{' | '.' | '!' | '&' | '*'));
                !(binds_left || opens)
            } else {
                true
            };
            if keep && !out.is_empty() {
                out.push(' ');
            }
        }
        out.push(ch);
    }
    out
}

/// A block comment outside a string or a char literal.
/// Returns `true` when `text.bytes().enumerate().any(|(at, byte)| byte == b'/' && mask[at] && text.as_bytes().get(at + 1) == Some(&b'*'))`.
pub fn has_block_comment(text: &str) -> bool {
    let mask = code_mask(text);
    text.bytes()
        .enumerate()
        .any(|(at, byte)| byte == b'/' && mask[at] && text.as_bytes().get(at + 1) == Some(&b'*'))
}

/// The end (one past the closing hash run) of a raw string literal whose
/// prefix sits at `at`: `r"…"`, `r#"…"#`, `r##"…"##`, and the `b`/`c`
/// prefixed forms. A raw string has no escapes, and a `"` is content unless a
/// `#` run of the opening's length follows it. An unterminated literal masks
/// the rest of the text: the conservative reading.
pub(crate) fn raw_string_end(bytes: &[u8], at: usize) -> Option<usize> {
    let start = match bytes[at] {
        b'r' => at,
        b'b' | b'c' if bytes.get(at + 1) == Some(&b'r') => at + 1,
        _ => return None,
    };
    // A literal opens a token: `var` is not `v` then a raw string.
    if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_') {
        return None;
    }
    let mut cursor = start + 1;
    let mut hashes = 0usize;
    while bytes.get(cursor) == Some(&b'#') {
        hashes += 1;
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'"') {
        return None;
    }
    cursor += 1;
    while cursor < bytes.len() {
        if bytes[cursor] == b'"'
            && (0..hashes).all(|index| bytes.get(cursor + 1 + index) == Some(&b'#'))
        {
            return Some(cursor + 1 + hashes);
        }
        cursor += 1;
    }
    Some(bytes.len())
}

/// True where a byte may delimit a block: the code mask, with every macro
/// argument hidden. `json!({ … })` and `format!("{}")` are token trees, not
/// blocks; their braces and brackets are data at any nesting depth.
pub fn block_brace_mask(text: &str) -> Vec<bool> {
    let mut mask = code_mask(text);
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        // A macro call is a name then `!` then a delimiter (`ident ! ( … )` is
        // legal); a `!` before `=` is a comparison and never opens a tree.
        if !mask[at]
            || bytes[at] != b'!'
            || !bytes
                .get(at.wrapping_sub(1))
                .is_some_and(|prev| prev.is_ascii_alphanumeric() || *prev == b'_' || *prev == b'>')
        {
            at += 1;
            continue;
        }
        let mut open = at + 1;
        while open < bytes.len() && bytes[open].is_ascii_whitespace() {
            open += 1;
        }
        let close = match bytes.get(open) {
            Some(b'(') => b')',
            Some(b'[') => b']',
            Some(b'{') => b'}',
            _ => {
                at += 1;
                continue;
            }
        };
        let mut stack = vec![close];
        let mut end = None;
        let mut cursor = open + 1;
        while cursor < bytes.len() {
            if !mask[cursor] {
                cursor += 1;
                continue;
            }
            match bytes[cursor] {
                b'(' => stack.push(b')'),
                b'[' => stack.push(b']'),
                b'{' => stack.push(b'}'),
                b')' | b']' | b'}' => {
                    if stack.last() == Some(&bytes[cursor]) {
                        stack.pop();
                    }
                    if stack.is_empty() {
                        end = Some(cursor);
                        break;
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
        if let Some(end) = end {
            for slot in mask.iter_mut().take(end + 1).skip(open) {
                *slot = false;
            }
            at = end + 1;
        } else {
            at += 1;
        }
    }
    mask
}

/// Whether `text` carries a brace that delimits a block, not a macro argument.
pub fn has_block_brace(text: &str) -> bool {
    let mask = block_brace_mask(text);
    text.bytes()
        .enumerate()
        .any(|(at, byte)| matches!(byte, b'{' | b'}') && mask[at])
}

/// True where a byte is code: false inside a string, a raw string, a char
/// literal, or a comment. A brace inside `"{}"`, `r#"…"#`, or `'{'` is data,
/// not a block delimiter. A raw string has no escapes and ends only at a `"`
/// followed by its own `#` run, so a `"` in its content is data too.
pub fn code_mask(text: &str) -> Vec<bool> {
    code_mask_inner(text, true, false)
}

/// The mask for TypeScript/JavaScript source: like `code_mask`, but a regex
/// literal (`/^https?:\/\//i`) is data, so a `//` inside it is not a line
/// comment. A `/` after a value is division and stays code.
pub fn code_mask_ts(text: &str) -> Vec<bool> {
    code_mask_inner(text, true, true)
}

/// The mask for a language that does not spell a literal with a backtick: a
/// backtick is code unless a string, char literal, raw string, or comment
/// holds it. A prose fence stays code, so a fence can be stripped without
/// touching a char literal (`` '`' ``) that is data.
pub fn code_mask_without_templates(text: &str) -> Vec<bool> {
    code_mask_inner(text, false, false)
}

/// The mask for a Python source line: a quoted literal is data, but an
/// f-string's `{…}` interpolation is code. The same row a TypeScript template
/// uses for `${…}`; the law that reads the name does not change.
pub fn code_mask_py(text: &str) -> Vec<bool> {
    let mut mask = code_mask_inner(text, false, false);
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        if (bytes[at] == b'"' || bytes[at] == b'\'') && is_fstring_prefix(bytes, at) {
            let quote = bytes[at];
            if bytes.get(at + 1) == Some(&quote) && bytes.get(at + 2) == Some(&quote) {
                at += 3;
                continue;
            }
            let mut cursor = at + 1;
            while cursor < bytes.len() {
                if bytes[cursor] == b'\\' {
                    cursor += 2;
                    continue;
                }
                if bytes[cursor] == quote {
                    break;
                }
                if bytes[cursor] == b'{' {
                    if bytes.get(cursor + 1) == Some(&b'{') {
                        cursor += 2;
                        continue;
                    }
                    let start = cursor + 1;
                    let mut depth = 1usize;
                    let mut end = start;
                    let mut simple = true;
                    while end < bytes.len() && depth > 0 {
                        match bytes[end] {
                            b'{' => {
                                depth += 1;
                                simple = false;
                            }
                            b'}' => depth -= 1,
                            // A format specifier, conversion, debug `=`, a
                            // nested string, or a call is content or an effect.
                            b':' | b'!' | b'=' | b'"' | b'\'' | b'(' | b')' | b'[' | b']' => {
                                simple = false
                            }
                            _ => {}
                        }
                        end += 1;
                    }
                    let inner_end = end.saturating_sub(1);
                    if simple && inner_end > start {
                        let inner = &text[start..inner_end];
                        if is_simple_interpolation(inner) {
                            for slot in mask.iter_mut().take(inner_end).skip(start) {
                                *slot = true;
                            }
                        }
                    }
                    cursor = end;
                    continue;
                }
                cursor += 1;
            }
            at = cursor;
        } else {
            at += 1;
        }
    }
    mask
}

/// A binding read inside an f-string is code only when the interpolation is a
/// plain name or member path. A format spec (`:x`), conversion (`!r`), debug
/// spelling (`=`), call, subscript, or nested string is refused: substituting
/// there changes the observed output.
fn is_simple_interpolation(expr: &str) -> bool {
    let expr = expr.trim();
    !expr.is_empty()
        && expr.chars().any(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && expr
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | ' '))
}

/// The quote is an f-string's when it is immediately preceded by `f`/`F`, or
/// `rf`/`fr` in either case, and that prefix is not the tail of a longer name.
fn is_fstring_prefix(bytes: &[u8], at: usize) -> bool {
    if at == 0 {
        return false;
    }
    let previous = bytes[at - 1];
    if matches!(previous, b'f' | b'F') {
        // `rf"…"` / `fr"…"` put an `r` before the `f`.
        if at >= 2 && matches!(bytes[at - 2], b'r' | b'R') {
            return at < 3 || !(bytes[at - 3].is_ascii_alphanumeric() || bytes[at - 3] == b'_');
        }
        return at < 2 || !(bytes[at - 2].is_ascii_alphanumeric() || bytes[at - 2] == b'_');
    }
    if matches!(previous, b'r' | b'R') && at >= 2 && matches!(bytes[at - 2], b'f' | b'F') {
        return at < 3 || !(bytes[at - 3].is_ascii_alphanumeric() || bytes[at - 3] == b'_');
    }
    false
}

/// A `/` starts a regex when the previous token is an operator, a delimiter,
/// or a keyword that expects an expression; after a value it is division.
pub(crate) fn regex_start(text: &str, at: usize) -> bool {
    let before = text[..at].trim_end();
    match before.chars().next_back() {
        None => true,
        Some('(' | '=' | ':' | ',' | '[' | '!' | '&' | '|' | '?' | '{' | ';' | '}' | '>') => true,
        Some(ch) if ch.is_alphanumeric() || ch == '_' => {
            let word: String = before
                .chars()
                .rev()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            matches!(
                word.as_str(),
                "return"
                    | "typeof"
                    | "case"
                    | "delete"
                    | "void"
                    | "in"
                    | "of"
                    | "instanceof"
                    | "new"
                    | "yield"
                    | "await"
            )
        }
        _ => false,
    }
}

/// The index after a regex literal's closing `/` and flags, or `None` for a
/// division. An escaped slash and a `/` inside a character class do not close.
pub(crate) fn regex_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 1;
    let mut class = false;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'[' => {
                class = true;
                at += 1;
            }
            b']' => {
                class = false;
                at += 1;
            }
            b'/' if !class => {
                let mut end = at + 1;
                while end < bytes.len() && bytes[end].is_ascii_alphabetic() {
                    end += 1;
                }
                return Some(end);
            }
            b'\n' => return None,
            _ => at += 1,
        }
    }
    None
}

fn code_mask_inner(text: &str, templates: bool, regex: bool) -> Vec<bool> {
    let bytes = text.as_bytes();
    let mut mask = vec![true; bytes.len()];
    let mut at = 0usize;
    while at < bytes.len() {
        let next = bytes.get(at + 1).copied();
        if bytes[at] == b'/' && next == Some(b'/') {
            while at < bytes.len() && bytes[at] != b'\n' {
                mask[at] = false;
                at += 1;
            }
        } else if bytes[at] == b'/' && next == Some(b'*') {
            mask[at] = false;
            at += 1;
            while at < bytes.len() {
                mask[at] = false;
                if bytes[at] == b'*' && bytes.get(at + 1) == Some(&b'/') {
                    at += 1;
                    mask[at] = false;
                    break;
                }
                at += 1;
            }
        } else if regex
            && bytes[at] == b'/'
            && regex_start(text, at)
            && let Some(end) = regex_end(bytes, at)
        {
            for slot in mask.iter_mut().take(end).skip(at) {
                *slot = false;
            }
            at = end;
        } else if let Some(end) = raw_string_end(bytes, at) {
            // The prefix (`r`, `br`, `cr`) stays code: the explainer finds a
            // raw string by its prefix and swaps it for a placeholder before
            // any fence scan. Its delimiter, content, and closing hash run are
            // data.
            let start = if bytes[at] == b'r' { at } else { at + 1 };
            for slot in mask.iter_mut().take(end).skip(start + 1) {
                *slot = false;
            }
            at = end;
        } else if bytes[at] == b'"' {
            mask[at] = false;
            at += 1;
            while at < bytes.len() {
                mask[at] = false;
                if bytes[at] == b'\\' {
                    at += 1;
                    if at < bytes.len() {
                        mask[at] = false;
                    }
                } else if bytes[at] == b'"' {
                    at += 1;
                    break;
                }
                at += 1;
            }
        } else if templates && bytes[at] == b'`' {
            at = mask_template(bytes, &mut mask, at);
        } else if bytes[at] == b'\'' && opens_single_quote(text, at) {
            mask[at] = false;
            at += 1;
            while at < bytes.len() {
                mask[at] = false;
                if bytes[at] == b'\\' {
                    at += 1;
                    if at < bytes.len() {
                        mask[at] = false;
                    }
                } else if bytes[at] == b'\'' {
                    at += 1;
                    break;
                }
                at += 1;
            }
        } else {
            at += 1;
        }
    }
    mask
}

/// Mask a template literal: its text is data, its `${ … }` interpolations are
/// code (a name inside `${…}` is a reference, not template text). Returns the
/// index after the closing backtick.
fn mask_template(bytes: &[u8], mask: &mut [bool], start: usize) -> usize {
    let mut at = start;
    mask[at] = false;
    at += 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => {
                mask[at] = false;
                at += 1;
                if at < bytes.len() {
                    mask[at] = false;
                    at += 1;
                }
            }
            b'`' => {
                mask[at] = false;
                return at + 1;
            }
            b'$' if bytes.get(at + 1) == Some(&b'{') => {
                mask[at] = true;
                mask[at + 1] = true;
                at += 2;
                let mut depth = 1i32;
                while at < bytes.len() && depth > 0 {
                    match bytes[at] {
                        b'{' => {
                            depth += 1;
                            mask[at] = true;
                            at += 1;
                        }
                        b'}' => {
                            depth -= 1;
                            mask[at] = true;
                            at += 1;
                        }
                        b'`' => at = mask_template(bytes, mask, at),
                        b'"' | b'\'' => {
                            let open = bytes[at];
                            mask[at] = false;
                            at += 1;
                            while at < bytes.len() {
                                mask[at] = false;
                                if bytes[at] == b'\\' {
                                    at += 1;
                                    if at < bytes.len() {
                                        mask[at] = false;
                                    }
                                } else if bytes[at] == open {
                                    at += 1;
                                    break;
                                }
                                at += 1;
                            }
                        }
                        _ => {
                            mask[at] = true;
                            at += 1;
                        }
                    }
                }
            }
            _ => {
                mask[at] = false;
                at += 1;
            }
        }
    }
    at
}

/// Whether the `'` at `at` opens a char literal rather than a lifetime.
/// Returns `true` when `rest[first.len_utf8()..].starts_with('\'')`.
pub fn closes_char(text: &str, at: usize) -> bool {
    let rest = &text[at + 1..];
    let Some(first) = rest.chars().next() else {
        return false;
    };
    if first == '\\' {
        return rest.find('\'').is_some_and(|end| end <= 8);
    }
    rest[first.len_utf8()..].starts_with('\'')
}

/// Whether a declaration's head declares no value: no `->`, or `-> ()`.
///
/// Reader and writer share this one test, so a unit function's tail is a
/// statement in both: the reader names it `then`, the writer emits no
/// `return`. A declared value keeps `return`.
pub fn declares_unit(head: &str) -> bool {
    // The return arrow is the one after the parameter list's closing paren; a
    // `->` inside a parameter type (`key: impl Fn(NodeId) -> (Tier, u64)`) is
    // not the function's return.
    match crate::contract::return_text(head) {
        None => true,
        Some(returned) => returned.trim().trim_end_matches('{').trim() == "()",
    }
}

/// The shared brace matcher: the first depth-zero `}` for the `{` at `open`.
/// Language adapters and the host use this one operation; a comment-aware
/// matcher is a distinct law (see `contract`).
pub fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}
