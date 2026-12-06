use std::path::PathBuf;

/// The `value` flag helper is one operation: `agent.rs` calls the `route.rs`
/// definition instead of carrying a byte-identical copy.
#[test]
fn the_value_flag_helper_has_one_definition() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut definitions = Vec::new();
    for file in ["src/agent.rs", "src/route.rs"] {
        let text = std::fs::read_to_string(root.join(file)).expect(file);
        for (index, line) in text.lines().enumerate() {
            let line = line.trim_start();
            if line.starts_with("fn value(") || line.starts_with("pub(crate) fn value(") {
                definitions.push(format!("{file}:{}", index + 1));
            }
        }
    }
    assert_eq!(definitions.len(), 1, "{definitions:?}");
}
