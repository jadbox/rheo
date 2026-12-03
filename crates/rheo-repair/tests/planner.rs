//! Frozen multi-step cases: the greedy one-action loop must fail; the
//! oracle-backed planner must compose a green repair.

use plugin_api::SandboxPolicy;
use rheo_repair::planner::{Request, greedy, search};
use rheo_repair::provider::CompilerProvider;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Cargo fixtures share a target directory; parallel tests can starve the
/// planner's `cargo check` and turn a real plan into a false no-plan.
static CARGO_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    CARGO_LOCK.lock().unwrap()
}

fn cases_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../experiments/repair/cases.jsonl")
}

fn write_case(root: &Path, value: &Value) {
    let files = value
        .get("files")
        .and_then(Value::as_object)
        .expect("files");
    for (path, content) in files {
        let target = root.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(target, content.as_str().expect("content")).expect("write");
    }
}

#[test]
fn planner_composes_where_greedy_fails() {
    let _serial = serial();
    let started = std::time::Instant::now();
    let cases = fs::read_to_string(cases_path()).expect("cases");
    for line in cases.lines().filter(|line| !line.trim().is_empty()) {
        let value: Value = serde_json::from_str(line).expect("case");
        let id = value.get("id").and_then(Value::as_str).expect("id");
        let root = PathBuf::from("/tmp/opencode")
            .join("rheo-repair-cases")
            .join(format!("{id}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        write_case(&root, &value);

        let provider = CompilerProvider {
            command: "cargo check --message-format=json".to_string(),
            sandbox: SandboxPolicy::None,
        };
        let request = Request {
            root: &root,
            repro: "cargo check",
            suite: Some("cargo test"),
            provider: &provider,
            sandbox: SandboxPolicy::None,
            frozen: &[],
            max_depth: 6,
        };
        let greedy_ok = greedy(&request).expect("greedy");
        assert!(!greedy_ok, "{id}: greedy unexpectedly repaired the case");

        let plan = search(&request)
            .expect("search")
            .unwrap_or_else(|| panic!("{id}: planner found no plan"));
        assert!(
            plan.steps.len() >= 2,
            "{id}: planner used {} steps, expected a multi-step repair",
            plan.steps.len()
        );

        let output = Command::new("cargo")
            .args(["test", "--quiet"])
            .current_dir(&root)
            .output()
            .expect("cargo test");
        assert!(output.status.success(), "{id}: final cargo test is red");
        let _ = fs::remove_dir_all(&root);
    }
    eprintln!("planner cases: {:?}", started.elapsed());
}

fn temp_root(id: &str) -> PathBuf {
    let root = PathBuf::from("/tmp/opencode")
        .join("rheo-repair-invariants")
        .join(format!("{id}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("root");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"invariant\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    root
}

#[test]
fn a_failed_search_leaves_the_tree_byte_identical() {
    let _serial = serial();
    let root = temp_root("failed");
    let source = "fn main() {\n    let _ = Path::new(\"x\");\n    let _: HashMap<String, String> = HashMap::new();\n}\n";
    fs::write(root.join("src/main.rs"), source).expect("main");
    let provider = CompilerProvider {
        command: "cargo check --message-format=json".to_string(),
        sandbox: SandboxPolicy::None,
    };
    let request = Request {
        root: &root,
        repro: "cargo check",
        suite: None,
        provider: &provider,
        sandbox: SandboxPolicy::None,
        frozen: &[],
        max_depth: 1,
    };
    assert!(search(&request).expect("search").is_none());
    assert_eq!(
        fs::read_to_string(root.join("src/main.rs")).expect("read"),
        source
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_suite_red_candidate_restores_the_tree() {
    let _serial = serial();
    let root = temp_root("suite-red");
    let source = "fn main() {\n    let _ = Path::new(\"x\");\n    let _: HashMap<String, String> = HashMap::new();\n}\n\n#[test]\nfn fails() {\n    assert!(false);\n}\n";
    fs::write(root.join("src/main.rs"), source).expect("main");
    let provider = CompilerProvider {
        command: "cargo check --message-format=json".to_string(),
        sandbox: SandboxPolicy::None,
    };
    let request = Request {
        root: &root,
        repro: "cargo check",
        suite: Some("cargo test"),
        provider: &provider,
        sandbox: SandboxPolicy::None,
        frozen: &[],
        max_depth: 4,
    };
    assert!(search(&request).expect("search").is_none());
    assert_eq!(
        fs::read_to_string(root.join("src/main.rs")).expect("read"),
        source
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_frozen_action_is_refused_before_the_search() {
    let _serial = serial();
    let root = temp_root("frozen-guard");
    let source = "fn main() {\n    let _ = Path::new(\"x\");\n}\n";
    fs::write(root.join("src/main.rs"), source).expect("main");
    let provider = CompilerProvider {
        command: "cargo check --message-format=json".to_string(),
        sandbox: SandboxPolicy::None,
    };
    let frozen = vec![PathBuf::from("src/main.rs")];
    let request = Request {
        root: &root,
        repro: "cargo check",
        suite: None,
        provider: &provider,
        sandbox: SandboxPolicy::None,
        frozen: &frozen,
        max_depth: 2,
    };
    let error = search(&request).expect_err("frozen search");
    assert!(error.contains("frozen"), "{error}");
    assert_eq!(
        fs::read_to_string(root.join("src/main.rs")).expect("read"),
        source
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_planner_ledger_records_a_frozen_digest() {
    let _serial = serial();
    let cases = fs::read_to_string(cases_path()).expect("cases");
    let value: Value = serde_json::from_str(
        cases
            .lines()
            .find(|line| !line.trim().is_empty())
            .expect("case"),
    )
    .expect("case");
    let id = value.get("id").and_then(Value::as_str).expect("id");
    let root = PathBuf::from("/tmp/opencode")
        .join("rheo-repair-frozen")
        .join(format!("{id}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    write_case(&root, &value);
    let provider = CompilerProvider {
        command: "cargo check --message-format=json".to_string(),
        sandbox: SandboxPolicy::None,
    };
    let frozen = vec![PathBuf::from("Cargo.toml")];
    let request = Request {
        root: &root,
        repro: "cargo check",
        suite: Some("cargo test"),
        provider: &provider,
        sandbox: SandboxPolicy::None,
        frozen: &frozen,
        max_depth: 6,
    };
    let plan = search(&request)
        .expect("search")
        .unwrap_or_else(|| panic!("{id}: no plan"));
    let observation = plan
        .ledger
        .observations
        .iter()
        .find(|observation| observation.scheme == "frozen")
        .expect("frozen observation");
    assert_eq!(observation.subject, "Cargo.toml");
    let ledger_digest = observation.digest.clone().expect("digest");
    let changed = format!(
        "{}\n# tampered\n",
        fs::read_to_string(root.join("Cargo.toml")).expect("manifest")
    );
    fs::write(root.join("Cargo.toml"), &changed).expect("tamper");
    let now = format!(
        "{:016x}",
        rheo_reason::canonical::fnv1a64(&fs::read(root.join("Cargo.toml")).expect("read"))
    );
    assert_ne!(ledger_digest, now, "a frozen digest must change");
    let _ = fs::remove_dir_all(&root);
}
