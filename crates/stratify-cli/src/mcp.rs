use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use stratify_core::registry;

const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";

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
pub fn serve<R: BufRead, W: Write>(reader: R, mut writer: W) -> io::Result<()> {
    for line in reader.lines() {
        let raw = line?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Value>(trimmed) {
            Ok(msg) => handle_message(&msg),
            Err(err) => Some(jsonrpc_error(
                &Value::Null,
                -32700,
                &format!("Parse error: {err}"),
            )),
        };

        if let Some(resp) = response {
            serde_json::to_writer(&mut writer, &resp)
                .map_err(|e| io::Error::other(format!("failed to serialize MCP response: {e}")))?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(())
}

fn handle_message(msg: &Value) -> Option<Value> {
    let id = msg.get("id");
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        // Ignore malformed notifications; return Invalid Request if id is present.
        return id.map(|req_id| jsonrpc_error(req_id, -32600, "Invalid Request: missing 'method'"));
    };

    // JSON-RPC notifications have no `id` and must not receive a response.
    let req_id = id?;

    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    match method {
        "initialize" => Some(handle_initialize(req_id, &params)),
        "ping" => Some(jsonrpc_result(req_id, &json!({}))),
        "tools/list" => Some(handle_tools_list(req_id)),
        "tools/call" => Some(handle_tools_call(req_id, &params)),
        _ => Some(jsonrpc_error(
            req_id,
            -32601,
            &format!("Method not found: {method}"),
        )),
    }
}

fn handle_initialize(id: &Value, params: &Value) -> Value {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_PROTOCOL_VERSION);

    let negotiated = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
        requested
    } else {
        DEFAULT_PROTOCOL_VERSION
    };

    jsonrpc_result(
        id,
        &json!({
            "protocolVersion": negotiated,
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": "stratify",
                "version": env!("CARGO_PKG_VERSION")
            },
            "instructions": "Deterministic internal medicine risk stratification calculators (CHA2DS2-VASc, HEART, MELD-Na, MELD 3.0). Every lab input must be unit-tagged ({ value, unit }, e.g., mg/dL or umol/L, g/dL or g/L, mEq/L or mmol/L) and is converted internally to canonical US units. Clinical fields are NEVER defaulted: if any required field is missing from the patient record, ask the clinician rather than guessing false or zero. Always include the returned score, formula version, and clinical disclaimer when citing results."
        }),
    )
}

fn handle_tools_list(id: &Value) -> Value {
    let mut tools = vec![json!({
        "name": "list_scores",
        "description": "List all available internal medicine risk stratification scores, their formula versions, and required US laboratory units.",
        "inputSchema": {
            "type": "object",
            "properties": {},
            "additionalProperties": false
        },
        "annotations": read_only_annotations()
    })];

    for info in registry::all_scores() {
        let schema = registry::input_schema(info.id).unwrap_or_else(|_| {
            json!({
                "type": "object",
                "properties": {}
            })
        });
        tools.push(json!({
            "name": tool_name_for(info.id),
            "description": format!("{} ({}). {} {}", info.name, info.formula_version, info.summary, info.units_note),
            "inputSchema": schema,
            "annotations": read_only_annotations()
        }));
    }

    jsonrpc_result(id, &json!({ "tools": tools }))
}

fn handle_tools_call(id: &Value, params: &Value) -> Value {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return jsonrpc_error(id, -32602, "Invalid params: missing tool 'name'");
    };

    if name == "list_scores" {
        let payload = serde_json::to_string_pretty(registry::all_scores())
            .unwrap_or_else(|_| "[]".to_string());
        return jsonrpc_result(id, &tool_success(&payload));
    }

    let score_id = score_id_from_tool(name);
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    match registry::calculate_from_json(&score_id, arguments) {
        Ok(result) => {
            let text = serde_json::to_string_pretty(&result)
                .unwrap_or_else(|_| format!("{{\"score\":{}}}", result.score));
            jsonrpc_result(id, &tool_success(&text))
        }
        Err(err) => {
            let text = serde_json::to_string_pretty(&err).unwrap_or_else(|_| err.to_string());
            jsonrpc_result(
                id,
                &json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": true
                }),
            )
        }
    }
}

fn tool_name_for(score_id: &str) -> String {
    format!("calculate_{}", score_id.replace('-', "_"))
}

fn score_id_from_tool(tool_name: &str) -> String {
    tool_name
        .strip_prefix("calculate_")
        .unwrap_or(tool_name)
        .replace('_', "-")
}

fn read_only_annotations() -> Value {
    json!({
        "readOnlyHint": true,
        "destructiveHint": false,
        "idempotentHint": true,
        "openWorldHint": false
    })
}

fn tool_success(text: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    })
}

fn jsonrpc_result(id: &Value, result: &Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_error(id: &Value, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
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
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"calculate_meld3","arguments":{"sex":"female","bilirubin":{"value":2.4,"unit":"mg/dL"},"inr":1.6,"creatinine":{"value":1.8,"unit":"mg/dL"},"sodium":{"value":131.0,"unit":"mEq/L"},"albumin":{"value":2.8,"unit":"g/dL"},"dialysis":false}}}"#,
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
            r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"calculate_chadsvasc","arguments":{"age":10,"sex":"male","chf":false,"hypertension":false,"diabetes":false,"stroke_tia_thromboembolism":false,"vascular_disease":false}}}"#,
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"calculate_chadsvasc","arguments":{"age":72,"sex":"female"}}}"#,
        ]);

        assert_eq!(responses.len(), 2);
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
        assert_eq!(err1["missing"].as_array().unwrap().len(), 5);
    }
}
