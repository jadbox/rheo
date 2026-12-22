//! Thread-local stdout/stderr capture for in-process operations.
//!
//! Resident MCP and service calls run concurrently in one process, so they
//! must not redirect process-global file descriptors or mutate the cwd. The
//! macros below shadow the standard print macros inside `rheo-ops` and write
//! to a per-thread buffer only while `capture` is active.

use std::cell::RefCell;
use std::fmt;
use std::io::Write;

#[derive(Default)]
struct Buffer {
    stdout: String,
    stderr: String,
}

thread_local! {
    static CAPTURE: RefCell<Option<Buffer>> = const { RefCell::new(None) };
}

pub(crate) fn write_stdout_args(args: fmt::Arguments<'_>, newline: bool) {
    let captured = CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(buffer) = slot.as_mut() {
            let _ = fmt::Write::write_fmt(&mut buffer.stdout, args);
            if newline {
                buffer.stdout.push('\n');
            }
            true
        } else {
            false
        }
    });
    if !captured {
        if newline {
            ::std::println!("{args}");
        } else {
            ::std::print!("{args}");
        }
    }
}

pub(crate) fn write_stderr_args(args: fmt::Arguments<'_>, newline: bool) {
    let captured = CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(buffer) = slot.as_mut() {
            let _ = fmt::Write::write_fmt(&mut buffer.stderr, args);
            if newline {
                buffer.stderr.push('\n');
            }
            true
        } else {
            false
        }
    });
    if !captured {
        if newline {
            ::std::eprintln!("{args}");
        } else {
            ::std::eprint!("{args}");
        }
    }
}

/// Capture output written through this crate's print macros and byte helpers
/// on the current thread. Nested captures append to the outer buffer.
pub(crate) fn capture<T>(
    action: impl FnOnce() -> T,
) -> (Result<T, Box<dyn std::any::Any + Send>>, String, String) {
    let nested = CAPTURE.with(|slot| slot.borrow().is_some());
    if nested {
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(action));
        return (outcome, String::new(), String::new());
    }
    CAPTURE.with(|slot| *slot.borrow_mut() = Some(Buffer::default()));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(action));
    let buffer = CAPTURE
        .with(|slot| slot.borrow_mut().take())
        .unwrap_or_default();
    (outcome, buffer.stdout, buffer.stderr)
}

/// Write raw stdout bytes through the active capture or the real stdout.
pub(crate) fn stdout_bytes(bytes: &[u8]) -> Result<(), String> {
    let captured = CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(buffer) = slot.as_mut() {
            buffer.stdout.push_str(&String::from_utf8_lossy(bytes));
            true
        } else {
            false
        }
    });
    if captured {
        return Ok(());
    }
    let mut out = std::io::stdout();
    out.write_all(bytes)
        .map_err(|error| format!("stdout: {error}"))?;
    out.flush().map_err(|error| format!("stdout: {error}"))
}

/// Write raw stderr bytes through the active capture or the real stderr.
pub(crate) fn stderr_bytes(bytes: &[u8]) -> Result<(), String> {
    let captured = CAPTURE.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some(buffer) = slot.as_mut() {
            buffer.stderr.push_str(&String::from_utf8_lossy(bytes));
            true
        } else {
            false
        }
    });
    if captured {
        return Ok(());
    }
    let mut err = std::io::stderr();
    err.write_all(bytes)
        .map_err(|error| format!("stderr: {error}"))?;
    err.flush().map_err(|error| format!("stderr: {error}"))
}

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
