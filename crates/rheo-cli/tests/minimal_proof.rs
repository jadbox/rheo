use std::process::Command;

#[test]
fn minimal_proof_cli_prunes_dead_supports_and_verifies_irreducibility() {
    let dir = std::env::temp_dir().join(format!("rheo_minimal_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rhl = dir.join("program.rhl");
    std::fs::write(
        &rhl,
        r#"
sort item.
pred p(item).
pred r(item).
pred q(item).
pred dead1(item).
pred dead2(item).
fact @src("a") p(x).
fact @src("b") r(x).
fact @src("c") dead1(y).
rule @src("r1") q(?x) :- p(?x), r(?x).
rule @src("r2") dead2(?x) :- dead1(?x).
"#,
    )
    .unwrap();

    let bin = env!("CARGO_BIN_EXE_rheo-llm");
    for query in ["q(x)", "q(?v)"] {
        let out = Command::new(bin)
            .args([rhl.to_str().unwrap(), "-p", query, "--minimal", "--json"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "query {query} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("\"supports_before\":5"), "{text}");
        assert!(text.contains("\"supports_after\":3"), "{text}");
        assert!(text.contains("\"check\":true"), "{text}");
        assert!(text.contains("\"irreducible\":true"), "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
