//! The hard prompt bank's committed rows, as a test.
//!
//! `scripts/prompt-bank.sh` exercises the live service; this file exercises the
//! same decisions through `rheo_host::Host` and `rheo_host::form`, so a
//! regression fails `cargo test` even when no service is running. The real
//! library is required under `RHEO_REQUIRE_INPUTS=1`; otherwise a missing corpus
//! skips, as every gold test does.

use rheo_host::{Host, HostOptions};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn host() -> Host {
    let temp = std::env::temp_dir().join(format!("rheo-prompt-bank-{}", std::process::id()));
    std::fs::create_dir_all(&temp).expect("temp root");
    Host::new(HostOptions {
        root: temp,
        cache_dir: rheo_host::default_cache_dir(),
        pdf_script: root().join("scripts/pdf-to-text.sh"),
        library: true,
    })
}

fn missing(what: &str) {
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("{what} is missing (strict gate)");
    }
    eprintln!("skip: {what} is missing");
}

fn plan(prompt: &str) -> Result<Vec<rheo_host::PlanStep>, String> {
    host().plan(prompt).map(|report| report.steps)
}

#[test]
fn code_pass_rows_still_plan() {
    let cases = [
        ("make a web server in Rust", "src/main.rs"),
        (
            "make a web server in Rust that serves a page saying 'hello cats' in an html page",
            "hello.html",
        ),
        (
            "make a function called bob() that returns 'hello cats!' in Rust",
            "fn bob()",
        ),
        ("make a shell script that loops over files", "for "),
        ("make an HTML page with a form that submits a name", "<form"),
        ("make a program in Go that reads a file", "os.Open"),
        (
            "make a command line tool in Go that prints 'hi'",
            "fmt.Println(\"hi\")",
        ),
        (
            "make a web server in Rust that creates a handler function called handle_hello() that returns 'hello'",
            "fn handle_hello()",
        ),
    ];
    for (prompt, needle) in cases {
        if prompt.contains("called") && !has_rust_analyzer() {
            missing("rust-analyzer");
            continue;
        }
        let steps = match plan(prompt) {
            Ok(steps) => steps,
            Err(error) if error.contains("no source document") => {
                missing("the Rust book");
                return;
            }
            Err(error) => panic!("{prompt}: {error}"),
        };
        let all = steps
            .iter()
            .map(|step| step.command.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains(needle), "{prompt}: no `{needle}` in {all}");
    }
}

#[test]
fn code_refusals_stay_refusals() {
    for (prompt, needle) in [
        ("make a Python script", "no source document"),
        ("make a web server", "no source document"),
    ] {
        match plan(prompt) {
            Ok(steps) => panic!("{prompt} planned {} steps instead of refusing", steps.len()),
            Err(error) => assert!(
                error.contains(needle) || error.contains("no code example"),
                "{prompt}: {error}"
            ),
        }
    }
}

#[test]
fn literature_pass_rows_still_select() {
    let Some((name, text)) = rumi() else {
        missing("the Rumi book");
        return;
    };
    assert!(
        rheo_host::form::attests(&name, "poem"),
        "{name} should attest poem"
    );
    assert!(
        rheo_host::form::attests(&name, "story"),
        "{name} should attest story"
    );

    let (title, body) =
        rheo_host::form::select(&text, &["parrot".to_string(), "grocer".to_string()])
            .expect("the parrot story");
    assert_eq!(title, "The Parrot and the Grocer");
    assert!(body.contains("parrot"), "{body}");

    let (title, _) = rheo_host::form::select(&text, &["love".to_string()]).expect("a love story");
    assert!(!title.is_empty());

    assert!(
        rheo_host::form::select(&text, &["quantum".to_string()]).is_none(),
        "an unattested topic abstains"
    );

    // The request parser, not a form list.
    let request = rheo_host::form::request("tell me the story of the parrot and the grocer")
        .expect("a form request");
    assert_eq!(request.form, "story");
    assert_eq!(request.subject, vec!["parrot", "grocer"]);
}

#[test]
fn bun_json_prompts_plan_a_json_response() {
    for prompt in [
        "make a program in Bun that serves JSON",
        "make a program in Bun that uses Bun.serve to return JSON",
    ] {
        let steps = match plan(prompt) {
            Ok(steps) => steps,
            Err(error) if error.contains("no source document") => {
                missing("the Bun book");
                continue;
            }
            Err(error) => panic!("{prompt}: {error}"),
        };
        let all = steps
            .iter()
            .map(|step| step.command.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(all.contains("Bun.serve"), "{prompt}: {all}");
        assert!(all.contains("JSON.stringify"), "{prompt}: {all}");
        assert!(all.contains("application/json"), "{prompt}: {all}");
    }
}

#[test]
fn a_table_page_uses_the_book_that_attests_table_markup() {
    match plan("make an HTML page with a table") {
        Ok(steps) => {
            let all = steps
                .iter()
                .map(|step| step.command.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(all.contains("<table"), "{all}");
            assert!(all.contains("</table>"), "{all}");
        }
        Err(error) if error.contains("no source document") || error.contains("no code example") => {
            missing("an HTML5 book with table markup");
        }
        Err(error) => panic!("{error}"),
    }
}

fn has_rust_analyzer() -> bool {
    std::process::Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .is_ok()
}

fn rumi() -> Option<(String, String)> {
    let entries = rheo_library::enumerate().ok()?;
    for entry in entries {
        for doc in entry.docs {
            if doc.is_text && doc.relpath.to_ascii_lowercase().contains("rumi") {
                let text = std::fs::read_to_string(&doc.text_path).ok()?;
                return Some((doc.relpath.to_ascii_lowercase(), text));
            }
        }
    }
    None
}
