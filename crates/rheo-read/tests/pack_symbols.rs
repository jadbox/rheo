//! S3.1: a pack binding names a real code symbol.

use rheo_reason::domain_pack::{Binding, DomainPack, PackParts};

fn pack() -> DomainPack {
    DomainPack::compile_parts(
        "rust-lex",
        &PackParts {
            bindings: &[Binding {
                prose: "identifier".to_string(),
                symbol: "is_ident".to_string(),
                span: "pack:symbols:1".to_string(),
            }],
            ..PackParts::default()
        },
    )
    .expect("the symbol pack")
}

#[test]
fn a_prose_term_names_the_real_predicate() {
    let pack = pack();
    let symbol = pack
        .resolve_symbol("identifier")
        .expect("the prose term is bound");
    assert_eq!(symbol, "is_ident");
    // The symbol names the engine's actual predicate, not a spelling: the
    // function behind the binding accepts x and refuses x-y.
    assert!(rheo_reason::translator::is_ident("x"));
    assert!(!rheo_reason::translator::is_ident("x-y"));
    assert_eq!(pack.resolve_symbol("unknown"), None);
    assert!(pack.check());
    assert_eq!(
        DomainPack::parse(&pack.to_text()).expect("round trip"),
        pack
    );
}
