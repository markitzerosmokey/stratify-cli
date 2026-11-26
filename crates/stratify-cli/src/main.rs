mod cli;
mod mcp;
mod output;

use clap::Parser;
use cli::{Cli, Command};
use output::{OutputMode, format_score, format_score_list};
use serde_json::Value;
use std::fs;
use std::io::{self, Read};
use std::process::ExitCode;
use stratify_core::StratifyError;
use stratify_core::registry;

const EXIT_INVALID_INPUT: u8 = 2;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mode = OutputMode::from_flags(cli.json, cli.compact, cli.select);

    if matches!(cli.command, Command::Mcp) {
        return match mcp::run_stdio() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("mcp error: {err}");
                ExitCode::FAILURE
            }
        };
    }

    match run(cli.command, &mode) {
        Ok(rendered) => {
            println!("{rendered}");
            ExitCode::SUCCESS
        }
        Err(AppError::Validation(err)) => {
            emit_error(&err, mode.is_machine_readable());
            ExitCode::from(EXIT_INVALID_INPUT)
        }
        Err(AppError::InputParse(msg)) => {
            let err = StratifyError::invalid_input("input", "<payload>", "valid JSON", msg);
            emit_error(&err, mode.is_machine_readable());
            ExitCode::from(EXIT_INVALID_INPUT)
        }
        Err(AppError::Io(msg)) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

enum AppError {
    Validation(StratifyError),
    InputParse(String),
    Io(String),
}

fn run(command: Command, mode: &OutputMode) -> Result<String, AppError> {
    match command {
        Command::List => {
            format_score_list(registry::all_scores(), mode).map_err(AppError::Validation)
        }
        Command::Schema { score } => {
            let schema = registry::input_schema(&score).map_err(AppError::Validation)?;
            serde_json::to_string_pretty(&schema)
                .map_err(|e| AppError::Io(format!("failed to serialize schema: {e}")))
        }
        Command::ChadsVasc(args) => {
            let payload = resolve_payload(args.input.as_deref(), || Ok(args.to_payload()))?;
            run_score("chadsvasc", payload, mode)
        }
        Command::Heart(args) => {
            let payload = resolve_payload(args.input.as_deref(), || Ok(args.to_payload()))?;
            run_score("heart", payload, mode)
        }
        Command::MeldNa(args) => {
            let payload = resolve_payload(args.input.as_deref(), || args.to_payload())?;
            run_score("meld-na", payload, mode)
        }
        Command::Meld3(args) => {
            let payload = resolve_payload(args.input.as_deref(), || args.to_payload())?;
            run_score("meld3", payload, mode)
        }
        Command::Mcp => unreachable!("MCP command is handled directly in main"),
    }
}

fn resolve_payload(
    input_source: Option<&str>,
    from_flags: impl FnOnce() -> Result<Value, StratifyError>,
) -> Result<Value, AppError> {
    if let Some(source) = input_source {
        let raw = read_input_source(source)?;
        serde_json::from_str::<Value>(&raw).map_err(|e| AppError::InputParse(e.to_string()))
    } else {
        from_flags().map_err(AppError::Validation)
    }
}

fn run_score(score_id: &str, payload: Value, mode: &OutputMode) -> Result<String, AppError> {
    let result = registry::calculate_from_json(score_id, payload).map_err(AppError::Validation)?;
    format_score(&result, mode).map_err(AppError::Validation)
}

fn read_input_source(source: &str) -> Result<String, AppError> {
    if source == "-" {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| AppError::Io(format!("failed to read stdin: {e}")))?;
        Ok(buf)
    } else {
        fs::read_to_string(source)
            .map_err(|e| AppError::Io(format!("failed to read '{source}': {e}")))
    }
}

fn emit_error(err: &StratifyError, json_mode: bool) {
    if json_mode {
        match serde_json::to_string_pretty(err) {
            Ok(json) => eprintln!("{json}"),
            Err(_) => eprintln!("error: {err}"),
        }
        return;
    }

    match err {
        StratifyError::MissingFields {
            score_id, missing, ..
        } => {
            eprintln!(
                "error: missing required clinical fields for '{score_id}' (values are never defaulted):"
            );
            for item in missing {
                eprintln!("  - {}: {}", item.field, item.expected);
            }
        }
        StratifyError::ImplausibleInput {
            score_id,
            violations,
            ..
        } => {
            eprintln!(
                "error: implausible or out-of-range clinical input for '{score_id}' (rejected before calculation):"
            );
            for v in violations {
                eprintln!(
                    "  - {} = {}: {} (expected: {})",
                    v.field, v.value, v.message, v.expected
                );
            }
        }
        _ => eprintln!("error: {err}"),
    }
}
