use crate::error::StratifyError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Exact clinical chemistry stoichiometric factor: 1 mg/dL bilirubin IX-alpha = 17.104 umol/L
/// (MW 584.66 g/mol: 10,000 ug/L / 584.66 ug/umol = 17.10396; AMA Manual of Style; rounded to 17.1 on bedside cards).
pub const BILIRUBIN_UMOL_PER_MG_DL: f64 = 17.104;

/// Standard clinical chemistry stoichiometric factor: 1 mg/dL creatinine = 88.4 umol/L
/// (MW 113.12 g/mol: 10,000 ug/L / 113.12 ug/umol = 88.4017; AMA Manual of Style).
pub const CREATININE_UMOL_PER_MG_DL: f64 = 88.4;

/// Exact metric factor: 1 g/dL albumin = 10.0 g/L.
pub const ALBUMIN_GL_PER_G_DL: f64 = 10.0;

/// Supported units for total serum bilirubin. Canonical internal unit: `mg/dL` (US).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum BilirubinUnit {
    /// US convention (canonical): milligrams per deciliter.
    #[serde(rename = "mg/dL")]
    MgDl,
    /// SI convention: micromoles per liter (converted via / 17.104).
    #[serde(rename = "umol/L", alias = "µmol/L", alias = "μmol/L")]
    UmolL,
}

impl fmt::Display for BilirubinUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MgDl => f.write_str("mg/dL"),
            Self::UmolL => f.write_str("umol/L"),
        }
    }
}

/// Unit-tagged total serum bilirubin measurement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Bilirubin {
    /// Numeric bilirubin value (must be finite; plausible canonical range: 0.0..=60.0 mg/dL).
    pub value: f64,
    /// Explicit unit tag (`"mg/dL"` or `"umol/L"`). Never omitted or assumed.
    pub unit: BilirubinUnit,
}

impl Bilirubin {
    pub const fn mg_dl(value: f64) -> Self {
        Self {
            value,
            unit: BilirubinUnit::MgDl,
        }
    }

    pub const fn umol_l(value: f64) -> Self {
        Self {
            value,
            unit: BilirubinUnit::UmolL,
        }
    }

    /// Converts to canonical US `mg/dL`.
    pub fn to_mg_dl(self) -> f64 {
        match self.unit {
            BilirubinUnit::MgDl => self.value,
            BilirubinUnit::UmolL => self.value / BILIRUBIN_UMOL_PER_MG_DL,
        }
    }

    pub const fn is_canonical(self) -> bool {
        matches!(self.unit, BilirubinUnit::MgDl)
    }

    /// Parses a unit-tagged CLI string such as `"2.4mg/dL"`, `"2.4 mg/dL"`, or `"41.05umol/L"`.
    pub fn parse_tagged(raw: &str) -> Result<Self, StratifyError> {
        let (value, unit_str) = split_value_and_unit("bilirubin", raw, "mg/dL or umol/L")?;
        let unit = match unit_str {
            "mg/dL" | "mg/dl" => BilirubinUnit::MgDl,
            "umol/L" | "umol/l" | "µmol/L" | "µmol/l" | "μmol/L" | "μmol/l" => {
                BilirubinUnit::UmolL
            }
            other => {
                return Err(StratifyError::invalid_input(
                    "bilirubin",
                    raw,
                    "<number>mg/dL or <number>umol/L",
                    format!("unsupported unit '{other}' for bilirubin"),
                ));
            }
        };
        Ok(Self { value, unit })
    }
}

impl fmt::Display for Bilirubin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2} {}", self.value, self.unit)
    }
}

/// Supported units for serum creatinine. Canonical internal unit: `mg/dL` (US).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum CreatinineUnit {
    /// US convention (canonical): milligrams per deciliter.
    #[serde(rename = "mg/dL")]
    MgDl,
    /// SI convention: micromoles per liter (converted via / 88.4).
    #[serde(rename = "umol/L", alias = "µmol/L", alias = "μmol/L")]
    UmolL,
}

impl fmt::Display for CreatinineUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MgDl => f.write_str("mg/dL"),
            Self::UmolL => f.write_str("umol/L"),
        }
    }
}

/// Unit-tagged serum creatinine measurement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Creatinine {
    /// Numeric creatinine value (must be finite; plausible canonical range: 0.01..=40.0 mg/dL per OPTN guide).
    pub value: f64,
    /// Explicit unit tag (`"mg/dL"` or `"umol/L"`). Never omitted or assumed.
    pub unit: CreatinineUnit,
}

impl Creatinine {
    pub const fn mg_dl(value: f64) -> Self {
        Self {
            value,
            unit: CreatinineUnit::MgDl,
        }
    }

    pub const fn umol_l(value: f64) -> Self {
        Self {
            value,
            unit: CreatinineUnit::UmolL,
        }
    }

    /// Converts to canonical US `mg/dL`.
    pub fn to_mg_dl(self) -> f64 {
        match self.unit {
            CreatinineUnit::MgDl => self.value,
            CreatinineUnit::UmolL => self.value / CREATININE_UMOL_PER_MG_DL,
        }
    }

    pub const fn is_canonical(self) -> bool {
        matches!(self.unit, CreatinineUnit::MgDl)
    }

    /// Parses a unit-tagged CLI string such as `"1.8mg/dL"` or `"159.1umol/L"`.
    pub fn parse_tagged(raw: &str) -> Result<Self, StratifyError> {
        let (value, unit_str) = split_value_and_unit("creatinine", raw, "mg/dL or umol/L")?;
        let unit = match unit_str {
            "mg/dL" | "mg/dl" => CreatinineUnit::MgDl,
            "umol/L" | "umol/l" | "µmol/L" | "µmol/l" | "μmol/L" | "μmol/l" => {
                CreatinineUnit::UmolL
            }
            other => {
                return Err(StratifyError::invalid_input(
                    "creatinine",
                    raw,
                    "<number>mg/dL or <number>umol/L",
                    format!("unsupported unit '{other}' for creatinine"),
                ));
            }
        };
        Ok(Self { value, unit })
    }
}

impl fmt::Display for Creatinine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2} {}", self.value, self.unit)
    }
}

/// Supported units for serum sodium. Canonical internal unit: `mEq/L` (US).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum SodiumUnit {
    /// US convention (canonical): milliequivalents per liter.
    #[serde(rename = "mEq/L")]
    MeqL,
    /// SI convention: millimoles per liter (numerically identical for monovalent Na+).
    #[serde(rename = "mmol/L")]
    MmolL,
}

impl fmt::Display for SodiumUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MeqL => f.write_str("mEq/L"),
            Self::MmolL => f.write_str("mmol/L"),
        }
    }
}

/// Unit-tagged serum sodium measurement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sodium {
    /// Numeric sodium value (must be finite; plausible canonical range: 100.0..=200.0 mEq/L).
    pub value: f64,
    /// Explicit unit tag (`"mEq/L"` or `"mmol/L"`). Never omitted or assumed.
    pub unit: SodiumUnit,
}

impl Sodium {
    pub const fn meq_l(value: f64) -> Self {
        Self {
            value,
            unit: SodiumUnit::MeqL,
        }
    }

    pub const fn mmol_l(value: f64) -> Self {
        Self {
            value,
            unit: SodiumUnit::MmolL,
        }
    }

    /// Converts to canonical US `mEq/L` (1:1 for monovalent Na+).
    pub const fn to_meq_l(self) -> f64 {
        self.value
    }

    pub const fn is_canonical(self) -> bool {
        matches!(self.unit, SodiumUnit::MeqL)
    }

    /// Parses a unit-tagged CLI string such as `"131mEq/L"` or `"131mmol/L"`.
    pub fn parse_tagged(raw: &str) -> Result<Self, StratifyError> {
        let (value, unit_str) = split_value_and_unit("sodium", raw, "mEq/L or mmol/L")?;
        let unit = match unit_str {
            "mEq/L" | "meq/L" | "meq/l" | "mEq/l" => SodiumUnit::MeqL,
            "mmol/L" | "mmol/l" => SodiumUnit::MmolL,
            other => {
                return Err(StratifyError::invalid_input(
                    "sodium",
                    raw,
                    "<number>mEq/L or <number>mmol/L",
                    format!("unsupported unit '{other}' for sodium"),
                ));
            }
        };
        Ok(Self { value, unit })
    }
}

impl fmt::Display for Sodium {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1} {}", self.value, self.unit)
    }
}

/// Supported units for serum albumin. Canonical internal unit: `g/dL` (US).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum AlbuminUnit {
    /// US convention (canonical): grams per deciliter.
    #[serde(rename = "g/dL")]
    GDl,
    /// SI convention: grams per liter (converted via / 10.0).
    #[serde(rename = "g/L")]
    GL,
}

impl fmt::Display for AlbuminUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GDl => f.write_str("g/dL"),
            Self::GL => f.write_str("g/L"),
        }
    }
}

/// Unit-tagged serum albumin measurement.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Albumin {
    /// Numeric albumin value (must be finite; plausible canonical range: 0.5..=9.9 g/dL per OPTN guide).
    pub value: f64,
    /// Explicit unit tag (`"g/dL"` or `"g/L"`). Never omitted or assumed.
    pub unit: AlbuminUnit,
}

impl Albumin {
    pub const fn g_dl(value: f64) -> Self {
        Self {
            value,
            unit: AlbuminUnit::GDl,
        }
    }

    pub const fn g_l(value: f64) -> Self {
        Self {
            value,
            unit: AlbuminUnit::GL,
        }
    }

    /// Converts to canonical US `g/dL`.
    pub fn to_g_dl(self) -> f64 {
        match self.unit {
            AlbuminUnit::GDl => self.value,
            AlbuminUnit::GL => self.value / ALBUMIN_GL_PER_G_DL,
        }
    }

    pub const fn is_canonical(self) -> bool {
        matches!(self.unit, AlbuminUnit::GDl)
    }

    /// Parses a unit-tagged CLI string such as `"2.8g/dL"` or `"28g/L"`.
    pub fn parse_tagged(raw: &str) -> Result<Self, StratifyError> {
        let (value, unit_str) = split_value_and_unit("albumin", raw, "g/dL or g/L")?;
        let unit = match unit_str {
            "g/dL" | "g/dl" => AlbuminUnit::GDl,
            "g/L" | "g/l" => AlbuminUnit::GL,
            other => {
                return Err(StratifyError::invalid_input(
                    "albumin",
                    raw,
                    "<number>g/dL or <number>g/L",
                    format!("unsupported unit '{other}' for albumin"),
                ));
            }
        };
        Ok(Self { value, unit })
    }
}

impl fmt::Display for Albumin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2} {}", self.value, self.unit)
    }
}

/// Splits a unit-tagged string like `"-2.4 mg/dL"` or `"41.05umol/L"` into `(f64, &str)`.
///
/// Rejects bare numbers without an explicit unit tag.
fn split_value_and_unit<'a>(
    field: &str,
    raw: &'a str,
    expected_units: &str,
) -> Result<(f64, &'a str), StratifyError> {
    let trimmed = raw.trim();
    let split_idx = trimmed
        .char_indices()
        .find(|&(idx, ch)| {
            let is_num_char =
                ch.is_ascii_digit() || ch == '.' || (idx == 0 && (ch == '-' || ch == '+'));
            !is_num_char
        })
        .map_or(trimmed.len(), |(idx, _)| idx);

    let num_part = trimmed[..split_idx].trim();
    let unit_part = trimmed[split_idx..].trim();

    if num_part.is_empty() {
        return Err(StratifyError::invalid_input(
            field,
            raw,
            format!("<number><unit> ({expected_units})"),
            "missing numeric value before unit",
        ));
    }

    let value = num_part.parse::<f64>().map_err(|_| {
        StratifyError::invalid_input(
            field,
            raw,
            format!("<number><unit> ({expected_units})"),
            format!("invalid numeric value '{num_part}'"),
        )
    })?;

    if unit_part.is_empty() {
        return Err(StratifyError::invalid_input(
            field,
            raw,
            format!("<number><unit> ({expected_units})"),
            "missing unit tag; bare numbers are rejected to prevent US vs SI unit mix-ups",
        ));
    }

    Ok((value, unit_part))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn converts_si_to_canonical_us_units() {
        let bili = Bilirubin::umol_l(2.4 * BILIRUBIN_UMOL_PER_MG_DL);
        assert!((bili.to_mg_dl() - 2.4).abs() < 1e-9);

        let cr = Creatinine::umol_l(1.8 * CREATININE_UMOL_PER_MG_DL);
        assert!((cr.to_mg_dl() - 1.8).abs() < 1e-9);

        let na = Sodium::mmol_l(131.0);
        assert!((na.to_meq_l() - 131.0).abs() < 1e-9);

        let alb = Albumin::g_l(28.0);
        assert!((alb.to_g_dl() - 2.8).abs() < 1e-9);
    }

    #[test]
    fn parses_us_and_si_tagged_strings_including_unicode_micro() {
        assert_eq!(
            Bilirubin::parse_tagged("2.4mg/dL").unwrap(),
            Bilirubin::mg_dl(2.4)
        );
        assert_eq!(
            Bilirubin::parse_tagged("41.05 µmol/L").unwrap(),
            Bilirubin::umol_l(41.05)
        );
        assert_eq!(
            Creatinine::parse_tagged("159.12μmol/L").unwrap(),
            Creatinine::umol_l(159.12)
        );
        assert_eq!(
            Sodium::parse_tagged("131 mmol/L").unwrap(),
            Sodium::mmol_l(131.0)
        );
        assert_eq!(Albumin::parse_tagged("28g/L").unwrap(), Albumin::g_l(28.0));
    }

    #[test]
    fn rejects_bare_numbers_and_wrong_units() {
        assert!(matches!(
            Bilirubin::parse_tagged("2.4"),
            Err(StratifyError::InvalidInput { field, .. }) if field == "bilirubin"
        ));
        assert!(matches!(
            Albumin::parse_tagged("2.8mg/dL"),
            Err(StratifyError::InvalidInput { field, .. }) if field == "albumin"
        ));
        assert!(matches!(
            Creatinine::parse_tagged("131mEq/L"),
            Err(StratifyError::InvalidInput { field, .. }) if field == "creatinine"
        ));
    }
}
