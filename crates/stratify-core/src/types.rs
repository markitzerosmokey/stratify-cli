use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fmt;

/// Standard clinical decision support disclaimer included in every structured result.
pub const CLINICAL_DISCLAIMER: &str =
    "Clinical decision support only; verify all inputs and apply clinical judgment.";

/// Biological sex as defined in clinical scoring formulas (e.g., CHA2DS2-VASc, MELD 3.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Sex {
    Male,
    Female,
}

impl Sex {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
        }
    }
}

impl fmt::Display for Sex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Standardized risk stratification tier across all calculators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RiskTier {
    Low,
    Moderate,
    High,
    VeryHigh,
}

impl fmt::Display for RiskTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Low => f.write_str("low"),
            Self::Moderate => f.write_str("moderate"),
            Self::High => f.write_str("high"),
            Self::VeryHigh => f.write_str("very_high"),
        }
    }
}

/// Inclusive min/max bounds of a clinical score.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScoreRange {
    pub min: f64,
    pub max: f64,
}

/// Itemized contribution of a single clinical input or formula term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ComponentBreakdown {
    /// Human-readable component name (e.g., "Age >= 75" or "Serum creatinine").
    pub name: Cow<'static, str>,
    /// Input value as provided (with units when applicable).
    pub input: Cow<'static, str>,
    /// Effective value after clinical clamping or override, if modified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_value: Option<Cow<'static, str>>,
    /// Numeric points or formula term contribution.
    pub contribution: f64,
    /// Brief rationale or rule applied (e.g., "Capped at 3.0 mg/dL per MELD 3.0").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<Cow<'static, str>>,
}

/// Primary peer-reviewed clinical reference for a score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Citation {
    pub authors: Cow<'static, str>,
    pub title: Cow<'static, str>,
    pub journal: Cow<'static, str>,
    pub year: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pmid: Option<Cow<'static, str>>,
}

/// Full structured result returned by every calculator in `stratify-core`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScoreResult {
    pub score_id: Cow<'static, str>,
    pub score_name: Cow<'static, str>,
    pub formula_version: Cow<'static, str>,
    /// Explicit model variant used when a score defines multiple equations (e.g., `"with_albumin"` vs `"without_albumin"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<Cow<'static, str>>,
    pub score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_score: Option<f64>,
    pub score_range: ScoreRange,
    pub risk_tier: RiskTier,
    pub risk_estimate: Cow<'static, str>,
    pub interpretation: Cow<'static, str>,
    pub breakdown: Vec<ComponentBreakdown>,
    /// Machine-readable clinical warning or confounder flags (never silent score modifications).
    pub flags: Vec<Cow<'static, str>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Cow<'static, str>>,
    pub citations: Cow<'static, [Citation]>,
    pub disclaimer: Cow<'static, str>,
}

/// High-gravity compact projection designed to minimize AI agent token usage (`--compact`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CompactScoreResult {
    pub score_id: Cow<'static, str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<Cow<'static, str>>,
    pub score: f64,
    pub score_range: ScoreRange,
    pub risk_tier: RiskTier,
    pub risk_estimate: Cow<'static, str>,
    pub interpretation: Cow<'static, str>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flags: Vec<Cow<'static, str>>,
    pub formula_version: Cow<'static, str>,
    pub disclaimer: Cow<'static, str>,
}

impl ScoreResult {
    /// Converts a full result into the token-efficient compact projection.
    pub fn to_compact(&self) -> CompactScoreResult {
        CompactScoreResult {
            score_id: self.score_id.clone(),
            variant: self.variant.clone(),
            score: self.score,
            score_range: self.score_range,
            risk_tier: self.risk_tier,
            risk_estimate: self.risk_estimate.clone(),
            interpretation: self.interpretation.clone(),
            flags: self.flags.clone(),
            formula_version: self.formula_version.clone(),
            disclaimer: self.disclaimer.clone(),
        }
    }
}
