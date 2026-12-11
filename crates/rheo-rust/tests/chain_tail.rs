//! Decision 0160: a body is a clause list with a value tail. A shared-subject
//! `is` arm is a match, not an equality; a nested control block keeps its
//! scope; a guard with a tail is a statement.

use rheo_reason::spec::project_prose;
use rheo_rust::code_prose::explain_function;
use rheo_rust::synth_with;

#[test]
fn a_terminated_call_is_a_step_and_keeps_its_terminator() {
    let source = "fn put(store: &mut Store, at: u64) {\n    store.insert(at, Session { at });\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("then `store.insert"), "{sentence}");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn put(store: &mut Store, at: u64)")).expect("synth");
    assert!(made.body.trim_end().ends_with(");"), "{}", made.body);
}

#[test]
fn a_compound_place_assignment_is_written_as_the_compound_form() {
    let sentence = r#"`advance` adds `seconds` to `self.clock`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn advance(&mut self, seconds: u64)")).expect("synth");
    assert!(
        made.body.contains("self.clock += seconds;"),
        "{}",
        made.body
    );
}

#[test]
fn a_plain_place_assignment_keeps_the_plain_form() {
    let sentence = r#"`advance` sets `self.clock` to `self.clock + seconds`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn advance(&mut self, seconds: u64)")).expect("synth");
    assert!(
        made.body.contains("self.clock = self.clock + seconds;"),
        "{}",
        made.body
    );
}

#[test]
fn the_sibling_operators_keep_their_verbs() {
    for (sentence, expected) in [
        (
            r#"`f` subtracts `1` from `self.count`."#,
            "self.count -= 1;",
        ),
        (r#"`f` multiplies `self.count` by `2`."#, "self.count *= 2;"),
        (r#"`f` divides `self.count` by `2`."#, "self.count /= 2;"),
    ] {
        let spec = project_prose("test", sentence).expect("spec");
        let made = synth_with(&spec, Some("fn f(&mut self)")).expect("synth");
        assert!(made.body.contains(expected), "{}", made.body);
    }
}

#[test]
fn a_binding_then_a_match_chain_is_a_tail() {
    let sentence = r#"`f` binds `ordering` to `left.partial_cmp(right)`; returns `Some(left == right)` when `op` is `"=="`; returns `Some(left != right)` when `op` is `"!="`; otherwise `None`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(
        &spec,
        Some("fn f(op: &str, left: i64, right: i64) -> Option<bool>"),
    )
    .expect("synth");
    assert!(made.body.contains("match op {"), "{}", made.body);
    assert!(
        made.body.contains(r#""==" => Some(left == right),"#),
        "{}",
        made.body
    );
    assert!(made.body.contains("_ => None,"), "{}", made.body);
}

#[test]
fn a_binding_then_a_code_chain_is_an_if_tail() {
    let sentence = r#"`f` binds `count` to `values.len()`; returns `Some(count)` when `count > 0`; otherwise `None`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn f(values: &[i64]) -> Option<usize>")).expect("synth");
    assert!(made.body.contains("if count > 0"), "{}", made.body);
    assert!(made.body.contains("else {"), "{}", made.body);
}

#[test]
fn a_whole_body_dispatch_over_literals_is_a_match() {
    // `match kind { 1 => "file", … _ => "symbol" }`: a ground literal key is
    // a pattern, even with no leading binding.
    let sentence = r#"`kind_name` returns `"file"` when `kind` is `1`; returns `"module"` when `kind` is `2`; otherwise `"symbol"`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn kind_name(kind: u32) -> &'static str")).expect("synth");
    assert!(made.body.contains("match kind {"), "{}", made.body);
    assert!(made.body.contains(r#"1 => "file","#), "{}", made.body);
    assert!(made.body.contains("_ => \"symbol\","), "{}", made.body);
}

#[test]
fn a_guard_with_a_value_tail_round_trips() {
    // `if c { return v; } w` is a statement guard plus a tail. The reader
    // must read its own writer's body back.
    let source = "fn copula(subject: &str) -> &'static str { if subject.ends_with('s') && !subject.ends_with(\"ss\") { return \"are\"; } \"is\" }";
    let sentence = explain_function(source).expect("explain");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn copula(subject: &str) -> &'static str")).expect("synth");
    assert!(made.body.contains("return \"are\";"), "{}", made.body);
    assert!(!made.body.contains("else"), "{}", made.body);
    assert_eq!(explain_function(&made.source).expect("re-read"), sentence);
}

#[test]
fn a_guarded_return_before_a_value_chain_keeps_its_form() {
    // `if lo > hi { return Err(..); } if lo == hi { .. } else { .. }`: the
    // first clause is an early return, not an arm of the value chain.
    let sentence = r#"`interval` when `lo > hi`, returns `Err(SpecError::InvalidInterval { lo: format_exact(&lo), hi: format_exact(&hi), })`; returns `Ok(Self::Exact(lo))` when `lo == hi`; otherwise `Ok(Self::Interval { lo, hi })`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
    assert_eq!(kinds.first().copied(), Some("guard"), "{kinds:?}");
}

#[test]
fn a_nested_loop_keeps_its_scope_and_round_trips() {
    // A second control block in a loop body is not a sibling clause: the
    // reader states the bracket and the writer rebuilds the nesting.
    let source = r#"fn preview(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for step in &self.steps {
            lines.push(step.title.clone());
            for line in step.preview().into_iter().skip(1) {
                lines.push(format!("  {line}"));
            }
        }
        lines
    }"#;
    let sentence = explain_function(source).expect("explain");
    assert!(
        sentence.contains("for each `step` in `&self.steps` [appends")
            && sentence.contains("for each `line` in `step.preview()"),
        "{sentence}"
    );
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn preview(&self) -> Vec<String>")).expect("synth");
    let inner = made
        .body
        .find("for step in &self.steps {")
        .expect("outer loop");
    let nested = made
        .body
        .find("for line in step.preview()")
        .expect("inner loop");
    let close = made.body.rfind('}').expect("close");
    assert!(inner < nested && nested < close, "{}", made.body);
    assert_eq!(explain_function(&made.source).expect("re-read"), sentence);
}

#[test]
fn a_guarded_sum_sentence_closes() {
    let source = "fn positive_total(values: &[i64]) -> i64 { let mut total = 0; for value in values { if *value > 0 { total += *value; } } total }";
    let sentence = explain_function(source).expect("explain");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn positive_total(values: &[i64]) -> i64")).expect("synth");
    let back = explain_function(&made.source).expect("re-read");
    assert_eq!(back, sentence, "body: {}", made.body);
}

#[test]
fn a_guard_with_a_nested_loop_keeps_its_scope() {
    // `if let Some(s) = ... { out.push(..); for item in .. { .. } }`: spliced
    // flat, the loop escapes the guard. The reader brackets the guard body.
    let source = r#"fn collect(support: &Support) -> Vec<i64> {
    let mut out = Vec::new();
    if let Some(s) = support.first() {
        out.push(s.value);
        for item in &s.items {
            if !out.contains(item) {
                out.push(*item);
            }
        }
    }
    out
}"#;
    let sentence = explain_function(source).expect("explain");
    assert!(
        sentence.contains("if let") || sentence.contains("let Some"),
        "{sentence}"
    );
    let open = sentence.find('[').expect("guard bracket");
    let loop_at = sentence.find("for item").expect("loop text");
    let close = sentence.rfind(']').expect("guard close");
    assert!(
        open < loop_at && loop_at < close,
        "the loop stays inside the guard bracket: {sentence}"
    );
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(&spec, Some("fn collect(support: &Support) -> Vec<i64>")).expect("synth");
    let inner = made.body.find("for item in &s.items").expect("inner loop");
    let close = made.body.rfind('}').expect("close");
    // The loop is inside the guard's block: the guard opens before it and
    // closes after it.
    let guard = made.body.find("if let Some(s)").expect("guard");
    assert!(guard < inner && inner < close, "{}", made.body);
}

#[test]
fn an_else_body_with_a_loop_keeps_its_trailing_clause() {
    // `else { for … { … } out.push_str(..); }`: spliced flat, the trailing
    // statement escapes the else. The reader brackets the else body.
    let source = r#"fn branch_loop(x: i64) -> String {
    let mut out = String::new();
    if x > 0 {
        out.push('a');
    } else {
        for v in 0..x {
            out.push('b');
        }
        out.push_str("c");
    }
    out
}"#;
    let sentence = explain_function(source).expect("explain");
    assert!(
        sentence.contains("otherwise [for each"),
        "the else body is bracketed: {sentence}"
    );
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(&spec, Some("fn branch_loop(x: i64) -> String")).expect("synth");
    let flat: String = made.body.split_whitespace().collect();
    assert!(
        flat.contains("out.push('b');}out.push_str(\"c\");}"),
        "the trailing statement stays in the else: {}",
        made.body
    );
}

#[test]
fn a_tail_after_an_early_return_is_the_value() {
    // `if c { return 1; } if c { 2 } else { 3 }`: the final if is the value,
    // so the writer must not append a semicolon after it.
    let source = r#"fn f(x: bool) -> i64 {
    if x { return 1; }
    if x { 2 } else { 3 }
}"#;
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.ends_with("`."), "{sentence}");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(&spec, Some("fn f(x: bool) -> i64")).expect("synth");
    let flat: String = made.body.split_whitespace().collect();
    assert!(
        flat.ends_with("else{3}"),
        "the final if is the value: {}",
        made.body
    );
}

#[test]
fn a_match_arm_value_keeps_its_form() {
    // An arm block whose last statement is unterminated is the arm's value:
    // no `return`, no `;`. A terminated arm stays a statement.
    let source = r#"fn report(x: bool) -> i64 {
    match x {
        true => {
            println!("a");
        }
        false => {
            println!("b")
        }
    }
    0
}"#;
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("tail `println!(\"b\")`"), "{sentence}");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(&spec, Some("fn report(x: bool) -> i64")).expect("synth");
    let flat: String = made.body.split_whitespace().collect();
    assert!(
        flat.contains("println!(\"b\")}") || flat.contains("println!(\"b\")"),
        "{}",
        made.body
    );
    assert!(
        !flat.contains("println!(\"b\");"),
        "the arm value has no semicolon: {}",
        made.body
    );
}

#[test]
fn a_copied_filter_keeps_its_copied_form() {
    // The chain wrote `.copied()`: the sentence says so and the writer keeps
    // it instead of deriving the copy form from the element type.
    let source = r#"fn meaningful<'a>(words: &[&'a str]) -> Vec<&'a str> {
    words
        .iter()
        .copied()
        .filter(|word| !FILLER.contains(word))
        .collect()
}"#;
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("keeps each copied `word`"), "{sentence}");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(
        &spec,
        Some("fn meaningful<'a>(words: &[&'a str]) -> Vec<&'a str>"),
    )
    .expect("synth");
    assert!(made.body.contains(".copied()"), "{}", made.body);
    assert!(made.body.contains(".filter(|word|"), "{}", made.body);
}

#[test]
fn a_cloned_filter_keeps_its_cloned_form() {
    // `.filter(…).cloned().collect()` is the owned-element form: the sentence
    // states `cloned` and the writer puts the adapter after the filter, not a
    // `.copied()` before it.
    let source = "fn pinned(notes: &[Note]) -> Vec<Note> { notes.iter().filter(|note| note.pinned).cloned().collect() }";
    let sentence = explain_function(source).expect("explain");
    assert!(
        sentence.contains("keeps each cloned `note` in `notes` when `note.pinned`"),
        "{sentence}"
    );
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(&spec, Some("fn pinned(notes: &[Note]) -> Vec<Note>")).expect("synth");
    assert_eq!(
        made.body,
        "notes.iter().filter(|note| note.pinned).cloned().collect()"
    );
}

#[test]
fn a_nested_loop_step_is_not_the_blocks_value() {
    // The else body's last clause is the loop; `final_value` must not split at
    // a `; ` inside the loop's bracket and turn its step into a return.
    let source = r#"fn summary(&self) -> String {
    let mut out = String::new();
    if self.findings.is_empty() {
        out.push_str("none\n");
    } else {
        out.push_str("some\n");
        for w in &self.findings {
            let loc = w.page;
            out.push_str(&format!("  {loc} {}\n", w.kind));
        }
    }
    out
}"#;
    let sentence = explain_function(source).expect("explain");
    assert!(
        sentence.contains(
            "for each w in `&self.findings` [binds `loc` to `w.page`; then `out.push_str"
        ),
        "{sentence}"
    );
    assert!(!sentence.contains("; returns `out.push_str"), "{sentence}");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(&spec, Some("fn summary(&self) -> String")).expect("synth");
    let flat = |text: &str| text.split_whitespace().collect::<String>();
    assert_eq!(
        flat(&made.body),
        flat(&source[source.find('{').unwrap() + 1..source.rfind('}').unwrap()])
    );
}

#[test]
fn a_loop_keeps_the_iterator_the_source_wrote() {
    // The sentence carries `for each x in <iter>`; the writer must not add
    // `.iter()` to a plain `for x in xs`, nor drop one the source wrote.
    for iter in ["entries", "entries.iter()"] {
        let source = format!(
            "fn f(entries: &[E]) -> i64 {{\n    let mut sum = 0;\n    for entry in {iter} {{\n        sum += entry.amount;\n    }}\n    sum\n}}"
        );
        let sentence = explain_function(&source).expect("explain");
        let spec = project_prose("test", &sentence).expect("project");
        let made = synth_with(&spec, Some("fn f(entries: &[E]) -> i64")).expect("synth");
        assert!(
            made.body.contains(&format!("for entry in {iter} {{")),
            "the iterator form is the sentence's: {}\n{sentence}",
            made.body
        );
    }
}

#[test]
fn an_early_return_branch_keeps_its_scope() {
    // `action_verb`: an if-block whose body is a bind run and a return. The
    // branch must be bracketed (a `return` closes it), and the fall-through
    // bind and value must stay outside it.
    let source = "fn action_verb(relation: &str, positive: bool) -> Result<String, String> {\n    if let Some((verb, object)) = relation.split_once(' ') {\n        let cue = match verb {\n            \"evict\" => \"evicts\",\n            \"report\" => \"reports\",\n            other => return Err(format!(\"no prose cue for action `{other}`\")),\n        };\n        return Ok(format!(\"{cue} the {object}\"));\n    }\n    let cue = match (relation, positive) {\n        (\"skip\", true) => \"skip\",\n        (\"open\", true) => \"opens\",\n        (\"open\", false) => \"closes\",\n        (\"run\", true) => \"starts\",\n        (\"run\", false) => \"stops\",\n        (\"on\", true) => \"is on\",\n        (\"on\", false) => \"is off\",\n        (other, _) => return Err(format!(\"no prose cue for action `{other}`\")),\n    };\n    Ok(cue.to_string())\n}\n";
    let sentence = explain_function(source).expect("explain");
    // A bracketed arm joins with a space, not a comma: `when c [ … ]`.
    assert!(sentence.contains(" [binds `cue`"), "{sentence}");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(
        &spec,
        Some("fn action_verb(relation: &str, positive: bool) -> Result<String, String>"),
    )
    .expect("synth");
    let flat = |text: &str| text.split_whitespace().collect::<String>();
    assert_eq!(
        flat(&made.body),
        flat(&source[source.find('{').unwrap() + 1..source.rfind('}').unwrap()])
    );
}

#[test]
fn an_option_map_tail_is_the_receivers_own_chain() {
    // An `Option` is a value, not a slice: no `.iter()` head, no `.collect()`
    // tail, and no derived test (the corpus inputs are slices).
    let source = "pub fn stringify_first(x: Option<i64>) -> Option<String> {\n    x.map(|v| v.to_string())\n}";
    let sentence = explain_function(source).expect("explain");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(
        &spec,
        Some("pub fn stringify_first(x: Option<i64>) -> Option<String>"),
    )
    .expect("synth");
    assert_eq!(made.body, "x.map(|v| v.to_string())");
    assert!(!made.source.contains("#[cfg(test)]"), "{}", made.source);
}

#[test]
fn an_option_filter_keeps_the_sources_binder_and_deref() {
    // `Option::filter` passes `&T`, so the source's `*v` stays. The sentence's
    // threshold states the binder (`when v > 0`); the writer must not rename
    // it to its derived default.
    let source = "pub fn positive(x: Option<i64>) -> Option<i64> {\n    x.filter(|v| *v > 0)\n}";
    let sentence = explain_function(source).expect("explain");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(
        &spec,
        Some("pub fn positive(x: Option<i64>) -> Option<i64>"),
    )
    .expect("synth");
    assert_eq!(made.body, "x.filter(|v| *v > 0)");
}

#[test]
fn a_fallible_collection_tail_collects_a_result() {
    // `Result<Vec<T>, E>` collects a `Result` per element; the declared return
    // fixes the collected type, so the source's plain `.collect()` is kept.
    let source = "pub fn parse_all(xs: &[&str]) -> Result<Vec<i64>, String> {\n    xs.iter().map(|x| x.parse::<i64>().map_err(|e| e.to_string())).collect()\n}";
    let sentence = explain_function(source).expect("explain");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(
        &spec,
        Some("pub fn parse_all(xs: &[&str]) -> Result<Vec<i64>, String>"),
    )
    .expect("synth");
    assert_eq!(
        made.body,
        "xs.iter().map(|x| x.parse::<i64>().map_err(|e| e.to_string())).collect()"
    );
}

#[test]
fn a_fallible_collection_needs_a_map() {
    // A filter alone cannot produce a `Result` per element: refuse by name
    // instead of a `collect()` the compiler would reject.
    let spec = project_prose("body", "keeps the xs when x > 0.").expect("project");
    let refused = synth_with(
        &spec,
        Some("pub fn f(xs: &[i64]) -> Result<Vec<i64>, String>"),
    )
    .expect_err("a filter is not a fallible collection");
    assert!(refused.contains("needs a map"), "{refused}");
}

#[test]
fn a_lazy_iterator_tail_is_the_chain_itself() {
    // `impl Iterator<Item = T>` is the chain, not a collected value; the
    // element and `.copied()` come from the declared type's `Item`.
    let source = "pub fn evens<'a>(values: &'a [i64]) -> impl Iterator<Item = i64> + 'a {\n    values.iter().copied().filter(|v| v % 2 == 0)\n}";
    let sentence = explain_function(source).expect("explain");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(
        &spec,
        Some("pub fn evens<'a>(values: &'a [i64]) -> impl Iterator<Item = i64> + 'a"),
    )
    .expect("synth");
    assert_eq!(made.body, "values.iter().copied().filter(|v| v % 2 == 0)");
    assert!(!made.source.contains("#[cfg(test)]"), "{}", made.source);
}

#[test]
fn a_terminated_return_is_a_statement_not_the_value_tail() {
    // The source's `;` decides: `return a;` is a step; only an unterminated
    // tail expression is the body's value.
    for (source, signature, sentence, body) in [
        (
            "pub fn j(a: usize) -> usize {\n    return a;\n}",
            "pub fn j(a: usize) -> usize",
            "then `return a`",
            "return a;",
        ),
        (
            "pub fn k(a: usize) -> usize {\n    let _ = a;\n    return a;\n}",
            "pub fn k(a: usize) -> usize",
            "binds _ to a; then `return a`",
            "let _ = a;\nreturn a;",
        ),
        (
            "pub fn unit(a: usize) {\n    let _ = a;\n    return;\n}",
            "pub fn unit(a: usize)",
            "binds _ to a; then `return`",
            "let _ = a;\nreturn;",
        ),
    ] {
        let explained = explain_function(source).expect("explain");
        assert!(explained.contains(sentence), "{explained}");
        let spec = project_prose("test", &explained).expect("project");
        let made = synth_with(&spec, Some(signature)).expect("synth");
        assert_eq!(made.body, body);
    }
}

#[test]
fn a_body_that_is_one_expression_is_still_the_value_tail() {
    let source = "pub fn a(x: usize) -> usize {\n    x\n}";
    let sentence = explain_function(source).expect("explain");
    let spec = project_prose("test", &sentence).expect("project");
    let made = synth_with(&spec, Some("pub fn a(x: usize) -> usize")).expect("synth");
    assert_eq!(made.body, "x");
}

#[test]
fn a_binding_before_a_whole_body_loop_is_not_swallowed() {
    // The loop is the last statement, so its clause is the body's head. The
    // binding before it is still a clause of the same body: dropping it read
    // `let a = 1; for i in 0..10 {}` as "for each i …, does nothing".
    let source = "fn count(n: u32) {\n    let a = 1;\n    for i in 0..n {\n    }\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("binds a to `1`"), "{sentence}");
    assert!(sentence.contains("for i in 0..n"), "{sentence}");
    let source = "fn total(n: u32) -> u32 {\n    let a = 1;\n    for i in 0..n {\n        let x = f(i);\n        let _ = x;\n    }\n    a\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("binds a to `1`"), "{sentence}");
    assert!(sentence.contains("for each"), "{sentence}");
}

#[test]
fn the_two_else_spellings_keep_their_form() {
    // `else if c { … }` and `else { if c { … } }` are one meaning, two forms.
    // The writer spells the source's: smallvec's `shrink_to_fit` writes
    // `else if`, and the arm's body is an `unsafe` block (a composed clause).
    let flattened = "fn shrink_like(&mut self, len: usize) {\n    if self.inline >= len {\n        unsafe {\n            self.capacity = len;\n        }\n    } else if self.capacity > len {\n        self.grow(len);\n    }\n}";
    let sentence = explain_function(flattened).expect("explain");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn shrink_like(&mut self, len: usize)")).expect("synth");
    assert!(
        made.body.contains("} else if self.capacity > len {"),
        "{}",
        made.body
    );
    assert!(!made.body.contains("else {\n        if "), "{}", made.body);

    // The other form: a braced `else` holds a nested `if`/`else`. It must not
    // be collapsed into a chain.
    let braced = "fn take(iter: &mut I, out: &mut Vec<u8>) {\n    for _ in 0..2 {\n        if flag() {\n            out.push(1);\n        } else {\n            if let Some(pos) = iter.next_back() {\n                out.push(pos);\n            } else {\n                break;\n            }\n        }\n    }\n}";
    let sentence = explain_function(braced).expect("explain");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn take(iter: &mut I, out: &mut Vec<u8>)")).expect("synth");
    eprintln!(
        "MADE:
{}",
        made.source
    );
    assert!(made.body.contains("} else {\n        if "), "{}", made.body);
    assert!(!made.body.contains("} else if "), "{}", made.body);
}

#[test]
fn a_value_with_an_array_length_is_one_binding() {
    // `SmallVec::<[i32; 987]>::default()` carries a `; ` inside its brackets.
    // It is data, not a clause separator: a lone binding with such a value is
    // still one binding, and projected as such.
    for sentence in [
        "`f` binds `_v` to `SmallVec::<[i32; 987]>::default()`.",
        "`f` binds `_v: SmallVec<[u8; 1]>` to `smallvec![]`.",
    ] {
        let spec = project_prose("test", sentence).expect("spec");
        assert_eq!(spec.effects.len(), 1, "{sentence}");
        assert_eq!(spec.effects[0].kind, "bind", "{sentence}");
    }
}

#[test]
fn a_chain_arm_that_is_a_run_is_a_block() {
    // Each arm of this chain is two statements. The flat chain form has one
    // clause per arm, so a run is bracketed: `when c [ … ]; otherwise [ … ]`.
    let source = "fn add(bucket: usize, byte: u8) {\n    let lo = usize::from(byte);\n    if bucket < 8 {\n        mask[lo] |= 1 << bucket;\n        other[lo] |= 1 << bucket;\n    } else {\n        mask[lo] |= 1 << (bucket % 8);\n        other[lo] |= 1 << (bucket % 8);\n    }\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("]; otherwise ["), "{sentence}");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn add(bucket: usize, byte: u8)")).expect("synth");
    assert!(made.body.contains("} else {"), "{}", made.body);
}

#[test]
fn an_empty_loop_body_is_a_loop_not_nothing() {
    // `for x in xs {}` iterates and does nothing. The sentence states the
    // loop, not an empty body, and the writer keeps the loop.
    let source = "fn drop_all(xs: &[u8]) {\n    for x in xs {\n    }\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("for each"), "{sentence}");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn drop_all(xs: &[u8])")).expect("synth");
    // The writer states the empty block; the comparison form ignores layout.
    assert!(
        made.body.contains("for x in xs") && made.body.contains('{'),
        "{}",
        made.body
    );
}

#[test]
fn an_else_if_chain_with_a_run_arm_is_one_chain() {
    // The first arm returns, the second is a run of bindings. The chain is one
    // clause list (`when …; else when …`), and a run arm is one bracket joined
    // with `; `, so the writer spells `else if` and no arm leaks a backtick.
    let source = "fn c(x: u32) {\n    if x == 0 {\n        return;\n    } else if x == 1 {\n        let y = 2;\n        let _ = y;\n    }\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("; else when "), "{sentence}");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn c(x: u32)")).expect("synth");
    assert!(made.body.contains("} else if x == 1 {"), "{}", made.body);
}

#[test]
fn a_binding_inside_a_guard_keeps_its_guard() {
    // `if c { let x = f(); }` is a guarded binding, not an unguarded one. The
    // arm is bracketed, and the writer keeps the `if` (base64
    // `EncoderWriter::drop` lost it).
    let source = "fn f(p: &S) {\n    if !p.ready {\n        let _ = p.go();\n    }\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("when `!p.ready` ["), "{sentence}");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn f(p: &S)")).expect("synth");
    assert!(made.body.contains("if !p.ready {"), "{}", made.body);
    assert!(made.body.contains("let _ = p.go()"), "{}", made.body);
}

#[test]
fn a_guard_arm_that_is_a_run_keeps_its_scope() {
    // The arm carries a block statement; the `; ` after the first clause would
    // end the guard and the rest would run unconditionally. The arm brackets.
    let source = "fn f(c: bool, out: &mut Vec<u32>) {\n    if c {\n        out.reserve_exact(1);\n        unsafe { out.push(2) }\n        return;\n    }\n    out.push(3);\n}";
    let sentence = explain_function(source).expect("explain");
    // The arm is bracketed: a flat `when c, then X; then Y` would end the
    // guard at the first `; `.
    assert!(
        sentence.contains("[then `out.reserve_exact(1)`"),
        "{sentence}"
    );
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn f(c: bool, out: &mut Vec<u32>)")).expect("synth");
    assert!(made.body.contains("if c {"), "{}", made.body);
    assert!(made.body.contains("out.push(3)"), "{}", made.body);
}

#[test]
fn a_map_value_that_reads_a_field_does_not_copy() {
    // `values.iter().map(|v| v.id)` borrows each element; the writer must not
    // insert `.copied()` that neither the source nor the sentence carries.
    let source =
        "fn ids(values: &[Tracked]) -> Vec<usize> { values.iter().map(|v| v.id).collect() }";
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("maps each"), "{sentence}");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn ids(values: &[Tracked]) -> Vec<usize>")).expect("synth");
    assert!(!made.body.contains(".copied()"), "{}", made.body);
    assert!(made.body.contains(".map(|v| v.id)"), "{}", made.body);
}

#[test]
fn a_terminated_call_with_a_block_argument_is_a_step() {
    // `drop(unsafe { own });` is a statement; phrasing it `returns` makes the
    // writer emit `return drop(…)`, which changes the control flow.
    let source = "fn rest(ok: bool, e: P) {\n    if ok {\n        let own = e;\n        drop(unsafe { own });\n    } else {\n        let own = e;\n        drop(unsafe { own });\n    }\n}";
    let sentence = explain_function(source).expect("explain");
    assert!(!sentence.contains("returns `drop("), "{sentence}");
    let spec = project_prose("test", &sentence).expect("spec");
    let made = synth_with(&spec, Some("fn rest(ok: bool, e: P)")).expect("synth");
    assert!(!made.body.contains("return drop("), "{}", made.body);
    assert!(made.body.contains("drop(unsafe { own });"), "{}", made.body);
}

#[test]
fn a_utf8_guard_arm_is_not_sliced_by_the_else_offset() {
    // The else block's `open`/`close` shadowed the if block's, so the then
    // body was sliced from `rest` with the else's offsets. A multibyte
    // character at that offset is not a char boundary: the cockpit report
    // panicked on a Chinese string. The then arm is its own slice.
    let source = r#"fn notice(ok: bool) -> String {
    let mut out = String::new();
    if ok {
        out.push_str("无法关闭 实例进程，请手动关闭后重试");
    } else {
        out.push_str("ok");
    }
    out
}"#;
    let sentence = explain_function(source).expect("explain");
    assert!(sentence.contains("无法关闭"), "{sentence}");
}
