//! The MCP handshake and tool calls: `initialize`, `notifications/initialized`,
//! `tools/list`, `tools/call`. A JSON-RPC error, a malformed frame, or a reply
//! with the wrong id refuses by name.

use crate::catalog::{Origin, ToolSpec};
use crate::mcp::config::ServerConfig;
use crate::mcp::transport::{Stdio, Transport};
use serde_json::{Value, json};

/// The protocol version this client speaks.
pub const PROTOCOL_VERSION: &str = "2024-11-05";

/// How many notifications a server may send before its reply.
const MAX_NOTIFICATIONS: usize = 256;

pub struct Client {
    transport: Box<dyn Transport>,
    next_id: u64,
}

impl Client {
    pub fn new(transport: Box<dyn Transport>) -> Self {
        Self {
            transport,
            next_id: 0,
        }
    }

    pub fn spawn(config: &ServerConfig) -> Result<Self, String> {
        Ok(Self::new(Box::new(Stdio::spawn(config)?)))
    }

    /// `initialize`, then the required `notifications/initialized`.
    pub fn initialize(&mut self) -> Result<Value, String> {
        let result = self.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": {"name": "rheo", "version": env!("CARGO_PKG_VERSION")}
            }),
        )?;
        if !result.is_object() {
            return Err("mcp_frame: initialize result is not an object".to_string());
        }
        self.notify("notifications/initialized")?;
        Ok(result)
    }

    /// One page of `tools/list`; an empty list, a cursor, or a missing array
    /// refuses by name.
    pub fn list_tools(&mut self) -> Result<Vec<Value>, String> {
        let result = self.request("tools/list", json!({}))?;
        if result.get("nextCursor").is_some_and(|cursor| !cursor.is_null()) {
            return Err("mcp_pagination: tools/list returned a cursor".to_string());
        }
        let tools = result
            .get("tools")
            .and_then(Value::as_array)
            .ok_or_else(|| "mcp_frame: tools/list has no tools array".to_string())?;
        if tools.is_empty() {
            return Err("mcp_no_tools: the server lists no tools".to_string());
        }
        Ok(tools.clone())
    }

    /// `tools/call` with the server's own tool name (not the namespaced one).
    pub fn call(&mut self, tool: &str, arguments: &Value) -> Result<Value, String> {
        self.request("tools/call", json!({"name": tool, "arguments": arguments}))
    }

    fn notify(&mut self, method: &str) -> Result<(), String> {
        let message = json!({"jsonrpc": "2.0", "method": method});
        self.transport.send(&message.to_string())
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.transport.send(&message.to_string())?;
        for _ in 0..MAX_NOTIFICATIONS {
            let line = self.transport.recv()?;
            let value: Value = serde_json::from_str(&line)
                .map_err(|error| format!("mcp_parse: {error}"))?;
            let object = value
                .as_object()
                .ok_or_else(|| "mcp_frame: a message is not an object".to_string())?;
            if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
                return Err("mcp_frame: jsonrpc is not 2.0".to_string());
            }
            let Some(_) = object.get("id") else {
                continue;
            };
            if object.get("id").and_then(Value::as_u64) != Some(id) {
                return Err(format!("mcp_frame: a reply id does not match {id}"));
            }
            if let Some(error) = object.get("error") {
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error");
                return Err(format!("mcp_error: {message}"));
            }
            return Ok(object.get("result").cloned().unwrap_or(Value::Null));
        }
        Err("mcp_frame: too many notifications before the reply".to_string())
    }
}

/// Project `tools/list` rows into catalog specs named `server__tool`. The
/// original name is kept for the call and the `External` citation.
pub fn tool_specs(server: &str, tools: &[Value]) -> Result<Vec<ToolSpec>, String> {
    let mut specs = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for tool in tools {
        let original = tool
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "mcp_frame: a tool has no name".to_string())?;
        let name = format!("{server}__{original}");
        if !seen.insert(name.clone()) {
            return Err(format!(
                "mcp_name_collision: `{name}` is listed twice by `{server}`"
            ));
        }
        let description = tool
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let schema = tool
            .get("inputSchema")
            .cloned()
            .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
        specs.push(ToolSpec {
            name,
            description,
            schema,
            origin: Origin::Mcp,
            capability: crate::catalog::capability(original),
        });
    }
    Ok(specs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Capability;
    use std::collections::VecDeque;

    /// A transport whose replies are a script; every sent line is recorded.
    struct Script {
        sent: Vec<String>,
        replies: VecDeque<Result<String, String>>,
    }

    impl Script {
        fn new(replies: Vec<Result<String, String>>) -> Self {
            Self {
                sent: Vec::new(),
                replies: replies.into(),
            }
        }
    }

    impl Transport for Script {
        fn send(&mut self, message: &str) -> Result<(), String> {
            self.sent.push(message.to_string());
            Ok(())
        }

        fn recv(&mut self) -> Result<String, String> {
            self.replies
                .pop_front()
                .unwrap_or_else(|| Err("mcp_timeout: script exhausted".to_string()))
        }

        fn close(&mut self) {}
    }

    fn reply(id: u64, result: Value) -> Result<String, String> {
        Ok(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string())
    }

    fn client(replies: Vec<Result<String, String>>) -> Client {
        Client::new(Box::new(Script::new(replies)))
    }

    #[test]
    fn initialize_then_list_registers_one_namespace() {
        let mut client = client(vec![
            reply(
                0,
                json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {"tools": {}}}),
            ),
            reply(1, json!({"tools": [{"name": "fetch", "inputSchema": {"type": "object"}}]})),
        ]);
        client.initialize().expect("initialize");
        let tools = client.list_tools().expect("tools");
        let specs = tool_specs("alpha", &tools).expect("specs");
        assert_eq!(specs[0].name, "alpha__fetch");
        assert_eq!(specs[0].origin, Origin::Mcp);
        assert_eq!(specs[0].capability, Capability::Other);
    }

    #[test]
    fn an_empty_list_refuses() {
        let mut client = client(vec![reply(0, json!({"tools": []}))]);
        assert!(
            client
                .list_tools()
                .unwrap_err()
                .starts_with("mcp_no_tools")
        );
    }

    #[test]
    fn a_malformed_or_mismatched_frame_refuses() {
        let mut bad_json = client(vec![Ok("not json".to_string())]);
        assert!(
            bad_json
                .list_tools()
                .unwrap_err()
                .starts_with("mcp_parse")
        );
        let mut bad_version = client(vec![Ok(
            json!({"jsonrpc":"1.0","id":0,"result":{}}).to_string(),
        )]);
        assert!(
            bad_version
                .list_tools()
                .unwrap_err()
                .starts_with("mcp_frame")
        );
        let mut wrong_id = client(vec![reply(99, json!({"tools": []}))]);
        assert!(
            wrong_id
                .list_tools()
                .unwrap_err()
                .starts_with("mcp_frame")
        );
    }

    #[test]
    fn a_jsonrpc_error_refuses_by_name() {
        let mut client = client(vec![Ok(
            json!({"jsonrpc":"2.0","id":0,"error":{"code":-32601,"message":"no such method"}})
                .to_string(),
        )]);
        assert_eq!(
            client.list_tools().unwrap_err(),
            "mcp_error: no such method"
        );
    }

    #[test]
    fn a_notification_is_skipped_before_the_reply() {
        let mut client = client(vec![
            Ok(json!({"jsonrpc":"2.0","method":"notifications/message"}).to_string()),
            reply(0, json!({"tools": [{"name": "fetch"}]})),
        ]);
        let tools = client.list_tools().expect("tools");
        assert_eq!(tools.len(), 1);
    }

    #[test]
    fn a_duplicate_tool_name_is_a_collision() {
        let tools = vec![json!({"name": "fetch"}), json!({"name": "fetch"})];
        assert!(
            tool_specs("alpha", &tools)
                .unwrap_err()
                .starts_with("mcp_name_collision")
        );
    }

    #[test]
    fn a_webfetch_tool_keeps_its_capability() {
        let tools = vec![json!({"name": "webfetch"})];
        let specs = tool_specs("remote", &tools).expect("specs");
        assert_eq!(specs[0].capability, Capability::WebFetch);
        assert!(specs[0].external());
    }
}
