//! One hash, one definition: the reader binary imports the library's FNV hash.

#[test]
fn the_reader_binary_uses_the_library_hash() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let bin = std::fs::read_to_string(root.join("../rheo-read-plugins/src/main.rs")).expect("binary");
    let lib = std::fs::read_to_string(root.join("src/index.rs")).expect("index");
    assert!(
        !bin.contains("fn fnv("),
        "the binary redefines the FNV hash"
    );
    assert_eq!(lib.matches("pub fn document_hash(").count(), 1);
}
