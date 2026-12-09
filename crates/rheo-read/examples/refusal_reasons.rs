//! Refusal reasons under a directory. `cargo run -p rheo-read --example
//! refusal_reasons -- <dir>`
fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".to_string());
    let report = rheo_read::contracts::report(std::path::Path::new(&dir));
    for refusal in &report.refusals {
        println!("{}: {}", refusal.doc, refusal.reason);
    }
    for proof in &report.proofs {
        println!("proof {} [{}]", proof.name, proof.law);
    }
}
