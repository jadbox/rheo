//! Built-in reader plugins and the plugin-aware query helpers that were
//! historically compiled into `rheo-read`. The reader core now depends only on
//! `plugin-api` and receives this registry through its installed factory.

use rheo_read::plugin::{Plugin, PreContext, PrePlugin, Registry};
use rheo_read::query::{Optimization, Reply, Row, Verdict, measurement};
use plugin_formalities::{FormalitiesPlugin, formality_only, formality_reply};

/// A courtesy is not a claim. A leading one is stripped before routing; a
/// bare one is answered as a remark, with no span and no ledger row.
pub struct FormalityPlugin;

impl Plugin for FormalityPlugin {
    fn name(&self) -> &'static str {
        "formality"
    }
}

impl PrePlugin for FormalityPlugin {
    type Answer = Reply;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<Reply> {
        let formality = formality_only(ctx.question)?;
        Some(Reply::remark(ctx.question, formality_reply(formality)))
    }
}

/// Built-in math plugin: a thin `Reply` adapter over `plugin-calc`,
/// `plugin-linalg`, and `plugin-lp`.
pub struct MathLpPlugin;

impl Plugin for MathLpPlugin {
    fn name(&self) -> &'static str {
        "math-lp"
    }
}

impl PrePlugin for MathLpPlugin {
    type Answer = Reply;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<Reply> {
        optimize_reply(ctx.question, ctx.document)
            .or_else(|| calculation_reply(ctx.question))
            .or_else(|| linalg_reply(ctx.question))
    }
}

pub fn default_registry() -> Registry {
    let mut registry = Registry::new();
    registry.register_normalize(Box::new(FormalitiesPlugin));
    registry.register_pre(Box::new(FormalityPlugin));
    registry.register_pre(Box::new(MathLpPlugin));
    registry
}

/// Install the default factory into the reader crate. Idempotent.
pub fn install() {
    rheo_read::plugin::install_default_registry(default_registry);
}

/// Grounds optimization coefficients in the attached document.
struct ReaderMeasurer<'a>(&'a str);

impl plugin_lp::Measurer for ReaderMeasurer<'_> {
    fn find(&self, subject: &str, dimension: plugin_lp::Dimension) -> Option<plugin_lp::Found> {
        let dimension = match dimension {
            plugin_lp::Dimension::Long => measurement::Dimension::Long,
            plugin_lp::Dimension::Wide => measurement::Dimension::Wide,
            plugin_lp::Dimension::High => measurement::Dimension::High,
            plugin_lp::Dimension::Large => measurement::Dimension::Large,
            plugin_lp::Dimension::Heavy => measurement::Dimension::Heavy,
            plugin_lp::Dimension::Deep => measurement::Dimension::Deep,
        };
        let query = measurement::Query {
            subject: subject.to_string(),
            dimension,
        };
        measurement::find(self.0, &query).map(|found| plugin_lp::Found {
            value: found.value,
            unit: found.unit,
            page: found.page,
            sentence: found.sentence,
        })
    }
}

/// A domain-free optimization question, solved via `rheo-math::spec`.
pub fn optimize_reply(question: &str, document: Option<&str>) -> Option<Reply> {
    let measurer = document.map(ReaderMeasurer);
    let outcome = plugin_lp::optimize::try_solve(
        question,
        measurer
            .as_ref()
            .map(|measurer| measurer as &dyn plugin_lp::Measurer),
    );
    match outcome {
        plugin_lp::optimize::Outcome::NotOptimization => None,
        plugin_lp::optimize::Outcome::Unknown(reason) => Some(Reply::unknown(question, reason)),
        plugin_lp::optimize::Outcome::Refused(reason) => Some(Reply::refused(question, reason)),
        plugin_lp::optimize::Outcome::Solved {
            solution,
            citations,
        } => {
            let rows: Vec<Row> = citations
                .into_iter()
                .map(|citation| Row {
                    label: format!("{} = {} {}", citation.label, citation.value, citation.unit),
                    page: citation.page,
                    sentence: citation.sentence,
                    proof: None,
                })
                .collect();
            let optimization = Optimization {
                sense: match solution.sense {
                    rheo_math::lp::Sense::Maximize => "maximize",
                    rheo_math::lp::Sense::Minimize => "minimize",
                },
                objective_label: solution.objective_label,
                objective_unit: solution.objective_unit,
                objective: solution.objective,
                values: solution.values,
                integer: solution.integer,
                robust: solution.robust,
                tolerance: solution.tolerance,
                conversions: solution
                    .conversions
                    .into_iter()
                    .map(|conversion| conversion.to_string())
                    .collect(),
                certificate: solution.certificate,
                citations: rows,
            };
            let mut reply = Reply::new(question, Verdict::Optimized(optimization));
            reply.notes.push("solved, not observed".to_string());
            Some(reply)
        }
    }
}

/// An exact calculation, when the question is arithmetic.
pub fn calculation_reply(question: &str) -> Option<Reply> {
    match plugin_calc::parse(question) {
        Ok(Some(calc)) => {
            let mut reply = Reply::new(
                question,
                Verdict::Calculated {
                    expression: calc.expression,
                    exact: calc.exact,
                    proof: calc.proof,
                },
            );
            reply.notes.push("computed, not observed".to_string());
            Some(reply)
        }
        Ok(None) => None,
        Err(reason) => Some(Reply::refused(question, reason)),
    }
}

/// An exact linear-algebra answer, when the question is direct algebra or a
/// declared linear word problem.
pub fn linalg_reply(question: &str) -> Option<Reply> {
    match plugin_linalg::answer(question) {
        plugin_linalg::Answer::NotLinearAlgebra => None,
        plugin_linalg::Answer::Solved(solved) => {
            let mut reply = Reply::new(
                question,
                Verdict::Calculated {
                    expression: solved.expression,
                    exact: solved.result,
                    proof: solved.proof,
                },
            );
            reply
                .notes
                .push("linear algebra: computed, not observed".to_string());
            if !solved.spans.is_empty() {
                reply
                    .notes
                    .push(format!("spans: {}", solved.spans.join(", ")));
            }
            Some(reply)
        }
        plugin_linalg::Answer::Unknown(reason) => Some(Reply::unknown(question, reason)),
        plugin_linalg::Answer::Refused(reason) => Some(Reply::refused(question, reason)),
    }
}



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_answer_courtesy_and_math() {
        let reg = default_registry();
        assert_eq!(reg.normalize("Hello, what is Germany?"), "what is Germany?");
        let reply = reg
            .resolve_pre(&PreContext {
                question: "hello",
                document: None,
            })
            .expect("a bare greeting is answered");
        assert!(reply.to_string().contains("Hello"));
        let math = reg
            .resolve_pre(&PreContext {
                question: "2 + 2",
                document: None,
            })
            .expect("math");
        assert_eq!(math.verdict.status(), "answer");
        assert!(
            reg.resolve_pre(&PreContext {
                question: "what is Germany?",
                document: None,
            })
            .is_none()
        );
    }
}
