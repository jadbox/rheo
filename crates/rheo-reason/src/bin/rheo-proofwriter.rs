//! Evaluate a local ProofWriter JSONL file with the local-frame adapter.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.len() > 2 {
        eprintln!("usage: rheo-proofwriter [--closed-world] <proofwriter.jsonl>");
        return ExitCode::from(2);
    }
    let closed_world = args.first().is_some_and(|arg| arg == "--closed-world");
    let path = if closed_world { &args[1] } else { &args[0] };
    let report = if closed_world {
        rheo_reason::proofwriter::evaluate_jsonl_file_closed_world_hypothesis(path)
    } else {
        rheo_reason::proofwriter::evaluate_jsonl_file(path)
    };
    match report {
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
