mod cli;
mod mcp;
mod output;

use clap::Parser;
use cli::{Cli, Command};
use output::{OutputMode, format_score, format_score_list};
use std::fs;
use std::io::{self, Read};
use std::process::ExitCode;
use stratify_core::StratifyError;
use stratify_core::registry;
use stratify_core::scores::{chadsvasc, heart, meld};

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
    let reader = |source: &str| read_input_source(source);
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
            let input = args.into_input(&reader, &AppError::InputParse)?;
            let result = chadsvasc::calculate(&input).map_err(AppError::Validation)?;
            format_score(&result, mode).map_err(AppError::Validation)
        }
        Command::Heart(args) => {
            let input = args.into_input(&reader, &AppError::InputParse)?;
            let result = heart::calculate(&input).map_err(AppError::Validation)?;
            format_score(&result, mode).map_err(AppError::Validation)
        }
        Command::MeldNa(args) => {
            let input = args.into_input(&reader, &AppError::InputParse)?;
            let result = meld::calculate_meld_na(&input).map_err(AppError::Validation)?;
            format_score(&result, mode).map_err(AppError::Validation)
        }
        Command::Meld3(args) => {
            let input = args.into_input(&reader, &AppError::InputParse)?;
            let result = meld::calculate_meld3(&input).map_err(AppError::Validation)?;
            format_score(&result, mode).map_err(AppError::Validation)
        }
        Command::Mcp => unreachable!("MCP command is handled directly in main"),
    }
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
    } else {
        eprintln!("error: {err}");
    }
}
