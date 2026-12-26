//! Minimal JSON-RPC 2.0 MCP (Model Context Protocol) stdio server.
//!
//! Run with `loomtrak mcp [--file SONG.loomtrak | --new]`. Reads newline-delimited
//! JSON-RPC messages from stdin and writes pure JSON responses to stdout (any
//! diagnostic messages go to stderr).

use std::io::{self, BufRead, Write};

use crate::agent_api::{tool_definitions, AgentSession};
use crate::json::Json;

pub const PROTOCOL_VERSION: &str = "2024-11-05";

/// Handle one JSON-RPC message and return an optional response payload
/// (`None` for notifications such as `notifications/initialized`).
pub fn handle_message(session: &mut AgentSession, line: &str) -> Option<Json> {
    let req = match Json::parse(line) {
        Ok(v) => v,
        Err(e) => {
            return Some(jsonrpc_error(
                Json::Null,
                -32700,
                &format!("Parse error: {e}"),
            ));
        }
    };
    let id = req.get("id").cloned();
    let Some(method) = req.get("method").and_then(Json::as_str) else {
        return id.map(|id| jsonrpc_error(id, -32600, "Invalid Request: missing method"));
    };
    let params = req
        .get("params")
        .cloned()
        .unwrap_or_else(|| Json::obj(vec![]));

    // Notifications have no `id` and expect no response.
    let id = id?;

    let result: Result<Json, String> = match method {
        "initialize" => Ok(Json::obj(vec![
            ("protocolVersion", Json::str(PROTOCOL_VERSION)),
            (
                "capabilities",
                Json::obj(vec![("tools", Json::obj(vec![]))]),
            ),
            (
                "serverInfo",
                Json::obj(vec![
                    ("name", Json::str("loomtrak")),
                    ("version", Json::str(env!("CARGO_PKG_VERSION"))),
                ]),
            ),
        ])),
        "ping" => Ok(Json::obj(vec![])),
        "tools/list" => Ok(Json::obj(vec![("tools", tool_definitions())])),
        "tools/call" => {
            let name = match params.get("name").and_then(Json::as_str) {
                Some(n) => n,
                None => {
                    return Some(jsonrpc_error(id, -32602, "tools/call missing tool 'name'"));
                }
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| Json::obj(vec![]));
            match session.call_tool(name, &args) {
                Ok(val) => Ok(Json::obj(vec![
                    (
                        "content",
                        Json::Array(vec![Json::obj(vec![
                            ("type", Json::str("text")),
                            ("text", Json::str(val.to_json_string())),
                        ])]),
                    ),
                    ("isError", Json::Bool(false)),
                ])),
                Err(e) => Ok(Json::obj(vec![
                    (
                        "content",
                        Json::Array(vec![Json::obj(vec![
                            ("type", Json::str("text")),
                            ("text", Json::str(e)),
                        ])]),
                    ),
                    ("isError", Json::Bool(true)),
                ])),
            }
        }
        _ => {
            return Some(jsonrpc_error(
                id,
                -32601,
                &format!("Method not found: {method}"),
            ))
        }
    };

    Some(match result {
        Ok(res) => Json::obj(vec![
            ("jsonrpc", Json::str("2.0")),
            ("id", id),
            ("result", res),
        ]),
        Err(msg) => jsonrpc_error(id, -32603, &msg),
    })
}

fn jsonrpc_error(id: Json, code: i64, message: &str) -> Json {
    Json::obj(vec![
        ("jsonrpc", Json::str("2.0")),
        ("id", id),
        (
            "error",
            Json::obj(vec![
                ("code", Json::int(code)),
                ("message", Json::str(message)),
            ]),
        ),
    ])
}

/// Run the blocking MCP server loop on stdin/stdout, forwarding calls to a
/// live running LoomTrak GUI over loopback TCP.
pub fn run_stdio_live(mut client: crate::mcp_bridge::LiveMcpClient) -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req = match Json::parse(trimmed) {
            Ok(v) => v,
            Err(e) => {
                writeln!(
                    out,
                    "{}",
                    jsonrpc_error(Json::Null, -32700, &format!("Parse error: {e}"))
                        .to_json_string()
                )
                .map_err(|e| format!("stdout write error: {e}"))?;
                out.flush()
                    .map_err(|e| format!("stdout flush error: {e}"))?;
                continue;
            }
        };
        let id = match req.get("id").cloned() {
            Some(i) => i,
            None => continue,
        };
        let method = req.get("method").and_then(Json::as_str).unwrap_or("");
        let params = req
            .get("params")
            .cloned()
            .unwrap_or_else(|| Json::obj(vec![]));
        let resp = match method {
            "initialize" => Json::obj(vec![
                ("jsonrpc", Json::str("2.0")),
                ("id", id),
                (
                    "result",
                    Json::obj(vec![
                        ("protocolVersion", Json::str(PROTOCOL_VERSION)),
                        (
                            "capabilities",
                            Json::obj(vec![("tools", Json::obj(vec![]))]),
                        ),
                        (
                            "serverInfo",
                            Json::obj(vec![
                                ("name", Json::str("loomtrak-live")),
                                ("version", Json::str(env!("CARGO_PKG_VERSION"))),
                            ]),
                        ),
                    ]),
                ),
            ]),
            "ping" => Json::obj(vec![
                ("jsonrpc", Json::str("2.0")),
                ("id", id),
                ("result", Json::obj(vec![])),
            ]),
            "tools/list" => Json::obj(vec![
                ("jsonrpc", Json::str("2.0")),
                ("id", id),
                ("result", Json::obj(vec![("tools", tool_definitions())])),
            ]),
            "tools/call" => {
                let Some(name) = params.get("name").and_then(Json::as_str) else {
                    writeln!(
                        out,
                        "{}",
                        jsonrpc_error(id, -32602, "tools/call missing tool 'name'")
                            .to_json_string()
                    )
                    .map_err(|e| format!("stdout write error: {e}"))?;
                    out.flush()
                        .map_err(|e| format!("stdout flush error: {e}"))?;
                    continue;
                };
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| Json::obj(vec![]));
                match client.call("tools/call", Some(name), args) {
                    Ok(val) => Json::obj(vec![
                        ("jsonrpc", Json::str("2.0")),
                        ("id", id),
                        (
                            "result",
                            Json::obj(vec![
                                (
                                    "content",
                                    Json::Array(vec![Json::obj(vec![
                                        ("type", Json::str("text")),
                                        ("text", Json::str(val.to_json_string())),
                                    ])]),
                                ),
                                ("isError", Json::Bool(false)),
                            ]),
                        ),
                    ]),
                    Err(e) => Json::obj(vec![
                        ("jsonrpc", Json::str("2.0")),
                        ("id", id),
                        (
                            "result",
                            Json::obj(vec![
                                (
                                    "content",
                                    Json::Array(vec![Json::obj(vec![
                                        ("type", Json::str("text")),
                                        ("text", Json::str(e)),
                                    ])]),
                                ),
                                ("isError", Json::Bool(true)),
                            ]),
                        ),
                    ]),
                }
            }
            _ => jsonrpc_error(id, -32601, &format!("Method not found: {method}")),
        };
        writeln!(out, "{}", resp.to_json_string())
            .map_err(|e| format!("stdout write error: {e}"))?;
        out.flush()
            .map_err(|e| format!("stdout flush error: {e}"))?;
    }
    Ok(())
}

/// Run the blocking MCP server loop on stdin/stdout.
pub fn run_stdio(mut session: AgentSession) -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin read error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_message(&mut session, trimmed) {
            writeln!(out, "{}", resp.to_json_string())
                .map_err(|e| format!("stdout write error: {e}"))?;
            out.flush()
                .map_err(|e| format!("stdout flush error: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialize_list_and_call_tools_over_jsonrpc() {
        let mut s = AgentSession::from_new_song(4);
        let init = handle_message(
            &mut s,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        )
        .unwrap();
        assert_eq!(
            init.get("result")
                .and_then(|r| r.get("serverInfo"))
                .and_then(|si| si.get("name"))
                .and_then(Json::as_str),
            Some("loomtrak")
        );

        // Notifications produce no reply.
        assert!(handle_message(
            &mut s,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
        )
        .is_none());

        let list =
            handle_message(&mut s, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
        let tools = list
            .get("result")
            .and_then(|r| r.get("tools"))
            .and_then(Json::as_array)
            .unwrap();
        assert!(tools.len() >= 20);

        let call = handle_message(
            &mut s,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_song_summary","arguments":{}}}"#,
        )
        .unwrap();
        assert_eq!(
            call.get("result")
                .and_then(|r| r.get("isError"))
                .and_then(Json::as_bool),
            Some(false)
        );
    }
}
