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
            "--variant",
            "heart-pathway",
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
            "--stemi",
            "false",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(parsed["score_id"], "heart");
    assert_eq!(parsed["variant"], "heart_pathway");
    assert_eq!(parsed["score"], 5.0);
    assert_eq!(parsed["risk_tier"], "moderate");
    insta::assert_json_snapshot!("heart_moderate_json", parsed);
}

#[test]
fn heart_stemi_refuses_and_positive_troponin_overrides_low_score_in_compact_mode() {
    stratify()
        .args([
            "heart",
            "--variant",
            "heart-pathway",
            "--history",
            "high",
            "--ecg",
            "st-deviation",
            "--age",
            "52",
            "--risk-factors",
            "1",
            "--atherosclerotic-disease",
            "false",
            "--troponin",
            "normal",
            "--stemi",
            "true",
            "--json",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"field\": \"stemi\""))
        .stderr(predicate::str::contains("reperfusion"));

    let low_score_high_trop = stratify()
        .args([
            "heart",
            "--variant",
            "heart-pathway",
            "--history",
            "slightly",
            "--ecg",
            "normal",
            "--age",
            "32",
            "--risk-factors",
            "0",
            "--atherosclerotic-disease",
            "false",
            "--troponin",
            "marked",
            "--stemi",
            "false",
            "--compact",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&low_score_high_trop).unwrap();
    assert_eq!(parsed["variant"], "heart_pathway");
    assert_eq!(parsed["score"], 2.0);
    assert_eq!(parsed["risk_tier"], "high");
    assert_eq!(
        parsed["flags"],
        serde_json::json!([
            "elevated_troponin_overrides_low_heart_score",
            "markedly_elevated_troponin"
        ])
    );

    let classic_low = stratify()
        .args([
            "heart",
            "--variant",
            "classic",
            "--history",
            "slightly",
            "--ecg",
            "normal",
            "--age",
            "32",
            "--risk-factors",
            "0",
            "--atherosclerotic-disease",
            "false",
            "--troponin",
            "marked",
            "--stemi",
            "false",
            "--compact",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let parsed_classic: Value = serde_json::from_slice(&classic_low).unwrap();
    assert_eq!(parsed_classic["variant"], "classic");
    assert_eq!(parsed_classic["score"], 2.0);
    assert_eq!(parsed_classic["risk_tier"], "low");
    assert_eq!(
        parsed_classic["flags"],
        serde_json::json!([
            "elevated_troponin_with_low_classic_heart_score",
            "markedly_elevated_troponin"
        ])
    );
}

#[test]
fn heart_stdin_json_with_atherosclerotic_override() {
    let payload = r#"{
        "variant": "heart_pathway",
        "history": "highly_suspicious",
        "ecg": "significant_st_deviation",
        "age": 68,
        "risk_factors": 0,
        "atherosclerotic_disease": true,
        "troponin": "normal",
        "stemi": false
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
    assert_eq!(parsed["score"], 8.0);
    assert_eq!(parsed["risk_tier"], "high");
}

#[test]
fn heart_omitted_booleans_and_variant_hard_stop() {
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
    let fields: Vec<&str> = err["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["field"].as_str().unwrap())
        .collect();
    assert_eq!(fields, vec!["variant", "atherosclerotic_disease", "stemi"]);
}

#[test]
fn heart_invalid_risk_factors_exits_with_code_two() {
    stratify()
        .args([
            "heart",
            "--variant",
            "heart-pathway",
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
            "--stemi",
            "false",
            "--json",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"field\": \"risk_factors\""));
}
