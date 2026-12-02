//! Stage 5c: deterministic spec → code synthesis, gated by compilation, a
//! generated test, and the code-spec projection of the generated body.

use rheo_reason::code_eval::Value;
use rheo_reason::spec::{compare, project_code, project_code_source, project_prose, render_prose};
use rheo_rust::{synth, synth_with};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn the_generated_code_round_trips_to_the_prose_body() {
    let path = manifest().join("../rheo-reason/tests/gold/contract-body-holdout.tsv");
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing {}", path.display());
        }
        eprintln!("skip: {}", path.display());
        return;
    };
    let mut exact = 0usize;
    let mut wrong = 0usize;
    let mut refused = 0usize;
    let mut render_wrong = 0usize;
    let mut rows = 0usize;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 5 || fields[1] != "prose" {
            continue;
        }
        rows += 1;
        let (id, contract, body, gold) = (fields[0], fields[2], fields[3], fields[4]);
        let contract_spec = project_prose("contract", contract).expect("contract");
        let generated = synth(&contract_spec).expect("synth");
        let code = project_code_source("generated", &generated.source).expect("code spec");
        let prose = project_prose("body", body).expect("body");
        let rendered = rheo_reason::spec::render_prose(&prose).expect("render");
        let back = project_prose("rendered", &rendered).expect("reparse");
        if compare(&prose, &back) != rheo_reason::spec::Verdict::Satisfies {
            render_wrong += 1;
            println!("{id}\twrong-render\t{rendered}");
        }
        let verdict = compare(&code, &prose);
        let observed = match &verdict {
            rheo_reason::spec::Verdict::Satisfies => "satisfies",
            rheo_reason::spec::Verdict::Violates(_) => "violates",
            rheo_reason::spec::Verdict::Refuses(_) => "unknown",
        };
        let outcome = if observed == "unknown" {
            refused += 1;
            "refused"
        } else if observed == gold {
            exact += 1;
            "exact"
        } else {
            wrong += 1;
            "wrong"
        };
        println!(
            "{id}\tgold={gold}\tobserved={observed}\t{outcome}\tfn={}",
            generated.name
        );
        if let rheo_reason::spec::Verdict::Violates(reason) = &verdict {
            println!("  reason: {reason}");
        }
    }
    println!("spec-5d: pairs={rows} exact={exact} wrong={wrong} refused={refused}");
    assert!(rows >= 8);
    assert_eq!(wrong, 0, "the round-trip contradicted the corpus");
    assert_eq!(refused, 0, "the round-trip refused a declared pair");
    assert_eq!(exact, rows);
    assert_eq!(render_wrong, 0, "a prose render did not round-trip");
}

#[test]
fn the_eight_pairs_compare_on_their_synthesized_code() {
    let path = manifest().join("../rheo-reason/tests/gold/contract-body-holdout.tsv");
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing {}", path.display());
        }
        eprintln!("skip: {}", path.display());
        return;
    };
    let mut exact = 0usize;
    let mut wrong = 0usize;
    let mut rows = 0usize;
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 5 || fields[1] != "prose" {
            continue;
        }
        rows += 1;
        let (id, contract, body, gold) = (fields[0], fields[2], fields[3], fields[4]);
        let left = synth(&project_prose("contract", contract).expect("contract")).expect("synth");
        let right = synth(&project_prose("body", body).expect("body")).expect("synth");
        let observed = if left.source == right.source {
            "satisfies"
        } else {
            "violates"
        };
        if observed == gold {
            exact += 1;
        } else {
            wrong += 1;
            println!("note: {id} gold={gold} observed={observed}");
        }
        println!("{id}\tgold={gold}\tobserved={observed}\tfn={}", left.name);
    }
    println!("spec-synth-pairs: pairs={rows} exact={exact} wrong={wrong}");
    assert!(rows >= 8);
    assert_eq!(wrong, 0, "a synthesized pair contradicted the corpus");
}

#[test]
fn the_mechanism_contracts_synthesize_compile_and_test() {
    let path = manifest().join("../rheo-reason/tests/gold/contract-body-holdout.tsv");
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing {}", path.display());
        }
        eprintln!("skip: {}", path.display());
        return;
    };
    let mut contracts: Vec<&str> = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() >= 5 && fields[1] == "prose" && !contracts.contains(&fields[2]) {
            contracts.push(fields[2]);
        }
    }
    if Command::new("rustc").arg("--version").output().is_err() {
        eprintln!("skip: rustc not available");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-synth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut compiled = 0usize;
    let mut tested = 0usize;
    let mut projected = 0usize;
    let mut failures = Vec::new();
    for (index, contract) in contracts.iter().enumerate() {
        let spec = project_prose("contract", contract).expect("contract projects");
        let generated = match synth(&spec) {
            Ok(generated) => generated,
            Err(reason) => {
                failures.push(format!("{contract:?}: synth refused: {reason}"));
                continue;
            }
        };
        let source = dir.join(format!("m{index}.rs"));
        let binary = dir.join(format!("m{index}"));
        std::fs::write(&source, &generated.source).expect("write source");
        let compile = Command::new("rustc")
            .args(["--edition", "2024", "--test", "-o"])
            .arg(&binary)
            .arg(&source)
            .output()
            .expect("rustc");
        if !compile.status.success() {
            failures.push(format!(
                "{contract:?}: compile failed: {}",
                String::from_utf8_lossy(&compile.stderr)
            ));
            continue;
        }
        compiled += 1;
        let run = Command::new(&binary).output().expect("run generated test");
        if !run.status.success() {
            failures.push(format!(
                "{contract:?}: generated test failed: {}",
                String::from_utf8_lossy(&run.stdout)
            ));
            continue;
        }
        tested += 1;
        if !generated.params.is_empty() {
            let args: Vec<(&str, Value)> = generated
                .params
                .iter()
                .map(String::as_str)
                .zip(generated.sample.iter().map(|value| Value::Int(*value)))
                .collect();
            let code = project_code(
                "generated",
                &generated.body,
                &args,
                &BTreeMap::new(),
                &BTreeMap::new(),
            )
            .expect("code projects");
            let expected = format!("result = {}", generated.expected);
            if code.claim == expected {
                projected += 1;
            } else {
                failures.push(format!(
                    "{contract:?}: code claim {:?} != {expected:?}",
                    code.claim
                ));
            }
        } else {
            projected += 1;
        }
        println!(
            "synth\t{contract:?}\tfn={}\tcompiled\ttested\tclaim_checked",
            generated.name
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!(
        "spec-synth: contracts={} compiled={compiled} tested={tested} claim_checked={projected}",
        contracts.len()
    );
    for failure in &failures {
        println!("note: {failure}");
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(tested, contracts.len());
}

#[test]
fn a_quoted_expression_is_data_not_prose() {
    // Punctuation inside backticks survives; the rest of the sentence is
    // normalized as prose. Without this, `prompt.to_lowercase()` became
    // `prompt to_lowercase ` and no expression could round-trip.
    let spec = project_prose(
        "p",
        "`f` binds `lower` to `clause.trim().to_ascii_lowercase()` and returns `lower`.",
    )
    .expect("quoted expression");
    assert_eq!(
        spec.effects[0].relation,
        "clause.trim().to_ascii_lowercase()"
    );
    assert_eq!(spec.effects[1].relation, "lower");
    // Prose punctuation outside the quotes is still sentence punctuation.
    let quoted = project_prose("p", "returns `1` when `x > 10`; otherwise `0`.")
        .expect("conditional with quoted values");
    // A chain is one arm per condition, then the otherwise; the condition
    // survives whole rather than splitting into a threshold guard.
    assert!(
        quoted.effects.iter().any(|effect| effect.kind == "arm"
            && effect.subject == "x > 10"
            && effect.object == "1"),
        "{quoted:?}"
    );
    assert!(
        quoted
            .effects
            .iter()
            .any(|effect| effect.kind == "otherwise" && effect.object == "0"),
        "{quoted:?}"
    );
}

#[test]
fn a_total_literal_dispatch_synthesizes_the_match() {
    use rheo_reason::code_eval::{Value, evaluate};
    let prose =
        "`k` returns `0` when `x` is `\"a\"`; returns `1` when `x` is `\"b\"`; otherwise `9`.";
    let spec = project_prose("p", prose).expect("dispatch");
    let full = synth_with(&spec, Some("fn k(x: &str) -> u8")).expect("full chain");
    assert_eq!(
        full.body,
        "match x {\n    \"a\" => 0,\n    \"b\" => 1,\n    _ => 9,\n}"
    );
    // The prose renders back to the observed sentence.
    assert_eq!(
        render_prose(&spec).expect("render"),
        "`k` returns `0` when `x` is `\"a\"`; returns `1` when `x` is `\"b\"`; otherwise `9`."
    );
    // A dropped arm must disagree on the key it dropped: the grid is not
    // vacuous.
    let mut mutant = spec.clone();
    mutant
        .effects
        .retain(|effect| !(effect.kind == "case" && effect.subject == "\"a\""));
    let broken = synth_with(&mutant, Some("fn k(x: &str) -> u8")).expect("mutant");
    let consts = BTreeMap::new();
    let value = |body: &str, key: &str| {
        evaluate(body, &[("x", Value::Str(key.to_string()))], &consts)
            .expect("eval")
            .value
            .display()
    };
    assert_ne!(value(&full.body, "a"), value(&broken.body, "a"));
    assert_eq!(value(&full.body, "b"), value(&broken.body, "b"));
    assert_eq!(value(&full.body, "z"), value(&broken.body, "z"));
}

#[test]
fn a_quoted_literal_keeps_its_case() {
    let prose = "`tag` returns `\"Markup\"` when `x` is `\"HTML5\"`; otherwise `\"Other\"`.";
    let spec = project_prose("p", prose).expect("dispatch");
    let keys: Vec<&str> = spec
        .effects
        .iter()
        .filter(|effect| effect.kind == "case")
        .map(|effect| effect.subject.as_str())
        .collect();
    assert_eq!(keys, vec!["\"HTML5\""]);
    let values: Vec<&str> = spec
        .effects
        .iter()
        .filter(|effect| effect.kind == "case" || effect.kind == "default")
        .map(|effect| effect.object.as_str())
        .collect();
    assert_eq!(values, vec!["\"Markup\"", "\"Other\""]);
    let made = synth_with(&spec, Some("fn tag(x: &str) -> &'static str")).expect("synth");
    assert!(made.body.contains("\"HTML5\""), "{}", made.body);
    assert!(made.body.contains("\"Markup\""), "{}", made.body);
}

#[test]
fn a_pattern_arm_synthesizes_and_a_non_pattern_refuses() {
    let spec = project_prose("p", "`k` returns `0` when `x` is `Self::A`; otherwise `9`.")
        .expect("a unit variant is a pattern arm");
    let made = synth_with(&spec, Some("fn k(x: &Self) -> i64")).expect("synth");
    assert!(made.body.contains("Self::A => 0"), "{}", made.body);
    // A key that is not a pattern and not a literal refuses by name.
    let error = project_prose(
        "p",
        "`k` returns `0` when `x` is `other(x)`; otherwise `9`.",
    )
    .expect_err("must refuse");
    assert!(error.contains("ground-literal keys and values"), "{error}");
    // The single value return is not a dispatch and still parses.
    let spec = project_prose("p", "`sign` returns `-1` when `x < 0`; otherwise `1`.")
        .expect("single conditional");
    assert!(
        spec.effects.iter().any(|effect| effect.kind == "guard"),
        "{spec:?}"
    );
}

#[test]
fn a_closed_string_predicate_lowers_and_a_negated_guard_is_caught() {
    use rheo_reason::code_eval::{Value, evaluate};
    use rheo_rust::code_prose::explain_function;
    let source = "fn copula(subject: &str) -> &'static str { if subject.ends_with('s') && !subject.ends_with(\"ss\") { return \"are\"; } \"is\" }";
    let explanation = explain_function(source).expect("explain");
    // A guard with a tail is a statement: the sentence says so, and the
    // writer keeps the form instead of printing an if/else value.
    assert_eq!(
        explanation,
        "`copula` when `subject.ends_with('s') && !subject.ends_with(\"ss\")`, then `return \"are\"`; returns `\"is\"`."
    );
    let spec = project_prose("p", &explanation).expect("project");
    let made = synth_with(&spec, Some("fn copula(subject: &str) -> &'static str")).expect("synth");
    // The guard form is written as a statement with a tail: an early return,
    // then the tail. The printed layout is the writer's; the write path patches
    // the source, so a round trip keeps the source's bytes.
    assert!(
        made.body.contains("return \"are\";") && !made.body.contains("else"),
        "{}",
        made.body
    );
    // A mutant that drops the negation must disagree on `ss` and agree elsewhere.
    let mut mutant = spec.clone();
    // The condition lives in the effect that carries it, whatever the form:
    // drop the negation where it appears, not where a kind says it should.
    let mut mutated = false;
    for effect in &mut mutant.effects {
        if effect.subject.contains("!subject.ends_with") {
            effect.subject = "subject.ends_with('s')".to_string();
            mutated = true;
        } else if effect.object.contains("!subject.ends_with") {
            effect.object = "subject.ends_with('s')".to_string();
            mutated = true;
        }
    }
    assert!(mutated, "the negation was not found in the spec");
    let broken =
        synth_with(&mutant, Some("fn copula(subject: &str) -> &'static str")).expect("mutant");
    let consts = BTreeMap::new();
    let value = |body: &str, text: &str| {
        evaluate(body, &[("subject", Value::Str(text.to_string()))], &consts)
            .expect("eval")
            .value
            .display()
    };
    assert_eq!(value(&made.body, "tests"), value(&broken.body, "tests"));
    assert_ne!(value(&made.body, "ss"), value(&broken.body, "ss"));
    // A closure is outside the closed predicate and refuses.
    let closure = "`k` returns `\"a\"` when `subject.ends_with(|c| c == 's')`; otherwise `\"b\"`.";
    assert!(project_prose("p", closure).is_err());
}

#[test]
fn a_commutative_term_synthesizes_a_different_but_equal_body() {
    use rheo_reason::code_eval::{Value, evaluate};
    let spec = project_prose("p", "`k` returns `b * a`.").expect("compute");
    let made = synth_with(&spec, Some("fn k(a: i64, b: i64) -> i64")).expect("synth");
    assert_eq!(made.body, "a * b", "canonical spelling");
    let consts = BTreeMap::new();
    for value in [-3i64, 0, 1, 7] {
        let args = [("a", Value::Int(value)), ("b", Value::Int(-value))];
        let original = evaluate("b * a", &args, &consts).expect("original").value;
        let synthesized = evaluate(&made.body, &args, &consts)
            .expect("synthesized")
            .value;
        assert_eq!(original, synthesized, "a = {value}");
    }
}

#[test]
fn a_compute_keeps_every_declared_integer_width() {
    let spec = project_prose("p", "`add` returns `a + b`.").expect("compute");
    for ty in [
        "i8", "i16", "i32", "i64", "isize", "u8", "u16", "u32", "u64", "usize",
    ] {
        let signature = format!("pub fn add(a: {ty}, b: {ty}) -> {ty}");
        let made = synth_with(&spec, Some(&signature)).unwrap_or_else(|reason| {
            panic!("{ty}: {reason}");
        });
        assert_eq!(made.body, "a + b", "{ty}");
    }
    // A float is not the integer compute law.
    assert!(synth_with(&spec, Some("fn add(a: f32, b: f32) -> f32")).is_err());
}

#[test]
fn a_predicate_filter_binds_its_element() {
    let spec = project_prose(
        "body",
        "keeps the `values` when `value % 2 == 0` and returns the sum of them.",
    )
    .expect("spec");
    let made = synth_with(&spec, Some("pub fn even_total(values: &[i64]) -> i64")).expect("synth");
    assert!(
        made.body.contains(".filter(|&value| value % 2 == 0)"),
        "{}",
        made.body
    );
    let negative = project_prose(
        "body",
        "keeps the `values` when `*value < 0` and returns the sum of them.",
    )
    .expect("spec");
    let made = synth_with(
        &negative,
        Some("pub fn negative_total(values: &[i64]) -> i64"),
    )
    .expect("synth");
    assert!(
        made.body.contains(".filter(|&value| value < 0)"),
        "{}",
        made.body
    );
}

#[test]
fn a_filter_join_emits_the_predicate_and_the_join() {
    let spec = project_prose(
        "body",
        "`join_positives` keeps each `x` in `xs` when `x.len() > 0`, then joins the results with `comma`.",
    )
    .expect("spec");
    let made =
        synth_with(&spec, Some("pub fn join_positives(xs: &[&str]) -> String")).expect("synth");
    assert!(
        made.body.contains(".filter(|x| x.len() > 0).cloned()"),
        "{}",
        made.body
    );
    assert!(made.body.contains(".join(\", \")"), "{}", made.body);
}

#[test]
fn a_join_emits_the_collection_join() {
    let spec =
        project_prose("body", "`join` returns the `parts` joined by `comma`.").expect("spec");
    let made = synth_with(&spec, Some("pub fn join(parts: &[&str]) -> String")).expect("synth");
    assert!(made.body.contains("parts.join(\", \")"), "{}", made.body);
}

#[test]
fn an_integer_reduction_takes_the_declared_type() {
    // `-> i32` is the declaration, not a refusal against an assumed `i64`:
    // the iterator's `sum()` infers the annotated type.
    let spec = project_prose("body", "returns the sum of `values`.").expect("spec");
    let made = synth_with(&spec, Some("pub fn total(values: &[i32]) -> i32")).expect("synth");
    assert!(made.body.contains(".sum()"), "{}", made.body);
    // A non-integer return is still a named refusal.
    assert!(synth_with(&spec, Some("pub fn total(values: &[i32]) -> String")).is_err());
}

#[test]
fn a_cloned_filter_states_its_own_form() {
    // The sentence states the clone; the writer does not derive it from the
    // element type.
    let spec = project_prose(
        "body",
        "keeps each cloned `note` in `notes` when `note.pinned`.",
    )
    .expect("cloned filter");
    let made =
        synth_with(&spec, Some("pub fn pinned(notes: &[Note]) -> Vec<Note>")).expect("synth");
    assert_eq!(
        made.body,
        "notes.iter().filter(|note| note.pinned).cloned().collect()"
    );
    // An owned return with no copy form refuses by name instead of collecting
    // `&Note` into `Vec<Note>`.
    let bare = project_prose("body", "keeps each `note` in `notes` when `note.pinned`.")
        .expect("bare filter");
    let err = synth_with(&bare, Some("pub fn pinned(notes: &[Note]) -> Vec<Note>")).unwrap_err();
    assert!(err.contains("state `cloned`"), "{err}");
}

#[test]
fn a_cloned_request_states_the_copy_form() {
    // The unfenced request names the cue in the binder; the translator must
    // not turn it into a two-word binding.
    let (made, _, explanation) = rheo_rust::request_loop(
        "add a function named pinned(notes: &[Note]) -> Vec<Note> that keeps each cloned note in notes when note.pinned",
    )
    .expect("request");
    assert_eq!(
        made.body,
        "notes.iter().filter(|note| note.pinned).cloned().collect()"
    );
    assert!(explanation.contains("cloned"), "{explanation}");
}

#[test]
fn a_stated_average_is_a_total_reduction() {
    let spec = project_prose(
        "body",
        "returns the average of `values`, or `0` when there are none.",
    )
    .expect("average");
    let made = synth_with(&spec, Some("pub fn avg(values: &[i64]) -> f64")).expect("synth");
    assert!(
        made.body
            .contains("if values.iter().copied().count() == 0 { 0 as f64 }"),
        "{}",
        made.body
    );
    assert!(
        made.body
            .contains("/ values.iter().copied().count() as f64"),
        "{}",
        made.body
    );
    let five = project_prose(
        "body",
        "returns the average of `values`, or `5` when there are none.",
    )
    .expect("average five");
    let made = synth_with(&five, Some("pub fn avg(values: &[i64]) -> f64")).expect("synth");
    assert!(made.body.contains("{ 5 as f64 }"), "{}", made.body);
}

#[test]
fn a_referenced_map_pattern_survives_the_projection() {
    // The sentence quotes the source's closure pattern (`&premise`); the spec's
    // name canonicalizes it, so the writer reads the pattern back from the
    // quoted span. Writing `|premise|` would state a different binding.
    let spec = project_prose(
        "body",
        "maps each `&premise` in `premises` to `premise.key()`.",
    )
    .expect("map");
    let made = synth_with(
        &spec,
        Some("pub fn keys(premises: &[Premise]) -> Vec<String>"),
    )
    .expect("synth");
    assert!(made.body.contains("|&premise|"), "{}", made.body);
    let plain = project_prose(
        "body",
        "maps each `premise` in `premises` to `premise.key()`.",
    )
    .expect("map plain");
    let made = synth_with(
        &plain,
        Some("pub fn keys(premises: &[Premise]) -> Vec<String>"),
    )
    .expect("synth plain");
    assert!(made.body.contains("|premise|"), "{}", made.body);
}

#[test]
fn a_copied_filter_writes_its_pattern_binder_once() {
    // The sentence quotes the source's closure pattern (`&value`) and the
    // chain's copy form (`copied`). The writer must not add a second `&`.
    let spec = project_prose(
        "body",
        "keeps each copied `&value` in `values` when `value % 2 == 0`.",
    )
    .expect("copied filter");
    let made = synth_with(&spec, Some("pub fn evens(values: &[i64]) -> Vec<i64>")).expect("synth");
    assert!(
        made.body.contains(".filter(|&value| value % 2 == 0)"),
        "{}",
        made.body
    );
    assert!(!made.body.contains("&&"), "{}", made.body);
    assert!(made.body.contains(".copied()"), "{}", made.body);
}

#[test]
fn a_value_ending_in_a_string_literal_keeps_its_quotes() {
    // A prose quote wraps a value; a code value's own closing quote pairs with
    // its opening one and is never trimmed (`param == "&mut self"`).
    let spec = project_prose(
        "body",
        "`f` binds `param` to `param.trim()` and returns `param == \"self\" || param == \"&mut self\"`.",
    )
    .expect("quote-ending value");
    let made = synth_with(&spec, Some("fn f(param: &str) -> bool")).expect("synth");
    assert!(
        made.body.contains("param == \"&mut self\""),
        "{}",
        made.body
    );
}

#[test]
fn a_code_comparison_is_not_a_dispatch_key() {
    // `x % 2 == 0` is a condition, not `x is 0`: the sentence is an if chain.
    let spec = project_prose(
        "body",
        "`pick` returns `\"dev\"` when `value % 2 == 0`; otherwise `\"heldout\"`.",
    )
    .expect("if chain");
    assert!(
        spec.effects.iter().any(|effect| effect.kind == "if_value"),
        "{:?}",
        spec.effects
            .iter()
            .map(|effect| &effect.kind)
            .collect::<Vec<_>>()
    );
    assert!(!spec.effects.iter().any(|effect| effect.kind == "case"));
    let made = synth_with(&spec, Some("pub fn pick(value: usize) -> &'static str")).expect("synth");
    assert!(made.body.contains("if value % 2 == 0"), "{}", made.body);
}

#[test]
fn a_method_dispatch_matches_its_own_scrutinee() {
    // The scrutinee is `self.outcome()`, not the (absent) first parameter.
    let spec = project_prose(
        "body",
        "`reason_code` returns `\"answered\"` when `self.outcome()` is `\"answered\"`; returns `\"no_attested_answer\"` when `self.outcome()` is `\"unknown\"`; otherwise `\"unsupported_request\"`.",
    )
    .expect("dispatch");
    let made = synth_with(&spec, Some("fn reason_code(&self) -> &'static str")).expect("synth");
    assert!(made.body.contains("match self.outcome()"), "{}", made.body);
    assert!(
        made.body.contains("\"unknown\" => \"no_attested_answer\""),
        "{}",
        made.body
    );
}

#[test]
fn an_ownerless_dispatch_renders_without_empty_backticks() {
    let spec = project_prose("body", "returns `0` when `kind` is `\"a\"`; otherwise `5`.")
        .expect("dispatch");
    let text = rheo_reason::adapter::render_prose(&spec).expect("render");
    assert!(text.starts_with("returns "), "{text}");
    assert!(!text.contains("``"), "{text}");
}

#[test]
fn a_declared_parameter_keeps_its_operand_order() {
    // `limit - used` is not `used - limit`: a prose slot that names a declared
    // parameter is that parameter, and only a generic slot binds positionally.
    let spec = project_prose("body", "`remaining` returns `limit - used`.").expect("compute");
    let made = synth_with(
        &spec,
        Some("pub fn remaining(used: u32, limit: u32) -> u32"),
    )
    .expect("synth");
    assert!(made.body.contains("limit - used"), "{}", made.body);
    // The derived test uses a literal an unsigned type accepts, and no sample
    // underflows (a debug build would panic).
    assert!(!made.source.contains("-7"), "{}", made.source);
    assert!(
        made.source.contains("remaining(3, 6), 3"),
        "{}",
        made.source
    );
}
