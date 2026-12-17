//! Behaviour trial, reader surfaces (P8.00, 2026-12-08): run `rheo-read`
//! and compare the observed output with the guide's claim. Each claim has
//! a mutant that must fail it. Nothing is wired here: a drift is a
//! finding, never a rewrite.

use std::path::{Path, PathBuf};
use std::process::Command;

fn reader() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rheo-read"))
}

fn wordnet() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict")
}

fn fixture(tag: &str, body: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("rheo-read-bh-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let text = dir.join("doc.txt");
    std::fs::write(&text, body).expect("fixture writes");
    let cache = dir.join("cache");
    (text, cache, dir)
}

fn run(mut command: Command, cache: &Path) -> (bool, String) {
    let output = command
        .env("XDG_CACHE_HOME", cache)
        .output()
        .expect("binary runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), text)
}

/// Claim: `--compact --json` publishes its counts and a claim ledger whose
/// rows carry the clause and its page. Mutant (negation): a document with a
/// fenced code block and no prose publishes no claim.
#[test]
fn compact_publishes_counts_and_clauses_with_pages() {
    let (text, cache, dir) = fixture(
        "compact",
        "The pump is off when the tank is full.\n\nThe valve is open.\n",
    );
    let mut command = reader();
    command
        .arg("--compact")
        .args(["--text"])
        .arg(&text)
        .arg("--json")
        .arg("--wordnet")
        .arg(wordnet());
    let (success, out) = run(command, &cache);
    assert!(success, "compact must succeed:\n{out}");
    assert!(out.contains("\"counts\""), "counts published:\n{out}");
    assert!(out.contains("\"claims\""), "claim ledger published:\n{out}");
    assert!(out.contains("\"page\""), "claims carry a page:\n{out}");
    assert!(
        out.contains("\"clause\""),
        "claims carry their clause:\n{out}"
    );
    // Mutant: a code-only document has no claim.
    let (code, cache2, dir2) = fixture("compact-code", "```\nlet x = 1;\n```\n");
    let mut command = reader();
    command
        .arg("--compact")
        .args(["--text"])
        .arg(&code)
        .arg("--json")
        .arg("--wordnet")
        .arg(wordnet());
    let (_, code_out) = run(command, &cache2);
    let mutant_survives = code_out.contains("\"pump\"") || code_out.contains("\"clause\": \"The");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&dir2).ok();
    assert!(
        !mutant_survives,
        "a code-only document must publish no prose claim"
    );
}

/// Claim: `--support-profile` refuses a path that does not exist, naming
/// the file, and exits non-zero. Mutant (subject swap): `none` is accepted.
#[test]
fn support_profile_refuses_a_missing_file_and_accepts_none() {
    let (text, cache, dir) = fixture(
        "profile",
        "The pump is off when the tank is full.\n\nThe tank is full.\n",
    );
    let missing = dir.join("absent.tsv");
    let mut command = reader();
    command
        .arg("--ask")
        .arg("--text")
        .arg(&text)
        .args(["--question", "is the pump off"])
        .arg("--support-profile")
        .arg(&missing)
        .arg("--wordnet")
        .arg(wordnet());
    let (success, out) = run(command, &cache);
    assert!(!success, "a missing profile must exit non-zero:\n{out}");
    assert!(
        out.contains("absent.tsv"),
        "the refusal names the missing file:\n{out}"
    );
    // Mutant: an explicit `none` is a valid declaration.
    let mut command = reader();
    command
        .arg("--ask")
        .arg("--text")
        .arg(&text)
        .args(["--question", "is the pump off"])
        .args(["--support-profile", "none"])
        .arg("--wordnet")
        .arg(wordnet());
    let (none_success, none_out) = run(command, &cache);
    std::fs::remove_dir_all(&dir).ok();
    assert!(none_success, "`none` must be accepted:\n{none_out}");
}

/// Claim: an answer cites the page of the passage it uses, and an absent
/// fact abstains. Mutant (negation): the absent fact must not be answered
/// with a citation.
#[test]
fn an_answer_cites_a_page_and_an_absent_fact_abstains() {
    let (text, cache, dir) = fixture(
        "ask",
        "The pump is off when the tank is full.\n\nThe tank is full.\n",
    );
    let mut command = reader();
    command
        .arg("--ask")
        .arg("--text")
        .arg(&text)
        .args(["--question", "is the pump off"])
        .arg("--wordnet")
        .arg(wordnet());
    let (success, out) = run(command, &cache);
    assert!(success, "ask must succeed:\n{out}");
    assert!(
        out.contains("p1") || out.contains("page 1"),
        "the answer cites its page:\n{out}"
    );
    let mut command = reader();
    command
        .arg("--ask")
        .arg("--text")
        .arg(&text)
        .args(["--question", "is the valve green"])
        .arg("--wordnet")
        .arg(wordnet());
    let (_, absent) = run(command, &cache);
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        absent.to_ascii_lowercase().contains("unknown"),
        "an absent fact abstains:\n{absent}"
    );
    assert!(
        !absent.contains("valve is green\""),
        "an absent fact must not be cited as attested:\n{absent}"
    );
}

const RESUME: &str = "\
=== page 1 ===
=== line left=54 top=100 width=64 height=22 font=2 ===
SKILLS
=== line left=54 top=130 width=80 height=15 font=3 ===
Rust
=== line left=54 top=145 width=80 height=15 font=3 ===
Go
=== line left=326 top=100 width=100 height=22 font=2 ===
EXPERIENCE
=== line left=326 top=130 width=480 height=15 font=3 ===
Built the platform.
";

/// Claim: `--region` answers with the matched region title, that region's
/// own column lines, the page, and `[Observed]`. Mutant (subject swap): the
/// other region's line must not appear in the answer.
#[test]
fn region_answers_with_its_column_and_page() {
    let (text, cache, dir) = fixture("region", RESUME);
    let mut command = reader();
    command
        .arg("--region")
        .arg("--layout")
        .arg(&text)
        .args(["--question", "what are the skills?"]);
    let (success, out) = run(command, &cache);
    assert!(success, "region must succeed:\n{out}");
    assert!(out.contains("region: SKILLS"), "{out}");
    assert!(out.contains("Rust") && out.contains("Go"), "{out}");
    assert!(out.contains("p1") && out.contains("[Observed]"), "{out}");
    let mutant_survives = out.contains("Built the platform");
    std::fs::remove_dir_all(&dir).ok();
    assert!(!mutant_survives, "the other column must not leak:\n{out}");
}

/// Claim: `--term` quotes the matched term with its region, page, and
/// `[Observed]`, and says it is not an inference. Mutant (negation): an
/// absent term yields no term view.
#[test]
fn term_quotes_the_term_and_says_it_is_not_an_inference() {
    let (text, cache, dir) = fixture("term", RESUME);
    let mut command = reader();
    command
        .arg("--term")
        .arg("--layout")
        .arg(&text)
        .args(["--question", "where is rust?"]);
    let (success, out) = run(command, &cache);
    assert!(success, "term must succeed:\n{out}");
    assert!(out.contains("term: rust"), "{out}");
    assert!(out.contains("SKILLS") && out.contains("p1"), "{out}");
    assert!(out.contains("[Observed]"), "{out}");
    assert!(out.contains("not an inference"), "{out}");
    let mut command = reader();
    command
        .arg("--term")
        .arg("--layout")
        .arg(&text)
        .args(["--question", "where is cobalt?"]);
    let (_, absent) = run(command, &cache);
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        !absent.contains("term: cobalt"),
        "an absent term must not produce a view:\n{absent}"
    );
}

/// Claim: `--patterns --out` extracts clause patterns with page, pattern,
/// subject, verb, object, and the sentence. Mutant (negation): a code-only
/// document parses no clause.
#[test]
fn patterns_are_extracted_with_page_and_clause_columns() {
    let (text, cache, dir) = fixture(
        "patterns",
        "The pump is off when the tank is full. The valve is open.\n",
    );
    let out = dir.join("patterns.tsv");
    let mut command = reader();
    command
        .arg("--patterns")
        .arg("--text")
        .arg(&text)
        .args(["--out"])
        .arg(&out);
    let (success, log) = run(command, &cache);
    assert!(success, "patterns must succeed:\n{log}");
    assert!(log.contains("parses=2"), "two clauses parse:\n{log}");
    let tsv = std::fs::read_to_string(&out).expect("patterns file");
    assert!(
        tsv.contains("# page\tpattern\tsubject\tverb\tobject\tnegative\tsentence"),
        "the header names every column:\n{tsv}"
    );
    assert!(
        tsv.contains("\tpump\tis\t"),
        "the clause is extracted:\n{tsv}"
    );
    // Mutant: code parses no clause.
    let (code, cache2, dir2) = fixture("patterns-code", "```\nlet x = 1;\n```\n");
    let out2 = dir2.join("patterns.tsv");
    let mut command = reader();
    command
        .arg("--patterns")
        .arg("--text")
        .arg(&code)
        .args(["--out"])
        .arg(&out2);
    let (_, code_log) = run(command, &cache2);
    let code_tsv = std::fs::read_to_string(&out2).unwrap_or_default();
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&dir2).ok();
    assert!(
        code_log.contains("parses=0") && !code_tsv.contains("pump"),
        "a code-only document parses no clause:\n{code_log}"
    );
}

/// Claim: `--rename --substitute OLD=NEW` rewrites in memory, reports the
/// replacement count, maps every claim atom, and refuses an absent term by
/// name with a non-zero exit. Mutant (negation): the absent term refuses.
/// Recorded correction 2026-12-08: an earlier probe passed `--ask` too, so
/// the flag was ignored — the documented invocation is `--rename --text`.
#[test]
fn rename_substitutes_in_memory_and_refuses_an_absent_term() {
    let (text, cache, dir) = fixture(
        "rename",
        "The widget is a gadget. The gadget is a device.\n",
    );
    let mut command = reader();
    command
        .arg("--rename")
        .arg("--text")
        .arg(&text)
        .args(["--substitute", "widget=thing"])
        .arg("--wordnet")
        .arg(wordnet());
    let (success, out) = run(command, &cache);
    assert!(success, "a sound rename succeeds:\n{out}");
    assert!(
        out.contains("rename widget -> thing: 1 replacements"),
        "{out}"
    );
    assert!(
        out.contains("claims 2 -> 2, diff 0"),
        "claims are mapped:\n{out}"
    );
    assert!(out.contains("sound"), "{out}");
    // Mutant: an absent term is refused by name, not silently ignored.
    let mut command = reader();
    command
        .arg("--rename")
        .arg("--text")
        .arg(&text)
        .args(["--substitute", "absent=other"])
        .arg("--wordnet")
        .arg(wordnet());
    let (absent_success, absent) = run(command, &cache);
    std::fs::remove_dir_all(&dir).ok();
    assert!(!absent_success, "an absent term must refuse:\n{absent}");
    assert!(absent.contains("does not occur in the text"), "{absent}");
}

/// Claim: `--compact` reports its phases under `RHEO_PROFILE=1` — index,
/// graph, entailments, and the render/condense path. Mutant (negation):
/// without the variable no phase line is printed.
#[test]
fn compact_profiles_its_phases_only_under_the_variable() {
    let (text, cache, dir) = fixture(
        "profile",
        "The pump is off when the tank is full. The valve is open.\n",
    );
    let mut command = reader();
    command
        .arg("--compact")
        .arg("--text")
        .arg(&text)
        .arg("--wordnet")
        .arg(wordnet())
        .env("RHEO_PROFILE", "1");
    let (success, profiled) = run(command, &cache);
    assert!(success, "compact must succeed:\n{profiled}");
    for phase in [
        "profile index:",
        "profile graph:",
        "profile entailments:",
        "profile render/condense:",
    ] {
        assert!(
            profiled.contains(phase),
            "phase `{phase}` is reported:\n{profiled}"
        );
    }
    let mut command = reader();
    command
        .arg("--compact")
        .arg("--text")
        .arg(&text)
        .arg("--wordnet")
        .arg(wordnet())
        .env_remove("RHEO_PROFILE");
    let (_, quiet) = run(command, &cache);
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        !quiet.contains("profile index:"),
        "without the variable no phase is reported:\n{quiet}"
    );
}

/// Claim: `--modality-check` extracts modal sentences from a specification
/// and checks them (counts modals, mapped, refused, violations). Mutant
/// (negation): a specification with no modal reports zero modals.
#[test]
fn modality_check_counts_modals_and_a_plain_spec_reports_none() {
    let (spec, cache, dir) = fixture(
        "modality",
        "The valve must close.\nThe pump should start.\n",
    );
    let root = dir.join("root");
    std::fs::create_dir_all(root.join("src")).expect("root");
    std::fs::write(root.join("src/lib.rs"), "pub fn close() {}\n").expect("lib");
    let verbnet =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/verbnet-3.3");
    let mut command = reader();
    command
        .arg("--modality-check")
        .arg("--spec")
        .arg(&spec)
        .arg("--root")
        .arg(&root)
        .arg("--wordnet")
        .arg(wordnet())
        .arg("--verbnet")
        .arg(verbnet);
    let (success, out) = run(command, &cache);
    assert!(success, "modality-check succeeds:\n{out}");
    assert!(out.contains("2 modals"), "two modals extracted:\n{out}");
    assert!(out.contains("0 violations"), "{out}");
    // Mutant: no modal in the specification.
    let (plain, cache2, dir2) = fixture("modality-plain", "The tank is full.\n");
    let root2 = dir2.join("root");
    std::fs::create_dir_all(root2.join("src")).expect("root");
    std::fs::write(root2.join("src/lib.rs"), "pub fn full() {}\n").expect("lib");
    let mut command = reader();
    command
        .arg("--modality-check")
        .arg("--spec")
        .arg(&plain)
        .arg("--root")
        .arg(&root2)
        .arg("--wordnet")
        .arg(wordnet())
        .arg("--verbnet")
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/verbnet-3.3"));
    let (_, plain_out) = run(command, &cache2);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&dir2).ok();
    assert!(
        plain_out.contains("0 modals"),
        "a plain specification has no modal:\n{plain_out}"
    );
}

/// Claim: `--policy-check` joins a declared virtual-workspace obligation in
/// the policy document with the manifest's `members`. Mutants: a
/// `default-members` line violates, a non-glob `members` violates, and a
/// policy without the obligation refuses by name.
#[test]
fn policy_check_joins_the_obligation_with_the_manifest() {
    let (policy, cache, dir) = fixture(
        "policy",
        "The root is a virtual workspace with members = crates/*.\n",
    );
    let ok = dir.join("ok.toml");
    std::fs::write(&ok, "[workspace]\nmembers=[\"crates/*\"]\nresolver=\"2\"\n").unwrap();
    let default_members = dir.join("bad.toml");
    std::fs::write(
        &default_members,
        "[workspace]\nmembers=[\"crates/*\"]\ndefault-members=[\"crates/a\"]\n",
    )
    .unwrap();
    let no_glob = dir.join("noglob.toml");
    std::fs::write(&no_glob, "[workspace]\nmembers=[\"crates/a\"]\n").unwrap();
    let verbnet =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/verbnet-3.3");
    let check = |manifest: &Path, policy: &Path| {
        let mut command = reader();
        command
            .arg("--policy-check")
            .arg("--policy")
            .arg(policy)
            .arg("--manifest")
            .arg(manifest)
            .arg("--root")
            .arg(&dir)
            .arg("--wordnet")
            .arg(wordnet())
            .arg("--verbnet")
            .arg(&verbnet);
        run(command, &cache)
    };
    let (ok_success, ok_out) = check(&ok, &policy);
    assert!(ok_success, "a glob-covered manifest passes:\n{ok_out}");
    assert!(ok_out.contains("covers every crate"), "{ok_out}");
    let (bad_success, bad_out) = check(&default_members, &policy);
    assert!(!bad_success, "default-members violates:\n{bad_out}");
    assert!(bad_out.contains("violation"), "{bad_out}");
    let (glob_success, glob_out) = check(&no_glob, &policy);
    assert!(
        !glob_success,
        "a non-glob members list violates:\n{glob_out}"
    );
    // Mutant: the obligation itself is missing from the policy.
    let (nopolicy, _, nodir) = fixture("policy-none", "The workspace is ordinary.\n");
    let (refused_success, refused) = check(&ok, &nopolicy);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&nodir).ok();
    assert!(
        !refused_success,
        "a policy without the obligation refuses:\n{refused}"
    );
    assert!(
        refused.contains("no obligation about a virtual workspace"),
        "{refused}"
    );
}
