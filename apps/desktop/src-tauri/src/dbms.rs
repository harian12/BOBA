use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbConnectionConfig {
    pub id: String,
    pub name: String,
    pub engine: String, // "mysql", "postgres", "sqlite", "redis", "mongodb"
    pub host: Option<String>,
    pub port: Option<u16>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub database: Option<String>,
    pub ssl: Option<bool>,
    pub sqlite_path: Option<String>,
    pub is_remote_sqlite: Option<bool>,
    pub ssh_tunnel_enabled: Option<bool>,
    pub ssh_session_id: Option<String>,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbColumnMeta {
    pub name: String,
    pub data_type: String,
    pub is_nullable: bool,
    pub is_primary_key: bool,
    pub default_value: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbTableMeta {
    pub name: String,
    pub schema: Option<String>,
    pub table_type: String, // "TABLE", "VIEW", "COLLECTION", "KEY_PREFIX"
    pub row_count: Option<i64>,
    pub columns: Vec<DbColumnMeta>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbSchemaOverview {
    pub databases: Vec<String>,
    pub current_database: Option<String>,
    pub tables: Vec<DbTableMeta>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbQueryResult {
    pub statement: Option<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub affected_rows: u64,
    pub execution_time_ms: u64,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbServerMetrics {
    pub engine: String,
    pub uptime_seconds: u64,
    pub version: String,
    pub active_connections: i64,
    pub max_connections: i64,
    pub queries_count: i64,
    pub memory_used_bytes: Option<u64>,
    pub memory_peak_bytes: Option<u64>,
    pub cache_hit_rate_pct: Option<f64>,
    pub extra_info: HashMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbExplainResult {
    pub format: String, // "json" | "table" | "text"
    pub raw_output: String,
    pub warnings: Vec<String>,
    pub suggestions: Vec<String>,
    pub has_full_table_scan: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbProcessItem {
    pub id: i64,
    pub user: String,
    pub host: String,
    pub db: Option<String>,
    pub command: String,
    pub time_seconds: i64,
    pub state: Option<String>,
    pub info: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbForeignKeyRelation {
    pub from_table: String,
    pub from_column: String,
    pub to_table: String,
    pub to_column: String,
    pub constraint_name: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DbUserItem {
    pub username: String,
    pub host: String,
    pub privileges: Vec<String>,
    pub is_superuser: bool,
}

pub const MONGO_UNSUPPORTED_EXEC: &str =
    "MongoDB belum didukung untuk eksekusi query. Koneksi TCP diuji, tetapi tidak ada driver MongoDB yang aktif.";
pub const MONGO_UNSUPPORTED_SCHEMA: &str =
    "MongoDB belum didukung untuk pembacaan skema. Koneksi TCP diuji, tetapi tidak ada driver MongoDB yang aktif.";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbDumpWindowContext {
    pub window_key: String,
    pub config: DbConnectionConfig,
    pub active_db: Option<String>,
    pub tables: Vec<DbTableMeta>,
    pub initial_selected_table: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbDumpJobInfo {
    pub id: String,
    pub connection_name: String,
    pub engine: String,
    pub database_name: String,
    pub split_mode: String,
    pub compress_gzip: bool,
    pub current_table: String,
    pub completed_tables: usize,
    pub total_tables: usize,
    pub dumped_rows: u64,
    pub estimated_total_rows: u64,
    pub bytes_written: u64,
    pub elapsed_ms: u64,
    pub rows_per_sec: u64,
    pub percent: u8,
    pub status: String,
    pub retry_attempt: u32,
    pub max_retries: u32,
    pub can_resume: bool,
    pub output_path: String,
    pub message: String,
    pub reveal_when_done: bool,
    pub started_at_ms: u64,
}

#[derive(Clone)]
struct StoredDumpJob {
    pub info: DbDumpJobInfo,
    pub config: DbConnectionConfig,
    pub request: crate::dbms_dump::DbDumpRequest,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbImportWindowContext {
    pub window_key: String,
    pub config: DbConnectionConfig,
    pub active_db: Option<String>,
    pub tables: Vec<DbTableMeta>,
    pub max_concurrent_files: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateWindowContext {
    pub window_key: String,
    pub source_config: DbConnectionConfig,
    pub source_active_db: Option<String>,
    pub source_tables: Vec<DbTableMeta>,
    pub available_connections: Vec<DbConnectionConfig>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbMigrateJobInfo {
    pub id: String,
    pub window_key: String,
    #[serde(default)]
    pub run_epoch: u64,
    #[serde(default)]
    pub event_seq: u64,
    pub source_name: String,
    pub target_name: String,
    pub engine: String,
    pub source_db: String,
    pub target_db: String,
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
    /// running | reconnecting | paused | completed | cancelled | error
    pub status: String,
    pub retry_attempt: u32,
    pub max_retries: u32,
    pub can_resume: bool,
    pub message: String,
    pub started_at_ms: u64,
    pub object_logs: Vec<crate::dbms_migrate::DbMigrateObjectLog>,
}

#[derive(Clone)]
struct StoredMigrateJob {
    pub info: DbMigrateJobInfo,
    pub source_config: DbConnectionConfig,
    pub target_config: DbConnectionConfig,
    pub request: crate::dbms_migrate::DbMigrateRequest,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DbImportJobInfo {
    pub id: String,
    pub window_key: String,
    pub connection_name: String,
    pub engine: String,
    pub database_name: String,
    pub file_path: String,
    pub file_name: String,
    pub mode: String,
    pub target_table: Option<String>,
    /// queued | running | reconnecting | paused | cancelled | completed | error
    pub status: String,
    pub bytes_read: u64,
    pub total_bytes: u64,
    pub statements_done: u64,
    pub statements_failed: u64,
    pub rows_affected: u64,
    pub elapsed_ms: u64,
    pub rows_per_sec: u64,
    pub percent: u8,
    pub resume_offset: u64,
    pub can_resume: bool,
    pub retry_attempt: u32,
    pub max_retries: u32,
    pub current_statement_secs: u64,
    pub message: String,
    pub error_log_path: String,
    pub started_at_ms: u64,
    pub parallel_workers: u8,
    #[serde(default)]
    pub run_start_bytes: u64,
    #[serde(default)]
    pub run_start_elapsed_ms: u64,
}

#[derive(Clone)]
struct StoredImportJob {
    pub info: DbImportJobInfo,
    pub config: DbConnectionConfig,
    pub request: crate::dbms_import::DbImportRequest,
    pub base_rows: u64,
    pub base_stmts: u64,
    pub base_failed: u64,
    pub base_elapsed_ms: u64,
}

struct ActiveQueryEntry {
    config: DbConnectionConfig,
    engine: String,
    server_conn_id: Option<i64>,
    cancel_flag: Arc<std::sync::atomic::AtomicBool>,
}

struct ActiveQueryGuard {
    map: Arc<Mutex<HashMap<String, ActiveQueryEntry>>>,
    query_id: Option<String>,
}

impl Drop for ActiveQueryGuard {
    fn drop(&mut self) {
        if let Some(ref id) = self.query_id {
            self.map.lock().remove(id);
        }
    }
}

async fn run_cancellable<F, T>(
    fut: F,
    cancel_flag: &std::sync::atomic::AtomicBool,
) -> Result<T, ()>
where
    F: std::future::Future<Output = T>,
{
    use std::sync::atomic::Ordering;
    if cancel_flag.load(Ordering::SeqCst) {
        return Err(());
    }
    tokio::pin!(fut);
    loop {
        match tokio::time::timeout(std::time::Duration::from_millis(150), &mut fut).await {
            Ok(val) => return Ok(val),
            Err(_) => {
                if cancel_flag.load(Ordering::SeqCst) {
                    return Err(());
                }
            }
        }
    }
}

pub struct DbmsManager {
    mysql_pools: Arc<Mutex<HashMap<String, sqlx::MySqlPool>>>,
    pg_pools: Arc<Mutex<HashMap<String, sqlx::PgPool>>>,
    sqlite_pools: Arc<Mutex<HashMap<String, sqlx::SqlitePool>>>,
    active_queries: Arc<Mutex<HashMap<String, ActiveQueryEntry>>>,
    active_dumps: Arc<Mutex<HashMap<String, Arc<std::sync::atomic::AtomicU8>>>>,
    dump_window_contexts: Arc<Mutex<HashMap<String, DbDumpWindowContext>>>,
    dump_jobs: Arc<Mutex<Vec<StoredDumpJob>>>,
    import_window_contexts: Arc<Mutex<HashMap<String, DbImportWindowContext>>>,
    import_jobs: Arc<Mutex<Vec<StoredImportJob>>>,
    import_window_limits: Arc<Mutex<HashMap<String, usize>>>,
    migrate_window_contexts: Arc<Mutex<HashMap<String, DbMigrateWindowContext>>>,
    migrate_jobs: Arc<Mutex<Vec<StoredMigrateJob>>>,
}

fn decimal_to_json_number_or_string(s: String) -> Value {
    let trimmed = s.trim();
    // Preserve exact precision for decimals that exceed IEEE-754 f64 safe digits (~15).
    let sig_digits = trimmed
        .chars()
        .filter(|c| c.is_ascii_digit())
        .skip_while(|c| *c == '0')
        .count();
    if sig_digits > 15 {
        return Value::String(trimmed.to_string());
    }
    if let Ok(num) = trimmed.parse::<serde_json::Number>() {
        Value::Number(num)
    } else {
        Value::String(trimmed.to_string())
    }
}

fn format_fractional_seconds(nanos: u32) -> String {
    if nanos == 0 {
        String::new()
    } else {
        let s = format!(".{:09}", nanos);
        s.trim_end_matches('0').to_string()
    }
}

fn format_naive_datetime(dt: chrono::NaiveDateTime) -> String {
    format!(
        "{}{}",
        dt.format("%Y-%m-%d %H:%M:%S"),
        format_fractional_seconds(dt.and_utc().timestamp_subsec_nanos())
    )
}

fn format_naive_time(t: chrono::NaiveTime) -> String {
    use chrono::Timelike;
    format!(
        "{}{}",
        t.format("%H:%M:%S"),
        format_fractional_seconds(t.nanosecond())
    )
}

fn format_utc_datetime_local(dt: chrono::DateTime<chrono::Utc>, with_offset: bool) -> String {
    let local = dt.with_timezone(&chrono::Local);
    let frac = format_fractional_seconds(dt.timestamp_subsec_nanos());
    if with_offset {
        format!(
            "{}{}{}",
            local.format("%Y-%m-%d %H:%M:%S"),
            frac,
            local.format("%:z")
        )
    } else {
        format!("{}{}", local.format("%Y-%m-%d %H:%M:%S"), frac)
    }
}

fn split_redis_commands(input: &str) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut args = Vec::new();
        let mut current = String::new();
        let mut chars = line.chars().peekable();
        let mut quote: Option<char> = None;
        let mut token_started = false;

        while let Some(ch) = chars.next() {
            if let Some(q) = quote {
                if ch == '\\' {
                    if let Some(next) = chars.next() {
                        match next {
                            'n' => current.push('\n'),
                            'r' => current.push('\r'),
                            't' => current.push('\t'),
                            other => current.push(other),
                        }
                    } else {
                        current.push('\\');
                    }
                } else if ch == q {
                    quote = None;
                } else {
                    current.push(ch);
                }
            } else if ch == '"' || ch == '\'' {
                quote = Some(ch);
                token_started = true;
            } else if ch.is_whitespace() {
                if token_started {
                    args.push(std::mem::take(&mut current));
                    token_started = false;
                }
            } else if ch == '\\' {
                token_started = true;
                if let Some(next) = chars.next() {
                    current.push(next);
                } else {
                    current.push('\\');
                }
            } else {
                token_started = true;
                current.push(ch);
            }
        }
        if token_started {
            args.push(current);
        }
        if !args.is_empty() {
            commands.push(args);
        }
    }
    commands
}

fn parse_redis_db_index(selected_db: Option<&str>, cfg_db: Option<&str>) -> Option<i64> {
    let raw = selected_db
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| cfg_db.map(str::trim).filter(|s| !s.is_empty()))?;
    let stripped = raw
        .strip_prefix("db")
        .or_else(|| raw.strip_prefix("DB"))
        .unwrap_or(raw);
    stripped.parse::<i64>().ok().filter(|n| *n >= 0)
}

fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~' => out.push(*byte as char),
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

#[cfg(test)]
fn split_sql_statements(sql: &str) -> Vec<String> {
    split_sql_statements_for_engine(sql, "mysql")
}

fn split_sql_statements_for_engine(sql: &str, engine: &str) -> Vec<String> {
    let eng = engine.to_ascii_lowercase();
    let is_mysql = eng == "mysql" || eng == "mariadb";
    let is_pg = eng == "postgres" || eng == "postgresql";
    let mut statements = Vec::new();
    let mut current = String::new();
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_single_escape = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut dollar_tag: Option<Vec<u8>> = None;

    while i < len {
        let b = bytes[i];
        let next = if i + 1 < len { Some(bytes[i + 1]) } else { None };

        if let Some(ref tag) = dollar_tag {
            if b == b'$' && bytes[i..].starts_with(tag) {
                if let Ok(s) = std::str::from_utf8(tag) {
                    current.push_str(s);
                }
                i += tag.len();
                dollar_tag = None;
                continue;
            }
            let ch = sql[i..].chars().next().unwrap();
            current.push(ch);
            i += ch.len_utf8();
            continue;
        }

        if in_single {
            let ch = sql[i..].chars().next().unwrap();
            current.push(ch);
            i += ch.len_utf8();
            if in_single_escape && b == b'\\' && i < len {
                let esc_ch = sql[i..].chars().next().unwrap();
                current.push(esc_ch);
                i += esc_ch.len_utf8();
            } else if b == b'\'' {
                if next == Some(b'\'') {
                    current.push('\'');
                    i += 1;
                } else {
                    in_single = false;
                    in_single_escape = false;
                }
            }
            continue;
        }

        if in_double {
            let ch = sql[i..].chars().next().unwrap();
            current.push(ch);
            i += ch.len_utf8();
            if is_mysql && b == b'\\' && i < len {
                let esc_ch = sql[i..].chars().next().unwrap();
                current.push(esc_ch);
                i += esc_ch.len_utf8();
            } else if b == b'"' {
                if next == Some(b'"') {
                    current.push('"');
                    i += 1;
                } else {
                    in_double = false;
                }
            }
            continue;
        }

        if in_backtick {
            let ch = sql[i..].chars().next().unwrap();
            current.push(ch);
            i += ch.len_utf8();
            if b == b'`' {
                if next == Some(b'`') {
                    current.push('`');
                    i += 1;
                } else {
                    in_backtick = false;
                }
            }
            continue;
        }

        // Line comments: -- (all SQL engines) or # (MySQL/MariaDB only)
        if (b == b'-' && next == Some(b'-')) || (is_mysql && b == b'#') {
            while i < len {
                let ch = sql[i..].chars().next().unwrap();
                current.push(ch);
                i += ch.len_utf8();
                if ch == '\n' {
                    break;
                }
            }
            continue;
        }

        // Block comment: /* ... */ (nested only in PostgreSQL)
        if b == b'/' && next == Some(b'*') {
            current.push_str("/*");
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if is_pg && bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    current.push_str("/*");
                    i += 2;
                    depth += 1;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    current.push_str("*/");
                    i += 2;
                    depth -= 1;
                } else {
                    let ch = sql[i..].chars().next().unwrap();
                    current.push(ch);
                    i += ch.len_utf8();
                }
            }
            continue;
        }

        // PostgreSQL dollar-quoting: $$...$$ or $tag$...$tag$
        if is_pg && b == b'$' {
            let prev_is_ident = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_is_ident {
                let mut j = i + 1;
                let first_ok = j < len && (bytes[j] == b'$' || bytes[j].is_ascii_alphabetic() || bytes[j] == b'_');
                if first_ok {
                    while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                        j += 1;
                    }
                    if j < len && bytes[j] == b'$' {
                        let tag_bytes = bytes[i..=j].to_vec();
                        if let Ok(s) = std::str::from_utf8(&tag_bytes) {
                            current.push_str(s);
                        }
                        dollar_tag = Some(tag_bytes);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }

        if b == b'\'' {
            in_single = true;
            in_single_escape = is_mysql
                || (is_pg
                    && i > 0
                    && matches!(bytes[i - 1], b'E' | b'e')
                    && (i < 2
                        || !(bytes[i - 2].is_ascii_alphanumeric() || bytes[i - 2] == b'_')));
            current.push('\'');
            i += 1;
        } else if b == b'"' {
            in_double = true;
            current.push('"');
            i += 1;
        } else if !is_pg && b == b'`' {
            in_backtick = true;
            current.push('`');
            i += 1;
        } else if b == b';' {
            let stmt = current.trim().to_string();
            if !stmt.is_empty() {
                statements.push(stmt);
            }
            current.clear();
            i += 1;
        } else {
            let ch = sql[i..].chars().next().unwrap();
            current.push(ch);
            i += ch.len_utf8();
        }
    }

    let leftover = current.trim().to_string();
    if !leftover.is_empty() {
        statements.push(leftover);
    }

    if statements.is_empty() && !sql.trim().is_empty() {
        statements.push(sql.trim().to_string());
    }

    statements
}

fn quote_mysql_identifier(identifier: &str) -> String {
    format!("`{}`", identifier.replace('`', "``"))
}

fn has_top_level_returning_keyword(sql: &str, engine: &str) -> bool {
    let eng = engine.to_ascii_lowercase();
    let is_mysql = matches!(eng.as_str(), "mysql" | "mariadb");
    let is_pg = matches!(eng.as_str(), "postgres" | "postgresql");
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_single_escape = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut dollar_tag: Option<&[u8]> = None;

    while i < len {
        let b = bytes[i];
        let next = if i + 1 < len { Some(bytes[i + 1]) } else { None };
        if let Some(tag) = dollar_tag {
            if bytes[i..].starts_with(tag) {
                i += tag.len();
                dollar_tag = None;
            } else {
                i += 1;
            }
            continue;
        }
        if in_single {
            if in_single_escape && b == b'\\' && next.is_some() {
                i += 2;
            } else if b == b'\'' {
                if next == Some(b'\'') {
                    i += 2;
                } else {
                    in_single = false;
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        if in_double {
            if b == b'"' {
                if next == Some(b'"') {
                    i += 2;
                } else {
                    in_double = false;
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        if in_backtick {
            if b == b'`' {
                if next == Some(b'`') {
                    i += 2;
                } else {
                    in_backtick = false;
                    i += 1;
                }
            } else {
                i += 1;
            }
            continue;
        }
        if (b == b'-' && next == Some(b'-')) || (is_mysql && b == b'#') {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && next == Some(b'*') {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if is_pg && bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if is_pg && b == b'$' {
            let prev_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_ident {
                let mut j = i + 1;
                if j < len && (bytes[j] == b'$' || bytes[j].is_ascii_alphabetic() || bytes[j] == b'_') {
                    while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                        j += 1;
                    }
                    if j < len && bytes[j] == b'$' {
                        dollar_tag = Some(&bytes[i..=j]);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        if b == b'\'' {
            in_single = true;
            in_single_escape = is_mysql
                || (is_pg
                    && i > 0
                    && matches!(bytes[i - 1], b'E' | b'e')
                    && (i < 2 || !(bytes[i - 2].is_ascii_alphanumeric() || bytes[i - 2] == b'_')));
            i += 1;
            continue;
        }
        if b == b'"' {
            in_double = true;
            i += 1;
            continue;
        }
        if !is_pg && b == b'`' {
            in_backtick = true;
            i += 1;
            continue;
        }
        if bytes[i..].len() >= 9 && bytes[i..i + 9].eq_ignore_ascii_case(b"RETURNING") {
            let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let after_idx = i + 9;
            let next_ok = after_idx == len
                || !(bytes[after_idx].is_ascii_alphanumeric() || bytes[after_idx] == b'_');
            if prev_ok && next_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn is_select_like_for_engine(stmt: &str, engine: &str) -> bool {
    let eng = engine.to_ascii_lowercase();
    let is_mysql = matches!(eng.as_str(), "mysql" | "mariadb");
    let is_pg = matches!(eng.as_str(), "postgres" | "postgresql");
    let mut rest = stmt.trim_start();
    loop {
        if rest.starts_with("--") || (is_mysql && rest.starts_with('#')) {
            if let Some(nl) = rest.find('\n') {
                rest = rest[nl + 1..].trim_start();
            } else {
                return false;
            }
        } else if rest.starts_with("/*") {
            let bytes = rest.as_bytes();
            let mut i = 2usize;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if is_pg && bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if depth > 0 {
                return false;
            }
            rest = rest[i..].trim_start();
        } else if rest.starts_with('(') {
            rest = rest[1..].trim_start();
        } else {
            break;
        }
    }
    let upper = rest
        .split(|c: char| c.is_whitespace() || c == '(')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "SELECT"
            | "SHOW"
            | "DESCRIBE"
            | "DESC"
            | "EXPLAIN"
            | "PRAGMA"
            | "VALUES"
            | "TABLE"
            | "CALL"
    ) {
        return true;
    }
    if upper == "WITH" {
        // Data-modifying CTEs (WITH d AS (DELETE ...) SELECT ...) are NOT read-only
        return !has_dml_keyword_outside_strings(rest, engine);
    }
    if is_mysql && matches!(upper.as_str(), "CHECK" | "OPTIMIZE" | "REPAIR" | "ANALYZE") {
        return true;
    }
    if matches!(upper.as_str(), "INSERT" | "UPDATE" | "DELETE") {
        return has_top_level_returning_keyword(rest, engine);
    }
    false
}

fn has_dml_keyword_outside_strings(sql: &str, engine: &str) -> bool {
    let eng = engine.to_ascii_lowercase();
    let is_mysql = matches!(eng.as_str(), "mysql" | "mariadb");
    let is_pg = matches!(eng.as_str(), "postgres" | "postgresql");
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut in_escape = false;
    while i < len {
        let b = bytes[i];
        let next = if i + 1 < len { Some(bytes[i + 1]) } else { None };
        if in_single {
            if in_escape && b == b'\\' && next.is_some() { i += 2; continue; }
            if b == b'\'' {
                if next == Some(b'\'') { i += 2; continue; }
                in_single = false;
            }
            i += 1; continue;
        }
        if in_double {
            if b == b'"' {
                if next == Some(b'"') { i += 2; continue; }
                in_double = false;
            }
            i += 1; continue;
        }
        if in_backtick {
            if b == b'`' {
                if next == Some(b'`') { i += 2; continue; }
                in_backtick = false;
            }
            i += 1; continue;
        }
        if (b == b'-' && next == Some(b'-')) || (is_mysql && b == b'#') {
            while i < len && bytes[i] != b'\n' { i += 1; }
            continue;
        }
        if b == b'/' && next == Some(b'*') {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if is_pg && bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' { depth += 1; i += 2; }
                else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' { depth -= 1; i += 2; }
                else { i += 1; }
            }
            continue;
        }
        if b == b'\'' {
            in_single = true;
            in_escape = is_mysql || (is_pg && i > 0 && matches!(bytes[i - 1], b'E' | b'e'));
            i += 1; continue;
        }
        if b == b'"' { in_double = true; i += 1; continue; }
        if !is_pg && b == b'`' { in_backtick = true; i += 1; continue; }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') { i += 1; }
            let word = &bytes[start..i];
            if word.eq_ignore_ascii_case(b"INSERT")
                || word.eq_ignore_ascii_case(b"UPDATE")
                || word.eq_ignore_ascii_case(b"DELETE")
                || word.eq_ignore_ascii_case(b"MERGE")
            {
                return true;
            }
            continue;
        }
        i += 1;
    }
    false
}

#[cfg(test)]
fn is_select_like(stmt: &str) -> bool {
    is_select_like_for_engine(stmt, "postgres")
}

const SQLITE_SCHEMA_QUERY: &str = "SELECT m.name,
                                m.type,
                                p.name,
                                p.type,
                                p.\"notnull\",
                                p.pk,
                                p.dflt_value
                         FROM sqlite_master AS m
                         JOIN pragma_table_info(m.name) AS p
                         WHERE m.type IN ('table', 'view')
                           AND m.name NOT LIKE 'sqlite_%'
                         ORDER BY m.name, p.cid";

type SqliteMetadataRow = (String, String, String, String, i64, i64, Option<String>);

async fn fetch_sqlite_metadata(
    pool: &sqlx::SqlitePool,
) -> Result<Vec<SqliteMetadataRow>, sqlx::Error> {
    sqlx::query_as(SQLITE_SCHEMA_QUERY).fetch_all(pool).await
}

fn cleanup_import_error_log_file(path: &str) {
    let trimmed = path.trim();
    if trimmed.is_empty() || !trimmed.to_ascii_lowercase().ends_with(".import-errors.log") {
        return;
    }
    let _ = std::fs::remove_file(trimmed);
}

impl DbmsManager {
    pub fn new() -> Self {
        Self {
            mysql_pools: Arc::new(Mutex::new(HashMap::new())),
            pg_pools: Arc::new(Mutex::new(HashMap::new())),
            sqlite_pools: Arc::new(Mutex::new(HashMap::new())),
            active_queries: Arc::new(Mutex::new(HashMap::new())),
            active_dumps: Arc::new(Mutex::new(HashMap::new())),
            dump_window_contexts: Arc::new(Mutex::new(HashMap::new())),
            dump_jobs: Arc::new(Mutex::new(Vec::new())),
            import_window_contexts: Arc::new(Mutex::new(HashMap::new())),
            import_jobs: Arc::new(Mutex::new(Vec::new())),
            import_window_limits: Arc::new(Mutex::new(HashMap::new())),
            migrate_window_contexts: Arc::new(Mutex::new(HashMap::new())),
            migrate_jobs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn set_migrate_window_context(&self, key: String, ctx: DbMigrateWindowContext) {
        self.migrate_window_contexts.lock().insert(key, ctx);
    }

    pub fn get_migrate_window_context(&self, key: &str) -> Option<DbMigrateWindowContext> {
        self.migrate_window_contexts.lock().get(key).cloned()
    }

    pub fn upsert_migrate_job(
        &self,
        info: DbMigrateJobInfo,
        source_config: DbConnectionConfig,
        target_config: DbConnectionConfig,
        request: crate::dbms_migrate::DbMigrateRequest,
    ) {
        let mut guard = self.migrate_jobs.lock();
        if let Some(existing) = guard.iter_mut().find(|j| j.info.id == info.id) {
            existing.info = info;
            existing.source_config = source_config;
            existing.target_config = target_config;
            existing.request = request;
        } else {
            guard.push(StoredMigrateJob {
                info,
                source_config,
                target_config,
                request,
            });
        }
    }

    pub fn get_stored_migrate_job(
        &self,
        migrate_id: &str,
    ) -> Option<(
        DbMigrateJobInfo,
        DbConnectionConfig,
        DbConnectionConfig,
        crate::dbms_migrate::DbMigrateRequest,
    )> {
        self.migrate_jobs
            .lock()
            .iter()
            .find(|j| j.info.id == migrate_id)
            .map(|j| {
                (
                    j.info.clone(),
                    j.source_config.clone(),
                    j.target_config.clone(),
                    j.request.clone(),
                )
            })
    }

    pub fn update_migrate_job_from_event(
        &self,
        evt: &crate::dbms_migrate::DbMigrateProgressEvent,
    ) {
        let mut guard = self.migrate_jobs.lock();
        if let Some(job) = guard.iter_mut().find(|j| j.info.id == evt.migrate_id) {
            // Reject events from older run epochs or out-of-order sequences within the same epoch
            if evt.run_epoch > 0 && job.info.run_epoch > 0 {
                if evt.run_epoch < job.info.run_epoch {
                    return;
                }
                if evt.run_epoch == job.info.run_epoch && evt.event_seq < job.info.event_seq {
                    return;
                }
            }
            let same_epoch = evt.run_epoch == 0 || job.info.run_epoch == 0 || evt.run_epoch == job.info.run_epoch;
            if same_epoch {
                let cur_terminal = matches!(
                    job.info.status.as_str(),
                    "completed" | "cancelled" | "error"
                );
                let next_terminal = matches!(
                    evt.status.as_str(),
                    "completed" | "cancelled" | "error"
                );
                if (cur_terminal && !next_terminal)
                    || (job.info.status == "paused" && evt.status == "running")
                {
                    return;
                }
            }
            if evt.run_epoch > 0 {
                job.info.run_epoch = evt.run_epoch;
            }
            job.info.event_seq = evt.event_seq;
            job.info.phase = evt.phase.clone();
            job.info.current_object = evt.current_object.clone();
            job.info.completed_objects = evt.completed_objects;
            job.info.total_objects = evt.total_objects;
            job.info.migrated_rows = evt.migrated_rows;
            job.info.estimated_total_rows = evt.estimated_total_rows;
            job.info.bytes_streamed = evt.bytes_streamed;
            job.info.elapsed_ms = evt.elapsed_ms;
            job.info.rows_per_sec = evt.rows_per_sec;
            job.info.percent = evt.percent;
            job.info.status = evt.status.clone();
            job.info.retry_attempt = evt.retry_attempt;
            job.info.max_retries = evt.max_retries;
            job.info.can_resume = evt.can_resume;
            job.info.message = evt.message.clone();
            if let Some(ref log_item) = evt.object_log {
                job.info.object_logs.push(log_item.clone());
                if job.info.object_logs.len() > 500 {
                    let excess = job.info.object_logs.len() - 500;
                    job.info.object_logs.drain(0..excess);
                }
            }
        }
    }

    pub fn list_migrate_jobs(&self) -> Vec<DbMigrateJobInfo> {
        let mut list: Vec<DbMigrateJobInfo> = self
            .migrate_jobs
            .lock()
            .iter()
            .rev()
            .map(|j| j.info.clone())
            .collect();
        list.sort_by(|a, b| b.started_at_ms.cmp(&a.started_at_ms));
        list
    }

    pub fn remove_migrate_job(&self, migrate_id: &str) -> bool {
        let mut guard = self.migrate_jobs.lock();
        let before = guard.len();
        guard.retain(|j| {
            let keep = j.info.id != migrate_id
                || matches!(j.info.status.as_str(), "running" | "reconnecting");
            if !keep {
                crate::dbms_migrate::clear_migration_resume_state(migrate_id);
            }
            keep
        });
        guard.len() < before
    }

    pub fn clear_finished_migrate_jobs(&self) {
        let mut guard = self.migrate_jobs.lock();
        guard.retain(|j| {
            let keep = matches!(j.info.status.as_str(), "running" | "reconnecting" | "paused");
            if !keep {
                crate::dbms_migrate::clear_migration_resume_state(&j.info.id);
            }
            keep
        });
    }

    pub fn set_import_window_context(&self, key: String, ctx: DbImportWindowContext) {
        self.import_window_contexts.lock().insert(key, ctx);
    }

    pub fn get_import_window_context(&self, key: &str) -> Option<DbImportWindowContext> {
        self.import_window_contexts.lock().get(key).cloned()
    }

    pub fn set_import_window_limit(&self, window_key: &str, max_concurrent_files: usize) {
        let clamped = max_concurrent_files.clamp(1, 4);
        self.import_window_limits
            .lock()
            .insert(window_key.to_string(), clamped);
    }

    pub fn get_import_window_limit(&self, window_key: &str) -> usize {
        self.import_window_limits
            .lock()
            .get(window_key)
            .copied()
            .unwrap_or(1)
            .clamp(1, 4)
    }

    pub fn enqueue_import_jobs(
        &self,
        items: Vec<(DbImportJobInfo, DbConnectionConfig, crate::dbms_import::DbImportRequest)>,
    ) -> Vec<String> {
        let mut guard = self.import_jobs.lock();
        let mut accepted_ids = Vec::with_capacity(items.len());
        for (info, config, request) in items {
            let file_lower = info.file_path.to_ascii_lowercase();
            let duplicate_active = guard.iter().any(|j| {
                j.info.window_key == info.window_key
                    && j.info.id != info.id
                    && j.info.file_path.to_ascii_lowercase() == file_lower
                    && matches!(j.info.status.as_str(), "queued" | "running" | "reconnecting")
            });
            if duplicate_active {
                continue;
            }
            accepted_ids.push(info.id.clone());
            if let Some(existing) = guard.iter_mut().find(|j| j.info.id == info.id) {
                existing.info = info;
                existing.config = config;
                existing.request = request;
                existing.base_rows = 0;
                existing.base_stmts = 0;
                existing.base_failed = 0;
                existing.base_elapsed_ms = 0;
            } else {
                guard.push(StoredImportJob {
                    info,
                    config,
                    request,
                    base_rows: 0,
                    base_stmts: 0,
                    base_failed: 0,
                    base_elapsed_ms: 0,
                });
            }
        }
        accepted_ids
    }

    pub fn list_import_jobs(&self) -> Vec<DbImportJobInfo> {
        self.import_jobs.lock().iter().map(|j| j.info.clone()).collect()
    }

    pub fn get_import_job_info(&self, import_id: &str) -> Option<DbImportJobInfo> {
        self.import_jobs
            .lock()
            .iter()
            .find(|j| j.info.id == import_id)
            .map(|j| j.info.clone())
    }

    pub fn claim_next_queued_import_jobs(
        &self,
        window_key: &str,
    ) -> Vec<(DbImportJobInfo, DbConnectionConfig, crate::dbms_import::DbImportRequest)> {
        let mut limit = self.get_import_window_limit(window_key);
        let mut guard = self.import_jobs.lock();
        if guard
            .iter()
            .any(|j| j.info.window_key == window_key && j.info.engine.eq_ignore_ascii_case("sqlite"))
        {
            limit = 1;
        }
        let active = guard
            .iter()
            .filter(|j| {
                j.info.window_key == window_key
                    && matches!(j.info.status.as_str(), "running" | "reconnecting")
            })
            .count();
        if active >= limit {
            return Vec::new();
        }
        let mut remaining = limit - active;
        let mut claimed = Vec::new();
        for job in guard.iter_mut() {
            if remaining == 0 {
                break;
            }
            if job.info.window_key == window_key && job.info.status == "queued" {
                job.info.status = "running".to_string();
                job.info.started_at_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
                job.info.message = "Memulai import...".to_string();
                claimed.push((job.info.clone(), job.config.clone(), job.request.clone()));
                remaining -= 1;
            }
        }
        claimed
    }

    pub fn update_import_job_from_event(
        &self,
        evt: &crate::dbms_import::DbImportProgressEvent,
    ) -> Option<crate::dbms_import::DbImportProgressEvent> {
        let mut guard = self.import_jobs.lock();
        let job = guard.iter_mut().find(|j| j.info.id == evt.import_id)?;
        let prev_bytes = job.info.bytes_read;
        job.info.status = evt.status.clone();
        // Keep highest known bytes_read when resuming before seek finishes
        if evt.bytes_read > 0 || job.base_elapsed_ms == 0 {
            job.info.bytes_read = evt.bytes_read.max(job.info.run_start_bytes);
        }
        if job.info.run_start_bytes == 0 && job.base_elapsed_ms > 0 && evt.bytes_read > 0 {
            job.info.run_start_bytes = evt.bytes_read.max(prev_bytes);
        }
        if evt.total_bytes > 0 {
            job.info.total_bytes = evt.total_bytes;
        }
        job.info.statements_done = job.base_stmts.saturating_add(evt.statements_done);
        job.info.statements_failed = job.base_failed.saturating_add(evt.statements_failed);
        job.info.rows_affected = job.base_rows.saturating_add(evt.rows_affected);
        job.info.elapsed_ms = job.base_elapsed_ms.saturating_add(evt.elapsed_ms);
        job.info.rows_per_sec = evt.rows_per_sec;
        job.info.percent = if evt.status == "completed" {
            100
        } else if job.info.total_bytes > 0 {
            ((job.info.bytes_read as f64 / job.info.total_bytes as f64) * 100.0).min(99.0) as u8
        } else {
            evt.percent
        };
        job.info.resume_offset = evt.resume_offset;
        job.info.can_resume = evt.can_resume;
        job.info.retry_attempt = evt.retry_attempt;
        job.info.max_retries = evt.max_retries;
        job.info.current_statement_secs = evt.current_statement_secs;
        job.info.message = evt.message.clone();
        if !evt.error_log_path.is_empty() {
            job.info.error_log_path = evt.error_log_path.clone();
        }
        if matches!(evt.status.as_str(), "paused" | "cancelled") && evt.resume_offset > 0 {
            job.request.start_offset = Some(evt.resume_offset);
        }
        let mut out = evt.clone();
        out.bytes_read = job.info.bytes_read;
        out.total_bytes = job.info.total_bytes;
        out.statements_done = job.info.statements_done;
        out.statements_failed = job.info.statements_failed;
        out.rows_affected = job.info.rows_affected;
        out.elapsed_ms = job.info.elapsed_ms;
        out.percent = job.info.percent;
        Some(out)
    }

    pub fn mark_import_job_error(&self, import_id: &str, message: String) -> Option<DbImportJobInfo> {
        let mut guard = self.import_jobs.lock();
        if let Some(job) = guard.iter_mut().find(|j| j.info.id == import_id) {
            job.info.status = "error".to_string();
            job.info.message = message;
            job.info.rows_per_sec = 0;
            return Some(job.info.clone());
        }
        None
    }

    pub fn stop_pending_import_job(&self, import_id: &str, cancel: bool) -> Option<DbImportJobInfo> {
        let mut guard = self.import_jobs.lock();
        if let Some(job) = guard.iter_mut().find(|j| j.info.id == import_id) {
            if job.info.status == "queued" {
                job.info.status = if cancel { "cancelled" } else { "paused" }.to_string();
                job.info.rows_per_sec = 0;
                job.info.can_resume = !cancel && job.info.resume_offset > 0;
                job.info.message = if cancel {
                    "Import dibatalkan sebelum dimulai".to_string()
                } else {
                    "Import dijeda dalam antrian".to_string()
                };
                return Some(job.info.clone());
            }
        }
        None
    }

    pub fn force_stop_stale_import_job(&self, import_id: &str, cancel: bool) -> Option<DbImportJobInfo> {
        let mut guard = self.import_jobs.lock();
        if let Some(job) = guard.iter_mut().find(|j| j.info.id == import_id) {
            if matches!(job.info.status.as_str(), "running" | "reconnecting") {
                job.info.status = if cancel { "cancelled" } else { "paused" }.to_string();
                job.info.rows_per_sec = 0;
                job.info.can_resume = !cancel && job.info.resume_offset > 0;
                job.info.message = if cancel {
                    "Import dibatalkan (worker tidak aktif)".to_string()
                } else {
                    "Import dijeda (worker tidak aktif)".to_string()
                };
                return Some(job.info.clone());
            }
        }
        None
    }

    pub fn stop_window_import_jobs(
        &self,
        window_key: &str,
        cancel: bool,
    ) -> (Vec<DbImportJobInfo>, Vec<String>) {
        let mut guard = self.import_jobs.lock();
        let mut updated_queued = Vec::new();
        let mut active_ids = Vec::new();
        for job in guard.iter_mut() {
            if job.info.window_key != window_key {
                continue;
            }
            match job.info.status.as_str() {
                "queued" => {
                    job.info.status = if cancel { "cancelled" } else { "paused" }.to_string();
                    job.info.rows_per_sec = 0;
                    job.info.can_resume = !cancel && job.info.resume_offset > 0;
                    job.info.message = if cancel {
                        "Import dibatalkan".to_string()
                    } else {
                        "Import dijeda dalam antrian".to_string()
                    };
                    updated_queued.push(job.info.clone());
                }
                "running" | "reconnecting" => {
                    active_ids.push(job.info.id.clone());
                }
                _ => {}
            }
        }
        (updated_queued, active_ids)
    }

    pub fn prepare_resume_import_job(&self, import_id: &str) -> Result<DbImportJobInfo, String> {
        let mut guard = self.import_jobs.lock();
        let target_idx = guard
            .iter()
            .position(|j| j.info.id == import_id)
            .ok_or_else(|| "Job import tidak ditemukan".to_string())?;
        if matches!(
            guard[target_idx].info.status.as_str(),
            "running" | "reconnecting" | "queued"
        ) {
            return Err("Job import sudah aktif atau sedang antri".to_string());
        }
        let target_window = guard[target_idx].info.window_key.clone();
        let target_file = guard[target_idx].info.file_path.to_ascii_lowercase();
        let has_active_dup = guard.iter().enumerate().any(|(i, j)| {
            i != target_idx
                && j.info.window_key == target_window
                && j.info.file_path.to_ascii_lowercase() == target_file
                && matches!(j.info.status.as_str(), "queued" | "running" | "reconnecting")
        });
        if has_active_dup {
            return Err("File ini sudah sedang diimpor atau ada di antrian aktif.".to_string());
        }
        let job = &mut guard[target_idx];
        let next_offset = if job.info.can_resume && job.info.resume_offset > 0 {
            Some(job.info.resume_offset)
        } else {
            None
        };
        if next_offset.is_some() {
            job.base_rows = job.info.rows_affected;
            job.base_stmts = job.info.statements_done;
            job.base_failed = job.info.statements_failed;
            job.base_elapsed_ms = job.info.elapsed_ms;
            job.info.run_start_bytes = job.info.bytes_read;
            job.info.run_start_elapsed_ms = job.info.elapsed_ms;
        } else {
            job.base_rows = 0;
            job.base_stmts = 0;
            job.base_failed = 0;
            job.base_elapsed_ms = 0;
            job.info.bytes_read = 0;
            job.info.statements_done = 0;
            job.info.statements_failed = 0;
            job.info.rows_affected = 0;
            job.info.elapsed_ms = 0;
            job.info.percent = 0;
            job.info.run_start_bytes = 0;
            job.info.run_start_elapsed_ms = 0;
        }
        job.request.start_offset = next_offset;
        job.info.status = "queued".to_string();
        job.info.rows_per_sec = 0;
        job.info.retry_attempt = 0;
        job.info.message = if next_offset.is_some() {
            "Menunggu slot untuk melanjutkan import...".to_string()
        } else {
            "Menunggu slot untuk mengulang import...".to_string()
        };
        Ok(job.info.clone())
    }

    pub fn remove_import_job(&self, import_id: &str) -> bool {
        let removed_log: Option<String>;
        let removed = {
            let mut guard = self.import_jobs.lock();
            if let Some(pos) = guard.iter().position(|j| j.info.id == import_id) {
                let status = guard[pos].info.status.as_str();
                if matches!(status, "running" | "reconnecting") {
                    crate::dbms_import::stop_import(import_id, true);
                }
                let job = guard.remove(pos);
                crate::dbms_import::clear_import_resume_hints(&job.info.id);
                let log_p = job.info.error_log_path;
                let still_used = !log_p.is_empty()
                    && guard.iter().any(|other| other.info.error_log_path == log_p);
                removed_log = if !log_p.is_empty() && !still_used {
                    Some(log_p)
                } else {
                    None
                };
                true
            } else {
                removed_log = None;
                false
            }
        };
        if let Some(log_p) = removed_log {
            cleanup_import_error_log_file(&log_p);
        }
        removed
    }

    pub fn clear_finished_import_jobs(&self) {
        let logs_to_clean: Vec<String> = {
            let mut guard = self.import_jobs.lock();
            let mut removed_logs = Vec::new();
            guard.retain(|j| {
                let keep = matches!(
                    j.info.status.as_str(),
                    "queued" | "running" | "reconnecting" | "paused"
                );
                if !keep {
                    crate::dbms_import::clear_import_resume_hints(&j.info.id);
                    if !j.info.error_log_path.is_empty() {
                        removed_logs.push(j.info.error_log_path.clone());
                    }
                }
                keep
            });
            let active_logs: std::collections::HashSet<&str> = guard
                .iter()
                .map(|j| j.info.error_log_path.as_str())
                .filter(|s| !s.is_empty())
                .collect();
            removed_logs
                .into_iter()
                .filter(|p| !active_logs.contains(p.as_str()))
                .collect()
        };
        for log_p in logs_to_clean {
            cleanup_import_error_log_file(&log_p);
        }
    }

    pub fn set_dump_window_context(&self, key: String, ctx: DbDumpWindowContext) {
        self.dump_window_contexts.lock().insert(key, ctx);
    }

    pub fn get_dump_window_context(&self, key: &str) -> Option<DbDumpWindowContext> {
        self.dump_window_contexts.lock().get(key).cloned()
    }

    pub fn list_dump_jobs(&self) -> Vec<DbDumpJobInfo> {
        self.dump_jobs.lock().iter().map(|j| j.info.clone()).collect()
    }

    pub fn get_stored_dump_job(
        &self,
        dump_id: &str,
    ) -> Option<(DbDumpJobInfo, DbConnectionConfig, crate::dbms_dump::DbDumpRequest)> {
        self.dump_jobs
            .lock()
            .iter()
            .find(|j| j.info.id == dump_id)
            .map(|j| (j.info.clone(), j.config.clone(), j.request.clone()))
    }

    pub fn upsert_dump_job(
        &self,
        info: DbDumpJobInfo,
        config: DbConnectionConfig,
        request: crate::dbms_dump::DbDumpRequest,
    ) {
        let mut guard = self.dump_jobs.lock();
        if let Some(existing) = guard.iter_mut().find(|j| j.info.id == info.id) {
            existing.info = info;
            existing.config = config;
            existing.request = request;
        } else {
            guard.insert(
                0,
                StoredDumpJob {
                    info,
                    config,
                    request,
                },
            );
        }
    }

    pub fn update_dump_job_from_event(&self, evt: &crate::dbms_dump::DbDumpProgressEvent) {
        let mut guard = self.dump_jobs.lock();
        if let Some(job) = guard.iter_mut().find(|j| j.info.id == evt.dump_id) {
            if !evt.current_table.is_empty() {
                job.info.current_table = evt.current_table.clone();
            }
            job.info.completed_tables = evt.completed_tables;
            if evt.total_tables > 0 {
                job.info.total_tables = evt.total_tables;
            }
            job.info.dumped_rows = evt.dumped_rows;
            if evt.estimated_total_rows > 0 {
                job.info.estimated_total_rows = evt.estimated_total_rows;
            }
            job.info.bytes_written = evt.bytes_written;
            job.info.elapsed_ms = evt.elapsed_ms;
            job.info.rows_per_sec = evt.rows_per_sec;
            job.info.percent = evt.percent;
            job.info.status = evt.status.clone();
            job.info.retry_attempt = evt.retry_attempt;
            job.info.max_retries = evt.max_retries;
            job.info.can_resume = evt.can_resume;
            if !evt.output_path.is_empty() {
                job.info.output_path = evt.output_path.clone();
                job.request.output_path = evt.output_path.clone();
            }
            job.info.message = evt.message.clone();
        }
    }

    pub fn remove_dump_job(&self, dump_id: &str, delete_checkpoint: bool) -> bool {
        if self.active_dumps.lock().contains_key(dump_id) {
            self.cancel_streaming_dump(dump_id);
        }
        let mut guard = self.dump_jobs.lock();
        if let Some(pos) = guard.iter().position(|j| j.info.id == dump_id) {
            let removed = guard.remove(pos);
            if delete_checkpoint {
                let ckpt = crate::dbms_dump::checkpoint_file_path(
                    &removed.request.split_mode,
                    &removed.info.output_path,
                );
                let _ = std::fs::remove_file(ckpt);
            }
            true
        } else {
            false
        }
    }

    pub fn clear_finished_dump_jobs(&self) {
        self.dump_jobs.lock().retain(|j| {
            matches!(
                j.info.status.as_str(),
                "running" | "reconnecting" | "paused" | "interrupted"
            )
        });
    }

    pub fn try_register_dump_signal(
        &self,
        dump_id: &str,
        output_path: &str,
    ) -> Result<Arc<std::sync::atomic::AtomicU8>, String> {
        let mut guard = self.active_dumps.lock();
        if guard.contains_key(dump_id) {
            return Err("Job dump ini sudah sedang berjalan.".to_string());
        }
        let norm_out = output_path.trim().to_ascii_lowercase();
        if !norm_out.is_empty() {
            let jobs = self.dump_jobs.lock();
            let dup_out = jobs.iter().any(|j| {
                j.info.id != dump_id
                    && guard.contains_key(&j.info.id)
                    && j.info.output_path.trim().to_ascii_lowercase() == norm_out
            });
            if dup_out {
                return Err(
                    "Sudah ada proses dump aktif yang menulis ke lokasi file/folder yang sama."
                        .to_string(),
                );
            }
        }
        let sig = Arc::new(std::sync::atomic::AtomicU8::new(crate::dbms_dump::STOP_NONE));
        guard.insert(dump_id.to_string(), sig.clone());
        Ok(sig)
    }

    pub async fn start_streaming_dump_with_signal(
        &self,
        resolve_config: crate::dbms_dump::ConfigResolver,
        req: crate::dbms_dump::DbDumpRequest,
        stop_signal: Arc<std::sync::atomic::AtomicU8>,
        on_progress: Option<crate::dbms_dump::ProgressCallback>,
    ) -> Result<crate::dbms_dump::DbDumpSummary, String> {
        let dump_id = req.dump_id.clone();
        let result =
            crate::dbms_dump::run_streaming_dump(resolve_config, req, stop_signal, on_progress)
                .await;
        self.active_dumps.lock().remove(&dump_id);
        result
    }

    pub async fn start_streaming_dump(
        &self,
        resolve_config: crate::dbms_dump::ConfigResolver,
        req: crate::dbms_dump::DbDumpRequest,
        on_progress: Option<crate::dbms_dump::ProgressCallback>,
    ) -> Result<crate::dbms_dump::DbDumpSummary, String> {
        let dump_id = req.dump_id.clone();
        let stop_signal = self.try_register_dump_signal(&dump_id, &req.output_path)?;
        self.start_streaming_dump_with_signal(resolve_config, req, stop_signal, on_progress)
            .await
    }

    pub fn pause_streaming_dump(&self, dump_id: &str) -> bool {
        if let Some(sig) = self.active_dumps.lock().get(dump_id) {
            // Never downgrade STOP_CANCEL back to STOP_PAUSE
            let _ = sig.compare_exchange(
                crate::dbms_dump::STOP_NONE,
                crate::dbms_dump::STOP_PAUSE,
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
            );
            true
        } else {
            false
        }
    }

    pub fn cancel_streaming_dump(&self, dump_id: &str) -> bool {
        if let Some(sig) = self.active_dumps.lock().get(dump_id) {
            sig.store(
                crate::dbms_dump::STOP_CANCEL,
                std::sync::atomic::Ordering::Relaxed,
            );
            true
        } else {
            // If job is currently paused or interrupted (not actively running), clean up its checkpoint & mark cancelled
            let mut guard = self.dump_jobs.lock();
            if let Some(job) = guard.iter_mut().find(|j| j.info.id == dump_id) {
                let ckpt = crate::dbms_dump::checkpoint_file_path(
                    &job.request.split_mode,
                    &job.info.output_path,
                );
                let _ = std::fs::remove_file(ckpt);
                job.info.status = "cancelled".to_string();
                job.info.can_resume = false;
                job.info.message = "Proses dump dibatalkan dan checkpoint dihapus.".to_string();
                return true;
            }
            false
        }
    }

    fn format_url_host(host: &str) -> String {
        let h = host.trim();
        if h.contains(':') && !h.starts_with('[') && !h.ends_with(']') {
            format!("[{}]", h)
        } else {
            h.to_string()
        }
    }

    pub fn build_mysql_url(config: &DbConnectionConfig) -> String {
        let user = config.username.as_deref().unwrap_or("root");
        let pass = config.password.as_deref().unwrap_or("");
        let host = Self::format_url_host(config.host.as_deref().unwrap_or("127.0.0.1"));
        let port = config.port.unwrap_or(3306);
        let db = config.database.as_deref().unwrap_or("");

        let auth = if pass.is_empty() {
            percent_encode(user)
        } else {
            format!("{}:{}", percent_encode(user), percent_encode(pass))
        };

        let base = if db.is_empty() {
            format!("mysql://{}@{}:{}", auth, host, port)
        } else {
            format!("mysql://{}@{}:{}/{}", auth, host, port, percent_encode(db))
        };
        if config.ssl == Some(true) {
            format!("{}?ssl-mode=REQUIRED", base)
        } else {
            base
        }
    }

    pub fn mysql_connect_options(url: &str) -> Result<sqlx::mysql::MySqlConnectOptions, String> {
        <sqlx::mysql::MySqlConnectOptions as std::str::FromStr>::from_str(url)
            .map(|opts| opts.timezone(None))
            .map_err(|e| format!("Invalid MySQL connection URL: {}", e))
    }

    pub fn build_mysql_connect_options(
        config: &DbConnectionConfig,
    ) -> Result<sqlx::mysql::MySqlConnectOptions, String> {
        Self::mysql_connect_options(&Self::build_mysql_url(config))
    }

    pub fn build_pg_url(config: &DbConnectionConfig) -> String {
        let user = config.username.as_deref().unwrap_or("postgres");
        let pass = config.password.as_deref().unwrap_or("");
        let host = Self::format_url_host(config.host.as_deref().unwrap_or("127.0.0.1"));
        let port = config.port.unwrap_or(5432);
        let db = config.database.as_deref().unwrap_or("postgres");

        let auth = if pass.is_empty() {
            percent_encode(user)
        } else {
            format!("{}:{}", percent_encode(user), percent_encode(pass))
        };

        let base = format!("postgres://{}@{}:{}/{}", auth, host, port, percent_encode(db));
        if config.ssl == Some(true) {
            format!("{}?sslmode=require", base)
        } else {
            base
        }
    }

    pub fn build_redis_url(config: &DbConnectionConfig) -> String {
        let host = Self::format_url_host(config.host.as_deref().unwrap_or("127.0.0.1"));
        let port = config.port.unwrap_or(6379);
        let pass = config.password.as_deref().unwrap_or("");
        let user = config.username.as_deref().unwrap_or("");

        if pass.is_empty() && user.is_empty() {
            format!("redis://{}:{}", host, port)
        } else if user.is_empty() {
            format!("redis://:{}@{}:{}", percent_encode(pass), host, port)
        } else {
            format!(
                "redis://{}:{}@{}:{}",
                percent_encode(user),
                percent_encode(pass),
                host,
                port
            )
        }
    }

    async fn mysql_pool(&self, url: &str) -> Result<sqlx::MySqlPool, String> {
        if let Some(pool) = self.mysql_pools.lock().get(url).cloned() {
            if !pool.is_closed() {
                return Ok(pool);
            }
        }

        let opts = Self::mysql_connect_options(url)?;
        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .max_connections(1)
            .idle_timeout(std::time::Duration::from_secs(600))
            .max_lifetime(std::time::Duration::from_secs(1800))
            .connect_with(opts)
            .await
            .map_err(|e| format!("MySQL error: {}", e))?;
        self.mysql_pools
            .lock()
            .insert(url.to_string(), pool.clone());
        Ok(pool)
    }

    async fn pg_pool(&self, url: &str) -> Result<sqlx::PgPool, String> {
        if let Some(pool) = self.pg_pools.lock().get(url).cloned() {
            if !pool.is_closed() {
                return Ok(pool);
            }
        }

        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .idle_timeout(std::time::Duration::from_secs(600))
            .max_lifetime(std::time::Duration::from_secs(1800))
            .connect(url)
            .await
            .map_err(|e| format!("PostgreSQL error: {}", e))?;
        self.pg_pools
            .lock()
            .insert(url.to_string(), pool.clone());
        Ok(pool)
    }

    pub fn build_sqlite_connect_options(path: &str) -> sqlx::sqlite::SqliteConnectOptions {
        sqlx::sqlite::SqliteConnectOptions::new().filename(path)
    }

    async fn sqlite_pool_for_path(&self, path: &str) -> Result<sqlx::SqlitePool, String> {
        let key = format!("path:{}", path);
        if let Some(pool) = self.sqlite_pools.lock().get(&key).cloned() {
            if !pool.is_closed() {
                return Ok(pool);
            }
        }

        let opts = Self::build_sqlite_connect_options(path);
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_secs(10))
            .idle_timeout(std::time::Duration::from_secs(600))
            .max_lifetime(std::time::Duration::from_secs(1800))
            .connect_with(opts)
            .await
            .map_err(|e| format!("SQLite error: {}", e))?;
        self.sqlite_pools.lock().insert(key, pool.clone());
        Ok(pool)
    }

    async fn sqlite_pool(&self, url: &str) -> Result<sqlx::SqlitePool, String> {
        if let Some(path) = url.strip_prefix("sqlite://") {
            return self.sqlite_pool_for_path(path).await;
        }
        if let Some(pool) = self.sqlite_pools.lock().get(url).cloned() {
            if !pool.is_closed() {
                return Ok(pool);
            }
        }

        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_secs(10))
            .idle_timeout(std::time::Duration::from_secs(600))
            .max_lifetime(std::time::Duration::from_secs(1800))
            .connect(url)
            .await
            .map_err(|e| format!("SQLite error: {}", e))?;
        self.sqlite_pools
            .lock()
            .insert(url.to_string(), pool.clone());
        Ok(pool)
    }

    pub async fn test_connection(&self, config: &DbConnectionConfig) -> Result<String, String> {
        match config.engine.to_lowercase().as_str() {
            "mysql" | "mariadb" => {
                let opts = Self::build_mysql_connect_options(config)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(5))
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL connection failed: {}", e))?;

                let row: (String,) = sqlx::query_as("SELECT VERSION()")
                    .fetch_one(&pool)
                    .await
                    .map_err(|e| format!("Failed to query MySQL version: {}", e))?;

                pool.close().await;
                Ok(format!("Connected to MySQL successfully! Version: {}", row.0))
            }
            "postgres" | "postgresql" => {
                let url = Self::build_pg_url(config);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(5))
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL connection failed: {}", e))?;

                let row: (String,) = sqlx::query_as("SELECT VERSION()")
                    .fetch_one(&pool)
                    .await
                    .map_err(|e| format!("Failed to query PostgreSQL version: {}", e))?;

                pool.close().await;
                Ok(format!("Connected to PostgreSQL successfully! {}", row.0))
            }
            "sqlite" => {
                let path = config
                    .sqlite_path
                    .as_deref()
                    .ok_or_else(|| "Path file SQLite belum ditentukan".to_string())?;

                if !std::path::Path::new(path).exists() {
                    return Err(format!("File SQLite tidak ditemukan: {}", path));
                }

                let url = format!("sqlite://{}", path);
                let pool = sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .map_err(|e| format!("SQLite connection failed: {}", e))?;

                let row: (String,) = sqlx::query_as("SELECT sqlite_version()")
                    .fetch_one(&pool)
                    .await
                    .map_err(|e| format!("Failed to query SQLite version: {}", e))?;

                pool.close().await;
                Ok(format!("Connected to SQLite database successfully! Version: {}", row.0))
            }
            "redis" => {
                if config.ssl == Some(true) {
                    return Err("Redis TLS (rediss://) belum didukung pada build ini.".to_string());
                }
                let url = Self::build_redis_url(config);

                let client = redis::Client::open(url).map_err(|e| format!("Redis Client error: {}", e))?;
                let mut conn = client
                    .get_multiplexed_async_connection()
                    .await
                    .map_err(|e| format!("Redis connection failed: {}", e))?;

                let pong: String = redis::cmd("PING")
                    .query_async(&mut conn)
                    .await
                    .map_err(|e| format!("Redis PING failed: {}", e))?;

                Ok(format!("Connected to Redis successfully! Response: {}", pong))
            }
            "mongodb" => Err(MONGO_UNSUPPORTED_EXEC.to_string()),
            other => Err(format!("Database engine tidak didukung: {}", other)),
        }
    }

    async fn scan_keys(
        conn: &mut redis::aio::MultiplexedConnection,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        const COUNT: &str = "500";
        const MAX_ITERATIONS: usize = 100;

        let mut keys: Vec<String> = Vec::new();
        let mut cursor: u64 = 0;

        for _ in 0..MAX_ITERATIONS {
            if keys.len() >= limit {
                break;
            }

            let (next_cursor, batch): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg("*")
                .arg("COUNT")
                .arg(COUNT)
                .query_async(conn)
                .await
                .map_err(|e| format!("Redis SCAN failed: {}", e))?;

            for key in batch {
                keys.push(key);
                if keys.len() >= limit {
                    break;
                }
            }

            if next_cursor == 0 {
                break;
            }
            cursor = next_cursor;
        }

        Ok(keys)
    }

    pub async fn get_schema_overview(
        &self,
        config: &DbConnectionConfig,
        selected_db: Option<String>,
    ) -> Result<DbSchemaOverview, String> {
        match config.engine.to_lowercase().as_str() {
            "mysql" | "mariadb" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    if !db.trim().is_empty() {
                        cfg.database = Some(db.clone());
                    }
                }
                if let Some(ref db) = cfg.database {
                    if db.trim().is_empty() {
                        cfg.database = None;
                    }
                }
                let url = Self::build_mysql_url(&cfg);
                let pool = self.mysql_pool(&url).await?;

                let db_rows: Vec<(String,)> = sqlx::query_as("SHOW DATABASES")
                    .fetch_all(&pool)
                    .await
                    .unwrap_or_default();
                let databases: Vec<String> = db_rows.into_iter().map(|r| r.0).collect();

                let cur_db = cfg
                    .database
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .or_else(|| {
                        databases
                            .iter()
                            .find(|d| {
                                !matches!(
                                    d.to_lowercase().as_str(),
                                    "information_schema" | "performance_schema" | "mysql" | "sys"
                                )
                            })
                            .cloned()
                            .or_else(|| databases.first().cloned())
                    });
                let mut tables = Vec::new();

                if let Some(ref active_db) = cur_db {
                    use sqlx::Row;

                    let use_query = format!("USE {}", quote_mysql_identifier(active_db));
                    let _ = sqlx::query(&use_query).execute(&pool).await;

                    // 1. Fetch tables with multiple robust fallbacks
                    let mut t_rows: Vec<(String, String)> = Vec::new();

                    // Tier 1: SHOW FULL TABLES FROM `active_db` (Standard, direct, ignores session state)
                    let show_full_query = format!("SHOW FULL TABLES FROM {}", quote_mysql_identifier(active_db));
                    if let Ok(rows) = sqlx::query(&show_full_query).fetch_all(&pool).await {
                        for r in rows {
                            if let Ok(name) = r.try_get::<String, _>(0) {
                                let kind = r.try_get::<String, _>(1).unwrap_or_else(|_| "BASE TABLE".to_string());
                                t_rows.push((name, kind));
                            }
                        }
                    }

                    // Tier 2: information_schema.TABLES with case-insensitive schema match
                    let mut row_counts_by_table: HashMap<String, i64> = HashMap::new();
                    let decode_table_rows = |r: &sqlx::mysql::MySqlRow, idx: usize| -> Option<i64> {
                        r.try_get::<Option<u64>, _>(idx)
                            .ok()
                            .flatten()
                            .map(|v| v.min(i64::MAX as u64) as i64)
                            .or_else(|| r.try_get::<Option<i64>, _>(idx).ok().flatten())
                            .or_else(|| {
                                r.try_get::<Option<String>, _>(idx)
                                    .ok()
                                    .flatten()
                                    .and_then(|s| s.parse::<u64>().ok())
                                    .map(|v| v.min(i64::MAX as u64) as i64)
                            })
                            .filter(|&v| v >= 0)
                    };

                    if t_rows.is_empty() {
                        let info_query = "SELECT TABLE_NAME, TABLE_TYPE, TABLE_ROWS FROM information_schema.TABLES WHERE LOWER(TABLE_SCHEMA) = LOWER(?) ORDER BY TABLE_NAME";
                        if let Ok(rows) = sqlx::query(info_query).bind(active_db).fetch_all(&pool).await {
                            for r in rows {
                                if let Ok(name) = r.try_get::<String, _>(0) {
                                    let kind = r.try_get::<String, _>(1).unwrap_or_else(|_| "BASE TABLE".to_string());
                                    if !kind.to_uppercase().contains("VIEW") {
                                        if let Some(rc) = decode_table_rows(&r, 2) {
                                            row_counts_by_table.insert(name.clone(), rc);
                                        }
                                    }
                                    t_rows.push((name, kind));
                                }
                            }
                        }
                    }

                    // Tier 3: Bare SHOW TABLES FROM `active_db`
                    if t_rows.is_empty() {
                        let show_query = format!("SHOW TABLES FROM {}", quote_mysql_identifier(active_db));
                        if let Ok(rows) = sqlx::query(&show_query).fetch_all(&pool).await {
                            for r in rows {
                                if let Ok(name) = r.try_get::<String, _>(0) {
                                    t_rows.push((name, "BASE TABLE".to_string()));
                                }
                            }
                        }
                    }

                    // 1b. Fetch approximate row counts (O(1) InnoDB/MyISAM metadata estimate)
                    if row_counts_by_table.is_empty() && !t_rows.is_empty() {
                        let rc_query = "SELECT TABLE_NAME, TABLE_ROWS FROM information_schema.TABLES WHERE LOWER(TABLE_SCHEMA) = LOWER(?)";
                        if let Ok(Ok(rc_rows)) = tokio::time::timeout(
                            std::time::Duration::from_secs(3),
                            sqlx::query(rc_query).bind(active_db).fetch_all(&pool),
                        )
                        .await
                        {
                            for r in rc_rows {
                                let name: String = r
                                    .try_get::<String, _>(0)
                                    .or_else(|_| {
                                        r.try_get::<Vec<u8>, _>(0)
                                            .map(|b| String::from_utf8_lossy(&b).to_string())
                                    })
                                    .unwrap_or_default();
                                if !name.is_empty() {
                                    if let Some(rc) = decode_table_rows(&r, 1) {
                                        row_counts_by_table.insert(name, rc);
                                    }
                                }
                            }
                        }
                    }

                    // 2. Fetch Columns
                    let mut columns_by_table: HashMap<String, Vec<DbColumnMeta>> = HashMap::new();
                    let col_query = "SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_DEFAULT
                                     FROM information_schema.COLUMNS
                                     WHERE LOWER(TABLE_SCHEMA) = LOWER(?)
                                     ORDER BY TABLE_NAME, ORDINAL_POSITION";
                    if let Ok(col_rows) = sqlx::query(col_query).bind(active_db).fetch_all(&pool).await {
                        for r in col_rows {
                            let table_name: String = r.try_get(0).unwrap_or_default();
                            let column_name: String = r.try_get(1).unwrap_or_default();
                            let data_type: String = r.try_get(2).unwrap_or_default();
                            let is_nullable: String = r.try_get(3).unwrap_or_default();
                            let default_value: Option<String> = r.try_get(4).ok();
                            if !table_name.is_empty() && !column_name.is_empty() {
                                columns_by_table
                                    .entry(table_name)
                                    .or_default()
                                    .push(DbColumnMeta {
                                        name: column_name,
                                        data_type,
                                        is_nullable: is_nullable.eq_ignore_ascii_case("YES"),
                                        is_primary_key: false,
                                        default_value,
                                    });
                            }
                        }
                    }

                    // 3. Fetch Primary Keys
                    let pk_query = "SELECT TABLE_NAME, COLUMN_NAME
                                    FROM information_schema.KEY_COLUMN_USAGE
                                    WHERE LOWER(TABLE_SCHEMA) = LOWER(?) AND CONSTRAINT_NAME = 'PRIMARY'";
                    let mut pk_columns: HashSet<(String, String)> = HashSet::new();
                    if let Ok(pk_rows) = sqlx::query(pk_query).bind(active_db).fetch_all(&pool).await {
                        for r in pk_rows {
                            let t: String = r.try_get(0).unwrap_or_default();
                            let c: String = r.try_get(1).unwrap_or_default();
                            if !t.is_empty() && !c.is_empty() {
                                pk_columns.insert((t, c));
                            }
                        }
                    }

                    // Fallback: For any table missing columns from information_schema, use SHOW COLUMNS
                    for (table_name, _) in &t_rows {
                        if !columns_by_table.contains_key(table_name) {
                            let show_col_query = format!("SHOW COLUMNS FROM {}.{}", quote_mysql_identifier(active_db), quote_mysql_identifier(table_name));
                            if let Ok(rows) = sqlx::query(&show_col_query).fetch_all(&pool).await {
                                let mut cols = Vec::new();
                                for r in rows {
                                    let c_name: String = r.try_get(0).unwrap_or_default();
                                    let c_type: String = r.try_get(1).unwrap_or_default();
                                    let is_null: String = r.try_get(2).unwrap_or_default();
                                    let key: String = r.try_get(3).unwrap_or_default();
                                    let def_val: Option<String> = r.try_get(4).ok();
                                    if !c_name.is_empty() {
                                        cols.push(DbColumnMeta {
                                            name: c_name,
                                            data_type: c_type,
                                            is_nullable: is_null.eq_ignore_ascii_case("YES"),
                                            is_primary_key: key.to_uppercase().contains("PRI"),
                                            default_value: def_val,
                                        });
                                    }
                                }
                                if !cols.is_empty() {
                                    columns_by_table.insert(table_name.clone(), cols);
                                }
                            }
                        }
                    }

                    // Apply primary key flags
                    for (t_name, cols) in columns_by_table.iter_mut() {
                        for col in cols.iter_mut() {
                            if pk_columns.contains(&(t_name.clone(), col.name.clone())) {
                                col.is_primary_key = true;
                            }
                        }
                    }

                    for (table_name, table_kind) in t_rows {
                        let is_view = table_kind.to_uppercase().contains("VIEW");
                        let row_count = if is_view {
                            None
                        } else {
                            row_counts_by_table.get(&table_name).copied()
                        };
                        tables.push(DbTableMeta {
                            columns: columns_by_table.remove(&table_name).unwrap_or_default(),
                            name: table_name,
                            schema: Some(active_db.clone()),
                            table_type: if is_view {
                                "VIEW".to_string()
                            } else {
                                "TABLE".to_string()
                            },
                            row_count,
                        });
                    }
                }

                Ok(DbSchemaOverview {
                    databases,
                    current_database: cur_db,
                    tables,
                })
            }
            "postgres" | "postgresql" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    if !db.trim().is_empty() {
                        cfg.database = Some(db.clone());
                    }
                }
                if let Some(ref db) = cfg.database {
                    if db.trim().is_empty() {
                        cfg.database = None;
                    }
                }
                let url = Self::build_pg_url(&cfg);
                let pool = self.pg_pool(&url).await?;

                let db_rows: Vec<(String,)> = sqlx::query_as(
                    "SELECT datname FROM pg_database WHERE datistemplate = false ORDER BY datname",
                )
                .fetch_all(&pool)
                .await
                .unwrap_or_default();
                let databases: Vec<String> = db_rows.into_iter().map(|r| r.0).collect();

                let cur_db = cfg
                    .database
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| s.to_string())
                    .or_else(|| databases.first().cloned());
                let mut tables = Vec::new();

                let metadata_rows: Vec<(
                    String,
                    String,
                    String,
                    Option<String>,
                    Option<String>,
                    Option<String>,
                    Option<String>,
                    bool,
                )> = sqlx::query_as(
                    "WITH pk_cols AS (
                        SELECT DISTINCT n.nspname AS table_schema,
                               c.relname AS table_name,
                               a.attname AS column_name
                        FROM pg_catalog.pg_index i
                        JOIN pg_catalog.pg_class c ON c.oid = i.indrelid
                        JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace
                        JOIN pg_catalog.pg_attribute a
                          ON a.attrelid = c.oid AND a.attnum = ANY(i.indkey)
                        WHERE i.indisprimary
                          AND n.nspname NOT IN ('pg_catalog', 'information_schema')
                    )
                    SELECT t.table_schema,
                           t.table_name,
                           t.table_type,
                           c.column_name,
                           c.data_type,
                           c.is_nullable,
                           c.column_default,
                           (pk.column_name IS NOT NULL) AS is_primary_key
                    FROM information_schema.tables t
                    LEFT JOIN information_schema.columns c
                      ON c.table_schema = t.table_schema
                     AND c.table_name = t.table_name
                    LEFT JOIN pk_cols pk
                      ON pk.table_schema = t.table_schema
                     AND pk.table_name = t.table_name
                     AND pk.column_name = c.column_name
                    WHERE t.table_schema NOT IN ('pg_catalog', 'information_schema')
                    ORDER BY t.table_name, t.table_schema, c.ordinal_position",
                )
                .fetch_all(&pool)
                .await
                .unwrap_or_default();
                let mut table_indexes: HashMap<String, usize> = HashMap::new();
                let mut pg_row_counts: HashMap<String, i64> = HashMap::new();
                if let Ok(Ok(rc_rows)) = tokio::time::timeout(
                    std::time::Duration::from_secs(3),
                    sqlx::query_as::<_, (String, String, i64)>(
                        "SELECT n.nspname, c.relname, c.reltuples::bigint
                         FROM pg_class c
                         JOIN pg_namespace n ON n.oid = c.relnamespace
                         WHERE n.nspname NOT IN ('pg_catalog', 'information_schema')
                           AND c.relkind IN ('r', 'p', 'm')
                           AND c.reltuples >= 0",
                    )
                    .fetch_all(&pool),
                )
                .await
                {
                    for (schema_name, table_name, est) in rc_rows {
                        pg_row_counts.insert(format!("{}\0{}", schema_name, table_name), est);
                    }
                }

                for (
                    schema_name,
                    table_name,
                    table_kind,
                    column_name,
                    data_type,
                    is_nullable,
                    default_value,
                    is_primary_key,
                ) in metadata_rows
                {
                    let table_key = format!("{}\0{}", schema_name, table_name);
                    let table_index = match table_indexes.get(&table_key) {
                        Some(index) => *index,
                        None => {
                            let index = tables.len();
                            let row_count = if table_kind.contains("VIEW") {
                                None
                            } else {
                                pg_row_counts.get(&table_key).copied()
                            };
                            table_indexes.insert(table_key, index);
                            tables.push(DbTableMeta {
                                name: table_name.clone(),
                                schema: Some(schema_name),
                                table_type: if table_kind.contains("VIEW") {
                                    "VIEW".to_string()
                                } else {
                                    "TABLE".to_string()
                                },
                                row_count,
                                columns: Vec::new(),
                            });
                            index
                        }
                    };

                    if let (Some(column_name), Some(data_type), Some(is_nullable)) =
                        (column_name, data_type, is_nullable)
                    {
                        tables[table_index].columns.push(DbColumnMeta {
                            name: column_name,
                            data_type,
                            is_nullable: is_nullable == "YES" && !is_primary_key,
                            is_primary_key,
                            default_value,
                        });
                    }
                }

                Ok(DbSchemaOverview {
                    databases,
                    current_database: cur_db,
                    tables,
                })
            }
            "sqlite" => {
                let path = config
                    .sqlite_path
                    .as_deref()
                    .ok_or_else(|| "Path SQLite belum ditentukan".to_string())?;
                let url = format!("sqlite://{}", path);
                let pool = self.sqlite_pool(&url).await?;

                let metadata_rows = fetch_sqlite_metadata(&pool).await.unwrap_or_default();
                let mut table_indexes: HashMap<String, usize> = HashMap::new();
                let mut tables = Vec::new();

                for (table_name, table_kind, column_name, data_type, not_null, pk, default_value) in
                    metadata_rows
                {
                    let table_index = match table_indexes.get(&table_name) {
                        Some(index) => *index,
                        None => {
                            let index = tables.len();
                            table_indexes.insert(table_name.clone(), index);
                            tables.push(DbTableMeta {
                                name: table_name,
                                schema: None,
                                table_type: if table_kind == "view" {
                                    "VIEW".to_string()
                                } else {
                                    "TABLE".to_string()
                                },
                                row_count: None,
                                columns: Vec::new(),
                            });
                            index
                        }
                    };

                    tables[table_index].columns.push(DbColumnMeta {
                        name: column_name,
                        data_type,
                        is_nullable: not_null == 0,
                        is_primary_key: pk > 0,
                        default_value,
                    });
                }

                Ok(DbSchemaOverview {
                    databases: vec!["main".to_string()],
                    current_database: Some("main".to_string()),
                    tables,
                })
            }
            "redis" => {
                if config.ssl == Some(true) {
                    return Err("Redis TLS (rediss://) belum didukung pada build ini.".to_string());
                }
                let url = Self::build_redis_url(config);
                let client = redis::Client::open(url).map_err(|e| format!("Redis Client error: {}", e))?;
                let mut conn = client
                    .get_multiplexed_async_connection()
                    .await
                    .map_err(|e| format!("Redis connection failed: {}", e))?;

                let keys = Self::scan_keys(&mut conn, 200).await?;

                let types: Vec<String> = if keys.is_empty() {
                    Vec::new()
                } else {
                    let mut pipe = redis::pipe();
                    for k in &keys {
                        pipe.cmd("TYPE").arg(k);
                    }
                    pipe.query_async::<Vec<String>>(&mut conn)
                        .await
                        .unwrap_or_else(|_| vec!["string".to_string(); keys.len()])
                };

                let mut tables = Vec::with_capacity(keys.len());
                for (i, k) in keys.into_iter().enumerate() {
                    let k_type = types
                        .get(i)
                        .map(|s| s.as_str())
                        .unwrap_or("string");

                    tables.push(DbTableMeta {
                        name: k,
                        schema: None,
                        table_type: k_type.to_uppercase(),
                        row_count: None,
                        columns: vec![
                            DbColumnMeta {
                                name: "key".to_string(),
                                data_type: "string".to_string(),
                                is_nullable: false,
                                is_primary_key: true,
                                default_value: None,
                            },
                            DbColumnMeta {
                                name: "value".to_string(),
                                data_type: "any".to_string(),
                                is_nullable: true,
                                is_primary_key: false,
                                default_value: None,
                            },
                        ],
                    });
                }

                let dbs = (0..16).map(|i| format!("db{}", i)).collect();

                Ok(DbSchemaOverview {
                    databases: dbs,
                    current_database: Some("db0".to_string()),
                    tables,
                })
            }
            "mongodb" => Err(MONGO_UNSUPPORTED_SCHEMA.to_string()),
            other => Err(format!("Engine {} tidak didukung", other)),
        }
    }

    pub async fn execute_query(
        &self,
        config: &DbConnectionConfig,
        selected_db: Option<String>,
        query: &str,
    ) -> Result<Vec<DbQueryResult>, String> {
        self.execute_query_with_id(config, selected_db, query, None)
            .await
    }

    pub async fn cancel_query(&self, query_id: &str) -> Result<bool, String> {
        use std::sync::atomic::Ordering;
        let (config, engine, server_conn_id) = {
            let guard = self.active_queries.lock();
            let Some(entry) = guard.get(query_id) else {
                return Ok(false);
            };
            entry.cancel_flag.store(true, Ordering::SeqCst);
            (
                entry.config.clone(),
                entry.engine.clone(),
                entry.server_conn_id,
            )
        };

        if let Some(sid) = server_conn_id {
            match engine.as_str() {
                "mysql" | "mariadb" => {
                    let opts = Self::build_mysql_connect_options(&config)?;
                    let pool = sqlx::mysql::MySqlPoolOptions::new()
                        .max_connections(1)
                        .acquire_timeout(std::time::Duration::from_secs(10))
                        .connect_with(opts)
                        .await
                        .map_err(|e| format!("Gagal membuka koneksi pembatalan MySQL: {}", e))?;
                    let res = tokio::time::timeout(
                        std::time::Duration::from_secs(10),
                        sqlx::query(&format!("KILL QUERY {}", sid)).execute(&pool),
                    )
                    .await;
                    pool.close().await;
                    match res {
                        Ok(Ok(_)) => {}
                        Ok(Err(e)) => {
                            let msg = e.to_string();
                            if !msg.contains("Unknown thread id") {
                                return Err(format!("Gagal membatalkan query MySQL: {}", msg));
                            }
                        }
                        Err(_) => return Err("Timeout mengirim KILL QUERY ke MySQL.".to_string()),
                    }
                }
                "postgres" | "postgresql" => {
                    let pid = i32::try_from(sid)
                        .map_err(|_| format!("PID PostgreSQL tidak valid: {}", sid))?;
                    let url = Self::build_pg_url(&config);
                    let pool = sqlx::postgres::PgPoolOptions::new()
                        .max_connections(1)
                        .acquire_timeout(std::time::Duration::from_secs(10))
                        .connect(&url)
                        .await
                        .map_err(|e| {
                            format!("Gagal membuka koneksi pembatalan PostgreSQL: {}", e)
                        })?;
                    let res = tokio::time::timeout(
                        std::time::Duration::from_secs(10),
                        sqlx::query("SELECT pg_cancel_backend($1)")
                            .bind(pid)
                            .execute(&pool),
                    )
                    .await;
                    pool.close().await;
                    match res {
                        Ok(Ok(_)) => {}
                        Ok(Err(e)) => {
                            return Err(format!("Gagal membatalkan query PostgreSQL: {}", e));
                        }
                        Err(_) => {
                            return Err("Timeout mengirim pg_cancel_backend ke PostgreSQL.".to_string());
                        }
                    }
                }
                _ => {}
            }
        }

        Ok(true)
    }

    pub async fn execute_query_with_id(
        &self,
        config: &DbConnectionConfig,
        selected_db: Option<String>,
        query: &str,
        query_id: Option<&str>,
    ) -> Result<Vec<DbQueryResult>, String> {
        let engine_lower = config.engine.to_lowercase();
        let statements = if engine_lower == "redis" {
            split_redis_commands(query)
                .into_iter()
                .map(|args| args.join(" "))
                .collect()
        } else {
            split_sql_statements_for_engine(query, &config.engine)
        };
        if statements.is_empty() {
            return Ok(vec![]);
        }

        let cancel_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        if let Some(qid) = query_id {
            let mut active = self.active_queries.lock();
            if active.contains_key(qid) {
                return Err(format!("Query ID '{}' sedang aktif.", qid));
            }
            active.insert(
                qid.to_string(),
                ActiveQueryEntry {
                    config: config.clone(),
                    engine: engine_lower.clone(),
                    server_conn_id: None,
                    cancel_flag: cancel_flag.clone(),
                },
            );
        }
        let _query_guard = ActiveQueryGuard {
            map: self.active_queries.clone(),
            query_id: query_id.map(|s| s.to_string()),
        };

        let mut results = Vec::new();

        match engine_lower.as_str() {
            "mysql" | "mariadb" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    if !db.trim().is_empty() {
                        cfg.database = Some(db.clone());
                    }
                }
                if let Some(ref db) = cfg.database {
                    if db.trim().is_empty() {
                        cfg.database = None;
                    }
                }
                let opts = Self::build_mysql_connect_options(&cfg)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(10))
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL connection error: {}", e))?;

                if let Some(ref db) = cfg.database {
                    match run_cancellable(
                        sqlx::query(&format!("USE {}", quote_mysql_identifier(db))).execute(&pool),
                        &cancel_flag,
                    )
                    .await
                    {
                        Ok(_) => {}
                        Err(()) => {
                            let pool_to_close = pool;
                            tokio::spawn(async move {
                                let _ = tokio::time::timeout(std::time::Duration::from_secs(2), pool_to_close.close()).await;
                            });
                            return Err("Query dibatalkan oleh pengguna.".to_string());
                        }
                    }
                }

                if let Some(qid) = query_id {
                    match run_cancellable(
                        sqlx::query_as::<_, (i64,)>("SELECT CAST(CONNECTION_ID() AS SIGNED)")
                            .fetch_one(&pool),
                        &cancel_flag,
                    )
                    .await
                    {
                        Ok(Ok((conn_id,))) => {
                            if let Some(entry) = self.active_queries.lock().get_mut(qid) {
                                entry.config = cfg.clone();
                                entry.server_conn_id = Some(conn_id);
                            }
                        }
                        Ok(Err(_)) => {}
                        Err(()) => {
                            let pool_to_close = pool;
                            tokio::spawn(async move {
                                let _ = tokio::time::timeout(std::time::Duration::from_secs(2), pool_to_close.close()).await;
                            });
                            return Err("Query dibatalkan oleh pengguna.".to_string());
                        }
                    }
                }

                if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                    let pool_to_close = pool;
                    tokio::spawn(async move {
                        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), pool_to_close.close()).await;
                    });
                    return Err("Query dibatalkan oleh pengguna.".to_string());
                }

                for stmt in statements {
                    let start = Instant::now();
                    let trimmed = stmt.trim();
                    let is_select = is_select_like_for_engine(trimmed, &engine_lower);

                    if is_select {
                        use sqlx::Row;
                        let rows = match run_cancellable(
                            sqlx::query(trimmed).fetch_all(&pool),
                            &cancel_flag,
                        )
                        .await
                        {
                            Ok(Ok(r)) => r,
                            Ok(Err(e)) => {
                                pool.close().await;
                                return Err(format!("Query error on '{}': {}", trimmed, e));
                            }
                            Err(()) => {
                                // Do not block returning the cancel response while sqlx finishes tearing down an active socket.
                                let pool_to_close = pool;
                                tokio::spawn(async move {
                                    let _ = tokio::time::timeout(
                                        std::time::Duration::from_secs(2),
                                        pool_to_close.close(),
                                    )
                                    .await;
                                });
                                return Err("Query dibatalkan oleh pengguna.".to_string());
                            }
                        };

                        let execution_time_ms = start.elapsed().as_millis() as u64;

                        if rows.is_empty() {
                            results.push(DbQueryResult {
                                statement: Some(trimmed.to_string()),
                                columns: vec![],
                                rows: vec![],
                                affected_rows: 0,
                                execution_time_ms,
                                error: None,
                            });
                            continue;
                        }

                        use sqlx::Column;
                        let first_row = &rows[0];
                        let columns: Vec<String> = first_row.columns().iter().map(|c| c.name().to_string()).collect();

                        let mut json_rows = Vec::new();
                        for r in rows {
                            let mut row_vals = Vec::new();
                            for (idx, _col) in r.columns().iter().enumerate() {
                                use sqlx::ValueRef;
                                let is_null = r.try_get_raw(idx).map(|v| v.is_null()).unwrap_or(false);
                                if is_null {
                                    row_vals.push(Value::Null);
                                    continue;
                                }
                                let val: Value = if let Ok(s) = r.try_get::<String, _>(idx) {
                                    Value::String(s)
                                } else if let Ok(d) = r.try_get::<rust_decimal::Decimal, _>(idx) {
                                    decimal_to_json_number_or_string(d.to_string())
                                } else if let Ok(bd) = r.try_get::<bigdecimal::BigDecimal, _>(idx) {
                                    decimal_to_json_number_or_string(bd.to_string())
                                } else if let Ok(dt) = r.try_get::<chrono::NaiveDateTime, _>(idx) {
                                    // MySQL DATETIME: decoded directly in server timezone (.timezone(None)).
                                    Value::String(format_naive_datetime(dt))
                                } else if let Ok(dt) = r.try_get::<chrono::DateTime<chrono::Utc>, _>(idx) {
                                    // MySQL TIMESTAMP: sqlx-mysql's NaiveDateTime rejects ColumnType::Timestamp,
                                    // while DateTime<Utc> wraps the raw server-timezone bytes via Utc.from_utc_datetime.
                                    // Use naive_utc() directly so timestamps stay in server timezone with zero double-shift.
                                    Value::String(format_naive_datetime(dt.naive_utc()))
                                } else if let Ok(d) = r.try_get::<chrono::NaiveDate, _>(idx) {
                                    Value::String(d.format("%Y-%m-%d").to_string())
                                } else if let Ok(t) = r.try_get::<chrono::NaiveTime, _>(idx) {
                                    Value::String(format_naive_time(t))
                                } else if let Ok(i) = r.try_get::<i64, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(i) = r.try_get::<i32, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(i) = r.try_get::<i16, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(i) = r.try_get::<i8, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(u) = r.try_get::<u64, _>(idx) {
                                    Value::Number(u.into())
                                } else if let Ok(u) = r.try_get::<u32, _>(idx) {
                                    Value::Number(u.into())
                                } else if let Ok(u) = r.try_get::<u16, _>(idx) {
                                    Value::Number(u.into())
                                } else if let Ok(u) = r.try_get::<u8, _>(idx) {
                                    Value::Number(u.into())
                                } else if let Ok(f) = r.try_get::<f64, _>(idx) {
                                    serde_json::Number::from_f64(f)
                                        .map(Value::Number)
                                        .unwrap_or(Value::Null)
                                } else if let Ok(f) = r.try_get::<f32, _>(idx) {
                                    serde_json::Number::from_f64(f as f64)
                                        .map(Value::Number)
                                        .unwrap_or(Value::Null)
                                } else if let Ok(b) = r.try_get::<bool, _>(idx) {
                                    Value::Bool(b)
                                } else if let Ok(json_v) = r.try_get::<serde_json::Value, _>(idx) {
                                    json_v
                                } else if let Ok(bytes) = r.try_get::<Vec<u8>, _>(idx) {
                                    Value::String(String::from_utf8_lossy(&bytes).to_string())
                                } else {
                                    Value::Null
                                };
                                row_vals.push(val);
                            }
                            json_rows.push(row_vals);
                        }

                        results.push(DbQueryResult {
                            statement: Some(trimmed.to_string()),
                            columns,
                            rows: json_rows,
                            affected_rows: 0,
                            execution_time_ms,
                            error: None,
                        });
                    } else {
                        let res = match run_cancellable(
                            sqlx::raw_sql(trimmed).execute(&pool),
                            &cancel_flag,
                        )
                        .await
                        {
                            Ok(Ok(r)) => r,
                            Ok(Err(e)) => {
                                pool.close().await;
                                return Err(format!("Execution error on '{}': {}", trimmed, e));
                            }
                            Err(()) => {
                                // Do not block returning the cancel response while sqlx finishes tearing down an active socket.
                                let pool_to_close = pool;
                                tokio::spawn(async move {
                                    let _ = tokio::time::timeout(
                                        std::time::Duration::from_secs(2),
                                        pool_to_close.close(),
                                    )
                                    .await;
                                });
                                return Err("Query dibatalkan oleh pengguna.".to_string());
                            }
                        };

                        let execution_time_ms = start.elapsed().as_millis() as u64;

                        results.push(DbQueryResult {
                            statement: Some(trimmed.to_string()),
                            columns: vec![],
                            rows: vec![],
                            affected_rows: res.rows_affected(),
                            execution_time_ms,
                            error: None,
                        });
                    }
                }

                pool.close().await;
                Ok(results)
            }
            "postgres" | "postgresql" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    if !db.trim().is_empty() {
                        cfg.database = Some(db.clone());
                    }
                }
                if let Some(ref db) = cfg.database {
                    if db.trim().is_empty() {
                        cfg.database = None;
                    }
                }
                let url = Self::build_pg_url(&cfg);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(10))
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL connection error: {}", e))?;

                if let Some(qid) = query_id {
                    match run_cancellable(
                        sqlx::query_as::<_, (i64,)>("SELECT pg_backend_pid()::bigint")
                            .fetch_one(&pool),
                        &cancel_flag,
                    )
                    .await
                    {
                        Ok(Ok((pid,))) => {
                            if let Some(entry) = self.active_queries.lock().get_mut(qid) {
                                entry.config = cfg.clone();
                                entry.server_conn_id = Some(pid);
                            }
                        }
                        Ok(Err(_)) => {}
                        Err(()) => {
                            let pool_to_close = pool;
                            tokio::spawn(async move {
                                let _ = tokio::time::timeout(std::time::Duration::from_secs(2), pool_to_close.close()).await;
                            });
                            return Err("Query dibatalkan oleh pengguna.".to_string());
                        }
                    }
                }

                if cancel_flag.load(std::sync::atomic::Ordering::SeqCst) {
                    let pool_to_close = pool;
                    tokio::spawn(async move {
                        let _ = tokio::time::timeout(std::time::Duration::from_secs(2), pool_to_close.close()).await;
                    });
                    return Err("Query dibatalkan oleh pengguna.".to_string());
                }

                for stmt in statements {
                    let start = Instant::now();
                    let trimmed = stmt.trim();
                    let is_select = is_select_like_for_engine(trimmed, &engine_lower);

                    if is_select {
                        use sqlx::Row;
                        let rows = match run_cancellable(
                            sqlx::query(trimmed).fetch_all(&pool),
                            &cancel_flag,
                        )
                        .await
                        {
                            Ok(Ok(r)) => r,
                            Ok(Err(e)) => {
                                pool.close().await;
                                return Err(format!("Query error on '{}': {}", trimmed, e));
                            }
                            Err(()) => {
                                // Do not block returning the cancel response while sqlx finishes tearing down an active socket.
                                let pool_to_close = pool;
                                tokio::spawn(async move {
                                    let _ = tokio::time::timeout(
                                        std::time::Duration::from_secs(2),
                                        pool_to_close.close(),
                                    )
                                    .await;
                                });
                                return Err("Query dibatalkan oleh pengguna.".to_string());
                            }
                        };

                        let execution_time_ms = start.elapsed().as_millis() as u64;

                        if rows.is_empty() {
                            results.push(DbQueryResult {
                                statement: Some(trimmed.to_string()),
                                columns: vec![],
                                rows: vec![],
                                affected_rows: 0,
                                execution_time_ms,
                                error: None,
                            });
                            continue;
                        }

                        use sqlx::Column;
                        let first_row = &rows[0];
                        let columns: Vec<String> = first_row.columns().iter().map(|c| c.name().to_string()).collect();

                        let mut json_rows = Vec::new();
                        for r in rows {
                            let mut row_vals = Vec::new();
                            for (idx, _col) in r.columns().iter().enumerate() {
                                use sqlx::ValueRef;
                                let is_null = r.try_get_raw(idx).map(|v| v.is_null()).unwrap_or(false);
                                if is_null {
                                    row_vals.push(Value::Null);
                                    continue;
                                }
                                let val: Value = if let Ok(s) = r.try_get::<String, _>(idx) {
                                    Value::String(s)
                                } else if let Ok(d) = r.try_get::<rust_decimal::Decimal, _>(idx) {
                                    decimal_to_json_number_or_string(d.to_string())
                                } else if let Ok(bd) = r.try_get::<bigdecimal::BigDecimal, _>(idx) {
                                    decimal_to_json_number_or_string(bd.to_string())
                                } else if let Ok(dt) = r.try_get::<chrono::DateTime<chrono::Utc>, _>(idx) {
                                    Value::String(format_utc_datetime_local(dt, true))
                                } else if let Ok(dt) = r.try_get::<chrono::NaiveDateTime, _>(idx) {
                                    Value::String(format_naive_datetime(dt))
                                } else if let Ok(d) = r.try_get::<chrono::NaiveDate, _>(idx) {
                                    Value::String(d.format("%Y-%m-%d").to_string())
                                } else if let Ok(t) = r.try_get::<chrono::NaiveTime, _>(idx) {
                                    Value::String(format_naive_time(t))
                                } else if let Ok(u) = r.try_get::<uuid::Uuid, _>(idx) {
                                    Value::String(u.to_string())
                                } else if let Ok(arr) = r.try_get::<Vec<String>, _>(idx) {
                                    Value::Array(arr.into_iter().map(Value::String).collect())
                                } else if let Ok(arr) = r.try_get::<Vec<i64>, _>(idx) {
                                    Value::Array(arr.into_iter().map(|n| Value::Number(n.into())).collect())
                                } else if let Ok(arr) = r.try_get::<Vec<i32>, _>(idx) {
                                    Value::Array(arr.into_iter().map(|n| Value::Number(n.into())).collect())
                                } else if let Ok(i) = r.try_get::<i64, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(i) = r.try_get::<i32, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(i) = r.try_get::<i16, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(i) = r.try_get::<i8, _>(idx) {
                                    Value::Number(i.into())
                                } else if let Ok(f) = r.try_get::<f64, _>(idx) {
                                    serde_json::Number::from_f64(f)
                                        .map(Value::Number)
                                        .unwrap_or(Value::Null)
                                } else if let Ok(f) = r.try_get::<f32, _>(idx) {
                                    serde_json::Number::from_f64(f as f64)
                                        .map(Value::Number)
                                        .unwrap_or(Value::Null)
                                } else if let Ok(b) = r.try_get::<bool, _>(idx) {
                                    Value::Bool(b)
                                } else if let Ok(json_v) = r.try_get::<serde_json::Value, _>(idx) {
                                    json_v
                                } else if let Ok(bytes) = r.try_get::<Vec<u8>, _>(idx) {
                                    Value::String(String::from_utf8_lossy(&bytes).to_string())
                                } else {
                                    Value::Null
                                };
                                row_vals.push(val);
                            }
                            json_rows.push(row_vals);
                        }

                        results.push(DbQueryResult {
                            statement: Some(trimmed.to_string()),
                            columns,
                            rows: json_rows,
                            affected_rows: 0,
                            execution_time_ms,
                            error: None,
                        });
                    } else {
                        let res = match run_cancellable(
                            sqlx::raw_sql(trimmed).execute(&pool),
                            &cancel_flag,
                        )
                        .await
                        {
                            Ok(Ok(r)) => r,
                            Ok(Err(e)) => {
                                pool.close().await;
                                return Err(format!("Execution error on '{}': {}", trimmed, e));
                            }
                            Err(()) => {
                                // Do not block returning the cancel response while sqlx finishes tearing down an active socket.
                                let pool_to_close = pool;
                                tokio::spawn(async move {
                                    let _ = tokio::time::timeout(
                                        std::time::Duration::from_secs(2),
                                        pool_to_close.close(),
                                    )
                                    .await;
                                });
                                return Err("Query dibatalkan oleh pengguna.".to_string());
                            }
                        };

                        let execution_time_ms = start.elapsed().as_millis() as u64;

                        results.push(DbQueryResult {
                            statement: Some(trimmed.to_string()),
                            columns: vec![],
                            rows: vec![],
                            affected_rows: res.rows_affected(),
                            execution_time_ms,
                            error: None,
                        });
                    }
                }

                pool.close().await;
                Ok(results)
            }
            "sqlite" => {
                let path = config
                    .sqlite_path
                    .as_deref()
                    .ok_or_else(|| "Path SQLite belum ditentukan".to_string())?;
                let opts = Self::build_sqlite_connect_options(path);
                let pool = sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(10))
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("SQLite connection error: {}", e))?;

                for stmt in statements {
                    let start = Instant::now();
                    let trimmed = stmt.trim();
                    let is_select = is_select_like_for_engine(trimmed, &engine_lower);

                    if is_select {
                        use sqlx::Row;
                        let rows = match run_cancellable(
                            sqlx::query(trimmed).fetch_all(&pool),
                            &cancel_flag,
                        )
                        .await
                        {
                            Ok(Ok(r)) => r,
                            Ok(Err(e)) => {
                                pool.close().await;
                                return Err(format!("Query error on '{}': {}", trimmed, e));
                            }
                            Err(()) => {
                                // Do not block returning the cancel response while sqlx finishes tearing down an active socket.
                                let pool_to_close = pool;
                                tokio::spawn(async move {
                                    let _ = tokio::time::timeout(
                                        std::time::Duration::from_secs(2),
                                        pool_to_close.close(),
                                    )
                                    .await;
                                });
                                return Err("Query dibatalkan oleh pengguna.".to_string());
                            }
                        };

                        let execution_time_ms = start.elapsed().as_millis() as u64;

                        if rows.is_empty() {
                            results.push(DbQueryResult {
                                statement: Some(trimmed.to_string()),
                                columns: vec![],
                                rows: vec![],
                                affected_rows: 0,
                                execution_time_ms,
                                error: None,
                            });
                            continue;
                        }

                        use sqlx::Column;
                        let first_row = &rows[0];
                        let columns: Vec<String> = first_row.columns().iter().map(|c| c.name().to_string()).collect();

                        let mut json_rows = Vec::new();
                        for r in rows {
                            let mut row_vals = Vec::new();
                            for (idx, _col) in r.columns().iter().enumerate() {
                                use sqlx::{TypeInfo, ValueRef};
                                let val: Value = match r.try_get_raw(idx) {
                                    Ok(raw) if raw.is_null() => Value::Null,
                                    Ok(raw) => match raw.type_info().name() {
                                        "INTEGER" => r
                                            .try_get::<i64, _>(idx)
                                            .map(|i| Value::Number(i.into()))
                                            .unwrap_or(Value::Null),
                                        "REAL" => r
                                            .try_get::<f64, _>(idx)
                                            .ok()
                                            .and_then(serde_json::Number::from_f64)
                                            .map(Value::Number)
                                            .unwrap_or(Value::Null),
                                        "TEXT" => r
                                            .try_get::<String, _>(idx)
                                            .map(Value::String)
                                            .unwrap_or(Value::Null),
                                        "BLOB" => r
                                            .try_get::<Vec<u8>, _>(idx)
                                            .map(|b| Value::String(String::from_utf8_lossy(&b).to_string()))
                                            .unwrap_or(Value::Null),
                                        _ => {
                                            if let Ok(i) = r.try_get::<i64, _>(idx) {
                                                Value::Number(i.into())
                                            } else if let Ok(f) = r.try_get::<f64, _>(idx) {
                                                serde_json::Number::from_f64(f)
                                                    .map(Value::Number)
                                                    .unwrap_or(Value::Null)
                                            } else if let Ok(s) = r.try_get::<String, _>(idx) {
                                                Value::String(s)
                                            } else if let Ok(b) = r.try_get::<bool, _>(idx) {
                                                Value::Bool(b)
                                            } else if let Ok(bytes) = r.try_get::<Vec<u8>, _>(idx) {
                                                Value::String(String::from_utf8_lossy(&bytes).to_string())
                                            } else {
                                                Value::Null
                                            }
                                        }
                                    },
                                    Err(_) => Value::Null,
                                };
                                row_vals.push(val);
                            }
                            json_rows.push(row_vals);
                        }

                        results.push(DbQueryResult {
                            statement: Some(trimmed.to_string()),
                            columns,
                            rows: json_rows,
                            affected_rows: 0,
                            execution_time_ms,
                            error: None,
                        });
                    } else {
                        let res = match run_cancellable(
                            sqlx::raw_sql(trimmed).execute(&pool),
                            &cancel_flag,
                        )
                        .await
                        {
                            Ok(Ok(r)) => r,
                            Ok(Err(e)) => {
                                pool.close().await;
                                return Err(format!("Execution error on '{}': {}", trimmed, e));
                            }
                            Err(()) => {
                                // Do not block returning the cancel response while sqlx finishes tearing down an active socket.
                                let pool_to_close = pool;
                                tokio::spawn(async move {
                                    let _ = tokio::time::timeout(
                                        std::time::Duration::from_secs(2),
                                        pool_to_close.close(),
                                    )
                                    .await;
                                });
                                return Err("Query dibatalkan oleh pengguna.".to_string());
                            }
                        };

                        let execution_time_ms = start.elapsed().as_millis() as u64;

                        results.push(DbQueryResult {
                            statement: Some(trimmed.to_string()),
                            columns: vec![],
                            rows: vec![],
                            affected_rows: res.rows_affected(),
                            execution_time_ms,
                            error: None,
                        });
                    }
                }

                pool.close().await;
                Ok(results)
            }
            "redis" => {
                if config.ssl == Some(true) {
                    return Err("Redis TLS (rediss://) belum didukung pada build ini.".to_string());
                }
                let url = Self::build_redis_url(config);

                let client = redis::Client::open(url).map_err(|e| format!("Redis Client error: {}", e))?;
                let mut conn = match run_cancellable(
                    client.get_multiplexed_async_connection(),
                    &cancel_flag,
                )
                .await
                {
                    Ok(Ok(c)) => c,
                    Ok(Err(e)) => return Err(format!("Redis connection failed: {}", e)),
                    Err(()) => return Err("Query dibatalkan oleh pengguna.".to_string()),
                };

                if let Some(db_idx) = parse_redis_db_index(
                    selected_db.as_deref(),
                    config.database.as_deref(),
                ) {
                    let _: redis::Value = redis::cmd("SELECT")
                        .arg(db_idx)
                        .query_async(&mut conn)
                        .await
                        .map_err(|e| format!("Redis SELECT {} gagal: {}", db_idx, e))?;
                }

                for parts in split_redis_commands(query) {
                    let start = Instant::now();
                    if parts.is_empty() {
                        continue;
                    }
                    let trimmed = parts.join(" ");

                    let cmd_name = parts[0].to_uppercase();
                    let mut cmd = redis::cmd(&cmd_name);
                    for arg in &parts[1..] {
                        cmd.arg(arg);
                    }

                    let raw_val: redis::Value = match run_cancellable(
                        cmd.query_async(&mut conn),
                        &cancel_flag,
                    )
                    .await
                    {
                        Ok(Ok(v)) => v,
                        Ok(Err(e)) => {
                            return Err(format!("Redis command error on '{}': {}", trimmed, e));
                        }
                        Err(()) => return Err("Query dibatalkan oleh pengguna.".to_string()),
                    };

                    let execution_time_ms = start.elapsed().as_millis() as u64;

                    fn redis_val_to_json(v: redis::Value) -> Value {
                        match v {
                            redis::Value::Nil => Value::Null,
                            redis::Value::Int(i) => Value::Number(i.into()),
                            redis::Value::BulkString(bytes) => {
                                Value::String(String::from_utf8_lossy(&bytes).to_string())
                            }
                            redis::Value::SimpleString(s) => Value::String(s),
                            redis::Value::Array(items) => {
                                Value::Array(items.into_iter().map(redis_val_to_json).collect())
                            }
                            redis::Value::Map(pairs) => {
                                let mut map = serde_json::Map::new();
                                for (k, val) in pairs {
                                    let key_str = match k {
                                        redis::Value::SimpleString(s) => s,
                                        redis::Value::BulkString(b) => String::from_utf8_lossy(&b).to_string(),
                                        other => format!("{:?}", other),
                                    };
                                    map.insert(key_str, redis_val_to_json(val));
                                }
                                Value::Object(map)
                            }
                            redis::Value::Set(items) => {
                                Value::Array(items.into_iter().map(redis_val_to_json).collect())
                            }
                            redis::Value::Double(f) => {
                                serde_json::Number::from_f64(f)
                                    .map(Value::Number)
                                    .unwrap_or(Value::Null)
                            }
                            redis::Value::Boolean(b) => Value::Bool(b),
                            redis::Value::VerbatimString { text, .. } => Value::String(text),
                            redis::Value::Okay => Value::String("OK".to_string()),
                            other => Value::String(format!("{:?}", other)),
                        }
                    }

                    let json_res = redis_val_to_json(raw_val);

                    results.push(DbQueryResult {
                        statement: Some(trimmed.to_string()),
                        columns: vec!["Result".to_string()],
                        rows: vec![vec![json_res]],
                        affected_rows: 0,
                        execution_time_ms,
                        error: None,
                    });
                }

                Ok(results)
            }
            "mongodb" => Err(MONGO_UNSUPPORTED_EXEC.to_string()),
            other => Err(format!("Engine {} tidak didukung", other)),
        }
    }

    pub async fn get_server_metrics(&self, config: &DbConnectionConfig) -> Result<DbServerMetrics, String> {
        match config.engine.to_lowercase().as_str() {
            "mysql" | "mariadb" => {
                let opts = Self::build_mysql_connect_options(config)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL error: {}", e))?;

                let version_row: (String,) = sqlx::query_as("SELECT VERSION()")
                    .fetch_one(&pool)
                    .await
                    .unwrap_or_else(|_| ("Unknown".to_string(),));

                let rows: Vec<(String, String)> = sqlx::query_as(
                    "SHOW GLOBAL STATUS WHERE Variable_name IN ('Uptime','Threads_connected','Questions','Innodb_buffer_pool_read_requests','Innodb_buffer_pool_reads')"
                )
                .fetch_all(&pool)
                .await
                .unwrap_or_default();
                let status_rows = rows;

                let var_rows: Vec<(String, String)> = sqlx::query_as(
                    "SHOW VARIABLES WHERE Variable_name IN ('max_connections')"
                )
                .fetch_all(&pool)
                .await
                .unwrap_or_default();

                let mut status_map = HashMap::new();
                for (k, v) in status_rows {
                    status_map.insert(k, v);
                }

                let mut var_map = HashMap::new();
                for (k, v) in var_rows {
                    var_map.insert(k, v);
                }

                let uptime: u64 = status_map.get("Uptime").and_then(|v| v.parse().ok()).unwrap_or(0);
                let active_conn: i64 = status_map.get("Threads_connected").and_then(|v| v.parse().ok()).unwrap_or(1);
                let max_conn: i64 = var_map.get("max_connections").and_then(|v| v.parse().ok()).unwrap_or(151);
                let queries: i64 = status_map.get("Questions").and_then(|v| v.parse().ok()).unwrap_or(0);

                let read_req: Option<f64> = status_map.get("Innodb_buffer_pool_read_requests").and_then(|v| v.parse().ok());
                let reads: f64 = status_map.get("Innodb_buffer_pool_reads").and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let hit_rate = match read_req {
                    Some(req) if req > 0.0 => Some((100.0 - (reads * 100.0 / req)).clamp(0.0, 100.0)),
                    _ => None,
                };

                let mut extra = HashMap::new();
                if let Some(t_run) = status_map.get("Threads_running") {
                    extra.insert("Threads Running".to_string(), t_run.clone());
                }
                if let Some(open_t) = status_map.get("Open_tables") {
                    extra.insert("Open Tables".to_string(), open_t.clone());
                }
                if let Some(innodb_ver) = var_map.get("innodb_version") {
                    extra.insert("InnoDB Version".to_string(), innodb_ver.clone());
                }

                pool.close().await;

                Ok(DbServerMetrics {
                    engine: "MySQL".to_string(),
                    uptime_seconds: uptime,
                    version: version_row.0,
                    active_connections: active_conn,
                    max_connections: max_conn,
                    queries_count: queries,
                    memory_used_bytes: None,
                    memory_peak_bytes: None,
                    cache_hit_rate_pct: hit_rate,
                    extra_info: extra,
                })
            }
            "postgres" | "postgresql" => {
                let url = Self::build_pg_url(config);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL error: {}", e))?;

                let ver_row: (String,) = sqlx::query_as("SELECT VERSION()")
                    .fetch_one(&pool)
                    .await
                    .unwrap_or_else(|_| ("PostgreSQL".to_string(),));

                let conn_row: (i64,) = sqlx::query_as("SELECT count(*) FROM pg_stat_activity")
                    .fetch_one(&pool)
                    .await
                    .unwrap_or((1,));

                let max_row: (String,) = sqlx::query_as("SHOW max_connections")
                    .fetch_one(&pool)
                    .await
                    .unwrap_or(("100".to_string(),));

                let uptime_row: (i64,) = sqlx::query_as(
                    "SELECT COALESCE(EXTRACT(EPOCH FROM (now() - pg_postmaster_start_time()))::bigint, 0)",
                )
                .fetch_one(&pool)
                .await
                .unwrap_or((0,));

                let stats_row: Result<(Option<i64>, Option<f64>), _> = sqlx::query_as(
                    "SELECT sum(xact_commit + xact_rollback)::bigint, sum(blks_hit) * 100.0 / nullif(sum(blks_hit + blks_read), 0) FROM pg_stat_database",
                )
                .fetch_one(&pool)
                .await;

                let (queries_count, hit_rate) = match stats_row {
                    Ok((q, h)) => (q.unwrap_or(0), h),
                    Err(_) => (0, None),
                };

                pool.close().await;

                Ok(DbServerMetrics {
                    engine: "PostgreSQL".to_string(),
                    uptime_seconds: uptime_row.0 as u64,
                    version: ver_row.0,
                    active_connections: conn_row.0,
                    max_connections: max_row.0.parse().unwrap_or(100),
                    queries_count,
                    memory_used_bytes: None,
                    memory_peak_bytes: None,
                    cache_hit_rate_pct: hit_rate,
                    extra_info: HashMap::new(),
                })
            }
            "sqlite" => {
                let path = config.sqlite_path.as_deref().unwrap_or("");
                let file_size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

                let url = format!("sqlite://{}", path);
                let pool = sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .map_err(|e| format!("SQLite error: {}", e))?;

                let ver_row: (String,) = sqlx::query_as("SELECT sqlite_version()")
                    .fetch_one(&pool)
                    .await
                    .unwrap_or_else(|_| ("3.0".to_string(),));

                let page_count: (i64,) = sqlx::query_as("PRAGMA page_count")
                    .fetch_one(&pool)
                    .await
                    .unwrap_or((0,));

                let page_size: (i64,) = sqlx::query_as("PRAGMA page_size")
                    .fetch_one(&pool)
                    .await
                    .unwrap_or((4096,));

                let mut extra = HashMap::new();
                extra.insert("Page Count".to_string(), page_count.0.to_string());
                extra.insert("Page Size".to_string(), format!("{} bytes", page_size.0));

                pool.close().await;

                Ok(DbServerMetrics {
                    engine: "SQLite".to_string(),
                    uptime_seconds: 0,
                    version: format!("SQLite v{}", ver_row.0),
                    active_connections: 1,
                    max_connections: 1,
                    queries_count: 0,
                    memory_used_bytes: Some(file_size),
                    memory_peak_bytes: None,
                    cache_hit_rate_pct: Some(100.0),
                    extra_info: extra,
                })
            }
            "redis" => {
                if config.ssl == Some(true) {
                    return Err("Redis TLS (rediss://) belum didukung pada build ini.".to_string());
                }
                let url = Self::build_redis_url(config);

                let client = redis::Client::open(url).map_err(|e| format!("Redis error: {}", e))?;
                let mut conn = client
                    .get_multiplexed_async_connection()
                    .await
                    .map_err(|e| format!("Redis connection error: {}", e))?;

                let info_str: String = redis::cmd("INFO")
                    .query_async(&mut conn)
                    .await
                    .unwrap_or_default();

                let mut info_map = HashMap::new();
                for line in info_str.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        info_map.insert(k.trim().to_string(), v.trim().to_string());
                    }
                }

                let ver = info_map.get("redis_version").cloned().unwrap_or_else(|| "Redis".to_string());
                let uptime: u64 = info_map.get("uptime_in_seconds").and_then(|v| v.parse().ok()).unwrap_or(0);
                let clients: i64 = info_map.get("connected_clients").and_then(|v| v.parse().ok()).unwrap_or(1);
                let used_mem: u64 = info_map.get("used_memory").and_then(|v| v.parse().ok()).unwrap_or(0);
                let peak_mem: u64 = info_map.get("used_memory_peak").and_then(|v| v.parse().ok()).unwrap_or(0);
                let total_cmds: i64 = info_map.get("total_commands_processed").and_then(|v| v.parse().ok()).unwrap_or(0);

                let hits: f64 = info_map.get("keyspace_hits").and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let misses: f64 = info_map.get("keyspace_misses").and_then(|v| v.parse().ok()).unwrap_or(0.0);
                let hit_rate = if (hits + misses) > 0.0 {
                    Some(hits * 100.0 / (hits + misses))
                } else {
                    None
                };

                let mut extra = HashMap::new();
                if let Some(r_mode) = info_map.get("redis_mode") {
                    extra.insert("Mode".to_string(), r_mode.clone());
                }
                if let Some(frag) = info_map.get("mem_fragmentation_ratio") {
                    extra.insert("Mem Frag Ratio".to_string(), frag.clone());
                }

                Ok(DbServerMetrics {
                    engine: "Redis".to_string(),
                    uptime_seconds: uptime,
                    version: ver,
                    active_connections: clients,
                    max_connections: 10000,
                    queries_count: total_cmds,
                    memory_used_bytes: Some(used_mem),
                    memory_peak_bytes: Some(peak_mem),
                    cache_hit_rate_pct: hit_rate,
                    extra_info: extra,
                })
            }
            other => Err(format!("Engine {} metrics tidak didukung", other)),
        }
    }

    pub async fn explain_query(
        &self,
        config: &DbConnectionConfig,
        selected_db: Option<String>,
        query: &str,
    ) -> Result<DbExplainResult, String> {
        let trimmed = query.trim();
        let engine = config.engine.to_lowercase();

        match engine.as_str() {
            "mysql" | "mariadb" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    cfg.database = Some(db.clone());
                }
                let opts = Self::build_mysql_connect_options(&cfg)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL error: {}", e))?;

                if let Some(ref db) = cfg.database {
                    if !db.trim().is_empty() {
                        let _ = sqlx::query(&format!("USE {}", quote_mysql_identifier(db)))
                            .execute(&pool)
                            .await;
                    }
                }

                let explain_sql = format!("EXPLAIN {}", trimmed);
                let rows = match tokio::time::timeout(
                    std::time::Duration::from_secs(30),
                    sqlx::query(&explain_sql).fetch_all(&pool),
                )
                .await
                {
                    Ok(Ok(r)) => r,
                    Ok(Err(e)) => {
                        pool.close().await;
                        return Err(format!("EXPLAIN failed: {}", e));
                    }
                    Err(_) => {
                        pool.close().await;
                        return Err("EXPLAIN timed out after 30s".to_string());
                    }
                };

                let mut raw_lines = Vec::new();
                let mut has_full_scan = false;
                let mut warnings = Vec::new();
                let mut suggestions = Vec::new();

                use sqlx::Row;
                for r in rows {
                    let tbl: String = r.try_get("table").unwrap_or_default();
                    let select_type: String = r.try_get("type").unwrap_or_default();
                    let key: Option<String> = r.try_get("key").ok();
                    let rows_examined: Option<u64> = r
                        .try_get::<u64, _>("rows")
                        .ok()
                        .or_else(|| r.try_get::<i64, _>("rows").ok().map(|v| v.max(0) as u64));
                    let extra: String = r.try_get("Extra").unwrap_or_default();

                    raw_lines.push(format!(
                        "Table: {}, Type: {}, Key: {:?}, Rows: {:?}, Extra: {}",
                        tbl, select_type, key, rows_examined, extra
                    ));

                    if select_type.eq_ignore_ascii_case("ALL") {
                        has_full_scan = true;
                        warnings.push(format!("Tabel `{}` melakukan Full Table Scan (Type: ALL)", tbl));
                        suggestions.push(format!(
                            "Pertimbangkan menambahkan indeks pada kolom yang digunakan di klausa WHERE/JOIN tabel `{}`",
                            tbl
                        ));
                    }
                    if extra.contains("Using filesort") {
                        warnings.push(format!("Tabel `{}` menggunakan filesort untuk pengurutan", tbl));
                        suggestions.push("Buat indeks komposit yang mencakup kolom ORDER BY untuk menghindari filesort".to_string());
                    }
                    if extra.contains("Using temporary") {
                        warnings.push("Query membuat temporary table di memori/disk".to_string());
                    }
                }

                pool.close().await;

                Ok(DbExplainResult {
                    format: "text".to_string(),
                    raw_output: raw_lines.join("\n"),
                    warnings,
                    suggestions,
                    has_full_table_scan: has_full_scan,
                })
            }
            "postgres" | "postgresql" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    cfg.database = Some(db.clone());
                }
                let url = Self::build_pg_url(&cfg);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL error: {}", e))?;

                let explain_sql = format!("EXPLAIN (ANALYZE false, VERBOSE, COSTS) {}", trimmed);
                let rows: Vec<(String,)> = tokio::time::timeout(
                    std::time::Duration::from_secs(30),
                    sqlx::query_as(&explain_sql).fetch_all(&pool),
                )
                .await
                .map_err(|_| "EXPLAIN timeout setelah 30 detik.".to_string())?
                .map_err(|e| format!("EXPLAIN failed: {}", e))?;

                let raw_output = rows.into_iter().map(|r| r.0).collect::<Vec<_>>().join("\n");
                let mut warnings = Vec::new();
                let mut suggestions = Vec::new();
                let mut has_full_scan = false;

                if raw_output.contains("Seq Scan") {
                    has_full_scan = true;
                    warnings.push("Ditemukan 'Seq Scan' (Sequential Scan menyeluruh terhadap tabel)".to_string());
                    suggestions.push("Buat B-Tree Index pada kolom filter WHERE/JOIN untuk mempercepat eksekusi".to_string());
                }
                let has_sort_node = raw_output
                    .lines()
                    .any(|line| {
                        let t = line.trim_start().trim_start_matches("->").trim_start();
                        t.starts_with("Sort ") || t.starts_with("Sort(") || t == "Sort"
                    });
                if has_sort_node && !raw_output.contains("Index Scan") {
                    warnings.push("Query membutuhkan operasi Sort tambahan".to_string());
                }

                pool.close().await;

                Ok(DbExplainResult {
                    format: "text".to_string(),
                    raw_output,
                    warnings,
                    suggestions,
                    has_full_table_scan: has_full_scan,
                })
            }
            "sqlite" => {
                let path = config.sqlite_path.as_deref().unwrap_or("");
                let opts = Self::build_sqlite_connect_options(path);
                let pool = sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(10))
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("SQLite error: {}", e))?;

                let explain_sql = format!("EXPLAIN QUERY PLAN {}", trimmed);
                let rows = sqlx::query(&explain_sql)
                    .fetch_all(&pool)
                    .await
                    .map_err(|e| format!("EXPLAIN failed: {}", e))?;

                let mut raw_lines = Vec::new();
                let mut warnings = Vec::new();
                let mut suggestions = Vec::new();
                let mut has_full_scan = false;

                use sqlx::Row;
                for r in rows {
                    let detail: String = r.try_get("detail").unwrap_or_default();
                    raw_lines.push(detail.clone());

                    if detail.contains("SCAN")
                        && !detail.contains("USING INDEX")
                        && !detail.contains("USING COVERING INDEX")
                    {
                        has_full_scan = true;
                        warnings.push(format!("Full Scan terdeteksi: {}", detail));
                        suggestions.push("Tambahkan Index pada tabel tersebut untuk menggantikan SCAN menjadi SEARCH".to_string());
                    }
                }

                pool.close().await;

                Ok(DbExplainResult {
                    format: "text".to_string(),
                    raw_output: raw_lines.join("\n"),
                    warnings,
                    suggestions,
                    has_full_table_scan: has_full_scan,
                })
            }
            other => Err(format!("EXPLAIN tidak didukung untuk engine {}", other)),
        }
    }

    pub async fn get_processlist(&self, config: &DbConnectionConfig) -> Result<Vec<DbProcessItem>, String> {
        match config.engine.to_lowercase().as_str() {
            "mysql" | "mariadb" => {
                let opts = Self::build_mysql_connect_options(config)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL error: {}", e))?;

                let rows: Vec<(i64, String, String, Option<String>, String, i64, Option<String>, Option<String>)> = sqlx::query_as(
                    "SELECT CAST(ID AS SIGNED), USER, HOST, DB, COMMAND, CAST(TIME AS SIGNED), STATE, INFO FROM information_schema.PROCESSLIST ORDER BY TIME DESC"
                )
                .fetch_all(&pool)
                .await
                .map_err(|e| format!("Processlist error: {}", e))?;

                pool.close().await;

                Ok(rows.into_iter().map(|(id, user, host, db, command, time_sec, state, info)| {
                    DbProcessItem {
                        id,
                        user,
                        host,
                        db,
                        command,
                        time_seconds: time_sec,
                        state,
                        info,
                    }
                }).collect())
            }
            "postgres" | "postgresql" => {
                let url = Self::build_pg_url(config);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL error: {}", e))?;

                let rows: Vec<(i32, Option<String>, Option<String>, Option<String>, Option<String>, Option<i64>, Option<String>, Option<String>)> = sqlx::query_as(
                    "SELECT pid, usename, client_addr::text, datname, state, CASE WHEN state = 'idle' THEN 0 ELSE GREATEST(COALESCE(EXTRACT(EPOCH FROM (now() - query_start))::bigint, 0), 0) END, state, query FROM pg_stat_activity WHERE state IS NOT NULL ORDER BY query_start ASC"
                )
                .fetch_all(&pool)
                .await
                .map_err(|e| format!("Processlist error: {}", e))?;

                pool.close().await;

                Ok(rows.into_iter().map(|(pid, user, host, db, command, time_sec, state, info)| {
                    DbProcessItem {
                        id: pid as i64,
                        user: user.unwrap_or_else(|| "postgres".to_string()),
                        host: host.unwrap_or_else(|| "local".to_string()),
                        db,
                        command: command.unwrap_or_else(|| "active".to_string()),
                        time_seconds: time_sec.unwrap_or(0),
                        state,
                        info,
                    }
                }).collect())
            }
            other => Err(format!("Processlist tidak didukung untuk engine {}", other)),
        }
    }

    pub async fn kill_process(&self, config: &DbConnectionConfig, process_id: i64) -> Result<(), String> {
        match config.engine.to_lowercase().as_str() {
            "mysql" | "mariadb" => {
                let opts = Self::build_mysql_connect_options(config)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL error: {}", e))?;

                sqlx::query(&format!("KILL CONNECTION {}", process_id))
                    .execute(&pool)
                    .await
                    .map_err(|e| format!("Kill failed: {}", e))?;

                pool.close().await;
                Ok(())
            }
            "postgres" | "postgresql" => {
                let url = Self::build_pg_url(config);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL error: {}", e))?;

                let pid = i32::try_from(process_id)
                    .map_err(|_| format!("PID PostgreSQL tidak valid: {}", process_id))?;
                let res: (bool,) = sqlx::query_as("SELECT pg_terminate_backend($1)")
                    .bind(pid)
                    .fetch_one(&pool)
                    .await
                    .map_err(|e| format!("Kill failed: {}", e))?;

                pool.close().await;
                if res.0 {
                    Ok(())
                } else {
                    Err("Gagal menghentikan process (permission denied atau PID tidak ditemukan)".to_string())
                }
            }
            other => Err(format!("Kill process tidak didukung untuk engine {}", other)),
        }
    }

    pub async fn get_foreign_keys(
        &self,
        config: &DbConnectionConfig,
        selected_db: Option<String>,
    ) -> Result<Vec<DbForeignKeyRelation>, String> {
        match config.engine.to_lowercase().as_str() {
            "mysql" | "mariadb" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    cfg.database = Some(db.clone());
                }
                let target_db = cfg.database.clone().unwrap_or_else(|| "".to_string());
                let opts = Self::build_mysql_connect_options(&cfg)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL error: {}", e))?;

                let rows: Vec<(String, String, String, String, Option<String>)> = sqlx::query_as(
                    "SELECT TABLE_NAME, COLUMN_NAME, REFERENCED_TABLE_NAME, REFERENCED_COLUMN_NAME, CONSTRAINT_NAME
                     FROM information_schema.KEY_COLUMN_USAGE
                     WHERE TABLE_SCHEMA = ? AND REFERENCED_TABLE_NAME IS NOT NULL"
                )
                .bind(&target_db)
                .fetch_all(&pool)
                .await
                .unwrap_or_default();

                pool.close().await;

                Ok(rows.into_iter().map(|(ft, fc, tt, tc, cname)| DbForeignKeyRelation {
                    from_table: ft,
                    from_column: fc,
                    to_table: tt,
                    to_column: tc,
                    constraint_name: cname,
                }).collect())
            }
            "postgres" | "postgresql" => {
                let mut cfg = config.clone();
                if let Some(ref db) = selected_db {
                    cfg.database = Some(db.clone());
                }
                let url = Self::build_pg_url(&cfg);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL error: {}", e))?;

                let sql = "SELECT
                    src.relname AS from_table,
                    sa.attname AS from_column,
                    dst.relname AS to_table,
                    da.attname AS to_column,
                    con.conname AS constraint_name
                FROM pg_catalog.pg_constraint con
                JOIN pg_catalog.pg_class src ON src.oid = con.conrelid
                JOIN pg_catalog.pg_namespace sn ON sn.oid = src.relnamespace
                JOIN pg_catalog.pg_class dst ON dst.oid = con.confrelid
                CROSS JOIN LATERAL unnest(con.conkey, con.confkey) AS cols(src_attnum, dst_attnum)
                JOIN pg_catalog.pg_attribute sa ON sa.attrelid = src.oid AND sa.attnum = cols.src_attnum
                JOIN pg_catalog.pg_attribute da ON da.attrelid = dst.oid AND da.attnum = cols.dst_attnum
                WHERE con.contype = 'f'
                  AND sn.nspname NOT IN ('pg_catalog', 'information_schema')
                ORDER BY src.relname, con.conname";

                let rows: Vec<(String, String, String, String, Option<String>)> = sqlx::query_as(sql)
                    .fetch_all(&pool)
                    .await
                    .unwrap_or_default();

                pool.close().await;

                Ok(rows.into_iter().map(|(ft, fc, tt, tc, cname)| DbForeignKeyRelation {
                    from_table: ft,
                    from_column: fc,
                    to_table: tt,
                    to_column: tc,
                    constraint_name: cname,
                }).collect())
            }
            "sqlite" => {
                let path = config.sqlite_path.as_deref().unwrap_or("");
                let opts = Self::build_sqlite_connect_options(path);
                let pool = sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(10))
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("SQLite error: {}", e))?;

                let fk_rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
                    "SELECT m.name AS from_table,
                            fk.\"from\" AS from_column,
                            fk.\"table\" AS to_table,
                            fk.\"to\" AS to_column
                     FROM sqlite_master m
                     JOIN pragma_foreign_key_list(m.name) fk
                     WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%'
                     ORDER BY m.name, fk.id, fk.seq",
                )
                .fetch_all(&pool)
                .await
                .map_err(|e| {
                    let msg = format!("Gagal membaca foreign key SQLite: {}", e);
                    crate::commands::log_msg(&msg);
                    msg
                })?;

                let rels: Vec<DbForeignKeyRelation> = fk_rows
                    .into_iter()
                    .filter(|(_, _, to_table, _)| !to_table.is_empty())
                    .map(|(from_table, from_column, to_table, to_column)| DbForeignKeyRelation {
                        from_table,
                        from_column,
                        to_table,
                        to_column: to_column.unwrap_or_default(),
                        constraint_name: None,
                    })
                    .collect();

                pool.close().await;
                Ok(rels)
            }
            _ => Ok(vec![]),
        }
    }

    pub async fn get_database_users(&self, config: &DbConnectionConfig) -> Result<Vec<DbUserItem>, String> {
        use sqlx::Row;
        fn decode_mysql_lossy_string(row: &sqlx::mysql::MySqlRow, idx: usize) -> Result<String, String> {
            match row.try_get::<Option<String>, _>(idx) {
                Ok(val) => Ok(val.unwrap_or_default()),
                Err(_) => row
                    .try_get::<Option<Vec<u8>>, _>(idx)
                    .map(|opt| opt.map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default())
                    .map_err(|e| format!("Failed to read users (column {}): {}", idx, e)),
            }
        }

        match config.engine.to_lowercase().as_str() {
            "mysql" | "mariadb" => {
                let opts = Self::build_mysql_connect_options(config)?;
                let pool = sqlx::mysql::MySqlPoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(15))
                    .connect_with(opts)
                    .await
                    .map_err(|e| format!("MySQL error: {}", e))?;

                let res = tokio::time::timeout(
                    std::time::Duration::from_secs(15),
                    sqlx::query(
                        "SELECT CAST(User AS CHAR) AS u, CAST(Host AS CHAR) AS h, CAST(Super_priv AS CHAR) AS sp FROM mysql.user ORDER BY User, Host"
                    )
                    .fetch_all(&pool),
                )
                .await;

                pool.close().await;

                let rows = res
                    .map_err(|_| "Failed to read users: timeout membaca mysql.user".to_string())?
                    .map_err(|e| format!("Failed to read users: {}", e))?;

                let mut users = Vec::with_capacity(rows.len());
                for row in rows {
                    let u = decode_mysql_lossy_string(&row, 0)?;
                    let h = decode_mysql_lossy_string(&row, 1)?;
                    let sp = decode_mysql_lossy_string(&row, 2)?;
                    let is_super = sp.eq_ignore_ascii_case("Y");
                    users.push(DbUserItem {
                        username: u,
                        host: h,
                        privileges: if is_super {
                            vec!["ALL PRIVILEGES".to_string()]
                        } else {
                            vec!["USAGE".to_string()]
                        },
                        is_superuser: is_super,
                    });
                }
                Ok(users)
            }
            "postgres" | "postgresql" => {
                let url = Self::build_pg_url(config);
                let pool = sqlx::postgres::PgPoolOptions::new()
                    .max_connections(1)
                    .acquire_timeout(std::time::Duration::from_secs(15))
                    .connect(&url)
                    .await
                    .map_err(|e| format!("PostgreSQL error: {}", e))?;

                let res = tokio::time::timeout(
                    std::time::Duration::from_secs(15),
                    sqlx::query_as::<_, (String, bool, bool, bool, bool)>(
                        "SELECT rolname, rolsuper, rolcreaterole, rolcreatedb, rolcanlogin FROM pg_roles ORDER BY rolname"
                    )
                    .fetch_all(&pool),
                )
                .await;

                pool.close().await;

                let rows = res
                    .map_err(|_| "Failed to read pg roles: timeout membaca pg_roles".to_string())?
                    .map_err(|e| format!("Failed to read pg roles: {}", e))?;

                Ok(rows.into_iter().map(|(rname, is_super, can_create_role, can_create_db, can_login)| {
                    let mut privs = Vec::new();
                    if is_super { privs.push("SUPERUSER".to_string()); }
                    if can_create_role { privs.push("CREATEROLE".to_string()); }
                    if can_create_db { privs.push("CREATEDB".to_string()); }
                    if can_login && !is_super { privs.push("LOGIN".to_string()); }
                    if privs.is_empty() { privs.push("NOLOGIN".to_string()); }

                    DbUserItem {
                        username: rname,
                        host: "%".to_string(),
                        privileges: privs,
                        is_superuser: is_super,
                    }
                }).collect())
            }
            other => Err(format!("User management tidak didukung untuk engine {}", other)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(engine: &str) -> DbConnectionConfig {
        DbConnectionConfig {
            id: "t".to_string(),
            name: "t".to_string(),
            engine: engine.to_string(),
            host: Some("db.example.com".to_string()),
            port: None,
            username: Some("app_user".to_string()),
            password: Some("p@ss:w/rd#1".to_string()),
            database: Some("app db".to_string()),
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
    fn percent_encode_leaves_unreserved_alone() {
        assert_eq!(percent_encode("abcXYZ019-_.~"), "abcXYZ019-_.~");
    }

    #[test]
    fn decimal_to_json_number_or_string_parses_numbers() {
        assert_eq!(
            decimal_to_json_number_or_string("123.45".to_string()),
            Value::Number("123.45".parse().unwrap())
        );
        assert_eq!(
            decimal_to_json_number_or_string("-0.01".to_string()),
            Value::Number("-0.01".parse().unwrap())
        );
        assert_eq!(
            decimal_to_json_number_or_string("invalid_decimal".to_string()),
            Value::String("invalid_decimal".to_string())
        );
    }

    #[test]
    fn quote_mysql_identifier_escapes_backticks() {
        assert_eq!(quote_mysql_identifier("users"), "`users`");
        assert_eq!(quote_mysql_identifier("odd`name"), "`odd``name`");
    }

    #[test]
    fn format_utc_datetime_local_matches_local_timezone() {
        let utc = chrono::DateTime::parse_from_rfc3339("2026-12-22T08:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let expected_local = utc.with_timezone(&chrono::Local);
        assert_eq!(
            format_utc_datetime_local(utc, false),
            expected_local.format("%Y-%m-%d %H:%M:%S").to_string()
        );
        assert_eq!(
            format_utc_datetime_local(utc, true),
            expected_local.format("%Y-%m-%d %H:%M:%S%:z").to_string()
        );
    }

    #[test]
    fn mysql_connect_options_parses_plain_and_ssl_urls() {
        assert!(DbmsManager::mysql_connect_options("mysql://root:pass@127.0.0.1:3306/app").is_ok());
        assert!(DbmsManager::mysql_connect_options(
            "mysql://root:pass@127.0.0.1:3306/app?ssl-mode=REQUIRED"
        )
        .is_ok());
    }

    #[tokio::test]
    async fn sqlite_metadata_query_batches_tables_and_columns() {
        let pool = sqlx::sqlite::SqlitePool::connect("sqlite::memory:")
            .await
            .expect("in-memory sqlite should connect");
        sqlx::query("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL)")
            .execute(&pool)
            .await
            .expect("table should be created");
        sqlx::query("CREATE VIEW active_users AS SELECT id, name FROM users")
            .execute(&pool)
            .await
            .expect("view should be created");

        let rows = fetch_sqlite_metadata(&pool)
            .await
            .expect("metadata query should succeed");
        assert!(rows.iter().any(|row| row.0 == "users" && row.2 == "id" && row.5 == 1));
        assert!(rows.iter().any(|row| row.0 == "active_users" && row.1 == "view"));
    }

    #[test]
    fn percent_encode_escapes_url_reserved_characters() {
        assert_eq!(percent_encode("p@ss:w/rd#1"), "p%40ss%3Aw%2Frd%231");
        assert_eq!(percent_encode("a b"), "a%20b");
        assert_eq!(percent_encode("?&=+%"), "%3F%26%3D%2B%25");
    }

    #[test]
    fn percent_encode_handles_multibyte_utf8() {
        assert_eq!(percent_encode("é"), "%C3%A9");
    }

    #[test]
    fn mysql_url_encodes_credentials_and_database() {
        let url = DbmsManager::build_mysql_url(&cfg("mysql"));
        assert_eq!(
            url,
            "mysql://app_user:p%40ss%3Aw%2Frd%231@db.example.com:3306/app%20db"
        );
    }

    #[test]
    fn pg_url_encodes_credentials_and_database() {
        let url = DbmsManager::build_pg_url(&cfg("postgres"));
        assert_eq!(
            url,
            "postgres://app_user:p%40ss%3Aw%2Frd%231@db.example.com:5432/app%20db"
        );
    }

    #[test]
    fn redis_url_encodes_password_only_when_present() {
        let mut c = cfg("redis");
        c.username = None;
        assert_eq!(
            DbmsManager::build_redis_url(&c),
            "redis://:p%40ss%3Aw%2Frd%231@db.example.com:6379"
        );

        c.password = None;
        assert_eq!(
            DbmsManager::build_redis_url(&c),
            "redis://db.example.com:6379"
        );
    }

    #[test]
    fn redis_url_supports_acl_username() {
        assert_eq!(
            DbmsManager::build_redis_url(&cfg("redis")),
            "redis://app_user:p%40ss%3Aw%2Frd%231@db.example.com:6379"
        );
    }

    #[test]
    fn split_sql_statements_ignores_semicolons_inside_literals_and_quotes() {
        assert_eq!(
            split_sql_statements("SELECT ';' FROM t; SELECT 2"),
            vec!["SELECT ';' FROM t", "SELECT 2"]
        );
        assert_eq!(
            split_sql_statements("SELECT `a;b` FROM t"),
            vec!["SELECT `a;b` FROM t"]
        );
        assert_eq!(
            split_sql_statements("SELECT \"a;b\" FROM t"),
            vec!["SELECT \"a;b\" FROM t"]
        );
        // Postgres standard strings treat trailing backslash literally (do not swallow ';')
        assert_eq!(
            split_sql_statements_for_engine("SELECT 'C:\\dir\\'; SELECT 2;", "postgres"),
            vec!["SELECT 'C:\\dir\\'", "SELECT 2"]
        );
        // Postgres E'...' escape strings honor backslash-escaped quotes
        assert_eq!(
            split_sql_statements_for_engine("SELECT E'it\\'s;ok'; SELECT 2;", "postgres"),
            vec!["SELECT E'it\\'s;ok'", "SELECT 2"]
        );
    }

    #[tokio::test]
    async fn mongodb_execution_returns_explicit_unsupported_error() {
        let mgr = DbmsManager::new();
        let err = mgr
            .execute_query(&cfg("mongodb"), None, "db.users.find({})")
            .await
            .expect_err("mongodb execution must not report success");
        assert!(err.contains("MongoDB"));
    }

    #[tokio::test]
    async fn mongodb_schema_overview_returns_explicit_unsupported_error() {
        let mgr = DbmsManager::new();
        let err = mgr
            .get_schema_overview(&cfg("mongodb"), None)
            .await
            .expect_err("mongodb schema read must not fabricate databases");
        assert!(err.contains("MongoDB"));
    }

    #[test]
    fn is_select_like_handles_comments_and_cte() {
        assert!(is_select_like("-- header comment\nSELECT * FROM users"));
        assert!(is_select_like("/* hint */ WITH cte AS (SELECT 1) SELECT * FROM cte"));
        assert!(is_select_like("(SELECT 1) UNION (SELECT 2)"));
        assert!(is_select_like("SELECT(1)"));
        assert!(!is_select_like("UPDATE users SET a = 1"));
        assert!(!is_select_like("UPDATE notes SET body = 'we are returning soon'"));
        assert!(is_select_like("UPDATE users SET a = 1 RETURNING id"));
        assert!(is_select_like_for_engine("CHECK TABLE users", "mysql"));
    }

    #[test]
    fn split_sql_respects_engine_comments_and_operators() {
        assert_eq!(
            split_sql_statements_for_engine(
                "SELECT data #>> '{a,b}' FROM t; SELECT 2;",
                "postgres"
            ),
            vec!["SELECT data #>> '{a,b}' FROM t", "SELECT 2"]
        );
        assert_eq!(
            split_sql_statements_for_engine("/* a /* b */ SELECT 1; SELECT 2;", "mysql"),
            vec!["/* a /* b */ SELECT 1", "SELECT 2"]
        );
    }

    #[test]
    fn split_redis_commands_handles_quotes_and_newlines() {
        assert_eq!(
            split_redis_commands("SET my:key \"hello world\"\nGET 'my:key'"),
            vec![
                vec!["SET", "my:key", "hello world"],
                vec!["GET", "my:key"],
            ]
        );
    }

    #[test]
    fn decimal_preserves_high_precision_as_string() {
        assert_eq!(
            decimal_to_json_number_or_string("123456789012345678.90".to_string()),
            Value::String("123456789012345678.90".to_string())
        );
        assert_eq!(
            decimal_to_json_number_or_string("123.45".to_string()),
            Value::Number("123.45".parse().unwrap())
        );
    }

    #[tokio::test]
    async fn sqlite_execute_query_preserves_integer_and_real_types() {
        let dir = std::env::temp_dir().join(format!(
            "boba_sqlite_test_{}.db",
            uuid::Uuid::new_v4()
        ));
        let path = dir.to_string_lossy().to_string();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_with(DbmsManager::build_sqlite_connect_options(&path).create_if_missing(true))
            .await
            .expect("sqlite create");
        sqlx::query("CREATE TABLE nums (id INTEGER PRIMARY KEY, val REAL, label TEXT)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO nums VALUES (1, 3.5, 'ok')")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;

        let mut c = cfg("sqlite");
        c.sqlite_path = Some(path);
        let mgr = DbmsManager::new();
        let res = mgr
            .execute_query(&c, None, "SELECT id, val, label FROM nums")
            .await
            .expect("query ok");
        let row = &res[0].rows[0];
        assert_eq!(row[0], Value::Number(1.into()));
        assert_eq!(row[1], Value::Number(serde_json::Number::from_f64(3.5).unwrap()));
        assert_eq!(row[2], Value::String("ok".to_string()));
        let _ = std::fs::remove_file(&dir);
    }

    #[test]
    fn ssl_urls_append_required_mode() {
        let mut mysql_cfg = cfg("mysql");
        mysql_cfg.ssl = Some(true);
        assert!(DbmsManager::build_mysql_url(&mysql_cfg).ends_with("?ssl-mode=REQUIRED"));

        let mut pg_cfg = cfg("postgres");
        pg_cfg.ssl = Some(true);
        assert!(DbmsManager::build_pg_url(&pg_cfg).ends_with("?sslmode=require"));
    }

    fn mk_import_job(id: &str, window_key: &str) -> (DbImportJobInfo, DbConnectionConfig, crate::dbms_import::DbImportRequest) {
        let info = DbImportJobInfo {
            id: id.to_string(),
            window_key: window_key.to_string(),
            connection_name: "conn".to_string(),
            engine: "mariadb".to_string(),
            database_name: "app_db".to_string(),
            file_path: format!("C:/dumps/{}.sql", id),
            file_name: format!("{}.sql", id),
            mode: "sql".to_string(),
            target_table: None,
            status: "queued".to_string(),
            bytes_read: 0,
            total_bytes: 1024,
            statements_done: 0,
            statements_failed: 0,
            rows_affected: 0,
            elapsed_ms: 0,
            rows_per_sec: 0,
            percent: 0,
            resume_offset: 0,
            can_resume: false,
            retry_attempt: 0,
            max_retries: 5,
            current_statement_secs: 0,
            message: "Dalam antrian".to_string(),
            error_log_path: String::new(),
            started_at_ms: 0,
            parallel_workers: 1,
            run_start_bytes: 0,
            run_start_elapsed_ms: 0,
        };
        let req = crate::dbms_import::DbImportRequest {
            import_id: id.to_string(),
            selected_db: Some("app_db".to_string()),
            file_path: info.file_path.clone(),
            start_offset: None,
            disable_fk_checks: false,
            on_error: Some("stop".to_string()),
            mode: Some("sql".to_string()),
            target_table: None,
            csv_delimiter: None,
            csv_has_header: None,
            csv_batch_rows: None,
            csv_empty_as_null: None,
            bulk_load: Some(true),
            parallel_workers: Some(1),
        };
        (info, cfg("mariadb"), req)
    }

    #[test]
    fn import_queue_respects_concurrency_and_window_isolation() {
        let mgr = DbmsManager::new();
        mgr.set_import_window_limit("w1", 2);
        mgr.set_import_window_limit("w2", 1);
        mgr.enqueue_import_jobs(vec![
            mk_import_job("a", "w1"),
            mk_import_job("b", "w1"),
            mk_import_job("c", "w1"),
            mk_import_job("d", "w2"),
        ]);

        let c1 = mgr.claim_next_queued_import_jobs("w1");
        assert_eq!(c1.iter().map(|j| j.0.id.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert!(mgr.claim_next_queued_import_jobs("w1").is_empty());

        let c2 = mgr.claim_next_queued_import_jobs("w2");
        assert_eq!(c2.iter().map(|j| j.0.id.as_str()).collect::<Vec<_>>(), vec!["d"]);

        mgr.update_import_job_from_event(&crate::dbms_import::DbImportProgressEvent {
            import_id: "a".to_string(),
            status: "completed".to_string(),
            bytes_read: 1024,
            total_bytes: 1024,
            statements_done: 10,
            statements_failed: 0,
            rows_affected: 500,
            elapsed_ms: 100,
            rows_per_sec: 5000,
            percent: 100,
            resume_offset: 0,
            can_resume: false,
            retry_attempt: 0,
            max_retries: 5,
            current_statement_secs: 0,
            message: "Selesai".to_string(),
            error_log_path: String::new(),
        });

        let c3 = mgr.claim_next_queued_import_jobs("w1");
        assert_eq!(c3.iter().map(|j| j.0.id.as_str()).collect::<Vec<_>>(), vec!["c"]);

        mgr.clear_finished_import_jobs();
        let remaining_ids = mgr.list_import_jobs().into_iter().map(|j| j.id).collect::<Vec<_>>();
        assert!(!remaining_ids.contains(&"a".to_string()));
        assert!(remaining_ids.contains(&"c".to_string()));
    }

    #[test]
    fn import_queue_stop_and_resume_lifecycle() {
        let mgr = DbmsManager::new();
        mgr.enqueue_import_jobs(vec![
            mk_import_job("q1", "w1"),
            mk_import_job("q2", "w1"),
        ]);

        let paused = mgr.stop_pending_import_job("q1", false).expect("queued job paused");
        assert_eq!(paused.status, "paused");

        let resumed = mgr.prepare_resume_import_job("q1").expect("paused job re-queued");
        assert_eq!(resumed.status, "queued");

        let (stopped, active) = mgr.stop_window_import_jobs("w1", true);
        assert_eq!(stopped.len(), 2);
        assert!(active.is_empty());
        assert!(stopped.iter().all(|j| j.status == "cancelled"));
    }

    #[test]
    fn import_queue_enforces_sqlite_limit_dedupes_and_preserves_resume_totals() {
        let mgr = DbmsManager::new();
        mgr.set_import_window_limit("ws", 4);
        let (mut s1, _c, r1) = mk_import_job("s1", "ws");
        let (mut s2, _c2, r2) = mk_import_job("s2", "ws");
        let (mut s1_dup, _c3, r1_dup) = mk_import_job("s1_dup", "ws");
        s1.engine = "sqlite".to_string();
        s2.engine = "sqlite".to_string();
        s1_dup.engine = "sqlite".to_string();
        s1_dup.file_path = s1.file_path.clone();

        let accepted = mgr.enqueue_import_jobs(vec![
            (s1, cfg("sqlite"), r1),
            (s2, cfg("sqlite"), r2),
            (s1_dup, cfg("sqlite"), r1_dup),
        ]);
        assert_eq!(accepted, vec!["s1", "s2"]);

        let claimed = mgr.claim_next_queued_import_jobs("ws");
        assert_eq!(claimed.len(), 1);
        assert_eq!(claimed[0].0.id, "s1");

        let paused = mgr
            .update_import_job_from_event(&crate::dbms_import::DbImportProgressEvent {
                import_id: "s1".to_string(),
                status: "paused".to_string(),
                bytes_read: 500,
                total_bytes: 1000,
                statements_done: 5,
                statements_failed: 1,
                rows_affected: 120,
                elapsed_ms: 4000,
                rows_per_sec: 30,
                percent: 50,
                resume_offset: 500,
                can_resume: true,
                retry_attempt: 0,
                max_retries: 5,
                current_statement_secs: 0,
                message: "Dijeda".to_string(),
                error_log_path: String::new(),
            })
            .expect("updated event");
        assert_eq!(paused.rows_affected, 120);

        let resumed = mgr.prepare_resume_import_job("s1").expect("resume s1");
        assert_eq!(resumed.run_start_bytes, 500);
        assert_eq!(resumed.run_start_elapsed_ms, 4000);

        let cont = mgr
            .update_import_job_from_event(&crate::dbms_import::DbImportProgressEvent {
                import_id: "s1".to_string(),
                status: "running".to_string(),
                bytes_read: 750,
                total_bytes: 1000,
                statements_done: 3,
                statements_failed: 0,
                rows_affected: 80,
                elapsed_ms: 2000,
                rows_per_sec: 40,
                percent: 75,
                resume_offset: 750,
                can_resume: true,
                retry_attempt: 0,
                max_retries: 5,
                current_statement_secs: 0,
                message: "Berjalan".to_string(),
                error_log_path: String::new(),
            })
            .expect("cumulative event");
        assert_eq!(cont.rows_affected, 200);
        assert_eq!(cont.statements_done, 8);
        assert_eq!(cont.statements_failed, 1);
        assert_eq!(cont.elapsed_ms, 6000);
        assert_eq!(cont.percent, 75);
    }
}
