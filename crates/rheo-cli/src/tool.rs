//! `rheo tool` — the simple CLI face over the shared harness catalog.
//!
//! The wire form (`{"tool": ...}`) stays a machine contract; a person types a
//! verb. Every verb lowers to the same `ask` path, so there is one executor.

use serde_json::json;
use std::io::Read;
use std::process::ExitCode;

pub(crate) fn command(args: &[String]) -> Result<ExitCode, String> {
    let Some(verb) = args.first().map(String::as_str) else {
        print_help();
        return Ok(ExitCode::SUCCESS);
    };
    if matches!(verb, "-h" | "--help") {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    let (root, json_out, rest) = common_flags(&args[1..]);
    let prompt = match verb {
        "read" => {
            let path = required(rest.first(), "read <path>")?;
            json!({"tool":"read","arguments":{"filePath":path}}).to_string()
        }
        "grep" => {
            let pattern = required(rest.first(), "grep <pattern> [path]")?;
            let mut arguments = json!({"pattern": pattern});
            if let Some(path) = rest.get(1) {
                arguments["path"] = json!(path);
            }
            json!({"tool":"grep","arguments":arguments}).to_string()
        }
        "glob" => {
            let pattern = required(rest.first(), "glob <pattern>")?;
            json!({"tool":"glob","arguments":{"pattern":pattern}}).to_string()
        }
        "plan" => {
            let url = required(rest.first(), "plan <url> [--query text]")?;
            let mut lookup = json!({"url": url});
            if let Some(query) = flag(&rest, "--query") {
                lookup["query"] = json!(query);
            }
            json!({"lookup": lookup}).to_string()
        }
        "replace" => {
            let find = required(rest.first(), "replace <old> <new> --in <path>")?;
            let replace = required(rest.get(1), "replace <old> <new> --in <path>")?;
            let path =
                flag(&rest, "--in").ok_or_else(|| "`replace` needs `--in <path>`".to_string())?;
            if find.contains('"') || replace.contains('"') {
                return Err("`replace` values may not contain a double quote".to_string());
            }
            format!("replace \"{find}\" with \"{replace}\" in {path}")
        }
        "download" => {
            let url = required(rest.first(), "download <url> --to <path>")?;
            let path =
                flag(&rest, "--to").ok_or_else(|| "`download` needs `--to <path>`".to_string())?;
            let content = match flag(&rest, "--content") {
                Some(content) => content,
                None => {
                    let mut content = String::new();
                    std::io::stdin()
                        .read_to_string(&mut content)
                        .map_err(|error| format!("stdin: {error}"))?;
                    content
                }
            };
            json!({"tool":"download","arguments":{"url":url,"filePath":path,"content":content}})
                .to_string()
        }
        "fetch" => {
            let url = required(rest.first(), "fetch <url>")?;
            json!({"tool":"webfetch","arguments":{"url":url}}).to_string()
        }
        "search" => {
            let query = required(rest.first(), "search <query>")?;
            json!({"tool":"websearch","arguments":{"query":query}}).to_string()
        }
        other => {
            return Err(format!(
                "unknown tool `{other}`; use read, grep, glob, plan, replace, download, fetch, search"
            ));
        }
    };
    let mut ask = vec!["--root".to_string(), root];
    if json_out {
        ask.push("--json".to_string());
    }
    if rest
        .iter()
        .any(|arg| arg == "--write" || arg == "--yes" || arg == "-y")
    {
        ask.push("--write".to_string());
    }
    ask.push(prompt);
    crate::ask::ask_command(&ask)
}

/// Split global flags from verb flags. `--root` defaults to the current
/// directory; `--json` is the machine answer.
fn common_flags(args: &[String]) -> (String, bool, Vec<String>) {
    let mut root = ".".to_string();
    let mut json = false;
    let mut rest = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            value if value.starts_with("--root=") => {
                root = value["--root=".len()..].to_string();
                index += 1;
            }
            "--root" => {
                if let Some(value) = args.get(index + 1) {
                    root = value.clone();
                }
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            value => {
                rest.push(value.to_string());
                index += 1;
            }
        }
    }
    (root, json, rest)
}

fn flag(args: &[String], name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    for (index, arg) in args.iter().enumerate() {
        if let Some(value) = arg.strip_prefix(&prefix) {
            return Some(value.to_string());
        }
        if arg == name {
            return args.get(index + 1).cloned();
        }
    }
    None
}

fn required(value: Option<&String>, usage: &str) -> Result<String, String> {
    value
        .cloned()
        .ok_or_else(|| format!("usage: rheo tool {usage}"))
}

fn print_help() {
    print!(
        r#"usage: rheo tool <verb> [args] [--root DIR] [--json]

  read <path>                     read a file (or list a directory)
  grep <pattern> [path]           literal search under the root
  glob <pattern>                  match paths under the root
  plan <url> [--query TEXT]       print the read-only lookup plan
  replace <old> <new> --in <path> [--write]
  download <url> --to <path> [--content TEXT]
  fetch <url>                     the agent's webfetch call
  search <query>                  the agent's websearch call

  The command is preview-first: replace and download write only with --write.
  `download` reads the fetched bytes from stdin unless --content is given.
"#
    );
}
