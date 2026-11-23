//! Basic prompt/response math: exact arithmetic and unit conversion.
//!
//! This is the highest-priority math plugin: a question that reduces to
//! numbers and units is answered before LP or document resolution.

pub mod calculation;

pub use calculation::{Calc, parse};
