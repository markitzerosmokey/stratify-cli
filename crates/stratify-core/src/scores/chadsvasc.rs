use crate::error::{FieldViolation, StratifyError};
use crate::types::{
    CLINICAL_DISCLAIMER, Citation, ComponentBreakdown, RiskTier, ScoreRange, ScoreResult, Sex,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Adjusted annual stroke / thromboembolism risk (%) for scores 0..=9
/// (Lip et al., Chest 2010; Euro Heart Survey cohort).
const ANNUAL_STROKE_RISK_PCT: [f64; 10] = [0.0, 1.3, 2.2, 3.2, 4.0, 6.7, 9.8, 9.6, 12.5, 15.2];

/// Input parameters for the CHA2DS2-VASc stroke risk score in adult non-valvular atrial fibrillation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[allow(clippy::struct_excessive_bools)]
pub struct ChadsVascInput {
    /// Patient age in years (valid range: 18..=120). Ages 65-74 add +1; >=75 add +2.
    #[schemars(range(min = 18, max = 120))]
    pub age: u8,
    /// Biological sex ("male" or "female"). Female sex adds +1 (risk modifier).
    pub sex: Sex,
    /// Congestive heart failure or left ventricular systolic dysfunction (+1).
    pub chf: bool,
    /// Hypertension (resting BP >140/90 mmHg or on antihypertensive therapy) (+1).
    pub hypertension: bool,
    /// Diabetes mellitus (+1).
    pub diabetes: bool,
    /// Prior stroke, TIA, or systemic thromboembolism (+2).
    pub stroke_tia_thromboembolism: bool,
    /// Vascular disease (prior MI, peripheral artery disease, or aortic plaque) (+1).
    pub vascular_disease: bool,
}

/// Validates all range and clinical plausibility constraints before any calculation runs.
pub fn validate(input: &ChadsVascInput) -> Result<(), StratifyError> {
    let mut violations = Vec::new();
    if !(18..=120).contains(&input.age) {
        violations.push(FieldViolation {
            field: "age".to_string(),
            value: input.age.to_string(),
            expected: "integer between 18 and 120 years".to_string(),
            message: "CHA2DS2-VASc is validated for adult patients aged 18 to 120 years"
                .to_string(),
        });
    }
    if !violations.is_empty() {
        return Err(StratifyError::implausible_input("chadsvasc", violations));
    }
    Ok(())
}

/// Calculates the CHA2DS2-VASc score for atrial fibrillation stroke risk stratification.
pub fn calculate(input: &ChadsVascInput) -> Result<ScoreResult, StratifyError> {
    validate(input)?;

    let breakdown = build_breakdown(input);
    let total: u8 = u8::from(input.chf)
        + u8::from(input.hypertension)
        + age_points(input.age)
        + u8::from(input.diabetes)
        + if input.stroke_tia_thromboembolism {
            2
        } else {
            0
        }
        + u8::from(input.vascular_disease)
        + u8::from(input.sex == Sex::Female);

    let risk_pct = ANNUAL_STROKE_RISK_PCT[usize::from(total)];
    let (risk_tier, interpretation) = classify_risk(input.sex, total);

    let mut notes = Vec::new();
    if input.sex == Sex::Female && total == 1 {
        notes.push(
            "Female sex alone yields a score of 1 but corresponds to low risk without additional non-sex risk factors."
                .to_string(),
        );
    }

    Ok(ScoreResult {
        score_id: "chadsvasc".to_string(),
        score_name: "CHA2DS2-VASc".to_string(),
        formula_version: "Lip et al. 2010 (ACC/AHA & ESC sex-specific thresholds)".to_string(),
        score: f64::from(total),
        raw_score: None,
        score_range: ScoreRange { min: 0.0, max: 9.0 },
        risk_tier,
        risk_estimate: format!("{risk_pct:.1}% adjusted annual stroke/thromboembolism risk"),
        interpretation,
        breakdown,
        notes,
        citations: vec![Citation {
            authors: "Lip GYH, Nieuwlaat R, Pisters R, Lane DA, Crijns HJGM".to_string(),
            title: "Refining clinical risk stratification for predicting stroke and thromboembolism in atrial fibrillation using a novel risk factor-based approach: the Euro Heart Survey on Atrial Fibrillation".to_string(),
            journal: "Chest".to_string(),
            year: 2010,
            pmid: Some("19762550".to_string()),
        }],
        disclaimer: CLINICAL_DISCLAIMER.to_string(),
    })
}

const fn age_points(age: u8) -> u8 {
    match age {
        75.. => 2,
        65..=74 => 1,
        _ => 0,
    }
}

fn classify_risk(sex: Sex, total: u8) -> (RiskTier, String) {
    match (sex, total) {
        (Sex::Male, 0) => (
            RiskTier::Low,
            "Low stroke risk (male, score 0). Antithrombotic therapy is generally not recommended."
                .to_string(),
        ),
        (Sex::Female, 1) => (
            RiskTier::Low,
            "Low stroke risk (female, score 1 from sex alone). Female sex is a risk modifier, not an independent indication for oral anticoagulation."
                .to_string(),
        ),
        (Sex::Male, 1) | (Sex::Female, 2) => (
            RiskTier::Moderate,
            "Intermediate stroke risk (1 non-sex risk factor). Consider oral anticoagulation after weighing bleeding risk (e.g., HAS-BLED) and patient preferences."
                .to_string(),
        ),
        _ => (
            RiskTier::High,
            "Elevated stroke risk (>=2 non-sex risk factors). Oral anticoagulation is generally recommended unless contraindicated."
                .to_string(),
        ),
    }
}

fn build_breakdown(input: &ChadsVascInput) -> Vec<ComponentBreakdown> {
    let age_pts = age_points(input.age);
    let age_note = match input.age {
        75.. => Some("Age >=75 contributes +2 (A2)".to_string()),
        65..=74 => Some("Age 65-74 contributes +1 (A)".to_string()),
        _ => None,
    };
    let stroke_pts = if input.stroke_tia_thromboembolism {
        2
    } else {
        0
    };
    let sex_pts = u8::from(input.sex == Sex::Female);

    vec![
        ComponentBreakdown {
            name: "Congestive heart failure (C)".to_string(),
            input: input.chf.to_string(),
            effective_value: None,
            contribution: f64::from(u8::from(input.chf)),
            note: None,
        },
        ComponentBreakdown {
            name: "Hypertension (H)".to_string(),
            input: input.hypertension.to_string(),
            effective_value: None,
            contribution: f64::from(u8::from(input.hypertension)),
            note: None,
        },
        ComponentBreakdown {
            name: "Age (A2 / A)".to_string(),
            input: format!("{} years", input.age),
            effective_value: None,
            contribution: f64::from(age_pts),
            note: age_note,
        },
        ComponentBreakdown {
            name: "Diabetes mellitus (D)".to_string(),
            input: input.diabetes.to_string(),
            effective_value: None,
            contribution: f64::from(u8::from(input.diabetes)),
            note: None,
        },
        ComponentBreakdown {
            name: "Stroke / TIA / thromboembolism (S2)".to_string(),
            input: input.stroke_tia_thromboembolism.to_string(),
            effective_value: None,
            contribution: f64::from(stroke_pts),
            note: None,
        },
        ComponentBreakdown {
            name: "Vascular disease (V)".to_string(),
            input: input.vascular_disease.to_string(),
            effective_value: None,
            contribution: f64::from(u8::from(input.vascular_disease)),
            note: None,
        },
        ComponentBreakdown {
            name: "Sex category (Sc)".to_string(),
            input: input.sex.to_string(),
            effective_value: None,
            contribution: f64::from(sex_pts),
            note: (input.sex == Sex::Female).then(|| {
                "Female sex adds +1 as a risk modifier when >=1 non-sex factor is present"
                    .to_string()
            }),
        },
    ]
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn base_male(age: u8) -> ChadsVascInput {
        ChadsVascInput {
            age,
            sex: Sex::Male,
            chf: false,
            hypertension: false,
            diabetes: false,
            stroke_tia_thromboembolism: false,
            vascular_disease: false,
        }
    }

    #[test]
    fn score_zero_male_is_low_risk() {
        let res = calculate(&base_male(45)).unwrap();
        assert_eq!(res.score, 0.0);
        assert_eq!(res.risk_tier, RiskTier::Low);
        assert!(res.risk_estimate.starts_with("0.0%"));
    }

    #[test]
    fn female_sex_alone_is_score_one_but_low_risk() {
        let mut input = base_male(50);
        input.sex = Sex::Female;
        let res = calculate(&input).unwrap();
        assert_eq!(res.score, 1.0);
        assert_eq!(res.risk_tier, RiskTier::Low);
        assert!(!res.notes.is_empty());
    }

    #[test]
    fn sex_specific_moderate_and_high_thresholds() {
        let mut male_one = base_male(60);
        male_one.hypertension = true;
        assert_eq!(calculate(&male_one).unwrap().risk_tier, RiskTier::Moderate);

        let mut female_two = male_one.clone();
        female_two.sex = Sex::Female;
        let female_two_result = calculate(&female_two).unwrap();
        assert_eq!(female_two_result.score, 2.0);
        assert_eq!(female_two_result.risk_tier, RiskTier::Moderate);

        let mut male_two = male_one;
        male_two.diabetes = true;
        let male_two_result = calculate(&male_two).unwrap();
        assert_eq!(male_two_result.score, 2.0);
        assert_eq!(male_two_result.risk_tier, RiskTier::High);

        let mut female_three = male_two;
        female_three.sex = Sex::Female;
        let female_three_result = calculate(&female_three).unwrap();
        assert_eq!(female_three_result.score, 3.0);
        assert_eq!(female_three_result.risk_tier, RiskTier::High);
    }

    #[test]
    fn age_boundaries_64_65_74_75() {
        assert_eq!(calculate(&base_male(64)).unwrap().score, 0.0);
        assert_eq!(calculate(&base_male(65)).unwrap().score, 1.0);
        assert_eq!(calculate(&base_male(74)).unwrap().score, 1.0);
        assert_eq!(calculate(&base_male(75)).unwrap().score, 2.0);
    }

    #[test]
    fn maximum_score_is_nine_and_breakdown_sums_to_score() {
        let input = ChadsVascInput {
            age: 80,
            sex: Sex::Female,
            chf: true,
            hypertension: true,
            diabetes: true,
            stroke_tia_thromboembolism: true,
            vascular_disease: true,
        };
        let res = calculate(&input).unwrap();
        assert_eq!(res.score, 9.0);
        assert_eq!(res.risk_tier, RiskTier::High);
        assert!(res.risk_estimate.starts_with("15.2%"));
        let sum: f64 = res.breakdown.iter().map(|b| b.contribution).sum();
        assert_eq!(sum, res.score);
    }

    #[test]
    fn rejects_invalid_ages() {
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
}
