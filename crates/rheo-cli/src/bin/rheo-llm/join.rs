//! Cross-domain join command: document quantities ↔ Rust constants.
//!
//! The join law lives in `rheo_simplify::join`; this is the CLI wrapper.

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str =
    "usage: rheo-llm join <document> --constants <file.rs> --map <file.tsv> [--json]

A quantity in the document is joined to a Rust constant through the declared
map. The map is `term<TAB>SYMBOL`, one per line; an unmapped term refuses.
Exit: 0 agree, 1 missing/refused, 2 contradiction.";

pub(crate) fn join_command(args: &[String]) -> Result<ExitCode, String> {
    let mut doc: Option<String> = None;
    let mut constants: Option<String> = None;
    let mut map_path: Option<String> = None;
    let mut json_mode = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            "--constants" => {
                constants = args.get(index + 1).cloned();
                index += 2;
            }
            "--map" => {
                map_path = args.get(index + 1).cloned();
                index += 2;
            }
            "--json" => {
                json_mode = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if doc.is_some() {
                    return Err("`join` accepts one document".to_string());
                }
                doc = Some(value.to_string());
                index += 1;
            }
        }
    }
    let doc = doc.ok_or_else(|| "`join` requires a document".to_string())?;
    let constants =
        constants.ok_or_else(|| "`join` requires `--constants <file.rs>`".to_string())?;
    let map_path = map_path.ok_or_else(|| "`join` requires `--map <file.tsv>`".to_string())?;

    let (report, _text, _source) = rheo_simplify::join::join_files(
        Path::new(&doc),
        Path::new(&constants),
        Path::new(&map_path),
    )?;
    let exit = report.exit_code();
    if json_mode {
        let value = report.to_json(&doc, &constants, &map_path);
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
        );
    } else {
        print!("{}", report.format_text(&doc, &constants));
    }
    Ok(ExitCode::from(exit))
}
