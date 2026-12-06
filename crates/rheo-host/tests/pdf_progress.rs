//! Extraction progress: 500 script updates must collapse to one TTY line and
//! never leak into a pipe or a quiet/JSON run. The fake script models the real
//! one: it emits only when the host passes `RHEO_PDF_PROGRESS=1`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rheo_host::{DocProgress, load_document_to};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

/// A scratch directory under the storage gate area, never `/tmp`.
fn scratch(name: &str) -> PathBuf {
    let base = std::env::var_os("RHEO_GATE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/mnt/storage/opencode/rheo-llm/gate"));
    let unique = SERIAL.fetch_add(1, Ordering::Relaxed);
    let dir = base.join(format!(
        "pdf-progress-{}-{}-{unique}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .unwrap_or(0)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

/// A fake `pdf-to-text.sh` that writes the document and records the progress
/// flag. On `RHEO_PDF_PROGRESS=1` it emits 500 carriage-return updates and one
/// final newline, exactly the spam the host must not amplify.
fn fake_script(dir: &Path) -> PathBuf {
    let script = dir.join("pdf-to-text.sh");
    fs::write(
        &script,
        r#"set -eu
out=""
while [ $# -gt 0 ]; do
  case "$1" in
    --output) out=$2; shift 2 ;;
    --layout) shift ;;
    *) shift ;;
  esac
done
printf '%s' "${RHEO_PDF_PROGRESS:-0}" >"$out.env"
if [ "${RHEO_PDF_PROGRESS:-0}" = "1" ]; then
  n=1
  while [ "$n" -le 500 ]; do
    printf '\rpage %d/500' "$n" >&2
    n=$((n + 1))
  done
  printf '\n' >&2
fi
printf '=== page 1 ===\nhello from the fake extractor\n' >"$out"
"#,
    )
    .expect("script");
    script
}

fn pdf(dir: &Path) -> PathBuf {
    let path = dir.join("book.pdf");
    fs::write(&path, b"%PDF-fake").expect("pdf");
    path
}

/// The host writes beside the cache entry as `<key>.txt.part`, so the fake's
/// sidecar is `*.part.env`.
fn progress_flag(dir: &Path) -> String {
    for entry in fs::read_dir(dir).expect("dir").flatten() {
        if entry.file_name().to_string_lossy().ends_with(".part.env") {
            return fs::read_to_string(entry.path())
                .expect("flag")
                .trim()
                .to_string();
        }
    }
    String::new()
}

/// Run one extraction; return the text and (captured UI) + NUL + script flag.
fn run(dir: &Path, progress: DocProgress) -> (String, String, String) {
    let mut ui: Vec<u8> = Vec::new();
    let text = load_document_to(
        pdf(dir).to_str().expect("path"),
        Some(dir),
        &fake_script(dir),
        true,
        progress,
        &mut ui,
    )
    .expect("extract");
    (
        text,
        String::from_utf8_lossy(&ui).to_string(),
        progress_flag(dir),
    )
}

#[test]
fn off_prints_nothing_and_tells_the_script_to_stay_silent() {
    let dir = scratch("off");
    let (text, ui, flag) = run(&dir, DocProgress::Off);
    assert!(text.contains("hello from the fake extractor"), "{text}");
    assert!(ui.is_empty(), "off leaked host lines: {ui:?}");
    assert_eq!(flag, "0", "off must disable script updates");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_pipe_gets_exactly_the_two_start_finish_lines() {
    let dir = scratch("lines");
    let (text, ui, flag) = run(&dir, DocProgress::Lines);
    assert!(text.contains("hello from the fake extractor"), "{text}");
    assert_eq!(flag, "0", "a pipe must disable script updates");
    assert_eq!(ui.lines().count(), 2, "pipe lines: {ui:?}");
    let mut lines = ui.lines();
    assert!(
        lines
            .next()
            .is_some_and(|line| line.starts_with("extracting: ")),
        "{ui:?}"
    );
    assert!(
        lines.next().is_some_and(|line| line.starts_with("cache: ")),
        "{ui:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_tty_gets_one_updating_line_not_five_hundred() {
    let dir = scratch("tty");
    let (text, ui, flag) = run(&dir, DocProgress::Tty);
    assert!(text.contains("hello from the fake extractor"), "{text}");
    assert_eq!(flag, "1", "a tty must enable script updates");
    assert!(
        !ui.contains("extracting:"),
        "host must not add a line: {ui:?}"
    );
    assert!(!ui.contains("cache:"), "host must not add a line: {ui:?}");
    assert!(
        ui.contains("page 500/500"),
        "the final update is missing: {ui:?}"
    );
    assert_eq!(
        ui.matches('\n').count(),
        1,
        "500 updates must occupy one line: {ui:?}"
    );
    let _ = fs::remove_dir_all(&dir);
}
