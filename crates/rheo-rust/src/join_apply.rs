//! The join applier: emit the inner-build/outer-probe plan for a Rust nested
//! equi-join and re-read the emitted function. The engine's `cegis::join_site`
//! owns the plan and obligations; this module owns the Rust spelling.

use crate::core_ast::{JoinSite, join_site};

/// The rewrite and its receipt. `source` is the whole file with the join
/// region replaced; `digest` is the red-before commitment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinApply {
    pub name: String,
    pub before: String,
    pub after: String,
    pub source: String,
    pub digest: u64,
    pub lines_before: usize,
    pub lines_after: usize,
    /// The engine theory's receipt: the cost and the obligations.
    pub plan: String,
    pub reread: Result<(), String>,
}

impl JoinApply {
    pub fn receipt(&self) -> String {
        format!(
            "{}; lines {} -> {}; red-before {:016x}; re-read {}",
            self.plan,
            self.lines_before,
            self.lines_after,
            self.digest,
            match &self.reread {
                Ok(()) => "ok".to_string(),
                Err(reason) => format!("refused: {reason}"),
            }
        )
    }
}

pub fn apply_join(source: &str, name: &str) -> Result<JoinApply, String> {
    let site = join_site(source, name)?;
    let synthesis = rheo_reason::adapter::join_site(&site.shape, site.guards);
    if !synthesis.live() {
        return Err(format!("the join theory refused: {}", synthesis.receipt()));
    }
    let plan = synthesis.receipt();
    let (start, end) = site.span;
    let indent: String = source[start..]
        .chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .collect();
    let before = source[start..end].to_string();
    let after = match site.shape.body {
        rheo_reason::adapter::JoinBody::Count => emit_count_join(&site, &indent)?,
        rheo_reason::adapter::JoinBody::Push => emit_push_join(&site, &indent)?,
    };
    let lines_before = before.lines().count();
    let lines_after = after.lines().count();
    let digest = fnv(&before);
    let mut updated = String::with_capacity(source.len() + after.len());
    updated.push_str(&source[..start]);
    updated.push_str(&after);
    updated.push_str(&source[end..]);
    let reread = crate::core_ast::function_slice(&updated, name)
        .ok_or_else(|| "the rewritten function is missing".to_string())
        .and_then(crate::code_prose::explain_function)
        .map(|_| ());
    if let Err(reason) = &reread {
        return Err(format!("the emitted plan does not read back: {reason}"));
    }
    Ok(JoinApply {
        name: name.to_string(),
        before,
        after,
        source: updated,
        digest,
        lines_before,
        lines_after,
        plan,
        reread,
    })
}

fn emit_count_join(site: &JoinSite, indent: &str) -> Result<String, String> {
    let shape = &site.shape;
    let [outer_a, outer_b] = site.outer_pattern.as_slice() else {
        return Err("the outer pattern is not a pair".to_string());
    };
    let [inner_a, inner_b] = site.inner_pattern.as_slice() else {
        return Err("the inner pattern is not a pair".to_string());
    };
    let inner_value = if *inner_a == shape.right_key {
        inner_b
    } else if *inner_b == shape.right_key {
        inner_a
    } else {
        return Err("the inner pattern has no value beside the key".to_string());
    };
    let residual = shape.residual.as_deref().unwrap_or("true");
    let left = &shape.left;
    let right = &shape.right;
    let left_key = &shape.left_key;
    let right_key = &shape.right_key;
    let accumulator = &site.accumulator;
    let mut out = String::new();
    out.push_str(&format!(
        "{indent}let mut index: std::collections::HashMap<&str, Vec<&str>> = std::collections::HashMap::new();\n"
    ));
    out.push_str(&format!(
        "{indent}for ({inner_a}, {inner_b}) in {right} {{\n"
    ));
    out.push_str(&format!(
        "{indent}    index.entry({right_key}.as_str()).or_default().push({inner_value}.as_str());\n"
    ));
    out.push_str(&format!("{indent}}}\n"));
    out.push_str(&format!("{indent}let mut {accumulator} = 0;\n"));
    out.push_str(&format!(
        "{indent}for ({outer_a}, {outer_b}) in {left} {{\n"
    ));
    out.push_str(&format!(
        "{indent}    if let Some(arguments) = index.get({left_key}.as_str()) {{\n"
    ));
    out.push_str(&format!(
        "{indent}        for {inner_value} in arguments {{\n"
    ));
    out.push_str(&format!(
        "{indent}            let {inner_value} = {inner_value}.to_string();\n"
    ));
    out.push_str(&format!("{indent}            if {residual} {{\n"));
    out.push_str(&format!("{indent}                {accumulator} += 1;\n"));
    out.push_str(&format!("{indent}            }}\n"));
    out.push_str(&format!("{indent}        }}\n"));
    out.push_str(&format!("{indent}    }}\n"));
    out.push_str(&format!("{indent}}}\n"));
    Ok(out)
}

/// The push plan: build a `HashMap<Key, Vec<Item>>` from the right collection,
/// then probe for each left element in source order and push the projection.
/// The output order is the nested loop's order (outer, then inner), which the
/// `order_preserving_probe` obligation and the compiled differential check.
fn emit_push_join(site: &JoinSite, indent: &str) -> Result<String, String> {
    let shape = &site.shape;
    let [outer_key, outer_value] = site.outer_pattern.as_slice() else {
        return Err("the outer pattern is not a pair".to_string());
    };
    let [inner_key, inner_value] = site.inner_pattern.as_slice() else {
        return Err("the inner pattern is not a pair".to_string());
    };
    let projection = shape
        .projection
        .as_deref()
        .ok_or_else(|| "the push join has no projection".to_string())?;
    let residual = shape.residual.as_deref().unwrap_or("true");
    let left = &shape.left;
    let right = &shape.right;
    let left_key = &shape.left_key;
    let right_key = &shape.right_key;
    let out_name = &site.accumulator;
    let mut out = String::new();
    out.push_str(&format!(
        "{indent}let mut index: std::collections::HashMap<_, Vec<_>> = std::collections::HashMap::new();\n"
    ));
    out.push_str(&format!(
        "{indent}for ({inner_key}, {inner_value}) in {right} {{\n"
    ));
    out.push_str(&format!(
        "{indent}    index.entry(*{right_key}).or_default().push((*{inner_key}, *{inner_value}));\n"
    ));
    out.push_str(&format!("{indent}}}\n"));
    out.push_str(&format!("{indent}let mut {out_name} = Vec::new();\n"));
    out.push_str(&format!(
        "{indent}for ({outer_key}, {outer_value}) in {left} {{\n"
    ));
    out.push_str(&format!(
        "{indent}    if let Some(bucket) = index.get({left_key}) {{\n"
    ));
    out.push_str(&format!(
        "{indent}        for ({inner_key}, {inner_value}) in bucket {{\n"
    ));
    out.push_str(&format!("{indent}            if {residual} {{\n"));
    out.push_str(&format!(
        "{indent}                {out_name}.push({projection});\n"
    ));
    out.push_str(&format!("{indent}            }}\n"));
    out.push_str(&format!("{indent}        }}\n"));
    out.push_str(&format!("{indent}    }}\n"));
    out.push_str(&format!("{indent}}}\n"));
    Ok(out)
}

/// The first function in `source` whose body is a nested equi-join, or
/// `None`. A named function restricts the search; after a rewrite the shape is
/// gone, so a caller can loop until this returns `None`.
pub fn apply_join_first(source: &str, only: Option<&str>) -> Option<JoinApply> {
    for name in rheo_reason::adapter::library_function_names(source) {
        if only.is_some_and(|wanted| wanted != name) {
            continue;
        }
        if let Ok(applied) = apply_join(source, &name) {
            return Some(applied);
        }
    }
    None
}

/// FNV-1a over the original source: the red-before commitment.
fn fnv(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
