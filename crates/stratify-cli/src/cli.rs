use clap::{Args, Parser, Subcommand, ValueEnum};
use serde_json::{Map, Value, json};
use stratify_core::scores::heart::{EcgFinding, HistorySuspicion, TroponinLevel};
use stratify_core::{Albumin, Bilirubin, Creatinine, Sex, Sodium, StratifyError};

/// Fast, deterministic internal medicine risk stratification CLI and MCP server.
#[derive(Debug, Parser)]
#[command(
    name = "stratify",
    version,
    about = "Fast, deterministic internal medicine risk stratification scores for clinicians and AI agents",
    long_about = "Fast, deterministic internal medicine risk stratification scores for clinicians and AI agents.\n\n\
                  Every laboratory value MUST carry an explicit unit tag (e.g., 2.4mg/dL, 41.05umol/L, 131mEq/L, 28g/L),\n\
                  converted internally to canonical US units (mg/dL, mEq/L, g/dL).\n\
                  Clinical inputs are NEVER defaulted: every required field (including booleans) must be explicitly provided.\n\
                  Exit codes: 0 = success, 2 = missing/invalid clinical input or bad JSON, 1 = internal/IO error."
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
    /// List all available clinical risk stratification scores and their units.
    #[command(name = "list")]
    List,

    /// Print the JSON Schema for a score's exact input contract.
    #[command(name = "schema")]
    Schema {
        /// Score identifier (e.g., chadsvasc, heart, meld-na, meld3).
        score: String,
    },

    /// Calculate the CHA2DS2-VASc stroke risk score for adult non-valvular atrial fibrillation.
    #[command(name = "chadsvasc")]
    ChadsVasc(ChadsVascArgs),

    /// Calculate the HEART score for 6-week MACE risk in undifferentiated chest pain.
    #[command(name = "heart")]
    Heart(HeartArgs),

    /// Calculate the OPTN/UNOS MELD-Na score (2016) for liver disease severity (US units).
    #[command(name = "meld-na")]
    MeldNa(MeldNaArgs),

    /// Calculate the OPTN/UNOS MELD 3.0 score (2023) for liver disease severity (US units).
    #[command(name = "meld3", alias = "meld-3")]
    Meld3(Meld3Args),

    /// Run the symmetric read-only Model Context Protocol (MCP) server over stdio.
    #[command(name = "mcp")]
    Mcp,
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
pub struct ChadsVascArgs {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Patient age in years (18-120; 65-74 = +1, >=75 = +2).
    #[arg(long)]
    pub age: Option<u8>,

    /// Biological sex (female = +1 risk modifier).
    #[arg(long, value_enum)]
    pub sex: Option<SexArg>,

    /// Congestive heart failure or LV systolic dysfunction (+1). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub chf: Option<bool>,

    /// Hypertension (+1). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub hypertension: Option<bool>,

    /// Diabetes mellitus (+1). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub diabetes: Option<bool>,

    /// Prior stroke, TIA, or systemic thromboembolism (+2). Required: true|false.
    #[arg(long, alias = "stroke", value_name = "BOOL")]
    pub stroke_tia_thromboembolism: Option<bool>,

    /// Vascular disease: prior MI, PAD, or aortic plaque (+1). Required: true|false.
    #[arg(long, alias = "vascular", value_name = "BOOL")]
    pub vascular_disease: Option<bool>,
}

impl ChadsVascArgs {
    pub fn to_payload(&self) -> Value {
        let mut map = Map::new();
        insert_opt(&mut map, "age", self.age.map(|v| json!(v)));
        insert_opt(&mut map, "sex", self.sex.map(|v| json!(Sex::from(v))));
        insert_opt(&mut map, "chf", self.chf.map(|v| json!(v)));
        insert_opt(
            &mut map,
            "hypertension",
            self.hypertension.map(|v| json!(v)),
        );
        insert_opt(&mut map, "diabetes", self.diabetes.map(|v| json!(v)));
        insert_opt(
            &mut map,
            "stroke_tia_thromboembolism",
            self.stroke_tia_thromboembolism.map(|v| json!(v)),
        );
        insert_opt(
            &mut map,
            "vascular_disease",
            self.vascular_disease.map(|v| json!(v)),
        );
        Value::Object(map)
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
    #[arg(long, value_enum)]
    pub history: Option<HistoryArg>,

    /// Presenting ECG finding (normal=0, non-specific=1, st-deviation=2).
    #[arg(long, value_enum)]
    pub ecg: Option<EcgArg>,

    /// Patient age in years (18-120; <45 = 0, 45-64 = +1, >=65 = +2).
    #[arg(long)]
    pub age: Option<u8>,

    /// Count of traditional cardiovascular risk factors (0-6).
    #[arg(long)]
    pub risk_factors: Option<u8>,

    /// Known atherosclerotic disease (prior MI, PCI/CABG, CVA/TIA, or PAD; +2 for R). Required: true|false.
    #[arg(long, alias = "cad", value_name = "BOOL")]
    pub atherosclerotic_disease: Option<bool>,

    /// Initial troponin relative to ULN (normal=0 [<=1x], mild=1 [1-3x], marked=2 [>3x]).
    #[arg(long, value_enum)]
    pub troponin: Option<TroponinArg>,
}

impl HeartArgs {
    pub fn to_payload(&self) -> Value {
        let mut map = Map::new();
        insert_opt(
            &mut map,
            "history",
            self.history.map(|v| json!(HistorySuspicion::from(v))),
        );
        insert_opt(
            &mut map,
            "ecg",
            self.ecg.map(|v| json!(EcgFinding::from(v))),
        );
        insert_opt(&mut map, "age", self.age.map(|v| json!(v)));
        insert_opt(
            &mut map,
            "risk_factors",
            self.risk_factors.map(|v| json!(v)),
        );
        insert_opt(
            &mut map,
            "atherosclerotic_disease",
            self.atherosclerotic_disease.map(|v| json!(v)),
        );
        insert_opt(
            &mut map,
            "troponin",
            self.troponin.map(|v| json!(TroponinLevel::from(v))),
        );
        Value::Object(map)
    }
}

#[derive(Debug, Args)]
pub struct MeldNaArgs {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Total serum bilirubin with explicit unit (e.g., 2.4mg/dL or 41.05umol/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub bilirubin: Option<String>,

    /// International Normalized Ratio (plausible 0.5-20.0; floored at 1.0).
    #[arg(long, allow_hyphen_values = true)]
    pub inr: Option<f64>,

    /// Serum creatinine with explicit unit (e.g., 1.8mg/dL or 159.1umol/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub creatinine: Option<String>,

    /// Serum sodium with explicit unit (e.g., 131mEq/L or 131mmol/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub sodium: Option<String>,

    /// Dialysis >=2 times in past 7 days or CVVHD >=24h (sets Cr=4.0 mg/dL). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub dialysis: Option<bool>,
}

impl MeldNaArgs {
    pub fn to_payload(&self) -> Result<Value, StratifyError> {
        let mut map = Map::new();
        if let Some(raw) = &self.bilirubin {
            let parsed = Bilirubin::parse_tagged(raw)?;
            map.insert("bilirubin".to_string(), json!(parsed));
        }
        insert_opt(&mut map, "inr", self.inr.map(|v| json!(v)));
        if let Some(raw) = &self.creatinine {
            let parsed = Creatinine::parse_tagged(raw)?;
            map.insert("creatinine".to_string(), json!(parsed));
        }
        if let Some(raw) = &self.sodium {
            let parsed = Sodium::parse_tagged(raw)?;
            map.insert("sodium".to_string(), json!(parsed));
        }
        insert_opt(&mut map, "dialysis", self.dialysis.map(|v| json!(v)));
        Ok(Value::Object(map))
    }
}

#[derive(Debug, Args)]
pub struct Meld3Args {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Biological sex (female adds +1.33 in adult MELD 3.0).
    #[arg(long, value_enum)]
    pub sex: Option<SexArg>,

    /// Total serum bilirubin with explicit unit (e.g., 2.4mg/dL or 41.05umol/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub bilirubin: Option<String>,

    /// International Normalized Ratio (plausible 0.5-20.0; floored at 1.0).
    #[arg(long, allow_hyphen_values = true)]
    pub inr: Option<f64>,

    /// Serum creatinine with explicit unit (e.g., 1.8mg/dL or 159.1umol/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub creatinine: Option<String>,

    /// Serum sodium with explicit unit (e.g., 131mEq/L or 131mmol/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub sodium: Option<String>,

    /// Serum albumin with explicit unit (e.g., 2.8g/dL or 28g/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub albumin: Option<String>,

    /// Dialysis >=2 times in past 7 days or CVVHD >=24h (sets Cr=3.0 mg/dL). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub dialysis: Option<bool>,
}

impl Meld3Args {
    pub fn to_payload(&self) -> Result<Value, StratifyError> {
        let mut map = Map::new();
        insert_opt(&mut map, "sex", self.sex.map(|v| json!(Sex::from(v))));
        if let Some(raw) = &self.bilirubin {
            let parsed = Bilirubin::parse_tagged(raw)?;
            map.insert("bilirubin".to_string(), json!(parsed));
        }
        insert_opt(&mut map, "inr", self.inr.map(|v| json!(v)));
        if let Some(raw) = &self.creatinine {
            let parsed = Creatinine::parse_tagged(raw)?;
            map.insert("creatinine".to_string(), json!(parsed));
        }
        if let Some(raw) = &self.sodium {
            let parsed = Sodium::parse_tagged(raw)?;
            map.insert("sodium".to_string(), json!(parsed));
        }
        if let Some(raw) = &self.albumin {
            let parsed = Albumin::parse_tagged(raw)?;
            map.insert("albumin".to_string(), json!(parsed));
        }
        insert_opt(&mut map, "dialysis", self.dialysis.map(|v| json!(v)));
        Ok(Value::Object(map))
    }
}

fn insert_opt(map: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(v) = value {
        map.insert(key.to_string(), v);
    }
}
