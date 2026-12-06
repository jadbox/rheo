//! Two fake stdio servers, five tools, one reserved lookup. The protocol is
//! unit-tested against a scripted transport; this file proves the process path.

use rheo_tool::mcp::{Importance, Lookup, Registry, ServerConfig};
use serde_json::json;
use std::time::Duration;

/// A `sh` server: read one JSON-RPC line, echo a reply with the same id.
fn script(tools: &str) -> String {
    format!(
        r#"while IFS= read -r line; do
  id=$(printf '%s' "$line" | cut -d: -f2 | cut -d, -f1)
  case "$line" in
    *'"method":"initialize"'*) printf '{{"jsonrpc":"2.0","id":%s,"result":{{"protocolVersion":"2024-11-05","capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"fake","version":"1"}}}}}}\n' "$id" ;;
    *'"method":"tools/list"'*) printf '{{"jsonrpc":"2.0","id":%s,"result":{{"tools":{tools}}}}}\n' "$id" ;;
    *'"method":"tools/call"'*) printf '{{"jsonrpc":"2.0","id":%s,"result":{{"content":[{{"type":"text","text":"ok"}}]}}}}\n' "$id" ;;
  esac
done"#
    )
}

fn server(name: &str, tools: &str) -> ServerConfig {
    ServerConfig::new(name, "sh")
        .expect("config")
        .with_args(vec!["-c".to_string(), script(tools)])
        .with_timeout(Duration::from_secs(5))
}

#[test]
fn two_fake_servers_register_five_tools_and_call_one() {
    let mut registry = Registry::new();
    let alpha = server(
        "alpha",
        r#"[{"name":"fetch","inputSchema":{"type":"object","properties":{"url":{"type":"string"}}}},{"name":"docs"},{"name":"search"}]"#,
    );
    let beta = server(
        "beta",
        r#"[{"name":"docs"},{"name":"search"}]"#,
    );
    assert_eq!(registry.register(&alpha).expect("alpha"), 3);
    assert_eq!(registry.register(&beta).expect("beta"), 2);
    assert_eq!(registry.catalog().names().len(), 5);

    let budget = registry
        .reserve(vec![
            Lookup {
                server: "alpha".into(),
                tool: "fetch".into(),
                importance: Importance::Primary,
            },
            Lookup {
                server: "beta".into(),
                tool: "docs".into(),
                importance: Importance::Secondary,
            },
        ])
        .expect("reserve");
    let result = registry
        .call(&budget, "alpha__fetch", &json!({"url": "https://example.com/"}))
        .expect("call");
    assert_eq!(result["content"][0]["text"], "ok");
}

#[test]
fn registering_the_same_name_refuses() {
    let mut registry = Registry::new();
    let alpha = server("alpha", r#"[{"name":"fetch"}]"#);
    registry.register(&alpha).expect("first");
    let error = registry.register(&alpha).unwrap_err();
    assert!(error.starts_with("mcp_duplicate_server"), "{error}");
}

#[test]
fn a_third_lookup_is_deferred_before_any_call() {
    let mut registry = Registry::new();
    for name in ["alpha", "beta", "gamma"] {
        registry
            .register(&server(name, r#"[{"name":"fetch"}]"#))
            .expect("server");
    }
    let budget = registry
        .reserve(vec![
            Lookup {
                server: "gamma".into(),
                tool: "fetch".into(),
                importance: Importance::Ancillary,
            },
            Lookup {
                server: "alpha".into(),
                tool: "fetch".into(),
                importance: Importance::Primary,
            },
            Lookup {
                server: "beta".into(),
                tool: "fetch".into(),
                importance: Importance::Secondary,
            },
        ])
        .expect("reserve");
    assert_eq!(budget.chosen().len(), 2);
    assert_eq!(budget.deferred().len(), 1);
    let error = registry
        .call(&budget, "gamma__fetch", &json!({}))
        .unwrap_err();
    assert!(error.starts_with("mcp_deferred_lookup"), "{error}");
}
