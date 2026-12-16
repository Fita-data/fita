//! `fita mcp`: the server over stdio, spoken to as a client would, on the
//! demo. Synthetic data only.

mod common;

use std::io::Write;
use std::process::Stdio;

use common::*;
use serde_json::{json, Value};
use tempfile::TempDir;

fn demo() -> TempDir {
    let dir = TempDir::new().unwrap();
    ok(&["init", "p", "--demo"], dir.path());
    ok(&["run", "customers", "--project", "p"], dir.path());
    dir
}

/// Sends `requests` to `fita mcp args`, closes stdin, and returns every
/// line of stdout as JSON, the stderr and whether it exited well.
fn session(dir: &std::path::Path, args: &[&str], requests: &[Value]) -> (Vec<Value>, String, bool) {
    let mut child = command(dir)
        .arg("mcp")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for request in requests {
            writeln!(stdin, "{request}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    // Nothing but JSON-RPC on stdout: every line parses, and is 2.0.
    let lines: Vec<Value> = stdout
        .lines()
        .map(|line| {
            let message: Value = serde_json::from_str(line)
                .unwrap_or_else(|_| panic!("not JSON-RPC on stdout: {line:?}"));
            assert_eq!(message["jsonrpc"], "2.0", "{line}");
            message
        })
        .collect();
    (
        lines,
        String::from_utf8(output.stderr).unwrap(),
        output.status.success(),
    )
}

fn initialize() -> [Value; 2] {
    [
        json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "test-client", "version": "0"}
        }}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    ]
}

fn call(id: u64, tool: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
           "params": {"name": tool, "arguments": arguments}})
}

fn reply(lines: &[Value], id: u64) -> &Value {
    lines
        .iter()
        .find(|line| line["id"] == id)
        .unwrap_or_else(|| panic!("no reply to {id}: {lines:?}"))
}

#[test]
fn a_client_initializes_lists_and_calls_tools() {
    let dir = demo();
    let mut requests = initialize().to_vec();
    requests.push(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    requests.push(call(
        2,
        "search_records",
        json!({"domain": "customers", "query": "B00001008"}),
    ));
    requests.push(call(
        3,
        "get_record",
        json!({"domain": "customers", "master_id": "cus_99999"}),
    ));
    requests.push(call(4, "list_domains", json!({})));
    let (lines, stderr, success) = session(dir.path(), &["--project", "p"], &requests);
    assert!(success, "{stderr}");

    let init = &reply(&lines, 0)["result"];
    assert_eq!(init["serverInfo"]["name"], "fita");
    assert_eq!(init["protocolVersion"], "2025-11-25");
    assert!(init["instructions"]
        .as_str()
        .unwrap()
        .contains("golden record"));
    assert!(init["instructions"].as_str().unwrap().contains("customers"));

    // Every tool, read only, with an input schema.
    let tools = reply(&lines, 1)["result"]["tools"].as_array().unwrap();
    let mut listed: Vec<String> = Vec::new();
    for tool in tools {
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{tool}");
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        listed.push(format!(
            "{} ({})",
            tool["name"].as_str().unwrap(),
            tool["inputSchema"]["required"]
                .as_array()
                .map(|required| required
                    .iter()
                    .map(|name| name.as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join(", "))
                .unwrap_or_default()
        ));
    }
    listed.sort();

    let found = &reply(&lines, 2)["result"];
    assert_eq!(found["isError"], false);
    assert_eq!(found["structuredContent"]["schema_version"], 1);
    let text = found["content"][0]["text"].as_str().unwrap();

    let missing = &reply(&lines, 3)["result"];
    assert_eq!(missing["isError"], true);
    assert_eq!(
        missing["content"][0]["text"],
        "customers has no golden record cus_99999"
    );

    assert_snapshot(
        "mcp_session",
        &format!(
            "{}\n\nsearch_records B00001008:\n{text}\n",
            listed.join("\n")
        ),
    );

    // stderr names each tool, and holds no values.
    assert!(stderr.contains("fita mcp: search_records"), "{stderr}");
    assert!(!stderr.contains("B00001008"), "{stderr}");
    assert!(!stderr.contains("@"), "{stderr}");
}

#[test]
fn personal_values_are_masked_unless_allowed() {
    let dir = demo();
    let mut requests = initialize().to_vec();
    requests.push(call(
        1,
        "get_record",
        json!({"domain": "customers", "master_id": "cus_00001"}),
    ));
    let (lines, stderr, _) = session(dir.path(), &["--project", "p"], &requests);
    let email = reply(&lines, 1)["result"]["structuredContent"]["values"]["email"]["value"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(email.contains("***"), "{email}");
    assert!(!stderr.contains("personal attributes will be sent"));

    let (lines, stderr, _) = session(
        dir.path(),
        &["--project", "p", "--allow-personal"],
        &requests,
    );
    let email = reply(&lines, 1)["result"]["structuredContent"]["values"]["email"]["value"]
        .as_str()
        .unwrap();
    assert!(!email.contains("***"), "{email}");
    assert!(
        stderr.contains("personal attributes will be sent to the MCP client"),
        "{stderr}"
    );
}

#[test]
fn only_the_domains_named_are_served() {
    let dir = demo();
    let error = fails(
        &["mcp", "--project", "p", "--domain", "suppliers"],
        dir.path(),
    );
    assert!(error.contains("no domain suppliers"), "{error}");
    let mut requests = initialize().to_vec();
    requests.push(call(1, "list_domains", json!({})));
    let (lines, _, success) = session(
        dir.path(),
        &["--project", "p", "--domain", "customers"],
        &requests,
    );
    assert!(success);
    assert_eq!(
        reply(&lines, 1)["result"]["structuredContent"]["domains"][0]["name"],
        "customers"
    );
}
