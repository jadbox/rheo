//! The TypeScript operation census. `cargo run -p rheo-ts --bin ts_census -- --root=<dir>`.

use std::path::Path;

fn main() {
    let mut root = ".".to_string();
    let mut ast = true;
    for arg in std::env::args().skip(1) {
        if let Some(value) = arg.strip_prefix("--root=") {
            root = value.to_string();
        }
        if arg == "--sentence" {
            ast = false;
        }
    }
    let census = if ast {
        rheo_ts::census::census(Path::new(&root))
    } else {
        rheo_ts::census::census_sentence(Path::new(&root))
    };
    println!(
        "ts\taccepted={}\toperations={}\tcoverage_bps={}\tast_lifted={}",
        census.accepted,
        census.operation_count(),
        census.coverage_bps(),
        census.ast_lifted.len()
    );
    println!("  operations: {:?}", census.operations);
    println!("  non-operations: {:?}", census.non_operations);
    for lifted in &census.ast_lifted {
        println!("  ast: {lifted}");
    }
}
