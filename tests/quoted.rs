//! Quoted constants with escapes: parsing, canonical keys, aliases, and `.rheom`.

use rheo_reason::rheom::verify_certificate;
use rheo_reason::{Answer, GroundAtom, Knowledge, evaluate, parse_program};

const VALID: &str = include_str!("gold/quoted-valid.rhl");
const UNTERMINATED: &str = include_str!("gold/quoted-unterminated.rhl");
const ESCAPE: &str = include_str!("gold/quoted-escape.rhl");
const EMPTY: &str = include_str!("gold/quoted-empty.rhl");

fn atom(pred: &str, args: &[&str]) -> GroundAtom {
    GroundAtom::new(pred, args.iter().map(|arg| arg.to_string()).collect())
}

#[test]
fn quoted_constants_parse_escape_and_round_trip() {
    let knowledge = evaluate(&parse_program(VALID).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&atom("lives", &["Ada Lovelace", "New York"])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("known", &["Ada Lovelace"])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("lives", &["back\\slash", "quote\"inside"])),
        Answer::Proven { .. }
    ));

    let key = atom("lives", &["back\\slash", "quote\"inside"]).key();
    assert_eq!(key, "lives(\"back\\\\slash\",\"quote\\\"inside\")", "{key}");

    let encoded = knowledge.to_rheom().unwrap();
    let decoded = Knowledge::from_rheom(&encoded).unwrap();
    verify_certificate(&decoded).unwrap();
    assert_eq!(decoded.state_hash(), knowledge.state_hash());
    assert_eq!(decoded.pointwise_hash(), knowledge.pointwise_hash());
    assert_eq!(decoded.proof_hash(), knowledge.proof_hash());

    // A quoted alias term is one term even when it contains a space.
    let aliased = r#"
        sort person.
        pred p(person).
        fact @src("a") p("Ada Lovelace").
        fact @src("b") p("Ada L.").
        alias @src("alias") "Ada Lovelace" "Ada L.".
        query p("Ada L.").
    "#;
    let knowledge = evaluate(&parse_program(aliased).unwrap()).unwrap();
    assert_eq!(knowledge.stats.merged_terms, 1);
    assert!(matches!(
        knowledge.answer(&atom("p", &["Ada Lovelace"])),
        Answer::Proven { .. }
    ));
    let encoded = knowledge.to_rheom().unwrap();
    let decoded = Knowledge::from_rheom(&encoded).unwrap();
    verify_certificate(&decoded).unwrap();
    assert_eq!(decoded.proof_hash(), knowledge.proof_hash());

    for fixture in [UNTERMINATED, ESCAPE, EMPTY] {
        let error = parse_program(fixture).unwrap_err().to_string();
        assert!(
            error.contains("unterminated quoted constant")
                || error.contains("invalid escape")
                || error.contains("quoted constant is empty"),
            "{error}"
        );
    }
}
