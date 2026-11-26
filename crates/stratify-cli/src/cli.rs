use clap::{Args, Parser, Subcommand, ValueEnum};
use stratify_core::Sex;
use stratify_core::scores::chadsvasc::ChadsVascInput;
use stratify_core::scores::heart::{EcgFinding, HeartInput, HistorySuspicion, TroponinLevel};

/// Fast, deterministic internal medicine risk stratification CLI and MCP server.
#[derive(Debug, Parser)]
#[command(
    name = "stratify",
    version,
    about = "Fast, deterministic internal medicine risk stratification scores for clinicians and AI agents",
    long_about = "Fast, deterministic internal medicine risk stratification scores for clinicians and AI agents.\n\n\
                  All laboratory values use US units (mg/dL, mEq/L, g/dL).\n\
                  Exit codes: 0 = success, 2 = invalid/out-of-range input or bad JSON, 1 = internal/IO error."
)]
pub struct Cli {
    /// Emit full structured JSON on stdout (includes breakdown, notes, and citations).
    #[arg(long, global = true, conflicts_with = "compact")]
    pub json: bool,

    /// Emit compact, token-efficient JSON (high-gravity fields only).
    #[arg(long, global = true, conflicts_with = "json")]
    pub compact: bool,

    /// Project only specific comma-separated top-level JSON fields (implies JSON output).
    #[arg(long, global = true, value_delimiter = ',')]
    pub select: Vec<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Calculate the CHA2DS2-VASc stroke risk score for adult non-valvular atrial fibrillation.
    #[command(name = "chadsvasc")]
    ChadsVasc(ChadsVascArgs),

    /// Calculate the HEART score for 6-week MACE risk in undifferentiated chest pain.
    #[command(name = "heart")]
    Heart(HeartArgs),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SexArg {
    Male,
    Female,
}

impl From<SexArg> for Sex {
    fn from(value: SexArg) -> Self {
        match value {
            SexArg::Male => Self::Male,
            SexArg::Female => Self::Female,
        }
    }
}

#[derive(Debug, Args)]
#[allow(clippy::struct_excessive_bools)]
pub struct ChadsVascArgs {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Patient age in years (18-120; 65-74 = +1, >=75 = +2).
    #[arg(long, required_unless_present = "input")]
    pub age: Option<u8>,

    /// Biological sex (female = +1 risk modifier).
    #[arg(long, value_enum, required_unless_present = "input")]
    pub sex: Option<SexArg>,

    /// Congestive heart failure or LV systolic dysfunction (+1).
    #[arg(long)]
    pub chf: bool,

    /// Hypertension (+1).
    #[arg(long)]
    pub hypertension: bool,

    /// Diabetes mellitus (+1).
    #[arg(long)]
    pub diabetes: bool,

    /// Prior stroke, TIA, or systemic thromboembolism (+2).
    #[arg(long, alias = "stroke")]
    pub stroke_tia_thromboembolism: bool,

    /// Vascular disease: prior MI, PAD, or aortic plaque (+1).
    #[arg(long, alias = "vascular")]
    pub vascular_disease: bool,
}

impl ChadsVascArgs {
    pub fn into_input<E>(
        self,
        json_reader: &dyn Fn(&str) -> Result<String, E>,
        parse_err: &dyn Fn(String) -> E,
    ) -> Result<ChadsVascInput, E> {
        if let Some(source) = self.input {
            let raw = json_reader(&source)?;
            return serde_json::from_str::<ChadsVascInput>(&raw)
                .map_err(|e| parse_err(format!("invalid JSON input for chadsvasc: {e}")));
        }

        let age = self
            .age
            .ok_or_else(|| parse_err("missing required flag '--age'".to_string()))?;
        let sex = self
            .sex
            .ok_or_else(|| parse_err("missing required flag '--sex'".to_string()))?
            .into();

        Ok(ChadsVascInput {
            age,
            sex,
            chf: self.chf,
            hypertension: self.hypertension,
            diabetes: self.diabetes,
            stroke_tia_thromboembolism: self.stroke_tia_thromboembolism,
            vascular_disease: self.vascular_disease,
        })
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum HistoryArg {
    #[value(
        name = "slightly",
        alias = "slightly_suspicious",
        alias = "slightly-suspicious"
    )]
    Slightly,
    #[value(
        name = "moderate",
        alias = "moderately_suspicious",
        alias = "moderately-suspicious"
    )]
    Moderate,
    #[value(
        name = "high",
        alias = "highly_suspicious",
        alias = "highly-suspicious"
    )]
    High,
}

impl From<HistoryArg> for HistorySuspicion {
    fn from(value: HistoryArg) -> Self {
        match value {
            HistoryArg::Slightly => Self::SlightlySuspicious,
            HistoryArg::Moderate => Self::ModeratelySuspicious,
            HistoryArg::High => Self::HighlySuspicious,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum EcgArg {
    Normal,
    #[value(
        name = "non-specific",
        alias = "non_specific_repolarization",
        alias = "non-specific-repolarization"
    )]
    NonSpecificRepolarization,
    #[value(
        name = "st-deviation",
        alias = "significant_st_deviation",
        alias = "significant-st-deviation"
    )]
    SignificantStDeviation,
}

impl From<EcgArg> for EcgFinding {
    fn from(value: EcgArg) -> Self {
        match value {
            EcgArg::Normal => Self::Normal,
            EcgArg::NonSpecificRepolarization => Self::NonSpecificRepolarization,
            EcgArg::SignificantStDeviation => Self::SignificantStDeviation,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum TroponinArg {
    Normal,
    #[value(name = "mild", alias = "mildly_elevated", alias = "mildly-elevated")]
    MildlyElevated,
    #[value(
        name = "marked",
        alias = "markedly_elevated",
        alias = "markedly-elevated"
    )]
    MarkedlyElevated,
}

impl From<TroponinArg> for TroponinLevel {
    fn from(value: TroponinArg) -> Self {
        match value {
            TroponinArg::Normal => Self::Normal,
            TroponinArg::MildlyElevated => Self::MildlyElevated,
            TroponinArg::MarkedlyElevated => Self::MarkedlyElevated,
        }
    }
}

#[derive(Debug, Args)]
pub struct HeartArgs {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Clinical suspicion from history (slightly=0, moderate=1, high=2).
    #[arg(long, value_enum, required_unless_present = "input")]
    pub history: Option<HistoryArg>,

    /// Presenting ECG finding (normal=0, non-specific=1, st-deviation=2).
    #[arg(long, value_enum, required_unless_present = "input")]
    pub ecg: Option<EcgArg>,

    /// Patient age in years (18-120; <45 = 0, 45-64 = +1, >=65 = +2).
    #[arg(long, required_unless_present = "input")]
    pub age: Option<u8>,

    /// Count of traditional cardiovascular risk factors (0-6).
    #[arg(long, required_unless_present = "input")]
    pub risk_factors: Option<u8>,

    /// Known atherosclerotic disease (prior MI, PCI/CABG, CVA/TIA, or PAD; assigns +2 for R).
    #[arg(long, alias = "cad")]
    pub atherosclerotic_disease: bool,

    /// Initial troponin relative to ULN (normal=0 [<=1x], mild=1 [1-3x], marked=2 [>3x]).
    #[arg(long, value_enum, required_unless_present = "input")]
    pub troponin: Option<TroponinArg>,
}

impl HeartArgs {
    pub fn into_input<E>(
        self,
        json_reader: &dyn Fn(&str) -> Result<String, E>,
        parse_err: &dyn Fn(String) -> E,
    ) -> Result<HeartInput, E> {
        if let Some(source) = self.input {
            let raw = json_reader(&source)?;
            return serde_json::from_str::<HeartInput>(&raw)
                .map_err(|e| parse_err(format!("invalid JSON input for heart: {e}")));
        }

        let history = self
            .history
            .ok_or_else(|| parse_err("missing required flag '--history'".to_string()))?
            .into();
        let ecg = self
            .ecg
            .ok_or_else(|| parse_err("missing required flag '--ecg'".to_string()))?
            .into();
        let age = self
            .age
            .ok_or_else(|| parse_err("missing required flag '--age'".to_string()))?;
        let risk_factors = self
            .risk_factors
            .ok_or_else(|| parse_err("missing required flag '--risk-factors'".to_string()))?;
        let troponin = self
            .troponin
            .ok_or_else(|| parse_err("missing required flag '--troponin'".to_string()))?
            .into();

        Ok(HeartInput {
            history,
            ecg,
            age,
            risk_factors,
            atherosclerotic_disease: self.atherosclerotic_disease,
            troponin,
        })
    }
}
