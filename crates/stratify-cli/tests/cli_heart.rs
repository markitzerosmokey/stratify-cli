#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;

fn stratify() -> Command {
    Command::cargo_bin("stratify").unwrap()
}

#[test]
fn heart_flags_json_output_matches_snapshot() {
    let output = stratify()
        .args([
            "heart",
            "--history",
            "moderate",
            "--ecg",
            "non-specific",
            "--age",
            "58",
            "--risk-factors",
            "2",
            "--atherosclerotic-disease",
            "false",
            "--troponin",
            "mild",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(parsed["score_id"], "heart");
    assert_eq!(parsed["score"], 5.0);
    assert_eq!(parsed["risk_tier"], "moderate");
    insta::assert_json_snapshot!("heart_moderate_json", parsed);
}

#[test]
fn heart_stdin_json_with_atherosclerotic_override() {
    let payload = r#"{
        "history": "highly_suspicious",
        "ecg": "significant_st_deviation",
        "age": 68,
        "risk_factors": 0,
        "atherosclerotic_disease": true,
        "troponin": "normal"
    }"#;

    let output = stratify()
        .args(["heart", "--input", "-", "--compact"])
        .write_stdin(payload)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    // 2 + 2 + 2 + 2 (atherosclerotic override) + 0 = 8
    assert_eq!(parsed["score"], 8.0);
    assert_eq!(parsed["risk_tier"], "high");
}

#[test]
fn heart_omitted_atherosclerotic_disease_hard_stops() {
    let stderr = stratify()
        .args([
            "heart",
            "--history",
            "moderate",
            "--ecg",
            "normal",
            "--age",
            "58",
            "--risk-factors",
            "1",
            "--troponin",
            "normal",
            "--json",
        ])
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();

    let err: Value = serde_json::from_slice(&stderr).unwrap();
    assert_eq!(err["code"], "missing_fields");
    assert_eq!(err["missing"][0]["field"], "atherosclerotic_disease");
}

#[test]
fn heart_invalid_risk_factors_exits_with_code_two() {
    stratify()
        .args([
            "heart",
            "--history",
            "slightly",
            "--ecg",
            "normal",
            "--age",
            "40",
            "--risk-factors",
            "9",
            "--atherosclerotic-disease",
            "false",
            "--troponin",
            "normal",
            "--json",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"field\": \"risk_factors\""));
}
