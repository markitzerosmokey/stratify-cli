use crate::error::{MissingFieldSpec, StratifyError};
use crate::scores::{chadsvasc, heart, meld};
use crate::types::ScoreResult;
use schemars::schema_for;
use serde::Serialize;
use serde_json::Value;

/// Static catalog entry describing a supported clinical risk score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScoreInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub formula_version: &'static str,
    pub summary: &'static str,
    pub units_note: &'static str,
}

/// Static specification of a required clinical input field (never defaulted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequiredField {
    pub field: &'static str,
    pub expected: &'static str,
    /// True when the field must be a unit-tagged `{ "value": <number>, "unit": "<unit>" }` object.
    pub unit_tagged: bool,
}

const CATALOG: &[ScoreInfo] = &[
    ScoreInfo {
        id: "chadsvasc",
        name: "CHA2DS2-VASc",
        category: "Cardiology / Anticoagulation",
        formula_version: "Lip et al. 2010",
        summary: "Annual stroke and thromboembolism risk in adult non-valvular atrial fibrillation (0-9).",
        units_note: "Age in years (18-120); sex ('male'|'female'); explicit boolean comorbidities.",
    },
    ScoreInfo {
        id: "heart",
        name: "HEART Score",
        category: "Cardiology / Chest Pain",
        formula_version: "Six et al. 2008 / Backus et al. 2013",
        summary: "6-week major adverse cardiac event (MACE) risk for undifferentiated chest pain (0-10).",
        units_note: "Age in years (18-120); risk factors count (0-6); categorical history, ECG, troponin; explicit atherosclerotic_disease boolean.",
    },
    ScoreInfo {
        id: "meld-na",
        name: "MELD-Na",
        category: "Hepatology",
        formula_version: "OPTN/UNOS 2016",
        summary: "90-day mortality risk in end-stage liver disease using unit-tagged bilirubin, INR, creatinine, sodium, and dialysis status (6-40).",
        units_note: "Unit-tagged labs converted to canonical US units: bilirubin (mg/dL|umol/L), creatinine (mg/dL|umol/L), sodium (mEq/L|mmol/L), INR ratio, explicit dialysis boolean.",
    },
    ScoreInfo {
        id: "meld3",
        name: "MELD 3.0",
        category: "Hepatology",
        formula_version: "OPTN 2023 / Kim et al. 2021",
        summary: "Current OPTN liver mortality score incorporating sex and unit-tagged bilirubin, sodium, INR, creatinine, albumin, and dialysis status (6-40).",
        units_note: "Unit-tagged labs converted to canonical US units: bilirubin (mg/dL|umol/L), creatinine (mg/dL|umol/L), sodium (mEq/L|mmol/L), albumin (g/dL|g/L), INR ratio, explicit dialysis boolean.",
    },
];

const CHADSVASC_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "age",
        expected: "integer (18..=120 years)",
        unit_tagged: false,
    },
    RequiredField {
        field: "sex",
        expected: "string ('male' | 'female')",
        unit_tagged: false,
    },
    RequiredField {
        field: "chf",
        expected: "boolean (true | false)",
        unit_tagged: false,
    },
    RequiredField {
        field: "hypertension",
        expected: "boolean (true | false)",
        unit_tagged: false,
    },
    RequiredField {
        field: "diabetes",
        expected: "boolean (true | false)",
        unit_tagged: false,
    },
    RequiredField {
        field: "stroke_tia_thromboembolism",
        expected: "boolean (true | false)",
        unit_tagged: false,
    },
    RequiredField {
        field: "vascular_disease",
        expected: "boolean (true | false)",
        unit_tagged: false,
    },
];

const HEART_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "history",
        expected: "enum ('slightly_suspicious' | 'moderately_suspicious' | 'highly_suspicious')",
        unit_tagged: false,
    },
    RequiredField {
        field: "ecg",
        expected: "enum ('normal' | 'non_specific_repolarization' | 'significant_st_deviation')",
        unit_tagged: false,
    },
    RequiredField {
        field: "age",
        expected: "integer (18..=120 years)",
        unit_tagged: false,
    },
    RequiredField {
        field: "risk_factors",
        expected: "integer (0..=6 traditional cardiovascular risk factors)",
        unit_tagged: false,
    },
    RequiredField {
        field: "atherosclerotic_disease",
        expected: "boolean (true | false; prior MI, PCI/CABG, CVA/TIA, or PAD)",
        unit_tagged: false,
    },
    RequiredField {
        field: "troponin",
        expected: "enum ('normal' | 'mildly_elevated' | 'markedly_elevated')",
        unit_tagged: false,
    },
];

const MELD_NA_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "bilirubin",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.1..=80.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "inr",
        expected: "number (0.5..=20.0 ratio)",
        unit_tagged: false,
    },
    RequiredField {
        field: "creatinine",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.1..=30.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "sodium",
        expected: "{ value: number, unit: 'mEq/L' | 'mmol/L' } (canonical US: 95.0..=195.0 mEq/L)",
        unit_tagged: true,
    },
    RequiredField {
        field: "dialysis",
        expected: "boolean (true | false; >=2 dialysis sessions or >=24h CVVHD in past 7 days)",
        unit_tagged: false,
    },
];

const MELD3_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "sex",
        expected: "string ('male' | 'female')",
        unit_tagged: false,
    },
    RequiredField {
        field: "bilirubin",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.1..=80.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "inr",
        expected: "number (0.5..=20.0 ratio)",
        unit_tagged: false,
    },
    RequiredField {
        field: "creatinine",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.1..=30.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "sodium",
        expected: "{ value: number, unit: 'mEq/L' | 'mmol/L' } (canonical US: 95.0..=195.0 mEq/L)",
        unit_tagged: true,
    },
    RequiredField {
        field: "albumin",
        expected: "{ value: number, unit: 'g/dL' | 'g/L' } (canonical US: 0.5..=7.0 g/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "dialysis",
        expected: "boolean (true | false; >=2 dialysis sessions or >=24h CVVHD in past 7 days)",
        unit_tagged: false,
    },
];

/// Returns metadata for all registered clinical risk scores.
pub fn all_scores() -> &'static [ScoreInfo] {
    CATALOG
}

/// Finds a score catalog entry by its canonical score ID.
pub fn find_score(id: &str) -> Option<&'static ScoreInfo> {
    CATALOG.iter().find(|s| s.id == id)
}

/// Returns the exhaustive list of required fields for a score.
pub fn required_fields(score_id: &str) -> Result<&'static [RequiredField], StratifyError> {
    match score_id {
        "chadsvasc" => Ok(CHADSVASC_REQUIRED),
        "heart" => Ok(HEART_REQUIRED),
        "meld-na" => Ok(MELD_NA_REQUIRED),
        "meld3" => Ok(MELD3_REQUIRED),
        _ => Err(StratifyError::UnknownScore {
            id: score_id.to_string(),
        }),
    }
}

/// Returns the JSON Schema for a score's exact input contract.
pub fn input_schema(score_id: &str) -> Result<Value, StratifyError> {
    let schema = match score_id {
        "chadsvasc" => schema_for!(chadsvasc::ChadsVascInput),
        "heart" => schema_for!(heart::HeartInput),
        "meld-na" => schema_for!(meld::MeldNaInput),
        "meld3" => schema_for!(meld::Meld3Input),
        _ => {
            return Err(StratifyError::UnknownScore {
                id: score_id.to_string(),
            });
        }
    };

    serde_json::to_value(schema).map_err(|e| {
        StratifyError::invalid_input("schema", score_id, "valid JSON schema", e.to_string())
    })
}

/// Checks that a JSON payload is an object containing every required non-null field for `score_id`,
/// including explicit `{ "value", "unit" }` subfields for unit-tagged lab measurements.
pub fn check_required_json_fields(score_id: &str, payload: &Value) -> Result<(), StratifyError> {
    let required = required_fields(score_id)?;
    let Some(obj) = payload.as_object() else {
        return Err(StratifyError::invalid_input(
            "input",
            payload.to_string(),
            "JSON object with all required clinical fields",
            "expected a JSON object",
        ));
    };

    let mut missing = Vec::new();
    for spec in required {
        match obj.get(spec.field) {
            None | Some(Value::Null) => {
                missing.push(MissingFieldSpec {
                    field: spec.field.to_string(),
                    expected: spec.expected.to_string(),
                });
            }
            Some(val) if spec.unit_tagged => {
                let Some(lab_obj) = val.as_object() else {
                    return Err(StratifyError::invalid_input(
                        spec.field,
                        val.to_string(),
                        spec.expected,
                        "lab values must be unit-tagged objects ({ \"value\", \"unit\" }); bare untagged numbers are rejected",
                    ));
                };
                if matches!(lab_obj.get("value"), None | Some(Value::Null)) {
                    missing.push(MissingFieldSpec {
                        field: format!("{}.value", spec.field),
                        expected: format!("numeric value for {}", spec.expected),
                    });
                }
                if matches!(lab_obj.get("unit"), None | Some(Value::Null)) {
                    missing.push(MissingFieldSpec {
                        field: format!("{}.unit", spec.field),
                        expected: format!("explicit unit tag for {}", spec.expected),
                    });
                }
            }
            Some(_) => {}
        }
    }

    if !missing.is_empty() {
        return Err(StratifyError::missing_fields(score_id, missing));
    }

    Ok(())
}

/// Dispatches a pure score calculation directly from a JSON object payload.
///
/// Hard-stops with `StratifyError::MissingFields` if any required clinical input or unit tag is absent.
pub fn calculate_from_json(score_id: &str, payload: Value) -> Result<ScoreResult, StratifyError> {
    check_required_json_fields(score_id, &payload)?;

    match score_id {
        "chadsvasc" => {
            let input: chadsvasc::ChadsVascInput =
                serde_json::from_value(payload).map_err(|e| {
                    StratifyError::invalid_input(
                        "arguments",
                        score_id,
                        "valid ChadsVascInput JSON",
                        e.to_string(),
                    )
                })?;
            chadsvasc::calculate(&input)
        }
        "heart" => {
            let input: heart::HeartInput = serde_json::from_value(payload).map_err(|e| {
                StratifyError::invalid_input(
                    "arguments",
                    score_id,
                    "valid HeartInput JSON",
                    e.to_string(),
                )
            })?;
            heart::calculate(&input)
        }
        "meld-na" => {
            let input: meld::MeldNaInput = serde_json::from_value(payload).map_err(|e| {
                StratifyError::invalid_input(
                    "arguments",
                    score_id,
                    "valid MeldNaInput JSON",
                    e.to_string(),
                )
            })?;
            meld::calculate_meld_na(&input)
        }
        "meld3" => {
            let input: meld::Meld3Input = serde_json::from_value(payload).map_err(|e| {
                StratifyError::invalid_input(
                    "arguments",
                    score_id,
                    "valid Meld3Input JSON",
                    e.to_string(),
                )
            })?;
            meld::calculate_meld3(&input)
        }
        _ => Err(StratifyError::UnknownScore {
            id: score_id.to_string(),
        }),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_registered_score_requires_all_fields_in_schema() {
        assert_eq!(all_scores().len(), 4);
        for info in all_scores() {
            assert!(find_score(info.id).is_some());
            let schema = input_schema(info.id).unwrap();
            assert_eq!(schema["type"], "object");
            let props = schema["properties"].as_object().unwrap();
            let req = schema["required"].as_array().unwrap();
            assert_eq!(
                req.len(),
                props.len(),
                "score '{}' has optional/defaulted fields in JSON schema",
                info.id
            );
            let table = required_fields(info.id).unwrap();
            assert_eq!(table.len(), props.len());
            for item in table {
                assert!(
                    props.contains_key(item.field),
                    "required field '{}' missing from schema for '{}'",
                    item.field,
                    info.id
                );
                let prop = &props[item.field];
                if matches!(prop["type"].as_str(), Some("number" | "integer")) {
                    assert!(
                        prop.get("minimum").is_some() && prop.get("maximum").is_some(),
                        "numeric field '{}' in '{}' must declare minimum and maximum bounds in schema",
                        item.field,
                        info.id
                    );
                }
            }
        }
    }

    #[test]
    fn missing_or_null_fields_including_unit_subfields_hard_stop() {
        let err = calculate_from_json(
            "meld3",
            json!({
                "sex": "female",
                "bilirubin": { "value": 2.4 },
                "inr": null
            }),
        )
        .unwrap_err();

        assert!(matches!(
            err,
            StratifyError::MissingFields { ref score_id, .. } if score_id == "meld3"
        ));
        if let StratifyError::MissingFields { missing, .. } = err {
            let names: Vec<&str> = missing.iter().map(|m| m.field.as_str()).collect();
            assert_eq!(
                names,
                vec![
                    "bilirubin.unit",
                    "inr",
                    "creatinine",
                    "sodium",
                    "albumin",
                    "dialysis"
                ]
            );
        }
    }

    #[test]
    fn bare_untagged_lab_number_in_json_is_rejected() {
        let err = calculate_from_json(
            "meld-na",
            json!({
                "bilirubin": 2.4,
                "inr": 1.4,
                "creatinine": { "value": 1.2, "unit": "mg/dL" },
                "sodium": { "value": 135.0, "unit": "mEq/L" },
                "dialysis": false
            }),
        )
        .unwrap_err();

        assert!(matches!(
            err,
            StratifyError::InvalidInput { ref field, .. } if field == "bilirubin"
        ));
    }

    #[test]
    fn omitted_boolean_fields_never_default_to_false() {
        let err = calculate_from_json(
            "meld-na",
            json!({
                "bilirubin": { "value": 2.0, "unit": "mg/dL" },
                "inr": 1.4,
                "creatinine": { "value": 1.2, "unit": "mg/dL" },
                "sodium": { "value": 135.0, "unit": "mEq/L" }
            }),
        )
        .unwrap_err();

        assert!(matches!(
            err,
            StratifyError::MissingFields { ref missing, .. }
            if missing.len() == 1 && missing[0].field == "dialysis"
        ));
    }

    #[test]
    fn unknown_score_returns_unknown_score_error() {
        assert!(matches!(
            input_schema("does-not-exist"),
            Err(StratifyError::UnknownScore { .. })
        ));
    }

    #[test]
    fn calculate_from_json_dispatches_meld3_in_us_and_si_units() {
        let us = calculate_from_json(
            "meld3",
            json!({
                "sex": "female",
                "bilirubin": { "value": 2.4, "unit": "mg/dL" },
                "inr": 1.6,
                "creatinine": { "value": 1.8, "unit": "mg/dL" },
                "sodium": { "value": 131.0, "unit": "mEq/L" },
                "albumin": { "value": 2.8, "unit": "g/dL" },
                "dialysis": false
            }),
        )
        .unwrap();
        let si = calculate_from_json(
            "meld3",
            json!({
                "sex": "female",
                "bilirubin": { "value": 41.05, "unit": "µmol/L" },
                "inr": 1.6,
                "creatinine": { "value": 159.12, "unit": "umol/L" },
                "sodium": { "value": 131.0, "unit": "mmol/L" },
                "albumin": { "value": 28.0, "unit": "g/L" },
                "dialysis": false
            }),
        )
        .unwrap();
        assert_eq!(us.score, 26.0);
        assert_eq!(si.score, 26.0);
        assert_eq!(us.raw_score, si.raw_score);
    }
}
