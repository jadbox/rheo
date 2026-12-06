//! Extraction-progress evidence harness.
//!
//! `pdf_progress <off|lines|tty> <pdf> <cache-dir> <pdf-to-text.sh>` loads one
//! PDF through the real host path and writes progress to stderr. It prints no
//! answer, so `2>log` counts progress lines alone.

use std::path::Path;
use std::process::ExitCode;

use rheo_host::{DocProgress, load_document_with};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        eprintln!("usage: pdf_progress <off|lines|tty> <pdf> <cache-dir> <script>");
        return ExitCode::from(2);
    }
    let progress = match args[1].as_str() {
        "off" => DocProgress::Off,
        "lines" => DocProgress::Lines,
        "tty" => DocProgress::Tty,
        other => {
            eprintln!("unknown progress mode: {other}");
            return ExitCode::from(2);
        }
    };
    match load_document_with(
        &args[2],
        Some(Path::new(&args[3])),
        Path::new(&args[4]),
        true,
        progress,
    ) {
        Ok(text) => {
            println!("{} bytes", text.len());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
