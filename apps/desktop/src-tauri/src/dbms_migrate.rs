use crate::dbms::{DbConnectionConfig, DbmsManager};
use crate::dbms_dump::{
    await_with_stop, classify_mysql_col, classify_pg_col, classify_sqlite_col,
    qualify_mysql_table, try_write_mysql_cell, write_pg_cell, write_sqlite_cell, ColKind,
    ConfigResolver, SqlDialect, STOP_CANCEL, STOP_NONE, STOP_PAUSE,
};
use futures_util::TryStreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use sqlx::{Connection, Row};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as FmtWrite;
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, Semaphore};

const BATCH_CHANNEL_CAPACITY: usize = 4;
const DEFAULT_BATCH_ROWS: usize = 1000;
const MIN_BATCH_ROWS: usize = 50;
const MAX_BATCH_ROWS: usize = 10_000;
const DEFAULT_MAX_STATEMENT_BYTES: usize = 2 * 1024 * 1024;
const MIN_MAX_STATEMENT_BYTES: usize = 256 * 1024;
const MAX_MAX_STATEMENT_BYTES: usize = 16 * 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const QUERY_TIMEOUT: Duration = Duration::from_secs(60);
const DATA_EXEC_TIMEOUT: Duration = Duration::from_secs(120);
const STREAM_NEXT_TIMEOUT: Duration = Duration::from_secs(120);
const PROGRESS_EMIT_INTERVAL_MS: u64 = 150;
const MAX_DIAGNOSTIC_ITEMS: usize = 500;
const MAX_AUTO_RETRIES: u32 = 3;

/// Ensures a spawned consumer task is aborted if the producer future errors or is dropped early.
struct AbortOnDrop<T>(Option<tokio::task::JoinHandle<T>>);

impl<T> AbortOnDrop<T> {
    fn new(handle: tokio::task::JoinHandle<T>) -> Self {
        Self(Some(handle))
    }

    fn abort_now(&mut self) {
        if let Some(h) = self.0.as_ref() {
            h.abort();
        }
    }

    fn take(&mut self) -> Option<tokio::task::JoinHandle<T>> {
        self.0.take()
    }
}

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        if let Some(h) = self.0.take() {
            h.abort();
        }
    }
}

/// Ensures active migration registry entry is always removed on exit/panic.
struct UnregisterGuard {
    migrate_id: String,
    epoch: u64,
    active: bool,
}

impl UnregisterGuard {
    fn new(migrate_id: String, epoch: u64) -> Self {
        Self {
            migrate_id,
            epoch,
            active: true,
        }
    }

    fn release(&mut self) {
        if self.active {
            self.active = false;
            unregister_migration_if_matches(&self.migrate_id, self.epoch);
        }
    }
}

impl Drop for UnregisterGuard {
    fn drop(&mut self) {
        self.release();
    }
}

fn push_bounded(list: &mut Vec<String>, msg: String) {
    if list.len() < MAX_DIAGNOSTIC_ITEMS {
        list.push(msg);
    } else if list.len() == MAX_DIAGNOSTIC_ITEMS {
        list.push("... (pesan tambahan dipangkas karena melebihi batas)".to_string());
    }
}

fn dedup_preserve_order(items: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if seen.insert(item.clone()) {
            out.push(item.clone());
        }
    }
    out
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateObjectItem {
    pub name: String,
    pub object_type: String,
    pub extra: Option<String>,
    pub estimated_rows: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateObjectsSummary {
    pub engine: String,
    pub database: String,
    pub tables: Vec<DbMigrateObjectItem>,
    pub views: Vec<DbMigrateObjectItem>,
    pub triggers: Vec<DbMigrateObjectItem>,
    pub routines: Vec<DbMigrateObjectItem>,
    pub events: Vec<DbMigrateObjectItem>,
    pub supports_routines: bool,
    pub supports_events: bool,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateRoutineRef {
    pub name: String,
    /// "FUNCTION" | "PROCEDURE"
    pub kind: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateRequest {
    pub migrate_id: String,
    pub window_key: String,
    pub source_db: Option<String>,
    pub target_db: Option<String>,
    pub tables: Vec<String>,
    #[serde(default)]
    pub table_row_hints: HashMap<String, i64>,
    #[serde(default)]
    pub views: Vec<String>,
    #[serde(default)]
    pub triggers: Vec<String>,
    #[serde(default)]
    pub routines: Vec<DbMigrateRoutineRef>,
    #[serde(default)]
    pub events: Vec<String>,
    /// "structure_and_data" | "structure_only" | "data_only"
    pub data_mode: String,
    /// "drop_recreate" | "truncate" | "append" | "append_ignore" | "skip_existing"
    pub conflict_mode: String,
    pub disable_fk_checks: bool,
    pub strip_definer: bool,
    pub reset_pg_sequences: bool,
    pub create_target_db: bool,
    pub continue_on_error: bool,
    #[serde(default)]
    pub concurrency: Option<usize>,
    #[serde(default)]
    pub batch_rows: Option<usize>,
    #[serde(default)]
    pub max_statement_bytes: Option<usize>,
    #[serde(default)]
    pub resume: Option<bool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateObjectLog {
    pub phase: String,
    pub object_type: String,
    pub name: String,
    /// "ok" | "skipped" | "warning" | "error"
    pub status: String,
    pub rows: u64,
    pub message: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateProgressEvent {
    pub migrate_id: String,
    pub window_key: String,
    #[serde(default)]
    pub run_epoch: u64,
    #[serde(default)]
    pub event_seq: u64,
    pub phase: String,
    pub current_object: String,
    pub completed_objects: usize,
    pub total_objects: usize,
    pub migrated_rows: u64,
    pub estimated_total_rows: u64,
    pub bytes_streamed: u64,
    pub elapsed_ms: u64,
    pub rows_per_sec: u64,
    pub percent: u8,
    /// "running" | "reconnecting" | "paused" | "completed" | "cancelled" | "error"
    pub status: String,
    pub retry_attempt: u32,
    pub max_retries: u32,
    pub can_resume: bool,
    pub message: String,
    pub object_log: Option<DbMigrateObjectLog>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateSummary {
    pub migrate_id: String,
    pub tables_migrated: usize,
    pub views_migrated: usize,
    pub triggers_migrated: usize,
    pub routines_migrated: usize,
    pub events_migrated: usize,
    pub total_rows: u64,
    pub bytes_streamed: u64,
    pub elapsed_ms: u64,
    pub rows_per_sec: u64,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

pub type MigrateProgressCallback = Arc<dyn Fn(DbMigrateProgressEvent) + Send + Sync>;

// --- Epoch-guarded registry & in-memory resume state ---

static MIGRATE_EPOCH_SEQ: AtomicU64 = AtomicU64::new(1);

fn active_migrations() -> &'static Mutex<HashMap<String, (u64, Arc<AtomicU8>)>> {
    static MAP: OnceLock<Mutex<HashMap<String, (u64, Arc<AtomicU8>)>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Default, Clone)]
struct MigrateResumeState {
    completed_ddl_tables: HashSet<String>,
    completed_data_tables: HashSet<String>,
    skipped_tables: HashSet<String>,
    completed_routines: HashSet<String>,
    completed_views: HashSet<String>,
    completed_triggers: HashSet<String>,
    completed_events: HashSet<String>,
    deferred_indexes: Vec<(String, String)>,
    deferred_fks: Vec<(String, String, String)>,
    tables_migrated: usize,
    views_migrated: usize,
    triggers_migrated: usize,
    routines_migrated: usize,
    events_migrated: usize,
    migrated_rows: u64,
    bytes_streamed: u64,
    completed_objects: usize,
    elapsed_before_resume_ms: u64,
}

fn resume_states() -> &'static Mutex<HashMap<String, MigrateResumeState>> {
    static MAP: OnceLock<Mutex<HashMap<String, MigrateResumeState>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn register_migration(migrate_id: &str) -> Result<(u64, Arc<AtomicU8>), String> {
    let mut guard = active_migrations().lock();
    if guard.contains_key(migrate_id) {
        return Err("Job migrasi ini masih berjalan.".to_string());
    }
    let epoch = MIGRATE_EPOCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let signal = Arc::new(AtomicU8::new(STOP_NONE));
    guard.insert(migrate_id.to_string(), (epoch, signal.clone()));
    Ok((epoch, signal))
}

pub fn unregister_migration_if_matches(migrate_id: &str, epoch: u64) {
    let mut guard = active_migrations().lock();
    if let Some((cur, _)) = guard.get(migrate_id) {
        if *cur == epoch {
            guard.remove(migrate_id);
        }
    }
}

pub fn stop_migration(migrate_id: &str, cancel: bool) -> bool {
    let guard = active_migrations().lock();
    if let Some((_, sig)) = guard.get(migrate_id) {
        let next = if cancel { STOP_CANCEL } else { STOP_PAUSE };
        sig.fetch_max(next, Ordering::SeqCst);
        return true;
    }
    false
}

pub fn clear_migration_resume_state(migrate_id: &str) {
    resume_states().lock().remove(migrate_id);
}

pub fn has_migration_resume_state(migrate_id: &str) -> bool {
    resume_states().lock().contains_key(migrate_id)
}

fn save_resume_state(migrate_id: &str, state: &MigrateResumeState) {
    resume_states()
        .lock()
        .insert(migrate_id.to_string(), state.clone());
}

fn load_resume_state(migrate_id: &str) -> Option<MigrateResumeState> {
    resume_states().lock().get(migrate_id).cloned()
}

// --- Validation helpers ---

fn effective_db_name(cfg: &DbConnectionConfig, override_db: Option<&str>) -> String {
    override_db
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| cfg.database.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .or_else(|| cfg.sqlite_path.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or("")
        .to_string()
}

fn strip_win_verbatim_prefix(s: String) -> String {
    if cfg!(windows) {
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{}", rest);
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return rest.to_string();
        }
    }
    s
}

fn normalize_sqlite_path_key(path: &str) -> String {
    let trimmed = path.trim();
    let p = Path::new(trimmed);
    let resolved = if let Ok(canon) = std::fs::canonicalize(p) {
        strip_win_verbatim_prefix(canon.to_string_lossy().to_string())
    } else if let (Some(parent), Some(fname)) = (p.parent(), p.file_name()) {
        let base = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        if let Ok(canon_parent) = std::fs::canonicalize(base) {
            strip_win_verbatim_prefix(canon_parent.join(fname).to_string_lossy().to_string())
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };
    let s = resolved.replace('\\', "/");
    if cfg!(windows) {
        s.to_ascii_lowercase()
    } else {
        s
    }
}

fn normalize_host_key(raw: Option<&str>) -> String {
    let mut h = raw.unwrap_or("").trim().to_ascii_lowercase();
    if h.is_empty() {
        return "127.0.0.1".to_string();
    }
    if let Some(stripped) = h.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        h = stripped.to_string();
    }
    while h.ends_with('.') && h.len() > 1 {
        h.pop();
    }
    if h == "localhost" {
        return "127.0.0.1".to_string();
    }
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        match ip {
            std::net::IpAddr::V4(v4) => {
                if v4.is_loopback() {
                    return "127.0.0.1".to_string();
                }
                return v4.to_string();
            }
            std::net::IpAddr::V6(v6) => {
                if v6.is_loopback() {
                    return "127.0.0.1".to_string();
                }
                if let Some(v4) = v6.to_ipv4_mapped() {
                    if v4.is_loopback() {
                        return "127.0.0.1".to_string();
                    }
                    return v4.to_string();
                }
                return v6.to_string();
            }
        }
    }
    h
}

fn normalize_ssh_key(cfg: &DbConnectionConfig) -> Option<String> {
    if cfg.ssh_tunnel_enabled != Some(true) {
        return None;
    }
    cfg.ssh_session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

pub(crate) fn validate_same_engine_and_target(
    source: &DbConnectionConfig,
    source_db: Option<&str>,
    target: &DbConnectionConfig,
    target_db: Option<&str>,
) -> Result<(SqlDialect, String, String), String> {
    let src_dialect = SqlDialect::from_engine(&source.engine).map_err(|_| {
        format!(
            "Engine sumber '{}' belum didukung untuk migrasi langsung.",
            source.engine
        )
    })?;
    let tgt_dialect = SqlDialect::from_engine(&target.engine).map_err(|_| {
        format!(
            "Engine target '{}' belum didukung untuk migrasi langsung.",
            target.engine
        )
    })?;
    if src_dialect != tgt_dialect {
        return Err(format!(
            "Migrasi tahap 1 hanya mendukung engine yang sama (sumber: {}, target: {}).",
            source.engine, target.engine
        ));
    }

    let src_name = effective_db_name(source, source_db);
    let tgt_name = effective_db_name(target, target_db);

    if src_dialect == SqlDialect::Sqlite {
        let src_path = source_db
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                source
                    .sqlite_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .ok_or_else(|| "Path file SQLite sumber belum ditentukan.".to_string())?;
        let tgt_path = target_db
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                target
                    .sqlite_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .ok_or_else(|| "Path file SQLite target belum ditentukan.".to_string())?;

        if normalize_sqlite_path_key(src_path) == normalize_sqlite_path_key(tgt_path) {
            return Err(
                "File SQLite sumber dan target sama persis. Pilih file target yang berbeda."
                    .to_string(),
            );
        }
        return Ok((src_dialect, src_path.to_string(), tgt_path.to_string()));
    }

    if src_name.is_empty() {
        return Err("Database sumber belum dipilih.".to_string());
    }
    if tgt_name.is_empty() {
        return Err("Database target belum dipilih.".to_string());
    }

    let default_port = match src_dialect {
        SqlDialect::Postgres => 5432,
        _ => 3306,
    };
    let same_conn = source.id == target.id;
    let same_endpoint = normalize_host_key(source.host.as_deref())
        == normalize_host_key(target.host.as_deref())
        && source.port.unwrap_or(default_port) == target.port.unwrap_or(default_port)
        && normalize_ssh_key(source) == normalize_ssh_key(target);

    // Exact match here so Linux MySQL with lower_case_table_names=0 allows AppDB -> appdb.
    // run_mysql_migration additionally checks @@lower_case_table_names at runtime.
    let same_db = src_name == tgt_name;

    if (same_conn || same_endpoint) && same_db {
        return Err(format!(
            "Sumber dan target mengarah ke database yang sama ('{}'). Pilih koneksi atau nama database target yang berbeda.",
            tgt_name
        ));
    }

    Ok((src_dialect, src_name, tgt_name))
}

fn is_valid_mysql_ident_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Safely strips a MySQL/MariaDB `DEFINER = ...` clause from a DDL header
/// without touching string literals, regular comments, or object body,
/// and preserving versioned comment wrappers (`/*!50017 ... */`).
pub fn strip_mysql_definer(sql: &str) -> String {
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut in_version_comment = false;

    while i + 7 <= len {
        // Line comment: -- (to newline) or # (to newline)
        if (bytes[i] == b'-' && i + 1 < len && bytes[i + 1] == b'-') || bytes[i] == b'#' {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment: /* ... */ (enter versioned comments /*!NNNNN ... */)
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            if i + 2 < len && bytes[i + 2] == b'!' {
                i += 3;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                in_version_comment = true;
                continue;
            }
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        if in_version_comment && bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
            in_version_comment = false;
            i += 2;
            continue;
        }
        // Respect quotes / backticks while scanning header
        match bytes[i] {
            b'\'' | b'"' => {
                let q = bytes[i];
                i += 1;
                while i < len {
                    if bytes[i] == q {
                        if i + 1 < len && bytes[i + 1] == q {
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    if bytes[i] == b'\\' && i + 1 < len {
                        i += 2;
                        continue;
                    }
                    i += 1;
                }
                continue;
            }
            b'`' => {
                i += 1;
                while i < len {
                    if bytes[i] == b'`' {
                        if i + 1 < len && bytes[i + 1] == b'`' {
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            _ => {}
        }

        let prev_ok = i == 0
            || bytes[i - 1].is_ascii_whitespace()
            || (in_version_comment && (bytes[i - 1].is_ascii_digit() || bytes[i - 1] == b'!'))
            || (i >= 2 && bytes[i - 2] == b'*' && bytes[i - 1] == b'/');
        if prev_ok && bytes[i..].len() >= 7 && bytes[i..i + 7].eq_ignore_ascii_case(b"DEFINER") {
            let mut j = i + 7;
            while j < len && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < len && bytes[j] == b'=' {
                j += 1;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                j = consume_definer_token(bytes, j);
                // Handle optional whitespace before () in CURRENT_USER ()
                let mut k = j;
                while k < len && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < len && bytes[k] == b'(' {
                    k += 1;
                    while k < len && bytes[k] != b')' {
                        k += 1;
                    }
                    if k < len {
                        k += 1;
                    }
                    j = k;
                }
                // Handle optional @host part
                let mut a = j;
                while a < len && bytes[a].is_ascii_whitespace() {
                    a += 1;
                }
                if a < len && bytes[a] == b'@' {
                    a += 1;
                    while a < len && bytes[a].is_ascii_whitespace() {
                        a += 1;
                    }
                    j = consume_definer_token(bytes, a);
                }
                // Consume trailing whitespace, but keep versioned comment closer */
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                let mut out = String::with_capacity(sql.len());
                out.push_str(&sql[..i]);
                let next_is_closer = j + 1 < len && bytes[j] == b'*' && bytes[j + 1] == b'/';
                if i > 0
                    && !out.ends_with(|c: char| c.is_ascii_whitespace())
                    && j < len
                    && !next_is_closer
                {
                    out.push(' ');
                }
                out.push_str(&sql[j..]);
                return out;
            }
        }

        // Stop scanning once we hit DDL body starters so we never alter body text
        if prev_ok {
            for kw in [b"VIEW" as &[u8], b"TRIGGER", b"PROCEDURE", b"FUNCTION", b"EVENT"] {
                let klen = kw.len();
                if i + klen <= len
                    && bytes[i..i + klen].eq_ignore_ascii_case(kw)
                    && (i + klen == len
                        || bytes[i + klen].is_ascii_whitespace()
                        || bytes[i + klen] == b'/'
                        || bytes[i + klen] == b'`')
                {
                    return sql.to_string();
                }
            }
        }

        i += 1;
    }

    sql.to_string()
}

fn consume_definer_token(bytes: &[u8], mut j: usize) -> usize {
    let len = bytes.len();
    if j >= len {
        return j;
    }
    match bytes[j] {
        b'`' | b'\'' | b'"' => {
            let q = bytes[j];
            j += 1;
            while j < len {
                if bytes[j] == q {
                    if j + 1 < len && bytes[j + 1] == q {
                        j += 2;
                        continue;
                    }
                    j += 1;
                    break;
                }
                if bytes[j] == b'\\' && q != b'`' && j + 1 < len {
                    j += 2;
                    continue;
                }
                j += 1;
            }
            j
        }
        _ => {
            while j < len
                && !bytes[j].is_ascii_whitespace()
                && bytes[j] != b'@'
                && bytes[j] != b';'
                && bytes[j] != b','
                && bytes[j] != b')'
            {
                if bytes[j] == b'*' && j + 1 < len && bytes[j + 1] == b'/' {
                    break;
                }
                if bytes[j] == b'(' {
                    j += 1;
                    while j < len && bytes[j] != b')' {
                        j += 1;
                    }
                    if j < len {
                        j += 1;
                    }
                    break;
                }
                j += 1;
            }
            j
        }
    }
}

/// Rewrites backtick-qualified `` `src_db`. `` references to `` `tgt_db`. ``
/// outside string literals and SQL comments.
pub fn rewrite_mysql_view_schema(sql: &str, src_db: &str, tgt_db: &str) -> String {
    if src_db.is_empty() || tgt_db.is_empty() || src_db == tgt_db {
        return sql.to_string();
    }
    let q_src = SqlDialect::MySql.quote_ident(src_db);
    let q_tgt = SqlDialect::MySql.quote_ident(tgt_db);
    let src_bytes = q_src.as_bytes();
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(sql.len() + 16);
    let mut i = 0usize;

    while i < len {
        // Line comment
        if (bytes[i] == b'-' && i + 1 < len && bytes[i + 1] == b'-') || bytes[i] == b'#' {
            let start = i;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push_str(&sql[start..i]);
            continue;
        }
        // Block comment (non-versioned)
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            if i + 2 < len && bytes[i + 2] == b'!' {
                out.push_str("/*!");
                i += 3;
                continue;
            }
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            out.push_str(&sql[start..i]);
            continue;
        }
        // Single/double-quoted string literal
        if bytes[i] == b'\'' || bytes[i] == b'"' {
            let q = bytes[i];
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == q {
                    if i + 1 < len && bytes[i + 1] == q {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                i += 1;
            }
            out.push_str(&sql[start..i]);
            continue;
        }
        // Backtick identifier
        if bytes[i] == b'`' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'`' {
                    if i + 1 < len && bytes[i + 1] == b'`' {
                        i += 2;
                        continue;
                    }
                    i += 1;
                    break;
                }
                i += 1;
            }
            let ident_slice = &bytes[start..i];
            let mut k = i;
            while k < len && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            if ident_slice.eq_ignore_ascii_case(src_bytes) && k < len && bytes[k] == b'.' {
                out.push_str(&q_tgt);
            } else {
                out.push_str(&sql[start..i]);
            }
            continue;
        }

        let ch = sql[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn is_transient_err(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    // Do not retry on our own local batch execution timeout: the query may still be running on target.
    if lower.contains("timeout database (") {
        return false;
    }
    lower.contains("broken pipe")
        || lower.contains("connection reset")
        || lower.contains("connection closed")
        || lower.contains("unexpected eof")
        || lower.contains("early eof")
        || lower.contains("lost connection")
        || lower.contains("server has gone away")
        || lower.contains("pool timed out")
        || lower.contains("timed out")
}

async fn await_stream_next<F, T>(
    stop_signal: &Arc<AtomicU8>,
    timeout_dur: Duration,
    label: &str,
    fut: F,
) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, sqlx::Error>>,
{
    let started = Instant::now();
    tokio::pin!(fut);
    loop {
        if stop_signal.load(Ordering::SeqCst) != STOP_NONE {
            return Err("STOPPED".to_string());
        }
        let elapsed = started.elapsed();
        if elapsed >= timeout_dur {
            return Err(format!(
                "Timeout ({} dtk) saat {}.",
                timeout_dur.as_secs(),
                label
            ));
        }
        let tick = Duration::from_millis(200).min(timeout_dur - elapsed);
        match tokio::time::timeout(tick, &mut fut).await {
            Ok(Ok(v)) => return Ok(v),
            Ok(Err(e)) => return Err(format!("Gagal {}: {}", label, e)),
            Err(_) => continue,
        }
    }
}

async fn sleep_with_stop(stop_signal: &Arc<AtomicU8>, dur: Duration) -> Result<(), String> {
    let deadline = Instant::now() + dur;
    loop {
        check_stop(stop_signal)?;
        let now = Instant::now();
        if now >= deadline {
            return Ok(());
        }
        let step = Duration::from_millis(100).min(deadline - now);
        tokio::time::sleep(step).await;
    }
}

fn with_db(cfg: &DbConnectionConfig, db_name: &str) -> DbConnectionConfig {
    let mut c = cfg.clone();
    if c.engine.trim().eq_ignore_ascii_case("sqlite") {
        c.sqlite_path = Some(db_name.to_string());
    } else if !db_name.trim().is_empty() {
        c.database = Some(db_name.to_string());
    } else {
        c.database = None;
    }
    c
}

async fn connect_mysql_pool(
    cfg: &DbConnectionConfig,
    max_conns: u32,
    disable_fk_checks: bool,
    disable_unique_checks: bool,
    is_target: bool,
) -> Result<(sqlx::MySqlPool, Option<String>), String> {
    let opts = DbmsManager::build_mysql_connect_options(cfg)?;
    let session_warn: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let warn_hook = session_warn.clone();
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(max_conns.max(1))
        .acquire_timeout(CONNECT_TIMEOUT)
        .after_connect(move |conn, _meta| {
            let wslot = warn_hook.clone();
            Box::pin(async move {
                if let Err(e) = sqlx::query("SET SESSION time_zone = '+00:00'")
                    .execute(&mut *conn)
                    .await
                {
                    let mut g = wslot.lock();
                    if g.is_none() {
                        *g = Some(format!("Gagal mengatur time_zone UTC di MySQL: {}", e));
                    }
                }
                if is_target {
                    // Append NO_AUTO_VALUE_ON_ZERO instead of wiping STRICT_TRANS_TABLES / other modes.
                    if let Err(e) = sqlx::query(
                        "SET SESSION sql_mode = CONCAT_WS(',', NULLIF(@@SESSION.sql_mode, ''), 'NO_AUTO_VALUE_ON_ZERO')",
                    )
                    .execute(&mut *conn)
                    .await
                    {
                        let mut g = wslot.lock();
                        if g.is_none() {
                            *g = Some(format!("Gagal menambahkan NO_AUTO_VALUE_ON_ZERO ke sql_mode: {}", e));
                        }
                    }
                    if disable_unique_checks {
                        if let Err(e) = sqlx::query("SET SESSION UNIQUE_CHECKS = 0")
                            .execute(&mut *conn)
                            .await
                        {
                            let mut g = wslot.lock();
                            if g.is_none() {
                                *g = Some(format!("Gagal menonaktifkan UNIQUE_CHECKS: {}", e));
                            }
                        }
                    }
                    if disable_fk_checks {
                        if let Err(e) = sqlx::query("SET SESSION FOREIGN_KEY_CHECKS = 0")
                            .execute(&mut *conn)
                            .await
                        {
                            let mut g = wslot.lock();
                            if g.is_none() {
                                *g = Some(format!("Gagal menonaktifkan FOREIGN_KEY_CHECKS: {}", e));
                            }
                        }
                    }
                }
                Ok(())
            })
        })
        .connect_with(opts)
        .await
        .map_err(|e| format!("Gagal konek MySQL: {}", e))?;
    let warn = session_warn.lock().take();
    Ok((pool, warn))
}

async fn connect_pg_pool(
    cfg: &DbConnectionConfig,
    max_conns: u32,
    disable_fk_checks: bool,
    is_target: bool,
) -> Result<(sqlx::PgPool, Option<String>), String> {
    let url = DbmsManager::build_pg_url(cfg);
    let fk_warning: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let fk_warning_hook = fk_warning.clone();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(max_conns.max(1))
        .acquire_timeout(CONNECT_TIMEOUT)
        .after_connect(move |conn, _meta| {
            let warn_slot = fk_warning_hook.clone();
            Box::pin(async move {
                let _ = sqlx::query("SET TIME ZONE 'UTC'").execute(&mut *conn).await;
                if is_target && disable_fk_checks {
                    if let Err(e) = sqlx::query("SET session_replication_role = 'replica'")
                        .execute(&mut *conn)
                        .await
                    {
                        let mut g = warn_slot.lock();
                        if g.is_none() {
                            *g = Some(format!(
                                "Tidak bisa mengaktifkan session_replication_role='replica' ({}). Untuk tabel baru, FK ditunda hingga data selesai; pada tabel lama, trigger/FK tetap aktif.",
                                e
                            ));
                        }
                    }
                }
                Ok(())
            })
        })
        .connect(&url)
        .await
        .map_err(|e| format!("Gagal konek PostgreSQL: {}", e))?;
    let warn = fk_warning.lock().take();
    Ok((pool, warn))
}

async fn connect_sqlite_pool(
    path: &str,
    create_if_missing: bool,
    disable_fk_checks: bool,
    is_target: bool,
) -> Result<sqlx::SqlitePool, String> {
    if !create_if_missing && !Path::new(path).exists() {
        return Err(format!("File SQLite '{}' tidak ditemukan.", path));
    }
    if create_if_missing {
        if let Some(parent) = Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| {
                    format!("Gagal membuat folder SQLite '{}': {}", parent.display(), e)
                })?;
            }
        }
    }
    let opts = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(create_if_missing)
        .read_only(!is_target);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .acquire_timeout(CONNECT_TIMEOUT)
        .after_connect(move |conn, _meta| {
            Box::pin(async move {
                let _ = sqlx::query("PRAGMA busy_timeout = 10000")
                    .execute(&mut *conn)
                    .await;
                if is_target {
                    if disable_fk_checks {
                        let _ = sqlx::query("PRAGMA foreign_keys = OFF")
                            .execute(&mut *conn)
                            .await;
                    }
                    let _ = sqlx::query("PRAGMA synchronous = NORMAL")
                        .execute(&mut *conn)
                        .await;
                }
                Ok(())
            })
        })
        .connect_with(opts)
        .await
        .map_err(|e| format!("Gagal konek SQLite '{}': {}", path, e))?;
    Ok(pool)
}

async fn ensure_mysql_target_db(
    src_pool: &sqlx::MySqlPool,
    src_db: &str,
    target_cfg: &DbConnectionConfig,
    target_db: &str,
) -> Result<(), String> {
    // If target user already has access to the existing DB, avoid requiring CREATE privilege.
    if let Ok((test_pool, _)) =
        connect_mysql_pool(&with_db(target_cfg, target_db), 1, false, false, false).await
    {
        test_pool.close().await;
        return Ok(());
    }

    let mut no_db = target_cfg.clone();
    no_db.database = None;
    let (pool, _) = connect_mysql_pool(&no_db, 1, false, false, false).await?;

    let charset_row: Option<(String, String)> = sqlx::query_as(
        "SELECT DEFAULT_CHARACTER_SET_NAME, DEFAULT_COLLATION_NAME
         FROM information_schema.SCHEMATA
         WHERE SCHEMA_NAME = ?",
    )
    .bind(src_db)
    .fetch_optional(src_pool)
    .await
    .ok()
    .flatten();

    let q_db = SqlDialect::MySql.quote_ident(target_db);
    let create_sql = match charset_row {
        Some((cs, coll))
            if is_valid_mysql_ident_token(&cs) && is_valid_mysql_ident_token(&coll) =>
        {
            format!(
                "CREATE DATABASE IF NOT EXISTS {} CHARACTER SET {} COLLATE {}",
                q_db, cs, coll
            )
        }
        _ => format!(
            "CREATE DATABASE IF NOT EXISTS {} CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci",
            q_db
        ),
    };
    let res = tokio::time::timeout(QUERY_TIMEOUT, sqlx::query(create_sql.as_str()).execute(&pool))
        .await
        .map_err(|_| format!("Timeout membuat database target '{}'.", target_db))?
        .map_err(|e| format!("Gagal membuat database target '{}': {}", target_db, e));
    pool.close().await;
    res.map(|_| ())
}

async fn ensure_pg_target_db(
    target_cfg: &DbConnectionConfig,
    target_db: &str,
) -> Result<(), String> {
    // If target DB already exists and is accessible, avoid requiring maintenance DB access.
    if let Ok((test_pool, _)) =
        connect_pg_pool(&with_db(target_cfg, target_db), 1, false, false).await
    {
        test_pool.close().await;
        return Ok(());
    }

    let mut maint = target_cfg.clone();
    maint.database = Some("postgres".to_string());
    let url = DbmsManager::build_pg_url(&maint);
    let mut conn = tokio::time::timeout(CONNECT_TIMEOUT, sqlx::PgConnection::connect(&url))
        .await
        .map_err(|_| "Timeout koneksi ke DB maintenance PostgreSQL 'postgres'.".to_string())?
        .map_err(|e| format!("Gagal konek ke DB maintenance 'postgres': {}", e))?;
    let exists: Option<(i32,)> = tokio::time::timeout(
        QUERY_TIMEOUT,
        sqlx::query_as("SELECT 1 FROM pg_database WHERE datname = $1")
            .bind(target_db)
            .fetch_optional(&mut conn),
    )
    .await
    .map_err(|_| format!("Timeout memeriksa database target '{}'.", target_db))?
    .map_err(|e| format!("Gagal memeriksa database target '{}': {}", target_db, e))?;
    if exists.is_none() {
        let q_db = SqlDialect::Postgres.quote_ident(target_db);
        let sql = format!("CREATE DATABASE {}", q_db);
        tokio::time::timeout(QUERY_TIMEOUT, sqlx::query(sql.as_str()).execute(&mut conn))
            .await
            .map_err(|_| format!("Timeout membuat database target '{}'.", target_db))?
            .map_err(|e| format!("Gagal membuat database target '{}': {}", target_db, e))?;
    }
    let _ = conn.close().await;
    Ok(())
}

// --- Object inspection ---

pub async fn inspect_migrate_objects(
    cfg: &DbConnectionConfig,
    db_name: Option<&str>,
) -> Result<DbMigrateObjectsSummary, String> {
    let dialect = SqlDialect::from_engine(&cfg.engine)?;
    let effective_db = effective_db_name(cfg, db_name);

    match dialect {
        SqlDialect::MySql => {
            if effective_db.is_empty() {
                return Err("Pilih database sumber terlebih dahulu.".to_string());
            }
            let c = with_db(cfg, &effective_db);
            let (pool, _) = connect_mysql_pool(&c, 4, false, false, false).await?;
            let res = inspect_mysql_objects(&pool, &effective_db).await;
            pool.close().await;
            res
        }
        SqlDialect::Postgres => {
            if effective_db.is_empty() {
                return Err("Pilih database sumber terlebih dahulu.".to_string());
            }
            let c = with_db(cfg, &effective_db);
            let (pool, _) = connect_pg_pool(&c, 4, false, false).await?;
            let res = inspect_pg_objects(&pool, &effective_db).await;
            pool.close().await;
            res
        }
        SqlDialect::Sqlite => {
            if effective_db.is_empty() {
                return Err("Path file SQLite sumber belum ditentukan.".to_string());
            }
            let pool = connect_sqlite_pool(&effective_db, false, false, false).await?;
            let res = inspect_sqlite_objects(&pool, &effective_db).await;
            pool.close().await;
            res
        }
    }
}

async fn inspect_mysql_objects(
    pool: &sqlx::MySqlPool,
    db_name: &str,
) -> Result<DbMigrateObjectsSummary, String> {
    let tables_fut = sqlx::query(
        "SELECT TABLE_NAME, TABLE_ROWS
         FROM information_schema.TABLES
         WHERE TABLE_SCHEMA = ? AND TABLE_TYPE = 'BASE TABLE'
         ORDER BY TABLE_NAME",
    )
    .bind(db_name)
    .fetch_all(pool);
    let views_fut = sqlx::query(
        "SELECT TABLE_NAME
         FROM information_schema.VIEWS
         WHERE TABLE_SCHEMA = ?
         ORDER BY TABLE_NAME",
    )
    .bind(db_name)
    .fetch_all(pool);
    let trigs_fut = sqlx::query(
        "SELECT TRIGGER_NAME, EVENT_OBJECT_TABLE
         FROM information_schema.TRIGGERS
         WHERE TRIGGER_SCHEMA = ?
         ORDER BY TRIGGER_NAME",
    )
    .bind(db_name)
    .fetch_all(pool);
    let routines_fut = sqlx::query(
        "SELECT ROUTINE_NAME, ROUTINE_TYPE
         FROM information_schema.ROUTINES
         WHERE ROUTINE_SCHEMA = ?
         ORDER BY ROUTINE_TYPE, ROUTINE_NAME",
    )
    .bind(db_name)
    .fetch_all(pool);
    let events_fut = sqlx::query(
        "SELECT EVENT_NAME, STATUS
         FROM information_schema.EVENTS
         WHERE EVENT_SCHEMA = ?
         ORDER BY EVENT_NAME",
    )
    .bind(db_name)
    .fetch_all(pool);

    let (table_res, view_res, trig_res, routine_res, event_res) =
        tokio::join!(tables_fut, views_fut, trigs_fut, routines_fut, events_fut);

    let table_rows = table_res.map_err(|e| format!("Gagal membaca daftar tabel MySQL: {}", e))?;
    let mut warnings = Vec::new();

    let tables = table_rows
        .into_iter()
        .map(|r| {
            let name = get_mysql_str(&r, 0);
            let est: Option<i64> = r
                .try_get::<i64, _>(1)
                .ok()
                .or_else(|| r.try_get::<u64, _>(1).ok().and_then(|v| i64::try_from(v).ok()));
            DbMigrateObjectItem {
                name,
                object_type: "TABLE".to_string(),
                extra: None,
                estimated_rows: est,
            }
        })
        .collect();

    let views = match view_res {
        Ok(rows) => rows
            .into_iter()
            .map(|r| DbMigrateObjectItem {
                name: get_mysql_str(&r, 0),
                object_type: "VIEW".to_string(),
                extra: Some("VIEW".to_string()),
                estimated_rows: None,
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca views MySQL: {}", e));
            vec![]
        }
    };

    let triggers = match trig_res {
        Ok(rows) => rows
            .into_iter()
            .map(|r| DbMigrateObjectItem {
                name: get_mysql_str(&r, 0),
                object_type: "TRIGGER".to_string(),
                extra: Some(get_mysql_str(&r, 1)),
                estimated_rows: None,
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca triggers MySQL: {}", e));
            vec![]
        }
    };

    let routines = match routine_res {
        Ok(rows) => rows
            .into_iter()
            .map(|r| {
                let rtype = get_mysql_str(&r, 1).to_ascii_uppercase();
                DbMigrateObjectItem {
                    name: get_mysql_str(&r, 0),
                    object_type: rtype.clone(),
                    extra: Some(rtype),
                    estimated_rows: None,
                }
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca routines MySQL: {}", e));
            vec![]
        }
    };

    let events = match event_res {
        Ok(rows) => rows
            .into_iter()
            .map(|r| DbMigrateObjectItem {
                name: get_mysql_str(&r, 0),
                object_type: "EVENT".to_string(),
                extra: Some(get_mysql_str(&r, 1)),
                estimated_rows: None,
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca events MySQL: {}", e));
            vec![]
        }
    };

    Ok(DbMigrateObjectsSummary {
        engine: "mysql".to_string(),
        database: db_name.to_string(),
        tables,
        views,
        triggers,
        routines,
        events,
        supports_routines: true,
        supports_events: true,
        warnings,
    })
}

async fn inspect_pg_objects(
    pool: &sqlx::PgPool,
    db_name: &str,
) -> Result<DbMigrateObjectsSummary, String> {
    let tables_fut = sqlx::query_as::<_, (String, Option<f32>, String, bool)>(
        "SELECT c.relname, c.reltuples, c.relkind::text, c.relispartition
         FROM pg_catalog.pg_class c
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relkind IN ('r', 'p')
         ORDER BY c.relname",
    )
    .fetch_all(pool);

    let views_fut = sqlx::query_as::<_, (String, String)>(
        "SELECT c.relname, c.relkind::text
         FROM pg_catalog.pg_class c
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relkind IN ('v', 'm')
         ORDER BY c.relname",
    )
    .fetch_all(pool);

    let trigs_fut = sqlx::query_as::<_, (String, String)>(
        "SELECT t.tgname, c.relname
         FROM pg_catalog.pg_trigger t
         JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND NOT t.tgisinternal
         ORDER BY c.relname, t.tgname",
    )
    .fetch_all(pool);

    let routines_fut = sqlx::query_as::<_, (String, String)>(
        "SELECT p.proname || '(' || pg_catalog.pg_get_function_identity_arguments(p.oid) || ')',
                CASE p.prokind::text WHEN 'p' THEN 'PROCEDURE' ELSE 'FUNCTION' END
         FROM pg_catalog.pg_proc p
         JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
         LEFT JOIN pg_catalog.pg_depend d
           ON d.classid = 'pg_proc'::regclass AND d.objid = p.oid AND d.deptype = 'e'
         WHERE n.nspname = current_schema()
           AND p.prokind IN ('f', 'p')
           AND d.objid IS NULL
         ORDER BY p.prokind, p.proname, 1",
    )
    .fetch_all(pool);

    let (table_res, view_res, trig_res, routine_res) =
        tokio::join!(tables_fut, views_fut, trigs_fut, routines_fut);

    let table_rows =
        table_res.map_err(|e| format!("Gagal membaca daftar tabel PostgreSQL: {}", e))?;
    let mut warnings = Vec::new();
    let mut tables = Vec::new();
    let mut skipped_partitions = 0usize;
    for (name, est, relkind, is_partition) in table_rows {
        if is_partition || relkind == "p" {
            skipped_partitions += 1;
            continue;
        }
        tables.push(DbMigrateObjectItem {
            name,
            object_type: "TABLE".to_string(),
            extra: None,
            estimated_rows: est.filter(|v| *v >= 0.0).map(|v| v as i64),
        });
    }
    if skipped_partitions > 0 {
        push_bounded(
            &mut warnings,
            format!(
                "{} tabel/child partisi PostgreSQL dikecualikan agar tidak terduplikasi (migrasi partisi belum didukung di tahap 1).",
                skipped_partitions
            ),
        );
    }

    let views = match view_res {
        Ok(rows) => rows
            .into_iter()
            .map(|(name, kind)| DbMigrateObjectItem {
                name,
                object_type: if kind == "m" {
                    "MATERIALIZED VIEW".to_string()
                } else {
                    "VIEW".to_string()
                },
                extra: Some(if kind == "m" {
                    "MATERIALIZED VIEW".to_string()
                } else {
                    "VIEW".to_string()
                }),
                estimated_rows: None,
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca views PG: {}", e));
            vec![]
        }
    };

    let triggers = match trig_res {
        Ok(rows) => rows
            .into_iter()
            .map(|(name, tbl)| DbMigrateObjectItem {
                name: format!("{}::{}", tbl, name),
                object_type: "TRIGGER".to_string(),
                extra: Some(tbl),
                estimated_rows: None,
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca triggers PG: {}", e));
            vec![]
        }
    };

    let routines = match routine_res {
        Ok(rows) => rows
            .into_iter()
            .map(|(sig, kind)| DbMigrateObjectItem {
                name: sig,
                object_type: kind.clone(),
                extra: Some(kind),
                estimated_rows: None,
            })
            .collect(),
        Err(_) => {
            // Fallback for PostgreSQL <= 10 where pg_proc.prokind does not exist
            match sqlx::query_as::<_, (String,)>(
                "SELECT p.proname || '(' || pg_catalog.pg_get_function_identity_arguments(p.oid) || ')'
                 FROM pg_catalog.pg_proc p
                 JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
                 LEFT JOIN pg_catalog.pg_depend d
                   ON d.classid = 'pg_proc'::regclass AND d.objid = p.oid AND d.deptype = 'e'
                 WHERE n.nspname = current_schema() AND NOT p.proisagg AND d.objid IS NULL
                 ORDER BY p.proname, 1",
            )
            .fetch_all(pool)
            .await
            {
                Ok(rows) => rows
                    .into_iter()
                    .map(|(sig,)| DbMigrateObjectItem {
                        name: sig,
                        object_type: "FUNCTION".to_string(),
                        extra: Some("FUNCTION".to_string()),
                        estimated_rows: None,
                    })
                    .collect(),
                Err(e) => {
                    push_bounded(&mut warnings, format!("Gagal membaca routines PG: {}", e));
                    vec![]
                }
            }
        }
    };

    Ok(DbMigrateObjectsSummary {
        engine: "postgres".to_string(),
        database: db_name.to_string(),
        tables,
        views,
        triggers,
        routines,
        events: vec![],
        supports_routines: true,
        supports_events: false,
        warnings,
    })
}

fn is_sqlite_virtual_shadow_table(name: &str, virtual_prefixes: &[String]) -> bool {
    let lower = name.to_ascii_lowercase();
    for vt in virtual_prefixes {
        let p = format!("{}_", vt.to_ascii_lowercase());
        if let Some(suffix) = lower.strip_prefix(&p) {
            if matches!(
                suffix,
                "config"
                    | "content"
                    | "data"
                    | "docsize"
                    | "idx"
                    | "segments"
                    | "segdir"
                    | "stat"
                    | "node"
                    | "parent"
                    | "rowid"
            ) {
                return true;
            }
        }
    }
    false
}

async fn inspect_sqlite_objects(
    pool: &sqlx::SqlitePool,
    db_name: &str,
) -> Result<DbMigrateObjectsSummary, String> {
    let table_rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT name, sql FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| format!("Gagal membaca daftar tabel SQLite: {}", e))?;

    let mut warnings = Vec::new();
    let virtual_tables: Vec<String> = table_rows
        .iter()
        .filter(|(_, sql)| {
            sql.as_deref()
                .map(|s| s.trim_start().to_ascii_uppercase().starts_with("CREATE VIRTUAL TABLE"))
                .unwrap_or(false)
        })
        .map(|(n, _)| n.clone())
        .collect();

    let mut tables = Vec::new();
    let mut skipped_virtual = 0usize;
    for (name, sql) in table_rows {
        let is_virt = sql
            .as_deref()
            .map(|s| s.trim_start().to_ascii_uppercase().starts_with("CREATE VIRTUAL TABLE"))
            .unwrap_or(false);
        if is_virt || is_sqlite_virtual_shadow_table(&name, &virtual_tables) {
            skipped_virtual += 1;
            continue;
        }
        tables.push(DbMigrateObjectItem {
            name,
            object_type: "TABLE".to_string(),
            extra: None,
            estimated_rows: None,
        });
    }
    if skipped_virtual > 0 {
        push_bounded(
            &mut warnings,
            format!(
                "{} tabel virtual SQLite (FTS/R-Tree) & shadow table dikecualikan agar tidak merusak database target.",
                skipped_virtual
            ),
        );
    }

    let views = match sqlx::query_as::<_, (String,)>(
        "SELECT name FROM sqlite_master WHERE type = 'view' ORDER BY name",
    )
    .fetch_all(pool)
    .await
    {
        Ok(rows) => rows
            .into_iter()
            .map(|(name,)| DbMigrateObjectItem {
                name,
                object_type: "VIEW".to_string(),
                extra: Some("VIEW".to_string()),
                estimated_rows: None,
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca views SQLite: {}", e));
            vec![]
        }
    };

    let triggers = match sqlx::query_as::<_, (String, String)>(
        "SELECT name, tbl_name FROM sqlite_master WHERE type = 'trigger' ORDER BY name",
    )
    .fetch_all(pool)
    .await
    {
        Ok(rows) => rows
            .into_iter()
            .map(|(name, tbl)| DbMigrateObjectItem {
                name,
                object_type: "TRIGGER".to_string(),
                extra: Some(tbl),
                estimated_rows: None,
            })
            .collect(),
        Err(e) => {
            push_bounded(&mut warnings, format!("Gagal membaca triggers SQLite: {}", e));
            vec![]
        }
    };

    Ok(DbMigrateObjectsSummary {
        engine: "sqlite".to_string(),
        database: db_name.to_string(),
        tables,
        views,
        triggers,
        routines: vec![],
        events: vec![],
        supports_routines: false,
        supports_events: false,
        warnings,
    })
}

fn get_mysql_str(row: &sqlx::mysql::MySqlRow, idx: usize) -> String {
    row.try_get::<String, _>(idx)
        .or_else(|_| {
            row.try_get::<Vec<u8>, _>(idx)
                .map(|b| String::from_utf8_lossy(&b).to_string())
        })
        .unwrap_or_default()
}

fn get_mysql_str_by_name(row: &sqlx::mysql::MySqlRow, name: &str) -> String {
    row.try_get::<String, _>(name)
        .or_else(|_| {
            row.try_get::<Vec<u8>, _>(name)
                .map(|b| String::from_utf8_lossy(&b).to_string())
        })
        .unwrap_or_default()
}

// --- Batch channel payload ---

struct MigrateBatch {
    sql: String,
    rows: u64,
    bytes: u64,
}

// --- Progress helper ---

#[derive(Clone)]
struct ProgressCtx {
    migrate_id: String,
    window_key: String,
    run_epoch: u64,
    event_seq: Arc<AtomicU64>,
    started_at: Instant,
    elapsed_before_resume_ms: u64,
    last_data_emit_ms: Arc<AtomicU64>,
    total_objects: usize,
    estimated_total_rows: u64,
    completed_objects: Arc<AtomicUsize>,
    migrated_rows: Arc<AtomicU64>,
    bytes_streamed: Arc<AtomicU64>,
    want_structure: bool,
    want_data: bool,
    cb: Option<MigrateProgressCallback>,
}

impl ProgressCtx {
    fn total_elapsed_ms(&self) -> u64 {
        self.elapsed_before_resume_ms
            .saturating_add(self.started_at.elapsed().as_millis() as u64)
    }

    fn build_event(
        &self,
        phase: &str,
        current_object: &str,
        status: &str,
        retry_attempt: u32,
        can_resume: bool,
        message: String,
        object_log: Option<DbMigrateObjectLog>,
    ) -> DbMigrateProgressEvent {
        let elapsed_ms = self.total_elapsed_ms();
        let rows = self.migrated_rows.load(Ordering::Relaxed);
        let bytes = self.bytes_streamed.load(Ordering::Relaxed);
        let done_objs = self.completed_objects.load(Ordering::Relaxed);
        let rps = if elapsed_ms > 0 {
            (rows.saturating_mul(1000)) / elapsed_ms
        } else {
            0
        };
        let percent = if status == "completed" {
            100
        } else if phase == "prepare" {
            0
        } else if !self.want_data || self.estimated_total_rows == 0 {
            if self.total_objects > 0 {
                ((done_objs.saturating_mul(99)) / self.total_objects).min(99) as u8
            } else {
                0
            }
        } else {
            // Weighted monotonic progress:
            // structure/DDL: 1..=10%, data: 10..=90%, routines/views/triggers/events: 90..=99%
            match phase {
                "structure" => {
                    let obj_pct = if self.total_objects > 0 {
                        (done_objs.saturating_mul(10)) / self.total_objects
                    } else {
                        0
                    };
                    obj_pct.clamp(1, 10) as u8
                }
                "data" => {
                    let row_pct = (rows.saturating_mul(80)) / self.estimated_total_rows.max(1);
                    let base = if self.want_structure { 10 } else { 1 };
                    (base + row_pct).min(90) as u8
                }
                "routines" | "views" | "triggers" | "events" => {
                    let obj_pct = if self.total_objects > 0 {
                        (done_objs.saturating_mul(99)) / self.total_objects
                    } else {
                        90
                    };
                    obj_pct.clamp(90, 99) as u8
                }
                _ => {
                    if self.total_objects > 0 {
                        ((done_objs.saturating_mul(99)) / self.total_objects).min(99) as u8
                    } else {
                        0
                    }
                }
            }
        };

        let seq = self.event_seq.fetch_add(1, Ordering::Relaxed) + 1;
        DbMigrateProgressEvent {
            migrate_id: self.migrate_id.clone(),
            window_key: self.window_key.clone(),
            run_epoch: self.run_epoch,
            event_seq: seq,
            phase: phase.to_string(),
            current_object: current_object.to_string(),
            completed_objects: done_objs,
            total_objects: self.total_objects,
            migrated_rows: rows,
            estimated_total_rows: self.estimated_total_rows,
            bytes_streamed: bytes,
            elapsed_ms,
            rows_per_sec: rps,
            percent,
            status: status.to_string(),
            retry_attempt,
            max_retries: MAX_AUTO_RETRIES,
            can_resume,
            message,
            object_log,
        }
    }

    fn emit(
        &self,
        phase: &str,
        current_object: &str,
        status: &str,
        retry_attempt: u32,
        can_resume: bool,
        message: String,
        object_log: Option<DbMigrateObjectLog>,
    ) {
        let Some(ref cb) = self.cb else { return };
        cb(self.build_event(
            phase,
            current_object,
            status,
            retry_attempt,
            can_resume,
            message,
            object_log,
        ));
    }

    fn emit_data_throttled(&self, current_object: &str, message: String) {
        if self.cb.is_none() {
            return;
        }
        let now_ms = self.started_at.elapsed().as_millis() as u64;
        let prev = self.last_data_emit_ms.load(Ordering::Relaxed);
        if now_ms.saturating_sub(prev) < PROGRESS_EMIT_INTERVAL_MS {
            return;
        }
        if self
            .last_data_emit_ms
            .compare_exchange(prev, now_ms, Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
        {
            self.emit("data", current_object, "running", 0, false, message, None);
        }
    }
}

fn check_stop(stop_signal: &Arc<AtomicU8>) -> Result<(), String> {
    match stop_signal.load(Ordering::SeqCst) {
        STOP_NONE => Ok(()),
        _ => Err("STOPPED".to_string()),
    }
}

// --- Public runner ---

pub async fn run_migration_registered(
    epoch: u64,
    stop_signal: Arc<AtomicU8>,
    source_resolver: ConfigResolver,
    target_resolver: ConfigResolver,
    req: DbMigrateRequest,
    cb: Option<MigrateProgressCallback>,
) -> Result<DbMigrateSummary, String> {
    let migrate_id = req.migrate_id.clone();
    let mut guard = UnregisterGuard::new(migrate_id.clone(), epoch);

    let (res, terminal_evt) = run_migration_inner(
        epoch,
        &stop_signal,
        source_resolver,
        target_resolver,
        req,
        cb.clone(),
    )
    .await;

    // Clear resume state on completion before unregistering so a new run with the same ID
    // can never have its fresh resume state wiped by this finishing task.
    if res.is_ok() {
        clear_migration_resume_state(&migrate_id);
    }

    // Always unregister BEFORE emitting terminal event so immediate Resume never collides.
    guard.release();

    if let (Some(ref callback), Some(evt)) = (cb, terminal_evt) {
        callback(evt);
    }
    res
}

async fn run_migration_inner(
    run_epoch: u64,
    stop_signal: &Arc<AtomicU8>,
    source_resolver: ConfigResolver,
    target_resolver: ConfigResolver,
    mut req: DbMigrateRequest,
    cb: Option<MigrateProgressCallback>,
) -> (Result<DbMigrateSummary, String>, Option<DbMigrateProgressEvent>) {
    let started_at = Instant::now();
    // Deduplicate object lists preserving order so parallel workers never collide on duplicates
    req.tables = dedup_preserve_order(&req.tables);
    req.views = dedup_preserve_order(&req.views);
    req.triggers = dedup_preserve_order(&req.triggers);
    req.events = dedup_preserve_order(&req.events);
    {
        let mut seen_rt = HashSet::new();
        req.routines
            .retain(|r| seen_rt.insert(format!("{}:{}", r.kind.to_ascii_uppercase(), r.name)));
    }

    let want_structure = req.data_mode != "data_only";
    let want_data = req.data_mode != "structure_only";

    // Normalize contradictory data_only + drop_recreate -> truncate (never silently append)
    if !want_structure && req.conflict_mode == "drop_recreate" {
        req.conflict_mode = "truncate".to_string();
    }

    let total_objects = req.tables.len()
        + if want_structure {
            req.routines.len() + req.views.len() + req.triggers.len() + req.events.len()
        } else {
            0
        };
    let estimated_total_rows: u64 = if want_data {
        req.tables
            .iter()
            .filter_map(|t| req.table_row_hints.get(t).copied())
            .filter(|v| *v > 0)
            .map(|v| v as u64)
            .sum()
    } else {
        0
    };

    let mut rstate = if req.resume.unwrap_or(false) {
        load_resume_state(&req.migrate_id).unwrap_or_default()
    } else {
        clear_migration_resume_state(&req.migrate_id);
        MigrateResumeState::default()
    };

    let pctx = ProgressCtx {
        migrate_id: req.migrate_id.clone(),
        window_key: req.window_key.clone(),
        run_epoch,
        event_seq: Arc::new(AtomicU64::new(0)),
        started_at,
        elapsed_before_resume_ms: rstate.elapsed_before_resume_ms,
        last_data_emit_ms: Arc::new(AtomicU64::new(0)),
        total_objects,
        estimated_total_rows,
        completed_objects: Arc::new(AtomicUsize::new(rstate.completed_objects)),
        migrated_rows: Arc::new(AtomicU64::new(rstate.migrated_rows)),
        bytes_streamed: Arc::new(AtomicU64::new(rstate.bytes_streamed)),
        want_structure,
        want_data,
        cb,
    };

    pctx.emit(
        "prepare",
        "",
        "running",
        0,
        false,
        "Menyiapkan koneksi sumber & target...".to_string(),
        None,
    );

    let (src_res, tgt_res) = tokio::join!(source_resolver(false), target_resolver(false));
    let (src_cfg_raw, tgt_cfg_raw) = match (src_res, tgt_res) {
        (Ok(s), Ok(t)) => (s, t),
        (Err(e), _) | (_, Err(e)) => {
            let evt = pctx.build_event(
                "error",
                "",
                "error",
                0,
                false,
                format!("Migrasi gagal saat menyiapkan koneksi: {}", e),
                None,
            );
            return (Err(e), Some(evt));
        }
    };

    let (dialect, src_db, tgt_db) = match validate_same_engine_and_target(
        &src_cfg_raw,
        req.source_db.as_deref(),
        &tgt_cfg_raw,
        req.target_db.as_deref(),
    ) {
        Ok(v) => v,
        Err(e) => {
            let evt = pctx.build_event(
                "error",
                "",
                "error",
                0,
                false,
                format!("Validasi migrasi gagal: {}", e),
                None,
            );
            return (Err(e), Some(evt));
        }
    };

    if let Err(_) = check_stop(stop_signal) {
        let is_cancel = stop_signal.load(Ordering::SeqCst) == STOP_CANCEL;
        if is_cancel {
            clear_migration_resume_state(&req.migrate_id);
            let evt = pctx.build_event(
                "done",
                "",
                "cancelled",
                0,
                false,
                "Migrasi dibatalkan oleh pengguna.".to_string(),
                None,
            );
            return (Err("Migrasi dibatalkan.".to_string()), Some(evt));
        } else {
            let evt = pctx.build_event(
                "paused",
                "",
                "paused",
                0,
                false,
                "Migrasi dijeda sebelum dimulai.".to_string(),
                None,
            );
            return (Err("Migrasi dijeda.".to_string()), Some(evt));
        }
    }

    let concurrency = if dialect == SqlDialect::Sqlite {
        1
    } else {
        req.concurrency.unwrap_or(2).clamp(1, 8)
    };
    let batch_rows = req
        .batch_rows
        .unwrap_or(DEFAULT_BATCH_ROWS)
        .clamp(MIN_BATCH_ROWS, MAX_BATCH_ROWS);
    let max_stmt_bytes = req
        .max_statement_bytes
        .unwrap_or(DEFAULT_MAX_STATEMENT_BYTES)
        .clamp(MIN_MAX_STATEMENT_BYTES, MAX_MAX_STATEMENT_BYTES);

    let mut warnings: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut tables_migrated = rstate.tables_migrated;
    let mut views_migrated = rstate.views_migrated;
    let mut triggers_migrated = rstate.triggers_migrated;
    let mut routines_migrated = rstate.routines_migrated;
    let mut events_migrated = rstate.events_migrated;

    let result = match dialect {
        SqlDialect::MySql => {
            run_mysql_migration(
                stop_signal,
                &src_cfg_raw,
                &tgt_cfg_raw,
                &src_db,
                &tgt_db,
                &req,
                concurrency,
                batch_rows,
                max_stmt_bytes,
                &pctx,
                &mut rstate,
                &mut warnings,
                &mut errors,
                &mut tables_migrated,
                &mut views_migrated,
                &mut triggers_migrated,
                &mut routines_migrated,
                &mut events_migrated,
            )
            .await
        }
        SqlDialect::Postgres => {
            run_pg_migration(
                stop_signal,
                &src_cfg_raw,
                &tgt_cfg_raw,
                &src_db,
                &tgt_db,
                &req,
                concurrency,
                batch_rows,
                max_stmt_bytes,
                &pctx,
                &mut rstate,
                &mut warnings,
                &mut errors,
                &mut tables_migrated,
                &mut views_migrated,
                &mut triggers_migrated,
                &mut routines_migrated,
            )
            .await
        }
        SqlDialect::Sqlite => {
            run_sqlite_migration(
                stop_signal,
                &src_db,
                &tgt_db,
                &req,
                batch_rows,
                max_stmt_bytes,
                &pctx,
                &mut rstate,
                &mut warnings,
                &mut errors,
                &mut tables_migrated,
                &mut views_migrated,
                &mut triggers_migrated,
            )
            .await
        }
    };

    // Sync counters & elapsed time into resume state
    rstate.migrated_rows = pctx.migrated_rows.load(Ordering::Relaxed);
    rstate.bytes_streamed = pctx.bytes_streamed.load(Ordering::Relaxed);
    rstate.completed_objects = pctx.completed_objects.load(Ordering::Relaxed);
    rstate.tables_migrated = tables_migrated;
    rstate.views_migrated = views_migrated;
    rstate.triggers_migrated = triggers_migrated;
    rstate.routines_migrated = routines_migrated;
    rstate.events_migrated = events_migrated;
    rstate.elapsed_before_resume_ms = pctx.total_elapsed_ms();

    match result {
        Ok(()) => {
            let elapsed_ms = rstate.elapsed_before_resume_ms;
            let total_rows = rstate.migrated_rows;
            let bytes = rstate.bytes_streamed;
            let rps = if elapsed_ms > 0 {
                (total_rows.saturating_mul(1000)) / elapsed_ms
            } else {
                0
            };
            let msg = if errors.is_empty() {
                format!(
                    "Migrasi selesai: {} tabel, {} view, {} trigger, {} routine, {} event ({} baris).",
                    tables_migrated, views_migrated, triggers_migrated, routines_migrated, events_migrated, total_rows
                )
            } else {
                format!(
                    "Migrasi selesai dengan {} error objek: {} tabel, {} baris.",
                    errors.len(),
                    tables_migrated,
                    total_rows
                )
            };
            let evt = pctx.build_event("done", "", "completed", 0, false, msg, None);
            (
                Ok(DbMigrateSummary {
                    migrate_id: req.migrate_id,
                    tables_migrated,
                    views_migrated,
                    triggers_migrated,
                    routines_migrated,
                    events_migrated,
                    total_rows,
                    bytes_streamed: bytes,
                    elapsed_ms,
                    rows_per_sec: rps,
                    warnings,
                    errors,
                }),
                Some(evt),
            )
        }
        Err(ref e) if e == "STOPPED" => {
            let is_cancel = stop_signal.load(Ordering::SeqCst) == STOP_CANCEL;
            if is_cancel {
                clear_migration_resume_state(&req.migrate_id);
                let evt = pctx.build_event(
                    "done",
                    "",
                    "cancelled",
                    0,
                    false,
                    "Migrasi dibatalkan oleh pengguna.".to_string(),
                    None,
                );
                (Err("Migrasi dibatalkan.".to_string()), Some(evt))
            } else {
                save_resume_state(&req.migrate_id, &rstate);
                let evt = pctx.build_event(
                    "paused",
                    "",
                    "paused",
                    0,
                    true,
                    "Migrasi dijeda. Klik Lanjutkan untuk meneruskan objek yang belum selesai."
                        .to_string(),
                    None,
                );
                (Err("Migrasi dijeda.".to_string()), Some(evt))
            }
        }
        Err(e) => {
            let has_progress = rstate.completed_objects > 0
                || !rstate.completed_ddl_tables.is_empty()
                || !rstate.completed_data_tables.is_empty();
            if has_progress {
                save_resume_state(&req.migrate_id, &rstate);
            }
            let evt = pctx.build_event(
                "error",
                "",
                "error",
                0,
                has_progress,
                format!("Migrasi gagal: {}", e),
                None,
            );
            (Err(e), Some(evt))
        }
    }
}

// --- MySQL / MariaDB Migration ---

#[allow(clippy::too_many_arguments)]
async fn run_mysql_migration(
    stop_signal: &Arc<AtomicU8>,
    src_cfg: &DbConnectionConfig,
    tgt_cfg: &DbConnectionConfig,
    src_db: &str,
    tgt_db: &str,
    req: &DbMigrateRequest,
    concurrency: usize,
    batch_rows: usize,
    max_stmt_bytes: usize,
    pctx: &ProgressCtx,
    rstate: &mut MigrateResumeState,
    warnings: &mut Vec<String>,
    errors: &mut Vec<String>,
    tables_migrated: &mut usize,
    views_migrated: &mut usize,
    triggers_migrated: &mut usize,
    routines_migrated: &mut usize,
    events_migrated: &mut usize,
) -> Result<(), String> {
    let (src_pool, src_warn) = connect_mysql_pool(
        &with_db(src_cfg, src_db),
        (concurrency + 1) as u32,
        false,
        false,
        false,
    )
    .await?;
    if let Some(w) = src_warn {
        push_bounded(warnings, w);
    }

    // Runtime check for case-insensitive MySQL servers (lower_case_table_names != 0)
    let same_endpoint = normalize_host_key(src_cfg.host.as_deref())
        == normalize_host_key(tgt_cfg.host.as_deref())
        && src_cfg.port.unwrap_or(3306) == tgt_cfg.port.unwrap_or(3306)
        && normalize_ssh_key(src_cfg) == normalize_ssh_key(tgt_cfg);
    if same_endpoint && src_db != tgt_db && src_db.eq_ignore_ascii_case(tgt_db) {
        let lctn: Option<(i64,)> = sqlx::query_as("SELECT @@lower_case_table_names")
            .fetch_optional(&src_pool)
            .await
            .ok()
            .flatten();
        if lctn.map(|(v,)| v != 0).unwrap_or(true) {
            src_pool.close().await;
            return Err(format!(
                "Server MySQL menggunakan lower_case_table_names != 0 sehingga '{}' dan '{}' adalah database yang sama.",
                src_db, tgt_db
            ));
        }
    }

    if req.create_target_db {
        if let Err(e) = ensure_mysql_target_db(&src_pool, src_db, tgt_cfg, tgt_db).await {
            src_pool.close().await;
            return Err(e);
        }
    }

    // Only disable UNIQUE_CHECKS for fresh/truncated tables — never for append/append_ignore!
    let disable_unique_checks =
        req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate";
    let (tgt_pool, tgt_warn) = match connect_mysql_pool(
        &with_db(tgt_cfg, tgt_db),
        (concurrency + 1) as u32,
        req.disable_fk_checks,
        disable_unique_checks,
        true,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            src_pool.close().await;
            return Err(e);
        }
    };
    if let Some(w) = tgt_warn {
        push_bounded(warnings, w);
    }

    let want_structure = req.data_mode != "data_only";
    let want_data = req.data_mode != "structure_only";

    // Phase 1: Table DDL (with dependency retry pass when disable_fk_checks == false)
    let res = (async {
        let mut pending_ddl: Vec<String> = req
            .tables
            .iter()
            .filter(|t| {
                !rstate.completed_ddl_tables.contains(*t) && !rstate.skipped_tables.contains(*t)
            })
            .cloned()
            .collect();
        let mut last_ddl_errs: HashMap<String, String> = HashMap::new();
        let retry_ddl_deps = want_structure && !req.disable_fk_checks;

        while !pending_ddl.is_empty() {
            let mut next_pending = Vec::new();
            let mut made_progress = false;

            for tbl in pending_ddl {
                check_stop(stop_signal)?;
                let q_src = qualify_mysql_table(Some(src_db), &tbl);
                let q_tgt = qualify_mysql_table(Some(tgt_db), &tbl);
                let exists_on_target = mysql_table_exists(&tgt_pool, tgt_db, &tbl).await?;

                if req.conflict_mode == "skip_existing" && exists_on_target {
                    made_progress = true;
                    rstate.skipped_tables.insert(tbl.clone());
                    save_resume_state(&req.migrate_id, rstate);
                    pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                    pctx.emit(
                        "structure",
                        &tbl,
                        "running",
                        0,
                        false,
                        format!("Lewati tabel '{}' (sudah ada di target).", tbl),
                        Some(DbMigrateObjectLog {
                            phase: "structure".into(),
                            object_type: "TABLE".into(),
                            name: tbl.clone(),
                            status: "skipped".into(),
                            rows: 0,
                            message: "Tabel sudah ada di target".into(),
                        }),
                    );
                    continue;
                }

                if want_structure {
                    pctx.emit(
                        "structure",
                        &tbl,
                        "running",
                        0,
                        false,
                        format!("Membuat struktur tabel '{}'...", tbl),
                        None,
                    );
                    let step = mysql_prepare_table_ddl(
                        &src_pool,
                        &tgt_pool,
                        &q_src,
                        &q_tgt,
                        &tbl,
                        exists_on_target,
                        &req.conflict_mode,
                        stop_signal,
                    )
                    .await;
                    if let Err(e) = step {
                        if e == "STOPPED" {
                            return Err(e);
                        }
                        if retry_ddl_deps {
                            last_ddl_errs.insert(tbl.clone(), e);
                            next_pending.push(tbl);
                            continue;
                        }
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "structure",
                            "TABLE",
                            &tbl,
                            e,
                        )?;
                        rstate.skipped_tables.insert(tbl.clone());
                        save_resume_state(&req.migrate_id, rstate);
                        continue;
                    }
                } else if req.conflict_mode == "truncate" && exists_on_target {
                    let trunc_sql = format!("TRUNCATE TABLE {}", q_tgt);
                    let step = await_with_stop(
                        stop_signal,
                        DATA_EXEC_TIMEOUT,
                        "TRUNCATE tabel MySQL",
                        async {
                            sqlx::query(trunc_sql.as_str())
                                .execute(&tgt_pool)
                                .await
                                .map_err(|e| format!("Gagal TRUNCATE tabel '{}': {}", tbl, e))
                        },
                    )
                    .await;
                    if let Err(e) = step {
                        if e == "STOPPED" {
                            return Err(e);
                        }
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "structure",
                            "TABLE",
                            &tbl,
                            e,
                        )?;
                        rstate.skipped_tables.insert(tbl.clone());
                        save_resume_state(&req.migrate_id, rstate);
                        continue;
                    }
                }

                made_progress = true;
                rstate.completed_ddl_tables.insert(tbl.clone());
                save_resume_state(&req.migrate_id, rstate);
                if !want_data {
                    *tables_migrated += 1;
                    pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                    pctx.emit(
                        "structure",
                        &tbl,
                        "running",
                        0,
                        false,
                        format!("Struktur tabel '{}' selesai.", tbl),
                        Some(DbMigrateObjectLog {
                            phase: "structure".into(),
                            object_type: "TABLE".into(),
                            name: tbl.clone(),
                            status: "ok".into(),
                            rows: 0,
                            message: "Struktur dibuat".into(),
                        }),
                    );
                }
            }

            if !retry_ddl_deps || next_pending.is_empty() {
                break;
            }
            if !made_progress {
                for tbl in next_pending {
                    let e = last_ddl_errs
                        .remove(&tbl)
                        .unwrap_or_else(|| "Gagal membuat tabel".to_string());
                    handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "structure",
                        "TABLE",
                        &tbl,
                        e,
                    )?;
                    rstate.skipped_tables.insert(tbl);
                }
                save_resume_state(&req.migrate_id, rstate);
                break;
            }
            pending_ddl = next_pending;
        }

        // Phase 2: Data streaming (bounded concurrency across tables)
        if want_data {
            let sem = Arc::new(Semaphore::new(concurrency));
            let mut join_set = tokio::task::JoinSet::new();
            let completed_data = Arc::new(Mutex::new(rstate.completed_data_tables.clone()));
            let insert_verb = if req.conflict_mode == "append_ignore" {
                "INSERT IGNORE"
            } else {
                "INSERT"
            };
            let mut in_flight: HashSet<String> = HashSet::new();

            for tbl in &req.tables {
                if rstate.skipped_tables.contains(tbl) || rstate.completed_data_tables.contains(tbl) {
                    continue;
                }
                let permit = match sem.clone().acquire_owned().await {
                    Ok(p) => p,
                    Err(e) => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        join_set.abort_all();
                        return Err(e.to_string());
                    }
                };
                if let Err(e) = check_stop(stop_signal) {
                    rstate.completed_data_tables = completed_data.lock().clone();
                    if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                        for t in &in_flight {
                            if !rstate.completed_data_tables.contains(t) {
                                rstate.completed_ddl_tables.remove(t);
                            }
                        }
                    }
                    join_set.abort_all();
                    return Err(e);
                }

                let src_p = src_pool.clone();
                let tgt_p = tgt_pool.clone();
                let src_db_s = src_db.to_string();
                let tgt_db_s = tgt_db.to_string();
                let tbl_s = tbl.clone();
                let stop_c = stop_signal.clone();
                let pctx_c = pctx.clone();
                let verb = insert_verb.to_string();
                let conflict = req.conflict_mode.clone();
                let done_set = completed_data.clone();
                in_flight.insert(tbl.clone());

                join_set.spawn(async move {
                    let _p = permit;
                    let r = stream_mysql_table_with_retry(
                        &src_p,
                        &tgt_p,
                        &src_db_s,
                        &tgt_db_s,
                        &tbl_s,
                        &verb,
                        &conflict,
                        batch_rows,
                        max_stmt_bytes,
                        &stop_c,
                        &pctx_c,
                    )
                    .await;
                    if let Ok(rows) = r {
                        done_set.lock().insert(tbl_s.clone());
                        pctx_c.completed_objects.fetch_add(1, Ordering::Relaxed);
                        pctx_c.emit(
                            "data",
                            &tbl_s,
                            "running",
                            0,
                            false,
                            format!("Tabel '{}' selesai ({} baris).", tbl_s, rows),
                            Some(DbMigrateObjectLog {
                                phase: "data".into(),
                                object_type: "TABLE".into(),
                                name: tbl_s.clone(),
                                status: "ok".into(),
                                rows,
                                message: format!("{} baris dimigrasikan", rows),
                            }),
                        );
                    }
                    (tbl_s, r)
                });
            }

            while let Some(joined) = join_set.join_next().await {
                let (tbl_s, res) = match joined {
                    Ok(v) => v,
                    Err(e) => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        join_set.abort_all();
                        return Err(format!("Task migrasi gagal: {}", e));
                    }
                };
                in_flight.remove(&tbl_s);
                match res {
                    Ok(_) => *tables_migrated += 1,
                    Err(e) if e == "STOPPED" => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                            rstate.completed_ddl_tables.remove(&tbl_s);
                            for t in &in_flight {
                                if !rstate.completed_data_tables.contains(t) {
                                    rstate.completed_ddl_tables.remove(t);
                                }
                            }
                        }
                        join_set.abort_all();
                        return Err(e);
                    }
                    Err(e) => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                            rstate.completed_ddl_tables.remove(&tbl_s);
                        }
                        if let Err(err_out) = handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "data",
                            "TABLE",
                            &tbl_s,
                            e,
                        ) {
                            if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                                for t in &in_flight {
                                    if !rstate.completed_data_tables.contains(t) {
                                        rstate.completed_ddl_tables.remove(t);
                                    }
                                }
                            }
                            join_set.abort_all();
                            return Err(err_out);
                        }
                    }
                }
            }
            rstate.completed_data_tables = completed_data.lock().clone();
            save_resume_state(&req.migrate_id, rstate);
        }

        if want_structure {
            let skip_existing = req.conflict_mode == "skip_existing";

            // Phase 3: Routines (Functions & Procedures)
            for rt in &req.routines {
                check_stop(stop_signal)?;
                let key = format!("{}:{}", rt.kind, rt.name);
                if rstate.completed_routines.contains(&key) {
                    continue;
                }
                let kind_upper = if rt.kind.eq_ignore_ascii_case("PROCEDURE") {
                    "PROCEDURE"
                } else {
                    "FUNCTION"
                };
                if skip_existing
                    && mysql_routine_exists(&tgt_pool, tgt_db, &rt.name, kind_upper).await?
                {
                    rstate.completed_routines.insert(key);
                    pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                    save_resume_state(&req.migrate_id, rstate);
                    pctx.emit(
                        "routines",
                        &rt.name,
                        "running",
                        0,
                        false,
                        format!("Lewati {} '{}' (sudah ada).", kind_upper, rt.name),
                        Some(DbMigrateObjectLog {
                            phase: "routines".into(),
                            object_type: kind_upper.into(),
                            name: rt.name.clone(),
                            status: "skipped".into(),
                            rows: 0,
                            message: "Sudah ada di target".into(),
                        }),
                    );
                    continue;
                }
                pctx.emit(
                    "routines",
                    &rt.name,
                    "running",
                    0,
                    false,
                    format!("Memigrasikan {} '{}'...", kind_upper, rt.name),
                    None,
                );
                let step = migrate_mysql_routine(
                    &src_pool,
                    &tgt_pool,
                    src_db,
                    &rt.name,
                    kind_upper,
                    req.strip_definer,
                    stop_signal,
                )
                .await;
                match step {
                    Ok(()) => {
                        *routines_migrated += 1;
                        rstate.completed_routines.insert(key);
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "routines",
                            &rt.name,
                            "running",
                            0,
                            false,
                            format!("{} '{}' selesai.", kind_upper, rt.name),
                            Some(DbMigrateObjectLog {
                                phase: "routines".into(),
                                object_type: kind_upper.into(),
                                name: rt.name.clone(),
                                status: "ok".into(),
                                rows: 0,
                                message: "Berhasil dibuat".into(),
                            }),
                        );
                    }
                    Err(e) if e == "STOPPED" => return Err(e),
                    Err(e) => handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "routines",
                        kind_upper,
                        &rt.name,
                        e,
                    )?,
                }
            }

            // Phase 4: Views (with dependency retry pass)
            let mut pending_views: Vec<String> = req
                .views
                .iter()
                .filter(|v| !rstate.completed_views.contains(*v))
                .cloned()
                .collect();
            let mut last_view_errs: HashMap<String, String> = HashMap::new();
            while !pending_views.is_empty() {
                check_stop(stop_signal)?;
                let mut next_pending = Vec::new();
                let mut made_progress = false;
                for vname in pending_views {
                    check_stop(stop_signal)?;
                    if skip_existing && mysql_table_exists(&tgt_pool, tgt_db, &vname).await? {
                        made_progress = true;
                        rstate.completed_views.insert(vname.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "views",
                            &vname,
                            "running",
                            0,
                            false,
                            format!("Lewati view '{}' (sudah ada).", vname),
                            Some(DbMigrateObjectLog {
                                phase: "views".into(),
                                object_type: "VIEW".into(),
                                name: vname.clone(),
                                status: "skipped".into(),
                                rows: 0,
                                message: "Sudah ada di target".into(),
                            }),
                        );
                        continue;
                    }
                    match migrate_mysql_view(
                        &src_pool,
                        &tgt_pool,
                        src_db,
                        tgt_db,
                        &vname,
                        req.strip_definer,
                        stop_signal,
                    )
                    .await
                    {
                        Ok(()) => {
                            made_progress = true;
                            *views_migrated += 1;
                            rstate.completed_views.insert(vname.clone());
                            pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                            save_resume_state(&req.migrate_id, rstate);
                            pctx.emit(
                                "views",
                                &vname,
                                "running",
                                0,
                                false,
                                format!("View '{}' selesai.", vname),
                                Some(DbMigrateObjectLog {
                                    phase: "views".into(),
                                    object_type: "VIEW".into(),
                                    name: vname.clone(),
                                    status: "ok".into(),
                                    rows: 0,
                                    message: "Berhasil dibuat".into(),
                                }),
                            );
                        }
                        Err(e) if e == "STOPPED" => return Err(e),
                        Err(e) => {
                            last_view_errs.insert(vname.clone(), e);
                            next_pending.push(vname);
                        }
                    }
                }
                if !made_progress {
                    for vname in next_pending {
                        let e = last_view_errs
                            .remove(&vname)
                            .unwrap_or_else(|| "Gagal membuat view".to_string());
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "views",
                            "VIEW",
                            &vname,
                            e,
                        )?;
                    }
                    break;
                }
                pending_views = next_pending;
            }

            // Phase 5: Triggers (after data load)
            for tname in &req.triggers {
                check_stop(stop_signal)?;
                if rstate.completed_triggers.contains(tname) {
                    continue;
                }
                if skip_existing && mysql_trigger_exists(&tgt_pool, tgt_db, tname).await? {
                    rstate.completed_triggers.insert(tname.clone());
                    pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                    save_resume_state(&req.migrate_id, rstate);
                    pctx.emit(
                        "triggers",
                        tname,
                        "running",
                        0,
                        false,
                        format!("Lewati trigger '{}' (sudah ada).", tname),
                        Some(DbMigrateObjectLog {
                            phase: "triggers".into(),
                            object_type: "TRIGGER".into(),
                            name: tname.clone(),
                            status: "skipped".into(),
                            rows: 0,
                            message: "Sudah ada di target".into(),
                        }),
                    );
                    continue;
                }
                match migrate_mysql_trigger(
                    &src_pool,
                    &tgt_pool,
                    src_db,
                    tname,
                    req.strip_definer,
                    stop_signal,
                )
                .await
                {
                    Ok(()) => {
                        *triggers_migrated += 1;
                        rstate.completed_triggers.insert(tname.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "triggers",
                            tname,
                            "running",
                            0,
                            false,
                            format!("Trigger '{}' selesai.", tname),
                            Some(DbMigrateObjectLog {
                                phase: "triggers".into(),
                                object_type: "TRIGGER".into(),
                                name: tname.clone(),
                                status: "ok".into(),
                                rows: 0,
                                message: "Berhasil dibuat".into(),
                            }),
                        );
                    }
                    Err(e) if e == "STOPPED" => return Err(e),
                    Err(e) => handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "triggers",
                        "TRIGGER",
                        tname,
                        e,
                    )?,
                }
            }

            // Phase 6: Events
            for ename in &req.events {
                check_stop(stop_signal)?;
                if rstate.completed_events.contains(ename) {
                    continue;
                }
                if skip_existing && mysql_event_exists(&tgt_pool, tgt_db, ename).await? {
                    rstate.completed_events.insert(ename.clone());
                    pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                    save_resume_state(&req.migrate_id, rstate);
                    pctx.emit(
                        "events",
                        ename,
                        "running",
                        0,
                        false,
                        format!("Lewati event '{}' (sudah ada).", ename),
                        Some(DbMigrateObjectLog {
                            phase: "events".into(),
                            object_type: "EVENT".into(),
                            name: ename.clone(),
                            status: "skipped".into(),
                            rows: 0,
                            message: "Sudah ada di target".into(),
                        }),
                    );
                    continue;
                }
                match migrate_mysql_event(
                    &src_pool,
                    &tgt_pool,
                    src_db,
                    ename,
                    req.strip_definer,
                    stop_signal,
                )
                .await
                {
                    Ok(()) => {
                        *events_migrated += 1;
                        rstate.completed_events.insert(ename.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "events",
                            ename,
                            "running",
                            0,
                            false,
                            format!("Event '{}' selesai.", ename),
                            Some(DbMigrateObjectLog {
                                phase: "events".into(),
                                object_type: "EVENT".into(),
                                name: ename.clone(),
                                status: "ok".into(),
                                rows: 0,
                                message: "Berhasil dibuat".into(),
                            }),
                        );
                    }
                    Err(e) if e == "STOPPED" => return Err(e),
                    Err(e) => handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "events",
                        "EVENT",
                        ename,
                        e,
                    )?,
                }
            }
        }
        Ok(())
    })
    .await;

    src_pool.close().await;
    tgt_pool.close().await;
    res
}

async fn mysql_table_exists(
    pool: &sqlx::MySqlPool,
    db_name: &str,
    table_name: &str,
) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? LIMIT 1",
    )
    .bind(db_name)
    .bind(table_name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek tabel '{}' di target: {}", table_name, e))?;
    Ok(row.is_some())
}

async fn mysql_routine_exists(
    pool: &sqlx::MySqlPool,
    db_name: &str,
    name: &str,
    kind: &str,
) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM information_schema.ROUTINES WHERE ROUTINE_SCHEMA = ? AND ROUTINE_NAME = ? AND ROUTINE_TYPE = ? LIMIT 1",
    )
    .bind(db_name)
    .bind(name)
    .bind(kind)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek routine '{}' di target: {}", name, e))?;
    Ok(row.is_some())
}

async fn mysql_trigger_exists(
    pool: &sqlx::MySqlPool,
    db_name: &str,
    name: &str,
) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM information_schema.TRIGGERS WHERE TRIGGER_SCHEMA = ? AND TRIGGER_NAME = ? LIMIT 1",
    )
    .bind(db_name)
    .bind(name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek trigger '{}' di target: {}", name, e))?;
    Ok(row.is_some())
}

async fn mysql_event_exists(
    pool: &sqlx::MySqlPool,
    db_name: &str,
    name: &str,
) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM information_schema.EVENTS WHERE EVENT_SCHEMA = ? AND EVENT_NAME = ? LIMIT 1",
    )
    .bind(db_name)
    .bind(name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek event '{}' di target: {}", name, e))?;
    Ok(row.is_some())
}

#[allow(clippy::too_many_arguments)]
async fn mysql_prepare_table_ddl(
    src_pool: &sqlx::MySqlPool,
    tgt_pool: &sqlx::MySqlPool,
    q_src: &str,
    q_tgt: &str,
    table_name: &str,
    exists_on_target: bool,
    conflict_mode: &str,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    if conflict_mode == "truncate" && exists_on_target {
        let sql = format!("TRUNCATE TABLE {}", q_tgt);
        await_with_stop(stop_signal, DATA_EXEC_TIMEOUT, "TRUNCATE tabel MySQL", async {
            sqlx::query(sql.as_str())
                .execute(tgt_pool)
                .await
                .map_err(|e| format!("Gagal TRUNCATE '{}': {}", table_name, e))
        })
        .await?;
        return Ok(());
    }
    if (conflict_mode == "append" || conflict_mode == "append_ignore") && exists_on_target {
        return Ok(());
    }

    let show_sql = format!("SHOW CREATE TABLE {}", q_src);
    let row = await_with_stop(stop_signal, QUERY_TIMEOUT, "SHOW CREATE TABLE", async {
        sqlx::query(show_sql.as_str())
            .fetch_one(src_pool)
            .await
            .map_err(|e| format!("SHOW CREATE TABLE '{}' gagal: {}", table_name, e))
    })
    .await?;

    let create_sql = get_mysql_str(&row, 1);
    if create_sql.trim().is_empty() {
        return Err(format!("Definisi tabel '{}' kosong.", table_name));
    }
    if conflict_mode == "drop_recreate" {
        let drop_sql = format!("DROP TABLE IF EXISTS {}", q_tgt);
        await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP TABLE MySQL", async {
            sqlx::query(drop_sql.as_str())
                .execute(tgt_pool)
                .await
                .map_err(|e| format!("DROP TABLE '{}' gagal: {}", table_name, e))
        })
        .await?;
    }
    let exec_sql = if (conflict_mode == "append" || conflict_mode == "append_ignore")
        && create_sql.to_ascii_uppercase().starts_with("CREATE TABLE ")
        && !create_sql.to_ascii_uppercase().starts_with("CREATE TABLE IF NOT EXISTS ")
    {
        format!("CREATE TABLE IF NOT EXISTS {}", &create_sql["CREATE TABLE ".len()..])
    } else {
        create_sql
    };

    await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE TABLE MySQL", async {
        sqlx::query(exec_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("CREATE TABLE '{}' gagal: {}", table_name, e))
    })
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn stream_mysql_table_with_retry(
    src_pool: &sqlx::MySqlPool,
    tgt_pool: &sqlx::MySqlPool,
    src_db: &str,
    tgt_db: &str,
    table_name: &str,
    insert_verb: &str,
    conflict_mode: &str,
    batch_rows: usize,
    max_stmt_bytes: usize,
    stop_signal: &Arc<AtomicU8>,
    pctx: &ProgressCtx,
) -> Result<u64, String> {
    // Only retry from row 0 when target table can be safely truncated cleanly.
    let can_safe_retry = conflict_mode == "drop_recreate" || conflict_mode == "truncate";
    let mut attempt = 0u32;
    loop {
        let attempt_rows = Arc::new(AtomicU64::new(0));
        let attempt_bytes = Arc::new(AtomicU64::new(0));
        match stream_mysql_table_once(
            src_pool,
            tgt_pool,
            src_db,
            tgt_db,
            table_name,
            insert_verb,
            batch_rows,
            max_stmt_bytes,
            stop_signal,
            pctx,
            &attempt_rows,
            &attempt_bytes,
        )
        .await
        {
            Ok(rows) => return Ok(rows),
            Err(e) if e == "STOPPED" => return Err(e),
            Err(e) if can_safe_retry && attempt < MAX_AUTO_RETRIES && is_transient_err(&e) => {
                // Roll back inflated progress counters from the failed attempt
                let rr = attempt_rows.load(Ordering::Relaxed);
                let rb = attempt_bytes.load(Ordering::Relaxed);
                pctx.migrated_rows.fetch_sub(rr, Ordering::Relaxed);
                pctx.bytes_streamed.fetch_sub(rb, Ordering::Relaxed);

                attempt += 1;
                pctx.emit(
                    "data",
                    table_name,
                    "reconnecting",
                    attempt,
                    false,
                    format!(
                        "Koneksi terputus saat '{}', mencoba ulang ({}/{})...",
                        table_name, attempt, MAX_AUTO_RETRIES
                    ),
                    None,
                );
                sleep_with_stop(stop_signal, Duration::from_secs(attempt as u64)).await?;
                let q_tgt = qualify_mysql_table(Some(tgt_db), table_name);
                await_with_stop(
                    stop_signal,
                    DATA_EXEC_TIMEOUT,
                    "TRUNCATE ulang sebelum retry MySQL",
                    async {
                        sqlx::query(format!("TRUNCATE TABLE {}", q_tgt).as_str())
                            .execute(tgt_pool)
                            .await
                            .map_err(|te| {
                                format!(
                                    "Gagal mengosongkan '{}' sebelum retry ({}); membatalkan retry agar data tidak terduplikasi.",
                                    table_name, te
                                )
                            })
                    },
                )
                .await?;
            }
            Err(e) => return Err(e),
        }
    }
}

fn classify_mysql_data_type(data_type: &str, column_type: &str) -> ColKind {
    let dt = data_type.trim().to_ascii_lowercase();
    let is_int = matches!(
        dt.as_str(),
        "tinyint" | "smallint" | "mediumint" | "int" | "integer" | "bigint"
    );
    if is_int && column_type.to_ascii_uppercase().contains("UNSIGNED") {
        classify_mysql_col(&format!("{} UNSIGNED", dt))
    } else {
        classify_mysql_col(&dt)
    }
}

/// Builds a SELECT expression + ColKind for MySQL/MariaDB columns where sqlx-mysql 0.8.6
/// either rejects the wire type (SET, binary-collated ENUM, YEAR/BIT without UNSIGNED flag)
/// or fails to decode valid legacy values (zero dates/datetimes, negative/extended TIME)
/// and would otherwise silently fall back to NULL.
fn mysql_select_expr_and_kind(quoted_col: &str, data_type: &str, col_type: &str) -> (String, ColKind) {
    let dt = data_type.trim().to_ascii_lowercase();
    match dt.as_str() {
        "set" | "enum" | "date" | "datetime" | "timestamp" | "time" | "year" => {
            (format!("CAST({} AS CHAR) AS {}", quoted_col, quoted_col), ColKind::Str)
        }
        "bit" => (
            format!("CAST({} AS UNSIGNED) AS {}", quoted_col, quoted_col),
            ColKind::Uint64,
        ),
        _ => (
            quoted_col.to_string(),
            classify_mysql_data_type(data_type, col_type),
        ),
    }
}

#[allow(clippy::too_many_arguments)]
async fn stream_mysql_table_once(
    src_pool: &sqlx::MySqlPool,
    tgt_pool: &sqlx::MySqlPool,
    src_db: &str,
    tgt_db: &str,
    table_name: &str,
    insert_verb: &str,
    batch_rows: usize,
    max_stmt_bytes: usize,
    stop_signal: &Arc<AtomicU8>,
    pctx: &ProgressCtx,
    attempt_rows: &Arc<AtomicU64>,
    attempt_bytes: &Arc<AtomicU64>,
) -> Result<u64, String> {
    // Exclude generated columns so INSERT never fails on MySQL 5.7+/8+
    let col_rows = sqlx::query(
        "SELECT COLUMN_NAME, DATA_TYPE, COLUMN_TYPE, EXTRA
         FROM information_schema.COLUMNS
         WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?
         ORDER BY ORDINAL_POSITION",
    )
    .bind(src_db)
    .bind(table_name)
    .fetch_all(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca kolom '{}': {}", table_name, e))?;

    let mut cols: Vec<(String, String, String, ColKind)> = Vec::new();
    for r in col_rows {
        let cname = get_mysql_str(&r, 0);
        let data_type = get_mysql_str(&r, 1);
        let col_type = get_mysql_str(&r, 2);
        let extra = get_mysql_str(&r, 3).to_ascii_uppercase();
        if extra.contains("GENERATED") {
            continue;
        }
        let quoted = SqlDialect::MySql.quote_ident(&cname);
        let (select_expr, kind) = mysql_select_expr_and_kind(&quoted, &data_type, &col_type);
        cols.push((cname, quoted, select_expr, kind));
    }
    if cols.is_empty() {
        return Ok(0);
    }

    let q_src = qualify_mysql_table(Some(src_db), table_name);
    let q_tgt = qualify_mysql_table(Some(tgt_db), table_name);
    let select_list = cols
        .iter()
        .map(|(_, _, expr, _)| expr.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let col_list = cols
        .iter()
        .map(|(_, quoted, _, _)| quoted.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let select_sql = format!("SELECT {} FROM {}", select_list, q_src);
    let insert_prefix = format!("{} INTO {} ({}) VALUES ", insert_verb, q_tgt, col_list);
    let col_kinds: Vec<ColKind> = cols.iter().map(|(_, _, _, k)| *k).collect();
    let col_names: Vec<String> = cols.into_iter().map(|(n, _, _, _)| n).collect();

    let (tx, mut rx) = mpsc::channel::<MigrateBatch>(BATCH_CHANNEL_CAPACITY);
    let tgt_p = tgt_pool.clone();
    let stop_c = stop_signal.clone();
    let pctx_c = pctx.clone();
    let tbl_c = table_name.to_string();
    let att_rows_c = attempt_rows.clone();
    let att_bytes_c = attempt_bytes.clone();

    let mut consumer_guard = AbortOnDrop::new(tokio::spawn(async move {
        let mut applied_rows = 0u64;
        while let Some(batch) = rx.recv().await {
            if stop_c.load(Ordering::SeqCst) != STOP_NONE {
                return Err("STOPPED".to_string());
            }
            let b_rows = batch.rows;
            let b_bytes = batch.bytes;
            await_with_stop(&stop_c, DATA_EXEC_TIMEOUT, "menulis batch MySQL", async {
                sqlx::query(batch.sql.as_str())
                    .execute(&tgt_p)
                    .await
                    .map_err(|e| format!("INSERT '{}' gagal: {}", tbl_c, e))
            })
            .await?;
            applied_rows += b_rows;
            att_rows_c.fetch_add(b_rows, Ordering::Relaxed);
            att_bytes_c.fetch_add(b_bytes, Ordering::Relaxed);
            pctx_c.migrated_rows.fetch_add(b_rows, Ordering::Relaxed);
            pctx_c.bytes_streamed.fetch_add(b_bytes, Ordering::Relaxed);
            pctx_c.emit_data_throttled(
                &tbl_c,
                format!("Streaming '{}': {} baris...", tbl_c, applied_rows),
            );
        }
        Ok(applied_rows)
    }));

    let mut stream = sqlx::query(select_sql.as_str()).fetch(src_pool);
    let mut last_batch_cap = 64 * 1024usize.min(max_stmt_bytes);
    let mut buf = String::with_capacity(last_batch_cap);
    buf.push_str(&insert_prefix);
    let mut rows_in_buf = 0usize;
    let mut producer_err: Option<String> = None;

    loop {
        if stop_signal.load(Ordering::SeqCst) != STOP_NONE {
            producer_err = Some("STOPPED".to_string());
            break;
        }
        match await_stream_next(
            stop_signal,
            STREAM_NEXT_TIMEOUT,
            "membaca baris MySQL",
            stream.try_next(),
        )
        .await
        {
            Ok(Some(row)) => {
                if rows_in_buf > 0 {
                    buf.push(',');
                }
                buf.push('(');
                for (idx, kind) in col_kinds.iter().enumerate() {
                    if idx > 0 {
                        buf.push(',');
                    }
                    if let Err(err) = try_write_mysql_cell(&row, idx, *kind, &mut buf) {
                        producer_err = Some(format!(
                            "Gagal membaca nilai '{}.{}': {}",
                            table_name, col_names[idx], err
                        ));
                        break;
                    }
                }
                if producer_err.is_some() {
                    break;
                }
                buf.push(')');
                rows_in_buf += 1;

                if rows_in_buf >= batch_rows || buf.len() >= max_stmt_bytes {
                    buf.push(';');
                    let blen = buf.len();
                    last_batch_cap = blen.clamp(64 * 1024, max_stmt_bytes);
                    let batch = MigrateBatch {
                        bytes: blen as u64,
                        rows: rows_in_buf as u64,
                        sql: std::mem::take(&mut buf),
                    };
                    if tx.send(batch).await.is_err() {
                        break;
                    }
                    buf.reserve(last_batch_cap);
                    buf.push_str(&insert_prefix);
                    rows_in_buf = 0;
                }
            }
            Ok(None) => break,
            Err(e) if e == "STOPPED" => {
                producer_err = Some(e);
                break;
            }
            Err(e) => {
                producer_err = Some(format!("SELECT '{}' gagal: {}", table_name, e));
                break;
            }
        }
    }

    drop(stream);

    if let Some(pe) = producer_err {
        // Abort consumer immediately so buffered batches stop writing to target
        drop(tx);
        consumer_guard.abort_now();
        if let Some(h) = consumer_guard.take() {
            let _ = h.await;
        }
        return Err(pe);
    }

    if rows_in_buf > 0 {
        buf.push(';');
        let batch = MigrateBatch {
            bytes: buf.len() as u64,
            rows: rows_in_buf as u64,
            sql: buf,
        };
        let _ = tx.send(batch).await;
    }
    drop(tx);

    let consumer = consumer_guard
        .take()
        .expect("consumer handle must still exist");
    consumer
        .await
        .map_err(|e| format!("Consumer MySQL panic: {}", e))?
}

async fn migrate_mysql_routine(
    src_pool: &sqlx::MySqlPool,
    tgt_pool: &sqlx::MySqlPool,
    src_db: &str,
    name: &str,
    kind: &str,
    strip_definer: bool,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    let q_src = qualify_mysql_table(Some(src_db), name);
    let q_name = SqlDialect::MySql.quote_ident(name);
    let show_sql = format!("SHOW CREATE {} {}", kind, q_src);
    let row = await_with_stop(stop_signal, QUERY_TIMEOUT, "SHOW CREATE ROUTINE", async {
        sqlx::query(show_sql.as_str())
            .fetch_one(src_pool)
            .await
            .map_err(|e| format!("SHOW CREATE {} '{}' gagal: {}", kind, name, e))
    })
    .await?;

    let col_name = if kind == "PROCEDURE" {
        "Create Procedure"
    } else {
        "Create Function"
    };
    let mut create_sql = get_mysql_str_by_name(&row, col_name);
    if create_sql.is_empty() {
        create_sql = get_mysql_str(&row, 2);
    }
    if create_sql.trim().is_empty() {
        return Err(format!("Definisi {} '{}' kosong (cek hak akses).", kind, name));
    }
    if strip_definer {
        create_sql = strip_mysql_definer(&create_sql);
    }

    let drop_sql = format!("DROP {} IF EXISTS {}", kind, q_name);
    await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP ROUTINE", async {
        sqlx::query(drop_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("DROP {} '{}' gagal: {}", kind, name, e))
    })
    .await?;
    await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE ROUTINE", async {
        sqlx::query(create_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("CREATE {} '{}' gagal: {}", kind, name, e))
    })
    .await?;
    Ok(())
}

async fn migrate_mysql_view(
    src_pool: &sqlx::MySqlPool,
    tgt_pool: &sqlx::MySqlPool,
    src_db: &str,
    tgt_db: &str,
    name: &str,
    strip_definer: bool,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    let q_src = qualify_mysql_table(Some(src_db), name);
    let show_sql = format!("SHOW CREATE VIEW {}", q_src);
    let row = await_with_stop(stop_signal, QUERY_TIMEOUT, "SHOW CREATE VIEW", async {
        sqlx::query(show_sql.as_str())
            .fetch_one(src_pool)
            .await
            .map_err(|e| format!("SHOW CREATE VIEW '{}' gagal: {}", name, e))
    })
    .await?;

    let mut create_sql = get_mysql_str_by_name(&row, "Create View");
    if create_sql.is_empty() {
        create_sql = get_mysql_str(&row, 1);
    }
    if create_sql.trim().is_empty() {
        return Err(format!("Definisi VIEW '{}' kosong (cek hak akses).", name));
    }
    if strip_definer {
        create_sql = strip_mysql_definer(&create_sql);
    }
    if src_db != tgt_db {
        create_sql = rewrite_mysql_view_schema(&create_sql, src_db, tgt_db);
    }
    // Prefer CREATE OR REPLACE VIEW so failed dependency pass never destroys an existing view
    if create_sql.trim_start().to_ascii_uppercase().starts_with("CREATE ")
        && !create_sql.to_ascii_uppercase().contains("OR REPLACE")
    {
        let trimmed = create_sql.trim_start();
        create_sql = format!("CREATE OR REPLACE {}", &trimmed["CREATE ".len()..]);
    }

    await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE VIEW", async {
        sqlx::query(create_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("CREATE VIEW '{}' gagal: {}", name, e))
    })
    .await?;
    Ok(())
}

async fn migrate_mysql_trigger(
    src_pool: &sqlx::MySqlPool,
    tgt_pool: &sqlx::MySqlPool,
    src_db: &str,
    name: &str,
    strip_definer: bool,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    let q_src = qualify_mysql_table(Some(src_db), name);
    let q_name = SqlDialect::MySql.quote_ident(name);
    let show_sql = format!("SHOW CREATE TRIGGER {}", q_src);
    let row = await_with_stop(stop_signal, QUERY_TIMEOUT, "SHOW CREATE TRIGGER", async {
        sqlx::query(show_sql.as_str())
            .fetch_one(src_pool)
            .await
            .map_err(|e| format!("SHOW CREATE TRIGGER '{}' gagal: {}", name, e))
    })
    .await?;

    let mut create_sql = get_mysql_str_by_name(&row, "SQL Original Statement");
    if create_sql.is_empty() {
        create_sql = get_mysql_str(&row, 2);
    }
    if create_sql.trim().is_empty() {
        return Err(format!("Definisi TRIGGER '{}' kosong (cek hak akses).", name));
    }
    if strip_definer {
        create_sql = strip_mysql_definer(&create_sql);
    }

    let drop_sql = format!("DROP TRIGGER IF EXISTS {}", q_name);
    await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP TRIGGER", async {
        sqlx::query(drop_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("DROP TRIGGER '{}' gagal: {}", name, e))
    })
    .await?;
    await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE TRIGGER", async {
        sqlx::query(create_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("CREATE TRIGGER '{}' gagal: {}", name, e))
    })
    .await?;
    Ok(())
}

async fn migrate_mysql_event(
    src_pool: &sqlx::MySqlPool,
    tgt_pool: &sqlx::MySqlPool,
    src_db: &str,
    name: &str,
    strip_definer: bool,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    let q_src = qualify_mysql_table(Some(src_db), name);
    let q_name = SqlDialect::MySql.quote_ident(name);
    let show_sql = format!("SHOW CREATE EVENT {}", q_src);
    let row = await_with_stop(stop_signal, QUERY_TIMEOUT, "SHOW CREATE EVENT", async {
        sqlx::query(show_sql.as_str())
            .fetch_one(src_pool)
            .await
            .map_err(|e| format!("SHOW CREATE EVENT '{}' gagal: {}", name, e))
    })
    .await?;

    let mut create_sql = get_mysql_str_by_name(&row, "Create Event");
    if create_sql.is_empty() {
        create_sql = get_mysql_str(&row, 3);
    }
    if create_sql.trim().is_empty() {
        return Err(format!("Definisi EVENT '{}' kosong (cek hak akses).", name));
    }
    if strip_definer {
        create_sql = strip_mysql_definer(&create_sql);
    }

    let drop_sql = format!("DROP EVENT IF EXISTS {}", q_name);
    await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP EVENT", async {
        sqlx::query(drop_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("DROP EVENT '{}' gagal: {}", name, e))
    })
    .await?;
    await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE EVENT", async {
        sqlx::query(create_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("CREATE EVENT '{}' gagal: {}", name, e))
    })
    .await?;
    Ok(())
}

// --- PostgreSQL Migration ---

#[allow(clippy::too_many_arguments)]
async fn run_pg_migration(
    stop_signal: &Arc<AtomicU8>,
    src_cfg: &DbConnectionConfig,
    tgt_cfg: &DbConnectionConfig,
    src_db: &str,
    tgt_db: &str,
    req: &DbMigrateRequest,
    concurrency: usize,
    batch_rows: usize,
    max_stmt_bytes: usize,
    pctx: &ProgressCtx,
    rstate: &mut MigrateResumeState,
    warnings: &mut Vec<String>,
    errors: &mut Vec<String>,
    tables_migrated: &mut usize,
    views_migrated: &mut usize,
    triggers_migrated: &mut usize,
    routines_migrated: &mut usize,
) -> Result<(), String> {
    if req.create_target_db {
        ensure_pg_target_db(tgt_cfg, tgt_db).await?;
    }
    let (src_pool, _) =
        connect_pg_pool(&with_db(src_cfg, src_db), (concurrency + 1) as u32, false, false).await?;
    let (tgt_pool, fk_warn) = match connect_pg_pool(
        &with_db(tgt_cfg, tgt_db),
        (concurrency + 1) as u32,
        req.disable_fk_checks,
        true,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            src_pool.close().await;
            return Err(e);
        }
    };
    if let Some(w) = fk_warn {
        push_bounded(warnings, w);
    }

    let want_structure = req.data_mode != "data_only";
    let want_data = req.data_mode != "structure_only";

    let res = (async {
        // Phase 1: Table DDL (defer secondary indexes & FKs for speed and order-safety)
        for tbl in &req.tables {
            check_stop(stop_signal)?;
            if rstate.completed_ddl_tables.contains(tbl) || rstate.skipped_tables.contains(tbl) {
                continue;
            }
            let exists = pg_table_exists(&tgt_pool, tbl).await?;
            if req.conflict_mode == "skip_existing" && exists {
                rstate.skipped_tables.insert(tbl.clone());
                save_resume_state(&req.migrate_id, rstate);
                pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                pctx.emit(
                    "structure",
                    tbl,
                    "running",
                    0,
                    false,
                    format!("Lewati tabel '{}' (sudah ada di target).", tbl),
                    Some(DbMigrateObjectLog {
                        phase: "structure".into(),
                        object_type: "TABLE".into(),
                        name: tbl.clone(),
                        status: "skipped".into(),
                        rows: 0,
                        message: "Tabel sudah ada di target".into(),
                    }),
                );
                continue;
            }

            if want_structure {
                pctx.emit(
                    "structure",
                    tbl,
                    "running",
                    0,
                    false,
                    format!("Membuat struktur tabel '{}'...", tbl),
                    None,
                );
                match pg_prepare_table_ddl(
                    &src_pool,
                    &tgt_pool,
                    tbl,
                    exists,
                    &req.conflict_mode,
                    stop_signal,
                    &mut rstate.deferred_indexes,
                    &mut rstate.deferred_fks,
                    warnings,
                )
                .await
                {
                    Ok(()) => {}
                    Err(e) if e == "STOPPED" => return Err(e),
                    Err(e) => {
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "structure",
                            "TABLE",
                            tbl,
                            e,
                        )?;
                        rstate.skipped_tables.insert(tbl.clone());
                        save_resume_state(&req.migrate_id, rstate);
                        continue;
                    }
                }
            } else if req.conflict_mode == "truncate" && exists {
                let q_tbl = SqlDialect::Postgres.quote_ident(tbl);
                let step = await_with_stop(
                    stop_signal,
                    DATA_EXEC_TIMEOUT,
                    "TRUNCATE tabel PostgreSQL",
                    async {
                        sqlx::query(format!("TRUNCATE TABLE {}", q_tbl).as_str())
                            .execute(&tgt_pool)
                            .await
                            .map_err(|e| format!("TRUNCATE '{}' gagal: {}", tbl, e))
                    },
                )
                .await;
                if let Err(e) = step {
                    if e == "STOPPED" {
                        return Err(e);
                    }
                    handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "structure",
                        "TABLE",
                        tbl,
                        e,
                    )?;
                    rstate.skipped_tables.insert(tbl.clone());
                    save_resume_state(&req.migrate_id, rstate);
                    continue;
                }
            }

            rstate.completed_ddl_tables.insert(tbl.clone());
            save_resume_state(&req.migrate_id, rstate);
            if !want_data {
                *tables_migrated += 1;
                pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                pctx.emit(
                    "structure",
                    tbl,
                    "running",
                    0,
                    false,
                    format!("Struktur tabel '{}' selesai.", tbl),
                    Some(DbMigrateObjectLog {
                        phase: "structure".into(),
                        object_type: "TABLE".into(),
                        name: tbl.clone(),
                        status: "ok".into(),
                        rows: 0,
                        message: "Struktur dibuat".into(),
                    }),
                );
            }
        }

        // Phase 2: Data streaming
        if want_data {
            let sem = Arc::new(Semaphore::new(concurrency));
            let mut join_set = tokio::task::JoinSet::new();
            let completed_data = Arc::new(Mutex::new(rstate.completed_data_tables.clone()));
            let seq_warnings = Arc::new(Mutex::new(Vec::<String>::new()));
            let mut in_flight: HashSet<String> = HashSet::new();

            for tbl in &req.tables {
                if rstate.skipped_tables.contains(tbl) || rstate.completed_data_tables.contains(tbl) {
                    continue;
                }
                let permit = match sem.clone().acquire_owned().await {
                    Ok(p) => p,
                    Err(e) => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        join_set.abort_all();
                        return Err(e.to_string());
                    }
                };
                if let Err(e) = check_stop(stop_signal) {
                    rstate.completed_data_tables = completed_data.lock().clone();
                    if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                        for t in &in_flight {
                            if !rstate.completed_data_tables.contains(t) {
                                rstate.completed_ddl_tables.remove(t);
                            }
                        }
                    }
                    join_set.abort_all();
                    return Err(e);
                }

                let src_p = src_pool.clone();
                let tgt_p = tgt_pool.clone();
                let tbl_s = tbl.clone();
                let stop_c = stop_signal.clone();
                let pctx_c = pctx.clone();
                let conflict = req.conflict_mode.clone();
                let done_set = completed_data.clone();
                let seq_warns_c = seq_warnings.clone();
                let reset_seq = req.reset_pg_sequences;
                in_flight.insert(tbl.clone());

                join_set.spawn(async move {
                    let _p = permit;
                    let r = stream_pg_table_once(
                        &src_p,
                        &tgt_p,
                        &tbl_s,
                        &conflict,
                        batch_rows,
                        max_stmt_bytes,
                        &stop_c,
                        &pctx_c,
                    )
                    .await;
                    if let Ok(rows) = r {
                        if reset_seq {
                            if let Err(se) = pg_reset_table_sequences(&tgt_p, &tbl_s).await {
                                seq_warns_c
                                    .lock()
                                    .push(format!("Gagal reset sequence '{}': {}", tbl_s, se));
                            }
                        }
                        done_set.lock().insert(tbl_s.clone());
                        pctx_c.completed_objects.fetch_add(1, Ordering::Relaxed);
                        pctx_c.emit(
                            "data",
                            &tbl_s,
                            "running",
                            0,
                            false,
                            format!("Tabel '{}' selesai ({} baris).", tbl_s, rows),
                            Some(DbMigrateObjectLog {
                                phase: "data".into(),
                                object_type: "TABLE".into(),
                                name: tbl_s.clone(),
                                status: "ok".into(),
                                rows,
                                message: format!("{} baris dimigrasikan", rows),
                            }),
                        );
                    }
                    (tbl_s, r)
                });
            }

            while let Some(joined) = join_set.join_next().await {
                let (tbl_s, res) = match joined {
                    Ok(v) => v,
                    Err(e) => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        join_set.abort_all();
                        return Err(format!("Task migrasi PG gagal: {}", e));
                    }
                };
                in_flight.remove(&tbl_s);
                match res {
                    Ok(_) => *tables_migrated += 1,
                    Err(e) if e == "STOPPED" => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                            rstate.completed_ddl_tables.remove(&tbl_s);
                            for t in &in_flight {
                                if !rstate.completed_data_tables.contains(t) {
                                    rstate.completed_ddl_tables.remove(t);
                                }
                            }
                        }
                        join_set.abort_all();
                        return Err(e);
                    }
                    Err(e) => {
                        rstate.completed_data_tables = completed_data.lock().clone();
                        if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                            rstate.completed_ddl_tables.remove(&tbl_s);
                        }
                        if let Err(err_out) = handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "data",
                            "TABLE",
                            &tbl_s,
                            e,
                        ) {
                            if req.conflict_mode == "drop_recreate" || req.conflict_mode == "truncate" {
                                for t in &in_flight {
                                    if !rstate.completed_data_tables.contains(t) {
                                        rstate.completed_ddl_tables.remove(t);
                                    }
                                }
                            }
                            join_set.abort_all();
                            return Err(err_out);
                        }
                    }
                }
            }
            for w in seq_warnings.lock().drain(..) {
                push_bounded(warnings, w);
            }
            rstate.completed_data_tables = completed_data.lock().clone();
            save_resume_state(&req.migrate_id, rstate);
        }

        // Apply deferred indexes & FK constraints after data load (persisted in rstate across resume)
        if want_structure {
            let skip_existing = req.conflict_mode == "skip_existing";
            let indexes = std::mem::take(&mut rstate.deferred_indexes);
            for (i, (tbl, idx_sql)) in indexes.iter().enumerate() {
                if let Err(e) = check_stop(stop_signal) {
                    rstate.deferred_indexes = indexes[i..].to_vec();
                    save_resume_state(&req.migrate_id, rstate);
                    return Err(e);
                }
                let exec_res = await_with_stop(
                    stop_signal,
                    DATA_EXEC_TIMEOUT,
                    "membuat index PostgreSQL",
                    async {
                        sqlx::query(idx_sql.as_str())
                            .execute(&tgt_pool)
                            .await
                            .map_err(|e| format!("Gagal membuat index pada '{}': {}", tbl, e))
                    },
                )
                .await;
                if let Err(e) = exec_res {
                    if e == "STOPPED" {
                        rstate.deferred_indexes = indexes[i..].to_vec();
                        save_resume_state(&req.migrate_id, rstate);
                        return Err(e);
                    }
                    if req.continue_on_error {
                        push_bounded(warnings, e.clone());
                        pctx.emit(
                            "structure",
                            tbl,
                            "running",
                            0,
                            false,
                            e.clone(),
                            Some(DbMigrateObjectLog {
                                phase: "structure".into(),
                                object_type: "INDEX".into(),
                                name: tbl.clone(),
                                status: "warning".into(),
                                rows: 0,
                                message: e,
                            }),
                        );
                    } else {
                        rstate.deferred_indexes = indexes[i..].to_vec();
                        save_resume_state(&req.migrate_id, rstate);
                        return Err(e);
                    }
                }
            }

            let fks = std::mem::take(&mut rstate.deferred_fks);
            for (i, (tbl, cname, cdef)) in fks.iter().enumerate() {
                if let Err(e) = check_stop(stop_signal) {
                    rstate.deferred_fks = fks[i..].to_vec();
                    save_resume_state(&req.migrate_id, rstate);
                    return Err(e);
                }
                let fk_sql = format!(
                    "ALTER TABLE {} ADD CONSTRAINT {} {}",
                    SqlDialect::Postgres.quote_ident(tbl),
                    SqlDialect::Postgres.quote_ident(cname),
                    cdef
                );
                let exec_res = await_with_stop(
                    stop_signal,
                    DATA_EXEC_TIMEOUT,
                    "menambahkan FK PostgreSQL",
                    async {
                        sqlx::query(fk_sql.as_str())
                            .execute(&tgt_pool)
                            .await
                            .map_err(|e| {
                                format!("Gagal menambahkan FK '{}' pada '{}': {}", cname, tbl, e)
                            })
                    },
                )
                .await;
                if let Err(e) = exec_res {
                    if e == "STOPPED" {
                        rstate.deferred_fks = fks[i..].to_vec();
                        save_resume_state(&req.migrate_id, rstate);
                        return Err(e);
                    }
                    if req.continue_on_error {
                        push_bounded(warnings, e.clone());
                        pctx.emit(
                            "structure",
                            tbl,
                            "running",
                            0,
                            false,
                            e.clone(),
                            Some(DbMigrateObjectLog {
                                phase: "structure".into(),
                                object_type: "FK".into(),
                                name: cname.clone(),
                                status: "warning".into(),
                                rows: 0,
                                message: e,
                            }),
                        );
                    } else {
                        rstate.deferred_fks = fks[i..].to_vec();
                        save_resume_state(&req.migrate_id, rstate);
                        return Err(e);
                    }
                }
            }
            save_resume_state(&req.migrate_id, rstate);

            // Phase 3: Routines (with dependency retry pass)
            let mut pending_routines: Vec<DbMigrateRoutineRef> = req
                .routines
                .iter()
                .filter(|rt| !rstate.completed_routines.contains(&format!("{}:{}", rt.kind, rt.name)))
                .cloned()
                .collect();
            let mut last_rt_errs: HashMap<String, String> = HashMap::new();
            while !pending_routines.is_empty() {
                check_stop(stop_signal)?;
                let mut next_pending = Vec::new();
                let mut made_progress = false;
                for rt in pending_routines {
                    check_stop(stop_signal)?;
                    let key = format!("{}:{}", rt.kind, rt.name);
                    if skip_existing && pg_routine_exists(&tgt_pool, &rt.name).await? {
                        made_progress = true;
                        rstate.completed_routines.insert(key);
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "routines",
                            &rt.name,
                            "running",
                            0,
                            false,
                            format!("Lewati {} '{}' (sudah ada).", rt.kind, rt.name),
                            Some(DbMigrateObjectLog {
                                phase: "routines".into(),
                                object_type: rt.kind.clone(),
                                name: rt.name.clone(),
                                status: "skipped".into(),
                                rows: 0,
                                message: "Sudah ada di target".into(),
                            }),
                        );
                        continue;
                    }
                    match migrate_pg_routine(&src_pool, &tgt_pool, &rt.name, stop_signal).await {
                        Ok(()) => {
                            made_progress = true;
                            *routines_migrated += 1;
                            rstate.completed_routines.insert(key);
                            pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                            save_resume_state(&req.migrate_id, rstate);
                            pctx.emit(
                                "routines",
                                &rt.name,
                                "running",
                                0,
                                false,
                                format!("{} '{}' selesai.", rt.kind, rt.name),
                                Some(DbMigrateObjectLog {
                                    phase: "routines".into(),
                                    object_type: rt.kind.clone(),
                                    name: rt.name.clone(),
                                    status: "ok".into(),
                                    rows: 0,
                                    message: "Berhasil dibuat".into(),
                                }),
                            );
                        }
                        Err(e) if e == "STOPPED" => return Err(e),
                        Err(e) => {
                            last_rt_errs.insert(key, e);
                            next_pending.push(rt);
                        }
                    }
                }
                if !made_progress {
                    for rt in next_pending {
                        let key = format!("{}:{}", rt.kind, rt.name);
                        let e = last_rt_errs
                            .remove(&key)
                            .unwrap_or_else(|| "Gagal membuat routine".to_string());
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "routines",
                            &rt.kind,
                            &rt.name,
                            e,
                        )?;
                    }
                    break;
                }
                pending_routines = next_pending;
            }

            // Phase 4: Views (with dependency retry pass)
            let mut pending_views: Vec<String> = req
                .views
                .iter()
                .filter(|v| !rstate.completed_views.contains(*v))
                .cloned()
                .collect();
            let mut last_view_errs: HashMap<String, String> = HashMap::new();
            while !pending_views.is_empty() {
                check_stop(stop_signal)?;
                let mut next_pending = Vec::new();
                let mut made_progress = false;
                for vname in pending_views {
                    check_stop(stop_signal)?;
                    if skip_existing && pg_view_exists(&tgt_pool, &vname).await? {
                        made_progress = true;
                        rstate.completed_views.insert(vname.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "views",
                            &vname,
                            "running",
                            0,
                            false,
                            format!("Lewati view '{}' (sudah ada).", vname),
                            Some(DbMigrateObjectLog {
                                phase: "views".into(),
                                object_type: "VIEW".into(),
                                name: vname.clone(),
                                status: "skipped".into(),
                                rows: 0,
                                message: "Sudah ada di target".into(),
                            }),
                        );
                        continue;
                    }
                    match migrate_pg_view(&src_pool, &tgt_pool, &vname, stop_signal).await {
                        Ok(()) => {
                            made_progress = true;
                            *views_migrated += 1;
                            rstate.completed_views.insert(vname.clone());
                            pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                            save_resume_state(&req.migrate_id, rstate);
                            pctx.emit(
                                "views",
                                &vname,
                                "running",
                                0,
                                false,
                                format!("View '{}' selesai.", vname),
                                Some(DbMigrateObjectLog {
                                    phase: "views".into(),
                                    object_type: "VIEW".into(),
                                    name: vname.clone(),
                                    status: "ok".into(),
                                    rows: 0,
                                    message: "Berhasil dibuat".into(),
                                }),
                            );
                        }
                        Err(e) if e == "STOPPED" => return Err(e),
                        Err(e) => {
                            last_view_errs.insert(vname.clone(), e);
                            next_pending.push(vname);
                        }
                    }
                }
                if !made_progress {
                    for vname in next_pending {
                        let e = last_view_errs
                            .remove(&vname)
                            .unwrap_or_else(|| "Gagal membuat view".to_string());
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "views",
                            "VIEW",
                            &vname,
                            e,
                        )?;
                    }
                    break;
                }
                pending_views = next_pending;
            }

            // Phase 5: Triggers
            for tkey in &req.triggers {
                check_stop(stop_signal)?;
                if rstate.completed_triggers.contains(tkey) {
                    continue;
                }
                if skip_existing && pg_trigger_exists(&tgt_pool, tkey).await? {
                    rstate.completed_triggers.insert(tkey.clone());
                    pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                    save_resume_state(&req.migrate_id, rstate);
                    pctx.emit(
                        "triggers",
                        tkey,
                        "running",
                        0,
                        false,
                        format!("Lewati trigger '{}' (sudah ada).", tkey),
                        Some(DbMigrateObjectLog {
                            phase: "triggers".into(),
                            object_type: "TRIGGER".into(),
                            name: tkey.clone(),
                            status: "skipped".into(),
                            rows: 0,
                            message: "Sudah ada di target".into(),
                        }),
                    );
                    continue;
                }
                match migrate_pg_trigger(&src_pool, &tgt_pool, tkey, stop_signal).await {
                    Ok(()) => {
                        *triggers_migrated += 1;
                        rstate.completed_triggers.insert(tkey.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "triggers",
                            tkey,
                            "running",
                            0,
                            false,
                            format!("Trigger '{}' selesai.", tkey),
                            Some(DbMigrateObjectLog {
                                phase: "triggers".into(),
                                object_type: "TRIGGER".into(),
                                name: tkey.clone(),
                                status: "ok".into(),
                                rows: 0,
                                message: "Berhasil dibuat".into(),
                            }),
                        );
                    }
                    Err(e) if e == "STOPPED" => return Err(e),
                    Err(e) => handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "triggers",
                        "TRIGGER",
                        tkey,
                        e,
                    )?,
                }
            }
        }
        Ok(())
    })
    .await;

    src_pool.close().await;
    tgt_pool.close().await;
    res
}

async fn pg_table_exists(pool: &sqlx::PgPool, table_name: &str) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1
         FROM pg_catalog.pg_class c
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1 AND c.relkind IN ('r', 'p')
         LIMIT 1",
    )
    .bind(table_name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek tabel PG '{}': {}", table_name, e))?;
    Ok(row.is_some())
}

async fn pg_view_exists(pool: &sqlx::PgPool, name: &str) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1
         FROM pg_catalog.pg_class c
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1 AND c.relkind IN ('v', 'm')
         LIMIT 1",
    )
    .bind(name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek view PG '{}': {}", name, e))?;
    Ok(row.is_some())
}

async fn pg_routine_exists(pool: &sqlx::PgPool, sig: &str) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1
         FROM pg_catalog.pg_proc p
         JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
         WHERE n.nspname = current_schema()
           AND (p.proname || '(' || pg_catalog.pg_get_function_identity_arguments(p.oid) || ')') = $1
         LIMIT 1",
    )
    .bind(sig)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek routine PG '{}': {}", sig, e))?;
    Ok(row.is_some())
}

async fn pg_trigger_exists(pool: &sqlx::PgPool, trigger_key: &str) -> Result<bool, String> {
    let Some((tbl, tname)) = trigger_key.split_once("::") else {
        return Ok(false);
    };
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1
         FROM pg_catalog.pg_trigger t
         JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1 AND t.tgname = $2 AND NOT t.tgisinternal
         LIMIT 1",
    )
    .bind(tbl)
    .bind(tname)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek trigger PG '{}': {}", trigger_key, e))?;
    Ok(row.is_some())
}

#[allow(clippy::too_many_arguments)]
async fn pg_prepare_table_ddl(
    src_pool: &sqlx::PgPool,
    tgt_pool: &sqlx::PgPool,
    table_name: &str,
    exists: bool,
    conflict_mode: &str,
    stop_signal: &Arc<AtomicU8>,
    deferred_indexes: &mut Vec<(String, String)>,
    deferred_fks: &mut Vec<(String, String, String)>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let q_tbl = SqlDialect::Postgres.quote_ident(table_name);
    if conflict_mode == "truncate" && exists {
        await_with_stop(stop_signal, DATA_EXEC_TIMEOUT, "TRUNCATE tabel PG", async {
            sqlx::query(format!("TRUNCATE TABLE {}", q_tbl).as_str())
                .execute(tgt_pool)
                .await
                .map_err(|e| format!("TRUNCATE '{}' gagal: {}", table_name, e))
        })
        .await?;
        return Ok(());
    }
    if (conflict_mode == "append" || conflict_mode == "append_ignore") && exists {
        return Ok(());
    }

    let cols: Vec<(String, String, bool, Option<String>, String, String)> = sqlx::query_as(
        "SELECT a.attname,
                pg_catalog.format_type(a.atttypid, a.atttypmod),
                a.attnotnull,
                pg_catalog.pg_get_expr(d.adbin, d.adrelid),
                a.attidentity::text,
                a.attgenerated::text
         FROM pg_catalog.pg_attribute a
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         LEFT JOIN pg_catalog.pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
         WHERE n.nspname = current_schema() AND c.relname = $1 AND a.attnum > 0 AND NOT a.attisdropped
         ORDER BY a.attnum",
    )
    .bind(table_name)
    .fetch_all(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca kolom PG '{}': {}", table_name, e))?;

    let constraints: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT con.contype::text, con.conname, pg_catalog.pg_get_constraintdef(con.oid, true)
         FROM pg_catalog.pg_constraint con
         JOIN pg_catalog.pg_class c ON c.oid = con.conrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1 AND con.contype IN ('p', 'u', 'c', 'f', 'x')
         ORDER BY con.contype, con.conname",
    )
    .bind(table_name)
    .fetch_all(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca constraint PG '{}': {}", table_name, e))?;

    let mut lines: Vec<String> = Vec::with_capacity(cols.len() + constraints.len());
    for (col_name, mut dtype, not_null, def_expr, attid, attgen) in cols {
        let mut line = format!("  {} ", SqlDialect::Postgres.quote_ident(&col_name));
        let mut seq_serial = false;
        if attid == "a" || attid == "d" {
            let mode = if attid == "a" { "ALWAYS" } else { "BY DEFAULT" };
            let _ = write!(line, "{} GENERATED {} AS IDENTITY", dtype, mode);
        } else if !attgen.is_empty() {
            if let Some(d) = def_expr {
                let kind = if attgen == "v" { "VIRTUAL" } else { "STORED" };
                let _ = write!(line, "{} GENERATED ALWAYS AS ({}) {}", dtype, d, kind);
            } else {
                line.push_str(&dtype);
            }
        } else {
            // Only convert nextval(...) to SERIAL when NOT NULL so nullable columns stay nullable
            if let Some(ref d) = def_expr {
                if d.starts_with("nextval(") {
                    if not_null {
                        dtype = match dtype.as_str() {
                            "bigint" => {
                                seq_serial = true;
                                "BIGSERIAL".to_string()
                            }
                            "smallint" => {
                                seq_serial = true;
                                "SMALLSERIAL".to_string()
                            }
                            "integer" => {
                                seq_serial = true;
                                "SERIAL".to_string()
                            }
                            _ => dtype,
                        };
                    } else {
                        push_bounded(
                            warnings,
                            format!(
                                "Kolom nullable '{}.{}' memiliki DEFAULT nextval(...); pastikan sequence terkait tersedia di target.",
                                table_name, col_name
                            ),
                        );
                    }
                }
            }
            line.push_str(&dtype);
            if !seq_serial {
                if let Some(d) = def_expr {
                    let _ = write!(line, " DEFAULT {}", d);
                }
            }
        }
        if not_null && attid != "a" && attid != "d" {
            line.push_str(" NOT NULL");
        }
        lines.push(line);
    }

    let mut pending_fks: Vec<(String, String, String)> = Vec::new();
    for (contype, cname, cdef) in constraints {
        if contype == "f" {
            pending_fks.push((table_name.to_string(), cname, cdef));
        } else {
            lines.push(format!(
                "  CONSTRAINT {} {}",
                SqlDialect::Postgres.quote_ident(&cname),
                cdef
            ));
        }
    }

    if conflict_mode == "drop_recreate" {
        let drop_sql = format!("DROP TABLE IF EXISTS {}", q_tbl);
        await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP TABLE PG", async {
            sqlx::query(drop_sql.as_str())
                .execute(tgt_pool)
                .await
                .map_err(|e| format!("DROP TABLE PG '{}' gagal: {}", table_name, e))
        })
        .await?;
    }

    let if_not_exists = if conflict_mode == "append" || conflict_mode == "append_ignore" {
        "IF NOT EXISTS "
    } else {
        ""
    };
    let create_sql = format!("CREATE TABLE {}{} (\n{}\n)", if_not_exists, q_tbl, lines.join(",\n"));
    await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE TABLE PG", async {
        sqlx::query(create_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("CREATE TABLE PG '{}' gagal: {}", table_name, e))
    })
    .await?;

    // Only register deferred FKs AFTER CREATE TABLE succeeds
    deferred_fks.extend(pending_fks);

    let indexes: Vec<(String,)> = sqlx::query_as(
        "SELECT pg_catalog.pg_get_indexdef(i.indexrelid)
         FROM pg_catalog.pg_index i
         JOIN pg_catalog.pg_class c ON c.oid = i.indrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         LEFT JOIN pg_catalog.pg_constraint con ON con.conindid = i.indexrelid
         WHERE n.nspname = current_schema() AND c.relname = $1 AND con.oid IS NULL",
    )
    .bind(table_name)
    .fetch_all(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca index PG '{}': {}", table_name, e))?;
    for (idx_def,) in indexes {
        deferred_indexes.push((table_name.to_string(), idx_def));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn stream_pg_table_once(
    src_pool: &sqlx::PgPool,
    tgt_pool: &sqlx::PgPool,
    table_name: &str,
    conflict_mode: &str,
    batch_rows: usize,
    max_stmt_bytes: usize,
    stop_signal: &Arc<AtomicU8>,
    pctx: &ProgressCtx,
) -> Result<u64, String> {
    let cols: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT a.attname, t.typname, a.attidentity::text
         FROM pg_catalog.pg_attribute a
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         JOIN pg_catalog.pg_type t ON t.oid = a.atttypid
         WHERE n.nspname = current_schema()
           AND c.relname = $1
           AND a.attnum > 0
           AND NOT a.attisdropped
           AND a.attgenerated = ''
         ORDER BY a.attnum",
    )
    .bind(table_name)
    .fetch_all(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca metadata kolom PG '{}': {}", table_name, e))?;

    if cols.is_empty() {
        return Ok(0);
    }

    let has_identity_always = cols.iter().any(|(_, _, id)| id == "a");
    let q_tbl = SqlDialect::Postgres.quote_ident(table_name);
    let col_list = cols
        .iter()
        .map(|(n, _, _)| SqlDialect::Postgres.quote_ident(n))
        .collect::<Vec<_>>()
        .join(", ");
    let select_sql = format!("SELECT {} FROM {}", col_list, q_tbl);
    let overriding = if has_identity_always {
        " OVERRIDING SYSTEM VALUE"
    } else {
        ""
    };
    let on_conflict = if conflict_mode == "append_ignore" {
        " ON CONFLICT DO NOTHING"
    } else {
        ""
    };
    let insert_prefix = format!("INSERT INTO {} ({}){} VALUES ", q_tbl, col_list, overriding);
    let col_kinds: Vec<ColKind> = cols.iter().map(|(_, t, _)| classify_pg_col(t)).collect();

    let (tx, mut rx) = mpsc::channel::<MigrateBatch>(BATCH_CHANNEL_CAPACITY);
    let tgt_p = tgt_pool.clone();
    let stop_c = stop_signal.clone();
    let pctx_c = pctx.clone();
    let tbl_c = table_name.to_string();

    let mut consumer_guard = AbortOnDrop::new(tokio::spawn(async move {
        let mut applied_rows = 0u64;
        while let Some(batch) = rx.recv().await {
            if stop_c.load(Ordering::SeqCst) != STOP_NONE {
                return Err("STOPPED".to_string());
            }
            let b_rows = batch.rows;
            let b_bytes = batch.bytes;
            await_with_stop(&stop_c, DATA_EXEC_TIMEOUT, "menulis batch PostgreSQL", async {
                sqlx::query(batch.sql.as_str())
                    .execute(&tgt_p)
                    .await
                    .map_err(|e| format!("INSERT PG '{}' gagal: {}", tbl_c, e))
            })
            .await?;
            applied_rows += b_rows;
            pctx_c.migrated_rows.fetch_add(b_rows, Ordering::Relaxed);
            pctx_c.bytes_streamed.fetch_add(b_bytes, Ordering::Relaxed);
            pctx_c.emit_data_throttled(
                &tbl_c,
                format!("Streaming '{}': {} baris...", tbl_c, applied_rows),
            );
        }
        Ok(applied_rows)
    }));

    let mut stream = sqlx::query(select_sql.as_str()).fetch(src_pool);
    let mut last_batch_cap = 64 * 1024usize.min(max_stmt_bytes);
    let mut buf = String::with_capacity(last_batch_cap);
    buf.push_str(&insert_prefix);
    let mut rows_in_buf = 0usize;
    let mut producer_err: Option<String> = None;

    loop {
        if stop_signal.load(Ordering::SeqCst) != STOP_NONE {
            producer_err = Some("STOPPED".to_string());
            break;
        }
        match await_stream_next(
            stop_signal,
            STREAM_NEXT_TIMEOUT,
            "membaca baris PostgreSQL",
            stream.try_next(),
        )
        .await
        {
            Ok(Some(row)) => {
                if rows_in_buf > 0 {
                    buf.push(',');
                }
                buf.push('(');
                for (idx, kind) in col_kinds.iter().enumerate() {
                    if idx > 0 {
                        buf.push(',');
                    }
                    write_pg_cell(&row, idx, *kind, &mut buf);
                }
                buf.push(')');
                rows_in_buf += 1;

                if rows_in_buf >= batch_rows || buf.len() >= max_stmt_bytes {
                    buf.push_str(on_conflict);
                    buf.push(';');
                    let blen = buf.len();
                    last_batch_cap = blen.clamp(64 * 1024, max_stmt_bytes);
                    let batch = MigrateBatch {
                        bytes: blen as u64,
                        rows: rows_in_buf as u64,
                        sql: std::mem::take(&mut buf),
                    };
                    if tx.send(batch).await.is_err() {
                        break;
                    }
                    buf.reserve(last_batch_cap);
                    buf.push_str(&insert_prefix);
                    rows_in_buf = 0;
                }
            }
            Ok(None) => break,
            Err(e) if e == "STOPPED" => {
                producer_err = Some(e);
                break;
            }
            Err(e) => {
                producer_err = Some(format!("SELECT PG '{}' gagal: {}", table_name, e));
                break;
            }
        }
    }

    drop(stream);

    if let Some(pe) = producer_err {
        drop(tx);
        consumer_guard.abort_now();
        if let Some(h) = consumer_guard.take() {
            let _ = h.await;
        }
        return Err(pe);
    }

    if rows_in_buf > 0 {
        buf.push_str(on_conflict);
        buf.push(';');
        let _ = tx
            .send(MigrateBatch {
                bytes: buf.len() as u64,
                rows: rows_in_buf as u64,
                sql: buf,
            })
            .await;
    }
    drop(tx);

    let consumer = consumer_guard
        .take()
        .expect("consumer handle must still exist");
    consumer
        .await
        .map_err(|e| format!("Consumer PG panic: {}", e))?
}

async fn pg_reset_table_sequences(pool: &sqlx::PgPool, table_name: &str) -> Result<(), String> {
    let cols: Vec<(String,)> = sqlx::query_as(
        "SELECT a.attname
         FROM pg_catalog.pg_attribute a
         JOIN pg_catalog.pg_class c ON c.oid = a.attrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema()
           AND c.relname = $1
           AND a.attnum > 0
           AND NOT a.attisdropped
           AND pg_catalog.pg_get_serial_sequence(format('%I.%I', n.nspname, c.relname), a.attname) IS NOT NULL",
    )
    .bind(table_name)
    .fetch_all(pool)
    .await
    .map_err(|e| format!("Gagal membaca sequence '{}': {}", table_name, e))?;

    let q_tbl = SqlDialect::Postgres.quote_ident(table_name);
    for (col,) in cols {
        let q_col = SqlDialect::Postgres.quote_ident(&col);
        let sql = format!(
            "SELECT setval(pg_catalog.pg_get_serial_sequence(format('%I.%I', current_schema(), $1), $2), COALESCE(m, 1), m IS NOT NULL)
             FROM (SELECT MAX({qc}) AS m FROM {qt}) s",
            qc = q_col,
            qt = q_tbl,
        );
        sqlx::query(sql.as_str())
            .bind(table_name)
            .bind(&col)
            .execute(pool)
            .await
            .map_err(|e| format!("setval '{}.{}' gagal: {}", table_name, col, e))?;
    }
    Ok(())
}

async fn migrate_pg_routine(
    src_pool: &sqlx::PgPool,
    tgt_pool: &sqlx::PgPool,
    sig: &str,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT pg_catalog.pg_get_functiondef(p.oid),
                CASE p.prokind::text WHEN 'p' THEN 'PROCEDURE' ELSE 'FUNCTION' END,
                pg_catalog.quote_ident(p.proname) || '(' || pg_catalog.pg_get_function_identity_arguments(p.oid) || ')'
         FROM pg_catalog.pg_proc p
         JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
         WHERE n.nspname = current_schema()
           AND (p.proname || '(' || pg_catalog.pg_get_function_identity_arguments(p.oid) || ')') = $1
         LIMIT 1",
    )
    .bind(sig)
    .fetch_optional(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca routine PG '{}': {}", sig, e))?;

    let (def, kind, quoted_sig) =
        row.ok_or_else(|| format!("Routine PG '{}' tidak ditemukan.", sig))?;
    // Try direct CREATE OR REPLACE first; only DROP on signature/return-type change error
    let first = await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE ROUTINE PG", async {
        sqlx::query(def.as_str()).execute(tgt_pool).await.map_err(|e| e.to_string())
    })
    .await;
    match first {
        Ok(_) => Ok(()),
        Err(e) if e == "STOPPED" => Err(e),
        Err(e)
            if e.to_ascii_lowercase().contains("cannot change return type")
                || e.to_ascii_lowercase().contains("cannot change name of input parameter")
                || e.to_ascii_lowercase().contains("cannot remove parameter defaults") =>
        {
            let drop_sql = format!("DROP {} IF EXISTS {}", kind, quoted_sig);
            await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP ROUTINE PG", async {
                sqlx::query(drop_sql.as_str())
                    .execute(tgt_pool)
                    .await
                    .map_err(|de| format!("DROP {} '{}' gagal: {}", kind, sig, de))
            })
            .await?;
            await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE ROUTINE PG", async {
                sqlx::query(def.as_str())
                    .execute(tgt_pool)
                    .await
                    .map_err(|ce| format!("CREATE {} '{}' gagal: {}", kind, sig, ce))
            })
            .await?;
            Ok(())
        }
        Err(e) => Err(format!("CREATE {} '{}' gagal: {}", kind, sig, e)),
    }
}

async fn migrate_pg_view(
    src_pool: &sqlx::PgPool,
    tgt_pool: &sqlx::PgPool,
    name: &str,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT c.relkind::text, pg_catalog.pg_get_viewdef(c.oid, true)
         FROM pg_catalog.pg_class c
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1 AND c.relkind IN ('v', 'm')
         LIMIT 1",
    )
    .bind(name)
    .fetch_optional(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca view PG '{}': {}", name, e))?;

    let (relkind, def) = row.ok_or_else(|| format!("View PG '{}' tidak ditemukan.", name))?;
    let q_name = SqlDialect::Postgres.quote_ident(name);
    if relkind == "m" {
        let sql = format!(
            "CREATE MATERIALIZED VIEW {} AS\n{}",
            q_name,
            def.trim().trim_end_matches(';')
        );
        // Drop without CASCADE only if it already exists and we are replacing it
        let _ = await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP MATERIALIZED VIEW", async {
            sqlx::query(format!("DROP MATERIALIZED VIEW IF EXISTS {}", q_name).as_str())
                .execute(tgt_pool)
                .await
                .map_err(|e| e.to_string())
        })
        .await;
        await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE MATERIALIZED VIEW", async {
            sqlx::query(sql.as_str())
                .execute(tgt_pool)
                .await
                .map_err(|e| format!("CREATE MATERIALIZED VIEW '{}' gagal: {}", name, e))
        })
        .await?;
    } else {
        let sql = format!(
            "CREATE OR REPLACE VIEW {} AS\n{}",
            q_name,
            def.trim().trim_end_matches(';')
        );
        await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE VIEW PG", async {
            sqlx::query(sql.as_str())
                .execute(tgt_pool)
                .await
                .map_err(|e| format!("CREATE VIEW '{}' gagal: {}", name, e))
        })
        .await?;
    }
    Ok(())
}

async fn migrate_pg_trigger(
    src_pool: &sqlx::PgPool,
    tgt_pool: &sqlx::PgPool,
    trigger_key: &str,
    stop_signal: &Arc<AtomicU8>,
) -> Result<(), String> {
    let (tbl, tname) = trigger_key
        .split_once("::")
        .ok_or_else(|| format!("Format key trigger PG tidak valid: '{}'", trigger_key))?;
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT pg_catalog.pg_get_triggerdef(t.oid, true)
         FROM pg_catalog.pg_trigger t
         JOIN pg_catalog.pg_class c ON c.oid = t.tgrelid
         JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
         WHERE n.nspname = current_schema() AND c.relname = $1 AND t.tgname = $2 AND NOT t.tgisinternal
         LIMIT 1",
    )
    .bind(tbl)
    .bind(tname)
    .fetch_optional(src_pool)
    .await
    .map_err(|e| format!("Gagal membaca trigger PG '{}': {}", trigger_key, e))?;

    let (def,) = row.ok_or_else(|| format!("Trigger PG '{}' tidak ditemukan.", trigger_key))?;
    let drop_sql = format!(
        "DROP TRIGGER IF EXISTS {} ON {}",
        SqlDialect::Postgres.quote_ident(tname),
        SqlDialect::Postgres.quote_ident(tbl)
    );
    await_with_stop(stop_signal, QUERY_TIMEOUT, "DROP TRIGGER PG", async {
        sqlx::query(drop_sql.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("DROP TRIGGER '{}' gagal: {}", trigger_key, e))
    })
    .await?;
    await_with_stop(stop_signal, QUERY_TIMEOUT, "CREATE TRIGGER PG", async {
        sqlx::query(def.as_str())
            .execute(tgt_pool)
            .await
            .map_err(|e| format!("CREATE TRIGGER '{}' gagal: {}", trigger_key, e))
    })
    .await?;
    Ok(())
}

// --- SQLite Migration ---

#[allow(clippy::too_many_arguments)]
async fn run_sqlite_migration(
    stop_signal: &Arc<AtomicU8>,
    src_path: &str,
    tgt_path: &str,
    req: &DbMigrateRequest,
    batch_rows: usize,
    max_stmt_bytes: usize,
    pctx: &ProgressCtx,
    rstate: &mut MigrateResumeState,
    warnings: &mut Vec<String>,
    errors: &mut Vec<String>,
    tables_migrated: &mut usize,
    views_migrated: &mut usize,
    triggers_migrated: &mut usize,
) -> Result<(), String> {
    let src_pool = connect_sqlite_pool(src_path, false, false, false).await?;
    let tgt_pool = match connect_sqlite_pool(tgt_path, true, req.disable_fk_checks, true).await {
        Ok(p) => p,
        Err(e) => {
            src_pool.close().await;
            return Err(e);
        }
    };

    let want_structure = req.data_mode != "data_only";
    let want_data = req.data_mode != "structure_only";

    let res = (async {
        // Phase 1: Tables (indexes & triggers deferred until after data)
        for tbl in &req.tables {
            check_stop(stop_signal)?;
            if rstate.completed_ddl_tables.contains(tbl) || rstate.skipped_tables.contains(tbl) {
                continue;
            }
            let exists = sqlite_table_exists(&tgt_pool, tbl).await?;
            if req.conflict_mode == "skip_existing" && exists {
                rstate.skipped_tables.insert(tbl.clone());
                save_resume_state(&req.migrate_id, rstate);
                pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                pctx.emit(
                    "structure",
                    tbl,
                    "running",
                    0,
                    false,
                    format!("Lewati tabel '{}' (sudah ada di target).", tbl),
                    Some(DbMigrateObjectLog {
                        phase: "structure".into(),
                        object_type: "TABLE".into(),
                        name: tbl.clone(),
                        status: "skipped".into(),
                        rows: 0,
                        message: "Tabel sudah ada di target".into(),
                    }),
                );
                continue;
            }

            if want_structure {
                let rows: Vec<(String, Option<String>)> = sqlx::query_as(
                    "SELECT type, sql FROM sqlite_master WHERE tbl_name = ? COLLATE NOCASE AND sql IS NOT NULL AND type IN ('table', 'index')",
                )
                .bind(tbl)
                .fetch_all(&src_pool)
                .await
                .map_err(|e| format!("Gagal membaca DDL SQLite '{}': {}", tbl, e))?;

                let q_tbl = SqlDialect::Sqlite.quote_ident(tbl);
                if req.conflict_mode == "drop_recreate" {
                    sqlx::query(format!("DROP TABLE IF EXISTS {}", q_tbl).as_str())
                        .execute(&tgt_pool)
                        .await
                        .map_err(|e| format!("DROP TABLE SQLite '{}' gagal: {}", tbl, e))?;
                } else if req.conflict_mode == "truncate" && exists {
                    sqlx::query(format!("DELETE FROM {}", q_tbl).as_str())
                        .execute(&tgt_pool)
                        .await
                        .map_err(|e| format!("DELETE FROM '{}' gagal: {}", tbl, e))?;
                }

                let mut table_failed = false;
                let mut pending_indexes: Vec<(String, String)> = Vec::new();
                for (otype, sql_opt) in rows {
                    if let Some(sql_text) = sql_opt {
                        if otype == "table" {
                            if (req.conflict_mode == "append"
                                || req.conflict_mode == "append_ignore"
                                || req.conflict_mode == "truncate")
                                && exists
                            {
                                continue;
                            }
                            if let Err(e) = sqlx::query(sql_text.as_str()).execute(&tgt_pool).await {
                                handle_object_error(
                                    pctx,
                                    errors,
                                    req.continue_on_error,
                                    "structure",
                                    "TABLE",
                                    tbl,
                                    format!("CREATE TABLE SQLite '{}' gagal: {}", tbl, e),
                                )?;
                                rstate.skipped_tables.insert(tbl.clone());
                                save_resume_state(&req.migrate_id, rstate);
                                table_failed = true;
                                break;
                            }
                        } else if otype == "index" {
                            pending_indexes.push((tbl.clone(), sql_text));
                        }
                    }
                }
                if !table_failed {
                    rstate.deferred_indexes.extend(pending_indexes);
                }
            } else if req.conflict_mode == "truncate" && exists {
                let q_tbl = SqlDialect::Sqlite.quote_ident(tbl);
                if let Err(e) = sqlx::query(format!("DELETE FROM {}", q_tbl).as_str())
                    .execute(&tgt_pool)
                    .await
                {
                    handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "structure",
                        "TABLE",
                        tbl,
                        format!("DELETE FROM '{}' gagal: {}", tbl, e),
                    )?;
                    rstate.skipped_tables.insert(tbl.clone());
                    save_resume_state(&req.migrate_id, rstate);
                    continue;
                }
            }

            if rstate.skipped_tables.contains(tbl) {
                continue;
            }
            rstate.completed_ddl_tables.insert(tbl.clone());
            save_resume_state(&req.migrate_id, rstate);
            if !want_data {
                *tables_migrated += 1;
                pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                pctx.emit(
                    "structure",
                    tbl,
                    "running",
                    0,
                    false,
                    format!("Struktur tabel '{}' selesai.", tbl),
                    Some(DbMigrateObjectLog {
                        phase: "structure".into(),
                        object_type: "TABLE".into(),
                        name: tbl.clone(),
                        status: "ok".into(),
                        rows: 0,
                        message: "Struktur dibuat".into(),
                    }),
                );
            }
        }

        // Phase 2: Data streaming (single-threaded & atomic single-tx per table so Resume never duplicates)
        if want_data {
            let verb = if req.conflict_mode == "append_ignore" {
                "INSERT OR IGNORE"
            } else {
                "INSERT"
            };
            for tbl in &req.tables {
                check_stop(stop_signal)?;
                if rstate.skipped_tables.contains(tbl) || rstate.completed_data_tables.contains(tbl) {
                    continue;
                }
                match stream_sqlite_table_once(
                    &src_pool,
                    &tgt_pool,
                    tbl,
                    verb,
                    batch_rows,
                    max_stmt_bytes,
                    stop_signal,
                    pctx,
                )
                .await
                {
                    Ok(rows) => {
                        *tables_migrated += 1;
                        rstate.completed_data_tables.insert(tbl.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "data",
                            tbl,
                            "running",
                            0,
                            false,
                            format!("Tabel '{}' selesai ({} baris).", tbl, rows),
                            Some(DbMigrateObjectLog {
                                phase: "data".into(),
                                object_type: "TABLE".into(),
                                name: tbl.clone(),
                                status: "ok".into(),
                                rows,
                                message: format!("{} baris dimigrasikan", rows),
                            }),
                        );
                    }
                    Err(e) if e == "STOPPED" => return Err(e),
                    Err(e) => handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "data",
                        "TABLE",
                        tbl,
                        e,
                    )?,
                }
            }

            // Preserve AUTOINCREMENT high-water marks from sqlite_sequence
            if let Err(e) = sync_sqlite_sequences(&src_pool, &tgt_pool, &req.tables, &rstate.skipped_tables).await {
                push_bounded(warnings, format!("Gagal menyinkronkan sqlite_sequence: {}", e));
            }
        }

        // Deferred indexes after data load (persisted in rstate across pause/resume)
        if want_structure {
            let skip_existing = req.conflict_mode == "skip_existing";
            let indexes = std::mem::take(&mut rstate.deferred_indexes);
            for (i, (tbl, idx_sql)) in indexes.iter().enumerate() {
                if let Err(e) = check_stop(stop_signal) {
                    rstate.deferred_indexes = indexes[i..].to_vec();
                    save_resume_state(&req.migrate_id, rstate);
                    return Err(e);
                }
                let trimmed = idx_sql.trim_start();
                let upper = trimmed.to_ascii_uppercase();
                let safe_idx_sql = if upper.starts_with("CREATE INDEX ")
                    && !upper.starts_with("CREATE INDEX IF NOT EXISTS ")
                {
                    format!(
                        "CREATE INDEX IF NOT EXISTS {}",
                        &trimmed["CREATE INDEX ".len()..]
                    )
                } else if upper.starts_with("CREATE UNIQUE INDEX ")
                    && !upper.starts_with("CREATE UNIQUE INDEX IF NOT EXISTS ")
                {
                    format!(
                        "CREATE UNIQUE INDEX IF NOT EXISTS {}",
                        &trimmed["CREATE UNIQUE INDEX ".len()..]
                    )
                } else {
                    idx_sql.clone()
                };
                if let Err(e) = sqlx::query(safe_idx_sql.as_str()).execute(&tgt_pool).await {
                    let msg = format!("Index SQLite pada '{}' gagal: {}", tbl, e);
                    push_bounded(warnings, msg);
                }
            }
            save_resume_state(&req.migrate_id, rstate);

            // Phase 4: Views (with dependency retry pass)
            let mut pending_views: Vec<String> = req
                .views
                .iter()
                .filter(|v| !rstate.completed_views.contains(*v))
                .cloned()
                .collect();
            let mut last_view_errs: HashMap<String, String> = HashMap::new();
            while !pending_views.is_empty() {
                check_stop(stop_signal)?;
                let mut next_pending = Vec::new();
                let mut made_progress = false;
                for vname in pending_views {
                    check_stop(stop_signal)?;
                    if skip_existing && sqlite_object_exists(&tgt_pool, "view", &vname).await? {
                        made_progress = true;
                        rstate.completed_views.insert(vname.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "views",
                            &vname,
                            "running",
                            0,
                            false,
                            format!("Lewati view '{}' (sudah ada).", vname),
                            Some(DbMigrateObjectLog {
                                phase: "views".into(),
                                object_type: "VIEW".into(),
                                name: vname.clone(),
                                status: "skipped".into(),
                                rows: 0,
                                message: "Sudah ada di target".into(),
                            }),
                        );
                        continue;
                    }
                    let row: Option<(Option<String>,)> = sqlx::query_as(
                        "SELECT sql FROM sqlite_master WHERE type = 'view' AND name = ? COLLATE NOCASE",
                    )
                    .bind(&vname)
                    .fetch_optional(&src_pool)
                    .await
                    .map_err(|e| format!("Gagal membaca view SQLite '{}': {}", vname, e))?;
                    let Some((Some(sql_text),)) = row else {
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "views",
                            "VIEW",
                            &vname,
                            format!("View SQLite '{}' tidak ditemukan.", vname),
                        )?;
                        continue;
                    };
                    let q_v = SqlDialect::Sqlite.quote_ident(&vname);
                    let _ = sqlx::query(format!("DROP VIEW IF EXISTS {}", q_v).as_str())
                        .execute(&tgt_pool)
                        .await;
                    match sqlx::query(sql_text.as_str()).execute(&tgt_pool).await {
                        Ok(_) => {
                            made_progress = true;
                            *views_migrated += 1;
                            rstate.completed_views.insert(vname.clone());
                            pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                            save_resume_state(&req.migrate_id, rstate);
                            pctx.emit(
                                "views",
                                &vname,
                                "running",
                                0,
                                false,
                                format!("View '{}' selesai.", vname),
                                Some(DbMigrateObjectLog {
                                    phase: "views".into(),
                                    object_type: "VIEW".into(),
                                    name: vname.clone(),
                                    status: "ok".into(),
                                    rows: 0,
                                    message: "Berhasil dibuat".into(),
                                }),
                            );
                        }
                        Err(e) => {
                            last_view_errs
                                .insert(vname.clone(), format!("CREATE VIEW '{}' gagal: {}", vname, e));
                            next_pending.push(vname);
                        }
                    }
                }
                if !made_progress {
                    for vname in next_pending {
                        let e = last_view_errs
                            .remove(&vname)
                            .unwrap_or_else(|| "Gagal membuat view".to_string());
                        handle_object_error(
                            pctx,
                            errors,
                            req.continue_on_error,
                            "views",
                            "VIEW",
                            &vname,
                            e,
                        )?;
                    }
                    break;
                }
                pending_views = next_pending;
            }

            // Phase 5: Triggers (after data load)
            for tname in &req.triggers {
                check_stop(stop_signal)?;
                if rstate.completed_triggers.contains(tname) {
                    continue;
                }
                if skip_existing && sqlite_object_exists(&tgt_pool, "trigger", tname).await? {
                    rstate.completed_triggers.insert(tname.clone());
                    pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                    save_resume_state(&req.migrate_id, rstate);
                    pctx.emit(
                        "triggers",
                        tname,
                        "running",
                        0,
                        false,
                        format!("Lewati trigger '{}' (sudah ada).", tname),
                        Some(DbMigrateObjectLog {
                            phase: "triggers".into(),
                            object_type: "TRIGGER".into(),
                            name: tname.clone(),
                            status: "skipped".into(),
                            rows: 0,
                            message: "Sudah ada di target".into(),
                        }),
                    );
                    continue;
                }
                let row: Option<(Option<String>,)> = sqlx::query_as(
                    "SELECT sql FROM sqlite_master WHERE type = 'trigger' AND name = ? COLLATE NOCASE",
                )
                .bind(tname)
                .fetch_optional(&src_pool)
                .await
                .map_err(|e| format!("Gagal membaca trigger SQLite '{}': {}", tname, e))?;
                let Some((Some(sql_text),)) = row else {
                    handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "triggers",
                        "TRIGGER",
                        tname,
                        format!("Trigger SQLite '{}' tidak ditemukan.", tname),
                    )?;
                    continue;
                };
                let q_t = SqlDialect::Sqlite.quote_ident(tname);
                let _ = sqlx::query(format!("DROP TRIGGER IF EXISTS {}", q_t).as_str())
                    .execute(&tgt_pool)
                    .await;
                match sqlx::query(sql_text.as_str()).execute(&tgt_pool).await {
                    Ok(_) => {
                        *triggers_migrated += 1;
                        rstate.completed_triggers.insert(tname.clone());
                        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
                        save_resume_state(&req.migrate_id, rstate);
                        pctx.emit(
                            "triggers",
                            tname,
                            "running",
                            0,
                            false,
                            format!("Trigger '{}' selesai.", tname),
                            Some(DbMigrateObjectLog {
                                phase: "triggers".into(),
                                object_type: "TRIGGER".into(),
                                name: tname.clone(),
                                status: "ok".into(),
                                rows: 0,
                                message: "Berhasil dibuat".into(),
                            }),
                        );
                    }
                    Err(e) => handle_object_error(
                        pctx,
                        errors,
                        req.continue_on_error,
                        "triggers",
                        "TRIGGER",
                        tname,
                        format!("CREATE TRIGGER '{}' gagal: {}", tname, e),
                    )?,
                }
            }
        }

        // Verify foreign key integrity if FK checks were disabled during bulk load
        if req.disable_fk_checks && want_data {
            if let Ok(violations) = sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&tgt_pool)
                .await
            {
                if !violations.is_empty() {
                    push_bounded(
                        warnings,
                        format!(
                            "Ditemukan {} pelanggaran foreign key di SQLite target setelah migrasi (cek PRAGMA foreign_key_check).",
                            violations.len()
                        ),
                    );
                }
            }
        }
        Ok(())
    })
    .await;

    src_pool.close().await;
    tgt_pool.close().await;
    res
}

async fn sqlite_table_exists(pool: &sqlx::SqlitePool, table_name: &str) -> Result<bool, String> {
    sqlite_object_exists(pool, "table", table_name).await
}

async fn sqlite_object_exists(
    pool: &sqlx::SqlitePool,
    obj_type: &str,
    name: &str,
) -> Result<bool, String> {
    let row: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM sqlite_master WHERE type = ? AND name = ? COLLATE NOCASE LIMIT 1",
    )
    .bind(obj_type)
    .bind(name)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Gagal cek {} SQLite '{}': {}", obj_type, name, e))?;
    Ok(row.is_some())
}

async fn sync_sqlite_sequences(
    src_pool: &sqlx::SqlitePool,
    tgt_pool: &sqlx::SqlitePool,
    tables: &[String],
    skipped: &HashSet<String>,
) -> Result<(), String> {
    if !sqlite_table_exists(src_pool, "sqlite_sequence").await? {
        return Ok(());
    }
    if !sqlite_table_exists(tgt_pool, "sqlite_sequence").await? {
        return Ok(());
    }
    let allowed: HashSet<String> = tables
        .iter()
        .filter(|t| !skipped.contains(*t))
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let rows: Vec<(String, i64)> = sqlx::query_as("SELECT name, seq FROM sqlite_sequence")
        .fetch_all(src_pool)
        .await
        .map_err(|e| format!("SELECT sqlite_sequence gagal: {}", e))?;
    for (name, src_seq) in rows {
        if !allowed.contains(&name.to_ascii_lowercase()) {
            continue;
        }
        let existing: Option<(i64,)> =
            sqlx::query_as("SELECT seq FROM sqlite_sequence WHERE name = ? COLLATE NOCASE LIMIT 1")
                .bind(&name)
                .fetch_optional(tgt_pool)
                .await
                .map_err(|e| format!("Cek sqlite_sequence '{}' gagal: {}", name, e))?;
        match existing {
            Some((cur,)) if cur >= src_seq => {}
            Some(_) => {
                sqlx::query("UPDATE sqlite_sequence SET seq = ? WHERE name = ? COLLATE NOCASE")
                    .bind(src_seq)
                    .bind(&name)
                    .execute(tgt_pool)
                    .await
                    .map_err(|e| format!("UPDATE sqlite_sequence '{}' gagal: {}", name, e))?;
            }
            None => {
                sqlx::query("INSERT INTO sqlite_sequence (name, seq) VALUES (?, ?)")
                    .bind(&name)
                    .bind(src_seq)
                    .execute(tgt_pool)
                    .await
                    .map_err(|e| format!("INSERT sqlite_sequence '{}' gagal: {}", name, e))?;
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn stream_sqlite_table_once(
    src_pool: &sqlx::SqlitePool,
    tgt_pool: &sqlx::SqlitePool,
    table_name: &str,
    insert_verb: &str,
    batch_rows: usize,
    max_stmt_bytes: usize,
    stop_signal: &Arc<AtomicU8>,
    pctx: &ProgressCtx,
) -> Result<u64, String> {
    let q_tbl = SqlDialect::Sqlite.quote_ident(table_name);
    let pragma_sql = format!("PRAGMA table_xinfo({})", q_tbl);
    let info_rows = sqlx::query(pragma_sql.as_str())
        .fetch_all(src_pool)
        .await
        .map_err(|e| format!("PRAGMA table_xinfo '{}' gagal: {}", table_name, e))?;

    let mut cols: Vec<(String, ColKind)> = Vec::new();
    for r in info_rows {
        let hidden: i64 = r.try_get("hidden").unwrap_or(0);
        // 0 = normal column, 2 = virtual generated, 3 = stored generated
        if hidden != 0 {
            continue;
        }
        let name: String = r.try_get("name").unwrap_or_default();
        let dtype: String = r.try_get("type").unwrap_or_default();
        cols.push((name, classify_sqlite_col(&dtype)));
    }
    if cols.is_empty() {
        return Ok(0);
    }

    let col_list = cols
        .iter()
        .map(|(n, _)| SqlDialect::Sqlite.quote_ident(n))
        .collect::<Vec<_>>()
        .join(", ");
    let select_sql = format!("SELECT {} FROM {}", col_list, q_tbl);
    let insert_prefix = format!("{} INTO {} ({}) VALUES ", insert_verb, q_tbl, col_list);
    let col_kinds: Vec<ColKind> = cols.iter().map(|(_, k)| *k).collect();

    let mut stream = sqlx::query(select_sql.as_str()).fetch(src_pool);
    // Keep the entire table inside one transaction so a pause/error rolls back cleanly
    // and Resume never duplicates rows or hits UNIQUE constraint failures.
    let mut tx = tgt_pool
        .begin()
        .await
        .map_err(|e| format!("Gagal memulai transaksi SQLite: {}", e))?;
    let mut buf = String::with_capacity(max_stmt_bytes.min(256 * 1024));
    buf.push_str(&insert_prefix);
    let mut rows_in_buf = 0usize;
    let mut applied_rows = 0u64;
    let mut applied_bytes = 0u64;

    loop {
        if stop_signal.load(Ordering::SeqCst) != STOP_NONE {
            let _ = tx.rollback().await;
            return Err("STOPPED".to_string());
        }
        match await_stream_next(
            stop_signal,
            STREAM_NEXT_TIMEOUT,
            "membaca baris SQLite",
            stream.try_next(),
        )
        .await
        {
            Ok(Some(row)) => {
                if rows_in_buf > 0 {
                    buf.push(',');
                }
                buf.push('(');
                for (idx, kind) in col_kinds.iter().enumerate() {
                    if idx > 0 {
                        buf.push(',');
                    }
                    write_sqlite_cell(&row, idx, *kind, &mut buf);
                }
                buf.push(')');
                rows_in_buf += 1;

                if rows_in_buf >= batch_rows || buf.len() >= max_stmt_bytes {
                    buf.push(';');
                    let b_bytes = buf.len() as u64;
                    if let Err(e) = sqlx::query(buf.as_str()).execute(&mut *tx).await {
                        let _ = tx.rollback().await;
                        return Err(format!("INSERT SQLite '{}' gagal: {}", table_name, e));
                    }
                    applied_rows += rows_in_buf as u64;
                    applied_bytes += b_bytes;
                    pctx.emit_data_throttled(
                        table_name,
                        format!("Streaming '{}': {} baris...", table_name, applied_rows),
                    );
                    buf.clear();
                    buf.push_str(&insert_prefix);
                    rows_in_buf = 0;
                }
            }
            Ok(None) => break,
            Err(e) if e == "STOPPED" => {
                let _ = tx.rollback().await;
                return Err(e);
            }
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(format!("SELECT SQLite '{}' gagal: {}", table_name, e));
            }
        }
    }

    if rows_in_buf > 0 {
        buf.push(';');
        let b_bytes = buf.len() as u64;
        if let Err(e) = sqlx::query(buf.as_str()).execute(&mut *tx).await {
            let _ = tx.rollback().await;
            return Err(format!("INSERT SQLite '{}' gagal: {}", table_name, e));
        }
        applied_rows += rows_in_buf as u64;
        applied_bytes += b_bytes;
    }
    tx.commit()
        .await
        .map_err(|e| format!("COMMIT akhir SQLite gagal: {}", e))?;
    // Commit progress counters ONLY after transaction succeeds
    pctx.migrated_rows.fetch_add(applied_rows, Ordering::Relaxed);
    pctx.bytes_streamed.fetch_add(applied_bytes, Ordering::Relaxed);
    Ok(applied_rows)
}

fn handle_object_error(
    pctx: &ProgressCtx,
    errors: &mut Vec<String>,
    continue_on_error: bool,
    phase: &str,
    object_type: &str,
    name: &str,
    err: String,
) -> Result<(), String> {
    push_bounded(errors, format!("[{}:{}] {}", object_type, name, err));
    pctx.emit(
        phase,
        name,
        "running",
        0,
        false,
        err.clone(),
        Some(DbMigrateObjectLog {
            phase: phase.to_string(),
            object_type: object_type.to_string(),
            name: name.to_string(),
            status: "error".to_string(),
            rows: 0,
            message: err.clone(),
        }),
    );
    if continue_on_error {
        pctx.completed_objects.fetch_add(1, Ordering::Relaxed);
        Ok(())
    } else {
        Err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sqlite_cfg(id: &str, path: &str) -> DbConnectionConfig {
        DbConnectionConfig {
            id: id.to_string(),
            name: format!("SQLite {}", id),
            engine: "sqlite".to_string(),
            host: None,
            port: None,
            username: None,
            password: None,
            database: None,
            ssl: None,
            sqlite_path: Some(path.to_string()),
            is_remote_sqlite: Some(false),
            ssh_tunnel_enabled: None,
            ssh_session_id: None,
            folder_id: None,
            color: None,
        }
    }

    fn mysql_cfg(id: &str, host: &str, db: &str) -> DbConnectionConfig {
        DbConnectionConfig {
            id: id.to_string(),
            name: id.to_string(),
            engine: "mysql".to_string(),
            host: Some(host.to_string()),
            port: Some(3306),
            username: Some("root".to_string()),
            password: None,
            database: Some(db.to_string()),
            ssl: None,
            sqlite_path: None,
            is_remote_sqlite: None,
            ssh_tunnel_enabled: None,
            ssh_session_id: None,
            folder_id: None,
            color: None,
        }
    }

    #[test]
    fn strip_mysql_definer_handles_common_formats() {
        let v = "CREATE ALGORITHM=UNDEFINED DEFINER=`old_user`@`%` SQL SECURITY DEFINER VIEW `v_users` AS select 1";
        let sv = strip_mysql_definer(v);
        assert!(!sv.contains("old_user"));
        assert!(sv.contains("SQL SECURITY DEFINER VIEW `v_users`"));

        let t = "CREATE DEFINER='admin'@'localhost' TRIGGER `trg_bi` BEFORE INSERT ON `t` FOR EACH ROW SET NEW.x = 1";
        let st = strip_mysql_definer(t);
        assert!(!st.contains("admin"));
        assert!(st.starts_with("CREATE TRIGGER `trg_bi`"));

        let p = "CREATE DEFINER=root@`127.0.0.1` PROCEDURE `p_test`() BEGIN SELECT 'DEFINER=`keep`@`me`'; END";
        let sp = strip_mysql_definer(p);
        assert!(!sp.contains("root@"));
        assert!(sp.contains("DEFINER=`keep`@`me`"));

        let cu = "CREATE DEFINER=CURRENT_USER() FUNCTION `f_one`() RETURNS INT BEGIN RETURN 1; END";
        let scu = strip_mysql_definer(cu);
        assert!(!scu.contains("CURRENT_USER()"));
        assert!(scu.starts_with("CREATE FUNCTION `f_one`()"));

        let cu_sp = "CREATE DEFINER = CURRENT_USER () VIEW `v_cu` AS SELECT 1";
        let scu_sp = strip_mysql_definer(cu_sp);
        assert!(!scu_sp.contains("CURRENT_USER"));
        assert!(!scu_sp.contains("()"));
        assert!(scu_sp.starts_with("CREATE VIEW `v_cu`"));

        // Versioned comment must keep closing */ intact
        let vc = "CREATE /*!50017 DEFINER=`root`@`localhost`*/ /*!50003 TRIGGER `t_bi` BEFORE INSERT ON `x` FOR EACH ROW SET NEW.a=1 */";
        let svc = strip_mysql_definer(vc);
        assert!(!svc.contains("root"));
        assert!(svc.contains("*/ /*!50003 TRIGGER `t_bi`"), "got: {}", svc);

        let vc2 = "CREATE /*!50017 DEFINER=CURRENT_USER*/ TRIGGER `t2` BEFORE INSERT ON `x` FOR EACH ROW SET NEW.a=1";
        let svc2 = strip_mysql_definer(vc2);
        assert!(!svc2.contains("CURRENT_USER"));
        assert!(svc2.contains("*/ TRIGGER `t2`"), "got: {}", svc2);

        // Comments containing keywords or apostrophes must not confuse header lexer
        let c1 = "CREATE /* event hook */ DEFINER=`u`@`%` PROCEDURE `p`() BEGIN SELECT 1; END";
        let sc1 = strip_mysql_definer(c1);
        assert!(!sc1.contains("`u`@`%`"), "got: {}", sc1);

        let c2 = "CREATE /* DEFINER=`fake`@`%` */ DEFINER=`real`@`localhost` VIEW `v` AS SELECT 1";
        let sc2 = strip_mysql_definer(c2);
        assert!(sc2.contains("/* DEFINER=`fake`@`%` */"), "got: {}", sc2);
        assert!(!sc2.contains("`real`@`localhost`"), "got: {}", sc2);

        let c3 = "CREATE -- don't break\nDEFINER=`admin`@`%` VIEW `v` AS SELECT 1";
        let sc3 = strip_mysql_definer(c3);
        assert!(!sc3.contains("`admin`@`%`"), "got: {}", sc3);
    }

    #[test]
    fn rewrite_mysql_view_schema_rewrites_only_identifiers() {
        let sql = "CREATE ALGORITHM=UNDEFINED SQL SECURITY INVOKER VIEW `v1` AS select `src_db`.`users`.`id` AS `id`, '`src_db`.`keep`' AS `lit` from `src_db`.`users` /* `src_db`.comment */ join `other_db`.`orders` on 1=1";
        let out = rewrite_mysql_view_schema(sql, "src_db", "tgt_db");
        assert!(out.contains("`tgt_db`.`users`.`id`"), "got: {}", out);
        assert!(out.contains("from `tgt_db`.`users`"), "got: {}", out);
        assert!(out.contains("'`src_db`.`keep`'"), "got: {}", out);
        assert!(out.contains("/* `src_db`.comment */"), "got: {}", out);
        assert!(out.contains("`other_db`.`orders`"), "got: {}", out);
    }

    #[test]
    fn mysql_ident_validation_and_type_classification() {
        assert!(is_valid_mysql_ident_token("utf8mb4"));
        assert!(is_valid_mysql_ident_token("utf8mb4_unicode_ci"));
        assert!(!is_valid_mysql_ident_token("utf8mb4; DROP TABLE x; --"));
        assert!(!is_valid_mysql_ident_token(""));

        assert_eq!(classify_mysql_data_type("enum", "enum('blob','ok')"), ColKind::Str);
        assert_eq!(classify_mysql_data_type("set", "set('a','binary')"), ColKind::Str);
        assert_eq!(classify_mysql_data_type("decimal", "decimal(10,2) unsigned"), ColKind::Decimal);
        assert_eq!(classify_mysql_data_type("int", "int(10) unsigned"), ColKind::Uint32);
        assert_eq!(classify_mysql_data_type("bigint", "bigint unsigned"), ColKind::Uint64);
        assert_eq!(classify_mysql_data_type("tinyint", "tinyint(1)"), ColKind::Int8);
        assert!(!is_transient_err("Timeout database (120 dtk) saat menulis batch MySQL"));
        assert!(is_transient_err("error communicating with database: broken pipe"));
    }

    #[test]
    fn stop_migration_never_downgrades_cancel_to_pause() {
        let id = "mig-stop-monotonic-test";
        let (epoch, sig) = register_migration(id).unwrap();
        assert!(stop_migration(id, true));
        assert_eq!(sig.load(Ordering::SeqCst), STOP_CANCEL);
        assert!(stop_migration(id, false));
        assert_eq!(sig.load(Ordering::SeqCst), STOP_CANCEL);
        unregister_migration_if_matches(id, epoch);
    }

    #[test]
    fn validate_blocks_mismatch_and_self_migration() {
        let m = mysql_cfg("1", "db.local", "app");
        let mut pg = mysql_cfg("2", "db2.local", "app");
        pg.engine = "postgres".to_string();
        assert!(validate_same_engine_and_target(&m, None, &pg, None).is_err());

        // Same conn & same DB
        assert!(validate_same_engine_and_target(&m, Some("app"), &m, Some("app")).is_err());
        // Same conn & different DB is allowed
        assert!(validate_same_engine_and_target(&m, Some("app"), &m, Some("app_copy")).is_ok());

        // Different conn ID pointing to same host/port/db (trailing dot normalized)
        let m_dup = mysql_cfg("99", "DB.LOCAL.", "app");
        assert!(validate_same_engine_and_target(&m, Some("app"), &m_dup, Some("app")).is_err());

        // Case-distinct DB name allowed statically (MySQL runtime checks @@lower_case_table_names)
        let m_case = mysql_cfg("98", "db.local", "APP");
        assert!(validate_same_engine_and_target(&m, Some("app"), &m_case, Some("APP")).is_ok());

        // Loopback equivalence: localhost vs 127.0.0.1 vs [::1] vs empty host
        let l1 = mysql_cfg("a", "localhost", "db1");
        let l2 = mysql_cfg("b", "127.0.0.1", "db1");
        let l3 = mysql_cfg("c", "[::1]", "db1");
        let mut l4 = mysql_cfg("d", "", "db1");
        l4.host = None;
        l4.port = None;
        assert!(validate_same_engine_and_target(&l1, None, &l2, None).is_err());
        assert!(validate_same_engine_and_target(&l1, None, &l3, None).is_err());
        assert!(validate_same_engine_and_target(&l1, None, &l4, None).is_err());

        // Stale ssh_session_id when ssh_tunnel_enabled is false must still match direct endpoint
        let mut s_stale = mysql_cfg("s1", "10.0.0.1", "prod");
        s_stale.ssh_tunnel_enabled = Some(false);
        s_stale.ssh_session_id = Some("old-ssh".to_string());
        let s_direct = mysql_cfg("s2", "10.0.0.1", "prod");
        assert!(validate_same_engine_and_target(&s_stale, None, &s_direct, None).is_err());

        // SQLite source_db override must be honored
        let sq1 = sqlite_cfg("sq1", "/tmp/a.db");
        let sq2 = sqlite_cfg("sq2", "/tmp/b.db");
        assert!(validate_same_engine_and_target(&sq1, Some("/tmp/b.db"), &sq2, None).is_err());
    }

    #[tokio::test]
    async fn sqlite_end_to_end_migration_with_views_triggers_and_conflict_modes() {
        let dir = std::env::temp_dir().join(format!("boba_mig_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src_path = dir.join("src.db");
        let tgt_path = dir.join("tgt.db");

        // Seed source SQLite
        let src_pool = connect_sqlite_pool(src_path.to_str().unwrap(), true, false, true)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, note TEXT, raw BLOB)")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE audit_log (id INTEGER PRIMARY KEY AUTOINCREMENT, msg TEXT NOT NULL)")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("CREATE INDEX idx_users_name ON users(name)")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("CREATE VIEW v_active AS SELECT id, name FROM v_base")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("CREATE VIEW v_base AS SELECT id, name FROM users")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("CREATE TRIGGER trg_user_ins AFTER INSERT ON users BEGIN INSERT INTO audit_log(msg) VALUES ('added:' || NEW.name); END")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO users (id, name, note, raw) VALUES (1, 'Budi ''Santoso''', NULL, X'DEADBEEF'), (2, 'Siti', 'halo', X'00FF')")
            .execute(&src_pool)
            .await
            .unwrap();
        src_pool.close().await;

        let src_cfg = sqlite_cfg("src", src_path.to_str().unwrap());
        let tgt_cfg = sqlite_cfg("tgt", tgt_path.to_str().unwrap());

        let objs = inspect_migrate_objects(&src_cfg, None).await.unwrap();
        assert_eq!(objs.tables.len(), 2);
        assert_eq!(objs.views.len(), 2);
        assert_eq!(objs.triggers.len(), 1);
        assert!(!objs.supports_routines);
        assert!(!objs.supports_events);

        let src_res: ConfigResolver = Arc::new(move |_| {
            let c = src_cfg.clone();
            Box::pin(async move { Ok(c) })
        });
        let tgt_res: ConfigResolver = Arc::new(move |_| {
            let c = tgt_cfg.clone();
            Box::pin(async move { Ok(c) })
        });

        let req = DbMigrateRequest {
            migrate_id: "mig-test-1".to_string(),
            window_key: "wk".to_string(),
            source_db: None,
            target_db: None,
            tables: vec!["users".to_string(), "audit_log".to_string()],
            table_row_hints: HashMap::new(),
            views: vec!["v_active".to_string(), "v_base".to_string()],
            triggers: vec!["trg_user_ins".to_string()],
            routines: vec![],
            events: vec![],
            data_mode: "structure_and_data".to_string(),
            conflict_mode: "drop_recreate".to_string(),
            disable_fk_checks: true,
            strip_definer: true,
            reset_pg_sequences: false,
            create_target_db: true,
            continue_on_error: false,
            concurrency: Some(4),
            batch_rows: Some(100),
            max_statement_bytes: None,
            resume: Some(false),
        };

        let (epoch, sig) = register_migration(&req.migrate_id).unwrap();
        let summary = run_migration_registered(epoch, sig, src_res.clone(), tgt_res.clone(), req.clone(), None)
            .await
            .unwrap();
        assert_eq!(summary.tables_migrated, 2);
        assert_eq!(summary.views_migrated, 2);
        assert_eq!(summary.triggers_migrated, 1);
        // 2 rows in users + 2 audit rows created when seeding source users
        assert_eq!(summary.total_rows, 4);
        assert!(summary.errors.is_empty());

        // Verify trigger did NOT double-fire during migration & data is lossless
        let tgt_pool = connect_sqlite_pool(tgt_path.to_str().unwrap(), false, false, true)
            .await
            .unwrap();
        let (user_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(&tgt_pool)
            .await
            .unwrap();
        assert_eq!(user_count, 2);
        let (audit_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_log")
            .fetch_one(&tgt_pool)
            .await
            .unwrap();
        assert_eq!(audit_count, 2);
        let (v_count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM v_active")
            .fetch_one(&tgt_pool)
            .await
            .unwrap();
        assert_eq!(v_count, 2);
        let (name1, raw1): (String, Vec<u8>) =
            sqlx::query_as("SELECT name, raw FROM users WHERE id = 1")
                .fetch_one(&tgt_pool)
                .await
                .unwrap();
        assert_eq!(name1, "Budi 'Santoso'");
        assert_eq!(raw1, vec![0xDE, 0xAD, 0xBE, 0xEF]);

        // Verify trigger fires on subsequent live insert
        sqlx::query("INSERT INTO users (id, name, note, raw) VALUES (3, 'Andi', NULL, NULL)")
            .execute(&tgt_pool)
            .await
            .unwrap();
        let (audit_after,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM audit_log")
            .fetch_one(&tgt_pool)
            .await
            .unwrap();
        assert_eq!(audit_after, 3);
        tgt_pool.close().await;

        // Re-run with append_ignore -> should succeed with zero dup errors
        let mut req_ign = req.clone();
        req_ign.migrate_id = "mig-test-2".to_string();
        req_ign.conflict_mode = "append_ignore".to_string();
        req_ign.data_mode = "data_only".to_string();
        let (e2, s2) = register_migration(&req_ign.migrate_id).unwrap();
        let sum2 = run_migration_registered(e2, s2, src_res, tgt_res, req_ign, None)
            .await
            .unwrap();
        assert_eq!(sum2.tables_migrated, 2);
        assert!(sum2.errors.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn sqlite_edge_cases_nul_sequence_nocase_and_virtual_tables() {
        let dir = std::env::temp_dir().join(format!("boba_mig_edge_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src_path = dir.join("src.db");
        let tgt_path = dir.join("tgt.db");

        let src_pool = connect_sqlite_pool(src_path.to_str().unwrap(), true, false, true)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE Items (id INTEGER PRIMARY KEY AUTOINCREMENT, payload TEXT NOT NULL)")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("CREATE UNIQUE INDEX idx_items_payload ON Items(payload)")
            .execute(&src_pool)
            .await
            .unwrap();
        // Insert 3 rows, delete the last 2 so MAX(id)=1 while sqlite_sequence seq=3
        sqlx::query("INSERT INTO Items (payload) VALUES (?1), ('two'), ('three')")
            .bind("ab\0cd")
            .execute(&src_pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM Items WHERE id > 1")
            .execute(&src_pool)
            .await
            .unwrap();
        // Optional FTS5 virtual table + shadow tables (skip gracefully if build lacks fts5)
        let has_fts5 = sqlx::query("CREATE VIRTUAL TABLE docs USING fts5(title, body)")
            .execute(&src_pool)
            .await
            .is_ok();
        if has_fts5 {
            sqlx::query("INSERT INTO docs(title, body) VALUES ('hello', 'world')")
                .execute(&src_pool)
                .await
                .unwrap();
        }
        src_pool.close().await;

        let src_cfg = sqlite_cfg("src", src_path.to_str().unwrap());
        let tgt_cfg = sqlite_cfg("tgt", tgt_path.to_str().unwrap());

        let objs = inspect_migrate_objects(&src_cfg, None).await.unwrap();
        assert_eq!(objs.tables.len(), 1);
        assert_eq!(objs.tables[0].name, "Items");
        if has_fts5 {
            assert!(!objs.warnings.is_empty(), "expected warning for excluded FTS5 tables");
        }

        let src_res: ConfigResolver = Arc::new(move |_| {
            let c = src_cfg.clone();
            Box::pin(async move { Ok(c) })
        });
        let tgt_res: ConfigResolver = Arc::new(move |_| {
            let c = tgt_cfg.clone();
            Box::pin(async move { Ok(c) })
        });

        let req = DbMigrateRequest {
            migrate_id: "mig-edge-1".to_string(),
            window_key: "wk".to_string(),
            source_db: None,
            target_db: None,
            tables: vec!["Items".to_string(), "Items".to_string()], // duplicate should be deduped
            table_row_hints: HashMap::new(),
            views: vec![],
            triggers: vec![],
            routines: vec![],
            events: vec![],
            data_mode: "structure_and_data".to_string(),
            conflict_mode: "drop_recreate".to_string(),
            disable_fk_checks: true,
            strip_definer: true,
            reset_pg_sequences: false,
            create_target_db: true,
            continue_on_error: false,
            concurrency: Some(2),
            batch_rows: Some(100),
            max_statement_bytes: None,
            resume: Some(false),
        };
        let (e1, s1) = register_migration(&req.migrate_id).unwrap();
        let sum1 = run_migration_registered(e1, s1, src_res.clone(), tgt_res.clone(), req.clone(), None)
            .await
            .unwrap();
        assert_eq!(sum1.tables_migrated, 1);
        assert_eq!(sum1.total_rows, 1);
        assert!(sum1.errors.is_empty());

        // Verify NUL byte round-trip, sqlite_sequence high-water mark, and unique index intact
        let tgt_pool = connect_sqlite_pool(tgt_path.to_str().unwrap(), false, false, true)
            .await
            .unwrap();
        let (payload,): (String,) = sqlx::query_as("SELECT payload FROM Items WHERE id = 1")
            .fetch_one(&tgt_pool)
            .await
            .unwrap();
        assert_eq!(payload, "ab\0cd");
        let (seq,): (i64,) = sqlx::query_as("SELECT seq FROM sqlite_sequence WHERE name = 'Items'")
            .fetch_one(&tgt_pool)
            .await
            .unwrap();
        assert_eq!(seq, 3);
        let (idx_cnt,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'idx_items_payload'")
            .fetch_one(&tgt_pool)
            .await
            .unwrap();
        assert_eq!(idx_cnt, 1);
        assert!(sqlite_table_exists(&tgt_pool, "items").await.unwrap());
        tgt_pool.close().await;

        // data_only + drop_recreate must normalize to truncate (NOT silent append / dup error)
        let mut req_norm = req.clone();
        req_norm.migrate_id = "mig-edge-2".to_string();
        req_norm.data_mode = "data_only".to_string();
        req_norm.conflict_mode = "drop_recreate".to_string();
        let (e2, s2) = register_migration(&req_norm.migrate_id).unwrap();
        let sum2 = run_migration_registered(e2, s2, src_res.clone(), tgt_res.clone(), req_norm, None)
            .await
            .unwrap();
        assert_eq!(sum2.tables_migrated, 1);
        assert_eq!(sum2.total_rows, 1);

        // Case-insensitive skip_existing ("items" matches existing "Items")
        let mut req_skip = req.clone();
        req_skip.migrate_id = "mig-edge-3".to_string();
        req_skip.tables = vec!["items".to_string()];
        req_skip.conflict_mode = "skip_existing".to_string();
        let (e3, s3) = register_migration(&req_skip.migrate_id).unwrap();
        let sum3 = run_migration_registered(e3, s3, src_res, tgt_res, req_skip, None)
            .await
            .unwrap();
        assert_eq!(sum3.tables_migrated, 0);
        assert_eq!(sum3.total_rows, 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_mysql_select_expr_and_kind() {
        let (expr_set, kind_set) = mysql_select_expr_and_kind("`tags`", "set", "set('a','b')");
        assert_eq!(expr_set, "CAST(`tags` AS CHAR) AS `tags`");
        assert!(matches!(kind_set, ColKind::Str));

        let (expr_enum, kind_enum) = mysql_select_expr_and_kind("`month`", "enum", "enum('Jan','Feb')");
        assert_eq!(expr_enum, "CAST(`month` AS CHAR) AS `month`");
        assert!(matches!(kind_enum, ColKind::Str));

        let (expr_date, kind_date) = mysql_select_expr_and_kind("`d`", "date", "date");
        assert_eq!(expr_date, "CAST(`d` AS CHAR) AS `d`");
        assert!(matches!(kind_date, ColKind::Str));

        let (expr_dt, kind_dt) = mysql_select_expr_and_kind("`dt`", "datetime", "datetime(6)");
        assert_eq!(expr_dt, "CAST(`dt` AS CHAR) AS `dt`");
        assert!(matches!(kind_dt, ColKind::Str));

        let (expr_ts, kind_ts) = mysql_select_expr_and_kind("`ts`", "timestamp", "timestamp");
        assert_eq!(expr_ts, "CAST(`ts` AS CHAR) AS `ts`");
        assert!(matches!(kind_ts, ColKind::Str));

        let (expr_time, kind_time) = mysql_select_expr_and_kind("`t`", "time", "time");
        assert_eq!(expr_time, "CAST(`t` AS CHAR) AS `t`");
        assert!(matches!(kind_time, ColKind::Str));

        let (expr_year, kind_year) = mysql_select_expr_and_kind("`y`", "year", "year");
        assert_eq!(expr_year, "CAST(`y` AS CHAR) AS `y`");
        assert!(matches!(kind_year, ColKind::Str));

        let (expr_bit, kind_bit) = mysql_select_expr_and_kind("`b`", "bit", "bit(1)");
        assert_eq!(expr_bit, "CAST(`b` AS UNSIGNED) AS `b`");
        assert!(matches!(kind_bit, ColKind::Uint64));

        let (expr_int, kind_int) = mysql_select_expr_and_kind("`id`", "bigint", "bigint unsigned");
        assert_eq!(expr_int, "`id`");
        assert!(matches!(kind_int, ColKind::Uint64));
    }
}
