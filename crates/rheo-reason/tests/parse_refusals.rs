//! One fixture for every parser/schema refusal path.

use rheo_reason::parse_program;

const SCHEMA_PRED: &str = include_str!("gold/schema-line-predicate.rhl");
const SCHEMA_SORT: &str = include_str!("gold/schema-line-sort.rhl");
const SCHEMA_ARITY: &str = include_str!("gold/schema-line-arity.rhl");
const SCHEMA_NEG: &str = include_str!("gold/schema-line-negation.rhl");
const SORT_CONSTANT: &str = include_str!("gold/sort-constant.rhl");
const SORT_VARIABLE: &str = include_str!("gold/sort-variable.rhl");
const ALIAS_SORT: &str = include_str!("gold/alias-cross-sort.rhl");
const QUOTED_UNTERMINATED: &str = include_str!("gold/quoted-unterminated.rhl");
const QUOTED_ESCAPE: &str = include_str!("gold/quoted-escape.rhl");
const QUOTED_EMPTY: &str = include_str!("gold/quoted-empty.rhl");

struct Case {
    name: &'static str,
    source: &'static str,
    line: usize,
    needle: &'static str,
}

const CASES: &[Case] = &[
    Case {
        name: "unknown directive",
        source: "mystery x.\n",
        line: 1,
        needle: "unknown directive `mystery`",
    },
    Case {
        name: "fact missing @src",
        source: "fact p(a).\n",
        line: 1,
        needle: "expected `@src(\"...\")`",
    },
    Case {
        name: "valid missing span",
        source: "valid p(a).\n",
        line: 1,
        needle: "expected `@src(...)` after the atom",
    },
    Case {
        name: "valid empty atom",
        source: "valid @src(\"a\") p(a) .. @src(\"b\").\n",
        line: 1,
        needle: "expected an atom before `@src`",
    },
    Case {
        name: "valid missing dots",
        source: "valid p(a) @src(\"a\") @src(\"b\").\n",
        line: 1,
        needle: "expected `..` between the two spans",
    },
    Case {
        name: "valid trailing text",
        source: "valid p(a) @src(\"a\") .. @src(\"b\") junk.\n",
        line: 1,
        needle: "trailing text after the `valid` clause",
    },
    Case {
        name: "valid inverted interval",
        source: "sort agent.\npred p(agent).\nfact @src(\"a\") p(a).\nfact @src(\"b\") p(b).\nvalid p(a) @src(\"b\") .. @src(\"a\").\n",
        line: 5,
        needle: "valid interval end must follow",
    },
    Case {
        name: "alias missing whitespace",
        source: "alias @src(\"x\") \"a\"b.\n",
        line: 1,
        needle: "expected whitespace between alias terms",
    },
    Case {
        name: "alias extra term",
        source: "alias @src(\"x\") a b c.\n",
        line: 1,
        needle: "expected two ground constants",
    },
    Case {
        name: "alias empty term",
        source: "alias @src(\"x\") \"\" b.\n",
        line: 1,
        needle: "alias term is empty",
    },
    Case {
        name: "alias missing term",
        source: "alias @src(\"x\") .\n",
        line: 1,
        needle: "expected an alias term",
    },
    Case {
        name: "alias non-ground term",
        source: "alias @src(\"x\") ?a b.\n",
        line: 1,
        needle: "alias terms must be ground constants",
    },
    Case {
        name: "rule missing arrow",
        source: "rule @src(\"x\") p(a) q(a).\n",
        line: 1,
        needle: "expected `:-` between head and body",
    },
    Case {
        name: "rule negative head",
        source: "rule @src(\"x\") !p(a) :- q(a).\n",
        line: 1,
        needle: "rule head must be positive",
    },
    Case {
        name: "rule empty body",
        source: "rule @src(\"x\") p(a) :- .\n",
        line: 1,
        needle: "rule body is empty",
    },
    Case {
        name: "rule empty head",
        source: "rule @src(\"x\") :- q(a).\n",
        line: 1,
        needle: "expected an atom",
    },
    Case {
        name: "bang without predicate",
        source: "fact @src(\"a\") !.\n",
        line: 1,
        needle: "expected a predicate after `!`",
    },
    Case {
        name: "empty argument",
        source: "fact @src(\"a\") p(a, ).\n",
        line: 1,
        needle: "empty argument",
    },
    Case {
        name: "quoted trailing text",
        source: "fact @src(\"a\") p(\"a\"x).\n",
        line: 1,
        needle: "trailing text after quoted constant",
    },
    Case {
        name: "quoted empty",
        source: "fact @src(\"a\") p(\"\").\n",
        line: 1,
        needle: "quoted constant is empty",
    },
    Case {
        name: "span not quoted",
        source: "valid p(a) @src(a) .. @src(\"b\").\n",
        line: 1,
        needle: "expected a quoted span",
    },
    Case {
        name: "span unterminated escape",
        source: "valid p(a) @src(\"a\\",
        line: 1,
        needle: "unterminated escape in span",
    },
    Case {
        name: "span invalid escape",
        source: "valid p(a) @src(\"a\\q\") .. @src(\"b\").\n",
        line: 1,
        needle: "invalid escape `\\q` in span",
    },
    Case {
        name: "span unterminated",
        source: "valid p(a) @src(\"a",
        line: 1,
        needle: "unterminated span",
    },
    Case {
        name: "span missing @src",
        source: "valid p(a) @src(\"a\") .. \"b\".\n",
        line: 1,
        needle: "expected `@src(\"...\")`",
    },
    Case {
        name: "span missing paren",
        source: "valid p(a) @src \"a\" .. @src(\"b\").\n",
        line: 1,
        needle: "expected `(` after @src",
    },
    Case {
        name: "span missing close paren",
        source: "valid p(a) @src(\"a\" .. @src(\"b\").\n",
        line: 1,
        needle: "expected `)` after the span",
    },
    Case {
        name: "predicate missing paren",
        source: "fact @src(\"a\") p a.\n",
        line: 1,
        needle: "expected `(` after the predicate name",
    },
    Case {
        name: "predicate missing close",
        source: "fact @src(\"a\") p(a.\n",
        line: 1,
        needle: "expected `)`",
    },
    Case {
        name: "predicate trailing paren text",
        source: "fact @src(\"a\") p(a)x.\n",
        line: 1,
        needle: "trailing text after `)`",
    },
    Case {
        name: "missing dot",
        source: "fact @src(\"a\") p(a)",
        line: 1,
        needle: "expected `.` at the end of the clause",
    },
    Case {
        name: "empty identifier",
        source: "pred (agent).\n",
        line: 1,
        needle: "expected an identifier",
    },
    Case {
        name: "invalid identifier",
        source: "pred 9p(agent).\n",
        line: 1,
        needle: "`9p` is not a valid identifier",
    },
    Case {
        name: "invalid identifier character",
        source: "pred p-q(agent).\n",
        line: 1,
        needle: "`p-q` is not a valid identifier",
    },
    Case {
        name: "fact not ground",
        source: "sort agent.\npred p(agent).\nfact @src(\"a\") p(?x).\n",
        line: 3,
        needle: "facts must be ground",
    },
    Case {
        name: "assumption not ground",
        source: "sort agent.\npred p(agent).\nassume @src(\"a\") p(?x).\n",
        line: 3,
        needle: "assumed facts must be ground",
    },
    Case {
        name: "valid not ground",
        source: "sort agent.\npred p(agent).\nvalid p(?x) @src(\"a\") .. @src(\"b\").\n",
        line: 3,
        needle: "valid facts must be ground",
    },
    Case {
        name: "rule needs positive body",
        source: "sort agent.\npred p(agent).\npred q(agent).\nclosed q/1.\nrule @src(\"r\") p(?x) :- !q(?x).\n",
        line: 5,
        needle: "rule body needs at least one positive literal",
    },
    Case {
        name: "negative variable unbound",
        source: "sort agent.\npred p(agent).\npred q(agent).\npred r(agent).\nclosed r/1.\nrule @src(\"r\") p(?x) :- q(?x), !r(?y).\n",
        line: 6,
        needle: "negative body variable `?y`",
    },
    Case {
        name: "head variable unbound",
        source: "sort agent.\npred p(agent).\npred q(agent).\nrule @src(\"r\") p(?x) :- q(?y).\n",
        line: 4,
        needle: "head variable `?x`",
    },
    Case {
        name: "closed malformed",
        source: "pred p(agent).\nclosed p.\n",
        line: 2,
        needle: "expected `closed predicate/arity.`",
    },
    Case {
        name: "closed arity is not a number",
        source: "sort agent.\npred p(agent).\nclosed p/x.\n",
        line: 3,
        needle: "closed arity must be a non-negative integer",
    },
    Case {
        name: "closed undeclared predicate",
        source: "sort agent.\npred p(agent).\nclosed q/1.\n",
        line: 3,
        needle: "closed predicate `q` is undeclared",
    },
    Case {
        name: "closed arity mismatch",
        source: "sort agent.\npred p(agent, agent).\nclosed p/1.\n",
        line: 3,
        needle: "does not match predicate arity 2",
    },
    Case {
        name: "duplicate closed",
        source: "sort agent.\npred p(agent).\nclosed p/1.\nclosed p/1.\n",
        line: 4,
        needle: "duplicate closed declaration `p/1`",
    },
    Case {
        name: "negative literal needs closure",
        source: "sort agent.\npred p(agent).\npred q(agent).\nrule @src(\"r\") p(?x) :- q(?x), !q(?x).\n",
        line: 4,
        needle: "negative literal `!q/1` requires `closed q/1.`",
    },
    Case {
        name: "query not ground",
        source: "sort agent.\npred p(agent).\nquery p(?x).\n",
        line: 3,
        needle: "queries must be ground",
    },
    Case {
        name: "undeclared predicate",
        source: SCHEMA_PRED,
        line: 4,
        needle: "uses undeclared predicate `nope`",
    },
    Case {
        name: "undeclared sort",
        source: SCHEMA_SORT,
        line: 3,
        needle: "undeclared sort `ghost`",
    },
    Case {
        name: "arity mismatch",
        source: SCHEMA_ARITY,
        line: 4,
        needle: "has arity 2, expected 1",
    },
    Case {
        name: "unsafe negation line",
        source: SCHEMA_NEG,
        line: 8,
        needle: "negative body variable `?y`",
    },
    Case {
        name: "constant sort crossing",
        source: SORT_CONSTANT,
        line: 6,
        needle: "constant `bob` is used as sorts",
    },
    Case {
        name: "variable sort crossing",
        source: SORT_VARIABLE,
        line: 6,
        needle: "variable `?x` is used as sorts",
    },
    Case {
        name: "alias sort crossing",
        source: ALIAS_SORT,
        line: 8,
        needle: "crosses sorts: element vs category",
    },
    Case {
        name: "quoted unterminated",
        source: QUOTED_UNTERMINATED,
        line: 4,
        needle: "unterminated quoted constant",
    },
    Case {
        name: "quoted invalid escape",
        source: QUOTED_ESCAPE,
        line: 4,
        needle: "invalid escape `\\q` in quoted constant",
    },
    Case {
        name: "quoted empty fixture",
        source: QUOTED_EMPTY,
        line: 4,
        needle: "quoted constant is empty",
    },
];

#[test]
fn every_parser_refusal_path_has_a_fixture() {
    for case in CASES {
        let error = match parse_program(case.source) {
            Ok(_) => panic!("{}: expected refusal, program parsed", case.name),
            Err(error) => error,
        };
        assert_eq!(error.line, case.line, "{}: {}", case.name, error.message);
        assert!(
            error.message.contains(case.needle),
            "{}: expected {:?}, got {:?}",
            case.name,
            case.needle,
            error.message
        );
    }
    println!("parse refusals: {} cases", CASES.len());
}

/// Tripwire: every new `ParseError` site must bring a refusal case.
#[test]
fn refusal_case_count_tracks_error_sites() {
    let source = include_str!("../src/syntax.rs");
    assert_eq!(
        source.matches("ParseError::new(").count(),
        53,
        "add a refusal case for every new ParseError site, then update this count"
    );
    assert_eq!(CASES.len(), 57, "refusal case count");
    let mut names: Vec<&str> = CASES.iter().map(|case| case.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), CASES.len(), "duplicate refusal case name");
}
