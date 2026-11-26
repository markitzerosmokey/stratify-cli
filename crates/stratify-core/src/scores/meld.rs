use crate::error::{FieldViolation, StratifyError};
use crate::types::{
    CLINICAL_DISCLAIMER, Citation, ComponentBreakdown, RiskTier, ScoreRange, ScoreResult, Sex,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Input parameters for the MELD-Na score (OPTN/UNOS 2016; US laboratory units).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MeldNaInput {
    /// Total serum bilirubin in mg/dL (US units; plausible range: 0.1..=80.0; floored at 1.0).
    #[schemars(range(min = 0.1, max = 80.0))]
    pub bilirubin_mg_dl: f64,
    /// International Normalized Ratio (plausible range: 0.5..=20.0; floored at 1.0).
    #[schemars(range(min = 0.5, max = 20.0))]
    pub inr: f64,
    /// Serum creatinine in mg/dL (US units; plausible range: 0.1..=30.0; clamped 1.0..=4.0 or set to 4.0 on dialysis).
    #[schemars(range(min = 0.1, max = 30.0))]
    pub creatinine_mg_dl: f64,
    /// Serum sodium in mEq/L (plausible range: 95.0..=195.0; clamped 125.0..=137.0).
    #[schemars(range(min = 95.0, max = 195.0))]
    pub sodium_meq_l: f64,
    /// Dialysis >=2 times in the past 7 days or CVVHD >=24 hours in the past 7 days (sets creatinine to 4.0 mg/dL).
    pub dialysis: bool,
}

/// Input parameters for the MELD 3.0 score (Kim et al. 2021 / OPTN 2023; US laboratory units; adults >=18 years).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Meld3Input {
    /// Biological sex ("male" or "female"). Female sex adds +1.33 points in adult patients (>=18 years).
    pub sex: Sex,
    /// Total serum bilirubin in mg/dL (US units; plausible range: 0.1..=80.0; floored at 1.0).
    #[schemars(range(min = 0.1, max = 80.0))]
    pub bilirubin_mg_dl: f64,
    /// International Normalized Ratio (plausible range: 0.5..=20.0; floored at 1.0).
    #[schemars(range(min = 0.5, max = 20.0))]
    pub inr: f64,
    /// Serum creatinine in mg/dL (US units; plausible range: 0.1..=30.0; clamped 1.0..=3.0 or set to 3.0 on dialysis).
    #[schemars(range(min = 0.1, max = 30.0))]
    pub creatinine_mg_dl: f64,
    /// Serum sodium in mEq/L (plausible range: 95.0..=195.0; clamped 125.0..=137.0).
    #[schemars(range(min = 95.0, max = 195.0))]
    pub sodium_meq_l: f64,
    /// Serum albumin in g/dL (US units; plausible range: 0.5..=7.0; clamped 1.5..=3.5).
    #[schemars(range(min = 0.5, max = 7.0))]
    pub albumin_g_dl: f64,
    /// Dialysis >=2 times in the past 7 days or CVVHD >=24 hours in the past 7 days (sets creatinine to 3.0 mg/dL).
    pub dialysis: bool,
}

/// Validates all MELD-Na physiologic range and plausibility bounds before any math runs.
pub fn validate_meld_na(input: &MeldNaInput) -> Result<(), StratifyError> {
    let mut violations = Vec::new();
    collect_common_lab_violations(
        input.bilirubin_mg_dl,
        input.inr,
        input.creatinine_mg_dl,
        input.sodium_meq_l,
        &mut violations,
    );
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("meld-na", violations));
    }
    Ok(())
}

/// Validates all MELD 3.0 physiologic range and plausibility bounds before any math runs.
pub fn validate_meld3(input: &Meld3Input) -> Result<(), StratifyError> {
    let mut violations = Vec::new();
    collect_common_lab_violations(
        input.bilirubin_mg_dl,
        input.inr,
        input.creatinine_mg_dl,
        input.sodium_meq_l,
        &mut violations,
    );
    check_lab(
        "albumin_g_dl",
        input.albumin_g_dl,
        0.5,
        7.0,
        "g/dL (US units, not g/L)",
        &mut violations,
    );
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("meld3", violations));
    }
    Ok(())
}

/// Calculates the historical OPTN/UNOS MELD-Na score (6-40).
pub fn calculate_meld_na(input: &MeldNaInput) -> Result<ScoreResult, StratifyError> {
    validate_meld_na(input)?;

    let mut notes = Vec::new();
    let bili_eff = clamp_floor(
        input.bilirubin_mg_dl,
        1.0,
        "Bilirubin floored at 1.0 mg/dL",
        &mut notes,
    );
    let inr_eff = clamp_floor(input.inr, 1.0, "INR floored at 1.0", &mut notes);
    let cr_eff = clamp_creatinine(input.creatinine_mg_dl, 4.0, input.dialysis, &mut notes);
    let na_eff = clamp_range(
        input.sodium_meq_l,
        125.0,
        137.0,
        "Sodium clamped to 125-137 mEq/L",
        &mut notes,
    );

    let bili_term = 3.78 * bili_eff.ln();
    let inr_term = 11.2 * inr_eff.ln();
    let cr_term = 9.57 * cr_eff.ln();
    let base_raw = bili_term + inr_term + cr_term + 6.43;
    let base_rounded = base_raw.round();

    let (raw_final, na_contrib, na_applied) = if base_rounded > 11.0 {
        let delta_na = 137.0 - na_eff;
        let adjustment = (1.32 * delta_na) - (0.033 * base_rounded * delta_na);
        (base_rounded + adjustment, adjustment, true)
    } else {
        notes.push(
            "Initial rounded MELD <= 11; per OPTN policy, sodium adjustment was not applied."
                .to_string(),
        );
        (base_raw, 0.0, false)
    };

    let final_score = raw_final.round().clamp(6.0, 40.0);
    notes.push(
        "Note: OPTN liver allocation transitioned from MELD-Na to MELD 3.0 in July 2023; use `meld3` for current allocation scoring."
            .to_string(),
    );

    let breakdown = build_meld_na_breakdown(
        input, bili_eff, inr_eff, cr_eff, na_eff, bili_term, inr_term, cr_term, na_contrib,
        na_applied,
    );

    let (risk_tier, risk_estimate, interpretation) = stratify_meld(final_score);

    Ok(ScoreResult {
        score_id: "meld-na".to_string(),
        score_name: "MELD-Na".to_string(),
        formula_version: "OPTN/UNOS 2016".to_string(),
        score: final_score,
        raw_score: Some(round2(raw_final)),
        score_range: ScoreRange {
            min: 6.0,
            max: 40.0,
        },
        risk_tier,
        risk_estimate: risk_estimate.to_string(),
        interpretation: interpretation.to_string(),
        breakdown,
        notes,
        citations: vec![
            Citation {
                authors: "Kim WR, Biggins SW, Kremers WK, et al.".to_string(),
                title:
                    "Hyponatremia and mortality among patients on the liver-transplant waiting list"
                        .to_string(),
                journal: "New England Journal of Medicine".to_string(),
                year: 2008,
                pmid: Some("18768945".to_string()),
            },
            Citation {
                authors: "Wiesner R, Edwards E, Freeman R, et al.".to_string(),
                title: "Model for end-stage liver disease (MELD) and allocation of donor livers"
                    .to_string(),
                journal: "Gastroenterology".to_string(),
                year: 2003,
                pmid: Some("12512033".to_string()),
            },
        ],
        disclaimer: CLINICAL_DISCLAIMER.to_string(),
    })
}

/// Calculates the current OPTN/UNOS MELD 3.0 score (6-40) for adults >=18 years.
pub fn calculate_meld3(input: &Meld3Input) -> Result<ScoreResult, StratifyError> {
    validate_meld3(input)?;

    let mut notes = vec!["Validated for adult patients (>=18 years) per OPTN policy.".to_string()];
    let terms = compute_meld3_terms(input, &mut notes);
    let raw = terms.raw_total();
    let final_score = raw.round().clamp(6.0, 40.0);
    let (risk_tier, risk_estimate, interpretation) = stratify_meld(final_score);

    Ok(ScoreResult {
        score_id: "meld3".to_string(),
        score_name: "MELD 3.0".to_string(),
        formula_version: "OPTN 2023 / Kim et al. 2021".to_string(),
        score: final_score,
        raw_score: Some(round2(raw)),
        score_range: ScoreRange {
            min: 6.0,
            max: 40.0,
        },
        risk_tier,
        risk_estimate: risk_estimate.to_string(),
        interpretation: interpretation.to_string(),
        breakdown: build_meld3_breakdown(input, &terms),
        notes,
        citations: vec![Citation {
            authors: "Kim WR, Mannalithara A, Heimbach JK, et al.".to_string(),
            title: "MELD 3.0: The Model for End-Stage Liver Disease Updated for the Modern Era"
                .to_string(),
            journal: "Gastroenterology".to_string(),
            year: 2021,
            pmid: Some("34481845".to_string()),
        }],
        disclaimer: CLINICAL_DISCLAIMER.to_string(),
    })
}

fn compute_meld3_terms(input: &Meld3Input, notes: &mut Vec<String>) -> Meld3Terms {
    let bili_eff = clamp_floor(
        input.bilirubin_mg_dl,
        1.0,
        "Bilirubin floored at 1.0 mg/dL",
        notes,
    );
    let inr_eff = clamp_floor(input.inr, 1.0, "INR floored at 1.0", notes);
    let cr_eff = clamp_creatinine(input.creatinine_mg_dl, 3.0, input.dialysis, notes);
    let na_eff = clamp_range(
        input.sodium_meq_l,
        125.0,
        137.0,
        "Sodium clamped to 125-137 mEq/L",
        notes,
    );
    let alb_eff = clamp_range(
        input.albumin_g_dl,
        1.5,
        3.5,
        "Albumin clamped to 1.5-3.5 g/dL",
        notes,
    );

    let ln_bili = bili_eff.ln();
    let ln_cr = cr_eff.ln();
    let delta_na = 137.0 - na_eff;
    let delta_alb = 3.5 - alb_eff;

    Meld3Terms {
        bili_eff,
        inr_eff,
        cr_eff,
        na_eff,
        alb_eff,
        female_term: if input.sex == Sex::Female { 1.33 } else { 0.0 },
        bili_term: 4.56 * ln_bili,
        na_term: 0.82 * delta_na,
        na_bili_interaction: -0.24 * delta_na * ln_bili,
        inr_term: 9.09 * inr_eff.ln(),
        cr_term: 11.14 * ln_cr,
        alb_term: 1.85 * delta_alb,
        alb_cr_interaction: -1.83 * delta_alb * ln_cr,
    }
}

struct Meld3Terms {
    bili_eff: f64,
    inr_eff: f64,
    cr_eff: f64,
    na_eff: f64,
    alb_eff: f64,
    female_term: f64,
    bili_term: f64,
    na_term: f64,
    na_bili_interaction: f64,
    inr_term: f64,
    cr_term: f64,
    alb_term: f64,
    alb_cr_interaction: f64,
}

impl Meld3Terms {
    fn raw_total(&self) -> f64 {
        6.0 + self.female_term
            + self.bili_term
            + self.na_term
            + self.na_bili_interaction
            + self.inr_term
            + self.cr_term
            + self.alb_term
            + self.alb_cr_interaction
    }
}

fn build_meld3_breakdown(input: &Meld3Input, t: &Meld3Terms) -> Vec<ComponentBreakdown> {
    vec![
        ComponentBreakdown {
            name: "Baseline intercept".to_string(),
            input: "constant".to_string(),
            effective_value: None,
            contribution: 6.0,
            note: None,
        },
        ComponentBreakdown {
            name: "Sex (female term)".to_string(),
            input: input.sex.to_string(),
            effective_value: None,
            contribution: round2(t.female_term),
            note: (input.sex == Sex::Female).then(|| "Adds +1.33 in MELD 3.0".to_string()),
        },
        ComponentBreakdown {
            name: "Total bilirubin".to_string(),
            input: format!("{:.2} mg/dL", input.bilirubin_mg_dl),
            effective_value: format_if_changed(input.bilirubin_mg_dl, t.bili_eff, "mg/dL"),
            contribution: round2(t.bili_term),
            note: None,
        },
        ComponentBreakdown {
            name: "Serum sodium".to_string(),
            input: format!("{:.1} mEq/L", input.sodium_meq_l),
            effective_value: format_if_changed(input.sodium_meq_l, t.na_eff, "mEq/L"),
            contribution: round2(t.na_term),
            note: None,
        },
        ComponentBreakdown {
            name: "Sodium x Bilirubin interaction".to_string(),
            input: format!("(137 - {:.1}) * ln({:.2})", t.na_eff, t.bili_eff),
            effective_value: None,
            contribution: round2(t.na_bili_interaction),
            note: None,
        },
        ComponentBreakdown {
            name: "INR".to_string(),
            input: format!("{:.2}", input.inr),
            effective_value: format_if_changed(input.inr, t.inr_eff, ""),
            contribution: round2(t.inr_term),
            note: None,
        },
        ComponentBreakdown {
            name: "Serum creatinine".to_string(),
            input: format_cr_input(input.creatinine_mg_dl, input.dialysis),
            effective_value: format_if_changed(input.creatinine_mg_dl, t.cr_eff, "mg/dL"),
            contribution: round2(t.cr_term),
            note: input
                .dialysis
                .then(|| "Dialysis override sets creatinine to 3.0 mg/dL".to_string()),
        },
        ComponentBreakdown {
            name: "Serum albumin".to_string(),
            input: format!("{:.2} g/dL", input.albumin_g_dl),
            effective_value: format_if_changed(input.albumin_g_dl, t.alb_eff, "g/dL"),
            contribution: round2(t.alb_term),
            note: None,
        },
        ComponentBreakdown {
            name: "Albumin x Creatinine interaction".to_string(),
            input: format!("(3.5 - {:.2}) * ln({:.2})", t.alb_eff, t.cr_eff),
            effective_value: None,
            contribution: round2(t.alb_cr_interaction),
            note: None,
        },
    ]
}

fn collect_common_lab_violations(
    bili: f64,
    inr: f64,
    cr: f64,
    na: f64,
    violations: &mut Vec<FieldViolation>,
) {
    check_lab(
        "bilirubin_mg_dl",
        bili,
        0.1,
        80.0,
        "mg/dL (US units, not umol/L)",
        violations,
    );
    check_lab("inr", inr, 0.5, 20.0, "ratio", violations);
    check_lab(
        "creatinine_mg_dl",
        cr,
        0.1,
        30.0,
        "mg/dL (US units, not umol/L)",
        violations,
    );
    check_lab("sodium_meq_l", na, 95.0, 195.0, "mEq/L", violations);
}

fn check_lab(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
    units: &str,
    violations: &mut Vec<FieldViolation>,
) {
    if !value.is_finite() || value < min || value > max {
        let reason = if !value.is_finite() {
            "laboratory value must be a finite number (NaN/Infinity rejected)"
        } else if value <= 0.0 {
            "laboratory value cannot be zero or negative"
        } else {
            "laboratory value is outside plausible physiologic bounds (verify US units and decimal placement)"
        };
        violations.push(FieldViolation {
            field: field.to_string(),
            value: format!("{value}"),
            expected: format!("finite number between {min} and {max} {units}"),
            message: reason.to_string(),
        });
    }
}

fn clamp_floor(value: f64, min: f64, note: &str, notes: &mut Vec<String>) -> f64 {
    if value < min {
        notes.push(format!("{note} (provided {value:.2})."));
        min
    } else {
        value
    }
}

fn clamp_range(value: f64, min: f64, max: f64, note: &str, notes: &mut Vec<String>) -> f64 {
    if value < min || value > max {
        notes.push(format!("{note} (provided {value:.2})."));
        value.clamp(min, max)
    } else {
        value
    }
}

fn clamp_creatinine(cr: f64, cap: f64, dialysis: bool, notes: &mut Vec<String>) -> f64 {
    if dialysis {
        notes.push(format!(
            "Dialysis override applied: serum creatinine set to {cap:.1} mg/dL."
        ));
        cap
    } else if cr < 1.0 {
        notes.push(format!(
            "Serum creatinine floored at 1.0 mg/dL (provided {cr:.2})."
        ));
        1.0
    } else if cr > cap {
        notes.push(format!(
            "Serum creatinine capped at {cap:.1} mg/dL (provided {cr:.2})."
        ));
        cap
    } else {
        cr
    }
}

fn format_if_changed(raw: f64, effective: f64, unit: &str) -> Option<String> {
    if (raw - effective).abs() > 1e-9 {
        if unit.is_empty() {
            Some(format!("{effective:.2}"))
        } else {
            Some(format!("{effective:.2} {unit}"))
        }
    } else {
        None
    }
}

fn format_cr_input(cr: f64, dialysis: bool) -> String {
    if dialysis {
        format!("{cr:.2} mg/dL (dialysis=true)")
    } else {
        format!("{cr:.2} mg/dL")
    }
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn stratify_meld(score: f64) -> (RiskTier, &'static str, &'static str) {
    if score <= 9.0 {
        (
            RiskTier::Low,
            "~1.9% estimated 90-day mortality",
            "Low short-term mortality risk. Continue routine hepatology management and surveillance.",
        )
    } else if score <= 19.0 {
        (
            RiskTier::Moderate,
            "~6.0% estimated 90-day mortality",
            "Moderate 90-day mortality risk. Refer for liver transplant evaluation if MELD >= 15 or decompensated cirrhosis is present.",
        )
    } else if score <= 29.0 {
        (
            RiskTier::High,
            "~19.6% estimated 90-day mortality",
            "High 90-day mortality risk. Active transplant center management and close monitoring for hepatic decompensation.",
        )
    } else if score <= 39.0 {
        (
            RiskTier::VeryHigh,
            "~52.6% estimated 90-day mortality",
            "Very high 90-day mortality risk. Urgent hepatology/transplant center evaluation and inpatient-level care as clinically indicated.",
        )
    } else {
        (
            RiskTier::VeryHigh,
            "~71.3% estimated 90-day mortality",
            "Critical 90-day mortality risk (score at ceiling of 40). Immediate transplant center coordination and intensive supportive care.",
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn build_meld_na_breakdown(
    input: &MeldNaInput,
    bili_eff: f64,
    inr_eff: f64,
    cr_eff: f64,
    na_eff: f64,
    bili_term: f64,
    inr_term: f64,
    cr_term: f64,
    na_contrib: f64,
    na_applied: bool,
) -> Vec<ComponentBreakdown> {
    vec![
        ComponentBreakdown {
            name: "Baseline intercept".to_string(),
            input: "constant".to_string(),
            effective_value: None,
            contribution: 6.43,
            note: None,
        },
        ComponentBreakdown {
            name: "Total bilirubin".to_string(),
            input: format!("{:.2} mg/dL", input.bilirubin_mg_dl),
            effective_value: format_if_changed(input.bilirubin_mg_dl, bili_eff, "mg/dL"),
            contribution: round2(bili_term),
            note: None,
        },
        ComponentBreakdown {
            name: "INR".to_string(),
            input: format!("{:.2}", input.inr),
            effective_value: format_if_changed(input.inr, inr_eff, ""),
            contribution: round2(inr_term),
            note: None,
        },
        ComponentBreakdown {
            name: "Serum creatinine".to_string(),
            input: format_cr_input(input.creatinine_mg_dl, input.dialysis),
            effective_value: format_if_changed(input.creatinine_mg_dl, cr_eff, "mg/dL"),
            contribution: round2(cr_term),
            note: input
                .dialysis
                .then(|| "Dialysis override sets creatinine to 4.0 mg/dL".to_string()),
        },
        ComponentBreakdown {
            name: "Serum sodium adjustment".to_string(),
            input: format!("{:.1} mEq/L", input.sodium_meq_l),
            effective_value: format_if_changed(input.sodium_meq_l, na_eff, "mEq/L"),
            contribution: round2(na_contrib),
            note: (!na_applied).then(|| "Not applied because initial MELD <= 11".to_string()),
        },
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn meld_na_all_normal_labs_floors_to_six() {
        let input = MeldNaInput {
            bilirubin_mg_dl: 0.6,
            inr: 0.9,
            creatinine_mg_dl: 0.7,
            sodium_meq_l: 140.0,
            dialysis: false,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 6.0);
        assert_eq!(res.risk_tier, RiskTier::Low);
    }

    #[test]
    fn meld_na_skips_sodium_adjustment_when_base_meld_le_11() {
        // Bili=1.5, INR=1.2, Cr=1.0 -> base_raw = 3.78*ln(1.5) + 11.2*ln(1.2) + 0 + 6.43 = 10.00 -> rounded 10 <= 11
        let input = MeldNaInput {
            bilirubin_mg_dl: 1.5,
            inr: 1.2,
            creatinine_mg_dl: 1.0,
            sodium_meq_l: 126.0,
            dialysis: false,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 10.0);
        assert!(res.notes.iter().any(|n| n.contains("<= 11")));
    }

    #[test]
    fn meld_na_reference_case_with_hyponatremia_and_dialysis() {
        // Bili=4.0, INR=2.0, dialysis=true (Cr->4.0), Na=128.0
        // base_raw = 3.78*ln(4) + 11.2*ln(2) + 9.57*ln(4) + 6.43
        //          = 5.24019 + 7.76325 + 13.26681 + 6.43 = 32.70025 -> rounded 33
        // MELD-Na  = 33 + 1.32*(9) - 0.033*33*(9) = 33 + 11.88 - 9.801 = 35.079 -> 35
        let input = MeldNaInput {
            bilirubin_mg_dl: 4.0,
            inr: 2.0,
            creatinine_mg_dl: 1.2,
            sodium_meq_l: 128.0,
            dialysis: true,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 35.0);
        assert_eq!(res.risk_tier, RiskTier::VeryHigh);
    }

    #[test]
    fn meld_na_caps_at_forty() {
        let input = MeldNaInput {
            bilirubin_mg_dl: 25.0,
            inr: 4.0,
            creatinine_mg_dl: 5.0,
            sodium_meq_l: 120.0,
            dialysis: true,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 40.0);
    }

    #[test]
    fn meld3_all_normal_male_is_six_and_female_is_seven() {
        let male = Meld3Input {
            sex: Sex::Male,
            bilirubin_mg_dl: 0.7,
            inr: 1.0,
            creatinine_mg_dl: 0.8,
            sodium_meq_l: 140.0,
            albumin_g_dl: 4.1,
            dialysis: false,
        };
        assert_eq!(calculate_meld3(&male).unwrap().score, 6.0);

        let mut female = male;
        female.sex = Sex::Female;
        // 6.0 + 1.33 = 7.33 -> rounds to 7
        let res_f = calculate_meld3(&female).unwrap();
        assert_eq!(res_f.score, 7.0);
        assert_eq!(res_f.raw_score, Some(7.33));
    }

    #[test]
    fn meld3_exact_kim_2021_formula_reference_case() {
        // Female, Bili=2.4, INR=1.6, Cr=1.8, Na=131.0, Alb=2.8, dialysis=false
        // Exact manual check:
        // 6 + 1.33 + 4.56*ln(2.4) + 0.82*(6) - 0.24*(6)*ln(2.4)
        // + 9.09*ln(1.6) + 11.14*ln(1.8) + 1.85*(0.7) - 1.83*(0.7)*ln(1.8)
        // = 6 + 1.33 + 3.99213 + 4.92 - 1.26067 + 4.27233 + 6.54794 + 1.295 - 0.75295
        // = 26.34378 -> 26
        let input = Meld3Input {
            sex: Sex::Female,
            bilirubin_mg_dl: 2.4,
            inr: 1.6,
            creatinine_mg_dl: 1.8,
            sodium_meq_l: 131.0,
            albumin_g_dl: 2.8,
            dialysis: false,
        };
        let res = calculate_meld3(&input).unwrap();
        assert_eq!(res.score, 26.0);
        assert_eq!(res.raw_score, Some(26.34));
        assert_eq!(res.risk_tier, RiskTier::High);
    }

    #[test]
    fn meld3_caps_creatinine_at_three_unlike_meld_na() {
        let cr3 = Meld3Input {
            sex: Sex::Male,
            bilirubin_mg_dl: 3.0,
            inr: 1.5,
            creatinine_mg_dl: 3.0,
            sodium_meq_l: 135.0,
            albumin_g_dl: 3.0,
            dialysis: false,
        };
        let mut cr6 = cr3.clone();
        cr6.creatinine_mg_dl = 6.0;
        assert_eq!(
            calculate_meld3(&cr3).unwrap().raw_score,
            calculate_meld3(&cr6).unwrap().raw_score
        );

        let mut dialysis_low_cr = cr3;
        dialysis_low_cr.creatinine_mg_dl = 1.1;
        dialysis_low_cr.dialysis = true;
        assert_eq!(
            calculate_meld3(&cr6).unwrap().raw_score,
            calculate_meld3(&dialysis_low_cr).unwrap().raw_score
        );
    }

    #[test]
    fn rejects_multiple_impossible_values_and_si_units_before_math() {
        // Negative bilirubin, decimal-slipped sodium, and SI albumin (28 g/L) must all be reported together.
        let bad_multi = Meld3Input {
            sex: Sex::Male,
            bilirubin_mg_dl: -2.0,
            inr: 1.5,
            creatinine_mg_dl: 120.0, // SI umol/L mistake
            sodium_meq_l: 13.5,      // decimal slip
            albumin_g_dl: 28.0,      // SI g/L mistake
            dialysis: false,
        };
        let err = calculate_meld3(&bad_multi).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 4
                && violations[0].field == "bilirubin_mg_dl"
                && violations[1].field == "creatinine_mg_dl"
                && violations[2].field == "sodium_meq_l"
                && violations[3].field == "albumin_g_dl"
        ));

        let non_finite = MeldNaInput {
            bilirubin_mg_dl: f64::NAN,
            inr: f64::INFINITY,
            creatinine_mg_dl: 0.0,
            sodium_meq_l: 136.0,
            dialysis: false,
        };
        let err_nf = calculate_meld_na(&non_finite).unwrap_err();
        assert!(matches!(
            err_nf,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 3
                && violations[0].field == "bilirubin_mg_dl"
                && violations[1].field == "inr"
                && violations[2].field == "creatinine_mg_dl"
        ));
    }
}
