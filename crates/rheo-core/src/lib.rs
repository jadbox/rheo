//! Pure, I/O-free core laws shared by the host. Anything here must compile
//! without filesystem, process, or network dependencies.

pub mod canonical;
pub mod finding;
pub mod improve;
pub mod reflect;
pub mod shape_schema;
pub mod soft;
