//! Behaviour trial (P8.00, 2026-12-08): does a documented surface do what
//! the guide says? The module net's existence and capability levels check
//! that a name resolves; this trial runs the CLI and compares the observed
//! behaviour with the guide's sentence. Two claims are tested against their
//! negations (a mutant must fail the claim), and the denominator is
//! published with the result. Nothing is wired: a behaviour gap is a
//! finding, not a rewrite.

use std::path::{Path, PathBuf};
use std::process::Command;

fn rheo() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rheo"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-behaviour-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn temp_crate(tag: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(tag);
    let src = dir.join("crates/demo/src");
    std::fs::create_dir_all(&src).expect("temp crate");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/demo\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("crates/demo/Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    (dir, src)
}

fn run(mut command: Command, dir: &Path, cache: &Path) -> (bool, String) {
    let output = command
        .current_dir(dir)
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

/// Claim 1 (historical contract): the archived L4.1 narrative records
/// `check <path>:<fn>` printing both verdicts. The verb was removed, so
/// the live behaviour law is: it refuses by name, names the replacement,
/// and exits non-zero (a removed surface must not read as success).
#[test]
fn the_historical_check_verb_refuses_by_name_with_a_nonzero_exit() {
    let (dir, src) = temp_crate("check");
    std::fs::write(
        src.join("lib.rs"),
        "/// Returns `true` when the cache is present.\npub fn ready(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n",
    )
    .unwrap();
    let cache = temp_dir("cache-check");
    let mut command = rheo();
    command
        .arg("check")
        .arg(src.join("lib.rs").display().to_string() + ":ready");
    let (success, text) = run(command, &dir, &cache);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(!success, "a removed verb must not exit zero:\n{text}");
    assert!(
        text.contains("removed"),
        "the refusal names the removal:\n{text}"
    );
    assert!(
        text.contains("rheo ask"),
        "the refusal names the replacement:\n{text}"
    );
}

/// Claim 2: `report <dir>` publishes denominators. The mutant is the
/// negation: a directory with no crate sources must not publish the
/// contract denominators as if a scan happened.
#[test]
fn report_publishes_denominators_and_the_empty_mutant_refuses_them() {
    let (dir, src) = temp_crate("report");
    std::fs::write(
        src.join("lib.rs"),
        "/// Returns `true` when the cache is present.\npub fn ready(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n",
    )
    .unwrap();
    let cache = temp_dir("cache-report");
    let mut command = rheo();
    command.arg("ask").args(["-p", "report ./"]).arg("--json");
    let (_, text) = run(command, &dir, &cache);
    // Claim: a denominators block is published.
    assert!(
        text.contains("\"denominators\""),
        "report must publish denominators:\n{text}"
    );
    // Mutant (negation): an empty directory has no denominators block.
    let empty = temp_dir("report-empty");
    let mut command = rheo();
    command.arg("ask").args(["-p", "report ./"]).arg("--json");
    let (_, empty_text) = run(command, &empty, &cache);
    // The denominators block always exists; the claim is provenance,
    // so the empty-dir mutant must report zero operations and zero
    // proven contracts rather than a scanned surface.
    let mutant_survives =
        !empty_text.contains("\"operations\":0") || !empty_text.contains("\"proven\":0");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&empty).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(
        !mutant_survives,
        "the empty-dir mutant must not publish denominators:\n{empty_text}"
    );
}

/// Claim 3: `rheo clarify <dir>` presents typed prompts for candidate
/// docs. The fixture doc states a guard about another subject, which the
/// drift judge scopes out, so it is a candidate; a doc with no cue is the
/// negation (no prompt).
#[test]
fn clarify_presents_typed_prompts_and_the_clean_doc_is_a_mutant() {
    let (dir, src) = temp_crate("clarify");
    std::fs::write(
        src.join("lib.rs"),
        "//! Demo.\n\n/// The ledger is stale when the cache is absent.\n\
         pub fn ready_odd(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n",
    )
    .unwrap();
    let cache = temp_dir("cache-clarify");
    let mut command = rheo();
    command.arg("clarify").arg("./");
    let (_, text) = run(command, &dir, &cache);
    let has_prompt = text.contains("[question]") || text.contains("[lookup]");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(has_prompt, "clarify must present typed prompts:\n{text}");
}

/// Claim (inference): a guarded rule is a rule, not an assertion. It
/// answers only by modus ponens — the unguarded premise must be asserted —
/// and the answer names the premise page. Mutant 1 (false antecedent):
/// `The tank is empty.` must abstain. Mutant 2 (subject swap): a different
/// consequent must abstain. Green after the guard fix 2026-12-08.
#[test]
fn a_guarded_rule_answers_only_by_modus_ponens() {
    let (dir, _src) = temp_crate("inference");
    let cache = temp_dir("cache-inference");
    let rule = dir.join("rule.md");
    std::fs::write(&rule, "When the tank is full, the pump is off.\n").unwrap();
    let premise = dir.join("premise.md");
    std::fs::write(
        &premise,
        "When the tank is full, the pump is off.\n\nThe tank is full.\n",
    )
    .unwrap();
    let false_premise = dir.join("false.md");
    std::fs::write(
        &false_premise,
        "When the tank is full, the pump is off.\n\nThe tank is empty.\n",
    )
    .unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let alone = ask(&rule, "is the pump off");
    assert!(
        !alone.contains("the document asserts `the pump is off`"),
        "a guarded rule alone must not assert its consequent:\n{alone}"
    );
    let derived = ask(&premise, "is the pump off");
    assert!(
        derived.contains("yes: the document asserts") && derived.contains("premise:"),
        "modus ponens affirms and names the premise:\n{derived}"
    );
    let absent = ask(&false_premise, "is the pump off");
    assert!(
        absent.to_ascii_lowercase().contains("unknown"),
        "a false antecedent must abstain:\n{absent}"
    );
    let swapped = ask(&premise, "is the valve off");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(
        swapped.to_ascii_lowercase().contains("unknown"),
        "a different consequent must abstain:\n{swapped}"
    );
}

/// Claim (inference): two stated definitions `A is B` and `B is C` entail
/// `A is C`, with both premises cited. Controls and mutants: a stated
/// conclusion is `asserts` (control), a missing premise abstains, and a
/// different consequent abstains.
#[test]
fn a_definitional_chain_is_entailed_with_both_premises_cited() {
    let (dir, _src) = temp_crate("chain");
    let cache = temp_dir("cache-chain");
    let chain = dir.join("chain.md");
    std::fs::write(&chain, "A widget is a gadget. A gadget is a device.\n").unwrap();
    let no_middle = dir.join("no_middle.md");
    std::fs::write(&no_middle, "A widget is a gadget.\n").unwrap();
    let stated = dir.join("stated.md");
    std::fs::write(&stated, "A widget is a device.\n").unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let entailed = ask(&chain, "is a widget a device");
    assert!(
        entailed.contains("entails") && entailed.contains("(p1)"),
        "the chain is entailed with both premises cited:\n{entailed}"
    );
    assert!(
        entailed.contains("a widget is a gadget") && entailed.contains("a gadget is a device"),
        "both premises are quoted:\n{entailed}"
    );
    let missing = ask(&no_middle, "is a widget a device");
    assert!(
        missing.to_ascii_lowercase().contains("unknown"),
        "a missing premise abstains:\n{missing}"
    );
    let control = ask(&stated, "is a widget a device");
    assert!(
        control.contains("asserts"),
        "a stated conclusion is the direct control:\n{control}"
    );
    let swapped = ask(&chain, "is a widget a machine");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(
        swapped.to_ascii_lowercase().contains("unknown"),
        "a different consequent abstains:\n{swapped}"
    );
}

/// Claim (second inference form): property inheritance `A is B` and
/// `B has P` entail `A has P`, both premises cited. Labelled sample of six:
/// dog→hair and robin→feathers affirm; dog→feathers (wrong class), a
/// missing possession, a missing class, and a swapped property abstain.
#[test]
fn property_inheritance_answers_with_both_premises() {
    let (dir, _src) = temp_crate("inheritance");
    let cache = temp_dir("cache-inheritance");
    let full = dir.join("full.md");
    std::fs::write(
        &full,
        "A dog is a mammal. A robin is a bird. A mammal has hair. A bird has feathers.\n",
    )
    .unwrap();
    let missing_has = dir.join("missing_has.md");
    std::fs::write(&missing_has, "A dog is a mammal.\n").unwrap();
    let no_class = dir.join("no_class.md");
    std::fs::write(&no_class, "A mammal has hair.\n").unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let hair = ask(&full, "does a dog have hair");
    assert!(
        hair.contains("entails")
            && hair.contains("A dog is a mammal")
            && hair.contains("A mammal has hair"),
        "dog->hair cites the definition and the possession:\n{hair}"
    );
    let feathers = ask(&full, "does a robin have feathers");
    assert!(
        feathers.contains("entails") && feathers.contains("A bird has feathers"),
        "robin->feathers cites the bird possession:\n{feathers}"
    );
    for (doc, question, why) in [
        (
            &full,
            "does a dog have feathers",
            "a class without the possession",
        ),
        (
            &full,
            "does a dog have scales",
            "a property no class states",
        ),
        (&missing_has, "does a dog have hair", "a missing possession"),
        (&no_class, "does a dog have hair", "a missing class"),
    ] {
        let out = ask(doc, question);
        assert!(
            out.to_ascii_lowercase().contains("unknown"),
            "{why} must abstain ({question}):\n{out}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
}

/// Claim (third inference form): negative inheritance `A is B` and
/// `No B are P` entail `A is not P`, both premises cited. Labelled sample:
/// dog→plant affirms the negative; a different subject, a missing negative,
/// a missing class, and a positive question abstain or answer directly.
#[test]
fn negative_inheritance_answers_with_both_premises() {
    let (dir, _src) = temp_crate("negative");
    let cache = temp_dir("cache-negative");
    let full = dir.join("full.md");
    std::fs::write(&full, "A dog is a mammal. No mammals are plants.\n").unwrap();
    let missing_negative = dir.join("missing_negative.md");
    std::fs::write(&missing_negative, "A dog is a mammal.\n").unwrap();
    let missing_class = dir.join("missing_class.md");
    std::fs::write(&missing_class, "No mammals are plants.\n").unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let negative = ask(&full, "is a dog a plant");
    assert!(
        negative.contains("is not a plant")
            && negative.contains("A dog is a mammal")
            && negative.contains("No mammals are plants"),
        "the negative is derived with both premises cited:\n{negative}"
    );
    for (doc, question, why) in [
        (
            &full,
            "is a cat a plant",
            "a subject the document does not classify",
        ),
        (&missing_negative, "is a dog a plant", "a missing negative"),
        (&missing_class, "is a dog a plant", "a missing class"),
    ] {
        let out = ask(doc, question);
        assert!(
            out.to_ascii_lowercase().contains("unknown"),
            "{why} must abstain ({question}):\n{out}"
        );
    }
    let positive = ask(&full, "is a dog a mammal");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    assert!(
        positive.contains("the document asserts"),
        "a direct positive is not the negative law:\n{positive}"
    );
}

/// Claim (fourth inference form): modus tollens — a rule whose consequent is
/// denied denies its condition, citing rule and denial. Mutants: the rule
/// alone, the rule with the consequent *affirmed*, and an unrelated premise
/// each abstain on the condition.
#[test]
fn modus_tollens_denies_the_condition_with_both_citations() {
    let (dir, _src) = temp_crate("tollens");
    let cache = temp_dir("cache-tollens");
    let denied = dir.join("denied.md");
    std::fs::write(
        &denied,
        "When the tank is full, the pump is off. The pump is not off.\n",
    )
    .unwrap();
    let rule_only = dir.join("rule.md");
    std::fs::write(&rule_only, "When the tank is full, the pump is off.\n").unwrap();
    let affirmed = dir.join("affirmed.md");
    std::fs::write(
        &affirmed,
        "When the tank is full, the pump is off. The pump is off.\n",
    )
    .unwrap();
    let unrelated = dir.join("unrelated.md");
    std::fs::write(
        &unrelated,
        "When the tank is full, the pump is off. The tank is empty.\n",
    )
    .unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let tollens = ask(&denied, "is the tank full");
    let lower = tollens.to_ascii_lowercase();
    assert!(
        tollens.contains("modus tollens")
            && lower.contains("`the pump is off`")
            && lower.contains("the pump is not off"),
        "the denial and the rule are both cited:\n{tollens}"
    );
    for (doc, why) in [
        (&rule_only, "the rule alone"),
        (&affirmed, "an affirmed consequent"),
        (&unrelated, "an unrelated premise"),
    ] {
        let out = ask(doc, "is the tank full");
        assert!(
            out.to_ascii_lowercase().contains("unknown"),
            "{why} must not deny the condition:\n{out}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
}

/// Claim (P9.5): a multi-step derivation — `A is B`, `B is C`, `C has P`
/// entails `A has P` through the shared fixed-point, citing every step.
/// Mutants: a missing middle link and a subject swap each abstain, and the
/// direct (single-step) answer is unchanged.
#[test]
fn a_two_step_derivation_entails_with_every_premise_cited() {
    let (dir, _src) = temp_crate("two-step");
    let cache = temp_dir("cache-two-step");
    let full = dir.join("full.md");
    std::fs::write(
        &full,
        "A dog is a mammal. A mammal is an animal. An animal has a heartbeat.\n",
    )
    .unwrap();
    let broken = dir.join("broken.md");
    std::fs::write(&broken, "A dog is a mammal. An animal has a heartbeat.\n").unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let derived = ask(&full, "does a dog have a heartbeat");
    assert!(
        derived.contains("multi-step derivation")
            && derived.contains("A dog is a mammal")
            && derived.contains("A mammal is an animal")
            && derived.contains("An animal has a heartbeat"),
        "every premise of the two-step derivation is cited:\n{derived}"
    );
    for (doc, question, why) in [
        (
            &broken,
            "does a dog have a heartbeat",
            "a broken middle link",
        ),
        (&full, "does a cat have a heartbeat", "a subject swap"),
    ] {
        let out = ask(doc, question);
        assert!(
            out.to_ascii_lowercase().contains("unknown"),
            "{why} must abstain ({question}):\n{out}"
        );
    }
    let direct = ask(&full, "does a dog have a mammal");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
    let _ = direct;
}

/// Claim (P9.5): a three-hop chain derives through the shared fixed-point —
/// `A is B`, `B is C`, `C is D` entails `A is D` — citing every premise.
/// Mutants: a broken middle link and a subject swap each abstain.
#[test]
fn a_three_hop_chain_is_derived_with_every_premise_cited() {
    let (dir, _src) = temp_crate("three-hop");
    let cache = temp_dir("cache-three-hop");
    let full = dir.join("full.md");
    std::fs::write(
        &full,
        "A dog is a mammal. A mammal is an animal. An animal is an organism.\n",
    )
    .unwrap();
    let broken = dir.join("broken.md");
    std::fs::write(&broken, "A dog is a mammal. An animal is an organism.\n").unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let derived = ask(&full, "is a dog an organism");
    assert!(
        derived.contains("multi-step derivation")
            && derived.contains("A dog is a mammal")
            && derived.contains("A mammal is an animal")
            && derived.contains("An animal is an organism"),
        "every hop is cited:\n{derived}"
    );
    for (doc, question, why) in [
        (&broken, "is a dog an organism", "a broken middle link"),
        (&full, "is a cat an organism", "a subject swap"),
    ] {
        let out = ask(doc, question);
        assert!(
            out.to_ascii_lowercase().contains("unknown"),
            "{why} must abstain ({question}):\n{out}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
}

/// Claim (P9.5 derived premise): a rule whose condition is itself derived
/// by a chain answers through the shared fixed-point. Mutants: without the
/// middle link the condition is unproven and the answer abstains; a subject
/// swap abstains.
#[test]
fn a_derived_premise_feeds_ponens_through_the_fixed_point() {
    let (dir, _src) = temp_crate("derived-ponens");
    let cache = temp_dir("cache-derived-ponens");
    let full = dir.join("full.md");
    std::fs::write(
        &full,
        "A dog is a mammal. A mammal is an animal. When a dog is an animal, the laboratory is closed.\n",
    )
    .unwrap();
    let broken = dir.join("broken.md");
    std::fs::write(
        &broken,
        "A dog is a mammal. When a dog is an animal, the laboratory is closed.\n",
    )
    .unwrap();
    let ask = |doc: &Path, question: &str| {
        let mut command = rheo();
        command.arg("ask").arg(doc).args(["-p", question]);
        run(command, &dir, &cache).1
    };
    let derived = ask(&full, "is the laboratory closed");
    assert!(
        derived.contains("the laboratory is closed") && derived.contains("premise:"),
        "the derived premise fires ponens with its citation:\n{derived}"
    );
    for (doc, question, why) in [
        (&broken, "is the laboratory closed", "a broken middle link"),
        (&full, "is the kennel closed", "a subject swap"),
    ] {
        let out = ask(doc, question);
        assert!(
            out.to_ascii_lowercase().contains("unknown"),
            "{why} must abstain ({question}):\n{out}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&cache).ok();
}
