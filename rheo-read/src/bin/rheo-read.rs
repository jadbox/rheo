//! `rheo-read`: offline candidate reader report.
//!
//! ```text
//! rheo-read --text hiley.txt --gold hiley-heldout.tsv \
//!           --wordnet training/lexicons/wordnet-3.1/dict \
//!           --verbnet training/lexicons/verbnet-3.3/verbnet3.3
//! ```

use rheo_read::reader::{Reader, evaluate, load_gold};
use rheo_read::verbnet::VerbNet;
use rheo_read::wordnet::WordNet;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rheo-read: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut text = None;
    let mut gold = None;
    let mut wordnet = None;
    let mut verbnet = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(ExitCode::SUCCESS);
            }
            "--text" => {
                text = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--text` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--gold" => {
                gold = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--gold` requires a TSV".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--wordnet" => {
                wordnet = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--wordnet` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--verbnet" => {
                verbnet = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--verbnet` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => return Err(format!("unexpected argument `{value}`; see --help")),
        }
    }
    let text = text.ok_or_else(|| "missing `--text`".to_string())?;
    let gold = gold.ok_or_else(|| "missing `--gold`".to_string())?;
    let wordnet = wordnet.ok_or_else(|| "missing `--wordnet`".to_string())?;
    let verbnet = verbnet.ok_or_else(|| "missing `--verbnet`".to_string())?;
    let text = std::fs::read_to_string(&text).map_err(|error| format!("{text}: {error}"))?;
    let gold = load_gold(Path::new(&gold))?;
    let wordnet = WordNet::load(Path::new(&wordnet))?;
    let verbnet = VerbNet::load(Path::new(&verbnet))?;
    let reader = Reader::new(wordnet, verbnet);
    let report = reader.read(&text);
    let metrics = evaluate(&report.candidates, &gold);
    println!(
        "hiley reader: pages={} sentences={} gold={} candidates={} recall={}/{} \
         candidate_matches={} candidate_precision={:.4} admitted_candidates={} \
         admitted_claims={} admission_precision={:.4} spans={}/{} span_coverage={:.4}",
        report.stats.pages,
        report.stats.sentences,
        metrics.gold,
        metrics.candidates,
        metrics.recall,
        metrics.gold,
        metrics.candidate_matches,
        metrics.candidate_precision,
        metrics.admitted_candidates,
        metrics.admitted,
        metrics.admission_precision,
        metrics.spans,
        metrics.admitted_candidates,
        metrics.span_coverage
    );
    println!(
        "wordnet: lemmas={} noun_synsets={} verb_synsets={} cues={}",
        reader.wordnet().lemmas,
        reader.wordnet().noun_synsets,
        reader.wordnet().verb_synsets,
        report.stats.wordnet_cues
    );
    println!(
        "verbnet: classes={} verbs={} cues={}",
        reader.verbnet().classes.len(),
        reader.verbnet().verbs,
        report.stats.verbnet_cues
    );
    println!(
        "sources: pattern={} wordnet={} verbnet={}",
        report.stats.pattern_candidates,
        report.stats.wordnet_candidates,
        report.stats.verbnet_candidates
    );
    if metrics.recall == metrics.gold
        && metrics.admission_precision == 1.0
        && metrics.span_coverage == 1.0
    {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(1))
    }
}

fn print_help() {
    println!(
        "rheo-read — offline WordNet/VerbNet candidate reader\n\
         usage: rheo-read --text <file.txt> --gold <gold.tsv> \
         --wordnet <dir> --verbnet <dir>\n\
         prints candidate recall, admission precision, and span coverage"
    );
}
