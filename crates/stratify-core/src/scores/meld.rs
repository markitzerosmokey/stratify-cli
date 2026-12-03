use crate::error::{FieldViolation, MissingFieldSpec, StratifyError};
use crate::types::{
    CLINICAL_DISCLAIMER, Citation, CompactScoreResult, ComponentBreakdown, RiskTier, ScoreRange,
    ScoreResult, Sex,
};
use crate::units::{Albumin, Bilirubin, Creatinine, Sodium};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fmt;
use std::sync::OnceLock;

/// Crossover point in MELD 3.0 (`with_albumin`) above which `1.85 - 1.83 * ln(Cr) < 0` (`exp(1.85 / 1.83) ~= 2.748 mg/dL`).
const MELD3_CR_ALB_CROSSOVER: f64 = 2.748_154;

/// Crossover point in MELD 3.0 (`with_albumin`) above which `0.82 - 0.24 * ln(Bili) < 0` (`exp(0.82 / 0.24) ~= 30.47 mg/dL`).
const MELD3_BILI_NA_CROSSOVER_STD: f64 = 30.467_534;

/// Crossover point in MELD 3.0 (`without_albumin`) above which `0.88 - 0.25 * ln(Bili) < 0` (`exp(0.88 / 0.25) ~= 33.78 mg/dL`).
const MELD3_BILI_NA_CROSSOVER_NO_ALB: f64 = 33.784_428;

/// Model variant for MELD 3.0 (Kim et al., Gastroenterology 2021, PMID 34481845).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Meld3Variant {
    /// Standard OPTN Policy 9.1.D / Kim et al. 2021 formula incorporating serum albumin.
    WithAlbumin,
    /// Kim et al. 2021 Table 3 sensitivity formula excluding albumin (e.g., after recent IV albumin infusion).
    WithoutAlbumin,
}

impl Meld3Variant {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WithAlbumin => "with_albumin",
            Self::WithoutAlbumin => "without_albumin",
        }
    }
}

impl fmt::Display for Meld3Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Model variant for legacy MELD / MELD-Na liver mortality scoring (ages >=12 years).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MeldNaVariant {
    /// OPTN/UNOS Policy 9.1 (2016) / Kim et al. 2008 two-step MELD(i) -> MELD-Na (applies serum sodium adjustment when rounded MELD(i) > 11).
    MeldNa,
    /// Original MELD (Kamath et al. 2001 / Wiesner et al. 2003 / OPTN 2002) without serum sodium adjustment.
    Meld,
}

impl MeldNaVariant {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MeldNa => "meld_na",
            Self::Meld => "meld",
        }
    }
}

impl fmt::Display for MeldNaVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

const WIESNER_2003_CITATION: Citation = Citation {
    authors: Cow::Borrowed("Wiesner R, Edwards E, Freeman R, et al."),
    title: Cow::Borrowed("Model for end-stage liver disease (MELD) and allocation of donor livers"),
    journal: Cow::Borrowed("Gastroenterology"),
    year: 2003,
    pmid: Some(Cow::Borrowed("12512033")),
};

const MERION_2005_CITATION: Citation = Citation {
    authors: Cow::Borrowed("Merion RM, Schaubel DE, Dykstra DM, Freeman RB, Port FK, Wolfe RA"),
    title: Cow::Borrowed("The survival benefit of liver transplantation"),
    journal: Cow::Borrowed("American Journal of Transplantation"),
    year: 2005,
    pmid: Some(Cow::Borrowed("15643990")),
};

const MARTIN_2014_CITATION: Citation = Citation {
    authors: Cow::Borrowed("Martin P, DiMartini A, Feng S, Brown R Jr, Fallon M"),
    title: Cow::Borrowed(
        "Evaluation for liver transplantation in adults: 2013 practice guideline by the American Association for the Study of Liver Diseases and the American Society of Transplantation",
    ),
    journal: Cow::Borrowed("Hepatology"),
    year: 2014,
    pmid: Some(Cow::Borrowed("24716201")),
};

const MELD_NA_CITATIONS: &[Citation] = &[
    Citation {
        authors: Cow::Borrowed("Kim WR, Biggins SW, Kremers WK, et al."),
        title: Cow::Borrowed(
            "Hyponatremia and mortality among patients on the liver-transplant waiting list",
        ),
        journal: Cow::Borrowed("New England Journal of Medicine"),
        year: 2008,
        pmid: Some(Cow::Borrowed("18768945")),
    },
    WIESNER_2003_CITATION,
    Citation {
        authors: Cow::Borrowed("Kamath PS, Wiesner RH, Malinchoc M, et al."),
        title: Cow::Borrowed(
            "A model to predict survival in patients with end-stage liver disease",
        ),
        journal: Cow::Borrowed("Hepatology"),
        year: 2001,
        pmid: Some(Cow::Borrowed("11172350")),
    },
    MERION_2005_CITATION,
    MARTIN_2014_CITATION,
];

const MELD3_CITATIONS: &[Citation] = &[
    Citation {
        authors: Cow::Borrowed("Kim WR, Mannalithara A, Heimbach JK, et al."),
        title: Cow::Borrowed(
            "MELD 3.0: The Model for End-Stage Liver Disease Updated for the Modern Era",
        ),
        journal: Cow::Borrowed("Gastroenterology"),
        year: 2021,
        pmid: Some(Cow::Borrowed("34481845")),
    },
    WIESNER_2003_CITATION,
    MERION_2005_CITATION,
    MARTIN_2014_CITATION,
];

/// Input parameters for the MELD-Na / original MELD score (ages >=12 years).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MeldNaInput {
    /// Explicit legacy MELD variant (`"meld_na"` OPTN Policy 9.1 2016 with sodium adjustment, or `"meld"` original Kamath 2001 / OPTN 2002 without sodium).
    pub variant: MeldNaVariant,
    /// Patient age in years (valid range: 12..=120; under 12 must use PELD).
    #[schemars(range(min = 12, max = 120))]
    pub age: u8,
    /// Total serum bilirubin with explicit unit (`"mg/dL"` or `"umol/L"`). Plausible canonical range: 0.0..=60.0 mg/dL; floored at 1.0, no upper cap.
    pub bilirubin: Bilirubin,
    /// International Normalized Ratio (dimensionless ratio; plausible range: 0.5..=20.0; floored at 1.0, no upper cap).
    #[schemars(range(min = 0.5, max = 20.0))]
    pub inr: f64,
    /// Serum creatinine with explicit unit (`"mg/dL"` or `"umol/L"`). Plausible canonical range: 0.01..=40.0 mg/dL; clamped 1.0..=4.0 or 4.0 on dialysis.
    pub creatinine: Creatinine,
    /// Serum sodium with explicit unit (`"mEq/L"` or `"mmol/L"`). Strictly required when `variant == "meld_na"` (plausible canonical range: 100.0..=200.0 mEq/L; clamped 125.0..=137.0); omitted in `"meld"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sodium: Option<Sodium>,
    /// Dialysis >=2 times or CVVHD >=24 hours within 7 days prior to the serum creatinine test (sets creatinine to 4.0 mg/dL).
    pub dialysis: bool,
    /// Patient is on warfarin or another systemic anticoagulant inflating INR (emits output flag without altering score math).
    pub anticoagulated: bool,
}

/// Input parameters for the MELD 3.0 score (Kim et al. 2021 / OPTN Policy 9.1.D; ages >=12 years).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Meld3Input {
    /// Explicit MELD 3.0 model variant (`"with_albumin"` standard OPTN formula, or `"without_albumin"` Kim 2021 sensitivity formula).
    pub variant: Meld3Variant,
    /// Current patient age in years (valid range: 12..=120; under 12 must use PELD).
    #[schemars(range(min = 12, max = 120))]
    pub age: u8,
    /// Candidate age at waitlist registration in years (0..=120, must be <= age; pass current age if not waitlisted). Per OPTN Policy 9.1.D, if <18 at registration, the sex term and constant are replaced by fixed female baseline (7.33).
    #[schemars(range(min = 0, max = 120))]
    pub age_at_registration: u8,
    /// Biological sex ("male" or "female"). Required input; adds +1.33 (+1.40 in `without_albumin`) for adult females registered at >=18 years.
    pub sex: Sex,
    /// Total serum bilirubin with explicit unit (`"mg/dL"` or `"umol/L"`). Plausible canonical range: 0.0..=60.0 mg/dL; floored at 1.0, no upper cap.
    pub bilirubin: Bilirubin,
    /// International Normalized Ratio (dimensionless ratio; plausible range: 0.5..=20.0; floored at 1.0, no upper cap).
    #[schemars(range(min = 0.5, max = 20.0))]
    pub inr: f64,
    /// Serum creatinine with explicit unit (`"mg/dL"` or `"umol/L"`). Plausible canonical range: 0.01..=40.0 mg/dL; clamped 1.0..=3.0 or 3.0 on dialysis.
    pub creatinine: Creatinine,
    /// Serum sodium with explicit unit (`"mEq/L"` or `"mmol/L"`). Plausible canonical range: 100.0..=200.0 mEq/L; clamped 125.0..=137.0.
    pub sodium: Sodium,
    /// Serum albumin with explicit unit (`"g/dL"` or `"g/L"`). Strictly required when `variant == "with_albumin"` (plausible 0.5..=9.9 g/dL; clamped 1.5..=3.5); omitted in `"without_albumin"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub albumin: Option<Albumin>,
    /// Dialysis >=2 times or CVVHD >=24 hours within 7 days prior to the serum creatinine test (sets creatinine to 3.0 mg/dL).
    pub dialysis: bool,
    /// Patient is on warfarin or another systemic anticoagulant inflating INR (emits output flag without altering score math).
    pub anticoagulated: bool,
}

/// Validates all MELD / MELD-Na required fields, applicability, and physiologic bounds (after canonical US unit conversion) before any math runs.
pub fn validate_meld_na(input: &MeldNaInput) -> Result<(), StratifyError> {
    if input.variant == MeldNaVariant::MeldNa && input.sodium.is_none() {
        return Err(StratifyError::missing_fields(
            "meld-na",
            vec![MissingFieldSpec {
                field: "sodium".to_string(),
                expected: "{ value: number, unit: 'mEq/L' | 'mmol/L' } (canonical US: 100.0..=200.0 mEq/L; required for meld_na variant)".to_string(),
            }],
        ));
    }

    let mut violations = Vec::new();
    let label = match input.variant {
        MeldNaVariant::MeldNa => "MELD-Na",
        MeldNaVariant::Meld => "MELD",
    };
    check_meld_age(label, input.age, &mut violations);
    collect_bili_inr_cr_violations(
        input.bilirubin,
        input.inr,
        input.creatinine,
        &mut violations,
    );
    if let Some(na) = input.sodium {
        check_tagged_lab(
            "sodium",
            na,
            na.to_meq_l(),
            100.0,
            200.0,
            "mEq/L (canonical US)",
            &mut violations,
        );
    }
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("meld-na", violations));
    }
    Ok(())
}

/// Validates all MELD 3.0 required fields, applicability, registration age, and physiologic bounds (after canonical US unit conversion) before any math runs.
pub fn validate_meld3(input: &Meld3Input) -> Result<(), StratifyError> {
    if input.variant == Meld3Variant::WithAlbumin && input.albumin.is_none() {
        return Err(StratifyError::missing_fields(
            "meld3",
            vec![MissingFieldSpec {
                field: "albumin".to_string(),
                expected: "{ value: number, unit: 'g/dL' | 'g/L' } (canonical US: 0.5..=9.9 g/dL; required for with_albumin variant)".to_string(),
            }],
        ));
    }

    let mut violations = Vec::new();
    check_meld_age("MELD 3.0", input.age, &mut violations);
    if input.age_at_registration > 120 {
        violations.push(FieldViolation {
            field: "age_at_registration".to_string(),
            value: input.age_at_registration.to_string(),
            expected: "integer between 0 and 120 years (<= age)".to_string(),
            message: "age_at_registration exceeds plausible human range (0..=120 years)"
                .to_string(),
        });
    } else if input.age_at_registration > input.age {
        violations.push(FieldViolation {
            field: "age_at_registration".to_string(),
            value: input.age_at_registration.to_string(),
            expected: format!("integer <= current age ({})", input.age),
            message:
                "chronologically impossible: age_at_registration cannot exceed current patient age"
                    .to_string(),
        });
    }

    collect_common_lab_violations(
        input.bilirubin,
        input.inr,
        input.creatinine,
        input.sodium,
        &mut violations,
    );
    if let Some(alb) = input.albumin {
        check_tagged_lab(
            "albumin",
            alb,
            alb.to_g_dl(),
            0.5,
            9.9,
            "g/dL (canonical US)",
            &mut violations,
        );
    }

    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("meld3", violations));
    }
    Ok(())
}

const fn meld_na_meta(variant: MeldNaVariant) -> (&'static str, &'static str) {
    match variant {
        MeldNaVariant::MeldNa => (
            "MELD-Na",
            "OPTN/UNOS Policy 9.1 (2016) / Kim et al. 2008 (meld_na)",
        ),
        MeldNaVariant::Meld => (
            "MELD",
            "OPTN/UNOS 2002 / Kamath et al. 2001 / Wiesner et al. 2003 (meld)",
        ),
    }
}

const fn meld3_formula_version(variant: Meld3Variant) -> &'static str {
    match variant {
        Meld3Variant::WithAlbumin => "OPTN Policy 9.1.D (2023) / Kim et al. 2021 (with_albumin)",
        Meld3Variant::WithoutAlbumin => {
            "Kim et al. 2021 Table 3 sensitivity model (without_albumin)"
        }
    }
}

/// Fast compact MELD-Na / original MELD calculation (skips breakdown, notes, and citations).
pub fn calculate_meld_na_compact(input: &MeldNaInput) -> Result<CompactScoreResult, StratifyError> {
    validate_meld_na(input)?;
    let terms = compute_meld_na_terms(input, None)?;
    let final_score = if terms.na_applied {
        terms.raw_final.round().clamp(6.0, 40.0)
    } else {
        terms.meld_i
    };
    let mut flags = Vec::with_capacity(if input.anticoagulated { 2 } else { 1 });
    flags.push(Cow::Borrowed("legacy_allocation_score_superseded_by_meld3"));
    if input.anticoagulated {
        flags.push(Cow::Borrowed("inr_inflated_by_anticoagulation"));
    }
    let (risk_tier, risk_estimate, interpretation) = stratify_meld_na(final_score);
    let (_, formula_version) = meld_na_meta(input.variant);

    Ok(CompactScoreResult {
        score_id: Cow::Borrowed("meld-na"),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: final_score,
        score_range: ScoreRange {
            min: 6.0,
            max: 40.0,
        },
        risk_tier,
        risk_estimate: Cow::Borrowed(risk_estimate),
        interpretation: Cow::Borrowed(interpretation),
        flags,
        formula_version: Cow::Borrowed(formula_version),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
    })
}

/// Calculates the OPTN/UNOS 2016 MELD-Na or original 2002 MELD score (6-40) for candidates aged >=12 years.
///
/// Sources:
/// - OPTN Policy 9.1 (Jan 2016 - Jul 2023): two-step MELD(i) -> MELD-Na with MELD(i) > 11 threshold and 125-137 Na clamp.
/// - Kim WR et al., N Engl J Med 2008;359:1018-1026 (PMID 18768945).
/// - Kamath PS et al., Hepatology 2001;33:464-470 (PMID 11172350) & Wiesner R et al., Gastroenterology 2003;124:91-96 (PMID 12512033).
pub fn calculate_meld_na(input: &MeldNaInput) -> Result<ScoreResult, StratifyError> {
    validate_meld_na(input)?;

    let mut notes = Vec::new();
    let mut flags = Vec::with_capacity(if input.anticoagulated { 2 } else { 1 });
    flags.push(Cow::Borrowed("legacy_allocation_score_superseded_by_meld3"));
    let terms = compute_meld_na_terms(input, Some(&mut notes))?;
    let final_score = if terms.na_applied {
        terms.raw_final.round().clamp(6.0, 40.0)
    } else {
        terms.meld_i
    };

    if terms.na_applied && terms.raw_final.round() > 40.0 {
        notes.push(Cow::Owned(format!(
            "Final MELD-Na capped at 40 per OPTN policy (unrounded {:.2}).",
            terms.raw_final
        )));
    }
    if input.anticoagulated {
        flags.push(Cow::Borrowed("inr_inflated_by_anticoagulation"));
        notes.push(Cow::Borrowed(
            "INR is pharmacologically inflated by warfarin or systemic anticoagulation; MELD / MELD-Na does not adjust for anticoagulants and may overestimate liver mortality risk.",
        ));
    }
    notes.push(Cow::Borrowed(
        "OPTN liver allocation transitioned from MELD-Na to MELD 3.0 in July 2023; use `meld3` for current OPTN allocation scoring.",
    ));

    let (risk_tier, risk_estimate, interpretation) = stratify_meld_na(final_score);
    let (score_name, formula_version) = meld_na_meta(input.variant);

    Ok(ScoreResult {
        score_id: Cow::Borrowed("meld-na"),
        score_name: Cow::Borrowed(score_name),
        formula_version: Cow::Borrowed(formula_version),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: final_score,
        raw_score: Some(round2(terms.raw_final)),
        score_range: ScoreRange {
            min: 6.0,
            max: 40.0,
        },
        risk_tier,
        risk_estimate: Cow::Borrowed(risk_estimate),
        interpretation: Cow::Borrowed(interpretation),
        breakdown: build_meld_na_breakdown(input, &terms),
        flags,
        notes,
        citations: Cow::Borrowed(MELD_NA_CITATIONS),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
    })
}

fn compute_meld_na_terms(
    input: &MeldNaInput,
    mut notes: Option<&mut Vec<Cow<'static, str>>>,
) -> Result<MeldNaTerms, StratifyError> {
    // 1. Convert SI units to canonical US units BEFORE clamping (never after).
    let bili_us = convert_with_note(
        "bilirubin",
        input.bilirubin,
        input.bilirubin.to_mg_dl(),
        "mg/dL",
        input.bilirubin.is_canonical(),
        notes.as_deref_mut(),
    );
    let cr_us = convert_with_note(
        "creatinine",
        input.creatinine,
        input.creatinine.to_mg_dl(),
        "mg/dL",
        input.creatinine.is_canonical(),
        notes.as_deref_mut(),
    );

    // 2. Apply floors, dialysis override (within 7 days prior to Cr draw), and 4.0 Cr cap.
    let bili_eff = clamp_floor(
        bili_us,
        1.0,
        "Bilirubin floored at 1.0 mg/dL",
        notes.as_deref_mut(),
    );
    let inr_eff = clamp_floor(input.inr, 1.0, "INR floored at 1.0", notes.as_deref_mut());
    let cr_eff = clamp_creatinine(cr_us, 4.0, input.dialysis, notes.as_deref_mut());

    // 3. Step 1 per OPTN Policy 9.1 / Wiesner 2003: MELD(i) rounded to nearest integer, capped at 40.
    let bili_term = 3.78 * bili_eff.ln();
    let inr_term = 11.20 * inr_eff.ln();
    let cr_term = 9.57 * cr_eff.ln();
    let base_raw = bili_term + inr_term + cr_term + 6.43;
    let base_rounded = base_raw.round();
    if base_rounded > 40.0
        && let Some(notes) = notes.as_deref_mut()
    {
        notes.push(Cow::Owned(format!(
            "Initial MELD(i) capped at 40 per OPTN policy (unrounded {base_raw:.2})."
        )));
    }
    let meld_i = base_rounded.clamp(6.0, 40.0);

    // 4. Variant dispatch: original `meld` stops at MELD(i); `meld_na` applies sodium iff MELD(i) > 11.
    let (na_terms, raw_final, na_contrib, na_applied) =
        apply_meld_na_variant(input, base_raw, meld_i, notes)?;

    Ok(MeldNaTerms {
        bili_us,
        cr_us,
        na_terms,
        bili_eff,
        inr_eff,
        cr_eff,
        bili_term,
        inr_term,
        cr_term,
        meld_i,
        na_contrib,
        na_applied,
        raw_final,
    })
}

fn apply_meld_na_variant(
    input: &MeldNaInput,
    base_raw: f64,
    meld_i: f64,
    mut notes: Option<&mut Vec<Cow<'static, str>>>,
) -> Result<(Option<MeldNaSodiumTerms>, f64, f64, bool), StratifyError> {
    match input.variant {
        MeldNaVariant::Meld => {
            if let Some(na) = input.sodium
                && let Some(notes) = notes
            {
                notes.push(Cow::Owned(format!(
                    "Sodium ({na}) was provided but excluded because variant 'meld' (original MELD) omits serum sodium."
                )));
            }
            Ok((None, base_raw, 0.0, false))
        }
        MeldNaVariant::MeldNa => {
            let sodium = input.sodium.ok_or_else(|| {
                StratifyError::missing_fields(
                    "meld-na",
                    vec![MissingFieldSpec {
                        field: "sodium".to_string(),
                        expected: "{ value: number, unit: 'mEq/L' | 'mmol/L' } (canonical US: 100.0..=200.0 mEq/L; required for meld_na variant)".to_string(),
                    }],
                )
            })?;
            let na_us = convert_with_note(
                "sodium",
                sodium,
                sodium.to_meq_l(),
                "mEq/L",
                sodium.is_canonical(),
                notes.as_deref_mut(),
            );
            let na_eff = clamp_range(
                na_us,
                125.0,
                137.0,
                "Sodium clamped to 125-137 mEq/L",
                notes.as_deref_mut(),
            );
            let na_state = Some(MeldNaSodiumTerms {
                raw: sodium,
                us: na_us,
                effective: na_eff,
            });
            if meld_i > 11.0 {
                let delta_na = 137.0 - na_eff;
                let adjustment = (1.32 * delta_na) - (0.033 * meld_i * delta_na);
                Ok((na_state, meld_i + adjustment, adjustment, true))
            } else {
                if let Some(notes) = notes {
                    notes.push(Cow::Owned(format!(
                        "Initial rounded MELD(i) = {meld_i:.0} (<= 11); per OPTN Policy 9.1, sodium adjustment was not applied."
                    )));
                }
                Ok((na_state, base_raw, 0.0, false))
            }
        }
    }
}

/// Zero-allocation compact MELD 3.0 calculation (skips breakdown, notes, and citations).
pub fn calculate_meld3_compact(input: &Meld3Input) -> Result<CompactScoreResult, StratifyError> {
    validate_meld3(input)?;
    let terms = compute_meld3_terms(input, None)?;
    let final_score = terms.raw_total().round().clamp(6.0, 40.0);
    let mut flags = Vec::new();
    if input.anticoagulated {
        flags.push(Cow::Borrowed("inr_inflated_by_anticoagulation"));
    }
    let (risk_tier, risk_estimate, interpretation) = stratify_meld3(final_score);

    Ok(CompactScoreResult {
        score_id: Cow::Borrowed("meld3"),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: final_score,
        score_range: ScoreRange {
            min: 6.0,
            max: 40.0,
        },
        risk_tier,
        risk_estimate: Cow::Borrowed(risk_estimate),
        interpretation: Cow::Borrowed(interpretation),
        flags,
        formula_version: Cow::Borrowed(meld3_formula_version(input.variant)),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
    })
}

/// Calculates the MELD 3.0 score (6-40) for candidates aged >=12 years.
///
/// Sources:
/// - Kim WR et al., Gastroenterology 2021;161(6):1887-1895.e4 (PMID 34481845) — both `with_albumin` and `without_albumin` models + 90-day survival function.
/// - OPTN Policy 9.1.D (effective July 13, 2023) — creatinine 3.0 cap, dialysis within 7 days prior to Cr test, adolescent (<18 at registration) 7.33 constant, integer rounding, and 6-40 bounds.
pub fn calculate_meld3(input: &Meld3Input) -> Result<ScoreResult, StratifyError> {
    validate_meld3(input)?;

    let mut notes = Vec::new();
    let mut flags = Vec::new();
    let terms = compute_meld3_terms(input, Some(&mut notes))?;
    let raw = terms.raw_total();
    let rounded = raw.round();
    if rounded > 40.0 {
        notes.push(Cow::Owned(format!(
            "Final MELD 3.0 score capped at 40 per OPTN Policy 9.1.D (unrounded {raw:.2})."
        )));
    }
    let final_score = rounded.clamp(6.0, 40.0);

    if input.anticoagulated {
        flags.push(Cow::Borrowed("inr_inflated_by_anticoagulation"));
        notes.push(Cow::Borrowed(
            "INR is pharmacologically inflated by warfarin or systemic anticoagulation; MELD 3.0 does not adjust for anticoagulants and may overestimate liver mortality risk.",
        ));
    }

    let (risk_tier, risk_estimate, interpretation) = stratify_meld3(final_score);

    Ok(ScoreResult {
        score_id: Cow::Borrowed("meld3"),
        score_name: Cow::Borrowed("MELD 3.0"),
        formula_version: Cow::Borrowed(meld3_formula_version(input.variant)),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: final_score,
        raw_score: Some(round2(raw)),
        score_range: ScoreRange {
            min: 6.0,
            max: 40.0,
        },
        risk_tier,
        risk_estimate: Cow::Borrowed(risk_estimate),
        interpretation: Cow::Borrowed(interpretation),
        breakdown: build_meld3_breakdown(input, &terms),
        flags,
        notes,
        citations: Cow::Borrowed(MELD3_CITATIONS),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
    })
}

fn compute_meld3_terms(
    input: &Meld3Input,
    mut notes: Option<&mut Vec<Cow<'static, str>>>,
) -> Result<Meld3Terms, StratifyError> {
    let bili_us = convert_with_note(
        "bilirubin",
        input.bilirubin,
        input.bilirubin.to_mg_dl(),
        "mg/dL",
        input.bilirubin.is_canonical(),
        notes.as_deref_mut(),
    );
    let cr_us = convert_with_note(
        "creatinine",
        input.creatinine,
        input.creatinine.to_mg_dl(),
        "mg/dL",
        input.creatinine.is_canonical(),
        notes.as_deref_mut(),
    );
    let na_us = convert_with_note(
        "sodium",
        input.sodium,
        input.sodium.to_meq_l(),
        "mEq/L",
        input.sodium.is_canonical(),
        notes.as_deref_mut(),
    );

    let bili_eff = clamp_floor(
        bili_us,
        1.0,
        "Bilirubin floored at 1.0 mg/dL",
        notes.as_deref_mut(),
    );
    let inr_eff = clamp_floor(input.inr, 1.0, "INR floored at 1.0", notes.as_deref_mut());
    let cr_eff = clamp_creatinine(cr_us, 3.0, input.dialysis, notes.as_deref_mut());
    let na_eff = clamp_range(
        na_us,
        125.0,
        137.0,
        "Sodium clamped to 125-137 mEq/L",
        notes.as_deref_mut(),
    );

    let shared = Meld3Shared {
        bili_us,
        cr_us,
        na_us,
        bili_eff,
        inr_eff,
        cr_eff,
        na_eff,
        registered_under_18: input.age_at_registration < 18,
    };

    match input.variant {
        Meld3Variant::WithAlbumin => compute_meld3_with_albumin(input, shared, notes),
        Meld3Variant::WithoutAlbumin => Ok(compute_meld3_without_albumin(input, shared, notes)),
    }
}

fn compute_meld3_with_albumin(
    input: &Meld3Input,
    s: Meld3Shared,
    mut notes: Option<&mut Vec<Cow<'static, str>>>,
) -> Result<Meld3Terms, StratifyError> {
    let alb = input.albumin.ok_or_else(|| {
        StratifyError::missing_fields(
            "meld3",
            vec![MissingFieldSpec {
                field: "albumin".to_string(),
                expected: "{ value: number, unit: 'g/dL' | 'g/L' } (canonical US: 0.5..=9.9 g/dL; required for with_albumin variant)".to_string(),
            }],
        )
    })?;
    let alb_us = convert_with_note(
        "albumin",
        alb,
        alb.to_g_dl(),
        "g/dL",
        alb.is_canonical(),
        notes.as_deref_mut(),
    );
    let alb_eff = clamp_range(
        alb_us,
        1.5,
        3.5,
        "Albumin clamped to 1.5-3.5 g/dL",
        notes.as_deref_mut(),
    );
    let delta_alb = 3.5 - alb_eff;
    let delta_na = 137.0 - s.na_eff;
    let ln_bili = s.bili_eff.ln();
    let ln_cr = s.cr_eff.ln();

    let (intercept, female_term) = if s.registered_under_18 {
        if let Some(notes) = notes.as_deref_mut() {
            notes.push(Cow::Owned(format!(
                "Candidate registered under age 18 (age_at_registration={}, current age={}): per OPTN Policy 9.1.D, sex term and constant 6 are replaced with fixed 7.33.",
                input.age_at_registration, input.age
            )));
        }
        (7.33, 0.0)
    } else {
        (6.0, if input.sex == Sex::Female { 1.33 } else { 0.0 })
    };

    if let Some(notes) = notes {
        if delta_na > 0.0 && s.bili_eff > MELD3_BILI_NA_CROSSOVER_STD {
            let bili_eff = s.bili_eff;
            notes.push(Cow::Owned(format!(
                "Published Kim 2021 sodium x bilirubin interaction crossover: at bilirubin {bili_eff:.2} mg/dL (>30.47 mg/dL), (0.82 - 0.24*ln(bili)) is slightly negative."
            )));
        }
        if delta_alb > 0.0 && s.cr_eff > MELD3_CR_ALB_CROSSOVER {
            let cr_eff = s.cr_eff;
            let net_slope = 1.85 - 1.83 * ln_cr;
            notes.push(Cow::Owned(format!(
                "Published Kim 2021 albumin x creatinine interaction crossover: at effective creatinine {cr_eff:.2} mg/dL (>2.75 mg/dL), (1.85 - 1.83*ln(Cr)) is slightly negative ({net_slope:+.2} per g/dL albumin deficit)."
            )));
        }
    }

    Ok(Meld3Terms {
        shared: s,
        alb_terms: Some(AlbuminTerms {
            raw: alb,
            us: alb_us,
            effective: alb_eff,
            linear_term: 1.85 * delta_alb,
            cr_interaction: -1.83 * delta_alb * ln_cr,
        }),
        intercept,
        female_term,
        bili_term: 4.56 * ln_bili,
        na_term: 0.82 * delta_na,
        na_bili_interaction: -0.24 * delta_na * ln_bili,
        inr_term: 9.09 * s.inr_eff.ln(),
        cr_term: 11.14 * ln_cr,
    })
}

fn compute_meld3_without_albumin(
    input: &Meld3Input,
    s: Meld3Shared,
    mut notes: Option<&mut Vec<Cow<'static, str>>>,
) -> Meld3Terms {
    if let Some(alb) = input.albumin
        && let Some(notes) = notes.as_deref_mut()
    {
        notes.push(Cow::Owned(format!(
            "Albumin ({alb}) was provided but excluded because variant 'without_albumin' was selected."
        )));
    }
    let (intercept, female_term) = if s.registered_under_18 {
        if let Some(notes) = notes.as_deref_mut() {
            notes.push(Cow::Owned(format!(
                "Candidate registered under age 18 (age_at_registration={}, current age={}): applying female baseline intercept (7.40) in without_albumin variant (note: OPTN Policy 9.1.D formally defines adolescent allocation using standard with_albumin 7.33).",
                input.age_at_registration, input.age
            )));
        }
        (7.40, 0.0)
    } else {
        (6.0, if input.sex == Sex::Female { 1.40 } else { 0.0 })
    };

    let delta_na = 137.0 - s.na_eff;
    let ln_bili = s.bili_eff.ln();
    if delta_na > 0.0
        && s.bili_eff > MELD3_BILI_NA_CROSSOVER_NO_ALB
        && let Some(notes) = notes
    {
        let bili_eff = s.bili_eff;
        notes.push(Cow::Owned(format!(
            "Published Kim 2021 sodium x bilirubin interaction crossover: at bilirubin {bili_eff:.2} mg/dL (>33.78 mg/dL), (0.88 - 0.25*ln(bili)) is slightly negative."
        )));
    }

    Meld3Terms {
        shared: s,
        alb_terms: None,
        intercept,
        female_term,
        bili_term: 4.85 * ln_bili,
        na_term: 0.88 * delta_na,
        na_bili_interaction: -0.25 * delta_na * ln_bili,
        inr_term: 9.66 * s.inr_eff.ln(),
        cr_term: 10.47 * s.cr_eff.ln(),
    }
}

struct MeldNaSodiumTerms {
    raw: Sodium,
    us: f64,
    effective: f64,
}

struct MeldNaTerms {
    bili_us: f64,
    cr_us: f64,
    na_terms: Option<MeldNaSodiumTerms>,
    bili_eff: f64,
    inr_eff: f64,
    cr_eff: f64,
    bili_term: f64,
    inr_term: f64,
    cr_term: f64,
    meld_i: f64,
    na_contrib: f64,
    na_applied: bool,
    raw_final: f64,
}

#[derive(Clone, Copy)]
struct Meld3Shared {
    bili_us: f64,
    cr_us: f64,
    na_us: f64,
    bili_eff: f64,
    inr_eff: f64,
    cr_eff: f64,
    na_eff: f64,
    registered_under_18: bool,
}

struct AlbuminTerms {
    raw: Albumin,
    us: f64,
    effective: f64,
    linear_term: f64,
    cr_interaction: f64,
}

struct Meld3Terms {
    shared: Meld3Shared,
    alb_terms: Option<AlbuminTerms>,
    intercept: f64,
    female_term: f64,
    bili_term: f64,
    na_term: f64,
    na_bili_interaction: f64,
    inr_term: f64,
    cr_term: f64,
}

impl Meld3Terms {
    fn raw_total(&self) -> f64 {
        let alb_sum = self
            .alb_terms
            .as_ref()
            .map_or(0.0, |a| a.linear_term + a.cr_interaction);
        self.intercept
            + self.female_term
            + self.bili_term
            + self.na_term
            + self.na_bili_interaction
            + self.inr_term
            + self.cr_term
            + alb_sum
    }
}

fn build_meld3_breakdown(input: &Meld3Input, t: &Meld3Terms) -> Vec<ComponentBreakdown> {
    let s = &t.shared;
    let intercept_note = s.registered_under_18.then(|| {
        Cow::Owned(format!(
            "Adolescent registration (<18y: reg={}, age={}) uses fixed female baseline ({:.2}) per OPTN Policy 9.1.D",
            input.age_at_registration, input.age, t.intercept
        ))
    });
    let sex_note = if s.registered_under_18 {
        Some(Cow::Borrowed(
            "Omitted because age_at_registration < 18 (absorbed into fixed baseline)",
        ))
    } else if input.sex == Sex::Female {
        Some(Cow::Borrowed(match input.variant {
            Meld3Variant::WithAlbumin => "Adds +1.33 in MELD 3.0 (with_albumin)",
            Meld3Variant::WithoutAlbumin => "Adds +1.40 in MELD 3.0 (without_albumin)",
        }))
    } else {
        None
    };

    let mut rows = Vec::with_capacity(if t.alb_terms.is_some() { 9 } else { 7 });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Baseline intercept"),
        input: if s.registered_under_18 {
            Cow::Owned(format!(
                "age_at_registration={} (<18)",
                input.age_at_registration
            ))
        } else {
            Cow::Borrowed("constant")
        },
        effective_value: None,
        contribution: round2(t.intercept),
        note: intercept_note,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Sex (female term)"),
        input: Cow::Borrowed(input.sex.as_str()),
        effective_value: None,
        contribution: round2(t.female_term),
        note: sex_note,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Total bilirubin"),
        input: Cow::Owned(input.bilirubin.to_string()),
        effective_value: effective_lab_display(
            s.bili_us,
            s.bili_eff,
            "mg/dL",
            input.bilirubin.is_canonical(),
        ),
        contribution: round2(t.bili_term),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Serum sodium"),
        input: Cow::Owned(input.sodium.to_string()),
        effective_value: effective_lab_display(
            s.na_us,
            s.na_eff,
            "mEq/L",
            input.sodium.is_canonical(),
        ),
        contribution: round2(t.na_term),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Sodium x Bilirubin interaction"),
        input: Cow::Owned(format!("(137 - {:.1}) * ln({:.2})", s.na_eff, s.bili_eff)),
        effective_value: None,
        contribution: round2(t.na_bili_interaction),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("INR"),
        input: Cow::Owned(format!("{:.2}", input.inr)),
        effective_value: format_if_changed(input.inr, s.inr_eff, ""),
        contribution: round2(t.inr_term),
        note: input
            .anticoagulated
            .then_some(Cow::Borrowed("Confounded by anticoagulation (flagged)")),
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Serum creatinine"),
        input: Cow::Owned(format_cr_input(input.creatinine, input.dialysis)),
        effective_value: effective_lab_display(
            s.cr_us,
            s.cr_eff,
            "mg/dL",
            input.creatinine.is_canonical(),
        ),
        contribution: round2(t.cr_term),
        note: input.dialysis.then_some(Cow::Borrowed(
            "Dialysis override sets creatinine to 3.0 mg/dL",
        )),
    });

    if let Some(alb) = &t.alb_terms {
        append_albumin_breakdown(&mut rows, alb, s.cr_eff);
    }

    rows
}

fn append_albumin_breakdown(rows: &mut Vec<ComponentBreakdown>, alb: &AlbuminTerms, cr_eff: f64) {
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Serum albumin"),
        input: Cow::Owned(alb.raw.to_string()),
        effective_value: effective_lab_display(
            alb.us,
            alb.effective,
            "g/dL",
            alb.raw.is_canonical(),
        ),
        contribution: round2(alb.linear_term),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Albumin x Creatinine interaction"),
        input: Cow::Owned(format!("(3.5 - {:.2}) * ln({cr_eff:.2})", alb.effective)),
        effective_value: None,
        contribution: round2(alb.cr_interaction),
        note: None,
    });
}

fn build_meld_na_breakdown(input: &MeldNaInput, t: &MeldNaTerms) -> Vec<ComponentBreakdown> {
    let mut rows = Vec::with_capacity(if t.na_terms.is_some() { 5 } else { 4 });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Baseline intercept"),
        input: Cow::Borrowed("constant"),
        effective_value: None,
        contribution: 6.43,
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Total bilirubin"),
        input: Cow::Owned(input.bilirubin.to_string()),
        effective_value: effective_lab_display(
            t.bili_us,
            t.bili_eff,
            "mg/dL",
            input.bilirubin.is_canonical(),
        ),
        contribution: round2(t.bili_term),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("INR"),
        input: Cow::Owned(format!("{:.2}", input.inr)),
        effective_value: format_if_changed(input.inr, t.inr_eff, ""),
        contribution: round2(t.inr_term),
        note: input
            .anticoagulated
            .then_some(Cow::Borrowed("Confounded by anticoagulation (flagged)")),
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Serum creatinine"),
        input: Cow::Owned(format_cr_input(input.creatinine, input.dialysis)),
        effective_value: effective_lab_display(
            t.cr_us,
            t.cr_eff,
            "mg/dL",
            input.creatinine.is_canonical(),
        ),
        contribution: round2(t.cr_term),
        note: input.dialysis.then_some(Cow::Borrowed(
            "Dialysis override sets creatinine to 4.0 mg/dL",
        )),
    });

    if let Some(na) = &t.na_terms {
        let na_note = if !t.na_applied {
            Some(Cow::Owned(format!(
                "Not applied because initial rounded MELD(i) = {:.0} (<= 11)",
                t.meld_i
            )))
        } else if (t.meld_i - 40.0).abs() < f64::EPSILON && na.effective < 137.0 {
            Some(Cow::Borrowed(
                "Initial MELD(i) at ceiling 40; sodium adjustment tapers to 0.0",
            ))
        } else {
            None
        };
        rows.push(ComponentBreakdown {
            name: Cow::Borrowed("Serum sodium adjustment"),
            input: Cow::Owned(na.raw.to_string()),
            effective_value: effective_lab_display(
                na.us,
                na.effective,
                "mEq/L",
                na.raw.is_canonical(),
            ),
            contribution: round2(t.na_contrib),
            note: na_note,
        });
    }

    rows
}

fn check_meld_age(label: &str, age: u8, violations: &mut Vec<FieldViolation>) {
    if age < 12 {
        violations.push(FieldViolation {
            field: "age".to_string(),
            value: age.to_string(),
            expected: "integer between 12 and 120 years".to_string(),
            message: format!(
                "{label} applies only to candidates aged >= 12 years; for pediatric patients under 12 years, use PELD (Pediatric End-Stage Liver Disease) per OPTN Policy 9.1"
            ),
        });
    } else if age > 120 {
        violations.push(FieldViolation {
            field: "age".to_string(),
            value: age.to_string(),
            expected: "integer between 12 and 120 years".to_string(),
            message: format!("{label} age exceeds plausible human range (12..=120 years)"),
        });
    }
}

fn collect_bili_inr_cr_violations(
    bili: Bilirubin,
    inr: f64,
    cr: Creatinine,
    violations: &mut Vec<FieldViolation>,
) {
    check_tagged_lab(
        "bilirubin",
        bili,
        bili.to_mg_dl(),
        0.0,
        60.0,
        "mg/dL (canonical US)",
        violations,
    );
    check_tagged_lab("inr", inr, inr, 0.5, 20.0, "ratio", violations);
    check_tagged_lab(
        "creatinine",
        cr,
        cr.to_mg_dl(),
        0.01,
        40.0,
        "mg/dL (canonical US)",
        violations,
    );
}

fn collect_common_lab_violations(
    bili: Bilirubin,
    inr: f64,
    cr: Creatinine,
    na: Sodium,
    violations: &mut Vec<FieldViolation>,
) {
    collect_bili_inr_cr_violations(bili, inr, cr, violations);
    check_tagged_lab(
        "sodium",
        na,
        na.to_meq_l(),
        100.0,
        200.0,
        "mEq/L (canonical US)",
        violations,
    );
}

fn check_tagged_lab(
    field: &str,
    display_value: impl fmt::Display,
    canonical_value: f64,
    min: f64,
    max: f64,
    canonical_units: &str,
    violations: &mut Vec<FieldViolation>,
) {
    if !canonical_value.is_finite() || canonical_value < min || canonical_value > max {
        let reason = if !canonical_value.is_finite() {
            "laboratory value must be a finite number (NaN/Infinity rejected)"
        } else if canonical_value < 0.0 {
            "laboratory value cannot be negative"
        } else if min > 0.0 && canonical_value == 0.0 {
            "laboratory value cannot be zero"
        } else {
            "laboratory value is outside plausible physiologic bounds after canonical US conversion (verify value and unit tag)"
        };
        violations.push(FieldViolation {
            field: field.to_string(),
            value: display_value.to_string(),
            expected: format!("finite number between {min} and {max} {canonical_units}"),
            message: reason.to_string(),
        });
    }
}

fn convert_with_note(
    label: &str,
    raw_display: impl fmt::Display,
    canonical: f64,
    canonical_unit: &str,
    is_canonical: bool,
    notes: Option<&mut Vec<Cow<'static, str>>>,
) -> f64 {
    if !is_canonical && let Some(notes) = notes {
        notes.push(Cow::Owned(format!(
            "Converted {label} from {raw_display} to canonical US {canonical:.2} {canonical_unit} before clamping."
        )));
    }
    canonical
}

fn effective_lab_display(
    canonical_raw: f64,
    effective: f64,
    canonical_unit: &str,
    is_canonical: bool,
) -> Option<Cow<'static, str>> {
    if !is_canonical || (canonical_raw - effective).abs() > 1e-9 {
        Some(Cow::Owned(format!("{effective:.2} {canonical_unit}")))
    } else {
        None
    }
}

fn clamp_floor(
    value: f64,
    min: f64,
    note: &str,
    notes: Option<&mut Vec<Cow<'static, str>>>,
) -> f64 {
    if value < min {
        if let Some(notes) = notes {
            notes.push(Cow::Owned(format!("{note} (provided {value:.2}).")));
        }
        min
    } else {
        value
    }
}

fn clamp_range(
    value: f64,
    min: f64,
    max: f64,
    note: &str,
    notes: Option<&mut Vec<Cow<'static, str>>>,
) -> f64 {
    if value < min || value > max {
        if let Some(notes) = notes {
            notes.push(Cow::Owned(format!("{note} (provided {value:.2}).")));
        }
        value.clamp(min, max)
    } else {
        value
    }
}

fn clamp_creatinine(
    cr: f64,
    cap: f64,
    dialysis: bool,
    notes: Option<&mut Vec<Cow<'static, str>>>,
) -> f64 {
    if dialysis {
        if let Some(notes) = notes {
            notes.push(Cow::Owned(format!(
                "Dialysis override applied (>=2 dialysis treatments or >=24h CVVHD within 7 days prior to creatinine draw): serum creatinine set to {cap:.1} mg/dL."
            )));
        }
        cap
    } else if cr < 1.0 {
        if let Some(notes) = notes {
            notes.push(Cow::Owned(format!(
                "Serum creatinine floored at 1.0 mg/dL (provided {cr:.2})."
            )));
        }
        1.0
    } else if cr > cap {
        if let Some(notes) = notes {
            notes.push(Cow::Owned(format!(
                "Serum creatinine capped at {cap:.1} mg/dL (provided {cr:.2})."
            )));
        }
        cap
    } else {
        cr
    }
}

fn format_if_changed(raw: f64, effective: f64, unit: &str) -> Option<Cow<'static, str>> {
    if (raw - effective).abs() > 1e-9 {
        if unit.is_empty() {
            Some(Cow::Owned(format!("{effective:.2}")))
        } else {
            Some(Cow::Owned(format!("{effective:.2} {unit}")))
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

fn meld3_mortality_estimate_table() -> &'static [String; 35] {
    static TABLE: OnceLock<[String; 35]> = OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|offset| {
            let score = f64::from(u8::try_from(offset + 6).unwrap_or(40));
            let survival_90d = 0.946_f64.powf((0.17698 * score - 3.56).exp());
            let mortality_pct = ((1.0 - survival_90d) * 100.0).clamp(0.0, 100.0);
            format!("{mortality_pct:.1}% estimated 90-day waitlist mortality (Kim et al. 2021)")
        })
    })
}

/// Stratifies MELD 3.0 into `RiskTier` bands and clinical summary guidance.
///
/// Provenance:
/// - **90-day mortality estimate:** Kim et al., *Gastroenterology* 2021, Supplementary Table 3b
///   (PMID `34481845`): `S(90) = 0.946 ^ exp(0.17698 * MELD3 - 3.56)`.
/// - **Score band cutoffs (`<=9`, `10..=19`, `20..=29`, `30..=39`, `40`):** House `RiskTier`
///   convention adapted from the 10-point MELD mortality strata in Wiesner et al.,
///   *Gastroenterology* 2003;124:91-96, Table 2 (PMID `12512033`).
/// - **Transplant referral threshold (`MELD >= 15`):** Merion et al., *Am J Transplant* 2005;5:307-313
///   (PMID `15643990`) and Martin et al., AASLD/AST 2013 Practice Guideline, *Hepatology*
///   2014;59:1144-1165 (PMID `24716201`).
/// - **Tier labels & monitoring prose:** House clinical summary convention (not prescriptive protocol).
fn stratify_meld3(score: f64) -> (RiskTier, &'static str, &'static str) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let idx = (score.round() as usize).saturating_sub(6).min(34);
    let estimate = meld3_mortality_estimate_table()[idx].as_str();

    let (tier, interp) = if score <= 9.0 {
        (
            RiskTier::Low,
            "Low 90-day waitlist mortality risk (house tier band <=9, adapted from Wiesner et al. 2003). Continue routine hepatology management and surveillance (house summary).",
        )
    } else if score <= 19.0 {
        (
            RiskTier::Moderate,
            "Moderate 90-day waitlist mortality risk (house tier band 10-19, adapted from Wiesner et al. 2003). Refer for liver transplant evaluation if MELD 3.0 >= 15 (Merion et al. 2005; AASLD/AST Martin et al. 2014) or decompensated cirrhosis is present.",
        )
    } else if score <= 29.0 {
        (
            RiskTier::High,
            "High 90-day waitlist mortality risk (house tier band 20-29, adapted from Wiesner et al. 2003). Active transplant center management and close monitoring for hepatic decompensation (house summary).",
        )
    } else if score <= 39.0 {
        (
            RiskTier::VeryHigh,
            "Very high 90-day waitlist mortality risk (house tier band 30-39, adapted from Wiesner et al. 2003). Urgent hepatology/transplant center evaluation and inpatient-level care as clinically indicated (house summary).",
        )
    } else {
        (
            RiskTier::VeryHigh,
            "Critical 90-day waitlist mortality risk (OPTN Policy 9.1.D ceiling of 40; house tier band). Immediate transplant center coordination and intensive supportive care (house summary).",
        )
    };

    (tier, estimate, interp)
}

/// Stratifies MELD / MELD-Na into `RiskTier` bands and clinical summary guidance.
///
/// Provenance:
/// - **Score intervals (`<=9`, `10..=19`, `20..=29`, `30..=39`, `>=40`) & 90-day mortality estimates
///   (`1.9%`, `6.0%`, `19.6%`, `52.6%`, `71.3%`):** Wiesner et al., *Gastroenterology*
///   2003;124:91-96, Table 2 (PMID `12512033`).
/// - **Transplant referral threshold (`MELD >= 15`):** Merion et al., *Am J Transplant* 2005;5:307-313
///   (PMID `15643990`) and Martin et al., AASLD/AST 2013 Practice Guideline, *Hepatology*
///   2014;59:1144-1165 (PMID `24716201`).
/// - **Mapping 5 Wiesner strata to 4 `RiskTier` values & monitoring prose:** House clinical summary convention.
fn stratify_meld_na(score: f64) -> (RiskTier, &'static str, &'static str) {
    if score <= 9.0 {
        (
            RiskTier::Low,
            "~1.9% estimated 90-day mortality (Wiesner et al. 2003, Table 2)",
            "Low short-term mortality risk (Wiesner et al. 2003 <=9 stratum). Continue routine hepatology management and surveillance (house summary).",
        )
    } else if score <= 19.0 {
        (
            RiskTier::Moderate,
            "~6.0% estimated 90-day mortality (Wiesner et al. 2003, Table 2)",
            "Moderate 90-day mortality risk (Wiesner et al. 2003 10-19 stratum). Refer for liver transplant evaluation if MELD >= 15 (Merion et al. 2005; AASLD/AST Martin et al. 2014) or decompensated cirrhosis is present.",
        )
    } else if score <= 29.0 {
        (
            RiskTier::High,
            "~19.6% estimated 90-day mortality (Wiesner et al. 2003, Table 2)",
            "High 90-day mortality risk (Wiesner et al. 2003 20-29 stratum). Active transplant center management and close monitoring for hepatic decompensation (house summary).",
        )
    } else if score <= 39.0 {
        (
            RiskTier::VeryHigh,
            "~52.6% estimated 90-day mortality (Wiesner et al. 2003, Table 2)",
            "Very high 90-day mortality risk (Wiesner et al. 2003 30-39 stratum). Urgent hepatology/transplant center evaluation and inpatient-level care as clinically indicated (house summary).",
        )
    } else {
        (
            RiskTier::VeryHigh,
            "~71.3% estimated 90-day mortality (Wiesner et al. 2003, Table 2)",
            "Critical 90-day mortality risk (OPTN ceiling of 40; Wiesner et al. 2003 >=40 stratum). Immediate transplant center coordination and intensive supportive care (house summary).",
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::units::{BILIRUBIN_UMOL_PER_MG_DL, CREATININE_UMOL_PER_MG_DL};

    fn floor_meld3(variant: Meld3Variant, sex: Sex, age: u8, age_at_reg: u8) -> Meld3Input {
        Meld3Input {
            variant,
            age,
            age_at_registration: age_at_reg,
            sex,
            bilirubin: Bilirubin::mg_dl(0.7),
            inr: 0.9,
            creatinine: Creatinine::mg_dl(0.8),
            sodium: Sodium::meq_l(140.0),
            albumin: (variant == Meld3Variant::WithAlbumin).then_some(Albumin::g_dl(4.0)),
            dialysis: false,
            anticoagulated: false,
        }
    }

    #[test]
    fn meld3_floor_vectors_adult_and_adolescent_both_variants() {
        // Standard with_albumin: male -> 6.00 (6), female -> 7.33 (7)
        let m_std =
            calculate_meld3(&floor_meld3(Meld3Variant::WithAlbumin, Sex::Male, 45, 45)).unwrap();
        assert_eq!(m_std.score, 6.0);
        assert_eq!(m_std.raw_score, Some(6.0));
        assert_eq!(m_std.variant.as_deref(), Some("with_albumin"));

        let f_std =
            calculate_meld3(&floor_meld3(Meld3Variant::WithAlbumin, Sex::Female, 45, 45)).unwrap();
        assert_eq!(f_std.score, 7.0);
        assert_eq!(f_std.raw_score, Some(7.33));

        // Without albumin: male -> 6.00 (6), female -> 7.40 (7)
        let m_noalb = calculate_meld3(&floor_meld3(
            Meld3Variant::WithoutAlbumin,
            Sex::Male,
            45,
            45,
        ))
        .unwrap();
        assert_eq!(m_noalb.score, 6.0);
        assert_eq!(m_noalb.raw_score, Some(6.0));
        assert_eq!(m_noalb.variant.as_deref(), Some("without_albumin"));

        let f_noalb = calculate_meld3(&floor_meld3(
            Meld3Variant::WithoutAlbumin,
            Sex::Female,
            45,
            45,
        ))
        .unwrap();
        assert_eq!(f_noalb.score, 7.0);
        assert_eq!(f_noalb.raw_score, Some(7.4));

        // Adolescent registered under 18 (e.g. age 15, reg 15) gets 7 regardless of sex in both variants
        let adol_m =
            calculate_meld3(&floor_meld3(Meld3Variant::WithAlbumin, Sex::Male, 15, 15)).unwrap();
        let adol_f =
            calculate_meld3(&floor_meld3(Meld3Variant::WithAlbumin, Sex::Female, 15, 15)).unwrap();
        assert_eq!(adol_m.score, 7.0);
        assert_eq!(adol_m.raw_score, Some(7.33));
        assert_eq!(adol_f.score, 7.0);
        assert_eq!(adol_f.raw_score, Some(7.33));

        let adol_noalb_m = calculate_meld3(&floor_meld3(
            Meld3Variant::WithoutAlbumin,
            Sex::Male,
            15,
            15,
        ))
        .unwrap();
        assert_eq!(adol_noalb_m.score, 7.0);

        // Candidate registered at age 16 who is now 19 on waitlist still receives 7.33 per OPTN Policy 9.1.D
        let aged_in_m =
            calculate_meld3(&floor_meld3(Meld3Variant::WithAlbumin, Sex::Male, 19, 16)).unwrap();
        assert_eq!(aged_in_m.score, 7.0);
        assert_eq!(aged_in_m.raw_score, Some(7.33));

        // Candidate registered at age 10 (under PELD) who is now 12 on waitlist receives 7.33 per OPTN Policy 9.1.D
        let peld_transition =
            calculate_meld3(&floor_meld3(Meld3Variant::WithAlbumin, Sex::Male, 12, 10)).unwrap();
        assert_eq!(peld_transition.score, 7.0);
        assert_eq!(peld_transition.raw_score, Some(7.33));
    }

    #[test]
    fn meld_refuses_under_12_pointing_to_peld_and_rejects_impossible_registration_age() {
        let under_12 = floor_meld3(Meld3Variant::WithAlbumin, Sex::Male, 11, 11);
        let err = calculate_meld3(&under_12).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 1
                && violations[0].field == "age"
                && violations[0].message.contains("PELD")
        ));

        let reg_gt_age = floor_meld3(Meld3Variant::WithAlbumin, Sex::Male, 16, 18);
        let err_reg = calculate_meld3(&reg_gt_age).unwrap_err();
        assert!(matches!(
            err_reg,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.iter().any(|v| v.field == "age_at_registration")
        ));

        let mna_under_12 = MeldNaInput {
            variant: MeldNaVariant::MeldNa,
            age: 8,
            bilirubin: Bilirubin::mg_dl(2.0),
            inr: 1.5,
            creatinine: Creatinine::mg_dl(1.0),
            sodium: Some(Sodium::meq_l(135.0)),
            dialysis: false,
            anticoagulated: false,
        };
        let err_mna = calculate_meld_na(&mna_under_12).unwrap_err();
        assert!(matches!(
            err_mna,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 1
                && violations[0].field == "age"
                && violations[0].message.contains("PELD")
        ));
    }

    #[test]
    fn meld3_missing_albumin_in_standard_variant_hard_stops() {
        let mut missing_alb = floor_meld3(Meld3Variant::WithAlbumin, Sex::Female, 50, 50);
        missing_alb.albumin = None;
        let err = calculate_meld3(&missing_alb).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::MissingFields { ref missing, .. }
            if missing.len() == 1 && missing[0].field == "albumin"
        ));

        // Even bypassing validate_meld3 directly, compute_meld3_terms must error rather than defaulting albumin to 3.5.
        let mut notes = Vec::new();
        let Err(inner_err) = compute_meld3_terms(&missing_alb, Some(&mut notes)) else {
            unreachable!("expected missing_fields error when albumin is None");
        };
        assert!(matches!(
            inner_err,
            StratifyError::MissingFields { ref missing, .. }
            if missing.len() == 1 && missing[0].field == "albumin"
        ));
    }

    #[test]
    fn kim_2021_table_4_all_eight_landmark_vectors_match_exactly() {
        // Exact published cases from Kim et al., Gastroenterology 2021, Table 4 (PMID 34481845)
        let cases = [
            (Sex::Male, 2.5, 131.0, 1.0, 1.2, 3.8, 18.0, 16.0, 16.0),
            (Sex::Female, 2.5, 131.0, 1.0, 1.2, 3.8, 18.0, 17.0, 18.0),
            (Sex::Male, 6.0, 131.0, 1.5, 1.5, 3.5, 26.0, 25.0, 25.0),
            (Sex::Male, 6.0, 131.0, 1.5, 1.5, 2.2, 26.0, 26.0, 25.0),
            (Sex::Female, 6.0, 131.0, 1.5, 1.5, 2.2, 26.0, 27.0, 27.0),
            (Sex::Male, 12.0, 128.0, 2.2, 1.8, 2.0, 33.0, 34.0, 34.0),
            (Sex::Male, 12.0, 128.0, 2.2, 2.8, 2.0, 36.0, 38.0, 39.0),
            (Sex::Female, 12.0, 128.0, 2.2, 2.8, 2.0, 36.0, 39.0, 40.0),
        ];

        for (sex, bili, na, inr, cr, alb, exp_mna, exp_m3, exp_m3_noalb) in cases {
            let mna = calculate_meld_na(&MeldNaInput {
                variant: MeldNaVariant::MeldNa,
                age: 55,
                bilirubin: Bilirubin::mg_dl(bili),
                inr,
                creatinine: Creatinine::mg_dl(cr),
                sodium: Some(Sodium::meq_l(na)),
                dialysis: false,
                anticoagulated: false,
            })
            .unwrap();
            assert_eq!(mna.score, exp_mna);

            let m3 = calculate_meld3(&Meld3Input {
                variant: Meld3Variant::WithAlbumin,
                age: 55,
                age_at_registration: 55,
                sex,
                bilirubin: Bilirubin::mg_dl(bili),
                inr,
                creatinine: Creatinine::mg_dl(cr),
                sodium: Sodium::meq_l(na),
                albumin: Some(Albumin::g_dl(alb)),
                dialysis: false,
                anticoagulated: false,
            })
            .unwrap();
            assert_eq!(m3.score, exp_m3);

            let m3_noalb = calculate_meld3(&Meld3Input {
                variant: Meld3Variant::WithoutAlbumin,
                age: 55,
                age_at_registration: 55,
                sex,
                bilirubin: Bilirubin::mg_dl(bili),
                inr,
                creatinine: Creatinine::mg_dl(cr),
                sodium: Sodium::meq_l(na),
                albumin: None,
                dialysis: false,
                anticoagulated: false,
            })
            .unwrap();
            assert_eq!(m3_noalb.score, exp_m3_noalb);
        }
    }

    #[test]
    fn clamp_equivalences_dialysis_creatinine_sodium_albumin_and_ceiling_40() {
        let base = Meld3Input {
            variant: Meld3Variant::WithAlbumin,
            age: 52,
            age_at_registration: 52,
            sex: Sex::Female,
            bilirubin: Bilirubin::mg_dl(3.0),
            inr: 1.5,
            creatinine: Creatinine::mg_dl(3.0),
            sodium: Sodium::meq_l(137.0),
            albumin: Some(Albumin::g_dl(3.5)),
            dialysis: false,
            anticoagulated: false,
        };
        let res_cr3 = calculate_meld3(&base).unwrap();

        // Creatinine 5.0 with dialysis=false == Creatinine 3.0
        let mut cr5 = base.clone();
        cr5.creatinine = Creatinine::mg_dl(5.0);
        assert_eq!(calculate_meld3(&cr5).unwrap().raw_score, res_cr3.raw_score);

        // Dialysis=true with measured Cr 0.5 == Creatinine 3.0
        let mut dial = base.clone();
        dial.creatinine = Creatinine::mg_dl(0.5);
        dial.dialysis = true;
        assert_eq!(calculate_meld3(&dial).unwrap().raw_score, res_cr3.raw_score);

        // Sodium 140 == Sodium 137; Sodium 115 == Sodium 125
        let mut na140 = base.clone();
        na140.sodium = Sodium::meq_l(140.0);
        assert_eq!(
            calculate_meld3(&na140).unwrap().raw_score,
            res_cr3.raw_score
        );

        let mut na125 = base.clone();
        na125.sodium = Sodium::meq_l(125.0);
        let mut na115 = base.clone();
        na115.sodium = Sodium::meq_l(115.0);
        assert_eq!(
            calculate_meld3(&na125).unwrap().raw_score,
            calculate_meld3(&na115).unwrap().raw_score
        );

        // Albumin 4.0 == Albumin 3.5; Albumin 1.1 == Albumin 1.5
        let mut alb4 = base.clone();
        alb4.albumin = Some(Albumin::g_dl(4.0));
        assert_eq!(calculate_meld3(&alb4).unwrap().raw_score, res_cr3.raw_score);

        let mut alb15 = base.clone();
        alb15.albumin = Some(Albumin::g_dl(1.5));
        let mut alb11 = base;
        alb11.albumin = Some(Albumin::g_dl(1.1));
        assert_eq!(
            calculate_meld3(&alb15).unwrap().raw_score,
            calculate_meld3(&alb11).unwrap().raw_score
        );

        // Output never exceeds 40 even with extreme bilirubin/INR
        let mut extreme = alb15;
        extreme.bilirubin = Bilirubin::mg_dl(55.0);
        extreme.inr = 12.0;
        extreme.sodium = Sodium::meq_l(120.0);
        extreme.dialysis = true;
        let res_ext = calculate_meld3(&extreme).unwrap();
        assert_eq!(res_ext.score, 40.0);
        assert!(res_ext.raw_score.unwrap() > 40.0);
    }

    #[test]
    fn unit_conversion_runs_before_clamping_never_after() {
        // 10 umol/L bilirubin = 0.585 mg/dL -> MUST convert first, then floor to 1.0 mg/dL
        // 60 umol/L creatinine = 0.679 mg/dL -> MUST convert first, then floor to 1.0 mg/dL
        // 42 g/L albumin = 4.2 g/dL -> MUST convert first, then cap to 3.5 g/dL
        let si_sub_floor = Meld3Input {
            variant: Meld3Variant::WithAlbumin,
            age: 40,
            age_at_registration: 40,
            sex: Sex::Male,
            bilirubin: Bilirubin::umol_l(10.0),
            inr: 0.9,
            creatinine: Creatinine::umol_l(60.0),
            sodium: Sodium::mmol_l(142.0),
            albumin: Some(Albumin::g_l(42.0)),
            dialysis: false,
            anticoagulated: false,
        };
        let res = calculate_meld3(&si_sub_floor).unwrap();
        assert_eq!(res.score, 6.0);
        assert_eq!(res.raw_score, Some(6.0));

        let us = Meld3Input {
            variant: Meld3Variant::WithAlbumin,
            age: 50,
            age_at_registration: 50,
            sex: Sex::Female,
            bilirubin: Bilirubin::mg_dl(2.4),
            inr: 1.6,
            creatinine: Creatinine::mg_dl(1.8),
            sodium: Sodium::meq_l(131.0),
            albumin: Some(Albumin::g_dl(2.8)),
            dialysis: false,
            anticoagulated: false,
        };
        let si = Meld3Input {
            bilirubin: Bilirubin::umol_l(2.4 * BILIRUBIN_UMOL_PER_MG_DL),
            creatinine: Creatinine::umol_l(1.8 * CREATININE_UMOL_PER_MG_DL),
            sodium: Sodium::mmol_l(131.0),
            albumin: Some(Albumin::g_l(28.0)),
            ..us.clone()
        };
        assert_eq!(
            calculate_meld3(&us).unwrap().raw_score,
            calculate_meld3(&si).unwrap().raw_score
        );
    }

    #[test]
    fn plausibility_checks_enforce_exact_pre_math_bounds() {
        let low_valid = Meld3Input {
            variant: Meld3Variant::WithAlbumin,
            age: 30,
            age_at_registration: 30,
            sex: Sex::Male,
            bilirubin: Bilirubin::mg_dl(0.0),
            inr: 0.5,
            creatinine: Creatinine::mg_dl(0.01),
            sodium: Sodium::meq_l(100.0),
            albumin: Some(Albumin::g_dl(0.5)),
            dialysis: false,
            anticoagulated: false,
        };
        assert!(calculate_meld3(&low_valid).is_ok());

        let high_valid = Meld3Input {
            bilirubin: Bilirubin::mg_dl(60.0),
            inr: 20.0,
            creatinine: Creatinine::mg_dl(40.0),
            sodium: Sodium::meq_l(200.0),
            albumin: Some(Albumin::g_dl(9.9)),
            ..low_valid.clone()
        };
        assert!(calculate_meld3(&high_valid).is_ok());

        let all_bad = Meld3Input {
            bilirubin: Bilirubin::mg_dl(60.1),
            inr: 20.1,
            creatinine: Creatinine::mg_dl(0.005),
            sodium: Sodium::meq_l(99.9),
            albumin: Some(Albumin::g_dl(10.0)),
            ..low_valid
        };
        let err = calculate_meld3(&all_bad).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::ImplausibleInput { ref violations, .. } if violations.len() == 5
        ));
    }

    #[test]
    fn anticoagulated_warfarin_flag_emits_warning_without_changing_score() {
        let base = Meld3Input {
            variant: Meld3Variant::WithAlbumin,
            age: 60,
            age_at_registration: 60,
            sex: Sex::Male,
            bilirubin: Bilirubin::mg_dl(2.0),
            inr: 2.8,
            creatinine: Creatinine::mg_dl(1.3),
            sodium: Sodium::meq_l(134.0),
            albumin: Some(Albumin::g_dl(3.1)),
            dialysis: false,
            anticoagulated: false,
        };
        let mut on_warfarin = base.clone();
        on_warfarin.anticoagulated = true;

        let r_off = calculate_meld3(&base).unwrap();
        let r_on = calculate_meld3(&on_warfarin).unwrap();
        assert_eq!(r_off.score, r_on.score);
        assert_eq!(r_off.raw_score, r_on.raw_score);
        assert_eq!(r_off.flags, [] as [&str; 0]);
        assert!(
            r_on.flags
                .iter()
                .any(|f| f == "inr_inflated_by_anticoagulation")
        );
    }

    #[test]
    fn meld3_monotonicity_in_bilirubin_inr_and_creatinine() {
        for &na in &[125.0, 131.0, 137.0] {
            for &alb in &[1.5, 2.5, 3.5] {
                let mut prev_bili = 0.0;
                for &b in &[0.5, 1.0, 2.0, 10.0, 35.0, 60.0] {
                    let s = calculate_meld3(&Meld3Input {
                        variant: Meld3Variant::WithAlbumin,
                        age: 50,
                        age_at_registration: 50,
                        sex: Sex::Male,
                        bilirubin: Bilirubin::mg_dl(b),
                        inr: 1.5,
                        creatinine: Creatinine::mg_dl(1.5),
                        sodium: Sodium::meq_l(na),
                        albumin: Some(Albumin::g_dl(alb)),
                        dialysis: false,
                        anticoagulated: false,
                    })
                    .unwrap()
                    .score;
                    assert!(s >= prev_bili);
                    prev_bili = s;
                }

                let mut prev_cr = 0.0;
                for &c in &[0.5, 1.0, 1.8, 2.7, 3.0, 5.0] {
                    let s = calculate_meld3(&Meld3Input {
                        variant: Meld3Variant::WithAlbumin,
                        age: 50,
                        age_at_registration: 50,
                        sex: Sex::Male,
                        bilirubin: Bilirubin::mg_dl(3.0),
                        inr: 1.5,
                        creatinine: Creatinine::mg_dl(c),
                        sodium: Sodium::meq_l(na),
                        albumin: Some(Albumin::g_dl(alb)),
                        dialysis: false,
                        anticoagulated: false,
                    })
                    .unwrap()
                    .score;
                    assert!(s >= prev_cr);
                    prev_cr = s;
                }
            }
        }
    }

    #[test]
    fn meld3_sodium_and_albumin_monotonicity_plus_kim2021_crossover_notes() {
        let mut prev_na_score = 0.0;
        for &na in &[140.0, 137.0, 133.0, 128.0, 125.0, 120.0] {
            let s = calculate_meld3(&Meld3Input {
                variant: Meld3Variant::WithAlbumin,
                age: 50,
                age_at_registration: 50,
                sex: Sex::Male,
                bilirubin: Bilirubin::mg_dl(15.0),
                inr: 1.4,
                creatinine: Creatinine::mg_dl(1.5),
                sodium: Sodium::meq_l(na),
                albumin: Some(Albumin::g_dl(3.0)),
                dialysis: false,
                anticoagulated: false,
            })
            .unwrap()
            .score;
            assert!(s >= prev_na_score);
            prev_na_score = s;
        }

        let mut prev_alb_score = 0.0;
        for &alb in &[4.0, 3.5, 3.0, 2.2, 1.5, 1.0] {
            let s = calculate_meld3(&Meld3Input {
                variant: Meld3Variant::WithAlbumin,
                age: 50,
                age_at_registration: 50,
                sex: Sex::Male,
                bilirubin: Bilirubin::mg_dl(3.0),
                inr: 1.4,
                creatinine: Creatinine::mg_dl(2.5),
                sodium: Sodium::meq_l(134.0),
                albumin: Some(Albumin::g_dl(alb)),
                dialysis: false,
                anticoagulated: false,
            })
            .unwrap()
            .score;
            assert!(s >= prev_alb_score);
            prev_alb_score = s;
        }

        let crossover = calculate_meld3(&Meld3Input {
            variant: Meld3Variant::WithAlbumin,
            age: 50,
            age_at_registration: 50,
            sex: Sex::Male,
            bilirubin: Bilirubin::mg_dl(1.0),
            inr: 1.0,
            creatinine: Creatinine::mg_dl(3.0),
            sodium: Sodium::meq_l(137.0),
            albumin: Some(Albumin::g_dl(1.5)),
            dialysis: false,
            anticoagulated: false,
        })
        .unwrap();
        assert!(
            crossover
                .notes
                .iter()
                .any(|n| n.contains("interaction") && n.contains("2.75"))
        );
    }

    #[test]
    fn meld_na_step1_rounding_threshold_11_and_non_negative_sodium_at_ceiling() {
        // Unrounded base MELD(i) = 11.46 (bili=3.80 -> 3.78*ln(3.80)+6.43 = 11.476 -> rounds to 11 <= 11): skips Na!
        let rounds_to_11 = MeldNaInput {
            variant: MeldNaVariant::MeldNa,
            age: 50,
            bilirubin: Bilirubin::mg_dl(3.80),
            inr: 1.0,
            creatinine: Creatinine::mg_dl(1.0),
            sodium: Some(Sodium::meq_l(125.0)),
            dialysis: false,
            anticoagulated: false,
        };
        let res_11 = calculate_meld_na(&rounds_to_11).unwrap();
        assert_eq!(res_11.variant.as_deref(), Some("meld_na"));
        assert_eq!(res_11.score, 11.0);

        // Unrounded base MELD(i) = 11.53 (bili=3.86 -> 3.78*ln(3.86)+6.43 = 11.536 -> rounds to 12 > 11): applies Na!
        let rounds_to_12 = MeldNaInput {
            bilirubin: Bilirubin::mg_dl(3.86),
            ..rounds_to_11.clone()
        };
        let res_12 = calculate_meld_na(&rounds_to_12).unwrap();
        // 12 + (1.32 - 0.033*12)*12 = 12 + 11.088 = 23.088 -> 23
        assert_eq!(res_12.score, 23.0);
        assert!(
            res_11
                .flags
                .iter()
                .any(|f| f == "legacy_allocation_score_superseded_by_meld3")
        );

        // Original `meld` variant omits sodium completely and returns MELD(i) = 12.
        let orig_meld = MeldNaInput {
            variant: MeldNaVariant::Meld,
            sodium: None,
            ..rounds_to_12
        };
        let res_orig = calculate_meld_na(&orig_meld).unwrap();
        assert_eq!(res_orig.score_name, "MELD");
        assert_eq!(res_orig.variant.as_deref(), Some("meld"));
        assert_eq!(res_orig.score, 12.0);
        assert_eq!(res_orig.breakdown.len(), 4);

        // Missing sodium in `meld_na` variant hard-stops.
        let mut missing_na = rounds_to_11;
        missing_na.sodium = None;
        let err = calculate_meld_na(&missing_na).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::MissingFields { ref missing, .. }
            if missing.len() == 1 && missing[0].field == "sodium"
        ));

        let ceiling_hypona = MeldNaInput {
            variant: MeldNaVariant::MeldNa,
            age: 50,
            bilirubin: Bilirubin::mg_dl(30.0),
            inr: 5.0,
            creatinine: Creatinine::mg_dl(4.0),
            sodium: Some(Sodium::meq_l(125.0)),
            dialysis: true,
            anticoagulated: true,
        };
        let res_ceil = calculate_meld_na(&ceiling_hypona).unwrap();
        assert_eq!(res_ceil.score, 40.0);
        let na_row = res_ceil
            .breakdown
            .iter()
            .find(|b| b.name.contains("sodium"))
            .unwrap();
        assert!(na_row.contribution >= 0.0);
        assert!(
            res_ceil
                .flags
                .iter()
                .any(|f| f == "inr_inflated_by_anticoagulation")
        );
    }

    mod prop_tests {
        use super::*;
        use proptest::prelude::*;

        fn sex_strategy() -> impl Strategy<Value = Sex> {
            prop_oneof![Just(Sex::Male), Just(Sex::Female)]
        }

        fn meld3_variant_strategy() -> impl Strategy<Value = Meld3Variant> {
            prop_oneof![
                Just(Meld3Variant::WithAlbumin),
                Just(Meld3Variant::WithoutAlbumin)
            ]
        }

        fn meld_na_variant_strategy() -> impl Strategy<Value = MeldNaVariant> {
            prop_oneof![Just(MeldNaVariant::MeldNa), Just(MeldNaVariant::Meld)]
        }

        proptest! {
            #[test]
            fn meld3_bounds_rounding_and_anticoagulated_invariance(
                variant in meld3_variant_strategy(),
                age in 12_u8..=120_u8,
                reg_offset in 0_u8..=108_u8,
                sex in sex_strategy(),
                bili in 0.0_f64..=60.0_f64,
                inr in 0.5_f64..=20.0_f64,
                cr in 0.01_f64..=40.0_f64,
                na in 100.0_f64..=200.0_f64,
                alb in 0.5_f64..=9.9_f64,
                dialysis in any::<bool>(),
                anticoagulated in any::<bool>(),
            ) {
                let age_at_reg = age.saturating_sub(reg_offset.min(age));
                let input = Meld3Input {
                    variant,
                    age,
                    age_at_registration: age_at_reg,
                    sex,
                    bilirubin: Bilirubin::mg_dl(bili),
                    inr,
                    creatinine: Creatinine::mg_dl(cr),
                    sodium: Sodium::meq_l(na),
                    albumin: (variant == Meld3Variant::WithAlbumin).then_some(Albumin::g_dl(alb)),
                    dialysis,
                    anticoagulated,
                };
                let res = calculate_meld3(&input).unwrap();
                prop_assert!((6.0..=40.0).contains(&res.score));
                let raw = res.raw_score.unwrap();
                prop_assert!((res.score - raw.round().clamp(6.0, 40.0)).abs() <= 1.0);

                // Toggling anticoagulated only emits a flag, never changing score or raw_score.
                let toggled = Meld3Input {
                    anticoagulated: !anticoagulated,
                    ..input
                };
                let res_toggled = calculate_meld3(&toggled).unwrap();
                prop_assert_eq!(res.score, res_toggled.score);
                prop_assert_eq!(res.raw_score, res_toggled.raw_score);
            }

            #[test]
            fn meld3_monotonic_in_bili_inr_creatinine_and_non_crossover_na_alb(
                variant in meld3_variant_strategy(),
                age in 12_u8..=120_u8,
                reg_offset in 0_u8..=108_u8,
                sex in sex_strategy(),
                b1 in 0.0_f64..=30.0_f64,
                b2 in 0.0_f64..=30.0_f64,
                i1 in 0.5_f64..=20.0_f64,
                i2 in 0.5_f64..=20.0_f64,
                c1 in 0.01_f64..=2.7_f64,
                c2 in 0.01_f64..=2.7_f64,
                na1 in 100.0_f64..=200.0_f64,
                na2 in 100.0_f64..=200.0_f64,
                alb1 in 0.5_f64..=9.9_f64,
                alb2 in 0.5_f64..=9.9_f64,
            ) {
                let (b_lo, b_hi) = if b1 <= b2 { (b1, b2) } else { (b2, b1) };
                let (i_lo, i_hi) = if i1 <= i2 { (i1, i2) } else { (i2, i1) };
                let (c_lo, c_hi) = if c1 <= c2 { (c1, c2) } else { (c2, c1) };
                let (na_lo, na_hi) = if na1 <= na2 { (na1, na2) } else { (na2, na1) };
                let (alb_lo, alb_hi) = if alb1 <= alb2 { (alb1, alb2) } else { (alb2, alb1) };

                let base = Meld3Input {
                    variant,
                    age,
                    age_at_registration: age.saturating_sub(reg_offset.min(age)),
                    sex,
                    bilirubin: Bilirubin::mg_dl(b_lo),
                    inr: i_lo,
                    creatinine: Creatinine::mg_dl(c_lo),
                    sodium: Sodium::meq_l(na_hi),
                    albumin: (variant == Meld3Variant::WithAlbumin).then_some(Albumin::g_dl(alb_hi)),
                    dialysis: false,
                    anticoagulated: false,
                };
                // Increasing bili, inr, cr and decreasing sodium/albumin (below published crossover) never decreases raw_score.
                let worse = Meld3Input {
                    bilirubin: Bilirubin::mg_dl(b_hi),
                    inr: i_hi,
                    creatinine: Creatinine::mg_dl(c_hi),
                    sodium: Sodium::meq_l(na_lo),
                    albumin: (variant == Meld3Variant::WithAlbumin).then_some(Albumin::g_dl(alb_lo)),
                    ..base.clone()
                };
                let r_base = calculate_meld3(&base).unwrap();
                let r_worse = calculate_meld3(&worse).unwrap();
                prop_assert!(r_worse.raw_score.unwrap() + 1e-9 >= r_base.raw_score.unwrap());
                prop_assert!(r_worse.score >= r_base.score);
            }

            #[test]
            fn meld3_us_and_si_units_match_across_random_inputs(
                variant in meld3_variant_strategy(),
                age in 12_u8..=120_u8,
                sex in sex_strategy(),
                bili in 0.1_f64..=55.0_f64,
                inr in 0.5_f64..=19.0_f64,
                cr in 0.1_f64..=35.0_f64,
                na in 105.0_f64..=195.0_f64,
                alb in 0.6_f64..=9.5_f64,
                dialysis in any::<bool>(),
            ) {
                let us = Meld3Input {
                    variant,
                    age,
                    age_at_registration: age,
                    sex,
                    bilirubin: Bilirubin::mg_dl(bili),
                    inr,
                    creatinine: Creatinine::mg_dl(cr),
                    sodium: Sodium::meq_l(na),
                    albumin: (variant == Meld3Variant::WithAlbumin).then_some(Albumin::g_dl(alb)),
                    dialysis,
                    anticoagulated: false,
                };
                let si = Meld3Input {
                    bilirubin: Bilirubin::umol_l(bili * BILIRUBIN_UMOL_PER_MG_DL),
                    creatinine: Creatinine::umol_l(cr * CREATININE_UMOL_PER_MG_DL),
                    sodium: Sodium::mmol_l(na),
                    albumin: (variant == Meld3Variant::WithAlbumin).then_some(Albumin::g_l(alb * 10.0)),
                    ..us.clone()
                };
                let r_us = calculate_meld3(&us).unwrap();
                let r_si = calculate_meld3(&si).unwrap();
                prop_assert!((r_us.raw_score.unwrap() - r_si.raw_score.unwrap()).abs() <= 0.02);
            }

            #[test]
            fn meld_na_bounds_and_monotonicity(
                variant in meld_na_variant_strategy(),
                age in 12_u8..=120_u8,
                b1 in 0.0_f64..=60.0_f64,
                b2 in 0.0_f64..=60.0_f64,
                i1 in 0.5_f64..=20.0_f64,
                i2 in 0.5_f64..=20.0_f64,
                c1 in 0.01_f64..=40.0_f64,
                c2 in 0.01_f64..=40.0_f64,
                na1 in 100.0_f64..=200.0_f64,
                na2 in 100.0_f64..=200.0_f64,
            ) {
                let (b_lo, b_hi) = if b1 <= b2 { (b1, b2) } else { (b2, b1) };
                let (i_lo, i_hi) = if i1 <= i2 { (i1, i2) } else { (i2, i1) };
                let (c_lo, c_hi) = if c1 <= c2 { (c1, c2) } else { (c2, c1) };
                let (na_lo, na_hi) = if na1 <= na2 { (na1, na2) } else { (na2, na1) };

                let base = MeldNaInput {
                    variant,
                    age,
                    bilirubin: Bilirubin::mg_dl(b_lo),
                    inr: i_lo,
                    creatinine: Creatinine::mg_dl(c_lo),
                    sodium: (variant == MeldNaVariant::MeldNa).then_some(Sodium::meq_l(na_hi)),
                    dialysis: false,
                    anticoagulated: false,
                };
                let worse = MeldNaInput {
                    bilirubin: Bilirubin::mg_dl(b_hi),
                    inr: i_hi,
                    creatinine: Creatinine::mg_dl(c_hi),
                    sodium: (variant == MeldNaVariant::MeldNa).then_some(Sodium::meq_l(na_lo)),
                    ..base.clone()
                };
                let r_base = calculate_meld_na(&base).unwrap();
                let r_worse = calculate_meld_na(&worse).unwrap();
                prop_assert!((6.0..=40.0).contains(&r_base.score));
                prop_assert!((6.0..=40.0).contains(&r_worse.score));
                prop_assert!(r_worse.score >= r_base.score);
            }
        }
    }
}
