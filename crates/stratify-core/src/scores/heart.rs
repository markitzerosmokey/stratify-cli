use crate::error::{FieldViolation, StratifyError};
use crate::types::{
    CLINICAL_DISCLAIMER, Citation, ComponentBreakdown, RiskTier, ScoreRange, ScoreResult,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Clinical suspicion of cardiac ischemia from patient history (H component).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HistorySuspicion {
    /// Non-specific or clearly non-cardiac features (0 points).
    SlightlySuspicious,
    /// Mixed or moderately suspicious ischemic features (1 point).
    ModeratelySuspicious,
    /// Typical cardiac chest pain features (2 points).
    HighlySuspicious,
}

impl HistorySuspicion {
    const fn points(self) -> u8 {
        match self {
            Self::SlightlySuspicious => 0,
            Self::ModeratelySuspicious => 1,
            Self::HighlySuspicious => 2,
        }
    }
}

impl fmt::Display for HistorySuspicion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SlightlySuspicious => f.write_str("slightly_suspicious"),
            Self::ModeratelySuspicious => f.write_str("moderately_suspicious"),
            Self::HighlySuspicious => f.write_str("highly_suspicious"),
        }
    }
}

/// Presenting ECG interpretation (E component).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EcgFinding {
    /// Normal ECG (0 points).
    Normal,
    /// Non-specific repolarization disturbance, LBBB, or paced rhythm (1 point).
    NonSpecificRepolarization,
    /// Significant ST-segment depression or elevation (2 points).
    SignificantStDeviation,
}

impl EcgFinding {
    const fn points(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::NonSpecificRepolarization => 1,
            Self::SignificantStDeviation => 2,
        }
    }
}

impl fmt::Display for EcgFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normal => f.write_str("normal"),
            Self::NonSpecificRepolarization => f.write_str("non_specific_repolarization"),
            Self::SignificantStDeviation => f.write_str("significant_st_deviation"),
        }
    }
}

/// Baseline troponin relative to local upper limit of normal (T component).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TroponinLevel {
    /// At or below the local upper limit of normal (<=1x ULN) (0 points).
    Normal,
    /// Between >1x and 3x the upper limit of normal (1 point).
    MildlyElevated,
    /// Greater than 3x the upper limit of normal (>3x ULN) (2 points).
    MarkedlyElevated,
}

impl TroponinLevel {
    const fn points(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::MildlyElevated => 1,
            Self::MarkedlyElevated => 2,
        }
    }
}

impl fmt::Display for TroponinLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Normal => f.write_str("normal (<=1x ULN)"),
            Self::MildlyElevated => f.write_str("mildly_elevated (1-3x ULN)"),
            Self::MarkedlyElevated => f.write_str("markedly_elevated (>3x ULN)"),
        }
    }
}

/// Input parameters for the HEART score for undifferentiated chest pain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeartInput {
    /// Clinical suspicion from history (`slightly_suspicious`, `moderately_suspicious`, or `highly_suspicious`).
    pub history: HistorySuspicion,
    /// Presenting ECG (`normal`, `non_specific_repolarization`, or `significant_st_deviation`).
    pub ecg: EcgFinding,
    /// Patient age in years (18..=120; <45 = 0, 45-64 = 1, >=65 = 2).
    #[schemars(range(min = 18, max = 120))]
    pub age: u8,
    /// Count of traditional cardiovascular risk factors (0..=6: HTN, hypercholesterolemia, DM, obesity BMI>30, smoking, family history).
    #[schemars(range(min = 0, max = 6))]
    pub risk_factors: u8,
    /// Known history of atherosclerotic disease (prior MI, PCI/CABG, CVA/TIA, or PAD). Automatically assigns 2 points for R.
    pub atherosclerotic_disease: bool,
    /// Initial troponin level relative to local ULN (`normal`, `mildly_elevated`, or `markedly_elevated`).
    pub troponin: TroponinLevel,
}

/// Validates all range and clinical plausibility constraints before any calculation runs.
pub fn validate(input: &HeartInput) -> Result<(), StratifyError> {
    let mut violations = Vec::new();
    if !(18..=120).contains(&input.age) {
        violations.push(FieldViolation {
            field: "age".to_string(),
            value: input.age.to_string(),
            expected: "integer between 18 and 120 years".to_string(),
            message: "HEART score is validated for adult patients aged 18 to 120 years".to_string(),
        });
    }
    if input.risk_factors > 6 {
        violations.push(FieldViolation {
            field: "risk_factors".to_string(),
            value: input.risk_factors.to_string(),
            expected: "integer between 0 and 6".to_string(),
            message: "HEART defines 6 cardiovascular risk factors (HTN, hypercholesterolemia, DM, obesity, smoking, family history)".to_string(),
        });
    }
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("heart", violations));
    }
    Ok(())
}

/// Calculates the HEART score (0-10) for 6-week MACE risk stratification.
pub fn calculate(input: &HeartInput) -> Result<ScoreResult, StratifyError> {
    validate(input)?;

    let h_pts = input.history.points();
    let e_pts = input.ecg.points();
    let a_pts = age_points(input.age);
    let r_pts = risk_factor_points(input.risk_factors, input.atherosclerotic_disease);
    let t_pts = input.troponin.points();
    let total = h_pts + e_pts + a_pts + r_pts + t_pts;

    let (risk_tier, risk_estimate, interpretation) = stratify(total);
    let breakdown = build_breakdown(input, h_pts, e_pts, a_pts, r_pts, t_pts);

    let mut notes = Vec::new();
    if input.atherosclerotic_disease && input.risk_factors < 3 {
        notes.push(
            "History of atherosclerotic disease automatically assigns 2 points for the Risk Factors (R) component."
                .to_string(),
        );
    }

    Ok(ScoreResult {
        score_id: "heart".to_string(),
        score_name: "HEART Score".to_string(),
        formula_version: "Six et al. 2008 / Backus et al. 2013".to_string(),
        score: f64::from(total),
        raw_score: None,
        score_range: ScoreRange { min: 0.0, max: 10.0 },
        risk_tier,
        risk_estimate: risk_estimate.to_string(),
        interpretation: interpretation.to_string(),
        breakdown,
        notes,
        citations: vec![
            Citation {
                authors: "Six AJ, Backus BE, Kelder JC".to_string(),
                title: "Chest pain in the emergency room: value of the HEART score".to_string(),
                journal: "Netherlands Heart Journal".to_string(),
                year: 2008,
                pmid: Some("18566672".to_string()),
            },
            Citation {
                authors: "Backus BE, Six AJ, Kelder JC, et al.".to_string(),
                title: "A prospective validation of the HEART score for chest pain patients at the emergency department".to_string(),
                journal: "International Journal of Cardiology".to_string(),
                year: 2013,
                pmid: Some("23465250".to_string()),
            },
        ],
        disclaimer: CLINICAL_DISCLAIMER.to_string(),
    })
}

const fn age_points(age: u8) -> u8 {
    match age {
        65.. => 2,
        45..=64 => 1,
        _ => 0,
    }
}

const fn risk_factor_points(risk_factors: u8, atherosclerotic_disease: bool) -> u8 {
    if atherosclerotic_disease || risk_factors >= 3 {
        2
    } else if risk_factors >= 1 {
        1
    } else {
        0
    }
}

const fn stratify(total: u8) -> (RiskTier, &'static str, &'static str) {
    match total {
        0..=3 => (
            RiskTier::Low,
            "0.9%-1.7% 6-week MACE risk",
            "Low short-term MACE risk. Candidate for early discharge with outpatient follow-up (commonly paired with serial negative troponins per HEART Pathway).",
        ),
        4..=6 => (
            RiskTier::Moderate,
            "12.0%-16.6% 6-week MACE risk",
            "Moderate short-term MACE risk. Consider hospital admission/observation, serial troponins, and non-invasive ischemia testing.",
        ),
        _ => (
            RiskTier::High,
            "50.0%-65.0% 6-week MACE risk",
            "High short-term MACE risk. Urgent hospital admission, cardiology consultation, and consideration for early invasive strategy.",
        ),
    }
}

fn build_breakdown(
    input: &HeartInput,
    h_pts: u8,
    e_pts: u8,
    a_pts: u8,
    r_pts: u8,
    t_pts: u8,
) -> Vec<ComponentBreakdown> {
    let r_input = if input.atherosclerotic_disease {
        format!(
            "{} risk factor(s) + atherosclerotic disease",
            input.risk_factors
        )
    } else {
        format!("{} risk factor(s)", input.risk_factors)
    };
    let r_note = (input.atherosclerotic_disease && input.risk_factors < 3)
        .then(|| "Atherosclerotic disease overrides to +2".to_string());

    vec![
        ComponentBreakdown {
            name: "History (H)".to_string(),
            input: input.history.to_string(),
            effective_value: None,
            contribution: f64::from(h_pts),
            note: None,
        },
        ComponentBreakdown {
            name: "ECG (E)".to_string(),
            input: input.ecg.to_string(),
            effective_value: None,
            contribution: f64::from(e_pts),
            note: None,
        },
        ComponentBreakdown {
            name: "Age (A)".to_string(),
            input: format!("{} years", input.age),
            effective_value: None,
            contribution: f64::from(a_pts),
            note: None,
        },
        ComponentBreakdown {
            name: "Risk factors (R)".to_string(),
            input: r_input,
            effective_value: None,
            contribution: f64::from(r_pts),
            note: r_note,
        },
        ComponentBreakdown {
            name: "Troponin (T)".to_string(),
            input: input.troponin.to_string(),
            effective_value: None,
            contribution: f64::from(t_pts),
            note: None,
        },
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn minimum_score_zero_is_low_risk() {
        let input = HeartInput {
            history: HistorySuspicion::SlightlySuspicious,
            ecg: EcgFinding::Normal,
            age: 35,
            risk_factors: 0,
            atherosclerotic_disease: false,
            troponin: TroponinLevel::Normal,
        };
        let res = calculate(&input).unwrap();
        assert_eq!(res.score, 0.0);
        assert_eq!(res.risk_tier, RiskTier::Low);
    }

    #[test]
    fn tier_boundaries_three_four_six_seven() {
        let low_edge = HeartInput {
            history: HistorySuspicion::ModeratelySuspicious, // 1
            ecg: EcgFinding::Normal,                         // 0
            age: 50,                                         // 1
            risk_factors: 1,                                 // 1
            atherosclerotic_disease: false,
            troponin: TroponinLevel::Normal, // 0
        };
        assert_eq!(calculate(&low_edge).unwrap().score, 3.0);
        assert_eq!(calculate(&low_edge).unwrap().risk_tier, RiskTier::Low);

        let mut mod_low_edge = low_edge;
        mod_low_edge.ecg = EcgFinding::NonSpecificRepolarization; // +1 => 4
        assert_eq!(calculate(&mod_low_edge).unwrap().score, 4.0);
        assert_eq!(
            calculate(&mod_low_edge).unwrap().risk_tier,
            RiskTier::Moderate
        );

        let mod_high_edge = HeartInput {
            history: HistorySuspicion::ModeratelySuspicious, // 1
            ecg: EcgFinding::NonSpecificRepolarization,      // 1
            age: 65,                                         // 2
            risk_factors: 2,                                 // 1
            atherosclerotic_disease: false,
            troponin: TroponinLevel::MildlyElevated, // 1
        };
        assert_eq!(calculate(&mod_high_edge).unwrap().score, 6.0);
        assert_eq!(
            calculate(&mod_high_edge).unwrap().risk_tier,
            RiskTier::Moderate
        );

        let mut high_edge = mod_high_edge;
        high_edge.troponin = TroponinLevel::MarkedlyElevated; // +1 => 7
        assert_eq!(calculate(&high_edge).unwrap().score, 7.0);
        assert_eq!(calculate(&high_edge).unwrap().risk_tier, RiskTier::High);
    }

    #[test]
    fn atherosclerotic_disease_overrides_zero_risk_factors_to_two_points() {
        let input = HeartInput {
            history: HistorySuspicion::SlightlySuspicious,
            ecg: EcgFinding::Normal,
            age: 44,
            risk_factors: 0,
            atherosclerotic_disease: true,
            troponin: TroponinLevel::Normal,
        };
        let res = calculate(&input).unwrap();
        assert_eq!(res.score, 2.0);
        assert!(!res.notes.is_empty());
    }

    #[test]
    fn maximum_score_ten_and_breakdown_matches() {
        let input = HeartInput {
            history: HistorySuspicion::HighlySuspicious,
            ecg: EcgFinding::SignificantStDeviation,
            age: 72,
            risk_factors: 4,
            atherosclerotic_disease: true,
            troponin: TroponinLevel::MarkedlyElevated,
        };
        let res = calculate(&input).unwrap();
        assert_eq!(res.score, 10.0);
        assert_eq!(res.risk_tier, RiskTier::High);
        let sum: f64 = res.breakdown.iter().map(|b| b.contribution).sum();
        assert_eq!(sum, res.score);
    }

    #[test]
    fn rejects_invalid_risk_factor_count_and_age_together() {
        let bad_both = HeartInput {
            history: HistorySuspicion::SlightlySuspicious,
            ecg: EcgFinding::Normal,
            age: 15,
            risk_factors: 7,
            atherosclerotic_disease: false,
            troponin: TroponinLevel::Normal,
        };
        assert!(matches!(
            calculate(&bad_both),
            Err(StratifyError::ImplausibleInput { ref violations, .. })
            if violations.len() == 2
                && violations[0].field == "age"
                && violations[1].field == "risk_factors"
        ));
    }
}
