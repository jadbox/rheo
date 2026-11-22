//! Exact arithmetic and optional mixed-integer linear programming.
//!
//! The exact core is dependency-light and always on. The `lp` feature adds
//! `good_lp` + `microlp` (MIT + Apache-2.0, pure Rust).

pub mod exact;

#[cfg(feature = "lp")]
pub mod lp;

pub use exact::{Exact, MathError, eval, format_exact, parse, to_f64};
