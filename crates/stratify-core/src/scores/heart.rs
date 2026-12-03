use crate::error::{FieldViolation, StratifyError};
use crate::types::{
    CLINICAL_DISCLAIMER, Citation, CompactScoreResult, ComponentBreakdown, RiskTier, ScoreRange,
    ScoreResult,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fmt;

/// Clinical suspicion of cardiac ischemia from patient history (H component).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HistorySuspicion {
    /// Non-specific or clearly non-cardiac chest pain features (0 points).
    SlightlySuspicious,
    /// Both suspicious and non-suspicious elements present (1 point).
    ModeratelySuspicious,
    /// Predominantly typical ischemic features: retrosternal pressure, radiation to jaw/arm, diaphoresis, exertional trigger (2 points).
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

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SlightlySuspicious => "slightly_suspicious",
            Self::ModeratelySuspicious => "moderately_suspicious",
            Self::HighlySuspicious => "highly_suspicious",
        }
    }
}

impl fmt::Display for HistorySuspicion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Presenting ECG interpretation (E component; Six 2008 / Backus 2013).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EcgFinding {
    /// Normal ECG per Minnesota criteria (0 points).
    Normal,
    /// Repolarization abnormalities without significant ST depression, OR bundle branch block (LBBB/RBBB), LVH, digoxin effect, or implanted pacemaker (1 point).
    NonSpecificRepolarization,
    /// Significant ischemic ST-segment depression/deviation in the absence of BBB, LVH, pacing, or digoxin (2 points; note: acute STEMI must set `stemi: true` and is excluded).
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

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::NonSpecificRepolarization => "non_specific_repolarization",
            Self::SignificantStDeviation => "significant_st_deviation",
        }
    }
}

impl fmt::Display for EcgFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Baseline troponin relative to local 99th-percentile upper limit of normal (T component).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TroponinLevel {
    /// At or below the local upper limit of normal (<=1x ULN) (0 points).
    Normal,
    /// Above >1x up to <=3x the upper limit of normal (1-3x ULN) (1 point).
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

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal (<=1x ULN)",
            Self::MildlyElevated => "mildly_elevated (1-3x ULN)",
            Self::MarkedlyElevated => "markedly_elevated (>3x ULN)",
        }
    }
}

impl fmt::Display for TroponinLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Model variant for HEART chest pain risk stratification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HeartVariant {
    /// HEART Pathway (Mahler et al. 2015 / 2021 AHA/ACC): escalates numeric scores 0-3 when troponin >1x ULN or ischemic ST deviation is present.
    HeartPathway,
    /// Original Six et al. 2008 / Backus et al. 2013 numeric stratification (0-3 Low, 4-6 Moderate, 7-10 High), emitting warning flags without tier escalation.
    Classic,
}

impl HeartVariant {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HeartPathway => "heart_pathway",
            Self::Classic => "classic",
        }
    }
}

impl fmt::Display for HeartVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

const HEART_CITATIONS: &[Citation] = &[
    Citation {
        authors: Cow::Borrowed("Six AJ, Backus BE, Kelder JC"),
        title: Cow::Borrowed("Chest pain in the emergency room: value of the HEART score"),
        journal: Cow::Borrowed("Netherlands Heart Journal"),
        year: 2008,
        pmid: Some(Cow::Borrowed("18665203")),
    },
    Citation {
        authors: Cow::Borrowed("Backus BE, Six AJ, Kelder JC, et al."),
        title: Cow::Borrowed(
            "A prospective validation of the HEART score for chest pain patients at the emergency department",
        ),
        journal: Cow::Borrowed("International Journal of Cardiology"),
        year: 2013,
        pmid: Some(Cow::Borrowed("23465250")),
    },
    Citation {
        authors: Cow::Borrowed("Mahler SA, Riley RF, Hiestand BC, et al."),
        title: Cow::Borrowed(
            "The HEART Pathway randomized trial: identifying emergency department patients with acute chest pain for early discharge",
        ),
        journal: Cow::Borrowed("Circulation: Cardiovascular Quality and Outcomes"),
        year: 2015,
        pmid: Some(Cow::Borrowed("25737484")),
    },
    Citation {
        authors: Cow::Borrowed("Gulati M, Levy PD, Mukherjee D, et al."),
        title: Cow::Borrowed(
            "2021 AHA/ACC/ASE/CHEST/SAEM/SCCT/SCMR Guideline for the Evaluation and Diagnosis of Chest Pain",
        ),
        journal: Cow::Borrowed("Circulation"),
        year: 2021,
        pmid: Some(Cow::Borrowed("34709879")),
    },
];

/// Input parameters for the HEART score for undifferentiated ED chest pain (adults >=18 years, non-STEMI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HeartInput {
    /// Explicit HEART stratification variant (`"heart_pathway"` Mahler 2015 safety overrides, or `"classic"` Six 2008 / Backus 2013 numeric tiers).
    pub variant: HeartVariant,
    /// Clinical suspicion from history (`slightly_suspicious`, `moderately_suspicious`, or `highly_suspicious`).
    pub history: HistorySuspicion,
    /// Presenting ECG (`normal`, `non_specific_repolarization` [includes BBB/LVH/digoxin/pacemaker], or `significant_st_deviation`).
    pub ecg: EcgFinding,
    /// Patient age in years (18..=120; <45 = 0, 45-64 = 1, >=65 = 2).
    #[schemars(range(min = 18, max = 120))]
    pub age: u8,
    /// Count of traditional cardiovascular risk factors (0..=6: HTN, hypercholesterolemia, DM, obesity BMI>30, smoking current or <=3mo cessation, family history CVD <65y).
    #[schemars(range(min = 0, max = 6))]
    pub risk_factors: u8,
    /// Known history of atherosclerotic disease (prior MI, PCI/CABG, CVA/TIA, or PAD). Overrides R component to 2 points.
    pub atherosclerotic_disease: bool,
    /// Initial troponin level relative to local ULN (`normal`, `mildly_elevated`, or `markedly_elevated`).
    pub troponin: TroponinLevel,
    /// Acute ST-segment elevation myocardial infarction (STEMI) or STEMI-equivalent coronary occlusion (excluded from HEART; refuses calculation and directs to emergent reperfusion).
    pub stemi: bool,
}

/// Validates applicability, risk-factor bounds, and STEMI exclusion before any calculation runs.
pub fn validate(input: &HeartInput) -> Result<(), StratifyError> {
    let mut violations = Vec::new();
    if !(18..=120).contains(&input.age) {
        violations.push(FieldViolation {
            field: "age".to_string(),
            value: input.age.to_string(),
            expected: "integer between 18 and 120 years".to_string(),
            message: "HEART score is validated only for adult patients aged 18 to 120 years"
                .to_string(),
        });
    }
    if input.risk_factors > 6 {
        violations.push(FieldViolation {
            field: "risk_factors".to_string(),
            value: input.risk_factors.to_string(),
            expected: "integer between 0 and 6".to_string(),
            message: "HEART defines 6 traditional cardiovascular risk factors (HTN, hypercholesterolemia, DM, obesity BMI>30, smoking current/<=3mo, family history CVD <65y)".to_string(),
        });
    }
    if input.stemi {
        violations.push(FieldViolation {
            field: "stemi".to_string(),
            value: "true".to_string(),
            expected: "false (undifferentiated non-STEMI chest pain only)".to_string(),
            message: "HEART score is contraindicated in acute STEMI (excluded from Six 2008 and Backus 2013); activate immediate emergent reperfusion / cardiac catheterization protocol".to_string(),
        });
    }
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("heart", violations));
    }
    Ok(())
}

const fn formula_version_for(variant: HeartVariant) -> &'static str {
    match variant {
        HeartVariant::HeartPathway => {
            "Six et al. 2008 / Backus et al. 2013 / HEART Pathway (heart_pathway)"
        }
        HeartVariant::Classic => "Six et al. 2008 / Backus et al. 2013 (classic)",
    }
}

/// Zero-allocation compact HEART score calculation (skips breakdown, notes, and citations).
pub fn calculate_compact(input: &HeartInput) -> Result<CompactScoreResult, StratifyError> {
    validate(input)?;

    let total = input.history.points()
        + input.ecg.points()
        + age_points(input.age)
        + risk_factor_points(input.risk_factors, input.atherosclerotic_disease)
        + input.troponin.points();

    let mut flags = Vec::new();
    let (risk_tier, risk_estimate, interpretation) = stratify(
        input.variant,
        total,
        input.troponin,
        input.ecg,
        &mut flags,
        None,
    );

    Ok(CompactScoreResult {
        score_id: Cow::Borrowed("heart"),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: f64::from(total),
        score_range: ScoreRange {
            min: 0.0,
            max: 10.0,
        },
        risk_tier,
        risk_estimate: Cow::Borrowed(risk_estimate),
        interpretation: Cow::Borrowed(interpretation),
        flags,
        formula_version: Cow::Borrowed(formula_version_for(input.variant)),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
    })
}

/// Calculates the HEART score (0-10) for 6-week MACE risk stratification in undifferentiated chest pain.
pub fn calculate(input: &HeartInput) -> Result<ScoreResult, StratifyError> {
    validate(input)?;

    let h_pts = input.history.points();
    let e_pts = input.ecg.points();
    let a_pts = age_points(input.age);
    let r_pts = risk_factor_points(input.risk_factors, input.atherosclerotic_disease);
    let t_pts = input.troponin.points();
    let total = h_pts + e_pts + a_pts + r_pts + t_pts;

    let mut flags = Vec::new();
    let mut notes = Vec::new();
    if input.atherosclerotic_disease && input.risk_factors < 3 {
        notes.push(Cow::Borrowed(
            "History of atherosclerotic disease (prior MI, PCI/CABG, CVA/TIA, or PAD) automatically assigns 2 points for the Risk Factors (R) component.",
        ));
    }
    if input.ecg == EcgFinding::NonSpecificRepolarization {
        notes.push(Cow::Borrowed(
            "Per Backus et al. 2013, bundle branch block, LVH, digoxin repolarization changes, and paced rhythms are scored as 1 point (non-specific repolarization), not 2 points.",
        ));
    }

    let (risk_tier, risk_estimate, interpretation) = stratify(
        input.variant,
        total,
        input.troponin,
        input.ecg,
        &mut flags,
        Some(&mut notes),
    );
    let breakdown = build_breakdown(input, h_pts, e_pts, a_pts, r_pts, t_pts);

    Ok(ScoreResult {
        score_id: Cow::Borrowed("heart"),
        score_name: Cow::Borrowed("HEART Score"),
        formula_version: Cow::Borrowed(formula_version_for(input.variant)),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: f64::from(total),
        raw_score: None,
        score_range: ScoreRange {
            min: 0.0,
            max: 10.0,
        },
        risk_tier,
        risk_estimate: Cow::Borrowed(risk_estimate),
        interpretation: Cow::Borrowed(interpretation),
        breakdown,
        flags,
        notes,
        citations: Cow::Borrowed(HEART_CITATIONS),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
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

/// Stratifies HEART scores (`0..=3`, `4..=6`, `7..=10`) into `RiskTier` and clinical guidance.
///
/// Provenance:
/// - **Numeric score bands (`0-3`, `4-6`, `7-10`) & 6-week MACE rates (`1.7%`, `16.6%`, `50.1%`):**
///   Six et al., *Neth Heart J* 2008 (PMID `18665203`) and Backus et al., *Int J Cardiol* 2013
///   (PMID `23465250`).
/// - **Low-score (`0-3`) disqualification on elevated troponin or ischemic ST deviation:**
///   HEART Pathway (Mahler et al., *Circ Cardiovasc Qual Outcomes* 2015, PMID `25737484`) and
///   2021 AHA/ACC Chest Pain Guideline (Gulati et al., *Circulation* 2021, PMID `34709879`).
/// - **Tier escalation split (`>3x ULN` -> `High` vs `1-3x ULN` / ST deviation -> `Moderate` on `0-3`):**
///   House safety-tier convention on top of the HEART Pathway early-discharge disqualification rule.
fn stratify(
    variant: HeartVariant,
    total: u8,
    troponin: TroponinLevel,
    ecg: EcgFinding,
    flags: &mut Vec<Cow<'static, str>>,
    notes: Option<&mut Vec<Cow<'static, str>>>,
) -> (RiskTier, &'static str, &'static str) {
    let stratified = match total {
        0..=3 => stratify_low_numeric(variant, troponin, ecg, flags, notes),
        4..=6 => (
            RiskTier::Moderate,
            "16.6% 6-week MACE risk (Backus et al. 2013; 12.0%-16.6% across validation cohorts)",
            "Moderate short-term MACE risk. Admit or observe for serial troponins, cardiology/inpatient evaluation, and non-invasive or invasive ischemia testing.",
        ),
        _ => (
            RiskTier::High,
            "50.1% 6-week MACE risk (Backus et al. 2013; 50.1%-65.0% across validation cohorts)",
            "High short-term MACE risk. Urgent hospital admission, cardiology consultation, and consideration for early invasive coronary strategy.",
        ),
    };
    if troponin == TroponinLevel::MarkedlyElevated {
        flags.push(Cow::Borrowed("markedly_elevated_troponin"));
    }
    stratified
}

fn stratify_low_numeric(
    variant: HeartVariant,
    troponin: TroponinLevel,
    ecg: EcgFinding,
    flags: &mut Vec<Cow<'static, str>>,
    mut notes: Option<&mut Vec<Cow<'static, str>>>,
) -> (RiskTier, &'static str, &'static str) {
    let trop_elevated = troponin != TroponinLevel::Normal;
    let st_deviation = ecg == EcgFinding::SignificantStDeviation;

    if variant == HeartVariant::Classic {
        if trop_elevated {
            flags.push(Cow::Borrowed(
                "elevated_troponin_with_low_classic_heart_score",
            ));
            if let Some(notes) = notes.as_deref_mut() {
                notes.push(Cow::Borrowed(
                    "Warning: classic Six 2008 / Backus 2013 tiering assigns Low risk to numeric scores 0-3, but troponin is elevated (>1x ULN); HEART Pathway (heart_pathway variant) disqualifies early discharge.",
                ));
            }
        }
        if st_deviation {
            flags.push(Cow::Borrowed(
                "ischemic_st_deviation_with_low_classic_heart_score",
            ));
            if let Some(notes) = notes.as_deref_mut() {
                notes.push(Cow::Borrowed(
                    "Warning: classic Six 2008 / Backus 2013 tiering assigns Low risk to numeric scores 0-3, but significant ischemic ST deviation is present; HEART Pathway (heart_pathway variant) disqualifies early discharge.",
                ));
            }
        }
        return (
            RiskTier::Low,
            "1.7% 6-week MACE risk (Backus et al. 2013; 0.9%-1.7% across validation cohorts)",
            "Low numeric HEART score (0-3) per classic Six 2008 / Backus 2013 strata; evaluate troponin/ECG flags and serial biomarkers before discharge.",
        );
    }

    if trop_elevated {
        flags.push(Cow::Borrowed("elevated_troponin_overrides_low_heart_score"));
    }
    if st_deviation {
        flags.push(Cow::Borrowed(
            "ischemic_st_deviation_overrides_low_heart_score",
        ));
    }

    if troponin == TroponinLevel::MarkedlyElevated {
        if let Some(notes) = notes {
            notes.push(Cow::Borrowed(
                "Critical override: despite arithmetic HEART score <= 3, troponin >3x ULN indicates acute myocardial injury/NSTEMI and disqualifies early low-risk discharge per HEART Pathway and AHA/ACC guidelines.",
            ));
        }
        (
            RiskTier::High,
            "Elevated acute MACE risk due to troponin >3x ULN (overrides numeric 0-3 cohort rate of 1.7%)",
            "Do NOT discharge as low-risk despite numeric HEART score <= 3: markedly elevated troponin (>3x ULN) requires inpatient admission, serial biomarkers, and cardiology evaluation for NSTEMI/acute myocardial injury.",
        )
    } else if trop_elevated || st_deviation {
        if let Some(notes) = notes {
            notes.push(Cow::Borrowed(
                "Clinical override: per HEART Pathway (Mahler et al. 2015) and ACEP/AHA/ACC guidelines, any troponin elevation (>1x ULN) or new ischemic ST-segment deviation disqualifies early low-risk discharge regardless of arithmetic HEART score <= 3.",
            ));
        }
        (
            RiskTier::Moderate,
            "Elevated short-term MACE risk due to positive troponin or ischemic ST deviation (overrides numeric 0-3 cohort rate of 1.7%)",
            "Do NOT discharge as low-risk despite numeric HEART score <= 3: elevated troponin or significant ischemic ST deviation requires repeat serial troponins, observation/admission, and ischemia workup.",
        )
    } else {
        if let Some(notes) = notes {
            notes.push(Cow::Borrowed(
                "Timing caveat: if chest pain onset was <3 hours before initial troponin draw, repeat serial troponin (e.g., 0h and 3h per HEART Pathway) is required before early discharge.",
            ));
        }
        (
            RiskTier::Low,
            "1.7% 6-week MACE risk (Backus et al. 2013; 0.9%-1.7% across validation cohorts)",
            "Low short-term MACE risk. Candidate for early discharge with outpatient follow-up once serial troponins are confirmed negative (e.g., 0h/3h HEART Pathway).",
        )
    }
}

const RF_INPUT_PLAIN: [&str; 7] = [
    "0 risk factor(s)",
    "1 risk factor(s)",
    "2 risk factor(s)",
    "3 risk factor(s)",
    "4 risk factor(s)",
    "5 risk factor(s)",
    "6 risk factor(s)",
];

const RF_INPUT_CAD: [&str; 7] = [
    "0 risk factor(s) + atherosclerotic disease",
    "1 risk factor(s) + atherosclerotic disease",
    "2 risk factor(s) + atherosclerotic disease",
    "3 risk factor(s) + atherosclerotic disease",
    "4 risk factor(s) + atherosclerotic disease",
    "5 risk factor(s) + atherosclerotic disease",
    "6 risk factor(s) + atherosclerotic disease",
];

fn build_breakdown(
    input: &HeartInput,
    h_pts: u8,
    e_pts: u8,
    a_pts: u8,
    r_pts: u8,
    t_pts: u8,
) -> Vec<ComponentBreakdown> {
    let rf_idx = usize::from(input.risk_factors.min(6));
    let r_input = if input.atherosclerotic_disease {
        Cow::Borrowed(RF_INPUT_CAD[rf_idx])
    } else {
        Cow::Borrowed(RF_INPUT_PLAIN[rf_idx])
    };
    let r_note = (input.atherosclerotic_disease && input.risk_factors < 3)
        .then_some(Cow::Borrowed("Atherosclerotic disease overrides to +2"));
    let a_note = match input.age {
        65.. => Some(Cow::Borrowed("Age >=65 contributes +2")),
        45..=64 => Some(Cow::Borrowed("Age 45-64 contributes +1")),
        _ => None,
    };

    vec![
        ComponentBreakdown {
            name: Cow::Borrowed("History (H)"),
            input: Cow::Borrowed(input.history.as_str()),
            effective_value: None,
            contribution: f64::from(h_pts),
            note: None,
        },
        ComponentBreakdown {
            name: Cow::Borrowed("ECG (E)"),
            input: Cow::Borrowed(input.ecg.as_str()),
            effective_value: None,
            contribution: f64::from(e_pts),
            note: None,
        },
        ComponentBreakdown {
            name: Cow::Borrowed("Age (A)"),
            input: Cow::Owned(format!("{} years", input.age)),
            effective_value: None,
            contribution: f64::from(a_pts),
            note: a_note,
        },
        ComponentBreakdown {
            name: Cow::Borrowed("Risk factors (R)"),
            input: r_input,
            effective_value: None,
            contribution: f64::from(r_pts),
            note: r_note,
        },
        ComponentBreakdown {
            name: Cow::Borrowed("Troponin (T)"),
            input: Cow::Borrowed(input.troponin.as_str()),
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

    fn base_heart() -> HeartInput {
        HeartInput {
            variant: HeartVariant::HeartPathway,
            history: HistorySuspicion::SlightlySuspicious,
            ecg: EcgFinding::Normal,
            age: 35,
            risk_factors: 0,
            atherosclerotic_disease: false,
            troponin: TroponinLevel::Normal,
            stemi: false,
        }
    }

    #[test]
    fn minimum_score_zero_true_low_risk_and_verified_six2008_pmid() {
        let res = calculate(&base_heart()).unwrap();
        assert_eq!(res.variant.as_deref(), Some("heart_pathway"));
        assert_eq!(res.score, 0.0);
        assert_eq!(res.risk_tier, RiskTier::Low);
        assert_eq!(res.flags, [] as [&str; 0]);
        assert!(res.notes.iter().any(|n| n.contains("serial troponin")));
        assert!(
            res.citations
                .iter()
                .any(|c| c.pmid.as_deref() == Some("18665203"))
        );
    }

    #[test]
    fn refuses_acute_stemi_before_math() {
        let mut stemi_case = base_heart();
        stemi_case.stemi = true;
        stemi_case.ecg = EcgFinding::SignificantStDeviation;
        let err = calculate(&stemi_case).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 1
                && violations[0].field == "stemi"
                && violations[0].message.contains("reperfusion")
        ));
    }

    #[test]
    fn positive_troponin_or_ischemic_st_deviation_overrides_low_numeric_score() {
        let mut trop_marked = base_heart();
        trop_marked.troponin = TroponinLevel::MarkedlyElevated;
        let marked_res = calculate(&trop_marked).unwrap();
        assert_eq!(marked_res.score, 2.0);
        assert_eq!(marked_res.risk_tier, RiskTier::High);
        assert!(
            marked_res
                .flags
                .iter()
                .any(|f| f == "elevated_troponin_overrides_low_heart_score")
        );
        assert!(
            marked_res
                .flags
                .iter()
                .any(|f| f == "markedly_elevated_troponin")
        );

        let mut trop_mild = base_heart();
        trop_mild.troponin = TroponinLevel::MildlyElevated;
        let mild_res = calculate(&trop_mild).unwrap();
        assert_eq!(mild_res.score, 1.0);
        assert_eq!(mild_res.risk_tier, RiskTier::Moderate);
        assert!(
            mild_res
                .flags
                .iter()
                .any(|f| f == "elevated_troponin_overrides_low_heart_score")
        );

        let mut st_dep = base_heart();
        st_dep.ecg = EcgFinding::SignificantStDeviation;
        let res_st = calculate(&st_dep).unwrap();
        assert_eq!(res_st.score, 2.0);
        assert_eq!(res_st.risk_tier, RiskTier::Moderate);
        assert!(
            res_st
                .flags
                .iter()
                .any(|f| f == "ischemic_st_deviation_overrides_low_heart_score")
        );

        // Classic variant preserves numeric Low tier on 0-3 while still emitting warning flags.
        let mut classic_trop = trop_marked;
        classic_trop.variant = HeartVariant::Classic;
        let classic_res = calculate(&classic_trop).unwrap();
        assert_eq!(classic_res.variant.as_deref(), Some("classic"));
        assert_eq!(classic_res.score, 2.0);
        assert_eq!(classic_res.risk_tier, RiskTier::Low);
        assert!(
            classic_res
                .flags
                .iter()
                .any(|f| f == "elevated_troponin_with_low_classic_heart_score")
        );
        assert!(
            classic_res
                .flags
                .iter()
                .any(|f| f == "markedly_elevated_troponin")
        );
    }

    #[test]
    fn age_44_45_64_65_and_tier_3_4_6_7_boundaries() {
        let mut a44 = base_heart();
        a44.age = 44;
        assert_eq!(calculate(&a44).unwrap().score, 0.0);
        a44.age = 45;
        assert_eq!(calculate(&a44).unwrap().score, 1.0);
        a44.age = 64;
        assert_eq!(calculate(&a44).unwrap().score, 1.0);
        a44.age = 65;
        assert_eq!(calculate(&a44).unwrap().score, 2.0);

        let low_edge = HeartInput {
            variant: HeartVariant::HeartPathway,
            history: HistorySuspicion::ModeratelySuspicious,
            ecg: EcgFinding::Normal,
            age: 50,
            risk_factors: 1,
            atherosclerotic_disease: false,
            troponin: TroponinLevel::Normal,
            stemi: false,
        };
        assert_eq!(calculate(&low_edge).unwrap().score, 3.0);
        assert_eq!(calculate(&low_edge).unwrap().risk_tier, RiskTier::Low);

        let mut mod_low = low_edge;
        mod_low.ecg = EcgFinding::NonSpecificRepolarization;
        assert_eq!(calculate(&mod_low).unwrap().score, 4.0);
        assert_eq!(calculate(&mod_low).unwrap().risk_tier, RiskTier::Moderate);

        let mod_high = HeartInput {
            variant: HeartVariant::HeartPathway,
            history: HistorySuspicion::ModeratelySuspicious,
            ecg: EcgFinding::NonSpecificRepolarization,
            age: 65,
            risk_factors: 2,
            atherosclerotic_disease: false,
            troponin: TroponinLevel::MildlyElevated,
            stemi: false,
        };
        assert_eq!(calculate(&mod_high).unwrap().score, 6.0);
        assert_eq!(calculate(&mod_high).unwrap().risk_tier, RiskTier::Moderate);

        let mut high_edge = mod_high;
        high_edge.troponin = TroponinLevel::MarkedlyElevated;
        assert_eq!(calculate(&high_edge).unwrap().score, 7.0);
        assert_eq!(calculate(&high_edge).unwrap().risk_tier, RiskTier::High);
    }

    #[test]
    fn atherosclerotic_override_max_ten_and_monotonicity() {
        let mut cad = base_heart();
        cad.atherosclerotic_disease = true;
        let res_cad = calculate(&cad).unwrap();
        assert_eq!(res_cad.score, 2.0);

        let max_in = HeartInput {
            variant: HeartVariant::HeartPathway,
            history: HistorySuspicion::HighlySuspicious,
            ecg: EcgFinding::SignificantStDeviation,
            age: 72,
            risk_factors: 5,
            atherosclerotic_disease: true,
            troponin: TroponinLevel::MarkedlyElevated,
            stemi: false,
        };
        let res_max = calculate(&max_in).unwrap();
        assert_eq!(res_max.score, 10.0);
        let sum: f64 = res_max.breakdown.iter().map(|b| b.contribution).sum();
        assert_eq!(sum, res_max.score);

        let mut prev = 0.0;
        for rf in 0..=6 {
            let mut cur = base_heart();
            cur.risk_factors = rf;
            let s = calculate(&cur).unwrap().score;
            assert!(s >= prev);
            prev = s;
        }
    }

    #[test]
    fn rejects_invalid_risk_factor_count_and_age_together() {
        let bad = HeartInput {
            age: 15,
            risk_factors: 7,
            ..base_heart()
        };
        assert!(matches!(
            calculate(&bad),
            Err(StratifyError::ImplausibleInput { ref violations, .. })
            if violations.len() == 2
        ));
    }

    mod prop_tests {
        use super::*;
        use proptest::prelude::*;

        fn history_strategy() -> impl Strategy<Value = HistorySuspicion> {
            prop_oneof![
                Just(HistorySuspicion::SlightlySuspicious),
                Just(HistorySuspicion::ModeratelySuspicious),
                Just(HistorySuspicion::HighlySuspicious),
            ]
        }

        fn ecg_strategy() -> impl Strategy<Value = EcgFinding> {
            prop_oneof![
                Just(EcgFinding::Normal),
                Just(EcgFinding::NonSpecificRepolarization),
                Just(EcgFinding::SignificantStDeviation),
            ]
        }

        fn trop_strategy() -> impl Strategy<Value = TroponinLevel> {
            prop_oneof![
                Just(TroponinLevel::Normal),
                Just(TroponinLevel::MildlyElevated),
                Just(TroponinLevel::MarkedlyElevated),
            ]
        }

        fn variant_strategy() -> impl Strategy<Value = HeartVariant> {
            prop_oneof![
                Just(HeartVariant::HeartPathway),
                Just(HeartVariant::Classic),
            ]
        }

        proptest! {
            #[test]
            fn heart_bounds_breakdown_sum_and_pathway_safety_invariant(
                variant in variant_strategy(),
                history in history_strategy(),
                ecg in ecg_strategy(),
                age in 18_u8..=120_u8,
                risk_factors in 0_u8..=6_u8,
                atherosclerotic_disease in any::<bool>(),
                troponin in trop_strategy(),
            ) {
                let input = HeartInput {
                    variant,
                    history,
                    ecg,
                    age,
                    risk_factors,
                    atherosclerotic_disease,
                    troponin,
                    stemi: false,
                };
                let res = calculate(&input).unwrap();
                prop_assert!((0.0..=10.0).contains(&res.score));
                let sum: f64 = res.breakdown.iter().map(|b| b.contribution).sum();
                prop_assert_eq!(sum, res.score);

                if variant == HeartVariant::HeartPathway
                    && (troponin != TroponinLevel::Normal || ecg == EcgFinding::SignificantStDeviation)
                {
                    prop_assert_ne!(res.risk_tier, RiskTier::Low);
                }
            }

            #[test]
            fn heart_monotonic_in_age_risk_factors_cad_and_categorical_severity(
                variant in variant_strategy(),
                h_idx1 in 0_usize..=2,
                h_idx2 in 0_usize..=2,
                e_idx1 in 0_usize..=2,
                e_idx2 in 0_usize..=2,
                t_idx1 in 0_usize..=2,
                t_idx2 in 0_usize..=2,
                a1 in 18_u8..=120_u8,
                a2 in 18_u8..=120_u8,
                rf1 in 0_u8..=6_u8,
                rf2 in 0_u8..=6_u8,
                cad1 in any::<bool>(),
                cad2 in any::<bool>(),
            ) {
                let histories = [
                    HistorySuspicion::SlightlySuspicious,
                    HistorySuspicion::ModeratelySuspicious,
                    HistorySuspicion::HighlySuspicious,
                ];
                let ecgs = [
                    EcgFinding::Normal,
                    EcgFinding::NonSpecificRepolarization,
                    EcgFinding::SignificantStDeviation,
                ];
                let trops = [
                    TroponinLevel::Normal,
                    TroponinLevel::MildlyElevated,
                    TroponinLevel::MarkedlyElevated,
                ];

                let lo = HeartInput {
                    variant,
                    history: histories[h_idx1.min(h_idx2)],
                    ecg: ecgs[e_idx1.min(e_idx2)],
                    age: a1.min(a2),
                    risk_factors: rf1.min(rf2),
                    atherosclerotic_disease: cad1,
                    troponin: trops[t_idx1.min(t_idx2)],
                    stemi: false,
                };
                let hi = HeartInput {
                    variant,
                    history: histories[h_idx1.max(h_idx2)],
                    ecg: ecgs[e_idx1.max(e_idx2)],
                    age: a1.max(a2),
                    risk_factors: rf1.max(rf2),
                    atherosclerotic_disease: cad1 || cad2,
                    troponin: trops[t_idx1.max(t_idx2)],
                    stemi: false,
                };
                prop_assert!(calculate(&hi).unwrap().score >= calculate(&lo).unwrap().score);
            }
        }
    }
}
