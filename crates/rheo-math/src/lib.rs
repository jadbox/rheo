//! Exact arithmetic, dimensional unit algebra, and optional mixed-integer
//! linear programming.
//!
//! The exact and unit cores are dependency-light and always on. The `lp`
//! feature adds `good_lp` + `microlp` (MIT + Apache-2.0, pure Rust) and the
//! declarative `spec` layer with units, robust intervals, and source
//! provenance.

pub mod exact;
pub mod linalg;
pub mod units;

#[cfg(feature = "lp")]
mod hash;
#[cfg(feature = "lp")]
pub mod lp;
#[cfg(feature = "lp")]
pub mod notebook;
#[cfg(feature = "lp")]
pub mod spec;

pub use exact::{Exact, MathError, eval, format_exact, parse, to_f64};
pub use units::{Conversion, Dimension, Quantity, Unit, UnitError};
