//! Riddle proof harness command.

use rheo_riddle::harness::{
    default_corpus, default_oewn, default_verbnet, run_dev, run_holdout, run_paraphrases,
};
use rheo_riddle::oewn::Oewn;
use rheo_riddle::verbnet::VerbNet;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut holdout = false;
    let mut paraphrases = false;
    let mut purpose = true;
    let mut vehicle = true;
    let mut oewn = default_oewn();
    let mut verbnet = default_verbnet();
    let mut keep: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--holdout" => {
                holdout = true;
                index += 1;
            }
            "--paraphrases" => {
                paraphrases = true;
                index += 1;
            }
            "--no-purpose" => {
                purpose = false;
                index += 1;
            }
            "--no-vehicle-type" => {
                vehicle = false;
                index += 1;
            }
            "--oewn" => {
                oewn = PathBuf::from(args.get(index + 1).map(String::as_str).unwrap_or(""));
                index += 2;
            }
            "--verbnet" => {
                verbnet = PathBuf::from(args.get(index + 1).map(String::as_str).unwrap_or(""));
                index += 2;
            }
            "--keep" => {
                keep = Some(PathBuf::from(
                    args.get(index + 1).map(String::as_str).unwrap_or(""),
                ));
                index += 2;
            }
            "-h" | "--help" => {
                println!(
                    "usage: rheo-riddle [--holdout|--paraphrases] [--oewn DIR] [--verbnet DIR] [--keep DIR] [--no-purpose] [--no-vehicle-type]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }
    if let Some(directory) = &keep {
        if let Err(error) = std::fs::create_dir_all(directory) {
            eprintln!("{}: {error}", directory.display());
            return ExitCode::from(2);
        }
    }
    let caps = match Oewn::load(&oewn) {
        Ok(caps) => caps,
        Err(error) => {
            eprintln!("oewn: {error}");
            return ExitCode::from(2);
        }
    };
    let verbnet = VerbNet::new(verbnet);
    let result = if paraphrases {
        match run_paraphrases(&caps, &verbnet, purpose, vehicle, keep.as_deref()) {
            Ok(report) => {
                for line in &report.lines {
                    println!("{line}");
                }
                let metrics = &report.metrics;
                println!();
                println!(
                    "items {}  same {}  refused {}  different {}  correct {}  wrong {}  unknown {}",
                    metrics.total,
                    metrics.same,
                    metrics.refused,
                    metrics.different,
                    metrics.correct,
                    metrics.wrong,
                    metrics.unknown
                );
                Ok(metrics.different == 0 && metrics.wrong == 0)
            }
            Err(error) => Err(error),
        }
    } else if holdout {
        match run_holdout(&caps, &verbnet, purpose, vehicle, keep.as_deref()) {
            Ok(report) => {
                for line in &report.lines {
                    println!("{line}");
                }
                println!();
                println!("{}", report.metrics.report());
                Ok(report.metrics.wrong == 0)
            }
            Err(error) => Err(error),
        }
    } else {
        match run_dev(
            &default_corpus(),
            &caps,
            &verbnet,
            purpose,
            vehicle,
            keep.as_deref(),
        ) {
            Ok(report) => {
                for line in &report.lines {
                    println!("{line}");
                }
                println!();
                println!("{}", report.metrics.report());
                Ok(report.metrics.wrong == 0)
            }
            Err(error) => Err(error),
        }
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
