//! CLI surface: wrapper, help, version, PDF delegation, and input guards.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const FAKE_PDF: &str = r#"#!/usr/bin/env bash
set -euo pipefail
out=""
while (($#)); do
    case "$1" in
        --output) out=$2; shift 2 ;;
        --first|--last|--engine|--dpi|--lang|--psm) shift 2 ;;
        *) shift ;;
    esac
done
[[ -n $out ]] || { echo "fake pdf: no output" >&2; exit 2; }
printf '\f=== page 1 ===\nHello PDF\n' > "$out"
echo "engine=text pages=1..1 dpi=300 output=$out bytes=18 elapsed=0s"
"#;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-cli-{name}-{}", std::process::id()))
}

fn fake_pdf(root: &Path) -> PathBuf {
    let path = root.join("fake-pdf.sh");
    fs::write(&path, FAKE_PDF).expect("fake pdf script");
    path
}

#[test]
fn sandbox_policy_is_explicit() {
    let root = root()
        .join("tmpagent")
        .join(format!("sandbox-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("sandbox root");

    let run = |extra: &[&str]| {
        let mut command = Command::new(binary());
        command.args(["-p", "run true", "--root"]).arg(&root).args([
            "--json",
            "--yes",
            "--no-verify",
        ]);
        command.args(extra);
        command.output().expect("sandbox command")
    };

    let default = run(&[]);
    assert_eq!(default.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&default.stdout);
    assert!(stdout.contains("\"sandbox\":\"bwrap\""), "{stdout}");

    let unsandboxed = run(&["--allow-unsandboxed"]);
    assert_eq!(unsandboxed.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&unsandboxed.stdout);
    assert!(stdout.contains("\"sandbox\":\"none\""), "{stdout}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn suggest_subcommand_is_removed_in_favor_of_the_flag() {
    let output = Command::new(binary())
        .arg("suggest")
        .output()
        .expect("suggest");
    assert_ne!(output.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("removed"), "{stderr}");
    assert!(stderr.contains("--suggest"), "{stderr}");
}

#[test]
fn wrapper_honors_rheo_llm_bin() {
    // The repository wrapper was removed in the LDE rename; the env-var
    // contract is tested with a hermetic wrapper, not a stale root file.
    let dir = temp("wrapper");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("wrapper dir");
    let wrapper = dir.join("rheo-llm");
    fs::write(
        &wrapper,
        "#!/usr/bin/env bash\nexec \"${RHEO_LLM_BIN:?}\" \"$@\"\n",
    )
    .expect("wrapper");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&wrapper).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&wrapper, permissions).expect("chmod");
    }
    let output = Command::new(&wrapper)
        .env("RHEO_LLM_BIN", binary())
        .arg("--version")
        .output()
        .expect("wrapper");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "rheo 0.1.0");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_pdf_argument_routes_to_ask_and_extracts() {
    let dir = temp("suggestion");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("suggestion temp");
    let input = dir.join("book.pdf");
    fs::write(&input, b"not a real pdf").expect("book pdf");
    let script = fake_pdf(&dir);
    let output = Command::new(binary())
        .arg(&input)
        .args(["-p", "Hello PDF"])
        .env("RHEO_PDF_SCRIPT", &script)
        .env("RHEO_READ_BIN", "/bin/true")
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .output()
        .expect("pdf input");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("extracting:"), "{stderr}");
    assert!(!stderr.contains("use `rheo pdf"), "{stderr}");
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_prompt_can_name_its_document() {
    let dir = temp("prompt-doc");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("prompt doc temp");
    let input = dir.join("book.pdf");
    fs::write(&input, b"not a real pdf").expect("book pdf");
    let script = fake_pdf(&dir);
    for (index, prompt) in [
        format!("{} who is hello?", input.display()),
        format!("who is hello? Use the file: {}", input.display()),
    ]
    .into_iter()
    .enumerate()
    {
        let output = Command::new(binary())
            .args(["-p", &prompt])
            .env("RHEO_PDF_SCRIPT", &script)
            .env("RHEO_READ_BIN", "/bin/true")
            .env("XDG_CACHE_HOME", dir.join(format!("cache-{index}")))
            .output()
            .expect("prompt document");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("extracting:"), "{stderr}");
        assert_eq!(output.status.code(), Some(0), "{stderr}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn global_library_add_ls_ask_and_rm() {
    let dir = temp("library");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("library temp");
    let lib = dir.join("lib");
    let pdf = dir.join("bash.pdf");
    let txt = dir.join("rust.txt");
    fs::write(&pdf, b"not a real pdf").expect("pdf");
    fs::write(
        &txt,
        "=== page 1 ===\nOwnership is a set of rules that govern memory in Rust.\n",
    )
    .expect("txt");
    let script = fake_pdf(&dir);

    // 1. Add a PDF (extracts once) and a text file.
    let add_pdf = Command::new(binary())
        .arg("add")
        .arg(&pdf)
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_PDF_SCRIPT", &script)
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .output()
        .expect("add pdf");
    assert_eq!(
        add_pdf.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&add_pdf.stderr)
    );
    assert!(lib.join("bash.txt").is_file());

    let add_txt = Command::new(binary())
        .arg("add")
        .arg(&txt)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("add txt");
    assert_eq!(add_txt.status.code(), Some(0));
    assert!(lib.join("rust.txt").is_file());

    // 2. `ls` lists both books.
    let ls = Command::new(binary())
        .arg("ls")
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("ls");
    let ls_out = String::from_utf8_lossy(&ls.stdout);
    assert_eq!(ls.status.code(), Some(0));
    assert!(
        ls_out.contains("bash.txt") && ls_out.contains("rust.txt"),
        "{ls_out}"
    );

    // 3. `rheo -p "..."` with no file picks the matching library book.
    let ask_rust = Command::new(binary())
        .args(["-p", "What is ownership in Rust?"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask library");
    let stderr = String::from_utf8_lossy(&ask_rust.stderr);
    assert_eq!(ask_rust.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("library: rust.txt"), "{stderr}");

    // 3b. `--quiet` suppresses the library attribution on stderr.
    let quiet = Command::new(binary())
        .args(["-p", "What is ownership in Rust?", "--quiet"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask library quiet");
    let quiet_err = String::from_utf8_lossy(&quiet.stderr);
    assert_eq!(quiet.status.code(), Some(0), "{quiet_err}");
    assert!(!quiet_err.contains("library:"), "{quiet_err}");

    // 3c. `--explain` lists the ranked candidates with scores.
    let explain = Command::new(binary())
        .args(["-p", "What is ownership in Rust?", "--explain"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask library explain");
    let explain_err = String::from_utf8_lossy(&explain.stderr);
    assert_eq!(explain.status.code(), Some(0), "{explain_err}");
    assert!(explain_err.contains(" 1. "), "{explain_err}");

    // 3d. A library-resolved JSON envelope names the entry: the CLI sets
    // RHEO_LIBRARY_ENTRY for the reader.
    let reader = dir.join("fake-reader.sh");
    fs::write(
        &reader,
        "#!/bin/sh\nprintf '{\"source\":{\"kind\":\"%s\",\"entry\":\"%s\"}}\\n' \"${RHEO_LIBRARY_ENTRY:+library}\" \"${RHEO_LIBRARY_ENTRY:-none}\"\n",
    )
    .expect("fake reader");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&reader).expect("meta").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&reader, perms).expect("chmod");
    }
    let basis = Command::new(binary())
        .args(["-p", "What is ownership in Rust?", "--json"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_READ_BIN", &reader)
        .output()
        .expect("ask library basis");
    let basis_out = String::from_utf8_lossy(&basis.stdout);
    assert_eq!(basis.status.code(), Some(0), "{basis_out}");
    assert!(basis_out.contains("\"kind\":\"library\""), "{basis_out}");
    assert!(basis_out.contains("rust.txt"), "{basis_out}");

    // 4. `rm` removes by stem.
    let rm = Command::new(binary())
        .args(["rm", "bash"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("rm");
    assert_eq!(rm.status.code(), Some(0));
    assert!(!lib.join("bash.txt").exists());
    assert!(lib.join("rust.txt").is_file());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_plugin_plans_sequences_without_a_flag() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-mode-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("agent root");
    let lib = dir.join("lib");
    let prompt =
        "create a folder called test and create a file named hello.txt with the text \"world\"";

    // Bare invocation: the plugin detects the action; no --agent flag.
    let aborted = Command::new(binary())
        .args(["-p", prompt, "--root"])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent abort");
    let stdout = String::from_utf8_lossy(&aborted.stdout);
    assert_eq!(aborted.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("plan:"), "{stdout}");
    assert!(stdout.contains("1. mkdir -p -- test"), "{stdout}");
    assert!(
        stdout.contains("printf '%s\\n' 'world' > hello.txt"),
        "{stdout}"
    );
    assert!(stdout.contains("aborted: no commands executed"), "{stdout}");
    assert!(!dir.join("test").exists());
    assert!(!dir.join("hello.txt").exists());

    // Explicit `ask`: same plugin path, confirmed execution.
    let confirmed = Command::new(binary())
        .args(["ask", "-p", prompt, "--yes", "--root"])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent confirm");
    let stdout = String::from_utf8_lossy(&confirmed.stdout);
    assert_eq!(confirmed.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("verify dir test: ok"), "{stdout}");
    assert!(
        stdout.contains("verify file hello.txt (content): ok"),
        "{stdout}"
    );
    assert!(dir.join("test").is_dir());
    assert_eq!(
        fs::read_to_string(dir.join("hello.txt"))
            .expect("hello.txt")
            .trim(),
        "world"
    );

    // Path traversal refuses before confirmation.
    let escaped = Command::new(binary())
        .args(["ask", "--yes", "--root"])
        .arg(&dir)
        .args(["-p", "create a file named ../escape.txt"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent escape");
    assert_eq!(escaped.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&escaped.stderr).contains("escapes workspace root"));

    // Command `--help`/`man` lookup now comes from the merged agent plugin:
    // `run ls sorted by name` resolves `--sort=name`; an unattested modifier refuses.
    let ls_ok = Command::new(binary())
        .args(["-p", "run ls sorted by name", "--yes", "--root"])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent ls");
    let ls_out = String::from_utf8_lossy(&ls_ok.stdout);
    assert_eq!(ls_ok.status.code(), Some(0), "{ls_out}");
    assert!(ls_out.contains("1. ls --sort=name"), "{ls_out}");
    assert!(ls_out.contains("hello.txt"), "{ls_out}");

    // An unattested modifier is not a hard error: BashHelp lists the closest
    // options from the command's own help, and never invents a flag.
    let ls_bad = Command::new(binary())
        .args(["-p", "run ls sorted by unicorn", "--root"])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent ls bad");
    let ls_bad_out = String::from_utf8_lossy(&ls_bad.stdout);
    let ls_bad_err = String::from_utf8_lossy(&ls_bad.stderr);
    assert_eq!(ls_bad.status.code(), Some(0), "{ls_bad_out}{ls_bad_err}");
    assert!(ls_bad_out.contains("ls "), "{ls_bad_out}{ls_bad_err}");
    assert!(!ls_bad_err.contains("no attested flag"), "{ls_bad_err}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_rewrites_code_example_output() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-output-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let lib = dir.join("lib");
    fs::create_dir_all(&lib).expect("agent code output lib");
    fs::write(
        lib.join("rust.md"),
        "Filename: Cargo.toml\n[package]\nname = \"guessing_game\"\nListing 2-1: Cargo manifest\n\nFilename: main.rs\nfn main() {\nprintln!(\"Hello, world!\");\n}\nListing 1-1: A program that prints Hello, world!\n$ rustc main.rs\n$ ./main\n",
    )
    .expect("rust example");
    let output = Command::new(binary())
        .args([
            "-p",
            "How do I make a hello world rust file that says hello cat?",
            "--root",
        ])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent code output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("main.rs"), "{stdout}{stderr}");
    assert!(
        stdout.contains("println!(\"hello cat\");"),
        "{stdout}{stderr}"
    );
    assert!(!stdout.contains("Cargo.toml"), "{stdout}{stderr}");
    assert!(stdout.contains("aborted: no commands executed"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_plans_from_a_library_code_example() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let lib = dir.join("lib");
    fs::create_dir_all(&lib).expect("agent code lib");
    fs::write(
        lib.join("rust.md"),
        "Filename: main.rs\nfn main() {\nprintln!(\"Hello, world!\");\n}\nListing 1-1: A program that prints Hello, world!\n$ rustc main.rs\n$ ./main\n",
    )
    .expect("rust example");
    let output = Command::new(binary())
        .args(["-p", "How do I make a hello world rust file?", "--root"])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent code example");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("main.rs"), "{stdout}{stderr}");
    assert!(stdout.contains("Hello, world!"), "{stdout}{stderr}");
    assert!(stdout.contains("rustc main.rs"), "{stdout}{stderr}");
    assert!(stdout.contains("aborted: no commands executed"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_plans_a_go_code_example() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-go-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let lib = dir.join("lib");
    fs::create_dir_all(&lib).expect("agent code lib");
    fs::write(
        lib.join("go.md"),
        "1.1. Hello, World\ngopl.io/ch1/helloworld\n\npackage main\nimport \"fmt\"\nfunc main() {\nfmt.Println(\"Hello, world\")\n}\n$ go run helloworld.go\n",
    )
    .expect("go example");
    let output = Command::new(binary())
        .args([
            "-p",
            "How do I make a hello world output program in Go?",
            "--root",
        ])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent go example");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("helloworld.go"), "{stdout}{stderr}");
    assert!(stdout.contains("package main"), "{stdout}{stderr}");
    assert!(stdout.contains("go run helloworld.go"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_plans_a_bun_code_example() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-bun-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let lib = dir.join("lib");
    fs::create_dir_all(&lib).expect("agent code lib");
    fs::write(
        lib.join("bun.md"),
        "Create a new TypeScript file named index.ts:\ntouch index.ts\n\nOpen the file and add the following code:\nconst message: string = \"Hello, Bun!\";\nconsole.log(message);\n\nbun index.ts\n",
    )
    .expect("bun example");
    let output = Command::new(binary())
        .args([
            "-p",
            "How do I make a hello world output program in Bun?",
            "--root",
        ])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("agent bun example");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("index.ts"), "{stdout}{stderr}");
    assert!(stdout.contains("console.log(message)"), "{stdout}{stderr}");
    assert!(stdout.contains("bun index.ts"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_code_request_without_a_document_refuses_helpfully() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-none-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("root");
    let output = Command::new(binary())
        .args([
            "-p",
            "How do I make a hello world output program in Go?",
            "--root",
        ])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", dir.join("empty").to_str().unwrap())
        .output()
        .expect("agent no document");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stdout}{stderr}");
    // A recognized code request with no scoped document is a refusal about the
    // document, not `unsupported action step` and not a command-flag listing.
    assert!(stderr.contains("source document"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Live LSP tests spawn real servers (seconds each). They run only when asked
/// (`RHEO_LIVE_TESTS=1`) or under the strict gate (`RHEO_REQUIRE_INPUTS=1`).
fn live_tests_enabled() -> bool {
    std::env::var_os("RHEO_LIVE_TESTS").is_some()
        || std::env::var_os("RHEO_REQUIRE_INPUTS").is_some()
}

fn require_rust_analyzer() -> bool {
    if !live_tests_enabled() {
        eprintln!("skip: live LSP test (set RHEO_LIVE_TESTS=1 to run)");
        return false;
    }
    if rust_analyzer_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
    }
    eprintln!("skip: rust-analyzer not installed");
    false
}

/// Redundant CLI->LSP duplicates already covered directly in `plugin-lsp/tests/live.rs`
/// run only when `RHEO_LIVE_TESTS=1` is explicitly requested.
fn require_full_live_rust_analyzer() -> bool {
    if std::env::var_os("RHEO_LIVE_TESTS").is_none() {
        eprintln!(
            "skip: redundant CLI live LSP test (covered by plugin-lsp::live; set RHEO_LIVE_TESTS=1)"
        );
        return false;
    }
    require_rust_analyzer()
}

fn rust_project(name: &str) -> PathBuf {
    let dir = root()
        .join("tmpagent")
        .join(format!("lsp-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("rust src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("rust manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "//! Demo.\n\n/// Add two numbers.\npub fn add(left: i32, right: i32) -> i32 {\n    left + right\n}\n\n/// Subtract.\npub fn subtract(left: i32, right: i32) -> i32 {\n    left - right\n}\n\n/// Say hello in a console.\npub fn greet() {\n    println!(\"hello world\");\n}\n\n/// Save the report.\npub fn save_report(report: &str) -> std::io::Result<()> {\n    Ok(())\n}\n\npub struct Calculator {\n    pub total: i32,\n}\n\nimpl Calculator {\n    pub fn new() -> Self {\n        Self { total: 0 }\n    }\n\n    pub fn add(&mut self, value: i32) {\n        self.total = add(self.total, value);\n    }\n}\n",
    )
    .expect("rust lib");
    fs::write(
        dir.join("src/main.rs"),
        "use demo::add;\n\nfn main() {\n    println!(\"{}\", add(2, 3));\n}\n",
    )
    .expect("rust main");
    dir
}

#[test]
fn agent_lsp_reads_signatures_and_docs() {
    if !require_full_live_rust_analyzer() {
        return;
    }
    let dir = rust_project("read");
    let list = Command::new(binary())
        .args(["-p", "list functions in src/lib.rs", "--root"])
        .arg(&dir)
        .output()
        .expect("lsp list");
    let stdout = String::from_utf8_lossy(&list.stdout);
    let stderr = String::from_utf8_lossy(&list.stderr);
    assert_eq!(list.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("pub fn add(left: i32, right: i32) -> i32"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("Add two numbers."), "{stdout}{stderr}");

    let describe = Command::new(binary())
        .args(["-p", "describe add", "--root"])
        .arg(&dir)
        .output()
        .expect("lsp describe");
    let stdout = String::from_utf8_lossy(&describe.stdout);
    assert_eq!(describe.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("signature: pub fn add"), "{stdout}");
    assert!(stdout.contains("docs: Add two numbers."), "{stdout}");

    let json = Command::new(binary())
        .args(["-p", "list functions in src/lib.rs", "--json", "--root"])
        .arg(&dir)
        .output()
        .expect("lsp json");
    let stdout = String::from_utf8_lossy(&json.stdout);
    assert_eq!(json.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"kind\":\"report\""), "{stdout}");
    assert!(
        stdout.contains("pub fn add(left: i32, right: i32) -> i32"),
        "{stdout}"
    );

    let locate = Command::new(binary())
        .args([
            "-p",
            "Show me the function that console prints 'hello world'",
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("lsp locate");
    let stdout = String::from_utf8_lossy(&locate.stdout);
    assert_eq!(locate.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("src/lib.rs:"), "{stdout}");
    assert!(stdout.contains("greet"), "{stdout}");
    assert!(stdout.contains("Say hello in a console."), "{stdout}");
    assert!(stdout.contains("println!(\"hello world\")"), "{stdout}");

    let locate_json = Command::new(binary())
        .args([
            "-p",
            "Show me the function that console prints 'hello world'",
            "--json",
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("lsp locate json");
    let stdout = String::from_utf8_lossy(&locate_json.stdout);
    assert_eq!(locate_json.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"kind\":\"located\""), "{stdout}");
    assert!(stdout.contains("\"name\":\"greet\""), "{stdout}");
    assert!(stdout.contains("\"start_line\":"), "{stdout}");
    assert!(stdout.contains("\"body\":"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_lsp_mutates_functions() {
    if !require_full_live_rust_analyzer() {
        return;
    }
    let dir = rust_project("mutate");
    let prompt = "add a function square to src/lib.rs and then replace the function subtract in src/lib.rs with \"pub fn subtract(a: i32, b: i32) -> i32 { a - b }\" and then remove the method add from src/lib.rs and then run cargo check";
    let output = Command::new(binary())
        .args(["-p", prompt, "--yes", "--root"])
        .arg(&dir)
        .output()
        .expect("lsp mutate");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let lib = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("fn square()"), "{lib}");
    assert!(lib.contains("pub fn subtract(a: i32"), "{lib}");
    assert!(!lib.contains("pub fn add(&mut self"), "{lib}");
    assert!(stdout.contains("edited src/lib.rs: 3 edits"), "{stdout}");

    // Edits are planned against the pre-execution snapshot; a shell step
    // before an edit must refuse rather than use a stale range.
    let guard_dir = rust_project("mutate-order");
    let guard = Command::new(binary())
        .args([
            "-p",
            "run cargo check and then add a function square to src/lib.rs",
            "--root",
        ])
        .arg(&guard_dir)
        .output()
        .expect("lsp edit order");
    let stderr = String::from_utf8_lossy(&guard.stderr);
    assert_eq!(guard.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("place all code edits before shell steps"),
        "{stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&guard_dir);
}

#[test]
fn agent_repairs_compiler_errors() {
    if !require_rust_analyzer() {
        return;
    }
    let dir = rust_project("repair");
    let prompt = "replace the function add in src/lib.rs with \"pub fn add(a: i32, b: i32) -> i32 { let total = 0; total += a; total }\"";
    // The explicit check fails before the gate; the gate must still repair it.
    let check_prompt = format!("{prompt} and then run cargo check");
    let output = Command::new(binary())
        .args(["-p", &check_prompt, "--yes", "--root"])
        .arg(&dir)
        .output()
        .expect("compiler repair");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("verify: cargo check: 1 error"), "{stdout}");
    assert!(stdout.contains("repair:"), "{stdout}");
    assert!(stdout.contains("verify: cargo check: ok"), "{stdout}");
    let lib = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("let mut total"), "{lib}");

    let no_verify = rust_project("no-verify");
    let output = Command::new(binary())
        .args(["-p", prompt, "--yes", "--no-verify", "--root"])
        .arg(&no_verify)
        .output()
        .expect("no verify");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(!stdout.contains("verify:"), "{stdout}");
    let lib = fs::read_to_string(no_verify.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("let total = 0"), "{lib}");
    assert!(!lib.contains("let mut total"), "{lib}");

    let import = rust_project("import-repair");
    let import_prompt = "replace the function add in src/lib.rs with 'pub fn add(a: i32, b: i32) -> i32 { let _ = fs::write(\"x\", \"y\"); a + b }'";
    let output = Command::new(binary())
        .args(["-p", import_prompt, "--yes", "--root"])
        .arg(&import)
        .output()
        .expect("import repair");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("error[E0433]"), "{stdout}");
    assert!(stdout.contains("verify: cargo check: ok"), "{stdout}");
    let lib = fs::read_to_string(import.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("use std::fs;"), "{lib}");
    assert!(lib.contains("fs::write(\"x\", \"y\")"), "{lib}");

    let stuck = rust_project("stuck");
    let stuck_prompt = "replace the function add in src/lib.rs with 'pub fn add(a: i32, b: i32) -> i32 { 1 + true }'";
    let output = Command::new(binary())
        .args(["-p", stuck_prompt, "--yes", "--root"])
        .arg(&stuck)
        .output()
        .expect("stuck repair");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("no compiler-suggested fix"), "{stdout}");

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&no_verify);
    let _ = fs::remove_dir_all(&import);
    let _ = fs::remove_dir_all(&stuck);
}

#[test]
fn agent_lsp_discovers_and_uses_a_write_api() {
    if !require_full_live_rust_analyzer() {
        return;
    }
    let dir = rust_project("api");
    let find = Command::new(binary())
        .args(["-p", "find an API to write a file", "--root"])
        .arg(&dir)
        .output()
        .expect("lsp api");
    let stdout = String::from_utf8_lossy(&find.stdout);
    assert_eq!(find.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("std::fs::write"), "{stdout}");
    assert!(stdout.contains("use std::fs::write;"), "{stdout}");

    let write = Command::new(binary())
        .args([
            "-p",
            "make save_report write the report to \"report.txt\" in src/lib.rs",
            "--yes",
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("lsp write");
    let stdout = String::from_utf8_lossy(&write.stdout);
    let stderr = String::from_utf8_lossy(&write.stderr);
    assert_eq!(write.status.code(), Some(0), "{stdout}{stderr}");
    let lib = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("use std::fs::write;"), "{lib}");
    assert!(lib.contains("write(\"report.txt\", report)?;"), "{lib}");
    let status = Command::new("cargo")
        .args(["check", "--quiet"])
        .current_dir(&dir)
        .status()
        .expect("cargo check");
    assert!(status.success());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_lsp_renames_and_compiles() {
    if !require_rust_analyzer() {
        return;
    }
    let dir = rust_project("rename");
    let output = Command::new(binary())
        .args([
            "-p",
            "rename add to sum in src/lib.rs and then run cargo check",
            "--yes",
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("lsp rename");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let lib = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("pub fn sum("), "{lib}");
    assert!(lib.contains("pub fn add(&mut self"), "{lib}");
    let main = fs::read_to_string(dir.join("src/main.rs")).expect("main");
    assert!(main.contains("use demo::sum;"), "{main}");
    assert!(stdout.contains("edited src/lib.rs"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_lsp_moves_a_function() {
    if !require_full_live_rust_analyzer() {
        return;
    }
    let dir = rust_project("move");
    fs::write(
        dir.join("src/math.rs"),
        "pub fn multiply(left: i32, right: i32) -> i32 {\n    left * right\n}\n",
    )
    .expect("math");
    let lib_path = dir.join("src/lib.rs");
    let lib = fs::read_to_string(&lib_path).expect("lib");
    fs::write(
        &lib_path,
        lib.replacen("//! Demo.\n", "//! Demo.\n\npub mod math;\n", 1),
    )
    .expect("mod math");
    let output = Command::new(binary())
        .args([
            "-p",
            "move the function subtract from src/lib.rs to src/math.rs and then run cargo check",
            "--yes",
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("lsp move");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let lib = fs::read_to_string(&lib_path).expect("lib");
    let math = fs::read_to_string(dir.join("src/math.rs")).expect("math");
    assert!(!lib.contains("pub fn subtract"), "{lib}");
    assert!(math.contains("pub fn subtract"), "{math}");
    assert!(math.contains("pub fn multiply"), "{math}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_replaces_text_in_a_file() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-replace-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("replace root");
    let replace = |prompt: &str| {
        Command::new(binary())
            .args(["-p", prompt, "--yes", "--root"])
            .arg(&dir)
            .env("RHEO_LIBRARY_DIR", dir.join("lib"))
            .output()
            .expect("replace step")
    };

    fs::write(dir.join("test.txt"), "say hello to the hello world\n").expect("text");
    let output = replace("In test.txt, replace 'hello' with 'cat'");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        fs::read_to_string(dir.join("test.txt")).expect("replaced"),
        "say cat to the cat world\n"
    );

    fs::write(dir.join("test.txt"), "say hello world\n").expect("text");
    let output = replace("In test.txt, replace \"hello world\" with \"goodbye world\"");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        fs::read_to_string(dir.join("test.txt")).expect("replaced"),
        "say goodbye world\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_file_lifecycle() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-file-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("file lifecycle root");
    let run = |prompt: &str| {
        Command::new(binary())
            .args(["-p", prompt, "--yes", "--root"])
            .arg(&dir)
            .env("RHEO_LIBRARY_DIR", dir.join("lib"))
            .output()
            .expect("file lifecycle step")
    };
    let created = run("create a file named hello.txt with the text \"world\"");
    assert_eq!(created.status.code(), Some(0), "{:?}", created);
    assert_eq!(
        fs::read_to_string(dir.join("hello.txt")).expect("hello"),
        "world\n"
    );
    let copied = run("copy hello.txt to copy.txt");
    assert_eq!(copied.status.code(), Some(0), "{:?}", copied);
    assert!(dir.join("copy.txt").is_file());
    let renamed = run("rename copy.txt to moved.txt");
    assert_eq!(renamed.status.code(), Some(0), "{:?}", renamed);
    assert!(dir.join("moved.txt").is_file());
    assert!(!dir.join("copy.txt").exists());
    let deleted = run("delete moved.txt");
    assert_eq!(deleted.status.code(), Some(0), "{:?}", deleted);
    assert!(!dir.join("moved.txt").exists());
    assert!(dir.join("hello.txt").is_file());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn root_is_tolerated_on_a_question() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-root-question-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("lib")).expect("root question lib");
    let output = Command::new(binary())
        .args(["-p", "What is ownership in Rust?", "--root"])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", dir.join("lib"))
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("root question");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("unknown option"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_sorts_ls_by_creation_date() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-ls-date-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("agent ls date root");
    let output = Command::new(binary())
        .args(["-p", "Run ls to sort by date created?", "--root"])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", dir.join("lib"))
        .output()
        .expect("agent ls date");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("--time=creation"), "{stdout}{stderr}");
    assert!(stdout.contains("--sort=time"), "{stdout}{stderr}");
    assert!(stdout.contains("aborted: no commands executed"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_how_to_code_question_does_not_plan_an_unrelated_book_example() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-unrelated-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    fs::create_dir_all(&library).expect("library");
    fs::create_dir_all(&project).expect("project");
    fs::write(
        library.join("rust_book.md"),
        "2.1. Guessing Game\nFilename: Cargo.toml\n[package]\nname = \"guessing_game\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("book");
    for prompt in [
        "how do I build a bouncing ball game in rust?",
        "build a bouncing ball game in rust",
    ] {
        let output = Command::new(binary())
            .args(["ask", prompt, "--yes", "--root"])
            .arg(&project)
            .env("RHEO_LIBRARY_DIR", &library)
            .env("RHEO_LEDGER_DIR", dir.join("ledger"))
            .env("RHEO_TEXT_DIR", dir.join("text"))
            .env("RHEO_READ_BIN", "/bin/true")
            .output()
            .expect("ask how-to");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let text = format!("{stdout}{stderr}");
        assert!(!text.contains("guessing_game"), "{prompt}: {text}");
        assert!(!text.contains("Proceed?"), "{prompt}: {text}");
        assert!(
            !project.join("Cargo.toml").exists(),
            "{prompt}: wrote an unrelated book example into the project"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn how_to_code_example_falls_through_to_a_second_book() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-multibook-code-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    fs::create_dir_all(&library).expect("library");
    fs::create_dir_all(&project).expect("project");
    fs::write(
        library.join("go_bad.md"),
        "1.1. Notes\nFilename: notes.md\nlet x = 1;\n",
    )
    .expect("unrelated book");
    fs::write(
        library.join("go_guide.md"),
        "20.1. Web Server\nFilename: server.go\npackage main\nimport \"net/http\"\nfunc main() {\nhttp.HandleFunc(\"/\", func(w http.ResponseWriter, r *http.Request) {\nw.Write([]byte(\"hello\"))\n})\n}\n$ go run server.go\n",
    )
    .expect("matching book");
    let output = Command::new(binary())
        .args(["-p", "How do I make a web server program in Go?", "--root"])
        .arg(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask multi-book how-to");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("server.go"), "{stdout}{stderr}");
    assert!(stdout.contains("go run server.go"), "{stdout}{stderr}");
    assert!(
        stderr.contains("basis document: go_guide.md"),
        "{stdout}{stderr}"
    );
    assert!(
        stdout.contains("aborted: no commands executed"),
        "{stdout}{stderr}"
    );
    assert!(!project.join("server.go").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn how_to_answer_cites_passages_from_multiple_books() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-multibook-answer-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    fs::create_dir_all(&library).expect("library");
    fs::create_dir_all(&project).expect("project");
    fs::write(
        library.join("bread.md"),
        "To bake bread in an oven, preheat the oven to 230 C and bake the dough until golden.\n",
    )
    .expect("bread book");
    fs::write(
        library.join("oven.md"),
        "An oven bakes bread evenly when the rack is centered.\n",
    )
    .expect("oven book");
    let output = Command::new(binary())
        .args(["ask", "how do I bake bread in an oven?"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask multi-book how-to");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("sources: 2 library document(s)"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("bread.md"), "{stdout}{stderr}");
    assert!(stdout.contains("oven.md"), "{stdout}{stderr}");
    assert!(stdout.contains("not a procedure"), "{stdout}{stderr}");

    let output = Command::new(binary())
        .args(["ask", "how do I bake bread in an oven?", "--json"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask multi-book how-to json");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    let documents: Vec<&str> = value["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter_map(|row| row["document"].as_str())
        .collect();
    assert!(documents.contains(&"bread.md"), "{stdout}");
    assert!(documents.contains(&"oven.md"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn multi_book_how_to_composes_an_attested_procedure() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-compose-procedure-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    let models = dir.join("models");
    for path in [&library, &project, &models] {
        fs::create_dir_all(path).expect("dir");
    }
    let procedure = "# Baking bread\n\n1. Prepare the bread and preheat the oven to 230 C.\n2. Bake the bread in the oven until golden.\n";
    fs::write(library.join("bread.md"), procedure).expect("bread book");
    fs::write(
        library.join("oven.md"),
        "An oven heats food evenly when the rack is centered.\n",
    )
    .expect("oven book");
    let output = Command::new(binary())
        .args(["ask", "how do I bake bread in an oven?"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask composed how-to");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("aspect procedure"), "{stdout}{stderr}");
    assert!(
        stdout.contains("procedure from bread.md"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("Prepare the bread"), "{stdout}{stderr}");
    assert!(stdout.contains("Bake the bread"), "{stdout}{stderr}");
    assert!(
        !stdout.contains("passages, not a procedure"),
        "{stdout}{stderr}"
    );

    let output = Command::new(binary())
        .args(["ask", "how do I bake bread in an oven?", "--json"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask composed how-to json");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    assert_eq!(value["reason_code"], "procedure", "{stdout}");
    let rows = value["rows"].as_array().expect("rows");
    let aspect = rows
        .iter()
        .find(|row| row["label"] == "aspect" && row["aspect"] == "procedure")
        .unwrap_or_else(|| panic!("missing procedure aspect: {stdout}"));
    assert_eq!(aspect["status"], "composed", "{stdout}");
    let composition = &aspect["composition"];
    assert_eq!(composition["kind"], "procedure", "{stdout}");
    assert_eq!(composition["document"], "bread.md", "{stdout}");
    let steps = composition["steps"].as_array().expect("steps");
    assert!(steps.len() >= 2, "{stdout}");
    for step in steps {
        let sentence = step["sentence"].as_str().expect("sentence");
        assert!(
            procedure.contains(sentence),
            "step not verbatim: {sentence:?}"
        );
        assert!(
            step["proof"]
                .as_str()
                .is_some_and(|proof| !proof.is_empty()),
            "{stdout}"
        );
        assert!(
            step["page"].as_u64().is_some_and(|page| page > 0),
            "{stdout}"
        );
    }
    assert!(
        rows.iter()
            .any(|row| row["label"] == "step" && row["document"] == "bread.md"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_how_to_question_without_a_code_listing_answers_from_the_library() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-prose-fallback-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    let models = dir.join("models");
    for path in [&library, &project, &models] {
        fs::create_dir_all(path).expect("dir");
    }
    fs::write(
        library.join("clifford.md"),
        "Clifford algebra uses a rotor to perform a rotational transformation of a vector.\n",
    )
    .expect("clifford book");
    fs::write(
        library.join("rust_guide.md"),
        "Rust can implement the rotational transform from Clifford algebra with a rotor type.\n",
    )
    .expect("rust book");
    fs::write(
        library.join("noise.md"),
        "A browser can rotate and transform a canvas with a button.\n",
    )
    .expect("noise book");
    let output = Command::new(binary())
        .args([
            "ask",
            "how to make a Clifford rotational transform in rust?",
        ])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask library how-to");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("sources: 2 library document(s)"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("clifford.md"), "{stdout}{stderr}");
    assert!(stdout.contains("rust_guide.md"), "{stdout}{stderr}");
    assert!(!stdout.contains("noise.md"), "{stdout}{stderr}");
    assert!(stdout.contains("not a procedure"), "{stdout}{stderr}");
    assert!(
        stdout.contains("aspect concept (clifford, rotational, transform)"),
        "{stdout}{stderr}"
    );
    assert!(
        stdout.contains("aspect implementation (Rust)"),
        "{stdout}{stderr}"
    );
    assert!(!stdout.contains("missing —"), "{stdout}{stderr}");
    assert!(stdout.contains("[Observed]"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_language_how_to_without_a_code_listing_reaches_evidence_reader() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-go-evidence-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    let models = dir.join("models");
    for path in [&library, &project, &models] {
        fs::create_dir_all(path).expect("dir");
    }
    fs::write(
        library.join("go_guide.md"),
        "Go's net/http package makes a web server program concise and composable.\n",
    )
    .expect("go book");
    let output = Command::new(binary())
        .args(["ask", "how do I write a web server in go?"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask go evidence");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("aspect implementation (Go): 1 cited passage(s)"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("go_guide.md"), "{stdout}{stderr}");
    assert!(stdout.contains("[Observed]"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn multi_book_evidence_names_a_missing_implementation_aspect() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-evidence-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    let models = dir.join("models");
    for path in [&library, &project, &models] {
        fs::create_dir_all(path).expect("dir");
    }
    fs::write(
        library.join("clifford_a.md"),
        "Clifford algebra multiplies vectors and expresses a rotational transformation with a rotor.\n",
    )
    .expect("concept book a");
    fs::write(
        library.join("clifford_b.md"),
        "Clifford numbers represent orthogonal transformations and rotational operators.\n",
    )
    .expect("concept book b");
    fs::write(
        library.join("rust_guide.md"),
        "Rust programs manage ownership and borrowing without a garbage collector.\n",
    )
    .expect("rust book");
    fs::write(
        library.join("decoy.md"),
        "Read the file aloud in the garden before the rain.\n",
    )
    .expect("decoy");
    let output = Command::new(binary())
        .args([
            "ask",
            "how to make a Clifford rotational transform in rust?",
            "--json",
        ])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask evidence");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    assert_eq!(value["reason_code"], "passages", "{stdout}");
    let rows = value["rows"].as_array().expect("rows");
    let concept_docs: Vec<&str> = rows
        .iter()
        .filter(|row| row["label"] == "witness" && row["aspect"] == "concept")
        .filter_map(|row| row["document"].as_str())
        .collect();
    assert!(concept_docs.contains(&"clifford_a.md"), "{stdout}");
    assert!(concept_docs.contains(&"clifford_b.md"), "{stdout}");
    assert!(!concept_docs.contains(&"rust_guide.md"), "{stdout}");
    let missing = rows
        .iter()
        .find(|row| row["label"] == "aspect" && row["aspect"] == "implementation")
        .expect("implementation aspect");
    assert_eq!(missing["status"], "missing", "{stdout}");
    assert_eq!(missing["language"], "Rust", "{stdout}");
    assert!(
        missing["missing"]
            .as_str()
            .is_some_and(|reason| reason.contains("no attested Rust procedure")),
        "{stdout}"
    );
    assert_eq!(missing["tier"], "Observed", "{stdout}");
    assert!(
        rows.iter()
            .filter(|row| row["label"] == "witness")
            .all(|row| row["tier"] == "Observed"),
        "{stdout}"
    );

    fs::write(
        library.join("rust_guide.md"),
        "Rust can read a file with std::fs::read_to_string.\n",
    )
    .expect("rust read file");
    let read = Command::new(binary())
        .args(["ask", "how do I read a file in rust?", "--json"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask read file");
    let stdout = String::from_utf8_lossy(&read.stdout);
    let stderr = String::from_utf8_lossy(&read.stderr);
    assert_eq!(read.status.code(), Some(0), "{stdout}{stderr}");
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    let documents: Vec<&str> = value["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter_map(|row| row["document"].as_str())
        .collect();
    assert_eq!(documents, vec!["rust_guide.md"], "{stdout}");
    assert!(!documents.contains(&"decoy.md"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_language_how_to_prefers_evidence_over_a_code_listing() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-evidence-routing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    let models = dir.join("models");
    for path in [&library, &project, &models] {
        fs::create_dir_all(path).expect("dir");
    }
    fs::write(
        library.join("rust_guide.md"),
        "Filename: main.rs\nfn main() {\nprintln!(\"web\");\n}\nA web server in Rust uses std::net.\nListing 1-1: A web server program.\n$ rustc main.rs\n",
    )
    .expect("rust book");
    let output = Command::new(binary())
        .args(["ask", "how do I make a web server in Rust?"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask rust how-to evidence");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("aspect implementation (Rust)"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("rust_guide.md"), "{stdout}{stderr}");
    assert!(!stdout.contains("Proceed?"), "{stdout}{stderr}");
    assert!(!stdout.contains("plan:"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn all_missing_evidence_returns_unknown_with_named_aspects() {
    let dir = root()
        .join("tmpagent")
        .join(format!("howto-evidence-unknown-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    let models = dir.join("models");
    for path in [&library, &project, &models] {
        fs::create_dir_all(path).expect("dir");
    }
    fs::write(
        library.join("garden.md"),
        "A quiet garden grows tomatoes in summer.\n",
    )
    .expect("garden book");
    let output = Command::new(binary())
        .args(["ask", "how do I bake bread in an oven?", "--json"])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask unknown evidence");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    assert_eq!(value["status"], "unknown", "{stdout}");
    assert_eq!(value["reason_code"], "no_attested_passage", "{stdout}");
    let rows = value["rows"].as_array().expect("rows");
    assert!(rows.len() <= 4, "{stdout}");
    let aspect = rows
        .iter()
        .find(|row| row["label"] == "aspect" && row["aspect"] == "procedure")
        .expect("procedure aspect");
    assert_eq!(aspect["status"], "missing", "{stdout}");
    assert_eq!(aspect["tier"], "Observed", "{stdout}");
    assert!(
        aspect["missing"]
            .as_str()
            .is_some_and(|reason| reason.contains("no cited procedure passage")),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_term_comparison_question_stays_in_the_selected_library_book() {
    let dir = root()
        .join("tmpagent")
        .join(format!("term-comparison-scope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let library = dir.join("lib");
    let project = dir.join("project");
    let models = dir.join("models");
    for path in [&library, &project, &models] {
        fs::create_dir_all(path).expect("dir");
    }
    fs::write(
        library.join("medical.md"),
        "=== page 1 ===\nThe liver is a large gland that secretes bile.\n\n=== page 2 ===\nThe kidney is a bean-shaped organ that filters blood.\n",
    )
    .expect("medical book");
    fs::write(
        library.join("cookbook.md"),
        "The browser rotates a canvas and translates the origin.\n",
    )
    .expect("noise book");
    let output = Command::new(binary())
        .args([
            "ask",
            "how does a liver related to kidney in similarities and differences?",
        ])
        .current_dir(&project)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .output()
        .expect("ask term comparison");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("liver") && stdout.contains("kidney"),
        "{stdout}{stderr}"
    );
    assert!(stdout.contains("medical.md"), "{stdout}{stderr}");
    assert!(!stdout.contains("comparison:"), "{stdout}{stderr}");
    assert!(!stdout.contains("cookbook.md"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_cargo_question_without_a_source_names_the_next_step() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-cargo-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("agent cargo root");
    let output = Command::new(binary())
        .args([
            "-p",
            "how do I run cargo compile for rust in this folder?",
            "--root",
        ])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", dir.join("lib"))
        .output()
        .expect("agent cargo");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    // An empty library and no named document leave nothing to answer from:
    // the refusal names both remedies (it is no longer `missing input file`,
    // which explained nothing). The agent route needs a source first.
    assert_eq!(output.status.code(), Some(3), "{stdout}{stderr}");
    assert!(
        stderr.contains("no source named") && stderr.contains("rheo ask <file|folder>"),
        "{stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_behavior_test_passes_or_rejects_with_a_counterexample() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-behavior-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("agent root");
    let prompt = "create a file named hello.txt with the text \"world\"";

    let pass = Command::new(binary())
        .args([
            "-p",
            prompt,
            "--yes",
            "--test",
            "grep -q world hello.txt",
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("behavior pass");
    let stdout = String::from_utf8_lossy(&pass.stdout);
    assert_eq!(pass.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("verify: behavior: ok"), "{stdout}");

    let fail = Command::new(binary())
        .args([
            "-p",
            prompt,
            "--yes",
            "--test",
            "grep -q nope hello.txt",
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("behavior fail");
    let stdout = String::from_utf8_lossy(&fail.stdout);
    assert_eq!(fail.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("verify: behavior: failed"), "{stdout}");
    assert!(stdout.contains("counterexample:"), "{stdout}");
    assert!(stdout.contains("plan rejected"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn agent_plans_a_contextual_how_to_file_request() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-howto-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("agent howto root");
    let output = Command::new(binary())
        .args([
            "-p",
            "In bash, how do I make a file test.txt with cat in it?",
            "--yes",
            "--root",
        ])
        .arg(&dir)
        .env("RHEO_LIBRARY_DIR", dir.join("lib"))
        .output()
        .expect("agent howto");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("printf '%s\\n' 'cat' > test.txt"),
        "{stdout}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("test.txt"))
            .expect("test.txt")
            .trim(),
        "cat"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn math_plugin_answers_before_agent_and_reader() {
    let dir = temp("math-plugin");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("math temp");
    let lib = dir.join("lib");

    let calc = Command::new(binary())
        .args(["-p", "2 + 2"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("math calc");
    let out = String::from_utf8_lossy(&calc.stdout);
    assert_eq!(calc.status.code(), Some(0), "{out}");
    assert!(out.contains("= 4"), "{out}");

    let lp = Command::new(binary())
        .args([
            "-p",
            "Maximize 3x + 2y subject to x + y <= 4, x <= 2, y <= 3",
        ])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("math lp");
    let out = String::from_utf8_lossy(&lp.stdout);
    assert_eq!(lp.status.code(), Some(0), "{out}");
    assert!(out.contains("objective (objective): 10"), "{out}");
    assert!(out.contains("x = 2"), "{out}");

    let json = Command::new(binary())
        .args(["-p", "2 + 2", "--json"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("math json");
    let out = String::from_utf8_lossy(&json.stdout);
    assert_eq!(json.status.code(), Some(0), "{out}");
    assert!(out.contains("\"kind\":\"calculation\""), "{out}");
    assert!(out.contains("\"exact\":\"4\""), "{out}");

    let refused = Command::new(binary())
        .args(["-p", "2 / 0"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("math refusal");
    let out = String::from_utf8_lossy(&refused.stdout);
    assert_eq!(refused.status.code(), Some(1), "{out}");
    assert!(out.contains("division by zero"), "{out}");

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(feature = "derived-gold")]
#[test]
fn multiple_queries_are_answered() {
    let output = Command::new(binary())
        .arg(root().join("crates/rheo-reason/tests/gold/dzogchen-inner.rhl"))
        .args([
            "-p",
            "holds(s_inner, c_ati_quintessence)",
            "-p",
            "holds(s_inner, c_maha_development)",
        ])
        .output()
        .expect("multiple queries");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("holds(s_inner,c_ati_quintessence)"),
        "{stdout}"
    );
    assert!(
        stdout.contains("holds(s_inner,c_maha_development)"),
        "{stdout}"
    );
}

#[test]
fn lexicon_requires_say() {
    let output = Command::new(binary())
        .arg(root().join("examples/sign.rhl"))
        .arg("--lexicon")
        .arg(root().join("corpora/lexicon/argument.lex"))
        .output()
        .expect("lexicon guard");
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires `--say`"));
}

#[cfg(feature = "derived-gold")]
#[test]
fn double_dash_ends_options() {
    let output = Command::new(binary())
        .arg("-p")
        .arg("holds(s_inner, c_ati_quintessence)")
        .arg("--")
        .arg(root().join("crates/rheo-reason/tests/gold/dzogchen-inner.rhl"))
        .output()
        .expect("double dash");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("holds(s_inner,c_ati_quintessence)"),
        "{stdout}"
    );
}

#[test]
fn global_library_folder_add_ask_and_rm_keeps_contents() {
    let dir = temp("library-folder");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let folder = dir.join("notes");
    fs::create_dir_all(folder.join("sub")).expect("folder");
    fs::write(
        folder.join("rust.md"),
        "Ownership is a set of rules that govern memory in Rust.\n",
    )
    .expect("rust");
    fs::write(
        folder.join("cooking.md"),
        "Roast the stew in the oven with carrots and onions.\n",
    )
    .expect("cooking");
    fs::write(
        folder.join("sub/garden.md"),
        "Tomatoes need full sun and water.\n",
    )
    .expect("garden");
    fs::write(folder.join("notes.tsv"), "unsupported\n").expect("tsv");
    fs::write(folder.join(".hidden.md"), "hidden\n").expect("hidden");
    // A PDF that needs conversion, and a PDF shadowed by a sibling text file.
    fs::write(folder.join("guide.pdf"), b"not a real pdf").expect("guide pdf");
    fs::write(folder.join("manual.pdf"), b"not a real pdf").expect("manual pdf");
    fs::write(folder.join("manual.txt"), "Manual policy for telescopes.\n").expect("manual txt");
    let lib = dir.join("lib");
    let script = fake_pdf(&dir);

    // 1. Add the folder: it becomes a symlink, not a copy. The standalone PDF
    // is converted to a text mirror; the one with a sibling `.txt` is ignored.
    let add = Command::new(binary())
        .arg("add")
        .arg(&folder)
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_PDF_SCRIPT", &script)
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .output()
        .expect("add folder");
    assert_eq!(
        add.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&add.stderr)
    );
    let link = lib.join("notes");
    let meta = fs::symlink_metadata(&link).expect("folder link");
    assert!(meta.file_type().is_symlink(), "folder must be a symlink");
    let mirror = dir.join("text/notes/guide.pdf.v3.txt");
    assert!(
        mirror.is_file(),
        "guide.pdf must be converted to a text mirror"
    );
    assert!(
        !dir.join("text/notes/manual.pdf.v3.txt").exists(),
        "a PDF with a sibling text file must not be converted"
    );

    // 2. `ls` shows the folder aggregate and ledger coverage.
    let ls = Command::new(binary())
        .arg("ls")
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("ls");
    let ls_out = String::from_utf8_lossy(&ls.stdout);
    assert_eq!(ls.status.code(), Some(0), "{ls_out}");
    assert!(ls_out.contains("notes/"), "{ls_out}");
    assert!(ls_out.contains("5 docs"), "{ls_out}");
    assert!(ls_out.contains("[index 5/5]"), "{ls_out}");

    // 3. `ask` ranks the folder's documents and loads the matching one.
    let ask = Command::new(binary())
        .args([
            "ask",
            "-p",
            "What is ownership in Rust?",
            "--top",
            "3",
            "--explain",
        ])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask folder");
    let stderr = String::from_utf8_lossy(&ask.stderr);
    assert_eq!(ask.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("library: notes/rust.md"), "{stderr}");
    assert!(stderr.contains("1. notes/rust.md"), "{stderr}");

    // 3a. The converted PDF is searchable and wins its own query.
    let pdf_ask = Command::new(binary())
        .args(["ask", "-p", "Hello PDF"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask converted pdf");
    let pdf_err = String::from_utf8_lossy(&pdf_ask.stderr);
    assert_eq!(pdf_ask.status.code(), Some(0), "{pdf_err}");
    assert!(pdf_err.contains("library: notes/guide.pdf"), "{pdf_err}");

    // 3b. `ask <folder> "..."` scores the folder directly (no library needed).
    let direct = Command::new(binary())
        .args(["ask"])
        .arg(&folder)
        .args(["-p", "How do I roast stew in the oven?"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask explicit folder");
    let direct_err = String::from_utf8_lossy(&direct.stderr);
    assert_eq!(direct.status.code(), Some(0), "{direct_err}");
    assert!(
        direct_err.contains("library: notes/cooking.md"),
        "{direct_err}"
    );

    // 3c. `--refresh` reconverts even when the PDF is unchanged, and the new
    // mirror is re-embedded (validation tracks the text, not the PDF mtime).
    let refresh = Command::new(binary())
        .arg("add")
        .arg("--refresh")
        .arg(&folder)
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_PDF_SCRIPT", &script)
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .output()
        .expect("refresh folder");
    let refresh_out = String::from_utf8_lossy(&refresh.stdout);
    assert_eq!(refresh.status.code(), Some(0), "{refresh_out}");
    assert!(refresh_out.contains("1 PDF(s) converted"), "{refresh_out}");
    assert!(refresh_out.contains("1 embedded"), "{refresh_out}");

    // 3d. A PDF dropped into the folder after `add` is converted on the next
    // ask, so the new document is searchable without a re-add.
    fs::write(folder.join("extra.pdf"), b"not a real pdf").expect("extra pdf");
    let auto = Command::new(binary())
        .args(["ask", "-p", "Hello PDF"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .env("RHEO_PDF_SCRIPT", &script)
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask auto-convert");
    let auto_err = String::from_utf8_lossy(&auto.stderr);
    assert_eq!(auto.status.code(), Some(0), "{auto_err}");
    assert!(
        auto_err.contains("converting: notes/extra.pdf"),
        "{auto_err}"
    );
    assert!(
        auto_err.contains("converted 1 PDF(s) in notes"),
        "{auto_err}"
    );
    assert!(auto_err.contains("library: notes/extra.pdf"), "{auto_err}");

    // 4. `rm` unlinks the folder and drops its records, never its contents.
    let rm = Command::new(binary())
        .args(["rm", "notes"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("rm folder");
    assert_eq!(
        rm.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&rm.stderr)
    );
    assert!(!lib.join("notes").exists(), "link must be gone");
    assert!(folder.join("rust.md").is_file(), "folder contents survive");
    assert!(folder.join("sub/garden.md").is_file(), "subfolder survives");
    assert!(
        !dir.join("text/notes").exists(),
        "converted-text mirror is dropped"
    );

    let ls_after = Command::new(binary())
        .arg("ls")
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("ls after rm");
    let ls_after_out = String::from_utf8_lossy(&ls_after.stdout);
    assert!(ls_after_out.contains("library is empty"), "{ls_after_out}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn global_library_ledger_index_and_refuse_empty_folder() {
    let dir = temp("library-ledger");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let lib = dir.join("lib");
    let book = dir.join("rust.txt");
    fs::write(&book, "Ownership governs memory in Rust.\n").expect("book");

    let add = Command::new(binary())
        .arg("add")
        .arg(&book)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("add file");
    assert_eq!(add.status.code(), Some(0));
    let ledger = dir.join("ledger.json");
    assert!(ledger.is_file(), "add must write the ledger");

    let index = Command::new(binary())
        .args(["ls", "--index"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("ls --index");
    let index_out = String::from_utf8_lossy(&index.stdout);
    assert_eq!(index.status.code(), Some(0), "{index_out}");
    assert!(index_out.contains("full reindex"), "{index_out}");

    // A broken link is listed and can be removed without touching anything.
    let broken = lib.join("broken");
    let _ = fs::remove_file(&broken);
    std::os::unix::fs::symlink(dir.join("missing-target"), &broken).expect("broken link");
    let ls_broken = Command::new(binary())
        .arg("ls")
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("ls broken");
    let ls_broken_out = String::from_utf8_lossy(&ls_broken.stdout);
    assert!(ls_broken_out.contains("broken link"), "{ls_broken_out}");
    let rm_broken = Command::new(binary())
        .args(["rm", "broken"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("rm broken");
    assert_eq!(rm_broken.status.code(), Some(0));
    assert!(!broken.exists());

    let ledger_add = Command::new(binary())
        .args(["ledger", "add", "rust"])
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("ledger add");
    assert_eq!(ledger_add.status.code(), Some(0));

    // An empty folder is refused.
    let empty = dir.join("empty");
    fs::create_dir_all(&empty).expect("empty");
    let refused = Command::new(binary())
        .arg("add")
        .arg(&empty)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("add empty");
    assert_ne!(refused.status.code(), Some(0));
    let refused_err = String::from_utf8_lossy(&refused.stderr);
    assert!(
        refused_err.contains("no supported documents"),
        "{refused_err}"
    );

    // A folder link name that collides with a real library file is refused.
    fs::write(lib.join("clash"), "not a link\n").expect("real library file");
    let clash = dir.join("clash-src");
    fs::create_dir_all(&clash).expect("clash");
    fs::write(clash.join("x.md"), "content\n").expect("clash doc");
    let collision = Command::new(binary())
        .args(["add", "--name", "clash"])
        .arg(&clash)
        .env("RHEO_LIBRARY_DIR", &lib)
        .output()
        .expect("add collision");
    assert_ne!(collision.status.code(), Some(0));
    let collision_err = String::from_utf8_lossy(&collision.stderr);
    assert!(collision_err.contains("non-link entry"), "{collision_err}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_plan_can_be_undone_in_its_session() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-undo-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("undo root");
    let session = format!("undo-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "-p",
            "create a file named hello.txt with the text \"world\"",
            "--yes",
            "--session",
            &session,
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("plan");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(dir.join("hello.txt").is_file());

    let undo = Command::new(binary())
        .args(["undo", "--session", &session, "--root"])
        .arg(&dir)
        .output()
        .expect("undo");
    let stdout = String::from_utf8_lossy(&undo.stdout);
    assert_eq!(undo.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("undo: restored"), "{stdout}");
    assert!(!dir.join("hello.txt").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn undo_refuses_a_file_changed_after_the_plan() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-undo-conflict-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("undo root");
    let session = format!("undo-conflict-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "-p",
            "create a file named hello.txt with the text \"world\"",
            "--yes",
            "--session",
            &session,
            "--root",
        ])
        .arg(&dir)
        .output()
        .expect("plan");
    assert_eq!(output.status.code(), Some(0));
    fs::write(dir.join("hello.txt"), "user edit\n").expect("edit");
    let undo = Command::new(binary())
        .args(["undo", "--session", &session, "--root"])
        .arg(&dir)
        .output()
        .expect("undo");
    let stderr = String::from_utf8_lossy(&undo.stderr);
    assert_ne!(undo.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("conflict"), "{stderr}");
    assert_eq!(
        fs::read_to_string(dir.join("hello.txt")).expect("content"),
        "user edit\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_requires_a_red_reproduction_and_keeps_only_a_green_patch() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fix root");
    fs::write(dir.join("go.mod"), "module example.com/form\n\ngo 1.20\n").expect("go.mod");
    fs::write(
        dir.join("main.go"),
        "package main\n\nimport \"net/http\"\n\nfunc handler(w http.ResponseWriter, r *http.Request) {\n\tname := r.Form[\"name\"]\n\tif len(name) == 0 {\n\t\thttp.Error(w, \"empty\", http.StatusBadRequest)\n\t\treturn\n\t}\n\tw.Write([]byte(\"hello \" + name[0]))\n}\n\nfunc main() {\n\thttp.HandleFunc(\"/\", handler)\n\thttp.ListenAndServe(\":0\", nil)\n}\n",
    )
    .expect("main.go");
    fs::write(
        dir.join("main_test.go"),
        "package main\n\nimport (\n\t\"net/http/httptest\"\n\t\"net/url\"\n\t\"strings\"\n\t\"testing\"\n)\n\nfunc TestForm(t *testing.T) {\n\tform := url.Values{\"name\": {\"Ada\"}}\n\treq := httptest.NewRequest(\"POST\", \"/\", strings.NewReader(form.Encode()))\n\treq.Header.Set(\"Content-Type\", \"application/x-www-form-urlencoded\")\n\trec := httptest.NewRecorder()\n\thandler(rec, req)\n\tif rec.Code != 200 || rec.Body.String() != \"hello Ada\" {\n\t\tt.Fatalf(\"status=%d body=%q\", rec.Code, rec.Body.String())\n\t}\n}\n",
    )
    .expect("main_test.go");
    let session = format!("fix-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "go test ./...",
            "--allow-unsandboxed",
            "--frozen",
            "main_test.go",
            "--session",
            &session,
            "Fix the failing request",
        ])
        .output()
        .expect("fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("passes after"), "{stdout}");
    assert!(
        stdout.contains("live: red before; mutant killed"),
        "{stdout}"
    );
    assert!(
        fs::read_to_string(dir.join("main.go"))
            .expect("main.go")
            .contains("r.ParseForm()")
    );
    let plans = dir.join(".rheo").join("plans").join(&session);
    let mut accepted_witness = false;
    for entry in fs::read_dir(&plans).expect("plan receipts").flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("receipt")).expect("json");
        if value["status"] == "applied" {
            assert_eq!(value["witness"]["outcome"], "passed", "{value}");
            assert_eq!(value["witness"]["red_before"], "confirmed", "{value}");
            assert_eq!(value["witness"]["spec"]["id"], "fix-repro", "{value}");
            accepted_witness = true;
        }
    }
    assert!(accepted_witness, "fix acceptance must store a witness");

    let certificate = stdout
        .lines()
        .find_map(|line| line.strip_prefix("certificate: "))
        .expect("certificate path");
    assert!(std::path::Path::new(certificate).is_file());

    let receipt = Command::new(binary())
        .args(["receipt", "--ledger", certificate])
        .output()
        .expect("receipt");
    let receipt_out = String::from_utf8_lossy(&receipt.stdout);
    assert_eq!(receipt.status.code(), Some(0), "{receipt_out}");
    assert!(
        receipt_out.contains("live: red before; mutant killed"),
        "{receipt_out}"
    );
    assert!(receipt_out.contains("changed: 1"), "{receipt_out}");
    assert!(receipt_out.contains("frozen: 1"), "{receipt_out}");
    assert!(receipt_out.contains("main_test.go"), "{receipt_out}");

    // The frozen test file is a commitment: changing it fails the receipt.
    fs::write(dir.join("main_test.go"), "package main\n").expect("tamper frozen");
    let frozen = Command::new(binary())
        .args(["receipt", "--ledger", certificate])
        .output()
        .expect("frozen receipt");
    assert_ne!(frozen.status.code(), Some(0));
    let frozen_err = String::from_utf8_lossy(&frozen.stderr);
    assert!(frozen_err.contains("frozen"), "{frozen_err}");

    let text = fs::read_to_string(certificate).expect("ledger");
    let tampered = text.replace(
        "red_before=true;mutant_killed=true",
        "red_before=true;mutant_killed=false",
    );
    assert_ne!(tampered, text);
    fs::write(certificate, tampered).expect("tamper");
    let refused = Command::new(binary())
        .args(["receipt", "--ledger", certificate])
        .output()
        .expect("tampered receipt");
    assert_ne!(refused.status.code(), Some(0));
    let refused_err = String::from_utf8_lossy(&refused.stderr);
    assert!(
        refused_err.contains("live_test") || refused_err.contains("mutant_killed"),
        "{refused_err}"
    );

    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    assert!(
        !fs::read_to_string(dir.join("main.go"))
            .expect("main.go")
            .contains("r.ParseForm()")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_refuses_a_candidate_that_edits_a_frozen_path() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-frozen-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("frozen root");
    fs::write(dir.join("go.mod"), "module example.com/frozen\n\ngo 1.20\n").expect("go.mod");
    fs::write(
        dir.join("main.go"),
        "package main\n\nimport \"net/http\"\n\nfunc handler(w http.ResponseWriter, r *http.Request) {\n\tname := r.Form[\"name\"]\n\t_ = name\n}\n\nfunc main() {\n\thttp.HandleFunc(\"/\", handler)\n\thttp.ListenAndServe(\":0\", nil)\n}\n",
    )
    .expect("main.go");
    fs::write(
        dir.join("main_test.go"),
        "package main\n\nimport (\n\t\"net/http/httptest\"\n\t\"net/url\"\n\t\"strings\"\n\t\"testing\"\n)\n\nfunc TestForm(t *testing.T) {\n\tform := url.Values{\"name\": {\"Ada\"}}\n\treq := httptest.NewRequest(\"POST\", \"/\", strings.NewReader(form.Encode()))\n\treq.Header.Set(\"Content-Type\", \"application/x-www-form-urlencoded\")\n\trec := httptest.NewRecorder()\n\thandler(rec, req)\n\tif rec.Code != 200 || rec.Body.String() != \"hello Ada\" {\n\t\tt.Fatalf(\"status=%d body=%q\", rec.Code, rec.Body.String())\n\t}\n}\n",
    )
    .expect("main_test.go");
    let session = format!("frozen-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "go test ./...",
            "--allow-unsandboxed",
            "--frozen",
            "main.go",
            "--session",
            &session,
            "Fix the failing request",
        ])
        .output()
        .expect("frozen fix");
    assert_ne!(output.status.code(), Some(0));
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(text.contains("frozen"), "{text}");
    assert!(text.contains("main.go"), "{text}");
    assert!(
        !fs::read_to_string(dir.join("main.go"))
            .expect("main.go")
            .contains("r.ParseForm()"),
        "frozen source was edited"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn receipt_assesses_a_function_read_only() {
    let dir = root()
        .join("tmpagent")
        .join(format!("assess-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("assess root");
    let file = dir.join("area.rs");
    fs::write(&file, "pub fn area(w: f64, h: f64) -> f64 { w * h }\n").expect("area.rs");
    let target = format!("{}:area", file.display());
    let output = Command::new(binary())
        .args([
            "receipt",
            "--assess",
            &target,
            "--goal",
            "the area is nonnegative",
        ])
        .output()
        .expect("assess");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("assess:"), "{stdout}");
    assert!(stdout.contains("area"), "{stdout}");
    assert!(
        stdout.contains("goal: refused: the doc does not state the goal"),
        "{stdout}"
    );
    assert!(stdout.contains("refusal: none"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn receipt_goal_compares_the_goal_and_the_body() {
    let dir = root()
        .join("tmpagent")
        .join(format!("goal-check-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("goal root");
    let file = dir.join("dedup.rs");
    let target = format!("{}:dedup", file.display());
    let run = || {
        Command::new(binary())
            .args([
                "receipt",
                "--assess",
                &target,
                "--goal",
                "keeps the first occurrence of each x in xs",
            ])
            .output()
            .expect("goal receipt")
    };
    // The body keeps the last occurrence: a structural mismatch, not a quote.
    fs::write(
        &file,
        "/// Keeps the first occurrence of each `x` in `xs`.\npub fn dedup(xs: &[i64]) -> Vec<i64> {\n    let mut out = Vec::new();\n    for &x in xs {\n        out.retain(|&y| y != x);\n        out.push(x);\n    }\n    out\n}\n",
    )
    .expect("flawed");
    let output = run();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("goal: finding:"), "{stdout}");
    assert!(stdout.contains("vs body"), "{stdout}");
    assert!(stdout.contains("dedup.rs:2"), "{stdout}");
    assert!(stdout.contains("dedup.rs:3"), "{stdout}");
    // The BTreeSet body is the goal's operation: one key, proved.
    fs::write(
        &file,
        "/// Keeps the first occurrence of each `x` in `xs`.\npub fn dedup(xs: &[i64]) -> Vec<i64> {\n    let mut seen = std::collections::BTreeSet::new();\n    let mut out = Vec::new();\n    for &x in xs {\n        if seen.insert(x) {\n            out.push(x);\n        }\n    }\n    out\n}\n",
    )
    .expect("correct");
    let output = run();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("goal: proved"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn receipt_goal_heals_a_mismatch_read_only() {
    let dir = root()
        .join("tmpagent")
        .join(format!("goal-heal-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("heal root");
    let file = dir.join("dedup.rs");
    fs::write(
        &file,
        "/// Keeps the first occurrence of each `x` in `xs`.\npub fn dedup(xs: &[i64]) -> Vec<i64> {\n    let mut out = Vec::new();\n    for &x in xs {\n        out.retain(|&y| y != x);\n        out.push(x);\n    }\n    out\n}\n",
    )
    .expect("flawed");
    let target = format!("{}:dedup", file.display());
    let output = Command::new(binary())
        .args([
            "receipt",
            "--assess",
            &target,
            "--goal",
            "keeps the first occurrence of each x in xs",
            "--heal",
        ])
        .output()
        .expect("heal");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("goal: finding:"), "{stdout}");
    assert!(stdout.contains("heal: ok"), "{stdout}");
    assert!(stdout.contains("pub fn dedup"), "{stdout}");
    assert!(stdout.contains("seen.insert(x)"), "{stdout}");
    assert!(
        stdout.contains("keeps the first occurrence of each x in `xs`"),
        "{stdout}"
    );
    // The receipt is read-only: the source still has the flawed body.
    let text = fs::read_to_string(&file).expect("source");
    assert!(text.contains("retain"), "{text}");
    assert!(!text.contains("seen.insert"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

fn heal_fixture(name: &str, test_expects_first: bool) -> std::path::PathBuf {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("heal src");
    let package = format!("heal-fixture-{name}");
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n"
        ),
    )
    .expect("heal manifest");
    let assertion = if test_expects_first {
        "assert_eq!(dedup(&[1, 2, 1]), vec![1, 2]);"
    } else {
        "assert_eq!(dedup(&[1, 2, 1]), vec![2, 1]);"
    };
    fs::write(
        dir.join("src/lib.rs"),
        format!(
            "/// Keeps the first occurrence of each `x` in `xs`.\npub fn dedup(xs: &[i64]) -> Vec<i64> {{\n    let mut out = Vec::new();\n    for &x in xs {{\n        out.retain(|&y| y != x);\n        out.push(x);\n    }}\n    out\n}}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n\n    #[test]\n    fn covering() {{\n        {assertion}\n    }}\n}}\n"
        ),
    )
    .expect("heal lib");
    dir
}

fn case_crate(name: &str, package: &str, source: &str) -> std::path::PathBuf {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("case src");
    fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n"
        ),
    )
    .expect("case manifest");
    fs::write(dir.join("src/lib.rs"), source).expect("case lib");
    dir
}

#[test]
fn heal_writes_the_remaining_code_cases() {
    let cases = [
        (
            "quant",
            "case-quant",
            "/// Returns whether any `x` in `xs` satisfies `*x > 0`.\npub fn has_positive(xs: &[i64]) -> bool {\n    xs.iter().all(|x| *x > 0)\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn any_not_all() {\n        assert!(has_positive(&[1, -1]));\n    }\n}\n",
            "has_positive",
            "returns whether any `x` in `xs` satisfies `*x > 0`.",
            ".any(",
            ".all(",
        ),
        (
            "first",
            "case-first",
            "/// Returns the first `x` in `xs` by reference when `*x > 0`, or nothing when there is none.\npub fn first_positive(xs: &[i64]) -> Option<&i64> {\n    xs.iter().rev().find(|&x| *x > 0)\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn first_not_last() {\n        assert_eq!(first_positive(&[1, 2]), Some(&1));\n    }\n}\n",
            "first_positive",
            "returns the first `x` in `xs` by reference when `*x > 0`, or nothing when there is none.",
            ".find(",
            ".rev()",
        ),
        (
            "empty",
            "case-empty",
            "/// Returns an empty `String`.\npub fn empty() -> String {\n    String::from(\"x\")\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn is_empty() {\n        assert!(empty().is_empty());\n    }\n}\n",
            "empty",
            "returns an empty `String`.",
            "String::default()",
            "String::from",
        ),
    ];
    for (name, package, source, function, goal, expected, forbidden) in cases {
        let dir = case_crate(name, package, source);
        let file = dir.join("src/lib.rs");
        let target = format!("{}:{function}", file.display());
        let output = Command::new(binary())
            .args(["heal", &target, "--goal", goal, "--write"])
            .output()
            .expect("case heal");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(output.status.code(), Some(0), "{name}: {stdout}");
        assert!(stdout.contains("heal: admitted"), "{name}: {stdout}");
        let healed = fs::read_to_string(&file).expect("healed");
        assert!(healed.contains(expected), "{name}: {healed}");
        assert!(!healed.contains(forbidden), "{name}: {healed}");
        let test = Command::new("cargo")
            .arg("test")
            .arg("-q")
            .current_dir(&dir)
            .output()
            .expect("case test");
        assert!(
            test.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&test.stderr)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn receipt_prose_refuses_no_claim_and_finds_a_different_subject() {
    let dir = temp("prose-cases");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("prose cases");
    let no_claim = dir.join("no-claim.md");
    fs::write(&no_claim, "Hello there.\n").expect("no claim");
    let output = Command::new(binary())
        .args([
            "receipt",
            "--assess",
            no_claim.to_str().expect("path"),
            "--prose",
            "--goal",
            "the cat is black.",
        ])
        .output()
        .expect("no claim");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("status: refused"), "{stdout}");
    assert!(stdout.contains("paragraph states no claim"), "{stdout}");
    let subject = dir.join("subject.md");
    fs::write(&subject, "The cat is black.\n").expect("subject");
    let output = Command::new(binary())
        .args([
            "receipt",
            "--assess",
            subject.to_str().expect("path"),
            "--prose",
            "--goal",
            "the dog is white.",
            "--heal",
        ])
        .output()
        .expect("subject");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("status: finding"), "{stdout}");
    assert!(stdout.contains("claim: The cat is black."), "{stdout}");
    assert!(stdout.contains("heal: the dog is white."), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn receipt_goal_refuses_a_non_operation_goal() {
    let dir = temp("goal-non-op");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("non-op");
    let file = dir.join("area.rs");
    fs::write(&file, "pub fn area(w: f64, h: f64) -> f64 { w * h }\n").expect("area");
    let target = format!("{}:area", file.display());
    let output = Command::new(binary())
        .args([
            "receipt",
            "--assess",
            &target,
            "--goal",
            "the area is nonnegative",
        ])
        .output()
        .expect("non-op goal");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("goal: refused: the doc does not state the goal"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn heal_writes_a_group_by_key_mismatch() {
    let dir = temp("heal-group-by");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("group src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"heal-group-by\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("group manifest");
    let file = dir.join("src/lib.rs");
    fs::write(
        &file,
        "/// Groups each `x` in `xs` by `x % 3`.\npub fn group_by_mod3(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> {\n    let mut groups = std::collections::BTreeMap::new();\n    for &x in xs {\n        groups.entry(x % 2).or_default().push(x);\n    }\n    groups\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn groups_by_three() {\n        let groups = group_by_mod3(&[0, 1, 2, 3]);\n        assert_eq!(groups.get(&0), Some(&vec![0, 3]));\n        assert_eq!(groups.get(&1), Some(&vec![1]));\n        assert_eq!(groups.get(&2), Some(&vec![2]));\n    }\n}\n",
    )
    .expect("group lib");
    let target = format!("{}:group_by_mod3", file.display());
    let output = Command::new(binary())
        .args([
            "heal",
            &target,
            "--goal",
            "groups each x in xs by x % 3",
            "--write",
        ])
        .output()
        .expect("group heal");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("heal: admitted"), "{stdout}");
    let healed = fs::read_to_string(&file).expect("healed");
    assert!(healed.contains("groups.entry(x % 3)"), "{healed}");
    assert!(!healed.contains("x % 2"), "{healed}");
    let test = Command::new("cargo")
        .arg("test")
        .arg("-q")
        .current_dir(&dir)
        .output()
        .expect("group test");
    assert!(
        test.status.success(),
        "{}",
        String::from_utf8_lossy(&test.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn receipt_prose_goal_compares_a_claim_and_heals_it() {
    let dir = temp("prose-goal");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("prose dir");
    let file = dir.join("paragraph.md");
    fs::write(&file, "The cat is black.\n\nThe dog is brown.\n").expect("prose");
    let run = |goal: &str, heal: bool| {
        let mut args = vec![
            "receipt",
            "--assess",
            file.to_str().expect("path"),
            "--prose",
            "--goal",
            goal,
        ];
        if heal {
            args.push("--heal");
        }
        Command::new(binary())
            .args(&args)
            .output()
            .expect("prose receipt")
    };
    let finding = run("the cat is white.", true);
    let stdout = String::from_utf8_lossy(&finding.stdout);
    assert_eq!(finding.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("status: finding"), "{stdout}");
    assert!(stdout.contains("claim: The cat is black."), "{stdout}");
    assert!(stdout.contains("heal: the cat is white."), "{stdout}");
    assert!(stdout.contains("re-read: the cat is white."), "{stdout}");
    let proved = run("the dog is brown.", false);
    let stdout = String::from_utf8_lossy(&proved.stdout);
    assert_eq!(proved.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("status: proved"), "{stdout}");
    assert!(stdout.contains("claim: The dog is brown."), "{stdout}");
    let refused = run("is the cat black?", false);
    let stdout = String::from_utf8_lossy(&refused.stdout);
    assert_eq!(refused.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("status: refused"), "{stdout}");
    assert!(stdout.contains("does not project"), "{stdout}");
    // The prose receipt is read-only.
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("The cat is black.")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn receipt_goal_refuses_a_goal_that_contradicts_the_doc() {
    let dir = temp("goal-contradict");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("contradict src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"contradict-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("contradict manifest");
    let file = dir.join("src/lib.rs");
    fs::write(
        &file,
        "/// Returns `0` when `x` is empty; otherwise `x[0]`.\npub fn first(x: &[i64]) -> i64 {\n    if x.is_empty() {\n        return 0;\n    }\n    x[0]\n}\n",
    )
    .expect("contradict lib");
    let target = format!("{}:first", file.display());
    let goal = "returns None when x is empty; otherwise x[0]";
    let assess = Command::new(binary())
        .args(["receipt", "--assess", &target, "--goal", goal])
        .output()
        .expect("assess");
    let stdout = String::from_utf8_lossy(&assess.stdout);
    assert!(stdout.contains("goal: contradicted:"), "{stdout}");
    assert!(stdout.contains("vs doc"), "{stdout}");
    let heal = Command::new(binary())
        .args(["heal", &target, "--goal", goal, "--write"])
        .output()
        .expect("heal");
    let stdout = String::from_utf8_lossy(&heal.stdout);
    assert_ne!(heal.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("heal: refused"), "{stdout}");
    assert!(stdout.contains("contradicts the doc"), "{stdout}");
    assert!(fs::read_to_string(&file).unwrap().contains("return 0"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn heal_previews_and_writes_a_goal_mismatch() {
    let dir = heal_fixture("heal-preview", true);
    let file = dir.join("src/lib.rs");
    let target = format!("{}:dedup", file.display());
    let goal = "keeps the first occurrence of each x in xs";
    let preview = Command::new(binary())
        .args(["heal", &target, "--goal", goal])
        .output()
        .expect("heal preview");
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert_eq!(preview.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("heal: preview"), "{stdout}");
    assert!(stdout.contains("-pub fn dedup"), "{stdout}");
    assert!(stdout.contains("+pub fn dedup"), "{stdout}");
    assert!(
        fs::read_to_string(&file).unwrap().contains("retain"),
        "a preview wrote the file"
    );
    let write = Command::new(binary())
        .args(["heal", &target, "--goal", goal, "--write"])
        .output()
        .expect("heal write");
    let stdout = String::from_utf8_lossy(&write.stdout);
    assert_eq!(write.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("heal: admitted"), "{stdout}");
    let healed = fs::read_to_string(&file).unwrap();
    assert!(healed.contains("seen.insert(x)"), "{healed}");
    assert!(!healed.contains("retain"), "{healed}");
    let test = Command::new("cargo")
        .arg("test")
        .arg("-q")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(
        test.status.success(),
        "{}",
        String::from_utf8_lossy(&test.stderr)
    );
    let receipt_path = fs::read_dir(dir.join(".rheo/heal"))
        .expect("heal receipt dir")
        .next()
        .expect("heal receipt")
        .expect("heal receipt entry")
        .path();
    let receipt = fs::read_to_string(&receipt_path).expect("heal receipt text");
    assert!(receipt.contains("\"semantics\": \"heal/v1\""), "{receipt}");
    assert!(receipt.contains("\"test\": \"passed\""), "{receipt}");
    assert!(receipt.contains("\"restored\": false"), "{receipt}");
    assert!(receipt.contains("\"goal_key\""), "{receipt}");
    assert!(receipt.contains("\"body_key_before\""), "{receipt}");
    let verified = Command::new(binary())
        .args(["receipt", "--ledger", receipt_path.to_str().expect("path")])
        .output()
        .expect("verify receipt");
    let stdout = String::from_utf8_lossy(&verified.stdout);
    assert_eq!(verified.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("status: admitted"), "{stdout}");
    // A digest-valid receipt with a wrong recorded key must refuse: the keys
    // are recomputed from the source, not trusted.
    let mut value: serde_json::Value = serde_json::from_str(&receipt).expect("receipt json");
    value["body_key_after"] = serde_json::json!("wrong");
    fs::write(
        &receipt_path,
        serde_json::to_string_pretty(&value).expect("tampered json"),
    )
    .expect("tamper receipt");
    let tampered = Command::new(binary())
        .args(["receipt", "--ledger", receipt_path.to_str().expect("path")])
        .output()
        .expect("tampered receipt");
    assert_ne!(tampered.status.code(), Some(0));
    let stderr = String::from_utf8_lossy(&tampered.stderr);
    assert!(stderr.contains("key"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn heal_restores_when_the_covering_test_is_red() {
    let dir = heal_fixture("heal-restore", false);
    let file = dir.join("src/lib.rs");
    let target = format!("{}:dedup", file.display());
    let output = Command::new(binary())
        .args([
            "heal",
            &target,
            "--goal",
            "keeps the first occurrence of each x in xs",
            "--write",
        ])
        .output()
        .expect("heal write");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_ne!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("heal: restored"), "{stdout}");
    let source = fs::read_to_string(&file).unwrap();
    assert!(source.contains("retain"), "{source}");
    assert!(!source.contains("seen.insert"), "{source}");
    let receipt_path = fs::read_dir(dir.join(".rheo/heal"))
        .expect("heal receipt dir")
        .next()
        .expect("heal receipt")
        .expect("heal receipt entry")
        .path();
    let receipt = fs::read_to_string(&receipt_path).expect("heal receipt text");
    assert!(receipt.contains("\"test\": \"failed\""), "{receipt}");
    assert!(receipt.contains("\"restored\": true"), "{receipt}");
    let verified = Command::new(binary())
        .args(["receipt", "--ledger", receipt_path.to_str().expect("path")])
        .output()
        .expect("verify receipt");
    let stdout = String::from_utf8_lossy(&verified.stdout);
    assert_eq!(verified.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("status: restored"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn demo_runs_the_six_acts_on_a_pinned_repo() {
    let dir = case_crate(
        "demo-six",
        "demo-six",
        "/// Keeps the first occurrence of each `x` in `xs`.\npub fn dedup(xs: &[i64]) -> Vec<i64> {\n    let mut out = Vec::new();\n    for &x in xs {\n        out.retain(|&y| y != x);\n        out.push(x);\n    }\n    out\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn keeps_the_first_occurrence() {\n        assert_eq!(dedup(&[1, 2, 1]), vec![1, 2]);\n    }\n}\n",
    );
    fs::write(
        dir.join("demo.json"),
        r#"{
  "file": "src/lib.rs",
  "function": "dedup",
  "goal": "keeps the first occurrence of each x in xs",
  "generate": "add a function named group_by_mod3(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> that groups each x in xs by x % 3 to src/lib.rs"
}"#,
    )
    .expect("demo manifest");
    let output = Command::new(binary())
        .args(["demo", dir.to_str().expect("path")])
        .output()
        .expect("demo");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    for act in ["observe: ok", "summarize: ok", "compact: canonical"] {
        assert!(stdout.contains(act), "{stdout}");
    }
    assert!(stdout.contains("verify: finding"), "{stdout}");
    assert!(stdout.contains("heal: admitted"), "{stdout}");
    assert!(stdout.contains("generate: ok"), "{stdout}");
    assert!(stdout.contains("unsupported: 0"), "{stdout}");
    assert!(stdout.contains("acts: 6/6"), "{stdout}");
    let test = Command::new("cargo")
        .arg("test")
        .arg("-q")
        .current_dir(&dir)
        .output()
        .expect("demo suite");
    assert!(
        test.status.success(),
        "{}",
        String::from_utf8_lossy(&test.stderr)
    );
    let healed = fs::read_to_string(dir.join("src/lib.rs")).expect("healed source");
    assert!(healed.contains("seen.insert(x)"), "{healed}");
    assert!(healed.contains("group_by_mod3"), "{healed}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn receipt_core_is_a_lossy_code_projection() {
    let file = root().join("crates/rheo-read/src/ops.rs");
    let output = Command::new(binary())
        .args([
            "receipt",
            "--assess",
            &file.display().to_string(),
            "--core",
            "--json",
        ])
        .output()
        .expect("core assess");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("core json");
    assert_eq!(value["core"], true);
    assert_eq!(value["lossy"], true);
    assert_eq!(value["refusal"], "none");
    assert!(
        value["source_chars"].as_u64().unwrap() > value["core_chars"].as_u64().unwrap(),
        "{stdout}"
    );
    assert!(
        value["reduction_percent"].as_f64().unwrap() > 50.0,
        "{stdout}"
    );
}

#[test]
fn fix_uses_an_lsp_code_action_and_undo_restores_it() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-lsp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fix root");
    fs::write(dir.join("go.mod"), "module example.com/lspfix\n\ngo 1.20\n").expect("go.mod");
    fs::write(
        dir.join("main.go"),
        "package main\n\nimport \"net/http\"\n\nfunc handler(w http.ResponseWriter, r *http.Request) {\n\tfmt.Println(\"hello\")\n\tw.Write([]byte(\"ok\"))\n}\n\nfunc main() {\n\thttp.HandleFunc(\"/\", handler)\n\thttp.ListenAndServe(\":0\", nil)\n}\n",
    )
    .expect("main.go");
    let session = format!("fix-lsp-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "go build ./...",
            "--allow-unsandboxed",
            "--lsp",
            "go",
            "--session",
            &session,
            "Fix the failing request",
        ])
        .output()
        .expect("fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("LSP code action"), "{stdout}");
    assert!(
        fs::read_to_string(dir.join("main.go"))
            .expect("main.go")
            .contains("\"fmt\"")
    );

    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    assert!(
        !fs::read_to_string(dir.join("main.go"))
            .expect("main.go")
            .contains("\"fmt\"")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_repairs_a_rust_missing_import_and_undo_restores_it() {
    let Ok(server) = Command::new("rust-analyzer").arg("--version").output() else {
        eprintln!("skip: rust-analyzer not installed");
        return;
    };
    if !server.status.success() {
        eprintln!("skip: rust-analyzer not usable");
        return;
    }
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-rust-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("fix root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"lspfix\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("Cargo.toml");
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    let _ = Path::new(\"x\");\n}\n",
    )
    .expect("main.rs");
    let session = format!("fix-rust-{}", std::process::id());
    let trace = dir.join("candidates.jsonl");
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "cargo check",
            "--allow-unsandboxed",
            "--lsp",
            "rust",
            "--trace",
            trace.to_str().expect("trace path"),
            "--session",
            &session,
            "Fix the failing request",
        ])
        .output()
        .expect("fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stdout.contains("LSP code action") || stdout.contains("source:"),
        "{stdout}"
    );
    assert!(
        fs::read_to_string(dir.join("src/main.rs"))
            .expect("main.rs")
            .contains("std::path::Path"),
        "{stdout}"
    );
    let traced = fs::read_to_string(&trace).expect("trace");
    assert!(traced.contains("\"chosen\":true"), "{traced}");
    assert!(traced.contains("\"attempt\":1"), "{traced}");
    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    assert!(
        !fs::read_to_string(dir.join("src/main.rs"))
            .expect("main.rs")
            .contains("std::path::Path")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_falls_back_to_rust_compiler_suggestions() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-rust-compiler-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("fix root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"lspfix\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("Cargo.toml");
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    let _ = Path::new(\"x\");\n}\n",
    )
    .expect("main.rs");
    let session = format!("fix-rust-compiler-{}", std::process::id());
    let output = Command::new(binary())
        .env("RHEO_RUST_ANALYZER", "/nonexistent")
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "cargo check",
            "--allow-unsandboxed",
            "--lsp",
            "rust",
            "--session",
            &session,
            "Fix the failing request",
        ])
        .output()
        .expect("fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("compiler suggestion"), "{stdout}");
    assert!(
        fs::read_to_string(dir.join("src/main.rs"))
            .expect("main.rs")
            .contains("std::path::Path")
    );
    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    let _ = fs::remove_dir_all(&dir);
}

const SARIF_MISSING_TYPE: &str = r#"{
  "version": "2.1.0",
  "runs": [{
    "results": [{
      "ruleId": "missing-type",
      "level": "error",
      "message": {"text": "Widget is not in scope"},
      "fixes": [{
        "description": {"text": "Define Widget"},
        "artifactChanges": [{
          "artifactLocation": {"uri": "src/main.rs"},
          "replacements": [{
            "deletedRegion": {"startLine": 1, "startColumn": 1, "endLine": 1, "endColumn": 1},
            "insertedContent": {"text": "struct Widget;\n\n"}
          }]
        }]
      }]
    }]
  }]
}"#;

#[test]
fn fix_applies_a_sarif_fix_and_undo_restores_it() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-sarif-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("fix root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"sariffix\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("Cargo.toml");
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    let _ = Widget;\n}\n",
    )
    .expect("main.rs");
    fs::write(dir.join("sarif.json"), SARIF_MISSING_TYPE).expect("sarif");
    let session = format!("fix-sarif-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "cargo check",
            "--allow-unsandboxed",
            "--lsp",
            "none",
            "--sarif",
            "sarif.json",
            "--session",
            &session,
            "Fix the failing request",
        ])
        .output()
        .expect("fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("source: SARIF fix"), "{stdout}");
    assert!(
        fs::read_to_string(dir.join("src/main.rs"))
            .expect("main.rs")
            .contains("struct Widget")
    );
    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    assert!(
        !fs::read_to_string(dir.join("src/main.rs"))
            .expect("main.rs")
            .contains("struct Widget")
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_reads_a_sarif_log_printed_by_the_red_reproduction() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-sarif-auto-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fix root");
    fs::write(dir.join("note.txt"), "broken\n").expect("note");
    fs::write(
        dir.join("sarif.json"),
        r#"{
  "version": "2.1.0",
  "runs": [{
    "results": [{
      "ruleId": "note",
      "level": "error",
      "message": {"text": "note says broken"},
      "fixes": [{
        "description": {"text": "Write fixed"},
        "artifactChanges": [{
          "artifactLocation": {"uri": "note.txt"},
          "replacements": [{
            "deletedRegion": {"startLine": 1, "startColumn": 1, "endLine": 1, "endColumn": 7},
            "insertedContent": {"text": "fixed"}
          }]
        }]
      }]
    }]
  }]
}"#,
    )
    .expect("sarif");
    let session = format!("fix-sarif-auto-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "sh -c \"grep -q fixed note.txt || { echo 'analyzer: 1 issue'; cat sarif.json >&2; exit 1; }\"",
            "--allow-unsandboxed",
            "--lsp",
            "none",
            "--session",
            &session,
            "Fix the failing request",
        ])
        .output()
        .expect("fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("source: SARIF fix"), "{stdout}");
    assert_eq!(
        fs::read_to_string(dir.join("note.txt")).expect("note"),
        "fixed\n"
    );
    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(dir.join("note.txt")).expect("note"),
        "broken\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_returns_unknown_for_sarif_without_fixes() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-sarif-empty-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fix root");
    fs::write(dir.join("note.txt"), "broken\n").expect("note");
    fs::write(
        dir.join("sarif.json"),
        r#"{
  "version": "2.1.0",
  "runs": [{
    "results": [{
      "ruleId": "note",
      "level": "error",
      "message": {"text": "note says broken"}
    }]
  }]
}"#,
    )
    .expect("sarif");
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "sh -c \"grep -q fixed note.txt\"",
            "--allow-unsandboxed",
            "--lsp",
            "none",
            "--sarif",
            "sarif.json",
            "Fix the failing request",
        ])
        .output()
        .expect("fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("unknown"), "{stdout}");
    assert_eq!(
        fs::read_to_string(dir.join("note.txt")).expect("note"),
        "broken\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_fix_uses_the_multi_step_planner_when_one_action_is_not_enough() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-plan-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("fix root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"planfix\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("Cargo.toml");
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    let _ = Path::new(\"x\");\n    let _: HashMap<String, String> = HashMap::new();\n}\n",
    )
    .expect("main.rs");
    let session = format!("fix-plan-{}", std::process::id());
    let output = Command::new(binary())
        .env("RHEO_RUST_ANALYZER", "/nonexistent")
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--allow-unsandboxed",
            "--lsp",
            "rust",
            "--session",
            &session,
            "Fix the failing imports",
        ])
        .output()
        .expect("ask fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("multi-step repair plan"), "{stdout}");
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    assert!(source.contains("std::path::Path"), "{source}");
    assert!(source.contains("std::collections::HashMap"), "{source}");

    let certificate = stdout
        .lines()
        .find_map(|line| line.strip_prefix("certificate: "))
        .expect("certificate path");
    assert!(std::path::Path::new(certificate).is_file());

    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    assert!(!source.contains("std::path::Path"), "{source}");
    assert!(!source.contains("std::collections::HashMap"), "{source}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_refuses_a_repair_request_without_a_project_root() {
    let output = Command::new(binary())
        .args(["ask", "Fix the failing imports"])
        .output()
        .expect("ask");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_ne!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(
        stderr.contains("repair request needs") || stdout.contains("repair request needs"),
        "{stdout}{stderr}"
    );
}

#[test]
fn ask_fix_plans_two_lsp_imports_when_go_is_available() {
    let Ok(server) = Command::new("gopls").arg("version").output() else {
        eprintln!("skip: gopls not installed");
        return;
    };
    if !server.status.success() {
        eprintln!("skip: gopls not usable");
        return;
    }
    let started = std::time::Instant::now();
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-lsp-plan-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fix root");
    fs::write(
        dir.join("go.mod"),
        "module example.com/lspmulti\n\ngo 1.20\n",
    )
    .expect("go.mod");
    fs::write(
        dir.join("main.go"),
        "package main\n\nfunc main() {\n\tfmt.Println(os.Getenv(\"HOME\"))\n}\n",
    )
    .expect("main.go");
    let session = format!("fix-lsp-plan-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "go build ./...",
            "--allow-unsandboxed",
            "--lsp",
            "go",
            "--session",
            &session,
            "Fix the missing imports",
        ])
        .output()
        .expect("ask fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let source = fs::read_to_string(dir.join("main.go")).expect("main.go");
    assert!(source.contains("\"fmt\""), "{source}");
    assert!(source.contains("\"os\""), "{source}");

    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    let source = fs::read_to_string(dir.join("main.go")).expect("main.go");
    assert!(!source.contains("\"fmt\""), "{source}");
    let _ = fs::remove_dir_all(&dir);
    eprintln!("gopls plan: {:?}", started.elapsed());
}

#[test]
fn ask_fix_imports_a_python_name_from_completion_when_pyright_is_available() {
    let Ok(server) = Command::new("pyright").arg("--version").output() else {
        eprintln!("skip: pyright not installed");
        return;
    };
    if !server.status.success() {
        eprintln!("skip: pyright not usable");
        return;
    }
    let started = std::time::Instant::now();
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-pyright-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fix root");
    fs::write(
        dir.join("main.py"),
        "def main():\n    print(Pattern)\n\n\nif __name__ == \"__main__\":\n    main()\n",
    )
    .expect("main.py");
    let session = format!("fix-pyright-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "python3 main.py",
            "--allow-unsandboxed",
            "--lsp",
            "python",
            "--session",
            &session,
            "Fix the undefined name",
        ])
        .output()
        .expect("ask fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let source = fs::read_to_string(dir.join("main.py")).expect("main.py");
    assert!(source.contains("import Pattern"), "{source}");

    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    let source = fs::read_to_string(dir.join("main.py")).expect("main.py");
    assert!(!source.contains("import Pattern"), "{source}");
    let _ = fs::remove_dir_all(&dir);
    eprintln!("pyright auto-import: {:?}", started.elapsed());
}

#[test]
fn ask_fix_uses_compiler_suggestions_when_lsp_is_disabled() {
    let started = std::time::Instant::now();
    let dir = PathBuf::from("/tmp/opencode")
        .join("rheo-cli")
        .join(format!("agent-fix-no-lsp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("fix root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"no_lsp\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("Cargo.toml");
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    let x = 1\n    println!(\"{}\", x);\n}\n",
    )
    .expect("main.rs");
    let session = format!("fix-no-lsp-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "cargo check",
            "--lsp",
            "none",
            "--allow-unsandboxed",
            "--session",
            &session,
            "Fix the failing code",
        ])
        .output()
        .expect("ask fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    assert!(source.contains("let x = 1;"), "{source}");
    let _ = fs::remove_dir_all(&dir);
    eprintln!("compiler-only fix: {:?}", started.elapsed());
}

#[test]
fn ask_fix_changes_a_private_item_across_files_when_rust_analyzer_is_available() {
    let Ok(server) = Command::new("rust-analyzer").arg("--version").output() else {
        eprintln!("skip: rust-analyzer not installed");
        return;
    };
    if !server.status.success() {
        eprintln!("skip: rust-analyzer not usable");
        return;
    }
    let started = std::time::Instant::now();
    let dir = PathBuf::from("/tmp/opencode")
        .join("rheo-cli")
        .join(format!("agent-fix-cross-file-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("fix root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"cross_file\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("Cargo.toml");
    fs::write(
        dir.join("src/main.rs"),
        "mod util;\n\nfn main() {\n    println!(\"{}\", util::helper());\n}\n",
    )
    .expect("main.rs");
    fs::write(dir.join("src/util.rs"), "fn helper() -> i32 {\n    42\n}\n").expect("util.rs");
    let session = format!("fix-cross-file-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "cargo check",
            "--lsp",
            "auto",
            "--allow-unsandboxed",
            "--session",
            &session,
            "Fix the failing code",
        ])
        .env("CARGO_HOME", dir.join("cargo-home"))
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output()
        .expect("ask fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let source = fs::read_to_string(dir.join("src/util.rs")).expect("util.rs");
    assert!(source.contains("pub(crate) fn helper"), "{source}");
    let _ = fs::remove_dir_all(&dir);
    eprintln!("cross-file visibility fix: {:?}", started.elapsed());
}

#[test]
fn code_a_typescript_function_writes_a_typed_file() {
    // A prose construct names its destination and its language; the file it
    // writes must type-check under the strictest ordinary flags.
    let Ok(tsc) = Command::new("tsc").arg("--version").output() else {
        eprintln!("skip: tsc not installed");
        return;
    };
    if !tsc.status.success() {
        eprintln!("skip: tsc not usable");
        return;
    }
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("construct root");
    let output = Command::new(binary())
        .args([
            "-p",
            "Code a typescript function named doubled that maps each value in values to value * 2 in tool.ts",
            "--root",
            dir.to_str().expect("path"),
        ])
        .output()
        .expect("construct");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(!stdout.contains("library:"), "{stdout}");
    let path = dir.join("tool.ts");
    let source = fs::read_to_string(&path).expect("the construct writes the named file");
    assert!(
        source.contains("export function doubled(values: number[]): number[]"),
        "{source}"
    );
    let check = Command::new("tsc")
        .args(["--noEmit", "--strict", path.to_str().expect("source path")])
        .output()
        .expect("tsc");
    assert!(
        check.status.success(),
        "{}{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn code_a_rust_join_function_writes_a_compiling_file() {
    // A join is a collection law: the agent writes the function and its own
    // verification compiles it in the crate it names.
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-join-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("construct root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"join_probe\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .expect("Cargo.toml");
    fs::write(dir.join("src/lib.rs"), "").expect("lib.rs");
    let output = Command::new(binary())
        .args([
            "-p",
            "add a function named join_tags(parts: &[&str]) -> String that returns the `parts` joined by comma in joined.rs",
            "--root",
            dir.to_str().expect("path"),
        ])
        .output()
        .expect("construct");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let path = dir.join("joined.rs");
    let source = fs::read_to_string(&path).expect("the construct writes the named file");
    assert!(source.contains("parts.join(\", \")"), "{source}");
    let _ = fs::remove_dir_all(&dir);
}
#[test]
fn a_literal_join_request_delegates_and_refuses_without_a_signature() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-code-literal-join-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("construct root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"literal_join\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .expect("Cargo.toml");
    fs::write(dir.join("src/lib.rs"), "").expect("lib.rs");
    // The builder's own literal wrapper is spelling: the join law builds it.
    let output = Command::new(binary())
        .args([
            "-p",
            "Make a rust function named join_tags(tags: &[&str]) -> String that returns a string that contains the tags joined by commas in src/join_literal.rs",
            "--root",
            dir.to_str().expect("path"),
        ])
        .output()
        .expect("construct");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let source = fs::read_to_string(dir.join("src/join_literal.rs")).expect("written");
    assert!(source.contains("tags.join(\", \")"), "{source}");
    // An unbound collection is a named refusal, not a guessed split.
    let refused = Command::new(binary())
        .args([
            "-p",
            "Make a rust function named parse_tags that returns a string that contains the tags joined by commas",
            "--root",
            dir.to_str().expect("path"),
        ])
        .output()
        .expect("construct");
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_ne!(refused.status.code(), Some(0), "{message}");
    assert!(
        message.contains("join needs the declared signature"),
        "{message}"
    );
    let _ = fs::remove_dir_all(&dir);
}
#[test]
fn a_filter_join_request_writes_a_compiling_function() {
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-filter-join-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("construct root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"filter_join\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .expect("Cargo.toml");
    fs::write(dir.join("src/lib.rs"), "").expect("lib.rs");
    let output = Command::new(binary())
        .args([
            "-p",
            "add a function named join_positives(xs: &[&str]) -> String that keeps each x in xs when x.len() > 0, then joins the results with comma in join.rs",
            "--root",
            dir.to_str().expect("path"),
        ])
        .output()
        .expect("construct");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let source = fs::read_to_string(dir.join("join.rs")).expect("written");
    assert!(
        source.contains(".filter(|x| x.len() > 0).cloned()"),
        "{source}"
    );
    assert!(source.contains(".join(\", \")"), "{source}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_typescript_filter_join_request_typechecks() {
    let Ok(tsc) = Command::new("tsc").arg("--version").output() else {
        eprintln!("skip: tsc not installed");
        return;
    };
    if !tsc.status.success() {
        eprintln!("skip: tsc not usable");
        return;
    }
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-filter-join-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("construct root");
    let output = Command::new(binary())
        .args([
            "-p",
            "add a function named joinNonempty(xs: string[]): string that keeps each x in xs when x.length > 0, then joins the results with comma in join.ts",
            "--root",
            dir.to_str().expect("path"),
        ])
        .output()
        .expect("construct");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let path = dir.join("join.ts");
    let source = fs::read_to_string(&path).expect("written");
    assert!(
        source.contains(".filter((x) => x.length > 0).join(',')"),
        "{source}"
    );
    let check = Command::new("tsc")
        .args(["--noEmit", "--strict", path.to_str().expect("path")])
        .output()
        .expect("tsc");
    assert!(
        check.status.success(),
        "{}{}",
        String::from_utf8_lossy(&check.stdout),
        String::from_utf8_lossy(&check.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}
#[test]
fn ask_fix_imports_a_local_typescript_name_when_the_server_is_available() {
    let Ok(tsc) = Command::new("tsc").arg("--version").output() else {
        eprintln!("skip: tsc not installed");
        return;
    };
    let Ok(server) = Command::new("typescript-language-server")
        .arg("--version")
        .output()
    else {
        eprintln!("skip: typescript-language-server not installed");
        return;
    };
    if !tsc.status.success() || !server.status.success() {
        eprintln!("skip: TypeScript tools not usable");
        return;
    }
    if !plugin_lsp::typescript_server_available(std::path::Path::new(".")) {
        eprintln!("skip: no usable tsserver.js (TypeScript 7 ships none)");
        return;
    }
    let started = std::time::Instant::now();
    let dir = root()
        .join("tmpagent")
        .join(format!("agent-fix-typescript-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("fix root");
    fs::write(
        dir.join("tsconfig.json"),
        "{\"compilerOptions\":{\"target\":\"es2020\",\"module\":\"commonjs\",\"strict\":true},\"include\":[\"*.ts\"]}\n",
    )
    .expect("tsconfig.json");
    fs::write(
        dir.join("util.ts"),
        "export function greet(): string {\n    return \"hello\";\n}\n",
    )
    .expect("util.ts");
    fs::write(dir.join("main.ts"), "console.log(greet());\n").expect("main.ts");
    let session = format!("fix-typescript-{}", std::process::id());
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "tsc --noEmit",
            "--lsp",
            "typescript",
            "--allow-unsandboxed",
            "--session",
            &session,
            "Fix the missing import",
        ])
        .output()
        .expect("ask fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let source = fs::read_to_string(dir.join("main.ts")).expect("main.ts");
    assert!(source.contains("from \"./util\""), "{source}");

    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("path"),
            "--session",
            &session,
        ])
        .output()
        .expect("undo");
    assert_eq!(undo.status.code(), Some(0));
    let source = fs::read_to_string(dir.join("main.ts")).expect("main.ts");
    assert!(!source.contains("from \"./util\""), "{source}");
    let _ = fs::remove_dir_all(&dir);
    eprintln!("typescript import fix: {:?}", started.elapsed());
}

#[test]
fn a_code_generation_prompt_without_a_source_refuses() {
    let dir = temp("code-intent");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("root");
    let output = Command::new(binary())
        .args([
            "-p",
            "Import Bevy crate in a new rust project that creates a window that displays a blue square",
            "--root",
            dir.to_str().expect("path"),
        ])
        .output()
        .expect("code intent");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!("{stdout}{stderr}");
    assert!(text.contains("no attested code plan"), "{text}");
    assert!(!text.contains("library:"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_refuses_a_repro_that_exceeds_its_budget() {
    let dir = temp("timeout");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("timeout root");
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "sleep 2",
            "--timeout",
            "1",
            "--allow-unsandboxed",
            "Fix the failing code",
        ])
        .output()
        .expect("timeout fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!("{stdout}{stderr}");
    assert_ne!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("exceeded 1s"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_restores_the_tree_when_the_green_repro_exceeds_its_budget() {
    let dir = PathBuf::from("/tmp/opencode")
        .join("rheo-cli")
        .join(format!("agent-timeout-restore-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("timeout root");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"timeout_restore\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("Cargo.toml");
    fs::write(
        dir.join("src/main.rs"),
        "fn main() {\n    let x = 1\n    println!(\"{}\", x);\n}\n",
    )
    .expect("main.rs");
    fs::write(
        dir.join("repro.sh"),
        "#!/bin/sh\nif grep -q ';' src/main.rs; then sleep 2; exit 0; fi\nexit 1\n",
    )
    .expect("repro.sh");
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "sh repro.sh",
            "--timeout",
            "1",
            "--lsp",
            "none",
            "--allow-unsandboxed",
            "Fix the failing code",
        ])
        .env("CARGO_HOME", dir.join("cargo-home"))
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output()
        .expect("timeout restore fix");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!("{stdout}{stderr}");
    assert_ne!(output.status.code(), Some(0), "{text}");
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    assert!(source.contains("let x = 1\n"), "{source}");
    assert!(!source.contains("let x = 1;"), "{source}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fix_refuses_below_the_disk_floor() {
    let dir = temp("disk-floor");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("disk root");
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "true",
            "--min-free-mb",
            "999999999",
            "--allow-unsandboxed",
            "Fix the failing code",
        ])
        .output()
        .expect("disk floor");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!("{stdout}{stderr}");
    assert_ne!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("disk budget"), "{text}");
    assert!(text.contains("MB floor"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_open_query_binds_variables_in_one_scan() {
    let dir = temp("open-query");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("open query temp");
    let program = dir.join("bank.rhl");
    fs::write(
        &program,
        "sort case.\nsort diagnostic.\npred has(case, diagnostic).\n\
         fact @src(\"t\") has(c_alpha, e_one).\n\
         fact @src(\"t\") has(c_beta, e_one).\n",
    )
    .expect("program");
    let output = Command::new(binary())
        .arg(&program)
        .arg("--json")
        .arg("-p")
        .arg("has(?c, e_one)")
        .output()
        .expect("open query");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"status\":\"proven\""), "{stdout}");
    assert!(
        stdout.contains("\"binding\":{\"c\":\"c_alpha\"}"),
        "{stdout}"
    );
    assert!(
        stdout.contains("\"binding\":{\"c\":\"c_beta\"}"),
        "{stdout}"
    );

    let empty = Command::new(binary())
        .arg(&program)
        .arg("-p")
        .arg("has(?c, e_two)")
        .output()
        .expect("empty scan");
    let stdout = String::from_utf8_lossy(&empty.stdout);
    assert_eq!(empty.status.code(), Some(1), "{stdout}");
    assert!(stdout.contains("[no match]"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_workspace_never_runs_cargo() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp("python-no-cargo");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).expect("bin");
    fs::write(dir.join("pyproject.toml"), "[project]\nname = \"probe\"\n").expect("manifest");
    fs::write(dir.join("main.py"), "def add(a, b):\n    return a + b\n").expect("main.py");
    let marker = dir.join("cargo.ran");
    let cargo = dir.join("bin/cargo");
    fs::write(
        &cargo,
        format!("#!/bin/sh\ntouch {}\nexit 1\n", marker.display()),
    )
    .expect("fake cargo");
    let mut mode = fs::metadata(&cargo).expect("mode").permissions();
    mode.set_mode(0o755);
    fs::set_permissions(&cargo, mode).expect("chmod");

    let path = format!(
        "{}:/usr/bin:/bin",
        dir.join("bin").to_str().expect("bin path")
    );
    let output = Command::new(binary())
        .args([
            "ask",
            "--root",
            dir.to_str().expect("path"),
            "--repro",
            "/bin/false",
            "--lsp",
            "auto",
            "--allow-unsandboxed",
            "--session",
            "python-no-cargo",
            "Fix the failing code",
        ])
        .env("PATH", &path)
        .output()
        .expect("ask fix");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!marker.exists(), "cargo ran in a Python workspace: {text}");
    assert_ne!(output.status.code(), Some(0), "{text}");

    // The same fake cargo proves the check can see a Rust workspace.
    let rust = temp("rust-runs-cargo");
    let _ = fs::remove_dir_all(&rust);
    fs::create_dir_all(rust.join("bin")).expect("rust bin");
    fs::create_dir_all(rust.join("src")).expect("rust src");
    fs::write(
        rust.join("Cargo.toml"),
        "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("cargo manifest");
    fs::write(
        rust.join("src/lib.rs"),
        "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n",
    )
    .expect("lib.rs");
    let rust_marker = rust.join("cargo.ran");
    let rust_cargo = rust.join("bin/cargo");
    fs::write(
        &rust_cargo,
        format!("#!/bin/sh\ntouch {}\nexit 1\n", rust_marker.display()),
    )
    .expect("fake cargo");
    let mut mode = fs::metadata(&rust_cargo).expect("mode").permissions();
    mode.set_mode(0o755);
    fs::set_permissions(&rust_cargo, mode).expect("chmod");
    let rust_path = format!(
        "{}:/usr/bin:/bin",
        rust.join("bin").to_str().expect("bin path")
    );
    let rust_output = Command::new(binary())
        .args([
            "ask",
            "--root",
            rust.to_str().expect("path"),
            "--repro",
            "/bin/false",
            "--lsp",
            "auto",
            "--allow-unsandboxed",
            "--session",
            "rust-runs-cargo",
            "Fix the failing code",
        ])
        .env("PATH", &rust_path)
        .output()
        .expect("ask fix rust");
    let rust_text = format!(
        "{}{}",
        String::from_utf8_lossy(&rust_output.stdout),
        String::from_utf8_lossy(&rust_output.stderr)
    );
    assert!(
        rust_marker.exists(),
        "cargo did not run in a Rust workspace: {rust_text}"
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&rust);
}

#[test]
fn a_named_callable_reads_and_explains_its_binding_site() {
    let file = root().join("tmpagent/ts-edit-demo/src/label.test.ts");
    if !file.is_file() {
        eprintln!("skip: tmpagent fixture absent");
        return;
    }
    let output = Command::new(binary())
        .arg("ask")
        .arg(format!("check {}", file.display()))
        .output()
        .expect("check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("1 functions, 1 exact"), "{stdout}");
    assert!(
        !stdout.contains("the file names functions but none was read"),
        "{stdout}"
    );
    let output = Command::new(binary())
        .arg("ask")
        .arg(format!("explain {}:test(\"label\")", file.display()))
        .output()
        .expect("explain");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(
        stdout.contains("`test(\"label\")` then `assert.equal(label(\"a\"), \"first\")`"),
        "{stdout}"
    );
}

#[test]
fn a_receipt_inherits_the_workspace_policy() {
    let dir = std::env::temp_dir().join("rheo-receipt-policy");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"policy-site\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn add(a: i64, b: i64) -> i64 {\n    a + b\n}\n",
    )
    .expect("lib");
    let policy = dir.join("rheo.toml");
    fs::write(
        &policy,
        "frozen = [\"src/lib.rs\"]\ntest = \"cargo test\"\nwrite = false\nstrict = true\n",
    )
    .expect("policy");
    let run = || {
        Command::new(binary())
            .args(["receipt", "--assess", "src/lib.rs", "--json"])
            .current_dir(&dir)
            .output()
            .expect("receipt")
    };
    let first = String::from_utf8_lossy(&run().stdout).into_owned();
    assert!(first.contains("\"strict\": true"), "{first}");
    let digest = first
        .split("\"digest\": \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("policy digest")
        .to_string();
    fs::write(
        &policy,
        "frozen = [\"src/lib.rs\"]\ntest = \"cargo test\"\nwrite = false\nstrict = false\n",
    )
    .expect("tamper");
    let second = String::from_utf8_lossy(&run().stdout).into_owned();
    assert!(
        !second.contains(&digest),
        "a tampered policy kept the digest: {digest}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_workspace_policy_enforces_frozen_write_and_test() {
    let dir = std::env::temp_dir().join("rheo-policy-enforce");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::create_dir_all(dir.join("tests")).expect("tests");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"policy-enforce\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let source = "pub fn accepts(energy: f64) -> bool {\n    if energy >= 1.75 && energy >= 1.8 {\n        true\n    } else {\n        false\n    }\n}\n";
    let lib = dir.join("src/lib.rs");
    fs::write(&lib, source).expect("lib");
    fs::write(
        dir.join("tests/behaviour.rs"),
        "#[test]\nfn accepts_the_documented_energy() {\n    assert!(!policy_enforce::accepts(1.75));\n    assert!(policy_enforce::accepts(1.8));\n}\n",
    )
    .expect("test");
    let run = |prompt: &str| {
        Command::new(binary())
            .args(["-p", prompt])
            .current_dir(&dir)
            .output()
            .expect("ask")
    };

    // A frozen path is never edited.
    fs::write(
        dir.join("rheo.toml"),
        "frozen = [\"src/lib.rs\"]\nwrite = true\nstrict = true\n",
    )
    .expect("policy");
    let frozen = run("simplify src/lib.rs");
    assert!(!frozen.status.success(), "a frozen write must fail");
    assert!(
        String::from_utf8_lossy(&frozen.stderr).contains("frozen path"),
        "{}",
        String::from_utf8_lossy(&frozen.stderr)
    );
    assert!(
        fs::read_to_string(&lib).expect("read").contains("1.75"),
        "a frozen file changed"
    );

    // `write = true` makes the naked verb write (the covering test passes).
    fs::write(
        dir.join("rheo.toml"),
        "test = \"cargo test\"\nwrite = true\nstrict = true\n",
    )
    .expect("policy");
    let written = run("simplify src/lib.rs");
    assert!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    assert!(
        !fs::read_to_string(&lib).expect("read").contains("1.75"),
        "write = true did not write"
    );

    // A declared test command gates the write; `false` reverts it.
    fs::write(&lib, source).expect("reset");
    fs::write(
        dir.join("rheo.toml"),
        "test = \"false\"\nwrite = true\nstrict = true\n",
    )
    .expect("policy");
    let failed = run("simplify src/lib.rs");
    assert!(!failed.status.success(), "a failing test command must fail");
    assert!(
        fs::read_to_string(&lib).expect("read").contains("1.75"),
        "a failed test command did not revert the write"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_bare_path_refuses_before_the_library() {
    // A path the user named must never fall through to the global library:
    // an answer from an unrelated book at exit 0 is a provenance failure.
    let missing = temp("missing-bare.md");
    let _ = fs::remove_file(&missing);
    let output = Command::new(binary())
        .args(["ask", missing.to_str().expect("path"), "what is x?"])
        .output()
        .expect("missing path");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stdout}{stderr}");
    assert!(
        stderr.contains("does not name a file or directory"),
        "{stderr}"
    );
    assert!(!stdout.contains("library:"), "{stdout}");
}

#[test]
fn heal_refuses_a_goal_that_binds_another_variable() {
    // The goal names `x`; the function's parameter is `values`. The emitter
    // must refuse rather than preview `match x { ... }` as healed.
    let dir = temp("heal-foreign-var");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"heal-foreign\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let file = dir.join("src/lib.rs");
    let source = "pub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n";
    fs::write(&file, source).expect("source");
    let target = format!("{}:total", file.display());
    let output = Command::new(binary())
        .args([
            "heal",
            &target,
            "--goal",
            "returns None when x is empty; otherwise x[0]",
        ])
        .output()
        .expect("heal");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("heal: refused"), "{stdout}");
    assert!(
        stdout.contains("not a parameter of this function"),
        "{stdout}"
    );
    assert_eq!(fs::read_to_string(&file).expect("source"), source);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_code_route_rejects_an_unknown_flag() {
    // A flag the route does not read is a typo; silently ignoring it looked
    // like success (and `report ./ --frobnicate` misrouted to a refusal).
    let spec = root().join("crates/rheo-reason/src/spec.rs");
    let spec = spec.to_str().expect("spec path");
    for prompt in [
        format!("simplify {spec}"),
        format!("explain separator_key in {spec}"),
        "report .".to_string(),
    ] {
        let output = Command::new(binary())
            .args(["ask", &prompt, "--frobnicate"])
            .output()
            .expect("unknown flag");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{prompt}: {stderr}");
        assert!(
            stderr.contains("unknown option `--frobnicate`"),
            "{prompt}: {stderr}"
        );
    }
}

#[test]
fn help_knows_every_listed_command() {
    for command in ["receipt", "heal", "demo", "doctor", "mcp", "undo"] {
        let output = Command::new(binary())
            .args(["help", command])
            .output()
            .expect("help command");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{command}: {stdout}{stderr}");
        assert!(!stdout.trim().is_empty(), "{command}: {stdout}{stderr}");
    }
}
