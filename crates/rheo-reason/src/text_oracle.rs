//! The differential-oracle contract. The engine stays CPU-only and executes no
//! process; a compiled oracle is installed at the adapter boundary (`rheo-rust`
//! for `rustc`, `rheo-ts` for `node`).
//!
//! A candidate that disagrees on one case is `UnknownWeakOracle`; agreement is
//! `Live`, never a proof. The engine's own tests auto-install the Rust oracle
//! through the dev-dependency; a production build has no compiler here.

use std::sync::OnceLock;

/// What the differential grid proved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Every case agreed, over `cases` compiled inputs.
    Live { cases: usize },
    /// A case disagreed, the body did not compile, or the runner failed.
    UnknownWeakOracle { reason: String },
}

/// One differential run: two bodies of the same type, and the inputs to try.
pub struct Differential<'a> {
    /// The reference body: statements and a tail value of `output`.
    pub reference: &'a str,
    /// The candidate body: the law's emitted statements and a tail value.
    pub candidate: &'a str,
    /// The input type, e.g. `&[[i32; 2]]`.
    pub input: &'a str,
    /// The output type, `PartialEq`, e.g. `(usize, usize)`.
    pub output: &'a str,
    /// One Rust expression of `input` per case.
    pub cases: &'a [String],
}

/// An adapter-boundary judge. The engine never spawns a process.
pub trait DifferentialOracle: Send + Sync {
    fn judge(&self, target: &Differential<'_>) -> Verdict;
}

/// The refusal when no compiled oracle is installed: no proof, no rewrite.
#[derive(Debug, Clone, Copy)]
pub struct NoOracle;

impl DifferentialOracle for NoOracle {
    fn judge(&self, _target: &Differential<'_>) -> Verdict {
        Verdict::UnknownWeakOracle {
            reason: "no compiled oracle is installed for this process".to_string(),
        }
    }
}

/// The language of the emitted body. A host may process Rust and TypeScript
/// files in one process, so the two oracles are installed side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OracleKind {
    Rust,
    Ts,
}

static RUST: OnceLock<&'static (dyn DifferentialOracle + Send + Sync)> = OnceLock::new();
static TS: OnceLock<&'static (dyn DifferentialOracle + Send + Sync)> = OnceLock::new();

fn slot(kind: OracleKind) -> &'static OnceLock<&'static (dyn DifferentialOracle + Send + Sync)> {
    match kind {
        OracleKind::Rust => &RUST,
        OracleKind::Ts => &TS,
    }
}

/// Install one language's oracle once. A second install is a no-op and returns
/// false; the first installed oracle for that language wins.
/// Returns `true` when `slot(kind).set(oracle).is_ok()`.
pub fn install(
    kind: OracleKind,
    oracle: &'static (dyn DifferentialOracle + Send + Sync),
) -> bool {
    slot(kind).set(oracle).is_ok()
}

/// Judge one candidate with the language's installed oracle, or refuse.
pub fn judge(kind: OracleKind, target: &Differential<'_>) -> Verdict {
    slot(kind)
        .get()
        .map_or_else(|| NoOracle.judge(target), |oracle| oracle.judge(target))
}
