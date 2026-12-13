//! Print the contract verdict for `file:name` (debug surface).

fn main() {
    let mut args = std::env::args().skip(1);
    let target = args.next().expect("file:name");
    let (file, name) = target.rsplit_once(':').expect("file:name");
    let source = std::fs::read_to_string(file).expect("source");
    let doc = rheo_reason::code_source::documented_contract(&source, name).expect("doc");
    println!("doc: {doc:?}");
    let verdict = rheo_reason::contract::check_in_file(&doc, &source, name, file);
    println!("verdict: {verdict:?}");
}
