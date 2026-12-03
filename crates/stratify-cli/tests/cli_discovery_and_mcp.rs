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
    assert_eq!(
        scores[0]["variants"],
        serde_json::json!(["chadsvasc", "chadsva"])
    );
    assert_eq!(
        scores[1]["variants"],
        serde_json::json!(["heart_pathway", "classic"])
    );
    assert_eq!(
        scores[2]["variants"],
        serde_json::json!(["meld_na", "meld"])
    );
    assert_eq!(
        scores[3]["variants"],
        serde_json::json!(["with_albumin", "without_albumin"])
    );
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
    assert!(schema["properties"]["albumin"].is_object());
    assert!(schema["properties"]["variant"].is_object());
    assert_eq!(schema["then"]["required"], serde_json::json!(["albumin"]));

    let chads_out = stratify()
        .args(["schema", "chadsvasc"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let chads_schema: Value = serde_json::from_slice(&chads_out).unwrap();
    assert!(chads_schema["properties"]["variant"].is_object());
    assert!(chads_schema["properties"]["sex"].is_object());
    assert_eq!(chads_schema["then"]["required"], serde_json::json!(["sex"]));

    let heart_out = stratify()
        .args(["schema", "heart"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let heart_schema: Value = serde_json::from_slice(&heart_out).unwrap();
    assert!(heart_schema["properties"]["variant"].is_object());

    let meld_na_out = stratify()
        .args(["schema", "meld-na"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let meld_na_schema: Value = serde_json::from_slice(&meld_na_out).unwrap();
    assert!(meld_na_schema["properties"]["variant"].is_object());
    assert!(meld_na_schema["properties"]["sodium"].is_object());
    assert_eq!(
        meld_na_schema["then"]["required"],
        serde_json::json!(["sodium"])
    );

    stratify()
        .args(["schema", "unknown-score", "--json"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"unknown_score\""));

    // CLI subcommand aliases also resolve cleanly in `schema`.
    for (alias, expected_title) in [
        ("chadsva", "ChadsVascInput"),
        ("meld", "MeldNaInput"),
        ("meld-3", "Meld3Input"),
    ] {
        let alias_out = stratify()
            .args(["schema", alias])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let alias_schema: Value = serde_json::from_slice(&alias_out).unwrap();
        assert_eq!(alias_schema["title"], expected_title);
    }
}

#[test]
fn list_rejects_select_and_select_conflicts_with_compact() {
    stratify()
        .args(["list", "--select", "id"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"field\": \"select\""));

    stratify()
        .args(["chadsvasc", "--compact", "--select", "score"])
        .assert()
        .code(2);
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
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"calculate_heart","arguments":{"variant":"heart_pathway","history":"moderately_suspicious","ecg":"non_specific_repolarization","age":58,"risk_factors":2,"atherosclerotic_disease":false,"troponin":"mildly_elevated","stemi":false}}}"#,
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

#[test]
fn mcp_rejects_batch_flag_with_exit_code_two() {
    stratify()
        .args(["mcp", "--batch"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"field\": \"batch\""));
}
