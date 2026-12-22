//! Reuse existing project/dependency/std utilities before writing a custom body.
//!
//! The resolver returns one typed API; this adapter builds the smallest call
//! body (preserving the original signature, attributes and docs), adds the
//! server's import path when needed, and returns a receipt for the plan.

use plugin_lsp::resolve::{ApiNeed, ResolvedApi, need_from_spec, resolve_best_excluding};
use rheo_reason::code_source::function_item;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReuseProposal {
    pub file: PathBuf,
    pub function: String,
    pub before: String,
    pub after: String,
    pub healed_item: String,
    pub sentence: String,
    pub reused_apis: Vec<String>,
    pub imports_added: Vec<String>,
    pub custom_lines: usize,
    pub custom_lines_saved: usize,
}

fn return_type(header: &str) -> Option<String> {
    let (_, after) = header.rsplit_once("->")?;
    let value = after
        .split('{')
        .next()
        .unwrap_or(after)
        .split("where")
        .next()
        .unwrap_or(after)
        .trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn signature_params(header: &str) -> Option<Vec<(String, String)>> {
    let open = header.find('(')?;
    let close = header[open..].find(')')? + open;
    let inside = &header[open + 1..close];
    let mut out = Vec::new();
    for raw in inside.split(',') {
        let raw = raw.trim();
        if raw.is_empty() || raw == "self" || raw == "&self" || raw == "&mut self" {
            continue;
        }
        let (name, ty) = raw.split_once(':')?;
        let name = name.trim().trim_start_matches("mut ").trim();
        if name.is_empty() {
            continue;
        }
        out.push((name.to_string(), ty.trim().to_string()));
    }
    Some(out)
}

fn utility_params(signature: &str) -> Option<Vec<(Option<String>, String)>> {
    let open = signature.find('(')?;
    let close = signature[open..].find(')')? + open;
    let inside = &signature[open + 1..close];
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let push = |raw: &str, out: &mut Vec<(Option<String>, String)>| {
        let raw = raw.trim();
        if raw.is_empty() || raw == "self" || raw == "&self" || raw == "&mut self" || raw == "..." {
            return;
        }
        if let Some((name, ty)) = raw.split_once(':') {
            let name = name.trim().trim_start_matches("mut ").trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                out.push((Some(name.to_string()), ty.trim().to_string()));
                return;
            }
        }
        out.push((None, raw.to_string()));
    };
    for (offset, ch) in inside.char_indices() {
        match ch {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                push(&inside[start..offset], &mut out);
                start = offset + 1;
            }
            _ => {}
        }
    }
    if start <= inside.len() {
        push(&inside[start..], &mut out);
    }
    Some(out)
}

fn normalize_type(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '&' && *ch != '\'')
        .collect::<String>()
}

fn adapt_arg(name: &str, function_ty: &str, utility_ty: &str) -> Option<String> {
    let function_norm = normalize_type(function_ty);
    let utility_norm = normalize_type(utility_ty);
    if function_norm == utility_norm {
        return Some(name.to_string());
    }
    let utility_trim = utility_ty.trim();
    let function_trim = function_ty.trim();
    let generic = utility_trim
        .chars()
        .all(|ch| ch.is_ascii_uppercase() || matches!(ch, '&' | '\'' | ' '));
    if generic {
        return Some(name.to_string());
    }
    if utility_trim.starts_with('&') && !function_trim.starts_with('&') {
        let mut inner = utility_trim;
        if let Some(rest) = inner.strip_prefix("&mut ") {
            inner = rest.trim();
        } else if let Some(rest) = inner.strip_prefix('&') {
            inner = rest.trim();
        }
        if normalize_type(inner) == function_norm {
            return Some(format!("&{name}"));
        }
        if inner.starts_with('[') && function_norm.starts_with("vec<") {
            return Some(format!("&{name}"));
        }
        if inner == "str" && function_norm == "string" {
            return Some(format!("&{name}"));
        }
    }
    if utility_trim.starts_with("&[") && function_norm.starts_with("&vec<") {
        return Some(name.to_string());
    }
    if utility_trim.starts_with('&')
        && let Some(rest) = function_trim.strip_prefix('&')
        && normalize_type(rest) == utility_norm.trim_start_matches('&')
    {
        return Some(name.to_string());
    }
    None
}

fn args_for_call(
    function_params: &[(String, String)],
    utility_signature: Option<&str>,
) -> Option<Vec<String>> {
    let params = match utility_signature {
        Some(signature) => utility_params(signature)?,
        None => function_params
            .iter()
            .map(|(name, ty)| (Some(name.clone()), ty.clone()))
            .collect(),
    };
    if params.is_empty() {
        return Some(Vec::new());
    }
    if params.len() == function_params.len() {
        let mut args = Vec::new();
        for ((utility_name, utility_ty), (function_name, function_ty)) in
            params.iter().zip(function_params)
        {
            let _ = utility_name;
            args.push(adapt_arg(function_name, function_ty, utility_ty)?);
        }
        return Some(args);
    }
    if params.len() == 1 {
        let wanted = normalize_type(&params[0].1);
        if let Some((name, ty)) = function_params
            .iter()
            .find(|(_, ty)| normalize_type(ty) == wanted)
        {
            return Some(vec![adapt_arg(name, ty, &params[0].1)?]);
        }
        if function_params.len() == 1 {
            return Some(vec![adapt_arg(
                &function_params[0].0,
                &function_params[0].1,
                &params[0].1,
            )?]);
        }
    }
    None
}

fn has_import(source: &str, import_path: &str) -> bool {
    let line = format!("use {import_path};");
    source.lines().any(|candidate| candidate.trim() == line)
}

fn add_import(source: &str, utility: &ResolvedApi) -> Result<(String, Option<String>), String> {
    let Some(import_path) = utility.import_path.as_deref() else {
        return Ok((source.to_string(), None));
    };
    if has_import(source, import_path) {
        return Ok((source.to_string(), None));
    }
    let edits = if utility.import_edits.is_empty() {
        vec![plugin_lsp::construct_import(source, import_path)]
    } else {
        utility.import_edits.clone()
    };
    let updated = plugin_lsp::apply_edits(source, &edits)?;
    let added = edits
        .iter()
        .map(|edit| edit.new_text.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let added = if added.is_empty() {
        format!("use {import_path};")
    } else {
        added
    };
    Ok((updated, Some(added)))
}

fn body_line_count(item: &str) -> usize {
    let Some(open) = item.find('{') else {
        return 0;
    };
    let Some(close) = item.rfind('}') else {
        return 0;
    };
    if close <= open {
        return 0;
    }
    item[open + 1..close]
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
}

type FunctionNeed = (ApiNeed, Vec<(String, String)>, Option<String>);

fn need_for_function(source: &str, name: &str, goal: &str, file: &Path) -> Option<FunctionNeed> {
    let item = function_item(source, name)?;
    let open = item.find('{')?;
    let header = &item[..open];
    let params = signature_params(header)?;
    let ret = return_type(header);
    let spec_need = rheo_reason::adapter::project_prose("goal", goal)
        .ok()
        .map(|spec| need_from_spec(&spec, goal));
    let mut actions: Vec<String> = Vec::new();
    let lower = goal.to_ascii_lowercase();
    for word in lower.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_') {
        if word.len() >= 3
            && !matches!(
                word,
                "the"
                    | "and"
                    | "for"
                    | "with"
                    | "that"
                    | "this"
                    | "from"
                    | "into"
                    | "returns"
                    | "return"
                    | "value"
                    | "values"
                    | "function"
            )
        {
            actions.push(word.to_string());
        }
    }
    let mut context = Vec::new();
    if let Some(spec_need) = spec_need {
        actions.extend(spec_need.actions);
        context.extend(spec_need.context);
    }
    for (param, ty) in &params {
        context.push(param.clone());
        context.push(ty.clone());
    }
    let mut seen = std::collections::BTreeSet::new();
    actions.retain(|word| seen.insert(word.clone()));
    let mut seen = std::collections::BTreeSet::new();
    context.retain(|item| seen.insert(item.clone()));
    let need = ApiNeed {
        actions,
        context,
        output_type: ret.clone(),
        error_policy: ret.as_deref().and_then(|ret| {
            if ret.contains("Result") {
                Some("result".to_string())
            } else if ret.contains("Option") {
                Some("option".to_string())
            } else {
                None
            }
        }),
        file: Some(file.to_path_buf()),
    };
    Some((need, params, ret))
}

fn call_item(item: &str, utility: &ResolvedApi, args: &[String]) -> Option<(String, String)> {
    let open = item.find('{')?;
    let header = &item[..=open];
    let close = item.rfind('}')?;
    if close < open {
        return None;
    }
    let call = if args.is_empty() {
        format!("{}()", utility.call_name())
    } else {
        format!("{}({})", utility.call_name(), args.join(", "))
    };
    let body = match header.split("->").nth(1) {
        Some(ret) if ret.trim_start().starts_with("()") => format!("    {call};\n"),
        _ => format!("    {call}\n"),
    };
    let new_item = format!("{header}\n{body}{}", &item[close..]);
    Some((new_item, call))
}

/// Build a reuse proposal for one existing function when a live project or
/// installed API matches its contract and parameter shape.
pub(crate) fn propose(
    root: &Path,
    file: &Path,
    name: &str,
    goal: &str,
) -> Result<Option<ReuseProposal>, String> {
    let source =
        fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let relative = file.strip_prefix(root).unwrap_or(file).to_path_buf();
    let Some(item) = function_item(&source, name) else {
        return Ok(None);
    };
    let Some((need, params, _ret)) = need_for_function(&source, name, goal, &relative) else {
        return Ok(None);
    };
    let Some(utility) = resolve_best_excluding(root, &need, Some((file, name))) else {
        return Ok(None);
    };
    let Some(args) = args_for_call(&params, utility.signature.as_deref()) else {
        return Ok(None);
    };
    let Some((healed_item, _call)) = call_item(item, &utility, &args) else {
        return Ok(None);
    };
    let at = source
        .find(item)
        .ok_or_else(|| format!("{}: function `{name}` span not found", file.display()))?;
    let mut after = String::with_capacity(source.len());
    after.push_str(&source[..at]);
    after.push_str(&healed_item);
    after.push_str(&source[at + item.len()..]);
    let (after, import) = add_import(&after, &utility)?;
    let mut imports_added = Vec::new();
    if let Some(import) = &import {
        imports_added.push(import.clone());
    }
    let api_label = match (&utility.import_path, utility.scope) {
        (Some(path), scope) => format!("{} ({}, {})", path, utility.name, scope.label()),
        (None, scope) => format!("{} ({})", utility.name, scope.label()),
    };
    let sentence = format!("calls existing {}", utility.call_name());
    let custom_lines = 1usize;
    let custom_lines_saved = body_line_count(item).saturating_sub(custom_lines);
    Ok(Some(ReuseProposal {
        file: file.to_path_buf(),
        function: name.to_string(),
        before: source,
        after,
        healed_item,
        sentence,
        reused_apis: vec![api_label],
        imports_added,
        custom_lines,
        custom_lines_saved,
    }))
}
