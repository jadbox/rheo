//! The composed-dispatch law, promoted from census to engine API (2026-12-08).
//!
//! A two-arm body (`if C { A } else { B }` with simple arms) is explained,
//! projected to a `Spec`, synthesized back with its own signature, and the
//! emitted body is explained again. The verdict is the round-trip: the same
//! law must be stated on both sides. The oracle is the read-back, a mutant
//! (a changed arm) must change the key, and a body without both arms refuses
//! by name.

use rheo_reason::spec::Spec;

/// The read-back verdict for one dispatch body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchVerdict {
    /// The explained sentence the body states.
    pub sentence: String,
    /// The sentence the emitted body states when explained again.
    pub read_back: String,
    /// Whether the two are the same law.
    pub holds: bool,
}

/// Explain → project → synthesize → explain again. A body that does not state
/// both arms refuses by name (`Err`), never by a false verdict.
pub fn dispatch_round_trip(source: &str, name: &str) -> Result<DispatchVerdict, String> {
    let slice = rheo_reason::code_source::function_slice(source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let sentence = crate::code_prose::explain_function(slice)?;
    if !states_two_arms(&sentence) {
        return Err(format!(
            "`{name}` is not a two-arm dispatch: {sentence}"
        ));
    }
    let spec: Spec = rheo_reason::spec::project_prose("body", &sentence)
        .map_err(|error| format!("`{name}` does not project: {error}"))?;
    let signature = rheo_reason::adapter::declared_signature(slice);
    let made = crate::spec_rust::synth_with(&spec, signature.as_deref())
        .map_err(|error| format!("`{name}` does not synthesize: {error}"))?;
    let read_back = crate::code_prose::explain_function(&made.source)?;
    Ok(DispatchVerdict {
        holds: sentence.trim() == read_back.trim(),
        sentence,
        read_back,
    })
}

/// Exactly one `when` and one `otherwise`, with simple arms — the shape the
/// synthesizer states as a dispatch.
fn states_two_arms(sentence: &str) -> bool {
    if sentence.matches(" when ").count() != 1 || sentence.matches("otherwise").count() != 1 {
        return false;
    }
    let simple = |arm: &str| {
        !arm.is_empty()
            && arm.len() < 200
            && !arm.contains(';')
            && !arm.contains('[')
            && !arm.contains(']')
            && !arm.contains(" then ")
    };
    let then = sentence
        .split(" returns ")
        .nth(1)
        .and_then(|rest| rest.split(" when ").next())
        .map(|arm| arm.trim().trim_matches('`'))
        .unwrap_or_default();
    let otherwise = sentence
        .split("otherwise")
        .nth(1)
        .map(|arm| arm.trim().trim_end_matches('.').trim().trim_matches('`'))
        .unwrap_or_default();
    simple(then) && simple(otherwise)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPATCH: &str = "pub fn pick(x: i32) -> i32 {\n    if x > 0 {\n        1\n    } else {\n        2\n    }\n}\n";

    #[test]
    fn a_two_arm_body_round_trips() {
        let verdict = dispatch_round_trip(DISPATCH, "pick").expect("dispatch");
        assert!(verdict.holds, "{verdict:?}");
        assert!(verdict.sentence.contains("otherwise"), "{verdict:?}");
    }

    #[test]
    fn a_changed_arm_changes_the_law() {
        let original = dispatch_round_trip(DISPATCH, "pick").expect("dispatch");
        let mutant = DISPATCH.replace("        2\n", "        3\n");
        let verdict = dispatch_round_trip(&mutant, "pick").expect("dispatch");
        // The mutant must state a different law, not merely round-trip.
        assert_ne!(
            verdict.sentence, original.sentence,
            "a changed arm must change the stated law"
        );
        assert!(
            verdict.sentence.contains("`3`") && !verdict.sentence.contains("`2`"),
            "{verdict:?}"
        );
        assert!(verdict.holds, "the mutant still round-trips its own law");
    }

    #[test]
    fn a_body_without_both_arms_refuses() {
        let single = "pub fn pick(x: i32) -> i32 {\\n    x + 1\\n}\\n";
        let error = dispatch_round_trip(single, "pick").expect_err("not a dispatch");
        assert!(error.contains("not a two-arm dispatch"), "{error}");
    }
}
