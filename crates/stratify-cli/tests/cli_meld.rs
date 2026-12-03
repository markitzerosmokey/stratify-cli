#![allow(clippy::unwrap_used)]

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;

fn stratify() -> Command {
    Command::cargo_bin("stratify").unwrap()
}

#[test]
fn meld3_flags_us_units_json_matches_snapshot() {
    let output = stratify()
        .args([
            "meld3",
            "--variant",
            "with-albumin",
            "--age",
            "54",
            "--age-at-registration",
            "54",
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
            "--anticoagulated",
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
    assert_eq!(parsed["variant"], "with_albumin");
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
            "--variant",
            "with-albumin",
            "--age",
            "54",
            "--age-at-registration",
            "54",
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
            "--warfarin",
            "true",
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
    assert_eq!(
        parsed["flags"],
        serde_json::json!(["inr_inflated_by_anticoagulation"])
    );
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
fn meld3_without_albumin_adolescent_and_under_12_peld_refusal() {
    // Without-albumin variant works without --albumin; adolescent registered at 15 gets 7 regardless of sex
    let out = stratify()
        .args([
            "meld3",
            "--variant",
            "without-albumin",
            "--age",
            "15",
            "--age-at-registration",
            "15",
            "--sex",
            "male",
            "--bilirubin",
            "0.8mg/dL",
            "--inr",
            "1.0",
            "--creatinine",
            "0.7mg/dL",
            "--sodium",
            "139mEq/L",
            "--dialysis",
            "false",
            "--anticoagulated",
            "false",
            "--compact",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let parsed: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(parsed["variant"], "without_albumin");
    assert_eq!(parsed["score"], 7.0);

    // Under age 12 refuses calculation and points to PELD
    stratify()
        .args([
            "meld3",
            "--variant",
            "with-albumin",
            "--age",
            "10",
            "--age-at-registration",
            "10",
            "--sex",
            "female",
            "--bilirubin",
            "2.0mg/dL",
            "--inr",
            "1.4",
            "--creatinine",
            "0.9mg/dL",
            "--sodium",
            "136mEq/L",
            "--albumin",
            "3.2g/dL",
            "--dialysis",
            "false",
            "--anticoagulated",
            "false",
            "--json",
        ])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("PELD"));
}

#[test]
fn meld_na_stdin_json_with_dialysis_and_original_meld_variant() {
    let payload = r#"{
        "variant": "meld_na",
        "age": 58,
        "bilirubin": { "value": 4.0, "unit": "mg/dL" },
        "inr": 2.0,
        "creatinine": { "value": 1.2, "unit": "mg/dL" },
        "sodium": { "value": 128.0, "unit": "mEq/L" },
        "dialysis": true,
        "anticoagulated": false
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
    assert_eq!(parsed["variant"], "meld_na");
    assert_eq!(parsed["score"], 35.0);
    assert_eq!(parsed["risk_tier"], "very_high");
    assert_eq!(
        parsed["flags"],
        serde_json::json!(["legacy_allocation_score_superseded_by_meld3"])
    );

    let orig_out = stratify()
        .args([
            "meld-na",
            "--variant",
            "meld",
            "--age",
            "58",
            "--bilirubin",
            "4.0mg/dL",
            "--inr",
            "2.0",
            "--creatinine",
            "1.2mg/dL",
            "--dialysis",
            "true",
            "--anticoagulated",
            "false",
            "--compact",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let orig: Value = serde_json::from_slice(&orig_out).unwrap();
    assert_eq!(orig["variant"], "meld");
    assert_eq!(orig["score"], 33.0);
}

#[test]
fn meld3_rejects_bare_unitless_lab_flag_with_exit_code_two() {
    let stderr = stratify()
        .args([
            "meld3",
            "--variant",
            "with-albumin",
            "--age",
            "54",
            "--age-at-registration",
            "54",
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
            "--anticoagulated",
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
            "--variant",
            "with-albumin",
            "--age",
            "54",
            "--age-at-registration",
            "54",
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
            "--anticoagulated",
            "false",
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
    assert_eq!(fields, vec!["dialysis", "albumin"]);
}

#[test]
fn meld3_rejects_negative_and_mislabeled_si_values_together_with_exit_code_two() {
    let stderr = stratify()
        .args([
            "meld3",
            "--variant",
            "with-albumin",
            "--age",
            "54",
            "--age-at-registration",
            "54",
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
            "--anticoagulated",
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

#[test]
fn meld3_batch_ndjson_streams_compact_select_and_reports_invalid_records_with_code_two() {
    let valid_us = r#"{"variant":"with_albumin","age":54,"age_at_registration":54,"sex":"female","bilirubin":{"value":2.4,"unit":"mg/dL"},"inr":1.6,"creatinine":{"value":1.8,"unit":"mg/dL"},"sodium":{"value":131.0,"unit":"mEq/L"},"albumin":{"value":2.8,"unit":"g/dL"},"dialysis":false,"anticoagulated":false}"#;
    let valid_si = r#"{"variant":"with_albumin","age":54,"age_at_registration":54,"sex":"female","bilirubin":{"value":41.05,"unit":"umol/L"},"inr":1.6,"creatinine":{"value":159.12,"unit":"umol/L"},"sodium":{"value":131.0,"unit":"mmol/L"},"albumin":{"value":28.0,"unit":"g/L"},"dialysis":false,"anticoagulated":false}"#;
    let invalid_missing = r#"{"variant":"with_albumin","age":54}"#;

    // 1. All-valid batch in --compact mode exits 0 with 1 JSON line per record.
    let out = stratify()
        .args(["meld3", "--input", "-", "--batch", "--compact"])
        .write_stdin(format!("{valid_us}\n{valid_si}\n"))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let lines: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["score"], 26.0);
    assert_eq!(lines[1]["score"], 26.0);
    assert!(lines[0].get("breakdown").is_none());

    // 2. --batch --select projects only requested fields per line.
    let sel_out = stratify()
        .args([
            "meld3",
            "--input",
            "-",
            "--batch",
            "--select",
            "score,risk_tier",
        ])
        .write_stdin(format!("{valid_us}\n"))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let sel: Value = serde_json::from_slice(&sel_out).unwrap();
    assert_eq!(
        sel,
        serde_json::json!({ "score": 26.0, "risk_tier": "high" })
    );

    // 3. Mixed valid + invalid batch keeps 1:1 NDJSON output and exits with code 2.
    let mixed_out = stratify()
        .args(["meld3", "--input", "-", "--batch", "--compact"])
        .write_stdin(format!("{valid_us}\n{invalid_missing}\n"))
        .assert()
        .code(2)
        .get_output()
        .stdout
        .clone();
    let mixed: Vec<Value> = String::from_utf8(mixed_out)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(mixed.len(), 2);
    assert_eq!(mixed[0]["score"], 26.0);
    assert_eq!(mixed[1]["code"], "missing_fields");

    // 4. --batch without --input exits with code 2.
    stratify().args(["meld3", "--batch"]).assert().code(2);

    // 5. --batch --select with an unknown field fails fast once on stderr (no per-record stdout spam).
    stratify()
        .args([
            "meld3",
            "--input",
            "-",
            "--batch",
            "--select",
            "nonexistent_field",
        ])
        .write_stdin(format!("{valid_us}\n{valid_si}\n"))
        .assert()
        .code(2)
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("\"field\": \"select\""))
        .stderr(predicate::str::contains("raw_score"))
        .stderr(predicate::str::contains("notes"));
}

#[test]
fn meld3_non_finite_inr_with_missing_other_flag_reports_invalid_input_not_missing_inr() {
    let stderr = stratify()
        .args([
            "meld3",
            "--variant",
            "with-albumin",
            "--age",
            "54",
            "--age-at-registration",
            "54",
            "--sex",
            "female",
            "--bilirubin",
            "2.4mg/dL",
            "--inr",
            "NaN",
            "--creatinine",
            "1.8mg/dL",
            "--sodium",
            "131mEq/L",
            "--dialysis",
            "false",
            "--anticoagulated",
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
    assert_eq!(err["field"], "inr");
}
