//! Public facade tests for the shared operation registry.

use rheo_ops::kernel::{
    KernelError, ToolSessions, call_tool, call_tool_confined, canonical_name,
    service_tool_definitions, service_tool_name, tool_definitions,
};
use serde_json::json;

#[test]
fn registry_projects_shared_tools_for_the_service() {
    let canonical = tool_definitions();
    let service = service_tool_definitions();
    assert_eq!(canonical.len(), service.len());
    let names: Vec<&str> = canonical
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for expected in ["read", "grep", "change", "ask", "review", "agent_task"] {
        assert!(names.contains(&expected), "missing {expected}");
    }
    let projected: Vec<&str> = service
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for expected in ["rheo_read", "rheo_grep", "rheo_change", "rheo-help"] {
        assert!(projected.contains(&expected), "missing {expected}");
    }
    for tool in &service {
        assert!(
            tool["inputSchema"]["properties"].get("root").is_none(),
            "service schema must not advertise an overridable root: {tool}"
        );
    }
    assert_eq!(service_tool_name("ask"), "rheo_ask");
    assert_eq!(canonical_name("rheo_read"), Some("read"));
    assert_eq!(canonical_name("write"), Some("change"));
    assert_eq!(canonical_name("rheo_nope"), None);
}

#[test]
fn call_tool_runs_help_through_the_shared_envelope() {
    let mut sessions = ToolSessions::default();
    let result =
        call_tool(&json!({"name": "help", "arguments": {}}), &mut sessions).expect("help result");
    assert_eq!(result["isError"], false);
    assert!(
        result["content"][0]["text"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
    );
}

#[test]
fn kernel_error_maps_to_distinct_jsonrpc_codes() {
    assert_eq!(
        KernelError::InvalidArgs("bad".to_string()).jsonrpc_code(),
        -32602
    );
    assert_eq!(
        KernelError::Refused("no".to_string()).jsonrpc_code(),
        -32001
    );
    assert_eq!(
        KernelError::Internal("boom".to_string()).jsonrpc_code(),
        -32603
    );
    let mut sessions = ToolSessions::default();
    let error = call_tool(&json!({"name": "read", "arguments": {}}), &mut sessions)
        .expect_err("missing path must fail");
    assert!(matches!(error, KernelError::InvalidArgs(_)), "{error:?}");
}

#[test]
fn call_tool_confined_refuses_all_escaping_paths() {
    let parent = std::env::temp_dir().join(format!("rheo-ops-confined-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    let root = parent.join("repo");
    let outside = parent.join("outside");
    std::fs::create_dir_all(&root).expect("root");
    std::fs::create_dir_all(&outside).expect("outside");
    std::fs::write(root.join("ok.md"), "# Ok\n\ninside marker\n").expect("ok");
    let secret = outside.join("secret.md");
    std::fs::write(&secret, "# Secret\n\noutside marker\n").expect("secret");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&secret, root.join("link.md")).expect("symlink");

    let mut sessions = ToolSessions::default();
    let allowed = call_tool_confined(
        &json!({"name": "read", "arguments": {"path": "ok.md"}}),
        &root,
        &mut sessions,
    )
    .expect("inside read");
    assert_eq!(allowed["isError"], false, "{allowed}");
    assert!(
        allowed["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("inside marker"))
    );

    let cases = [
        json!({"name": "read", "arguments": {"path": secret}}),
        json!({"name": "read", "arguments": {"path": "../outside/secret.md"}}),
        #[cfg(unix)]
        json!({"name": "read", "arguments": {"path": "link.md"}}),
        json!({"name": "read", "arguments": {"reads": [{"path": secret}]}}),
        json!({"name": "grep", "arguments": {"pattern": "outside", "path": outside}}),
        json!({"name": "grep", "arguments": {"pattern": "outside", "greps": [{"pattern": "outside", "path": "../outside/secret.md"}]}}),
        json!({"name": "optimize", "arguments": {"target": format!("{}:f", secret.display())}}),
        json!({"name": "optimize", "arguments": {"target": format!("fn f in {}", secret.display())}}),
        json!({"name": "change", "arguments": {"edits": [{"path": secret, "content": "nope"}]}}),
    ];
    for case in cases {
        let error = call_tool_confined(&case, &root, &mut sessions)
            .expect_err(&format!("must refuse escape: {case}"));
        assert!(
            matches!(error, KernelError::Refused(_)),
            "{case}: {error:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn native_read_and_grep_run_without_cross_root_cwd_races() {
    let parent = std::env::temp_dir().join(format!("rheo-ops-native-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    let root_a = parent.join("a");
    let root_b = parent.join("b");
    std::fs::create_dir_all(&root_a).expect("root a");
    std::fs::create_dir_all(&root_b).expect("root b");
    std::fs::write(root_a.join("note.md"), "alpha unique marker\n").expect("a");
    std::fs::write(root_b.join("note.md"), "beta unique marker\n").expect("b");

    let t1 = std::thread::spawn({
        let root_a = root_a.clone();
        move || {
            let mut sessions = ToolSessions::default();
            for _ in 0..8 {
                let read = call_tool_confined(
                    &json!({"name": "read", "arguments": {"path": "note.md"}}),
                    &root_a,
                    &mut sessions,
                )
                .expect("read a");
                assert!(
                    read["content"][0]["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("alpha unique marker")),
                    "{read}"
                );
            }
        }
    });
    let t2 = std::thread::spawn({
        let root_b = root_b.clone();
        move || {
            let mut sessions = ToolSessions::default();
            for _ in 0..8 {
                let grep = call_tool_confined(
                    &json!({"name": "grep", "arguments": {"pattern": "beta unique"}}),
                    &root_b,
                    &mut sessions,
                )
                .expect("grep b");
                assert!(
                    grep["content"][0]["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("beta unique marker")),
                    "{grep}"
                );
            }
        }
    });
    t1.join().expect("thread a");
    t2.join().expect("thread b");
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn fallback_ask_captures_output_per_root_without_cwd_races() {
    let parent = std::env::temp_dir().join(format!("rheo-ops-ask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    let root_a = parent.join("a");
    let root_b = parent.join("b");
    std::fs::create_dir_all(&root_a).expect("root a");
    std::fs::create_dir_all(&root_b).expect("root b");
    std::fs::write(root_a.join("note.md"), "alpha unique marker\n").expect("a");
    std::fs::write(root_b.join("note.md"), "beta unique marker\n").expect("b");

    let t1 = std::thread::spawn({
        let root_a = root_a.clone();
        move || {
            let mut sessions = ToolSessions::default();
            for _ in 0..4 {
                let result = call_tool_confined(
                    &json!({"name": "ask", "arguments": {"question": "read note.md"}}),
                    &root_a,
                    &mut sessions,
                )
                .expect("ask a");
                let text = result["content"][0]["text"].as_str().unwrap_or_default();
                assert_eq!(result["isError"], false, "{result}");
                assert!(text.contains("alpha unique marker"), "{text}");
                assert!(!text.contains("beta unique marker"), "{text}");
            }
        }
    });
    let t2 = std::thread::spawn({
        let root_b = root_b.clone();
        move || {
            let mut sessions = ToolSessions::default();
            for _ in 0..4 {
                let result = call_tool_confined(
                    &json!({"name": "ask", "arguments": {"question": "read note.md"}}),
                    &root_b,
                    &mut sessions,
                )
                .expect("ask b");
                let text = result["content"][0]["text"].as_str().unwrap_or_default();
                assert_eq!(result["isError"], false, "{result}");
                assert!(text.contains("beta unique marker"), "{text}");
                assert!(!text.contains("alpha unique marker"), "{text}");
            }
        }
    });
    t1.join().expect("thread a");
    t2.join().expect("thread b");
    let _ = std::fs::remove_dir_all(&parent);
}
