//! The projector and its emitter, tested where both are in scope.
//!
//! These tests compose a sentence through `synth`/`synth_with`, so they live
//! in the adapter crate: one engine build links both sides, and the engine
//! keeps no adapter dependency even in its tests.


    use rheo_reason::code_eval::Value;
    use rheo_reason::spec::*;
    use rheo_rust::*;
    use std::collections::BTreeMap;
    // A test of the projector may compose through the emitter: the split is
    // about the projection path, not about what a test is allowed to ask.
    use rheo_rust::{
        BODY_REQUIRED, body_shaped, lsp_request, request_loop, synth, synth_with, update_request,
    };

    fn prose(contract: &str, body: &str) -> Verdict {
        let left = project_prose("contract", contract).expect("contract");
        let right = project_prose("body", body).expect("body");
        compare(&left, &right)
    }

    fn consts() -> BTreeMap<String, Value> {
        let mut consts = BTreeMap::new();
        consts.insert("PAGE_MARKER".to_string(), Value::Char('\u{c}'));
        consts
    }

    #[test]
    fn a_descriptive_predicate_is_a_claim_not_a_program() {
        let spec = project_prose("x", "the emphasis is on the concrete types").expect("predicate");
        assert_eq!(
            spec.effects.first().map(|effect| effect.kind),
            Some("predicate")
        );
        assert_eq!(
            synth(&spec).expect_err("no program"),
            "a predicate is a claim, not a program"
        );
    }

    #[test]
    fn a_present_state_guard_round_trips() {
        let spec = project_prose("x", "Tests skip when the resources are present.")
            .expect("present state");
        let effects: Vec<(&str, &str, &str, &str)> = spec
            .effects
            .iter()
            .map(|effect| {
                (
                    effect.kind,
                    effect.subject.as_str(),
                    effect.relation.as_str(),
                    effect.object.as_str(),
                )
            })
            .collect();
        assert!(
            effects.contains(&("guard", "resources", "present", "true")),
            "{effects:?}"
        );
        let generated = synth(&spec).expect("synth");
        assert!(
            generated
                .source
                .contains("pub fn tests_skip(resources: bool) -> bool"),
            "{}",
            generated.source
        );
        let code = project_code_source("g", &generated.source).expect("project");
        assert_eq!(compare(&spec, &code), Verdict::Satisfies);
    }

    #[test]
    fn a_return_conditional_round_trips_from_code_prose() {
        let prose = rheo_reason::code_prose::explain_function(
            "fn sign(x: i64) -> i64 { if x < 0 { return -1; } 1 }",
        )
        .expect("explain");
        let spec = project_prose("roundtrip", &prose).expect("spec");
        // The reader states the guard form, so the writer keeps it: a guard
        // with a tail is a statement and needs the declared signature.
        let made = synth_with(&spec, Some("fn sign(x: i64) -> i64")).expect("synth");
        // The guard form is a statement with a tail: an early return and no
        // `else`. (The printed layout is the writer's; the write path patches
        // the source, so the body's bytes are the source's.)
        assert!(made.source.contains("return -1;"), "{}", made.source);
        assert!(!made.source.contains("else"), "{}", made.source);
        // The samples belong to a signature the writer inferred; with the
        // declared signature the body is the probe.
    }

    #[test]
    fn a_value_return_is_a_row_both_emitters_spell() {
        // The row exists so the law is shared: the spec carries the arms, each
        // emitter spells them. Rust writes an if/else expression.
        let spec = project_prose(
            "body",
            "`sign` returns `1` when `x > 0`; otherwise `-1`.",
        )
        .expect("project");
        let made = synth_with(&spec, Some("fn sign(x: i64) -> i64")).expect("synth");
        assert!(made.source.contains("if x > 0 {"), "{}", made.source);
        assert!(made.source.contains("else {"), "{}", made.source);
    }

    #[test]
    fn an_update_honors_the_declared_signature() {
        let sign_source = "pub fn sign(n: i64) -> i64 { n + 1 }\n";
        let update = update_request(
            "update function sign in src/lib.rs to return 1 when x > 0, otherwise -1",
            sign_source,
        )
        .expect("return");
        assert!(
            update.source.contains("pub fn sign(n: i64) -> i64"),
            "{}",
            update.source
        );
        assert!(
            update.source.contains("if n > 0 { 1 } else { -1 }"),
            "{}",
            update.source
        );

        let filter_source = "pub fn positives(values: &[i64]) -> Vec<i64> { values.to_vec() }\n";
        let update = update_request(
            "update function positives in src/lib.rs to keep the values when x > 0",
            filter_source,
        )
        .expect("filter");
        assert!(
            update
                .source
                .contains("pub fn positives(values: &[i64]) -> Vec<i64>"),
            "{}",
            update.source
        );
        assert!(
            update.source.contains("values.iter().copied().filter"),
            "{}",
            update.source
        );

        let map_source = "pub fn doubled(values: &[i64]) -> Vec<i64> { values.to_vec() }\n";
        let update = update_request(
            "update function doubled in src/lib.rs to map each x in values to x * 2",
            map_source,
        )
        .expect("map");
        assert!(
            update
                .source
                .contains("pub fn doubled(values: &[i64]) -> Vec<i64>"),
            "{}",
            update.source
        );
        assert!(
            update.source.contains("values.iter().copied().map"),
            "{}",
            update.source
        );
    }

    #[test]
    fn an_update_binds_the_prose_parameter_and_returns_a_range() {
        let source = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
        let update = update_request(
            "update function total in src/lib.rs to return the product of xs",
            source,
        )
        .expect("update");
        assert!(
            update.source.contains("values.iter().copied().product()"),
            "{}",
            update.source
        );
        let (start, end) = update.range;
        assert!(
            source[start..end].starts_with("pub fn total"),
            "{}",
            &source[start..end]
        );
        assert!(source[start..end].ends_with('}'));
    }

    #[test]
    fn an_update_refuses_a_missing_function_or_an_undeclared_algorithm() {
        let source = "pub fn total(values: &[i64]) -> i64 { values.len() as i64 }\n";
        let error = update_request(
            "update function missing in src/lib.rs to return the product of xs",
            source,
        )
        .expect_err("missing function");
        assert!(error.contains("no function"), "{error}");
        let error = update_request(
            "update function total in src/lib.rs to find an optimal prime",
            source,
        )
        .expect_err("undeclared algorithm");
        assert!(error.contains("no declared mechanism cue"), "{error}");
    }

    #[test]
    fn a_map_request_synthesizes_and_evaluates() {
        let prompt = "add a function named doubled that maps each x in xs to x * 2 to src/lib.rs";
        let (made, _, prose) = request_loop(prompt).expect(prompt);
        assert!(made.source.contains(".map(|x| x * 2)"), "{}", made.source);
        assert!(made.source.contains("-> Vec<i64>"), "{}", made.source);
        assert_eq!(prose, "maps each x in xs to x * 2.");
        let value = rheo_reason::code_eval::evaluate(
            &made.body,
            &[(
                "xs",
                rheo_reason::code_eval::Value::List(vec![
                    rheo_reason::code_eval::Value::Int(1),
                    rheo_reason::code_eval::Value::Int(2),
                    rheo_reason::code_eval::Value::Int(3),
                ]),
            )],
            &std::collections::BTreeMap::new(),
        )
        .expect("evaluate");
        assert_eq!(
            value.value,
            rheo_reason::code_eval::Value::List(vec![
                rheo_reason::code_eval::Value::Int(2),
                rheo_reason::code_eval::Value::Int(4),
                rheo_reason::code_eval::Value::Int(6),
            ])
        );
    }

    #[test]
    fn a_filter_request_synthesizes_and_evaluates() {
        let prompt = "add a function named positives that keeps the xs when x > 0 to src/lib.rs";
        let (made, _, prose) = request_loop(prompt).expect(prompt);
        assert!(
            made.source.contains(".filter(|x| *x > 0)"),
            "{}",
            made.source
        );
        assert!(made.source.contains("-> Vec<i64>"), "{}", made.source);
        assert_eq!(prose, "keeps the xs when x > 0.");
        let value = rheo_reason::code_eval::evaluate(
            &made.body,
            &[(
                "xs",
                rheo_reason::code_eval::Value::List(vec![
                    rheo_reason::code_eval::Value::Int(-1),
                    rheo_reason::code_eval::Value::Int(2),
                    rheo_reason::code_eval::Value::Int(3),
                ]),
            )],
            &std::collections::BTreeMap::new(),
        )
        .expect("evaluate");
        assert_eq!(
            value.value,
            rheo_reason::code_eval::Value::List(vec![
                rheo_reason::code_eval::Value::Int(2),
                rheo_reason::code_eval::Value::Int(3),
            ])
        );
    }

    #[test]
    fn a_computed_fold_is_the_loop_it_states() {
        let prose = "`mag` binds `total` to `0`; for each `item` in `items`, adds `item.abs()` to `total`; returns `total`.";
        let spec = project_prose("t", prose).expect("fold");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "loop_sum", "return"]);
        let made = synth_with(&spec, Some("fn mag(items: &[i64]) -> i64")).expect("synth");
        assert_eq!(
            made.body,
            "let mut total = 0;\nfor item in items.iter() {\n    total += item.abs();\n}\ntotal"
        );
        // The identity fold keeps the copied chain; no map is declared.
        let prose = "`sum_all` binds `sum` to `0`; for each `x` in `xs`, adds `*x` to `sum`; returns `sum`.";
        let spec = project_prose("t", prose).expect("identity");
        let made = synth_with(&spec, Some("fn sum_all(xs: &[i64]) -> i64")).expect("synth");
        assert_eq!(made.body, "xs.iter().copied().sum()");
        // A fallible element without the function's `Ok` tail is not this
        // reduction: the function does not return a Result.
        let prose =
            "`f` binds `t` to `0`; for each `x` in `xs`, adds `x.as_int()?` to `t`; returns `t`.";
        assert!(project_prose("t", prose).is_err());
        // A fallible element with the function's own Ok tail is a Result sum.
        let prose = "`total` binds `total` to `0`; for each `item` in `items`, adds `item.parse::<i64>()?` to `total`; returns `Ok(total)`.";
        let spec = project_prose("t", prose).expect("fallible reduction");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "map_ref", "reduce"]);
        assert_eq!(spec.effects[2].relation, "sum_result");
        let made = synth_with(
            &spec,
            Some("fn total(items: &[String]) -> Result<i64, std::num::ParseIntError>"),
        )
        .expect("synth");
        assert_eq!(
            made.body,
            "Ok(items.iter().map(|item| item.parse::<i64>()).sum::<Result<i64, _>>()?)"
        );
        // A fallible reduction needs a Result return; anything else refuses
        // by name rather than emitting an untyped sum.
        let error = synth_with(&spec, Some("fn total(items: &[String]) -> i64")).unwrap_err();
        assert!(error.contains("needs a `Result` return"), "{error}");
    }

    #[test]
    fn an_empty_body_does_nothing() {
        let sentence = rheo_reason::code_prose::explain_function("pub fn noop() {\n    // nothing\n}\n")
            .expect("empty body");
        assert_eq!(sentence, "`noop` does nothing.");
        let spec = project_prose("t", &sentence).expect("spec");
        assert_eq!(spec.effects.len(), 1);
        assert_eq!(spec.effects[0].kind, "unit");
        let made = synth_with(&spec, Some("pub fn noop()")).expect("synth");
        assert_eq!(made.body, "");
    }

    #[test]
    fn an_arm_block_runs_statements_before_its_value() {
        let prose = "`write_str` returns `Ok(())` when `bytes.len() >= s.len()` after `bytes.extend_from_slice(s.as_bytes())`; otherwise `Err(())`.";
        let spec = project_prose("t", prose).expect("arm block");
        assert_eq!(spec.effects[0].kind, "if_value_block");
        let made = synth_with(
            &spec,
            Some("pub fn write_str(bytes: &mut Vec<u8>, s: &str) -> Result<(), ()>"),
        )
        .expect("synth");
        assert!(
            made.body.contains("bytes.extend_from_slice(s.as_bytes());"),
            "{}",
            made.body
        );
        assert!(made.body.contains("Ok(())"), "{}", made.body);
    }

    #[test]
    fn an_else_arm_block_runs_statements_before_its_value() {
        let prose = "`describe` returns `format!(\"small: {n}\")` when `n >= 0`; otherwise `format!(\"big: {n}\")` after `n = -n`.";
        let spec = project_prose("t", prose).expect("else block");
        assert_eq!(spec.effects[1].kind, "if_default_block");
        let made = synth_with(&spec, Some("pub fn describe(mut n: i64) -> String")).expect("synth");
        assert!(made.body.contains("n = -n;"), "{}", made.body);
        assert!(made.body.contains("format!"), "{}", made.body);
    }

    #[test]
    fn a_reduction_request_synthesizes() {
        for (prompt, needle) in [
            (
                "add a function named product that returns the product of xs to src/lib.rs",
                ".product()",
            ),
            (
                "add a function named total that returns the sum of xs to src/lib.rs",
                ".sum()",
            ),
            (
                "add a function named biggest that returns the largest of xs to src/lib.rs",
                ".max().unwrap_or(0)",
            ),
            (
                "add a function named smallest that returns the smallest of xs to src/lib.rs",
                ".min().unwrap_or(0)",
            ),
            (
                "add a function named tally that returns the count of xs to src/lib.rs",
                ".iter().count()",
            ),
        ] {
            let (made, _, _) = request_loop(prompt).expect(prompt);
            assert!(made.source.contains(needle), "{prompt}: {}", made.source);
        }
    }

    #[test]
    fn a_fold_recomposes_as_a_sum() {
        let prose =
            "`total` binds `sum` to `0`; for each `x` in `xs`, adds `x` to `sum`; returns `sum`.";
        let spec = project_prose("x", prose).expect("spec");
        let made = synth_with(&spec, Some("fn total(xs: &[i64]) -> i64")).expect("synth");
        assert!(made.body.contains(".copied().sum()"), "{}", made.body);
    }

    #[test]
    fn a_loop_continuation_projects() {
        let prose = "`makeSnapshot` binds `total` to `0`; for each `token` in `tokens`, adds `token.length` to `total`; binds `range` to `OffsetRange.ofLength(total)`; returns `{ getTokens: () => ({ range, tokens }) }`.";
        let spec = project_prose("t", prose).expect("loop continuation");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "loop_sum", "bind", "return"]);
        assert_eq!(spec.effects[1].subject, "token");
        assert_eq!(spec.effects[1].relation, "tokens");
        assert_eq!(spec.effects[1].object, "token.length");
        // Rust cannot emit a TypeScript object literal: the refusal is named.
        let reason = synth_with(&spec, Some("fn f(tokens: &[Token]) -> Snapshot"))
            .expect_err("Rust refuses");
        assert!(reason.contains("loop continuation"), "{reason}");
    }

    #[test]
    fn a_quantified_body_synthesizes() {
        // One node, two spellings: `any` is `.iter().any`, `all` is `.all`.
        let prose = "`has_positive` returns whether any `x` in `xs` satisfies `*x > 0`.";
        let spec = project_prose("t", prose).expect("any");
        assert_eq!(spec.effects.len(), 1);
        assert_eq!(spec.effects[0].kind, "any");
        let made = synth_with(&spec, Some("fn has_positive(xs: &[i64]) -> bool")).expect("synth");
        assert_eq!(made.body, "xs.iter().any(|x| *x > 0)");
        let prose = "`all_positive` returns whether all `x` in `xs` satisfies `*x > 0`.";
        let spec = project_prose("t", prose).expect("all");
        let made = synth_with(&spec, Some("fn all_positive(xs: &[i64]) -> bool")).expect("synth");
        assert_eq!(made.body, "xs.iter().all(|x| *x > 0)");
        // The tic-tac-toe winner predicate is one quantification over lines.
        let winner = "`has_winner` returns whether any `line` in `LINES` satisfies `board[line[0]] != ' ' && board[line[0]] == board[line[1]] && board[line[0]] == board[line[2]]`.";
        let spec = project_prose("t", winner).expect("winner");
        let made = synth_with(&spec, Some("fn has_winner(board: &[char]) -> bool")).expect("synth");
        assert!(
            made.body.starts_with("LINES.iter().any(|line|"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_dispatch_synthesizes() {
        let prose = "`f` dispatch `x` [`0` => [returns `1`]; `_` => [then `step()`]]; returns `3`.";
        let spec = project_prose("t", prose).expect("dispatch");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "dispatch",
                "arm",
                "return",
                "endarm",
                "arm",
                "stmt",
                "endarm",
                "enddispatch",
                "return"
            ]
        );
        let made = synth_with(&spec, Some("fn f(x: i64) -> i64")).expect("dispatch");
        assert!(made.source.contains("match x {"), "{}", made.source);
        assert!(made.source.contains("0 => {"), "{}", made.source);
        assert!(made.source.contains("_ => {"), "{}", made.source);
    }

    #[test]
    fn a_branch_inside_a_branch_synthesizes() {
        let prose = "`f` binds `y` to `1`; when `a` [when `b`, then `return 1`]; returns `2`.";
        let spec = project_prose("t", prose).expect("nested branch");
        let made = synth_with(&spec, Some("fn f(x: i64) -> i64")).expect("nested branch");
        assert!(made.source.contains("if a {"), "{}", made.source);
        assert!(made.source.contains("if b {"), "{}", made.source);
        assert!(made.source.contains("return 1;"), "{}", made.source);
        // The braces nest; a flat emission would compile only by accident.
        let body = &made.body;
        let a = body.find("if a {").expect("a");
        let b = body.find("if b {").expect("b");
        assert!(a < b, "{}", body);
    }

    #[test]
    fn a_guarded_binding_synthesizes() {
        let prose = "`new` when `active`, then binds `_` to `setup()`; returns `Self { active }`.";
        let spec = project_prose("t", prose).expect("guarded binding");
        let made = synth_with(&spec, Some("fn new(active: bool) -> Self")).expect("guarded");
        assert!(made.source.contains("if active {"), "{}", made.source);
        assert!(made.source.contains("let _ = setup();"), "{}", made.source);
    }

    #[test]
    fn an_eternal_loop_synthesizes() {
        let prose =
            "`spin` loop [sets `i` to `i + 1`; when `done()`, then `return 1`]; returns nothing.";
        let spec = project_prose("t", prose).expect("eternal loop");
        let made = synth_with(&spec, Some("fn spin(mut i: i64) -> i64")).expect("eternal loop");
        assert!(made.source.contains("loop {"), "{}", made.source);
        // The sentence carries one form; the writer spells it `i += 1`.
        assert!(made.source.contains("i += 1;"), "{}", made.source);
        assert!(made.source.contains("return 1;"), "{}", made.source);
        // The unit return is a statement, not a value.
        let prose = "`spin` loop [then `step()`; returns nothing]";
        let spec = project_prose("t", prose).expect("unit return");
        let made = synth_with(&spec, Some("fn spin()")).expect("unit return");
        assert!(made.source.contains("return;"), "{}", made.source);
    }

    #[test]
    fn an_imperative_dispatch_keeps_its_first_arm() {
        // `returns A when x is 1; …` has no owner; the first arm must survive.
        let spec = project_prose(
            "t",
            "returns `\"A\"` when `score` is `1`; returns `\"B\"` when `score` is `2`; otherwise `\"F\"`",
        )
        .expect("dispatch");
        let keys: Vec<&str> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "case")
            .map(|effect| effect.subject.as_str())
            .collect();
        assert_eq!(keys, ["1", "2"], "{spec:?}");
    }

    #[test]
    fn an_assignment_synthesizes() {
        let prose = "`mix` binds `mut hash` to `0`; sets `hash` to `hash.wrapping_mul(31)`; returns `hash`.";
        let spec = project_prose("t", prose).expect("assignment");
        let made = synth_with(&spec, Some("fn mix() -> i64")).expect("assignment");
        assert!(
            made.source.contains("hash = hash.wrapping_mul(31);"),
            "{}",
            made.source
        );
        // A field is a place too.
        let prose =
            "`bump` binds `mut game` to `Game::new()`; sets `game.score` to `0`; returns `game`.";
        let spec = project_prose("t", prose).expect("field assignment");
        let made = synth_with(&spec, Some("fn bump() -> Game")).expect("field assignment");
        assert!(made.source.contains("game.score = 0;"), "{}", made.source);
        // A call is not a place.
        let bad = "`bump` sets `game.score()` to `0`; returns `game`.";
        assert!(project_prose("t", bad).is_err());
    }

    #[test]
    fn a_block_bodied_if_else_projects_and_synthesizes() {
        let prose = "`pick` binds `out` to `Vec::new()`; when `x > 0` [appends `x` to `out`; appends `0` to `out`]; otherwise [appends `y` to `out`]; returns `out`.";
        let spec = project_prose("t", prose).expect("if/else block");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "bind",
                "when",
                "state",
                "state",
                "otherwise",
                "state",
                "endwhen",
                "return"
            ]
        );
        let made =
            synth_with(&spec, Some("fn pick(x: i64, y: i64) -> Vec<i64>")).expect("if/else block");
        assert!(made.source.contains("if x > 0 {"), "{}", made.source);
        assert!(made.source.contains("} else {"), "{}", made.source);
        assert!(made.source.contains("out.push(y)"), "{}", made.source);
    }

    #[test]
    fn a_loop_block_projects_and_refuses_synthesis() {
        let prose = "`rules` binds `out` to `[]`; for each `i` in `1..=3` [appends `'odd'` to `out` when `i & 1`; appends `'row'` to `out`]; returns `out.join('')`.";
        let spec = project_prose("t", prose).expect("loop block");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "bind", "loop", "guard", "state", "state", "endloop", "return"
            ]
        );
        assert_eq!(spec.effects[1].subject, "i");
        assert_eq!(spec.effects[1].relation, "1..=3");
        // The block emits: the loop and its guarded statement are one body.
        let made = synth_with(&spec, Some("fn rules() -> String")).expect("loop block");
        assert!(made.source.contains("for i in 1..=3 {"), "{}", made.source);
        assert!(made.source.contains("if i & 1 {"), "{}", made.source);
        assert!(made.source.contains("out.push('odd')"), "{}", made.source);
        assert!(made.source.contains("out.join('')"), "{}", made.source);
    }

    #[test]
    fn a_fold_tail_projects_and_synthesizes() {
        let prose = "`scaled` binds `sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum * 2`.";
        let spec = project_prose("t", prose).expect("fold tail");
        let made = synth_with(&spec, Some("fn scaled(values: &[i64]) -> i64")).expect("synth");
        assert!(
            made.body
                .contains("let sum = values.iter().copied().sum::<i64>();"),
            "{}",
            made.body
        );
        assert!(made.body.contains("2 * sum"), "{}", made.body);
        // A tail that names something else is not this loop's continuation.
        let other = "`scaled` binds `sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `other * 2`.";
        assert!(project_prose("t", other).is_err());
    }

    #[test]
    fn an_index_loop_projects_and_synthesizes() {
        let prose = "`total` binds `sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum`.";
        let spec = project_prose("t", prose).expect("sum fold");
        let made = synth_with(&spec, Some("fn total(values: &[i64]) -> i64")).expect("sum");
        assert_eq!(made.body, "values.iter().copied().sum()");
        let prose = "`product` binds `acc` to `1`; for each `i` in `0..values.length`, multiplies `acc` by `values[i]`; returns `acc`.";
        let spec = project_prose("t", prose).expect("product fold");
        let made = synth_with(&spec, Some("fn product(values: &[i64]) -> i64")).expect("product");
        assert_eq!(made.body, "values.iter().copied().product()");
        // An inclusive range is not the whole collection: it refuses, and a
        // product seeded with the sum's identity refuses too.
        let inclusive = "`total` binds `sum` to `0`; for each `i` in `0..=values.length`, adds `values[i]` to `sum`; returns `sum`.";
        assert!(project_prose("t", inclusive).is_err());
        let wrong_seed = "`total` binds `sum` to `1`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum`.";
        assert!(project_prose("t", wrong_seed).is_err());
    }

    #[test]
    fn every_emitted_mechanism_sentence_projects() {
        let cases = [
            ("fn f(a: i64, b: i64) -> i64 { a + b }", "compute"),
            (
                "fn f(xs: &[i64]) -> i64 { xs.iter().copied().sum() }",
                "reduce",
            ),
            (
                "fn f(xs: &[i64]) -> Vec<i64> { xs.iter().copied().filter(|x| *x > 0).collect() }",
                "filter",
            ),
            (
                "fn f(xs: &[i64]) -> Vec<i64> { xs.iter().copied().map(|x| x * 2).collect() }",
                "map",
            ),
            (
                "fn f(value: i32, limit: i32) -> i32 { if value < 0 { limit - 1 } else if value >= limit { 0 } else { value } }",
                "arm",
            ),
            (
                "fn f(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool) { snake.insert(0, head); if !grow { snake.pop(); } }",
                "state",
            ),
            (
                "fn f(text: &str) -> String { let x = text.to_string(); x }",
                "bind",
            ),
        ];
        for (source, kind) in cases {
            let prose = rheo_reason::code_prose::explain_function(source).expect("explain");
            let spec =
                project_prose("t", &prose).unwrap_or_else(|error| panic!("{prose}: {error}"));
            assert_eq!(spec.effects[0].kind, kind, "{prose}: {:?}", spec.effects);
        }
    }

    #[test]
    fn a_body_and_a_value_law_cannot_claim_the_same_spec() {
        let effect = |kind: &'static str| Effect {
            form: String::new(),
            declaration: String::new(),
            kind,
            subject: String::new(),
            relation: String::new(),
            object: String::new(),
            span: Span {
                source: "t".to_string(),
                line: 1,
            },
        };
        // Each value law's kind, paired with each body-required kind, is not a
        // body: the dispatch rows are disjoint, not order-dependent.
        // `fold` is a body kind now: the reduction is the mechanism, not a value.
        for value in ["case", "default", "predicate", "action"] {
            for body in BODY_REQUIRED {
                let spec = Spec {
                    claim: String::new(),
                    effects: vec![effect(body), effect(value)],
                };
                assert!(!body_shaped(&spec), "`{body}` + `{value}`");
            }
        }
        // A body-required kind with only body kinds is the body row.
        for body in BODY_REQUIRED {
            let spec = Spec {
                claim: String::new(),
                effects: vec![effect(body), effect("return")],
            };
            assert!(body_shaped(&spec), "`{body}` + `return`");
        }
        // A lone return, a lone guard, and a name are not bodies.
        for lone in ["return", "guard", "name"] {
            let spec = Spec {
                claim: String::new(),
                effects: vec![effect(lone)],
            };
            assert!(!body_shaped(&spec), "`{lone}`");
        }
    }

    #[test]
    fn every_binding_before_the_tail_projects() {
        let prose = "`f` binds `a` to `x + 1`; binds `b` to `a * 2` and returns `b`.";
        let spec = project_prose("t", prose).expect("bindings");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "bind", "return"]);
        let made = synth_with(&spec, Some("fn f(x: i64) -> i64")).expect("synth");
        assert!(made.source.contains("let a = x + 1;"), "{}", made.source);
        assert!(made.source.contains("let b = a * 2;"), "{}", made.source);
        // A control value is quoted whole: the body keeps `let m = if …`.
        let control = rheo_reason::code_prose::explain_function(
            "fn f(c: bool) -> i64 { let m = if c { 1 } else { 2 }; m }",
        )
        .expect("control binding");
        let spec = project_prose("t", &control).expect("quoted control value");
        let made = synth_with(&spec, Some("fn f(c: bool) -> i64")).expect("synth");
        assert!(
            made.source.contains("let m = if c { 1 } else { 2 };"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_binding_and_return_is_a_restatement() {
        let prose = "`file_stem` binds `name` to `file_name(file)` and returns `name.to_string()`.";
        let spec = project_prose("roundtrip", prose).expect("spec");
        let made = synth_with(&spec, Some("pub fn file_stem(file: &str) -> String")).expect("bind");
        assert!(
            made.source.contains("let name = file_name(file);"),
            "{}",
            made.source
        );
        assert!(made.source.contains("name.to_string()"), "{}", made.source);
        // A mutable binding is a binding: the `mut` is written verbatim.
        let prose = "`f` binds `mut chars` to `text.chars()` and returns `chars.next()`.";
        let spec = project_prose("roundtrip", prose).expect("spec");
        let made = synth_with(&spec, Some("pub fn f(text: &str) -> Option<char>"))
            .expect("a mutable binding");
        assert!(made.source.contains("let mut chars"), "{}", made.source);
        // Prose is not code: the value must be code-shaped.
        let prose = "`f` binds `x` to the value of the flag and returns `x`.";
        let spec = project_prose("roundtrip", prose).expect("spec");
        let error = synth_with(&spec, Some("pub fn f(flag: bool) -> bool")).expect_err("prose");
        assert!(error.contains("not an expression"), "{error}");
    }

    #[test]
    fn a_boolean_return_conditional_synthesizes() {
        let prose = rheo_reason::code_prose::explain_function(
            "fn is_positive(x: i64) -> bool { if x > 0 { true } else { false } }",
        )
        .expect("explain");
        let spec = project_prose("roundtrip", &prose).expect("spec");
        let made = synth(&spec).expect("synth");
        assert!(made.source.contains("-> bool"), "{}", made.source);
        assert!(
            made.source.contains("is_positive(1), true)"),
            "{}",
            made.source
        );
        assert!(
            made.source.contains("is_positive(-1), false)"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_return_request_synthesizes_and_renders() {
        let prompt =
            "add a function named sign that returns 1 when x > 0, otherwise -1 to src/lib.rs";
        let (generated, _, explanation) = request_loop(prompt).expect("request");
        assert!(
            generated.source.contains("if x > 0 { 1 } else { -1 }"),
            "{}",
            generated.source
        );
        assert!(
            generated.source.contains("sign(1) == 1"),
            "{}",
            generated.source
        );
        assert!(
            generated.source.contains("sign(-1) == -1"),
            "{}",
            generated.source
        );
        assert_eq!(explanation, "returns `1` when `x > 0`; otherwise `-1`.");
    }

    #[test]
    fn a_request_becomes_the_lsp_quoted_clause() {
        let clause = lsp_request(
            "add a function named count_start that starts the count when the pressure is below 10 to src/lib.rs",
        )
        .expect("request")
        .expect("lsp clause");
        assert!(clause.starts_with(
            "add a function \"pub fn count_start(pressure: i64) -> bool { pressure < 10 } #[cfg(test)]"
        ));
        assert!(clause.ends_with("\" to src/lib.rs"));
    }

    #[test]
    fn a_feature_request_becomes_a_named_checked_function() {
        let requests = [
            (
                "Add a function that skips the tests when these resources are absent.",
                "tests_skip",
            ),
            (
                "Add a function named count_start that starts the count when the pressure is below 10.",
                "count_start",
            ),
            (
                "Add a function named pump_stop that stops the pump when the pressure exceeds the limit.",
                "pump_stop",
            ),
        ];
        let dir = std::env::temp_dir().join(format!("rheo-request-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        for (index, (request, name)) in requests.into_iter().enumerate() {
            let (generated, spec, explanation) = request_loop(request).expect("request");
            assert_eq!(generated.name, name);
            assert!(
                generated.source.contains(&format!("pub fn {name}(")),
                "{}",
                generated.source
            );
            let back = project_prose("explanation", &explanation).expect("reparse");
            assert_eq!(
                compare(&spec, &back),
                Verdict::Satisfies,
                "{request} -> {explanation}"
            );
            assert!(explanation.starts_with("the "), "{explanation}");
            let file = dir.join(format!("row{index}.rs"));
            let binary = dir.join(format!("row{index}"));
            std::fs::write(&file, &generated.source).expect("write");
            let Ok(compiled) = std::process::Command::new("rustc")
                .args(["--edition", "2024", "--test", "-o"])
                .arg(&binary)
                .arg(&file)
                .output()
            else {
                continue;
            };
            assert!(
                compiled.status.success(),
                "{}",
                String::from_utf8_lossy(&compiled.stderr)
            );
            let run = std::process::Command::new(&binary).output().expect("run");
            assert!(run.status.success(), "generated test failed for {name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_causal_report_round_trips() {
        for sentence in [
            "If the compiler finds no declaration, it reports an ‘undeclared name’ error.",
            "If the item wasn’t found, it reports an error.",
        ] {
            let spec = project_prose("x", sentence).expect("prose");
            let generated = synth(&spec).expect("synth");
            let code = project_code_source("g", &generated.source).expect("project");
            assert_eq!(compare(&spec, &code), Verdict::Satisfies, "{sentence}");
            assert!(generated.source.contains("-> &'static str"));
        }
    }

    #[test]
    fn the_spec_round_trips_through_prose() {
        for sentence in [
            "The strict gate turns absence into a failure.",
            "Tests skip when these resources are absent.",
            "The pump stops when the pressure exceeds the limit.",
            "A leading courtesy is stripped before routing.",
            "The disk floor refuses a repair before it starts when the volume has less free space than the named floor.",
            "The count starts when the pressure is below 10.",
            "The pump runs every 2 seconds.",
        ] {
            let spec = project_prose("x", sentence).expect("prose");
            let rendered = render_prose(&spec).expect("render");
            let back = project_prose("render", &rendered)
                .unwrap_or_else(|reason| panic!("{sentence} -> {rendered}: {reason}"));
            assert_eq!(
                compare(&spec, &back),
                Verdict::Satisfies,
                "{sentence} -> {rendered}"
            );
        }
        let unsupported = Spec {
            claim: String::new(),
            effects: vec![Effect {
                form: String::new(),
                declaration: String::new(),
                kind: "action",
                subject: "x".to_string(),
                relation: "hover".to_string(),
                object: "true".to_string(),
                span: Span {
                    source: "t".to_string(),
                    line: 1,
                },
            }],
        };
        assert!(
            render_prose(&unsupported).is_err(),
            "an unknown action cue must refuse"
        );
    }

    #[test]
    fn the_mechanism_pairs_are_projected_and_compared() {
        assert_eq!(
            prose(
                "a thermostat turns the heater on when the temperature falls below the setpoint",
                "when the temperature is below the setpoint the heater is switched on",
            ),
            Verdict::Satisfies
        );
        assert!(matches!(
            prose(
                "a thermostat turns the heater on when the temperature falls below the setpoint",
                "when the temperature is above the setpoint the heater is switched on",
            ),
            Verdict::Violates(_)
        ));
        assert_eq!(
            prose(
                "the pump stops when the pressure exceeds the limit",
                "the pump stops when the pressure exceeds the limit",
            ),
            Verdict::Satisfies
        );
        assert!(matches!(
            prose(
                "the valve opens on low pressure",
                "the valve closes on low pressure",
            ),
            Verdict::Violates(_)
        ));
        assert!(matches!(
            prose(
                "the cache evicts the least recently used entry",
                "the cache evicts a random entry",
            ),
            Verdict::Violates(_)
        ));
        assert_eq!(
            prose(
                "the sensor reports the temperature every second",
                "the sensor reports the temperature every second",
            ),
            Verdict::Satisfies
        );
        assert_eq!(
            prose("the valve is open", "the valve is open"),
            Verdict::Satisfies
        );
        assert!(matches!(
            prose("the valve is open", "the valve is closed"),
            Verdict::Violates(_)
        ));
    }

    #[test]
    fn a_guard_chain_projects_arm_by_arm() {
        let spec = project_prose(
            "body",
            "`wrap` returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`.",
        )
        .expect("chain");
        let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, ["arm", "arm", "otherwise"], "{:?}", spec.effects);
        assert_eq!(spec.effects[0].subject, "value < 0");
        assert_eq!(spec.effects[0].object, "limit - 1");
        assert_eq!(spec.effects[2].object, "value");
    }

    #[test]
    fn a_state_mutation_projects_to_state_effects() {
        let spec = project_prose(
            "body",
            "`advance` inserts `head` at the front of `snake`; drops the last `snake` element when `grow` is false.",
        )
        .expect("state");
        assert_eq!(spec.effects.len(), 3, "{:?}", spec.effects);
        // Effects keep the sentence order: the guard precedes the effect it
        // scopes, and each mutation carries its own collection.
        assert_eq!(
            (
                spec.effects[0].kind,
                spec.effects[0].subject.as_str(),
                spec.effects[0].relation.as_str(),
                spec.effects[0].object.as_str()
            ),
            ("state", "snake", "insert_front", "head")
        );
        assert_eq!(
            (
                spec.effects[1].kind,
                spec.effects[1].subject.as_str(),
                spec.effects[1].relation.as_str()
            ),
            ("guard", "grow", "negated")
        );
        assert_eq!(
            (
                spec.effects[2].subject.as_str(),
                spec.effects[2].relation.as_str()
            ),
            ("snake", "drop_last")
        );
        // The same effects select the state body: the round trip is exact.
        let body = rheo_reason::synth_body::from_spec(&spec).expect("state body");
        assert_eq!(
            body,
            rheo_reason::synth_body::Body::State(vec![
                rheo_reason::synth_body::StateStep {
                    collection: "snake".to_string(),
                    relation: rheo_reason::synth_body::StateRelation::InsertFront,
                    value: "head".to_string(),
                    guard: None,
                },
                rheo_reason::synth_body::StateStep {
                    collection: "snake".to_string(),
                    relation: rheo_reason::synth_body::StateRelation::DropLast,
                    value: String::new(),
                    guard: Some(rheo_reason::synth_body::StateGuard {
                        subject: "grow".to_string(),
                        negated: true,
                        braced: true,
                    }),
                },
            ])
        );
    }

    #[test]
    fn a_guard_chain_round_trips_with_any_integer_type() {
        let source = "fn wrap(value: i32, limit: i32) -> i32 {\n    if value < 0 {\n        limit - 1\n    } else if value >= limit {\n        0\n    } else {\n        value\n    }\n}\n";
        let explanation = rheo_reason::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made =
            synth_with(&spec, Some("fn wrap(value: i32, limit: i32) -> i32")).expect("synth");
        assert_eq!(
            made.body,
            "if value < 0 {\n    limit - 1\n} else if value >= limit {\n    0\n} else {\n    value\n}"
        );
        assert_eq!(made.params, vec!["value".to_string(), "limit".to_string()]);
        // An undeclared name in the chain refuses: the signature is the scope.
        assert!(synth_with(&spec, Some("fn wrap(value: i32) -> i32")).is_err());
        // A non-integer return is a quoted chain: the spans are verbatim and
        // the declared type is the signature's.
        let made =
            synth_with(&spec, Some("fn wrap(value: f64, limit: f64) -> f64")).expect("f64 chain");
        assert!(made.body.contains("return limit - 1;"), "{}", made.body);
    }

    #[test]
    fn a_pattern_arm_round_trips() {
        let source = "fn as_str(&self) -> Option<&str> {\n    match self {\n        Self::String(value) => Some(value),\n        _ => None,\n    }\n}\n";
        let explanation = rheo_reason::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(&spec, Some("fn as_str(&self) -> Option<&str>")).expect("synth");
        assert_eq!(
            made.body,
            "match self {\n    Self::String(value) => Some(value),\n    _ => None,\n}"
        );
    }

    #[test]
    fn an_if_else_value_round_trips() {
        let source = "fn float(value: f64) -> Self {\n    if value.is_finite() {\n        Self::Number(format!(\"{value:.6}\"))\n    } else {\n        Self::Null\n    }\n}\n";
        let explanation = rheo_reason::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(&spec, Some("fn float(value: f64) -> Self")).expect("synth");
        assert_eq!(
            made.body,
            "if value.is_finite() {\n    Self::Number(format!(\"{value:.6}\"))\n} else {\n    Self::Null\n}"
        );
    }

    #[test]
    fn a_let_else_pattern_binding_round_trips() {
        let source = "fn first(values: &[i64]) -> i64 {\n    let Some(value) = values.first() else {\n        return 0;\n    };\n    *value\n}\n";
        let explanation = rheo_reason::code_prose::explain_function(source).expect("explain");
        assert!(explanation.contains("Some(value)"), "{explanation}");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(&spec, Some("fn first(values: &[i64]) -> i64")).expect("synth");
        assert!(made.body.contains("let Some(value)"), "{}", made.body);
        assert!(made.body.contains("else"), "{}", made.body);
    }

    #[test]
    fn a_state_mutation_round_trips() {
        let source = "fn advance(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool) {\n    snake.insert(0, head);\n    if !grow {\n        snake.pop();\n    }\n}\n";
        let explanation = rheo_reason::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("body", &explanation).expect("project");
        let made = synth_with(
            &spec,
            Some("fn advance(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool)"),
        )
        .expect("synth");
        let squeeze = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(
            squeeze(&made.body),
            squeeze("snake.insert(0, head); if !grow { snake.pop(); }")
        );
        assert_eq!(made.name, "advance");
        assert!(
            made.source
                .contains("if !grow {\n        snake.pop();\n    }")
        );
        // A value-returning signature cannot host a state body.
        assert!(
            synth_with(
                &spec,
                Some("fn advance(snake: &mut Vec<(i32, i32)>) -> i64")
            )
            .is_err()
        );
    }

    #[test]
    fn a_literal_operand_synthesizes() {
        let (name, spec) = project_request(
            "request",
            "add a function named score_for that returns eaten * 10",
        )
        .expect("compute");
        assert_eq!(name, "score_for");
        let made = synth_with(&spec, Some("fn score_for(eaten: i64) -> i64")).expect("synth");
        assert!(made.source.contains("10 * eaten"), "{}", made.source);
        assert!(made.source.contains("score_for(3), 30"), "{}", made.source);
    }

    #[test]
    fn a_filter_then_a_map_is_two_effects() {
        let (name, spec) = project_request(
            "request",
            "add a function named kept that keeps the values when x > 0 and maps each x to x * 2",
        )
        .expect("filter+map");
        assert_eq!(name, "kept");
        assert_eq!(
            spec.effects
                .iter()
                .map(|effect| effect.kind)
                .collect::<Vec<_>>(),
            ["filter", "map"]
        );
        let made =
            synth_with(&spec, Some("pub fn kept(values: &[i64]) -> Vec<i64>")).expect("synth");
        assert!(
            made.source
                .contains(".filter(|x| *x > 0).map(|x| x * 2).collect()"),
            "{}",
            made.source
        );
        assert!(made.source.contains(".filter("), "{}", made.source);
    }

    #[test]
    fn a_code_trace_and_a_prose_mechanism_share_the_effect_shape() {
        let code = project_code(
            "pages_of",
            "text.split(PAGE_MARKER).count().max(1)",
            &[("text", Value::Str("a\u{c}b".to_string()))],
            &consts(),
            &BTreeMap::new(),
        )
        .expect("code");
        assert_eq!(code.claim, "result = 2");
        assert!(code.effects.is_empty());

        let prose = project_prose("pump", "the pump stops when the pressure exceeds the limit")
            .expect("prose");
        assert!(prose.effects.iter().any(|effect| effect.kind == "guard"));
        assert!(prose.effects.iter().any(|effect| effect.kind == "action"));
        assert!(
            prose
                .effects
                .iter()
                .all(|effect| effect.span.source == "pump")
        );
    }
