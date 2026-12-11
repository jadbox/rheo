//! `rheo-discourse <file> <question>`: answer a question from a text's own
//! definitions, arguments, contrasts, and examples. Every quote is a span; a
//! question the text does not answer is a named refusal.

use std::process::ExitCode;

use rheo_read::discourse::{AnswerKind, read};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|arg| arg == "--json");
    let positional: Vec<&String> = args.iter().filter(|arg| *arg != "--json").collect();
    if positional.len() < 2 || positional[0] == "--help" {
        eprintln!("usage: rheo-discourse <file> <question> [--json]");
        return ExitCode::from(2);
    }
    let path = positional[0];
    let question = positional[1..]
        .iter()
        .map(|part| part.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::from(2);
        }
    };
    let graph = read(path, &text);
    let answer = graph.ask(&question);
    if json {
        let cites: Vec<String> = answer.cites.iter().map(ToString::to_string).collect();
        let value = serde_json::json!({
            "kind": answer.kind.name(),
            "text": answer.text,
            "cites": cites,
        });
        println!("{value}");
    } else {
        println!("{}", answer.render());
    }
    if answer.kind == AnswerKind::Refusal {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}
