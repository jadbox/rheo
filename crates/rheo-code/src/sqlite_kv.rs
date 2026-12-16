//! Declared local SQLite key-value CLI family and its deterministic test plan.
//!
//! The backend links the system `libsqlite3` through one small FFI wrapper; no
//! generated crate needs a network fetch. The test plan is derived from the
//! declared `Storage:`/`Commands:` fields and cited `Acceptance:` rows.

use crate::assemble::GeneratedProgram;
use crate::feature_spec::FeatureSpec;
use crate::proposal::Citation;
use crate::test_plan::{
    Action, Assertion, Step, TestCase, TestPlan,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KvStorage {
    Sqlite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum KvCommand {
    Write,
    Read,
    Delete,
    List,
}

impl KvCommand {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "write" => Some(Self::Write),
            "read" => Some(Self::Read),
            "delete" => Some(Self::Delete),
            "list" => Some(Self::List),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Read => "read",
            Self::Delete => "delete",
            Self::List => "list",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct KvCapability {
    storage: KvStorage,
    commands: Vec<KvCommand>,
}

fn capability(feature: &FeatureSpec) -> Result<KvCapability, String> {
    if !feature.is_defined() {
        return Err(format!("feature is {}", feature.status.label()));
    }
    let storage = feature.storage.as_deref().ok_or("missing storage: sqlite")?;
    let storage = match storage.trim().to_ascii_lowercase().as_str() {
        "sqlite" => KvStorage::Sqlite,
        other => return Err(format!("unsupported storage: {other}")),
    };
    if let Some(surface) = &feature.surface
        && !surface.trim().eq_ignore_ascii_case("cli")
    {
        return Err(format!("unsupported surface: {surface}"));
    }
    let mut commands = Vec::new();
    for declaration in &feature.commands {
        let word = declaration
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let command = KvCommand::parse(&word)
            .ok_or_else(|| format!("unsupported command: {declaration}"))?;
        if !commands.contains(&command) {
            commands.push(command);
        }
    }
    for required in [KvCommand::Write, KvCommand::Read, KvCommand::Delete, KvCommand::List] {
        if !commands.contains(&required) {
            return Err(format!("missing command: {}", required.label()));
        }
    }
    if !feature
        .inputs
        .iter()
        .any(|input| input.to_ascii_lowercase().contains("--db"))
    {
        return Err("missing input: --db PATH".to_string());
    }
    Ok(KvCapability { storage, commands })
}

pub fn matches(feature: &FeatureSpec) -> bool {
    feature
        .storage
        .as_deref()
        .is_some_and(|storage| storage.trim().eq_ignore_ascii_case("sqlite"))
}

pub fn generate_and_plan(feature: &FeatureSpec) -> Result<(GeneratedProgram, TestPlan), String> {
    let _capability = capability(feature)?;
    let plan = build_plan(feature)?;
    let program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), CARGO.to_string()),
            ("src/db.rs".to_string(), DB_RS.to_string()),
            ("src/main.rs".to_string(), MAIN_RS.to_string()),
        ],
        derived: Vec::new(),
        templated: vec![
            "sqlite_kv_db".to_string(),
            "sqlite_kv_main".to_string(),
            "sqlite_kv_tests".to_string(),
        ],
        test_plan: Some(plan.clone()),
    };
    Ok((program, plan))
}

pub fn build_plan(feature: &FeatureSpec) -> Result<TestPlan, String> {
    let capability = capability(feature)?;
    let KvStorage::Sqlite = capability.storage;
    let mut acceptance = Vec::new();
    let mut cases = Vec::new();
    for (index, row) in feature.acceptance.iter().enumerate() {
        acceptance.push(Citation::new(
            feature.span.file.clone(),
            feature.span.line,
            row.clone(),
        ));
        let lower = row.to_ascii_lowercase();
        let case = if lower.contains("write")
            && lower.contains("read")
            && (lower.contains("return") || lower.contains("value"))
        {
            write_then_read_case(index)
        } else if lower.contains("delete")
            && lower.contains("read")
            && (lower.contains("refus")
                || lower.contains("non-zero")
                || lower.contains("nonzero")
                || lower.contains("exit"))
        {
            delete_then_read_case(index)
        } else if (lower.contains("row")
            || lower.contains("queried")
            || lower.contains("sqlite file"))
            && (lower.contains("present")
                || lower.contains("queried")
                || lower.contains("row"))
        {
            sqlite_row_case(index)
        } else {
            return Err(format!(
                "no test planner template for acceptance `{row}`"
            ));
        };
        cases.push(case);
    }
    if cases.is_empty() {
        return Err("no acceptance rows to plan".to_string());
    }
    if capability.commands.contains(&KvCommand::List) {
        let command_index = acceptance.len();
        acceptance.push(Citation::new(
            feature.span.file.clone(),
            feature.span.line,
            format!(
                "declared command surface: {}",
                capability
                    .commands
                    .iter()
                    .map(|command| command.label())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
        cases.push(list_case(command_index));
    }
    verify_command_surface(&capability, &cases)?;
    let required_capabilities = crate::test_plan::capabilities_for_cases(&cases);
    Ok(TestPlan::new(
        feature.id.clone(),
        acceptance,
        required_capabilities,
        "target/debug/kv",
        cases,
    ))
}

fn verify_command_surface(capability: &KvCapability, cases: &[TestCase]) -> Result<(), String> {
    let invoked: std::collections::BTreeSet<String> = cases
        .iter()
        .flat_map(|case| case.steps.iter())
        .flat_map(|step| match &step.action {
            Action::Process { argv, .. } => argv.clone(),
            _ => Vec::new(),
        })
        .collect();
    for command in &capability.commands {
        if !invoked.contains(command.label()) {
            return Err(format!(
                "test planner gap: declared command `{}` has no case",
                command.label()
            ));
        }
    }
    Ok(())
}

fn list_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "list-prints-stored-rows",
        "list prints stored rows",
        acceptance_index,
        vec![
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "write", "alpha", "one"]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "write", "beta", "two"]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "list"]),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("alpha=one".to_string()),
                    Assertion::StdoutContains("beta=two".to_string()),
                ],
            ),
        ],
    )
}

fn process(argv: &[&str]) -> Action {
    Action::Process {
        argv: argv.iter().map(|value| value.to_string()).collect(),
        stdin: None,
        env: BTreeMap::new(),
        cwd: None,
        timeout_ms: None,
    }
}

fn write_step() -> Step {
    Step::new(
        process(&["{binary}", "--db", "{case}/kv.sqlite", "write", "greeting", "hello"]),
        vec![
            Assertion::ExitCode(0),
            Assertion::StdoutContains("ok".to_string()),
            Assertion::FileExists("{case}/kv.sqlite".to_string()),
        ],
    )
}

fn write_then_read_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "write-then-read",
        "write then read",
        acceptance_index,
        vec![
            write_step(),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "read", "greeting"]),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutEquals("hello\n".to_string()),
                ],
            ),
        ],
    )
}

fn delete_then_read_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "delete-then-read-refuses",
        "delete then read refuses",
        acceptance_index,
        vec![
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "write", "k", "v"]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "delete", "k"]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "read", "k"]),
                vec![
                    Assertion::ExitNonZero,
                    Assertion::StderrContains("not found".to_string()),
                ],
            ),
        ],
    )
}

fn sqlite_row_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "sqlite-row-persisted",
        "sqlite row persisted",
        acceptance_index,
        vec![Step::new(
            process(&["{binary}", "--db", "{case}/kv.sqlite", "write", "greeting", "hello"]),
            vec![
                Assertion::ExitCode(0),
                Assertion::SqliteQuery {
                    db: "{case}/kv.sqlite".to_string(),
                    sql: "SELECT key, value FROM kv WHERE key = 'greeting'".to_string(),
                    rows: vec![vec!["greeting".to_string(), "hello".to_string()]],
                },
            ],
        )],
    )
}

const CARGO: &str = r#"[package]
name = "kv"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "kv"
path = "src/main.rs"

[workspace]
"#;

const DB_RS: &str = r####"//! Minimal SQLite wrapper linking system libsqlite3.
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

#[repr(C)]
struct Sqlite3 {
    _private: [u8; 0],
}

#[repr(C)]
struct Sqlite3Stmt {
    _private: [u8; 0],
}

type Destructor = Option<unsafe extern "C" fn(*mut c_void)>;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open_v2(
        filename: *const c_char,
        db: *mut *mut Sqlite3,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close_v2(db: *mut Sqlite3) -> c_int;
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_busy_timeout(db: *mut Sqlite3, ms: c_int) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        callback: Option<unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3,
        sql: *const c_char,
        n_byte: c_int,
        stmt: *mut *mut Sqlite3Stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3Stmt,
        index: c_int,
        value: *const c_char,
        n: c_int,
        destructor: Destructor,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_column_text(stmt: *mut Sqlite3Stmt, col: c_int) -> *const u8;
    fn sqlite3_finalize(stmt: *mut Sqlite3Stmt) -> c_int;
}

unsafe fn transient() -> Destructor {
    std::mem::transmute::<isize, Destructor>(-1)
}

pub struct Db {
    raw: *mut Sqlite3,
}

impl Db {
    pub fn open(path: &str) -> Result<Self, String> {
        let path = CString::new(path).map_err(|_| "database path contains NUL".to_string())?;
        let mut raw: *mut Sqlite3 = std::ptr::null_mut();
        let flags = SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE;
        let rc = unsafe { sqlite3_open_v2(path.as_ptr(), &mut raw, flags, std::ptr::null()) };
        if rc != SQLITE_OK {
            let message = if raw.is_null() {
                "sqlite open failed".to_string()
            } else {
                unsafe { CStr::from_ptr(sqlite3_errmsg(raw)) }
                    .to_string_lossy()
                    .into_owned()
            };
            if !raw.is_null() {
                unsafe { sqlite3_close_v2(raw) };
            }
            return Err(message);
        }
        unsafe { sqlite3_busy_timeout(raw, 2_000) };
        Ok(Self { raw })
    }

    fn message(&self) -> String {
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.raw)) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn exec(&self, sql: &str) -> Result<(), String> {
        let sql = CString::new(sql).map_err(|_| "SQL contains NUL".to_string())?;
        let mut errmsg: *mut c_char = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_exec(
                self.raw,
                sql.as_ptr(),
                None,
                std::ptr::null_mut(),
                &mut errmsg,
            )
        };
        if rc == SQLITE_OK {
            return Ok(());
        }
        let message = if errmsg.is_null() {
            self.message()
        } else {
            let text = unsafe { CStr::from_ptr(errmsg) }
                .to_string_lossy()
                .into_owned();
            unsafe { sqlite3_free(errmsg as *mut c_void) };
            text
        };
        Err(message)
    }

    fn prepared(&self, sql: &str, params: &[&str]) -> Result<*mut Sqlite3Stmt, String> {
        let sql = CString::new(sql).map_err(|_| "SQL contains NUL".to_string())?;
        let mut stmt: *mut Sqlite3Stmt = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_prepare_v2(self.raw, sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
        };
        if rc != SQLITE_OK {
            return Err(self.message());
        }
        for (index, value) in params.iter().enumerate() {
            let value = CString::new(*value).map_err(|_| "value contains NUL".to_string())?;
            let rc = unsafe {
                sqlite3_bind_text(
                    stmt,
                    (index + 1) as c_int,
                    value.as_ptr(),
                    -1,
                    transient(),
                )
            };
            if rc != SQLITE_OK {
                unsafe { sqlite3_finalize(stmt) };
                return Err(self.message());
            }
        }
        Ok(stmt)
    }

    pub fn execute(&self, sql: &str, params: &[&str]) -> Result<(), String> {
        let stmt = self.prepared(sql, params)?;
        let rc = unsafe { sqlite3_step(stmt) };
        let error = if rc != SQLITE_DONE { Some(self.message()) } else { None };
        unsafe { sqlite3_finalize(stmt) };
        error.map_or(Ok(()), Err)
    }

    pub fn query(&self, sql: &str, params: &[&str]) -> Result<Vec<Vec<String>>, String> {
        let stmt = self.prepared(sql, params)?;
        let mut rows = Vec::new();
        loop {
            let rc = unsafe { sqlite3_step(stmt) };
            if rc == SQLITE_ROW {
                let value = unsafe {
                    let pointer = sqlite3_column_text(stmt, 0);
                    if pointer.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(pointer as *const c_char)
                            .to_string_lossy()
                            .into_owned()
                    }
                };
                rows.push(vec![value]);
            } else if rc == SQLITE_DONE {
                break;
            } else {
                let error = self.message();
                unsafe { sqlite3_finalize(stmt) };
                return Err(error);
            }
        }
        unsafe { sqlite3_finalize(stmt) };
        Ok(rows)
    }
}

impl Drop for Db {
    fn drop(&mut self) {
        unsafe { sqlite3_close_v2(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::Db;

    fn temp_db(tag: &str) -> String {
        let path = std::env::temp_dir().join(format!(
            "kv-db-{tag}-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        path.display().to_string()
    }

    #[test]
    fn round_trip_and_overwrite() {
        let path = temp_db("roundtrip");
        let db = Db::open(&path).expect("open");
        db.exec("CREATE TABLE kv(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .expect("schema");
        db.execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            &["greeting", "hello"],
        )
        .expect("write");
        let rows = db
            .query("SELECT value FROM kv WHERE key = ?1", &["greeting"])
            .expect("read");
        assert_eq!(rows, vec![vec!["hello".to_string()]]);
        db.execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            &["greeting", "bye"],
        )
        .expect("overwrite");
        assert_eq!(
            db.query("SELECT value FROM kv WHERE key = ?1", &["greeting"])
                .expect("read"),
            vec![vec!["bye".to_string()]]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn delete_then_read_is_empty() {
        let path = temp_db("delete");
        let db = Db::open(&path).expect("open");
        db.exec("CREATE TABLE kv(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .expect("schema");
        db.execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2)",
            &["k", "v"],
        )
        .expect("write");
        db.execute("DELETE FROM kv WHERE key = ?1", &["k"])
            .expect("delete");
        assert!(db
            .query("SELECT value FROM kv WHERE key = ?1", &["k"])
            .expect("read")
            .is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
"####;

const MAIN_RS: &str = r####"//! Generated by Rheo: local SQLite key-value CLI.
mod db;

use db::Db;
use std::process::exit;

fn usage() -> String {
    "usage: kv --db PATH write KEY VALUE | read KEY | delete KEY | list".to_string()
}

fn run(args: &[String]) -> Result<(), (i32, String)> {
    let mut db_path: Option<String> = None;
    let mut operands: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--db" {
            index += 1;
            if index >= args.len() {
                return Err((2, "missing --db path".to_string()));
            }
            db_path = Some(args[index].clone());
        } else {
            operands.push(args[index].clone());
        }
        index += 1;
    }
    let db_path = db_path.ok_or((2, usage()))?;
    let db = Db::open(&db_path).map_err(|error| (1, error))?;
    db.exec("CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
        .map_err(|error| (1, error))?;
    let command = operands
        .first()
        .map(String::as_str)
        .ok_or((2, usage()))?;
    match command {
        "write" => {
            if operands.len() < 3 {
                return Err((2, "write needs KEY VALUE".to_string()));
            }
            db.execute(
                "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                &[&operands[1], &operands[2]],
            )
            .map_err(|error| (1, error))?;
            println!("ok");
            Ok(())
        }
        "read" => {
            if operands.len() < 2 {
                return Err((2, "read needs KEY".to_string()));
            }
            let rows = db
                .query("SELECT value FROM kv WHERE key = ?1", &[&operands[1]])
                .map_err(|error| (1, error))?;
            match rows.first() {
                Some(row) => {
                    println!("{}", row[0]);
                    Ok(())
                }
                None => Err((4, format!("not found: {}", operands[1]))),
            }
        }
        "delete" => {
            if operands.len() < 2 {
                return Err((2, "delete needs KEY".to_string()));
            }
            db.execute("DELETE FROM kv WHERE key = ?1", &[&operands[1]])
                .map_err(|error| (1, error))?;
            println!("ok");
            Ok(())
        }
        "list" => {
            let rows = db
                .query("SELECT key || '=' || value FROM kv ORDER BY key", &[])
                .map_err(|error| (1, error))?;
            for row in rows {
                println!("{}", row[0]);
            }
            Ok(())
        }
        other => Err((2, format!("unknown command: {other}\n{}", usage()))),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err((code, message)) = run(&args) {
        eprintln!("{message}");
        exit(code);
    }
}
"####;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_spec::{FeatureStatus, parse_prompt};

    const PROMPT: &str = "\
Feature: local sqlite key-value cli; Inputs: --db PATH; write KEY VALUE; read KEY; delete KEY; list; Outputs: values on stdout; KV rows in a local sqlite file; Acceptance: write then read returns the written value in a new process; Acceptance: delete then read refuses with a non-zero exit; Acceptance: the written row is present when the sqlite file is queried directly; Storage: sqlite; Commands: write, read, delete, list; Surface: cli";

    #[test]
    fn declared_sqlite_feature_generates_a_plan_covering_every_command() {
        let feature = parse_prompt(PROMPT);
        assert_eq!(feature.status, FeatureStatus::Defined, "{feature:?}");
        assert_eq!(feature.storage.as_deref(), Some("sqlite"));
        let (program, plan) = generate_and_plan(&feature).expect("generate");
        assert!(program.file("src/db.rs").is_some_and(|src| src.contains("sqlite3_open_v2")));
        assert!(program.file("src/main.rs").is_some_and(|src| src.contains("not found:")));
        assert_eq!(plan.cases.len(), 4, "{plan:?}");
        assert!(plan.cases.iter().any(|case| case.id == "write-then-read"));
        assert!(plan.cases.iter().any(|case| case.id == "delete-then-read-refuses"));
        assert!(plan.cases.iter().any(|case| case.id == "sqlite-row-persisted"));
        assert!(plan.cases.iter().any(|case| case.id == "list-prints-stored-rows"));
        assert!(plan.cases[0].steps.iter().any(|step| step.expect.iter().any(|assertion| matches!(assertion, Assertion::FileExists(_)))));
        assert!(plan.cases[2].steps[0].expect.iter().any(|assertion| matches!(assertion, Assertion::SqliteQuery { .. })));
        assert_eq!(plan.required_capabilities, ["file", "process", "sqlite"]);
    }

    #[test]
    fn missing_declarations_and_unknown_acceptance_refuse_by_name() {
        let mut feature = parse_prompt(PROMPT);
        feature.storage = None;
        assert!(build_plan(&feature).expect_err("storage").contains("missing storage"));
        let mut feature = parse_prompt(PROMPT);
        feature.commands.retain(|command| !command.contains("delete"));
        assert!(build_plan(&feature).expect_err("command").contains("missing command: delete"));
        let mut feature = parse_prompt(PROMPT);
        feature.acceptance.push("the moon is blue".to_string());
        assert!(build_plan(&feature).expect_err("acceptance").contains("no test planner template"));
        let mut feature = parse_prompt(PROMPT);
        feature.commands.push("explode".to_string());
        assert!(build_plan(&feature).expect_err("command kind").contains("unsupported command"));
    }
}
