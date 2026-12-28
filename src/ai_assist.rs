//! OpenAI-compatible AI Assist client + local Ollama/llama.cpp/LM Studio discovery.
//!
//! Zero external crate dependencies: uses the OS `curl` binary on a background
//! thread, stores API keys outside `.loomtrak` projects (mode `0600` on Unix),
//! and drives `agent_api::AgentSession` tool calls in a bounded loop.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::agent_api::{tool_definitions, AgentSession};
use crate::json::Json;

pub const MAX_TOOL_ROUNDS: usize = 10;

#[derive(Clone, PartialEq, Eq)]
pub struct AiConfig {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
}

impl std::fmt::Debug for AiConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiConfig")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field(
                "api_key",
                &if self.api_key.is_empty() {
                    ""
                } else {
                    "<redacted>"
                },
            )
            .finish()
    }
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            base_url: "http://127.0.0.1:11434/v1".into(),
            model: "qwen2.5:7b".into(),
            api_key: String::new(),
        }
    }
}

impl AiConfig {
    pub fn default_path() -> Option<PathBuf> {
        crate::ui::theme::config_path().map(|p| p.with_file_name("ai_config"))
    }

    pub fn load_default() -> Self {
        Self::default_path()
            .and_then(|p| Self::load(&p))
            .unwrap_or_default()
    }

    pub fn load(path: &Path) -> Option<Self> {
        let text = fs::read_to_string(path).ok()?;
        let mut cfg = Self::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k.trim() {
                "base_url" if !v.trim().is_empty() => cfg.base_url = v.trim().to_string(),
                "model" if !v.trim().is_empty() => cfg.model = v.trim().to_string(),
                "api_key" => cfg.api_key = v.trim().to_string(),
                _ => {}
            }
        }
        Some(cfg)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        for (label, value) in [
            ("Base URL", &self.base_url),
            ("Model", &self.model),
            ("API key", &self.api_key),
        ] {
            if value.contains(['\r', '\n']) {
                return Err(format!("{label} must not contain newline characters"));
            }
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = format!(
            "base_url = {}\nmodel = {}\napi_key = {}\n",
            self.base_url.trim(),
            self.model.trim(),
            self.api_key.trim()
        );
        // Owner-only from the first byte written, not chmod-ed after the fact.
        crate::write_file_atomic_private(path, body.as_bytes()).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = fs::metadata(path) {
                if meta.permissions().mode() & 0o777 != 0o600 {
                    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
                }
            }
        }
        Ok(())
    }

    pub fn effective_api_key(&self) -> String {
        if !self.api_key.trim().is_empty() {
            return self.api_key.trim().to_string();
        }
        std::env::var("LOOMTRAK_AI_API_KEY")
            .or_else(|_| std::env::var("OPENAI_API_KEY"))
            .unwrap_or_default()
    }

    /// True when the user has saved an `ai_config` file or provided an API key
    /// via environment variable (`LOOMTRAK_AI_API_KEY` / `OPENAI_API_KEY`).
    pub fn is_configured_default() -> bool {
        if Self::default_path().is_some_and(|p| p.is_file()) {
            return true;
        }
        std::env::var("LOOMTRAK_AI_API_KEY")
            .or_else(|_| std::env::var("OPENAI_API_KEY"))
            .is_ok_and(|k| !k.trim().is_empty())
    }
}

/// Returns true for loopback/local HTTP endpoints where API keys are optional.
/// Parses the authority rather than prefix-matching the URL, so a remote host
/// such as `localhost.evil.example` or `localhost@evil.example` is not local.
pub fn is_local_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .unwrap_or(&lower);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.contains('@') {
        return false;
    }
    let host = if let Some(inner) = authority.strip_prefix('[') {
        // IPv6 literal: keep the bracketed host without its port; reject
        // anything else after `]` (e.g. `[::1].evil.example`).
        inner.split_once(']').and_then(|(h, tail)| {
            (tail.is_empty() || tail.starts_with(':')).then(|| format!("[{h}]"))
        })
    } else {
        let h = authority
            .split_once(':')
            .map(|(h, _)| h)
            .unwrap_or(authority);
        (!h.is_empty()).then(|| h.to_string())
    };
    matches!(
        host.as_deref(),
        Some("127.0.0.1") | Some("localhost") | Some("[::1]")
    )
}

fn friendly_connect_error(base_url: &str, raw_err: &str, exit_code: Option<i32>) -> String {
    let lower = raw_err.to_ascii_lowercase();
    let unreachable = matches!(exit_code, Some(6 | 7))
        || lower.contains("failed to connect")
        || lower.contains("connection refused")
        || lower.contains("could not resolve host");
    if unreachable {
        if is_local_url(base_url) {
            format!(
                "Could not reach {base_url}. Start Ollama, llama.cpp, or LM Studio and click SCAN LOCAL AI in SETTINGS (or configure a remote URL + API key)."
            )
        } else {
            format!(
                "Could not reach {base_url}. Check the Base URL and network connection in SETTINGS."
            )
        }
    } else if raw_err.is_empty() {
        format!("Request to {base_url} failed (exit {:?}).", exit_code)
    } else {
        raw_err.to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredModel {
    pub provider: String,
    pub base_url: String,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AiProgress {
    pub round: usize,
    pub max_rounds: usize,
    pub phase: String,
    pub tokens: usize,
    pub tok_per_sec: f64,
    pub stream_text: String,
    pub tool_entry: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AiTurnResult {
    pub reply: String,
    pub tool_log: Vec<String>,
    pub updated_module: Option<crate::model::Module>,
    pub tokens: usize,
    pub tok_per_sec: f64,
    pub elapsed_secs: f64,
}

/// Description of a file-writing tool call awaiting user approval in AI Assist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AiFileWrite {
    pub tool: String,
    /// Short human-readable action, e.g. `"Save song (.loomtrak project)"`.
    pub action: String,
    /// Destination file or folder shown to the user.
    pub path: String,
}

/// Tools that create or overwrite files on disk.
pub fn is_file_write_tool(name: &str) -> bool {
    matches!(
        name,
        "save_song" | "export_wav" | "export_mod" | "export_stems" | "export_midi"
    )
}

/// Describe the destination of a file-writing tool call. Returns `None` for
/// non-writing tools and for calls that are missing the required path (the
/// tool itself rejects those before touching the filesystem).
pub fn describe_file_write(
    name: &str,
    args: &Json,
    module: &crate::model::Module,
) -> Option<AiFileWrite> {
    // Mirror the tools exactly: any string `path`/`dir` argument is used as-is
    // (even blank/whitespace), so gate every call the tool would act on.
    let arg_path =
        |key: &str| -> Option<String> { args.get(key).and_then(Json::as_str).map(str::to_string) };
    let (action, path) = match name {
        "save_song" => {
            let path = arg_path("path").or_else(|| {
                module
                    .path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
            })?;
            let is_project = Path::new(&path)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("loomtrak"));
            let action = if is_project {
                "Save song (.loomtrak project)"
            } else {
                "Save song (.xm module)"
            };
            (action.to_string(), path)
        }
        "export_wav" => ("Export WAV".to_string(), arg_path("path")?),
        "export_mod" => ("Export ProTracker MOD".to_string(), arg_path("path")?),
        "export_stems" => ("Export WAV stems into folder".to_string(), arg_path("dir")?),
        "export_midi" => ("Export Standard MIDI File".to_string(), arg_path("path")?),
        _ => return None,
    };
    Some(AiFileWrite {
        tool: name.to_string(),
        action,
        path,
    })
}

fn curl_cmd() -> &'static str {
    #[cfg(windows)]
    {
        "curl.exe"
    }
    #[cfg(not(windows))]
    {
        "curl"
    }
}

fn curl_get(url: &str, timeout_secs: &str) -> Option<String> {
    let out = Command::new(curl_cmd())
        .args(["--silent", "--fail", "--max-time", timeout_secs, url])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

/// Probe local Ollama (`:11434`), llama.cpp (`:8080`), and LM Studio (`:1234`).
pub fn discover_local_models() -> Vec<DiscoveredModel> {
    let mut found = Vec::new();
    // Ollama native tags endpoint.
    if let Some(body) = curl_get("http://127.0.0.1:11434/api/tags", "2") {
        if let Ok(json) = Json::parse(&body) {
            if let Some(arr) = json.get("models").and_then(Json::as_array) {
                for m in arr {
                    if let Some(name) = m.get("name").and_then(Json::as_str) {
                        found.push(DiscoveredModel {
                            provider: "Ollama".into(),
                            base_url: "http://127.0.0.1:11434/v1".into(),
                            model: name.to_string(),
                        });
                    }
                }
            }
        }
    }
    // OpenAI-compatible local servers (llama.cpp, LM Studio).
    for (provider, base) in [
        ("llama.cpp", "http://127.0.0.1:8080/v1"),
        ("LM Studio", "http://127.0.0.1:1234/v1"),
    ] {
        let url = format!("{base}/models");
        if let Some(body) = curl_get(&url, "2") {
            if let Ok(json) = Json::parse(&body) {
                if let Some(arr) = json.get("data").and_then(Json::as_array) {
                    for m in arr {
                        if let Some(id) = m.get("id").and_then(Json::as_str) {
                            found.push(DiscoveredModel {
                                provider: provider.into(),
                                base_url: base.into(),
                                model: id.to_string(),
                            });
                        }
                    }
                }
            }
        }
    }
    found
}

fn openai_tools_schema() -> Json {
    let defs = tool_definitions();
    let arr = defs
        .as_array()
        .unwrap_or(&[])
        .iter()
        .map(|t| {
            let name = t.get("name").cloned().unwrap_or(Json::Null);
            let desc = t.get("description").cloned().unwrap_or(Json::Null);
            let params = t
                .get("inputSchema")
                .cloned()
                .unwrap_or_else(|| Json::obj(vec![]));
            Json::obj(vec![
                ("type", Json::str("function")),
                (
                    "function",
                    Json::obj(vec![
                        ("name", name),
                        ("description", desc),
                        ("parameters", params),
                    ]),
                ),
            ])
        })
        .collect();
    Json::Array(arr)
}

#[derive(Default)]
struct StreamToolCall {
    id: String,
    name: String,
    arguments: String,
}

struct RoundStats {
    message: Json,
    tokens: usize,
    tok_per_sec: f64,
}

fn parse_sse_round<R: Read, F>(
    reader: R,
    round: usize,
    total_tokens_before: usize,
    on_progress: &mut F,
) -> Result<(Option<RoundStats>, String), String>
where
    F: FnMut(AiProgress),
{
    let mut saw_sse = false;
    let mut raw_buf = String::new();
    let mut content = String::new();
    let mut tool_calls: Vec<StreamToolCall> = Vec::new();
    let mut chunk_tokens: usize = 0;
    let mut usage_tokens: Option<usize> = None;
    let mut server_tps: Option<f64> = None;
    let mut first_tok_at: Option<Instant> = None;
    let mut last_emit = Instant::now();

    for line_res in BufReader::new(reader).lines() {
        let line = line_res.map_err(|e| format!("stream read failed: {e}"))?;
        let trimmed = line.trim();
        if let Some(data) = trimmed.strip_prefix("data:") {
            saw_sse = true;
            let data = data.trim();
            if data == "[DONE]" {
                break;
            }
            let Ok(chunk) = Json::parse(data) else {
                continue;
            };
            if let Some(err) = chunk.get("error") {
                let msg = err
                    .get("message")
                    .and_then(Json::as_str)
                    .unwrap_or("AI API returned an error");
                return Err(msg.to_string());
            }
            if let Some(u) = chunk
                .get("usage")
                .and_then(|u| u.get("completion_tokens"))
                .and_then(Json::as_u64)
            {
                usage_tokens = Some(u as usize);
            }
            if let Some(tps) = chunk
                .get("timings")
                .and_then(|t| t.get("predicted_per_second"))
                .and_then(Json::as_f64)
            {
                if tps > 0.0 {
                    server_tps = Some(tps);
                }
            }
            let mut active_phase: Option<String> = None;
            if let Some(delta) = chunk
                .get("choices")
                .and_then(Json::as_array)
                .and_then(|a| a.first())
                .and_then(|c| c.get("delta"))
            {
                if let Some(txt) = delta.get("content").and_then(Json::as_str) {
                    if !txt.is_empty() {
                        first_tok_at.get_or_insert_with(Instant::now);
                        chunk_tokens += 1;
                        content.push_str(txt);
                        active_phase = Some("Streaming reply...".into());
                    }
                }
                if let Some(tcs) = delta.get("tool_calls").and_then(Json::as_array) {
                    for tc in tcs {
                        first_tok_at.get_or_insert_with(Instant::now);
                        chunk_tokens += 1;
                        let idx = tc.get("index").and_then(Json::as_usize).unwrap_or(0);
                        if tool_calls.len() <= idx {
                            tool_calls.resize_with(idx + 1, StreamToolCall::default);
                        }
                        if let Some(id) = tc.get("id").and_then(Json::as_str) {
                            if !id.is_empty() {
                                tool_calls[idx].id = id.to_string();
                            }
                        }
                        if let Some(func) = tc.get("function") {
                            if let Some(name) = func.get("name").and_then(Json::as_str) {
                                tool_calls[idx].name.push_str(name);
                            }
                            if let Some(args) = func.get("arguments").and_then(Json::as_str) {
                                tool_calls[idx].arguments.push_str(args);
                            }
                        }
                        let tname = &tool_calls[idx].name;
                        active_phase = Some(if tname.is_empty() {
                            "Preparing tool call...".into()
                        } else {
                            format!("Preparing {tname}...")
                        });
                    }
                }
            }
            if active_phase.is_some()
                && (chunk_tokens == 1 || last_emit.elapsed().as_millis() >= 80)
            {
                let cur_tok = usage_tokens.unwrap_or(chunk_tokens);
                let live_tps = server_tps.unwrap_or_else(|| {
                    let dt = first_tok_at
                        .map(|t| t.elapsed().as_secs_f64())
                        .unwrap_or(0.0);
                    if cur_tok >= 2 && dt > 0.05 {
                        cur_tok as f64 / dt
                    } else {
                        0.0
                    }
                });
                last_emit = Instant::now();
                on_progress(AiProgress {
                    round,
                    max_rounds: MAX_TOOL_ROUNDS,
                    phase: active_phase.unwrap_or_else(|| "Streaming...".into()),
                    tokens: total_tokens_before + cur_tok,
                    tok_per_sec: live_tps,
                    stream_text: content.clone(),
                    tool_entry: None,
                });
            }
        } else if !saw_sse && !line.is_empty() {
            raw_buf.push_str(&line);
            raw_buf.push('\n');
        }
    }

    if !saw_sse {
        return Ok((None, raw_buf));
    }

    let final_tokens = usage_tokens.unwrap_or(chunk_tokens);
    let final_tps = server_tps.unwrap_or_else(|| {
        let dt = first_tok_at
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0);
        if final_tokens >= 2 && dt > 0.01 {
            final_tokens as f64 / dt
        } else {
            0.0
        }
    });

    let mut fields = vec![
        ("role", Json::str("assistant")),
        ("content", Json::str(content)),
    ];
    if !tool_calls.is_empty() {
        let tc_json: Vec<Json> = tool_calls
            .into_iter()
            .enumerate()
            .map(|(i, tc)| {
                let id = if tc.id.is_empty() {
                    format!("call_{i}")
                } else {
                    tc.id
                };
                Json::obj(vec![
                    ("id", Json::str(id)),
                    ("type", Json::str("function")),
                    (
                        "function",
                        Json::obj(vec![
                            ("name", Json::str(tc.name)),
                            ("arguments", Json::str(tc.arguments)),
                        ]),
                    ),
                ])
            })
            .collect();
        fields.push(("tool_calls", Json::Array(tc_json)));
    }
    Ok((
        Some(RoundStats {
            message: Json::obj(fields),
            tokens: final_tokens,
            tok_per_sec: final_tps,
        }),
        String::new(),
    ))
}

/// curl config snippet carrying the Authorization header. Passed to
/// `curl -K -` over stdin so the API key never appears in the process list
/// (`ps`, `/proc/<pid>/cmdline`) and is never written to disk.
fn curl_auth_config(key: &str) -> String {
    let escaped = key.replace('\\', "\\\\").replace('"', "\\\"");
    format!("header = \"Authorization: Bearer {escaped}\"\n")
}

/// Holds a private temporary file and deletes it when dropped.
struct PrivateTempFile(PathBuf);

impl PrivateTempFile {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PrivateTempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Create a new owner-only temp file (`0o600` on Unix, `O_EXCL` under an
/// unpredictable name) so other local users cannot read the request body and
/// a pre-created symlink cannot redirect the write.
fn write_private_temp_file(prefix: &str, bytes: &[u8]) -> Result<PrivateTempFile, String> {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir();
    for attempt in 0..16u32 {
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let path = dir.join(format!(
            "{prefix}_{}_{}_{}_{}.json",
            std::process::id(),
            n,
            nanos,
            attempt
        ));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
                    drop(file);
                    let _ = fs::remove_file(&path);
                    return Err(format!("temp write failed: {e}"));
                }
                return Ok(PrivateTempFile(path));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("temp write failed: {e}")),
        }
    }
    Err("temp write failed: could not create a unique temporary file".into())
}

fn post_chat_completions_stream<F>(
    cfg: &AiConfig,
    payload: &Json,
    round: usize,
    total_tokens_before: usize,
    on_progress: &mut F,
) -> Result<RoundStats, String>
where
    F: FnMut(AiProgress),
{
    let base = cfg.base_url.trim().trim_end_matches('/');
    if !base.starts_with("http://") && !base.starts_with("https://") {
        return Err("base URL must start with http:// or https://".into());
    }
    let key = cfg.effective_api_key();
    if key.contains(['\r', '\n']) {
        return Err("API key must not contain newline characters. Open SETTINGS to fix it.".into());
    }
    let local = is_local_url(base);
    if !local && key.is_empty() {
        return Err(format!(
            "API key required for {base}. Open SETTINGS to add a key or set LOOMTRAK_AI_API_KEY / OPENAI_API_KEY."
        ));
    }
    if !local && base.starts_with("http://") && !key.is_empty() {
        return Err(format!(
            "Refusing to send your API key over unencrypted {base}. Use an https:// Base URL (plain http:// is only allowed for local servers without a key)."
        ));
    }
    let url = format!("{base}/chat/completions");
    let body = payload.to_json_string();
    let mut cmd = Command::new(curl_cmd());
    cmd.args([
        "--silent",
        "--show-error",
        "--no-buffer",
        "--max-time",
        "120",
        "-H",
        "Content-Type: application/json",
    ]);
    if !key.is_empty() {
        // `-K -` reads the Authorization header from stdin: no key in argv.
        cmd.args(["-K", "-"]);
        cmd.stdin(Stdio::piped());
    }
    // Pass body via a private temp file to stay safe against OS command-line
    // length limits without exposing the prompt to other local users.
    let tmp = write_private_temp_file("loomtrak_ai", body.as_bytes())?;
    cmd.arg("--data-binary")
        .arg(format!("@{}", tmp.path().display()));
    cmd.arg(&url);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    let started = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("could not run curl: {e}"))?;
    if !key.is_empty() {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(curl_auth_config(&key).as_bytes());
            // Dropping `stdin` closes the pipe so curl sees EOF and starts.
        }
    }
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "failed to capture curl stdout".to_string())?;
    let parse_res = parse_sse_round(stdout, round, total_tokens_before, on_progress);
    let mut stderr_text = String::new();
    if let Some(mut se) = child.stderr.take() {
        let _ = se.read_to_string(&mut stderr_text);
    }
    let status = child.wait().map_err(|e| format!("curl wait failed: {e}"))?;
    if !status.success() {
        return Err(friendly_connect_error(
            base,
            stderr_text.trim(),
            status.code(),
        ));
    }
    let (sse_opt, raw_buf) = parse_res?;
    if let Some(stats) = sse_opt {
        return Ok(stats);
    }
    // Non-SSE JSON fallback for endpoints that ignore `stream: true`.
    let parsed =
        Json::parse(&raw_buf).map_err(|e| format!("invalid JSON from AI endpoint: {e}"))?;
    if let Some(err) = parsed.get("error") {
        let msg = err
            .get("message")
            .and_then(Json::as_str)
            .unwrap_or("AI API returned an error");
        return Err(msg.to_string());
    }
    let Some(msg) = parsed
        .get("choices")
        .and_then(Json::as_array)
        .and_then(|a| a.first())
        .and_then(|c| c.get("message"))
        .cloned()
    else {
        return Err("AI response missing choices[0].message".into());
    };
    let tokens = parsed
        .get("usage")
        .and_then(|u| u.get("completion_tokens"))
        .and_then(Json::as_u64)
        .map(|n| n as usize)
        .unwrap_or_else(|| {
            msg.get("content")
                .and_then(Json::as_str)
                .map(|s| s.len().div_ceil(4))
                .unwrap_or(0)
        });
    let elapsed = started.elapsed().as_secs_f64().max(0.01);
    let tok_per_sec = parsed
        .get("timings")
        .and_then(|t| t.get("predicted_per_second"))
        .and_then(Json::as_f64)
        .filter(|&v| v > 0.0)
        .unwrap_or(tokens as f64 / elapsed);
    Ok(RoundStats {
        message: msg,
        tokens,
        tok_per_sec,
    })
}

struct ToolCallOutcome {
    res: Result<Json, String>,
    denied: bool,
    elapsed_ms: u128,
}

/// Execute one tool call, asking `confirm_write` before any file-writing tool.
/// A denied write is reported back to the model as a tool error.
fn execute_ai_tool_call<C, P>(
    session: &mut AgentSession,
    name: &str,
    args: &Json,
    round: usize,
    tokens: usize,
    tok_per_sec: f64,
    write_req: Option<&AiFileWrite>,
    confirm_write: &mut C,
    on_progress: &mut P,
) -> ToolCallOutcome
where
    C: FnMut(&AiFileWrite) -> bool,
    P: FnMut(AiProgress),
{
    let mut status = |phase: String| {
        on_progress(AiProgress {
            round,
            max_rounds: MAX_TOOL_ROUNDS,
            phase,
            tokens,
            tok_per_sec,
            stream_text: String::new(),
            tool_entry: None,
        })
    };
    let Some(req) = write_req else {
        status(format!("Tool: {name}..."));
        let started = Instant::now();
        let res = session.call_tool(name, args);
        return ToolCallOutcome {
            res,
            denied: false,
            elapsed_ms: started.elapsed().as_millis(),
        };
    };
    status(format!("Confirm file write: {}", req.action));
    if !confirm_write(req) {
        return ToolCallOutcome {
            res: Err(format!(
                "User denied file write ({}): {}",
                req.action, req.path
            )),
            denied: true,
            elapsed_ms: 0,
        };
    }
    status(format!("Tool: {name}..."));
    let started = Instant::now();
    let res = session.call_tool(name, args);
    ToolCallOutcome {
        res,
        denied: false,
        elapsed_ms: started.elapsed().as_millis(),
    }
}

/// Run one user prompt through the OpenAI-compatible tool loop against a
/// snapshot of `module`, returning the assistant reply + edited module (if any).
/// File-writing tools are denied because no interactive confirmation is
/// available; use [`run_prompt_with_progress`] to supply a confirmer.
pub fn run_prompt(
    cfg: &AiConfig,
    module: crate::model::Module,
    user_prompt: &str,
) -> Result<AiTurnResult, String> {
    run_prompt_with_progress(
        cfg,
        module,
        crate::engine::MixSnapshot::default(),
        true,
        -0.175_5,
        user_prompt,
        |_| {},
        |_| false,
    )
}

/// Same as `run_prompt`, emitting streaming progress updates (round, phase,
/// live token count, tok/s, partial reply, and completed tool lines).
/// `mix`/`limiter_enabled`/`limiter_ceiling_db` describe the live mixer so
/// offline analysis and renders match what the user hears. `confirm_write` is
/// called before any file-writing tool (`save_song`, `export_wav`,
/// `export_mod`, `export_stems`, `export_midi`) and must return `true` to
/// allow it; it may block while the UI asks the user.
#[allow(clippy::too_many_arguments)]
pub fn run_prompt_with_progress<F, C>(
    cfg: &AiConfig,
    module: crate::model::Module,
    mix: crate::engine::MixSnapshot,
    limiter_enabled: bool,
    limiter_ceiling_db: f64,
    user_prompt: &str,
    mut on_progress: F,
    mut confirm_write: C,
) -> Result<AiTurnResult, String>
where
    F: FnMut(AiProgress),
    C: FnMut(&AiFileWrite) -> bool,
{
    let turn_started = Instant::now();
    let mut session = AgentSession::with_mix(module, mix, limiter_enabled, limiter_ceiling_db);
    let summary = session
        .call_tool("get_song_summary", &Json::obj(vec![]))
        .unwrap_or(Json::Null)
        .to_json_string();
    let fx_codes: String = crate::ui::fx_assist::defs()
        .iter()
        .map(|d| format!("{}:{}", d.code, d.name))
        .collect::<Vec<_>>()
        .join(", ");
    let system_prompt = format!(
        "You are LoomTrak AI Assist inside a retro XM/MOD/SID/LOOM3 tracker. Use the provided tools to inspect, edit and measure the song cleanly.\nCurrent song summary: {summary}.\nIterative composition workflow:\n1) Call get_agent_guide once for the tool map, mix targets and suggested next steps.\n2) Inspect only what you need (get_song_summary, get_mixer_state, get_pattern, get_instrument, list_instruments, get_matrix_orders).\n3) Compose/arrange with readable notes (C-4, F#3, OFF), then shape it: transform_pattern (transpose/euclidean/humanize/groove), batch_transform, arrange_song/edit_arrangement, clone_pattern, edit_sample (trim_silence/stereo/loops), slice_sample, render_to_sample, set_instrument_* and set_master_fx.\n4) Analyze offline through the real engine: analyze_mix (LUFS/true peak/spectrum/clipping + feedback), analyze_spectrum, analyze_masking (channel conflicts), analyze_clipping, compare_stems (stems vs master/pre-master), analyze_arrangement. Each returns deterministic feedback objects with code/severity/message/suggestion. Act on the highest severity, make one focused change, then re-run the relevant analysis to verify.\n5) Finish with export_midi/export_wav/export_stems/save_song when asked, and a concise summary of changes plus measured results.\nRules: instrument slots are 1-based decimal integers; UI Pattern/GRID instrument labels are 2-digit hex (0D = decimal slot 13; hex strings like \"0D\" are also accepted in slot/ins/instrument fields); pattern/channel/row/order slots are 0-based. To change which instrument existing notes use, call replace_instrument (bulk) or write_track with ins-only events (single cells, preserving note/velocity/FX); to change a GRID column's instrument (PICK), call set_grid_column_instrument. Analysis renders with fixed rate/seconds and the current mixer/limiter snapshot, and transforms are deterministic (pass 'seed' for humanize). Every mutating tool is one undo snapshot. File writes require user confirmation. You have up to {MAX_TOOL_ROUNDS} tool rounds: batch related reads/edits so you can analyze and refine within budget.\nTracker FX codes (call list_effects for details): {fx_codes}."
    );
    let mut messages = vec![
        Json::obj(vec![
            ("role", Json::str("system")),
            ("content", Json::str(system_prompt)),
        ]),
        Json::obj(vec![
            ("role", Json::str("user")),
            ("content", Json::str(user_prompt)),
        ]),
    ];
    let tools = openai_tools_schema();
    let mut tool_log = Vec::new();
    let mut mutated = false;
    let mut total_tokens = 0usize;
    let mut last_tps = 0.0f64;

    for round_idx in 0..MAX_TOOL_ROUNDS {
        let round = round_idx + 1;
        on_progress(AiProgress {
            round,
            max_rounds: MAX_TOOL_ROUNDS,
            phase: format!("Waiting for {}...", cfg.model.trim()),
            tokens: total_tokens,
            tok_per_sec: last_tps,
            stream_text: String::new(),
            tool_entry: None,
        });
        let payload = Json::obj(vec![
            ("model", Json::str(cfg.model.trim())),
            ("messages", Json::Array(messages.clone())),
            ("tools", tools.clone()),
            ("stream", Json::Bool(true)),
            (
                "stream_options",
                Json::obj(vec![("include_usage", Json::Bool(true))]),
            ),
        ]);
        let stats =
            post_chat_completions_stream(cfg, &payload, round, total_tokens, &mut on_progress)?;
        total_tokens += stats.tokens;
        if stats.tok_per_sec > 0.0 {
            last_tps = stats.tok_per_sec;
        }
        let msg = stats.message;
        let tool_calls = msg
            .get("tool_calls")
            .and_then(Json::as_array)
            .unwrap_or(&[]);
        if tool_calls.is_empty() {
            let reply = msg
                .get("content")
                .and_then(Json::as_str)
                .unwrap_or("(done)")
                .to_string();
            return Ok(AiTurnResult {
                reply,
                tool_log,
                updated_module: mutated.then_some(session.module),
                tokens: total_tokens,
                tok_per_sec: last_tps,
                elapsed_secs: turn_started.elapsed().as_secs_f64(),
            });
        }
        messages.push(msg.clone());
        for tc in tool_calls {
            let call_id = tc
                .get("id")
                .and_then(Json::as_str)
                .unwrap_or("call_0")
                .to_string();
            let func = tc.get("function").unwrap_or(&Json::Null);
            let name = func
                .get("name")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let args = match func.get("arguments") {
                Some(Json::Str(s)) => Json::parse(s).unwrap_or_else(|_| Json::obj(vec![])),
                Some(other) => other.clone(),
                None => Json::obj(vec![]),
            };
            let write_req = describe_file_write(&name, &args, &session.module);
            let outcome = execute_ai_tool_call(
                &mut session,
                &name,
                &args,
                round,
                total_tokens,
                last_tps,
                write_req.as_ref(),
                &mut confirm_write,
                &mut on_progress,
            );
            let (res, denied, tool_ms) = (outcome.res, outcome.denied, outcome.elapsed_ms);
            let is_read = crate::agent_api::is_stateless_tool(&name);
            let (entry, content) = match res {
                Ok(val) => {
                    if !is_read {
                        mutated = true;
                    }
                    (format!("[ok] {name} ({tool_ms}ms)"), val.to_json_string())
                }
                Err(e) => {
                    let mut fields = vec![("error", Json::str(e.clone()))];
                    if denied {
                        fields.push(("denied", Json::Bool(true)));
                    }
                    (
                        format!(
                            "{} {name} ({tool_ms}ms): {e}",
                            if denied { "[denied]" } else { "[err]" }
                        ),
                        Json::obj(fields).to_json_string(),
                    )
                }
            };
            tool_log.push(entry.clone());
            on_progress(AiProgress {
                round,
                max_rounds: MAX_TOOL_ROUNDS,
                phase: format!("Tool done: {name}"),
                tokens: total_tokens,
                tok_per_sec: last_tps,
                stream_text: String::new(),
                tool_entry: Some(entry),
            });
            messages.push(Json::obj(vec![
                ("role", Json::str("tool")),
                ("tool_call_id", Json::str(call_id)),
                ("content", Json::str(content)),
            ]));
        }
    }
    Ok(AiTurnResult {
        reply: format!("Completed {} tool round(s).", MAX_TOOL_ROUNDS),
        tool_log,
        updated_module: mutated.then_some(session.module),
        tokens: total_tokens,
        tok_per_sec: last_tps,
        elapsed_secs: turn_started.elapsed().as_secs_f64(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_config_roundtrips_cleanly() {
        let dir = std::env::temp_dir().join(format!("loomtrak_ai_cfg_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("ai_config");
        let cfg = AiConfig {
            base_url: "http://127.0.0.1:8080/v1".into(),
            model: "llama-3".into(),
            api_key: "sk-test-123".into(),
        };
        cfg.save(&path).unwrap();
        assert_eq!(AiConfig::load(&path), Some(cfg.clone()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        // Saving again (overwrite path) keeps the file private and intact.
        let updated = AiConfig {
            api_key: "sk-updated-456".into(),
            ..cfg
        };
        updated.save(&path).unwrap();
        assert_eq!(AiConfig::load(&path), Some(updated));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        // Newlines would corrupt the line-based config file.
        let bad = AiConfig {
            api_key: "sk-bad\ninjected = 1".into(),
            ..Default::default()
        };
        assert!(bad.save(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_config_debug_redacts_api_key() {
        let cfg = AiConfig {
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-4o-mini".into(),
            api_key: "sk-secret-value".into(),
        };
        let dbg = format!("{cfg:?}");
        assert!(
            !dbg.contains("sk-secret-value"),
            "key leaked in Debug: {dbg}"
        );
        assert!(dbg.contains("<redacted>"));
    }

    #[test]
    fn curl_auth_config_escapes_quotes_and_backslashes() {
        assert_eq!(
            curl_auth_config("sk-abc123"),
            "header = \"Authorization: Bearer sk-abc123\"\n"
        );
        assert_eq!(
            curl_auth_config("sk-\"weird\"\\key"),
            "header = \"Authorization: Bearer sk-\\\"weird\\\"\\\\key\"\n"
        );
    }

    #[test]
    fn private_temp_file_is_owner_only_and_cleaned_up() {
        let tmp = write_private_temp_file("loomtrak_ai_test", b"{\"prompt\":1}").unwrap();
        assert_eq!(fs::read(tmp.path()).unwrap(), b"{\"prompt\":1}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(tmp.path()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let path = tmp.path().to_path_buf();
        drop(tmp);
        assert!(!path.exists());
    }

    #[test]
    fn file_write_descriptions_cover_confirmable_tools() {
        let mut module = crate::model::Module::new(4);
        module.path = Some(PathBuf::from("/tmp/current.xm"));
        let project = describe_file_write(
            "save_song",
            &Json::parse(r#"{"path":"/tmp/demo.loomtrak"}"#).unwrap(),
            &module,
        )
        .unwrap();
        assert_eq!(project.tool, "save_song");
        assert_eq!(project.action, "Save song (.loomtrak project)");
        assert_eq!(project.path, "/tmp/demo.loomtrak");

        // Falls back to the current song path and labels non-project saves as XM.
        let fallback = describe_file_write("save_song", &Json::obj(vec![]), &module).unwrap();
        assert_eq!(fallback.action, "Save song (.xm module)");
        assert_eq!(fallback.path, "/tmp/current.xm");
        assert!(describe_file_write(
            "save_song",
            &Json::obj(vec![]),
            &crate::model::Module::new(4)
        )
        .is_none());

        let wav = describe_file_write(
            "export_wav",
            &Json::parse(r#"{"path":"/tmp/out.wav"}"#).unwrap(),
            &module,
        )
        .unwrap();
        assert_eq!(
            (wav.action.as_str(), wav.path.as_str()),
            ("Export WAV", "/tmp/out.wav")
        );
        let mod_export = describe_file_write(
            "export_mod",
            &Json::parse(r#"{"path":"/tmp/out.mod"}"#).unwrap(),
            &module,
        )
        .unwrap();
        assert_eq!(mod_export.action, "Export ProTracker MOD");
        let stems = describe_file_write(
            "export_stems",
            &Json::parse(r#"{"dir":"/tmp/stems"}"#).unwrap(),
            &module,
        )
        .unwrap();
        assert_eq!(
            (stems.action.as_str(), stems.path.as_str()),
            ("Export WAV stems into folder", "/tmp/stems")
        );
        assert!(describe_file_write("export_wav", &Json::obj(vec![]), &module).is_none());

        for read in [
            "get_song_summary",
            "get_pattern",
            "get_master_fx",
            "load_song",
            "set_song_meta",
        ] {
            assert!(
                describe_file_write(read, &Json::obj(vec![]), &module).is_none(),
                "{read}"
            );
            assert!(!is_file_write_tool(read), "{read}");
        }
        for write in [
            "save_song",
            "export_wav",
            "export_mod",
            "export_stems",
            "export_midi",
        ] {
            assert!(is_file_write_tool(write), "{write}");
        }
        let midi = describe_file_write(
            "export_midi",
            &Json::parse(r#"{"path":"/tmp/out.mid"}"#).unwrap(),
            &module,
        )
        .unwrap();
        assert_eq!(
            (midi.action.as_str(), midi.path.as_str()),
            ("Export Standard MIDI File", "/tmp/out.mid")
        );
    }

    #[test]
    fn file_writes_require_confirmation_and_denial_skips_the_write() {
        let dir = std::env::temp_dir().join(format!("loomtrak_ai_gate_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("denied.xm");
        // Build the JSON value directly so Windows backslashes are valid JSON.
        let args = Json::obj(vec![(
            "path",
            Json::str(target.to_string_lossy().to_string()),
        )]);
        let mut session = AgentSession::new(crate::model::Module::new(4));

        let mut seen = Vec::new();
        let mut progress = Vec::new();
        let request = describe_file_write("save_song", &args, &session.module);
        assert!(request.is_some());
        let outcome = execute_ai_tool_call(
            &mut session,
            "save_song",
            &args,
            1,
            0,
            0.0,
            request.as_ref(),
            &mut |req| {
                seen.push(req.clone());
                false
            },
            &mut |p| progress.push(p),
        );
        assert!(outcome.denied);
        assert!(!target.exists());
        assert!(outcome.res.is_err());
        assert_eq!(seen.len(), 1);
        assert!(seen[0].path.ends_with("denied.xm"));
        assert!(progress
            .iter()
            .any(|p| p.phase.starts_with("Confirm file write:")));

        // Approval runs the tool and creates the file.
        let approved = describe_file_write("save_song", &args, &session.module);
        let outcome = execute_ai_tool_call(
            &mut session,
            "save_song",
            &args,
            1,
            0,
            0.0,
            approved.as_ref(),
            &mut |_| true,
            &mut |_| {},
        );
        assert!(!outcome.denied);
        assert!(outcome.res.is_ok());
        assert!(target.exists());

        // Non-writing tools are not gated and never call the confirmer.
        let mut called = false;
        let outcome = execute_ai_tool_call(
            &mut session,
            "get_song_summary",
            &Json::obj(vec![]),
            1,
            0,
            0.0,
            None,
            &mut |_| {
                called = true;
                false
            },
            &mut |_| {},
        );
        assert!(!called);
        assert!(!outcome.denied);
        assert!(outcome.res.is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_keys_require_https_and_reject_newlines() {
        let cfg = AiConfig {
            base_url: "http://api.example.com/v1".into(),
            model: "m".into(),
            api_key: "sk-test".into(),
        };
        let err = post_chat_completions_stream(&cfg, &Json::obj(vec![]), 1, 0, &mut |_| {})
            .err()
            .unwrap();
        assert!(err.contains("https://"), "expected https hint: {err}");

        let bad_key = AiConfig {
            api_key: "sk-test\nheader = \"X-Evil: 1\"".into(),
            ..cfg
        };
        let err = post_chat_completions_stream(&bad_key, &Json::obj(vec![]), 1, 0, &mut |_| {})
            .err()
            .unwrap();
        assert!(err.contains("newline"), "expected newline error: {err}");
    }

    #[test]
    fn openai_tools_schema_wraps_all_agent_tools() {
        let schema = openai_tools_schema();
        let arr = schema.as_array().unwrap();
        assert!(arr.len() >= 20);
        assert_eq!(arr[0].get("type").and_then(Json::as_str), Some("function"));
        assert!(arr[0].get("function").and_then(|f| f.get("name")).is_some());
    }

    #[test]
    fn parse_sse_round_streams_text_tools_and_usage() {
        let sse = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"lo!\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"get_pat\",\"arguments\":\"{\\\"pat\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"name\":\"tern\",\"arguments\":\"tern\\\":0}\"}}]}}]}\n\n",
            "data: {\"choices\":[],\"usage\":{\"completion_tokens\":42},\"timings\":{\"predicted_per_second\":33.5}}\n\n",
            "data: [DONE]\n\n"
        );
        let mut updates = Vec::new();
        let (stats, raw) = parse_sse_round(sse.as_bytes(), 1, 0, &mut |p| updates.push(p)).unwrap();
        assert!(raw.is_empty());
        let stats = stats.expect("should parse SSE");
        assert_eq!(stats.tokens, 42);
        assert!((stats.tok_per_sec - 33.5).abs() < 0.01);
        assert_eq!(
            stats.message.get("content").and_then(Json::as_str),
            Some("Hello!")
        );
        let tcs = stats
            .message
            .get("tool_calls")
            .and_then(Json::as_array)
            .unwrap();
        assert_eq!(tcs.len(), 1);
        assert_eq!(
            tcs[0]
                .get("function")
                .and_then(|f| f.get("name"))
                .and_then(Json::as_str),
            Some("get_pattern")
        );
        assert_eq!(
            tcs[0]
                .get("function")
                .and_then(|f| f.get("arguments"))
                .and_then(Json::as_str),
            Some("{\"pattern\":0}")
        );
        assert!(!updates.is_empty());
    }

    #[test]
    fn parse_sse_round_falls_back_for_plain_json() {
        let plain = r#"{"choices":[{"message":{"role":"assistant","content":"ok"}}]}"#;
        let (stats, raw) = parse_sse_round(plain.as_bytes(), 1, 0, &mut |_| {}).unwrap();
        assert!(stats.is_none());
        assert!(raw.contains("\"content\":\"ok\""));
    }

    #[test]
    fn unconfigured_remote_and_unreachable_errors_guide_user_to_settings() {
        assert!(is_local_url("http://127.0.0.1:11434/v1"));
        assert!(is_local_url("http://localhost:8080/v1"));
        assert!(is_local_url("http://[::1]:1234/v1"));
        assert!(is_local_url("https://localhost:8443/v1"));
        assert!(!is_local_url("https://api.openai.com/v1"));
        // Look-alike remote hosts must not be mistaken for loopback.
        assert!(!is_local_url("http://localhost.evil.example/v1"));
        assert!(!is_local_url("http://127.0.0.1.evil.example/v1"));
        assert!(!is_local_url("http://localhost@evil.example/v1"));
        assert!(!is_local_url("http://[::1].evil.example/v1"));

        let remote_cfg = AiConfig {
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-4o-mini".into(),
            api_key: String::new(),
        };
        if std::env::var("LOOMTRAK_AI_API_KEY").is_err() && std::env::var("OPENAI_API_KEY").is_err()
        {
            let err =
                post_chat_completions_stream(&remote_cfg, &Json::obj(vec![]), 1, 0, &mut |_| {})
                    .err()
                    .unwrap();
            assert!(err.contains("SETTINGS"), "expected SETTINGS hint: {err}");
        }

        let local_err = friendly_connect_error(
            "http://127.0.0.1:11434/v1",
            "curl: (7) Failed to connect to 127.0.0.1 port 11434",
            Some(7),
        );
        assert!(local_err.contains("SCAN LOCAL AI"));
        assert!(local_err.contains("SETTINGS"));
    }
}
