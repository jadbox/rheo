//! One definition of the path display helper: lib.rs and search.rs carried
//! byte-identical copies.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_path_display_helper_has_one_definition() {
    assert!(
        !source("search.rs").contains("fn display("),
        "search.rs still defines display"
    );
    assert!(
        source("lib.rs").contains("fn display_path("),
        "lib.rs is missing display_path"
    );
}
