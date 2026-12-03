mod cli;
mod mcp;
mod output;

use clap::Parser;
use cli::{Cli, Command};
use output::{
    OutputMode, format_compact, format_compact_select, format_score, format_score_list,
    format_select_line, is_compact_select, validate_select_fields,
};
use serde_json::Value;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::process::ExitCode;
use stratify_core::scores::{chadsvasc, heart, meld};
use stratify_core::{CompactScoreResult, ScoreResult, StratifyError, registry};

const EXIT_INVALID_INPUT: u8 = 2;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mode = OutputMode::from_flags(cli.json, cli.compact, cli.select);

    if cli.batch {
        return run_batch_command(cli.command, &mode);
    }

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
        Err(AppError::Io(msg)) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

enum AppError {
    Validation(StratifyError),
    Io(String),
}

fn run(command: Command, mode: &OutputMode) -> Result<String, AppError> {
    match command {
        Command::List => {
            format_score_list(registry::all_scores(), mode).map_err(AppError::Validation)
        }
        Command::Schema { score } => registry::input_schema_pretty_json(canonical_score_id(&score))
            .map(ToOwned::to_owned)
            .map_err(AppError::Validation),
        Command::ChadsVasc(args) => {
            if let Some(source) = args.input.as_deref() {
                run_score_from_source("chadsvasc", source, mode)
            } else if let Some(input) = args.try_into_input() {
                run_typed_score(
                    mode,
                    || chadsvasc::calculate_compact(&input),
                    || chadsvasc::calculate(&input),
                )
            } else {
                run_score_value("chadsvasc", args.to_payload(), mode)
            }
        }
        Command::Heart(args) => {
            if let Some(source) = args.input.as_deref() {
                run_score_from_source("heart", source, mode)
            } else if let Some(input) = args.try_into_input() {
                run_typed_score(
                    mode,
                    || heart::calculate_compact(&input),
                    || heart::calculate(&input),
                )
            } else {
                run_score_value("heart", args.to_payload(), mode)
            }
        }
        Command::MeldNa(args) => {
            if let Some(source) = args.input.as_deref() {
                run_score_from_source("meld-na", source, mode)
            } else if let Some(input_res) = args.try_into_input() {
                let input = input_res.map_err(AppError::Validation)?;
                run_typed_score(
                    mode,
                    || meld::calculate_meld_na_compact(&input),
                    || meld::calculate_meld_na(&input),
                )
            } else {
                let payload = args.to_payload().map_err(AppError::Validation)?;
                run_score_value("meld-na", payload, mode)
            }
        }
        Command::Meld3(args) => {
            if let Some(source) = args.input.as_deref() {
                run_score_from_source("meld3", source, mode)
            } else if let Some(input_res) = args.try_into_input() {
                let input = input_res.map_err(AppError::Validation)?;
                run_typed_score(
                    mode,
                    || meld::calculate_meld3_compact(&input),
                    || meld::calculate_meld3(&input),
                )
            } else {
                let payload = args.to_payload().map_err(AppError::Validation)?;
                run_score_value("meld3", payload, mode)
            }
        }
        Command::Mcp => unreachable!("MCP command is handled directly in main"),
    }
}

fn canonical_score_id(id: &str) -> &str {
    match id {
        "chadsva" => "chadsvasc",
        "meld" => "meld-na",
        "meld-3" => "meld3",
        other => other,
    }
}

fn run_typed_score(
    mode: &OutputMode,
    calc_compact: impl FnOnce() -> Result<CompactScoreResult, StratifyError>,
    calc_full: impl FnOnce() -> Result<ScoreResult, StratifyError>,
) -> Result<String, AppError> {
    match mode {
        OutputMode::Compact => {
            let compact = calc_compact().map_err(AppError::Validation)?;
            format_compact(&compact).map_err(AppError::Validation)
        }
        OutputMode::Select(fields) if is_compact_select(fields) => {
            let compact = calc_compact().map_err(AppError::Validation)?;
            format_compact_select(&compact, fields).map_err(AppError::Validation)
        }
        _ => {
            let full = calc_full().map_err(AppError::Validation)?;
            format_score(&full, mode).map_err(AppError::Validation)
        }
    }
}

fn run_score_from_source(
    score_id: &str,
    source: &str,
    mode: &OutputMode,
) -> Result<String, AppError> {
    let raw = read_input_source(source)?;
    match mode {
        OutputMode::Compact => {
            let compact = registry::calculate_compact_from_json_str(score_id, &raw)
                .map_err(AppError::Validation)?;
            format_compact(&compact).map_err(AppError::Validation)
        }
        OutputMode::Select(fields) if is_compact_select(fields) => {
            let compact = registry::calculate_compact_from_json_str(score_id, &raw)
                .map_err(AppError::Validation)?;
            format_compact_select(&compact, fields).map_err(AppError::Validation)
        }
        _ => {
            let result =
                registry::calculate_from_json_str(score_id, &raw).map_err(AppError::Validation)?;
            format_score(&result, mode).map_err(AppError::Validation)
        }
    }
}

fn run_score_value(score_id: &str, payload: Value, mode: &OutputMode) -> Result<String, AppError> {
    let result = registry::calculate_from_json(score_id, payload).map_err(AppError::Validation)?;
    format_score(&result, mode).map_err(AppError::Validation)
}

fn run_batch_command(command: Command, mode: &OutputMode) -> ExitCode {
    let (score_id, input_opt) = match command {
        Command::ChadsVasc(args) => ("chadsvasc", args.input),
        Command::Heart(args) => ("heart", args.input),
        Command::MeldNa(args) => ("meld-na", args.input),
        Command::Meld3(args) => ("meld3", args.input),
        _ => {
            let err = StratifyError::invalid_input(
                "batch",
                "<command>",
                "score subcommand (chadsvasc, heart, meld-na, meld3) with --input <PATH|->",
                "--batch is only supported on score subcommands",
            );
            emit_error(&err, true);
            return ExitCode::from(EXIT_INVALID_INPUT);
        }
    };

    let Some(source) = input_opt else {
        let err = StratifyError::invalid_input(
            "input",
            "<missing>",
            "--input - or --input <PATH>",
            "--batch requires --input '-' (stdin) or a file path containing NDJSON records",
        );
        emit_error(&err, true);
        return ExitCode::from(EXIT_INVALID_INPUT);
    };

    if let OutputMode::Select(fields) = mode
        && let Err(err) = validate_select_fields(fields)
    {
        emit_error(&err, true);
        return ExitCode::from(EXIT_INVALID_INPUT);
    }

    let stdout = io::stdout();
    let mut writer = BufWriter::with_capacity(64 * 1024, stdout.lock());
    let result = if source == "-" {
        let stdin = io::stdin();
        stream_ndjson(score_id, stdin.lock(), &mut writer, mode)
    } else {
        match File::open(&source) {
            Ok(file) => stream_ndjson(
                score_id,
                BufReader::with_capacity(64 * 1024, file),
                &mut writer,
                mode,
            ),
            Err(err) => {
                eprintln!("error: failed to open '{source}': {err}");
                return ExitCode::FAILURE;
            }
        }
    };

    match result {
        Ok(had_validation_error) => {
            if let Err(err) = writer.flush() {
                eprintln!("error: failed to flush stdout: {err}");
                return ExitCode::FAILURE;
            }
            if had_validation_error {
                ExitCode::from(EXIT_INVALID_INPUT)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn stream_ndjson<R: BufRead, W: Write>(
    score_id: &str,
    mut reader: R,
    writer: &mut W,
    mode: &OutputMode,
) -> io::Result<bool> {
    let mut line = String::with_capacity(512);
    let mut had_validation_error = false;
    let compact_select = matches!(mode, OutputMode::Select(fields) if is_compact_select(fields));

    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        match mode {
            OutputMode::Compact => {
                match registry::calculate_compact_from_json_str(score_id, trimmed) {
                    Ok(res) => write_json_line(writer, &res)?,
                    Err(err) => {
                        had_validation_error = true;
                        write_json_line(writer, &err)?;
                    }
                }
            }
            OutputMode::Select(fields) if compact_select => {
                match registry::calculate_compact_from_json_str(score_id, trimmed)
                    .and_then(|res| format_select_line(&res, fields))
                {
                    Ok(projected) => {
                        writer.write_all(projected.as_bytes())?;
                        writer.write_all(b"\n")?;
                    }
                    Err(err) => {
                        had_validation_error = true;
                        write_json_line(writer, &err)?;
                    }
                }
            }
            OutputMode::Select(fields) => {
                match registry::calculate_from_json_str(score_id, trimmed)
                    .and_then(|res| format_select_line(&res, fields))
                {
                    Ok(projected) => {
                        writer.write_all(projected.as_bytes())?;
                        writer.write_all(b"\n")?;
                    }
                    Err(err) => {
                        had_validation_error = true;
                        write_json_line(writer, &err)?;
                    }
                }
            }
            OutputMode::Human | OutputMode::Json => {
                match registry::calculate_from_json_str(score_id, trimmed) {
                    Ok(res) => write_json_line(writer, &res)?,
                    Err(err) => {
                        had_validation_error = true;
                        write_json_line(writer, &err)?;
                    }
                }
            }
        }
    }

    Ok(had_validation_error)
}

fn write_json_line<W: Write, T: serde::Serialize>(writer: &mut W, value: &T) -> io::Result<()> {
    serde_json::to_writer(&mut *writer, value)
        .map_err(|e| io::Error::other(format!("failed to serialize batch output: {e}")))?;
    writer.write_all(b"\n")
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
