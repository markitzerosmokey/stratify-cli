use crate::error::{FieldViolation, MissingFieldSpec, StratifyError};
use crate::types::{
    CLINICAL_DISCLAIMER, Citation, CompactScoreResult, ComponentBreakdown, RiskTier, ScoreRange,
    ScoreResult, Sex,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fmt;

/// Model variant for atrial fibrillation stroke risk scoring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ChadsVascVariant {
    /// Classic CHA2DS2-VASc (0-9; Lip et al. 2010 / Friberg et al. 2012 / 2023 ACC/AHA): includes female sex (+1 Sc) as a risk modifier.
    #[serde(rename = "chadsvasc")]
    ChadsVasc,
    /// Sex-agnostic CHA2DS2-VA (0-8; 2024 ESC Guidelines): omits sex category (Sc) from the score.
    #[serde(rename = "chadsva")]
    ChadsVa,
}

impl ChadsVascVariant {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ChadsVasc => "chadsvasc",
            Self::ChadsVa => "chadsva",
        }
    }
}

impl fmt::Display for ChadsVascVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Pre-formatted untreated annual ischemic stroke / composite TE risk strings for scores 0..=9
/// (Friberg et al., Eur Heart J 2012, n = 182,678, PMID 22246443).
const FRIBERG_RISK_ESTIMATES: [&str; 10] = [
    "0.2% annual ischemic stroke risk (0.3% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "0.6% annual ischemic stroke risk (0.9% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "2.2% annual ischemic stroke risk (2.9% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "3.2% annual ischemic stroke risk (4.6% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "4.8% annual ischemic stroke risk (6.7% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "7.2% annual ischemic stroke risk (10.0% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "9.7% annual ischemic stroke risk (13.6% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "11.2% annual ischemic stroke risk (15.7% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "10.8% annual ischemic stroke risk (15.2% stroke/TIA/systemic embolism; Friberg et al. 2012)",
    "12.2% annual ischemic stroke risk (17.4% stroke/TIA/systemic embolism; Friberg et al. 2012)",
];

const FRIBERG_HCM_ESTIMATES: [&str; 10] = [
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 0.2% ischemic stroke / 0.3% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 0.6% ischemic stroke / 0.9% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 2.2% ischemic stroke / 2.9% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 3.2% ischemic stroke / 4.6% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 4.8% ischemic stroke / 6.7% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 7.2% ischemic stroke / 10.0% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 9.7% ischemic stroke / 13.6% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 11.2% ischemic stroke / 15.7% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 10.8% ischemic stroke / 15.2% composite)",
    "High inherent thromboembolic risk from HCM/cardiac amyloidosis (baseline numeric cohort rate: 12.2% ischemic stroke / 17.4% composite)",
];

const CHADSVASC_CITATIONS: &[Citation] = &[
    Citation {
        authors: Cow::Borrowed("Lip GYH, Nieuwlaat R, Pisters R, Lane DA, Crijns HJGM"),
        title: Cow::Borrowed(
            "Refining clinical risk stratification for predicting stroke and thromboembolism in atrial fibrillation using a novel risk factor-based approach: the Euro Heart Survey on Atrial Fibrillation",
        ),
        journal: Cow::Borrowed("Chest"),
        year: 2010,
        pmid: Some(Cow::Borrowed("19762550")),
    },
    Citation {
        authors: Cow::Borrowed("Friberg L, Rosenqvist M, Lip GYH"),
        title: Cow::Borrowed(
            "Evaluation of risk stratification schemes for ischaemic stroke and bleeding in 182 678 patients with atrial fibrillation: the Swedish Atrial Fibrillation cohort study",
        ),
        journal: Cow::Borrowed("European Heart Journal"),
        year: 2012,
        pmid: Some(Cow::Borrowed("22246443")),
    },
    Citation {
        authors: Cow::Borrowed("Joglar JA, Chung MK, Armbruster AL, et al."),
        title: Cow::Borrowed(
            "2023 ACC/AHA/ACCP/HRS Guideline for the Diagnosis and Management of Atrial Fibrillation",
        ),
        journal: Cow::Borrowed("Circulation"),
        year: 2024,
        pmid: Some(Cow::Borrowed("38033089")),
    },
    Citation {
        authors: Cow::Borrowed("Van Gelder IC, Rienstra M, Bunting KV, et al."),
        title: Cow::Borrowed("2024 ESC Guidelines for the management of atrial fibrillation"),
        journal: Cow::Borrowed("European Heart Journal"),
        year: 2024,
        pmid: Some(Cow::Borrowed("39210723")),
    },
];

/// Input parameters for CHA2DS2-VASc / CHA2DS2-VA stroke risk scoring in adult non-valvular atrial fibrillation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)]
pub struct ChadsVascInput {
    /// Explicit model variant (`"chadsvasc"` for 0-9 Lip 2010 / 2023 ACC/AHA with sex modifier, or `"chadsva"` for 0-8 2024 ESC sex-agnostic score).
    pub variant: ChadsVascVariant,
    /// Patient age in years (valid range: 18..=120). Ages 65-74 add +1 (A); >=75 add +2 (A2, mutually exclusive).
    #[schemars(range(min = 18, max = 120))]
    pub age: u8,
    /// Biological sex ("male" or "female"). Strictly required when `variant == "chadsvasc"` (female sex adds +1 Sc as an age/risk modifier); optional/omitted in `"chadsva"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,
    /// Congestive heart failure (clinical HFrEF/HFmrEF/HFpEF signs/hospitalization) or moderate-to-severe LV systolic dysfunction (LVEF <=40%) (+1).
    pub chf: bool,
    /// Hypertension: resting BP >140/90 mmHg on >=2 occasions OR current antihypertensive pharmacotherapy (even if BP is controlled) (+1).
    pub hypertension: bool,
    /// Diabetes mellitus: Type 1 or Type 2 (fasting glucose >=126 mg/dL, `HbA1c` >=6.5%, or on glucose-lowering therapy/insulin) (+1).
    pub diabetes: bool,
    /// Prior ischemic stroke, transient ischemic attack (TIA), or systemic arterial thromboembolism (+2). (Isolated venous DVT/PE without paradoxical embolism does not count.)
    pub stroke_tia_thromboembolism: bool,
    /// Vascular disease: prior myocardial infarction (MI), peripheral artery disease (PAD / claudication / revascularization / ABI <0.9), or complex aortic plaque (+1).
    pub vascular_disease: bool,
    /// Valvular AF exclusion: moderate-to-severe rheumatic mitral stenosis OR mechanical prosthetic heart valve (refuses score; VKA anticoagulation is mandatory). Bioprosthetic valves and valve regurgitation/aortic stenosis are false.
    pub valvular_af: bool,
    /// Hypertrophic cardiomyopathy (HCM) or cardiac amyloidosis (Class 1 indication for oral anticoagulation irrespective of numeric score; emits override flag).
    pub hcm_or_amyloidosis: bool,
}

/// Validates required variant fields, applicability, and contraindicated valve populations before any calculation runs.
pub fn validate(input: &ChadsVascInput) -> Result<(), StratifyError> {
    if input.variant == ChadsVascVariant::ChadsVasc && input.sex.is_none() {
        return Err(StratifyError::missing_fields(
            "chadsvasc",
            vec![MissingFieldSpec {
                field: "sex".to_string(),
                expected: "string ('male' | 'female'; required for chadsvasc variant)".to_string(),
            }],
        ));
    }

    let mut violations = Vec::new();
    if !(18..=120).contains(&input.age) {
        violations.push(FieldViolation {
            field: "age".to_string(),
            value: input.age.to_string(),
            expected: "integer between 18 and 120 years".to_string(),
            message: "CHA2DS2-VASc / CHA2DS2-VA is validated only for adult patients aged 18 to 120 years"
                .to_string(),
        });
    }
    if input.valvular_af {
        violations.push(FieldViolation {
            field: "valvular_af".to_string(),
            value: "true".to_string(),
            expected: "false (non-valvular AF only)".to_string(),
            message: "CHA2DS2-VASc / CHA2DS2-VA is contraindicated in valvular AF (moderate-to-severe mitral stenosis or mechanical heart valve); Vitamin K antagonist (warfarin) anticoagulation is indicated regardless of score and DOACs are contraindicated per ACC/AHA and ESC guidelines".to_string(),
        });
    }
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("chadsvasc", violations));
    }
    Ok(())
}

struct ChadsVascCore {
    score_name: &'static str,
    formula_version: &'static str,
    max_score: f64,
    total: u8,
    non_sex_score: u8,
    sex_for_breakdown: Option<Sex>,
    cohort_idx: usize,
    lone_female: bool,
    risk_tier: RiskTier,
    risk_estimate: &'static str,
    interpretation: &'static str,
}

fn evaluate_core(input: &ChadsVascInput) -> Result<ChadsVascCore, StratifyError> {
    validate(input)?;

    let non_sex_score: u8 = u8::from(input.chf)
        + u8::from(input.hypertension)
        + age_points(input.age)
        + u8::from(input.diabetes)
        + if input.stroke_tia_thromboembolism {
            2
        } else {
            0
        }
        + u8::from(input.vascular_disease);

    let (score_name, formula_version, max_score, total, sex_for_breakdown) = match input.variant {
        ChadsVascVariant::ChadsVasc => {
            let sex = input.sex.ok_or_else(|| {
                StratifyError::missing_fields(
                    "chadsvasc",
                    vec![MissingFieldSpec {
                        field: "sex".to_string(),
                        expected: "string ('male' | 'female'; required for chadsvasc variant)"
                            .to_string(),
                    }],
                )
            })?;
            let total = non_sex_score + u8::from(sex == Sex::Female);
            (
                "CHA2DS2-VASc",
                "Lip et al. 2010 / Friberg et al. 2012 / 2023 ACC/AHA (chadsvasc)",
                9.0,
                total,
                Some(sex),
            )
        }
        ChadsVascVariant::ChadsVa => (
            "CHA2DS2-VA",
            "2024 ESC Guidelines (CHA2DS2-VA)",
            8.0,
            non_sex_score,
            None,
        ),
    };

    let lone_female = input.variant == ChadsVascVariant::ChadsVasc
        && input.sex == Some(Sex::Female)
        && non_sex_score == 0;
    let cohort_idx = if lone_female { 0 } else { usize::from(total) };

    let (risk_tier, risk_estimate, interpretation) = if input.hcm_or_amyloidosis {
        (
            RiskTier::High,
            FRIBERG_HCM_ESTIMATES[cohort_idx],
            "High stroke risk due to hypertrophic cardiomyopathy or cardiac amyloidosis. Oral anticoagulation (DOAC preferred over warfarin unless contraindicated) is recommended Class 1 irrespective of numeric score.",
        )
    } else {
        let (tier, interp) = classify_risk(input.variant, input.sex, non_sex_score);
        (tier, FRIBERG_RISK_ESTIMATES[cohort_idx], interp)
    };

    Ok(ChadsVascCore {
        score_name,
        formula_version,
        max_score,
        total,
        non_sex_score,
        sex_for_breakdown,
        cohort_idx,
        lone_female,
        risk_tier,
        risk_estimate,
        interpretation,
    })
}

/// Zero-allocation compact CHA2DS2-VASc / CHA2DS2-VA calculation (skips breakdown, notes, and citations).
pub fn calculate_compact(input: &ChadsVascInput) -> Result<CompactScoreResult, StratifyError> {
    let core = evaluate_core(input)?;
    let mut flags = Vec::new();
    if core.lone_female {
        flags.push(Cow::Borrowed("female_sex_modifier_alone_low_risk"));
    }
    if input.hcm_or_amyloidosis {
        flags.push(Cow::Borrowed("hcm_or_amyloidosis_anticoagulation_override"));
    }
    Ok(CompactScoreResult {
        score_id: Cow::Borrowed("chadsvasc"),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: f64::from(core.total),
        score_range: ScoreRange {
            min: 0.0,
            max: core.max_score,
        },
        risk_tier: core.risk_tier,
        risk_estimate: Cow::Borrowed(core.risk_estimate),
        interpretation: Cow::Borrowed(core.interpretation),
        flags,
        formula_version: Cow::Borrowed(core.formula_version),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
    })
}

/// Calculates the CHA2DS2-VASc (0-9) or 2024 ESC CHA2DS2-VA (0-8) score for non-valvular atrial fibrillation stroke risk stratification.
pub fn calculate(input: &ChadsVascInput) -> Result<ScoreResult, StratifyError> {
    let core = evaluate_core(input)?;
    let _ = core.cohort_idx;

    let mut flags = Vec::new();
    let mut notes = Vec::new();
    match input.variant {
        ChadsVascVariant::ChadsVasc => {
            notes.push(Cow::Borrowed(
                EQUIVALENT_CHADSVA_NOTES[usize::from(core.non_sex_score)],
            ));
        }
        ChadsVascVariant::ChadsVa => {
            if let Some(sex) = input.sex {
                notes.push(Cow::Borrowed(match sex {
                    Sex::Male => {
                        "Sex (male) was provided but excluded because variant 'chadsva' (2024 ESC CHA2DS2-VA) omits sex category."
                    }
                    Sex::Female => {
                        "Sex (female) was provided but excluded because variant 'chadsva' (2024 ESC CHA2DS2-VA) omits sex category."
                    }
                }));
            }
        }
    }

    if core.lone_female {
        flags.push(Cow::Borrowed("female_sex_modifier_alone_low_risk"));
        notes.push(Cow::Borrowed(
            "Female sex alone (age <65, 0 non-sex risk factors) yields score 1, but sex is an age-dependent risk modifier rather than a standalone risk factor (~0.2% annual ischemic stroke risk per Friberg et al. 2012).",
        ));
    }

    if core.total == 8 {
        notes.push(Cow::Borrowed(
            "Cohort note: the slight numerical dip at score 8 (10.8% vs 11.2% at score 7 in Friberg et al. 2012) reflects small sample size in the highest score strata, not lower biological stroke risk.",
        ));
    }

    if input.hcm_or_amyloidosis {
        flags.push(Cow::Borrowed("hcm_or_amyloidosis_anticoagulation_override"));
        notes.push(Cow::Borrowed(
            "Hypertrophic cardiomyopathy (HCM) or cardiac amyloidosis carries high inherent thromboembolic risk (>2%/year); per 2023 ACC/AHA (Class 1) and 2024 ESC guidelines, oral anticoagulation is recommended irrespective of numeric CHA2DS2-VASc / CHA2DS2-VA score.",
        ));
    }

    Ok(ScoreResult {
        score_id: Cow::Borrowed("chadsvasc"),
        score_name: Cow::Borrowed(core.score_name),
        formula_version: Cow::Borrowed(core.formula_version),
        variant: Some(Cow::Borrowed(input.variant.as_str())),
        score: f64::from(core.total),
        raw_score: None,
        score_range: ScoreRange {
            min: 0.0,
            max: core.max_score,
        },
        risk_tier: core.risk_tier,
        risk_estimate: Cow::Borrowed(core.risk_estimate),
        interpretation: Cow::Borrowed(core.interpretation),
        breakdown: build_breakdown(input, core.sex_for_breakdown),
        flags,
        notes,
        citations: Cow::Borrowed(CHADSVASC_CITATIONS),
        disclaimer: Cow::Borrowed(CLINICAL_DISCLAIMER),
    })
}

const EQUIVALENT_CHADSVA_NOTES: [&str; 9] = [
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 0 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 1 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 2 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 3 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 4 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 5 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 6 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 7 / 8.",
    "Equivalent non-sex score (2024 ESC CHA2DS2-VA) = 8 / 8.",
];

const fn age_points(age: u8) -> u8 {
    match age {
        75.. => 2,
        65..=74 => 1,
        _ => 0,
    }
}

/// Maps non-sex risk factor count (`0`, `1`, `>=2`) to anticoagulation recommendations and `RiskTier`.
///
/// Provenance:
/// - **Threshold cutoffs (`0` no OAC, `1` Class `IIa`, `>=2` Class I) & annual risk bands (`<1%`, `~1%-2%`, `>=2%`):**
///   2023 ACC/AHA/ACCP/HRS AF Guideline (Joglar et al., *Circulation* 2024, PMID `38033089`) and
///   2024 ESC AF Guideline (Van Gelder et al., *Eur Heart J* 2024, PMID `39210723`).
/// - **Cohort stroke/TE percentages:** Friberg et al., *Eur Heart J* 2012 (PMID `22246443`).
/// - **Mapping Class None / Class `IIa` / Class I onto `RiskTier::Low / Moderate / High`:** House convention.
const fn classify_risk(
    variant: ChadsVascVariant,
    sex: Option<Sex>,
    non_sex_score: u8,
) -> (RiskTier, &'static str) {
    match variant {
        ChadsVascVariant::ChadsVasc => match (sex, non_sex_score) {
            (Some(Sex::Female), 0) => (
                RiskTier::Low,
                "Low stroke risk (female, score 1 from sex modifier alone; <1%/year). Oral anticoagulation is not recommended.",
            ),
            (_, 0) => (
                RiskTier::Low,
                "Low stroke risk (male, score 0; <1%/year). Oral anticoagulation is not recommended.",
            ),
            (_, 1) => (
                RiskTier::Moderate,
                "Intermediate stroke risk (1 non-sex risk factor; ~1%-2%/year). Oral anticoagulation is reasonable (ACC/AHA Class IIa) after shared decision-making and bleeding risk assessment.",
            ),
            _ => (
                RiskTier::High,
                "Elevated stroke risk (>=2 non-sex risk factors; >=2%/year). Oral anticoagulation (DOAC preferred over warfarin) is recommended (ACC/AHA Class I) unless contraindicated.",
            ),
        },
        ChadsVascVariant::ChadsVa => match non_sex_score {
            0 => (
                RiskTier::Low,
                "Low stroke risk (CHA2DS2-VA score 0; <1%/year). Oral anticoagulation is not recommended.",
            ),
            1 => (
                RiskTier::Moderate,
                "Intermediate stroke risk (CHA2DS2-VA score 1; ~1%-2%/year). Oral anticoagulation should be considered (2024 ESC Class IIa) after shared decision-making and bleeding risk assessment.",
            ),
            _ => (
                RiskTier::High,
                "Elevated stroke risk (CHA2DS2-VA score >=2; >=2%/year). Oral anticoagulation (DOAC preferred over warfarin) is recommended (2024 ESC Class I) unless contraindicated.",
            ),
        },
    }
}

const fn bool_str(b: bool) -> &'static str {
    if b { "true" } else { "false" }
}

fn build_breakdown(input: &ChadsVascInput, sex: Option<Sex>) -> Vec<ComponentBreakdown> {
    let age_pts = age_points(input.age);
    let age_note = match input.age {
        75.. => Some(Cow::Borrowed(
            "Age >=75 contributes +2 (A2; mutually exclusive with 65-74)",
        )),
        65..=74 => Some(Cow::Borrowed("Age 65-74 contributes +1 (A)")),
        _ => None,
    };
    let stroke_pts = if input.stroke_tia_thromboembolism {
        2
    } else {
        0
    };

    let mut rows = Vec::with_capacity(if sex.is_some() { 7 } else { 6 });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Congestive heart failure / LV dysfunction (C)"),
        input: Cow::Borrowed(bool_str(input.chf)),
        effective_value: None,
        contribution: f64::from(u8::from(input.chf)),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Hypertension (H)"),
        input: Cow::Borrowed(bool_str(input.hypertension)),
        effective_value: None,
        contribution: f64::from(u8::from(input.hypertension)),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Age (A2 / A)"),
        input: Cow::Owned(format!("{} years", input.age)),
        effective_value: None,
        contribution: f64::from(age_pts),
        note: age_note,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Diabetes mellitus (D)"),
        input: Cow::Borrowed(bool_str(input.diabetes)),
        effective_value: None,
        contribution: f64::from(u8::from(input.diabetes)),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Stroke / TIA / arterial thromboembolism (S2)"),
        input: Cow::Borrowed(bool_str(input.stroke_tia_thromboembolism)),
        effective_value: None,
        contribution: f64::from(stroke_pts),
        note: None,
    });
    rows.push(ComponentBreakdown {
        name: Cow::Borrowed("Vascular disease: prior MI / PAD / aortic plaque (V)"),
        input: Cow::Borrowed(bool_str(input.vascular_disease)),
        effective_value: None,
        contribution: f64::from(u8::from(input.vascular_disease)),
        note: None,
    });

    if let Some(sex_val) = sex {
        let sex_pts = u8::from(sex_val == Sex::Female);
        rows.push(ComponentBreakdown {
            name: Cow::Borrowed("Sex category (Sc)"),
            input: Cow::Borrowed(sex_val.as_str()),
            effective_value: None,
            contribution: f64::from(sex_pts),
            note: (sex_val == Sex::Female).then_some(Cow::Borrowed(
                "Female sex adds +1 as a risk modifier when >=1 non-sex factor is present",
            )),
        });
    }

    rows
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn base_male(age: u8) -> ChadsVascInput {
        ChadsVascInput {
            variant: ChadsVascVariant::ChadsVasc,
            age,
            sex: Some(Sex::Male),
            chf: false,
            hypertension: false,
            diabetes: false,
            stroke_tia_thromboembolism: false,
            vascular_disease: false,
            valvular_af: false,
            hcm_or_amyloidosis: false,
        }
    }

    #[test]
    fn score_zero_male_and_score_one_lone_female_both_have_true_low_risk() {
        let m = calculate(&base_male(45)).unwrap();
        assert_eq!(m.variant.as_deref(), Some("chadsvasc"));
        assert_eq!(m.score, 0.0);
        assert_eq!(m.risk_tier, RiskTier::Low);
        assert!(m.risk_estimate.starts_with("0.2%"));
        assert_eq!(m.flags, [] as [&str; 0]);

        let mut f = base_male(50);
        f.sex = Some(Sex::Female);
        let res_f = calculate(&f).unwrap();
        assert_eq!(res_f.score, 1.0);
        assert_eq!(res_f.risk_tier, RiskTier::Low);
        assert!(res_f.risk_estimate.starts_with("0.2%"));
        assert!(
            res_f
                .flags
                .iter()
                .any(|f| f == "female_sex_modifier_alone_low_risk")
        );
    }

    #[test]
    fn chadsva_variant_omits_sex_and_caps_at_eight() {
        let mut va_no_sex = base_male(60);
        va_no_sex.variant = ChadsVascVariant::ChadsVa;
        va_no_sex.sex = None;
        va_no_sex.hypertension = true;
        let res = calculate(&va_no_sex).unwrap();
        assert_eq!(res.score_name, "CHA2DS2-VA");
        assert_eq!(res.variant.as_deref(), Some("chadsva"));
        assert_eq!(res.score, 1.0);
        assert_eq!(res.score_range, ScoreRange { min: 0.0, max: 8.0 });
        assert_eq!(res.risk_tier, RiskTier::Moderate);
        assert_eq!(res.breakdown.len(), 6);
        let sum: f64 = res.breakdown.iter().map(|b| b.contribution).sum();
        assert_eq!(sum, res.score);

        // If sex IS passed with chadsva, it is excluded with an audit note.
        let va_max = ChadsVascInput {
            variant: ChadsVascVariant::ChadsVa,
            age: 80,
            sex: Some(Sex::Female),
            chf: true,
            hypertension: true,
            diabetes: true,
            stroke_tia_thromboembolism: true,
            vascular_disease: true,
            valvular_af: false,
            hcm_or_amyloidosis: false,
        };
        let res_max = calculate(&va_max).unwrap();
        assert_eq!(res_max.score, 8.0);
        assert!(res_max.notes.iter().any(|n| n.contains("omits sex")));
    }

    #[test]
    fn chadsvasc_variant_requires_sex_hard_stop() {
        let mut missing_sex = base_male(60);
        missing_sex.sex = None;
        let err = calculate(&missing_sex).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::MissingFields { ref missing, .. }
            if missing.len() == 1 && missing[0].field == "sex"
        ));
    }

    #[test]
    fn refuses_valvular_af_mitral_stenosis_or_mechanical_valve() {
        let mut valvular = base_male(40);
        valvular.valvular_af = true;
        let err = calculate(&valvular).unwrap_err();
        assert!(matches!(
            err,
            StratifyError::ImplausibleInput { ref violations, .. }
            if violations.len() == 1
                && violations[0].field == "valvular_af"
                && violations[0].message.contains("warfarin")
        ));
    }

    #[test]
    fn hcm_or_amyloidosis_preserves_numeric_score_but_flags_and_escalates_tier() {
        let mut hcm = base_male(38);
        hcm.hcm_or_amyloidosis = true;
        let res = calculate(&hcm).unwrap();
        assert_eq!(res.score, 0.0);
        assert_eq!(res.risk_tier, RiskTier::High);
        assert!(
            res.flags
                .iter()
                .any(|f| f == "hcm_or_amyloidosis_anticoagulation_override")
        );
    }

    #[test]
    fn sex_specific_moderate_and_high_thresholds_and_chadsva_note() {
        let mut male_one = base_male(60);
        male_one.hypertension = true;
        let male_res = calculate(&male_one).unwrap();
        assert_eq!(male_res.score, 1.0);
        assert_eq!(male_res.risk_tier, RiskTier::Moderate);
        assert!(male_res.notes.iter().any(|n| n.contains("CHA2DS2-VA) = 1")));

        let mut female_two = male_one.clone();
        female_two.sex = Some(Sex::Female);
        let female_res = calculate(&female_two).unwrap();
        assert_eq!(female_res.score, 2.0);
        assert_eq!(female_res.risk_tier, RiskTier::Moderate);
        assert!(
            female_res
                .notes
                .iter()
                .any(|n| n.contains("CHA2DS2-VA) = 1"))
        );

        let mut male_two = male_one;
        male_two.diabetes = true;
        assert_eq!(calculate(&male_two).unwrap().risk_tier, RiskTier::High);

        let mut female_three = male_two;
        female_three.sex = Some(Sex::Female);
        assert_eq!(calculate(&female_three).unwrap().risk_tier, RiskTier::High);
    }

    #[test]
    fn age_boundaries_mutual_exclusivity_max_nine_and_monotonicity() {
        assert_eq!(calculate(&base_male(64)).unwrap().score, 0.0);
        assert_eq!(calculate(&base_male(65)).unwrap().score, 1.0);
        assert_eq!(calculate(&base_male(74)).unwrap().score, 1.0);
        assert_eq!(calculate(&base_male(75)).unwrap().score, 2.0);
        assert_eq!(calculate(&base_male(95)).unwrap().score, 2.0);

        let max_input = ChadsVascInput {
            variant: ChadsVascVariant::ChadsVasc,
            age: 80,
            sex: Some(Sex::Female),
            chf: true,
            hypertension: true,
            diabetes: true,
            stroke_tia_thromboembolism: true,
            vascular_disease: true,
            valvular_af: false,
            hcm_or_amyloidosis: false,
        };
        let res_max = calculate(&max_input).unwrap();
        assert_eq!(res_max.score, 9.0);
        let sum: f64 = res_max.breakdown.iter().map(|b| b.contribution).sum();
        assert_eq!(sum, res_max.score);

        let mut score_8 = max_input;
        score_8.sex = Some(Sex::Male);
        let res_8 = calculate(&score_8).unwrap();
        assert_eq!(res_8.score, 8.0);
        assert!(res_8.notes.iter().any(|n| n.contains("sample")));

        let mut cur = base_male(40);
        let mut prev = calculate(&cur).unwrap().score;
        for age in [50, 65, 74, 75, 88] {
            cur.age = age;
            let s = calculate(&cur).unwrap().score;
            assert!(s >= prev);
            prev = s;
        }
        cur.chf = true;
        assert!(calculate(&cur).unwrap().score > prev);
    }

    #[test]
    fn rejects_invalid_ages_below_18_and_above_120() {
        assert!(matches!(
            calculate(&base_male(17)),
            Err(StratifyError::ImplausibleInput { ref violations, .. })
            if violations.len() == 1 && violations[0].field == "age"
        ));
        assert!(matches!(
            calculate(&base_male(121)),
            Err(StratifyError::ImplausibleInput { ref violations, .. })
            if violations.len() == 1 && violations[0].field == "age"
        ));
    }

    mod prop_tests {
        use super::*;
        use proptest::prelude::*;

        fn sex_strategy() -> impl Strategy<Value = Sex> {
            prop_oneof![Just(Sex::Male), Just(Sex::Female)]
        }

        proptest! {
            #[test]
            fn chadsvasc_and_chadsva_bounds_breakdown_sum_and_cross_variant_invariant(
                age in 18_u8..=120_u8,
                sex in sex_strategy(),
                chf in any::<bool>(),
                hypertension in any::<bool>(),
                diabetes in any::<bool>(),
                stroke in any::<bool>(),
                vascular in any::<bool>(),
                hcm in any::<bool>(),
            ) {
                let vasc_in = ChadsVascInput {
                    variant: ChadsVascVariant::ChadsVasc,
                    age,
                    sex: Some(sex),
                    chf,
                    hypertension,
                    diabetes,
                    stroke_tia_thromboembolism: stroke,
                    vascular_disease: vascular,
                    valvular_af: false,
                    hcm_or_amyloidosis: hcm,
                };
                let va_in = ChadsVascInput {
                    variant: ChadsVascVariant::ChadsVa,
                    sex: None,
                    ..vasc_in.clone()
                };

                let r_vasc = calculate(&vasc_in).unwrap();
                let r_va = calculate(&va_in).unwrap();

                prop_assert!((0.0..=9.0).contains(&r_vasc.score));
                prop_assert!((0.0..=8.0).contains(&r_va.score));

                let sum_vasc: f64 = r_vasc.breakdown.iter().map(|b| b.contribution).sum();
                let sum_va: f64 = r_va.breakdown.iter().map(|b| b.contribution).sum();
                prop_assert_eq!(sum_vasc, r_vasc.score);
                prop_assert_eq!(sum_va, r_va.score);

                // Female adds +1 on chadsvasc vs chadsva; male equals chadsva.
                let expected_diff = if sex == Sex::Female { 1.0 } else { 0.0 };
                prop_assert_eq!(r_vasc.score - r_va.score, expected_diff);
                if hcm {
                    prop_assert_eq!(r_vasc.risk_tier, RiskTier::High);
                    prop_assert_eq!(r_va.risk_tier, RiskTier::High);
                }
            }

            #[test]
            fn chadsvasc_monotonic_in_age_and_comorbidities(
                a1 in 18_u8..=120_u8,
                a2 in 18_u8..=120_u8,
                sex in sex_strategy(),
                chf1 in any::<bool>(),
                chf2 in any::<bool>(),
                htn1 in any::<bool>(),
                htn2 in any::<bool>(),
                dm1 in any::<bool>(),
                dm2 in any::<bool>(),
                str1 in any::<bool>(),
                str2 in any::<bool>(),
                vas1 in any::<bool>(),
                vas2 in any::<bool>(),
            ) {
                let (a_lo, a_hi) = if a1 <= a2 { (a1, a2) } else { (a2, a1) };
                let lo = ChadsVascInput {
                    variant: ChadsVascVariant::ChadsVasc,
                    age: a_lo,
                    sex: Some(sex),
                    chf: chf1,
                    hypertension: htn1,
                    diabetes: dm1,
                    stroke_tia_thromboembolism: str1,
                    vascular_disease: vas1,
                    valvular_af: false,
                    hcm_or_amyloidosis: false,
                };
                let hi = ChadsVascInput {
                    age: a_hi,
                    chf: chf1 || chf2,
                    hypertension: htn1 || htn2,
                    diabetes: dm1 || dm2,
                    stroke_tia_thromboembolism: str1 || str2,
                    vascular_disease: vas1 || vas2,
                    ..lo.clone()
                };
                prop_assert!(calculate(&hi).unwrap().score >= calculate(&lo).unwrap().score);
            }
        }
    }
}
