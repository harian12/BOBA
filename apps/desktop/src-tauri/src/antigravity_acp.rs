use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Mutex as AsyncMutex};

use crate::commands::{AiStreamChunkEvent, DetectedAiProvider};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const THOUGHT_LEVELS: [&str; 4] = ["xhigh", "high", "medium", "low"];
const ACP_TIMEOUT_SECS: u64 = 180;
const INIT_TIMEOUT_SECS: u64 = 15;
pub const MODELS_TIMEOUT_SECS: u64 = 10;
const SCAN_MODELS_TIMEOUT_SECS: u64 = 4;
const MAX_THREAD_SESSIONS: usize = 20;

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
}

impl AcpProcess {
    async fn spawn_and_init() -> Result<Arc<Self>, String> {
        let bin = resolve_agy_binary().ok_or_else(|| {
            "Antigravity CLI (agy) tidak ditemukan. Pastikan `agy` terpasang dan tersedia di PATH."
                .to_string()
        })?;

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
        let alive = Arc::new(AtomicBool::new(true));

        let reader_stdin = stdin_arc.clone();
        let reader_pending = pending.clone();
        let reader_sinks = sinks.clone();
        let reader_alive = alive.clone();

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
                            build_permission_deny_response(req_id)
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
        });

        let proc = Arc::new(Self {
            _child: AsyncMutex::new(child),
            stdin: stdin_arc,
            next_id: AtomicU64::new(1),
            pending,
            sinks,
            alive,
            session_configs: Mutex::new(HashMap::new()),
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

    fn close_session_background(self: &Arc<Self>, acp_sid: String) {
        self.session_configs.lock().remove(&acp_sid);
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

struct AcpState {
    proc: Option<Arc<AcpProcess>>,
    thread_sessions: HashMap<String, String>,
    session_order: VecDeque<String>,
}

fn record_thread_session(
    thread_sessions: &mut HashMap<String, String>,
    session_order: &mut VecDeque<String>,
    key: String,
    acp_sid: String,
    max_sessions: usize,
) -> Option<String> {
    session_order.retain(|k| k != &key);
    session_order.push_back(key.clone());
    thread_sessions.insert(key, acp_sid);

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
    /// Tracks active `stream_id -> (acp_session_id, stdin)` so cancel never blocks on state lock.
    active_cancels: Arc<Mutex<HashMap<String, (String, Arc<AsyncMutex<ChildStdin>>)>>>,
    /// Tracks stream IDs cancelled before `session/prompt` was sent (prevents wasted quota).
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

    pub async fn cancel_stream(&self, stream_id: &str) -> Result<(), String> {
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
        let (proc_opt, sid_opt) = {
            let mut st = self.state.lock().await;
            st.session_order.retain(|k| k != thread_id);
            (st.proc.clone(), st.thread_sessions.remove(thread_id))
        };
        if let (Some(proc), Some(acp_sid)) = (proc_opt, sid_opt) {
            proc.close_session_background(acp_sid);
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

    pub async fn stream_prompt(
        &self,
        app: AppHandle,
        stream_id: String,
        model: String,
        prompt: String,
        system_context: Option<String>,
        thread_id: Option<String>,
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

        let existing_sid = if let Some(ref key) = persistent_key {
            let mut st = self.state.lock().await;
            if let Some(sid) = st.thread_sessions.get(key).cloned() {
                touch_thread_session(&mut st.session_order, key);
                Some(sid)
            } else {
                None
            }
        } else {
            None
        };

        let (acp_sid, is_new_session) = if let Some(sid) = existing_sid {
            (sid, false)
        } else {
            let (sid, initial_cfg) = match create_acp_session(&proc, &app, &stream_id).await {
                Ok(v) => v,
                Err(e) => {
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
                        sid.clone(),
                        MAX_THREAD_SESSIONS,
                    )
                };
                if let Some(old_sid) = evicted {
                    proc.close_session_background(old_sid);
                }
            }
            (sid, true)
        };

        if self.cancelled_streams.lock().remove(&stream_id) {
            if persistent_key.is_none() {
                proc.close_session_background(acp_sid);
            }
            emit_stream_done(&app, &stream_id);
            return Ok(());
        }

        // Only send `set_config_option` when current session state differs (saves 1-3 RPCs).
        let current_cfg = proc
            .session_configs
            .lock()
            .get(&acp_sid)
            .cloned()
            .unwrap_or_default();
        let mut updated_cfg = current_cfg.clone();

        if current_cfg.mode.as_deref() != Some("plan") {
            if proc.set_config_option(&acp_sid, "mode", "plan").await.is_ok() {
                updated_cfg.mode = Some("plan".to_string());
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

        // Inject BOBA server context only once when starting a new ACP session.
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

        // Final pre-flight cancellation check before sending `session/prompt`.
        if self.cancelled_streams.lock().remove(&stream_id) {
            if persistent_key.is_none() {
                proc.close_session_background(acp_sid);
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

        // Manager state lock is NOT held here, so cancel/close/other requests never block.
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
                        if st.thread_sessions.get(key) == Some(&acp_sid) {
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

        // Close ephemeral sessions AFTER emitting done/error for lowest perceived latency.
        if persistent_key.is_none() {
            proc.close_session_background(acp_sid);
        }

        final_res
    }
}

async fn create_acp_session(
    proc: &AcpProcess,
    app: &AppHandle,
    stream_id: &str,
) -> Result<(String, SessionConfigState), String> {
    let cwd = sandbox_cwd().to_string_lossy().to_string();
    let res = tokio::time::timeout(
        std::time::Duration::from_secs(INIT_TIMEOUT_SECS),
        proc.request(
            "session/new",
            json!({
                "cwd": cwd,
                "mcpServers": []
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
    fn permission_response_always_cancels() {
        let resp = build_permission_deny_response(json!(42));
        assert_eq!(resp["id"], 42);
        assert_eq!(resp["result"]["outcome"]["outcome"], "cancelled");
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
            record_thread_session(&mut sessions, &mut order, "t1".into(), "s1".into(), 2),
            None
        );
        assert_eq!(
            record_thread_session(&mut sessions, &mut order, "t2".into(), "s2".into(), 2),
            None
        );
        // Touch t1 so t2 becomes the oldest entry.
        touch_thread_session(&mut order, "t1");
        assert_eq!(
            record_thread_session(&mut sessions, &mut order, "t3".into(), "s3".into(), 2),
            Some("s2".to_string())
        );
        assert_eq!(sessions.get("t1"), Some(&"s1".to_string()));
        assert_eq!(sessions.get("t3"), Some(&"s3".to_string()));
        assert!(!sessions.contains_key("t2"));
    }
}
