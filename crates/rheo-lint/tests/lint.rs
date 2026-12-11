use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-lint"))
        .args(args)
        .output()
        .expect("rheo-lint runs");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn an_inert_binding_is_a_finding_and_a_resolved_one_is_not() {
    let (code, out, _) = run(&["tests/fixtures/bad"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("key `debug` binds to undefined flag `debug`"),
        "{out}"
    );
    assert!(!out.contains("key `known`"), "{out}");
}

#[test]
fn a_clean_package_has_no_findings() {
    let (code, out, _) = run(&["tests/fixtures/clean"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.is_empty(), "{out}");
}

#[test]
fn fix_removes_the_dead_line_and_the_second_run_is_clean() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-fix-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = std::fs::read_to_string("tests/fixtures/bad/main.go").expect("fixture");
    std::fs::write(dir.join("main.go"), source).expect("fixture copy");
    let (code, _, err) = run(&[&dir.display().to_string(), "--fix"]);
    assert_eq!(code, 0, "{err}");
    let fixed = std::fs::read_to_string(dir.join("main.go")).expect("fixed file");
    assert!(!fixed.contains("BindPFlag(\"debug\""), "{fixed}");
    let (code, out, _) = run(&[&dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_test_fixture_is_not_a_production_finding() {
    let (code, out, _) = run(&["tests/fixtures/testonly"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.is_empty(), "{out}");
    let (code, out, _) = run(&["--tests", "tests/fixtures/testonly"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("key `testvalue`"), "{out}");
}

#[test]
fn a_non_hidden_command_without_a_witness_is_an_organ_gap() {
    let (code, out, _) = run(&["--organs", "tests/fixtures/organs"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("unwitnessed-command"), "{out}");
    assert!(out.contains("configCmd"), "{out}");
    assert!(!out.contains("rootCmd"), "{out}");
    assert!(!out.contains("manCmd"), "{out}");
}

#[test]
fn repair_writes_a_witness_from_the_file_effect() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-repair-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = std::fs::read_to_string("tests/fixtures/repair/main.go").expect("fixture");
    std::fs::write(dir.join("main.go"), source).expect("fixture copy");
    let (code, _, err) = run(&["--organs", "--repair", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let witness = std::fs::read_to_string(dir.join("witness_configCmd_test.go")).expect("witness");
    assert!(witness.contains("func TestConfigWitness"), "{witness}");
    assert!(witness.contains("ensureConfigFile()"), "{witness}");
    assert!(
        witness.contains("string(data) != defaultConfig"),
        "{witness}"
    );
    let (code, out, _) = run(&["--organs", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn optimize_collapses_a_forwarder_chain() {
    let (code, out, _) = run(&["--optimize", "tests/fixtures/forwarders"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("forwarder: f0 -> f1"), "{out}");
    assert!(out.contains("3 forwarder(s)"), "{out}");
}

#[test]
fn optimize_write_collapses_the_chain_to_the_surface() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-opt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = std::fs::read_to_string("tests/fixtures/forwarders/main.go").expect("fixture");
    std::fs::write(dir.join("main.go"), &source).expect("fixture copy");
    let (code, _, err) = run(&["--optimize", "--write", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let fixed = std::fs::read_to_string(dir.join("main.go")).expect("fixed file");
    assert!(
        fixed.contains("func Total(v int) int { return x(v) }"),
        "{fixed}"
    );
    assert!(!fixed.contains("func f0"), "{fixed}");
    assert!(!fixed.contains("func f1"), "{fixed}");
    assert!(!fixed.contains("func f2"), "{fixed}");
    assert!(fixed.lines().count() < source.lines().count(), "{fixed}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_config_document_that_disagrees_with_the_runtime_default_is_a_finding() {
    let (code, out, _) = run(&["--coherence", "tests/fixtures/config"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("`all`"), "{out}");
    assert!(out.contains("false"), "{out}");
    assert!(out.contains("true"), "{out}");
}

#[test]
fn perfect_refuses_a_red_suite() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-red-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("go.mod"), "module example.com/red\n\ngo 1.27\n").expect("go.mod");
    std::fs::write(dir.join("main.go"), "package main\n\nfunc main() {}\n").expect("main.go");
    std::fs::write(
        dir.join("main_test.go"),
        "package main\n\nimport \"testing\"\n\nfunc TestRed(t *testing.T) { t.Fatal(\"red\") }\n",
    )
    .expect("main_test.go");
    let (code, out, err) = run(&["--perfect", &dir.display().to_string()]);
    let combined = format!("{out}\n{err}");
    assert_eq!(code, 2, "{combined}");
    assert!(combined.contains("go test red"), "{combined}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_route_without_a_witness_is_a_gap() {
    let (code, out, _) = run(&["--routes", "tests/fixtures/routes"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("unwitnessed-route"), "{out}");
    assert!(out.contains("/health"), "{out}");
}

#[test]
fn route_repair_writes_a_handler_witness() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-route-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::copy("tests/fixtures/routes/main.go", dir.join("main.go")).expect("fixture");
    let (code, _, err) = run(&["--routes", "--repair", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let witness = std::fs::read_to_string(dir.join("route_witness_test.go")).expect("witness");
    assert!(witness.contains("TestRoute1Witness"), "{witness}");
    assert!(witness.contains("health(rec, req)"), "{witness}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rust_cli_hidden_command_is_repaired_into_the_help() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-rust-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::copy("tests/fixtures/rust-cli/main.rs", dir.join("main.rs")).expect("fixture");
    let (code, out, _) = run(&["--rust-cli", &dir.join("main.rs").display().to_string()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("hidden-command: doctor"), "{out}");
    let (code, _, err) = run(&[
        "--rust-cli",
        "--repair",
        &dir.join("main.rs").display().to_string(),
    ]);
    assert_eq!(code, 0, "{err}");
    let (code, out, _) = run(&["--rust-cli", &dir.join("main.rs").display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_ts_route_without_a_witness_is_a_gap() {
    let (code, out, _) = run(&["--ts-routes", "tests/fixtures/ts-routes"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("/hello"), "{out}");
    assert!(!out.contains("unwitnessed-ts-route: GET / "), "{out}");
}

#[test]
fn ts_route_repair_writes_a_vitest_witness() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in ["index.ts", "index.test.ts"] {
        std::fs::copy(format!("tests/fixtures/ts-routes/{name}"), dir.join(name)).expect("fixture");
    }
    let (code, _, err) = run(&["--ts-routes", "--repair", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let witness = std::fs::read_to_string(dir.join("route_witness.test.ts")).expect("witness");
    assert!(
        witness.contains("app.request('http://localhost/hello')"),
        "{witness}"
    );
    assert!(witness.contains("import app from './index'"), "{witness}");
    assert!(witness.contains("toBe(404)"), "{witness}");
    assert!(witness.contains("toBe(500)"), "{witness}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_clock_is_frozen_and_a_filesystem_effect_is_witnessed() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-effects-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in ["index.ts", "index.test.ts"] {
        std::fs::copy(format!("tests/fixtures/ts-effects/{name}"), dir.join(name))
            .expect("fixture");
    }
    let (code, out, err) = run(&["--ts-routes", "--repair", &dir.display().to_string()]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("database effect"), "{err}");
    let witness = std::fs::read_to_string(dir.join("route_witness.test.ts")).expect("witness");
    assert!(witness.contains("vi.useFakeTimers()"), "{witness}");
    assert!(witness.contains("/clock"), "{witness}");
    assert!(witness.contains("writeFileSync(\"x\""), "{witness}");
    assert!(witness.contains("test('GET /files'"), "{witness}");
    assert!(!witness.contains("test('GET /db'"), "{witness}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_false_errors_section_is_a_contract_finding_and_is_removed() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-contract-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("temp dir");
    std::fs::copy(
        "tests/fixtures/rust-contracts/src/lib.rs",
        dir.join("src/lib.rs"),
    )
    .expect("fixture");
    let (code, out, _) = run(&["--rust-contracts", &dir.join("src").display().to_string()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("contract-finding"), "{out}");
    assert!(out.contains("errors"), "{out}");
    let (code, _, err) = run(&[
        "--rust-contracts",
        "--repair",
        &dir.join("src").display().to_string(),
    ]);
    assert_eq!(code, 0, "{err}");
    let repaired = std::fs::read_to_string(dir.join("src/lib.rs")).expect("repaired");
    assert!(!repaired.contains("# Errors"), "{repaired}");
    let (code, out, _) = run(&["--rust-contracts", &dir.join("src").display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_binding_law_is_inferred_from_the_healthy_instances() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-infer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::copy("tests/fixtures/infer/main.go", dir.join("main.go")).expect("fixture");
    let (code, out, _) = run(&["--infer-bindings", &dir.display().to_string()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("(bind(?0, ?1), declared(?1))"), "{out}");
    assert!(out.contains("missing declared(\"debug\")"), "{out}");
    let (code, _, err) = run(&["--infer-bindings", "--fix", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let fixed = std::fs::read_to_string(dir.join("main.go")).expect("fixed");
    assert!(!fixed.contains("BindPFlag(\"debug\""), "{fixed}");
    let (code, out, _) = run(&["--infer-bindings", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_extractor_shape_is_induced_from_a_new_idiom() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-shape-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::copy("tests/fixtures/shape/main.go", dir.join("main.go")).expect("fixture");
    let (code, out, _) = run(&["--infer-shape", &dir.display().to_string()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("reference Get#0"), "{out}");
    assert!(out.contains("Set#0"), "{out}");
    assert!(out.contains("outlier: Get#0 \"missing\""), "{out}");
    let (code, _, err) = run(&["--infer-shape", "--declare", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let fixed = std::fs::read_to_string(dir.join("main.go")).expect("fixed");
    assert!(
        fixed.contains("config.Set(\"missing\", false)")
            || fixed.contains("config.Set(&missing, \"missing\", "),
        "{fixed}"
    );
    let (code, out, _) = run(&["--infer-shape", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_viper_key_bound_by_two_commands_is_repaired() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-bindings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in ["org.go", "repo.go"] {
        std::fs::copy(format!("tests/fixtures/bindings/{name}"), dir.join(name)).expect("fixture");
    }
    let (code, out, _) = run(&["--bindings", &dir.display().to_string()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("cross-command: "), "{out}");
    assert!(
        out.contains("conflict: viper key \"token\" is bound to"),
        "{out}"
    );
    assert!(out.contains("repoCmd"), "{out}");
    let (code, _, err) = run(&["--bindings", "--repair", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let repo = std::fs::read_to_string(dir.join("repo.go")).expect("repo");
    assert!(
        repo.contains("BindPFlag(\"repo.token\", repoCmd.Flags().Lookup(\"token\"))"),
        "{repo}"
    );
    assert!(repo.contains("BindEnv(\"repo.token\""), "{repo}");
    assert!(repo.contains("GetString(\"repo.token\")"), "{repo}");
    assert!(repo.contains("Lookup(\"token\")"), "{repo}");
    let org = std::fs::read_to_string(dir.join("org.go")).expect("org");
    assert!(org.contains("BindPFlag(\"token\""), "{org}");
    let (code, out, _) = run(&["--bindings", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_byte_identical_ts_definition_is_cut_to_one_module() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("src/a.ts"),
        "const double = (n: number) => n * 2;\n\nexport const a = double(2);\n",
    )
    .expect("a");
    std::fs::write(
        dir.join("src/b.ts"),
        "const double = (n: number) => n * 2;\n\nexport const b = double(3);\n",
    )
    .expect("b");
    let (code, out, err) = run(&[
        "--ts-cut-duplicate=double",
        "--write",
        "--suite=true",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("src/double.ts"), "{out}");
    assert!(out.contains("proof: body "), "{out}");
    assert!(
        out.contains("interior: 2 copies -> 1 helper (50.0% fewer"),
        "{out}"
    );
    assert!(out.contains("suite after: true green"), "{out}");
    let shared = std::fs::read_to_string(dir.join("src/double.ts")).expect("shared");
    assert!(
        shared.contains("export function double(n: number)"),
        "{shared}"
    );
    for name in ["a.ts", "b.ts"] {
        let text = std::fs::read_to_string(dir.join("src").join(name)).expect("member");
        assert!(!text.contains("const double"), "{text}");
        assert!(
            text.contains("import { double } from \"./double.ts\";"),
            "{text}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_zero_reference_ts_body_is_cut_and_a_used_one_refuses() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-body-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("src/lib.ts"),
        "export function dead(): number {\n  return 1;\n}\n\nexport function live(): number {\n  return 2;\n}\n",
    )
    .expect("lib");
    std::fs::write(
        dir.join("src/main.ts"),
        "import { live } from './lib';\n\nexport const x = live();\n",
    )
    .expect("main");
    let (code, out, err) = run(&[
        "--ts-cut-function=dead",
        "--write",
        "--suite=true",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("census: 0 references"), "{out}");
    assert!(out.contains("oracle: name census"), "{out}");
    assert!(out.contains("entry"), "{out}");
    assert!(out.contains("suite after: true green"), "{out}");
    let lib = std::fs::read_to_string(dir.join("src/lib.ts")).expect("lib");
    assert!(!lib.contains("function dead"), "{lib}");
    assert!(lib.contains("function live"), "{lib}");
    let (code, _, err) = run(&[
        "--ts-cut-function=live",
        "--write",
        "--suite=true",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("referenced by"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_compiler_dead_module_is_cut_with_the_suite_gate() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-rust-dead-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"dead-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .expect("manifest");
    std::fs::write(
        dir.join("src/lib.rs"),
        "mod dead;\n\npub fn live() -> i32 { 1 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn live_is_one() {\n        assert_eq!(super::live(), 1);\n    }\n}\n",
    )
    .expect("lib");
    std::fs::write(
        dir.join("src/dead.rs"),
        "fn unused_helper(x: i32) -> i32 { x + 1 }\n",
    )
    .expect("dead");
    let (code, out, err) = run(&[
        "--rust-cut-dead=src/dead.rs",
        "--write",
        "--suite=cargo test",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("dead module:"), "{out}");
    assert!(out.contains("compiler: 1 dead_code item"), "{out}");
    assert!(out.contains("oracle: cargo dead_code"), "{out}");
    assert!(out.contains("mod:"), "{out}");
    assert!(out.contains("100.0% of the file"), "{out}");
    assert!(out.contains("suite after: cargo test green"), "{out}");
    assert!(!dir.join("src/dead.rs").is_file());
    let lib = std::fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(!lib.contains("mod dead;"), "{lib}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_dead_file_is_cut_with_an_import_census_and_a_suite_gate() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-dead-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("src/main.ts"),
        "import { used } from './used';\nexport const x = used();\n",
    )
    .expect("main");
    std::fs::write(dir.join("src/used.ts"), "export const used = () => 1;\n").expect("used");
    std::fs::write(dir.join("src/dead.ts"), "export const dead = () => 2;\n").expect("dead");
    let (code, _, err) = run(&[
        "--ts-cut-dead=src/used.ts",
        "--write",
        "--suite=true",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("still imported by"), "{err}");
    let (code, out, err) = run(&[
        "--ts-cut-dead=src/dead.ts",
        "--write",
        "--suite=true",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("0 importers across"), "{out}");
    assert!(out.contains("oracle: import census"), "{out}");
    assert!(out.contains("100.0% of the file"), "{out}");
    assert!(out.contains("suite after: true green"), "{out}");
    assert!(!dir.join("src/dead.ts").is_file());
    assert!(dir.join("src/used.ts").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_red_suite_refuses_the_duplicate_cut() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-suite-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("src/a.ts"),
        "const double = (n: number) => n * 2;\n",
    )
    .expect("a");
    std::fs::write(
        dir.join("src/b.ts"),
        "const double = (n: number) => n * 2;\n",
    )
    .expect("b");
    let (code, _, err) = run(&[
        "--ts-cut-duplicate=double",
        "--write",
        "--suite=false",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("suite red"), "{err}");
    assert!(!dir.join("src/double.ts").is_file());
    let a = std::fs::read_to_string(dir.join("src/a.ts")).expect("a");
    assert!(a.contains("const double"), "{a}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_differing_ts_body_is_not_cut() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-cut-diff-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("src/a.ts"),
        "const double = (n: number) => n * 2;\n",
    )
    .expect("a");
    std::fs::write(
        dir.join("src/b.ts"),
        "const double = (n: number) => n * 3;\n",
    )
    .expect("b");
    let (code, _, err) = run(&[
        "--ts-cut-duplicate=double",
        "--write",
        &dir.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("differ"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_prose_sum_clause_synthesizes_an_aggregate_route() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-sum-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in [
        "server.js",
        "src/routes/tiles.js",
        "test/helpers/server.mjs",
    ] {
        let target = dir.join(name);
        std::fs::create_dir_all(target.parent().unwrap()).expect("parent");
        std::fs::copy(format!("tests/fixtures/ts-witness/{name}"), &target).expect("fixture");
    }
    let clause =
        "GET /api/pages/:pageId/tile-width-sum returns the sum of w for the tiles on the page";
    let (code, out, err) = run(&[&format!("--ts-prose={clause}"), &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}\n{err}");
    let route = std::fs::read_to_string(dir.join("src/routes/tileWidthSum.js")).expect("route");
    assert!(
        route.contains("SELECT SUM(w) AS total FROM tiles WHERE page_id = ?"),
        "{route}"
    );
    let witness =
        std::fs::read_to_string(dir.join("test/route_witness.prose.test.mjs")).expect("witness");
    assert!(
        witness.contains("assert.equal(res.body.total, 5)"),
        "{witness}"
    );
    assert!(witness.contains("\"w\":2"), "{witness}");
    assert!(witness.contains("\"w\":3"), "{witness}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_prose_sum_clause_and_its_route_share_the_spec_key() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-route-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in [
        "server.js",
        "src/routes/tiles.js",
        "test/helpers/server.mjs",
    ] {
        let target = dir.join(name);
        std::fs::create_dir_all(target.parent().unwrap()).expect("parent");
        std::fs::copy(format!("tests/fixtures/ts-witness/{name}"), &target).expect("fixture");
    }
    let clause =
        "GET /api/pages/:pageId/tile-width-sum returns the sum of w for the tiles on the page";
    let root = dir.display().to_string();
    let (code, spec, err) = run(&[&format!("--ts-prose-spec={clause}"), &root]);
    assert_eq!(code, 0, "{spec}\n{err}");
    let value: serde_json::Value = serde_json::from_str(spec.trim()).expect("route spec json");
    let route = &value["route"];
    let key = format!(
        "{}|{}|{}|{}",
        route["kind"].as_str().expect("kind"),
        route["table"].as_str().expect("table"),
        route["where"].as_str().expect("where"),
        route["field"].as_str().expect("field")
    );
    assert_eq!(key, "sum|tiles|page_id|w", "{spec}");
    let (code, out, err) = run(&[&format!("--ts-prose={clause}"), &root]);
    assert_eq!(code, 0, "{out}\n{err}");
    let route = std::fs::read_to_string(dir.join("src/routes/tileWidthSum.js")).expect("route");
    let field = route
        .split("SELECT SUM(")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .expect("sum field");
    let table = route
        .split(" FROM ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .expect("table");
    let where_col = route
        .split(" WHERE ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .expect("where");
    let sql_key = format!("sum|{table}|{where_col}|{field}");
    assert_eq!(key, sql_key, "the prose spec and the route body differ");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_spec_outside_the_fragment_refuses_by_name() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-refusal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let clause =
        "GET /api/pages/:pageId/tile-average returns the average of w for the tiles on the page";
    let root = dir.display().to_string();
    let (code, out, err) = run(&[&format!("--ts-prose-spec={clause}"), &root]);
    assert_eq!(code, 1, "{out}\n{err}");
    assert!(err.contains("needs an operation"), "{err}");
    assert!(err.contains("sum of"), "{err}");
    assert!(!out.contains("\"route\""), "a refusal emits no spec: {out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_composed_prose_clause_synthesizes_count_and_sum() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-composed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in [
        "server.js",
        "src/routes/tiles.js",
        "test/helpers/server.mjs",
    ] {
        let target = dir.join(name);
        std::fs::create_dir_all(target.parent().unwrap()).expect("parent");
        std::fs::copy(format!("tests/fixtures/ts-witness/{name}"), &target).expect("fixture");
    }
    let clause = "GET /api/pages/:pageId/tile-stats returns the number of tiles and the sum of w for the tiles on the page";
    let root = dir.display().to_string();
    let (code, spec, err) = run(&[&format!("--ts-prose-spec={clause}"), &root]);
    assert_eq!(code, 0, "{spec}\n{err}");
    let value: serde_json::Value = serde_json::from_str(spec.trim()).expect("route spec json");
    let route = &value["route"];
    assert_eq!(route["kind"], "composed", "{spec}");
    assert_eq!(route["table"], "tiles", "{spec}");
    assert_eq!(route["where"], "page_id", "{spec}");
    assert_eq!(route["field"], "w", "{spec}");
    let operations = route["operations"].as_array().expect("operations");
    assert_eq!(operations.len(), 2, "{spec}");
    assert_eq!(operations[0]["kind"], "count", "{spec}");
    assert_eq!(operations[1]["kind"], "sum", "{spec}");
    assert_eq!(operations[1]["field"], "w", "{spec}");
    let key = format!(
        "{}|{}+{}|{}|{}|{}",
        route["kind"].as_str().unwrap(),
        operations[0]["kind"].as_str().unwrap(),
        operations[1]["kind"].as_str().unwrap(),
        route["table"].as_str().unwrap(),
        route["where"].as_str().unwrap(),
        route["field"].as_str().unwrap()
    );
    assert_eq!(key, "composed|count+sum|tiles|page_id|w", "{spec}");
    let (code, out, err) = run(&[&format!("--ts-prose={clause}"), &root]);
    assert_eq!(code, 0, "{out}\n{err}");
    let route =
        std::fs::read_to_string(dir.join("src/routes/tileStats.js")).expect("composed route");
    assert!(
        route.contains("SELECT COUNT(*) AS count, SUM(w) AS total FROM tiles WHERE page_id = ?"),
        "{route}"
    );
    assert!(
        route.contains("return { count: row.count, total: row.total }"),
        "{route}"
    );
    let witness =
        std::fs::read_to_string(dir.join("test/route_witness.prose.test.mjs")).expect("witness");
    assert!(
        witness.contains("assert.equal(res.body.count, 2)"),
        "{witness}"
    );
    assert!(
        witness.contains("assert.equal(res.body.total, 5)"),
        "{witness}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_prose_clause_synthesizes_a_latest_route_and_witness() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-prose-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in [
        "server.js",
        "src/routes/tiles.js",
        "test/helpers/server.mjs",
    ] {
        let target = dir.join(name);
        std::fs::create_dir_all(target.parent().unwrap()).expect("parent");
        std::fs::copy(format!("tests/fixtures/ts-witness/{name}"), &target).expect("fixture");
    }
    let root = dir.display().to_string();
    let clause = "GET /api/pages/:pageId/latest-tile returns the most recent tile on the page";
    let (code, out, err) = run(&[&format!("--ts-prose={clause}"), &root]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("witnessed 1 case(s)"), "{out}");
    let route = std::fs::read_to_string(dir.join("src/routes/latestTile.js")).expect("route");
    assert!(
        route.contains("ORDER BY position DESC, id DESC LIMIT 1"),
        "{route}"
    );
    let witness =
        std::fs::read_to_string(dir.join("test/route_witness.prose.test.mjs")).expect("witness");
    assert!(witness.contains("{\"title\":\"A\""), "{witness}");
    assert!(witness.contains("{\"title\":\"B\""), "{witness}");
    assert!(
        witness.contains("assert.equal(res.body.title, \"B\")"),
        "{witness}"
    );
    let (code, _, _) = run(&[&format!("--ts-prose={clause}"), &root]);
    assert_eq!(code, 0);
    let server = std::fs::read_to_string(dir.join("server.js")).expect("server");
    assert_eq!(server.matches("latestTileRoutes").count(), 2, "{server}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_seeded_witness_and_a_missing_route_are_synthesized() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-witness-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in [
        "server.js",
        "spec.json",
        "src/routes/tiles.js",
        "test/helpers/server.mjs",
    ] {
        let target = dir.join(name);
        std::fs::create_dir_all(target.parent().unwrap()).expect("parent");
        std::fs::copy(format!("tests/fixtures/ts-witness/{name}"), &target).expect("fixture");
    }
    let root = dir.display().to_string();
    let (code, out, err) = run(&["--ts-witness=spec.json", &root]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("witnessed 2 case(s)"), "{out}");
    let route = std::fs::read_to_string(dir.join("src/routes/tileCount.js")).expect("route");
    assert!(
        route.contains("COUNT(*) AS count FROM tiles WHERE page_id = ?"),
        "{route}"
    );
    let server = std::fs::read_to_string(dir.join("server.js")).expect("server");
    assert!(
        server.contains("import tileCountRoutes from './src/routes/tileCount.js'"),
        "{server}"
    );
    assert!(server.contains("app.register(tileCountRoutes)"), "{server}");
    let witness =
        std::fs::read_to_string(dir.join("test/api/route_witness.seed.test.mjs")).expect("witness");
    assert!(witness.contains("const page = seed0.body.id"), "{witness}");
    assert!(witness.contains("`/api/pages/${page}/tiles`"), "{witness}");
    assert!(
        witness.contains("assert.equal(res.body.length, 1)"),
        "{witness}"
    );
    assert!(
        witness.contains("assert.equal(res.body[0].type, \"link\")"),
        "{witness}"
    );
    assert!(
        witness.contains("assert.equal(res.body.count, 1)"),
        "{witness}"
    );
    let (code, _, _) = run(&["--ts-witness=spec.json", &root]);
    assert_eq!(code, 0);
    let server = std::fs::read_to_string(dir.join("server.js")).expect("server");
    assert_eq!(server.matches("tileCountRoutes").count(), 2, "{server}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_service_route_is_witnessed_with_a_real_in_memory_database() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-db-service-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::copy("tests/fixtures/ts-db-service/app.mjs", dir.join("app.mjs")).expect("fixture");
    let (code, out, _) = run(&["--ts-routes", &dir.display().to_string()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("GET /api/notes"), "{out}");
    let (code, _, err) = run(&["--ts-routes", "--repair", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let witness = std::fs::read_to_string(dir.join("route_witness.test.mjs")).expect("witness");
    assert!(witness.contains("STATE_DB: ':memory:'"), "{witness}");
    assert!(witness.contains("spawn("), "{witness}");
    let status = std::process::Command::new("node")
        .arg("--test")
        .arg("route_witness.test.mjs")
        .current_dir(&dir)
        .status();
    if let Ok(status) = status {
        assert!(status.success(), "the witness failed");
    }
    let (code, out, _) = run(&["--ts-routes", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_ts_route_shape_is_induced_and_repaired() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-ts-shape-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for name in ["index.ts", "index.test.ts"] {
        std::fs::copy(format!("tests/fixtures/ts-routes/{name}"), dir.join(name)).expect("fixture");
    }
    let (code, out, _) = run(&["--ts-infer-shape", &dir.display().to_string()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("reference get#0"), "{out}");
    assert!(out.contains("outlier: GET /hello"), "{out}");
    let (code, _, err) = run(&["--ts-routes", "--repair", &dir.display().to_string()]);
    assert_eq!(code, 0, "{err}");
    let (code, out, _) = run(&["--ts-infer-shape", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_write_without_a_behavior_oracle_refuses_every_cut() {
    // A preview is free; a write needs a named suite. The proof alone (an
    // import census, a body key, the compiler's dead_code) is not a behavior
    // oracle. Each refusal leaves the source untouched.
    let ts = std::env::temp_dir().join(format!("rheo-lint-no-oracle-ts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ts);
    std::fs::create_dir_all(ts.join("src")).expect("src");
    std::fs::write(ts.join("src/main.ts"), "export const x = 1;\n").expect("main");
    std::fs::write(ts.join("src/unused.ts"), "export const unused = 2;\n").expect("unused");
    let (code, _, err) = run(&[
        "--ts-cut-dead=src/unused.ts",
        "--write",
        &ts.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("no behavior oracle"), "{err}");
    assert!(ts.join("src/unused.ts").is_file());

    std::fs::write(
        ts.join("src/lib.ts"),
        "export function orphan(): number {\n  return 1;\n}\n",
    )
    .expect("lib");
    let (code, _, err) = run(&[
        "--ts-cut-function=orphan",
        "--write",
        &ts.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("no behavior oracle"), "{err}");
    assert!(ts.join("src/lib.ts").is_file());

    std::fs::write(
        ts.join("src/a.ts"),
        "const double = (n: number) => n * 2;\n",
    )
    .expect("a");
    std::fs::write(
        ts.join("src/b.ts"),
        "const double = (n: number) => n * 2;\n",
    )
    .expect("b");
    let (code, _, err) = run(&[
        "--ts-cut-duplicate=double",
        "--write",
        &ts.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("no behavior oracle"), "{err}");
    assert!(!ts.join("src/double.ts").is_file());

    let rust = std::env::temp_dir().join(format!("rheo-lint-no-oracle-rs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&rust);
    std::fs::create_dir_all(rust.join("src")).expect("src");
    std::fs::write(
        rust.join("Cargo.toml"),
        "[package]\nname = \"no-oracle-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .expect("manifest");
    std::fs::write(
        rust.join("src/lib.rs"),
        "mod dead;\n\npub fn live() -> i32 { 1 }\n",
    )
    .expect("lib");
    std::fs::write(
        rust.join("src/dead.rs"),
        "fn unused(x: i32) -> i32 { x + 1 }\n",
    )
    .expect("dead");
    let (code, _, err) = run(&[
        "--rust-cut-dead=src/dead.rs",
        "--write",
        &rust.display().to_string(),
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(err.contains("no behavior oracle"), "{err}");
    assert!(rust.join("src/dead.rs").is_file());
    let _ = std::fs::remove_dir_all(&ts);
    let _ = std::fs::remove_dir_all(&rust);
}
