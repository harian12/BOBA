use async_trait::async_trait;
use futures_util::stream::{FuturesOrdered, StreamExt};
use parking_lot::Mutex;
use russh::client::{self, Handler};
use russh::ChannelMsg;
use russh_keys::key::KeyPair;
use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader, BufWriter};
use tokio::sync::{mpsc, Mutex as TokioMutex};
use base64::Engine;

use crate::sftp_transfer::{
    is_channel_broken_error, is_handle_limit_error, is_script_or_exec_name,
    pipeline_depth_for_chunk, read_chunk_fill, resolve_remote_folder_target, sftp_client_config,
    sh_quote, ActiveUploadStream, ConcurrencyGate, DirEnsureCache, SftpTransferClient, SpeedMeter,
    TarSupport, TransferGuard, DEFAULT_TRANSFER_CONCURRENCY, LOCAL_IO_BUF_CAPACITY,
    SFTP_BINARY_MAX_BYTES, SFTP_TRANSFER_POOL_SIZE, SFTP_WRITE_PIPELINE_DEPTH,
    SSH_CHANNEL_WINDOW_SIZE, SSH_MAX_PACKET_SIZE,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteFileItem {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified_time: i64,
    pub permissions: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveTunnelInfo {
    pub tunnel_id: String,
    pub session_id: String,
    pub name: String,
    pub local_host: String,
    pub local_port: u16,
    pub remote_host: String,
    pub remote_port: u16,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalFileItem {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub is_system: bool,
    pub size: u64,
    pub modified_time: i64,
}

pub fn duplicate_local_path(path: &str, new_path: &str, is_dir: bool) -> Result<(), String> {
    if is_dir {
        copy_dir_all(path, new_path)
    } else {
        std::fs::copy(path, new_path).map(|_| ()).map_err(|e| format!("Failed to duplicate local file: {}", e))
    }
}

fn copy_dir_all(src: impl AsRef<std::path::Path>, dst: impl AsRef<std::path::Path>) -> Result<(), String> {
    let src_ref = src.as_ref();
    let dst_ref = dst.as_ref();
    let src_canon = std::fs::canonicalize(src_ref).unwrap_or_else(|_| src_ref.to_path_buf());
    // Check self-copy / descendant-copy BEFORE creating destination directories
    let dst_abs = if dst_ref.is_absolute() {
        dst_ref.to_path_buf()
    } else {
        std::env::current_dir().map(|d| d.join(dst_ref)).unwrap_or_else(|_| dst_ref.to_path_buf())
    };
    if dst_abs == src_canon || dst_abs.starts_with(&src_canon) {
        return Err("Cannot copy a directory into itself".to_string());
    }
    if let Ok(dst_canon) = std::fs::canonicalize(dst_ref) {
        if dst_canon == src_canon || dst_canon.starts_with(&src_canon) {
            return Err("Cannot copy a directory into itself".to_string());
        }
    }
    std::fs::create_dir_all(dst_ref).map_err(|e| format!("Failed to create directory: {}", e))?;
    copy_dir_all_inner(src_ref, dst_ref, 0)
}

fn copy_dir_all_inner(src: &std::path::Path, dst: &std::path::Path, depth: usize) -> Result<(), String> {
    if depth > 64 {
        return Err("Maximum directory recursion depth exceeded".to_string());
    }
    std::fs::create_dir_all(dst).map_err(|e| format!("Failed to create directory: {}", e))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("Failed to read source dir: {}", e))? {
        let entry = entry.map_err(|e| format!("Failed to read entry: {}", e))?;
        let ty = entry.file_type().map_err(|e| format!("Failed to get file type: {}", e))?;
        if ty.is_symlink() {
            continue;
        }
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_all_inner(&from, &to, depth + 1)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| format!("Failed to copy file: {}", e))?;
        }
    }
    Ok(())
}

pub fn list_local_dir(dir_path: &str) -> Result<Vec<LocalFileItem>, String> {
    let path = if dir_path.trim().is_empty() {
        std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("C:\\"))
    } else {
        std::path::PathBuf::from(dir_path)
    };

    let entries = std::fs::read_dir(&path)
        .map_err(|e| format!("Failed to read local directory '{}': {}", path.display(), e))?;

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_time = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let mut is_hidden = name.starts_with('.');
        let mut is_system = false;

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::fs::MetadataExt;
            if let Some(ref m) = meta {
                let attrs = m.file_attributes();
                // FILE_ATTRIBUTE_HIDDEN = 0x2
                if (attrs & 0x2) != 0 {
                    is_hidden = true;
                }
                // FILE_ATTRIBUTE_SYSTEM = 0x4
                if (attrs & 0x4) != 0 {
                    is_system = true;
                }
            }
            // Filter well-known Windows system root entries like $Recycle.Bin, System Volume Information, dumpstack.log, pagefile.sys, hiberfil.sys
            let upper_name = name.to_uppercase();
            if upper_name.starts_with('$')
                || upper_name == "SYSTEM VOLUME INFORMATION"
                || upper_name == "PAGEFILE.SYS"
                || upper_name == "HIBERFIL.SYS"
                || upper_name == "DUMPSTACK.LOG"
                || upper_name == "SWAPFILE.SYS"
            {
                is_system = true;
            }
        }

        items.push(LocalFileItem {
            name,
            path: entry.path().to_string_lossy().to_string(),
            is_dir,
            is_hidden,
            is_system,
            size,
            modified_time,
        });
    }

    items.sort_by(|a, b| match (b.is_dir, a.is_dir) {
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    Ok(items)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDriveItem {
    pub name: String,
    pub path: String,
}

pub fn get_local_drives() -> Vec<LocalDriveItem> {
    let mut drives = Vec::new();

    #[cfg(target_os = "windows")]
    {
        // First item: User Home as default
        if let Ok(userprofile) = std::env::var("USERPROFILE") {
            drives.push(LocalDriveItem {
                name: "Home (~/ User)".into(),
                path: userprofile,
            });
        }
        for letter in b'A'..=b'Z' {
            let path_str = format!("{}:\\", letter as char);
            let path = std::path::Path::new(&path_str);
            if path.exists() {
                drives.push(LocalDriveItem {
                    name: format!("Drive ({}:)", letter as char),
                    path: path_str,
                });
            }
        }
        if drives.is_empty() {
            drives.push(LocalDriveItem {
                name: "Drive (C:)".into(),
                path: "C:\\".into(),
            });
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        // First item: Home as default
        if let Ok(home) = std::env::var("HOME") {
            drives.push(LocalDriveItem {
                name: "Home (~/)".into(),
                path: home,
            });
        }
        drives.push(LocalDriveItem {
            name: "Root (/)".into(),
            path: "/".into(),
        });
    }

    drives
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferProgress {
    pub transfer_id: String,
    pub session_id: String,
    pub file_name: String,
    pub remote_path: String,
    pub local_path: Option<String>,
    pub direction: String, // "upload" | "download" | "remote-to-remote"
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub percentage: f32,
    pub speed_bps: f64,
    pub status: String, // "pending" | "transferring" | "completed" | "error" | "cancelled"
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProcessItem {
    pub pid: String,
    pub user: String,
    pub cpu: f32,
    pub mem: f32,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ServerMetricsFull {
    pub cpu_usage: f32,
    #[serde(default)]
    pub cpu_iowait: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    #[serde(default)]
    pub ram_available_mb: u64,
    pub ram_percent: f32,
    pub swap_used_mb: u64,
    pub swap_total_mb: u64,
    pub swap_percent: f32,
    pub disk_used: String,
    pub disk_total: String,
    #[serde(default)]
    pub disk_avail: String,
    pub disk_percent: f32,
    pub uptime: String,
    pub load_avg: String,
    pub cpu_cores: u32,
    #[serde(default)]
    pub net_rx_bps: u64,
    #[serde(default)]
    pub net_tx_bps: u64,
    #[serde(default)]
    pub net_ready: bool,
    pub top_processes: Vec<ProcessItem>,
}

#[derive(Debug, Clone, Copy)]
struct CpuCounterSample {
    total: u64,
    idle_all: u64,
    iowait: u64,
}

#[derive(Debug, Clone, Copy)]
struct NetCounterSample {
    rx_bytes: u64,
    tx_bytes: u64,
    at: Instant,
}

#[derive(Debug, Clone, Default)]
struct SessionMetricsCache {
    cpu: Option<CpuCounterSample>,
    net: Option<NetCounterSample>,
}

fn parse_proc_stat_cpu(line: &str) -> Option<CpuCounterSample> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let vals: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
    if vals.len() < 4 {
        return None;
    }
    let user = vals.first().copied().unwrap_or(0);
    let nice = vals.get(1).copied().unwrap_or(0);
    let system = vals.get(2).copied().unwrap_or(0);
    let idle = vals.get(3).copied().unwrap_or(0);
    let iowait = vals.get(4).copied().unwrap_or(0);
    let irq = vals.get(5).copied().unwrap_or(0);
    let softirq = vals.get(6).copied().unwrap_or(0);
    let steal = vals.get(7).copied().unwrap_or(0);
    let idle_all = idle.saturating_add(iowait);
    let total = user
        .saturating_add(nice)
        .saturating_add(system)
        .saturating_add(idle_all)
        .saturating_add(irq)
        .saturating_add(softirq)
        .saturating_add(steal);
    Some(CpuCounterSample {
        total,
        idle_all,
        iowait,
    })
}

fn compute_cpu_delta(prev: CpuCounterSample, curr: CpuCounterSample) -> Option<(f32, f32)> {
    let dt = curr.total.checked_sub(prev.total)?;
    if dt == 0 {
        return None;
    }
    let di = curr.idle_all.saturating_sub(prev.idle_all);
    let dw = curr.iowait.saturating_sub(prev.iowait);
    let busy = dt.saturating_sub(di);
    let usage = (((busy as f64 / dt as f64) * 1000.0).round() as f32 / 10.0).clamp(0.0, 100.0);
    let iowait = (((dw as f64 / dt as f64) * 1000.0).round() as f32 / 10.0).clamp(0.0, 100.0);
    Some((usage, iowait))
}

fn truncate_command(cmd: String, max_chars: usize) -> String {
    if cmd.chars().count() <= max_chars {
        return cmd;
    }
    let mut out: String = cmd.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ServerMetrics {
    pub cpu_usage: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_percent: f32,
    pub disk_used: String,
    pub disk_total: String,
    pub disk_percent: f32,
    pub uptime: String,
    pub load_avg: String,
}

#[derive(Clone)]
pub struct ClientHandler {
    pub host: String,
    pub port: u16,
    pub known_hosts_path: Option<std::path::PathBuf>,
}

static KNOWN_HOSTS_LOCK: parking_lot::Mutex<()> = parking_lot::const_mutex(());

fn verify_and_pin_host_key(
    path: Option<&std::path::Path>,
    host: &str,
    port: u16,
    fingerprint: &str,
) -> bool {
    let Some(kh_path) = path else {
        return true;
    };
    let _guard = KNOWN_HOSTS_LOCK.lock();
    let mut map: HashMap<String, String> = std::fs::read_to_string(kh_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let key_id = format!("{}:{}", host.trim().to_lowercase(), port);
    if let Some(existing) = map.get(&key_id) {
        if existing == fingerprint {
            return true;
        }
        crate::commands::log_msg(&format!(
            "SECURITY: SSH host key mismatch for {}! Expected {}, got {}",
            key_id, existing, fingerprint
        ));
        return false;
    }
    // Trust on first use (TOFU)
    map.insert(key_id, fingerprint.to_string());
    if let Some(parent) = kh_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let tmp = kh_path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, kh_path);
        }
    }
    true
}

#[async_trait]
impl Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh_keys::key::PublicKey,
    ) -> Result<bool, Self::Error> {
        let fp = server_public_key.fingerprint();
        Ok(verify_and_pin_host_key(
            self.known_hosts_path.as_deref(),
            &self.host,
            self.port,
            &fp,
        ))
    }
}

pub const MAX_JUMP_HOPS: usize = 3;

#[derive(Debug, Clone, Deserialize)]
pub struct JumpHop {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: Option<String>,
    pub private_key: Option<String>,
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EphemeralExecResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub timed_out: bool,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FleetProbeResult {
    pub metrics: ServerMetricsFull,
    pub latency_ms: u64,
    pub reused_active: bool,
}

pub fn validate_jump_hops(hops: &[JumpHop]) -> Result<(), String> {
    if hops.len() > MAX_JUMP_HOPS {
        return Err(format!(
            "Rantai ProxyJump terlalu panjang ({} hop, maksimal {} hop).",
            hops.len(),
            MAX_JUMP_HOPS
        ));
    }
    for (idx, hop) in hops.iter().enumerate() {
        if hop.host.trim().is_empty() {
            return Err(format!("Host pada jump hop #{} kosong.", idx + 1));
        }
        if hop.port == 0 {
            return Err(format!("Port pada jump hop #{} tidak valid.", idx + 1));
        }
        if hop.username.trim().is_empty() {
            return Err(format!("Username pada jump hop #{} kosong.", idx + 1));
        }
    }
    Ok(())
}

pub struct ActiveSession {
    pub conn_id: u64,
    pub session_id: String,
    pub input_tx: mpsc::UnboundedSender<Vec<u8>>,
    pub resize_tx: mpsc::UnboundedSender<(u32, u32)>,
    pub session_handle: Arc<TokioMutex<client::Handle<ClientHandler>>>,
    /// Intermediate ProxyJump handles kept alive for the lifetime of this session.
    pub _jump_handles: Vec<Arc<TokioMutex<client::Handle<ClientHandler>>>>,
    /// Dedicated SFTP channel for browsing/metadata/editor (kept separate from bulk transfers)
    pub sftp: Option<Arc<SftpSession>>,
    /// Dedicated pool of pipelined `RawSftpSession` channels for bulk file/folder transfers
    pub transfer_pool: Vec<Arc<SftpTransferClient>>,
    pub transfer_rr: Arc<AtomicUsize>,
    pub transfer_pool_init_lock: Arc<TokioMutex<()>>,
    pub transfer_pool_max_reached: bool,
    /// Per-session dynamic transfer concurrency gate (prevents FE×BE folder stacking explosion)
    pub transfer_gate: Arc<ConcurrencyGate>,
    /// Cached remote `tar` availability & `--no-same-owner` capability (reset when toggling sudo)
    pub tar_support: Option<TarSupport>,
    pub sftp_sudo: bool,
    pub sftp_sudo_command: Option<String>,
    pub host: String,
    pub password: Option<String>,
}

/// A live `tail -f` bookkeeping entry. The channel itself is owned by the reader
/// task; this only records who owns it and how to ask the task to stop.
pub struct LogStream {
    pub session_id: String,
    pub label: String,
    pub cancel: Arc<AtomicBool>,
    pub cancel_notify: Arc<tokio::sync::Notify>,
    pub input_tx: mpsc::UnboundedSender<Vec<u8>>,
    pub resize_tx: mpsc::UnboundedSender<(u32, u32)>,
}

#[derive(Clone)]
pub struct SshManager {
    sessions: Arc<Mutex<HashMap<String, ActiveSession>>>,
    active_transfers: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    active_upload_streams: Arc<Mutex<HashMap<String, Arc<ActiveUploadStream>>>>,
    pub concurrency: Arc<AtomicUsize>,
    active_semaphores: Arc<Mutex<HashMap<u64, (usize, Arc<tokio::sync::Semaphore>)>>>,
    next_semaphore_id: Arc<AtomicU64>,
    next_conn_id: Arc<AtomicU64>,
    next_stream_id: Arc<AtomicU64>,
    pub cancel_epoch: Arc<AtomicU64>,
    pub cancel_notify: Arc<tokio::sync::Notify>,
    pub folder_notifiers: Arc<Mutex<HashMap<String, Arc<tokio::sync::Notify>>>>,
    /// Live `tail -f` channels owned by this manager.
    /// The remote process is NOT detached: it runs directly on the channel, so the
    /// server tears it down via SIGHUP/EOF as soon as we drop the channel.
    log_streams: Arc<Mutex<HashMap<String, LogStream>>>,
    active_tunnels: Arc<Mutex<HashMap<String, (ActiveTunnelInfo, Arc<AtomicBool>, Arc<tokio::sync::Notify>)>>>,
    metrics_cache: Arc<Mutex<HashMap<String, SessionMetricsCache>>>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
}

impl SshManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            active_upload_streams: Arc::new(Mutex::new(HashMap::new())),
            concurrency: Arc::new(AtomicUsize::new(DEFAULT_TRANSFER_CONCURRENCY)),
            active_semaphores: Arc::new(Mutex::new(HashMap::new())),
            next_semaphore_id: Arc::new(AtomicU64::new(1)),
            next_conn_id: Arc::new(AtomicU64::new(1)),
            next_stream_id: Arc::new(AtomicU64::new(1)),
            cancel_epoch: Arc::new(AtomicU64::new(0)),
            cancel_notify: Arc::new(tokio::sync::Notify::new()),
            folder_notifiers: Arc::new(Mutex::new(HashMap::new())),
            log_streams: Arc::new(Mutex::new(HashMap::new())),
            active_tunnels: Arc::new(Mutex::new(HashMap::new())),
            metrics_cache: Arc::new(Mutex::new(HashMap::new())),
            app_handle: Arc::new(Mutex::new(None)),
        }
    }

    /// The monitoring window lives in a separate webview, so streaming log chunks
    /// are broadcast app-wide and filtered by stream_id on the frontend.
    pub fn set_app_handle(&self, handle: tauri::AppHandle) {
        *self.app_handle.lock() = Some(handle);
    }

    pub fn get_concurrency(&self) -> usize {
        self.concurrency.load(Ordering::SeqCst)
    }

    pub fn set_concurrency(&self, new_val: usize) {
        let val = new_val.clamp(1, 20);
        self.concurrency.store(val, Ordering::SeqCst);
        {
            let sessions = self.sessions.lock();
            for s in sessions.values() {
                s.transfer_gate.set_limit(val);
            }
        }
        let mut map = self.active_semaphores.lock();
        for (_, (cur_limit, sem)) in map.iter_mut() {
            if val > *cur_limit {
                sem.add_permits(val - *cur_limit);
                *cur_limit = val;
            } else if val < *cur_limit {
                let to_remove = *cur_limit - val;
                if let Ok(permit) = sem.try_acquire_many(to_remove as u32) {
                    permit.forget();
                    *cur_limit = val;
                }
            }
        }
        crate::commands::log_msg(&format!("Concurrency updated to {} across active transfers", val));
    }

    pub fn get_session_gate(&self, session_id: &str) -> Arc<ConcurrencyGate> {
        if let Some(s) = self.sessions.lock().get(session_id) {
            return s.transfer_gate.clone();
        }
        ConcurrencyGate::new(self.get_concurrency())
    }

    pub fn register_semaphore(&self, initial: usize) -> (u64, Arc<tokio::sync::Semaphore>) {
        let id = self.next_semaphore_id.fetch_add(1, Ordering::SeqCst);
        let sem = Arc::new(tokio::sync::Semaphore::new(initial));
        self.active_semaphores.lock().insert(id, (initial, sem.clone()));
        (id, sem)
    }

    pub fn unregister_semaphore(&self, id: u64) {
        self.active_semaphores.lock().remove(&id);
    }

    pub fn invalidate_sftp(&self, session_id: &str) {
        let mut sessions = self.sessions.lock();
        if let Some(s) = sessions.get_mut(session_id) {
            s.sftp = None;
        }
    }

    /// Parse private key robustly supporting OpenSSH, PKCS#1 (RSA), PKCS#8, PEM, and PuTTY .ppk formats
    pub fn parse_private_key(raw_data: &str, passphrase: Option<&str>) -> Result<KeyPair, String> {
        let clean_key = raw_data.trim().replace("\r\n", "\n").replace('\r', "\n");
        let with_nl = format!("{}\n", clean_key.trim());

        // 1. Try PuTTY .ppk format parser
        if clean_key.starts_with("PuTTY-User-Key-File") {
            return crate::ppk::parse_ppk_to_keypair(&clean_key, passphrase);
        }

        // 2. Try russh_keys native decode (Supports OpenSSH, PKCS#1, PKCS#8)
        if let Ok(kp) = russh_keys::decode_secret_key(&clean_key, passphrase) {
            return Ok(kp);
        }
        if let Ok(kp) = russh_keys::decode_secret_key(&with_nl, passphrase) {
            return Ok(kp);
        }

        // 3. Try parsing via ssh-key crate and re-exporting to standard OpenSSH
        if let Ok(parsed) = ssh_key::PrivateKey::from_openssh(with_nl.as_bytes())
            .or_else(|_| ssh_key::PrivateKey::from_openssh(clean_key.as_bytes()))
        {
            let decrypted = if parsed.is_encrypted() {
                let pass = passphrase.ok_or_else(|| "Private key terenkripsi dan membutuhkan passphrase.".to_string())?;
                parsed.decrypt(pass).map_err(|e| format!("Passphrase decryption error: {}", e))?
            } else {
                parsed
            };

            if let Ok(pem_doc) = decrypted.to_openssh(ssh_key::LineEnding::LF) {
                if let Ok(kp) = russh_keys::decode_secret_key(pem_doc.as_str(), None) {
                    return Ok(kp);
                }
            }
        }

        let is_encrypted = clean_key.contains("ENCRYPTED")
            || clean_key.contains("Proc-Type: 4,ENCRYPTED")
            || clean_key.contains("bcrypt");
        if is_encrypted {
            if passphrase.as_deref().unwrap_or("").trim().is_empty() {
                return Err("Private key ini terenkripsi dan memerlukan passphrase. Silakan masukkan passphrase pada konfigurasi SSH Key.".into());
            } else {
                return Err("Gagal membuka private key. Pastikan passphrase yang dimasukkan benar.".into());
            }
        }

        let first_line = clean_key.lines().next().unwrap_or("empty");
        Err(format!(
            "Unsupported private key format (Line 1: '{}'). Please ensure you uploaded a valid Private Key.",
            first_line
        ))
    }

    pub const DEFAULT_SUDO_SFTP_CMD: &'static str = "sudo -n sh -c 'for p in /usr/libexec/openssh/sftp-server /usr/lib/openssh/sftp-server /usr/lib/ssh/sftp-server /usr/libexec/sftp-server; do [ -x \"$p\" ] && exec \"$p\"; done; exec sftp-server'";

    fn build_ssh_client_config() -> Arc<client::Config> {
        let mut ssh_config = client::Config::default();
        ssh_config.keepalive_interval = Some(std::time::Duration::from_secs(15));
        ssh_config.keepalive_max = 4;
        ssh_config.inactivity_timeout = Some(std::time::Duration::from_secs(3600));
        ssh_config.window_size = SSH_CHANNEL_WINDOW_SIZE;
        ssh_config.maximum_packet_size = SSH_MAX_PACKET_SIZE;
        // Prefer AES-256-GCM first to leverage hardware AES-NI on modern CPUs for bulk SFTP transfers.
        ssh_config.preferred.cipher = std::borrow::Cow::Owned(vec![
            russh::cipher::AES_256_GCM,
            russh::cipher::CHACHA20_POLY1305,
            russh::cipher::AES_256_CTR,
            russh::cipher::AES_192_CTR,
            russh::cipher::AES_128_CTR,
        ]);
        Arc::new(ssh_config)
    }

    async fn authenticate_handle(
        session: &mut client::Handle<ClientHandler>,
        label: &str,
        username: &str,
        password: Option<&str>,
        private_key: Option<&str>,
        passphrase: Option<&str>,
        timeout: std::time::Duration,
    ) -> Result<(), String> {
        let mut auth_ok = false;
        if let Some(pk_data) = private_key {
            let key_pair = Self::parse_private_key(pk_data, passphrase)
                .map_err(|e| format!("{} — {}", label, e))?;
            auth_ok = tokio::time::timeout(
                timeout,
                session.authenticate_publickey(username.to_string(), Arc::new(key_pair)),
            )
            .await
            .map_err(|_| format!("{} — SSH key auth timed out", label))?
            .map_err(|e| format!("{} — SSH Key Auth Error: {}", label, e))?;
        } else if let Some(pass) = password {
            auth_ok = tokio::time::timeout(
                timeout,
                session.authenticate_password(username.to_string(), pass.to_string()),
            )
            .await
            .map_err(|_| format!("{} — Password auth timed out", label))?
            .map_err(|e| format!("{} — Password auth error: {}", label, e))?;
        }

        if !auth_ok {
            return Err(format!(
                "{} — Authentication failed: invalid credentials or key not accepted",
                label
            ));
        }
        Ok(())
    }

    async fn open_and_auth_ssh_session(
        app: &AppHandle,
        host: &str,
        port: u16,
        username: &str,
        password: Option<&str>,
        private_key: Option<&str>,
        passphrase: Option<&str>,
        jump_hops: Option<&[JumpHop]>,
        connect_timeout: std::time::Duration,
        handshake_timeout: std::time::Duration,
    ) -> Result<
        (
            client::Handle<ClientHandler>,
            Vec<Arc<TokioMutex<client::Handle<ClientHandler>>>>,
        ),
        String,
    > {
        let hops = jump_hops.unwrap_or(&[]);
        validate_jump_hops(hops)?;

        let known_hosts_path = app
            .path()
            .app_data_dir()
            .ok()
            .map(|d| d.join("known_hosts.json"));
        let config = Self::build_ssh_client_config();

        let mut jump_handles: Vec<Arc<TokioMutex<client::Handle<ClientHandler>>>> = Vec::new();
        let mut prev_handle: Option<client::Handle<ClientHandler>> = None;

        for (idx, hop) in hops.iter().enumerate() {
            let hop_label = format!("Jump hop {} ({}:{})", idx + 1, hop.host, hop.port);
            let sh = ClientHandler {
                host: hop.host.clone(),
                port: hop.port,
                known_hosts_path: known_hosts_path.clone(),
            };
            let mut handle = if let Some(prev) = prev_handle.take() {
                let ch = tokio::time::timeout(
                    connect_timeout,
                    prev.channel_open_direct_tcpip(&hop.host, hop.port as u32, "127.0.0.1", 0),
                )
                .await
                .map_err(|_| format!("{} — ProxyJump channel timed out", hop_label))?
                .map_err(|e| format!("{} — ProxyJump channel failed: {}", hop_label, e))?;
                jump_handles.push(Arc::new(TokioMutex::new(prev)));
                tokio::time::timeout(
                    handshake_timeout,
                    client::connect_stream(config.clone(), ch.into_stream(), sh),
                )
                .await
                .map_err(|_| format!("{} — SSH handshake timed out", hop_label))?
                .map_err(|e| {
                    format!(
                        "{} — Connection error (host key berubah atau jaringan terputus): {}",
                        hop_label, e
                    )
                })?
            } else {
                let socket = tokio::time::timeout(
                    connect_timeout,
                    tokio::net::TcpStream::connect((hop.host.as_str(), hop.port)),
                )
                .await
                .map_err(|_| format!("{} — Connection timed out", hop_label))?
                .map_err(|e| format!("{} — Connection error: {}", hop_label, e))?;
                let _ = socket.set_nodelay(true);
                tokio::time::timeout(
                    handshake_timeout,
                    client::connect_stream(config.clone(), socket, sh),
                )
                .await
                .map_err(|_| format!("{} — SSH handshake timed out", hop_label))?
                .map_err(|e| {
                    format!(
                        "{} — Connection error (host key berubah atau jaringan terputus): {}",
                        hop_label, e
                    )
                })?
            };

            Self::authenticate_handle(
                &mut handle,
                &hop_label,
                &hop.username,
                hop.password.as_deref(),
                hop.private_key.as_deref(),
                hop.passphrase.as_deref(),
                connect_timeout,
            )
            .await?;

            prev_handle = Some(handle);
        }

        let target_label = format!("Target {}:{}", host, port);
        let sh = ClientHandler {
            host: host.to_string(),
            port,
            known_hosts_path,
        };
        let mut target_handle = if let Some(prev) = prev_handle.take() {
            let ch = tokio::time::timeout(
                connect_timeout,
                prev.channel_open_direct_tcpip(host, port as u32, "127.0.0.1", 0),
            )
            .await
            .map_err(|_| format!("{} — ProxyJump tunnel timed out", target_label))?
            .map_err(|e| format!("{} — ProxyJump tunnel failed: {}", target_label, e))?;
            jump_handles.push(Arc::new(TokioMutex::new(prev)));
            tokio::time::timeout(
                handshake_timeout,
                client::connect_stream(config, ch.into_stream(), sh),
            )
            .await
            .map_err(|_| format!("{} — SSH handshake timed out", target_label))?
            .map_err(|e| {
                format!(
                    "Connection error (kemungkinan host key berubah atau jaringan terputus): {}",
                    e
                )
            })?
        } else {
            let socket = tokio::time::timeout(
                connect_timeout,
                tokio::net::TcpStream::connect((host, port)),
            )
            .await
            .map_err(|_| {
                format!(
                    "Connection timed out to {}:{} after {}s",
                    host,
                    port,
                    connect_timeout.as_secs()
                )
            })?
            .map_err(|e| format!("Connection error: {}", e))?;
            let _ = socket.set_nodelay(true);
            tokio::time::timeout(
                handshake_timeout,
                client::connect_stream(config, socket, sh),
            )
            .await
            .map_err(|_| format!("SSH handshake timed out after {}s", handshake_timeout.as_secs()))?
            .map_err(|e| {
                format!(
                    "Connection error (kemungkinan host key berubah atau jaringan terputus): {}",
                    e
                )
            })?
        };

        Self::authenticate_handle(
            &mut target_handle,
            &target_label,
            username,
            password,
            private_key,
            passphrase,
            connect_timeout,
        )
        .await?;

        Ok((target_handle, jump_handles))
    }

    pub async fn connect_async(
        &self,
        app: AppHandle,
        session_id: String,
        host: String,
        port: u16,
        username: String,
        password: Option<String>,
        private_key: Option<String>,
        passphrase: Option<String>,
        cols: u32,
        rows: u32,
        sftp_sudo: Option<bool>,
        sftp_sudo_command: Option<String>,
        jump_hops: Option<Vec<JumpHop>>,
    ) -> Result<(), String> {
        let (session, jump_handles) = Self::open_and_auth_ssh_session(
            &app,
            &host,
            port,
            &username,
            password.as_deref(),
            private_key.as_deref(),
            passphrase.as_deref(),
            jump_hops.as_deref(),
            std::time::Duration::from_secs(20),
            std::time::Duration::from_secs(25),
        )
        .await?;

        // Try early open SFTP channel
        let mut sftp_client_opt = None;
        let is_sudo = sftp_sudo.unwrap_or(false);
        if let Ok(sftp_channel) = session.channel_open_session().await {
            let req_ok = if is_sudo {
                let cmd = Self::build_sudo_sftp_cmd(password.as_deref(), sftp_sudo_command.as_deref());
                sftp_channel.exec(true, cmd).await.is_ok()
            } else {
                sftp_channel.request_subsystem(true, "sftp").await.is_ok()
            };

            if req_ok {
                if let Ok(sftp) = SftpSession::new_with_config(sftp_channel.into_stream(), sftp_client_config()).await {
                    sftp_client_opt = Some(Arc::new(sftp));
                }
            }
        }

        // Open Interactive Terminal Channel
        let mut pty_channel = session
            .channel_open_session()
            .await
            .map_err(|e| format!("Interactive channel open failed: {}", e))?;

        pty_channel
            .request_pty(
                true,
                "xterm-256color",
                cols,
                rows,
                0,
                0,
                &[],
            )
            .await
            .map_err(|e| format!("PTY request failed: {}", e))?;

        pty_channel
            .request_shell(true)
            .await
            .map_err(|e| format!("Shell start failed: {}", e))?;

        let (input_tx, mut input_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let (resize_tx, mut resize_rx) = mpsc::unbounded_channel::<(u32, u32)>();

        let conn_id = self.next_conn_id.fetch_add(1, Ordering::SeqCst);
        let active = ActiveSession {
            conn_id,
            session_id: session_id.clone(),
            input_tx,
            resize_tx,
            session_handle: Arc::new(TokioMutex::new(session)),
            _jump_handles: jump_handles,
            sftp: sftp_client_opt,
            transfer_pool: Vec::new(),
            transfer_rr: Arc::new(AtomicUsize::new(0)),
            transfer_pool_init_lock: Arc::new(TokioMutex::new(())),
            transfer_pool_max_reached: false,
            transfer_gate: ConcurrencyGate::new(self.get_concurrency()),
            tar_support: None,
            sftp_sudo: is_sudo,
            sftp_sudo_command,
            host: host.clone(),
            password: password.clone(),
        };

        self.sessions.lock().insert(session_id.clone(), active);

        // Background handler for PTY I/O loop
        let app_clone = app.clone();
        let session_id_clone = session_id.clone();
        let sessions_map = Arc::clone(&self.sessions);
        let log_streams_map = Arc::clone(&self.log_streams);
        let active_tunnels_map = Arc::clone(&self.active_tunnels);
        let metrics_cache_map = Arc::clone(&self.metrics_cache);

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    res = input_rx.recv() => {
                        match res {
                            Some(input) => {
                                if pty_channel.data(&input[..]).await.is_err() {
                                    break;
                                }
                            }
                            None => break,
                        }
                    }
                    res = resize_rx.recv() => {
                        match res {
                            Some((c, r)) => {
                                let safe_cols = c.max(10);
                                let safe_rows = r.max(2);
                                let _ = pty_channel.window_change(safe_cols, safe_rows, 0, 0).await;
                            }
                            None => break,
                        }
                    }
                    msg = pty_channel.wait() => {
                        match msg {
                            Some(ChannelMsg::Data { ref data }) => {
                                let s = String::from_utf8_lossy(data).to_string();
                                let _ = app_clone.emit(&format!("ssh-data:{}", session_id_clone), s);
                            }
                            Some(ChannelMsg::ExtendedData { ref data, .. }) => {
                                let s = String::from_utf8_lossy(data).to_string();
                                let _ = app_clone.emit(&format!("ssh-data:{}", session_id_clone), s);
                            }
                            Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                                break;
                            }
                            _ => {}
                        }
                    }
                }
            }

            let removed_current = {
                let mut sessions = sessions_map.lock();
                if sessions.get(&session_id_clone).map(|s| s.conn_id) == Some(conn_id) {
                    sessions.remove(&session_id_clone);
                    true
                } else {
                    false
                }
            };

            if !removed_current {
                return;
            }

            metrics_cache_map.lock().remove(&session_id_clone);

            // Clean up any remaining log streams for this disconnected session
            let mut streams = log_streams_map.lock();
            let stream_ids: Vec<String> = streams
                .iter()
                .filter(|(_, s)| s.session_id == session_id_clone)
                .map(|(id, _)| id.clone())
                .collect();
            for id in stream_ids {
                if let Some(s) = streams.remove(&id) {
                    s.cancel.store(true, Ordering::SeqCst);
                    s.cancel_notify.notify_waiters();
                }
            }

            // Clean up any active tunnels for this disconnected session
            let mut tunnels = active_tunnels_map.lock();
            let tunnel_ids: Vec<String> = tunnels
                .iter()
                .filter(|(_, (info, _, _))| info.session_id == session_id_clone)
                .map(|(id, _)| id.clone())
                .collect();
            for id in tunnel_ids {
                if let Some((_, cancel, notify)) = tunnels.remove(&id) {
                    cancel.store(true, Ordering::SeqCst);
                    notify.notify_waiters();
                }
            }

            let _ = app_clone.emit(&format!("ssh-closed:{}", session_id_clone), ());
        });

        let _ = app.emit(&format!("ssh-connected:{}", session_id), conn_id);

        Ok(())
    }

    /// Execute a quick command in a dedicated session channel and collect output (with 120s timeout).
    /// Separates stdout and stderr, caps buffer size at 32 MiB, and reports non-zero exit failures
    /// when stdout is empty so remote errors are not silently disguised as success.
    pub async fn exec_command(&self, session_id: &str, command: &str) -> Result<String, String> {
        self.exec_command_timeout(session_id, command, std::time::Duration::from_secs(120)).await
    }

    /// Fix web file and folder permissions (directories -> 755, files -> 644)
    pub async fn fix_web_permissions(&self, session_id: &str, path: &str) -> Result<String, String> {
        let clean_path = if path.trim().is_empty() || path == "." { "." } else { path.trim() };
        let q_path = sh_quote(clean_path);
        let (is_sudo, password_opt, handle_opt) = {
            let sessions = self.sessions.lock();
            if let Some(s) = sessions.get(session_id) {
                (s.sftp_sudo, s.password.clone(), Some(s.session_handle.clone()))
            } else {
                (false, None, None)
            }
        };

        if let (Some(pass), Some(handle_arc)) = (password_opt.filter(|_| is_sudo), handle_opt) {
            // Send sudo password over SSH channel stdin instead of embedding it in argv / /proc/<pid>/cmdline
            let cmd = format!(
                "sudo -S -p '' sh -c 'find {p} -type d -exec chmod 755 {{}} + 2>/dev/null; find {p} -type f -exec chmod 644 {{}} + 2>/dev/null'",
                p = q_path.replace('\'', "'\\''")
            );
            let mut channel = {
                let handle = handle_arc.lock().await;
                let ch = handle
                    .channel_open_session()
                    .await
                    .map_err(|e| format!("Failed to open exec channel: {}", e))?;
                ch.exec(true, cmd)
                    .await
                    .map_err(|e| format!("Failed to exec command: {}", e))?;
                ch
            };
            let mut pw_line = pass.into_bytes();
            pw_line.push(b'\n');
            let _ = channel.data(&pw_line[..]).await;
            let _ = channel.eof().await;
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            let mut exit_status: Option<u32> = None;
            let collect = async {
                while let Some(msg) = channel.wait().await {
                    match msg {
                        ChannelMsg::Data { data } if stdout.len() < 1024 * 1024 => {
                            stdout.extend_from_slice(&data);
                        }
                        ChannelMsg::ExtendedData { data, .. } if stderr.len() < 256 * 1024 => {
                            stderr.extend_from_slice(&data);
                        }
                        ChannelMsg::ExitStatus { exit_status: code } => exit_status = Some(code),
                        ChannelMsg::Close => break,
                        _ => {}
                    }
                }
            };
            let _ = tokio::time::timeout(std::time::Duration::from_secs(60), collect).await;
            if let Some(code) = exit_status {
                if code != 0 && stdout.is_empty() {
                    let err = String::from_utf8_lossy(&stderr).trim().to_string();
                    return Err(if err.is_empty() { format!("fix_web_permissions exited with status {}", code) } else { err });
                }
            }
            return Ok(String::from_utf8_lossy(&stdout).to_string());
        }

        let cmd = if is_sudo {
            format!(
                "sudo -n find {p} -type d -exec chmod 755 {{}} + 2>/dev/null && sudo -n find {p} -type f -exec chmod 644 {{}} + 2>/dev/null",
                p = q_path
            )
        } else {
            format!(
                "{{ find {p} -type d -exec chmod 755 {{}} + 2>/dev/null && find {p} -type f -exec chmod 644 {{}} + 2>/dev/null; }} || {{ sudo -n find {p} -type d -exec chmod 755 {{}} + 2>/dev/null && sudo -n find {p} -type f -exec chmod 644 {{}} + 2>/dev/null; }}",
                p = q_path
            )
        };

        self.exec_command(session_id, &cmd).await
    }

    /// Non-destructive post-transfer permission check: adds world read/traverse only where
    /// missing, skipping already-readable entries and never stripping executable bits.
    pub async fn ensure_web_readable_permissions(&self, session_id: &str, path: &str) -> Result<String, String> {
        let clean_path = if path.trim().is_empty() || path == "." { "." } else { path.trim() };
        let q_path = sh_quote(clean_path);
        let is_sudo = self.sftp_get_sudo_status(session_id);
        let pfx = if is_sudo { "sudo -n " } else { "" };
        let cmd = format!(
            "{pfx}find {p} -type d ! -perm -005 -exec chmod o+rx {{}} + 2>/dev/null; {pfx}find {p} -type f ! -perm -004 -exec chmod o+r {{}} + 2>/dev/null",
            pfx = pfx, p = q_path
        );
        self.exec_command(session_id, &cmd).await
    }

    /// Execute a quick command in a dedicated session channel with a custom timeout.
    /// Captures stdout separately from stderr so warnings cannot corrupt structured output.
    fn cleanup_dead_session_resources(
        session_id: &str,
        metrics_cache: &Mutex<HashMap<String, SessionMetricsCache>>,
        log_streams: &Mutex<HashMap<String, LogStream>>,
        active_tunnels: &Mutex<HashMap<String, (ActiveTunnelInfo, Arc<AtomicBool>, Arc<tokio::sync::Notify>)>>,
        app: Option<&tauri::AppHandle>,
    ) {
        metrics_cache.lock().remove(session_id);

        let mut streams = log_streams.lock();
        let stream_ids: Vec<String> = streams
            .iter()
            .filter(|(_, s)| s.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in stream_ids {
            if let Some(s) = streams.remove(&id) {
                s.cancel.store(true, Ordering::SeqCst);
                s.cancel_notify.notify_waiters();
            }
        }
        drop(streams);

        let mut tunnels = active_tunnels.lock();
        let tunnel_ids: Vec<String> = tunnels
            .iter()
            .filter(|(_, (info, _, _))| info.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in tunnel_ids {
            if let Some((_, cancel, notify)) = tunnels.remove(&id) {
                cancel.store(true, Ordering::SeqCst);
                notify.notify_waiters();
            }
        }
        drop(tunnels);

        if let Some(app_ref) = app {
            let _ = app_ref.emit(&format!("ssh-closed:{}", session_id), ());
        }
    }

    pub async fn exec_command_timeout(
        &self,
        session_id: &str,
        command: &str,
        timeout: std::time::Duration,
    ) -> Result<String, String> {
        self.exec_command_timeout_with_stdin(session_id, command, timeout, None).await
    }

    pub async fn exec_command_timeout_with_stdin(
        &self,
        session_id: &str,
        command: &str,
        timeout: std::time::Duration,
        stdin_data: Option<String>,
    ) -> Result<String, String> {
        let session_opt = {
            let sessions = self.sessions.lock();
            sessions
                .get(session_id)
                .map(|s| (s.conn_id, s.session_handle.clone()))
        };

        if let Some((conn_id, handle_arc)) = session_opt {
            let command_str = command.to_string();
            let secs = timeout.as_secs();
            let sessions_map = Arc::clone(&self.sessions);
            let metrics_cache_map = Arc::clone(&self.metrics_cache);
            let log_streams_map = Arc::clone(&self.log_streams);
            let active_tunnels_map = Arc::clone(&self.active_tunnels);
            let app_handle_ref = self.app_handle.lock().clone();
            let sid_owned = session_id.to_string();
            let exec_fut = async move {
                let mut channel = {
                    let handle = handle_arc.lock().await;
                    if handle.is_closed() {
                        let removed = {
                            let mut sessions = sessions_map.lock();
                            if sessions.get(&sid_owned).map(|s| s.conn_id) == Some(conn_id) {
                                sessions.remove(&sid_owned);
                                true
                            } else {
                                false
                            }
                        };
                        if removed {
                            Self::cleanup_dead_session_resources(
                                &sid_owned,
                                &metrics_cache_map,
                                &log_streams_map,
                                &active_tunnels_map,
                                app_handle_ref.as_ref(),
                            );
                        }
                        return Err("Session closed".to_string());
                    }
                    let ch = match handle.channel_open_session().await {
                        Ok(ch) => ch,
                        Err(e) => {
                            if handle.is_closed() {
                                let removed = {
                                    let mut sessions = sessions_map.lock();
                                    if sessions.get(&sid_owned).map(|s| s.conn_id) == Some(conn_id) {
                                        sessions.remove(&sid_owned);
                                        true
                                    } else {
                                        false
                                    }
                                };
                                if removed {
                                    Self::cleanup_dead_session_resources(
                                        &sid_owned,
                                        &metrics_cache_map,
                                        &log_streams_map,
                                        &active_tunnels_map,
                                        app_handle_ref.as_ref(),
                                    );
                                }
                                return Err(format!("Session closed: {}", e));
                            }
                            return Err(format!("Failed to open exec channel: {}", e));
                        }
                    };

                    if let Err(e) = ch.exec(true, command_str).await {
                        if handle.is_closed() {
                            let removed = {
                                let mut sessions = sessions_map.lock();
                                if sessions.get(&sid_owned).map(|s| s.conn_id) == Some(conn_id) {
                                    sessions.remove(&sid_owned);
                                    true
                                } else {
                                    false
                                }
                            };
                            if removed {
                                Self::cleanup_dead_session_resources(
                                    &sid_owned,
                                    &metrics_cache_map,
                                    &log_streams_map,
                                    &active_tunnels_map,
                                    app_handle_ref.as_ref(),
                                );
                            }
                            return Err(format!("Session closed: {}", e));
                        }
                        return Err(format!("Failed to exec command: {}", e));
                    }
                    ch
                };

                if let Some(input) = stdin_data {
                    let _ = channel.data(input.as_bytes()).await;
                    let _ = channel.eof().await;
                }

                const MAX_STDOUT_BYTES: usize = 32 * 1024 * 1024;
                const MAX_STDERR_BYTES: usize = 1 * 1024 * 1024;
                let mut stdout = Vec::new();
                let mut stderr = Vec::new();
                let mut exit_status: Option<u32> = None;
                while let Some(msg) = channel.wait().await {
                    match msg {
                        ChannelMsg::Data { data } => {
                            if stdout.len() < MAX_STDOUT_BYTES {
                                let rem = MAX_STDOUT_BYTES - stdout.len();
                                stdout.extend_from_slice(&data[..data.len().min(rem)]);
                            }
                        }
                        ChannelMsg::ExtendedData { data, .. } => {
                            if stderr.len() < MAX_STDERR_BYTES {
                                let rem = MAX_STDERR_BYTES - stderr.len();
                                stderr.extend_from_slice(&data[..data.len().min(rem)]);
                            }
                        }
                        ChannelMsg::ExitStatus { exit_status: code } => {
                            exit_status = Some(code);
                        }
                        ChannelMsg::Close => break,
                        _ => {}
                    }
                }

                if stdout.is_empty() && !stderr.is_empty() {
                    let err_text = String::from_utf8_lossy(&stderr).trim().to_string();
                    if exit_status.unwrap_or(1) != 0 {
                        return Err(err_text);
                    }
                    return Ok(err_text);
                }
                if let Some(code) = exit_status {
                    if code != 0 && stdout.is_empty() {
                        return Err(format!("Command exited with status {}", code));
                    }
                }
                Ok(String::from_utf8_lossy(&stdout).to_string())
            };

            return match tokio::time::timeout(timeout, exec_fut).await {
                Ok(res) => res,
                Err(_) => Err(format!("Perintah timeout setelah {} detik", secs)),
            };
        }

        Err("Session not found".into())
    }

    /// Fetch server CPU, RAM, Disk, and Uptime metrics
    pub async fn get_metrics(&self, session_id: &str) -> Result<ServerMetrics, String> {
        let script = r#"
export LC_ALL=C
echo "---CPU---"
CPU_VAL=$(top -bn1 2>/dev/null | grep -i "Cpu(s)" | sed "s/.*, *\([0-9.]*\)%* id.*/\1/" | awk '{print 100 - $1}')
if [ -z "$CPU_VAL" ]; then
  CPU_VAL=$(awk '/^cpu / {t=$2+$3+$4+$5+$6+$7+$8+$9; i=$5+$6; if(t>0) printf "%.1f", (t-i)*100/t}' /proc/stat 2>/dev/null)
fi
echo "$CPU_VAL"
echo "---RAM---"
free -m 2>/dev/null | awk '/^Mem:/{printf "%s %s\n", $3,$2}'
echo "---DISK---"
(df -P -h / 2>/dev/null || df -h / 2>/dev/null) | awk 'NR==2{printf "%s %s %s\n", $3,$2,$5}'
echo "---UPTIME---"
uptime -p 2>/dev/null || uptime 2>/dev/null
echo "---LOAD---"
if [ -r /proc/loadavg ]; then
  awk '{print $1", "$2", "$3}' /proc/loadavg
else
  uptime 2>/dev/null | awk -F'load average:' '{print $2}'
fi
"#;

        let output = self
            .exec_command_timeout(session_id, script, std::time::Duration::from_secs(12))
            .await?;
        let mut metrics = ServerMetrics::default();

        let mut current_section = "";
        for line in output.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("---") && trimmed.ends_with("---") {
                current_section = trimmed;
                continue;
            }
            if trimmed.is_empty() {
                continue;
            }

            match current_section {
                "---CPU---" => {
                    if let Ok(v) = trimmed.parse::<f32>() {
                        metrics.cpu_usage = (v * 10.0).round() / 10.0;
                    }
                }
                "---RAM---" => {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 2 {
                        let used = parts[0].parse::<u64>().unwrap_or(0);
                        let total = parts[1].parse::<u64>().unwrap_or(1);
                        metrics.ram_used_mb = used;
                        metrics.ram_total_mb = total;
                        if total > 0 {
                            metrics.ram_percent = ((used as f32 / total as f32) * 1000.0).round() / 10.0;
                        }
                    }
                }
                "---DISK---" => {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 3 {
                        metrics.disk_used = parts[0].to_string();
                        metrics.disk_total = parts[1].to_string();
                        let pct_str = parts[2].trim_end_matches('%');
                        if let Ok(pct) = pct_str.parse::<f32>() {
                            metrics.disk_percent = pct;
                        }
                    }
                }
                "---UPTIME---" => {
                    metrics.uptime = trimmed.to_string();
                }
                "---LOAD---" => {
                    metrics.load_avg = trimmed.to_string();
                }
                _ => {}
            }
        }

        Ok(metrics)
    }

    fn build_metrics_full_script(need_cpu_sample: bool) -> String {
        let sleep_block = if need_cpu_sample {
            r#"
if [ -r /proc/stat ]; then
  sleep 0.15
  echo "---PROCSTAT2---"
  grep '^cpu ' /proc/stat | head -n 1
fi
"#
        } else {
            ""
        };

        format!(
            r#"
export LC_ALL=C
if [ -r /proc/stat ]; then
  echo "---PROCSTAT---"
  grep '^cpu ' /proc/stat | head -n 1
fi
{}
if [ ! -r /proc/stat ]; then
  echo "---CPU---"
  top -bn1 2>/dev/null | grep -i "Cpu(s)" | sed "s/.*, *\([0-9.]*\)%* id.*/\1/" | awk '{{print 100 - $1}}'
fi
if [ -r /proc/meminfo ]; then
  echo "---MEMINFO---"
  awk '/^(MemTotal|MemAvailable|MemFree|Buffers|Cached|SReclaimable|SwapTotal|SwapFree):/{{print $1, $2}}' /proc/meminfo
else
  echo "---RAM---"
  free -m 2>/dev/null | awk '/^Mem:/{{printf "M %s %s\n", $3,$2}} /^Swap:/{{printf "S %s %s\n", $3,$2}}'
fi
echo "---DISK---"
(df -P -h / 2>/dev/null || df -h / 2>/dev/null) | awk 'NR==2{{printf "%s %s %s %s\n", $3,$2,$4,$5}}'
if [ -r /proc/net/dev ]; then
  echo "---NET---"
  awk 'NR>2{{gsub(/:/, " "); if($1 != "lo"){{rx+=$2; tx+=$10}}}} END{{printf "%.0f %.0f\n", rx+0, tx+0}}' /proc/net/dev
fi
echo "---UPTIME---"
uptime -p 2>/dev/null || uptime 2>/dev/null
echo "---LOAD---"
if [ -r /proc/loadavg ]; then
  awk '{{print $1", "$2", "$3}}' /proc/loadavg
else
  uptime 2>/dev/null | awk -F'load average:' '{{print $2}}'
fi
echo "---CORES---"
nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1
echo "---TOPPROC---"
(ps -eo pid,user,%cpu,%mem,args --sort=-%cpu 2>/dev/null || ps -eo pid,user,%cpu,%mem,comm --sort=-%cpu 2>/dev/null || ps -eo pid,user,%cpu,%mem,comm 2>/dev/null) | awk 'NR>1 && NR<=11{{print}}'
"#,
            sleep_block
        )
    }

    fn parse_metrics_full_output(
        output: &str,
    ) -> (
        ServerMetricsFull,
        Option<CpuCounterSample>,
        Option<CpuCounterSample>,
        Option<(u64, u64)>,
    ) {
        let mut metrics = ServerMetricsFull::default();

        let mut procstat1: Option<CpuCounterSample> = None;
        let mut procstat2: Option<CpuCounterSample> = None;
        let mut mem_total_kb: u64 = 0;
        let mut mem_avail_kb: Option<u64> = None;
        let mut mem_free_kb: u64 = 0;
        let mut buffers_kb: u64 = 0;
        let mut cached_kb: u64 = 0;
        let mut sreclaimable_kb: u64 = 0;
        let mut swap_total_kb: u64 = 0;
        let mut swap_free_kb: u64 = 0;
        let mut saw_meminfo = false;
        let mut current_net: Option<(u64, u64)> = None;

        let mut current_section = "";
        for line in output.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("---") && trimmed.ends_with("---") {
                current_section = trimmed;
                continue;
            }
            if trimmed.is_empty() {
                continue;
            }

            match current_section {
                "---PROCSTAT---" => {
                    procstat1 = parse_proc_stat_cpu(trimmed);
                }
                "---PROCSTAT2---" => {
                    procstat2 = parse_proc_stat_cpu(trimmed);
                }
                "---CPU---" => {
                    if let Ok(v) = trimmed.parse::<f32>() {
                        metrics.cpu_usage = ((v * 10.0).round() / 10.0).clamp(0.0, 100.0);
                    }
                }
                "---MEMINFO---" => {
                    saw_meminfo = true;
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 2 {
                        let val = parts[1].parse::<u64>().unwrap_or(0);
                        match parts[0] {
                            "MemTotal:" => mem_total_kb = val,
                            "MemAvailable:" => mem_avail_kb = Some(val),
                            "MemFree:" => mem_free_kb = val,
                            "Buffers:" => buffers_kb = val,
                            "Cached:" => cached_kb = val,
                            "SReclaimable:" => sreclaimable_kb = val,
                            "SwapTotal:" => swap_total_kb = val,
                            "SwapFree:" => swap_free_kb = val,
                            _ => {}
                        }
                    }
                }
                "---RAM---" => {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 3 && (parts[0] == "M" || parts[0] == "S") {
                        let used = parts[1].parse::<u64>().unwrap_or(0);
                        let total = parts[2].parse::<u64>().unwrap_or(0);
                        if parts[0] == "M" {
                            metrics.ram_used_mb = used;
                            metrics.ram_total_mb = total;
                            metrics.ram_available_mb = total.saturating_sub(used);
                            if total > 0 {
                                metrics.ram_percent = ((used as f32 / total as f32) * 1000.0).round() / 10.0;
                            }
                        } else {
                            metrics.swap_used_mb = used;
                            metrics.swap_total_mb = total;
                            if total > 0 {
                                metrics.swap_percent = ((used as f32 / total as f32) * 1000.0).round() / 10.0;
                            }
                        }
                    }
                }
                "---DISK---" => {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 4 {
                        metrics.disk_used = parts[0].to_string();
                        metrics.disk_total = parts[1].to_string();
                        metrics.disk_avail = parts[2].to_string();
                        let pct_str = parts[3].trim_end_matches('%');
                        if let Ok(pct) = pct_str.parse::<f32>() {
                            metrics.disk_percent = pct.clamp(0.0, 100.0);
                        }
                    } else if parts.len() >= 3 {
                        metrics.disk_used = parts[0].to_string();
                        metrics.disk_total = parts[1].to_string();
                        let pct_str = parts[2].trim_end_matches('%');
                        if let Ok(pct) = pct_str.parse::<f32>() {
                            metrics.disk_percent = pct.clamp(0.0, 100.0);
                        }
                    }
                }
                "---NET---" => {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 2 {
                        if let (Ok(rx), Ok(tx)) = (parts[0].parse::<u64>(), parts[1].parse::<u64>()) {
                            current_net = Some((rx, tx));
                        }
                    }
                }
                "---UPTIME---" => {
                    metrics.uptime = trimmed.to_string();
                }
                "---LOAD---" => {
                    metrics.load_avg = trimmed.to_string();
                }
                "---CORES---" => {
                    metrics.cpu_cores = trimmed.parse::<u32>().unwrap_or(1).max(1);
                }
                "---TOPPROC---" => {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 5 {
                        let pid = parts[0].to_string();
                        if !pid.chars().all(|c| c.is_ascii_digit()) {
                            continue;
                        }
                        let user = parts[1].to_string();
                        let cpu = parts[2].parse::<f32>().unwrap_or(0.0);
                        let mem = parts[3].parse::<f32>().unwrap_or(0.0);
                        let command = truncate_command(parts[4..].join(" "), 160);
                        metrics.top_processes.push(ProcessItem {
                            pid,
                            user,
                            cpu,
                            mem,
                            command,
                        });
                    }
                }
                _ => {}
            }
        }

        if saw_meminfo && mem_total_kb > 0 {
            let avail_kb = mem_avail_kb
                .unwrap_or_else(|| {
                    mem_free_kb
                        .saturating_add(buffers_kb)
                        .saturating_add(cached_kb)
                        .saturating_add(sreclaimable_kb)
                })
                .min(mem_total_kb);
            let used_kb = mem_total_kb.saturating_sub(avail_kb);
            metrics.ram_total_mb = mem_total_kb / 1024;
            metrics.ram_available_mb = avail_kb / 1024;
            metrics.ram_used_mb = used_kb / 1024;
            metrics.ram_percent =
                (((used_kb as f64 / mem_total_kb as f64) * 1000.0).round() as f32 / 10.0)
                    .clamp(0.0, 100.0);

            if swap_total_kb > 0 {
                let swap_used_kb = swap_total_kb.saturating_sub(swap_free_kb.min(swap_total_kb));
                metrics.swap_total_mb = swap_total_kb / 1024;
                metrics.swap_used_mb = swap_used_kb / 1024;
                metrics.swap_percent =
                    (((swap_used_kb as f64 / swap_total_kb as f64) * 1000.0).round() as f32 / 10.0)
                        .clamp(0.0, 100.0);
            }
        }

        if let (Some(p1), Some(p2)) = (procstat1, procstat2) {
            if let Some((usage, iowait)) = compute_cpu_delta(p1, p2) {
                metrics.cpu_usage = usage;
                metrics.cpu_iowait = iowait;
            }
        }

        (metrics, procstat1, procstat2, current_net)
    }

    /// Fetch full server metrics with delta-based CPU/iowait & network throughput,
    /// /proc/meminfo RAM/Swap accuracy, root disk availability, and Top 10 processes.
    pub async fn get_metrics_full(&self, session_id: &str) -> Result<ServerMetricsFull, String> {
        let prev_cache = self
            .metrics_cache
            .lock()
            .get(session_id)
            .cloned()
            .unwrap_or_default();
        let need_cpu_sample = prev_cache.cpu.is_none();
        let script = Self::build_metrics_full_script(need_cpu_sample);

        let output = self
            .exec_command_timeout(session_id, &script, std::time::Duration::from_secs(15))
            .await?;
        let now = Instant::now();
        let (mut metrics, procstat1, procstat2, current_net) = Self::parse_metrics_full_output(&output);

        // Update cached delta counters for accurate instantaneous CPU & network rates.
        let mut cache = self.metrics_cache.lock();
        let entry = cache.entry(session_id.to_string()).or_default();

        if let Some(curr) = procstat2.or(procstat1) {
            if procstat1.is_none() || procstat2.is_none() {
                if let Some(prev) = entry.cpu {
                    if let Some((usage, iowait)) = compute_cpu_delta(prev, curr) {
                        metrics.cpu_usage = usage;
                        metrics.cpu_iowait = iowait;
                    }
                }
            }
            entry.cpu = Some(curr);
        }

        if let Some((rx, tx)) = current_net {
            if let Some(prev_net) = entry.net {
                let elapsed = now.duration_since(prev_net.at).as_secs_f64();
                if elapsed >= 0.05 && rx >= prev_net.rx_bytes && tx >= prev_net.tx_bytes {
                    metrics.net_rx_bps = ((rx - prev_net.rx_bytes) as f64 / elapsed).round() as u64;
                    metrics.net_tx_bps = ((tx - prev_net.tx_bytes) as f64 / elapsed).round() as u64;
                    metrics.net_ready = true;
                }
            }
            entry.net = Some(NetCounterSample {
                rx_bytes: rx,
                tx_bytes: tx,
                at: now,
            });
        }

        Ok(metrics)
    }

    async fn open_ephemeral_channel(
        handle: &client::Handle<ClientHandler>,
        command: &str,
    ) -> Result<russh::Channel<client::Msg>, String> {
        let channel = handle
            .channel_open_session()
            .await
            .map_err(|e| format!("Failed to open exec channel: {}", e))?;
        channel
            .exec(true, command.to_string())
            .await
            .map_err(|e| format!("Failed to exec command: {}", e))?;
        Ok(channel)
    }

    async fn await_ephemeral_channel(
        mut channel: russh::Channel<client::Msg>,
        started: Instant,
        stdin_data: Option<&str>,
        timeout: std::time::Duration,
        max_stdout: usize,
        max_stderr: usize,
    ) -> Result<EphemeralExecResult, String> {
        let stdin_owned = stdin_data.map(|s| s.to_string());

        let fut = async move {
            if let Some(input) = stdin_owned {
                let _ = channel.data(input.as_bytes()).await;
                let _ = channel.eof().await;
            }

            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            let mut exit_code: i32 = 0;
            let mut saw_exit = false;

            while let Some(msg) = channel.wait().await {
                match msg {
                    ChannelMsg::Data { data } => {
                        if stdout.len() < max_stdout {
                            let rem = max_stdout - stdout.len();
                            stdout.extend_from_slice(&data[..data.len().min(rem)]);
                        }
                    }
                    ChannelMsg::ExtendedData { data, .. } => {
                        if stderr.len() < max_stderr {
                            let rem = max_stderr - stderr.len();
                            stderr.extend_from_slice(&data[..data.len().min(rem)]);
                        }
                    }
                    ChannelMsg::ExitStatus { exit_status } => {
                        exit_code = exit_status as i32;
                        saw_exit = true;
                    }
                    ChannelMsg::Close => break,
                    _ => {}
                }
            }

            Ok::<EphemeralExecResult, String>(EphemeralExecResult {
                stdout: String::from_utf8_lossy(&stdout).to_string(),
                stderr: String::from_utf8_lossy(&stderr).to_string(),
                exit_code: if saw_exit { exit_code } else { 0 },
                timed_out: false,
                duration_ms: started.elapsed().as_millis() as u64,
            })
        };

        match tokio::time::timeout(timeout, fut).await {
            Ok(res) => res,
            Err(_) => Ok(EphemeralExecResult {
                stdout: String::new(),
                stderr: format!("Perintah timeout setelah {} detik", timeout.as_secs()),
                exit_code: 124,
                timed_out: true,
                duration_ms: started.elapsed().as_millis() as u64,
            }),
        }
    }

    async fn run_ephemeral_channel_command(
        handle: &client::Handle<ClientHandler>,
        command: &str,
        stdin_data: Option<&str>,
        timeout: std::time::Duration,
        max_stdout: usize,
        max_stderr: usize,
    ) -> Result<EphemeralExecResult, String> {
        let started = Instant::now();
        let channel = Self::open_ephemeral_channel(handle, command).await?;
        Self::await_ephemeral_channel(channel, started, stdin_data, timeout, max_stdout, max_stderr)
            .await
    }

    async fn disconnect_ephemeral_handles(
        target: client::Handle<ClientHandler>,
        jump_handles: Vec<Arc<TokioMutex<client::Handle<ClientHandler>>>>,
        reason: &str,
    ) {
        let _ = target
            .disconnect(russh::Disconnect::ByApplication, reason, "en")
            .await;
        for jh in jump_handles.into_iter().rev() {
            let guard = jh.lock().await;
            let _ = guard
                .disconnect(russh::Disconnect::ByApplication, reason, "en")
                .await;
        }
    }

    pub async fn fleet_probe(
        &self,
        app: &AppHandle,
        active_session_id: Option<&str>,
        host: &str,
        port: u16,
        username: &str,
        password: Option<&str>,
        private_key: Option<&str>,
        passphrase: Option<&str>,
        jump_hops: Option<&[JumpHop]>,
    ) -> Result<FleetProbeResult, String> {
        let started = Instant::now();
        if let Some(sid) = active_session_id {
            if self.has_active_session(sid) {
                if let Ok(metrics) = self.get_metrics_full(sid).await {
                    return Ok(FleetProbeResult {
                        metrics,
                        latency_ms: started.elapsed().as_millis() as u64,
                        reused_active: true,
                    });
                }
            }
        }

        let (handle, jump_handles) = Self::open_and_auth_ssh_session(
            app,
            host,
            port,
            username,
            password,
            private_key,
            passphrase,
            jump_hops,
            std::time::Duration::from_secs(8),
            std::time::Duration::from_secs(10),
        )
        .await?;

        let latency_ms = started.elapsed().as_millis() as u64;
        let script = Self::build_metrics_full_script(true);
        let res = Self::run_ephemeral_channel_command(
            &handle,
            &script,
            None,
            std::time::Duration::from_secs(10),
            512 * 1024,
            128 * 1024,
        )
        .await;

        Self::disconnect_ephemeral_handles(handle, jump_handles, "probe complete").await;

        let exec_res = res?;
        if exec_res.timed_out {
            return Err("Timeout mengambil metrik server".to_string());
        }
        let (metrics, _, _, _) = Self::parse_metrics_full_output(&exec_res.stdout);
        Ok(FleetProbeResult {
            metrics,
            latency_ms,
            reused_active: false,
        })
    }

    pub async fn exec_ephemeral(
        &self,
        app: &AppHandle,
        active_session_id: Option<&str>,
        host: &str,
        port: u16,
        username: &str,
        password: Option<&str>,
        private_key: Option<&str>,
        passphrase: Option<&str>,
        jump_hops: Option<&[JumpHop]>,
        command: &str,
        stdin_data: Option<&str>,
        timeout_secs: u64,
    ) -> Result<EphemeralExecResult, String> {
        let clamped_secs = timeout_secs.clamp(5, 300);
        let timeout = std::time::Duration::from_secs(clamped_secs);

        if let Some(sid) = active_session_id {
            let handle_opt = {
                let sessions = self.sessions.lock();
                sessions.get(sid).map(|s| s.session_handle.clone())
            };
            if let Some(handle_arc) = handle_opt {
                let started = Instant::now();
                // Lock ONLY while opening the channel and sending exec; drop the handle mutex
                // immediately so long-running broadcast commands never block SFTP/exec/tunnels.
                let opened_opt = {
                    let handle = handle_arc.lock().await;
                    if handle.is_closed() {
                        None
                    } else {
                        Some(Self::open_ephemeral_channel(&handle, command).await?)
                    }
                };
                if let Some(channel) = opened_opt {
                    return Self::await_ephemeral_channel(
                        channel,
                        started,
                        stdin_data,
                        timeout,
                        4 * 1024 * 1024,
                        1 * 1024 * 1024,
                    )
                    .await;
                }
            }
        }

        let (handle, jump_handles) = Self::open_and_auth_ssh_session(
            app,
            host,
            port,
            username,
            password,
            private_key,
            passphrase,
            jump_hops,
            std::time::Duration::from_secs(12),
            std::time::Duration::from_secs(15),
        )
        .await?;

        let res = Self::run_ephemeral_channel_command(
            &handle,
            command,
            stdin_data,
            timeout,
            4 * 1024 * 1024,
            1 * 1024 * 1024,
        )
        .await;

        Self::disconnect_ephemeral_handles(handle, jump_handles, "broadcast complete").await;

        res
    }

    /// Enumerate running applications from the three log-capable runtimes.
    /// Each source is probed independently so a missing tool never aborts the scan.
    pub async fn list_running_apps(&self, session_id: &str) -> Result<String, String> {
        // An SSH exec channel does not source .bashrc/.profile, so PATH is minimal
        // (`/usr/bin:/bin`). PM2 is usually installed outside that (npm global, nvm),
        // so `command -v pm2` alone would miss it entirely.
        let script = r#"
export PATH="$HOME/.npm-global/bin:$HOME/.local/bin:$HOME/.volta/bin:$HOME/.asdf/shims:$HOME/.local/share/mise/shims:$HOME/.nodenv/shims:$HOME/.local/share/pnpm:$HOME/.yarn/bin:$HOME/.bun/bin:/usr/local/bin:/usr/bin:/bin:/snap/bin:/opt/homebrew/bin:$PATH"

# Collect every candidate pm2 path across standard globals, nvm (all versions,
# not just lexicographical tail -1), fnm, volta, asdf, mise, nodenv, pnpm, yarn,
# bun, aaPanel/www, /opt/node*, and login shell PATH.
find_pm2_bin() {
  for c in \
    "$(command -v pm2 2>/dev/null)" \
    "$(command -v bash >/dev/null 2>&1 && bash -lc 'command -v pm2 2>/dev/null' 2>/dev/null | tail -n 1)" \
    "$HOME/.npm-global/bin/pm2" \
    "$HOME/.local/bin/pm2" \
    "$HOME/.volta/bin/pm2" \
    "$HOME/.asdf/shims/pm2" \
    "$HOME/.local/share/mise/shims/pm2" \
    "$HOME/.nodenv/shims/pm2" \
    "$HOME/.local/share/pnpm/pm2" \
    "$HOME/.yarn/bin/pm2" \
    "$HOME/.bun/bin/pm2" \
    "$(command -v npm >/dev/null 2>&1 && printf '%s/bin/pm2' "$(npm prefix -g 2>/dev/null)")" \
    "/usr/local/bin/pm2" \
    "/usr/bin/pm2" \
    "/opt/homebrew/bin/pm2" \
    "/usr/local/lib/node_modules/pm2/bin/pm2" \
    "/usr/lib/node_modules/pm2/bin/pm2"; do
    if [ -n "$c" ] && [ -x "$c" ]; then
      printf '%s\n' "$c"
      return 0
    fi
  done

  # Search all versioned Node directories (nvm, fnm, aaPanel, /opt/node*).
  for base in \
    "${NVM_DIR:-$HOME/.nvm}/versions/node" \
    "$HOME/.nvm/versions/node" \
    "/usr/local/nvm/versions/node" \
    "/root/.nvm/versions/node" \
    "$HOME/.local/share/fnm/node-versions" \
    "$HOME/.fnm/node-versions" \
    "/www/server/nvm/versions/node" \
    "/www/server/nodejs" \
    "/opt"; do
    [ -d "$base" ] || continue
    for c in "$base"/*/bin/pm2 "$base"/*/installation/bin/pm2 "$base"/node*/bin/pm2; do
      if [ -f "$c" ] && [ -x "$c" ]; then
        printf '%s\n' "$c"
        return 0
      fi
    done
  done
  return 1
}

PM2="$(find_pm2_bin || true)"
PM2_SUDO="no"

# If the SSH user cannot see root's nvm/pm2 (0700), probe via passwordless sudo.
if [ -z "$PM2" ] && command -v sudo >/dev/null 2>&1 && sudo -n true >/dev/null 2>&1; then
  PM2="$(sudo -n sh -c '
    for c in \
      "$(command -v pm2 2>/dev/null)" \
      /root/.nvm/versions/node/*/bin/pm2 \
      /usr/local/nvm/versions/node/*/bin/pm2 \
      /root/.volta/bin/pm2 \
      /root/.local/share/pnpm/pm2 \
      /root/.npm-global/bin/pm2 \
      /usr/local/bin/pm2 \
      /usr/bin/pm2 \
      /www/server/nvm/versions/node/*/bin/pm2 \
      /www/server/nodejs/*/bin/pm2; do
      if [ -n "$c" ] && [ -x "$c" ]; then printf "%s\n" "$c"; exit 0; fi
    done
  ' 2>/dev/null || true)"
  if [ -n "$PM2" ]; then PM2_SUDO="yes"; fi
fi

echo "---PM2FOUND---"
if [ -n "$PM2" ]; then echo "yes"; else echo "no"; fi
echo "---END---"
echo "---PM2---"
if [ -n "$PM2" ]; then
  PM2_DIR="$(dirname "$PM2")"
  if [ "$PM2_SUDO" = "yes" ]; then
    sudo -n env "PATH=$PM2_DIR:$PATH" "$PM2" jlist 2>/dev/null || echo "[]"
  else
    PATH="$PM2_DIR:$PATH" "$PM2" jlist 2>/dev/null || (command -v bash >/dev/null 2>&1 && bash -lc '"$1" jlist' _ "$PM2" 2>/dev/null) || echo "[]"
  fi
else
  echo "[]"
fi
echo "---END---"
echo "---DOCKER---"
DOCKER=""
for c in "$(command -v docker 2>/dev/null)" "/usr/bin/docker" "/usr/local/bin/docker" "/snap/bin/docker"; do
  if [ -n "$c" ] && [ -x "$c" ]; then DOCKER="$c"; break; fi
done
DOCKER_SUDO="no"
if [ -n "$DOCKER" ]; then
  if "$DOCKER" ps --format '{{.Names}}' >/dev/null 2>&1; then
    "$DOCKER" ps --format '{{.Names}}|{{.Image}}|{{.Status}}' 2>/dev/null
  elif sudo -n "$DOCKER" ps --format '{{.Names}}' >/dev/null 2>&1; then
    # Passwordless sudo works, but the user is not in the docker group.
    DOCKER_SUDO="yes"
    sudo -n "$DOCKER" ps --format '{{.Names}}|{{.Image}}|{{.Status}}' 2>/dev/null
  fi
fi
echo "---END---"
echo "---DOCKERSUDO---"
echo "$DOCKER_SUDO"
echo "---END---"
echo "---SYSTEMD---"
if command -v systemctl >/dev/null 2>&1; then systemctl list-units --type=service --state=running --no-legend --no-pager --plain 2>/dev/null | awk '{print $1"~"$4"~"$5}'; fi
echo "---END---"
echo "---WEBROOT---"
# Applications that were deployed by copying files rather than by a process
# manager: Laravel, WordPress, Django and friends own no PM2 process and no
# systemd unit, so PM2/Docker/systemd alone would never list them.
# Format: name|path|stack|logfile   (logfile is empty when no known log exists)
for ROOT in /var/www /srv/http /usr/share/nginx/html; do
  [ -d "$ROOT" ] || continue
  for D in "$ROOT"/*; do
    [ -d "$D" ] || continue
    case "$(basename "$D")" in
      html|default|nginx|apache2|_default) continue ;;
    esac
    STACK=""
    LOG=""
    if [ -f "$D/artisan" ]; then
      STACK="Laravel"; LOG="$D/storage/logs/laravel.log"
    elif [ -f "$D/wp-config.php" ] || [ -f "$D/public/wp-config.php" ]; then
      STACK="WordPress"; LOG="$D/wp-content/debug.log"
    elif [ -f "$D/manage.py" ]; then
      STACK="Django"; LOG="$D/logs/app.log"
    elif [ -f "$D/next.config.js" ] || [ -f "$D/next.config.mjs" ] || [ -f "$D/next.config.ts" ]; then
      STACK="Next.js"; LOG="$D/.next/logs/app.log"
    elif [ -f "$D/nuxt.config.ts" ] || [ -f "$D/nuxt.config.js" ]; then
      STACK="Nuxt"; LOG="$D/.output/logs/app.log"
    elif [ -f "$D/bin/console" ] || [ -f "$D/symfony.lock" ]; then
      STACK="Symfony"; LOG="$D/var/log/dev.log"
    elif [ -f "$D/public/index.php" ] || [ -f "$D/index.php" ]; then
      STACK="PHP"; LOG=""
    elif [ -f "$D/composer.json" ]; then
      STACK="PHP (Composer)"; LOG=""
    elif [ -f "$D/package.json" ]; then
      STACK="Node.js"; LOG=""
    fi
    [ -n "$STACK" ] || continue
    # Only advertise a log that actually exists, so the viewer does not have to
    # explain a missing file for every framework.
    if [ -n "$LOG" ] && [ ! -f "$LOG" ]; then LOG=""; fi
    printf '%s|%s|%s|%s\n' "$(basename "$D")" "$D" "$STACK" "$LOG"
  done
done
echo "---END---"
"#;

        self.exec_command(session_id, script).await
    }

    /// Start a live `tail -f` on its own SSH channel and stream chunks to the frontend.
    ///
    /// The command is executed directly on the channel (never backgrounded with `&`,
    /// `nohup`, or setsid) so the remote process is tied to the channel's lifetime.
    /// Dropping the channel makes the server send EOF/SIGHUP and `tail` exits, which
    /// is what keeps us from leaking processes on the user's server.
    pub async fn start_log_stream(
        &self,
        session_id: &str,
        command: &str,
        label: &str,
    ) -> Result<String, String> {
        const MAX_STREAMS: usize = 10;

        {
            let mut streams = self.log_streams.lock();
            streams.retain(|_, s| !s.cancel.load(Ordering::SeqCst));
            if streams.len() >= MAX_STREAMS {
                return Err(format!(
                    "Batas {} log stream aktif tercapai. Hentikan stream yang sedang berjalan sebelum membuka yang baru.",
                    MAX_STREAMS
                ));
            }
        }

        let handle_arc = {
            let sessions = self.sessions.lock();
            match sessions.get(session_id) {
                Some(s) => s.session_handle.clone(),
                None => return Err("Session not found".into()),
            }
        };

        let (input_tx, mut input_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        let (resize_tx, mut resize_rx) = mpsc::unbounded_channel::<(u32, u32)>();

        let command_str = command.to_string();
        let channel = {
            let handle = handle_arc.lock().await;
            let ch = handle
                .channel_open_session()
                .await
                .map_err(|e| format!("Gagal membuka channel log: {}", e))?;

            // Allocate PTY so interactive commands and prompts function seamlessly
            let _ = ch
                .request_pty(
                    false,
                    "xterm-256color",
                    120,
                    32,
                    0,
                    0,
                    &[],
                )
                .await;

            ch.exec(true, command_str)
                .await
                .map_err(|e| format!("Gagal menjalankan perintah log: {}", e))?;
            ch
        };

        let stream_seq = self.next_stream_id.fetch_add(1, Ordering::Relaxed);
        let stream_id = format!("log_{}_{}_{}", session_id, chrono::Local::now().timestamp_millis(), stream_seq);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_notify = Arc::new(tokio::sync::Notify::new());

        {
            let mut streams = self.log_streams.lock();
            streams.insert(
                stream_id.clone(),
                LogStream {
                    session_id: session_id.to_string(),
                    label: label.to_string(),
                    cancel: cancel.clone(),
                    cancel_notify: cancel_notify.clone(),
                    input_tx,
                    resize_tx,
                },
            );
        }

        let app_handle = self.app_handle.lock().clone();
        if let Some(app) = app_handle {
            let chunk_event = format!("log-stream-chunk:{}", stream_id);
            let ended_event = format!("log-stream-ended:{}", stream_id);
            let task_cancel = cancel.clone();
            let task_cancel_notify = cancel_notify.clone();
            let task_stream_id = stream_id.clone();
            let log_streams_arc = self.log_streams.clone();

            // The task owns the channel: ending the task drops the channel, which
            // makes the remote process exit on the server side.
            tauri::async_runtime::spawn(async move {
                let mut channel = channel;
                loop {
                    if task_cancel.load(Ordering::SeqCst) {
                        break;
                    }
                    tokio::select! {
                        _ = task_cancel_notify.notified() => {
                            break;
                        }
                        res = input_rx.recv() => {
                            match res {
                                Some(input) => {
                                    if channel.data(&input[..]).await.is_err() {
                                        break;
                                    }
                                }
                                None => break,
                            }
                        }
                        res = resize_rx.recv() => {
                            match res {
                                Some((cols, rows)) => {
                                    let safe_cols = cols.max(10);
                                    let safe_rows = rows.max(2);
                                    let _ = channel.window_change(safe_cols, safe_rows, 0, 0).await;
                                }
                                None => break,
                            }
                        }
                        msg = channel.wait() => {
                            match msg {
                                Some(ChannelMsg::Data { data }) => {
                                    let chunk = String::from_utf8_lossy(&data).to_string();
                                    if !chunk.is_empty() {
                                        let _ = app.emit(&chunk_event, chunk);
                                    }
                                }
                                Some(ChannelMsg::ExtendedData { data, .. }) => {
                                    let chunk = String::from_utf8_lossy(&data).to_string();
                                    if !chunk.is_empty() {
                                        let _ = app.emit(&chunk_event, chunk);
                                    }
                                }
                                Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => break,
                                Some(_) => continue,
                            }
                        }
                    }
                }
                log_streams_arc.lock().remove(&task_stream_id);
                let _ = app.emit(&ended_event, task_stream_id);
            });
        } else {
            // No app handle yet: nothing will read the channel, so do not leave a
            // remote process running.
            self.log_streams.lock().remove(&stream_id);
            return Err("Streaming log belum siap: app handle belum diinisialisasi".into());
        }

        Ok(stream_id)
    }

    /// Forward interactive user input (e.g. [Y/n] or confirmation) to a running log stream channel
    pub fn write_log_stream(&self, stream_id: &str, data: Vec<u8>) -> Result<(), String> {
        let streams = self.log_streams.lock();
        if let Some(stream) = streams.get(stream_id) {
            stream.input_tx.send(data).map_err(|e| e.to_string())?;
            Ok(())
        } else {
            Err("Log stream not found".into())
        }
    }

    /// Resize terminal window dimensions for a running log stream
    pub fn resize_log_stream(&self, stream_id: &str, cols: u32, rows: u32) -> Result<(), String> {
        let streams = self.log_streams.lock();
        if let Some(stream) = streams.get(stream_id) {
            stream.resize_tx.send((cols, rows)).map_err(|e| e.to_string())?;
            Ok(())
        } else {
            Err("Log stream not found".into())
        }
    }

    /// Signal a live stream to stop. The reader task then drops its channel,
    /// which terminates the remote `tail` process.
    pub async fn stop_log_stream(&self, stream_id: &str) -> Result<(), String> {
        let removed = self.log_streams.lock().remove(stream_id);
        match removed {
            Some(s) => {
                s.cancel.store(true, Ordering::SeqCst);
                s.cancel_notify.notify_waiters();
                Ok(())
            }
            None => Err("Stream tidak ditemukan atau sudah berhenti".into()),
        }
    }

    /// Stream ids still running for a session, so the frontend can resync/recover.
    pub fn list_active_streams(&self, session_id: &str) -> Vec<String> {
        self.log_streams
            .lock()
            .iter()
            .filter(|(_, s)| s.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Drop every stream for a session (called on disconnect/close so remote
    /// `tail` processes are reaped immediately instead of lingering).
    pub async fn cleanup_log_streams(&self, session_id: &str) {
        let mut streams = self.log_streams.lock();
        let ids: Vec<String> = streams
            .iter()
            .filter(|(_, s)| s.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if let Some(s) = streams.remove(&id) {
                s.cancel.store(true, Ordering::SeqCst);
                s.cancel_notify.notify_waiters();
            }
        }
    }

    pub async fn start_tunnel(
        &self,
        session_id: &str,
        tunnel_id: &str,
        name: &str,
        local_host: &str,
        local_port: u16,
        remote_host: &str,
        remote_port: u16,
    ) -> Result<ActiveTunnelInfo, String> {
        {
            let tunnels = self.active_tunnels.lock();
            if tunnels.contains_key(tunnel_id) {
                return Err("Tunnel ini sudah aktif".into());
            }
        }

        let handle_arc = {
            let sessions = self.sessions.lock();
            match sessions.get(session_id) {
                Some(s) => s.session_handle.clone(),
                None => return Err("Sesi SSH tidak ditemukan atau telah terputus".into()),
            }
        };

        let bind_addr = if local_host.contains(':') && !local_host.starts_with('[') {
            format!("[{}]:{}", local_host, local_port)
        } else {
            format!("{}:{}", local_host, local_port)
        };
        let listener = tokio::net::TcpListener::bind(&bind_addr)
            .await
            .map_err(|e| format!("Gagal membuka port lokal {}: {}", bind_addr, e))?;

        let bound_port = listener
            .local_addr()
            .map(|a| a.port())
            .unwrap_or(local_port);

        let info = ActiveTunnelInfo {
            tunnel_id: tunnel_id.to_string(),
            session_id: session_id.to_string(),
            name: name.to_string(),
            local_host: local_host.to_string(),
            local_port: bound_port,
            remote_host: remote_host.to_string(),
            remote_port,
            is_active: true,
        };

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_notify = Arc::new(tokio::sync::Notify::new());
        {
            let mut tunnels = self.active_tunnels.lock();
            if tunnels.contains_key(tunnel_id) {
                drop(listener);
                return Err("Tunnel ini sudah aktif".into());
            }
            tunnels.insert(tunnel_id.to_string(), (info.clone(), cancel.clone(), cancel_notify.clone()));
        }

        let cancel_task = cancel.clone();
        let cancel_notify_task = cancel_notify.clone();
        let session_handle_clone = handle_arc.clone();
        let remote_host_owned = remote_host.to_string();

        tokio::spawn(async move {
            loop {
                if cancel_task.load(Ordering::SeqCst) {
                    break;
                }
                tokio::select! {
                    _ = cancel_notify_task.notified() => {
                        break;
                    }
                    accept_res = listener.accept() => {
                        match accept_res {
                            Ok((mut client_socket, peer_addr)) => {
                                let session_handle = session_handle_clone.clone();
                                let r_host = remote_host_owned.clone();
                                tokio::spawn(async move {
                                    let channel_res = {
                                        let handle = session_handle.lock().await;
                                        handle.channel_open_direct_tcpip(
                                            &r_host,
                                            remote_port as u32,
                                            peer_addr.ip().to_string(),
                                            peer_addr.port() as u32,
                                        ).await
                                    };
                                    match channel_res {
                                        Ok(ch) => {
                                            let mut channel_stream = ch.into_stream();
                                            let _ = tokio::io::copy_bidirectional(&mut client_socket, &mut channel_stream).await;
                                        }
                                        Err(e) => {
                                            crate::commands::log_msg(&format!("Tunnel direct-tcpip channel failed to {}:{}: {}", r_host, remote_port, e));
                                        }
                                    }
                                });
                            }
                            Err(_) => {
                                break;
                            }
                        }
                    }
                }
            }
        });

        Ok(info)
    }

    pub async fn stop_tunnel(&self, tunnel_id: &str) -> Result<(), String> {
        let removed = self.active_tunnels.lock().remove(tunnel_id);
        match removed {
            Some((_, cancel, notify)) => {
                cancel.store(true, Ordering::SeqCst);
                notify.notify_waiters();
                Ok(())
            }
            None => Err("Tunnel tidak ditemukan atau sudah tidak aktif".into()),
        }
    }

    pub fn list_active_tunnels(&self, session_id: Option<&str>) -> Vec<ActiveTunnelInfo> {
        let tunnels = self.active_tunnels.lock();
        tunnels
            .values()
            .filter(|(info, _, _)| match session_id {
                Some(sid) => info.session_id == sid,
                None => true,
            })
            .map(|(info, _, _)| info.clone())
            .collect()
    }

    fn build_sudo_sftp_cmd(pass_opt: Option<&str>, custom_command: Option<&str>) -> String {
        if let Some(c) = custom_command {
            if !c.trim().is_empty() {
                return c.to_string();
            }
        }
        if let Some(pass) = pass_opt {
            let escaped_pass = pass.replace('\'', "'\\''");
            format!(
                "printf '%s\\n' '{}' | sudo -S -p '' sh -c 'for p in /usr/libexec/openssh/sftp-server /usr/lib/openssh/sftp-server /usr/lib/ssh/sftp-server /usr/libexec/sftp-server; do [ -x \"$p\" ] && exec \"$p\"; done; exec sftp-server'",
                escaped_pass
            )
        } else {
            Self::DEFAULT_SUDO_SFTP_CMD.to_string()
        }
    }

    async fn open_sftp_channel_stream(
        handle_arc: &Arc<TokioMutex<client::Handle<ClientHandler>>>,
        is_sudo: bool,
        sudo_cmd: Option<&str>,
        password: Option<&str>,
    ) -> Result<russh::ChannelStream<client::Msg>, String> {
        let handle = handle_arc.lock().await;
        let sftp_channel = handle
            .channel_open_session()
            .await
            .map_err(|e| format!("Failed to open SFTP session channel: {}", e))?;

        if is_sudo {
            let cmd = Self::build_sudo_sftp_cmd(password, sudo_cmd);
            sftp_channel
                .exec(true, cmd)
                .await
                .map_err(|e| format!("Failed to execute sudo SFTP on remote server: {}", e))?;
        } else {
            sftp_channel
                .request_subsystem(true, "sftp")
                .await
                .map_err(|e| format!("Failed to request SFTP subsystem on server: {}", e))?;
        }
        Ok(sftp_channel.into_stream())
    }

    /// Get active browse/metadata SFTP session or lazily initialize one
    async fn get_or_init_sftp(&self, session_id: &str) -> Result<Arc<SftpSession>, String> {
        let (existing_sftp, handle_opt, is_sudo, sudo_cmd, pass_opt) = {
            let sessions = self.sessions.lock();
            match sessions.get(session_id) {
                Some(s) => (
                    s.sftp.clone(),
                    Some(s.session_handle.clone()),
                    s.sftp_sudo,
                    s.sftp_sudo_command.clone(),
                    s.password.clone(),
                ),
                None => (None, None, false, None, None),
            }
        };

        if let Some(sftp) = existing_sftp {
            return Ok(sftp);
        }

        if let Some(handle_arc) = handle_opt {
            let stream = Self::open_sftp_channel_stream(
                &handle_arc,
                is_sudo,
                sudo_cmd.as_deref(),
                pass_opt.as_deref(),
            )
            .await?;

            let sftp = SftpSession::new_with_config(stream, sftp_client_config())
                .await
                .map_err(|e| {
                    if is_sudo {
                        format!("Failed to initialize Sudo SFTP client: {}. Pastikan user server memiliki akses sudo tanpa password (NOPASSWD di /etc/sudoers).", e)
                    } else {
                        format!("Failed to initialize SFTP client: {}", e)
                    }
                })?;

            let arc_sftp = Arc::new(sftp);

            // Save to session
            let mut sessions = self.sessions.lock();
            if let Some(s) = sessions.get_mut(session_id) {
                s.sftp = Some(arc_sftp.clone());
            }

            return Ok(arc_sftp);
        }

        Err("SSH session not found or disconnected".into())
    }

    /// Get a healthy pipelined SFTP transfer client from the session's dedicated transfer pool.
    /// Kept separate from the browse/metadata channel so bulk transfers never block UI listing.
    pub async fn get_transfer_client(&self, session_id: &str) -> Result<Arc<SftpTransferClient>, String> {
        let (fast_pick, init_lock, handle_arc, is_sudo, sudo_cmd, pass_opt, rr_arc) = {
            let mut sessions = self.sessions.lock();
            let s = sessions
                .get_mut(session_id)
                .ok_or_else(|| "SSH session not found or disconnected".to_string())?;
            s.transfer_pool.retain(|c| c.is_alive());
            let pool_len = s.transfer_pool.len();
            let pick = if pool_len >= SFTP_TRANSFER_POOL_SIZE
                || (s.transfer_pool_max_reached && pool_len > 0)
            {
                let idx = s.transfer_rr.fetch_add(1, Ordering::Relaxed) % pool_len;
                Some(s.transfer_pool[idx].clone())
            } else {
                None
            };
            (
                pick,
                s.transfer_pool_init_lock.clone(),
                s.session_handle.clone(),
                s.sftp_sudo,
                s.sftp_sudo_command.clone(),
                s.password.clone(),
                s.transfer_rr.clone(),
            )
        };

        if let Some(client) = fast_pick {
            return Ok(client);
        }

        let _init_guard = init_lock.lock().await;

        // Re-check pool under init lock to avoid channel creation stampede
        let existing_fallback = {
            let mut sessions = self.sessions.lock();
            let s = sessions
                .get_mut(session_id)
                .ok_or_else(|| "SSH session not found or disconnected".to_string())?;
            s.transfer_pool.retain(|c| c.is_alive());
            let pool_len = s.transfer_pool.len();
            if pool_len >= SFTP_TRANSFER_POOL_SIZE
                || (s.transfer_pool_max_reached && pool_len > 0)
            {
                let idx = rr_arc.fetch_add(1, Ordering::Relaxed) % pool_len;
                return Ok(s.transfer_pool[idx].clone());
            }
            s.transfer_pool.first().cloned()
        };

        let open_res = Self::open_sftp_channel_stream(
            &handle_arc,
            is_sudo,
            sudo_cmd.as_deref(),
            pass_opt.as_deref(),
        )
        .await;

        let stream = match open_res {
            Ok(st) => st,
            Err(e) => {
                if let Some(fallback) = existing_fallback {
                    let mut sessions = self.sessions.lock();
                    if let Some(s) = sessions.get_mut(session_id) {
                        s.transfer_pool_max_reached = true;
                    }
                    crate::commands::log_msg(&format!(
                        "Transfer pool capped on existing channels for '{}' ({})",
                        session_id, e
                    ));
                    return Ok(fallback);
                }
                return Err(e);
            }
        };

        match SftpTransferClient::init(stream).await {
            Ok(c) => {
                let arc = Arc::new(c);
                let mut sessions = self.sessions.lock();
                if let Some(s) = sessions.get_mut(session_id) {
                    s.transfer_pool.push(arc.clone());
                }
                Ok(arc)
            }
            Err(e) => {
                if let Some(fallback) = existing_fallback {
                    let mut sessions = self.sessions.lock();
                    if let Some(s) = sessions.get_mut(session_id) {
                        s.transfer_pool_max_reached = true;
                    }
                    return Ok(fallback);
                }
                Err(e)
            }
        }
    }

    pub fn invalidate_transfer_client(&self, session_id: &str, broken: &Arc<SftpTransferClient>) {
        broken.mark_dead();
        let mut sessions = self.sessions.lock();
        if let Some(s) = sessions.get_mut(session_id) {
            s.transfer_pool.retain(|c| c.is_alive());
            s.transfer_pool_max_reached = false;
        }
    }

    /// Pick another alive transfer client without marking `busy` as dead (used when a
    /// healthy channel temporarily hits its `open_handles` limit).
    pub async fn get_alt_transfer_client(
        &self,
        session_id: &str,
        busy: &Arc<SftpTransferClient>,
    ) -> Result<Arc<SftpTransferClient>, String> {
        {
            let mut sessions = self.sessions.lock();
            if let Some(s) = sessions.get_mut(session_id) {
                s.transfer_pool.retain(|c| c.is_alive());
                if let Some(alt) = s.transfer_pool.iter().find(|c| !Arc::ptr_eq(c, busy)) {
                    return Ok(alt.clone());
                }
            }
        }
        self.get_transfer_client(session_id).await
    }

    /// Dynamically elevate or demote an active SFTP session to/from Sudo (Root) mode
    pub async fn sftp_set_sudo(
        &self,
        session_id: &str,
        enable: bool,
        custom_command: Option<String>,
    ) -> Result<bool, String> {
        let (handle_arc, pass_opt) = {
            let sessions = self.sessions.lock();
            let s = sessions
                .get(session_id)
                .ok_or_else(|| "Session not found or disconnected".to_string())?;
            (s.session_handle.clone(), s.password.clone())
        };

        let stream = Self::open_sftp_channel_stream(
            &handle_arc,
            enable,
            custom_command.as_deref(),
            pass_opt.as_deref(),
        )
        .await?;

        let sftp = SftpSession::new_with_config(stream, sftp_client_config())
            .await
            .map_err(|e| {
                if enable {
                    format!("Gagal mengaktifkan Sudo SFTP: {}. Pastikan user server memiliki akses sudo tanpa password (NOPASSWD di /etc/sudoers).", e)
                } else {
                    format!("Gagal menghubungkan SFTP standar: {}", e)
                }
            })?;

        let arc_sftp = Arc::new(sftp);

        {
            let mut sessions = self.sessions.lock();
            if let Some(s) = sessions.get_mut(session_id) {
                s.sftp = Some(arc_sftp);
                s.transfer_pool.clear();
                s.transfer_pool_max_reached = false;
                s.tar_support = None;
                s.sftp_sudo = enable;
                if custom_command.is_some() {
                    s.sftp_sudo_command = custom_command;
                }
            }
        }

        Ok(enable)
    }

    pub fn sftp_get_sudo_status(&self, session_id: &str) -> bool {
        let sessions = self.sessions.lock();
        sessions.get(session_id).map(|s| s.sftp_sudo).unwrap_or(false)
    }

    pub fn write_data(&self, session_id: &str, data: Vec<u8>) -> Result<(), String> {
        let sessions = self.sessions.lock();
        if let Some(session) = sessions.get(session_id) {
            session
                .input_tx
                .send(data)
                .map_err(|e| format!("Failed to send input: {}", e))?;
            return Ok(());
        }
        Err("Session not found".into())
    }

    pub fn resize(&self, session_id: &str, cols: u32, rows: u32) -> Result<(), String> {
        let sessions = self.sessions.lock();
        if let Some(session) = sessions.get(session_id) {
            session
                .resize_tx
                .send((cols, rows))
                .map_err(|e| format!("Failed to send resize: {}", e))?;
            return Ok(());
        }
        Err("Session not found".into())
    }

    pub async fn list_dir(&self, session_id: &str, path: &str) -> Result<Vec<RemoteFileItem>, String> {
        let sftp = self.get_or_init_sftp(session_id).await?;
        let target_path = if path.trim().is_empty() || path == "~" { "." } else { path.trim() };
        
        let dir = sftp.read_dir(target_path).await.map_err(|e| format!("SFTP read dir error ({}): {}", target_path, e))?;
        let mut items = Vec::new();
        for entry in dir {
            let name = entry.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let full_path = if target_path == "/" {
                format!("/{}", name)
            } else if target_path == "." {
                name.clone()
            } else {
                format!("{}/{}", target_path.trim_end_matches('/'), name)
            };

            let mut is_dir = entry.file_type().is_dir();
            if !is_dir && entry.file_type().is_symlink() {
                if let Ok(target_meta) = sftp.metadata(&full_path).await {
                    if target_meta.is_dir() {
                        is_dir = true;
                    }
                }
            }
            let size = entry.metadata().size.unwrap_or(0);
            let mtime = entry.metadata().mtime.unwrap_or(0) as i64;
            let permissions = entry.metadata().permissions.unwrap_or(0);

            items.push(RemoteFileItem {
                name,
                path: full_path,
                is_dir,
                size,
                modified_time: mtime,
                permissions,
            });
        }

        items.sort_by(|a, b| {
            if a.is_dir == b.is_dir {
                a.name.to_lowercase().cmp(&b.name.to_lowercase())
            } else if a.is_dir {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            }
        });

        Ok(items)
    }

    pub async fn read_file(&self, session_id: &str, path: &str) -> Result<String, String> {
        const MAX_EDITOR_BYTES: u64 = 10 * 1024 * 1024;
        let sftp = self.get_or_init_sftp(session_id).await?;
        if let Ok(meta) = sftp.metadata(path).await {
            if let Some(sz) = meta.size {
                if sz > MAX_EDITOR_BYTES {
                    return Err(format!(
                        "File terlalu besar untuk editor teks ({:.1} MB, batas 10 MB). Gunakan Download.",
                        sz as f64 / (1024.0 * 1024.0)
                    ));
                }
            }
        }
        let file = sftp.open(path).await.map_err(|e| format!("Failed to open remote file: {}", e))?;
        let mut content = Vec::new();
        let mut limited = file.take(MAX_EDITOR_BYTES + 1);
        limited.read_to_end(&mut content).await.map_err(|e| format!("Failed to read file: {}", e))?;
        let mut file = limited.into_inner();
        let _ = file.shutdown().await;
        if content.len() as u64 > MAX_EDITOR_BYTES {
            return Err("File terlalu besar untuk editor teks (melebihi 10 MB). Gunakan Download.".into());
        }
        String::from_utf8(content).map_err(|e| format!("File is not valid UTF-8 text: {}", e))
    }

    pub async fn write_file(&self, session_id: &str, path: &str, content: &str) -> Result<(), String> {
        let sftp = self.get_or_init_sftp(session_id).await?;
        let mut file = sftp.create(path).await.map_err(|e| format!("Failed to create remote file: {}", e))?;
        file.write_all(content.as_bytes()).await.map_err(|e| format!("Failed to write file: {}", e))?;
        let _ = file.shutdown().await;

        // Ensure safe web permissions (644) so web server never gets 403 Forbidden
        let _ = sftp.set_metadata(path, russh_sftp::protocol::FileAttributes {
            permissions: Some(0o644),
            ..Default::default()
        }).await;

        Ok(())
    }

    pub async fn download_binary(&self, session_id: &str, path: &str) -> Result<String, String> {
        let sftp = self.get_or_init_sftp(session_id).await?;
        if let Ok(meta) = sftp.metadata(path).await {
            if let Some(sz) = meta.size {
                if sz > SFTP_BINARY_MAX_BYTES {
                    return Err(format!(
                        "File terlalu besar untuk unduhan base64 ({:.1} MB, batas 50 MB). Gunakan streaming download.",
                        sz as f64 / (1024.0 * 1024.0)
                    ));
                }
            }
        }
        let file = sftp.open(path).await.map_err(|e| format!("Failed to open remote file: {}", e))?;
        let mut content = Vec::new();
        let mut limited = file.take(SFTP_BINARY_MAX_BYTES + 1);
        limited.read_to_end(&mut content).await.map_err(|e| format!("Failed to read file: {}", e))?;
        let mut file = limited.into_inner();
        let _ = file.shutdown().await;
        if content.len() as u64 > SFTP_BINARY_MAX_BYTES {
            return Err("File terlalu besar untuk unduhan base64 (melebihi 50 MB). Gunakan streaming download.".into());
        }
        Ok(base64::engine::general_purpose::STANDARD.encode(&content))
    }

    pub async fn upload_binary(&self, session_id: &str, path: &str, base64_data: &str) -> Result<(), String> {
        let max_b64_len = ((SFTP_BINARY_MAX_BYTES as usize) / 3 + 1) * 4;
        if base64_data.len() > max_b64_len {
            return Err("Payload base64 melebihi batas 50 MB. Gunakan streaming upload.".into());
        }
        let sftp = self.get_or_init_sftp(session_id).await?;
        let raw_bytes = base64::engine::general_purpose::STANDARD
            .decode(base64_data)
            .map_err(|e| format!("Invalid base64 payload: {}", e))?;

        // Ensure parent directory exists before creating file
        let parent_str = match path.rfind('/') {
            Some(idx) if idx > 0 => &path[..idx],
            Some(0) => "/",
            _ => "",
        };
        if !parent_str.is_empty() && parent_str != "." && parent_str != "/" {
            let _ = self.ensure_dir_exists(session_id, &sftp, parent_str).await;
        }

        let mut file = sftp.create(path).await.map_err(|e| format!("Failed to create remote file: {}", e))?;
        file.write_all(&raw_bytes).await.map_err(|e| format!("Failed to write binary data: {}", e))?;
        let _ = file.shutdown().await;

        if !is_script_or_exec_name(path) {
            let _ = sftp.set_metadata(path, russh_sftp::protocol::FileAttributes {
                permissions: Some(0o644),
                ..Default::default()
            }).await;
        }

        Ok(())
    }

    pub async fn delete_path(&self, session_id: &str, path: &str, is_dir: bool) -> Result<(), String> {
        let sftp = self.get_or_init_sftp(session_id).await?;
        if is_dir {
            if let Err(e) = sftp.remove_dir(path).await {
                // If directory is not empty or fails via standard SFTP rmdir, fallback to shell rm -rf
                let is_sudo = self.sftp_get_sudo_status(session_id);
                let sudo_pfx = if is_sudo { "sudo " } else { "" };
                let cmd = format!("{}rm -rf {}", sudo_pfx, sh_quote(path));
                let output = self.exec_command(session_id, &cmd).await.map_err(|e2| {
                    format!("Failed to remove directory '{}': {} (fallback shell: {})", path, e, e2)
                })?;
                if output.contains("rm: cannot") || output.contains("rm: failed") {
                    return Err(output);
                }
            }
        } else {
            if let Err(e) = sftp.remove_file(path).await {
                let is_sudo = self.sftp_get_sudo_status(session_id);
                let sudo_pfx = if is_sudo { "sudo " } else { "" };
                let cmd = format!("{}rm -f {}", sudo_pfx, sh_quote(path));
                let output = self.exec_command(session_id, &cmd).await.map_err(|e2| {
                    format!("Failed to remove file '{}': {} (fallback shell: {})", path, e, e2)
                })?;
                if output.contains("rm: cannot") || output.contains("rm: failed") {
                    return Err(output);
                }
            }
        }
        Ok(())
    }

    pub async fn create_directory(&self, session_id: &str, path: &str) -> Result<(), String> {
        let sftp = self.get_or_init_sftp(session_id).await?;
        self.ensure_dir_exists(session_id, &sftp, path).await
    }

    /// Recursively create directories on remote server (like mkdir -p)
    pub async fn mkdir_p_recursive(sftp: &SftpSession, path: &str) -> Result<(), String> {
        let clean = path.replace('\\', "/");
        let parts: Vec<&str> = clean.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
        let is_absolute = clean.starts_with('/');

        // Walk back from the leaf to find missing segments instead of stat-ing from root every time.
        let mut prefixes = Vec::with_capacity(parts.len());
        let mut current = if is_absolute { String::from("/") } else { String::new() };
        for part in parts {
            if is_absolute && current == "/" {
                current.push_str(part);
            } else if current.is_empty() {
                current.push_str(part);
            } else {
                current.push('/');
                current.push_str(part);
            }
            if matches!(current.as_str(), "/home" | "/var" | "/usr" | "/etc" | "/root" | "/opt" | "/srv") {
                continue;
            }
            prefixes.push(current.clone());
        }

        let mut to_create = Vec::new();
        for p in prefixes.iter().rev() {
            if sftp.metadata(p).await.is_ok() {
                break;
            }
            to_create.push(p);
        }
        for p in to_create.into_iter().rev() {
            let _ = sftp.create_dir(p).await;
        }

        Ok(())
    }

    /// Robustly ensure a remote directory exists, using SFTP create_dir with fallback to SSH mkdir -p (or sudo mkdir -p + chown)
    pub async fn ensure_dir_exists(&self, session_id: &str, sftp: &SftpSession, path: &str) -> Result<(), String> {
        let clean_raw = path.replace('\\', "/");
        let clean = clean_raw.trim_end_matches('/');
        if clean.is_empty() || clean == "." || clean == "/" {
            return Ok(());
        }
        let q_clean = sh_quote(clean);

        // 1. Fast check if already exists
        if tokio::time::timeout(std::time::Duration::from_secs(5), sftp.metadata(clean))
            .await
            .map_or(false, |r| r.is_ok())
        {
            return Ok(());
        }

        // 2. Standard SFTP mkdir_p (only creates missing tail segments)
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), Self::mkdir_p_recursive(sftp, clean)).await;

        if tokio::time::timeout(std::time::Duration::from_secs(5), sftp.metadata(clean))
            .await
            .map_or(false, |r| r.is_ok())
        {
            return Ok(());
        }

        // 3. Fallback SSH shell commands (escaped, no world-writable chmod 777)
        let password_opt = {
            let sessions = self.sessions.lock();
            sessions.get(session_id).and_then(|s| s.password.clone())
        };

        // A. Standard mkdir -p
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.exec_command(session_id, &format!("mkdir -p {}", q_clean)),
        )
        .await;
        if tokio::time::timeout(std::time::Duration::from_secs(3), sftp.metadata(clean))
            .await
            .map_or(false, |r| r.is_ok())
        {
            return Ok(());
        }

        // B. NOPASSWD sudo mkdir -p + chown to current SSH user (keeps safe permissions instead of 777)
        let sudo_cmd = format!(
            "u=$(id -u); g=$(id -g); sudo -n mkdir -p {p} && sudo -n chown \"$u:$g\" {p}",
            p = q_clean
        );
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.exec_command(session_id, &sudo_cmd),
        )
        .await;
        if tokio::time::timeout(std::time::Duration::from_secs(3), sftp.metadata(clean))
            .await
            .map_or(false, |r| r.is_ok())
        {
            return Ok(());
        }

        // C. Password sudo fallback if session password is available
        if let Some(pass) = password_opt {
            let q_pass = sh_quote(&pass);
            let pass_cmd = format!(
                "u=$(id -u); g=$(id -g); printf '%s\\n' {pw} | sudo -S -p '' mkdir -p {p} && printf '%s\\n' {pw} | sudo -S -p '' chown \"$u:$g\" {p}",
                pw = q_pass, p = q_clean
            );
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                self.exec_command(session_id, &pass_cmd),
            )
            .await;
            if tokio::time::timeout(std::time::Duration::from_secs(3), sftp.metadata(clean))
                .await
                .map_or(false, |r| r.is_ok())
            {
                return Ok(());
            }
        }

        let err_msg = format!(
            "Gagal membuat direktori '{}' di server tujuan (Permission denied). Aktifkan '🛡️ Sudo SFTP' di toolbar atas atau ubah izin folder di server.",
            clean
        );
        crate::commands::log_msg(&err_msg);
        Err(err_msg)
    }

    pub async fn rename_path(&self, session_id: &str, old_path: &str, new_path: &str) -> Result<(), String> {
        let sftp = self.get_or_init_sftp(session_id).await?;
        if let Err(e) = sftp.rename(old_path, new_path).await {
            // Fallback: Use shell mv for cross-device links or if sudo permissions are active
            let is_sudo = self.sftp_get_sudo_status(session_id);
            let sudo_pfx = if is_sudo { "sudo " } else { "" };
            let cmd = format!("{}mv {} {}", sudo_pfx, sh_quote(old_path), sh_quote(new_path));
            let output = self.exec_command(session_id, &cmd).await.map_err(|e2| {
                format!("Gagal memindahkan '{}' ke '{}': {} (fallback shell: {})", old_path, new_path, e, e2)
            })?;
            if output.contains("mv: cannot") || output.contains("mv: failed") {
                return Err(output);
            }
        }
        Ok(())
    }

    /// Duplicate remote file or folder directly on server via cp -a
    pub async fn duplicate_path(&self, session_id: &str, path: &str, new_path: &str) -> Result<(), String> {
        let is_sudo = self.sftp_get_sudo_status(session_id);
        let sudo_pfx = if is_sudo { "sudo " } else { "" };
        let cmd = format!("{}cp -a {} {}", sudo_pfx, sh_quote(path), sh_quote(new_path));
        let output = self.exec_command(session_id, &cmd).await?;
        if output.contains("cp: cannot") || output.contains("cp: failed") {
            return Err(output);
        }
        Ok(())
    }

    /// Cancel an in-progress transfer by transfer_id
    pub fn cancel_transfer(&self, transfer_id: &str) {
        let mut map = self.active_transfers.lock();
        if let Some(flag) = map.remove(transfer_id) {
            flag.store(true, Ordering::SeqCst);
        }
        let mut notifiers = self.folder_notifiers.lock();
        if let Some(notify) = notifiers.remove(transfer_id) {
            notify.notify_waiters();
        }
        if let Some(stream) = self.active_upload_streams.lock().get(transfer_id) {
            stream.cancel_flag.store(true, Ordering::SeqCst);
        }
    }

    /// Cancel all in-progress transfers across all sessions immediately
    pub fn cancel_all_transfers(&self) {
        self.cancel_epoch.fetch_add(1, Ordering::SeqCst);
        self.cancel_notify.notify_waiters();
        let mut notifiers = self.folder_notifiers.lock();
        for (_, notify) in notifiers.drain() {
            notify.notify_waiters();
        }
        let mut map = self.active_transfers.lock();
        for (_, flag) in map.drain() {
            flag.store(true, Ordering::SeqCst);
        }
        for stream in self.active_upload_streams.lock().values() {
            stream.cancel_flag.store(true, Ordering::SeqCst);
        }
        crate::commands::log_msg("All active SFTP transfers have been cancelled.");
    }

    /// Emit a single SFTP progress event helper.
    #[allow(clippy::too_many_arguments)]
    fn emit_progress(
        app: &AppHandle,
        transfer_id: &str,
        session_id: &str,
        file_name: &str,
        remote_path: &str,
        local_path: Option<String>,
        direction: &str,
        bytes_transferred: u64,
        total_bytes: u64,
        speed_bps: f64,
        status: &str,
        error_message: Option<String>,
    ) {
        let percentage = if status == "completed" {
            100.0
        } else if total_bytes > 0 {
            ((bytes_transferred as f64 / total_bytes as f64) * 100.0).min(99.9) as f32
        } else {
            0.0
        };
        let _ = app.emit(
            "sftp-progress",
            TransferProgress {
                transfer_id: transfer_id.to_string(),
                session_id: session_id.to_string(),
                file_name: file_name.to_string(),
                remote_path: remote_path.to_string(),
                local_path,
                direction: direction.to_string(),
                bytes_transferred,
                total_bytes,
                percentage,
                speed_bps,
                status: status.to_string(),
                error_message,
            },
        );
    }

    /// Stream download remote file directly to local file using pipelined SFTP READs,
    /// buffered local writes, EMA speed tracking, and verified resume support.
    pub async fn download_file_stream(
        &self,
        app: AppHandle,
        session_id: String,
        transfer_id: String,
        remote_path: String,
        local_path: String,
        resume_from: Option<u64>,
        parent_cancel: Option<Arc<AtomicBool>>,
        folder_transferred_bytes: Option<Arc<AtomicU64>>,
        is_child_of_folder: bool,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_transfers
            .lock()
            .insert(transfer_id.clone(), cancel_flag.clone());
        let _guard = TransferGuard::new(
            self.active_transfers.clone(),
            None,
            transfer_id.clone(),
        );

        let is_cancelled = || {
            cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
                || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst))
        };

        if is_cancelled() {
            return Err("Transfer cancelled by user".into());
        }

        let file_name = std::path::Path::new(&remote_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| remote_path.clone());

        let mut client = match self.get_transfer_client(&session_id).await {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("Failed to initialize SFTP: {}", e);
                crate::commands::log_msg(&err_msg);
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", 0, 0, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        let file_stat = match client.stat(&remote_path).await {
            Ok(st) => st,
            Err(e) => {
                let err_str = e.to_string();
                if is_channel_broken_error(&err_str) || is_handle_limit_error(&err_str) {
                    let retry_client = if is_handle_limit_error(&err_str) {
                        self.get_alt_transfer_client(&session_id, &client).await
                    } else {
                        self.invalidate_transfer_client(&session_id, &client);
                        self.get_transfer_client(&session_id).await
                    };
                    match retry_client {
                        Ok(new_c) => {
                            client = new_c;
                            match client.stat(&remote_path).await {
                                Ok(st) => st,
                                Err(e2) => {
                                    let err_msg = format!("Failed to stat remote file '{}': {}", remote_path, e2);
                                    crate::commands::log_msg(&err_msg);
                                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", 0, 0, 0.0, "error", Some(err_msg.clone()));
                                    return Err(err_msg);
                                }
                            }
                        }
                        Err(e2) => {
                            let err_msg = format!("Failed to reconnect SFTP: {}", e2);
                            crate::commands::log_msg(&err_msg);
                            Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", 0, 0, 0.0, "error", Some(err_msg.clone()));
                            return Err(err_msg);
                        }
                    }
                } else {
                    let err_msg = format!("Failed to stat remote file '{}': {}", remote_path, e);
                    crate::commands::log_msg(&err_msg);
                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", 0, 0, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                }
            }
        };
        let total_bytes = file_stat.size.unwrap_or(0);

        // Verify actual local partial file size before resuming so we never skip bytes or leave holes.
        let requested_offset = resume_from.unwrap_or(0);
        let initial_offset = if requested_offset > 0 {
            let actual_local = tokio::fs::metadata(&local_path)
                .await
                .map(|m| m.len())
                .unwrap_or(0);
            let verified = requested_offset.min(actual_local);
            if total_bytes > 0 {
                verified.min(total_bytes)
            } else {
                verified
            }
        } else {
            0
        };

        if !is_child_of_folder {
            Self::emit_progress(
                &app, &transfer_id, &session_id, &file_name, &remote_path,
                Some(local_path.clone()), "download", initial_offset, total_bytes, 0.0,
                "transferring", None,
            );
        }

        let remote_handle = match client.open_read(&remote_path).await {
            Ok(h) => h,
            Err(e) => {
                let err_str = e.to_string();
                if is_channel_broken_error(&err_str) || is_handle_limit_error(&err_str) {
                    crate::commands::log_msg(&format!("Transient SFTP error in download ({}). Retrying transfer channel for '{}'...", err_str, session_id));
                    let retry_client = if is_handle_limit_error(&err_str) {
                        self.get_alt_transfer_client(&session_id, &client).await
                    } else {
                        self.invalidate_transfer_client(&session_id, &client);
                        self.get_transfer_client(&session_id).await
                    };
                    match retry_client {
                        Ok(new_c) => {
                            client = new_c;
                            match client.open_read(&remote_path).await {
                                Ok(h) => h,
                                Err(e2) => {
                                    let err_msg = format!("Failed to open remote file '{}': {}", remote_path, e2);
                                    crate::commands::log_msg(&err_msg);
                                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", initial_offset, total_bytes, 0.0, "error", Some(err_msg.clone()));
                                    return Err(err_msg);
                                }
                            }
                        }
                        Err(e2) => {
                            let err_msg = format!("Failed to reconnect SFTP after transient error: {}", e2);
                            crate::commands::log_msg(&err_msg);
                            Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", initial_offset, total_bytes, 0.0, "error", Some(err_msg.clone()));
                            return Err(err_msg);
                        }
                    }
                } else {
                    let err_msg = format!("Failed to open remote file '{}': {}", remote_path, e);
                    crate::commands::log_msg(&err_msg);
                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", initial_offset, total_bytes, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                }
            }
        };

        if let Some(parent) = std::path::Path::new(&local_path).parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }

        let local_file = if initial_offset > 0 {
            let mut f = tokio::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .open(&local_path)
                .await
                .map_err(|e| {
                    let msg = format!("Failed to open local destination file for resume: {}", e);
                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path.clone()), "download", initial_offset, total_bytes, 0.0, "error", Some(msg.clone()));
                    msg
                })?;
            if let Err(e) = f.seek(std::io::SeekFrom::Start(initial_offset)).await {
                client.close_handle(remote_handle).await;
                let msg = format!("Failed to seek local file: {}", e);
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", initial_offset, total_bytes, 0.0, "error", Some(msg.clone()));
                return Err(msg);
            }
            f
        } else {
            match tokio::fs::File::create(&local_path).await {
                Ok(f) => f,
                Err(e) => {
                    client.close_handle(remote_handle).await;
                    let msg = format!("Failed to create local destination file: {}", e);
                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", initial_offset, total_bytes, 0.0, "error", Some(msg.clone()));
                    return Err(msg);
                }
            }
        };

        let mut writer = BufWriter::with_capacity(LOCAL_IO_BUF_CAPACITY, local_file);
        let mut transferred: u64 = initial_offset;
        let mut speed_meter = SpeedMeter::new(initial_offset);
        let mut last_emit = Instant::now();
        let mut chunk_len = client.effective_read_len();
        let mut depth = pipeline_depth_for_chunk(is_child_of_folder, self.get_concurrency(), chunk_len);
        let mut probed_read_len = client.has_server_read_len();

        if total_bytes == 0 {
            // Sequential probe for zero/unknown-size files (e.g. empty or virtual /proc files)
            let mut offset = 0u64;
            loop {
                if is_cancelled() {
                    let _ = writer.flush().await;
                    drop(writer);
                    client.close_handle(remote_handle).await;
                    if !is_child_of_folder {
                        Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "cancelled", Some("Transfer cancelled by user".into()));
                    }
                    return Err("Transfer cancelled by user".into());
                }
                match client.raw.read(&remote_handle, offset, chunk_len as u32).await {
                    Ok(data) if data.data.is_empty() => break,
                    Ok(data) => {
                        if let Err(e) = writer.write_all(&data.data).await {
                            client.close_handle(remote_handle).await;
                            let err_msg = format!("Error writing to local file: {}", e);
                            Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                            return Err(err_msg);
                        }
                        let n = data.data.len() as u64;
                        offset += n;
                        transferred += n;
                        if let Some(ref fx) = folder_transferred_bytes {
                            fx.fetch_add(n, Ordering::Relaxed);
                        }
                    }
                    Err(russh_sftp::client::error::Error::Status(s))
                        if s.status_code == russh_sftp::protocol::StatusCode::Eof =>
                    {
                        break;
                    }
                    Err(e) => {
                        if is_channel_broken_error(&e.to_string()) {
                            self.invalidate_transfer_client(&session_id, &client);
                        }
                        client.close_handle(remote_handle).await;
                        let err_msg = format!("Error reading remote stream: {}", e);
                        Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                        return Err(err_msg);
                    }
                }
            }
        } else {
            // Pipelined sliding-window SFTP READ loop (keeps `depth` reads in flight concurrently).
            // When `limits@openssh.com` is absent, issue 1 probe read first to detect the server's
            // real read cap and avoid a burst of serial `read_exact_tail` round-trips at startup.
            let mut next_offset = initial_offset;
            let mut in_flight = FuturesOrdered::new();

            loop {
                if is_cancelled() {
                    drop(in_flight);
                    let _ = writer.flush().await;
                    drop(writer);
                    client.close_handle(remote_handle).await;
                    if !is_child_of_folder {
                        Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "cancelled", Some("Transfer cancelled by user".into()));
                    }
                    return Err("Transfer cancelled by user".into());
                }

                let target_in_flight = if probed_read_len { depth } else { 1 };
                while next_offset < total_bytes && in_flight.len() < target_in_flight {
                    let req_len = (total_bytes - next_offset).min(chunk_len as u64) as u32;
                    let off = next_offset;
                    next_offset += req_len as u64;
                    let raw = client.raw.clone();
                    let h = remote_handle.clone();
                    in_flight.push_back(async move {
                        let res = raw.read(h, off, req_len).await;
                        (off, req_len, res)
                    });
                }

                let Some((off, req_len, res)) = in_flight.next().await else {
                    break;
                };

                match res {
                    Ok(data) => {
                        if data.data.is_empty() {
                            break;
                        }
                        if let Err(e) = writer.write_all(&data.data).await {
                            drop(in_flight);
                            client.close_handle(remote_handle).await;
                            let err_msg = format!("Error writing to local file: {}", e);
                            Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                            return Err(err_msg);
                        }
                        let mut got = data.data.len();
                        transferred += got as u64;
                        if let Some(ref fx) = folder_transferred_bytes {
                            fx.fetch_add(got as u64, Ordering::Relaxed);
                        }

                        // Handle short read from older/non-limits SFTP servers while keeping strict offset order
                        if got < req_len as usize {
                            chunk_len = chunk_len.min(got.max(1024));
                            depth = pipeline_depth_for_chunk(is_child_of_folder, self.get_concurrency(), chunk_len);
                            probed_read_len = true;
                            match client
                                .read_exact_tail(&remote_handle, off + got as u64, req_len as usize - got, chunk_len)
                                .await
                            {
                                Ok((tail, hit_eof)) => {
                                    if !tail.is_empty() {
                                        if let Err(e) = writer.write_all(&tail).await {
                                            drop(in_flight);
                                            client.close_handle(remote_handle).await;
                                            let err_msg = format!("Error writing to local file: {}", e);
                                            Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                                            return Err(err_msg);
                                        }
                                        let tail_len = tail.len() as u64;
                                        got += tail.len();
                                        transferred += tail_len;
                                        if let Some(ref fx) = folder_transferred_bytes {
                                            fx.fetch_add(tail_len, Ordering::Relaxed);
                                        }
                                    }
                                    if hit_eof && got < req_len as usize {
                                        break;
                                    }
                                }
                                Err(e) => {
                                    drop(in_flight);
                                    if is_channel_broken_error(&e.to_string()) {
                                        self.invalidate_transfer_client(&session_id, &client);
                                    }
                                    client.close_handle(remote_handle).await;
                                    let err_msg = format!("Error reading remote stream: {}", e);
                                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                                    return Err(err_msg);
                                }
                            }
                        } else if !probed_read_len {
                            probed_read_len = true;
                        }

                        if !is_child_of_folder && last_emit.elapsed().as_millis() >= 200 {
                            let speed_bps = speed_meter.sample(transferred);
                            Self::emit_progress(
                                &app, &transfer_id, &session_id, &file_name, &remote_path,
                                Some(local_path.clone()), "download", transferred, total_bytes,
                                speed_bps, "transferring", None,
                            );
                            last_emit = Instant::now();
                        }
                    }
                    Err(russh_sftp::client::error::Error::Status(s))
                        if s.status_code == russh_sftp::protocol::StatusCode::Eof =>
                    {
                        break;
                    }
                    Err(e) => {
                        drop(in_flight);
                        if is_channel_broken_error(&e.to_string()) {
                            self.invalidate_transfer_client(&session_id, &client);
                        }
                        client.close_handle(remote_handle).await;
                        let err_msg = format!("Error reading remote stream: {}", e);
                        Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                        return Err(err_msg);
                    }
                }
            }
        }

        if let Err(e) = writer.flush().await {
            client.close_handle(remote_handle).await;
            let err_msg = format!("Error flushing local file: {}", e);
            Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "download", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
            return Err(err_msg);
        }
        client.close_handle(remote_handle).await;

        if !is_child_of_folder {
            Self::emit_progress(
                &app, &transfer_id, &session_id, &file_name, &remote_path,
                Some(local_path), "download", transferred, total_bytes.max(transferred),
                0.0, "completed", None,
            );
        }

        Ok(())
    }

    /// Stream upload local file directly to remote file with real-time progress events and resume support
    pub async fn upload_file_stream(
        &self,
        app: AppHandle,
        session_id: String,
        transfer_id: String,
        local_path: String,
        remote_path: String,
        resume_from: Option<u64>,
    ) -> Result<(), String> {
        self.upload_file_stream_fast(
            app,
            session_id,
            None,
            transfer_id,
            local_path,
            remote_path,
            resume_from,
            None,
            true,
            None,
            None,
            false,
        )
        .await
    }

    /// Pipelined SFTP upload using `RawSftpSession` write sliding window, buffered local reads,
    /// verified resume offset, race-free `DirEnsureCache`, EMA speed, and single completion emit.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_file_stream_fast(
        &self,
        app: AppHandle,
        session_id: String,
        _sftp_opt: Option<Arc<SftpSession>>,
        transfer_id: String,
        local_path: String,
        remote_path: String,
        resume_from: Option<u64>,
        dir_cache: Option<Arc<DirEnsureCache>>,
        set_web_permissions: bool,
        parent_cancel: Option<Arc<AtomicBool>>,
        folder_transferred_bytes: Option<Arc<AtomicU64>>,
        is_child_of_folder: bool,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_transfers
            .lock()
            .insert(transfer_id.clone(), cancel_flag.clone());
        let _guard = TransferGuard::new(
            self.active_transfers.clone(),
            None,
            transfer_id.clone(),
        );

        let is_cancelled = || {
            cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
                || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst))
        };

        if is_cancelled() {
            return Err("Transfer cancelled by user".into());
        }

        let file_name = std::path::Path::new(&local_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| local_path.clone());

        let mut local_file = match tokio::fs::File::open(&local_path).await {
            Ok(f) => f,
            Err(e) => {
                let err_msg = format!("Failed to open local file '{}': {}", local_path, e);
                crate::commands::log_msg(&err_msg);
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", 0, 0, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        let meta = match local_file.metadata().await {
            Ok(m) => m,
            Err(e) => {
                let err_msg = format!("Failed to read local file metadata: {}", e);
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", 0, 0, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };
        let total_bytes = meta.len();

        #[cfg(unix)]
        let local_unix_mode = {
            use std::os::unix::fs::PermissionsExt;
            Some(meta.permissions().mode() & 0o777)
        };
        #[cfg(not(unix))]
        let local_unix_mode: Option<u32> = None;

        let mut client = match self.get_transfer_client(&session_id).await {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("Failed to initialize SFTP: {}", e);
                crate::commands::log_msg(&err_msg);
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        let parent_str = match remote_path.rfind('/') {
            Some(idx) if idx > 0 => remote_path[..idx].to_string(),
            Some(0) => "/".to_string(),
            _ => String::new(),
        };
        if !parent_str.is_empty() && parent_str != "." && parent_str != "/" {
            let need_ensure = dir_cache
                .as_ref()
                .map_or(true, |dc| !dc.is_done(&parent_str));
            if need_ensure {
                let sftp_browse = self.get_or_init_sftp(&session_id).await;
                if let Ok(sftp_b) = sftp_browse {
                    if let Some(ref dc) = dir_cache {
                        let _ = dc
                            .ensure_once(&parent_str, || {
                                self.ensure_dir_exists(&session_id, &sftp_b, &parent_str)
                            })
                            .await;
                    } else {
                        let _ = self.ensure_dir_exists(&session_id, &sftp_b, &parent_str).await;
                    }
                }
            }
        }

        // Verify actual remote file size when resuming so we never corrupt or leave sparse holes.
        let requested_offset = resume_from.unwrap_or(0);
        let existing_remote_meta = if requested_offset > 0 || set_web_permissions {
            client.stat(&remote_path).await.ok()
        } else {
            None
        };
        let existed_before = existing_remote_meta.is_some();
        let initial_offset = if requested_offset > 0 {
            let actual_remote = existing_remote_meta
                .as_ref()
                .and_then(|m| m.size)
                .unwrap_or(0);
            requested_offset.min(actual_remote).min(total_bytes)
        } else {
            0
        };

        if !is_child_of_folder {
            Self::emit_progress(
                &app, &transfer_id, &session_id, &file_name, &remote_path,
                Some(local_path.clone()), "upload", initial_offset, total_bytes, 0.0,
                "transferring", None,
            );
        }

        if initial_offset > 0 {
            if let Err(e) = local_file.seek(std::io::SeekFrom::Start(initial_offset)).await {
                let err_msg = format!("Failed to seek local file: {}", e);
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", initial_offset, total_bytes, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        }

        let open_res = if initial_offset > 0 {
            client.open_write_resume(&remote_path).await
        } else {
            client.open_write_create(&remote_path).await
        };

        let remote_handle = match open_res {
            Ok(h) => h,
            Err(e) => {
                let err_str = e.to_string();
                if is_channel_broken_error(&err_str) || is_handle_limit_error(&err_str) {
                    crate::commands::log_msg(&format!("Transient SFTP error on upload ({}). Retrying transfer channel for '{}'...", err_str, session_id));
                    let retry_client = if is_handle_limit_error(&err_str) {
                        self.get_alt_transfer_client(&session_id, &client).await
                    } else {
                        self.invalidate_transfer_client(&session_id, &client);
                        self.get_transfer_client(&session_id).await
                    };
                    match retry_client {
                        Ok(new_c) => {
                            client = new_c;
                            let retry = if initial_offset > 0 {
                                client.open_write_resume(&remote_path).await
                            } else {
                                client.open_write_create(&remote_path).await
                            };
                            match retry {
                                Ok(h) => h,
                                Err(e2) => {
                                    let err_msg = format!("Failed to open remote file '{}' after retry: {}", remote_path, e2);
                                    crate::commands::log_msg(&err_msg);
                                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", initial_offset, total_bytes, 0.0, "error", Some(err_msg.clone()));
                                    return Err(err_msg);
                                }
                            }
                        }
                        Err(e2) => {
                            let err_msg = format!("Failed to reinit SFTP: {}", e2);
                            crate::commands::log_msg(&err_msg);
                            Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", initial_offset, total_bytes, 0.0, "error", Some(err_msg.clone()));
                            return Err(err_msg);
                        }
                    }
                } else {
                    let err_msg = format!("Failed to create destination remote file '{}': {}", remote_path, e);
                    crate::commands::log_msg(&err_msg);
                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", initial_offset, total_bytes, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                }
            }
        };

        let mut reader = BufReader::with_capacity(LOCAL_IO_BUF_CAPACITY, local_file);
        let write_len = client.effective_write_len(remote_handle.len());
        let depth = pipeline_depth_for_chunk(is_child_of_folder, self.get_concurrency(), write_len);
        let mut write_offset = initial_offset;
        let mut transferred = initial_offset;
        let mut speed_meter = SpeedMeter::new(initial_offset);
        let mut last_emit = Instant::now();
        let mut in_flight = FuturesOrdered::new();

        let mut cancelled_mid = false;
        loop {
            if is_cancelled() {
                cancelled_mid = true;
                break;
            }

            let chunk = match read_chunk_fill(&mut reader, write_len).await {
                Ok(c) => c,
                Err(e) => {
                    drop(in_flight);
                    client.close_handle(remote_handle).await;
                    let err_msg = format!("Error reading local stream: {}", e);
                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                }
            };

            if chunk.is_empty() {
                break;
            }

            let chunk_size = chunk.len();
            let off = write_offset;
            write_offset += chunk_size as u64;
            let raw = client.raw.clone();
            let h = remote_handle.clone();
            in_flight.push_back(async move {
                let res = raw.write(h, off, chunk).await;
                (chunk_size as u64, res)
            });

            while in_flight.len() >= depth {
                if is_cancelled() {
                    cancelled_mid = true;
                    break;
                }
                if let Some((acked, res)) = in_flight.next().await {
                    if let Err(e) = res {
                        drop(in_flight);
                        if is_channel_broken_error(&e.to_string()) {
                            self.invalidate_transfer_client(&session_id, &client);
                        }
                        client.close_handle(remote_handle).await;
                        let err_msg = format!("Error writing to remote file: {}", e);
                        Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                        return Err(err_msg);
                    }
                    transferred += acked;
                    if let Some(ref fx) = folder_transferred_bytes {
                        fx.fetch_add(acked, Ordering::Relaxed);
                    }
                    if !is_child_of_folder && last_emit.elapsed().as_millis() >= 200 {
                        let speed_bps = speed_meter.sample(transferred);
                        Self::emit_progress(
                            &app, &transfer_id, &session_id, &file_name, &remote_path,
                            Some(local_path.clone()), "upload", transferred, total_bytes,
                            speed_bps, "transferring", None,
                        );
                        last_emit = Instant::now();
                    }
                }
            }
            if cancelled_mid {
                break;
            }
        }

        if cancelled_mid {
            drop(in_flight);
            client.close_handle(remote_handle).await;
            // Preserve partial remote file so cancelled uploads can be resumed and existing files are never wiped.
            if !is_child_of_folder {
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", transferred, total_bytes, 0.0, "cancelled", Some("Transfer cancelled by user".into()));
            }
            return Err("Transfer cancelled by user".into());
        }

        while let Some((acked, res)) = in_flight.next().await {
            if is_cancelled() {
                drop(in_flight);
                client.close_handle(remote_handle).await;
                if !is_child_of_folder {
                    Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", transferred, total_bytes, 0.0, "cancelled", Some("Transfer cancelled by user".into()));
                }
                return Err("Transfer cancelled by user".into());
            }
            if let Err(e) = res {
                drop(in_flight);
                if is_channel_broken_error(&e.to_string()) {
                    self.invalidate_transfer_client(&session_id, &client);
                }
                client.close_handle(remote_handle).await;
                let err_msg = format!("Error writing to remote file: {}", e);
                Self::emit_progress(&app, &transfer_id, &session_id, &file_name, &remote_path, Some(local_path), "upload", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
            transferred += acked;
            if let Some(ref fx) = folder_transferred_bytes {
                fx.fetch_add(acked, Ordering::Relaxed);
            }
            if !is_child_of_folder && last_emit.elapsed().as_millis() >= 200 {
                let speed_bps = speed_meter.sample(transferred);
                Self::emit_progress(
                    &app, &transfer_id, &session_id, &file_name, &remote_path,
                    Some(local_path.clone()), "upload", transferred, total_bytes,
                    speed_bps, "transferring", None,
                );
                last_emit = Instant::now();
            }
        }

        client.close_handle(remote_handle).await;

        // Preserve existing remote permissions and never strip executable bits from scripts/binaries.
        if set_web_permissions {
            let target_mode = if let Some(m) = local_unix_mode {
                Some(m)
            } else if !existed_before && !is_script_or_exec_name(&remote_path) {
                Some(0o644)
            } else {
                None
            };
            if let Some(mode) = target_mode {
                let _ = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    client.raw.setstat(
                        &remote_path,
                        russh_sftp::protocol::FileAttributes {
                            permissions: Some(mode),
                            ..Default::default()
                        },
                    ),
                )
                .await;
            }
        }

        if !is_child_of_folder {
            Self::emit_progress(
                &app, &transfer_id, &session_id, &file_name, &remote_path,
                Some(local_path), "upload", transferred, total_bytes.max(transferred),
                0.0, "completed", None,
            );
        }

        Ok(())
    }

    /// Open a chunked raw-binary upload stream (used by `SftpDrawer.vue` drag-drop without OS paths).
    pub async fn upload_stream_open(
        &self,
        app: AppHandle,
        session_id: String,
        transfer_id: String,
        remote_path: String,
        total_bytes: u64,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let file_name = remote_path
            .rsplit('/')
            .next()
            .unwrap_or(&remote_path)
            .to_string();

        let client = self.get_transfer_client(&session_id).await?;
        let parent_str = match remote_path.rfind('/') {
            Some(idx) if idx > 0 => remote_path[..idx].to_string(),
            Some(0) => "/".to_string(),
            _ => String::new(),
        };
        if !parent_str.is_empty() && parent_str != "." && parent_str != "/" {
            if let Ok(sftp_b) = self.get_or_init_sftp(&session_id).await {
                let _ = self.ensure_dir_exists(&session_id, &sftp_b, &parent_str).await;
            }
        }

        let handle = client
            .open_write_create(&remote_path)
            .await
            .map_err(|e| format!("Failed to create remote file '{}': {}", remote_path, e))?;

        let cancel_flag = Arc::new(AtomicBool::new(false));
        let stream = Arc::new(ActiveUploadStream {
            transfer_id: transfer_id.clone(),
            session_id: session_id.clone(),
            file_name: file_name.clone(),
            remote_path: remote_path.clone(),
            client,
            handle,
            total_bytes,
            bytes_written: AtomicU64::new(0),
            cancel_flag: cancel_flag.clone(),
            write_lock: TokioMutex::new(SpeedMeter::new(0)),
            start_epoch,
            last_emit_ms: AtomicU64::new(0),
            created_at: Instant::now(),
        });

        self.active_transfers
            .lock()
            .insert(transfer_id.clone(), cancel_flag);
        self.active_upload_streams
            .lock()
            .insert(transfer_id.clone(), stream);

        Self::emit_progress(
            &app, &transfer_id, &session_id, &file_name, &remote_path,
            None, "upload", 0, total_bytes, 0.0, "transferring", None,
        );
        Ok(())
    }

    /// Write a raw binary chunk into an open chunked upload stream (no base64 overhead).
    pub async fn upload_stream_chunk(
        &self,
        app: AppHandle,
        transfer_id: String,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<u64, String> {
        let stream = self
            .active_upload_streams
            .lock()
            .get(&transfer_id)
            .cloned()
            .ok_or_else(|| "Upload stream tidak ditemukan atau sudah ditutup.".to_string())?;

        if stream.cancel_flag.load(Ordering::SeqCst)
            || self.cancel_epoch.load(Ordering::SeqCst) != stream.start_epoch
        {
            self.upload_stream_abort(&transfer_id).await;
            return Err("Transfer cancelled by user".into());
        }

        let mut meter = stream.write_lock.lock().await;
        let max_w = stream.client.effective_write_len(stream.handle.len());
        let mut in_flight = FuturesOrdered::new();
        let depth = pipeline_depth_for_chunk(false, self.get_concurrency(), max_w).max(SFTP_WRITE_PIPELINE_DEPTH);

        if data.len() <= max_w {
            let len = data.len() as u64;
            if len > 0 {
                let raw = stream.client.raw.clone();
                let h = stream.handle.clone();
                if let Err(e) = raw.write(h, offset, data).await {
                    if is_channel_broken_error(&e.to_string()) {
                        self.invalidate_transfer_client(&stream.session_id, &stream.client);
                    }
                    return Err(format!("Gagal menulis chunk ke remote: {}", e));
                }
                stream.bytes_written.fetch_add(len, Ordering::Relaxed);
            }
        } else {
            let mut cursor = 0usize;
            while cursor < data.len() {
                if stream.cancel_flag.load(Ordering::SeqCst)
                    || self.cancel_epoch.load(Ordering::SeqCst) != stream.start_epoch
                {
                    drop(in_flight);
                    drop(meter);
                    self.upload_stream_abort(&transfer_id).await;
                    return Err("Transfer cancelled by user".into());
                }
                let end = (cursor + max_w).min(data.len());
                let slice = data[cursor..end].to_vec();
                let off = offset + cursor as u64;
                let len = slice.len() as u64;
                let raw = stream.client.raw.clone();
                let h = stream.handle.clone();
                in_flight.push_back(async move {
                    let res = raw.write(h, off, slice).await;
                    (len, res)
                });
                cursor = end;
                while in_flight.len() >= depth {
                    if stream.cancel_flag.load(Ordering::SeqCst)
                        || self.cancel_epoch.load(Ordering::SeqCst) != stream.start_epoch
                    {
                        drop(in_flight);
                        drop(meter);
                        self.upload_stream_abort(&transfer_id).await;
                        return Err("Transfer cancelled by user".into());
                    }
                    if let Some((acked, res)) = in_flight.next().await {
                        if let Err(e) = res {
                            drop(in_flight);
                            if is_channel_broken_error(&e.to_string()) {
                                self.invalidate_transfer_client(&stream.session_id, &stream.client);
                            }
                            return Err(format!("Gagal menulis chunk ke remote: {}", e));
                        }
                        stream.bytes_written.fetch_add(acked, Ordering::Relaxed);
                    }
                }
            }
            while let Some((acked, res)) = in_flight.next().await {
                if let Err(e) = res {
                    drop(in_flight);
                    if is_channel_broken_error(&e.to_string()) {
                        self.invalidate_transfer_client(&stream.session_id, &stream.client);
                    }
                    return Err(format!("Gagal menulis chunk ke remote: {}", e));
                }
                stream.bytes_written.fetch_add(acked, Ordering::Relaxed);
            }
        }

        let written = stream.bytes_written.load(Ordering::Relaxed);
        let now_ms = stream.created_at.elapsed().as_millis() as u64;
        let prev_ms = stream.last_emit_ms.load(Ordering::Relaxed);
        if now_ms.saturating_sub(prev_ms) >= 200 {
            stream.last_emit_ms.store(now_ms, Ordering::Relaxed);
            let speed_bps = meter.sample(written);
            Self::emit_progress(
                &app, &stream.transfer_id, &stream.session_id, &stream.file_name,
                &stream.remote_path, None, "upload", written, stream.total_bytes,
                speed_bps, "transferring", None,
            );
        }
        Ok(written)
    }

    pub async fn upload_stream_finish(
        &self,
        app: AppHandle,
        transfer_id: String,
    ) -> Result<(), String> {
        let stream = self.active_upload_streams.lock().remove(&transfer_id);
        self.active_transfers.lock().remove(&transfer_id);
        let Some(stream) = stream else {
            return Err("Upload stream tidak ditemukan.".into());
        };
        let _meter = stream.write_lock.lock().await;
        stream.client.close_handle(stream.handle.clone()).await;

        if stream.cancel_flag.load(Ordering::SeqCst)
            || self.cancel_epoch.load(Ordering::SeqCst) != stream.start_epoch
        {
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                stream.client.raw.remove(&stream.remote_path),
            )
            .await;
            Self::emit_progress(
                &app, &stream.transfer_id, &stream.session_id, &stream.file_name,
                &stream.remote_path, None, "upload",
                stream.bytes_written.load(Ordering::Relaxed), stream.total_bytes,
                0.0, "cancelled", Some("Transfer cancelled by user".into()),
            );
            return Err("Transfer cancelled by user".into());
        }

        let final_bytes = stream.bytes_written.load(Ordering::Relaxed);
        Self::emit_progress(
            &app, &stream.transfer_id, &stream.session_id, &stream.file_name,
            &stream.remote_path, None, "upload", final_bytes,
            stream.total_bytes.max(final_bytes), 0.0, "completed", None,
        );
        Ok(())
    }

    pub async fn upload_stream_abort(&self, transfer_id: &str) {
        let stream = self.active_upload_streams.lock().remove(transfer_id);
        self.active_transfers.lock().remove(transfer_id);
        if let Some(stream) = stream {
            stream.cancel_flag.store(true, Ordering::SeqCst);
            let _meter = stream.write_lock.lock().await;
            stream.client.close_handle(stream.handle.clone()).await;
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                stream.client.raw.remove(&stream.remote_path),
            )
            .await;
        }
    }

    /// Direct Server-to-Server file transfer piped in RAM memory (no local disk touch)
    pub async fn transfer_remote_to_remote(
        &self,
        app: AppHandle,
        src_session_id: String,
        dst_session_id: String,
        transfer_id: String,
        src_path: String,
        dst_path: String,
        concurrency: Option<usize>,
    ) -> Result<(), String> {
        let src_sftp = self.get_or_init_sftp(&src_session_id).await?;
        let src_meta_res = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            src_sftp.metadata(&src_path),
        )
        .await;

        let src_meta = match src_meta_res {
            Ok(Ok(meta)) => meta,
            Ok(Err(e)) => {
                let err_msg = format!("File sumber tidak ditemukan atau sudah terhapus: {}", e);
                crate::commands::log_msg(&err_msg);
                let fname = src_path.split('/').last().unwrap_or(&src_path);
                Self::emit_progress(&app, &transfer_id, &src_session_id, fname, &src_path, Some(dst_path), "remote-to-remote", 0, 0, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
            Err(_) => {
                let err_msg = format!("Timeout membaca info file sumber '{}'", src_path);
                crate::commands::log_msg(&err_msg);
                let fname = src_path.split('/').last().unwrap_or(&src_path);
                Self::emit_progress(&app, &transfer_id, &src_session_id, fname, &src_path, Some(dst_path), "remote-to-remote", 0, 0, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        if src_meta.is_dir() {
            return self
                .transfer_remote_to_remote_folder_recursive(
                    app,
                    src_session_id,
                    dst_session_id,
                    transfer_id,
                    src_path,
                    dst_path,
                    concurrency,
                )
                .await;
        }

        self.transfer_remote_to_remote_file_fast(
            app,
            src_session_id,
            dst_session_id,
            None,
            None,
            transfer_id,
            src_path,
            dst_path,
            src_meta.size.unwrap_or(0),
            src_meta.permissions.map(|p| p & 0o777),
            None,
            true,
            None,
            None,
            false,
        )
        .await
    }

    /// Single file stream transfer directly between two remote servers via RAM memory pipe
    pub async fn transfer_remote_to_remote_file(
        &self,
        app: AppHandle,
        src_session_id: String,
        dst_session_id: String,
        transfer_id: String,
        src_path: String,
        dst_path: String,
        total_bytes: u64,
    ) -> Result<(), String> {
        self.transfer_remote_to_remote_file_fast(
            app,
            src_session_id,
            dst_session_id,
            None,
            None,
            transfer_id,
            src_path,
            dst_path,
            total_bytes,
            None,
            None,
            true,
            None,
            None,
            false,
        )
        .await
    }

    /// Double-buffered pipelined server-to-server file transfer:
    /// Reader task pipelines SFTP READs from `src`, sends chunks over a bounded channel,
    /// while writer pipelines SFTP WRITEs to `dst` overlapping both network round-trips.
    #[allow(clippy::too_many_arguments)]
    pub async fn transfer_remote_to_remote_file_fast(
        &self,
        app: AppHandle,
        src_session_id: String,
        dst_session_id: String,
        _src_sftp_opt: Option<Arc<SftpSession>>,
        _dst_sftp_opt: Option<Arc<SftpSession>>,
        transfer_id: String,
        src_path: String,
        dst_path: String,
        total_bytes: u64,
        src_permissions: Option<u32>,
        dir_cache: Option<Arc<DirEnsureCache>>,
        set_web_permissions: bool,
        parent_cancel: Option<Arc<AtomicBool>>,
        folder_transferred_bytes: Option<Arc<AtomicU64>>,
        is_child_of_folder: bool,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_transfers
            .lock()
            .insert(transfer_id.clone(), cancel_flag.clone());
        let _guard = TransferGuard::new(
            self.active_transfers.clone(),
            None,
            transfer_id.clone(),
        );

        let is_cancelled = || {
            cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
                || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst))
        };

        if is_cancelled() {
            return Err("Transfer cancelled by user".into());
        }

        let file_name = src_path.split('/').last().unwrap_or(&src_path).to_string();

        if !is_child_of_folder {
            Self::emit_progress(
                &app, &transfer_id, &src_session_id, &file_name, &src_path,
                Some(dst_path.clone()), "remote-to-remote", 0, total_bytes, 0.0,
                "transferring", None,
            );
        }

        let mut src_client = match self.get_transfer_client(&src_session_id).await {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("Failed to connect to source SFTP: {}", e);
                crate::commands::log_msg(&err_msg);
                Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        let mut dst_client = match self.get_transfer_client(&dst_session_id).await {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("Failed to connect to destination SFTP: {}", e);
                crate::commands::log_msg(&err_msg);
                Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        let src_open_res = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            src_client.open_read(&src_path),
        )
        .await;

        let src_handle = match src_open_res {
            Ok(Ok(h)) => h,
            Ok(Err(e)) => {
                let err_str = e.to_string();
                if is_channel_broken_error(&err_str) || is_handle_limit_error(&err_str) {
                    let retry_src = if is_handle_limit_error(&err_str) {
                        self.get_alt_transfer_client(&src_session_id, &src_client).await
                    } else {
                        self.invalidate_transfer_client(&src_session_id, &src_client);
                        self.get_transfer_client(&src_session_id).await
                    };
                    src_client = retry_src
                        .map_err(|e2| format!("Failed to reinit SFTP on src: {}", e2))?;
                    match tokio::time::timeout(std::time::Duration::from_secs(20), src_client.open_read(&src_path)).await {
                        Ok(Ok(h)) => h,
                        _ => {
                            let err_msg = format!("Failed to open source remote file '{}': {}", src_path, err_str);
                            crate::commands::log_msg(&err_msg);
                            Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                            return Err(err_msg);
                        }
                    }
                } else {
                    let err_msg = if err_str.contains("No such file") || err_str.contains("NotFound") {
                        format!("File sumber sudah terhapus / tidak ada: {}", src_path)
                    } else {
                        format!("Failed to open source remote file '{}': {}", src_path, e)
                    };
                    crate::commands::log_msg(&err_msg);
                    Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                }
            }
            Err(_) => {
                let err_msg = format!("Timeout membuka file sumber '{}' (20s)", src_path);
                crate::commands::log_msg(&err_msg);
                Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        let parent_str = match dst_path.rfind('/') {
            Some(idx) if idx > 0 => dst_path[..idx].to_string(),
            Some(0) => "/".to_string(),
            _ => String::new(),
        };
        if !parent_str.is_empty() && parent_str != "." && parent_str != "/" {
            let need_ensure = dir_cache
                .as_ref()
                .map_or(true, |dc| !dc.is_done(&parent_str));
            if need_ensure {
                let dst_sftp_b = match self.get_or_init_sftp(&dst_session_id).await {
                    Ok(s) => s,
                    Err(e) => {
                        src_client.close_handle(src_handle).await;
                        let err_msg = format!("Failed to init dst SFTP for mkdir: {}", e);
                        Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                        return Err(err_msg);
                    }
                };
                let res = if let Some(ref dc) = dir_cache {
                    dc.ensure_once(&parent_str, || {
                        self.ensure_dir_exists(&dst_session_id, &dst_sftp_b, &parent_str)
                    })
                    .await
                } else {
                    self.ensure_dir_exists(&dst_session_id, &dst_sftp_b, &parent_str)
                        .await
                };
                if let Err(e) = res {
                    src_client.close_handle(src_handle).await;
                    let err_msg = format!("Failed to create destination folder '{}': {}", parent_str, e);
                    crate::commands::log_msg(&err_msg);
                    Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                }
            }
        }

        let dst_create_res = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            dst_client.open_write_create(&dst_path),
        )
        .await;

        let dst_handle = match dst_create_res {
            Ok(Ok(h)) => h,
            Ok(Err(e)) => {
                let err_str = e.to_string();
                if is_channel_broken_error(&err_str) || is_handle_limit_error(&err_str) {
                    let retry_dst = if is_handle_limit_error(&err_str) {
                        self.get_alt_transfer_client(&dst_session_id, &dst_client).await
                    } else {
                        self.invalidate_transfer_client(&dst_session_id, &dst_client);
                        self.get_transfer_client(&dst_session_id).await
                    };
                    dst_client = match retry_dst {
                        Ok(c) => c,
                        Err(e2) => {
                            src_client.close_handle(src_handle).await;
                            return Err(format!("Failed to reinit SFTP on dst: {}", e2));
                        }
                    };
                    match tokio::time::timeout(std::time::Duration::from_secs(20), dst_client.open_write_create(&dst_path)).await {
                        Ok(Ok(h)) => h,
                        _ => {
                            src_client.close_handle(src_handle).await;
                            let err_msg = format!("Failed to create destination remote file '{}': {}", dst_path, err_str);
                            crate::commands::log_msg(&err_msg);
                            Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                            return Err(err_msg);
                        }
                    }
                } else if err_str.to_lowercase().contains("permission") {
                    // Do NOT blindly remove existing destination files on Failure/Status(3)
                    // because disk full, quota, or immutable flags would cause silent data loss.
                    src_client.close_handle(src_handle).await;
                    let err_msg = format!("Permission denied creating destination remote file '{}': {}", dst_path, err_str);
                    crate::commands::log_msg(&err_msg);
                    Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                } else {
                    src_client.close_handle(src_handle).await;
                    let err_msg = format!("Failed to create destination remote file '{}': {}", dst_path, e);
                    crate::commands::log_msg(&err_msg);
                    Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                    return Err(err_msg);
                }
            }
            Err(_) => {
                src_client.close_handle(src_handle).await;
                let err_msg = format!("Timeout membuat file tujuan '{}' (20s)", dst_path);
                crate::commands::log_msg(&err_msg);
                Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", 0, total_bytes, 0.0, "error", Some(err_msg.clone()));
                return Err(err_msg);
            }
        };

        if total_bytes == 0 {
            dst_client.close_handle(dst_handle).await;
            src_client.close_handle(src_handle).await;
            if set_web_permissions {
                let mode = src_permissions.unwrap_or_else(|| {
                    if is_script_or_exec_name(&dst_path) { 0o755 } else { 0o644 }
                });
                let _ = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    dst_client.raw.setstat(
                        &dst_path,
                        russh_sftp::protocol::FileAttributes {
                            permissions: Some(mode),
                            ..Default::default()
                        },
                    ),
                )
                .await;
            }
            if !is_child_of_folder {
                Self::emit_progress(
                    &app, &transfer_id, &src_session_id, &file_name, &src_path,
                    Some(dst_path), "remote-to-remote", 0, 0, 0.0, "completed", None,
                );
            }
            return Ok(());
        }

        let conc = self.get_concurrency();
        let src_read_len_init = src_client.effective_read_len();
        let dst_write_len = dst_client.effective_write_len(dst_handle.len());
        let read_depth_init = pipeline_depth_for_chunk(is_child_of_folder, conc, src_read_len_init);
        let write_depth = pipeline_depth_for_chunk(is_child_of_folder, conc, dst_write_len);
        let (chunk_tx, mut chunk_rx) = mpsc::channel::<Vec<u8>>(read_depth_init.max(write_depth).max(8));

        // Reader task: pipelined reads from src server into bounded RAM channel
        let r_client = src_client.clone();
        let r_handle = src_handle.clone();
        let r_cancel = cancel_flag.clone();
        let r_parent_cancel = parent_cancel.clone();
        let r_epoch = self.cancel_epoch.clone();
        let reader_task = tokio::spawn(async move {
            let mut chunk_len = src_read_len_init;
            let mut read_depth = read_depth_init;
            let mut probed_read_len = r_client.has_server_read_len();
            let mut next_offset = 0u64;
            let mut in_flight = FuturesOrdered::new();

            loop {
                if r_cancel.load(Ordering::SeqCst)
                    || r_epoch.load(Ordering::SeqCst) != start_epoch
                    || r_parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst))
                {
                    return Err("Transfer cancelled by user".to_string());
                }

                let target_in_flight = if probed_read_len { read_depth } else { 1 };
                while next_offset < total_bytes && in_flight.len() < target_in_flight {
                    let req_len = (total_bytes - next_offset).min(chunk_len as u64) as u32;
                    let off = next_offset;
                    next_offset += req_len as u64;
                    let raw = r_client.raw.clone();
                    let h = r_handle.clone();
                    in_flight.push_back(async move {
                        let res = raw.read(h, off, req_len).await;
                        (off, req_len, res)
                    });
                }

                let Some((off, req_len, res)) = in_flight.next().await else {
                    break;
                };

                match res {
                    Ok(data) => {
                        if data.data.is_empty() {
                            break;
                        }
                        let got = data.data.len();
                        if chunk_tx.send(data.data).await.is_err() {
                            return Err("Writer closed channel".to_string());
                        }
                        if got < req_len as usize {
                            chunk_len = chunk_len.min(got.max(1024));
                            read_depth = pipeline_depth_for_chunk(is_child_of_folder, conc, chunk_len);
                            probed_read_len = true;
                            let (tail, hit_eof) = r_client
                                .read_exact_tail(&r_handle, off + got as u64, req_len as usize - got, chunk_len)
                                .await
                                .map_err(|e| format!("Error reading source remote file: {}", e))?;
                            if !tail.is_empty() && chunk_tx.send(tail).await.is_err() {
                                return Err("Writer closed channel".to_string());
                            }
                            if hit_eof {
                                break;
                            }
                        } else if !probed_read_len {
                            probed_read_len = true;
                        }
                    }
                    Err(russh_sftp::client::error::Error::Status(s))
                        if s.status_code == russh_sftp::protocol::StatusCode::Eof =>
                    {
                        break;
                    }
                    Err(e) => {
                        if is_channel_broken_error(&e.to_string()) {
                            r_client.mark_dead();
                        }
                        return Err(format!("Error reading source remote file: {}", e));
                    }
                }
            }
            Ok::<(), String>(())
        });

        async fn sftp_write_chunk(
            raw: Arc<russh_sftp::client::RawSftpSession>,
            handle: String,
            offset: u64,
            chunk: Vec<u8>,
        ) -> (u64, russh_sftp::client::rawsession::SftpResult<russh_sftp::protocol::Status>) {
            let len = chunk.len() as u64;
            let res = raw.write(handle, offset, chunk).await;
            (len, res)
        }

        // Writer loop: repacks chunks to dst server's write_len (zero-copy fast-path when aligned)
        let mut pending_buf: Vec<u8> = Vec::with_capacity(dst_write_len * 2);
        let mut write_offset = 0u64;
        let mut transferred = 0u64;
        let mut speed_meter = SpeedMeter::new(0);
        let mut last_emit = Instant::now();
        let mut in_flight = FuturesOrdered::new();
        let mut write_error: Option<String> = None;
        let mut cancelled_mid = false;

        loop {
            if is_cancelled() {
                cancelled_mid = true;
                break;
            }

            match chunk_rx.recv().await {
                Some(data) => {
                    let mut direct_chunk: Option<Vec<u8>> = None;
                    if pending_buf.is_empty() && data.len() == dst_write_len {
                        direct_chunk = Some(data);
                    } else {
                        pending_buf.extend_from_slice(&data);
                    }

                    loop {
                        let chunk = if let Some(c) = direct_chunk.take() {
                            c
                        } else if pending_buf.len() >= dst_write_len {
                            let rest = pending_buf.split_off(dst_write_len);
                            std::mem::replace(&mut pending_buf, rest)
                        } else {
                            break;
                        };

                        let len = chunk.len() as u64;
                        let off = write_offset;
                        write_offset += len;
                        in_flight.push_back(sftp_write_chunk(
                            dst_client.raw.clone(),
                            dst_handle.clone(),
                            off,
                            chunk,
                        ));

                        while in_flight.len() >= write_depth {
                            if is_cancelled() {
                                cancelled_mid = true;
                                break;
                            }
                            if let Some((acked, res)) = in_flight.next().await {
                                if let Err(e) = res {
                                    if is_channel_broken_error(&e.to_string()) {
                                        self.invalidate_transfer_client(&dst_session_id, &dst_client);
                                    }
                                    write_error = Some(format!("Error writing destination remote file: {}", e));
                                    break;
                                }
                                transferred += acked;
                                if let Some(ref fx) = folder_transferred_bytes {
                                    fx.fetch_add(acked, Ordering::Relaxed);
                                }
                                if !is_child_of_folder && last_emit.elapsed().as_millis() >= 200 {
                                    let speed_bps = speed_meter.sample(transferred);
                                    Self::emit_progress(
                                        &app, &transfer_id, &src_session_id, &file_name,
                                        &src_path, Some(dst_path.clone()), "remote-to-remote",
                                        transferred, total_bytes, speed_bps, "transferring", None,
                                    );
                                    last_emit = Instant::now();
                                }
                            }
                        }
                        if cancelled_mid || write_error.is_some() {
                            break;
                        }
                    }
                    if cancelled_mid || write_error.is_some() {
                        break;
                    }
                }
                None => break,
            }
        }

        // Flush remaining partial buffer
        if !cancelled_mid && write_error.is_none() && !pending_buf.is_empty() {
            let chunk = std::mem::take(&mut pending_buf);
            let off = write_offset;
            in_flight.push_back(sftp_write_chunk(
                dst_client.raw.clone(),
                dst_handle.clone(),
                off,
                chunk,
            ));
        }

        drop(chunk_rx);

        if cancelled_mid {
            drop(in_flight);
            let _ = reader_task.await;
            dst_client.close_handle(dst_handle).await;
            src_client.close_handle(src_handle).await;
            if !is_child_of_folder {
                Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", transferred, total_bytes, 0.0, "cancelled", Some("Transfer cancelled by user".into()));
            }
            return Err("Transfer cancelled by user".into());
        }

        if write_error.is_none() {
            while let Some((acked, res)) = in_flight.next().await {
                if let Err(e) = res {
                    if is_channel_broken_error(&e.to_string()) {
                        self.invalidate_transfer_client(&dst_session_id, &dst_client);
                    }
                    write_error = Some(format!("Error writing destination remote file: {}", e));
                    break;
                }
                transferred += acked;
                if let Some(ref fx) = folder_transferred_bytes {
                    fx.fetch_add(acked, Ordering::Relaxed);
                }
                if !is_child_of_folder && last_emit.elapsed().as_millis() >= 200 {
                    let speed_bps = speed_meter.sample(transferred);
                    Self::emit_progress(
                        &app, &transfer_id, &src_session_id, &file_name,
                        &src_path, Some(dst_path.clone()), "remote-to-remote",
                        transferred, total_bytes, speed_bps, "transferring", None,
                    );
                    last_emit = Instant::now();
                }
            }
        } else {
            drop(in_flight);
        }

        let reader_res = reader_task
            .await
            .map_err(|e| format!("Reader task join error: {}", e))
            .and_then(|r| r);

        dst_client.close_handle(dst_handle).await;
        src_client.close_handle(src_handle).await;

        if !src_client.is_alive() {
            self.invalidate_transfer_client(&src_session_id, &src_client);
        }

        if let Some(err_msg) = write_error {
            Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
            return Err(err_msg);
        }
        if let Err(err_msg) = reader_res {
            Self::emit_progress(&app, &transfer_id, &src_session_id, &file_name, &src_path, Some(dst_path), "remote-to-remote", transferred, total_bytes, 0.0, "error", Some(err_msg.clone()));
            return Err(err_msg);
        }

        // Preserve source permissions when available instead of blindly forcing 0644.
        if set_web_permissions {
            let mode = src_permissions.unwrap_or_else(|| {
                if is_script_or_exec_name(&dst_path) { 0o755 } else { 0o644 }
            });
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                dst_client.raw.setstat(
                    &dst_path,
                    russh_sftp::protocol::FileAttributes {
                        permissions: Some(mode),
                        ..Default::default()
                    },
                ),
            )
            .await;
        }

        if !is_child_of_folder {
            Self::emit_progress(
                &app, &transfer_id, &src_session_id, &file_name, &src_path,
                Some(dst_path), "remote-to-remote", transferred, total_bytes.max(transferred),
                0.0, "completed", None,
            );
        }

        Ok(())
    }

    async fn remote_tar_support(&self, session_id: &str) -> TarSupport {
        if let Some(cached) = self.sessions.lock().get(session_id).and_then(|s| s.tar_support) {
            return cached;
        }
        let is_sudo = self.sftp_get_sudo_status(session_id);
        let probe = if is_sudo {
            "command -v tar >/dev/null 2>&1 && sudo -n true >/dev/null 2>&1 && (tar --help 2>&1 | grep -q -- no-same-owner && echo BOBA_TAR_NSO || echo BOBA_TAR_OK)"
        } else {
            "command -v tar >/dev/null 2>&1 && (tar --help 2>&1 | grep -q -- no-same-owner && echo BOBA_TAR_NSO || echo BOBA_TAR_OK)"
        };
        let support = match tokio::time::timeout(
            std::time::Duration::from_secs(5),
            self.exec_command(session_id, probe),
        )
        .await
        {
            Ok(Ok(out)) if out.contains("BOBA_TAR_NSO") => TarSupport {
                supported: true,
                no_same_owner: true,
            },
            Ok(Ok(out)) if out.contains("BOBA_TAR_OK") => TarSupport {
                supported: true,
                no_same_owner: false,
            },
            _ => TarSupport {
                supported: false,
                no_same_owner: false,
            },
        };
        if let Some(s) = self.sessions.lock().get_mut(session_id) {
            s.tar_support = Some(support);
        }
        support
    }

    async fn local_tar_bin() -> Option<&'static str> {
        static TAR_BIN: tokio::sync::OnceCell<Option<&'static str>> =
            tokio::sync::OnceCell::const_new();
        *TAR_BIN
            .get_or_init(|| async {
                let candidate = if cfg!(target_os = "windows") { "tar.exe" } else { "tar" };
                let mut cmd = tokio::process::Command::new(candidate);
                cmd.arg("--version")
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                #[cfg(target_os = "windows")]
                {
                    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                }
                match tokio::time::timeout(std::time::Duration::from_secs(3), cmd.status()).await {
                    Ok(Ok(st)) if st.success() => Some(candidate),
                    _ => None,
                }
            })
            .await
    }

    async fn cancel_and_drain_workers(
        cancel_flag: &AtomicBool,
        join_set: &mut tokio::task::JoinSet<()>,
    ) {
        cancel_flag.store(true, Ordering::SeqCst);
        let drain_fut = async {
            while join_set.join_next().await.is_some() {}
        };
        if tokio::time::timeout(std::time::Duration::from_secs(2), drain_fut)
            .await
            .is_err()
        {
            join_set.abort_all();
            while join_set.join_next().await.is_some() {}
        }
    }

    fn split_remote_parent_and_name(path: &str) -> Option<(String, String)> {
        let clean = path.trim_end_matches('/');
        if clean.is_empty() || clean == "." {
            return None;
        }
        match clean.rfind('/') {
            Some(0) => {
                let name = &clean[1..];
                if name.is_empty() { None } else { Some(("/".to_string(), name.to_string())) }
            }
            Some(idx) => {
                let parent = &clean[..idx];
                let name = &clean[idx + 1..];
                if name.is_empty() { None } else { Some((parent.to_string(), name.to_string())) }
            }
            None => Some((".".to_string(), clean.to_string())),
        }
    }

    /// Fast-path folder upload using `tar -cf - | tar -xf -` over SSH exec channel.
    /// Returns `Ok(true)` if finished via tar, `Ok(false)` to fall back to pipelined SFTP.
    #[allow(clippy::too_many_arguments)]
    async fn try_tar_upload_folder(
        &self,
        app: &AppHandle,
        session_id: &str,
        transfer_id: &str,
        local_folder: &str,
        remote_parent: &str,
        folder_name: &str,
        target_remote_root: &str,
        cancel_flag: &Arc<AtomicBool>,
        folder_notify: &Arc<tokio::sync::Notify>,
        global_notify: &Arc<tokio::sync::Notify>,
        start_epoch: u64,
    ) -> Result<bool, String> {
        let base_local = std::path::PathBuf::from(local_folder);
        let Some(local_parent) = base_local.parent() else {
            return Ok(false);
        };
        let Some(tar_bin) = Self::local_tar_bin().await else {
            return Ok(false);
        };
        let tar_support = self.remote_tar_support(session_id).await;
        if !tar_support.supported {
            return Ok(false);
        }

        let is_sudo = self.sftp_get_sudo_status(session_id);
        let sudo_pfx = if is_sudo { "sudo -n " } else { "" };
        let nso_flag = if is_sudo && tar_support.no_same_owner {
            "--no-same-owner "
        } else {
            ""
        };
        let remote_cmd = format!(
            "{}tar {}-xf - -C {}",
            sudo_pfx,
            nso_flag,
            sh_quote(remote_parent)
        );

        let handle_arc = {
            let sessions = self.sessions.lock();
            match sessions.get(session_id) {
                Some(s) => s.session_handle.clone(),
                None => return Err("SSH session not found".into()),
            }
        };

        let mut channel = {
            let handle = handle_arc.lock().await;
            match handle.channel_open_session().await {
                Ok(c) => c,
                Err(_) => return Ok(false),
            }
        };
        if channel.exec(true, remote_cmd).await.is_err() {
            return Ok(false);
        }

        let mut child_cmd = tokio::process::Command::new(tar_bin);
        child_cmd
            .arg("-cf")
            .arg("-")
            .arg("-C")
            .arg(local_parent)
            .arg(folder_name)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            child_cmd.creation_flags(0x08000000);
        }
        let mut child = match child_cmd.spawn() {
            Ok(c) => c,
            Err(_) => return Ok(false),
        };
        let Some(mut child_stdout) = child.stdout.take() else {
            let _ = child.kill().await;
            return Ok(false);
        };
        let mut child_stderr = child.stderr.take();

        let mut remote_writer = channel.make_writer();
        let remote_reader_task = tokio::spawn(async move {
            let mut exit_status: Option<u32> = None;
            let mut stderr_buf = Vec::new();
            while let Some(msg) = channel.wait().await {
                match msg {
                    ChannelMsg::ExtendedData { data, .. } => {
                        if stderr_buf.len() < 4096 {
                            stderr_buf.extend_from_slice(&data);
                        }
                    }
                    ChannelMsg::ExitStatus { exit_status: code } => exit_status = Some(code),
                    ChannelMsg::Eof | ChannelMsg::Close => break,
                    _ => {}
                }
            }
            (exit_status, String::from_utf8_lossy(&stderr_buf).trim().to_string())
        });

        let mut buf = vec![0u8; 256 * 1024];
        let mut sent_bytes: u64 = 0;
        let mut speed_meter = SpeedMeter::new(0);
        let mut last_emit = Instant::now();
        let mut cancelled = false;
        let mut write_err: Option<String> = None;

        loop {
            if cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
            {
                cancelled = true;
                let _ = child.kill().await;
                break;
            }
            let read_res = tokio::select! {
                _ = folder_notify.notified() => {
                    cancelled = true;
                    let _ = child.kill().await;
                    break;
                }
                _ = global_notify.notified() => {
                    cancelled = true;
                    let _ = child.kill().await;
                    break;
                }
                r = child_stdout.read(&mut buf) => r,
            };
            match read_res {
                Ok(0) => break,
                Ok(n) => {
                    let write_res = tokio::select! {
                        _ = folder_notify.notified() => {
                            cancelled = true;
                            let _ = child.kill().await;
                            break;
                        }
                        _ = global_notify.notified() => {
                            cancelled = true;
                            let _ = child.kill().await;
                            break;
                        }
                        w = remote_writer.write_all(&buf[..n]) => w,
                    };
                    if let Err(e) = write_res {
                        write_err = Some(e.to_string());
                        let _ = child.kill().await;
                        break;
                    }
                    sent_bytes += n as u64;
                    if last_emit.elapsed().as_millis() >= 200 {
                        let bps = speed_meter.sample(sent_bytes);
                        Self::emit_progress(
                            app,
                            transfer_id,
                            session_id,
                            &format!("📁 {} (tar stream)", folder_name),
                            target_remote_root,
                            Some(local_folder.to_string()),
                            "upload",
                            sent_bytes,
                            0,
                            bps,
                            "transferring",
                            None,
                        );
                        last_emit = Instant::now();
                    }
                }
                Err(e) => {
                    write_err = Some(e.to_string());
                    let _ = child.kill().await;
                    break;
                }
            }
        }

        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), remote_writer.shutdown()).await;
        let local_status = tokio::time::timeout(std::time::Duration::from_secs(5), child.wait())
            .await
            .ok()
            .and_then(|r| r.ok());
        let mut local_err = String::new();
        if let Some(ref mut err_io) = child_stderr {
            let mut b = Vec::new();
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), err_io.read_to_end(&mut b)).await;
            local_err = String::from_utf8_lossy(&b).trim().to_string();
        }
        let (remote_exit, remote_err) = tokio::time::timeout(std::time::Duration::from_secs(5), remote_reader_task)
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or((None, String::new()));

        if cancelled {
            return Err("Transfer cancelled by user".into());
        }

        let local_ok = local_status.map_or(false, |s| s.success());
        let remote_ok = remote_exit == Some(0);
        if local_ok && remote_ok && write_err.is_none() {
            Self::emit_progress(
                app,
                transfer_id,
                session_id,
                &format!("📁 {} (tar stream selesai)", folder_name),
                target_remote_root,
                Some(local_folder.to_string()),
                "upload",
                sent_bytes,
                sent_bytes,
                0.0,
                "completed",
                None,
            );
            return Ok(true);
        }

        if sent_bytes == 0 {
            crate::commands::log_msg(&format!(
                "tar upload fallback to SFTP (local_err='{}', remote_err='{}')",
                local_err, remote_err
            ));
            return Ok(false);
        }

        Err(format!(
            "Tar upload gagal (local={:?}: {}, remote={:?}: {}, io={:?})",
            local_status.and_then(|s| s.code()),
            local_err,
            remote_exit,
            remote_err,
            write_err
        ))
    }

    /// Fast-path folder download using remote `tar -cf -` piped to local `tar -xf -`.
    /// Returns `Ok(true)` if finished via tar, `Ok(false)` to fall back to pipelined SFTP.
    #[allow(clippy::too_many_arguments)]
    async fn try_tar_download_folder(
        &self,
        app: &AppHandle,
        session_id: &str,
        transfer_id: &str,
        remote_folder: &str,
        local_parent_dir: &str,
        folder_name: &str,
        local_root: &str,
        cancel_flag: &Arc<AtomicBool>,
        folder_notify: &Arc<tokio::sync::Notify>,
        global_notify: &Arc<tokio::sync::Notify>,
        start_epoch: u64,
    ) -> Result<bool, String> {
        let Some((remote_parent, remote_name)) = Self::split_remote_parent_and_name(remote_folder) else {
            return Ok(false);
        };
        let Some(tar_bin) = Self::local_tar_bin().await else {
            return Ok(false);
        };
        if !self.remote_tar_support(session_id).await.supported {
            return Ok(false);
        }

        let is_sudo = self.sftp_get_sudo_status(session_id);
        let sudo_pfx = if is_sudo { "sudo -n " } else { "" };
        let remote_cmd = format!(
            "{}tar -cf - -C {} {}",
            sudo_pfx,
            sh_quote(&remote_parent),
            sh_quote(&remote_name)
        );

        let handle_arc = {
            let sessions = self.sessions.lock();
            match sessions.get(session_id) {
                Some(s) => s.session_handle.clone(),
                None => return Err("SSH session not found".into()),
            }
        };

        let mut channel = {
            let handle = handle_arc.lock().await;
            match handle.channel_open_session().await {
                Ok(c) => c,
                Err(_) => return Ok(false),
            }
        };
        if channel.exec(true, remote_cmd).await.is_err() {
            return Ok(false);
        }

        let mut child_cmd = tokio::process::Command::new(tar_bin);
        child_cmd
            .arg("-xf")
            .arg("-")
            .arg("-C")
            .arg(local_parent_dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            child_cmd.creation_flags(0x08000000);
        }
        let mut child = match child_cmd.spawn() {
            Ok(c) => c,
            Err(_) => return Ok(false),
        };
        let Some(child_stdin) = child.stdin.take() else {
            let _ = child.kill().await;
            return Ok(false);
        };
        let mut child_stderr = child.stderr.take();
        let mut local_writer = BufWriter::with_capacity(LOCAL_IO_BUF_CAPACITY, child_stdin);

        let mut recv_bytes: u64 = 0;
        let mut speed_meter = SpeedMeter::new(0);
        let mut last_emit = Instant::now();
        let mut remote_exit: Option<u32> = None;
        let mut remote_stderr = Vec::new();
        let mut cancelled = false;
        let mut write_err: Option<String> = None;

        loop {
            if cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
            {
                cancelled = true;
                let _ = child.kill().await;
                break;
            }
            let next_msg = tokio::select! {
                _ = folder_notify.notified() => {
                    cancelled = true;
                    let _ = child.kill().await;
                    break;
                }
                _ = global_notify.notified() => {
                    cancelled = true;
                    let _ = child.kill().await;
                    break;
                }
                m = channel.wait() => m,
            };
            let Some(msg) = next_msg else {
                break;
            };
            match msg {
                ChannelMsg::Data { data } => {
                    if let Err(e) = local_writer.write_all(&data).await {
                        write_err = Some(e.to_string());
                        let _ = child.kill().await;
                        break;
                    }
                    recv_bytes += data.len() as u64;
                    if last_emit.elapsed().as_millis() >= 200 {
                        let bps = speed_meter.sample(recv_bytes);
                        Self::emit_progress(
                            app,
                            transfer_id,
                            session_id,
                            &format!("📁 {} (tar stream)", folder_name),
                            remote_folder,
                            Some(local_root.to_string()),
                            "download",
                            recv_bytes,
                            0,
                            bps,
                            "transferring",
                            None,
                        );
                        last_emit = Instant::now();
                    }
                }
                ChannelMsg::ExtendedData { data, .. } => {
                    if remote_stderr.len() < 4096 {
                        remote_stderr.extend_from_slice(&data);
                    }
                }
                ChannelMsg::ExitStatus { exit_status } => remote_exit = Some(exit_status),
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }

        let _ = local_writer.flush().await;
        drop(local_writer);
        let local_status = tokio::time::timeout(std::time::Duration::from_secs(5), child.wait())
            .await
            .ok()
            .and_then(|r| r.ok());
        let mut local_err = String::new();
        if let Some(ref mut err_io) = child_stderr {
            let mut b = Vec::new();
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), err_io.read_to_end(&mut b)).await;
            local_err = String::from_utf8_lossy(&b).trim().to_string();
        }
        let remote_err = String::from_utf8_lossy(&remote_stderr).trim().to_string();

        if cancelled {
            return Err("Transfer cancelled by user".into());
        }

        let local_ok = local_status.map_or(false, |s| s.success());
        let remote_ok = remote_exit == Some(0);
        if local_ok && remote_ok && write_err.is_none() {
            Self::emit_progress(
                app,
                transfer_id,
                session_id,
                &format!("📁 {} (tar stream selesai)", folder_name),
                remote_folder,
                Some(local_root.to_string()),
                "download",
                recv_bytes,
                recv_bytes,
                0.0,
                "completed",
                None,
            );
            return Ok(true);
        }

        if recv_bytes == 0 {
            crate::commands::log_msg(&format!(
                "tar download fallback to SFTP (remote_err='{}', local_err='{}')",
                remote_err, local_err
            ));
            return Ok(false);
        }

        Err(format!(
            "Tar download gagal (remote={:?}: {}, local={:?}: {}, io={:?})",
            remote_exit,
            remote_err,
            local_status.and_then(|s| s.code()),
            local_err,
            write_err
        ))
    }

    /// Fast-path server-to-server folder transfer via `tar -cf -` -> bounded RAM pipe -> `tar -xf -`.
    /// Never shares credentials between servers and falls back cleanly to pipelined SFTP.
    #[allow(clippy::too_many_arguments)]
    async fn try_tar_remote_to_remote_folder(
        &self,
        app: &AppHandle,
        src_session_id: &str,
        dst_session_id: &str,
        transfer_id: &str,
        src_folder: &str,
        dst_parent: &str,
        dst_root: &str,
        folder_name: &str,
        cancel_flag: &Arc<AtomicBool>,
        folder_notify: &Arc<tokio::sync::Notify>,
        global_notify: &Arc<tokio::sync::Notify>,
        start_epoch: u64,
    ) -> Result<bool, String> {
        let Some((src_parent, src_name)) = Self::split_remote_parent_and_name(src_folder) else {
            return Ok(false);
        };
        let expected_root = if dst_parent == "." || dst_parent.is_empty() {
            src_name.clone()
        } else if dst_parent == "/" {
            format!("/{}", src_name)
        } else {
            format!("{}/{}", dst_parent.trim_end_matches('/'), src_name)
        };
        if expected_root != dst_root {
            return Ok(false);
        }
        let src_tar = self.remote_tar_support(src_session_id).await;
        let dst_tar = self.remote_tar_support(dst_session_id).await;
        if !src_tar.supported || !dst_tar.supported {
            return Ok(false);
        }

        let src_sudo = if self.sftp_get_sudo_status(src_session_id) { "sudo -n " } else { "" };
        let dst_is_sudo = self.sftp_get_sudo_status(dst_session_id);
        let dst_sudo = if dst_is_sudo { "sudo -n " } else { "" };
        let dst_nso = if dst_is_sudo && dst_tar.no_same_owner {
            "--no-same-owner "
        } else {
            ""
        };
        let src_cmd = format!(
            "{}tar -cf - -C {} {}",
            src_sudo,
            sh_quote(&src_parent),
            sh_quote(&src_name)
        );
        let dst_target_parent = if dst_parent.is_empty() { "." } else { dst_parent };
        let dst_cmd = format!(
            "{}tar {}-xf - -C {}",
            dst_sudo,
            dst_nso,
            sh_quote(dst_target_parent)
        );

        let (src_handle_arc, dst_handle_arc) = {
            let sessions = self.sessions.lock();
            let s = sessions
                .get(src_session_id)
                .ok_or_else(|| "Source SSH session not found".to_string())?;
            let d = sessions
                .get(dst_session_id)
                .ok_or_else(|| "Destination SSH session not found".to_string())?;
            (s.session_handle.clone(), d.session_handle.clone())
        };

        let mut src_channel = {
            let h = src_handle_arc.lock().await;
            match h.channel_open_session().await {
                Ok(c) => c,
                Err(_) => return Ok(false),
            }
        };
        if src_channel.exec(true, src_cmd).await.is_err() {
            return Ok(false);
        }

        let mut dst_channel = {
            let h = dst_handle_arc.lock().await;
            match h.channel_open_session().await {
                Ok(c) => c,
                Err(_) => return Ok(false),
            }
        };
        if dst_channel.exec(true, dst_cmd).await.is_err() {
            return Ok(false);
        }

        let mut dst_writer = dst_channel.make_writer();
        let dst_reader_task = tokio::spawn(async move {
            let mut exit_status: Option<u32> = None;
            let mut stderr_buf = Vec::new();
            while let Some(msg) = dst_channel.wait().await {
                match msg {
                    ChannelMsg::ExtendedData { data, .. } => {
                        if stderr_buf.len() < 4096 {
                            stderr_buf.extend_from_slice(&data);
                        }
                    }
                    ChannelMsg::ExitStatus { exit_status: code } => exit_status = Some(code),
                    ChannelMsg::Eof | ChannelMsg::Close => break,
                    _ => {}
                }
            }
            (exit_status, String::from_utf8_lossy(&stderr_buf).trim().to_string())
        });

        let (tx, mut rx) = mpsc::channel::<Vec<u8>>(16);
        let cancel_r = cancel_flag.clone();
        let folder_notify_r = folder_notify.clone();
        let global_notify_r = global_notify.clone();
        let epoch_r = self.cancel_epoch.clone();
        let src_reader_task = tokio::spawn(async move {
            let mut exit_status: Option<u32> = None;
            let mut stderr_buf = Vec::new();
            let mut batch = Vec::with_capacity(256 * 1024);
            loop {
                if cancel_r.load(Ordering::SeqCst) || epoch_r.load(Ordering::SeqCst) != start_epoch {
                    break;
                }
                let next_msg = tokio::select! {
                    _ = folder_notify_r.notified() => break,
                    _ = global_notify_r.notified() => break,
                    m = src_channel.wait() => m,
                };
                let Some(msg) = next_msg else {
                    break;
                };
                match msg {
                    ChannelMsg::Data { data } => {
                        batch.extend_from_slice(&data);
                        if batch.len() >= 256 * 1024 {
                            let chunk = std::mem::replace(&mut batch, Vec::with_capacity(256 * 1024));
                            if tx.send(chunk).await.is_err() {
                                break;
                            }
                        }
                    }
                    ChannelMsg::ExtendedData { data, .. } => {
                        if stderr_buf.len() < 4096 {
                            stderr_buf.extend_from_slice(&data);
                        }
                    }
                    ChannelMsg::ExitStatus { exit_status: code } => exit_status = Some(code),
                    ChannelMsg::Eof | ChannelMsg::Close => break,
                    _ => {}
                }
            }
            if !batch.is_empty() && !cancel_r.load(Ordering::SeqCst) {
                let _ = tx.send(batch).await;
            }
            (exit_status, String::from_utf8_lossy(&stderr_buf).trim().to_string())
        });

        let mut sent_bytes: u64 = 0;
        let mut speed_meter = SpeedMeter::new(0);
        let mut last_emit = Instant::now();
        let mut cancelled = false;
        let mut write_err: Option<String> = None;

        loop {
            if cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
            {
                cancelled = true;
                break;
            }
            let recv_opt = tokio::select! {
                _ = folder_notify.notified() => {
                    cancelled = true;
                    break;
                }
                _ = global_notify.notified() => {
                    cancelled = true;
                    break;
                }
                r = rx.recv() => r,
            };
            let Some(chunk) = recv_opt else {
                break;
            };
            let write_res = tokio::select! {
                _ = folder_notify.notified() => {
                    cancelled = true;
                    break;
                }
                _ = global_notify.notified() => {
                    cancelled = true;
                    break;
                }
                w = dst_writer.write_all(&chunk) => w,
            };
            if let Err(e) = write_res {
                write_err = Some(e.to_string());
                break;
            }
            sent_bytes += chunk.len() as u64;
            if last_emit.elapsed().as_millis() >= 200 {
                let bps = speed_meter.sample(sent_bytes);
                Self::emit_progress(
                    app,
                    transfer_id,
                    src_session_id,
                    &format!("📁 {} (tar stream)", folder_name),
                    src_folder,
                    Some(dst_parent.to_string()),
                    "remote-to-remote",
                    sent_bytes,
                    0,
                    bps,
                    "transferring",
                    None,
                );
                last_emit = Instant::now();
            }
        }
        drop(rx);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), dst_writer.shutdown()).await;
        let (src_exit, src_err) = tokio::time::timeout(std::time::Duration::from_secs(5), src_reader_task)
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or((None, String::new()));
        let (dst_exit, dst_err) = tokio::time::timeout(std::time::Duration::from_secs(5), dst_reader_task)
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or((None, String::new()));

        if cancelled {
            return Err("Transfer cancelled by user".into());
        }
        if src_exit == Some(0) && dst_exit == Some(0) && write_err.is_none() {
            Self::emit_progress(
                app,
                transfer_id,
                src_session_id,
                &format!("📁 {} (tar stream selesai)", folder_name),
                src_folder,
                Some(dst_parent.to_string()),
                "remote-to-remote",
                sent_bytes,
                sent_bytes,
                0.0,
                "completed",
                None,
            );
            return Ok(true);
        }
        if sent_bytes == 0 {
            crate::commands::log_msg(&format!(
                "tar remote-to-remote fallback to SFTP (src_err='{}', dst_err='{}')",
                src_err, dst_err
            ));
            return Ok(false);
        }
        Err(format!(
            "Tar remote-to-remote gagal (src={:?}: {}, dst={:?}: {}, io={:?})",
            src_exit, src_err, dst_exit, dst_err, write_err
        ))
    }

    /// Recursively transfer a whole folder directly between two remote servers via RAM pipe (pipelined + tar fast-path)
    pub async fn transfer_remote_to_remote_folder_recursive(
        &self,
        app: AppHandle,
        src_session_id: String,
        dst_session_id: String,
        transfer_id: String,
        src_folder: String,
        dst_parent_folder: String,
        concurrency: Option<usize>,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let folder_notify = Arc::new(tokio::sync::Notify::new());
        self.active_transfers
            .lock()
            .insert(transfer_id.clone(), cancel_flag.clone());
        self.folder_notifiers
            .lock()
            .insert(transfer_id.clone(), folder_notify.clone());
        let _guard = TransferGuard::new(
            self.active_transfers.clone(),
            Some(self.folder_notifiers.clone()),
            transfer_id.clone(),
        );

        let src_sftp = self.get_or_init_sftp(&src_session_id).await?;
        let dst_sftp = self.get_or_init_sftp(&dst_session_id).await?;

        let src_folder_norm = if src_folder == "/" {
            "/".to_string()
        } else {
            src_folder.trim_end_matches('/').to_string()
        };
        let folder_name = src_folder_norm
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("folder");

        let (dst_parent, dst_root) = resolve_remote_folder_target(&dst_parent_folder, folder_name);
        if src_session_id == dst_session_id {
            let src_check = src_folder_norm.trim_end_matches('/');
            let dst_check = dst_root.trim_end_matches('/');
            if dst_check == src_check || dst_check.starts_with(&format!("{}/", src_check)) {
                return Err("Cannot copy a remote directory into itself or its subdirectory".into());
            }
        }
        let _ = concurrency;
        let global_notify = self.cancel_notify.clone();

        // Ensure destination parent exists before attempting tar extraction
        self.ensure_dir_exists(&dst_session_id, &dst_sftp, &dst_parent).await?;

        // Fast-path: single-stream tar pipe when both servers have `tar` (massive win for small files)
        if let Ok(true) = self
            .try_tar_remote_to_remote_folder(
                &app,
                &src_session_id,
                &dst_session_id,
                &transfer_id,
                &src_folder_norm,
                &dst_parent,
                &dst_root,
                folder_name,
                &cancel_flag,
                &folder_notify,
                &global_notify,
                start_epoch,
            )
            .await
        {
            return Ok(());
        } else if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            return Err("Transfer cancelled by user".into());
        }

        // Create target root folder for SFTP fallback
        self.ensure_dir_exists(&dst_session_id, &dst_sftp, &dst_root).await?;

        let dir_cache = Arc::new(DirEnsureCache::new());
        dir_cache.mark_done(&dst_root);

        let src_gate = self.get_session_gate(&src_session_id);
        let dst_gate = self.get_session_gate(&dst_session_id);
        let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, String, String, u64, Option<u32>)>(500);

        let total_files = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicU64::new(0));
        let failed_files = Arc::new(AtomicU64::new(0));
        let last_error = Arc::new(Mutex::new(None::<String>));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let transferred_bytes = Arc::new(AtomicU64::new(0));
        let scan_finished = Arc::new(AtomicBool::new(false));

        Self::emit_progress(
            &app, &transfer_id, &src_session_id,
            &format!("📁 {} (Memindai...)", folder_name),
            &src_folder, Some(dst_parent_folder.clone()), "remote-to-remote",
            0, 0, 0.0, "transferring", None,
        );

        // 250ms progress ticker for the folder
        let ticker_app = app.clone();
        let ticker_tid = transfer_id.clone();
        let ticker_src_id = src_session_id.clone();
        let ticker_folder_name = folder_name.to_string();
        let ticker_src_folder = src_folder.clone();
        let ticker_dst_parent = dst_parent_folder.clone();
        let ticker_total_files = total_files.clone();
        let ticker_done_files = done_files.clone();
        let ticker_total_bytes = total_bytes.clone();
        let ticker_transferred_bytes = transferred_bytes.clone();
        let ticker_scan_finished = scan_finished.clone();
        let ticker_cancel = cancel_flag.clone();
        let ticker_stop = Arc::new(tokio::sync::Notify::new());
        let ticker_stop_clone = ticker_stop.clone();

        let progress_ticker = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(250));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut meter = SpeedMeter::new(0);

            loop {
                tokio::select! {
                    _ = ticker_stop_clone.notified() => break,
                    _ = interval.tick() => {
                        if ticker_cancel.load(Ordering::SeqCst) {
                            break;
                        }
                        let tot_f = ticker_total_files.load(Ordering::Relaxed);
                        let done_f = ticker_done_files.load(Ordering::Relaxed);
                        let tot_b = ticker_total_bytes.load(Ordering::Relaxed);
                        let xfer_b = ticker_transferred_bytes.load(Ordering::Relaxed);
                        let scan_done = ticker_scan_finished.load(Ordering::Relaxed);
                        let current_speed = meter.sample(xfer_b);

                        let label = if scan_done {
                            format!("📁 {} ({}/{} file)", ticker_folder_name, done_f, tot_f)
                        } else if tot_f > 0 {
                            format!("📁 {} ({}/{} file...)", ticker_folder_name, done_f, tot_f)
                        } else {
                            format!("📁 {} (Memindai...)", ticker_folder_name)
                        };

                        Self::emit_progress(
                            &ticker_app, &ticker_tid, &ticker_src_id, &label,
                            &ticker_src_folder, Some(ticker_dst_parent.clone()),
                            "remote-to-remote", xfer_b, tot_b, current_speed,
                            "transferring", None,
                        );
                    }
                }
            }
        });

        let scanner_dst_id = dst_session_id.clone();
        let scanner_this = self.clone();
        let scanner_src_sftp = src_sftp.clone();
        let scanner_dst_sftp = dst_sftp.clone();
        let scanner_src_folder = src_folder_norm.clone();
        let scanner_dst_root = dst_root.clone();
        let scanner_dir_cache = dir_cache.clone();
        let total_files_scan = total_files.clone();
        let total_bytes_scan = total_bytes.clone();
        let scan_finished_task = scan_finished.clone();

        let scan_semaphore = Arc::new(tokio::sync::Semaphore::new(5));
        let (dir_tx, mut dir_rx) = tokio::sync::mpsc::unbounded_channel::<(String, usize)>();
        let visited_src_dirs = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<String>::new()));
        let active_dirs = Arc::new(AtomicUsize::new(1));
        let file_idx = Arc::new(AtomicUsize::new(0));
        let done_notify = Arc::new(tokio::sync::Notify::new());
        let cancel_flag_scan = cancel_flag.clone();
        let folder_notify_scan = folder_notify.clone();
        let global_notify_scan = self.cancel_notify.clone();
        let epoch_scan = self.cancel_epoch.clone();

        if let Ok(Ok(canon)) = tokio::time::timeout(std::time::Duration::from_secs(5), scanner_src_sftp.canonicalize(&scanner_src_folder)).await {
            visited_src_dirs.lock().unwrap().insert(canon);
        } else {
            visited_src_dirs.lock().unwrap().insert(scanner_src_folder.clone());
        }

        let _ = dir_tx.send((scanner_src_folder.clone(), 0));

        let scan_handle = tokio::spawn(async move {
            let mut scan_join_set = tokio::task::JoinSet::new();

            loop {
                if cancel_flag_scan.load(Ordering::SeqCst) || epoch_scan.load(Ordering::SeqCst) != start_epoch {
                    scan_join_set.abort_all();
                    break;
                }
                tokio::select! {
                    _ = folder_notify_scan.notified() => {
                        scan_join_set.abort_all();
                        break;
                    }
                    _ = global_notify_scan.notified() => {
                        scan_join_set.abort_all();
                        break;
                    }
                    _ = done_notify.notified() => {
                        break;
                    }
                    dir_opt = dir_rx.recv() => {
                        if cancel_flag_scan.load(Ordering::SeqCst) || epoch_scan.load(Ordering::SeqCst) != start_epoch {
                            scan_join_set.abort_all();
                            break;
                        }
                        match dir_opt {
                            Some((current_dir, depth)) => {
                                if depth > 64 {
                                    if active_dirs.fetch_sub(1, Ordering::SeqCst) == 1 {
                                        done_notify.notify_one();
                                    }
                                    continue;
                                }
                                let permit = match scan_semaphore.clone().acquire_owned().await {
                                    Ok(p) => p,
                                    Err(_) => break,
                                };

                                let sftp_c = scanner_src_sftp.clone();
                                let dst_sftp_c = scanner_dst_sftp.clone();
                                let src_folder_c = scanner_src_folder.clone();
                                let dst_root_c = scanner_dst_root.clone();
                                let this_c = scanner_this.clone();
                                let dst_id_c = scanner_dst_id.clone();
                                let dir_cache_c = scanner_dir_cache.clone();
                                let visited_src_c = visited_src_dirs.clone();
                                let dir_tx_c = dir_tx.clone();
                                let tx_c = tx.clone();
                                let active_dirs_c = active_dirs.clone();
                                let file_idx_c = file_idx.clone();
                                let done_notify_c = done_notify.clone();
                                let cancel_task = cancel_flag_scan.clone();
                                let epoch_task = epoch_scan.clone();
                                let total_files_task = total_files_scan.clone();
                                let total_bytes_task = total_bytes_scan.clone();

                                while scan_join_set.try_join_next().is_some() {}
                                scan_join_set.spawn(async move {
                                    let _permit = permit;
                                    if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                        if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                            done_notify_c.notify_one();
                                        }
                                        return;
                                    }
                                    let list = match tokio::time::timeout(std::time::Duration::from_secs(30), sftp_c.read_dir(&current_dir)).await {
                                        Ok(Ok(l)) => l,
                                        _ => {
                                            if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                                done_notify_c.notify_one();
                                            }
                                            return;
                                        }
                                    };

                                    for entry in list {
                                        if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                            break;
                                        }
                                        let name = entry.file_name();
                                        if name == "." || name == ".." || name.contains('/') || name.contains('\\') || name.contains('\0') {
                                            continue;
                                        }
                                        let full_src = format!("{}/{}", current_dir.trim_end_matches('/'), name);
                                        let rel = full_src
                                            .strip_prefix(&src_folder_c)
                                            .unwrap_or(&full_src)
                                            .trim_start_matches('/');
                                        let full_dst = format!("{}/{}", dst_root_c, rel);

                                        let mut is_dir = entry.file_type().is_dir();
                                        let is_symlink = entry.file_type().is_symlink();
                                        if !is_dir && is_symlink {
                                            if let Ok(meta) = sftp_c.metadata(&full_src).await {
                                                if meta.is_dir() {
                                                    is_dir = true;
                                                }
                                            }
                                        }

                                        if is_dir {
                                            let visit_key = if is_symlink {
                                                match tokio::time::timeout(std::time::Duration::from_secs(5), sftp_c.canonicalize(&full_src)).await {
                                                    Ok(Ok(c)) => c,
                                                    _ => continue,
                                                }
                                            } else {
                                                full_src.clone()
                                            };
                                            if !visited_src_c.lock().unwrap().insert(visit_key) {
                                                continue;
                                            }
                                            if dir_cache_c.is_done(&full_dst) {
                                                continue;
                                            }
                                            let _ = dir_cache_c
                                                .ensure_once(&full_dst, || async {
                                                    tokio::time::timeout(
                                                        std::time::Duration::from_secs(15),
                                                        this_c.ensure_dir_exists(&dst_id_c, &dst_sftp_c, &full_dst),
                                                    )
                                                    .await
                                                    .map_err(|_| format!("Timeout creating dir '{}'", full_dst))?
                                                })
                                                .await;
                                            active_dirs_c.fetch_add(1, Ordering::SeqCst);
                                            let _ = dir_tx_c.send((full_src, depth + 1));
                                        } else {
                                            let size = entry.metadata().size.unwrap_or(0);
                                            let perms = entry.metadata().permissions.map(|p| p & 0o777);
                                            total_files_task.fetch_add(1, Ordering::Relaxed);
                                            total_bytes_task.fetch_add(size, Ordering::Relaxed);
                                            let idx = file_idx_c.fetch_add(1, Ordering::Relaxed);
                                            let file_tid = format!("tx_{}_{}_{}", chrono::Utc::now().timestamp_millis(), idx, name.replace('/', "_"));

                                            if tx_c.send((full_src, full_dst, file_tid, size, perms)).await.is_err() {
                                                if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                                    done_notify_c.notify_one();
                                                }
                                                return;
                                            }
                                        }
                                    }

                                    if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                        done_notify_c.notify_one();
                                    }
                                });
                            }
                            None => break,
                        }
                    }
                }
            }

            while let Some(_) = scan_join_set.join_next().await {}
            scan_finished_task.store(true, Ordering::SeqCst);
        });

        let mut join_set = tokio::task::JoinSet::new();

        loop {
            while join_set.try_join_next().is_some() {}
            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                ticker_stop.notify_one();
                progress_ticker.abort();
                scan_handle.abort();
                Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                return Err("Transfer cancelled by user".into());
            }

            tokio::select! {
                _ = folder_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                    return Err("Transfer cancelled by user".into());
                }
                _ = global_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                    return Err("Transfer cancelled by user".into());
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Some((src_file_path, dst_file_path, file_transfer_id, size, perms)) => {
                            let is_canc = || cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch;
                            // Acquire both session gates in canonical order to prevent AB-BA deadlocks
                            let (_permit_a, _permit_b) = if src_session_id == dst_session_id {
                                let Some(p) = dst_gate.acquire_cancellable(is_canc, &folder_notify, &global_notify).await else {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                                    return Err("Transfer cancelled by user".into());
                                };
                                (p, None)
                            } else {
                                let (first, second) = if src_session_id < dst_session_id {
                                    (&src_gate, &dst_gate)
                                } else {
                                    (&dst_gate, &src_gate)
                                };
                                let Some(p1) = first.acquire_cancellable(is_canc, &folder_notify, &global_notify).await else {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                                    return Err("Transfer cancelled by user".into());
                                };
                                let Some(p2) = second.acquire_cancellable(is_canc, &folder_notify, &global_notify).await else {
                                    drop(p1);
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                                    return Err("Transfer cancelled by user".into());
                                };
                                (p1, Some(p2))
                            };

                            let this = self.clone();
                            let app_c = app.clone();
                            let src_id_c = src_session_id.clone();
                            let dst_id_c = dst_session_id.clone();
                            let dir_cache_c = dir_cache.clone();
                            let cancel_c = cancel_flag.clone();
                            let epoch_c = start_epoch;
                            let done_files_c = done_files.clone();
                            let failed_files_c = failed_files.clone();
                            let last_error_c = last_error.clone();
                            let transferred_bytes_c = transferred_bytes.clone();

                            join_set.spawn(async move {
                                let _pa = _permit_a;
                                let _pb = _permit_b;
                                if cancel_c.load(Ordering::SeqCst) || this.cancel_epoch.load(Ordering::SeqCst) != epoch_c {
                                    return;
                                }
                                match this.transfer_remote_to_remote_file_fast(
                                    app_c,
                                    src_id_c,
                                    dst_id_c,
                                    None,
                                    None,
                                    file_transfer_id,
                                    src_file_path,
                                    dst_file_path,
                                    size,
                                    perms,
                                    Some(dir_cache_c),
                                    false,
                                    Some(cancel_c),
                                    Some(transferred_bytes_c),
                                    true,
                                ).await {
                                    Ok(()) => {
                                        done_files_c.fetch_add(1, Ordering::Relaxed);
                                    }
                                    Err(e) => {
                                        if !e.contains("cancelled by user") {
                                            failed_files_c.fetch_add(1, Ordering::Relaxed);
                                            *last_error_c.lock() = Some(e);
                                        }
                                    }
                                }
                            });
                        }
                        None => break,
                    }
                }
            }
        }

        let _ = scan_handle.await;
        while let Some(_) = join_set.join_next().await {}
        ticker_stop.notify_one();
        let _ = progress_ticker.await;

        let final_done_f = done_files.load(Ordering::Relaxed);
        let final_failed_f = failed_files.load(Ordering::Relaxed);
        let final_tot_f = total_files.load(Ordering::Relaxed);
        let final_tot_b = total_bytes.load(Ordering::Relaxed);
        let final_xfer_b = transferred_bytes.load(Ordering::Relaxed);

        if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            Self::emit_progress(
                &app, &transfer_id, &src_session_id,
                &format!("📁 {} (Dibatalkan)", folder_name),
                &src_folder, Some(dst_parent_folder), "remote-to-remote",
                final_xfer_b, final_tot_b, 0.0, "cancelled",
                Some("Transfer cancelled by user".into()),
            );
            return Err("Transfer cancelled by user".into());
        }

        // Non-destructive web readability check (never strips executable bits)
        let _ = self.ensure_web_readable_permissions(&dst_session_id, &dst_root).await;

        if final_failed_f > 0 {
            let detail = last_error.lock().clone().unwrap_or_default();
            let err_msg = format!("{} dari {} file gagal ditransfer ({})", final_failed_f, final_tot_f, detail);
            Self::emit_progress(
                &app, &transfer_id, &src_session_id,
                &format!("📁 {} ({}/{} gagal)", folder_name, final_failed_f, final_tot_f),
                &src_folder, Some(dst_parent_folder), "remote-to-remote",
                final_xfer_b, final_tot_b, 0.0, "error", Some(err_msg.clone()),
            );
            return Err(err_msg);
        }

        Self::emit_progress(
            &app, &transfer_id, &src_session_id,
            &format!("📁 {} ({} file)", folder_name, final_done_f),
            &src_folder, Some(dst_parent_folder), "remote-to-remote",
            final_xfer_b.max(final_tot_b), final_tot_b.max(final_xfer_b),
            0.0, "completed", None,
        );

        Ok(())
    }

    /// Upload a whole local folder recursively to remote server (tar fast-path + pipelined SFTP fallback)
    pub async fn upload_folder_recursive(
        &self,
        app: AppHandle,
        session_id: String,
        transfer_id: String,
        local_folder: String,
        remote_folder: String,
        concurrency: Option<usize>,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let folder_notify = Arc::new(tokio::sync::Notify::new());
        self.active_transfers
            .lock()
            .insert(transfer_id.clone(), cancel_flag.clone());
        self.folder_notifiers
            .lock()
            .insert(transfer_id.clone(), folder_notify.clone());
        let _guard = TransferGuard::new(
            self.active_transfers.clone(),
            Some(self.folder_notifiers.clone()),
            transfer_id.clone(),
        );

        let sftp = self.get_or_init_sftp(&session_id).await?;
        let base_local = std::path::PathBuf::from(&local_folder);

        if !base_local.is_dir() {
            return Err(format!("Local path '{}' is not a folder", local_folder));
        }

        let folder_name = base_local
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "folder".to_string());

        let remote_parent = if remote_folder.is_empty() { "." } else { remote_folder.as_str() };
        let target_remote_root = if remote_parent == "." {
            folder_name.clone()
        } else {
            format!("{}/{}", remote_parent.trim_end_matches('/'), folder_name)
        };

        self.ensure_dir_exists(&session_id, &sftp, remote_parent).await?;
        let _ = concurrency;
        let global_notify = self.cancel_notify.clone();

        // Fast-path: single-stream tar upload when both local and remote support `tar`
        if let Ok(true) = self
            .try_tar_upload_folder(
                &app,
                &session_id,
                &transfer_id,
                &local_folder,
                remote_parent,
                &folder_name,
                &target_remote_root,
                &cancel_flag,
                &folder_notify,
                &global_notify,
                start_epoch,
            )
            .await
        {
            let _ = self.ensure_web_readable_permissions(&session_id, &target_remote_root).await;
            return Ok(());
        } else if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            return Err("Transfer cancelled by user".into());
        }

        // Create remote root folder for SFTP fallback
        self.ensure_dir_exists(&session_id, &sftp, &target_remote_root).await?;

        let dir_cache = Arc::new(DirEnsureCache::new());
        dir_cache.mark_done(&target_remote_root);

        let total_files = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicU64::new(0));
        let failed_files = Arc::new(AtomicU64::new(0));
        let last_error = Arc::new(Mutex::new(None::<String>));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let transferred_bytes = Arc::new(AtomicU64::new(0));
        let scan_finished = Arc::new(AtomicBool::new(false));

        Self::emit_progress(
            &app, &transfer_id, &session_id,
            &format!("📁 {} (Memindai...)", folder_name),
            &target_remote_root, Some(local_folder.clone()), "upload",
            0, 0, 0.0, "transferring", None,
        );

        let ticker_app = app.clone();
        let ticker_tid = transfer_id.clone();
        let ticker_session_id = session_id.clone();
        let ticker_folder_name = folder_name.clone();
        let ticker_target_root = target_remote_root.clone();
        let ticker_local_folder = local_folder.clone();
        let ticker_total_files = total_files.clone();
        let ticker_done_files = done_files.clone();
        let ticker_total_bytes = total_bytes.clone();
        let ticker_transferred_bytes = transferred_bytes.clone();
        let ticker_scan_finished = scan_finished.clone();
        let ticker_cancel = cancel_flag.clone();
        let ticker_stop = Arc::new(tokio::sync::Notify::new());
        let ticker_stop_clone = ticker_stop.clone();

        let progress_ticker = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(250));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut meter = SpeedMeter::new(0);

            loop {
                tokio::select! {
                    _ = ticker_stop_clone.notified() => break,
                    _ = interval.tick() => {
                        if ticker_cancel.load(Ordering::SeqCst) {
                            break;
                        }
                        let tot_f = ticker_total_files.load(Ordering::Relaxed);
                        let done_f = ticker_done_files.load(Ordering::Relaxed);
                        let tot_b = ticker_total_bytes.load(Ordering::Relaxed);
                        let xfer_b = ticker_transferred_bytes.load(Ordering::Relaxed);
                        let scan_done = ticker_scan_finished.load(Ordering::Relaxed);
                        let current_speed = meter.sample(xfer_b);

                        let label = if scan_done {
                            format!("📁 {} ({}/{} file)", ticker_folder_name, done_f, tot_f)
                        } else if tot_f > 0 {
                            format!("📁 {} ({}/{} file...)", ticker_folder_name, done_f, tot_f)
                        } else {
                            format!("📁 {} (Memindai...)", ticker_folder_name)
                        };

                        Self::emit_progress(
                            &ticker_app, &ticker_tid, &ticker_session_id, &label,
                            &ticker_target_root, Some(ticker_local_folder.clone()),
                            "upload", xfer_b, tot_b, current_speed, "transferring", None,
                        );
                    }
                }
            }
        });

        let session_gate = self.get_session_gate(&session_id);
        let (tx, mut rx) = tokio::sync::mpsc::channel::<(std::path::PathBuf, String, String)>(500);

        let scanner_session_id = session_id.clone();
        let scanner_sftp = sftp.clone();
        let scanner_this = self.clone();
        let scanner_base_local = base_local.clone();
        let scanner_target_remote_root = target_remote_root.clone();
        let scanner_dir_cache = dir_cache.clone();
        let cancel_flag_scan = cancel_flag.clone();
        let folder_notify_scan = folder_notify.clone();
        let global_notify_scan = self.cancel_notify.clone();
        let epoch_scan = self.cancel_epoch.clone();
        let total_files_scan = total_files.clone();
        let total_bytes_scan = total_bytes.clone();
        let scan_finished_task = scan_finished.clone();

        let scan_semaphore = Arc::new(tokio::sync::Semaphore::new(5));
        let (dir_tx, mut dir_rx) = tokio::sync::mpsc::unbounded_channel::<(std::path::PathBuf, usize)>();
        let active_dirs = Arc::new(AtomicUsize::new(1));
        let file_idx = Arc::new(AtomicUsize::new(0));
        let done_notify = Arc::new(tokio::sync::Notify::new());

        let _ = dir_tx.send((scanner_base_local.clone(), 0));

        let scan_handle = tokio::spawn(async move {
            let mut scan_join_set = tokio::task::JoinSet::new();

            loop {
                if cancel_flag_scan.load(Ordering::SeqCst) || epoch_scan.load(Ordering::SeqCst) != start_epoch {
                    scan_join_set.abort_all();
                    break;
                }

                tokio::select! {
                    _ = folder_notify_scan.notified() => {
                        scan_join_set.abort_all();
                        break;
                    }
                    _ = global_notify_scan.notified() => {
                        scan_join_set.abort_all();
                        break;
                    }
                    _ = done_notify.notified() => {
                        break;
                    }
                    dir_opt = dir_rx.recv() => {
                        match dir_opt {
                            Some((current_dir, depth)) => {
                                if depth > 64 {
                                    if active_dirs.fetch_sub(1, Ordering::SeqCst) == 1 {
                                        done_notify.notify_one();
                                    }
                                    continue;
                                }
                                if cancel_flag_scan.load(Ordering::SeqCst) || epoch_scan.load(Ordering::SeqCst) != start_epoch {
                                    scan_join_set.abort_all();
                                    break;
                                }

                                let permit = match scan_semaphore.clone().acquire_owned().await {
                                    Ok(p) => p,
                                    Err(_) => break,
                                };

                                let base_local_c = scanner_base_local.clone();
                                let target_root_c = scanner_target_remote_root.clone();
                                let this_c = scanner_this.clone();
                                let sess_c = scanner_session_id.clone();
                                let sftp_c = scanner_sftp.clone();
                                let dir_cache_c = scanner_dir_cache.clone();
                                let dir_tx_c = dir_tx.clone();
                                let tx_c = tx.clone();
                                let active_dirs_c = active_dirs.clone();
                                let file_idx_c = file_idx.clone();
                                let done_notify_c = done_notify.clone();
                                let cancel_task = cancel_flag_scan.clone();
                                let epoch_task = epoch_scan.clone();
                                let total_files_task = total_files_scan.clone();
                                let total_bytes_task = total_bytes_scan.clone();

                                while scan_join_set.try_join_next().is_some() {}
                                scan_join_set.spawn(async move {
                                    let _permit = permit;
                                    if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                        if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                            done_notify_c.notify_one();
                                        }
                                        return;
                                    }

                                    // Offload blocking local filesystem enumeration onto Tokio's blocking pool
                                    let scanned = tokio::task::spawn_blocking(move || {
                                        let mut out = Vec::new();
                                        let Ok(entries) = std::fs::read_dir(&current_dir) else {
                                            return out;
                                        };
                                        for entry in entries.flatten() {
                                            let Ok(ty) = entry.file_type() else { continue };
                                            if ty.is_symlink() {
                                                continue;
                                            }
                                            let path = entry.path();
                                            let is_dir = ty.is_dir();
                                            let size = if is_dir {
                                                0
                                            } else {
                                                entry.metadata().map(|m| m.len()).unwrap_or(0)
                                            };
                                            out.push((path, is_dir, size));
                                        }
                                        out
                                    })
                                    .await
                                    .unwrap_or_default();

                                    for (path, is_dir, size) in scanned {
                                        if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                            break;
                                        }
                                        let rel = match path.strip_prefix(&base_local_c) {
                                            Ok(r) => r.to_string_lossy().replace('\\', "/"),
                                            Err(_) => continue,
                                        };
                                        let remote_path = format!("{}/{}", target_root_c, rel);

                                        if is_dir {
                                            if dir_cache_c.is_done(&remote_path) {
                                                continue;
                                            }
                                            let _ = dir_cache_c
                                                .ensure_once(&remote_path, || async {
                                                    tokio::time::timeout(
                                                        std::time::Duration::from_secs(15),
                                                        this_c.ensure_dir_exists(&sess_c, &sftp_c, &remote_path),
                                                    )
                                                    .await
                                                    .map_err(|_| format!("Timeout creating dir '{}'", remote_path))?
                                                })
                                                .await;
                                            active_dirs_c.fetch_add(1, Ordering::SeqCst);
                                            let _ = dir_tx_c.send((path, depth + 1));
                                        } else {
                                            total_files_task.fetch_add(1, Ordering::Relaxed);
                                            total_bytes_task.fetch_add(size, Ordering::Relaxed);
                                            let idx = file_idx_c.fetch_add(1, Ordering::Relaxed);
                                            let file_transfer_id = format!("tx_{}_{}_{}", chrono::Utc::now().timestamp_millis(), idx, rel.replace('/', "_"));

                                            if tx_c.send((path, remote_path, file_transfer_id)).await.is_err() {
                                                if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                                    done_notify_c.notify_one();
                                                }
                                                return;
                                            }
                                        }
                                    }

                                    if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                        done_notify_c.notify_one();
                                    }
                                });
                            }
                            None => break,
                        }
                    }
                }
            }

            while let Some(_) = scan_join_set.join_next().await {}
            scan_finished_task.store(true, Ordering::SeqCst);
        });

        let mut join_set = tokio::task::JoinSet::new();

        loop {
            while join_set.try_join_next().is_some() {}
            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                ticker_stop.notify_one();
                progress_ticker.abort();
                scan_handle.abort();
                Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                return Err("Transfer cancelled by user".into());
            }

            tokio::select! {
                _ = folder_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                    return Err("Transfer cancelled by user".into());
                }
                _ = global_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                    return Err("Transfer cancelled by user".into());
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Some((local_file_path, remote_file_path, file_transfer_id)) => {
                            let is_canc = || cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch;
                            let Some(permit) = session_gate.acquire_cancellable(is_canc, &folder_notify, &global_notify).await else {
                                ticker_stop.notify_one();
                                progress_ticker.abort();
                                scan_handle.abort();
                                Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                                return Err("Transfer cancelled by user".into());
                            };

                            let this = self.clone();
                            let app_c = app.clone();
                            let sess_c = session_id.clone();
                            let dir_cache_c = dir_cache.clone();
                            let cancel_c = cancel_flag.clone();
                            let epoch_c = start_epoch;
                            let done_files_c = done_files.clone();
                            let failed_files_c = failed_files.clone();
                            let last_error_c = last_error.clone();
                            let transferred_bytes_c = transferred_bytes.clone();

                            join_set.spawn(async move {
                                let _permit = permit;
                                if cancel_c.load(Ordering::SeqCst) || this.cancel_epoch.load(Ordering::SeqCst) != epoch_c {
                                    return;
                                }
                                match this.upload_file_stream_fast(
                                    app_c,
                                    sess_c,
                                    None,
                                    file_transfer_id,
                                    local_file_path.to_string_lossy().to_string(),
                                    remote_file_path,
                                    None,
                                    Some(dir_cache_c),
                                    false,
                                    Some(cancel_c),
                                    Some(transferred_bytes_c),
                                    true,
                                ).await {
                                    Ok(()) => {
                                        done_files_c.fetch_add(1, Ordering::Relaxed);
                                    }
                                    Err(e) => {
                                        if !e.contains("cancelled by user") {
                                            failed_files_c.fetch_add(1, Ordering::Relaxed);
                                            *last_error_c.lock() = Some(e);
                                        }
                                    }
                                }
                            });
                        }
                        None => break,
                    }
                }
            }
        }

        let _ = scan_handle.await;
        while let Some(_) = join_set.join_next().await {}
        ticker_stop.notify_one();
        let _ = progress_ticker.await;

        let final_done_f = done_files.load(Ordering::Relaxed);
        let final_failed_f = failed_files.load(Ordering::Relaxed);
        let final_tot_f = total_files.load(Ordering::Relaxed);
        let final_tot_b = total_bytes.load(Ordering::Relaxed);
        let final_xfer_b = transferred_bytes.load(Ordering::Relaxed);

        if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            Self::emit_progress(
                &app, &transfer_id, &session_id,
                &format!("📁 {} (Dibatalkan)", folder_name),
                &target_remote_root, Some(local_folder), "upload",
                final_xfer_b, final_tot_b, 0.0, "cancelled",
                Some("Transfer cancelled by user".into()),
            );
            return Err("Transfer cancelled by user".into());
        }

        // Non-destructive web readability check (never strips executable bits)
        let _ = self.ensure_web_readable_permissions(&session_id, &target_remote_root).await;

        if final_failed_f > 0 {
            let detail = last_error.lock().clone().unwrap_or_default();
            let err_msg = format!("{} dari {} file gagal diupload ({})", final_failed_f, final_tot_f, detail);
            Self::emit_progress(
                &app, &transfer_id, &session_id,
                &format!("📁 {} ({}/{} gagal)", folder_name, final_failed_f, final_tot_f),
                &target_remote_root, Some(local_folder), "upload",
                final_xfer_b, final_tot_b, 0.0, "error", Some(err_msg.clone()),
            );
            return Err(err_msg);
        }

        Self::emit_progress(
            &app, &transfer_id, &session_id,
            &format!("📁 {} ({} file)", folder_name, final_done_f),
            &target_remote_root, Some(local_folder), "upload",
            final_xfer_b.max(final_tot_b), final_tot_b.max(final_xfer_b),
            0.0, "completed", None,
        );

        Ok(())
    }

    /// Download a whole remote folder recursively to local machine (tar fast-path + pipelined SFTP fallback)
    pub async fn download_folder_recursive(
        &self,
        app: AppHandle,
        session_id: String,
        transfer_id: String,
        remote_folder: String,
        local_parent_dir: String,
        concurrency: Option<usize>,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        let folder_notify = Arc::new(tokio::sync::Notify::new());
        self.active_transfers
            .lock()
            .insert(transfer_id.clone(), cancel_flag.clone());
        self.folder_notifiers
            .lock()
            .insert(transfer_id.clone(), folder_notify.clone());
        let _guard = TransferGuard::new(
            self.active_transfers.clone(),
            Some(self.folder_notifiers.clone()),
            transfer_id.clone(),
        );

        let sftp = self.get_or_init_sftp(&session_id).await?;
        let _ = concurrency;
        let global_notify = self.cancel_notify.clone();

        let remote_folder_norm = if remote_folder == "/" {
            "/".to_string()
        } else {
            remote_folder.trim_end_matches('/').to_string()
        };
        let folder_name = remote_folder_norm
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("folder")
            .to_string();

        let local_root = std::path::PathBuf::from(&local_parent_dir).join(&folder_name);
        tokio::fs::create_dir_all(&local_parent_dir)
            .await
            .map_err(|e| format!("Failed to create local parent directory: {}", e))?;

        // Fast-path: single-stream tar download when both sides support `tar`
        if let Ok(true) = self
            .try_tar_download_folder(
                &app,
                &session_id,
                &transfer_id,
                &remote_folder_norm,
                &local_parent_dir,
                &folder_name,
                &local_root.to_string_lossy(),
                &cancel_flag,
                &folder_notify,
                &global_notify,
                start_epoch,
            )
            .await
        {
            return Ok(());
        } else if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            return Err("Transfer cancelled by user".into());
        }

        tokio::fs::create_dir_all(&local_root)
            .await
            .map_err(|e| format!("Failed to create local directory: {}", e))?;

        let local_dirs = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<std::path::PathBuf>::new()));
        local_dirs.lock().unwrap().insert(local_root.clone());
        let visited_remote_dirs = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<String>::new()));
        visited_remote_dirs.lock().unwrap().insert(remote_folder_norm.clone());

        let total_files = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicU64::new(0));
        let failed_files = Arc::new(AtomicU64::new(0));
        let last_error = Arc::new(Mutex::new(None::<String>));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let transferred_bytes = Arc::new(AtomicU64::new(0));
        let scan_finished = Arc::new(AtomicBool::new(false));

        Self::emit_progress(
            &app, &transfer_id, &session_id,
            &format!("📁 {} (Memindai...)", folder_name),
            &remote_folder, Some(local_parent_dir.clone()), "download",
            0, 0, 0.0, "transferring", None,
        );

        let ticker_app = app.clone();
        let ticker_tid = transfer_id.clone();
        let ticker_session_id = session_id.clone();
        let ticker_folder_name = folder_name.clone();
        let ticker_remote_folder = remote_folder.clone();
        let ticker_local_parent = local_parent_dir.clone();
        let ticker_total_files = total_files.clone();
        let ticker_done_files = done_files.clone();
        let ticker_total_bytes = total_bytes.clone();
        let ticker_transferred_bytes = transferred_bytes.clone();
        let ticker_scan_finished = scan_finished.clone();
        let ticker_cancel = cancel_flag.clone();
        let ticker_stop = Arc::new(tokio::sync::Notify::new());
        let ticker_stop_clone = ticker_stop.clone();

        let progress_ticker = tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_millis(250));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            let mut meter = SpeedMeter::new(0);

            loop {
                tokio::select! {
                    _ = ticker_stop_clone.notified() => break,
                    _ = interval.tick() => {
                        if ticker_cancel.load(Ordering::SeqCst) {
                            break;
                        }
                        let tot_f = ticker_total_files.load(Ordering::Relaxed);
                        let done_f = ticker_done_files.load(Ordering::Relaxed);
                        let tot_b = ticker_total_bytes.load(Ordering::Relaxed);
                        let xfer_b = ticker_transferred_bytes.load(Ordering::Relaxed);
                        let scan_done = ticker_scan_finished.load(Ordering::Relaxed);
                        let current_speed = meter.sample(xfer_b);

                        let label = if scan_done {
                            format!("📁 {} ({}/{} file)", ticker_folder_name, done_f, tot_f)
                        } else if tot_f > 0 {
                            format!("📁 {} ({}/{} file...)", ticker_folder_name, done_f, tot_f)
                        } else {
                            format!("📁 {} (Memindai...)", ticker_folder_name)
                        };

                        Self::emit_progress(
                            &ticker_app, &ticker_tid, &ticker_session_id, &label,
                            &ticker_remote_folder, Some(ticker_local_parent.clone()),
                            "download", xfer_b, tot_b, current_speed, "transferring", None,
                        );
                    }
                }
            }
        });

        let session_gate = self.get_session_gate(&session_id);
        let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, String, String)>(500);

        let scanner_sftp = sftp.clone();
        let scanner_remote_folder = remote_folder_norm.clone();
        let scanner_local_root = local_root.clone();
        let scanner_local_dirs = local_dirs.clone();
        let scanner_visited_remote_dirs = visited_remote_dirs.clone();
        let cancel_flag_scan = cancel_flag.clone();
        let folder_notify_scan = folder_notify.clone();
        let global_notify_scan = self.cancel_notify.clone();
        let epoch_scan = self.cancel_epoch.clone();
        let total_files_scan = total_files.clone();
        let total_bytes_scan = total_bytes.clone();
        let scan_finished_task = scan_finished.clone();

        let scan_semaphore = Arc::new(tokio::sync::Semaphore::new(5));
        let (dir_tx, mut dir_rx) = tokio::sync::mpsc::unbounded_channel::<(String, usize)>();
        let active_dirs = Arc::new(AtomicUsize::new(1));
        let file_idx = Arc::new(AtomicUsize::new(0));
        let done_notify = Arc::new(tokio::sync::Notify::new());

        if let Ok(Ok(canon)) = tokio::time::timeout(std::time::Duration::from_secs(5), scanner_sftp.canonicalize(&scanner_remote_folder)).await {
            scanner_visited_remote_dirs.lock().unwrap().insert(canon);
        }

        let _ = dir_tx.send((scanner_remote_folder.clone(), 0));

        let scan_handle = tokio::spawn(async move {
            let mut scan_join_set = tokio::task::JoinSet::new();

            loop {
                if cancel_flag_scan.load(Ordering::SeqCst) || epoch_scan.load(Ordering::SeqCst) != start_epoch {
                    scan_join_set.abort_all();
                    break;
                }

                tokio::select! {
                    _ = folder_notify_scan.notified() => {
                        scan_join_set.abort_all();
                        break;
                    }
                    _ = global_notify_scan.notified() => {
                        scan_join_set.abort_all();
                        break;
                    }
                    _ = done_notify.notified() => {
                        break;
                    }
                    dir_opt = dir_rx.recv() => {
                        match dir_opt {
                            Some((current_remote_dir, depth)) => {
                                if depth > 64 {
                                    if active_dirs.fetch_sub(1, Ordering::SeqCst) == 1 {
                                        done_notify.notify_one();
                                    }
                                    continue;
                                }
                                if cancel_flag_scan.load(Ordering::SeqCst) || epoch_scan.load(Ordering::SeqCst) != start_epoch {
                                    scan_join_set.abort_all();
                                    break;
                                }

                                let permit = match scan_semaphore.clone().acquire_owned().await {
                                    Ok(p) => p,
                                    Err(_) => break,
                                };

                                let sftp_c = scanner_sftp.clone();
                                let remote_folder_c = scanner_remote_folder.clone();
                                let local_root_c = scanner_local_root.clone();
                                let local_dirs_c = scanner_local_dirs.clone();
                                let visited_remote_dirs_c = scanner_visited_remote_dirs.clone();
                                let dir_tx_c = dir_tx.clone();
                                let tx_c = tx.clone();
                                let active_dirs_c = active_dirs.clone();
                                let file_idx_c = file_idx.clone();
                                let done_notify_c = done_notify.clone();
                                let cancel_task = cancel_flag_scan.clone();
                                let epoch_task = epoch_scan.clone();
                                let total_files_task = total_files_scan.clone();
                                let total_bytes_task = total_bytes_scan.clone();

                                while scan_join_set.try_join_next().is_some() {}
                                scan_join_set.spawn(async move {
                                    let _permit = permit;
                                    if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                        if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                            done_notify_c.notify_one();
                                        }
                                        return;
                                    }

                                    let list = match tokio::time::timeout(std::time::Duration::from_secs(30), sftp_c.read_dir(&current_remote_dir)).await {
                                        Ok(Ok(l)) => l,
                                        _ => {
                                            if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                                done_notify_c.notify_one();
                                            }
                                            return;
                                        }
                                    };

                                    for entry in list {
                                        if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                            break;
                                        }
                                        let name = entry.file_name();
                                        if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
                                            continue;
                                        }
                                        let full_remote = format!("{}/{}", current_remote_dir.trim_end_matches('/'), name);
                                        let rel = full_remote
                                            .strip_prefix(&remote_folder_c)
                                            .unwrap_or(&full_remote)
                                            .trim_start_matches('/');
                                        let mut safe_rel_parts = Vec::new();
                                        let mut unsafe_path = false;
                                        for seg in rel.split('/') {
                                            if seg.is_empty() || seg == "." {
                                                continue;
                                            }
                                            if seg == ".." || seg.contains('\\') || seg.contains(':') {
                                                unsafe_path = true;
                                                break;
                                            }
                                            safe_rel_parts.push(seg);
                                        }
                                        if unsafe_path || safe_rel_parts.is_empty() {
                                            continue;
                                        }
                                        let mut joined_rel = local_root_c.clone();
                                        for seg in safe_rel_parts {
                                            joined_rel.push(seg);
                                        }

                                        let mut is_dir = entry.file_type().is_dir();
                                        let is_symlink = entry.file_type().is_symlink();
                                        if !is_dir && is_symlink {
                                            if let Ok(meta) = sftp_c.metadata(&full_remote).await {
                                                if meta.is_dir() {
                                                    is_dir = true;
                                                }
                                            }
                                        }

                                        if is_dir {
                                            let visit_key = if is_symlink {
                                                match tokio::time::timeout(std::time::Duration::from_secs(5), sftp_c.canonicalize(&full_remote)).await {
                                                    Ok(Ok(c)) => c,
                                                    _ => continue,
                                                }
                                            } else {
                                                full_remote.clone()
                                            };
                                            let is_new_remote = {
                                                let mut vr = visited_remote_dirs_c.lock().unwrap();
                                                if !vr.insert(visit_key.clone()) {
                                                    false
                                                } else if is_symlink && visit_key != full_remote {
                                                    vr.insert(full_remote.clone())
                                                } else {
                                                    true
                                                }
                                            };
                                            if !is_new_remote {
                                                continue;
                                            }

                                            let local_sub = joined_rel;
                                            let is_new = {
                                                let mut ld = local_dirs_c.lock().unwrap();
                                                ld.insert(local_sub.clone())
                                            };
                                            if is_new {
                                                let _ = tokio::fs::create_dir_all(&local_sub).await;
                                            }
                                            active_dirs_c.fetch_add(1, Ordering::SeqCst);
                                            let _ = dir_tx_c.send((full_remote, depth + 1));
                                        } else {
                                            let size = entry.metadata().size.unwrap_or(0);
                                            total_files_task.fetch_add(1, Ordering::Relaxed);
                                            total_bytes_task.fetch_add(size, Ordering::Relaxed);
                                            let local_dest_str = joined_rel.to_string_lossy().to_string();
                                            let idx = file_idx_c.fetch_add(1, Ordering::Relaxed);
                                            let file_transfer_id = format!("tx_{}_{}_{}", chrono::Utc::now().timestamp_millis(), idx, name.replace('/', "_"));

                                            if tx_c.send((full_remote, local_dest_str, file_transfer_id)).await.is_err() {
                                                if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                                    done_notify_c.notify_one();
                                                }
                                                return;
                                            }
                                        }
                                    }

                                    if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                        done_notify_c.notify_one();
                                    }
                                });
                            }
                            None => break,
                        }
                    }
                }
            }

            while let Some(_) = scan_join_set.join_next().await {}
            scan_finished_task.store(true, Ordering::SeqCst);
        });

        let mut join_set = tokio::task::JoinSet::new();

        loop {
            while join_set.try_join_next().is_some() {}
            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                ticker_stop.notify_one();
                progress_ticker.abort();
                scan_handle.abort();
                Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                return Err("Transfer cancelled by user".into());
            }

            tokio::select! {
                _ = folder_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                    return Err("Transfer cancelled by user".into());
                }
                _ = global_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                    return Err("Transfer cancelled by user".into());
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Some((remote_path, local_dest, file_transfer_id)) => {
                            let is_canc = || cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch;
                            let Some(permit) = session_gate.acquire_cancellable(is_canc, &folder_notify, &global_notify).await else {
                                ticker_stop.notify_one();
                                progress_ticker.abort();
                                scan_handle.abort();
                                Self::cancel_and_drain_workers(&cancel_flag, &mut join_set).await;
                                return Err("Transfer cancelled by user".into());
                            };

                            let this = self.clone();
                            let app_c = app.clone();
                            let sess_c = session_id.clone();
                            let cancel_c = cancel_flag.clone();
                            let epoch_c = start_epoch;
                            let done_files_c = done_files.clone();
                            let failed_files_c = failed_files.clone();
                            let last_error_c = last_error.clone();
                            let transferred_bytes_c = transferred_bytes.clone();

                            join_set.spawn(async move {
                                let _permit = permit;
                                if cancel_c.load(Ordering::SeqCst) || this.cancel_epoch.load(Ordering::SeqCst) != epoch_c {
                                    return;
                                }
                                match this.download_file_stream(
                                    app_c,
                                    sess_c,
                                    file_transfer_id,
                                    remote_path,
                                    local_dest,
                                    None,
                                    Some(cancel_c),
                                    Some(transferred_bytes_c),
                                    true,
                                ).await {
                                    Ok(()) => {
                                        done_files_c.fetch_add(1, Ordering::Relaxed);
                                    }
                                    Err(e) => {
                                        if !e.contains("cancelled by user") {
                                            failed_files_c.fetch_add(1, Ordering::Relaxed);
                                            *last_error_c.lock() = Some(e);
                                        }
                                    }
                                }
                            });
                        }
                        None => break,
                    }
                }
            }
        }

        let _ = scan_handle.await;
        while let Some(_) = join_set.join_next().await {}
        ticker_stop.notify_one();
        let _ = progress_ticker.await;

        let final_done_f = done_files.load(Ordering::Relaxed);
        let final_failed_f = failed_files.load(Ordering::Relaxed);
        let final_tot_f = total_files.load(Ordering::Relaxed);
        let final_tot_b = total_bytes.load(Ordering::Relaxed);
        let final_xfer_b = transferred_bytes.load(Ordering::Relaxed);

        if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            Self::emit_progress(
                &app, &transfer_id, &session_id,
                &format!("📁 {} (Dibatalkan)", folder_name),
                &remote_folder, Some(local_root.to_string_lossy().to_string()),
                "download", final_xfer_b, final_tot_b, 0.0, "cancelled",
                Some("Transfer cancelled by user".into()),
            );
            return Err("Transfer cancelled by user".into());
        }

        if final_failed_f > 0 {
            let detail = last_error.lock().clone().unwrap_or_default();
            let err_msg = format!("{} dari {} file gagal didownload ({})", final_failed_f, final_tot_f, detail);
            Self::emit_progress(
                &app, &transfer_id, &session_id,
                &format!("📁 {} ({}/{} gagal)", folder_name, final_failed_f, final_tot_f),
                &remote_folder, Some(local_root.to_string_lossy().to_string()),
                "download", final_xfer_b, final_tot_b, 0.0, "error", Some(err_msg.clone()),
            );
            return Err(err_msg);
        }

        Self::emit_progress(
            &app, &transfer_id, &session_id,
            &format!("📁 {} ({} file)", folder_name, final_done_f),
            &remote_folder, Some(local_root.to_string_lossy().to_string()),
            "download", final_xfer_b.max(final_tot_b), final_tot_b.max(final_xfer_b),
            0.0, "completed", None,
        );

        Ok(())
    }

    pub fn has_active_session(&self, session_id: &str) -> bool {
        let handle_opt = {
            let sessions = self.sessions.lock();
            sessions.get(session_id).map(|s| s.session_handle.clone())
        };
        match handle_opt {
            Some(handle_arc) => match handle_arc.try_lock() {
                Ok(handle) => !handle.is_closed(),
                // Lock busy with an active command/channel open means session entry is still present
                Err(_) => true,
            },
            None => false,
        }
    }

    pub fn close(&self, session_id: &str) {
        self.sessions.lock().remove(session_id);
        self.metrics_cache.lock().remove(session_id);
        // Cancel any in-flight raw-binary upload streams and active transfers for this session
        {
            let upload_streams = self.active_upload_streams.lock();
            for stream in upload_streams.values() {
                if stream.session_id == session_id {
                    stream.cancel_flag.store(true, Ordering::SeqCst);
                }
            }
        }
        {
            self.cancel_notify.notify_waiters();
            let notifiers = self.folder_notifiers.lock();
            for n in notifiers.values() {
                n.notify_waiters();
            }
        }
        // Reap any live log streams for this session so no `tail -f` is left
        // running on the remote host after the user closes the tab.
        let mut streams = self.log_streams.lock();
        let ids: Vec<String> = streams
            .iter()
            .filter(|(_, s)| s.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if let Some(s) = streams.remove(&id) {
                s.cancel.store(true, Ordering::SeqCst);
                s.cancel_notify.notify_waiters();
            }
        }

        // Close any active port forwarding tunnels for this session
        let mut tunnels = self.active_tunnels.lock();
        let tunnel_ids: Vec<String> = tunnels
            .iter()
            .filter(|(_, (info, _, _))| info.session_id == session_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in tunnel_ids {
            if let Some((_, cancel, notify)) = tunnels.remove(&id) {
                cancel.store(true, Ordering::SeqCst);
                notify.notify_waiters();
            }
        }
    }
}

#[cfg(test)]
mod jump_hop_tests {
    use super::*;

    fn mk_hop(host: &str, port: u16, user: &str) -> JumpHop {
        JumpHop {
            host: host.into(),
            port,
            username: user.into(),
            password: None,
            private_key: None,
            passphrase: None,
        }
    }

    #[test]
    fn test_validate_jump_hops_limits() {
        assert!(validate_jump_hops(&[]).is_ok());
        assert!(validate_jump_hops(&[mk_hop("b1", 22, "root")]).is_ok());
        assert!(validate_jump_hops(&[
            mk_hop("b1", 22, "root"),
            mk_hop("b2", 22, "root"),
            mk_hop("b3", 22, "root"),
        ])
        .is_ok());
        assert!(validate_jump_hops(&[
            mk_hop("b1", 22, "root"),
            mk_hop("b2", 22, "root"),
            mk_hop("b3", 22, "root"),
            mk_hop("b4", 22, "root"),
        ])
        .is_err());
        assert!(validate_jump_hops(&[mk_hop("", 22, "root")]).is_err());
        assert!(validate_jump_hops(&[mk_hop("b1", 0, "root")]).is_err());
        assert!(validate_jump_hops(&[mk_hop("b1", 22, "")]).is_err());
    }
}
