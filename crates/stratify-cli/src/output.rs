use serde::Serialize;
use serde_json::{Map, Value};
use std::fmt::Write as _;
use stratify_core::{CompactScoreResult, ScoreInfo, ScoreResult, StratifyError};

/// Canonical top-level fields of `ScoreResult` accepted by `--select`, including
/// optional/omitted-when-empty fields (`variant`, `raw_score`, `notes`).
const SELECTABLE_SCORE_FIELDS: &[&str] = &[
    "score_id",
    "score_name",
    "formula_version",
    "variant",
    "score",
    "raw_score",
    "score_range",
    "risk_tier",
    "risk_estimate",
    "interpretation",
    "breakdown",
    "flags",
    "notes",
    "citations",
    "disclaimer",
];

/// Fields available on `CompactScoreResult` (eligible for the zero-breakdown compact fast path).
const COMPACT_SCORE_FIELDS: &[&str] = &[
    "score_id",
    "variant",
    "score",
    "score_range",
    "risk_tier",
    "risk_estimate",
    "interpretation",
    "flags",
    "formula_version",
    "disclaimer",
];

/// Returns true when every requested `--select` field is available on `CompactScoreResult`.
pub fn is_compact_select(fields: &[String]) -> bool {
    !fields.is_empty()
        && fields
            .iter()
            .all(|f| COMPACT_SCORE_FIELDS.contains(&f.trim()))
}

/// Validates every requested `--select` field name against the canonical `ScoreResult` contract.
pub fn validate_select_fields(fields: &[String]) -> Result<(), StratifyError> {
    for field in fields {
        let key = field.trim();
        if !SELECTABLE_SCORE_FIELDS.contains(&key) {
            return Err(StratifyError::invalid_input(
                "select",
                key,
                format!("one of: {}", SELECTABLE_SCORE_FIELDS.join(", ")),
                format!("unknown output field '{key}'"),
            ));
        }
    }
    Ok(())
}

/// Output mode resolved from global CLI flags.
#[derive(Debug, Clone)]
pub enum OutputMode {
    Human,
    Json,
    Compact,
    Select(Vec<String>),
}

impl OutputMode {
    pub fn from_flags(json: bool, compact: bool, select: Vec<String>) -> Self {
        if !select.is_empty() {
            Self::Select(select)
        } else if compact {
            Self::Compact
        } else if json {
            Self::Json
        } else {
            Self::Human
        }
    }

    pub const fn is_machine_readable(&self) -> bool {
        !matches!(self, Self::Human)
    }
}

/// Formats a `CompactScoreResult` as pretty-printed JSON (`--compact`).
pub fn format_compact(result: &CompactScoreResult) -> Result<String, StratifyError> {
    serialize_pretty(result)
}

/// Formats a projected subset of top-level `CompactScoreResult` fields as pretty-printed JSON.
pub fn format_compact_select(
    result: &CompactScoreResult,
    fields: &[String],
) -> Result<String, StratifyError> {
    let projected = project_fields(result, fields)?;
    serialize_pretty(&Value::Object(projected))
}

/// Formats a projected subset of top-level fields as compact single-line JSON (used in `--batch --select`).
pub fn format_select_line<T: Serialize>(
    result: &T,
    fields: &[String],
) -> Result<String, StratifyError> {
    let projected = project_fields(result, fields)?;
    serde_json::to_string(&Value::Object(projected)).map_err(|e| {
        StratifyError::invalid_input("output", "<result>", "valid JSON", e.to_string())
    })
}

/// Formats a `ScoreResult` according to the requested output mode.
pub fn format_score(result: &ScoreResult, mode: &OutputMode) -> Result<String, StratifyError> {
    match mode {
        OutputMode::Human => Ok(format_human(result)),
        OutputMode::Json => serialize_pretty(result),
        OutputMode::Compact => serialize_pretty(&result.to_compact()),
        OutputMode::Select(fields) => format_select(result, fields),
    }
}

/// Formats the catalog of available scores for `stratify list`.
pub fn format_score_list(scores: &[ScoreInfo], mode: &OutputMode) -> Result<String, StratifyError> {
    if matches!(mode, OutputMode::Select(_)) {
        return Err(StratifyError::invalid_input(
            "select",
            "<fields>",
            "--json or --compact (or no output flags)",
            "--select is only supported on score calculation subcommands, not 'list'",
        ));
    }
    if mode.is_machine_readable() {
        return serialize_pretty(&scores);
    }

    let mut out = String::new();
    let _ = writeln!(out, "Available clinical risk stratification scores:\n");
    for s in scores {
        let _ = writeln!(out, "  {:10}  {} ({})", s.id, s.name, s.formula_version);
        let _ = writeln!(out, "              {}", s.summary);
        if !s.variants.is_empty() {
            let _ = writeln!(out, "              Variants: {}", s.variants.join(", "));
        }
        let _ = writeln!(out, "              Units: {}\n", s.units_note);
    }
    let _ = write!(
        out,
        "Run `stratify <score> --help` or `stratify schema <score>` for exact parameters."
    );
    Ok(out)
}

fn serialize_pretty<T: Serialize>(value: &T) -> Result<String, StratifyError> {
    serde_json::to_string_pretty(value).map_err(|e| {
        StratifyError::invalid_input("output", "<result>", "valid JSON", e.to_string())
    })
}

fn format_select(result: &ScoreResult, fields: &[String]) -> Result<String, StratifyError> {
    let projected = project_fields(result, fields)?;
    serialize_pretty(&Value::Object(projected))
}

fn project_fields<T: Serialize>(
    result: &T,
    fields: &[String],
) -> Result<Map<String, Value>, StratifyError> {
    validate_select_fields(fields)?;

    let full = serde_json::to_value(result).map_err(|e| {
        StratifyError::invalid_input("output", "<result>", "valid JSON", e.to_string())
    })?;
    let Some(obj) = full.as_object() else {
        return Err(StratifyError::invalid_input(
            "select",
            fields.join(","),
            "top-level ScoreResult field names",
            "result could not be projected as an object",
        ));
    };

    let mut projected = Map::new();
    for field in fields {
        let key = field.trim();
        if let Some(val) = obj.get(key) {
            projected.insert(key.to_string(), val.clone());
        } else if matches!(key, "variant" | "raw_score") {
            projected.insert(key.to_string(), Value::Null);
        } else if key == "notes" {
            projected.insert(key.to_string(), Value::Array(Vec::new()));
        }
    }

    Ok(projected)
}

fn format_human(result: &ScoreResult) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{} ({}): {} / {} [{}]",
        result.score_name,
        result.formula_version,
        format_number(result.score),
        format_number(result.score_range.max),
        result.risk_tier,
    );
    if let Some(variant) = &result.variant {
        let _ = writeln!(out, "Variant:        {variant}");
    }
    if let Some(raw) = result.raw_score {
        let _ = writeln!(out, "Raw score:      {raw:.2}");
    }
    let _ = writeln!(out, "Risk estimate:  {}", result.risk_estimate);
    let _ = writeln!(out, "Interpretation: {}", result.interpretation);

    if !result.flags.is_empty() {
        let _ = writeln!(out, "\nFlags:");
        for flag in &result.flags {
            let _ = writeln!(out, "  ! {flag}");
        }
    }

    if !result.breakdown.is_empty() {
        let _ = writeln!(out, "\nBreakdown:");
        for item in &result.breakdown {
            let effective = item
                .effective_value
                .as_ref()
                .map_or_else(String::new, |eff| format!(" -> {eff}"));
            let note = item
                .note
                .as_ref()
                .map_or_else(String::new, |n| format!(" ({n})"));
            let _ = writeln!(
                out,
                "  - {}: {}{} => {:+.2}{}",
                item.name, item.input, effective, item.contribution, note
            );
        }
    }

    if !result.notes.is_empty() {
        let _ = writeln!(out, "\nNotes:");
        for note in &result.notes {
            let _ = writeln!(out, "  - {note}");
        }
    }

    if !result.citations.is_empty() {
        let _ = writeln!(out, "\nReferences:");
        for cite in result.citations.iter() {
            let pmid = cite
                .pmid
                .as_ref()
                .map_or_else(String::new, |p| format!(" [PMID: {p}]"));
            let _ = writeln!(
                out,
                "  - {} ({}). {}. {}{}",
                cite.authors, cite.year, cite.title, cite.journal, pmid
            );
        }
    }

    let _ = write!(out, "\nDisclaimer: {}", result.disclaimer);
    out
}

fn format_number(n: f64) -> String {
    if (n - n.round()).abs() < 1e-9 {
        format!("{n:.0}")
    } else {
        format!("{n:.2}")
    }
}
