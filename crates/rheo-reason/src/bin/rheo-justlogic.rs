//! Evaluate a local JustLogic validation CSV with the propositional reader.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 1 {
        eprintln!("usage: rheo-justlogic <justlogic.csv>");
        return ExitCode::from(2);
    }
    match rheo_reason::justlogic::evaluate_csv_file(&args[0]) {
        Ok(report) => {
            println!("{}", report.summary());
            for evaluation in &report.evaluations {
                if evaluation.status != rheo_reason::justlogic::JustLogicStatus::Correct {
                    println!(
                        "row {} (depth {}): {} (gold {}, answer {}): {}",
                        evaluation.id,
                        evaluation.depth,
                        evaluation.status.code(),
                        evaluation.gold,
                        evaluation.answer.as_deref().unwrap_or("refused"),
                        evaluation.reason
                    );
                }
            }
            let clean = report.wrong_definite == 0;
            if clean {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(error) => {
            eprintln!("justlogic: {error}");
            ExitCode::from(2)
        }
    }
}
