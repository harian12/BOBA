use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex as AsyncMutex};
use uuid::Uuid;

use crate::commands::{AiStreamChunkEvent, DetectedAiProvider};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const THOUGHT_LEVELS: [&str; 4] = ["xhigh", "high", "medium", "low"];
const ACP_TIMEOUT_SECS: u64 = 300;
const MCP_TOOL_TIMEOUT_SECS: u64 = 300;
const INIT_TIMEOUT_SECS: u64 = 15;
pub const MODELS_TIMEOUT_SECS: u64 = 10;
const SCAN_MODELS_TIMEOUT_SECS: u64 = 4;
const MAX_THREAD_SESSIONS: usize = 20;
const MAX_HTTP_HEADER_BYTES: usize = 64 * 1024;
const MAX_HTTP_BODY_BYTES: usize = 4 * 1024 * 1024;
pub const MCP_SERVER_NAME: &str = "boba_server_tools";

#[derive(serde::Serialize, Clone, Debug)]
pub struct AiAntigravityMcpToolEvent {
    pub request_id: String,
    pub stream_id: String,
    pub thread_id: Option<String>,
    pub session_id: String,
    pub tool_name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug)]
struct McpToolResult {
    ok: bool,
    content: String,
}

#[derive(Clone, Debug)]
struct McpSessionContext {
    tools: Vec<Value>,
    tool_names: Vec<String>,
    active_turn: Option<McpActiveTurn>,
}

#[derive(Clone, Debug)]
struct McpActiveTurn {
    stream_id: String,
    thread_id: Option<String>,
    session_id: String,
    app: AppHandle,
}

/// Resolve the official unmodified `agy` CLI binary without reading any credentials.
pub fn resolve_agy_binary() -> Option<PathBuf> {
    let exe_name = if cfg!(target_os = "windows") {
        "agy.exe"
    } else {
        "agy"
    };

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
            #[cfg(target_os = "windows")]
            {
                let cmd_candidate = dir.join("agy.cmd");
                if cmd_candidate.is_file() {
                    return Some(cmd_candidate);
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            let p = Path::new(&local_app_data)
                .join("agy")
                .join("bin")
                .join("agy.exe");
            if p.is_file() {
                return Some(p);
            }
        }
        if let Ok(user_profile) = std::env::var("USERPROFILE") {
            let p = Path::new(&user_profile)
                .join(".local")
                .join("bin")
                .join("agy.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let p = Path::new(&home).join(".local").join("bin").join("agy");
            if p.is_file() {
                return Some(p);
            }
        }
        for fixed in ["/usr/local/bin/agy", "/opt/homebrew/bin/agy"] {
            let p = PathBuf::from(fixed);
            if p.is_file() {
                return Some(p);
            }
        }
    }

    None
}

/// Split an `agy` model ID like `gemini-4-hydrogen-high` into (`gemini-4-hydrogen`, Some("high")).
pub fn split_model_and_thought(model_id: &str) -> (String, Option<String>) {
    let trimmed = model_id.trim();
    if trimmed.is_empty() {
        return (String::new(), None);
    }
    for level in THOUGHT_LEVELS {
        let suffix = format!("-{}", level);
        if let Some(base) = trimmed.strip_suffix(&suffix) {
            if !base.is_empty() {
                return (base.to_string(), Some(level.to_string()));
            }
        }
    }
    (trimmed.to_string(), None)
}

/// Parse tab-separated output of `agy models` into ordered unique model IDs.
pub fn parse_agy_models_output(stdout: &str) -> Vec<String> {
    let mut models = Vec::new();
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("Fetching") {
            continue;
        }
        let id = line.split('\t').next().unwrap_or("").trim();
        if id.is_empty() || id.contains(' ') {
            continue;
        }
        if !models.iter().any(|existing: &String| existing == id) {
            models.push(id.to_string());
        }
    }
    models
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct SessionConfigState {
    mode: Option<String>,
    model: Option<String>,
    thought_level: Option<String>,
}

/// Parse initial `configOptions` / `modes.currentModeId` from `session/new` result
/// so we skip redundant `session/set_config_option` RPC roundtrips.
fn parse_initial_config_options(result: &Value) -> SessionConfigState {
    let mut state = SessionConfigState::default();

    if let Some(mode_id) = result
        .get("modes")
        .and_then(|m| m.get("currentModeId"))
        .and_then(|v| v.as_str())
    {
        state.mode = Some(mode_id.to_string());
    }

    if let Some(opts) = result.get("configOptions").and_then(|v| v.as_array()) {
        for opt in opts {
            let id = opt.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let current = opt
                .get("currentValue")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            match id {
                "mode" if current.is_some() => state.mode = current,
                "model" if current.is_some() => state.model = current,
                "thought_level" if current.is_some() => state.thought_level = current,
                _ => {}
            }
        }
    }

    state
}

/// Extract streamed assistant text chunk from an ACP `session/update` params object.
pub fn extract_agent_message_text(params: &Value) -> Option<String> {
    let update = params.get("update")?;
    let kind = update
        .get("sessionUpdate")
        .or_else(|| update.get("type"))
        .and_then(|v| v.as_str())?;
    if kind != "agent_message_chunk" {
        return None;
    }
    let content = update.get("content")?;
    if let Some(text) = content.as_str() {
        return Some(text.to_string());
    }
    if let Some(text) = content.get("text").and_then(|v| v.as_str()) {
        return Some(text.to_string());
    }
    None
}

/// Check whether an ACP `session/request_permission` belongs specifically to BOBA's
/// registered MCP server (`boba_server_tools`). Every local shell/file request returns false.
pub fn is_boba_mcp_permission_request(params: &Value, known_tools: &[String]) -> bool {
    let Some(tool_call) = params.get("toolCall") else {
        return false;
    };
    let haystack = tool_call.to_string().to_lowercase();
    if haystack.contains(MCP_SERVER_NAME) {
        return true;
    }
    // Check explicit MCP prefix + registered tool name (never match bare local names like read_file).
    let title = tool_call
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_lowercase();
    if title.contains("mcp") {
        return known_tools
            .iter()
            .any(|name| !name.is_empty() && title.contains(&name.to_lowercase()));
    }
    false
}

/// Build a safe deny/cancel response for `session/request_permission`.
/// BOBA never auto-approves local file/terminal actions requested by `agy`.
pub fn build_permission_deny_response(id: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": {
            "outcome": {
                "outcome": "cancelled"
            }
        }
    })
}

/// Build an `allow_once` response ONLY for calls that belong to BOBA's own MCP server
/// (actual user approval & Plan/Build guards run inside BOBA's `executeTool`).
pub fn build_permission_allow_once_response(id: Value, params: &Value) -> Value {
    let opt_id = params
        .get("options")
        .and_then(|v| v.as_array())
        .and_then(|opts| {
            opts.iter()
                .find(|o| o.get("kind").and_then(|k| k.as_str()) == Some("allow_once"))
                .or_else(|| {
                    opts.iter().find(|o| {
                        o.get("optionId")
                            .and_then(|s| s.as_str())
                            .map(|s| s.to_lowercase().contains("allow"))
                            .unwrap_or(false)
                    })
                })
                .and_then(|o| o.get("optionId").and_then(|s| s.as_str()))
        });

    if let Some(option_id) = opt_id {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "outcome": {
                    "outcome": "selected",
                    "optionId": option_id
                }
            }
        })
    } else {
        build_permission_deny_response(id)
    }
}

fn sandbox_cwd() -> PathBuf {
    let dir = std::env::temp_dir().join("boba-antigravity-acp");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn configure_hidden_command(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd;
}

fn emit_stream_error(app: &AppHandle, stream_id: &str, err: &str) {
    let _ = app.emit(
        "ai-stream-event",
        AiStreamChunkEvent {
            stream_id: stream_id.to_string(),
            chunk: None,
            done: true,
            error: Some(err.to_string()),
        },
    );
}

fn emit_stream_done(app: &AppHandle, stream_id: &str) {
    let _ = app.emit(
        "ai-stream-event",
        AiStreamChunkEvent {
            stream_id: stream_id.to_string(),
            chunk: None,
            done: true,
            error: None,
        },
    );
}

/// Run `agy models` to dynamically list models available to the signed-in user.
pub async fn fetch_models_with_timeout(timeout_secs: u64) -> Result<Vec<String>, String> {
    let bin = resolve_agy_binary().ok_or_else(|| {
        "Antigravity CLI (agy) tidak ditemukan di laptop ini. Pastikan `agy` sudah terpasang dan ada di PATH.".to_string()
    })?;

    let mut cmd = Command::new(&bin);
    cmd.arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    configure_hidden_command(&mut cmd);

    let output = tokio::time::timeout(std::time::Duration::from_secs(timeout_secs), cmd.output())
        .await
        .map_err(|_| {
            "Timeout saat menjalankan `agy models`. Pastikan Anda sudah login (`agy login`)."
                .to_string()
        })?
        .map_err(|e| format!("Gagal menjalankan `agy models`: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let msg = if stderr.is_empty() {
            "Perintah `agy models` gagal. Pastikan Anda sudah login dengan `agy login`."
                .to_string()
        } else {
            format!("`agy models` gagal: {}", stderr)
        };
        return Err(msg);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let models = parse_agy_models_output(&stdout);
    if models.is_empty() {
        return Err(
            "Tidak ada model Antigravity yang ditemukan. Pastikan akun Anda sudah login via `agy login`."
                .to_string(),
        );
    }
    Ok(models)
}

/// Detect local Antigravity CLI for BOBA Auto-Scan without inspecting any OAuth/token files.
pub async fn detect_local_provider() -> Option<DetectedAiProvider> {
    let _bin = resolve_agy_binary()?;

    let models = fetch_models_with_timeout(SCAN_MODELS_TIMEOUT_SECS)
        .await
        .unwrap_or_default();
    let default_model = if models.iter().any(|m| m == "gemini-helium-high") {
        "gemini-helium-high".to_string()
    } else {
        models.first().cloned().unwrap_or_default()
    };

    Some(DetectedAiProvider {
        id: "antigravity_acp_local".to_string(),
        name: "Antigravity ACP (Lokal PC)".to_string(),
        provider_type: "antigravity".to_string(),
        base_url: "acp://local".to_string(),
        api_key: String::new(),
        model: default_model,
        available_models: models,
        source: "Antigravity CLI (ACP Resmi)".to_string(),
    })
}

// ---------------------------------------------------------------------------
// Embedded Loopback HTTP MCP Server (127.0.0.1:0 + random Bearer token)
// ---------------------------------------------------------------------------

struct McpBridge {
    port: u16,
    token: String,
    sessions: Mutex<HashMap<String, McpSessionContext>>,
    pending_calls: Mutex<HashMap<String, (String, oneshot::Sender<McpToolResult>)>>,
    alive: Arc<AtomicBool>,
}

impl McpBridge {
    async fn start(alive: Arc<AtomicBool>) -> Result<Arc<Self>, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Gagal membuka MCP loopback server: {}", e))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Gagal membaca port MCP loopback: {}", e))?
            .port();
        let token = Uuid::new_v4().to_string();

        let bridge = Arc::new(Self {
            port,
            token,
            sessions: Mutex::new(HashMap::new()),
            pending_calls: Mutex::new(HashMap::new()),
            alive,
        });

        let accept_bridge = bridge.clone();
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        if !accept_bridge.alive.load(Ordering::SeqCst) {
                            break;
                        }
                        let conn_bridge = accept_bridge.clone();
                        tokio::spawn(async move {
                            let _ = handle_mcp_http_connection(stream, conn_bridge).await;
                        });
                    }
                    Err(_) => break,
                }
            }
        });

        Ok(bridge)
    }

    fn mcp_server_entry(&self, mcp_key: &str) -> Value {
        json!({
            "type": "http",
            "name": MCP_SERVER_NAME,
            "url": format!("http://127.0.0.1:{}/mcp/{}", self.port, mcp_key),
            "headers": [
                {
                    "name": "Authorization",
                    "value": format!("Bearer {}", self.token)
                }
            ]
        })
    }

    fn all_known_tool_names(&self) -> Vec<String> {
        let guard = self.sessions.lock();
        let mut names = Vec::new();
        for ctx in guard.values() {
            for n in &ctx.tool_names {
                if !names.contains(n) {
                    names.push(n.clone());
                }
            }
        }
        names
    }

    fn resolve_tool_call(&self, request_id: &str, ok: bool, content: String) {
        if let Some((_stream_id, tx)) = self.pending_calls.lock().remove(request_id) {
            let _ = tx.send(McpToolResult { ok, content });
        }
    }

    fn cancel_stream_calls(&self, stream_id: &str) {
        let mut pending = self.pending_calls.lock();
        let to_cancel: Vec<String> = pending
            .iter()
            .filter(|(_, (sid, _))| sid == stream_id)
            .map(|(req_id, _)| req_id.clone())
            .collect();
        for req_id in to_cancel {
            if let Some((_, tx)) = pending.remove(&req_id) {
                let _ = tx.send(McpToolResult {
                    ok: false,
                    content: "Aksi dibatalkan oleh pengguna.".to_string(),
                });
            }
        }
    }
}

async fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    stream.write_all(header.as_bytes()).await?;
    if !body.is_empty() {
        stream.write_all(body).await?;
    }
    stream.flush().await
}

async fn read_http_request(
    stream: &mut TcpStream,
) -> Option<(String, String, HashMap<String, String>, Vec<u8>)> {
    let mut reader = BufReader::new(stream);
    let mut header_bytes = 0usize;

    let mut request_line = String::new();
    let n = reader.read_line(&mut request_line).await.ok()?;
    if n == 0 {
        return None;
    }
    header_bytes += n;
    let mut parts = request_line.trim_end().split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).await.ok()?;
        if n == 0 {
            return None;
        }
        header_bytes += n;
        if header_bytes > MAX_HTTP_HEADER_BYTES {
            return None;
        }
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }

    let is_chunked = headers
        .get("transfer-encoding")
        .map(|v| v.to_lowercase().contains("chunked"))
        .unwrap_or(false);

    let mut body = Vec::new();
    if is_chunked {
        loop {
            let mut size_line = String::new();
            let n = reader.read_line(&mut size_line).await.ok()?;
            if n == 0 {
                return None;
            }
            let size_hex = size_line.trim().split(';').next().unwrap_or("0").trim();
            let chunk_size = usize::from_str_radix(size_hex, 16).ok()?;
            if chunk_size == 0 {
                let mut trailer = String::new();
                let _ = reader.read_line(&mut trailer).await;
                break;
            }
            if body.len().saturating_add(chunk_size) > MAX_HTTP_BODY_BYTES {
                return None;
            }
            let mut chunk = vec![0u8; chunk_size];
            reader.read_exact(&mut chunk).await.ok()?;
            body.extend_from_slice(&chunk);
            let mut crlf = [0u8; 2];
            let _ = reader.read_exact(&mut crlf).await;
        }
    } else if let Some(len_str) = headers.get("content-length") {
        let len = len_str.parse::<usize>().ok()?;
        if len > MAX_HTTP_BODY_BYTES {
            return None;
        }
        if len > 0 {
            body = vec![0u8; len];
            reader.read_exact(&mut body).await.ok()?;
        }
    }

    Some((method, path, headers, body))
}

async fn handle_mcp_http_connection(mut stream: TcpStream, bridge: Arc<McpBridge>) -> Result<(), ()> {
    let Some((method, raw_path, headers, body)) = read_http_request(&mut stream).await else {
        return Ok(());
    };

    let expected_auth = format!("Bearer {}", bridge.token);
    if headers.get("authorization").map(|s| s.as_str()) != Some(expected_auth.as_str()) {
        let _ = write_http_response(&mut stream, "401 Unauthorized", "text/plain", b"Unauthorized")
            .await;
        return Ok(());
    }

    let path = raw_path.split('?').next().unwrap_or(&raw_path);
    let Some(mcp_key) = path.strip_prefix("/mcp/").filter(|k| !k.is_empty()) else {
        let _ = write_http_response(&mut stream, "404 Not Found", "text/plain", b"Not Found").await;
        return Ok(());
    };

    match method.as_str() {
        "OPTIONS" => {
            let _ = write_http_response(&mut stream, "204 No Content", "text/plain", b"").await;
            return Ok(());
        }
        "GET" | "DELETE" => {
            let _ = write_http_response(
                &mut stream,
                "405 Method Not Allowed",
                "text/plain",
                b"Method Not Allowed",
            )
            .await;
            return Ok(());
        }
        "POST" => {}
        _ => {
            let _ = write_http_response(
                &mut stream,
                "405 Method Not Allowed",
                "text/plain",
                b"Method Not Allowed",
            )
            .await;
            return Ok(());
        }
    }

    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        let err = json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": { "code": -32700, "message": "Parse error" }
        });
        let bytes = serde_json::to_vec(&err).unwrap_or_default();
        let _ = write_http_response(&mut stream, "400 Bad Request", "application/json", &bytes).await;
        return Ok(());
    };

    let rpc_method = msg.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let req_id = msg.get("id").cloned();

    // Notifications (no `id`) get 202 Accepted per MCP Streamable HTTP spec.
    if req_id.is_none() || req_id.as_ref() == Some(&Value::Null) {
        let _ = write_http_response(&mut stream, "202 Accepted", "text/plain", b"").await;
        return Ok(());
    }
    let id = req_id.unwrap();

    let resp = match rpc_method {
        "server/discover" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": MCP_SERVER_NAME,
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        }),
        "initialize" => {
            let proto = msg
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(|v| v.as_str())
                .unwrap_or("2025-03-26");
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": proto,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": MCP_SERVER_NAME,
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            })
        }
        "tools/list" => {
            let tools = bridge
                .sessions
                .lock()
                .get(mcp_key)
                .map(|c| c.tools.clone())
                .unwrap_or_default();
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tools }
            })
        }
        "tools/call" => {
            let params = msg.get("params").unwrap_or(&Value::Null);
            let tool_name = params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

            let active_turn = bridge
                .sessions
                .lock()
                .get(mcp_key)
                .and_then(|c| c.active_turn.clone());

            if let Some(turn) = active_turn {
                // Forward execution to BOBA's existing `executeTool` + safety/approval layer via Tauri event.
                let request_id = format!("mcp_{}", Uuid::new_v4().simple());
                let (tx, rx) = oneshot::channel();
                bridge
                    .pending_calls
                    .lock()
                    .insert(request_id.clone(), (turn.stream_id.clone(), tx));

                let emit_res = turn.app.emit(
                    "ai-antigravity-mcp-tool",
                    AiAntigravityMcpToolEvent {
                        request_id: request_id.clone(),
                        stream_id: turn.stream_id.clone(),
                        thread_id: turn.thread_id.clone(),
                        session_id: turn.session_id.clone(),
                        tool_name,
                        arguments,
                    },
                );

                let tool_res = if emit_res.is_err() {
                    bridge.pending_calls.lock().remove(&request_id);
                    McpToolResult {
                        ok: false,
                        content: "Gagal mengirim permintaan tool ke UI BOBA.".to_string(),
                    }
                } else {
                    match tokio::time::timeout(
                        std::time::Duration::from_secs(MCP_TOOL_TIMEOUT_SECS),
                        rx,
                    )
                    .await
                    {
                        Ok(Ok(r)) => r,
                        Ok(Err(_)) => McpToolResult {
                            ok: false,
                            content: "Eksekusi tool dibatalkan.".to_string(),
                        },
                        Err(_) => {
                            bridge.pending_calls.lock().remove(&request_id);
                            McpToolResult {
                                ok: false,
                                content: format!(
                                    "Timeout menunggu eksekusi/persetujuan tool ({} detik).",
                                    MCP_TOOL_TIMEOUT_SECS
                                ),
                            }
                        }
                    }
                };

                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": tool_res.content }],
                        "isError": !tool_res.ok
                    }
                })
            } else {
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": "Tidak ada giliran chat BOBA yang aktif untuk menjalankan tool." }],
                        "isError": true
                    }
                })
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {}", rpc_method) }
        }),
    };

    let bytes = serde_json::to_vec(&resp).unwrap_or_default();
    let _ = write_http_response(&mut stream, "200 OK", "application/json", &bytes).await;
    Ok(())
}

// ---------------------------------------------------------------------------
// ACP Process & Session Manager
// ---------------------------------------------------------------------------

struct ActiveStreamSink {
    stream_id: String,
    app: AppHandle,
}

struct AcpProcess {
    _child: AsyncMutex<Child>,
    stdin: Arc<AsyncMutex<ChildStdin>>,
    next_id: AtomicU64,
    pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>,
    sinks: Arc<Mutex<HashMap<String, ActiveStreamSink>>>,
    alive: Arc<AtomicBool>,
    session_configs: Mutex<HashMap<String, SessionConfigState>>,
    mcp_bridge: Arc<McpBridge>,
}

impl AcpProcess {
    async fn spawn_and_init() -> Result<Arc<Self>, String> {
        let bin = resolve_agy_binary().ok_or_else(|| {
            "Antigravity CLI (agy) tidak ditemukan. Pastikan `agy` terpasang dan tersedia di PATH."
                .to_string()
        })?;

        let alive = Arc::new(AtomicBool::new(true));
        let mcp_bridge = McpBridge::start(alive.clone()).await?;

        let mut cmd = Command::new(&bin);
        cmd.args(["acp", "--stdio"])
            .current_dir(sandbox_cwd())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        configure_hidden_command(&mut cmd);

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Gagal menjalankan `agy acp --stdio`: {}", e))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Gagal membuka stdin proses Antigravity ACP.".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Gagal membuka stdout proses Antigravity ACP.".to_string())?;

        let stdin_arc = Arc::new(AsyncMutex::new(stdin));
        let pending: Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let sinks: Arc<Mutex<HashMap<String, ActiveStreamSink>>> =
            Arc::new(Mutex::new(HashMap::new()));

        let reader_stdin = stdin_arc.clone();
        let reader_pending = pending.clone();
        let reader_sinks = sinks.clone();
        let reader_alive = alive.clone();
        let reader_mcp = mcp_bridge.clone();

        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
                    continue;
                };

                if let Some(method) = msg.get("method").and_then(|v| v.as_str()) {
                    if method == "session/update" {
                        if let Some(params) = msg.get("params") {
                            let acp_sid = params
                                .get("sessionId")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if let Some(text) = extract_agent_message_text(params) {
                                let target = {
                                    let guard = reader_sinks.lock();
                                    guard
                                        .get(acp_sid)
                                        .map(|sink| (sink.app.clone(), sink.stream_id.clone()))
                                };
                                if let Some((app, stream_id)) = target {
                                    let _ = app.emit(
                                        "ai-stream-event",
                                        AiStreamChunkEvent {
                                            stream_id,
                                            chunk: Some(text),
                                            done: false,
                                            error: None,
                                        },
                                    );
                                }
                            }
                        }
                        continue;
                    }

                    if let Some(req_id) = msg.get("id").cloned() {
                        let reply = if method == "session/request_permission" {
                            let params = msg.get("params").unwrap_or(&Value::Null);
                            let known_tools = reader_mcp.all_known_tool_names();
                            if is_boba_mcp_permission_request(params, &known_tools) {
                                // Only delegate BOBA's own MCP tools; BOBA's `executeTool` enforces
                                // Plan/Build, Confirm/Auto, dangerous-command & SSH-key guards.
                                build_permission_allow_once_response(req_id, params)
                            } else {
                                // Strictly deny every local laptop shell/file permission request.
                                build_permission_deny_response(req_id)
                            }
                        } else {
                            json!({
                                "jsonrpc": "2.0",
                                "id": req_id,
                                "error": {
                                    "code": -32601,
                                    "message": "Method not supported by BOBA ACP UI wrapper"
                                }
                            })
                        };
                        if let Ok(serialized) = serde_json::to_string(&reply) {
                            let mut guard = reader_stdin.lock().await;
                            let _ = guard.write_all(serialized.as_bytes()).await;
                            let _ = guard.write_all(b"\n").await;
                            let _ = guard.flush().await;
                        }
                    }
                    continue;
                }

                if let Some(id) = msg.get("id").and_then(|v| v.as_u64()) {
                    let sender = reader_pending.lock().remove(&id);
                    if let Some(tx) = sender {
                        let _ = tx.send(msg);
                    }
                }
            }

            reader_alive.store(false, Ordering::SeqCst);
            let drained: Vec<oneshot::Sender<Value>> =
                reader_pending.lock().drain().map(|(_, tx)| tx).collect();
            for tx in drained {
                let _ = tx.send(json!({
                    "error": {
                        "message": "Proses Antigravity ACP berhenti tak terduga."
                    }
                }));
            }
            let mcp_drained: Vec<(String, oneshot::Sender<McpToolResult>)> =
                reader_mcp.pending_calls.lock().drain().map(|(_, v)| v).collect();
            for (_, tx) in mcp_drained {
                let _ = tx.send(McpToolResult {
                    ok: false,
                    content: "Proses Antigravity ACP berhenti.".to_string(),
                });
            }
        });

        let proc = Arc::new(Self {
            _child: AsyncMutex::new(child),
            stdin: stdin_arc,
            next_id: AtomicU64::new(1),
            pending,
            sinks,
            alive,
            session_configs: Mutex::new(HashMap::new()),
            mcp_bridge,
        });

        let init_params = json!({
            "protocolVersion": 1,
            "clientInfo": {
                "name": "boba-desktop",
                "version": env!("CARGO_PKG_VERSION")
            },
            "capabilities": {
                "fs": {
                    "readTextFile": false,
                    "writeTextFile": false
                },
                "terminal": false
            }
        });

        let init_res = tokio::time::timeout(
            std::time::Duration::from_secs(INIT_TIMEOUT_SECS),
            proc.request("initialize", init_params),
        )
        .await
        .map_err(|_| "Timeout saat inisialisasi Antigravity ACP server.".to_string())??;

        if init_res.get("error").is_some() {
            return Err(extract_rpc_error(&init_res));
        }

        Ok(proc)
    }

    async fn send_raw(&self, payload: &Value) -> Result<(), String> {
        let line = serde_json::to_string(payload)
            .map_err(|e| format!("Gagal serialize JSON-RPC: {}", e))?;
        let mut guard = self.stdin.lock().await;
        guard
            .write_all(line.as_bytes())
            .await
            .map_err(|e| format!("Gagal menulis ke Antigravity ACP: {}", e))?;
        guard
            .write_all(b"\n")
            .await
            .map_err(|e| format!("Gagal menulis newline ke Antigravity ACP: {}", e))?;
        guard
            .flush()
            .await
            .map_err(|e| format!("Gagal flush Antigravity ACP stdin: {}", e))?;
        Ok(())
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(id, tx);

        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });

        if let Err(e) = self.send_raw(&payload).await {
            self.pending.lock().remove(&id);
            return Err(e);
        }

        rx.await
            .map_err(|_| "Koneksi ke proses Antigravity ACP terputus.".to_string())
    }

    async fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        let payload = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        });
        self.send_raw(&payload).await
    }

    async fn set_config_option(
        &self,
        acp_sid: &str,
        config_id: &str,
        value: &str,
    ) -> Result<(), String> {
        let res = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            self.request(
                "session/set_config_option",
                json!({
                    "sessionId": acp_sid,
                    "configId": config_id,
                    "value": value
                }),
            ),
        )
        .await
        .map_err(|_| format!("Timeout mengatur opsi ACP '{}'", config_id))??;

        if res.get("error").is_some() {
            return Err(extract_rpc_error(&res));
        }
        Ok(())
    }

    fn close_session_background(self: &Arc<Self>, acp_sid: String, mcp_key: Option<String>) {
        self.session_configs.lock().remove(&acp_sid);
        if let Some(key) = mcp_key {
            self.mcp_bridge.sessions.lock().remove(&key);
        }
        if !self.alive.load(Ordering::SeqCst) {
            return;
        }
        let proc = self.clone();
        tokio::spawn(async move {
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                proc.request("session/close", json!({ "sessionId": acp_sid })),
            )
            .await;
        });
    }
}

fn extract_rpc_error(msg: &Value) -> String {
    if let Some(err) = msg.get("error") {
        if let Some(s) = err.get("message").and_then(|v| v.as_str()) {
            return s.to_string();
        }
        return err.to_string();
    }
    "Antigravity ACP mengembalikan error yang tidak diketahui.".to_string()
}

struct ThreadSessionEntry {
    acp_sid: String,
    mcp_key: Option<String>,
}

struct AcpState {
    proc: Option<Arc<AcpProcess>>,
    thread_sessions: HashMap<String, ThreadSessionEntry>,
    session_order: VecDeque<String>,
}

fn record_thread_session(
    thread_sessions: &mut HashMap<String, ThreadSessionEntry>,
    session_order: &mut VecDeque<String>,
    key: String,
    entry: ThreadSessionEntry,
    max_sessions: usize,
) -> Option<ThreadSessionEntry> {
    session_order.retain(|k| k != &key);
    session_order.push_back(key.clone());
    thread_sessions.insert(key, entry);

    if thread_sessions.len() > max_sessions {
        if let Some(oldest_key) = session_order.pop_front() {
            return thread_sessions.remove(&oldest_key);
        }
    }
    None
}

fn touch_thread_session(session_order: &mut VecDeque<String>, key: &str) {
    if let Some(pos) = session_order.iter().position(|k| k == key) {
        if pos + 1 != session_order.len() {
            if let Some(k) = session_order.remove(pos) {
                session_order.push_back(k);
            }
        }
    }
}

pub struct AntigravityAcpManager {
    state: AsyncMutex<AcpState>,
    active_cancels: Arc<Mutex<HashMap<String, (String, Arc<AsyncMutex<ChildStdin>>)>>>,
    cancelled_streams: Arc<Mutex<HashSet<String>>>,
}

impl Default for AntigravityAcpManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AntigravityAcpManager {
    pub fn new() -> Self {
        Self {
            state: AsyncMutex::new(AcpState {
                proc: None,
                thread_sessions: HashMap::new(),
                session_order: VecDeque::new(),
            }),
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
            cancelled_streams: Arc::new(Mutex::new(HashSet::new())),
        }
    }

    pub async fn resolve_mcp_tool_result(
        &self,
        request_id: &str,
        ok: bool,
        content: String,
    ) -> Result<(), String> {
        let proc_opt = self.state.lock().await.proc.clone();
        if let Some(proc) = proc_opt {
            proc.mcp_bridge
                .resolve_tool_call(request_id, ok, content);
        }
        Ok(())
    }

    pub async fn cancel_stream(&self, stream_id: &str) -> Result<(), String> {
        let proc_opt = self.state.lock().await.proc.clone();
        if let Some(proc) = proc_opt {
            proc.mcp_bridge.cancel_stream_calls(stream_id);
        }

        let active = self.active_cancels.lock().remove(stream_id);
        if let Some((acp_sid, stdin)) = active {
            let payload = json!({
                "jsonrpc": "2.0",
                "method": "session/cancel",
                "params": {
                    "sessionId": acp_sid
                }
            });
            if let Ok(line) = serde_json::to_string(&payload) {
                let mut guard = stdin.lock().await;
                let _ = guard.write_all(line.as_bytes()).await;
                let _ = guard.write_all(b"\n").await;
                let _ = guard.flush().await;
            }
        } else {
            self.cancelled_streams.lock().insert(stream_id.to_string());
        }
        Ok(())
    }

    pub async fn close_thread_session(&self, thread_id: &str) -> Result<(), String> {
        let (proc_opt, entry_opt) = {
            let mut st = self.state.lock().await;
            st.session_order.retain(|k| k != thread_id);
            (st.proc.clone(), st.thread_sessions.remove(thread_id))
        };
        if let (Some(proc), Some(entry)) = (proc_opt, entry_opt) {
            proc.close_session_background(entry.acp_sid, entry.mcp_key);
        }
        Ok(())
    }

    async fn get_or_spawn_proc(&self) -> Result<Arc<AcpProcess>, String> {
        let mut st = self.state.lock().await;
        let needs_spawn = match st.proc.as_ref() {
            Some(p) => !p.alive.load(Ordering::SeqCst),
            None => true,
        };
        if needs_spawn {
            let new_proc = AcpProcess::spawn_and_init().await?;
            st.thread_sessions.clear();
            st.session_order.clear();
            st.proc = Some(new_proc.clone());
            return Ok(new_proc);
        }
        Ok(st.proc.as_ref().expect("ACP process alive").clone())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn stream_prompt(
        &self,
        app: AppHandle,
        stream_id: String,
        model: String,
        prompt: String,
        system_context: Option<String>,
        thread_id: Option<String>,
        session_id: Option<String>,
        tools: Option<Vec<Value>>,
    ) -> Result<(), String> {
        let proc = match self.get_or_spawn_proc().await {
            Ok(p) => p,
            Err(e) => {
                self.cancelled_streams.lock().remove(&stream_id);
                emit_stream_error(&app, &stream_id, &e);
                return Err(e);
            }
        };

        if self.cancelled_streams.lock().remove(&stream_id) {
            emit_stream_done(&app, &stream_id);
            return Ok(());
        }

        let persistent_key = thread_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let target_session_id = session_id
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let mcp_tools = tools.unwrap_or_default();
        let has_mcp = !mcp_tools.is_empty();
        let tool_names: Vec<String> = mcp_tools
            .iter()
            .filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .collect();

        // Reuse existing ACP session only if its MCP attachment matches `has_mcp`.
        let existing_entry = if let Some(ref key) = persistent_key {
            let mut st = self.state.lock().await;
            let matches = st
                .thread_sessions
                .get(key)
                .map(|e| e.mcp_key.is_some() == has_mcp)
                .unwrap_or(false);
            if matches {
                touch_thread_session(&mut st.session_order, key);
                st.thread_sessions
                    .get(key)
                    .map(|e| (e.acp_sid.clone(), e.mcp_key.clone()))
            } else if let Some(old) = st.thread_sessions.remove(key) {
                st.session_order.retain(|k| k != key);
                proc.close_session_background(old.acp_sid, old.mcp_key);
                None
            } else {
                None
            }
        } else {
            None
        };

        let (acp_sid, mcp_key_opt, is_new_session) = if let Some((sid, mk)) = existing_entry {
            (sid, mk, false)
        } else {
            let mcp_key = if has_mcp {
                let k = Uuid::new_v4().simple().to_string();
                proc.mcp_bridge.sessions.lock().insert(
                    k.clone(),
                    McpSessionContext {
                        tools: mcp_tools.clone(),
                        tool_names: tool_names.clone(),
                        active_turn: None,
                    },
                );
                Some(k)
            } else {
                None
            };

            let mcp_servers = if let Some(ref k) = mcp_key {
                json!([proc.mcp_bridge.mcp_server_entry(k)])
            } else {
                json!([])
            };

            let (sid, initial_cfg) =
                match create_acp_session(&proc, &app, &stream_id, mcp_servers).await {
                    Ok(v) => v,
                    Err(e) => {
                        if let Some(ref k) = mcp_key {
                            proc.mcp_bridge.sessions.lock().remove(k);
                        }
                        self.cancelled_streams.lock().remove(&stream_id);
                        return Err(e);
                    }
                };
            proc.session_configs.lock().insert(sid.clone(), initial_cfg);
            if let Some(ref key) = persistent_key {
                let evicted = {
                    let mut st_guard = self.state.lock().await;
                    let st = &mut *st_guard;
                    record_thread_session(
                        &mut st.thread_sessions,
                        &mut st.session_order,
                        key.clone(),
                        ThreadSessionEntry {
                            acp_sid: sid.clone(),
                            mcp_key: mcp_key.clone(),
                        },
                        MAX_THREAD_SESSIONS,
                    )
                };
                if let Some(old) = evicted {
                    proc.close_session_background(old.acp_sid, old.mcp_key);
                }
            }
            (sid, mcp_key, true)
        };

        // Keep MCP tool definitions & active turn routing fresh before `session/prompt`.
        if let Some(ref k) = mcp_key_opt {
            let mut guard = proc.mcp_bridge.sessions.lock();
            if let Some(ctx) = guard.get_mut(k) {
                ctx.tools = mcp_tools;
                ctx.tool_names = tool_names;
                ctx.active_turn = Some(McpActiveTurn {
                    stream_id: stream_id.clone(),
                    thread_id: persistent_key.clone(),
                    session_id: target_session_id,
                    app: app.clone(),
                });
            }
        }

        if self.cancelled_streams.lock().remove(&stream_id) {
            if let Some(ref k) = mcp_key_opt {
                if let Some(ctx) = proc.mcp_bridge.sessions.lock().get_mut(k) {
                    ctx.active_turn = None;
                }
            }
            if persistent_key.is_none() {
                proc.close_session_background(acp_sid, mcp_key_opt);
            }
            emit_stream_done(&app, &stream_id);
            return Ok(());
        }

        // Only send `set_config_option` when current session state differs (saves 1-3 RPCs).
        // With BOBA MCP tools attached, use `default` mode so `agy` invokes our MCP tools directly;
        // local laptop actions remain blocked via `fs: false`, `terminal: false`, and permission denial.
        // Without MCP tools (ephemeral/compaction), keep `plan` mode.
        let target_mode = if has_mcp { "default" } else { "plan" };
        let current_cfg = proc
            .session_configs
            .lock()
            .get(&acp_sid)
            .cloned()
            .unwrap_or_default();
        let mut updated_cfg = current_cfg.clone();

        if current_cfg.mode.as_deref() != Some(target_mode) {
            if proc
                .set_config_option(&acp_sid, "mode", target_mode)
                .await
                .is_ok()
            {
                updated_cfg.mode = Some(target_mode.to_string());
            }
        }

        let (desired_model, desired_thought) = split_model_and_thought(&model);
        if !desired_model.is_empty() && current_cfg.model.as_deref() != Some(desired_model.as_str())
        {
            if proc
                .set_config_option(&acp_sid, "model", &desired_model)
                .await
                .is_ok()
            {
                updated_cfg.model = Some(desired_model);
            }
        }
        if let Some(level) = desired_thought {
            if current_cfg.thought_level.as_deref() != Some(level.as_str()) {
                if proc
                    .set_config_option(&acp_sid, "thought_level", &level)
                    .await
                    .is_ok()
                {
                    updated_cfg.thought_level = Some(level);
                }
            }
        }
        if updated_cfg != current_cfg {
            proc.session_configs
                .lock()
                .insert(acp_sid.clone(), updated_cfg);
        }

        let effective_prompt = if is_new_session {
            if let Some(ctx) = system_context
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                format!("{}\n\n---\n\n{}", ctx, prompt)
            } else {
                prompt
            }
        } else {
            prompt
        };

        if self.cancelled_streams.lock().remove(&stream_id) {
            if let Some(ref k) = mcp_key_opt {
                if let Some(ctx) = proc.mcp_bridge.sessions.lock().get_mut(k) {
                    ctx.active_turn = None;
                }
            }
            if persistent_key.is_none() {
                proc.close_session_background(acp_sid, mcp_key_opt);
            }
            emit_stream_done(&app, &stream_id);
            return Ok(());
        }

        proc.sinks.lock().insert(
            acp_sid.clone(),
            ActiveStreamSink {
                stream_id: stream_id.clone(),
                app: app.clone(),
            },
        );
        self.active_cancels
            .lock()
            .insert(stream_id.clone(), (acp_sid.clone(), proc.stdin.clone()));

        let rpc_result = tokio::time::timeout(
            std::time::Duration::from_secs(ACP_TIMEOUT_SECS),
            proc.request(
                "session/prompt",
                json!({
                    "sessionId": acp_sid,
                    "prompt": [
                        {
                            "type": "text",
                            "text": effective_prompt
                        }
                    ]
                }),
            ),
        )
        .await;

        self.active_cancels.lock().remove(&stream_id);
        self.cancelled_streams.lock().remove(&stream_id);
        proc.sinks.lock().remove(&acp_sid);
        proc.mcp_bridge.cancel_stream_calls(&stream_id);
        if let Some(ref k) = mcp_key_opt {
            if let Some(ctx) = proc.mcp_bridge.sessions.lock().get_mut(k) {
                ctx.active_turn = None;
            }
        }

        let final_res = match rpc_result {
            Ok(Ok(res)) => {
                if res.get("error").is_some() {
                    let err_msg = extract_rpc_error(&res);
                    emit_stream_error(&app, &stream_id, &err_msg);
                    Err(err_msg)
                } else {
                    emit_stream_done(&app, &stream_id);
                    Ok(())
                }
            }
            Ok(Err(e)) => {
                if !proc.alive.load(Ordering::SeqCst) {
                    if let Some(ref key) = persistent_key {
                        let mut st = self.state.lock().await;
                        if st.thread_sessions.get(key).map(|e| &e.acp_sid) == Some(&acp_sid) {
                            st.thread_sessions.remove(key);
                            st.session_order.retain(|k| k != key);
                        }
                    }
                }
                emit_stream_error(&app, &stream_id, &e);
                Err(e)
            }
            Err(_) => {
                let _ = proc
                    .notify("session/cancel", json!({ "sessionId": acp_sid }))
                    .await;
                let err_msg = format!(
                    "Antigravity ACP timeout setelah {} detik.",
                    ACP_TIMEOUT_SECS
                );
                emit_stream_error(&app, &stream_id, &err_msg);
                Err(err_msg)
            }
        };

        if persistent_key.is_none() {
            proc.close_session_background(acp_sid, mcp_key_opt);
        }

        final_res
    }
}

async fn create_acp_session(
    proc: &AcpProcess,
    app: &AppHandle,
    stream_id: &str,
    mcp_servers: Value,
) -> Result<(String, SessionConfigState), String> {
    let cwd = sandbox_cwd().to_string_lossy().to_string();
    let res = tokio::time::timeout(
        std::time::Duration::from_secs(INIT_TIMEOUT_SECS),
        proc.request(
            "session/new",
            json!({
                "cwd": cwd,
                "mcpServers": mcp_servers
            }),
        ),
    )
    .await
    .map_err(|_| {
        let msg = "Timeout membuat sesi Antigravity ACP. Pastikan Anda sudah login via `agy login`."
            .to_string();
        emit_stream_error(app, stream_id, &msg);
        msg
    })??;

    if res.get("error").is_some() {
        let err_msg = extract_rpc_error(&res);
        emit_stream_error(app, stream_id, &err_msg);
        return Err(err_msg);
    }

    let result = res.get("result").unwrap_or(&Value::Null);
    let sid = result
        .get("sessionId")
        .and_then(|s| s.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            let err_msg = "Antigravity ACP tidak mengembalikan sessionId.".to_string();
            emit_stream_error(app, stream_id, &err_msg);
            err_msg
        })?;

    Ok((sid, parse_initial_config_options(result)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_model_and_thought_levels() {
        assert_eq!(
            split_model_and_thought("gemini-helium-high"),
            ("gemini-helium".to_string(), Some("high".to_string()))
        );
        assert_eq!(
            split_model_and_thought("gemini-4-hydrogen-xhigh"),
            ("gemini-4-hydrogen".to_string(), Some("xhigh".to_string()))
        );
        assert_eq!(
            split_model_and_thought("gemini-helium-low"),
            ("gemini-helium".to_string(), Some("low".to_string()))
        );
        assert_eq!(
            split_model_and_thought("gemini-helium"),
            ("gemini-helium".to_string(), None)
        );
    }

    #[test]
    fn parses_agy_models_output_cleanly() {
        let sample = "\
Fetching available models...
gemini-helium-high\tGemini Helium (High)
gemini-helium-low\tGemini Helium (Low)
gemini-helium-high\tDuplicate Entry
gemini-4-hydrogen-medium\tGemini Hydrogen (Medium)
";
        assert_eq!(
            parse_agy_models_output(sample),
            vec![
                "gemini-helium-high".to_string(),
                "gemini-helium-low".to_string(),
                "gemini-4-hydrogen-medium".to_string(),
            ]
        );
    }

    #[test]
    fn extracts_agent_message_chunk_text_only() {
        let msg = json!({
            "sessionId": "s1",
            "update": {
                "sessionUpdate": "agent_message_chunk",
                "content": { "type": "text", "text": "Halo server!" }
            }
        });
        assert_eq!(
            extract_agent_message_text(&msg),
            Some("Halo server!".to_string())
        );

        let thought = json!({
            "sessionId": "s1",
            "update": {
                "sessionUpdate": "agent_thought_chunk",
                "content": { "type": "text", "text": "thinking..." }
            }
        });
        assert_eq!(extract_agent_message_text(&thought), None);
    }

    #[test]
    fn permission_response_denies_local_and_allows_only_boba_mcp() {
        let known = vec!["get_system_metrics".to_string(), "read_file".to_string()];

        // Local shell/file tool MUST be denied even if name overlaps (`read_file`).
        let local_req = json!({
            "toolCall": { "title": "read_file /etc/passwd", "kind": "read" },
            "options": [{ "optionId": "allow_once", "kind": "allow_once" }]
        });
        assert!(!is_boba_mcp_permission_request(&local_req, &known));

        // BOBA MCP tool IS allowed to enter BOBA's own approval/security gate.
        let mcp_req = json!({
            "toolCall": { "title": "mcp: boba_server_tools/get_system_metrics", "kind": "other" },
            "options": [
                { "optionId": "allow_once_id", "kind": "allow_once" },
                { "optionId": "reject_once_id", "kind": "reject_once" }
            ]
        });
        assert!(is_boba_mcp_permission_request(&mcp_req, &known));

        let allow = build_permission_allow_once_response(json!(7), &mcp_req);
        assert_eq!(allow["result"]["outcome"]["outcome"], "selected");
        assert_eq!(allow["result"]["outcome"]["optionId"], "allow_once_id");

        let deny = build_permission_deny_response(json!(42));
        assert_eq!(deny["id"], 42);
        assert_eq!(deny["result"]["outcome"]["outcome"], "cancelled");
    }

    #[test]
    fn parses_initial_session_config_options() {
        let result = json!({
            "sessionId": "s1",
            "modes": { "currentModeId": "default" },
            "configOptions": [
                { "id": "model", "currentValue": "gemini-helium" },
                { "id": "thought_level", "currentValue": "high" },
                { "id": "mode", "currentValue": "plan" }
            ]
        });
        assert_eq!(
            parse_initial_config_options(&result),
            SessionConfigState {
                mode: Some("plan".to_string()),
                model: Some("gemini-helium".to_string()),
                thought_level: Some("high".to_string()),
            }
        );
    }

    #[test]
    fn evicts_oldest_thread_session_when_cap_exceeded() {
        let mut sessions = HashMap::new();
        let mut order = VecDeque::new();

        assert_eq!(
            record_thread_session(
                &mut sessions,
                &mut order,
                "t1".into(),
                ThreadSessionEntry { acp_sid: "s1".into(), mcp_key: Some("m1".into()) },
                2
            )
            .map(|e| e.acp_sid),
            None
        );
        assert_eq!(
            record_thread_session(
                &mut sessions,
                &mut order,
                "t2".into(),
                ThreadSessionEntry { acp_sid: "s2".into(), mcp_key: Some("m2".into()) },
                2
            )
            .map(|e| e.acp_sid),
            None
        );
        touch_thread_session(&mut order, "t1");
        assert_eq!(
            record_thread_session(
                &mut sessions,
                &mut order,
                "t3".into(),
                ThreadSessionEntry { acp_sid: "s3".into(), mcp_key: Some("m3".into()) },
                2
            )
            .map(|e| e.acp_sid),
            Some("s2".to_string())
        );
        assert_eq!(sessions.get("t1").map(|e| e.acp_sid.as_str()), Some("s1"));
        assert_eq!(sessions.get("t3").map(|e| e.acp_sid.as_str()), Some("s3"));
        assert!(!sessions.contains_key("t2"));
    }
}
