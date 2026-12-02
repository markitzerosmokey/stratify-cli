#![deny(clippy::print_stdout, clippy::print_stderr, clippy::dbg_macro)]

pub mod error;
pub mod registry;
pub mod scores;
pub mod types;
pub mod units;

pub use error::{FieldViolation, MissingFieldSpec, StratifyError};
pub use registry::ScoreInfo;
pub use scores::chadsvasc::ChadsVascVariant;
pub use scores::heart::HeartVariant;
pub use scores::meld::{Meld3Variant, MeldNaVariant};
pub use types::{
    CLINICAL_DISCLAIMER, Citation, CompactScoreResult, ComponentBreakdown, RiskTier, ScoreRange,
    ScoreResult, Sex,
};
pub use units::{
    Albumin, AlbuminUnit, Bilirubin, BilirubinUnit, Creatinine, CreatinineUnit, Sodium, SodiumUnit,
};
