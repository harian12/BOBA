use parking_lot::Mutex;
use russh_sftp::client::rawsession::Limits;
use russh_sftp::client::{Config as SftpConfig, RawSftpSession};
use russh_sftp::extensions;
use russh_sftp::protocol::{FileAttributes, OpenFlags, StatusCode};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::{Mutex as TokioMutex, Notify};

pub const SSH_CHANNEL_WINDOW_SIZE: u32 = 8 * 1024 * 1024; // 8 MiB per SSH channel
pub const SSH_MAX_PACKET_SIZE: u32 = 65536; // 64 KiB (clamped by server confirmation)
pub const SFTP_DEFAULT_MAX_PACKET_LEN: u32 = 256 * 1024; // 256 KiB
pub const SFTP_READ_OVERHEAD: u32 = 9; // type(1) + id(4) + data_len(4)
pub const SFTP_WRITE_OVERHEAD: u32 = 21; // type(1) + id(4) + handle_len(4) + offset(8) + data_len(4)
pub const SFTP_SAFE_READ_FALLBACK: usize = 64 * 1024;
pub const SFTP_SAFE_WRITE_FALLBACK: usize = 32 * 1024;
pub const SFTP_REQUEST_TIMEOUT_SECS: u64 = 60;
pub const SFTP_BROWSE_MAX_CONCURRENT_WRITES: usize = 16;
pub const SFTP_WRITE_PIPELINE_DEPTH: usize = 16;
pub const SFTP_SINGLE_PIPELINE_DEPTH: usize = 16;
pub const SFTP_TARGET_SINGLE_INFLIGHT_BYTES: usize = 4 * 1024 * 1024; // 4 MiB target for single file
pub const SFTP_TARGET_FOLDER_INFLIGHT_BYTES: usize = 2 * 1024 * 1024; // 2 MiB total across folder workers
pub const SFTP_TRANSFER_POOL_SIZE: usize = 4;
pub const LOCAL_IO_BUF_CAPACITY: usize = 1024 * 1024; // 1 MiB BufReader/BufWriter
pub const SFTP_BINARY_MAX_BYTES: u64 = 50 * 1024 * 1024; // 50 MiB safety cap for base64 fallback
pub const DEFAULT_TRANSFER_CONCURRENCY: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TarSupport {
    pub supported: bool,
    pub no_same_owner: bool,
}

/// POSIX single-quote escaping safe for arbitrary filenames and paths.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn is_handle_limit_error(err_str: &str) -> bool {
    err_str.contains("handle limit reached") || err_str.contains("Limit exceeded")
}

pub fn is_channel_broken_error(err_str: &str) -> bool {
    let lower = err_str.to_lowercase();
    lower.contains("session closed")
        || lower.contains("channel closed")
        || lower.contains("broken pipe")
        || lower.contains("connection reset")
        || lower.contains("disconnected")
        || lower.contains("unexpected eof")
        || lower.contains("timeout")
        || lower.contains("timed out")
}

pub fn is_transient_sftp_error(err_str: &str) -> bool {
    is_handle_limit_error(err_str) || is_channel_broken_error(err_str)
}

/// Resolve `(dst_parent, dst_root)` for remote-to-remote folder transfer using exact
/// path-segment matching (avoiding substring bugs like `"myapp".ends_with("app")`).
///
/// Frontend callers pass the full destination folder path (e.g. `"/var/www/app"`),
/// whereas direct callers may pass the parent directory (e.g. `"/var/www"`).
pub fn resolve_remote_folder_target(dst_arg: &str, folder_name: &str) -> (String, String) {
    let trimmed = dst_arg.trim();
    if trimmed.is_empty() || trimmed == "." {
        return (".".to_string(), folder_name.to_string());
    }
    if trimmed == "/" {
        return ("/".to_string(), format!("/{}", folder_name));
    }
    let clean = trimmed.trim_end_matches('/');
    let last_seg = clean.rsplit('/').next().unwrap_or(clean);
    if last_seg == folder_name {
        let parent = match clean.rfind('/') {
            Some(0) => "/".to_string(),
            Some(idx) => clean[..idx].to_string(),
            None => ".".to_string(),
        };
        (parent, clean.to_string())
    } else {
        (clean.to_string(), format!("{}/{}", clean, folder_name))
    }
}

pub fn is_script_or_exec_name(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if name.ends_with(".sh")
        || name.ends_with(".bash")
        || name.ends_with(".zsh")
        || name.ends_with(".py")
        || name.ends_with(".pl")
        || name.ends_with(".rb")
        || name.ends_with(".bin")
        || name.ends_with(".run")
        || name.ends_with(".appimage")
        || name.ends_with(".command")
    {
        return true;
    }
    matches!(name.as_str(), "artisan" | "gradlew" | "mvnw" | "configure")
}

pub fn pipeline_depth_for(is_child_of_folder: bool, concurrency: usize) -> usize {
    if !is_child_of_folder {
        SFTP_SINGLE_PIPELINE_DEPTH
    } else {
        (32 / concurrency.max(1)).clamp(4, 10)
    }
}

/// Scales pipeline depth based on negotiated chunk size so servers without
/// `limits@openssh.com` (32 KiB write / 64 KiB read fallback) still fill the SSH window.
pub fn pipeline_depth_for_chunk(
    is_child_of_folder: bool,
    concurrency: usize,
    chunk_len: usize,
) -> usize {
    let safe_chunk = chunk_len.max(1024);
    if !is_child_of_folder {
        (SFTP_TARGET_SINGLE_INFLIGHT_BYTES / safe_chunk)
            .clamp(SFTP_SINGLE_PIPELINE_DEPTH, 64)
    } else {
        let per_file_bytes = SFTP_TARGET_FOLDER_INFLIGHT_BYTES / concurrency.max(1);
        let scaled = per_file_bytes / safe_chunk;
        let baseline = pipeline_depth_for(true, concurrency);
        scaled.max(baseline).clamp(4, 24)
    }
}

pub fn sftp_client_config() -> SftpConfig {
    SftpConfig {
        max_packet_len: SFTP_DEFAULT_MAX_PACKET_LEN,
        max_concurrent_writes: SFTP_BROWSE_MAX_CONCURRENT_WRITES,
        request_timeout_secs: SFTP_REQUEST_TIMEOUT_SECS,
    }
}

/// Dynamic concurrency gate that enforces `limit` even when lowering the limit
/// while all slots are currently busy (unlike `Semaphore::try_acquire_many`).
pub struct ConcurrencyGate {
    limit: AtomicUsize,
    in_flight: AtomicUsize,
    notify: Notify,
}

pub struct GatePermit {
    gate: Arc<ConcurrencyGate>,
}

impl Drop for GatePermit {
    fn drop(&mut self) {
        self.gate.in_flight.fetch_sub(1, Ordering::Release);
        self.gate.notify.notify_waiters();
    }
}

impl ConcurrencyGate {
    pub fn new(initial_limit: usize) -> Arc<Self> {
        Arc::new(Self {
            limit: AtomicUsize::new(initial_limit.clamp(1, 20)),
            in_flight: AtomicUsize::new(0),
            notify: Notify::new(),
        })
    }

    pub fn set_limit(&self, new_val: usize) {
        self.limit.store(new_val.clamp(1, 20), Ordering::Release);
        self.notify.notify_waiters();
    }

    pub fn get_limit(&self) -> usize {
        self.limit.load(Ordering::Acquire)
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight.load(Ordering::Acquire)
    }

    pub async fn acquire_cancellable<F>(
        self: &Arc<Self>,
        is_cancelled: F,
        folder_notify: &Arc<Notify>,
        global_notify: &Arc<Notify>,
    ) -> Option<GatePermit>
    where
        F: Fn() -> bool,
    {
        loop {
            let notified = self.notify.notified();
            let folder_notified = folder_notify.notified();
            let global_notified = global_notify.notified();
            tokio::pin!(notified);
            tokio::pin!(folder_notified);
            tokio::pin!(global_notified);
            notified.as_mut().enable();
            folder_notified.as_mut().enable();
            global_notified.as_mut().enable();

            if is_cancelled() {
                return None;
            }

            let cur = self.in_flight.load(Ordering::Acquire);
            let lim = self.limit.load(Ordering::Acquire).max(1);
            if cur < lim {
                if self
                    .in_flight
                    .compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    return Some(GatePermit {
                        gate: Arc::clone(self),
                    });
                }
                continue;
            }

            tokio::select! {
                _ = notified => {}
                _ = folder_notified => {
                    if is_cancelled() {
                        return None;
                    }
                }
                _ = global_notified => {
                    if is_cancelled() {
                        return None;
                    }
                }
            }
        }
    }

    pub async fn acquire_simple(self: &Arc<Self>) -> GatePermit {
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();

            let cur = self.in_flight.load(Ordering::Acquire);
            let lim = self.limit.load(Ordering::Acquire).max(1);
            if cur < lim {
                if self
                    .in_flight
                    .compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
                {
                    return GatePermit {
                        gate: Arc::clone(self),
                    };
                }
                continue;
            }

            notified.await;
        }
    }
}

/// RAII guard ensuring `transfer_id` is always removed from `active_transfers`
/// (and optionally `folder_notifiers`), even on `?` early returns or task aborts.
pub struct TransferGuard {
    active_transfers: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    folder_notifiers: Option<Arc<Mutex<HashMap<String, Arc<Notify>>>>>,
    transfer_id: String,
}

impl TransferGuard {
    pub fn new(
        active_transfers: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
        folder_notifiers: Option<Arc<Mutex<HashMap<String, Arc<Notify>>>>>,
        transfer_id: String,
    ) -> Self {
        Self {
            active_transfers,
            folder_notifiers,
            transfer_id,
        }
    }
}

impl Drop for TransferGuard {
    fn drop(&mut self) {
        self.active_transfers.lock().remove(&self.transfer_id);
        if let Some(ref notifiers) = self.folder_notifiers {
            notifiers.lock().remove(&self.transfer_id);
        }
    }
}

/// Exponential moving average (EMA) speed tracker for responsive speed & ETA.
pub struct SpeedMeter {
    last_bytes: u64,
    last_tick: Instant,
    ema_bps: f64,
}

impl SpeedMeter {
    pub fn new(initial_bytes: u64) -> Self {
        Self {
            last_bytes: initial_bytes,
            last_tick: Instant::now(),
            ema_bps: 0.0,
        }
    }

    pub fn sample(&mut self, current_bytes: u64) -> f64 {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64();
        if dt <= 0.0 {
            return self.ema_bps;
        }
        let delta = current_bytes.saturating_sub(self.last_bytes);
        let instant_bps = delta as f64 / dt;
        self.ema_bps = if self.ema_bps <= 0.0 {
            instant_bps
        } else {
            0.3 * instant_bps + 0.7 * self.ema_bps
        };
        self.last_bytes = current_bytes;
        self.last_tick = now;
        self.ema_bps
    }

    pub fn current_bps(&self) -> f64 {
        self.ema_bps
    }
}

/// Race-free cache for remote directory creation: callers wait until the single
/// creator finishes `ensure_dir_exists` before creating files inside that dir.
pub struct DirEnsureCache {
    done: Mutex<HashSet<String>>,
    locks: Mutex<HashMap<String, Arc<TokioMutex<bool>>>>,
}

impl DirEnsureCache {
    pub fn new() -> Self {
        Self {
            done: Mutex::new(HashSet::new()),
            locks: Mutex::new(HashMap::new()),
        }
    }

    pub fn mark_done(&self, dir: &str) {
        self.done.lock().insert(dir.to_string());
    }

    pub fn is_done(&self, dir: &str) -> bool {
        self.done.lock().contains(dir)
    }

    pub async fn ensure_once<F, Fut>(&self, dir: &str, f: F) -> Result<(), String>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<(), String>>,
    {
        if self.done.lock().contains(dir) {
            return Ok(());
        }

        let dir_lock = {
            let mut locks = self.locks.lock();
            locks
                .entry(dir.to_string())
                .or_insert_with(|| Arc::new(TokioMutex::new(false)))
                .clone()
        };

        let mut guard = dir_lock.lock().await;
        if *guard || self.done.lock().contains(dir) {
            return Ok(());
        }

        match f().await {
            Ok(()) => {
                *guard = true;
                self.done.lock().insert(dir.to_string());
                self.locks.lock().remove(dir);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}

/// High-throughput SFTP transfer client backed directly by `RawSftpSession` so
/// reads and writes can both be fully pipelined with server-negotiated limits.
pub struct SftpTransferClient {
    pub raw: Arc<RawSftpSession>,
    max_packet_len: u32,
    server_read_len: Option<u64>,
    server_write_len: Option<u64>,
    pub max_open_handles: Option<u64>,
    pub alive: AtomicBool,
}

impl SftpTransferClient {
    pub async fn init<S>(stream: S) -> Result<Self, String>
    where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    {
        let mut raw = RawSftpSession::new_with_config(stream, sftp_client_config());
        let version = raw
            .init()
            .await
            .map_err(|e| format!("Failed to initialize SFTP transfer client: {}", e))?;

        let has_limits = version
            .extensions
            .get(extensions::LIMITS)
            .is_some_and(|v| v == "1");

        let mut max_packet_len = SFTP_DEFAULT_MAX_PACKET_LEN;
        let mut server_read_len = None;
        let mut server_write_len = None;
        let mut max_open_handles = None;

        if has_limits {
            if let Ok(ext) = raw.limits().await {
                let limits = Limits::from(ext);
                raw.set_limits(limits);
                if let Some(plen) = limits.packet_len {
                    max_packet_len = (plen as u32).min(SFTP_DEFAULT_MAX_PACKET_LEN);
                }
                server_read_len = limits.read_len;
                server_write_len = limits.write_len;
                max_open_handles = limits.open_handles;
            }
        }

        Ok(Self {
            raw: Arc::new(raw),
            max_packet_len,
            server_read_len,
            server_write_len,
            max_open_handles,
            alive: AtomicBool::new(true),
        })
    }

    pub fn has_server_read_len(&self) -> bool {
        self.server_read_len.is_some()
    }

    pub fn effective_read_len(&self) -> usize {
        compute_read_len(self.max_packet_len, self.server_read_len)
    }

    pub fn effective_write_len(&self, handle_len: usize) -> usize {
        compute_write_len(self.max_packet_len, self.server_write_len, handle_len)
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn mark_dead(&self) {
        self.alive.store(false, Ordering::Release);
    }

    pub async fn stat(&self, path: &str) -> russh_sftp::client::rawsession::SftpResult<FileAttributes> {
        Ok(self.raw.stat(path).await?.attrs)
    }

    pub async fn open_read(&self, path: &str) -> russh_sftp::client::rawsession::SftpResult<String> {
        Ok(self
            .raw
            .open(path, OpenFlags::READ, FileAttributes::empty())
            .await?
            .handle)
    }

    pub async fn open_write_create(&self, path: &str) -> russh_sftp::client::rawsession::SftpResult<String> {
        Ok(self
            .raw
            .open(
                path,
                OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
                FileAttributes::empty(),
            )
            .await?
            .handle)
    }

    pub async fn open_write_resume(&self, path: &str) -> russh_sftp::client::rawsession::SftpResult<String> {
        Ok(self
            .raw
            .open(path, OpenFlags::CREATE | OpenFlags::WRITE, FileAttributes::empty())
            .await?
            .handle)
    }

    pub async fn close_handle(&self, handle: String) {
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            self.raw.close(handle),
        )
        .await;
    }

    pub async fn read_exact_tail(
        &self,
        handle: &str,
        mut offset: u64,
        mut remaining: usize,
        chunk_len: usize,
    ) -> Result<(Vec<u8>, bool), russh_sftp::client::error::Error> {
        let mut out = Vec::with_capacity(remaining);
        let mut eof = false;
        while remaining > 0 {
            let ask = remaining.min(chunk_len) as u32;
            match self.raw.read(handle, offset, ask).await {
                Ok(data) => {
                    if data.data.is_empty() {
                        eof = true;
                        break;
                    }
                    let got = data.data.len();
                    offset += got as u64;
                    remaining = remaining.saturating_sub(got);
                    out.extend_from_slice(&data.data);
                    if got < ask as usize {
                        // Continue reading remaining bytes unless server hits EOF on next request.
                        continue;
                    }
                }
                Err(russh_sftp::client::error::Error::Status(s))
                    if s.status_code == StatusCode::Eof =>
                {
                    eof = true;
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        Ok((out, eof))
    }
}

pub fn compute_read_len(max_packet_len: u32, server_read_len: Option<u64>) -> usize {
    let max_by_pkt = max_packet_len.saturating_sub(SFTP_READ_OVERHEAD) as usize;
    match server_read_len {
        Some(r) if r > 0 => (r.min(max_by_pkt as u64) as usize).max(1024),
        _ => SFTP_SAFE_READ_FALLBACK.min(max_by_pkt).max(1024),
    }
}

pub fn compute_write_len(
    max_packet_len: u32,
    server_write_len: Option<u64>,
    handle_len: usize,
) -> usize {
    let overhead = SFTP_WRITE_OVERHEAD.saturating_add(handle_len as u32);
    let max_by_pkt = max_packet_len.saturating_sub(overhead) as usize;
    match server_write_len {
        Some(w) if w > 0 => (w.min(max_by_pkt as u64) as usize).max(1024),
        _ => SFTP_SAFE_WRITE_FALLBACK.min(max_by_pkt).max(1024),
    }
}

/// Reads up to `target_len` bytes from `reader`, returning `Ok(vec)` with length
/// 0 at EOF. Uses `read_buf` into uninitialized capacity to avoid zero-filling every chunk.
pub async fn read_chunk_fill<R: AsyncRead + Unpin>(
    reader: &mut R,
    target_len: usize,
) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::with_capacity(target_len);
    while buf.len() < target_len {
        let n = reader.read_buf(&mut buf).await?;
        if n == 0 {
            break;
        }
    }
    Ok(buf)
}

/// Tracks an in-progress raw-binary chunked upload initiated from `SftpDrawer.vue`.
pub struct ActiveUploadStream {
    pub transfer_id: String,
    pub session_id: String,
    pub file_name: String,
    pub remote_path: String,
    pub client: Arc<SftpTransferClient>,
    pub handle: String,
    pub total_bytes: u64,
    pub bytes_written: AtomicU64,
    pub cancel_flag: Arc<AtomicBool>,
    pub write_lock: TokioMutex<SpeedMeter>,
    pub start_epoch: u64,
    pub last_emit_ms: AtomicU64,
    pub created_at: Instant,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_sh_quote_escapes_single_quotes_and_spaces() {
        assert_eq!(sh_quote("/var/www/my app"), "'/var/www/my app'");
        assert_eq!(sh_quote("it's a test"), "'it'\\''s a test'");
        assert_eq!(sh_quote("$(rm -rf /)"), "'$(rm -rf /)'");
    }

    #[test]
    fn test_compute_read_and_write_len() {
        assert_eq!(compute_read_len(262144, Some(261120)), 261120);
        assert_eq!(compute_read_len(262144, Some(512000)), 262144 - 9);
        assert_eq!(compute_read_len(262144, None), 64 * 1024);
        assert_eq!(compute_write_len(262144, Some(261120), 4), 261120);
        assert_eq!(compute_write_len(262144, Some(300000), 10), 262144 - 31);
        assert_eq!(compute_write_len(262144, None, 4), 32 * 1024);
    }

    #[test]
    fn test_pipeline_depth_scaling() {
        assert_eq!(pipeline_depth_for(false, 5), 16);
        assert_eq!(pipeline_depth_for(true, 1), 10);
        assert_eq!(pipeline_depth_for(true, 5), 6);
        assert_eq!(pipeline_depth_for(true, 20), 4);
    }

    #[test]
    fn test_pipeline_depth_for_chunk_scales_on_fallback() {
        // 256 KiB chunk stays at 16 for single file (4 MiB in-flight)
        assert_eq!(pipeline_depth_for_chunk(false, 5, 256 * 1024), 16);
        // 32 KiB fallback scales up to 64 (2 MiB in-flight instead of 512 KiB)
        assert_eq!(pipeline_depth_for_chunk(false, 5, 32 * 1024), 64);
        // Folder child with 32 KiB fallback & concurrency 5 gets 12 (vs 6)
        assert_eq!(pipeline_depth_for_chunk(true, 5, 32 * 1024), 12);
        // Folder child with 256 KiB & concurrency 5 preserves baseline 6
        assert_eq!(pipeline_depth_for_chunk(true, 5, 256 * 1024), 6);
    }

    #[test]
    fn test_resolve_remote_folder_target_exact_segment() {
        // Full destination path (how frontend calls sftpTransferRemoteToRemote)
        assert_eq!(
            resolve_remote_folder_target("/var/www/app", "app"),
            ("/var/www".to_string(), "/var/www/app".to_string())
        );
        // Substring suffix must NOT collide ("myapp" != "app")
        assert_eq!(
            resolve_remote_folder_target("/var/www/myapp", "app"),
            ("/var/www/myapp".to_string(), "/var/www/myapp/app".to_string())
        );
        // Parent directory without folder suffix
        assert_eq!(
            resolve_remote_folder_target("/var/www/", "app"),
            ("/var/www".to_string(), "/var/www/app".to_string())
        );
        // Root and relative destinations
        assert_eq!(
            resolve_remote_folder_target("/", "app"),
            ("/".to_string(), "/app".to_string())
        );
        assert_eq!(
            resolve_remote_folder_target("/app", "app"),
            ("/".to_string(), "/app".to_string())
        );
        assert_eq!(
            resolve_remote_folder_target(".", "app"),
            (".".to_string(), "app".to_string())
        );
    }

    #[test]
    fn test_error_classification_separates_handle_limit() {
        assert!(is_handle_limit_error("handle limit reached"));
        assert!(!is_channel_broken_error("handle limit reached"));
        assert!(is_channel_broken_error("session closed"));
        assert!(!is_handle_limit_error("session closed"));
        assert!(is_transient_sftp_error("handle limit reached"));
        assert!(is_transient_sftp_error("Timeout"));
    }

    #[test]
    fn test_is_script_or_exec_name() {
        assert!(is_script_or_exec_name("/app/deploy.sh"));
        assert!(is_script_or_exec_name("/app/artisan"));
        assert!(!is_script_or_exec_name("/app/index.php"));
    }

    #[tokio::test]
    async fn test_concurrency_gate_lowers_limit_while_busy() {
        let gate = ConcurrencyGate::new(2);
        let p1 = gate.acquire_simple().await;
        let p2 = gate.acquire_simple().await;
        assert_eq!(gate.in_flight(), 2);

        // Lower limit to 1 while 2 permits are held
        gate.set_limit(1);
        assert_eq!(gate.get_limit(), 1);

        let gate_c = gate.clone();
        let acquired = Arc::new(AtomicBool::new(false));
        let acquired_c = acquired.clone();
        let waiter = tokio::spawn(async move {
            let _p3 = gate_c.acquire_simple().await;
            acquired_c.store(true, Ordering::SeqCst);
        });

        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert!(!acquired.load(Ordering::SeqCst));

        // Releasing 1 permit brings in_flight from 2 -> 1, still == limit(1), so waiter stays blocked
        drop(p1);
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        assert!(!acquired.load(Ordering::SeqCst));

        // Releasing 2nd permit brings in_flight from 1 -> 0 < limit(1), waiter acquires!
        drop(p2);
        waiter.await.unwrap();
        assert!(acquired.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn test_dir_ensure_cache_single_creator_and_retry() {
        let cache = Arc::new(DirEnsureCache::new());
        let calls = Arc::new(AtomicUsize::new(0));

        // First failure is NOT cached
        let res = cache
            .ensure_once("/a/b", || async { Err("transient".into()) })
            .await;
        assert!(res.is_err());
        assert!(!cache.is_done("/a/b"));

        // Two concurrent callers only invoke creator once
        let c1 = cache.clone();
        let c2 = cache.clone();
        let n1 = calls.clone();
        let n2 = calls.clone();
        let (r1, r2) = tokio::join!(
            c1.ensure_once("/a/b", || async move {
                n1.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                Ok(())
            }),
            c2.ensure_once("/a/b", || async move {
                n2.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                Ok(())
            })
        );
        assert!(r1.is_ok() && r2.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(cache.is_done("/a/b"));
    }

    #[test]
    fn test_transfer_guard_cleans_maps_on_drop() {
        let active = Arc::new(Mutex::new(HashMap::new()));
        let notifiers = Arc::new(Mutex::new(HashMap::new()));
        active.lock().insert("t1".into(), Arc::new(AtomicBool::new(false)));
        notifiers.lock().insert("t1".into(), Arc::new(Notify::new()));
        {
            let _g = TransferGuard::new(active.clone(), Some(notifiers.clone()), "t1".into());
        }
        assert!(active.lock().is_empty());
        assert!(notifiers.lock().is_empty());
    }

    #[tokio::test]
    async fn test_read_chunk_fill_combines_short_reads() {
        let data = vec![42u8; 100];
        let mut cursor = Cursor::new(data);
        let chunk = read_chunk_fill(&mut cursor, 64).await.unwrap();
        assert_eq!(chunk.len(), 64);
        let tail = read_chunk_fill(&mut cursor, 64).await.unwrap();
        assert_eq!(tail.len(), 36);
        let eof = read_chunk_fill(&mut cursor, 64).await.unwrap();
        assert!(eof.is_empty());
    }
}
