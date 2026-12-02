fn kinds(spec: &rheo_reason::spec::Spec) -> Vec<String> {
    spec.effects
        .iter()
        .map(|e| format!("{}|{}|{}|{}", e.kind, e.subject, e.relation, e.object))
        .collect()
}

#[test]
fn scratch() {
    for s in [
        "`doubled` binds `let t` to `0`; for each `v` in `vs`, adds `v` to `t`; returns `t * 2`.",
        "`doubled` binds `t` to `vs.reduce((a, b) => a + b, 0)`; returns `t * 2`.",
        "`scaled` binds `let t: number` to `0`; binds `let k: number` to `2`; for each `v` in `vs`, adds `v` to `t`; returns `t * k`.",
        "`scaled` binds `let k` to `2`; binds `t` to `vs.reduce((a, b) => a + b, 0)`; returns `t * k`.",
        "`scaled` binds `mut t` to `0`; binds `k` to `2`; for each `v` in `vs`, adds `v` to `t`; returns `t * k`.",
        "`scaled` binds `k` to `2`; binds `t` to `vs.iter().copied().sum::<i64>()`; returns `t * k`.",
    ] {
        match rheo_reason::spec::project_prose("x", s) {
            Ok(spec) => eprintln!("OK  {:?}\n    :: {}", kinds(&spec), &s[..s.len().min(70)]),
            Err(reason) => eprintln!("ERR {reason} :: {}", &s[..s.len().min(70)]),
        }
    }
}
