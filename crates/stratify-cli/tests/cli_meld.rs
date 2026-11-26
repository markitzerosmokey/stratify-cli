#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;

fn stratify() -> Command {
    Command::cargo_bin("stratify").unwrap()
}

#[test]
fn meld3_flags_json_matches_snapshot() {
    let output = stratify()
        .args([
            "meld3",
            "--sex",
            "female",
            "--bilirubin",
            "2.4",
            "--inr",
            "1.6",
            "--creatinine",
            "1.8",
            "--sodium",
            "131",
            "--albumin",
            "2.8",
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
fn meld_na_stdin_json_with_dialysis() {
    let payload = r#"{
        "bilirubin_mg_dl": 4.0,
        "inr": 2.0,
        "creatinine_mg_dl": 1.2,
        "sodium_meq_l": 128.0,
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
fn meld3_rejects_si_albumin_with_exit_code_two() {
    stratify()
        .args([
            "meld3",
            "--sex",
            "male",
            "--bilirubin",
            "2.0",
            "--inr",
            "1.4",
            "--creatinine",
            "1.1",
            "--sodium",
            "135",
            "--albumin",
            "28",
            "--json",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("\"field\": \"albumin_g_dl\""))
        .stderr(predicate::str::contains("US units"));
}
