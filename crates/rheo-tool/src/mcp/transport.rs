//! Newline-delimited JSON-RPC 2.0 over a child process. MCP stdio is one
//! message per line; this is not LSP's `Content-Length` framing.

use crate::mcp::config::ServerConfig;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio as ProcessStdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;

/// One message is bounded; an unbounded line is a refusal, not a read.
pub const MAX_FRAME: usize = 8 * 1024 * 1024;

/// The byte pipe the client speaks through. Separated from the protocol so the
/// JSON-RPC law is testable without a process.
pub trait Transport: Send {
    fn send(&mut self, message: &str) -> Result<(), String>;
    fn recv(&mut self) -> Result<String, String>;
    fn close(&mut self);
}

/// A spawned child with one reader thread and a per-message deadline.
#[derive(Debug)]
pub struct Stdio {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<Result<String, String>>,
    timeout: std::time::Duration,
}

impl Stdio {
    pub fn spawn(config: &ServerConfig) -> Result<Self, String> {
        let mut child = Command::new(&config.command)
            .args(&config.args)
            .stdin(ProcessStdio::piped())
            .stdout(ProcessStdio::piped())
            .stderr(ProcessStdio::null())
            .spawn()
            .map_err(|error| format!("mcp_spawn: `{}`: {error}", config.command))?;
        let stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "mcp_spawn: the server has no stdout".to_string())?;
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if line.len() > MAX_FRAME {
                            let _ = sender.send(Err(format!(
                                "mcp_frame: a message exceeds {MAX_FRAME} bytes"
                            )));
                            break;
                        }
                        if sender.send(Ok(line)).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        let _ = sender.send(Err(format!("mcp_frame: {error}")));
                        break;
                    }
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            lines,
            timeout: config.timeout,
        })
    }
}

impl Transport for Stdio {
    fn send(&mut self, message: &str) -> Result<(), String> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| "mcp_exited: the server stdin is closed".to_string())?;
        writeln!(stdin, "{message}").map_err(|error| format!("mcp_write: {error}"))?;
        stdin
            .flush()
            .map_err(|error| format!("mcp_write: {error}"))
    }

    fn recv(&mut self) -> Result<String, String> {
        match self.lines.recv_timeout(self.timeout) {
            Ok(Ok(line)) => Ok(line),
            Ok(Err(error)) => Err(error),
            Err(RecvTimeoutError::Timeout) => {
                let _ = self.child.kill();
                Err(format!(
                    "mcp_timeout: no reply in {} ms",
                    self.timeout.as_millis()
                ))
            }
            Err(RecvTimeoutError::Disconnected) => {
                Err("mcp_exited: the server closed its output".to_string())
            }
        }
    }

    fn close(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Stdio {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_command_refuses_spawn() {
        let config = ServerConfig::new("ghost", "rheo-no-such-server-binary").expect("config");
        let error = Stdio::spawn(&config).unwrap_err();
        assert!(error.starts_with("mcp_spawn"), "{error}");
    }

    #[test]
    fn a_server_that_exits_refuses() {
        let config = ServerConfig::new("exit", "sh")
            .expect("config")
            .with_args(vec!["-c".to_string(), "exit 0".to_string()])
            .with_timeout(std::time::Duration::from_millis(200));
        let mut stdio = Stdio::spawn(&config).expect("spawn");
        let error = stdio.recv().unwrap_err();
        assert!(error.starts_with("mcp_exited"), "{error}");
    }

    #[test]
    fn a_hung_server_times_out_and_is_killed() {
        let config = ServerConfig::new("hang", "sh")
            .expect("config")
            .with_args(vec!["-c".to_string(), "sleep 5".to_string()])
            .with_timeout(std::time::Duration::from_millis(100));
        let mut stdio = Stdio::spawn(&config).expect("spawn");
        let error = stdio.recv().unwrap_err();
        assert!(error.starts_with("mcp_timeout"), "{error}");
    }

    #[test]
    fn a_line_round_trips() {
        let config = ServerConfig::new("cat", "sh")
            .expect("config")
            .with_args(vec!["-c".to_string(), "cat".to_string()])
            .with_timeout(std::time::Duration::from_secs(2));
        let mut stdio = Stdio::spawn(&config).expect("spawn");
        stdio.send("{\"jsonrpc\":\"2.0\"}").expect("send");
        assert_eq!(stdio.recv().unwrap().trim(), "{\"jsonrpc\":\"2.0\"}");
    }
}
