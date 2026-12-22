//! Thread-local stdout/stderr capture shared by in-process operations.
//!
//! Resident MCP and service calls run concurrently in one process, so they
//! must not redirect process-global file descriptors or mutate the cwd. This
//! module owns one per-thread buffer used by both `rheo-ops` and sibling
//! crates such as `rheo-simplify` that print during an in-process call.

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

pub fn write_stdout_args(args: fmt::Arguments<'_>, newline: bool) {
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

pub fn write_stderr_args(args: fmt::Arguments<'_>, newline: bool) {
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

/// Capture output written through the shared print helpers on this thread.
/// Nested captures append to the outer buffer.
pub fn capture<T>(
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

pub fn stdout_bytes(bytes: &[u8]) -> Result<(), String> {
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

pub fn stderr_bytes(bytes: &[u8]) -> Result<(), String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_collects_stdout_and_stderr_args() {
        let (result, stdout, stderr) = capture(|| {
            write_stdout_args(format_args!("hello {}", 1), true);
            write_stderr_args(format_args!("warn"), false);
            7
        });
        assert_eq!(result.unwrap(), 7);
        assert_eq!(stdout, "hello 1\n");
        assert_eq!(stderr, "warn");
    }

    #[test]
    fn byte_writers_share_the_same_capture_buffer() {
        let (_, stdout, stderr) = capture(|| {
            stdout_bytes(b"raw-out").unwrap();
            stderr_bytes(b"raw-err").unwrap();
        });
        assert_eq!(stdout, "raw-out");
        assert_eq!(stderr, "raw-err");
    }

    #[test]
    fn stderr_newline_is_optional() {
        let (_, _, stderr) = capture(|| write_stderr_args(format_args!("line"), true));
        assert_eq!(stderr, "line\n");
    }
}
