//! Surface telos: the promises a program makes to its environment, the
//! realizations that answer them, and the binding between the two.
//!
//! A public function is a membrane, but a program's **surface** is the
//! interaction grammar the environment can invoke: a CLI verb, an HTTP route,
//! an exported API call, a game input. The declared grammar (help text, route
//! table, docs) is the promise; the dispatch and handlers are the realization.
//! LSP answers "is this name referenced?"; it cannot answer "does this promise
//! have a behavior?", "is this flag consumed into an effect?", or "is this
//! handler a hidden second surface?". This module names that gap.
//!
//! The first adapter is the Rust CLI: a usage line is a promise, a
//! `match Some("verb")` arm with a body is a realization, and an arm whose
//! body is only `Err(...)` is a **refusal** (a deliberate tombstone), not a
//! hidden command.

use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

/// One interaction the surface declares: a promise to the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promise {
    pub key: String,
    pub kind: &'static str,
    pub cite: String,
}

/// One interaction the program answers. `kind` is `command` or `refusal`
/// (a tombstone that tells the environment the organ is gone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Realization {
    pub key: String,
    pub kind: &'static str,
    pub cite: String,
}

/// The binding of one promise to one realization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding {
    /// The surface promises it and the program answers it.
    Coherent { key: String, cite: String },
    /// The surface promises it; no realization answers it.
    PromisedOnly { key: String, promise: String },
    /// The program answers it; the surface never promises it.
    Hidden { key: String, realization: String },
}

/// Bind promises to realizations by key. Refusals are maintained surface,
/// not hidden commands; a refused key is neither coherent nor hidden.
pub fn bind(promises: &[Promise], realizations: &[Realization]) -> Vec<Binding> {
    let promised: BTreeSet<&str> = promises.iter().map(|p| p.key.as_str()).collect();
    let realized: BTreeSet<&str> = realizations
        .iter()
        .filter(|r| r.kind != "refusal")
        .map(|r| r.key.as_str())
        .collect();
    let mut out = Vec::new();
    for promise in promises {
        if realized.contains(promise.key.as_str()) {
            out.push(Binding::Coherent {
                key: promise.key.clone(),
                cite: promise.cite.clone(),
            });
        } else {
            out.push(Binding::PromisedOnly {
                key: promise.key.clone(),
                promise: promise.cite.clone(),
            });
        }
    }
    for realization in realizations {
        if realization.kind == "refusal" {
            continue;
        }
        if !promised.contains(realization.key.as_str()) {
            out.push(Binding::Hidden {
                key: realization.key.clone(),
                realization: realization.cite.clone(),
            });
        }
    }
    out
}

/// A two-citation surface finding: a promise and a realization (or two
/// promises/realizations) that disagree, duplicate, or leave a binding inert.
/// The receipt names both sides; it never edits either.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceFinding {
    /// `contradicted`, `inert`, or `duplicate`.
    pub class: &'static str,
    pub left: String,
    pub right: String,
    pub detail: String,
}

impl SurfaceFinding {
    pub fn receipt(&self) -> String {
        format!(
            "{}: {} vs {} — {}",
            self.class, self.left, self.right, self.detail
        )
    }
}

/// The contradicted and duplicate classes over promises and realizations. A
/// refusal for a promised key is a tombstone that contradicts the guide; a
/// repeated promise or a repeated (non-refusal) realization is a duplicate.
/// Each finding carries the two citations.
pub fn bind_findings(promises: &[Promise], realizations: &[Realization]) -> Vec<SurfaceFinding> {
    let mut out = Vec::new();
    let mut promises_by_key: BTreeMap<&str, Vec<&Promise>> = BTreeMap::new();
    for promise in promises {
        promises_by_key
            .entry(promise.key.as_str())
            .or_default()
            .push(promise);
    }
    let mut realizations_by_key: BTreeMap<&str, Vec<&Realization>> = BTreeMap::new();
    for realization in realizations {
        realizations_by_key
            .entry(realization.key.as_str())
            .or_default()
            .push(realization);
    }
    for (key, list) in &realizations_by_key {
        let real: Vec<&&Realization> = list.iter().filter(|r| r.kind != "refusal").collect();
        if real.len() > 1 {
            out.push(SurfaceFinding {
                class: "duplicate",
                left: real[0].cite.clone(),
                right: real[1].cite.clone(),
                detail: format!("the program answers `{key}` more than once"),
            });
        }
        let refusals: Vec<&&Realization> = list.iter().filter(|r| r.kind == "refusal").collect();
        if let Some(promise) = promises_by_key.get(key).and_then(|list| list.first())
            && let Some(refusal) = refusals.first()
        {
            out.push(SurfaceFinding {
                class: "contradicted",
                left: promise.cite.clone(),
                right: refusal.cite.clone(),
                detail: format!("the guide promises `{key}`; the program refuses it"),
            });
        }
    }
    out.sort_by(|a, b| {
        a.class
            .cmp(b.class)
            .then(a.left.cmp(&b.left))
            .then(a.right.cmp(&b.right))
    });
    out
}

/// The inert class over declared key bindings: a target absent from the
/// package's declarations. The left cite is the binding; the right cite is
/// the declaration scope that does not contain the target.
pub fn inert_findings(
    bindings: &[KeyBinding],
    declared: &BTreeSet<String>,
    declared_cite: &str,
) -> Vec<SurfaceFinding> {
    inert(bindings, declared)
        .into_iter()
        .map(|binding| SurfaceFinding {
            class: "inert",
            left: binding.cite,
            right: declared_cite.to_string(),
            detail: format!(
                "`{}` binds to undeclared target `{}`",
                binding.key, binding.target
            ),
        })
        .collect()
}

/// One declared binding: a key the interior wires to a target it looks up.
/// The shape is language-neutral; the extractor is the adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBinding {
    pub key: String,
    pub target: String,
    pub cite: String,
}

/// A `viper.BindPFlag` relation: a config key bound to one command's flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagBinding {
    pub key: String,
    pub flag: String,
    pub command: String,
    pub cite: String,
}

/// The viper key/flag bindings in one source, with the command that owns the
/// flag. Two commands binding one key is a conflict: only the last binding
/// wins, so the first command reads the other command's flag.
pub fn viper_flag_bindings(path: &str, source: &str) -> Vec<FlagBinding> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r#"viper\.BindPFlag\(\s*"([^"]+)"\s*,\s*([A-Za-z_]\w*)\.Flags\(\)\.Lookup\(\s*"([^"]+)"\s*\)"#,
        )
        .expect("viper flag binding regex")
    });
    re.captures_iter(source)
        .map(|captures| {
            let at = captures.get(0).map(|m| m.start()).unwrap_or(0);
            FlagBinding {
                key: captures[1].to_string(),
                command: captures[2].to_string(),
                flag: captures[3].to_string(),
                cite: format!("{path}:{}", source[..at].matches('\n').count() + 1),
            }
        })
        .collect()
}

/// A binding whose target is never declared: a wire that goes nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InertBinding {
    pub key: String,
    pub target: String,
    pub cite: String,
}

/// Resolve bindings against the declarations in their package. A target that
/// is not declared is inert; the key is read by nothing the surface defines.
pub fn inert(bindings: &[KeyBinding], declared: &BTreeSet<String>) -> Vec<InertBinding> {
    bindings
        .iter()
        .filter(|binding| !declared.contains(&binding.target))
        .map(|binding| InertBinding {
            key: binding.key.clone(),
            target: binding.target.clone(),
            cite: binding.cite.clone(),
        })
        .collect()
}

fn go_bind_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"BindPFlag\(\s*"([^"]+)"\s*,[^;]*?Lookup\(\s*"([^"]+)"\s*\)"#)
            .expect("go binding regex")
    })
}

fn go_var_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?:Bool|String|Uint|Uint64|Int|Int64|Float64|Duration|StringSlice|IntSlice)VarP?\(\s*[^,]+,\s*"([^"]+)""#,
        )
        .expect("go flag var regex")
    })
}

fn go_flag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?:flag|Flags\(\))\.(?:Bool|String|Uint|Uint64|Int|Int64|Float64|Duration|StringSlice|IntSlice)P?\(\s*"([^"]+)""#,
        )
        .expect("go flag regex")
    })
}

/// Go: `viper.BindPFlag("key", ...Lookup("target"))`. The key is the config
/// key; the target is the flag name the lookup resolves.
pub fn go_bindings(path: &str, source: &str) -> Vec<KeyBinding> {
    go_bind_re()
        .captures_iter(source)
        .map(|captures| {
            let at = captures.get(0).map(|m| m.start()).unwrap_or(0);
            KeyBinding {
                key: captures[1].to_string(),
                target: captures[2].to_string(),
                cite: format!("{path}:{}", source[..at].matches('\n').count() + 1),
            }
        })
        .collect()
}

/// Go: the flags a package declares (`BoolVarP(&x, "name", ...)`,
/// `flag.String("name", ...)`, `Flags().String("name", ...)`).
pub fn go_flag_names(source: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for captures in go_var_re().captures_iter(source) {
        names.insert(captures[1].to_string());
    }
    for captures in go_flag_re().captures_iter(source) {
        names.insert(captures[1].to_string());
    }
    names
}

/// An HTTP route organ: method, path, handler, and the receiver the handler
/// belongs to. The handler is the effect; the route is the promise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoRoute {
    pub method: String,
    pub path: String,
    pub handler: String,
    pub receiver: Option<String>,
    pub receiver_type: Option<String>,
    /// The enclosing router method (`Routes` for `func (rs T) Routes()`).
    pub router_method: Option<String>,
    /// The concatenated `Route("/prefix", ...)` scopes around this route.
    pub prefix: String,
    pub cite: String,
}

/// A selector handler's receiver (`rs.List` -> `rs`) and the enclosing
/// function's receiver type (`func (rs todosResource) Routes`).
fn receiver_before(source: &str, at: usize) -> (Option<String>, Option<String>, Option<String>) {
    let Some(head) = source[..at].rfind("\nfunc ") else {
        return (None, None, None);
    };
    let line = &source[head + 1..];
    let Some(rest) = line.strip_prefix("func (") else {
        return (None, None, None);
    };
    let Some(close) = rest.find(')') else {
        return (None, None, None);
    };
    let mut parts = rest[..close].split_whitespace();
    let name = parts.next().map(str::to_string);
    let ty = parts.next().map(str::to_string);
    let method = rest[close + 1..]
        .split('(')
        .next()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    (name, ty, method)
}

/// The concatenated `Route("/prefix", func(...) { ... })` scopes enclosing a
/// route. The body range is brace-matched, so nested routers resolve.
fn route_prefix(source: &str, at: usize) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r#"\.Route\(\s*"([^"]+)""#).expect("route prefix regex"));
    let mut prefix = String::new();
    for captures in re.captures_iter(source) {
        let Some(found) = captures.get(0) else {
            continue;
        };
        let Some(open) = source[found.end()..]
            .find('{')
            .map(|offset| found.end() + offset)
        else {
            continue;
        };
        let Some(close) = rheo_reason::code_source::matching_brace(source, open) else {
            continue;
        };
        if open < at && at < close {
            prefix.push_str(&captures[1]);
        }
    }
    prefix
}

/// Go HTTP routes: `r.Get("/path", handler)`, `http.HandleFunc("/path", h)`,
/// and the chi/gin/mux spellings. A closure or a conversion is refused.
pub fn go_routes(path: &str, source: &str) -> Vec<GoRoute> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r#"(?m)\.(Get|Post|Put|Delete|Patch|Options|Head|HandleFunc|Handle|GetFunc|PostFunc)\(\s*"([^"]+)"\s*,\s*([A-Za-z_][A-Za-z0-9_.]*)"#,
        )
        .expect("go route regex")
    });
    let mut out = Vec::new();
    for captures in re.captures_iter(source) {
        let verb = captures[1].to_string();
        let mut pattern = captures[2].to_string();
        let handler = captures[3].to_string();
        if handler == "func" || handler.starts_with("http.") {
            continue;
        }
        // A handler conversion (`http.HandlerFunc(fn)`) is not a direct call.
        let after = captures.get(3).map(|m| m.end()).unwrap_or(0);
        if source[after..].trim_start().starts_with('(') {
            continue;
        }
        let method = match verb.as_str() {
            "HandleFunc" | "Handle" => "ANY".to_string(),
            other => other.to_ascii_uppercase(),
        };
        if let Some((candidate, rest)) = pattern.split_once(' ')
            && matches!(
                candidate,
                "GET" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS" | "HEAD"
            )
        {
            pattern = rest.to_string();
        }
        let at = captures.get(0).map(|m| m.start()).unwrap_or(0);
        let (receiver, receiver_type, router_method) = receiver_before(source, at);
        out.push(GoRoute {
            method,
            path: pattern,
            handler,
            receiver,
            receiver_type,
            router_method,
            prefix: route_prefix(source, at),
            cite: format!("{path}:{}", source[..at].matches('\n').count() + 1),
        });
    }
    out
}

/// A route is witnessed when a test names its handler. The path alone is not
/// enough: `"/"` occurs in many tests.
pub fn unwitnessed_routes(routes: &[GoRoute], tests: &[String]) -> Vec<GoRoute> {
    routes
        .iter()
        .filter(|route| {
            !tests.iter().any(|test| {
                mentions(
                    test,
                    route.handler.rsplit('.').next().unwrap_or(&route.handler),
                )
            })
        })
        .cloned()
        .collect()
}

/// One call site: name, raw arguments, the first string literal and its
/// position, whether an argument is an address-of, and the receiver text.
/// The shape of a binding is induced from these, not named in the tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSite {
    pub name: String,
    pub args: Vec<String>,
    pub literal: Option<(usize, String)>,
    pub address: bool,
    pub receiver: String,
    pub cite: String,
}

fn first_string(arg: &str) -> Option<String> {
    let start = arg.find('"')?;
    let mut out = String::new();
    let mut escaped = false;
    for ch in arg[start + 1..].chars() {
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(out);
        } else {
            out.push(ch);
        }
    }
    None
}

fn matching_paren(source: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (offset, ch) in source[open..].char_indices() {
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
            '"' | '`' => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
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

/// Go call sites with their literal and address shape. A receiver is the text
/// between the line start and the call name (`rootCmd.Flags().`).
/// File-level string constants and single-assignment variables. A flag name
/// is often a named constant (`const flagName = "attach"`); resolving it to
/// its literal is the same law as an inline literal, so the shape induction
/// never sees the spelling. A name assigned more than once is ambiguous and
/// is not resolved.
fn go_string_consts(source: &str) -> BTreeMap<String, String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r#"(?m)^\s*(?:(?:const|var)\s+)?([A-Za-z_]\w*)\s*(?::=|=)\s*"([^"]*)"\s*$"#)
            .expect("go const regex")
    });
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut ambiguous: BTreeSet<String> = BTreeSet::new();
    for captures in re.captures_iter(source) {
        let name = captures[1].to_string();
        let value = captures[2].to_string();
        match found.get(&name) {
            Some(previous) if previous != &value => {
                ambiguous.insert(name);
            }
            None => {
                found.insert(name, value);
            }
            _ => {}
        }
    }
    for name in ambiguous {
        found.remove(&name);
    }
    found
}

pub fn go_call_sites(path: &str, source: &str) -> Vec<CallSite> {
    let consts = go_string_consts(source);
    let mut out = Vec::new();
    for (open, _) in source.match_indices('(') {
        let mut start = open;
        while start > 0 {
            let ch = source.as_bytes()[start - 1] as char;
            if ch.is_ascii_alphanumeric() || ch == '_' {
                start -= 1;
            } else {
                break;
            }
        }
        if start == open {
            continue;
        }
        let name = &source[start..open];
        if matches!(
            name,
            "if" | "for"
                | "func"
                | "switch"
                | "select"
                | "return"
                | "go"
                | "defer"
                | "make"
                | "new"
                | "append"
                | "len"
                | "cap"
                | "copy"
                | "delete"
                | "panic"
                | "print"
                | "println"
        ) {
            continue;
        }
        let Some(close) = matching_paren(source, open) else {
            continue;
        };
        let inner = &source[open + 1..close];
        let mut args = Vec::new();
        let mut depth = 0i32;
        let mut current = String::new();
        let mut quote: Option<char> = None;
        let mut escaped = false;
        for ch in inner.chars() {
            if let Some(open_quote) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == open_quote {
                    quote = None;
                }
                current.push(ch);
                continue;
            }
            match ch {
                '"' | '`' => {
                    quote = Some(ch);
                    current.push(ch);
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    current.push(ch);
                }
                ')' | ']' | '}' => {
                    depth -= 1;
                    current.push(ch);
                }
                ',' if depth == 0 => {
                    args.push(current.trim().to_string());
                    current.clear();
                }
                _ => current.push(ch),
            }
        }
        if !current.trim().is_empty() || !args.is_empty() {
            args.push(current.trim().to_string());
        }
        if args.is_empty() {
            continue;
        }
        let literal = args
            .iter()
            .enumerate()
            .find_map(|(index, arg)| match first_string(arg) {
                Some(value) => Some((index, value)),
                None => {
                    let bare = arg.trim();
                    consts.get(bare).map(|value| (index, value.clone()))
                }
            });
        let address = args.iter().any(|arg| arg.trim_start().starts_with('&'));
        let line_start = source[..start].rfind('\n').map(|at| at + 1).unwrap_or(0);
        let receiver = source[line_start..start].trim().to_string();
        out.push(CallSite {
            name: name.to_string(),
            args,
            literal,
            address,
            receiver,
            cite: format!("{path}:{}", source[..start].matches('\n').count() + 1),
        });
    }
    out
}

/// A TypeScript route organ: method, path, mount prefix, app variable, source
/// stem. The Hono/Express shape is `app.get("/path", handler)` plus
/// `app.route("/prefix", sub)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsRoute {
    pub method: String,
    pub path: String,
    pub prefix: String,
    pub app: String,
    /// The router variable that handles the route. The mount graph resolves
    /// this name to the full project prefix.
    pub receiver: String,
    pub stem: String,
    /// The status the handler promises: an exact code, or `2xx`.
    pub expectation: String,
    /// A `fetch` effect the witness stubs through `globalThis.fetch`.
    pub fetch: bool,
    /// A clock effect the witness freezes with fake timers.
    pub clock: bool,
    /// An effect with no generic stub (`filesystem`, `database`): the witness
    /// is refused, not faked. A filesystem effect with a literal path is
    /// witnessed with a temp working directory instead.
    pub refuse: Option<String>,
    /// The literal paths a filesystem effect reads or writes.
    pub fs_paths: Vec<String>,
    pub cite: String,
}

fn fs_path_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?:readFileSync|writeFileSync|readFile|writeFile|existsSync)\(\s*['"]([^'"]+)['"]"#,
        )
        .expect("fs path regex")
    })
}

/// A Node service entry: it starts a server and opens its state from env.
/// The witness runs the real process with an in-memory SQLite database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsService {
    pub db_env: Option<String>,
    pub port_env: Option<String>,
    pub side_envs: Vec<String>,
}

/// Detect a service entry (`serve(...)` / `.listen(...)`) and the env names it
/// reads. A router file is not a service entry.
pub fn ts_service(source: &str) -> Option<TsService> {
    let serves = source.contains("serve({")
        || source.contains("serve (")
        || source.contains(".listen(")
        || source.contains("app.listen");
    if !serves {
        return None;
    }
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE
        .get_or_init(|| Regex::new(r"process\.env\.([A-Z][A-Z0-9_]*)").expect("service env regex"));
    let mut envs: Vec<String> = Vec::new();
    for captures in re.captures_iter(source) {
        let name = captures[1].to_string();
        if !envs.contains(&name) {
            envs.push(name);
        }
    }
    let db_env = envs
        .iter()
        .find(|name| name.contains("DB") || name.contains("DATABASE") || name.contains("SQLITE"))
        .cloned();
    let port_env = envs
        .iter()
        .find(|name| *name == "PORT" || name.ends_with("_PORT"))
        .cloned();
    let side_envs = envs
        .iter()
        .filter(|name| {
            Some(*name) != db_env.as_ref()
                && Some(*name) != port_env.as_ref()
                && (name.contains("AUDIO")
                    || name.contains("CACHE")
                    || name.contains("STORAGE")
                    || name.contains("DATA_DIR"))
        })
        .cloned()
        .collect();
    Some(TsService {
        db_env,
        port_env,
        side_envs,
    })
}

/// TypeScript routes in one source: `const app = new Hono()`, `app.get(...)`,
/// and `app.route("/prefix", sub)` mounts. Nested mounts resolve to the
/// parent's prefix.
pub fn ts_routes(path: &str, source: &str) -> Vec<TsRoute> {
    let route_re = route_re();
    let routers = hono_routers(source);
    let app = root_router(source, &routers);
    let mounts = local_mounts(source, &app);
    let stem = Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("index")
        .to_string();
    let auth_re =
        Regex::new(r#"\.use\(\s*['"]([^'"]+)['"]\s*,\s*(?:basicAuth|bearerAuth|apiKeyAuth)"#)
            .expect("ts auth regex");
    let auth_prefixes: Vec<String> = auth_re
        .captures_iter(source)
        .map(|captures| captures[1].trim_end_matches('*').to_string())
        .collect();
    let status_re =
        Regex::new(r"(?:status\s*\(\s*|status\s*:\s*|,\s*)([1-5]\d\d)\b").expect("ts status regex");
    let mut out = Vec::new();
    for captures in route_re.captures_iter(source) {
        let receiver = captures[1].to_string();
        if receiver != app && !mounts.contains_key(&receiver) && !routers.contains(&receiver) {
            continue;
        }
        let method = match &captures[2] {
            "all" => "ANY".to_string(),
            other => other.to_ascii_uppercase(),
        };
        let leaf = captures[3].to_string();
        // `c.get("user")` is a context read, not a route.
        if !leaf.starts_with('/') {
            continue;
        }
        let prefix = mounts.get(&receiver).cloned().unwrap_or_default();
        let at = captures.get(0).map(|m| m.start()).unwrap_or(0);
        let full = format!("{prefix}{leaf}").replace("//", "/");
        // The handler window is its line, or the brace-matched block when the
        // route line opens a closure. A fixed-width window would read the next
        // route's status and mislabel this one.
        let line_end = source[at..]
            .find('\n')
            .map(|offset| at + offset)
            .unwrap_or(source.len());
        let line = &source[at..line_end];
        let window = if line.trim_end().ends_with('{') {
            match source[..line_end].rfind('{') {
                Some(open) => match rheo_reason::code_source::matching_brace(source, open) {
                    Some(close) => &source[at..close + 1],
                    None => line,
                },
                None => line,
            }
        } else {
            line
        };
        let lower = window.to_ascii_lowercase();
        let refuse = if lower.contains("readfile")
            || lower.contains("writefile")
            || lower.contains("readdir")
            || lower.contains("mkdir")
            || lower.contains("unlink")
            || lower.contains("existssync")
            || lower.contains("node:fs")
        {
            Some("filesystem".to_string())
        } else if lower.contains("db.")
            || lower.contains("prisma.")
            || lower.contains("knex(")
            || lower.contains("pool.query")
            || lower.contains("mongoose")
        {
            Some("database".to_string())
        } else {
            None
        };
        let fs_paths = if refuse.as_deref() == Some("filesystem") {
            fs_path_re()
                .captures_iter(window)
                .map(|captures| captures[1].to_string())
                .collect()
        } else {
            Vec::new()
        };
        let fetch = window.contains("fetch(");
        let clock = window.contains("Date.now(")
            || window.contains("new Date(")
            || window.contains("performance.now(");
        let auth = auth_prefixes
            .iter()
            .any(|auth| full.starts_with(auth.as_str()));
        let expectation = if auth {
            "401".to_string()
        } else if window.contains("redirect(") {
            "302".to_string()
        } else if window.contains("notFound(") {
            "404".to_string()
        } else if window.contains("throw ")
            || window.contains("return '")
            || window.contains("=> '")
        {
            "500".to_string()
        } else if window.contains("Not Implemented")
            || window.contains("not implemented")
            || window.contains("TODO")
            || window
                .split(|ch: char| !ch.is_ascii_digit())
                .any(|token| token == "501")
        {
            "stub".to_string()
        } else if let Some(captures) = status_re.captures(window) {
            captures[1].to_string()
        } else {
            "2xx".to_string()
        };
        out.push(TsRoute {
            method,
            path: leaf,
            prefix,
            app: app.clone(),
            receiver: receiver.clone(),
            stem: stem.clone(),
            expectation,
            fetch,
            clock,
            refuse,
            fs_paths,
            cite: format!("{path}:{}", source[..at].matches('\n').count() + 1),
        });
    }
    out
}

fn mount_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"([A-Za-z_$][\w$]*)\.route\(\s*['"]([^'"]+)['"]\s*,\s*([A-Za-z_$][\w$]*)"#)
            .expect("ts mount regex")
    })
}

fn route_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?m)([A-Za-z_$][\w$]*)\.(get|post|put|delete|patch|all)\(\s*['"]([^'"]+)['"]"#,
        )
        .expect("ts route regex")
    })
}

/// Every `new Hono()` binding in a source. A router is a surface even when the
/// file mounts it from another file, so the route filter must not depend on a
/// same-file mount.
fn hono_routers(source: &str) -> BTreeSet<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=\s*new\s+Hono")
            .expect("hono router regex")
    });
    re.captures_iter(source)
        .map(|captures| captures[1].to_string())
        .collect()
}

/// The router that owns same-file mounts: a `new Hono` binding no other
/// router mounts. `app` wins a tie, then the default export, then the first
/// route receiver. A file with several root routers has no single app; the
/// first route's receiver is the label the witness uses.
fn root_router(source: &str, routers: &BTreeSet<String>) -> String {
    let children: BTreeSet<String> = mount_re()
        .captures_iter(source)
        .map(|captures| captures[3].to_string())
        .collect();
    let roots: Vec<&String> = routers
        .iter()
        .filter(|router| !children.contains(*router))
        .collect();
    if let Some(app) = roots.iter().find(|router| router.as_str() == "app") {
        return (*app).clone();
    }
    if let Some(exported) = default_export(source) {
        if roots.iter().any(|router| router.as_str() == exported) {
            return exported;
        }
    }
    if let Some(first) = route_re()
        .captures_iter(source)
        .next()
        .map(|captures| captures[1].to_string())
    {
        if roots.iter().any(|router| router.as_str() == first) {
            return first;
        }
    }
    roots
        .first()
        .map(|router| (*router).clone())
        .or_else(|| routers.iter().next().cloned())
        .unwrap_or_else(|| "app".to_string())
}

fn join_prefix(base: &str, prefix: &str) -> String {
    format!("{base}{prefix}").replace("//", "/")
}

/// Same-file mounts resolved to full prefixes. A mount may appear before its
/// parent's mount (`admin.route(..)` before `api.route("/admin", admin)`), so
/// the table is a fixpoint, not one pass.
fn local_mounts(source: &str, app: &str) -> BTreeMap<String, String> {
    let mut mounts: BTreeMap<String, String> = BTreeMap::new();
    let mut rounds = 0;
    loop {
        let mut changed = false;
        rounds += 1;
        for captures in mount_re().captures_iter(source) {
            let parent = &captures[1];
            let prefix = &captures[2];
            let child = captures[3].to_string();
            let base = if parent == app {
                Some(String::new())
            } else {
                mounts.get(parent).cloned()
            };
            let Some(base) = base else { continue };
            let full = join_prefix(&base, prefix);
            if mounts.get(&child) != Some(&full) {
                mounts.insert(child, full);
                changed = true;
            }
        }
        if !changed || rounds == 16 {
            break;
        }
    }
    mounts
}

/// One mount edge in the project graph: `parent.route(prefix, child)`. The
/// refs are `(file, variable)`, so an imported child joins its target file.
#[derive(Clone, Debug)]
struct MountEdge {
    parent: (String, String),
    prefix: String,
    child: (String, String),
}

fn default_export(source: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"export\s+default\s+([A-Za-z_$][\w$]*)").expect("default export regex")
    });
    re.captures(source).map(|captures| captures[1].to_string())
}

fn normalize_key(path: &Path) -> String {
    let mut out = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out.to_string_lossy().replace('\\', "/")
}

fn import_target(specifier: &str, from: &str, key_of: &BTreeMap<String, usize>) -> Option<usize> {
    if !specifier.starts_with('.') {
        return None;
    }
    let base = Path::new(from).parent()?.join(specifier);
    let base = normalize_key(&base);
    let mut candidates = vec![base.clone()];
    for extension in [".ts", ".tsx", ".js", ".mjs", ".cjs"] {
        candidates.push(format!("{base}{extension}"));
        candidates.push(format!("{base}/index{extension}"));
    }
    candidates
        .iter()
        .find_map(|candidate| key_of.get(candidate).copied())
}

/// The imports that name a router: a local binding to `(target file, exported
/// name)`. A default import resolves to the target's `export default` binding.
fn ts_imports(
    source: &str,
    from: &str,
    key_of: &BTreeMap<String, usize>,
    defaults: &[Option<String>],
) -> BTreeMap<String, (usize, String)> {
    let named =
        Regex::new(r#"import\s*\{([^}]*)\}\s*from\s*['"]([^'"]+)['"]"#).expect("named import");
    let default = Regex::new(r#"import\s+([A-Za-z_$][\w$]*)\s+from\s*['"]([^'"]+)['"]"#)
        .expect("default import");
    let mut out = BTreeMap::new();
    for captures in named.captures_iter(source) {
        let Some(target) = import_target(&captures[2], from, key_of) else {
            continue;
        };
        for clause in captures[1].split(',') {
            let clause = clause.trim();
            if clause.is_empty() {
                continue;
            }
            let (imported, local) = match clause.split_once(" as ") {
                Some((imported, local)) => (imported.trim(), local.trim()),
                None => (clause, clause),
            };
            out.insert(local.to_string(), (target, imported.to_string()));
        }
    }
    for captures in default.captures_iter(source) {
        let Some(target) = import_target(&captures[2], from, key_of) else {
            continue;
        };
        let local = captures[1].to_string();
        let exported = defaults[target]
            .clone()
            .unwrap_or_else(|| "default".to_string());
        out.insert(local, (target, exported));
    }
    out
}

/// The concatenated mount prefixes from the root to a router, or `None` when
/// the router is a root. A cycle is a refusal, never a hang.
fn mount_prefix(node: &(String, String), edges: &[MountEdge]) -> Option<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    let mut current = node.clone();
    while seen.insert(current.clone()) {
        let Some(edge) = edges.iter().find(|edge| edge.child == current) else {
            break;
        };
        chain.push(edge.prefix.clone());
        current = edge.parent.clone();
        if chain.len() > 16 {
            return None;
        }
    }
    if chain.is_empty() {
        return None;
    }
    chain.reverse();
    Some(
        chain
            .iter()
            .fold(String::new(), |base, prefix| join_prefix(&base, prefix)),
    )
}

/// The project route surface: each route's prefix is its full mount chain,
/// resolved across files through imports. Same-file and cross-file mounts are
/// one graph, so a router mounted in another file carries the parent prefix.
pub fn ts_project_routes(files: &[(String, String)]) -> Vec<TsRoute> {
    let keys: Vec<String> = files
        .iter()
        .map(|(path, _)| normalize_key(Path::new(path)))
        .collect();
    let mut key_of: BTreeMap<String, usize> = BTreeMap::new();
    for (index, key) in keys.iter().enumerate() {
        key_of.entry(key.clone()).or_insert(index);
    }
    let defaults: Vec<Option<String>> = files
        .iter()
        .map(|(_, source)| default_export(source))
        .collect();
    let mut edges: Vec<MountEdge> = Vec::new();
    let mut routes: Vec<(String, Vec<TsRoute>)> = Vec::new();
    for (index, (path, source)) in files.iter().enumerate() {
        let imports = ts_imports(source, &keys[index], &key_of, &defaults);
        routes.push((keys[index].clone(), ts_routes(path, source)));
        for captures in mount_re().captures_iter(source) {
            let parent = captures[1].to_string();
            let prefix = captures[2].to_string();
            let child = captures[3].to_string();
            let child = match imports.get(&child) {
                Some((target, exported)) => (keys[*target].clone(), exported.clone()),
                None => (keys[index].clone(), child),
            };
            edges.push(MountEdge {
                parent: (keys[index].clone(), parent),
                prefix,
                child,
            });
        }
    }
    let mut out = Vec::new();
    for (file, mut local) in routes {
        for route in &mut local {
            route.prefix =
                mount_prefix(&(file.clone(), route.receiver.clone()), &edges).unwrap_or_default();
        }
        out.extend(local);
    }
    out
}

impl TsRoute {
    /// The full request path. A mounted root (`app.route('/book', book)` with
    /// `book.get('/')`) is `/book`, not `/book/`.
    pub fn full_path(&self) -> String {
        if self.path == "/" && !self.prefix.is_empty() {
            self.prefix.clone()
        } else {
            format!("{}{}", self.prefix, self.path).replace("//", "/")
        }
    }
}

/// The path literal of a test request (`app.request('http://localhost/x')`,
/// `fetch('/x')`). The route induction learns the reference/definition pair
/// from these, not from a hard-coded route name.
pub fn ts_requests(source: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r#"(?:request|fetch)\(\s*['"]([^'"]+)['"]"#).expect("ts request regex")
    });
    re.captures_iter(source)
        .map(|captures| captures[1].to_string())
        .collect()
}

/// Whether a request literal observes a route. A parameterized path
/// (`/entry/:id`) is matched by its prefix; a literal path by itself.
pub fn ts_request_observes(route: &TsRoute, request: &str) -> bool {
    let full = route.full_path();
    let prefix = full
        .find([':', '*'])
        .map(|at| full[..at].to_string())
        .unwrap_or(full);
    request.contains(&prefix)
}

/// A TypeScript route is witnessed when a test names its path. The path is the
/// promise; the handler is the realization.
pub fn unwitnessed_ts_routes(routes: &[TsRoute], tests: &[String]) -> Vec<TsRoute> {
    routes
        .iter()
        .filter(|route| {
            let full = route.full_path();
            !tests.iter().any(|test| test.contains(&full))
        })
        .cloned()
        .collect()
}

/// A config key whose written default and runtime default disagree. The first
/// run writes the document; later runs read it, so a mismatch flips behavior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDisagreement {
    pub key: String,
    pub document: String,
    pub runtime: String,
    pub document_cite: String,
    pub runtime_cite: String,
}

fn normalize_default(value: &str) -> String {
    value.trim().trim_matches('"').to_ascii_lowercase()
}

/// Go: a `const defaultConfig = `...`` document and the `viper.SetDefault`
/// calls in the same source. A key present in both with different values is a
/// disagreement. A runtime identifier is resolved from a simple `const`.
pub struct ConfigDefault {
    pub key: String,
    pub value: String,
    pub cite: String,
}

/// The written default document (`const defaultConfig = `...``).
pub fn go_config_document(path: &str, source: &str) -> Vec<ConfigDefault> {
    let Some(start) = source.find("const defaultConfig = `") else {
        return Vec::new();
    };
    let body_start = start + "const defaultConfig = `".len();
    let Some(end) = source[body_start..].find('`') else {
        return Vec::new();
    };
    let body = &source[body_start..body_start + end];
    let body_line = source[..body_start].matches('\n').count() + 1;
    let mut out = Vec::new();
    for (offset, line) in body.lines().enumerate() {
        let text = line.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let Some((key, value)) = text.split_once(':') else {
            continue;
        };
        out.push(ConfigDefault {
            key: key.trim().to_string(),
            value: normalize_default(value),
            cite: format!("{path}:{}", body_line + offset),
        });
    }
    out
}

/// The runtime defaults (`viper.SetDefault`), resolving a simple `const`.
pub fn go_config_runtime(path: &str, source: &str) -> Vec<ConfigDefault> {
    let mut constants: BTreeMap<String, String> = BTreeMap::new();
    if let Ok(re) = Regex::new(r"(?m)^const\s+([A-Za-z_][A-Za-z0-9_]*)\s*=\s*([^\n]+)") {
        for captures in re.captures_iter(source) {
            constants.insert(captures[1].to_string(), normalize_default(&captures[2]));
        }
    }
    let Ok(re) = Regex::new(r#"SetDefault\(\s*"([^"]+)"\s*,\s*([^)]+)\)"#) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for captures in re.captures_iter(source) {
        let raw = captures[2].trim();
        let value = if matches!(raw, "true" | "false") {
            normalize_default(raw)
        } else if raw.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            match constants.get(raw) {
                Some(value) => value.clone(),
                None => continue,
            }
        } else {
            normalize_default(raw)
        };
        let at = captures.get(0).map(|m| m.start()).unwrap_or(0);
        out.push(ConfigDefault {
            key: captures[1].to_string(),
            value,
            cite: format!("{path}:{}", source[..at].matches('\n').count() + 1),
        });
    }
    out
}

/// Join the document and runtime defaults by key; a differing value is a
/// disagreement. The document is the written promise; the runtime default is
/// what the first run uses.
pub fn config_disagreements(
    document: &[ConfigDefault],
    runtime: &[ConfigDefault],
) -> Vec<ConfigDisagreement> {
    let mut out = Vec::new();
    for doc in document {
        let Some(run) = runtime.iter().find(|run| run.key == doc.key) else {
            continue;
        };
        if run.value == doc.value {
            continue;
        }
        out.push(ConfigDisagreement {
            key: doc.key.clone(),
            document: doc.value.clone(),
            runtime: run.value.clone(),
            document_cite: doc.cite.clone(),
            runtime_cite: run.cite.clone(),
        });
    }
    out
}

/// The one-file convenience: a document and runtime in one source.
pub fn go_config_disagreements(path: &str, source: &str) -> Vec<ConfigDisagreement> {
    config_disagreements(
        &go_config_document(path, source),
        &go_config_runtime(path, source),
    )
}

/// A private Go function whose whole body forwards its parameters to one
/// local callee. The chain adds no surface behavior; it is a redundant
/// morphology, not a distinction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forwarder {
    pub name: String,
    pub callee: String,
    pub cite: String,
}

fn param_names(list: &str) -> Vec<String> {
    if list.trim().is_empty() {
        return Vec::new();
    }
    list.split(',')
        .map(|part| {
            part.trim()
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

fn arg_names(list: &str) -> Vec<String> {
    if list.trim().is_empty() {
        return Vec::new();
    }
    list.split(',')
        .map(|part| part.trim().to_string())
        .collect()
}

fn builtin(name: &str) -> bool {
    matches!(
        name,
        "len"
            | "cap"
            | "make"
            | "new"
            | "append"
            | "copy"
            | "delete"
            | "panic"
            | "print"
            | "println"
            | "recover"
            | "close"
            | "complex"
            | "real"
            | "imag"
    )
}

/// Go: `func name(params) Ret { return callee(args) }` with the arguments
/// exactly the parameters in order. A method, a public name, a multi-line
/// body, or a reordered/extra argument is refused.
pub fn go_forwarders(path: &str, source: &str) -> Vec<Forwarder> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"(?m)^func\s+([a-z][A-Za-z0-9_]*)\s*\(([^)]*)\)\s*[^{;]*\{\s*return\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(([^)]*)\)\s*\}\s*$",
        )
        .expect("go forwarder regex")
    });
    let mut out = Vec::new();
    for captures in re.captures_iter(source) {
        let name = captures[1].to_string();
        let callee = captures[3].to_string();
        if name == callee || builtin(&callee) {
            continue;
        }
        if param_names(&captures[2]) != arg_names(&captures[4]) {
            continue;
        }
        let at = captures.get(0).map(|m| m.start()).unwrap_or(0);
        out.push(Forwarder {
            name,
            callee,
            cite: format!("{path}:{}", source[..at].matches('\n').count() + 1),
        });
    }
    out
}

/// A Go command organ: a `cobra.Command` with a name, a visibility, and a
/// citation. The command is a part of the program's surface; its witness is a
/// test that exercises it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoCommand {
    pub var: String,
    pub use_name: String,
    pub hidden: bool,
    /// The calls in the command's body. A test that names the command or one
    /// of its local effects witnesses the organ.
    pub effects: Vec<String>,
    pub cite: String,
}

/// Whether `needle` occurs as a whole identifier in `text`.
fn mentions(text: &str, needle: &str) -> bool {
    let mut from = 0;
    while let Some(at) = text[from..].find(needle) {
        let at = from + at;
        let before = text[..at].chars().next_back();
        let after = text[at + needle.len()..].chars().next();
        let boundary = |ch: Option<char>| !ch.is_some_and(|c| c.is_alphanumeric() || c == '_');
        if boundary(before) && boundary(after) {
            return true;
        }
        from = at + 1;
    }
    false
}

/// Go: `var <name> = &cobra.Command{ Use: "...", Hidden: ... }`.
pub fn go_commands(path: &str, source: &str) -> Vec<GoCommand> {
    // The three patterns are fixed; compile them once, not per command block.
    let use_re = regex::Regex::new(r#"Use:\s*"([^"]+)""#).ok();
    let hidden_re = regex::Regex::new(r"Hidden:\s*true").ok();
    let call_re = regex::Regex::new(r"([A-Za-z_][A-Za-z0-9_]*)\s*\(").ok();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = source[from..].find("= &cobra.Command{") {
        let at = from + found;
        // The declaration starts at `var ` on the same line.
        let line_start = source[..at].rfind('\n').map(|n| n + 1).unwrap_or(0);
        let head = &source[line_start..at];
        let var = head
            .trim_start()
            .strip_prefix("var ")
            .map(|rest| rest.trim().to_string())
            .filter(|name| !name.is_empty());
        let open = at + "= &cobra.Command".len();
        let Some(close) = rheo_reason::code_source::matching_brace(source, open) else {
            break;
        };
        let block = &source[open..=close];
        let use_name = use_re
            .as_ref()
            .and_then(|re| re.captures(block))
            .map(|c| c[1].to_string())
            .unwrap_or_default();
        let hidden = block.contains("Hidden:                true")
            || block.contains("Hidden:  true")
            || block.contains("Hidden: true")
            || hidden_re.as_ref().is_some_and(|re| re.is_match(block));
        if let Some(var) = var {
            let mut effects = Vec::new();
            if let Some(call) = &call_re {
                for captures in call.captures_iter(block) {
                    let name = captures[1].to_string();
                    if matches!(
                        name.as_str(),
                        "if" | "for"
                            | "func"
                            | "return"
                            | "switch"
                            | "select"
                            | "go"
                            | "defer"
                            | "make"
                            | "new"
                            | "len"
                            | "append"
                            | "cap"
                            | "copy"
                            | "delete"
                    ) {
                        continue;
                    }
                    if !effects.contains(&name) {
                        effects.push(name);
                    }
                }
            }
            out.push(GoCommand {
                var,
                use_name,
                hidden,
                effects,
                cite: format!("{path}:{}", source[..line_start].matches('\n').count() + 1),
            });
        }
        from = close + 1;
    }
    out
}

/// Go: the body of the local function `name`, braces excluded.
pub fn go_function_body(source: &str, name: &str) -> Option<String> {
    let needle = format!("func {name}(");
    let at = source.find(&needle)?;
    let open = source[at..].find('{')? + at;
    let close = rheo_reason::code_source::matching_brace(source, open)?;
    Some(source[open + 1..close].to_string())
}

/// Every non-hidden command must be named by a test in its package. A hidden
/// command is a maintained refusal, not an organ that needs a witness.
pub fn unwitnessed_commands(commands: &[GoCommand], tests: &[String]) -> Vec<GoCommand> {
    commands
        .iter()
        .filter(|command| {
            !command.hidden
                && !tests.iter().any(|test| {
                    mentions(test, &command.var)
                        || command.effects.iter().any(|effect| mentions(test, effect))
                })
        })
        .cloned()
        .collect()
}

/// The CLI's declared verbs: a usage line `rheo <verb> ...`. A quoted prompt,
/// a `<placeholder>`, or a leading flag is the simple form, not a verb.
pub fn cli_promises(path: &str, source: &str) -> Vec<Promise> {
    let mut out: Vec<Promise> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let text = line.trim_start();
        let Some(rest) = text.strip_prefix("rheo ") else {
            continue;
        };
        let token = rest.split_whitespace().next().unwrap_or("");
        let key = match token {
            "--version" | "-V" => "version",
            "" => continue,
            _ if token.starts_with('-')
                || token.starts_with('<')
                || token.starts_with('"')
                || token.starts_with('\'') =>
            {
                continue;
            }
            _ if token
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch == '-' || ch == '_') =>
            {
                token
            }
            _ => continue,
        };
        out.push(Promise {
            key: key.to_string(),
            kind: "cli",
            cite: format!("{path}:{}", index + 1),
        });
    }
    out
}

/// A CLI entry file: `main.rs` or a `bin/` source. A test fixture's
/// `fn run()` string is a fixture, not a program.
pub fn is_cli_entry(path: &str) -> bool {
    let path = std::path::Path::new(path);
    path.file_name().is_some_and(|name| name == "main.rs")
        || path
            .components()
            .any(|component| component.as_os_str() == "bin")
}

/// The CLI's realized verbs: a top-level `match raw.first()` arm
/// `Some("verb") => ...`. A body that only returns `Err(...)` is a refusal.
pub fn cli_realizations(path: &str, source: &str) -> Vec<Realization> {
    let Some(start) = source.find("fn run()") else {
        return Vec::new();
    };
    let end = source[start + 1..]
        .find("\nfn ")
        .map(|offset| start + 1 + offset)
        .unwrap_or(source.len());
    let body = &source[start..end];
    let lines: Vec<&str> = body.lines().collect();
    let mut out: Vec<Realization> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let text = line.trim_start();
        let Some(rest) = text.strip_prefix("Some(\"") else {
            continue;
        };
        let Some(quote) = rest.find('"') else {
            continue;
        };
        let key = &rest[..quote];
        if key.is_empty() {
            continue;
        }
        // The arm's body runs to the next `Some(` or `_ =>` line.
        let mut arm = String::new();
        for (offset, next) in lines[index..].iter().enumerate() {
            let trimmed = next.trim_start();
            if offset > 0 && (trimmed.starts_with("Some(") || trimmed.starts_with("_ =>")) {
                break;
            }
            arm.push_str(next);
            arm.push('\n');
        }
        let kind =
            if arm.contains("return Err(") && !arm.contains("return Ok(") && !arm.contains("::") {
                "refusal"
            } else {
                "command"
            };
        let base = source[..start].matches('\n').count();
        out.push(Realization {
            key: key.to_string(),
            kind,
            cite: format!("{path}:{}", base + index + 1),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP: &str = r#"Usage:
  rheo "<question>" [--root DIR]          the simple question form
  rheo tool <verb> ...                    read/grep
  rheo ask <source> "<question>" [options]
  rheo -p "<question>" [<source>] [options]
  rheo receipt --ledger <path>
  rheo receipt --assess <FILE>
  rheo help [command]
  rheo --version
"#;

    const DISPATCH: &str = r#"fn run() -> Result<ExitCode, String> {
    match raw.first().map(String::as_str) {
        Some("help") => return help_command(&raw[1..]),
        Some("tool") => return tool::command(&raw[1..]),
        Some("ask") => return ask::ask_command(&raw[1..]),
        Some("receipt") => return receipt::receipt_command(&raw[1..]),
        Some("version") | Some("--version") | Some("-V") => {
            print_version();
            return Ok(ExitCode::SUCCESS);
        }
        Some("old") => {
            return Err("`rheo old` was removed".to_string());
        }
        Some("hidden") => return hidden::command(&raw[1..]),
        _ => {}
    }
    Ok(ExitCode::SUCCESS)
}

fn help_command(args: &[String]) -> Result<ExitCode, String> {
    Ok(ExitCode::SUCCESS)
}
"#;

    #[test]
    fn the_surface_binds_promises_to_realizations() {
        let promises = cli_promises("main.rs", HELP);
        let realizations = cli_realizations("main.rs", DISPATCH);
        let bindings = bind(&promises, &realizations);
        assert!(
            bindings
                .iter()
                .any(|b| matches!(b, Binding::Coherent { key, .. } if key == "tool"))
        );
        assert!(
            bindings
                .iter()
                .any(|b| matches!(b, Binding::Coherent { key, .. } if key == "receipt"))
        );
        assert!(
            !bindings
                .iter()
                .any(|b| matches!(b, Binding::PromisedOnly { .. }))
        );
        let hidden: Vec<&str> = bindings
            .iter()
            .filter_map(|b| match b {
                Binding::Hidden { key, .. } => Some(key.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(hidden, vec!["hidden"]);
    }

    #[test]
    fn a_realization_cite_is_the_file_line_and_only_an_entry_is_a_program() {
        let source = format!("// header\n// header\n{DISPATCH}");
        let realizations = cli_realizations("crates/cli/src/main.rs", &source);
        assert!(
            realizations
                .iter()
                .any(|realization| realization.key == "tool"
                    && realization.cite == "crates/cli/src/main.rs:6"),
            "{realizations:?}"
        );
        assert!(is_cli_entry("crates/cli/src/main.rs"));
        assert!(is_cli_entry("crates/cli/src/bin/rheo.rs"));
        assert!(!is_cli_entry("crates/rheo-code/src/surface.rs"));
    }

    #[test]
    fn the_surface_classes_are_two_citation_receipts() {
        let promises = vec![
            Promise {
                key: "tool".to_string(),
                kind: "command",
                cite: "guide.md:10".to_string(),
            },
            Promise {
                key: "tool".to_string(),
                kind: "command",
                cite: "guide.md:20".to_string(),
            },
            Promise {
                key: "old".to_string(),
                kind: "command",
                cite: "guide.md:30".to_string(),
            },
        ];
        let realizations = vec![
            Realization {
                key: "tool".to_string(),
                kind: "command",
                cite: "main.rs:5".to_string(),
            },
            Realization {
                key: "tool".to_string(),
                kind: "command",
                cite: "main.rs:6".to_string(),
            },
            Realization {
                key: "old".to_string(),
                kind: "refusal",
                cite: "main.rs:9".to_string(),
            },
        ];
        let findings = bind_findings(&promises, &realizations);
        // A repeated promise is one atom with many spans, not a finding.
        assert!(
            !findings
                .iter()
                .any(|finding| finding.class == "duplicate"
                    && finding.left == "guide.md:10"),
            "{findings:?}"
        );
        assert!(
            findings.iter().any(|finding| finding.class == "duplicate"
                && finding.left == "main.rs:5"
                && finding.right == "main.rs:6"),
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.class == "contradicted"
                    && finding.left == "guide.md:30"
                    && finding.right == "main.rs:9"),
            "{findings:?}"
        );
        for finding in &findings {
            assert!(finding.receipt().contains(" vs "), "{finding:?}");
        }
        let inert = inert_findings(
            &[KeyBinding {
                key: "timeout".to_string(),
                target: "missing".to_string(),
                cite: "main.go:10".to_string(),
            }],
            &BTreeSet::new(),
            "main.go",
        );
        assert_eq!(inert.len(), 1, "{inert:?}");
        assert!(inert[0].receipt().contains("main.go:10 vs main.go"));
    }

    #[test]
    fn a_refusal_is_not_a_hidden_command() {
        let promises = cli_promises("main.rs", HELP);
        let realizations = cli_realizations("main.rs", DISPATCH);
        assert!(
            realizations
                .iter()
                .any(|r| r.key == "old" && r.kind == "refusal")
        );
        assert!(
            !bind(&promises, &realizations)
                .iter()
                .any(|b| matches!(b, Binding::Hidden { key, .. } if key == "old"))
        );
    }

    #[test]
    fn a_route_without_a_witness_is_a_gap() {
        let source = r#"
func (rs todosResource) Routes() chi.Router {
    r := chi.NewRouter()
    r.Get("/", rs.List)
    r.Post("/", rs.Create)
    r.Route("/{id}", func(r chi.Router) {
        r.Get("/", rs.Get)
    })
    return r
}
"#;
        let routes = go_routes("todos.go", source);
        assert_eq!(routes.len(), 3);
        assert_eq!(routes[0].method, "GET");
        assert_eq!(routes[0].path, "/");
        assert_eq!(routes[0].handler, "rs.List");
        assert_eq!(routes[0].receiver.as_deref(), Some("rs"));
        assert_eq!(routes[0].receiver_type.as_deref(), Some("todosResource"));
        assert_eq!(routes[0].router_method.as_deref(), Some("Routes"));
        assert_eq!(routes[0].prefix, "");
        assert_eq!(routes[2].prefix, "/{id}");
        assert_eq!(unwitnessed_routes(&routes, &[]).len(), 3);
        let tests = vec![
            "func TestList(t *testing.T) { var rs todosResource; rs.List(nil, nil) }".to_string(),
        ];
        assert_eq!(unwitnessed_routes(&routes, &tests).len(), 2);
    }

    #[test]
    fn a_stub_route_is_not_a_status_promise() {
        let source = r#"
const app = new Hono()
app.get('/stub', (c) => c.text('not implemented', 501))
app.get('/missing', (c) => c.text('no', 404))
export default app
"#;
        let routes = ts_routes("index.ts", source);
        assert_eq!(routes.len(), 2);
        assert_eq!(routes[0].expectation, "stub");
        assert_eq!(routes[1].expectation, "404");
    }

    #[test]
    fn a_config_default_and_a_runtime_default_must_agree() {
        let source = r#"
const defaultConfig = `# show all files
all: false
width: 80
`

func init() {
    viper.SetDefault("all", true)
    viper.SetDefault("width", 80)
}
"#;
        let disagreements = go_config_disagreements("main.go", source);
        assert_eq!(disagreements.len(), 1);
        assert_eq!(disagreements[0].key, "all");
        assert_eq!(disagreements[0].document, "false");
        assert_eq!(disagreements[0].runtime, "true");
    }

    #[test]
    fn a_forwarder_chain_is_a_redundant_morphology() {
        let source = r#"
func x(v int) int { return v * 2 }
func f0(v int) int { return f1(v) }
func f1(v int) int { return f2(v) }
func f2(v int) int { return x(v) }
func Total(v int) int { return f0(v) }
"#;
        let forwarders = go_forwarders("main.go", source);
        assert_eq!(forwarders.len(), 3);
        assert_eq!(forwarders[0].name, "f0");
        assert_eq!(forwarders[0].callee, "f1");
        // A reordered or extra argument is not a forwarder.
        let reordered = source.replace("return f1(v)", "return f1(1)");
        assert_eq!(go_forwarders("main.go", &reordered).len(), 2);
    }

    #[test]
    fn a_command_without_a_witness_is_a_gap() {
        let source = r#"
var rootCmd = &cobra.Command{
    Use: "app",
}
var configCmd = &cobra.Command{
    Use: "config",
}
var manCmd = &cobra.Command{
    Use: "man",
    Hidden: true,
}
"#;
        let commands = go_commands("main.go", source);
        assert_eq!(commands.len(), 3);
        assert!(commands.iter().any(|c| c.var == "configCmd" && !c.hidden));
        assert!(commands.iter().any(|c| c.var == "manCmd" && c.hidden));
        let tests = vec!["func TestRoot(t *testing.T) { rootCmd.ParseFlags(nil) }".to_string()];
        let gaps = unwitnessed_commands(&commands, &tests);
        assert_eq!(gaps.len(), 1);
        assert_eq!(gaps[0].var, "configCmd");
        assert_eq!(gaps[0].cite, "main.go:5");
    }

    #[test]
    fn a_command_effect_is_a_witness() {
        let source = r#"
var configCmd = &cobra.Command{
    Use: "config",
    RunE: func(*cobra.Command, []string) error {
        return ensureConfigFile()
    },
}
"#;
        let commands = go_commands("main.go", source);
        assert_eq!(commands.len(), 1);
        assert!(commands[0].effects.iter().any(|e| e == "ensureConfigFile"));
        let tests = vec!["func TestConfig(t *testing.T) { ensureConfigFile() }".to_string()];
        assert!(unwitnessed_commands(&commands, &tests).is_empty());
    }

    #[test]
    fn a_binding_to_an_undefined_flag_is_inert() {
        let source = r#"
func init() {
    rootCmd.Flags().BoolVarP(&known, "known", "k", false, "")
    _ = viper.BindPFlag("known", rootCmd.Flags().Lookup("known"))
    _ = viper.BindPFlag("debug", rootCmd.Flags().Lookup("debug"))
}
"#;
        let declared = go_flag_names(source);
        assert!(declared.contains("known"));
        let bindings = go_bindings("main.go", source);
        assert_eq!(bindings.len(), 2);
        let inert = inert(&bindings, &declared);
        assert_eq!(inert.len(), 1);
        assert_eq!(inert[0].key, "debug");
        assert_eq!(inert[0].target, "debug");
        assert_eq!(inert[0].cite, "main.go:5");
    }

    #[test]
    fn a_viper_binding_names_the_commands_flag() {
        let source = r#"viper.BindPFlag("token", analyzeOrgCmd.Flags().Lookup("token"))"#;
        let bindings = viper_flag_bindings("cmd/analyzeRepo.go", source);
        assert_eq!(bindings.len(), 1);
        assert_eq!(bindings[0].key, "token");
        assert_eq!(bindings[0].command, "analyzeOrgCmd");
        assert_eq!(bindings[0].flag, "token");
    }

    #[test]
    fn a_const_flag_name_is_resolved_to_its_literal() {
        let source = r#"
package main

const flagName = "attach"

func AddFlag(f *Flag) {
    f.Flags().StringArrayVar(&f.values, flagName, nil, "attach")
    f.flag = f.Flags().Lookup(flagName)
}
"#;
        let sites = go_call_sites("flags.go", source);
        let lookup = sites
            .iter()
            .find(|site| site.name == "Lookup")
            .expect("lookup");
        assert_eq!(lookup.literal, Some((0, "attach".to_string())));
        let define = sites
            .iter()
            .find(|site| site.name == "StringArrayVar")
            .expect("definition");
        assert_eq!(define.literal, Some((1, "attach".to_string())));
    }

    #[test]
    fn a_reassigned_name_is_ambiguous_and_not_resolved() {
        let source = r#"
package main

func f() {
    name := "one"
    name = "two"
    _ = flags.Lookup(name)
}
"#;
        let sites = go_call_sites("main.go", source);
        let lookup = sites
            .iter()
            .find(|site| site.name == "Lookup")
            .expect("lookup");
        assert_eq!(lookup.literal, None);
    }

    #[test]
    fn a_promised_verb_with_no_arm_is_promised_only() {
        let promises = vec![Promise {
            key: "ghost".to_string(),
            kind: "cli",
            cite: "main.rs:1".to_string(),
        }];
        let bindings = bind(&promises, &[]);
        assert!(matches!(&bindings[0], Binding::PromisedOnly { key, .. } if key == "ghost"));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VerbClass {
    Read,
    Write,
    Add,
    Remove,
    Predicate,
    Reduce,
}

impl VerbClass {
    fn name(self) -> &'static str {
        match self {
            VerbClass::Read => "read",
            VerbClass::Write => "write",
            VerbClass::Add => "add",
            VerbClass::Remove => "remove",
            VerbClass::Predicate => "predicate",
            VerbClass::Reduce => "reduce",
        }
    }
}

fn promise_class(name: &str) -> Option<VerbClass> {
    match name.split('_').next().unwrap_or(name) {
        "get" | "read" | "fetch" | "load" | "lookup" | "find" | "first" => Some(VerbClass::Read),
        "set" | "write" | "update" | "store" | "put" => Some(VerbClass::Write),
        "add" | "push" | "insert" | "append" => Some(VerbClass::Add),
        "remove" | "delete" | "drop" | "pop" => Some(VerbClass::Remove),
        "is" | "has" | "can" | "should" => Some(VerbClass::Predicate),
        "sum" | "total" | "count" | "len" | "length" | "average" | "mean" => {
            Some(VerbClass::Reduce)
        }
        _ => None,
    }
}

fn effect_class(sentence: &str, params: &[String]) -> VerbClass {
    let lower = sentence.to_lowercase();
    let cue = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    let target = lower
        .split(" to ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("")
        .trim_matches('`');
    if cue(&["appends", "pushes", "inserts", "adds"]) {
        // An add to a parameter is a state; an add to a local accumulator is a
        // reduce (`sum += value` is not `items.push`).
        if params.iter().any(|param| param == target) {
            VerbClass::Add
        } else {
            VerbClass::Reduce
        }
    } else if cue(&["removes", "deletes", "drops", "pops"]) {
        VerbClass::Remove
    } else if cue(&["sets ", "writes", "updates", "stores"]) {
        VerbClass::Write
    } else {
        VerbClass::Read
    }
}

/// A public Rust function's name verb is its promise; the body explanation is
/// its realization. A mismatch is a two-citation `contradicted` receipt: the
/// declaration line and the first body line.
pub fn rust_verb_surface(path: &str, source: &str) -> Vec<SurfaceFinding> {
    let mut out = Vec::new();
    for name in crate::code_reader::function_names(crate::code_reader::Language::Rust, source) {
        let bare = name
            .rsplit(['.', ':'])
            .next()
            .unwrap_or(name.as_str())
            .trim();
        let Some(slice) = rheo_reason::adapter::function_slice(source, &name) else {
            continue;
        };
        let at = source.find(slice).unwrap_or(0);
        let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
        let prefix = &source[line_start..at];
        if !prefix.trim_start().starts_with("pub") {
            continue;
        }
        let Some(promise) = promise_class(bare) else {
            continue;
        };
        let Ok(sentence) = rheo_rust::code_prose::explain_function(slice) else {
            continue;
        };
        let params: Vec<String> = slice
            .split_once('(')
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(params, _)| {
                params
                    .split(',')
                    .filter_map(|param| param.split(':').next())
                    .map(|name| {
                        name.trim()
                            .trim_start_matches("&mut ")
                            .trim_start_matches('&')
                            .trim_matches('`')
                            .to_string()
                    })
                    .filter(|name| !name.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let effect = effect_class(&sentence, &params);
        let coherent = match promise {
            VerbClass::Read | VerbClass::Predicate | VerbClass::Reduce => {
                matches!(effect, VerbClass::Read | VerbClass::Reduce)
            }
            VerbClass::Add => effect == VerbClass::Add,
            VerbClass::Remove => effect == VerbClass::Remove,
            VerbClass::Write => effect == VerbClass::Write,
        };
        if coherent {
            continue;
        }
        let line = source[..at].matches('\n').count() + 1;
        let open = slice.find('{').unwrap_or(0);
        let body_line = line + slice[..open].matches('\n').count() + 1;
        out.push(SurfaceFinding {
            class: "contradicted",
            left: format!("{path}:{line}"),
            right: format!("{path}:{body_line}"),
            detail: format!(
                "`{bare}` promises `{}`; the body is {}",
                promise.name(),
                effect.name()
            ),
        });
    }
    out
}

#[cfg(test)]
mod rust_verb_tests {
    use super::rust_verb_surface;

    #[test]
    fn a_public_function_verb_and_body_are_two_citations() {
        let source = "pub fn add_item(items: &mut Vec<i64>, item: i64) -> usize {\n    items.len()\n}\n";
        let findings = rust_verb_surface("lib.rs", source);
        assert_eq!(findings.len(), 1, "{findings:?}");
        let finding = &findings[0];
        assert_eq!(finding.class, "contradicted");
        assert_eq!(finding.left, "lib.rs:1");
        assert_eq!(finding.right, "lib.rs:2");
        assert!(finding.detail.contains("add"), "{}", finding.detail);
        assert!(finding.receipt().contains("lib.rs:1"));
        assert!(finding.receipt().contains("lib.rs:2"));
    }

    #[test]
    fn a_coherent_verb_and_body_have_no_finding() {
        let source = "pub fn get_total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
        assert!(rust_verb_surface("lib.rs", source).is_empty());
    }
}
