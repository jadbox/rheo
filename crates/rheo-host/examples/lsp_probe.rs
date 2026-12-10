//! Probe: the document symbols of one file and the references of one name.
//! `cargo run -p rheo-host --example lsp_probe -- <file> <name>`

use std::path::{Path, PathBuf};

fn main() {
    let mut args = std::env::args().skip(1);
    let file = PathBuf::from(args.next().expect("file"));
    let name = args.next().expect("name");
    let mut session = plugin_lsp::Session::open(Path::new("crates")).expect("session");
    let symbols = session.document_symbols(&file).expect("symbols");
    println!("symbols for {}:", file.display());
    for symbol in &symbols {
        if symbol.name == name {
            println!(
                "  {} kind={} line={} char={} container={:?}",
                symbol.name, symbol.kind, symbol.line, symbol.character, symbol.container
            );
        }
    }
    for symbol in symbols.iter().filter(|symbol| symbol.name == name) {
        let refs = session.references(
            &file,
            plugin_lsp::Position {
                line: symbol.line,
                character: symbol.character,
            },
        );
        match refs {
            Ok(refs) => {
                println!("  refs at kind={}: {}", symbol.kind, refs.len());
                for (path, line, ch) in refs.iter().take(12) {
                    println!("    {}:{}:{}", path.display(), line + 1, ch);
                }
            }
            Err(error) => println!("  refs at kind={} failed: {error}", symbol.kind),
        }
    }
}
