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
    env!("CARGO_BIN_EXE_rheo-llm")
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-cli-{name}-{}", std::process::id()))
}

fn fake_pdf(root: &Path) -> PathBuf {
    let path = root.join("fake-pdf.sh");
    fs::write(&path, FAKE_PDF).expect("fake pdf script");
    path
}

fn run_pdf(name: &str, extra: &[&str]) -> (std::process::Output, PathBuf) {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("cli temp");
    let input = dir.join("input.pdf");
    fs::write(&input, b"not a real pdf").expect("input pdf");
    let script = fake_pdf(&dir);
    let mut command = Command::new(binary());
    command
        .arg("pdf")
        .arg(&input)
        .env("RHEO_PDF_SCRIPT", &script);
    command.args(extra);
    let output = command.output().expect("pdf command");
    (output, dir)
}

#[test]
fn help_lists_commands_and_pdf() {
    let output = Command::new(binary()).arg("--help").output().expect("help");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("rheo-llm 0.1.0"), "{stdout}");
    assert!(stdout.contains("ask         cited"), "{stdout}");
    assert!(stdout.contains("pdf         extract"), "{stdout}");
    assert!(stdout.contains("help [command]"), "{stdout}");
    assert!(stdout.contains("RHEO_PDF_SCRIPT"), "{stdout}");
    assert!(stdout.contains("Exit codes"), "{stdout}");
}

#[test]
fn version_and_help_pdf_work() {
    let version = Command::new(binary())
        .arg("--version")
        .output()
        .expect("version");
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        "rheo-llm 0.1.0"
    );

    let pdf = Command::new(binary())
        .args(["help", "pdf"])
        .output()
        .expect("help pdf");
    let stdout = String::from_utf8_lossy(&pdf.stdout);
    assert_eq!(pdf.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("usage: rheo-llm pdf"), "{stdout}");
    assert!(stdout.contains("--first"), "{stdout}");

    let unknown = Command::new(binary())
        .args(["help", "nonsense"])
        .output()
        .expect("help unknown");
    assert_eq!(unknown.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unknown command `nonsense`"));
}

#[test]
fn wrapper_honors_rheo_llm_bin() {
    let wrapper = root().join("rheo-llm");
    let output = Command::new(wrapper)
        .env("RHEO_LLM_BIN", binary())
        .arg("--version")
        .output()
        .expect("wrapper");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "rheo-llm 0.1.0"
    );
}

#[test]
fn pdf_writes_text_and_json() {
    let dir = temp("json");
    let out = dir.join("out.txt");
    let (output, dir) = run_pdf(
        "json",
        &[
            "--out",
            out.to_str().expect("utf8 path"),
            "--first",
            "1",
            "--last",
            "1",
            "--json",
        ],
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"ok\":true"), "{stdout}");
    assert!(stdout.contains("\"output\""), "{stdout}");
    assert!(stdout.contains("\"report\""), "{stdout}");
    let text = fs::read_to_string(&out).expect("pdf text");
    assert!(text.contains("Hello PDF"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_stdout_is_text_only() {
    let (output, dir) = run_pdf("stdout", &["--out", "-"]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("Hello PDF"), "{stdout}");
    assert!(!stdout.contains("engine=text"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_defaults_to_input_txt() {
    let (output, dir) = run_pdf("default", &[]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let text = fs::read_to_string(dir.join("input.txt")).expect("default pdf text");
    assert!(text.contains("Hello PDF"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_rejects_json_with_stdout() {
    let (output, dir) = run_pdf("json-stdout", &["--out", "-", "--json"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot be used with `--out -`"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_rejects_unknown_engine() {
    let (output, dir) = run_pdf("engine", &["--engine", "magic"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown engine `magic`"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_rejects_reversed_pages() {
    let (output, dir) = run_pdf("pages", &["--first", "3", "--last", "2"]);
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("must not be before `--first`"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_missing_script_refuses() {
    let (_, dir) = run_pdf("missing-script", &[]);
    let input = dir.join("input.pdf");
    let output = Command::new(binary())
        .arg("pdf")
        .arg(&input)
        .env("RHEO_PDF_SCRIPT", dir.join("missing.sh"))
        .output()
        .expect("missing script");
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stderr).contains("PDF script not found"));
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
    assert!(!stderr.contains("use `rheo-llm pdf"), "{stderr}");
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
fn agent_mode_requires_confirmation_and_verifies_effects() {
    let dir = temp("agent-mode");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("agent temp");
    let prompt =
        "create a folder called test and create a file named hello.txt with the text \"world\"";

    // Without --yes and with closed/empty stdin, agent aborts before running anything.
    let aborted = Command::new(binary())
        .args(["--agent", "--root"])
        .arg(&dir)
        .args(["-p", prompt])
        .output()
        .expect("agent abort");
    let stdout = String::from_utf8_lossy(&aborted.stdout);
    assert_eq!(aborted.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("approve running: mkdir -p test && cat > hello.txt"),
        "{stdout}"
    );
    assert!(stdout.contains("aborted: no commands executed"), "{stdout}");
    assert!(!dir.join("test").exists());
    assert!(!dir.join("hello.txt").exists());

    // With --yes, agent runs inside the sandboxed root and verifies postconditions.
    let confirmed = Command::new(binary())
        .args(["--agent", "--yes", "--root"])
        .arg(&dir)
        .args(["-p", prompt])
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
        .args(["--agent", "--yes", "--root"])
        .arg(&dir)
        .args(["-p", "create a file named ../escape.txt"])
        .output()
        .expect("agent escape");
    assert_eq!(escaped.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&escaped.stderr).contains("escapes workspace root"));

    // Command `--help`/`man` lookup: `run ls sorted by name` resolves `--sort=name`;
    // an unattested modifier refuses.
    let ls_ok = Command::new(binary())
        .args(["--agent", "--yes", "--root"])
        .arg(&dir)
        .args(["-p", "run ls sorted by name"])
        .output()
        .expect("agent ls");
    let ls_out = String::from_utf8_lossy(&ls_ok.stdout);
    assert_eq!(ls_ok.status.code(), Some(0), "{ls_out}");
    assert!(
        ls_out.contains("approve running: ls --sort=name"),
        "{ls_out}"
    );
    assert!(ls_out.contains("hello.txt"), "{ls_out}");

    let ls_bad = Command::new(binary())
        .args(["--agent", "--yes", "--root"])
        .arg(&dir)
        .args(["-p", "run ls sorted by unicorn"])
        .output()
        .expect("agent ls bad");
    assert_eq!(ls_bad.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&ls_bad.stderr).contains("no attested flag"),
        "{}",
        String::from_utf8_lossy(&ls_bad.stderr)
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plugins_command_lists_default_static_plugins() {
    let output = Command::new(binary())
        .arg("plugins")
        .output()
        .expect("plugins");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("math-lp"), "{stdout}");
    assert!(stdout.contains("bash-help"), "{stdout}");
}

#[test]
fn multiple_queries_are_answered() {
    let output = Command::new(binary())
        .arg(root().join("tests/gold/dzogchen-inner.rhl"))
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

#[test]
fn pdf_json_error_is_parseable() {
    let dir = temp("json-error");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("json error temp");
    let input = dir.join("input.pdf");
    fs::write(&input, b"not a real pdf").expect("input pdf");
    let script = dir.join("fail.sh");
    fs::write(&script, "#!/usr/bin/env bash\nexit 7\n").expect("failing script");
    let out = dir.join("out.txt");
    let output = Command::new(binary())
        .arg("pdf")
        .arg(&input)
        .arg("--out")
        .arg(&out)
        .arg("--json")
        .env("RHEO_PDF_SCRIPT", &script)
        .output()
        .expect("json error");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(3), "{stdout}");
    assert!(stdout.contains("\"ok\":false"), "{stdout}");
    assert!(stdout.contains("\"error\""), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn double_dash_ends_options() {
    let output = Command::new(binary())
        .arg("-p")
        .arg("holds(s_inner, c_ati_quintessence)")
        .arg("--")
        .arg(root().join("tests/gold/dzogchen-inner.rhl"))
        .output()
        .expect("double dash");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("holds(s_inner,c_ati_quintessence)"),
        "{stdout}"
    );
}
