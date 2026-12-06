//! P3: Python has no statement terminator to invent. A body keeps its own
//! newline spelling and the writer adds no `;`.

const BUMP: &str = "def bump(xs):\n    n = 0\n    for x in xs:\n        n += x\n    print(n)\n";

#[test]
fn a_python_body_adds_no_terminator() {
    let sentence = rheo_py::explain_function(BUMP, "bump").expect("sentence");
    let spec = rheo_reason::spec::project_prose("body", &sentence).expect("spec");
    let made = rheo_py::synthesize_spec("bump", "xs", &spec).expect("emit");
    assert!(!made.body.contains(';'), "no `;` is added: {}", made.body);
    assert!(made.body.contains("n += x"), "{}", made.body);
}
