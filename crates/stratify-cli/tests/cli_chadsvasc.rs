#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;

fn stratify() -> Command {
    Command::cargo_bin("stratify").unwrap()
}

#[test]
fn chadsvasc_flags_json_output_matches_expected() {
    let output = stratify()
        .args([
            "chadsvasc",
            "--age",
            "72",
            "--sex",
            "female",
            "--hypertension",
            "--diabetes",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(parsed["score_id"], "chadsvasc");
    assert_eq!(parsed["score"], 4.0);
    assert_eq!(parsed["risk_tier"], "high");
    insta::assert_json_snapshot!("chadsvasc_72f_htn_dm_json", parsed);
}

#[test]
fn chadsvasc_compact_and_select_modes() {
    let compact_out = stratify()
        .args([
            "chadsvasc",
            "--age",
            "68",
            "--sex",
            "male",
            "--hypertension",
            "--compact",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let compact: Value = serde_json::from_slice(&compact_out).unwrap();
    assert_eq!(compact["score"], 2.0);
    assert!(compact.get("breakdown").is_none());
    assert!(compact.get("disclaimer").is_some());

    let select_out = stratify()
        .args([
            "chadsvasc",
            "--age",
            "68",
            "--sex",
            "male",
            "--hypertension",
            "--select",
            "score,risk_tier",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let selected: Value = serde_json::from_slice(&select_out).unwrap();
    assert_eq!(selected["score"], 2.0);
    assert_eq!(selected["risk_tier"], "high");
    assert_eq!(selected.as_object().unwrap().len(), 2);
}

#[test]
fn chadsvasc_stdin_json_input_works() {
    let payload = r#"{"age":76,"sex":"male","chf":true,"hypertension":true,"diabetes":false,"stroke_tia_thromboembolism":true,"vascular_disease":false}"#;

    let output = stratify()
        .args(["chadsvasc", "--input", "-", "--select", "score,risk_tier"])
        .write_stdin(payload)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    // Age >=75 (+2) + CHF (+1) + HTN (+1) + Stroke (+2) = 6
    assert_eq!(parsed["score"], 6.0);
    assert_eq!(parsed["risk_tier"], "high");
}

#[test]
fn chadsvasc_invalid_age_exits_with_code_two_and_json_error() {
    stratify()
        .args(["chadsvasc", "--age", "12", "--sex", "male", "--json"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"code\": \"invalid_input\""))
        .stderr(predicate::str::contains("\"field\": \"age\""));
}

#[test]
fn chadsvasc_unknown_select_field_exits_with_code_two() {
    stratify()
        .args([
            "chadsvasc",
            "--age",
            "65",
            "--sex",
            "male",
            "--select",
            "nonexistent",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"field\": \"select\""));
}
