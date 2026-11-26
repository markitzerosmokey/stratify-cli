#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;

fn stratify() -> Command {
    Command::cargo_bin("stratify").unwrap()
}

#[test]
fn list_json_returns_all_four_scores() {
    let output = stratify()
        .args(["list", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let scores: Vec<Value> = serde_json::from_slice(&output).unwrap();
    assert_eq!(scores.len(), 4);
    let ids: Vec<&str> = scores.iter().map(|s| s["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["chadsvasc", "heart", "meld-na", "meld3"]);
}

#[test]
fn schema_command_returns_valid_json_schema_and_rejects_unknown() {
    let output = stratify()
        .args(["schema", "meld3"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let schema: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(schema["type"], "object");
    assert!(schema["properties"]["albumin_g_dl"].is_object());

    stratify()
        .args(["schema", "unknown-score", "--json"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"unknown_score\""));
}

#[test]
fn mcp_subprocess_handles_initialize_list_and_call() {
    let session = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"integration","version":"0.1.0"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"calculate_heart","arguments":{"history":"moderately_suspicious","ecg":"non_specific_repolarization","age":58,"risk_factors":2,"atherosclerotic_disease":false,"troponin":"mildly_elevated"}}}"#,
        "\n"
    );

    let output = stratify()
        .arg("mcp")
        .write_stdin(session)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout_str = String::from_utf8(output).unwrap();
    let lines: Vec<Value> = stdout_str
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();

    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "stratify");
    assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 5);

    let tool_text = lines[2]["result"]["content"][0]["text"].as_str().unwrap();
    let score: Value = serde_json::from_str(tool_text).unwrap();
    assert_eq!(score["score_id"], "heart");
    assert_eq!(score["score"], 5.0);
    assert_eq!(score["risk_tier"], "moderate");
}
