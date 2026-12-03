use clap::{Args, Parser, Subcommand, ValueEnum};
use serde_json::{Map, Value, json};
use stratify_core::scores::chadsvasc::ChadsVascInput;
use stratify_core::scores::heart::{EcgFinding, HeartInput, HistorySuspicion, TroponinLevel};
use stratify_core::scores::meld::{Meld3Input, MeldNaInput};
use stratify_core::{
    Albumin, Bilirubin, ChadsVascVariant, Creatinine, HeartVariant, Meld3Variant, MeldNaVariant,
    Sex, Sodium, StratifyError,
};

/// Fast, deterministic internal medicine risk stratification CLI and MCP server.
#[derive(Debug, Parser)]
#[command(
    name = "stratify",
    version,
    about = "Fast, deterministic internal medicine risk stratification scores for clinicians and AI agents",
    long_about = "Fast, deterministic internal medicine risk stratification scores for clinicians and AI agents.\n\n\
                  Every laboratory value MUST carry an explicit unit tag (e.g., 2.4mg/dL, 41.05umol/L, 131mEq/L, 28g/L),\n\
                  converted internally to canonical US units (mg/dL, mEq/L, g/dL) before clamping.\n\
                  Clinical inputs are NEVER defaulted: every required field (including booleans and variants) must be explicitly provided.\n\
                  Exit codes: 0 = success, 2 = missing/invalid/inapplicable clinical input or bad JSON, 1 = internal/IO error."
)]
pub struct Cli {
    /// Emit full structured JSON on stdout (includes breakdown, flags, notes, and citations).
    #[arg(long, global = true, conflicts_with = "compact")]
    pub json: bool,

    /// Emit compact, token-efficient JSON (high-gravity fields and clinical flags only).
    #[arg(long, global = true, conflicts_with = "json")]
    pub compact: bool,

    /// Project only specific comma-separated top-level JSON fields (implies JSON output).
    #[arg(long, global = true, value_delimiter = ',', conflicts_with = "compact")]
    pub select: Vec<String>,

    /// Stream newline-delimited JSON (NDJSON) records from `--input` (`-` or file), emitting one JSON line per record.
    #[arg(long, global = true)]
    pub batch: bool,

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

    /// Calculate the CHA2DS2-VASc (0-9) or 2024 ESC CHA2DS2-VA (0-8) stroke risk score for adult non-valvular atrial fibrillation.
    #[command(name = "chadsvasc", alias = "chadsva")]
    ChadsVasc(ChadsVascArgs),

    /// Calculate the HEART score for 6-week MACE risk in undifferentiated non-STEMI chest pain.
    #[command(name = "heart")]
    Heart(HeartArgs),

    /// Calculate the OPTN/UNOS MELD-Na (2016) or original MELD (2002) score for liver disease severity (ages >=12).
    #[command(name = "meld-na", alias = "meld")]
    MeldNa(MeldNaArgs),

    /// Calculate the OPTN/UNOS MELD 3.0 score (2023 / Kim 2021) for liver disease severity (ages >=12).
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

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ChadsVascVariantArg {
    #[value(
        name = "chadsvasc",
        alias = "chads2-vasc",
        alias = "cha2ds2-vasc",
        alias = "acc-aha",
        alias = "acc_aha"
    )]
    ChadsVasc,
    #[value(
        name = "chadsva",
        alias = "chads2-va",
        alias = "cha2ds2-va",
        alias = "esc-2024",
        alias = "esc_2024",
        alias = "without-sex",
        alias = "without_sex"
    )]
    ChadsVa,
}

impl From<ChadsVascVariantArg> for ChadsVascVariant {
    fn from(value: ChadsVascVariantArg) -> Self {
        match value {
            ChadsVascVariantArg::ChadsVasc => Self::ChadsVasc,
            ChadsVascVariantArg::ChadsVa => Self::ChadsVa,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum HeartVariantArg {
    #[value(
        name = "heart-pathway",
        alias = "heart_pathway",
        alias = "pathway",
        alias = "mahler-2015",
        alias = "mahler_2015"
    )]
    HeartPathway,
    #[value(
        name = "classic",
        alias = "six-2008",
        alias = "six_2008",
        alias = "backus-2013",
        alias = "backus_2013"
    )]
    Classic,
}

impl From<HeartVariantArg> for HeartVariant {
    fn from(value: HeartVariantArg) -> Self {
        match value {
            HeartVariantArg::HeartPathway => Self::HeartPathway,
            HeartVariantArg::Classic => Self::Classic,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum MeldNaVariantArg {
    #[value(name = "meld-na", alias = "meld_na")]
    MeldNa,
    #[value(name = "meld", alias = "classic", alias = "original")]
    Meld,
}

impl From<MeldNaVariantArg> for MeldNaVariant {
    fn from(value: MeldNaVariantArg) -> Self {
        match value {
            MeldNaVariantArg::MeldNa => Self::MeldNa,
            MeldNaVariantArg::Meld => Self::Meld,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Meld3VariantArg {
    #[value(name = "with-albumin", alias = "with_albumin", alias = "standard")]
    WithAlbumin,
    #[value(
        name = "without-albumin",
        alias = "without_albumin",
        alias = "no-albumin",
        alias = "no_albumin"
    )]
    WithoutAlbumin,
}

impl From<Meld3VariantArg> for Meld3Variant {
    fn from(value: Meld3VariantArg) -> Self {
        match value {
            Meld3VariantArg::WithAlbumin => Self::WithAlbumin,
            Meld3VariantArg::WithoutAlbumin => Self::WithoutAlbumin,
        }
    }
}

#[derive(Debug, Args)]
pub struct ChadsVascArgs {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Explicit model variant (`chadsvasc` 0-9 ACC/AHA/Lip 2010 with sex modifier, or `chadsva` 0-8 2024 ESC sex-agnostic score).
    #[arg(long, value_enum)]
    pub variant: Option<ChadsVascVariantArg>,

    /// Patient age in years (18-120; 65-74 = +1, >=75 = +2).
    #[arg(long)]
    pub age: Option<u8>,

    /// Biological sex (required for `chadsvasc`: female = +1 risk modifier when >=1 non-sex factor is present; omitted in `chadsva`).
    #[arg(long, value_enum)]
    pub sex: Option<SexArg>,

    /// Congestive heart failure or moderate-to-severe LV systolic dysfunction (+1). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub chf: Option<bool>,

    /// Hypertension (>140/90 mmHg or on antihypertensive therapy) (+1). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub hypertension: Option<bool>,

    /// Diabetes mellitus (+1). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub diabetes: Option<bool>,

    /// Prior ischemic stroke, TIA, or systemic arterial thromboembolism (+2). Required: true|false.
    #[arg(long, alias = "stroke", value_name = "BOOL")]
    pub stroke_tia_thromboembolism: Option<bool>,

    /// Vascular disease: prior MI, PAD, or complex aortic plaque (+1). Required: true|false.
    #[arg(long, alias = "vascular", value_name = "BOOL")]
    pub vascular_disease: Option<bool>,

    /// Moderate-to-severe rheumatic mitral stenosis or mechanical heart valve (refuses score; warfarin mandatory). Required: true|false.
    #[arg(
        long,
        alias = "mitral-stenosis-or-mechanical-valve",
        value_name = "BOOL"
    )]
    pub valvular_af: Option<bool>,

    /// Hypertrophic cardiomyopathy (HCM) or cardiac amyloidosis (Class 1 OAC override flag). Required: true|false.
    #[arg(long, alias = "cardiomyopathy-override", value_name = "BOOL")]
    pub hcm_or_amyloidosis: Option<bool>,
}

impl ChadsVascArgs {
    /// Constructs a typed `ChadsVascInput` directly when all required CLI flags are present,
    /// avoiding an intermediate `serde_json::Value` round-trip.
    pub fn try_into_input(&self) -> Option<ChadsVascInput> {
        let variant = ChadsVascVariant::from(self.variant?);
        let sex = self.sex.map(Sex::from);
        if variant == ChadsVascVariant::ChadsVasc && sex.is_none() {
            return None;
        }
        Some(ChadsVascInput {
            variant,
            age: self.age?,
            sex,
            chf: self.chf?,
            hypertension: self.hypertension?,
            diabetes: self.diabetes?,
            stroke_tia_thromboembolism: self.stroke_tia_thromboembolism?,
            vascular_disease: self.vascular_disease?,
            valvular_af: self.valvular_af?,
            hcm_or_amyloidosis: self.hcm_or_amyloidosis?,
        })
    }

    pub fn to_payload(&self) -> Value {
        let mut map = Map::new();
        insert_opt(
            &mut map,
            "variant",
            self.variant.map(|v| json!(ChadsVascVariant::from(v))),
        );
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
        insert_opt(&mut map, "valvular_af", self.valvular_af.map(|v| json!(v)));
        insert_opt(
            &mut map,
            "hcm_or_amyloidosis",
            self.hcm_or_amyloidosis.map(|v| json!(v)),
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

    /// Explicit HEART stratification variant (`heart-pathway` Mahler 2015 safety overrides, or `classic` Six 2008 / Backus 2013 numeric tiers).
    #[arg(long, value_enum)]
    pub variant: Option<HeartVariantArg>,

    /// Clinical suspicion from history (slightly=0, moderate=1, high=2).
    #[arg(long, value_enum)]
    pub history: Option<HistoryArg>,

    /// Presenting ECG finding (normal=0, non-specific=1 [includes BBB/LVH/digoxin/pacemaker], st-deviation=2).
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

    /// Acute ST-segment elevation MI (STEMI) — excluded from HEART; refuses calculation if true. Required: true|false.
    #[arg(long, alias = "st-elevation-mi", value_name = "BOOL")]
    pub stemi: Option<bool>,
}

impl HeartArgs {
    /// Constructs a typed `HeartInput` directly when all required CLI flags are present.
    pub fn try_into_input(&self) -> Option<HeartInput> {
        Some(HeartInput {
            variant: HeartVariant::from(self.variant?),
            history: HistorySuspicion::from(self.history?),
            ecg: EcgFinding::from(self.ecg?),
            age: self.age?,
            risk_factors: self.risk_factors?,
            atherosclerotic_disease: self.atherosclerotic_disease?,
            troponin: TroponinLevel::from(self.troponin?),
            stemi: self.stemi?,
        })
    }

    pub fn to_payload(&self) -> Value {
        let mut map = Map::new();
        insert_opt(
            &mut map,
            "variant",
            self.variant.map(|v| json!(HeartVariant::from(v))),
        );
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
        insert_opt(&mut map, "stemi", self.stemi.map(|v| json!(v)));
        Value::Object(map)
    }
}

#[derive(Debug, Args)]
pub struct MeldNaArgs {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Explicit legacy MELD variant (`meld-na` OPTN 2016 with sodium, or `meld` original 2002 without sodium).
    #[arg(long, value_enum)]
    pub variant: Option<MeldNaVariantArg>,

    /// Patient age in years (12-120; under 12 refuses calculation and points to PELD).
    #[arg(long)]
    pub age: Option<u8>,

    /// Total serum bilirubin with explicit unit (e.g., 2.4mg/dL or 41.05umol/L; plausible 0-60 mg/dL).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub bilirubin: Option<String>,

    /// International Normalized Ratio (plausible 0.5-20.0; floored at 1.0).
    #[arg(long, allow_hyphen_values = true)]
    pub inr: Option<f64>,

    /// Serum creatinine with explicit unit (e.g., 1.8mg/dL or 159.1umol/L; plausible 0.01-40 mg/dL).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub creatinine: Option<String>,

    /// Serum sodium with explicit unit (e.g., 131mEq/L or 131mmol/L; plausible 100-200 mEq/L; required for meld-na).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub sodium: Option<String>,

    /// Dialysis >=2 times or CVVHD >=24h within 7 days prior to Cr draw (sets Cr=4.0 mg/dL). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub dialysis: Option<bool>,

    /// On warfarin or systemic anticoagulant inflating INR (emits output flag, no silent math change). Required: true|false.
    #[arg(long, alias = "warfarin", value_name = "BOOL")]
    pub anticoagulated: Option<bool>,
}

impl MeldNaArgs {
    /// Constructs a typed `MeldNaInput` directly when all required CLI flags are present.
    pub fn try_into_input(&self) -> Option<Result<MeldNaInput, StratifyError>> {
        let variant = MeldNaVariant::from(self.variant?);
        if variant == MeldNaVariant::MeldNa && self.sodium.is_none() {
            return None;
        }
        let (age, bili_raw, inr, cr_raw, dialysis, anticoagulated) = (
            self.age?,
            self.bilirubin.as_deref()?,
            self.inr?,
            self.creatinine.as_deref()?,
            self.dialysis?,
            self.anticoagulated?,
        );
        let bilirubin = match Bilirubin::parse_tagged(bili_raw) {
            Ok(v) => v,
            Err(err) => return Some(Err(err)),
        };
        let creatinine = match Creatinine::parse_tagged(cr_raw) {
            Ok(v) => v,
            Err(err) => return Some(Err(err)),
        };
        let sodium = match self.sodium.as_deref() {
            Some(raw) => match Sodium::parse_tagged(raw) {
                Ok(v) => Some(v),
                Err(err) => return Some(Err(err)),
            },
            None => None,
        };
        Some(Ok(MeldNaInput {
            variant,
            age,
            bilirubin,
            inr,
            creatinine,
            sodium,
            dialysis,
            anticoagulated,
        }))
    }

    pub fn to_payload(&self) -> Result<Value, StratifyError> {
        let mut map = Map::new();
        insert_opt(
            &mut map,
            "variant",
            self.variant.map(|v| json!(MeldNaVariant::from(v))),
        );
        insert_opt(&mut map, "age", self.age.map(|v| json!(v)));
        if let Some(raw) = &self.bilirubin {
            let parsed = Bilirubin::parse_tagged(raw)?;
            map.insert("bilirubin".to_string(), json!(parsed));
        }
        if let Some(inr) = self.inr {
            insert_finite_inr(&mut map, inr)?;
        }
        if let Some(raw) = &self.creatinine {
            let parsed = Creatinine::parse_tagged(raw)?;
            map.insert("creatinine".to_string(), json!(parsed));
        }
        if let Some(raw) = &self.sodium {
            let parsed = Sodium::parse_tagged(raw)?;
            map.insert("sodium".to_string(), json!(parsed));
        }
        insert_opt(&mut map, "dialysis", self.dialysis.map(|v| json!(v)));
        insert_opt(
            &mut map,
            "anticoagulated",
            self.anticoagulated.map(|v| json!(v)),
        );
        Ok(Value::Object(map))
    }
}

#[derive(Debug, Args)]
pub struct Meld3Args {
    /// Read JSON input from a file path or '-' for stdin (overrides individual flags).
    #[arg(long, value_name = "PATH|-")]
    pub input: Option<String>,

    /// Explicit MELD 3.0 model variant (`with-albumin` standard OPTN formula, or `without-albumin` Kim 2021 formula).
    #[arg(long, value_enum)]
    pub variant: Option<Meld3VariantArg>,

    /// Current patient age in years (12-120; under 12 refuses calculation and points to PELD).
    #[arg(long)]
    pub age: Option<u8>,

    /// Candidate age at waitlist registration in years (0-120, <= age; pass current age if not waitlisted; <18 uses fixed 7.33).
    #[arg(long, alias = "registration-age")]
    pub age_at_registration: Option<u8>,

    /// Biological sex (female adds +1.33 in with-albumin, +1.40 in without-albumin for adult registrants >=18).
    #[arg(long, value_enum)]
    pub sex: Option<SexArg>,

    /// Total serum bilirubin with explicit unit (e.g., 2.4mg/dL or 41.05umol/L; plausible 0-60 mg/dL).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub bilirubin: Option<String>,

    /// International Normalized Ratio (plausible 0.5-20.0; floored at 1.0).
    #[arg(long, allow_hyphen_values = true)]
    pub inr: Option<f64>,

    /// Serum creatinine with explicit unit (e.g., 1.8mg/dL or 159.1umol/L; plausible 0.01-40 mg/dL).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub creatinine: Option<String>,

    /// Serum sodium with explicit unit (e.g., 131mEq/L or 131mmol/L; plausible 100-200 mEq/L).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub sodium: Option<String>,

    /// Serum albumin with explicit unit (e.g., 2.8g/dL or 28g/L; plausible 0.5-9.9 g/dL; required for with-albumin).
    #[arg(long, value_name = "VAL+UNIT", allow_hyphen_values = true)]
    pub albumin: Option<String>,

    /// Dialysis >=2 times or CVVHD >=24h within 7 days prior to Cr draw (sets Cr=3.0 mg/dL). Required: true|false.
    #[arg(long, value_name = "BOOL")]
    pub dialysis: Option<bool>,

    /// On warfarin or systemic anticoagulant inflating INR (emits output flag, no silent math change). Required: true|false.
    #[arg(long, alias = "warfarin", value_name = "BOOL")]
    pub anticoagulated: Option<bool>,
}

impl Meld3Args {
    /// Constructs a typed `Meld3Input` directly when all required CLI flags are present.
    pub fn try_into_input(&self) -> Option<Result<Meld3Input, StratifyError>> {
        let variant = Meld3Variant::from(self.variant?);
        if variant == Meld3Variant::WithAlbumin && self.albumin.is_none() {
            return None;
        }
        let (
            age,
            age_at_registration,
            sex,
            bili_raw,
            inr,
            cr_raw,
            na_raw,
            dialysis,
            anticoagulated,
        ) = (
            self.age?,
            self.age_at_registration?,
            Sex::from(self.sex?),
            self.bilirubin.as_deref()?,
            self.inr?,
            self.creatinine.as_deref()?,
            self.sodium.as_deref()?,
            self.dialysis?,
            self.anticoagulated?,
        );
        let bilirubin = match Bilirubin::parse_tagged(bili_raw) {
            Ok(v) => v,
            Err(err) => return Some(Err(err)),
        };
        let creatinine = match Creatinine::parse_tagged(cr_raw) {
            Ok(v) => v,
            Err(err) => return Some(Err(err)),
        };
        let sodium = match Sodium::parse_tagged(na_raw) {
            Ok(v) => v,
            Err(err) => return Some(Err(err)),
        };
        let albumin = match self.albumin.as_deref() {
            Some(raw) => match Albumin::parse_tagged(raw) {
                Ok(v) => Some(v),
                Err(err) => return Some(Err(err)),
            },
            None => None,
        };
        Some(Ok(Meld3Input {
            variant,
            age,
            age_at_registration,
            sex,
            bilirubin,
            inr,
            creatinine,
            sodium,
            albumin,
            dialysis,
            anticoagulated,
        }))
    }

    pub fn to_payload(&self) -> Result<Value, StratifyError> {
        let mut map = Map::new();
        insert_opt(
            &mut map,
            "variant",
            self.variant.map(|v| json!(Meld3Variant::from(v))),
        );
        insert_opt(&mut map, "age", self.age.map(|v| json!(v)));
        insert_opt(
            &mut map,
            "age_at_registration",
            self.age_at_registration.map(|v| json!(v)),
        );
        insert_opt(&mut map, "sex", self.sex.map(|v| json!(Sex::from(v))));
        if let Some(raw) = &self.bilirubin {
            let parsed = Bilirubin::parse_tagged(raw)?;
            map.insert("bilirubin".to_string(), json!(parsed));
        }
        if let Some(inr) = self.inr {
            insert_finite_inr(&mut map, inr)?;
        }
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
        insert_opt(
            &mut map,
            "anticoagulated",
            self.anticoagulated.map(|v| json!(v)),
        );
        Ok(Value::Object(map))
    }
}

fn insert_opt(map: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(v) = value {
        map.insert(key.to_string(), v);
    }
}

fn insert_finite_inr(map: &mut Map<String, Value>, inr: f64) -> Result<(), StratifyError> {
    if !inr.is_finite() {
        return Err(StratifyError::invalid_input(
            "inr",
            inr.to_string(),
            "finite number between 0.5 and 20.0",
            "INR must be a finite number (NaN/Infinity rejected)",
        ));
    }
    map.insert("inr".to_string(), json!(inr));
    Ok(())
}
