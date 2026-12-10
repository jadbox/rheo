//! Probe: the contract verdict for a doc sentence against a real function.
use std::path::Path;

fn main() {
    let mut args = std::env::args().skip(1);
    let file = args.next().expect("file");
    let name = args.next().expect("function");
    let doc = args.next().expect("doc sentence");
    let text = std::fs::read_to_string(Path::new(&file)).expect("read");
    let verdict = rheo_reason::contract::check(&doc, &text, &name, "probe");
    println!("verdict: {verdict:?}");
    println!("echo: {}", rheo_reason::contract::is_echo(&doc, &text, &name));
}
