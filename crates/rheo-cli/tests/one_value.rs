use std::path::PathBuf;

/// The `value` flag helper is one operation for the whole crate. It lives in
/// `receipt.rs`; no other module carries a second definition. The gate scans
/// every source file, so moving the helper cannot silently fork it.
#[test]
fn the_value_flag_helper_has_one_definition() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut definitions = Vec::new();
    for entry in std::fs::read_dir(root.join("src")).expect("src") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let file = path
                .file_name()
                .expect("name")
                .to_string_lossy()
                .to_string();
            let text = std::fs::read_to_string(&path).expect("read");
            for (index, line) in text.lines().enumerate() {
                let line = line.trim_start();
                if line.starts_with("fn value(") || line.starts_with("pub(crate) fn value(") {
                    definitions.push(format!("{file}:{}", index + 1));
                }
            }
        }
    }
    assert_eq!(
        definitions.len(),
        1,
        "one free `value` helper: {definitions:?}"
    );
}
