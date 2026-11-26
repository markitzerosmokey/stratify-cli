use crate::error::{FieldViolation, StratifyError};
use crate::types::{
    CLINICAL_DISCLAIMER, Citation, ComponentBreakdown, RiskTier, ScoreRange, ScoreResult, Sex,
};
use crate::units::{Albumin, Bilirubin, Creatinine, Sodium};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Input parameters for the MELD-Na score (OPTN/UNOS 2016; unit-tagged labs converted to canonical US units).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MeldNaInput {
    /// Total serum bilirubin with explicit unit (`"mg/dL"` or `"umol/L"`). Canonical US range: 0.1..=80.0 mg/dL; floored at 1.0.
    pub bilirubin: Bilirubin,
    /// International Normalized Ratio (dimensionless ratio; plausible range: 0.5..=20.0; floored at 1.0).
    #[schemars(range(min = 0.5, max = 20.0))]
    pub inr: f64,
    /// Serum creatinine with explicit unit (`"mg/dL"` or `"umol/L"`). Canonical US range: 0.1..=30.0 mg/dL; clamped 1.0..=4.0 or 4.0 on dialysis.
    pub creatinine: Creatinine,
    /// Serum sodium with explicit unit (`"mEq/L"` or `"mmol/L"`). Canonical US range: 95.0..=195.0 mEq/L; clamped 125.0..=137.0.
    pub sodium: Sodium,
    /// Dialysis >=2 times in the past 7 days or CVVHD >=24 hours in the past 7 days (sets creatinine to 4.0 mg/dL).
    pub dialysis: bool,
}

/// Input parameters for the MELD 3.0 score (Kim et al. 2021 / OPTN 2023; unit-tagged labs; adults >=18 years).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Meld3Input {
    /// Biological sex ("male" or "female"). Female sex adds +1.33 points in adult patients (>=18 years).
    pub sex: Sex,
    /// Total serum bilirubin with explicit unit (`"mg/dL"` or `"umol/L"`). Canonical US range: 0.1..=80.0 mg/dL; floored at 1.0.
    pub bilirubin: Bilirubin,
    /// International Normalized Ratio (dimensionless ratio; plausible range: 0.5..=20.0; floored at 1.0).
    #[schemars(range(min = 0.5, max = 20.0))]
    pub inr: f64,
    /// Serum creatinine with explicit unit (`"mg/dL"` or `"umol/L"`). Canonical US range: 0.1..=30.0 mg/dL; clamped 1.0..=3.0 or 3.0 on dialysis.
    pub creatinine: Creatinine,
    /// Serum sodium with explicit unit (`"mEq/L"` or `"mmol/L"`). Canonical US range: 95.0..=195.0 mEq/L; clamped 125.0..=137.0.
    pub sodium: Sodium,
    /// Serum albumin with explicit unit (`"g/dL"` or `"g/L"`). Canonical US range: 0.5..=7.0 g/dL; clamped 1.5..=3.5.
    pub albumin: Albumin,
    /// Dialysis >=2 times in the past 7 days or CVVHD >=24 hours in the past 7 days (sets creatinine to 3.0 mg/dL).
    pub dialysis: bool,
}

/// Validates all MELD-Na physiologic bounds (after canonical US unit conversion) before any math runs.
pub fn validate_meld_na(input: &MeldNaInput) -> Result<(), StratifyError> {
    let mut violations = Vec::new();
    collect_common_lab_violations(
        input.bilirubin,
        input.inr,
        input.creatinine,
        input.sodium,
        &mut violations,
    );
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("meld-na", violations));
    }
    Ok(())
}

/// Validates all MELD 3.0 physiologic bounds (after canonical US unit conversion) before any math runs.
pub fn validate_meld3(input: &Meld3Input) -> Result<(), StratifyError> {
    let mut violations = Vec::new();
    collect_common_lab_violations(
        input.bilirubin,
        input.inr,
        input.creatinine,
        input.sodium,
        &mut violations,
    );
    check_tagged_lab(
        "albumin",
        input.albumin.to_string(),
        input.albumin.to_g_dl(),
        0.5,
        7.0,
        "g/dL (canonical US)",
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
    let terms = compute_meld_na_terms(input, &mut notes);
    let final_score = terms.raw_final.round().clamp(6.0, 40.0);
    notes.push(
        "Note: OPTN liver allocation transitioned from MELD-Na to MELD 3.0 in July 2023; use `meld3` for current allocation scoring."
            .to_string(),
    );

    let (risk_tier, risk_estimate, interpretation) = stratify_meld(final_score);

    Ok(ScoreResult {
        score_id: "meld-na".to_string(),
        score_name: "MELD-Na".to_string(),
        formula_version: "OPTN/UNOS 2016".to_string(),
        score: final_score,
        raw_score: Some(round2(terms.raw_final)),
        score_range: ScoreRange {
            min: 6.0,
            max: 40.0,
        },
        risk_tier,
        risk_estimate: risk_estimate.to_string(),
        interpretation: interpretation.to_string(),
        breakdown: build_meld_na_breakdown(input, &terms),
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

fn compute_meld_na_terms(input: &MeldNaInput, notes: &mut Vec<String>) -> MeldNaTerms {
    let bili_us = convert_with_note(
        "bilirubin",
        &input.bilirubin.to_string(),
        input.bilirubin.to_mg_dl(),
        "mg/dL",
        input.bilirubin.is_canonical(),
        notes,
    );
    let cr_us = convert_with_note(
        "creatinine",
        &input.creatinine.to_string(),
        input.creatinine.to_mg_dl(),
        "mg/dL",
        input.creatinine.is_canonical(),
        notes,
    );
    let na_us = convert_with_note(
        "sodium",
        &input.sodium.to_string(),
        input.sodium.to_meq_l(),
        "mEq/L",
        input.sodium.is_canonical(),
        notes,
    );

    let bili_eff = clamp_floor(bili_us, 1.0, "Bilirubin floored at 1.0 mg/dL", notes);
    let inr_eff = clamp_floor(input.inr, 1.0, "INR floored at 1.0", notes);
    let cr_eff = clamp_creatinine(cr_us, 4.0, input.dialysis, notes);
    let na_eff = clamp_range(
        na_us,
        125.0,
        137.0,
        "Sodium clamped to 125-137 mEq/L",
        notes,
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

    MeldNaTerms {
        bili_us,
        cr_us,
        na_us,
        bili_eff,
        inr_eff,
        cr_eff,
        na_eff,
        bili_term,
        inr_term,
        cr_term,
        na_contrib,
        na_applied,
        raw_final,
    }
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
    let bili_us = convert_with_note(
        "bilirubin",
        &input.bilirubin.to_string(),
        input.bilirubin.to_mg_dl(),
        "mg/dL",
        input.bilirubin.is_canonical(),
        notes,
    );
    let cr_us = convert_with_note(
        "creatinine",
        &input.creatinine.to_string(),
        input.creatinine.to_mg_dl(),
        "mg/dL",
        input.creatinine.is_canonical(),
        notes,
    );
    let na_us = convert_with_note(
        "sodium",
        &input.sodium.to_string(),
        input.sodium.to_meq_l(),
        "mEq/L",
        input.sodium.is_canonical(),
        notes,
    );
    let alb_us = convert_with_note(
        "albumin",
        &input.albumin.to_string(),
        input.albumin.to_g_dl(),
        "g/dL",
        input.albumin.is_canonical(),
        notes,
    );

    let bili_eff = clamp_floor(bili_us, 1.0, "Bilirubin floored at 1.0 mg/dL", notes);
    let inr_eff = clamp_floor(input.inr, 1.0, "INR floored at 1.0", notes);
    let cr_eff = clamp_creatinine(cr_us, 3.0, input.dialysis, notes);
    let na_eff = clamp_range(
        na_us,
        125.0,
        137.0,
        "Sodium clamped to 125-137 mEq/L",
        notes,
    );
    let alb_eff = clamp_range(alb_us, 1.5, 3.5, "Albumin clamped to 1.5-3.5 g/dL", notes);

    let ln_bili = bili_eff.ln();
    let ln_cr = cr_eff.ln();
    let delta_na = 137.0 - na_eff;
    let delta_alb = 3.5 - alb_eff;

    Meld3Terms {
        bili_us,
        cr_us,
        na_us,
        alb_us,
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

struct MeldNaTerms {
    bili_us: f64,
    cr_us: f64,
    na_us: f64,
    bili_eff: f64,
    inr_eff: f64,
    cr_eff: f64,
    na_eff: f64,
    bili_term: f64,
    inr_term: f64,
    cr_term: f64,
    na_contrib: f64,
    na_applied: bool,
    raw_final: f64,
}

struct Meld3Terms {
    bili_us: f64,
    cr_us: f64,
    na_us: f64,
    alb_us: f64,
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
            input: input.bilirubin.to_string(),
            effective_value: effective_lab_display(
                t.bili_us,
                t.bili_eff,
                "mg/dL",
                input.bilirubin.is_canonical(),
            ),
            contribution: round2(t.bili_term),
            note: None,
        },
        ComponentBreakdown {
            name: "Serum sodium".to_string(),
            input: input.sodium.to_string(),
            effective_value: effective_lab_display(
                t.na_us,
                t.na_eff,
                "mEq/L",
                input.sodium.is_canonical(),
            ),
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
            input: format_cr_input(input.creatinine, input.dialysis),
            effective_value: effective_lab_display(
                t.cr_us,
                t.cr_eff,
                "mg/dL",
                input.creatinine.is_canonical(),
            ),
            contribution: round2(t.cr_term),
            note: input
                .dialysis
                .then(|| "Dialysis override sets creatinine to 3.0 mg/dL".to_string()),
        },
        ComponentBreakdown {
            name: "Serum albumin".to_string(),
            input: input.albumin.to_string(),
            effective_value: effective_lab_display(
                t.alb_us,
                t.alb_eff,
                "g/dL",
                input.albumin.is_canonical(),
            ),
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

fn build_meld_na_breakdown(input: &MeldNaInput, t: &MeldNaTerms) -> Vec<ComponentBreakdown> {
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
            input: input.bilirubin.to_string(),
            effective_value: effective_lab_display(
                t.bili_us,
                t.bili_eff,
                "mg/dL",
                input.bilirubin.is_canonical(),
            ),
            contribution: round2(t.bili_term),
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
            input: format_cr_input(input.creatinine, input.dialysis),
            effective_value: effective_lab_display(
                t.cr_us,
                t.cr_eff,
                "mg/dL",
                input.creatinine.is_canonical(),
            ),
            contribution: round2(t.cr_term),
            note: input
                .dialysis
                .then(|| "Dialysis override sets creatinine to 4.0 mg/dL".to_string()),
        },
        ComponentBreakdown {
            name: "Serum sodium adjustment".to_string(),
            input: input.sodium.to_string(),
            effective_value: effective_lab_display(
                t.na_us,
                t.na_eff,
                "mEq/L",
                input.sodium.is_canonical(),
            ),
            contribution: round2(t.na_contrib),
            note: (!t.na_applied).then(|| "Not applied because initial MELD <= 11".to_string()),
        },
    ]
}

fn collect_common_lab_violations(
    bili: Bilirubin,
    inr: f64,
    cr: Creatinine,
    na: Sodium,
    violations: &mut Vec<FieldViolation>,
) {
    check_tagged_lab(
        "bilirubin",
        bili.to_string(),
        bili.to_mg_dl(),
        0.1,
        80.0,
        "mg/dL (canonical US)",
        violations,
    );
    check_tagged_lab("inr", format!("{inr}"), inr, 0.5, 20.0, "ratio", violations);
    check_tagged_lab(
        "creatinine",
        cr.to_string(),
        cr.to_mg_dl(),
        0.1,
        30.0,
        "mg/dL (canonical US)",
        violations,
    );
    check_tagged_lab(
        "sodium",
        na.to_string(),
        na.to_meq_l(),
        95.0,
        195.0,
        "mEq/L (canonical US)",
        violations,
    );
}

fn check_tagged_lab(
    field: &str,
    display_value: String,
    canonical_value: f64,
    min: f64,
    max: f64,
    canonical_units: &str,
    violations: &mut Vec<FieldViolation>,
) {
    if !canonical_value.is_finite() || canonical_value < min || canonical_value > max {
        let reason = if !canonical_value.is_finite() {
            "laboratory value must be a finite number (NaN/Infinity rejected)"
        } else if canonical_value <= 0.0 {
            "laboratory value cannot be zero or negative"
        } else {
            "laboratory value is outside plausible physiologic bounds after canonical US conversion (verify value and unit tag)"
        };
        violations.push(FieldViolation {
            field: field.to_string(),
            value: display_value,
            expected: format!("finite number between {min} and {max} {canonical_units}"),
            message: reason.to_string(),
        });
    }
}

fn convert_with_note(
    label: &str,
    raw_display: &str,
    canonical: f64,
    canonical_unit: &str,
    is_canonical: bool,
    notes: &mut Vec<String>,
) -> f64 {
    if !is_canonical {
        notes.push(format!(
            "Converted {label} from {raw_display} to canonical US {canonical:.2} {canonical_unit}."
        ));
    }
    canonical
}

fn effective_lab_display(
    canonical_raw: f64,
    effective: f64,
    canonical_unit: &str,
    is_canonical: bool,
) -> Option<String> {
    if !is_canonical || (canonical_raw - effective).abs() > 1e-9 {
        Some(format!("{effective:.2} {canonical_unit}"))
    } else {
        None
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

fn format_cr_input(cr: Creatinine, dialysis: bool) -> String {
    if dialysis {
        format!("{cr} (dialysis=true)")
    } else {
        cr.to_string()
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::units::{BILIRUBIN_UMOL_PER_MG_DL, CREATININE_UMOL_PER_MG_DL};

    #[test]
    fn meld_na_all_normal_labs_floors_to_six() {
        let input = MeldNaInput {
            bilirubin: Bilirubin::mg_dl(0.6),
            inr: 0.9,
            creatinine: Creatinine::mg_dl(0.7),
            sodium: Sodium::meq_l(140.0),
            dialysis: false,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 6.0);
        assert_eq!(res.risk_tier, RiskTier::Low);
    }

    #[test]
    fn meld_na_skips_sodium_adjustment_when_base_meld_le_11() {
        let input = MeldNaInput {
            bilirubin: Bilirubin::mg_dl(1.5),
            inr: 1.2,
            creatinine: Creatinine::mg_dl(1.0),
            sodium: Sodium::meq_l(126.0),
            dialysis: false,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 10.0);
        assert!(res.notes.iter().any(|n| n.contains("<= 11")));
    }

    #[test]
    fn meld_na_reference_case_with_hyponatremia_and_dialysis() {
        let input = MeldNaInput {
            bilirubin: Bilirubin::mg_dl(4.0),
            inr: 2.0,
            creatinine: Creatinine::mg_dl(1.2),
            sodium: Sodium::meq_l(128.0),
            dialysis: true,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 35.0);
        assert_eq!(res.risk_tier, RiskTier::VeryHigh);
    }

    #[test]
    fn meld_na_caps_at_forty() {
        let input = MeldNaInput {
            bilirubin: Bilirubin::mg_dl(25.0),
            inr: 4.0,
            creatinine: Creatinine::mg_dl(5.0),
            sodium: Sodium::meq_l(120.0),
            dialysis: true,
        };
        let res = calculate_meld_na(&input).unwrap();
        assert_eq!(res.score, 40.0);
    }

    #[test]
    fn meld3_all_normal_male_is_six_and_female_is_seven() {
        let male = Meld3Input {
            sex: Sex::Male,
            bilirubin: Bilirubin::mg_dl(0.7),
            inr: 1.0,
            creatinine: Creatinine::mg_dl(0.8),
            sodium: Sodium::meq_l(140.0),
            albumin: Albumin::g_dl(4.1),
            dialysis: false,
        };
        assert_eq!(calculate_meld3(&male).unwrap().score, 6.0);

        let mut female = male;
        female.sex = Sex::Female;
        let res_f = calculate_meld3(&female).unwrap();
        assert_eq!(res_f.score, 7.0);
        assert_eq!(res_f.raw_score, Some(7.33));
    }

    #[test]
    fn meld3_us_and_equivalent_si_units_produce_identical_score() {
        let us = Meld3Input {
            sex: Sex::Female,
            bilirubin: Bilirubin::mg_dl(2.4),
            inr: 1.6,
            creatinine: Creatinine::mg_dl(1.8),
            sodium: Sodium::meq_l(131.0),
            albumin: Albumin::g_dl(2.8),
            dialysis: false,
        };
        let si = Meld3Input {
            sex: Sex::Female,
            bilirubin: Bilirubin::umol_l(2.4 * BILIRUBIN_UMOL_PER_MG_DL),
            inr: 1.6,
            creatinine: Creatinine::umol_l(1.8 * CREATININE_UMOL_PER_MG_DL),
            sodium: Sodium::mmol_l(131.0),
            albumin: Albumin::g_l(28.0),
            dialysis: false,
        };

        let us_res = calculate_meld3(&us).unwrap();
        let si_res = calculate_meld3(&si).unwrap();
        assert_eq!(us_res.score, 26.0);
        assert_eq!(us_res.raw_score, Some(26.34));
        assert_eq!(us_res.score, si_res.score);
        assert_eq!(us_res.raw_score, si_res.raw_score);
        assert!(
            si_res
                .notes
                .iter()
                .any(|n| n.contains("Converted bilirubin"))
        );
        assert!(si_res.notes.iter().any(|n| n.contains("Converted albumin")));
    }

    #[test]
    fn meld3_caps_creatinine_at_three_unlike_meld_na() {
        let cr3 = Meld3Input {
            sex: Sex::Male,
            bilirubin: Bilirubin::mg_dl(3.0),
            inr: 1.5,
            creatinine: Creatinine::mg_dl(3.0),
            sodium: Sodium::meq_l(135.0),
            albumin: Albumin::g_dl(3.0),
            dialysis: false,
        };
        let mut cr6 = cr3.clone();
        cr6.creatinine = Creatinine::mg_dl(6.0);
        assert_eq!(
            calculate_meld3(&cr3).unwrap().raw_score,
            calculate_meld3(&cr6).unwrap().raw_score
        );

        let mut dialysis_low_cr = cr3;
        dialysis_low_cr.creatinine = Creatinine::mg_dl(1.1);
        dialysis_low_cr.dialysis = true;
        assert_eq!(
            calculate_meld3(&cr6).unwrap().raw_score,
            calculate_meld3(&dialysis_low_cr).unwrap().raw_score
        );
    }

    #[test]
    fn rejects_multiple_impossible_values_and_mislabeled_units_before_math() {
        // Mislabeled SI values tagged as US mg/dL or g/dL are caught by canonical physiologic bounds.
        let bad_multi = Meld3Input {
            sex: Sex::Male,
            bilirubin: Bilirubin::mg_dl(-2.0),
            inr: 1.5,
            creatinine: Creatinine::mg_dl(120.0),
            sodium: Sodium::meq_l(13.5),
            albumin: Albumin::g_dl(28.0),
            dialysis: false,
        };
        let err = calculate_meld3(&bad_multi).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 4
                && violations[0].field == "bilirubin"
                && violations[1].field == "creatinine"
                && violations[2].field == "sodium"
                && violations[3].field == "albumin"
        ));

        let non_finite = MeldNaInput {
            bilirubin: Bilirubin::mg_dl(f64::NAN),
            inr: f64::INFINITY,
            creatinine: Creatinine::umol_l(0.0),
            sodium: Sodium::meq_l(136.0),
            dialysis: false,
        };
        let err_nf = calculate_meld_na(&non_finite).unwrap_err();
        assert!(matches!(
            err_nf,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 3
                && violations[0].field == "bilirubin"
                && violations[1].field == "inr"
                && violations[2].field == "creatinine"
        ));
    }
}
