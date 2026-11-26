use crate::error::StratifyError;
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
    pub mcp_tool_name: &'static str,
    pub category: &'static str,
    pub formula_version: &'static str,
    pub summary: &'static str,
    pub units_note: &'static str,
}

const CATALOG: &[ScoreInfo] = &[
    ScoreInfo {
        id: "chadsvasc",
        name: "CHA2DS2-VASc",
        mcp_tool_name: "calculate_chadsvasc",
        category: "Cardiology / Anticoagulation",
        formula_version: "Lip et al. 2010",
        summary: "Annual stroke and thromboembolism risk in adult non-valvular atrial fibrillation (0-9).",
        units_note: "Age in years (18-120); sex ('male'|'female'); boolean comorbidities.",
    },
    ScoreInfo {
        id: "heart",
        name: "HEART Score",
        mcp_tool_name: "calculate_heart",
        category: "Cardiology / Chest Pain",
        formula_version: "Six et al. 2008 / Backus et al. 2013",
        summary: "6-week major adverse cardiac event (MACE) risk for undifferentiated chest pain (0-10).",
        units_note: "Age in years (18-120); risk factors count (0-6); categorical history, ECG, troponin.",
    },
    ScoreInfo {
        id: "meld-na",
        name: "MELD-Na",
        mcp_tool_name: "calculate_meld_na",
        category: "Hepatology",
        formula_version: "OPTN/UNOS 2016",
        summary: "90-day mortality risk in end-stage liver disease using bilirubin, INR, creatinine, and sodium (6-40).",
        units_note: "US units: bilirubin mg/dL, creatinine mg/dL, sodium mEq/L, INR ratio.",
    },
    ScoreInfo {
        id: "meld3",
        name: "MELD 3.0",
        mcp_tool_name: "calculate_meld3",
        category: "Hepatology",
        formula_version: "OPTN 2023 / Kim et al. 2021",
        summary: "Current OPTN liver mortality score incorporating sex, bilirubin, sodium, INR, creatinine, and albumin (6-40).",
        units_note: "US units: bilirubin mg/dL, creatinine mg/dL, sodium mEq/L, albumin g/dL, INR ratio.",
    },
];

/// Returns metadata for all registered clinical risk scores.
pub fn all_scores() -> &'static [ScoreInfo] {
    CATALOG
}

/// Finds a score catalog entry by CLI ID or MCP tool name.
pub fn find_score(id_or_tool: &str) -> Option<&'static ScoreInfo> {
    CATALOG
        .iter()
        .find(|s| s.id == id_or_tool || s.mcp_tool_name == id_or_tool)
}

/// Returns the JSON Schema for a score's exact input contract.
pub fn input_schema(score_id: &str) -> Result<Value, StratifyError> {
    let schema = match score_id {
        "chadsvasc" | "calculate_chadsvasc" => schema_for!(chadsvasc::ChadsVascInput),
        "heart" | "calculate_heart" => schema_for!(heart::HeartInput),
        "meld-na" | "calculate_meld_na" => schema_for!(meld::MeldNaInput),
        "meld3" | "meld-3" | "calculate_meld3" => schema_for!(meld::Meld3Input),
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

/// Dispatches a score calculation directly from a JSON object payload.
///
/// Used by the MCP server to guarantee exact validation and formula parity with the CLI.
pub fn calculate_from_json(score_id: &str, payload: Value) -> Result<ScoreResult, StratifyError> {
    match score_id {
        "chadsvasc" | "calculate_chadsvasc" => {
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
        "heart" | "calculate_heart" => {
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
        "meld-na" | "calculate_meld_na" => {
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
        "meld3" | "meld-3" | "calculate_meld3" => {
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
    fn every_registered_score_has_valid_object_schema() {
        assert_eq!(all_scores().len(), 4);
        for info in all_scores() {
            assert!(find_score(info.id).is_some());
            assert!(find_score(info.mcp_tool_name).is_some());
            let schema = input_schema(info.id).unwrap();
            assert_eq!(schema["type"], "object");
            assert!(schema["properties"].is_object());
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
    fn calculate_from_json_dispatches_meld3() {
        let res = calculate_from_json(
            "calculate_meld3",
            json!({
                "sex": "female",
                "bilirubin_mg_dl": 2.4,
                "inr": 1.6,
                "creatinine_mg_dl": 1.8,
                "sodium_meq_l": 131.0,
                "albumin_g_dl": 2.8,
                "dialysis": false
            }),
        )
        .unwrap();
        assert_eq!(res.score, 26.0);
    }
}
