//! P3: a `let` with a braced struct-literal value keeps its `;`, and the next
//! statement stays separate. The binding is a statement, not the tail value:
//! `Page { parts }` is a value and a method chain, but the binding that carries
//! it ends at its own terminator.

fn round_trip(source: &str) -> String {
    let slice = rheo_reason::code_source::function_slice(source, "make").expect("slice");
    let explanation = rheo_rust::code_prose::explain_function(slice).expect("explain");
    let spec = rheo_reason::spec::project_prose("body", &explanation).expect("project");
    rheo_rust::synth_with(&spec, Some("fn make(parts: Vec<u8>) -> Page"))
        .expect("synth")
        .body
}

#[test]
fn a_braced_binding_keeps_its_terminator() {
    let shapes = [
        // The binding is followed by the tail value.
        "fn make(parts: Vec<u8>) -> Page {\n    let page = Page { parts };\n    page\n}\n",
        // The binding is followed by another statement.
        "fn make(parts: Vec<u8>) -> Page {\n    let page = Page { parts };\n    page.save();\n    page\n}\n",
        // The binding is followed by another binding.
        "fn make(parts: Vec<u8>) -> Page {\n    let page = Page { parts };\n    let other = page.clone();\n    other\n}\n",
    ];
    for source in shapes {
        let body = round_trip(source);
        assert!(
            body.contains("Page { parts };"),
            "the binding keeps its `;`: {body}"
        );
        let after = body
            .split_once("Page { parts };")
            .map(|(_, after)| after)
            .unwrap_or("");
        assert!(
            after.contains('\n'),
            "the next statement stays separate: {body}"
        );
    }
}
