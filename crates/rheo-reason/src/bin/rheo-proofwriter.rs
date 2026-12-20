//! Evaluate a local ProofWriter JSONL file with the local-frame adapter.

use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: rheo-proofwriter <proofwriter.jsonl>");
        return ExitCode::from(2);
    };
    match rheo_reason::proofwriter::evaluate_jsonl_file(&path) {
        Ok(report) => {
            println!("{}", report.summary());
            for evaluation in &report.evaluations {
                if evaluation.status != rheo_reason::proofwriter::EvalStatus::Correct
                    || !evaluation.replayed
                {
                    let detail = evaluation
                        .refusal
                        .clone()
                        .unwrap_or_else(|| format!("expected {:?}", evaluation.expected));
                    let suffix = if evaluation.naf_dependent {
                        " [NAF-dependent]"
                    } else {
                        ""
                    };
                    println!(
                        "{}: {} ({}){}",
                        evaluation.id,
                        evaluation.status.code(),
                        detail,
                        suffix
                    );
                }
            }
            let clean = report.wrong == 0 && report.refused == 0 && report.replayed == report.total;
            if clean {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(error) => {
            eprintln!("proofwriter: {error}");
            ExitCode::from(2)
        }
    }
}
