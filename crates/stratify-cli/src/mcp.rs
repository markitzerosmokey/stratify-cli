use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::sync::OnceLock;
use stratify_core::registry;

const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";
const SERVER_INSTRUCTIONS: &str = "Deterministic internal medicine risk stratification calculators (CHA2DS2-VASc/CHA2DS2-VA, HEART, MELD-Na/MELD, MELD 3.0). Every call requires an explicit model variant and explicit unit-tagged lab inputs ({ value, unit }, e.g., mg/dL or umol/L, g/dL or g/L, mEq/L or mmol/L), converted internally to canonical US units before plausibility validation and clamping. Clinical fields are NEVER defaulted: if any required field is missing from the patient record, ask the clinician rather than guessing false or zero. Always surface returned clinical flags alongside the score, formula version, and clinical disclaimer.";

#[derive(Deserialize)]
struct RpcRequest<'a> {
    #[serde(borrow)]
    id: Option<&'a RawValue>,
    method: Option<&'a str>,
    #[serde(borrow)]
    params: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct InitializeParams<'a> {
    #[serde(rename = "protocolVersion")]
    protocol_version: Option<&'a str>,
}

#[derive(Deserialize)]
struct ToolCallParams<'a> {
    name: Option<&'a str>,
    #[serde(borrow)]
    arguments: Option<&'a RawValue>,
}

#[derive(Serialize)]
struct ToolTextContent<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    text: &'a str,
}

#[derive(Serialize)]
struct ToolCallResult<'a> {
    content: [ToolTextContent<'a>; 1],
    #[serde(rename = "isError")]
    is_error: bool,
}

/// Runs the synchronous newline-delimited JSON-RPC 2.0 MCP server on stdin/stdout.
pub fn run_stdio() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve(stdin.lock(), stdout.lock())
}

/// Processes JSON-RPC 2.0 MCP messages from `reader` and writes responses to `writer`.
///
/// Split from `run_stdio` so the entire MCP protocol can be tested deterministically
/// in memory without spawning subprocesses or async runtimes.
pub fn serve<R: BufRead, W: Write>(mut reader: R, mut writer: W) -> io::Result<()> {
    let mut line = String::with_capacity(1024);
    let mut out_buf = Vec::with_capacity(4096);
    let mut text_buf = Vec::with_capacity(2048);

    loop {
        line.clear();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        out_buf.clear();
        let wrote = match serde_json::from_str::<RpcRequest<'_>>(trimmed) {
            Ok(req) => handle_request(&req, &mut out_buf, &mut text_buf),
            Err(err) => {
                write_rpc_error(&mut out_buf, "null", -32700, &format!("Parse error: {err}"));
                true
            }
        };

        if wrote {
            out_buf.push(b'\n');
            writer.write_all(&out_buf)?;
            writer.flush()?;
        }
    }
    Ok(())
}

fn handle_request(req: &RpcRequest<'_>, out_buf: &mut Vec<u8>, text_buf: &mut Vec<u8>) -> bool {
    let Some(method) = req.method else {
        // Ignore malformed notifications; return Invalid Request if id is present.
        if let Some(req_id) = req.id {
            write_rpc_error(
                out_buf,
                req_id.get(),
                -32600,
                "Invalid Request: missing 'method'",
            );
            return true;
        }
        return false;
    };

    // JSON-RPC notifications have no `id` and must not receive a response.
    let Some(req_id) = req.id else {
        return false;
    };
    let id_raw = req_id.get();

    match method {
        "initialize" => write_initialize(out_buf, id_raw, req.params),
        "ping" => write_rpc_raw_result(out_buf, id_raw, "{}"),
        "tools/list" => write_rpc_raw_result(out_buf, id_raw, cached_tools_list_result()),
        "tools/call" => write_tools_call(out_buf, text_buf, id_raw, req.params),
        _ => write_rpc_error(
            out_buf,
            id_raw,
            -32601,
            &format!("Method not found: {method}"),
        ),
    }
    true
}

fn write_initialize(out_buf: &mut Vec<u8>, id_raw: &str, params: Option<&RawValue>) {
    let requested = params
        .and_then(|p| serde_json::from_str::<InitializeParams<'_>>(p.get()).ok())
        .and_then(|p| p.protocol_version)
        .unwrap_or(DEFAULT_PROTOCOL_VERSION);

    let negotiated = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        DEFAULT_PROTOCOL_VERSION
    };

    let result = json!({
        "protocolVersion": negotiated,
        "capabilities": {
            "tools": {}
        },
        "serverInfo": {
            "name": "stratify",
            "version": env!("CARGO_PKG_VERSION")
        },
        "instructions": SERVER_INSTRUCTIONS
    });
    write_rpc_serialized_result(out_buf, id_raw, &result);
}

fn cached_tools_list_result() -> &'static str {
    static TOOLS_LIST_JSON: OnceLock<String> = OnceLock::new();
    TOOLS_LIST_JSON
        .get_or_init(|| {
            let mut tools = vec![json!({
                "name": "list_scores",
                "description": "List all available internal medicine risk stratification scores, their variants, formula versions, and supported US/SI laboratory unit tags.",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                },
                "annotations": read_only_annotations()
            })];

            for info in registry::all_scores() {
                let schema = registry::input_schema_ref(info.id).map_or_else(
                    |_| {
                        json!({
                            "type": "object",
                            "properties": {}
                        })
                    },
                    Clone::clone,
                );
                tools.push(json!({
                    "name": tool_name_for(info.id),
                    "description": format!("{} ({}). {} {}", info.name, info.formula_version, info.summary, info.units_note),
                    "inputSchema": schema,
                    "annotations": read_only_annotations()
                }));
            }

            serde_json::to_string(&json!({ "tools": tools }))
                .unwrap_or_else(|_| "{\"tools\":[]}".to_string())
        })
        .as_str()
}

fn cached_list_scores_tool_result() -> &'static str {
    static LIST_SCORES_JSON: OnceLock<String> = OnceLock::new();
    LIST_SCORES_JSON
        .get_or_init(|| {
            let payload = serde_json::to_string_pretty(registry::all_scores())
                .unwrap_or_else(|_| "[]".to_string());
            let result = ToolCallResult {
                content: [ToolTextContent {
                    kind: "text",
                    text: &payload,
                }],
                is_error: false,
            };
            serde_json::to_string(&result).unwrap_or_else(|_| {
                "{\"content\":[{\"type\":\"text\",\"text\":\"[]\"}],\"isError\":false}".to_string()
            })
        })
        .as_str()
}

fn write_tools_call(
    out_buf: &mut Vec<u8>,
    text_buf: &mut Vec<u8>,
    id_raw: &str,
    params: Option<&RawValue>,
) {
    let Some(parsed) =
        params.and_then(|p| serde_json::from_str::<ToolCallParams<'_>>(p.get()).ok())
    else {
        write_rpc_error(
            out_buf,
            id_raw,
            -32602,
            "Invalid params: missing tool 'name'",
        );
        return;
    };
    let Some(name) = parsed.name else {
        write_rpc_error(
            out_buf,
            id_raw,
            -32602,
            "Invalid params: missing tool 'name'",
        );
        return;
    };

    if name == "list_scores" {
        write_rpc_raw_result(out_buf, id_raw, cached_list_scores_tool_result());
        return;
    }

    let Some(score_id_str) = score_id_from_tool_static(name) else {
        write_rpc_error(out_buf, id_raw, -32602, &format!("Unknown tool: {name}"));
        return;
    };

    let args_raw = match parsed.arguments.map(RawValue::get) {
        None | Some("null") => "{}",
        Some(raw) => raw,
    };

    match registry::calculate_from_json_str(score_id_str, args_raw) {
        Ok(result) => {
            text_buf.clear();
            let text_ok = serde_json::to_writer(&mut *text_buf, &result).is_ok();
            let text_str = if text_ok {
                std::str::from_utf8(text_buf).unwrap_or("{}")
            } else {
                "{}"
            };
            let envelope = ToolCallResult {
                content: [ToolTextContent {
                    kind: "text",
                    text: text_str,
                }],
                is_error: false,
            };
            write_rpc_serialized_result(out_buf, id_raw, &envelope);
        }
        Err(err) => {
            let text = serde_json::to_string_pretty(&err).unwrap_or_else(|_| err.to_string());
            let envelope = ToolCallResult {
                content: [ToolTextContent {
                    kind: "text",
                    text: &text,
                }],
                is_error: true,
            };
            write_rpc_serialized_result(out_buf, id_raw, &envelope);
        }
    }
}

fn score_id_from_tool_static(tool_name: &str) -> Option<&'static str> {
    match tool_name {
        "calculate_chadsvasc" => Some("chadsvasc"),
        "calculate_heart" => Some("heart"),
        "calculate_meld_na" => Some("meld-na"),
        "calculate_meld3" => Some("meld3"),
        _ => None,
    }
}

fn tool_name_for(score_id: &str) -> String {
    format!("calculate_{}", score_id.replace('-', "_"))
}

fn read_only_annotations() -> Value {
    json!({
        "readOnlyHint": true,
        "destructiveHint": false,
        "idempotentHint": true,
        "openWorldHint": false
    })
}

fn write_rpc_raw_result(out_buf: &mut Vec<u8>, id_raw: &str, result_json: &str) {
    out_buf.extend_from_slice(br#"{"jsonrpc":"2.0","id":"#);
    out_buf.extend_from_slice(id_raw.as_bytes());
    out_buf.extend_from_slice(br#","result":"#);
    out_buf.extend_from_slice(result_json.as_bytes());
    out_buf.push(b'}');
}

fn write_rpc_serialized_result<T: Serialize>(out_buf: &mut Vec<u8>, id_raw: &str, result: &T) {
    out_buf.extend_from_slice(br#"{"jsonrpc":"2.0","id":"#);
    out_buf.extend_from_slice(id_raw.as_bytes());
    out_buf.extend_from_slice(br#","result":"#);
    if serde_json::to_writer(&mut *out_buf, result).is_err() {
        out_buf.extend_from_slice(b"null");
    }
    out_buf.push(b'}');
}

fn write_rpc_error(out_buf: &mut Vec<u8>, id_raw: &str, code: i32, message: &str) {
    #[derive(Serialize)]
    struct RpcErrorBody<'a> {
        code: i32,
        message: &'a str,
    }

    out_buf.extend_from_slice(br#"{"jsonrpc":"2.0","id":"#);
    out_buf.extend_from_slice(id_raw.as_bytes());
    out_buf.extend_from_slice(br#","error":"#);
    let body = RpcErrorBody { code, message };
    if serde_json::to_writer(&mut *out_buf, &body).is_err() {
        out_buf.extend_from_slice(br#"{"code":-32603,"message":"internal serialization error"}"#);
    }
    out_buf.push(b'}');
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn run_session(requests: &[&str]) -> Vec<Value> {
        let input = requests.join("\n") + "\n";
        let mut output = Vec::new();
        serve(Cursor::new(input), &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .collect()
    }

    #[test]
    fn mcp_lifecycle_list_and_call_meld3() {
        let responses = run_session(&[
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"calculate_meld3","arguments":{"variant":"with_albumin","age":54,"age_at_registration":54,"sex":"female","bilirubin":{"value":2.4,"unit":"mg/dL"},"inr":1.6,"creatinine":{"value":1.8,"unit":"mg/dL"},"sodium":{"value":131.0,"unit":"mEq/L"},"albumin":{"value":2.8,"unit":"g/dL"},"dialysis":false,"anticoagulated":false}}}"#,
        ]);

        // Notification produces no response, so 3 responses for 4 messages.
        assert_eq!(responses.len(), 3);

        // 1. initialize
        assert_eq!(responses[0]["id"], 1);
        assert_eq!(responses[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(responses[0]["result"]["serverInfo"]["name"], "stratify");

        // 2. tools/list
        let tools = responses[1]["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 5);
        for tool in tools {
            assert_eq!(tool["annotations"]["readOnlyHint"], true);
            assert_eq!(tool["annotations"]["destructiveHint"], false);
        }

        // 3. tools/call calculate_meld3
        assert_eq!(responses[2]["result"]["isError"], false);
        let text = responses[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        let score_json: Value = serde_json::from_str(text).unwrap();
        assert_eq!(score_json["score"], 26.0);
        assert_eq!(score_json["risk_tier"], "high");
    }

    #[test]
    fn mcp_validation_error_returns_is_error_true_with_structured_hint() {
        let responses = run_session(&[
            r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"calculate_chadsvasc","arguments":{"variant":"chadsvasc","age":10,"sex":"male","chf":false,"hypertension":false,"diabetes":false,"stroke_tia_thromboembolism":false,"vascular_disease":false,"valvular_af":false,"hcm_or_amyloidosis":false}}}"#,
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"calculate_chadsvasc","arguments":{"variant":"chadsvasc","age":72,"sex":"female"}}}"#,
            r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"calculate_chadsvasc","arguments":{"variant":"chadsva","age":72,"chf":false,"hypertension":true,"diabetes":true,"stroke_tia_thromboembolism":false,"vascular_disease":false,"valvular_af":false,"hcm_or_amyloidosis":false}}}"#,
        ]);

        assert_eq!(responses.len(), 3);
        assert_eq!(responses[0]["result"]["isError"], true);
        let text0 = responses[0]["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        assert!(text0.contains("\"field\": \"age\""));

        // Omitting booleans must hard-stop with missing_fields, never default to false.
        assert_eq!(responses[1]["result"]["isError"], true);
        let text1 = responses[1]["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        let err1: Value = serde_json::from_str(text1).unwrap();
        assert_eq!(err1["code"], "missing_fields");
        assert_eq!(err1["missing"].as_array().unwrap().len(), 7);

        // 2024 ESC `chadsva` variant succeeds without `sex` on 0-8 scale.
        assert_eq!(responses[2]["result"]["isError"], false);
        let text2 = responses[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap();
        let ok2: Value = serde_json::from_str(text2).unwrap();
        assert_eq!(ok2["variant"], "chadsva");
        assert_eq!(ok2["score"], 3.0);
        assert_eq!(ok2["score_range"]["max"], 8.0);
    }

    #[test]
    fn mcp_rejects_unregistered_tool_names_and_handles_null_arguments() {
        for info in registry::all_scores() {
            assert_eq!(
                score_id_from_tool_static(&tool_name_for(info.id)),
                Some(info.id),
                "MCP tool lookup out of sync for score '{}'",
                info.id
            );
        }

        let responses = run_session(&[
            // Bare score ID without `calculate_` prefix must NOT be accepted as a tool name.
            r#"{"jsonrpc":"2.0","id":20,"method":"tools/call","params":{"name":"meld3","arguments":{}}}"#,
            // Unknown tool returns JSON-RPC -32602 without mutating its name.
            r#"{"jsonrpc":"2.0","id":21,"method":"tools/call","params":{"name":"unknown_tool","arguments":{}}}"#,
            // Explicit `"arguments": null` behaves identically to omitted arguments (`missing_fields`).
            r#"{"jsonrpc":"2.0","id":22,"method":"tools/call","params":{"name":"calculate_heart","arguments":null}}"#,
        ]);

        assert_eq!(responses.len(), 3);
        assert_eq!(responses[0]["error"]["code"], -32602);
        assert!(
            responses[0]["error"]["message"]
                .as_str()
                .unwrap()
                .contains("meld3")
        );
        assert_eq!(responses[1]["error"]["code"], -32602);
        assert!(
            responses[1]["error"]["message"]
                .as_str()
                .unwrap()
                .contains("unknown_tool")
        );
        assert_eq!(responses[2]["result"]["isError"], true);
        let err2: Value = serde_json::from_str(
            responses[2]["result"]["content"][0]["text"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(err2["code"], "missing_fields");
    }
}
