use async_trait::async_trait;
use parking_lot::Mutex;
use russh::client::{self, Handler};
use russh::ChannelMsg;
use russh_keys::key::KeyPair;
use russh_sftp::client::SftpSession;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, Mutex as TokioMutex};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use base64::Engine;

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
    std::fs::create_dir_all(dst_ref).map_err(|e| format!("Failed to create directory: {}", e))?;
    let dst_canon = std::fs::canonicalize(dst_ref).unwrap_or_else(|_| dst_ref.to_path_buf());
    if dst_canon == src_canon || dst_canon.starts_with(&src_canon) {
        return Err("Cannot copy a directory into itself".to_string());
    }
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
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_percent: f32,
    pub swap_used_mb: u64,
    pub swap_total_mb: u64,
    pub swap_percent: f32,
    pub disk_used: String,
    pub disk_total: String,
    pub disk_percent: f32,
    pub uptime: String,
    pub load_avg: String,
    pub cpu_cores: u32,
    pub top_processes: Vec<ProcessItem>,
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
pub struct ClientHandler;

#[async_trait]
impl Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &russh_keys::key::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

pub struct ActiveSession {
    pub conn_id: u64,
    pub session_id: String,
    pub input_tx: mpsc::UnboundedSender<Vec<u8>>,
    pub resize_tx: mpsc::UnboundedSender<(u32, u32)>,
    pub session_handle: Arc<TokioMutex<client::Handle<ClientHandler>>>,
    pub sftp: Option<Arc<SftpSession>>,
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
    pub concurrency: Arc<AtomicUsize>,
    active_semaphores: Arc<Mutex<HashMap<u64, (usize, Arc<tokio::sync::Semaphore>)>>>,
    next_semaphore_id: Arc<AtomicU64>,
    next_conn_id: Arc<AtomicU64>,
    pub cancel_epoch: Arc<AtomicU64>,
    pub cancel_notify: Arc<tokio::sync::Notify>,
    pub folder_notifiers: Arc<Mutex<HashMap<String, Arc<tokio::sync::Notify>>>>,
    /// Live `tail -f` channels owned by this manager.
    /// The remote process is NOT detached: it runs directly on the channel, so the
    /// server tears it down via SIGHUP/EOF as soon as we drop the channel.
    log_streams: Arc<Mutex<HashMap<String, LogStream>>>,
    active_tunnels: Arc<Mutex<HashMap<String, (ActiveTunnelInfo, Arc<AtomicBool>, Arc<tokio::sync::Notify>)>>>,
    app_handle: Arc<Mutex<Option<tauri::AppHandle>>>,
}

impl SshManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            active_transfers: Arc::new(Mutex::new(HashMap::new())),
            concurrency: Arc::new(AtomicUsize::new(10)),
            active_semaphores: Arc::new(Mutex::new(HashMap::new())),
            next_semaphore_id: Arc::new(AtomicU64::new(1)),
            next_conn_id: Arc::new(AtomicU64::new(1)),
            cancel_epoch: Arc::new(AtomicU64::new(0)),
            cancel_notify: Arc::new(tokio::sync::Notify::new()),
            folder_notifiers: Arc::new(Mutex::new(HashMap::new())),
            log_streams: Arc::new(Mutex::new(HashMap::new())),
            active_tunnels: Arc::new(Mutex::new(HashMap::new())),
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
            let decrypted = if let Some(pass) = passphrase {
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
    ) -> Result<(), String> {
        let mut ssh_config = client::Config::default();
        ssh_config.keepalive_interval = Some(std::time::Duration::from_secs(15));
        ssh_config.keepalive_max = 4;
        ssh_config.inactivity_timeout = Some(std::time::Duration::from_secs(3600));
        let config = Arc::new(ssh_config);
        let sh = ClientHandler;

        let addr = format!("{}:{}", host, port);
        let mut session = client::connect(config, addr, sh)
            .await
            .map_err(|e| format!("Connection error: {}", e))?;

        let mut auth_ok = false;
        if let Some(pk_data) = private_key {
            let key_pair = Self::parse_private_key(&pk_data, passphrase.as_deref())?;
            auth_ok = session
                .authenticate_publickey(username.clone(), Arc::new(key_pair))
                .await
                .map_err(|e| format!("SSH Key Auth Error: {}", e))?;
        } else if let Some(ref pass) = password {
            auth_ok = session
                .authenticate_password(username.clone(), pass.clone())
                .await
                .map_err(|e| format!("Password auth error: {}", e))?;
        }

        if !auth_ok {
            return Err("Authentication failed: invalid credentials or key not accepted".into());
        }

        // Try early open SFTP channel
        let mut sftp_client_opt = None;
        let is_sudo = sftp_sudo.unwrap_or(false);
        if let Ok(sftp_channel) = session.channel_open_session().await {
            let req_ok = if is_sudo {
                let cmd = sftp_sudo_command.as_deref().unwrap_or(Self::DEFAULT_SUDO_SFTP_CMD);
                sftp_channel.exec(true, cmd).await.is_ok()
            } else {
                sftp_channel.request_subsystem(true, "sftp").await.is_ok()
            };

            if req_ok {
                if let Ok(sftp) = SftpSession::new(sftp_channel.into_stream()).await {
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
            sftp: sftp_client_opt,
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

        Ok(())
    }

    /// Execute a quick command in a dedicated session channel and collect output (with 10-minute / 600s timeout)
    pub async fn exec_command(&self, session_id: &str, command: &str) -> Result<String, String> {
        let handle_opt = {
            let sessions = self.sessions.lock();
            sessions.get(session_id).map(|s| s.session_handle.clone())
        };

        if let Some(handle_arc) = handle_opt {
            let command_str = command.to_string();
            let exec_fut = async move {
                let mut channel = {
                    let handle = handle_arc.lock().await;
                    let ch = handle
                        .channel_open_session()
                        .await
                        .map_err(|e| format!("Failed to open exec channel: {}", e))?;

                    ch.exec(true, command_str)
                        .await
                        .map_err(|e| format!("Failed to exec command: {}", e))?;
                    ch
                };

                let mut output = Vec::new();
                while let Some(msg) = channel.wait().await {
                    match msg {
                        ChannelMsg::Data { data } => {
                            output.extend_from_slice(&data);
                        }
                        ChannelMsg::ExtendedData { data, .. } => {
                            output.extend_from_slice(&data);
                        }
                        ChannelMsg::Eof | ChannelMsg::Close => break,
                        _ => {}
                    }
                }

                Ok(String::from_utf8_lossy(&output).to_string())
            };

            return match tokio::time::timeout(std::time::Duration::from_secs(600), exec_fut).await {
                Ok(res) => res,
                Err(_) => Err("Command timed out after 600s (10 menit)".into()),
            };
        }

        Err("Session not found".into())
    }

    /// Fix web file and folder permissions (directories -> 755, files -> 644)
    pub async fn fix_web_permissions(&self, session_id: &str, path: &str) -> Result<String, String> {
        let clean_path = if path.trim().is_empty() || path == "." { "." } else { path.trim() };
        let (is_sudo, password_opt) = {
            let sessions = self.sessions.lock();
            if let Some(s) = sessions.get(session_id) {
                (s.sftp_sudo, s.password.clone())
            } else {
                (false, None)
            }
        };

        let cmd = if is_sudo {
            format!(
                "sudo find \"{}\" -type d -exec chmod 755 {{}} + 2>/dev/null; sudo find \"{}\" -type f -exec chmod 644 {{}} + 2>/dev/null",
                clean_path, clean_path
            )
        } else if let Some(pass) = password_opt {
            let escaped_pass = pass.replace('\'', "'\\''");
            format!(
                "printf '%s\\n' '{}' | sudo -S -p '' find \"{}\" -type d -exec chmod 755 {{}} + 2>/dev/null; printf '%s\\n' '{}' | sudo -S -p '' find \"{}\" -type f -exec chmod 644 {{}} + 2>/dev/null",
                escaped_pass, clean_path, escaped_pass, clean_path
            )
        } else {
            format!(
                "sudo -n find \"{}\" -type d -exec chmod 755 {{}} + 2>/dev/null; sudo -n find \"{}\" -type f -exec chmod 644 {{}} + 2>/dev/null || find \"{}\" -type d -exec chmod 755 {{}} + 2>/dev/null; find \"{}\" -type f -exec chmod 644 {{}} + 2>/dev/null",
                clean_path, clean_path, clean_path, clean_path
            )
        };

        self.exec_command(session_id, &cmd).await
    }

    /// Fetch server CPU, RAM, Disk, and Uptime metrics
    pub async fn get_metrics(&self, session_id: &str) -> Result<ServerMetrics, String> {
        // Run compact multi-metric script
        let script = r#"
echo "---CPU---"
CPU_VAL=$(top -bn1 2>/dev/null | grep "Cpu(s)" | sed "s/.*, *\([0-9.]*\)%* id.*/\1/" | awk '{print 100 - $1}')
if [ -z "$CPU_VAL" ]; then
  CPU_VAL=$(awk '/^cpu / {usage=($2+$4)*100/($2+$4+$5); printf "%.1f", usage}' /proc/stat 2>/dev/null)
fi
echo "$CPU_VAL"
echo "---RAM---"
free -m 2>/dev/null | awk 'NR==2{printf "%s %s\n", $3,$2}'
echo "---DISK---"
(df -P -h / 2>/dev/null || df -h / 2>/dev/null) | awk 'NR==2{printf "%s %s %s\n", $3,$2,$5}'
echo "---UPTIME---"
uptime -p 2>/dev/null || uptime 2>/dev/null
echo "---LOAD---"
uptime 2>/dev/null | awk -F'load average:' '{print $2}'
"#;

        let output = self.exec_command(session_id, script).await?;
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

    /// Fetch full server metrics including Swap & Top 5 processes
    pub async fn get_metrics_full(&self, session_id: &str) -> Result<ServerMetricsFull, String> {
        let script = r#"
echo "---CPU---"
CPU_VAL=$(top -bn1 2>/dev/null | grep "Cpu(s)" | sed "s/.*, *\([0-9.]*\)%* id.*/\1/" | awk '{print 100 - $1}')
if [ -z "$CPU_VAL" ]; then
  CPU_VAL=$(awk '/^cpu / {usage=($2+$4)*100/($2+$4+$5); printf "%.1f", usage}' /proc/stat 2>/dev/null)
fi
echo "$CPU_VAL"
echo "---RAM---"
free -m 2>/dev/null | awk 'NR==2{printf "%s %s\n", $3,$2} NR==3{printf "%s %s\n", $3,$2}'
echo "---DISK---"
(df -P -h / 2>/dev/null || df -h / 2>/dev/null) | awk 'NR==2{printf "%s %s %s\n", $3,$2,$5}'
echo "---UPTIME---"
uptime -p 2>/dev/null || uptime 2>/dev/null
echo "---LOAD---"
uptime 2>/dev/null | awk -F'load average:' '{print $2}'
echo "---CORES---"
nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1
echo "---TOPPROC---"
ps -eo pid,user,%cpu,%mem,comm --sort=-%cpu 2>/dev/null | head -n 11 | tail -n 10
"#;

        let output = self.exec_command(session_id, script).await?;
        let mut metrics = ServerMetricsFull::default();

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
                        if metrics.ram_total_mb == 0 {
                            metrics.ram_used_mb = used;
                            metrics.ram_total_mb = total;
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
                "---CORES---" => {
                    metrics.cpu_cores = trimmed.parse::<u32>().unwrap_or(1).max(1);
                }
                "---TOPPROC---" => {
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.len() >= 5 {
                        let pid = parts[0].to_string();
                        let user = parts[1].to_string();
                        let cpu = parts[2].parse::<f32>().unwrap_or(0.0);
                        let mem = parts[3].parse::<f32>().unwrap_or(0.0);
                        let command = parts[4..].join(" ");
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

        Ok(metrics)
    }

    /// Enumerate running applications from the three log-capable runtimes.
    /// Each source is probed independently so a missing tool never aborts the scan.
    pub async fn list_running_apps(&self, session_id: &str) -> Result<String, String> {
        // An SSH exec channel does not source .bashrc/.profile, so PATH is minimal
        // (`/usr/bin:/bin`). PM2 is usually installed outside that (npm global, nvm),
        // so `command -v pm2` alone would miss it entirely.
        let script = r#"
export PATH="$HOME/.nvm/versions/node/$(ls -1 "$HOME/.nvm/versions/node" 2>/dev/null | tail -1)/bin:$HOME/.npm-global/bin:$HOME/.local/bin:/usr/local/bin:/usr/bin:/bin:/snap/bin:$PATH"
PM2=""
for c in "$(command -v pm2 2>/dev/null)" \
         "$HOME/.npm-global/bin/pm2" \
         "$(npm prefix -g 2>/dev/null)/bin/pm2" \
         "/usr/local/bin/pm2" \
         "/usr/bin/pm2" \
         "$HOME/.nvm/versions/node/$(ls -1 "$HOME/.nvm/versions/node" 2>/dev/null | tail -1)/bin/pm2"; do
  if [ -n "$c" ] && [ -x "$c" ]; then PM2="$c"; break; fi
done
echo "---PM2FOUND---"
if [ -n "$PM2" ]; then echo "yes"; else echo "no"; fi
echo "---END---"
echo "---PM2---"
if [ -n "$PM2" ]; then "$PM2" jlist 2>/dev/null || echo "[]"; else echo "[]"; fi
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

        let stream_id = format!("log_{}_{}", session_id, chrono::Local::now().timestamp_millis());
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

        let bind_addr = format!("{}:{}", local_host, local_port);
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

    /// Get active SFTP session or lazily initialize one
    async fn get_or_init_sftp(&self, session_id: &str) -> Result<Arc<SftpSession>, String> {
        let (existing_sftp, handle_opt, is_sudo, sudo_cmd) = {
            let sessions = self.sessions.lock();
            match sessions.get(session_id) {
                Some(s) => (
                    s.sftp.clone(),
                    Some(s.session_handle.clone()),
                    s.sftp_sudo,
                    s.sftp_sudo_command.clone(),
                ),
                None => (None, None, false, None),
            }
        };

        if let Some(sftp) = existing_sftp {
            return Ok(sftp);
        }

        if let Some(handle_arc) = handle_opt {
            let handle = handle_arc.lock().await;
            let sftp_channel = handle
                .channel_open_session()
                .await
                .map_err(|e| format!("Failed to open SFTP session channel: {}", e))?;

            if is_sudo {
                let cmd = sudo_cmd.as_deref().unwrap_or(Self::DEFAULT_SUDO_SFTP_CMD);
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

            let sftp = SftpSession::new(sftp_channel.into_stream())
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

        let handle = handle_arc.lock().await;
        let sftp_channel = handle
            .channel_open_session()
            .await
            .map_err(|e| format!("Failed to open new SFTP channel: {}", e))?;

        if enable {
            let default_cmd = if let Some(pass) = &pass_opt {
                let escaped_pass = pass.replace('\'', "'\\''");
                format!(
                    "printf '%s\\n' '{}' | sudo -S -p '' sh -c 'for p in /usr/libexec/openssh/sftp-server /usr/lib/openssh/sftp-server /usr/lib/ssh/sftp-server /usr/libexec/sftp-server; do [ -x \"$p\" ] && exec \"$p\"; done; exec sftp-server'",
                    escaped_pass
                )
            } else {
                Self::DEFAULT_SUDO_SFTP_CMD.to_string()
            };

            let cmd = match &custom_command {
                Some(c) if !c.trim().is_empty() => c.as_str(),
                _ => default_cmd.as_str(),
            };
            sftp_channel
                .exec(true, cmd)
                .await
                .map_err(|e| format!("Failed to execute sudo SFTP command on remote server: {}", e))?;
        } else {
            sftp_channel
                .request_subsystem(true, "sftp")
                .await
                .map_err(|e| format!("Failed to request standard SFTP subsystem: {}", e))?;
        }

        let sftp = SftpSession::new(sftp_channel.into_stream())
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
        let mut file = sftp.open(path).await.map_err(|e| format!("Failed to open remote file: {}", e))?;
        let mut content = Vec::new();
        file.read_to_end(&mut content).await.map_err(|e| format!("Failed to read file: {}", e))?;
        let _ = file.shutdown().await;
        Ok(base64::engine::general_purpose::STANDARD.encode(&content))
    }

    pub async fn upload_binary(&self, session_id: &str, path: &str, base64_data: &str) -> Result<(), String> {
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

        let _ = sftp.set_metadata(path, russh_sftp::protocol::FileAttributes {
            permissions: Some(0o644),
            ..Default::default()
        }).await;

        Ok(())
    }

    pub async fn delete_path(&self, session_id: &str, path: &str, is_dir: bool) -> Result<(), String> {
        let sftp = self.get_or_init_sftp(session_id).await?;
        if is_dir {
            if let Err(e) = sftp.remove_dir(path).await {
                // If directory is not empty or fails via standard SFTP rmdir, fallback to shell rm -rf
                let is_sudo = self.sftp_get_sudo_status(session_id);
                let sudo_pfx = if is_sudo { "sudo " } else { "" };
                let cmd = format!("{}rm -rf \"{}\"", sudo_pfx, path);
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
                let cmd = format!("{}rm -f \"{}\"", sudo_pfx, path);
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

            // Abaikan direktori root sistem yang pasti sudah ada & biasanya restricted
            if current == "/home" || current == "/var" || current == "/usr" || current == "/etc" || current == "/root" || current == "/opt" || current == "/srv" {
                continue;
            }

            // Jika direktori sudah ada, tidak perlu panggil create_dir
            if sftp.metadata(&current).await.is_ok() {
                continue;
            }

            // Attempt to create directory, ignore error if already exists
            let _ = sftp.create_dir(&current).await;
        }

        Ok(())
    }

    /// Robustly ensure a remote directory exists, using SFTP create_dir with fallback to SSH mkdir -p (or sudo mkdir -p)
    pub async fn ensure_dir_exists(&self, session_id: &str, sftp: &SftpSession, path: &str) -> Result<(), String> {
        let clean_raw = path.replace('\\', "/");
        let clean = clean_raw.trim_end_matches('/');
        if clean.is_empty() || clean == "." || clean == "/" {
            return Ok(());
        }

        // 1. Cek dulu apakah direktori sudah ada!
        if tokio::time::timeout(std::time::Duration::from_secs(5), sftp.metadata(clean)).await.map_or(false, |r| r.is_ok()) {
            return Ok(());
        }

        // 2. Coba lewat standar SFTP mkdir_p
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), Self::mkdir_p_recursive(sftp, clean)).await;

        // Cek apakah sudah ada setelah SFTP mkdir_p
        if tokio::time::timeout(std::time::Duration::from_secs(5), sftp.metadata(clean)).await.map_or(false, |r| r.is_ok()) {
            return Ok(());
        }

        // 3. Fallback SSH shell commands (dengan timeout singkat 5s agar tidak deadlock)
        let password_opt = {
            let sessions = self.sessions.lock();
            sessions.get(session_id).and_then(|s| s.password.clone())
        };

        // A. Coba shell mkdir -p standar
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), self.exec_command(session_id, &format!("mkdir -p \"{}\"", clean))).await;
        if tokio::time::timeout(std::time::Duration::from_secs(3), sftp.metadata(clean)).await.map_or(false, |r| r.is_ok()) {
            return Ok(());
        }

        // B. Coba sudo -n (tanpa password) jika server mengizinkan NOPASSWD sudo + chmod 777 agar SFTP non-root bisa menulis
        let sudo_cmd = format!("sudo -n mkdir -p \"{}\" && sudo -n chmod 777 \"{}\"", clean, clean);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), self.exec_command(session_id, &sudo_cmd)).await;
        if tokio::time::timeout(std::time::Duration::from_secs(3), sftp.metadata(clean)).await.map_or(false, |r| r.is_ok()) {
            return Ok(());
        }

        // C. Coba dengan password sesi jika tersedia
        if let Some(pass) = password_opt {
            let escaped_pass = pass.replace('\'', "'\\''");
            let pass_cmd = format!(
                "printf '%s\\n' '{}' | sudo -S -p '' mkdir -p \"{}\" && printf '%s\\n' '{}' | sudo -S -p '' chmod 777 \"{}\"",
                escaped_pass, clean, escaped_pass, clean
            );
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), self.exec_command(session_id, &pass_cmd)).await;
            if tokio::time::timeout(std::time::Duration::from_secs(3), sftp.metadata(clean)).await.map_or(false, |r| r.is_ok()) {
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
            let cmd = format!("{}mv \"{}\" \"{}\"", sudo_pfx, old_path, new_path);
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
        let cmd = format!("{}cp -a \"{}\" \"{}\"", sudo_pfx, path, new_path);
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
        crate::commands::log_msg("All active SFTP transfers have been cancelled.");
    }

    /// Stream download remote file directly to local file with real-time progress events and resume support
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
        {
            self.active_transfers.lock().insert(transfer_id.clone(), cancel_flag.clone());
        }

        if cancel_flag.load(Ordering::SeqCst)
            || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
            || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst))
        {
            self.active_transfers.lock().remove(&transfer_id);
            return Err("Transfer cancelled by user".into());
        }

        let sftp = match self.get_or_init_sftp(&session_id).await {
            Ok(s) => s,
            Err(e) => {
                let err_msg = format!("Failed to initialize SFTP: {}", e);
                crate::commands::log_msg(&err_msg);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: session_id.clone(),
                    file_name: "file".into(),
                    remote_path: remote_path.clone(),
                    local_path: Some(local_path.clone()),
                    direction: "download".into(),
                    bytes_transferred: 0,
                    total_bytes: 0,
                    percentage: 0.0,
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                self.active_transfers.lock().remove(&transfer_id);
                return Err(err_msg);
            }
        };

        let file_name = std::path::Path::new(&remote_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| remote_path.clone());

        let file_stat = match sftp.metadata(&remote_path).await {
            Ok(st) => st,
            Err(e) => {
                let err_msg = format!("Failed to stat remote file '{}': {}", remote_path, e);
                crate::commands::log_msg(&err_msg);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: remote_path.clone(),
                    local_path: Some(local_path.clone()),
                    direction: "download".into(),
                    bytes_transferred: 0,
                    total_bytes: 0,
                    percentage: 0.0,
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                self.active_transfers.lock().remove(&transfer_id);
                return Err(err_msg);
            }
        };
        let total_bytes = file_stat.size.unwrap_or(0);
        let initial_offset = resume_from.unwrap_or(0);

        // Emit transferring status immediately so it shows up in "⚡ Proses" tab (if top-level)
        if !is_child_of_folder {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: session_id.clone(),
                file_name: file_name.clone(),
                remote_path: remote_path.clone(),
                local_path: Some(local_path.clone()),
                direction: "download".into(),
                bytes_transferred: initial_offset,
                total_bytes,
                percentage: if total_bytes > 0 { (initial_offset as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                speed_bps: 0.0,
                status: "transferring".into(),
                error_message: None,
            });
        }

        let mut remote_file = match sftp.open(&remote_path).await {
            Ok(rf) => rf,
            Err(e) => {
                let err_str = e.to_string();
                if err_str.contains("handle limit reached") || err_str.contains("Limit exceeded") {
                    crate::commands::log_msg(&format!("Handle limit reached in download. Reconnecting SFTP for session '{}'...", session_id));
                    self.invalidate_sftp(&session_id);
                    if let Ok(new_sftp) = self.get_or_init_sftp(&session_id).await {
                        match new_sftp.open(&remote_path).await {
                            Ok(rf) => rf,
                            Err(e2) => {
                                let err_msg = format!("Failed to open remote file '{}': {}", remote_path, e2);
                                crate::commands::log_msg(&err_msg);
                                let _ = app.emit("sftp-progress", TransferProgress {
                                    transfer_id: transfer_id.clone(),
                                    session_id: session_id.clone(),
                                    file_name: file_name.clone(),
                                    remote_path: remote_path.clone(),
                                    local_path: Some(local_path.clone()),
                                    direction: "download".into(),
                                    bytes_transferred: 0,
                                    total_bytes,
                                    percentage: 0.0,
                                    speed_bps: 0.0,
                                    status: "error".into(),
                                    error_message: Some(err_msg.clone()),
                                });
                                self.active_transfers.lock().remove(&transfer_id);
                                return Err(err_msg);
                            }
                        }
                    } else {
                        let err_msg = format!("Failed to reconnect SFTP after handle limit: {}", e);
                        crate::commands::log_msg(&err_msg);
                        let _ = app.emit("sftp-progress", TransferProgress {
                            transfer_id: transfer_id.clone(),
                            session_id: session_id.clone(),
                            file_name: file_name.clone(),
                            remote_path: remote_path.clone(),
                            local_path: Some(local_path.clone()),
                            direction: "download".into(),
                            bytes_transferred: 0,
                            total_bytes,
                            percentage: 0.0,
                            speed_bps: 0.0,
                            status: "error".into(),
                            error_message: Some(err_msg.clone()),
                        });
                        self.active_transfers.lock().remove(&transfer_id);
                        return Err(err_msg);
                    }
                } else {
                    let err_msg = format!("Failed to open remote file '{}': {}", remote_path, e);
                    crate::commands::log_msg(&err_msg);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: remote_path.clone(),
                        local_path: Some(local_path.clone()),
                        direction: "download".into(),
                        bytes_transferred: 0,
                        total_bytes,
                        percentage: 0.0,
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            }
        };
        
        if let Some(parent) = std::path::Path::new(&local_path).parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }

        let initial_offset = resume_from.unwrap_or(0);
        let mut local_file = if initial_offset > 0 {
            let mut f = tokio::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .open(&local_path)
                .await
                .map_err(|e| format!("Failed to open local destination file for resume: {}", e))?;
            f.seek(std::io::SeekFrom::Start(initial_offset))
                .await
                .map_err(|e| format!("Failed to seek local file: {}", e))?;
            f
        } else {
            tokio::fs::File::create(&local_path)
                .await
                .map_err(|e| format!("Failed to create local destination file: {}", e))?
        };

        if initial_offset > 0 {
            remote_file
                .seek(std::io::SeekFrom::Start(initial_offset))
                .await
                .map_err(|e| format!("Failed to seek remote file: {}", e))?;
        }

        let mut buffer = vec![0u8; 64 * 1024]; // 64 KB chunk
        let mut transferred: u64 = initial_offset;
        let start_time = Instant::now();
        let mut last_emit = Instant::now();

        loop {
            let is_cancelled = cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
                || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst));
            if is_cancelled {
                // Hapus file lokal yang belum selesai agar tidak menjadi file korup di komputer lokal
                drop(local_file);
                let _ = tokio::fs::remove_file(&local_path).await;

                if !is_child_of_folder {
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: remote_path.clone(),
                        local_path: Some(local_path.clone()),
                        direction: "download".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "cancelled".into(),
                        error_message: Some("Transfer cancelled by user".into()),
                    });
                }
                self.active_transfers.lock().remove(&transfer_id);
                return Err("Transfer cancelled by user".into());
            }

            let n = match remote_file.read(&mut buffer).await {
                Ok(bytes_read) => bytes_read,
                Err(e) => {
                    let err_msg = format!("Error reading remote stream: {}", e);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: remote_path.clone(),
                        local_path: Some(local_path.clone()),
                        direction: "download".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            };

            if n == 0 {
                break;
            }

            if let Err(e) = local_file.write_all(&buffer[..n]).await {
                let err_msg = format!("Error writing to local file: {}", e);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: remote_path.clone(),
                    local_path: Some(local_path.clone()),
                    direction: "download".into(),
                    bytes_transferred: transferred,
                    total_bytes,
                    percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                self.active_transfers.lock().remove(&transfer_id);
                return Err(err_msg);
            }

            transferred += n as u64;
            if let Some(ref fx) = folder_transferred_bytes {
                fx.fetch_add(n as u64, Ordering::Relaxed);
            }

            // Emit progress event every 200ms or on completion
            if !is_child_of_folder && (last_emit.elapsed().as_millis() > 200 || transferred >= total_bytes) {
                let elapsed_secs = start_time.elapsed().as_secs_f64();
                let newly_transferred = transferred.saturating_sub(initial_offset);
                let speed_bps = if elapsed_secs > 0.0 { newly_transferred as f64 / elapsed_secs } else { 0.0 };
                let percentage = if total_bytes > 0 { ((transferred as f32 / total_bytes as f32) * 100.0).min(100.0) } else { 100.0 };

                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: remote_path.clone(),
                    local_path: Some(local_path.clone()),
                    direction: "download".into(),
                    bytes_transferred: transferred,
                    total_bytes,
                    percentage,
                    speed_bps,
                    status: if transferred >= total_bytes { "completed".into() } else { "transferring".into() },
                    error_message: None,
                });
                last_emit = Instant::now();
            }

            if total_bytes > 0 && transferred >= total_bytes {
                break;
            }
        }

        let _ = local_file.flush().await;
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), remote_file.shutdown()).await;
        self.active_transfers.lock().remove(&transfer_id);

        if !is_child_of_folder {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: session_id.clone(),
                file_name,
                remote_path,
                local_path: Some(local_path),
                direction: "download".into(),
                bytes_transferred: transferred,
                total_bytes,
                percentage: 100.0,
                speed_bps: 0.0,
                status: "completed".into(),
                error_message: None,
            });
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
            true, // single file upload sets web permissions
            None,
            None,
            false,
        ).await
    }

    pub async fn upload_file_stream_fast(
        &self,
        app: AppHandle,
        session_id: String,
        sftp_opt: Option<Arc<SftpSession>>,
        transfer_id: String,
        local_path: String,
        remote_path: String,
        resume_from: Option<u64>,
        known_dirs: Option<Arc<std::sync::Mutex<std::collections::HashSet<String>>>>,
        set_web_permissions: bool,
        parent_cancel: Option<Arc<AtomicBool>>,
        folder_transferred_bytes: Option<Arc<AtomicU64>>,
        is_child_of_folder: bool,
    ) -> Result<(), String> {
        let start_epoch = self.cancel_epoch.load(Ordering::SeqCst);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        {
            self.active_transfers.lock().insert(transfer_id.clone(), cancel_flag.clone());
        }

        if cancel_flag.load(Ordering::SeqCst)
            || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
            || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst))
        {
            self.active_transfers.lock().remove(&transfer_id);
            return Err("Transfer cancelled by user".into());
        }

        let mut local_file = match tokio::fs::File::open(&local_path).await {
            Ok(f) => f,
            Err(e) => {
                let err_msg = format!("Failed to open local file '{}': {}", local_path, e);
                crate::commands::log_msg(&err_msg);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: session_id.clone(),
                    file_name: "file".into(),
                    remote_path: remote_path.clone(),
                    local_path: Some(local_path.clone()),
                    direction: "upload".into(),
                    bytes_transferred: 0,
                    total_bytes: 0,
                    percentage: 0.0,
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                self.active_transfers.lock().remove(&transfer_id);
                return Err(err_msg);
            }
        };

        let meta = local_file.metadata().await.map_err(|e| format!("Failed to read local file metadata: {}", e))?;
        let total_bytes = meta.len();
        let file_name = std::path::Path::new(&local_path)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| local_path.clone());

        let initial_offset = resume_from.unwrap_or(0);

        // Emit transferring status immediately so it shows up in "⚡ Proses" tab (if top-level)
        if !is_child_of_folder {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: session_id.clone(),
                file_name: file_name.clone(),
                remote_path: remote_path.clone(),
                local_path: Some(local_path.clone()),
                direction: "upload".into(),
                bytes_transferred: initial_offset,
                total_bytes,
                percentage: if total_bytes > 0 { (initial_offset as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                speed_bps: 0.0,
                status: "transferring".into(),
                error_message: None,
            });
        }

        let sftp = match sftp_opt {
            Some(s) => s,
            None => match self.get_or_init_sftp(&session_id).await {
                Ok(s) => s,
                Err(e) => {
                    let err_msg = format!("Failed to initialize SFTP: {}", e);
                    crate::commands::log_msg(&err_msg);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: remote_path.clone(),
                        local_path: Some(local_path.clone()),
                        direction: "upload".into(),
                        bytes_transferred: 0,
                        total_bytes,
                        percentage: 0.0,
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            },
        };

        let parent_str = match remote_path.rfind('/') {
            Some(idx) if idx > 0 => remote_path[..idx].to_string(),
            Some(0) => "/".to_string(),
            _ => "".to_string(),
        };
        if !parent_str.is_empty() && parent_str != "." && parent_str != "/" {
            let is_known = if let Some(ref kd) = known_dirs {
                kd.lock().unwrap().contains(&parent_str)
            } else {
                false
            };
            if !is_known {
                let _ = self.ensure_dir_exists(&session_id, &sftp, &parent_str).await;
                if let Some(ref kd) = known_dirs {
                    kd.lock().unwrap().insert(parent_str);
                }
            }
        }

        let mut remote_file = if initial_offset > 0 {
            let mut rf = match sftp
                .open_with_flags(
                    &remote_path,
                    russh_sftp::protocol::OpenFlags::WRITE | russh_sftp::protocol::OpenFlags::CREATE,
                )
                .await {
                    Ok(f) => f,
                    Err(e) => {
                        let err_str = e.to_string();
                        if err_str.contains("handle limit reached") || err_str.contains("Limit exceeded") {
                            crate::commands::log_msg(&format!("Handle limit reached on upload resume. Reconnecting SFTP for session '{}'...", session_id));
                            self.invalidate_sftp(&session_id);
                            let new_sftp = self.get_or_init_sftp(&session_id).await.map_err(|e| format!("Failed to reinit SFTP: {}", e))?;
                            new_sftp.open_with_flags(
                                &remote_path,
                                russh_sftp::protocol::OpenFlags::WRITE | russh_sftp::protocol::OpenFlags::CREATE,
                            ).await.map_err(|e| format!("Failed to open remote file after reconnect: {}", e))?
                        } else {
                            let err_msg = format!("Failed to open remote file for resume: {}", e);
                            crate::commands::log_msg(&err_msg);
                            let _ = app.emit("sftp-progress", TransferProgress {
                                transfer_id: transfer_id.clone(),
                                session_id: session_id.clone(),
                                file_name: file_name.clone(),
                                remote_path: remote_path.clone(),
                                local_path: Some(local_path.clone()),
                                direction: "upload".into(),
                                bytes_transferred: 0,
                                total_bytes,
                                percentage: 0.0,
                                speed_bps: 0.0,
                                status: "error".into(),
                                error_message: Some(err_msg.clone()),
                            });
                            self.active_transfers.lock().remove(&transfer_id);
                            return Err(err_msg);
                        }
                    }
                };
            rf.seek(std::io::SeekFrom::Start(initial_offset))
                .await
                .map_err(|e| format!("Failed to seek remote file: {}", e))?;
            local_file
                .seek(std::io::SeekFrom::Start(initial_offset))
                .await
                .map_err(|e| format!("Failed to seek local file: {}", e))?;
            rf
        } else {
            match sftp.create(&remote_path).await {
                Ok(f) => f,
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("handle limit reached") || err_str.contains("Limit exceeded") {
                        crate::commands::log_msg(&format!("Handle limit reached on upload create. Reconnecting SFTP for session '{}'...", session_id));
                        self.invalidate_sftp(&session_id);
                        let new_sftp = self.get_or_init_sftp(&session_id).await.map_err(|e| format!("Failed to reinit SFTP: {}", e))?;
                        match new_sftp.create(&remote_path).await {
                            Ok(f) => f,
                            Err(e2) => {
                                let err_msg = format!("Failed to create destination remote file '{}': {}", remote_path, e2);
                                crate::commands::log_msg(&err_msg);
                                let _ = app.emit("sftp-progress", TransferProgress {
                                    transfer_id: transfer_id.clone(),
                                    session_id: session_id.clone(),
                                    file_name: file_name.clone(),
                                    remote_path: remote_path.clone(),
                                    local_path: Some(local_path.clone()),
                                    direction: "upload".into(),
                                    bytes_transferred: 0,
                                    total_bytes,
                                    percentage: 0.0,
                                    speed_bps: 0.0,
                                    status: "error".into(),
                                    error_message: Some(err_msg.clone()),
                                });
                                self.active_transfers.lock().remove(&transfer_id);
                                return Err(err_msg);
                            }
                        }
                    } else {
                        let err_msg = format!("Failed to create destination remote file '{}': {}", remote_path, e);
                        crate::commands::log_msg(&err_msg);
                        let _ = app.emit("sftp-progress", TransferProgress {
                            transfer_id: transfer_id.clone(),
                            session_id: session_id.clone(),
                            file_name: file_name.clone(),
                            remote_path: remote_path.clone(),
                            local_path: Some(local_path.clone()),
                            direction: "upload".into(),
                            bytes_transferred: 0,
                            total_bytes,
                            percentage: 0.0,
                            speed_bps: 0.0,
                            status: "error".into(),
                            error_message: Some(err_msg.clone()),
                        });
                        self.active_transfers.lock().remove(&transfer_id);
                        return Err(err_msg);
                    }
                }
            }
        };

        let mut buffer = vec![0u8; 64 * 1024]; // 64 KB chunk
        let mut transferred: u64 = initial_offset;
        let start_time = Instant::now();
        let mut last_emit = Instant::now();

        loop {
            let is_cancelled = cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
                || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst));
            if is_cancelled {
                // Hapus file remote yang belum selesai ditransfer agar tidak menjadi file korup di server
                let _ = remote_file.shutdown().await;
                let _ = sftp.remove_file(&remote_path).await;

                if !is_child_of_folder {
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: remote_path.clone(),
                        local_path: Some(local_path.clone()),
                        direction: "upload".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "cancelled".into(),
                        error_message: Some("Transfer cancelled by user".into()),
                    });
                }
                self.active_transfers.lock().remove(&transfer_id);
                return Err("Transfer cancelled by user".into());
            }

            let n = match local_file.read(&mut buffer).await {
                Ok(bytes_read) => bytes_read,
                Err(e) => {
                    let _ = remote_file.shutdown().await;
                    let err_msg = format!("Error reading local stream: {}", e);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: remote_path.clone(),
                        local_path: Some(local_path.clone()),
                        direction: "upload".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            };

            if n == 0 {
                break;
            }

            if let Err(e) = remote_file.write_all(&buffer[..n]).await {
                let _ = remote_file.shutdown().await;
                let err_msg = format!("Error writing to remote file: {}", e);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: remote_path.clone(),
                    local_path: Some(local_path.clone()),
                    direction: "upload".into(),
                    bytes_transferred: transferred,
                    total_bytes,
                    percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                self.active_transfers.lock().remove(&transfer_id);
                return Err(err_msg);
            }

            transferred += n as u64;
            if let Some(ref fx) = folder_transferred_bytes {
                fx.fetch_add(n as u64, Ordering::Relaxed);
            }

            // Emit progress event every 200ms or on completion
            if !is_child_of_folder && (last_emit.elapsed().as_millis() > 200 || transferred >= total_bytes) {
                let elapsed_secs = start_time.elapsed().as_secs_f64();
                let newly_transferred = transferred.saturating_sub(initial_offset);
                let speed_bps = if elapsed_secs > 0.0 { newly_transferred as f64 / elapsed_secs } else { 0.0 };
                let percentage = if total_bytes > 0 { ((transferred as f32 / total_bytes as f32) * 100.0).min(100.0) } else { 100.0 };

                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: remote_path.clone(),
                    local_path: Some(local_path.clone()),
                    direction: "upload".into(),
                    bytes_transferred: transferred,
                    total_bytes,
                    percentage,
                    speed_bps,
                    status: if transferred >= total_bytes { "completed".into() } else { "transferring".into() },
                    error_message: None,
                });
                last_emit = Instant::now();
            }

            if total_bytes > 0 && transferred >= total_bytes {
                break;
            }
        }

        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), remote_file.shutdown()).await;

        if set_web_permissions {
            // Ensure safe web permissions (644) so web server never gets 403 Forbidden
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), sftp.set_metadata(&remote_path, russh_sftp::protocol::FileAttributes {
                permissions: Some(0o644),
                ..Default::default()
            })).await;
        }

        self.active_transfers.lock().remove(&transfer_id);

        if !is_child_of_folder {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: session_id.clone(),
                file_name,
                remote_path,
                local_path: Some(local_path),
                direction: "upload".into(),
                bytes_transferred: transferred,
                total_bytes,
                percentage: 100.0,
                speed_bps: 0.0,
                status: "completed".into(),
                error_message: None,
            });
        }

        Ok(())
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
            src_sftp.metadata(&src_path)
        ).await;

        let src_meta = match src_meta_res {
            Ok(Ok(meta)) => meta,
            Ok(Err(e)) => {
                let err_msg = format!("File sumber tidak ditemukan atau sudah terhapus: {}", e);
                crate::commands::log_msg(&err_msg);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: src_session_id.clone(),
                    file_name: src_path.split('/').last().unwrap_or(&src_path).to_string(),
                    remote_path: src_path.clone(),
                    local_path: Some(dst_path.clone()),
                    direction: "remote-to-remote".into(),
                    bytes_transferred: 0,
                    total_bytes: 0,
                    percentage: 0.0,
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                return Err(err_msg);
            }
            Err(_) => {
                let err_msg = format!("Timeout membaca info file sumber '{}'", src_path);
                crate::commands::log_msg(&err_msg);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: src_session_id.clone(),
                    file_name: src_path.split('/').last().unwrap_or(&src_path).to_string(),
                    remote_path: src_path.clone(),
                    local_path: Some(dst_path.clone()),
                    direction: "remote-to-remote".into(),
                    bytes_transferred: 0,
                    total_bytes: 0,
                    percentage: 0.0,
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                return Err(err_msg);
            }
        };

        if src_meta.is_dir() {
            return self.transfer_remote_to_remote_folder_recursive(
                app,
                src_session_id,
                dst_session_id,
                transfer_id,
                src_path,
                dst_path,
                concurrency,
            ).await;
        }

        self.transfer_remote_to_remote_file(
            app,
            src_session_id,
            dst_session_id,
            transfer_id,
            src_path,
            dst_path,
            src_meta.size.unwrap_or(0),
        ).await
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
            true, // single file: set web permissions
            None,
            None,
            false,
        ).await
    }

    pub async fn transfer_remote_to_remote_file_fast(
        &self,
        app: AppHandle,
        src_session_id: String,
        dst_session_id: String,
        src_sftp_opt: Option<Arc<SftpSession>>,
        dst_sftp_opt: Option<Arc<SftpSession>>,
        transfer_id: String,
        src_path: String,
        dst_path: String,
        total_bytes: u64,
        known_dirs: Option<Arc<std::sync::Mutex<std::collections::HashSet<String>>>>,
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

        if cancel_flag.load(Ordering::SeqCst)
            || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
            || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst))
        {
            self.active_transfers.lock().remove(&transfer_id);
            return Err("Transfer cancelled by user".into());
        }

        let file_name = src_path
            .split('/')
            .last()
            .unwrap_or(&src_path)
            .to_string();

        // 1. Pancarkan status "transferring" segera saat worker mulai memproses file ini (jika top-level)
        if !is_child_of_folder {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: src_session_id.clone(),
                file_name: file_name.clone(),
                remote_path: src_path.clone(),
                local_path: Some(dst_path.clone()),
                direction: "remote-to-remote".into(),
                bytes_transferred: 0,
                total_bytes,
                percentage: 0.0,
                speed_bps: 0.0,
                status: "transferring".into(),
                error_message: None,
            });
        }

        let src_sftp = match src_sftp_opt {
            Some(s) => s,
            None => match self.get_or_init_sftp(&src_session_id).await {
                Ok(s) => s,
                Err(e) => {
                    let err_msg = format!("Failed to connect to source SFTP: {}", e);
                    crate::commands::log_msg(&err_msg);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: 0,
                        total_bytes,
                        percentage: 0.0,
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            },
        };

        let dst_sftp = match dst_sftp_opt {
            Some(s) => s,
            None => match self.get_or_init_sftp(&dst_session_id).await {
                Ok(s) => s,
                Err(e) => {
                    let err_msg = format!("Failed to connect to destination SFTP: {}", e);
                    crate::commands::log_msg(&err_msg);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: 0,
                        total_bytes,
                        percentage: 0.0,
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            },
        };

        let src_open_res = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            src_sftp.open(&src_path)
        ).await;

        let mut src_file = match src_open_res {
            Ok(Ok(f)) => f,
            Ok(Err(e)) => {
                let err_str = e.to_string();
                if err_str.contains("handle limit reached")
                    || err_str.contains("Limit exceeded")
                    || err_str.contains("session closed")
                    || err_str.contains("Timeout")
                    || err_str.contains("channel closed")
                {
                    crate::commands::log_msg(&format!("Transient SFTP error on src ({}). Reconnecting SFTP for session '{}'...", err_str, src_session_id));
                    self.invalidate_sftp(&src_session_id);
                    let new_src = self.get_or_init_sftp(&src_session_id).await.map_err(|e| format!("Failed to reinit SFTP on src: {}", e))?;
                    match tokio::time::timeout(std::time::Duration::from_secs(15), new_src.open(&src_path)).await {
                        Ok(Ok(f)) => f,
                        _ => {
                            let err_msg = format!("Failed to open source remote file '{}': {}", src_path, err_str);
                            crate::commands::log_msg(&err_msg);
                            let _ = app.emit("sftp-progress", TransferProgress {
                                transfer_id: transfer_id.clone(),
                                session_id: src_session_id.clone(),
                                file_name: file_name.clone(),
                                remote_path: src_path.clone(),
                                local_path: Some(dst_path.clone()),
                                direction: "remote-to-remote".into(),
                                bytes_transferred: 0,
                                total_bytes,
                                percentage: 0.0,
                                speed_bps: 0.0,
                                status: "error".into(),
                                error_message: Some(err_msg.clone()),
                            });
                            self.active_transfers.lock().remove(&transfer_id);
                            return Err(err_msg);
                        }
                    }
                } else {
                    let is_not_found = err_str.contains("No such file") || err_str.contains("NotFound");
                    let err_msg = if is_not_found {
                        format!("File sumber sudah terhapus / tidak ada: {}", src_path)
                    } else {
                        format!("Failed to open source remote file '{}': {}", src_path, e)
                    };
                    crate::commands::log_msg(&err_msg);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: 0,
                        total_bytes,
                        percentage: 0.0,
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            }
            Err(_) => {
                let err_msg = format!("Timeout membuka file sumber '{}' (15s)", src_path);
                crate::commands::log_msg(&err_msg);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: src_session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: src_path.clone(),
                    local_path: Some(dst_path.clone()),
                    direction: "remote-to-remote".into(),
                    bytes_transferred: 0,
                    total_bytes,
                    percentage: 0.0,
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                self.active_transfers.lock().remove(&transfer_id);
                return Err(err_msg);
            }
        };

        // Pastikan parent directory selalu dibuat di destination sebelum create file (FAST cache)
        let parent_str = match dst_path.rfind('/') {
            Some(idx) if idx > 0 => dst_path[..idx].to_string(),
            Some(0) => "/".to_string(),
            _ => "".to_string(),
        };
        if !parent_str.is_empty() && parent_str != "." && parent_str != "/" {
            let is_known = if let Some(ref kd) = known_dirs {
                kd.lock().unwrap().contains(&parent_str)
            } else {
                false
            };

            if !is_known {
                if let Err(e) = self.ensure_dir_exists(&dst_session_id, &dst_sftp, &parent_str).await {
                    let _ = src_file.shutdown().await;
                    let err_msg = format!("Failed to create destination folder '{}': {}", parent_str, e);
                    crate::commands::log_msg(&err_msg);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: 0,
                        total_bytes,
                        percentage: 0.0,
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
                if let Some(ref kd) = known_dirs {
                    kd.lock().unwrap().insert(parent_str.clone());
                }
            }
        }

        let dst_create_res = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            dst_sftp.create(&dst_path)
        ).await;

        let mut dst_file = match dst_create_res {
            Ok(Ok(f)) => f,
            Ok(Err(e)) => {
                let err_str = e.to_string();
                if err_str.contains("handle limit reached")
                    || err_str.contains("Limit exceeded")
                    || err_str.contains("session closed")
                    || err_str.contains("Timeout")
                    || err_str.contains("channel closed")
                {
                    crate::commands::log_msg(&format!("Transient SFTP error on dst ({}). Reconnecting SFTP for session '{}'...", err_str, dst_session_id));
                    self.invalidate_sftp(&dst_session_id);
                    let new_dst = self.get_or_init_sftp(&dst_session_id).await.map_err(|e| format!("Failed to reinit SFTP on dst: {}", e))?;
                    match tokio::time::timeout(std::time::Duration::from_secs(15), new_dst.create(&dst_path)).await {
                        Ok(Ok(f)) => f,
                        _ => {
                            let _ = src_file.shutdown().await;
                            let err_msg = format!("Failed to create destination remote file '{}': {}", dst_path, err_str);
                            crate::commands::log_msg(&err_msg);
                            let _ = app.emit("sftp-progress", TransferProgress {
                                transfer_id: transfer_id.clone(),
                                session_id: src_session_id.clone(),
                                file_name: file_name.clone(),
                                remote_path: src_path.clone(),
                                local_path: Some(dst_path.clone()),
                                direction: "remote-to-remote".into(),
                                bytes_transferred: 0,
                                total_bytes,
                                percentage: 0.0,
                                speed_bps: 0.0,
                                status: "error".into(),
                                error_message: Some(err_msg.clone()),
                            });
                            self.active_transfers.lock().remove(&transfer_id);
                            return Err(err_msg);
                        }
                    }
                } else if err_str.to_lowercase().contains("permission")
                    || err_str.contains("Status(3)")
                    || err_str.contains("Failure")
                {
                    // Coba hapus file lama yang bentrok langsung via SFTP
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), dst_sftp.remove_file(&dst_path)).await;
                    match tokio::time::timeout(std::time::Duration::from_secs(10), dst_sftp.create(&dst_path)).await {
                        Ok(Ok(f)) => f,
                        _ => {
                            let _ = src_file.shutdown().await;
                            let err_msg = format!("Failed to create destination remote file '{}': {}", dst_path, err_str);
                            crate::commands::log_msg(&err_msg);
                            let _ = app.emit("sftp-progress", TransferProgress {
                                transfer_id: transfer_id.clone(),
                                session_id: src_session_id.clone(),
                                file_name: file_name.clone(),
                                remote_path: src_path.clone(),
                                local_path: Some(dst_path.clone()),
                                direction: "remote-to-remote".into(),
                                bytes_transferred: 0,
                                total_bytes,
                                percentage: 0.0,
                                speed_bps: 0.0,
                                status: "error".into(),
                                error_message: Some(err_msg.clone()),
                            });
                            self.active_transfers.lock().remove(&transfer_id);
                            return Err(err_msg);
                        }
                    }
                } else {
                    let _ = src_file.shutdown().await;
                    let err_msg = format!("Failed to create destination remote file '{}': {}", dst_path, e);
                    crate::commands::log_msg(&err_msg);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: 0,
                        total_bytes,
                        percentage: 0.0,
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            }
            Err(_) => {
                let _ = src_file.shutdown().await;
                let err_msg = format!("Timeout membuat file tujuan '{}' (15s)", dst_path);
                crate::commands::log_msg(&err_msg);
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: src_session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: src_path.clone(),
                    local_path: Some(dst_path.clone()),
                    direction: "remote-to-remote".into(),
                    bytes_transferred: 0,
                    total_bytes,
                    percentage: 0.0,
                    speed_bps: 0.0,
                    status: "error".into(),
                    error_message: Some(err_msg.clone()),
                });
                self.active_transfers.lock().remove(&transfer_id);
                return Err(err_msg);
            }
        };

        if total_bytes == 0 {
            let _ = dst_file.shutdown().await;
            let _ = src_file.shutdown().await;
            self.active_transfers.lock().remove(&transfer_id);
            if !is_child_of_folder {
                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: src_session_id.clone(),
                    file_name,
                    remote_path: src_path,
                    local_path: Some(dst_path),
                    direction: "remote-to-remote".into(),
                    bytes_transferred: 0,
                    total_bytes: 0,
                    percentage: 100.0,
                    speed_bps: 0.0,
                    status: "completed".into(),
                    error_message: None,
                });
            }
            return Ok(());
        }

        let mut buffer = vec![0u8; 64 * 1024]; // 64 KB in-memory buffer
        let mut transferred: u64 = 0;
        let start_time = Instant::now();
        let mut last_emit = Instant::now();

        loop {
            let is_cancelled = cancel_flag.load(Ordering::SeqCst)
                || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch
                || parent_cancel.as_ref().map_or(false, |p| p.load(Ordering::SeqCst));
            if is_cancelled {
                let _ = dst_file.shutdown().await;
                let _ = src_file.shutdown().await;
                let _ = dst_sftp.remove_file(&dst_path).await;

                if !is_child_of_folder {
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "cancelled".into(),
                        error_message: Some("Transfer cancelled by user".into()),
                    });
                }
                self.active_transfers.lock().remove(&transfer_id);
                return Err("Transfer cancelled by user".into());
            }

            let n = match tokio::time::timeout(std::time::Duration::from_secs(30), src_file.read(&mut buffer)).await {
                Ok(Ok(bytes_read)) => bytes_read,
                Ok(Err(e)) => {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), dst_file.shutdown()).await;
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), src_file.shutdown()).await;
                    let err_msg = format!("Error reading source remote file: {}", e);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
                Err(_) => {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), dst_file.shutdown()).await;
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), src_file.shutdown()).await;
                    let err_msg = format!("Timeout reading source remote file '{}' (>30s)", src_path);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            };

            if n == 0 {
                break;
            }

            let write_res = tokio::time::timeout(std::time::Duration::from_secs(30), dst_file.write_all(&buffer[..n])).await;
            match write_res {
                Ok(Ok(())) => {},
                Ok(Err(e)) => {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), dst_file.shutdown()).await;
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), src_file.shutdown()).await;
                    let err_msg = format!("Error writing destination remote file: {}", e);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
                Err(_) => {
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), dst_file.shutdown()).await;
                    let _ = tokio::time::timeout(std::time::Duration::from_secs(5), src_file.shutdown()).await;
                    let err_msg = format!("Timeout writing destination remote file '{}' (>30s)", dst_path);
                    let _ = app.emit("sftp-progress", TransferProgress {
                        transfer_id: transfer_id.clone(),
                        session_id: src_session_id.clone(),
                        file_name: file_name.clone(),
                        remote_path: src_path.clone(),
                        local_path: Some(dst_path.clone()),
                        direction: "remote-to-remote".into(),
                        bytes_transferred: transferred,
                        total_bytes,
                        percentage: if total_bytes > 0 { (transferred as f32 / total_bytes as f32) * 100.0 } else { 0.0 },
                        speed_bps: 0.0,
                        status: "error".into(),
                        error_message: Some(err_msg.clone()),
                    });
                    self.active_transfers.lock().remove(&transfer_id);
                    return Err(err_msg);
                }
            }

            transferred += n as u64;
            if let Some(ref fx) = folder_transferred_bytes {
                fx.fetch_add(n as u64, Ordering::Relaxed);
            }

            if !is_child_of_folder && (last_emit.elapsed().as_millis() > 200 || transferred >= total_bytes) {
                let elapsed_secs = start_time.elapsed().as_secs_f64();
                let speed_bps = if elapsed_secs > 0.0 { transferred as f64 / elapsed_secs } else { 0.0 };
                let percentage = if total_bytes > 0 { ((transferred as f32 / total_bytes as f32) * 100.0).min(100.0) } else { 100.0 };

                let _ = app.emit("sftp-progress", TransferProgress {
                    transfer_id: transfer_id.clone(),
                    session_id: src_session_id.clone(),
                    file_name: file_name.clone(),
                    remote_path: src_path.clone(),
                    local_path: Some(dst_path.clone()),
                    direction: "remote-to-remote".into(),
                    bytes_transferred: transferred,
                    total_bytes,
                    percentage,
                    speed_bps,
                    status: if transferred >= total_bytes { "completed".into() } else { "transferring".into() },
                    error_message: None,
                });
                last_emit = Instant::now();
            }

            if total_bytes > 0 && transferred >= total_bytes {
                break;
            }
        }

        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), dst_file.shutdown()).await;
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), src_file.shutdown()).await;

        if set_web_permissions {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), dst_sftp.set_metadata(&dst_path, russh_sftp::protocol::FileAttributes {
                permissions: Some(0o644),
                ..Default::default()
            })).await;
        }

        self.active_transfers.lock().remove(&transfer_id);

        if !is_child_of_folder {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: src_session_id.clone(),
                file_name,
                remote_path: src_path,
                local_path: Some(dst_path),
                direction: "remote-to-remote".into(),
                bytes_transferred: transferred,
                total_bytes,
                percentage: 100.0,
                speed_bps: 0.0,
                status: "completed".into(),
                error_message: None,
            });
        }

        Ok(())
    }

    /// Recursively transfer a whole folder directly between two remote servers via RAM pipe (pipelined)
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

        let src_sftp = self.get_or_init_sftp(&src_session_id).await?;
        let dst_sftp = self.get_or_init_sftp(&dst_session_id).await?;

        let folder_name = src_folder
            .trim_end_matches('/')
            .split('/')
            .last()
            .unwrap_or("folder");

        let dst_root = if dst_parent_folder == "." || dst_parent_folder.is_empty() {
            folder_name.to_string()
        } else if dst_parent_folder.trim_end_matches('/').ends_with(folder_name) {
            dst_parent_folder.clone()
        } else {
            format!("{}/{}", dst_parent_folder.trim_end_matches('/'), folder_name)
        };

        // Create root dir on target remote
        self.ensure_dir_exists(&dst_session_id, &dst_sftp, &dst_root).await?;

        let known_dirs = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<String>::new()));
        {
            known_dirs.lock().unwrap().insert(dst_root.clone());
        }

        let conc = concurrency.unwrap_or_else(|| self.get_concurrency()).clamp(1, 20);
        let (sem_id, semaphore) = self.register_semaphore(conc);
        let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, String, String, u64)>(500);

        let total_files = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicU64::new(0));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let transferred_bytes = Arc::new(AtomicU64::new(0));
        let scan_finished = Arc::new(AtomicBool::new(false));

        let _ = app.emit("sftp-progress", TransferProgress {
            transfer_id: transfer_id.clone(),
            session_id: src_session_id.clone(),
            file_name: format!("📁 {} (Memindai...)", folder_name),
            remote_path: src_folder.clone(),
            local_path: Some(dst_parent_folder.clone()),
            direction: "remote-to-remote".into(),
            bytes_transferred: 0,
            total_bytes: 0,
            percentage: 0.0,
            speed_bps: 0.0,
            status: "transferring".into(),
            error_message: None,
        });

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
            let mut last_bytes = 0u64;
            let mut last_tick = Instant::now();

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

                        let now = Instant::now();
                        let dt = now.duration_since(last_tick).as_secs_f64();
                        let delta_b = xfer_b.saturating_sub(last_bytes);
                        let current_speed = if dt > 0.0 { delta_b as f64 / dt } else { 0.0 };
                        last_bytes = xfer_b;
                        last_tick = now;

                        let pct = if tot_b > 0 {
                            ((xfer_b as f64 / tot_b as f64) * 100.0).min(99.9) as f32
                        } else {
                            0.0
                        };

                        let label = if scan_done {
                            format!("📁 {} ({}/{} file)", ticker_folder_name, done_f, tot_f)
                        } else if tot_f > 0 {
                            format!("📁 {} ({}/{} file...)", ticker_folder_name, done_f, tot_f)
                        } else {
                            format!("📁 {} (Memindai...)", ticker_folder_name)
                        };

                        let _ = ticker_app.emit("sftp-progress", TransferProgress {
                            transfer_id: ticker_tid.clone(),
                            session_id: ticker_src_id.clone(),
                            file_name: label,
                            remote_path: ticker_src_folder.clone(),
                            local_path: Some(ticker_dst_parent.clone()),
                            direction: "remote-to-remote".into(),
                            bytes_transferred: xfer_b,
                            total_bytes: tot_b,
                            percentage: pct,
                            speed_bps: current_speed,
                            status: "transferring".into(),
                            error_message: None,
                        });
                    }
                }
            }
        });

        let scanner_dst_id = dst_session_id.clone();
        let scanner_this = self.clone();
        let scanner_src_sftp = src_sftp.clone();
        let scanner_dst_sftp = dst_sftp.clone();
        let scanner_src_folder = src_folder.clone();
        let scanner_dst_root = dst_root.clone();
        let scanner_known_dirs = known_dirs.clone();
        let total_files_scan = total_files.clone();
        let total_bytes_scan = total_bytes.clone();
        let scan_finished_task = scan_finished.clone();

        // 5 Parallel directory scan workers to smoothly feed the queue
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
                                let known_dirs_c = scanner_known_dirs.clone();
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
                                        if name == "." || name == ".." {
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
                                            if is_symlink {
                                                let canon = match tokio::time::timeout(std::time::Duration::from_secs(5), sftp_c.canonicalize(&full_src)).await {
                                                    Ok(Ok(c)) => c,
                                                    _ => continue,
                                                };
                                                if !visited_src_c.lock().unwrap().insert(canon) {
                                                    continue;
                                                }
                                            }
                                            let is_new = {
                                                let mut kd = known_dirs_c.lock().unwrap();
                                                kd.insert(full_dst.clone())
                                            };
                                            if !is_new {
                                                continue;
                                            }
                                            let _ = tokio::time::timeout(std::time::Duration::from_secs(15), this_c.ensure_dir_exists(&dst_id_c, &dst_sftp_c, &full_dst)).await;
                                            active_dirs_c.fetch_add(1, Ordering::SeqCst);
                                            let _ = dir_tx_c.send((full_src, depth + 1));
                                        } else {
                                            let size = entry.metadata().size.unwrap_or(0);
                                            total_files_task.fetch_add(1, Ordering::Relaxed);
                                            total_bytes_task.fetch_add(size, Ordering::Relaxed);
                                            let idx = file_idx_c.fetch_add(1, Ordering::Relaxed);
                                            let transfer_id = format!("tx_{}_{}_{}", chrono::Utc::now().timestamp_millis(), idx, name.replace('/', "_"));

                                            if tx_c.send((full_src, full_dst, transfer_id, size)).await.is_err() {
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
        let global_notify = self.cancel_notify.clone();

        loop {
            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                ticker_stop.notify_one();
                progress_ticker.abort();
                scan_handle.abort();
                join_set.abort_all();
                self.unregister_semaphore(sem_id);
                self.active_transfers.lock().remove(&transfer_id);
                self.folder_notifiers.lock().remove(&transfer_id);
                return Err("Transfer cancelled by user".into());
            }

            tokio::select! {
                _ = folder_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    join_set.abort_all();
                    self.unregister_semaphore(sem_id);
                    self.active_transfers.lock().remove(&transfer_id);
                    self.folder_notifiers.lock().remove(&transfer_id);
                    return Err("Transfer cancelled by user".into());
                }
                _ = global_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    join_set.abort_all();
                    self.unregister_semaphore(sem_id);
                    self.active_transfers.lock().remove(&transfer_id);
                    self.folder_notifiers.lock().remove(&transfer_id);
                    return Err("Transfer cancelled by user".into());
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Some((src_file_path, dst_file_path, file_transfer_id, size)) => {
                            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                                ticker_stop.notify_one();
                                progress_ticker.abort();
                                scan_handle.abort();
                                join_set.abort_all();
                                self.unregister_semaphore(sem_id);
                                self.active_transfers.lock().remove(&transfer_id);
                                self.folder_notifiers.lock().remove(&transfer_id);
                                return Err("Transfer cancelled by user".into());
                            }

                            let permit = tokio::select! {
                                _ = folder_notify.notified() => {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    join_set.abort_all();
                                    self.unregister_semaphore(sem_id);
                                    self.active_transfers.lock().remove(&transfer_id);
                                    self.folder_notifiers.lock().remove(&transfer_id);
                                    return Err("Transfer cancelled by user".into());
                                }
                                _ = global_notify.notified() => {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    join_set.abort_all();
                                    self.unregister_semaphore(sem_id);
                                    self.active_transfers.lock().remove(&transfer_id);
                                    self.folder_notifiers.lock().remove(&transfer_id);
                                    return Err("Transfer cancelled by user".into());
                                }
                                p = semaphore.clone().acquire_owned() => {
                                    match p {
                                        Ok(perm) => perm,
                                        Err(_) => break,
                                    }
                                }
                            };

                            let this = self.clone();
                            let app_c = app.clone();
                            let src_id_c = src_session_id.clone();
                            let dst_id_c = dst_session_id.clone();
                            let src_sftp_c = src_sftp.clone();
                            let dst_sftp_c = dst_sftp.clone();
                            let known_dirs_c = known_dirs.clone();
                            let cancel_c = cancel_flag.clone();
                            let epoch_c = start_epoch;
                            let done_files_c = done_files.clone();
                            let transferred_bytes_c = transferred_bytes.clone();

                            join_set.spawn(async move {
                                let _permit = permit;
                                if cancel_c.load(Ordering::SeqCst) || this.cancel_epoch.load(Ordering::SeqCst) != epoch_c {
                                    return;
                                }
                                let _ = this.transfer_remote_to_remote_file_fast(
                                    app_c,
                                    src_id_c,
                                    dst_id_c,
                                    Some(src_sftp_c),
                                    Some(dst_sftp_c),
                                    file_transfer_id,
                                    src_file_path,
                                    dst_file_path,
                                    size,
                                    Some(known_dirs_c),
                                    false, // batch: fix_web_permissions is called once at the end
                                    Some(cancel_c),
                                    Some(transferred_bytes_c),
                                    true, // is_child_of_folder
                                ).await;
                                done_files_c.fetch_add(1, Ordering::Relaxed);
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

        self.unregister_semaphore(sem_id);
        self.active_transfers.lock().remove(&transfer_id);
        self.folder_notifiers.lock().remove(&transfer_id);

        let final_done_f = done_files.load(Ordering::Relaxed);
        let final_tot_b = total_bytes.load(Ordering::Relaxed);
        let final_xfer_b = transferred_bytes.load(Ordering::Relaxed);

        if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: src_session_id.clone(),
                file_name: format!("📁 {} (Dibatalkan)", folder_name),
                remote_path: src_folder.clone(),
                local_path: Some(dst_parent_folder.clone()),
                direction: "remote-to-remote".into(),
                bytes_transferred: final_xfer_b,
                total_bytes: final_tot_b,
                percentage: 0.0,
                speed_bps: 0.0,
                status: "cancelled".into(),
                error_message: Some("Transfer cancelled by user".into()),
            });
            return Err("Transfer cancelled by user".into());
        }

        // Fix web permissions (755 for dirs, 644 for files)
        let _ = self.fix_web_permissions(&dst_session_id, &dst_root).await;

        let _ = app.emit("sftp-progress", TransferProgress {
            transfer_id: transfer_id.clone(),
            session_id: src_session_id.clone(),
            file_name: format!("📁 {} ({} file)", folder_name, final_done_f),
            remote_path: src_folder.clone(),
            local_path: Some(dst_parent_folder.clone()),
            direction: "remote-to-remote".into(),
            bytes_transferred: final_tot_b,
            total_bytes: final_tot_b,
            percentage: 100.0,
            speed_bps: 0.0,
            status: "completed".into(),
            error_message: None,
        });

        Ok(())
    }

    /// Upload a whole local folder recursively to remote server (pipelined)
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

        let sftp = self.get_or_init_sftp(&session_id).await?;
        let base_local = std::path::PathBuf::from(&local_folder);

        if !base_local.is_dir() {
            self.active_transfers.lock().remove(&transfer_id);
            return Err(format!("Local path '{}' is not a folder", local_folder));
        }

        let folder_name = base_local
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "folder".to_string());

        let target_remote_root = if remote_folder == "." || remote_folder.is_empty() {
            folder_name.clone()
        } else {
            format!("{}/{}", remote_folder.trim_end_matches('/'), folder_name)
        };

        // Create remote root folder
        if let Err(e) = self.ensure_dir_exists(&session_id, &sftp, &target_remote_root).await {
            self.active_transfers.lock().remove(&transfer_id);
            return Err(e);
        }

        let known_dirs = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<String>::new()));
        {
            known_dirs.lock().unwrap().insert(target_remote_root.clone());
        }

        let total_files = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicU64::new(0));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let transferred_bytes = Arc::new(AtomicU64::new(0));
        let scan_finished = Arc::new(AtomicBool::new(false));

        let _ = app.emit("sftp-progress", TransferProgress {
            transfer_id: transfer_id.clone(),
            session_id: session_id.clone(),
            file_name: format!("📁 {} (Memindai...)", folder_name),
            remote_path: target_remote_root.clone(),
            local_path: Some(local_folder.clone()),
            direction: "upload".into(),
            bytes_transferred: 0,
            total_bytes: 0,
            percentage: 0.0,
            speed_bps: 0.0,
            status: "transferring".into(),
            error_message: None,
        });

        // 250ms progress ticker for the folder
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
            let mut last_bytes = 0u64;
            let mut last_tick = Instant::now();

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

                        let now = Instant::now();
                        let dt = now.duration_since(last_tick).as_secs_f64();
                        let delta_b = xfer_b.saturating_sub(last_bytes);
                        let current_speed = if dt > 0.0 { delta_b as f64 / dt } else { 0.0 };
                        last_bytes = xfer_b;
                        last_tick = now;

                        let pct = if tot_b > 0 {
                            ((xfer_b as f64 / tot_b as f64) * 100.0).min(99.9) as f32
                        } else {
                            0.0
                        };

                        let label = if scan_done {
                            format!("📁 {} ({}/{} file)", ticker_folder_name, done_f, tot_f)
                        } else if tot_f > 0 {
                            format!("📁 {} ({}/{} file...)", ticker_folder_name, done_f, tot_f)
                        } else {
                            format!("📁 {} (Memindai...)", ticker_folder_name)
                        };

                        let _ = ticker_app.emit("sftp-progress", TransferProgress {
                            transfer_id: ticker_tid.clone(),
                            session_id: ticker_session_id.clone(),
                            file_name: label,
                            remote_path: ticker_target_root.clone(),
                            local_path: Some(ticker_local_folder.clone()),
                            direction: "upload".into(),
                            bytes_transferred: xfer_b,
                            total_bytes: tot_b,
                            percentage: pct,
                            speed_bps: current_speed,
                            status: "transferring".into(),
                            error_message: None,
                        });
                    }
                }
            }
        });

        let conc = concurrency.unwrap_or_else(|| self.get_concurrency()).clamp(1, 20);
        let (sem_id, semaphore) = self.register_semaphore(conc);
        let (tx, mut rx) = tokio::sync::mpsc::channel::<(std::path::PathBuf, String, String)>(500);

        let scanner_session_id = session_id.clone();
        let scanner_sftp = sftp.clone();
        let scanner_this = self.clone();
        let scanner_base_local = base_local.clone();
        let scanner_target_remote_root = target_remote_root.clone();
        let scanner_known_dirs = known_dirs.clone();
        let cancel_flag_scan = cancel_flag.clone();
        let folder_notify_scan = folder_notify.clone();
        let global_notify_scan = self.cancel_notify.clone();
        let epoch_scan = self.cancel_epoch.clone();
        let total_files_scan = total_files.clone();
        let total_bytes_scan = total_bytes.clone();
        let scan_finished_task = scan_finished.clone();

        // Parallel directory scanner (5 workers) to traverse folders concurrently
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
                                let known_dirs_c = scanner_known_dirs.clone();
                                let dir_tx_c = dir_tx.clone();
                                let tx_c = tx.clone();
                                let active_dirs_c = active_dirs.clone();
                                let file_idx_c = file_idx.clone();
                                let done_notify_c = done_notify.clone();
                                let cancel_task = cancel_flag_scan.clone();
                                let epoch_task = epoch_scan.clone();
                                let total_files_task = total_files_scan.clone();
                                let total_bytes_task = total_bytes_scan.clone();

                                scan_join_set.spawn(async move {
                                    let _permit = permit;
                                    if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                        if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                            done_notify_c.notify_one();
                                        }
                                        return;
                                    }

                                    let entries = match std::fs::read_dir(&current_dir) {
                                        Ok(e) => e,
                                        Err(_) => {
                                            if active_dirs_c.fetch_sub(1, Ordering::SeqCst) == 1 {
                                                done_notify_c.notify_one();
                                            }
                                            return;
                                        }
                                    };

                                    for entry in entries.flatten() {
                                        if cancel_task.load(Ordering::SeqCst) || epoch_task.load(Ordering::SeqCst) != start_epoch {
                                            break;
                                        }
                                        let ty = match entry.file_type() {
                                            Ok(t) => t,
                                            Err(_) => continue,
                                        };
                                        if ty.is_symlink() {
                                            continue;
                                        }
                                        let path = entry.path();
                                        let is_dir = ty.is_dir();
                                        let rel = match path.strip_prefix(&base_local_c) {
                                            Ok(r) => r.to_string_lossy().replace('\\', "/"),
                                            Err(_) => continue,
                                        };
                                        let remote_path = format!("{}/{}", target_root_c, rel);

                                        if is_dir {
                                            let is_new = {
                                                let mut kd = known_dirs_c.lock().unwrap();
                                                kd.insert(remote_path.clone())
                                            };
                                            if !is_new {
                                                continue;
                                            }
                                            let _ = this_c.ensure_dir_exists(&sess_c, &sftp_c, &remote_path).await;
                                            active_dirs_c.fetch_add(1, Ordering::SeqCst);
                                            let _ = dir_tx_c.send((path, depth + 1));
                                        } else {
                                            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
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
        let global_notify = self.cancel_notify.clone();

        loop {
            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                ticker_stop.notify_one();
                progress_ticker.abort();
                scan_handle.abort();
                join_set.abort_all();
                self.unregister_semaphore(sem_id);
                self.active_transfers.lock().remove(&transfer_id);
                self.folder_notifiers.lock().remove(&transfer_id);
                return Err("Transfer cancelled by user".into());
            }

            tokio::select! {
                _ = folder_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    join_set.abort_all();
                    self.unregister_semaphore(sem_id);
                    self.active_transfers.lock().remove(&transfer_id);
                    self.folder_notifiers.lock().remove(&transfer_id);
                    return Err("Transfer cancelled by user".into());
                }
                _ = global_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    join_set.abort_all();
                    self.unregister_semaphore(sem_id);
                    self.active_transfers.lock().remove(&transfer_id);
                    self.folder_notifiers.lock().remove(&transfer_id);
                    return Err("Transfer cancelled by user".into());
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Some((local_file_path, remote_file_path, file_transfer_id)) => {
                            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                                ticker_stop.notify_one();
                                progress_ticker.abort();
                                scan_handle.abort();
                                join_set.abort_all();
                                self.unregister_semaphore(sem_id);
                                self.active_transfers.lock().remove(&transfer_id);
                                self.folder_notifiers.lock().remove(&transfer_id);
                                return Err("Transfer cancelled by user".into());
                            }

                            let permit = tokio::select! {
                                _ = folder_notify.notified() => {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    join_set.abort_all();
                                    self.unregister_semaphore(sem_id);
                                    self.active_transfers.lock().remove(&transfer_id);
                                    self.folder_notifiers.lock().remove(&transfer_id);
                                    return Err("Transfer cancelled by user".into());
                                }
                                _ = global_notify.notified() => {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    join_set.abort_all();
                                    self.unregister_semaphore(sem_id);
                                    self.active_transfers.lock().remove(&transfer_id);
                                    self.folder_notifiers.lock().remove(&transfer_id);
                                    return Err("Transfer cancelled by user".into());
                                }
                                p = semaphore.clone().acquire_owned() => {
                                    match p {
                                        Ok(perm) => perm,
                                        Err(_) => break,
                                    }
                                }
                            };

                            let this = self.clone();
                            let app_c = app.clone();
                            let sess_c = session_id.clone();
                            let sftp_c = sftp.clone();
                            let known_dirs_c = known_dirs.clone();
                            let cancel_c = cancel_flag.clone();
                            let epoch_c = start_epoch;
                            let done_files_c = done_files.clone();
                            let transferred_bytes_c = transferred_bytes.clone();

                            join_set.spawn(async move {
                                let _permit = permit;
                                if cancel_c.load(Ordering::SeqCst) || this.cancel_epoch.load(Ordering::SeqCst) != epoch_c {
                                    return;
                                }
                                let _ = this.upload_file_stream_fast(
                                    app_c,
                                    sess_c,
                                    Some(sftp_c),
                                    file_transfer_id,
                                    local_file_path.to_string_lossy().to_string(),
                                    remote_file_path,
                                    None,
                                    Some(known_dirs_c),
                                    false, // batch: fix_web_permissions is called once at the end
                                    Some(cancel_c),
                                    Some(transferred_bytes_c),
                                    true, // is_child_of_folder
                                ).await;
                                done_files_c.fetch_add(1, Ordering::Relaxed);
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

        self.unregister_semaphore(sem_id);
        self.active_transfers.lock().remove(&transfer_id);
        self.folder_notifiers.lock().remove(&transfer_id);

        let final_done_f = done_files.load(Ordering::Relaxed);
        let final_tot_b = total_bytes.load(Ordering::Relaxed);
        let final_xfer_b = transferred_bytes.load(Ordering::Relaxed);

        if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: session_id.clone(),
                file_name: format!("📁 {} (Dibatalkan)", folder_name),
                remote_path: target_remote_root,
                local_path: Some(local_folder),
                direction: "upload".into(),
                bytes_transferred: final_xfer_b,
                total_bytes: final_tot_b,
                percentage: 0.0,
                speed_bps: 0.0,
                status: "cancelled".into(),
                error_message: Some("Transfer cancelled by user".into()),
            });
            return Err("Transfer cancelled by user".into());
        }

        // Fix web permissions (755 for dirs, 644 for files)
        let _ = self.fix_web_permissions(&session_id, &target_remote_root).await;

        let _ = app.emit("sftp-progress", TransferProgress {
            transfer_id: transfer_id.clone(),
            session_id: session_id.clone(),
            file_name: format!("📁 {} ({} file)", folder_name, final_done_f),
            remote_path: target_remote_root,
            local_path: Some(local_folder),
            direction: "upload".into(),
            bytes_transferred: final_tot_b,
            total_bytes: final_tot_b,
            percentage: 100.0,
            speed_bps: 0.0,
            status: "completed".into(),
            error_message: None,
        });

        Ok(())
    }

    /// Download a whole remote folder recursively to local machine (pipelined)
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

        let sftp = self.get_or_init_sftp(&session_id).await?;
        let conc = concurrency.unwrap_or_else(|| self.get_concurrency()).clamp(1, 20);
        let (sem_id, semaphore) = self.register_semaphore(conc);

        let folder_name = remote_folder
            .trim_end_matches('/')
            .split('/')
            .last()
            .unwrap_or("folder")
            .to_string();

        let local_root = std::path::PathBuf::from(&local_parent_dir).join(&folder_name);
        if let Err(e) = tokio::fs::create_dir_all(&local_root).await {
            self.unregister_semaphore(sem_id);
            self.active_transfers.lock().remove(&transfer_id);
            return Err(format!("Failed to create local directory: {}", e));
        }

        let local_dirs = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<std::path::PathBuf>::new()));
        {
            local_dirs.lock().unwrap().insert(local_root.clone());
        }
        let visited_remote_dirs = Arc::new(std::sync::Mutex::new(std::collections::HashSet::<String>::new()));
        {
            visited_remote_dirs.lock().unwrap().insert(remote_folder.clone());
        }

        let total_files = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicU64::new(0));
        let total_bytes = Arc::new(AtomicU64::new(0));
        let transferred_bytes = Arc::new(AtomicU64::new(0));
        let scan_finished = Arc::new(AtomicBool::new(false));

        let _ = app.emit("sftp-progress", TransferProgress {
            transfer_id: transfer_id.clone(),
            session_id: session_id.clone(),
            file_name: format!("📁 {} (Memindai...)", folder_name),
            remote_path: remote_folder.clone(),
            local_path: Some(local_parent_dir.clone()),
            direction: "download".into(),
            bytes_transferred: 0,
            total_bytes: 0,
            percentage: 0.0,
            speed_bps: 0.0,
            status: "transferring".into(),
            error_message: None,
        });

        // 250ms progress ticker for the folder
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
            let mut last_bytes = 0u64;
            let mut last_tick = Instant::now();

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

                        let now = Instant::now();
                        let dt = now.duration_since(last_tick).as_secs_f64();
                        let delta_b = xfer_b.saturating_sub(last_bytes);
                        let current_speed = if dt > 0.0 { delta_b as f64 / dt } else { 0.0 };
                        last_bytes = xfer_b;
                        last_tick = now;

                        let pct = if tot_b > 0 {
                            ((xfer_b as f64 / tot_b as f64) * 100.0).min(99.9) as f32
                        } else {
                            0.0
                        };

                        let label = if scan_done {
                            format!("📁 {} ({}/{} file)", ticker_folder_name, done_f, tot_f)
                        } else if tot_f > 0 {
                            format!("📁 {} ({}/{} file...)", ticker_folder_name, done_f, tot_f)
                        } else {
                            format!("📁 {} (Memindai...)", ticker_folder_name)
                        };

                        let _ = ticker_app.emit("sftp-progress", TransferProgress {
                            transfer_id: ticker_tid.clone(),
                            session_id: ticker_session_id.clone(),
                            file_name: label,
                            remote_path: ticker_remote_folder.clone(),
                            local_path: Some(ticker_local_parent.clone()),
                            direction: "download".into(),
                            bytes_transferred: xfer_b,
                            total_bytes: tot_b,
                            percentage: pct,
                            speed_bps: current_speed,
                            status: "transferring".into(),
                            error_message: None,
                        });
                    }
                }
            }
        });

        let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, String, String)>(500);

        let scanner_sftp = sftp.clone();
        let scanner_remote_folder = remote_folder.clone();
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

        // Parallel remote directory scanner (5 workers)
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
                                                vr.insert(visit_key) && vr.insert(full_remote.clone())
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
        let global_notify = self.cancel_notify.clone();

        loop {
            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                ticker_stop.notify_one();
                progress_ticker.abort();
                scan_handle.abort();
                join_set.abort_all();
                self.unregister_semaphore(sem_id);
                self.active_transfers.lock().remove(&transfer_id);
                self.folder_notifiers.lock().remove(&transfer_id);
                return Err("Transfer cancelled by user".into());
            }

            tokio::select! {
                _ = folder_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    join_set.abort_all();
                    self.unregister_semaphore(sem_id);
                    self.active_transfers.lock().remove(&transfer_id);
                    self.folder_notifiers.lock().remove(&transfer_id);
                    return Err("Transfer cancelled by user".into());
                }
                _ = global_notify.notified() => {
                    ticker_stop.notify_one();
                    progress_ticker.abort();
                    scan_handle.abort();
                    join_set.abort_all();
                    self.unregister_semaphore(sem_id);
                    self.active_transfers.lock().remove(&transfer_id);
                    self.folder_notifiers.lock().remove(&transfer_id);
                    return Err("Transfer cancelled by user".into());
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Some((remote_path, local_dest, file_transfer_id)) => {
                            if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
                                ticker_stop.notify_one();
                                progress_ticker.abort();
                                scan_handle.abort();
                                join_set.abort_all();
                                self.unregister_semaphore(sem_id);
                                self.active_transfers.lock().remove(&transfer_id);
                                self.folder_notifiers.lock().remove(&transfer_id);
                                return Err("Transfer cancelled by user".into());
                            }

                            let permit = tokio::select! {
                                _ = folder_notify.notified() => {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    join_set.abort_all();
                                    self.unregister_semaphore(sem_id);
                                    self.active_transfers.lock().remove(&transfer_id);
                                    self.folder_notifiers.lock().remove(&transfer_id);
                                    return Err("Transfer cancelled by user".into());
                                }
                                _ = global_notify.notified() => {
                                    ticker_stop.notify_one();
                                    progress_ticker.abort();
                                    scan_handle.abort();
                                    join_set.abort_all();
                                    self.unregister_semaphore(sem_id);
                                    self.active_transfers.lock().remove(&transfer_id);
                                    self.folder_notifiers.lock().remove(&transfer_id);
                                    return Err("Transfer cancelled by user".into());
                                }
                                p = semaphore.clone().acquire_owned() => {
                                    match p {
                                        Ok(perm) => perm,
                                        Err(_) => break,
                                    }
                                }
                            };

                            let this = self.clone();
                            let app_c = app.clone();
                            let sess_c = session_id.clone();
                            let cancel_c = cancel_flag.clone();
                            let epoch_c = start_epoch;
                            let done_files_c = done_files.clone();
                            let transferred_bytes_c = transferred_bytes.clone();

                            join_set.spawn(async move {
                                let _permit = permit;
                                if cancel_c.load(Ordering::SeqCst) || this.cancel_epoch.load(Ordering::SeqCst) != epoch_c {
                                    return;
                                }
                                let _ = this.download_file_stream(
                                    app_c,
                                    sess_c,
                                    file_transfer_id,
                                    remote_path,
                                    local_dest,
                                    None,
                                    Some(cancel_c),
                                    Some(transferred_bytes_c),
                                    true, // is_child_of_folder
                                ).await;
                                done_files_c.fetch_add(1, Ordering::Relaxed);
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

        self.unregister_semaphore(sem_id);
        self.active_transfers.lock().remove(&transfer_id);
        self.folder_notifiers.lock().remove(&transfer_id);

        let final_done_f = done_files.load(Ordering::Relaxed);
        let final_tot_b = total_bytes.load(Ordering::Relaxed);
        let final_xfer_b = transferred_bytes.load(Ordering::Relaxed);

        if cancel_flag.load(Ordering::SeqCst) || self.cancel_epoch.load(Ordering::SeqCst) != start_epoch {
            let _ = app.emit("sftp-progress", TransferProgress {
                transfer_id: transfer_id.clone(),
                session_id: session_id.clone(),
                file_name: format!("📁 {} (Dibatalkan)", folder_name),
                remote_path: remote_folder,
                local_path: Some(local_root.to_string_lossy().to_string()),
                direction: "download".into(),
                bytes_transferred: final_xfer_b,
                total_bytes: final_tot_b,
                percentage: 0.0,
                speed_bps: 0.0,
                status: "cancelled".into(),
                error_message: Some("Transfer cancelled by user".into()),
            });
            return Err("Transfer cancelled by user".into());
        }

        let _ = app.emit("sftp-progress", TransferProgress {
            transfer_id: transfer_id.clone(),
            session_id: session_id.clone(),
            file_name: format!("📁 {} ({} file)", folder_name, final_done_f),
            remote_path: remote_folder,
            local_path: Some(local_root.to_string_lossy().to_string()),
            direction: "download".into(),
            bytes_transferred: final_tot_b,
            total_bytes: final_tot_b,
            percentage: 100.0,
            speed_bps: 0.0,
            status: "completed".into(),
            error_message: None,
        });

        Ok(())
    }

    pub fn has_active_session(&self, session_id: &str) -> bool {
        self.sessions.lock().contains_key(session_id)
    }

    pub fn close(&self, session_id: &str) {
        self.sessions.lock().remove(session_id);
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
