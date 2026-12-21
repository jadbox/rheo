//! `scripts/pdf_columns.py`: canned `-bbox` coordinates reconstruct a
//! two-column dictionary page in reading order (running head banded at
//! the top, left column fully, then right), and a page with sparse
//! coordinates falls back to its plain text.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn columns_py() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/pdf_columns.py")
}

fn word(x_min: f64, y_min: f64, x_max: f64, text: &str) -> String {
    format!(
        r#"<word xMin="{x_min}" yMin="{y_min}" xMax="{x_max}" yMax="{:.1}">{text}</word>"#,
        y_min + 6.0
    )
}

#[test]
fn columns_reconstruct_a_two_column_page_and_fall_back_when_sparse() {
    let columns = columns_py();
    if !columns.is_file() {
        eprintln!("skip: {} not found", columns.display());
        return;
    }
    if Command::new("python3").arg("--version").output().is_err() {
        eprintln!("skip: python3 not found");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-pdf-columns-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("columns temp");

    // Page 1: a running head over two columns. Left column x≈15..160,
    // folio in the gutter, right column x≈215..385, page width 400.
    let mut bbox =
        String::from("<html><body>\n<page width=\"400.000000\" height=\"700.000000\">\n");
    for (x_min, y_min, x_max, text) in [
        (20.0, 10.0, 90.0, "HYPERPLASTIC"),
        (170.0, 12.0, 195.0, "474"),
        (300.0, 10.0, 380.0, "HYPERTROPHY"),
        (15.0, 50.0, 70.0, "hyperten'sion"),
        (75.0, 50.0, 90.0, "[G."),
        (95.0, 50.0, 120.0, "hyper,"),
        (125.0, 50.0, 150.0, "over,"),
        (15.0, 58.0, 55.0, "stretch.]"),
        (60.0, 58.0, 120.0, "Supertension."),
        (215.0, 50.0, 250.0, "Marked"),
        (255.0, 50.0, 270.0, "by"),
        (275.0, 50.0, 325.0, "increased"),
        (330.0, 50.0, 365.0, "blood-"),
        (215.0, 58.0, 265.0, "pressure."),
        (270.0, 58.0, 335.0, "According"),
    ] {
        bbox.push_str(&word(x_min, y_min, x_max, text));
        bbox.push('\n');
    }
    // Filler lines clear the extractor's minimum word count for a
    // two-column split (a real dictionary page carries hundreds of words).
    for i in 0..6 {
        let y = 66.0 + 8.0 * i as f64;
        for (x_min, x_max, text) in [
            (15.0, 80.0, "continued"),
            (100.0, 150.0, "column"),
            (215.0, 255.0, "more"),
            (260.0, 290.0, "text"),
            (295.0, 330.0, "here"),
        ] {
            bbox.push_str(&word(x_min, y, x_max, text));
            bbox.push('\n');
        }
    }
    // Page 2: almost no positioned words — the plain page must survive.
    bbox.push_str("</page>\n<page width=\"400.000000\" height=\"700.000000\">\n");
    bbox.push_str(&word(20.0, 10.0, 60.0, "only"));
    bbox.push_str(&word(65.0, 10.0, 90.0, "two"));
    bbox.push_str("\n</page>\n</body></html>\n");
    let bbox_path = dir.join("bbox.html");
    fs::write(&bbox_path, bbox).expect("bbox fixture");

    let plain_path = dir.join("plain.txt");
    fs::write(
        &plain_path,
        "HYPERPLASTIC 474 HYPERTROPHY hyperten'sion [G. hyper, over, stretch.] \
         Supertension. Marked by increased blood- pressure. According\u{c}\
         plain fallback text here\n",
    )
    .expect("plain fixture");

    let output = Command::new("python3")
        .arg(&columns)
        .arg(&bbox_path)
        .arg(&plain_path)
        .arg("1")
        .output()
        .expect("columns run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.first(), Some(&"=== page 1 ==="), "{text}");
    // The running head bands at the top as one line.
    assert_eq!(
        lines.get(1),
        Some(&"HYPERPLASTIC 474 HYPERTROPHY"),
        "{text}"
    );
    // The left column reads fully before the right column starts.
    let left = text
        .find("hyperten'sion [G. hyper, over,")
        .expect("left entry");
    let left_end = text.find("stretch.] Supertension.").expect("left end");
    let right = text
        .find("Marked by increased blood-")
        .expect("right entry");
    assert!(left < left_end && left_end < right, "{text}");
    assert!(text.contains("pressure. According"), "{text}");
    // The sparse page falls back to plain text verbatim.
    assert!(text.contains("=== page 2 ==="), "{text}");
    assert!(text.contains("plain fallback text here"), "{text}");

    let _ = fs::remove_dir_all(&dir);
}
