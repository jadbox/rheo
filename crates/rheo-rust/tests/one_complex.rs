//! S0.2 first slice: one `Complex` holds a real Rust body and a prose claim.
//!
//! The code projection is the adapter's reading of a real function; the prose
//! projection is a claim and a definitional chain. One `.rhl` pack joins them,
//! and the sorts keep the two domains apart.

use rheo_reason::adapter::project_prose;
use rheo_reason::project_complex::ComplexProgram;
use rheo_reason::spec::{project_claim, project_state_claim};
use rheo_reason::{Answer, GroundAtom};

fn atom(pred: &str, args: &[&str]) -> GroundAtom {
    GroundAtom::new(pred, args.iter().map(|arg| arg.to_string()).collect())
}

#[test]
fn one_complex_holds_a_real_body_and_a_claim() {
    let source = "pub fn first(x: &[i32]) -> Option<i32> {\n    if x.is_empty() {\n        return None;\n    }\n    x.first().copied()\n}\n";
    let explained = rheo_rust::code_prose::explain_function(source).expect("explain");
    let body = project_prose("body", &explained).expect("body spec");
    let claim = project_state_claim("claim", "returns `None` when `x` is empty").expect("claim");

    let mut program = ComplexProgram::new();
    assert!(
        program.add_contract("doc:whitepaper:1", &claim, "src:lib.rs:first", &body) >= 2,
        "the claim and the body each state a guarded law"
    );

    let is = |word: &str| word == "is";
    let noun = |word: &str| matches!(word, "mammal" | "animal");
    let dog = project_claim("doc:2", "A dog is a mammal.", 2, &is).expect("dog");
    let mammal = project_claim("doc:3", "A mammal is an animal.", 3, &is).expect("mammal");
    assert!(program.add_definition("doc:2", &dog, &noun));
    assert!(program.add_definition("doc:3", &mammal, &noun));

    eprintln!("{}", program.program());
    let knowledge = program.evaluate().expect("one complex");
    assert!(
        matches!(
            knowledge.answer(&atom(
                "supported",
                &["doc:whitepaper:1", "src:lib.rs:first", "xempty", "None"],
            )),
            Answer::Proven { .. }
        ),
        "the claim and the body are one contract"
    );
    assert!(
        matches!(
            knowledge.answer(&atom("is_a", &["dog", "animal"])),
            Answer::Proven { .. }
        ),
        "the definitional chain is stated and derived"
    );
    // The sorts and predicates keep the domains apart: an entity is not a body.
    assert!(matches!(
        knowledge.answer(&atom(
            "supported",
            &["doc:whitepaper:1", "animal", "xempty", "None"],
        )),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("is_a", &["src:lib.rs:first", "animal"])),
        Answer::Unknown { .. }
    ));
}
