#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use serde_json::Value;

fn stratify() -> Command {
    Command::cargo_bin("stratify").unwrap()
}

#[test]
fn meld3_flags_us_units_json_matches_snapshot() {
    let output = stratify()
        .args([
            "meld3",
            "--sex",
            "female",
            "--bilirubin",
            "2.4mg/dL",
            "--inr",
            "1.6",
            "--creatinine",
            "1.8mg/dL",
            "--sodium",
            "131mEq/L",
            "--albumin",
            "2.8g/dL",
            "--dialysis",
            "false",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(parsed["score_id"], "meld3");
    assert_eq!(parsed["score"], 26.0);
    assert_eq!(parsed["raw_score"], 26.34);
    assert_eq!(parsed["risk_tier"], "high");
    insta::assert_json_snapshot!("meld3_female_reference_json", parsed);
}

#[test]
fn meld3_flags_si_units_match_us_score_exactly() {
    let output = stratify()
        .args([
            "meld3",
            "--sex",
            "female",
            "--bilirubin",
            "41.05µmol/L",
            "--inr",
            "1.6",
            "--creatinine",
            "159.12umol/L",
            "--sodium",
            "131mmol/L",
            "--albumin",
            "28g/L",
            "--dialysis",
            "false",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(parsed["score"], 26.0);
    assert_eq!(parsed["raw_score"], 26.34);
    let notes = parsed["notes"].as_array().unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n.as_str().unwrap().contains("Converted bilirubin"))
    );
    assert!(
        notes
            .iter()
            .any(|n| n.as_str().unwrap().contains("Converted albumin"))
    );
}

#[test]
fn meld_na_stdin_json_with_dialysis() {
    let payload = r#"{
        "bilirubin": { "value": 4.0, "unit": "mg/dL" },
        "inr": 2.0,
        "creatinine": { "value": 1.2, "unit": "mg/dL" },
        "sodium": { "value": 128.0, "unit": "mEq/L" },
        "dialysis": true
    }"#;

    let output = stratify()
        .args(["meld-na", "--input", "-", "--compact"])
        .write_stdin(payload)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(parsed["score_id"], "meld-na");
    assert_eq!(parsed["score"], 35.0);
    assert_eq!(parsed["risk_tier"], "very_high");
}

#[test]
fn meld3_rejects_bare_unitless_lab_flag_with_exit_code_two() {
    let stderr = stratify()
        .args([
            "meld3",
            "--sex",
            "female",
            "--bilirubin",
            "2.4",
            "--inr",
            "1.6",
            "--creatinine",
            "1.8mg/dL",
            "--sodium",
            "131mEq/L",
            "--albumin",
            "2.8g/dL",
            "--dialysis",
            "false",
            "--json",
        ])
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();

    let err: Value = serde_json::from_slice(&stderr).unwrap();
    assert_eq!(err["code"], "invalid_input");
    assert_eq!(err["field"], "bilirubin");
}

#[test]
fn meld3_missing_albumin_and_dialysis_hard_stop() {
    let stderr = stratify()
        .args([
            "meld3",
            "--sex",
            "female",
            "--bilirubin",
            "2.4mg/dL",
            "--inr",
            "1.6",
            "--creatinine",
            "1.8mg/dL",
            "--sodium",
            "131mEq/L",
            "--json",
        ])
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();

    let err: Value = serde_json::from_slice(&stderr).unwrap();
    assert_eq!(err["code"], "missing_fields");
    assert_eq!(err["score_id"], "meld3");
    let fields: Vec<&str> = err["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["field"].as_str().unwrap())
        .collect();
    assert_eq!(fields, vec!["albumin", "dialysis"]);
}

#[test]
fn meld3_rejects_negative_and_mislabeled_si_values_together_with_exit_code_two() {
    let stderr = stratify()
        .args([
            "meld3",
            "--sex",
            "male",
            "--bilirubin",
            "-2.0mg/dL",
            "--inr",
            "1.4",
            "--creatinine",
            "120mg/dL",
            "--sodium",
            "13.5mEq/L",
            "--albumin",
            "28g/dL",
            "--dialysis",
            "false",
            "--json",
        ])
        .assert()
        .code(2)
        .get_output()
        .stderr
        .clone();

    let err: Value = serde_json::from_slice(&stderr).unwrap();
    assert_eq!(err["code"], "implausible_input");
    assert_eq!(err["score_id"], "meld3");
    let fields: Vec<&str> = err["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["field"].as_str().unwrap())
        .collect();
    assert_eq!(fields, vec!["bilirubin", "creatinine", "sodium", "albumin"]);
}
