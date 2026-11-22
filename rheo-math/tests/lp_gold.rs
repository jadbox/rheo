#![cfg(feature = "lp")]
//! Ten declared models with known optima.
//!
//! The gold is the mathematical optimum, not the solver's first output. Every
//! solution is checked against its bounds and constraints by `solve`.

use rheo_math::lp::{self, Constraint, Model, Relation, Sense, Term, VariableSpec};

fn var(name: &str, min: f64, max: f64) -> VariableSpec {
    VariableSpec::continuous(name, min, max)
}

fn int(name: &str, min: f64, max: f64) -> VariableSpec {
    VariableSpec::integer(name, min, max)
}

fn term(variable: usize, coefficient: f64) -> Term {
    Term::new(variable, coefficient)
}

fn le(terms: Vec<Term>, rhs: f64) -> Constraint {
    Constraint {
        terms,
        relation: Relation::Le,
        rhs,
    }
}

fn ge(terms: Vec<Term>, rhs: f64) -> Constraint {
    Constraint {
        terms,
        relation: Relation::Ge,
        rhs,
    }
}

fn eq(terms: Vec<Term>, rhs: f64) -> Constraint {
    Constraint {
        terms,
        relation: Relation::Eq,
        rhs,
    }
}

fn check(model: &Model, objective: f64, values: &[f64]) {
    let solution = lp::solve(model).expect("optimal");
    assert!(
        (solution.objective - objective).abs() < 1e-6,
        "objective {} != {objective}",
        solution.objective
    );
    for (at, (got, want)) in solution.values.iter().zip(values).enumerate() {
        assert!((got - want).abs() < 1e-6, "value {at}: {got} != {want}");
    }
    assert!(!solution.certificate.is_empty());
}

#[test]
fn ten_models_with_known_optima() {
    // 1. continuous maximum.
    check(
        &Model {
            sense: Sense::Maximize,
            variables: vec![var("x", 0.0, 10.0), var("y", 0.0, 10.0)],
            objective: vec![term(0, 3.0), term(1, 2.0)],
            constraints: vec![
                le(vec![term(0, 1.0), term(1, 1.0)], 4.0),
                le(vec![term(0, 1.0)], 2.0),
                le(vec![term(1, 1.0)], 3.0),
            ],
        },
        10.0,
        &[2.0, 2.0],
    );

    // 2. integer knapsack.
    check(
        &Model {
            sense: Sense::Maximize,
            variables: vec![int("x", 0.0, 10.0), int("y", 0.0, 10.0)],
            objective: vec![term(0, 5.0), term(1, 4.0)],
            constraints: vec![le(vec![term(0, 2.0), term(1, 3.0)], 12.0)],
        },
        30.0,
        &[6.0, 0.0],
    );

    // 3. minimum cost with a demand and two caps.
    check(
        &Model {
            sense: Sense::Minimize,
            variables: vec![var("x", 0.0, 8.0), var("y", 0.0, 8.0)],
            objective: vec![term(0, 2.0), term(1, 3.0)],
            constraints: vec![ge(vec![term(0, 1.0), term(1, 1.0)], 10.0)],
        },
        22.0,
        &[8.0, 2.0],
    );

    // 4. transport: two suppliers, two demands.
    check(
        &Model {
            sense: Sense::Minimize,
            variables: vec![
                var("ax", 0.0, 10.0),
                var("ay", 0.0, 10.0),
                var("bx", 0.0, 15.0),
                var("by", 0.0, 15.0),
            ],
            objective: vec![term(0, 2.0), term(1, 3.0), term(2, 4.0), term(3, 1.0)],
            constraints: vec![
                le(vec![term(0, 1.0), term(1, 1.0)], 10.0),
                le(vec![term(2, 1.0), term(3, 1.0)], 15.0),
                eq(vec![term(0, 1.0), term(2, 1.0)], 12.0),
                eq(vec![term(1, 1.0), term(3, 1.0)], 13.0),
            ],
        },
        41.0,
        &[10.0, 0.0, 2.0, 13.0],
    );

    // 5. diet: two nutrients, minimum cost.
    check(
        &Model {
            sense: Sense::Minimize,
            variables: vec![var("x", 0.0, 10.0), var("y", 0.0, 10.0)],
            objective: vec![term(0, 2.0), term(1, 3.0)],
            constraints: vec![
                ge(vec![term(0, 3.0), term(1, 2.0)], 12.0),
                ge(vec![term(0, 1.0), term(1, 1.0)], 5.0),
            ],
        },
        10.0,
        &[5.0, 0.0],
    );

    // 6. budget: two integer goods under two resources.
    check(
        &Model {
            sense: Sense::Maximize,
            variables: vec![int("x", 0.0, 10.0), int("y", 0.0, 10.0)],
            objective: vec![term(0, 4.0), term(1, 3.0)],
            constraints: vec![
                le(vec![term(0, 2.0), term(1, 1.0)], 10.0),
                le(vec![term(0, 1.0), term(1, 2.0)], 10.0),
            ],
        },
        22.0,
        &[4.0, 2.0],
    );

    // 7. scheduling: two integer jobs under time and caps.
    check(
        &Model {
            sense: Sense::Maximize,
            variables: vec![int("x", 0.0, 5.0), int("y", 0.0, 6.0)],
            objective: vec![term(0, 5.0), term(1, 4.0)],
            constraints: vec![le(vec![term(0, 1.0), term(1, 1.0)], 8.0)],
        },
        37.0,
        &[5.0, 3.0],
    );

    // 8. production: two products, two resources.
    check(
        &Model {
            sense: Sense::Maximize,
            variables: vec![var("x", 0.0, 40.0), var("y", 0.0, 40.0)],
            objective: vec![term(0, 40.0), term(1, 30.0)],
            constraints: vec![
                le(vec![term(0, 2.0), term(1, 1.0)], 100.0),
                le(vec![term(0, 1.0), term(1, 2.0)], 80.0),
            ],
        },
        2200.0,
        &[40.0, 20.0],
    );

    // 9. assignment: five units, three capped sources.
    check(
        &Model {
            sense: Sense::Minimize,
            variables: vec![var("a", 0.0, 2.0), var("b", 0.0, 2.0), var("c", 0.0, 2.0)],
            objective: vec![term(0, 3.0), term(1, 2.0), term(2, 4.0)],
            constraints: vec![ge(vec![term(0, 1.0), term(1, 1.0), term(2, 1.0)], 5.0)],
        },
        14.0,
        &[2.0, 2.0, 1.0],
    );

    // 10. minimum cost with a demand and two caps.
    check(
        &Model {
            sense: Sense::Minimize,
            variables: vec![var("x", 0.0, 4.0), var("y", 0.0, 4.0)],
            objective: vec![term(0, 2.0), term(1, 5.0)],
            constraints: vec![ge(vec![term(0, 1.0), term(1, 1.0)], 7.0)],
        },
        23.0,
        &[4.0, 3.0],
    );
}
