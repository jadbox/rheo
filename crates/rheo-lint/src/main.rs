//! `rheo-lint` — the surface linter.
//!
//! A linter for wires that go nowhere: a declared key bound to a target the
//! program never defines. The first law is the Go/Viper config binding
//! (`BindPFlag("key", Flags().Lookup("flag"))`); the shape is language-neutral
//! and the extractor lives in `rheo_code::surface`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rheo_reason::reference::ReferenceVerdict;

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if matches!(
                name,
                "vendor" | ".git" | "node_modules" | "target" | "testdata" | "generated"
            ) {
                continue;
            }
            walk(&path, out);
        } else if name.ends_with(".go") {
            out.push(path);
        }
    }
}

/// Replace a call to `name` with `callee`, at an identifier boundary and only
/// when the next non-space byte is `(`. A line comment is left alone.
fn replace_in_line(line: &str, name: &str, callee: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + name.len()..].chars().next();
        let boundary = |ch: Option<char>| !ch.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let tail = &rest[at + name.len()..];
        let call = boundary(before) && boundary(after) && tail.trim_start().starts_with('(');
        out.push_str(&rest[..at]);
        if call {
            out.push_str(callee);
        } else {
            out.push_str(name);
        }
        rest = &rest[at + name.len()..];
    }
    out.push_str(rest);
    out
}

fn replace_call(text: &str, name: &str, callee: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if line.trim_start().starts_with("//") {
            out.push_str(line);
        } else {
            out.push_str(&replace_in_line(line, name, callee));
        }
        out.push('\n');
    }
    if !text.ends_with('\n') {
        out.pop();
    }
    out
}

fn render_core(term: &rheo_reason::core_ir::CoreIR) -> String {
    use rheo_reason::core_ir::{Atom, Node};
    match &term.node {
        Node::Atom(Atom::Var(name)) => name.clone(),
        Node::Atom(Atom::Lit(text)) => format!("{text:?}"),
        Node::Atom(Atom::Place(name)) => name.clone(),
        Node::App { op, args } => format!(
            "{op}({})",
            args.iter().map(render_core).collect::<Vec<_>>().join(", ")
        ),
        Node::Seq(items) => format!(
            "({})",
            items.iter().map(render_core).collect::<Vec<_>>().join(", ")
        ),
        _ => format!("{:?}", term.node),
    }
}

/// The last identifier of a receiver expression: `pflag`, `fs`,
/// `c.Flags`, `localNonPersistentFlags`.
fn receiver_root(receiver: &str) -> &str {
    receiver
        .split(|ch: char| ch.is_whitespace() || "=,:{}".contains(ch))
        .rev()
        .find(|token| !token.is_empty())
        .unwrap_or("")
        .trim_end_matches(['.', ')', '('])
}

/// A `Lookup` on a flag set, not on a standard-library table (`pprof`,
/// `runtime`, `reflect`, ...). A bare variable is a plausible flag set.
fn is_flag_lookup(receiver: &str) -> bool {
    let root = receiver_root(receiver);
    if root.is_empty() {
        return false;
    }
    if root.contains("Flags") || root.contains("FlagSet") || root == "pflag" || root == "flag" {
        return true;
    }
    !root.contains('.')
        && !matches!(
            root,
            "pprof"
                | "runtime"
                | "reflect"
                | "debug"
                | "sql"
                | "net"
                | "http"
                | "mime"
                | "json"
                | "elf"
        )
}

fn module_root(path: &Path) -> PathBuf {
    let mut dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    loop {
        if dir.join("go.mod").is_file() {
            return dir;
        }
        if !dir.pop() {
            break;
        }
    }
    path.parent().unwrap_or(Path::new(".")).to_path_buf()
}

fn walk_ts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if matches!(
                name,
                "node_modules" | ".git" | "dist" | "build" | "target" | "coverage"
            ) {
                continue;
            }
            walk_ts(&path, out);
        } else if name.ends_with(".ts")
            || name.ends_with(".tsx")
            || name.ends_with(".js")
            || name.ends_with(".mjs")
            || name.ends_with(".cjs")
        {
            out.push(path);
        }
    }
}

/// The command variable a file declares: `var repoCmd = &cobra.Command{`.
/// More than one is ambiguous (a file may declare a root and a subcommand).
fn file_command(text: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for line in text.lines() {
        let line = line.trim_start();
        let Some(rest) = line.strip_prefix("var ") else {
            continue;
        };
        let Some((name, tail)) = rest.split_once(' ') else {
            continue;
        };
        if tail.trim_start().starts_with("= &cobra.Command{") {
            if found.is_some() {
                return None;
            }
            found = Some(name.to_string());
        }
    }
    found
}

/// Point a key's binding at the file's own command instead of another one.
fn rewrite_binding_receiver(text: &str, key: &str, old: &str, new: &str) -> String {
    let needle = format!("viper.BindPFlag(\"{key}\", {old}.Flags().Lookup(");
    let replacement = format!("viper.BindPFlag(\"{key}\", {new}.Flags().Lookup(");
    text.replace(&needle, &replacement)
}

/// Rename a viper key in the calls that name it. A flag-name literal
/// (`Lookup("token")`) is not a key and is left alone.
fn rename_viper_key(text: &str, key: &str, new_key: &str) -> String {
    let mut out = text.to_string();
    for prefix in [
        "BindPFlag(\"",
        "BindEnv(\"",
        "SetDefault(\"",
        "GetString(\"",
        "GetBool(\"",
        "GetInt(\"",
        "GetInt64(\"",
        "GetDuration(\"",
        "GetStringSlice(\"",
        "Get(\"",
    ] {
        out = out.replace(&format!("{prefix}{key}\""), &format!("{prefix}{new_key}\""));
    }
    out
}

/// Write a real service witness: start the app with an in-memory SQLite
/// database and probe its static GET routes. The app opens its own database,
/// so the witness needs no mock.
fn write_service_witness(
    dir: &Path,
    entry: &Path,
    service: &rheo_code::surface::TsService,
    routes: &[rheo_code::surface::TsRoute],
) -> Option<(String, Vec<String>)> {
    let port_env = service.port_env.as_deref()?;
    let file_name = entry.file_name()?.to_str()?;
    let mut probes: Vec<&rheo_code::surface::TsRoute> = routes
        .iter()
        .filter(|route| {
            route.method == "GET"
                && route.path.starts_with("/api")
                && !route.path.contains(':')
                && !route.path.contains('*')
        })
        .collect();
    probes.sort_by(|left, right| left.path.cmp(&right.path));
    probes.dedup_by(|left, right| left.path == right.path);
    if probes.is_empty() {
        return None;
    }
    let mut body = String::from(
        "// Generated by rheo-lint. Re-run `--ts-routes --repair`.\n\
         // A real service witness: the app opens its own SQLite database.\n\
         import { spawn } from 'node:child_process'\n\
         import { mkdtempSync } from 'node:fs'\n\
         import { tmpdir } from 'node:os'\n\
         import { dirname, join } from 'node:path'\n\
         import { fileURLToPath } from 'node:url'\n\
         import { after, test } from 'node:test'\n\
         import assert from 'node:assert/strict'\n\n\
         const here = dirname(fileURLToPath(import.meta.url))\n\
         const dir = mkdtempSync(join(tmpdir(), 'rheo-db-'))\n\
         const port = 18000 + (process.pid % 1000)\n",
    );
    body.push_str(&format!(
        "const env = {{ ...process.env, {port_env}: String(port)"
    ));
    if let Some(db_env) = &service.db_env {
        body.push_str(&format!(", {db_env}: ':memory:'"));
    }
    for side in &service.side_envs {
        body.push_str(&format!(", {side}: join(dir, '{side}')"));
    }
    body.push_str(" }\n");
    body.push_str(&format!(
        "const child = spawn(process.execPath, ['--disable-warning=ExperimentalWarning', './{file_name}'], {{\n  cwd: here,\n  env,\n  stdio: ['ignore', 'pipe', 'pipe'],\n}})\n"
    ));
    body.push_str(
        "let log = ''\n\
         child.stdout.on('data', (chunk) => { log += chunk })\n\
         child.stderr.on('data', (chunk) => { log += chunk })\n\
         after(() => { child.kill('SIGTERM') })\n\n\
         async function probe(path) {\n\
         \x20 for (let i = 0; i < 100; i++) {\n\
         \x20   try {\n\
         \x20     return await fetch(`http://127.0.0.1:${port}${path}`)\n\
         \x20   } catch {\n\
         \x20     await new Promise((resolve) => setTimeout(resolve, 100))\n\
         \x20   }\n\
         \x20 }\n\
         \x20 throw new Error(`the service did not answer ${path}\\n${log}`)\n\
         }\n\n",
    );
    for probe in &probes {
        body.push_str(&format!(
            "test('GET {path}', async () => {{\n  const res = await probe('{path}')\n  assert.ok(res.status < 500, `status ${{res.status}}\\n${{log}}`)\n}})\n\n",
            path = probe.path
        ));
    }
    let stale = dir.join("route_witness.test.ts");
    let _ = std::fs::remove_file(stale);
    let target = dir.join("route_witness.test.mjs");
    std::fs::write(&target, body).ok()?;
    Some((
        target.display().to_string(),
        probes.iter().map(|probe| probe.path.clone()).collect(),
    ))
}

/// A relative module path from one directory to a file.
fn relative_from(from: &Path, to: &Path) -> String {
    let from: Vec<_> = from.components().collect();
    let to: Vec<_> = to.components().collect();
    let mut common = 0;
    while common < from.len() && common < to.len() && from[common] == to[common] {
        common += 1;
    }
    let mut out = std::path::PathBuf::new();
    for _ in common..from.len() {
        out.push("..");
    }
    for component in &to[common..] {
        out.push(component);
    }
    format!("./{}", out.display())
}

fn js_json(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_string())
}

/// Replace `{name}` with `${name}` for each captured seed variable.
fn js_interpolate(path: &str, captures: &[String]) -> String {
    let mut out = path.to_string();
    for capture in captures {
        out = out.replace(&format!("{{{capture}}}"), &format!("${{{capture}}}"));
    }
    out
}

/// Synthesize a missing route plugin from a spec and register it.
fn synth_route(root: &Path, route: &serde_json::Value) -> Result<String, String> {
    let file = root.join(route["file"].as_str().ok_or("route.file is required")?);
    let register = root.join(
        route["register"]
            .as_str()
            .ok_or("route.register is required")?,
    );
    let module = file
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or("route.file has no stem")?
        .to_string();
    let method = route["method"].as_str().unwrap_or("get");
    let path = route["path"].as_str().ok_or("route.path is required")?;
    let kind = route["kind"].as_str().unwrap_or("count");
    let param = route["param"].as_str().ok_or("route.param is required")?;
    let table = route["table"].as_str().ok_or("route.table is required")?;
    let where_col = route["where"].as_str().ok_or("route.where is required")?;
    let field = route["field"].as_str().unwrap_or("n");

    if !file.is_file() {
        let body = match kind {
            "count" => format!(
                "export default async function {module}Routes(app) {{\n  app.{method}('{path}', async (req) => {{\n    const {param} = Number(req.params.{param})\n    const row = app.db.prepare('SELECT COUNT(*) AS {field} FROM {table} WHERE {where_col} = ?').get({param})\n    return {{ {field}: row.{field} }}\n  }})\n}}\n"
            ),
            "list" => format!(
                "export default async function {module}Routes(app) {{\n  app.{method}('{path}', async (req) => {{\n    const {param} = Number(req.params.{param})\n    return app.db.prepare('SELECT * FROM {table} WHERE {where_col} = ?').all({param})\n  }})\n}}\n"
            ),
            "sum" => format!(
                "export default async function {module}Routes(app) {{\n  app.{method}('{path}', async (req) => {{\n    const {param} = Number(req.params.{param})\n    const row = app.db.prepare('SELECT SUM({field}) AS total FROM {table} WHERE {where_col} = ?').get({param})\n    return {{ total: row.total }}\n  }})\n}}\n"
            ),
            "composed" => {
                let operations = route["operations"]
                    .as_array()
                    .ok_or("route.operations is required")?;
                let mut select = Vec::new();
                let mut returns = Vec::new();
                for operation in operations {
                    match operation["kind"].as_str() {
                        Some("count") => {
                            select.push("COUNT(*) AS count".to_string());
                            returns.push("count: row.count".to_string());
                        }
                        Some("sum") => {
                            let sum = operation["field"]
                                .as_str()
                                .ok_or("a sum operation needs a field")?;
                            select.push(format!("SUM({sum}) AS total"));
                            returns.push("total: row.total".to_string());
                        }
                        _ => return Err("a composed route supports count and sum".to_string()),
                    }
                }
                if select.is_empty() {
                    return Err("a composed route needs one operation".to_string());
                }
                format!(
                    "export default async function {module}Routes(app) {{\n  app.{method}('{path}', async (req) => {{\n    const {param} = Number(req.params.{param})\n    const row = app.db.prepare('SELECT {} FROM {table} WHERE {where_col} = ?').get({param})\n    return {{ {} }}\n  }})\n}}\n",
                    select.join(", "),
                    returns.join(", ")
                )
            }
            "latest" | "oldest" => {
                let order = if kind == "latest" {
                    "position DESC, id DESC"
                } else {
                    "position, id"
                };
                format!(
                    "export default async function {module}Routes(app) {{\n  app.{method}('{path}', async (req) => {{\n    const {param} = Number(req.params.{param})\n    return app.db.prepare('SELECT * FROM {table} WHERE {where_col} = ? ORDER BY {order} LIMIT 1').get({param})\n  }})\n}}\n"
                )
            }
            other => return Err(format!("route.kind {other} is not synthesized")),
        };
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::write(&file, body).map_err(|error| error.to_string())?;
    }

    let current = std::fs::read_to_string(&register).map_err(|error| error.to_string())?;
    if !current.contains(&format!("{module}Routes")) {
        let import_path = register
            .parent()
            .and_then(|parent| file.strip_prefix(parent).ok())
            .map(|rel| format!("./{}", rel.display()))
            .unwrap_or_else(|| {
                format!(
                    "./{}",
                    file.file_name().unwrap_or_default().to_string_lossy()
                )
            });
        let mut lines: Vec<String> = current.lines().map(str::to_string).collect();
        let import_at = lines
            .iter()
            .rposition(|line| line.starts_with("import "))
            .map(|at| at + 1)
            .unwrap_or(0);
        lines.insert(
            import_at,
            format!("import {module}Routes from '{import_path}';"),
        );
        let register_after = route["register_after"].as_str();
        let register_at = lines
            .iter()
            .position(|line| register_after.is_some_and(|after| line.contains(after)))
            .or_else(|| {
                lines
                    .iter()
                    .rposition(|line| line.contains("app.register("))
            })
            .map(|at| at + 1)
            .unwrap_or(lines.len());
        lines.insert(register_at, format!("app.register({module}Routes);"));
        std::fs::write(&register, lines.join("\n") + "\n").map_err(|error| error.to_string())?;
    }
    Ok(file.display().to_string())
}

/// Build a seeded, payload-asserting route witness from a JSON spec.
fn build_ts_witness(root: &Path, spec_path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(spec_path).map_err(|error| error.to_string())?;
    let spec: serde_json::Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let mut synthesized = String::new();
    if let Some(route) = spec.get("route") {
        synthesized = synth_route(root, route)?;
    }
    let harness = spec["harness"]
        .as_str()
        .unwrap_or("test/helpers/server.mjs");
    let output = root.join(
        spec["output"]
            .as_str()
            .unwrap_or("test/api/route_witness.seed.test.mjs"),
    );
    let cases = spec["cases"].as_array().ok_or("cases is required")?;
    let harness_rel = relative_from(output.parent().unwrap_or(root), &root.join(harness));
    let mut body = String::from(
        "// Generated by rheo-lint from a witness spec.\n\
         import { test } from 'node:test'\n\
         import assert from 'node:assert/strict'\n",
    );
    body.push_str(&format!(
        "import {{ startServer }} from '{harness_rel}'\n\n"
    ));
    for case in cases {
        let name = case["name"].as_str().ok_or("case.name is required")?;
        let request = case["request"].as_str().ok_or("case.request is required")?;
        body.push_str(&format!(
            "test('{name}', async (t) => {{\n  const s = await startServer(t)\n"
        ));
        let mut captures: Vec<String> = Vec::new();
        if let Some(seeds) = case["seed"].as_array() {
            for (index, seed) in seeds.iter().enumerate() {
                let method = seed["method"].as_str().unwrap_or("POST");
                let path = seed["path"].as_str().ok_or("seed.path is required")?;
                let path = js_interpolate(path, &captures);
                let json = seed
                    .get("body")
                    .map(js_json)
                    .unwrap_or_else(|| "undefined".to_string());
                body.push_str(&format!(
                    "  const seed{index} = await s.request(`{path}`, {{ method: '{method}', body: {json} }})\n  assert.ok(seed{index}.status < 400, `seed {index}: ${{seed{index}.status}}`)\n"
                ));
                if let Some(capture) = seed["capture"].as_str() {
                    let from = seed["from"].as_str().unwrap_or("id");
                    body.push_str(&format!("  const {capture} = seed{index}.body.{from}\n"));
                    captures.push(capture.to_string());
                }
            }
        }
        let request = js_interpolate(request, &captures);
        body.push_str(&format!("  const res = await s.request(`{request}`)\n"));
        let expect = &case["expect"];
        if let Some(status) = expect.get("status").and_then(|value| value.as_u64()) {
            body.push_str(&format!("  assert.equal(res.status, {status})\n"));
        }
        if let Some(length) = expect.get("length").and_then(|value| value.as_u64()) {
            body.push_str(&format!("  assert.equal(res.body.length, {length})\n"));
        }
        if let Some(first) = expect.get("first").and_then(|value| value.as_object()) {
            for (key, value) in first {
                body.push_str(&format!(
                    "  assert.equal(res.body[0].{key}, {})\n",
                    js_json(value)
                ));
            }
        }
        if let Some(fields) = expect.get("body").and_then(|value| value.as_object()) {
            for (key, value) in fields {
                body.push_str(&format!(
                    "  assert.equal(res.body.{key}, {})\n",
                    js_json(value)
                ));
            }
        }
        body.push_str("})\n\n");
    }
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(&output, body).map_err(|error| error.to_string())?;
    let mut message = format!("witnessed {} case(s) in {}", cases.len(), output.display());
    if !synthesized.is_empty() {
        message.push_str(&format!("; synthesized {synthesized}"));
    }
    Ok(message)
}

fn plural(word: &str) -> String {
    if word.ends_with('s') {
        word.to_string()
    } else if word.ends_with('y')
        && !word.ends_with("ay")
        && !word.ends_with("ey")
        && !word.ends_with("oy")
        && !word.ends_with("uy")
    {
        format!("{}ies", &word[..word.len() - 1])
    } else {
        format!("{word}s")
    }
}

fn camel(segment: &str) -> String {
    let mut out = String::new();
    for (index, part) in segment.split(['-', '_']).enumerate() {
        if index == 0 {
            out.push_str(part);
        } else {
            let mut chars = part.chars();
            if let Some(first) = chars.next() {
                out.extend(first.to_uppercase());
                out.push_str(chars.as_str());
            }
        }
    }
    out
}

/// Compile a prose clause into the same spec the JSON witness compiler takes.
/// `GET /api/pages/:pageId/latest-tile returns the most recent tile on the page`
fn prose_spec(root: &Path, clause: &str) -> Result<serde_json::Value, String> {
    let mut parts = clause.splitn(3, ' ');
    let method = parts.next().unwrap_or("GET").to_uppercase();
    let path = parts.next().ok_or("the clause needs `METHOD /path`")?;
    if !path.starts_with('/') {
        return Err("the second word must be a route path starting with /".to_string());
    }
    let rest = parts.next().unwrap_or("").trim();
    let lower = rest.to_lowercase();
    let composed = lower.contains("number of") && lower.contains("sum of");
    let (kind, cue) = if composed {
        ("composed", "number of")
    } else if lower.contains("most recent") {
        ("latest", "most recent")
    } else if lower.contains("latest") {
        ("latest", "latest")
    } else if lower.contains("newest") {
        ("latest", "newest")
    } else if lower.contains("oldest") || lower.contains("earliest") {
        (
            "oldest",
            if lower.contains("oldest") {
                "oldest"
            } else {
                "earliest"
            },
        )
    } else if lower.contains("number of") {
        ("count", "number of")
    } else if lower.contains("sum of") {
        ("sum", "sum of")
    } else {
        return Err(
            "the clause needs an operation: most recent/latest/newest, oldest/earliest, number of, sum of, or number of ... and the sum of ..."
                .to_string(),
        );
    };
    let after = lower
        .split_once(cue)
        .map(|(_, tail)| tail.trim())
        .unwrap_or(lower.as_str());
    let (entity, owner, sum_field) = if kind == "composed" {
        let count_after = lower
            .split_once("number of")
            .map(|(_, tail)| tail.trim())
            .unwrap_or("");
        let count_entity = count_after
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_end_matches(',');
        let sum_after = lower
            .split_once("sum of")
            .map(|(_, tail)| tail.trim())
            .unwrap_or("");
        let (field, tail) = sum_after
            .split_once(" for the ")
            .or_else(|| sum_after.split_once(" over the "))
            .ok_or("the composed clause needs `number of <entity> and the sum of <field> for the <entity> on the <owner>`")?;
        let field = field.trim().to_string();
        let (entity, owner) = tail
            .split_once(" on the ")
            .or_else(|| tail.split_once(" in the "))
            .ok_or("the composed clause needs `<entity> on the <owner>`")?;
        let entity = entity
            .trim()
            .trim_start_matches("the ")
            .split_whitespace()
            .next()
            .unwrap_or("");
        let owner = owner
            .trim()
            .trim_start_matches("the ")
            .split_whitespace()
            .next()
            .unwrap_or("");
        if entity.is_empty() || owner.is_empty() || field.is_empty() {
            return Err("the composed clause needs a field, an entity, and an owner".to_string());
        }
        if !count_entity.eq_ignore_ascii_case(entity) {
            return Err(format!(
                "the composed clause counts `{count_entity}` and sums `{entity}`; they must be one entity"
            ));
        }
        (entity.to_string(), owner.to_string(), Some(field))
    } else if kind == "sum" {
        let (field, tail) = after
            .split_once(" for the ")
            .or_else(|| after.split_once(" over the "))
            .ok_or("the sum clause needs `sum of <field> for the <entity> on the <owner>`")?;
        let field = field.trim().to_string();
        if field.is_empty() {
            return Err("the sum clause needs a field".to_string());
        }
        let (entity, owner) = tail
            .split_once(" on the ")
            .or_else(|| tail.split_once(" in the "))
            .ok_or("the sum clause needs `<entity> on the <owner>`")?;
        let entity = entity
            .trim()
            .trim_start_matches("the ")
            .split_whitespace()
            .next()
            .unwrap_or("");
        let owner = owner
            .trim()
            .trim_start_matches("the ")
            .split_whitespace()
            .next()
            .unwrap_or("");
        if entity.is_empty() || owner.is_empty() {
            return Err("the entity and the owner must be words".to_string());
        }
        (entity.to_string(), owner.to_string(), Some(field))
    } else {
        let (entity_phrase, owner_phrase) = after
            .split_once(" on the ")
            .or_else(|| after.split_once(" in the "))
            .or_else(|| after.split_once(" for the "))
            .ok_or("the clause needs `<entity> on the <owner>`")?;
        let entity = entity_phrase
            .trim()
            .trim_start_matches("the ")
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_end_matches(',')
            .to_string();
        let owner = owner_phrase
            .trim()
            .trim_start_matches("the ")
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim_end_matches(',')
            .to_string();
        (entity, owner, None)
    };
    let table = plural(&entity);
    let where_col = format!("{owner}_id");
    let param = path
        .split('/')
        .find_map(|segment| segment.strip_prefix(':'))
        .ok_or("the path needs a :parameter")?
        .to_string();
    let last = path.rsplit('/').next().unwrap_or("");
    let module = camel(last);
    let route_dir = root.join("src/routes");
    let route_dir = if route_dir.is_dir() {
        route_dir
    } else {
        root.join("src")
    };
    let route_file = route_dir.join(format!("{module}.js"));
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .map(|rel| rel.display().to_string())
            .unwrap_or_else(|_| path.display().to_string())
    };
    let service = [
        "src/server.js",
        "server.js",
        "src/index.js",
        "src/main.js",
        "src/index.ts",
        "src/main.ts",
    ]
    .iter()
    .map(|name| root.join(name))
    .find(|path| {
        std::fs::read_to_string(path).is_ok_and(|text| {
            text.contains("app.register(") || text.contains("serve(") || text.contains(".listen(")
        })
    })
    .ok_or("no service entry (server.js, index.js, main.ts) was found")?;
    let harness = [
        "test/helpers/server.mjs",
        "test/helpers/server.js",
        "test/helpers/app.mjs",
    ]
    .iter()
    .map(|name| root.join(name))
    .find(|path| path.is_file())
    .ok_or("no test harness (test/helpers/server.mjs) was found")?;
    let test_dir = if root.join("test/api").is_dir() {
        root.join("test/api")
    } else {
        root.join("test")
    };
    let output = test_dir.join("route_witness.prose.test.mjs");
    let owner_base = path
        .split(&format!("/:{param}"))
        .next()
        .unwrap_or(path)
        .to_string();
    let child_path = format!("{owner_base}/{{page}}/{table}");
    let request = path.replace(&format!(":{param}"), "{page}");
    let seed = if matches!(kind, "sum" | "composed") {
        serde_json::json!([
            {"method": "POST", "path": owner_base, "body": {"name": "rheo"}, "capture": "page"},
            {"method": "POST", "path": child_path, "body": {"title": "A", "url": "https://a.example", "w": 2}},
            {"method": "POST", "path": child_path, "body": {"title": "B", "url": "https://b.example", "w": 3}}
        ])
    } else {
        serde_json::json!([
            {"method": "POST", "path": owner_base, "body": {"name": "rheo"}, "capture": "page"},
            {"method": "POST", "path": child_path, "body": {"title": "A", "url": "https://a.example"}},
            {"method": "POST", "path": child_path, "body": {"title": "B", "url": "https://b.example"}}
        ])
    };
    let expect = match kind {
        "count" => serde_json::json!({"status": 200, "body": {"count": 2}}),
        "sum" => serde_json::json!({"status": 200, "body": {"total": 5}}),
        "composed" => serde_json::json!({"status": 200, "body": {"count": 2, "total": 5}}),
        "oldest" => serde_json::json!({"status": 200, "body": {"title": "A"}}),
        _ => serde_json::json!({"status": 200, "body": {"title": "B"}}),
    };
    Ok(serde_json::json!({
        "harness": relative(&harness),
        "output": relative(&output),
        "route": {
            "file": relative(&route_file),
            "register": relative(&service),
            "register_after": format!("app.register({table}Routes);"),
            "method": method.to_lowercase(),
            "path": path,
            "kind": kind,
            "table": table,
            "where": where_col,
            "param": param,
            "field": sum_field.clone().unwrap_or_else(|| "count".to_string()),
            "operations": if kind == "composed" {
                serde_json::json!([
                    {"kind": "count", "field": "count"},
                    {"kind": "sum", "field": sum_field.clone().unwrap_or_default()}
                ])
            } else {
                serde_json::json!([])
            }
        },
        "cases": [{
            "name": format!("{} {} (prose)", method, path),
            "request": request,
            "seed": seed,
            "expect": expect
        }]
    }))
}

struct TsDuplicate {
    start: usize,
    end: usize,
    line: usize,
    params: String,
    body: String,
}

/// Top-level definitions of `name`: an arrow const/let or a function. The body
/// is the expression (arrow) or the `return` expression (function), so two
/// spellings of the same helper compare equal.
fn ts_duplicate_definitions(source: &str, name: &str) -> Vec<TsDuplicate> {
    let escaped = regex::escape(name);
    let mut out = Vec::new();
    if let Ok(arrow) = regex::Regex::new(&format!(
        r"(?m)^[ \t]*(?:export\s+)?(?:const|let)\s+{}\s*=\s*\(([^)]*)\)\s*=>\s*([^;]+);",
        escaped
    )) {
        for captures in arrow.captures_iter(source) {
            let whole = captures.get(0).expect("whole");
            out.push(TsDuplicate {
                start: whole.start(),
                end: whole.end(),
                line: source[..whole.start()].matches('\n').count() + 1,
                params: captures[1].to_string(),
                body: captures[2].trim().to_string(),
            });
        }
    }
    if let Ok(function) = regex::Regex::new(&format!(
        r"(?m)^[ \t]*(?:export\s+)?function\s+{}\s*\(([^)]*)\)\s*(?::[^{{]+)?\{{",
        escaped
    )) {
        for captures in function.captures_iter(source) {
            let whole = captures.get(0).expect("whole");
            let open = whole.end() - 1;
            let Some(close) = matching_ts_brace(source, open) else {
                continue;
            };
            let body = source[open + 1..close].trim();
            let body = body.strip_prefix("return ").unwrap_or(body).trim();
            let body = body.trim_end_matches(';').trim();
            out.push(TsDuplicate {
                start: whole.start(),
                end: close + 1,
                line: source[..whole.start()].matches('\n').count() + 1,
                params: captures[1].to_string(),
                body: body.to_string(),
            });
        }
    }
    out.sort_by_key(|definition| definition.start);
    out
}

fn matching_ts_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (offset, ch) in text[open..].char_indices() {
        if let Some(open_quote) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == open_quote {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' | '`' => quote = Some(ch),
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// Cut a quoted duplicate: the defs must have the same params and the same
/// normalized body. The shared module is `<dir>/<name>.ts`; every member keeps
/// its import and the receipt cites both sides.
fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The one behavior oracle rule: a write is lawful only when a suite names it.
/// A preview writes nothing and is free. The proof (compiler deadness, the
/// import census, the body key) is not a behavior oracle by itself.
fn require_behavior_oracle(suite: Option<&str>) -> Result<(), String> {
    if suite.is_none() {
        return Err(
            "no behavior oracle names this cut; a write needs `--suite=<cmd>` (a preview is free)"
                .to_string(),
        );
    }
    Ok(())
}

fn run_suite(root: &Path, command: &str) -> Result<(), String> {
    let status = std::process::Command::new("sh")
        .arg("-c")
        .arg(command)
        .current_dir(root)
        .status()
        .map_err(|error| error.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("suite red: {command}"))
    }
}

fn cut_ts_duplicate(
    root: &Path,
    name: &str,
    write: bool,
    suite: Option<&str>,
) -> Result<String, String> {
    let mut files = Vec::new();
    walk_ts(root, &mut files);
    let mut found: Vec<(PathBuf, String, TsDuplicate)> = Vec::new();
    for file in files {
        let file_name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if !(file_name.ends_with(".ts") || file_name.ends_with(".tsx"))
            || file_name.contains(".test.")
            || file_name.contains(".spec.")
        {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for definition in ts_duplicate_definitions(&text, name) {
            found.push((file.clone(), text.clone(), definition));
        }
    }
    if found.len() < 2 {
        return Err(format!(
            "no quoted duplicate `{name}`: {} definition(s)",
            found.len()
        ));
    }
    let params = found[0].2.params.clone();
    let body = found[0].2.body.clone();
    if found
        .iter()
        .any(|(_, _, definition)| definition.params != params || definition.body != body)
    {
        return Err(format!(
            "`{name}` definitions differ; a quoted duplicate must have one body"
        ));
    }
    let shared = found[0]
        .0
        .parent()
        .unwrap_or(Path::new("."))
        .join(format!("{name}.ts"));
    let helper = format!("export function {name}({params}) {{\n  return {body};\n}}\n");
    let cites: Vec<String> = found
        .iter()
        .map(|(file, text, definition)| {
            format!(
                "{}:{} ({} lines, {} chars)",
                file.display(),
                definition.line,
                text[definition.start..definition.end].lines().count(),
                definition.end - definition.start
            )
        })
        .collect();
    let interior = (found.len() - 1) * 1000 / found.len();
    let mut receipt = format!(
        "duplicate {name}: {} -> {}\nproof: body {:016x} equal across {} definitions\ninterior: {} copies -> 1 helper ({}.{}% fewer duplicate definitions)\n",
        cites.join(", "),
        shared.display(),
        fnv1a(&body),
        found.len(),
        found.len(),
        interior / 10,
        interior % 10
    );
    if !write {
        receipt.push_str(&helper);
        if let Some(suite) = suite {
            receipt.push_str(&format!("suite: {suite} (not run; preview)\n"));
        }
        return Ok(receipt);
    }
    require_behavior_oracle(suite)?;
    if let Some(suite) = suite {
        run_suite(root, suite)?;
        receipt.push_str(&format!("suite before: {suite} green\n"));
    }
    std::fs::write(&shared, &helper).map_err(|error| error.to_string())?;
    let originals: Vec<(PathBuf, String)> = found
        .iter()
        .map(|(file, text, _)| (file.clone(), text.clone()))
        .collect();
    for (file, text, definition) in &found {
        let relative = relative_from(file.parent().unwrap_or(Path::new(".")), &shared);
        let import = format!("import {{ {name} }} from {relative:?};");
        let mut edited = String::new();
        edited.push_str(&text[..definition.start]);
        edited.push_str(&text[definition.end..]);
        let mut lines: Vec<String> = edited.lines().map(str::to_string).collect();
        let at = lines
            .iter()
            .rposition(|line| line.starts_with("import ") || line.starts_with("} from "))
            .map(|at| at + 1)
            .unwrap_or(0);
        lines.insert(at, import);
        std::fs::write(file, lines.join("\n") + "\n").map_err(|error| error.to_string())?;
    }
    if let Some(suite) = suite
        && let Err(error) = run_suite(root, suite)
    {
        for (file, text) in &originals {
            let _ = std::fs::write(file, text);
        }
        let _ = std::fs::remove_file(&shared);
        return Err(format!("{error}; the cut was restored"));
    }
    if let Some(suite) = suite {
        receipt.push_str(&format!("suite after: {suite} green\n"));
    }
    receipt.push_str(&format!("wrote {}\n", shared.display()));
    Ok(receipt)
}

fn walk_text(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if matches!(
                name,
                "node_modules" | ".git" | "dist" | "build" | "target" | "coverage" | "vendor"
            ) {
                continue;
            }
            walk_text(&path, out);
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "json")
        ) {
            out.push(path);
        }
    }
}

fn walk_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if matches!(name, "target" | ".git" | "vendor" | "node_modules") {
                continue;
            }
            walk_rs(&path, out);
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
}

fn import_specifiers(text: &str) -> Vec<String> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r#"(?:from\s*|require\(\s*|import\(\s*|import\s+)['"]([^'"]+)['"]"#)
            .expect("import regex")
    });
    re.captures_iter(text)
        .map(|captures| captures[1].to_string())
        .collect()
}

fn resolves_to(spec: &str, importer: &Path, candidate: &Path) -> bool {
    if !(spec.starts_with("./") || spec.starts_with("../")) {
        return false;
    }
    let base = importer.parent().unwrap_or(Path::new(".")).join(spec);
    let mut paths = vec![base.clone()];
    for ext in ["js", "ts", "tsx", "jsx", "mjs", "cjs"] {
        paths.push(base.with_extension(ext));
        paths.push(base.join(format!("index.{ext}")));
    }
    for path in paths {
        if let (Ok(a), Ok(b)) = (
            std::fs::canonicalize(&path),
            std::fs::canonicalize(candidate),
        ) && a == b
        {
            return true;
        }
    }
    false
}

/// Cut a dead file: the import census must be empty, the file must not be an
/// entry, and the suite (when given) is green before and after. The receipt
/// names the census, the size, and the 100% file cut.
fn cut_dead_file(
    root: &Path,
    relative: &str,
    write: bool,
    suite: Option<&str>,
) -> Result<String, String> {
    let candidate = std::fs::canonicalize(root.join(relative))
        .map_err(|error| format!("{relative}: {error}"))?;
    let stem = candidate
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    if matches!(stem, "main" | "index" | "app" | "server" | "cli") {
        return Err(format!("`{stem}` is an entry point, not a dead file"));
    }
    let original = std::fs::read(&candidate).map_err(|error| error.to_string())?;
    let mut files = Vec::new();
    walk_text(root, &mut files);
    let mut importers = Vec::new();
    for file in &files {
        if std::fs::canonicalize(file).ok().as_deref() == Some(candidate.as_path()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for spec in import_specifiers(&text) {
            if resolves_to(&spec, file, &candidate) {
                let at = text.find(&spec).unwrap_or(0);
                let line = text[..at].matches('\n').count() + 1;
                importers.push(format!("{}:{}", file.display(), line));
            }
        }
    }
    if !importers.is_empty() {
        importers.sort();
        return Err(format!("still imported by {}", importers.join(", ")));
    }
    let lines = String::from_utf8_lossy(&original).lines().count();
    let verdict = ReferenceVerdict::dead(
        "import census",
        candidate.display().to_string(),
        vec![format!("0 importers across {} files", files.len())],
    );
    let mut receipt = format!(
        "dead file: {} ({lines} lines, {} bytes)\n{}cut: 100.0% of the file\n",
        candidate.display(),
        original.len(),
        verdict.render()
    );
    if !write {
        receipt.push_str(&format!("would remove {}\n", candidate.display()));
        if let Some(suite) = suite {
            receipt.push_str(&format!("suite: {suite} (not run; preview)\n"));
        }
        return Ok(receipt);
    }
    require_behavior_oracle(suite)?;
    if let Some(suite) = suite {
        run_suite(root, suite)?;
        receipt.push_str(&format!("suite before: {suite} green\n"));
    }
    std::fs::remove_file(&candidate).map_err(|error| error.to_string())?;
    if let Some(suite) = suite
        && let Err(error) = run_suite(root, suite)
    {
        let _ = std::fs::write(&candidate, &original);
        return Err(format!("{error}; the file was restored"));
    }
    if let Some(suite) = suite {
        receipt.push_str(&format!("suite after: {suite} green\n"));
    }
    receipt.push_str(&format!("removed {}\n", candidate.display()));
    Ok(receipt)
}

/// The compiler's dead-code oracle: every `dead_code` warning in a crate,
/// grouped by file, with the warned item name.
fn cargo_dead_items(root: &Path, cargo_args: &str) -> Result<Vec<(String, String)>, String> {
    let output = std::process::Command::new("cargo")
        .arg("check")
        .arg("--message-format=json")
        .args(cargo_args.split_whitespace())
        .current_dir(root)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "cargo check is red: {}",
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .last()
                .unwrap_or("")
        ));
    }
    let mut out = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let Ok(message) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if message.get("reason").and_then(|reason| reason.as_str()) != Some("compiler-message") {
            continue;
        }
        let Some(body) = message.get("message") else {
            continue;
        };
        let code = body
            .get("code")
            .and_then(|code| code.get("code"))
            .and_then(|code| code.as_str());
        if code != Some("dead_code") {
            continue;
        }
        let text = body
            .get("message")
            .and_then(|text| text.as_str())
            .unwrap_or("");
        let Some(name) = text
            .split('`')
            .nth(1)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
        else {
            continue;
        };
        let Some(span) = body
            .get("spans")
            .and_then(|spans| spans.as_array())
            .and_then(|spans| spans.first())
        else {
            continue;
        };
        let file = span
            .get("file_name")
            .and_then(|file| file.as_str())
            .unwrap_or("")
            .to_string();
        out.push((file, name));
    }
    Ok(out)
}

fn rust_function_names(source: &str) -> Vec<String> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re =
        RE.get_or_init(|| regex::Regex::new(r"\bfn\s+([A-Za-z_]\w*)\s*[(<]").expect("fn regex"));
    re.captures_iter(source)
        .map(|captures| captures[1].to_string())
        .collect()
}

fn cut_rust_dead(
    root: &Path,
    relative: &str,
    write: bool,
    suite: Option<&str>,
    cargo_args: &str,
) -> Result<String, String> {
    let candidate = std::fs::canonicalize(root.join(relative))
        .map_err(|error| format!("{relative}: {error}"))?;
    let source = std::fs::read_to_string(&candidate).map_err(|error| error.to_string())?;
    let functions = rust_function_names(&source);
    if functions.is_empty() {
        return Err("the file has no functions to prove dead".to_string());
    }
    let dead = cargo_dead_items(root, cargo_args)?;
    let suffix = candidate
        .strip_prefix(std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()))
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| relative.to_string());
    let dead_names: Vec<&str> = dead
        .iter()
        .filter(|(file, _)| file.ends_with(&suffix) || suffix.ends_with(file.as_str()))
        .map(|(_, name)| name.as_str())
        .collect();
    let live: Vec<&String> = functions
        .iter()
        .filter(|name| !dead_names.contains(&name.as_str()))
        .collect();
    if !live.is_empty() {
        return Err(format!(
            "the compiler does not prove every function dead; live: {}",
            live.iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let stem = candidate
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("");
    let mut mod_file = None;
    let mut mod_line = String::new();
    let mut mods = Vec::new();
    walk_rs(root, &mut mods);
    for file in mods {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            if line.trim() == format!("mod {stem};") || line.trim() == format!("pub mod {stem};") {
                mod_file = Some(file.clone());
                mod_line = format!("{}:{}", file.display(), index + 1);
            }
        }
        if mod_file.is_some() {
            break;
        }
    }
    let lines = source.lines().count();
    let verdict = ReferenceVerdict::dead(
        "cargo dead_code",
        candidate.display().to_string(),
        vec![format!(
            "{} item(s): {}",
            dead_names.len(),
            dead_names.join(", ")
        )],
    );
    let mut receipt = format!(
        "dead module: {} ({lines} lines, {} bytes)\ncompiler: {} dead_code item(s): {}\n{}",
        candidate.display(),
        source.len(),
        dead_names.len(),
        dead_names.join(", "),
        verdict.render()
    );
    match (&mod_file, mod_line.is_empty()) {
        (Some(_), false) => receipt.push_str(&format!("mod: {mod_line}\n")),
        _ => receipt.push_str("mod: none (an orphan; not compiled)\n"),
    }
    receipt.push_str("cut: 100.0% of the file\n");
    if !write {
        receipt.push_str(&format!("would remove {}\n", candidate.display()));
        return Ok(receipt);
    }
    require_behavior_oracle(suite)?;
    if let Some(suite) = suite {
        run_suite(root, suite)?;
        receipt.push_str(&format!("suite before: {suite} green\n"));
    }
    std::fs::remove_file(&candidate).map_err(|error| error.to_string())?;
    let mut mod_original = None;
    if let Some(file) = &mod_file {
        let original = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
        let edited: Vec<&str> = original
            .lines()
            .filter(|line| {
                line.trim() != format!("mod {stem};") && line.trim() != format!("pub mod {stem};")
            })
            .collect();
        std::fs::write(file, edited.join("\n") + "\n").map_err(|error| error.to_string())?;
        mod_original = Some((file.clone(), original));
    }
    if let Some(suite) = suite
        && let Err(error) = run_suite(root, suite)
    {
        let _ = std::fs::write(&candidate, &source);
        if let Some((file, original)) = mod_original {
            let _ = std::fs::write(file, original);
        }
        return Err(format!("{error}; the module was restored"));
    }
    if let Some(suite) = suite {
        receipt.push_str(&format!("suite after: {suite} green\n"));
    }
    receipt.push_str(&format!("removed {}\n", candidate.display()));
    Ok(receipt)
}

fn word_at(text: &str, at: usize, word: &str) -> bool {
    let before = text[..at].chars().next_back();
    let after = text[at + word.len()..].chars().next();
    let ident = |ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$';
    !before.is_some_and(ident) && !after.is_some_and(ident)
}

fn ts_function_span(source: &str, name: &str) -> Option<(usize, usize)> {
    let escaped = regex::escape(name);
    let function = regex::Regex::new(&format!(
        r"(?m)^[ \t]*(?:export\s+)?(?:async\s+)?function\s+{}\s*[<(]",
        escaped
    ))
    .ok()?;
    if let Some(captures) = function.captures(source) {
        let whole = captures.get(0)?;
        let open = source[whole.end()..].find('{')? + whole.end();
        let close = matching_ts_brace(source, open)?;
        return Some((whole.start(), close + 1));
    }
    let arrow = regex::Regex::new(&format!(
        r"(?m)^[ \t]*(?:export\s+)?(?:const|let)\s+{}\s*=\s*\([^)]*\)\s*=>",
        escaped
    ))
    .ok()?;
    if let Some(captures) = arrow.captures(source) {
        let whole = captures.get(0)?;
        if let Some(relative) = source[whole.end()..].find('{') {
            let open = whole.end() + relative;
            let close = matching_ts_brace(source, open)?;
            return Some((whole.start(), close + 1));
        }
        let end = source[whole.end()..].find(';')? + whole.end() + 1;
        return Some((whole.start(), end));
    }
    None
}

/// Cut a body the project never references: the lexical census over every
/// source, script, test, and web file must find only the definition. The
/// receipt cites the definition and the entry that does not reach it.
fn cut_ts_function(
    root: &Path,
    name: &str,
    write: bool,
    suite: Option<&str>,
) -> Result<String, String> {
    let mut files = Vec::new();
    walk_text(root, &mut files);
    let mut definition: Option<(PathBuf, String, usize, usize)> = None;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        if let Some((start, end)) = ts_function_span(&text, name) {
            definition = Some((file.clone(), text, start, end));
            break;
        }
    }
    let Some((def_file, def_text, start, end)) = definition else {
        return Err(format!("no top-level function `{name}`"));
    };
    let mut uses = Vec::new();
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        for (at, _) in text.match_indices(name) {
            if !word_at(&text, at, name) {
                continue;
            }
            if *file == def_file && at >= start && at < end {
                continue;
            }
            let line = text[..at].matches('\n').count() + 1;
            uses.push(format!("{}:{}", file.display(), line));
        }
    }
    if !uses.is_empty() {
        uses.sort();
        return Err(format!(
            "`{name}` is referenced by {} (the census is not empty)",
            uses.join(", ")
        ));
    }
    let lines = def_text[start..end].lines().count();
    let chars = end - start;
    let verdict = ReferenceVerdict::dead(
        "name census",
        format!(
            "{}:{}",
            def_file.display(),
            def_text[..start].matches('\n').count() + 1
        ),
        vec![format!("0 references in {} files", files.len())],
    );
    let mut receipt = format!(
        "dead body: {}:{} {name} ({lines} lines, {chars} chars)\ncensus: 0 references in {} files; entry {}\n{}",
        def_file.display(),
        def_text[..start].matches('\n').count() + 1,
        files.len(),
        root.join("src/main.ts").display(),
        verdict.render()
    );
    if !write {
        receipt.push_str(&format!("would remove {name}\n"));
        return Ok(receipt);
    }
    require_behavior_oracle(suite)?;
    if let Some(suite) = suite {
        run_suite(root, suite)?;
        receipt.push_str(&format!("suite before: {suite} green\n"));
    }
    let mut edited = String::new();
    edited.push_str(&def_text[..start]);
    edited.push_str(&def_text[end..]);
    std::fs::write(&def_file, &edited).map_err(|error| error.to_string())?;
    if let Some(suite) = suite
        && let Err(error) = run_suite(root, suite)
    {
        let _ = std::fs::write(&def_file, &def_text);
        return Err(format!("{error}; the body was restored"));
    }
    if let Some(suite) = suite {
        receipt.push_str(&format!("suite after: {suite} green\n"));
    }
    receipt.push_str(&format!("removed {name} from {}\n", def_file.display()));
    Ok(receipt)
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!(
            "rheo-lint [--json] [--fix] [--tests] [--organs [--repair]] [--routes [--repair]] [--optimize [--write]] [--coherence] [--rust-cli [--repair]] [--ts-routes [--repair]] [--infer-bindings [--fix|--declare]] [--infer-shape [--declare|--fix]] [--ts-infer-shape] [--bindings [--repair]] [--ts-witness=<spec.json>] [--ts-prose=<clause>] [--ts-cut-duplicate=<name> [--write --suite=<cmd>]] [--ts-cut-dead=<path> [--write --suite=<cmd>]] [--rust-cut-dead=<file> [--write --suite=<cmd>] [--cargo-args=<args>]] [--ts-cut-function=<name> [--write --suite=<cmd>]] [--perfect] <dir>\n\n\
             inert-binding: a key bound to a target the program never defines.\n\
             unwitnessed-command (--organs): a non-hidden command with no test.\n\
             --repair writes a witness test for the command's file effect.\n\
             --optimize collapses a private forwarder chain; --write applies it.\n\
             --coherence reports a config key whose document and runtime defaults disagree.\n\
             --routes reports an HTTP route with no witness; --repair writes one.\n\
             --rust-cli [--repair] <file>: document a hidden Rust CLI command.\n\
             --ts-routes [--repair] <dir>: witness a TypeScript route with vitest.\n\
             --infer-bindings [--fix|--declare] <dir>: generalize healthy bindings; remove or declare the outlier.\n\
             --infer-shape [--declare|--fix] <dir>: induce a Go call-site shape; [--shape=Lookup#0] pins it.\n\
             --ts-infer-shape <dir>: induce the TypeScript route/test shape.\n\
             --bindings [--repair] <dir>: one viper key must name one command's flag.\n\
             --ts-witness=<spec.json> <dir>: synthesize a seeded route witness (and route).\n\
             --ts-prose=\"GET /path returns the latest <entity> on the <owner>\" <dir>: prose route.\n\
             --ts-prose-spec=<clause> <dir>: print the compiled route spec without writing.\n\
             --ts-cut-duplicate=NAME [--write --suite=CMD] <dir>: cut a quoted duplicate; a write needs a behavior oracle.\n\
             --ts-cut-dead=PATH [--write --suite=CMD] <dir>: cut an unimported file; a write needs a behavior oracle.\n\
             --rust-cut-dead=FILE [--write --suite=CMD] [--cargo-args=ARGS] <crate>: cut a compiler-dead module; a write needs a behavior oracle.\n\
             --ts-cut-function=NAME [--write --suite=CMD] <dir>: cut a body with zero references; a write needs a behavior oracle.\n\
             --perfect applies every law and refuses if the suite is red.\n\
             Test files are fixtures and are skipped unless --tests is set."
        );
        return ExitCode::SUCCESS;
    }
    let json = args.iter().any(|arg| arg == "--json");
    let fix = args.iter().any(|arg| arg == "--fix");
    let tests = args.iter().any(|arg| arg == "--tests");
    let organs = args.iter().any(|arg| arg == "--organs");
    let repair = args.iter().any(|arg| arg == "--repair");
    let optimize = args.iter().any(|arg| arg == "--optimize");
    let write = args.iter().any(|arg| arg == "--write");
    let coherence = args.iter().any(|arg| arg == "--coherence");
    let perfect = args.iter().any(|arg| arg == "--perfect");
    let routes = args.iter().any(|arg| arg == "--routes");
    let rust_cli = args.iter().any(|arg| arg == "--rust-cli");
    let ts_routes = args.iter().any(|arg| arg == "--ts-routes");
    let rust_contracts = args.iter().any(|arg| arg == "--rust-contracts");
    let infer = args.iter().any(|arg| arg == "--infer-bindings");
    let infer_shape = args.iter().any(|arg| arg == "--infer-shape");
    let declare = args.iter().any(|arg| arg == "--declare");
    let shape = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--shape=").map(str::to_string));
    let calls = args.iter().any(|arg| arg == "--calls");
    let ts_infer_shape = args.iter().any(|arg| arg == "--ts-infer-shape");
    let ts_prose = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--ts-prose=").map(str::to_string));
    let ts_prose_spec = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--ts-prose-spec=").map(str::to_string));
    let cut_duplicate = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--ts-cut-duplicate=").map(str::to_string));
    let cut_suite = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--suite=").map(str::to_string));
    let cut_dead = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--ts-cut-dead=").map(str::to_string));
    let rust_cut_dead = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--rust-cut-dead=").map(str::to_string));
    let cut_function = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--ts-cut-function=").map(str::to_string));
    let cargo_args = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--cargo-args=").map(str::to_string))
        .unwrap_or_default();
    let bindings = args.iter().any(|arg| arg == "--bindings");
    let witness_spec = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--ts-witness=").map(str::to_string));
    args.retain(|arg| {
        arg != "--json"
            && arg != "--fix"
            && arg != "--tests"
            && arg != "--organs"
            && arg != "--repair"
            && arg != "--optimize"
            && arg != "--write"
            && arg != "--coherence"
            && arg != "--perfect"
            && arg != "--routes"
            && arg != "--rust-cli"
            && arg != "--ts-routes"
            && arg != "--rust-contracts"
            && arg != "--infer-bindings"
            && arg != "--infer-shape"
            && arg != "--declare"
            && arg != "--calls"
            && arg != "--ts-infer-shape"
            && arg != "--bindings"
            && !arg.starts_with("--shape=")
            && !arg.starts_with("--ts-witness=")
            && !arg.starts_with("--ts-prose=")
            && !arg.starts_with("--ts-prose-spec=")
            && !arg.starts_with("--ts-cut-duplicate=")
            && !arg.starts_with("--suite=")
            && !arg.starts_with("--ts-cut-dead=")
            && !arg.starts_with("--rust-cut-dead=")
            && !arg.starts_with("--ts-cut-function=")
            && !arg.starts_with("--cargo-args=")
    });
    let Some(root) = args.first().map(PathBuf::from) else {
        eprintln!(
            "usage: rheo-lint [--json] [--fix] [--tests] [--organs [--repair]] [--routes [--repair]] [--optimize [--write]] [--coherence] [--rust-cli [--repair]] [--ts-routes [--repair]] [--infer-bindings [--fix|--declare]] [--perfect] <dir>"
        );
        return ExitCode::from(2);
    };
    if let Some(clause) = &ts_prose_spec {
        return match prose_spec(&root, clause) {
            Ok(spec) => {
                println!("{spec}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("refused: {error}");
                ExitCode::from(1)
            }
        };
    }
    if rust_contracts {
        if repair {
            let mut repaired = 0usize;
            loop {
                let current = rheo_read::contracts::report(&root);
                let Some(finding) = current
                    .findings
                    .iter()
                    .find(|finding| matches!(finding.law.as_str(), "panics" | "errors"))
                else {
                    break;
                };
                let Some((path, line)) = finding.doc.rsplit_once(':') else {
                    break;
                };
                let Ok(number) = line.parse::<usize>() else {
                    break;
                };
                let path = if Path::new(path).is_file() {
                    PathBuf::from(path)
                } else {
                    root.join(path)
                };
                let Ok(text) = std::fs::read_to_string(&path) else {
                    break;
                };
                let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
                let start = number.saturating_sub(1).min(lines.len().saturating_sub(1));
                let heading_text = if finding.law == "panics" {
                    "# Panics"
                } else {
                    "# Errors"
                };
                let mut heading = None;
                for (offset, line) in lines[start..lines.len().min(start + 12)]
                    .iter()
                    .enumerate()
                {
                    let i = start + offset;
                    let trimmed = line.trim_start();
                    if trimmed.starts_with("///") && trimmed.contains(heading_text) {
                        heading = Some(i);
                        break;
                    }
                    if i > start && !trimmed.starts_with("///") {
                        break;
                    }
                }
                let Some(heading) = heading else {
                    break;
                };
                let mut remove_start = heading;
                if heading > 0
                    && lines[heading - 1]
                        .trim_start()
                        .trim_start_matches("///")
                        .trim()
                        .is_empty()
                {
                    remove_start = heading - 1;
                }
                let mut remove_end = heading + 1;
                while remove_end < lines.len() && lines[remove_end].trim_start().starts_with("///")
                {
                    remove_end += 1;
                }
                lines.drain(remove_start..remove_end);
                let mut out = lines.join("\n");
                if text.ends_with('\n') {
                    out.push('\n');
                }
                if std::fs::write(&path, out).is_err() {
                    break;
                }
                repaired += 1;
                eprintln!("repaired {}: removed false {heading_text}", finding.doc);
            }
            let after = rheo_read::contracts::report(&root);
            eprintln!(
                "{repaired} false contract section(s) removed; {} finding(s) remain",
                after.findings.len()
            );
            return if after.findings.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            };
        }
        let report = rheo_read::contracts::report(&root);
        for finding in &report.findings {
            println!(
                "contract-finding: {} vs {} ({})",
                finding.doc, finding.body, finding.law
            );
        }
        for proof in &report.proofs {
            println!("contract-proof: {} ({})", proof.name, proof.law);
        }
        for refusal in &report.refusals {
            println!("contract-refusal: {} ({})", refusal.doc, refusal.reason);
        }
        return if report.findings.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if rust_cli {
        let path = if root.is_dir() {
            root.join("main.rs")
        } else {
            root.clone()
        };
        let Ok(source) = std::fs::read_to_string(&path) else {
            eprintln!("refused: cannot read {}", path.display());
            return ExitCode::from(1);
        };
        let promises = rheo_code::surface::cli_promises(&path.display().to_string(), &source);
        let realizations =
            rheo_code::surface::cli_realizations(&path.display().to_string(), &source);
        let bindings = rheo_code::surface::bind(&promises, &realizations);
        for finding in rheo_code::surface::bind_findings(&promises, &realizations) {
            println!("{}", finding.receipt());
        }
        let hidden: Vec<&str> = bindings
            .iter()
            .filter_map(|binding| match binding {
                rheo_code::surface::Binding::Hidden { key, .. } => Some(key.as_str()),
                _ => None,
            })
            .collect();
        let promised: Vec<&str> = bindings
            .iter()
            .filter_map(|binding| match binding {
                rheo_code::surface::Binding::PromisedOnly { key, .. } => Some(key.as_str()),
                _ => None,
            })
            .collect();
        if repair && (!hidden.is_empty() || !promised.is_empty()) {
            let marker = "\nOther:\n";
            let Some(at) = source.find(marker) else {
                eprintln!("refused: no `Other:` help section");
                return ExitCode::from(1);
            };
            let mut insert = String::from("\nDiagnostics:\n");
            for key in &hidden {
                insert.push_str(&format!("  rheo {key}\n"));
            }
            insert.push('\n');
            let mut repaired = String::with_capacity(source.len() + insert.len());
            repaired.push_str(&source[..at]);
            repaired.push_str(&insert);
            repaired.push_str(&source[at..]);
            if std::fs::write(&path, repaired).is_err() {
                eprintln!("refused: cannot write {}", path.display());
                return ExitCode::from(1);
            }
            // The surface test is the ratchet that pinned the hidden set; a
            // documented command must shrink it, or the gate fails by design.
            if let Some(crate_root) = path.parent().and_then(|parent| parent.parent()) {
                let test = crate_root.join("tests/surface.rs");
                if let Ok(text) = std::fs::read_to_string(&test)
                    && let Ok(re) = regex::Regex::new(
                        r#"(?s)assert_eq!\(\s*hidden\s*,\s*vec!\[[^\]]*\]\s*,\s*"\{bindings:\?\}"\s*\);"#,
                    ) {
                        let replaced = re
                            .replace(&text, r#"assert!(hidden.is_empty(), "{bindings:?}");"#)
                            .to_string();
                        if replaced != text {
                            let _ = std::fs::write(&test, replaced);
                            eprintln!("ratchet: {}", test.display());
                        }
                    }
            }
            eprintln!(
                "repaired {}: documented hidden commands {:?}",
                path.display(),
                hidden
            );
            return ExitCode::SUCCESS;
        }
        if !hidden.is_empty() || !promised.is_empty() {
            for key in &hidden {
                println!("hidden-command: {key}");
            }
            for key in &promised {
                println!("promised-only: {key}");
            }
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    if calls {
        let mut files = Vec::new();
        walk(&root, &mut files);
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            for site in rheo_code::surface::go_call_sites(&file.display().to_string(), &text) {
                if site.literal.is_none() {
                    continue;
                }
                println!(
                    "{}#{} lit={:?} addr={} recv={:?} cite={}",
                    site.name,
                    site.literal.as_ref().map(|(p, _)| *p).unwrap_or(0),
                    site.literal.as_ref().map(|(_, l)| l.as_str()).unwrap_or(""),
                    site.address,
                    site.receiver,
                    site.cite
                );
            }
        }
        return ExitCode::SUCCESS;
    }

    if ts_infer_shape {
        let mut files = Vec::new();
        walk_ts(&root, &mut files);
        let mut by_root: BTreeMap<PathBuf, (Vec<rheo_code::surface::TsRoute>, Vec<String>)> =
            BTreeMap::new();
        for file in &files {
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let mut dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            loop {
                if dir.join("package.json").is_file() {
                    break;
                }
                if !dir.pop() {
                    break;
                }
            }
            let entry = by_root.entry(dir).or_default();
            if name.contains(".test.") || name.contains(".spec.") {
                entry.1.extend(rheo_code::surface::ts_requests(&text));
            } else {
                entry.0.extend(rheo_code::surface::ts_routes(
                    &file.display().to_string(),
                    &text,
                ));
            }
        }
        let mut outliers = 0usize;
        for (routes, requests) in by_root.values() {
            if routes.is_empty() {
                continue;
            }
            let healthy = routes
                .iter()
                .filter(|route| {
                    requests
                        .iter()
                        .any(|request| rheo_code::surface::ts_request_observes(route, request))
                })
                .count();
            println!(
                "inferred ts shape: reference get#0 -> definitions request#0 ({healthy} healthy)"
            );
            for route in routes {
                if requests
                    .iter()
                    .any(|request| rheo_code::surface::ts_request_observes(route, request))
                {
                    continue;
                }
                println!(
                    "outlier: {} {} ({})",
                    route.method,
                    route.full_path(),
                    route.cite
                );
                outliers += 1;
            }
        }
        return if outliers == 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if bindings {
        let mut files = Vec::new();
        walk(&root, &mut files);
        let mut by_dir: BTreeMap<
            PathBuf,
            Vec<(PathBuf, String, Vec<rheo_code::surface::FlagBinding>)>,
        > = BTreeMap::new();
        for file in &files {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with("_test.go") && !tests {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let found = rheo_code::surface::viper_flag_bindings(&file.display().to_string(), &text);
            if found.is_empty() {
                continue;
            }
            let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            by_dir
                .entry(dir)
                .or_default()
                .push((file.clone(), text, found));
        }
        let mut findings = 0usize;
        let mut repaired = 0usize;
        for entries in by_dir.values() {
            let owners: Vec<Option<String>> = entries
                .iter()
                .map(|(_, text, _)| file_command(text))
                .collect();
            // A binding in a file must name that file's command.
            for (index, (_, _, found)) in entries.iter().enumerate() {
                let Some(owner) = &owners[index] else {
                    continue;
                };
                for binding in found {
                    if binding.command != *owner {
                        findings += 1;
                        println!(
                            "cross-command: {} binds {}.Flags(), but its file's command is {owner}",
                            binding.cite, binding.command
                        );
                    }
                }
            }
            // One viper key must name one command's flag. A binding's command
            // is its file's command (the retarget above), not the receiver it
            // was written with.
            let mut by_key: BTreeMap<String, Vec<(usize, rheo_code::surface::FlagBinding)>> =
                BTreeMap::new();
            for (index, (_, _, found)) in entries.iter().enumerate() {
                for binding in found {
                    by_key
                        .entry(binding.key.clone())
                        .or_default()
                        .push((index, binding.clone()));
                }
            }
            for (key, mut list) in by_key {
                let commands: std::collections::BTreeSet<String> = list
                    .iter()
                    .map(|(index, binding)| {
                        owners[*index]
                            .clone()
                            .unwrap_or_else(|| binding.command.clone())
                    })
                    .collect();
                if commands.len() < 2 {
                    continue;
                }
                findings += 1;
                println!(
                    "conflict: viper key \"{key}\" is bound to {}",
                    commands.into_iter().collect::<Vec<_>>().join(", ")
                );
                list.sort_by(|left, right| left.1.cite.cmp(&right.1.cite));
                for (index, binding) in &list {
                    let owner = owners[*index].as_deref().unwrap_or(&binding.command);
                    println!("  {} {owner} -> flag \"{}\"", binding.cite, binding.flag);
                }
                if !repair {
                    continue;
                }
                let keep = list
                    .iter()
                    .enumerate()
                    .position(|(at, (index, binding))| {
                        owners[*index].as_deref() == Some(binding.command.as_str())
                            || (at == 0 && owners[*index].is_none())
                    })
                    .unwrap_or(0);
                let mut files_seen: std::collections::BTreeSet<usize> =
                    std::collections::BTreeSet::new();
                for (at, (index, binding)) in list.iter().enumerate() {
                    if at == keep || !files_seen.insert(*index) {
                        continue;
                    }
                    let (file, _, _) = &entries[*index];
                    let Ok(current) = std::fs::read_to_string(file) else {
                        continue;
                    };
                    let owner = owners[*index].clone();
                    let mut edited = current.clone();
                    if let Some(owner) = &owner
                        && binding.command != *owner {
                            edited =
                                rewrite_binding_receiver(&edited, &key, &binding.command, owner);
                        }
                    let effective = owner.as_deref().unwrap_or(&binding.command);
                    let command = effective.strip_suffix("Cmd").unwrap_or(effective);
                    let new_key = format!("{command}.{key}");
                    edited = rename_viper_key(&edited, &key, &new_key);
                    if edited != current && std::fs::write(file, &edited).is_ok() {
                        repaired += 1;
                        println!(
                            "  repaired {} -> {effective} key \"{new_key}\"",
                            binding.cite
                        );
                    }
                }
            }
        }
        if repaired > 0 {
            println!("repaired {repaired} binding(s); {findings} finding(s)");
        } else if findings == 0 {
            println!("bindings: every binding names its own command and one key one flag");
        }
        return if findings == 0 || repaired > 0 {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if infer_shape {
        let mut files = Vec::new();
        walk(&root, &mut files);
        let mut by_dir: BTreeMap<PathBuf, Vec<(PathBuf, String)>> = BTreeMap::new();
        for file in &files {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with("_test.go") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let dir = module_root(file);
            by_dir.entry(dir).or_default().push((file.clone(), text));
        }
        // A surface candidate: its byte span, name, index, calls, and sites.
        type Candidate = (
            usize,
            usize,
            String,
            usize,
            Vec<rheo_code::surface::CallSite>,
            Vec<rheo_code::surface::CallSite>,
        );
        let mut candidates: Vec<Candidate> = Vec::new();
        for sources in by_dir.values() {
            let mut sites = Vec::new();
            for (file, text) in sources {
                sites.extend(rheo_code::surface::go_call_sites(
                    &file.display().to_string(),
                    text,
                ));
            }
            let mut references: BTreeMap<(String, usize), Vec<rheo_code::surface::CallSite>> =
                BTreeMap::new();
            for site in &sites {
                let Some((position, literal)) = &site.literal else {
                    continue;
                };
                if site.address {
                    continue;
                }
                // A flag lookup lives on a flag set; `pprof.Lookup` is not one.
                if site.name == "Lookup" && !is_flag_lookup(&site.receiver) {
                    continue;
                }
                // Go's test binary registers `test.*`; it has no source
                // definition and is not an application flag.
                if literal.starts_with("test.") {
                    continue;
                }
                references
                    .entry((site.name.clone(), *position))
                    .or_default()
                    .push(site.clone());
            }
            for ((reference, position), sites_ref) in references {
                let reference_literals: std::collections::BTreeSet<String> = sites_ref
                    .iter()
                    .filter_map(|site| site.literal.as_ref().map(|(_, literal)| literal.clone()))
                    .collect();
                let mut defined = std::collections::BTreeSet::new();
                let mut definitions = Vec::new();
                for site in &sites {
                    let Some((def_position, literal)) = &site.literal else {
                        continue;
                    };
                    if !reference_literals.contains(literal) {
                        continue;
                    }
                    if site.name == reference && *def_position == position {
                        continue;
                    }
                    if sites_ref
                        .iter()
                        .any(|reference| reference.cite == site.cite)
                    {
                        continue;
                    }
                    // A call whose argument contains the reference is a binding
                    // around it, not a definition of the key.
                    if site
                        .args
                        .iter()
                        .any(|arg| arg.contains(&format!("{reference}(")))
                    {
                        continue;
                    }
                    // A definition has a role: an address-of, a flag-set
                    // receiver, or a literal default after the key. A
                    // formatting call with a shared string is not one.
                    let flag_receiver =
                        site.receiver.contains("Flags().") || site.receiver.contains("FlagSet");
                    let default_after = site
                        .args
                        .get(def_position + 1)
                        .map(|arg| {
                            let text = arg.trim();
                            text == "true"
                                || text == "false"
                                || text.chars().all(|ch| ch.is_ascii_digit())
                                || (text.starts_with('"') && text.ends_with('"') && text.len() > 1)
                        })
                        .unwrap_or(false);
                    let reference_receiver = sites_ref
                        .first()
                        .map(|reference| receiver_root(&reference.receiver).to_string())
                        .unwrap_or_default();
                    let site_receiver = receiver_root(&site.receiver);
                    let same_receiver = site_receiver == reference_receiver;
                    // `pflag.Lookup` and a `*pflag.FlagSet` receiver are the
                    // same set even when the spelling differs.
                    let flag_root =
                        |root: &str| root == "pflag" || root == "flag" || root == "flags";
                    // One package-level `pflag.Lookup` makes every literal in
                    // the family a flag lookup, whatever the local set is
                    // called.
                    let flag_family = sites_ref
                        .iter()
                        .any(|reference| flag_root(receiver_root(&reference.receiver)));
                    let compatible = same_receiver
                        || flag_receiver
                        || site.address
                        || flag_family
                        || flag_root(site_receiver);
                    let role = site.address || flag_receiver || default_after;
                    if !role || !compatible {
                        continue;
                    }
                    defined.insert(literal.clone());
                    definitions.push(site.clone());
                }
                let healthy: Vec<&rheo_code::surface::CallSite> = sites_ref
                    .iter()
                    .filter(|site| {
                        site.literal
                            .as_ref()
                            .is_some_and(|(_, literal)| defined.contains(literal))
                    })
                    .collect();
                if healthy.len() < 2 {
                    continue;
                }
                let outliers: Vec<rheo_code::surface::CallSite> = sites_ref
                    .iter()
                    .filter(|site| {
                        site.literal
                            .as_ref()
                            .is_some_and(|(_, literal)| !defined.contains(literal))
                    })
                    .cloned()
                    .collect();
                let args_len = sites_ref.first().map(|site| site.args.len()).unwrap_or(0);
                candidates.push((
                    healthy.len(),
                    args_len,
                    reference,
                    position,
                    definitions,
                    outliers,
                ));
            }
        }
        candidates.sort_by(|left, right| {
            left.1
                .cmp(&right.1)
                .then(right.0.cmp(&left.0))
                .then(left.2.cmp(&right.2))
        });
        let chosen = if let Some(shape) = &shape {
            let Some((name, position)) = shape.rsplit_once('#') else {
                eprintln!("refused: --shape wants Name#position");
                return ExitCode::from(2);
            };
            candidates
                .iter()
                .find(|candidate| candidate.2 == name && candidate.3.to_string() == position)
        } else {
            candidates.first()
        };
        let Some((healthy, _, reference, position, definitions, outliers)) = chosen else {
            eprintln!("no induced shape: no reference family with a stable definition");
            return ExitCode::from(1);
        };
        let definition_names: Vec<String> = definitions
            .iter()
            .filter_map(|site| {
                site.literal
                    .as_ref()
                    .map(|(pos, _)| format!("{}#{}", site.name, pos))
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        println!(
            "inferred shape: reference {reference}#{position} -> definitions {} ({healthy} healthy)",
            definition_names.join(", ")
        );
        for site in outliers {
            let literal = site
                .literal
                .as_ref()
                .map(|(_, literal)| literal.as_str())
                .unwrap_or("");
            println!(
                "outlier: {reference}#{position} {:?} ({})",
                literal, site.cite
            );
        }
        if declare && !outliers.is_empty() {
            let mut repaired = 0usize;
            for site in outliers {
                let Some((path, line)) = site.cite.rsplit_once(':') else {
                    continue;
                };
                let Ok(number) = line.parse::<usize>() else {
                    continue;
                };
                let path = PathBuf::from(path);
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
                if number == 0 || number > lines.len() {
                    continue;
                }
                let Some(template) = definitions
                    .iter()
                    .filter(|candidate| {
                        candidate.literal.as_ref().is_some_and(|(_, lit)| !lit.is_empty())
                    })
                    .max_by_key(|candidate| candidate.args.len())
                else {
                    continue;
                };
                let Some((literal_position, _)) = &template.literal else {
                    continue;
                };
                let literal = site
                    .literal
                    .as_ref()
                    .map(|(_, lit)| lit.clone())
                    .unwrap_or_default();
                let mut args = template.args.clone();
                let arg_count = args.len();
                for (index, arg) in args.iter_mut().enumerate() {
                    if index == *literal_position {
                        *arg = format!("{literal:?}");
                    } else if arg.trim_start().starts_with('&') {
                        *arg = format!("&{literal}");
                    } else if arg.trim_start().starts_with('"')
                        && arg.trim_matches('"').chars().count() <= 2
                    {
                        *arg = "\"\"".to_string();
                    } else if index + 1 == arg_count && arg.contains('"') {
                        *arg = "\"generated from the induced shape\"".to_string();
                    }
                }
                let default = args
                    .iter()
                    .skip(*literal_position + 1)
                    .find(|arg| {
                        let short_string =
                            arg.starts_with('"') && arg.trim_matches('"').chars().count() <= 2;
                        !short_string
                            && (arg == &"true"
                                || arg == &"false"
                                || arg.chars().all(|ch| ch.is_ascii_digit())
                                || arg.starts_with('"'))
                    })
                    .cloned()
                    .unwrap_or_else(|| "false".to_string());
                let kind = if default == "true" || default == "false" {
                    "bool"
                } else if default.chars().all(|ch| ch.is_ascii_digit()) {
                    "int"
                } else {
                    "string"
                };
                let definition = format!(
                    "\t{}{}({})",
                    template.receiver,
                    template.name,
                    args.join(", ")
                );
                lines.insert(number - 1, definition);
                if template.address
                    && let Some(init) = lines
                        .iter()
                        .position(|line| line.trim_start().starts_with("func init()"))
                {
                    lines.insert(init, format!("var {literal} {kind}"));
                }
                let mut out = lines.join("\n");
                if text.ends_with('\n') {
                    out.push('\n');
                }
                if std::fs::write(&path, out).is_ok() {
                    repaired += 1;
                }
            }
            eprintln!("{repaired} declaration(s) synthesized from the induced shape");
            return ExitCode::SUCCESS;
        }
        if fix && !outliers.is_empty() {
            let mut repaired = 0usize;
            for site in outliers {
                let Some((path, line)) = site.cite.rsplit_once(':') else {
                    continue;
                };
                let Ok(number) = line.parse::<usize>() else {
                    continue;
                };
                let path = PathBuf::from(path);
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
                if number == 0 || number > lines.len() {
                    continue;
                }
                lines.remove(number - 1);
                let mut out = lines.join("\n");
                if text.ends_with('\n') {
                    out.push('\n');
                }
                if std::fs::write(&path, out).is_ok() {
                    repaired += 1;
                }
            }
            eprintln!("{repaired} outlier line(s) removed");
            return ExitCode::SUCCESS;
        }
        return if outliers.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if infer {
        let mut files = Vec::new();
        walk(&root, &mut files);
        let mut by_dir: BTreeMap<PathBuf, Vec<(PathBuf, String)>> = BTreeMap::new();
        for file in &files {
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            by_dir.entry(dir).or_default().push((file.clone(), text));
        }
        let term = |key: &str, target: &str| {
            rheo_reason::core_ir::CoreIR::seq(vec![
                rheo_reason::core_ir::CoreIR::app(
                    "bind",
                    vec![
                        rheo_reason::core_ir::CoreIR::lit(key),
                        rheo_reason::core_ir::CoreIR::lit(target),
                    ],
                ),
                rheo_reason::core_ir::CoreIR::app(
                    "declared",
                    vec![rheo_reason::core_ir::CoreIR::lit(target)],
                ),
            ])
        };
        let mut outliers: Vec<rheo_code::surface::KeyBinding> = Vec::new();
        for sources in by_dir.values() {
            let mut bindings = Vec::new();
            let mut declared = std::collections::BTreeSet::new();
            for (file, text) in sources {
                bindings.extend(rheo_code::surface::go_bindings(
                    &file.display().to_string(),
                    text,
                ));
                declared.extend(rheo_code::surface::go_flag_names(text));
            }
            let healthy: Vec<_> = bindings
                .iter()
                .filter(|binding| declared.contains(&binding.target))
                .collect();
            let bad: Vec<_> = bindings
                .iter()
                .filter(|binding| !declared.contains(&binding.target))
                .collect();
            if healthy.len() >= 2 {
                let mut schema = term(&healthy[0].key, &healthy[0].target);
                let mut failed = false;
                for binding in &healthy[1..] {
                    let next = term(&binding.key, &binding.target);
                    match rheo_reason::anti_unify::generalize(&schema, &next) {
                        Some(generalization) => schema = generalization.term,
                        None => {
                            failed = true;
                            break;
                        }
                    }
                }
                if !failed {
                    println!("inferred schema: {}", render_core(&schema));
                }
            }
            for binding in bad {
                println!(
                    "outlier: bind({:?}, {:?}) missing declared({:?})",
                    binding.key, binding.target, binding.target
                );
                outliers.push(binding.clone());
            }
        }
        if declare && !outliers.is_empty() {
            if fix {
                eprintln!("refused: --fix and --declare are different repairs");
                return ExitCode::from(2);
            }
            let mut repaired = 0usize;
            for finding in &outliers {
                let Some((path, line)) = finding.cite.rsplit_once(':') else {
                    continue;
                };
                let Ok(number) = line.parse::<usize>() else {
                    continue;
                };
                let path = PathBuf::from(path);
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
                if number == 0 || number > lines.len() {
                    continue;
                }
                let flag = format!(
                    "\trootCmd.Flags().BoolVarP(&{}, \"{}\", \"\", false, \"generated declaration for {}\")",
                    finding.target, finding.target, finding.key
                );
                lines.insert(number - 1, flag);
                if let Some(init) = lines
                    .iter()
                    .position(|line| line.trim_start().starts_with("func init()"))
                {
                    lines.insert(init, format!("var {} bool", finding.target));
                }
                let mut out = lines.join("\n");
                if text.ends_with('\n') {
                    out.push('\n');
                }
                if std::fs::write(&path, out).is_ok() {
                    repaired += 1;
                }
            }
            eprintln!("{repaired} declaration(s) synthesized");
            return ExitCode::SUCCESS;
        }
        if fix && !outliers.is_empty() {
            let mut repaired = 0usize;
            for finding in &outliers {
                let Some((path, line)) = finding.cite.rsplit_once(':') else {
                    continue;
                };
                let Ok(number) = line.parse::<usize>() else {
                    continue;
                };
                let path = PathBuf::from(path);
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let mut lines: Vec<&str> = text.lines().collect();
                if number == 0 || number > lines.len() {
                    continue;
                }
                if !lines[number - 1].contains("BindPFlag(") {
                    continue;
                }
                lines.remove(number - 1);
                let mut out = lines.join("\n");
                if text.ends_with('\n') {
                    out.push('\n');
                }
                if std::fs::write(&path, out).is_ok() {
                    repaired += 1;
                }
            }
            eprintln!("{repaired} outlier binding(s) removed");
            return ExitCode::SUCCESS;
        }
        return if outliers.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if perfect {
        if root.join("package.json").is_file() {
            let source = if root.join("src").is_dir() {
                root.join("src")
            } else {
                root.clone()
            };
            let Ok(executable) = std::env::current_exe() else {
                eprintln!("refused: cannot resolve the current executable");
                return ExitCode::from(1);
            };
            eprintln!("perfect: --ts-routes --repair");
            let status = std::process::Command::new(&executable)
                .args(["--ts-routes", "--repair"])
                .arg(&source)
                .status();
            if !status.is_ok_and(|status| status.success()) {
                eprintln!("perfect: ts route repair refused");
                return ExitCode::from(2);
            }
            eprintln!("perfect: npm test");
            let tests = std::process::Command::new("npm")
                .args(["test"])
                .current_dir(&root)
                .status();
            match tests {
                Ok(status) if status.success() => {
                    eprintln!("perfect: ts routes witnessed; npm test green");
                    return ExitCode::SUCCESS;
                }
                Ok(status) => {
                    eprintln!("perfect: npm test red ({status}); refusing");
                    return ExitCode::from(2);
                }
                Err(error) => {
                    eprintln!("perfect: cannot run npm test: {error}");
                    return ExitCode::from(2);
                }
            }
        }
        if root.join("Cargo.toml").is_file()
            && root.join("src/lib.rs").is_file()
            && !root.join("src/main.rs").is_file()
        {
            let Ok(executable) = std::env::current_exe() else {
                eprintln!("refused: cannot resolve the current executable");
                return ExitCode::from(1);
            };
            eprintln!("perfect: --rust-contracts --repair");
            let status = std::process::Command::new(&executable)
                .args(["--rust-contracts", "--repair"])
                .arg(root.join("src"))
                .status();
            if !status.is_ok_and(|status| status.success()) {
                eprintln!("perfect: rust contract repair refused");
                return ExitCode::from(2);
            }
            eprintln!("perfect: cargo test");
            let tests = std::process::Command::new("cargo")
                .args(["test", "--quiet"])
                .current_dir(&root)
                .status();
            match tests {
                Ok(status) if status.success() => {
                    eprintln!("perfect: rust contracts clean; cargo test green");
                    return ExitCode::SUCCESS;
                }
                Ok(status) => {
                    eprintln!("perfect: cargo test red ({status}); refusing");
                    return ExitCode::from(2);
                }
                Err(error) => {
                    eprintln!("perfect: cannot run cargo test: {error}");
                    return ExitCode::from(2);
                }
            }
        }
        if root.join("Cargo.toml").is_file() {
            let source = if root.join("src/main.rs").is_file() {
                root.join("src/main.rs")
            } else {
                root.join("main.rs")
            };
            if !source.is_file() {
                eprintln!("perfect: no src/main.rs or main.rs in {}", root.display());
                return ExitCode::from(2);
            }
            let Ok(executable) = std::env::current_exe() else {
                eprintln!("refused: cannot resolve the current executable");
                return ExitCode::from(1);
            };
            eprintln!("perfect: --rust-cli --repair");
            let status = std::process::Command::new(&executable)
                .args(["--rust-cli", "--repair"])
                .arg(&source)
                .status();
            if !status.is_ok_and(|status| status.success()) {
                eprintln!("perfect: rust surface repair refused");
                return ExitCode::from(2);
            }
            let has_surface = root.join("tests/surface.rs").is_file();
            let scope: &[&str] = if has_surface {
                &["test", "--test", "surface", "--quiet"]
            } else {
                &["test", "--quiet"]
            };
            eprintln!("perfect: cargo {}", scope.join(" "));
            let tests = std::process::Command::new("cargo")
                .args(scope)
                .current_dir(&root)
                .status();
            match tests {
                Ok(status) if status.success() => {
                    eprintln!("perfect: rust surface clean; cargo test green");
                    return ExitCode::SUCCESS;
                }
                Ok(status) => {
                    eprintln!("perfect: cargo test red ({status}); refusing");
                    return ExitCode::from(2);
                }
                Err(error) => {
                    eprintln!("perfect: cannot run cargo test: {error}");
                    return ExitCode::from(2);
                }
            }
        }
        let Ok(executable) = std::env::current_exe() else {
            eprintln!("refused: cannot resolve the current executable");
            return ExitCode::from(1);
        };
        let target = root.display().to_string();
        let steps: [&[&str]; 5] = [
            &["--fix"],
            &["--organs", "--repair"],
            &["--routes", "--repair"],
            &["--coherence", "--repair"],
            &["--optimize", "--write"],
        ];
        for step in steps {
            eprintln!("perfect: {}", step.join(" "));
            let status = std::process::Command::new(&executable)
                .args(step)
                .arg(&target)
                .status();
            match status {
                Ok(status) if status.success() => {}
                Ok(status) => {
                    eprintln!("perfect: {} exited {status}; refusing", step.join(" "));
                    return ExitCode::from(2);
                }
                Err(error) => {
                    eprintln!("perfect: cannot run {}: {error}", step.join(" "));
                    return ExitCode::from(2);
                }
            }
        }
        eprintln!("perfect: go test ./...");
        let tests = std::process::Command::new("go")
            .args(["test", "./..."])
            .current_dir(&root)
            .status();
        match tests {
            Ok(status) if status.success() => {
                eprintln!("perfect: all laws applied; go test green");
                return ExitCode::SUCCESS;
            }
            Ok(status) => {
                eprintln!("perfect: go test red ({status}); refusing");
                return ExitCode::from(2);
            }
            Err(error) => {
                eprintln!("perfect: cannot run go test: {error}");
                return ExitCode::from(2);
            }
        }
    }

    let mut all_files = Vec::new();
    walk(&root, &mut all_files);
    all_files.sort();
    let mut files = all_files.clone();
    if !tests {
        // A test may bind a deliberately undefined flag to exercise the
        // library's error path. That is a fixture, not a production promise.
        files.retain(|file| {
            !file
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("_test.go"))
        });
    }
    files.sort();

    if coherence {
        let mut by_dir: BTreeMap<
            PathBuf,
            (
                Vec<rheo_code::surface::ConfigDefault>,
                Vec<rheo_code::surface::ConfigDefault>,
            ),
        > = BTreeMap::new();
        for file in &all_files {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with("_test.go") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            let path = file.display().to_string();
            let entry = by_dir.entry(dir).or_default();
            entry
                .0
                .extend(rheo_code::surface::go_config_document(&path, &text));
            entry
                .1
                .extend(rheo_code::surface::go_config_runtime(&path, &text));
        }
        let mut findings = Vec::new();
        for (document, runtime) in by_dir.values() {
            findings.extend(rheo_code::surface::config_disagreements(document, runtime));
        }
        findings.sort_by(|a, b| a.document_cite.cmp(&b.document_cite));
        if repair && !findings.is_empty() {
            let doc_path = findings[0]
                .document_cite
                .rsplit_once(':')
                .map(|(path, _)| path)
                .unwrap_or("config_cmd.go");
            let run_path = findings[0]
                .runtime_cite
                .rsplit_once(':')
                .map(|(path, _)| path)
                .unwrap_or("main.go");
            let dir = Path::new(doc_path).parent().unwrap_or(Path::new("."));
            let doc_name = Path::new(doc_path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("config_cmd.go");
            let run_name = Path::new(run_path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("main.go");
            let witness = include_str!("config_witness.go.txt")
                .replace("__DOC__", doc_name)
                .replace("__RUN__", run_name);
            let witness_path = dir.join("config_defaults_witness_test.go");
            if std::fs::write(&witness_path, witness).is_err() {
                eprintln!("refused: cannot write {}", witness_path.display());
                return ExitCode::from(1);
            }
            let red = std::process::Command::new("go")
                .args(["test", "-run", "TestConfigDefaultsAgree", "./..."])
                .current_dir(dir)
                .status();
            match red {
                Ok(status) if status.success() => {
                    eprintln!(
                        "refused: the generated witness is already green; no drift to repair"
                    );
                }
                Ok(_) => eprintln!("red before repair: the default document and runtime disagree"),
                Err(error) => {
                    eprintln!("refused: cannot run go test: {error}");
                    return ExitCode::from(1);
                }
            }
            let runtime_path = Path::new(run_path);
            let Ok(mut source) = std::fs::read_to_string(runtime_path) else {
                eprintln!("refused: cannot read {}", runtime_path.display());
                return ExitCode::from(1);
            };
            for finding in &findings {
                let old = format!("SetDefault(\"{}\", {})", finding.key, finding.runtime);
                let new = format!("SetDefault(\"{}\", {})", finding.key, finding.document);
                if source.contains(&old) {
                    source = source.replace(&old, &new);
                    eprintln!(
                        "repaired {}: runtime {} -> {}",
                        finding.key, finding.runtime, finding.document
                    );
                } else {
                    eprintln!("refused {}: no literal SetDefault to rewrite", finding.key);
                }
            }
            if std::fs::write(runtime_path, source).is_err() {
                eprintln!("refused: cannot write {}", runtime_path.display());
                return ExitCode::from(1);
            }
            let green = std::process::Command::new("go")
                .args(["test", "-run", "TestConfigDefaultsAgree", "./..."])
                .current_dir(dir)
                .status();
            match green {
                Ok(status) if status.success() => {
                    eprintln!("green after repair: the document and runtime agree");
                }
                Ok(_) => {
                    eprintln!("refused: the witness is still red after the repair");
                    return ExitCode::from(1);
                }
                Err(error) => {
                    eprintln!("refused: cannot run go test: {error}");
                    return ExitCode::from(1);
                }
            }
            return ExitCode::SUCCESS;
        }
        if json {
            let rows: Vec<serde_json::Value> = findings
                .iter()
                .map(|f| {
                    serde_json::json!({
                        "law": "config-disagreement",
                        "key": f.key,
                        "document": f.document,
                        "runtime": f.runtime,
                        "document_cite": f.document_cite,
                        "runtime_cite": f.runtime_cite,
                    })
                })
                .collect();
            println!("{}", serde_json::json!({ "findings": rows }));
        } else {
            for f in &findings {
                println!(
                    "config-disagreement: `{}` is `{}` in the document ({}) but `{}` at runtime ({})",
                    f.key, f.document, f.document_cite, f.runtime, f.runtime_cite
                );
            }
        }
        return if findings.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if optimize {
        let mut by_dir: BTreeMap<PathBuf, Vec<(PathBuf, String)>> = BTreeMap::new();
        for file in &all_files {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with("_test.go") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            by_dir.entry(dir).or_default().push((file.clone(), text));
        }
        let mut removed = 0usize;
        let mut before = 0usize;
        let mut after = 0usize;
        for (_, mut sources) in by_dir {
            before += sources
                .iter()
                .map(|(_, text)| text.lines().count())
                .sum::<usize>();
            loop {
                let next = sources
                    .iter()
                    .enumerate()
                    .find_map(|(index, (file, text))| {
                        rheo_code::surface::go_forwarders(&file.display().to_string(), text)
                            .into_iter()
                            .next()
                            .map(|forwarder| (index, forwarder))
                    });
                let Some((index, forwarder)) = next else {
                    break;
                };
                if !json {
                    println!(
                        "forwarder: {} -> {} ({})",
                        forwarder.name, forwarder.callee, forwarder.cite
                    );
                }
                {
                    let (_, text) = &mut sources[index];
                    let mut lines: Vec<&str> = text.lines().collect();
                    let Some(line) = forwarder.cite.rsplit(':').next() else {
                        break;
                    };
                    let Ok(number) = line.parse::<usize>() else {
                        break;
                    };
                    if number == 0 || number > lines.len() {
                        break;
                    }
                    let mut remove = number - 1;
                    if remove > 0 && lines[remove - 1].trim_start().starts_with("//") {
                        remove -= 1;
                    }
                    lines.remove(remove);
                    // Collapse the separator the removed definition leaves.
                    if remove < lines.len() && lines[remove].trim().is_empty() {
                        lines.remove(remove);
                    } else if remove > 0 && lines[remove - 1].trim().is_empty() {
                        lines.remove(remove - 1);
                    }
                    let mut rewritten = lines.join("\n");
                    if text.ends_with('\n') {
                        rewritten.push('\n');
                    }
                    *text = rewritten;
                }
                for (_, source) in sources.iter_mut() {
                    *source = replace_call(source, &forwarder.name, &forwarder.callee);
                }
                removed += 1;
            }
            after += sources
                .iter()
                .map(|(_, text)| text.lines().count())
                .sum::<usize>();
            if write {
                for (file, text) in sources {
                    let _ = std::fs::write(file, text);
                }
            }
        }
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "law": "forwarder",
                    "removed": removed,
                    "lines_before": before,
                    "lines_after": after,
                    "written": write,
                })
            );
        } else {
            println!(
                "{} forwarder(s) · lines {before} -> {after}{}",
                removed,
                if write { " · written" } else { " · preview" }
            );
        }
        return ExitCode::SUCCESS;
    }

    if let Some(name) = &cut_function {
        match cut_ts_function(&root, name, write, cut_suite.as_deref()) {
            Ok(message) => print!("{message}"),
            Err(error) => {
                eprintln!("refused: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    if let Some(relative) = &rust_cut_dead {
        if !write {
            match cut_rust_dead(&root, relative, false, cut_suite.as_deref(), &cargo_args) {
                Ok(message) => print!("{message}"),
                Err(error) => {
                    eprintln!("refused: {error}");
                    return ExitCode::from(1);
                }
            }
            return ExitCode::SUCCESS;
        }
        match cut_rust_dead(&root, relative, true, cut_suite.as_deref(), &cargo_args) {
            Ok(message) => print!("{message}"),
            Err(error) => {
                eprintln!("refused: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    if let Some(relative) = &cut_dead {
        match cut_dead_file(&root, relative, write, cut_suite.as_deref()) {
            Ok(message) => print!("{message}"),
            Err(error) => {
                eprintln!("refused: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    if let Some(name) = &cut_duplicate {
        match cut_ts_duplicate(&root, name, write, cut_suite.as_deref()) {
            Ok(message) => print!("{message}"),
            Err(error) => {
                eprintln!("refused: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    if let Some(clause) = &ts_prose {
        let spec = match prose_spec(&root, clause) {
            Ok(spec) => spec,
            Err(error) => {
                eprintln!("refused: {error}");
                return ExitCode::from(1);
            }
        };
        let spec_path =
            std::env::temp_dir().join(format!("rheo-prose-{}.json", std::process::id()));
        if std::fs::write(&spec_path, spec.to_string()).is_err() {
            return ExitCode::from(1);
        }
        let result = build_ts_witness(&root, &spec_path);
        let _ = std::fs::remove_file(&spec_path);
        match result {
            Ok(message) => println!("{message}"),
            Err(error) => {
                eprintln!("refused: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    if let Some(spec) = &witness_spec {
        let spec_path = if Path::new(spec).is_absolute() {
            PathBuf::from(spec)
        } else {
            root.join(spec)
        };
        match build_ts_witness(&root, &spec_path) {
            Ok(message) => println!("{message}"),
            Err(error) => {
                eprintln!("refused: {error}");
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    if ts_routes {
        let mut by_dir: BTreeMap<PathBuf, (Vec<rheo_code::surface::TsRoute>, Vec<String>)> =
            BTreeMap::new();
        let mut services: BTreeMap<PathBuf, (PathBuf, rheo_code::surface::TsService)> =
            BTreeMap::new();
        let mut sources: Vec<(String, String)> = Vec::new();
        let mut files = Vec::new();
        walk_ts(&root, &mut files);
        for file in &files {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.ends_with(".ts")
                || name.ends_with(".tsx")
                || name.ends_with(".js")
                || name.ends_with(".mjs")
                || name.ends_with(".cjs"))
            {
                continue;
            }
            if name.contains(".test.") || name.contains(".spec.") {
                // The generated witness file is a projection: a repair
                // regenerates it, so it must not witness its own routes.
                if repair && name == "route_witness.test.ts" {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(file) {
                    let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
                    by_dir.entry(dir).or_default().1.push(text);
                }
                continue;
            }
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            if let Some(service) = rheo_code::surface::ts_service(&text)
                && service.port_env.is_some() {
                    services.insert(dir.clone(), (file.clone(), service));
                }
            sources.push((file.display().to_string(), text));
        }
        // The route surface is one mount graph across files: a router mounted
        // by an imported parent carries the full prefix.
        for route in rheo_code::surface::ts_project_routes(&sources) {
            let path = route
                .cite
                .rsplit_once(':')
                .map(|(path, _)| path)
                .unwrap_or("");
            let dir = Path::new(path)
                .parent()
                .unwrap_or(Path::new("."))
                .to_path_buf();
            by_dir.entry(dir).or_default().0.push(route);
        }
        let mut gaps = Vec::new();
        for (routes, tests) in by_dir.values() {
            gaps.extend(rheo_code::surface::unwitnessed_ts_routes(routes, tests));
        }
        gaps.sort_by(|a, b| a.cite.cmp(&b.cite));
        let mut service_dirs: std::collections::BTreeSet<PathBuf> =
            std::collections::BTreeSet::new();
        let mut service_paths: BTreeMap<PathBuf, std::collections::BTreeSet<String>> =
            BTreeMap::new();
        for (dir, (entry, service)) in &services {
            let routes = by_dir
                .get(dir)
                .map(|(routes, _)| routes.as_slice())
                .unwrap_or(&[]);
            if repair {
                if let Some((target, paths)) = write_service_witness(dir, entry, service, routes) {
                    eprintln!("repaired service witness in {target}");
                    service_dirs.insert(dir.clone());
                    service_paths.entry(dir.clone()).or_default().extend(paths);
                }
            } else if let Ok(text) = std::fs::read_to_string(dir.join("route_witness.test.mjs")) {
                let mut paths = Vec::new();
                for line in text.lines() {
                    if let Some(rest) = line.trim().strip_prefix("test('GET ")
                        && let Some((path, _)) = rest.split_once('\'') {
                            paths.push(path.to_string());
                        }
                }
                if !paths.is_empty() {
                    service_dirs.insert(dir.clone());
                    service_paths.entry(dir.clone()).or_default().extend(paths);
                }
            }
        }
        gaps.retain(|gap| {
            let path = Path::new(gap.cite.rsplit_once(':').map(|(p, _)| p).unwrap_or(""));
            let full = gap.full_path();
            !path.parent().is_some_and(|parent| {
                service_paths
                    .get(parent)
                    .is_some_and(|paths| paths.contains(&full))
            })
        });
        for gap in &gaps {
            let full = gap.full_path();
            let tag = if let Some(effect) = &gap.refuse {
                if effect == "filesystem" && !gap.fs_paths.is_empty() {
                    " [filesystem witness]".to_string()
                } else {
                    format!(" [{effect} refused]")
                }
            } else {
                match (gap.fetch, gap.clock) {
                    (true, true) => " [fetch+clock]".to_string(),
                    (true, false) => " [fetch]".to_string(),
                    (false, true) => " [clock]".to_string(),
                    (false, false) => String::new(),
                }
            };
            println!(
                "{}: unwitnessed-ts-route: {} {} -> {}{tag}",
                gap.cite, gap.method, full, gap.app
            );
        }
        if repair && !gaps.is_empty() {
            let mut refused = 0usize;
            let mut written = 0usize;
            for (dir, (_, _)) in &by_dir {
                if service_dirs.contains(dir) {
                    continue;
                }
                let in_dir: Vec<_> = gaps
                    .iter()
                    .filter(|gap| {
                        Path::new(gap.cite.rsplit_once(':').map(|(p, _)| p).unwrap_or("")).parent()
                            == Some(dir.as_path())
                    })
                    .collect();
                if in_dir.is_empty() {
                    continue;
                }
                let stem = &in_dir[0].stem;
                let app = &in_dir[0].app;
                let needs_vi = in_dir.iter().any(|gap| gap.clock);
                let needs_fs = in_dir.iter().any(|gap| {
                    gap.refuse.as_deref() == Some("filesystem") && !gap.fs_paths.is_empty()
                });
                let mut body =
                    String::from("// Generated by rheo-lint. Re-run `--ts-routes --repair`.\n");
                if needs_vi {
                    body.push_str("import { expect, test, vi } from 'vitest'\n");
                } else {
                    body.push_str("import { expect, test } from 'vitest'\n");
                }
                if needs_fs {
                    body.push_str("import { mkdtempSync, writeFileSync } from 'node:fs'\n");
                    body.push_str("import { tmpdir } from 'node:os'\n");
                    body.push_str("import { join } from 'node:path'\n");
                }
                body.push_str(&format!("import app from './{stem}'\n\n"));
                for gap in &in_dir {
                    let full = gap.full_path();
                    if let Some(effect) = &gap.refuse
                        && !(effect == "filesystem" && !gap.fs_paths.is_empty()) {
                            eprintln!(
                                "refused: route {} {} has {effect} effect; no generic stub",
                                gap.method, full
                            );
                            refused += 1;
                            continue;
                        }
                    let request = full
                        .replace(":id", "1")
                        .replace(":slug", "1")
                        .replace('*', "x");
                    let assert = if gap.expectation == "2xx" || gap.expectation == "stub" {
                        "  expect(res.status).toBeGreaterThanOrEqual(200)\n  expect(res.status).toBeLessThan(400)\n".to_string()
                    } else {
                        format!("  expect(res.status).toBe({})\n", gap.expectation)
                    };
                    let method_arg = if gap.method == "GET" || gap.method == "ANY" {
                        String::new()
                    } else {
                        format!(", {{ method: '{}' }}", gap.method)
                    };
                    let call = format!(
                        "const res = await {app}.request('http://localhost{request}'{method_arg})"
                    );
                    if gap.fetch || gap.clock || !gap.fs_paths.is_empty() {
                        let mut setup = String::new();
                        let mut cleanup = String::new();
                        if !gap.fs_paths.is_empty() {
                            setup.push_str("\n  const old = process.cwd()\n  const dir = mkdtempSync(join(tmpdir(), 'rheo-witness-'))\n  process.chdir(dir)\n");
                            for path in &gap.fs_paths {
                                setup
                                    .push_str(&format!("  writeFileSync({path:?}, \"fixture\")\n"));
                            }
                            cleanup.push_str("    process.chdir(old)\n");
                        }
                        if gap.clock {
                            setup.push_str(
                                "\n  vi.useFakeTimers()\n  vi.setSystemTime(new Date(0))\n",
                            );
                            cleanup.push_str("    vi.useRealTimers()\n");
                        }
                        if gap.fetch {
                            setup.push_str("\n  const originalFetch = globalThis.fetch\n  globalThis.fetch = async () => new Response('stub', { status: 200 })\n");
                            cleanup.push_str("    globalThis.fetch = originalFetch\n");
                        }
                        body.push_str(&format!(
                            "test('{} {}', async () => {{{setup}  try {{\n    {call}\n{assert}  }} finally {{\n{cleanup}  }}\n}})\n\n",
                            gap.method, full
                        ));
                    } else {
                        body.push_str(&format!(
                            "test('{} {}', async () => {{\n  {call}\n{assert}}})\n\n",
                            gap.method, full
                        ));
                    }
                    written += 1;
                }
                let target = dir.join("route_witness.test.ts");
                if std::fs::write(&target, body).is_ok() {
                    eprintln!(
                        "repaired {written} ts route witness(es) in {}",
                        target.display()
                    );
                }
            }
            if refused > 0 {
                return ExitCode::from(1);
            }
            return ExitCode::SUCCESS;
        }
        return if gaps.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if routes {
        let mut by_dir: BTreeMap<PathBuf, (Vec<rheo_code::surface::GoRoute>, Vec<String>)> =
            BTreeMap::new();
        for file in &all_files {
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            let entry = by_dir.entry(dir).or_default();
            if name.ends_with("_test.go") {
                entry.1.push(text);
            } else {
                entry.0.extend(rheo_code::surface::go_routes(
                    &file.display().to_string(),
                    &text,
                ));
            }
        }
        let mut gaps = Vec::new();
        for (routes_in_dir, tests) in by_dir.values() {
            gaps.extend(rheo_code::surface::unwitnessed_routes(routes_in_dir, tests));
        }
        gaps.sort_by(|a, b| a.cite.cmp(&b.cite));
        if !json {
            for gap in &gaps {
                println!(
                    "{}: unwitnessed-route: {} {} -> {}",
                    gap.cite, gap.method, gap.path, gap.handler
                );
            }
        } else {
            let rows: Vec<serde_json::Value> = gaps
                .iter()
                .map(|g| {
                    serde_json::json!({
                        "cite": g.cite,
                        "law": "unwitnessed-route",
                        "method": g.method,
                        "path": g.path,
                        "handler": g.handler,
                    })
                })
                .collect();
            println!("{}", serde_json::json!({ "findings": rows }));
        }
        if repair && !gaps.is_empty() {
            let mut written = 0usize;
            for (dir, (_, _)) in &by_dir {
                let in_dir: Vec<_> = gaps
                    .iter()
                    .filter(|gap| {
                        Path::new(gap.cite.rsplit_once(':').map(|(p, _)| p).unwrap_or("")).parent()
                            == Some(dir.as_path())
                    })
                    .collect();
                if in_dir.is_empty() {
                    continue;
                }
                let mut body = String::from(
                    "package main\n\nimport (\n\t\"net/http/httptest\"\n\t\"testing\"\n)\n\n",
                );
                for (index, gap) in in_dir.iter().enumerate() {
                    let method = if gap.method == "ANY" {
                        "GET"
                    } else {
                        &gap.method
                    };
                    let full = format!("{}{}", gap.prefix, gap.path).replace("//", "/");
                    let request_path = full
                        .replace("{id}", "1")
                        .replace("{slug}", "1")
                        .replace(":id", "1");
                    let test = format!("TestRoute{}Witness", index + 1);
                    body.push_str(&format!(
                        "// route {} {}\nfunc {}(t *testing.T) {{\n\treq := httptest.NewRequest(\"{}\", \"{}\", nil)\n\trec := httptest.NewRecorder()\n",
                        gap.method, full, test, method, request_path
                    ));
                    if gap.router_method.as_deref() == Some("Routes") {
                        if let (Some(receiver), Some(ty)) = (&gap.receiver, &gap.receiver_type) {
                            body.push_str(&format!(
                                "\t{} := {}{{}}\n\t{}.Routes().ServeHTTP(rec, req)\n",
                                receiver, ty, receiver
                            ));
                        } else {
                            eprintln!("refused route {} {}: no receiver type", gap.method, full);
                            continue;
                        }
                    } else {
                        match (&gap.receiver, &gap.receiver_type) {
                            (Some(receiver), Some(ty)) => {
                                body.push_str(&format!(
                                    "\t{} := {}{{}}\n\t{}.{}(rec, req)\n",
                                    receiver,
                                    ty,
                                    receiver,
                                    gap.handler.rsplit('.').next().unwrap_or(&gap.handler)
                                ));
                            }
                            _ if !gap.handler.contains('.') => {
                                body.push_str(&format!("\t{}(rec, req)\n", gap.handler));
                            }
                            _ => {
                                eprintln!("refused route {}: no receiver type", gap.handler);
                                continue;
                            }
                        }
                    }
                    body.push_str(&format!(
                        "\tif rec.Code >= 500 {{\n\t\tt.Fatalf(\"route {} {}: %d\", rec.Code)\n\t}}\n}}\n\n",
                        gap.method, full
                    ));
                }
                let target = dir.join("route_witness_test.go");
                if std::fs::write(&target, body).is_ok() {
                    written += 1;
                    eprintln!(
                        "repaired {} route witness(es) in {}",
                        in_dir.len(),
                        target.display()
                    );
                }
            }
            eprintln!("{written} route witness file(s) written");
            return ExitCode::SUCCESS;
        }
        return if gaps.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    if organs {
        let mut commands: BTreeMap<PathBuf, Vec<rheo_code::surface::GoCommand>> = BTreeMap::new();
        let mut tests_by_dir: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
        let mut local: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
        let function =
            regex::Regex::new(r"(?m)^func\s+(?:\([^)]*\)\s*)?([A-Za-z_][A-Za-z0-9_]*)\s*\(")
                .expect("go function regex");
        for file in &all_files {
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with("_test.go") {
                tests_by_dir.entry(dir).or_default().push(text);
            } else {
                for capture in function.captures_iter(&text) {
                    local
                        .entry(capture[1].to_string())
                        .or_insert_with(|| (file.clone(), text.clone()));
                }
                commands
                    .entry(dir)
                    .or_default()
                    .extend(rheo_code::surface::go_commands(
                        &file.display().to_string(),
                        &text,
                    ));
            }
        }
        // Only a local effect is a witness key; a standard-library call a test
        // happens to name (`Sprintf`, `Println`) is not the organ's effect.
        for organs_in_dir in commands.values_mut() {
            for command in organs_in_dir.iter_mut() {
                command.effects.retain(|effect| local.contains_key(effect));
            }
        }
        let mut gaps = Vec::new();
        let empty: Vec<String> = Vec::new();
        for (dir, organs_in_dir) in &commands {
            let witnesses = tests_by_dir.get(dir).unwrap_or(&empty);
            gaps.extend(rheo_code::surface::unwitnessed_commands(
                organs_in_dir,
                witnesses,
            ));
        }
        gaps.sort_by(|a, b| a.cite.cmp(&b.cite));
        if repair && !gaps.is_empty() {
            let create =
                regex::Regex::new(r"os\.(?:Create|OpenFile)\(\s*([A-Za-z_][A-Za-z0-9_.]*)")
                    .expect("file create regex");
            let write = regex::Regex::new(r"WriteString\(\s*([A-Za-z_][A-Za-z0-9_.]*)")
                .expect("write regex");
            let mut written = 0usize;
            for gap in &gaps {
                let effect = gap.effects.iter().find_map(|effect| {
                    local.get(effect).and_then(|(file, text)| {
                        rheo_code::surface::go_function_body(text, effect)
                            .map(|body| (effect.clone(), file.clone(), body))
                    })
                });
                let Some((effect, file, body)) = effect else {
                    eprintln!("refused {}: no local effect", gap.var);
                    continue;
                };
                let (Some(path), Some(content)) = (create.captures(&body), write.captures(&body))
                else {
                    eprintln!("refused {}: no file-create effect", gap.var);
                    continue;
                };
                let path = path[1].to_string();
                let content = content[1].to_string();
                // A config file's extension is part of its contract; the
                // effect body states it. Use it in the witness path.
                let name = if body.contains("\".yml\"") || body.contains("\".yaml\"") {
                    "witness.yml"
                } else {
                    "witness"
                };
                let base = gap.var.trim_end_matches("Cmd");
                let mut chars = base.chars();
                let test = match chars.next() {
                    Some(first) => format!("Test{}{}Witness", first.to_uppercase(), chars.as_str()),
                    None => "TestWitness".to_string(),
                };
                let target = file
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join(format!("witness_{}_test.go", gap.var));
                let source = format!(
                    "package main\n\nimport (\n\t\"os\"\n\t\"path/filepath\"\n\t\"testing\"\n)\n\n// Generated witness: the command's effect creates the file with its default content.\nfunc {test}(t *testing.T) {{\n\told := {path}\n\t{path} = filepath.Join(t.TempDir(), \"{name}\")\n\tdefer func() {{ {path} = old }}()\n\tif err := {effect}(); err != nil {{\n\t\tt.Fatal(err)\n\t}}\n\tdata, err := os.ReadFile({path})\n\tif err != nil {{\n\t\tt.Fatal(err)\n\t}}\n\tif string(data) != {content} {{\n\t\tt.Fatalf(\"witness: %q\", string(data))\n\t}}\n}}\n"
                );
                if std::fs::write(&target, source).is_ok() {
                    written += 1;
                    eprintln!("repaired {}: {test} in {}", gap.var, target.display());
                }
            }
            eprintln!("{written} witness(es) written");
            return ExitCode::SUCCESS;
        }
        if json {
            let rows: Vec<serde_json::Value> = gaps
                .iter()
                .map(|g| {
                    serde_json::json!({
                        "cite": g.cite,
                        "law": "unwitnessed-command",
                        "command": g.var,
                        "use": g.use_name,
                    })
                })
                .collect();
            println!("{}", serde_json::json!({ "findings": rows }));
        } else {
            for gap in &gaps {
                println!(
                    "{}: unwitnessed-command: {} (\"{}\") has no test",
                    gap.cite, gap.var, gap.use_name
                );
            }
        }
        return if gaps.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }

    // Declarations are package-scoped: a flag defined in one file answers a
    // binding in another file of the same directory.
    let mut sources: BTreeMap<PathBuf, String> = BTreeMap::new();
    for file in &files {
        if let Ok(text) = std::fs::read_to_string(file) {
            sources.insert(file.clone(), text);
        }
    }
    let mut declared: BTreeMap<PathBuf, std::collections::BTreeSet<String>> = BTreeMap::new();
    for (file, text) in &sources {
        let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
        declared
            .entry(dir)
            .or_default()
            .extend(rheo_code::surface::go_flag_names(text));
    }

    let mut findings: Vec<rheo_code::surface::InertBinding> = Vec::new();
    for (file, text) in &sources {
        let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
        let empty = Default::default();
        let names = declared.get(&dir).unwrap_or(&empty);
        let path = file.display().to_string();
        findings.extend(rheo_code::surface::inert(
            &rheo_code::surface::go_bindings(&path, text),
            names,
        ));
    }
    findings.sort_by(|a, b| a.cite.cmp(&b.cite));

    if json {
        let rows: Vec<serde_json::Value> = findings
            .iter()
            .map(|f| {
                serde_json::json!({
                    "cite": f.cite,
                    "law": "inert-binding",
                    "key": f.key,
                    "target": f.target,
                })
            })
            .collect();
        println!("{}", serde_json::json!({ "findings": rows }));
    } else {
        for f in &findings {
            println!(
                "{}: inert-binding: key `{}` binds to undefined flag `{}`",
                f.cite, f.key, f.target
            );
        }
        if !findings.is_empty() && !fix {
            println!(
                "\n{} inert binding(s). Remove the binding or define the flag.",
                findings.len()
            );
        }
    }

    if fix {
        let mut fixed = 0;
        for finding in &findings {
            let Some((path, line)) = finding.cite.rsplit_once(':') else {
                continue;
            };
            let Ok(number) = line.parse::<usize>() else {
                continue;
            };
            let path = PathBuf::from(path);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let mut lines: Vec<&str> = text.lines().collect();
            if number == 0 || number > lines.len() {
                continue;
            }
            if !lines[number - 1].contains("BindPFlag(") {
                continue;
            }
            lines.remove(number - 1);
            let mut out = lines.join("\n");
            if text.ends_with('\n') {
                out.push('\n');
            }
            if std::fs::write(&path, out).is_ok() {
                fixed += 1;
                eprintln!("fixed {}:{}", path.display(), number);
            }
        }
        eprintln!("{fixed} inert binding(s) fixed");
        return ExitCode::SUCCESS;
    }

    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
