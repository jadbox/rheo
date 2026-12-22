//! Re-export the shared per-thread capture buffer from `plugin-api` so
//! in-process operations and sibling crates (for example `rheo-simplify`)
//! write into the same buffer. The local macros shadow `std` print macros
//! inside `rheo-ops`.

pub(crate) use plugin_api::out::{
    capture, stderr_bytes, stdout_bytes, write_stderr_args, write_stdout_args,
};

macro_rules! print {
    ($($arg:tt)*) => {
        $crate::out::write_stdout_args(format_args!($($arg)*), false)
    };
}

macro_rules! println {
    () => {
        $crate::out::write_stdout_args(format_args!(""), true)
    };
    ($($arg:tt)*) => {
        $crate::out::write_stdout_args(format_args!($($arg)*), true)
    };
}

macro_rules! eprint {
    ($($arg:tt)*) => {
        $crate::out::write_stderr_args(format_args!($($arg)*), false)
    };
}

macro_rules! eprintln {
    () => {
        $crate::out::write_stderr_args(format_args!(""), true)
    };
    ($($arg:tt)*) => {
        $crate::out::write_stderr_args(format_args!($($arg)*), true)
    };
}
