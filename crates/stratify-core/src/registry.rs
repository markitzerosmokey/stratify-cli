use crate::error::{MissingFieldSpec, StratifyError};
use crate::scores::{chadsvasc, heart, meld};
use crate::types::{CompactScoreResult, ScoreResult};
use schemars::schema_for;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::sync::OnceLock;

fn is_empty_slice(slice: &&[&str]) -> bool {
    slice.is_empty()
}

/// Static catalog entry describing a supported clinical risk score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScoreInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub formula_version: &'static str,
    #[serde(skip_serializing_if = "is_empty_slice")]
    pub variants: &'static [&'static str],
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
        name: "CHA2DS2-VASc / CHA2DS2-VA",
        category: "Cardiology / Anticoagulation",
        formula_version: "Lip et al. 2010 / Friberg et al. 2012 / 2023 ACC/AHA (chadsvasc) & 2024 ESC (chadsva)",
        variants: &["chadsvasc", "chadsva"],
        summary: "Annual stroke and thromboembolism risk in adult non-valvular atrial fibrillation supporting explicit chadsvasc (0-9) and 2024 ESC chadsva (0-8) variants, valvular AF hard-stop, and HCM/amyloidosis override.",
        units_note: "Variant ('chadsvasc'|'chadsva'), age in years (18-120); sex ('male'|'female', required in chadsvasc); explicit boolean comorbidities, valvular_af exclusion, and hcm_or_amyloidosis override.",
    },
    ScoreInfo {
        id: "heart",
        name: "HEART Score",
        category: "Cardiology / Chest Pain",
        formula_version: "Six et al. 2008 / Backus et al. 2013 / HEART Pathway (2015)",
        variants: &["heart_pathway", "classic"],
        summary: "6-week major adverse cardiac event (MACE) risk for undifferentiated non-STEMI chest pain (0-10) supporting explicit heart_pathway (troponin/ST overrides) and classic (Six 2008 / Backus 2013 numeric) variants, with STEMI hard-stop.",
        units_note: "Variant ('heart_pathway'|'classic'), age in years (18-120); risk factors count (0-6); categorical history, ECG, troponin; explicit atherosclerotic_disease and stemi booleans.",
    },
    ScoreInfo {
        id: "meld-na",
        name: "MELD-Na / MELD",
        category: "Hepatology",
        formula_version: "OPTN/UNOS Policy 9.1 (2016, meld_na) & OPTN 2002 / Kamath 2001 (meld)",
        variants: &["meld_na", "meld"],
        summary: "Legacy 90-day liver mortality score for ages >=12 supporting explicit meld_na (with sodium) and original meld (without sodium) variants, dialysis override, and anticoagulation confounder flag (6-40).",
        units_note: "Variant ('meld_na'|'meld'), age >=12 years (under 12 -> PELD); unit-tagged bilirubin (mg/dL|umol/L), creatinine (mg/dL|umol/L), sodium (mEq/L|mmol/L; required in meld_na), INR ratio, explicit dialysis and anticoagulated booleans.",
    },
    ScoreInfo {
        id: "meld3",
        name: "MELD 3.0",
        category: "Hepatology",
        formula_version: "OPTN Policy 9.1.D (2023) / Kim et al. 2021",
        variants: &["with_albumin", "without_albumin"],
        summary: "Current OPTN 90-day liver mortality score for ages >=12 supporting with_albumin and without_albumin variants, adolescent (<18 at registration) 7.33 rule, dialysis override, and anticoagulation flag (6-40).",
        units_note: "Variant ('with_albumin'|'without_albumin'), age >=12 (under 12 -> PELD), age_at_registration, sex, unit-tagged bilirubin, creatinine, sodium, albumin (required in with_albumin), INR, explicit dialysis and anticoagulated booleans.",
    },
];

const CHADSVASC_UNCONDITIONAL_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "variant",
        expected: "enum ('chadsvasc' | 'chadsva')",
        unit_tagged: false,
    },
    RequiredField {
        field: "age",
        expected: "integer (18..=120 years)",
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
    RequiredField {
        field: "valvular_af",
        expected: "boolean (true | false; moderate-to-severe mitral stenosis or mechanical heart valve)",
        unit_tagged: false,
    },
    RequiredField {
        field: "hcm_or_amyloidosis",
        expected: "boolean (true | false; hypertrophic cardiomyopathy or cardiac amyloidosis)",
        unit_tagged: false,
    },
];

const CHADSVASC_SEX_FIELD: RequiredField = RequiredField {
    field: "sex",
    expected: "string ('male' | 'female'; required for chadsvasc variant)",
    unit_tagged: false,
};

const HEART_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "variant",
        expected: "enum ('heart_pathway' | 'classic')",
        unit_tagged: false,
    },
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
    RequiredField {
        field: "stemi",
        expected: "boolean (true | false; acute ST-segment elevation MI excluded from HEART)",
        unit_tagged: false,
    },
];

const MELD_NA_UNCONDITIONAL_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "variant",
        expected: "enum ('meld_na' | 'meld')",
        unit_tagged: false,
    },
    RequiredField {
        field: "age",
        expected: "integer (12..=120 years; <12 must use PELD)",
        unit_tagged: false,
    },
    RequiredField {
        field: "bilirubin",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.0..=60.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "inr",
        expected: "number (0.5..=20.0 ratio)",
        unit_tagged: false,
    },
    RequiredField {
        field: "creatinine",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.01..=40.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "dialysis",
        expected: "boolean (true | false; >=2 dialysis sessions or >=24h CVVHD within 7 days prior to Cr test)",
        unit_tagged: false,
    },
    RequiredField {
        field: "anticoagulated",
        expected: "boolean (true | false; on warfarin or systemic anticoagulant inflating INR)",
        unit_tagged: false,
    },
];

const MELD_NA_SODIUM_FIELD: RequiredField = RequiredField {
    field: "sodium",
    expected: "{ value: number, unit: 'mEq/L' | 'mmol/L' } (canonical US: 100.0..=200.0 mEq/L; required for meld_na variant)",
    unit_tagged: true,
};

const MELD3_UNCONDITIONAL_REQUIRED: &[RequiredField] = &[
    RequiredField {
        field: "variant",
        expected: "enum ('with_albumin' | 'without_albumin')",
        unit_tagged: false,
    },
    RequiredField {
        field: "age",
        expected: "integer (12..=120 years; <12 must use PELD)",
        unit_tagged: false,
    },
    RequiredField {
        field: "age_at_registration",
        expected: "integer (0..=120 years, <= age; pass current age if not waitlisted)",
        unit_tagged: false,
    },
    RequiredField {
        field: "sex",
        expected: "string ('male' | 'female')",
        unit_tagged: false,
    },
    RequiredField {
        field: "bilirubin",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.0..=60.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "inr",
        expected: "number (0.5..=20.0 ratio)",
        unit_tagged: false,
    },
    RequiredField {
        field: "creatinine",
        expected: "{ value: number, unit: 'mg/dL' | 'umol/L' } (canonical US: 0.01..=40.0 mg/dL)",
        unit_tagged: true,
    },
    RequiredField {
        field: "sodium",
        expected: "{ value: number, unit: 'mEq/L' | 'mmol/L' } (canonical US: 100.0..=200.0 mEq/L)",
        unit_tagged: true,
    },
    RequiredField {
        field: "dialysis",
        expected: "boolean (true | false; >=2 dialysis sessions or >=24h CVVHD within 7 days prior to Cr test)",
        unit_tagged: false,
    },
    RequiredField {
        field: "anticoagulated",
        expected: "boolean (true | false; on warfarin or systemic anticoagulant inflating INR)",
        unit_tagged: false,
    },
];

const MELD3_ALBUMIN_FIELD: RequiredField = RequiredField {
    field: "albumin",
    expected: "{ value: number, unit: 'g/dL' | 'g/L' } (canonical US: 0.5..=9.9 g/dL; required for with_albumin variant)",
    unit_tagged: true,
};

/// Returns metadata for all registered clinical risk scores.
pub fn all_scores() -> &'static [ScoreInfo] {
    CATALOG
}

/// Finds a score catalog entry by its canonical score ID.
pub fn find_score(id: &str) -> Option<&'static ScoreInfo> {
    CATALOG.iter().find(|s| s.id == id)
}

/// Returns the list of unconditionally required fields for a score.
pub fn required_fields(score_id: &str) -> Result<&'static [RequiredField], StratifyError> {
    match score_id {
        "chadsvasc" => Ok(CHADSVASC_UNCONDITIONAL_REQUIRED),
        "heart" => Ok(HEART_REQUIRED),
        "meld-na" => Ok(MELD_NA_UNCONDITIONAL_REQUIRED),
        "meld3" => Ok(MELD3_UNCONDITIONAL_REQUIRED),
        _ => Err(StratifyError::UnknownScore {
            id: score_id.to_string(),
        }),
    }
}

/// Returns a cached reference to the JSON Schema for a score's exact input contract.
pub fn input_schema_ref(score_id: &str) -> Result<&'static Value, StratifyError> {
    static CHADSVASC_SCHEMA: OnceLock<Value> = OnceLock::new();
    static HEART_SCHEMA: OnceLock<Value> = OnceLock::new();
    static MELD_NA_SCHEMA: OnceLock<Value> = OnceLock::new();
    static MELD3_SCHEMA: OnceLock<Value> = OnceLock::new();

    match score_id {
        "chadsvasc" => Ok(CHADSVASC_SCHEMA.get_or_init(|| {
            build_schema_value("chadsvasc", schema_for!(chadsvasc::ChadsVascInput))
        })),
        "heart" => Ok(HEART_SCHEMA
            .get_or_init(|| build_schema_value("heart", schema_for!(heart::HeartInput)))),
        "meld-na" => Ok(MELD_NA_SCHEMA
            .get_or_init(|| build_schema_value("meld-na", schema_for!(meld::MeldNaInput)))),
        "meld3" => {
            Ok(MELD3_SCHEMA
                .get_or_init(|| build_schema_value("meld3", schema_for!(meld::Meld3Input))))
        }
        _ => Err(StratifyError::UnknownScore {
            id: score_id.to_string(),
        }),
    }
}

/// Returns the cached pretty-printed JSON Schema string for a score's input contract.
pub fn input_schema_pretty_json(score_id: &str) -> Result<&'static str, StratifyError> {
    static CHADSVASC_PRETTY: OnceLock<String> = OnceLock::new();
    static HEART_PRETTY: OnceLock<String> = OnceLock::new();
    static MELD_NA_PRETTY: OnceLock<String> = OnceLock::new();
    static MELD3_PRETTY: OnceLock<String> = OnceLock::new();

    let cell = match score_id {
        "chadsvasc" => &CHADSVASC_PRETTY,
        "heart" => &HEART_PRETTY,
        "meld-na" => &MELD_NA_PRETTY,
        "meld3" => &MELD3_PRETTY,
        _ => {
            return Err(StratifyError::UnknownScore {
                id: score_id.to_string(),
            });
        }
    };
    let schema = input_schema_ref(score_id)?;
    Ok(cell
        .get_or_init(|| serde_json::to_string_pretty(schema).unwrap_or_else(|_| "{}".to_string()))
        .as_str())
}

/// Returns the JSON Schema for a score's exact input contract.
pub fn input_schema(score_id: &str) -> Result<Value, StratifyError> {
    input_schema_ref(score_id).cloned()
}

fn build_schema_value(score_id: &str, schema: schemars::Schema) -> Value {
    let mut value = serde_json::to_value(schema).unwrap_or_else(|_| json!({ "type": "object" }));
    if let Some(obj) = value.as_object_mut() {
        let conditional = match score_id {
            "chadsvasc" => Some(("chadsvasc", "sex")),
            "meld-na" => Some(("meld_na", "sodium")),
            "meld3" => Some(("with_albumin", "albumin")),
            _ => None,
        };
        if let Some((variant_val, req_field)) = conditional {
            obj.insert(
                "if".to_string(),
                json!({
                    "properties": { "variant": { "const": variant_val } },
                    "required": ["variant"]
                }),
            );
            obj.insert(
                "then".to_string(),
                json!({
                    "required": [req_field],
                    "properties": {
                        req_field: { "not": { "type": "null" } }
                    }
                }),
            );
        }
    }
    value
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
        check_single_field(obj, *spec, &mut missing)?;
    }

    let variant_str = obj.get("variant").and_then(Value::as_str);

    match score_id {
        "chadsvasc" if variant_str == Some("chadsvasc") => {
            check_single_field(obj, CHADSVASC_SEX_FIELD, &mut missing)?;
        }
        "meld-na" => {
            check_conditional_unit_field(
                obj,
                variant_str == Some("meld_na"),
                MELD_NA_SODIUM_FIELD,
                &mut missing,
            )?;
        }
        "meld3" => {
            check_conditional_unit_field(
                obj,
                variant_str == Some("with_albumin"),
                MELD3_ALBUMIN_FIELD,
                &mut missing,
            )?;
        }
        _ => {}
    }

    if !missing.is_empty() {
        return Err(StratifyError::missing_fields(score_id, missing));
    }

    Ok(())
}

fn check_conditional_unit_field(
    obj: &serde_json::Map<String, Value>,
    is_required: bool,
    spec: RequiredField,
    missing: &mut Vec<MissingFieldSpec>,
) -> Result<(), StratifyError> {
    if is_required {
        check_single_field(obj, spec, missing)?;
    } else if let Some(val) = obj.get(spec.field)
        && !val.is_null()
    {
        validate_unit_tagged_subfield(spec, val, missing)?;
    }
    Ok(())
}

fn check_single_field(
    obj: &serde_json::Map<String, Value>,
    spec: RequiredField,
    missing: &mut Vec<MissingFieldSpec>,
) -> Result<(), StratifyError> {
    match obj.get(spec.field) {
        None | Some(Value::Null) => {
            missing.push(MissingFieldSpec {
                field: spec.field.to_string(),
                expected: spec.expected.to_string(),
            });
        }
        Some(val) if spec.unit_tagged => {
            validate_unit_tagged_subfield(spec, val, missing)?;
        }
        Some(_) => {}
    }
    Ok(())
}

fn validate_unit_tagged_subfield(
    spec: RequiredField,
    val: &Value,
    missing: &mut Vec<MissingFieldSpec>,
) -> Result<(), StratifyError> {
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
    Ok(())
}

fn deserialize_for_score<T: DeserializeOwned>(
    score_id: &str,
    raw_json: &str,
    expected_type: &str,
) -> Result<T, StratifyError> {
    serde_json::from_str::<T>(raw_json)
        .map_err(|err| classify_raw_json_error(score_id, raw_json, expected_type, &err))
}

/// Dispatches a fast compact score calculation directly from a raw JSON string payload without
/// building breakdown rows, notes, citations, or an intermediate `serde_json::Value` DOM on the happy path.
pub fn calculate_compact_from_json_str(
    score_id: &str,
    raw_json: &str,
) -> Result<CompactScoreResult, StratifyError> {
    match score_id {
        "chadsvasc" => {
            let input: chadsvasc::ChadsVascInput =
                deserialize_for_score(score_id, raw_json, "valid ChadsVascInput JSON")?;
            chadsvasc::calculate_compact(&input)
        }
        "heart" => {
            let input: heart::HeartInput =
                deserialize_for_score(score_id, raw_json, "valid HeartInput JSON")?;
            heart::calculate_compact(&input)
        }
        "meld-na" => {
            let input: meld::MeldNaInput =
                deserialize_for_score(score_id, raw_json, "valid MeldNaInput JSON")?;
            meld::calculate_meld_na_compact(&input)
        }
        "meld3" => {
            let input: meld::Meld3Input =
                deserialize_for_score(score_id, raw_json, "valid Meld3Input JSON")?;
            meld::calculate_meld3_compact(&input)
        }
        _ => Err(StratifyError::UnknownScore {
            id: score_id.to_string(),
        }),
    }
}

/// Dispatches a pure score calculation directly from a raw JSON string payload without
/// allocating an intermediate `serde_json::Value` DOM on the happy path.
///
/// Hard-stops with `StratifyError::MissingFields` or `StratifyError::InvalidInput` on any
/// missing field, missing unit tag, bare number, or malformed JSON — identical to `calculate_from_json`.
pub fn calculate_from_json_str(
    score_id: &str,
    raw_json: &str,
) -> Result<ScoreResult, StratifyError> {
    match score_id {
        "chadsvasc" => {
            let input: chadsvasc::ChadsVascInput =
                deserialize_for_score(score_id, raw_json, "valid ChadsVascInput JSON")?;
            chadsvasc::calculate(&input)
        }
        "heart" => {
            let input: heart::HeartInput =
                deserialize_for_score(score_id, raw_json, "valid HeartInput JSON")?;
            heart::calculate(&input)
        }
        "meld-na" => {
            let input: meld::MeldNaInput =
                deserialize_for_score(score_id, raw_json, "valid MeldNaInput JSON")?;
            meld::calculate_meld_na(&input)
        }
        "meld3" => {
            let input: meld::Meld3Input =
                deserialize_for_score(score_id, raw_json, "valid Meld3Input JSON")?;
            meld::calculate_meld3(&input)
        }
        _ => Err(StratifyError::UnknownScore {
            id: score_id.to_string(),
        }),
    }
}

#[cold]
#[inline(never)]
fn classify_raw_json_error(
    score_id: &str,
    raw_json: &str,
    expected_type: &str,
    serde_err: &serde_json::Error,
) -> StratifyError {
    match serde_json::from_str::<Value>(raw_json) {
        Ok(payload) => match check_required_json_fields(score_id, &payload) {
            Err(err) => err,
            Ok(()) => StratifyError::invalid_input(
                "arguments",
                score_id,
                expected_type,
                serde_err.to_string(),
            ),
        },
        Err(parse_err) => {
            StratifyError::invalid_input("input", "<payload>", "valid JSON", parse_err.to_string())
        }
    }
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
    fn every_registered_score_enforces_strict_schema_and_bounds() {
        assert_eq!(all_scores().len(), 4);
        for info in all_scores() {
            assert!(find_score(info.id).is_some());
            let schema = input_schema(info.id).unwrap();
            assert_eq!(schema["type"], "object");
            let props = schema["properties"].as_object().unwrap();
            let req = schema["required"].as_array().unwrap();
            let table = required_fields(info.id).unwrap();

            match info.id {
                "chadsvasc" => {
                    // In CHA2DS2-VASc / CHA2DS2-VA, `sex` is conditionally required (and non-null) via `if/then` when variant == `chadsvasc`.
                    assert_eq!(req.len() + 1, props.len());
                    assert_eq!(table.len() + 1, props.len());
                    assert_eq!(schema["then"]["required"], json!(["sex"]));
                    assert_eq!(
                        schema["then"]["properties"]["sex"],
                        json!({ "not": { "type": "null" } })
                    );
                }
                "meld-na" => {
                    // In MELD-Na / MELD, `sodium` is conditionally required (and non-null) via `if/then` when variant == `meld_na`.
                    assert_eq!(req.len() + 1, props.len());
                    assert_eq!(table.len() + 1, props.len());
                    assert_eq!(schema["then"]["required"], json!(["sodium"]));
                    assert_eq!(
                        schema["then"]["properties"]["sodium"],
                        json!({ "not": { "type": "null" } })
                    );
                }
                "meld3" => {
                    // In MELD 3.0, `albumin` is conditionally required (and non-null) via `if/then` when variant == `with_albumin`.
                    assert_eq!(req.len() + 1, props.len());
                    assert_eq!(table.len() + 1, props.len());
                    assert_eq!(schema["then"]["required"], json!(["albumin"]));
                    assert_eq!(
                        schema["then"]["properties"]["albumin"],
                        json!({ "not": { "type": "null" } })
                    );
                }
                _ => {
                    assert_eq!(
                        req.len(),
                        props.len(),
                        "score '{}' has optional/defaulted fields in JSON schema",
                        info.id
                    );
                    assert_eq!(table.len(), props.len());
                }
            }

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
    fn missing_or_null_fields_including_unit_subfields_and_conditional_variant_fields_hard_stop() {
        let err = calculate_from_json(
            "meld3",
            json!({
                "variant": "with_albumin",
                "age": 50,
                "age_at_registration": 50,
                "sex": "female",
                "bilirubin": { "value": 2.4 },
                "inr": null
            }),
        )
        .unwrap_err();

        if let StratifyError::MissingFields { missing, .. } = err {
            let names: Vec<&str> = missing.iter().map(|m| m.field.as_str()).collect();
            assert_eq!(
                names,
                vec![
                    "bilirubin.unit",
                    "inr",
                    "creatinine",
                    "sodium",
                    "dialysis",
                    "anticoagulated",
                    "albumin"
                ]
            );
        } else {
            unreachable!("expected MissingFields");
        }

        // Omitting `variant` in meld3 does NOT implicitly assume `with_albumin` when reporting missing fields.
        let err_no_variant = calculate_from_json(
            "meld3",
            json!({
                "age": 50,
                "age_at_registration": 50,
                "sex": "female",
                "bilirubin": { "value": 1.0, "unit": "mg/dL" },
                "inr": 1.0,
                "creatinine": { "value": 1.0, "unit": "mg/dL" },
                "sodium": { "value": 137.0, "unit": "mEq/L" },
                "dialysis": false,
                "anticoagulated": false
            }),
        )
        .unwrap_err();
        if let StratifyError::MissingFields { missing, .. } = err_no_variant {
            let names: Vec<&str> = missing.iter().map(|m| m.field.as_str()).collect();
            assert_eq!(names, vec!["variant"]);
        } else {
            unreachable!("expected MissingFields");
        }

        // Without albumin variant succeeds without `albumin` field!
        let ok_no_alb = calculate_from_json(
            "meld3",
            json!({
                "variant": "without_albumin",
                "age": 50,
                "age_at_registration": 50,
                "sex": "female",
                "bilirubin": { "value": 1.0, "unit": "mg/dL" },
                "inr": 1.0,
                "creatinine": { "value": 1.0, "unit": "mg/dL" },
                "sodium": { "value": 137.0, "unit": "mEq/L" },
                "dialysis": false,
                "anticoagulated": false
            }),
        )
        .unwrap();
        assert_eq!(ok_no_alb.score, 7.0);
        assert_eq!(ok_no_alb.variant.as_deref(), Some("without_albumin"));
    }

    #[test]
    fn chadsvasc_variants_enforce_explicit_variant_and_conditional_sex() {
        // CHA2DS2-VASc requires explicit `variant`; `chadsvasc` requires `sex`, `chadsva` does not.
        let chads_missing_variant = calculate_from_json(
            "chadsvasc",
            json!({
                "age": 70,
                "chf": false,
                "hypertension": true,
                "diabetes": false,
                "stroke_tia_thromboembolism": false,
                "vascular_disease": false,
                "valvular_af": false,
                "hcm_or_amyloidosis": false
            }),
        )
        .unwrap_err();
        if let StratifyError::MissingFields { missing, .. } = chads_missing_variant {
            let names: Vec<&str> = missing.iter().map(|m| m.field.as_str()).collect();
            assert_eq!(names, vec!["variant"]);
        } else {
            unreachable!("expected MissingFields");
        }

        let chads_missing_sex = calculate_from_json(
            "chadsvasc",
            json!({
                "variant": "chadsvasc",
                "age": 70,
                "chf": false,
                "hypertension": true,
                "diabetes": false,
                "stroke_tia_thromboembolism": false,
                "vascular_disease": false,
                "valvular_af": false,
                "hcm_or_amyloidosis": false
            }),
        )
        .unwrap_err();
        if let StratifyError::MissingFields { missing, .. } = chads_missing_sex {
            let names: Vec<&str> = missing.iter().map(|m| m.field.as_str()).collect();
            assert_eq!(names, vec!["sex"]);
        } else {
            unreachable!("expected MissingFields");
        }

        let chadsva_ok = calculate_from_json(
            "chadsvasc",
            json!({
                "variant": "chadsva",
                "age": 70,
                "chf": false,
                "hypertension": true,
                "diabetes": false,
                "stroke_tia_thromboembolism": false,
                "vascular_disease": false,
                "valvular_af": false,
                "hcm_or_amyloidosis": false
            }),
        )
        .unwrap();
        assert_eq!(chadsva_ok.score, 2.0);
        assert_eq!(chadsva_ok.variant.as_deref(), Some("chadsva"));
        assert_eq!(chadsva_ok.score_range.max, 8.0);
    }

    #[test]
    fn bare_untagged_lab_number_in_json_is_rejected() {
        let err = calculate_from_json(
            "meld-na",
            json!({
                "variant": "meld_na",
                "age": 55,
                "bilirubin": 2.4,
                "inr": 1.4,
                "creatinine": { "value": 1.2, "unit": "mg/dL" },
                "sodium": { "value": 135.0, "unit": "mEq/L" },
                "dialysis": false,
                "anticoagulated": false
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
                "variant": "meld_na",
                "age": 55,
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
            if missing.len() == 2
                && missing[0].field == "dialysis"
                && missing[1].field == "anticoagulated"
        ));
    }

    #[test]
    fn meld_na_and_heart_variants_are_explicit_and_never_defaulted() {
        let mna_missing_var = calculate_from_json(
            "meld-na",
            json!({
                "age": 55,
                "bilirubin": { "value": 3.86, "unit": "mg/dL" },
                "inr": 1.0,
                "creatinine": { "value": 1.0, "unit": "mg/dL" },
                "dialysis": false,
                "anticoagulated": false
            }),
        )
        .unwrap_err();
        if let StratifyError::MissingFields { missing, .. } = mna_missing_var {
            let names: Vec<&str> = missing.iter().map(|m| m.field.as_str()).collect();
            assert_eq!(names, vec!["variant"]);
        } else {
            unreachable!("expected MissingFields");
        }

        let meld_orig = calculate_from_json(
            "meld-na",
            json!({
                "variant": "meld",
                "age": 55,
                "bilirubin": { "value": 3.86, "unit": "mg/dL" },
                "inr": 1.0,
                "creatinine": { "value": 1.0, "unit": "mg/dL" },
                "dialysis": false,
                "anticoagulated": false
            }),
        )
        .unwrap();
        assert_eq!(meld_orig.variant.as_deref(), Some("meld"));
        assert_eq!(meld_orig.score, 12.0);

        let heart_missing_var = calculate_from_json(
            "heart",
            json!({
                "history": "slightly_suspicious",
                "ecg": "normal",
                "age": 35,
                "risk_factors": 0,
                "atherosclerotic_disease": false,
                "troponin": "normal",
                "stemi": false
            }),
        )
        .unwrap_err();
        if let StratifyError::MissingFields { missing, .. } = heart_missing_var {
            let names: Vec<&str> = missing.iter().map(|m| m.field.as_str()).collect();
            assert_eq!(names, vec!["variant"]);
        } else {
            unreachable!("expected MissingFields");
        }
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
                "variant": "with_albumin",
                "age": 54,
                "age_at_registration": 54,
                "sex": "female",
                "bilirubin": { "value": 2.4, "unit": "mg/dL" },
                "inr": 1.6,
                "creatinine": { "value": 1.8, "unit": "mg/dL" },
                "sodium": { "value": 131.0, "unit": "mEq/L" },
                "albumin": { "value": 2.8, "unit": "g/dL" },
                "dialysis": false,
                "anticoagulated": false
            }),
        )
        .unwrap();
        let si = calculate_from_json(
            "meld3",
            json!({
                "variant": "with_albumin",
                "age": 54,
                "age_at_registration": 54,
                "sex": "female",
                "bilirubin": { "value": 41.05, "unit": "µmol/L" },
                "inr": 1.6,
                "creatinine": { "value": 159.12, "unit": "umol/L" },
                "sodium": { "value": 131.0, "unit": "mmol/L" },
                "albumin": { "value": 28.0, "unit": "g/L" },
                "dialysis": false,
                "anticoagulated": false
            }),
        )
        .unwrap();
        assert_eq!(us.score, 26.0);
        assert_eq!(si.score, 26.0);
        assert_eq!(us.raw_score, si.raw_score);
    }

    #[test]
    fn json_str_and_compact_fast_paths_match_full_dispatch_on_valid_and_error_inputs() {
        let cases: &[(&str, &str)] = &[
            (
                "chadsvasc",
                r#"{"variant":"chadsvasc","age":72,"sex":"female","chf":false,"hypertension":true,"diabetes":true,"stroke_tia_thromboembolism":false,"vascular_disease":false,"valvular_af":false,"hcm_or_amyloidosis":false}"#,
            ),
            (
                "heart",
                r#"{"variant":"heart_pathway","history":"moderately_suspicious","ecg":"non_specific_repolarization","age":58,"risk_factors":2,"atherosclerotic_disease":false,"troponin":"mildly_elevated","stemi":false}"#,
            ),
            (
                "meld-na",
                r#"{"variant":"meld_na","age":58,"bilirubin":{"value":4.0,"unit":"mg/dL"},"inr":2.0,"creatinine":{"value":1.2,"unit":"mg/dL"},"sodium":{"value":128.0,"unit":"mEq/L"},"dialysis":true,"anticoagulated":true}"#,
            ),
            (
                "meld3",
                r#"{"variant":"with_albumin","age":54,"age_at_registration":54,"sex":"female","bilirubin":{"value":41.05,"unit":"umol/L"},"inr":1.6,"creatinine":{"value":159.12,"unit":"umol/L"},"sodium":{"value":131.0,"unit":"mmol/L"},"albumin":{"value":28.0,"unit":"g/L"},"dialysis":false,"anticoagulated":false}"#,
            ),
        ];

        for &(score_id, raw) in cases {
            let val: Value = serde_json::from_str(raw).unwrap();
            let from_val = calculate_from_json(score_id, val).unwrap();
            let from_str = calculate_from_json_str(score_id, raw).unwrap();
            let compact = calculate_compact_from_json_str(score_id, raw).unwrap();

            assert_eq!(from_str, from_val, "full mismatch for {score_id}");
            assert_eq!(
                compact,
                from_val.to_compact(),
                "compact mismatch for {score_id}"
            );
        }

        // Error parity: missing fields, bare number, and malformed JSON.
        let missing_raw = r#"{"variant":"with_albumin","age":50,"age_at_registration":50,"sex":"female","bilirubin":{"value":2.4},"inr":null}"#;
        let err_val =
            calculate_from_json("meld3", serde_json::from_str(missing_raw).unwrap()).unwrap_err();
        let err_str = calculate_from_json_str("meld3", missing_raw).unwrap_err();
        let err_compact = calculate_compact_from_json_str("meld3", missing_raw).unwrap_err();
        assert_eq!(err_str, err_val);
        assert_eq!(err_compact, err_val);

        let bare_raw = r#"{"variant":"meld_na","age":55,"bilirubin":2.4,"inr":1.4,"creatinine":{"value":1.2,"unit":"mg/dL"},"sodium":{"value":135.0,"unit":"mEq/L"},"dialysis":false,"anticoagulated":false}"#;
        let bare_val =
            calculate_from_json("meld-na", serde_json::from_str(bare_raw).unwrap()).unwrap_err();
        assert_eq!(
            calculate_from_json_str("meld-na", bare_raw).unwrap_err(),
            bare_val
        );

        assert!(matches!(
            calculate_from_json_str("meld3", "{not-json"),
            Err(StratifyError::InvalidInput { ref field, .. }) if field == "input"
        ));
    }
}
