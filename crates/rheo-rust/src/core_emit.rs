//! The Rust expression writer: the extracted `CoreIR` term to source.
//!
//! The engine builds and proves the term; this adapter owns the spelling.
//! The writer is the inverse of `core_ast::expression_body` for the simple
//! binder the `Body::ArgMin` contract can spell. An operation it does not
//! know refuses by name.

use rheo_reason::adapter::{Atom, CoreIR, CoreNode};

/// The `sort_then_first` law's expression:
/// `App("argmin", [Place(collection), Lit(key)])` ->
/// `collection.iter().min_by_key(key)`.
///
/// The key is emitted verbatim: the e-graph term carries the site's closure,
/// so the writer never reconstructs a pattern the term did not state.
pub fn argmin(term: &CoreIR) -> Result<String, String> {
    let CoreNode::App { op, args } = &term.node else {
        return Err("not an application".to_string());
    };
    if op != "argmin" || args.len() != 2 {
        return Err(format!("`{op}` is not the argmin writer"));
    }
    let CoreNode::Atom(Atom::Place(collection)) = &args[0].node else {
        return Err("the argmin source is not a place".to_string());
    };
    let CoreNode::Atom(Atom::Lit(key)) = &args[1].node else {
        return Err("the argmin key is not a literal".to_string());
    };
    Ok(format!("{collection}.iter().min_by_key({key})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::adapter::Body;

    fn term(collection: &str, key: &str) -> CoreIR {
        rheo_reason::egraph::sort_then_first_terms(collection, key).1
    }

    #[test]
    fn the_argmin_term_is_the_source_expression() {
        // The site's own term, not a copied spelling: the proof and the writer
        // share one constructor.
        assert_eq!(
            argmin(&term("candidates", "|x| x.score")).expect("writer"),
            "candidates.iter().min_by_key(|x| x.score)"
        );
        let other = CoreIR::app("fused", vec![CoreIR::place("xs")]);
        assert!(argmin(&other).is_err());
    }

    #[test]
    fn the_written_expression_reads_back_to_the_same_body() {
        use rheo_reason::adapter::{ArgTarget, KeyOrder, NoWinner, Tie};
        let spelled = argmin(&term("candidates", "|x| x.score")).expect("writer");
        let read = crate::core_ast::expression_body(&spelled).expect("read");
        match read {
            Body::ArgMin {
                transform,
                key,
                target,
                tie,
                order,
                no_winner,
            } => {
                assert_eq!(transform.collection, "candidates");
                assert_eq!(key, ("x".to_string(), "x.score".to_string()));
                assert_eq!(target, ArgTarget::Element);
                assert_eq!(tie, Tie::First);
                assert_eq!(order, KeyOrder::Total);
                assert_eq!(no_winner, NoWinner::Partial);
            }
            other => panic!("not an argmin: {other:?}"),
        }
    }

    #[test]
    fn a_tuple_key_is_spelled_verbatim_and_refused_as_a_body() {
        // The real fixture's key destructures the item. The term states it, so
        // the writer emits it; `Body::ArgMin` cannot spell it back, so the lens
        // refuses rather than flattening the pattern.
        let spelled = argmin(&term("candidates", "|(_, length)| *length")).expect("writer");
        assert_eq!(
            spelled,
            "candidates.iter().min_by_key(|(_, length)| *length)"
        );
        assert!(crate::core_ast::expression_body(&spelled).is_err());
    }
}
