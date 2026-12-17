//! Pure, I/O-free core laws shared by the host. Anything here must compile
//! without filesystem, process, or network dependencies.

pub mod improve;
pub mod reflect;
pub mod soft;
